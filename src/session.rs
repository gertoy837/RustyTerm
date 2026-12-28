use crate::app::SCROLLBACK_LEN;
use crate::config::HostProfile;
use crate::local_pty::{spawn_local_pty_worker, LocalShell};
use crate::ssh::{
    spawn_ssh_worker, ConnectRequest, ConnectionState, HostKeyMismatchAlert, HostKeyPrompt,
    SftpEntry, SshToUi, UiToSsh,
};
use eframe::egui::{self, Vec2};
use tokio::sync::mpsc::{Receiver, UnboundedSender};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Ssh,
    Local(LocalShell),
}

pub struct TabSession {
    pub id: u64,
    pub title: String,
    pub kind: SessionKind,
    pub profile_id: Option<String>,
    pub(crate) to_ssh: UnboundedSender<UiToSsh>,
    from_ssh: Receiver<SshToUi>,
    pub(crate) conn_state: ConnectionState,
    pub(crate) last_connect_req: Option<ConnectRequest>,
    pub(crate) has_session_output: bool,

    pub(crate) parser: vt100::Parser,
    pub(crate) term_cols: u16,
    pub(crate) term_rows: u16,
    pub(crate) pty_cols: u16,
    pub(crate) pty_rows: u16,
    pub(crate) scroll_offset: usize,
    pub(crate) last_input_time: f64,

    pub(crate) sftp_path: String,
    pub(crate) sftp_path_input: String,
    pub(crate) sftp_entries: Vec<SftpEntry>,
    pub(crate) sftp_status: String,
    pub(crate) sftp_loading: bool,
    pub(crate) sftp_progress: Option<(String, u64, u64)>,

    pub(crate) host_key_prompt: Option<HostKeyPrompt>,
    pub(crate) host_key_mismatch: Option<HostKeyMismatchAlert>,

    // Terminal text selection state (ephemeral)
    pub(crate) selection_start: Option<(usize, usize)>,
    pub(crate) selection_end: Option<(usize, usize)>,
    pub(crate) is_selecting_text: bool,
}

impl Drop for TabSession {
    fn drop(&mut self) {
        if let Some(prompt) = self.host_key_prompt.take() {
            let _ = prompt.responder.send(false);
        }
        let _ = self.to_ssh.send(UiToSsh::Disconnect);
    }
}

impl TabSession {
    pub(crate) fn new(id: u64, egui_ctx: &egui::Context) -> Self {
        let (to_ssh, from_ssh) = spawn_ssh_worker(egui_ctx.clone());
        let parser = vt100::Parser::new(24, 80, SCROLLBACK_LEN);

        Self {
            id,
            title: "New Tab".to_string(),
            kind: SessionKind::Ssh,
            profile_id: None,
            to_ssh,
            from_ssh,
            conn_state: ConnectionState::Disconnected,
            last_connect_req: None,
            has_session_output: false,
            parser,
            term_cols: 80,
            term_rows: 24,
            pty_cols: 0,
            pty_rows: 0,
            scroll_offset: 0,
            last_input_time: 0.0,
            sftp_path: ".".to_string(),
            sftp_path_input: ".".to_string(),
            sftp_entries: Vec::new(),
            sftp_status: "Connect to an SSH host to browse files via SFTP.".to_string(),
            sftp_loading: false,
            sftp_progress: None,
            host_key_prompt: None,
            host_key_mismatch: None,
            selection_start: None,
            selection_end: None,
            is_selecting_text: false,
        }
    }

