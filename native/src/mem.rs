//! Memory upkeep: bounded-size image shrinking, one full-size decode at a time, and handing
//! memory back to Windows once the app settles after loading.

use eframe::egui::{Color32, ColorImage};
use image::DynamicImage;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

static DECODE: Mutex<()> = Mutex::new(());

/// Hold this while an original is decoded and processed. A 24-megapixel photo needs 70+ MB
/// uncompressed, so the workers take turns instead of adding up.
pub fn decode_turn() -> MutexGuard<'static, ()> {
    DECODE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Shrink so the longest edge is at most `max_edge`, weighting every source pixel by its exact
/// coverage. Works row by row: the only full-size buffer is the source itself, where
/// `image::resize` would add a floating-point copy several times as large.
pub fn shrink(img: &DynamicImage, max_edge: u32) -> ColorImage {
    let (w, h) = (img.width().max(1), img.height().max(1));
    match img {
        DynamicImage::ImageRgb8(i) => shrink_px(w, h, max_edge, |x, y| {
            let p = i.get_pixel(x, y).0;
            Color32::from_rgb(p[0], p[1], p[2])
        }),
        DynamicImage::ImageRgba8(i) => shrink_px(w, h, max_edge, |x, y| {
            let p = i.get_pixel(x, y).0;
            Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])
        }),
        other => {
            let i = other.to_rgba8();
            shrink_px(w, h, max_edge, |x, y| {
                let p = i.get_pixel(x, y).0;
                Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])
            })
        }
    }
}

fn shrink_px(w: u32, h: u32, max_edge: u32, px: impl Fn(u32, u32) -> Color32) -> ColorImage {
    let edge = w.max(h);
    if edge <= max_edge {
        let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| px(x, y)).collect();
        return ColorImage { size: [w as usize, h as usize], pixels };
    }
    let k = max_edge as f64 / edge as f64;
    let side = |s: u32| ((s as f64 * k).round() as usize).clamp(16.min(s as usize), s as usize);
    let (tw, th) = (side(w), side(h));
    let (sx, sy) = (w as f64 / tw as f64, h as f64 / th as f64);

    // For each source column: its target column and how much of it belongs there rather than next door.
    let split = |i: u32, scale: f64, n: usize| -> (usize, f32) {
        let t = ((i as f64 / scale) as usize).min(n - 1);
        let edge = (t + 1) as f64 * scale;
        (t, (edge - i as f64).clamp(0.0, 1.0) as f32)
    };
    let cols: Vec<(usize, f32)> = (0..w).map(|x| split(x, sx, tw)).collect();
    let norm = (1.0 / (sx * sy)) as f32;
    let mut out = Vec::with_capacity(tw * th);
    let mut cur = vec![[0.0_f32; 4]; tw + 1];
    let mut next = cur.clone();
    let mut line = cur.clone();
    let flush = |out: &mut Vec<Color32>, acc: &[[f32; 4]]| {
        out.extend(acc[..tw].iter().map(|a| {
            let c = a.map(|v| (v * norm + 0.5) as u8);
            Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3])
        }));
    };
    let mut row = 0;
    for y in 0..h {
        line.fill([0.0; 4]);
        for (x, &(t, a)) in cols.iter().enumerate() {
            let p = px(x as u32, y).to_array();
            for c in 0..4 {
                let v = p[c] as f32;
                line[t][c] += v * a;
                line[t + 1][c] += v * (1.0 - a);
            }
        }
        let (t, a) = split(y, sy, th);
        if t != row {
            flush(&mut out, &cur);
            std::mem::swap(&mut cur, &mut next);
            next.fill([0.0; 4]);
            row = t;
        }
        for (i, l) in line.iter().enumerate() {
            for c in 0..4 {
                cur[i][c] += l[c] * a;
                next[i][c] += l[c] * (1.0 - a);
            }
        }
    }
    flush(&mut out, &cur);
    ColorImage { size: [tw, th], pixels: out }
}

