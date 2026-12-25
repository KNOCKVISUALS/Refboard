//! Lined paper, a note style: the look, hover and handwriting of "serious-falcon-89" by Yaya12085
//! on Uiverse.io (MIT), redrawn for the canvas. Sizes below are its CSS values in board units at
//! its 20 px text size; a note with larger or smaller text scales the whole sheet with it.

use super::*;
use eframe::egui::{emath::GuiRounding, epaint::Mesh, FontFamily, Shape};

pub(super) const TONE: &str = "lined";
pub(super) const SIZE: Vec2 = vec2(300.0, 200.0);
/// Distance between two rules.
const PITCH: f32 = 19.2;
const RULE: f32 = 1.6;
const RADIUS: f32 = 10.0;
const MARGIN_X: f32 = 52.8;
const PAD_LEFT: f32 = 72.0;
const PAD_RIGHT: f32 = 8.0;
const PAD_BOTTOM: f32 = 24.0;
const INDENT: f32 = 16.0;
/// Where the first line of writing rests: just above the second rule.
const FIRST_BASELINE: f32 = 2.0 * PITCH - 1.2;
const FONT_PX: f32 = 20.0;
const FAMILY: &str = "note-hand";

const RULE_COLOR: Color32 = Color32::from_rgb(0xCC, 0xCC, 0xCC);
const MARGIN_COLOR: Color32 = Color32::from_rgb(0xDD, 0x88, 0x88);

pub(super) fn is_lined(item: &BoardItem) -> bool {
    item.r#type == "sticky" && item.tone.as_deref() == Some(TONE)
}

fn scale(item: &BoardItem) -> f32 {
    text::base_font(item) / FONT_PX
}

pub(super) fn line_height(fs: f32) -> f32 {
    fs * PITCH / FONT_PX
}

pub(super) fn indent(fs: f32) -> f32 {
    fs * INDENT / FONT_PX
}

/// Left, right, top and bottom padding in board units.
pub(super) fn padding(ctx: &egui::Context, item: &BoardItem) -> [f32; 4] {
    let k = scale(item);
    // Measured at one size, so the text keeps its place on the rules at every zoom.
    let id = FontId::new(FONT_PX, family(ctx));
    let ascent = ctx.fonts(|f| {
        let g = f.layout_no_wrap("x".into(), id, Color32::WHITE);
        g.rows.first().and_then(|r| r.glyphs.first()).map_or(FONT_PX, |g| g.font_ascent - (g.font_height - PITCH) * 0.5)
    });
    [PAD_LEFT * k, PAD_RIGHT * k, (FIRST_BASELINE - ascent) * k, PAD_BOTTOM * k]
}

/// The handwriting font: Comic Sans, which browsers on Windows use for CSS `cursive` and Macs have
/// too. It is read from the system the first time a lined note is on screen; until then, and without it, the normal font is used.
pub(super) fn family(ctx: &egui::Context) -> FontFamily {
    let hand = FontFamily::Name(FAMILY.into());
    if has_family(ctx, &hand) {
        hand
    } else {
        crate::fonts::board(1.0).family
    }
}

fn has_family(ctx: &egui::Context, f: &FontFamily) -> bool {
    ctx.fonts(|fonts| fonts.lock().fonts.definitions().families.contains_key(f))
}

/// Ask for the handwriting font if a lined note needs it. Takes effect on the next frame.
pub(super) fn load_font(ctx: &egui::Context) {
    use std::sync::OnceLock;
    static FONT: OnceLock<Option<Arc<egui::FontData>>> = OnceLock::new();
    let hand = FontFamily::Name(FAMILY.into());
    if has_family(ctx, &hand) {
        return;
    }
    let font = FONT.get_or_init(|| {
        let bytes = ["comic.ttf", "segoepr.ttf", "Inkfree.ttf", "Supplemental/Comic Sans MS.ttf", "Supplemental/Bradley Hand Bold.ttf"].iter().find_map(|n| crate::fonts::system_font(n))?;
        Some(Arc::new(egui::FontData::from_static(bytes)))
    });
    let Some(font) = font else { return };
    let mut defs = ctx.fonts(|f| f.lock().fonts.definitions().clone());
    defs.font_data.insert(FAMILY.into(), font.clone());
    let mut list = vec![FAMILY.to_string()];
    list.extend(defs.families.get(&crate::fonts::board(1.0).family).cloned().unwrap_or_default());
    defs.families.insert(hand, list);
    ctx.set_fonts(defs);
    ctx.request_repaint();
}

/// CSS `ease`, i.e. cubic-bezier(0.25, 0.1, 0.25, 1).
fn css_ease(x: f32) -> f32 {
    let bez = |a: f32, b: f32, t: f32| 3.0 * a * t * (1.0 - t).powi(2) + 3.0 * b * t * t * (1.0 - t) + t.powi(3);
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..16 {
        let m = (lo + hi) * 0.5;
        if bez(0.25, 0.25, m) < x { lo = m } else { hi = m }
    }
    bez(0.1, 1.0, lo)
}

/// 0..1 as the pointer rests on the sheet: its corners settle towards the board.
pub(super) fn hover(ctx: &egui::Context, item: &BoardItem, on: bool) -> f32 {
    css_ease(ctx.animate_bool_with_time(Id::new(("lined", &item.id)), on, motion::secs(0.3)))
}

