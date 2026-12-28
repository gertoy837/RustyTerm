use crate::config::{self, AppSettings, AuthMethod, HostProfile, HostsConfig, KnownHostEntry};
use crate::local_pty::LocalShell;
use crate::ssh::{AuthConfig, ConnectRequest, JumpHostConfig};
use crate::theme;
use eframe::egui::{self, Vec2};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use zeroize::Zeroize;

pub(crate) const MIN_TERM_FONT_SIZE: f32 = 11.0;
pub(crate) const MAX_TERM_FONT_SIZE: f32 = 26.0;
pub(crate) const SCROLLBACK_LEN: usize = 10_000;

pub(crate) struct WorkspaceModal {
    pub(crate) renaming_old: Option<String>,
    pub(crate) name: String,
    pub(crate) error: Option<String>,
    pub(crate) just_opened: bool,
}

impl WorkspaceModal {
    pub(crate) fn new_create() -> Self {
        Self {
            renaming_old: None,
            name: String::new(),
            error: None,
            just_opened: true,
        }
    }

    pub(crate) fn new_rename(old_name: String) -> Self {
        Self {
            renaming_old: Some(old_name.clone()),
            name: old_name,
            error: None,
            just_opened: true,
        }
    }
}

pub(crate) struct ProfileEditor {
    pub(crate) editing_id: Option<String>,
    pub(crate) name: String,
    pub(crate) host: String,
    pub(crate) port: String,
    pub(crate) username: String,
    pub(crate) use_key: bool,
    pub(crate) key_path: String,
    pub(crate) secret: String,
    pub(crate) jump_host_id: Option<String>,
    pub(crate) workspace: Option<String>,
    pub(crate) show_secret: bool,
    pub(crate) just_opened: bool,
    pub(crate) error: Option<String>,
}

impl ProfileEditor {
    pub(crate) fn new_empty(default_workspace: Option<String>) -> Self {
        Self {
            editing_id: None,
            name: String::new(),
            host: String::new(),
            port: "22".to_string(),
            username: "root".to_string(),
            use_key: false,
            key_path: String::new(),
            secret: String::new(),
            jump_host_id: None,
            workspace: default_workspace,
            show_secret: false,
            just_opened: true,
            error: None,
        }
    }

    pub(crate) fn from_profile(profile: &HostProfile) -> Self {
        let (use_key, key_path) = match &profile.auth {
            AuthMethod::Password => (false, String::new()),
            AuthMethod::PrivateKey { key_path } => (true, key_path.clone()),
        };
        let secret = config::load_secret(&profile.keyring_account()).unwrap_or_default();
        Self {
            editing_id: Some(profile.id.clone()),
            name: profile.name.clone(),
            host: profile.host.clone(),
            port: profile.port.to_string(),
            username: profile.username.clone(),
            use_key,
            key_path,
            secret,
            jump_host_id: profile.jump_host_id.clone(),
            workspace: profile.workspace.clone(),
            show_secret: false,
            just_opened: true,
            error: None,
        }
    }
}

