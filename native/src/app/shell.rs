use super::*;

pub(super) const OPACITY_IN_BAR: f32 = 1360.0;

/// A filled button of the top bar, as wide as `take` makes it.
fn labelled_btn(ui: &egui::Ui, p: &Painter, id: &str, icon: Icon, label: &str, take: impl FnOnce(f32) -> Rect, on: bool, tip: &str) -> bool {
    let ctx = ui.ctx();
    let g = p.layout_no_wrap(label.into(), ty::body(), Color32::PLACEHOLDER);
    let r = take(g.size().x + 40.0);
    let resp = ui.interact(r, Id::new(id), Sense::click());
    let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let at = ease(ctx, resp.id.with("act"), on, T_STATE);
    let pt = press(ctx, resp.id, resp.is_pointer_button_down_on());
    let br = r.shrink(pt * 1.2);
    p.rect_filled(br, R_SM, lerp_color(th().button, th().button_hover, ht.max(at)));
    let c = pos2(r.left() + 16.0, r.center().y);
    let col = lerp_color(th().text, th().accent_bright, at);
    if matches!(icon, Icon::Plus) {
        let a = at * std::f32::consts::FRAC_PI_4;
        for k in [a, a + std::f32::consts::FRAC_PI_2] {
            let d = Vec2::angled(k) * 5.0;
            p.line_segment([c - d, c + d], Stroke::new(1.5_f32, col));
        }
    } else {
        icons::draw(p, Rect::from_center_size(c, Vec2::splat(16.0)), icon, col);
    }
    p.galley(pos2(r.left() + 29.0, r.center().y - g.size().y * 0.5), g, th().text);
    if resp.has_focus() {
        focus_ring(p, br, R_SM);
    }
    resp.on_hover_text(tip).clicked()
}

