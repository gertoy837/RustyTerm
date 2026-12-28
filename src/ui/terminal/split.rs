use super::{paint_terminal_grid_and_cursor, pos_to_term_cell, translate_key};
use crate::app::{
    MainView, RustyTermApp, SplitDropResult, SplitDropZone, MAX_TERM_FONT_SIZE, MIN_TERM_FONT_SIZE,
    SCROLLBACK_LEN,
};
use crate::ssh::{ConnectionState, UiToSsh};
use crate::theme;
use eframe::egui::{self, Color32, CornerRadius, Event, FontId, Key, Margin, RichText, Stroke, Vec2};
use egui_phosphor::regular as icons;

impl RustyTermApp {
    pub(super) fn apply_split_drop(&mut self, drag_idx: usize, res: SplitDropResult) {
        let Some(drag_tab) = self.tabs.get(drag_idx) else {
            return;
        };
        let drag_id = drag_tab.id;

        match res {
            SplitDropResult::SplitTarget {
                target_tab_id,
                zone,
            } => {
                if drag_id == target_tab_id {
                    return;
                }
                self.sync_split_groups();
                if let Some(gi) = self.active_split_group_index() {
                    if !self.split_groups[gi].root.contains(drag_id)
                        && self.split_groups[gi].root.leaf_count() < 4
                    {
                        if self.split_group_index_for_tab(drag_id).is_some() {
                            self.remove_tab_from_split(drag_id);
                        }
                        if let Some(cur_gi) = self.split_group_index_for_tab(target_tab_id) {
                            self.split_groups[cur_gi]
                                .root
                                .split_leaf(target_tab_id, drag_id, zone);
                            self.split_groups[cur_gi].last_active_tab_id = drag_id;
                        }
                    }
                } else {
                    // Create a brand new SplitGroup while keeping all existing SplitGroups intact
                    if self.split_group_index_for_tab(drag_id).is_some() {
                        self.remove_tab_from_split(drag_id);
                    }
                    self.create_split_group(target_tab_id, drag_id, zone);
                }
                self.active_tab = drag_idx;
                self.main_view = MainView::Terminal;
                self.request_terminal_focus = true;
            }
            SplitDropResult::Swap { a_id, b_id } => {
                if a_id != b_id {
                    if let Some(gi) = self.active_split_group_index() {
                        self.split_groups[gi].root.swap_leaves(a_id, b_id);
                        self.split_groups[gi].last_active_tab_id = drag_id;
                    }
                    self.active_tab = drag_idx;
                    self.main_view = MainView::Terminal;
                    self.request_terminal_focus = true;
                }
            }
            SplitDropResult::Replace { target_tab_id } => {
                if target_tab_id != drag_id {
                    if let Some(gi) = self.active_split_group_index() {
                        if self.split_group_index_for_tab(drag_id).is_some() {
                            self.remove_tab_from_split(drag_id);
                        }
                        if let Some(cur_gi) = self.split_group_index_for_tab(target_tab_id) {
                            self.split_groups[cur_gi]
                                .root
                                .replace_leaf(target_tab_id, drag_id);
                            self.split_groups[cur_gi].last_active_tab_id = drag_id;
                        } else if gi < self.split_groups.len() {
                            self.split_groups[gi]
                                .root
                                .replace_leaf(target_tab_id, drag_id);
                            self.split_groups[gi].last_active_tab_id = drag_id;
                        }
                    }
                    self.active_tab = drag_idx;
                    self.main_view = MainView::Terminal;
                    self.request_terminal_focus = true;
                }
            }
        }
    }

