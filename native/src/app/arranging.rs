//! Auto-arrange: which items take part, where the block lands, the glide to their new places,
//! and the arrange buttons.

use super::*;
use super::motion::{level, Level};
use super::extras::{item_rect, rotated_size};
use crate::arrange::{self, BoxIn, Layout};

const GLIDE: f32 = 0.35;
/// The last item starts this much later than the first.
const GLIDE_STAGGER: f32 = 0.09;

/// View-only animation after an arrange. The board already holds the final positions, so saving
/// and undo never see anything in between.
pub(super) struct Glide {
    started: Instant,
    board_id: String,
    /// Item id -> (old rect, new rect, delay in seconds)
    moves: HashMap<String, (Rect, Rect, f32)>,
}

/// What is arranged as one piece: a single item, or a whole group.
struct Unit {
    ids: Vec<String>,
    bounds: Rect,
    scalable: bool,
}

fn bounds_of(i: &BoardItem) -> Rect {
    Rect::from_center_size(item_rect(i).center(), rotated_size(i))
}

fn into_units(items: &[&BoardItem], keep_groups: bool) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut groups: HashMap<&str, usize> = HashMap::new();
    for i in items {
        let group = i.group_id.as_deref().filter(|_| keep_groups);
        if let Some(&at) = group.and_then(|g| groups.get(g)) {
            let u = &mut units[at];
            u.ids.push(i.id.clone());
            u.bounds = u.bounds.union(bounds_of(i));
            u.scalable = false;
            continue;
        }
        if let Some(g) = group {
            groups.insert(g, units.len());
        }
        units.push(Unit { ids: vec![i.id.clone()], bounds: bounds_of(i), scalable: i.r#type == "image" });
    }
    units
}

/// Read notes right after the image they are connected to.
fn follow_connectors(units: &mut Vec<Unit>, items: &[BoardItem]) {
    let links: Vec<(&str, &str)> = items
        .iter()
        .filter(|i| i.r#type == "arrow")
        .filter_map(|i| Some((i.start_item_id.as_deref()?, i.end_item_id.as_deref()?)))
        .collect();
    let find = |units: &[Unit], id: &str| units.iter().position(|u| u.ids.iter().any(|x| x == id));
    for (a, b) in links {
        let (Some(ia), Some(ib)) = (find(units, a), find(units, b)) else { continue };
        let (note, anchor) = match (units[ia].scalable, units[ib].scalable) {
            (true, false) => (ib, ia),
            (false, true) => (ia, ib),
            _ => continue,
        };
        let u = units.remove(note);
        let anchor = if note < anchor { anchor - 1 } else { anchor };
        units.insert(anchor + 1, u);
    }
}

/// Nearest place to `block` that clears every obstacle: where it is, or against one of their sides.
fn clear_spot(block: Rect, obstacles: &[Rect], gap: f32) -> Pos2 {
    let free = |r: Rect| obstacles.iter().all(|o| !o.expand(gap - 1.0).intersects(r));
    if free(block) {
        return block.min;
    }
    let size = block.size();
    let mut best: Option<(f32, Pos2)> = None;
    for o in obstacles {
        let (right, left) = (o.right() + gap, o.left() - gap - size.x);
        let (below, above) = (o.bottom() + gap, o.top() - gap - size.y);
        for p in [
            pos2(right, block.top()), pos2(right, o.top()), pos2(left, block.top()), pos2(left, o.top()),
            pos2(block.left(), below), pos2(o.left(), below), pos2(block.left(), above), pos2(o.left(), above),
        ] {
            let d = (p - block.min).length();
            if best.map_or(true, |b| d < b.0) && free(Rect::from_min_size(p, size)) {
                best = Some((d, p));
            }
        }
    }
    best.map(|b| b.1).unwrap_or_else(|| {
        let all = obstacles.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(block);
        pos2(all.right() + gap, all.top())
    })
}

impl RefboardApp {
    /// The one-click button in the top bar, and Ctrl+P.
    pub(super) fn auto_arrange(&mut self) {
        self.last_layout = None;
        self.arrange_with(None, false);
    }

    pub(super) fn arrange_items(&mut self, layout: Layout) {
        self.last_layout = Some(layout);
        self.arrange_with(Some(layout), false);
    }

    /// Arrange the selection, the contents of the one selected section, or otherwise every loose
    /// item on the board. Groups move as one piece, connectors follow what they are attached to;
    /// sections and locked items stay put. `None` picks the best layout by itself; `respace` makes it
    /// do so even when the block already looks tidy, so that a smaller spacing is applied too.
    fn arrange_with(&mut self, layout: Option<Layout>, respace: bool) {
        let items = &self.active_board().items;
        let frozen: HashSet<&str> =
            items.iter().filter(|i| i.locked).filter_map(|i| i.group_id.as_deref()).collect();
        let movable = |i: &BoardItem| {
            !i.locked
                && !matches!(i.r#type.as_str(), "arrow" | "separator" | "section")
                && !i.group_id.as_deref().is_some_and(|g| frozen.contains(g))
        };
        let inside = |s: &BoardItem, i: &BoardItem| item_rect(s).contains(item_rect(i).center());
        let sections: Vec<&BoardItem> = items.iter().filter(|i| i.r#type == "section").collect();

        let only_section = match self.selected.as_slice() {
            [one] => sections.iter().find(|s| &s.id == one && !s.locked).copied(),
            _ => None,
        };
        let whole_board = self.selected.len() < 2 && only_section.is_none();
        let targets: Vec<&BoardItem> = items
            .iter()
            .filter(|i| movable(i))
            .filter(|i| match only_section {
                Some(s) => inside(s, i),
                None if whole_board => !sections.iter().any(|s| inside(s, i)),
                None => self.selected.contains(&i.id),
            })
            .collect();
        let mut units = into_units(&targets, true);
        if units.len() < 2 {
            // Everything picked is one group: arrange what is in it.
            units = into_units(&targets, false);
        }
        if units.len() < 2 {
            self.show_toast("Need at least two unlocked items to arrange", false);
            return;
        }

        // Reading order, so the sequence you already had survives.
        let centers: Vec<_> =
            units.iter().map(|u| (u.bounds.center().x, u.bounds.center().y, u.bounds.height())).collect();
        let mut slots: Vec<Option<Unit>> = units.into_iter().map(Some).collect();
        let mut units: Vec<Unit> =
            arrange::reading_order(&centers).into_iter().filter_map(|i| slots[i].take()).collect();
        follow_connectors(&mut units, items);

        let bounds = units.iter().map(|u| u.bounds).reduce(|a, b| a.union(b)).unwrap_or(Rect::NOTHING);
        let home = only_section.or_else(|| {
            sections.iter().find(|s| !s.locked && targets.iter().all(|i| inside(s, i))).copied()
        });
        let aspect = match home {
            Some(s) => s.w / s.h.max(1.0),
            None => self.canvas_rect.width() / self.canvas_rect.height().max(1.0),
        };
        let boxes: Vec<BoxIn> = units
            .iter()
            .map(|u| BoxIn { w: u.bounds.width(), h: u.bounds.height(), scalable: u.scalable })
            .collect();
        let gap = self.state.settings.arrange_gap;
        let placed = match layout {
            Some(l) => Some(arrange::arrange(&boxes, l, gap, aspect)),
            None => {
                let at: Vec<(f32, f32)> = units.iter().map(|u| (u.bounds.left(), u.bounds.top())).collect();
                arrange::smart(&boxes, if respace { &[] } else { &at }, gap, aspect)
            }
        };
        // Already tidy: keep the layout, but it may still have to move clear of something.
        let tidy = placed.is_none();
        let placed = placed.unwrap_or_else(|| {
            let o = bounds.min;
            units
                .iter()
                .map(|u| arrange::Placed { x: u.bounds.left() - o.x, y: u.bounds.top() - o.y, scale: 1.0 })
                .collect()
        });
        let size = boxes.iter().zip(&placed).fold(Vec2::ZERO, |m, (b, p)| {
            m.max(vec2(p.x + b.w * p.scale, p.y + b.h * p.scale))
        });

        let mut origin = if tidy { bounds.min } else { (bounds.center() - size * 0.5).round() };
        const PAD: f32 = 20.0;
        /// Room for the title inside a section's top edge.
        const HEAD: f32 = 34.0;
        let mut grow = None;
        if let Some(s) = home {
            let r = item_rect(s);
            if !tidy {
                origin = (r.center() - size * 0.5).round();
            }
            origin = origin.max(r.min + vec2(PAD, HEAD));
            let need = r.union(Rect::from_min_size(origin, size).expand(PAD));
            if need != r {
                grow = Some((s.id.clone(), need));
            }
        } else {
            // Don't land on top of things that are staying where they are. For a selection, things
            // it already overlapped don't count.
            let obstacles: Vec<Rect> = items
                .iter()
                .filter(|i| !matches!(i.r#type.as_str(), "arrow" | "separator"))
                .filter(|i| !targets.iter().any(|t| t.id == i.id))
                .map(bounds_of)
                .filter(|r| whole_board || !r.intersects(bounds))
                .collect();
            origin = clear_spot(Rect::from_min_size(origin, size), &obstacles, gap.max(16.0));
        }

        if tidy && grow.is_none() && (origin - bounds.min).length() < 0.5 {
            if whole_board {
                self.fit_all();
            }
            self.show_toast("Already neatly arranged", false);
            return;
        }

        // Item -> (new center, scale)
        let mut moves: HashMap<String, (Pos2, f32)> = HashMap::new();
        let mut rank: HashMap<String, usize> = HashMap::new();
        for (n, (u, p)) in units.iter().zip(&placed).enumerate() {
            let to = origin + vec2(p.x, p.y);
            for i in targets.iter().filter(|i| u.ids.contains(&i.id)) {
                let c = to + (item_rect(i).center() - u.bounds.min) * p.scale;
                moves.insert(i.id.clone(), (c, p.scale));
                rank.insert(i.id.clone(), n);
            }
        }
        let n = moves.len();
        let last = units.len().max(2) as f32 - 1.0;
        self.push_undo();
        let mut glide = HashMap::new();
        let now = Instant::now();
        let shown = self.glide.take(); // Pressed again mid-flight: carry on from what is on screen.
        for it in &mut self.active_board_mut().items {
            let Some(&(c, k)) = moves.get(&it.id) else {
                if let Some((_, r)) = grow.as_ref().filter(|(id, _)| *id == it.id) {
                    (it.x, it.y, it.w, it.h) = (r.left(), r.top(), r.width(), r.height());
                }
                continue;
            };
            let from = shown.as_ref().and_then(|g| g.rect_at(it, now)).unwrap_or_else(|| item_rect(it));
            it.w *= k;
            it.h *= k;
            it.x = c.x - it.w * 0.5;
            it.y = c.y - it.h * 0.5;
            let delay = rank.get(&it.id).map_or(0.0, |&r| r as f32 / last * GLIDE_STAGGER);
            glide.insert(it.id.clone(), (from, item_rect(it), delay));
        }
        let b = self.active_board_mut();
        b.updated_at = now_ms();
        let board_id = b.id.clone();
        if level() != Level::Off {
            self.glide = Some(Glide { started: now, board_id, moves: glide });
        }
        self.schedule_save();
        if whole_board {
            self.fit_all();
        }
        self.show_toast(format!("Arranged {n} items"), false);
    }

    /// Swap in the in-between positions for painting; `glide_end` must get the result back.
    /// Grabbing something, undoing or switching boards simply shows the real positions again.
    pub(super) fn glide_begin(&mut self, ctx: &egui::Context) -> Option<Vec<BoardItem>> {
        let now = Instant::now();
        let g = self.glide.as_ref()?;
        let grabbed = !matches!(self.interaction, None | Some(Interaction::Pan { .. }));
        let done = now.duration_since(g.started).as_secs_f32() >= GLIDE + GLIDE_STAGGER;
        if done || grabbed || self.crop.is_some() || g.board_id != self.active_board().id {
            self.glide = None;
            return None;
        }
        let mut view = self.active_board().items.clone();
        let mut any = false;
        for it in &mut view {
            if let Some(r) = g.rect_at(it, now) {
                (it.x, it.y, it.w, it.h) = (r.left(), r.top(), r.width(), r.height());
                any = true;
            }
        }
        if !any {
            self.glide = None; // Undone.
            return None;
        }
        ctx.request_repaint();
        Some(std::mem::replace(&mut self.active_board_mut().items, view))
    }

    pub(super) fn glide_end(&mut self, real: Option<Vec<BoardItem>>) {
        if let Some(items) = real {
            self.active_board_mut().items = items;
        }
    }

    /// Row of the four arrange buttons. Returns true when one was used.
    pub(super) fn arrange_buttons(&mut self, ui: &mut egui::Ui) -> bool {
        let mut hit = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (layout, icon, tip) in [
                (Layout::Pack, Icon::Pack, "Pack tightly, keep sizes"),
                (Layout::Grid, Icon::Grid, "Even grid"),
                (Layout::Rows, Icon::Rows, "Rows of equal height"),
                (Layout::Columns, Icon::Columns, "Columns of equal width"),
            ] {
                if ui_icon_btn(ui, icon, 15.0, 28.0, false, false, tip).clicked() {
                    self.arrange_items(layout);
                    hit = true;
                }
            }
        });
        hit
    }

    /// The spacing in the details panel: letting go of the slider lays the items out again, the way
    /// they were last arranged.
    pub(super) fn respace_slider(&mut self, ui: &mut egui::Ui) {
        if self.gap_slider(ui) {
            self.arrange_with(self.last_layout, true);
        }
    }

    /// Returns true once a new spacing is settled: the slider let go, or a typed value entered.
    pub(super) fn gap_slider(&mut self, ui: &mut egui::Ui) -> bool {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Spacing").size(11.0).color(th().text_sec));
            ui.spacing_mut().slider_width = 90.0;
            let slider = egui::Slider::new(&mut self.state.settings.arrange_gap, 0.0..=80.0).step_by(1.0);
            let r = ui.add(slider);
            if r.changed() {
                self.gap_changed = true;
                self.schedule_save();
            }
            // A number still being typed is not settled: "4" on the way to "40".
            let typing = ui.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(ui.ctx(), id).is_some());
            !r.dragged() && !typing && std::mem::take(&mut self.gap_changed)
        })
        .inner
    }
}

impl Glide {
    /// Where to draw `it`, or `None` if it is not part of this glide or was changed since.
    fn rect_at(&self, it: &BoardItem, now: Instant) -> Option<Rect> {
        let &(from, to, delay) = self.moves.get(&it.id)?;
        if item_rect(it) != to {
            return None;
        }
        let t = ((now.duration_since(self.started).as_secs_f32() - delay) / GLIDE).clamp(0.0, 1.0);
        Some(from.lerp_towards(&to, egui::emath::easing::cubic_out(t)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::Rig;
    use eframe::egui::Modifiers;

    fn overlaps(items: &[BoardItem]) -> Option<(String, String)> {
        let b: Vec<&BoardItem> = items.iter().filter(|i| i.r#type != "arrow").collect();
        for i in 0..b.len() {
            for j in i + 1..b.len() {
                let framed = |s: &BoardItem, i: &BoardItem| s.r#type == "section" && item_rect(s).contains(item_rect(i).center());
                if framed(b[i], b[j]) || framed(b[j], b[i]) {
                    continue;
                }
                if bounds_of(b[i]).shrink(0.5).intersects(bounds_of(b[j])) && b[i].group_id.is_none() {
                    return Some((b[i].id.clone(), b[j].id.clone()));
                }
            }
        }
        None
    }

    fn geometry(r: &Rig) -> Vec<Rect> {
        r.app.active_board().items.iter().map(item_rect).collect()
    }

    #[test]
    fn auto_arrange_handles_a_real_board() {
        let mut r = Rig::new();
        let a = r.asset(40, 30);
        for i in 0..24 {
            let s = 80.0 + (i * 53 % 420) as f32;
            let ratio = [0.7, 1.0, 1.4, 0.55][i % 4];
            r.image(&a, 700.0 + (i * 131 % 900) as f32, (i * 97 % 600) as f32, s, s * ratio);
        }
        let push = |r: &mut Rig, kind: &str, x: f32, y: f32, w: f32, h: f32| {
            let it = BoardItem::new(kind, x, y, w, h);
            let id = it.id.clone();
            r.app.active_board_mut().items.push(it);
            id
        };
        push(&mut r, "section", 0.0, 0.0, 600.0, 400.0);
        let inside = push(&mut r, "sticky", 50.0, 60.0, 200.0, 140.0);
        let note = push(&mut r, "sticky", 2000.0, 900.0, 200.0, 140.0);
        push(&mut r, "text", 900.0, 300.0, 310.0, 44.0);
        push(&mut r, "swatch", 1000.0, 500.0, 112.0, 140.0);
        let (g1, g2) = (push(&mut r, "swatch", 1100.0, 0.0, 80.0, 90.0), push(&mut r, "swatch", 1150.0, 40.0, 80.0, 90.0));
        let first = r.app.active_board().items[0].id.clone();
        let mut arrow = BoardItem::new("arrow", 0.0, 0.0, 10.0, 10.0);
        arrow.start_item_id = Some(first.clone());
        arrow.end_item_id = Some(note.clone());
        r.app.active_board_mut().items.push(arrow);
        r.app.active_board_mut().items[3].locked = true;
        for i in &mut r.app.active_board_mut().items {
            if i.id == g1 || i.id == g2 {
                i.group_id = Some("g".into());
            }
        }
        let before = geometry(&r);
        r.key(Key::P, Modifiers::COMMAND | Modifiers::CTRL);
        assert_eq!(overlaps(&r.app.active_board().items), None);
        let after = geometry(&r);
        assert_eq!(after[3], before[3], "locked");
        assert_eq!(item_rect(&r.item(&inside)), Rect::from_min_size(pos2(50.0, 60.0), vec2(200.0, 140.0)));
        assert!(((r.item(&g2).x - r.item(&g1).x) - 50.0).abs() < 0.01 && ((r.item(&g2).y - r.item(&g1).y) - 40.0).abs() < 0.01);
        for (i, it) in r.app.active_board().items.iter().enumerate() {
            let (o, n) = (before[i], after[i]);
            if it.r#type == "image" {
                assert!((o.aspect_ratio() / n.aspect_ratio() - 1.0).abs() < 0.001);
            } else {
                assert_eq!(o.size(), n.size());
            }
        }
        let apart = item_rect(&r.item(&first)).distance_to_pos(item_rect(&r.item(&note)).center());
        assert!(apart < 900.0, "connected note is {apart} away");

        // Again: nothing moves and no undo step is added.
        let steps = r.app.undo_stack.len();
        for _ in 0..3 {
            r.app.auto_arrange();
        }
        assert_eq!(geometry(&r), after);
        assert_eq!(r.app.undo_stack.len(), steps);
        r.app.undo();
        assert_eq!(geometry(&r), before);
        r.frame(vec![]);
        assert!(r.app.glide.is_none() || r.app.glide.as_ref().unwrap().started.elapsed().as_secs_f32() < 0.5);
    }

    #[test]
    fn repeated_presses_settle_on_random_boards() {
        for seed in 0..60usize {
            let mut r = Rig::new();
            let a = r.asset(40, 30);
            for i in 0..4 + seed % 25 {
                let v = (i + 1) * (seed * 7 + 31);
                let (w, h) = (60.0 + (v * 37 % 500) as f32, 60.0 + (v * 91 % 400) as f32);
                let (x, y) = ((v * 113 % 1500) as f32, (v * 71 % 1000) as f32);
                if i % 6 == 5 {
                    r.app.active_board_mut().items.push(BoardItem::new("sticky", x, y, 200.0, 140.0));
                } else {
                    r.image(&a, x, y, w, h);
                }
            }
            r.app.auto_arrange();
            let once = geometry(&r);
            assert_eq!(overlaps(&r.app.active_board().items), None);
            r.app.auto_arrange();
            assert_eq!(geometry(&r), once, "seed {seed}");
        }
    }

    #[test]
    fn selection_and_section_contents() {
        let mut r = Rig::new();
        let a = r.asset(40, 30);
        let ids: Vec<String> = (0..5).map(|i| r.image(&a, i as f32 * 30.0, i as f32 * 20.0, 200.0, 150.0)).collect();
        let other = r.image(&a, 2000.0, 0.0, 300.0, 300.0);
        r.app.selected = ids[..4].to_vec();
        let (o, last) = (item_rect(&r.item(&other)), item_rect(&r.item(&ids[4])));
        r.app.auto_arrange();
        assert_eq!((item_rect(&r.item(&other)), item_rect(&r.item(&ids[4]))), (o, last));

        let sec = BoardItem::new("section", -100.0, -100.0, 1500.0, 1200.0);
        let sid = sec.id.clone();
        r.app.active_board_mut().items.push(sec);
        r.app.selected = vec![sid.clone()];
        r.app.auto_arrange();
        let s = item_rect(&r.item(&sid));
        assert!(ids.iter().all(|i| s.contains_rect(item_rect(&r.item(i)))));
        assert_eq!(item_rect(&r.item(&other)), o);
        // One whole group selected: its members get arranged.
        for i in &mut r.app.active_board_mut().items {
            if ids.contains(&i.id) {
                i.group_id = Some("g".into());
                (i.x, i.y) = (0.0, 0.0);
            }
        }
        r.app.selected = ids.clone();
        r.app.auto_arrange();
        assert!((0..5).all(|i| (i + 1..5).all(|j| {
            !item_rect(&r.item(&ids[i])).shrink(0.5).intersects(item_rect(&r.item(&ids[j])))
        })));
    }

    #[test]
    fn glide_is_view_only_and_ends() {
        let mut r = Rig::new();
        let a = r.asset(40, 30);
        for i in 0..9 {
            r.image(&a, i as f32 * 5.0, 0.0, 200.0, 150.0);
        }
        r.app.auto_arrange();
        let done = geometry(&r);
        let ctx = r.ctx.clone();
        let real = r.app.glide_begin(&ctx).expect("gliding");
        assert_ne!(geometry(&r), done, "view differs from the data");
        r.app.glide_end(Some(real));
        assert_eq!(geometry(&r), done);
        r.frame(vec![]);
        assert_eq!(geometry(&r), done);

        // Undo and board switches mid-flight drop it.
        r.app.undo();
        r.frame(vec![]);
        assert!(r.app.glide.is_none());
        r.app.auto_arrange();
        let other = r.app.state.boards[1].id.clone();
        r.app.switch_board(other);
        r.frame(vec![]);
        assert!(r.app.glide.is_none());

        let first = r.app.state.boards[0].id.clone();
        r.app.switch_board(first);
        r.app.undo();
        r.app.auto_arrange();
        std::thread::sleep(Duration::from_millis(460));
        r.frame(vec![]);
        assert!(r.app.glide.is_none());
    }
}
