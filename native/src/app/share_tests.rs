//! Copying, groups, nudging and saving a picture, written from what they should do. Like `tests`,
//! nothing here touches the system clipboard: under test the app only uses its own copy.

use super::clip::cloned;
use super::tests::Rig;
use super::*;
use eframe::egui::{Event, Modifiers, PointerButton};

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.1
}

/// A plain opaque box, 100 by 80, as an ordinary board item.
fn boxed(r: &mut Rig, x: f32, y: f32) -> String {
    colored(r, x, y, "#808080")
}

fn colored(r: &mut Rig, x: f32, y: f32, hex: &str) -> String {
    let mut i = BoardItem::new("shape", x, y, 100.0, 80.0);
    i.fill = Some(hex.into());
    i.stroke = Some(hex.into());
    put(r, i)
}

fn put(r: &mut Rig, mut i: BoardItem) -> String {
    i.z = r.app.next_z();
    let id = i.id.clone();
    r.app.active_board_mut().items.push(i);
    id
}

fn change(r: &mut Rig, id: &str, f: impl FnOnce(&mut BoardItem)) {
    f(r.app.active_board_mut().items.iter_mut().find(|i| i.id == id).unwrap());
}

fn group(r: &mut Rig, ids: &[&String]) {
    for id in ids {
        change(r, id, |i| i.group_id = Some("g".into()));
    }
}

fn select(r: &mut Rig, ids: &[&String]) {
    r.app.selected = ids.iter().map(|s| s.to_string()).collect();
}

/// What is selected, in a fixed order.
fn picked(r: &Rig) -> Vec<String> {
    let mut v = r.app.selected.clone();
    v.sort();
    v
}

fn sorted(ids: &[&String]) -> Vec<String> {
    let mut v: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

fn selected_items(r: &Rig) -> Vec<BoardItem> {
    r.app.selected.iter().map(|id| r.item(id)).collect()
}

fn center(items: &[BoardItem]) -> Pos2 {
    RefboardApp::bounds_of_items(items).unwrap().center()
}

fn other_board(r: &mut Rig) {
    let id = r.app.state.boards.iter().find(|b| b.id != r.app.state.active_board_id).unwrap().id.clone();
    r.app.switch_board(id);
    r.app.active_board_mut().items.clear();
    r.frame(vec![]);
}

fn click_with(r: &mut Rig, at: Pos2, mods: Modifiers) {
    r.mods = mods;
    r.click(at);
    r.mods = Modifiers::NONE;
}

/// A rig that moves things exactly as far as it is told.
fn rig() -> Rig {
    let mut r = Rig::new();
    r.app.state.settings.snap_enabled = false;
    r.app.active_board_mut().items.clear();
    r
}

/* ---------------- copy, cut and paste ---------------- */

#[test]
fn the_keys_copy_from_one_board_to_another() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    let b = boxed(&mut r, 150.0, 40.0);
    let left = boxed(&mut r, 0.0, 300.0);
    let from = r.app.state.active_board_id.clone();
    select(&mut r, &[&a, &b]);
    r.frame(vec![Event::Copy]);
    assert!(r.app.clip.is_some(), "Ctrl+C copies");
    assert_eq!(r.app.active_board().items.len(), 3, "copying changes nothing");

    other_board(&mut r);
    let steps = r.app.undo_stack.len();
    r.frame(vec![Event::Paste(String::new())]);
    let new = selected_items(&r);
    assert_eq!((new.len(), r.app.active_board().items.len()), (2, 2), "both arrive, selected");
    assert!(new.iter().all(|i| ![&a, &b, &left].contains(&&i.id)), "copies have ids of their own");
    let d = [new[0].x - new[1].x, new[0].y - new[1].y].map(f32::abs);
    assert!(near(d[0], 150.0) && near(d[1], 40.0), "they keep their places next to each other: {d:?}");
    let want = r.app.viewport_center_world();
    let c = center(&new);
    assert!(near(c.x, want.0) && near(c.y, want.1), "in the middle of the view: {c:?}");
    assert_eq!(r.app.undo_stack.len(), steps + 1);
    r.app.undo();
    assert!(r.app.active_board().items.is_empty(), "one step takes the whole paste back");
    let first = r.app.state.boards.iter().find(|b| b.id == from).unwrap();
    assert_eq!(first.items.len(), 3, "the originals stay");
}

