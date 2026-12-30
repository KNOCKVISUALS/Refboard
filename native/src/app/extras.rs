use super::overlays::{dialog_btn, Look};
use super::*;
use crate::screen_pick;

use crate::crop::{self, Frame, Grip, Region, FULL};
use crate::gl_gray::value_of;
use crate::refb;
use crate::storage::TexJob;

use crate::tray::HotKey;
use crate::win32::ReleaseHotkey;

pub(super) struct CropMode {
    pub item_id: String,
    base: BoardItem,
    frame: Frame,
    start: Region,
    pub shown: Region,
    drag: Option<(Grip, Pos2, Region)>,
}

#[derive(Default)]
pub(super) struct Eyedropper {
    pixels: Vec<(String, Option<image::RgbImage>)>,
    loading: Option<String>,
    target: Option<EyeTarget>,
}

struct EyeTarget {
    asset_id: String,
    item_id: String,
    uv: Pos2,
    flip: (bool, bool),
}

pub(super) struct ClickThrough {
    hotkey: Option<ReleaseHotkey>,
    exit_keys: String,
}

pub(super) fn item_rect(i: &BoardItem) -> Rect {
    Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h))
}

pub(super) fn rotated_size(i: &BoardItem) -> Vec2 {
    let (s, c) = i.rotation.to_radians().sin_cos();
    vec2(i.w * c.abs() + i.h * s.abs(), i.w * s.abs() + i.h * c.abs())
}

impl RefboardApp {
    pub(super) fn src_size(&self, item: &BoardItem) -> Vec2 {
        let aid = item.asset_id.as_deref().unwrap_or("");
        let tex = self.tex(aid).map(|t| t.size_vec2());
        let meta = self.asset_by_id(aid).map(|a| vec2(a.width.max(1) as f32, a.height.max(1) as f32));
        match (meta, tex) {
            (Some(m), Some(t)) if ((m.x / m.y) / (t.x / t.y.max(1.0)) - 1.0).abs() > 0.08 => t,
            (Some(m), _) => m,
            (None, Some(t)) => t,
            _ => vec2(1.0, 1.0),
        }
    }

    pub(super) fn paint_quad(
        &self,
        p: &Painter,
        view: Rect,
        tex: egui::TextureId,
        pts: [Pos2; 4],
        uvs: [Pos2; 4],
        alpha: f32,
        gray: bool,
    ) {
        if let (true, Some(g)) = (gray, &self.gray) {
            g.quad(p, view, tex, pts, uvs, alpha * p.opacity());
            return;
        }
        let color = Color32::WHITE.gamma_multiply(alpha);
        let mut mesh = Mesh::with_texture(tex);
        mesh.vertices = (0..4).map(|i| Vertex { pos: pts[i], uv: uvs[i], color }).collect();
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        p.add(egui::Shape::mesh(mesh));
    }

    pub(super) fn paint_board_image(&self, p: &Painter, item: &BoardItem, tex: egui::TextureId, rect: Rect) {
        let uvs = crop::corner_uvs(crop::visible_region(item, self.src_size(item)), item.flip_h, item.flip_v);
        let gray = item.grayscale && !self.board_all_gray();
        let rad = item.rotation.to_radians();
        let Some(radius) = self.corner(item).filter(|r| *r > 0.0) else {
            self.paint_quad(p, self.canvas_rect, tex, rotated_rect_corners(rect, rad), uvs, 1.0, gray);
            return;
        };
        let soft = 1.0 / p.ctx().pixels_per_point();
        let mesh = rounding::picture(tex, rect, radius, rad, uvs, Color32::WHITE, soft);
        match self.gray.filter(|_| gray) {
            Some(g) => g.mesh(p, self.canvas_rect, mesh, p.opacity()),
            None => {
                p.add(mesh);
            }
        }
    }