    pub(crate) fn new_local(
        id: u64,
        egui_ctx: &egui::Context,
        shell: LocalShell,
        cols: u16,
        rows: u16,
    ) -> Self {
        let (to_ssh, from_ssh, title) =
            spawn_local_pty_worker(egui_ctx.clone(), shell, cols, rows);
        let parser = vt100::Parser::new(rows.max(5), cols.max(20), SCROLLBACK_LEN);

        Self {
            id,
            title: title.clone(),
            kind: SessionKind::Local(shell),
            profile_id: None,
            to_ssh,
            from_ssh,
            conn_state: ConnectionState::Connecting(format!("Local ({title})")),
            last_connect_req: None,
            has_session_output: true,
            parser,
            term_cols: cols.max(1),
            term_rows: rows.max(1),
            pty_cols: 0,
            pty_rows: 0,
            scroll_offset: 0,
            last_input_time: 0.0,
            sftp_path: ".".to_string(),
            sftp_path_input: ".".to_string(),
            sftp_entries: Vec::new(),
            sftp_status: String::new(),
            sftp_loading: false,
            sftp_progress: None,
            host_key_prompt: None,
            host_key_mismatch: None,
            selection_start: None,
            selection_end: None,
            is_selecting_text: false,
        }
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selection_start = None;
        self.selection_end = None;
        self.is_selecting_text = false;
    }

    /// Resizes the vt100 grid safely (guarding against vt100 0.15.2 scrollback underflow)
    /// and clears any viewport-relative text selection so highlights never drift out of bounds.
    pub(crate) fn resize_grid(&mut self, new_rows: u16, new_cols: u16) {
        let safe_rows = new_rows.max(1);
        let safe_cols = new_cols.max(1);
        if safe_cols == self.term_cols && safe_rows == self.term_rows {
            return;
        }
        self.term_cols = safe_cols;
        self.term_rows = safe_rows;
        self.clear_selection();

        let saved_scroll = self.scroll_offset;
        if saved_scroll > 0 {
            self.parser.set_scrollback(0);
        }
        self.parser.set_size(safe_rows, safe_cols);
        if saved_scroll > 0 {
            self.parser.set_scrollback(saved_scroll);
            self.scroll_offset = self.parser.screen().scrollback();
        }
    }

    /// Scrolls the vt100 viewport by `lines` (positive = up into scrollback, negative = down)
    /// and clears any non-dragging selection so highlights never float onto unrelated rows.
    pub(crate) fn apply_scroll_delta(&mut self, lines: isize) {
        let new_offset = if lines > 0 {
            self.scroll_offset
                .saturating_add(lines as usize)
                .min(SCROLLBACK_LEN)
        } else {
            self.scroll_offset.saturating_sub((-lines) as usize)
        };
        let prev = self.scroll_offset;
        self.parser.set_scrollback(new_offset);
        self.scroll_offset = self.parser.screen().scrollback();
        if self.scroll_offset != prev && !self.is_selecting_text {
            self.clear_selection();
        }
    }

