use crate::model::{uid, AppState, Asset, Board};
use crate::mem::{decode_turn, shrink};
use crate::palette::extract_palette_seeded;
use crate::picture;
use crate::pins;
use crate::refb;
use crate::win32;
use eframe::egui::ColorImage;
use image::{DynamicImage, ImageFormat};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

const STATE_FILE: &str = "refboard-state.json";
const TMP_FILE: &str = "refboard-state.tmp.json";
const BAK_FILE: &str = "refboard-state.bak.json";
pub const THUMB_EDGE: u32 = 512;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loaded {
    Fine,
    FromBackup,
    Damaged,
}

pub fn load_state() -> (AppState, Loaded) {
    let (base, _, _) = ensure_dirs();
    load_state_from(&base)
}

fn load_state_from(base: &Path) -> (AppState, Loaded) {
    let mut damaged = false;
    for name in [STATE_FILE, BAK_FILE] {
        let p = base.join(name);
        let text = match fs::read(&p) {
            Ok(b) => String::from_utf8(b).unwrap_or_default(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => String::new(),
        };
        let parsed = serde_json::from_str::<AppState>(&text).ok().filter(|s| !s.boards.is_empty());
        if let Some(mut s) = parsed {
            if !s.boards.iter().any(|b| b.id == s.active_board_id) {
                s.active_board_id = s.boards[0].id.clone();
            }
            s.follow_theme();
            return (s, if name == BAK_FILE { Loaded::FromBackup } else { Loaded::Fine });
        }
        damaged = true;
        let kept = base.join(format!("{}.damaged-{}.json", name.trim_end_matches(".json"), crate::model::now_ms()));
        let _ = fs::rename(&p, kept);
    }
    (crate::model::default_state(), if damaged { Loaded::Damaged } else { Loaded::Fine })
}

static WRITTEN: Mutex<u64> = Mutex::new(0);
static TICKETS: AtomicU64 = AtomicU64::new(0);
static PICTURES: AtomicUsize = AtomicUsize::new(0);

pub fn save_ticket() -> u64 {
    TICKETS.fetch_add(1, Ordering::SeqCst) + 1
}

pub fn save_state(state: &AppState, ticket: u64) -> Result<(), String> {
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    if ticket > *written {
        write_state(state)?;
        *written = ticket;
    }
    Ok(())
}

pub fn save_last(state: &AppState) -> Result<(), String> {
    save_state(state, u64::MAX)
}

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
    fs::File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(json.as_bytes())?;
            f.sync_all()
        })
        .map_err(|e| format!("The boards could not be written ({e})"))?;
    if main.exists() {
        let _ = fs::copy(&main, &bak);
    }
    // never truncate the last good copy if replacement fails
    fs::rename(&tmp, &main).map_err(|e| format!("The boards could not be written ({e})"))?;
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

fn import_first<T>(
    mut urls: Vec<String>,
    spare: Option<Vec<u8>>,
    cancel: &AtomicBool,
    keep: impl Fn(&str, &str, Vec<u8>, &str) -> Result<T, String>,
) -> Result<T, String> {
    if let [url] = &urls[..] {
        if pins::is_pin(url) {
            let page = fetch_page(url)?;
            let picture = pins::picture_on(&page).ok_or("This pin has no picture to add")?;
            urls = pins::sizes(&picture, &page);
        }
    }
    let last = if spare.is_some() { urls.pop() } else { None };
    let mut res = Err("No picture address".to_string());
    for url in &urls {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        res = fetch_image(url, cancel).and_then(|(name, ext, bytes)| keep(&name, &ext, bytes, url));
        if res.is_ok() {
            return res;
        }
    }
    let (Some(url), Some(bytes)) = (last, spare) else { return res };
    let ext = image::guess_format(&bytes).ok().and_then(|f| f.extensions_str().first()).unwrap_or(&"png");
    keep(&name_in(&url), ext, bytes, &url)
}

fn get(url: &str) -> Result<ureq::Response, String> {
    ureq::get(url).timeout(std::time::Duration::from_secs(20)).call().map_err(|e| format!("Network error: {e}"))
}

