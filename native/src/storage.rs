use crate::model::{uid, AppState, Asset};
use crate::palette::extract_palette;
use eframe::egui::ColorImage;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

const STATE_FILE: &str = "refboard-state.json";
const TMP_FILE: &str = "refboard-state.tmp.json";
const BAK_FILE: &str = "refboard-state.bak.json";

/// Shared data directory matching Tauri v2's `app_data_dir()` (`com.refboard.desktop`)
/// so all existing boards, images, and thumbnails load seamlessly!
pub fn data_root() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("com.refboard.desktop");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("com.refboard.desktop");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("com.refboard.desktop");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("com.refboard.desktop");
    }
    PathBuf::from("refboard-data")
}

pub fn ensure_dirs() -> (PathBuf, PathBuf, PathBuf) {
    let base = data_root();
    let assets = base.join("assets");
    let thumbs = base.join("thumbs");
    let _ = fs::create_dir_all(&assets);
    let _ = fs::create_dir_all(&thumbs);
    (base, assets, thumbs)
}

pub fn load_state() -> (AppState, bool) {
    let (base, _, _) = ensure_dirs();
    for (idx, name) in [STATE_FILE, BAK_FILE].iter().enumerate() {
        let p = base.join(name);
        if let Ok(text) = fs::read_to_string(&p) {
            if !text.trim().is_empty() {
                if let Ok(mut parsed) = serde_json::from_str::<AppState>(&text) {
                    if !parsed.boards.is_empty() {
                        if !parsed.boards.iter().any(|b| b.id == parsed.active_board_id) {
                            parsed.active_board_id = parsed.boards[0].id.clone();
                        }
                        return (parsed, idx == 1);
                    }
                }
            }
        }
    }
    (crate::model::default_state(), false)
}

pub fn save_state(state: &AppState) -> Result<(), String> {
    let (base, _, _) = ensure_dirs();
    let json = serde_json::to_string(state).map_err(|e| format!("Serialize error: {e}"))?;
    if json.len() < 10 {
        return Err("Refusing to write empty state.".into());
    }
    let tmp = base.join(TMP_FILE);
    let main = base.join(STATE_FILE);
    let bak = base.join(BAK_FILE);
    fs::write(&tmp, &json).map_err(|e| format!("Temp write failed: {e}"))?;
    if main.exists() {
        let _ = fs::copy(&main, &bak);
    }
    fs::rename(&tmp, &main).or_else(|_| {
        fs::write(&main, &json).map_err(|e| format!("State write failed: {e}"))
    })?;
    Ok(())
}

pub fn clear_thumb_cache() -> usize {
    let (_, _, thumbs) = ensure_dirs();
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(&thumbs) {
        for e in entries.flatten() {
            if fs::remove_file(e.path()).is_ok() {
                count += 1;
            }
        }
    }
    count
}

fn ext_from_name(name: &str, mime: Option<&str>) -> String {
    if let Some(ext) = Path::new(name).extension().and_then(|s| s.to_str()) {
        let lower = ext.to_lowercase();
        if !lower.is_empty() && lower.len() <= 5 {
            return if lower == "jpeg" { "jpg".into() } else { lower };
        }
    }
    if let Some(m) = mime {
        let ml = m.to_lowercase();
        if ml.contains("png") {
            return "png".into();
        }
        if ml.contains("webp") {
            return "webp".into();
        }
        if ml.contains("gif") {
            return "gif".into();
        }
        if ml.contains("bmp") {
            return "bmp".into();
        }
    }
    "jpg".into()
}

fn make_thumbnail_from_image(
    img: &DynamicImage,
    ext: &str,
    max_edge: u32,
) -> (Option<(String, Vec<u8>)>, ColorImage) {
    let (w, h) = (img.width(), img.height());
    let (tw, th, resized) = if w.max(h) > max_edge {
        let scale = max_edge as f32 / (w.max(h) as f32);
        let tw = ((w as f32 * scale).round() as u32).max(16);
        let th = ((h as f32 * scale).round() as u32).max(16);
        (tw, th, Some(img.resize_exact(tw, th, FilterType::Triangle)))
    } else {
        (w.max(1), h.max(1), None)
    };

    let target = resized.as_ref().unwrap_or(img);
    let rgba = target.to_rgba8();
    let has_transparency = (ext == "png" || ext == "webp")
        && img.color().has_alpha()
        && rgba.pixels().any(|p| p[3] < 255);

    let thumb_bytes = if resized.is_some() {
        let mut out = Cursor::new(Vec::new());
        if has_transparency {
            target.write_to(&mut out, ImageFormat::Png).ok().map(|_| ("png".into(), out.into_inner()))
        } else {
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78);
            enc.encode_image(&target.to_rgb8()).ok().map(|_| ("jpg".into(), out.into_inner()))
        }
    } else {
        None
    };

    let color_image = ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], rgba.as_raw());
    (thumb_bytes, color_image)
}

