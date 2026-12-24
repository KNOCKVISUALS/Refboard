use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use image::imageops::FilterType;
use image::ImageFormat;
use serde_json::{json, Value};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, WebviewWindow};

const STATE_FILE: &str = "refboard-state.json";
const TMP_FILE: &str = "refboard-state.tmp.json";
const BAK_FILE: &str = "refboard-state.bak.json";

fn data_dirs(app: &AppHandle) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    let assets = base.join("assets");
    let thumbs = base.join("thumbs");
    fs::create_dir_all(&assets).map_err(|e| format!("Failed to create assets dir: {e}"))?;
    fs::create_dir_all(&thumbs).map_err(|e| format!("Failed to create thumbs dir: {e}"))?;
    Ok((base, assets, thumbs))
}

fn strip_data_url(input: &str) -> &str {
    match input.find(',') {
        Some(idx) => &input[idx + 1..],
        None => input,
    }
}

fn safe_name(name: &str) -> String {
    Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string()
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

fn mime_from_ext(name: &str) -> &'static str {
    match ext_from_name(name, None).as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => "image/jpeg",
    }
}

/// Fast native Rust thumbnail generator (decodes once, uses JPEG for opaque PNGs to cut RAM & disk).
fn make_thumbnail_from_image(
    img: &image::DynamicImage,
    ext: &str,
    max_edge: u32,
) -> Option<(String, Vec<u8>)> {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 || w.max(h) <= max_edge {
        return None;
    }
    let scale = max_edge as f32 / (w.max(h) as f32);
    let tw = ((w as f32 * scale).round() as u32).max(16);
    let th = ((h as f32 * scale).round() as u32).max(16);
    let resized = img.resize_exact(tw, th, FilterType::Triangle);

    let has_transparency = (ext == "png" || ext == "webp")
        && img.color().has_alpha()
        && resized.to_rgba8().pixels().any(|p| p[3] < 255);

    let mut out = Cursor::new(Vec::new());
    if has_transparency {
        resized.write_to(&mut out, ImageFormat::Png).ok()?;
        Some(("png".into(), out.into_inner()))
    } else {
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78);
        encoder.encode_image(&resized.to_rgb8()).ok()?;
        Some(("jpg".into(), out.into_inner()))
    }
}

fn make_thumbnail(bytes: &[u8], ext: &str, max_edge: u32) -> Option<(String, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?;
    make_thumbnail_from_image(&img, ext, max_edge)
}

/// True OS-level window opacity on Windows via Win32 WS_EX_LAYERED + SetLayeredWindowAttributes.
#[cfg(target_os = "windows")]
fn set_native_window_opacity(window: &WebviewWindow, opacity: f64) -> Result<(), String> {
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_LAYERED: isize = 0x0008_0000;
    const LWA_ALPHA: u32 = 0x0000_0002;

    #[link(name = "user32")]
    extern "system" {
        fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
        fn SetLayeredWindowAttributes(
            hwnd: isize,
            cr_key: u32,
            b_alpha: u8,
            dw_flags: u32,
        ) -> i32;
    }

    let raw = window
        .hwnd()
        .map_err(|e| format!("Failed to get window handle: {e}"))?;
    let hwnd = raw.0 as isize;
    let clamped = opacity.clamp(0.15, 1.0);
    let alpha = (clamped * 255.0).round() as u8;

    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if (ex_style & WS_EX_LAYERED) == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_LAYERED);
        }
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn set_native_window_opacity(_window: &WebviewWindow, _opacity: f64) -> Result<(), String> {
    Ok(())
}