#[test]
fn nothing_selected_keeps_the_last_copy() {
    let mut r = rig();
    assert!(!r.app.paste_own((0.0, 0.0)), "nothing was copied yet");
    let a = boxed(&mut r, 0.0, 0.0);
    select(&mut r, &[&a]);
    r.app.copy_selected();
    r.app.selected.clear();
    r.app.copy_selected();
    assert!(r.app.paste_own((400.0, 0.0)));
    assert_eq!(r.app.active_board().items.len(), 2);
}

#[test]
fn a_copy_is_what_the_item_was_then() {
    let mut r = rig();
    let a = colored(&mut r, 0.0, 0.0, "#112233");
    select(&mut r, &[&a]);
    r.app.copy_selected();
    change(&mut r, &a, |i| i.fill = Some("#FFFFFF".into()));
    r.app.delete_selected();
    assert!(r.app.paste_own((300.0, 300.0)));
    assert_eq!(selected_items(&r)[0].fill.as_deref(), Some("#112233"), "also after the original changed and went");
}

#[test]
fn pasting_again_in_the_same_place_steps_aside() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    select(&mut r, &[&a]);
    r.app.copy_selected();
    let mut at = Vec::new();
    for anchor in [(500.0, 300.0), (500.0, 300.0), (500.0, 300.0), (900.0, -200.0)] {
        assert!(r.app.paste_own(anchor));
        at.push(center(&selected_items(&r)));
    }
    for (k, c) in at[..3].iter().enumerate() {
        let d = 24.0 * k as f32;
        assert!(near(c.x, 500.0 + d) && near(c.y, 300.0 + d), "paste {k} at {c:?}");
    }
    assert!(near(at[3].x, 900.0) && near(at[3].y, -200.0), "a new place starts over: {:?}", at[3]);
}

#[test]
fn pasted_items_lie_on_top_in_the_same_order() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    let b = boxed(&mut r, 10.0, 10.0);
    let top = boxed(&mut r, 20.0, 20.0);
    change(&mut r, &a, |i| i.z = 50); // `a` lies over `b`, although it was made first.
    select(&mut r, &[&a, &b]);
    r.app.copy_selected();
    r.app.paste_own((600.0, 0.0));
    let new = selected_items(&r);
    let highest = [&a, &b, &top].iter().map(|id| r.item(id).z).max().unwrap();
    assert!(new.iter().all(|i| i.z > highest));
    let (over, under) = (new.iter().max_by_key(|i| i.z).unwrap(), new.iter().min_by_key(|i| i.z).unwrap());
    assert!(over.x < under.x, "the copy of `a` still covers the copy of `b`");
}

#[test]
fn cut_takes_items_off_and_undo_brings_them_back() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    let b = boxed(&mut r, 150.0, 0.0);
    let c = boxed(&mut r, 300.0, 0.0);
    select(&mut r, &[&a, &b]);
    let steps = r.app.undo_stack.len();
    r.frame(vec![Event::Cut]);
    let left: Vec<String> = r.app.active_board().items.iter().map(|i| i.id.clone()).collect();
    assert_eq!(left, [c.clone()]);
    assert!(r.app.selected.is_empty());
    assert_eq!(r.app.toast.as_ref().map(|t| t.0.as_str()), Some("Cut 2 items"));
    assert!(r.app.flow.toast_undo.is_some(), "the message offers Undo");
    assert_eq!(r.app.undo_stack.len(), steps + 1);

    r.app.undo();
    assert_eq!(r.app.active_board().items.len(), 3);
    r.app.redo();
    assert_eq!(r.app.active_board().items.len(), 1);
    assert!(r.app.paste_own((0.0, 400.0)), "what was cut can be pasted");
    assert_eq!(r.app.active_board().items.len(), 3);
}

/* ---------------- links, groups and sections in copies ---------------- */

/// Two boxes and a connector from the first to the second.
fn linked(r: &mut Rig) -> [String; 3] {
    let a = boxed(r, 0.0, 0.0);
    let b = boxed(r, 300.0, 0.0);
    let mut arrow = BoardItem::new("arrow", 100.0, 20.0, 200.0, 40.0);
    (arrow.start_item_id, arrow.start_side) = (Some(a.clone()), Some(1));
    (arrow.end_item_id, arrow.end_side) = (Some(b.clone()), Some(3));
    [a, b, put(r, arrow)]
}

