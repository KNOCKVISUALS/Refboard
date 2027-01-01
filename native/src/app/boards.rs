use super::*;
use super::flow::{count, layout_picker, ToastUndo};
use crate::storage::TexJob;

const MINI_EDGE: u32 = 96;
const MINI_PER_BOARD: usize = 12;
const MINI_TOTAL: usize = 96;

#[derive(Default)]
pub(super) struct Previews {
    tex: HashMap<String, TextureHandle>,
    waiting: HashSet<String>,
}

impl Previews {
    pub(super) fn take(&mut self, ctx: &egui::Context, asset_id: &str, image: &egui::ColorImage) {
        if self.waiting.remove(asset_id) {
            let img = shrunk(image, MINI_EDGE as usize);
            self.tex.insert(asset_id.into(), ctx.load_texture(format!("mini_{asset_id}"), img, TextureOptions::LINEAR));
        }
    }
}

fn shrunk(src: &egui::ColorImage, edge: usize) -> egui::ColorImage {
    let [w, h] = src.size;
    let k = w.max(h).div_ceil(edge).max(1);
    let (nw, nh) = ((w / k).max(1), (h / k).max(1));
    let mut out = egui::ColorImage::new([nw, nh], Color32::BLACK);
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0u32; 4];
            let mut n = 0;
            for sy in y * k..((y + 1) * k).min(h) {
                for sx in x * k..((x + 1) * k).min(w) {
                    let c = src.pixels[sy * w + sx].to_array();
                    (0..4).for_each(|i| sum[i] += c[i] as u32);
                    n += 1;
                }
            }
            let [r, g, b, a] = sum.map(|s| (s / n.max(1)) as u8);
            out.pixels[y * nw + x] = Color32::from_rgba_premultiplied(r, g, b, a);
        }
    }
    out
}

#[derive(Clone)]
pub(super) enum Mini {
    Tex(egui::TextureId, Vec2),
    Flat(Color32),
}

