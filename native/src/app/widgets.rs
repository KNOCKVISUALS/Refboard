//! Shared widgets, menu building blocks, and the motion / radius / shadow vocabulary behind them.

use super::*;
use eframe::egui::emath::easing;
use eframe::egui::epaint::Shadow;

/* ---------------- vocabulary ---------------- */

/// Seconds for eased transitions.
pub(super) const T_HOVER: f32 = 0.12;
pub(super) const T_STATE: f32 = 0.18;

/// Corner radii: buttons and rows, cards and menus, floating bars and dialogs.
pub(super) const R_SM: f32 = 7.0;
pub(super) const R_MD: f32 = 10.0;
pub(super) const R_LG: f32 = 14.0;

fn shadow(y: i8, blur: u8, alpha: u8) -> Shadow {
    // Black shadows look dirty on pale surfaces, so light themes get about half.
    let a = if th().light { alpha / 2 } else { alpha };
    Shadow { offset: [0, y], blur, spread: 0, color: Color32::from_black_alpha(a) }
}

/// Small raised parts: thumbs, sliding highlights.
pub(super) fn shadow_sm() -> Shadow {
    shadow(1, 5, 70)
}

/// Floating chrome: rail, HUDs, menus, dialogs.
pub(super) fn shadow_lg() -> Shadow {
    shadow(8, 26, 115)
}

/// Eased 0..1 that follows `on`.
pub(super) fn ease(ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, on, motion::secs(secs), easing::cubic_out)
}

/// Spring towards `target` without swinging past it. Starts at rest on the target the first time
/// it is used, and stops asking for repaints once it has settled.
pub(super) fn spring(ctx: &egui::Context, id: Id, target: f32) -> f32 {
    const STIFFNESS: f32 = 520.0;
    const DAMPING: f32 = 46.0;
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
        v += ((target - x) * STIFFNESS - v * DAMPING) * dt;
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

/// 0..1 while the pointer is held on something.
fn press(ctx: &egui::Context, id: Id, down: bool) -> f32 {
    ctx.animate_bool_with_time(id.with("press"), down, motion::secs(0.07))
}

/// Black or white, whichever reads better on `bg`.
pub(super) fn on_color(bg: Color32) -> Color32 {
    let l = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if l > 165.0 { Color32::from_rgb(0x14, 0x14, 0x18) } else { Color32::WHITE }
}

pub(super) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_premultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

/// Rounded floating surface with shadow and hairline.
pub(super) fn paint_card(p: &Painter, r: Rect, radius: f32, fill: Color32) {
    p.add(shadow_lg().as_shape(r, radius));
    p.rect_filled(r, radius, fill);
    p.rect_stroke(r, radius, Stroke::new(1.0_f32, th().ink(26)), StrokeKind::Inside);
}

/// Raised chip that marks the current choice in a row or column of options.
pub(super) fn paint_highlight(p: &Painter, r: Rect, radius: f32) {
    p.add(shadow_sm().as_shape(r, radius));
    p.rect_filled(r, radius, lerp_color(th().elevated, th().accent, 0.30));
    p.rect_stroke(r, radius, Stroke::new(1.0_f32, th().accent.gamma_multiply(0.6)), StrokeKind::Inside);
}

/* ---------------- buttons ---------------- */

pub(super) fn draw_icon_btn(
    ctx: &egui::Context,
    p: &Painter,
    id: Id,
    r: Rect,
    icon: Icon,
    sz: f32,
    active: bool,
    hovered: bool,
    accent_hover: bool,
) {
    let ht = ease(ctx, id.with("hov"), hovered, T_HOVER);
    let at = ease(ctx, id.with("act"), active, T_STATE);
    let pt = press(ctx, id, hovered && ctx.input(|i| i.pointer.primary_down()));
    let br = r.shrink(pt * 1.5);
    let rad = R_SM.min(br.height() * 0.5);

    if at > 0.01 {
        p.rect_filled(br, rad, th().accent.gamma_multiply(0.24 * at));
        p.rect_stroke(br, rad, Stroke::new(1.0_f32, th().accent.gamma_multiply(0.45 * at)), StrokeKind::Inside);
    }
    if ht > 0.01 && at < 0.99 {
        let h = ht * (1.0 - at);
        let bg = if accent_hover { th().accent.gamma_multiply(h) } else { th().ink((h * 20.0) as u8) };
        p.rect_filled(br, rad, bg);
    }
    let hov_col = if accent_hover { on_color(th().accent) } else { th().text };
    let col = lerp_color(lerp_color(th().ink(190), hov_col, ht), th().accent_bright, at);
    let s = sz * (1.0 + 0.06 * ht - 0.12 * pt);
    icons::draw(p, Rect::from_center_size(r.center(), vec2(s, s)), icon, col);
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
    let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let at = ease(ctx, resp.id.with("act"), active, T_STATE);
    let pt = press(ctx, resp.id, resp.is_pointer_button_down_on());
    let p = ui.painter();
    let br = r.shrink(pt * 1.5);
    if at > 0.01 {
        p.rect_filled(br, R_SM, th().accent.gamma_multiply(0.24 * at));
        p.rect_stroke(br, R_SM, Stroke::new(1.0_f32, th().accent.gamma_multiply(0.55 * at)), StrokeKind::Inside);
    }
    if ht > 0.01 && at < 0.99 {
        let ha = ht * (1.0 - at);
        let bg = if danger { th().danger.gamma_multiply(0.22 * ha) } else { th().ink((22.0 * ha) as u8) };
        p.rect_filled(br, R_SM, bg);
    }
    let hov_col = if danger { th().danger } else { th().text };
    let col = lerp_color(lerp_color(th().text_sec, hov_col, ht), th().accent_bright, at);
    let s = icon_sz * (1.0 + 0.08 * ht - 0.14 * pt);
    icons::draw(p, Rect::from_center_size(r.center(), vec2(s, s)), icon, col);
    if resp.has_focus() {
        focus_ring(p, br, R_SM);
    }
    resp.on_hover_text(tip)
}

pub(super) fn inspector_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 13.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)],
        Stroke::new(1.0_f32, th().ink(18)),
    );
}

