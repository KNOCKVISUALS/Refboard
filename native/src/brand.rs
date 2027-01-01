use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub const TAGLINE: &str = "Your references, pinned up while you work.";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Inks {
    coral: Color32,
    note: Color32,
    back: Color32,
}

const ON_DARK: Inks = Inks { coral: Color32::from_rgb(0xEA, 0x55, 0x2F), note: Color32::from_rgb(0xF7, 0xB5, 0x3E), back: Color32::from_rgb(0xE0, 0x93, 0x1F) };
const ON_LIGHT: Inks = Inks { coral: Color32::from_rgb(0xD6, 0x3E, 0x1A), note: Color32::from_rgb(0xE2, 0x87, 0x0C), back: Color32::from_rgb(0xB5, 0x64, 0x1B) };
pub const PAPER: Color32 = Color32::from_rgb(0xFF, 0xF4, 0xE6);
#[cfg(test)]
pub const INK: Color32 = Color32::from_rgb(0x1C, 0x1D, 0x21);

struct Grid {
    l: f32,
    stem_r: f32,
    bowl_l: f32,
    r: f32,
    t: f32,
    bowl_b: f32,
    note_t: f32,
    b: f32,
    size: f32,
}

impl Grid {
    fn new(px: f32) -> Self {
        let k = |v: f32| {
            let v = v * px / 24.0;
            if px < 72.0 { v.round() } else { v }
        };
        Self { l: k(1.8), stem_r: k(8.6), bowl_l: k(10.0), r: k(22.2), t: k(1.8), bowl_b: k(12.3), note_t: k(13.7), b: k(22.2), size: px }
    }

    fn unit(&self) -> f32 {
        self.size / 24.0
    }
}

pub fn rounded(corners: &[(f32, f32, f32)]) -> Vec<Pos2> {
    let n = corners.len();
    let mut out = Vec::new();
    for i in 0..n {
        let at = |j: usize| pos2(corners[j % n].0, corners[j % n].1);
        let (c, radius) = (at(i), corners[i].2);
        let (a, b) = ((at(i + n - 1) - c).normalized(), (at(i + 1) - c).normalized());
        let half = (a.dot(b).clamp(-1.0, 1.0)).acos() * 0.5;
        if radius < 0.01 {
            out.push(c);
            continue;
        }
        let centre = c + (a + b).normalized() * (radius / half.sin());
        let d = radius / half.tan();
        let (from, to) = (c + a * d - centre, c + b * d - centre);
        let start = from.angle();
        let turn = (to.angle() - start + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let steps = ((turn.abs() * radius.max(2.0)).sqrt() * 3.0).ceil().clamp(3.0, 24.0) as usize;
        out.extend((0..=steps).map(|s| centre + Vec2::angled(start + turn * s as f32 / steps as f32) * radius));
    }
    out
}

impl Inks {
    fn now() -> Self {
        let t = crate::theme::th().lightness();
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        let c = |a: Color32, b: Color32| Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()));
        Self { coral: c(ON_DARK.coral, ON_LIGHT.coral), note: c(ON_DARK.note, ON_LIGHT.note), back: c(ON_DARK.back, ON_LIGHT.back) }
    }
}

fn land(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * x * x * x + 1.4 * x * x
}

