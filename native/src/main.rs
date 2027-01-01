#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod arrange;
mod brand;
mod crop;
mod fonts;
#[cfg(test)]
mod design_rules;
#[cfg(windows)]
mod drops;
mod gl_gray;
mod icons;
#[cfg(target_os = "macos")]
mod mac;
mod mem;
mod model;
mod palette;
mod picture;
mod pins;
mod refb;
mod screen_pick;
mod storage;
mod theme;
mod tiers;
mod tray;
mod updater;
mod vector;
mod win32;

use eframe::egui;

fn load_app_icon() -> Option<egui::IconData> {
    if cfg!(any(windows, target_os = "macos")) {
        return Some(egui::IconData::default());
    }
    let img = image::load_from_memory(include_bytes!("../assets/icon.png")).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

fn window_viewport(native_buttons: bool) -> egui::ViewportBuilder {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Refboard")
        .with_inner_size([1080.0, 720.0])
        .with_min_inner_size([320.0, 240.0])
        .with_decorations(native_buttons)
        .with_resizable(true)
        .with_drag_and_drop(true);

    // keep the native buttons above the transparent title bar
    if native_buttons {
        viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_titlebar_buttons_shown(true)
    } else {
        viewport
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--refboard-matte")) {
        if let Err(e) = vision::run_helper() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut files: Vec<std::path::PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
    if !tray::claim(&storage::data_root(), &files) {
        return Ok(());
    }

    let mut viewport = window_viewport(cfg!(target_os = "macos"));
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

    #[cfg(target_os = "macos")]
    mac::listen_for_files();

    eframe::run_native(
        "Refboard",
        options,
        Box::new(|cc| {
            let mut app = app::RefboardApp::new(cc);
            #[cfg(target_os = "macos")]
            {
                let ctx = cc.egui_ctx.clone();
                mac::on_opened(move || ctx.request_repaint());
                files.extend(mac::take_opened());
            }
            if files.is_empty() {
                app.play_launch();
            }
            app.open_board_files(files);
            Ok(Box::new(app))
        }),
    )
}
mod vision;