/// The two soft shadows that make the bottom corners look lifted.
pub(super) fn paint_shadow(p: &Painter, r: Rect, k: f32, rad: f32, hover: f32) {
    const BLUR: f32 = 14.0;
    if r.width() < 24.0 {
        return;
    }
    let (drop, alpha) = (egui::lerp(5.0..=2.0, hover), egui::lerp(0.7..=0.4, hover));
    let half = vec2(r.width() * 0.2, 5.0 * k);
    // Share of a blurred box that covers a point `d` from its middle.
    let cover = |d: f32, half: f32| {
        let edge = |x: f32| {
            let t = (x / (BLUR * k) * 0.5 + 0.5).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        edge(half - d) - edge(-half - d)
    };
    for side in [-1.0_f32, 1.0] {
        let c = pos2(
            if side < 0.0 { r.left() + 15.0 * k + half.x } else { r.right() - 15.0 * k - half.x },
            r.bottom() - 10.0 * k - half.y + drop * k,
        );
        let tilt = (5.0 * side).to_radians();
        let ext = half + Vec2::splat(BLUR * k);
        const NX: u32 = 14;
        const NY: u32 = 8;
        let mut m = Mesh::default();
        for y in 0..=NY {
            for x in 0..=NX {
                let d = vec2(x as f32 / NX as f32 * 2.0 - 1.0, y as f32 / NY as f32 * 2.0 - 1.0) * ext;
                let a = cover(d.x, half.x) * cover(d.y, half.y) * alpha;
                // skew(±5deg) rotate(±5deg)
                let q = text::rotate_about(Pos2::ZERO, d.to_pos2(), tilt).to_vec2();
                let at = c + vec2(q.x + q.y * tilt.tan(), q.y);
                m.colored_vertex(text::rotate_about(r.center(), at, rad), Color32::from_black_alpha((a * 255.0) as u8));
                if x < NX && y < NY {
                    let i = y * (NX + 1) + x;
                    m.add_triangle(i, i + 1, i + NX + 1);
                    m.add_triangle(i + 1, i + NX + 2, i + NX + 1);
                }
            }
        }
        p.add(Shape::mesh(m));
    }
}

/// The sheet itself: rounded corners, ruled lines, red margin. `k` is screen points per CSS pixel.
pub(super) fn paint_sheet(p: &Painter, r: Rect, k: f32, rad: f32, bg: Color32) {
    let radius = (RADIUS * k).min(r.width().min(r.height()) * 0.5);
    p.add(Shape::convex_polygon(text::rounded_quad(r, radius, rad), bg, Stroke::NONE));
    let spin = |x: f32, y: f32| text::rotate_about(r.center(), pos2(x, y), rad);

    let pitch = PITCH * k;
    // Rules thinner than a pixel, or closer than a few, would shimmer; draw them fainter instead.
    let px = 1.0 / p.pixels_per_point();
    let thick = (RULE * k).max(px * 1.5);
    let strength = (RULE * k / thick * 1.4).min(1.0) * ((pitch / px - 2.5) / 3.0).clamp(0.0, 1.0);
    if strength > 0.02 {
        let col = RULE_COLOR.gamma_multiply(strength);
        let clip = p.clip_rect();
        let mut m = Mesh::default();
        for i in 1..=(r.height() / pitch) as usize {
            let mut y = r.top() + i as f32 * pitch;
            if rad == 0.0 {
                if y < clip.top() || y - thick > clip.bottom() {
                    continue;
                }
                y = y.round_to_pixels(p.pixels_per_point());
            }
            // Keep clear of the rounded corners.
            let edge = (y - thick - r.top()).min(r.bottom() - y).max(0.0);
            let cut = (radius - edge).max(0.0);
            let inset = radius - (radius * radius - cut * cut).max(0.0).sqrt();
            let (x0, x1) = (r.left() + inset, r.right() - inset);
            let n = m.vertices.len() as u32;
            for (x, y, c) in [
                (x0, y - thick, Color32::TRANSPARENT),
                (x1, y - thick, Color32::TRANSPARENT),
                (x1, y, col),
                (x0, y, col),
            ] {
                m.colored_vertex(spin(x, y), c);
            }
            m.add_triangle(n, n + 1, n + 2);
            m.add_triangle(n, n + 2, n + 3);
        }
        p.add(Shape::mesh(m));
    }
    let x = r.left() + MARGIN_X * k;
    if x < r.right() - radius && k > 0.12 {
        let w = k.max(px);
        p.line_segment([spin(x, r.top()), spin(x, r.bottom())], Stroke::new(w, MARGIN_COLOR.gamma_multiply((k / w).max(0.45))));
    }
}

/// A round colour button that shows the ruled paper.
pub(super) fn paint_chip(p: &Painter, c: Pos2, radius: f32) {
    for (dy, col) in [(-0.35, RULE_COLOR), (0.05, RULE_COLOR), (0.45, RULE_COLOR)] {
        let y = c.y + dy * radius;
        let half = (radius * radius - (y - c.y).powi(2)).max(0.0).sqrt();
        p.hline(c.x - half..=c.x + half, y, Stroke::new(1.0_f32, col));
    }
    let x = c.x - radius * 0.4;
    let half = (radius * radius * 0.84).sqrt();
    p.vline(x, c.y - half..=c.y + half, Stroke::new(1.0_f32, MARGIN_COLOR));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_curve_is_css_ease() {
        assert!(css_ease(0.0) < 0.001 && css_ease(1.0) > 0.999);
        assert!((css_ease(0.5) - 0.8024).abs() < 0.002);
    }
}