impl Drop for ProfileEditor {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

pub(crate) use crate::session::{SplitDropResult, SplitDropZone, SplitGroup, SplitNode, TabSession};

pub(crate) struct NewConnectionModal {
    pub(crate) host: String,
    pub(crate) port: String,
    pub(crate) username: String,
    pub(crate) use_key: bool,
    pub(crate) key_path: String,
    pub(crate) secret: String,
    pub(crate) show_secret: bool,
    pub(crate) save_to_hosts: bool,
    pub(crate) alias: String,
    pub(crate) error: Option<String>,
    pub(crate) just_opened: bool,
}

impl NewConnectionModal {
    fn new() -> Self {
        Self {
            host: String::new(),
            port: "22".to_string(),
            username: "root".to_string(),
            use_key: false,
            key_path: String::new(),
            secret: String::new(),
            show_secret: false,
            save_to_hosts: false,
            alias: String::new(),
            error: None,
            just_opened: true,
        }
    }
}

impl Drop for NewConnectionModal {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

#[derive(Debug, Clone)]
pub(crate) enum PendingSftpTransfer {
    Upload {
        tab_id: u64,
        filename: String,
        local_path: PathBuf,
        remote_path: String,
    },
    Download {
        tab_id: u64,
        filename: String,
        remote_path: String,
        local_path: PathBuf,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct LocalFsEntry {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) is_dir: bool,
    pub(crate) size: u64,
    pub(crate) modified: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MainView {
    Terminal,
    KnownHosts,
    Sftp,
    Settings,
    Shortcuts,
}


pub struct RustyTermApp {
    pub(crate) egui_ctx: egui::Context,
    pub(crate) app_logo: Option<egui::TextureHandle>,
    pub(crate) tabs: Vec<TabSession>,
    pub(crate) active_tab: usize,
    next_tab_id: u64,
    pub(crate) main_view: MainView,

    // Multiple independent split pane groups (each 2..=4 panes)
    pub(crate) split_groups: Vec<SplitGroup>,
    next_split_group_id: u64,
    pub(crate) dragging_tab_idx: Option<usize>,

    // Centered New Connection modal
    pub(crate) new_conn_modal: Option<NewConnectionModal>,

    pub(crate) request_terminal_focus: bool,
    pub(crate) terminal_font_size: f32,
    pub(crate) settings: AppSettings,
    pub(crate) tab_scroll_offset: f32,

    // Saved server profiles & workspaces
    pub(crate) profiles: Vec<HostProfile>,
    pub(crate) workspaces: Vec<String>,
    pub(crate) active_workspace_filter: Option<String>,
    pub(crate) collapsed_workspaces: HashSet<String>,
    pub(crate) workspace_modal: Option<WorkspaceModal>,
    pub(crate) sidebar_search: String,
    pub(crate) selected_profile_id: Option<String>,
    pub(crate) profile_editor: Option<ProfileEditor>,
    pub(crate) sidebar_error: Option<String>,
    pub(crate) dragging_host_ids: Vec<String>,
    pub(crate) drag_target_idx: Option<usize>,
    pub(crate) drag_target_workspace: Option<Option<String>>,
    pub(crate) selected_host_ids: HashSet<String>,
    pub(crate) selection_anchor_id: Option<String>,
    pub(crate) selection_drag_start: Option<egui::Pos2>,
    pub(crate) selection_drag_current: Option<egui::Pos2>,
    pub(crate) selection_drag_base: HashSet<String>,
    pub(crate) confirm_bulk_delete_ids: Option<Vec<String>>,

    // Known Hosts manager
    pub(crate) known_hosts: Vec<KnownHostEntry>,
    pub(crate) known_hosts_search: String,
    pub(crate) known_hosts_notice: Option<String>,

    // Dual-pane SFTP view state
    pub(crate) local_path: PathBuf,
    pub(crate) local_entries: Vec<LocalFsEntry>,
    pub(crate) local_search: String,
    pub(crate) local_error: Option<String>,
    pub(crate) remote_search: String,
    pub(crate) sftp_target_tab_id: Option<u64>,
    pub(crate) sftp_split_ratio: f32,
    pub(crate) sftp_overwrite_confirm: Option<PendingSftpTransfer>,
}

impl RustyTermApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let egui_ctx = cc.egui_ctx.clone();
        let app_logo = load_app_logo_texture(&egui_ctx);
        let settings = config::load_settings();
        theme::apply_settings_theme(&egui_ctx, &settings);
        let initial_tab = TabSession::new(1, &egui_ctx);

        let (profiles, workspaces, sidebar_error) = match config::load_hosts_config() {
            Ok(cfg) => (cfg.profiles, cfg.workspaces, None),
            Err(err) => (
                Vec::new(),
                Vec::new(),
                Some(format!("Load profiles error: {err:#}")),
            ),
        };
        let known_hosts = config::load_known_hosts().unwrap_or_default();

        let local_path = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\"));
        let (local_entries, local_error) = match read_local_dir(&local_path) {
            Ok(list) => (list, None),
            Err(err) => (Vec::new(), Some(err)),
        };

        Self {
            egui_ctx,
            app_logo,
            tabs: vec![initial_tab],
            active_tab: 0,
            next_tab_id: 2,
            main_view: MainView::Terminal,
            split_groups: Vec::new(),
            next_split_group_id: 1,
            dragging_tab_idx: None,
            new_conn_modal: None,
            request_terminal_focus: false,
            terminal_font_size: settings.terminal_font_size,
            settings,
            tab_scroll_offset: 0.0,
            profiles,
            workspaces,
            active_workspace_filter: None,
            collapsed_workspaces: HashSet::new(),
            workspace_modal: None,
            sidebar_search: String::new(),
            selected_profile_id: None,
            profile_editor: None,
            sidebar_error,
            dragging_host_ids: Vec::new(),
            drag_target_idx: None,
            drag_target_workspace: None,
            selected_host_ids: HashSet::new(),
            selection_anchor_id: None,
            selection_drag_start: None,
            selection_drag_current: None,
            selection_drag_base: HashSet::new(),
            confirm_bulk_delete_ids: None,
            known_hosts,
            known_hosts_search: String::new(),
            known_hosts_notice: None,
            local_path,
            local_entries,
            local_search: String::new(),
            local_error,
            remote_search: String::new(),
            sftp_target_tab_id: None,
            sftp_split_ratio: 0.5,
            sftp_overwrite_confirm: None,
        }
    }

