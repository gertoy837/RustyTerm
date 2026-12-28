use crate::config::{self, KnownHostStatus};
use anyhow::{anyhow, Context, Result};
use eframe::egui;
use russh::client::{self, Handle};
use russh::keys::{load_secret_key, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{ChannelMsg, Disconnect};
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::OpenFlags;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{self, Receiver, Sender, UnboundedReceiver, UnboundedSender};
use tokio::sync::{oneshot, Notify};
use zeroize::Zeroize;

pub const UI_EVENT_CHANNEL_CAPACITY: usize = 256;

#[derive(Clone)]
pub enum AuthConfig {
    Password(String),
    PrivateKey {
        path: String,
        passphrase: Option<String>,
    },
}

impl std::fmt::Debug for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthConfig::Password(_) => f.debug_tuple("Password").field(&"[REDACTED]").finish(),
            AuthConfig::PrivateKey { path, passphrase } => f
                .debug_struct("PrivateKey")
                .field("path", path)
                .field(
                    "passphrase",
                    &passphrase.as_ref().map(|_| "[REDACTED]"),
                )
                .finish(),
        }
    }
}

impl Drop for AuthConfig {
    fn drop(&mut self) {
        match self {
            AuthConfig::Password(pw) => pw.zeroize(),
            AuthConfig::PrivateKey { passphrase, .. } => {
                if let Some(p) = passphrase {
                    p.zeroize();
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct JumpHostConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthConfig,
}

#[derive(Debug, Clone)]
pub struct ConnectRequest {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthConfig,
    pub jump_host: Option<JumpHostConfig>,
    pub cols: u32,
    pub rows: u32,
}

#[derive(Debug, Clone)]
pub enum UiToSsh {
    Connect(ConnectRequest),
    Disconnect,
    SendInput(Vec<u8>),
    Resize { cols: u32, rows: u32 },
    SftpListDir(String),
    SftpUpload {
        local_path: PathBuf,
        remote_path: String,
    },
    SftpDownload {
        remote_path: String,
        local_path: PathBuf,
    },
    CancelSftpTransfer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    Connecting(String),
    Connected(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct SftpEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub permissions: Option<u32>,
}

pub struct HostKeyPrompt {
    pub host_port: String,
    pub key_type: String,
    pub fingerprint: String,
    pub responder: oneshot::Sender<bool>,
}

#[derive(Debug, Clone)]
pub struct HostKeyMismatchAlert {
    pub host_port: String,
    pub key_type: String,
    pub expected_fingerprint: String,
    pub actual_fingerprint: String,
}

pub enum SshToUi {
    StatusChanged(ConnectionState),
    TerminalData(Vec<u8>),
    SftpDirListing {
        path: String,
        entries: Vec<SftpEntry>,
    },
    SftpProgress {
        filename: String,
        transferred: u64,
        total: u64,
    },
    SftpMessage(String),
    SftpError(String),
    HostKeyPrompt(HostKeyPrompt),
    HostKeyMismatch(HostKeyMismatchAlert),
}

struct SshClientHandler {
    host_port: String,
    ssh_tx: Sender<SshToUi>,
    ctx: egui::Context,
}

impl client::Handler for SshClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let pub_key = server_public_key.public_key();
        let key_type = pub_key.algorithm().as_str().to_string();
        let fingerprint = pub_key.fingerprint(HashAlg::Sha256).to_string();

        match config::check_known_host(&self.host_port, &key_type, &fingerprint) {
            KnownHostStatus::Trusted => Ok(true),
            KnownHostStatus::Mismatch {
                expected_fingerprint,
            } => {
                send_ui(
                    &self.ssh_tx,
                    &self.ctx,
                    SshToUi::HostKeyMismatch(HostKeyMismatchAlert {
                        host_port: self.host_port.clone(),
                        key_type,
                        expected_fingerprint,
                        actual_fingerprint: fingerprint,
                    }),
                )
                .await;
                Ok(false)
            }
            KnownHostStatus::Unknown => {
                let (tx, rx) = oneshot::channel::<bool>();
                send_ui(
                    &self.ssh_tx,
                    &self.ctx,
                    SshToUi::HostKeyPrompt(HostKeyPrompt {
                        host_port: self.host_port.clone(),
                        key_type: key_type.clone(),
                        fingerprint: fingerprint.clone(),
                        responder: tx,
                    }),
                )
                .await;

                match rx.await {
                    Ok(true) => {
                        let _ = config::save_known_host(&self.host_port, &key_type, &fingerprint);
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
        }
    }
}

static SHARED_RT: OnceLock<tokio::runtime::Handle> = OnceLock::new();

fn shared_runtime() -> &'static tokio::runtime::Handle {
    SHARED_RT.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("rustyterm-tokio-rt".to_string())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("Failed to create shared Tokio runtime");
                let _ = tx.send(rt.handle().clone());
                rt.block_on(std::future::pending::<()>());
            })
            .expect("Failed to spawn shared Tokio runtime thread");
        rx.recv().expect("Shared Tokio runtime failed to start")
    })
}

/// Spawns an async SSH/SFTP worker task on the single shared Tokio runtime
/// so opening many tabs never spawns extra OS threads or runtimes.
pub fn spawn_ssh_worker(
    egui_ctx: egui::Context,
) -> (UnboundedSender<UiToSsh>, Receiver<SshToUi>) {
    let (ui_tx, ui_rx) = mpsc::unbounded_channel::<UiToSsh>();
    let (ssh_tx, ssh_rx) = mpsc::channel::<SshToUi>(UI_EVENT_CHANNEL_CAPACITY);

    shared_runtime().spawn(worker_loop(ui_rx, ssh_tx, egui_ctx));

    (ui_tx, ssh_rx)
}

async fn send_ui(tx: &Sender<SshToUi>, ctx: &egui::Context, msg: SshToUi) {
    let _ = tx.send(msg).await;
    ctx.request_repaint();
}

async fn worker_loop(
    mut ui_rx: UnboundedReceiver<UiToSsh>,
    ssh_tx: Sender<SshToUi>,
    ctx: egui::Context,
) {
    let mut pending_connect: Option<ConnectRequest> = None;

    loop {
        let req = if let Some(next_req) = pending_connect.take() {
            next_req
        } else {
            match ui_rx.recv().await {
                Some(UiToSsh::Connect(req)) => req,
                Some(UiToSsh::Disconnect) => {
                    send_ui(
                        &ssh_tx,
                        &ctx,
                        SshToUi::StatusChanged(ConnectionState::Disconnected),
                    )
                    .await;
                    continue;
                }
                Some(_) => continue,
                None => break,
            }
        };

        let label = format!("{}@{}:{}", req.username, req.host, req.port);
        send_ui(
            &ssh_tx,
            &ctx,
            SshToUi::StatusChanged(ConnectionState::Connecting(label.clone())),
        )
        .await;

        match establish_session(&req, &ssh_tx, &ctx).await {
            Ok((jump_session, session, channel)) => {
                send_ui(
                    &ssh_tx,
                    &ctx,
                    SshToUi::StatusChanged(ConnectionState::Connected(label)),
                )
                .await;
                pending_connect =
                    run_active_session(jump_session, session, channel, &mut ui_rx, &ssh_tx, &ctx)
                        .await;
            }
            Err(err) => {
                send_ui(
                    &ssh_tx,
                    &ctx,
                    SshToUi::StatusChanged(ConnectionState::Error(format!("{err:#}"))),
                )
                .await;
            }
        }
    }
}

async fn authenticate_session(
    session: &mut Handle<SshClientHandler>,
    username: &str,
    auth: &AuthConfig,
) -> Result<()> {
    match auth {
        AuthConfig::Password(password) => {
            if password.is_empty() {
                let mut authed = false;

                // 1. Try `none` authentication (Tailscale SSH / passwordless)
                if let Ok(res) = session.authenticate_none(username).await {
                    if res.success() {
                        authed = true;
                    }
                }

                // 2. Fallback: auto-detect default local SSH keys (~/.ssh/id_ed25519, id_ecdsa, id_rsa)
                if !authed {
                    if let Some(home) =
                        std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
                    {
                        let ssh_dir = PathBuf::from(home).join(".ssh");
                        let rsa_hash = session
                            .best_supported_rsa_hash()
                            .await
                            .ok()
                            .flatten()
                            .flatten();
                        for key_name in ["id_ed25519", "id_ecdsa", "id_rsa"] {
                            let key_path = ssh_dir.join(key_name);
                            if !key_path.is_file() {
                                continue;
                            }
                            if let Ok(key_pair) = load_secret_key(&key_path, None) {
                                let key_with_alg =
                                    PrivateKeyWithHashAlg::new(Arc::new(key_pair), rsa_hash);
                                if let Ok(res) = session
                                    .authenticate_publickey(username, key_with_alg)
                                    .await
                                {
                                    if res.success() {
                                        authed = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }

                // 3. Final fallback: empty password auth
                if !authed {
                    let auth_res = session
                        .authenticate_password(username, "")
                        .await
                        .context("Passwordless authentication error")?;
                    if !auth_res.success() {
                        return Err(anyhow!(
                            "Authentication failed (Tailscale SSH / none, default local SSH keys, and empty password were rejected)"
                        ));
                    }
                }
            } else {
                let auth_res = session
                    .authenticate_password(username, password)
                    .await
                    .context("Password authentication error")?;
                if !auth_res.success() {
                    return Err(anyhow!(
                        "Authentication failed (invalid username or password)"
                    ));
                }
            }
        }
        AuthConfig::PrivateKey { path, passphrase } => {
            let pass_ref = passphrase.as_deref().filter(|p| !p.is_empty());
            let key_pair = load_secret_key(path, pass_ref)
                .with_context(|| format!("Failed to load private key from '{path}'"))?;
            let rsa_hash = session
                .best_supported_rsa_hash()
                .await
                .context("Failed to negotiate RSA hash algorithm")?
                .flatten();
            let key_with_alg = PrivateKeyWithHashAlg::new(Arc::new(key_pair), rsa_hash);
            let auth_res = session
                .authenticate_publickey(username, key_with_alg)
                .await
                .context("Public key authentication error")?;
            if !auth_res.success() {
                return Err(anyhow!("Public key authentication was rejected by server"));
            }
        }
    }
    Ok(())
}

async fn establish_session(
    req: &ConnectRequest,
    ssh_tx: &Sender<SshToUi>,
    ctx: &egui::Context,
) -> Result<(
    Option<Handle<SshClientHandler>>,
    Handle<SshClientHandler>,
    russh::Channel<client::Msg>,
)> {
    let mut cfg = client::Config::default();
    cfg.nodelay = true;
    cfg.keepalive_interval = Some(Duration::from_secs(30));
    cfg.keepalive_max = 3;
    cfg.inactivity_timeout = None;
    let config = Arc::new(cfg);

    let (jump_session, mut session) = if let Some(jump) = &req.jump_host {
        // 1. Connect & authenticate to Jump Host (Bastion)
        let jump_addr = (jump.host.as_str(), jump.port);
        let jump_stream =
            tokio::time::timeout(Duration::from_secs(15), TcpStream::connect(jump_addr))
                .await
                .with_context(|| {
                    format!(
                        "Jump host {}:{} timed out after 15 seconds",
                        jump.host, jump.port
                    )
                })?
                .with_context(|| {
                    format!("Failed to connect to jump host {}:{}", jump.host, jump.port)
                })?;
        let _ = jump_stream.set_nodelay(true);

        let jump_handler = SshClientHandler {
            host_port: format!("{}:{}", jump.host, jump.port),
            ssh_tx: ssh_tx.clone(),
            ctx: ctx.clone(),
        };
        let mut jump_handle = client::connect_stream(Arc::clone(&config), jump_stream, jump_handler)
            .await
            .with_context(|| {
                format!(
                    "SSH handshake failed for jump host {}:{}",
                    jump.host, jump.port
                )
            })?;

        authenticate_session(&mut jump_handle, &jump.username, &jump.auth)
            .await
            .with_context(|| {
                format!("Authentication failed on jump host {}@{}", jump.username, jump.host)
            })?;

        // 2. Open direct-tcpip tunnel through Jump Host to target VM
        let tunnel = jump_handle
            .channel_open_direct_tcpip(
                req.host.clone(),
                req.port as u32,
                "127.0.0.1".to_string(),
                0,
            )
            .await
            .with_context(|| {
                format!(
                    "Jump host {} failed to forward TCP to {}:{}",
                    jump.host, req.host, req.port
                )
            })?;

        // 3. Run target SSH handshake over the forwarded tunnel stream
        let target_handler = SshClientHandler {
            host_port: format!("{}:{}", req.host, req.port),
            ssh_tx: ssh_tx.clone(),
            ctx: ctx.clone(),
        };
        let target_session = client::connect_stream(config, tunnel.into_stream(), target_handler)
            .await
            .with_context(|| {
                format!(
                    "SSH handshake failed for {}:{} via jump host {}",
                    req.host, req.port, jump.host
                )
            })?;

        (Some(jump_handle), target_session)
    } else {
        let addr = (req.host.as_str(), req.port);
        let stream = tokio::time::timeout(Duration::from_secs(15), TcpStream::connect(addr))
            .await
            .context("Connection timed out after 15 seconds")?
            .with_context(|| format!("Failed to connect to {}:{}", req.host, req.port))?;
        let _ = stream.set_nodelay(true);

        let handler = SshClientHandler {
            host_port: format!("{}:{}", req.host, req.port),
            ssh_tx: ssh_tx.clone(),
            ctx: ctx.clone(),
        };

        let target_session = client::connect_stream(config, stream, handler)
            .await
            .with_context(|| format!("SSH handshake failed for {}:{}", req.host, req.port))?;
        (None, target_session)
    };

    authenticate_session(&mut session, &req.username, &req.auth).await?;

    let channel = session
        .channel_open_session()
        .await
        .context("Failed to open SSH session channel")?;

    let cols = req.cols.max(1);
    let rows = req.rows.max(1);
    channel
        .request_pty(false, "xterm-256color", cols, rows, 0, 0, &[])
        .await
        .context("Failed to request xterm-256color PTY")?;

    channel
        .request_shell(false)
        .await
        .context("Failed to start remote shell")?;

    Ok((jump_session, session, channel))
}

struct TransferCancelToken {
    cancelled: AtomicBool,
    notify: Notify,
}

impl TransferCancelToken {
    fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            notify: Notify::new(),
        }
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

async fn run_active_session(
    jump_session: Option<Handle<SshClientHandler>>,
    session: Handle<SshClientHandler>,
    mut channel: russh::Channel<client::Msg>,
    ui_rx: &mut UnboundedReceiver<UiToSsh>,
    ssh_tx: &Sender<SshToUi>,
    ctx: &egui::Context,
) -> Option<ConnectRequest> {
    let session = Arc::new(session);
    let mut sftp: Option<SftpSession> = None;
    let mut reconnect_req: Option<ConnectRequest> = None;
    let mut active_transfers: Vec<(tokio::task::AbortHandle, Arc<TransferCancelToken>)> =
        Vec::new();

    let cancel_transfers =
        |transfers: &mut Vec<(tokio::task::AbortHandle, Arc<TransferCancelToken>)>| {
            for (_handle, token) in transfers.drain(..) {
                token.cancel();
            }
        };

    loop {
        tokio::select! {
            channel_msg = channel.wait() => {
                match channel_msg {
                    Some(ChannelMsg::Data { data }) => {
                        send_ui(ssh_tx, ctx, SshToUi::TerminalData(data.to_vec())).await;
                    }
                    Some(ChannelMsg::ExtendedData { data, .. }) => {
                        send_ui(ssh_tx, ctx, SshToUi::TerminalData(data.to_vec())).await;
                    }
                    Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                        cancel_transfers(&mut active_transfers);
                        send_ui(
                            ssh_tx,
                            ctx,
                            SshToUi::StatusChanged(ConnectionState::Disconnected),
                        )
                        .await;
                        break;
                    }
                    _ => {}
                }
            }
            ui_msg = ui_rx.recv() => {
                match ui_msg {
                    Some(UiToSsh::SendInput(bytes)) => {
                        if let Err(err) = channel.data(&bytes[..]).await {
                            cancel_transfers(&mut active_transfers);
                            send_ui(
                                ssh_tx,
                                ctx,
                                SshToUi::StatusChanged(ConnectionState::Error(format!(
                                    "Send error: {err}"
                                ))),
                            )
                            .await;
                            break;
                        }
                    }
                    Some(UiToSsh::Resize { cols, rows }) => {
                        let _ = channel.window_change(cols.max(1), rows.max(1), 0, 0).await;
                    }
                    Some(UiToSsh::Disconnect) => {
                        cancel_transfers(&mut active_transfers);
                        let _ = channel.eof().await;
                        let _ = session
                            .disconnect(Disconnect::ByApplication, "User disconnected", "en")
                            .await;
                        send_ui(
                            ssh_tx,
                            ctx,
                            SshToUi::StatusChanged(ConnectionState::Disconnected),
                        )
                        .await;
                        break;
                    }
                    Some(UiToSsh::Connect(new_req)) => {
                        cancel_transfers(&mut active_transfers);
                        let _ = session
                            .disconnect(Disconnect::ByApplication, "Switching host", "en")
                            .await;
                        reconnect_req = Some(new_req);
                        break;
                    }
                    Some(UiToSsh::SftpListDir(path)) => {
                        handle_sftp_list(&session, &mut sftp, &path, ssh_tx, ctx).await;
                    }
                    Some(UiToSsh::SftpUpload { local_path, remote_path }) => {
                        active_transfers.retain(|(h, _)| !h.is_finished());
                        let sess = Arc::clone(&session);
                        let tx = ssh_tx.clone();
                        let ui_ctx = ctx.clone();
                        let cancel = Arc::new(TransferCancelToken::new());
                        let cancel_clone = Arc::clone(&cancel);
                        let handle = tokio::spawn(async move {
                            handle_sftp_upload_async(
                                sess,
                                local_path,
                                remote_path,
                                tx,
                                ui_ctx,
                                cancel_clone,
                            )
                            .await;
                        })
                        .abort_handle();
                        active_transfers.push((handle, cancel));
                    }
                    Some(UiToSsh::SftpDownload { remote_path, local_path }) => {
                        active_transfers.retain(|(h, _)| !h.is_finished());
                        let sess = Arc::clone(&session);
                        let tx = ssh_tx.clone();
                        let ui_ctx = ctx.clone();
                        let cancel = Arc::new(TransferCancelToken::new());
                        let cancel_clone = Arc::clone(&cancel);
                        let handle = tokio::spawn(async move {
                            handle_sftp_download_async(
                                sess,
                                remote_path,
                                local_path,
                                tx,
                                ui_ctx,
                                cancel_clone,
                            )
                            .await;
                        })
                        .abort_handle();
                        active_transfers.push((handle, cancel));
                    }
                    Some(UiToSsh::CancelSftpTransfer) => {
                        cancel_transfers(&mut active_transfers);
                    }
                    None => {
                        for (handle, token) in active_transfers.drain(..) {
                            token.cancel();
                            handle.abort();
                        }
                        let _ = session
                            .disconnect(Disconnect::ByApplication, "Tab closed", "en")
                            .await;
                        break;
                    }
                }
            }
        }
    }

    // Cleanly disconnect jump host session (if any) when target session ends
    if let Some(jump) = jump_session {
        let _ = jump
            .disconnect(Disconnect::ByApplication, "Tunnel closed", "en")
            .await;
    }

    reconnect_req
}

async fn open_sftp_session(session: &Handle<SshClientHandler>) -> Result<SftpSession> {
    let ch = session
        .channel_open_session()
        .await
        .context("Failed to open SFTP channel")?;
    ch.request_subsystem(true, "sftp")
        .await
        .context("Failed to request SFTP subsystem")?;
    SftpSession::new(ch.into_stream())
        .await
        .context("Failed to initialize SFTP session")
}

async fn ensure_sftp<'a>(
    session: &Handle<SshClientHandler>,
    sftp_slot: &'a mut Option<SftpSession>,
) -> Result<&'a SftpSession> {
    if sftp_slot.is_none() {
        let client = open_sftp_session(session).await?;
        *sftp_slot = Some(client);
    }
    sftp_slot
        .as_ref()
        .ok_or_else(|| anyhow!("SFTP session was not initialized"))
}

async fn handle_sftp_list(
    session: &Handle<SshClientHandler>,
    sftp_slot: &mut Option<SftpSession>,
    requested_path: &str,
    ssh_tx: &Sender<SshToUi>,
    ctx: &egui::Context,
) {
    let sftp = match ensure_sftp(session, sftp_slot).await {
        Ok(s) => s,
        Err(err) => {
            send_ui(ssh_tx, ctx, SshToUi::SftpError(format!("{err:#}"))).await;
            return;
        }
    };

    let target = if requested_path.trim().is_empty() {
        ".".to_string()
    } else {
        requested_path.trim().to_string()
    };

    let resolved_path = sftp
        .canonicalize(&target)
        .await
        .unwrap_or_else(|_| target.clone());

    match sftp.read_dir(&resolved_path).await {
        Ok(dir) => {
            let mut entries: Vec<SftpEntry> = dir
                .into_iter()
                .filter_map(|entry| {
                    let name = entry.file_name();
                    if name == "." || name == ".." {
                        return None;
                    }
                    let meta = entry.metadata();
                    let is_dir = meta.is_dir();
                    let size = meta.size.unwrap_or(0);
                    let permissions = meta.permissions;
                    Some(SftpEntry {
                        name,
                        is_dir,
                        size,
                        permissions,
                    })
                })
                .collect();

            entries.sort_by(|a, b| {
                b.is_dir
                    .cmp(&a.is_dir)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });

            send_ui(
                ssh_tx,
                ctx,
                SshToUi::SftpDirListing {
                    path: resolved_path,
                    entries,
                },
            )
            .await;
        }
        Err(err) => {
            *sftp_slot = None;
            send_ui(
                ssh_tx,
                ctx,
                SshToUi::SftpError(format!("Failed to list '{}': {err}", resolved_path)),
            )
            .await;
        }
    }
}

async fn handle_sftp_upload_async(
    session: Arc<Handle<SshClientHandler>>,
    local_path: PathBuf,
    remote_path: String,
    ssh_tx: Sender<SshToUi>,
    ctx: egui::Context,
    cancel: Arc<TransferCancelToken>,
) {
    let filename = local_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| remote_path.clone());

    let sftp = match open_sftp_session(&session).await {
        Ok(s) => s,
        Err(err) => {
            send_ui(&ssh_tx, &ctx, SshToUi::SftpError(format!("{err:#}"))).await;
            return;
        }
    };

    let mut local_file = match tokio::fs::File::open(&local_path).await {
        Ok(f) => f,
        Err(err) => {
            send_ui(
                &ssh_tx,
                &ctx,
                SshToUi::SftpError(format!(
                    "Cannot open local file '{}': {err}",
                    local_path.display()
                )),
            )
            .await;
            return;
        }
    };
    let total = local_file.metadata().await.map(|m| m.len()).unwrap_or(0);

    let mut remote_file = match sftp
        .open_with_flags(
            &remote_path,
            OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
        )
        .await
    {
        Ok(f) => f,
        Err(err) => {
            send_ui(
                &ssh_tx,
                &ctx,
                SshToUi::SftpError(format!("Cannot create remote file '{remote_path}': {err}")),
            )
            .await;
            return;
        }
    };

    let mut buf = vec![0u8; 64 * 1024];
    let mut transferred: u64 = 0;
    let mut last_report = Instant::now();
    send_ui(
        &ssh_tx,
        &ctx,
        SshToUi::SftpProgress {
            filename: filename.clone(),
            transferred: 0,
            total,
        },
    )
    .await;

    loop {
        if cancel.is_cancelled() {
            drop(remote_file);
            let _ = sftp.remove_file(&remote_path).await;
            send_ui(
                &ssh_tx,
                &ctx,
                SshToUi::SftpMessage(format!("Upload cancelled: {filename}")),
            )
            .await;
            return;
        }

        let read_res = tokio::select! {
            _ = cancel.notify.notified() => {
                drop(remote_file);
                let _ = sftp.remove_file(&remote_path).await;
                send_ui(
                    &ssh_tx,
                    &ctx,
                    SshToUi::SftpMessage(format!("Upload cancelled: {filename}")),
                )
                .await;
                return;
            }
            res = local_file.read(&mut buf) => res,
        };

        match read_res {
            Ok(0) => break,
            Ok(n) => {
                let write_res = tokio::select! {
                    _ = cancel.notify.notified() => {
                        drop(remote_file);
                        let _ = sftp.remove_file(&remote_path).await;
                        send_ui(
                            &ssh_tx,
                            &ctx,
                            SshToUi::SftpMessage(format!("Upload cancelled: {filename}")),
                        )
                        .await;
                        return;
                    }
                    res = remote_file.write_all(&buf[..n]) => res,
                };
                if let Err(err) = write_res {
                    send_ui(
                        &ssh_tx,
                        &ctx,
                        SshToUi::SftpError(format!("Upload failed: {err}")),
                    )
                    .await;
                    return;
                }
                transferred += n as u64;
                if last_report.elapsed() >= Duration::from_millis(100) {
                    last_report = Instant::now();
                    send_ui(
                        &ssh_tx,
                        &ctx,
                        SshToUi::SftpProgress {
                            filename: filename.clone(),
                            transferred,
                            total,
                        },
                    )
                    .await;
                }
            }
            Err(err) => {
                send_ui(
                    &ssh_tx,
                    &ctx,
                    SshToUi::SftpError(format!("Upload read failed: {err}")),
                )
                .await;
                return;
            }
        }
    }

    if let Err(err) = remote_file.flush().await {
        send_ui(
            &ssh_tx,
            &ctx,
            SshToUi::SftpError(format!("Upload flush failed: {err}")),
        )
        .await;
        return;
    }

    send_ui(
        &ssh_tx,
        &ctx,
        SshToUi::SftpMessage(format!("Uploaded {transferred} bytes to {remote_path}")),
    )
    .await;
}

async fn handle_sftp_download_async(
    session: Arc<Handle<SshClientHandler>>,
    remote_path: String,
    local_path: PathBuf,
    ssh_tx: Sender<SshToUi>,
    ctx: egui::Context,
    cancel: Arc<TransferCancelToken>,
) {
    let filename = local_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| remote_path.clone());

    let sftp = match open_sftp_session(&session).await {
        Ok(s) => s,
        Err(err) => {
            send_ui(&ssh_tx, &ctx, SshToUi::SftpError(format!("{err:#}"))).await;
            return;
        }
    };

    let total = sftp
        .metadata(&remote_path)
        .await
        .ok()
        .and_then(|m| m.size)
        .unwrap_or(0);

    let mut remote_file = match sftp.open(&remote_path).await {
        Ok(f) => f,
        Err(err) => {
            send_ui(
                &ssh_tx,
                &ctx,
                SshToUi::SftpError(format!("Cannot open remote file '{remote_path}': {err}")),
            )
            .await;
            return;
        }
    };

    let mut local_file = match tokio::fs::File::create(&local_path).await {
        Ok(f) => f,
        Err(err) => {
            send_ui(
                &ssh_tx,
                &ctx,
                SshToUi::SftpError(format!(
                    "Cannot create local file '{}': {err}",
                    local_path.display()
                )),
            )
            .await;
            return;
        }
    };

    let mut buf = vec![0u8; 64 * 1024];
    let mut transferred: u64 = 0;
    let mut last_report = Instant::now();
    send_ui(
        &ssh_tx,
        &ctx,
        SshToUi::SftpProgress {
            filename: filename.clone(),
            transferred: 0,
            total,
        },
    )
    .await;

    loop {
        if cancel.is_cancelled() {
            drop(local_file);
            let _ = tokio::fs::remove_file(&local_path).await;
            send_ui(
                &ssh_tx,
                &ctx,
                SshToUi::SftpMessage(format!("Download cancelled: {filename}")),
            )
            .await;
            return;
        }

        let read_res = tokio::select! {
            _ = cancel.notify.notified() => {
                drop(local_file);
                let _ = tokio::fs::remove_file(&local_path).await;
                send_ui(
                    &ssh_tx,
                    &ctx,
                    SshToUi::SftpMessage(format!("Download cancelled: {filename}")),
                )
                .await;
                return;
            }
            res = remote_file.read(&mut buf) => res,
        };

        match read_res {
            Ok(0) => break,
            Ok(n) => {
                if let Err(err) = local_file.write_all(&buf[..n]).await {
                    drop(local_file);
                    let _ = tokio::fs::remove_file(&local_path).await;
                    send_ui(
                        &ssh_tx,
                        &ctx,
                        SshToUi::SftpError(format!("Download write failed: {err}")),
                    )
                    .await;
                    return;
                }
                transferred += n as u64;
                if last_report.elapsed() >= Duration::from_millis(100) {
                    last_report = Instant::now();
                    send_ui(
                        &ssh_tx,
                        &ctx,
                        SshToUi::SftpProgress {
                            filename: filename.clone(),
                            transferred,
                            total,
                        },
                    )
                    .await;
                }
            }
            Err(err) => {
                drop(local_file);
                let _ = tokio::fs::remove_file(&local_path).await;
                send_ui(
                    &ssh_tx,
                    &ctx,
                    SshToUi::SftpError(format!("Download failed: {err}")),
                )
                .await;
                return;
            }
        }
    }

    if let Err(err) = local_file.flush().await {
        drop(local_file);
        let _ = tokio::fs::remove_file(&local_path).await;
        send_ui(
            &ssh_tx,
            &ctx,
            SshToUi::SftpError(format!("Download flush failed: {err}")),
        )
        .await;
        return;
    }

    send_ui(
        &ssh_tx,
        &ctx,
        SshToUi::SftpMessage(format!(
            "Downloaded {transferred} bytes to {}",
            local_path.display()
        )),
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_config_debug_redacts_secrets() {
        let pw = AuthConfig::Password("super-secret-password".to_string());
        let dbg_pw = format!("{pw:?}");
        assert!(!dbg_pw.contains("super-secret-password"));
        assert!(dbg_pw.contains("REDACTED"));

        let key = AuthConfig::PrivateKey {
            path: "/home/user/.ssh/id_ed25519".to_string(),
            passphrase: Some("my-passphrase".to_string()),
        };
        let dbg_key = format!("{key:?}");
        assert!(!dbg_key.contains("my-passphrase"));
        assert!(dbg_key.contains("REDACTED"));
    }
}
