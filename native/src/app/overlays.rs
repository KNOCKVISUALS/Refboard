use super::*;

impl RefboardApp {
    pub(super) fn draw_popups(&mut self, ctx: &egui::Context) {
        let Some(popup) = self.popup.take() else {
            self.fx.track(ctx, Slot::Popup, None);
            return;
        };
        let layer = match &popup {
            Popup::BoardMenu => "board_menu_area",
            Popup::AddMenu => "add_menu_area",
            Popup::WindowMenu { .. } => "window_menu_area",
            Popup::ShapeToolMenu { .. } => "shape_tool_menu_area",
            Popup::SwatchMenu { .. } => "swatch_menu_area",
            Popup::ContextMenu { .. } => "ctx_menu_area",
        };
        let layer = LayerId::new(Order::Foreground, Id::new(layer));
        let menu_h = (ctx.screen_rect().height() - TOPBAR_H - 28.0).max(80.0);
        let age = (Instant::now() - self.popup_opened_at).as_secs_f32();
        let pop_t = (age / motion::secs(T_HOVER).max(1e-4)).clamp(0.0, 1.0);
        let pop_ease = egui::emath::easing::cubic_out(pop_t);
        let from = match &popup {
            Popup::BoardMenu => pos2(60.0, TOPBAR_H),
            Popup::AddMenu => ctx.read_response(Id::new("top_add")).map_or(pos2(ctx.screen_rect().right() - 200.0, TOPBAR_H), |r| r.rect.center_bottom()),
            Popup::WindowMenu { right } => pos2(*right, TOPBAR_H),
            Popup::ShapeToolMenu { pos } | Popup::SwatchMenu { pos, .. } | Popup::ContextMenu { pos, .. } => *pos,
        };
        if pop_t < 1.0 {
            ctx.request_repaint();
        }
        let mut keep = true;
        match popup {
            Popup::BoardMenu => {
                let menu_w = 232.0;
                let x = if ctx.screen_rect().width() >= 520.0 { 38.0 } else { 8.0 };
                egui::Area::new(Id::new("board_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos2(x, TOPBAR_H + 5.0))
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            ui.set_max_height(menu_h);
                            egui::ScrollArea::vertical().max_height(menu_h).show(ui, |ui| {
                                menu_header(ui, "Switch to");
                                let mut go = None;
                                egui::ScrollArea::vertical().id_salt("board_list").max_height((menu_h - 250.0).max(110.0)).show(ui, |ui| {
                                    for b in &self.state.boards {
                                        let on = b.id == self.state.active_board_id;
                                        let r = menu_row(ui, menu_w, None, &b.name, Some(&b.items.len().to_string()), on, false);
                                        let dot = pos2(r.rect.left() + 16.0, r.rect.center().y);
                                        ui.painter().circle_filled(dot, 4.0, parse_hex(&b.color).unwrap_or(th().accent));
                                        if r.clicked() {
                                            go = Some(b.id.clone());
                                        }
                                    }
                                });
                                if let Some(id) = go {
                                    self.switch_board(id);
                                    keep = false;
                                }
                                for group in [&["boards", "new_board", "new_whiteboard"][..], &["rename_board", "dup_board"], &["open", "export", "picture"], &["delete_board"]] {
                                    if group[0] == "delete_board" && self.state.boards.len() < 2 {
                                        continue;
                                    }
                                    menu_sep(ui);
                                    keep &= !self.action_rows(ui, menu_w, group);
                                }
                            });
                        });
                    });
                let over_top = ctx.input(|i| i.pointer.hover_pos().map(|p| p.y <= TOPBAR_H).unwrap_or(false));
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() && !over_top {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::BoardMenu);
                }
            }
            Popup::AddMenu => {
                let sr = ctx.screen_rect();
                let menu_w = 224.0;
                let btn = ctx.read_response(Id::new("top_add")).map_or(sr.right() - 200.0, |r| r.rect.center().x);
                let x = (btn - menu_w * 0.5).clamp(8.0, (sr.right() - menu_w - 18.0).max(8.0));
                egui::Area::new(Id::new("add_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos2(x, TOPBAR_H + 5.0))
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            let c = self.viewport_center_world();
                            ui.set_max_height(menu_h);
                            egui::ScrollArea::vertical().max_height(menu_h).show(ui, |ui| {
                            menu_header(ui, "From elsewhere");
                            keep &= !self.action_rows(ui, menu_w, &["import", "paste", "add_image_url", "add_link"]);
                            menu_sep(ui);
                            menu_header(ui, "On the board");
                            for (tool, ic, lbl) in [
                                (Tool::Sticky, Icon::Sticky, "Note"),
                                (Tool::Heading, Icon::Heading, "Heading"),
                                (Tool::Text, Icon::Type, "Text"),
                                (Tool::Swatch, Icon::Swatch, "Swatch"),
                                (Tool::Section, Icon::Section, "Frame"),
                                (Tool::Separator, Icon::Minus, "Line"),
                            ] {
                                let id = match tool {
                                    Tool::Sticky => "t_sticky",
                                    Tool::Text => "t_text",
                                    Tool::Swatch => "t_swatch",
                                    Tool::Section => "t_section",
                                    Tool::Separator => "t_line",
                                    _ => "",
                                };
                                let key = keys(id).filter(|_| !id.is_empty());
                                if menu_row(ui, menu_w, Some(ic), lbl, key.as_deref(), false, false).clicked() {
                                    self.use_tool(tool);
                                    self.create_tool_item_at(tool, pos2(c.0, c.1));
                                    keep = false;
                                }
                            }
                            });
                        });
                    });
                let over_top = ctx.input(|i| i.pointer.hover_pos().map(|p| p.y <= TOPBAR_H).unwrap_or(false));
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() && !over_top {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::AddMenu);
                }
            }
            Popup::WindowMenu { right } => {
                let menu_w = 248.0;
                let x = (right - menu_w - 10.0).max(8.0);
                egui::Area::new(Id::new("window_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos2(x, TOPBAR_H + 5.0))
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            ui.set_max_height(menu_h);
                            egui::ScrollArea::vertical().max_height(menu_h).show(ui, |ui| {
                                menu_header(ui, "This window");
                                if ctx.screen_rect().width() < shell::OPACITY_IN_BAR {
                                    let (r, _) = ui.allocate_exact_size(vec2(menu_w, 30.0), Sense::hover());
                                    let p = ui.painter().clone();
                                    let y = r.center().y;
                                    p.text(pos2(r.left() + 10.0, y), Align2::LEFT_CENTER, "Opacity", FontId::proportional(12.0), th().text);
                                    let pct = format!("{}%", (self.state.settings.canvas_opacity * 100.0).round());
                                    p.text(pos2(r.right() - 10.0, y), Align2::RIGHT_CENTER, pct, FontId::proportional(11.0), th().text_sec);
                                    let track = Rect::from_min_max(pos2(r.left() + 64.0, r.top()), pos2(r.right() - 48.0, r.bottom()));
                                    self.opacity_slider(ui, &p, track);
                                }
                                for (id, on) in [
                                    ("pin", self.always_on_top),
                                    ("click_through", self.click_through.is_some()),
                                    ("pin_topbar", self.state.settings.pin_topbar),
                                    ("panels", self.panels_hidden),
                                    ("full_screen", self.full_screen),
                                ] {
                                    let a = action(id);
                                    let r = menu_row(ui, menu_w, a.icon, a.name, keys(id).as_deref(), on, false);
                                    let r = if id == "click_through" {
                                        r.on_hover_text("Clicks reach the app underneath, for tracing. The same keys turn it off.")
                                    } else {
                                        r
                                    };
                                    if r.clicked() {
                                        self.run_actions(ctx, [id]);
                                        keep = id == "pin_topbar";
                                    }
                                }
                                menu_sep(ui);
                                menu_header(ui, "Refboard");
                                keep &= !self.action_rows(ui, menu_w, &["palette", "shortcuts", "welcome", "settings", "about", "quit"]);
                            });
                        });
                    });
                let over_top = ctx.input(|i| i.pointer.hover_pos().map(|p| p.y <= TOPBAR_H).unwrap_or(false));
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() && !over_top {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::WindowMenu { right });
                }
            }
            Popup::ShapeToolMenu { pos } => {
                let menu_w = 186.0;
                egui::Area::new(Id::new("shape_tool_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos)
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            menu_header(ui, "Shape tools");
                            for (t, id) in SHAPES {
                                let a = action(id);
                                if menu_row(ui, menu_w, a.icon, a.name, keys(id).as_deref(), self.shape_group_tool == t, false).clicked() {
                                    self.use_tool(t);
                                    keep = false;
                                }
                            }
                        });
                    });
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::ShapeToolMenu { pos });
                }
            }
            Popup::SwatchMenu { pos, hex } => {
                let menu_w = 168.0;
                let clamped = pos2(
                    pos.x.min(ctx.screen_rect().right() - menu_w - 16.0).max(8.0),
                    pos.y.min(ctx.screen_rect().bottom() - 80.0).max(8.0),
                );
                egui::Area::new(Id::new("swatch_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(clamped)
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            if menu_row(ui, menu_w, Some(Icon::Copy), &format!("Copy {hex}"), None, false, false).clicked() {
                                self.copy_text(&hex, &format!("Copied {hex}"));
                                keep = false;
                            }
                        });
                    });
                if clicked_away(ctx, pos) {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::SwatchMenu { pos, hex });
                }
            }
            Popup::ContextMenu { pos, item_id, world_pt } => {
                let menu_w = 228.0;
                let clamped = pos2(
                    pos.x.min(ctx.screen_rect().right() - menu_w - 20.0).max(8.0),
                    pos.y.min(ctx.screen_rect().bottom() - 320.0).max(8.0),
                );
                egui::Area::new(Id::new("ctx_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(clamped)
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            let max_h = (ctx.screen_rect().height() - 32.0).max(80.0);
                            ui.set_max_height(max_h);
                            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                            if let Some(ref iid) = item_id {
                                let item = self.active_board().items.iter().find(|i| &i.id == iid).cloned();
                                if let Some(it) = item {
                                    if it.r#type == "image" {
                                        if menu_row(ui, menu_w, Some(Icon::Maximize), "View full size", Some("Double-click"), false, false).clicked() {
                                            self.open_focus_view(&it.id);
                                            keep = false;
                                        }
                                        if menu_row(ui, menu_w, Some(Icon::Palette), "Extract palette", None, false, false).clicked() {
                                            if let Some(ref aid) = it.asset_id { self.request_extract_palette(aid); }
                                            keep = false;
                                        }
                                        if menu_row(ui, menu_w, Some(Icon::Shuffle), "Try other colors", None, false, false).clicked() {
                                            if let Some(ref aid) = it.asset_id { self.request_shuffle_palette(aid, None); }
                                            keep = false;
                                        }
                                        if menu_row(ui, menu_w, Some(Icon::Fit), "Fit or fill", None, false, false).clicked() {
                                            self.push_undo();
                                            if let Some(s) = self.active_board_mut().items.iter_mut().find(|x| x.id == it.id) {
                                                s.fit = Some(if s.fit.as_deref() == Some("cover") { "contain" } else { "cover" }.into());
                                            }
                                            self.schedule_save();
                                            keep = false;
                                        }
                                        let single = if self.selected.len() == 1 { Some(&it) } else { None };
                                        ui.horizontal(|ui| {
                                            ui.add_space(3.0);
                                            if self.image_edit_buttons(ui, single) {
                                                keep = false;
                                            }
                                            for (id, icon, by) in [("rot_ccw", Icon::RotateCcw, -90.0), ("rot_cw", Icon::RotateCw, 90.0)] {
                                                if ui_icon_btn(ui, icon, 14.0, 26.0, false, false, &tip(id, "")).clicked() {
                                                    self.rotate_selected(by);
                                                    keep = false;
                                                }
                                            }
                                        });
                                        if crate::crop::is_cropped(&it) && !it.locked
                                            && menu_row(ui, menu_w, Some(Icon::Crop), "Remove crop", None, false, false).clicked()
                                        {
                                            self.reset_crop(&it.id);
                                            keep = false;
                                        }
                                        menu_sep(ui);
                                    } else if it.r#type == "heading" || it.r#type == "text" {
                                    let is_h = it.is_heading || it.r#type == "heading";
                                    ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    ui.add_space(3.0);
                                    if ui_icon_btn(ui, Icon::Bold, 13.0, 26.0, it.bold, false, "Bold").clicked() {
                                        self.toggle_text_prop(&it.id, "bold", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Italic, 13.0, 26.0, it.italic, false, "Italic").clicked() {
                                        self.toggle_text_prop(&it.id, "italic", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Underline, 13.0, 26.0, it.underline, false, "Underline").clicked() {
                                        self.toggle_text_prop(&it.id, "underline", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Strikethrough, 13.0, 26.0, it.strikethrough, false, "Strikethrough").clicked() {
                                        self.toggle_text_prop(&it.id, "strike", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Heading, 13.0, 26.0, is_h, false, "Heading").clicked() {
                                        self.toggle_text_prop(&it.id, "heading", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::BulletList, 13.0, 26.0, it.bullet_list, false, "Bulleted list").clicked() {
                                        self.toggle_text_prop(&it.id, "bullet", ui.painter());
                                    }
                                    });
                                    menu_sep(ui);
                                } else if it.r#type == "swatch" {
                                        if let Some(ref hx) = it.hex {
                                            if menu_row(ui, menu_w, Some(Icon::Copy), &format!("Copy {hx}"), None, false, false).clicked() {
                                                self.copy_text(hx, &format!("Copied {hx}"));
                                                keep = false;
                                            }
                                            menu_sep(ui);
                                        }
                                    } else if it.r#type == "palette" {
                                        if let Some(ref aid) = it.asset_id {
                                            if menu_row(ui, menu_w, Some(Icon::Shuffle), "Try other colors", None, false, false).clicked() {
                                                self.request_shuffle_palette(aid, Some(it.id.clone()));
                                                keep = false;
                                            }
                                            menu_sep(ui);
                                        }
                                    } else if it.r#type == "link" {
                                        if let Some(ref u) = it.source_url {
                                            if menu_row(ui, menu_w, Some(Icon::Link), "Open in browser", None, false, false).clicked() {
                                                self.open_link(u);
                                                keep = false;
                                            }
                                            menu_sep(ui);
                                        }
                                    }
                                    let inside = egui::Frame::NONE.inner_margin(egui::Margin { left: 10, right: 6, top: 4, bottom: 4 });
                                    if inside.show(ui, |ui| self.radius_slider(ui)).inner {
                                        menu_sep(ui);
                                    }
                                    if action_row(ui, menu_w, "copy").clicked() { self.copy_selected(); keep = false; }
                                    if action_row(ui, menu_w, "cut").clicked() { self.cut_selected(); keep = false; }
                                    if action_row(ui, menu_w, "dup").clicked() { self.duplicate_selected(); keep = false; }
                                    if menu_row(ui, menu_w, Some(if it.locked { Icon::Unlock } else { Icon::Lock }), if it.locked { "Unlock" } else { "Lock" }, keys("lock").as_deref(), false, false).clicked() { self.toggle_lock_selected(); keep = false; }
                                    menu_sep(ui);
                                    let (turns, turned) = (it.r#type != "section", it.rotation.abs() > 0.05);
                                    if turns && it.r#type != "image" {
                                        if action_row(ui, menu_w, "rot_cw").clicked() { self.rotate_selected(90.0); keep = false; }
                                        if action_row(ui, menu_w, "rot_ccw").clicked() { self.rotate_selected(-90.0); keep = false; }
                                    }
                                    if turns && turned && menu_row(ui, menu_w, None, "Reset rotation", None, false, false).clicked() {
                                        self.reset_rotation_selected();
                                        keep = false;
                                    }
                                    if turns && (turned || it.r#type != "image") {
                                        menu_sep(ui);
                                    }
                                    menu_header(ui, "Arrange");
                                    for id in ["front", "forward", "backward", "back"] {
                                        if action_row(ui, menu_w, id).clicked() { self.reorder_selected(id); keep = false; }
                                    }
                                    if self.selected.len() >= 2 {
                                        menu_sep(ui);
                                        menu_header(ui, "Layout");
                                        if self.arrange_buttons(ui) { keep = false; }
                                        if action_row(ui, menu_w, "group").clicked() { self.group_selected(); keep = false; }
                                    }
                                    let others: Vec<(String, String)> = self
                                        .state
                                        .boards
                                        .iter()
                                        .filter(|b| b.id != self.state.active_board_id)
                                        .map(|b| (b.id.clone(), b.name.clone()))
                                        .collect();
                                    if !others.is_empty() {
                                        menu_sep(ui);
                                        menu_header(ui, "Move to board");
                                        for (bid, bname) in others {
                                            if menu_row(ui, menu_w, None, &bname, None, false, false).clicked() {
                                                self.move_selected_to_board(&bid);
                                                keep = false;
                                            }
                                        }
                                    }
                                    menu_sep(ui);
                                    if action_row(ui, menu_w, "del").clicked() {
                                        self.delete_with_undo();
                                        keep = false;
                                    }
                                }
                            } else {
                                if action_row(ui, menu_w, "import").clicked() { self.open_file_picker((world_pt.x, world_pt.y)); keep = false; }
                                if action_row(ui, menu_w, "paste").clicked() { self.paste_clipboard((world_pt.x, world_pt.y)); keep = false; }
                                if action_row(ui, menu_w, "add_image_url").clicked() {
                                    self.modal = Some(Modal::AddUrl { is_image: true, url: String::new(), title: String::new(), note: String::new(), anchor: (world_pt.x, world_pt.y) });
                                    keep = false;
                                }
                                menu_sep(ui);
                                if menu_row(ui, menu_w, Some(Icon::Sticky), "Note here", None, false, false).clicked() { self.create_tool_item_at(Tool::Sticky, world_pt); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Type), "Text here", None, false, false).clicked() { self.create_tool_item_at(Tool::Text, world_pt); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Swatch), "Swatch here", None, false, false).clicked() { self.create_tool_item_at(Tool::Swatch, world_pt); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Section), "Frame here", None, false, false).clicked() { self.create_tool_item_at(Tool::Section, world_pt); keep = false; }
                                menu_sep(ui);
                                if action_row(ui, menu_w, "sel_all").clicked() {
                                    self.selected = self.active_board().items.iter().map(|i| i.id.clone()).collect();
                                    keep = false;
                                }
                                if action_row(ui, menu_w, "eyedropper").clicked() { self.toggle_eyedropper(); keep = false; }
                                let gray = self.active_board().grayscale;
                                if menu_row(ui, menu_w, Some(Icon::Contrast), "Value check", keys("gray_board").as_deref(), gray, false).clicked() { self.toggle_board_gray(); keep = false; }
                                menu_sep(ui);
                                menu_header(ui, "Board layout");
                                if self.arrange_buttons(ui) { keep = false; }
                                menu_sep(ui);
                                if action_row(ui, menu_w, "fit_all").clicked() { self.fit_on_screen(); keep = false; }
                                if action_row(ui, menu_w, "zoom_100").clicked() { self.reset_zoom(); keep = false; }
                            }
                            });
                        });
                    });
                if clicked_away(ctx, pos) {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::ContextMenu { pos, item_id, world_pt });
                }
            }
        }
        self.fx.track(ctx, Slot::Popup, Some(layer));
        self.fx.slots[Slot::Popup as usize].from = from;
        grow(ctx, layer, from, pop_ease);
    }

    pub(super) fn draw_modals(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else {
            self.fx.dialog = None;
            self.fx.track(ctx, Slot::Dialog, None);
            return;
        };
        let mut keep;
        match &mut modal {
            Modal::CreateBoard { name, preset, layout } => {
                let out = self.dialog(ctx, "New board", 460.0, "Create board", Look::Primary, |_, ui, first| {
                    text_field(ui, "Name", name, "Untitled", first);
                    Self::new_board_form(ui, preset, layout);
                });
                if out == DialogOut::Confirm {
                    self.create_board(std::mem::take(name), *preset, *layout);
                }
                keep = out == DialogOut::Open;
            }
            Modal::RenameBoard { board_id, name } => {
                let out = self.dialog(ctx, "Rename board", 340.0, "Save", Look::Primary, |_, ui, first| {
                    text_field(ui, "Name", name, "Board name", first);
                });
                if out == DialogOut::Confirm {
                    self.rename_board(board_id, name);
                }
                keep = out == DialogOut::Open;
            }
            Modal::DeleteBoardConfirm { board_id, name } => {
                let n = self.state.boards.iter().find(|b| &b.id == board_id).map_or(0, |b| b.items.len());
                let out = self.dialog(ctx, "Delete board?", 360.0, "Delete board", Look::Danger, |_, ui, _| {
                    let msg = format!("{name} has {} on it. You can undo this for a few seconds afterwards.", count(n, "item"));
                    ui.label(egui::RichText::new(msg).size(12.5).color(th().text_sec));
                });
                if out == DialogOut::Confirm {
                    self.delete_board(board_id);
                }
                keep = out == DialogOut::Open;
            }
            Modal::AddUrl { is_image, url, title, note, anchor } => {
                let heading = if *is_image { "Image from the web" } else { "Website link" };
                let out = self.dialog(ctx, heading, 400.0, "Add", Look::Primary, |_, ui, first| {
                    text_field(ui, "Address", url, "https://", first);
                    if !*is_image {
                        text_field(ui, "Title", title, "Optional", false);
                    }
                    text_field(ui, "Notes", note, "Optional", false);
                });
                keep = out == DialogOut::Open;
                if out == DialogOut::Confirm {
                    let raw = url.trim().to_string();
                    if raw.is_empty() {
                        self.show_toast("Paste or type an address first", true);
                        keep = true;
                    } else {
                        let normalized = web_address(&raw).unwrap_or_else(|| format!("https://{raw}"));
                        if *is_image {
                            self.start_import_url(normalized, note.clone(), *anchor);
                        } else {
                            let mut item = BoardItem::new("link", anchor.0 - 130.0, anchor.1 - 70.0, 260.0, 140.0);
                            item.title = Some(if title.trim().is_empty() { extract_domain(&normalized) } else { title.trim().into() });
                            item.source_url = Some(normalized.clone());
                            item.text = Some(if note.trim().is_empty() { normalized } else { note.trim().into() });
                            self.add_item(item, true);
                            self.show_toast("Link added", false);
                        }
                    }
                }
            }
            Modal::Settings => {
                let mut imported = false;
                let out = self.dialog(ctx, "Settings", 460.0, "Done", Look::Primary, |app, ui, _| {
                    imported = app.settings_body(ui);
                });
                keep = out == DialogOut::Open && !imported;
                if !keep {
                    self.schedule_view_save();
                }
            }
            Modal::Quit { error } => {
                let mut drop_it = false;
                let (title, main) = if error.is_some() { ("Saving failed", "Try again") } else { ("Save your changes?", "Save and quit") };
                let out = self.dialog(ctx, title, 380.0, main, Look::Primary, |_, ui, _| {
                    let msg = match error {
                        Some(e) => format!("{e}. Free some space or check the library folder, then try again."),
                        None => "Automatic saving is off, and your boards have changes that are not saved yet.".into(),
                    };
                    ui.label(egui::RichText::new(msg).size(12.5).color(th().text_sec));
                    ui.add_space(10.0);
                    drop_it = ui_pill_btn(ui, "Quit without saving", ui.available_width(), true, true).clicked();
                });
                keep = out == DialogOut::Open && !drop_it;
                if drop_it {
                    (self.unsaved, self.save_queued, self.save_dirty_at) = (false, false, None);
                    self.exit(ctx);
                } else if out == DialogOut::Confirm {
                    match self.save_now() {
                        Ok(()) => self.exit(ctx),
                        Err(e) => {
                            *error = Some(e);
                            keep = true;
                        }
                    }
                }
            }
            Modal::Welcome { seen } => keep = self.draw_welcome(ctx, *seen),
            Modal::Palette(st) => keep = self.draw_palette(ctx, st),
            Modal::Shortcuts => keep = self.draw_shortcuts(ctx),
            Modal::Boards { renaming } => keep = self.draw_boards(ctx, renaming),
        }
        self.fx.track(ctx, Slot::Dialog, Some(dialog_layer()));
        if keep {
            self.modal = Some(modal);
        }
    }

    fn dialog(
        &mut self,
        ctx: &egui::Context,
        title: &str,
        width: f32,
        confirm: &str,
        look: Look,
        body: impl FnOnce(&mut Self, &mut egui::Ui, bool),
    ) -> DialogOut {
        let first = !self.fx.dialog.as_ref().is_some_and(|d| d.title == title);
        let sr = ctx.screen_rect();
        let settings = title == "Settings";
        let light_dismiss = settings || look == Look::Danger;
        let (mut cancel, mut ok) = (false, false);
        let top = settings.then(|| settings_top(sr));
        let dismissed = self.overlay(ctx, title, width, top, light_dismiss, 16, |app, ui, first| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).size(15.0).strong().color(th().text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    cancel |= ui_icon_btn(ui, Icon::X, 13.0, 24.0, false, false, "Close (Esc)").clicked();
                });
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical()
                .id_salt(title)
                .max_height((sr.height() - 130.0 - top.unwrap_or(10.0)).max(48.0))
                .show(ui, |ui| body(app, ui, first));
            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ok |= dialog_btn(ui, confirm, look).clicked();
                if !settings {
                    cancel |= dialog_btn(ui, "Cancel", Look::Plain).clicked();
                }
            });
        });
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        if cancel || dismissed {
            DialogOut::Cancel
        } else if ok || (enter && !settings && !first) {
            DialogOut::Confirm
        } else {
            DialogOut::Open
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn overlay(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        width: f32,
        top: Option<f32>,
        light_dismiss: bool,
        margin: i8,
        body: impl FnOnce(&mut Self, &mut egui::Ui, bool),
    ) -> bool {
        let now = ctx.input(|i| i.time);
        let first = !self.fx.dialog.as_ref().is_some_and(|d| d.title == key);
        if first {
            self.fx.dialog = Some(DialogFx { title: key.into(), since: now, height: 0.0, was: 0.0, resized: f64::MIN });
        }
        let (since, last_h) = self.fx.dialog.as_ref().map_or((now, 0.0), |d| (d.since, d.height));
        let t = ease_in(ctx, now, since, OPEN_TIME);
        let (was, resized) = self.fx.dialog.as_ref().map_or((0.0, f64::MIN), |d| (d.was, d.resized));
        let shown_h = egui::lerp(was..=last_h, ease_in(ctx, now, resized, RESIZE_TIME));
        let sr = ctx.screen_rect();
        let w = width.min(sr.width() - 20.0);
        let mut dismissed = false;
        let mut height = last_h;

        let tips: Vec<LayerId> = ctx.memory(|m| m.layer_ids().filter(|l| l.order == Order::Tooltip).collect());
        ctx.graphics_mut(|g| {
            for l in tips {
                if let Some(list) = g.get_mut(l) {
                    *list = Default::default();
                }
            }
        });
        raise(ctx, dialog_layer());
        egui::Area::new(dialog_layer().id)
            .order(dialog_layer().order)
            .fixed_pos(sr.min)
            .constrain(false)
            .show(ctx, |ui| {
                let back = ui.allocate_rect(sr, Sense::click_and_drag());
                ui.painter().rect_filled(sr, 0.0, Color32::from_black_alpha((120.0 * t) as u8));
                dismissed |= light_dismiss && back.clicked();

                let y = top.map_or((sr.center().y - shown_h * 0.5).max(sr.top() + 10.0), |d| sr.top() + d);
                let place = Rect::from_min_size(pos2(sr.center().x - w * 0.5, y), vec2(w, sr.height()));
                ui.interact(
                    Rect::from_min_size(place.min, vec2(w, last_h)),
                    ui.id().with("panel"),
                    Sense::click_and_drag(),
                );
                let r = ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
                    ui.set_opacity(if last_h > 0.0 { t } else { 0.0 });
                    let frame = panel_frame().inner_margin(egui::Margin::same(margin));
                    let back = ui.painter().add(egui::Shape::Noop);
                    let outer = ui.clip_rect();
                    if last_h > 0.0 {
                        let seen = Rect::from_min_size(place.min, vec2(w, shown_h));
                        ui.painter().set(back, frame.paint(seen - frame.total_margin()));
                        ui.set_clip_rect(outer.intersect(seen));
                    }
                    let bare = frame.fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32, Color32::TRANSPARENT)).shadow(Default::default());
                    bare.show(ui, |ui| {
                        ui.set_width(w - 2.0 * margin as f32);
                        let bars = &mut ui.spacing_mut().scroll;
                        bars.floating_allocated_width = 8.0;
                        bars.dormant_handle_opacity = 0.5;
                        bars.floating_width = 3.0;
                        body(self, ui, first);
                    });
                });
                height = r.response.rect.height();
            });
        if (height - last_h).abs() > 0.5 {
            if let Some(d) = &mut self.fx.dialog {
                (d.was, d.resized) = if last_h > 0.0 { (shown_h, now) } else { (height, f64::MIN) };
                d.height = height;
            }
            ctx.request_repaint();
        }
        grow(ctx, dialog_layer(), sr.center(), t);
        dismissed || ctx.input(|i| i.key_pressed(Key::Escape))
    }

    pub(super) fn overlay_age(&self, ctx: &egui::Context) -> f32 {
        let now = ctx.input(|i| i.time);
        self.fx.dialog.as_ref().map_or(0.0, |d| (now - d.since) as f32)
    }

    pub(super) fn open_settings(&mut self, tab: &'static str) {
        self.fx.settings_tab = tab;
        self.modal = Some(Modal::Settings);
    }

    pub(super) fn open_focus_view(&mut self, item_id: &str) {
        let asset = self.active_board().items.iter().find(|i| i.id == item_id && i.r#type == "image").map(|i| i.asset_id.clone());
        let Some(asset) = asset else { return };
        self.lightbox = Some(Lightbox { item_id: item_id.into(), compare: false });
        if let Some(a) = asset {
            self.request_full_image(&a);
        }
    }

    fn action_rows(&mut self, ui: &mut egui::Ui, width: f32, ids: &[&'static str]) -> bool {
        let ctx = ui.ctx().clone();
        let mut hit = None;
        for id in ids {
            if action_row(ui, width, id).clicked() {
                hit = Some(*id);
            }
        }
        if let Some(id) = hit {
            self.run_actions(&ctx, [id]);
        }
        hit.is_some()
    }

    fn settings_body(&mut self, ui: &mut egui::Ui) -> bool {
        let tabs = [("appearance", "Appearance"), ("canvas", "General"), ("keys", "Shortcuts"), ("storage", "Storage"), ("updates", "Updates"), ("about", "About")];
        // the mac build has nothing to show there yet
        let tabs: Vec<_> = tabs.into_iter().filter(|t| t.0 != "keys" || cfg!(target_os = "windows")).collect();
        let cur = self.fx.settings_tab;
        if let Some(t) = segmented_control(ui, Id::new("settings_tabs"), &tabs, cur) {
            let at = |id: &str| tabs.iter().position(|t| t.0 == id);
            self.fx.tab_dir = if at(t) > at(cur) { 1.0 } else { -1.0 };
            self.fx.tab_since = ui.input(|i| i.time);
            self.fx.settings_tab = t;
        }
        let e = ease_in(ui.ctx(), ui.input(|i| i.time), self.fx.tab_since, TAB_TIME);
        ui.add_space(12.0);
        let mut imported = false;
        let (ctx, layer) = (ui.ctx().clone(), ui.layer_id());
        let next = || ctx.graphics_mut(|g| g.entry(layer).next_idx());
        let start = next();
        ui.push_id(self.fx.settings_tab, |ui| {
            ui.multiply_opacity(e);
            match self.fx.settings_tab {
                "canvas" => self.canvas_settings(ui),
                "keys" => self.keys_settings(ui),
                "storage" => imported = self.storage_settings(ui),
                "updates" => self.update_section(ui),
                "about" => self.about_section(ui),
                _ => self.appearance_section(ui),
            }
        });
        if e < 1.0 && motion::level() == motion::Level::Full {
            let by = egui::emath::TSTransform::from_translation(vec2(self.fx.tab_dir * 16.0 * (1.0 - e), 0.0));
            let end = next();
            ctx.graphics_mut(|g| g.entry(layer).transform_range(start, end, by));
        }
        imported
    }

    fn canvas_settings(&mut self, ui: &mut egui::Ui) {
        field_label(ui, "Grid");
        let grid = self.state.settings.grid_mode.clone();
        if let Some(m) =
            segmented_control(ui, Id::new("set_grid"), &[("none", "None"), ("dots", "Dots"), ("lines", "Lines")], &grid)
        {
            self.state.settings.grid_mode = m.into();
            self.schedule_save();
        }
        ui.add_space(8.0);
        let mut changed = toggle_row(
            ui,
            "Snap to other items",
            on_mac(
                "Lines up edges and centers while you drag. Hold Ctrl to skip it once.",
                "Lines up edges and centers while you drag. Hold Cmd to skip it once.",
            ),
            &mut self.state.settings.snap_enabled,
        );
        changed |= toggle_row(
            ui,
            "Keep top bar visible",
            "When off, it slides in as the pointer reaches the top edge.",
            &mut self.state.settings.pin_topbar,
        );
        changed |= toggle_row(ui, "Show frame rate", "At the bottom left.", &mut self.state.settings.show_fps);
        if cfg!(target_os = "windows")
            && toggle_row(
                ui,
                "Keep running in the tray",
                "Closing the window leaves Refboard next to the clock. To end it, right-click that icon or press Ctrl+Q.",
                &mut self.state.settings.close_to_tray,
            )
        {
            changed = true;
            if let Some(t) = &self.tray {
                t.set_icon(self.state.settings.close_to_tray);
            }
        }
        if changed {
            self.schedule_save();
        }
        ui.add_space(4.0);
        field_label(ui, "Auto-arrange");
        self.gap_slider(ui);
    }

    fn storage_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut imported = false;
        if toggle_row(ui, "Save automatically", on_mac("Boards are written to this computer as you work. When off, press Ctrl+S.", "Boards are written to this computer as you work. When off, press Cmd+S."), &mut self.state.settings.auto_save) {
            self.save_dirty_at = Some(Instant::now());
        }
        ui.add_space(6.0);
        field_label(ui, "Where your boards and images are");
        let root = storage::data_root();
        ui.label(egui::RichText::new(root.display().to_string()).size(11.0).color(th().text_sec));
        ui.add_space(6.0);
        let w = ui.available_width();
        ui.spacing_mut().item_spacing.y = 6.0;
        if ui_pill_btn(ui, "Open folder", w, false, true).clicked() {
            let _ = open::that(root);
        }
        inspector_sep(ui);
        field_label(ui, "Backup of all boards. Images are not included; use Save a copy for those.");
        if ui_pill_btn(ui, "Save backup (JSON)…", w, false, true).clicked() {
            if let Some(path) = rfd::FileDialog::new().set_file_name("refboard-backup.json").add_filter("JSON", &["json"]).save_file() {
                let done = serde_json::to_string_pretty(&self.state)
                    .map_err(|e| e.to_string())
                    .and_then(|json| std::fs::write(path, json).map_err(|e| e.to_string()));
                match done {
                    Ok(()) => self.show_toast("Backup saved", false),
                    Err(e) => self.show_toast(format!("The backup was not saved: {e}. Try another folder."), true),
                }
            }
        }
        if ui_pill_btn(ui, "Restore backup (JSON)…", w, false, true).clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                let parsed = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<AppState>(&t).ok());
                match parsed.filter(|s| !s.boards.is_empty()) {
                    Some(_) if !self.keep_before_restore() => {
                        self.show_toast("Nothing was restored: the boards you have now could not be saved first.", true);
                    }
                    Some(parsed) => {
                        self.state = parsed;
                        self.selected.clear();
                        self.prune_inactive_textures();
                        self.vp = self.active_board().viewport.clone();
                        self.vp_target = None;
                        self.vp_initialized = false;
                        self.schedule_save();
                        self.show_toast(format!("Backup restored. The boards you had are in {BEFORE_RESTORE} in your library folder."), false);
                        imported = true;
                    }
                    None => self.show_toast("That file is not a Refboard backup. Choose one saved from this page.", true),
                }
            }
        }
        inspector_sep(ui);
        if ui_pill_btn(ui, "Clear thumbnails", w, false, true).on_hover_text("They are made again as you open boards. Your images are not touched.").clicked() {
            let n = storage::clear_thumb_cache();
            for a in &mut self.state.assets {
                a.thumb_name = None;
            }
            self.textures.clear();
            self.failed_tex.clear();
            self.schedule_save();
            self.show_toast(format!("Cleared {}", count(n, "thumbnail")), false);
        }
        imported
    }

    fn keep_before_restore(&self) -> bool {
        let json = serde_json::to_string(&self.state).ok();
        json.is_some_and(|j| std::fs::write(storage::data_root().join(BEFORE_RESTORE), j).is_ok())
    }

    pub(super) fn request_full_image(&mut self, asset_id: &str) {
        if self.full_textures.contains_key(asset_id) || self.loading_full.contains(asset_id) {
            return;
        }
        let cmd = self.asset_by_id(asset_id).map(|a| WorkerCmd::LoadFull {
            asset_id: a.id.clone(),
            file_name: a.file_name.clone(),
        });
        if let Some(cmd) = cmd {
            self.loading_full.insert(asset_id.into());
            let _ = self.worker.tx.send(cmd);
        }
    }

    pub(super) fn draw_lightbox(&mut self, ctx: &egui::Context) {
        let images: Vec<BoardItem> = match &self.lightbox {
            Some(_) => self.active_board().items.iter().filter(|i| i.r#type == "image").cloned().collect(),
            None => Vec::new(),
        };
        let Some(mut lb) = self.lightbox.take().filter(|_| !images.is_empty()) else {
            if self.fx.focus.take().is_some() {
                self.full_textures.clear();
                self.loading_full.clear();
            }
            self.fx.track(ctx, Slot::Focus, None);
            return;
        };
        let now = ctx.input(|i| i.time);
        let n = images.len();
        let mut idx = images.iter().position(|i| i.id == lb.item_id).unwrap_or(0);
        let sr = ctx.screen_rect();
        let small = sr.width() < 640.0;
        let opened = self.fx.focus.get_or_insert_with(|| FocusFx { since: now, ..Default::default() }).since;
        let t = ease_in(ctx, now, opened, OPEN_TIME);

        let (esc, left, right) =
            ctx.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        let mut close = esc;
        let mut step = right as i32 - left as i32;

        raise(ctx, focus_layer());
        egui::Area::new(focus_layer().id)
            .order(focus_layer().order)
            .fixed_pos(sr.min)
            .constrain(false)
            .show(ctx, |ui| {
                close |= ui.allocate_rect(sr, Sense::click_and_drag()).clicked();
                let p = ui.painter().clone();
                p.rect_filled(sr, 0.0, th().well.gamma_multiply(0.97 * t));

                let side = if small { 12.0 } else { 64.0 };
                let area = Rect::from_min_max(
                    pos2(sr.left() + side, sr.top() + 58.0),
                    pos2(sr.right() - side, sr.bottom() - if sr.height() < 420.0 { 14.0 } else { 58.0 }),
                );
                let area = Rect::from_center_size(area.center(), area.size() * (0.94 + 0.06 * t));
                let compare = lb.compare && n > 1;
                let (mut from, mut dir, mut since) = (None, 0.0, now);
                if let Some(f) = &self.fx.focus {
                    (from, dir, since) = (f.from.clone(), f.dir, f.switched);
                }
                let s = if from.is_some() { ease_in(ctx, now, since, SWITCH_TIME) } else { 1.0 };
                let shift = vec2((sr.width() * 0.12).min(90.0) * dir, 0.0);
                if s < 1.0 {
                    if let Some(old) = from.and_then(|id| images.iter().find(|i| i.id == id)) {
                        self.paint_focus_image(&p, sr, area.translate(-shift * s), old, (1.0 - s) * t);
                    }
                }
                let area = area.translate(shift * (1.0 - s));
                let mut shown = vec![(area, &images[idx])];
                if compare {
                    let (a, b) = if area.width() >= area.height() {
                        area.split_left_right_at_fraction(0.5)
                    } else {
                        area.split_top_bottom_at_fraction(0.5)
                    };
                    shown = vec![(a.shrink(6.0), &images[idx]), (b.shrink(6.0), &images[(idx + 1) % n])];
                }
                for (k, (r, it)) in shown.into_iter().enumerate() {
                    let dst = self.paint_focus_image(&p, sr, r, it, s * t);
                    ui.interact(dst, Id::new(("focus_img", k)), Sense::click_and_drag());
                }
                if let Some(f) = &mut self.fx.focus {
                    let cur = images[idx].asset_id.as_deref();
                    f.tex = cur
                        .and_then(|a| self.full_textures.get(a).or_else(|| self.textures.get(a).map(|s| &s.tex)))
                        .into_iter()
                        .chain(images.get((idx + 1) % n).and_then(|i| i.asset_id.as_deref()).and_then(|a| self.textures.get(a)).map(|s| &s.tex))
                        .cloned()
                        .collect();
                }

                ui.set_opacity(t);
                let p = ui.painter().clone();
                let cur = &images[idx];

                let mut x = sr.right() - 14.0;
                let y = sr.top() + 14.0;
                if focus_btn(ui, &mut x, y, Icon::X, "Close", "Close (Esc)", !small, Look::Primary).clicked() {
                    close = true;
                }
                if n > 1 {
                    let look = if lb.compare { Look::Active } else { Look::Plain };
                    if focus_btn(ui, &mut x, y, Icon::Columns, "Compare", "Compare with the next image", !small, look).clicked() {
                        lb.compare = !lb.compare;
                    }
                }
                if focus_btn(ui, &mut x, y, Icon::Palette, "Extract palette", "Extract the image's main colors", !small, Look::Plain)
                    .clicked()
                {
                    if let Some(aid) = &cur.asset_id {
                        self.request_extract_palette(aid);
                    }
                }
                let asset = cur.asset_id.as_deref().and_then(|a| self.asset_by_id(a));
                let title = asset.map_or("Reference", |a| a.name.as_str());
                let count = p.layout_no_wrap(format!("{} / {n}", idx + 1), FontId::proportional(12.0), th().text_sec);
                let left_edge = sr.left() + 16.0;
                let room = x - left_edge - count.size().x - 14.0;
                let mut job = egui::text::LayoutJob::simple_singleline(title.into(), FontId::proportional(14.0), th().text);
                job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
                let mut tx = left_edge;
                if room > 30.0 {
                    let g = p.layout_job(job);
                    tx += g.size().x + 10.0;
                    p.galley(pos2(left_edge, y + 16.0 - g.size().y * 0.5), g, th().text);
                }
                if tx + count.size().x < x {
                    p.galley(pos2(tx, y + 16.0 - count.size().y * 0.5), count, th().text_sec);
                }

                if n > 1 {
                    let inset = if small { 28.0 } else { 34.0 };
                    if round_btn(ui, pos2(sr.left() + inset, sr.center().y), true, "Previous (←)").clicked() {
                        step = -1;
                    }
                    if round_btn(ui, pos2(sr.right() - inset, sr.center().y), false, "Next (→)").clicked() {
                        step = 1;
                    }
                }

                let colors = asset.map(|a| a.palette.clone()).unwrap_or_default();
                for (r, hx) in palette_chips(sr, colors.len()).into_iter().zip(&colors) {
                    let resp = ui
                        .interact(r, Id::new(("focus_chip", hx)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("Copy {hx}"));
                    let h = hover_t(ui, &resp);
                    let col = parse_hex(hx).unwrap_or(th().button);
                    let r = r.translate(vec2(0.0, -2.0 * h));
                    p.rect_filled(r, 8.0, col);
                    p.rect_stroke(r, 8.0, Stroke::new(1.0 + 0.5 * h, th().ink((50.0 + 110.0 * h) as u8)), StrokeKind::Inside);
                    if r.width() >= 58.0 {
                        p.text(r.center(), Align2::CENTER_CENTER, hx, FontId::monospace(10.5), on_color(col));
                    }
                    if resp.clicked() {
                        self.copy_text(hx, &format!("Copied {hx}"));
                    }
                }
            });
        self.fx.track(ctx, Slot::Focus, Some(focus_layer()));

        if close {
            return;
        }
        if step != 0 && n > 1 {
            let old = images[idx].id.clone();
            idx = (idx as i32 + step).rem_euclid(n as i32) as usize;
            lb.item_id = images[idx].id.clone();
            if let Some(f) = &mut self.fx.focus {
                (f.from, f.dir, f.switched) = (Some(old), step as f32, now);
            }
            if let Some(aid) = &images[idx].asset_id {
                self.request_full_image(aid);
            }
            ctx.request_repaint();
        }
        self.lightbox = Some(lb);
    }

    pub(super) fn draw_toast(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if matches!(self.toast, Some((_, _, _, exp)) if now >= exp) {
            self.toast = None;
            self.flow.toast_undo = None;
            return;
        }
        let undo = self.toast_can_undo();
        let Some((ref msg, is_err, started, exp)) = self.toast else { return };
        let in_t = ((now - started).as_secs_f32() / motion::secs(0.18).max(1e-4)).clamp(0.0, 1.0);
        let out_rem = (exp - now).as_secs_f32();
        let out_t = (out_rem / 0.24).clamp(0.0, 1.0);
        let in_e = egui::emath::easing::cubic_out(in_t);
        let out_e = egui::emath::easing::cubic_in_out(out_t);

        let order = if self.popup.is_some() { Order::Middle } else { Order::Tooltip };
        let mut p = ctx.layer_painter(LayerId::new(order, Id::new("toast_layer")));
        p.set_opacity(in_e.min(out_e));
        let sr = ctx.screen_rect();
        let mut l = ToastLayout::new(&p, sr, msg, is_err, if undo { 58.0 } else { 0.0 });
        if self.fx.focus.is_some() || self.fx.dialog.is_some() {
            l.rect = l.rect.translate(vec2(0.0, sr.top() + 56.0 - l.rect.top()));
        }
        let r = l.rect.translate(vec2(0.0, (1.0 - in_e) * 14.0 + (1.0 - out_e) * 8.0));
        let (fill, edge) = if is_err {
            (lerp_color(th().elevated, th().danger, 0.22), th().danger)
        } else {
            (th().elevated, th().ink(34))
        };
        p.add(shadow().as_shape(r, 10.0));
        p.rect_filled(r, 10.0, fill);
        p.rect_stroke(r, 10.0, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        if let Some(c) = l.color {
            let chip = Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(14.0));
            p.rect_filled(chip, 4.0, c);
            p.rect_stroke(chip, 4.0, Stroke::new(1.0_f32, th().ink(70)), StrokeKind::Inside);
        }
        p.galley(pos2(r.left() + l.lead, r.center().y - l.text.size().y * 0.5), l.text, th().text);
        if undo {
            let b = Rect::from_center_size(pos2(r.right() - 32.0, r.center().y), vec2(52.0, 24.0));
            let resp = egui::Area::new(Id::new("toast_undo"))
                .order(order)
                .fixed_pos(b.min)
                .constrain(false)
                .show(ctx, |ui| ui.allocate_exact_size(b.size(), Sense::click()).1)
                .inner
                .on_hover_cursor(CursorIcon::PointingHand);
            let h = ease(ctx, resp.id.with("hov"), resp.hovered(), T_HOVER);
            p.rect_filled(b, R_SM, th().accent.gamma_multiply(0.16 + 0.2 * h));
            p.text(b.center(), Align2::CENTER_CENTER, "Undo", FontId::proportional(12.5), lerp_color(th().accent_bright, th().text, h));
            if resp.clicked() {
                self.use_toast_undo();
                return;
            }
            if resp.hovered() && out_rem < 1.0 {
                if let Some(t) = &mut self.toast {
                    t.3 = now + Duration::from_secs(1);
                }
            }
        }

        if in_t < 1.0 || out_rem < 0.26 {
            ctx.request_repaint();
        } else {
            let sleep_ms = ((out_rem - 0.24) * 1000.0).max(16.0) as u64;
            ctx.request_repaint_after(Duration::from_millis(sleep_ms));
        }
    }
}

const BEFORE_RESTORE: &str = "before-restore.json";
const OPEN_TIME: f32 = 0.18;
const CLOSE_TIME: f32 = 0.13;
const RESIZE_TIME: f32 = 0.22;
const TAB_TIME: f32 = 0.20;
const SWITCH_TIME: f32 = 0.22;

pub(super) struct Fx {
    pub(super) settings_tab: &'static str,
    dialog: Option<DialogFx>,
    focus: Option<FocusFx>,
    slots: [SlotFx; 4],
    tab_since: f64,
    tab_dir: f32,
}

impl Default for Fx {
    fn default() -> Self {
        Self { settings_tab: "appearance", dialog: None, focus: None, slots: Default::default(), tab_since: f64::MIN, tab_dir: 0.0 }
    }
}

struct DialogFx {
    title: String,
    since: f64,
    height: f32,
    was: f32,
    resized: f64,
}

#[derive(Default)]
struct FocusFx {
    since: f64,
    from: Option<String>,
    dir: f32,
    switched: f64,
    tex: Vec<TextureHandle>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Slot {
    Popup,
    Dialog,
    Focus,
    Bar,
}

#[derive(Default)]
struct SlotFx {
    last: Vec<egui::epaint::ClippedShape>,
    tex: Vec<TextureHandle>,
    closing: Option<f64>,
    from: Pos2,
}

impl Fx {
    #[cfg(test)]
    pub(super) fn show_tab(&mut self, tab: &'static str) {
        self.settings_tab = tab;
    }

    #[cfg(test)]
    pub(super) fn dialog_rect(&self, sr: Rect) -> Rect {
        let h = self.dialog.as_ref().map_or(0.0, |d| d.height);
        let w = 460.0_f32.min(sr.width() - 20.0);
        let settings = self.dialog.as_ref().is_some_and(|d| d.title == "Settings");
        let y = if settings { sr.top() + settings_top(sr) } else { (sr.center().y - h * 0.5).max(sr.top() + 10.0) };
        Rect::from_min_size(pos2(sr.center().x - w * 0.5, y), vec2(w, h))
    }

    pub(super) fn track(&mut self, ctx: &egui::Context, slot: Slot, live: Option<LayerId>) {
        let now = ctx.input(|i| i.time);
        let tex = self.focus.as_ref().filter(|_| slot == Slot::Focus).map(|f| f.tex.clone());
        let s = &mut self.slots[slot as usize];
        if let Some(layer) = live {
            s.last = ctx.graphics(|g| g.get(layer).map(|l| l.all_entries().cloned().collect())).unwrap_or_default();
            s.tex = tex.unwrap_or_default();
            s.closing = None;
            return;
        }
        if s.last.is_empty() {
            return;
        }
        let since = *s.closing.get_or_insert(now);
        let t = ((now - since) as f32 / CLOSE_TIME).clamp(0.0, 1.0).max(if motion::level() == motion::Level::Off { 1.0 } else { 0.0 });
        if t >= 1.0 {
            *s = SlotFx::default();
            return;
        }
        ctx.request_repaint();
        let sr = ctx.screen_rect();
        let full = motion::level() == motion::Level::Full;
        let (from, k, lift) = match slot {
            Slot::Popup => (s.from, 1.0 - 0.03 * t, 0.0),
            Slot::Bar => (sr.center(), 1.0, -6.0 * t),
            _ => (sr.center(), 1.0 - 0.03 * t, 0.0),
        };
        let (k, lift) = if full { (k, lift) } else { (1.0, 0.0) };
        let tf = egui::emath::TSTransform::new(from.to_vec2() * (1.0 - k) + vec2(0.0, lift), k);
        let mut p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new(("closing", slot as u8))));
        p.set_opacity(1.0 - egui::emath::easing::quadratic_out(t));
        for e in &s.last {
            let mut shape = e.shape.clone();
            if !shape.visual_bounding_rect().contains_rect(sr) {
                shape.transform(tf);
            }
            p.with_clip_rect(tf * e.clip_rect.intersect(sr).expand(1.0)).add(shape);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum DialogOut {
    Open,
    Cancel,
    Confirm,
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    Primary,
    Active,
    Danger,
}

// only the picture grows, clicks already land where things end up
fn grow(ctx: &egui::Context, layer: LayerId, from: Pos2, e: f32) {
    if e >= 1.0 || motion::level() != motion::Level::Full {
        return;
    }
    let k = 0.95 + 0.05 * e;
    let tf = egui::emath::TSTransform::new(from.to_vec2() * (1.0 - k), k);
    let sr = ctx.screen_rect();
    ctx.graphics_mut(|g| {
        let Some(list) = g.get_mut(layer) else { return };
        for i in 0..list.next_idx().0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                if !s.shape.visual_bounding_rect().contains_rect(sr) {
                    s.shape.transform(tf);
                    s.clip_rect = tf * s.clip_rect;
                }
            });
        }
    });
}

