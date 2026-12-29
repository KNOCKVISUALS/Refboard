use super::*;

fn arcs(r: Rect, radius: f32, rad: f32) -> impl Iterator<Item = (Pos2, Vec2)> {
    let radius = radius.clamp(0.0, r.width().min(r.height()).max(0.0) * 0.5);
    let steps = (radius.sqrt() * 2.2).ceil().clamp(1.0, 64.0) as usize;
    let i = r.shrink(radius);
    [(i.right_top(), -90.0_f32), (i.right_bottom(), 0.0), (i.left_bottom(), 90.0), (i.left_top(), 180.0)].into_iter().flat_map(
        move |(c, from)| {
            (0..=steps).map(move |k| {
                let out = Vec2::angled((from + 90.0 * k as f32 / steps as f32).to_radians());
                (rotate_about(r.center(), c + out * radius, rad), rotate_about(Pos2::ZERO, out.to_pos2(), rad).to_vec2())
            })
        },
    )
}

pub(super) fn outline(r: Rect, radius: f32, rad: f32) -> Vec<Pos2> {
    let mut v: Vec<Pos2> = arcs(r, radius, rad).map(|a| a.0).collect();
    v.dedup_by(|a, b| a.distance(*b) < 0.01);
    if v.len() > 2 && v[0].distance(v[v.len() - 1]) < 0.01 {
        v.pop();
    }
    v
}

fn band(pts: &[Pos2], top: f32, bottom: f32) -> Vec<Pos2> {
    let keep = |pts: &[Pos2], y: f32, below: bool| {
        let inside = |p: Pos2| if below { p.y >= y } else { p.y <= y };
        let mut out = Vec::with_capacity(pts.len() + 2);
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            if inside(a) {
                out.push(a);
            }
            if inside(a) != inside(b) {
                out.push(a.lerp(b, (y - a.y) / (b.y - a.y)));
            }
        }
        out
    };
    keep(&keep(pts, top, true), bottom, false)
}

pub(super) fn fill_band(p: &Painter, r: Rect, radius: f32, top: f32, bottom: f32, color: Color32) {
    let pts = band(&outline(r, radius, 0.0), top, bottom);
    if pts.len() > 2 {
        p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }
}

pub(super) fn fill(p: &Painter, r: Rect, radius: f32, color: Color32) {
    p.add(egui::Shape::convex_polygon(outline(r, radius, 0.0), color, Stroke::NONE));
}

pub(super) fn filled(p: &Painter, r: Rect, radius: f32, color: Color32, st: Stroke) {
    let half = (st.width * 0.5).min(r.width().min(r.height()) * 0.5).max(0.0);
    fill(p, r.shrink(half), (radius - half).max(0.0), color);
    edge(p, r, radius, st);
}

pub(super) fn edge(p: &Painter, r: Rect, radius: f32, st: Stroke) {
    let half = st.width * 0.5;
    p.add(egui::Shape::closed_line(outline(r.shrink(half), (radius - half).max(0.0), 0.0), st));
}

fn rect_outline(r: Rect, c: CornerRadius) -> Vec<Pos2> {
    let max = r.width().min(r.height()).max(0.0) * 0.5;
    let corners = [(r.left_top(), vec2(1.0, 1.0), c.nw, 180.0_f32), (r.right_top(), vec2(-1.0, 1.0), c.ne, 270.0), (r.right_bottom(), vec2(-1.0, -1.0), c.se, 0.0), (r.left_bottom(), vec2(1.0, -1.0), c.sw, 90.0)];
    let mut v = Vec::new();
    for (at, inward, radius, from) in corners {
        let radius = (radius as f32).min(max);
        let steps = if radius > 0.0 { 6 } else { 0 };
        for k in 0..=steps {
            let out = Vec2::angled((from + 90.0 * k as f32 / steps.max(1) as f32).to_radians());
            v.push(at + (inward + if steps > 0 { out } else { -inward }) * radius);
        }
    }
    v
}

pub(super) fn turn(shape: &mut egui::Shape, about: Pos2, rad: f32) {
    use egui::Shape;
    let spin = |q: &mut Pos2| *q = rotate_about(about, *q, rad);
    match shape {
        Shape::Vec(all) => all.iter_mut().for_each(|s| turn(s, about, rad)),
        Shape::Circle(c) => spin(&mut c.center),
        Shape::LineSegment { points, .. } => points.iter_mut().for_each(spin),
        Shape::Path(path) => path.points.iter_mut().for_each(spin),
        Shape::QuadraticBezier(b) => b.points.iter_mut().for_each(spin),
        Shape::CubicBezier(b) => b.points.iter_mut().for_each(spin),
        Shape::Text(t) => {
            spin(&mut t.pos);
            t.angle += rad;
        }
        Shape::Mesh(m) => std::sync::Arc::make_mut(m).vertices.iter_mut().for_each(|v| spin(&mut v.pos)),
        Shape::Rect(r) => {
            let half = match r.stroke_kind {
                StrokeKind::Inside => r.stroke.width * 0.5,
                StrokeKind::Middle => 0.0,
                StrokeKind::Outside => -r.stroke.width * 0.5,
            };
            let mut pts = rect_outline(r.rect.shrink(half), r.corner_radius);
            pts.iter_mut().for_each(spin);
            *shape = Shape::convex_polygon(pts, r.fill, r.stroke);
        }
        Shape::Noop | Shape::Ellipse(_) | Shape::Callback(_) => {}
    }
}

