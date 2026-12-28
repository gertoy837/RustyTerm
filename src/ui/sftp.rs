use crate::app::{normalize_local_path, LocalFsEntry, PendingSftpTransfer, RustyTermApp};
use crate::config::HostProfile;
use crate::session::TabSession;
use crate::ssh::{ConnectionState, SftpEntry, UiToSsh};
use crate::theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Key, Margin, RichText, ScrollArea, Stroke, Vec2,
};
use egui_phosphor::regular as icons;
use std::path::{Path, PathBuf};

impl RustyTermApp {
    pub(crate) fn render_sftp_view(&mut self, ctx: &egui::Context) {
        let mut local_nav_to: Option<PathBuf> = None;
        let mut trigger_local_refresh = false;
        let mut upload_entry: Option<LocalFsEntry> = None;

        let mut remote_nav_to: Option<String> = None;
        let mut download_entry: Option<SftpEntry> = None;
        let mut select_ssh_tab_id: Option<u64> = None;
        let mut connect_saved_profile: Option<HostProfile> = None;
        let mut cancel_transfer = false;

        let remote_tab_idx = self.resolve_sftp_tab_index();
        let remote_connected = remote_tab_idx.is_some();
        let connected_ssh_tabs: Vec<(u64, String)> = self
            .tabs
            .iter()
            .filter(|t| !t.is_local() && t.is_connected())
            .map(|t| (t.id, t.title.clone()))
            .collect();
        let connecting_ssh_label = self
            .sftp_target_tab_id
            .and_then(|id| self.tabs.iter().find(|t| t.id == id))
            .and_then(|t| match &t.conn_state {
                ConnectionState::Connecting(target) => Some(target.clone()),
                _ => None,
            });

        let drives = available_windows_drives();
        let status_text = if let Some(idx) = remote_tab_idx {
            self.tabs[idx].sftp_status.clone()
        } else if let Some(err) = &self.local_error {
            format!("Local error: {err}")
        } else {
            "Select or connect to a remote SSH host to transfer files.".to_string()
        };
        let remote_loading = remote_tab_idx
            .map(|idx| self.tabs[idx].sftp_loading)
            .unwrap_or(false);
        let remote_progress = remote_tab_idx
            .and_then(|idx| self.tabs[idx].sftp_progress.clone());

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg_terminal())
                    .inner_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let total_h = ui.available_height();
                let status_bar_h = 34.0;
                let panes_h = (total_h - status_bar_h).max(200.0);
                let total_w = ui.available_width();
                let splitter_w = 6.0_f32;
                let usable_w = (total_w - splitter_w).max(360.0);
                let left_w = (usable_w * self.sftp_split_ratio).floor();
                let right_w = (usable_w - left_w).max(180.0);