impl RefboardApp {
    pub(super) fn update_topbar_visibility(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let ptr = ctx.input(|i| i.pointer.hover_pos()).filter(|_| self.click_through.is_none());
        let menu_open = matches!(self.popup, Some(Popup::BoardMenu | Popup::AddMenu | Popup::WindowMenu { .. }));
        let in_top_trigger = ptr
            .map(|p| p.y <= 14.0 || (self.topbar_visible && p.y <= TOPBAR_H + 10.0))
            .unwrap_or(false);

        if (self.state.settings.pin_topbar && !self.panels_hidden)
            || in_top_trigger
            || menu_open
            || self.topbar_dragging_opacity
            || now < self.launch_peek_until
        {
            self.topbar_visible = true;
            self.topbar_last_active = now;
        } else if self.topbar_visible && now.duration_since(self.topbar_last_active) > Duration::from_millis(240) {
            self.topbar_visible = false;
        }
        if !self.state.settings.pin_topbar || self.panels_hidden {
            if self.topbar_visible && now < self.launch_peek_until {
                ctx.request_repaint_after(Duration::from_millis(100));
            } else if self.topbar_visible && !in_top_trigger && !menu_open && !self.topbar_dragging_opacity {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }
    }

    pub(super) fn draw_topbar(&mut self, ctx: &egui::Context, anim: f32) {
        if anim <= 0.01 {
            return;
        }
        let sr = ctx.screen_rect();
        let bar_at = pos2(sr.left(), sr.top() - TOPBAR_H * (1.0 - anim));

        egui::Area::new(Id::new("refboard_topbar_area"))
            .order(Order::Foreground)
            .fixed_pos(bar_at)
            .constrain(false)
            .show(ctx, |ui| {
                let (bar, _) = ui.allocate_exact_size(vec2(sr.width(), TOPBAR_H), Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(bar, 0.0, th().chrome);
                p.hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0_f32, th().ink(LINE)));

                let compact = bar.width() < 480.0;
                let roomy = bar.width() >= 520.0;
                // Windows keeps its own buttons this size, in the very corner
                let corner = cfg!(target_os = "windows") && bar.width() >= 760.0;
                let chip = vec2(if compact { 23.0 } else { ROW }, ROW);
                let ico = if compact { 14.0 } else { 16.0 };
                let gap = if compact { 1.0 } else { 2.0 };
                let div = if compact { 4.0 } else { 7.0 };
                let cy = bar.center().y;

                let mut rx = bar.right() - if corner { 0.0 } else if compact { 4.0 } else { 6.0 };
                let take = |rx: &mut f32, w: f32| {
                    *rx -= w;
                    let r = Rect::from_center_size(pos2(*rx + w * 0.5, cy), vec2(w, chip.y));
                    *rx -= gap;
                    r
                };
                let divider = |rx: &mut f32| {
                    *rx -= div - gap;
                    p.vline(*rx, cy - 8.0..=cy + 8.0, Stroke::new(1.0_f32, th().ink(LINE)));
                    *rx -= div;
                };
                let button = |ui: &egui::Ui, r: Rect, id: &str, icon: Icon, on: bool, tip: &str| {
                    let resp = ui.interact(r, Id::new(id), Sense::click());
                    // what belongs to the window steps back behind what works on the board
                    let quiet = matches!(id, "win_pin" | "win_menu" | "top_settings");
                    draw_icon_btn(ctx, &p, resp.id, r, icon, ico, on, resp.hovered(), if quiet { th().text_muted } else { th().text_sec });
                    resp.on_hover_text(tip).clicked()
                };
                let radius = self.window_radius();
                let window_button = |ui: &egui::Ui, rx: &mut f32, id: &str, icon: Icon, tip: &str| {
                    let r = if corner {
                        *rx -= 40.0;
                        Rect::from_min_size(pos2(*rx, bar.top()), vec2(40.0, bar.height() - 1.0))
                    } else {
                        take(rx, chip.x)
                    };
                    let resp = ui.interact(r, Id::new(id), Sense::click());
                    let (close, on) = (id == "win_close", resp.hovered() || resp.has_focus());
                    let ht = ease(ctx, resp.id.with("hov"), on, T_HOVER);
                    let round = match (corner, close) {
                        (true, true) => CornerRadius { ne: radius.ne, ..CornerRadius::ZERO },
                        (true, false) => CornerRadius::ZERO,
                        _ => CornerRadius::same(R_SM as u8),
                    };
                    p.rect_filled(r, round, if close { th().danger.gamma_multiply(ht) } else { th().ink((HOVER as f32 * ht) as u8) });
                    let lit = if close { on_color(th().danger) } else { th().text };
                    let size = if corner { 14.0 } else { ico - 1.0 };
                    icons::draw(&p, Rect::from_center_size(r.center(), Vec2::splat(size)), icon, lerp_color(th().text_muted, lit, ht));
                    if resp.has_focus() {
                        focus_ring(&p, r, R_XS);
                    }
                    resp.on_hover_text(tip).clicked()
                };

                let what = if self.closes_to_tray() { "Close. Refboard stays in the tray" } else { "Close" };
                if window_button(ui, &mut rx, "win_close", Icon::WinClose, what) {
                    self.close_window(ctx);
                }
                let what = if self.full_screen {
                    tip("full_screen", "Exit full screen")
                } else if self.maximized {
                    "Restore".into()
                } else {
                    "Maximize".into()
                };
                if window_button(ui, &mut rx, "win_max", Icon::WinMax, &what) {
                    if self.full_screen {
                        self.toggle_full_screen(ctx);
                    } else {
                        self.maximized = !self.maximized;
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                    }
                }
                if window_button(ui, &mut rx, "win_min", Icon::WinMin, "Minimize") {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                rx -= if corner { 8.0 } else { 0.0 };
                if roomy {
                    let r = take(&mut rx, chip.x);
                    let what = if self.always_on_top { "On top of other windows. Click to stop" } else { "Keep on top of other windows" };
                    if button(ui, r, "win_pin", Icon::Pin, self.always_on_top, &tip("pin", what)) {
                        self.toggle_pin(ctx);
                    }
                }
                let r = take(&mut rx, chip.x);
                let win_open = matches!(self.popup, Some(Popup::WindowMenu { .. }));
                if button(ui, r, "win_menu", Icon::PanelTop, win_open, "Window: opacity, on top, click-through") {
                    self.popup_opened_at = Instant::now();
                    self.popup = if win_open { None } else { Some(Popup::WindowMenu { right: r.right() }) };
                }
                let r = take(&mut rx, chip.x);
                if button(ui, r, "top_settings", Icon::Settings, matches!(self.modal, Some(Modal::Settings)), &tip("settings", "")) {
                    self.run_actions(ctx, ["settings"]);
                }
                divider(&mut rx);

                let r = take(&mut rx, chip.x);
                let what = if self.inspector_open { "Hide properties" } else { "Properties of the board or selection" };
                if button(ui, r, "top_insp", Icon::Sidebar, self.inspector_open, &tip("insp", what)) {
                    self.run_actions(ctx, ["insp"]);
                }
                let add_open = matches!(self.popup, Some(Popup::AddMenu));
                let add_tip = "Add images, links, notes and more";
                let apart = if bar.width() >= 1000.0 { 4.0 } else { 0.0 };
                rx -= apart;
                let add = if bar.width() >= 860.0 {
                    labelled_btn(ui, &p, "top_add", Icon::Plus, "Add", |w| take(&mut rx, w), add_open, add_tip)
                } else {
                    let r = take(&mut rx, chip.x);
                    button(ui, r, "top_add", Icon::Plus, add_open, add_tip)
                };
                if add {
                    self.popup_opened_at = Instant::now();
                    self.popup = if add_open { None } else { Some(Popup::AddMenu) };
                }
                rx -= apart;
                let what = tip("pack", "Tidy up the board, or the selected items");
                let arrange = if bar.width() >= 1280.0 {
                    labelled_btn(ui, &p, "top_arrange", Icon::AutoArrange, "Auto-arrange", |w| take(&mut rx, w), false, &what)
                } else {
                    let r = take(&mut rx, chip.x);
                    button(ui, r, "top_arrange", Icon::AutoArrange, false, &what)
                };
                if arrange {
                    self.auto_arrange();
                }
                if roomy {
                    let r = take(&mut rx, chip.x);
                    if button(ui, r, "top_eyedropper", Icon::Eyedropper, self.eyedropper.is_some(), &tip("eyedropper", "")) {
                        self.toggle_eyedropper();
                    }
                }
                if bar.width() >= OPACITY_IN_BAR {
                    rx -= 8.0;
                    let r = take(&mut rx, 88.0);
                    self.opacity_slider(ui, &p, r);
                    rx -= 8.0;
                }

                let mut b_left = bar.left() + if compact { 5.0 } else { 8.0 };
                if roomy {
                    let r = Rect::from_center_size(pos2(b_left + 14.0, cy), Vec2::splat(ROW));
                    let resp = ui.interact(r, Id::new("top_home"), Sense::click());
                    let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
                    p.rect_filled(r, R_SM, th().ink((HOVER as f32 * ht) as u8));
                    crate::brand::mark(&p, Rect::from_center_size(r.center(), Vec2::splat(18.0)), 1.0);
                    if resp.has_focus() {
                        focus_ring(&p, r, R_SM);
                    }
                    if resp.on_hover_text(tip("boards", "")).clicked() {
                        self.run_actions(ctx, ["boards"]);
                    }
                    b_left = r.right() + 2.0;
                }

                // in the middle of the window while the sides leave it room
                const TAB_W: f32 = 110.0;
                let pad = 2.0;
                let used = b_left + self.board_selector_width(&p) + 8.0 + chip.x;
                let named = rx - used >= TAB_W * 3.0 + pad * 2.0 + 24.0;
                let tab_w = if named { TAB_W } else { chip.x };
                let views_w = tab_w * 3.0 + pad * 2.0;
                let last = rx - if compact { 2.0 } else { 10.0 } - views_w;
                let x = (bar.center().x - views_w * 0.5).max(used + 12.0).min(last);
                let r = Rect::from_min_size(pos2(x, cy - chip.y * 0.5), vec2(views_w, chip.y));
                self.view_tabs(ui, &p, r, tab_w, pad, named, ico);
                let tabs = r;
                let mut b_right = self.board_selector(ui, &p, bar, b_left, tabs.left() - 4.0);

                let free = tabs.left() - b_right;
                let full = free >= 270.0;
                if full || free >= chip.x + 20.0 && roomy {
                    let w = if full { 178.0 } else { chip.x };
                    let r = Rect::from_center_size(pos2(b_right + 8.0 + w * 0.5, cy), vec2(w, chip.y));
                    let resp = ui.interact(r, Id::new("top_find"), Sense::click());
                    let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
                    let col = lerp_color(th().text_sec, th().text, ht);
                    let g = Rect::from_center_size(pos2(r.left() + 14.0, cy), Vec2::splat(ico));
                    if full {
                        p.rect_filled(r, R_SM, th().well);
                        p.text(pos2(r.left() + 29.0, cy), Align2::LEFT_CENTER, "Find anything", ty::body(), col);
                    } else {
                        p.rect_filled(r, R_SM, th().ink((HOVER as f32 * ht) as u8));
                    }
                    paint_search(&p, g, col);
                    if resp.has_focus() {
                        focus_ring(&p, r, R_SM);
                    }
                    if resp.on_hover_text(tip("palette", "Find any action, board, note or image")).clicked() {
                        self.run_actions(ctx, ["palette"]);
                    }
                    b_right = r.right();
                }

                for (n, (dl, dr)) in [(b_right + 6.0, tabs.left() - 4.0), (tabs.right() + 4.0, rx - 4.0)].into_iter().enumerate() {
                    if dr <= dl + 8.0 {
                        continue;
                    }
                    let top = if self.maximized { bar.top() } else { bar.top() + 5.0 };
                    let area = Rect::from_min_max(pos2(dl, top), pos2(dr, bar.bottom()));
                    let resp = ui.interact(area, Id::new(("topbar_drag", n)), Sense::click_and_drag());
                    if resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if resp.double_clicked() {
                        self.maximized = !self.maximized;
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                    }
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn view_tabs(&mut self, ui: &egui::Ui, p: &Painter, r: Rect, tab_w: f32, pad: f32, named: bool, ico: f32) {
        let ctx = ui.ctx();
        p.rect_filled(r, R_SM, th().well);
        let tab = |i: f32| Rect::from_min_size(r.min + vec2(pad + i * tab_w, pad), vec2(tab_w, r.height() - pad * 2.0));
        let cover = slide_thumb(p, Id::new("tab_slide"), Some(self.workspace as usize), 3, tab);
        for (n, (ws, icon, id, act, label, what)) in [
            (Workspace::Reference, Icon::Canvas, "tab_ref", "ws_ref", "Reference", "Reference: only your images, no tools in the way"),
            (Workspace::Moodboard, Icon::Moodboard, "tab_mood", "ws_mood", "Moodboard", "Moodboard: tools for notes, text, swatches and frames"),
            (Workspace::Whiteboard, Icon::Whiteboard, "tab_white", "ws_white", "Whiteboard", "Whiteboard: tools to draw and explain"),
        ]
        .into_iter()
        .enumerate()
        {
            let i = n as f32;
            let on = self.workspace == ws;
            let resp = ui.interact(tab(i), Id::new(id), Sense::click());
            let at = ease(ctx, resp.id.with("act"), on, T_STATE);
            let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
            let pt = press(ctx, resp.id, !on && resp.is_pointer_button_down_on());
            let word = lerp_color(th().faint(ht), th().text, cover[n]);
            // only the chosen one turns yellow, not the one the thumb passes over
            let tint = lerp_color(word, th().accent_bright, cover[n] * at);
            let c = tab(i).center();
            let g = p.layout_no_wrap(label.into(), ty::body(), Color32::PLACEHOLDER);
            // icon and word are centred as one
            let left = if named { c.x - (ico + 6.0 + g.size().x) * 0.5 } else { c.x - ico * 0.5 };
            icons::draw(p, Rect::from_center_size(pos2(left + ico * 0.5, c.y), Vec2::splat(ico * (1.0 - 0.1 * pt))), icon, tint);
            if named {
                p.galley(pos2(left + ico + 6.0, c.y - g.size().y * 0.5), g, word);
            }
            if resp.has_focus() {
                focus_ring(p, tab(i), R_XS);
            }
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, label));
            if resp.on_hover_text(tip(act, what)).clicked() {
                self.open_view(ws);
            }
        }
    }

    pub(super) fn opacity_slider(&mut self, ui: &egui::Ui, p: &Painter, r: Rect) {
        let ctx = ui.ctx();
        let resp = ui.interact(r, Id::new("opacity_slider"), Sense::click_and_drag()).on_hover_text(format!(
            "See-through window: {}%. Double-click for 100%.",
            (self.state.settings.canvas_opacity * 100.0).round() as i32
        ));
        let track = Rect::from_center_size(r.center(), vec2(r.width(), 20.0));
        let (x0, x1) = (track.left() + 7.0, track.right() - 7.0);
        let mut set = None;
        if resp.double_clicked() {
            set = Some(1.0);
            self.show_toast("Opacity reset to 100%", false);
        } else if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                set = Some(0.15 + ((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0) * 0.85);
            }
        } else if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.5 {
                set = Some((self.state.settings.canvas_opacity + 0.05 * scroll.signum()).clamp(0.15, 1.0));
            }
        }
        if let Some(op) = set {
            self.state.settings.canvas_opacity = op;
            win32::set_window_opacity(self.hwnd, op);
            if !resp.dragged() {
                self.schedule_save();
            }
        }
        if self.topbar_dragging_opacity && !resp.dragged() {
            self.schedule_save();
        }
        self.topbar_dragging_opacity = resp.dragged();

        let frac = ((self.state.settings.canvas_opacity - 0.15) / 0.85).clamp(0.0, 1.0);
        let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.dragged(), T_HOVER);
        paint_slider(p, track, frac, 6.0 + ht, resp.has_focus());
    }