fn settings_top(sr: Rect) -> f32 {
    ((sr.height() - 500.0) * 0.5).max(10.0)
}

fn dialog_layer() -> LayerId {
    LayerId::new(Order::Foreground, Id::new("dialog_area"))
}

fn focus_layer() -> LayerId {
    LayerId::new(Order::Foreground, Id::new("focus_area"))
}

fn raise(ctx: &egui::Context, layer: LayerId) {
    if !ctx.memory(|m| m.any_popup_open()) {
        ctx.move_to_top(layer);
    }
}

fn ease_in(ctx: &egui::Context, now: f64, since: f64, dur: f32) -> f32 {
    let t = ((now - since) as f32 / motion::secs(dur).max(1e-4)).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    egui::emath::easing::cubic_out(t)
}

fn hover_t(ui: &egui::Ui, resp: &egui::Response) -> f32 {
    let on = resp.hovered() || resp.has_focus();
    ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hov"), on, motion::secs(0.12), egui::emath::easing::cubic_out)
}

fn shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(110) }
}

fn panel_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(th().elevated)
        .stroke(rim())
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .shadow(shadow())
}

fn on_color(c: Color32) -> Color32 {
    let luma = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if luma > 150.0 { Color32::from_black_alpha(220) } else { Color32::WHITE }
}