    pub(crate) fn persist_hosts_config(&mut self) {
        let cfg = HostsConfig {
            workspaces: self.workspaces.clone(),
            profiles: self.profiles.clone(),
        };
        if let Err(err) = config::save_hosts_config(&cfg) {
            self.sidebar_error = Some(format!("Save hosts.toml error: {err:#}"));
        } else {
            self.sidebar_error = None;
        }
    }

    pub(crate) fn persist_settings(&mut self) {
        if let Err(err) = config::save_settings(&self.settings) {
            self.sidebar_error = Some(format!("Save settings.toml error: {err:#}"));
        }
    }

    pub(crate) fn current_tab(&self) -> &TabSession {
        &self.tabs[self.active_tab]
    }

    pub(crate) fn current_tab_mut(&mut self) -> &mut TabSession {
        &mut self.tabs[self.active_tab]
    }

    pub(crate) fn tab_index_by_id(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    pub(crate) fn split_group_index_for_tab(&self, tab_id: u64) -> Option<usize> {
        self.split_groups
            .iter()
            .position(|g| g.root.leaf_count() >= 2 && g.root.contains(tab_id))
    }

    pub(crate) fn active_split_group_index(&self) -> Option<usize> {
        let active_id = self.tabs.get(self.active_tab)?.id;
        self.split_group_index_for_tab(active_id)
    }

    pub(crate) fn sync_split_groups(&mut self) {
        let existing_ids: HashSet<u64> = self.tabs.iter().map(|t| t.id).collect();
        let old_groups = std::mem::take(&mut self.split_groups);
        for mut g in old_groups {
            if let Some(pruned) = g.root.retain_existing(&|id| existing_ids.contains(&id)) {
                if pruned.leaf_count() >= 2 {
                    if !pruned.contains(g.last_active_tab_id) {
                        g.last_active_tab_id = pruned.first_leaf();
                    }
                    g.root = pruned;
                    self.split_groups.push(g);
                }
            }
        }
    }

    pub(crate) fn is_viewing_split(&self) -> bool {
        self.active_split_group_index().is_some()
    }

    pub(crate) fn create_split_group(&mut self, base_tab_id: u64, added_tab_id: u64, zone: SplitDropZone) {
        let id = self.next_split_group_id;
        self.next_split_group_id += 1;
        let mut root = SplitNode::Leaf(base_tab_id);
        root.split_leaf(base_tab_id, added_tab_id, zone);
        self.split_groups.push(SplitGroup {
            id,
            title: format!("Split {id}"),
            root,
            last_active_tab_id: added_tab_id,
        });
    }

    pub(crate) fn split_tab_into_current(&mut self, tab_idx: usize, zone: SplitDropZone) {
        if tab_idx >= self.tabs.len() {
            return;
        }
        self.sync_split_groups();
        let new_id = self.tabs[tab_idx].id;
        let current_id = self.current_tab().id;
        if new_id == current_id {
            return;
        }
        if let Some(gi) = self.active_split_group_index() {
            if self.split_groups[gi].root.contains(new_id)
                || self.split_groups[gi].root.leaf_count() >= 4
            {
                self.active_tab = tab_idx;
                self.main_view = MainView::Terminal;
                self.request_terminal_focus = true;
                return;
            }
            // If new_id belonged to another split group, detach it cleanly first
            if self.split_group_index_for_tab(new_id).is_some() {
                self.remove_tab_from_split(new_id);
            }
            if let Some(cur_gi) = self.split_group_index_for_tab(current_id) {
                self.split_groups[cur_gi]
                    .root
                    .split_leaf(current_id, new_id, zone);
                self.split_groups[cur_gi].last_active_tab_id = new_id;
            }
        } else {
            if self.split_group_index_for_tab(new_id).is_some() {
                self.remove_tab_from_split(new_id);
            }
            self.create_split_group(current_id, new_id, zone);
        }
        self.active_tab = tab_idx;
        self.main_view = MainView::Terminal;
        self.request_terminal_focus = true;
    }

    pub(crate) fn remove_tab_from_split(&mut self, tab_id: u64) {
        let Some(gi) = self.split_group_index_for_tab(tab_id) else {
            return;
        };
        let mut group = self.split_groups.remove(gi);
        if let Some(remaining) = group.root.remove_leaf(tab_id) {
            let focus_id = remaining.first_leaf();
            if remaining.leaf_count() >= 2 {
                if group.last_active_tab_id == tab_id || !remaining.contains(group.last_active_tab_id)
                {
                    group.last_active_tab_id = focus_id;
                }
                group.root = remaining;
                self.split_groups.insert(gi, group);
            }
            if self.current_tab().id == tab_id {
                if let Some(idx) = self.tab_index_by_id(focus_id) {
                    self.active_tab = idx;
                }
            }
        }
        self.request_terminal_focus = true;
    }

    pub(crate) fn ungroup_split(&mut self, group_id: u64) {
        self.split_groups.retain(|g| g.id != group_id);
        self.request_terminal_focus = true;
    }

    pub(crate) fn close_split_group_tabs(&mut self, group_id: u64) {
        let Some(gi) = self.split_groups.iter().position(|g| g.id == group_id) else {
            return;
        };
        let group = self.split_groups.remove(gi);
        let mut ids = Vec::new();
        let dummy = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(100.0));
        group.root.collect_rects(dummy, 0.0, &mut ids);
        for (tid, _) in ids {
            if let Some(idx) = self.tab_index_by_id(tid) {
                self.close_tab(idx);
            }
        }
    }

