//! Pictures of a board, or of one image on it, made without the GPU: the meshes egui would have
//! drawn are filled in memory at any size, with the original files as textures.

use crate::crop::{self, Region};
use crate::mem::{decode_turn, shrink};
use eframe::egui::epaint::Vertex;
use eframe::egui::{Color32, ColorImage, Mesh, Pos2, Rect, TextureId};
use image::{DynamicImage, ImageFormat, RgbImage, RgbaImage};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// A board, ready to be filled in.
pub struct Shot {
    /// Output pixels.
    pub size: [u32; 2],
    /// Mesh points times this are output pixels.
    pub ppp: f32,
    pub bg: Color32,
    /// Show the result in values of grey.
    pub gray: bool,
    /// Clip rectangle in points and mesh, in paint order.
    pub parts: Vec<(Rect, Mesh)>,
    /// `TextureId::Managed(0)`.
    pub font: ColorImage,
    /// `TextureId::User(n * 2 + g)` is `files[n]`, in grey when `g` is 1.
    pub files: Vec<Option<String>>,
}

/// One image by itself, at its original resolution.
pub struct Single {
    pub file: Option<String>,
    pub region: Region,
    pub flip: (bool, bool),
    pub gray: bool,
}

pub enum Job {
    Board(Box<Shot>),
    Image(Single),
}

pub enum To {
    File(PathBuf),
    /// `was`: the clipboard's sequence number when the copy was asked for.
    Clipboard { was: u32 },
}

/// What stands in for an image whose file can't be read.
const MISSING: Color32 = Color32::from_rgb(0x22, 0x22, 0x28);
const MAX_PIXELS: u64 = 100_000_000;

/// The picture, and how many image files could not be read.
pub fn render(job: &Job, assets_dir: &Path) -> Result<(RgbaImage, usize), String> {
    match job {
        Job::Board(s) => board(s, assets_dir),
        Job::Image(s) => single(s, assets_dir).map(|i| (i, 0)),
    }
}

/// PNG, or JPG when the name says so.
pub fn save(img: &RgbaImage, path: &Path) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut out = Cursor::new(Vec::new());
    let done = if matches!(ext.as_str(), "jpg" | "jpeg") {
        // JPG has no transparency, so what is behind becomes white.
        let mut flat = RgbImage::new(img.width(), img.height());
        for (to, from) in flat.pixels_mut().zip(img.pixels()) {
            let [r, g, b, a] = from.0.map(u32::from);
            to.0 = [r, g, b].map(|c| ((c * a + 255 * (255 - a) + 127) / 255) as u8);
        }
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&flat)
    } else {
        img.write_to(&mut out, ImageFormat::Png)
    };
    done.map_err(|e| format!("Encode failed: {e}"))?;
    // Beside it first, so there is never half a picture under the real name.
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let written = fs::write(&part, out.into_inner()).and_then(|_| fs::rename(&part, path));
    written.map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("Write failed: {e}")
    })
}

fn open(assets_dir: &Path, file: Option<&str>) -> Option<DynamicImage> {
    // Names come from board files, which may be hand-made: never leave the assets folder.
    let clean = Path::new(file?).file_name()?;
    image::load_from_memory(&fs::read(assets_dir.join(clean)).ok()?).ok()
}

fn single(s: &Single, assets_dir: &Path) -> Result<RgbaImage, String> {
    let _turn = decode_turn();
    let img = open(assets_dir, s.file.as_deref()).ok_or("The image file is missing or unreadable")?;
    let [l, t, r, b] = crop::sane(Some(s.region));
    let span = |from: f32, to: f32, n: u32| {
        let a = ((from as f64 * n as f64).round() as u32).min(n.saturating_sub(1));
        let z = ((to as f64 * n as f64).round() as u32).clamp(a + 1, n.max(a + 1));
        (a, z - a)
    };
    let ((x, w), (y, h)) = (span(l, r, img.width()), span(t, b, img.height()));
    let whole = (x, y, w, h) == (0, 0, img.width(), img.height());
    let mut out = if whole { img.into_rgba8() } else { img.crop_imm(x, y, w, h).into_rgba8() };
    if s.flip.0 {
        image::imageops::flip_horizontal_in_place(&mut out);
    }
    if s.flip.1 {
        image::imageops::flip_vertical_in_place(&mut out);
    }
    if s.gray {
        let gray = Gray::new();
        out.pixels_mut().for_each(|p| {
            let v = gray.of([p.0[0], p.0[1], p.0[2]]);
            p.0 = [v, v, v, p.0[3]];
        });
    }
    Ok(out)
}

