//! Notes as sheets of paper. A sheet is painted flat, taken back off the canvas as triangles, and
//! wrapped around an invisible cylinder: paper, rules and writing all bend together, whatever the
//! note looks like. Past the top of the bend the pale underside shows.

use super::motion::{level, Level};
use super::*;
use eframe::egui::epaint::{Shape, Tessellator};
use eframe::egui::layers::ShapeIdx;
use std::f32::consts::{FRAC_PI_2, PI};

/// Slices around half a turn of the bend.
const SLICES: usize = 14;
const UNROLL: f32 = 0.36;
/// Share of the way off after which only the back of the sheet shows, and it starts to fade.
const FACE_DOWN: f32 = 0.62;
/// Notes that bend at the same time; others in a big selection only move.
const AT_ONCE: usize = 10;

/// How a sheet leaves the board. Lengths in screen points, directions in the sheet's own frame.
#[derive(Clone, Copy)]
pub(super) struct Curl {
    /// Towards the part that comes up.
    dir: Vec2,
    /// How much of the sheet is up, measured along `dir` from its far end.
    len: f32,
    radius: f32,
    /// Wound up like a scroll instead of folding over flat.
    roll: bool,
    /// 0 on the board, 1 fully in hand.
    held: f32,
    shift: Vec2,
    /// Turned over completely: what is left of the front must not show through the fading back.
    face_down: bool,
}

/// A note that is not lying flat. `bend` points to the lifted part, as a share of the note's size.
#[derive(Default, Clone, Copy)]
struct Note {
    bend: Vec2,
    speed: Vec2,
    held: f32,
    stuck_at: Option<f64>,
}

#[derive(Default)]
pub(super) struct Peels(HashMap<String, Note>);

impl Peels {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Carried notes wave about, so an outline around them would not fit.
    pub(super) fn in_hand(&self, id: &str) -> bool {
        self.0.get(id).is_some_and(|n| n.held > 0.05)
    }

    #[cfg(test)]
    pub(super) fn busy(&self) -> bool {
        !self.0.is_empty()
    }
}

impl RefboardApp {
    /// A new note unrolls from its adhesive top edge.
    pub(super) fn stick_note(&mut self, id: &str) {
        let now = self.ctx.input(|i| i.time);
        self.peels.0.insert(id.into(), Note { stuck_at: Some(now), ..Default::default() });
        self.ctx.request_repaint();
    }

    /// 0..1 while a new note unrolls, 1 for every other.
    pub(super) fn unrolled(&self, id: &str) -> f32 {
        let since = self.peels.0.get(id).and_then(|n| n.stuck_at);
        since.map_or(1.0, |s| ((self.ctx.input(|i| i.time) - s) as f32 / UNROLL).clamp(0.0, 1.0))
    }

