//! Groups act as one thing when clicked, and the arrow keys move what is selected.

use super::*;

/// Board units per press, and with Shift.
const STEP: f32 = 1.0;
const BIG_STEP: f32 = 10.0;
/// Screen points the board moves when nothing is selected.
const PAN_STEP: f32 = 60.0;
/// Presses closer together than this are one undo step.
const SAME_RUN: Duration = Duration::from_millis(800);

impl RefboardApp {
    /// Grow the selection to every member of the groups in it.
    pub(super) fn whole_groups(&mut self) {
        let items = &self.active_board().items;
        let picked: HashSet<&str> = self.selected.iter().map(String::as_str).collect();
        let groups: HashSet<&str> =
            items.iter().filter(|i| picked.contains(i.id.as_str())).filter_map(|i| i.group_id.as_deref()).collect();
        let more: Vec<String> = items
            .iter()
            .filter(|i| i.group_id.as_deref().is_some_and(|g| groups.contains(g)) && !picked.contains(i.id.as_str()))
            .map(|i| i.id.clone())
            .collect();
        self.selected.extend(more);
    }

    /// Shift+click: add `id` to the selection or take it out, with its whole group unless `one`.
    pub(super) fn toggle_selected(&mut self, id: &str, one: bool) {
        if !self.selected.iter().any(|s| s == id) {
            self.selected.push(id.into());
            if !one {
                self.whole_groups();
            }
            return;
        }
        let items = &self.active_board().items;
        let group = items.iter().find(|i| i.id == id).and_then(|i| i.group_id.as_deref()).filter(|_| !one);
        let out: HashSet<String> =
            items.iter().filter(|i| i.id == id || (group.is_some() && i.group_id.as_deref() == group)).map(|i| i.id.clone()).collect();
        self.selected.retain(|s| !out.contains(s));
    }

    /// `ids` and what lies inside the sections among them, the way dragging a section takes its
    /// contents along. Locked sections and locked contents take part only with `locked_too`.
    pub(super) fn with_contents(&self, ids: &[String], locked_too: bool) -> HashSet<String> {
        let mut all: HashSet<String> = ids.iter().cloned().collect();
        let items = &self.active_board().items;
        let frames: Vec<Rect> = items
            .iter()
            .filter(|i| i.r#type == "section" && (locked_too || !i.locked) && all.contains(&i.id))
            .map(extras::item_rect)
            .collect();
        if !frames.is_empty() {
            let inside = |i: &BoardItem| frames.iter().any(|r| r.contains(extras::item_rect(i).center()));
            all.extend(
                items.iter().filter(|i| i.r#type != "section" && (locked_too || !i.locked) && inside(i)).map(|i| i.id.clone()),
            );
        }
        all
    }

    /// Arrow keys: move the selection, or the board when nothing is selected.
    pub(super) fn nudge_keys(&mut self, ctx: &egui::Context) {
        let (by, big, other) = ctx.input(|i| {
            let arrow = |k: &Key| matches!(k, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown);
            // Anything else that happens in between starts a new undo step.
            let other = i.pointer.any_pressed()
                || i.events.iter().any(|e| match e {
                    egui::Event::Key { key, pressed, .. } => *pressed && !arrow(key),
                    egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) => true,
                    _ => false,
                });
            let m = i.modifiers;
            if m.ctrl || m.command || m.alt {
                return (Vec2::ZERO, false, other);
            }
            let n = |k| i.num_presses(k) as f32; // Counts repeats while a key is held.
            let by = vec2(n(Key::ArrowRight) - n(Key::ArrowLeft), n(Key::ArrowDown) - n(Key::ArrowUp));
            (by, m.shift, other)
        });
        if other {
            self.nudge = None;
        }
        let busy = self.popup.is_some() || self.interaction.is_some() || self.tool_mode_active();
        if by == Vec2::ZERO || busy || ctx.memory(|m| m.focused()).is_some() {
            return;
        }
        if self.selected.is_empty() {
            let from = self.vp_target.as_ref().unwrap_or(&self.vp);
            self.vp_target = Some(Viewport { x: from.x - by.x * PAN_STEP, y: from.y - by.y * PAN_STEP, zoom: from.zoom });
            self.vp_target_speed = 20.0;
            return;
        }
        let moving = self.with_contents(&self.selected, false);
        if !self.active_board().items.iter().any(|i| moving.contains(&i.id) && !i.locked) {
            return;
        }
        self.picker = None; // It would stay behind.
        let now = Instant::now();
        // An undo fills the redo list, and what follows it is a step of its own.
        let same = self.redo_stack.is_empty()
            && self.nudge.as_ref().is_some_and(|(at, ids)| now.duration_since(*at) < SAME_RUN && *ids == self.selected);
        if !same {
            self.push_undo();
        }
        self.nudge = Some((now, self.selected.clone()));
        let by = by * if big { BIG_STEP } else { STEP };
        for it in self.active_board_mut().items.iter_mut().filter(|i| !i.locked && moving.contains(&i.id)) {
            it.x += by.x;
            it.y += by.y;
        }
        self.schedule_save();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton};

    /// Notes at x = 0, 200, 400 and 600, the first two grouped.
    fn board() -> (Rig, Vec<String>) {
        let mut r = Rig::new();
        r.app.state.settings.snap_enabled = false;
        let mut items: Vec<BoardItem> = (0..4).map(|i| BoardItem::new("shape", i as f32 * 200.0 - 400.0, 0.0, 100.0, 80.0)).collect();
        for (n, i) in items.iter_mut().enumerate() {
            i.z = n as i32;
        }
        items[0].group_id = Some("g".into());
        items[1].group_id = Some("g".into());
        let ids = items.iter().map(|i| i.id.clone()).collect();
        r.app.active_board_mut().items = items;
        r.frame(vec![]);
        (r, ids)
    }

    fn mid(r: &Rig, id: &str) -> Pos2 {
        r.app.world_to_screen(extras::item_rect(&r.item(id)).center())
    }

    /// One frame with keys held down.
    fn held(r: &mut Rig, modifiers: Modifiers, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            time: Some(r.ctx.input(|i| i.time) + 0.01),
            max_texture_side: Some(16384),
            modifiers,
            events,
            ..Default::default()
        };
        let app = &mut r.app;
        let _ = r.ctx.run(input, |ctx| app.ui(ctx));
    }

