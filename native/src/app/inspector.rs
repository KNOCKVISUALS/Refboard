use super::overlays::{field_label, text_box, toggle_row};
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
                if ui.ctx().dragged_id().is_none() && !commands::typing(ui.ctx()) && !ui.input(|i| i.pointer.any_released()) {
                    self.panel_step = None;
                }
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(rect, 0.0, th().chrome);
                p.line_segment(
                    [rect.left_top(), rect.left_bottom()],
                    Stroke::new(1.0_f32, th().ink(LINE)),
                );
                let inner = Rect::from_min_max(
                    pos2(rect.left() + 14.0, rect.top() + top_pad + 8.0),
                    pos2(rect.right() - 14.0, rect.bottom() - 12.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    let title = match self.selected.as_slice() {
                        [] => "Board".to_string(),
                        [id] => self.active_board().items.iter().find(|i| &i.id == id).map_or("Item", |i| kind_name(&i.r#type)).into(),
                        many => count(many.len(), "item"),
                    };
                    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                    paint_text_truncated(ui.painter(), head.left_center(), Align2::LEFT_CENTER, &title, ty::head(), th().text, head.width() - 88.0);
                    let row = head.translate(vec2(7.0, 0.0));
                    let mut tools = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
                    tools.spacing_mut().item_spacing.x = 0.0;
                    if ui_icon_btn(&mut tools, Icon::X, 14.0, ROW, false, false, &tip("insp", "Hide")).clicked() {
                        self.inspector_open = false;
                    }
                    for (id, icon) in [("redo", Icon::Redo), ("undo", Icon::Undo)] {
                        let why = self.blocked(id);
                        let hit = tools
                            .add_enabled_ui(why.is_none(), |ui| {
                                let resp = ui_icon_btn(ui, icon, 16.0, ROW, false, false, &tip(id, ""));
                                resp.on_disabled_hover_text(why.unwrap_or("")).clicked()
                            })
                            .inner;
                        if hit {
                            self.run_actions(&ui.ctx().clone(), [id]);
                        }
                    }
                    inspector_sep(ui);

                    let h = ui.available_height();
                    scroll_area(ui, "inspector", h, th().chrome, |ui| match self.selected.as_slice() {
                        [] => self.draw_board_inspector(ui),
                        [id] => {
                            let id = id.clone();
                            self.draw_single_inspector(ui, &id);
                        }
                        _ => self.draw_multi_inspector(ui),
                    });
                });
            });
    }

    pub(super) fn draw_board_inspector(&mut self, ui: &mut egui::Ui) {
        field_label(ui, "Background");
        let cur_bg = self.active_board().background.clone();
        chip_row(ui, |ui| {
            if theme_chip(ui, cur_bg == BG_THEME).clicked() {
                self.match_board_theme();
            }
            for (bid, label, col) in PS_BACKGROUNDS {
                let resp = color_chip(ui, *col, cur_bg == *bid);
                if resp.on_hover_text(*label).clicked() {
                    self.push_undo();
                    self.active_board_mut().background = (*bid).into();
                    self.schedule_save();
                }
            }
        });
        let mut gray = self.active_board().grayscale;
        ui.add_space(8.0);
        if toggle_row(ui, "Preview in grayscale", "", &mut gray) {
            self.toggle_board_gray();
        }
        group_sep(ui);
        section_title(ui, "Layout");
        field_label(ui, "Grid");
        if let Some(m) = segmented_control(ui, Id::new("seg_grid"), &[("none", "None"), ("dots", "Dots"), ("lines", "Lines")], self.state.settings.grid_mode.as_str()) {
            self.state.settings.grid_mode = m.into();
            self.schedule_save();
        }
        ui.add_space(8.0);
        if toggle_row(ui, "Snap to other items", "", &mut self.state.settings.snap_enabled) {
            self.schedule_save();
        }
        ui.add_space(12.0);
        field_label(ui, "Arrange");
        self.arrange_buttons(ui);
        self.respace_slider(ui);
    }

    fn panel_action(&mut self, ui: &mut egui::Ui, id: &'static str) {
        let why = self.blocked(id);
        let hit = ui
            .add_enabled_ui(why.is_none(), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let full = ui.available_rect_before_wrap();
                let r = Rect::from_min_size(full.min - vec2(8.0, 0.0), vec2(full.width() + 16.0, ROW));
                let mut row = ui.new_child(egui::UiBuilder::new().max_rect(r));
                let resp = action_row(&mut row, r.width(), id);
                ui.advance_cursor_after_rect(Rect::from_min_size(full.min, vec2(full.width(), ROW)));
                resp.on_disabled_hover_text(why.unwrap_or("")).clicked()
            })
            .inner;
        if hit {
            self.run_actions(&ui.ctx().clone(), [id]);
        }
    }

    pub(super) fn draw_multi_inspector(&mut self, ui: &mut egui::Ui) {
        section_title(ui, "Layout");
        self.arrange_buttons(ui);
        self.respace_slider(ui);
        self.radius_slider(ui);
        if self.active_board().items.iter().any(|i| i.r#type == "image" && self.selected.contains(&i.id)) {
            group_sep(ui);
            section_title(ui, "Images");
            icon_row(ui, |ui| self.image_edit_buttons(ui, None));
        }
        group_sep(ui);
        section_title(ui, "Align");
        icon_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (mode, ic, tip) in [
                ("left", Icon::AlignLeft, action("al_left").name),
                ("centerH", Icon::AlignCenterH, action("al_center").name),
                ("right", Icon::AlignRight, action("al_right").name),
                ("top", Icon::AlignTop, action("al_top").name),
                ("centerV", Icon::AlignCenterV, action("al_middle").name),
                ("bottom", Icon::AlignBottom, action("al_bottom").name),
            ] {
                if ui_icon_btn(ui, ic, 16.0, ROW, false, false, tip).clicked() {
                    self.align_selected(mode);
                }
            }
        });
        ui.add_space(12.0);
        field_label(ui, "Distribute spacing");
        let why = self.blocked("dist_h");
        if let Some(n) = pair(ui, ["Horizontal", "Vertical"], why) {
            self.distribute_selected(n == 0);
        }
        ui.add_space(12.0);
        field_label(ui, "Match the first one");
        if let Some(n) = pair(ui, ["Same width", "Same height"], None) {
            self.match_selected_size(n == 0);
        }
        group_sep(ui);
        self.panel_action(ui, "group");
        self.item_buttons(ui, None);
    }

    pub(super) fn draw_single_inspector(&mut self, ui: &mut egui::Ui, item_id: &str) {
        let Some(item) = self.active_board().items.iter().find(|i| i.id == item_id).cloned() else {
            return;
        };
        if item.locked {
            ui.label(say("Locked. Unlock it to make changes.", ty::small(), th().text_sec));
            ui.add_space(8.0);
            if let Some(hx) = item.hex.as_deref().filter(|_| item.r#type == "swatch") {
                if ui_pill_btn(ui, "Copy hex", ui.available_width(), false, true).clicked() {
                    self.copy_text(hx, &format!("Copied {hx}"));
                }
                ui.add_space(8.0);
            }
            if let Some(u) = item.source_url.as_deref().filter(|_| item.r#type == "link") {
                if ui_pill_btn(ui, "Open in browser", ui.available_width(), false, true).clicked() {
                    self.open_link(u);
                }
                ui.add_space(6.0);
            }
        }
        ui.add_enabled_ui(!item.locked, |ui| self.item_fields(ui, &item, item_id));
        group_sep(ui);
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
                    let fw = ui.available_width();
                    let (header, response) = ui.allocate_exact_size(vec2(fw, 54.), Sense::hover());
                    response.on_hover_text(&asset.name);
                    let p = ui.painter();
                    let tile = Rect::from_center_size(pos2(header.left()+23.,header.center().y),Vec2::splat(46.));
                    p.rect_filled(tile, R_SM, th().well);
                    if let Some(tex) = self.tex(aid) {
                        let size = tex.size_vec2();
                        let dst = Rect::from_center_size(tile.center(), size * (42. / size.max_elem()));
                        p.image(tex.id(),dst,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color32::WHITE);
                    }
                    let x = tile.right()+10.;
                    paint_text_truncated(p,pos2(x,header.center().y-10.),Align2::LEFT_CENTER,&asset.name,
                        crate::fonts::strong(14.),th().text,header.right()-x);
                    paint_text_truncated(p,pos2(x,header.center().y+10.),Align2::LEFT_CENTER,
                        &format!("{} × {} px",asset.width,asset.height),FontId::proportional(13.),th().text_sec,header.right()-x);
                    ui.add_space(6.);
                    let working = self.cutting.as_deref() == Some(item_id);
                    let label = if working { "Removing background…" } else { "Remove background" };
                    let remove = ui_pill_btn(ui, label, fw, false, self.cutting.is_none());
                    if working {
                        paint_progress(ui.painter(), remove.rect);
                    }
                    if remove.on_hover_text("Undo restores the original.").clicked() {
                        self.remove_bg(item);
                    }
                    ui.add_space(4.);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.;
                        if ui_pill_btn(ui, "Extract palette", fw - 74., false, true).clicked() {
                            extract_for = Some(aid.clone());
                        }
                        if ui_pill_btn(ui, "Shuffle", 68., false, true).on_hover_text("Try other colours from this image").clicked() {
                            shuffle_for = Some((aid.clone(), None));
                        }
                    });
                    inspector_sep(ui);
                    field_label(ui, "In its frame");
                    ui.add_space(3.0);
                    let fit = item.fit.as_deref().unwrap_or("contain");
                    if let Some(m) = segmented_control(ui, Id::new("seg_fit"), &[("contain", "Fit"), ("cover", "Fill")], if fit == "cover" { "cover" } else { "contain" }) {
                        let mut c = item.clone();
                        c.fit = Some(m.into());
                        changed_item = Some(c);
                    }
                    ui.add_space(12.0);
                    field_label(ui, "Adjust");
                    let mut adjusted = icon_row(ui, |ui| self.image_edit_buttons(ui, Some(item)));
                    if crate::crop::is_cropped(item) && ui_pill_btn(ui, "Remove crop", ui.available_width(), false, !item.locked).clicked() {
                        self.reset_crop(&item.id);
                        adjusted = true;
                    }
                    if adjusted {
                        return;
                    }
                    ui.add_space(12.0);
                    field_label(ui, "Caption");
                    let mut cap = item.caption.clone().unwrap_or_default();
                    if text_box(ui, &mut cap, "Shown on the image", false, None).changed() {
                        let mut c = item.clone();
                        c.caption = Some(cap);
                        changed_item = Some(c);
                    }
                    ui.add_space(12.0);
                    field_label(ui, "Tags");
                    if !asset.tags.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                            for (ti, tag) in asset.tags.iter().enumerate() {
                                if tag_chip(ui, tag).clicked() {
                                    if let Some(a) = self.state.assets.iter_mut().find(|x| x.id == *aid) {
                                        a.tags.remove(ti);
                                    }
                                    self.schedule_save();
                                }
                            }
                        });
                    }
                    let tag_resp = text_box(ui, &mut self.tag_input, "Add a tag, then Enter", false, None);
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
                    group_sep(ui);
                    section_title(ui, "Colors");
                    if !asset.palette.is_empty() {
                        copy_hex = hex_chips(ui, &asset.palette);
                        ui.add_space(4.0);
                    }
                    group_sep(ui);
                }
            }
        } else if item.r#type == "palette" {
            if let Some(ref cols) = item.colors {
                copy_hex = hex_chips(ui, cols);
                ui.add_space(8.0);
            }
            if let Some(ref aid) = item.asset_id {
                if ui_pill_btn(ui, "Try other colors", ui.available_width(), false, true).clicked() {
                    shuffle_for = Some((aid.clone(), Some(item.id.clone())));
                }
            }
            group_sep(ui);
        } else if item.r#type == "swatch" {
            let mut nm = item.name.clone().unwrap_or_default();
            field_label(ui, "Name");
            if text_box(ui, &mut nm, "Untitled", false, None).changed() {
                let mut c = item.clone();
                c.name = Some(nm);
                changed_item = Some(c);
            }
            if self.swatch_hex_id != item.id {
                self.swatch_hex_id = item.id.clone();
                self.swatch_hex_buf = item.hex.clone().unwrap_or_else(|| "#3892BA".into());
            }
            ui.add_space(12.0);
            field_label(ui, "Hex");
            if text_box(ui, &mut self.swatch_hex_buf, "#RRGGBB", false, None).changed() {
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
            group_sep(ui);
        } else if item.r#type == "sticky" {
            let mut pick_tone = None;
            let mut txt = item.text.clone().unwrap_or_default();
            if text_box(ui, &mut txt, "Write something", true, None).changed() {
                let mut c = item.clone();
                c.text = Some(txt);
                auto_fit_text_item(&mut c, ui.painter());
                changed_item = Some(c);
            }
            ui.add_space(12.0);
            field_label(ui, "Color");
            chip_row(ui, |ui| {
                for (i, (tid, name, bg, _)) in STICKY_TONES.iter().enumerate() {
                    if let Some(col) = parse_hex(bg) {
                        let resp = color_chip(ui, col, item.tone.as_deref() == Some(*tid));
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
            group_sep(ui);
        } else if item.r#type == "heading" || item.r#type == "text" {
            let mut txt = item.text.clone().unwrap_or_default();
            if text_box(ui, &mut txt, "Write something", true, None).changed() {
                let mut c = item.clone();
                c.text = Some(txt);
                auto_fit_text_item(&mut c, ui.painter());
                changed_item = Some(c);
            }
            ui.add_space(4.0);
            icon_row(ui, |ui| {
                if ui_icon_btn(ui, Icon::Bold, 16.0, ROW, item.bold, false, "Bold").clicked() {
                    let mut c = item.clone();
                    c.bold = !c.bold;
                    auto_fit_text_item(&mut c, ui.painter());
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::Italic, 16.0, ROW, item.italic, false, "Italic").clicked() {
                    let mut c = item.clone();
                    c.italic = !c.italic;
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::Underline, 16.0, ROW, item.underline, false, "Underline").clicked() {
                    let mut c = item.clone();
                    c.underline = !c.underline;
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::Strikethrough, 16.0, ROW, item.strikethrough, false, "Strikethrough").clicked() {
                    let mut c = item.clone();
                    c.strikethrough = !c.strikethrough;
                    changed_item = Some(c);
                }
                let is_h = item.is_heading || item.r#type == "heading";
                if ui_icon_btn(ui, Icon::Heading, 16.0, ROW, is_h, false, "Heading").clicked() {
                    let mut c = item.clone();
                    let next_h = !is_h;
                    c.is_heading = next_h;
                    c.r#type = if next_h { "heading" } else { "text" }.into();
                    c.font_size = Some(text::other_size(item, next_h));
                    auto_fit_text_item(&mut c, ui.painter());
                    changed_item = Some(c);
                }
                if ui_icon_btn(ui, Icon::BulletList, 16.0, ROW, item.bullet_list, false, "Bulleted list").clicked() {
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
            ui.add_space(4.0);
            if slide_row(ui, "Size", &mut fs, 2.0..=400.0, true, "px").changed() {
                let mut c = item.clone();
                c.font_size = Some(fs);
                auto_fit_text_item(&mut c, ui.painter());
                changed_item = Some(c);
            }
            ui.add_space(12.0);
            field_label(ui, "Color");
            self.color_button(ui, picker::Of::Text(item.id.clone()), ui.available_width());
            group_sep(ui);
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
            ui.add_space(12.0);
            field_label(ui, "Label");
            let mut lbl = item.text.clone().unwrap_or_default();
            if text_box(ui, &mut lbl, "None", false, None).changed() {
                let mut c = item.clone();
                c.text = if lbl.is_empty() { None } else { Some(lbl) };
                changed_item = Some(c);
            }
            group_sep(ui);
        } else if item.r#type == "section" {
            let mut title = item.title.clone().unwrap_or_else(|| "Frame".into());
            if text_box(ui, &mut title, "Title", false, None).changed() {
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
            group_sep(ui);
        } else if item.r#type == "shape" {
            let is_circle = item.shape_kind.as_deref() == Some("circle");
            if let Some(m) = segmented_control(ui, Id::new("seg_shape"), &[("rect", "Rectangle"), ("circle", "Ellipse")], if is_circle { "circle" } else { "rect" }) {
                let mut c = item.clone();
                c.shape_kind = Some(m.into());
                changed_item = Some(c);
            }
            group_sep(ui);
        } else if ink::is_stroke(item) {
            field_label(ui, "Color");
            self.color_button(ui, picker::Of::Text(item.id.clone()), ui.available_width());
            ui.add_space(4.0);
            let (mut width, mut seen) = (ink::width_of(item), item.opacity.unwrap_or(1.0) * 100.0);
            if slide_row(ui, "Size", &mut width, 0.2..=200.0, true, "px").changed() {
                let mut c = item.clone();
                c.thickness = Some(width);
                changed_item = Some(c);
            }
            if slide_row(ui, "Opacity", &mut seen, 10.0..=100.0, false, "%").changed() {
                seen = seen.round();
                let mut c = item.clone();
                c.opacity = (seen < 100.0).then_some(seen / 100.0);
                changed_item = Some(c);
            }
            group_sep(ui);
        } else if item.r#type == "link" {
            let mut title = item.title.clone().unwrap_or_default();
            if text_box(ui, &mut title, "Title", false, None).changed() {
                let mut c = item.clone();
                c.title = Some(title);
                changed_item = Some(c);
            }
            if let Some(ref u) = item.source_url {
                if ui_pill_btn(ui, "Open in browser", ui.available_width(), false, true).clicked() {
                    open_url = Some(u.clone());
                }
            }
            group_sep(ui);
        }

        ui.add_space(4.0);
        egui::CollapsingHeader::new(egui::RichText::new("Position and size").size(13.).color(th().text))
            .id_salt("inspector_geometry")
            .show_unindented(ui, |ui| {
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
                        geo_changed |= num_box(ui, "Turn", &mut gr, -180.0..=180.0, "°", bw).changed();
                    }
                });
                if geo_changed {
                    let mut c = changed_item.take().unwrap_or_else(|| item.clone());
                    c.x = gx;
                    c.y = gy;
                    c.w = gw;
                    c.h = gh;
                    c.rotation = normalize_angle(gr);
                    changed_item = Some(c);
                }
            });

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
        self.panel_action(ui, "dup");
        if let Some(on) = locked {
            let full = ui.available_rect_before_wrap();
            let r = Rect::from_min_size(full.min - vec2(8.0, 0.0), vec2(full.width() + 16.0, ROW));
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(r));
            let (icon, what) = if on { (Icon::Unlock, "Unlock") } else { (Icon::Lock, "Lock") };
            if menu_row(&mut row, r.width(), Some(icon), what, commands::keys("lock").as_deref(), false, false).clicked() {
                self.toggle_lock_selected();
            }
            ui.advance_cursor_after_rect(Rect::from_min_size(full.min, vec2(full.width(), ROW)));
        }
        self.panel_action(ui, "del");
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

