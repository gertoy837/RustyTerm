mod split;

use crate::app::{
    ProfileEditor, RustyTermApp, SplitDropResult, TabSession, MAX_TERM_FONT_SIZE,
    MIN_TERM_FONT_SIZE, SCROLLBACK_LEN,
};
use crate::local_pty::LocalShell;
use crate::ssh::{ConnectionState, UiToSsh};
use crate::theme;
use eframe::egui::{
    self, Color32, Event, FontId, Key, Margin, RichText, Stroke, TextFormat, Vec2,
};
use egui::text::LayoutJob;
use egui_phosphor::regular as icons;
use std::borrow::Cow;

impl RustyTermApp {
    pub(crate) fn render_terminal(&mut self, ctx: &egui::Context) {
        self.sync_split_groups();

        let modal_open = self.new_conn_modal.is_some()
            || self.profile_editor.is_some()
            || self.workspace_modal.is_some()
            || self.confirm_bulk_delete_ids.is_some()
            || self.current_tab().host_key_prompt.is_some()
            || self.current_tab().host_key_mismatch.is_some();

        if self.is_viewing_split() {
            self.render_split_terminal(ctx, modal_open);
            return;
        }

        let mut ctx_copy = false;
        let mut ctx_paste = false;
        let mut ctx_clear = false;
        let mut ctx_reconnect = false;
        let mut ctx_disconnect = false;
        let mut open_quick_connect = false;
        let mut open_new_host = false;
        let mut open_local_terminal = false;
        let mut pending_paste_text: Option<String> = None;
        let mut pending_split_drop: Option<(usize, SplitDropResult)> = None;

        let connecting_label = match &self.current_tab().conn_state {
            ConnectionState::Connecting(target) => Some(target.clone()),
            _ => None,
        };
        let error_without_output = match &self.current_tab().conn_state {
            ConnectionState::Error(err) if !self.current_tab().has_session_output => {
                Some(err.clone())
            }
            _ => None,
        };
        let show_welcome = !self.current_tab().is_connected()
            && !self.current_tab().is_connecting()
            && error_without_output.is_none();

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg_terminal())
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                if let Some(drag_idx) = self.dragging_tab_idx {
                    let cur_id = self.current_tab().id;
                    if let Some(res) = self.render_split_drop_overlay(
                        ctx,
                        panel_rect,
                        &[(cur_id, panel_rect)],
                        drag_idx,
                    ) {
                        pending_split_drop = Some((drag_idx, res));
                    }
                }
                // Keep PTY dimensions synced even while showing welcome/connecting view
                let font_id = FontId::monospace(self.terminal_font_size);
                let (char_w, row_h) = ui.fonts(|f| {
                    let w = f.glyph_width(&font_id, 'W').max(6.0);
                    let h = f.row_height(&font_id).max(12.0);
                    (w, h)
                });
                let avail = ui.available_size();
                if avail.x >= char_w && avail.y >= row_h {
                    let new_cols = (avail.x / char_w).floor().clamp(1.0, 500.0) as u16;
                    let new_rows = (avail.y / row_h).floor().clamp(1.0, 200.0) as u16;
                    let tab = &mut self.tabs[self.active_tab];
                    if new_cols != tab.term_cols || new_rows != tab.term_rows {
                        tab.term_cols = new_cols;
                        tab.term_rows = new_rows;
                        // Reset scrollback to 0 during set_size to avoid vt100 0.15.2 grid.rs:125 underflow, then restore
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
                    // Always sync real panel dimensions to PTY whenever connected and out-of-sync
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

                // 1. Elegant Empty State / Welcome View
                if show_welcome {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space((avail.y * 0.22).max(24.0));

                            // Brand logo (from assets/icon.png) or monogram fallback
                            if let Some(tex) = &self.app_logo {
                                ui.add(
                                    egui::Image::new(tex)
                                        .fit_to_exact_size(Vec2::splat(52.0))
                                        .corner_radius(12.0),
                                );
                            } else {
                                let (badge_rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(52.0), egui::Sense::hover());
                                ui.painter().rect_filled(
                                    badge_rect,
                                    14.0,
                                    Color32::from_rgba_unmultiplied(99, 102, 241, 28),
                                );
                                ui.painter().text(
                                    badge_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    ">_",
                                    FontId::monospace(20.0),
                                    theme::accent_soft(),
                                );
                            }

                            ui.add_space(14.0);
                            ui.label(
                                RichText::new("RustyTerm")
                                    .size(26.0)
                                    .strong()
                                    .color(theme::text_secondary()),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Fast, native SSH & SFTP client for Windows")
                                    .size(13.5)
                                    .color(theme::text_muted()),
                            );

                            ui.add_space(22.0);
                            ui.horizontal(|ui| {
                                let total_w = 452.0;
                                let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
                                ui.add_space(pad);

                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("New Connection")
                                                .strong()
                                                .size(13.0)
                                                .color(theme::contrast_text_for(
                                                    theme::accent_primary(),
                                                )),
                                        )
                                        .fill(theme::accent_primary())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(7.0)
                                        .min_size(Vec2::new(142.0, 34.0)),
                                    )
                                    .clicked()
                                {
                                    open_quick_connect = true;
                                }

                                ui.add_space(8.0);

                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "{}  Local Terminal",
                                                icons::TERMINAL_WINDOW
                                            ))
                                            .size(13.0)
                                            .color(theme::text_primary()),
                                        )
                                        .fill(theme::bg_card())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(7.0)
                                        .min_size(Vec2::new(148.0, 34.0)),
                                    )
                                    .clicked()
                                {
                                    open_local_terminal = true;
                                }

                                ui.add_space(8.0);

                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Add Saved Host")
                                                .size(13.0)
                                                .color(theme::text_primary()),
                                        )
                                        .fill(theme::bg_card())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(7.0)
                                        .min_size(Vec2::new(136.0, 34.0)),
                                    )
                                    .clicked()
                                {
                                    open_new_host = true;
                                }
                            });

                            ui.add_space(28.0);
                            ui.horizontal(|ui| {
                                let chips_w = 530.0;
                                let pad = ((ui.available_width() - chips_w) * 0.5).max(0.0);
                                ui.add_space(pad);
                                render_shortcut_chip(ui, "Ctrl+Shift+V", "Paste");
                                ui.add_space(8.0);
                                render_shortcut_chip(ui, "Ctrl+Shift+C", "Copy");
                                ui.add_space(8.0);
                                render_shortcut_chip(ui, "Ctrl +/-/0", "Zoom");
                                ui.add_space(8.0);
                                render_shortcut_chip(ui, "Right Click", "Menu");
                            });
                        });
                    });
                    return;
                }

                // 2. Clean Connecting State
                if let Some(target) = connecting_label {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space((avail.y * 0.34).max(40.0));
                            ui.spinner();
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(format!("Connecting to {target}..."))
                                    .size(14.5)
                                    .color(theme::text_secondary()),
                            );
                        });
                    });
                    return;
                }

                // 3. Clean Error State (before any terminal output)
                if let Some(err) = error_without_output {
                    let has_reconnect = self.current_tab().last_connect_req.is_some();
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(((avail.y - 140.0) * 0.45).max(36.0));
                            ui.label(
                                RichText::new("Connection Failed")
                                    .size(20.0)
                                    .strong()
                                    .color(theme::danger()),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(err)
                                    .size(13.5)
                                    .color(theme::text_secondary()),
                            );
                            ui.add_space(20.0);

                            let w_reconnect = 108.0_f32;
                            let w_quick = 124.0_f32;
                            let gap = 10.0_f32;
                            let total_w = if has_reconnect {
                                w_reconnect + gap + w_quick
                            } else {
                                w_quick
                            };

                            ui.allocate_ui_with_layout(
                                Vec2::new(total_w, 34.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                                    if has_reconnect
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Reconnect")
                                                        .strong()
                                                        .size(13.0)
                                                        .color(theme::text_on_accent()),
                                                )
                                                .fill(theme::accent_primary())
                                                .stroke(Stroke::NONE)
                                                .corner_radius(7.0)
                                                .min_size(Vec2::new(w_reconnect, 34.0)),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                    {
                                        ctx_reconnect = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Quick Connect")
                                                    .size(13.0)
                                                    .color(theme::text_primary()),
                                            )
                                            .fill(theme::bg_card())
                                            .stroke(Stroke::NONE)
                                            .corner_radius(7.0)
                                            .min_size(Vec2::new(w_quick, 34.0)),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        open_quick_connect = true;
                                    }
                                },
                            );
                        });
                    });
                    return;
                }

                // 4. Active / Interactive Terminal Surface
                let active_tab_id = self.tabs[self.active_tab].id;
                let term_id = ui.make_persistent_id(("terminal_view", active_tab_id));
                let (rect, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
                let response = ui
                    .interact(rect, term_id, egui::Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::Text);

                let now = ctx.input(|i| i.time);
                let search_or_sftp_focused = ctx.memory(|m| {
                    m.has_focus(egui::Id::new("sidebar_host_search"))
                        || m.has_focus(egui::Id::new("sftp_path_input"))
                });

                // Mouse text selection (double-click word select + drag-select)
                if !modal_open && self.dragging_tab_idx.is_none() {
                    let (primary_pressed, primary_down, interact_pos, hover_pos) = ctx.input(|i| {
                        (
                            i.pointer.primary_pressed(),
                            i.pointer.primary_down(),
                            i.pointer.interact_pos(),
                            i.pointer.hover_pos(),
                        )
                    });
                    if response.double_clicked() {
                        if let Some(pos) = interact_pos.or(hover_pos) {
                            let tab = &mut self.tabs[self.active_tab];
                            let (r, c) = pos_to_term_cell(
                                pos,
                                rect,
                                char_w,
                                row_h,
                                tab.term_rows,
                                tab.term_cols,
                            );
                            tab.select_word_at(r, c);
                            response.request_focus();
                            tab.last_input_time = now;
                            self.request_terminal_focus = false;
                        }
                    } else if primary_pressed && response.is_pointer_button_down_on() {
                        if let Some(pos) = interact_pos {
                            if rect.contains(pos) {
                                let tab = &mut self.tabs[self.active_tab];
                                let (r, c) = pos_to_term_cell(
                                    pos,
                                    rect,
                                    char_w,
                                    row_h,
                                    tab.term_rows,
                                    tab.term_cols,
                                );
                                tab.selection_start = Some((r, c));
                                tab.selection_end = Some((r, c));
                                tab.is_selecting_text = true;
                                response.request_focus();
                                tab.last_input_time = now;
                                self.request_terminal_focus = false;
                            }
                        }
                    } else if self.tabs[self.active_tab].is_selecting_text {
                        if primary_down {
                            ctx.set_cursor_icon(egui::CursorIcon::Text);
                            if let Some(pos) = interact_pos.or(hover_pos) {
                                let tab = &mut self.tabs[self.active_tab];
                                let (r, c) = pos_to_term_cell(
                                    pos,
                                    rect,
                                    char_w,
                                    row_h,
                                    tab.term_rows,
                                    tab.term_cols,
                                );
                                tab.selection_end = Some((r, c));
                            }
                        } else {
                            let tab = &mut self.tabs[self.active_tab];
                            tab.is_selecting_text = false;
                            if tab.selection_start == tab.selection_end {
                                tab.clear_selection();
                            }
                        }
                    }
                } else if self.tabs[self.active_tab].is_selecting_text {
                    self.tabs[self.active_tab].is_selecting_text = false;
                }

                if response.clicked() || response.secondary_clicked() {
                    response.request_focus();
                    self.tabs[self.active_tab].last_input_time = now;
                    self.request_terminal_focus = false;
                } else if self.request_terminal_focus && !modal_open && !search_or_sftp_focused {
                    response.request_focus();
                    self.tabs[self.active_tab].last_input_time = now;
                    self.request_terminal_focus = false;
                }

                let is_connected = self.tabs[self.active_tab].is_connected();
                let is_connecting = self.tabs[self.active_tab].is_connecting();
                let can_reconnect = self.tabs[self.active_tab].is_local()
                    || self.tabs[self.active_tab].last_connect_req.is_some();

                response.context_menu(|ui| {
                    if ui.button("Copy  (Ctrl+Shift+C)").clicked() {
                        ctx_copy = true;
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(is_connected, egui::Button::new("Paste  (Ctrl+Shift+V)"))
                        .clicked()
                    {
                        ctx_paste = true;
                        ui.close_menu();
                    }
                    if ui.button("Clear Screen").clicked() {
                        ctx_clear = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if is_connected || is_connecting {
                        if ui
                            .button(RichText::new("Disconnect").color(theme::danger()))
                            .clicked()
                        {
                            ctx_disconnect = true;
                            ui.close_menu();
                        }
                    } else if ui
                        .add_enabled(can_reconnect, egui::Button::new("Reconnect"))
                        .clicked()
                    {
                        ctx_reconnect = true;
                        ui.close_menu();
                    }
                });

                let has_term_focus =
                    ctx.memory(|m| m.has_focus(term_id)) && !modal_open && !search_or_sftp_focused;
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
                let window_focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
                let cursor_focused = has_term_focus && window_focused;

                if response.hovered() {
                    let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll_delta.abs() > 0.5 {
                        let tab = &mut self.tabs[self.active_tab];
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

                if has_term_focus && self.tabs[self.active_tab].is_connected() {
                    let app_cursor = self.tabs[self.active_tab]
                        .parser
                        .screen()
                        .application_cursor();
                    let has_selection = {
                        let t = &self.tabs[self.active_tab];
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
                                    ctx_copy = true;
                                } else {
                                    out_bytes.push(0x03);
                                }
                            }
                            Event::Paste(text) => {
                                handled_paste_event = true;
                                pending_paste_text = Some(text);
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
                                        self.terminal_font_size =
                                            (self.terminal_font_size + 1.0).min(MAX_TERM_FONT_SIZE);
                                        ctx.request_repaint();
                                        continue;
                                    }
                                    if key == Key::Minus {
                                        self.terminal_font_size =
                                            (self.terminal_font_size - 1.0).max(MIN_TERM_FONT_SIZE);
                                        ctx.request_repaint();
                                        continue;
                                    }
                                    if key == Key::Num0 {
                                        self.terminal_font_size = self.settings.terminal_font_size;
                                        ctx.request_repaint();
                                        continue;
                                    }
                                    if key == Key::C {
                                        if modifiers.shift {
                                            ctx_copy = true;
                                        } else if !handled_ctrl_c {
                                            handled_ctrl_c = true;
                                            if has_selection {
                                                ctx_copy = true;
                                            } else {
                                                out_bytes.push(0x03);
                                            }
                                        }
                                        continue;
                                    }
                                    if key == Key::V {
                                        if !handled_paste_event {
                                            ctx_paste = true;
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
                        let tab = &mut self.tabs[self.active_tab];
                        tab.clear_selection();
                        tab.last_input_time = now;
                        if tab.scroll_offset > 0 {
                            tab.scroll_offset = 0;
                            tab.parser.set_scrollback(0);
                        }
                        let _ = tab.to_ssh.send(UiToSsh::SendInput(out_bytes));
                    }
                }

                let painter = ui.painter_at(rect);
                let palette = theme::current();
                painter.rect_filled(rect, 0.0, palette.bg_terminal);

                let tab = &self.tabs[self.active_tab];
                paint_terminal_grid_and_cursor(
                    ui,
                    ctx,
                    &painter,
                    rect,
                    tab,
                    &font_id,
                    char_w,
                    row_h,
                    &palette,
                    self.settings.cursor_style.as_str(),
                    cursor_focused,
                    is_connected,
                    now,
                );

                if tab.scroll_offset > 0 {
                    let badge_pos = egui::pos2(rect.right() - 126.0, rect.top() + 4.0);
                    let acc = theme::accent_primary();
                    painter.rect_filled(
                        egui::Rect::from_min_size(badge_pos, Vec2::new(120.0, 22.0)),
                        10.0,
                        Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), 220),
                    );
                    painter.text(
                        badge_pos + Vec2::new(60.0, 11.0),
                        egui::Align2::CENTER_CENTER,
                        format!("Scroll: -{} lines", tab.scroll_offset),
                        FontId::proportional(11.0),
                        theme::contrast_text_for(acc),
                    );
                }
            });

        if let Some((drag_idx, res)) = pending_split_drop {
            self.dragging_tab_idx = None;
            self.apply_split_drop(drag_idx, res);
        }
        if open_quick_connect {
            self.open_new_connection_modal();
        }
        if open_new_host {
            self.profile_editor = Some(ProfileEditor::new_empty(
                self.active_workspace_filter.clone(),
            ));
        }
        if open_local_terminal {
            self.open_local_terminal(LocalShell::Auto);
        }
        if ctx_copy {
            self.copy_selected_to_clipboard(ctx);
        }
        if let Some(text) = pending_paste_text {
            let now = ctx.input(|i| i.time);
            self.current_tab_mut().last_input_time = now;
            self.current_tab_mut().send_paste(&text);
        } else if ctx_paste {
            let now = ctx.input(|i| i.time);
            self.current_tab_mut().last_input_time = now;
            self.paste_from_clipboard();
        }
        if ctx_clear {
            self.current_tab_mut().clear_screen();
        }
        if ctx_reconnect {
            let ctx_clone = self.egui_ctx.clone();
            self.current_tab_mut().reconnect(&ctx_clone);
        }
        if ctx_disconnect {
            let ctx_clone = self.egui_ctx.clone();
            self.current_tab_mut().reset_to_welcome(&ctx_clone);
        }
    }

}

