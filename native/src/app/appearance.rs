use super::*;
use crate::theme::{Theme, THEMES};

const FADE: f32 = 0.25;

impl RefboardApp {
    pub(super) fn set_theme(&mut self, id: &str) {
        let to = theme::by_id(id);
        if self.state.settings.theme != to.id {
            self.state.settings.theme = to.id.into();
            self.schedule_save();
        }
    }

    pub(super) fn tick_theme(&mut self, ctx: &egui::Context) {
        let target = theme::by_id(&self.state.settings.theme);
        let running = self.theme_fade.map(|f| f.1.id);
        if running != Some(target.id) && (running.is_some() || th().id != target.id) {
            self.theme_fade = Some((th(), target, Instant::now()));
        }
        let Some((from, to, started)) = self.theme_fade else { return };
        let t = (started.elapsed().as_secs_f32() / motion::secs(FADE).max(1e-4)).min(1.0);
        theme::set(from.lerp(to, egui::emath::easing::cubic_in_out(t)));
        ctx.set_visuals(th().visuals());
        if t >= 1.0 {
            self.theme_fade = None;
        }
        ctx.request_repaint();
    }

    pub(super) fn appearance_section(&mut self, ui: &mut egui::Ui) {
        self.motion_row(ui);
        group_sep(ui);
        overlays::setting_name(ui, "Theme");
        ui.add_space(2.0);
        const GAP: f32 = 10.0;
        let avail = ui.available_width();
        let cols = ((avail + GAP) / (84.0 + GAP)).floor().clamp(1.0, 5.0) as usize;
        let w = (avail - GAP * (cols - 1) as f32) / cols as f32;
        let current = theme::by_id(&self.state.settings.theme).id;
        let mut picked = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            for row in THEMES.chunks(cols) {
                ui.horizontal(|ui| {
                    for t in row {
                        if theme_card(ui, t, w, t.id == current).clicked() {
                            picked = Some(t.id);
                        }
                    }
                });
            }
        });
        if let Some(id) = picked {
            self.set_theme(id);
        }
        if self.active_board().background != BG_THEME {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(say("This board has a fixed background.", ty::body(), th().text_sec));
                if text_btn(ui, "Match theme").clicked() {
                    self.match_board_theme();
                }
            });
        }
    }

    pub(super) fn match_board_theme(&mut self) {
        if self.active_board().background != BG_THEME {
            self.push_undo();
            self.active_board_mut().background = BG_THEME.into();
            self.schedule_save();
        }
    }

    fn motion_row(&mut self, ui: &mut egui::Ui) {
        overlays::setting_name(ui, "Motion");
        let now = self.state.settings.motion.clone();
        let options = [("full", "Full"), ("subtle", "Subtle"), ("off", "Off")];
        if let Some(m) = segmented_control(ui, Id::new("set_motion"), &options, &now) {
            self.state.settings.motion = m.into();
            self.schedule_save();
        }
        ui.add_space(2.0);
        let about = match self.state.settings.motion.as_str() {
            "off" => "Nothing moves by itself. Changes appear at once.",
            "subtle" => "Short fades, nothing bends or bounces.",
            _ if self.motion_held_back() => on_mac(
                "Plays as Subtle, because Animation effects are off in Windows.",
                "Plays as Subtle, because Reduce motion is on in macOS.",
            ),
            _ => "Notes peel like paper, and items settle where you put them.",
        };
        ui.label(say(about, ty::small(), th().text_sec));
    }

    pub(super) fn sync_window_corners(&mut self, reapply: bool) {
        let want = !self.maximized && !self.full_screen;
        if self.hwnd != 0 && (reapply || self.corners_for != Some(want)) {
            self.corners_for = Some(want);
            self.window_rounded = win32::set_rounded_corners(self.hwnd, want) && want;
        }
    }

    pub(super) fn window_radius(&self) -> CornerRadius {
        CornerRadius::same(if self.window_rounded && !self.maximized && !self.full_screen { win32::WINDOW_RADIUS } else { 0 })
    }
}

