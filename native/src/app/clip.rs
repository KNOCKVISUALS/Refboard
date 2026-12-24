//! Copy, cut, paste and duplicate for what is on a board.
//!
//! The items themselves are kept here. Other apps get a text, a colour code, a link or a picture on
//! the system clipboard. Windows numbers every change of its clipboard, so pasting can tell whether
//! something newer came from elsewhere.

use super::extras::{item_rect, rotated_size};
use super::*;
use crate::crop;
use crate::picture;

const STEP: f32 = 24.0;
/// Longest side and most pixels of a picture for other apps.
const MAX_SIDE: u32 = 4096;
const MAX_AREA: u64 = 16_000_000;

pub(super) struct Clip {
    /// From back to front.
    items: Vec<BoardItem>,
    /// The clipboard's number while it holds these items, or while their picture is on its way.
    seq: u32,
    /// Where they were pasted last, and how many steps the next paste there is moved.
    last: Option<(f32, f32)>,
    repeats: u32,
}

/// What other apps get.
#[derive(Debug, PartialEq)]
enum Outside {
    Text(String),
    Image(String),
    Picture,
}

impl RefboardApp {
    pub(super) fn copy_selected(&mut self) {
        let ids = self.with_contents(&self.selected, true);
        let all = &self.active_board().items;
        let picked = self.paint_order().into_iter().map(|i| &all[i]).filter(|i| ids.contains(&i.id));
        let items: Vec<BoardItem> = picked.map(|i| settled(i, all)).collect();
        if items.is_empty() {
            return;
        }
        let n = items.len();
        // Read before anything is drawn: whatever is copied elsewhere from now on is newer.
        self.clip = Some(Clip { items, seq: win32::clipboard_seq(), last: None, repeats: 0 });
        self.show_toast(format!("Copied {}", count(n, "item")), false);
        if !cfg!(test) {
            self.offer_outside();
        }
    }

    pub(super) fn cut_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.copy_selected();
        let failed = self.toast.take().filter(|t| t.1);
        self.selected = self.with_contents(&self.selected, true).into_iter().collect();
        let n = self.delete_selected();
        self.toast_undo_step(match failed {
            Some(_) => format!("Cut {}, but only Refboard can paste it", count(n, "item")),
            None => format!("Cut {}", count(n, "item")),
        });
    }

    /// Put something other apps understand on the system clipboard.
    fn offer_outside(&mut self) {
        let Some(clip) = &self.clip else { return };
        let was = clip.seq;
        let job = match outside(&clip.items) {
            Outside::Text(text) => {
                match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text)) {
                    Ok(()) => self.clipboard_set(win32::clipboard_seq()),
                    Err(_) => self.show_toast("Another app is holding the clipboard, so only Refboard can paste this.", true),
                }
                return;
            }
            Outside::Image(id) => {
                let Some(it) = clip.items.iter().find(|i| i.id == id) else { return };
                picture::Job::Image(picture::Single {
                    file: it.asset_id.as_deref().and_then(|a| self.asset_by_id(a)).and_then(|a| a.file_name.clone()),
                    region: crop::visible_region(it, self.src_size(it)),
                    flip: (it.flip_h, it.flip_v),
                    gray: it.grayscale || self.active_board().grayscale,
                })
            }
            Outside::Picture => {
                let ids: Vec<String> = clip.items.iter().map(|i| i.id.clone()).collect();
                let Some(shot) = self.shoot(&self.ctx.clone(), Some(&ids), MAX_SIDE, MAX_AREA) else { return };
                picture::Job::Board(Box::new(shot))
            }
        };
        self.worker.picture(job, picture::To::Clipboard { was });
    }

    /// Our picture reached the clipboard, which had this number right after. A later copy may have
    /// moved it on already.
    pub(super) fn clipboard_set(&mut self, seq: u32) {
        if let Some(c) = self.clip.as_mut().filter(|c| newer(seq, c.seq)) {
            c.seq = seq;
        }
    }

    /// Paste what was copied here. False when nothing was, or when the clipboard has something
    /// newer from elsewhere.
    pub(super) fn paste_own(&mut self, anchor: (f32, f32)) -> bool {
        let now = win32::clipboard_seq();
        let here: HashSet<&str> = self.active_board().items.iter().map(|i| i.id.as_str()).collect();
        let Some(clip) = self.clip.as_ref().filter(|c| cfg!(test) || c.seq == now) else { return false };
        let Some(b) = bounds(&clip.items) else { return false };
        let d = vec2((anchor.0 - b.center().x).round(), (anchor.1 - b.center().y).round());
        let near = |a: Vec2| a.abs().max_elem() < 2.0; // Rounding can be one off.
        let repeats = match clip.last {
            Some(l) if near(vec2(l.0 - anchor.0, l.1 - anchor.1)) => clip.repeats,
            // Right on top of the originals nothing would seem to happen.
            _ => (near(d) && clip.items.iter().any(|i| here.contains(i.id.as_str()))) as u32,
        };
        let d = d + Vec2::splat(STEP * repeats as f32);
        let mut new = cloned(&clip.items, &self.active_board().items);
        for it in &mut new {
            it.x += d.x;
            it.y += d.y;
        }
        if let Some(c) = &mut self.clip {
            (c.last, c.repeats) = (Some(anchor), repeats + 1);
        }
        let ids = self.add_copies(new);
        self.show_arrival(&ids);
        true
    }

    pub(super) fn duplicate_selected(&mut self) {
        let all = &self.active_board().items;
        let order = self.paint_order().into_iter();
        let picked: Vec<BoardItem> = order.map(|i| &all[i]).filter(|i| self.selected.contains(&i.id)).map(|i| settled(i, all)).collect();
        if picked.is_empty() {
            return;
        }
        let mut new = cloned(&picked, all);
        for it in &mut new {
            it.x += STEP;
            it.y += STEP;
        }
        let ids = self.add_copies(new);
        self.show_copies(&ids, Vec2::splat(-STEP));
    }

    /// Adds items on top of the board in one undo step and selects them.
    fn add_copies(&mut self, new: Vec<BoardItem>) -> Vec<String> {
        self.push_undo();
        let z = self.next_z();
        let ids: Vec<String> = new.iter().map(|i| i.id.clone()).collect();
        let new = new.into_iter().zip(z..).map(|(i, z)| BoardItem { z, ..i });
        self.active_board_mut().items.extend(new);
        self.selected = ids.clone();
        self.schedule_save();
        ids
    }
}