fn look_colors(look: Look, h: f32) -> (Color32, Color32, Color32) {
    let t = th();
    match look {
        Look::Plain => (lerp_color(t.button, t.button_hover, h), t.ink((26.0 + 24.0 * h) as u8), t.text),
        Look::Primary => {
            let f = lerp_color(t.accent, t.accent_bright, h * 0.7);
            (f, t.ink(30), on_color(f))
        }
        Look::Active => (lerp_color(t.button, t.accent, 0.35 + 0.15 * h), t.accent_bright, t.text),
        Look::Danger => {
            let f = lerp_color(t.danger, Color32::WHITE, h * 0.12);
            (f, t.ink(30), on_color(f))
        }
    }
}

fn paint_btn(ui: &egui::Ui, r: Rect, resp: &egui::Response, look: Look, radius: f32) -> Color32 {
    let (fill, edge, fg) = look_colors(look, hover_t(ui, resp));
    let r = r.shrink(1.5 * press(ui.ctx(), resp.id, resp.is_pointer_button_down_on()));
    ui.painter().rect_filled(r, radius, fill);
    ui.painter().rect_stroke(r, radius, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
    if resp.has_focus() {
        ui.painter().rect_stroke(r.expand(2.0), radius + 2.0, Stroke::new(1.5_f32, th().accent_bright), StrokeKind::Inside);
    }
    fg
}

fn dialog_btn(ui: &mut egui::Ui, label: &str, look: Look) -> egui::Response {
    let g = ui.painter().layout_no_wrap(label.into(), FontId::proportional(12.5), Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 30.0).max(76.0), 30.0), Sense::click());
    let fg = paint_btn(ui, r, &resp, look, 8.0);
    ui.painter().galley(r.center() - g.size() * 0.5, g, fg);
    resp
}

