use super::*;
use eframe::egui::emath::easing;
use eframe::egui::epaint::Shadow;

pub(super) const T_HOVER: f32 = 0.12;
pub(super) const T_STATE: f32 = 0.18;

pub(super) const R_XS: f32 = 4.0;
pub(super) const R_SM: f32 = 6.0;
pub(super) const R_MD: f32 = 10.0;
pub(super) const R_LG: f32 = 14.0;

/// Height of a button, a field, a row and a tab.
pub(super) const ROW: f32 = 28.0;

/// The type sizes of the interface. Board text has its own.
pub(super) mod ty {
    use super::FontId;
    use crate::fonts::strong;

    pub fn key() -> FontId {
        strong(11.0)
    }
    pub fn small() -> FontId {
        FontId::proportional(12.0)
    }
    pub fn label() -> FontId {
        strong(13.0)
    }
    pub fn body() -> FontId {
        FontId::proportional(13.0)
    }
    pub fn head() -> FontId {
        strong(15.0)
    }
    pub fn title() -> FontId {
        strong(20.0)
    }
    /// For values that change: every digit is as wide as the next.
    pub fn value() -> FontId {
        FontId::monospace(12.0)
    }
}

pub(super) fn say(text: impl Into<String>, font: FontId, color: Color32) -> egui::RichText {
    egui::RichText::new(text).font(font).color(color)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lift {
    Small,
    Float,
    Dialog,
}

/// A close dark edge, a middle and a wide soft one. One blur alone ends in a visible line.
pub(super) fn lift(r: Rect, radius: f32, kind: Lift) -> egui::Shape {
    let layers: &[(i8, u8, u8, u8)] = match kind {
        Lift::Small => &[(1, 3, 72, 31)],
        Lift::Float => &[(10, 32, 51, 18), (4, 12, 56, 20), (1, 2, 77, 26)],
        Lift::Dialog => &[(20, 56, 66, 66), (8, 24, 61, 61), (1, 2, 77, 77)],
    };
    let (soft, shade) = (theme::over_light_board(), th().shade());
    let layer = |&(y, blur, strong, light): &(i8, u8, u8, u8)| {
        let color = shade.gamma_multiply_u8(if soft { light } else { strong });
        Shadow { offset: [0, y], blur, spread: 0, color }.as_shape(r, radius).into()
    };
    egui::Shape::Vec(layers.iter().map(layer).collect())
}

/// How far a panel and its contents have faded in. The panel is solid before the contents show, so nothing shines through.
pub(super) fn stages(t: f32) -> (f32, f32) {
    let s = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    (s(t / 0.4), s((t - 0.25) / 0.75))
}

/// The edge of a floating panel. A see-through one lets a white board shine through as a ring.
pub(super) fn rim(fill: Color32) -> Stroke {
    Stroke::new(1.0_f32, fill.blend(th().ink(EDGE)))
}

pub(super) fn panel(r: Rect, radius: f32, fill: Color32, kind: Lift) -> egui::Shape {
    let face = egui::epaint::RectShape::new(r, radius, fill, rim(fill), StrokeKind::Inside);
    egui::Shape::Vec(vec![lift(r, radius, kind), face.into()])
}

/// A floating panel around `body`, `t` of the way in.
pub(super) fn float<R>(ui: &mut egui::Ui, pad: egui::Margin, t: f32, body: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let (solid, inside) = stages(t);
    let mut p = ui.painter().clone();
    p.set_opacity(solid);
    let back = p.add(egui::Shape::Noop);
    let r = egui::Frame::NONE.inner_margin(pad).show(ui, |ui| {
        ui.set_opacity(inside);
        body(ui)
    });
    p.set(back, panel(r.response.rect, R_MD, th().elevated, Lift::Float));
    r
}

pub(super) fn ease(ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, on, motion::secs(secs), easing::cubic_out)
}

pub(super) fn spring(ctx: &egui::Context, id: Id, target: f32) -> f32 {
    spring_with(ctx, id, target, 520.0, 46.0)
}