    pub(super) fn paint_focus_image(&self, p: &Painter, view: Rect, rect: Rect, item: &BoardItem, alpha: f32) -> Rect {
        let aid = item.asset_id.as_deref().unwrap_or("");
        let src = self.src_size(item);
        let region = crop::visible_region(item, src);
        let sz = vec2(src.x * (region[2] - region[0]), src.y * (region[3] - region[1]));
        let k = (rect.width() / sz.x.max(1e-3)).min(rect.height() / sz.y.max(1e-3));
        let dst = Rect::from_center_size(rect.center(), sz * k);
        let Some(tex) = self.full_textures.get(aid).or_else(|| self.tex(aid)) else {
            p.rect_filled(dst, 0.0, th().button.gamma_multiply(0.6 * alpha));
            let missing = self.failed_tex.get(aid) == Some(&0);
            // a word that flashes past says less than none
            if missing || self.overlay_age(p.ctx()) > 0.4 {
                let what = if missing { "The image file is missing" } else { "Loading…" };
                p.text(dst.center(), Align2::CENTER_CENTER, what, ty::body(), th().text_sec.gamma_multiply(alpha));
            }
            return dst;
        };
        let uvs = crop::corner_uvs(region, item.flip_h, item.flip_v);
        let gray = item.grayscale || self.active_board().grayscale;
        self.paint_quad(p, view, tex.id(), rotated_rect_corners(dst, 0.0), uvs, alpha, gray);
        dst
    }

    fn selected_images(&self, unlocked_only: bool) -> Vec<String> {
        self.active_board()
            .items
            .iter()
            .filter(|i| i.r#type == "image" && self.selected.contains(&i.id) && !(unlocked_only && i.locked))
            .map(|i| i.id.clone())
            .collect()
    }

    pub(super) fn flip_selected(&mut self, horizontal: bool) {
        let ids = self.selected_images(true);
        if ids.is_empty() {
            self.show_toast("Select an unlocked image to flip", false);
            return;
        }
        self.push_undo();
        for it in &mut self.active_board_mut().items {
            if ids.contains(&it.id) {
                if horizontal { it.flip_h = !it.flip_h } else { it.flip_v = !it.flip_v }
                it.rotation = normalize_angle(-it.rotation);
            }
        }
        self.schedule_save();
        self.show_flip(&ids, horizontal);
    }

    pub(super) fn toggle_gray_selected(&mut self) {
        let ids = self.selected_images(false);
        if ids.is_empty() {
            self.toggle_board_gray();
            return;
        }
        if !self.gray_ready() {
            return;
        }
        self.push_undo();
        let on = !self.active_board().items.iter().filter(|i| ids.contains(&i.id)).all(|i| i.grayscale);
        for it in &mut self.active_board_mut().items {
            if ids.contains(&it.id) {
                it.grayscale = on;
            }
        }
        self.schedule_save();
        self.show_gray(&ids, on);
    }

    pub(super) fn toggle_board_gray(&mut self) {
        if !self.gray_ready() {
            return;
        }
        let b = self.active_board_mut();
        b.grayscale = !b.grayscale;
        let on = b.grayscale;
        self.schedule_save();
        self.show_board_gray(on);
        self.show_toast(if on { "Value check on (Shift+G)" } else { "Value check off" }, false);
    }

    fn gray_ready(&mut self) -> bool {
        if self.gray.is_none() && !cfg!(test) {
            self.show_toast("Grayscale is not available. Update your graphics driver, then restart Refboard.", true);
            return false;
        }
        true
    }

    pub(super) fn start_crop(&mut self, item_id: &str) {
        let Some(it) = self.active_board().items.iter().find(|i| i.id == item_id && i.r#type == "image").cloned() else {
            return;
        };
        if it.locked {
            self.show_toast("Unlock the image to crop it", false);
            return;
        }
        self.stop_eyedropper();
        self.popup = None;
        self.editing_id = None;
        self.selected = vec![it.id.clone()];
        let (frame, shown) = Frame::of(&it, self.src_size(&it));
        self.crop = Some(CropMode { item_id: it.id.clone(), base: it, frame, start: shown, shown, drag: None });
    }

    pub(super) fn start_crop_selected(&mut self) {
        match self.selected_images(false).as_slice() {
            [one] => {
                let one = one.clone();
                self.start_crop(&one);
            }
            _ => self.show_toast("Select one image to crop", false),
        }
    }

    pub(super) fn commit_crop(&mut self) {
        let Some(c) = self.crop.take() else { return };
        if c.shown.iter().zip(c.start).all(|(a, b)| (a - b).abs() < 1e-5) {
            return;
        }
        self.push_undo();
        if let Some(it) = self.active_board_mut().items.iter_mut().find(|i| i.id == c.item_id) {
            c.frame.apply(it, c.shown);
            self.schedule_save();
        }
    }

    pub(super) fn reset_crop(&mut self, item_id: &str) {
        let Some(mut it) = self.active_board().items.iter().find(|i| i.id == item_id).cloned() else { return };
        if !crop::is_cropped(&it) || it.locked {
            return;
        }
        let (frame, _) = Frame::of(&it, self.src_size(&it));
        self.push_undo();
        frame.apply(&mut it, FULL);
        if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| i.id == item_id) {
            *slot = it;
        }
        self.schedule_save();
    }

