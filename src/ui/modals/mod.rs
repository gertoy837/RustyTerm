mod connection;
mod host_key;
mod workspace;

use crate::theme;
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};
use egui_phosphor::regular as icons;

pub(super) fn modal_card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::bg_modal())
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0_f32, theme::border_modal()))
        .shadow(egui::Shadow {
            offset: [0, 14],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(150),
        })
        .inner_margin(Margin::same(20))
}

pub(super) fn render_modal_backdrop(ctx: &egui::Context, id: &str) -> bool {
    let mut clicked_outside = false;
    let screen_rect = ctx.screen_rect();
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Middle)
        .constrain(true)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(screen_rect, 0.0, Color32::from_black_alpha(150));
            if resp.1.clicked() {
                clicked_outside = true;
            }
        });
    clicked_outside
}

fn modal_close_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::click());
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Close (Esc)");

    let (bg, fg) = if resp.is_pointer_button_down_on() {
        if theme::is_light() {
            (
                Color32::from_rgb(254, 202, 202),
                Color32::from_rgb(185, 28, 28),
            )
        } else {
            (
                Color32::from_rgb(77, 39, 50),  // pressed soft crimson
                Color32::from_rgb(252, 165, 165),
            )
        }
    } else if resp.hovered() {
        if theme::is_light() {
            (
                Color32::from_rgb(254, 226, 226),
                Color32::from_rgb(220, 38, 38),
            )
        } else {
            (
                Color32::from_rgb(59, 32, 40),  // #3B2028
                Color32::from_rgb(248, 113, 113), // #F87171
            )
        }
    } else {
        (Color32::TRANSPARENT, theme::text_secondary()) // #8B949E
    };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(6), bg);
    }
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icons::X,
        FontId::proportional(14.0),
        fg,
    );

    resp
}

pub(super) fn render_modal_header(ui: &mut egui::Ui, title: &str) -> bool {
    let mut close_clicked = false;
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 28.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(
                RichText::new(title)
                    .size(16.0)
                    .strong()
                    .color(theme::text_primary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if modal_close_button(ui).clicked() {
                    close_clicked = true;
                }
            });
        },
    );
    close_clicked
}

pub(super) fn render_auth_segmented_toggle(ui: &mut egui::Ui, use_key: &mut bool) {
    egui::Frame::new()
        .fill(theme::bg_segment_track())
        .corner_radius(7.0)
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            let half_w = (ui.available_width() - 4.0) * 0.5;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                let pass_btn = egui::Button::new(
                    if !*use_key {
                        RichText::new("Password")
                            .size(12.5)
                            .strong()
                            .color(theme::text_primary())
                    } else {
                        RichText::new("Password")
                            .size(12.5)
                            .color(theme::text_muted())
                    },
                )
                .min_size(Vec2::new(half_w, 28.0))
                .fill(if !*use_key {
                    theme::bg_segment_active()
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(if !*use_key {
                    Stroke::new(1.0_f32, theme::border_subtle())
                } else {
                    Stroke::NONE
                })
                .corner_radius(5.0);
                if ui.add(pass_btn).clicked() {
                    *use_key = false;
                }

                let key_btn = egui::Button::new(
                    if *use_key {
                        RichText::new("SSH Key")
                            .size(12.5)
                            .strong()
                            .color(theme::text_primary())
                    } else {
                        RichText::new("SSH Key")
                            .size(12.5)
                            .color(theme::text_muted())
                    },
                )
                .min_size(Vec2::new(half_w, 28.0))
                .fill(if *use_key {
                    theme::bg_segment_active()
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(if *use_key {
                    Stroke::new(1.0_f32, theme::border_subtle())
                } else {
                    Stroke::NONE
                })
                .corner_radius(5.0);
                if ui.add(key_btn).clicked() {
                    *use_key = true;
                }
            });
        });
}

pub(super) fn render_modal_actions(ui: &mut egui::Ui, primary_label: &str) -> (bool, bool) {
    let mut canceled = false;
    let mut confirmed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 34.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(primary_label)
                            .strong()
                            .size(13.0)
                            .color(theme::contrast_text_for(theme::accent_primary())),
                    )
                    .fill(theme::accent_primary())
                    .stroke(Stroke::NONE)
                    .corner_radius(6.0)
                    .min_size(Vec2::new(102.0, 32.0)),
                )
                .clicked()
            {
                confirmed = true;
            }

            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Cancel")
                            .size(13.0)
                            .color(theme::text_btn_subtle()),
                    )
                    .fill(theme::bg_btn_subtle())
                    .stroke(Stroke::NONE)
                    .corner_radius(6.0)
                    .min_size(Vec2::new(82.0, 32.0)),
                )
                .clicked()
            {
                canceled = true;
            }
        },
    );
    (canceled, confirmed)
}

pub(super) fn show_text_edit_select_all(
    ui: &mut egui::Ui,
    text: &mut String,
    desired_width: f32,
    margin: Margin,
    hint: &str,
) -> egui::Response {
    let mut output = egui::TextEdit::singleline(text)
        .desired_width(desired_width)
        .background_color(theme::bg_input())
        .margin(margin)
        .hint_text(RichText::new(hint).color(theme::text_placeholder()))
        .show(ui);
    if output.response.gained_focus() {
        let len = text.chars().count();
        output
            .state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(len),
            )));
        output.state.store(ui.ctx(), output.response.id);
    }
    output.response
}