fn spring_with(ctx: &egui::Context, id: Id, target: f32, stiffness: f32, damping: f32) -> f32 {
    const REST: f32 = 0.0015;
    if motion::level() == motion::Level::Off {
        ctx.data_mut(|d| d.insert_temp(id, (target, 0.0_f32)));
        return target;
    }
    let (mut x, mut v) = ctx.data(|d| d.get_temp::<(f32, f32)>(id)).unwrap_or((target, 0.0));
    if x == target && v == 0.0 {
        ctx.data_mut(|d| d.insert_temp(id, (x, v)));
        return x;
    }
    let mut left = ctx.input(|i| i.stable_dt).min(0.05);
    while left > 0.0 {
        let dt = left.min(0.004);
        v += ((target - x) * stiffness - v * damping) * dt;
        x += v * dt;
        left -= dt;
    }
    if (x - target).abs() < REST && v.abs() < REST * 20.0 {
        (x, v) = (target, 0.0);
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, (x, v)));
    x
}

pub(super) fn press(ctx: &egui::Context, id: Id, down: bool) -> f32 {
    ctx.animate_bool_with_time(id.with("press"), down, motion::secs(0.07))
}

/// Black or white, the one that reads better on `bg`. It is never below 4.5:1.
pub(super) fn on_color(bg: Color32) -> Color32 {
    let c = egui::Rgba::from(bg);
    let l = 0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b();
    if l > 0.179 { Color32::BLACK } else { Color32::WHITE }
}

pub(super) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_premultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

pub(super) fn paint_card(p: &Painter, r: Rect, radius: f32, fill: Color32) {
    p.add(panel(r, radius, fill, Lift::Float));
}

/// Selected: a lighter grey, never a tint. The icon on it carries the colour.
pub(super) fn paint_highlight(p: &Painter, r: Rect, radius: f32) {
    p.rect_filled(r, radius, th().ink(SELECT));
}

/// The chosen part of a row of tabs.
fn paint_thumb(p: &Painter, r: Rect, t: f32, moving: bool) {
    let fill = if th().light { th().elevated } else { th().button_hover };
    let mut parts = vec![egui::epaint::RectShape::filled(r, R_XS, fill).into()];
    if let egui::Shape::Vec(shadow) = lift(r, R_XS, Lift::Small) {
        parts.splice(0..0, shadow);
    }
    for part in &mut parts {
        if let egui::Shape::Rect(s) = part {
            s.fill = s.fill.gamma_multiply(t);
            // on whole pixels the slow end of a slide would go in steps
            s.round_to_pixels = moving.then_some(false);
        }
    }
    p.extend(parts);
}

/// Paints the raised part of a switch and tells how far it covers each of the `n` parts,
/// so that words and icons light up with it.
pub(super) fn slide_thumb(p: &Painter, id: Id, on: Option<usize>, n: usize, part: impl Fn(f32) -> Rect) -> Vec<f32> {
    let ctx = p.ctx();
    if motion::level() == motion::Level::Subtle {
        if let Some(on) = on {
            ctx.data_mut(|d| d.insert_temp(id, (on as f32, 0.0_f32)));
        }
        let fade = |i: usize| {
            let t = ease(ctx, id.with(i), on == Some(i), T_STATE);
            if t > 0.0 {
                paint_thumb(p, part(i as f32), t, false);
            }
            t
        };
        return (0..n).map(fade).collect();
    }
    let Some(on) = on else { return vec![0.0; n] };
    let at = spring_with(ctx, id, on as f32, 700.0, 53.0).clamp(0.0, n as f32 - 1.0);
    paint_thumb(p, part(at), 1.0, at != on as f32);
    (0..n).map(|i| (1.0 - (at - i as f32).abs()).max(0.0)).collect()
}

pub(super) fn focus_ring(p: &Painter, r: Rect, radius: f32) {
    p.rect_stroke(r, radius, Stroke::new(1.5_f32, th().accent_bright), StrokeKind::Inside);
}

struct BtnState {
    hover: f32,
    active: f32,
    press: f32,
    focus: bool,
    rest: Color32,
}