                ui.allocate_ui_with_layout(
                    Vec2::new(total_w, panes_h),
                    egui::Layout::left_to_right(egui::Align::TOP),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;

                        // LEFT PANE: LOCAL WINDOWS FILESYSTEM (edge-to-edge)
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, panes_h),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                egui::Frame::new()
                                    .fill(theme::bg_terminal())
                                    .inner_margin(Margin::symmetric(14, 12))
                                    .show(ui, |ui| {
                                        let inner_w = (left_w - 28.0).max(200.0);
                                        let inner_h = (panes_h - 24.0).max(160.0);
                                        ui.set_min_size(Vec2::new(inner_w, inner_h));
                                        ui.set_max_size(Vec2::new(inner_w, inner_h));
                                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

                                        // Local Header
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}  Local",
                                                    icons::FOLDER
                                                ))
                                                .size(14.5)
                                                .strong()
                                                .color(theme::text_primary()),
                                            );
                                            ui.add_space(6.0);
                                            for drv in &drives {
                                                let active_drv = self
                                                    .local_path
                                                    .to_string_lossy()
                                                    .to_uppercase()
                                                    .starts_with(&drv.to_uppercase());
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(drv)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(if active_drv {
                                                                    theme::text_primary()
                                                                } else {
                                                                    theme::text_secondary()
                                                                }),
                                                        )
                                                        .fill(if active_drv {
                                                            theme::bg_segment_active()
                                                        } else {
                                                            theme::bg_surface()
                                                        })
                                                        .stroke(if active_drv {
                                                            Stroke::new(
                                                                1.0_f32,
                                                                theme::border_subtle(),
                                                            )
                                                        } else {
                                                            Stroke::NONE
                                                        })
                                                        .corner_radius(5.0),
                                                    )
                                                    .clicked()
                                                {
                                                    local_nav_to = Some(PathBuf::from(drv));
                                                }
                                            }

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(
                                                                    icons::ARROWS_CLOCKWISE,
                                                                )
                                                                .size(13.5)
                                                                .color(theme::text_btn_subtle()),
                                                            )
                                                            .fill(theme::bg_btn_subtle())
                                                            .stroke(Stroke::NONE)
                                                            .corner_radius(6.0),
                                                        )
                                                        .on_hover_text("Refresh local folder")
                                                        .clicked()
                                                    {
                                                        trigger_local_refresh = true;
                                                    }
                                                },
                                            );
                                        });

                                        // Local Navigation: Up + Breadcrumbs
                                        ui.horizontal(|ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("..")
                                                            .monospace()
                                                            .size(11.5)
                                                            .color(theme::text_primary()),
                                                    )
                                                    .fill(theme::bg_surface())
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(5.0),
                                                )
                                                .on_hover_text("Parent directory")
                                                .clicked()
                                            {
                                                if let Some(parent) = self.local_path.parent() {
                                                    local_nav_to = Some(parent.to_path_buf());
                                                }
                                            }

                                            egui::Frame::new()
                                                .fill(theme::bg_surface())
                                                .corner_radius(6.0)
                                                .inner_margin(Margin::symmetric(8, 4))
                                                .show(ui, |ui| {
                                                    ScrollArea::horizontal()
                                                        .id_salt("local_crumbs_scroll")
                                                        .scroll_bar_visibility(
                                                            egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                                        )
                                                        .show(ui, |ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing =
                                                                    Vec2::new(4.0, 0.0);
                                                                let crumbs =
                                                                    build_local_breadcrumbs(
                                                                        &self.local_path,
                                                                    );
                                                                for (i, (label, path)) in
                                                                    crumbs.iter().enumerate()
                                                                {
                                                                    if i > 0 {
                                                                        ui.label(
                                                                            RichText::new(">")
                                                                                .size(11.0)
                                                                                .color(
                                                                                    theme::text_muted(),
                                                                                ),
                                                                        );
                                                                    }
                                                                    if ui
                                                                        .add(
                                                                            egui::Button::new(
                                                                                RichText::new(label)
                                                                                    .size(11.5)
                                                                                    .color(
                                                                                        if i + 1
                                                                                            == crumbs
                                                                                                .len()
                                                                                        {
                                                                                            theme::text_primary()
                                                                                        } else {
                                                                                            theme::accent_soft()
                                                                                        },
                                                                                    ),
                                                                            )
                                                                            .frame(false),
                                                                        )
                                                                        .on_hover_cursor(
                                                                            egui::CursorIcon::PointingHand,
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        local_nav_to =
                                                                            Some(path.clone());
                                                                    }
                                                                }
                                                            });
                                                        });
                                                });
                                        });

                                        // Local Filter
                                        egui::Frame::new()
                                            .fill(theme::bg_surface())
                                            .corner_radius(6.0)
                                            .inner_margin(Margin::symmetric(8, 4))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(icons::MAGNIFYING_GLASS)
                                                            .size(13.0)
                                                            .color(theme::text_muted()),
                                                    );
                                                    ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut self.local_search,
                                                        )
                                                        .frame(false)
                                                        .desired_width(ui.available_width() - 20.0)
                                                        .hint_text(
                                                            RichText::new("Filter local files...")
                                                                .color(theme::text_placeholder()),
                                                        ),
                                                    );
                                                    if !self.local_search.is_empty()
                                                        && ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new("\u{00D7}")
                                                                        .size(13.0)
                                                                        .color(theme::text_muted()),
                                                                )
                                                                .frame(false),
                                                            )
                                                            .clicked()
                                                    {
                                                        self.local_search.clear();
                                                    }
                                                });
                                            });

                                        if let Some(err) = &self.local_error {
                                            ui.label(
                                                RichText::new(err)
                                                    .size(11.5)
                                                    .color(theme::danger()),
                                            );
                                        }

                                        ui.add_space(4.0);

                                        // Local File Table (100% full panel width)
                                        let lq = self.local_search.trim().to_lowercase();
                                        let row_w = (inner_w - 8.0).max(260.0);
                                        let action_w = 34.0_f32;
                                        let kind_w = (row_w * 0.13).clamp(52.0, 84.0);
                                        let size_w = (row_w * 0.14).clamp(60.0, 94.0);
                                        let date_w = (row_w * 0.24).clamp(96.0, 146.0);
                                        let name_w =
                                            (row_w - date_w - size_w - kind_w - action_w - 16.0)
                                                .max(120.0);

                                        // Column Header
                                        {
                                            let (hdr_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(row_w, 26.0),
                                                egui::Sense::hover(),
                                            );
                                            let p = ui.painter();
                                            let mut x = hdr_rect.left() + 8.0;
                                            let cy = hdr_rect.center().y;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "NAME",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            x += name_w + 6.0;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "DATE MODIFIED",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            x += date_w;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "SIZE",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            x += size_w;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "KIND",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            p.line_segment(
                                                [
                                                    egui::pos2(hdr_rect.left(), hdr_rect.bottom()),
                                                    egui::pos2(hdr_rect.right(), hdr_rect.bottom()),
                                                ],
                                                Stroke::new(1.0_f32, theme::border_subtle()),
                                            );
                                        }

                                        ScrollArea::vertical()
                                            .id_salt("sftp_local_table_scroll")
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| {
                                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                                for (row_idx, entry) in
                                                    self.local_entries.iter().enumerate()
                                                {
                                                    if !lq.is_empty()
                                                        && !entry
                                                            .name
                                                            .to_lowercase()
                                                            .contains(&lq)
                                                    {
                                                        continue;
                                                    }

                                                    let (row_rect, row_resp) =
                                                        ui.allocate_exact_size(
                                                            Vec2::new(row_w, 33.0),
                                                            egui::Sense::click(),
                                                        );
                                                    let row_resp = row_resp.on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    );

                                                    // Action button rect pinned to far right
                                                    let btn_rect = egui::Rect::from_min_size(
                                                        egui::pos2(
                                                            row_rect.right() - 30.0,
                                                            row_rect.center().y - 11.0,
                                                        ),
                                                        Vec2::new(26.0, 22.0),
                                                    );
                                                    let btn_resp = if !entry.is_dir {
                                                        Some(
                                                            ui.interact(
                                                                btn_rect,
                                                                egui::Id::new((
                                                                    "local_send",
                                                                    row_idx,
                                                                )),
                                                                egui::Sense::click(),
                                                            )
                                                            .on_hover_cursor(
                                                                egui::CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text(
                                                                "Upload to active remote folder",
                                                            ),
                                                        )
                                                    } else {
                                                        None
                                                    };

                                                    let row_hovered = row_resp.hovered()
                                                        || btn_resp
                                                            .as_ref()
                                                            .map(|r| r.hovered())
                                                            .unwrap_or(false);

                                                    let painter = ui.painter().clone();
                                                    if row_hovered {
                                                        painter.rect_filled(
                                                            row_rect,
                                                            CornerRadius::same(4),
                                                            theme::bg_card_hover(),
                                                        );
                                                    }
                                                    painter.line_segment(
                                                        [
                                                            egui::pos2(
                                                                row_rect.left(),
                                                                row_rect.bottom(),
                                                            ),
                                                            egui::pos2(
                                                                row_rect.right(),
                                                                row_rect.bottom(),
                                                            ),
                                                        ],
                                                        Stroke::new(
                                                            1.0_f32,
                                                            theme::border_subtle(),
                                                        ),
                                                    );

                                                    let cy = row_rect.center().y;
                                                    let mut x = row_rect.left() + 6.0;

                                                    // Name column (truncated cleanly inside exact name_w)
                                                    let name_rect = egui::Rect::from_min_size(
                                                        egui::pos2(x, row_rect.top() + 5.0),
                                                        Vec2::new(name_w, 23.0),
                                                    );
                                                    let mut name_ui = ui.new_child(
                                                        egui::UiBuilder::new()
                                                            .max_rect(name_rect)
                                                            .layout(egui::Layout::left_to_right(
                                                                egui::Align::Center,
                                                            )),
                                                    );
                                                    let (ico, name_col) = if entry.is_dir {
                                                        (icons::FOLDER, theme::accent_blue())
                                                    } else {
                                                        (icons::FILE, theme::text_primary())
                                                    };
                                                    let name_rt = if entry.is_dir {
                                                        RichText::new(format!(
                                                            "{ico}  {}",
                                                            entry.name
                                                        ))
                                                        .strong()
                                                        .size(13.5)
                                                        .color(name_col)
                                                    } else {
                                                        RichText::new(format!(
                                                            "{ico}  {}",
                                                            entry.name
                                                        ))
                                                        .size(13.5)
                                                        .color(name_col)
                                                    };
                                                    name_ui.add(
                                                        egui::Label::new(name_rt)
                                                            .selectable(false)
                                                            .truncate(),
                                                    );

                                                    // Date Modified
                                                    x += name_w + 6.0;
                                                    painter.text(
                                                        egui::pos2(x, cy),
                                                        egui::Align2::LEFT_CENTER,
                                                        &entry.modified,
                                                        FontId::monospace(12.0),
                                                        theme::text_muted(),
                                                    );

                                                    // Size
                                                    x += date_w;
                                                    let size_str = if entry.is_dir {
                                                        "-".to_string()
                                                    } else {
                                                        format_size(entry.size)
                                                    };
                                                    painter.text(
                                                        egui::pos2(x, cy),
                                                        egui::Align2::LEFT_CENTER,
                                                        size_str,
                                                        FontId::monospace(12.0),
                                                        theme::text_secondary(),
                                                    );

                                                    // Kind
                                                    x += size_w;
                                                    let kind_str =
                                                        entry_kind(&entry.name, entry.is_dir);
                                                    painter.text(
                                                        egui::pos2(x, cy),
                                                        egui::Align2::LEFT_CENTER,
                                                        kind_str,
                                                        FontId::proportional(12.0),
                                                        theme::text_muted(),
                                                    );

                                                    // Right-aligned Upload (->) button
                                                    if let Some(br) = btn_resp {
                                                        let bg = if !remote_connected {
                                                            Color32::TRANSPARENT
                                                        } else if br.hovered() {
                                                            theme::accent_primary()
                                                        } else if row_hovered {
                                                            Color32::from_rgba_unmultiplied(
                                                                99, 102, 241, 180,
                                                            )
                                                        } else {
                                                            Color32::from_rgba_unmultiplied(
                                                                99, 102, 241, 45,
                                                            )
                                                        };
                                                        let fg = if !remote_connected {
                                                            Color32::from_rgba_unmultiplied(
                                                                100, 116, 139, 70,
                                                            )
                                                        } else if row_hovered || br.hovered() {
                                                            Color32::WHITE
                                                        } else {
                                                            theme::accent_soft()
                                                        };
                                                        painter.rect_filled(
                                                            btn_rect,
                                                            CornerRadius::same(4),
                                                            bg,
                                                        );
                                                        painter.text(
                                                            btn_rect.center(),
                                                            egui::Align2::CENTER_CENTER,
                                                            icons::ARROW_RIGHT,
                                                            FontId::proportional(12.0),
                                                            fg,
                                                        );
                                                        if remote_connected && br.clicked() {
                                                            upload_entry = Some(entry.clone());
                                                        }
                                                    }

                                                    if entry.is_dir && row_resp.double_clicked() {
                                                        local_nav_to = Some(entry.path.clone());
                                                    }
                                                }
                                            });
                                    });
                            },
                        );

                        // DRAGGABLE CENTER SPLITTER (6px hitbox, 1px visual line, highlights on hover/drag)
                        let (split_rect, _) = ui.allocate_exact_size(
                            Vec2::new(splitter_w, panes_h),
                            egui::Sense::hover(),
                        );
                        let split_resp = ui.interact(
                            split_rect,
                            egui::Id::new("sftp_center_splitter"),
                            egui::Sense::click_and_drag(),
                        );
                        if split_resp.hovered() || split_resp.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if split_resp.dragged() {
                            let delta_x = ui.input(|i| i.pointer.delta().x);
                            self.sftp_split_ratio = (self.sftp_split_ratio
                                + delta_x / usable_w)
                                .clamp(0.25, 0.75);
                        }
                        if split_resp.double_clicked() {
                            self.sftp_split_ratio = 0.5;
                        }
                        let (line_w, line_col) = if split_resp.hovered() || split_resp.dragged() {
                            (2.0_f32, theme::accent_primary())
                        } else {
                            (1.0_f32, theme::border_modal())
                        };
                        ui.painter().line_segment(
                            [
                                egui::pos2(split_rect.center().x, split_rect.top()),
                                egui::pos2(split_rect.center().x, split_rect.bottom()),
                            ],
                            Stroke::new(line_w, line_col),
                        );

                        // RIGHT PANE: REMOTE HOST (russh-sftp, edge-to-edge)
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, panes_h),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                egui::Frame::new()
                                    .fill(theme::bg_terminal())
                                    .inner_margin(Margin::symmetric(14, 12))
                                    .show(ui, |ui| {
                                        let inner_w = (right_w - 28.0).max(200.0);
                                        let inner_h = (panes_h - 24.0).max(160.0);
                                        ui.set_min_size(Vec2::new(inner_w, inner_h));
                                        ui.set_max_size(Vec2::new(inner_w, inner_h));
                                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

                                        let Some(r_idx) = remote_tab_idx else {
                                            ui.centered_and_justified(|ui| {
                                                ui.vertical_centered(|ui| {
                                                    ui.add_space((panes_h * 0.24).max(32.0));

                                                    let (ico_rect, _) = ui.allocate_exact_size(
                                                        Vec2::splat(48.0),
                                                        egui::Sense::hover(),
                                                    );
                                                    ui.painter().rect_filled(
                                                        ico_rect,
                                                        12.0,
                                                        Color32::from_rgba_unmultiplied(
                                                            99, 102, 241, 32,
                                                        ),
                                                    );
                                                    ui.painter().text(
                                                        ico_rect.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        icons::HARD_DRIVES,
                                                        FontId::proportional(22.0),
                                                        theme::accent_soft(),
                                                    );

                                                    ui.add_space(12.0);
                                                    if let Some(target) = &connecting_ssh_label {
                                                        ui.spinner();
                                                        ui.add_space(8.0);
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "Connecting to {target}..."
                                                            ))
                                                            .size(13.5)
                                                            .color(theme::text_secondary()),
                                                        );
                                                    } else {
                                                        ui.label(
                                                            RichText::new("Connect to host")
                                                                .size(16.0)
                                                                .strong()
                                                                .color(theme::text_primary()),
                                                        );
                                                        ui.add_space(4.0);
                                                        ui.label(
                                                            RichText::new(
                                                                "Choose a saved host to open an SFTP session.",
                                                            )
                                                            .size(12.0)
                                                            .color(theme::text_muted()),
                                                        );
                                                        ui.add_space(16.0);

                                                        ui.menu_button(
                                                            RichText::new("Select host")
                                                                .strong()
                                                                .size(13.0)
                                                                .color(theme::text_primary()),
                                                            |ui| {
                                                                if self.profiles.is_empty() {
                                                                    ui.label(
                                                                        RichText::new(
                                                                            "No saved hosts yet",
                                                                        )
                                                                        .color(theme::text_muted()),
                                                                    );
                                                                } else {
                                                                    for profile in &self.profiles {
                                                                        let label = if profile
                                                                            .name
                                                                            .is_empty()
                                                                        {
                                                                            format!(
                                                                                "{}@{}:{}",
                                                                                profile.username,
                                                                                profile.host,
                                                                                profile.port
                                                                            )
                                                                        } else {
                                                                            format!(
                                                                                "{} ({}@{})",
                                                                                profile.name,
                                                                                profile.username,
                                                                                profile.host
                                                                            )
                                                                        };
                                                                        if ui
                                                                            .button(label)
                                                                            .clicked()
                                                                        {
                                                                            connect_saved_profile =
                                                                                Some(
                                                                                    profile.clone(),
                                                                                );
                                                                            ui.close_menu();
                                                                        }
                                                                    }
                                                                }
                                                            },
                                                        );
                                                    }
                                                });
                                            });
                                            return;
                                        };

                                        let tab = &mut self.tabs[r_idx];

                                        // Remote Header
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}  {}",
                                                    icons::HARD_DRIVES,
                                                    tab.title
                                                ))
                                                .size(14.5)
                                                .strong()
                                                .color(theme::text_primary()),
                                            );

                                            if connected_ssh_tabs.len() > 1 {
                                                ui.menu_button(
                                                    RichText::new("Switch")
                                                        .size(11.0)
                                                        .color(theme::text_secondary()),
                                                    |ui| {
                                                        for (tid, tname) in &connected_ssh_tabs {
                                                            if ui.button(tname).clicked() {
                                                                select_ssh_tab_id = Some(*tid);
                                                                ui.close_menu();
                                                            }
                                                        }
                                                    },
                                                );
                                            }

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(
                                                                    icons::ARROWS_CLOCKWISE,
                                                                )
                                                                .size(13.5)
                                                                .color(theme::text_btn_subtle()),
                                                            )
                                                            .fill(theme::bg_btn_subtle())
                                                            .stroke(Stroke::NONE)
                                                            .corner_radius(6.0),
                                                        )
                                                        .on_hover_text("Refresh remote folder")
                                                        .clicked()
                                                    {
                                                        remote_nav_to =
                                                            Some(tab.sftp_path_input.clone());
                                                    }
                                                },
                                            );
                                        });

                                        // Remote Navigation: Up + Path
                                        ui.horizontal(|ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("..")
                                                            .monospace()
                                                            .size(11.5)
                                                            .color(theme::text_primary()),
                                                    )
                                                    .fill(theme::bg_surface())
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(5.0),
                                                )
                                                .on_hover_text("Parent directory")
                                                .clicked()
                                            {
                                                remote_nav_to =
                                                    Some(parent_remote_path(&tab.sftp_path));
                                            }

                                            let path_resp = ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut tab.sftp_path_input,
                                                )
                                                .background_color(theme::bg_surface())
                                                .desired_width(ui.available_width())
                                                .margin(Margin::symmetric(8, 4))
                                                .hint_text("/home/user"),
                                            );
                                            if path_resp.lost_focus()
                                                && ui.input(|i| i.key_pressed(Key::Enter))
                                            {
                                                remote_nav_to = Some(tab.sftp_path_input.clone());
                                            }
                                        });

                                        // Remote Filter
                                        egui::Frame::new()
                                            .fill(theme::bg_surface())
                                            .corner_radius(6.0)
                                            .inner_margin(Margin::symmetric(8, 4))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(icons::MAGNIFYING_GLASS)
                                                            .size(13.0)
                                                            .color(theme::text_muted()),
                                                    );
                                                    ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut self.remote_search,
                                                        )
                                                        .frame(false)
                                                        .desired_width(ui.available_width() - 20.0)
                                                        .hint_text(
                                                            RichText::new("Filter remote files...")
                                                                .color(theme::text_placeholder()),
                                                        ),
                                                    );
                                                    if !self.remote_search.is_empty()
                                                        && ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new("\u{00D7}")
                                                                        .size(13.0)
                                                                        .color(theme::text_muted()),
                                                                )
                                                                .frame(false),
                                                            )
                                                            .clicked()
                                                    {
                                                        self.remote_search.clear();
                                                    }
                                                });
                                            });

                                        ui.add_space(4.0);

                                        // Remote File Table (100% full panel width)
                                        let rq = self.remote_search.trim().to_lowercase();
                                        let row_w = (inner_w - 8.0).max(260.0);
                                        let action_w = 34.0_f32;
                                        let kind_w = (row_w * 0.14).clamp(54.0, 86.0);
                                        let size_w = (row_w * 0.15).clamp(60.0, 96.0);
                                        let perm_w = (row_w * 0.14).clamp(52.0, 80.0);
                                        let name_w =
                                            (row_w - perm_w - size_w - kind_w - action_w - 16.0)
                                                .max(120.0);

                                        // Column Header
                                        {
                                            let (hdr_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(row_w, 26.0),
                                                egui::Sense::hover(),
                                            );
                                            let p = ui.painter();
                                            let mut x = hdr_rect.left() + 8.0;
                                            let cy = hdr_rect.center().y;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "NAME",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            x += name_w + 6.0;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "PERM",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            x += perm_w;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "SIZE",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            x += size_w;
                                            p.text(
                                                egui::pos2(x, cy),
                                                egui::Align2::LEFT_CENTER,
                                                "KIND",
                                                FontId::proportional(11.5),
                                                theme::text_muted(),
                                            );
                                            p.line_segment(
                                                [
                                                    egui::pos2(hdr_rect.left(), hdr_rect.bottom()),
                                                    egui::pos2(hdr_rect.right(), hdr_rect.bottom()),
                                                ],
                                                Stroke::new(1.0_f32, theme::border_subtle()),
                                            );
                                        }

                                        ScrollArea::vertical()
                                            .id_salt("sftp_remote_table_scroll")
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| {
                                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                                for (row_idx, entry) in
                                                    tab.sftp_entries.iter().enumerate()
                                                {
                                                    if !rq.is_empty()
                                                        && !entry
                                                            .name
                                                            .to_lowercase()
                                                            .contains(&rq)
                                                    {
                                                        continue;
                                                    }

                                                    let (row_rect, row_resp) =
                                                        ui.allocate_exact_size(
                                                            Vec2::new(row_w, 33.0),
                                                            egui::Sense::click(),
                                                        );
                                                    let row_resp = row_resp.on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    );

                                                    // Right-aligned Download (<-) button
                                                    let btn_rect = egui::Rect::from_min_size(
                                                        egui::pos2(
                                                            row_rect.right() - 30.0,
                                                            row_rect.center().y - 11.0,
                                                        ),
                                                        Vec2::new(26.0, 22.0),
                                                    );
                                                    let btn_resp = if !entry.is_dir {
                                                        Some(
                                                            ui.interact(
                                                                btn_rect,
                                                                egui::Id::new((
                                                                    "remote_get",
                                                                    row_idx,
                                                                )),
                                                                egui::Sense::click(),
                                                            )
                                                            .on_hover_cursor(
                                                                egui::CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text(
                                                                "Download to active local folder",
                                                            ),
                                                        )
                                                    } else {
                                                        None
                                                    };

                                                    let row_hovered = row_resp.hovered()
                                                        || btn_resp
                                                            .as_ref()
                                                            .map(|r| r.hovered())
                                                            .unwrap_or(false);

                                                    let painter = ui.painter().clone();
                                                    if row_hovered {
                                                        painter.rect_filled(
                                                            row_rect,
                                                            CornerRadius::same(4),
                                                            theme::bg_card_hover(),
                                                        );
                                                    }
                                                    painter.line_segment(
                                                        [
                                                            egui::pos2(
                                                                row_rect.left(),
                                                                row_rect.bottom(),
                                                            ),
                                                            egui::pos2(
                                                                row_rect.right(),
                                                                row_rect.bottom(),
                                                            ),
                                                        ],
                                                        Stroke::new(
                                                            1.0_f32,
                                                            theme::border_subtle(),
                                                        ),
                                                    );

                                                    let cy = row_rect.center().y;
                                                    let mut x = row_rect.left() + 6.0;

                                                    // Name column
                                                    let name_rect = egui::Rect::from_min_size(
                                                        egui::pos2(x, row_rect.top() + 5.0),
                                                        Vec2::new(name_w, 23.0),
                                                    );
                                                    let mut name_ui = ui.new_child(
                                                        egui::UiBuilder::new()
                                                            .max_rect(name_rect)
                                                            .layout(egui::Layout::left_to_right(
                                                                egui::Align::Center,
                                                            )),
                                                    );
                                                    let (ico, name_col) = if entry.is_dir {
                                                        (icons::FOLDER, theme::accent_blue())
                                                    } else {
                                                        (icons::FILE, theme::text_primary())
                                                    };
                                                    let name_rt = if entry.is_dir {
                                                        RichText::new(format!(
                                                            "{ico}  {}",
                                                            entry.name
                                                        ))
                                                        .strong()
                                                        .size(13.5)
                                                        .color(name_col)
                                                    } else {
                                                        RichText::new(format!(
                                                            "{ico}  {}",
                                                            entry.name
                                                        ))
                                                        .size(13.5)
                                                        .color(name_col)
                                                    };
                                                    name_ui.add(
                                                        egui::Label::new(name_rt)
                                                            .selectable(false)
                                                            .truncate(),
                                                    );

                                                    // Perm
                                                    x += name_w + 6.0;
                                                    let perm_str = entry
                                                        .permissions
                                                        .map(|p| format!("{:04o}", p & 0o7777))
                                                        .unwrap_or_else(|| "-".to_string());
                                                    painter.text(
                                                        egui::pos2(x, cy),
                                                        egui::Align2::LEFT_CENTER,
                                                        perm_str,
                                                        FontId::monospace(12.0),
                                                        theme::text_muted(),
                                                    );

                                                    // Size
                                                    x += perm_w;
                                                    let size_str = if entry.is_dir {
                                                        "-".to_string()
                                                    } else {
                                                        format_size(entry.size)
                                                    };
                                                    painter.text(
                                                        egui::pos2(x, cy),
                                                        egui::Align2::LEFT_CENTER,
                                                        size_str,
                                                        FontId::monospace(12.0),
                                                        theme::text_secondary(),
                                                    );

                                                    // Kind
                                                    x += size_w;
                                                    let kind_str =
                                                        entry_kind(&entry.name, entry.is_dir);
                                                    painter.text(
                                                        egui::pos2(x, cy),
                                                        egui::Align2::LEFT_CENTER,
                                                        kind_str,
                                                        FontId::proportional(12.0),
                                                        theme::text_muted(),
                                                    );

                                                    // Right-aligned Download (<-) button
                                                    if let Some(br) = btn_resp {
                                                        let bg = if br.hovered() {
                                                            theme::accent_blue()
                                                        } else if row_hovered {
                                                            Color32::from_rgba_unmultiplied(
                                                                59, 130, 246, 180,
                                                            )
                                                        } else {
                                                            Color32::from_rgba_unmultiplied(
                                                                59, 130, 246, 45,
                                                            )
                                                        };
                                                        let fg = if row_hovered || br.hovered() {
                                                            Color32::WHITE
                                                        } else {
                                                            theme::accent_blue()
                                                        };
                                                        painter.rect_filled(
                                                            btn_rect,
                                                            CornerRadius::same(4),
                                                            bg,
                                                        );
                                                        painter.text(
                                                            btn_rect.center(),
                                                            egui::Align2::CENTER_CENTER,
                                                            icons::ARROW_LEFT,
                                                            FontId::proportional(12.0),
                                                            fg,
                                                        );
                                                        if br.clicked() {
                                                            download_entry = Some(entry.clone());
                                                        }
                                                    }

                                                    if entry.is_dir && row_resp.double_clicked() {
                                                        remote_nav_to = Some(join_remote_path(
                                                            &tab.sftp_path,
                                                            &entry.name,
                                                        ));
                                                    }
                                                }
                                            });
                                    });
                            },
                        );
                    },
                );

                // Edge-to-edge slim Transfer Status Bar (34px tall, vertically centered)
                egui::Frame::new()
                    .fill(theme::bg_window())
                    .stroke(Stroke::new(1.0_f32, theme::border_modal()))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new((total_w - 24.0).max(100.0), 22.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                                if remote_loading {
                                    ui.add(egui::Spinner::new().size(13.0));
                                }
                                if let Some((ref fname, transferred, total)) = remote_progress {
                                    let pct = if total > 0 {
                                        ((transferred as f64 / total as f64) * 100.0).min(100.0)
                                    } else {
                                        0.0
                                    };
                                    let progress_label = if total > 0 {
                                        format!(
                                            "{fname}  ({} / {} — {:.0}%)",
                                            format_size(transferred),
                                            format_size(total),
                                            pct
                                        )
                                    } else {
                                        format!("{fname}  ({})", format_size(transferred))
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(progress_label)
                                                .size(12.0)
                                                .color(theme::text_primary()),
                                        )
                                        .selectable(false)
                                        .truncate(),
                                    );
                                    if total > 0 {
                                        let (bar_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(96.0, 6.0),
                                            egui::Sense::hover(),
                                        );
                                        let p = ui.painter();
                                        p.rect_filled(
                                            bar_rect,
                                            CornerRadius::same(3),
                                            theme::bg_surface(),
                                        );
                                        let fill_w = (bar_rect.width() * (pct as f32 / 100.0))
                                            .clamp(2.0, bar_rect.width());
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                bar_rect.min,
                                                Vec2::new(fill_w, bar_rect.height()),
                                            ),
                                            CornerRadius::same(3),
                                            theme::accent_primary(),
                                        );
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!("{} Cancel", icons::X))
                                                            .size(11.5)
                                                            .color(theme::danger()),
                                                    )
                                                    .fill(Color32::from_rgba_unmultiplied(
                                                        239, 68, 68, 28,
                                                    ))
                                                    .stroke(Stroke::new(
                                                        1.0_f32,
                                                        Color32::from_rgba_unmultiplied(
                                                            239, 68, 68, 90,
                                                        ),
                                                    ))
                                                    .corner_radius(5.0)
                                                    .min_size(Vec2::new(66.0, 20.0)),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                cancel_transfer = true;
                                            }
                                        },
                                    );
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&status_text)
                                                .size(12.0)
                                                .color(theme::text_secondary()),
                                        )
                                        .selectable(false)
                                        .truncate(),
                                    );
                                }
                            },
                        );
                    });
            });

        // Apply deferred actions
        if cancel_transfer {
            if let Some(idx) = self.resolve_sftp_tab_index() {
                self.tabs[idx].cancel_sftp_transfer();
            }
        }
        if trigger_local_refresh {
            self.refresh_local_dir();
        }
        if let Some(path) = local_nav_to {
            self.navigate_local_dir(path);
        }
        if let Some(tid) = select_ssh_tab_id {
            self.sftp_target_tab_id = Some(tid);
            if let Some(idx) = self.resolve_sftp_tab_index() {
                let p = self.tabs[idx].sftp_path.clone();
                self.tabs[idx].request_sftp_list(&p);
            }
        }
        if let Some(profile) = connect_saved_profile {
            self.connect_profile_for_sftp(&profile);
        }
        if let Some(path) = remote_nav_to {
            if let Some(idx) = self.resolve_sftp_tab_index() {
                self.tabs[idx].request_sftp_list(&path);
            }
        }
        if let Some(entry) = upload_entry {
            if let Some(idx) = self.resolve_sftp_tab_index() {
                let remote_path = join_remote_path(&self.tabs[idx].sftp_path, &entry.name);
                let exists_remote = self.tabs[idx]
                    .sftp_entries
                    .iter()
                    .any(|e| !e.is_dir && e.name == entry.name);
                if exists_remote {
                    self.sftp_overwrite_confirm = Some(PendingSftpTransfer::Upload {
                        tab_id: self.tabs[idx].id,
                        filename: entry.name,
                        local_path: entry.path,
                        remote_path,
                    });
                } else {
                    start_sftp_upload(
                        &mut self.tabs[idx],
                        entry.path,
                        remote_path,
                        &entry.name,
                    );
                }
            }
        }
        if let Some(entry) = download_entry {
            if let Some(idx) = self.resolve_sftp_tab_index() {
                let local_dest = self.local_path.join(&entry.name);
                let remote_path = join_remote_path(&self.tabs[idx].sftp_path, &entry.name);
                if local_dest.exists() {
                    self.sftp_overwrite_confirm = Some(PendingSftpTransfer::Download {
                        tab_id: self.tabs[idx].id,
                        filename: entry.name,
                        remote_path,
                        local_path: local_dest,
                    });
                } else {
                    start_sftp_download(
                        &mut self.tabs[idx],
                        remote_path,
                        local_dest,
                        &entry.name,
                    );
                }
            }
        }
    }

}