    pub(crate) fn normalized_selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let (s, e) = (self.selection_start?, self.selection_end?);
        if s <= e {
            Some((s, e))
        } else {
            Some((e, s))
        }
    }

    pub(crate) fn select_word_at(&mut self, row: usize, col: usize) {
        let max_row = self.term_rows as usize;
        let max_col = self.term_cols as usize;
        if max_row == 0 || max_col == 0 || row >= max_row || col >= max_col {
            return;
        }
        let screen = self.parser.screen();
        let cell_char = |c: usize| -> char {
            screen
                .cell(row as u16, c as u16)
                .and_then(|cell| cell.contents().chars().next())
                .unwrap_or(' ')
        };
        let target_ch = cell_char(col);
        let is_sep = |ch: char| ch.is_whitespace() || is_word_delim(ch);
        let target_is_sep = is_sep(target_ch);

        let mut left = col;
        while left > 0 && is_sep(cell_char(left - 1)) == target_is_sep {
            left -= 1;
        }
        let mut right = col;
        while right + 1 < max_col && is_sep(cell_char(right + 1)) == target_is_sep {
            right += 1;
        }
        self.selection_start = Some((row, left));
        self.selection_end = Some((row, right));
        self.is_selecting_text = false;
    }

    pub(crate) fn get_selected_text(&self) -> Option<String> {
        let ((sr, sc), (er, ec)) = self.normalized_selection()?;
        let rows = self.term_rows as usize;
        let cols = self.term_cols as usize;
        if rows == 0 || cols == 0 {
            return None;
        }
        let screen = self.parser.screen();
        let mut lines = Vec::with_capacity(er.saturating_sub(sr) + 1);
        for r in sr..=er.min(rows - 1) {
            let c0 = if r == sr { sc.min(cols - 1) } else { 0 };
            let c1 = if r == er { ec.min(cols - 1) } else { cols - 1 };
            let mut line = String::with_capacity(c1.saturating_sub(c0) + 1);
            for c in c0..=c1 {
                if let Some(cell) = screen.cell(r as u16, c as u16) {
                    let s = cell.contents();
                    if s.is_empty() {
                        line.push(' ');
                    } else {
                        line.push_str(&s);
                    }
                } else {
                    line.push(' ');
                }
            }
            lines.push(line.trim_end().to_string());
        }
        let result = lines.join("\n");
        if result.is_empty() {
            None
        } else {
            Some(result)
        }
    }

    pub(crate) fn is_local(&self) -> bool {
        matches!(self.kind, SessionKind::Local(_))
    }

    pub(crate) fn matches_profile(&self, profile: &HostProfile) -> bool {
        if self.is_local() || matches!(self.conn_state, ConnectionState::Disconnected) {
            return false;
        }
        if self.profile_id.as_deref() == Some(profile.id.as_str()) {
            return true;
        }
        if let Some(req) = &self.last_connect_req {
            return req.host.eq_ignore_ascii_case(&profile.host)
                && req.port == profile.port
                && req.username == profile.username;
        }
        false
    }

    pub(crate) fn is_connected(&self) -> bool {
        matches!(self.conn_state, ConnectionState::Connected(_))
    }

    pub(crate) fn is_connecting(&self) -> bool {
        matches!(self.conn_state, ConnectionState::Connecting(_))
    }

    pub(crate) fn is_empty_new_tab(&self) -> bool {
        self.profile_id.is_none()
            && matches!(self.kind, SessionKind::Ssh)
            && matches!(self.conn_state, ConnectionState::Disconnected)
            && self.last_connect_req.is_none()
            && !self.has_session_output
            && self.title == "New Tab"
    }

    pub(crate) fn start_connect(&mut self, mut req: ConnectRequest, display_title: Option<String>) {
        req.cols = self.term_cols as u32;
        req.rows = self.term_rows as u32;
        let target_label = format!("{}@{}:{}", req.username, req.host, req.port);
        self.title = display_title.unwrap_or_else(|| format!("{}@{}", req.username, req.host));
        self.conn_state = ConnectionState::Connecting(target_label);
        self.last_connect_req = Some(req.clone());
        self.has_session_output = false;
        self.scroll_offset = 0;
        let safe_rows = self.term_rows.max(2);
        let safe_cols = self.term_cols.max(2);
        self.parser = vt100::Parser::new(safe_rows, safe_cols, SCROLLBACK_LEN);
        self.host_key_mismatch = None;
        self.clear_selection();
        let _ = self.to_ssh.send(UiToSsh::Connect(req));
    }

    pub(crate) fn reconnect(&mut self, egui_ctx: &egui::Context) {
        match self.kind {
            SessionKind::Ssh => {
                if let Some(req) = self.last_connect_req.clone() {
                    let title = Some(self.title.clone());
                    self.start_connect(req, title);
                }
            }
            SessionKind::Local(shell) => {
                let _ = self.to_ssh.send(UiToSsh::Disconnect);
                let (to_ssh, from_ssh, title) = spawn_local_pty_worker(
                    egui_ctx.clone(),
                    shell,
                    self.term_cols,
                    self.term_rows,
                );
                self.to_ssh = to_ssh;
                self.from_ssh = from_ssh;
                self.title = title.clone();
                self.conn_state = ConnectionState::Connecting(format!("Local ({title})"));
                let safe_rows = self.term_rows.max(2);
                let safe_cols = self.term_cols.max(2);
                self.parser = vt100::Parser::new(safe_rows, safe_cols, SCROLLBACK_LEN);
                self.scroll_offset = 0;
            }
        }
    }

    pub(crate) fn disconnect(&mut self) {
        if let Some(prompt) = self.host_key_prompt.take() {
            let _ = prompt.responder.send(false);
        }
        let _ = self.to_ssh.send(UiToSsh::Disconnect);
    }

    /// Disconnects the current SSH or Local PTY session and resets the tab cleanly
    /// back to a fresh "New Tab" Welcome Screen state.
    pub(crate) fn reset_to_welcome(&mut self, egui_ctx: &egui::Context) {
        self.disconnect();
        let (to_ssh, from_ssh) = spawn_ssh_worker(egui_ctx.clone());
        self.to_ssh = to_ssh;
        self.from_ssh = from_ssh;
        self.kind = SessionKind::Ssh;
        self.profile_id = None;
        self.title = "New Tab".to_string();
        self.conn_state = ConnectionState::Disconnected;
        self.last_connect_req = None;
        self.has_session_output = false;
        let safe_rows = self.term_rows.max(2);
        let safe_cols = self.term_cols.max(2);
        self.parser = vt100::Parser::new(safe_rows, safe_cols, SCROLLBACK_LEN);
        self.pty_cols = 0;
        self.pty_rows = 0;
        self.scroll_offset = 0;
        self.sftp_path = ".".to_string();
        self.sftp_path_input = ".".to_string();
        self.sftp_entries.clear();
        self.sftp_loading = false;
        self.sftp_progress = None;
        self.sftp_status = "Connect to an SSH host to browse files via SFTP.".to_string();
        self.host_key_mismatch = None;
    }

    pub(crate) fn clear_screen(&mut self) {
        let safe_rows = self.term_rows.max(2);
        let safe_cols = self.term_cols.max(2);
        self.parser = vt100::Parser::new(safe_rows, safe_cols, SCROLLBACK_LEN);
        self.scroll_offset = 0;
        if self.is_connected() {
            let _ = self.to_ssh.send(UiToSsh::SendInput(b"\x0c".to_vec()));
        }
    }

    pub(crate) fn request_sftp_list(&mut self, path: &str) {
        if !self.is_connected() {
            return;
        }
        self.sftp_loading = true;
        self.sftp_status = "Loading directory...".to_string();
        let _ = self.to_ssh.send(UiToSsh::SftpListDir(path.to_string()));
    }

    pub(crate) fn cancel_sftp_transfer(&mut self) {
        if self.is_connected() {
            let _ = self.to_ssh.send(UiToSsh::CancelSftpTransfer);
            self.sftp_status = "Cancelling transfer...".to_string();
        }
    }

    pub(crate) fn send_paste(&mut self, text: &str) {
        if !self.is_connected() || text.is_empty() {
            return;
        }
        let bracketed = self.parser.screen().bracketed_paste();
        let payload = format_paste_bytes(text, bracketed);
        if self.scroll_offset > 0 {
            self.scroll_offset = 0;
            self.parser.set_scrollback(0);
        }
        let _ = self.to_ssh.send(UiToSsh::SendInput(payload));
    }

    pub(crate) fn drain_events(&mut self, sftp_view_active: bool, is_sftp_target: bool) -> (bool, bool) {
        let mut just_connected_active = false;
        let mut refresh_local_fs = false;
        while let Ok(msg) = self.from_ssh.try_recv() {
            match msg {
                SshToUi::StatusChanged(state) => {
                    let just_connected = matches!(state, ConnectionState::Connected(_));
                    let disconnected = matches!(state, ConnectionState::Disconnected);
                    self.conn_state = state;
                    if just_connected {
                        let safe_rows = self.term_rows.max(2);
                        let safe_cols = self.term_cols.max(2);
                        self.parser = vt100::Parser::new(safe_rows, safe_cols, SCROLLBACK_LEN);
                        self.pty_cols = 0;
                        self.pty_rows = 0;
                        self.scroll_offset = 0;
                        self.has_session_output = true;
                        just_connected_active = true;
                        self.sftp_entries.clear();
                        self.sftp_path = ".".to_string();
                        self.sftp_path_input = ".".to_string();
                        self.sftp_status = "Ready".to_string();
                        if sftp_view_active && is_sftp_target && !self.is_local() {
                            self.request_sftp_list(".");
                        }
                    } else if disconnected {
                        self.sftp_loading = false;
                        self.sftp_progress = None;
                        self.sftp_entries.clear();
                        self.sftp_status = "Offline".to_string();
                    }
                }
                SshToUi::TerminalData(bytes) => {
                    self.has_session_output = true;
                    self.parser.process(&bytes);
                    if self.scroll_offset == 0 {
                        self.parser.set_scrollback(0);
                    }
                }
                SshToUi::SftpDirListing { path, entries } => {
                    self.sftp_path = path.clone();
                    self.sftp_path_input = path;
                    self.sftp_entries = entries;
                    self.sftp_loading = false;
                    self.sftp_status = format!("{} items", self.sftp_entries.len());
                }
                SshToUi::SftpProgress {
                    filename,
                    transferred,
                    total,
                } => {
                    self.sftp_loading = true;
                    self.sftp_progress = Some((filename, transferred, total));
                }
                SshToUi::SftpMessage(msg) => {
                    self.sftp_loading = false;
                    self.sftp_progress = None;
                    self.sftp_status = msg;
                    refresh_local_fs = true;
                    let current = self.sftp_path.clone();
                    self.request_sftp_list(&current);
                }
                SshToUi::SftpError(err) => {
                    self.sftp_loading = false;
                    self.sftp_progress = None;
                    self.sftp_status = format!("Error: {err}");
                }
                SshToUi::HostKeyPrompt(prompt) => {
                    self.host_key_prompt = Some(prompt);
                }
                SshToUi::HostKeyMismatch(alert) => {
                    self.host_key_mismatch = Some(alert);
                }
            }
        }
        (just_connected_active, refresh_local_fs)
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SplitDropZone {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SplitDropResult {
    SplitTarget { target_tab_id: u64, zone: SplitDropZone },
    Swap { a_id: u64, b_id: u64 },
    Replace { target_tab_id: u64 },
}

#[derive(Debug, Clone)]
pub(crate) enum SplitNode {
    Leaf(u64),
    Split {
        vertical: bool, // false = Left | Right, true = Top / Bottom
        first: Box<SplitNode>,
        second: Box<SplitNode>,
    },
}

impl SplitNode {
    pub(crate) fn leaf_count(&self) -> usize {
        match self {
            SplitNode::Leaf(_) => 1,
            SplitNode::Split { first, second, .. } => first.leaf_count() + second.leaf_count(),
        }
    }

    pub(crate) fn contains(&self, target_id: u64) -> bool {
        match self {
            SplitNode::Leaf(id) => *id == target_id,
            SplitNode::Split { first, second, .. } => {
                first.contains(target_id) || second.contains(target_id)
            }
        }
    }

    pub(crate) fn first_leaf(&self) -> u64 {
        match self {
            SplitNode::Leaf(id) => *id,
            SplitNode::Split { first, .. } => first.first_leaf(),
        }
    }

    pub(crate) fn collect_rects(&self, area: egui::Rect, gap: f32, out: &mut Vec<(u64, egui::Rect)>) {
        match self {
            SplitNode::Leaf(id) => out.push((*id, area)),
            SplitNode::Split {
                vertical,
                first,
                second,
            } => {
                if *vertical {
                    let half_h = ((area.height() - gap) * 0.5).max(1.0);
                    let bot_y = (area.top() + half_h + gap).min(area.bottom());
                    let bot_h = (area.bottom() - bot_y).max(1.0);
                    let top_rect = egui::Rect::from_min_size(
                        area.min,
                        Vec2::new(area.width().max(1.0), half_h),
                    );
                    let bot_rect = egui::Rect::from_min_size(
                        egui::pos2(area.left(), bot_y),
                        Vec2::new(area.width().max(1.0), bot_h),
                    );
                    first.collect_rects(top_rect, gap, out);
                    second.collect_rects(bot_rect, gap, out);
                } else {
                    let half_w = ((area.width() - gap) * 0.5).max(1.0);
                    let right_x = (area.left() + half_w + gap).min(area.right());
                    let right_w = (area.right() - right_x).max(1.0);
                    let left_rect = egui::Rect::from_min_size(
                        area.min,
                        Vec2::new(half_w, area.height().max(1.0)),
                    );
                    let right_rect = egui::Rect::from_min_size(
                        egui::pos2(right_x, area.top()),
                        Vec2::new(right_w, area.height().max(1.0)),
                    );
                    first.collect_rects(left_rect, gap, out);
                    second.collect_rects(right_rect, gap, out);
                }
            }
        }
    }

    pub(crate) fn split_leaf(&mut self, target_id: u64, new_id: u64, zone: SplitDropZone) -> bool {
        match self {
            SplitNode::Leaf(id) if *id == target_id => {
                let existing = Box::new(SplitNode::Leaf(target_id));
                let added = Box::new(SplitNode::Leaf(new_id));
                *self = match zone {
                    SplitDropZone::Left => SplitNode::Split {
                        vertical: false,
                        first: added,
                        second: existing,
                    },
                    SplitDropZone::Right => SplitNode::Split {
                        vertical: false,
                        first: existing,
                        second: added,
                    },
                    SplitDropZone::Top => SplitNode::Split {
                        vertical: true,
                        first: added,
                        second: existing,
                    },
                    SplitDropZone::Bottom => SplitNode::Split {
                        vertical: true,
                        first: existing,
                        second: added,
                    },
                };
                true
            }
            SplitNode::Leaf(_) => false,
            SplitNode::Split { first, second, .. } => {
                first.split_leaf(target_id, new_id, zone)
                    || second.split_leaf(target_id, new_id, zone)
            }
        }
    }

    pub(crate) fn replace_leaf(&mut self, old_id: u64, new_id: u64) -> bool {
        match self {
            SplitNode::Leaf(id) if *id == old_id => {
                *id = new_id;
                true
            }
            SplitNode::Leaf(_) => false,
            SplitNode::Split { first, second, .. } => {
                first.replace_leaf(old_id, new_id) || second.replace_leaf(old_id, new_id)
            }
        }
    }

    pub(crate) fn swap_leaves(&mut self, a: u64, b: u64) {
        match self {
            SplitNode::Leaf(id) => {
                if *id == a {
                    *id = b;
                } else if *id == b {
                    *id = a;
                }
            }
            SplitNode::Split { first, second, .. } => {
                first.swap_leaves(a, b);
                second.swap_leaves(a, b);
            }
        }
    }

    pub(crate) fn remove_leaf(self, target_id: u64) -> Option<SplitNode> {
        match self {
            SplitNode::Leaf(id) => {
                if id == target_id {
                    None
                } else {
                    Some(SplitNode::Leaf(id))
                }
            }
            SplitNode::Split {
                vertical,
                first,
                second,
            } => {
                let f = first.remove_leaf(target_id);
                let s = second.remove_leaf(target_id);
                match (f, s) {
                    (Some(f), Some(s)) => Some(SplitNode::Split {
                        vertical,
                        first: Box::new(f),
                        second: Box::new(s),
                    }),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
        }
    }

    pub(crate) fn retain_existing<F: Fn(u64) -> bool>(self, exists: &F) -> Option<SplitNode> {
        match self {
            SplitNode::Leaf(id) => {
                if exists(id) {
                    Some(SplitNode::Leaf(id))
                } else {
                    None
                }
            }
            SplitNode::Split {
                vertical,
                first,
                second,
            } => {
                let f = first.retain_existing(exists);
                let s = second.retain_existing(exists);
                match (f, s) {
                    (Some(f), Some(s)) => Some(SplitNode::Split {
                        vertical,
                        first: Box::new(f),
                        second: Box::new(s),
                    }),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SplitGroup {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) root: SplitNode,
    pub(crate) last_active_tab_id: u64,
}

fn format_paste_bytes(text: &str, bracketed_paste: bool) -> Vec<u8> {
    let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed_paste {
        let mut out = Vec::with_capacity(normalized.len() + 12);
        out.extend_from_slice(b"\x1b[200~");
        out.extend_from_slice(normalized.as_bytes());
        out.extend_from_slice(b"\x1b[201~");
        out
    } else {
        normalized.into_bytes()
    }
}


fn is_word_delim(ch: char) -> bool {
    matches!(
        ch,
        '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';' | '=' | '|' | '&'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    fn make_test_tab(rows: u16, cols: u16, data: &[u8]) -> TabSession {
        let (to_ssh, _rx_cmd) = mpsc::unbounded_channel();
        let (_tx_evt, from_ssh) = mpsc::channel(16);
        let mut parser = vt100::Parser::new(rows, cols, SCROLLBACK_LEN);
        parser.process(data);
        TabSession {
            id: 1,
            title: "Test".to_string(),
            kind: SessionKind::Ssh,
            profile_id: None,
            to_ssh,
            from_ssh,
            conn_state: ConnectionState::Disconnected,
            last_connect_req: None,
            has_session_output: true,
            parser,
            term_cols: cols,
            term_rows: rows,
            pty_cols: cols,
            pty_rows: rows,
            scroll_offset: 0,
            last_input_time: 0.0,
            sftp_path: ".".to_string(),
            sftp_path_input: ".".to_string(),
            sftp_entries: Vec::new(),
            sftp_status: String::new(),
            sftp_loading: false,
            sftp_progress: None,
            host_key_prompt: None,
            host_key_mismatch: None,
            selection_start: None,
            selection_end: None,
            is_selecting_text: false,
        }
    }

    #[test]
    fn selection_copies_exact_range_and_word_select_works() {
        let mut tab = make_test_tab(10, 40, b"ssh kacode@103.55.38.207\r\nhello world");
        tab.selection_start = Some((0, 4));
        tab.selection_end = Some((0, 23));
        assert_eq!(
            tab.get_selected_text().as_deref(),
            Some("kacode@103.55.38.207")
        );

        // Reverse drag order normalizes properly
        tab.selection_start = Some((0, 23));
        tab.selection_end = Some((0, 4));
        assert_eq!(
            tab.get_selected_text().as_deref(),
            Some("kacode@103.55.38.207")
        );

        // Word selection
        tab.select_word_at(1, 7);
        assert_eq!(tab.get_selected_text().as_deref(), Some("world"));
    }

    #[test]
    fn resize_and_scroll_clear_stale_selection_safely() {
        let mut data = Vec::new();
        for i in 0..30 {
            data.extend_from_slice(format!("line-{i:02}\r\n").as_bytes());
        }
        let mut tab = make_test_tab(10, 40, &data);
        tab.selection_start = Some((2, 0));
        tab.selection_end = Some((2, 6));

        // Scrolling into scrollback clears stale non-dragging selection
        tab.apply_scroll_delta(5);
        assert!(tab.scroll_offset > 0);
        assert!(tab.selection_start.is_none());

        // Resizing while scrolled does not panic and clears selection
        tab.selection_start = Some((1, 0));
        tab.selection_end = Some((1, 5));
        tab.resize_grid(6, 20);
        assert_eq!(tab.term_rows, 6);
        assert_eq!(tab.term_cols, 20);
        assert!(tab.selection_start.is_none());
    }

    #[test]
    fn paste_formatting_handles_bracketed_and_crlf() {
        assert_eq!(format_paste_bytes("a\r\nb\nc", false), b"a\rb\rc");
        assert_eq!(
            format_paste_bytes("ls -la\n", true),
            b"\x1b[200~ls -la\r\x1b[201~"
        );
    }
}


