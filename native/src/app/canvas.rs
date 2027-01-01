use super::*;

pub(super) const ON_DARK: Color32 = Color32::from_gray(0xE8);

pub(super) fn accent_on(t: &crate::theme::Theme, bg: &str) -> Color32 {
    match (is_light_bg(bg), t.light) {
        (false, false) => t.accent,
        (false, true) => lerp_color(t.accent, Color32::WHITE, 0.45),
        (true, true) => t.accent_bright,
        (true, false) => lerp_color(t.accent, Color32::BLACK, if bg == "bg-slate" { 0.6 } else { 0.45 }),
    }
}

impl RefboardApp {
    pub(super) fn draw_canvas(&mut self, ctx: &egui::Context, top_pad: f32, rail_anim: f32, insp_anim: f32) {
        let sr = ctx.screen_rect();
        let left = sr.left();
        let right = sr.right() - INSPECTOR_W * insp_anim;
        if ctx.input(|i| i.viewport().minimized) != Some(true) && sr.is_positive() {
            self.canvas_rect = Rect::from_min_max(pos2(left, sr.top()), pos2(right.max(left + 40.0), sr.bottom()));
        }

        if !self.vp_initialized {
            self.vp_initialized = true;
            if self.vp.x == 0.0 && self.vp.y == 0.0 && (self.vp.zoom - 1.0).abs() < 0.001 {
                self.vp.x = self.canvas_rect.width() * 0.5;
                self.vp.y = self.canvas_rect.height() * 0.5;
            }
        }

        let bg_id = self.active_board().background.clone();
        let bg = bg_color(&bg_id);
        let light = is_light_bg(&bg_id);
        let layer = LayerId::new(Order::Background, Id::new("canvas_layer"));
        let p = ctx.layer_painter(layer).with_clip_rect(self.canvas_rect);
        p.rect_filled(self.canvas_rect, 0.0, bg);

        let grid_mode = self.state.settings.grid_mode.as_str();
        if grid_mode == "dots" || grid_mode == "lines" {
            let ppp = ctx.pixels_per_point();
            let look = GridLook::on(ppp, ctx.input(|i| i.viewport().monitor_size).map(|s| s * ppp));
            let mut world_step = 32.0_f32;
            while world_step * self.vp.zoom < 18.0 * look.spread {
                world_step *= 2.0;
            }
            while world_step * self.vp.zoom > 96.0 * look.spread {
                world_step *= 0.5;
            }
            let step = world_step * self.vp.zoom;
            let ox = self.vp.x.rem_euclid(step);
            let oy = self.vp.y.rem_euclid(step);
            let gcol = if light { Color32::from_black_alpha(23) } else { Color32::from_rgba_premultiplied(23, 23, 23, 23) };
            let c = self.canvas_rect;
            let along = |from: f32, off: f32, to: f32| (0..).map(move |i| from + off + i as f32 * step).take_while(move |v| *v < to);
            let snap = |v: f32| (v * ppp).round() / ppp;
            if grid_mode == "dots" {
                for x in along(c.left(), ox, c.right()) {
                    for y in along(c.top(), oy, c.bottom()) {
                        p.circle_filled(pos2(snap(x), snap(y)), look.dot, gcol);
                    }
                }
            } else {
                let w = look.line;
                let mut m = Mesh::default();
                let xs: Vec<f32> = along(c.left(), ox, c.right()).map(snap).collect();
                for &x in &xs {
                    m.add_colored_rect(Rect::from_min_max(pos2(x, c.top()), pos2(x + w, c.bottom())), gcol);
                }
                for y in along(c.top(), oy, c.bottom()).map(snap) {
                    let starts = std::iter::once(c.left()).chain(xs.iter().map(|x| x + w));
                    for (a, b) in starts.zip(xs.iter().copied().chain([c.right()])) {
                        if b > a {
                            m.add_colored_rect(Rect::from_min_max(pos2(a, y), pos2(b, y + w)), gcol);
                        }
                    }
                }
                p.add(m);
            }
        }

        self.validate_crop();
        self.stream_textures(ctx);
        self.tick_reveal(ctx);
        self.tick_peels(ctx);
        let (dx, alpha) = self.board_entrance(ctx);
        self.vp.x += dx;
        let mut entering = p.clone();
        entering.set_opacity(alpha);
        let real_items = self.glide_begin(ctx);
        let real_items = self.stage_begin(ctx, real_items);

        let sorted_idx = self.paint_order();

        let collapsed_sections: Vec<Rect> = self
            .active_board()
            .items
            .iter()
            .filter(|i| i.r#type == "section" && i.collapsed)
            .map(|i| Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h)))
            .collect();