    pub(super) fn validate_crop(&mut self) {
        let Some(c) = &self.crop else { return };
        let Some(it) = self.active_board().items.iter().find(|i| i.id == c.item_id) else {
            self.crop = None;
            return;
        };
        let key = |i: &BoardItem| (i.x, i.y, i.w, i.h, i.rotation, i.crop, i.flip_h, i.flip_v, i.fit.clone());
        if it.locked || self.selected != [c.item_id.clone()] {
            self.crop = None;
        } else if key(it) != key(&c.base) {
            let id = c.item_id.clone();
            self.start_crop(&id);
        }
    }

    fn crop_grip_at(&self, c: &CropMode, pos: Pos2) -> Option<Grip> {
        let uv = c.frame.to_uv(self.screen_to_world(pos));
        let px = c.frame.size * self.vp.zoom;
        let [l, t, r, b] = c.shown;
        let (dl, dr) = ((uv.x - l) * px.x, (uv.x - r) * px.x);
        let (dt, db) = ((uv.y - t) * px.y, (uv.y - b) * px.y);
        const TOL: f32 = 11.0;
        if dl < -TOL || dr > TOL || dt < -TOL || db > TOL {
            return None;
        }
        let axis = |lo: f32, hi: f32| -> i8 {
            if lo.abs() <= TOL && lo.abs() <= hi.abs() { -1 } else if hi.abs() <= TOL { 1 } else { 0 }
        };
        Some(Grip { x: axis(dl, dr), y: axis(dt, db) })
    }

    fn crop_input(&mut self, ctx: &egui::Context, in_canvas: bool, panning: bool) {
        let (pos, pressed, down, shift) = ctx.input(|i| {
            (i.pointer.hover_pos(), i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers.shift)
        });
        let Some(pos) = pos else { return };
        let Some(c) = &self.crop else { return };
        let grip = c.drag.map(|d| d.0).or_else(|| if in_canvas { self.crop_grip_at(c, pos) } else { None });
        let uv = c.frame.to_uv(self.screen_to_world(pos));
        let px = c.frame.size * self.vp.zoom;
        if !panning {
            if let Some(g) = grip {
                let handle = match (g.x, g.y) {
                    (0, -1) => Some(Handle::N),
                    (0, 1) => Some(Handle::S),
                    (1, 0) => Some(Handle::E),
                    (-1, 0) => Some(Handle::W),
                    (-1, -1) => Some(Handle::Nw),
                    (1, -1) => Some(Handle::Ne),
                    (1, 1) => Some(Handle::Se),
                    (-1, 1) => Some(Handle::Sw),
                    _ => None,
                };
                ctx.set_cursor_icon(handle.map_or(CursorIcon::Move, |h| h.resize_cursor(c.frame.rotation)));
            }
            if in_canvas && pressed {
                match grip {
                    Some(g) => {
                        if let Some(c) = &mut self.crop {
                            c.drag = Some((g, uv, c.shown));
                        }
                    }
                    None => self.commit_crop(),
                }
                return;
            }
        }
        if let Some(c) = &mut self.crop {
            if !down {
                c.drag = None;
            } else if let Some((g, from, start)) = c.drag {
                let min = vec2(12.0 / px.x.max(1.0), 12.0 / px.y.max(1.0)).max(Vec2::splat(0.004));
                c.shown = crop::drag(start, g, uv - from, min.min(Vec2::splat(1.0)), shift);
            }
        }
    }

