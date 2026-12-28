#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod local_pty;
mod session;
mod ssh;
mod theme;
mod ui;

use app::RustyTermApp;
use eframe::egui;
use std::sync::Arc;

#[cfg(has_app_icon)]
fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

#[cfg(not(has_app_icon))]
fn load_app_icon() -> Option<egui::IconData> {
    None
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustyTerm")
        .with_decorations(false)
        .with_resizable(true)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([840.0, 520.0]);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RustyTerm",
        native_options,
        Box::new(|cc| {
            theme::setup_fonts(&cc.egui_ctx);
            theme::apply_theme(&cc.egui_ctx);
            Ok(Box::new(RustyTermApp::new(cc)))
        }),
    )
}
