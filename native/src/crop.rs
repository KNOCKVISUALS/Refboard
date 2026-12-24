//! Geometry for non-destructive crop & flip.
//!
//! A crop is stored on the board item as `[left, top, right, bottom]` fractions of the *source*
//! image. "Display space" is the same thing after flips are applied, i.e. what the user sees.
//! The original file is never touched.

use crate::model::BoardItem;
use eframe::egui::{pos2, vec2, Pos2, Vec2};

pub type Region = [f32; 4];
pub const FULL: Region = [0.0, 0.0, 1.0, 1.0];
const MIN_FRAC: f32 = 0.002;

/// Validate a stored crop. Anything malformed (hand-edited or imported files) means "no crop".
pub fn sane(crop: Option<Region>) -> Region {
    let Some(c) = crop else { return FULL };
    if c.iter().any(|v| !v.is_finite()) {
        return FULL;
    }
    let c = c.map(|v| v.clamp(0.0, 1.0));
    if c[2] - c[0] < MIN_FRAC || c[3] - c[1] < MIN_FRAC {
        return FULL;
    }
    c
}

pub fn is_cropped(item: &BoardItem) -> bool {
    sane(item.crop) != FULL
}

/// The part of the source image the item shows: its crop, further trimmed when in Fill mode.
pub fn visible_region(item: &BoardItem, src: Vec2) -> Region {
    let [l, t, r, b] = sane(item.crop);
    if item.fit.as_deref() != Some("cover") {
        return [l, t, r, b];
    }
    let have = ((r - l) * src.x.max(1.0)) / ((b - t) * src.y.max(1.0));
    let want = item.w.max(1.0) / item.h.max(1.0);
    if have > want {
        let trim = (r - l) * (1.0 - want / have) * 0.5;
        [l + trim, t, r - trim, b]
    } else {
        let trim = (b - t) * (1.0 - have / want) * 0.5;
        [l, t + trim, r, b - trim]
    }
}

/// Source space <-> display space (its own inverse).
pub fn mirror(r: Region, flip_h: bool, flip_v: bool) -> Region {
    let [l, t, rr, b] = r;
    let (l, rr) = if flip_h { (1.0 - rr, 1.0 - l) } else { (l, rr) };
    let (t, b) = if flip_v { (1.0 - b, 1.0 - t) } else { (t, b) };
    [l, t, rr, b]
}

/// Texture coordinates for the four corners (tl, tr, br, bl) of a quad showing `region`.
pub fn corner_uvs(region: Region, flip_h: bool, flip_v: bool) -> [Pos2; 4] {
    let [l, t, r, b] = region;
    let (l, r) = if flip_h { (r, l) } else { (l, r) };
    let (t, b) = if flip_v { (b, t) } else { (t, b) };
    [pos2(l, t), pos2(r, t), pos2(r, b), pos2(l, b)]
}

/// Source-image coordinate (0..1) under a point given as a fraction of the item's own box.
pub fn source_uv(item: &BoardItem, src: Vec2, frac: Pos2) -> Pos2 {
    let [tl, _, br, _] = corner_uvs(visible_region(item, src), item.flip_h, item.flip_v);
    pos2(tl.x + (br.x - tl.x) * frac.x, tl.y + (br.y - tl.y) * frac.y)
}

fn rotate(v: Vec2, deg: f32) -> Vec2 {
    let (s, c) = deg.to_radians().sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// Where the whole, uncropped image would sit on the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub center: Pos2,
    pub size: Vec2,
    pub rotation: f32,
}

impl Frame {
    pub fn of(item: &BoardItem, src: Vec2) -> (Self, Region) {
        let shown = mirror(visible_region(item, src), item.flip_h, item.flip_v);
        let [l, t, r, b] = shown;
        let size = vec2(item.w / (r - l), item.h / (b - t));
        let off = vec2((0.5 - (l + r) * 0.5) * size.x, (0.5 - (t + b) * 0.5) * size.y);
        let c = pos2(item.x + item.w * 0.5, item.y + item.h * 0.5);
        (Self { center: c + rotate(off, item.rotation), size, rotation: item.rotation }, shown)
    }