    pub(super) fn paint_crop(&self, p: &Painter) {
        let Some(c) = &self.crop else { return };
        let quad = |shown: Region| {
            let (ctr, size) = c.frame.place(shown);
            let r = Rect::from_center_size(self.world_to_screen(ctr), size * self.vp.zoom);
            rotated_rect_corners(r, c.frame.rotation.to_radians())
        };
        let uvs = |shown: Region| {
            crop::corner_uvs(crop::mirror(shown, c.base.flip_h, c.base.flip_v), c.base.flip_h, c.base.flip_v)
        };
        let pts = quad(c.shown);
        if let Some(tex) = c.base.asset_id.as_deref().and_then(|a| self.tex(a)) {
            let tex = tex.id();
            let gray = c.base.grayscale || self.active_board().grayscale;
            self.paint_quad(p, self.canvas_rect, tex, quad(FULL), uvs(FULL), 0.28, gray);
            self.paint_quad(p, self.canvas_rect, tex, pts, uvs(c.shown), 1.0, gray);
        }
        p.add(egui::Shape::closed_line(quad(FULL).to_vec(), Stroke::new(1.0_f32, veil(255, 110))));
        for k in [1.0 / 3.0, 2.0 / 3.0] {
            let st = Stroke::new(1.0_f32, veil(255, if c.drag.is_some() { 150 } else { 80 }));
            p.line_segment([pts[0].lerp(pts[1], k), pts[3].lerp(pts[2], k)], st);
            p.line_segment([pts[0].lerp(pts[3], k), pts[1].lerp(pts[2], k)], st);
        }
        p.add(egui::Shape::closed_line(pts.to_vec(), Stroke::new(1.5_f32, self.board_accent())));
        let bar = |a: Pos2, b: Pos2| {
            p.line_segment([a, b], Stroke::new(6.0_f32, Color32::from_black_alpha(150)));
            p.line_segment([a, b], Stroke::new(3.5_f32, Color32::WHITE));
        };
        for i in 0..4 {
            let (a, b) = (pts[i], pts[(i + 1) % 4]);
            let len = (b - a).length();
            let dir = (b - a) / len.max(1e-3);
            let arm = (len * 0.25).min(14.0);
            bar(a, a + dir * arm);
            bar(b, b - dir * arm);
            if len > 60.0 {
                let m = a.lerp(b, 0.5);
                bar(m - dir * 9.0, m + dir * 9.0);
            }
        }
    }

