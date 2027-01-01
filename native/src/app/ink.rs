use super::extras::item_rect;
use super::*;
use std::borrow::Cow;

pub(super) const LIGHT_INK: &str = "#ECECEF";
pub(super) const DARK_INK: &str = "#1E1E1E";
pub(super) const INKS: [[&str; 4]; 3] = [
    [LIGHT_INK, LIGHT_INK, DARK_INK, DARK_INK],
    ["#A0A0AA", "#D8D8DE", "#44444E", "#5B5B66"],
    ["#5A5A68", "#9292A0", "#70707C", "#858591"],
];
const WHITE: &str = "#FFFFFF";
const BLACK: &str = "#000000";
const PENS: [(&str, &str); 3] = [("Red", "#DE3B3B"), ("Green", "#239A52"), ("Blue", "#2B84DE")];
const MARKERS: [(&str, &str); 4] = [("Yellow", "#FFD400"), ("Green", "#3DDC6B"), ("Blue", "#35B5FF"), ("Pink", "#FF5FA8")];
const BRUSH_SIZES: [f32; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
const MARKER_SIZES: [f32; 6] = [8.0, 12.0, 20.0, 32.0, 48.0, 64.0];
const MARKER_OPACITY: f32 = 0.4;
const ERASER_SIZES: [f32; 8] = [2.0, 4.0, 8.0, 16.0, 24.0, 40.0, 64.0, 100.0];
const SIZE_W: f32 = 96.0;
pub(super) const REACH: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dab {
    Set(usize),
    Own(Color32),
}

#[derive(Clone, Copy)]
struct Choice {
    color: Dab,
    other: Dab,
    size: f32,
}

pub(super) struct Ink {
    pen: Choice,
    marker: Choice,
    eraser_size: f32,
    pub rail: Workspace,
    pub switched: f64,
    pub fading: HashMap<String, f32>,
    fresh: Option<String>,
}

impl Default for Ink {
    fn default() -> Self {
        let first = |size| Choice { color: Dab::Set(0), other: Dab::Set(1), size };
        Self {
            pen: first(BRUSH_SIZES[2]),
            marker: first(MARKER_SIZES[2]),
            eraser_size: ERASER_SIZES[3],
            rail: Workspace::Moodboard,
            switched: f64::MIN,
            fading: HashMap::new(),
            fresh: None,
        }
    }
}

pub(super) fn is_stroke(i: &BoardItem) -> bool {
    i.r#type == "stroke"
}

pub(super) fn width_of(i: &BoardItem) -> f32 {
    i.thickness.unwrap_or(BRUSH_SIZES[2])
}

fn path_in(item: &BoardItem, r: Rect) -> impl Iterator<Item = Pos2> + '_ {
    item.points.iter().map(move |q| r.min + vec2(q[0], q[1]) * r.size())
}

fn mid(a: Pos2, b: Pos2) -> Pos2 {
    a.lerp(b, 0.5)
}

fn thinned(pts: impl IntoIterator<Item = Pos2>, gap: f32) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = Vec::new();
    let mut last = None;
    for q in pts {
        last = Some(q);
        if out.last().is_none_or(|o| o.distance(q) >= gap) {
            out.push(q);
        }
    }
    if let Some(q) = last.filter(|q| out.last() != Some(q)) {
        if out.len() > 1 && out[out.len() - 1].distance(q) < gap * 0.5 {
            out.pop();
        }
        out.push(q);
    }
    out
}

fn smoothed(mut v: Vec<Pos2>) -> Vec<Pos2> {
    for _ in 0..2 {
        let old = v.clone();
        for i in 1..v.len().saturating_sub(1) {
            v[i] = mid(mid(old[i - 1], old[i + 1]), old[i]);
        }
    }
    v
}

fn curve(v: &[Pos2]) -> Vec<Pos2> {
    let n = v.len();
    if n < 3 {
        return v.to_vec();
    }
    let mut out = vec![v[0]];
    for i in 1..n - 1 {
        let a = if i == 1 { v[0] } else { mid(v[i - 1], v[i]) };
        let b = if i == n - 2 { v[n - 1] } else { mid(v[i], v[i + 1]) };
        let steps = ((a.distance(v[i]) + v[i].distance(b)) * 0.35).sqrt().ceil().clamp(1.0, 12.0) as usize;
        out.extend((1..=steps).map(|k| {
            let t = k as f32 / steps as f32;
            a.lerp(v[i], t).lerp(v[i].lerp(b, t), t)
        }));
    }
    out
}

pub(super) fn paint(p: &Painter, item: &BoardItem, rect: Rect, zoom: f32) {
    let opacity = item.opacity.unwrap_or(1.0).clamp(0.0, 1.0);
    let col = parse_hex(item.color.as_deref().unwrap_or(LIGHT_INK)).unwrap_or(Color32::GRAY).gamma_multiply(opacity);
    let width = (width_of(item) * zoom).max(0.3);
    let v = curve(&thinned(path_in(item, rect), 0.8));
    match v.as_slice() {
        [] => {}
        [dot] => {
            p.circle_filled(*dot, width * 0.5, col);
        }
        _ => {
            if opacity > 0.999 && width > 2.0 {
                let sharp = |w: &[Pos2]| (w[1] - w[0]).normalized().dot((w[2] - w[1]).normalized()) < 0.85;
                for q in v.windows(3).filter(|w| sharp(w)).map(|w| w[1]).chain([v[0], v[v.len() - 1]]) {
                    p.circle_filled(q, width * 0.5 - 0.4, col);
                }
            }
            p.add(egui::Shape::line(v, Stroke::new(width, col)));
        }
    }
}

