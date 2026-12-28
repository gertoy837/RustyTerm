use crate::app::{RustyTermApp, MAX_TERM_FONT_SIZE, MIN_TERM_FONT_SIZE};
use crate::config;
use crate::theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, RichText, ScrollArea, Stroke, Vec2,
};
use egui_phosphor::regular as icons;

impl RustyTermApp {
    pub(crate) fn render_settings_view(&mut self, ctx: &egui::Context) {
        let mut settings_changed = false;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg_window())
                    .inner_margin(Margin::same(24)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    let max_w = ui.available_width().min(960.0);
                    ui.set_max_width(max_w);

                    // Page Header
                    ui.label(
                        RichText::new(format!("{}  Appearance & Settings", icons::GEAR))
                            .size(21.0)
                            .strong()
                            .color(theme::text_primary()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Customize color theme, accent color, terminal font size, and cursor style. All changes preview live.",
                        )
                        .size(13.0)
                        .color(theme::text_secondary()),
                    );

                    ui.add_space(20.0);

                    // Section 1: Theme Presets
                    ui.label(
                        RichText::new(format!("{}  Theme Preset", icons::PALETTE))
                            .size(15.0)
                            .strong()
                            .color(theme::text_primary()),
                    );
                    ui.add_space(10.0);

                    let avail_w = ui.available_width();
                    let spacing = 12.0_f32;
                    let cols: usize = if avail_w >= 720.0 {
                        3
                    } else if avail_w >= 460.0 {
                        2
                    } else {
                        1
                    };
                    let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(160.0);
                    let card_h = 92.0_f32;

                    for chunk in theme::THEME_PRESETS.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(spacing, spacing);
                            for preset in chunk {
                                let is_active = self.settings.theme_preset == preset.id;
                                let preview = theme::palette_for_preset(preset.id, None);

                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(card_w, card_h),
                                    egui::Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

                                let fill = if is_active {
                                    theme::bg_card_selected()
                                } else if resp.hovered() {
                                    theme::bg_card_hover()
                                } else {
                                    theme::bg_card()
                                };
                                let stroke = if is_active {
                                    Stroke::new(1.5_f32, theme::accent_primary())
                                } else {
                                    Stroke::new(1.0_f32, theme::border_subtle())
                                };

                                let p = ui.painter();
                                p.rect(
                                    rect,
                                    CornerRadius::same(10),
                                    fill,
                                    stroke,
                                    egui::StrokeKind::Inside,
                                );

                                // Mini theme color dots preview (bg_terminal, bg_card, accent)
                                let dot_y = rect.top() + 24.0;
                                let dot_colors = [
                                    preview.bg_terminal,
                                    preview.bg_card,
                                    preview.accent_primary,
                                ];
                                for (i, c) in dot_colors.iter().enumerate() {
                                    let cx = rect.left() + 22.0 + i as f32 * 22.0;
                                    p.circle_filled(egui::pos2(cx, dot_y), 8.5, *c);
                                    p.circle_stroke(
                                        egui::pos2(cx, dot_y),
                                        8.5,
                                        Stroke::new(1.0_f32, theme::border_subtle()),
                                    );
                                }

                                // Active check badge in top-right
                                if is_active {
                                    let badge_pos = egui::pos2(rect.right() - 20.0, dot_y);
                                    p.circle_filled(badge_pos, 9.0, theme::accent_primary());
                                    p.text(
                                        badge_pos,
                                        egui::Align2::CENTER_CENTER,
                                        icons::CHECK,
                                        FontId::proportional(11.0),
                                        theme::text_on_accent(),
                                    );
                                }

                                p.text(
                                    egui::pos2(rect.left() + 14.0, rect.top() + 50.0),
                                    egui::Align2::LEFT_CENTER,
                                    preset.label,
                                    FontId::proportional(14.5),
                                    theme::text_primary(),
                                );
                                p.text(
                                    egui::pos2(rect.left() + 14.0, rect.top() + 70.0),
                                    egui::Align2::LEFT_CENTER,
                                    preset.description,
                                    FontId::proportional(12.0),
                                    theme::text_secondary(),
                                );

                                if resp.clicked() {
                                    self.settings.theme_preset = preset.id.to_string();
                                    settings_changed = true;
                                }
                            }
                        });
                        ui.add_space(spacing);
                    }

                    ui.add_space(12.0);

                    // Section 2: Accent Color Swatches
                    egui::Frame::new()
                        .fill(theme::bg_card())
                        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                        .corner_radius(10.0)
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Accent Color")
                                        .size(14.5)
                                        .strong()
                                        .color(theme::text_primary()),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let reset_btn = egui::Button::new(
                                            RichText::new("Reset to Preset")
                                                .size(12.0)
                                                .color(theme::text_secondary()),
                                        )
                                        .fill(theme::bg_input())
                                        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(104.0, 26.0));
                                        if ui
                                            .add(reset_btn)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            self.settings.accent_hex = None;
                                            settings_changed = true;
                                        }
                                    },
                                );
                            });
                            ui.add_space(10.0);

                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                for (name, hex) in theme::ACCENT_SWATCHES {
                                    let swatch_col = theme::parse_hex_color(hex)
                                        .unwrap_or_else(theme::accent_primary);
                                    let is_selected = self
                                        .settings
                                        .accent_hex
                                        .as_deref()
                                        .map(|h| h.eq_ignore_ascii_case(hex))
                                        .unwrap_or(false);

                                    let (s_rect, s_resp) = ui.allocate_exact_size(
                                        Vec2::new(104.0, 34.0),
                                        egui::Sense::click(),
                                    );
                                    let s_resp =
                                        s_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let p = ui.painter();
                                    p.rect(
                                        s_rect,
                                        CornerRadius::same(8),
                                        if is_selected {
                                            theme::bg_card_selected()
                                        } else if s_resp.hovered() {
                                            theme::bg_card_hover()
                                        } else {
                                            theme::bg_input()
                                        },
                                        if is_selected {
                                            Stroke::new(1.5_f32, swatch_col)
                                        } else {
                                            Stroke::new(1.0_f32, theme::border_subtle())
                                        },
                                        egui::StrokeKind::Inside,
                                    );
                                    p.circle_filled(
                                        egui::pos2(s_rect.left() + 18.0, s_rect.center().y),
                                        7.0,
                                        swatch_col,
                                    );
                                    p.text(
                                        egui::pos2(s_rect.left() + 33.0, s_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        *name,
                                        FontId::proportional(13.0),
                                        theme::text_primary(),
                                    );

                                    if s_resp.clicked() {
                                        self.settings.accent_hex = Some((*hex).to_string());
                                        settings_changed = true;
                                    }
                                }
                            });
                        });

                    ui.add_space(16.0);

                    // Section 3: Terminal Font Size & Cursor Style
                    egui::Frame::new()
                        .fill(theme::bg_card())
                        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                        .corner_radius(10.0)
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!("{}  Terminal Display", icons::TERMINAL))
                                    .size(14.5)
                                    .strong()
                                    .color(theme::text_primary()),
                            );
                            ui.add_space(12.0);

                            // Font size row
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("Default Font Size")
                                            .size(13.5)
                                            .color(theme::text_primary()),
                                    );
                                    ui.label(
                                        RichText::new(
                                            "Adjust base terminal monospace size (11 \u{2013} 26 px)",
                                        )
                                        .size(12.0)
                                        .color(theme::text_secondary()),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                        let reset_fs = egui::Button::new(
                                            RichText::new("Reset")
                                                .size(12.5)
                                                .color(theme::text_secondary()),
                                        )
                                        .fill(theme::bg_input())
                                        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(62.0, 30.0));
                                        if ui
                                            .add(reset_fs)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            self.settings.terminal_font_size = 14.0;
                                            self.terminal_font_size = 14.0;
                                            settings_changed = true;
                                        }

                                        let plus_btn = egui::Button::new(
                                            RichText::new("+").strong().size(14.0),
                                        )
                                        .fill(theme::bg_input())
                                        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(32.0, 30.0));
                                        if ui
                                            .add(plus_btn)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            let next = (self.settings.terminal_font_size + 1.0)
                                                .clamp(MIN_TERM_FONT_SIZE, MAX_TERM_FONT_SIZE);
                                            self.settings.terminal_font_size = next;
                                            self.terminal_font_size = next;
                                            settings_changed = true;
                                        }

                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0} px",
                                                self.settings.terminal_font_size
                                            ))
                                            .monospace()
                                            .strong()
                                            .size(13.5)
                                            .color(theme::text_primary()),
                                        );

                                        let minus_btn = egui::Button::new(
                                            RichText::new("-").strong().size(14.0),
                                        )
                                        .fill(theme::bg_input())
                                        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                                        .corner_radius(6.0)
                                        .min_size(Vec2::new(32.0, 30.0));
                                        if ui
                                            .add(minus_btn)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            let next = (self.settings.terminal_font_size - 1.0)
                                                .clamp(MIN_TERM_FONT_SIZE, MAX_TERM_FONT_SIZE);
                                            self.settings.terminal_font_size = next;
                                            self.terminal_font_size = next;
                                            settings_changed = true;
                                        }
                                    },
                                );
                            });

                            ui.add_space(14.0);
                            let sep_rect = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 1.0),
                                egui::Sense::hover(),
                            ).0;
                            ui.painter().rect_filled(sep_rect, 0.0, theme::border_subtle());
                            ui.add_space(14.0);

                            // Cursor style row
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("Cursor Style")
                                            .size(13.5)
                                            .color(theme::text_primary()),
                                    );
                                    ui.label(
                                        RichText::new(
                                            "Choose how the active cursor renders in SSH & Local sessions",
                                        )
                                        .size(12.0)
                                        .color(theme::text_secondary()),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        egui::Frame::new()
                                            .fill(theme::bg_segment_track())
                                            .corner_radius(7.0)
                                            .inner_margin(Margin::same(3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing =
                                                        Vec2::new(4.0, 0.0);
                                                    for (id, label) in [
                                                        ("block", "Block"),
                                                        ("bar", "Bar"),
                                                        ("underline", "Underline"),
                                                    ] {
                                                        let active =
                                                            self.settings.cursor_style == id;
                                                        let label_text = if active {
                                                            RichText::new(label)
                                                                .size(12.5)
                                                                .strong()
                                                                .color(theme::text_primary())
                                                        } else {
                                                            RichText::new(label)
                                                                .size(12.5)
                                                                .color(theme::text_muted())
                                                        };
                                                        let btn = egui::Button::new(label_text)
                                                            .fill(if active {
                                                                theme::bg_segment_active()
                                                            } else {
                                                                Color32::TRANSPARENT
                                                            })
                                                            .stroke(if active {
                                                                Stroke::new(
                                                                    1.0_f32,
                                                                    theme::border_subtle(),
                                                                )
                                                            } else {
                                                                Stroke::NONE
                                                            })
                                                            .corner_radius(5.0)
                                                            .min_size(Vec2::new(76.0, 28.0));
                                                        if ui
                                                            .add(btn)
                                                            .on_hover_cursor(
                                                                egui::CursorIcon::PointingHand,
                                                            )
                                                            .clicked()
                                                        {
                                                            self.settings.cursor_style =
                                                                id.to_string();
                                                            settings_changed = true;
                                                        }
                                                    }
                                                });
                                            });
                                    },
                                );
                            });
                        });

                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(format!(
                            "Settings file: {}",
                            config::settings_file_path().display()
                        ))
                        .size(11.5)
                        .color(theme::text_muted()),
                    );
                });
            });

        if settings_changed {
            theme::apply_settings_theme(ctx, &self.settings);
            self.persist_settings();
        }
    }

    pub(crate) fn render_shortcuts_view(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg_window())
                    .inner_margin(Margin::same(24)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    let max_w = ui.available_width().min(980.0);
                    ui.set_max_width(max_w);

                    // Page Header
                    ui.label(
                        RichText::new(format!("{}  Keyboard Shortcuts", icons::KEYBOARD))
                            .size(21.0)
                            .strong()
                            .color(theme::text_primary()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Panduan cepat shortcut keyboard dan gestur mouse untuk Terminal, Tab, dan Saved Hosts.",
                        )
                        .size(13.0)
                        .color(theme::text_secondary()),
                    );

                    ui.add_space(20.0);

                    let avail_w = ui.available_width();
                    let spacing = 14.0_f32;
                    let two_col = avail_w >= 760.0;
                    let col_w = if two_col {
                        (avail_w - spacing) * 0.5
                    } else {
                        avail_w
                    };

                    let terminal_items: &[(&str, &str)] = &[
                        ("Ctrl + Shift + C", "Copy teks yang dipilih"),
                        ("Ctrl + Shift + V", "Paste dari clipboard"),
                        (
                            "Ctrl + + / - / 0",
                            "Zoom in, zoom out, dan reset ukuran font terminal",
                        ),
                        (
                            "Right Click",
                            "Buka menu konteks terminal (Copy / Paste / Clear)",
                        ),
                    ];

                    let tabs_items: &[(&str, &str)] = &[
                        ("Ctrl + W / Klik \u{00D7}", "Tutup tab aktif"),
                        (
                            "Scroll Wheel",
                            "Geser daftar tab ke kiri / kanan (di atas tab bar)",
                        ),
                        (
                            "Drag Title Bar",
                            "Pindahkan jendela aplikasi (area kosong title bar)",
                        ),
                        (
                            "Double-Click Title Bar",
                            "Maximize / Restore jendela aplikasi",
                        ),
                    ];

                    let hosts_items: &[(&str, &str)] = &[
                        (
                            "Left Click",
                            "Connect atau fokus ke tab host yang sudah terbuka",
                        ),
                        (
                            "Right Click (Host)",
                            "Connect, Open in New Tab, Edit, Duplicate, Move to Workspace, Delete",
                        ),
                        (
                            "Drag & Drop (Host)",
                            "Urutkan host atau pindahkan ke Workspace lain (mendukung multi-host)",
                        ),
                        (
                            "Click + Drag (Area kosong)",
                            "Multi-select beberapa host sekaligus",
                        ),
                        ("Ctrl + Click", "Tambah / hapus host dari seleksi"),
                        ("Shift + Click", "Seleksi rentang beberapa host sekaligus"),
                        ("Esc", "Batal / kosongkan seleksi host atau tutup modal"),
                    ];

                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(spacing, spacing);
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    render_shortcut_category_card(
                                        ui,
                                        icons::TERMINAL,
                                        "Terminal",
                                        terminal_items,
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    render_shortcut_category_card(
                                        ui,
                                        icons::APP_WINDOW,
                                        "Tabs & Window",
                                        tabs_items,
                                    );
                                },
                            );
                        });
                    } else {
                        render_shortcut_category_card(
                            ui,
                            icons::TERMINAL,
                            "Terminal",
                            terminal_items,
                        );
                        ui.add_space(spacing);
                        render_shortcut_category_card(
                            ui,
                            icons::APP_WINDOW,
                            "Tabs & Window",
                            tabs_items,
                        );
                    }

                    ui.add_space(spacing);

                    render_shortcut_category_card(
                        ui,
                        icons::HARD_DRIVES,
                        "Saved Hosts & Workspace",
                        hosts_items,
                    );
                });
            });
    }
}

fn render_shortcut_category_card(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    rows: &[(&str, &str)],
) {
    egui::Frame::new()
        .fill(theme::bg_card())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(10.0)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!("{icon}  {title}"))
                    .size(15.0)
                    .strong()
                    .color(theme::text_primary()),
            );
            ui.add_space(10.0);

            for (idx, (keys, desc)) in rows.iter().enumerate() {
                if idx > 0 {
                    let sep_rect = ui
                        .allocate_exact_size(
                            Vec2::new(ui.available_width(), 1.0),
                            egui::Sense::hover(),
                        )
                        .0;
                    ui.painter()
                        .rect_filled(sep_rect, 0.0, theme::border_subtle());
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
                    egui::Frame::new()
                        .fill(theme::bg_input())
                        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                        .corner_radius(6.0)
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(*keys)
                                    .monospace()
                                    .size(12.0)
                                    .strong()
                                    .color(theme::accent_soft()),
                            );
                        });
                    ui.label(
                        RichText::new(*desc)
                            .size(13.0)
                            .color(theme::text_secondary()),
                    );
                });
                ui.add_space(6.0);
            }
        });
}


