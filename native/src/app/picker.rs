use super::*;

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Of {
    Swatch(String),
    Palette(String, usize),
    Text(String),
    /// The own colour of the brush or the highlighter.
    Ink(Tool),
}

pub(super) struct Picker {
    pub of: Of,
    button: Option<Rect>,
    hsv: [f32; 3],
    typed: String,
    was: String,
    step: Option<usize>,
    redo: Vec<UndoSnapshot>,
    placing: bool,
    others: Vec<Color32>,
    pub rect: Rect,
    since: f64,
}

const W: f32 = 224.0;
const PAD: f32 = 10.0;
const CONTROLS_H: f32 = PAD * 2.0 + 10.0 + 12.0 + 12.0 + 28.0;
const PER_ROW: usize = 8; // swatches per row

fn to_rgb([h, s, v]: [f32; 3]) -> Color32 {
    let part = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    Color32::from_rgb(part(5.0), part(3.0), part(1.0))
}

fn to_hsv(c: Color32, old: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0);
    let (v, low) = (r.max(g).max(b), r.min(g).min(b));
    let d = v - low;
    if v == 0.0 {
        return [old[0], old[1], 0.0];
    }
    if d == 0.0 {
        return [old[0], 0.0, v];
    }
    let h = if v == r {
        (g - b) / d
    } else if v == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [(h / 6.0).rem_euclid(1.0), d / v, v]
}

fn beside(anchor: Rect, size: Vec2, room: Rect) -> Rect {
    const GAP: f32 = 12.0;
    let fit = |min: Pos2| {
        let max = (room.max - size).max(room.min);
        Rect::from_min_size(min.clamp(room.min, max), size)
    };
    let c = anchor.center() - size * 0.5;
    let spots = [
        pos2(anchor.right() + GAP, anchor.top()),
        pos2(anchor.left() - GAP - size.x, anchor.top()),
        pos2(c.x, anchor.bottom() + GAP),
        pos2(c.x, anchor.top() - GAP - size.y),
    ];
    spots.into_iter().map(fit).find(|r| !r.intersects(anchor)).unwrap_or_else(|| fit(spots[0]))
}

fn palette_cell(rect: Rect, zoom: f32, n: usize, i: usize) -> Rect {
    let top = rect.top() + palette_head(rect, zoom);
    let w = rect.width() / n.max(1) as f32;
    Rect::from_min_max(pos2(rect.left() + i as f32 * w, top), pos2(rect.left() + (i + 1) as f32 * w, rect.bottom()))
}

pub(super) fn palette_head(rect: Rect, zoom: f32) -> f32 {
    (22.0 * zoom).min(rect.height() * 0.35)
}

impl RefboardApp {
    fn color_of(&self, of: &Of) -> Option<String> {
        let (Of::Swatch(id) | Of::Palette(id, _) | Of::Text(id)) = of else {
            return Some(self.ink_hex());
        };
        let it = self.active_board().items.iter().find(|i| &i.id == id && !i.locked)?;
        match of {
            Of::Swatch(_) => Some(it.hex.clone().unwrap_or_else(|| "#3892BA".into())),
            Of::Palette(_, n) => it.colors.as_ref()?.get(*n).cloned(),
            _ => Some(self.shown(it).color.clone().unwrap_or_else(|| "#ECECEF".into())),
        }
    }

    fn put_color(&mut self, of: &Of, hex: String) {
        let (Of::Swatch(id) | Of::Palette(id, _) | Of::Text(id)) = of else {
            return self.set_ink(&hex);
        };
        let Some(it) = self.active_board_mut().items.iter_mut().find(|i| &i.id == id) else { return };
        match of {
            Of::Swatch(_) => it.hex = Some(hex),
            Of::Palette(_, n) => {
                if let Some(c) = it.colors.as_mut().and_then(|c| c.get_mut(*n)) {
                    *c = hex;
                }
            }
            _ => it.color = Some(hex),
        }
        self.swatch_hex_id.clear();
        self.schedule_save();
    }