    /// Move every lifted note on: towards the pointer, along with the hand, or back down.
    pub(super) fn tick_peels(&mut self, ctx: &egui::Context) {
        if level() != Level::Full {
            self.peels.clear();
            return;
        }
        let (now, dt, ptr, velocity) =
            ctx.input(|i| (i.time, i.stable_dt.min(0.05), i.pointer.hover_pos(), i.pointer.velocity()));
        let notes = |id: &str| self.active_board().items.iter().find(|i| i.id == id && is_sticky(i) && !i.locked);

        let mut goals: HashMap<String, (Vec2, f32)> = HashMap::new();
        match &self.interaction {
            Some(Interaction::Drag { moved: true, items, .. }) => {
                for it in items.iter().filter_map(|d| notes(&d.id)).take(AT_ONCE) {
                    // Held by the top: the lower edge hangs up a little and trails behind the hand.
                    let trail = -velocity / 1500.0;
                    let trail = trail * (0.5 / trail.length().max(0.5));
                    let g = vec2(0.03, 0.17) + rotate_about(Pos2::ZERO, trail.to_pos2(), -it.rotation.to_radians()).to_vec2();
                    goals.insert(it.id.clone(), (g, 1.0));
                }
            }
            None if self.tool == Tool::Select && !self.tool_mode_active() && self.popup.is_none() => {
                let it = self.hovered_id.as_deref().filter(|id| self.editing_id.as_deref() != Some(*id)).and_then(notes);
                // A selected note has its handles on the corners.
                if let (Some(it), Some(ptr)) = (it.filter(|i| !self.selected.contains(&i.id)), ptr) {
                    let r = self.item_screen_rect(it);
                    let l = world_to_local(r, it.rotation, ptr) / (r.size() * 0.5);
                    let side = if l.x < 0.0 { -1.0 } else { 1.0 };
                    let near = 1.0 - ((vec2(side, 1.0) - l) * 0.5).length().min(1.0);
                    let dir = (vec2(side * 0.8, 0.8) + vec2(l.x - side, l.y - 1.0) * 0.18).normalized();
                    goals.insert(it.id.clone(), (dir * (0.10 + 0.17 * near), 0.0));
                }
            }
            _ => {}
        }

        let mut peels = std::mem::take(&mut self.peels);
        for (id, g) in &goals {
            let n = peels.0.entry(id.clone()).or_default();
            if g.1 > 0.0 && n.held == 0.0 {
                n.speed += vec2(1.2, 5.2); // The glue lets go with a jerk.
            }
        }
        let ids: HashSet<&str> = self.active_board().items.iter().map(|i| i.id.as_str()).collect();
        let mut moving = false;
        peels.0.retain(|id, n| {
            if !ids.contains(id.as_str()) {
                return false;
            }
            if n.stuck_at.is_some_and(|s| (now - s) as f32 >= UNROLL) {
                n.stuck_at = None;
            }
            let (mut goal, held) = goals.get(id).copied().unwrap_or_default();
            // One corner goes down before the other comes up.
            if held == 0.0 && n.held == 0.0 && goal != Vec2::ZERO && n.bend.dot(goal) < 0.8 * n.bend.length() * goal.length() {
                if n.bend.length() > 0.02 {
                    goal = Vec2::ZERO;
                    moving = true;
                } else {
                    (n.bend, n.speed) = (goal * 0.001, Vec2::ZERO);
                }
            }
            // Loose in the hand, firm when it is pressed back on.
            let (stiff, damp) = if held > 0.0 { (170.0, 15.0) } else { (260.0, 29.0) };
            let mut left = dt;
            while left > 0.0 {
                let h = left.min(0.004);
                n.speed += ((goal - n.bend) * stiff - n.speed * damp) * h;
                n.bend += n.speed * h;
                left -= h;
            }
            n.bend *= 0.62 / n.bend.length().max(0.62);
            n.held = if n.held < held { (n.held + dt / 0.14).min(held) } else { (n.held - dt / 0.18).max(held) };
            let still = (n.bend - goal).length() < 0.002 && n.speed.length() < 0.02 && n.held == held;
            if still {
                (n.bend, n.speed) = (goal, Vec2::ZERO);
            }
            moving |= !still || n.stuck_at.is_some();
            n.stuck_at.is_some() || !still || goal != Vec2::ZERO
        });
        self.peels = peels;
        if moving {
            ctx.request_repaint();
        }
    }

    /// Paint a note that is not lying flat. False when it is, and is best painted the plain way.
    pub(super) fn paint_peeled(&self, p: &Painter, item: &BoardItem) -> bool {
        let Some(n) = self.peels.0.get(&item.id) else { return false };
        let size = self.item_screen_rect(item).size();
        let side = size.min_elem();
        if side < 28.0 {
            return false;
        }
        let curl = if n.stuck_at.is_some() {
            let e = egui::emath::easing::cubic_out(self.unrolled(&item.id));
            Curl {
                dir: vec2(0.0, 1.0),
                len: size.y * 0.97 * (1.0 - e),
                radius: side * (0.05 + 0.09 * (1.0 - e)),
                roll: true,
                held: 0.0,
                shift: Vec2::ZERO,
                face_down: false,
            }
        } else {
            let amount = n.bend.length();
            Curl {
                dir: if amount > 1e-4 { n.bend / amount } else { vec2(0.0, 1.0) },
                len: amount * side,
                radius: side * egui::lerp(0.115..=0.30, n.held),
                roll: false,
                held: n.held,
                shift: Vec2::ZERO,
                face_down: false,
            }
        };
        if curl.len < 0.4 && curl.held < 0.01 {
            return false;
        }
        self.paint_curled(p, item, curl);
        true
    }