    /// World-space centre and size of a display-space region.
    pub fn place(&self, shown: Region) -> (Pos2, Vec2) {
        let [l, t, r, b] = shown;
        let off = vec2(((l + r) * 0.5 - 0.5) * self.size.x, ((t + b) * 0.5 - 0.5) * self.size.y);
        let size = vec2((r - l) * self.size.x, (b - t) * self.size.y);
        (self.center + rotate(off, self.rotation), size)
    }

    /// Crop `item` to a display-space region without moving a single visible pixel.
    pub fn apply(&self, item: &mut BoardItem, shown: Region) {
        let (c, size) = self.place(shown);
        item.w = size.x;
        item.h = size.y;
        item.x = c.x - size.x * 0.5;
        item.y = c.y - size.y * 0.5;
        let near_full = shown.iter().zip(FULL).all(|(a, b)| (a - b).abs() < 1e-4);
        item.crop = (!near_full).then(|| mirror(shown, item.flip_h, item.flip_v));
    }

    /// World point -> display-space coordinate of the full image.
    pub fn to_uv(&self, p: Pos2) -> Pos2 {
        let l = rotate(p - self.center, -self.rotation);
        pos2(l.x / self.size.x.max(1e-3) + 0.5, l.y / self.size.y.max(1e-3) + 0.5)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grip {
    /// -1 = left/top edge, 1 = right/bottom edge, 0 = that axis is not being dragged.
    pub x: i8,
    pub y: i8,
}

pub const MOVE: Grip = Grip { x: 0, y: 0 };

/// Drag a crop margin (or the whole window with [`MOVE`]) by `d`, staying inside the image.
/// `min` is the smallest allowed region; `lock` keeps the starting proportions on corner drags.
pub fn drag(start: Region, grip: Grip, d: Vec2, min: Vec2, lock: bool) -> Region {
    let [mut l, mut t, mut r, mut b] = start;
    if grip == MOVE {
        let dx = d.x.clamp(-l, 1.0 - r);
        let dy = d.y.clamp(-t, 1.0 - b);
        return [l + dx, t + dy, r + dx, b + dy];
    }
    let min = vec2(min.x.min(r - l), min.y.min(b - t));
    match grip.x {
        -1 => l = (l + d.x).clamp(0.0, r - min.x),
        1 => r = (r + d.x).clamp(l + min.x, 1.0),
        _ => {}
    }
    match grip.y {
        -1 => t = (t + d.y).clamp(0.0, b - min.y),
        1 => b = (b + d.y).clamp(t + min.y, 1.0),
        _ => {}
    }
    if lock && grip.x != 0 && grip.y != 0 {
        let (w0, h0) = (start[2] - start[0], start[3] - start[1]);
        let k = ((r - l) / w0).min((b - t) / h0).max(min.x / w0).max(min.y / h0);
        if grip.x < 0 { l = r - w0 * k } else { r = l + w0 * k }
        if grip.y < 0 { t = b - h0 * k } else { b = t + h0 * k }
    }
    [l, t, r, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> BoardItem {
        BoardItem::new("image", 100.0, 50.0, 400.0, 300.0)
    }
    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.02
    }
    const SRC: Vec2 = vec2(800.0, 600.0);

    /// World position of a source pixel must not change when cropping.
    fn world_of(it: &BoardItem, src_uv: Pos2) -> Pos2 {
        let (f, _) = Frame::of(it, SRC);
        let u = if it.flip_h { 1.0 - src_uv.x } else { src_uv.x };
        let v = if it.flip_v { 1.0 - src_uv.y } else { src_uv.y };
        f.center + rotate(vec2((u - 0.5) * f.size.x, (v - 0.5) * f.size.y), it.rotation)
    }

    #[test]
    fn crop_keeps_pixels_in_place_and_reset_restores_original() {
        for rot in [0.0, 37.0, 90.0, -120.0] {
            for (fh, fv) in [(false, false), (true, false), (false, true), (true, true)] {
                let mut it = item();
                it.rotation = rot;
                it.flip_h = fh;
                it.flip_v = fv;
                let orig = it.clone();
                let before = world_of(&it, pos2(0.4, 0.45));
                let (f, shown) = Frame::of(&it, SRC);
                assert_eq!(shown, FULL);
                f.apply(&mut it, [0.1, 0.2, 0.7, 0.9]);
                assert!(close(it.w, 240.0) && close(it.h, 210.0));
                let after = world_of(&it, pos2(0.4, 0.45));
                assert!((before - after).length() < 0.05, "{before:?} {after:?}");
                let (f2, shown2) = Frame::of(&it, SRC);
                assert!(shown2.iter().zip([0.1, 0.2, 0.7, 0.9]).all(|(a, b)| (a - b).abs() < 1e-4));
                f2.apply(&mut it, FULL);
                assert!(it.crop.is_none());
                assert!(close(it.x, orig.x) && close(it.y, orig.y) && close(it.w, orig.w) && close(it.h, orig.h));
            }
        }
    }

    #[test]
    fn cover_trims_inside_the_crop() {
        let mut it = item();
        it.fit = Some("cover".into());
        it.w = 300.0;
        it.h = 300.0;
        let r = visible_region(&it, SRC);
        assert!(close(r[0], 0.125) && close(r[2], 0.875) && r[1] == 0.0 && r[3] == 1.0);
        it.crop = Some([0.5, 0.0, 1.0, 1.0]);
        let r = visible_region(&it, SRC); // 400x600 source region into a square
        assert!(close(r[0], 0.5) && close(r[2], 1.0) && close(r[3] - r[1], 2.0 / 3.0));
    }

    #[test]
    fn flips_sample_the_mirrored_pixel() {
        let mut it = item();
        it.crop = Some([0.0, 0.0, 0.5, 1.0]);
        assert!(close(source_uv(&it, SRC, pos2(0.0, 0.0)).x, 0.0));
        it.flip_h = true;
        assert!(close(source_uv(&it, SRC, pos2(0.0, 0.0)).x, 0.5));
        assert!(close(source_uv(&it, SRC, pos2(1.0, 0.0)).x, 0.0));
    }

    #[test]
    fn malformed_crops_are_ignored() {
        for c in [[0.5, 0.5, 0.5, 0.5], [0.9, 0.0, 0.1, 1.0], [f32::NAN, 0.0, 1.0, 1.0]] {
            assert_eq!(sane(Some(c)), FULL);
        }
        assert_eq!(sane(Some([-1.0, 0.0, 5.0, 1.0])), FULL);
    }

    #[test]
    fn drag_stays_inside_and_respects_minimum() {
        let min = vec2(0.05, 0.05);
        let s = [0.2, 0.2, 0.8, 0.8];
        assert_eq!(drag(s, Grip { x: -1, y: 0 }, vec2(-9.0, 9.0), min, false), [0.0, 0.2, 0.8, 0.8]);
        let r = drag(s, Grip { x: 1, y: 1 }, vec2(-9.0, -9.0), min, false);
        assert!(close(r[2] - r[0], 0.05) && close(r[3] - r[1], 0.05));
        let m = drag(s, MOVE, vec2(9.0, -9.0), min, false);
        assert!(close(m[0], 0.4) && close(m[2], 1.0) && close(m[1], 0.0) && close(m[3], 0.6));
        let k = drag(s, Grip { x: 1, y: 1 }, vec2(-0.3, 0.0), min, true);
        assert!(close((k[2] - k[0]) / (k[3] - k[1]), 1.0));
    }
}