    pub(super) fn open_picker(&mut self, of: Of, button: Option<Rect>, placing: bool) {
        let Some(was) = self.color_of(&of) else { return };
        let c = parse_hex(&was).unwrap_or(th().accent);
        self.stop_eyedropper();
        self.picker = Some(Picker {
            of,
            button,
            hsv: to_hsv(c, [0.0; 3]),
            typed: color_to_hex(c),
            was,
            step: None,
            redo: Vec::new(),
            placing,
            others: self.board_colors(),
            rect: Rect::NOTHING,
            since: self.ctx.input(|i| i.time),
        });
        self.ctx.move_to_top(layer());
        self.ctx.request_repaint();
    }

    fn board_colors(&self) -> Vec<Color32> {
        let items = &self.active_board().items;
        let found = items.iter().filter(|i| i.r#type == "image").filter_map(|i| self.asset_by_id(i.asset_id.as_deref()?));
        let mut out: Vec<Color32> = Vec::new();
        let hexes = items
            .iter()
            .filter_map(|i| i.hex.as_ref())
            .chain(items.iter().filter_map(|i| i.colors.as_ref()).flatten())
            .chain(found.flat_map(|a| &a.palette))
            .chain(items.iter().flat_map(|i| [&i.stroke, &i.color]).flatten());
        for c in hexes.filter_map(|h| parse_hex(h)).map(|c| c.to_opaque()) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out.truncate(PER_ROW * 2);
        out
    }

    pub(super) fn item_clicked(&mut self, at: Pos2, again: bool) {
        let items = &self.active_board().items;
        let hit = hit_test_top_idx(items, &self.paint_order(), self.screen_to_world(at), ink::REACH / self.vp.zoom);
        let of = hit.and_then(|it| match it.r#type.as_str() {
            "swatch" => Some(Of::Swatch(it.id.clone())),
            "palette" => {
                let n = it.colors.as_ref()?.len();
                let r = self.item_screen_rect(it);
                (0..n).find(|&i| palette_cell(r, self.vp.zoom, n, i).contains(at)).map(|i| Of::Palette(it.id.clone(), i))
            }
            _ => None,
        });
        let id = hit.map(|i| i.id.clone());
        if self.picker.as_ref().is_some_and(|k| Some(&k.of) == of.as_ref()) {
            if !again {
                self.picker = None;
            }
            return;
        }
        self.picker = None;
        if let Some((of, id)) = of.zip(id) {
            self.selected = vec![id];
            self.open_picker(of, None, false);
        }
    }

    /// Opens or closes the picker for a button that draws itself.
    pub(super) fn toggle_picker(&mut self, of: Of, button: Rect) {
        if self.picker.take_if(|k| k.of == of).is_none() {
            self.open_picker(of, Some(button), true);
        }
    }