    /// A deleted or replaced sheet comes off from its lower right corner and is carried away.
    pub(super) fn paint_peeling_off(&self, p: &Painter, item: &BoardItem, t: f32) -> bool {
        let size = self.item_screen_rect(item).size();
        let side = size.min_elem();
        if side < 28.0 {
            return false;
        }
        let dir = vec2(0.56, 0.83).normalized();
        let e = egui::emath::easing::quadratic_in(t) * 0.45 + egui::emath::easing::sin_in_out(t) * 0.55;
        let radius = side * 0.15;
        let across = (size * dir).abs();
        let curl = Curl {
            dir,
            len: e * ((across.x + across.y) * 0.98 + PI * radius),
            radius,
            roll: false,
            held: (t * 2.5).min(1.0),
            shift: vec2(-0.10, -0.42) * side * e * e,
            face_down: t > FACE_DOWN,
        };
        let mut q = p.clone();
        q.multiply_opacity(1.0 - ((t - FACE_DOWN) / (1.0 - FACE_DOWN)).clamp(0.0, 1.0));
        self.paint_curled(&q, item, curl);
        true
    }

    fn paint_curled(&self, p: &Painter, item: &BoardItem, curl: Curl) {
        let mut flat = item.clone();
        flat.rotation = 0.0;
        let rect = self.item_screen_rect(item);
        let sheet = capture(p, |q| self.paint_note_sheet(q, &flat), rect);
        let writing = capture(p, |q| self.paint_writing(q, &flat), rect);
        let Some(sheet) = sheet else { return };
        let mut resting = p.clone();
        // A sheet still coming down casts its shadow only where it already lies.
        let down = if curl.roll { (1.0 - curl.len / rect.height().max(1.0)).powi(6) } else { 1.0 };
        resting.multiply_opacity((1.0 - curl.held) * down);
        self.paint_note_shadow(&resting, item);
        paint_sheet(p, rect, item.rotation.to_radians(), &sheet, writing.as_ref(), &curl);
    }
}

/// Run `paint` and take what it drew off the canvas again, as triangles. The first shape stays
/// apart from the rest: it is the bare paper, which also makes the back of the sheet.
fn capture(p: &Painter, paint: impl FnOnce(&Painter), rect: Rect) -> Option<[Mesh; 2]> {
    let ctx = p.ctx();
    let layer = p.layer_id();
    let start = ctx.graphics_mut(|g| g.entry(layer).next_idx().0);
    paint(&p.with_clip_rect(rect.expand(1.0)));
    let shapes: Vec<Shape> = ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let taken: Vec<Shape> = list.all_entries().skip(start).map(|c| c.shape.clone()).collect();
        (0..taken.len()).for_each(|i| list.reset_shape(ShapeIdx(start + i)));
        taken
    });
    let atlas = ctx.fonts(|f| f.font_image_size());
    let mut tess = Tessellator::new(ctx.pixels_per_point(), ctx.tessellation_options(|o| *o), atlas, Vec::new());
    let mut out = [Mesh::default(), Mesh::default()];
    for (i, s) in shapes.into_iter().filter(|s| *s != Shape::Noop).enumerate() {
        tess.tessellate_shape(s, &mut out[(i > 0) as usize]);
    }
    (!out[0].is_empty()).then_some(out)
}

#[derive(Clone, Copy)]
struct V {
    pos: Pos2,
    uv: Pos2,
    color: Color32,
    /// Distance along the curl's direction.
    s: f32,
}

/// Convex piece of a triangle; cutting one by parallel lines never needs more than five corners.
#[derive(Clone, Copy)]
struct Piece {
    v: [V; 6],
    n: usize,
}

impl Piece {
    fn add(&mut self, v: V) {
        if self.n < 6 {
            self.v[self.n] = v;
            self.n += 1;
        }
    }

    /// The parts before and after `at`. Both get the very same points on the cut, so no gap shows.
    fn cut(&self, at: f32) -> (Piece, Piece) {
        let none = Piece { v: self.v, n: 0 };
        let (mut a, mut b) = (none, none);
        for i in 0..self.n {
            let (p, q) = (self.v[i], self.v[(i + 1) % self.n]);
            if p.s <= at { a.add(p) } else { b.add(p) }
            if (p.s <= at) != (q.s <= at) {
                let (lo, hi) = if p.s < q.s { (p, q) } else { (q, p) };
                let t = ((at - lo.s) / (hi.s - lo.s)).clamp(0.0, 1.0);
                let m = V {
                    pos: lo.pos.lerp(hi.pos, t),
                    uv: lo.uv.lerp(hi.uv, t),
                    color: lerp_color(lo.color, hi.color, t),
                    s: at,
                };
                a.add(m);
                b.add(m);
            }
        }
        (a, b)
    }
}

/// Where the light comes from: above, left of the board.
const LIGHT: [f32; 3] = [-0.33, -0.50, 0.80];