fn paint_icon_btn(p: &Painter, r: Rect, icon: Icon, size: f32, danger: bool, s: BtnState) {
    let br = r.shrink(s.press * 1.5);
    let hover = s.hover * (1.0 - s.active);
    if s.active > 0.01 {
        paint_highlight_faded(p, br, s.active);
    }
    if hover > 0.01 {
        p.rect_filled(br, R_SM, if danger { th().danger.gamma_multiply(0.18 * hover) } else { th().ink((HOVER as f32 * hover) as u8) });
    }
    let lit = lerp_color(s.rest, if danger { th().danger } else { th().text }, s.hover);
    icons::draw(p, Rect::from_center_size(r.center(), Vec2::splat(size * (1.0 - 0.1 * s.press))), icon, lerp_color(lit, th().accent_bright, s.active));
    if s.focus {
        focus_ring(p, br, R_SM);
    }
}

fn paint_highlight_faded(p: &Painter, r: Rect, t: f32) {
    p.rect_filled(r, R_SM, th().ink(SELECT).gamma_multiply(t));
}

pub(super) fn draw_icon_btn(ctx: &egui::Context, p: &Painter, id: Id, r: Rect, icon: Icon, sz: f32, active: bool, hovered: bool, rest: Color32) {
    let focus = ctx.memory(|m| m.has_focus(id));
    let state = BtnState {
        hover: ease(ctx, id.with("hov"), hovered || focus, T_HOVER),
        active: ease(ctx, id.with("act"), active, T_STATE),
        press: press(ctx, id, hovered && ctx.input(|i| i.pointer.primary_down())),
        focus,
        rest,
    };
    paint_icon_btn(p, r, icon, sz, false, state);
}

pub(super) fn ui_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    icon_sz: f32,
    btn_sz: f32,
    active: bool,
    danger: bool,
    tip: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(btn_sz, btn_sz), Sense::click());
    let ctx = ui.ctx();
    let state = BtnState {
        hover: ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER),
        active: ease(ctx, resp.id.with("act"), active, T_STATE),
        press: press(ctx, resp.id, resp.is_pointer_button_down_on()),
        focus: resp.has_focus(),
        rest: ui.visuals().override_text_color.unwrap_or(th().text_sec),
    };
    paint_icon_btn(ui.painter(), r, icon, icon_sz, danger, state);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_text(tip)
}

/// Icon buttons in a panel start where the text above them starts, not 6 px further in.
pub(super) fn icon_row<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let area = ui.available_rect_before_wrap();
    let r = Rect::from_min_max(area.min - vec2((ROW - 16.0) * 0.5, 0.0), pos2(area.right(), area.top() + ROW));
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
    row.spacing_mut().item_spacing.x = 4.0;
    let out = body(&mut row);
    ui.advance_cursor_after_rect(Rect::from_min_size(area.min, vec2(row.min_rect().right() - area.left(), ROW)));
    out
}

pub(super) fn inspector_sep(ui: &mut egui::Ui) {
    sep(ui, 17.0);
}

/// Between two groups: more air than between the fields inside them.
pub(super) fn group_sep(ui: &mut egui::Ui) {
    sep(ui, 25.0);
}

fn sep(ui: &mut egui::Ui, tall: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, th().ink(LINE)));
}

/// Wide enough for the label and the same air on both sides.
pub(super) fn btn_width(ui: &egui::Ui, label: &str) -> f32 {
    ui.painter().layout_no_wrap(label.into(), ty::body(), Color32::PLACEHOLDER).size().x + 24.0
}

pub(super) fn ui_pill_btn(ui: &mut egui::Ui, label: &str, width: f32, danger: bool, enabled: bool) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(24.0), ROW), sense);
    let ht = ease(ui.ctx(), resp.id.with("hov"), enabled && (resp.hovered() || resp.has_focus()), T_HOVER);
    let pt = press(ui.ctx(), resp.id, enabled && resp.is_pointer_button_down_on());
    let (fill, fg) = match (enabled, danger) {
        (false, _) => (Color32::TRANSPARENT, th().text_muted),
        (_, true) => (th().danger.gamma_multiply(0.12 + 0.10 * ht), th().danger),
        _ => (lerp_color(th().button, th().button_hover, ht), th().text),
    };
    let p = ui.painter();
    let br = r.shrink(pt * 1.2);
    p.rect_filled(br, R_SM, fill);
    if !enabled {
        p.rect_stroke(br, R_SM, Stroke::new(1.0_f32, th().ink(LINE)), StrokeKind::Inside);
    }
    p.text(r.center(), Align2::CENTER_CENTER, label, ty::body(), fg);
    if resp.has_focus() {
        focus_ring(p, br, R_SM);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    resp
}