fn board(s: &Shot, assets_dir: &Path) -> Result<(RgbaImage, usize), String> {
    let [w, h] = s.size;
    if w == 0 || h == 0 || w as u64 * h as u64 > MAX_PIXELS || !(s.ppp.is_finite() && s.ppp > 0.0) {
        return Err("The picture has no usable size".into());
    }
    let [r, g, b, _] = s.bg.to_array();
    let mut out = RgbaImage::from_pixel(w, h, image::Rgba([r, g, b, 255]));
    let gray = Gray::new();
    let mut missing = std::collections::HashSet::new();
    // One original at a time: neighbours in paint order often share it, distant ones rarely do.
    let mut last: Option<(usize, DynamicImage)> = None;
    for (clip, mesh) in &s.parts {
        let Some(area) = Area::of(*clip, s.ppp, w, h) else { continue };
        match mesh.texture_id {
            TextureId::Managed(_) => fill(&mut out, area, mesh, s.ppp, &s.font),
            TextureId::User(id) => {
                let (n, in_gray) = ((id / 2) as usize, id % 2 == 1);
                if missing.contains(&n) {
                    fill(&mut out, area, mesh, s.ppp, &flat(MISSING));
                    continue;
                }
                let tex = {
                    let _turn = decode_turn();
                    if last.as_ref().is_none_or(|l| l.0 != n) {
                        drop(last.take()); // Freed before the next one is decoded.
                        last = open(assets_dir, s.files.get(n).and_then(|f| f.as_deref())).map(|i| (n, i));
                    }
                    last.as_ref().map(|(_, img)| shrink(img, needed_edge(mesh, s.ppp, img.width(), img.height())))
                };
                let Some(mut tex) = tex else {
                    missing.insert(n);
                    fill(&mut out, area, mesh, s.ppp, &flat(MISSING));
                    continue;
                };
                if in_gray {
                    tex.pixels.iter_mut().for_each(|c| *c = gray.premultiplied(*c));
                }
                fill(&mut out, area, mesh, s.ppp, &tex);
            }
        }
    }
    drop(last);
    if s.gray {
        out.pixels_mut().for_each(|p| {
            let v = gray.of([p.0[0], p.0[1], p.0[2]]);
            p.0 = [v, v, v, 255];
        });
    }
    Ok((out, missing.len()))
}

fn flat(c: Color32) -> ColorImage {
    ColorImage::new([1, 1], c)
}

/// `value_of`, quick enough for millions of pixels.
struct Gray {
    lin: [f32; 256],
    out: Vec<u8>,
}

impl Gray {
    const STEPS: f32 = 65535.0;