/// Clipboard numbers only go up, and wrap around in the end.
fn newer(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) > 0
}

fn outside(items: &[BoardItem]) -> Outside {
    let filled = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    if let [it] = items {
        let one = match it.r#type.as_str() {
            "swatch" => filled(&it.hex).map(Outside::Text),
            "link" => filled(&it.source_url).map(Outside::Text),
            // A turned image has to be drawn to look the same.
            "image" if normalize_angle(it.rotation).abs() < 0.05 => Some(Outside::Image(it.id.clone())),
            _ => None,
        };
        if let Some(o) = one {
            return o;
        }
    }
    if items.iter().all(|i| is_textual(i) || is_sticky(i)) {
        // In reading order.
        let mut v: Vec<&BoardItem> = items.iter().collect();
        v.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        let text: Vec<String> = v.into_iter().filter_map(|i| filled(&i.text)).collect();
        if !text.is_empty() {
            return Outside::Text(text.join("\n\n"));
        }
    }
    Outside::Picture
}

/// A connector's box may lie where its ends were before their items moved. This puts it around the
/// ends as drawn, so an end that later loses its item stays in place.
pub(super) fn settled(it: &BoardItem, all: &[BoardItem]) -> BoardItem {
    let mut it = it.clone();
    if it.r#type == "arrow" && (it.start_item_id.is_some() || it.end_item_id.is_some()) {
        let (a, _, b, _) = arrow_endpoints_world(all, &it);
        let r = Rect::from_two_pos(a, b);
        (it.x, it.y, it.w, it.h) = (r.left(), r.top(), r.width().max(1.0), r.height().max(1.0));
        (it.x1, it.y1) = (Some((a.x - it.x) / it.w), Some((a.y - it.y) / it.h));
        (it.x2, it.y2) = (Some((b.x - it.x) / it.w), Some((b.y - it.y) / it.h));
    }
    it
}

/// The box around items as they look, turned ones included.
pub(super) fn bounds(items: &[BoardItem]) -> Option<Rect> {
    items.iter().map(|i| Rect::from_center_size(item_rect(i).center(), rotated_size(i))).reduce(|a, b| a.union(b))
}