#[allow(clippy::too_many_arguments)]
fn focus_btn(ui: &egui::Ui, x: &mut f32, y: f32, icon: Icon, label: &str, tip: &str, wide: bool, look: Look) -> egui::Response {
    let g = ui.painter().layout_no_wrap(label.into(), FontId::proportional(12.5), Color32::PLACEHOLDER);
    let w = if wide { g.size().x + 42.0 } else { 34.0 };
    let r = Rect::from_min_size(pos2(*x - w, y), vec2(w, 32.0));
    *x -= w + 8.0;
    let resp = ui.interact(r, Id::new(("focus_btn", label)), Sense::click()).on_hover_text(tip);
    let fg = paint_btn(ui, r, &resp, look, 9.0);
    let ic = if wide { pos2(r.left() + 18.0, r.center().y) } else { r.center() };
    icons::draw(ui.painter(), Rect::from_center_size(ic, Vec2::splat(14.0)), icon, fg);
    if wide {
        ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y * 0.5), g, fg);
    }
    resp
}

fn round_btn(ui: &egui::Ui, c: Pos2, left: bool, tip: &str) -> egui::Response {
    let r = Rect::from_center_size(c, Vec2::splat(38.0));
    let resp = ui.interact(r, Id::new(("focus_step", left)), Sense::click()).on_hover_text(tip);
    let fg = paint_btn(ui, r, &resp, Look::Plain, 19.0);
    let d = if left { 1.0 } else { -1.0 };
    let pts = vec![c + vec2(2.5 * d, -6.0), c + vec2(-3.5 * d, 0.0), c + vec2(2.5 * d, 6.0)];
    ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0_f32, fg)));
    resp
}