fn tiles(px: f32, t: f32, inks: Inks) -> Vec<(Vec<Pos2>, Color32)> {
    let g = Grid::new(px);
    let u = g.unit();
    let round = (1.5 * u).max(0.8);
    let mut out = Vec::with_capacity(5);
    let mut put = |mut pts: Vec<Pos2>, col: Color32, p: f32, from: Vec2, tilt: f32| {
        if p <= 0.0 {
            return;
        }
        if p != 1.0 {
            let c = Rect::from_points(&pts).center();
            let (s, k) = (tilt * (1.0 - p)).sin_cos();
            let size = 0.6 + 0.4 * p;
            for q in &mut pts {
                let d = (*q - c) * size;
                *q = c + vec2(d.x * k - d.y * s, d.x * s + d.y * k) + from * u * (1.0 - p);
            }
        }
        out.push((pts, col));
    };

    let stem = rounded(&[(g.l, g.t, round), (g.stem_r, g.t, round), (g.stem_r, g.b, round), (g.l, g.b, round)]);
    put(stem, inks.coral, land(t, 0.0, 0.42), vec2(-3.0, -9.0), -0.35);

    let h = (g.bowl_b - g.t) * 0.5;
    let bowl = rounded(&[(g.bowl_l, g.t, round), (g.r, g.t, h - 0.01), (g.r, g.bowl_b, h - 0.01), (g.bowl_l, g.bowl_b, round)]);
    put(bowl, inks.coral, land(t, 0.14, 0.56), vec2(10.0, -4.0), 0.45);

    let peel = ((t - 0.66) / 0.34).clamp(0.0, 1.0);
    let peel = 1.0 - (1.0 - peel).powi(3);
    let p = land(t, 0.28, 0.68);
    let (cut, drop) = ((g.r - g.bowl_l) * 0.60 * peel, (g.b - g.note_t) * 0.80 * peel);
    let small = 0.5 * u;
    let mut note = vec![(g.bowl_l, g.note_t, round)];
    if peel > 0.05 {
        note.extend([(g.r - cut, g.note_t, small), (g.r, g.note_t + drop, small)]);
    } else {
        note.push((g.r, g.note_t, 0.0));
    }
    note.extend([(g.r, g.b, small), (g.bowl_l, g.b, round)]);
    put(rounded(&note), inks.note, p, vec2(6.0, 9.0), -0.5);
    if peel > 0.05 && px >= 28.0 {
        let (a, b) = (pos2(g.r - cut, g.note_t), pos2(g.r, g.note_t + drop));
        let d = (b - a).normalized();
        let v = pos2(g.r, g.note_t) - a;
        let tip = a + d * (2.0 * v.dot(d)) - v;
        put(rounded(&[(a.x, a.y, small * 0.6), (b.x, b.y, small * 0.6), (tip.x, tip.y, round * 0.7)]), inks.back, 1.0, Vec2::ZERO, 0.0);
    }

    let pin = land(t, 0.52, 0.86);
    if pin > 0.0 {
        let mut c = pos2(g.r - h, g.t + h);
        let mut r = 2.1 * u;
        if px < 30.0 {
            c.x = (c.x - c.y).round() + c.y;
            r = r.max(1.45);
        }
        c.y -= 7.0 * u * (1.0 - pin);
        r *= 0.4 + 0.6 * pin;
        put((0..28).map(|i| c + Vec2::angled(i as f32 / 28.0 * std::f32::consts::TAU) * r).collect(), PAPER, 1.0, Vec2::ZERO, 0.0);
    }
    out
}

pub fn mark(p: &Painter, r: Rect, t: f32) {
    paint_mark(p, r, t, false);
}
pub fn watermark(p: &Painter, right: Pos2, h: f32) {
    let start = right - vec2(wordmark_width(h), 0.);
    paint_mark(p, Rect::from_center_size(start - vec2(h, 0.), Vec2::splat(h * 1.35)), 1., true);
    wordmark(p, start, h, Color32::WHITE);
}
fn paint_mark(p: &Painter, r: Rect, t: f32, white: bool) {
    let ppp = p.ctx().pixels_per_point();
    let px = r.width().min(r.height()) * ppp;
    let (px, snap) = if t >= 1.0 && px < 72.0 { (px.round(), true) } else { (px, false) };
    let o = r.center() - Vec2::splat(px / ppp * 0.5);
    let o = if snap { pos2((o.x * ppp).round() / ppp, (o.y * ppp).round() / ppp) } else { o };
    for (pts, col) in tiles(px, t, Inks::now()) {
        p.add(Shape::convex_polygon(
            pts.into_iter().map(|q| o + q.to_vec2() / ppp).collect(),
            if white { Color32::WHITE } else { col },
            Stroke::NONE,
        ));
    }
}

const CAP: f32 = 0.70;
const X: f32 = 0.50;
const WEIGHT: f32 = 0.108;