    pub(crate) fn open_new_tab(&mut self) -> usize {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let tab = TabSession::new(id, &self.egui_ctx);
        self.tabs.push(tab);
        let idx = self.tabs.len() - 1;
        self.active_tab = idx;
        idx
    }

    pub(crate) fn open_local_terminal(&mut self, shell: LocalShell) {
        let cols = self.current_tab().term_cols;
        let rows = self.current_tab().term_rows;
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let local_tab = TabSession::new_local(id, &self.egui_ctx, shell, cols, rows);

        if self.current_tab().is_empty_new_tab() {
            let old_id = self.tabs[self.active_tab].id;
            self.tabs[self.active_tab].disconnect();
            self.tabs[self.active_tab] = local_tab;
            for g in &mut self.split_groups {
                if g.root.replace_leaf(old_id, id) && g.last_active_tab_id == old_id {
                    g.last_active_tab_id = id;
                }
            }
        } else {
            // Leave all existing split_groups completely intact; open Local as a standalone tab
            self.tabs.push(local_tab);
            self.active_tab = self.tabs.len() - 1;
        }
        self.main_view = MainView::Terminal;
        self.request_terminal_focus = true;
    }

    pub(crate) fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let mut removed = self.tabs.remove(idx);
        let removed_id = removed.id;
        removed.disconnect();
        drop(removed);

        let old_groups = std::mem::take(&mut self.split_groups);
        for mut g in old_groups {
            if let Some(rem) = g.root.remove_leaf(removed_id) {
                if rem.leaf_count() >= 2 {
                    if !rem.contains(g.last_active_tab_id) {
                        g.last_active_tab_id = rem.first_leaf();
                    }
                    g.root = rem;
                    self.split_groups.push(g);
                }
            }
        }

