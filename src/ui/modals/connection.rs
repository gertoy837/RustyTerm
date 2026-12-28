use super::{
    modal_card_frame, render_auth_segmented_toggle, render_modal_actions, render_modal_backdrop,
    render_modal_header, show_text_edit_select_all,
};
use crate::app::{MainView, RustyTermApp};
use crate::config::{self, AuthMethod, HostProfile};
use crate::ssh::{AuthConfig, ConnectRequest};
use crate::theme;
use eframe::egui::{self, Key, Margin, RichText, Stroke, Vec2};

impl RustyTermApp {
    pub(crate) fn render_new_connection_modal(&mut self, ctx: &egui::Context) {
        if self.new_conn_modal.is_none() {
            return;
        }

        let mut close_modal = false;
        let mut submit_connect = false;

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close_modal = true;
        }

        if render_modal_backdrop(ctx, "new_conn_modal_backdrop") {
            close_modal = true;
        }

        // Centered modal card (auto-fit height, symmetrical 20px margin, Order::Foreground)
        egui::Area::new(egui::Id::new("new_conn_modal_card"))
            .order(egui::Order::Foreground)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                modal_card_frame().show(ui, |ui| {
                    ui.set_width(380.0);

                    if let Some(modal) = self.new_conn_modal.as_mut() {
                        if render_modal_header(ui, "New Connection") {
                            close_modal = true;
                        }

                        ui.add_space(14.0);

                        // Row 1: Host / IP (dominant) + Port (compact)
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Host / IP")
                                        .size(12.0)
                                        .color(theme::text_secondary()),
                                );
                                let host_resp = ui.add(
                                    egui::TextEdit::singleline(&mut modal.host)
                                        .desired_width(282.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new("192.168.1.10 or server.example.com")
                                                .color(theme::text_placeholder()),
                                        ),
                                );
                                if modal.just_opened {
                                    host_resp.request_focus();
                                    modal.just_opened = false;
                                }
                                if host_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    submit_connect = true;
                                }
                            });

                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Port")
                                        .size(12.0)
                                        .color(theme::text_secondary()),
                                );
                                let port_resp = show_text_edit_select_all(
                                    ui,
                                    &mut modal.port,
                                    72.0,
                                    Margin::symmetric(10, 7),
                                    "22",
                                );
                                if port_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    submit_connect = true;
                                }
                            });
                        });

                        ui.add_space(10.0);

                        // Row 2: Username
                        ui.label(
                            RichText::new("Username")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        let user_resp = show_text_edit_select_all(
                            ui,
                            &mut modal.username,
                            f32::INFINITY,
                            Margin::symmetric(10, 7),
                            "root",
                        );
                        if user_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            submit_connect = true;
                        }

                        ui.add_space(12.0);

                        // Row 3: Segmented toggle Password | SSH Key
                        ui.label(
                            RichText::new("Authentication")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        render_auth_segmented_toggle(ui, &mut modal.use_key);

                        ui.add_space(10.0);

                        if modal.use_key {
                            ui.label(
                                RichText::new("Private Key File")
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut modal.key_path)
                                        .desired_width(286.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new("C:\\Users\\...\\id_ed25519 or .pem")
                                                .color(theme::text_placeholder()),
                                        ),
                                );
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Browse...")
                                                .size(12.0)
                                                .color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(76.0, 30.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(p) = rfd::FileDialog::new()
                                        .set_title("Select SSH Private Key")
                                        .pick_file()
                                    {
                                        modal.key_path = p.display().to_string();
                                    }
                                }
                            });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Passphrase (optional)")
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                            ui.horizontal(|ui| {
                                let pass_resp = ui.add(
                                    egui::TextEdit::singleline(&mut modal.secret)
                                        .password(!modal.show_secret)
                                        .desired_width(308.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new("Leave empty if unencrypted")
                                                .color(theme::text_placeholder()),
                                        ),
                                );
                                if pass_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    submit_connect = true;
                                }
                                let eye = if modal.show_secret { "Hide" } else { "Show" };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(eye)
                                                .size(11.5)
                                                .color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(54.0, 30.0)),
                                    )
                                    .clicked()
                                {
                                    modal.show_secret = !modal.show_secret;
                                }
                            });
                        } else {
                            ui.label(
                                RichText::new("Password")
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                            ui.horizontal(|ui| {
                                let pass_resp = ui.add(
                                    egui::TextEdit::singleline(&mut modal.secret)
                                        .password(!modal.show_secret)
                                        .desired_width(308.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new(
                                                "Kosongkan untuk Tailscale SSH / tanpa password",
                                            )
                                            .color(theme::text_placeholder()),
                                        ),
                                );
                                if pass_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    submit_connect = true;
                                }
                                let eye = if modal.show_secret { "Hide" } else { "Show" };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(eye)
                                                .size(11.5)
                                                .color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(54.0, 30.0)),
                                    )
                                    .clicked()
                                {
                                    modal.show_secret = !modal.show_secret;
                                }
                            });
                        }

                        ui.add_space(12.0);

                        // Optional: Save to Saved Hosts
                        ui.checkbox(
                            &mut modal.save_to_hosts,
                            RichText::new("Save to Saved Hosts")
                                .size(12.5)
                                .color(theme::text_primary()),
                        );

                        if modal.save_to_hosts {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Alias / Name")
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                            let alias_resp = ui.add(
                                egui::TextEdit::singleline(&mut modal.alias)
                                    .desired_width(f32::INFINITY)
                                    .background_color(theme::bg_input())
                                    .margin(Margin::symmetric(10, 7))
                                    .hint_text(
                                        RichText::new("e.g. Production Server")
                                            .color(theme::text_placeholder()),
                                    ),
                            );
                            if alias_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                submit_connect = true;
                            }
                        }

                        if let Some(err) = &modal.error {
                            ui.add_space(8.0);
                            ui.label(RichText::new(err).size(12.0).color(theme::danger()));
                        }

                        ui.add_space(18.0);
                        let (canceled, confirmed) = render_modal_actions(ui, "Connect");
                        if canceled {
                            close_modal = true;
                        }
                        if confirmed {
                            submit_connect = true;
                        }
                    }
                });
            });

        if submit_connect {
            if let Some(modal) = self.new_conn_modal.as_mut() {
                let host = modal.host.trim().to_string();
                let username = modal.username.trim().to_string();
                let port = modal.port.trim().parse::<u16>().unwrap_or(22);

                if host.is_empty() || username.is_empty() {
                    modal.error = Some("Host and username are required.".to_string());
                } else if modal.use_key && modal.key_path.trim().is_empty() {
                    modal.error = Some("Please select an SSH private key file.".to_string());
                } else {
                    let display_title = if modal.save_to_hosts && !modal.alias.trim().is_empty() {
                        Some(modal.alias.trim().to_string())
                    } else {
                        None
                    };

                    let auth = if modal.use_key {
                        AuthConfig::PrivateKey {
                            path: modal.key_path.trim().to_string(),
                            passphrase: if modal.secret.is_empty() {
                                None
                            } else {
                                Some(modal.secret.clone())
                            },
                        }
                    } else {
                        AuthConfig::Password(modal.secret.clone())
                    };

                    if modal.save_to_hosts {
                        let profile_name = if modal.alias.trim().is_empty() {
                            format!("{username}@{host}")
                        } else {
                            modal.alias.trim().to_string()
                        };
                        let auth_method = if modal.use_key {
                            AuthMethod::PrivateKey {
                                key_path: modal.key_path.trim().to_string(),
                            }
                        } else {
                            AuthMethod::Password
                        };
                        let profile = HostProfile::new(
                            profile_name,
                            host.clone(),
                            port,
                            username.clone(),
                            auth_method,
                            None,
                            self.active_workspace_filter.clone(),
                        );
                        let account_key = profile.keyring_account();
                        let secret_to_save = modal.secret.clone();
                        let profile_id = profile.id.clone();
                        self.profiles.push(profile);
                        self.selected_profile_id = Some(profile_id);

                        if let Err(err) = config::save_secret(&account_key, &secret_to_save) {
                            self.sidebar_error =
                                Some(format!("Credential Manager error: {err:#}"));
                        } else {
                            self.persist_hosts_config();
                        }
                    }

                    // Reuse active empty "New Tab", otherwise open a new tab
                    if !self.current_tab().is_empty_new_tab() {
                        self.open_new_tab();
                    }

                    let req = ConnectRequest {
                        host,
                        port,
                        username,
                        auth,
                        jump_host: None,
                        cols: self.current_tab().term_cols as u32,
                        rows: self.current_tab().term_rows as u32,
                    };
                    self.main_view = MainView::Terminal;
                    self.current_tab_mut().start_connect(req, display_title);
                    close_modal = true;
                }
            }
        }

        if close_modal {
            self.new_conn_modal = None;
        }
    }

    pub(crate) fn render_profile_editor_modal(&mut self, ctx: &egui::Context) {
        if self.profile_editor.is_none() {
            return;
        }

        let mut close_modal = false;
        let mut save_clicked = false;

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close_modal = true;
        }

        if render_modal_backdrop(ctx, "profile_editor_backdrop") {
            close_modal = true;
        }

        let jump_candidates: Vec<(String, String)> = self
            .profiles
            .iter()
            .filter(|p| {
                self.profile_editor
                    .as_ref()
                    .and_then(|e| e.editing_id.as_deref())
                    != Some(p.id.as_str())
            })
            .map(|p| {
                let name = if p.name.is_empty() {
                    p.host.clone()
                } else {
                    p.name.clone()
                };
                (
                    p.id.clone(),
                    format!("{} ({}@{}:{})", name, p.username, p.host, p.port),
                )
            })
            .collect();

        let ws_candidates = self.workspaces.clone();

        egui::Area::new(egui::Id::new("profile_editor_card"))
            .order(egui::Order::Foreground)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                modal_card_frame().show(ui, |ui| {
                    ui.set_width(380.0);

                    if let Some(editor) = self.profile_editor.as_mut() {
                        let title = if editor.editing_id.is_some() {
                            "Edit Host Profile"
                        } else {
                            "New Host Profile"
                        };

                        if render_modal_header(ui, title) {
                            close_modal = true;
                        }

                        ui.add_space(14.0);

                        // Row 1: Alias
                        ui.label(
                            RichText::new("Alias")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        let alias_resp = ui.add(
                            egui::TextEdit::singleline(&mut editor.name)
                                .desired_width(f32::INFINITY)
                                .background_color(theme::bg_input())
                                .margin(Margin::symmetric(10, 7))
                                .hint_text(
                                    RichText::new("Production Web").color(theme::text_placeholder()),
                                ),
                        );
                        if editor.just_opened {
                            alias_resp.request_focus();
                            editor.just_opened = false;
                        }
                        if alias_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            save_clicked = true;
                        }

                        ui.add_space(10.0);

                        // Row 2: Host / IP + Port
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Host / IP")
                                        .size(12.0)
                                        .color(theme::text_secondary()),
                                );
                                let host_resp = ui.add(
                                    egui::TextEdit::singleline(&mut editor.host)
                                        .desired_width(282.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new("10.0.0.5 or example.com")
                                                .color(theme::text_placeholder()),
                                        ),
                                );
                                if host_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    save_clicked = true;
                                }
                            });

                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Port")
                                        .size(12.0)
                                        .color(theme::text_secondary()),
                                );
                                let port_resp = show_text_edit_select_all(
                                    ui,
                                    &mut editor.port,
                                    72.0,
                                    Margin::symmetric(10, 7),
                                    "22",
                                );
                                if port_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    save_clicked = true;
                                }
                            });
                        });

                        ui.add_space(10.0);

                        // Row 3: Username
                        ui.label(
                            RichText::new("Username")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        let user_resp = show_text_edit_select_all(
                            ui,
                            &mut editor.username,
                            f32::INFINITY,
                            Margin::symmetric(10, 7),
                            "root",
                        );
                        if user_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            save_clicked = true;
                        }

                        ui.add_space(12.0);

                        // Row 4: Segmented toggle Password | SSH Key
                        ui.label(
                            RichText::new("Authentication")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        render_auth_segmented_toggle(ui, &mut editor.use_key);

                        ui.add_space(10.0);

                        if editor.use_key {
                            ui.label(
                                RichText::new("Private Key File")
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut editor.key_path)
                                        .desired_width(286.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new("Path to .pem / id_ed25519")
                                                .color(theme::text_placeholder()),
                                        ),
                                );
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Browse...")
                                                .size(12.0)
                                                .color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(76.0, 30.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(p) = rfd::FileDialog::new()
                                        .set_title("Select SSH Private Key")
                                        .pick_file()
                                    {
                                        editor.key_path = p.display().to_string();
                                    }
                                }
                            });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Passphrase (optional)")
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                            ui.horizontal(|ui| {
                                let pass_resp = ui.add(
                                    egui::TextEdit::singleline(&mut editor.secret)
                                        .password(!editor.show_secret)
                                        .desired_width(308.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new("Stored in Windows Credential Manager")
                                                .color(theme::text_placeholder()),
                                        ),
                                );
                                if pass_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    save_clicked = true;
                                }
                                let eye = if editor.show_secret { "Hide" } else { "Show" };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(eye)
                                                .size(11.5)
                                                .color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(54.0, 30.0)),
                                    )
                                    .clicked()
                                {
                                    editor.show_secret = !editor.show_secret;
                                }
                            });
                        } else {
                            ui.label(
                                RichText::new("Password")
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                            ui.horizontal(|ui| {
                                let pass_resp = ui.add(
                                    egui::TextEdit::singleline(&mut editor.secret)
                                        .password(!editor.show_secret)
                                        .desired_width(308.0)
                                        .background_color(theme::bg_input())
                                        .margin(Margin::symmetric(10, 7))
                                        .hint_text(
                                            RichText::new(
                                                "Kosongkan untuk Tailscale SSH / tanpa password",
                                            )
                                            .color(theme::text_placeholder()),
                                        ),
                                );
                                if pass_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    save_clicked = true;
                                }
                                let eye = if editor.show_secret { "Hide" } else { "Show" };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(eye)
                                                .size(11.5)
                                                .color(theme::text_btn_subtle()),
                                        )
                                        .fill(theme::bg_btn_subtle())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(54.0, 30.0)),
                                    )
                                    .clicked()
                                {
                                    editor.show_secret = !editor.show_secret;
                                }
                            });
                        }

                        ui.add_space(12.0);

                        // Workspace (Optional)
                        ui.label(
                            RichText::new("Workspace (Opsional)")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        let selected_ws_text = editor
                            .workspace
                            .as_deref()
                            .unwrap_or("None (General)");
                        egui::ComboBox::from_id_salt("profile_workspace_combo")
                            .width(380.0)
                            .selected_text(selected_ws_text)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut editor.workspace,
                                    None,
                                    "None (General)",
                                );
                                for ws in &ws_candidates {
                                    ui.selectable_value(
                                        &mut editor.workspace,
                                        Some(ws.clone()),
                                        ws,
                                    );
                                }
                            });

                        ui.add_space(10.0);

                        // Jump Host (Optional / ProxyJump)
                        ui.label(
                            RichText::new("Jump Host (Opsional / ProxyJump)")
                                .size(12.0)
                                .color(theme::text_secondary()),
                        );
                        let selected_jump_text = editor
                            .jump_host_id
                            .as_deref()
                            .and_then(|jid| {
                                jump_candidates
                                    .iter()
                                    .find(|(id, _)| id == jid)
                                    .map(|(_, label)| label.as_str())
                            })
                            .unwrap_or("None (Direct connection)");

                        egui::ComboBox::from_id_salt("profile_jump_host_combo")
                            .width(380.0)
                            .selected_text(selected_jump_text)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut editor.jump_host_id,
                                    None,
                                    "None (Direct connection)",
                                );
                                for (cand_id, cand_label) in &jump_candidates {
                                    ui.selectable_value(
                                        &mut editor.jump_host_id,
                                        Some(cand_id.clone()),
                                        cand_label,
                                    );
                                }
                            });

                        if let Some(err) = &editor.error {
                            ui.add_space(8.0);
                            ui.label(RichText::new(err).size(12.0).color(theme::danger()));
                        }

                        ui.add_space(18.0);
                        let (canceled, confirmed) = render_modal_actions(ui, "Save Host");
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
            if let Some(editor) = self.profile_editor.as_mut() {
                let host = editor.host.trim().to_string();
                let username = editor.username.trim().to_string();
                let port = editor.port.trim().parse::<u16>().unwrap_or(22);
                if host.is_empty() || username.is_empty() {
                    editor.error = Some("Host and username cannot be empty.".to_string());
                } else {
                    let name = if editor.name.trim().is_empty() {
                        format!("{username}@{host}")
                    } else {
                        editor.name.trim().to_string()
                    };
                    let auth = if editor.use_key {
                        AuthMethod::PrivateKey {
                            key_path: editor.key_path.trim().to_string(),
                        }
                    } else {
                        AuthMethod::Password
                    };

                    let jump_host_id = editor.jump_host_id.clone();
                    let workspace = editor
                        .workspace
                        .as_deref()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    if let Some(ws) = &workspace {
                        if !self.workspaces.iter().any(|w| w.eq_ignore_ascii_case(ws)) {
                            self.workspaces.push(ws.clone());
                        }
                    }
                    let account_key = if let Some(edit_id) = &editor.editing_id {
                        if let Some(existing) =
                            self.profiles.iter_mut().find(|p| &p.id == edit_id)
                        {
                            existing.name = name;
                            existing.host = host;
                            existing.port = port;
                            existing.username = username;
                            existing.auth = auth;
                            existing.jump_host_id = jump_host_id;
                            existing.workspace = workspace;
                            existing.keyring_account()
                        } else {
                            let p = HostProfile::new(
                                name,
                                host,
                                port,
                                username,
                                auth,
                                jump_host_id,
                                workspace,
                            );
                            let key = p.keyring_account();
                            self.profiles.push(p);
                            key
                        }
                    } else {
                        let p = HostProfile::new(
                            name,
                            host,
                            port,
                            username,
                            auth,
                            jump_host_id,
                            workspace,
                        );
                        let key = p.keyring_account();
                        self.profiles.push(p);
                        key
                    };

                    if let Err(err) = config::save_secret(&account_key, &editor.secret) {
                        self.sidebar_error = Some(format!("Credential Manager error: {err:#}"));
                    } else {
                        self.persist_hosts_config();
                    }
                    close_modal = true;
                }
            }
        }

        if close_modal {
            self.profile_editor = None;
        }
    }

}

