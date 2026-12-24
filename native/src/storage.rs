use crate::model::{uid, AppState, Asset, Board};
use crate::mem::{decode_turn, shrink};
use crate::palette::extract_palette_seeded;
use crate::picture;
use crate::refb;
use crate::win32;
use eframe::egui::ColorImage;
use image::{DynamicImage, ImageFormat};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

const STATE_FILE: &str = "refboard-state.json";
const TMP_FILE: &str = "refboard-state.tmp.json";
const BAK_FILE: &str = "refboard-state.bak.json";
pub const THUMB_EDGE: u32 = 512;

/// Shared data directory matching Tauri v2's `app_data_dir()` (`com.refboard.desktop`)
/// so all existing boards, images, and thumbnails load seamlessly!
///
/// Two overrides keep a copy of the app fully separate from that library:
/// `REFBOARD_DATA_DIR`, or a `portable.txt` next to the executable (data then lives in
/// `refboard-data` beside it).
pub fn data_root() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(resolve_data_root).clone()
}

#[cfg(test)]
fn resolve_data_root() -> PathBuf {
    std::env::temp_dir().join(format!("refboard-test-{}", std::process::id()))
}

#[cfg(not(test))]
fn resolve_data_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("REFBOARD_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        if dir.join("portable.txt").is_file() {
            return dir.join("refboard-data");
        }
    }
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

/// Set once the closing save has been written.
static CLOSED: Mutex<bool> = Mutex::new(false);
/// Pictures on their way to a file.
static PICTURES: AtomicUsize = AtomicUsize::new(0);

pub fn save_state(state: &AppState) -> Result<(), String> {
    let closed = CLOSED.lock().unwrap_or_else(|e| e.into_inner());
    // A save that was still queued when the app closed is older than the closing one.
    if *closed { Ok(()) } else { write_state(state) }
}

/// The save on closing. Nothing overwrites it afterwards.
pub fn save_last(state: &AppState) -> Result<(), String> {
    let mut closed = CLOSED.lock().unwrap_or_else(|e| e.into_inner());
    write_state(state)?;
    *closed = true;
    Ok(())
}