    fn board_selector_width(&self, p: &Painter) -> f32 {
        let g = p.layout_no_wrap(self.active_board().name.clone(), ty::label(), Color32::PLACEHOLDER);
        g.size().x.min(180.0) + 32.0
    }

    fn board_selector(&mut self, ui: &egui::Ui, p: &Painter, bar: Rect, left: f32, limit: f32) -> f32 {
        let ctx = ui.ctx();
        let name = self.active_board().name.clone();
        let room = (limit - left - 4.0).max(0.0);
        if room < 24.0 {
            return left;
        }
        let named = room >= 46.0;
        let want = self.board_selector_width(p);
        let w = if named { want.min(room) } else { 24.0 };
        let r = Rect::from_center_size(pos2(left + w * 0.5, bar.center().y), vec2(w, ROW));
        let mut resp = ui.interact(r, Id::new("board_sel_btn"), Sense::click());
        if !matches!(self.popup, Some(Popup::BoardMenu)) {
            resp = resp.on_hover_text(if want > w { format!("{name}: switch or manage boards") } else { "Switch or manage boards".into() });
        }
        let open = matches!(self.popup, Some(Popup::BoardMenu));
        let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus() || open, T_HOVER);
        let turn = ease(ctx, resp.id.with("open"), open, T_STATE);
        p.rect_filled(r, R_SM, th().ink((HOVER as f32 * ht) as u8));
        if resp.has_focus() {
            focus_ring(p, r, R_SM);
        }
        if named {
            paint_text_truncated(
                &p.with_clip_rect(r.intersect(p.clip_rect())),
                pos2(r.left() + 9.0, r.center().y),
                Align2::LEFT_CENTER,
                &name,
                ty::label(),
                th().text,
                (r.width() - 30.0).max(0.0),
            );
        }
        let c = if named { pos2(r.right() - 12.0, r.center().y) } else { r.center() };
        let h = 6.0 * (1.0 - 2.0 * turn);
        icons::draw(
            p,
            Rect::from_min_max(c - vec2(6.0, h), c + vec2(6.0, h)),
            Icon::ChevronDown,
            lerp_color(th().text_muted, th().text, ht * 0.7),
        );
        if resp.clicked() {
            self.popup_opened_at = Instant::now();
            self.popup = if open { None } else { Some(Popup::BoardMenu) };
        }
        r.right()
    }

    pub(super) fn draw_tool_rail(&mut self, ctx: &egui::Context, top_pad: f32, anim: f32) {
        if anim <= 0.01 {
            return;
        }
        // the tools as in the toolbar of an Adobe program, a divider before each inner list
        const DRAW: [&[(Tool, &str)]; 4] = [
            &[(Tool::Select, "t_select")],
            &[(Tool::Brush, "t_brush"), (Tool::Highlighter, "t_highlighter"), (Tool::Eraser, "t_eraser")],
            &[(Tool::Text, "t_text"), (Tool::Sticky, "t_sticky"), (Tool::Shape, "t_shape_group")],
            &[(Tool::Pan, "t_pan"), (Tool::Zoom, "t_zoom")],
        ];
        const COLLECT: [&[(Tool, &str)]; 4] = [
            &[(Tool::Select, "t_select")],
            &[(Tool::Section, "t_section"), (Tool::Swatch, "t_swatch")],
            &[(Tool::Text, "t_text"), (Tool::Sticky, "t_sticky"), (Tool::Shape, "t_shape_group")],
            &[(Tool::Pan, "t_pan"), (Tool::Zoom, "t_zoom")],
        ];
        if self.has_tools() && self.ink.rail != self.workspace {
            self.ink.rail = self.workspace;
            self.ink.switched = ctx.input(|i| i.time);
        }
        const PAD: f32 = 4.0;
        const DIVIDER: f32 = 9.0;
        let sr = ctx.screen_rect();
        let room = sr.height() - top_pad - 16.0 - PAD * 2.0;
        let mut parts: &[&[(Tool, &str)]] = if self.ink.rail == Workspace::Whiteboard { &DRAW } else { &COLLECT };
        let cell_for = |parts: &[&[(Tool, &str)]]| {
            let tools = parts.iter().map(|g| g.len()).sum::<usize>() as f32;
            ((room - DIVIDER * (parts.len() as f32 - 1.0)) / tools).clamp(16.0, 36.0)
        };
        // Space and the wheel do the work of the last two
        if cell_for(parts) < 24.0 {
            parts = &parts[..parts.len() - 1];
        }
        let cell = cell_for(parts);
        let mut tools: Vec<(Tool, &str, f32)> = Vec::new();
        let mut at = 0.0;
        for (n, part) in parts.iter().enumerate() {
            at += if n > 0 { DIVIDER } else { 0.0 };
            for (tool, id) in part.iter() {
                tools.push((*tool, id, at));
                at += cell;
            }
        }
        let full = spring(ctx, Id::new("rail_height"), at + PAD * 2.0);
        let since = (ctx.input(|i| i.time) - self.ink.switched) as f32;
        let fresh = (since / motion::secs(T_HOVER).max(1e-4)).clamp(0.0, 1.0);
        if fresh < 1.0 {
            ctx.request_repaint();
        }
        let size = vec2(RAIL_W - 6.0, full);
        let y = sr.top() + top_pad + ((sr.height() - top_pad - size.y) * 0.5).max(4.0);
        let x = sr.left() + 6.0 - (RAIL_W + 14.0) * (1.0 - anim);

        egui::Area::new(Id::new("refboard_rail_area"))
            .order(Order::Middle)
            .fixed_pos(pos2(x, y))
            .constrain(false)
            .show(ctx, |ui| {
                let (rail, _) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let p = ui.painter().clone();
                paint_card(&p, rail, R_MD, th().chrome);

                let btn = |off: f32| {
                    let c = pos2(rail.center().x, rail.top() + PAD + cell * 0.5 + off);
                    Rect::from_center_size(c, vec2(size.x - PAD * 2.0, cell - 2.0))
                };
                let ico = (cell * 0.46).clamp(10.0, 16.0);
                for w in tools.windows(2).filter(|w| w[1].2 - w[0].2 > cell + 1.0) {
                    let y = rail.top() + PAD + w[1].2 - DIVIDER * 0.5;
                    p.line_segment([pos2(rail.center().x - 9.0, y), pos2(rail.center().x + 9.0, y)], Stroke::new(1.0_f32, th().ink(EDGE)));
                }

                let (space, m) = ctx.input(|i| (i.key_down(Key::Space), i.modifiers));
                let held = if m.ctrl || m.command { Tool::Zoom } else { Tool::Pan };
                let shape = SHAPES.iter().any(|s| s.0 == self.tool);
                let shown = if space && self.editing_id.is_none() && tools.iter().any(|t| t.0 == held) {
                    held
                } else if shape {
                    Tool::Shape
                } else {
                    self.tool
                };
                let current = tools.iter().position(|t| t.0 == shown);
                if let Some(c) = current {
                    let pos = spring(ctx, Id::new("rail_slide"), tools[c].2 / cell) * cell;
                    paint_highlight(&p, btn(pos.clamp(0.0, at - cell)), R_SM);
                }

                for (i, (tool, id, off)) in tools.iter().enumerate() {
                    let r = btn(*off);
                    let group = *tool == Tool::Shape;
                    let (tool, name) = if group {
                        SHAPES.into_iter().find(|s| s.0 == self.shape_group_tool).unwrap_or(SHAPES[0])
                    } else {
                        (*tool, *id)
                    };
                    let icon = action(name).icon.unwrap_or(Icon::Pointer);
                    let resp = ui.interact(r, Id::new(("tool", *id)), Sense::click());
                    let ht = ease(ctx, resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
                    let at = ease(ctx, resp.id.with("act"), current == Some(i), T_STATE);
                    let pt = press(ctx, resp.id, resp.is_pointer_button_down_on());
                    p.rect_filled(r.shrink(pt), R_SM, th().ink((HOVER as f32 * ht * (1.0 - at)) as u8));
                    let col = lerp_color(lerp_color(th().text_sec, th().text, ht), th().accent_bright, at);
                    icons::draw(&p, Rect::from_center_size(r.center(), Vec2::splat(ico * (1.0 - 0.1 * pt))), icon, col.gamma_multiply(fresh));
                    if resp.has_focus() {
                        focus_ring(&p, r, R_SM);
                    }
                    if group {
                        let k = r.right_bottom() - vec2(4.0, 4.0);
                        let col = lerp_color(th().text_muted, th().text, ht.max(at));
                        p.add(egui::Shape::convex_polygon(vec![k - vec2(4.0, 0.0), k, k - vec2(0.0, 4.0)], col, Stroke::NONE));
                    }
                    let text = match *id {
                        "t_shape_group" => format!("{} (U). Right-click for more shapes", action(name).name),
                        "t_pan" => format!("{}. Double-click fits the board on screen", tip(id, "")),
                        "t_zoom" => format!("{}. Double-click for 100%", tip(id, "")),
                        "t_eraser" => format!("{}. Removes whole brush strokes", tip(id, "")),
                        _ => tip(id, ""),
                    };
                    let resp = resp.on_hover_text(text);
                    if resp.clicked() {
                        self.use_tool(tool);
                    }
                    if resp.double_clicked() {
                        match tool {
                            Tool::Pan => self.fit_on_screen(),
                            Tool::Zoom => self.reset_zoom(),
                            _ => {}
                        }
                    }
                    if group && resp.secondary_clicked() {
                        self.popup_opened_at = Instant::now();
                        self.popup = Some(Popup::ShapeToolMenu { pos: pos2(rail.right() + 6.0, r.top()) });
                    }
                }
            });
    }

    fn rail_inset(&self, ctx: &egui::Context) -> f32 {
        RAIL_W * ease(ctx, Id::new("rail_inset"), self.has_tools() && !self.panels_hidden, T_STATE)
    }

    pub(super) fn draw_context_bar(&mut self, ctx: &egui::Context, top_pad: f32) {
        // no room for both, the panel has the same buttons anyway
        let squeezed = self.inspector_open && self.canvas_rect.width() < 260.0;
        let show = !self.selected.is_empty() && !self.panels_hidden && !squeezed && self.click_through.is_none() && self.modal.is_none() && self.lightbox.is_none() && !self.tool_mode_active();
        let alpha = ease(ctx, Id::new("ctx_bar_anim"), show, T_STATE);
        let inks = self.draw_ink_bar(ctx, top_pad);
        if !show || alpha <= 0.01 {
            if inks.is_none() {
                self.context_bar_rect = Rect::NOTHING;
            }
            self.fx.track(ctx, overlays::Slot::Bar, inks);
            return;
        }
        let n = self.selected.len();
        let all_locked = self
            .active_board()
            .items
            .iter()
            .filter(|i| self.selected.contains(&i.id))
            .all(|i| i.locked);
        let can_turn = self.active_board().items.iter().any(|i| i.r#type != "section" && self.selected.contains(&i.id));
        let has_group = self
            .active_board()
            .items
            .iter()
            .any(|i| self.selected.contains(&i.id) && i.group_id.is_some());
        let single_item = if n == 1 {
            self.active_board()
                .items
                .iter()
                .find(|i| i.id == self.selected[0])
                .cloned()
        } else {
            None
        };

        let sr = ctx.screen_rect();
        let enter_dy = (1.0 - alpha) * -10.0;
        let bar_sz = if self.context_bar_rect.width() > 20.0 {
            self.context_bar_rect.size()
        } else {
            vec2(300.0, 36.0)
        };
        let inset = self.rail_inset(ctx);
        let min_x = sr.left() + 6.0 + inset;
        let max_x = (self.canvas_rect.right() - bar_sz.x - 6.0).max(min_x);
        let min_y = if self.state.settings.pin_topbar {
            TOPBAR_H + 4.0
        } else {
            sr.top() + 6.0
        };
        let max_y = (sr.bottom() - bar_sz.y - 6.0).max(min_y);

        let bar_pos = if let Some(saved) = self.context_bar_pos {
            pos2(saved.x.clamp(min_x, max_x), saved.y.clamp(min_y, max_y))
        } else {
            let def_x = (self.canvas_rect.center().x - bar_sz.x * 0.5).clamp(min_x, max_x);
            let def_y = (self.canvas_rect.top() + 10.0 + top_pad).clamp(min_y, max_y);
            pos2(def_x, def_y)
        };

        let area_resp = egui::Area::new(Id::new("context_bar_area"))
            .order(Order::Foreground)
            .fixed_pos(pos2(bar_pos.x, bar_pos.y + enter_dy))
            .constrain(false)
            .show(ctx, |ui| {
                float(ui, egui::Margin::same(4), alpha, |ui| {
                        ui.set_max_width((self.canvas_rect.right() - sr.left() - 26.0 - inset).max(120.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;

                            let (grip_r, grip_resp) = ui.allocate_exact_size(vec2(14.0, ROW), Sense::click_and_drag());
                            let grip_resp = grip_resp.on_hover_text("Drag to move this bar. Double-click puts it back");
                            if grip_resp.hovered() || grip_resp.dragged() {
                                ui.ctx().set_cursor_icon(if grip_resp.dragged() {
                                    CursorIcon::Grabbing
                                } else {
                                    CursorIcon::Grab
                                });
                            }
                            if grip_resp.dragged() {
                                let origin = self.context_bar_pos.unwrap_or(self.context_bar_rect.min);
                                let d = grip_resp.drag_delta();
                                self.context_bar_pos = Some(pos2(
                                    (origin.x + d.x).clamp(min_x, max_x),
                                    (origin.y + d.y).clamp(min_y, max_y),
                                ));
                            }
                            if grip_resp.double_clicked() {
                                self.context_bar_pos = None;
                            }
                            let grip_col = if grip_resp.hovered() || grip_resp.dragged() {
                                th().text
                            } else {
                                th().text_muted
                            };
                            for dot in 0..6 {
                                let at = vec2((dot % 2) as f32 * 4.0 - 2.0, (dot / 2) as f32 * 4.0 - 4.0);
                                ui.painter().circle_filled(grip_r.center() + at, 1.0, grip_col);
                            }
                            if n >= 2 {
                                ui.add_space(4.0);
                                ui.label(say(format!("{n} selected"), ty::small(), th().text));
                                ctx_sep(ui);
                            }

                            if let Some(ref it) = single_item {
                                if it.r#type == "image" {
                                    if ui_icon_btn(ui, Icon::Maximize, 16.0, ROW, false, false, "View full size (double-click)").clicked() {
                                        self.open_focus_view(&it.id);
                                    }
                                    let is_cover = it.fit.as_deref() == Some("cover");
                                    if ui_icon_btn(
                                        ui,
                                        Icon::Fit,
                                        16.0,
                                        ROW,
                                        is_cover,
                                        false,
                                        if is_cover { "Show the whole image" } else { "Fill the box" },
                                    )
                                    .clicked()
                                    {
                                        self.push_undo();
                                        if let Some(s) = self.active_board_mut().items.iter_mut().find(|x| x.id == it.id) {
                                            s.fit = Some(if is_cover { "contain" } else { "cover" }.into());
                                        }
                                        self.schedule_save();
                                    }
                                    if ui_icon_btn(ui, Icon::Palette, 16.0, ROW, false, false, "Extract palette").clicked() {
                                        if let Some(ref aid) = it.asset_id {
                                            self.request_extract_palette(aid);
                                        }
                                    }
                                    if ui_icon_btn(ui, Icon::Shuffle, 16.0, ROW, false, false, "Try other colors from this image").clicked() {
                                        if let Some(ref aid) = it.asset_id {
                                            self.request_shuffle_palette(aid, None);
                                        }
                                    }
                                    ctx_sep(ui);
                                    if sr.width() >= 540.0 {
                                        self.image_edit_buttons(ui, Some(it));
                                        ctx_sep(ui);
                                    }
                                } else if it.r#type == "palette" {
                                    if let Some(ref aid) = it.asset_id {
                                        if ui_icon_btn(ui, Icon::Shuffle, 16.0, ROW, false, false, "Try other colors from this image").clicked() {
                                            self.request_shuffle_palette(aid, Some(it.id.clone()));
                                        }
                                        ctx_sep(ui);
                                    }
                                } else if is_textual(it) {
                                    self.text_style_buttons(ui, it);
                                    ctx_sep(ui);
                                } else if it.r#type == "sticky" {
                                    self.sticky_color_buttons(ui, it);
                                    self.text_style_buttons(ui, it);
                                    ctx_sep(ui);
                                } else if ink::is_stroke(it) {
                                    self.stroke_color_button(ui, it);
                                    ctx_sep(ui);
                                } else if it.r#type == "swatch" {
                                    if let Some(ref hx) = it.hex {
                                        if ui_icon_btn(ui, Icon::Copy, 16.0, ROW, false, false, &format!("Copy {hx}")).clicked() {
                                            self.copy_text(hx, &format!("Copied {hx}"));
                                        }
                                        ctx_sep(ui);
                                    }
                                } else if it.r#type == "link" {
                                    if let Some(ref u) = it.source_url {
                                        if ui_icon_btn(ui, Icon::Link, 16.0, ROW, false, false, "Open in browser").clicked() {
                                            self.open_link(u);
                                        }
                                        ctx_sep(ui);
                                    }
                                }
                            }

                            if n >= 2 {
                                if ui_icon_btn(ui, Icon::Pack, 16.0, ROW, false, false, &tip("pack", "")).clicked() { self.auto_arrange(); }
                                ctx_sep(ui);
                                if ui_icon_btn(ui, Icon::AlignLeft, 16.0, ROW, false, false, &tip("al_left", "")).clicked() { self.align_selected("left"); }
                                if ui_icon_btn(ui, Icon::AlignCenterH, 16.0, ROW, false, false, &tip("al_center", "")).clicked() { self.align_selected("centerH"); }
                                if ui_icon_btn(ui, Icon::AlignRight, 16.0, ROW, false, false, &tip("al_right", "")).clicked() { self.align_selected("right"); }
                                if ui_icon_btn(ui, Icon::AlignTop, 16.0, ROW, false, false, &tip("al_top", "")).clicked() { self.align_selected("top"); }
                                if ui_icon_btn(ui, Icon::AlignCenterV, 16.0, ROW, false, false, &tip("al_middle", "")).clicked() { self.align_selected("centerV"); }
                                if ui_icon_btn(ui, Icon::AlignBottom, 16.0, ROW, false, false, &tip("al_bottom", "")).clicked() { self.align_selected("bottom"); }
                                if n >= 3 {
                                    if ui_icon_btn(ui, Icon::DistH, 16.0, ROW, false, false, &tip("dist_h", "")).clicked() { self.distribute_selected(true); }
                                    if ui_icon_btn(ui, Icon::DistV, 16.0, ROW, false, false, &tip("dist_v", "")).clicked() { self.distribute_selected(false); }
                                }
                                ctx_sep(ui);
                                if ui_icon_btn(ui, Icon::Group, 16.0, ROW, false, false, &tip("group", "")).clicked() { self.group_selected(); }
                            }
                            if has_group {
                                if ui_icon_btn(ui, Icon::Ungroup, 16.0, ROW, false, false, &tip("ungroup", "")).clicked() { self.ungroup_selected(); }
                            }

                            // every selection has the rest, so it steps back behind what is only for this one
                            ui.visuals_mut().override_text_color = Some(th().text_muted);
                            let part = if sr.width() >= 540.0 { 6.0 } else { 0.0 };
                            if ui_icon_btn(ui, Icon::BringFront, 16.0, ROW, false, false, &tip("front", "")).clicked() { self.reorder_selected("front"); }
                            if ui_icon_btn(ui, Icon::SendBack, 16.0, ROW, false, false, &tip("back", "")).clicked() { self.reorder_selected("back"); }
                            if can_turn {
                                ui.add_space(part);
                                if ui_icon_btn(ui, Icon::RotateCcw, 16.0, ROW, false, false, &tip("rot_ccw", "")).clicked() { self.rotate_selected(-90.0); }
                                if ui_icon_btn(ui, Icon::RotateCw, 16.0, ROW, false, false, &tip("rot_cw", "")).clicked() { self.rotate_selected(90.0); }
                            }
                            ui.add_space(part);
                            if ui_icon_btn(ui, Icon::Copy, 16.0, ROW, false, false, &tip("dup", "")).clicked() { self.duplicate_selected(); }
                            if ui_icon_btn(
                                ui,
                                if all_locked { Icon::Unlock } else { Icon::Lock },
                                16.0,
                                ROW,
                                all_locked,
                                false,
                                &tip("lock", if all_locked { "Unlock" } else { "Lock" }),
                            )
                            .clicked()
                            {
                                self.toggle_lock_selected();
                            }
                            ctx_sep(ui);
                            if ui_icon_btn(ui, Icon::Trash, 16.0, ROW, false, true, &tip("del", "")).clicked() {
                                self.delete_with_undo();
                            }
                        });
                    });
            });
        let (rect, layer) = (area_resp.response.rect, area_resp.response.layer_id);
        // the place above is for the old width, so other buttons would jump sideways one frame later
        let off = (bar_sz.x - rect.width()) * 0.5;
        if self.context_bar_pos.is_none() && off.abs() > 0.5 {
            let to = (rect.left() + off).clamp(min_x, (self.canvas_rect.right() - rect.width() - 6.0).max(min_x));
            let by = egui::emath::TSTransform::from_translation(vec2(to - rect.left(), 0.0));
            ctx.graphics_mut(|g| g.entry(layer).transform(by));
            ctx.request_repaint();
        }
        self.context_bar_rect = rect;
        self.fx.track(ctx, overlays::Slot::Bar, Some(layer));
    }

    pub(super) fn draw_bottom_huds(&mut self, ctx: &egui::Context) {
        let ptr = ctx.input(|i| i.pointer.hover_pos());
        let near = |r: Rect| ptr.is_some_and(|pt| r.contains(pt));
        self.fps_hud_rect = Rect::NOTHING;
        if self.state.settings.show_fps {
            let left = self.canvas_rect.left() + 8.0 + self.rail_inset(ctx);
            let r = Rect::from_min_size(pos2(left, self.canvas_rect.bottom() - 32.0), vec2(80.0, 24.0));
            self.fps_hud_rect = r;
            let idle = self.fps_active.elapsed() > Duration::from_millis(500);
            if !idle {
                ctx.request_repaint_after(Duration::from_millis(600));
            }
            egui::Area::new(Id::new("fps_hud_area")).order(Order::Foreground).fixed_pos(r.min).constrain(false).show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(r.size(), Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, R_SM, th().elevated);
                p.rect_stroke(r, R_SM, rim(th().elevated), StrokeKind::Inside);
                let fps = self.fps_display.round() as i32;
                let txt = if fps > 0 { format!("{fps} FPS") } else { "-- FPS".into() };
                let col = if idle || fps == 0 { th().text_muted } else if fps < 30 { th().warning } else { th().text };
                p.text(r.center(), Align2::CENTER_CENTER, txt, ty::value(), col);
                resp.on_hover_text(self.texture_stats());
            });
        }

        let size = vec2(184.0, 36.0);
        let zoom_r = Rect::from_min_size(self.canvas_rect.right_bottom() - size - vec2(12.0, 10.0), size);
        let show_zoom = near(zoom_r.expand(18.0));
        let zoom_alpha = ease(ctx, Id::new("zoom_hud_anim"), show_zoom, T_STATE);
        self.zoom_hud_rect = if show_zoom { zoom_r } else { Rect::NOTHING };
        if zoom_alpha > 0.01 {
            egui::Area::new(Id::new("zoom_hud_area"))
                .order(Order::Foreground)
                .fixed_pos(zoom_r.min + vec2(0.0, (1.0 - zoom_alpha) * 8.0))
                .constrain(false)
                .show(ctx, |ui| {
                    let (solid, inside) = stages(zoom_alpha);
                    let (zr, _) = ui.allocate_exact_size(size, Sense::hover());
                    ui.set_opacity(solid);
                    paint_card(ui.painter(), zr, R_MD, th().elevated);
                    ui.set_opacity(inside);
                    let p = ui.painter().clone();
                    let mut x = zr.left() + 4.0;
                    let mut slot = |w: f32| {
                        let r = Rect::from_min_size(pos2(x, zr.top() + 4.0), vec2(w, zr.height() - 8.0));
                        x += w + 1.0;
                        r
                    };
                    let button = |r: Rect, id: &str, icon: Icon, tip: &str| {
                        let resp = ui.interact(r, Id::new(id), Sense::click());
                        draw_icon_btn(ctx, &p, resp.id, r, icon, 16.0, false, resp.hovered(), th().text_sec);
                        resp.on_hover_text(tip).clicked()
                    };
                    let mid = self.canvas_rect.center();
                    if button(slot(28.0), "z_out", Icon::Minus, &tip("zoom_out", "")) {
                        self.zoom_at(mid, 1.0 / 1.2);
                    }
                    let r = slot(54.0);
                    let resp = ui.interact(r, Id::new("z_pct"), Sense::click());
                    let ht = ease(ctx, resp.id.with("hov"), resp.hovered(), T_HOVER);
                    p.rect_filled(r, R_SM, th().ink((HOVER as f32 * ht) as u8));
                    if resp.has_focus() {
                        focus_ring(&p, r, R_SM);
                    }
                    let pct = format!("{}%", (self.vp.zoom * 100.0).round() as i32);
                    p.text(r.center(), Align2::CENTER_CENTER, pct, ty::value(), th().text);
                    if resp.on_hover_text(tip("zoom_100", "Zoom to 100%")).clicked() {
                        self.reset_zoom();
                    }
                    if button(slot(28.0), "z_in", Icon::Plus, &tip("zoom_in", "")) {
                        self.zoom_at(mid, 1.2);
                    }
                    let r = slot(5.0);
                    p.vline(r.center().x, r.center().y - 8.0..=r.center().y + 8.0, Stroke::new(1.0_f32, th().ink(EDGE)));
                    if button(slot(28.0), "z_fit", Icon::Fit, &tip("fit_all", "")) {
                        self.fit_on_screen();
                    }
                    if button(slot(28.0), "z_sel", Icon::Target, &tip("fit_sel", "")) {
                        self.fit_selection();
                    }
                });
        }
    }

    pub(super) fn draw_import_progress(&mut self, ctx: &egui::Context) {
        const FADE: f32 = 0.22;
        let mut out = 1.0;
        if let Some(hide_at) = self.import_hide_at {
            let left = hide_at.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.import_active = false;
                self.import_hide_at = None;
            } else {
                out = (left.as_secs_f32() / motion::secs(FADE).max(1e-4)).min(1.0);
                ctx.request_repaint_after(left.saturating_sub(Duration::from_secs_f32(FADE)));
            }
        }
        let alpha = ease(ctx, Id::new("import_card_in"), self.import_active, T_STATE).min(out);
        if !self.import_active {
            self.import_card_rect = Rect::NOTHING;
            return;
        }
        let w = (self.canvas_rect.width() - 24.0).clamp(160.0, 300.0);
        let r = Rect::from_center_size(
            pos2(self.canvas_rect.center().x, self.canvas_rect.bottom() - 72.0 + (1.0 - alpha) * 14.0),
            vec2(w, 66.0),
        );
        self.import_card_rect = r;
        egui::Area::new(Id::new("import_prog_area"))
            .order(Order::Foreground)
            .fixed_pos(r.min)
            .constrain(false)
            .show(ctx, |ui| {
                let (solid, inside) = stages(alpha);
                let (cr, _) = ui.allocate_exact_size(r.size(), Sense::hover());
                ui.set_opacity(solid);
                paint_card(ui.painter(), cr, R_MD, th().elevated);
                ui.set_opacity(inside);
                let p = ui.painter().clone();
                let y = cr.top() + 21.0;
                let title = if self.import_total <= 1 { "Opening image" } else { "Opening images" };
                p.text(pos2(cr.left() + 16.0, y), Align2::LEFT_CENTER, title, ty::body(), th().text);
                if self.import_total > 1 {
                    let count = format!("{} / {}", self.import_done, self.import_total);
                    p.text(pos2(cr.right() - 16.0, y), Align2::RIGHT_CENTER, count, ty::value(), th().text_sec);
                }

                let track = Rect::from_min_size(pos2(cr.left() + 16.0, cr.bottom() - 24.0), vec2(cr.width() - 60.0, 4.0));
                p.rect_filled(track, 2.0, th().well);
                let frac = (self.import_done as f32 / self.import_total.max(1) as f32).clamp(0.06, 1.0);
                let shown = spring(ctx, Id::new("import_bar"), frac).clamp(0.0, 1.0);
                p.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * shown, track.height())), 2.0, th().accent);

                let cancel = Rect::from_center_size(pos2(cr.right() - 23.0, track.center().y), Vec2::splat(24.0));
                let resp = ui.interact(cancel, Id::new("imp_cancel"), Sense::click());
                draw_icon_btn(ctx, &p, resp.id, cancel, Icon::X, 14.0, false, resp.hovered(), th().text_sec);
                if resp.on_hover_text("Stop").clicked() {
                    self.cancel_imports();
                }
            });
    }
}
