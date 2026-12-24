//! `.refb` — a single board plus the original files of every image on it, in one shareable file.
//!
//! The container is an uncompressed ZIP (`board.json` + `assets/*`): images are already compressed,
//! and a stored ZIP can be opened with any archive tool if Refboard is ever unavailable.
//! Deflated entries are accepted when reading, so a board that was unzipped and re-zipped still opens.

use crate::model::{now_ms, uid, AppState, Asset, Board};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const EXT: &str = "refb";
const FORMAT: &str = "refboard-board";
const FORMAT_VERSION: u32 = 1;
const MANIFEST: &str = "board.json";
const MAX_MANIFEST: u64 = 64 * 1024 * 1024;
const MAX_ASSET: u64 = 1024 * 1024 * 1024;
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: String,
    format_version: u32,
    #[serde(default)]
    app_version: String,
    #[serde(default)]
    exported_at: u64,
    board: Board,
    #[serde(default)]
    assets: Vec<Asset>,
}

pub fn is_refb(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// Assets the board actually uses.
pub fn assets_for(state: &AppState, board: &Board) -> Vec<Asset> {
    let used: HashSet<&str> = board.items.iter().filter_map(|i| i.asset_id.as_deref()).collect();
    state.assets.iter().filter(|a| used.contains(a.id.as_str())).cloned().collect()
}

fn base_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\', ':']).next()?;
    (!last.is_empty() && last != "." && last != "..").then(|| last.to_string())
}

/// Write the board to `dest`. Returns how many image files were missing on disk.
/// The target is only replaced once the whole archive has been written.
pub fn export(board: &Board, assets: &[Asset], assets_dir: &Path, dest: &Path) -> Result<usize, String> {
    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(".part");
    let tmp = PathBuf::from(tmp);
    let res = write_archive(board, assets, assets_dir, &tmp)
        .and_then(|missing| fs::rename(&tmp, dest).map(|_| missing).map_err(|e| e.to_string()));
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

fn write_archive(board: &Board, assets: &[Asset], assets_dir: &Path, tmp: &Path) -> Result<usize, String> {
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let mut zip = ZipWriter::new(BufWriter::new(File::create(tmp).map_err(|e| err(&e))?));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut missing = 0;

    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        exported_at: now_ms(),
        board: board.clone(),
        assets: assets.iter().map(|a| Asset { thumb_name: None, collection_id: None, ..a.clone() }).collect(),
    };
    let json = serde_json::to_vec(&manifest).map_err(|e| err(&e))?;
    zip.start_file(MANIFEST, opts).map_err(|e| err(&e))?;
    zip.write_all(&json).map_err(|e| err(&e))?;

    let mut written = HashSet::new();
    for a in assets {
        let Some(name) = a.file_name.as_deref().and_then(base_name) else {
            missing += 1;
            continue;
        };
        if !written.insert(name.clone()) {
            continue;
        }
        let Ok(mut f) = File::open(assets_dir.join(&name)) else {
            missing += 1;
            continue;
        };
        zip.start_file(format!("assets/{name}"), opts).map_err(|e| err(&e))?;
        io::copy(&mut f, &mut zip).map_err(|e| err(&e))?;
    }
    let mut w = zip.finish().map_err(|e| err(&e))?;
    w.flush().map_err(|e| err(&e))?;
    w.get_ref().sync_all().map_err(|e| err(&e))?;
    Ok(missing)
}

#[derive(Debug)]
pub struct Opened {
    pub board: Board,
    pub assets: Vec<Asset>,
    pub missing: usize,
}

/// Unpack a `.refb` as a brand-new board. Every id is regenerated so opening the same file twice
/// (or a file made from a board you still have) never collides with existing data.
pub fn open(path: &Path, assets_dir: &Path) -> Result<Opened, String> {
    let mut written = Vec::new();
    let res = read_archive(path, assets_dir, &mut written);
    if res.is_err() {
        for f in written {
            let _ = fs::remove_file(f);
        }
    }
    res
}