/// The bent surface: where a point of the flat sheet ends up, and how much light it gets.
struct Bend {
    curl: Curl,
    center: Pos2,
    rad: f32,
    /// The sheet leaves the board here, measured along the direction.
    from: f32,
    /// Direction on screen.
    dir: Vec2,
}

impl Bend {
    fn along(&self, p: Pos2) -> f32 {
        (p - self.center).dot(self.curl.dir)
    }

    /// Angle around the cylinder and height above the board.
    fn angle(&self, s: f32) -> f32 {
        let a = ((s - self.from) / self.curl.radius).max(0.0);
        if self.curl.roll { a } else { a.min(PI) }
    }

    fn place(&self, v: &V) -> Pos2 {
        let r = self.curl.radius;
        let a = self.angle(v.s);
        let (mut to, mut z) = (v.s, 0.0);
        if a > 0.0 {
            to = self.from + r * a.sin();
            z = r * (1.0 - a.cos());
            if a >= PI && !self.curl.roll {
                to -= v.s - self.from - PI * r;
            }
        }
        let flat = rotate_about(self.center, v.pos + self.curl.dir * (to - v.s), self.rad);
        // Seen slightly from below, so height shows as a small rise.
        flat + vec2(-0.05, -0.13) * z + self.curl.shift
    }

    /// Brightness, 1 = lying flat.
    fn light(&self, s: f32, back: bool) -> f32 {
        let (sin, cos) = self.angle(s).sin_cos();
        let up = if back { -1.0 } else { 1.0 };
        let lit = (-(self.dir.x * LIGHT[0] + self.dir.y * LIGHT[1]) * sin + cos * LIGHT[2]) * up / LIGHT[2];
        // A soft shine runs along the fold.
        let shine = if back { 0.16 * (-((self.angle(s) - 2.15) / 0.38).powi(2)).exp() } else { 0.0 };
        (1.0 + (lit - 1.0) * 0.42 + shine).clamp(0.66, 1.22)
    }
}

fn shade(c: Color32, k: f32) -> Color32 {
    if k <= 1.0 {
        let f = |x: u8| (x as f32 * k) as u8;
        Color32::from_rgba_premultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
    } else {
        lerp_color(c, Color32::from_white_alpha(c.a()), ((k - 1.0) * 1.6).min(0.6))
    }
}

/// The underside: same paper, paler; white paper gets a slightly cooler back so it still reads.
fn underside(face: Color32) -> Color32 {
    let l = 0.299 * face.r() as f32 + 0.587 * face.g() as f32 + 0.114 * face.b() as f32;
    if l > 236.0 {
        Color32::from_rgb(0xE2, 0xE3, 0xE6)
    } else {
        lerp_color(face, Color32::WHITE, if l < 90.0 { 0.22 } else { 0.48 })
    }
}