pub(super) fn clear_of_curve(radius: f32, up: f32) -> f32 {
    let d = (radius - up).max(0.0);
    radius - (radius * radius - d * d).max(0.0).sqrt()
}

pub(super) fn corner_inset(radius: f32) -> f32 {
    radius * 0.293
}

pub(super) fn picture(tex: egui::TextureId, r: Rect, radius: f32, rad: f32, uvs: [Pos2; 4], color: Color32, feather: f32) -> Mesh {
    let mut m = Mesh::with_texture(tex);
    let mut add = |pos: Pos2, color: Color32| {
        let f = (rotate_about(r.center(), pos, -rad) - r.min) / r.size().max(Vec2::splat(1e-3));
        let uv = uvs[0] + (uvs[1] - uvs[0]) * f.x + (uvs[3] - uvs[0]) * f.y;
        m.vertices.push(Vertex { pos, uv, color });
    };
    add(r.center(), color);
    let mut n = 0;
    for (at, out) in arcs(r, radius, rad) {
        add(at - out * feather * 0.5, color);
        add(at + out * feather * 0.5, Color32::TRANSPARENT);
        n += 1;
    }
    for i in 0..n {
        let (a, b) = (1 + i * 2, 1 + (i + 1) % n * 2);
        m.indices.extend([0, a, b, a, a + 1, b + 1, a, b + 1, b]);
    }
    m
}

fn has_corners(i: &BoardItem) -> bool {
    match i.r#type.as_str() {
        "image" | "swatch" | "section" => true,
        "shape" => i.shape_kind.as_deref() != Some("circle"),
        _ => false,
    }
}

fn largest(i: &BoardItem) -> f32 {
    (i.w.min(i.h) * 0.5).max(0.0)
}

fn current(i: &BoardItem) -> f32 {
    let usual = match i.r#type.as_str() {
        "shape" => 6.0,
        "swatch" => 5.0,
        _ => 0.0,
    };
    i.radius.unwrap_or(usual).max(0.0).min(largest(i))
}

impl RefboardApp {
    pub(super) fn corner(&self, item: &BoardItem) -> Option<f32> {
        item.radius.is_some().then(|| current(item) * self.vp.zoom)
    }