/// Give a picture that is being saved the time to finish.
pub fn finish_pictures(limit: std::time::Duration) {
    let end = std::time::Instant::now() + limit;
    while PICTURES.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < end {
        thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn write_state(state: &AppState) -> Result<(), String> {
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
    let small = shrink(img, max_edge);
    let [tw, th] = small.size;
    if img.width().max(img.height()) <= max_edge {
        return (None, small);
    }
    let has_transparency = (ext == "png" || ext == "webp") && small.pixels.iter().any(|p| p.a() < 255);
    let mut out = Cursor::new(Vec::new());
    let ok = if has_transparency {
        let raw = small.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
        image::RgbaImage::from_raw(tw as u32, th as u32, raw)
            .is_some_and(|i| i.write_to(&mut out, ImageFormat::Png).is_ok())
    } else {
        let raw = small.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
        image::RgbImage::from_raw(tw as u32, th as u32, raw).is_some_and(|i| {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78).encode_image(&i).is_ok()
        })
    };
    let ext = if has_transparency { "png" } else { "jpg" };
    (ok.then(|| (ext.into(), out.into_inner())), small)
}

#[derive(Debug)]
pub enum WorkerMsg {
    TextureLoaded {
        asset_id: String,
        tier: u32,
        image: ColorImage,
        thumb_name: Option<String>,
    },
    TextureFailed {
        asset_id: String,
        tier: u32,
    },
    PixelsLoaded {
        asset_id: String,
        image: Option<image::RgbImage>,
    },
    BoardOpened(Box<refb::Opened>),
    /// Our picture is on the clipboard, which now has this number.
    ClipboardSet {
        seq: u32,
    },
    FullImageLoaded {
        asset_id: String,
        image: ColorImage,
    },
    PaletteExtracted {
        asset_id: String,
        target_palette_id: Option<String>,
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

/// Work for the texture pool. Kept apart from [`WorkerCmd`] so imports, saves and board exports
/// never stall what is on screen.
pub enum TexJob {
    Texture {
        asset_id: String,
        file_name: Option<String>,
        thumb_name: Option<String>,
        tier: u32,
    },
    /// Original pixels, for the eyedropper.
    Pixels {
        asset_id: String,
        file_name: Option<String>,
    },
}

const TEX_THREADS: usize = 2;

pub enum WorkerCmd {
    ExportBoard {
        board: Box<Board>,
        assets: Vec<Asset>,
        path: PathBuf,
    },
    OpenBoard {
        path: PathBuf,
    },
    LoadFull {
        asset_id: String,
        file_name: Option<String>,
    },
    ExtractPalette {
        asset_id: String,
        file_name: Option<String>,
        target_palette_id: Option<String>,
        seed: u64,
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
    pub tex_tx: Sender<TexJob>,
    pic_tx: Sender<(picture::Job, picture::To)>,
    pub rx: Receiver<WorkerMsg>,
}

impl BgWorker {
    pub fn picture(&self, job: picture::Job, to: picture::To) {
        let file = matches!(to, picture::To::File(_));
        PICTURES.fetch_add(file as usize, Ordering::SeqCst);
        if self.pic_tx.send((job, to)).is_err() {
            PICTURES.fetch_sub(file as usize, Ordering::SeqCst);
        }
    }

    pub fn spawn(ctx: eframe::egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (msg_tx, msg_rx) = mpsc::channel::<WorkerMsg>();

        let (tex_tx, tex_rx) = mpsc::channel::<TexJob>();
        let tex_rx = Arc::new(Mutex::new(tex_rx));
        for _ in 0..TEX_THREADS {
            let (rx, tx, ctx) = (tex_rx.clone(), msg_tx.clone(), ctx.clone());
            thread::spawn(move || {
                let (_, assets_dir, thumbs_dir) = ensure_dirs();
                loop {
                    let job = match rx.lock() {
                        Ok(r) => r.recv(),
                        Err(_) => break,
                    };
                    let Ok(job) = job else { break };
                    if tx.send(run_tex_job(job, &assets_dir, &thumbs_dir)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        }

        // Drawing a large picture takes seconds, and saves must not wait for it.
        let (pic_tx, pic_rx) = mpsc::channel::<(picture::Job, picture::To)>();
        let (tx, repaint) = (msg_tx.clone(), ctx.clone());
        thread::spawn(move || {
            let (_, assets_dir, _) = ensure_dirs();
            // The clipboard's number after our own last write to it.
            let mut own: Option<u32> = None;
            while let Ok((job, to)) = pic_rx.recv() {
                let msg = match to {
                    picture::To::File(path) => {
                        let m = save_picture(&job, &assets_dir, &path);
                        PICTURES.fetch_sub(1, Ordering::SeqCst);
                        Some(m)
                    }
                    picture::To::Clipboard { was } => copy_picture(&job, &assets_dir, was, &mut own),
                };
                if let Some(m) = msg {
                    let _ = tx.send(m);
                    repaint.request_repaint();
                }
            }
        });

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
                    WorkerCmd::ExportBoard { board, assets, path } => {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("board").to_string();
                        let (msg, is_error) = match refb::export(&board, &assets, &assets_dir, &path) {
                            Ok(0) => (format!("Exported {name}"), false),
                            Ok(n) => (format!("Exported {name}, but {n} image file(s) were missing on disk"), true),
                            Err(e) => (format!("Export failed: {e}"), true),
                        };
                        let _ = msg_tx.send(WorkerMsg::Toast { msg, is_error });
                        ctx.request_repaint();
                    }
                    WorkerCmd::OpenBoard { path } => {
                        let _ = msg_tx.send(match refb::open(&path, &assets_dir) {
                            Ok(o) => WorkerMsg::BoardOpened(Box::new(o)),
                            Err(e) => WorkerMsg::Toast { msg: format!("Could not open board: {e}"), is_error: true },
                        });
                        ctx.request_repaint();
                    }
                    WorkerCmd::LoadFull {
                        asset_id,
                        file_name,
                    } => {
                        if let Some(ref fn_str) = file_name {
                            if let Some(clean) = Path::new(fn_str).file_name() {
                                if let Ok(bytes) = fs::read(assets_dir.join(clean)) {
                                    let _turn = decode_turn();
                                    if let Ok(img) = image::load_from_memory(&bytes) {
                                        drop(bytes);
                                        // Cap lightbox GPU upload to 2048px so VRAM stays lean on huge 8K photos
                                        let image = shrink(&img, 2048);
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
                        target_palette_id,
                        seed,
                    } => {
                        if let Some(ref fn_str) = file_name {
                            if let Some(clean) = Path::new(fn_str).file_name() {
                                if let Ok(bytes) = fs::read(assets_dir.join(clean)) {
                                    let _turn = decode_turn();
                                    if let Ok(img) = image::load_from_memory(&bytes) {
                                        drop(bytes);
                                        let colors = extract_palette_seeded(&img, 5, seed);
                                        let _ = msg_tx.send(WorkerMsg::PaletteExtracted {
                                            asset_id,
                                            target_palette_id,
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
            tex_tx,
            pic_tx,
            rx: msg_rx,
        }
    }
}

fn save_picture(job: &picture::Job, assets_dir: &Path, path: &Path) -> WorkerMsg {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("picture");
    let done = picture::render(job, assets_dir).and_then(|(img, missing)| picture::save(&img, path).map(|_| missing));
    let (msg, is_error) = match done {
        Ok(0) => (format!("Saved {name}"), false),
        Ok(n) => (format!("Saved {name}, but {n} image file(s) were missing or unreadable"), true),
        Err(e) => (format!("Could not save the picture: {e}"), true),
    };
    WorkerMsg::Toast { msg, is_error }
}

/// Put a picture on the clipboard, unless something newer was copied while it was drawn.
fn copy_picture(job: &picture::Job, assets_dir: &Path, was: u32, own: &mut Option<u32>) -> Option<WorkerMsg> {
    let failed = |e: String| Some(WorkerMsg::Toast { msg: format!("Could not copy the picture for other apps: {e}"), is_error: true });
    let img = match picture::render(job, assets_dir) {
        Ok((img, _)) => img,
        Err(e) => return failed(e),
    };
    let mut cb = match arboard::Clipboard::new() {
        Ok(cb) => cb,
        Err(e) => return failed(e.to_string()),
    };
    let now = win32::clipboard_seq();
    if now != was && Some(now) != *own {
        return None;
    }
    let (width, height) = (img.width() as usize, img.height() as usize);
    match cb.set_image(arboard::ImageData { width, height, bytes: img.into_raw().into() }) {
        Ok(()) => {
            let seq = win32::clipboard_seq();
            *own = Some(seq);
            Some(WorkerMsg::ClipboardSet { seq })
        }
        Err(e) => failed(e.to_string()),
    }
}

fn load_asset(assets_dir: &Path, file_name: Option<&str>) -> Option<DynamicImage> {
    let clean = Path::new(file_name?).file_name()?;
    image::load_from_memory(&fs::read(assets_dir.join(clean)).ok()?).ok()
}

fn run_tex_job(job: TexJob, assets_dir: &Path, thumbs_dir: &Path) -> WorkerMsg {
    match job {
        TexJob::Pixels { asset_id, file_name } => WorkerMsg::PixelsLoaded {
            image: {
                let _turn = decode_turn();
                load_asset(assets_dir, file_name.as_deref()).map(|i| i.into_rgb8())
            },
            asset_id,
        },
        TexJob::Texture { asset_id, file_name, thumb_name, tier } => {
            // Up to 512px the cached thumbnail on disk is enough, so originals stay untouched.
            if tier <= THUMB_EDGE {
                let thumb = thumb_name
                    .as_deref()
                    .and_then(|n| Path::new(n).file_name())
                    .and_then(|n| fs::read(thumbs_dir.join(n)).ok())
                    .and_then(|b| image::load_from_memory(&b).ok());
                if let Some(img) = thumb {
                    let image = shrink(&img, tier);
                    return WorkerMsg::TextureLoaded { asset_id, tier, image, thumb_name: None };
                }
            }
            let _turn = decode_turn();
            let Some(img) = load_asset(assets_dir, file_name.as_deref()) else {
                return WorkerMsg::TextureFailed { asset_id, tier };
            };
            let mut created = None;
            let image = if tier <= THUMB_EDGE {
                let ext = ext_from_name(file_name.as_deref().unwrap_or(""), None);
                let (tb, ci) = make_thumbnail_from_image(&img, &ext, THUMB_EDGE);
                if let Some((t_ext, t_bytes)) = tb {
                    let tn = format!("{asset_id}.{t_ext}");
                    if fs::write(thumbs_dir.join(&tn), t_bytes).is_ok() {
                        created = Some(tn);
                    }
                }
                if tier < THUMB_EDGE { shrink(&img, tier) } else { ci }
            } else {
                shrink(&img, tier)
            };
            WorkerMsg::TextureLoaded { asset_id, tier, image, thumb_name: created }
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
    let _turn = decode_turn();
    let img = image::load_from_memory(&bytes).map_err(|e| format!("Decode failed: {e}"))?;
    let (width, height) = (img.width(), img.height());

    let asset_id = uid("ast");
    let file_name = format!("{asset_id}.{ext}");
    fs::write(assets_dir.join(&file_name), &bytes).map_err(|e| format!("Write failed: {e}"))?;
    drop(bytes);

    let (tb, color_image) = make_thumbnail_from_image(&img, ext, THUMB_EDGE);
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
