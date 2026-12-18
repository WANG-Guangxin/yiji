#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod scroll;
mod storage;
mod theme;
mod translate;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let icon = egui::IconData {
        rgba: include_bytes!("../assets/icon-256.rgba").to_vec(),
        width: 256,
        height: 256,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("org.wgxls.yiji")
            .with_title("Yiji · 译记")
            .with_icon(icon)
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([560.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Yiji",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