/// A label, the value to type at the end of the same line, and the slider under both.
pub(super) fn slide_row(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, log: bool, unit: &str) -> egui::Response {
    slide_row_as(ui, say(label, ty::small(), th().text_sec), v, range, log, unit)
}

pub(super) fn slide_row_as(ui: &mut egui::Ui, label: egui::RichText, v: &mut f32, range: std::ops::RangeInclusive<f32>, log: bool, unit: &str) -> egui::Response {
    let w = ui.available_width();
    let typed = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (r, _) = ui.allocate_exact_size(vec2((w - 64.0).max(20.0), 24.0), Sense::hover());
            let g = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Truncate), (w - 72.0).max(12.0), egui::FontSelection::Default);
            ui.painter().galley(pos2(r.left(), r.center().y - g.size().y * 0.5), g, th().text);
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 24.0), Sense::hover());
            number(ui, r, v, range.clone(), unit)
        })
        .inner;
    typed.union(slider(ui, v, range, log, w))
}

pub(super) fn slider(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, log: bool, w: f32) -> egui::Response {
    const KNOB: f32 = 6.0;
    let (lo, hi) = (*range.start(), *range.end());
    let resp = ui
        .scope(|ui| {
            let s = ui.spacing_mut();
            (s.slider_width, s.interact_size.y) = (w, 20.0);
            let v2 = ui.visuals_mut();
            v2.selection.bg_fill = Color32::TRANSPARENT;
            let all = &mut v2.widgets;
            for state in [&mut all.inactive, &mut all.hovered, &mut all.active] {
                (state.bg_fill, state.weak_bg_fill) = (Color32::TRANSPARENT, Color32::TRANSPARENT);
                (state.bg_stroke, state.fg_stroke) = (Stroke::NONE, Stroke::NONE);
            }
            ui.add(egui::Slider::new(v, range).logarithmic(log).show_value(false))
        })
        .inner;
    let frac = if log { (*v / lo).ln() / (hi / lo).ln() } else { (*v - lo) / (hi - lo) };
    let on = resp.hovered() || resp.dragged() || resp.has_focus();
    let ht = ease(ui.ctx(), resp.id.with("hov"), on, T_HOVER);
    paint_slider(ui.painter(), resp.rect, frac, KNOB + ht, resp.has_focus());
    resp
}

pub(super) fn paint_slider(p: &Painter, r: Rect, frac: f32, knob: f32, focus: bool) {
    let y = r.center().y;
    let x = egui::lerp(r.left() + 7.0..=r.right() - 7.0, frac.clamp(0.0, 1.0));
    let rail = Rect::from_x_y_ranges(r.x_range(), y - 2.0..=y + 2.0);
    p.rect_filled(rail, 2.0, th().well);
    p.rect_filled(Rect::from_min_max(rail.min, pos2(x, rail.bottom())), 2.0, th().accent);
    let dot = Rect::from_center_size(pos2(x, y), Vec2::splat(knob * 2.0));
    p.add(lift(dot, knob, Lift::Small));
    p.circle_filled(dot.center(), knob, if th().light { th().elevated } else { th().text });
    if th().light {
        p.circle_stroke(dot.center(), knob, Stroke::new(1.0_f32, th().ink(STRONG)));
    }
    if focus {
        focus_ring(p, dot.expand(3.0), knob + 3.0);
    }
}

