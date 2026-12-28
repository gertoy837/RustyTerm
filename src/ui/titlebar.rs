use crate::app::{MainView, RustyTermApp, SplitDropZone};
use crate::local_pty::LocalShell;
use crate::ssh::ConnectionState;
use crate::theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, RichText, ScrollArea, Stroke, Vec2,
};
use egui_phosphor::regular as icons;

impl RustyTermApp {
    pub(crate) fn render_tab_bar(&mut self, ctx: &egui::Context) {
        let mut switch_to: Option<usize> = None;
        let mut close_idx: Option<usize> = None;
        let mut split_tab_action: Option<(usize, SplitDropZone)> = None;
        let mut unsplit_tab_id: Option<u64> = None;
        let mut ungroup_split_id: Option<u64> = None;
        let mut close_split_group_id: Option<u64> = None;
        let mut started_tab_drag: Option<usize> = None;
        let mut add_new = false;
        let mut open_local_shell: Option<LocalShell> = None;
        let mut toggle_quick_connect = false;
        let mut toggle_sftp = false;
        let mut disconnect_clicked = false;

        let is_connected = self.current_tab().is_connected();
        let is_connecting = self.current_tab().is_connecting();
        let conn_state = self.current_tab().conn_state.clone();
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        egui::TopBottomPanel::top("session_tab_bar")
            .exact_height(42.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::bg_surface())
                    .inner_margin(Margin {
                        left: 8,
                        right: 12,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                ui.spacing_mut().interact_size.y = 28.0;

                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    // Strict 2-zone split: Left Zone (scrollable pill tabs + "+") | Right Zone (fixed controls)
                    let right_zone_w = if is_connected || is_connecting {
                        562.0_f32
                    } else {
                        466.0_f32
                    };
                    let left_zone_w = (ui.available_width() - right_zone_w).max(120.0);

                    // ZONA KIRI: scrollable pill tabs + "+" + empty draggable space
                    let scroll_out = ui
                        .allocate_ui_with_layout(
                            Vec2::new(left_zone_w, 42.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ScrollArea::horizontal()
                                    .id_salt("tab_bar_scroll")
                                    .max_width(left_zone_w)
                                    .auto_shrink([false, true])
                                    .scroll_bar_visibility(
                                        egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                    )
                                    .horizontal_scroll_offset(self.tab_scroll_offset)
                                    .show(ui, |ui| {
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                                                let active_split_idx = self.active_split_group_index();

                                                // Always show every Split Group as a pill tab in the top bar (never hidden when open)
                                                for (gi, group) in self.split_groups.iter().enumerate()
                                                {
                                                    let count = group.root.leaf_count();
                                                    let is_active_group = active_split_idx == Some(gi)
                                                        && self.main_view == MainView::Terminal;
                                                    let label = format!(
                                                        "{}  {} ({count})",
                                                        icons::SQUARES_FOUR,
                                                        group.title
                                                    );
                                                    let pill_w =
                                                        (label.chars().count() as f32 * 7.2 + 44.0)
                                                            .clamp(112.0, 176.0);
                                                    let (sp_rect, sp_resp) = ui.allocate_exact_size(
                                                        Vec2::new(pill_w, 32.0),
                                                        egui::Sense::click(),
                                                    );
                                                    let sp_resp = sp_resp
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        )
                                                        .on_hover_text(
                                                            "Click to view Split Group \u{00B7} Right-click for options",
                                                        );

                                                    let close_rect = egui::Rect::from_min_size(
                                                        egui::pos2(
                                                            sp_rect.right() - 24.0,
                                                            sp_rect.center().y - 9.0,
                                                        ),
                                                        Vec2::splat(18.0),
                                                    );
                                                    let close_resp = ui
                                                        .interact(
                                                            close_rect,
                                                            egui::Id::new((
                                                                "split_pill_ungroup",
                                                                group.id,
                                                            )),
                                                            egui::Sense::click(),
                                                        )
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        )
                                                        .on_hover_text(
                                                            "Ungroup split (keeps tabs open)",
                                                        );

                                                    let p = ui.painter();
                                                    let bg = if is_active_group {
                                                        theme::bg_card_selected()
                                                    } else if sp_resp.hovered() {
                                                        theme::bg_card_hover()
                                                    } else {
                                                        theme::bg_card()
                                                    };
                                                    let stroke = if is_active_group {
                                                        Stroke::new(
                                                            1.5_f32,
                                                            theme::accent_primary(),
                                                        )
                                                    } else {
                                                        Stroke::new(1.0_f32, theme::border_subtle())
                                                    };
                                                    p.rect(
                                                        sp_rect,
                                                        CornerRadius::same(8),
                                                        bg,
                                                        stroke,
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    p.text(
                                                        egui::pos2(
                                                            sp_rect.left() + 12.0,
                                                            sp_rect.center().y,
                                                        ),
                                                        egui::Align2::LEFT_CENTER,
                                                        label,
                                                        FontId::proportional(12.5),
                                                        if is_active_group {
                                                            if theme::is_light() {
                                                                theme::accent_primary()
                                                            } else {
                                                                theme::accent_soft()
                                                            }
                                                        } else {
                                                            theme::text_secondary()
                                                        },
                                                    );

                                                    if is_active_group
                                                        || sp_resp.hovered()
                                                        || close_resp.hovered()
                                                    {
                                                        if close_resp.hovered() {
                                                            p.rect_filled(
                                                                close_rect,
                                                                CornerRadius::same(4),
                                                                if theme::is_light() {
                                                                    Color32::from_black_alpha(18)
                                                                } else {
                                                                    Color32::from_white_alpha(20)
                                                                },
                                                            );
                                                        }
                                                        p.text(
                                                            close_rect.center(),
                                                            egui::Align2::CENTER_CENTER,
                                                            icons::X,
                                                            FontId::proportional(11.0),
                                                            if close_resp.hovered() {
                                                                theme::text_primary()
                                                            } else {
                                                                theme::text_muted()
                                                            },
                                                        );
                                                    }

                                                    let gid = group.id;
                                                    sp_resp.context_menu(|ui| {
                                                        if ui
                                                            .button("Ungroup Split (Keep Tabs)")
                                                            .clicked()
                                                        {
                                                            ungroup_split_id = Some(gid);
                                                            ui.close_menu();
                                                        }
                                                        ui.separator();
                                                        if ui
                                                            .button(
                                                                RichText::new(
                                                                    "Close All Tabs in Split",
                                                                )
                                                                .color(theme::danger()),
                                                            )
                                                            .clicked()
                                                        {
                                                            close_split_group_id = Some(gid);
                                                            ui.close_menu();
                                                        }
                                                    });

                                                    if close_resp.clicked() {
                                                        ungroup_split_id = Some(gid);
                                                    } else if sp_resp.clicked() {
                                                        let target_tid = group.last_active_tab_id;
                                                        if let Some(tidx) = self
                                                            .tab_index_by_id(target_tid)
                                                            .or_else(|| {
                                                                self.tab_index_by_id(
                                                                    group.root.first_leaf(),
                                                                )
                                                            })
                                                        {
                                                            switch_to = Some(tidx);
                                                        }
                                                    }
                                                }

                                                for (idx, tab) in self.tabs.iter().enumerate() {
                                                    if self.split_group_index_for_tab(tab.id).is_some()
                                                    {
                                                        continue;
                                                    }
                                                    let is_active = idx == self.active_tab
                                                        && self.main_view == MainView::Terminal;
                                                    let dot_color = match tab.conn_state {
                                                        ConnectionState::Connected(_) => {
                                                            Color32::from_rgb(34, 197, 94)
                                                        }
                                                        ConnectionState::Connecting(_) => {
                                                            Color32::from_rgb(245, 158, 11)
                                                        }
                                                        ConnectionState::Error(_) => theme::danger(),
                                                        ConnectionState::Disconnected => {
                                                            theme::text_muted()
                                                        }
                                                    };
                                                    let session_icon = if tab.is_local() {
                                                        icons::TERMINAL_WINDOW
                                                    } else if tab.is_connected()
                                                        || tab.is_connecting()
                                                    {
                                                        icons::HARD_DRIVES
                                                    } else {
                                                        icons::TERMINAL
                                                    };

                                                    ui.push_id(tab.id, |ui| {
                                                        let tab_id =
                                                            egui::Id::new(("pill_tab", tab.id));
                                                        let was_hovered = ui
                                                            .ctx()
                                                            .data(|d| d.get_temp::<bool>(tab_id))
                                                            .unwrap_or(false);

                                                        let est_w =
                                                            (tab.title.chars().count() as f32 * 7.6
                                                                + 66.0)
                                                                .clamp(124.0, 178.0);
                                                        let (tab_rect, tab_resp) = ui
                                                            .allocate_exact_size(
                                                                Vec2::new(est_w, 32.0),
                                                                egui::Sense::click_and_drag(),
                                                            );
                                                        let tab_resp = tab_resp.on_hover_cursor(
                                                            if self.dragging_tab_idx.is_some() {
                                                                egui::CursorIcon::Grabbing
                                                            } else {
                                                                egui::CursorIcon::PointingHand
                                                            },
                                                        );

                                                        let light = theme::is_light();
                                                        let (bg_col, text_col, icon_col) =
                                                            if is_active {
                                                                if tab.is_local() {
                                                                    if light {
                                                                        (
                                                                            Color32::from_rgb(
                                                                                220, 252, 231,
                                                                            ),
                                                                            Color32::from_rgb(
                                                                                21, 128, 61,
                                                                            ),
                                                                            Color32::from_rgb(
                                                                                21, 128, 61,
                                                                            ),
                                                                        )
                                                                    } else {
                                                                        (
                                                                            Color32::from_rgb(
                                                                                21, 49, 44,
                                                                            ),
                                                                            Color32::from_rgb(
                                                                                52, 211, 153,
                                                                            ),
                                                                            Color32::from_rgb(
                                                                                52, 211, 153,
                                                                            ),
                                                                        )
                                                                    }
                                                                } else if tab.is_connected()
                                                                    || tab.is_connecting()
                                                                {
                                                                    if light {
                                                                        (
                                                                            theme::bg_card_selected(),
                                                                            theme::accent_primary(),
                                                                            theme::accent_primary(),
                                                                        )
                                                                    } else {
                                                                        (
                                                                            Color32::from_rgb(
                                                                                30, 39, 64,
                                                                            ),
                                                                            Color32::from_rgb(
                                                                                96, 165, 250,
                                                                            ),
                                                                            Color32::from_rgb(
                                                                                129, 140, 248,
                                                                            ),
                                                                        )
                                                                    }
                                                                } else {
                                                                    (
                                                                        if light {
                                                                            theme::bg_card()
                                                                        } else {
                                                                            theme::bg_card_hover()
                                                                        },
                                                                        theme::text_primary(),
                                                                        theme::text_secondary(),
                                                                    )
                                                                }
                                                            } else {
                                                                let bg = if was_hovered {
                                                                    theme::bg_card_hover()
                                                                } else if light {
                                                                    Color32::from_rgba_unmultiplied(
                                                                        255, 255, 255, 165,
                                                                    )
                                                                } else {
                                                                    theme::bg_card()
                                                                };
                                                                (
                                                                    bg,
                                                                    theme::text_secondary(),
                                                                    theme::text_secondary(),
                                                                )
                                                            };

                                                        let close_rect = if is_active {
                                                            egui::Rect::from_min_size(
                                                                egui::pos2(
                                                                    tab_rect.left() + 8.0,
                                                                    tab_rect.center().y - 9.0,
                                                                ),
                                                                Vec2::splat(18.0),
                                                            )
                                                        } else {
                                                            egui::Rect::from_min_size(
                                                                egui::pos2(
                                                                    tab_rect.right() - 26.0,
                                                                    tab_rect.center().y - 9.0,
                                                                ),
                                                                Vec2::splat(18.0),
                                                            )
                                                        };
                                                        let close_resp = ui
                                                            .interact(
                                                                close_rect,
                                                                tab_id.with("close"),
                                                                egui::Sense::click(),
                                                            )
                                                            .on_hover_cursor(
                                                                egui::CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text("Close tab");

                                                        let is_hovered = tab_resp.hovered()
                                                            || close_resp.hovered();
                                                        ui.ctx().data_mut(|d| {
                                                            d.insert_temp(tab_id, is_hovered)
                                                        });

                                                        let painter = ui.painter().clone();
                                                        painter.rect_filled(
                                                            tab_rect,
                                                            CornerRadius::same(8),
                                                            bg_col,
                                                        );

                                                        if is_active {
                                                            if close_resp.hovered() {
                                                                painter.rect_filled(
                                                                    close_rect,
                                                                    CornerRadius::same(4),
                                                                    if theme::is_light() {
                                                                        Color32::from_black_alpha(18)
                                                                    } else {
                                                                        Color32::from_white_alpha(20)
                                                                    },
                                                                );
                                                            }
                                                            painter.text(
                                                                close_rect.center(),
                                                                egui::Align2::CENTER_CENTER,
                                                                icons::X,
                                                                FontId::proportional(11.5),
                                                                if close_resp.hovered() {
                                                                    theme::text_primary()
                                                                } else {
                                                                    text_col
                                                                },
                                                            );

                                                            let right_icon_pos = egui::pos2(
                                                                tab_rect.right() - 17.0,
                                                                tab_rect.center().y,
                                                            );
                                                            painter.text(
                                                                right_icon_pos,
                                                                egui::Align2::CENTER_CENTER,
                                                                session_icon,
                                                                FontId::proportional(13.5),
                                                                icon_col,
                                                            );

                                                            let title_rect =
                                                                egui::Rect::from_min_max(
                                                                    egui::pos2(
                                                                        close_rect.right() + 6.0,
                                                                        tab_rect.top(),
                                                                    ),
                                                                    egui::pos2(
                                                                        tab_rect.right() - 28.0,
                                                                        tab_rect.bottom(),
                                                                    ),
                                                                );
                                                            let mut title_ui = ui.new_child(
                                                                egui::UiBuilder::new()
                                                                    .max_rect(title_rect)
                                                                    .layout(
                                                                        egui::Layout::left_to_right(
                                                                            egui::Align::Center,
                                                                        ),
                                                                    ),
                                                            );
                                                            title_ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&tab.title)
                                                                        .strong()
                                                                        .size(13.0)
                                                                        .color(text_col),
                                                                )
                                                                .selectable(false)
                                                                .truncate(),
                                                            );
                                                        } else {
                                                            let icon_center = egui::pos2(
                                                                tab_rect.left() + 18.0,
                                                                tab_rect.center().y,
                                                            );
                                                            painter.text(
                                                                icon_center,
                                                                egui::Align2::CENTER_CENTER,
                                                                session_icon,
                                                                FontId::proportional(13.5),
                                                                icon_col,
                                                            );
                                                            let dot_center = egui::pos2(
                                                                icon_center.x + 6.5,
                                                                icon_center.y - 5.5,
                                                            );
                                                            painter.circle_filled(
                                                                dot_center, 4.0, bg_col,
                                                            );
                                                            painter.circle_filled(
                                                                dot_center, 2.8, dot_color,
                                                            );

                                                            if is_hovered {
                                                                if close_resp.hovered() {
                                                                    painter.rect_filled(
                                                                        close_rect,
                                                                        CornerRadius::same(4),
                                                                        if theme::is_light() {
                                                                            Color32::from_black_alpha(18)
                                                                        } else {
                                                                            Color32::from_white_alpha(20)
                                                                        },
                                                                    );
                                                                }
                                                                painter.text(
                                                                    close_rect.center(),
                                                                    egui::Align2::CENTER_CENTER,
                                                                    icons::X,
                                                                    FontId::proportional(11.0),
                                                                    if close_resp.hovered() {
                                                                        theme::text_primary()
                                                                    } else {
                                                                        theme::text_muted()
                                                                    },
                                                                );
                                                            }

                                                            let title_right = if is_hovered {
                                                                close_rect.left() - 4.0
                                                            } else {
                                                                tab_rect.right() - 10.0
                                                            };
                                                            let title_rect =
                                                                egui::Rect::from_min_max(
                                                                    egui::pos2(
                                                                        tab_rect.left() + 33.0,
                                                                        tab_rect.top(),
                                                                    ),
                                                                    egui::pos2(
                                                                        title_right,
                                                                        tab_rect.bottom(),
                                                                    ),
                                                                );
                                                            let mut title_ui = ui.new_child(
                                                                egui::UiBuilder::new()
                                                                    .max_rect(title_rect)
                                                                    .layout(
                                                                        egui::Layout::left_to_right(
                                                                            egui::Align::Center,
                                                                        ),
                                                                    ),
                                                            );
                                                            title_ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&tab.title)
                                                                        .size(13.0)
                                                                        .color(text_col),
                                                                )
                                                                .selectable(false)
                                                                .truncate(),
                                                            );
                                                        }

                                                        if tab_resp
                                                            .drag_started_by(
                                                                egui::PointerButton::Primary,
                                                            )
                                                            && !close_resp.hovered()
                                                        {
                                                            started_tab_drag = Some(idx);
                                                        }

                                                        let in_split_group = self
                                                            .split_group_index_for_tab(tab.id)
                                                            .is_some();
                                                        let active_split_count = active_split_idx
                                                            .and_then(|gi| self.split_groups.get(gi))
                                                            .map(|g| g.root.leaf_count())
                                                            .unwrap_or(0);
                                                        let is_cur_tab = idx == self.active_tab;
                                                        let can_add_split = !is_cur_tab
                                                            && (active_split_idx.is_none()
                                                                || (!in_split_group
                                                                    && active_split_count < 4));
                                                        let can_unsplit = in_split_group;

                                                        tab_resp.context_menu(|ui| {
                                                            if ui
                                                                .add_enabled(
                                                                    can_add_split,
                                                                    egui::Button::new("Split Right"),
                                                                )
                                                                .clicked()
                                                            {
                                                                split_tab_action =
                                                                    Some((idx, SplitDropZone::Right));
                                                                ui.close_menu();
                                                            }
                                                            if ui
                                                                .add_enabled(
                                                                    can_add_split,
                                                                    egui::Button::new("Split Down"),
                                                                )
                                                                .clicked()
                                                            {
                                                                split_tab_action =
                                                                    Some((idx, SplitDropZone::Bottom));
                                                                ui.close_menu();
                                                            }
                                                            if can_unsplit {
                                                                if ui
                                                                    .button("Remove from Split")
                                                                    .clicked()
                                                                {
                                                                    unsplit_tab_id = Some(tab.id);
                                                                    ui.close_menu();
                                                                }
                                                            }
                                                            ui.separator();
                                                            if ui
                                                                .button(
                                                                    RichText::new("Close Tab")
                                                                        .color(theme::danger()),
                                                                )
                                                                .clicked()
                                                            {
                                                                close_idx = Some(idx);
                                                                ui.close_menu();
                                                            }
                                                        });

                                                        if close_resp.clicked() {
                                                            close_idx = Some(idx);
                                                        } else if tab_resp.clicked()
                                                            && self.dragging_tab_idx.is_none()
                                                        {
                                                            switch_to = Some(idx);
                                                        }
                                                    });
                                                }

                                                // "+" button right next to the last tab (28x28)
                                                let (plus_rect, plus_resp) = ui
                                                    .allocate_exact_size(
                                                        Vec2::splat(28.0),
                                                        egui::Sense::click(),
                                                    );
                                                let plus_resp = plus_resp
                                                    .on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    )
                                                    .on_hover_text("New tab");
                                                if plus_resp.hovered() {
                                                    ui.painter().rect_filled(
                                                        plus_rect,
                                                        CornerRadius::same(7),
                                                        theme::bg_card_hover(),
                                                    );
                                                }
                                                ui.painter().text(
                                                    plus_rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    icons::PLUS,
                                                    FontId::proportional(14.0),
                                                    if plus_resp.hovered() {
                                                        if theme::is_light() {
                                                            theme::text_primary()
                                                        } else {
                                                            theme::text_on_accent()
                                                        }
                                                    } else {
                                                        theme::text_secondary()
                                                    },
                                                );
                                                if plus_resp.clicked() {
                                                    add_new = true;
                                                }