        let cull_rect = self.canvas_rect.expand(48.0);
        {
            let items = &self.active_board().items;
            for &idx in &sorted_idx {
                let item = &items[idx];
                if self.editing_id.as_deref() == Some(item.id.as_str()) {
                    continue;
                }
                if self.crop.as_ref().is_some_and(|c| c.item_id == item.id) {
                    continue;
                }
                if item.r#type != "section" && !collapsed_sections.is_empty() {
                    let ctr = pos2(item.x + item.w * 0.5, item.y + item.h * 0.5);
                    if collapsed_sections.iter().any(|sr| sr.contains(ctr)) {
                        continue;
                    }
                }
                if item.r#type != "arrow" {
                    let tl = self.world_to_screen(pos2(item.x, item.y));
                    let sz = vec2(item.w * self.vp.zoom, item.h * self.vp.zoom);
                    let mut sr = Rect::from_min_size(tl, sz);
                    if item.r#type == "section" && item.collapsed {
                        sr.max.y = sr.min.y + 28.0;
                    }
                    if item.rotation.abs() > 0.01 {
                        let diag = (sz.x * sz.x + sz.y * sz.y).sqrt() * 0.5;
                        sr = Rect::from_center_size(sr.center(), vec2(diag * 2.0, diag * 2.0));
                    }
                    if !cull_rect.intersects(sr.expand(24.0)) {
                        continue;
                    }
                }
                if let Some(k) = self.ink.fading.get(&item.id) {
                    let mut faded = entering.clone();
                    faded.multiply_opacity(*k);
                    self.paint_staged(&faded, item, light);
                    continue;
                }
                self.paint_staged(&entering, item, light);
            }
        }
        self.glide_end(real_items);
        self.vp.x -= dx;
        self.paint_exits(&p, light);
        if let Some(area) = self.gray_area(ctx) {
            if let Some(g) = &self.gray {
                g.area(&p, area);
            }
        }
        self.paint_crop(&p);

        self.draw_inline_editor(ctx, &p, layer, light);
        let sorted_idx = if sorted_idx.len() == self.active_board().items.len() { sorted_idx } else { self.paint_order() };

        let mut custom_rotate_cursor: Option<(Pos2, f32)> = None;
        let ptr_pos = ctx.input(|i| i.pointer.hover_pos());
        let space_held = self.editing_id.is_none() && ctx.input(|i| i.key_down(Key::Space));
        let in_canvas = ptr_pos
            .map(|pt| {
                self.canvas_rect.contains(pt)
                    && !self.context_bar_rect.contains(pt)
                    && !self.zoom_hud_rect.contains(pt)
                    && !self.fps_hud_rect.contains(pt)
                    && !self.import_card_rect.contains(pt)
                    && !(self.topbar_visible && pt.y <= TOPBAR_H)
            })
            .unwrap_or(false)
            && self.modal.is_none()
            && self.lightbox.is_none()
            && self.popup.is_none()
            && !ctx.is_pointer_over_area();

        self.handle_canvas_input(ctx, &sorted_idx, in_canvas, space_held, &mut custom_rotate_cursor);
        self.paint_ink(ctx, &p, light, in_canvas, space_held);
        self.paint_zoom_cursor(ctx, &p, in_canvas, space_held);
        let sorted_idx = self.paint_order();

        for &(is_v, pos) in &self.snap_guides {
            let st = Stroke::new(1.0_f32, self.board_accent());
            if is_v {
                let sx = self.world_to_screen(pos2(pos, 0.0)).x;
                icons::draw_dashed_line(
                    &p,
                    pos2(sx, self.canvas_rect.top()),
                    pos2(sx, self.canvas_rect.bottom()),
                    4.0,
                    3.0,
                    st,
                );
            } else {
                let sy = self.world_to_screen(pos2(0.0, pos)).y;
                icons::draw_dashed_line(
                    &p,
                    pos2(self.canvas_rect.left(), sy),
                    pos2(self.canvas_rect.right(), sy),
                    4.0,
                    3.0,
                    st,
                );
            }
        }

        if self.interaction.is_none() {
            if let Some(hid) = self.hovered_id.as_ref().filter(|_| self.glide.is_none()) {
                if !self.selected.contains(hid) {
                    if let Some(it) = self.active_board().items.iter().find(|i| &i.id == hid) {
                        if !it.locked {
                            self.paint_sel_box(&p, it, false, false, light);
                        }
                    }
                }
            }
        }

        let show_handles = self.selected.len() == 1 && self.editing_id.is_none();
        let carrying = matches!(self.interaction, Some(Interaction::Drag { moved: true, .. }));
        for &idx in &sorted_idx {
            let item = &self.active_board().items[idx];
            if !carrying && self.selected.contains(&item.id) && self.crop.is_none() && self.glide.is_none() && !self.stage.moving(&item.id) && !self.peels.in_hand(&item.id) && self.editing_id.as_deref() != Some(item.id.as_str()) {
                self.paint_sel_box(&p, item, true, show_handles && !item.locked, light);
            }
        }

        if let Some((_, at)) = self.note_plus_buttons(ptr_pos.filter(|_| in_canvas && self.interaction.is_none())) {
            for c in at {
                let hot = ptr_pos.is_some_and(|q| (q - c).length() <= 12.0);
                p.circle_filled(c, if hot { 12.0 } else { 10.0 }, if hot { th().accent } else { th().elevated });
                p.circle_stroke(c, if hot { 12.0 } else { 10.0 }, Stroke::new(1.2_f32, th().accent_bright));
                let col = if hot { th().on_accent } else { th().accent_bright };
                icons::draw(&p, Rect::from_center_size(c, vec2(11.0, 11.0)), Icon::Plus, col);
            }
        }
        if let Some(q) = ptr_pos.filter(|_| in_canvas && !space_held && self.interaction.is_none() && !self.tool_mode_active()) {
            if self.tool == Tool::Sticky && self.has_tools() {
                self.paint_note_ghost(&p, self.note_ghost_rect(q));
            }
        }

        if let Some(Interaction::Draw {
            tool,
            start_world,
            cur_world,
            ..
        }) = &self.interaction
        {
            let shift = ctx.input(|i| i.modifiers.shift);
            self.paint_draw_preview(&p, *tool, *start_world, *cur_world, shift);
        }

        if let Some(Interaction::Marquee { start_screen, .. }) = &self.interaction {
            if let Some(cur) = ptr_pos {
                let r = Rect::from_two_pos(*start_screen, cur);
                p.rect_filled(r, 0.0, self.board_accent().gamma_multiply(0.14));
                p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, self.board_accent()), StrokeKind::Inside);
            }
        }

        if let Some(Interaction::Rotate { item_id, .. }) = &self.interaction {
            if let Some(it) = self.active_board().items.iter().find(|i| &i.id == item_id) {
                if let Some(cur) = ptr_pos {
                    let lbl = format!("{}°", it.rotation.round() as i32);
                    let pos = pos2(cur.x + 18.0, cur.y - 24.0);
                    let g = p.layout_no_wrap(lbl, ty::value(), th().text);
                    let br = Rect::from_min_size(pos, g.size() + vec2(16.0, 8.0));
                    p.add(panel(br, R_XS, th().elevated, Lift::Float));
                    p.galley(br.min + vec2(8.0, 4.0), g, th().text);
                }
            }
        }

        if sorted_idx.is_empty() {
            self.draw_empty_state(ctx);
        }

        if self.has_tools() && self.tool == Tool::Arrow && self.interaction.is_none() {
            if let Some(ref hid) = self.hovered_id {
                if let Some(target) = self.active_board().items.iter().find(|i| &i.id == hid && !matches!(i.r#type.as_str(), "arrow" | "separator" | "stroke")) {
                    for side in 0..4u8 {
                        let (ap, norm) = item_anchor_world(target, side);
                        let sp = self.world_to_screen(ap) + norm * 16.0;
                        p.circle_filled(sp, 8.5, th().elevated);
                        p.circle_stroke(sp, 8.5, Stroke::new(1.5_f32, th().accent_bright));
                        icons::draw(&p, Rect::from_center_size(sp, vec2(10.0, 10.0)), Icon::Plus, th().text);
                    }
                }
            }
        }

        if self.selected.len() == 1 && self.editing_id.is_none() {
            if let Some(it) = self.active_board().items.iter().find(|i| i.id == self.selected[0] && i.r#type == "arrow" && !i.locked) {
                let (wa, _, wb, _) = arrow_endpoints_world(&self.active_board().items, it);
                for ep in [self.world_to_screen(wa), self.world_to_screen(wb)] {
                    p.circle_filled(ep, 6.0, Color32::WHITE);
                    p.circle_stroke(ep, 6.0, Stroke::new(2.0_f32, self.board_accent()));
                }
            }
        }

        if space_held || (self.has_tools() && self.tool == Tool::Pan) {
            let br = Rect::from_min_size(
                pos2(self.canvas_rect.left() + 12.0 + RAIL_W * rail_anim, self.canvas_rect.top() + 12.0 + top_pad),
                vec2(62.0, ROW),
            );
            p.rect_filled(br, R_SM, th().accent);
            icons::draw(&p, Rect::from_center_size(pos2(br.left() + 16.0, br.center().y), Vec2::splat(16.0)), Icon::Hand, th().on_accent);
            p.text(pos2(br.left() + 29.0, br.center().y), Align2::LEFT_CENTER, "Pan", ty::small(), th().on_accent);
        }

        if let Some((cp, ang)) = custom_rotate_cursor {
            let fg = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("rot_cursor_layer")));
            ctx.set_cursor_icon(CursorIcon::None);
            icons::draw_rotate_cursor(&fg, cp, ang);
        }
    }

    pub(super) fn paint_order(&self) -> Vec<usize> {
        let items = &self.active_board().items;
        let mut idx: Vec<usize> = (0..items.len()).collect();
        idx.sort_unstable_by_key(|&i| (items[i].r#type != "section", items[i].z, i));
        idx
    }

    pub(super) fn paint_item(&self, p: &Painter, item: &BoardItem, light: bool) {
        let tone = Tone::of(&self.active_board().background);
        let item = &*ink::inked(&self.active_board().items, item, tone);
        let spin = item.rotation.abs() > 0.01 && matches!(item.r#type.as_str(), "shape" | "separator" | "swatch" | "palette" | "link" | "stroke");
        if !spin {
            return self.paint_flat(p, item, light);
        }
        let start = p.ctx().graphics_mut(|g| g.entry(p.layer_id()).next_idx().0);
        self.paint_flat(p, item, light);
        let rect = Rect::from_min_size(self.world_to_screen(pos2(item.x, item.y)), vec2(item.w, item.h) * self.vp.zoom);
        let rad = item.rotation.to_radians();
        let clip = Rect::from_points(&rotated_rect_corners(rect, rad)).intersect(p.clip_rect());
        p.ctx().graphics_mut(|g| {
            let list = g.entry(p.layer_id());
            for i in start..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                    if s.clip_rect != p.clip_rect() {
                        s.clip_rect = clip;
                    }
                    rounding::turn(&mut s.shape, rect.center(), rad);
                });
            }
        });
    }

    fn paint_flat(&self, p: &Painter, item: &BoardItem, light: bool) {
        let tl = self.world_to_screen(pos2(item.x, item.y));
        let sz = vec2(item.w * self.vp.zoom, item.h * self.vp.zoom);
        let rect = Rect::from_min_size(tl, sz);
        let rot = item.rotation.to_radians();
        let set = self.corner(item);
        let corner = set.unwrap_or(0.0);

        match item.r#type.as_str() {
            "image" => {
                if let Some(ref aid) = item.asset_id {
                    let tex = match &self.picture_ids {
                        Some(ids) => ids.get(aid).map(|n| egui::TextureId::User(n * 2 + item.grayscale as u64)),
                        None => self.tex(aid).map(|t| t.id()),
                    };
                    if self.reveal_image(p, item, rect, tex) {
                    } else if let Some(tex) = tex {
                        self.paint_board_image(p, item, tex, rect);
                    } else {
                        let first = self.asset_by_id(aid).and_then(|a| parse_hex(a.palette.first()?));
                        let fill = first.unwrap_or(Color32::from_gray(if light { 0xE4 } else { 0x2A }));
                        p.add(egui::Shape::convex_polygon(rounding::outline(rect, corner, rot), fill, Stroke::NONE));
                    }
                    if self.cutting.as_ref() == Some(&item.id) && self.picture_ids.is_none() && rect.width() > 42. && rot.abs() < 0.01 {
                        paint_progress(p, rect);
                    }
                    if let Some(ref cap) = item.caption {
                        if !cap.is_empty() && sz.x > 60.0 && rot.abs() < 0.01 {
                            let cr = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 20.0), rect.right_bottom());
                            let shade = veil(15, 210);
                            rounding::fill_band(p, rect, corner, cr.top(), cr.bottom(), shade);
                            let inset = 6.0 + rounding::clear_of_curve(corner, 4.0);
                            let cp = p.with_clip_rect(cr.intersect(p.clip_rect()));
                            paint_text_truncated(
                                &cp,
                                pos2(cr.left() + inset, cr.center().y),
                                Align2::LEFT_CENTER,
                                cap,
                                ty::small(),
                                ON_DARK,
                                (cr.width() - 2.0 * inset).max(0.0),
                            );
                        }
                    }
                    if rot.abs() < 0.01 && sz.x > 88.0 && sz.y > 48.0 {
                        if let Some(asset) = self.asset_by_id(aid) {
                            let at = image_swatch_rects(rect, asset.palette.len(), corner);
                            if let Some((pill, chips)) = at.filter(|_| !asset.palette.is_empty()) {
                                p.rect_filled(pill, 4.0, veil(16, 215));
                                p.rect_stroke(pill, 4.0, Stroke::new(1.0_f32, veil(255, EDGE)), StrokeKind::Inside);
                                for (cr, hx) in chips.iter().zip(asset.palette.iter()) {
                                    if let Some(col) = parse_hex(hx) {
                                        p.rect_filled(*cr, 2.5, col);
                                        p.rect_stroke(*cr, 2.5, Stroke::new(0.75_f32, Color32::from_black_alpha(70)), StrokeKind::Inside);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            "section" => {
                let quiet = Tone::of(&self.active_board().background).quiet();
                let is_drop_target = self.hovered_drop_section_id().as_deref() == Some(item.id.as_str());
                let border = if is_drop_target {
                    self.board_accent()
                } else {
                    parse_hex(item.border_color.as_deref().unwrap_or("#454552"))
                        .unwrap_or(Color32::from_gray(80))
                };
                let fill = if is_drop_target {
                    th().accent.gamma_multiply(0.14)
                } else if light {
                    Color32::from_black_alpha(10)
                } else {
                    veil(255, 14)
                };
                let draw_r = if item.collapsed {
                    Rect::from_min_size(rect.min, vec2(rect.width(), 24.0))
                } else {
                    rect
                };
                let st = Stroke::new(if is_drop_target { 2.0_f32 } else { 1.0_f32 }, border);
                if corner > 0.0 {
                    rounding::fill(p, draw_r, corner, fill);
                    let mut line = rounding::outline(draw_r, corner, 0.0);
                    line.push(line[0]);
                    p.extend(egui::Shape::dashed_line(&line, st, 5.0, 4.0));
                } else {
                    p.rect_filled(draw_r, if set.is_some() { 0.0 } else { 6.0 }, fill);
                    icons::draw_dashed_rect(p, draw_r, 5.0, 4.0, st);
                }
                let mut chev_r = section_collapse_rect(rect);
                if self.picture_ids.is_some() {
                    chev_r.max.x = rect.left() - 5.0;
                } else {
                    p.rect_filled(chev_r, 3.0, if light { veil(0, 24) } else { veil(34, 180) });
                    icons::draw(
                        p,
                        chev_r.shrink(2.0),
                        if item.collapsed { Icon::Plus } else { Icon::Minus },
                        if light { Color32::from_gray(60) } else { quiet },
                    );
                }
                let title = item.title.as_deref().unwrap_or("Frame").to_string();
                let suffix = if item.collapsed { "  (collapsed)" } else { "" };
                paint_text_truncated(
                    p,
                    pos2(chev_r.right() + 5.0, chev_r.center().y),
                    Align2::LEFT_CENTER,
                    &format!("{title}{suffix}"),
                    FontId::proportional((12.0 * self.vp.zoom).clamp(12.0, 14.0)),
                    if is_drop_target {
                        self.board_accent()
                    } else if light {
                        Color32::from_gray(50)
                    } else {
                        quiet
                    },
                    (rect.width() - 28.0).max(0.0),
                );
            }
            "heading" | "text" | "sticky" => self.paint_text_item(p, item),
            "swatch" => {
                let hx = item.hex.as_deref().unwrap_or("#3892BA");
                let col = parse_hex(hx).unwrap_or(th().accent);
                let label = item.scale.map_or(1.0, |s| s * SWATCH_FONT / 10.5);
                let lz = label * self.vp.zoom;
                let meta_h = (38.0 * lz).min(rect.height() * 0.42);
                let chip = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - meta_h));
                let st = Stroke::new(1.0_f32, th().ink(EDGE));
                if set.is_some() {
                    rounding::fill(p, rect, corner, th().elevated);
                    rounding::fill_band(p, rect, corner, chip.top(), chip.bottom(), col);
                    rounding::edge(p, rect, corner, st);
                } else {
                    p.rect_filled(rect, 5.0, th().elevated);
                    p.rect_filled(chip, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, col);
                    p.rect_stroke(rect, 5.0, st, StrokeKind::Inside);
                }
                if lz > 0.35 {
                    let cp = p.with_clip_rect(rect.intersect(p.clip_rect()));
                    let pad_x = (8.0 * lz).max(rounding::clear_of_curve(corner, 7.0 * lz) + 2.0);
                    let max_w = (rect.width() - 2.0 * pad_x).max(0.0);
                    let name_f = FontId::proportional((10.5 * lz).clamp(7.0, 15.0 * label.max(1.0)));
                    let hex_f = FontId::monospace((10.0 * lz).clamp(7.0, 14.0 * label.max(1.0)));
                    let height = |f: &FontId| p.layout_no_wrap("Ag".into(), f.clone(), th().text).size().y;
                    let (name_y, hex_y) = swatch_label_tops(chip.bottom(), rect.bottom(), height(&name_f), height(&hex_f));
                    let x = rect.left() + pad_x;
                    if let Some(y) = name_y {
                        let name = item.name.as_deref().unwrap_or("Swatch");
                        paint_text_truncated(&cp, pos2(x, y), Align2::LEFT_TOP, name, name_f, th().text, max_w);
                    }
                    if let Some(y) = hex_y {
                        paint_text_truncated(&cp, pos2(x, y), Align2::LEFT_TOP, hx, hex_f, th().text_sec, max_w);
                    }
                }
            }
            "palette" => {
                p.rect_filled(rect, 5.0, th().elevated);
                let cp = p.with_clip_rect(rect.intersect(p.clip_rect()));
                let hdr_h = picker::palette_head(rect, self.vp.zoom);
                let pad_x = (8.0 * self.vp.zoom).clamp(4.0, 10.0);
                let title_max_w = (rect.width() - 2.0 * pad_x).max(0.0);
                if hdr_h >= 8.0 && title_max_w >= 14.0 {
                    let title = item.name.as_deref().unwrap_or("Palette").to_string();
                    paint_text_truncated(
                        &cp,
                        pos2(rect.left() + pad_x, rect.top() + hdr_h * 0.5),
                        Align2::LEFT_CENTER,
                        &title,
                        FontId::proportional((12.0 * self.vp.zoom).clamp(7.0, 13.0)),
                        th().text_sec,
                        title_max_w,
                    );
                }
                if let Some(ref cols) = item.colors {
                    if !cols.is_empty() {
                        let n = cols.len();
                        let cw = rect.width() / n as f32;
                        let sw_r = (5.0_f32).min(rect.height() * 0.25).min(cw * 0.5).round() as u8;
                        for (i, hx) in cols.iter().enumerate() {
                            let cr = Rect::from_min_max(
                                pos2(rect.left() + i as f32 * cw, rect.top() + hdr_h),
                                pos2(rect.left() + (i + 1) as f32 * cw, rect.bottom()),
                            );
                            let fill = parse_hex(hx);
                            if let Some(c) = fill {
                                let rad = CornerRadius {
                                    nw: 0,
                                    ne: 0,
                                    sw: if i == 0 { sw_r } else { 0 },
                                    se: if i + 1 == n { sw_r } else { 0 },
                                };
                                cp.rect_filled(cr, rad, c);
                            }
                            if cw > 46.0 {
                                paint_text_truncated(
                                    &cp,
                                    pos2(cr.center().x, cr.bottom() - 8.0),
                                    Align2::CENTER_BOTTOM,
                                    if cw < 56.0 { hx.trim_start_matches('#') } else { hx },
                                    ty::value(),
                                    on_color(fill.unwrap_or(Color32::BLACK)),
                                    (cw - 4.0).max(0.0),
                                );
                            }
                        }
                    }
                }
                p.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, th().ink(EDGE)), StrokeKind::Inside);
            }
            "link" => {
                p.rect_filled(rect, 5.0, th().elevated);
                let cp = p.with_clip_rect(rect.intersect(p.clip_rect()));
                let max_w = (rect.width() - 20.0).max(0.0);
                let dom = extract_domain(item.source_url.as_deref().unwrap_or(""));
                paint_text_truncated(&cp, rect.min + vec2(10.0, 10.0), Align2::LEFT_TOP, &dom, ty::small(), th().accent_bright, max_w);
                paint_text_truncated(
                    &cp,
                    rect.min + vec2(10.0, 28.0),
                    Align2::LEFT_TOP,
                    item.title.as_deref().unwrap_or("Link"),
                    FontId::proportional(13.0),
                    th().text,
                    max_w,
                );
                if let Some(ref t) = item.text {
                    let g = cp.layout(t.into(), ty::small(), th().text_sec, max_w.max(20.0));
                    cp.galley(rect.min + vec2(10.0, 50.0), g, th().text_sec);
                }
                p.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, th().ink(EDGE)), StrokeKind::Inside);
            }
            "separator" => {
                let col = parse_hex(item.color.as_deref().unwrap_or("#6B6B7A")).unwrap_or(Color32::from_gray(110));
                let thick = item.thickness.unwrap_or(1.5) * self.vp.zoom.clamp(0.7, 2.0);
                let a = pos2(
                    rect.left() + item.x1.unwrap_or(0.0) * rect.width(),
                    rect.top() + item.y1.unwrap_or(0.5) * rect.height(),
                );
                let b = pos2(
                    rect.left() + item.x2.unwrap_or(1.0) * rect.width(),
                    rect.top() + item.y2.unwrap_or(0.5) * rect.height(),
                );
                p.line_segment([a, b], Stroke::new(thick, col));
            }
            "stroke" => ink::paint(p, item, rect, self.vp.zoom),
            "shape" => {
                let fill = parse_hex(item.fill.as_deref().unwrap_or("#3892BA14"))
                    .unwrap_or(th().accent.gamma_multiply(0.08));
                let stroke_c = parse_hex(item.stroke.as_deref().unwrap_or("#3892BA")).unwrap_or(th().accent);
                let sw = item.stroke_width.unwrap_or(1.5);
                if item.shape_kind.as_deref() == Some("circle") {
                    let rx = rect.width() * 0.5;
                    let ry = rect.height() * 0.5;
                    let pts: Vec<Pos2> = (0..48)
                        .map(|i| {
                            let a = i as f32 / 48.0 * std::f32::consts::TAU;
                            pos2(rect.center().x + rx * a.cos(), rect.center().y + ry * a.sin())
                        })
                        .collect();
                    p.add(egui::Shape::convex_polygon(pts, fill, Stroke::new(sw, stroke_c)));
                } else {
                    let rad = set.unwrap_or(6.0);
                    rounding::filled(p, rect, rad, fill, Stroke::new(sw, stroke_c));
                }
            }
            "arrow" => {
                let col = parse_hex(item.color.as_deref().unwrap_or("#3892BA")).unwrap_or(th().accent);
                let (wa, sa, wb, sb) = arrow_endpoints_world(&self.active_board().items, item);
                let a = self.world_to_screen(wa);
                let b = self.world_to_screen(wb);
                let mid = match item.connector_style.as_deref() {
                    Some("straight") => {
                        paint_arrow(p, a, b, col, 2.2);
                        a.lerp(b, 0.5)
                    }
                    Some("curved") => paint_curved_arrow(p, a, sa, b, sb, col, 2.2),
                    _ => {
                        if sa.is_some() || sb.is_some() {
                            paint_elbow_arrow(p, a, sa, b, sb, col, 2.2)
                        } else {
                            paint_arrow(p, a, b, col, 2.2);
                            a.lerp(b, 0.5)
                        }
                    }
                };
                if let Some(ref lbl) = item.text {
                    if !lbl.trim().is_empty() {
                        let g = p.layout_no_wrap(lbl.trim().to_string(), ty::small(), th().text);
                        let br = Rect::from_center_size(mid, g.size() + vec2(12.0, 6.0));
                        p.rect_filled(br, 4.0, th().elevated);
                        p.rect_stroke(br, 4.0, Stroke::new(1.0_f32, col.gamma_multiply(0.75)), StrokeKind::Inside);
                        p.galley(br.min + vec2(6.0, 3.0), g, th().text);
                    }
                }
            }
            _ => {}
        }

        let held = if self.selected.contains(&item.id) {
            ease(p.ctx(), Id::new((&item.id, "lock")), item.locked, T_HOVER)
        } else {
            item.locked as u8 as f32
        };
        if held > 0.01 {
            let k = rounding::corner_inset(corner);
            let c = pos2(rect.right() - 12.0 - k, rect.top() + 11.0 + k);
            let size = if motion::level() == motion::Level::Full { 9.6 + 2.4 * held } else { 12.0 };
            icons::draw(p, Rect::from_center_size(c, Vec2::splat(size)), Icon::Lock, th().warning.gamma_multiply(held));
        }
    }

    pub(super) fn board_accent(&self) -> Color32 {
        accent_on(&th(), &self.active_board().background)
    }

    pub(super) fn paint_sel_box(&self, p: &Painter, item: &BoardItem, selected: bool, handles: bool, light: bool) {
        let e = self.picked_for(&item.id);
        let pad = 2.0;
        let tl = self.world_to_screen(pos2(item.x, item.y));
        let r = Rect::from_min_size(tl, vec2(item.w * self.vp.zoom, item.h * self.vp.zoom)).expand(pad);
        let rot = item.rotation.to_radians();
        let corners = rotated_rect_corners(r, rot);

        let col = if !selected {
            if light {
                Color32::from_black_alpha(95)
            } else {
                self.board_accent().gamma_multiply(0.55)
            }
        } else if item.locked {
            th().warning
        } else {
            self.board_accent()
        };
        let col = if selected { col.gamma_multiply(0.55 + 0.45 * e) } else { col.gamma_multiply(e) };
        let st = Stroke::new(1.5_f32, col);
        if item.locked && selected {
            for i in 0..4 {
                icons::draw_dashed_line(p, corners[i], corners[(i + 1) % 4], 5.0, 4.0, st);
            }
        } else {
            p.add(egui::Shape::closed_line(corners.to_vec(), st));
        }

        if handles {
            let is_line = item.r#type == "separator" || item.r#type == "arrow";
            let mark = |c: Pos2, size: f32| {
                let sq = rotated_rect_corners(Rect::from_center_size(c, Vec2::splat(size * e)), rot);
                p.add(egui::Shape::convex_polygon(sq.to_vec(), Color32::WHITE, Stroke::new(1.5_f32, self.board_accent())));
            };
            for c in &corners {
                mark(*c, 8.0);
            }
            if !is_line {
                for i in (0..4).filter(|i| !is_textual(item) || i % 2 == 1) {
                    let mid = corners[i].lerp(corners[(i + 1) % 4], 0.5);
                    mark(mid, 6.0);
                }
            }
        }
    }

    pub(super) fn zooming(&self, ctrl: bool, space: bool) -> bool {
        if space { ctrl } else { self.tool == Tool::Zoom }
    }

    fn paint_zoom_cursor(&self, ctx: &egui::Context, p: &Painter, in_canvas: bool, space: bool) {
        let (at, m) = ctx.input(|i| (i.pointer.hover_pos(), i.modifiers));
        let held = matches!(self.interaction, Some(Interaction::Zoom { .. }));
        let ready = in_canvas && self.interaction.is_none() && self.zooming(m.ctrl || m.command, space);
        let Some(q) = at.filter(|_| held || ready) else { return };
        ctx.set_cursor_icon(CursorIcon::None);
        for (w, col) in [(4.0_f32, Color32::BLACK), (1.8, Color32::WHITE)] {
            let line = Stroke::new(w, col);
            p.circle_stroke(q, 7.0, line);
            p.line_segment([q + vec2(5.2, 5.2), q + vec2(11.0, 11.0)], line);
            p.line_segment([q - vec2(3.2, 0.0), q + vec2(3.2, 0.0)], Stroke::new(w * 0.8, col));
            if !m.alt {
                p.line_segment([q - vec2(0.0, 3.2), q + vec2(0.0, 3.2)], Stroke::new(w * 0.8, col));
            }
        }
    }

    pub(super) fn paint_draw_preview(&self, p: &Painter, tool: Tool, s: Pos2, c: Pos2, shift: bool) {
        let s1 = self.world_to_screen(s);
        if tool == Tool::Separator || tool == Tool::Arrow {
            let e = constrain_line(s, c, shift, self.vp.zoom);
            if tool == Tool::Arrow {
                let items = &self.active_board().items;
                let max_d = 32.0 / self.vp.zoom;
                let snap_a = nearest_connector_anchor(items, s, max_d, None);
                let snap_b = nearest_connector_anchor(items, e, max_d, snap_a.as_ref().map(|x| x.0.as_str()));
                let pa = self.world_to_screen(snap_a.as_ref().map(|x| x.2).unwrap_or(s));
                let pb = self.world_to_screen(snap_b.as_ref().map(|x| x.2).unwrap_or(e));
                if snap_a.is_some() || snap_b.is_some() {
                    let _ = paint_elbow_arrow(
                        p,
                        pa,
                        snap_a.as_ref().map(|x| x.1),
                        pb,
                        snap_b.as_ref().map(|x| x.1),
                        self.board_accent(),
                        2.2,
                    );
                } else {
                    paint_arrow(p, pa, pb, self.board_accent(), 2.2);
                }
                for pt in [pa, pb] {
                    p.circle_filled(pt, 4.0, Color32::WHITE);
                    p.circle_stroke(pt, 4.0, Stroke::new(1.5_f32, self.board_accent()));
                }
                for snap in [snap_a, snap_b].into_iter().flatten() {
                    if let Some(target) = items.iter().find(|x| x.id == snap.0) {
                        for side in 0..4u8 {
                            let (ap, _) = item_anchor_world(target, side);
                            let sp = self.world_to_screen(ap);
                            p.circle_filled(sp, 3.5, if side == snap.1 { self.board_accent() } else { Color32::from_white_alpha(180) });
                            p.circle_stroke(sp, 4.0, Stroke::new(1.0_f32, Color32::from_black_alpha(140)));
                        }
                    }
                }
                return;
            }
            let s2 = self.world_to_screen(e);
            p.line_segment([s1, s2], Stroke::new(2.0_f32, Color32::from_gray(165)));
            for pt in [s1, s2] {
                p.circle_filled(pt, 3.5, Color32::WHITE);
                p.circle_stroke(pt, 3.5, Stroke::new(1.5_f32, self.board_accent()));
            }
        } else {
            let (mut x2, mut y2) = (c.x, c.y);
            if shift && matches!(tool, Tool::Shape | Tool::Ellipse) {
                let dx = x2 - s.x;
                let dy = y2 - s.y;
                let side = dx.abs().max(dy.abs());
                x2 = s.x + if dx >= 0.0 { side } else { -side };
                y2 = s.y + if dy >= 0.0 { side } else { -side };
            }
            let r = Rect::from_two_pos(s1, self.world_to_screen(pos2(x2, y2)));
            if tool == Tool::Sticky {
                let drawn = r.size().max_elem() >= 10.0;
                self.paint_note_ghost(p, if drawn { r } else { self.note_ghost_rect(s1) });
                return;
            }
            if tool == Tool::Ellipse {
                let (c, rad, line) = (r.center(), r.size() * 0.5, Stroke::new(1.5_f32, self.board_accent()));
                p.add(egui::epaint::EllipseShape { center: c, radius: rad, fill: self.board_accent().gamma_multiply(0.12), stroke: line });
                return;
            }
            p.rect_filled(r, 4.0, self.board_accent().gamma_multiply(0.12));
            if tool == Tool::Section {
                icons::draw_dashed_rect(p, r, 5.0, 4.0, Stroke::new(1.5_f32, self.board_accent()));
            } else {
                p.rect_stroke(r, 4.0, Stroke::new(1.5_f32, self.board_accent()), StrokeKind::Inside);
            }
        }
    }

    pub(super) fn handle_canvas_input(
        &mut self,
        ctx: &egui::Context,
        sorted_idx: &[usize],
        in_canvas: bool,
        space_held: bool,
        custom_rot_cursor: &mut Option<(Pos2, f32)>,
    ) {
        let (ptr_pos, primary_down, middle_down, primary_pressed, primary_released, middle_pressed, double_clicked, secondary_clicked, scroll, raw_scroll, zoom_delta, shift, alt) =
            ctx.input(|i| {
                (
                    i.pointer.hover_pos(),
                    i.pointer.primary_down(),
                    i.pointer.middle_down(),
                    i.pointer.primary_pressed(),
                    i.pointer.primary_released(),
                    i.pointer.button_pressed(egui::PointerButton::Middle),
                    i.pointer.button_double_clicked(egui::PointerButton::Primary),
                    i.pointer.secondary_clicked(),
                    i.smooth_scroll_delta,
                    i.raw_scroll_delta,
                    i.zoom_delta(),
                    i.modifiers.shift,
                    i.modifiers.alt,
                )
            });
        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);

        if in_canvas {
            if let Some(p) = ptr_pos {
                if (zoom_delta - 1.0).abs() > 0.001 {
                    self.zoom_at(p, zoom_delta);
                } else if (ctrl || alt) && raw_scroll.y.abs() > 0.01 {
                    let factor = (raw_scroll.y * 0.0028).exp();
                    self.zoom_at(p, factor);
                } else if scroll.x.abs() > 0.01 || scroll.y.abs() > 0.01 {
                    self.vp_target = None;
                    if shift && scroll.x.abs() < 0.01 {
                        self.vp.x += scroll.y;
                    } else {
                        self.vp.x += scroll.x;
                        self.vp.y += scroll.y;
                    }
                    self.sync_vp_to_board();
                    self.schedule_view_save();
                }
            }
        }

        let tool_mode = self.tool_mode_active();
        if tool_mode {
            self.tool_mode_input(ctx, sorted_idx, in_canvas, space_held);
        }
        let over_editor = self.editing_id.is_some() && ptr_pos.is_some_and(|q| self.edit_rect.expand(6.0).contains(q));
        if self.editing_id.is_some() && in_canvas && !over_editor && (primary_pressed || secondary_clicked) {
            self.finish_edit();
        }
        let reordered;
        let sorted_idx = if tool_mode || self.active_board().items.len() != sorted_idx.len() {
            reordered = self.paint_order();
            reordered.as_slice()
        } else { sorted_idx };
        let in_canvas = in_canvas && !tool_mode && (!over_editor || middle_pressed);
        let inking = self.drawing();
        let zooming = self.zooming(ctrl, space_held);
        let stroking = matches!(self.interaction, Some(Interaction::Ink { .. } | Interaction::Erase { .. }));

        if let ([id], None, None, None) = (self.selected.as_slice(), &self.editing_id, &self.interaction, &self.popup) {
            let id = id.clone();
            let typable = self.active_board().items.iter().any(|i| i.id == id && (is_textual(i) || i.r#type == "sticky"));
            if typable && !tool_mode && self.modal.is_none() && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                self.begin_edit(ctx, &id, false);
            }
        }
        let plus = self.note_plus_buttons(ptr_pos.filter(|_| in_canvas));
        let over_plus = plus.as_ref().and_then(|(_, at)| at.iter().position(|c| ptr_pos.is_some_and(|q| (q - *c).length() <= 12.0)));

        if in_canvas && secondary_clicked && !stroking {
            if let Some(pos) = ptr_pos {
                if let Some(hx) = self.hit_image_swatch(sorted_idx, pos) {
                    self.popup_opened_at = Instant::now();
                    self.popup = Some(Popup::Swatch { pos, hex: hx });
                } else {
                    let hit = hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos), ink::REACH / self.vp.zoom)
                        .map(|i| i.id.clone());
                    if let Some(ref hid) = hit {
                        if !self.selected.contains(hid) {
                            self.selected = vec![hid.clone()];
                            if !ctrl {
                                self.whole_groups();
                            }
                        }
                    }
                    self.popup_opened_at = Instant::now();
                    self.popup = Some(Popup::Context {
                        pos,
                        item_id: hit,
                        world_pt: self.screen_to_world(pos),
                    });
                }
            }
        }

        if in_canvas && double_clicked && !inking && !zooming {
            if let Some(pos) = ptr_pos {
                if let Some(hit) = hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos), ink::REACH / self.vp.zoom).cloned() {
                    match hit.r#type.as_str() {
                        "image" => {
                            self.lightbox = Some(Lightbox {
                                item_id: hit.id.clone(),
                                compare: false,
                            });
                            if let Some(ref aid) = hit.asset_id {
                                self.request_full_image(aid);
                            }
                        }
                        "heading" | "text" | "sticky" | "section" | "arrow" if !hit.locked => {
                            self.selected = vec![hit.id.clone()];
                            self.begin_edit(ctx, &hit.id, false);
                        }
                        "link" => {
                            if let Some(ref u) = hit.source_url {
                                self.open_link(u);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let mut hover_handle: Option<(String, Handle)> = None;
        let mut hover_rot: Option<(String, f32, f32)> = None;
        if self.interaction.is_none() && in_canvas && !inking && !zooming && self.selected.len() == 1 && self.editing_id.is_none() {
            if let Some(pos) = ptr_pos {
                if let Some(it) = self.active_board().items.iter().find(|i| i.id == self.selected[0]) {
                    if !it.locked {
                        let tl = self.world_to_screen(pos2(it.x, it.y));
                        let r = Rect::from_min_size(tl, vec2(it.w * self.vp.zoom, it.h * self.vp.zoom)).expand(2.0);
                        let is_line = it.r#type == "separator" || it.r#type == "arrow";
                        let text = is_textual(it);
                        if over_plus.is_some() {
                        } else if let Some(h) = hit_resize_handle(r, it.rotation, pos, is_line).filter(|h| !text || h.sx_sy().0 != 0.0) {
                            hover_handle = Some((it.id.clone(), h));
                        } else if !is_line && it.r#type != "section" {
                            if let Some(base_ang) = hit_rotate_zone(r, it.rotation, pos) {
                                hover_rot = Some((it.id.clone(), base_ang, it.rotation));
                            }
                        }
                    }
                }
            }
        }

        if self.interaction.is_none() && in_canvas {
            if over_plus.is_some() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            } else if zooming {
            } else if space_held || self.tool == Tool::Pan {
                ctx.set_cursor_icon(CursorIcon::Grab);
            } else if self.has_tools() && self.tool != Tool::Select {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            } else if let Some((_, h)) = hover_handle {
                if let Some(it) = self.active_board().items.iter().find(|i| i.id == self.selected[0]) {
                    ctx.set_cursor_icon(h.resize_cursor(it.rotation));
                }
            } else if let Some((_, base_ang, item_rot)) = hover_rot {
                if let Some(pos) = ptr_pos {
                    *custom_rot_cursor = Some((pos, base_ang + item_rot));
                }
            }
        }

        if self.interaction.is_none() && in_canvas && !inking && !zooming {
            self.hovered_id = ptr_pos
                .and_then(|pos| hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos), ink::REACH / self.vp.zoom))
                .map(|i| i.id.clone());
        } else if !in_canvas || inking || zooming {
            self.hovered_id = None;
        }

        if in_canvas && !stroking && (primary_pressed || middle_pressed) {
            self.popup = None;
            if let Some(pos) = ptr_pos {
                if zooming && primary_pressed {
                    self.interaction = Some(Interaction::Zoom { at: pos, last: pos.x, moved: false });
                } else if middle_pressed || space_held || self.tool == Tool::Pan {
                    self.vp_target = None;
                    self.interaction = Some(Interaction::Pan {
                        start_screen: pos,
                        orig_vp: (self.vp.x, self.vp.y),
                    });
                } else if inking {
                    self.start_ink(ctx, pos);
                } else if primary_pressed {
                    let mut handled_special = false;
                    if let Some((note, side)) = plus.as_ref().map(|x| &x.0).zip(over_plus) {
                        self.add_adjacent_note(ctx, note, side as u8);
                        handled_special = true;
                    }
                    if self.has_tools() && self.tool == Tool::Arrow {
                        if let Some(ref hid) = self.hovered_id.clone() {
                            if let Some(target) = self.active_board().items.iter().find(|i| &i.id == hid && !matches!(i.r#type.as_str(), "arrow" | "separator" | "stroke")).cloned() {
                                for side in 0..4u8 {
                                    let (ap, norm) = item_anchor_world(&target, side);
                                    let sp = self.world_to_screen(ap) + norm * 16.0;
                                    if (pos - sp).length() <= 11.0 {
                                        self.quick_spawn_connected(&target, side);
                                        handled_special = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if !handled_special && self.selected.len() == 1 && self.editing_id.is_none() {
                        if let Some(it) = self.active_board().items.iter().find(|i| i.id == self.selected[0] && i.r#type == "arrow" && !i.locked).cloned() {
                            let (wa, _, wb, _) = arrow_endpoints_world(&self.active_board().items, &it);
                            if (pos - self.world_to_screen(wa)).length() <= 9.0 {
                                self.interaction = Some(Interaction::ConnectorEnd { item_id: it.id, is_start: true, from: pos, moved: false });
                                handled_special = true;
                            } else if (pos - self.world_to_screen(wb)).length() <= 9.0 {
                                self.interaction = Some(Interaction::ConnectorEnd { item_id: it.id, is_start: false, from: pos, moved: false });
                                handled_special = true;
                            }
                        }
                    }
                    if !handled_special {
                        let toggle_sec_id = self.active_board().items.iter().rev().find_map(|it| {
                            if it.r#type != "section" { return None; }
                            let sr = Rect::from_min_size(self.world_to_screen(pos2(it.x, it.y)), vec2(it.w * self.vp.zoom, it.h * self.vp.zoom));
                            if section_collapse_rect(sr).expand(3.0).contains(pos) {
                                Some(it.id.clone())
                            } else {
                                None
                            }
                        });
                        if let Some(sid) = toggle_sec_id {
                            self.push_undo();
                            if let Some(sec) = self.active_board_mut().items.iter_mut().find(|i| i.id == sid) {
                                sec.collapsed = !sec.collapsed;
                            }
                            self.schedule_save();
                            handled_special = true;
                        }
                    }
                    if handled_special {
                    } else if let Some((id, base_ang, orig_rot)) = hover_rot {
                        if let Some(it) = self.active_board().items.iter().find(|i| i.id == id).cloned() {
                            let c = self.world_to_screen(pos2(it.x + it.w * 0.5, it.y + it.h * 0.5));
                            self.interaction = Some(Interaction::Rotate {
                                from: pos,
                                moved: false,
                                item_id: id,
                                side_base_angle: base_ang,
                                center_screen: c,
                                start_angle: (pos.y - c.y).atan2(pos.x - c.x),
                                orig_rot,
                            });
                        }
                    } else if let Some((id, handle)) = hover_handle {
                        if let Some(it) = self.active_board().items.iter().find(|i| i.id == id).cloned() {
                            let corner = handle.sx_sy().0 != 0.0 && handle.sx_sy().1 != 0.0;
                            self.interaction = Some(Interaction::Resize {
                                from: pos,
                                moved: false,
                                handle,
                                item_id: id,
                                start_world: self.screen_to_world(pos),
                                orig: (it.x, it.y, it.w, it.h, it.rotation),
                                aspect: it.w / it.h.max(1.0),
                                keep_aspect: it.r#type == "image" || (ink::is_stroke(&it) && corner),
                                orig_font: if ink::is_stroke(&it) { ink::width_of(&it) } else { base_font(&it) },
                            });
                        }
                    } else if self.has_tools() && self.tool != Tool::Select {
                        let sw = self.screen_to_world(pos);
                        self.interaction = Some(Interaction::Draw {
                            tool: self.tool,
                            start_world: sw,
                            cur_world: sw,
                            start_screen: pos,
                        });
                    } else if let Some(hx) = self.hit_image_swatch(sorted_idx, pos) {
                        self.copy_text(&hx, &format!("Copied {hx}"));
                    } else if let Some(hit_id) = hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos), ink::REACH / self.vp.zoom).map(|i| i.id.clone()) {
                        if shift {
                            self.toggle_selected(&hit_id, ctrl);
                        } else if ctrl {
                            self.selected = vec![hit_id.clone()];
                            self.alone = Some(hit_id);
                        } else {
                            if !self.selected.contains(&hit_id) {
                                self.selected = vec![hit_id.clone()];
                            }
                            if self.alone.as_ref() != Some(&hit_id) {
                                self.alone = None;
                                self.whole_groups();
                            }
                        }
                        let drag_set = self.with_contents(&self.selected, false);
                        let drag_items: Vec<DragItem> = self
                            .active_board()
                            .items
                            .iter()
                            .filter(|i| drag_set.contains(&i.id) && !i.locked)
                            .map(|i| DragItem {
                                id: i.id.clone(),
                                orig_x: i.x,
                                orig_y: i.y,
                                w: i.w,
                                h: i.h,
                            })
                            .collect();
                        if !drag_items.is_empty() {
                            let others: Vec<Rect> = self
                                .active_board()
                                .items
                                .iter()
                                .filter(|i| !drag_set.contains(&i.id))
                                .map(|i| Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h)))
                                .collect();
                            self.interaction = Some(Interaction::Drag {
                                start_world: self.screen_to_world(pos),
                                moved: false,
                                items: drag_items,
                                others,
                            });
                        }
                    } else {
                        if !shift {
                            self.selected.clear();
                        }
                        self.interaction = Some(Interaction::Marquee {
                            start_screen: pos,
                            start_world: self.screen_to_world(pos),
                        });
                    }
                }
            }
        }

        if let Some(pos) = ptr_pos {
            let mut active = self.interaction.take();
            if let Some(
                Interaction::Rotate { from, moved, .. } | Interaction::Resize { from, moved, .. } | Interaction::ConnectorEnd { from, moved, .. },
            ) = &mut active
            {
                if !*moved && *from != pos {
                    *moved = true;
                    self.push_undo();
                }
            }
            match &mut active {
                Some(
                    Interaction::Rotate { moved: false, .. }
                    | Interaction::Resize { moved: false, .. }
                    | Interaction::ConnectorEnd { moved: false, .. },
                ) => {}
                Some(Interaction::Pan { start_screen, orig_vp }) => {
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                    self.vp.x = orig_vp.0 + (pos.x - start_screen.x);
                    self.vp.y = orig_vp.1 + (pos.y - start_screen.y);
                }
                Some(Interaction::Drag {
                    start_world,
                    moved,
                    items,
                    others,
                }) => {
                    let cur = self.screen_to_world(pos);
                    let mut dx = cur.x - start_world.x;
                    let mut dy = cur.y - start_world.y;
                    if !*moved && vec2(dx, dy).length() * self.vp.zoom > 3.0 {
                        *moved = true;
                        self.picker = None;
                        if alt {
                            self.drag_copies(items, others);
                        } else {
                            self.push_undo();
                        }
                    }
                    if *moved {
                        self.snap_guides.clear();
                        if shift {
                            let along = Vec2::angled((dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4);
                            let d = along * along.dot(vec2(dx, dy));
                            (dx, dy) = (d.x, d.y);
                        } else if self.state.settings.snap_enabled && !others.is_empty() && !ctrl {
                            let (mut min_x, mut min_y, mut max_x, mut max_y) =
                                (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
                            for it in items.iter() {
                                min_x = min_x.min(it.orig_x + dx);
                                min_y = min_y.min(it.orig_y + dy);
                                max_x = max_x.max(it.orig_x + dx + it.w);
                                max_y = max_y.max(it.orig_y + dy + it.h);
                            }
                            let (sdx, sdy, guides) = compute_snap(
                                Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y)),
                                others,
                                7.0 / self.vp.zoom,
                            );
                            dx += sdx;
                            dy += sdy;
                            self.snap_guides = guides;
                        }
                        let rx = dx.round();
                        let ry = dy.round();
                        let b = self.active_board_mut();
                        for di in items.iter() {
                            if let Some(it) = b.items.iter_mut().find(|x| x.id == di.id) {
                                it.x = di.orig_x + rx;
                                it.y = di.orig_y + ry;
                            }
                        }
                    }
                }
                Some(Interaction::Rotate {
                    item_id,
                    side_base_angle,
                    center_screen,
                    start_angle,
                    orig_rot,
                    ..
                }) => {
                    let cur_ang = (pos.y - center_screen.y).atan2(pos.x - center_screen.x);
                    let mut raw = *orig_rot + (cur_ang - *start_angle).to_degrees();
                    if shift {
                        raw = (raw / 15.0).round() * 15.0;
                    } else {
                        let norm = normalize_angle(raw);
                        for snap in [-180.0_f32, -90.0, 0.0, 90.0, 180.0] {
                            if (norm - snap).abs() <= 3.0 {
                                raw = snap;
                                break;
                            }
                        }
                    }
                    let deg = normalize_angle(raw);
                    if let Some(it) = self.active_board_mut().items.iter_mut().find(|x| &x.id == item_id) {
                        it.rotation = deg;
                    }
                    *custom_rot_cursor = Some((pos, *side_base_angle + deg));
                }
                Some(Interaction::Resize {
                    handle,
                    item_id,
                    start_world,
                    orig,
                    aspect,
                    keep_aspect,
                    orig_font,
                    ..
                }) => {
                    let cur = self.screen_to_world(pos);
                    let dx = cur.x - start_world.x;
                    let dy = cur.y - start_world.y;
                    let (ox, oy, ow, oh, orot) = *orig;
                    let (sin, cos) = orot.to_radians().sin_cos();
                    let ldx = dx * cos + dy * sin;
                    let ldy = -dx * sin + dy * cos;
                    let (sx, sy) = handle.sx_sy();
                    let (min_w, min_h) = (ow.clamp(1.0, 32.0), oh.clamp(1.0, 24.0));
                    let lock = if *keep_aspect { !shift } else { shift };
                    let (ldx, ldy) = if alt { (ldx * 2.0, ldy * 2.0) } else { (ldx, ldy) };

                    let mut nw = if sx != 0.0 { (ow + sx * ldx).max(min_w) } else { ow };
                    let mut nh = if sy != 0.0 { (oh + sy * ldy).max(min_h) } else { oh };
                    if lock {
                        if sx == 0.0 {
                            nw = (nh * *aspect).max(min_w);
                            nh = nw / *aspect;
                        } else if sy == 0.0 {
                            nh = (nw / *aspect).max(min_h);
                            nw = nh * *aspect;
                        } else {
                            let s = (nw / ow).max(nh / oh).max(min_w / ow).max(min_h / oh);
                            nw = ow * s;
                            nh = oh * s;
                        }
                    }
                    let mut fitted = self.active_board().items.iter().find(|x| &x.id == item_id).cloned();
                    if let Some(it) = fitted.as_mut().filter(|i| is_textual(i) || i.r#type == "sticky") {
                        if it.r#type == "sticky" {
                            (it.w, it.h, it.min_h) = (nw, nh, Some(nh));
                        } else if sy == 0.0 {
                            (it.w, it.auto_width) = (nw, false);
                        } else {
                            let k = ((ow + sx * ldx) / ow).max((oh + sy * ldy) / oh).clamp(2.0 / *orig_font, 400.0 / *orig_font);
                            it.font_size = Some(*orig_font * k);
                            it.w = ow * k;
                        }
                        fit_text(it, ctx);
                        (nw, nh) = (it.w, it.h);
                    }
                    let side = if alt { 0.0 } else { 0.5 };
                    let dlx = sx * (nw - ow) * side;
                    let dly = sy * (nh - oh) * side;
                    let ncx = (ox + ow * 0.5) + dlx * cos - dly * sin;
                    let ncy = (oy + oh * 0.5) + dlx * sin + dly * cos;
                    if let Some(it) = self.active_board_mut().items.iter_mut().find(|x| &x.id == item_id) {
                        if let Some(f) = &fitted {
                            (it.auto_width, it.font_size, it.min_h) = (f.auto_width, f.font_size, f.min_h);
                        }
                        if ink::is_stroke(it) {
                            (it.x, it.y, it.w, it.h) = (ncx - nw * 0.5, ncy - nh * 0.5, nw, nh);
                            it.thickness = Some(if lock { *orig_font * nw / ow } else { *orig_font });
                        } else {
                            it.x = (ncx - nw * 0.5).round();
                            it.y = (ncy - nh * 0.5).round();
                            it.w = nw.round();
                            it.h = nh.round();
                        }
                    }
                    ctx.set_cursor_icon(handle.resize_cursor(orot));
                }
                Some(Interaction::Draw { cur_world, .. }) => {
                    *cur_world = self.screen_to_world(pos);
                }
                Some(Interaction::ConnectorEnd { item_id, is_start, .. }) => {
                    let wp = self.screen_to_world(pos);
                    let max_d = 32.0 / self.vp.zoom;
                    let snap = nearest_connector_anchor(&self.active_board().items, wp, max_d, None);
                    if let Some(it) = self.active_board_mut().items.iter_mut().find(|x| x.id == *item_id) {
                        if let Some((tid, side, ap)) = snap {
                            if *is_start {
                                it.start_item_id = Some(tid);
                                it.start_side = Some(side);
                            } else {
                                it.end_item_id = Some(tid);
                                it.end_side = Some(side);
                            }
                            let _ = ap;
                        } else if *is_start {
                            it.start_item_id = None;
                            it.start_side = None;
                            it.x1 = Some(((wp.x - it.x) / it.w.max(1.0)).clamp(-20.0, 20.0));
                            it.y1 = Some(((wp.y - it.y) / it.h.max(1.0)).clamp(-20.0, 20.0));
                        } else {
                            it.end_item_id = None;
                            it.end_side = None;
                            it.x2 = Some(((wp.x - it.x) / it.w.max(1.0)).clamp(-20.0, 20.0));
                            it.y2 = Some(((wp.y - it.y) / it.h.max(1.0)).clamp(-20.0, 20.0));
                        }
                    }
                }
                Some(now @ (Interaction::Ink { .. } | Interaction::Erase { .. })) => self.move_ink(ctx, now),
                Some(Interaction::Zoom { at, last, moved }) => {
                    *moved |= (pos.x - at.x).abs() > 3.0;
                    if *moved {
                        self.scrub_zoom(*at, ((pos.x - *last) * 0.01).exp());
                        *last = pos.x;
                    }
                }
                Some(Interaction::Marquee { .. }) => {}
                None => {}
            }
            self.interaction = active;
        }

        let pan_released = !primary_down && !middle_down && matches!(self.interaction, Some(Interaction::Pan { .. }));
        if pan_released || primary_released || (!primary_down && matches!(self.interaction, Some(Interaction::Drag { .. } | Interaction::Resize { .. } | Interaction::Rotate { .. } | Interaction::Draw { .. } | Interaction::Marquee { .. } | Interaction::ConnectorEnd { .. } | Interaction::Ink { .. } | Interaction::Erase { .. } | Interaction::Zoom { .. }))) {
            if let Some(done) = self.interaction.take() {
                self.snap_guides.clear();
                match done {
                    Interaction::Pan { .. } => {
                        self.sync_vp_to_board();
                        self.schedule_view_save();
                    }
                    Interaction::Zoom { at, moved, .. } => {
                        if !moved {
                            self.zoom_at(at, if alt { 1.0 / 1.5 } else { 1.5 });
                        }
                    }
                    Interaction::Drag { moved, items, .. } if moved => {
                        self.schedule_save();
                        let ids: Vec<String> = items.into_iter().map(|d| d.id).collect();
                        self.show_landing(&ids);
                    }
                    Interaction::Drag { .. } => {
                        if let Some(at) = ptr_pos.filter(|_| !shift && primary_released) {
                            let again = |i: &egui::InputState| double_clicked || i.pointer.button_triple_clicked(egui::PointerButton::Primary);
                            self.item_clicked(at, ctx.input(again));
                            if !ctrl && self.editing_id.is_none() {
                                self.alone = None;
                                self.whole_groups();
                            }
                        }
                    }
                    Interaction::Resize { moved, .. } | Interaction::Rotate { moved, .. } | Interaction::ConnectorEnd { moved, .. } => {
                        if moved {
                            self.schedule_save();
                        }
                    }
                    Interaction::Draw {
                        tool,
                        start_world,
                        cur_world,
                        start_screen,
                    } => {
                        let dist = ptr_pos
                            .map(|p| (p - start_screen).length())
                            .unwrap_or(0.0);
                        if dist >= 10.0 {
                            self.create_tool_item_from_drag(tool, start_world, cur_world, shift);
                        } else {
                            self.create_tool_item_at(tool, start_world);
                        }
                    }
                    done @ (Interaction::Ink { .. } | Interaction::Erase { .. }) => self.finish_ink(done, shift),
                    Interaction::Marquee { start_world, .. } => {
                        if let Some(p) = ptr_pos {
                            let end_w = self.screen_to_world(p);
                            let box_r = Rect::from_two_pos(start_world, end_w);
                            if box_r.width() > 4.0 || box_r.height() > 4.0 {
                                let hits: Vec<String> = self
                                    .active_board()
                                    .items
                                    .iter()
                                    .filter(|i| box_r.intersects(Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h))))
                                    .map(|i| i.id.clone())
                                    .collect();
                                if shift {
                                    for h in hits {
                                        if !self.selected.contains(&h) {
                                            self.selected.push(h);
                                        }
                                    }
                                } else {
                                    self.selected = hits;
                                }
                                if !ctrl {
                                    self.whole_groups();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct GridLook {
    pub line: f32,
    pub dot: f32,
    pub spread: f32,
}

impl GridLook {
    pub fn on(ppp: f32, monitor_px: Option<Vec2>) -> Self {
        let k = monitor_px.map_or(0.0, |s| s.min_elem() / 1080.0).clamp(0.0, 4.0).max(ppp);
        Self { line: (1.33 * k).round().max(1.0) / ppp, dot: 1.25 * k / ppp, spread: k / ppp }
    }
}

pub(super) fn swatch_label_tops(top: f32, bottom: f32, name_h: f32, hex_h: f32) -> (Option<f32>, Option<f32>) {
    let room = bottom - top;
    if name_h + hex_h <= room {
        let gap = ((room - name_h - hex_h) / 3.0).min(3.0);
        let y = top + (room - name_h - gap - hex_h) * 0.5;
        (Some(y), Some(y + name_h + gap))
    } else if name_h <= room {
        (Some(top + (room - name_h) * 0.5), None)
    } else {
        (None, None)
    }
}
