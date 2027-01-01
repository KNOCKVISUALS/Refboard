use super::*;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Level {
    Off,
    Subtle,
    Full,
}

thread_local!(static LEVEL: Cell<Level> = const { Cell::new(Level::Full) });

pub(super) fn level() -> Level {
    LEVEL.get()
}

pub(super) fn secs(t: f32) -> f32 {
    if level() == Level::Off { 0.0 } else { t }
}

const ENTER: f32 = 0.30;
const APART: f64 = 0.030;
const SLIDE: f32 = 0.20;
const TURN: f32 = 0.32;
const FLIP: f32 = 0.26;
const DRAIN: f32 = 0.32;
const SETTLE: f32 = 0.24;
const BOARD: f32 = 0.22;
const PICK: f32 = 0.13;
const LEAVE: f32 = 0.17;
const PEEL_OFF: f32 = 0.46;
const MANY: usize = 80;

#[derive(Clone, Copy, PartialEq)]
enum Move {
    Enter,
    Slide(Vec2),
    Turn(f32),
    Flip(bool, f32),
    Gray(bool),
    Settle,
}

impl Move {
    fn time(self) -> f32 {
        match self {
            Move::Enter => ENTER,
            Move::Slide(_) => SLIDE,
            Move::Turn(_) => TURN,
            Move::Flip(..) => FLIP,
            Move::Gray(_) => DRAIN,
            Move::Settle => SETTLE,
        }
    }

    fn reshapes(self) -> bool {
        matches!(self, Move::Slide(_) | Move::Turn(_) | Move::Flip(..))
    }
}

struct Exit {
    item: BoardItem,
    since: f64,
    from: f32,
}

struct Reveal {
    item: String,
    asset: String,
    before: TextureHandle,
    queued: f64,
    start: Option<f64>,
}

#[derive(Default)]
pub(super) struct Stage {
    reveal: Option<Reveal>,
    acts: HashMap<String, (Move, f64)>,
    exits: Vec<Exit>,
    lifted: Vec<(String, f32)>,
    board: Option<(f32, f64)>,
    value: Option<(bool, f64)>,
    picked: HashMap<String, (bool, f64)>,
    windows_animates: Option<bool>,
}

impl Stage {
    pub(super) fn clear(&mut self) {
        *self = Self { windows_animates: self.windows_animates, ..Default::default() };
    }

    pub(super) fn moving(&self, id: &str) -> bool {
        self.acts.get(id).is_some_and(|a| a.0.reshapes() || a.0 == Move::Enter)
    }

    pub(super) fn leaving(&self) -> bool {
        !self.exits.is_empty()
    }

    #[cfg(test)]
    pub(super) fn busy(&self) -> bool {
        !self.acts.is_empty() || !self.exits.is_empty() || !self.lifted.is_empty() || self.board.is_some() || self.value.is_some()
    }
}

impl RefboardApp {
    fn time(&self) -> f64 {
        self.ctx.input(|i| i.time)
    }

    pub(super) fn start_reveal(&mut self, item: &str, old: &str, new: &str) {
        if let Some(tex) = self.tex(old) {
            self.stage.reveal = Some(Reveal {
                item: item.into(), asset: new.into(), before: tex.clone(), queued: self.time(), start: None,
            });
        }
    }

    pub(super) fn tick_reveal(&mut self, ctx: &egui::Context) {
        let Some(mut effect) = self.stage.reveal.take() else {return};
        let now = self.time();
        if !self.active_board().items.iter().any(|i| i.id == effect.item && i.asset_id.as_ref() == Some(&effect.asset)) {
            return;
        }
        if self.tex(&effect.asset).is_none() {
            if now-effect.queued > 3. {return}
            ctx.request_repaint_after(Duration::from_millis(150));
        } else {
            let start = *effect.start.get_or_insert(now);
            if level() == Level::Off || now-start >= 0.28 || self.interaction.is_some() {return}
            ctx.request_repaint();
        }
        self.stage.reveal = Some(effect);
    }

