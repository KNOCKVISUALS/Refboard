//! Appearance: applying themes, the theme picker shown in Settings, and the window's shape.

use super::*;
use crate::theme::{self, Theme, THEMES};

const FADE: f32 = 0.25;

impl RefboardApp {
    /// Switch to a theme by id; [`Self::tick_theme`] cross-fades to it.
    pub(super) fn set_theme(&mut self, id: &str) {
        let to = theme::by_id(id);
        if self.state.settings.theme != to.id {
            self.state.settings.theme = to.id.into();
            self.schedule_save();
        }
    }

    /// Follow `settings.theme`, whoever changed it (picker, imported backup), with a short fade.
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

    /// Theme picker, drawn inside the Settings dialog.
    pub(super) fn appearance_section(&mut self, ui: &mut egui::Ui) {
        self.motion_row(ui);
        ui.add_space(14.0);
        ui.label(egui::RichText::new("Theme").size(11.5).color(th().text_sec));
        ui.add_space(4.0);
        const GAP: f32 = 8.0;
        let avail = ui.available_width().min(420.0);
        let cols = ((avail + GAP) / (104.0 + GAP)).floor().clamp(1.0, 3.0) as usize;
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
        ui.add_space(10.0);
    }

    /// How lively the app is.
    fn motion_row(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Motion").size(11.5).color(th().text_sec));
        ui.add_space(3.0);
        let now = self.state.settings.motion.clone();
        let options = [("full", "Full"), ("subtle", "Subtle"), ("off", "Off")];
        if let Some(m) = segmented_control(ui, Id::new("set_motion"), &options, &now) {
            self.state.settings.motion = m.into();
            self.schedule_save();
        }
        ui.add_space(3.0);
        let about = match self.state.settings.motion.as_str() {
            "off" => "Nothing moves by itself. Changes appear at once.",
            "subtle" => "Short fades, nothing bends or bounces.",
            _ if self.motion_held_back() => on_mac(
                "Plays as Subtle, because Animation effects are off in Windows.",
                "Plays as Subtle, because Reduce motion is on in macOS.",
            ),
            _ => "Notes peel like paper, and items settle where you put them.",
        };
        ui.label(egui::RichText::new(about).size(10.5).color(th().text_muted));
    }

    /// Keep the window's rounded corners in step with the window state.
    pub(super) fn sync_window_corners(&mut self, reapply: bool) {
        let want = !self.maximized;
        if self.hwnd != 0 && (reapply || self.corners_for != Some(want)) {
            self.corners_for = Some(want);
            self.window_rounded = win32::set_rounded_corners(self.hwnd, want) && want;
        }
    }

    /// Corner radius of the window outline: 0 when maximized or on Windows 10.
    pub(super) fn window_radius(&self) -> CornerRadius {
        CornerRadius::same(if self.window_rounded && !self.maximized { win32::WINDOW_RADIUS } else { 0 })
    }
}

/// A miniature Refboard window painted in the theme's own colours, with its name below.
fn theme_card(ui: &mut egui::Ui, t: &Theme, w: f32, selected: bool) -> egui::Response {
    let prev_h = (w * 0.56).round();
    let (r, resp) = ui.allocate_exact_size(vec2(w, prev_h + 20.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, t.name));
    let ease = egui::emath::easing::cubic_out;
    let ht = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hov"), resp.hovered() || resp.has_focus(), motion::secs(0.14), ease);
    let st = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("sel"), selected, motion::secs(0.2), ease);
    let press = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let p = ui.painter();

    let card = Rect::from_min_size(r.min, vec2(w, prev_h)).shrink(2.0).translate(vec2(0.0, press - ht * 1.5));
    if ht > 0.01 {
        p.add(
            egui::epaint::Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: Color32::from_black_alpha((ht * if th().light { 45.0 } else { 110.0 }) as u8),
            }
            .as_shape(card, 7.0),
        );
    }
    p.rect_filled(card, 7.0, t.well);
    let bar_h = (card.height() * 0.19).max(9.0);
    let bar = Rect::from_min_size(card.min, vec2(card.width(), bar_h));
    p.rect_filled(bar, CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, t.chrome);
    p.rect_filled(Rect::from_min_size(bar.min + vec2(7.0, bar_h * 0.5 - 1.5), vec2(w * 0.24, 3.0)), 1.5, t.text);
    for (i, c) in [t.text_muted, t.text_muted, t.danger].into_iter().enumerate() {
        p.circle_filled(pos2(bar.right() - 21.0 + i as f32 * 7.0, bar.center().y), 2.0, c);
    }
    let rail = Rect::from_min_max(pos2(card.left(), bar.bottom()), pos2(card.left() + 11.0, card.bottom()));
    p.rect_filled(rail, CornerRadius { nw: 0, ne: 0, sw: 7, se: 0 }, t.chrome);
    for (i, c) in [t.accent_bright, t.text_sec, t.text_sec].into_iter().enumerate() {
        p.circle_filled(pos2(rail.center().x, rail.top() + 7.0 + i as f32 * 8.0), 2.0, c);
    }
    let body = Rect::from_min_max(pos2(rail.right() + 6.0, bar.bottom() + 6.0), card.max - vec2(6.0, 6.0));
    p.rect_filled(body, 4.0, t.elevated);
    p.rect_stroke(body, 4.0, Stroke::new(1.0_f32, t.ink(28)), StrokeKind::Inside);
    let line = |y: f32, frac: f32, c: Color32| {
        p.rect_filled(Rect::from_min_size(body.min + vec2(6.0, y), vec2((body.width() - 12.0) * frac, 3.0)), 1.5, c);
    };
    line(6.0, 0.75, t.text);
    line(12.0, 0.5, t.text_sec);
    let pill = Rect::from_min_max(pos2(body.right() - body.width() * 0.45, body.bottom() - 13.0), body.max - vec2(5.0, 5.0));
    p.rect_filled(pill, 4.0, t.accent);

    p.rect_stroke(card, 7.0, Stroke::new(1.0_f32, th().ink((28.0 + ht * 40.0) as u8)), StrokeKind::Outside);
    if st > 0.01 {
        p.rect_stroke(card, 7.0, Stroke::new(2.0_f32, th().accent_bright.gamma_multiply(st)), StrokeKind::Outside);
        let c = card.right_bottom() - vec2(2.0, 2.0);
        p.circle_filled(c, 7.0 * st, th().accent);
        let tick = [c + vec2(-3.0, 0.2) * st, c + vec2(-0.8, 2.4) * st, c + vec2(3.2, -2.2) * st];
        p.add(egui::Shape::line(tick.to_vec(), Stroke::new(1.5 * st, th().on_accent)));
    }
    paint_text_truncated(
        p,
        pos2(r.center().x, r.bottom() - 8.0),
        Align2::CENTER_CENTER,
        t.name,
        FontId::proportional(11.0),
        lerp_color(th().text_sec, th().text, ht.max(st)),
        w,
    );
    resp
}
