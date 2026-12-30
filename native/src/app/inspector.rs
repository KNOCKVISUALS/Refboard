use super::*;

impl RefboardApp {
    pub(super) fn draw_inspector(&mut self, ctx: &egui::Context, top_pad: f32, anim: f32) {
        if anim <= 0.01 {
            return;
        }
        let sr = ctx.screen_rect();
        let pos = pos2(sr.right() - INSPECTOR_W * anim, sr.top());
        let size = vec2(INSPECTOR_W, sr.height());
        egui::Area::new(Id::new("refboard_inspector_area"))
            .order(Order::Middle)
            .fixed_pos(pos)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_opacity(anim.clamp(0.0, 1.0));
                if ui.ctx().dragged_id().is_none() && !commands::typing(ui.ctx()) && !ui.input(|i| i.pointer.any_released()) {
                    self.panel_step = None;
                }
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(rect, 0.0, th().chrome);
                p.line_segment(
                    [rect.left_top(), rect.left_bottom()],
                    Stroke::new(1.0_f32, th().ink(15)),
                );
                let inner = Rect::from_min_max(
                    pos2(rect.left() + 12.0, rect.top() + top_pad + 8.0),
                    pos2(rect.right() - 12.0, rect.bottom() - 12.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    let title = match self.selected.as_slice() {
                        [] => "Board".to_string(),
                        [id] => self.active_board().items.iter().find(|i| &i.id == id).map_or("Item", |i| kind_name(&i.r#type)).into(),
                        many => count(many.len(), "item"),
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(title).size(14.0).strong().color(th().text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui_icon_btn(ui, Icon::X, 12.0, 22.0, false, false, &tip("insp", "Hide")).clicked() {
                                self.inspector_open = false;
                            }
                        });
                    });
                    inspector_sep(ui);

                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let sel_count = self.selected.len();
                        if sel_count == 0 {
                            self.draw_board_inspector(ui);
                        } else if sel_count > 1 {
                            self.draw_multi_inspector(ui);
                        } else {
                            let id = self.selected[0].clone();
                            self.draw_single_inspector(ui, &id);
                        }
                    });
                });
            });
    }

    pub(super) fn draw_board_inspector(&mut self, ui: &mut egui::Ui) {
        field_label(ui, "Name");
        let mut name = self.active_board().name.clone();
        if text_box(ui, &mut name, "Untitled", false).changed() {
            self.active_board_mut().name = name;
            self.active_board_mut().updated_at = now_ms();
            self.schedule_save();
        }
        ui.add_space(8.0);

        field_label(ui, "Background");
        ui.add_space(3.0);
        let cur_bg = self.active_board().background.clone();
        ui.horizontal_wrapped(|ui| {
            for (bid, label, col) in PS_BACKGROUNDS {
                let resp = color_chip(ui, vec2(24.0, 24.0), *col, cur_bg == *bid);
                if resp.on_hover_text(*label).clicked() {
                    self.push_undo();
                    self.active_board_mut().background = (*bid).into();
                    self.schedule_save();
                }
            }
        });
        ui.add_space(8.0);

        field_label(ui, "Grid");
        ui.add_space(3.0);
        if let Some(m) = segmented_control(ui, Id::new("seg_grid"), &[("none", "None"), ("dots", "Dots"), ("lines", "Lines")], self.state.settings.grid_mode.as_str()) {
            self.state.settings.grid_mode = m.into();
            self.schedule_save();
        }
        ui.add_space(8.0);

        field_label(ui, "Snap to other items");
        ui.add_space(3.0);
        let snap_cur = if self.state.settings.snap_enabled { "on" } else { "off" };
        if let Some(m) = segmented_control(ui, Id::new("seg_snap"), &[("off", "Off"), ("on", "On")], snap_cur) {
            self.state.settings.snap_enabled = m == "on";
            self.schedule_save();
        }
        ui.add_space(8.0);
        field_label(ui, "Value check");
        ui.add_space(3.0);
        let gray_cur = if self.active_board().grayscale { "on" } else { "off" };
        if segmented_control(ui, Id::new("seg_gray"), &[("off", "Color"), ("on", "Grayscale")], gray_cur).is_some() {
            self.toggle_board_gray();
        }
        ui.add_space(8.0);
        field_label(ui, "Layout");
        ui.add_space(3.0);
        self.arrange_buttons(ui);
        self.respace_slider(ui);
        ui.add_space(8.0);
        inspector_sep(ui);
        section_title(ui, "History");
        ui.add_space(4.0);
        let hw = (ui.available_width() - 6.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let can_u = !self.undo_stack.is_empty();
            let can_r = !self.redo_stack.is_empty();
            if ui_pill_btn(ui, "Undo", hw, false, can_u).on_hover_text(tip("undo", "")).clicked() {
                self.undo();
            }
            if ui_pill_btn(ui, "Redo", hw, false, can_r).on_hover_text(tip("redo", "")).clicked() {
                self.redo();
            }
        });

        inspector_sep(ui);
        let fw = ui.available_width();
        for (id, about) in [
            ("export", "The board and its images in one .refb file"),
            ("picture", "The whole board as a PNG or JPG"),
            ("open", "Opens a .refb file as a new board"),
            ("settings", "Theme, grid, storage and updates"),
        ] {
            if ui_pill_btn(ui, action(id).name, fw, false, self.blocked(id).is_none()).on_hover_text(tip(id, about)).clicked() {
                self.run_actions(&ui.ctx().clone(), [id]);
            }
            ui.add_space(3.0);
        }
    }

    pub(super) fn draw_multi_inspector(&mut self, ui: &mut egui::Ui) {
        field_label(ui, "Layout");
        self.arrange_buttons(ui);
        self.respace_slider(ui);
        ui.add_space(6.0);
        if self.active_board().items.iter().any(|i| i.r#type == "image" && self.selected.contains(&i.id)) {
            field_label(ui, "Images");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                self.image_edit_buttons(ui, None);
            });
            ui.add_space(6.0);
        }
        field_label(ui, "Align");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (mode, ic, tip) in [
                ("left", Icon::AlignLeft, action("al_left").name),
                ("centerH", Icon::AlignCenterH, action("al_center").name),
                ("right", Icon::AlignRight, action("al_right").name),
                ("top", Icon::AlignTop, action("al_top").name),
                ("centerV", Icon::AlignCenterV, action("al_middle").name),
                ("bottom", Icon::AlignBottom, action("al_bottom").name),
            ] {
                if ui_icon_btn(ui, ic, 14.0, 26.0, false, false, tip).clicked() {
                    self.align_selected(mode);
                }
            }
        });
        ui.add_space(6.0);
        field_label(ui, if self.selected.len() >= 3 { "Distribute spacing" } else { "Distribute spacing (three or more)" });
        let can = self.selected.len() >= 3;
        let hw = (ui.available_width() - 6.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui_pill_btn(ui, "Horizontal", hw, false, can).clicked() {
                self.distribute_selected(true);
            }
            if ui_pill_btn(ui, "Vertical", hw, false, can).clicked() {
                self.distribute_selected(false);
            }
        });
        ui.add_space(6.0);
        field_label(ui, "Match the first one");
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui_pill_btn(ui, "Same width", hw, false, true).clicked() {
                self.match_selected_size(true);
            }
            if ui_pill_btn(ui, "Same height", hw, false, true).clicked() {
                self.match_selected_size(false);
            }
        });
        ui.add_space(6.0);
        self.radius_slider(ui);
        inspector_sep(ui);
        let fw = ui.available_width();
        if ui_pill_btn(ui, "Group", fw, false, true).on_hover_text(tip("group", "")).clicked() {
            self.group_selected();
        }
        ui.add_space(3.0);
        self.item_buttons(ui, None);
    }

    pub(super) fn draw_single_inspector(&mut self, ui: &mut egui::Ui, item_id: &str) {
        let Some(item) = self.active_board().items.iter().find(|i| i.id == item_id).cloned() else {
            return;
        };
        if item.locked {
            ui.label(egui::RichText::new("Locked. Unlock it to make changes.").size(11.0).color(th().text_sec));
            ui.add_space(6.0);
            if let Some(hx) = item.hex.as_deref().filter(|_| item.r#type == "swatch") {
                if ui_pill_btn(ui, "Copy hex", ui.available_width(), false, true).clicked() {
                    self.copy_text(hx, &format!("Copied {hx}"));
                }
                ui.add_space(6.0);
            }
            if let Some(u) = item.source_url.as_deref().filter(|_| item.r#type == "link") {
                if ui_pill_btn(ui, "Open in browser", ui.available_width(), false, true).clicked() {
                    self.open_link(u);
                }
                ui.add_space(6.0);
            }
        }
        ui.add_enabled_ui(!item.locked, |ui| self.item_fields(ui, &item, item_id));
        inspector_sep(ui);
        self.item_buttons(ui, Some(item.locked));
    }

    fn item_fields(&mut self, ui: &mut egui::Ui, item: &BoardItem, item_id: &str) {
        let mut changed_item: Option<BoardItem> = None;
        let mut copy_hex: Option<String> = None;
        let mut extract_for: Option<String> = None;
        let mut shuffle_for: Option<(String, Option<String>)> = None;
        let mut open_url: Option<String> = None;

        if item.r#type == "image" {
            if let Some(ref aid) = item.asset_id {
                if let Some(asset) = self.asset_by_id(aid).cloned() {
                    ui.label(egui::RichText::new(&asset.name).size(12.0).color(th().text));
                    ui.label(
                        egui::RichText::new(format!("{}×{} px", asset.width, asset.height))
                            .size(10.5)
                            .color(th().text_muted),
                    );
                    ui.add_space(6.0);
                    field_label(ui, "Fitting");
                    ui.add_space(3.0);
                    let fit = item.fit.as_deref().unwrap_or("contain");
                    if let Some(m) = segmented_control(ui, Id::new("seg_fit"), &[("contain", "Fit"), ("cover", "Fill")], if fit == "cover" { "cover" } else { "contain" }) {
                        let mut c = item.clone();
                        c.fit = Some(m.into());
                        changed_item = Some(c);
                    }
                    ui.add_space(6.0);
                    field_label(ui, "Adjust");
                    let mut adjusted = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        adjusted = self.image_edit_buttons(ui, Some(item));
                    });
                    if crate::crop::is_cropped(item) && ui_pill_btn(ui, "Remove crop", ui.available_width(), false, !item.locked).clicked() {
                        self.reset_crop(&item.id);
                        adjusted = true;
                    }
                    if adjusted {
                        return;
                    }
                    ui.add_space(6.0);
                    field_label(ui, "Caption");
                    let mut cap = item.caption.clone().unwrap_or_default();
                    if text_box(ui, &mut cap, "Shown on the image", false).changed() {
                        let mut c = item.clone();
                        c.caption = Some(cap);
                        changed_item = Some(c);
                    }
                    ui.add_space(6.0);
                    field_label(ui, "Tags");
                    ui.horizontal_wrapped(|ui| {
                        for (ti, tag) in asset.tags.iter().enumerate() {
                            let chip = egui::Button::new(egui::RichText::new(format!("{tag}  ×")).size(11.0)).corner_radius(10);
                            if ui.add(chip).on_hover_text("Remove this tag").clicked() {
                                if let Some(a) = self.state.assets.iter_mut().find(|x| x.id == *aid) {
                                    a.tags.remove(ti);
                                }
                                self.schedule_save();
                            }
                        }
                    });
                    let tag_resp = text_box(ui, &mut self.tag_input, "Add a tag, then Enter", false);
                    if tag_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        let t = self.tag_input.trim().to_string();
                        if !t.is_empty() {
                            if let Some(a) = self.state.assets.iter_mut().find(|x| x.id == *aid) {
                                if !a.tags.contains(&t) {
                                    a.tags.push(t);
                                }
                            }
                            self.tag_input.clear();
                            self.schedule_save();
                        }
                    }
                    ui.add_space(8.0);
                    if !asset.palette.is_empty() {
                        ui.horizontal(|ui| {
                            for hx in &asset.palette {
                                if let Some(c) = parse_hex(hx) {
                                    let resp = color_chip(ui, vec2(28.0, 22.0), c, false);
                                    if resp.on_hover_text(format!("Copy {hx}")).clicked() {
                                        copy_hex = Some(hx.clone());
                                    }
                                }
                            }
                        });
                    }
                    let fw = ui.available_width();
                    let shuf_w = 64.0;
                    let ext_w = (fw - shuf_w - 6.0).max(60.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if ui_pill_btn(ui, "Extract palette", ext_w, false, true).clicked() {
                            extract_for = Some(aid.clone());
                        }
                        if ui_pill_btn(ui, "Shuffle", shuf_w, false, true)
                            .on_hover_text("Try other colors from this image")
                            .clicked()
                        {
                            shuffle_for = Some((aid.clone(), None));
                        }
                    });
                    inspector_sep(ui);
                }
            }
        } else if item.r#type == "palette" {
            if let Some(ref cols) = item.colors {
                ui.horizontal(|ui| {
                    for hx in cols {
                        if let Some(c) = parse_hex(hx) {
                            let resp = color_chip(ui, vec2(28.0, 22.0), c, false);
                            if resp.on_hover_text(format!("Copy {hx}")).clicked() {
                                copy_hex = Some(hx.clone());
                            }
                        }
                    }
                });
                ui.add_space(6.0);
            }
            if let Some(ref aid) = item.asset_id {
                if ui_pill_btn(ui, "Try other colors", ui.available_width(), false, true).clicked() {
                    shuffle_for = Some((aid.clone(), Some(item.id.clone())));
                }
            }
            inspector_sep(ui);
        } else if item.r#type == "swatch" {
            let mut nm = item.name.clone().unwrap_or_default();
            field_label(ui, "Name");
            if text_box(ui, &mut nm, "Untitled", false).changed() {
                let mut c = item.clone();
                c.name = Some(nm);
                changed_item = Some(c);
            }
            if self.swatch_hex_id != item.id {
                self.swatch_hex_id = item.id.clone();
                self.swatch_hex_buf = item.hex.clone().unwrap_or_else(|| "#3892BA".into());
            }
            field_label(ui, "Hex");
            if text_box(ui, &mut self.swatch_hex_buf, "#RRGGBB", false).changed() {
                if let Some(norm) = normalize_hex(&self.swatch_hex_buf) {
                    let mut c = item.clone();
                    c.hex = Some(norm);
                    changed_item = Some(c);
                }
            }
            self.color_button(ui, picker::Of::Swatch(item.id.clone()), ui.available_width());
            ui.add_space(4.0);
            if ui_pill_btn(ui, "Copy hex", ui.available_width(), false, true).clicked() {
                copy_hex = Some(item.hex.clone().unwrap_or_else(|| "#3892BA".into()));
            }
            inspector_sep(ui);
        } else if item.r#type == "sticky" {
            let mut pick_tone = None;
            let mut txt = item.text.clone().unwrap_or_default();
            if text_box(ui, &mut txt, "Write something", true).changed() {
                let mut c = item.clone();
                c.text = Some(txt);
                auto_fit_text_item(&mut c, ui.painter());
                changed_item = Some(c);
            }
            ui.horizontal_wrapped(|ui| {
                for (i, (tid, name, bg, _)) in STICKY_TONES.iter().enumerate() {
                    if let Some(col) = parse_hex(bg) {
                        let resp = color_chip(ui, vec2(24.0, 24.0), col, item.tone.as_deref() == Some(*tid));
                        if *tid == lined::TONE {
                            lined::paint_chip(ui.painter(), resp.rect.center(), 9.0);
                        }
                        if resp.on_hover_text(*name).clicked() {
                            pick_tone = Some(i);
                        }
                    }
                }
            });
            if let Some(i) = pick_tone {
                self.set_sticky_tone(ui.ctx(), item_id, i);
            }
            inspector_sep(ui);
        } else if item.r#type == "heading" || item.r#type == "text" {
            let mut txt = item.text.clone().unwrap_or_default();
            if text_box(ui, &mut txt, "Write something", true).changed() {
                let mut c = item.clone();
                c.text = Some(txt);
                auto_fit_text_item(&mut c, ui.painter());
                changed_item = Some(c);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if ui_icon_btn(ui, Icon::Bold, 13.0, 25.0, item.bold, false, "Bold").clicked() {
                    let mut c = item.clone();
                    c.bold = !c.bold;
                    auto_fit_text_item(&mut c, ui.painter());
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::Italic, 13.0, 25.0, item.italic, false, "Italic").clicked() {
                    let mut c = item.clone();
                    c.italic = !c.italic;
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::Underline, 13.0, 25.0, item.underline, false, "Underline").clicked() {
                    let mut c = item.clone();
                    c.underline = !c.underline;
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::Strikethrough, 13.0, 25.0, item.strikethrough, false, "Strikethrough").clicked() {
                    let mut c = item.clone();
                    c.strikethrough = !c.strikethrough;
                    changed_item = Some(c);
                }
                let is_h = item.is_heading || item.r#type == "heading";
                if ui_icon_btn(ui, Icon::Heading, 13.0, 25.0, is_h, false, "Heading").clicked() {
                    let mut c = item.clone();
                    let next_h = !is_h;
                    c.is_heading = next_h;
                    c.r#type = if next_h { "heading" } else { "text" }.into();
                    c.font_size = Some(text::other_size(item, next_h));
                    auto_fit_text_item(&mut c, ui.painter());
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::BulletList, 13.0, 25.0, item.bullet_list, false, "Bulleted list").clicked() {
                    let mut c = item.clone();
                    c.bullet_list = !c.bullet_list;
                    auto_fit_text_item(&mut c, ui.painter());
                    changed_item = Some(c);
                }
            });
            ui.add_space(4.0);
            let cur_align = item.align.as_deref().unwrap_or("left");
            if let Some(m) = segmented_control(ui, Id::new("seg_talign"), &[("left", "Left"), ("center", "Center"), ("right", "Right")], cur_align) {
                let mut c = item.clone();
                c.align = Some(m.into());
                changed_item = Some(c);
            }
            ui.add_space(4.0);
            let mut fs = item.font_size.unwrap_or(if item.is_heading || item.r#type == "heading" { 24.0 } else { 14.0 });
            if ui.add(egui::Slider::new(&mut fs, 2.0..=400.0).logarithmic(true).text("Size")).changed() {
                let mut c = item.clone();
                c.font_size = Some(fs);
                auto_fit_text_item(&mut c, ui.painter());
                changed_item = Some(c);
            }
            field_label(ui, "Color");
            self.color_button(ui, picker::Of::Text(item.id.clone()), ui.available_width());
            inspector_sep(ui);
        } else if item.r#type == "arrow" {
            let cur_style = match item.connector_style.as_deref() {
                Some("straight") => "straight",
                Some("curved") => "curved",
                _ => "elbow",
            };
            if let Some(m) = segmented_control(ui, Id::new("seg_conn"), &[("elbow", "Elbow"), ("curved", "Curved"), ("straight", "Straight")], cur_style) {
                let mut c = item.clone();
                c.connector_style = Some(m.into());
                changed_item = Some(c);
            }
            ui.add_space(4.0);
            field_label(ui, "Label");
            let mut lbl = item.text.clone().unwrap_or_default();
            if text_box(ui, &mut lbl, "None", false).changed() {
                let mut c = item.clone();
                c.text = if lbl.is_empty() { None } else { Some(lbl) };
                changed_item = Some(c);
            }
            inspector_sep(ui);
        } else if item.r#type == "section" {
            let mut title = item.title.clone().unwrap_or_else(|| "Frame".into());
            if text_box(ui, &mut title, "Title", false).changed() {
                let mut c = item.clone();
                c.title = Some(title);
                changed_item = Some(c);
            }
            ui.add_space(4.0);
            let lbl = if item.collapsed { "Expand" } else { "Collapse" };
            if ui_pill_btn(ui, lbl, ui.available_width(), false, true).clicked() {
                let mut c = item.clone();
                c.collapsed = !c.collapsed;
                changed_item = Some(c);
            }
            inspector_sep(ui);
        } else if item.r#type == "shape" {
            let is_circle = item.shape_kind.as_deref() == Some("circle");
            if let Some(m) = segmented_control(ui, Id::new("seg_shape"), &[("rect", "Rectangle"), ("circle", "Ellipse")], if is_circle { "circle" } else { "rect" }) {
                let mut c = item.clone();
                c.shape_kind = Some(m.into());
                changed_item = Some(c);
            }
            inspector_sep(ui);
        } else if ink::is_stroke(&item) {
            field_label(ui, "Color");
            self.color_button(ui, picker::Of::Text(item.id.clone()), ui.available_width());
            ui.add_space(4.0);
            let (mut width, mut seen) = (ink::width_of(&item), item.opacity.unwrap_or(1.0) * 100.0);
            if ui.add(egui::Slider::new(&mut width, 0.2..=200.0).logarithmic(true).text("Size")).changed() {
                let mut c = item.clone();
                c.thickness = Some(width);
                changed_item = Some(c);
            }
            if ui.add(egui::Slider::new(&mut seen, 10.0..=100.0).integer().suffix("%").text("Opacity")).changed() {
                let mut c = item.clone();
                c.opacity = (seen < 100.0).then_some(seen / 100.0);
                changed_item = Some(c);
            }
            inspector_sep(ui);
        } else if item.r#type == "link" {
            let mut title = item.title.clone().unwrap_or_default();
            if text_box(ui, &mut title, "Title", false).changed() {
                let mut c = item.clone();
                c.title = Some(title);
                changed_item = Some(c);
            }
            if let Some(ref u) = item.source_url {
                if ui_pill_btn(ui, "Open in browser", ui.available_width(), false, true).clicked() {
                    open_url = Some(u.clone());
                }
            }
            inspector_sep(ui);
        }

        ui.add_space(4.0);
        section_title(ui, "Transform");
        ui.add_space(3.0);
        let (mut gx, mut gy, mut gw, mut gh, mut gr) = (item.x, item.y, item.w, item.h, item.rotation);
        let mut geo_changed = false;
        let bw = ((ui.available_width() - 6.0) * 0.5).floor();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            w.inactive.bg_stroke = Stroke::NONE;
            let any = f32::MIN..=f32::MAX;
            ui.horizontal(|ui| {
                geo_changed |= num_box(ui, "X", &mut gx, any.clone(), "", bw).changed();
                geo_changed |= num_box(ui, "Y", &mut gy, any, "", bw).changed();
            });
            ui.horizontal(|ui| {
                geo_changed |= num_box(ui, "W", &mut gw, 20.0..=10000.0, "", bw).changed();
                geo_changed |= num_box(ui, "H", &mut gh, 12.0..=10000.0, "", bw).changed();
            });
            if item.r#type != "section" {
                geo_changed |= num_box(ui, "Rotate", &mut gr, -180.0..=180.0, "°", bw).changed();
            }
        });
        if geo_changed {
            let mut c = changed_item.unwrap_or_else(|| item.clone());
            c.x = gx;
            c.y = gy;
            c.w = gw;
            c.h = gh;
            c.rotation = normalize_angle(gr);
            changed_item = Some(c);
        }

        if let Some(updated) = changed_item.filter(|_| !item.locked) {
            self.panel_undo(ui.ctx(), item_id);
            if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| i.id == item_id) {
                *slot = updated;
                self.schedule_save();
            }
        }
        ui.add_space(4.0);
        self.radius_slider(ui);
        if let Some(hx) = copy_hex {
            self.copy_text(&hx, &format!("Copied {hx}"));
        }
        if let Some(aid) = extract_for {
            self.request_extract_palette(&aid);
        }
        if let Some((aid, pid)) = shuffle_for {
            self.request_shuffle_palette(&aid, pid);
        }
        if let Some(u) = open_url {
            self.open_link(&u);
        }
    }

    fn panel_undo(&mut self, ctx: &egui::Context, item_id: &str) {
        let typing = commands::typing(ctx).then(|| ctx.memory(|m| m.focused())).flatten();
        let hold = ctx.dragged_id().or(typing).map(|w| (item_id.to_string(), w));
        let letting_go = ctx.input(|i| i.pointer.any_released()) && self.panel_step.as_ref().is_some_and(|s| s.0 == item_id);
        if letting_go || (hold.is_some() && hold == self.panel_step) {
            return;
        }
        self.push_undo();
        self.panel_step = hold;
    }

    fn item_buttons(&mut self, ui: &mut egui::Ui, locked: Option<bool>) {
        let fw = ui.available_width();
        let half = (fw - 6.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui_pill_btn(ui, "Duplicate", if locked.is_some() { half } else { fw }, false, true).on_hover_text(tip("dup", "")).clicked() {
                self.duplicate_selected();
            }
            if let Some(on) = locked {
                let what = if on { "Unlock" } else { "Lock" };
                if ui_pill_btn(ui, what, half, false, true).on_hover_text(tip("lock", what)).clicked() {
                    self.toggle_lock_selected();
                }
            }
        });
        ui.add_space(3.0);
        if ui_pill_btn(ui, "Delete", fw, true, true).on_hover_text(tip("del", "")).clicked() {
            self.delete_with_undo();
        }
    }
}