    pub(super) fn render_split_drop_overlay(
        &self,
        ctx: &egui::Context,
        panel_rect: egui::Rect,
        panes: &[(u64, egui::Rect)],
        drag_idx: usize,
    ) -> Option<SplitDropResult> {
        let pos = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()))?;
        if !panel_rect.contains(pos) || panes.is_empty() {
            let _ = ctx.animate_value_with_time(egui::Id::new("split_ghost_alpha"), 0.0, 0.12);
            return None;
        }
        let drag_tab = self.tabs.get(drag_idx)?;
        let drag_tab_id = drag_tab.id;
        let drag_title = drag_tab.title.as_str();
        let pane_count = panes.len();
        let drag_in_visible_panes = panes.iter().any(|(id, _)| *id == drag_tab_id);

        let &(target_tab_id, target_pane) = panes
            .iter()
            .find(|(_, r)| r.contains(pos))
            .unwrap_or(&panes[0]);

        let target_title = self
            .tab_index_by_id(target_tab_id)
            .map(|i| self.tabs[i].title.as_str())
            .unwrap_or("Pane");

        // Relative pointer position inside the hovered pane (0.0..=1.0)
        let rel_x =
            ((pos.x - target_pane.left()) / target_pane.width().max(1.0)).clamp(0.0, 1.0);
        let rel_y =
            ((pos.y - target_pane.top()) / target_pane.height().max(1.0)).clamp(0.0, 1.0);

        let edge_zone: Option<SplitDropZone> = if rel_x < 0.25 {
            Some(SplitDropZone::Left)
        } else if rel_x > 0.75 {
            Some(SplitDropZone::Right)
        } else if rel_y < 0.25 {
            Some(SplitDropZone::Top)
        } else if rel_y > 0.75 {
            Some(SplitDropZone::Bottom)
        } else {
            None
        };

        let (target_preview, dim_rect, badge_label, drop_action): (
            egui::Rect,
            Option<egui::Rect>,
            String,
            SplitDropResult,
        ) = if drag_in_visible_panes {
            if target_tab_id == drag_tab_id {
                let _ = ctx.animate_value_with_time(egui::Id::new("split_ghost_alpha"), 0.0, 0.12);
                return None;
            }
            (
                target_pane.shrink(4.0),
                None,
                format!("{}  Swap Ã‚Â· {target_title}", icons::ARROWS_LEFT_RIGHT),
                SplitDropResult::Swap {
                    a_id: drag_tab_id,
                    b_id: target_tab_id,
                },
            )
        } else if pane_count >= 4 {
            (
                target_pane.shrink(4.0),
                None,
                format!("{}  Replace Ã‚Â· {target_title}", icons::ARROWS_LEFT_RIGHT),
                SplitDropResult::Replace { target_tab_id },
            )
        } else {
            let effective_zone = match edge_zone {
                Some(z) => Some(z),
                None if pane_count == 1 => Some(SplitDropZone::Right),
                None => None,
            };

            if let Some(zone) = effective_zone {
                let half_w = target_pane.width() * 0.5;
                let half_h = target_pane.height() * 0.5;
                let (preview, rem, dir_icon, dir_name) = match zone {
                    SplitDropZone::Left => (
                        egui::Rect::from_min_size(
                            target_pane.min,
                            Vec2::new(half_w, target_pane.height()),
                        ),
                        egui::Rect::from_min_size(
                            egui::pos2(target_pane.left() + half_w, target_pane.top()),
                            Vec2::new(half_w, target_pane.height()),
                        ),
                        icons::ARROW_LEFT,
                        "Split Left",
                    ),
                    SplitDropZone::Right => (
                        egui::Rect::from_min_size(
                            egui::pos2(target_pane.left() + half_w, target_pane.top()),
                            Vec2::new(half_w, target_pane.height()),
                        ),
                        egui::Rect::from_min_size(
                            target_pane.min,
                            Vec2::new(half_w, target_pane.height()),
                        ),
                        icons::ARROW_RIGHT,
                        "Split Right",
                    ),
                    SplitDropZone::Top => (
                        egui::Rect::from_min_size(
                            target_pane.min,
                            Vec2::new(target_pane.width(), half_h),
                        ),
                        egui::Rect::from_min_size(
                            egui::pos2(target_pane.left(), target_pane.top() + half_h),
                            Vec2::new(target_pane.width(), half_h),
                        ),
                        icons::ARROW_UP,
                        "Split Top",
                    ),
                    SplitDropZone::Bottom => (
                        egui::Rect::from_min_size(
                            egui::pos2(target_pane.left(), target_pane.top() + half_h),
                            Vec2::new(target_pane.width(), half_h),
                        ),
                        egui::Rect::from_min_size(
                            target_pane.min,
                            Vec2::new(target_pane.width(), half_h),
                        ),
                        icons::ARROW_DOWN,
                        "Split Bottom",
                    ),
                };
                (
                    preview.shrink(4.0),
                    Some(rem),
                    format!("{dir_icon}  {dir_name} Ã‚Â· {drag_title}"),
                    SplitDropResult::SplitTarget {
                        target_tab_id,
                        zone,
                    },
                )
            } else {
                (
                    target_pane.shrink(4.0),
                    None,
                    format!("{}  Replace Ã‚Â· {target_title}", icons::ARROWS_LEFT_RIGHT),
                    SplitDropResult::Replace { target_tab_id },
                )
            }
        };

        // Smooth 120ms ghost preview rect morphing & fade-in animation
        let anim_alpha = ctx.animate_value_with_time(egui::Id::new("split_ghost_alpha"), 1.0, 0.12);
        let ax1 = ctx.animate_value_with_time(
            egui::Id::new("split_ghost_x1"),
            target_preview.left(),
            0.12,
        );
        let ay1 = ctx.animate_value_with_time(
            egui::Id::new("split_ghost_y1"),
            target_preview.top(),
            0.12,
        );
        let ax2 = ctx.animate_value_with_time(
            egui::Id::new("split_ghost_x2"),
            target_preview.right(),
            0.12,
        );
        let ay2 = ctx.animate_value_with_time(
            egui::Id::new("split_ghost_y2"),
            target_preview.bottom(),
            0.12,
        );
        let animated_rect = egui::Rect::from_min_max(
            egui::pos2(ax1.min(ax2 - 8.0), ay1.min(ay2 - 8.0)),
            egui::pos2(ax2.max(ax1 + 8.0), ay2.max(ay1 + 8.0)),
        );

        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("split_drop_zone_overlay"),
        ));

        if let Some(rem) = dim_rect {
            let dim_alpha = if theme::is_light() { 22.0 } else { 42.0 } * anim_alpha;
            p.rect_filled(
                rem,
                CornerRadius::same(6),
                Color32::from_black_alpha(dim_alpha as u8),
            );
        }

        let accent = theme::accent_primary();
        let fill_col = accent.gamma_multiply(0.18 * anim_alpha);
        let stroke_col = accent.gamma_multiply(anim_alpha);
        p.rect(
            animated_rect,
            CornerRadius::same(6),
            fill_col,
            Stroke::new(2.0_f32, stroke_col),
            egui::StrokeKind::Inside,
        );

        let badge_font = FontId::proportional(12.5);
        let text_w = ctx.fonts(|f| {
            f.layout_no_wrap(
                badge_label.clone(),
                badge_font.clone(),
                theme::contrast_text_for(accent),
            )
            .size()
            .x
        });
        let badge_w = (text_w + 24.0).clamp(132.0, (animated_rect.width() - 16.0).max(132.0));
        let badge_rect =
            egui::Rect::from_center_size(animated_rect.center(), Vec2::new(badge_w, 30.0));
        p.rect_filled(badge_rect, CornerRadius::same(8), stroke_col);
        p.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            badge_label,
            badge_font,
            theme::contrast_text_for(accent),
        );

        if ctx.input(|i| i.pointer.any_released()) {
            Some(drop_action)
        } else {
            None
        }
    }

    pub(super) fn render_split_terminal(&mut self, ctx: &egui::Context, modal_open: bool) {
        let mut focus_tab_idx: Option<usize> = None;
        let mut remove_pane_id: Option<u64> = None;
        let mut started_pane_drag: Option<usize> = None;
        let mut pending_split_drop: Option<(usize, SplitDropResult)> = None;
        let mut ctx_copy_tab: Option<usize> = None;
        let mut ctx_paste_tab: Option<usize> = None;
        let mut pending_paste_for: Option<(usize, String)> = None;
        let mut ctx_clear_tab: Option<usize> = None;
        let mut ctx_reconnect_tab: Option<usize> = None;
        let mut ctx_disconnect_tab: Option<usize> = None;

        let Some(active_gi) = self.active_split_group_index() else {
            return;
        };
        let split_tree = self.split_groups[active_gi].root.clone();
        let active_tab_id = self.current_tab().id;
        let now = ctx.input(|i| i.time);
        let window_focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let search_or_sftp_focused = ctx.memory(|m| {
            m.has_focus(egui::Id::new("sidebar_host_search"))
                || m.has_focus(egui::Id::new("sftp_path_input"))
        });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg_sidebar())
                    .inner_margin(Margin::same(6)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.available_rect_before_wrap();
                let mut panes: Vec<(u64, egui::Rect)> = Vec::with_capacity(4);
                split_tree.collect_rects(panel_rect, 4.0, &mut panes);

                let font_id = FontId::monospace(self.terminal_font_size);
                let (char_w, row_h) = ui.fonts(|f| {
                    let w = f.glyph_width(&font_id, 'W').max(6.0);
                    let h = f.row_height(&font_id).max(12.0);
                    (w, h)
                });
                let cursor_style = self.settings.cursor_style.clone();

                for &(tab_id, pane_rect) in &panes {
                    let Some(tab_idx) = self.tab_index_by_id(tab_id) else {
                        continue;
                    };
                    let is_focused_pane = tab_id == active_tab_id;

                    let outer_painter = ui.painter_at(pane_rect);
                    outer_painter.rect(
                        pane_rect,
                        CornerRadius::same(6),
                        theme::bg_terminal(),
                        if is_focused_pane {
                            Stroke::new(1.5_f32, theme::accent_primary())
                        } else {
                            Stroke::new(1.0_f32, theme::border_subtle())
                        },
                        egui::StrokeKind::Inside,
                    );

                    // 24px draggable pane header strip (strictly clipped inside pane_rect)
                    let header_h = 24.0_f32;
                    let header_rect = egui::Rect::from_min_size(
                        egui::pos2(pane_rect.left() + 1.0, pane_rect.top() + 1.0),
                        Vec2::new((pane_rect.width() - 2.0).max(10.0), header_h),
                    );
                    let close_btn_rect = egui::Rect::from_min_size(
                        egui::pos2(header_rect.right() - 22.0, header_rect.center().y - 9.0),
                        Vec2::splat(18.0),
                    );

                    let hdr_resp = ui
                        .interact(
                            header_rect,
                            egui::Id::new(("split_pane_hdr", tab_id)),
                            egui::Sense::click_and_drag(),
                        )
                        .on_hover_cursor(if self.dragging_tab_idx.is_some() {
                            egui::CursorIcon::Grabbing
                        } else {
                            egui::CursorIcon::Grab
                        });
                    let close_resp = ui
                        .interact(
                            close_btn_rect,
                            egui::Id::new(("split_pane_close", tab_id)),
                            egui::Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Close pane from split (keeps tab open)");

                    if hdr_resp.drag_started_by(egui::PointerButton::Primary)
                        && !close_resp.hovered()
                    {
                        started_pane_drag = Some(tab_idx);
                    }

                    let hp = ui.painter_at(header_rect);
                    hp.rect_filled(
                        header_rect,
                        CornerRadius {
                            nw: 5,
                            ne: 5,
                            sw: 0,
                            se: 0,
                        },
                        theme::bg_surface(),
                    );
                    hp.line_segment(
                        [
                            egui::pos2(header_rect.left(), header_rect.bottom()),
                            egui::pos2(header_rect.right(), header_rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, theme::border_subtle()),
                    );

                    let dot_color = match &self.tabs[tab_idx].conn_state {
                        ConnectionState::Connected(_) => theme::success(),
                        ConnectionState::Connecting(_) => theme::warning(),
                        ConnectionState::Error(_) => theme::danger(),
                        ConnectionState::Disconnected => theme::text_muted(),
                    };
                    hp.circle_filled(
                        egui::pos2(header_rect.left() + 10.0, header_rect.center().y),
                        3.5,
                        dot_color,
                    );
                    let title_clip_rect = egui::Rect::from_min_max(
                        egui::pos2(header_rect.left() + 20.0, header_rect.top()),
                        egui::pos2(
                            (close_btn_rect.left() - 4.0).max(header_rect.left() + 24.0),
                            header_rect.bottom(),
                        ),
                    );
                    let mut hdr_title_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(title_clip_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    hdr_title_ui.set_clip_rect(title_clip_rect);
                    hdr_title_ui.add(
                        egui::Label::new(
                            RichText::new(&self.tabs[tab_idx].title)
                                .size(12.0)
                                .color(if is_focused_pane {
                                    theme::text_primary()
                                } else {
                                    theme::text_secondary()
                                }),
                        )
                        .selectable(false)
                        .truncate(),
                    );
                    if close_resp.hovered() {
                        hp.rect_filled(
                            close_btn_rect,
                            CornerRadius::same(4),
                            theme::bg_card_hover(),
                        );
                    }
                    hp.text(
                        close_btn_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        icons::X,
                        FontId::proportional(11.0),
                        if close_resp.hovered() {
                            theme::text_primary()
                        } else {
                            theme::text_muted()
                        },
                    );

                    if close_resp.clicked() {
                        remove_pane_id = Some(tab_id);
                        continue;
                    } else if hdr_resp.clicked() {
                        focus_tab_idx = Some(tab_idx);
                    }

                    // Inner terminal area below header
                    let inner_rect = egui::Rect::from_min_max(
                        egui::pos2(pane_rect.left() + 8.0, header_rect.bottom() + 6.0),
                        egui::pos2(pane_rect.right() - 8.0, pane_rect.bottom() - 6.0),
                    );
                    if inner_rect.width() < char_w || inner_rect.height() < row_h {
                        continue;
                    }

                    // Independent PTY cols & rows per pane (clamped >= 1)
                    let new_cols = (inner_rect.width() / char_w).floor().clamp(1.0, 500.0) as u16;
                    let new_rows = (inner_rect.height() / row_h).floor().clamp(1.0, 200.0) as u16;
                    {
                        let tab = &mut self.tabs[tab_idx];
                        if new_cols != tab.term_cols || new_rows != tab.term_rows {
                            tab.term_cols = new_cols;
                            tab.term_rows = new_rows;
                            let saved_scroll = tab.scroll_offset;
                            if saved_scroll > 0 {
                                tab.parser.set_scrollback(0);
                            }
                            tab.parser.set_size(new_rows.max(1), new_cols.max(1));
                            if saved_scroll > 0 {
                                tab.parser.set_scrollback(saved_scroll);
                                tab.scroll_offset = tab.parser.screen().scrollback();
                            }
                        }
                        if tab.is_connected()
                            && (new_cols != tab.pty_cols || new_rows != tab.pty_rows)
                        {
                            tab.pty_cols = new_cols;
                            tab.pty_rows = new_rows;
                            let _ = tab.to_ssh.send(UiToSsh::Resize {
                                cols: new_cols as u32,
                                rows: new_rows as u32,
                            });
                        }
                    }

                    let term_id = ui.make_persistent_id(("terminal_view", tab_id));
                    let response = ui
                        .interact(inner_rect, term_id, egui::Sense::click_and_drag())
                        .on_hover_cursor(egui::CursorIcon::Text);

                    // Mouse text selection per pane (double-click word select + drag-select)
                    if !modal_open && self.dragging_tab_idx.is_none() {
                        let (primary_pressed, primary_down, interact_pos, hover_pos) =
                            ctx.input(|i| {
                                (
                                    i.pointer.primary_pressed(),
                                    i.pointer.primary_down(),
                                    i.pointer.interact_pos(),
                                    i.pointer.hover_pos(),
                                )
                            });
                        if response.double_clicked() {
                            if let Some(pos) = interact_pos.or(hover_pos) {
                                let tab = &mut self.tabs[tab_idx];
                                let (r, c) = pos_to_term_cell(
                                    pos,
                                    inner_rect,
                                    char_w,
                                    row_h,
                                    tab.term_rows,
                                    tab.term_cols,
                                );
                                tab.select_word_at(r, c);
                                focus_tab_idx = Some(tab_idx);
                                response.request_focus();
                                tab.last_input_time = now;
                                self.request_terminal_focus = false;
                            }
                        } else if primary_pressed && response.is_pointer_button_down_on() {
                            if let Some(pos) = interact_pos {
                                if inner_rect.contains(pos) {
                                    let tab = &mut self.tabs[tab_idx];
                                    let (r, c) = pos_to_term_cell(
                                        pos,
                                        inner_rect,
                                        char_w,
                                        row_h,
                                        tab.term_rows,
                                        tab.term_cols,
                                    );
                                    tab.selection_start = Some((r, c));
                                    tab.selection_end = Some((r, c));
                                    tab.is_selecting_text = true;
                                    focus_tab_idx = Some(tab_idx);
                                    response.request_focus();
                                    tab.last_input_time = now;
                                    self.request_terminal_focus = false;
                                }
                            }
                        } else if self.tabs[tab_idx].is_selecting_text {
                            if primary_down {
                                ctx.set_cursor_icon(egui::CursorIcon::Text);
                                if let Some(pos) = interact_pos.or(hover_pos) {
                                    let tab = &mut self.tabs[tab_idx];
                                    let (r, c) = pos_to_term_cell(
                                        pos,
                                        inner_rect,
                                        char_w,
                                        row_h,
                                        tab.term_rows,
                                        tab.term_cols,
                                    );
                                    tab.selection_end = Some((r, c));
                                }
                            } else {
                                let tab = &mut self.tabs[tab_idx];
                                tab.is_selecting_text = false;
                                if tab.selection_start == tab.selection_end {
                                    tab.clear_selection();
                                }
                            }
                        }
                    } else if self.tabs[tab_idx].is_selecting_text {
                        self.tabs[tab_idx].is_selecting_text = false;
                    }

                    if response.clicked() || response.secondary_clicked() {
                        focus_tab_idx = Some(tab_idx);
                        response.request_focus();
                        self.tabs[tab_idx].last_input_time = now;
                        self.request_terminal_focus = false;
                    } else if is_focused_pane
                        && self.request_terminal_focus
                        && !modal_open
                        && !search_or_sftp_focused
                    {
                        response.request_focus();
                        self.tabs[tab_idx].last_input_time = now;
                        self.request_terminal_focus = false;
                    }

                    let is_connected = self.tabs[tab_idx].is_connected();
                    let is_connecting = self.tabs[tab_idx].is_connecting();
                    let can_reconnect = self.tabs[tab_idx].is_local()
                        || self.tabs[tab_idx].last_connect_req.is_some();

                    response.context_menu(|ui| {
                        if ui.button("Copy  (Ctrl+Shift+C)").clicked() {
                            ctx_copy_tab = Some(tab_idx);
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(is_connected, egui::Button::new("Paste  (Ctrl+Shift+V)"))
                            .clicked()
                        {
                            ctx_paste_tab = Some(tab_idx);
                            ui.close_menu();
                        }
                        if ui.button("Clear Screen").clicked() {
                            ctx_clear_tab = Some(tab_idx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if is_connected || is_connecting {
                            if ui
                                .button(RichText::new("Disconnect").color(theme::danger()))
                                .clicked()
                            {
                                ctx_disconnect_tab = Some(tab_idx);
                                ui.close_menu();
                            }
                        } else if ui
                            .add_enabled(can_reconnect, egui::Button::new("Reconnect"))
                            .clicked()
                        {
                            ctx_reconnect_tab = Some(tab_idx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Close Pane").clicked() {
                            remove_pane_id = Some(tab_id);
                            ui.close_menu();
                        }
                    });

                    // Compact status view if tab is not yet active/connected
                    let show_pane_status = !is_connected && !self.tabs[tab_idx].has_session_output;
                    if show_pane_status {
                        let status_text = match &self.tabs[tab_idx].conn_state {
                            ConnectionState::Connecting(t) => format!("Connecting to {t}..."),
                            ConnectionState::Error(e) => format!("Connection Failed:\n{e}"),
                            _ => "Idle tab Ã¢â‚¬â€ select a Saved Host or Local Terminal".to_string(),
                        };
                        let sp = ui.painter_at(inner_rect);
                        sp.text(
                            inner_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            status_text,
                            FontId::proportional(13.0),
                            theme::text_secondary(),
                        );
                        continue;
                    }

                    // Focus lock & keyboard input ONLY for the active focused split pane
                    let has_term_focus = is_focused_pane
                        && ctx.memory(|m| m.has_focus(term_id))
                        && !modal_open
                        && !search_or_sftp_focused;
                    if has_term_focus {
                        ctx.memory_mut(|mem| {
                            mem.set_focus_lock_filter(
                                term_id,
                                egui::EventFilter {
                                    tab: true,
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    escape: true,
                                },
                            );
                        });
                    }
                    let cursor_focused = has_term_focus && window_focused;

                    // Scrollback works on whichever pane the pointer hovers
                    if response.hovered() {
                        let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
                        if scroll_delta.abs() > 0.5 {
                            let tab = &mut self.tabs[tab_idx];
                            let raw_lines = (scroll_delta / row_h).round() as isize;
                            let lines = if raw_lines == 0 {
                                if scroll_delta > 0.0 { 3 } else { -3 }
                            } else {
                                raw_lines
                            };
                            let new_offset = if lines > 0 {
                                tab.scroll_offset
                                    .saturating_add(lines as usize)
                                    .min(SCROLLBACK_LEN)
                            } else {
                                tab.scroll_offset.saturating_sub((-lines) as usize)
                            };
                            tab.parser.set_scrollback(new_offset);
                            tab.scroll_offset = tab.parser.screen().scrollback();
                        }
                    }

                    if has_term_focus && is_connected {
                        let app_cursor = self.tabs[tab_idx]
                            .parser
                            .screen()
                            .application_cursor();
                        let has_selection = {
                            let t = &self.tabs[tab_idx];
                            t.selection_start.is_some()
                                && t.selection_end.is_some()
                                && t.selection_start != t.selection_end
                        };
                        let events = ui.input(|i| i.events.clone());
                        let mut out_bytes = Vec::new();
                        let mut handled_paste_event = false;
                        let mut handled_ctrl_c = false;

                        for ev in events {
                            match ev {
                                Event::Copy => {
                                    handled_ctrl_c = true;
                                    if has_selection {
                                        ctx_copy_tab = Some(tab_idx);
                                    } else {
                                        out_bytes.push(0x03);
                                    }
                                }
                                Event::Paste(text) => {
                                    handled_paste_event = true;
                                    pending_paste_for = Some((tab_idx, text));
                                }
                                Event::Text(text) => {
                                    if !text.chars().all(|c| c.is_control()) {
                                        out_bytes.extend_from_slice(text.as_bytes());
                                    }
                                }
                                Event::Key {
                                    key,
                                    pressed: true,
                                    modifiers,
                                    ..
                                } => {
                                    if modifiers.ctrl && !modifiers.alt {
                                        if key == Key::Plus || key == Key::Equals {
                                            self.terminal_font_size = (self.terminal_font_size
                                                + 1.0)
                                                .min(MAX_TERM_FONT_SIZE);
                                            ctx.request_repaint();
                                            continue;
                                        }
                                        if key == Key::Minus {
                                            self.terminal_font_size = (self.terminal_font_size
                                                - 1.0)
                                                .max(MIN_TERM_FONT_SIZE);
                                            ctx.request_repaint();
                                            continue;
                                        }
                                        if key == Key::Num0 {
                                            self.terminal_font_size =
                                                self.settings.terminal_font_size;
                                            ctx.request_repaint();
                                            continue;
                                        }
                                        if key == Key::C {
                                            if modifiers.shift {
                                                ctx_copy_tab = Some(tab_idx);
                                            } else if !handled_ctrl_c {
                                                handled_ctrl_c = true;
                                                if has_selection {
                                                    ctx_copy_tab = Some(tab_idx);
                                                } else {
                                                    out_bytes.push(0x03);
                                                }
                                            }
                                            continue;
                                        }
                                        if key == Key::V {
                                            if !handled_paste_event {
                                                ctx_paste_tab = Some(tab_idx);
                                            }
                                            continue;
                                        }
                                    }
                                    if let Some(seq) = translate_key(key, modifiers, app_cursor) {
                                        out_bytes.extend_from_slice(seq);
                                    }
                                }
                                _ => {}
                            }
                        }

                        if !out_bytes.is_empty() {
                            let tab = &mut self.tabs[tab_idx];
                            tab.clear_selection();
                            tab.last_input_time = now;
                            if tab.scroll_offset > 0 {
                                tab.scroll_offset = 0;
                                tab.parser.set_scrollback(0);
                            }
                            let _ = tab.to_ssh.send(UiToSsh::SendInput(out_bytes));
                        }
                    }

                    // Render terminal grid & cursor for this pane (shared helper, 1 palette snapshot per pane)
                    let painter = ui.painter_at(inner_rect);
                    let palette = theme::current();
                    let tab = &self.tabs[tab_idx];
                    paint_terminal_grid_and_cursor(
                        ui,
                        ctx,
                        &painter,
                        inner_rect,
                        tab,
                        &font_id,
                        char_w,
                        row_h,
                        &palette,
                        cursor_style.as_str(),
                        cursor_focused,
                        is_connected,
                        now,
                    );
                }

                // Drop zone overlay when dragging a pill tab or pane header
                if let Some(drag_idx) = self.dragging_tab_idx {
                    if let Some(res) =
                        self.render_split_drop_overlay(ctx, panel_rect, &panes, drag_idx)
                    {
                        pending_split_drop = Some((drag_idx, res));
                    }
                }
            });

        if let Some(drag_i) = started_pane_drag {
            self.dragging_tab_idx = Some(drag_i);
        }
        if let Some(idx) = focus_tab_idx {
            if idx < self.tabs.len() {
                self.active_tab = idx;
                let tid = self.tabs[idx].id;
                if let Some(gi) = self.split_group_index_for_tab(tid) {
                    self.split_groups[gi].last_active_tab_id = tid;
                }
            }
        }
        if let Some(tid) = remove_pane_id {
            self.remove_tab_from_split(tid);
        }
        if let Some((drag_idx, res)) = pending_split_drop {
            self.dragging_tab_idx = None;
            self.apply_split_drop(drag_idx, res);
        }
        if let Some(tab_idx) = ctx_copy_tab {
            if let Some(tab) = self.tabs.get_mut(tab_idx) {
                if let Some(contents) = tab.get_selected_text() {
                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                        let _ = clipboard.set_text(contents.clone());
                    }
                    ctx.copy_text(contents);
                    tab.clear_selection();
                }
            }
        }
        if let Some((tab_idx, text)) = pending_paste_for {
            if let Some(tab) = self.tabs.get_mut(tab_idx) {
                tab.last_input_time = now;
                tab.send_paste(&text);
            }
        } else if let Some(tab_idx) = ctx_paste_tab {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(text) = clipboard.get_text() {
                    if let Some(tab) = self.tabs.get_mut(tab_idx) {
                        tab.last_input_time = now;
                        tab.send_paste(&text);
                    }
                }
            }
        }
        if let Some(tab_idx) = ctx_clear_tab {
            if let Some(tab) = self.tabs.get_mut(tab_idx) {
                tab.clear_screen();
            }
        }
        if let Some(tab_idx) = ctx_reconnect_tab {
            let ctx_clone = self.egui_ctx.clone();
            if let Some(tab) = self.tabs.get_mut(tab_idx) {
                tab.reconnect(&ctx_clone);
            }
        }
        if let Some(tab_idx) = ctx_disconnect_tab {
            let ctx_clone = self.egui_ctx.clone();
            if let Some(tab) = self.tabs.get_mut(tab_idx) {
                tab.reset_to_welcome(&ctx_clone);
            }
        }
    }

}