fn paint_sheet(p: &Painter, rect: Rect, rad: f32, sheet: &[Mesh; 2], writing: Option<&[Mesh; 2]>, curl: &Curl) {
    let half = rect.size() * 0.5;
    let far = (half * curl.dir).abs();
    let far = far.x + far.y;
    let dir = rotate_about(Pos2::ZERO, curl.dir.to_pos2(), rad).to_vec2();
    let b = Bend { curl: *curl, center: rect.center(), rad, from: far - curl.len, dir };
    let feather = 1.0 / p.pixels_per_point();

    let turn = if curl.roll { PI * 1.5 } else { PI };
    let slices = if curl.roll { SLICES * 3 / 2 } else { SLICES };
    let cut = |i: usize| b.from + curl.radius * turn * i as f32 / slices as f32;
    // One bucket for what lies flat, one per slice, one for the part folded right over.
    let mut paper = vec![Mesh::default(); slices + 2];
    let mut ink = vec![Mesh::default(); slices + 2];
    let is_back = |i: usize| i > slices || (i > 0 && (i as f32 - 0.5) / slices as f32 * turn > FRAC_PI_2);

    let face = sheet[0].vertices.iter().map(|v| v.color).max_by_key(|c| c.a()).unwrap_or(Color32::WHITE);
    let opaque = face.a().max(1);
    let pale = underside(Color32::from_rgb(
        (face.r() as u32 * 255 / opaque as u32) as u8,
        (face.g() as u32 * 255 / opaque as u32) as u8,
        (face.b() as u32 * 255 / opaque as u32) as u8,
    ));
    let quarter = slices / if curl.roll { 3 } else { 2 };
    let edge_s = cut(quarter);
    let mut edge: Option<(f32, f32)> = None;
    let side = curl.dir.rot90();

    let mut bend = |m: &Mesh, out: &mut Vec<Mesh>, paper: bool| {
        for t in m.indices.chunks_exact(3) {
            let v = [0, 1, 2].map(|k| {
                let v = m.vertices[t[k] as usize];
                V { pos: v.pos, uv: v.uv, color: v.color, s: b.along(v.pos) }
            });
            let most = v[0].s.max(v[1].s).max(v[2].s);
            let mut rest = Piece { v: [v[0], v[1], v[2], v[0], v[0], v[0]], n: 3 };
            for (i, out) in out.iter_mut().enumerate() {
                let none = Piece { n: 0, ..rest };
                let piece = if i > slices {
                    if curl.roll {
                        break; // Inside the scroll.
                    }
                    std::mem::replace(&mut rest, none)
                } else if most <= cut(i) {
                    std::mem::replace(&mut rest, none)
                } else {
                    let (a, z) = rest.cut(cut(i));
                    rest = z;
                    a
                };
                let back = is_back(i);
                if piece.n >= 3 && (paper || !back) {
                    let base = out.vertices.len() as u32;
                    for v in &piece.v[..piece.n] {
                        let color = if back { pale.gamma_multiply(v.color.a() as f32 / 255.0) } else { v.color };
                        out.vertices.push(Vertex { pos: b.place(v), uv: v.uv, color: shade(color, b.light(v.s, back)) });
                        if paper && v.color.a() >= opaque && (v.s - edge_s).abs() < 0.01 {
                            let at = (v.pos - b.center).dot(side);
                            edge = Some(edge.map_or((at, at), |(lo, hi)| (lo.min(at), hi.max(at))));
                        }
                    }
                    for k in 1..piece.n as u32 - 1 {
                        out.add_triangle(base, base + k, base + k + 1);
                    }
                }
                if rest.n < 3 {
                    break;
                }
            }
        }
    };
    bend(&sheet[0], &mut paper, true);
    bend(&sheet[1], &mut ink, false);
    if let Some(w) = writing {
        bend(&w[0], &mut ink, false);
        bend(&w[1], &mut ink, false);
    }

    // The outermost line of the bend has no edge of its own; soften it like the others.
    if let Some((lo, hi)) = edge.filter(|e| e.1 - e.0 > 1.0) {
        let at = |t: f32| {
            let pos = b.center + side * t + curl.dir * edge_s;
            b.place(&V { pos, uv: Pos2::ZERO, color: face, s: edge_s })
        };
        let c = shade(face, b.light(edge_s, false));
        let m = &mut paper[quarter];
        let base = m.vertices.len() as u32;
        for t in [lo, hi] {
            m.colored_vertex(at(t), c);
            m.colored_vertex(at(t) + b.dir * feather, Color32::TRANSPARENT);
        }
        m.add_triangle(base, base + 1, base + 3);
        m.add_triangle(base, base + 3, base + 2);
    }

    let outline = |m: &[Mesh]| hull(m.iter().flat_map(|m| &m.vertices).filter(|v| v.color.a() > opaque / 2).map(|v| v.pos).collect());
    let rise = (curl.len / (curl.radius * PI)).min(1.0);
    let strength = p.opacity();
    if curl.held > 0.01 {
        let far = curl.radius * 0.35 * curl.held;
        soft_shadow(p, &outline(&paper), vec2(1.0, 4.0) + vec2(0.1, 0.5) * far, 6.0 + far * 0.7, 74.0 * curl.held * strength);
    }
    let (mut below, mut above) = (Mesh::default(), Mesh::default());
    for i in 0..slices + 2 {
        if i == 0 && curl.face_down {
            continue;
        }
        let to = if is_back(i) { &mut above } else { &mut below };
        to.append(std::mem::take(&mut paper[i]));
        if !curl.face_down {
            to.append(std::mem::take(&mut ink[i]));
        }
    }
    let flap = std::slice::from_ref(&above);
    let flap = if above.is_empty() { Vec::new() } else { outline(flap) };
    // Painter opacity is already in the captured colours, so the meshes go in as they are.
    let mut plain = p.clone();
    plain.set_opacity(1.0);
    plain.add(below);
    soft_shadow(p, &flap, vec2(1.0, 3.0) + b.dir * -curl.radius * 0.12, curl.radius * 0.38 + 2.0, 60.0 * rise * strength);
    plain.add(above);
}