    /// Press at `from`, release at `to`.
    fn mouse(r: &mut Rig, from: Pos2, to: Pos2, button: PointerButton, modifiers: Modifiers) {
        r.frame(vec![Event::PointerMoved(from)]);
        r.frame(vec![]);
        let ev = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers };
        held(r, modifiers, vec![ev(from, true)]);
        if from != to {
            held(r, modifiers, vec![Event::PointerMoved(from.lerp(to, 0.5))]);
            held(r, modifiers, vec![Event::PointerMoved(to)]);
        }
        held(r, modifiers, vec![ev(to, false)]);
        r.frame(vec![]);
    }

    fn click(r: &mut Rig, id: &str, m: Modifiers) {
        let at = mid(r, id);
        mouse(r, at, at, PointerButton::Primary, m);
    }

    fn is(r: &Rig, ids: &[&String]) -> bool {
        let a: HashSet<&String> = r.app.selected.iter().collect();
        a.len() == r.app.selected.len() && a == ids.iter().copied().collect()
    }

    #[test]
    fn clicks_take_whole_groups_and_ctrl_takes_one() {
        let (mut r, id) = board();
        click(&mut r, &id[0], Modifiers::NONE);
        assert!(is(&r, &[&id[0], &id[1]]));
        click(&mut r, &id[2], Modifiers::SHIFT);
        assert!(is(&r, &[&id[0], &id[1], &id[2]]));
        click(&mut r, &id[1], Modifiers::SHIFT);
        assert!(is(&r, &[&id[2]]));
        click(&mut r, &id[1], Modifiers::SHIFT);
        assert!(is(&r, &[&id[0], &id[1], &id[2]]));
        click(&mut r, &id[0], Modifiers::CTRL);
        assert!(is(&r, &[&id[0]]));
        click(&mut r, &id[0], Modifiers::NONE);
        assert!(is(&r, &[&id[0], &id[1]]), "a plain click takes the group again");
        r.app.selected.clear();
        let at = mid(&r, &id[1]);
        mouse(&mut r, at, at, PointerButton::Secondary, Modifiers::NONE);
        assert!(is(&r, &[&id[0], &id[1]]) && r.app.popup.is_some());
    }

    #[test]
    fn a_marquee_over_one_member_takes_the_group() {
        let (mut r, id) = board();
        let (a, b) = (mid(&r, &id[1]) + vec2(-70.0, -70.0), mid(&r, &id[1]) + vec2(0.0, 0.0));
        mouse(&mut r, a, b, PointerButton::Primary, Modifiers::NONE);
        assert!(is(&r, &[&id[0], &id[1]]));
    }

    #[test]
    fn dragging_a_group_moves_it_in_one_step_and_ctrl_moves_one() {
        let (mut r, id) = board();
        let steps = r.app.undo_stack.len();
        let at = mid(&r, &id[1]);
        mouse(&mut r, at, at + vec2(30.0, 40.0), PointerButton::Primary, Modifiers::NONE);
        let x = |r: &Rig, n: usize| r.item(&id[n]).x;
        assert_eq!((x(&r, 0), x(&r, 1), x(&r, 2)), (-370.0, -170.0, 0.0));
        assert_eq!(r.app.undo_stack.len(), steps + 1);
        let at = mid(&r, &id[1]);
        mouse(&mut r, at, at + vec2(30.0, 0.0), PointerButton::Primary, Modifiers::CTRL);
        assert_eq!((x(&r, 0), x(&r, 1)), (-370.0, -140.0));
    }

    #[test]
    fn grouped_swatches_and_notes_still_open_their_editors() {
        let (mut r, id) = board();
        r.app.active_board_mut().items[0].r#type = "swatch".into();
        r.app.active_board_mut().items[0].hex = Some("#3892BA".into());
        r.app.active_board_mut().items[1].r#type = "text".into();
        r.app.active_board_mut().items[1].text = Some("words".into());
        click(&mut r, &id[0], Modifiers::NONE);
        assert!(r.app.picker.is_some() && is(&r, &[&id[0], &id[1]]));
        r.key(Key::Escape, Modifiers::NONE);

        let at = mid(&r, &id[1]);
        let ev = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        r.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false, true, false] {
            r.frame_after(0.05, vec![ev(pressed)]);
        }
        assert_eq!(r.app.editing_id.as_ref(), Some(&id[1]));
        assert!(is(&r, &[&id[1]]));
    }

    #[test]
    fn a_double_click_still_views_a_grouped_image() {
        let (mut r, id) = board();
        let a = r.asset(40, 30);
        let it = &mut r.app.active_board_mut().items[0];
        it.r#type = "image".into();
        it.asset_id = Some(a);
        let at = mid(&r, &id[0]);
        r.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false, true, false] {
            r.frame_after(0.05, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        assert_eq!(r.app.lightbox.as_ref().map(|l| &l.item_id), Some(&id[0]));
    }

    #[test]
    fn sections_bring_their_contents() {
        let (mut r, id) = board();
        let mut s = BoardItem::new("section", -420.0, -20.0, 160.0, 120.0);
        s.locked = true;
        let sid = s.id.clone();
        r.app.active_board_mut().items.push(s);
        let set = |r: &Rig, locked| r.app.with_contents(std::slice::from_ref(&sid), locked).len();
        assert_eq!((set(&r, false), set(&r, true)), (1, 2));
        r.app.active_board_mut().items[4].locked = false;
        assert_eq!(set(&r, false), 2);
        r.app.active_board_mut().items[0].locked = true;
        assert_eq!((set(&r, false), set(&r, true)), (1, 2));
        assert!(r.app.with_contents(&id[2..3], true).len() == 1);
    }

    #[test]
    fn arrow_keys_nudge_in_one_undo_step() {
        let (mut r, id) = board();
        r.app.active_board_mut().items[3].locked = true;
        r.app.selected = vec![id[2].clone(), id[3].clone()];
        let steps = r.app.undo_stack.len();
        r.key(Key::ArrowRight, Modifiers::NONE);
        r.key(Key::ArrowRight, Modifiers::NONE);
        r.key(Key::ArrowUp, Modifiers::SHIFT);
        let at = |r: &Rig, n: usize| (r.item(&id[n]).x, r.item(&id[n]).y);
        assert_eq!((at(&r, 2), at(&r, 3)), ((2.0, -10.0), (200.0, 0.0)));
        assert_eq!(r.app.undo_stack.len(), steps + 1);

        // Nudging straight after an undo is a step of its own.
        r.key(Key::Z, Modifiers::CTRL);
        assert_eq!(at(&r, 2), (0.0, 0.0));
        r.app.selected = vec![id[2].clone(), id[3].clone()];
        r.key(Key::ArrowLeft, Modifiers::NONE);
        assert_eq!((at(&r, 2), r.app.undo_stack.len()), ((-1.0, 0.0), steps + 1));
        // So is nudging after another action.
        r.key(Key::CloseBracket, Modifiers::NONE);
        r.key(Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(r.app.undo_stack.len(), steps + 3);

        r.app.selected = vec![id[3].clone()];
        r.key(Key::ArrowLeft, Modifiers::NONE);
        assert_eq!((at(&r, 3), r.app.undo_stack.len()), ((200.0, 0.0), steps + 3));
    }

    #[test]
    fn arrow_keys_pan_when_nothing_is_selected_and_leave_widgets_alone() {
        let (mut r, id) = board();
        r.app.state.settings.motion = "off".into();
        r.frame(vec![]);
        let x = r.app.vp.x;
        r.key(Key::ArrowRight, Modifiers::NONE);
        r.frame(vec![]);
        assert!((r.app.vp.x - (x - PAN_STEP)).abs() < 0.5);

        r.app.selected = vec![id[2].clone()];
        r.app.popup = Some(Popup::AddMenu);
        r.key(Key::ArrowRight, Modifiers::NONE);
        assert_eq!(r.item(&id[2]).x, 0.0);
        r.app.popup = None;
        r.ctx.memory_mut(|m| m.request_focus(Id::new("top_find")));
        r.app.topbar_visible = true;
        r.app.nudge_keys(&r.ctx.clone());
        r.key(Key::ArrowRight, Modifiers::NONE);
        assert_eq!(r.item(&id[2]).x, 0.0);
    }
}
