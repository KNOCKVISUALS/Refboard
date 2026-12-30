// winit only takes files. Chrome and Edge drag a picture as file contents without a file, so this
// takes the window over from winit and reads files, file contents and the picture's address.

use crate::pins::{self, ADDRESS};
use eframe::egui::{pos2, DroppedFile, Event, HoveredFile, RawInput};
use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

const CF_HDROP: u16 = 15;
const TYMED_HGLOBAL: u32 = 1;
const TYMED_ISTREAM: u32 = 4;
const EFFECT_NONE: u32 = 0;
const EFFECT_COPY: u32 = 1;
const EFFECT_LINK: u32 = 4;
const MOST: usize = 256 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[repr(C)]
struct Format {
    id: u16,
    device: *const c_void,
    aspect: u32,
    index: i32,
    tymed: u32,
}

impl Format {
    fn new(id: u16, index: i32, tymed: u32) -> Self {
        Self { id, device: std::ptr::null(), aspect: 1, index, tymed }
    }
}

#[repr(C)]
struct Medium {
    tymed: u32,
    handle: *mut c_void,
    owner: *mut c_void,
}

type Data = *mut *const DataVtbl;

#[repr(C)]
struct DataVtbl {
    unknown: [usize; 3],
    get_data: unsafe extern "system" fn(Data, *const Format, *mut Medium) -> i32,
    get_data_here: usize,
    query_get_data: usize,
    canonical_format: usize,
    set_data: unsafe extern "system" fn(Data, *const Format, *const Medium, i32) -> i32,
}

type Stream = *mut *const StreamVtbl;

#[repr(C)]
struct StreamVtbl {
    unknown: [usize; 3],
    read: unsafe extern "system" fn(Stream, *mut u8, u32, *mut u32) -> i32,
    write: usize,
    seek: unsafe extern "system" fn(Stream, i64, u32, *mut u64) -> i32,
}

#[repr(C)]
struct TargetVtbl {
    query: unsafe extern "system" fn(*mut Target, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut Target) -> u32,
    release: unsafe extern "system" fn(*mut Target) -> u32,
    enter: unsafe extern "system" fn(*mut Target, Data, u32, Point, *mut u32) -> i32,
    over: unsafe extern "system" fn(*mut Target, u32, Point, *mut u32) -> i32,
    leave: unsafe extern "system" fn(*mut Target) -> i32,
    drop: unsafe extern "system" fn(*mut Target, Data, u32, Point, *mut u32) -> i32,
}

#[link(name = "ole32")]
extern "system" {
    fn RegisterDragDrop(hwnd: isize, target: *mut c_void) -> i32;
    fn RevokeDragDrop(hwnd: isize) -> i32;
    fn ReleaseStgMedium(medium: *mut Medium);
}
#[link(name = "shell32")]
extern "system" {
    fn DragQueryFileW(drop: *mut c_void, index: u32, name: *mut u16, len: u32) -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
    fn ScreenToClient(hwnd: isize, p: *mut Point) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalLock(mem: *mut c_void) -> *const u8;
    fn GlobalUnlock(mem: *mut c_void) -> i32;
    fn GlobalSize(mem: *mut c_void) -> usize;
}

impl Drop for Medium {
    fn drop(&mut self) {
        unsafe { ReleaseStgMedium(self) }
    }
}

impl Medium {
    fn bytes(&self) -> Option<Vec<u8>> {
        match self.tymed {
            TYMED_HGLOBAL => unsafe {
                let (from, len) = (GlobalLock(self.handle), GlobalSize(self.handle));
                if from.is_null() {
                    return None;
                }
                let out = (len <= MOST).then(|| std::slice::from_raw_parts(from, len).to_vec());
                GlobalUnlock(self.handle);
                out
            },
            TYMED_ISTREAM if !self.handle.is_null() => unsafe {
                let stream = self.handle as Stream;
                ((**stream).seek)(stream, 0, 0, std::ptr::null_mut());
                let (mut out, mut part) = (Vec::new(), vec![0u8; 64 * 1024]);
                loop {
                    let mut n = 0;
                    if ((**stream).read)(stream, part.as_mut_ptr(), part.len() as u32, &mut n) < 0 {
                        return None;
                    }
                    if n == 0 {
                        return Some(out);
                    }
                    out.extend_from_slice(&part[..n as usize]);
                    if out.len() > MOST {
                        return None;
                    }
                }
            },
            _ => None,
        }
    }
}

