use super::{modal_card_frame, render_modal_backdrop, render_modal_header};
use crate::app::RustyTermApp;
use crate::config::{self, KnownHostEntry};
use crate::theme;
use eframe::egui::{self, Key, Margin, RichText, Stroke, Vec2};

impl RustyTermApp {
    pub(crate) fn render_host_key_modals(&mut self, ctx: &egui::Context) {
        let mut decision: Option<bool> = None;

        if let Some(prompt) = &self.current_tab().host_key_prompt {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                decision = Some(false);
            }
            if render_modal_backdrop(ctx, "host_key_prompt_backdrop") {
                decision = Some(false);
            }
            egui::Area::new(egui::Id::new("host_key_prompt_card"))
                .order(egui::Order::Foreground)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    modal_card_frame().show(ui, |ui| {
                        ui.set_width(440.0);
                        if render_modal_header(ui, "Unknown SSH Host Key") {
                            decision = Some(false);
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("The authenticity of this host cannot be established.")
                                .strong()
                                .color(theme::warning()),
                        );
                        ui.add_space(6.0);
                        ui.label(format!("Host: {}", prompt.host_port));
                        ui.label(format!("Key Type: {}", prompt.key_type));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("SHA-256 Fingerprint:").color(theme::text_secondary()),
                        );
                        egui::Frame::new()
                            .fill(theme::bg_terminal())
                            .corner_radius(6.0)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&prompt.fingerprint)
                                        .monospace()
                                        .color(theme::accent_soft()),
                                );
                            });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Are you sure you want to trust this host and save it to known_hosts?",
                            )
                            .small()
                            .color(theme::text_muted()),
                        );
                        ui.add_space(14.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 34.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Trust & Connect")
                                                .strong()
                                                .color(theme::text_on_accent()),
                                        )
                                        .fill(theme::success())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(124.0, 32.0)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    decision = Some(true);
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Cancel").color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(82.0, 32.0)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    decision = Some(false);
                                }
                            },
                        );
                    });
                });
        }

        if let Some(trust) = decision {
            if let Some(prompt) = self.current_tab_mut().host_key_prompt.take() {
                if trust {
                    // Add optimistically so sidebar badge updates right away
                    let entry = KnownHostEntry {
                        host_port: prompt.host_port.clone(),
                        key_type: prompt.key_type.clone(),
                        fingerprint: prompt.fingerprint.clone(),
                    };
                    if !self.known_hosts.contains(&entry) {
                        self.known_hosts.push(entry);
                    }
                }
                let _ = prompt.responder.send(trust);
            }
        }

        let mut dismiss_mismatch = false;
        if let Some(alert) = &self.current_tab().host_key_mismatch {
            let known_hosts_path = config::known_hosts_file_path();
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                dismiss_mismatch = true;
            }
            if render_modal_backdrop(ctx, "host_key_mismatch_backdrop") {
                dismiss_mismatch = true;
            }
            egui::Area::new(egui::Id::new("host_key_mismatch_card"))
                .order(egui::Order::Foreground)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    modal_card_frame().show(ui, |ui| {
                        ui.set_width(460.0);
                        if render_modal_header(ui, "SECURITY WARNING: Host Key Changed") {
                            dismiss_mismatch = true;
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "REMOTE HOST IDENTIFICATION HAS CHANGED! Connection was automatically rejected to protect against a possible MITM attack.",
                            )
                            .strong()
                            .color(theme::danger()),
                        );
                        ui.add_space(8.0);
                        ui.label(format!("Host: {}", alert.host_port));
                        ui.label(format!("Key Type: {}", alert.key_type));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Expected SHA-256 (known_hosts):")
                                .color(theme::text_secondary()),
                        );
                        ui.label(
                            RichText::new(&alert.expected_fingerprint)
                                .monospace()
                                .color(theme::success()),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Received SHA-256 (server):")
                                .color(theme::text_secondary()),
                        );
                        ui.label(
                            RichText::new(&alert.actual_fingerprint)
                                .monospace()
                                .color(theme::danger()),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!(
                                "If the server was legitimately reinstalled, remove the old entry in:\n{}",
                                known_hosts_path.display()
                            ))
                            .small()
                            .color(theme::text_muted()),
                        );
                        ui.add_space(14.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 34.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Close").color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(82.0, 32.0)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    dismiss_mismatch = true;
                                }
                            },
                        );
                    });
                });
        }

        if dismiss_mismatch {
            self.current_tab_mut().host_key_mismatch = None;
        }
    }

}