fn read_archive(path: &Path, assets_dir: &Path, written: &mut Vec<PathBuf>) -> Result<Opened, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    // Images barely compress, so an archive that claims to expand enormously is not a real board.
    let mut budget = file.metadata().map(|m| m.len()).unwrap_or(0).saturating_mul(20).saturating_add(64 << 20);
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|_| "Not a Refboard board file.".to_string())?;

    let mut json = String::new();
    zip.by_name(MANIFEST)
        .map_err(|_| "Not a Refboard board file.".to_string())?
        .take(MAX_MANIFEST)
        .read_to_string(&mut json)
        .map_err(|e| format!("Board file is damaged: {e}"))?;
    let m: Manifest = serde_json::from_str(&json).map_err(|e| format!("Board file is damaged: {e}"))?;
    if m.format != FORMAT {
        return Err("Not a Refboard board file.".into());
    }
    if m.format_version > FORMAT_VERSION {
        return Err("This board was saved by a newer version of Refboard.".into());
    }

    let mut missing = 0;
    let mut asset_ids: HashMap<String, String> = HashMap::new();
    let mut assets = Vec::new();
    for mut a in m.assets {
        let new_id = uid("ast");
        match extract(&mut zip, &a, &new_id, assets_dir, budget, written)? {
            Some((file_name, size, (w, h))) => {
                budget = budget.saturating_sub(size);
                a.file_name = Some(file_name);
                a.size = size;
                a.width = w;
                a.height = h;
            }
            None => {
                missing += 1;
                a.file_name = None;
            }
        }
        asset_ids.insert(std::mem::replace(&mut a.id, new_id.clone()), new_id);
        a.thumb_name = None;
        a.collection_id = None;
        assets.push(a);
    }

    let mut board = m.board;
    board.id = uid("brd");
    board.updated_at = now_ms();
    if board.name.trim().is_empty() {
        board.name = "Imported Board".into();
    }
    let vp = &mut board.viewport;
    if !(vp.x.is_finite() && vp.y.is_finite() && vp.zoom.is_finite()) {
        *vp = Default::default();
    }
    vp.zoom = vp.zoom.clamp(0.08, 5.0);

    let item_ids: HashMap<String, String> = board.items.iter().map(|i| (i.id.clone(), uid("obj"))).collect();
    let mut groups: HashMap<String, String> = HashMap::new();
    let coord = |v: f32| if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 };
    for it in &mut board.items {
        it.id = item_ids[&it.id].clone();
        it.asset_id = it.asset_id.take().and_then(|id| asset_ids.get(&id).cloned());
        it.start_item_id = it.start_item_id.take().and_then(|id| item_ids.get(&id).cloned());
        it.end_item_id = it.end_item_id.take().and_then(|id| item_ids.get(&id).cloned());
        it.group_id = it.group_id.take().map(|g| groups.entry(g).or_insert_with(|| uid("grp")).clone());
        it.x = coord(it.x);
        it.y = coord(it.y);
        it.w = coord(it.w).max(1.0);
        it.h = coord(it.h).max(1.0);
        it.rotation = coord(it.rotation);
    }
    Ok(Opened { board, assets, missing })
}

type Extracted = (String, u64, (u32, u32));