enum Line {
    Open(Vec<Pos2>),
    Ring(Vec<Pos2>),
    Solid(Vec<Pos2>),
}

fn letters() -> (Vec<Line>, f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    const H: f32 = WEIGHT * 0.5;
    const GAP: f32 = 0.088;
    const R: f32 = (X + 0.016) * 0.5 - H;
    let mut out: Vec<Line> = Vec::new();
    let mut x = 0.0_f32;
    let arc = |c: Pos2, rx: f32, ry: f32, a: f32, b: f32| -> Vec<Pos2> {
        let n = ((b - a).abs() * 9.0).ceil() as usize;
        (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).map(|t| pos2(c.x + rx * t.cos(), c.y + ry * t.sin())).collect()
    };
    let mid = -X * 0.5;

    for ch in "Refboard".chars() {
        match ch {
            'R' => {
                let (r, top) = ((CAP - 0.30 - H) * 0.5 + 0.002, -CAP + H);
                let bend = x + 0.265;
                let mut bowl = vec![pos2(x + H, 0.0), pos2(x + H, top)];
                bowl.extend(arc(pos2(bend, top + r), r, r, -FRAC_PI_2, FRAC_PI_2));
                bowl.push(pos2(x + H, top + 2.0 * r));
                out.push(Line::Open(bowl));
                let (a, b, top, w) = (x + 0.165, x + 0.35, top + 2.0 * r, WEIGHT * 1.24);
                out.push(Line::Solid(vec![pos2(a, top), pos2(a + w, top), pos2(b + w, 0.0), pos2(b, 0.0)]));
                x += 0.485 + GAP * 0.55;
            }
            'e' => {
                let c = pos2(x + H + R, mid);
                let mut e = vec![pos2(c.x - R, c.y + 0.012), pos2(c.x + R, c.y + 0.012)];
                e.extend(arc(c, R, R, -0.02, -2.0 * PI + 0.86));
                out.push(Line::Open(e));
                x += 2.0 * (R + H) + GAP * 0.55;
            }
            'f' => {
                let s = x + 0.115;
                let r = 0.135;
                let mut f = vec![pos2(s, 0.0)];
                f.extend(arc(pos2(s + r, -CAP - 0.02 + H + r), r, r, PI, PI + FRAC_PI_2));
                f.push(pos2(s + r + 0.045, -CAP - 0.02 + H));
                out.push(Line::Open(f));
                out.push(Line::Open(vec![pos2(x, -X + H), pos2(s + r + 0.03, -X + H)]));
                x = s + r + 0.045 + GAP * 1.05;
            }
            'b' => {
                out.push(Line::Open(vec![pos2(x + H, 0.0), pos2(x + H, -CAP - 0.03)]));
                out.push(Line::Ring(arc(pos2(x + H + R, mid), R, R, 0.0, 2.0 * PI - 0.12)));
                x += 2.0 * (R + H) + GAP * 0.8;
            }
            'o' => {
                out.push(Line::Ring(arc(pos2(x + H + R, mid), R, R, 0.0, 2.0 * PI - 0.12)));
                x += 2.0 * (R + H) + GAP * 0.8;
            }
            'a' | 'd' => {
                let s = x + H + 2.0 * R;
                out.push(Line::Open(vec![pos2(s, 0.0), pos2(s, if ch == 'd' { -CAP - 0.03 } else { -X })]));
                out.push(Line::Ring(arc(pos2(x + H + R, mid), R, R, 0.0, 2.0 * PI - 0.12)));
                x = s + H + GAP * if ch == 'd' { 0.0 } else { 1.3 };
            }
            _ => {
                out.push(Line::Open(vec![pos2(x + H, 0.0), pos2(x + H, -X)]));
                let r = 0.20;
                let mut arm = arc(pos2(x + H + r, -X - 0.008 + H + r), r, r, PI, 1.5 * PI);
                arm.push(pos2(x + H + r + 0.035, -X - 0.008 + H));
                out.push(Line::Open(arm));
                x += H + r + 0.035 + GAP * 0.55;
            }
        }
    }
    (out, x)
}