pub(super) fn num_box(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, unit: &str, w: f32) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover());
    let resp = number(ui, r, v, range, unit);
    ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, label, ty::small(), th().text_sec);
    resp.on_hover_text(if label == "Size" { "Drag or type a size. Press [ or ] to change it." } else { "Drag to change, or click to type" })
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(say(text, ty::label(), th().text));
}

fn pair(ui: &mut egui::Ui, labels: [&str; 2], blocked: Option<&str>) -> Option<usize> {
    let w = (ui.available_width() - 6.0) * 0.5;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let mut hit = None;
        for (i, label) in labels.into_iter().enumerate() {
            let resp = ui_pill_btn(ui, label, w, false, blocked.is_none());
            let resp = if let Some(why) = blocked { resp.on_hover_text(why) } else { resp };
            if resp.clicked() {
                hit = Some(i);
            }
        }
        hit
    })
    .inner
}

const CHIP: f32 = 24.0;

fn chip_row<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        let w = ui.available_width();
        let n = ((w + 4.0) / (CHIP + 4.0)).floor().max(2.0);
        ui.spacing_mut().item_spacing = vec2((w - n * CHIP) / (n - 1.0) - 0.01, 6.0);
        ui.horizontal_wrapped(body).inner
    })
    .inner
}

fn hex_chips(ui: &mut egui::Ui, colors: &[String]) -> Option<String> {
    let mut hit = None;
    let known: Vec<_> = colors.iter().filter_map(|h| Some((h, parse_hex(h)?))).collect();
    let n = known.len().max(1) as f32;
    let w = (ui.available_width() - 4.0 * (n - 1.0)) / n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (hex, c) in known {
            let (r, resp) = ui.allocate_exact_size(vec2(w, CHIP), Sense::click());
            paint_chip(ui, r, &resp, c, None);
            if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("Copy {hex}")).clicked() {
                hit = Some(hex.clone());
            }
        }
    });
    hit
}