pub(super) fn ui_pill_btn(ui: &mut egui::Ui, label: &str, width: f32, danger: bool, enabled: bool) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(24.0), 27.0), sense);
    let ht = ease(ui.ctx(), resp.id.with("hov"), enabled && (resp.hovered() || resp.has_focus()), T_HOVER);
    let pt = press(ui.ctx(), resp.id, enabled && resp.is_pointer_button_down_on());
    let (fill, border, fg) = if !enabled {
        (th().button.gamma_multiply(0.5), th().ink(10), th().text_muted.gamma_multiply(0.7))
    } else if danger {
        (
            th().danger.gamma_multiply(0.10 + 0.14 * ht),
            th().danger.gamma_multiply(0.25 + 0.30 * ht),
            th().danger,
        )
    } else {
        (
            lerp_color(th().button, th().button_hover, ht),
            th().ink((16.0 + ht * 20.0) as u8),
            lerp_color(th().text.gamma_multiply(0.9), th().text, ht),
        )
    };
    let p = ui.painter();
    let br = r.shrink(pt * 1.2);
    p.rect_filled(br, R_SM, fill);
    p.rect_stroke(br, R_SM, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(11.5), fg);
    if resp.has_focus() {
        focus_ring(p, br, R_SM);
    }
    resp
}

/// Outline of the control the keyboard is on.
pub(super) fn focus_ring(p: &Painter, r: Rect, radius: f32) {
    p.rect_stroke(r, radius, Stroke::new(1.5_f32, th().accent_bright), StrokeKind::Inside);
}