fn theme_card(ui: &mut egui::Ui, t: &Theme, w: f32, selected: bool) -> egui::Response {
    let prev_h = (w * 0.64).round();
    let (r, resp) = ui.allocate_exact_size(vec2(w, prev_h + 22.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, t.name));
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let st = ease(ui.ctx(), resp.id.with("sel"), selected, T_STATE);
    let p = ui.painter();

    let card = Rect::from_min_size(r.min, vec2(w, prev_h)).shrink(1.2 * press(ui.ctx(), resp.id, resp.is_pointer_button_down_on()));
    p.rect_filled(card, 7.0, t.board);
    let bar_h = (card.height() * 0.19).max(9.0);
    let bar = Rect::from_min_size(card.min, vec2(card.width(), bar_h));
    p.rect_filled(bar, CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, t.chrome);
    p.rect_filled(Rect::from_min_size(bar.min + vec2(7.0, bar_h * 0.5 - 1.5), vec2(w * 0.24, 3.0)), 1.5, t.text);
    for (i, c) in [t.text_muted; 3].into_iter().enumerate() {
        p.circle_filled(pos2(bar.right() - 21.0 + i as f32 * 7.0, bar.center().y), 2.0, c);
    }
    let rail = Rect::from_min_max(pos2(card.left(), bar.bottom()), pos2(card.left() + 11.0, card.bottom()));
    p.rect_filled(rail, CornerRadius { nw: 0, ne: 0, sw: 7, se: 0 }, t.chrome);
    for (i, c) in [t.accent_bright, t.text_sec, t.text_sec].into_iter().enumerate() {
        p.circle_filled(pos2(rail.center().x, rail.top() + 7.0 + i as f32 * 8.0), if i == 0 { 2.5 } else { 2.0 }, c);
    }
    let body = Rect::from_min_max(pos2(rail.right() + 6.0, bar.bottom() + 6.0), card.max - vec2(6.0, 6.0));
    p.rect_filled(body, 4.0, t.elevated);
    p.rect_stroke(body, 4.0, Stroke::new(1.0_f32, t.ink(EDGE)), StrokeKind::Inside);
    let line = |y: f32, frac: f32, c: Color32| {
        p.rect_filled(Rect::from_min_size(body.min + vec2(6.0, y), vec2((body.width() - 12.0) * frac, 3.0)), 1.5, c);
    };
    line(6.0, 0.75, t.text);
    line(12.0, 0.4, t.text_sec);
    let pill = Rect::from_min_max(pos2(body.right() - body.width() * 0.45, body.bottom() - 15.0), body.max - vec2(5.0, 5.0));
    p.rect_filled(pill, 4.0, t.accent);

    p.rect_stroke(card, 7.0, Stroke::new(1.0_f32, lerp_color(th().ink(EDGE), th().ink(STRONG), ht)), StrokeKind::Inside);
    if resp.has_focus() {
        focus_ring(p, card.expand(2.5), 9.5);
    }
    if st > 0.01 {
        p.rect_stroke(card, 7.0, Stroke::new(2.0_f32, th().accent_bright.gamma_multiply(st)), StrokeKind::Inside);
        let c = card.right_bottom() - vec2(6.0, 6.0);
        p.circle_filled(c, 7.0 * st, th().accent);
        let tick = [c + vec2(-3.0, 0.2) * st, c + vec2(-0.8, 2.4) * st, c + vec2(3.2, -2.2) * st];
        p.add(egui::Shape::line(tick.to_vec(), Stroke::new(1.5 * st, th().on_accent)));
    }
    paint_text_truncated(
        p,
        pos2(r.center().x, r.bottom() - 8.0),
        Align2::CENTER_CENTER,
        t.name,
        ty::small(),
        lerp_color(th().text_sec, th().text, ht.max(st)),
        w,
    );
    resp
}