        if self.tabs.is_empty() {
            self.open_new_tab();
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if idx < self.active_tab {
            self.active_tab -= 1;
        }
        self.sync_split_groups();
    }

    fn drain_all_tabs(&mut self) {
        let sftp_view_active = self.main_view == MainView::Sftp;
        let active = self.active_tab;
        let target_sftp_idx = self.resolve_sftp_tab_index();
        let mut connected_active = false;
        let mut should_refresh_local = false;

        for (idx, tab) in self.tabs.iter_mut().enumerate() {
            let is_sftp_target = target_sftp_idx == Some(idx) || idx == active;
            let (just_conn, refresh_local) = tab.drain_events(sftp_view_active, is_sftp_target);
            if just_conn && idx == active && self.main_view == MainView::Terminal {
                connected_active = true;
            }
            if refresh_local {
                should_refresh_local = true;
            }
        }
        if connected_active {
            self.request_terminal_focus = true;
        }
        if should_refresh_local {
            self.refresh_local_dir();
        }
    }

    pub(crate) fn refresh_local_dir(&mut self) {
        match read_local_dir(&self.local_path) {
            Ok(list) => {
                self.local_entries = list;
                self.local_error = None;
            }
            Err(err) => {
                self.local_error = Some(err);
            }
        }
    }

    pub(crate) fn navigate_local_dir(&mut self, path: PathBuf) {
        let normalized = normalize_local_path(path);
        match read_local_dir(&normalized) {
            Ok(list) => {
                self.local_path = normalized;
                self.local_entries = list;
                self.local_error = None;
            }
            Err(err) => {
                self.local_error = Some(err);
            }
        }
    }

    pub(crate) fn resolve_sftp_tab_index(&self) -> Option<usize> {
        if let Some(target_id) = self.sftp_target_tab_id {
            if let Some(idx) = self
                .tabs
                .iter()
                .position(|t| t.id == target_id && !t.is_local() && t.is_connected())
            {
                return Some(idx);
            }
        }
        if !self.tabs[self.active_tab].is_local() && self.tabs[self.active_tab].is_connected() {
            return Some(self.active_tab);
        }
        self.tabs
            .iter()
            .position(|t| !t.is_local() && t.is_connected())
    }

    pub(crate) fn open_sftp_view(&mut self) {
        self.main_view = MainView::Sftp;
        self.refresh_local_dir();
        if let Some(idx) = self.resolve_sftp_tab_index() {
            self.sftp_target_tab_id = Some(self.tabs[idx].id);
            if self.tabs[idx].sftp_entries.is_empty() && !self.tabs[idx].sftp_loading {
                let p = self.tabs[idx].sftp_path.clone();
                self.tabs[idx].request_sftp_list(&p);
            }
        }
    }

    fn resolve_jump_host_config(&self, jump_host_id: Option<&str>) -> Option<JumpHostConfig> {
        let target_id = jump_host_id?;
        let jump_profile = self
            .profiles
            .iter()
            .find(|p| p.id == target_id || p.name.eq_ignore_ascii_case(target_id))?;
        let secret = config::load_secret(&jump_profile.keyring_account()).unwrap_or_default();
        let auth = match &jump_profile.auth {
            AuthMethod::Password => AuthConfig::Password(secret),
            AuthMethod::PrivateKey { key_path } => AuthConfig::PrivateKey {
                path: key_path.clone(),
                passphrase: if secret.is_empty() {
                    None
                } else {
                    Some(secret)
                },
            },
        };
        Some(JumpHostConfig {
            host: jump_profile.host.clone(),
            port: jump_profile.port,
            username: jump_profile.username.clone(),
            auth,
        })
    }