fn image_to_color_image(img: &DynamicImage, max_edge: u32) -> ColorImage {
    let (w, h) = (img.width(), img.height());
    let owned;
    let target = if w.max(h) > max_edge {
        let scale = max_edge as f32 / (w.max(h) as f32);
        let tw = ((w as f32 * scale).round() as u32).max(16);
        let th = ((h as f32 * scale).round() as u32).max(16);
        owned = img.resize_exact(tw, th, FilterType::Triangle);
        &owned
    } else {
        img
    };
    let rgba = target.to_rgba8();
    ColorImage::from_rgba_unmultiplied(
        [target.width() as usize, target.height() as usize],
        rgba.as_raw(),
    )
}

#[derive(Debug)]
pub enum WorkerMsg {
    ThumbLoaded {
        asset_id: String,
        image: ColorImage,
        thumb_name: Option<String>,
    },
    ThumbFailed {
        asset_id: String,
    },
    FullImageLoaded {
        asset_id: String,
        image: ColorImage,
    },
    PaletteExtracted {
        asset_id: String,
        item_id: Option<String>,
        colors: Vec<String>,
    },
    ImportProgress {
        done: usize,
        total: usize,
    },
    ImportedAsset {
        asset: Asset,
        image: ColorImage,
        anchor: (f32, f32),
        index: usize,
        total: usize,
        batch_id: u64,
    },
    ImportFinished {
        batch_id: u64,
        added: usize,
        skipped: usize,
        cancelled: bool,
        last_err: String,
    },
    Toast {
        msg: String,
        is_error: bool,
    },
}

pub enum WorkerCmd {
    LoadThumb {
        asset_id: String,
        file_name: Option<String>,
        thumb_name: Option<String>,
    },
    LoadFull {
        asset_id: String,
        file_name: Option<String>,
    },
    ExtractPalette {
        asset_id: String,
        file_name: Option<String>,
        item_id: Option<String>,
    },
    ImportPaths {
        paths: Vec<PathBuf>,
        anchor: (f32, f32),
        batch_id: u64,
        cancel: Arc<AtomicBool>,
    },
    ImportUrl {
        url: String,
        note: String,
        anchor: (f32, f32),
        batch_id: u64,
    },
    ImportBytes {
        name: String,
        ext: String,
        bytes: Vec<u8>,
        anchor: (f32, f32),
        batch_id: u64,
    },
    SaveState(AppState),
}

pub struct BgWorker {
    pub tx: Sender<WorkerCmd>,
    pub rx: Receiver<WorkerMsg>,
}