/// Copy one image out of the archive. The archive never chooses where a file lands: the name on
/// disk is generated, and only recognised image types that really parse as images are kept.
fn extract(
    zip: &mut ZipArchive<BufReader<File>>,
    asset: &Asset,
    new_id: &str,
    assets_dir: &Path,
    budget: u64,
    written: &mut Vec<PathBuf>,
) -> Result<Option<Extracted>, String> {
    let Some(name) = asset.file_name.as_deref().and_then(base_name) else { return Ok(None) };
    let ext = Path::new(&name).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !IMAGE_EXTS.contains(&ext.as_str()) {
        return Ok(None);
    }
    let Ok(entry) = zip.by_name(&format!("assets/{name}")) else { return Ok(None) };
    let limit = MAX_ASSET.min(budget);
    if entry.size() > limit {
        return Ok(None);
    }
    let file_name = format!("{new_id}.{ext}");
    let dest = assets_dir.join(&file_name);
    let mut out = File::create(&dest).map_err(|e| format!("Could not write image: {e}"))?;
    written.push(dest.clone());
    let size = io::copy(&mut entry.take(limit), &mut out).map_err(|e| format!("Board file is damaged: {e}"))?;
    drop(out);

    let dims = image::ImageReader::open(&dest)
        .and_then(|r| r.with_guessed_format())
        .ok()
        .and_then(|r| r.into_dimensions().ok());
    match dims {
        Some(d) => Ok(Some((file_name, size, d))),
        None => {
            let _ = fs::remove_file(&dest);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{default_state, BoardItem};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("refb-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 30, 255]))
            .write_to(&mut b, image::ImageFormat::Png)
            .unwrap();
        b.into_inner()
    }

    fn asset(id: &str, file: &str) -> Asset {
        serde_json::from_value(serde_json::json!({ "id": id, "name": id, "fileName": file, "thumbName": "t.jpg", "tags": ["a"] })).unwrap()
    }

    fn board_with(assets: &[&str]) -> Board {
        let mut b = default_state().boards.remove(1);
        for a in assets {
            let mut i = BoardItem::new("image", 5.0, 6.0, 70.0, 80.0);
            i.asset_id = Some((*a).into());
            i.crop = Some([0.1, 0.2, 0.8, 0.9]);
            i.flip_h = true;
            i.grayscale = true;
            i.group_id = Some("g1".into());
            b.items.push(i);
        }
        let mut arrow = BoardItem::new("arrow", 0.0, 0.0, 10.0, 10.0);
        arrow.start_item_id = Some(b.items[0].id.clone());
        arrow.end_item_id = Some("gone".into());
        b.items.push(arrow);
        b
    }

    #[test]
    fn round_trip_preserves_everything_and_remaps_ids() {
        let (src, dst) = (dir("rt-src"), dir("rt-dst"));
        let bytes = png(12, 9);
        fs::write(src.join("a1.png"), &bytes).unwrap();
        let mut b = board_with(&["a1", "a2"]);
        b.grayscale = true;
        let assets = vec![asset("a1", "a1.png"), asset("a2", "lost.png")];
        let out = src.join("My Board.refb");
        assert_eq!(export(&b, &assets, &src, &out).unwrap(), 1);
        assert!(!src.join("My Board.refb.part").exists());

        let o = open(&out, &dst).unwrap();
        assert_eq!(o.missing, 1);
        assert_eq!(o.board.name, b.name);
        assert!(o.board.grayscale);
        assert_ne!(o.board.id, b.id);
        assert_eq!(o.board.items.len(), b.items.len());
        for (n, old) in o.board.items.iter().zip(&b.items) {
            assert_ne!(n.id, old.id);
            assert_eq!((n.x, n.y, n.w, n.h, n.z), (old.x, old.y, old.w, old.h, old.z));
            assert_eq!((n.crop, n.flip_h, n.grayscale, &n.text), (old.crop, old.flip_h, old.grayscale, &old.text));
        }
        let arrow = o.board.items.last().unwrap();
        assert_eq!(arrow.start_item_id.as_ref(), Some(&o.board.items[0].id));
        assert!(arrow.end_item_id.is_none());
        let a = &o.assets[0];
        assert_eq!((a.width, a.height), (12, 9));
        assert_eq!(a.tags, vec!["a".to_string()]);
        assert_eq!(fs::read(dst.join(a.file_name.as_ref().unwrap())).unwrap(), bytes);
        let img = o.board.items.iter().find(|i| i.r#type == "image").unwrap();
        assert_eq!(img.asset_id.as_ref(), Some(&a.id));

        // The same board re-zipped with compression by another tool.
        let squeezed = src.join("squeezed.refb");
        {
            let mut from = ZipArchive::new(BufReader::new(File::open(&out).unwrap())).unwrap();
            let mut to = ZipWriter::new(File::create(&squeezed).unwrap());
            let o = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            for i in 0..from.len() {
                let mut e = from.by_index(i).unwrap();
                to.start_file(e.name().to_string(), o).unwrap();
                io::copy(&mut e, &mut to).unwrap();
            }
            to.finish().unwrap();
        }
        assert_eq!(open(&squeezed, &dst).unwrap().missing, 1);

        // Opening again creates an independent copy.
        let o2 = open(&out, &dst).unwrap();
        assert_ne!(o2.assets[0].file_name, o.assets[0].file_name);
    }

    #[test]
    fn hostile_archives_cannot_escape_or_leave_debris() {
        let d = dir("evil");
        let store = d.join("store");
        fs::create_dir_all(&store).unwrap();
        let b = board_with(&["x", "y", "z"]);
        let m = Manifest {
            format: FORMAT.into(),
            format_version: 1,
            app_version: String::new(),
            exported_at: 0,
            board: b,
            assets: vec![asset("x", "../../evil.png"), asset("y", "run.exe"), asset("z", "fake.png")],
        };
        let p = d.join("evil.refb");
        let mut z = ZipWriter::new(File::create(&p).unwrap());
        let o = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        z.start_file(MANIFEST, o).unwrap();
        z.write_all(&serde_json::to_vec(&m).unwrap()).unwrap();
        for (n, c) in [("assets/../../evil.png", png(1, 1)), ("assets/run.exe", b"MZ".to_vec()), ("assets/fake.png", b"nope".to_vec())] {
            z.start_file(n, o).unwrap();
            z.write_all(&c).unwrap();
        }
        z.finish().unwrap();
        let r = open(&p, &store).unwrap();
        assert_eq!(r.missing, 3);
        assert_eq!(fs::read_dir(&store).unwrap().count(), 0);
        assert!(!d.join("evil.png").exists());
    }

    #[test]
    fn rejects_garbage_and_newer_formats() {
        let d = dir("bad");
        let p = d.join("x.refb");
        fs::write(&p, b"hello").unwrap();
        assert!(open(&p, &d).unwrap_err().contains("Not a Refboard"));

        let b = board_with(&[]);
        let mut v = serde_json::to_value(Manifest {
            format: FORMAT.into(), format_version: 99, app_version: String::new(), exported_at: 0, board: b, assets: vec![],
        }).unwrap();
        for (ver, want) in [(99, "newer version"), (1, "damaged")] {
            v["formatVersion"] = ver.into();
            if ver == 1 {
                v["board"]["items"] = "oops".into();
            }
            let mut z = ZipWriter::new(File::create(&p).unwrap());
            z.start_file(MANIFEST, SimpleFileOptions::default().compression_method(CompressionMethod::Stored)).unwrap();
            z.write_all(&serde_json::to_vec(&v).unwrap()).unwrap();
            z.finish().unwrap();
            assert!(open(&p, &d).unwrap_err().contains(want));
        }

        // A truncated copy (interrupted download) must fail cleanly.
        let good = d.join("good.refb");
        export(&board_with(&[]), &[], &d, &good).unwrap();
        let bytes = fs::read(&good).unwrap();
        fs::write(&p, &bytes[..bytes.len() / 2]).unwrap();
        assert!(open(&p, &d).is_err());
    }
}