    fn new() -> Self {
        let lin = std::array::from_fn(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        let mut g = Self { lin, out: Vec::new() };
        g.out = vec![0; Self::STEPS as usize + 1];
        // Each grey comes back as itself; between two of them the nearer value wins.
        let mut from = 0;
        for v in 0..=255u8 {
            let to = if v == 255 {
                Self::STEPS as usize + 1
            } else {
                let half = (v as f32 + 0.5) / 255.0;
                let y = if half <= 0.04045 { half / 12.92 } else { ((half + 0.055) / 1.055).powf(2.4) };
                (y * Self::STEPS).ceil() as usize
            };
            g.out[from..to].fill(v);
            from = to;
        }
        g
    }

    fn of(&self, [r, g, b]: [u8; 3]) -> u8 {
        let y = 0.2126 * self.lin[r as usize] + 0.7152 * self.lin[g as usize] + 0.0722 * self.lin[b as usize];
        self.out[((y * Self::STEPS).round() as usize).min(Self::STEPS as usize)]
    }

    fn premultiplied(&self, c: Color32) -> Color32 {
        match c.a() {
            0 => Color32::TRANSPARENT,
            255 => Color32::from_gray(self.of([c.r(), c.g(), c.b()])),
            a => {
                let full = |v: u8| ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
                let v = self.of([full(c.r()), full(c.g()), full(c.b())]) as u32;
                let v = ((v * a as u32 + 127) / 255) as u8;
                Color32::from_rgba_premultiplied(v, v, v, a)
            }
        }
    }
}

/* ---------------- filling ---------------- */

/// The pixels that may be painted: `x0..x1`, `y0..y1`.
#[derive(Clone, Copy)]
struct Area {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

impl Area {
    fn of(clip: Rect, ppp: f32, w: u32, h: u32) -> Option<Self> {
        // `as` turns infinities into the ends of the range and NaN into nothing.
        let px = |v: f32, max: u32| ((v * ppp).round() as i64).clamp(0, max as i64);
        let a = Self { x0: px(clip.min.x, w), y0: px(clip.min.y, h), x1: px(clip.max.x, w), y1: px(clip.max.y, h) };
        (a.x0 < a.x1 && a.y0 < a.y1).then_some(a)
    }
}

fn corners<'a>(m: &'a Mesh, tri: &[u32]) -> Option<[&'a Vertex; 3]> {
    let v = [m.vertices.get(tri[0] as usize)?, m.vertices.get(tri[1] as usize)?, m.vertices.get(tri[2] as usize)?];
    v.iter().all(|v| v.pos.is_finite() && v.uv.is_finite()).then_some(v)
}

/// Twice the signed area.
fn cross(a: Pos2, b: Pos2, c: Pos2) -> f64 {
    let (ax, ay) = (a.x as f64, a.y as f64);
    (b.x as f64 - ax) * (c.y as f64 - ay) - (b.y as f64 - ay) * (c.x as f64 - ax)
}

/// Longest edge a `w` by `h` image must have so that no pixel of it is skipped or invented.
fn needed_edge(m: &Mesh, ppp: f32, w: u32, h: u32) -> u32 {
    let edge = w.max(h).max(1);
    let mut ratio = f64::INFINITY; // Source pixels per output pixel, along a side.
    for tri in m.indices.chunks_exact(3) {
        let Some([a, b, c]) = corners(m, tri) else { continue };
        let on_screen = cross(a.pos, b.pos, c.pos).abs() * (ppp as f64).powi(2);
        if on_screen > 2.0 {
            let source = cross(a.uv, b.uv, c.uv).abs() * w as f64 * h as f64;
            ratio = ratio.min((source / on_screen).sqrt());
        }
    }
    if ratio.is_finite() && ratio > 1.0 { ((edge as f64 / ratio).ceil() as u32).clamp(1, edge) } else { edge }
}

fn fill(out: &mut RgbaImage, area: Area, m: &Mesh, ppp: f32, tex: &ColorImage) {
    if tex.pixels.is_empty() || tex.pixels.len() != tex.size[0] * tex.size[1] {
        return;
    }
    for tri in m.indices.chunks_exact(3) {
        if let Some(v) = corners(m, tri) {
            triangle(out, area, v, ppp, tex);
        }
    }
}

/// Where the line from `a` to `b` crosses the height `y`. Always worked out from the same end, so
/// two triangles sharing the edge get the very same number.
fn crossing(a: [f64; 2], b: [f64; 2], y: f64) -> Option<f64> {
    let (a, b) = if (a[1], a[0]) <= (b[1], b[0]) { (a, b) } else { (b, a) };
    (a[1] <= y && y < b[1]).then(|| a[0] + (b[0] - a[0]) * ((y - a[1]) / (b[1] - a[1])))
}

/// Fills the pixels whose middle lies inside. One exactly on an edge belongs to the triangle right
/// of it or below it, so neighbours neither overlap nor leave a gap.
fn triangle(out: &mut RgbaImage, area: Area, v: [&Vertex; 3], ppp: f32, tex: &ColorImage) {
    let p = v.map(|v| [v.pos.x as f64 * ppp as f64, v.pos.y as f64 * ppp as f64]);
    let det = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
    if det.abs() < 1e-9 || v.iter().all(|v| v.color == Color32::TRANSPARENT) {
        return;
    }
    let [tw, th] = tex.size;
    // Texture position in its pixels, then colour: all change evenly over the triangle.
    let at = v.map(|v| {
        let c = v.color.to_array().map(|c| c as f64 / 255.0);
        [v.uv.x as f64 * tw as f64 - 0.5, v.uv.y as f64 * th as f64 - 0.5, c[0], c[1], c[2], c[3]]
    });
    let slope = |k: usize| {
        let (d1, d2) = (at[1][k] - at[0][k], at[2][k] - at[0][k]);
        let dx = (d1 * (p[2][1] - p[0][1]) - d2 * (p[1][1] - p[0][1])) / det;
        let dy = (d2 * (p[1][0] - p[0][0]) - d1 * (p[2][0] - p[0][0])) / det;
        (dx, dy)
    };
    let slopes: [(f64, f64); 6] = std::array::from_fn(slope);
    let same_uv = v[0].uv == v[1].uv && v[1].uv == v[2].uv;
    let same_color = v[0].color == v[1].color && v[1].color == v[2].color;
    let plain = same_color && v[0].color == Color32::WHITE;
    let tint: [f32; 4] = std::array::from_fn(|k| at[0][k + 2] as f32);
    let once = same_uv.then(|| sample(tex, at[0][0] as f32, at[0][1] as f32));

    let ys = p.map(|p| p[1]);
    let first = |y: f64| (y - 0.5).ceil() as i64;
    let top = first(ys[0].min(ys[1]).min(ys[2])).max(area.y0);
    let bottom = first(ys[0].max(ys[1]).max(ys[2])).min(area.y1);
    let stride = out.width() as usize * 4;
    for y in top..bottom {
        let cy = y as f64 + 0.5;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            if let Some(x) = crossing(p[a], p[b], cy) {
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        if lo >= hi {
            continue;
        }
        let (x0, x1) = (first(lo).max(area.x0), first(hi).min(area.x1));
        if x0 >= x1 {
            continue;
        }
        let row = y as usize * stride;
        let line = &mut out.as_flat_samples_mut().samples[row + x0 as usize * 4..row + x1 as usize * 4];
        let (ox, oy) = (x0 as f64 + 0.5 - p[0][0], cy - p[0][1]);
        let start: [f64; 6] = std::array::from_fn(|k| at[0][k] + slopes[k].0 * ox + slopes[k].1 * oy);
        if let Some(t) = once.filter(|_| same_color) {
            let src: [f32; 4] = std::array::from_fn(|k| t[k] * tint[k]);
            if src[3] >= 254.99 {
                let c = src.map(|c| (c + 0.5) as u8);
                line.chunks_exact_mut(4).for_each(|d| d.copy_from_slice(&[c[0], c[1], c[2], 255]));
            } else if src != [0.0; 4] {
                line.chunks_exact_mut(4).for_each(|d| blend(d, src));
            }
            continue;
        }
        for (i, d) in line.chunks_exact_mut(4).enumerate() {
            let i = i as f64;
            let t = once.unwrap_or_else(|| {
                sample(tex, (start[0] + slopes[0].0 * i) as f32, (start[1] + slopes[1].0 * i) as f32)
            });
            let src = if plain {
                t
            } else if same_color {
                std::array::from_fn(|k| t[k] * tint[k])
            } else {
                std::array::from_fn(|k| t[k] * (start[k + 2] + slopes[k + 2].0 * i).clamp(0.0, 1.0) as f32)
            };
            blend(d, src);
        }
    }
}

/// Premultiplied colour, 0 to 255, between the four nearest pixels. Beyond the edge it repeats.
#[inline]
fn sample(tex: &ColorImage, x: f32, y: f32) -> [f32; 4] {
    let [w, h] = tex.size;
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let px = |x: usize, y: usize| tex.pixels[y * w + x].to_array();
    let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    std::array::from_fn(|k| {
        let up = a[k] as f32 + (b[k] as f32 - a[k] as f32) * fx;
        let low = c[k] as f32 + (d[k] as f32 - c[k] as f32) * fx;
        up + (low - up) * fy
    })
}

/// Lay a premultiplied colour over an opaque pixel, on the stored values as the screen does.
#[inline]
fn blend(d: &mut [u8], src: [f32; 4]) {
    let keep = 1.0 - src[3] / 255.0;
    for k in 0..3 {
        d[k] = (src[k] + d[k] as f32 * keep + 0.5) as u8; // `as` stops at 255.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gl_gray::value_of;
    use eframe::egui::{pos2, vec2, Vec2};
    use std::time::Instant;

    const BG: Color32 = Color32::from_rgb(20, 40, 60);

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("refboard-picture-{}-{name}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn all() -> Rect {
        Rect::from_min_max(pos2(-1e6, -1e6), pos2(1e6, 1e6))
    }

    fn shot(w: u32, h: u32, parts: Vec<(Rect, Mesh)>) -> Shot {
        Shot { size: [w, h], ppp: 1.0, bg: BG, gray: false, parts, font: flat(Color32::WHITE), files: vec![] }
    }

    fn draw(s: Shot, dir: &Path) -> (RgbaImage, usize) {
        render(&Job::Board(Box::new(s)), dir).unwrap()
    }

    fn boxed(r: Rect, c: Color32) -> Mesh {
        let mut m = Mesh::default();
        m.add_colored_rect(r, c);
        m
    }

    fn picture(n: u64, r: Rect, uv: Rect) -> Mesh {
        let mut m = Mesh::with_texture(TextureId::User(n));
        m.add_rect_with_uv(r, uv, Color32::WHITE);
        m
    }

    fn unit() -> Rect {
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))
    }

    fn rgb(i: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
        let p = i.get_pixel(x, y).0;
        assert_eq!(p[3], 255, "a board is opaque");
        [p[0], p[1], p[2]]
    }

    #[test]
    fn shared_edges_are_covered_exactly_once() {
        // Half-transparent fans, turned to every angle: a seam or an overlap would show.
        let half = Color32::from_rgba_premultiplied(100, 0, 0, 128);
        for step in 0..40 {
            let turn = step as f32 * 0.16;
            let mid = pos2(50.0 + step as f32 * 0.137, 50.0);
            let mut m = Mesh::default();
            m.colored_vertex(mid, half);
            let n = 3 + step % 9;
            for k in 0..n {
                m.colored_vertex(mid + Vec2::angled(turn + k as f32 / n as f32 * std::f32::consts::TAU) * 40.0, half);
            }
            // Every other triangle is wound the other way.
            for k in 0..n as u32 {
                let (a, b) = (1 + k, 1 + (k + 1) % n as u32);
                if k % 2 == 0 { m.add_triangle(0, a, b) } else { m.add_triangle(b, a, 0) }
            }
            let (out, _) = draw(shot(110, 100, vec![(all(), m)]), Path::new(""));
            let once = rgb(&out, 50, 45);
            assert_ne!(once, [20, 40, 60]);
            for (x, y, p) in out.enumerate_pixels() {
                let c = [p.0[0], p.0[1], p.0[2]];
                assert!(c == once || c == [20, 40, 60], "{c:?} at {x},{y}, turn {turn}");
                if n > 4 && pos2(x as f32 + 0.5, y as f32 + 0.5).distance(mid) < 25.0 {
                    assert_eq!(c, once, "gap at {x},{y}, turn {turn}");
                }
            }
        }
        // Edges that run through the middles of pixels.
        let a = boxed(Rect::from_min_max(pos2(2.5, 2.5), pos2(5.5, 8.5)), half);
        let b = boxed(Rect::from_min_max(pos2(5.5, 2.5), pos2(8.5, 8.5)), half);
        let (out, _) = draw(shot(10, 10, vec![(all(), a), (all(), b)]), Path::new(""));
        let n = out.pixels().filter(|p| p.0[0] != 20).count();
        assert_eq!(n, 36);
    }

    #[test]
    fn blends_like_the_screen_and_scales() {
        let c = Color32::from_rgba_premultiplied(100, 50, 0, 128);
        let mut s = shot(8, 8, vec![(all(), boxed(Rect::from_min_size(pos2(1.0, 1.0), vec2(2.0, 2.0)), c))]);
        s.ppp = 2.0;
        let (out, _) = draw(s, Path::new(""));
        let want = |src: f32, bg: f32| (src + bg * (1.0 - 128.0 / 255.0)).round() as u8;
        assert_eq!(rgb(&out, 2, 2), [want(100.0, 20.0), want(50.0, 40.0), want(0.0, 60.0)]);
        assert_eq!(rgb(&out, 5, 5), rgb(&out, 2, 2));
        assert_eq!(rgb(&out, 1, 1), [20, 40, 60]);
        assert_eq!(rgb(&out, 6, 6), [20, 40, 60]);

        // Zero alpha with colour adds light, as premultiplied blending does.
        let add = Color32::from_rgba_premultiplied(250, 1, 1, 0);
        let (out, _) = draw(shot(2, 2, vec![(all(), boxed(unit(), add))]), Path::new(""));
        assert_eq!(rgb(&out, 0, 0), [255, 41, 61]);

        // Colours change evenly between corners.
        let mut m = Mesh::default();
        for (x, c) in [(0.0, Color32::BLACK), (100.0, Color32::WHITE)] {
            m.colored_vertex(pos2(x, 0.0), c);
            m.colored_vertex(pos2(x, 4.0), c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        let (out, _) = draw(shot(100, 4, vec![(all(), m)]), Path::new(""));
        for x in 0..100 {
            let want = (x as f32 + 0.5) * 2.55;
            assert!((rgb(&out, x, 2)[0] as f32 - want).abs() <= 1.0);
        }
    }

    #[test]
    fn clips_and_survives_odd_meshes() {
        let clip = Rect::from_min_max(pos2(2.0, 3.0), pos2(5.0, 4.0));
        let big = Rect::from_min_max(pos2(-1e7, -1e7), pos2(1e7, 1e7));
        let (out, _) = draw(shot(9, 9, vec![(clip, boxed(big, Color32::WHITE))]), Path::new(""));
        for (x, y, p) in out.enumerate_pixels() {
            assert_eq!(p.0[0] == 255, (2..5).contains(&x) && y == 3, "{x},{y}");
        }
        let mut odd = boxed(unit(), Color32::WHITE);
        odd.vertices[0].pos.x = f32::NAN;
        odd.indices.extend([0, 1, 99, 1, 1, 1]);
        let outside = boxed(Rect::from_min_size(pos2(50.0, 50.0), vec2(9.0, 9.0)), Color32::WHITE);
        let parts = vec![(all(), odd), (all(), outside), (Rect::NOTHING, boxed(big, Color32::WHITE)), (all(), Mesh::default())];
        let _ = draw(shot(9, 9, parts), Path::new(""));
        assert!(render(&Job::Board(Box::new(shot(0, 5, vec![]))), Path::new("")).is_err());
        assert!(render(&Job::Board(Box::new(shot(60_000, 60_000, vec![]))), Path::new("")).is_err());
    }

    #[test]
    fn the_font_texture_tints_with_the_text_colour() {
        let mut s = shot(4, 2, vec![]);
        s.font = ColorImage::new([2, 1], Color32::WHITE);
        s.font.pixels[1] = Color32::from_rgba_premultiplied(51, 51, 51, 51);
        let mut m = Mesh::default();
        m.add_rect_with_uv(Rect::from_min_size(Pos2::ZERO, vec2(2.0, 2.0)), unit(), Color32::from_rgb(200, 100, 0));
        s.parts = vec![(all(), m)];
        let (out, _) = draw(s, Path::new(""));
        assert_eq!(rgb(&out, 0, 0), [200, 100, 0]);
        assert_eq!(rgb(&out, 1, 0), [40 + 16, 20 + 32, 48]);
    }

    /// Four colours, one per quarter, and a file with a hole in it.
    fn files(d: &Path) {
        RgbaImage::from_fn(40, 20, |x, y| {
            image::Rgba(match (x < 20, y < 10) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 255, 0, 255],
                (true, false) => [0, 0, 255, 255],
                _ => [255, 255, 255, 255],
            })
        })
        .save(d.join("four.png"))
        .unwrap();
        RgbaImage::from_fn(10, 10, |x, _| image::Rgba([200, 100, 50, if x < 5 { 0 } else { 128 }]))
            .save(d.join("hole.png"))
            .unwrap();
        fs::write(d.join("broken.png"), b"not a picture").unwrap();
    }

    #[test]
    fn pictures_on_a_board() {
        let d = dir("board");
        files(&d);
        let r = |x: f32| Rect::from_min_size(pos2(x, 0.0), vec2(40.0, 20.0));
        let flip = Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0));
        let part = Rect::from_min_max(pos2(0.5, 0.5), pos2(1.0, 1.0));
        let mut s = shot(240, 20, vec![
            (all(), picture(0, r(0.0), unit())),
            (all(), picture(0, r(40.0), flip)),
            (all(), picture(1, r(80.0), unit())),
            (all(), picture(0, r(120.0), part)),
            (all(), picture(2, r(160.0), unit())),
            (all(), picture(4, r(200.0), unit())),
        ]);
        s.files = vec![Some("four.png".into()), Some("hole.png".into()), Some("broken.png".into())];
        s.parts.push((all(), picture(4, Rect::from_min_size(pos2(200.0, 0.0), vec2(5.0, 5.0)), unit())));
        s.parts.push((all(), picture(8, Rect::from_min_size(pos2(210.0, 0.0), vec2(5.0, 5.0)), unit())));
        let (out, missing) = draw(s, &d);
        assert_eq!(missing, 2, "each file counts once");
        assert_eq!([rgb(&out, 5, 5), rgb(&out, 35, 5), rgb(&out, 5, 15)], [[255, 0, 0], [0, 255, 0], [0, 0, 255]]);
        // One to one: hard edges stay hard.
        assert_eq!([rgb(&out, 19, 5), rgb(&out, 20, 5)], [[255, 0, 0], [0, 255, 0]]);
        assert_eq!([rgb(&out, 45, 5), rgb(&out, 75, 5)], [[0, 255, 0], [255, 0, 0]]);
        let v = value_of([255, 0, 0]);
        let want = (v * 255.0).round() as u8;
        assert_eq!(rgb(&out, 85, 5), [want; 3]);
        assert_eq!(rgb(&out, 140, 10), [255, 255, 255]);
        assert_eq!(rgb(&out, 165, 5), [20, 40, 60], "a hole shows the board");
        let over = rgb(&out, 195, 5);
        // egui's own premultiplying, so the result is what the screen shows.
        let c = Color32::from_rgba_unmultiplied(200, 100, 50, 128).to_array();
        for k in 0..3 {
            let want = c[k] as f32 + BG.to_array()[k] as f32 * (1.0 - 128.0 / 255.0);
            assert!((over[k] as f32 - want).abs() <= 1.0, "{over:?}");
        }
        assert_eq!(rgb(&out, 230, 10), [0x22, 0x22, 0x28]);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn shrunken_pictures_average_instead_of_sparkling() {
        let d = dir("small");
        RgbImage::from_fn(800, 800, |x, y| image::Rgb([if (x + y) % 2 == 0 { 255 } else { 0 }; 3])).save(d.join("c.png")).unwrap();
        let mut s = shot(100, 100, vec![(all(), picture(0, Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0)), unit()))]);
        s.files = vec![Some("../../c.png".into())]; // Only the name counts, not the folder.
        let (out, missing) = draw(s, &d);
        assert_eq!(missing, 0);
        assert!(out.pixels().all(|p| p.0[0].abs_diff(128) <= 2));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn needed_edge_follows_the_size_on_the_board() {
        let r = |w: f32| Rect::from_min_size(Pos2::ZERO, vec2(w, w * 0.5));
        assert_eq!(needed_edge(&picture(0, r(100.0), unit()), 2.0, 4000, 2000), 200);
        assert_eq!(needed_edge(&picture(0, r(9000.0), unit()), 1.0, 4000, 2000), 4000);
        // Half of the image over the same room needs twice as much of it.
        let half = Rect::from_min_max(Pos2::ZERO, pos2(0.5, 0.5));
        assert_eq!(needed_edge(&picture(0, r(100.0), half), 2.0, 4000, 2000), 400);
        assert_eq!(needed_edge(&Mesh::default(), 1.0, 40, 20), 40);
    }

    #[test]
    fn value_check_matches_the_screen() {
        let g = Gray::new();
        for r in (0..=255u8).step_by(15) {
            for gr in (0..=255u8).step_by(17) {
                for b in (0..=255u8).step_by(51) {
                    let want = (value_of([r, gr, b]) * 255.0).round() as i32;
                    assert!((g.of([r, gr, b]) as i32 - want).abs() <= 1, "{r},{gr},{b}");
                }
            }
        }
        assert!((0..=255u8).all(|v| g.of([v; 3]) == v));
        let mut s = shot(3, 1, vec![(all(), boxed(unit(), Color32::RED))]);
        s.gray = true;
        let (out, _) = draw(s, Path::new(""));
        assert_eq!(rgb(&out, 0, 0), [g.of([255, 0, 0]); 3]);
        assert_eq!(rgb(&out, 2, 0), [g.of([20, 40, 60]); 3]);
    }

    #[test]
    fn a_single_image_keeps_its_pixels_and_holes() {
        let d = dir("single");
        files(&d);
        let one = |file: &str, region: Region, flip: (bool, bool), gray: bool| {
            render(&Job::Image(Single { file: Some(file.into()), region, flip, gray }), &d)
        };
        let (i, _) = one("four.png", crop::FULL, (false, false), false).unwrap();
        assert_eq!((i.dimensions(), i.get_pixel(0, 0).0), ((40, 20), [255, 0, 0, 255]));
        // The crop is in the file's own directions and the flip comes after it.
        let (i, _) = one("four.png", [0.25, 0.0, 1.0, 0.5], (true, false), false).unwrap();
        assert_eq!(i.dimensions(), (30, 10));
        assert_eq!([i.get_pixel(0, 0).0, i.get_pixel(29, 0).0], [[0, 255, 0, 255], [255, 0, 0, 255]]);
        let (i, _) = one("four.png", crop::FULL, (false, true), false).unwrap();
        assert_eq!(i.get_pixel(0, 0).0, [0, 0, 255, 255]);
        let (i, _) = one("hole.png", crop::FULL, (false, false), false).unwrap();
        assert_eq!([i.get_pixel(0, 0).0[3], i.get_pixel(9, 0).0[3]], [0, 128]);
        assert_eq!(i.get_pixel(9, 0).0, [200, 100, 50, 128]);
        let (i, _) = one("hole.png", crop::FULL, (false, false), true).unwrap();
        let p = i.get_pixel(9, 0).0;
        assert!(p[0] == p[1] && p[1] == p[2] && p[3] == 128);
        // A sliver still has a pixel, and damaged numbers mean no crop.
        assert_eq!(one("four.png", [0.997, 0.0, 1.0, 1.0], (false, false), false).unwrap().0.dimensions(), (1, 20));
        assert_eq!(one("four.png", [f32::NAN, 0.0, 1.0, 1.0], (false, false), false).unwrap().0.dimensions(), (40, 20));
        assert!(one("broken.png", crop::FULL, (false, false), false).is_err());
        assert!(one("nothing.png", crop::FULL, (false, false), false).is_err());
        let none = Single { file: None, region: crop::FULL, flip: (false, false), gray: false };
        assert!(render(&Job::Image(none), &d).is_err());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn saves_png_exactly_and_jpg_on_white() {
        let d = dir("save");
        let img = RgbaImage::from_fn(32, 16, |x, _| image::Rgba([200, 100, 50, if x < 16 { 0 } else { 255 }]));
        for name in ["a.png", "b.JPG", "c.jpeg", "d"] {
            save(&img, &d.join(name)).unwrap();
        }
        assert_eq!(image::open(d.join("a.png")).unwrap().into_rgba8(), img);
        let read = |n: &str| image::load_from_memory(&fs::read(d.join(n)).unwrap()).unwrap();
        assert_eq!(read("d").into_rgba8(), img);
        for n in ["b.JPG", "c.jpeg"] {
            assert_eq!(image::guess_format(&fs::read(d.join(n)).unwrap()).unwrap(), ImageFormat::Jpeg);
            let j = read(n).into_rgb8();
            assert!(j.get_pixel(3, 8).0.iter().all(|c| *c > 250), "clear parts turn white");
            assert!(j.get_pixel(28, 8).0[0].abs_diff(200) < 6);
        }
        assert!(save(&img, &d.join("no such folder").join("a.png")).is_err());
        let _ = fs::remove_dir_all(d);
    }

    /// The largest board picture, covered twice over with photographs. The limit is loose: tests
    /// run unoptimised and next to each other.
    #[test]
    fn a_large_board_takes_seconds_not_minutes() {
        let d = dir("large");
        RgbImage::from_fn(1200, 800, |x, y| image::Rgb([(x / 5) as u8, (y / 4) as u8, 90])).save(d.join("p.png")).unwrap();
        let (w, h) = if cfg!(debug_assertions) { (1600, 1200) } else { (8000, 5000) };
        let (cw, ch) = (w as f32 / 8.0, h as f32 / 5.0);
        let mut parts = Vec::new();
        for k in 0..80 {
            let at = pos2((k % 8) as f32 * cw, (k / 8 % 5) as f32 * ch);
            parts.push((all(), picture(0, Rect::from_min_size(at, vec2(cw, ch)), unit())));
        }
        let mut s = shot(w, h, parts);
        s.files = vec![Some("p.png".into())];
        let t = Instant::now();
        let (out, _) = draw(s, &d);
        let drawn = t.elapsed();
        save(&out, &d.join("out.png")).unwrap();
        println!("{w} x {h}: drawn in {drawn:?}, saved after {:?}", t.elapsed());
        assert!(drawn.as_secs() < 30, "{drawn:?}");
        let _ = fs::remove_dir_all(d);
    }
}
