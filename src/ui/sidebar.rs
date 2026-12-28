use crate::app::{MainView, ProfileEditor, RustyTermApp, WorkspaceModal};
use crate::config::{self, HostProfile};
use crate::theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Key, Margin, RichText, ScrollArea, Stroke, Vec2,
};
use egui_phosphor::regular as icons;
use std::collections::HashSet;

impl RustyTermApp {
    pub(crate) fn render_sidebar(&mut self, ctx: &egui::Context) {
        let mut connect_idx: Option<(usize, bool)> = None;
        let mut edit_idx: Option<usize> = None;
        let mut duplicate_idx: Option<usize> = None;
        let mut delete_idx: Option<usize> = None;
        let mut move_host_ws: Option<(usize, Option<String>)> = None;
        let mut rename_ws: Option<String> = None;
        let mut delete_ws: Option<String> = None;
        let mut open_new_ws_modal = false;
        let mut bulk_move_ws: Option<Option<String>> = None;
        let mut bulk_connect = false;
        let mut bulk_delete_request = false;
        let mut card_clicked_info: Option<(usize, String)> = None;

        let any_modal_open = self.new_conn_modal.is_some()
            || self.profile_editor.is_some()
            || self.workspace_modal.is_some()
            || self.confirm_bulk_delete_ids.is_some()
            || self.sftp_overwrite_confirm.is_some()
            || self.current_tab().host_key_prompt.is_some()
            || self.current_tab().host_key_mismatch.is_some();

        if !any_modal_open
            && !self.selected_host_ids.is_empty()
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.selected_host_ids.clear();
        }

