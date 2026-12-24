//! Interface icons: line art on a 24-unit grid from Solar and Vadivam (`assets/icons.txt`, credited
//! in `THIRD-PARTY-NOTICES.txt`), all drawn at one stroke weight. The window buttons are our own.

use crate::vector::{self, Line};
use eframe::egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Canvas,
    Moodboard,
    Plus,
    Minus,
    Sidebar,
    PanelTop,
    Pin,
    WinMin,
    WinMax,
    WinClose,
    ChevronDown,
    Pointer,
    Hand,
    Heading,
    Type,
    Sticky,
    Swatch,
    Section,
    Square,
    Arrow,
    Fit,
    Target,
    Copy,
    Trash,
    Lock,
    Unlock,
    Undo,
    Redo,
    RotateCw,
    RotateCcw,
    BringFront,
    SendBack,
    Group,
    Ungroup,
    AlignLeft,
    AlignCenterH,
    AlignRight,
    AlignTop,
    AlignCenterV,
    AlignBottom,
    DistH,
    DistV,
    Maximize,
    Palette,
    Shuffle,
    Link,
    X,
    Bold,
    Italic,
    Underline,
    Strikethrough,
    BulletList,
    Crop,
    FlipH,
    FlipV,
    Contrast,
    Eyedropper,
    ClickThrough,
    Pack,
    AutoArrange,
    Grid,
    Rows,
    Columns,
    Export,
    Folder,
    Search,
    Settings,
}

fn s_pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        rect.left() + (x / 24.0) * rect.width(),
        rect.top() + (y / 24.0) * rect.height(),
    )
}

/// Outlined box with its corner radius in grid units.
fn boxed(p: &Painter, r: Rect, (x, y, w, h): (f32, f32, f32, f32), radius: f32, st: Stroke) {
    // egui rounds corner radii to whole points, far too coarse at this size.
    let (x1, y1) = (x + w, y + h);
    let v = crate::brand::rounded(&[(x, y, radius), (x1, y, radius), (x1, y1, radius), (x, y1, radius)]);
    p.add(Shape::closed_line(v.into_iter().map(|q| s_pt(r, q.x, q.y)).collect(), st));
}

/// Every icon's lines, read once. Curves stay smooth up to about 60 points.
fn art() -> &'static HashMap<&'static str, Vec<Line>> {
    static ART: OnceLock<HashMap<&'static str, Vec<Line>>> = OnceLock::new();
    ART.get_or_init(|| {
        include_str!("../assets/icons.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('|');
                Some((f.next()?, vector::parse(f.nth(2)?, 6)))
            })
            .collect()
    })
}

pub fn draw(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    // Between 1.2 and 1.8 points: the same weight as the interface type at every size in use.
    let st = Stroke::new((rect.width() / 24.0 * 1.9).clamp(1.2, 1.8), color);
    let name = match icon {
        Icon::WinMin => {
            p.line_segment([s_pt(rect, 6.0, 12.0), s_pt(rect, 18.0, 12.0)], st);
            return;
        }
        Icon::WinMax => {
            boxed(p, rect, (6.0, 6.0, 12.0, 12.0), 1.3, st);
            return;
        }
        Icon::WinClose => "X",
        _ => &format!("{icon:?}"),
    };
    for l in art().get(name).into_iter().flatten() {
        let mut v: Vec<Pos2> = l.iter().map(|q| s_pt(rect, q.x, q.y)).collect();
        if v.len() > 2 && v[0].distance(v[v.len() - 1]) < 0.01 {
            v.pop();
            p.add(Shape::closed_line(v, st));
            continue;
        }
        if rect.width() >= 22.0 {
            // Round ends only show once the icon is large.
            for e in [v[0], v[v.len() - 1]] {
                p.circle_filled(e, st.width * 0.5, color);
            }
        }
        p.add(Shape::line(v, st));
    }
}

pub fn draw_dashed_rect(p: &Painter, r: Rect, dash: f32, gap: f32, stroke: Stroke) {
    draw_dashed_line(p, r.left_top(), r.right_top(), dash, gap, stroke);
    draw_dashed_line(p, r.right_top(), r.right_bottom(), dash, gap, stroke);
    draw_dashed_line(p, r.right_bottom(), r.left_bottom(), dash, gap, stroke);
    draw_dashed_line(p, r.left_bottom(), r.left_top(), dash, gap, stroke);
}