impl BgWorker {
    pub fn spawn(ctx: eframe::egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (msg_tx, msg_rx) = mpsc::channel::<WorkerMsg>();

        thread::spawn(move || {
            let (_, assets_dir, thumbs_dir) = ensure_dirs();
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    WorkerCmd::SaveState(st) => {
                        if let Err(e) = save_state(&st) {
                            let _ = msg_tx.send(WorkerMsg::Toast {
                                msg: format!("Save failed: {e}"),
                                is_error: true,
                            });
                            ctx.request_repaint();
                        }
                    }
                    WorkerCmd::LoadThumb {
                        asset_id,
                        file_name,
                        thumb_name,
                    } => {
                        let mut loaded = None;
                        let mut created_thumb_name = None;

                        if let Some(ref tn) = thumb_name {
                            if let Some(clean) = Path::new(tn).file_name() {
                                if let Ok(bytes) = fs::read(thumbs_dir.join(clean)) {
                                    if let Ok(img) = image::load_from_memory(&bytes) {
                                        loaded = Some(image_to_color_image(&img, 512));
                                    }
                                }
                            }
                        }

                        if loaded.is_none() {
                            if let Some(ref fn_str) = file_name {
                                if let Some(clean) = Path::new(fn_str).file_name() {
                                    if let Ok(bytes) = fs::read(assets_dir.join(clean)) {
                                        let ext = ext_from_name(fn_str, None);
                                        if let Ok(img) = image::load_from_memory(&bytes) {
                                            drop(bytes);
                                            let (tb, ci) = make_thumbnail_from_image(&img, &ext, 512);
                                            if let Some((t_ext, t_bytes)) = tb {
                                                let tn = format!("{asset_id}.{t_ext}");
                                                if fs::write(thumbs_dir.join(&tn), t_bytes).is_ok() {
                                                    created_thumb_name = Some(tn);
                                                }
                                            }
                                            loaded = Some(ci);
                                        }
                                    }
                                }
                            }
                        }

                        match loaded {
                            Some(image) => {
                                let _ = msg_tx.send(WorkerMsg::ThumbLoaded {
                                    asset_id,
                                    image,
                                    thumb_name: created_thumb_name,
                                });
                            }
                            None => {
                                let _ = msg_tx.send(WorkerMsg::ThumbFailed { asset_id });
                            }
                        }
                        ctx.request_repaint();
                    }
                    WorkerCmd::LoadFull {
                        asset_id,
                        file_name,
                    } => {
                        if let Some(ref fn_str) = file_name {
                            if let Some(clean) = Path::new(fn_str).file_name() {
                                if let Ok(bytes) = fs::read(assets_dir.join(clean)) {
                                    if let Ok(img) = image::load_from_memory(&bytes) {
                                        drop(bytes);
                                        // Cap lightbox GPU upload to 2048px so VRAM stays lean on huge 8K photos
                                        let image = image_to_color_image(&img, 2048);
                                        let _ = msg_tx.send(WorkerMsg::FullImageLoaded {
                                            asset_id,
                                            image,
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                    }
                    WorkerCmd::ExtractPalette {
                        asset_id,
                        file_name,
                        item_id,
                    } => {
                        if let Some(ref fn_str) = file_name {
                            if let Some(clean) = Path::new(fn_str).file_name() {
                                if let Ok(bytes) = fs::read(assets_dir.join(clean)) {
                                    if let Ok(img) = image::load_from_memory(&bytes) {
                                        drop(bytes);
                                        let colors = extract_palette(&img, 5);
                                        let _ = msg_tx.send(WorkerMsg::PaletteExtracted {
                                            asset_id,
                                            item_id,
                                            colors,
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                    }
                    WorkerCmd::ImportPaths {
                        paths,
                        anchor,
                        batch_id,
                        cancel,
                    } => {
                        let total = paths.len();
                        let mut added = 0usize;
                        let mut skipped = 0usize;
                        let mut last_err = String::new();
                        let mut cancelled = false;

                        for (idx, path) in paths.into_iter().enumerate() {
                            if cancel.load(Ordering::Relaxed) {
                                cancelled = true;
                                break;
                            }
                            let _ = msg_tx.send(WorkerMsg::ImportProgress { done: idx, total });
                            ctx.request_repaint();

                            if !path.is_file() {
                                skipped += 1;
                                last_err = "Not a file.".into();
                                continue;
                            }
                            let raw_name = path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Reference")
                                .to_string();
                            let ext = ext_from_name(&raw_name, None);
                            if !matches!(ext.as_str(), "png" | "jpg" | "webp" | "gif" | "bmp") {
                                skipped += 1;
                                last_err = format!("Unsupported format: .{ext}");
                                continue;
                            }
                            match fs::read(&path) {
                                Ok(bytes) if !bytes.is_empty() => {
                                    match ingest_bytes_inner(
                                        &assets_dir,
                                        &thumbs_dir,
                                        &raw_name,
                                        &ext,
                                        bytes,
                                        "",
                                        "",
                                    ) {
                                        Ok((asset, image)) => {
                                            added += 1;
                                            let _ = msg_tx.send(WorkerMsg::ImportedAsset {
                                                asset,
                                                image,
                                                anchor,
                                                index: added - 1,
                                                total,
                                                batch_id,
                                            });
                                        }
                                        Err(e) => {
                                            skipped += 1;
                                            last_err = e;
                                        }
                                    }
                                }
                                Ok(_) => {
                                    skipped += 1;
                                    last_err = "File is empty.".into();
                                }
                                Err(e) => {
                                    skipped += 1;
                                    last_err = e.to_string();
                                }
                            }
                            let _ = msg_tx.send(WorkerMsg::ImportProgress {
                                done: idx + 1,
                                total,
                            });
                            ctx.request_repaint();
                        }

                        let _ = msg_tx.send(WorkerMsg::ImportFinished {
                            batch_id,
                            added,
                            skipped,
                            cancelled,
                            last_err,
                        });
                        ctx.request_repaint();
                    }
                    WorkerCmd::ImportUrl {
                        url,
                        note,
                        anchor,
                        batch_id,
                    } => {
                        let _ = msg_tx.send(WorkerMsg::ImportProgress { done: 0, total: 1 });
                        ctx.request_repaint();
                        let res = ureq::get(&url)
                            .timeout(std::time::Duration::from_secs(20))
                            .call()
                            .map_err(|e| format!("Network error: {e}"))
                            .and_then(|resp| {
                                let ct = resp.content_type().to_string();
                                if !ct.is_empty()
                                    && !ct.starts_with("image/")
                                    && !ct.contains("octet-stream")
                                {
                                    return Err(format!("Not an image URL ({ct})."));
                                }
                                let mut bytes = Vec::new();
                                resp.into_reader()
                                    .take(40 * 1024 * 1024)
                                    .read_to_end(&mut bytes)
                                    .map_err(|e| format!("Read error: {e}"))?;
                                let name = url
                                    .split('?')
                                    .next()
                                    .unwrap_or("web-image")
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or("web-image")
                                    .to_string();
                                let ext = ext_from_name(&name, Some(&ct));
                                ingest_bytes_inner(
                                    &assets_dir,
                                    &thumbs_dir,
                                    &name,
                                    &ext,
                                    bytes,
                                    &url,
                                    &note,
                                )
                            });
                        match res {
                            Ok((asset, image)) => {
                                let _ = msg_tx.send(WorkerMsg::ImportedAsset {
                                    asset,
                                    image,
                                    anchor,
                                    index: 0,
                                    total: 1,
                                    batch_id,
                                });
                                let _ = msg_tx.send(WorkerMsg::ImportFinished {
                                    batch_id,
                                    added: 1,
                                    skipped: 0,
                                    cancelled: false,
                                    last_err: String::new(),
                                });
                            }
                            Err(e) => {
                                let _ = msg_tx.send(WorkerMsg::ImportFinished {
                                    batch_id,
                                    added: 0,
                                    skipped: 1,
                                    cancelled: false,
                                    last_err: e,
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                    WorkerCmd::ImportBytes {
                        name,
                        ext,
                        bytes,
                        anchor,
                        batch_id,
                    } => {
                        match ingest_bytes_inner(
                            &assets_dir,
                            &thumbs_dir,
                            &name,
                            &ext,
                            bytes,
                            "",
                            "",
                        ) {
                            Ok((asset, image)) => {
                                let _ = msg_tx.send(WorkerMsg::ImportedAsset {
                                    asset,
                                    image,
                                    anchor,
                                    index: 0,
                                    total: 1,
                                    batch_id,
                                });
                                let _ = msg_tx.send(WorkerMsg::ImportFinished {
                                    batch_id,
                                    added: 1,
                                    skipped: 0,
                                    cancelled: false,
                                    last_err: String::new(),
                                });
                            }
                            Err(e) => {
                                let _ = msg_tx.send(WorkerMsg::ImportFinished {
                                    batch_id,
                                    added: 0,
                                    skipped: 1,
                                    cancelled: false,
                                    last_err: e,
                                });
                            }
                        }
                        ctx.request_repaint();
                    }
                }
            }
        });

        Self {
            tx: cmd_tx,
            rx: msg_rx,
        }
    }
}

fn ingest_bytes_inner(
    assets_dir: &Path,
    thumbs_dir: &Path,
    raw_name: &str,
    ext: &str,
    bytes: Vec<u8>,
    source_url: &str,
    description: &str,
) -> Result<(Asset, ColorImage), String> {
    let size = bytes.len() as u64;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("Decode failed: {e}"))?;
    let (width, height) = (img.width(), img.height());

    let asset_id = uid("ast");
    let file_name = format!("{asset_id}.{ext}");
    fs::write(assets_dir.join(&file_name), &bytes).map_err(|e| format!("Write failed: {e}"))?;
    drop(bytes);

    let (tb, color_image) = make_thumbnail_from_image(&img, ext, 512);
    let mut thumb_name = None;
    if let Some((t_ext, t_bytes)) = tb {
        let tn = format!("{asset_id}.{t_ext}");
        if fs::write(thumbs_dir.join(&tn), t_bytes).is_ok() {
            thumb_name = Some(tn);
        }
    }

    let clean_title = Path::new(raw_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Reference")
        .to_string();

    Ok((
        Asset {
            id: asset_id,
            r#type: "image".into(),
            name: clean_title,
            file_name: Some(file_name),
            thumb_name,
            width,
            height,
            size,
            source_url: source_url.into(),
            description: description.into(),
            tags: Vec::new(),
            palette: Vec::new(),
            collection_id: None,
            created_at: crate::model::now_ms(),
        },
        color_image,
    ))
}