pub(super) fn paint_mini(p: &Painter, r: Rect, items: &[BoardItem], tone: Tone, pic: impl Fn(&BoardItem) -> Option<Mini>) {
    let Some(b) = RefboardApp::bounds_of_items(items) else { return };
    let k = (r.width() / b.width().max(1.0)).min(r.height() / b.height().max(1.0)).min(0.5);
    let at = |x: f32, y: f32| r.center() + (pos2(x, y) - b.center()) * k;
    let p = p.with_clip_rect(r.expand(2.0).intersect(p.clip_rect()));
    let mut order: Vec<&BoardItem> = items.iter().collect();
    order.sort_by_key(|i| (i.r#type != "section", i.z));
    let faint = |a: u8| veil(if tone.light() { 0 } else { 255 }, a);
    let round = |i: &BoardItem, usual: f32| i.radius.map_or(usual, |r| r.max(0.0) * k);
    for it in order {
        let it = &*ink::inked(items, it, tone);
        let q = Rect::from_min_max(at(it.x, it.y), at(it.x + it.w, it.y + it.h));
        let hex = |h: &Option<String>, or: Color32| h.as_deref().and_then(parse_hex).unwrap_or(or);
        match it.r#type.as_str() {
            "image" => match pic(it) {
                Some(Mini::Tex(id, size)) => {
                    let [l, t, rr, bb] = crate::crop::sane(it.crop);
                    let mut uv = Rect::from_min_max(pos2(l, t), pos2(rr, bb));
                    let own = vec2(size.x * uv.width(), size.y * uv.height());
                    let s = (q.width() / own.x.max(1.0)).min(q.height() / own.y.max(1.0));
                    let q = if it.fit.as_deref() == Some("cover") { q } else { Rect::from_center_size(q.center(), own * s) };
                    if it.flip_h {
                        uv = Rect::from_min_max(pos2(uv.right(), uv.top()), pos2(uv.left(), uv.bottom()));
                    }
                    if it.flip_v {
                        uv = Rect::from_min_max(pos2(uv.left(), uv.bottom()), pos2(uv.right(), uv.top()));
                    }
                    let uvs = [uv.left_top(), uv.right_top(), uv.right_bottom(), uv.left_bottom()];
                    p.add(rounding::picture(id, q, round(it, 0.0), it.rotation.to_radians(), uvs, Color32::WHITE, 0.7));
                }
                Some(Mini::Flat(c)) => {
                    rounding::fill(&p, q, round(it, 1.5), c);
                }
                None => {
                    rounding::fill(&p, q, round(it, 1.5), faint(48));
                }
            },
            "section" => {
                rounding::fill(&p, q, round(it, 1.5), faint(14));
                rounding::edge(&p, q, round(it, 1.5), Stroke::new(1.0_f32, faint(48)));
            }
            "sticky" => {
                p.rect_filled(q, 1.0, hex(&it.bg, Color32::from_rgb(0xFF, 0xE2, 0x99)));
            }
            "swatch" => {
                rounding::fill(&p, q, round(it, 1.5), hex(&it.hex, th().accent));
            }
            "palette" => {
                let cols = it.colors.as_deref().unwrap_or_default();
                let w = q.width() / cols.len().max(1) as f32;
                for (i, c) in cols.iter().enumerate() {
                    let c = parse_hex(c).unwrap_or(th().accent);
                    p.rect_filled(Rect::from_min_size(q.min + vec2(i as f32 * w, 0.0), vec2(w, q.height())), 0.0, c);
                }
            }
            "heading" | "text" => {
                let fs = base_font(it) * k;
                let chars = it.text.as_deref().unwrap_or("").chars().count() as f32;
                let rows = (q.height() / (fs * 1.35).max(1.0)).round().clamp(1.0, 6.0) as usize;
                let len = (chars * fs * 0.5 / rows as f32).min(q.width());
                let c = hex(&it.color, faint(180)).gamma_multiply(0.75);
                for i in 0..rows {
                    let y = q.top() + q.height() * (i as f32 + 0.5) / rows as f32;
                    let w = if rows > 1 && i == rows - 1 { len * 0.6 } else { len };
                    p.rect_filled(Rect::from_min_size(pos2(q.left(), y - fs * 0.25), vec2(w, (fs * 0.5).max(1.0))), 0.5, c);
                }
            }
            "stroke" => ink::paint_mini(&p, it, q, k),
            "separator" | "arrow" => {
                let e = |x: Option<f32>, y: Option<f32>, dx: f32| q.min + vec2(x.unwrap_or(dx) * q.width(), y.unwrap_or(0.5) * q.height());
                p.line_segment([e(it.x1, it.y1, 0.0), e(it.x2, it.y2, 1.0)], Stroke::new(1.0_f32, hex(&it.color, faint(120))));
            }
            "shape" => {
                let st = Stroke::new(1.0_f32, hex(&it.stroke, faint(120)));
                let round = if it.shape_kind.as_deref() == Some("circle") { q.width().min(q.height()) * 0.5 } else { round(it, 1.5) };
                rounding::filled(&p, q, round, hex(&it.fill, faint(20)), st);
            }
            _ => {
                p.rect_filled(q, 1.5, faint(46));
            }
        }
    }
}

fn ago(then: u64, now: u64) -> String {
    let mins = now.saturating_sub(then) / 60_000;
    match mins {
        0..=1 => "just now".into(),
        2..=59 => format!("{mins} min ago"),
        60..=1439 => format!("{} ago", count((mins / 60) as usize, "hour")),
        _ if mins < 1440 * 60 => format!("{} ago", count((mins / 1440) as usize, "day")),
        _ => format!("{} ago", count((mins / (1440 * 30)) as usize, "month")),
    }
}

enum Do {
    Open(String),
    Rename(String, String),
    Copy(String),
    Delete(String),
    New,
    File,
}

impl RefboardApp {
    pub(super) fn draw_boards(&mut self, ctx: &egui::Context, renaming: &mut Option<(String, String)>) -> bool {
        const GAP: f32 = 16.0;
        let sr = ctx.screen_rect();
        let cards = (self.state.boards.len() + 1).clamp(3, 4) as f32;
        let width = (sr.width() - 20.0).min(cards * 200.0 + 60.0);
        self.request_previews();
        let mut act = None;
        let mut close = false;
        let was_renaming = renaming.is_some();
        let dismissed = self.overlay(ctx, "boards", width, None, true, 20, |app, ui, _| {
            close = overlay_title(ui, "Boards", "");
            let w = ui.available_width();
            let cols = (((w + GAP) / (165.0 + GAP)).floor() as usize).max(1);
            let cw = ((w - GAP * (cols - 1) as f32) / cols as f32).floor();
            let size = vec2(cw, (cw * 0.6).round() + NAME_H);
            scroll_area(ui, "boards", (sr.height() - 160.0).max(80.0), th().elevated, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                let n = app.state.boards.len();
                for row in (0..=n).collect::<Vec<_>>().chunks(cols) {
                    ui.horizontal(|ui| {
                        for &i in row {
                            if i == n {
                                if new_card(ui, size).clicked() {
                                    act = Some(Do::New);
                                }
                            } else if let Some(d) = app.board_card(ui, i, size, renaming) {
                                act = Some(d);
                            }
                        }
                    });
                }
            });
            ui.add_space(16.0);
            if text_btn(ui, "Open board file…").on_hover_text(tip("open", "Open a .refb file as a new board")).clicked() {
                act = Some(Do::File);
            }
        });
        match act {
            Some(Do::Open(id)) => {
                self.switch_board(id);
                return false;
            }
            Some(Do::New) => {
                self.run_actions(ctx, ["new_board"]);
                return false;
            }
            Some(Do::File) => {
                self.open_board_dialog();
                return false;
            }
            Some(Do::Rename(id, name)) => self.rename_board(&id, &name),
            Some(Do::Copy(id)) => self.duplicate_board(&id),
            Some(Do::Delete(id)) => {
                self.ask_delete_board(&id);
                return self.modal.is_none();
            }
            None => {}
        }
        !close && (!dismissed || was_renaming && ctx.input(|i| i.key_pressed(Key::Escape)))
    }

    fn board_card(&self, ui: &mut egui::Ui, at: usize, size: Vec2, renaming: &mut Option<(String, String)>) -> Option<Do> {
        let b = &self.state.boards[at];
        let current = b.id == self.state.active_board_id;
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        if !ui.is_rect_visible(r) {
            return None;
        }
        let mut act = None;
        let over = ui.rect_contains_pointer(r);
        let ht = ease(ui.ctx(), Id::new(("board_card", &b.id)), over || resp.has_focus(), T_STATE);
        let p = ui.painter().clone();
        let cell = thumb_rect(r);
        let pic = cell.shrink(if current { 4.0 } else { 0.0 } + 1.2 * press(ui.ctx(), resp.id, resp.is_pointer_button_down_on()));
        let round = if current { R_SM } else { R_MD };
        let tone = Tone::of(&b.background);
        p.rect_filled(pic, round, bg_color(&b.background));
        if b.items.is_empty() {
            p.text(pic.center(), Align2::CENTER_CENTER, "Empty", ty::small(), tone.quiet());
        } else {
            paint_mini(&p, pic.shrink(10.0), &b.items, tone, |it| {
                let id = it.asset_id.as_deref()?;
                if let Some(t) = self.flow.previews.tex.get(id).or_else(|| self.tex(id)) {
                    return Some(Mini::Tex(t.id(), t.size_vec2()));
                }
                let first = self.asset_by_id(id)?.palette.first()?;
                parse_hex(first).map(Mini::Flat)
            });
        }
        p.rect_stroke(pic, round, Stroke::new(1.0_f32, lerp_color(th().ink(LINE), th().ink(STRONG), ht)), StrokeKind::Inside);
        if current {
            p.rect_stroke(cell, R_MD, Stroke::new(2.0_f32, th().accent_bright), StrokeKind::Inside);
        }
        if resp.has_focus() {
            focus_ring(&p, cell.expand(2.5), R_MD + 2.5);
        }

        let text = Rect::from_min_max(pos2(r.left(), cell.bottom() + 6.0), r.max);
        let name_y = text.top() + 10.0;
        if let Some((_, name)) = renaming.as_mut().filter(|n| n.0 == b.id) {
            let field = Rect::from_min_max(pos2(text.left(), text.top() - 3.0), pos2(text.right(), text.top() + 21.0));
            let id = Id::new(("board_name", &b.id));
            let fresh = !ui.memory(|m| m.has_focus(id)) && egui::TextEdit::load_state(ui.ctx(), id).is_none();
            let e = ui.put(
                field,
                egui::TextEdit::singleline(name)
                    .id(id)
                    .font(ty::body())
                    .text_color(th().text)
                    .background_color(th().well)
                    .margin(egui::Margin::symmetric(6, 3)),
            );
            if fresh {
                e.request_focus();
                let mut st = egui::text_edit::TextEditState::default();
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(name.chars().count()));
                st.cursor.set_char_range(Some(all));
                st.store(ui.ctx(), id);
            } else if e.lost_focus() {
                if !ui.input(|i| i.key_pressed(Key::Escape)) {
                    act = Some(Do::Rename(b.id.clone(), std::mem::take(name)));
                }
                *renaming = None;
                ui.ctx().data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
            }
        } else {
            p.circle_filled(pos2(text.left() + 4.0, name_y), 4.0, parse_hex(&b.color).unwrap_or(th().accent));
            paint_text_truncated(&p, pos2(text.left() + 14.0, name_y), Align2::LEFT_CENTER, &b.name, ty::label(), th().text, text.width() - 14.0);
        }
        let changed = b.updated_at.max(b.created_at);
        let meta = format!("{}, {}", count(b.items.len(), "item"), ago(changed, now_ms()));
        paint_text_truncated(&p, pos2(text.left(), name_y + 18.0), Align2::LEFT_CENTER, &meta, ty::small(), th().text_sec, text.width());

        if ht > 0.05 && renaming.as_ref().is_none_or(|n| n.0 != b.id) {
            let last = self.state.boards.len() < 2;
            let tools = [(Icon::Type, "Rename", false), (Icon::Copy, "Duplicate", false), (Icon::Trash, "Delete", true)];
            let n = if last { 2 } else { 3 };
            let chip = Rect::from_min_max(pos2(pic.right() - 6.0 - 24.0 * n as f32 - 4.0, pic.top() + 6.0), pos2(pic.right() - 6.0, pic.top() + 34.0));
            let mut over_pic = p.clone();
            over_pic.multiply_opacity(ht);
            over_pic.add(panel(chip, R_SM, th().elevated, Lift::Small));
            for (i, (icon, what, danger)) in tools.into_iter().take(n).enumerate() {
                let slot = Rect::from_min_size(chip.min + vec2(2.0 + i as f32 * 24.0, 2.0), Vec2::splat(24.0));
                let mut b_ui = ui.new_child(egui::UiBuilder::new().max_rect(slot).id_salt(("board_btn", &b.id, i)));
                b_ui.multiply_opacity(ht);
                if ui_icon_btn(&mut b_ui, icon, 14.0, 24.0, false, danger, what).clicked() {
                    act = Some(match i {
                        2 => Do::Delete(b.id.clone()),
                        1 => Do::Copy(b.id.clone()),
                        _ => {
                            *renaming = Some((b.id.clone(), b.name.clone()));
                            continue;
                        }
                    });
                }
            }
        }
        if act.is_none() && resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            act = Some(Do::Open(b.id.clone()));
        }
        act
    }

    fn request_previews(&mut self) {
        let mut want: Vec<String> = Vec::new();
        for b in &self.state.boards {
            let ids = b.items.iter().filter(|i| i.r#type == "image").filter_map(|i| i.asset_id.as_ref());
            want.extend(ids.take(MINI_PER_BOARD).cloned());
        }
        want.truncate(MINI_TOTAL);
        for id in want {
            let pv = &self.flow.previews;
            if pv.tex.contains_key(&id) || pv.waiting.contains(&id) || self.failed_tex.contains_key(&id) {
                continue;
            }
            let Some(a) = self.asset_by_id(&id) else { continue };
            let job = TexJob::Texture {
                asset_id: id.clone(),
                file_name: a.file_name.clone(),
                thumb_name: a.thumb_name.clone(),
                tier: MINI_EDGE,
            };
            if self.worker.tex_tx.send(job).is_ok() {
                self.flow.previews.waiting.insert(id);
            }
        }
    }

    pub(super) fn drop_previews(&mut self) {
        if !matches!(self.modal, Some(Modal::Boards { .. })) && !self.flow.previews.tex.is_empty() {
            self.flow.previews = Previews::default();
            self.tex_changed = true;
        }
    }

    pub(super) fn create_board(&mut self, name: String, preset: usize, layout: Option<usize>) {
        let (pid, _, col) = BOARD_PRESETS[preset.min(BOARD_PRESETS.len() - 1)];
        let bid = uid("brd");
        self.state.boards.push(Board {
            id: bid.clone(),
            name: if name.trim().is_empty() { "Untitled".into() } else { name.trim().into() },
            preset: pid.into(),
            color: col.into(),
            background: BG_THEME.into(),
            grayscale: false,
            viewport: Viewport::default(),
            created_at: now_ms(),
            updated_at: now_ms(),
            items: layout.map(|l| flow::layout_items(l, false, &self.ctx.clone())).unwrap_or_default(),
        });
        self.switch_board(bid);
        if layout.is_some() {
            self.open_view(Workspace::Moodboard);
            self.vp_initialized = true;
            self.fit_all();
            let ids: Vec<String> = self.active_board().items.iter().map(|i| i.id.clone()).collect();
            self.show_arrival(&ids);
        }
        self.show_toast("Board created", false);
    }

    pub(super) fn rename_board(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(b) = self.state.boards.iter_mut().find(|b| b.id == id && b.name != name) {
            b.name = name.into();
            b.updated_at = now_ms();
            self.schedule_save();
        }
    }

    pub(super) fn duplicate_board(&mut self, id: &str) {
        let Some(at) = self.state.boards.iter().position(|b| b.id == id) else { return };
        let mut dup = self.state.boards[at].clone();
        dup.id = uid("brd");
        dup.name = format!("{} copy", dup.name);
        (dup.created_at, dup.updated_at) = (now_ms(), now_ms());
        let nid = dup.id.clone();
        self.state.boards.insert(at + 1, dup);
        self.switch_board(nid);
        self.schedule_save();
        self.show_toast("Board duplicated. You are on the copy.", false);
    }

    pub(super) fn ask_delete_board(&mut self, id: &str) {
        let Some(b) = self.state.boards.iter().find(|b| b.id == id) else { return };
        if b.items.is_empty() {
            self.delete_board(id);
        } else {
            self.modal = Some(Modal::DeleteBoardConfirm { board_id: b.id.clone(), name: b.name.clone() });
        }
    }

    pub(super) fn delete_board(&mut self, id: &str) {
        if self.state.boards.len() < 2 {
            self.show_toast("This is your only board. Add another one before you delete it.", false);
            return;
        }
        let Some(at) = self.state.boards.iter().position(|b| b.id == id) else { return };
        if self.state.active_board_id == id {
            let next = if at == 0 { 1 } else { at - 1 };
            self.switch_board(self.state.boards[next].id.clone());
        }
        self.imports.retain(|_, job| {
            if job.board == id {
                job.cancel.store(true, Ordering::Relaxed);
                return false;
            }
            true
        });
        self.count_imports();
        if self.import_active && self.imports.values().all(|j| !j.open) {
            self.imports.clear();
            self.import_hide_at = Some(Instant::now());
        }
        let b = self.state.boards.remove(at);
        self.schedule_save();
        self.toast_with(format!("Deleted {}", b.name), ToastUndo::Board(at, Box::new(b)));
    }

    pub(super) fn step_board(&mut self, dir: i32) {
        let n = self.state.boards.len();
        let at = self.state.boards.iter().position(|b| b.id == self.state.active_board_id).unwrap_or(0);
        let b = &self.state.boards[(at as i32 + dir).rem_euclid(n as i32) as usize];
        let (id, name) = (b.id.clone(), b.name.clone());
        if n > 1 {
            self.switch_board(id);
            self.show_toast(name, false);
        }
    }

    pub(super) fn new_board_form(ui: &mut egui::Ui, preset: &mut usize, layout: &mut Option<usize>) {
        overlays::field_label(ui, "Start with");
        let options = [("blank", "Blank board"), ("layout", "A layout")];
        if let Some(o) = segmented_control(ui, Id::new("new_board_kind"), &options, if layout.is_some() { "layout" } else { "blank" }) {
            *layout = (o == "layout").then_some(0);
        }
        if layout.is_some() {
            ui.add_space(8.0);
            let cols = if ui.available_width() > 380.0 { 4 } else { 2 };
            ui.scope(|ui| {
                if let Some(i) = layout_picker(ui, cols, *layout, true) {
                    *layout = Some(i);
                }
            });
        }
        ui.add_space(8.0);
        overlays::field_label(ui, "Label color");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_space(-5.0);
            for (i, (_, _, hex)) in BOARD_PRESETS.iter().enumerate() {
                let c = parse_hex(hex).unwrap_or(th().accent);
                if dot_btn(ui, c, *preset == i).clicked() {
                    *preset = i;
                }
            }
        });
        ui.add_space(4.0);
    }
}