pub(super) fn paint_mini(p: &Painter, item: &BoardItem, r: Rect, k: f32) {
    let mut small = item.clone();
    small.thickness = Some(width_of(item).max(0.8 / k.max(1e-4)));
    paint(p, &small, r, k);
}

fn off_segment(q: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let t = if d == Vec2::ZERO { 0.0 } else { ((q - a).dot(d) / d.length_sq()).clamp(0.0, 1.0) };
    q.distance(a + d * t)
}

pub(super) fn touches(item: &BoardItem, at: Pos2, reach: f32) -> bool {
    swept_hit(item, at, at, reach.max(width_of(item) * 0.5))
}

// check the full drag so a fast pass cannot skip a thin stroke
fn swept_hit(item: &BoardItem, a: Pos2, b: Pos2, reach: f32) -> bool {
    let r = item_rect(item);
    let local = |p| r.center() + world_to_local(r, item.rotation, p);
    let (a, b) = (local(a), local(b));
    if !r.expand(reach).intersects(Rect::from_two_pos(a, b)) {
        return false;
    }
    let mut path = path_in(item, r);
    let Some(mut c) = path.next() else { return false };
    if off_segment(c, a, b) <= reach {
        return true;
    }
    for d in path {
        if off_segment(a, c, d) <= reach {
            return true;
        }
        if a != b {
            let cross = |u: Vec2, v: Vec2| u.x * v.y - u.y * v.x;
            let ab = |q: Pos2| cross(b - a, q - a);
            let cd = |q: Pos2| cross(d - c, q - c);
            if (ab(c) * ab(d) < 0.0 && cd(a) * cd(b) < 0.0)
                || off_segment(b, c, d) <= reach || off_segment(d, a, b) <= reach
            {
                return true;
            }
        }
        c = d;
    }
    false
}

pub(super) fn inked<'a>(items: &[BoardItem], item: &'a BoardItem, tone: Tone) -> Cow<'a, BoardItem> {
    let turn = |hex: &Option<String>| -> Option<String> {
        let (ink, rest) = hex.as_deref()?.split_at_checked(7)?;
        let to = INKS.iter().find(|i| [i[0], i[3]].iter().any(|k| k.eq_ignore_ascii_case(ink)))?[tone as usize];
        (!to.eq_ignore_ascii_case(ink)).then(|| format!("{to}{rest}"))
    };
    let new = [turn(&item.color), turn(&item.stroke), turn(&item.fill), turn(&item.border_color)];
    if is_sticky(item) || new.iter().all(|c| c.is_none()) {
        return Cow::Borrowed(item);
    }
    let c = item_rect(item).center();
    let under = |h: &BoardItem| {
        let filled = match h.r#type.as_str() {
            "image" | "swatch" | "palette" | "link" => true,
            "shape" => h.fill.as_deref().is_some_and(|f| parse_hex(f).is_some_and(|f| f.a() > 128)),
            _ => is_sticky(h),
        };
        filled && h.z <= item.z && h.id != item.id && {
            let d = world_to_local(item_rect(h), h.rotation, c);
            d.x.abs() <= h.w * 0.5 && d.y.abs() <= h.h * 0.5
        }
    };
    if items.iter().any(under) {
        return Cow::Borrowed(item);
    }
    let mut out = item.clone();
    for (slot, new) in [&mut out.color, &mut out.stroke, &mut out.fill, &mut out.border_color].into_iter().zip(new) {
        if new.is_some() {
            *slot = new;
        }
    }
    Cow::Owned(out)
}