                                                // Remaining empty space to the right of "+" stays draggable
                                                let rem_drag_w = ui.available_width();
                                                if rem_drag_w > 8.0 {
                                                    let (_, drag_resp) = ui.allocate_exact_size(
                                                        Vec2::new(rem_drag_w, 42.0),
                                                        egui::Sense::click_and_drag(),
                                                    );
                                                    if drag_resp.drag_started_by(
                                                        egui::PointerButton::Primary,
                                                    ) {
                                                        ctx.send_viewport_cmd(
                                                            egui::ViewportCommand::StartDrag,
                                                        );
                                                    }
                                                    if drag_resp.double_clicked() {
                                                        ctx.send_viewport_cmd(
                                                            egui::ViewportCommand::Maximized(
                                                                !is_maximized,
                                                            ),
                                                        );
                                                    }
                                                }
                                            },
                                        );
                                    })
                            },
                        )
                        .inner;

                    // Convert vertical mouse wheel to horizontal scroll when hovering over tab bar
                    self.tab_scroll_offset = scroll_out.state.offset.x;
                    if let Some(hover_pos) = ctx.input(|i| i.pointer.hover_pos()) {
                        if scroll_out.inner_rect.contains(hover_pos) {
                            let wheel_y = ctx.input(|i| i.smooth_scroll_delta.y);
                            if wheel_y.abs() > 0.5 {
                                let max_offset = (scroll_out.content_size.x
                                    - scroll_out.inner_rect.width())
                                .max(0.0);
                                self.tab_scroll_offset =
                                    (self.tab_scroll_offset - wheel_y).clamp(0.0, max_offset);
                                ctx.request_repaint();
                            }
                        }
                    }

                    // ZONA KANAN (Fixed): window controls (-, square, x) + 28px pills/buttons
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_zone_w, 42.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        ui.add_space(6.0);

                        // Window Close button (x) with soft red hover
                        let (close_rect, close_resp) = ui.allocate_exact_size(
                            Vec2::new(30.0, 28.0),
                            egui::Sense::click(),
                        );
                        if close_resp.hovered() {
                            ui.painter().rect_filled(
                                close_rect,
                                CornerRadius::same(5),
                                Color32::from_rgba_unmultiplied(248, 81, 73, 210),
                            );
                        }
                        ui.painter().text(
                            close_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            icons::X,
                            FontId::proportional(13.0),
                            if close_resp.hovered() {
                                theme::text_on_accent()
                            } else {
                                theme::text_secondary()
                            },
                        );
                        if close_resp.on_hover_text("Close").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        // Window Maximize / Restore button
                        let (max_rect, max_resp) = ui.allocate_exact_size(
                            Vec2::new(30.0, 28.0),
                            egui::Sense::click(),
                        );
                        if max_resp.hovered() {
                            ui.painter().rect_filled(
                                max_rect,
                                CornerRadius::same(5),
                                theme::bg_card_hover(),
                            );
                        }
                        ui.painter().text(
                            max_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            if is_maximized {
                                icons::CORNERS_IN
                            } else {
                                icons::SQUARE
                            },
                            FontId::proportional(12.5),
                            if max_resp.hovered() {
                                if theme::is_light() {
                                    theme::text_primary()
                                } else {
                                    theme::text_on_accent()
                                }
                            } else {
                                theme::text_secondary()
                            },
                        );
                        if max_resp
                            .on_hover_text(if is_maximized { "Restore" } else { "Maximize" })
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        }

                        // Window Minimize button
                        let (min_rect, min_resp) = ui.allocate_exact_size(
                            Vec2::new(30.0, 28.0),
                            egui::Sense::click(),
                        );
                        if min_resp.hovered() {
                            ui.painter().rect_filled(
                                min_rect,
                                CornerRadius::same(5),
                                theme::bg_card_hover(),
                            );
                        }
                        ui.painter().text(
                            min_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            icons::MINUS,
                            FontId::proportional(13.0),
                            if min_resp.hovered() {
                                if theme::is_light() {
                                    theme::text_primary()
                                } else {
                                    theme::text_on_accent()
                                }
                            } else {
                                theme::text_secondary()
                            },
                        );
                        if min_resp.on_hover_text("Minimize").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        ui.add_space(6.0);
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                        // Compact 28px status pill badge
                        let (dot_color, pill_bg, short_label, tooltip) = match &conn_state {
                            ConnectionState::Connected(target) => (
                                theme::success(),
                                Color32::from_rgba_unmultiplied(63, 185, 80, 26),
                                "Connected",
                                format!("Connected to {target}"),
                            ),
                            ConnectionState::Connecting(target) => (
                                theme::warning(),
                                Color32::from_rgba_unmultiplied(210, 153, 34, 26),
                                "Connecting",
                                format!("Connecting to {target}..."),
                            ),
                            ConnectionState::Error(err) => (
                                theme::danger(),
                                Color32::from_rgba_unmultiplied(248, 81, 73, 28),
                                "Error",
                                err.clone(),
                            ),
                            ConnectionState::Disconnected => (
                                theme::text_muted(),
                                Color32::from_rgba_unmultiplied(99, 110, 123, 24),
                                "Offline",
                                "Not connected".to_string(),
                            ),
                        };

                        let pill_w = (short_label.len() as f32 * 6.8 + 28.0).max(74.0);
                        let (pill_rect, pill_resp) = ui.allocate_exact_size(
                            Vec2::new(pill_w, 28.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(pill_rect, CornerRadius::same(14), pill_bg);
                        ui.painter().text(
                            egui::pos2(pill_rect.left() + 10.0, pill_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("\u{2022} {short_label}"),
                            FontId::proportional(12.0),
                            dot_color,
                        );
                        pill_resp.on_hover_text(tooltip);

                        // Compact 28px SFTP button
                        let sftp_active = self.main_view == MainView::Sftp;
                        let sftp_btn = egui::Button::new(
                            RichText::new(format!("{} SFTP", icons::ARROWS_LEFT_RIGHT))
                                .size(12.5)
                                .color(if sftp_active {
                                    theme::contrast_text_for(theme::accent_primary())
                                } else {
                                    theme::text_secondary()
                                }),
                        )
                        .fill(if sftp_active {
                            theme::accent_primary()
                        } else {
                            theme::bg_card()
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(6.0)
                        .min_size(Vec2::new(0.0, 28.0));
                        if ui
                            .add(sftp_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            toggle_sftp = true;
                        }

                        if is_connected || is_connecting {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Disconnect")
                                            .size(12.5)
                                            .color(theme::danger()),
                                    )
                                    .fill(Color32::from_rgba_unmultiplied(248, 81, 73, 22))
                                    .stroke(Stroke::NONE)
                                    .corner_radius(6.0)
                                    .min_size(Vec2::new(0.0, 28.0)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                disconnect_clicked = true;
                            }
                        }

                        // Compact 28px Local Terminal button
                        let local_resp = ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "{} Local",
                                        icons::TERMINAL_WINDOW
                                    ))
                                    .size(12.5)
                                    .color(theme::text_secondary()),
                                )
                                .fill(theme::bg_card())
                                .stroke(Stroke::NONE)
                                .corner_radius(6.0)
                                .min_size(Vec2::new(0.0, 28.0)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(
                                "Open Local Terminal (right-click for PowerShell / CMD / WSL)",
                            );
                        if local_resp.clicked() {
                            open_local_shell = Some(LocalShell::Auto);
                        }
                        local_resp.context_menu(|ui| {
                            if ui.button("PowerShell").clicked() {
                                open_local_shell = Some(LocalShell::PowerShell);
                                ui.close_menu();
                            }
                            if ui.button("Command Prompt (CMD)").clicked() {
                                open_local_shell = Some(LocalShell::Cmd);
                                ui.close_menu();
                            }
                            if ui.button("WSL").clicked() {
                                open_local_shell = Some(LocalShell::Wsl);
                                ui.close_menu();
                            }
                        });

                        // Compact 28px Quick Connect button
                        let qc_active = self.new_conn_modal.is_some();
                        let qc_btn = egui::Button::new(
                            RichText::new("Quick Connect")
                                .size(12.5)
                                .color(if qc_active {
                                    theme::contrast_text_for(theme::accent_primary())
                                } else {
                                    theme::text_secondary()
                                }),
                        )
                        .fill(if qc_active {
                            theme::accent_primary()
                        } else {
                            theme::bg_card()
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(6.0)
                        .min_size(Vec2::new(0.0, 28.0));
                        if ui
                            .add(qc_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            toggle_quick_connect = true;
                        }
                    },
                    );
                });
            });

        if let Some(drag_i) = started_tab_drag {
            self.dragging_tab_idx = Some(drag_i);
            self.main_view = MainView::Terminal;
        }
        if let Some(drag_i) = self.dragging_tab_idx {
            if let Some(tab) = self.tabs.get(drag_i) {
                if let Some(pos) = ctx.input(|i| {
                    i.pointer.interact_pos().or_else(|| i.pointer.hover_pos())
                }) {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    let tab_icon = if tab.is_local() {
                        icons::TERMINAL_WINDOW
                    } else if tab.is_connected() || tab.is_connecting() {
                        icons::HARD_DRIVES
                    } else {
                        icons::TERMINAL
                    };
                    let label = format!("{tab_icon}  {}", tab.title);
                    let font_id = FontId::proportional(12.5);
                    let text_w = ctx.fonts(|f| {
                        f.layout_no_wrap(label.clone(), font_id.clone(), theme::text_primary())
                            .size()
                            .x
                    });
                    let pill_rect = egui::Rect::from_min_size(
                        pos + Vec2::new(14.0, 14.0),
                        Vec2::new(text_w + 24.0, 28.0),
                    );
                    let tip_painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::new("tab_drag_split_pill"),
                    ));
                    // Subtle drop shadow under floating pill
                    let shadow_alpha = if theme::is_light() { 26 } else { 90 };
                    tip_painter.rect_filled(
                        pill_rect.translate(Vec2::new(0.0, 3.0)),
                        CornerRadius::same(8),
                        Color32::from_black_alpha(shadow_alpha),
                    );
                    tip_painter.rect(
                        pill_rect,
                        CornerRadius::same(8),
                        theme::bg_card(),
                        Stroke::new(1.0_f32, theme::accent_primary()),
                        egui::StrokeKind::Inside,
                    );
                    tip_painter.text(
                        pill_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        font_id,
                        theme::text_primary(),
                    );
                }
            }
        }
        if let Some((idx, zone)) = split_tab_action {
            self.split_tab_into_current(idx, zone);
        }
        if let Some(tid) = unsplit_tab_id {
            self.remove_tab_from_split(tid);
        }
        if let Some(gid) = ungroup_split_id {
            self.ungroup_split(gid);
        }
        if let Some(gid) = close_split_group_id {
            self.close_split_group_tabs(gid);
        }
        if let Some(idx) = switch_to {
            self.active_tab = idx;
            self.main_view = MainView::Terminal;
            self.request_terminal_focus = true;
        }
        if let Some(idx) = close_idx {
            self.close_tab(idx);
        }
        if add_new {
            self.open_new_tab();
            self.main_view = MainView::Terminal;
            self.request_terminal_focus = true;
        }
        if let Some(shell) = open_local_shell {
            self.open_local_terminal(shell);
        }
        if toggle_quick_connect {
            self.open_new_connection_modal();
        }
        if toggle_sftp {
            if self.main_view == MainView::Sftp {
                self.main_view = MainView::Terminal;
                self.request_terminal_focus = true;
            } else {
                self.open_sftp_view();
            }
        }
        if disconnect_clicked {
            let ctx_clone = self.egui_ctx.clone();
            self.current_tab_mut().reset_to_welcome(&ctx_clone);
        }
    }

}