const NAME_H: f32 = 44.0;

fn thumb_rect(card: Rect) -> Rect {
    Rect::from_min_max(card.min, card.max - vec2(0.0, NAME_H))
}

fn new_card(ui: &mut egui::Ui, size: Vec2) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_STATE);
    let r = thumb_rect(r).shrink(1.2 * press(ui.ctx(), resp.id, resp.is_pointer_button_down_on()));
    let p = ui.painter();
    p.rect_filled(r, R_MD, th().ink((HOVER as f32 * ht) as u8));
    p.rect_stroke(r, R_MD, Stroke::new(1.0_f32, lerp_color(th().ink(EDGE), th().ink(STRONG), ht)), StrokeKind::Inside);
    let col = lerp_color(th().text_sec, th().text, ht);
    icons::draw(p, Rect::from_center_size(r.center() - vec2(0.0, 12.0), Vec2::splat(20.0)), Icon::Plus, col);
    p.text(r.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, "New board", ty::body(), col);
    if resp.has_focus() {
        focus_ring(p, r.expand(2.5), R_MD + 2.5);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip("new_board", ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_naturally() {
        let now = 1_000_000_000_000;
        let m = 60_000;
        for (mins, s) in [(0, "just now"), (5, "5 min ago"), (60, "1 hour ago"), (60 * 30, "1 day ago"), (1440 * 90, "3 months ago")] {
            assert_eq!(ago(now - mins * m, now), s);
        }
    }

    #[test]
    fn previews_are_small_and_keep_their_shape() {
        let src = egui::ColorImage::new([512, 300], Color32::from_rgb(10, 20, 30));
        let out = shrunk(&src, 96);
        assert!(out.size[0] <= 96 && out.size[1] >= 48 && out.size[1] <= 60, "{:?}", out.size);
        assert!(out.pixels.iter().all(|c| *c == Color32::from_rgb(10, 20, 30)));
        assert_eq!(shrunk(&egui::ColorImage::new([3, 500], Color32::RED), 96).size[0], 1);
    }
}