    pub(crate) fn connect_profile_for_sftp(&mut self, profile: &HostProfile) {
        let stored_secret = config::load_secret(&profile.keyring_account()).unwrap_or_default();
        let auth = match &profile.auth {
            AuthMethod::Password => AuthConfig::Password(stored_secret),
            AuthMethod::PrivateKey { key_path } => AuthConfig::PrivateKey {
                path: key_path.clone(),
                passphrase: if stored_secret.is_empty() {
                    None
                } else {
                    Some(stored_secret)
                },
            },
        };
        let jump_host = self.resolve_jump_host_config(profile.jump_host_id.as_deref());

        let idx = if self.current_tab().is_empty_new_tab() {
            self.active_tab
        } else {
            self.open_new_tab()
        };

        let display_title = if profile.name.trim().is_empty() {
            format!("{}@{}", profile.username, profile.host)
        } else {
            profile.name.trim().to_string()
        };

        let req = ConnectRequest {
            host: profile.host.clone(),
            port: profile.port,
            username: profile.username.clone(),
            auth,
            jump_host,
            cols: self.tabs[idx].term_cols as u32,
            rows: self.tabs[idx].term_rows as u32,
        };
        let tab_id = self.tabs[idx].id;
        self.sftp_target_tab_id = Some(tab_id);
        self.tabs[idx].profile_id = Some(profile.id.clone());
        self.tabs[idx].start_connect(req, Some(display_title));
    }

    pub(crate) fn open_new_connection_modal(&mut self) {
        self.new_conn_modal = Some(NewConnectionModal::new());
    }

    pub(crate) fn connect_profile(&mut self, profile: &HostProfile, force_new_tab: bool) {
        self.selected_profile_id = Some(profile.id.clone());

        // Focus existing active/connecting tab for this host unless user explicitly chose "Open in New Tab"
        if !force_new_tab {
            if let Some(existing_idx) = self.tabs.iter().position(|t| t.matches_profile(profile)) {
                self.active_tab = existing_idx;
                self.main_view = MainView::Terminal;
                self.request_terminal_focus = true;
                return;
            }
        }

        let stored_secret = config::load_secret(&profile.keyring_account()).unwrap_or_default();

        let auth = match &profile.auth {
            AuthMethod::Password => AuthConfig::Password(stored_secret),
            AuthMethod::PrivateKey { key_path } => AuthConfig::PrivateKey {
                path: key_path.clone(),
                passphrase: if stored_secret.is_empty() {
                    None
                } else {
                    Some(stored_secret)
                },
            },
        };

        let target_idx = if force_new_tab || !self.current_tab().is_empty_new_tab() {
            // Leave existing split_group untouched; open as standalone tab
            self.open_new_tab()
        } else {
            self.active_tab
        };

        let display_title = if profile.name.trim().is_empty() {
            format!("{}@{}", profile.username, profile.host)
        } else {
            profile.name.trim().to_string()
        };

        let jump_host = self.resolve_jump_host_config(profile.jump_host_id.as_deref());

        let req = ConnectRequest {
            host: profile.host.clone(),
            port: profile.port,
            username: profile.username.clone(),
            auth,
            jump_host,
            cols: self.tabs[target_idx].term_cols as u32,
            rows: self.tabs[target_idx].term_rows as u32,
        };
        self.main_view = MainView::Terminal;
        self.request_terminal_focus = true;
        let tab = &mut self.tabs[target_idx];
        tab.profile_id = Some(profile.id.clone());
        tab.start_connect(req, Some(display_title));
    }

    pub(crate) fn paste_from_clipboard(&mut self) {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            if let Ok(text) = clipboard.get_text() {
                self.current_tab_mut().send_paste(&text);
            }
        }
    }

    pub(crate) fn copy_selected_to_clipboard(&mut self, ctx: &egui::Context) {
        if let Some(contents) = self.current_tab().get_selected_text() {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                let _ = clipboard.set_text(contents.clone());
            }
            ctx.copy_text(contents);
            self.current_tab_mut().clear_selection();
        }
    }

}

impl eframe::App for RustyTermApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_all_tabs();
        handle_frameless_window_resize(ctx);

        self.render_sidebar(ctx);
        self.render_tab_bar(ctx);
        match self.main_view {
            MainView::Terminal => {
                self.render_terminal(ctx);
            }
            MainView::KnownHosts => {
                self.render_known_hosts_view(ctx);
            }
            MainView::Sftp => {
                self.render_sftp_view(ctx);
            }
            MainView::Settings => {
                self.render_settings_view(ctx);
            }
            MainView::Shortcuts => {
                self.render_shortcuts_view(ctx);
            }
        }
        self.render_new_connection_modal(ctx);
        self.render_profile_editor_modal(ctx);
        self.render_workspace_modal(ctx);
        self.render_bulk_delete_modal(ctx);
        self.render_host_key_modals(ctx);
        self.render_sftp_overwrite_modal(ctx);

        if self.dragging_tab_idx.is_some() && ctx.input(|i| i.pointer.any_released()) {
            self.dragging_tab_idx = None;
        }
    }
}