    pub(super) fn color_button(&mut self, ui: &mut egui::Ui, of: Of, width: f32) {
        let Some(hex) = self.color_of(&of) else { return };
        let (r, resp) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
        let open = self.picker.as_ref().is_some_and(|k| k.of == of);
        if let Some(b) = self.picker.as_mut().filter(|_| open).and_then(|k| k.button.as_mut()) {
            *b = r;
        }
        let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus() || open, T_HOVER);
        let p = ui.painter();
        p.rect_filled(r, R_SM, parse_hex(&hex).unwrap_or(th().accent));
        p.rect_stroke(r, R_SM, Stroke::new(1.0_f32, lerp_color(th().ink(EDGE), th().ink(140), ht)), StrokeKind::Inside);
        if resp.has_focus() || open {
            focus_ring(p, r, R_SM);
        }
        if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Color picker").clicked() {
            if open {
                self.picker = None;
            } else {
                self.open_picker(of, Some(r), false);
            }
        }
    }

    pub(super) fn pick(&mut self, c: Color32) {
        let Some(mut k) = self.picker.take() else { return };
        let hex = color_to_hex(c);
        if self.color_of(&k.of).is_some_and(|now| normalize_hex(&now).as_ref() != Some(&hex)) {
            if k.step.is_none() && !k.placing {
                k.redo = std::mem::take(&mut self.redo_stack);
                self.push_undo();
                k.step = Some(self.undo_stack.len());
            }
            self.put_color(&k.of, hex);
        }
        self.picker = Some(k);
    }

    pub(super) fn picked_from_image(&mut self, c: Color32) {
        self.pick(c);
        self.stop_eyedropper();
        let now = self.ctx.input(|i| i.time);
        if let Some(k) = &mut self.picker {
            k.since = now;
        }
    }

    pub(super) fn cancel_picker(&mut self) {
        let Some(k) = self.picker.take() else { return };
        if self.color_of(&k.of).is_none_or(|now| now == k.was) {
            return;
        }
        self.put_color(&k.of, k.was);
        if k.step == Some(self.undo_stack.len()) {
            self.undo_stack.pop();
            self.redo_stack = k.redo;
        }
    }

    fn picker_anchor(&self, k: &Picker) -> Option<Rect> {
        self.color_of(&k.of)?;
        if matches!(k.of, Of::Ink(tool) if tool != self.tool) {
            return None;
        }
        if k.button.is_some() {
            return k.button;
        }
        let (Of::Swatch(id) | Of::Palette(id, _) | Of::Text(id)) = &k.of else { return None };
        let it = self.active_board().items.iter().find(|i| &i.id == id)?;
        let r = self.item_screen_rect(it);
        Some(match k.of {
            Of::Palette(_, i) => palette_cell(r, self.vp.zoom, it.colors.as_ref()?.len(), i),
            _ => r,
        })
    }

    pub(super) fn draw_picker(&mut self, ctx: &egui::Context) {
        if self.eyedropper.is_some() {
            return;
        }
        let Some(mut k) = self.picker.take() else { return };
        let Some(anchor) = self.picker_anchor(&k) else { return };
        if self.modal.is_some() || self.lightbox.is_some() || self.popup.is_some() || self.crop.is_some() {
            return;
        }
        let (now, pressed, at) = ctx.input(|i| {
            let hit = i.pointer.primary_pressed() || i.pointer.secondary_pressed();
            (i.time, hit, i.pointer.interact_pos())
        });
        if now > k.since && pressed && at.is_some_and(|q| !k.rect.contains(q) && !anchor.contains(q)) {
            return;
        }

        let sr = ctx.screen_rect();
        let top = sr.top() + if self.topbar_visible { TOPBAR_H } else { 0.0 };
        let room = Rect::from_min_max(pos2(sr.left() + 6.0, top + 6.0), sr.max - vec2(6.0, 6.0));
        let rows = k.others.len().div_ceil(PER_ROW) as f32;
        let others = 26.0 + rows * 26.0;
        let others = if rows > 0.0 && room.height() >= CONTROLS_H + others + 64.0 { others } else { 0.0 };
        let field_h = (room.height() - CONTROLS_H - others).clamp(40.0, 128.0);
        let size = vec2(W, CONTROLS_H + field_h + others);
        let mut r = beside(anchor, size, room);
        let bar = self.context_bar_rect.expand(6.0);
        if r.intersects(bar) && bar.bottom() + size.y <= room.bottom() {
            r = r.translate(vec2(0.0, bar.bottom() - r.top()));
        }
        k.rect = r;
        let shown = self.color_of(&k.of).and_then(|h| parse_hex(&h)).unwrap_or(th().accent).to_opaque();
        if to_rgb(k.hsv) != shown {
            k.hsv = to_hsv(shown, k.hsv);
        }

        let age = (now - k.since) as f32 / motion::secs(0.12).max(1e-4);
        if age < 1.0 {
            ctx.request_repaint();
        }
        let (mut out, mut copy, mut sample, mut done) = (None, false, false, false);
        egui::Area::new(layer().id).order(layer().order).fixed_pos(r.min).constrain(false).show(ctx, |ui| {
            ui.set_opacity(age.clamp(0.0, 1.0));
            let (r, _) = ui.allocate_exact_size(size, Sense::click_and_drag());
            let p = ui.painter().clone();
            paint_card(&p, r, R_MD, th().elevated);
            let mut y = r.top() + PAD;
            let (x0, w) = (r.left() + PAD, W - PAD * 2.0);
            let mut line = |h: f32, gap: f32| {
                let l = Rect::from_min_size(pos2(x0, y), vec2(w, h));
                y += h + gap;
                l
            };

            let field = line(field_h, 10.0);
            if let Some(q) = held(ui, field, "picker_field") {
                k.hsv[1] = q.x;
                k.hsv[2] = 1.0 - q.y;
                out = Some(to_rgb(k.hsv));
            }
            let strip = line(12.0, 12.0);
            if let Some(q) = held(ui, strip, "picker_hue") {
                k.hsv[0] = q.x.min(0.9999);
                out = Some(to_rgb(k.hsv));
            }
            let cur = to_rgb(k.hsv);
            paint_field(&p, field, k.hsv);
            paint_hue(&p, strip, k.hsv[0]);

            let row = line(28.0, 10.0);
            let chip = Rect::from_min_size(row.min, Vec2::splat(28.0));
            p.rect_filled(chip, R_SM, cur);
            p.rect_stroke(chip, R_SM, Stroke::new(1.0_f32, th().ink(EDGE)), StrokeKind::Inside);
            let slot = |i: f32| Rect::from_min_size(pos2(row.right() - 28.0 - i * 30.0, row.top()), Vec2::splat(28.0));
            let id = Id::new("picker_hex");
            if !ui.memory(|m| m.has_focus(id)) {
                k.typed = color_to_hex(cur);
            }
            let hex = egui::TextEdit::singleline(&mut k.typed)
                .id(id)
                .font(ty::value())
                .text_color(th().text)
                .background_color(th().well)
                .vertical_align(egui::Align::Center)
                .margin(egui::Margin::symmetric(8, 5));
            let hex = ui.put(
                Rect::from_min_max(pos2(chip.right() + 6.0, row.top()), pos2(slot(1.0).left() - 6.0, row.bottom())),
                hex,
            );
            if hex.gained_focus() {
                let mut st = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(k.typed.chars().count()));
                st.cursor.set_char_range(Some(all));
                st.store(ctx, id);
            }
            if hex.changed() {
                if let Some(c) = parse_hex(&k.typed) {
                    k.hsv = to_hsv(c.to_opaque(), k.hsv);
                    out = Some(c.to_opaque());
                }
            }
            done = hex.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let mut tool = |i: f32, icon: Icon, tip: &str| {
                let mut b = ui.new_child(egui::UiBuilder::new().max_rect(slot(i)).id_salt(("picker_tool", i as u8)));
                ui_icon_btn(&mut b, icon, 16.0, ROW, false, false, tip).clicked()
            };
            copy = tool(1.0, Icon::Copy, "Copy hex");
            sample = tool(0.0, Icon::Eyedropper, "Eyedropper tool");

            if others > 0.0 {
                let l = line(16.0, 4.0);
                p.text(l.left_center(), Align2::LEFT_CENTER, "On this board", ty::small(), th().text_sec);
                for (i, c) in k.others.iter().enumerate() {
                    let at = l.left_bottom() + vec2((i % PER_ROW) as f32 * 26.0, 4.0 + (i / PER_ROW) as f32 * 26.0);
                    let b = Rect::from_min_size(at, Vec2::splat(22.0));
                    let resp = ui.interact(b, Id::new(("picker_other", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
                    p.rect_filled(b, R_XS, *c);
                    p.rect_stroke(b, R_XS, Stroke::new(1.0_f32, lerp_color(th().ink(EDGE), th().ink(140), ht)), StrokeKind::Inside);
                    if resp.has_focus() {
                        focus_ring(&p, b.expand(2.0), R_SM);
                    }
                    if *c == cur {
                        p.rect_stroke(b.expand(2.0), R_SM, Stroke::new(1.5_f32, th().accent_bright), StrokeKind::Inside);
                    }
                    if resp.on_hover_text(color_to_hex(*c)).clicked() {
                        k.hsv = to_hsv(*c, k.hsv);
                        out = Some(*c);
                    }
                }
            }
        });
        let code = color_to_hex(out.unwrap_or(shown));
        self.picker = Some(k);
        if let Some(c) = out {
            self.pick(c);
        }
        if copy {
            self.copy_text(&code, &format!("Copied {code}"));
        }
        if sample {
            if self.active_board().items.iter().any(|i| i.r#type == "image") {
                self.toggle_eyedropper();
            } else {
                self.show_toast("There is no image on this board to pick from", false);
            }
        }
        if done {
            self.picker = None;
        }
    }
}

fn layer() -> LayerId {
    LayerId::new(Order::Foreground, Id::new("picker_area"))
}

fn held(ui: &egui::Ui, r: Rect, id: &str) -> Option<Pos2> {
    let resp = ui.interact(r, Id::new(id), Sense::click_and_drag());
    let q = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.clicked())?;
    Some(((q - r.min) / r.size()).to_pos2().clamp(Pos2::ZERO, pos2(1.0, 1.0)))
}