fn dispatch_blocking(app: AppHandle, action: String, payload: Value) -> Result<Value, String> {
    let (base, assets_dir, thumbs_dir) = data_dirs(&app)?;

    match action.as_str() {
        "host:info" => Ok(json!({
            "runtime": "Tauri v2 (Rust)",
            "uxpVersion": env!("CARGO_PKG_VERSION"),
            "host": "Desktop",
            "dataPath": base.to_string_lossy(),
            "doc": Value::Null
        })),

        "storage:loadState" => {
            for (idx, name) in [STATE_FILE, BAK_FILE].iter().enumerate() {
                let p = base.join(name);
                if let Ok(text) = fs::read_to_string(&p) {
                    if !text.trim().is_empty() {
                        if let Ok(parsed) = serde_json::from_str::<Value>(&text) {
                            if parsed.get("version").is_some() {
                                return Ok(json!({
                                    "data": parsed,
                                    "recoveredFromBackup": idx == 1
                                }));
                            }
                        }
                    }
                }
            }
            Ok(json!({ "data": Value::Null, "recoveredFromBackup": false }))
        }

        "storage:saveState" => {
            let serialized = payload
                .get("serialized")
                .and_then(|v| v.as_str())
                .ok_or("Missing serialized state")?;
            if serialized.len() < 10 {
                return Err("Refusing to overwrite state with empty payload.".into());
            }
            // Verify JSON before touching disk
            serde_json::from_str::<Value>(serialized)
                .map_err(|e| format!("Invalid state JSON: {e}"))?;

            let tmp_path = base.join(TMP_FILE);
            let main_path = base.join(STATE_FILE);
            let bak_path = base.join(BAK_FILE);

            fs::write(&tmp_path, serialized).map_err(|e| format!("Temp write failed: {e}"))?;
            if main_path.exists() {
                let _ = fs::copy(&main_path, &bak_path);
            }
            fs::rename(&tmp_path, &main_path).or_else(|_| {
                fs::write(&main_path, serialized).map_err(|e| format!("State write failed: {e}"))
            })?;
            Ok(json!(true))
        }

        "storage:saveAsset" => {
            let asset_id = payload
                .get("assetId")
                .and_then(|v| v.as_str())
                .ok_or("Missing assetId")?;
            let ext = ext_from_name(
                &format!(
                    "a.{}",
                    payload.get("ext").and_then(|v| v.as_str()).unwrap_or("jpg")
                ),
                None,
            );
            let b64 = payload
                .get("base64")
                .and_then(|v| v.as_str())
                .ok_or("Missing base64 data")?;
            let bytes = B64
                .decode(strip_data_url(b64).trim())
                .map_err(|e| format!("Invalid base64 image: {e}"))?;

            let file_name = format!("{asset_id}.{ext}");
            let file_path = assets_dir.join(&file_name);
            fs::write(&file_path, &bytes).map_err(|e| format!("Asset write failed: {e}"))?;

            let mut thumb_name: Option<String> = None;
            if let Some(thumb_url) = payload.get("thumbDataUrl").and_then(|v| v.as_str()) {
                if let Ok(tb) = B64.decode(strip_data_url(thumb_url).trim()) {
                    let t_ext = if thumb_url.starts_with("data:image/png") {
                        "png"
                    } else {
                        "jpg"
                    };
                    let tn = format!("{asset_id}.{t_ext}");
                    if fs::write(thumbs_dir.join(&tn), tb).is_ok() {
                        thumb_name = Some(tn);
                    }
                }
            } else if let Some((t_ext, t_bytes)) = make_thumbnail(&bytes, &ext, 560) {
                let tn = format!("{asset_id}.{t_ext}");
                if fs::write(thumbs_dir.join(&tn), t_bytes).is_ok() {
                    thumb_name = Some(tn);
                }
            }

            Ok(json!({
                "fileName": file_name,
                "thumbName": thumb_name,
                "nativePath": file_path.to_string_lossy()
            }))
        }

        "storage:saveThumb" => {
            let asset_id = payload
                .get("assetId")
                .and_then(|v| v.as_str())
                .ok_or("Missing assetId")?;
            let thumb_url = payload
                .get("thumbDataUrl")
                .and_then(|v| v.as_str())
                .ok_or("Missing thumbDataUrl")?;
            let t_ext = if thumb_url.starts_with("data:image/png") {
                "png"
            } else {
                "jpg"
            };
            let thumb_name = format!("{asset_id}.{t_ext}");
            let tb = B64
                .decode(strip_data_url(thumb_url).trim())
                .map_err(|e| format!("Invalid thumb base64: {e}"))?;
            fs::write(thumbs_dir.join(&thumb_name), tb)
                .map_err(|e| format!("Thumb write failed: {e}"))?;
            Ok(json!({ "thumbName": thumb_name }))
        }

        "storage:readAssetDataUrl" => {
            let prefer_thumb = payload
                .get("preferThumb")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if prefer_thumb {
                if let Some(tn) = payload.get("thumbName").and_then(|v| v.as_str()) {
                    let clean = safe_name(tn);
                    if !clean.is_empty() {
                        if let Ok(bytes) = fs::read(thumbs_dir.join(&clean)) {
                            let mime = mime_from_ext(&clean);
                            return Ok(json!({
                                "dataUrl": format!("data:{mime};base64,{}", B64.encode(bytes)),
                                "isThumb": true
                            }));
                        }
                    }
                }
            }
            if let Some(fn_str) = payload.get("fileName").and_then(|v| v.as_str()) {
                let clean = safe_name(fn_str);
                if !clean.is_empty() {
                    if let Ok(bytes) = fs::read(assets_dir.join(&clean)) {
                        let mime = mime_from_ext(&clean);
                        return Ok(json!({
                            "dataUrl": format!("data:{mime};base64,{}", B64.encode(bytes)),
                            "isThumb": false
                        }));
                    }
                }
            }
            Ok(Value::Null)
        }

        "storage:importPath" => {
            let raw_path = payload
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or("Missing path")?;
            let asset_id = payload
                .get("assetId")
                .and_then(|v| v.as_str())
                .ok_or("Missing assetId")?;
            let path = Path::new(raw_path);
            if !path.is_file() {
                return Err("Not a file.".into());
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Reference Image")
                .to_string();
            let ext = ext_from_name(&name, None);
            if !matches!(ext.as_str(), "png" | "jpg" | "webp" | "gif" | "bmp") {
                return Err("Unsupported image format.".into());
            }
            let bytes = fs::read(path).map_err(|e| format!("Could not read file: {e}"))?;
            if bytes.is_empty() {
                return Err("File is empty.".into());
            }
            let size = bytes.len();
            let file_name = format!("{asset_id}.{ext}");
            let file_path = assets_dir.join(&file_name);
            fs::write(&file_path, &bytes).map_err(|e| format!("Asset write failed: {e}"))?;

            // Decode ONCE for both dimensions and thumbnail generation (cuts peak RAM in half)
            let decoded = image::load_from_memory(&bytes).ok();
            drop(bytes);

            let (width, height) = decoded
                .as_ref()
                .map(|im| (im.width(), im.height()))
                .unwrap_or((800, 600));

            let mut thumb_name: Option<String> = None;
            if let Some(img) = decoded.as_ref() {
                if let Some((t_ext, t_bytes)) = make_thumbnail_from_image(img, &ext, 560) {
                    let tn = format!("{asset_id}.{t_ext}");
                    if fs::write(thumbs_dir.join(&tn), t_bytes).is_ok() {
                        thumb_name = Some(tn);
                    }
                }
            }

            Ok(json!({
                "name": name,
                "ext": ext,
                "fileName": file_name,
                "thumbName": thumb_name,
                "width": width,
                "height": height,
                "size": size
            }))
        }

        "storage:deleteAsset" => {
            if let Some(fn_str) = payload.get("fileName").and_then(|v| v.as_str()) {
                let _ = fs::remove_file(assets_dir.join(safe_name(fn_str)));
            }
            if let Some(tn) = payload.get("thumbName").and_then(|v| v.as_str()) {
                let _ = fs::remove_file(thumbs_dir.join(safe_name(tn)));
            }
            Ok(json!(true))
        }

        "storage:clearThumbs" => {
            let mut cleared = 0u64;
            if let Ok(entries) = fs::read_dir(&thumbs_dir) {
                for entry in entries.flatten() {
                    if fs::remove_file(entry.path()).is_ok() {
                        cleared += 1;
                    }
                }
            }
            Ok(json!(cleared))
        }

        "uxp:pickImagePaths" => {
            let files = rfd::FileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                .pick_files();
            let Some(paths) = files else {
                return Ok(json!([]));
            };
            let out: Vec<Value> = paths
                .into_iter()
                .map(|p| json!(p.to_string_lossy().to_string()))
                .collect();
            Ok(Value::Array(out))
        }

        "uxp:pickImages" => {
            let files = rfd::FileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                .pick_files();
            let Some(paths) = files else {
                return Ok(json!([]));
            };
            let mut out = Vec::with_capacity(paths.len());
            for path in paths {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Reference Image")
                    .to_string();
                match fs::read(&path) {
                    Ok(bytes) if !bytes.is_empty() => {
                        let ext = ext_from_name(&name, None);
                        let size = bytes.len();
                        out.push(json!({
                            "name": name,
                            "ext": ext,
                            "base64": B64.encode(bytes),
                            "size": size
                        }));
                    }
                    Ok(_) => out.push(json!({ "name": name, "error": "File is empty." })),
                    Err(e) => out.push(json!({ "name": name, "error": e.to_string() })),
                }
            }
            Ok(Value::Array(out))
        }

        "uxp:fetchUrl" => {
            let url = payload
                .get("url")
                .and_then(|v| v.as_str())
                .ok_or("Missing URL")?;
            let resp = ureq::get(url)
                .timeout(std::time::Duration::from_secs(20))
                .call()
                .map_err(|e| format!("Failed to fetch URL: {e}"))?;
            let ct = resp.content_type().to_string();
            if !ct.is_empty() && !ct.starts_with("image/") && !ct.contains("octet-stream") {
                return Err(format!("URL did not return an image (got {ct})."));
            }
            let mut bytes = Vec::new();
            resp.into_reader()
                .take(40 * 1024 * 1024) // 40 MB safety cap
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Failed to read response body: {e}"))?;
            let raw_name = url
                .split('?')
                .next()
                .unwrap_or("web-image")
                .rsplit('/')
                .next()
                .unwrap_or("web-image")
                .to_string();
            let ext = ext_from_name(&raw_name, Some(&ct));
            let size = bytes.len();
            Ok(json!({
                "name": raw_name,
                "ext": ext,
                "base64": B64.encode(bytes),
                "size": size
            }))
        }

        "uxp:saveTextFile" => {
            let default_name = payload
                .get("defaultName")
                .and_then(|v| v.as_str())
                .unwrap_or("refboard-backup.json");
            let ext = payload
                .get("ext")
                .and_then(|v| v.as_str())
                .unwrap_or("json");
            let content = payload
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(default_name)
                .add_filter("Backup", &[ext])
                .save_file()
            {
                fs::write(path, content).map_err(|e| format!("Save failed: {e}"))?;
                return Ok(json!(true));
            }
            Ok(json!(false))
        }

        "uxp:openTextFile" => {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("JSON", &["json"])
                .pick_file()
            {
                let text = fs::read_to_string(path).map_err(|e| format!("Open failed: {e}"))?;
                return Ok(json!(text));
            }
            Ok(Value::Null)
        }

        "uxp:openExternal" => {
            let url = payload
                .get("url")
                .and_then(|v| v.as_str())
                .ok_or("Missing URL")?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("Only http/https URLs are allowed.".into());
            }
            open::that(url).map_err(|e| format!("Could not open URL: {e}"))?;
            Ok(json!(true))
        }

        "uxp:copyText" => {
            let text = payload.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let mut cb = arboard::Clipboard::new().map_err(|e| format!("Clipboard error: {e}"))?;
            cb.set_text(text.to_string())
                .map_err(|e| format!("Copy failed: {e}"))?;
            Ok(json!(true))
        }

        "uxp:readClipboardText" => {
            let mut cb = arboard::Clipboard::new().map_err(|e| format!("Clipboard error: {e}"))?;
            let txt = cb.get_text().unwrap_or_default();
            Ok(json!(txt))
        }

        "uxp:readClipboardImage" => {
            let mut cb = arboard::Clipboard::new().map_err(|e| format!("Clipboard error: {e}"))?;
            if let Ok(img_data) = cb.get_image() {
                let w = img_data.width as u32;
                let h = img_data.height as u32;
                let rgba = image::RgbaImage::from_raw(w, h, img_data.bytes.into_owned())
                    .ok_or("Failed to decode clipboard RGBA buffer")?;
                let mut buf = Cursor::new(Vec::new());
                image::DynamicImage::ImageRgba8(rgba)
                    .write_to(&mut buf, ImageFormat::Png)
                    .map_err(|e| format!("PNG encode failed: {e}"))?;
                let png = buf.into_inner();
                return Ok(json!({
                    "base64": B64.encode(&png),
                    "ext": "png",
                    "width": w,
                    "height": h,
                    "size": png.len()
                }));
            }
            Ok(Value::Null)
        }

        "ps:getDocInfo" => Ok(Value::Null),
        _ => Err(format!("Unsupported desktop action: {action}")),
    }
}