fn handle_frameless_window_resize(ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ctx.screen_rect();
    let edge = 5.0_f32;
    let left = pos.x <= rect.left() + edge;
    let right = pos.x >= rect.right() - edge;
    let top = pos.y <= rect.top() + edge;
    let bottom = pos.y >= rect.bottom() - edge;

    let dir = match (left, right, top, bottom) {
        (true, false, true, false) => Some((
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNwSe,
        )),
        (false, true, true, false) => Some((
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNeSw,
        )),
        (true, false, false, true) => Some((
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeNeSw,
        )),
        (false, true, false, true) => Some((
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeNwSe,
        )),
        (true, false, false, false) => {
            Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal))
        }
        (false, true, false, false) => {
            Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal))
        }
        (false, false, true, false) => {
            Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical))
        }
        (false, false, false, true) => {
            Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical))
        }
        _ => None,
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}


pub(crate) fn normalize_local_path(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if s.len() == 2 && s.ends_with(':') {
        PathBuf::from(format!("{s}\\"))
    } else {
        path
    }
}

fn read_local_dir(dir: &Path) -> Result<Vec<LocalFsEntry>, String> {
    let normalized = normalize_local_path(dir.to_path_buf());
    let read_dir = std::fs::read_dir(&normalized)
        .map_err(|e| format!("Cannot read '{}': {e}", normalized.display()))?;
    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        let path = item.path();
        let meta = item.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| crate::ui::sftp::format_unix_timestamp(d.as_secs()))
            .unwrap_or_else(|| "-".to_string());
        entries.push(LocalFsEntry {
            name,
            path,
            is_dir,
            size,
            modified,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}




fn load_app_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let resized = img
        .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (w, h) = resized.dimensions();
    let color_img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &resized);
    Some(ctx.load_texture("rustyterm_app_logo", color_img, egui::TextureOptions::LINEAR))
}

#[cfg(not(has_app_icon))]
fn load_app_logo_texture(_ctx: &egui::Context) -> Option<egui::TextureHandle> {
    None
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_node_3_pane_no_overlap_and_exact_positions() {
        let mut root = SplitNode::Leaf(1);
        assert!(root.split_leaf(1, 2, SplitDropZone::Bottom));
        assert!(root.split_leaf(2, 3, SplitDropZone::Right));
        assert_eq!(root.leaf_count(), 3);

        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1000.0, 600.0));
        let mut rects = Vec::new();
        root.collect_rects(area, 4.0, &mut rects);
        assert_eq!(rects.len(), 3);

        let (id1, r1) = rects[0];
        let (id2, r2) = rects[1];
        let (id3, r3) = rects[2];
        assert_eq!((id1, id2, id3), (1, 2, 3));
        // Pane 1 is top full width; Pane 2 is bottom-left; Pane 3 is bottom-right
        assert!((r1.width() - 1000.0).abs() < 0.01);
        assert!(r1.bottom() < r2.top());
        assert!(r2.right() < r3.left());
        // Zero overlap between any pair of rects
        assert!(!r1.intersects(r2));
        assert!(!r1.intersects(r3));
        assert!(!r2.intersects(r3));
    }

    #[test]
    fn split_node_swap_and_remove() {
        let mut root = SplitNode::Leaf(10);
        root.split_leaf(10, 20, SplitDropZone::Right);
        root.swap_leaves(10, 20);
        assert_eq!(root.first_leaf(), 20);
        let remaining = root.remove_leaf(20).expect("sibling should remain");
        assert_eq!(remaining.leaf_count(), 1);
        assert_eq!(remaining.first_leaf(), 10);
    }

    #[test]
    fn normalize_windows_drive_root() {
        assert_eq!(
            normalize_local_path(PathBuf::from("D:")),
            PathBuf::from(r"D:\")
        );
        assert_eq!(
            normalize_local_path(PathBuf::from(r"C:\Users")),
            PathBuf::from(r"C:\Users")
        );
    }
}