fn kind_name(kind: &str) -> &'static str {
    match kind {
        "image" => "Image",
        "palette" => "Palette",
        "swatch" => "Swatch",
        "sticky" => "Note",
        "heading" => "Heading",
        "text" => "Text",
        "arrow" => "Arrow",
        "separator" => "Line",
        "section" => "Frame",
        "shape" => "Shape",
        "stroke" => "Brush stroke",
        "link" => "Link",
        _ => "Item",
    }
}

fn text_box(ui: &mut egui::Ui, value: &mut String, hint: &str, lines: bool) -> egui::Response {
    let e = if lines { egui::TextEdit::multiline(value).desired_rows(3) } else { egui::TextEdit::singleline(value) };
    ui.add(
        e.hint_text(egui::RichText::new(hint).color(th().text_muted))
            .text_color(th().text)
            .background_color(th().well)
            .margin(egui::Margin::symmetric(8, 5))
            .desired_width(f32::INFINITY),
    )
}

pub(super) fn num_box(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str, w: f32) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    ui.painter().rect_filled(r, R_SM - 1.0, th().well);
    ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), th().text_sec);
    let x = r.left() + 14.0 + 7.0 * label.chars().count().max(1) as f32;
    let field = Rect::from_min_max(pos2(x, r.top() + 2.0), r.max - vec2(2.0, 2.0));
    ui.put(field, egui::DragValue::new(v).range(range).clamp_existing_to_range(false).speed(1.0).suffix(suffix).max_decimals(0))
        .on_hover_text(if label == "Size" { "Brush size ([ and ])" } else { "Drag to change, or click to type" })
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(12.0).strong().color(th().text));
}

fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.0).color(th().text_sec));
}

fn color_chip(ui: &mut egui::Ui, size: Vec2, col: Color32, active: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let ease = egui::emath::easing::cubic_out;
    let ht = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hov"), resp.hovered(), motion::secs(0.12), ease);
    let at = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("act"), active, motion::secs(0.16), ease);
    let p = ui.painter();
    let chip = r.shrink(2.0 + 1.5 * at - ht);
    p.rect_filled(chip, 5.0, col);
    p.rect_stroke(chip, 5.0, Stroke::new(1.0_f32, th().ink((44.0 + ht * 40.0) as u8)), StrokeKind::Inside);
    if at > 0.01 {
        p.rect_stroke(r, 7.0, Stroke::new(1.5_f32, th().accent_bright.gamma_multiply(at)), StrokeKind::Inside);
    }
    resp
}
