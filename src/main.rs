#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod scroll;
mod storage;
mod theme;
mod translate;

use eframe::egui;

fn main() -> eframe::Result<()> {
    storage::ensure_migrated();
    let saved = storage::load_session();
    let icon = egui::IconData {
        rgba: include_bytes!("../assets/icon-256.rgba").to_vec(),
        width: 256,
        height: 256,
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("org.wgxls.yiji")
        .with_title("Yiji")
        .with_decorations(false)
        .with_transparent(true)
        .with_icon(icon)
        .with_inner_size([
            saved.window.width.max(720.0),
            saved.window.height.max(460.0),
        ])
        .with_min_inner_size([720.0, 460.0])
        .with_maximized(saved.window.maximized);
    if let (Some(x), Some(y)) = (saved.window.x, saved.window.y) {
        viewport = viewport.with_position([x, y]);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Yiji",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