pub(crate) fn start_sftp_upload(
    tab: &mut TabSession,
    local_path: PathBuf,
    remote_path: String,
    filename: &str,
) {
    tab.sftp_loading = true;
    tab.sftp_status = format!("Uploading {filename} -> {remote_path}...");
    let _ = tab.to_ssh.send(UiToSsh::SftpUpload {
        local_path,
        remote_path,
    });
}

pub(crate) fn start_sftp_download(
    tab: &mut TabSession,
    remote_path: String,
    local_path: PathBuf,
    filename: &str,
) {
    tab.sftp_loading = true;
    tab.sftp_status = format!("Downloading {filename} -> {}...", local_path.display());
    let _ = tab.to_ssh.send(UiToSsh::SftpDownload {
        remote_path,
        local_path,
    });
}

fn entry_kind(name: &str, is_dir: bool) -> String {
    if is_dir {
        return "folder".to_string();
    }
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 8)
        .map(|e| e.to_lowercase())
        .unwrap_or_else(|| "file".to_string())
}


fn available_windows_drives() -> Vec<String> {
    let mut drives = Vec::new();
    for letter in b'C'..=b'Z' {
        let candidate = format!("{}:\\", letter as char);
        if Path::new(&candidate).exists() {
            drives.push(candidate);
        }
    }
    drives
}