/// A blurred dark copy of a convex outline: darkest inside, fading out over `blur` around the edge.
fn soft_shadow(p: &Painter, pts: &[Pos2], offset: Vec2, blur: f32, alpha: f32) {
    const RINGS: usize = 7;
    if pts.len() < 3 || alpha < 2.0 {
        return;
    }
    let mid = (pts.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / pts.len() as f32 + offset).to_pos2();
    let mut m = Mesh::default();
    m.colored_vertex(mid, Color32::from_black_alpha(alpha as u8));
    let n = pts.len() as u32;
    for i in 0..RINGS {
        let t = i as f32 / (RINGS - 1) as f32;
        let dark = 1.0 - t * t * (3.0 - 2.0 * t);
        let grow = blur * (t * 1.7 - 0.8);
        for q in pts {
            let d = *q + offset - mid;
            let r = d.length();
            m.colored_vertex(mid + d / r.max(0.01) * (r + grow).max(0.0), Color32::from_black_alpha((alpha * dark) as u8));
        }
        let ring = 1 + i as u32 * n;
        for k in 0..n {
            let l = (k + 1) % n;
            if i == 0 {
                m.add_triangle(0, ring + k, ring + l);
            } else {
                m.add_triangle(ring + k - n, ring + k, ring + l);
                m.add_triangle(ring + k - n, ring + l, ring + l - n);
            }
        }
    }
    let mut q = p.clone();
    q.set_opacity(1.0);
    q.add(m);
}

/// Convex hull, clockwise on screen.
fn hull(mut pts: Vec<Pos2>) -> Vec<Pos2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| (*a - *b).length_sq() < 0.25);
    if pts.len() < 3 {
        return pts;
    }
    let mut out: Vec<Pos2> = Vec::with_capacity(32);
    for pass in 0..2 {
        let start = out.len();
        for i in 0..pts.len() {
            let q = pts[if pass == 0 { i } else { pts.len() - 1 - i }];
            while out.len() >= start + 2 {
                let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
                if (b - a).x * (q - b).y - (b - a).y * (q - b).x > 0.0 {
                    break;
                }
                out.pop();
            }
            out.push(q);
        }
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32) -> V {
        V { pos: pos2(x, y), uv: Pos2::ZERO, color: Color32::WHITE, s: y }
    }

    #[test]
    fn cutting_keeps_every_bit_of_the_sheet() {
        let area = |p: &Piece| {
            (1..p.n.max(1) - 1).map(|i| ((p.v[i].pos - p.v[0].pos).rot90().dot(p.v[i + 1].pos - p.v[0].pos)).abs() * 0.5).sum::<f32>()
        };
        let whole = Piece { v: [v(0.0, 0.0), v(100.0, 10.0), v(20.0, 90.0), v(0.0, 0.0), v(0.0, 0.0), v(0.0, 0.0)], n: 3 };
        let (mut rest, mut sum) = (whole, 0.0);
        for at in [5.0, 10.0, 33.0, 34.0, 89.0] {
            let (a, b) = rest.cut(at);
            if a.n >= 3 {
                sum += area(&a);
            }
            rest = b;
        }
        assert!((sum + area(&rest) - area(&whole)).abs() < 0.1);
    }

    #[test]
    fn the_flat_part_does_not_move_and_the_bend_is_smooth() {
        let curl = Curl { dir: vec2(0.0, 1.0), len: 60.0, radius: 12.0, roll: false, held: 0.0, shift: Vec2::ZERO, face_down: false };
        let b = Bend { curl, center: Pos2::ZERO, rad: 0.0, from: 40.0, dir: curl.dir };
        assert_eq!(b.place(&v(7.0, 39.0)), pos2(7.0, 39.0));
        let mut last = b.place(&v(0.0, 39.0));
        for i in 1..=122 {
            let p = b.place(&v(0.0, 39.0 + i as f32 * 0.5));
            assert!((p - last).length() < 0.62, "jump at {i}");
            last = p;
        }
        assert!(last.y < 40.0, "folded back over itself");
    }

    #[test]
    fn hull_of_a_square_with_points_inside() {
        let h = hull(vec![pos2(0.0, 0.0), pos2(5.0, 5.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(3.0, 9.0), pos2(0.0, 10.0)]);
        assert_eq!(h.len(), 4);
    }
}