pub fn wordmark_width(height: f32) -> f32 {
    letters().1 * height
}

pub fn wordmark(p: &Painter, left_center: Pos2, height: f32, color: Color32) -> Rect {
    let (lines, w) = letters();
    let ppp = p.ctx().pixels_per_point();
    let base = ((left_center.y + CAP * 0.5 * height) * ppp).round() / ppp;
    let st = Stroke::new(WEIGHT * height, color);
    let at = |pts: Vec<Pos2>| pts.iter().map(|q| pos2(left_center.x + q.x * height, base + q.y * height)).collect::<Vec<_>>();
    for l in lines {
        p.add(match l {
            Line::Open(q) => Shape::line(at(q), st),
            Line::Ring(q) => Shape::closed_line(at(q), st),
            Line::Solid(q) => Shape::convex_polygon(at(q), color, Stroke::NONE),
        });
    }
    Rect::from_center_size(left_center + vec2(w * height * 0.5, 0.0), vec2(w * height, height))
}

#[cfg(test)]
mod assets {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::io::Cursor;

    fn inside(poly: &[Pos2], p: Pos2) -> bool {
        let mut hit = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[j]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                hit = !hit;
            }
            j = i;
        }
        hit
    }

    fn fill(img: &mut RgbaImage, area: Rect, col: Color32, hit: impl Fn(Pos2) -> bool) {
        const N: i32 = 8;
        let (w, h) = (img.width() as f32, img.height() as f32);
        let (x0, y0) = (area.min.x.floor().max(0.0) as u32, area.min.y.floor().max(0.0) as u32);
        let (x1, y1) = (area.max.x.ceil().min(w) as u32, area.max.y.ceil().min(h) as u32);
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
            let n = (0..N * N)
                .filter(|i| hit(pos2(x as f32 + ((i % N) as f32 + 0.5) / N as f32, y as f32 + ((i / N) as f32 + 0.5) / N as f32)))
                .count();
            if n == 0 {
                continue;
            }
            let a = n as f32 / (N * N) as f32;
            let Rgba([r, g, b, under]) = *img.get_pixel(x, y);
            let ua = under as f32 / 255.0;
            let oa = a + ua * (1.0 - a);
            let mix = |over: u8, below: u8| ((over as f32 * a + below as f32 * ua * (1.0 - a)) / oa).round() as u8;
            img.put_pixel(x, y, Rgba([mix(col.r(), r), mix(col.g(), g), mix(col.b(), b), (oa * 255.0).round() as u8]));
        }
    }

    fn poly(img: &mut RgbaImage, pts: &[Pos2], col: Color32) {
        fill(img, Rect::from_points(pts), col, |p| inside(pts, p));
    }

    pub fn draw_mark(img: &mut RgbaImage, at: Vec2, px: f32, t: f32) {
        draw_mark_in(img, at, px, t, ON_DARK);
    }

    fn draw_mark_in(img: &mut RgbaImage, at: Vec2, px: f32, t: f32, inks: Inks) {
        for (pts, col) in tiles(px, t, inks) {
            poly(img, &pts.iter().map(|q| *q + at).collect::<Vec<_>>(), col);
        }
    }

    pub fn draw_wordmark(img: &mut RgbaImage, at: Pos2, size: f32, col: Color32) -> f32 {
        let (lines, w) = letters();
        let half = WEIGHT * size * 0.5;
        for l in lines {
            let (q, ring) = match l {
                Line::Open(q) => (q, false),
                Line::Ring(q) => (q, true),
                Line::Solid(q) => {
                    poly(img, &q.iter().map(|q| at + q.to_vec2() * size).collect::<Vec<_>>(), col);
                    continue;
                }
            };
            let n = q.len();
            let q: Vec<Pos2> = q.iter().map(|q| at + q.to_vec2() * size).collect();
            let sides: Vec<(Pos2, Pos2)> = (0..n)
                .map(|i| {
                    let next = if i + 1 < n { i + 1 } else if ring { 0 } else { i };
                    let prev = if i > 0 { i - 1 } else if ring { n - 1 } else { 0 };
                    let (a, b) = ((q[i] - q[prev]).normalized(), (q[next] - q[i]).normalized());
                    let (a, b) = (if a == Vec2::ZERO { b } else { a }.rot90(), if b == Vec2::ZERO { a } else { b }.rot90());
                    let m = (a + b) / (1.0 + a.dot(b)) * half;
                    (q[i] + m, q[i] - m)
                })
                .collect();
            let quads: Vec<[Pos2; 4]> = (0..if ring { n } else { n - 1 })
                .map(|i| {
                    let (a, b) = (sides[i], sides[(i + 1) % n]);
                    [a.0, b.0, b.1, a.1]
                })
                .collect();
            let area = quads.iter().fold(Rect::NOTHING, |r, k| r.union(Rect::from_points(k)));
            fill(img, area, col, |p| quads.iter().any(|k| inside(k, p)));
        }
        w * size
    }

    pub fn icon(px: u32) -> RgbaImage {
        let mut img = RgbaImage::new(px, px);
        draw_mark(&mut img, Vec2::ZERO, px as f32, 1.0);
        img
    }

    fn mac_icon() -> RgbaImage {
        const PX: f32 = 1024.0;
        let mut img = RgbaImage::new(PX as u32, PX as u32);
        let plate = Rect::from_center_size(pos2(PX, PX) * 0.5, Vec2::splat(824.0));
        let core = plate.shrink(185.0);
        fill(&mut img, plate, INK, |p| (p - core.clamp(p)).length() < 185.0);
        let side = 600.0;
        draw_mark(&mut img, Vec2::splat((PX - side) * 0.5), side, 1.0);
        img
    }

    fn ico(sizes: &[u32]) -> Vec<u8> {
        let mut head = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        let mut body = Vec::new();
        for &px in sizes {
            let img = icon(px);
            let data = if px > 48 { png(&img) } else { dib(&img) };
            head.extend([px as u8, px as u8, 0, 0, 1, 0, 32, 0]);
            head.extend((data.len() as u32).to_le_bytes());
            head.extend((6 + 16 * sizes.len() as u32 + body.len() as u32).to_le_bytes());
            body.extend(data);
        }
        head.extend(body);
        head
    }

    fn png(img: &RgbaImage) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn dib(img: &RgbaImage) -> Vec<u8> {
        let (w, h) = img.dimensions();
        let mut out = Vec::new();
        for v in [40, w, h * 2, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        for (x, y) in (0..h).rev().flat_map(|y| (0..w).map(move |x| (x, y))) {
            let [r, g, b, a] = img.get_pixel(x, y).0;
            out.extend([b, g, r, a]);
        }
        for y in (0..h).rev() {
            let mut row = vec![0u8; (w as usize).div_ceil(32) * 4];
            for x in (0..w).filter(|x| img.get_pixel(*x, y)[3] < 128) {
                row[x as usize / 8] |= 0x80 >> (x % 8);
            }
            out.extend(row);
        }
        out
    }

    fn wizard_large(ground: Color32, ink: Color32) -> RgbaImage {
        let (w, h) = (410u32, 797u32);
        let mut img = RgbaImage::from_pixel(w, h, Rgba([ground.r(), ground.g(), ground.b(), 255]));
        let dots = lerp(ground, ink, 0.13);
        for (x, y) in (0..32).flat_map(|y| (0..17).map(move |x| (x, y))) {
            let c = pos2(13.0 + x as f32 * 24.0, 26.0 + y as f32 * 24.0);
            if (640.0..716.0).contains(&c.y) && c.x < 330.0 {
                continue;
            }
            fill(&mut img, Rect::from_center_size(c, Vec2::splat(6.0)), dots, |p| (p - c).length() < 1.7);
        }
        draw_mark(&mut img, vec2(33.0, 196.0), 310.0, 1.0);
        draw_wordmark(&mut img, pos2(56.0, 700.0), 62.0, ink);
        img
    }

    fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
        Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
    }

    #[test]
    fn the_mark_stands_out_in_every_theme() {
        use crate::theme::{tests::contrast, THEMES};
        for t in THEMES {
            crate::theme::set(*t);
            let inks = Inks::now();
            assert_eq!(inks, if t.light { ON_LIGHT } else { ON_DARK }, "{}", t.id);
            assert!(contrast(PAPER, inks.coral) >= 3.0);
            for bg in [t.chrome, t.elevated, t.well, t.board] {
                assert!(contrast(inks.coral, bg) >= 2.9, "{}: the stem on {bg:?}", t.id);
                assert!(contrast(inks.note, bg) >= 1.8, "{}: the note on {bg:?}", t.id);
            }
        }
    }

    fn sheet_output(name: &str) -> std::path::PathBuf {
        let path = std::env::var_os("BRAND_SHEET").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::env::var_os("REFBOARD_BRAND_OUTPUT").map(std::path::PathBuf::from).unwrap_or_default().join(name));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        path
    }

    #[test]
    #[ignore]
    fn brand_assets() {
        let dir = std::env::var_os("REFBOARD_BRAND_OUTPUT").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"));
        std::fs::create_dir_all(&dir).unwrap();
        icon(256).save(dir.join("icon.png")).unwrap();
        mac_icon().save(dir.join("icon-mac.png")).unwrap();
        std::fs::write(dir.join("icon.ico"), ico(&[16, 20, 24, 32, 36, 40, 48, 64, 128, 256])).unwrap();
        wizard_large(INK, PAPER).save(dir.join("wizard.png")).unwrap();
        icon(138).save(dir.join("wizard-small.png")).unwrap();
    }

    #[test]
    #[ignore]
    fn brand_sheet() {
        let mut s = RgbaImage::from_fn(1500, 1000, |_, y| {
            let c = if y < 500 { INK } else { Color32::from_rgb(0xF4, 0xF3, 0xF0) };
            Rgba([c.r(), c.g(), c.b(), 255])
        });
        for (row, ink, inks) in [(0.0, PAPER, ON_DARK), (500.0, INK, ON_LIGHT)] {
            draw_mark_in(&mut s, vec2(30.0, row + 30.0), 256.0, 1.0, inks);
            let mut x = 320.0;
            for px in [16.0, 20.0, 24.0, 32.0, 40.0, 48.0, 64.0] {
                draw_mark_in(&mut s, vec2(x, row + 40.0), px, 1.0, inks);
                x += px + 20.0;
            }
            for (i, px) in [16u32, 24, 32].into_iter().enumerate() {
                let one = icon(px);
                let k = 192 / px;
                for (x, y, c) in one.enumerate_pixels() {
                    let a = c[3] as f32 / 255.0;
                    for (dx, dy) in (0..k).flat_map(|y| (0..k).map(move |x| (x, y))) {
                        let q = s.get_pixel_mut(320 + i as u32 * 210 + x * k + dx, row as u32 + 130 + y * k + dy);
                        for n in 0..3 {
                            q[n] = (c[n] as f32 * a + q[n] as f32 * (1.0 - a)) as u8;
                        }
                    }
                }
            }
            draw_wordmark(&mut s, pos2(30.0, row + 440.0), 150.0, ink);
            draw_wordmark(&mut s, pos2(760.0, row + 400.0), 48.0, ink);
            draw_wordmark(&mut s, pos2(760.0, row + 440.0), 20.0, ink);
            for i in 0..6u32 {
                let t = (i + 1) as f32 / 6.0;
                draw_mark_in(&mut s, vec2(990.0 + (i % 3) as f32 * 160.0, row + 40.0 + (i / 3) as f32 * 160.0), 110.0, t, inks);
            }
        }
        s.save(sheet_output("brand-sheet.png")).unwrap();
    }

    fn paint_egui(size: Vec2, ppp: f32, ground: Color32, draw: impl Fn(&Painter)) -> RgbaImage {
        let ctx = eframe::egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        let input = || eframe::egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
        let _ = ctx.run(input(), |_| {});
        let out = ctx.run(input(), |c| draw(&c.layer_painter(eframe::egui::LayerId::background())));
        let mut img = RgbaImage::from_pixel((size.x * ppp) as u32, (size.y * ppp) as u32, Rgba([ground.r(), ground.g(), ground.b(), 255]));
        for prim in ctx.tessellate(out.shapes, ppp) {
            let eframe::egui::epaint::Primitive::Mesh(m) = prim.primitive else { continue };
            for t in m.indices.chunks(3) {
                let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
                let q = v.map(|v| (v.pos.to_vec2() * ppp).to_pos2());
                let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                let area = cross(q[0], q[1], q[2]);
                if area.abs() < 1e-6 {
                    continue;
                }
                let r = Rect::from_points(&q);
                let (iw, ih) = img.dimensions();
                for (x, y) in (r.min.y.max(0.0) as u32..(r.max.y.ceil() as u32).min(ih))
                    .flat_map(|y| (r.min.x.max(0.0) as u32..(r.max.x.ceil() as u32).min(iw)).map(move |x| (x, y)))
                {
                    let c = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let w = [cross(q[1], q[2], c) / area, cross(q[2], q[0], c) / area, cross(q[0], q[1], c) / area];
                    if w.iter().all(|w| *w >= 0.0) {
                        let ch = |f: fn(&Color32) -> u8| (0..3).map(|i| f(&v[i].color) as f32 * w[i]).sum::<f32>();
                        let (cr, cg, cb, ca) = (ch(Color32::r), ch(Color32::g), ch(Color32::b), ch(Color32::a) / 255.0);
                        let px = img.get_pixel_mut(x, y);
                        for (n, s) in [cr, cg, cb].into_iter().enumerate() {
                            px[n] = (s + px[n] as f32 * (1.0 - ca)).round().min(255.0) as u8;
                        }
                    }
                }
            }
        }
        img
    }

    #[test]
    #[ignore]
    fn icon_sheet() {
        use crate::icons::{self, Icon::{self, *}};
        const ALL: &[Icon] = &[
            Canvas, Moodboard, Plus, Minus, Sidebar, PanelTop, Pin, WinMin, WinMax, WinClose, ChevronDown, Pointer, Hand, Heading, Type,
            Sticky, Swatch, Section, Square, Arrow, Fit, Target, Copy, Trash, Lock, Unlock, Undo, Redo, RotateCw, RotateCcw, BringFront, SendBack,
            Group, Ungroup, AlignLeft, AlignCenterH, AlignRight, AlignTop, AlignCenterV, AlignBottom, DistH, DistV, Maximize, Palette,
            Shuffle, Link, X, Bold, Italic, Underline, Strikethrough, BulletList, Crop, FlipH, FlipV, Contrast, Eyedropper, ClickThrough,
            Pack, AutoArrange, Grid, Rows, Columns, Export, Folder, Search, Whiteboard, Brush, Zoom, Highlighter, Eraser, Ellipse,
        ];
        let img = paint_egui(vec2(360.0, 168.0), 1.5, INK, |p| {
            for (i, icon) in ALL.iter().enumerate() {
                let c = pos2(12.0 + (i % 15) as f32 * 24.0, 12.0 + (i / 15) as f32 * 24.0);
                icons::draw(p, Rect::from_center_size(c, Vec2::splat(14.0)), *icon, Color32::from_gray(225));
            }
            mark(p, Rect::from_min_size(pos2(8.0, 128.0), Vec2::splat(16.0)), 1.0);
            mark(p, Rect::from_min_size(pos2(32.0, 124.0), Vec2::splat(24.0)), 1.0);
            mark(p, Rect::from_min_size(pos2(64.0, 120.0), Vec2::splat(44.0)), 1.0);
            wordmark(p, pos2(116.0, 142.0), 30.0, PAPER);
            wordmark(p, pos2(260.0, 142.0), 14.0, PAPER);
        });
        let out = image::imageops::resize(&img, img.width() * 3, img.height() * 3, image::imageops::FilterType::Nearest);
        out.save(sheet_output("icon-sheet.png")).unwrap();
    }
}