    pub(super) fn draw_crop_bar(&mut self, ctx: &egui::Context, top_pad: f32) {
        let Some(c) = &self.crop else { return };
        let src = self.src_size(&c.base);
        let size = format!(
            "{} × {} px",
            ((c.shown[2] - c.shown[0]) * src.x).round() as i32,
            ((c.shown[3] - c.shown[1]) * src.y).round() as i32
        );
        let (mut apply, mut cancel, mut reset) = (false, false, false);
        let resp = egui::Area::new(Id::new("crop_bar_area"))
            .order(Order::Foreground)
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(pos2(self.canvas_rect.center().x, self.canvas_rect.top() + 10.0 + top_pad))
            .show(ctx, |ui| {
                float(ui, egui::Margin::same(4), 1.0, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // as wide for any size, so the buttons stay under the pointer
                        let (r, _) = ui.allocate_exact_size(vec2(112.0, ROW), Sense::hover());
                        ui.painter().text(r.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, size, ty::value(), th().text_sec);
                        ctx_sep(ui);
                        reset = text_btn(ui, "Reset").on_hover_text("Show the whole image").clicked();
                        cancel = text_btn(ui, "Cancel").on_hover_text("Esc").clicked();
                        apply = dialog_btn(ui, "Apply", Look::Primary, ROW).on_hover_text("Enter, or click outside").clicked();
                    });
                });
            });
        self.context_bar_rect = resp.response.rect;
        if reset {
            if let Some(c) = &mut self.crop {
                c.shown = FULL;
            }
        } else if apply {
            self.commit_crop();
        } else if cancel {
            self.crop = None;
        }
    }

    pub(super) fn tool_mode_active(&self) -> bool {
        self.crop.is_some() || self.eyedropper.is_some()
    }

    pub(super) fn tool_mode_input(&mut self, ctx: &egui::Context, sorted_idx: &[usize], in_canvas: bool, space: bool) {
        self.hovered_id = None;
        let (pos, primary, middle) = ctx.input(|i| {
            (i.pointer.hover_pos(), i.pointer.primary_pressed(), i.pointer.button_pressed(egui::PointerButton::Middle))
        });
        if in_canvas && (middle || (space && primary)) {
            if let Some(start_screen) = pos {
                self.vp_target = None;
                self.interaction = Some(Interaction::Pan { start_screen, orig_vp: (self.vp.x, self.vp.y) });
            }
        }
        let panning = space || matches!(self.interaction, Some(Interaction::Pan { .. }));
        if panning && in_canvas {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        if self.crop.is_some() {
            self.crop_input(ctx, in_canvas, panning);
        } else {
            self.eyedropper_input(ctx, sorted_idx, in_canvas && !panning);
        }
    }

    pub(super) fn tool_mode_keys(&mut self, ctx: &egui::Context) -> bool {
        let (esc, enter) = ctx.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
        if self.crop.is_some() {
            if enter {
                self.commit_crop();
            } else if esc {
                self.crop = None;
            }
            return true;
        }
        if self.eyedropper.is_some() && esc {
            self.stop_eyedropper();
            return true;
        }
        false
    }

    pub(super) fn toggle_eyedropper(&mut self) {
        if self.eyedropper.is_some() {
            self.stop_eyedropper();
        } else {
            self.commit_crop();
            self.popup = None;
            self.eyedropper = Some(Eyedropper::default());
            self.start_screen_pick(self.hwnd);
        }
    }

    pub(super) fn eyedropper_anywhere(&mut self, ctx: &egui::Context) {
        let here = !self.in_tray && ctx.input(|i| i.focused && i.viewport().minimized != Some(true));
        if self.screen_pick.is_some() {
            self.stop_eyedropper();
        } else if here {
            self.toggle_eyedropper();
        } else {
            self.start_screen_pick(0);
        }
    }

    // inside our window the eyedropper reads the image files, so that part stays open
    fn start_screen_pick(&mut self, hole: isize) {
        if self.hwnd == 0 || !cfg!(target_os = "windows") {
            return;
        }
        let Some(wake) = self.tray.as_ref().map(|t| t.waker()) else { return };
        let c = |c: Color32| [c.r(), c.g(), c.b()];
        let line = lerp_color(th().elevated, th().text, 0.3);
        let look = screen_pick::Look { back: c(th().elevated), line: c(line), text: c(th().text), faint: c(th().text_sec), value: value_of };
        self.screen_pick = Some(screen_pick::ScreenPick::start(hole, look, wake));
    }

    pub(super) fn tick_screen_pick(&mut self, ctx: &egui::Context) {
        let Some(pick) = self.screen_pick.as_ref().and_then(|s| s.take()) else { return };
        let screen_pick::Pick::Color([r, g, b], shift) = pick else {
            self.stop_eyedropper();
            return;
        };
        let rgb = Color32::from_rgb(r, g, b);
        let hx = color_to_hex(rgb);
        if self.picker.is_some() {
            self.picked_from_image(rgb);
        } else if shift {
            let at = self.viewport_center_world();
            let size = SWATCH * self.reading_scale();
            let mut sw = BoardItem::new("swatch", (at.0 - size.x * 0.5).round(), (at.1 - size.y * 0.5).round(), size.x, size.y);
            sw.name = Some("Sampled".into());
            sw.scale = Some(self.reading_scale());
            sw.hex = Some(hx.clone());
            self.add_item(sw, false);
            self.show_toast(format!("Added swatch {hx}"), false);
        } else {
            self.copy_text(&hx, &format!("Copied {hx}"));
        }
        self.stop_eyedropper();
        let away = self.in_tray || !ctx.input(|i| i.focused);
        if let (true, Some(t), Some((msg, ..))) = (away, &self.tray, &self.toast) {
            t.say("Eyedropper", msg);
        }
    }

    pub(super) fn stop_eyedropper(&mut self) {
        self.screen_pick = None;
        self.eyedropper = None;
    }

    pub(super) fn pixels_loaded(&mut self, asset_id: String, image: Option<image::RgbImage>) {
        if let Some(e) = &mut self.eyedropper {
            e.loading = None;
            e.pixels.clear();
            e.pixels.push((asset_id, image));
            self.tex_changed = true;
        }
    }

    fn eyedropper_input(&mut self, ctx: &egui::Context, sorted_idx: &[usize], active: bool) {
        let (pos, pressed, shift) =
            ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed(), i.modifiers.shift));
        let target = pos.filter(|_| active).and_then(|pos| {
            let wp = self.screen_to_world(pos);
            let items = &self.active_board().items;
            let images: Vec<usize> = sorted_idx.iter().copied().filter(|&i| items[i].r#type == "image").collect();
            let it = hit_test_top_idx(items, &images, wp, 0.0)?;
            let local = world_to_local(item_rect(it), it.rotation, wp);
            let frac = pos2(local.x / it.w.max(1e-3) + 0.5, local.y / it.h.max(1e-3) + 0.5);
            Some(EyeTarget {
                asset_id: it.asset_id.clone()?,
                item_id: it.id.clone(),
                uv: crop::source_uv(it, self.src_size(it), frac),
                flip: (it.flip_h, it.flip_v),
            })
        });
        if active {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
        let file = target.as_ref().and_then(|t| self.asset_by_id(&t.asset_id)).and_then(|a| a.file_name.clone());
        let Some(e) = &mut self.eyedropper else { return };
        e.target = target;
        if let Some(t) = &e.target {
            if e.loading.is_none() && !e.pixels.iter().any(|p| p.0 == t.asset_id) {
                e.loading = Some(t.asset_id.clone());
                let _ = self.worker.tex_tx.send(TexJob::Pixels { asset_id: t.asset_id.clone(), file_name: file });
            }
        }
        if active && pressed {
            if let Some((rgb, item_id)) = self.sampled(0, 0).zip(self.eyedropper.as_ref().and_then(|e| e.target.as_ref()).map(|t| t.item_id.clone())) {
                let hx = color_to_hex(rgb);
                if self.picker.is_some() {
                    self.picked_from_image(rgb);
                } else if shift {
                    self.drop_swatch_beside(&item_id, &hx);
                } else {
                    self.copy_text(&hx, &format!("Copied {hx}"));
                }
            }
        }
    }

    pub(super) fn sampled(&self, dx: i32, dy: i32) -> Option<Color32> {
        let e = self.eyedropper.as_ref()?;
        let t = e.target.as_ref()?;
        let img = e.pixels.iter().find(|p| p.0 == t.asset_id)?.1.as_ref()?;
        let (w, h) = (img.width() as i32, img.height() as i32);
        let at = |v: f32, n: i32| ((v * n as f32).floor() as i32).clamp(0, n - 1);
        let x = at(t.uv.x, w) + if t.flip.0 { -dx } else { dx };
        let y = at(t.uv.y, h) + if t.flip.1 { -dy } else { dy };
        if x < 0 || y < 0 || x >= w || y >= h {
            return None;
        }
        let p = img.get_pixel(x as u32, y as u32);
        Some(Color32::from_rgb(p[0], p[1], p[2]))
    }

    fn drop_swatch_beside(&mut self, item_id: &str, hx: &str) {
        let items = &self.active_board().items;
        let Some(img) = items.iter().find(|i| i.id == item_id) else { return };
        let half = rotated_size(img) * 0.5;
        let scale = self.reading_scale();
        let x = img.x + img.w * 0.5 + half.x + 16.0 * scale;
        let mut r = Rect::from_min_size(pos2(x, img.y + img.h * 0.5 - half.y), SWATCH * scale);
        while let Some(o) = items.iter().find(|i| i.r#type == "swatch" && item_rect(i).intersects(r)) {
            r = r.translate(vec2(0.0, o.y + o.h + 8.0 * scale - r.top()).max(vec2(0.0, 1.0)));
        }
        let mut sw = BoardItem::new("swatch", r.left().round(), r.top().round(), r.width(), r.height());
        sw.name = Some("Sampled".into());
        sw.scale = Some(scale);
        sw.hex = Some(hx.into());
        self.add_item(sw, false);
        self.show_toast(format!("Added swatch {hx}"), false);
    }

    pub(super) fn draw_eyedropper(&self, ctx: &egui::Context) {
        let Some(e) = &self.eyedropper else { return };
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        if !self.canvas_rect.contains(pos) || self.modal.is_some() || self.popup.is_some() || self.lightbox.is_some() {
            return;
        }
        let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("eyedropper_layer")));
        let sr = ctx.screen_rect();
        let place = |size: Vec2| {
            let x = if pos.x + 20.0 + size.x > sr.right() - 4.0 { pos.x - 20.0 - size.x } else { pos.x + 20.0 };
            let y = if pos.y + 20.0 + size.y > sr.bottom() - 4.0 { pos.y - 20.0 - size.y } else { pos.y + 20.0 };
            Rect::from_min_size(pos2(x, y), size)
        };
        let frame = |r: Rect| {
            p.add(panel(r, R_SM, th().elevated, Lift::Float));
        };
        let Some(col) = self.sampled(0, 0) else {
            let msg = match &e.target {
                None if self.screen_pick.is_some() => "Point at an image, or outside this window",
                None => "Point at an image",
                Some(t) if e.pixels.iter().any(|x| x.0 == t.asset_id) => "Original file is missing",
                Some(_) => "Reading pixels…",
            };
            let g = p.layout_no_wrap(msg.into(), ty::small(), th().text_sec);
            let r = place(g.size() + vec2(16.0, 10.0));
            frame(r);
            p.galley(r.min + vec2(8.0, 5.0), g, th().text_sec);
            return;
        };
        const N: i32 = 5;
        const CELL: f32 = 10.0;
        let grid = (2 * N + 1) as f32 * CELL;
        let r = place(vec2(grid + 12.0, grid + 54.0));
        frame(r);
        let o = r.min + vec2(6.0, 6.0);
        let cell = |x: i32, y: i32| {
            Rect::from_min_size(o + vec2((x + N) as f32, (y + N) as f32) * CELL, Vec2::splat(CELL))
        };
        for y in -N..=N {
            for x in -N..=N {
                p.rect_filled(cell(x, y), 0.0, self.sampled(x, y).unwrap_or(th().well));
            }
        }
        p.rect_stroke(cell(0, 0), 0.0, Stroke::new(1.0_f32, Color32::BLACK), StrokeKind::Outside);
        p.rect_stroke(cell(0, 0).expand(1.0), 0.0, Stroke::new(1.5_f32, Color32::WHITE), StrokeKind::Outside);
        let y = o.y + grid + 7.0;
        p.rect_filled(Rect::from_min_size(pos2(o.x, y), vec2(28.0, 34.0)), 3.0, col);
        p.text(pos2(o.x + 34.0, y), Align2::LEFT_TOP, color_to_hex(col), ty::value(), th().text);
        let value = (value_of([col.r(), col.g(), col.b()]) * 100.0).round();
        p.text(
            pos2(o.x + 34.0, y + 19.0),
            Align2::LEFT_TOP,
            format!("Value {value}%"),
            ty::small(),
            th().text_sec,
        );
    }

    pub(super) fn toggle_click_through(&mut self, ctx: &egui::Context) {
        if self.click_through.is_some() {
            self.end_click_through(ctx);
            return;
        }
        let wake = ctx.clone();
        let hotkey = match self.active_global_key(HotKey::ClickThrough) {
            Some(exit_keys) => ClickThrough { hotkey: None, exit_keys },
            None => {
                let own = if self.hwnd != 0 { ReleaseHotkey::register(move || wake.request_repaint()) } else { None };
                let Some(own) = own else {
                    self.show_toast("Click-through did not turn on, because another program uses its shortcut. Change it in Settings, Shortcuts.", true);
                    return;
                };
                ClickThrough { exit_keys: own.label.into(), hotkey: Some(own) }
            }
        };
        self.commit_crop();
        self.stop_eyedropper();
        self.popup = None;
        self.interaction = None;
        self.hovered_id = None;
        self.click_through = Some(hotkey);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        ctx.request_repaint();
    }

    fn end_click_through(&mut self, ctx: &egui::Context) {
        self.click_through = None;
        if !self.always_on_top {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        }
        self.show_toast("Click-through off", false);
        ctx.request_repaint();
    }

    pub(super) fn tick_click_through(&mut self, ctx: &egui::Context) {
        if self.click_through.as_ref().is_some_and(|c| c.hotkey.as_ref().is_some_and(ReleaseHotkey::fired)) {
            self.end_click_through(ctx);
        }
        let restyled = win32::sync_window_style(self.hwnd, self.state.settings.canvas_opacity, self.click_through.is_some());
        self.sync_window_corners(restyled);
    }

    pub(super) fn draw_status_badges(&self, ctx: &egui::Context, top_pad: f32) {
        let mut badges = Vec::new();
        if let Some(c) = &self.click_through {
            badges.push((Icon::ClickThrough, format!("Click-through on. {} to exit", c.exit_keys), th().accent, th().on_accent));
        }
        if self.active_board().grayscale && self.lightbox.is_none() {
            badges.push((Icon::Contrast, "Value check".to_string(), th().elevated, th().text));
        }
        let p = ctx.layer_painter(LayerId::new(Order::Middle, Id::new("status_badges")));
        let mut y = self.canvas_rect.top() + 12.0 + top_pad;
        for (icon, text, bg, fg) in badges {
            let g = p.layout_no_wrap(text, ty::small(), fg);
            let r = Rect::from_min_size(
                pos2(self.canvas_rect.right() - g.size().x - 50.0, y),
                vec2(g.size().x + 38.0, ROW),
            );
            p.add(panel(r, R_SM, bg, Lift::Float));
            icons::draw(&p, Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), Vec2::splat(16.0)), icon, fg);
            p.galley(pos2(r.left() + 29.0, r.center().y - g.size().y * 0.5), g, fg);
            y += ROW + 6.0;
        }
        if self.click_through.is_some() {
            p.rect_stroke(ctx.screen_rect(), self.window_radius(), Stroke::new(2.0_f32, th().accent), StrokeKind::Inside);
        }
    }

    pub(super) fn image_edit_buttons(&mut self, ui: &mut egui::Ui, single: Option<&BoardItem>) -> bool {
        let mut hit = false;
        let on = |f: fn(&BoardItem) -> bool| single.is_some_and(f);
        if let Some(it) = single {
            if ui_icon_btn(ui, Icon::Crop, 16.0, ROW, crop::is_cropped(it), false, &tip("crop", "")).clicked() {
                self.start_crop(&it.id);
                hit = true;
            }
        }
        if ui_icon_btn(ui, Icon::FlipH, 16.0, ROW, on(|i| i.flip_h), false, &tip("flip_h", "")).clicked() {
            self.flip_selected(true);
            hit = true;
        }
        if ui_icon_btn(ui, Icon::FlipV, 16.0, ROW, on(|i| i.flip_v), false, &tip("flip_v", "")).clicked() {
            self.flip_selected(false);
            hit = true;
        }
        if ui_icon_btn(ui, Icon::Contrast, 16.0, ROW, on(|i| i.grayscale), false, &tip("gray", "")).clicked() {
            self.toggle_gray_selected();
            hit = true;
        }
        hit
    }

    pub(super) fn board_file_name(&self) -> String {
        let b = self.active_board();
        let name: String =
            b.name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
        let name = name.trim().trim_end_matches('.');
        if name.is_empty() { "Board".into() } else { name.into() }
    }

    pub(super) fn export_board_dialog(&mut self) {
        let name = self.board_file_name();
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter("Refboard board", &[refb::EXT])
            .set_file_name(format!("{name}.{}", refb::EXT))
            .save_file()
        else {
            return;
        };
        if !refb::is_refb(&path) {
            let mut s = path.into_os_string();
            s.push(format!(".{}", refb::EXT));
            path = s.into();
        }
        self.export_board_to(path);
    }

    pub(super) fn export_board_to(&mut self, path: PathBuf) {
        self.commit_crop();
        self.sync_vp_to_board();
        let board = Box::new(self.active_board().clone());
        let assets = refb::assets_for(&self.state, &board);
        self.show_toast("Saving a copy…", false);
        let _ = self.worker.tx.send(WorkerCmd::ExportBoard { board, assets, path });
    }

    pub(super) fn open_board_dialog(&mut self) {
        if let Some(paths) = rfd::FileDialog::new().add_filter("Refboard board", &[refb::EXT]).pick_files() {
            self.open_board_files(paths);
        }
    }

    pub fn open_board_files(&mut self, paths: Vec<PathBuf>) {
        for path in paths.into_iter().filter(|p| refb::is_refb(p)) {
            self.show_toast("Opening board…", false);
            let _ = self.worker.tx.send(WorkerCmd::OpenBoard { path });
        }
    }

    pub(super) fn board_opened(&mut self, o: refb::Opened) {
        let name = o.board.name.clone();
        let id = o.board.id.clone();
        self.state.assets.extend(o.assets);
        self.state.boards.push(o.board);
        self.switch_board(id);
        self.vp_initialized = true;
        self.fit_all();
        self.schedule_save();
        if o.missing > 0 {
            self.show_toast(format!("Opened {name}. {} could not be read.", flow::count(o.missing, "image")), true);
        } else {
            self.show_toast(format!("Opened {name}"), false);
        }
    }
}