fn paint_chip(ui: &egui::Ui, r: Rect, resp: &egui::Response, col: Color32, other: Option<Color32>) {
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let p = ui.painter();
    p.rect_filled(r, R_XS, col);
    if let Some(c) = other {
        let mut half = crate::brand::rounded(&[(r.left(), r.top(), R_XS), (r.right(), r.top(), R_XS), (r.right(), r.bottom(), R_XS), (r.left(), r.bottom(), R_XS)]);
        half.retain(|q| (q.x - r.left()) + (q.y - r.top()) >= r.width());
        p.add(egui::Shape::convex_polygon(half, c, Stroke::NONE));
    }
    p.rect_stroke(r, R_XS, Stroke::new(1.0_f32, lerp_color(th().ink(EDGE), th().ink(140), ht)), StrokeKind::Inside);
    if resp.has_focus() {
        focus_ring(p, r.expand(2.0), R_SM);
    }
}

fn color_chip(ui: &mut egui::Ui, col: Color32, active: bool) -> egui::Response {
    split_chip(ui, col, None, active)
}

fn theme_chip(ui: &mut egui::Ui, active: bool) -> egui::Response {
    let other = theme::by_id(if th().light { "refboard" } else { "daylight" }).board;
    let resp = split_chip(ui, th().board, Some(other), active);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, active, "Match theme"));
    resp.on_hover_text("Match theme")
}