/// A number to drag or type. Digits end at the same place in every box, the unit hangs behind them.
pub(super) fn number(ui: &mut egui::Ui, r: Rect, v: &mut f32, range: std::ops::RangeInclusive<f32>, unit: &str) -> egui::Response {
    let p = ui.painter().clone();
    p.rect_filled(r, R_SM, th().well);
    let edge = p.add(egui::Shape::Noop);
    let g = p.layout_no_wrap(unit.into(), ty::value(), th().text_sec);
    // "12 px" but "12%"
    let gap = if unit.starts_with(char::is_alphabetic) { 4.0 } else { 0.0 };
    let slot = 8.0 + g.size().x + gap;
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center).with_main_align(egui::Align::Max)));
    let s = inner.spacing_mut();
    (s.button_padding, s.interact_size) = (vec2(0.0, 0.0), vec2(r.width() - slot, r.height()));
    let w = &mut inner.visuals_mut().widgets;
    for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        (state.weak_bg_fill, state.bg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
    }
    inner.visuals_mut().selection.stroke = Stroke::new(0.0_f32, th().text);
    inner.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
    let resp = inner.add(egui::DragValue::new(v).range(range).clamp_existing_to_range(false).speed(1.0).max_decimals(0));
    if !unit.is_empty() {
        p.galley(pos2(r.right() - slot + gap, r.center().y - g.size().y * 0.5), g, th().text_sec);
    }
    let on = resp.hovered() || resp.dragged();
    let stroke = if resp.has_focus() { Stroke::new(1.5_f32, th().accent_bright) } else { Stroke::new(1.0_f32, th().ink(if on { STRONG } else { LINE })) };
    p.set(edge, egui::epaint::RectShape::stroke(r, R_SM, stroke, StrokeKind::Inside));
    resp
}

pub(super) fn segmented_control<'a>(
    ui: &mut egui::Ui,
    id: Id,
    options: &[(&'a str, &'a str)],
    current: &str,
) -> Option<&'a str> {
    let w = ui.available_width().max(60.0);
    let (track, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover());
    let pad = 2.0;
    let p = ui.painter().clone();
    let room = track.width() - pad * 2.0;
    let n = options.len().max(1) as f32;
    let texts: Vec<f32> = options.iter().map(|o| p.layout_no_wrap(o.1.into(), ty::body(), th().text).size().x).collect();
    // give long labels more room when its cramped
    let tight = texts.iter().any(|t| *t + 12.0 > room / n);
    let spare = (room - texts.iter().sum::<f32>()) / n;
    let edge = |i: usize| track.left() + pad + if tight { texts[..i].iter().sum::<f32>() + spare * i as f32 } else { room / n * i as f32 };
    let seg = |i: f32| {
        let k = (i as usize).min(options.len().saturating_sub(1));
        let whole = |k: usize| Rect::from_x_y_ranges(edge(k)..=edge(k + 1), track.top() + pad..=track.bottom() - pad);
        let (a, b) = (whole(k), whole((k + 1).min(options.len() - 1)));
        a.lerp_towards(&b, (i - k as f32).clamp(0.0, 1.0))
    };
    p.rect_filled(track, R_SM, th().well);
    let cover = slide_thumb(&p, id.with("slide"), options.iter().position(|o| o.0 == current), options.len(), seg);
    let mut picked = None;
    for (i, (val, lbl)) in options.iter().enumerate() {
        let seg_id = id.with(i);
        let r = seg(i as f32);
        let resp = ui.interact(r, seg_id, Sense::click());
        let active = *val == current;
        let ht = ease(ui.ctx(), seg_id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
        p.text(r.center(), Align2::CENTER_CENTER, *lbl, ty::body(), lerp_color(th().dim(ht), th().text, cover[i]));
        if resp.has_focus() {
            focus_ring(&p, r, R_XS);
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, active, *lbl));
        if resp.clicked() && !active {
            picked = Some(*val);
        }
    }
    picked
}

pub(super) fn ctx_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, ROW), Sense::hover());
    ui.painter().vline(r.center().x, r.center().y - 8.0..=r.center().y + 8.0, Stroke::new(1.0_f32, th().ink(EDGE)));
}

pub(super) fn menu_header(ui: &mut egui::Ui, label: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(pos2(r.left() + 10.0, r.center().y + 1.0), Align2::LEFT_CENTER, label, ty::small(), th().text_sec);
}