        let sidebar_resp = egui::SidePanel::left("hosts_sidebar")
            .resizable(true)
            .default_width(260.0)
            .width_range(220.0..=380.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(theme::bg_sidebar())
                    .inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 12,
                        bottom: 12,
                    }),
            )
            .show(ctx, |ui| {
                // Brand header + compact New Host CTA (zero min_width lock so sidebar resizes freely)
                let hdr_row = alloc_row_rect(ui, 30.0);
                let mut hdr_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(hdr_row)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                hdr_ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                hdr_ui.spacing_mut().interact_size.y = 28.0;
                hdr_ui.spacing_mut().item_spacing = Vec2::new(7.0, 0.0);
                if let Some(tex) = &self.app_logo {
                    hdr_ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(Vec2::splat(22.0))
                            .corner_radius(5.0),
                    );
                }
                hdr_ui.label(
                    RichText::new("RustyTerm")
                        .size(16.0)
                        .strong()
                        .color(theme::text_primary()),
                );
                hdr_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("+ New Host")
                                    .size(12.5)
                                    .strong()
                                    .color(theme::contrast_text_for(theme::accent_primary())),
                            )
                            .fill(theme::accent_primary())
                            .stroke(Stroke::NONE)
                            .corner_radius(6.0)
                            .min_size(Vec2::new(0.0, 28.0)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.profile_editor = Some(ProfileEditor::new_empty(
                            self.active_workspace_filter.clone(),
                        ));
                    }
                });

                ui.add_space(12.0);

                // Clean borderless search box (zero min_width lock, comfortable padding, boxed clear button)
                let search_rect = alloc_row_rect(ui, 32.0);
                ui.painter().rect_filled(
                    search_rect,
                    CornerRadius::same(7),
                    theme::bg_card(),
                );
                ui.painter().text(
                    egui::pos2(search_rect.left() + 14.0, search_rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    icons::MAGNIFYING_GLASS,
                    FontId::proportional(13.0),
                    theme::text_muted(),
                );

                let clr_rect = egui::Rect::from_min_size(
                    egui::pos2(search_rect.right() - 26.0, search_rect.center().y - 10.0),
                    Vec2::splat(20.0),
                );
                let text_rect = egui::Rect::from_min_max(
                    egui::pos2(search_rect.left() + 28.0, search_rect.top() + 5.0),
                    egui::pos2(
                        (clr_rect.left() - 6.0).max(search_rect.left() + 48.0),
                        search_rect.bottom() - 5.0,
                    ),
                );
                let mut search_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                search_ui.set_clip_rect(ui.clip_rect().intersect(text_rect));
                let search_resp = search_ui.add(
                    egui::TextEdit::singleline(&mut self.sidebar_search)
                        .id(egui::Id::new("sidebar_host_search"))
                        .frame(false)
                        .desired_width(text_rect.width().max(40.0))
                        .hint_text("Search hosts..."),
                );
                if search_resp.changed() {
                    ctx.request_repaint();
                }

                if !self.sidebar_search.is_empty() {
                    let clr_resp = ui
                        .interact(
                            clr_rect,
                            egui::Id::new("sidebar_search_clear_btn"),
                            egui::Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Clear search");
                    let clr_fill = if clr_resp.hovered() {
                        theme::accent_primary().gamma_multiply(0.25)
                    } else {
                        theme::bg_card_hover()
                    };
                    let p = ui.painter();
                    p.rect(
                        clr_rect,
                        CornerRadius::same(4),
                        clr_fill,
                        if clr_resp.hovered() {
                            Stroke::new(1.0_f32, theme::accent_primary())
                        } else {
                            Stroke::new(1.0_f32, theme::border_subtle())
                        },
                        egui::StrokeKind::Inside,
                    );
                    p.text(
                        clr_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "\u{00D7}",
                        FontId::proportional(13.5),
                        if clr_resp.hovered() {
                            theme::text_primary()
                        } else {
                            theme::text_secondary()
                        },
                    );
                    if clr_resp.clicked() {
                        self.sidebar_search.clear();
                        search_resp.request_focus();
                        ctx.request_repaint();
                    }
                }

                ui.add_space(10.0);

                // Workspace quick-filter pills: All | <workspaces> | + Workspace
                let ws_bar_rect = alloc_row_rect(ui, 32.0);
                let mut ws_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(ws_bar_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                ws_ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                ws_ui.spacing_mut().interact_size.y = 26.0;
                ws_ui.set_clip_rect(ui.clip_rect().intersect(ws_bar_rect));
                ScrollArea::horizontal()
                    .id_salt("sidebar_ws_pills")
                    .max_width(ws_bar_rect.width())
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(&mut ws_ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                            let all_active = self.active_workspace_filter.is_none();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("All").size(12.0).color(if all_active {
                                            theme::contrast_text_for(theme::accent_primary())
                                        } else {
                                            theme::text_secondary()
                                        }),
                                    )
                                    .fill(if all_active {
                                        theme::accent_primary()
                                    } else {
                                        theme::bg_card()
                                    })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(6.0)
                                    .min_size(Vec2::new(36.0, 24.0)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.active_workspace_filter = None;
                            }

                            for ws in &self.workspaces {
                                let is_ws_active =
                                    self.active_workspace_filter.as_deref() == Some(ws.as_str());
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(ws).size(12.0).color(if is_ws_active {
                                                theme::contrast_text_for(theme::accent_primary())
                                            } else {
                                                theme::text_secondary()
                                            }),
                                        )
                                        .fill(if is_ws_active {
                                            theme::accent_primary()
                                        } else {
                                            theme::bg_card()
                                        })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(0.0, 24.0)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    if is_ws_active {
                                        self.active_workspace_filter = None;
                                    } else {
                                        self.active_workspace_filter = Some(ws.clone());
                                    }
                                }
                            }

                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("+ Workspace")
                                            .size(11.5)
                                            .color(theme::accent_soft()),
                                    )
                                    .fill(Color32::from_rgba_unmultiplied(107, 122, 255, 24))
                                    .stroke(Stroke::NONE)
                                    .corner_radius(6.0)
                                    .min_size(Vec2::new(0.0, 24.0)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Create a new workspace")
                                .clicked()
                            {
                                open_new_ws_modal = true;
                            }
                        });
                    });

                ui.add_space(10.0);

                if let Some(err) = &self.sidebar_error {
                    ui.label(RichText::new(err).color(theme::danger()).small());
                    ui.add_space(4.0);
                }

                let query = self.sidebar_search.trim().to_lowercase();
                let can_reorder = query.is_empty();
                if !can_reorder {
                    self.dragging_host_ids.clear();
                    self.drag_target_idx = None;
                    self.drag_target_workspace = None;
                }
                let pointer_y = ctx.input(|i| i.pointer.hover_pos().map(|p| p.y));
                let mut computed_target: Option<usize> = self.drag_target_idx;
                let mut computed_target_ws: Option<Option<String>> =
                    self.drag_target_workspace.clone();
                let mut started_drag_idx: Option<usize> = None;

                // Build grouped sections: named workspaces first, then General (Ungrouped)
                let show_grouped = !self.workspaces.is_empty();
                let mut sections: Vec<(Option<String>, String, Vec<usize>)> = Vec::new();
                if let Some(filter_ws) = &self.active_workspace_filter {
                    let indices: Vec<usize> = self
                        .profiles
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| {
                            p.workspace.as_deref() == Some(filter_ws.as_str())
                                && profile_matches_query(p, &query)
                        })
                        .map(|(i, _)| i)
                        .collect();
                    sections.push((Some(filter_ws.clone()), filter_ws.clone(), indices));
                } else if show_grouped {
                    for ws in &self.workspaces {
                        let indices: Vec<usize> = self
                            .profiles
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| {
                                p.workspace.as_deref() == Some(ws.as_str())
                                    && profile_matches_query(p, &query)
                            })
                            .map(|(i, _)| i)
                            .collect();
                        if query.is_empty() || !indices.is_empty() {
                            sections.push((Some(ws.clone()), ws.clone(), indices));
                        }
                    }
                    let ungrouped: Vec<usize> = self
                        .profiles
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.workspace.is_none() && profile_matches_query(p, &query))
                        .map(|(i, _)| i)
                        .collect();
                    if !ungrouped.is_empty() {
                        sections.push((None, "General".to_string(), ungrouped));
                    }
                } else {
                    let all_indices: Vec<usize> = self
                        .profiles
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| profile_matches_query(p, &query))
                        .map(|(i, _)| i)
                        .collect();
                    sections.push((None, "Saved Hosts".to_string(), all_indices));
                }

                // Reserve dedicated bottom footer FIRST so host list ScrollArea never bleeds behind buttons
                egui::TopBottomPanel::bottom("sidebar_footer")
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::NONE
                            .fill(theme::bg_sidebar())
                            .inner_margin(Margin {
                                left: 0,
                                right: 0,
                                top: 10,
                                bottom: 0,
                            }),
                    )
                    .show_inside(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 6.0);

                        // SFTP Transfer compact 36px button
                        let sftp_active = self.main_view == MainView::Sftp;
                        let sftp_rect = alloc_row_rect(ui, 36.0);
                        let sftp_resp = ui
                            .interact(
                                sftp_rect,
                                egui::Id::new("sidebar_btn_sftp"),
                                egui::Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let sftp_fill = if sftp_active {
                            theme::bg_card_selected()
                        } else if sftp_resp.hovered() {
                            theme::bg_card_hover()
                        } else {
                            theme::bg_card()
                        };
                        let sftp_stroke = if sftp_active {
                            Stroke::new(1.0_f32, theme::accent_primary())
                        } else {
                            Stroke::NONE
                        };
                        let p = ui.painter();
                        p.rect(
                            sftp_rect,
                            CornerRadius::same(7),
                            sftp_fill,
                            sftp_stroke,
                            egui::StrokeKind::Inside,
                        );
                        p.text(
                            egui::pos2(sftp_rect.left() + 12.0, sftp_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("{}  SFTP Transfer", icons::ARROWS_LEFT_RIGHT),
                            FontId::proportional(13.0),
                            if sftp_active {
                                if theme::is_light() {
                                    theme::accent_primary()
                                } else {
                                    theme::text_on_accent()
                                }
                            } else {
                                theme::text_primary()
                            },
                        );
                        if sftp_resp.clicked() {
                            self.open_sftp_view();
                        }

                        // Known Hosts compact 36px button
                        let kh_active = self.main_view == MainView::KnownHosts;
                        let kh_count = self.known_hosts.len();
                        let kh_rect = alloc_row_rect(ui, 36.0);
                        let kh_resp = ui
                            .interact(
                                kh_rect,
                                egui::Id::new("sidebar_btn_known_hosts"),
                                egui::Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let kh_fill = if kh_active {
                            theme::bg_card_selected()
                        } else if kh_resp.hovered() {
                            theme::bg_card_hover()
                        } else {
                            theme::bg_card()
                        };
                        let kh_stroke = if kh_active {
                            Stroke::new(1.0_f32, theme::accent_primary())
                        } else {
                            Stroke::NONE
                        };
                        let p = ui.painter();
                        p.rect(
                            kh_rect,
                            CornerRadius::same(7),
                            kh_fill,
                            kh_stroke,
                            egui::StrokeKind::Inside,
                        );
                        p.text(
                            egui::pos2(kh_rect.left() + 12.0, kh_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("{}  Known Hosts", icons::FINGERPRINT),
                            FontId::proportional(13.0),
                            if kh_active {
                                if theme::is_light() {
                                    theme::accent_primary()
                                } else {
                                    theme::text_on_accent()
                                }
                            } else {
                                theme::text_primary()
                            },
                        );
                        let badge_text = kh_count.to_string();
                        let badge_w = (badge_text.len() as f32 * 7.5 + 14.0).max(24.0);
                        let badge_rect = egui::Rect::from_min_size(
                            egui::pos2(kh_rect.right() - badge_w - 10.0, kh_rect.center().y - 10.0),
                            Vec2::new(badge_w, 20.0),
                        );
                        p.rect_filled(
                            badge_rect,
                            CornerRadius::same(10),
                            Color32::from_rgba_unmultiplied(107, 122, 255, 42),
                        );
                        p.text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            badge_text,
                            FontId::proportional(11.5),
                            theme::accent_soft(),
                        );
                        if kh_resp.clicked() {
                            self.known_hosts = config::load_known_hosts().unwrap_or_default();
                            self.known_hosts_notice = None;
                            self.main_view = MainView::KnownHosts;
                        }

                        // Row 3 (bottom): Shortcuts + Settings side-by-side (36px height)
                        let row3_rect = alloc_row_rect(ui, 36.0);
                        let half_w = ((row3_rect.width() - 6.0) * 0.5).max(40.0);
                        let sc_rect = egui::Rect::from_min_size(
                            row3_rect.min,
                            Vec2::new(half_w, 36.0),
                        );
                        let st_rect = egui::Rect::from_min_size(
                            egui::pos2(row3_rect.left() + half_w + 6.0, row3_rect.top()),
                            Vec2::new((row3_rect.width() - half_w - 6.0).max(40.0), 36.0),
                        );

                        // Shortcuts button
                        let sc_active = self.main_view == MainView::Shortcuts;
                        let sc_resp = ui
                            .interact(
                                sc_rect,
                                egui::Id::new("sidebar_btn_shortcuts"),
                                egui::Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let sc_fill = if sc_active {
                            theme::bg_card_selected()
                        } else if sc_resp.hovered() {
                            theme::bg_card_hover()
                        } else {
                            theme::bg_card()
                        };
                        let sc_stroke = if sc_active {
                            Stroke::new(1.0_f32, theme::accent_primary())
                        } else {
                            Stroke::NONE
                        };
                        let p = ui.painter();
                        p.rect(
                            sc_rect,
                            CornerRadius::same(7),
                            sc_fill,
                            sc_stroke,
                            egui::StrokeKind::Inside,
                        );
                        p.text(
                            sc_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{}  Shortcuts", icons::KEYBOARD),
                            FontId::proportional(12.5),
                            if sc_active {
                                if theme::is_light() {
                                    theme::accent_primary()
                                } else {
                                    theme::text_on_accent()
                                }
                            } else {
                                theme::text_primary()
                            },
                        );
                        if sc_resp.clicked() {
                            self.main_view = MainView::Shortcuts;
                        }

                        // Settings button
                        let st_active = self.main_view == MainView::Settings;
                        let st_resp = ui
                            .interact(
                                st_rect,
                                egui::Id::new("sidebar_btn_settings"),
                                egui::Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let st_fill = if st_active {
                            theme::bg_card_selected()
                        } else if st_resp.hovered() {
                            theme::bg_card_hover()
                        } else {
                            theme::bg_card()
                        };
                        let st_stroke = if st_active {
                            Stroke::new(1.0_f32, theme::accent_primary())
                        } else {
                            Stroke::NONE
                        };
                        let p = ui.painter();
                        p.rect(
                            st_rect,
                            CornerRadius::same(7),
                            st_fill,
                            st_stroke,
                            egui::StrokeKind::Inside,
                        );
                        p.text(
                            st_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{}  Settings", icons::GEAR),
                            FontId::proportional(12.5),
                            if st_active {
                                if theme::is_light() {
                                    theme::accent_primary()
                                } else {
                                    theme::text_on_accent()
                                }
                            } else {
                                theme::text_primary()
                            },
                        );
                        if st_resp.clicked() {
                            self.main_view = MainView::Settings;
                        }
                    });

                let list_max_h = ui.available_height().max(40.0);
                let list_area_rect = egui::Rect::from_min_size(
                    ui.cursor().min,
                    Vec2::new(ui.available_width(), list_max_h),
                );
                let mut rendered_cards: Vec<(String, egui::Rect)> = Vec::new();
                let mut rendered_headers: Vec<egui::Rect> = Vec::new();
                let mut visible_host_order: Vec<String> = Vec::new();

                ScrollArea::vertical()
                    .id_salt("hosts_list_scroll")
                    .max_height(list_max_h)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .drag_to_scroll(false)
                    .show(ui, |ui| {
                        if self.profiles.is_empty() && self.workspaces.is_empty() {
                            egui::Frame::new()
                                .fill(theme::bg_surface())
                                .corner_radius(8.0)
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new("No saved hosts")
                                            .strong()
                                            .color(theme::text_secondary()),
                                    );
                                    ui.add_space(3.0);
                                    ui.label(
                                        RichText::new(
                                            "Click '+ New Host' to save SSH profiles securely.",
                                        )
                                        .small()
                                        .color(theme::text_muted()),
                                    );
                                });
                            return;
                        }

                        let mut visible_count = 0usize;
                        let total_profiles = self.profiles.len();
                        let is_dragging = !self.dragging_host_ids.is_empty();

                        if is_dragging {
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                        }

                        for (ws_opt, section_title, indices) in &sections {
                            let ws_key = ws_opt.clone().unwrap_or_default();
                            let is_collapsed = show_grouped
                                && self.active_workspace_filter.is_none()
                                && query.is_empty()
                                && self.collapsed_workspaces.contains(&ws_key);

                            // Section Header (collapsible, with count badge & right-click menu)
                            if show_grouped {
                                let hdr_rect = alloc_row_rect(ui, 26.0);
                                let hdr_resp = ui
                                    .interact(
                                        hdr_rect,
                                        egui::Id::new(("ws_section_hdr", &ws_key)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                rendered_headers.push(hdr_rect);

                                // Allow dropping a dragged host directly onto a workspace header
                                let drop_on_hdr = is_dragging
                                    && pointer_y
                                        .map(|py| {
                                            py >= hdr_rect.top() && py <= hdr_rect.bottom()
                                        })
                                        .unwrap_or(false);
                                if drop_on_hdr {
                                    computed_target_ws = Some(ws_opt.clone());
                                    computed_target = indices
                                        .first()
                                        .copied()
                                        .or(Some(total_profiles));
                                }

                                let p = ui.painter();
                                if drop_on_hdr {
                                    p.rect(
                                        hdr_rect,
                                        CornerRadius::same(6),
                                        Color32::from_rgba_unmultiplied(107, 122, 255, 36),
                                        Stroke::new(1.0_f32, theme::accent_primary()),
                                        egui::StrokeKind::Inside,
                                    );
                                } else if hdr_resp.hovered() {
                                    p.rect_filled(
                                        hdr_rect,
                                        CornerRadius::same(6),
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 8),
                                    );
                                }

                                let caret = if is_collapsed {
                                    icons::CARET_RIGHT
                                } else {
                                    icons::CARET_DOWN
                                };
                                let folder_ico = if ws_opt.is_some() {
                                    icons::FOLDER_SIMPLE
                                } else {
                                    icons::HARD_DRIVES
                                };
                                p.text(
                                    egui::pos2(hdr_rect.left() + 6.0, hdr_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{caret}  {folder_ico}  {section_title}"),
                                    FontId::proportional(12.5),
                                    theme::text_secondary(),
                                );

                                let count_str = indices.len().to_string();
                                let badge_w = (count_str.len() as f32 * 7.0 + 12.0).max(20.0);
                                let badge_rect = egui::Rect::from_min_size(
                                    egui::pos2(
                                        hdr_rect.right() - badge_w - 4.0,
                                        hdr_rect.center().y - 9.0,
                                    ),
                                    Vec2::new(badge_w, 18.0),
                                );
                                p.rect_filled(
                                    badge_rect,
                                    CornerRadius::same(9),
                                    Color32::from_rgba_unmultiplied(99, 110, 123, 36),
                                );
                                p.text(
                                    badge_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    count_str,
                                    FontId::proportional(11.0),
                                    theme::text_secondary(),
                                );

                                if hdr_resp.clicked() && self.active_workspace_filter.is_none() {
                                    if self.collapsed_workspaces.contains(&ws_key) {
                                        self.collapsed_workspaces.remove(&ws_key);
                                    } else {
                                        self.collapsed_workspaces.insert(ws_key.clone());
                                    }
                                }

                                if let Some(ws_name) = ws_opt {
                                    let ws_clone = ws_name.clone();
                                    hdr_resp.context_menu(|ui| {
                                        if ui.button("Rename Workspace").clicked() {
                                            rename_ws = Some(ws_clone.clone());
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(
                                                RichText::new("Delete Workspace")
                                                    .color(theme::danger()),
                                            )
                                            .clicked()
                                        {
                                            delete_ws = Some(ws_clone.clone());
                                            ui.close_menu();
                                        }
                                    });
                                }

                                ui.add_space(4.0);
                            }

                            if is_collapsed {
                                ui.add_space(4.0);
                                continue;
                            }

                            if indices.is_empty() && show_grouped {
                                let empty_rect = alloc_row_rect(ui, 24.0);
                                let drop_on_empty = is_dragging
                                    && pointer_y
                                        .map(|py| {
                                            py >= empty_rect.top() && py <= empty_rect.bottom()
                                        })
                                        .unwrap_or(false);
                                if drop_on_empty {
                                    computed_target_ws = Some(ws_opt.clone());
                                    computed_target = Some(total_profiles);
                                }
                                let p = ui.painter();
                                if drop_on_empty {
                                    p.rect(
                                        empty_rect,
                                        CornerRadius::same(6),
                                        Color32::from_rgba_unmultiplied(107, 122, 255, 36),
                                        Stroke::new(1.0_f32, theme::accent_primary()),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                p.text(
                                    egui::pos2(empty_rect.left() + 10.0, empty_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "Empty workspace \u{2014} drag hosts here",
                                    FontId::proportional(11.5),
                                    if drop_on_empty {
                                        theme::text_primary()
                                    } else {
                                        theme::text_muted()
                                    },
                                );
                                ui.add_space(6.0);
                                continue;
                            }

                            for (pos_in_sec, &idx) in indices.iter().enumerate() {
                                let profile = &self.profiles[idx];
                                visible_count += 1;

                                let is_selected = self
                                    .selected_profile_id
                                    .as_deref()
                                    .map(|id| id == profile.id)
                                    .unwrap_or(false);

                                let title = if profile.name.is_empty() {
                                    profile.host.as_str()
                                } else {
                                    profile.name.as_str()
                                };

                                let card_id = ui.make_persistent_id(("host_card", &profile.id));
                                let was_hovered = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<bool>(card_id))
                                    .unwrap_or(false);

                                let is_host_active =
                                    self.tabs.iter().any(|t| t.matches_profile(profile));
                                let is_being_dragged =
                                    self.dragging_host_ids.contains(&profile.id);
                                let is_multi_selected =
                                    self.selected_host_ids.contains(&profile.id);

                                let card_fill = if is_being_dragged {
                                    let c = theme::bg_card_selected();
                                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 155)
                                } else if is_multi_selected {
                                    theme::bg_card_selected()
                                } else if was_hovered && !is_dragging {
                                    theme::bg_card_hover()
                                } else if is_host_active || is_selected {
                                    theme::bg_card_selected()
                                } else {
                                    theme::bg_card()
                                };

                                let card_h = 54.0_f32;
                                let sense = if can_reorder {
                                    egui::Sense::click_and_drag()
                                } else {
                                    egui::Sense::click()
                                };
                                let card_rect = alloc_row_rect(ui, card_h);
                                let card_click = ui.interact(
                                    card_rect,
                                    egui::Id::new(("host_card_interact", &profile.id)),
                                    sense,
                                );
                                visible_host_order.push(profile.id.clone());
                                rendered_cards.push((profile.id.clone(), card_rect));
                                let card_click = card_click
                                    .on_hover_cursor(if is_dragging {
                                        egui::CursorIcon::Grabbing
                                    } else {
                                        egui::CursorIcon::PointingHand
                                    })
                                    .on_hover_text(
                                        "Click to connect / focus tab \u{00B7} Drag to reorder \u{00B7} Right-click for options",
                                    );

                                if can_reorder
                                    && card_click.drag_started_by(egui::PointerButton::Primary)
                                {
                                    started_drag_idx = Some(idx);
                                }

                                if is_dragging {
                                    if let Some(py) = pointer_y {
                                        if py >= card_rect.top() - 4.0 && py < card_rect.center().y
                                        {
                                            computed_target = Some(idx);
                                            computed_target_ws = Some(ws_opt.clone());
                                        } else if py >= card_rect.center().y
                                            && py <= card_rect.bottom() + 4.0
                                        {
                                            computed_target = Some(idx + 1);
                                            computed_target_ws = Some(ws_opt.clone());
                                        }
                                    }
                                }

                                ui.ctx()
                                    .data_mut(|d| d.insert_temp(card_id, card_click.hovered()));

                                let painter = ui.painter().clone();
                                let card_stroke = if is_being_dragged {
                                    Stroke::new(1.2_f32, theme::accent_primary())
                                } else if is_multi_selected {
                                    Stroke::new(1.0_f32, theme::accent_primary())
                                } else if theme::is_light() {
                                    Stroke::new(1.0_f32, theme::border_subtle())
                                } else {
                                    Stroke::NONE
                                };
                                painter.rect(
                                    card_rect,
                                    CornerRadius::same(10),
                                    card_fill,
                                    card_stroke,
                                    egui::StrokeKind::Inside,
                                );

                                // Subtle thin left accent bar when host has an active/connected tab
                                if is_host_active {
                                    let accent_rect = egui::Rect::from_min_size(
                                        egui::pos2(card_rect.left() + 1.0, card_rect.top() + 12.0),
                                        Vec2::new(2.5, card_h - 24.0),
                                    );
                                    painter.rect_filled(
                                        accent_rect,
                                        CornerRadius::same(2),
                                        theme::accent_blue(),
                                    );
                                }

                                // 38x38 rounded square server icon badge (#1E3A5F)
                                let icon_rect = egui::Rect::from_min_size(
                                    egui::pos2(
                                        card_rect.left() + 10.0,
                                        card_rect.center().y - 19.0,
                                    ),
                                    Vec2::splat(38.0),
                                );
                                painter.rect_filled(
                                    icon_rect,
                                    CornerRadius::same(8),
                                    Color32::from_rgb(30, 58, 95), // #1E3A5F
                                );
                                painter.text(
                                    icon_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    icons::HARD_DRIVES,
                                    FontId::proportional(19.0),
                                    Color32::from_rgb(226, 232, 240), // #E2E8F0
                                );

                                // Two vertically centered left-aligned lines: Alias + user@host:port
                                let text_left = icon_rect.right() + 11.0;
                                let text_w = (card_rect.right() - 10.0 - text_left).max(40.0);

                                let title_rect = egui::Rect::from_min_size(
                                    egui::pos2(text_left, card_rect.top() + 9.0),
                                    Vec2::new(text_w, 18.0),
                                );
                                let mut title_ui = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(title_rect)
                                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                );
                                title_ui.set_max_width(text_w);
                                title_ui.set_clip_rect(ui.clip_rect().intersect(title_rect));
                                title_ui.add(
                                    egui::Label::new(
                                        RichText::new(title)
                                            .strong()
                                            .size(14.0)
                                            .color(theme::text_primary()),
                                    )
                                    .selectable(false)
                                    .truncate(),
                                );

                                let sub_rect = egui::Rect::from_min_size(
                                    egui::pos2(text_left, card_rect.top() + 28.0),
                                    Vec2::new(text_w, 16.0),
                                );
                                let mut sub_ui = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(sub_rect)
                                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                );
                                sub_ui.set_max_width(text_w);
                                sub_ui.set_clip_rect(ui.clip_rect().intersect(sub_rect));
                                let jump_label =
                                    profile.jump_host_id.as_deref().and_then(|jid| {
                                        self.profiles
                                            .iter()
                                            .find(|p| {
                                                p.id == jid || p.name.eq_ignore_ascii_case(jid)
                                            })
                                            .map(|p| {
                                                if p.name.is_empty() {
                                                    p.host.as_str()
                                                } else {
                                                    p.name.as_str()
                                                }
                                            })
                                    });
                                let subtitle = if let Some(via) = jump_label {
                                    format!(
                                        "{}@{}:{} via {}",
                                        profile.username, profile.host, profile.port, via
                                    )
                                } else {
                                    format!(
                                        "{}@{}:{}",
                                        profile.username, profile.host, profile.port
                                    )
                                };

                                sub_ui.add(
                                    egui::Label::new(
                                        RichText::new(subtitle)
                                            .size(12.0)
                                            .color(theme::text_secondary()), // #8B949E
                                    )
                                    .selectable(false)
                                    .truncate(),
                                );

                                // Drop indicator line (2px accent bar above or below target card)
                                if is_dragging {
                                    if let Some(target_slot) = computed_target {
                                        let same_ws = computed_target_ws.as_ref() == Some(ws_opt);
                                        let single_noop = self.dragging_host_ids.len() == 1
                                            && is_being_dragged
                                            && (target_slot == idx || target_slot == idx + 1)
                                            && profile.workspace == *ws_opt;
                                        if same_ws && !single_noop {
                                            if target_slot == idx {
                                                let y = card_rect.top() - 3.0;
                                                painter.line_segment(
                                                    [
                                                        egui::pos2(card_rect.left() + 4.0, y),
                                                        egui::pos2(card_rect.right() - 4.0, y),
                                                    ],
                                                    Stroke::new(2.0_f32, theme::accent_primary()),
                                                );
                                            } else if pos_in_sec + 1 == indices.len()
                                                && target_slot == idx + 1
                                            {
                                                let y = card_rect.bottom() + 3.0;
                                                painter.line_segment(
                                                    [
                                                        egui::pos2(card_rect.left() + 4.0, y),
                                                        egui::pos2(card_rect.right() - 4.0, y),
                                                    ],
                                                    Stroke::new(2.0_f32, theme::accent_primary()),
                                                );
                                            }
                                        }
                                    }
                                }

                                if card_click.clicked()
                                    && !is_dragging
                                    && self.selection_drag_start.is_none()
                                {
                                    card_clicked_info = Some((idx, profile.id.clone()));
                                }
                                let workspaces_snapshot = self.workspaces.clone();
                                let cur_ws = profile.workspace.clone();
                                let bulk_count = self.selected_host_ids.len();
                                let show_bulk_menu = bulk_count > 1 && is_multi_selected;
                                card_click.context_menu(|ui| {
                                    if show_bulk_menu {
                                        if ui
                                            .button(format!("Connect All ({bulk_count} hosts)"))
                                            .clicked()
                                        {
                                            bulk_connect = true;
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        ui.menu_button(
                                            format!("Move {bulk_count} hosts to Workspace"),
                                            |ui| {
                                                if ui.button("None (General)").clicked() {
                                                    bulk_move_ws = Some(None);
                                                    ui.close_menu();
                                                }
                                                if !workspaces_snapshot.is_empty() {
                                                    ui.separator();
                                                }
                                                for ws in &workspaces_snapshot {
                                                    if ui.button(ws).clicked() {
                                                        bulk_move_ws = Some(Some(ws.clone()));
                                                        ui.close_menu();
                                                    }
                                                }
                                            },
                                        );
                                        ui.separator();
                                        if ui
                                            .button(
                                                RichText::new(format!(
                                                    "Delete {bulk_count} selected hosts"
                                                ))
                                                .color(theme::danger()),
                                            )
                                            .clicked()
                                        {
                                            bulk_delete_request = true;
                                            ui.close_menu();
                                        }
                                        return;
                                    }

                                    if ui.button("Connect / Focus Tab").clicked() {
                                        connect_idx = Some((idx, false));
                                        ui.close_menu();
                                    }
                                    if ui.button("Open in New Tab").clicked() {
                                        connect_idx = Some((idx, true));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    ui.menu_button("Move to Workspace", |ui| {
                                        let is_none = cur_ws.is_none();
                                        let none_label = if is_none {
                                            "\u{2022} None (General)"
                                        } else {
                                            "None (General)"
                                        };
                                        if ui.button(none_label).clicked() {
                                            move_host_ws = Some((idx, None));
                                            ui.close_menu();
                                        }
                                        if !workspaces_snapshot.is_empty() {
                                            ui.separator();
                                        }
                                        for ws in &workspaces_snapshot {
                                            let selected = cur_ws.as_deref() == Some(ws.as_str());
                                            let lbl = if selected {
                                                format!("\u{2022} {ws}")
                                            } else {
                                                ws.clone()
                                            };
                                            if ui.button(lbl).clicked() {
                                                move_host_ws = Some((idx, Some(ws.clone())));
                                                ui.close_menu();
                                            }
                                        }
                                    });
                                    if ui.button("Edit Host").clicked() {
                                        edit_idx = Some(idx);
                                        ui.close_menu();
                                    }
                                    if ui.button("Duplicate Host").clicked() {
                                        duplicate_idx = Some(idx);
                                        ui.close_menu();
                                    }
                                    if ui
                                        .button(RichText::new("Delete Host").color(theme::danger()))
                                        .clicked()
                                    {
                                        delete_idx = Some(idx);
                                        ui.close_menu();
                                    }
                                });

                                ui.add_space(6.0);
                            }

                            if show_grouped {
                                ui.add_space(6.0);
                            }
                        }

                        if visible_count == 0 && !query.is_empty() {
                            ui.label(
                                RichText::new("No hosts match your search.")
                                    .small()
                                    .color(theme::text_muted()),
                            );
                        }
                    });

                if let Some((idx, clicked_id)) = card_clicked_info {
                    let modifiers = ctx.input(|i| i.modifiers);
                    let ctrl_held = modifiers.ctrl || modifiers.command;
                    let shift_held = modifiers.shift;

                    if shift_held {
                        if let (Some(anchor), Some(clicked_pos)) = (
                            self.selection_anchor_id.as_deref(),
                            visible_host_order.iter().position(|id| id == &clicked_id),
                        ) {
                            if let Some(anchor_pos) =
                                visible_host_order.iter().position(|id| id == anchor)
                            {
                                if !ctrl_held {
                                    self.selected_host_ids.clear();
                                }
                                let (lo, hi) = if anchor_pos <= clicked_pos {
                                    (anchor_pos, clicked_pos)
                                } else {
                                    (clicked_pos, anchor_pos)
                                };
                                for id in &visible_host_order[lo..=hi] {
                                    self.selected_host_ids.insert(id.clone());
                                }
                            } else {
                                if !ctrl_held {
                                    self.selected_host_ids.clear();
                                }
                                self.selected_host_ids.insert(clicked_id.clone());
                                self.selection_anchor_id = Some(clicked_id);
                            }
                        } else {
                            if !ctrl_held {
                                self.selected_host_ids.clear();
                            }
                            self.selected_host_ids.insert(clicked_id.clone());
                            self.selection_anchor_id = Some(clicked_id);
                        }
                    } else if ctrl_held {
                        if !self.selected_host_ids.remove(&clicked_id) {
                            self.selected_host_ids.insert(clicked_id.clone());
                        }
                        self.selection_anchor_id = Some(clicked_id);
                    } else {
                        self.selected_host_ids.clear();
                        self.selection_anchor_id = Some(clicked_id);
                        connect_idx = Some((idx, false));
                    }
                }

                // Drag-select (marquee / sweep selection) starting from empty area in Saved Hosts list
                if !any_modal_open
                    && self.dragging_host_ids.is_empty()
                    && started_drag_idx.is_none()
                {
                    let (primary_pressed, primary_down, pointer_pos, ctrl_held) = ctx.input(|i| {
                        (
                            i.pointer.primary_pressed(),
                            i.pointer.primary_down(),
                            i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
                            i.modifiers.ctrl || i.modifiers.command,
                        )
                    });

                    if primary_pressed {
                        if let Some(pos) = pointer_pos {
                            if list_area_rect.contains(pos) {
                                let on_card =
                                    rendered_cards.iter().any(|(_, r)| r.contains(pos));
                                let on_header =
                                    rendered_headers.iter().any(|r| r.contains(pos));
                                if !on_card && !on_header {
                                    self.selection_drag_start = Some(pos);
                                    self.selection_drag_current = Some(pos);
                                    if !ctrl_held {
                                        self.selected_host_ids.clear();
                                    }
                                    self.selection_drag_base = self.selected_host_ids.clone();
                                }
                            }
                        }
                    }

                    if self.selection_drag_start.is_some() {
                        if primary_down {
                            if let Some(pos) = pointer_pos {
                                self.selection_drag_current = Some(pos);
                            }
                            if let (Some(start), Some(curr)) =
                                (self.selection_drag_start, self.selection_drag_current)
                            {
                                if start.distance(curr) >= 3.0 {
                                    let select_rect = egui::Rect::from_two_pos(start, curr);
                                    self.selected_host_ids = self.selection_drag_base.clone();
                                    for (host_id, card_rect) in &rendered_cards {
                                        if card_rect.intersects(select_rect) {
                                            self.selected_host_ids.insert(host_id.clone());
                                        }
                                    }
                                    let marquee_painter = ctx
                                        .layer_painter(egui::LayerId::new(
                                            egui::Order::Foreground,
                                            egui::Id::new("sidebar_marquee_box"),
                                        ))
                                        .with_clip_rect(list_area_rect);
                                    marquee_painter.rect(
                                        select_rect,
                                        CornerRadius::same(3),
                                        Color32::from_rgba_unmultiplied(99, 102, 241, 35),
                                        Stroke::new(1.0_f32, Color32::from_rgb(99, 102, 241)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }
                        } else {
                            self.selection_drag_start = None;
                            self.selection_drag_current = None;
                            self.selection_drag_base.clear();
                        }
                    }
                } else if self.selection_drag_start.is_some() {
                    self.selection_drag_start = None;
                    self.selection_drag_current = None;
                    self.selection_drag_base.clear();
                }

                if let Some(start_i) = started_drag_idx {
                    if let Some(start_profile) = self.profiles.get(start_i) {
                        let start_id = start_profile.id.clone();
                        let start_ws = start_profile.workspace.clone();
                        if self.selected_host_ids.len() > 1
                            && self.selected_host_ids.contains(&start_id)
                        {
                            self.dragging_host_ids = self
                                .profiles
                                .iter()
                                .filter(|p| self.selected_host_ids.contains(&p.id))
                                .map(|p| p.id.clone())
                                .collect();
                        } else {
                            self.selected_host_ids.clear();
                            self.dragging_host_ids = vec![start_id];
                        }
                        self.drag_target_idx = Some(start_i);
                        self.drag_target_workspace = Some(start_ws);
                    }
                } else if !self.dragging_host_ids.is_empty() {
                    self.drag_target_idx = computed_target;
                    self.drag_target_workspace = computed_target_ws;
                }

                // Floating "Moving X hosts" pill near pointer during multi-host drag
                if self.dragging_host_ids.len() > 1 {
                    if let Some(pos) = ctx.input(|i| {
                        i.pointer.interact_pos().or_else(|| i.pointer.hover_pos())
                    }) {
                        let label = format!("Moving {} hosts", self.dragging_host_ids.len());
                        let font_id = FontId::proportional(12.5);
                        let text_w = ctx.fonts(|f| {
                            f.layout_no_wrap(label.clone(), font_id.clone(), theme::text_primary())
                                .size()
                                .x
                        });
                        let pill_rect = egui::Rect::from_min_size(
                            pos + Vec2::new(14.0, 14.0),
                            Vec2::new(text_w + 20.0, 26.0),
                        );
                        let tip_painter = ctx.layer_painter(egui::LayerId::new(
                            egui::Order::Tooltip,
                            egui::Id::new("multi_drag_pill"),
                        ));
                        tip_painter.rect(
                            pill_rect,
                            CornerRadius::same(8),
                            theme::bg_card_selected(),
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

                // Commit single or multi-host reorder / cross-workspace move & persist on pointer release
                if !self.dragging_host_ids.is_empty() && ctx.input(|i| i.pointer.any_released()) {
                    if let Some(to_slot) = self.drag_target_idx {
                        let drag_set: HashSet<&str> = self
                            .dragging_host_ids
                            .iter()
                            .map(|s| s.as_str())
                            .collect();
                        let target_ws = self.drag_target_workspace.clone();
                        let clamped_slot = to_slot.min(self.profiles.len());
                        let removed_before = self
                            .profiles
                            .iter()
                            .take(clamped_slot)
                            .filter(|p| drag_set.contains(p.id.as_str()))
                            .count();

                        let mut moved_items: Vec<HostProfile> =
                            Vec::with_capacity(self.dragging_host_ids.len());
                        let mut remaining: Vec<HostProfile> =
                            Vec::with_capacity(self.profiles.len());

                        for mut p in self.profiles.drain(..) {
                            if drag_set.contains(p.id.as_str()) {
                                if let Some(ref new_ws) = target_ws {
                                    p.workspace = new_ws.clone();
                                }
                                moved_items.push(p);
                            } else {
                                remaining.push(p);
                            }
                        }

                        let insert_idx = clamped_slot
                            .saturating_sub(removed_before)
                            .min(remaining.len());
                        remaining.splice(insert_idx..insert_idx, moved_items);
                        self.profiles = remaining;
                        self.persist_hosts_config();

                        if self.dragging_host_ids.len() > 1 {
                            self.selected_host_ids.clear();
                        }
                    }
                    self.dragging_host_ids.clear();
                    self.drag_target_idx = None;
                    self.drag_target_workspace = None;
                }
            });

        // Paint crisp 1px separator exactly on the actual outer right edge of SidePanel
        let sb_rect = sidebar_resp.response.rect;
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("hosts_sidebar_border"),
        ))
        .line_segment(
            [
                egui::pos2(sb_rect.right() - 0.5, sb_rect.top()),
                egui::pos2(sb_rect.right() - 0.5, sb_rect.bottom()),
            ],
            Stroke::new(1.0_f32, theme::border_subtle()),
        );

        if open_new_ws_modal {
            self.workspace_modal = Some(WorkspaceModal::new_create());
        }
        if let Some(ws) = rename_ws {
            self.workspace_modal = Some(WorkspaceModal::new_rename(ws));
        }
        if let Some(ws) = delete_ws {
            self.workspaces.retain(|w| !w.eq_ignore_ascii_case(&ws));
            for p in &mut self.profiles {
                if p.workspace
                    .as_deref()
                    .map(|w| w.eq_ignore_ascii_case(&ws))
                    .unwrap_or(false)
                {
                    p.workspace = None;
                }
            }
            if self
                .active_workspace_filter
                .as_deref()
                .map(|w| w.eq_ignore_ascii_case(&ws))
                .unwrap_or(false)
            {
                self.active_workspace_filter = None;
            }
            self.collapsed_workspaces.remove(&ws);
            self.persist_hosts_config();
        }
        if let Some((idx, new_ws)) = move_host_ws {
            if let Some(p) = self.profiles.get_mut(idx) {
                p.workspace = new_ws;
                self.persist_hosts_config();
            }
        }
        if let Some((idx, force_new_tab)) = connect_idx {
            let profile = self.profiles[idx].clone();
            self.connect_profile(&profile, force_new_tab);
        }
        if let Some(idx) = edit_idx {
            self.profile_editor = Some(ProfileEditor::from_profile(&self.profiles[idx]));
        }
        if let Some(idx) = duplicate_idx {
            let orig = self.profiles[idx].clone();
            let base_name = if orig.name.trim().is_empty() {
                orig.host.clone()
            } else {
                orig.name.trim().to_string()
            };
            let duplicated = HostProfile::new(
                format!("{base_name} (Copy)"),
                orig.host.clone(),
                orig.port,
                orig.username.clone(),
                orig.auth.clone(),
                orig.jump_host_id.clone(),
                orig.workspace.clone(),
            );
            if let Some(secret) = config::load_secret(&orig.keyring_account()) {
                if !secret.is_empty() {
                    let _ = config::save_secret(&duplicated.keyring_account(), &secret);
                }
            }
            let new_id = duplicated.id.clone();
            self.profiles.insert(idx + 1, duplicated.clone());
            self.selected_profile_id = Some(new_id);
            self.persist_hosts_config();
            self.profile_editor = Some(ProfileEditor::from_profile(&duplicated));
        }
        if let Some(idx) = delete_idx {
            let removed = self.profiles.remove(idx);
            config::delete_secret(&removed.keyring_account());
            self.selected_host_ids.remove(&removed.id);
            if self.selected_profile_id.as_deref() == Some(removed.id.as_str()) {
                self.selected_profile_id = None;
            }
            self.persist_hosts_config();
        }
        if let Some(target_ws) = bulk_move_ws {
            for p in &mut self.profiles {
                if self.selected_host_ids.contains(&p.id) {
                    p.workspace = target_ws.clone();
                }
            }
            self.persist_hosts_config();
        }
        if bulk_connect {
            let to_connect: Vec<HostProfile> = self
                .profiles
                .iter()
                .filter(|p| self.selected_host_ids.contains(&p.id))
                .cloned()
                .collect();
            for p in to_connect {
                self.connect_profile(&p, false);
            }
        }
        if bulk_delete_request {
            let ids: Vec<String> = self
                .profiles
                .iter()
                .filter(|p| self.selected_host_ids.contains(&p.id))
                .map(|p| p.id.clone())
                .collect();
            if !ids.is_empty() {
                self.confirm_bulk_delete_ids = Some(ids);
            }
        }
    }

}

fn alloc_row_rect(ui: &mut egui::Ui, h: f32) -> egui::Rect {
    let w = ui.available_width().max(1.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(0.0, h), egui::Sense::hover());
    egui::Rect::from_min_size(r.min, Vec2::new(w, h))
}

fn profile_matches_query(p: &HostProfile, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    p.name.to_lowercase().contains(query_lower)
        || p.host.to_lowercase().contains(query_lower)
        || p.username.to_lowercase().contains(query_lower)
}


