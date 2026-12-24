#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod arrange;
mod brand;
mod crop;
mod fonts;
#[cfg(test)]
mod design_rules;
mod gl_gray;
mod icons;
mod mem;
mod model;
mod palette;
mod picture;
mod refb;
mod storage;
mod theme;
mod tiers;
mod updater;
mod vector;
mod win32;

use eframe::egui;

/// On Windows the icon comes from the executable's own resources, drawn for each size; the empty
/// one here only keeps eframe from setting its logo.
fn load_app_icon() -> Option<egui::IconData> {
    if cfg!(windows) {
        return Some(egui::IconData::default());
    }
    let img = image::load_from_memory(include_bytes!("../assets/icon.png")).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Refboard")
        .with_inner_size([1080.0, 720.0])
        .with_min_inner_size([320.0, 240.0])
        .with_decorations(false)
        .with_resizable(true)
        .with_drag_and_drop(true);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };

    eframe::run_native(
        "Refboard",
        options,
        Box::new(|cc| {
            let mut app = app::RefboardApp::new(cc);
            // `refboard-native.exe board.refb`, or a board dropped onto the executable
            let files: Vec<_> = std::env::args_os().skip(1).map(Into::into).collect();
            if files.is_empty() {
                app.play_launch();
            }
            app.open_board_files(files);
            Ok(Box::new(app))
        }),
    )
}