pub fn draw_dashed_line(p: &Painter, a: Pos2, b: Pos2, dash: f32, gap: f32, stroke: Stroke) {
    let d = b - a;
    let len = d.length();
    if len < 0.5 {
        return;
    }
    let dir = d / len;
    let mut t = 0.0;
    while t < len {
        let end = (t + dash).min(len);
        p.line_segment([a + dir * t, a + dir * end], stroke);
        t += dash + gap;
    }
}

/// Crisp Windows-Aero-style curved double-arrow rotate cursor painted right on the GPU!
/// Uses a true triangle-strip ribbon + two convex triangle arrowheads so there are
/// zero concave fill artifacts at any angle or DPI.
pub fn draw_rotate_cursor(p: &Painter, center: Pos2, angle_deg: f32) {
    use eframe::egui::epaint::{Mesh, Vertex};
    let r_in = 7.4_f32;
    let r_out = 9.0_f32;
    let r_mid = (r_in + r_out) * 0.5;
    let offset_y = 6.8_f32;
    let a1 = (-126.0_f32).to_radians();
    let a2 = (-54.0_f32).to_radians();
    let rot = angle_deg.to_radians();
    let (rs, rc) = rot.sin_cos();

    let xform = |lx: f32, ly: f32| -> Pos2 {
        pos2(center.x + lx * rc - ly * rs, center.y + lx * rs + ly * rc)
    };
    let arc_pt = |r: f32, a: f32| -> Pos2 { xform(r * a.cos(), offset_y + r * a.sin()) };
    let head = |a: f32, dir: f32| -> (Pos2, Pos2, Pos2) {
        let px = r_mid * a.cos();
        let py = offset_y + r_mid * a.sin();
        let tx = -a.sin() * dir;
        let ty = a.cos() * dir;
        let nx = a.cos();
        let ny = a.sin();
        let tip = xform(px + tx * 4.0, py + ty * 4.0);
        let w_out = xform(px + nx * 2.9, py + ny * 2.9);
        let w_in = xform(px - nx * 2.9, py - ny * 2.9);
        (w_out, tip, w_in)
    };

    let steps = 12;
    let mut mesh = Mesh::default();
    let mut outline = Vec::with_capacity(steps * 2 + 8);
    let white = Color32::WHITE;
    let uv = Pos2::ZERO;

    for i in 0..=steps {
        let a = a1 + (a2 - a1) * (i as f32 / steps as f32);
        let po = arc_pt(r_out, a);
        let pi = arc_pt(r_in, a);
        outline.push(po);
        let base = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex { pos: po, uv, color: white });
        mesh.vertices.push(Vertex { pos: pi, uv, color: white });
        if i > 0 {
            mesh.indices.extend_from_slice(&[base - 2, base - 1, base, base, base - 1, base + 1]);
        }
    }
    let (ro, rt, ri) = head(a2, 1.0);
    let (lo, lt, li) = head(a1, -1.0);

    // Outline closed perimeter
    outline.extend_from_slice(&[ro, rt, ri]);
    for i in (0..=steps).rev() {
        let a = a1 + (a2 - a1) * (i as f32 / steps as f32);
        outline.push(arc_pt(r_in, a));
    }
    outline.extend_from_slice(&[li, lt, lo]);

    // Draw black backing outline first, then solid white ribbon + arrowheads cleanly over it
    p.add(Shape::closed_line(outline, Stroke::new(2.2_f32, Color32::BLACK)));
    p.add(Shape::mesh(mesh));
    p.add(Shape::convex_polygon(vec![ro, rt, ri], white, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![lo, lt, li], white, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_art_inside_its_box() {
        use Icon::*;
        const OURS: [Icon; 3] = [WinMin, WinMax, WinClose];
        let all = include_str!("icons.rs").split("pub enum Icon {").nth(1).unwrap().split('}').next().unwrap();
        for name in all.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            if OURS.iter().any(|o| format!("{o:?}") == name) {
                continue;
            }
            let lines = art().get(name).unwrap_or_else(|| panic!("no art for {name}"));
            assert!(!lines.is_empty(), "{name}");
            assert!(lines.iter().flatten().all(|q| (0.0..=24.0).contains(&q.x) && (0.0..=24.0).contains(&q.y)), "{name}");
        }
    }
}
