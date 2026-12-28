use crate::ssh::{ConnectionState, SshToUi, UiToSsh, UI_EVENT_CHANNEL_CAPACITY};
use eframe::egui;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{self, Receiver, Sender, UnboundedSender};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalShell {
    Auto,
    PowerShell,
    Cmd,
    Wsl,
}

impl LocalShell {
    pub fn resolve(self) -> (&'static str, &'static str) {
        match self {
            LocalShell::Auto | LocalShell::PowerShell => {
                if command_exists("pwsh.exe") {
                    ("pwsh.exe", "PowerShell")
                } else if command_exists("powershell.exe") {
                    ("powershell.exe", "PowerShell")
                } else {
                    ("cmd.exe", "CMD")
                }
            }
            LocalShell::Cmd => ("cmd.exe", "CMD"),
            LocalShell::Wsl => ("wsl.exe", "WSL"),
        }
    }
}

fn command_exists(exe: &str) -> bool {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            if dir.join(exe).is_file() {
                return true;
            }
        }
    }
    false
}

fn send_ui(tx: &Sender<SshToUi>, ctx: &egui::Context, msg: SshToUi) {
    let _ = tx.blocking_send(msg);
    ctx.request_repaint();
}

/// Sends a message with natural backpressure while remaining responsive to `stopped`
/// so closing or disconnecting a tab never hangs if the UI channel is temporarily full.
fn send_ui_cancellable(
    tx: &Sender<SshToUi>,
    ctx: &egui::Context,
    mut msg: SshToUi,
    stopped: &AtomicBool,
) -> bool {
    loop {
        if stopped.load(Ordering::SeqCst) {
            return false;
        }
        match tx.try_send(msg) {
            Ok(()) => {
                ctx.request_repaint();
                return true;
            }
            Err(TrySendError::Full(returned)) => {
                msg = returned;
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(TrySendError::Closed(_)) => return false,
        }
    }
}

/// Spawns a local Windows ConPTY session using `portable-pty` on dedicated OS threads,
/// reusing the same `UiToSsh` / `SshToUi` channel protocol as SSH tabs.
pub fn spawn_local_pty_worker(
    egui_ctx: egui::Context,
    shell: LocalShell,
    cols: u16,
    rows: u16,
) -> (UnboundedSender<UiToSsh>, Receiver<SshToUi>, String) {
    let (ui_tx, mut ui_rx) = mpsc::unbounded_channel::<UiToSsh>();
    let (pty_tx, pty_rx) = mpsc::channel::<SshToUi>(UI_EVENT_CHANNEL_CAPACITY);

    let (exe, display_name) = shell.resolve();
    let title = display_name.to_string();

    let _ = std::thread::Builder::new()
        .name("rustyterm-local-pty".to_string())
        .spawn(move || {
            let pty_system = native_pty_system();
            let pair = match pty_system.openpty(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            }) {
                Ok(p) => p,
                Err(err) => {
                    send_ui(
                        &pty_tx,
                        &egui_ctx,
                        SshToUi::StatusChanged(ConnectionState::Error(format!(
                            "Failed to open ConPTY: {err}"
                        ))),
                    );
                    return;
                }
            };

            let mut cmd = CommandBuilder::new(exe);
            if let Some(home) =
                std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
            {
                cmd.cwd(home);
            }
            cmd.env("TERM", "xterm-256color");

            let mut child = match pair.slave.spawn_command(cmd) {
                Ok(c) => c,
                Err(err) => {
                    send_ui(
                        &pty_tx,
                        &egui_ctx,
                        SshToUi::StatusChanged(ConnectionState::Error(format!(
                            "Failed to launch '{exe}': {err}"
                        ))),
                    );
                    return;
                }
            };

            // Drop slave handle immediately so EOF propagates cleanly when child exits
            drop(pair.slave);

            let mut reader = match pair.master.try_clone_reader() {
                Ok(r) => r,
                Err(err) => {
                    let _ = child.kill();
                    send_ui(
                        &pty_tx,
                        &egui_ctx,
                        SshToUi::StatusChanged(ConnectionState::Error(format!(
                            "Failed to open PTY reader: {err}"
                        ))),
                    );
                    return;
                }
            };

            let mut writer = match pair.master.take_writer() {
                Ok(w) => w,
                Err(err) => {
                    let _ = child.kill();
                    send_ui(
                        &pty_tx,
                        &egui_ctx,
                        SshToUi::StatusChanged(ConnectionState::Error(format!(
                            "Failed to open PTY writer: {err}"
                        ))),
                    );
                    return;
                }
            };

            send_ui(
                &pty_tx,
                &egui_ctx,
                SshToUi::StatusChanged(ConnectionState::Connected(format!(
                    "Local ({display_name})"
                ))),
            );

            // Dedicated streaming reader thread
            let stopped = Arc::new(AtomicBool::new(false));
            let reader_stopped = Arc::clone(&stopped);
            let reader_tx = pty_tx.clone();
            let reader_ctx = egui_ctx.clone();
            let _ = std::thread::Builder::new()
                .name("rustyterm-local-pty-reader".to_string())
                .spawn(move || {
                    let mut buf = [0u8; 4096];
                    loop {
                        match reader.read(&mut buf) {
                            Ok(0) | Err(_) => {
                                if !reader_stopped.load(Ordering::SeqCst) {
                                    send_ui(
                                        &reader_tx,
                                        &reader_ctx,
                                        SshToUi::StatusChanged(ConnectionState::Disconnected),
                                    );
                                }
                                break;
                            }
                            Ok(n) => {
                                if !send_ui_cancellable(
                                    &reader_tx,
                                    &reader_ctx,
                                    SshToUi::TerminalData(buf[..n].to_vec()),
                                    &reader_stopped,
                                ) {
                                    break;
                                }
                            }
                        }
                    }
                });

            // Command loop: write keyboard input, resize ConPTY, or terminate cleanly
            while let Some(cmd) = ui_rx.blocking_recv() {
                match cmd {
                    UiToSsh::SendInput(bytes) => {
                        if writer.write_all(&bytes).is_err() || writer.flush().is_err() {
                            break;
                        }
                    }
                    UiToSsh::Resize { cols, rows } => {
                        let _ = pair.master.resize(PtySize {
                            rows: (rows as u16).max(1),
                            cols: (cols as u16).max(1),
                            pixel_width: 0,
                            pixel_height: 0,
                        });
                    }
                    UiToSsh::Disconnect => {
                        break;
                    }
                    _ => {}
                }
            }

            // Mark stopped first so reader thread emits no trailing events to UI
            stopped.store(true, Ordering::SeqCst);
            let _ = child.kill();
            let _ = child.wait();
            drop(writer);
            drop(pair.master);
        });

    (ui_tx, pty_rx, title)
}