pub(super) fn menu_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, th().ink(LINE)));
}

fn paint_check(p: &Painter, c: Pos2, col: Color32) {
    let pts = vec![c + vec2(-4.5, 0.0), c + vec2(-1.5, 3.0), c + vec2(4.5, -3.5)];
    p.add(egui::Shape::line(pts, Stroke::new(1.5_f32, col)));
}

pub(super) fn menu_row(
    ui: &mut egui::Ui,
    width: f32,
    icon: Option<Icon>,
    label: &str,
    right_text: Option<&str>,
    active: bool,
    danger: bool,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let pt = press(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
    let p = ui.painter();
    let br = r.shrink(pt);
    p.rect_filled(br, R_SM, if danger { th().danger.gamma_multiply(0.16 * ht) } else { th().ink((HOVER as f32 * ht) as u8) });

    let mark = pos2(r.left() + 16.0, r.center().y);
    if let Some(ic) = icon {
        let col = if active { th().accent_bright } else { lerp_color(th().text_sec, if danger { th().danger } else { th().text }, ht) };
        icons::draw(p, Rect::from_center_size(mark, Vec2::splat(16.0)), ic, col);
    } else if active {
        paint_check(p, mark, th().accent_bright);
    }

    let mut right = r.right() - 10.0;
    if let Some(rt) = right_text {
        let g = p.layout_no_wrap(rt.to_string(), ty::small(), Color32::PLACEHOLDER);
        right -= g.size().x;
        let (rest, up) = ui.visuals().override_text_color.map_or((th().text_muted, th().text_sec), |c| (c, c));
        p.galley(pos2(right, r.center().y - g.size().y * 0.5), g, lerp_color(rest, up, ht));
        right -= 12.0;
    }
    let tx = r.left() + 32.0;
    paint_text_truncated(p, pos2(tx, r.center().y), Align2::LEFT_CENTER, label, ty::body(), th().text, (right - tx).max(0.0));
    if resp.has_focus() {
        focus_ring(p, br, R_SM);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    resp
}

pub(super) fn keycaps(p: &Painter, right: Pos2, keys: &str, alpha: f32) -> f32 {
    let mut x = right.x;
    for (g, w, plain) in key_parts(p, keys).into_iter().rev() {
        let r = Rect::from_center_size(pos2(x - w * 0.5, right.y), vec2(w, 18.0));
        if !plain {
            p.rect_filled(r, R_XS, th().button.gamma_multiply(alpha));
            p.rect_stroke(r, R_XS, Stroke::new(1.0_f32, th().ink(LINE).gamma_multiply(alpha)), StrokeKind::Inside);
        }
        p.galley(r.center() - g.size() * 0.5, g, th().text_sec.gamma_multiply(alpha));
        x -= w + 3.0;
    }
    right.x - x - 3.0
}

pub(super) fn keycaps_width(p: &Painter, keys: &str) -> f32 {
    key_parts(p, keys).iter().map(|k| k.1 + 3.0).sum::<f32>() - 3.0
}

fn key_parts(p: &Painter, keys: &str) -> Vec<(Arc<egui::Galley>, f32, bool)> {
    let mut parts: Vec<&str> = keys.split('+').filter(|s| !s.is_empty()).collect();
    if keys.ends_with('+') {
        parts.push("+");
    }
    parts
        .into_iter()
        .map(|s| {
            let plain = matches!(s, "drag" | "wheel" | "Arrow keys" | "Click" | "Middle drag" | "Double-click" | "Right-click");
            let g = p.layout_no_wrap(s.into(), if plain { ty::small() } else { ty::key() }, Color32::PLACEHOLDER);
            let w = if plain { g.size().x + 4.0 } else { (g.size().x + 10.0).max(18.0).round() };
            (g, w, plain)
        })
        .collect()
}

pub(super) fn paint_search(p: &Painter, r: Rect, col: Color32) {
    crate::icons::draw(p, r, Icon::Search, col);
}

pub(super) fn dot_btn(ui: &mut egui::Ui, col: Color32, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, ROW), Sense::click());
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let at = ease(ui.ctx(), resp.id.with("act"), on, T_STATE);
    let p = ui.painter();
    p.circle_filled(r.center(), 7.0 + ht - at, col);
    // a yellow on a light panel and a black on a dark one still have an edge
    p.circle_stroke(r.center(), 7.0 + ht - at, Stroke::new(1.0_f32, th().text_muted));
    p.circle_stroke(r.center(), 10.0, Stroke::new(1.75_f32, th().accent_bright.gamma_multiply(at)));
    if resp.has_focus() {
        focus_ring(p, r, R_SM);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Title at the left edge, the cross at the right one. True when the cross is clicked.
pub(super) fn overlay_title(ui: &mut egui::Ui, title: &str, about: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if about.is_empty() { 28.0 } else { 46.0 }), Sense::hover());
    let p = ui.painter();
    p.text(pos2(r.left(), r.top() + 14.0), Align2::LEFT_CENTER, title, ty::head(), th().text);
    paint_text_truncated(p, pos2(r.left(), r.top() + 37.0), Align2::LEFT_CENTER, about, ty::small(), th().text_sec, r.width() - 40.0);
    let x = Rect::from_min_size(pos2(r.right() - 21.0, r.top()), Vec2::splat(ROW));
    let mut b = ui.new_child(egui::UiBuilder::new().max_rect(x));
    let hit = ui_icon_btn(&mut b, Icon::X, 14.0, ROW, false, false, "Close (Esc)").clicked();
    ui.add_space(12.0);
    hit
}