/// Copies with new ids and groups of their own. Connectors between them connect the copies; a
/// link to something that is not on `board` is dropped.
pub(super) fn cloned(items: &[BoardItem], board: &[BoardItem]) -> Vec<BoardItem> {
    let ids: HashMap<&str, String> = items.iter().map(|i| (i.id.as_str(), uid("obj"))).collect();
    let mut groups: HashMap<&str, String> = HashMap::new();
    let link = |to: &Option<String>| {
        let to = to.as_ref()?;
        ids.get(to.as_str()).cloned().or_else(|| board.iter().any(|b| &b.id == to).then(|| to.clone()))
    };
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let mut c = it.clone();
        c.id = ids[it.id.as_str()].clone();
        c.group_id = it.group_id.as_deref().map(|g| groups.entry(g).or_insert_with(|| uid("grp")).clone());
        // A connector copied without either of its items stands on its own; still tied to them, it
        // would lie exactly on the original.
        let with = |to: &Option<String>| to.as_deref().is_some_and(|t| ids.contains_key(t));
        let tied = with(&it.start_item_id) || with(&it.end_item_id);
        c.start_item_id = link(&it.start_item_id).filter(|_| tied);
        c.end_item_id = link(&it.end_item_id).filter(|_| tied);
        if c.start_item_id.is_none() {
            c.start_side = None;
        }
        if c.end_item_id.is_none() {
            c.end_side = None;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::*;

    fn put(r: &mut Rig, kind: &str, x: f32, y: f32) -> String {
        let it = BoardItem::new(kind, x, y, 100.0, 80.0);
        let id = it.id.clone();
        r.app.active_board_mut().items.push(it);
        id
    }

    fn arrow(r: &mut Rig, from: &str, to: &str) -> String {
        let id = put(r, "arrow", 5000.0, 5000.0); // Its own box is out of date on purpose.
        let a = r.app.active_board_mut().items.last_mut().unwrap();
        (a.start_item_id, a.start_side) = (Some(from.into()), Some(1));
        (a.end_item_id, a.end_side) = (Some(to.into()), Some(3));
        id
    }

    fn rig() -> Rig {
        let mut r = Rig::new();
        r.app.active_board_mut().items.clear();
        r
    }

    #[test]
    fn a_copy_reaches_another_board_with_its_groups_and_connectors() {
        let mut r = rig();
        let (a, b) = (put(&mut r, "shape", 0.0, 0.0), put(&mut r, "swatch", 300.0, 0.0));
        for i in &mut r.app.active_board_mut().items {
            i.group_id = Some("g".into());
        }
        let c = arrow(&mut r, &a, &b);
        r.app.selected = vec![a.clone(), b, c];
        r.app.copy_selected();
        let other = r.app.state.boards.iter().find(|b| b.id != r.app.state.active_board_id).unwrap().id.clone();
        r.app.switch_board(other);
        r.app.active_board_mut().items.clear();
        let undo = r.app.undo_stack.len();
        assert!(r.app.paste_own((1000.0, 1000.0)));
        assert_eq!(r.app.undo_stack.len(), undo + 1);
        let v = r.app.active_board().items.clone();
        assert_eq!(v.len(), 3);
        assert_eq!(r.app.selected.len(), 3);
        let (s, w, c) = (&v[0], &v[1], &v[2]);
        assert!(s.id != a && s.group_id == w.group_id && s.group_id.is_some() && s.group_id.as_deref() != Some("g"));
        assert_eq!((c.start_item_id.as_ref(), c.end_item_id.as_ref()), (Some(&s.id), Some(&w.id)));
        assert_eq!((s.x, s.y, w.x), (800.0, 960.0, 1100.0), "centred on the anchor");
        assert!(s.z < w.z && w.z < c.z);
    }

    #[test]
    fn a_connector_copied_without_its_items_keeps_its_place() {
        let mut r = rig();
        let (a, b) = (put(&mut r, "shape", 0.0, 0.0), put(&mut r, "shape", 300.0, 200.0));
        let c = arrow(&mut r, &a, &b);
        let (p, _, q, _) = arrow_endpoints_world(&r.app.active_board().items, &r.item(&c));
        r.app.selected = vec![c];
        r.app.copy_selected();
        r.app.active_board_mut().items.clear();
        let mid = p.lerp(q, 0.5);
        assert!(r.app.paste_own((mid.x, mid.y)));
        let v = r.app.active_board().items.clone();
        assert!(v[0].start_item_id.is_none() && v[0].end_side.is_none());
        let (p2, _, q2, _) = arrow_endpoints_world(&v, &v[0]);
        assert!(p.distance(p2) < 1.5 && q.distance(q2) < 1.5, "{p:?} {p2:?} {q:?} {q2:?}");
    }

    #[test]
    fn pastes_step_aside_and_never_hide_the_original() {
        let mut r = rig();
        let a = put(&mut r, "shape", 0.0, 0.0);
        r.app.selected = vec![a];
        r.app.copy_selected();
        for _ in 0..2 {
            assert!(r.app.paste_own((50.0, 40.0)));
        }
        assert!(r.app.paste_own((500.0, 40.0)));
        assert!(r.app.paste_own((500.0, 40.0)));
        let at: Vec<(f32, f32)> = r.app.active_board().items.iter().map(|i| (i.x, i.y)).collect();
        assert_eq!(at, [(0.0, 0.0), (24.0, 24.0), (48.0, 48.0), (450.0, 0.0), (474.0, 24.0)]);
    }

    #[test]
    fn cut_takes_a_frame_with_its_contents_and_undo_brings_all_back() {
        let mut r = rig();
        let s = put(&mut r, "section", 0.0, 0.0);
        r.app.active_board_mut().items[0].w = 400.0;
        r.app.active_board_mut().items[0].h = 400.0;
        put(&mut r, "shape", 50.0, 50.0);
        put(&mut r, "shape", 900.0, 50.0);
        r.app.selected = vec![s];
        r.app.cut_selected();
        assert_eq!(r.app.active_board().items.len(), 1);
        assert_eq!(r.app.toast.as_ref().unwrap().0, "Cut 2 items");
        assert!(r.app.paste_own((200.0, 200.0)));
        assert_eq!(r.app.active_board().items.len(), 3);
        r.app.undo();
        r.app.undo();
        assert_eq!(r.app.active_board().items.len(), 3);
    }

    #[test]
    fn duplicates_get_a_group_of_their_own_and_keep_outside_links() {
        let mut r = rig();
        let (a, b) = (put(&mut r, "shape", 0.0, 0.0), put(&mut r, "shape", 300.0, 0.0));
        let c = arrow(&mut r, &a, &b);
        r.app.active_board_mut().items[0].group_id = Some("g".into());
        r.app.selected = vec![a.clone(), c];
        r.app.duplicate_selected();
        let v = &r.app.active_board().items;
        assert_eq!((v.len(), v[3].x), (5, 24.0));
        assert!(v[3].group_id.is_some() && v[3].group_id != v[0].group_id);
        assert_eq!((v[4].start_item_id.as_ref(), v[4].end_item_id.as_ref()), (Some(&v[3].id), Some(&b)));
    }

    #[test]
    fn other_apps_get_what_they_can_use() {
        let mk = |t: &str, y: f32| BoardItem::new(t, 0.0, y, 10.0, 10.0);
        let note = |t: &str, y: f32| BoardItem { text: Some(t.into()), ..mk("sticky", y) };
        let text = |s: &str| Outside::Text(s.into());
        assert_eq!(outside(&[note("two", 9.0), note("one", 1.0)]), text("one\n\ntwo"));
        assert_eq!(outside(&[BoardItem { hex: Some("#112233".into()), ..mk("swatch", 0.0) }]), text("#112233"));
        assert_eq!(outside(&[BoardItem { source_url: Some("https://a.b".into()), ..mk("link", 0.0) }]), text("https://a.b"));
        let img = mk("image", 0.0);
        assert_eq!(outside(std::slice::from_ref(&img)), Outside::Image(img.id.clone()));
        assert_eq!(outside(&[BoardItem { rotation: 90.0, ..img.clone() }]), Outside::Picture);
        assert_eq!(outside(&[img, note("x", 0.0)]), Outside::Picture);
        assert_eq!(outside(&[note(" ", 0.0)]), Outside::Picture, "an empty note has no text to give");
    }

    #[test]
    fn a_late_picture_never_moves_the_clipboard_number_back() {
        let mut r = rig();
        let a = put(&mut r, "shape", 0.0, 0.0);
        r.app.selected = vec![a];
        r.app.copy_selected();
        let c = r.app.clip.as_mut().unwrap();
        c.seq = 14;
        r.app.clipboard_set(12);
        assert_eq!(r.app.clip.as_ref().unwrap().seq, 14);
        r.app.clipboard_set(16);
        assert_eq!(r.app.clip.as_ref().unwrap().seq, 16);
        assert!(newer(1, u32::MAX) && !newer(u32::MAX, 1) && !newer(3, 3));
    }
}
