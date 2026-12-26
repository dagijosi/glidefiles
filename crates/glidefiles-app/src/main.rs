#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod pane;
mod theme;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GlideFiles")
            .with_inner_size([1280.0, 780.0])
            .with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "GlideFiles",
        native_options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(app::GlideFilesApp::new(cc)))
        }),
    )
}