    pub(super) fn reveal_image(&self, p: &Painter, item: &BoardItem, r: Rect, new: Option<egui::TextureId>) -> bool {
        let Some(fx) = self.stage.reveal.as_ref().filter(|e| e.item == item.id && self.picture_ids.is_none()) else {return false};
        let (Some(start),Some(tex)) = (fx.start,new) else {
            self.paint_board_image(p,item,fx.before.id(),r);
            return true;
        };
        let t = egui::emath::easing::cubic_in_out(((self.time()-start) as f32/0.28).clamp(0.,1.));
        if level() == Level::Subtle || item.grayscale || self.board_all_gray() {
            self.paint_board_image(p,item,tex,r);
            let mut fading=p.clone();
            fading.multiply_opacity(1.-t);
            self.paint_board_image(&fading,item,fx.before.id(),r);
        } else {
            let bounds=Rect::from_center_size(r.center(),super::extras::rotated_size(item)*self.vp.zoom);
            let x=egui::lerp(bounds.x_range(),t);
            let mut left=p.clip_rect();
            left.max.x=left.max.x.min(x);
            let mut right=p.clip_rect();
            right.min.x=right.min.x.max(x);
            self.paint_board_image(&p.with_clip_rect(left),item,tex,r);
            self.paint_board_image(&p.with_clip_rect(right),item,fx.before.id(),r);
        }
        true
    }