fn format_id(name: &str) -> u16 {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe { RegisterClipboardFormatW(name.as_ptr()) as u16 }
}

unsafe fn get(data: Data, format: Format) -> Option<Medium> {
    if data.is_null() {
        return None;
    }
    let mut m = Medium { tymed: 0, handle: std::ptr::null_mut(), owner: std::ptr::null_mut() };
    (((**data).get_data)(data, &format, &mut m) >= 0).then_some(m)
}

unsafe fn files(data: Data) -> Vec<PathBuf> {
    let Some(m) = get(data, Format::new(CF_HDROP, -1, TYMED_HGLOBAL)) else { return Vec::new() };
    let n = DragQueryFileW(m.handle, u32::MAX, std::ptr::null_mut(), 0);
    (0..n)
        .map(|i| {
            let len = DragQueryFileW(m.handle, i, std::ptr::null_mut(), 0) as usize;
            let mut name = vec![0u16; len + 1];
            DragQueryFileW(m.handle, i, name.as_mut_ptr(), name.len() as u32);
            OsString::from_wide(&name[..len]).into()
        })
        .collect()
}

unsafe fn picture_name(data: Data) -> Option<(i32, String)> {
    picture_in(&get(data, Format::new(format_id("FileGroupDescriptorW"), -1, TYMED_HGLOBAL))?.bytes()?)
}

unsafe fn picture_bytes(data: Data, index: i32) -> Option<Vec<u8>> {
    get(data, Format::new(format_id("FileContents"), index, TYMED_ISTREAM | TYMED_HGLOBAL))?.bytes()
}

unsafe fn picture_addresses(data: Data) -> Option<Vec<String>> {
    addresses_in(&String::from_utf8_lossy(&get(data, Format::new(format_id("HTML Format"), -1, TYMED_HGLOBAL))?.bytes()?))
}

// a dragged link has a .url file here, so the name decides
fn picture_in(group: &[u8]) -> Option<(i32, String)> {
    const ENTRY: usize = 592;
    const NAME: usize = 72;
    let n = u32::from_le_bytes(group.get(..4)?.try_into().ok()?) as usize;
    group[4..].as_chunks::<ENTRY>().0.iter().take(n).enumerate().find_map(|(i, entry)| {
        let name: Vec<u16> = entry[NAME..].as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
        let name = String::from_utf16_lossy(&name);
        let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
        matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "jfif" | "webp" | "gif" | "bmp").then_some((i as i32, name))
    })
}

// a dragged picture starts with its own tag, or with the link around it if something covers the picture.
// a dragged piece of a page does not count
fn addresses_in(html: &str) -> Option<Vec<String>> {
    let part = html.split_once("<!--StartFragment-->")?.1.trim_start();
    let part = part.split_once("<!--EndFragment-->").map_or(part, |(p, _)| p);
    let link = part.starts_with("<a ");
    if !link && !part.starts_with("<img") {
        return None;
    }
    if let Some(url) = part.split("<img").skip(1).find_map(|tag| address_of(tag, " src=\"")) {
        return Some(pins::sizes(&url, part));
    }
    address_of(part, " href=\"").filter(|url| link && pins::is_pin(url)).map(|url| vec![url])
}

fn address_of(tag: &str, name: &str) -> Option<String> {
    let url = tag.split_once(name)?.1.split_once('"')?.0.replace("&amp;", "&");
    (url.starts_with("https://") || url.starts_with("http://")).then_some(url)
}

unsafe fn hovered(data: Data) -> Vec<HoveredFile> {
    let files = files(data);
    if !files.is_empty() {
        return files.into_iter().map(|p| HoveredFile { path: Some(p), ..Default::default() }).collect();
    }
    if picture_name(data).is_some() || picture_addresses(data).is_some() {
        return vec![HoveredFile::default()];
    }
    Vec::new()
}

