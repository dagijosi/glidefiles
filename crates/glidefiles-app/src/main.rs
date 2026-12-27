#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod icons;
mod motion;
mod pane;
mod theme;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GlideFiles")
            .with_decorations(false)
            .with_inner_size([1320.0, 800.0])
            .with_min_inner_size([820.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "GlideFiles",
        native_options,
        Box::new(|cc| {
            theme::install_system_fonts(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(app::GlideFilesApp::new(cc)))
        }),
    )
}