pub(super) fn riders(items: &[BoardItem]) -> Vec<(&BoardItem, &BoardItem)> {
    let hosts: Vec<&BoardItem> = items.iter().filter(|i| i.r#type == "image" || is_sticky(i)).collect();
    let on = |s: &BoardItem| {
        let c = item_rect(s).center();
        let holds = |h: &&&BoardItem| {
            let d = world_to_local(item_rect(h), h.rotation, c);
            h.z <= s.z && d.x.abs() <= h.w * 0.5 && d.y.abs() <= h.h * 0.5
        };
        hosts.iter().filter(holds).max_by_key(|h| h.z).copied()
    };
    items.iter().filter(|i| is_stroke(i)).filter_map(|s| Some((s, on(s)?))).collect()
}

impl RefboardApp {
    pub(super) fn shown<'a>(&self, item: &'a BoardItem) -> Cow<'a, BoardItem> {
        let b = self.active_board();
        inked(&b.items, item, Tone::of(&b.background))
    }

    pub(super) fn has_tools(&self) -> bool {
        self.workspace != Workspace::Reference
    }

    pub(super) fn drawing(&self) -> bool {
        matches!(self.tool, Tool::Brush | Tool::Highlighter | Tool::Eraser)
    }

    pub(super) fn use_tool(&mut self, tool: Tool) {
        self.workspace = match tool {
            Tool::Brush | Tool::Highlighter | Tool::Eraser => Workspace::Whiteboard,
            Tool::Swatch | Tool::Section => Workspace::Moodboard,
            Tool::Select | Tool::Pan | Tool::Zoom => self.workspace,
            _ if self.has_tools() => self.workspace,
            _ => Workspace::Moodboard,
        };
        self.tool = tool;
        if SHAPES.iter().any(|s| s.0 == tool) {
            self.shape_group_tool = tool;
        }
        if self.drawing() {
            self.selected.clear();
        }
    }

    pub(super) fn open_view(&mut self, ws: Workspace) {
        self.workspace = ws;
        self.tool = Tool::Select;
        if ws == Workspace::Whiteboard {
            self.use_tool(Tool::Brush);
        }
    }

    pub(super) fn new_whiteboard(&mut self) {
        self.create_board("Whiteboard".into(), 0, None);
        self.active_board_mut().background = "bg-studio-light".into();
        self.open_view(Workspace::Whiteboard);
        self.schedule_save();
        self.show_toast("Whiteboard created", false);
    }

    pub(super) fn with_ink(&self, ids: &[String], locked_too: bool) -> Vec<String> {
        let mut out = ids.to_vec();
        for (s, host) in riders(&self.active_board().items) {
            let held = locked_too || !(s.locked || host.locked);
            if held && ids.contains(&host.id) && !out.contains(&s.id) {
                out.push(s.id.clone());
            }
        }
        out
    }

    fn colors(&self, tool: Tool) -> Vec<(&'static str, &'static str)> {
        if tool == Tool::Highlighter {
            return MARKERS.to_vec();
        }
        let both = if self.default_text_color() == DARK_INK { [("Black", DARK_INK), ("White", WHITE)] } else { [("White", LIGHT_INK), ("Black", BLACK)] };
        both.into_iter().chain(PENS).collect()
    }

    fn choice(&mut self, tool: Tool) -> &mut Choice {
        if tool == Tool::Highlighter { &mut self.ink.marker } else { &mut self.ink.pen }
    }

    fn hex(&self, tool: Tool, dab: Dab) -> String {
        match dab {
            Dab::Set(n) => self.colors(tool)[n].1.into(),
            Dab::Own(c) => color_to_hex(c),
        }
    }

    fn style(&self, tool: Tool) -> (String, f32, f32) {
        let marker = tool == Tool::Highlighter;
        let c = if marker { self.ink.marker } else { self.ink.pen };
        (self.hex(tool, c.color), c.size * self.reading_scale(), if marker { MARKER_OPACITY } else { 1.0 })
    }

    pub(super) fn ink_hex(&self) -> String {
        self.style(self.tool).0
    }

    pub(super) fn set_ink(&mut self, hex: &str) {
        let Some(c) = parse_hex(hex) else { return };
        self.choice(self.tool).color = Dab::Own(c.to_opaque());
    }

    pub(super) fn step_width(&mut self, by: isize) {
        let (size, sizes): (&mut f32, &[f32]) = match self.tool {
            Tool::Eraser => (&mut self.ink.eraser_size, &ERASER_SIZES),
            Tool::Highlighter => (&mut self.ink.marker.size, &MARKER_SIZES),
            _ => (&mut self.ink.pen.size, &BRUSH_SIZES),
        };
        let next = if by > 0 { sizes.iter().find(|s| **s > *size) } else { sizes.iter().rev().find(|s| **s < *size) };
        if let Some(next) = next {
            *size = *next;
        }
    }

    pub(super) fn swap_ink(&mut self) {
        let c = self.choice(self.tool);
        (c.color, c.other) = (c.other, c.color);
    }

    pub(super) fn default_ink(&mut self) {
        let c = self.choice(self.tool);
        (c.color, c.other) = (Dab::Set(0), Dab::Set(1));
    }

    pub(super) fn ink_colored(&self, item: &mut BoardItem) {
        if self.workspace != Workspace::Whiteboard {
            return;
        }
        let hex = self.style(Tool::Brush).0;
        match item.r#type.as_str() {
            "shape" => {
                item.fill = Some(format!("{hex}14"));
                item.stroke = Some(hex);
            }
            "separator" | "arrow" => item.color = Some(hex),
            _ => {}
        }
    }

    fn stroke_item(&self, tool: Tool, pts: &[Pos2]) -> Option<BoardItem> {
        let (color, width, opacity) = self.style(tool);
        let (zoom, first) = (self.vp.zoom, *pts.first()?);
        let span = pts.iter().map(|q| q.distance(first)).fold(0.0, f32::max) * zoom;
        if tool == Tool::Highlighter && span < 4.0 {
            return None;
        }
        let gap = if tool == Tool::Highlighter { (width * 0.3).max(3.0 / zoom) } else { 3.0 / zoom };
        let v = if span < 1.5 { vec![first] } else { smoothed(thinned(pts.iter().copied(), gap)) };
        let b = Rect::from_points(&v).expand(width * 0.5);
        let r = Rect::from_center_size(b.center(), b.size().max(Vec2::splat(12.0 * self.reading_scale())));
        let part = |x: f32| (x * 1e5).round() / 1e5;
        let mut i = BoardItem::new("stroke", r.left(), r.top(), r.width(), r.height());
        i.points = v.iter().map(|q| [part((q.x - r.left()) / r.width()), part((q.y - r.top()) / r.height())]).collect();
        i.color = Some(color);
        i.thickness = Some(width);
        i.opacity = (opacity < 1.0).then_some(opacity);
        Some(i)
    }

    fn drawn(&self, tool: Tool, pts: &[Pos2], cur: Pos2, straight: bool) -> Option<BoardItem> {
        let start = *pts.first()?;
        if straight {
            return self.stroke_item(tool, &[start, constrain_line(start, cur, true, self.vp.zoom)]);
        }
        let mut all = pts.to_vec();
        all.push(cur);
        self.stroke_item(tool, &all)
    }

    fn pointer_path(&self, ctx: &egui::Context) -> Vec<Pos2> {
        ctx.input(|i| {
            let mut v = Vec::new();
            for e in &i.events {
                match e {
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } => v = vec![*pos],
                    egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: false, .. } => break,
                    egui::Event::PointerMoved(q) => v.push(*q),
                    _ => {}
                }
            }
            v
        })
        .into_iter()
        .map(|q| self.screen_to_world(q))
        .collect()
    }

    pub(super) fn start_ink(&mut self, ctx: &egui::Context, at: Pos2) {
        self.selected.clear();
        let at = self.pointer_path(ctx).first().copied().unwrap_or_else(|| self.screen_to_world(at));
        self.interaction = Some(match self.tool {
            Tool::Eraser => Interaction::Erase { gone: HashSet::new(), last: at },
            tool => Interaction::Ink { tool, pts: vec![at], cur: at },
        });
    }

    pub(super) fn move_ink(&self, ctx: &egui::Context, now: &mut Interaction) {
        let path = self.pointer_path(ctx);
        match now {
            Interaction::Ink { pts, cur, .. } => {
                let gap = 1.5 / self.vp.zoom;
                for q in path {
                    if pts.last().is_none_or(|o| o.distance(q) >= gap) {
                        pts.push(q);
                    }
                    *cur = q;
                }
            }
            Interaction::Erase { gone, last } => {
                if gone.is_empty() && path.is_empty() {
                    self.erase_between(*last, *last, gone);
                }
                for q in path {
                    self.erase_between(*last, q, gone);
                    *last = q;
                }
            }
            _ => {}
        }
    }

    fn erase_between(&self, a: Pos2, b: Pos2, gone: &mut HashSet<String>) {
        // the cursor stays the same size on screen as the board zooms
        let reach = self.ink.eraser_size * 0.5 / self.vp.zoom;
        let items = &self.active_board().items;
        let folded: Vec<Rect> = items.iter().filter(|i| i.r#type == "section" && i.collapsed).map(item_rect).collect();
        for i in items.iter().filter(|i| is_stroke(i) && !i.locked) {
            let hidden = || folded.iter().any(|r| r.contains(item_rect(i).center()));
            let near = || swept_hit(i, a, b, reach + width_of(i) * 0.5);
            if !gone.contains(&i.id) && near() && !hidden() {
                gone.insert(i.id.clone());
            }
        }
    }

    pub(super) fn finish_ink(&mut self, done: Interaction, straight: bool) {
        match done {
            Interaction::Ink { tool, pts, cur } => {
                let Some(mut item) = self.drawn(tool, &pts, cur, straight) else { return };
                self.push_undo();
                item.z = self.next_z();
                self.ink.fresh = Some(item.id.clone());
                self.active_board_mut().items.push(item);
            }
            Interaction::Erase { gone, .. } if !gone.is_empty() => {
                self.push_undo();
                self.show_removal(&gone.iter().cloned().collect::<Vec<_>>());
                self.active_board_mut().items.retain(|i| !gone.contains(&i.id));
            }
            _ => return,
        }
        self.schedule_save();
        self.ctx.request_repaint();
    }

    pub(super) fn paint_ink(&mut self, ctx: &egui::Context, p: &Painter, light: bool, in_canvas: bool, space: bool) {
        let mut fading = HashMap::new();
        let straight = ctx.input(|i| i.modifiers.shift);
        let at = ctx.input(|i| i.pointer.hover_pos());
        let busy = matches!(self.interaction, Some(Interaction::Ink { .. } | Interaction::Erase { .. }));
        let show = self.drawing() && (busy || (in_canvas && !space && self.interaction.is_none()));
        match &self.interaction {
            Some(Interaction::Ink { tool, pts, cur }) => {
                if let Some(i) = self.drawn(*tool, pts, *cur, straight) {
                    self.paint_item(p, &i, light);
                }
            }
            Some(Interaction::Erase { gone, .. }) => fading.extend(gone.iter().map(|id| (id.clone(), 0.25))),
            None if show && self.tool == Tool::Eraser => {
                if let Some(q) = at.map(|q| self.screen_to_world(q)) {
                    let mut under = HashSet::new();
                    self.erase_between(q, q, &mut under);
                    fading.extend(under.into_iter().map(|id| (id, 0.35)));
                }
            }
            _ => {}
        }
        if let Some(id) = self.ink.fresh.take() {
            if let Some(i) = self.active_board().items.iter().find(|i| i.id == id) {
                self.paint_item(p, i, light);
            }
        }
        if fading != self.ink.fading {
            self.ink.fading = fading;
            ctx.request_repaint();
        }
        let Some(q) = at.filter(|_| show) else { return };
        ctx.set_cursor_icon(CursorIcon::None);
        let ring = |r: f32, w: f32, c: Color32| {
            p.circle_stroke(q, r, Stroke::new(w, c));
        };
        if self.tool == Tool::Eraser {
            let radius = self.ink.eraser_size * 0.5;
            ring(radius + 1.0, 1.0, Color32::BLACK);
            ring(radius - 0.25, 1.5, Color32::WHITE);
            return;
        }
        let (hex, width, opacity) = self.style(self.tool);
        let r = (width * self.vp.zoom * 0.5).max(2.0);
        p.circle_filled(q, r, parse_hex(&hex).unwrap_or(Color32::GRAY).gamma_multiply(opacity));
        ring(r + 0.5, 1.0, Color32::WHITE);
        ring(r + 1.5, 1.0, Color32::BLACK);
    }

    pub(super) fn draw_ink_bar(&mut self, ctx: &egui::Context, top_pad: f32) -> Option<LayerId> {
        let widths = matches!(self.tool, Tool::Brush | Tool::Highlighter);
        let erasing = self.tool == Tool::Eraser;
        let fits = erasing || widths || matches!(self.tool, Tool::Shape | Tool::Ellipse | Tool::Separator | Tool::Arrow);
        let free = self.modal.is_none() && self.lightbox.is_none() && self.click_through.is_none() && !self.tool_mode_active() && !self.panels_hidden;
        let show = fits && free && self.workspace == Workspace::Whiteboard && self.selected.is_empty();
        let alpha = ease(ctx, Id::new("ink_bar_anim"), show, T_STATE);
        if !show || alpha <= 0.01 {
            return None;
        }
        let tool = self.tool;
        let colors = if erasing { Vec::new() } else { self.colors(tool) };
        let area = self.open_canvas();
        let want = if erasing { SIZE_W } else {
            (colors.len() + 1) as f32 * 24.0 + if widths { 9.0 + SIZE_W } else { 0.0 }
        } + 12.0;
        let x = (self.canvas_rect.center().x - want * 0.5).min(area.right() - want - 6.0).max(area.left() + 6.0);
        let at = pos2(x, self.canvas_rect.top() + 10.0 + top_pad - (1.0 - alpha) * 6.0);
        let room = (area.right() - x - 18.0).max(100.0);
        let shown = egui::Area::new(Id::new("ink_bar_area")).order(Order::Foreground).fixed_pos(at).constrain(false).show(ctx, |ui| {
            float(ui, egui::Margin { left: 6, right: 4, top: 4, bottom: 4 }, alpha, |ui| {
                    ui.set_max_width(room);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        if erasing {
                            inspector::num_box(ui, "Size", &mut self.ink.eraser_size, 2.0..=100.0, " px", SIZE_W);
                            return;
                        }
                        let now = *self.choice(tool);
                        for (n, (name, hex)) in colors.iter().enumerate() {
                            let back = if now.other == Dab::Set(n) { ". Press X to switch" } else { "" };
                            if ink_dot(ui, &format!("{name}{back}"), hex, now.color == Dab::Set(n)).clicked() {
                                self.choice(tool).color = Dab::Set(n);
                            }
                        }
                        let own = matches!(now.color, Dab::Own(_));
                        let hex = [now.color, now.other].into_iter().find(|d| matches!(d, Dab::Own(_)));
                        let dot = ink_dot(ui, "Custom color", &self.hex(tool, hex.unwrap_or(now.color)), own);
                        if hex.is_none() {
                            let own = parse_hex(&self.hex(tool, now.color)).unwrap_or(Color32::GRAY);
                            let line = Stroke::new(1.5_f32, on_color(own));
                            let c = dot.rect.center();
                            ui.painter().line_segment([c - vec2(4.0, 0.0), c + vec2(4.0, 0.0)], line);
                            ui.painter().line_segment([c - vec2(0.0, 4.0), c + vec2(0.0, 4.0)], line);
                        }
                        if dot.clicked() {
                            if let (false, Some(d)) = (own, hex) {
                                self.choice(tool).color = d;
                            }
                            self.toggle_picker(picker::Of::Ink(tool), dot.rect);
                        }
                        if !widths {
                            return;
                        }
                        ctx_sep(ui);
                        let c = self.choice(tool);
                        inspector::num_box(ui, "Size", &mut c.size, 1.0..=100.0, " px", SIZE_W);
                    });
                });
        });
        self.context_bar_rect = shown.response.rect;
        Some(shown.response.layer_id)
    }

    pub(super) fn stroke_color_button(&mut self, ui: &mut egui::Ui, item: &BoardItem) {
        let item = &self.shown(item).into_owned();
        let col = parse_hex(item.color.as_deref().unwrap_or(LIGHT_INK)).unwrap_or(Color32::GRAY);
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(ROW), Sense::click());
        ui.painter().circle_filled(r.center(), 8.0, col);
        ui.painter().circle_stroke(r.center(), 8.0, Stroke::new(1.0_f32, if resp.hovered() { th().text } else { th().text_muted }));
        if resp.has_focus() {
            focus_ring(ui.painter(), r, R_SM);
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Color"));
        let resp = resp.on_hover_text("Color");
        let popup = ui.make_persistent_id("stroke_colors");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        let colors = self.colors(if item.opacity.is_some_and(|o| o < 1.0) { Tool::Highlighter } else { Tool::Brush });
        let mut pick = None;
        egui::popup::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(colors.len() as f32 * 24.0);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.horizontal(|ui| {
                for (name, hex) in &colors {
                    if ink_dot(ui, name, hex, item.color.as_deref() == Some(*hex)).clicked() {
                        pick = Some(*hex);
                    }
                }
            });
        });
        if let Some(hex) = pick {
            ui.memory_mut(|m| m.close_popup());
            self.push_undo();
            if let Some(s) = self.active_board_mut().items.iter_mut().find(|i| i.id == item.id && !i.locked) {
                s.color = Some(hex.into());
            }
            self.schedule_save();
        }
    }
}