pub(super) fn segmented_control<'a>(
    ui: &mut egui::Ui,
    id: Id,
    options: &[(&'a str, &'a str)],
    current: &str,
) -> Option<&'a str> {
    let w = ui.available_width().max(60.0);
    let (track, _) = ui.allocate_exact_size(vec2(w, 28.0), Sense::hover());
    let pad = 3.0;
    let seg_w = (track.width() - pad * 2.0) / options.len().max(1) as f32;
    let seg = |i: f32| {
        Rect::from_min_size(
            pos2(track.left() + pad + i * seg_w, track.top() + pad),
            vec2(seg_w, track.height() - pad * 2.0),
        )
    };
    let p = ui.painter().clone();
    p.rect_filled(track, R_SM + 1.0, th().well);
    p.rect_stroke(track, R_SM + 1.0, Stroke::new(1.0_f32, th().ink(14)), StrokeKind::Inside);
    if let Some(cur) = options.iter().position(|o| o.0 == current) {
        let at = spring(ui.ctx(), id.with("slide"), cur as f32);
        paint_highlight(&p, seg(at.clamp(-0.02, options.len() as f32 - 0.98)), R_SM - 1.5);
    }
    let mut picked = None;
    for (i, (val, lbl)) in options.iter().enumerate() {
        let seg_id = id.with(i);
        let resp = ui.interact(seg(i as f32), seg_id, Sense::click());
        let active = *val == current;
        let at = ease(ui.ctx(), seg_id.with("act"), active, T_STATE);
        let ht = ease(ui.ctx(), seg_id.with("hov"), resp.hovered(), T_HOVER);
        let fg = lerp_color(lerp_color(th().text_sec, th().text, ht * 0.7), th().text, at);
        p.text(seg(i as f32).center(), Align2::CENTER_CENTER, *lbl, FontId::proportional(11.0), fg);
        if resp.clicked() && !active {
            picked = Some(*val);
        }
    }
    picked
}

pub(super) fn ctx_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 16.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(r.center().x, r.top() + 1.0), pos2(r.center().x, r.bottom() - 1.0)],
        Stroke::new(1.0_f32, th().ink(28)),
    );
}

/* ---------------- menus ---------------- */

pub(super) fn menu_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(th().elevated)
        .stroke(Stroke::new(1.0_f32, th().ink(26)))
        .corner_radius(CornerRadius::same((R_SM + 5.0) as u8))
        .inner_margin(egui::Margin::same(5))
        .shadow(shadow_lg())
}