    pub(super) fn radius_slider(&mut self, ui: &mut egui::Ui) -> bool {
        let sel = &self.selected;
        let picked = |i: &BoardItem| has_corners(i) && !i.locked && sel.contains(&i.id);
        let it = self.active_board().items.iter().filter(|i| picked(i));
        let Some((now, max)) = it.map(|i| (current(i), largest(i))).reduce(|a, b| (a.0.max(b.0), a.1.max(b.1))) else {
            return false;
        };
        let mut v = now.round();
        ui.label(egui::RichText::new("Corner radius").size(11.0).color(th().text_sec));
        let changed = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.spacing_mut().slider_width = (ui.available_width() - 50.0).max(60.0);
                ui.add(egui::Slider::new(&mut v, 0.0..=max.floor().max(1.0)).integer()).changed()
            })
            .inner;
        if changed {
            self.set_radius(v);
        }
        true
    }

    fn set_radius(&mut self, v: f32) {
        if !self.radius_step {
            self.push_undo();
            self.radius_step = true;
        }
        let sel = self.selected.clone();
        for i in &mut self.active_board_mut().items {
            if has_corners(i) && !i.locked && sel.contains(&i.id) {
                i.radius = Some(v.clamp(0.0, largest(i)));
            }
        }
        self.schedule_save();
    }

    pub(super) fn end_radius_step(&mut self, ctx: &egui::Context) {
        self.radius_step &= ctx.input(|i| i.pointer.any_down()) || commands::typing(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::*;

    #[test]
    fn outlines_stay_in_the_box_and_bands_cut_them() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 60.0));
        for radius in [0.0, 0.5, 12.0, 30.0, 500.0] {
            let o = outline(r, radius, 0.0);
            assert!(o.len() >= 4 && o.iter().all(|q| r.expand(0.01).contains(*q)), "{radius}");
            let b = Rect::from_points(&band(&o, 60.0, 80.0));
            assert!((b.top() - 60.0).abs() < 0.1 && (b.bottom() - 80.0).abs() < 0.1, "{radius} {b:?}");
        }
        assert_eq!(outline(r, 0.0, 0.0).len(), 4);
        assert!(clear_of_curve(0.0, 4.0) == 0.0 && clear_of_curve(50.0, 50.0) < 0.01 && (clear_of_curve(50.0, 0.0) - 50.0).abs() < 0.01);
    }

    #[test]
    fn pictures_keep_their_mapping_when_turned() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
        let uvs = [pos2(1.0, 0.25), pos2(0.0, 0.25), pos2(0.0, 0.75), pos2(1.0, 0.75)];
        for rad in [0.0, 0.7, 3.0] {
            let m = picture(egui::TextureId::default(), r, 20.0, rad, uvs, Color32::WHITE, 1.0);
            assert!(m.is_valid());
            assert!((m.vertices[0].uv - pos2(0.5, 0.5)).length() < 1e-4);
            for v in &m.vertices {
                let at = rotate_about(r.center(), v.pos, -rad);
                assert!((v.uv.x - (1.0 - at.x / 200.0)).abs() < 1e-3 && (v.uv.y - (0.25 + at.y / 200.0)).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn every_kind_of_item_is_drawn_turned() {
        for kind in ["shape", "swatch", "palette", "link", "separator"] {
            let mut r = Rig::new();
            let mut it = BoardItem::new(kind, 0.0, 0.0, 300.0, 100.0);
            it.rotation = 90.0;
            (it.x1, it.x2, it.y1, it.y2) = (Some(0.0), Some(1.0), Some(0.5), Some(0.5));
            it.colors = Some(vec!["#112233".into(), "#445566".into()]);
            it.title = Some("A title".into());
            r.app.active_board_mut().items = vec![it.clone()];
            r.frame(vec![]);
            let at = r.app.item_screen_rect(&it);
            let ctx = r.ctx.clone();
            let mut b = Rect::NOTHING;
            let _ = ctx.run(Default::default(), |ctx| {
                let layer = egui::LayerId::new(egui::Order::Debug, Id::new("turned"));
                r.app.paint_item(&ctx.layer_painter(layer), &it, false);
                ctx.graphics_mut(|g| {
                    let list = g.entry(layer);
                    for i in 0..list.next_idx().0 {
                        list.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                            b = b.union(match &s.shape {
                                egui::Shape::Text(t) => {
                                    assert!((t.angle.to_degrees() - 90.0).abs() < 0.01, "{kind}");
                                    Rect::from_min_size(t.pos, Vec2::ZERO)
                                }
                                other => other.visual_bounding_rect(),
                            })
                        });
                    }
                });
            });
            assert!((b.height() - at.width()).abs() < 6.0, "{kind} {b:?} from {at:?}");
            assert!(b.width() <= at.height() + 6.0, "{kind} {b:?} from {at:?}");
        }
    }

    #[test]
    fn frames_do_not_turn() {
        let mut r = Rig::new();
        r.app.active_board_mut().items = vec![BoardItem::new("section", 0.0, 0.0, 300.0, 200.0)];
        r.app.selected = vec![r.app.active_board().items[0].id.clone()];
        let steps = r.app.undo_stack.len();
        r.app.rotate_selected(90.0);
        assert_eq!((r.app.active_board().items[0].rotation, r.app.undo_stack.len()), (0.0, steps));
    }

    #[test]
    fn a_drag_rounds_every_kind_within_its_own_size_in_one_step() {
        let mut r = Rig::new();
        let mut items: Vec<BoardItem> = ["image", "shape", "swatch", "section", "sticky"]
            .into_iter()
            .enumerate()
            .map(|(i, k)| BoardItem::new(k, i as f32 * 300.0, 0.0, 200.0, 40.0 + 40.0 * i as f32))
            .collect();
        items[2].locked = true;
        r.app.selected = items.iter().map(|i| i.id.clone()).collect();
        r.app.active_board_mut().items = items;
        let steps = r.app.undo_stack.len();
        for v in [5.0, 30.0, 60.0] {
            r.app.set_radius(v);
        }
        assert_eq!(r.app.undo_stack.len(), steps + 1);
        let got = |r: &Rig| r.app.active_board().items.iter().map(|i| i.radius).collect::<Vec<_>>();
        assert_eq!(got(&r), [Some(20.0), Some(40.0), None, Some(60.0), None]);
        r.frame(vec![]);
        r.app.set_radius(1.0);
        assert_eq!(r.app.undo_stack.len(), steps + 2, "the next drag is another step");
        r.app.undo();
        r.app.undo();
        assert_eq!(got(&r), [None; 5]);
    }
}