#[test]
fn copied_connectors_join_the_copies() {
    let mut r = rig();
    let [a, b, arrow] = linked(&mut r);
    select(&mut r, &[&arrow, &b, &a]);
    r.app.copy_selected();
    assert!(r.app.paste_own((0.0, 500.0)));
    let new = selected_items(&r);
    assert!(new.len() == 3 && new.iter().all(|i| ![&a, &b, &arrow].contains(&&i.id)));
    let link = new.iter().find(|i| i.r#type == "arrow").unwrap();
    let mut boxes: Vec<_> = new.iter().filter(|i| i.r#type == "shape").collect();
    boxes.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(link.start_item_id.as_ref(), Some(&boxes[0].id));
    assert_eq!(link.end_item_id.as_ref(), Some(&boxes[1].id));
    assert_eq!((link.start_side, link.end_side), (Some(1), Some(3)));
    let old = r.item(&arrow);
    assert_eq!((old.start_item_id, old.end_item_id), (Some(a), Some(b)), "the original keeps its own");
}

#[test]
fn a_connector_lets_go_of_what_is_not_there() {
    let mut r = rig();
    let [a, b, arrow] = linked(&mut r);
    let items = [r.item(&a), r.item(&arrow)];
    let here = cloned(&items, &r.app.active_board().items);
    let link = here.iter().find(|i| i.r#type == "arrow").unwrap();
    assert_eq!(link.end_item_id.as_ref(), Some(&b), "on the same board the end can stay where it was");
    let there = cloned(&items, &[]);
    let link = there.iter().find(|i| i.r#type == "arrow").unwrap();
    let start = there.iter().find(|i| i.r#type == "shape").unwrap();
    assert_eq!(link.start_item_id.as_ref(), Some(&start.id));
    assert_eq!(link.end_item_id, None);
}

#[test]
fn copies_of_a_group_are_a_group_of_their_own() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    let b = boxed(&mut r, 150.0, 0.0);
    let c = boxed(&mut r, 300.0, 0.0);
    group(&mut r, &[&a, &b]);
    for paste in [false, true] {
        select(&mut r, &[&a, &b, &c]);
        if paste {
            r.app.copy_selected();
            r.app.paste_own((0.0, 500.0));
        } else {
            r.app.duplicate_selected();
        }
        let new = selected_items(&r);
        assert_eq!(new.len(), 3);
        let mut groups: Vec<String> = new.iter().filter_map(|i| i.group_id.clone()).collect();
        assert_eq!(groups.len(), 2, "what was loose stays loose");
        groups.dedup();
        assert_eq!(groups.len(), 1);
        assert_ne!(groups[0], "g", "the copy is not tied to the original");
        assert_eq!(r.item(&a).group_id.as_deref(), Some("g"));
    }
}

/// A section, a box inside it, a locked box inside it, and one outside.
fn framed(r: &mut Rig) -> [String; 4] {
    let s = put(r, BoardItem::new("section", 0.0, 0.0, 400.0, 200.0));
    let inside = boxed(r, 40.0, 60.0);
    let locked = boxed(r, 240.0, 60.0);
    change(r, &locked, |i| i.locked = true);
    [s, inside, locked, boxed(r, 600.0, 60.0)]
}

#[test]
fn a_section_is_copied_and_cut_with_what_is_in_it() {
    let mut r = rig();
    let [s, inside, _, outside] = framed(&mut r);
    select(&mut r, &[&s]);
    r.app.copy_selected();
    r.app.paste_own((200.0, 900.0));
    let new = selected_items(&r);
    let frame = new.iter().find(|i| i.r#type == "section").expect("the section itself");
    let rel = |i: &&BoardItem| near(i.x - frame.x, 40.0) && near(i.y - frame.y, 60.0);
    assert!(new.iter().filter(|i| i.r#type == "shape").any(|i| rel(&i)), "its box comes along, in place");
    assert!(new.iter().all(|i| i.x < 500.0), "the box outside does not");

    select(&mut r, &[&s]);
    r.app.cut_selected();
    let has = |r: &Rig, id: &String| r.app.active_board().items.iter().any(|i| &i.id == id);
    assert!(!has(&r, &s) && !has(&r, &inside) && has(&r, &outside));
    r.app.undo();
    assert!(has(&r, &s) && has(&r, &inside), "back in one step");
}

#[test]
fn what_a_section_holds() {
    let mut r = rig();
    let [s, inside, locked, outside] = framed(&mut r);
    let set = |ids: &[&String]| ids.iter().map(|s| s.to_string()).collect::<HashSet<String>>();
    let ids = |s: &String| vec![s.clone()];
    assert_eq!(r.app.with_contents(&ids(&s), false), set(&[&s, &inside]));
    assert_eq!(r.app.with_contents(&ids(&s), true), set(&[&s, &inside, &locked]));
    assert_eq!(r.app.with_contents(&ids(&outside), true), set(&[&outside]));
    change(&mut r, &s, |i| i.locked = true);
    assert_eq!(r.app.with_contents(&ids(&s), false), set(&[&s]), "a locked section holds on to nothing");
}

/* ---------------- groups ---------------- */

/// Two grouped boxes, far apart, and a loose one below.
fn grouped() -> (Rig, [String; 3]) {
    let mut r = rig();
    let a = boxed(&mut r, -350.0, -50.0);
    let b = boxed(&mut r, 250.0, -50.0);
    let c = boxed(&mut r, -50.0, 200.0);
    group(&mut r, &[&a, &b]);
    r.frame(vec![]);
    (r, [a, b, c])
}

/// The middle of an item on screen.
fn mid(r: &Rig, id: &str) -> Pos2 {
    let i = r.item(id);
    r.at(i.x + i.w * 0.5, i.y + i.h * 0.5)
}

#[test]
fn a_click_selects_the_whole_group() {
    let (mut r, [a, b, c]) = grouped();
    let (pa, pb, pc) = (mid(&r, &a), mid(&r, &b), mid(&r, &c));
    r.click(pa);
    assert_eq!(picked(&r), sorted(&[&a, &b]));
    r.click(pc);
    assert_eq!(picked(&r), sorted(&[&c]));

    click_with(&mut r, pb, Modifiers::SHIFT);
    assert_eq!(picked(&r), sorted(&[&a, &b, &c]), "Shift adds the group");
    click_with(&mut r, pa, Modifiers::SHIFT);
    assert_eq!(picked(&r), sorted(&[&c]), "and takes all of it away again");
}

#[test]
fn ctrl_click_reaches_one_member() {
    let (mut r, [a, b, _]) = grouped();
    let (pa, pb) = (mid(&r, &a), mid(&r, &b));
    click_with(&mut r, pa, Modifiers::CTRL);
    assert_eq!(picked(&r), sorted(&[&a]));
    r.app.selected.clear();
    r.click(pa);
    assert_eq!(picked(&r), sorted(&[&a, &b]));
    click_with(&mut r, pb, Modifiers::CTRL);
    assert_eq!(picked(&r), sorted(&[&b]), "also while the group is selected");
}

#[test]
fn right_click_and_marquee_take_the_whole_group() {
    let (mut r, [a, b, c]) = grouped();
    let (from, to) = (r.at(-420.0, -120.0), r.at(-300.0, 0.0));
    r.drag(from, to);
    assert_eq!(picked(&r), sorted(&[&a, &b]), "the box only touched one of them");

    let pc = mid(&r, &c);
    r.click(pc);
    let pb = mid(&r, &b);
    r.hover(pb);
    r.button(pb, PointerButton::Secondary, true);
    r.button(pb, PointerButton::Secondary, false);
    assert!(matches!(r.app.popup, Some(Popup::ContextMenu { .. })));
    assert_eq!(picked(&r), sorted(&[&a, &b]));
}

#[test]
fn dragging_one_member_moves_the_group() {
    let (mut r, [a, b, c]) = grouped();
    let from = mid(&r, &a);
    let steps = r.app.undo_stack.len();
    r.drag(from, from + vec2(40.0, -30.0));
    let at = |r: &Rig, id: &str| (r.item(id).x, r.item(id).y);
    let (pa, pb) = (at(&r, &a), at(&r, &b));
    assert!(near(pa.0, -310.0) && near(pa.1, -80.0), "{pa:?}");
    assert!(near(pb.0, 290.0) && near(pb.1, -80.0), "{pb:?}");
    assert_eq!(at(&r, &c), (-50.0, 200.0));
    assert_eq!(r.app.undo_stack.len(), steps + 1);
}

/* ---------------- arrow keys ---------------- */

#[test]
fn arrow_keys_move_the_selection() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    let locked = boxed(&mut r, 200.0, 0.0);
    change(&mut r, &locked, |i| i.locked = true);
    let other = boxed(&mut r, 400.0, 0.0);
    select(&mut r, &[&a, &locked]);
    let steps = r.app.undo_stack.len();
    let at = |r: &Rig, id: &str| (r.item(id).x, r.item(id).y);
    r.key(Key::ArrowRight, Modifiers::NONE);
    r.key(Key::ArrowRight, Modifiers::NONE);
    r.key(Key::ArrowDown, Modifiers::SHIFT);
    r.key(Key::ArrowLeft, Modifiers::NONE);
    r.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(at(&r, &a), (1.0, 9.0));
    assert_eq!((at(&r, &locked), at(&r, &other)), ((200.0, 0.0), (400.0, 0.0)));
    assert_eq!(r.app.undo_stack.len(), steps + 1, "a run of presses is one step");

    std::thread::sleep(Duration::from_millis(900));
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(r.app.undo_stack.len(), steps + 2, "after a pause a new one starts");
    select(&mut r, &[&other]);
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(r.app.undo_stack.len(), steps + 3, "and so it does for another selection");
    (0..3).for_each(|_| r.app.undo());
    assert_eq!((at(&r, &a), at(&r, &other)), ((0.0, 0.0), (400.0, 0.0)));
}

#[test]
fn undo_ends_a_run_of_presses() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    select(&mut r, &[&a]);
    r.key(Key::ArrowRight, Modifiers::NONE);
    r.app.undo();
    select(&mut r, &[&a]);
    r.key(Key::ArrowRight, Modifiers::NONE);
    r.app.undo();
    assert_eq!(r.item(&a).x, 0.0, "the press after an undo can be undone too");
}

#[test]
fn only_locked_items_leave_no_undo_step() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    change(&mut r, &a, |i| i.locked = true);
    select(&mut r, &[&a]);
    let (steps, vp) = (r.app.undo_stack.len(), r.app.vp.clone());
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!((r.item(&a).x, r.app.undo_stack.len()), (0.0, steps));
    assert_eq!(r.app.vp, vp, "something is selected, so the view stays");
}

#[test]
fn a_nudged_section_takes_its_contents() {
    let mut r = rig();
    let [s, inside, locked, outside] = framed(&mut r);
    select(&mut r, &[&s]);
    r.key(Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!([&s, &inside, &locked, &outside].map(|id| r.item(id).x), [10.0, 50.0, 240.0, 600.0]);
}

#[test]
fn arrow_keys_pan_when_nothing_is_selected() {
    let mut r = rig();
    boxed(&mut r, 0.0, 0.0);
    r.frame(vec![]);
    let (x, y) = (r.app.vp.x, r.app.vp.y);
    let steps = r.app.undo_stack.len();
    r.key(Key::ArrowRight, Modifiers::NONE);
    for _ in 0..30 {
        r.frame(vec![]);
    }
    assert!(near((r.app.vp.x - x).abs(), 60.0) && near(r.app.vp.y, y), "{} {}", r.app.vp.x - x, r.app.vp.y - y);
    r.key(Key::ArrowLeft, Modifiers::NONE);
    for _ in 0..30 {
        r.frame(vec![]);
    }
    assert!(near(r.app.vp.x, x), "left undoes right");
    assert_eq!(r.app.undo_stack.len(), steps);
}

#[test]
fn arrow_keys_belong_to_what_is_open() {
    let mut r = rig();
    let a = boxed(&mut r, 0.0, 0.0);
    select(&mut r, &[&a]);
    r.app.popup = Some(Popup::AddMenu);
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(r.item(&a).x, 0.0, "a menu is open");
    r.app.popup = None;
    r.ctx.memory_mut(|m| m.request_focus(Id::new("top_find")));
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(r.item(&a).x, 0.0, "a control has the keyboard");
}

/* ---------------- a board as a picture ---------------- */

/// Save the active board and read it back.
fn saved(r: &mut Rig, name: &str) -> image::RgbImage {
    let path = storage::data_root().join(name);
    let _ = std::fs::remove_file(&path);
    r.app.save_picture_to(path.clone());
    r.wait("the picture", |_| image::open(&path).is_ok());
    image::open(&path).unwrap().into_rgb8()
}

/// The box around every pixel close to `c`: left, top, right and bottom, the last two exclusive.
fn area(img: &image::RgbImage, c: [u8; 3]) -> Option<[u32; 4]> {
    let mut a: Option<[u32; 4]> = None;
    for (x, y, p) in img.enumerate_pixels() {
        if (0..3).all(|k| p.0[k].abs_diff(c[k]) <= 6) {
            let b = a.get_or_insert([x, y, x + 1, y + 1]);
            *b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
        }
    }
    a
}

fn about(a: u32, b: u32) -> bool {
    a.abs_diff(b) <= 3
}

/// An image item whose file is green on the left and blue on the right.
fn two_tone(r: &mut Rig, x: f32, y: f32) -> String {
    let asset = r.asset(400, 300);
    let file = storage::ensure_dirs().1.join(format!("{asset}.png"));
    image::RgbImage::from_fn(400, 300, |x, _| image::Rgb(if x < 200 { [0, 255, 0] } else { [0, 0, 255] })).save(file).unwrap();
    r.image(&asset, x, y, 200.0, 150.0)
}

#[test]
fn a_board_is_saved_as_a_picture() {
    let mut r = rig();
    let red = colored(&mut r, 0.0, 0.0, "#FF0000");
    change(&mut r, &red, |i| i.locked = true);
    let pic = two_tone(&mut r, 300.0, 100.0);
    change(&mut r, &pic, |i| i.flip_h = true);
    select(&mut r, &[&pic]);
    // What the window happens to show makes no difference.
    r.app.vp = Viewport { x: -9000.0, y: 4000.0, zoom: 0.3 };
    let (vp, items) = (r.app.vp.clone(), r.app.active_board().items.clone());

    let img = saved(&mut r, "whole.png");
    assert!(img.width() >= 1000 && img.height() >= 500, "two pixels for each unit: {:?}", img.dimensions());
    let bg = bg_color(&r.app.active_board().background);
    assert_eq!(img.get_pixel(0, 0).0, [bg.r(), bg.g(), bg.b()], "the board colour is around it");

    let [l, t, rr, b] = area(&img, [255, 0, 0]).expect("the box");
    assert!(about(rr - l, 200) && about(b - t, 160), "{:?}", [l, t, rr, b]);
    for y in t + 16..b - 16 {
        for x in l + 4..rr - 4 {
            assert_eq!(img.get_pixel(x, y).0, [255, 0, 0], "no gap or lock badge at {x}, {y}");
        }
    }
    let blue = area(&img, [0, 0, 255]).expect("the right half of the photo");
    let green = area(&img, [0, 255, 0]).expect("its left half");
    assert!(about(blue[0], l + 600) && about(blue[1], t + 200), "in its place: {blue:?} from {l}, {t}");
    assert!(about(blue[2], green[0]) && about(green[2] - blue[0], 400) && about(blue[3] - blue[1], 300), "flipped, and whole");

    assert_eq!(r.app.vp, vp, "the view is as it was");
    assert_eq!(r.app.active_board().items, items);
    assert_eq!(r.app.selected, [pic]);
    assert!(r.app.picture_ids.is_none());
}

#[test]
fn crops_grayscale_and_folded_sections_show_in_the_picture() {
    let mut r = rig();
    let pic = two_tone(&mut r, 0.0, 0.0);
    change(&mut r, &pic, |i| i.crop = Some([0.5, 0.0, 1.0, 1.0]));
    let gray = two_tone(&mut r, 300.0, 0.0);
    change(&mut r, &gray, |i| {
        i.crop = Some([0.0, 0.0, 0.5, 1.0]);
        i.grayscale = true;
    });
    let mut folded = BoardItem::new("section", 0.0, 300.0, 300.0, 200.0);
    folded.collapsed = true;
    put(&mut r, folded);
    colored(&mut r, 50.0, 350.0, "#FF00FF");

    let img = saved(&mut r, "parts.png");
    let blue = area(&img, [0, 0, 255]).expect("the half that is left");
    assert!(about(blue[2] - blue[0], 400), "{blue:?}");
    assert_eq!(area(&img, [0, 255, 0]), None, "cropped away, or gray");
    let v = (crate::gl_gray::value_of([0, 255, 0]) * 255.0).round() as u8;
    let g = area(&img, [v; 3]).expect("green as its value");
    assert!(about(g[0], blue[0] + 600) && about(g[2] - g[0], 400), "{g:?}");
    assert_eq!(area(&img, [255, 0, 255]), None, "hidden in the folded section");
}

#[test]
fn a_value_check_board_is_saved_in_grays() {
    let mut r = rig();
    colored(&mut r, 0.0, 0.0, "#FF0000");
    two_tone(&mut r, 200.0, 0.0);
    r.app.active_board_mut().grayscale = true;
    let img = saved(&mut r, "values.png");
    assert!(img.pixels().all(|p| p.0[0].abs_diff(p.0[1]) <= 1 && p.0[1].abs_diff(p.0[2]) <= 1));
}

#[test]
fn a_picture_can_be_a_jpg_and_survives_missing_files() {
    let mut r = rig();
    colored(&mut r, 0.0, 0.0, "#FF0000");
    let a = r.asset(20, 20);
    r.app.state.assets.iter_mut().find(|x| x.id == a).unwrap().file_name = Some("nope.png".into());
    r.image(&a, 200.0, 0.0, 100.0, 100.0);
    let img = saved(&mut r, "lossy.jpg");
    assert!(img.width() >= 600);
    let head = std::fs::read(storage::data_root().join("lossy.jpg")).unwrap();
    assert_eq!(head[..2], [0xFF, 0xD8], "really a JPG");
    r.wait("a word about it", |a| a.toast.as_ref().is_some_and(|t| t.1));
}

/* ---------------- found in review ---------------- */

#[test]
fn a_member_left_selected_still_moves_with_its_group() {
    let (mut r, [a, b, _]) = grouped();
    r.app.selected = vec![a.clone()]; // As editing or cropping it leaves things.
    let before = r.item(&b).x;
    let from = mid(&r, &a);
    r.drag(from, from + vec2(40.0, 0.0));
    assert!((r.item(&b).x - before).abs() > 20.0);
}

#[test]
fn arrow_keys_work_after_jumping_to_a_section() {
    let mut r = rig();
    let mut s = BoardItem::new("section", 0.0, 0.0, 200.0, 150.0);
    s.title = Some("One".into());
    let id = s.id.clone();
    r.app.active_board_mut().items.push(s);
    r.frame(vec![]);
    r.key(Key::Tab, Modifiers::NONE);
    assert_eq!(r.app.selected, vec![id.clone()]);
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(r.item(&id).x, 1.0);
}

#[test]
fn a_connector_copied_alone_does_not_hide_on_the_original() {
    let mut r = rig();
    let (a, b) = (boxed(&mut r, 0.0, 0.0), boxed(&mut r, 400.0, 0.0));
    let mut c = BoardItem::new("arrow", 0.0, 0.0, 100.0, 100.0);
    (c.start_item_id, c.start_side, c.end_item_id, c.end_side) = (Some(a), Some(1), Some(b), Some(3));
    let id = c.id.clone();
    r.app.active_board_mut().items.push(c);
    let ends = |r: &Rig, id: &str| {
        let e = arrow_endpoints_world(&r.app.active_board().items, &r.item(id));
        (e.0, e.2)
    };
    for paste in [true, false] {
        r.app.selected = vec![id.clone()];
        if paste {
            r.app.copy_selected();
            let (p, q) = ends(&r, &id);
            let m = p.lerp(q, 0.5);
            assert!(r.app.paste_own((m.x, m.y)));
        } else {
            r.app.duplicate_selected();
        }
        let copy = r.app.selected[0].clone();
        let (from, to) = (ends(&r, &id), ends(&r, &copy));
        assert!(((to.0 - from.0) - vec2(24.0, 24.0)).length() < 1.5, "{from:?} {to:?}");
        assert!(((to.1 - from.1) - vec2(24.0, 24.0)).length() < 1.5, "{from:?} {to:?}");
    }
}