unsafe fn dropped(data: Data) -> Vec<DroppedFile> {
    let files = files(data);
    if !files.is_empty() {
        return files.into_iter().map(|p| DroppedFile { path: Some(p), ..Default::default() }).collect();
    }
    let picture = picture_name(data).map(|(i, name)| (name, picture_bytes(data, i).unwrap_or_default()));
    let readable = picture.as_ref().is_some_and(|(_, b)| image::guess_format(b).is_ok());
    // the contents are the size on the page, so a larger one goes first
    if let Some(urls) = picture_addresses(data).filter(|urls| !readable || urls.len() > 1) {
        let bytes = picture.filter(|_| readable).map(|(_, b)| b.into());
        return vec![DroppedFile { name: urls.join("\n"), mime: ADDRESS.into(), bytes, ..Default::default() }];
    }
    // unreadable ones go on too, the import says what is wrong
    picture.map(|(name, b)| DroppedFile { name, bytes: Some(b.into()), ..Default::default() }).into_iter().collect()
}

#[derive(Default)]
struct Waiting {
    hovered: Vec<HoveredFile>,
    dropped: Vec<DroppedFile>,
    at: Option<Point>,
}

pub struct Drops(Arc<Mutex<Waiting>>);

impl Drops {
    pub fn listen(hwnd: isize, wake: impl Fn() + 'static) -> Self {
        let waiting = Arc::new(Mutex::new(Waiting::default()));
        // lives as long as the window, and there is one window
        let target = Box::into_raw(Box::new(Target::new(hwnd, waiting.clone(), wake)));
        unsafe {
            RevokeDragDrop(hwnd);
            let done = RegisterDragDrop(hwnd, target.cast());
            debug_assert_eq!(done, 0, "drops are not registered");
        }
        Self(waiting)
    }

    pub fn feed(&self, raw: &mut RawInput, pixels_per_point: f32) {
        let mut w = lock(&self.0);
        raw.hovered_files.extend(w.hovered.iter().cloned());
        raw.dropped_files.append(&mut w.dropped);
        // no mouse events arrive during a drag
        if let Some(p) = w.at.take() {
            raw.events.push(Event::PointerMoved(pos2(p.x as f32, p.y as f32) / pixels_per_point));
        }
    }
}

fn lock(w: &Mutex<Waiting>) -> MutexGuard<'_, Waiting> {
    w.lock().unwrap_or_else(|e| e.into_inner())
}

#[repr(C)]
struct Target {
    vtbl: &'static TargetVtbl,
    hwnd: isize,
    waiting: Arc<Mutex<Waiting>>,
    wake: Box<dyn Fn()>,
}

static TARGET: TargetVtbl = TargetVtbl { query, add_ref: count, release: count, enter, over, leave, drop: drop_data };

impl Target {
    fn new(hwnd: isize, waiting: Arc<Mutex<Waiting>>, wake: impl Fn() + 'static) -> Self {
        Self { vtbl: &TARGET, hwnd, waiting, wake: Box::new(wake) }
    }

    unsafe fn answer(&self, effect: *mut u32) {
        let allowed = *effect;
        *effect = match lock(&self.waiting).hovered.is_empty() {
            false if allowed & EFFECT_COPY != 0 => EFFECT_COPY,
            false => allowed & EFFECT_LINK,
            true => EFFECT_NONE,
        };
    }
}

unsafe extern "system" fn query(this: *mut Target, id: *const Guid, out: *mut *mut c_void) -> i32 {
    const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
    let id = &*id;
    let known = matches!(id.0, 0 | 0x122) && id.1 == 0 && id.2 == 0 && id.3 == [0xC0, 0, 0, 0, 0, 0, 0, 0x46];
    *out = if known { this.cast() } else { std::ptr::null_mut() };
    if known { 0 } else { E_NOINTERFACE }
}

unsafe extern "system" fn count(_this: *mut Target) -> u32 {
    1
}

// the data is read before the lock: a call into the other program can run our own window in between
unsafe extern "system" fn enter(this: *mut Target, data: Data, _keys: u32, _at: Point, effect: *mut u32) -> i32 {
    let this = &*this;
    let found = hovered(data);
    lock(&this.waiting).hovered = found;
    this.answer(effect);
    (this.wake)();
    0
}

unsafe extern "system" fn over(this: *mut Target, _keys: u32, _at: Point, effect: *mut u32) -> i32 {
    (*this).answer(effect);
    0
}

unsafe extern "system" fn leave(this: *mut Target) -> i32 {
    lock(&(*this).waiting).hovered.clear();
    ((*this).wake)();
    0
}