    pub(super) fn tick_motion(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true))));
        if self.stage.windows_animates.is_none() || focused {
            self.stage.windows_animates = Some(cfg!(test) || win32::animations_enabled());
        }
        let now = match self.state.settings.motion.as_str() {
            "off" => Level::Off,
            "subtle" => Level::Subtle,
            _ if self.stage.windows_animates == Some(false) => Level::Subtle,
            _ => Level::Full,
        };
        if now == Level::Off && level() != now {
            self.stage.clear();
            self.glide = None;
        }
        LEVEL.set(now);
    }

    pub(super) fn next_motion(&mut self) {
        let (id, name) = match self.state.settings.motion.as_str() {
            "subtle" => ("off", "Motion is off"),
            "off" => ("full", "Motion is full"),
            _ => ("subtle", "Motion is subtle"),
        };
        self.state.settings.motion = id.into();
        self.schedule_save();
        self.show_toast(name, false);
    }

    pub(super) fn motion_held_back(&self) -> bool {
        self.stage.windows_animates == Some(false) && self.state.settings.motion == "full"
    }

    fn act(&mut self, id: &str, m: Move) {
        if level() == Level::Off || (level() == Level::Subtle && matches!(m, Move::Turn(_) | Move::Flip(..) | Move::Settle)) {
            return;
        }
        let now = self.time();
        self.stage.acts.insert(id.into(), (m, now));
        self.ctx.request_repaint();
    }

    fn mark_picked(&mut self, now: f64) {
        let mut old = std::mem::take(&mut self.stage.picked);
        if level() == Level::Off {
            return;
        }
        let hovered = self.hovered_id.iter().filter(|h| !self.selected.contains(h)).map(|h| (h, false));
        let marks = self.selected.iter().take(MANY).map(|s| (s, true)).chain(hovered);
        self.stage.picked = marks
            .map(|(id, on)| match old.remove(id) {
                Some(was) if was.0 == on => (id.clone(), was),
                _ => (id.clone(), (on, now)),
            })
            .collect();
        if self.stage.picked.values().any(|p| ((now - p.1) as f32) < PICK) {
            self.ctx.request_repaint();
        }
    }

    pub(super) fn picked_for(&self, id: &str) -> f32 {
        let since = self.stage.picked.get(id).map_or(f64::MIN, |p| p.1);
        egui::emath::easing::cubic_out(((self.time() - since) as f32 / PICK).clamp(0.0, 1.0))
    }

    pub(super) fn show_arrival(&mut self, ids: &[String]) {
        for (n, id) in ids.iter().take(MANY).enumerate() {
            self.stage.exits.retain(|e| &e.item.id != id);
            let note = self.active_board().items.iter().any(|i| &i.id == id && is_sticky(i));
            if note && level() == Level::Full {
                self.stick_note(id);
            } else {
                self.act(id, Move::Enter);
                if let Some(a) = self.stage.acts.get_mut(id).filter(|_| level() == Level::Full) {
                    a.1 += n.min(12) as f64 * APART;
                }
            }
        }
    }

    pub(super) fn show_copies(&mut self, ids: &[String], from: Vec2) {
        for id in ids.iter().take(MANY) {
            self.act(id, Move::Slide(from));
        }
    }

    pub(super) fn show_removal(&mut self, ids: &[String]) {
        let items = &self.active_board().items;
        let gone: Vec<BoardItem> = items.iter().filter(|i| ids.contains(&i.id)).map(|i| detached(i, items)).collect();
        self.leave(gone);
    }

    fn leave(&mut self, gone: Vec<BoardItem>) {
        if level() == Level::Off || gone.is_empty() {
            return;
        }
        let since = self.time();
        let view = self.canvas_rect;
        let faded = std::mem::take(&mut self.ink.fading);
        let seen = gone.into_iter().filter(|i| view.intersects(self.item_screen_rect(i).expand(40.0))).take(MANY);
        let exits: Vec<Exit> = seen.map(|item| Exit { from: faded.get(&item.id).copied().unwrap_or(1.0), item, since }).collect();
        self.stage.exits.extend(exits);
        let over = self.stage.exits.len().saturating_sub(MANY);
        self.stage.exits.drain(..over);
        self.ctx.request_repaint();
    }

    pub(super) fn show_recolor(&mut self, old: BoardItem) {
        if level() == Level::Full {
            self.leave(vec![old]);
        }
    }

    pub(super) fn show_turn(&mut self, before: &[(String, f32)]) {
        for (id, from) in before.iter().take(MANY) {
            self.act(id, Move::Turn(*from));
        }
    }

    pub(super) fn show_flip(&mut self, ids: &[String], horizontal: bool) {
        for id in ids.iter().take(MANY) {
            if let Some(r) = self.active_board().items.iter().find(|i| &i.id == id).map(|i| i.rotation) {
                self.act(id, Move::Flip(horizontal, normalize_angle(-r)));
            }
        }
    }

    pub(super) fn show_gray(&mut self, ids: &[String], on: bool) {
        for id in ids.iter().take(MANY) {
            self.act(id, Move::Gray(on));
        }
    }

    pub(super) fn show_board_gray(&mut self, on: bool) {
        if level() != Level::Off {
            self.stage.value = Some((on, self.time()));
            self.ctx.request_repaint();
        }
    }

    pub(super) fn show_board(&mut self, side: f32) {
        self.stage.clear();
        self.peels.clear();
        if level() != Level::Off {
            self.stage.board = Some((side, self.time()));
        }
    }

    pub(super) fn show_restored(&mut self, redo: bool) {
        if level() == Level::Off {
            return;
        }
        let stack = if redo { &self.undo_stack } else { &self.redo_stack };
        let Some(was) = stack.last().map(|s| s.items.clone()) else { return };
        let old: HashMap<&str, &BoardItem> = was.iter().map(|i| (i.id.as_str(), &**i)).collect();
        let items = &self.active_board().items;
        let ids: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        let all: Vec<BoardItem> = was.iter().map(|i| (**i).clone()).collect();
        let gone: Vec<BoardItem> = all.iter().filter(|i| !ids.contains(i.id.as_str())).map(|i| detached(i, &all)).collect();
        let (mut fresh, mut acts, mut sheets) = (Vec::new(), Vec::new(), Vec::new());
        for i in items {
            let Some(o) = old.get(i.id.as_str()) else {
                fresh.push(i.id.clone());
                continue;
            };
            if *o == i {
                continue;
            }
            if (o.flip_h, o.flip_v) != (i.flip_h, i.flip_v) {
                acts.push((i.id.clone(), Move::Flip(o.flip_h != i.flip_h, o.rotation)));
            } else if o.rotation != i.rotation {
                acts.push((i.id.clone(), Move::Turn(o.rotation)));
            } else if o.grayscale != i.grayscale {
                acts.push((i.id.clone(), Move::Gray(i.grayscale)));
            } else if (o.x, o.y) != (i.x, i.y) && (o.w, o.h) == (i.w, i.h) {
                acts.push((i.id.clone(), Move::Slide(vec2(o.x - i.x, o.y - i.y))));
            } else if o.bg != i.bg && is_sticky(i) {
                sheets.push((*o).clone());
            }
        }
        self.show_arrival(&fresh);
        for (id, m) in acts.into_iter().take(MANY) {
            self.act(&id, m);
        }
        for s in sheets.into_iter().take(4) {
            self.show_recolor(s);
        }
        self.leave(gone);
    }

    pub(super) fn finish_moves(&mut self, before: &[BoardItem]) {
        for o in before.iter().take(MANY) {
            let to = self.active_board().items.iter().find(|i| i.id == o.id).map(|i| vec2(o.x - i.x, o.y - i.y));
            if let Some(d) = to.filter(|d| *d != Vec2::ZERO) {
                self.act(&o.id, Move::Slide(d));
            }
        }
    }

    pub(super) fn show_landing(&mut self, ids: &[String]) {
        for id in ids.iter().take(24) {
            self.act(id, Move::Settle);
        }
    }

    pub(super) fn stage_begin(&mut self, ctx: &egui::Context, real: Option<Vec<BoardItem>>) -> Option<Vec<BoardItem>> {
        let now = self.time();
        self.mark_picked(now);
        self.stage.acts.retain(|_, (m, since)| ((now - *since) as f32) < m.time());
        let held: Vec<&str> = match &self.interaction {
            Some(Interaction::Drag { moved: true, items, .. }) => items.iter().map(|d| d.id.as_str()).collect(),
            Some(Interaction::Resize { item_id, .. } | Interaction::Rotate { item_id, .. } | Interaction::ConnectorEnd { item_id, .. }) => {
                vec![item_id.as_str()]
            }
            _ => Vec::new(),
        };
        let crop = self.crop.as_ref().map(|c| c.item_id.as_str());
        let editing = self.editing_id.as_deref();
        self.stage.acts.retain(|id, (m, _)| {
            Some(id.as_str()) != crop && !(m.reshapes() && (held.contains(&id.as_str()) || editing == Some(id.as_str())))
        });

        let step = ctx.input(|i| i.stable_dt).min(0.05) / 0.12;
        for id in held.iter().take(24) {
            if level() == Level::Full && !self.stage.lifted.iter().any(|l| l.0 == **id) {
                self.stage.lifted.push((id.to_string(), 0.0));
            }
        }
        let carried = matches!(self.interaction, Some(Interaction::Drag { .. }));
        let mut settling = false;
        self.stage.lifted.retain_mut(|(id, t)| {
            let goal = if carried && held.contains(&id.as_str()) { 1.0 } else { 0.0 };
            *t = if *t < goal { (*t + step).min(goal) } else { (*t - step).max(goal) };
            settling |= *t != goal;
            goal > 0.0 || *t > 0.0
        });
        if settling || !self.stage.acts.is_empty() {
            ctx.request_repaint();
        }

        if !self.stage.acts.values().any(|a| a.0.reshapes()) {
            return real;
        }
        let real = real.unwrap_or_else(|| self.active_board().items.clone());
        let acts = std::mem::take(&mut self.stage.acts);
        for it in &mut self.active_board_mut().items {
            if let Some((m, since)) = acts.get(&it.id) {
                reshape(it, *m, (now - since) as f32);
            }
        }
        self.stage.acts = acts;
        Some(real)
    }

    pub(super) fn paint_staged(&self, p: &Painter, item: &BoardItem, light: bool) {
        if let Some((_, t)) = self.stage.lifted.iter().find(|l| l.0 == item.id) {
            self.paint_lift_shadow(p, item, *t);
        }
        let Some((m, since)) = self.stage.acts.get(&item.id) else {
            self.paint_item(p, item, light);
            return;
        };
        let t = (self.time() - since) as f32;
        if t < 0.0 {
            return;
        }
        match *m {
            Move::Enter if ink::is_stroke(item) => self.paint_scaled(p, item, light, 1.0, (t / 0.10).min(1.0)),
            Move::Enter if level() == Level::Subtle => {
                self.paint_scaled(p, item, light, 1.0, (t / 0.16).min(1.0));
            }
            Move::Enter => self.paint_scaled(p, item, light, 1.0 - 0.07 * (1.0 - (t / ENTER).min(1.0)).powi(4), (t / 0.12).min(1.0)),
            Move::Settle => {
                let k = (t / SETTLE * std::f32::consts::PI).sin() * (1.0 - t / SETTLE);
                self.paint_scaled(p, item, light, 1.0 - 0.022 * k, 1.0);
            }
            Move::Gray(on) => {
                let e = egui::emath::easing::cubic_in_out((t / DRAIN).clamp(0.0, 1.0));
                let mut view = item.clone();
                view.grayscale = true;
                self.paint_item(p, &view, light);
                view.grayscale = false;
                let c = self.item_screen_rect(item);
                let r = Rect::from_center_size(c.center(), super::extras::rotated_size(item) * self.vp.zoom);
                let level = if on { r.top() + r.height() * e } else { r.bottom() - r.height() * e };
                let below = Rect::from_min_max(pos2(r.left(), level), r.max);
                self.paint_item(&p.with_clip_rect(below.intersect(p.clip_rect())), &view, light);
            }
            _ => {
                self.paint_item(p, item, light);
            }
        }
    }

    fn paint_scaled(&self, p: &Painter, item: &BoardItem, light: bool, k: f32, alpha: f32) {
        let mut q = p.with_clip_rect(p.clip_rect().expand(200.0));
        q.multiply_opacity(alpha);
        let next = || p.ctx().graphics_mut(|g| g.entry(p.layer_id()).next_idx());
        let start = next();
        self.paint_item(&q, item, light);
        let end = next();
        let c = self.item_screen_rect(item).center().to_vec2();
        let tf = egui::emath::TSTransform::new(c * (1.0 - k), k);
        p.ctx().graphics_mut(|g| g.entry(p.layer_id()).transform_range(start, end, tf));
    }

    fn paint_lift_shadow(&self, p: &Painter, item: &BoardItem, t: f32) {
        if matches!(item.r#type.as_str(), "text" | "heading" | "arrow" | "separator" | "section" | "sticky" | "stroke") {
            return;
        }
        let r = self.item_screen_rect(item);
        let t = egui::emath::easing::cubic_out(t);
        for i in 0..7 {
            let r = r.expand(i as f32 * 3.4 - 5.0).translate(vec2(0.0, 9.0 * t));
            let pts = rounding::outline(r, self.corner(item).unwrap_or(5.0) + i as f32 * 3.4, item.rotation.to_radians());
            p.add(egui::Shape::convex_polygon(pts, Color32::from_black_alpha((14.0 * t) as u8), Stroke::NONE));
        }
    }

    pub(super) fn paint_exits(&mut self, p: &Painter, light: bool) {
        if self.stage.exits.is_empty() {
            return;
        }
        let now = self.time();
        let full = level() == Level::Full;
        let time = |e: &Exit| match () {
            _ if ink::is_stroke(&e.item) => 0.12,
            _ if full && is_sticky(&e.item) => PEEL_OFF,
            _ => LEAVE,
        };
        self.stage.exits.retain(|e| ((now - e.since) as f32) < time(e));
        for e in &self.stage.exits {
            let t = (now - e.since) as f32 / time(e);
            if full && is_sticky(&e.item) && self.paint_peeling_off(p, &e.item, t) {
                continue;
            }
            let k = if full && !ink::is_stroke(&e.item) { 1.0 - 0.14 * t * t } else { 1.0 };
            self.paint_scaled(p, &e.item, light, k, e.from * (1.0 - t));
        }
        if !self.stage.exits.is_empty() {
            p.ctx().request_repaint();
        }
    }

    pub(super) fn board_entrance(&mut self, ctx: &egui::Context) -> (f32, f32) {
        let Some((side, since)) = self.stage.board else { return (0.0, 1.0) };
        let t = (self.time() - since) as f32 / BOARD;
        if t >= 1.0 {
            self.stage.board = None;
            return (0.0, 1.0);
        }
        ctx.request_repaint();
        let e = egui::emath::easing::cubic_out(t);
        (if level() == Level::Full { side * 46.0 * (1.0 - e) } else { 0.0 }, e)
    }

    pub(super) fn gray_area(&mut self, ctx: &egui::Context) -> Option<Rect> {
        let on = self.active_board().grayscale;
        let r = self.canvas_rect;
        if let Some((to, since)) = self.stage.value {
            let t = (self.time() - since) as f32 / DRAIN;
            if t < 1.0 && to == on {
                ctx.request_repaint();
                let e = egui::emath::easing::cubic_in_out(t);
                let h = (r.height() * if on { e } else { 1.0 - e }).round();
                return (h >= 1.0).then(|| Rect::from_min_size(r.min, vec2(r.width(), h)));
            }
            self.stage.value = None;
        }
        on.then_some(r)
    }

    pub(super) fn board_all_gray(&self) -> bool {
        self.active_board().grayscale && self.stage.value.is_none()
    }
}