fn split_chip(ui: &mut egui::Ui, col: Color32, other: Option<Color32>, active: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(CHIP), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let at = ease(ui.ctx(), resp.id.with("act"), active, T_STATE);
    paint_chip(ui, r.shrink(4.0 * at), &resp, col, other);
    if at > 0.01 {
        ui.painter().rect_stroke(r, R_SM + 1.0, Stroke::new(2.0_f32, th().accent_bright.gamma_multiply(at)), StrokeKind::Inside);
    }
    resp
}

fn tag_chip(ui: &mut egui::Ui, tag: &str) -> egui::Response {
    let mut job = egui::text::LayoutJob::simple_singleline(tag.into(), ty::small(), th().text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((ui.max_rect().width() - 32.0).max(20.0));
    let g = ui.painter().layout_job(job);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 32.0, CHIP), Sense::click());
    let ht = hover_or_focus(ui, &resp);
    let p = ui.painter();
    p.rect_filled(r, R_XS, lerp_color(th().button, th().button_hover, ht));
    p.galley(pos2(r.left() + 8.0, r.center().y - g.size().y * 0.5), g, th().text);
    icons::draw(p, Rect::from_center_size(pos2(r.right() - 12.0, r.center().y), Vec2::splat(12.0)), Icon::X, lerp_color(th().text_sec, th().text, ht));
    if resp.has_focus() {
        focus_ring(p, r, R_XS);
    }
    resp.on_hover_text("Remove this tag")
}

fn hover_or_focus(ui: &egui::Ui, resp: &egui::Response) -> f32 {
    ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER)
}
