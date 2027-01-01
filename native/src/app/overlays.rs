use super::*;

impl RefboardApp {
    pub(super) fn draw_popups(&mut self, ctx: &egui::Context) {
        let Some(popup) = self.popup.take() else {
            self.fx.track(ctx, Slot::Popup, None);
            return;
        };
        let layer = match &popup {
            Popup::Board => "board_menu_area",
            Popup::Add => "add_menu_area",
            Popup::ShapeTool { .. } => "shape_tool_menu_area",
            Popup::Swatch { .. } => "swatch_menu_area",
            Popup::Context { .. } => "ctx_menu_area",
        };
        let layer = LayerId::new(Order::Foreground, Id::new(layer));
        let menu_h = (ctx.screen_rect().height() - TOPBAR_H - 28.0).max(80.0);
        let age = (Instant::now() - self.popup_opened_at).as_secs_f32();
        let pop_t = (age / motion::secs(0.15).max(1e-4)).clamp(0.0, 1.0);
        let pop_ease = egui::emath::easing::cubic_out(pop_t);
        let from = match &popup {
            Popup::Board => ctx.read_response(Id::new("board_sel_btn")).map_or(pos2(60., TOPBAR_H), |r| r.rect.center_bottom()),
            Popup::Add => {
                ctx.read_response(Id::new("top_add")).map_or(pos2(ctx.screen_rect().right() - 200.0, TOPBAR_H), |r| r.rect.center_bottom())
            }
            Popup::ShapeTool { pos } | Popup::Swatch { pos, .. } | Popup::Context { pos, .. } => *pos,
        };
        if pop_t < 1.0 {
            ctx.request_repaint();
        }
        let mut keep = true;
        match popup {
            Popup::Board => {
                let menu_w = 264.0;
                let left = ctx.read_response(Id::new("board_sel_btn")).map_or(8., |r| r.rect.left());
                let x = left.clamp(8., (ctx.screen_rect().right() - menu_w - 16.).max(8.));
                egui::Area::new(Id::new("board_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos2(x, TOPBAR_H + 5.0))
                    .show(ctx, |ui| {
                        float(ui, egui::Margin::same(4), pop_t, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            ui.set_max_height(menu_h);
                            egui::ScrollArea::vertical().max_height(menu_h).show(ui, |ui| {
                                menu_header(ui, "Boards");
                                let mut recent: Vec<_> = self.state.boards.iter().collect();
                                let active = &self.state.active_board_id;
                                let order = |b: &&crate::model::Board| (&b.id != active, std::cmp::Reverse(b.updated_at.max(b.created_at)));
                                if recent.len() > 4 {
                                    recent.select_nth_unstable_by_key(4, order);
                                    recent.truncate(4);
                                }
                                recent.sort_by_key(order);
                                let mut go = None;
                                for b in recent {
                                    let on = &b.id == active;
                                    let back = ui.painter().add(egui::Shape::Noop);
                                    let resp = menu_row(ui, menu_w, None, &b.name, Some(&b.items.len().to_string()), false, false);
                                    if on {
                                        ui.painter().set(back, egui::Shape::rect_filled(resp.rect, R_SM, th().ink(SELECT)));
                                    }
                                    let dot = pos2(resp.rect.left() + 16.0, resp.rect.center().y);
                                    ui.painter().circle_filled(dot, 4.0, parse_hex(&b.color).unwrap_or(th().accent));
                                    if resp.on_hover_text(&b.name).clicked() {
                                        go = Some(b.id.clone());
                                    }
                                }
                                if let Some(id) = go {
                                    self.switch_board(id);
                                    keep = false;
                                }
                                keep &= !self.action_rows(ui, menu_w, &["boards"]);
                                menu_sep(ui);
                                keep &= !self.action_rows(ui, menu_w, &["new_board", "new_whiteboard", "rename_board", "dup_board"]);
                                if self.state.boards.len() > 1 {
                                    keep &= !self.action_rows(ui, menu_w, &["delete_board"]);
                                }
                                menu_sep(ui);
                                menu_header(ui, "Files");
                                keep &= !self.action_rows(ui, menu_w, &["open", "export", "picture", "pages"]);
                            });
                        });
                    });
                let over_top = ctx.input(|i| i.pointer.hover_pos().map(|p| p.y <= TOPBAR_H).unwrap_or(false));
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() && !over_top {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::Board);
                }
            }
            Popup::Add => {
                let sr = ctx.screen_rect();
                let menu_w = 224.0;
                let btn = ctx.read_response(Id::new("top_add")).map_or(sr.right() - 200.0, |r| r.rect.center().x);
                let x = (btn - menu_w * 0.5).clamp(8.0, (sr.right() - menu_w - 18.0).max(8.0));
                egui::Area::new(Id::new("add_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos2(x, TOPBAR_H + 5.0))
                    .show(ctx, |ui| {
                        float(ui, egui::Margin::same(4), pop_t, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            let c = self.viewport_center_world();
                            ui.set_max_height(menu_h);
                            egui::ScrollArea::vertical().max_height(menu_h).show(ui, |ui| {
                            menu_header(ui, "Sources");
                            keep &= !self.action_rows(ui, menu_w, &["import", "paste", "add_image_url", "add_link"]);
                            keep &= !self.action_rows(ui, menu_w, &["eyedropper"]);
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
                    self.popup = Some(Popup::Add);
                }
            }
            Popup::ShapeTool { pos } => {
                let menu_w = 186.0;
                egui::Area::new(Id::new("shape_tool_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos)
                    .show(ctx, |ui| {
                        float(ui, egui::Margin::same(4), pop_t, |ui| {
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
                    self.popup = Some(Popup::ShapeTool { pos });
                }
            }
            Popup::Swatch { pos, hex } => {
                let menu_w = 168.0;
                let clamped = pos2(
                    pos.x.min(ctx.screen_rect().right() - menu_w - 16.0).max(8.0),
                    pos.y.min(ctx.screen_rect().bottom() - 80.0).max(8.0),
                );
                egui::Area::new(Id::new("swatch_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(clamped)
                    .show(ctx, |ui| {
                        float(ui, egui::Margin::same(4), pop_t, |ui| {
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
                    self.popup = Some(Popup::Swatch { pos, hex });
                }
            }
            Popup::Context { pos, item_id, world_pt } => {
                let menu_w = 228.0;
                let clamped = pos2(
                    pos.x.min(ctx.screen_rect().right() - menu_w - 20.0).max(8.0),
                    pos.y.min(ctx.screen_rect().bottom() - 320.0).max(8.0),
                );
                egui::Area::new(Id::new("ctx_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(clamped)
                    .show(ctx, |ui| {
                        float(ui, egui::Margin::same(4), pop_t, |ui| {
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
                                        if menu_row(ui, menu_w, Some(Icon::Cutout), "Remove background", None, false, false).clicked() {
                                            self.remove_bg(&it);
                                            keep = false;
                                        }
                                        if menu_row(ui, menu_w, Some(Icon::Shuffle), "Try other colours", None, false, false).clicked() {
                                            if let Some(ref aid) = it.asset_id { self.request_shuffle_palette(aid, None); }
                                            keep = false;
                                        }
                                        if menu_row(ui, menu_w, Some(Icon::Fit), if it.fit.as_deref() == Some("cover") { "Show the whole image" } else { "Fill the box" }, None, false, false).clicked() {
                                            self.push_undo();
                                            if let Some(s) = self.active_board_mut().items.iter_mut().find(|x| x.id == it.id) {
                                                s.fit = Some(if s.fit.as_deref() == Some("cover") { "contain" } else { "cover" }.into());
                                            }
                                            self.schedule_save();
                                            keep = false;
                                        }
                                        let single = if self.selected.len() == 1 { Some(&it) } else { None };
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.add_space(2.0);
                                            if self.image_edit_buttons(ui, single) {
                                                keep = false;
                                            }
                                            for (id, icon, by) in [("rot_ccw", Icon::RotateCcw, -90.0), ("rot_cw", Icon::RotateCw, 90.0)] {
                                                if ui_icon_btn(ui, icon, 16.0, ROW, false, false, &tip(id, "")).clicked() {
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
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.add_space(2.0);
                                    if ui_icon_btn(ui, Icon::Bold, 16.0, ROW, it.bold, false, "Bold").clicked() {
                                        self.toggle_text_prop(&it.id, "bold", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Italic, 16.0, ROW, it.italic, false, "Italic").clicked() {
                                        self.toggle_text_prop(&it.id, "italic", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Underline, 16.0, ROW, it.underline, false, "Underline").clicked() {
                                        self.toggle_text_prop(&it.id, "underline", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Strikethrough, 16.0, ROW, it.strikethrough, false, "Strikethrough").clicked() {
                                        self.toggle_text_prop(&it.id, "strike", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::Heading, 16.0, ROW, is_h, false, "Heading").clicked() {
                                        self.toggle_text_prop(&it.id, "heading", ui.painter());
                                    }
                                    if ui_icon_btn(ui, Icon::BulletList, 16.0, ROW, it.bullet_list, false, "Bulleted list").clicked() {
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
                                    let inside = egui::Frame::NONE.inner_margin(egui::Margin { left: 10, right: 10, top: 2, bottom: 4 });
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
                                        menu_header(ui, "Arrange");
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 2.;
                                            for id in ["al_left", "al_center", "al_right", "al_top", "al_middle", "al_bottom"] {
                                                let a = action(id);
                                                if ui_icon_btn(ui, a.icon.unwrap(), 14., 26., false, false, &tip(id, "")).clicked() {
                                                    self.run_actions(ctx, [id]);
                                                    keep = false;
                                                }
                                            }
                                        });
                                        if self.selected.len() >= 3 {
                                            keep &= !self.action_rows(ui, menu_w, &["dist_h", "dist_v"]);
                                        }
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
                                    self.modal = Some(Modal::AddUrl { is_image: true, url: String::new(), title: String::new(), note: String::new(), anchor: (world_pt.x, world_pt.y), wrong: None });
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
                                if in_line(ui, |ui| self.arrange_buttons(ui)) { keep = false; }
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
                    self.popup = Some(Popup::Context { pos, item_id, world_pt });
                }
            }
        }
        self.fx.slots[Slot::Popup as usize].origin = Some(from);
        grow(ctx, layer, from, pop_ease);
        self.fx.track(ctx, Slot::Popup, Some(layer));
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
                let out = self.dialog(ctx, "New board", 460.0, "Create board", Look::Primary, None, |_, ui, first| {
                    text_field(ui, "Name", name, "Untitled", first, None);
                    Self::new_board_form(ui, preset, layout);
                });
                if out == DialogOut::Confirm {
                    self.create_board(std::mem::take(name), *preset, *layout);
                }
                keep = out == DialogOut::Open;
            }
            Modal::RenameBoard { board_id, name } => {
                let out = self.dialog(ctx, "Rename board", 340.0, "Save", Look::Primary, None, |_, ui, first| {
                    text_field(ui, "Name", name, "Board name", first, None);
                });
                if out == DialogOut::Confirm {
                    self.rename_board(board_id, name);
                }
                keep = out == DialogOut::Open;
            }
            Modal::DeleteBoardConfirm { board_id, name } => {
                let n = self.state.boards.iter().find(|b| &b.id == board_id).map_or(0, |b| b.items.len());
                let out = self.dialog(ctx, "Delete board?", 360.0, "Delete board", Look::Danger, None, |_, ui, _| {
                    let what = if n == 0 { format!("“{name}”") } else { format!("“{name}” and its {}", count(n, "item")) };
                    ui.label(say(format!("This deletes {what}. You can undo it for 7 seconds."), ty::body(), th().text_sec));
                });
                if out == DialogOut::Confirm {
                    self.delete_board(board_id);
                }
                keep = out == DialogOut::Open;
            }
            Modal::AddUrl { is_image, url, title, note, anchor, wrong } => {
                let heading = if *is_image { "Image from the web" } else { "Website link" };
                let out = self.dialog(ctx, heading, 400.0, "Add", Look::Primary, None, |_, ui, first| {
                    if text_field(ui, "Address", url, "https://", first, *wrong) {
                        *wrong = None;
                    }
                    if !*is_image {
                        text_field(ui, "Title", title, "Optional", false, None);
                    }
                    text_field(ui, "Notes", note, "Optional", false, None);
                });
                keep = out == DialogOut::Open;
                if out == DialogOut::Confirm {
                    *wrong = address_problem(url);
                    if wrong.is_some() {
                        keep = true;
                        ctx.memory_mut(|m| m.request_focus(Id::new(("field", "Address"))));
                    } else {
                        let raw = url.trim();
                        let normalized = web_address(raw).unwrap_or_else(|| format!("https://{raw}"));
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
                keep = self.draw_settings(ctx);
                if !keep {
                    self.schedule_view_save();
                }
            }
            Modal::Quit { error } => {
                let (title, main) = if error.is_some() { ("Your boards are not saved", "Try again") } else { ("Save your changes?", "Save and quit") };
                let out = self.dialog(ctx, title, 420.0, main, Look::Primary, Some("Quit without saving"), |_, ui, _| match error {
                    Some(e) => {
                        ui.label(say(save_trouble(e), ty::body(), th().text_sec)).on_hover_text(e.as_str());
                    }
                    None => {
                        let msg = "Automatic saving is off, and your boards have changes that are not saved yet.";
                        ui.label(say(msg, ty::body(), th().text_sec));
                    }
                });
                keep = out == DialogOut::Open;
                if out == DialogOut::Aside {
                    (self.unsaved, self.pending_save, self.save_dirty_at) = (false, None, None);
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

    #[allow(clippy::too_many_arguments)]
    fn dialog(
        &mut self,
        ctx: &egui::Context,
        title: &str,
        width: f32,
        confirm: &str,
        look: Look,
        aside: Option<&str>,
        body: impl FnOnce(&mut Self, &mut egui::Ui, bool),
    ) -> DialogOut {
        let first = !self.fx.dialog.as_ref().is_some_and(|d| d.title == title);
        let sr = ctx.screen_rect();
        let mut out = DialogOut::Open;
        let dismissed = self.overlay(ctx, title, width, None, look == Look::Danger, 20, |app, ui, first| {
            if overlay_title(ui, title, "") {
                out = DialogOut::Cancel;
            }
            scroll_area(ui, title, (sr.height() - 160.0).max(48.0), th().elevated, |ui| body(app, ui, first));
            ui.add_space(16.0);
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
            let mut right = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
            right.spacing_mut().item_spacing.x = 8.0;
            if dialog_btn(&mut right, confirm, look, 32.0).clicked() {
                out = DialogOut::Confirm;
            }
            if dialog_btn(&mut right, "Cancel", Look::Plain, 32.0).clicked() {
                out = DialogOut::Cancel;
            }
            if let Some(label) = aside {
                let mut left = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
                left.add_space(-12.0);
                if dialog_btn(&mut left, label, Look::Quiet, 32.0).clicked() {
                    out = DialogOut::Aside;
                }
            }
        });
        if out != DialogOut::Open {
            out
        } else if dismissed {
            DialogOut::Cancel
        } else if ctx.input(|i| i.key_pressed(Key::Enter)) && !first {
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
                ui.painter().rect_filled(sr, 0.0, Color32::from_black_alpha((128.0 * t) as u8));
                dismissed |= light_dismiss && back.clicked();

                let y = top.map_or((sr.center().y - shown_h * 0.5).max(sr.top() + 10.0), |d| sr.top() + d);
                let place = Rect::from_min_size(pos2(sr.center().x - w * 0.5, y), vec2(w, sr.height()));
                ui.interact(
                    Rect::from_min_size(place.min, vec2(w, last_h)),
                    ui.id().with("panel"),
                    Sense::click_and_drag(),
                );
                let r = ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
                    let (solid, inside) = if last_h > 0.0 { stages(t) } else { (0.0, 0.0) };
                    ui.set_opacity(solid);
                    let back = ui.painter().add(egui::Shape::Noop);
                    let outer = ui.clip_rect();
                    if last_h > 0.0 {
                        let seen = Rect::from_min_size(place.min, vec2(w, shown_h));
                        ui.painter().set(back, panel(seen, R_LG, th().elevated, Lift::Dialog));
                        ui.set_clip_rect(outer.intersect(seen));
                    }
                    ui.set_opacity(inside);
                    let bare = egui::Frame::NONE.inner_margin(egui::Margin::same(margin));
                    bare.show(ui, |ui| {
                        ui.set_width(w - 2.0 * margin as f32);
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

    fn draw_settings(&mut self, ctx: &egui::Context) -> bool {
        const NAV: f32 = 140.0;
        let tabs = [("appearance", "Appearance"), ("window", "Window"), ("keys", "Shortcuts"), ("storage", "Storage"), ("updates", "Updates"), ("about", "About")];
        let tabs: Vec<_> = tabs.into_iter().filter(|t| t.0 != "keys" || cfg!(target_os = "windows")).collect();
        let sr = ctx.screen_rect();
        let place = settings_rect(sr);
        let side = sr.width() >= SETTINGS_WIDE;
        let (mut close, mut imported, mut go) = (false, false, None);
        let cur = self.fx.settings_tab;
        let dismissed = self.overlay(ctx, "Settings", place.width(), Some(place.top() - sr.top()), true, 20, |app, ui, _| {
            close = overlay_title(ui, "Settings", "");
            let all = Rect::from_min_max(ui.cursor().min, pos2(ui.max_rect().right(), place.bottom() - 20.0));
            ui.allocate_rect(all, Sense::hover());
            let mut body = all;
            if side {
                let mut nav = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(all.min - vec2(10.0, 0.0), vec2(NAV, all.height()))));
                nav.spacing_mut().item_spacing.y = 2.0;
                for (id, name) in &tabs {
                    if nav_row(&mut nav, name, *id == cur).clicked() {
                        go = Some(*id);
                    }
                }
                body.min.x += NAV + 10.0;
            } else {
                let mut top = ui.new_child(egui::UiBuilder::new().max_rect(all));
                let cols = if all.width() < 400.0 { 3 } else { tabs.len() };
                top.spacing_mut().item_spacing.y = 4.0;
                for (n, row) in tabs.chunks(cols).enumerate() {
                    let picked = segmented_control(&mut top, Id::new(("settings_tabs", n)), row, cur);
                    go = go.or(picked);
                }
                body.min.y = top.min_rect().bottom() + 12.0;
            }
            let e = ease_in(ui.ctx(), ui.input(|i| i.time), app.fx.tab_since, T_STATE);
            let mut page = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt(cur));
            page.multiply_opacity(e);
            scroll_area(&mut page, cur, body.height(), th().elevated, |ui| match cur {
                "window" => close |= app.window_settings(ui),
                "keys" => app.keys_settings(ui),
                "storage" => imported = app.storage_settings(ui),
                "updates" => app.update_section(ui),
                "about" => {
                    app.about_section(ui);
                    group_sep(ui);
                    close |= app.action_rows(ui, ui.available_width(), &["shortcuts", "welcome"]);
                }
                _ => app.appearance_section(ui),
            });
        });
        if let Some(t) = go.filter(|t| *t != cur) {
            self.fx.tab_since = ctx.input(|i| i.time);
            self.fx.settings_tab = t;
        }
        !(dismissed || close || imported)
    }

    fn window_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let ctx = ui.ctx().clone();
        let mut opacity = (self.state.settings.canvas_opacity * 100.0).round();
        let slider = slide_row(ui, "Window opacity", &mut opacity, 15.0..=100.0, false, "%");
        if slider.double_clicked() {
            opacity = 100.0;
        }
        if slider.changed() || slider.double_clicked() {
            self.state.settings.canvas_opacity = opacity / 100.0;
            win32::set_window_opacity(self.hwnd, self.state.settings.canvas_opacity);
            self.schedule_save();
        }
        ui.add_space(6.0);
        let mut pinned = self.always_on_top;
        if toggle_row(ui, "Always on top", "", &mut pinned) {
            self.toggle_pin(&ctx);
        }
        let mut changed = toggle_row(
            ui,
            "Keep top bar visible",
            "When off, move the pointer to the top edge to show it.",
            &mut self.state.settings.pin_topbar,
        );
        changed |= toggle_row(ui, "Show frame rate", "At the bottom left.", &mut self.state.settings.show_fps);
        if cfg!(target_os = "windows")
            && toggle_row(
                ui,
                "Keep running in the tray",
                "Close the window to hide it. Press Ctrl+Q to quit.",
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
        group_sep(ui);
        let width = ui.available_width();
        for (id, label) in [
            ("panels", if self.panels_hidden { "Show panels" } else { "Hide panels" }),
            ("full_screen", if self.full_screen { "Exit full screen" } else { "Enter full screen" }),
            ("click_through", "Enable click-through"),
        ] {
            let a = action(id);
            let row = menu_row(ui, width, a.icon, label, keys(id).as_deref(), false, false);
            let row = if id == "click_through" {
                row.on_hover_text("Clicks go to the app underneath. Use the shortcut to turn this off.")
            } else {
                row
            };
            if row.clicked() {
                self.run_actions(&ctx, [id]);
                return true;
            }
        }
        group_sep(ui);
        self.action_rows(ui, width, &["quit"])
    }

    fn storage_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut imported = false;
        if toggle_row(ui, "Save automatically", on_mac("Boards are written to this computer as you work. When off, press Ctrl+S.", "Boards are written to this computer as you work. When off, press Cmd+S."), &mut self.state.settings.auto_save) {
            self.save_dirty_at = Some(Instant::now());
        }
        ui.add_space(10.0);
        setting_name(ui, "Where your boards and images are");
        let root = storage::data_root();
        ui.label(say(root.display().to_string(), ty::small(), th().text_sec));
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        if text_btn(ui, "Open folder").clicked() {
            let _ = open::that(root);
        }
        inspector_sep(ui);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            setting_name(ui, "Backup of all boards");
            field_label(ui, "Images are not included; use Save a copy for those.");
        });
        let (mut save, mut restore) = (false, false);
        ui.horizontal_wrapped(|ui| {
            save = text_btn(ui, "Save backup (JSON)…").clicked();
            restore = text_btn(ui, "Restore backup (JSON)…").clicked();
        });
        if save {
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
        if restore {
            if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                let parsed = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<AppState>(&t).ok());
                match parsed.filter(|s| !s.boards.is_empty()) {
                    Some(_) if !self.keep_before_restore() => {
                        self.show_toast("Nothing was restored: the boards you have now could not be saved first.", true);
                    }
                    Some(parsed) => {
                        self.state = parsed;
                        self.state.follow_theme();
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
        if text_btn(ui, "Clear thumbnails").on_hover_text("They are made again as you open boards. Your images are not touched.").clicked() {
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

    pub(super) fn draw_lightbox(&mut self, ctx: &egui::Context, native_buttons: bool) {
        // only copy the images the viewer needs this frame
        let images: Vec<usize> = match &self.lightbox {
            Some(_) => self.active_board().items.iter().enumerate().filter_map(|(ix, i)| (i.r#type == "image").then_some(ix)).collect(),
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
        let items = &self.active_board().items;
        let idx = images.iter().position(|&ix| items[ix].id == lb.item_id).unwrap_or(0);
        let current = items[images[idx]].clone();
        let next = (n > 1).then(|| items[images[(idx + 1) % n]].clone());
        let sr = ctx.screen_rect();
        let bar = Rect::from_min_size(sr.min, vec2(sr.width(), TOPBAR_H));
        let inset = if native_buttons { traffic_light_inset(ctx) } else { 14.0 };
        let wide = sr.width() - inset >= 640.0;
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
                close |= ui.allocate_rect(Rect::from_min_max(bar.left_bottom(), sr.max), Sense::click_and_drag()).clicked();
                let p = ui.painter().clone();
                p.rect_filled(sr, 0.0, th().board.gamma_multiply(t));

                let has_palette = current.asset_id.as_deref().and_then(|id| self.asset_by_id(id))
                    .is_some_and(|asset| !asset.palette.is_empty());
                let side = if n > 1 && sr.width() >= 640.0 { 58.0 } else { 12.0 };
                let bottom = if has_palette { 56.0 } else { 12.0 };
                let area = Rect::from_min_max(
                    pos2(sr.left() + side, bar.bottom() + 12.0),
                    pos2(sr.right() - side, sr.bottom() - bottom),
                );
                let nav_y = sr.center().y;
                let area = if motion::level() == motion::Level::Full && t < 1. && !lb.compare {
                    let origin = extras::item_rect(&current);
                    let start = Rect::from_min_max(self.world_to_screen(origin.min), self.world_to_screen(origin.max));
                    if start.intersects(sr) { start.lerp_towards(&area, t) } else { area }
                } else { area };
                let compare = lb.compare && n > 1;
                let (mut from, mut dir, mut since) = (None, 0.0, now);
                if let Some(f) = &self.fx.focus {
                    (from, dir, since) = (f.from.clone(), f.dir, f.switched);
                }
                let s = if from.is_some() { ease_in(ctx, now, since, SWITCH_TIME) } else { 1.0 };
                let shift = vec2((sr.width() * 0.12).min(90.0) * dir, 0.0);
                if s < 1.0 {
                    if let Some(old) = from.and_then(|id| self.active_board().items.iter().find(|i| i.id == id).cloned()) {
                        self.paint_focus_image(&p, sr, area.translate(-shift * s), &old, (1.0 - s) * t);
                    }
                }
                let area = area.translate(shift * (1.0 - s));
                let mut shown = vec![(area, &current)];
                if let Some(other) = next.as_ref().filter(|_| compare) {
                    let (a, b) = if area.width() >= area.height() {
                        area.split_left_right_at_fraction(0.5)
                    } else {
                        area.split_top_bottom_at_fraction(0.5)
                    };
                    let room = |r: Rect| Rect::from_min_max(r.min + vec2(6.0, 6.0), r.max - vec2(6.0, 26.0));
                    shown = vec![(room(a), &current), (room(b), other)];
                }
                for (k, (r, it)) in shown.into_iter().enumerate() {
                    let dst = self.paint_focus_image(&p, sr, r, it, s * t);
                    if compare {
                        let name = it.asset_id.as_deref().and_then(|a| self.asset_by_id(a)).map_or("Reference", |a| a.name.as_str());
                        let col = th().text_sec.gamma_multiply(s * t);
                        paint_text_truncated(&p, pos2(dst.center().x, dst.bottom() + 14.0), Align2::CENTER_CENTER, name, ty::small(), col, r.width());
                    }
                    ui.interact(dst, Id::new(("focus_img", k)), Sense::click_and_drag());
                }
                if let Some(f) = &mut self.fx.focus {
                    let cur = current.asset_id.as_deref();
                    f.tex = cur
                        .and_then(|a| self.full_textures.get(a).or_else(|| self.textures.get(a).map(|s| &s.tex)))
                        .into_iter()
                        .chain(next.as_ref().and_then(|i| i.asset_id.as_deref()).and_then(|a| self.textures.get(a)).map(|s| &s.tex))
                        .cloned()
                        .collect();
                }

                ui.set_opacity(t);
                let p = ui.painter().clone();
                let cur = &current;

                p.rect_filled(bar, 0.0, th().chrome);
                p.hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0_f32, th().ink(LINE)));
                let cy = bar.center().y;
                let y = cy - ROW * 0.5;
                let mut x = bar.right() - 8.0;
                if focus_btn(ui, &mut x, y, Icon::X, "Close", "Close (Esc)", false, false).clicked() {
                    close = true;
                }
                x -= 4.0;
                p.vline(x, cy - 8.0..=cy + 8.0, Stroke::new(1.0_f32, th().ink(LINE)));
                x -= 8.0;
                if n > 1 {
                    let tip = if lb.compare { "Show one image" } else { "Compare with the next image" };
                    if focus_btn(ui, &mut x, y, Icon::Columns, "Compare", tip, wide, lb.compare).clicked() {
                        lb.compare = !lb.compare;
                    }
                }
                if focus_btn(ui, &mut x, y, Icon::Palette, "Extract palette", "Extract palette", wide, false).clicked() {
                    if let Some(aid) = &cur.asset_id {
                        self.request_extract_palette(aid);
                    }
                }
                let working = self.cutting.as_ref() == Some(&cur.id);
                let tip = if working { "Removing background…" } else { "Remove background" };
                let cut = focus_btn(ui, &mut x, y, Icon::Cutout, "Remove background", tip, wide, working);
                if working {
                    paint_progress(&p, cut.rect);
                } else if cut.clicked() {
                    self.remove_bg(cur);
                }

                let asset = cur.asset_id.as_deref().and_then(|a| self.asset_by_id(a));
                let title = asset.map_or("Reference", |a| a.name.as_str());
                let mut left = bar.left() + inset;
                if n > 1 {
                    let count = p.layout_no_wrap(format!("{} / {n}", idx + 1), ty::value(), th().text_sec);
                    let w = count.size().x;
                    if left + w < x {
                        p.galley(pos2(left, cy - count.size().y * 0.5), count, th().text_sec);
                        left += w + 12.0;
                        if x - left > 56.0 {
                            p.vline(left, cy - 7.0..=cy + 7.0, Stroke::new(1.0_f32, th().ink(LINE)));
                            left += 12.0;
                        }
                    }
                }
                let room = (x - left - 10.0).clamp(0.0, 360.0);
                if room >= 28.0 {
                    paint_text_truncated(&p, pos2(left, cy), Align2::LEFT_CENTER, title, ty::label(), th().text, room);
                }
                let info = Rect::from_min_max(pos2(bar.left() + inset, bar.top()), pos2(x, bar.bottom()));
                ui.interact(info, Id::new("focus_title"), Sense::hover()).on_hover_ui(|ui| {
                    ui.label(say(title, ty::label(), th().text));
                    if let Some(a) = asset {
                        ui.label(say(format!("{} × {} px", a.width, a.height), ty::value(), th().text_sec));
                    }
                });

                if n > 1 {
                    let inset = if sr.width() < 640.0 { 28.0 } else { 32.0 };
                    if step_btn(ui, pos2(sr.left() + inset, nav_y), true, "Previous (←)").clicked() {
                        step = -1;
                    }
                    if step_btn(ui, pos2(sr.right() - inset, nav_y), false, "Next (→)").clicked() {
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
                    p.rect_filled(r, R_SM, col);
                    p.rect_stroke(r, R_SM, Stroke::new(1.0_f32, lerp_color(th().ink(EDGE), th().ink(STRONG), h)), StrokeKind::Inside);
                    if resp.has_focus() {
                        focus_ring(&p, r.expand(3.0), R_SM + 3.0);
                    }
                    if r.width() >= 62.0 {
                        p.text(r.center(), Align2::CENTER_CENTER, hx, ty::value(), on_color(col));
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
            let old = current.id;
            let target = (idx as i32 + step).rem_euclid(n as i32) as usize;
            let item = &self.active_board().items[images[target]];
            lb.item_id = item.id.clone();
            let asset = item.asset_id.clone();
            if let Some(f) = &mut self.fx.focus {
                (f.from, f.dir, f.switched) = (Some(old), step as f32, now);
            }
            if let Some(aid) = &asset {
                self.request_full_image(aid);
            }
            ctx.request_repaint();
        }
        self.lightbox = Some(lb);
    }

    pub(super) fn draw_toast(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.cutting.is_some() {
            if let Some((msg, _, _, expires)) = &mut self.toast {
                if msg == "Removing background…" { *expires = now + Duration::from_secs(1); }
            }
        }
        if matches!(self.toast, Some((_, _, _, exp)) if now >= exp) {
            self.toast = None;
            self.flow.toast_undo = None;
            return;
        }
        let undo = self.toast_action();
        let Some((ref msg, is_err, started, exp)) = self.toast else { return };
        let in_t = ((now - started).as_secs_f32() / motion::secs(0.18).max(1e-4)).clamp(0.0, 1.0);
        let out_rem = (exp - now).as_secs_f32();
        let out_t = (out_rem / motion::secs(0.144).max(1e-4)).clamp(0.0, 1.0);
        let in_e = egui::emath::easing::cubic_out(in_t);
        let out_e = egui::emath::easing::cubic_in_out(out_t);

        let order = if self.popup.is_some() { Order::Middle } else { Order::Tooltip };
        let mut p = ctx.layer_painter(LayerId::new(order, Id::new("toast_layer")));
        p.set_opacity(in_e.min(out_e));
        let sr = ctx.screen_rect();
        let mut l = ToastLayout::new(&p, sr, msg, is_err, undo.map_or(0.0, |label| btn_w(&p, label) + 4.0));
        if self.fx.focus.is_some() || self.fx.dialog.is_some() {
            l.rect = l.rect.translate(vec2(0.0, sr.top() + 56.0 - l.rect.top()));
        }
        let r = l.rect.translate(vec2(0.0, (1.0 - in_e) * 14.0 + (1.0 - out_e) * 8.0));
        let (fill, edge) = if is_err {
            (lerp_color(th().elevated, th().danger, 0.22), th().danger)
        } else {
            (th().elevated, th().ink(34))
        };
        p.add(panel(r, R_MD, fill, Lift::Float));
        p.rect_stroke(r, 10.0, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        if !is_err && (msg.starts_with("Saved ") || msg == "Background removed") && motion::level() == motion::Level::Full {
            let t = ((now - started).as_secs_f32() / 0.45).min(1.);
            if t < 1. {
                let pulse = (t * std::f32::consts::PI).sin();
                p.rect_stroke(r.expand(2. * pulse), 11., Stroke::new(1.5_f32, th().success.gamma_multiply(pulse)), StrokeKind::Outside);
                ctx.request_repaint();
            }
        }
        if self.cutting.is_some() && msg == "Removing background…" {
            paint_progress(&p,r);
        }
        if is_err {
            p.circle_filled(pos2(r.left() + 18.0, r.top() + l.first), 4.0, th().danger);
        }
        if let Some(c) = l.color {
            let chip = Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), Vec2::splat(14.0));
            p.rect_filled(chip, R_XS, c);
            p.rect_stroke(chip, R_XS, Stroke::new(1.0_f32, th().ink(EDGE)), StrokeKind::Inside);
        }
        p.galley(pos2(r.left() + l.lead, r.center().y - l.text.size().y * 0.5), l.text, th().text);
        if let Some(label) = undo {
            let w = btn_w(&p, label);
            let b = Rect::from_center_size(pos2(r.right() - 6.0 - w * 0.5, r.center().y), vec2(w, ROW));
            let resp = egui::Area::new(Id::new("toast_undo"))
                .order(order)
                .fixed_pos(b.min)
                .constrain(false)
                .show(ctx, |ui| ui.allocate_exact_size(b.size(), Sense::click()).1)
                .inner
                .on_hover_cursor(CursorIcon::PointingHand);
            let h = ease(ctx, resp.id.with("hov"), resp.hovered(), T_HOVER);
            p.rect_filled(b, R_SM, th().ink((HOVER as f32 * h) as u8));
            p.text(b.center(), Align2::CENTER_CENTER, label, ty::body(), th().accent_bright);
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
const OPEN_TIME: f32 = 0.15;
const CLOSE_TIME: f32 = 0.12;
const RESIZE_TIME: f32 = 0.22;
const SETTINGS_WIDE: f32 = 720.0;
const SWITCH_TIME: f32 = 0.22;

pub(super) struct Fx {
    pub(super) settings_tab: &'static str,
    dialog: Option<DialogFx>,
    focus: Option<FocusFx>,
    slots: [SlotFx; 4],
    tab_since: f64,
}

impl Default for Fx {
    fn default() -> Self {
        Self { settings_tab: "appearance", dialog: None, focus: None, slots: Default::default(), tab_since: f64::MIN }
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
    origin: Option<Pos2>,
}

impl Fx {
    #[cfg(test)]
    pub(super) fn show_tab(&mut self, tab: &'static str) {
        self.settings_tab = tab;
    }

    #[cfg(test)]
    pub(super) fn dialog_rect(&self, sr: Rect) -> Rect {
        let d = self.dialog.as_ref();
        if d.is_some_and(|d| d.title == "Settings") {
            return settings_rect(sr);
        }
        let h = d.map_or(0.0, |d| d.height);
        let w = 460.0_f32.min(sr.width() - 20.0);
        let y = (sr.center().y - h * 0.5).max(sr.top() + 10.0);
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
        let gone = |a: f32, b: f32| 1.0 - egui::emath::easing::cubic_in_out(((t - a) / (b - a)).clamp(0.0, 1.0));
        let solid = match slot {
            Slot::Popup | Slot::Bar => 1,
            Slot::Dialog => 2,
            Slot::Focus => 1,
        };
        let (k, up) = match slot {
            Slot::Popup if full => (1.0 - 0.05 * t, 0.0),
            Slot::Bar if full => (1.0, -6.0 * t),
            Slot::Dialog if full => (1.0 - 0.02 * t, 0.0),
            _ => (1.0, 0.0),
        };
        let tf = egui::emath::TSTransform::new(s.origin.unwrap_or(sr.center()).to_vec2() * (1.0 - k) + vec2(0.0, up), k);
        let mut p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new(("closing", slot as u8))));
        for (n, e) in s.last.iter().enumerate() {
            let mut shape = e.shape.clone();
            let whole = shape.visual_bounding_rect().contains_rect(sr);
            if !whole {
                shape.transform(tf);
            }
            p.set_opacity(if whole { gone(0.0, 1.0) } else if n < solid { gone(0.3, 1.0) } else { gone(0.0, 0.5) });
            p.with_clip_rect(tf * e.clip_rect.intersect(sr).expand(1.0)).add(shape);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum DialogOut {
    Open,
    Cancel,
    Confirm,
    Aside,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    Plain,
    Primary,
    Danger,
    Quiet,
}

fn grow(ctx: &egui::Context, layer: LayerId, from: Pos2, e: f32) {
    if e >= 1.0 || motion::level() != motion::Level::Full {
        return;
    }
    let k = 1.0 - (if layer == dialog_layer() { 0.02 } else { 0.05 }) * (1.0 - e);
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

fn in_line<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::NONE.inner_margin(egui::Margin { left: 8, ..Default::default() }).show(ui, body).inner
}

fn settings_rect(sr: Rect) -> Rect {
    let w = if sr.width() >= SETTINGS_WIDE { 680.0 } else { 460.0 };
    Rect::from_center_size(sr.center(), vec2(w, 500.0).min(sr.size() - Vec2::splat(20.0)))
}

pub(super) fn address_problem(typed: &str) -> Option<&'static str> {
    let s = typed.trim();
    if s.is_empty() {
        return Some("Paste or type a web address.");
    }
    let host = web_address(s).as_deref().unwrap_or(s).split_once("://").map_or(s, |p| p.1).split(['/', '?', '#']).next().unwrap_or("").to_string();
    let ok = !s.contains(char::is_whitespace) && (host.trim_matches('.').contains('.') || host.starts_with("localhost")) && (web_address(s).is_some() || !s.contains("://"));
    (!ok).then_some("That is not a web address. It looks like https://example.com/photo.jpg")
}

pub(super) fn save_trouble(e: &str) -> &'static str {
    let any = |codes: &[&str]| codes.iter().any(|c| e.contains(c));
    if any(&["os error 112", "os error 28)", "os error 39)"]) {
        "The disk with your boards is full. Free some space, then try again."
    } else if any(&["os error 5)", "os error 13)", "os error 30)"]) {
        "Refboard cannot write to its library folder. Check the folder permissions, then try again."
    } else {
        "Your boards could not be saved. Check the library folder, then try again."
    }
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

pub(super) fn look_colors(look: Look, h: f32) -> (Color32, Color32) {
    let t = th();
    match look {
        Look::Plain => (lerp_color(t.button, t.button_hover, h), t.text),
        Look::Primary => (lerp_color(t.accent, t.accent_bright, h * 0.6), t.on_accent),
        Look::Danger => {
            let f = lerp_color(t.danger, Color32::WHITE, h * 0.12);
            (f, on_color(f))
        }
        Look::Quiet => (t.danger.gamma_multiply(0.16 * h), lerp_color(t.danger, t.text, 0.4 * h)),
    }
}

fn paint_btn(ui: &egui::Ui, r: Rect, resp: &egui::Response, look: Look, radius: f32) -> Color32 {
    let (fill, fg) = look_colors(look, hover_t(ui, resp));
    let br = r.shrink2(r.size() * (0.015 * press(ui.ctx(), resp.id, resp.is_pointer_button_down_on())));
    ui.painter().rect_filled(br, radius, fill);
    if resp.has_focus() {
        focus_ring(ui.painter(), r.expand(3.0), radius + 3.0);
    }
    fg
}

pub(super) fn dialog_btn(ui: &mut egui::Ui, label: &str, look: Look, height: f32) -> egui::Response {
    let g = ui.painter().layout_no_wrap(label.into(), ty::body(), Color32::PLACEHOLDER);
    let least = if look == Look::Quiet { 0.0 } else { 72.0 };
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 24.0).max(least), height), Sense::click());
    let fg = paint_btn(ui, r, &resp, look, R_SM);
    ui.painter().galley(r.center() - g.size() * 0.5, g, fg);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    resp
}

#[allow(clippy::too_many_arguments)]
fn focus_btn(ui: &egui::Ui, x: &mut f32, y: f32, icon: Icon, label: &str, tip: &str, wide: bool, active: bool) -> egui::Response {
    let text = wide.then(|| ui.painter().layout_no_wrap(label.into(), ty::body(), Color32::PLACEHOLDER));
    let w = text.as_ref().map_or(ROW, |g| g.size().x + 38.0);
    let r = Rect::from_min_size(pos2(*x - w, y), vec2(w, ROW));
    *x -= w + 4.0;
    let resp = ui.interact(r, Id::new(("focus_btn", label)), Sense::click()).on_hover_text(tip);
    let h = hover_t(ui, &resp);
    let at = ease(ui.ctx(), resp.id.with("active"), active, T_STATE);
    let pt = press(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
    let p = ui.painter();
    let br = r.shrink2(r.size() * (0.015 * pt));
    p.rect_filled(br, R_SM, th().ink((HOVER as f32 * h).max(SELECT as f32 * at) as u8));
    let fg = lerp_color(lerp_color(th().text_sec, th().text, h), th().accent_bright, at);
    let ic = if wide { pos2(r.left() + 15.0, r.center().y) } else { r.center() };
    icons::draw(p, Rect::from_center_size(ic, Vec2::splat(16.0 * (1.0 - 0.03 * pt))), icon, fg);
    if let Some(g) = text {
        p.galley(pos2(r.left() + 28.0, r.center().y - g.size().y * 0.5), g, th().text);
    }
    if resp.has_focus() {
        focus_ring(p, br, R_SM);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, tip));
    resp
}

fn nav_row(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let at = ease(ui.ctx(), resp.id.with("act"), on, T_STATE);
    let ht = hover_t(ui, &resp) * (1.0 - at);
    let p = ui.painter();
    p.rect_filled(r, R_SM, th().ink((SELECT as f32 * at + HOVER as f32 * ht) as u8));
    p.text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, label, ty::body(), lerp_color(th().text_sec, th().text, ht.max(at)));
    if resp.has_focus() {
        focus_ring(p, r, R_SM);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, label));
    resp
}

fn step_btn(ui: &egui::Ui, c: Pos2, left: bool, tip: &str) -> egui::Response {
    let r = Rect::from_center_size(c, Vec2::splat(32.0));
    let resp = ui.interact(r, Id::new(("focus_step", left)), Sense::click()).on_hover_text(tip);
    let h = hover_t(ui, &resp);
    let pt = press(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
    let br = r.shrink(0.48 * pt);
    let p = ui.painter();
    p.rect_filled(br, R_MD, lerp_color(th().chrome, th().button_hover, h));
    p.rect_stroke(br, R_MD, Stroke::new(1.0_f32, th().ink(LINE)), StrokeKind::Inside);
    if resp.has_focus() {
        focus_ring(p, br, R_MD);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    let fg = lerp_color(th().text_sec, th().text, h);
    let d = if left { 1.0 } else { -1.0 };
    let pts = vec![c + vec2(2.5 * d, -6.0), c + vec2(-3.5 * d, 0.0), c + vec2(2.5 * d, 6.0)];
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.5_f32, fg)));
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

pub(super) fn setting_name(ui: &mut egui::Ui, label: &str) {
    ui.label(say(label, ty::body(), th().text));
}

pub(super) fn field_label(ui: &mut egui::Ui, label: &str) {
    ui.label(say(label, ty::small(), th().text_sec));
}

fn text_field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, focus: bool, wrong: Option<&str>) -> bool {
    field_label(ui, label);
    let resp = ui
        .scope(|ui| {
            if wrong.is_some() {
                let v = ui.visuals_mut();
                let edge = Stroke::new(1.0_f32, th().danger);
                (v.selection.stroke, v.widgets.inactive.bg_stroke, v.widgets.hovered.bg_stroke) = (edge, edge, edge);
            }
            text_box(ui, value, hint, false, Some(Id::new(("field", label))))
        })
        .inner;
    if focus {
        resp.request_focus();
    }
    if let Some(why) = wrong {
        ui.label(say(why, ty::small(), th().danger));
    }
    ui.add_space(8.0);
    resp.changed()
}

pub(super) fn text_box(ui: &mut egui::Ui, value: &mut String, hint: &str, lines: bool, id: Option<Id>) -> egui::Response {
    let e = if lines { egui::TextEdit::multiline(value).desired_rows(3) } else { egui::TextEdit::singleline(value) };
    let e = if let Some(id) = id { e.id(id) } else { e };
    ui.add(
        e.hint_text(say(hint, ty::body(), th().text_muted))
            .font(ty::body())
            .text_color(th().text)
            .background_color(th().well)
            .margin(egui::Margin { left: 8, right: 8, top: 5, bottom: 6 })
            .desired_width(f32::INFINITY),
    )
}

pub(super) fn toggle_row(ui: &mut egui::Ui, label: &str, about: &str, on: &mut bool) -> bool {
    let w = ui.available_width();
    let p = ui.painter().clone();
    let text_w = (w - 56.0).max(60.0);
    let a = p.layout(label.into(), ty::body(), th().text, text_w);
    let b = (!about.is_empty()).then(|| p.layout(about.into(), ty::small(), th().text_sec, text_w));
    let tall = b.as_ref().map_or(0.0, |b| b.size().y + 2.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, (a.size().y + tall + 12.0).max(ROW)), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let h = hover_t(ui, &resp);
    let t = spring(ui.ctx(), resp.id.with("on"), *on as u8 as f32).clamp(0.0, 1.0);
    let held = press(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
    let top = r.center().y - (a.size().y + tall) * 0.5;
    let below = top + a.size().y + 2.0;
    p.galley(pos2(r.left(), top), a, th().text);
    if let Some(b) = b {
        p.galley(pos2(r.left(), below), b, th().text_sec);
    }
    let track = Rect::from_center_size(pos2(r.right() - 17.0, r.center().y), vec2(34.0, 20.0));
    p.rect_filled(track, 10.0, lerp_color(lerp_color(th().well, th().button_hover, h), th().accent, t));
    p.rect_stroke(track, 10.0, Stroke::new(1.0_f32, th().ink(STRONG).gamma_multiply(1.0 - t)), StrokeKind::Inside);
    let wide = 14.0 * (1.0 + 0.12 * (4.0 * t * (1.0 - t)).max(held));
    let knob = Rect::from_min_size(pos2(track.left() + 3.0 + (28.0 - wide) * t, track.center().y - 7.0), vec2(wide, 14.0));
    p.rect_filled(knob, 7.0, lerp_color(th().text_sec, th().on_accent, t));
    if resp.has_focus() {
        focus_ring(&p, track.expand(3.0), 13.0);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, label));
    resp.clicked()
}

fn btn_w(p: &Painter, label: &str) -> f32 {
    p.layout_no_wrap(label.into(), ty::body(), Color32::PLACEHOLDER).size().x + 20.0
}

struct ToastLayout {
    rect: Rect,
    text: Arc<egui::Galley>,
    lead: f32,
    first: f32,
    color: Option<Color32>,
}

impl ToastLayout {
    fn new(p: &Painter, sr: Rect, msg: &str, is_err: bool, button: f32) -> Self {
        let color = if is_err { None } else { find_hex(msg) };
        let lead = if is_err || color.is_some() { 34.0 } else { 16.0 };
        let max = (sr.width() - 24.0 - lead - 16.0 - button).max(40.0);
        let text = p.layout(msg.into(), ty::body(), th().text, max);
        let size = vec2(text.size().x + lead + 16.0 + button, text.size().y + 20.0);
        let rect = Rect::from_min_size(pos2(sr.center().x - size.x * 0.5, sr.bottom() - 20.0 - size.y), size);
        let first = 10.0 + text.rows.first().map_or(8.0, |r| r.rect.height() * 0.5);
        Self { rect, text, lead, first, color }
    }
}

fn find_hex(msg: &str) -> Option<Color32> {
    msg.match_indices('#').find_map(|(i, _)| {
        let h = msg.get(i + 1..i + 7)?;
        h.bytes().all(|b| b.is_ascii_hexdigit()).then(|| parse_hex(h)).flatten()
    })
}

fn clicked_away(ctx: &egui::Context, opened: Pos2) -> bool {
    let away = ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_none_or(|p| p.distance(opened) > 2.0));
    away && !ctx.is_pointer_over_area()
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
