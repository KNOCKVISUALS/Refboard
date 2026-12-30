use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

const BOARD: &str = "board";
const STRONG: &str = "strong";
const REGULAR: &str = "system-regular";
const HEAVIER: &str = "system-heavier";
const FIXED: &str = "system-fixed";

pub fn board(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOARD.into()))
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(STRONG.into()))
}

pub fn install(ctx: &Context) {
    ctx.set_fonts(definitions());
}

fn definitions() -> FontDefinitions {
    let mut d = FontDefinitions::default();
    let bundled = d.families[&FontFamily::Proportional].clone();
    let (mut ui, mut strong) = (bundled.clone(), bundled.clone());
    let [regular, heavier] = interface_fonts();
    if let Some(f) = regular {
        d.font_data.insert(REGULAR.into(), Arc::new(f));
        ui.insert(0, REGULAR.into());
        strong.insert(0, REGULAR.into());
    }
    if let Some(f) = heavier {
        d.font_data.insert(HEAVIER.into(), Arc::new(f));
        strong.insert(0, HEAVIER.into());
    }
    if let Some(f) = fixed_font() {
        d.font_data.insert(FIXED.into(), Arc::new(f));
        d.families.entry(FontFamily::Monospace).or_default().insert(0, FIXED.into());
    }
    d.families.insert(FontFamily::Proportional, ui);
    d.families.insert(FontFamily::Name(STRONG.into()), strong);
    d.families.insert(FontFamily::Name(BOARD.into()), bundled);
    d
}

#[cfg(not(target_os = "macos"))]
fn interface_fonts() -> [Option<FontData>; 2] {
    let tweak = eframe::egui::FontTweak { y_offset_factor: -0.05, ..Default::default() };
    ["segoeui.ttf", "seguisb.ttf"].map(|f| Some(FontData::from_static(system_font(f)?).tweak(tweak)))
}

#[cfg(target_os = "macos")]
fn interface_fonts() -> [Option<FontData>; 2] {
    use ttf_parser::{Face, Weight, Width};
    let Some(bytes) = system_font("HelveticaNeue.ttc") else { return [None, None] };
    [Weight::Normal, Weight::Medium].map(|w| {
        let index = (0..ttf_parser::fonts_in_collection(bytes)?).find(|i| {
            Face::parse(bytes, *i).is_ok_and(|f| f.weight() == w && f.width() == Width::Normal && !f.is_italic())
        })?;
        ab_glyph::FontRef::try_from_slice_and_index(bytes, index).ok()?;
        Some(FontData { index, ..FontData::from_static(bytes) })
    })
}

// both mark the zero, so it is never an O in a HEX code
fn fixed_font() -> Option<FontData> {
    if cfg!(target_os = "macos") {
        return system_font("Menlo.ttc").map(FontData::from_static);
    }
    // puts its digits on the baseline of the labels beside them
    let tweak = eframe::egui::FontTweak { y_offset_factor: 0.16, ..Default::default() };
    system_font("consola.ttf").map(|f| FontData::from_static(f).tweak(tweak))
}

#[cfg(windows)]
pub fn system_font(file: &str) -> Option<&'static [u8]> {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileMappingW(file: isize, attrs: *const u8, protect: u32, hi: u32, lo: u32, name: *const u16) -> isize;
        fn MapViewOfFile(mapping: isize, access: u32, hi: u32, lo: u32, len: usize) -> *const u8;
        fn CloseHandle(h: isize) -> i32;
    }
    const PAGE_READONLY: u32 = 2;
    const FILE_MAP_READ: u32 = 4;
    let path = std::path::Path::new(&std::env::var_os("SystemRoot")?).join("Fonts").join(file);
    let f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    if len == 0 {
        return None;
    }
    let bytes = unsafe {
        let map = CreateFileMappingW(f.as_raw_handle() as isize, std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        if map == 0 {
            return None;
        }
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(map);
        if view.is_null() {
            return None;
        }
        std::slice::from_raw_parts(view, len)
    };
    ab_glyph::FontRef::try_from_slice(bytes).is_ok().then_some(bytes)
}

#[cfg(target_os = "macos")]
pub fn system_font(file: &str) -> Option<&'static [u8]> {
    use std::os::fd::AsRawFd;
    let f = std::fs::File::open(std::path::Path::new("/System/Library/Fonts").join(file)).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    if len == 0 {
        return None;
    }
    let bytes = unsafe {
        let view = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0);
        if view == libc::MAP_FAILED {
            return None;
        }
        std::slice::from_raw_parts(view as *const u8, len)
    };
    ab_glyph::FontRef::try_from_slice_and_index(bytes, 0).is_ok().then_some(bytes)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn system_font(_file: &str) -> Option<&'static [u8]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_text_keeps_the_bundled_font_and_its_line_height() {
        let old = Context::default();
        let new = Context::default();
        install(&new);
        for c in [&old, &new] {
            let _ = c.run(Default::default(), |_| {});
        }
        let size = |c: &Context, id: FontId| {
            c.fonts(|f| f.layout("Quiet, Editorial, Tactile. Ünïcødé ✔ 🔥".into(), id, eframe::egui::Color32::WHITE, 120.0).size())
        };
        for s in [9.0, 13.0, 28.0] {
            assert_eq!(size(&old, FontId::proportional(s)), size(&new, board(s)));
        }
        new.fonts(|f| {
            for id in [FontId::proportional(12.0), strong(12.0), board(12.0)] {
                assert!(f.has_glyphs(&id, "Aé Ω Ж ✔ 🔥"), "{id:?}");
            }
        });
    }
}