fn ink_dot(ui: &mut egui::Ui, name: &str, hex: &str, on: bool) -> egui::Response {
    let resp = dot_btn(ui, parse_hex(hex).unwrap_or(Color32::GRAY), on);
    named(ui, resp, name, on)
}

fn named(ui: &egui::Ui, resp: egui::Response, name: &str, on: bool) -> egui::Response {
    if resp.has_focus() {
        focus_ring(ui.painter(), resp.rect, R_SM);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
    resp.on_hover_text(name)
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::*;
    use egui::{Event, Modifiers, PointerButton};

    fn rig() -> Rig {
        let mut r = Rig::new();
        r.app.active_board_mut().items.clear();
        r.key(Key::B, Modifiers::NONE);
        assert!(r.app.workspace == Workspace::Whiteboard && r.app.tool == Tool::Brush);
        r
    }

    fn strokes(r: &Rig) -> Vec<BoardItem> {
        r.app.active_board().items.iter().filter(|i| is_stroke(i)).cloned().collect()
    }

    fn ends(i: &BoardItem) -> (Pos2, Pos2) {
        let v: Vec<Pos2> = path_in(i, item_rect(i)).collect();
        (v[0], v[v.len() - 1])
    }

    #[test]
    fn the_brush_draws_many_strokes_and_each_is_one_undo() {
        let mut r = rig();
        for n in 0..3 {
            let y = 300.0 + n as f32 * 60.0;
            r.drag(pos2(300.0, y), pos2(500.0, y + 40.0));
            assert_eq!(strokes(&r).len(), n + 1);
        }
        assert!(r.app.tool == Tool::Brush && r.app.selected.is_empty());
        let (a, b) = ends(&strokes(&r)[0]);
        let (from, to) = (r.app.screen_to_world(pos2(300.0, 300.0)), r.app.screen_to_world(pos2(500.0, 340.0)));
        assert!(a.distance(from) < 1.0 && b.distance(to) < 1.0, "{a:?} {b:?}");
        r.app.undo();
        assert_eq!(strokes(&r).len(), 2);
        r.app.redo();
        assert_eq!(strokes(&r).len(), 3);
    }

    #[test]
    fn every_pointer_position_counts_even_in_one_frame() {
        let mut r = rig();
        let at = |x: f32, y: f32| pos2(300.0 + x, 300.0 + y);
        let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        r.hover(at(-80.0, 0.0));
        let mut all = vec![Event::PointerMoved(at(0.0, 0.0)), press(at(0.0, 0.0), true)];
        all.extend((1..=40).map(|i| Event::PointerMoved(at(i as f32 * 5.0, if i <= 20 { i as f32 * 5.0 } else { 200.0 - i as f32 * 5.0 }))));
        all.extend([press(at(200.0, 0.0), false), Event::PointerMoved(at(400.0, 300.0))]);
        r.frame(all);
        r.frame(vec![]);
        let s = strokes(&r);
        assert_eq!(s.len(), 1);
        let b = item_rect(&s[0]).size() * r.app.vp.zoom;
        assert!((b.x - 204.0).abs() < 6.0 && (b.y - 100.0).abs() < 12.0, "the way to the start and after the end do not count: {b:?}");
    }

    #[test]
    fn a_click_makes_a_dot_with_the_brush_only() {
        let mut r = rig();
        r.click(pos2(400.0, 400.0));
        assert_eq!(strokes(&r)[0].points.len(), 1);
        r.key(Key::B, Modifiers::SHIFT);
        r.click(pos2(600.0, 400.0));
        assert_eq!(strokes(&r).len(), 1);
        r.drag(pos2(500.0, 300.0), pos2(700.0, 300.0));
        assert_eq!(strokes(&r)[1].opacity, Some(MARKER_OPACITY));
    }

    #[test]
    fn shift_draws_straight_and_escape_drops_only_the_stroke() {
        let mut r = rig();
        r.mods = Modifiers::SHIFT;
        r.drag(pos2(300.0, 300.0), pos2(500.0, 312.0));
        r.mods = Modifiers::NONE;
        let (a, b) = ends(&strokes(&r)[0]);
        assert!((a.y - b.y).abs() < 0.1, "{a:?} {b:?}");

        r.hover(pos2(300.0, 400.0));
        r.button(pos2(300.0, 400.0), PointerButton::Primary, true);
        r.frame(vec![Event::PointerMoved(pos2(400.0, 420.0))]);
        r.key(Key::Escape, Modifiers::NONE);
        r.button(pos2(400.0, 420.0), PointerButton::Primary, false);
        assert!(strokes(&r).len() == 1 && r.app.tool == Tool::Brush);
        r.key(Key::Escape, Modifiers::NONE);
        assert!(r.app.tool == Tool::Select && r.app.workspace == Workspace::Whiteboard);
    }

    #[test]
    fn eraser_size_changes_hits_without_changing_the_pen() {
        let mut r = rig();
        let pen = r.app.ink.pen.size;
        r.drag(pos2(300., 300.), pos2(500., 300.));
        r.key(Key::E, Modifiers::NONE);
        r.settle();
        assert!(r.app.context_bar_rect.width() >= SIZE_W);
        r.drag(pos2(340., 312.), pos2(410., 312.));
        assert_eq!(strokes(&r).len(), 1);
        r.key(Key::CloseBracket, Modifiers::NONE);
        assert_eq!(r.app.ink.eraser_size, 24.);
        r.drag(pos2(340., 312.), pos2(410., 312.));
        assert!(strokes(&r).is_empty());
        r.app.undo();
        assert_eq!(strokes(&r).len(), 1);
        r.key(Key::OpenBracket, Modifiers::NONE);
        assert_eq!(r.app.ink.eraser_size, 16.);
        assert_eq!(r.app.ink.pen.size, pen);
        let bar = r.app.context_bar_rect.center();
        r.drag(bar, bar + vec2(22., 0.));
        assert!(r.app.ink.eraser_size > 16.);
    }

    #[test]
    fn eraser_reach_tracks_the_cursor_at_each_zoom() {
        let mut r = rig();
        r.drag(pos2(300., 300.), pos2(500., 300.));
        r.key(Key::E, Modifiers::NONE);
        let line = strokes(&r).remove(0);
        let (start, end) = ends(&line);
        let middle = start.lerp(end, 0.5);
        for zoom in [0.1, 1., 8.] {
            r.app.vp.zoom = zoom;
            for size in [2., 16., 100.] {
                r.app.ink.eraser_size = size;
                let radius = size * 0.5 / zoom + width_of(&line) * 0.5;
                for offset in [-0.05, 0.05] {
                    let p = middle + vec2(0., radius + offset);
                    let mut hits = HashSet::new();
                    r.app.erase_between(p, p, &mut hits);
                    assert_eq!(hits.contains(&line.id), offset < 0., "{size} at {zoom}");
                }
            }
        }
    }

    #[test]
    fn fast_eraser_checks_the_complete_path() {
        let mut i = BoardItem::new("stroke", 0., 0., 100., 100.);
        i.points = vec![[0.5, 0.], [0.5, 1.]];
        let hit = |item: &BoardItem, y| swept_hit(item, pos2(-10000., y), pos2(10000., y), 1.);
        assert!(hit(&i, 50.) && hit(&i, 101.) && !hit(&i, 102.));
        i.points.truncate(1);
        assert!(hit(&i, 0.) && !hit(&i, 50.));
        i.points.clear();
        assert!(!hit(&i, 0.));
    }

    #[test]
    fn the_eraser_takes_whole_free_strokes_in_one_step() {
        let mut r = rig();
        for y in [300.0, 340.0, 380.0, 420.0] {
            r.drag(pos2(300.0, y), pos2(500.0, y));
        }
        r.app.active_board_mut().items[2].locked = true;
        let mut note = BoardItem::new("sticky", -400.0, -300.0, 2000.0, 1500.0);
        note.z = -5;
        r.app.active_board_mut().items.push(note);
        r.key(Key::E, Modifiers::NONE);
        let steps = r.app.undo_stack.len();
        r.drag(pos2(600.0, 300.0), pos2(600.0, 420.0));
        assert_eq!((strokes(&r).len(), r.app.undo_stack.len()), (4, steps), "nothing was touched");
        r.drag(pos2(400.0, 290.0), pos2(400.0, 385.0));
        assert_eq!((strokes(&r).len(), r.app.active_board().items.len()), (2, 3));
        assert!(strokes(&r)[0].locked);
        r.app.undo();
        assert_eq!(strokes(&r).len(), 4);
    }

    #[test]
    fn an_own_color_is_picked_without_an_undo_step() {
        let mut r = rig();
        r.app.open_picker(picker::Of::Ink(Tool::Brush), None, true);
        r.app.pick(Color32::from_rgb(1, 2, 3));
        assert_eq!((r.app.ink_hex().as_str(), r.app.undo_stack.len()), ("#010203", 0));
        r.app.cancel_picker();
        assert_ne!(r.app.ink_hex(), "#010203");
    }

    #[test]
    fn only_the_line_itself_is_clicked() {
        let mut r = rig();
        let a = r.asset(40, 30);
        let id = r.image(&a, -100.0, -100.0, 200.0, 200.0);
        let ring: Vec<Pos2> = (0..=40).map(|i| (Vec2::angled(i as f32 / 40.0 * std::f32::consts::TAU) * 80.0).to_pos2()).collect();
        let mut s = r.app.stroke_item(Tool::Brush, &ring).unwrap();
        s.z = 9;
        let sid = s.id.clone();
        r.app.active_board_mut().items.push(s);
        r.key(Key::V, Modifiers::NONE);
        let (middle, edge) = (r.at(0.0, 0.0), r.at(80.0, 0.0));
        r.click(middle);
        assert_eq!(r.app.selected, vec![id.clone()]);
        r.click(edge);
        assert_eq!(r.app.selected, vec![sid.clone()]);
    }

    #[test]
    fn a_drawing_goes_with_its_picture() {
        let mut r = rig();
        let a = r.asset(40, 30);
        let id = r.image(&a, -100.0, -100.0, 200.0, 200.0);
        for x in [0.0, 400.0] {
            let mut s = r.app.stroke_item(Tool::Brush, &[pos2(x, 0.0), pos2(x + 40.0, 30.0)]).unwrap();
            s.z = r.app.next_z();
            r.app.active_board_mut().items.push(s);
        }
        let (on, off) = (strokes(&r)[0].clone(), strokes(&r)[1].clone());
        r.key(Key::V, Modifiers::NONE);
        r.app.state.settings.snap_enabled = false;
        let (from, to) = (r.at(-60.0, -60.0), r.at(-60.0, 140.0));
        r.drag(from, to);
        assert!((r.item(&on.id).y - on.y - 200.0).abs() < 1.0);
        assert_eq!(r.item(&off.id).y, off.y);
        r.app.selected = vec![id.clone()];
        r.app.duplicate_selected();
        assert_eq!((strokes(&r).len(), r.app.selected.len()), (3, 2));
        r.app.selected = vec![id];
        r.app.delete_selected();
        assert!(strokes(&r).len() == 2 && !strokes(&r).iter().any(|s| s.id == on.id));
    }

    #[test]
    fn auto_arrange_keeps_drawings_on_their_pictures() {
        let mut r = rig();
        let a = r.asset(40, 30);
        let first = r.image(&a, 0.0, 0.0, 200.0, 150.0);
        r.image(&a, 900.0, 700.0, 400.0, 300.0);
        r.image(&a, -900.0, 300.0, 100.0, 75.0);
        for at in [pos2(100.0, 75.0), pos2(3000.0, 3000.0)] {
            let mut s = r.app.stroke_item(Tool::Brush, &[at - vec2(20.0, 10.0), at + vec2(20.0, 10.0)]).unwrap();
            s.z = 50;
            r.app.active_board_mut().items.push(s);
        }
        let free = strokes(&r)[1].clone();
        r.app.selected.clear();
        r.app.auto_arrange();
        let (pic, on) = (r.item(&first), strokes(&r)[0].clone());
        assert!((item_rect(&pic).center() - item_rect(&on).center()).length() < 0.5);
        assert!((on.w / pic.w - 0.22).abs() < 0.03, "it takes the size of the picture too");
        assert_eq!(strokes(&r)[1], free);
    }

    #[test]
    fn corners_scale_the_line_and_sides_do_not() {
        let mut r = rig();
        r.drag(pos2(300.0, 300.0), pos2(500.0, 400.0));
        r.key(Key::V, Modifiers::NONE);
        let was = strokes(&r)[0].clone();
        r.app.selected = vec![was.id.clone()];
        let c = r.at(was.x + was.w, was.y + was.h);
        r.drag(c, c + vec2(was.w, was.h) * r.app.vp.zoom);
        let big = r.item(&was.id);
        assert!((big.w / was.w - 2.0).abs() < 0.1 && (width_of(&big) / width_of(&was) - 2.0).abs() < 0.1, "{}", big.w / was.w);
        let side = r.at(big.x + big.w, big.y + big.h * 0.5);
        r.drag(side, side + vec2(100.0, 0.0));
        let wide = r.item(&was.id);
        assert!(wide.w > big.w + 50.0 && wide.h == big.h && width_of(&wide) == width_of(&big));
    }

    #[test]
    fn a_new_whiteboard_is_white_and_ready_and_strokes_survive_saving() {
        let mut r = Rig::new();
        let ctx = r.ctx.clone();
        r.app.run_actions(&ctx, ["new_whiteboard"]);
        r.settle();
        let b = r.app.active_board();
        assert!(b.background == "bg-studio-light" && b.items.is_empty() && r.app.tool == Tool::Brush);
        r.drag(pos2(300.0, 300.0), pos2(500.0, 400.0));
        let s = strokes(&r)[0].clone();
        assert_eq!(s.color.as_deref(), Some(DARK_INK));
        let back: BoardItem = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        let plain = serde_json::to_string(&BoardItem::new("text", 0.0, 0.0, 1.0, 1.0)).unwrap();
        assert!(!plain.contains("points") && !plain.contains("opacity"));
    }

    #[test]
    fn brackets_change_the_width_and_shapes_take_the_ink() {
        let mut r = rig();
        let thin = r.app.style(Tool::Brush).1;
        r.key(Key::CloseBracket, Modifiers::NONE);
        r.key(Key::CloseBracket, Modifiers::NONE);
        assert_eq!(r.app.style(Tool::Brush).1, thin * 4.0);
        r.key(Key::OpenBracket, Modifiers::NONE);
        assert_eq!(r.app.style(Tool::Brush).1, thin * 2.0);
        r.key(Key::X, Modifiers::NONE);
        assert_eq!((r.app.ink.pen.color, r.app.ink.pen.other), (Dab::Set(1), Dab::Set(0)));
        r.app.ink.pen.color = Dab::Own(Color32::RED);
        r.key(Key::D, Modifiers::NONE);
        assert_eq!((r.app.ink.pen.color, r.app.ink.pen.other), (Dab::Set(0), Dab::Set(1)));
        r.app.ink.pen.color = Dab::Set(2);
        r.key(Key::U, Modifiers::NONE);
        assert!(r.app.workspace == Workspace::Whiteboard);
        r.drag(pos2(300.0, 300.0), pos2(500.0, 400.0));
        let shape = r.app.active_board().items[0].clone();
        assert_eq!((shape.r#type.as_str(), shape.stroke.as_deref()), ("shape", Some(PENS[0].1)));
        r.key(Key::K, Modifiers::NONE);
        assert!(r.app.tool == Tool::Section && r.app.workspace == Workspace::Moodboard, "a tool opens a view that has it");
        r.key(Key::B, Modifiers::SHIFT);
        r.key(Key::B, Modifiers::SHIFT);
        assert!(r.app.tool == Tool::Brush && r.app.workspace == Workspace::Whiteboard);
    }
}
