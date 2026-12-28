use crate::app::RustyTermApp;
use crate::config::{self, KnownHostEntry};
use crate::theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, RichText, ScrollArea, Stroke, Vec2,
};
use egui_phosphor::regular as icons;

impl RustyTermApp {
    pub(crate) fn render_known_hosts_view(&mut self, ctx: &egui::Context) {
        let mut trigger_refresh = false;
        let mut trigger_import = false;
        let mut remove_target: Option<KnownHostEntry> = None;
        let mut copy_target: Option<(String, String)> = None;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg_terminal())
                    .inner_margin(Margin::same(24)),
            )
            .show(ctx, |ui| {
                // Header bar
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}  Known Hosts", icons::FINGERPRINT))
                            .size(20.0)
                            .strong()
                            .color(theme::text_primary()),
                    );
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(59, 130, 246, 30))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(9, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} stored", self.known_hosts.len()))
                                    .size(11.5)
                                    .strong()
                                    .color(theme::accent_blue()),
                            );
                        });

                    if let Some(notice) = &self.known_hosts_notice {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(notice)
                                .size(11.5)
                                .color(theme::text_secondary()),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "{}  Refresh",
                                        icons::ARROWS_CLOCKWISE
                                    ))
                                    .size(12.5)
                                    .color(theme::text_btn_subtle()),
                                )
                                .fill(theme::bg_btn_subtle())
                                .stroke(Stroke::NONE)
                                .corner_radius(6.0)
                                .min_size(Vec2::new(92.0, 32.0)),
                            )
                            .clicked()
                        {
                            trigger_refresh = true;
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "{}  Import from ~/.ssh",
                                        icons::DOWNLOAD_SIMPLE
                                    ))
                                    .size(12.5)
                                    .strong()
                                    .color(theme::contrast_text_for(theme::accent_primary())),
                                )
                                .fill(theme::accent_primary())
                                .stroke(Stroke::NONE)
                                .corner_radius(6.0)
                                .min_size(Vec2::new(164.0, 32.0)),
                            )
                            .on_hover_text("Import hosts from %USERPROFILE%\\.ssh\\known_hosts")
                            .clicked()
                        {
                            trigger_import = true;
                        }
                    });
                });

                ui.add_space(16.0);

                // Clean aligned search bar
                let search_w = ui.available_width().min(460.0);
                egui::Frame::new()
                    .fill(theme::bg_surface())
                    .corner_radius(8.0)
                    .stroke(Stroke::new(1.0_f32, theme::border_modal()))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.set_width(search_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(icons::MAGNIFYING_GLASS)
                                    .size(14.0)
                                    .color(theme::text_muted()),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.known_hosts_search)
                                    .frame(false)
                                    .desired_width(ui.available_width() - 22.0)
                                    .hint_text(
                                        RichText::new(
                                            "Search host, key type, or SHA-256 fingerprint...",
                                        )
                                        .color(theme::text_placeholder()),
                                    ),
                            );
                            if !self.known_hosts_search.is_empty()
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("\u{00D7}")
                                                .size(14.0)
                                                .color(theme::text_muted()),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                            {
                                self.known_hosts_search.clear();
                            }
                        });
                    });

                ui.add_space(18.0);

                // Responsive fixed-size 3/2/1 column card grid
                let query = self.known_hosts_search.trim().to_lowercase();
                let filtered: Vec<KnownHostEntry> = self
                    .known_hosts
                    .iter()
                    .filter(|entry| {
                        if query.is_empty() {
                            return true;
                        }
                        entry.host_port.to_lowercase().contains(&query)
                            || entry.key_type.to_lowercase().contains(&query)
                            || entry.fingerprint.to_lowercase().contains(&query)
                    })
                    .cloned()
                    .collect();

                let footer_reserve = 30.0;
                let scroll_h = (ui.available_height() - footer_reserve).max(120.0);

                ScrollArea::vertical()
                    .id_salt("known_hosts_full_grid")
                    .auto_shrink([false, false])
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        if self.known_hosts.is_empty() {
                            egui::Frame::new()
                                .fill(theme::bg_surface())
                                .corner_radius(10.0)
                                .stroke(Stroke::new(1.0_f32, theme::border_modal()))
                                .inner_margin(Margin::same(24))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width().min(520.0));
                                    ui.label(
                                        RichText::new("No trusted hosts saved yet")
                                            .size(15.0)
                                            .strong()
                                            .color(theme::text_primary()),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(
                                            "Server fingerprints are saved automatically when you click 'Trust & Connect', or you can import existing hosts from ~/.ssh/known_hosts.",
                                        )
                                        .size(12.5)
                                        .color(theme::text_muted()),
                                    );
                                });
                            return;
                        }

                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("No known hosts match your search.")
                                    .size(13.0)
                                    .color(theme::text_muted()),
                            );
                            return;
                        }

                        // Reserve scrollbar width so right-most column never clips
                        let avail_width = (ui.available_width() - 12.0).max(240.0);
                        let spacing = 12.0_f32;
                        let cols: usize = if avail_width >= 900.0 {
                            3
                        } else if avail_width >= 560.0 {
                            2
                        } else {
                            1
                        };
                        let card_width =
                            ((avail_width - spacing * (cols as f32 - 1.0)) / cols as f32).floor();
                        let card_height = 70.0_f32;

                        for chunk in filtered.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(spacing, 0.0);
                                for entry in chunk {
                                    let card_id = ui.make_persistent_id((
                                        "kh_card",
                                        &entry.host_port,
                                        &entry.key_type,
                                        &entry.fingerprint,
                                    ));
                                    let was_hovered = ui
                                        .ctx()
                                        .data(|d| d.get_temp::<bool>(card_id))
                                        .unwrap_or(false);

                                    let card_fill = if was_hovered {
                                        theme::bg_card_hover()
                                    } else {
                                        theme::bg_card()
                                    };

                                    let (card_rect, card_resp) = ui.allocate_exact_size(
                                        Vec2::new(card_width, card_height),
                                        egui::Sense::hover(),
                                    );

                                    let painter = ui.painter();
                                    painter.rect(
                                        card_rect,
                                        CornerRadius::same(8),
                                        card_fill,
                                        Stroke::new(1.0_f32, theme::border_modal()),
                                        egui::StrokeKind::Inside,
                                    );

                                    // Left: 36x36 rounded-square Fingerprint badge
                                    let badge_rect = egui::Rect::from_min_size(
                                        egui::pos2(card_rect.left() + 12.0, card_rect.center().y - 18.0),
                                        Vec2::splat(36.0),
                                    );
                                    painter.rect_filled(
                                        badge_rect,
                                        CornerRadius::same(8),
                                        Color32::from_rgba_unmultiplied(59, 130, 246, 36),
                                    );
                                    painter.text(
                                        badge_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        icons::FINGERPRINT,
                                        FontId::proportional(18.0),
                                        theme::accent_blue(),
                                    );

                                    // Top-right: pinned Trash remove button
                                    let trash_rect = egui::Rect::from_min_size(
                                        egui::pos2(card_rect.right() - 30.0, card_rect.top() + 8.0),
                                        Vec2::splat(22.0),
                                    );
                                    let trash_resp = ui
                                        .interact(
                                            trash_rect,
                                            card_id.with("remove"),
                                            egui::Sense::click(),
                                        )
                                        .on_hover_text("Remove from known_hosts");
                                    let trash_color = if trash_resp.hovered() {
                                        theme::danger()
                                    } else if was_hovered {
                                        Color32::from_rgba_unmultiplied(239, 68, 68, 170)
                                    } else {
                                        Color32::from_rgba_unmultiplied(100, 116, 139, 95)
                                    };
                                    if trash_resp.hovered() {
                                        painter.rect_filled(
                                            trash_rect,
                                            CornerRadius::same(5),
                                            Color32::from_rgba_unmultiplied(239, 68, 68, 28),
                                        );
                                    }
                                    painter.text(
                                        trash_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        icons::TRASH,
                                        FontId::proportional(13.5),
                                        trash_color,
                                    );
                                    if trash_resp.clicked() {
                                        remove_target = Some(entry.clone());
                                    }

                                    // Middle content rect (strictly bounded, truncated with ellipsis)
                                    let content_rect = egui::Rect::from_min_max(
                                        egui::pos2(badge_rect.right() + 10.0, card_rect.top() + 10.0),
                                        egui::pos2(trash_rect.left() - 6.0, card_rect.bottom() - 8.0),
                                    );
                                    let mut child_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(content_rect)
                                            .layout(egui::Layout::top_down(egui::Align::LEFT)),
                                    );
                                    child_ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);

                                    // Row 1: Host:Port (truncated cleanly if long)
                                    child_ui
                                        .add(
                                            egui::Label::new(
                                                RichText::new(&entry.host_port)
                                                    .strong()
                                                    .size(14.0)
                                                    .color(theme::text_primary()),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&entry.host_port);

                                    // Row 2: Key type pill + clickable truncated SHA-256 fingerprint
                                    child_ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                        egui::Frame::new()
                                            .fill(theme::bg_segment_track())
                                            .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                                            .corner_radius(4.0)
                                            .inner_margin(Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(&entry.key_type)
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(theme::text_secondary()),
                                                );
                                            });

                                        let fp_resp = ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(&entry.fingerprint)
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(theme::text_muted()),
                                                )
                                                .truncate()
                                                .sense(egui::Sense::click()),
                                            )
                                            .on_hover_text(format!(
                                                "{}\nClick to copy SHA-256",
                                                entry.fingerprint
                                            ));
                                        if fp_resp.clicked() {
                                            copy_target = Some((
                                                entry.host_port.clone(),
                                                entry.fingerprint.clone(),
                                            ));
                                        }
                                    });

                                    let is_card_hovered =
                                        card_resp.hovered() || trash_resp.hovered();
                                    ui.ctx()
                                        .data_mut(|d| d.insert_temp(card_id, is_card_hovered));
                                }
                            });
                            ui.add_space(spacing);
                        }
                    });

                // Thin footer with file path
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let kh_path = config::known_hosts_file_path();
                    ui.label(
                        RichText::new(format!("Known Hosts file: {}", kh_path.display()))
                            .size(11.0)
                            .color(theme::text_muted()),
                    );
                });
            });

        if trigger_refresh {
            match config::load_known_hosts() {
                Ok(list) => {
                    self.known_hosts = list;
                    self.known_hosts_notice = Some("Refreshed known_hosts.".to_string());
                }
                Err(err) => {
                    self.known_hosts_notice = Some(format!("Refresh failed: {err:#}"));
                }
            }
        }

        if trigger_import {
            match config::import_openssh_known_hosts() {
                Ok(count) => {
                    self.known_hosts = config::load_known_hosts().unwrap_or_default();
                    self.known_hosts_notice = Some(if count > 0 {
                        format!("Imported {count} new host(s) from ~/.ssh/known_hosts.")
                    } else {
                        "No new unhashed hosts to import from ~/.ssh/known_hosts.".to_string()
                    });
                }
                Err(err) => {
                    self.known_hosts_notice = Some(format!("Import error: {err:#}"));
                }
            }
        }

        if let Some((host_port, fp)) = copy_target {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                let _ = clipboard.set_text(fp.clone());
            }
            ctx.copy_text(fp);
            self.known_hosts_notice = Some(format!("Copied fingerprint for {host_port}."));
        }

        if let Some(target) = remove_target {
            match config::remove_known_host(&target.host_port, &target.key_type, &target.fingerprint)
            {
                Ok(()) => {
                    self.known_hosts = config::load_known_hosts().unwrap_or_default();
                    self.known_hosts_notice = Some(format!("Removed {}.", target.host_port));
                }
                Err(err) => {
                    self.known_hosts_notice = Some(format!("Remove failed: {err:#}"));
                }
            }
        }
    }
}