pub(super) fn text_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let w = btn_width(ui, label);
    ui_pill_btn(ui, label, w, false, true)
}

/// Scrolls up and down. The bar is in the margin of the panel, so the contents have the same width with it and without it.
pub(super) fn scroll_area<R>(ui: &mut egui::Ui, id: &str, max_h: f32, fill: Color32, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    const GUTTER: f32 = 8.0;
    let area = ui.available_rect_before_wrap();
    let w = area.width();
    let wide = Rect::from_min_max(area.min, pos2(area.right() + GUTTER, area.top() + max_h));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(wide).id_salt(id));
    let out = egui::ScrollArea::vertical().id_salt(id).max_height(max_h).auto_shrink([false, true]).show(&mut inner, |ui| {
        ui.set_max_width(w);
        body(ui)
    });
    let shown = Rect::from_min_size(area.min, vec2(w, out.inner_rect.height().min(out.content_size.y)));
    scroll_fades(&inner, shown, out.state.offset.y, out.content_size.y, fill);
    ui.advance_cursor_after_rect(shown);
    out.inner
}

/// The end of a list that goes on: it fades into the panel instead of cutting a row in half.
fn scroll_fades(ui: &egui::Ui, shown: Rect, offset: f32, all: f32, fill: Color32) {
    const H: f32 = 24.0;
    const STEPS: usize = 6;
    // the clip leaves 3 px for focus rings
    let r = shown.expand(4.0);
    for (left, at, dir) in [(offset, r.top(), 1.0), (all - shown.height() - offset, r.bottom(), -1.0)] {
        let k = (left / H).clamp(0.0, 1.0);
        if k <= 0.01 {
            continue;
        }
        let mut m = Mesh::default();
        for i in 0..=STEPS {
            let x = 1.0 - i as f32 / STEPS as f32;
            let c = fill.gamma_multiply(x * x * (3.0 - 2.0 * x) * k);
            let y = at + dir * H * i as f32 / STEPS as f32;
            m.colored_vertex(pos2(r.left(), y), c);
            m.colored_vertex(pos2(r.right(), y), c);
            if i > 0 {
                let n = i as u32 * 2;
                m.add_triangle(n - 2, n - 1, n);
                m.add_triangle(n - 1, n, n + 1);
            }
        }
        ui.painter().add(egui::Shape::mesh(m));
    }
}

pub(super) fn paint_text_truncated(
    p: &Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
) {
    if max_width < 8.0 || text.is_empty() {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font_id, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    let g = p.layout_job(job);
    let r = align.anchor_size(pos, g.size());
    p.galley(r.min, g, color);
}