fn palette_chips(sr: Rect, n: usize) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let gap = 8.0;
    let w = ((sr.width() - 24.0 + gap) / n as f32 - gap).clamp(12.0, 72.0);
    let left = sr.center().x - ((w + gap) * n as f32 - gap) * 0.5;
    (0..n)
        .map(|i| Rect::from_min_size(pos2(left + i as f32 * (w + gap), sr.bottom() - 45.0), vec2(w, 32.0)))
        .collect()
}

fn field_label(ui: &mut egui::Ui, label: &str) {
    ui.label(egui::RichText::new(label).size(11.5).color(th().text_sec));
    ui.add_space(2.0);
}

fn text_field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, focus: bool) {
    field_label(ui, label);
    let resp = ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(egui::RichText::new(hint).color(th().text_muted))
            .text_color(th().text)
            .background_color(th().well)
            .margin(egui::Margin::symmetric(9, 7))
            .desired_width(f32::INFINITY),
    );
    if focus {
        resp.request_focus();
    }
    ui.add_space(8.0);
}

pub(super) fn toggle_row(ui: &mut egui::Ui, label: &str, about: &str, on: &mut bool) -> bool {
    let w = ui.available_width();
    let p = ui.painter().clone();
    let text_w = (w - 56.0).max(60.0);
    let a = p.layout(label.into(), FontId::proportional(12.5), th().text, text_w);
    let b = p.layout(about.into(), FontId::proportional(11.0), th().text_sec, text_w);
    let (r, resp) = ui.allocate_exact_size(vec2(w, a.size().y + b.size().y + 14.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let h = hover_t(ui, &resp);
    let t = spring(ui.ctx(), resp.id.with("on"), *on as u8 as f32).clamp(0.0, 1.0);
    let held = press(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
    let top = r.top() + 6.0;
    let below = top + a.size().y + 2.0;
    p.galley(pos2(r.left(), top), a, th().text);
    p.galley(pos2(r.left(), below), b, th().text_sec);
    let track = Rect::from_center_size(pos2(r.right() - 19.0, r.center().y), vec2(36.0, 20.0));
    let fill = lerp_color(lerp_color(th().well, th().button_hover, h), th().accent, t);
    p.rect_filled(track, 10.0, fill);
    p.rect_stroke(track, 10.0, Stroke::new(1.0_f32, th().ink(40)), StrokeKind::Inside);
    let wide = 14.0 + 4.0 * held;
    let knob = Rect::from_min_size(pos2(track.left() + 3.0 + (30.0 - wide) * t, track.center().y - 7.0), vec2(wide, 14.0));
    p.rect_filled(knob, 7.0, lerp_color(th().text_sec, on_color(th().accent), t));
    if resp.has_focus() {
        focus_ring(&p, track.expand(3.0), 13.0);
    }
    resp.clicked()
}

struct ToastLayout {
    rect: Rect,
    text: Arc<egui::Galley>,
    lead: f32,
    color: Option<Color32>,
}

impl ToastLayout {
    fn new(p: &Painter, sr: Rect, msg: &str, is_err: bool, button: f32) -> Self {
        let color = if is_err { None } else { find_hex(msg) };
        let lead = if color.is_some() { 36.0 } else { 14.0 };
        let max = (sr.width() - 24.0 - lead - 14.0 - button).max(40.0);
        let text = p.layout(msg.into(), FontId::proportional(12.5), th().text, max);
        let size = vec2(text.size().x + lead + 14.0 + button, text.size().y + if button > 0.0 { 20.0 } else { 16.0 });
        let rect = Rect::from_min_size(pos2(sr.center().x - size.x * 0.5, sr.bottom() - 18.0 - size.y), size);
        Self { rect, text, lead, color }
    }
}

fn find_hex(msg: &str) -> Option<Color32> {
    msg.match_indices('#').find_map(|(i, _)| {
        let h = msg.get(i + 1..i + 7)?;
        h.bytes().all(|b| b.is_ascii_hexdigit()).then(|| parse_hex(h)).flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, size: Vec2, f: impl FnMut(&egui::Context)) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
        let _ = ctx.run(input, f);
    }

    #[test]
    fn toast_is_one_line_at_any_width_and_after_any_other_toast() {
        let ctx = egui::Context::default();
        for size in [vec2(320.0, 240.0), vec2(780.0, 500.0), vec2(1600.0, 900.0)] {
            for msg in ["OK", "Copied #D6D1CF", "Click-through off", "Copied #D6D1CF"] {
                frame(&ctx, size, |ctx| {
                    let sr = ctx.screen_rect();
                    let l = ToastLayout::new(&ctx.debug_painter(), sr, msg, false, 0.0);
                    assert_eq!(l.text.rows.len(), 1, "{msg} at {size:?}");
                    assert_eq!(l.color.is_some(), msg.contains('#'));
                    assert!(sr.contains_rect(l.rect) && l.rect.height() < 40.0);
                });
            }
            frame(&ctx, size, |ctx| {
                let sr = ctx.screen_rect();
                let l = ToastLayout::new(&ctx.debug_painter(), sr, &"long words here ".repeat(40), true, 58.0);
                assert!(l.text.rows.len() > 1 && l.rect.left() >= 11.0 && l.rect.right() <= sr.right() - 11.0);
            });
        }
    }

    #[test]
    fn hex_is_found_only_when_complete() {
        assert_eq!(find_hex("Copied #D6D1CF"), Some(Color32::from_rgb(0xD6, 0xD1, 0xCF)));
        assert_eq!(find_hex("Board #12 é#é é"), None);
    }
}

fn clicked_away(ctx: &egui::Context, opened: Pos2) -> bool {
    let away = ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_none_or(|p| p.distance(opened) > 2.0));
    away && !ctx.is_pointer_over_area()
}
