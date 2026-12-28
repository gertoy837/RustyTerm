use super::{modal_card_frame, render_modal_actions, render_modal_backdrop, render_modal_header};
use crate::app::RustyTermApp;
use crate::config;
use crate::theme;
use eframe::egui::{self, Key, Margin, RichText, Stroke, Vec2};
use std::collections::HashSet;

impl RustyTermApp {
    pub(crate) fn render_workspace_modal(&mut self, ctx: &egui::Context) {
        if self.workspace_modal.is_none() {
            return;
        }

        let mut close_modal = false;
        let mut save_clicked = false;

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close_modal = true;
        }
        if render_modal_backdrop(ctx, "workspace_modal_backdrop") {
            close_modal = true;
        }

        egui::Area::new(egui::Id::new("workspace_modal_card"))
            .order(egui::Order::Foreground)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                modal_card_frame().show(ui, |ui| {
                    ui.set_width(340.0);

                    if let Some(modal) = self.workspace_modal.as_mut() {
                        let title = if modal.renaming_old.is_some() {
                            "Rename Workspace"
                        } else {
                            "New Workspace"
                        };
                        if render_modal_header(ui, title) {
                            close_modal = true;
                        }

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Workspace Name")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut modal.name)
                                .desired_width(f32::INFINITY)
                                .background_color(theme::bg_input())
                                .margin(Margin::symmetric(10, 7))
                                .hint_text(
                                    RichText::new("e.g. Production, Home Lab")
                                        .color(theme::text_placeholder()),
                                ),
                        );
                        if modal.just_opened {
                            resp.request_focus();
                            modal.just_opened = false;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            save_clicked = true;
                        }

                        if let Some(err) = &modal.error {
                            ui.add_space(6.0);
                            ui.label(RichText::new(err).size(12.0).color(theme::danger()));
                        }

                        ui.add_space(16.0);
                        let primary = if modal.renaming_old.is_some() {
                            "Rename"
                        } else {
                            "Create"
                        };
                        let (canceled, confirmed) = render_modal_actions(ui, primary);
                        if canceled {
                            close_modal = true;
                        }
                        if confirmed {
                            save_clicked = true;
                        }
                    }
                });
            });

        if save_clicked {
            if let Some(modal) = self.workspace_modal.as_mut() {
                let new_name = modal.name.trim().to_string();
                if new_name.is_empty() {
                    modal.error = Some("Workspace name cannot be empty.".to_string());
                } else if let Some(old_name) = modal.renaming_old.clone() {
                    if !old_name.eq_ignore_ascii_case(&new_name)
                        && self
                            .workspaces
                            .iter()
                            .any(|w| w.eq_ignore_ascii_case(&new_name))
                    {
                        modal.error = Some("A workspace with that name already exists.".to_string());
                    } else {
                        for w in &mut self.workspaces {
                            if w.eq_ignore_ascii_case(&old_name) {
                                *w = new_name.clone();
                            }
                        }
                        for p in &mut self.profiles {
                            if p.workspace
                                .as_deref()
                                .map(|w| w.eq_ignore_ascii_case(&old_name))
                                .unwrap_or(false)
                            {
                                p.workspace = Some(new_name.clone());
                            }
                        }
                        if self
                            .active_workspace_filter
                            .as_deref()
                            .map(|w| w.eq_ignore_ascii_case(&old_name))
                            .unwrap_or(false)
                        {
                            self.active_workspace_filter = Some(new_name.clone());
                        }
                        if self.collapsed_workspaces.remove(&old_name) {
                            self.collapsed_workspaces.insert(new_name);
                        }
                        self.persist_hosts_config();
                        close_modal = true;
                    }
                } else if self
                    .workspaces
                    .iter()
                    .any(|w| w.eq_ignore_ascii_case(&new_name))
                {
                    modal.error = Some("A workspace with that name already exists.".to_string());
                } else {
                    self.workspaces.push(new_name);
                    self.persist_hosts_config();
                    close_modal = true;
                }
            }
        }

        if close_modal {
            self.workspace_modal = None;
        }
    }

    pub(crate) fn render_bulk_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(ids) = self.confirm_bulk_delete_ids.clone() else {
            return;
        };

        let mut close_modal = false;
        let mut confirm_delete = false;

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close_modal = true;
        }
        if render_modal_backdrop(ctx, "bulk_delete_hosts_backdrop") {
            close_modal = true;
        }

        let count = ids.len();
        let preview_names: Vec<String> = self
            .profiles
            .iter()
            .filter(|p| ids.iter().any(|id| id == &p.id))
            .take(5)
            .map(|p| {
                if p.name.is_empty() {
                    format!("{}@{}", p.username, p.host)
                } else {
                    p.name.clone()
                }
            })
            .collect();

        egui::Area::new(egui::Id::new("bulk_delete_hosts_modal_area"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .constrain(true)
            .show(ctx, |ui| {
                modal_card_frame().show(ui, |ui| {
                    ui.set_width(380.0);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                    if render_modal_header(ui, &format!("Delete {count} Selected Hosts?")) {
                        close_modal = true;
                    }

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "This will permanently remove the selected hosts from hosts.toml and delete their saved credentials.",
                        )
                        .size(13.0)
                        .color(theme::text_secondary()),
                    );

                    if !preview_names.is_empty() {
                        ui.add_space(4.0);
                        egui::Frame::new()
                            .fill(theme::bg_input())
                            .corner_radius(6.0)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for name in &preview_names {
                                    ui.label(
                                        RichText::new(format!("\u{2022} {name}"))
                                            .size(12.5)
                                            .color(theme::text_primary()),
                                    );
                                }
                                if count > preview_names.len() {
                                    ui.label(
                                        RichText::new(format!(
                                            "...and {} more",
                                            count - preview_names.len()
                                        ))
                                        .size(12.0)
                                        .color(theme::text_muted()),
                                    );
                                }
                            });
                    }

                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let del_btn = egui::Button::new(
                            RichText::new(format!("Delete {count} Hosts"))
                                .strong()
                                .color(theme::contrast_text_for(theme::danger())),
                        )
                        .fill(theme::danger())
                        .stroke(Stroke::NONE)
                        .corner_radius(6.0)
                        .min_size(Vec2::new(118.0, 32.0));
                        if ui
                            .add(del_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            confirm_delete = true;
                        }

                        let cancel_btn = egui::Button::new(
                            RichText::new("Cancel").color(theme::text_primary()),
                        )
                        .fill(theme::bg_card())
                        .stroke(Stroke::NONE)
                        .corner_radius(6.0)
                        .min_size(Vec2::new(82.0, 32.0));
                        if ui
                            .add(cancel_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            close_modal = true;
                        }
                    });
                });
            });

        if confirm_delete {
            let id_set: HashSet<String> = ids.into_iter().collect();
            let mut removed_accounts = Vec::new();
            self.profiles.retain(|p| {
                if id_set.contains(&p.id) {
                    removed_accounts.push(p.keyring_account());
                    false
                } else {
                    true
                }
            });
            for acc in removed_accounts {
                config::delete_secret(&acc);
            }
            for id in &id_set {
                self.selected_host_ids.remove(id);
            }
            if self
                .selected_profile_id
                .as_deref()
                .map(|id| id_set.contains(id))
                .unwrap_or(false)
            {
                self.selected_profile_id = None;
            }
            self.persist_hosts_config();
            close_modal = true;
        }

        if close_modal {
            self.confirm_bulk_delete_ids = None;
        }
    }

}