fn detached(it: &BoardItem, all: &[BoardItem]) -> BoardItem {
    let mut it = it.clone();
    if it.r#type == "arrow" {
        let (a, _, b, _) = arrow_endpoints_world(all, &it);
        let f = |v: f32, o: f32, n: f32| Some((v - o) / n.max(1.0));
        (it.x1, it.y1) = (f(a.x, it.x, it.w), f(a.y, it.y, it.h));
        (it.x2, it.y2) = (f(b.x, it.x, it.w), f(b.y, it.y, it.h));
        (it.start_item_id, it.end_item_id) = (None, None);
        (it.w, it.h) = (it.w.max(1.0), it.h.max(1.0));
    }
    it
}

fn reshape(it: &mut BoardItem, m: Move, t: f32) {
    let left = 1.0 - egui::emath::easing::cubic_in_out((t / m.time()).clamp(0.0, 1.0));
    match m {
        Move::Slide(d) => {
            it.x += d.x * left;
            it.y += d.y * left;
            if level() == Level::Full {
                it.y -= (d.length() * 0.06).min(22.) * 4. * left * (1. - left);
            }
        }
        Move::Turn(from) => it.rotation += normalize_angle(from - it.rotation) * left,
        Move::Flip(h, from) => {
            let k = (egui::emath::easing::cubic_in_out((t / FLIP).clamp(0.0, 1.0)) * std::f32::consts::PI).cos();
            if k > 0.0 {
                it.rotation = from;
                if h { it.flip_h = !it.flip_h } else { it.flip_v = !it.flip_v }
            }
            let k = k.abs().max(0.02);
            if h {
                it.x += it.w * (1.0 - k) * 0.5;
                it.w *= k;
            } else {
                it.y += it.h * (1.0 - k) * 0.5;
                it.h *= k;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::*;

    fn rig(motion: &str) -> Rig {
        let mut r = Rig::new();
        r.app.state.settings.motion = motion.into();
        r.app.stage.windows_animates = Some(true);
        r.app.state.settings.pin_topbar = true;
        let mut items = vec![
            BoardItem::new("image", 0.0, 0.0, 200.0, 150.0),
            BoardItem::new("sticky", 240.0, 0.0, 200.0, 200.0),
            BoardItem::new("swatch", 480.0, 0.0, 112.0, 140.0),
        ];
        items[1].text = Some("words".into());
        items[2].hex = Some("#C8553D".into());
        r.app.selected = items.iter().map(|i| i.id.clone()).collect();
        r.app.active_board_mut().items = items;
        r.frame(vec![]);
        r
    }

    fn still(r: &Rig) -> bool {
        !r.app.stage.busy() && !r.app.peels.busy()
    }

    const DOES_SOMETHING: [&str; 6] = ["dup", "del", "rot_cw", "gray", "gray_board", "al_left"];

    #[test]
    fn with_motion_off_nothing_ever_moves() {
        for act in DOES_SOMETHING.into_iter().chain(["undo", "t_sticky", "dup_board", "next_board", "arr_grid"]) {
            let mut r = rig("off");
            let ctx = r.ctx.clone();
            r.app.run_actions(&ctx, [act]);
            assert!(still(&r), "{act}");
            r.frame_after(0.016, vec![]);
            assert!(still(&r) && r.app.glide.is_none(), "{act}");
        }
    }

    #[test]
    fn every_effect_ends_and_the_app_sleeps_again() {
        for act in DOES_SOMETHING {
            let mut r = rig("full");
            let ctx = r.ctx.clone();
            r.app.run_actions(&ctx, [act]);
            assert!(!still(&r), "{act}");
            for _ in 0..80 {
                r.frame_after(0.016, vec![]);
            }
            assert!(still(&r), "{act}");
            r.app.toast = None;
            r.frame(vec![]);
            r.frame(vec![]);
            assert!(r.sleep() >= Duration::from_millis(400), "{act} {:?}", r.sleep());
        }
    }

    #[test]
    fn the_board_never_holds_an_in_between_state() {
        for act in ["del", "dup", "rot_cw", "gray", "flip_h"] {
            let mut r = rig("full");
            let ctx = r.ctx.clone();
            let before = r.app.active_board().items.clone();
            r.app.run_actions(&ctx, [act]);
            let after = r.app.active_board().items.clone();
            assert!(before != after, "{act}");
            for (step, want) in [("", &after), ("undo", &before), ("redo", &after), ("undo", &before)] {
                if !step.is_empty() {
                    r.app.run_actions(&ctx, [step]);
                }
                for _ in 0..4 {
                    r.frame_after(0.03, vec![]);
                    assert!(&r.app.active_board().items == want, "{act} {step}");
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn frame_cost() {
        for motion in ["off", "full"] {
            let mut r = rig(motion);
            let mut items = Vec::new();
            for i in 0..240 {
                let at = pos2((i % 20) as f32 * 50.0, (i / 20) as f32 * 50.0);
                let mut it = BoardItem::new(["sticky", "swatch", "shape"][i % 3], at.x, at.y, 46.0, 46.0);
                it.text = Some("A few words".into());
                it.hex = Some("#C8553D".into());
                items.push(it);
            }
            r.app.active_board_mut().items = items;
            let measure = |r: &mut Rig, n: usize| {
                let mut ms: Vec<f64> = (0..n)
                    .map(|_| {
                        let t = Instant::now();
                        r.frame_after(1.0 / 60.0, vec![]);
                        t.elapsed().as_secs_f64() * 1000.0
                    })
                    .collect();
                ms.sort_by(f64::total_cmp);
                (ms[n / 2], ms[n - 1])
            };
            measure(&mut r, 60);
            println!("{motion}: resting {:.2?} ms (median, worst)", measure(&mut r, 120));
            r.app.selected = r.app.active_board().items.iter().map(|i| i.id.clone()).collect();
            let ctx = r.ctx.clone();
            for act in ["rot_cw", "dup", "del", "undo"] {
                r.app.run_actions(&ctx, [act]);
                println!("{motion}: {act} {:.2?} ms", measure(&mut r, 24));
                measure(&mut r, 60);
            }
        }
    }
}