/// Decides when to hand memory back: once after a burst of loading, when things have gone quiet.
/// Staying idle or merely using the app never triggers it again.
pub struct Trimmer {
    armed: bool,
    quiet_since: Instant,
}

pub const QUIET: Duration = Duration::from_millis(2500);

impl Trimmer {
    pub fn new(now: Instant) -> Self {
        Self { armed: true, quiet_since: now }
    }

    /// `loaded`: images were loaded or freed. `busy`: input or background work is going on.
    /// Returns how long to wait before asking again, or `None` when there is nothing to wait for.
    pub fn tick(&mut self, now: Instant, loaded: bool, busy: bool) -> (bool, Option<Duration>) {
        self.armed |= loaded;
        if loaded || busy {
            self.quiet_since = now;
        }
        if !self.armed {
            return (false, None);
        }
        let quiet = now - self.quiet_since;
        if quiet >= QUIET {
            self.armed = false;
            return (true, None);
        }
        (false, Some(QUIET - quiet))
    }
}

/// Release free heap blocks, then let Windows reclaim pages nobody is using.
#[cfg(all(target_os = "windows", not(test)))]
pub fn release_unused() {
    #[repr(C)]
    struct OptimizeResources {
        version: u32,
        flags: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn HeapSetInformation(heap: isize, class: i32, info: *const OptimizeResources, len: usize) -> i32;
        fn SetProcessWorkingSetSize(process: isize, min: usize, max: usize) -> i32;
    }
    const HEAP_OPTIMIZE_RESOURCES: i32 = 3;
    let info = OptimizeResources { version: 1, flags: 0 };
    unsafe {
        // Heap 0 = every heap in the process, the graphics driver's included.
        HeapSetInformation(0, HEAP_OPTIMIZE_RESOURCES, &info, std::mem::size_of::<OptimizeResources>());
        if std::env::var_os("REFBOARD_NO_TRIM").is_none() {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn release_unused() {
    extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // No zone = every zone, no goal = as much as possible.
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

#[cfg(not(all(any(target_os = "windows", target_os = "macos"), not(test))))]
pub fn release_unused() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrink_keeps_flat_colours_and_averages_detail() {
        let flat = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(1000, 701, image::Rgb([10, 200, 77])));
        let s = shrink(&flat, 512);
        assert_eq!(s.size, [512, 359]);
        assert_eq!(s.pixels.len(), 512 * 359);
        assert!(s.pixels.iter().all(|p| {
            let [r, g, b, a] = p.to_array();
            r.abs_diff(10) <= 1 && g.abs_diff(200) <= 1 && b.abs_diff(77) <= 1 && a >= 254
        }));
        let checks = DynamicImage::ImageRgb8(image::RgbImage::from_fn(1024, 1024, |x, y| {
            image::Rgb([if (x + y) % 2 == 0 { 255 } else { 0 }; 3])
        }));
        assert!(shrink(&checks, 512).pixels.iter().all(|p| p.r().abs_diff(128) <= 1));
        // Never enlarges, and very thin images keep their real width.
        assert_eq!(shrink(&flat, 4096).size, [1000, 701]);
        assert_eq!(shrink(&DynamicImage::new_rgb8(3, 4000), 512).size, [3, 512]);
    }

    #[test]
    fn trims_once_per_load_and_never_while_busy() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut t = Trimmer::new(t0);
        assert!(!t.tick(at(1000), true, false).0);
        assert!(!t.tick(at(3000), false, true).0, "input postpones it");
        assert!(!t.tick(at(5400), false, false).0);
        assert!(t.tick(at(5600), false, false).0);
        for s in 6..60 {
            assert_eq!(t.tick(at(s * 1000), false, s % 2 == 0), (false, None));
        }
        assert!(!t.tick(at(61000), true, false).0);
        assert!(t.tick(at(63600), false, false).0);
    }
}