pub(super) fn menu_header(ui: &mut egui::Ui, label: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(
        pos2(r.left() + 10.0, r.center().y + 1.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        th().text_sec,
    );
}

pub(super) fn menu_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(r.left() + 6.0, r.center().y), pos2(r.right() - 6.0, r.center().y)],
        Stroke::new(1.0_f32, th().ink(18)),
    );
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
    let (r, resp) = ui.allocate_exact_size(vec2(width, 27.0), Sense::click());
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let pt = press(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
    let p = ui.painter();
    if active {
        p.rect_filled(r, R_SM, th().accent.gamma_multiply(0.18));
    }
    if ht > 0.01 {
        // The fill grows out to the edges as it fades in.
        let hr = r.shrink2(vec2((1.0 - ht) * 6.0 + pt * 2.0, (1.0 - ht) * 2.0 + pt));
        let bg = if danger { th().danger.gamma_multiply(0.18 * ht) } else { th().ink((20.0 * ht) as u8) };
        p.rect_filled(hr, R_SM, bg);
    }

    let nudge = ht * 2.0;
    let icon_c = pos2(r.left() + 16.0 + nudge * 0.5, r.center().y);
    if let Some(ic) = icon {
        let col = if danger {
            th().danger
        } else if active {
            th().accent_bright
        } else {
            lerp_color(th().text_sec, th().text, ht)
        };
        let s = 13.0 * (1.0 + 0.08 * ht);
        icons::draw(p, Rect::from_center_size(icon_c, vec2(s, s)), ic, col);
    } else if active {
        p.circle_filled(icon_c, 2.5, th().accent_bright);
    }

    let right_w = match right_text {
        Some(rt) => {
            let col = if active { th().accent_bright } else { th().text_sec };
            let g = p.layout_no_wrap(rt.to_string(), FontId::proportional(10.5), col);
            let w = g.size().x;
            p.galley(pos2(r.right() - 8.0 - w, r.center().y - g.size().y * 0.5), g, col);
            w + 14.0
        }
        None => 8.0,
    };
    let fg = if danger { th().danger } else { lerp_color(th().text.gamma_multiply(0.88), th().text, ht.max(active as u8 as f32)) };
    let tx = r.left() + 29.0 + nudge;
    paint_text_truncated(
        p,
        pos2(tx, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        fg,
        (r.right() - right_w - tx).max(0.0),
    );
    resp
}

/// Shortcut drawn as key caps, right-aligned at `right`. Returns its width.
pub(super) fn keycaps(p: &Painter, right: Pos2, keys: &str, alpha: f32) -> f32 {
    let mut x = right.x;
    for (g, w, plain) in key_parts(p, keys).into_iter().rev() {
        let r = Rect::from_center_size(pos2(x - w * 0.5, right.y), vec2(w, 18.0));
        if !plain {
            p.rect_filled(r.translate(vec2(0.0, 1.0)), 4.5, th().ink((46.0 * alpha) as u8));
            p.rect_filled(r, 4.5, lerp_color(th().button, th().button_hover, 0.6).gamma_multiply(alpha));
            p.rect_stroke(r, 4.5, Stroke::new(1.0_f32, th().ink((34.0 * alpha) as u8)), StrokeKind::Inside);
        }
        let col = th().text.gamma_multiply(0.86 * alpha);
        p.galley(r.center() - g.size() * 0.5, g, col);
        x -= w + 3.0;
    }
    right.x - x - 3.0
}

pub(super) fn keycaps_width(p: &Painter, keys: &str) -> f32 {
    key_parts(p, keys).iter().map(|k| k.1 + 3.0).sum::<f32>() - 3.0
}

/// Text, width, and whether it is a word rather than a key.
fn key_parts(p: &Painter, keys: &str) -> Vec<(Arc<egui::Galley>, f32, bool)> {
    let mut parts: Vec<&str> = keys.split('+').filter(|s| !s.is_empty()).collect();
    if keys.ends_with('+') {
        parts.push("+");
    }
    parts
        .into_iter()
        .map(|s| {
            let g = p.layout_no_wrap(s.into(), FontId::proportional(10.5), Color32::PLACEHOLDER);
            let plain = matches!(s, "drag" | "wheel" | "Arrow keys" | "Click" | "Middle drag" | "Double-click" | "Right-click");
            let w = if plain { g.size().x + 4.0 } else { (g.size().x + 11.0).max(19.0) };
            (g, w, plain)
        })
        .collect()
}

/// Magnifying glass.
pub(super) fn paint_search(p: &Painter, r: Rect, col: Color32) {
    crate::icons::draw(p, r, Icon::Search, col);
}

/// Round colour choice, ringed when current.
pub(super) fn dot_btn(ui: &mut egui::Ui, col: Color32, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let at = ease(ui.ctx(), resp.id.with("act"), on, T_STATE);
    let p = ui.painter();
    p.circle_filled(r.center(), 7.0 + ht - at, col);
    p.circle_stroke(r.center(), 10.0, Stroke::new(1.75_f32, th().accent_bright.gamma_multiply(at)));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Heading of a large overlay, with a line below it. Returns true when its close button was used.
pub(super) fn overlay_title(ui: &mut egui::Ui, title: &str, about: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let p = ui.painter();
    p.text(pos2(r.left(), r.top() + 9.0), Align2::LEFT_CENTER, title, FontId::proportional(17.0), th().text);
    paint_text_truncated(p, pos2(r.left(), r.top() + 29.0), Align2::LEFT_CENTER, about, FontId::proportional(11.5), th().text_sec, r.width() - 40.0);
    let x = Rect::from_min_size(pos2(r.right() - 26.0, r.top() - 3.0), Vec2::splat(26.0));
    let mut b = ui.new_child(egui::UiBuilder::new().max_rect(x));
    let hit = ui_icon_btn(&mut b, Icon::X, 13.0, 26.0, false, false, "Close (Esc)").clicked();
    ui.add_space(12.0);
    hit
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