fn build_local_breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut crumbs = Vec::new();
    let mut acc = PathBuf::new();
    for comp in path.components() {
        let label = comp.as_os_str().to_string_lossy().to_string();
        if label == "\\" || label == "/" {
            acc.push(comp.as_os_str());
            continue;
        }
        if label.len() == 2 && label.ends_with(':') {
            let root = PathBuf::from(format!("{label}\\"));
            acc = root.clone();
            crumbs.push((label, root));
        } else {
            acc.push(comp.as_os_str());
            crumbs.push((label, acc.clone()));
        }
    }
    if crumbs.is_empty() {
        let norm = normalize_local_path(path.to_path_buf());
        crumbs.push((norm.display().to_string(), norm));
    }
    crumbs
}

/// Pure-Rust UTC `YYYY-MM-DD HH:MM` formatter without extra dependencies.
pub(crate) fn format_unix_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hours = rem / 3600;
    let mins = (rem % 3600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02} {hours:02}:{mins:02}")
}


fn join_remote_path(base: &str, name: &str) -> String {
    if base == "/" {
        format!("/{name}")
    } else {
        format!("{}/{}", base.trim_end_matches('/'), name)
    }
}

fn parent_remote_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" {
        return "/".to_string();
    }
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(pos) => trimmed[..pos].to_string(),
        None => "..".to_string(),
    }
}

fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