fn render_shortcut_chip(ui: &mut egui::Ui, key_label: &str, desc: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
        egui::Frame::new()
            .fill(theme::bg_surface())
            .corner_radius(5.0)
            .inner_margin(Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(key_label)
                        .monospace()
                        .size(11.0)
                        .color(theme::text_secondary()),
                );
            });
        ui.label(RichText::new(desc).size(11.5).color(theme::text_muted()));
    });
}

/// Enables native edge/corner resizing on frameless Windows viewports when not maximized.

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_terminal_grid_and_cursor(
    ui: &egui::Ui,
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: egui::Rect,
    tab: &TabSession,
    font_id: &FontId,
    char_w: f32,
    row_h: f32,
    palette: &theme::ThemePalette,
    cursor_style: &str,
    cursor_focused: bool,
    is_connected: bool,
    now: f64,
) {
    let screen = tab.parser.screen();
    let (cursor_row, cursor_col) = screen.cursor_position();
    let show_cursor = !screen.hide_cursor() && tab.scroll_offset == 0;

    // Blinking cursor timing (530 ms interval, solid while typing, ~0% idle CPU)
    let (draw_filled_cursor, draw_hollow_cursor) = if !show_cursor {
        (false, false)
    } else if cursor_focused && is_connected {
        let elapsed = (now - tab.last_input_time).max(0.0);
        let blink_on = ((elapsed / 0.53).floor() as i64) % 2 == 0;
        let remaining = (0.53 - (elapsed % 0.53)).clamp(0.02, 0.53);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        (blink_on, false)
    } else {
        (false, true)
    };

    let is_block_cursor = cursor_style == "block";
    for row in 0..tab.term_rows {
        let mut job = LayoutJob::default();
        let mut run_text = String::with_capacity(tab.term_cols as usize);
        let mut current_style: Option<(Color32, Color32, bool, bool)> = None;

        for col in 0..tab.term_cols {
            let cell = screen.cell(row, col);
            let is_filled_block_cursor =
                is_block_cursor && draw_filled_cursor && row == cursor_row && col == cursor_col;

            let (ch, fg, bg, underline, italic) = if let Some(c) = cell {
                let mut fg_c =
                    theme::vt_color_to_egui_with_palette(palette, c.fgcolor(), true, c.bold());
                let mut bg_c =
                    theme::vt_color_to_egui_with_palette(palette, c.bgcolor(), false, false);
                if c.inverse() {
                    std::mem::swap(&mut fg_c, &mut bg_c);
                }
                let text = c.contents();
                let ch_str = if text.is_empty() {
                    Cow::Borrowed(" ")
                } else {
                    Cow::Owned(text)
                };
                (ch_str, fg_c, bg_c, c.underline(), c.italic())
            } else {
                (
                    Cow::Borrowed(" "),
                    palette.term_fg,
                    palette.bg_terminal,
                    false,
                    false,
                )
            };

            let (fg, bg) = if is_filled_block_cursor {
                (palette.cursor_fg, palette.cursor_bg)
            } else {
                (fg, bg)
            };

            let style = (fg, bg, underline, italic);
            if current_style == Some(style) {
                run_text.push_str(&ch);
            } else {
                if let Some(prev) = current_style {
                    flush_run(&mut job, &run_text, font_id, prev);
                    run_text.clear();
                }
                current_style = Some(style);
                run_text.push_str(&ch);
            }
        }

        if let Some(prev) = current_style {
            flush_run(&mut job, &run_text, font_id, prev);
        }

        let galley = ui.fonts(|f| f.layout_job(job));
        let pos = egui::pos2(rect.left(), rect.top() + row as f32 * row_h);
        painter.galley(pos, galley, palette.term_fg);
    }

    if let Some(sel) = tab.normalized_selection() {
        paint_selection_highlight(
            painter,
            rect,
            char_w,
            row_h,
            tab.term_rows,
            tab.term_cols,
            sel,
        );
    }

    if cursor_row < tab.term_rows && cursor_col < tab.term_cols {
        let cursor_pos = egui::pos2(
            rect.left() + cursor_col as f32 * char_w,
            rect.top() + cursor_row as f32 * row_h,
        );
        let cursor_rect = egui::Rect::from_min_size(cursor_pos, Vec2::new(char_w, row_h));
        let c_color = palette.cursor_bg;
        let c_dim = Color32::from_rgba_unmultiplied(c_color.r(), c_color.g(), c_color.b(), 140);

        match cursor_style {
            "bar" => {
                if draw_filled_cursor || draw_hollow_cursor {
                    let bar_rect = egui::Rect::from_min_size(cursor_pos, Vec2::new(2.0, row_h));
                    painter.rect_filled(
                        bar_rect,
                        0.0,
                        if draw_filled_cursor { c_color } else { c_dim },
                    );
                }
            }
            "underline" => {
                if draw_filled_cursor || draw_hollow_cursor {
                    let ul_rect = egui::Rect::from_min_size(
                        egui::pos2(cursor_pos.x, cursor_rect.bottom() - 2.0),
                        Vec2::new(char_w, 2.0),
                    );
                    painter.rect_filled(
                        ul_rect,
                        0.0,
                        if draw_filled_cursor { c_color } else { c_dim },
                    );
                }
            }
            _ => {
                if draw_hollow_cursor {
                    painter.rect_stroke(
                        cursor_rect,
                        1.0_f32,
                        Stroke::new(1.0_f32, c_color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }
}

fn flush_run(
    job: &mut LayoutJob,
    text: &str,
    font_id: &FontId,
    (fg, bg, underline, italic): (Color32, Color32, bool, bool),
) {
    if text.is_empty() {
        return;
    }
    let mut format = TextFormat::simple(font_id.clone(), fg);
    if bg != theme::bg_terminal() {
        format.background = bg;
    }
    if underline {
        format.underline = Stroke::new(1.0_f32, fg);
    }
    format.italics = italic;
    job.append(text, 0.0, format);
}

pub(super) fn translate_key(key: Key, modifiers: egui::Modifiers, app_cursor: bool) -> Option<&'static [u8]> {
    if modifiers.ctrl && !modifiers.alt {
        let ctrl_byte: Option<&'static [u8]> = match key {
            Key::A => Some(b"\x01"),
            Key::B => Some(b"\x02"),
            Key::C => Some(b"\x03"),
            Key::D => Some(b"\x04"),
            Key::E => Some(b"\x05"),
            Key::F => Some(b"\x06"),
            Key::G => Some(b"\x07"),
            Key::H => Some(b"\x08"),
            Key::K => Some(b"\x0b"),
            Key::L => Some(b"\x0c"),
            Key::N => Some(b"\x0e"),
            Key::P => Some(b"\x10"),
            Key::R => Some(b"\x12"),
            Key::T => Some(b"\x14"),
            Key::U => Some(b"\x15"),
            Key::W => Some(b"\x17"),
            Key::Z => Some(b"\x1a"),
            _ => None,
        };
        if ctrl_byte.is_some() {
            return ctrl_byte;
        }
    }

    match key {
        Key::Enter => Some(b"\r"),
        Key::Backspace => Some(b"\x7f"),
        Key::Tab => Some(b"\t"),
        Key::Escape => Some(b"\x1b"),
        Key::ArrowUp => Some(if app_cursor { b"\x1bOA" } else { b"\x1b[A" }),
        Key::ArrowDown => Some(if app_cursor { b"\x1bOB" } else { b"\x1b[B" }),
        Key::ArrowRight => Some(if app_cursor { b"\x1bOC" } else { b"\x1b[C" }),
        Key::ArrowLeft => Some(if app_cursor { b"\x1bOD" } else { b"\x1b[D" }),
        Key::Home => Some(b"\x1b[H"),
        Key::End => Some(b"\x1b[F"),
        Key::PageUp => Some(b"\x1b[5~"),
        Key::PageDown => Some(b"\x1b[6~"),
        Key::Insert => Some(b"\x1b[2~"),
        Key::Delete => Some(b"\x1b[3~"),
        Key::F1 => Some(b"\x1bOP"),
        Key::F2 => Some(b"\x1bOQ"),
        Key::F3 => Some(b"\x1bOR"),
        Key::F4 => Some(b"\x1bOS"),
        Key::F5 => Some(b"\x1b[15~"),
        Key::F6 => Some(b"\x1b[17~"),
        Key::F7 => Some(b"\x1b[18~"),
        Key::F8 => Some(b"\x1b[19~"),
        Key::F9 => Some(b"\x1b[20~"),
        Key::F10 => Some(b"\x1b[21~"),
        Key::F11 => Some(b"\x1b[23~"),
        Key::F12 => Some(b"\x1b[24~"),
        _ => None,
    }
}


pub(super) fn pos_to_term_cell(
    pos: egui::Pos2,
    rect: egui::Rect,
    char_w: f32,
    row_h: f32,
    rows: u16,
    cols: u16,
) -> (usize, usize) {
    let max_row = rows.saturating_sub(1) as f32;
    let max_col = cols.saturating_sub(1) as f32;
    let col = ((pos.x - rect.left()) / char_w.max(1.0))
        .floor()
        .clamp(0.0, max_col) as usize;
    let row = ((pos.y - rect.top()) / row_h.max(1.0))
        .floor()
        .clamp(0.0, max_row) as usize;
    (row, col)
}

fn paint_selection_highlight(
    painter: &egui::Painter,
    rect: egui::Rect,
    char_w: f32,
    row_h: f32,
    rows: u16,
    cols: u16,
    sel: ((usize, usize), (usize, usize)),
) {
    let rows = rows as usize;
    let cols = cols as usize;
    if rows == 0 || cols == 0 {
        return;
    }
    let ((sr, sc), (er, ec)) = sel;
    let highlight = theme::accent_primary().gamma_multiply(0.35);
    for r in sr..=er.min(rows - 1) {
        let c0 = if r == sr { sc.min(cols - 1) } else { 0 };
        let c1 = if r == er { ec.min(cols - 1) } else { cols - 1 };
        let sel_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + c0 as f32 * char_w, rect.top() + r as f32 * row_h),
            Vec2::new((c1.saturating_sub(c0) + 1) as f32 * char_w, row_h),
        );
        painter.rect_filled(sel_rect, 2.0, highlight);
    }
}