fn paint_field(p: &Painter, r: Rect, hsv: [f32; 3]) {
    const N: u32 = 16;
    let mut m = Mesh::default();
    for j in 0..=N {
        for i in 0..=N {
            let (s, v) = (i as f32 / N as f32, 1.0 - j as f32 / N as f32);
            m.colored_vertex(r.lerp_inside(vec2(s, 1.0 - v)), to_rgb([hsv[0], s, v]));
            if i < N && j < N {
                let a = j * (N + 1) + i;
                m.add_triangle(a, a + 1, a + N + 1);
                m.add_triangle(a + 1, a + N + 1, a + N + 2);
            }
        }
    }
    p.add(m);
    round_off(p, r, R_SM);
    thumb(p, r.lerp_inside(vec2(hsv[1], 1.0 - hsv[2])), to_rgb(hsv));
}

fn paint_hue(p: &Painter, r: Rect, h: f32) {
    let mut m = Mesh::default();
    for i in 0..=6u32 {
        let x = i as f32 / 6.0;
        let c = to_rgb([x, 1.0, 1.0]);
        m.colored_vertex(r.lerp_inside(vec2(x, 0.0)), c);
        m.colored_vertex(r.lerp_inside(vec2(x, 1.0)), c);
        if i < 6 {
            m.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
            m.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
        }
    }
    p.add(m);
    round_off(p, r, r.height() * 0.5);
    thumb(p, pos2((r.left() + h * r.width()).clamp(r.left() + 6.0, r.right() - 6.0), r.center().y), to_rgb([h, 1.0, 1.0]));
}