fn fetch_page(url: &str) -> Result<String, String> {
    const MOST: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    get(url)?.into_reader().take(MOST).read_to_end(&mut bytes).map_err(|e| format!("Read error: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn name_in(url: &str) -> String {
    url.split(['?', '#']).next().and_then(|p| p.rsplit('/').next()).filter(|n| !n.is_empty()).unwrap_or("web-image").to_string()
}

fn fetch_image(url: &str, cancel: &AtomicBool) -> Result<(String, String, Vec<u8>), String> {
    const MOST: usize = 40 * 1024 * 1024;
    let resp = get(url)?;
    let ct = resp.content_type().to_string();
    if !ct.is_empty() && !ct.starts_with("image/") && !ct.contains("octet-stream") {
        return Err(format!("Not an image URL ({ct})."));
    }
    let (mut bytes, mut part, mut from) = (Vec::new(), vec![0; 64 * 1024], resp.into_reader());
    while !cancel.load(Ordering::Relaxed) {
        match from.read(&mut part).map_err(|e| format!("Read error: {e}"))? {
            0 => break,
            n => bytes.extend_from_slice(&part[..n]),
        }
        if bytes.len() > MOST {
            return Err("The image is larger than 40 MB".into());
        }
    }
    let name = name_in(url);
    let ext = ext_from_name(&name, Some(&ct));
    Ok((name, ext, bytes))
}

// only remove files created for a result the board never accepted
pub fn discard_uncommitted(asset: &Asset) {
    if !asset.id.starts_with("ast_") {
        return;
    }
    let (_, originals, thumbs) = ensure_dirs();
    for (base, name) in [(originals, &asset.file_name), (thumbs, &asset.thumb_name)] {
        let Some(file) = name.as_deref().map(Path::new) else { continue };
        if file.file_name() == Some(file.as_os_str()) && file.file_stem() == Some(asset.id.as_ref()) {
            let _ = fs::remove_file(base.join(file));
        }
    }
}

fn finish_single(tx: &Sender<WorkerMsg>, res: Result<(Asset, ColorImage), String>, anchor: (f32, f32), batch_id: u64, cancel: &AtomicBool) {
    let cancelled = cancel.load(Ordering::Relaxed);
    let (added, last_err) = match res {
        Ok((asset, image)) if !cancelled => {
            let _ = tx.send(WorkerMsg::ImportedAsset { asset: Box::new(asset), image, anchor, index: 0, total: 1, batch_id });
            (1, String::new())
        }
        Ok((asset, _)) => {
            discard_uncommitted(&asset);
            (0, String::new())
        }
        Err(e) => (0, e),
    };
    let _ = tx.send(WorkerMsg::ImportFinished { batch_id, added, skipped: 1 - added, cancelled, last_err });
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
    StateSaved(u64, Result<(), String>),
    Tagged(String, String),
    Indexed(bool),
    Cut(String, String, String, Result<Box<Asset>, String>),
    TextureLoaded { asset_id: String, tier: u32, image: ColorImage, thumb_name: Option<String> },
    TextureFailed { asset_id: String, tier: u32 },
    PixelsLoaded { asset_id: String, image: Option<image::RgbImage> },
    BoardOpened(Box<refb::Opened>),
    ClipboardSet {
        seq: u32,
    },
    FullImageLoaded {
        asset_id: String,
        image: ColorImage,
    },
    FullImageFailed {
        asset_id: String,
    },
    PaletteExtracted {
        asset_id: String,
        target_palette_id: Option<String>,
        colors: Vec<String>,
    },
    ImportProgress {
        batch_id: u64,
        done: usize,
    },
    ImportedAsset {
        asset: Box<Asset>,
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

pub enum TexJob {
    Texture {
        asset_id: String,
        file_name: Option<String>,
        thumb_name: Option<String>,
        tier: u32,
    },
    Pixels {
        asset_id: String,
        file_name: Option<String>,
    },
}

const TEX_THREADS: usize = 2;

pub enum WorkerCmd {
    Index(Vec<Asset>),
    Cut(String, String, Box<Asset>),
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
        urls: Vec<String>,
        spare: Option<Vec<u8>>,
        note: String,
        anchor: (f32, f32),
        batch_id: u64,
        cancel: Arc<AtomicBool>,
    },
    ImportBytes {
        name: String,
        ext: String,
        bytes: Vec<u8>,
        anchor: (f32, f32),
        batch_id: u64,
        cancel: Arc<AtomicBool>,
    },
    SaveState(Box<AppState>, u64),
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

        let (pic_tx, pic_rx) = mpsc::channel::<(picture::Job, picture::To)>();
        let (tx, repaint) = (msg_tx.clone(), ctx.clone());
        thread::spawn(move || {
            let (_, assets_dir, _) = ensure_dirs();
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
                    WorkerCmd::Index(batch) => {
                        let fallback = ctx.clone();
                        let (tx, ctx, dir, thumbs) = (msg_tx.clone(), ctx.clone(), assets_dir.clone(), thumbs_dir.clone());
                        if std::thread::Builder::new()
                            .stack_size(8 << 20)
                            .spawn(move || {
                                let net = crate::vision::model(false);
                                let mut ok = net.is_ok();
                                if let Ok(net) = net {
                                    for a in batch {
                                        let img = {
                                            let _lock = decode_turn();
                                            load_asset(&thumbs, a.thumb_name.as_deref())
                                                .or_else(|| load_asset(&dir, a.file_name.as_deref()))
                                        };
                                        let tags = img.and_then(|im| crate::vision::labels(&net, &im).ok());
                                        ok &= tags.is_some();
                                        if tx.send(WorkerMsg::Tagged(a.id, tags.unwrap_or_default())).is_err() {
                                            return;
                                        }
                                        ctx.request_repaint();
                                    }
                                }
                                let _ = tx.send(WorkerMsg::Indexed(ok));
                                ctx.request_repaint();
                            })
                            .is_err()
                        {
                            let _ = msg_tx.send(WorkerMsg::Indexed(false));
                            fallback.request_repaint();
                        }
                    }
                    WorkerCmd::Cut(board, item, asset) => {
                        let fallback=(board.clone(),item.clone(),asset.id.clone());
                        let (tx, repaint, dir) = (msg_tx.clone(),ctx.clone(),assets_dir.clone());
                        if thread::Builder::new().name("cutout".into()).spawn(move || {
                            let old=asset.id.clone();
                            let result=make_cutout(&dir,*asset).map(Box::new);
                            let _=tx.send(WorkerMsg::Cut(board,item,old,result));
                            repaint.request_repaint();
                        }).is_err() {
                            let _=msg_tx.send(WorkerMsg::Cut(fallback.0,fallback.1,fallback.2,Err("Cannot start the image worker. Try again.".into())));
                            ctx.request_repaint();
                        }
                    }
                    WorkerCmd::SaveState(st, ticket) => {
                        let _ = msg_tx.send(WorkerMsg::StateSaved(ticket, save_state(&st, ticket)));
                        ctx.request_repaint();
                    }
                    WorkerCmd::ExportBoard { board, assets, path } => {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("board").to_string();
                        let (msg, is_error) = match refb::export(&board, &assets, &assets_dir, &path) {
                            Ok(0) => (format!("Saved a copy: {name}"), false),
                            Ok(n) => (format!("Saved a copy: {name}, but {n} image file(s) were missing on disk"), true),
                            Err(e) => (format!("Could not save the copy: {e}"), true),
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
                        let _turn = decode_turn();
                        let _ = msg_tx.send(match load_asset(&assets_dir, file_name.as_deref()) {
                            Some(img) => WorkerMsg::FullImageLoaded { asset_id, image: shrink(&img, 2048) },
                            None => WorkerMsg::FullImageFailed { asset_id },
                        });
                        ctx.request_repaint();
                    }
                    WorkerCmd::ExtractPalette {
                        asset_id,
                        file_name,
                        target_palette_id,
                        seed,
                    } => {
                        let _turn = decode_turn();
                        let _ = msg_tx.send(match load_asset(&assets_dir, file_name.as_deref()) {
                            Some(img) => WorkerMsg::PaletteExtracted {
                                asset_id,
                                target_palette_id,
                                colors: extract_palette_seeded(&img, 5, seed),
                            },
                            None => WorkerMsg::Toast { msg: "No colors: the image file is missing or unreadable".into(), is_error: true },
                        });
                        ctx.request_repaint();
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
                            let _ = msg_tx.send(WorkerMsg::ImportProgress { batch_id, done: idx });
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
                                                asset: Box::new(asset),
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
                            let _ = msg_tx.send(WorkerMsg::ImportProgress { batch_id, done: idx + 1 });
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
                    WorkerCmd::ImportUrl { urls, spare, note, anchor, batch_id, cancel } => {
                        let (tx, ctx, assets, thumbs) = (msg_tx.clone(), ctx.clone(), assets_dir.clone(), thumbs_dir.clone());
                        thread::spawn(move || {
                            let res = import_first(urls, spare, &cancel, |name, ext, bytes, url| {
                                ingest_bytes_inner(&assets, &thumbs, name, ext, bytes, url, &note)
                            });
                            finish_single(&tx, res, anchor, batch_id, &cancel);
                            ctx.request_repaint();
                        });
                    }
                    WorkerCmd::ImportBytes { name, ext, bytes, anchor, batch_id, cancel } => {
                        let res = ingest_bytes_inner(&assets_dir, &thumbs_dir, &name, &ext, bytes, "", "");
                        finish_single(&msg_tx, res, anchor, batch_id, &cancel);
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
    let done = match job {
        picture::Job::Pages(pages) => picture::save_pages(pages, assets_dir, path),
        _ => picture::render(job, assets_dir).and_then(|(img, missing)| picture::save(&img, path).map(|_| missing)),
    };
    let (msg, is_error) = match done {
        Ok(0) => (format!("Saved {name}"), false),
        Ok(n) => (format!("Saved {name}, but {n} image file(s) were missing or unreadable"), true),
        Err(e) => (format!("Could not save the picture: {e}"), true),
    };
    WorkerMsg::Toast { msg, is_error }
}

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

fn make_cutout(dir:&Path, mut asset:Asset)->Result<Asset,String>{
    use std::process::{Command, Stdio};
    let source=asset.file_name.as_deref().and_then(|f|Path::new(f).file_name()).ok_or("The original file is missing.")?;
    let file=fs::File::open(dir.join(source)).map_err(|_|"Cannot open the original image.")?;
    let mut command=Command::new(std::env::current_exe().map_err(|e|e.to_string())?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let child=command.arg("--refboard-matte").stdin(Stdio::from(file)).output().map_err(|e|e.to_string())?;
    if !child.status.success() || !child.stdout.starts_with(b"\x89PNG\r\n\x1a\n") {
        let reason=String::from_utf8_lossy(&child.stderr);
        return Err(if reason.starts_with("No clear subject") {reason.trim().to_owned()} else {"Image processing failed. Try a smaller image.".into()});
    }
    asset.id=uid("ast");
    asset.name.push_str(" cutout");
    let name=format!("{}.png",asset.id);
    fs::write(dir.join(&name),&child.stdout).map_err(|e|format!("Cannot save the cutout. {e}"))?;
    asset.file_name=Some(name);
    asset.size=child.stdout.len() as u64;
    asset.created_at=crate::model::now_ms();
    asset.thumb_name=None;
    asset.palette.clear();
    Ok(asset)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_address_that_works_is_taken_then_the_spare() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", server.local_addr().unwrap());
        thread::spawn(move || {
            for mut s in server.incoming().flatten() {
                let mut asked = [0; 1024];
                let n = s.read(&mut asked).unwrap_or(0);
                let (code, kind) = if asked[..n].starts_with(b"GET /missing") { ("403 Forbidden", "text/xml") } else { ("200 OK", "image/png") };
                let body = if asked[..n].starts_with(b"GET /broken") { "bad" } else { "good" };
                let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let run = |paths: &[&str], spare: Option<&[u8]>| {
            let urls = paths.iter().map(|p| format!("{site}/{p}")).collect();
            import_first(urls, spare.map(<[u8]>::to_vec), &AtomicBool::new(false), |name, _, bytes, _| {
                if bytes == b"bad" { Err("Decode failed".to_string()) } else { Ok((name.to_string(), bytes)) }
            })
        };
        let good = |name: &str| Ok((name.to_string(), b"good".to_vec()));
        assert_eq!(run(&["missing.png", "broken.png", "b.png", "c.png"], None), good("b.png"));
        assert_eq!(run(&["a.png", "b.png"], Some(b"spare")), good("a.png"));
        assert_eq!(run(&["missing.png", "b.png"], Some(b"spare")), Ok(("b.png".into(), b"spare".to_vec())));
        assert!(run(&["missing.png"], None).is_err());
    }

    #[test]
    fn a_damaged_file_is_kept_and_the_backup_opens() {
        let dir = std::env::temp_dir().join(uid("refboard-load"));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(load_state_from(&dir).1, Loaded::Fine);
        fs::write(dir.join(BAK_FILE), serde_json::to_string(&crate::model::default_state()).unwrap()).unwrap();
        fs::write(dir.join(STATE_FILE), "{\"boards\": [tru").unwrap();
        assert_eq!(load_state_from(&dir).1, Loaded::FromBackup);
        assert!(!dir.join(STATE_FILE).exists());
        let kept = fs::read_dir(&dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().contains("damaged")).unwrap();
        assert_eq!(fs::read_to_string(kept.path()).unwrap(), "{\"boards\": [tru");
        fs::write(dir.join(BAK_FILE), "nope").unwrap();
        assert_eq!(load_state_from(&dir).1, Loaded::Damaged);
        let _ = fs::remove_dir_all(&dir);
    }
}
