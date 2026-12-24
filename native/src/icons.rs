//! Crisp vector icons rendered directly onto the GPU via `egui::Painter`
//! matching Refboard's polished 1.55px studio icon language at any DPI.

use eframe::egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, Debug)]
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
    Link,
    X,
}

fn s_pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        rect.left() + (x / 24.0) * rect.width(),
        rect.top() + (y / 24.0) * rect.height(),
    )
}

fn s_rect(rect: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_max(s_pt(rect, x, y), s_pt(rect, x + w, y + h))
}

fn poly(p: &Painter, r: Rect, pts: &[(f32, f32)], closed: bool, stroke: Stroke) {
    let v: Vec<Pos2> = pts.iter().map(|(x, y)| s_pt(r, *x, *y)).collect();
    if closed {
        p.add(Shape::closed_line(v, stroke));
    } else {
        p.add(Shape::line(v, stroke));
    }
}

pub fn draw(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let sw = (1.45 / 24.0) * rect.width().max(10.0) * 1.18;
    let st = Stroke::new(sw.clamp(1.15, 1.75), color);

    match icon {
        Icon::Canvas => {
            p.rect_stroke(s_rect(rect, 3.0, 4.0, 18.0, 16.0), 2.0, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 6.0, 7.0, 5.0, 6.0), 1.0, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 13.0, 7.0, 5.0, 4.0), 1.0, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 13.0, 13.0, 5.0, 4.0), 1.0, st, StrokeKind::Middle);
        }
        Icon::Moodboard => {
            p.rect_stroke(s_rect(rect, 3.0, 3.5, 7.5, 9.5), 1.2, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 13.5, 3.5, 7.5, 5.0), 1.2, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 13.5, 11.0, 7.5, 9.5), 1.2, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 3.0, 15.5, 7.5, 5.0), 1.2, st, StrokeKind::Middle);
        }
        Icon::Plus => {
            p.line_segment([s_pt(rect, 12.0, 5.0), s_pt(rect, 12.0, 19.0)], st);
            p.line_segment([s_pt(rect, 5.0, 12.0), s_pt(rect, 19.0, 12.0)], st);
        }
        Icon::Minus => {
            p.line_segment([s_pt(rect, 5.5, 12.0), s_pt(rect, 18.5, 12.0)], st);
        }
        Icon::X | Icon::WinClose => {
            p.line_segment([s_pt(rect, 6.0, 6.0), s_pt(rect, 18.0, 18.0)], st);
            p.line_segment([s_pt(rect, 18.0, 6.0), s_pt(rect, 6.0, 18.0)], st);
        }
        Icon::WinMin => {
            p.line_segment([s_pt(rect, 6.0, 12.0), s_pt(rect, 18.0, 12.0)], st);
        }
        Icon::WinMax => {
            p.rect_stroke(s_rect(rect, 6.0, 6.0, 12.0, 12.0), 1.0, st, StrokeKind::Middle);
        }
        Icon::Sidebar => {
            p.rect_stroke(s_rect(rect, 3.0, 4.5, 18.0, 15.0), 2.0, st, StrokeKind::Middle);
            p.line_segment([s_pt(rect, 15.0, 4.5), s_pt(rect, 15.0, 19.5)], st);
        }
        Icon::PanelTop => {
            p.rect_stroke(s_rect(rect, 3.0, 4.5, 18.0, 15.0), 2.0, st, StrokeKind::Middle);
            p.line_segment([s_pt(rect, 3.0, 9.5), s_pt(rect, 21.0, 9.5)], st);
        }
        Icon::Pin => {
            poly(
                p,
                rect,
                &[
                    (9.0, 4.5),
                    (15.0, 4.5),
                    (14.0, 10.0),
                    (17.0, 13.0),
                    (7.0, 13.0),
                    (10.0, 10.0),
                ],
                true,
                st,
            );
            p.line_segment([s_pt(rect, 12.0, 13.0), s_pt(rect, 12.0, 20.0)], st);
        }
        Icon::ChevronDown => {
            poly(p, rect, &[(7.5, 10.0), (12.0, 14.5), (16.5, 10.0)], false, st);
        }
        Icon::Pointer => {
            poly(
                p,
                rect,
                &[(6.0, 3.5), (19.0, 12.3), (13.3, 13.6), (10.7, 19.5)],
                true,
                st,
            );
        }
        Icon::Hand => {
            poly(
                p,
                rect,
                &[
                    (9.0, 13.5),
                    (9.0, 6.2),
                    (11.4, 6.2),
                    (11.4, 11.5),
                    (11.4, 4.8),
                    (13.8, 4.8),
                    (13.8, 11.5),
                    (13.8, 6.2),
                    (16.2, 6.2),
                    (16.2, 12.0),
                    (16.2, 8.8),
                    (18.5, 8.8),
                    (18.5, 15.2),
                    (16.6, 19.5),
                    (10.2, 19.5),
                    (5.6, 14.0),
                    (7.2, 12.2),
                    (9.0, 14.2),
                ],
                false,
                st,
            );
        }
        Icon::Heading => {
            p.line_segment([s_pt(rect, 6.5, 5.5), s_pt(rect, 6.5, 18.5)], st);
            p.line_segment([s_pt(rect, 17.5, 5.5), s_pt(rect, 17.5, 18.5)], st);
            p.line_segment([s_pt(rect, 6.5, 12.0), s_pt(rect, 17.5, 12.0)], st);
        }
        Icon::Type => {
            poly(p, rect, &[(5.5, 7.5), (5.5, 5.5), (18.5, 5.5), (18.5, 7.5)], false, st);
            p.line_segment([s_pt(rect, 12.0, 5.5), s_pt(rect, 12.0, 18.5)], st);
            p.line_segment([s_pt(rect, 9.0, 18.5), s_pt(rect, 15.0, 18.5)], st);
        }
        Icon::Sticky => {
            poly(
                p,
                rect,
                &[(5.0, 4.5), (19.5, 4.5), (19.5, 14.5), (14.5, 19.5), (5.0, 19.5)],
                true,
                st,
            );
            poly(p, rect, &[(14.5, 19.5), (14.5, 14.5), (19.5, 14.5)], false, st);
        }
        Icon::Swatch => {
            p.rect_filled(
                s_rect(rect, 5.0, 4.0, 14.0, 9.5),
                1.5,
                color.gamma_multiply(0.28),
            );
            p.rect_stroke(s_rect(rect, 5.0, 4.0, 14.0, 16.0), 1.5, st, StrokeKind::Middle);
            p.line_segment([s_pt(rect, 5.0, 13.5), s_pt(rect, 19.0, 13.5)], st);
            p.line_segment([s_pt(rect, 8.5, 16.8), s_pt(rect, 13.2, 16.8)], st);
        }
        Icon::Section => {
            let sr = s_rect(rect, 4.0, 6.5, 16.0, 13.0);
            draw_dashed_rect(p, sr, 3.0, 2.2, st);
            p.line_segment([s_pt(rect, 4.5, 3.5), s_pt(rect, 10.0, 3.5)], st);
        }
        Icon::Square => {
            p.rect_stroke(s_rect(rect, 4.5, 4.5, 15.0, 15.0), 2.0, st, StrokeKind::Middle);
        }
        Icon::Arrow => {
            p.line_segment([s_pt(rect, 5.5, 18.5), s_pt(rect, 18.5, 5.5)], st);
            poly(p, rect, &[(11.5, 5.5), (18.5, 5.5), (18.5, 12.5)], false, st);
        }
        Icon::Fit => {
            poly(p, rect, &[(4.0, 9.0), (4.0, 4.5), (9.0, 4.5)], false, st);
            poly(p, rect, &[(15.0, 4.5), (20.0, 4.5), (20.0, 9.0)], false, st);
            poly(p, rect, &[(20.0, 15.0), (20.0, 19.5), (15.0, 19.5)], false, st);
            poly(p, rect, &[(9.0, 19.5), (4.0, 19.5), (4.0, 15.0)], false, st);
        }
        Icon::Target => {
            p.circle_stroke(s_pt(rect, 12.0, 12.0), rect.width() * (6.5 / 24.0), st);
            p.circle_filled(s_pt(rect, 12.0, 12.0), rect.width() * (1.9 / 24.0), color);
            p.line_segment([s_pt(rect, 12.0, 2.5), s_pt(rect, 12.0, 5.5)], st);
            p.line_segment([s_pt(rect, 12.0, 18.5), s_pt(rect, 12.0, 21.5)], st);
            p.line_segment([s_pt(rect, 2.5, 12.0), s_pt(rect, 5.5, 12.0)], st);
            p.line_segment([s_pt(rect, 18.5, 12.0), s_pt(rect, 21.5, 12.0)], st);
        }
        Icon::RotateCw => {
            draw_arc(p, s_pt(rect, 12.0, 12.5), rect.width() * (6.8 / 24.0), -0.85, 4.25, st);
            poly(p, rect, &[(19.2, 4.8), (19.2, 9.6), (14.4, 9.6)], false, st);
        }
        Icon::RotateCcw => {
            draw_arc(p, s_pt(rect, 12.0, 12.5), rect.width() * (6.8 / 24.0), -2.3, -7.4, st);
            poly(p, rect, &[(4.8, 4.8), (4.8, 9.6), (9.6, 9.6)], false, st);
        }
        Icon::Copy => {
            p.rect_stroke(s_rect(rect, 9.0, 9.0, 11.0, 11.0), 1.5, st, StrokeKind::Middle);
            poly(p, rect, &[(5.0, 15.0), (5.0, 5.0), (15.0, 5.0)], false, st);
        }
        Icon::Trash => {
            p.line_segment([s_pt(rect, 4.5, 7.0), s_pt(rect, 19.5, 7.0)], st);
            poly(p, rect, &[(9.0, 7.0), (9.0, 4.5), (15.0, 4.5), (15.0, 7.0)], false, st);
            poly(p, rect, &[(6.5, 7.0), (7.5, 19.5), (16.5, 19.5), (17.5, 7.0)], false, st);
            p.line_segment([s_pt(rect, 10.5, 10.5), s_pt(rect, 10.5, 16.0)], st);
            p.line_segment([s_pt(rect, 13.5, 10.5), s_pt(rect, 13.5, 16.0)], st);
        }
        Icon::Lock => {
            p.rect_stroke(s_rect(rect, 5.0, 11.0, 14.0, 9.0), 1.8, st, StrokeKind::Middle);
            draw_arc(p, s_pt(rect, 12.0, 10.0), rect.width() * (3.8 / 24.0), std::f32::consts::PI, std::f32::consts::TAU, st);
        }
        Icon::Unlock => {
            p.rect_stroke(s_rect(rect, 5.0, 11.0, 14.0, 9.0), 1.8, st, StrokeKind::Middle);
            draw_arc(p, s_pt(rect, 12.0, 9.5), rect.width() * (3.8 / 24.0), std::f32::consts::PI, std::f32::consts::TAU - 0.85, st);
        }
        Icon::BringFront => {
            let back = s_rect(rect, 9.0, 9.0, 10.5, 10.5);
            p.rect_filled(back, 1.5, color.gamma_multiply(0.35));
            p.rect_stroke(back, 1.5, Stroke::new(st.width * 0.75, color.gamma_multiply(0.5)), StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 4.5, 4.5, 10.5, 10.5), 1.5, st, StrokeKind::Middle);
        }
        Icon::SendBack => {
            let back = s_rect(rect, 4.5, 4.5, 10.5, 10.5);
            p.rect_filled(back, 1.5, color.gamma_multiply(0.35));
            p.rect_stroke(back, 1.5, Stroke::new(st.width * 0.75, color.gamma_multiply(0.5)), StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 9.0, 9.0, 10.5, 10.5), 1.5, st, StrokeKind::Middle);
        }
        Icon::Group => {
            p.rect_stroke(s_rect(rect, 3.5, 3.5, 6.5, 6.5), 1.0, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 14.0, 14.0, 6.5, 6.5), 1.0, st, StrokeKind::Middle);
            poly(p, rect, &[(14.0, 5.5), (19.0, 5.5), (19.0, 10.5)], false, st);
            poly(p, rect, &[(5.0, 13.5), (5.0, 18.5), (10.0, 18.5)], false, st);
        }
        Icon::Ungroup => {
            p.rect_stroke(s_rect(rect, 3.5, 3.5, 6.5, 6.5), 1.0, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 14.0, 14.0, 6.5, 6.5), 1.0, st, StrokeKind::Middle);
        }
        Icon::AlignLeft => {
            p.line_segment([s_pt(rect, 4.5, 4.0), s_pt(rect, 4.5, 20.0)], st);
            p.rect_stroke(s_rect(rect, 8.0, 7.0, 11.0, 3.5), 0.5, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 8.0, 14.0, 7.0, 3.5), 0.5, st, StrokeKind::Middle);
        }
        Icon::AlignCenterH => {
            p.line_segment([s_pt(rect, 12.0, 4.0), s_pt(rect, 12.0, 20.0)], st);
            p.rect_stroke(s_rect(rect, 5.5, 7.0, 13.0, 3.5), 0.5, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 7.5, 14.0, 9.0, 3.5), 0.5, st, StrokeKind::Middle);
        }
        Icon::AlignRight => {
            p.line_segment([s_pt(rect, 19.5, 4.0), s_pt(rect, 19.5, 20.0)], st);
            p.rect_stroke(s_rect(rect, 5.0, 7.0, 11.0, 3.5), 0.5, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 9.0, 14.0, 7.0, 3.5), 0.5, st, StrokeKind::Middle);
        }
        Icon::AlignTop => {
            p.line_segment([s_pt(rect, 4.0, 4.5), s_pt(rect, 20.0, 4.5)], st);
            p.rect_stroke(s_rect(rect, 7.0, 8.0, 3.5, 11.0), 0.5, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 14.0, 8.0, 3.5, 7.0), 0.5, st, StrokeKind::Middle);
        }
        Icon::AlignCenterV => {
            p.line_segment([s_pt(rect, 4.0, 12.0), s_pt(rect, 20.0, 12.0)], st);
            p.rect_stroke(s_rect(rect, 7.0, 5.5, 3.5, 13.0), 0.5, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 14.0, 7.5, 3.5, 9.0), 0.5, st, StrokeKind::Middle);
        }
        Icon::AlignBottom => {
            p.line_segment([s_pt(rect, 4.0, 19.5), s_pt(rect, 20.0, 19.5)], st);
            p.rect_stroke(s_rect(rect, 7.0, 5.0, 3.5, 11.0), 0.5, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 14.0, 9.0, 3.5, 7.0), 0.5, st, StrokeKind::Middle);
        }
        Icon::DistH => {
            p.line_segment([s_pt(rect, 4.5, 4.0), s_pt(rect, 4.5, 20.0)], st);
            p.line_segment([s_pt(rect, 19.5, 4.0), s_pt(rect, 19.5, 20.0)], st);
            p.rect_stroke(s_rect(rect, 9.0, 7.0, 6.0, 10.0), 0.8, st, StrokeKind::Middle);
        }
        Icon::DistV => {
            p.line_segment([s_pt(rect, 4.0, 4.5), s_pt(rect, 20.0, 4.5)], st);
            p.line_segment([s_pt(rect, 4.0, 19.5), s_pt(rect, 20.0, 19.5)], st);
            p.rect_stroke(s_rect(rect, 7.0, 9.0, 10.0, 6.0), 0.8, st, StrokeKind::Middle);
        }
        Icon::Maximize => {
            poly(p, rect, &[(14.5, 4.5), (19.5, 4.5), (19.5, 9.5)], false, st);
            poly(p, rect, &[(9.5, 19.5), (4.5, 19.5), (4.5, 14.5)], false, st);
            p.line_segment([s_pt(rect, 19.5, 4.5), s_pt(rect, 13.5, 10.5)], st);
            p.line_segment([s_pt(rect, 4.5, 19.5), s_pt(rect, 10.5, 13.5)], st);
        }
        Icon::Palette => {
            p.circle_stroke(s_pt(rect, 12.0, 12.0), rect.width() * (8.0 / 24.0), st);
            for (x, y) in [(9.0, 9.5), (14.5, 9.0), (8.5, 14.0), (14.0, 14.8)] {
                p.circle_filled(s_pt(rect, x, y), rect.width() * (1.25 / 24.0), color);
            }
        }
        Icon::Link => {
            p.rect_stroke(s_rect(rect, 4.5, 9.0, 8.5, 6.0), 3.0, st, StrokeKind::Middle);
            p.rect_stroke(s_rect(rect, 11.0, 9.0, 8.5, 6.0), 3.0, st, StrokeKind::Middle);
        }
    }
}

pub fn draw_arc(p: &Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
    let steps = 16;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start + (end - start) * t;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    p.add(Shape::line(pts, stroke));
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