unsafe extern "system" fn drop_data(this: *mut Target, data: Data, _keys: u32, mut at: Point, effect: *mut u32) -> i32 {
    let this = &*this;
    this.answer(effect);
    let found = dropped(data);
    ScreenToClient(this.hwnd, &mut at);
    let mut w = lock(&this.waiting);
    w.hovered.clear();
    if !found.is_empty() {
        w.dropped.extend(found);
        w.at = Some(at);
    }
    std::mem::drop(w);
    (this.wake)();
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "shell32")]
    extern "system" {
        fn SHCreateDataObject(folder: usize, n: u32, items: usize, inner: usize, id: *const Guid, out: *mut Data) -> i32;
    }
    #[link(name = "shlwapi")]
    extern "system" {
        fn SHCreateMemStream(from: *const u8, len: u32) -> *mut c_void;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn OleInitialize(reserved: usize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, len: usize) -> *mut c_void;
    }

    const PAGE: &str = "Version:0.9\r\nStartHTML:0000000105\r\n<html>\r\n<body>\r\n<!--StartFragment-->";

    // what a program offers in a drag, held by the data object of Windows itself
    struct Offer(Data);

    impl Offer {
        fn new() -> Self {
            const DATA_OBJECT: Guid = Guid(0x10E, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
            let mut data = std::ptr::null_mut();
            unsafe {
                OleInitialize(0);
                assert!(SHCreateDataObject(0, 0, 0, 0, &DATA_OBJECT, &mut data) >= 0);
            }
            Self(data)
        }

        fn set(&self, format: Format, handle: *mut c_void) {
            let m = std::mem::ManuallyDrop::new(Medium { tymed: format.tymed, handle, owner: std::ptr::null_mut() });
            unsafe { assert!(((**self.0).set_data)(self.0, &format, &*m, 1) >= 0) };
        }

        fn memory(self, id: u16, index: i32, bytes: &[u8]) -> Self {
            unsafe {
                let mem = GlobalAlloc(0x42, bytes.len());
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(mem) as *mut u8, bytes.len());
                GlobalUnlock(mem);
                self.set(Format::new(id, index, TYMED_HGLOBAL), mem);
            }
            self
        }

        fn stream(self, bytes: &[u8]) -> Self {
            let stream = unsafe { SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32) };
            self.set(Format::new(format_id("FileContents"), 0, TYMED_ISTREAM), stream);
            self
        }

        fn names(self, names: &[&str]) -> Self {
            self.memory(format_id("FileGroupDescriptorW"), -1, &group(names))
        }

        fn html(self, fragment: &str) -> Self {
            self.memory(format_id("HTML Format"), -1, format!("{PAGE}{fragment}<!--EndFragment--></body>").as_bytes())
        }

        // the whole way through the drop target: what the window shows, then what it gets
        fn drop(&self) -> (usize, Vec<DroppedFile>) {
            let waiting = Arc::new(Mutex::new(Waiting::default()));
            let mut target = Target::new(0, waiting.clone(), || {});
            let (this, at) = (&mut target as *mut Target, Point { x: 300, y: 200 });
            let (mut raw, mut effect) = (RawInput::default(), EFFECT_COPY | EFFECT_LINK);
            unsafe { (TARGET.enter)(this, self.0, 0, at, &mut effect) };
            Drops(waiting.clone()).feed(&mut raw, 2.0);
            let shown = raw.hovered_files.len();
            assert_eq!(effect, if shown > 0 { EFFECT_COPY } else { EFFECT_NONE });
            assert!(raw.dropped_files.is_empty() && raw.events.is_empty());

            let mut raw = RawInput::default();
            unsafe { (TARGET.drop)(this, self.0, 0, at, &mut effect) };
            Drops(waiting).feed(&mut raw, 2.0);
            assert!(raw.hovered_files.is_empty());
            assert_eq!(raw.events.len(), raw.dropped_files.len().min(1), "the drop says where it was");
            (shown, raw.dropped_files)
        }
    }

    fn group(names: &[&str]) -> Vec<u8> {
        let mut out = (names.len() as u32).to_le_bytes().to_vec();
        for name in names {
            let mut entry = vec![0; 72];
            entry.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
            entry.resize(592, 0);
            out.extend(entry);
        }
        out
    }

    fn png() -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(3, 2).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_picture_dragged_from_a_browser_arrives_with_its_bytes() {
        let img = "<img src=\"https://example.com/cat.png\">";
        let contents = format_id("FileContents");
        for offer in [
            Offer::new().names(&["cat.png"]).stream(&png()).html(img),
            Offer::new().names(&["cat.png"]).memory(contents, 0, &png()).html(img),
        ] {
            let (shown, got) = offer.drop();
            assert_eq!((shown, got.len()), (1, 1));
            assert_eq!(got[0].name, "cat.png");
            assert!(got[0].bytes.as_ref().unwrap().starts_with(&png()));
        }
    }

    #[test]
    fn a_picture_without_usable_contents_arrives_as_an_address() {
        let img = "<img alt=\"a > b\" src=\"https://example.com/cat?w=1&amp;h=2\">";
        for offer in [
            Offer::new().html(img),
            Offer::new().names(&["Cats.url"]).stream(b"[InternetShortcut]").html(img),
            Offer::new().names(&["cat.png"]).stream(b"not a picture").html(img),
        ] {
            let (shown, got) = offer.drop();
            assert_eq!((shown, got.len()), (1, 1));
            assert_eq!((got[0].mime.as_str(), got[0].name.as_str()), (ADDRESS, "https://example.com/cat?w=1&h=2"));
        }
    }

    #[test]
    fn a_pinterest_picture_arrives_with_its_larger_sizes() {
        let at = |size: &str, ext: &str| format!("https://i.pinimg.com/{size}/aa/x1.{ext}");
        let all = [at("originals", "png"), at("736x", "jpg"), at("236x", "jpg")].join("\n");
        let img = format!("<img src=\"{0}\" srcset=\"{0} 1x, {1} 4x\">", at("236x", "jpg"), at("originals", "png"));
        let pin = "https://www.pinterest.com/pin/12/";

        let (shown, got) = Offer::new().names(&["x1.jpg"]).stream(&png()).html(&img).drop();
        assert_eq!((shown, got.len()), (1, 1));
        assert_eq!((got[0].mime.as_str(), &got[0].name), (ADDRESS, &all));
        assert!(got[0].bytes.as_ref().unwrap().starts_with(&png()), "the small one stays as a spare");

        // a layer over the picture makes it a drag of the link
        let covered = format!("<a href=\"{pin}\" aria-label=\"Pin\">{img}<div></div></a>");
        let (shown, got) = Offer::new().names(&["Pin.url"]).stream(b"[InternetShortcut]").html(&covered).drop();
        assert_eq!((shown, got.len()), (1, 1));
        assert_eq!((got[0].mime.as_str(), &got[0].name, got[0].bytes.is_none()), (ADDRESS, &all, true));

        let (shown, got) = Offer::new().html(&format!("<a href=\"{pin}\">Cats</a>")).drop();
        assert_eq!((shown, got.len()), (1, 1));
        assert_eq!((got[0].mime.as_str(), got[0].name.as_str()), (ADDRESS, pin));
    }

    #[test]
    fn files_arrive_as_paths() {
        let mut list = vec![20u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0];
        list.extend("C:\\a\\ü 1.png\0C:\\b.refb\0\0".encode_utf16().flat_map(u16::to_le_bytes));
        let (shown, got) = Offer::new().memory(CF_HDROP, -1, &list).names(&["x.png"]).drop();
        assert_eq!((shown, got.len()), (2, 2));
        assert_eq!(got[0].path, Some("C:\\a\\ü 1.png".into()));
        assert_eq!(got[1].path, Some("C:\\b.refb".into()));
    }

    #[test]
    fn links_and_text_are_refused() {
        for offer in [
            Offer::new(),
            Offer::new().names(&["Cats.url"]).stream(b"[InternetShortcut]").html("<a href=\"https://example.com\">Cats</a>"),
            Offer::new().html("<p>Some text <img src=\"https://example.com/cat.png\"></p>"),
            Offer::new().html("<img src=\"file:///C:/secret.png\">"),
        ] {
            let (shown, got) = offer.drop();
            assert_eq!((shown, got.len()), (0, 0));
        }
    }

    #[test]
    fn a_broken_name_list_is_ignored() {
        assert_eq!(picture_in(&[]), None);
        assert_eq!(picture_in(&[9, 0, 0]), None);
        assert_eq!(picture_in(&u32::MAX.to_le_bytes()), None);
        assert_eq!(picture_in(&group(&["cat.png"])[..500]), None);
        assert_eq!(picture_in(&group(&["note.txt", "PHOTO.JFIF"])), Some((1, "PHOTO.JFIF".into())));
    }
}