#[tauri::command]
async fn refboard_dispatch(
    window: WebviewWindow,
    app: AppHandle,
    action: String,
    payload: Value,
) -> Result<Value, String> {
    // Handle window-thread actions synchronously
    match action.as_str() {
        "win:setOpacity" => {
            let op = payload
                .get("opacity")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            set_native_window_opacity(&window, op)?;
            return Ok(json!(true));
        }
        "win:setAlwaysOnTop" => {
            let pinned = payload
                .get("pinned")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            window
                .set_always_on_top(pinned)
                .map_err(|e| format!("Pin toggle failed: {e}"))?;
            return Ok(json!(pinned));
        }
        "win:minimize" => {
            window.minimize().map_err(|e| e.to_string())?;
            return Ok(json!(true));
        }
        "win:toggleMaximize" => {
            if window.is_maximized().unwrap_or(false) {
                window.unmaximize().map_err(|e| e.to_string())?;
            } else {
                window.maximize().map_err(|e| e.to_string())?;
            }
            return Ok(json!(true));
        }
        "win:close" => {
            window.close().map_err(|e| e.to_string())?;
            return Ok(json!(true));
        }
        "win:startDrag" => {
            window.start_dragging().map_err(|e| e.to_string())?;
            return Ok(json!(true));
        }
        _ => {}
    }

    // Offload disk/image/network work to a background thread so UI stays locked at monitor refresh rate
    tauri::async_runtime::spawn_blocking(move || dispatch_blocking(app, action, payload))
        .await
        .map_err(|e| format!("Worker thread failed: {e}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![refboard_dispatch])
        .run(tauri::generate_context!())
        .expect("error while running Refboard");
}