fn round_off(p: &Painter, r: Rect, radius: f32) {
    let w = radius * 0.5;
    p.rect_stroke(r.expand(w), radius + w, Stroke::new(w + 0.5, th().elevated), StrokeKind::Inside);
}

fn thumb(p: &Painter, c: Pos2, col: Color32) {
    p.circle_filled(c, 7.5, Color32::from_black_alpha(90));
    p.circle_filled(c, 6.5, Color32::WHITE);
    p.circle_filled(c, 4.5, col);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_round_trip() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(5) {
                    let c = Color32::from_rgb(r, g, b);
                    assert_eq!(to_rgb(to_hsv(c, [0.3, 0.4, 0.5])), c);
                }
            }
        }
        assert_eq!(to_hsv(Color32::BLACK, [0.3, 0.4, 0.5]), [0.3, 0.4, 0.0]);
        assert_eq!(to_hsv(Color32::WHITE, [0.3, 0.4, 0.5]), [0.3, 0.0, 1.0]);
    }

    #[test]
    fn it_opens_beside_the_colour_and_inside_the_window() {
        let size = vec2(224.0, 262.0);
        for (w, h) in [(420.0, 700.0), (1200.0, 800.0), (320.0, 320.0)] {
            let room = Rect::from_min_size(pos2(6.0, 40.0), vec2(w - 12.0, h - 46.0));
            for at in [pos2(20.0, 60.0), pos2(w * 0.5, h * 0.5), pos2(w - 60.0, h - 60.0)] {
                let r = beside(Rect::from_center_size(at, vec2(50.0, 60.0)), size, room);
                assert!(room.contains_rect(r), "{r:?} in {w}x{h}");
            }
        }
        let a = Rect::from_min_size(pos2(500.0, 300.0), vec2(100.0, 140.0));
        let room = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
        assert_eq!(beside(a, size, room).left(), 612.0);
    }
}
