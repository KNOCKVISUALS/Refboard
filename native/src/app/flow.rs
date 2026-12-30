use super::*;

#[derive(Default)]
pub(super) struct Flow {
    started: bool,
    pub recent: Vec<&'static str>,
    pub toast_undo: Option<ToastUndo>,
    pub previews: boards::Previews,
}

pub(super) enum ToastUndo {
    Step(usize),
    Board(usize, Box<Board>),
    /// Nothing to undo, the button opens the library folder.
    Folder,
}

const UNDO_TIME: Duration = Duration::from_millis(7000);

const PASTE: &str = on_mac("Ctrl+V", "Cmd+V");
const FIND: &str = on_mac("Ctrl+F", "Cmd+F");
const BOARDS: &str = on_mac("Ctrl+B", "Cmd+B");

pub(super) fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub(super) struct StartLayout {
    pub name: &'static str,
    pub about: &'static str,
}

pub(super) const LAYOUTS: &[StartLayout] = &[
    StartLayout { name: "Moodboard", about: "Photos, texture, type and color" },
    StartLayout { name: "Brand direction", about: "Logo, palette, type, do and don't" },
    StartLayout { name: "Storyboard", about: "Six frames with captions" },
    StartLayout { name: "Compare options", about: "Three routes with pros and cons" },
];

pub(super) fn layout_items(which: usize, light: bool, ctx: &egui::Context) -> Vec<BoardItem> {
    let [ink, soft, line] = ink::INKS.map(|i| if light { i[3] } else { i[0] });
    let out = std::cell::RefCell::new(Vec::<BoardItem>::new());
    let text = |heading: bool, x: f32, y: f32, w: f32, size: f32, s: &str| {
        let mut i = BoardItem::new(if heading { "heading" } else { "text" }, x, y, w, 30.0);
        i.is_heading = heading;
        i.bold = heading;
        i.text = Some(s.into());
        i.font_size = Some(size);
        i.color = Some(if heading { ink } else { soft }.into());
        i.align = Some("left".into());
        fit_text(&mut i, ctx);
        out.borrow_mut().push(i);
    };
    let section = |x: f32, y: f32, w: f32, h: f32, title: &str| {
        let mut i = BoardItem::new("section", x, y, w, h);
        i.title = Some(title.into());
        i.border_color = Some(line.into());
        out.borrow_mut().push(i);
    };
    let swatch = |x: f32, y: f32, name: &str, hex: &str| {
        let mut i = BoardItem::new("swatch", x, y, 112.0, 140.0);
        i.name = Some(name.into());
        i.hex = Some(hex.into());
        out.borrow_mut().push(i);
    };
    let note = |tone: &str, x: f32, y: f32, w: f32, h: f32, s: &str| {
        let mut i = BoardItem::new("sticky", x, y, w, h);
        if let Some((id, _, bg, fg)) = STICKY_TONES.iter().find(|t| t.0 == tone) {
            (i.tone, i.bg, i.fg) = (Some((*id).into()), Some((*bg).into()), Some((*fg).into()));
        }
        i.text = Some(s.into());
        i.font_size = Some(18.0);
        out.borrow_mut().push(i);
    };
    match which {
        0 => {
            text(true, -606.0, -430.0, 700.0, 40.0, "Project name");
            text(false, -606.0, -372.0, 640.0, 17.0, "What this board is for, in one line.");
            section(-600.0, -300.0, 640.0, 500.0, "Photography");
            section(64.0, -300.0, 536.0, 236.0, "Texture");
            section(64.0, -36.0, 536.0, 236.0, "Type");
            section(-600.0, 228.0, 640.0, 180.0, "Color");
            for (i, (n, h)) in
                [("Asphalt", "#2B2E33"), ("Cobalt", "#2456C7"), ("Tomato", "#D8402F"), ("Lemon", "#F1D23B"), ("Concrete", "#B9BDBF")]
                    .into_iter()
                    .enumerate()
            {
                swatch(-584.0 + i as f32 * 122.0, 248.0, n, h);
            }
            note("yellow", 64.0, 228.0, 256.0, 180.0, on_mac("Drop images into a frame, then press Ctrl+P to tidy them.", "Drop images into a frame, then press Cmd+P to tidy them."));
            note("blue", 344.0, 228.0, 256.0, 180.0, "Write the three words this has to feel like.");
        }
        1 => {
            text(true, -606.0, -430.0, 700.0, 40.0, "Brand direction");
            text(false, -606.0, -372.0, 640.0, 17.0, "Who it is for, and what they should feel.");
            section(-600.0, -300.0, 380.0, 330.0, "Logo ideas");
            section(-196.0, -300.0, 796.0, 330.0, "In use");
            section(-600.0, 62.0, 640.0, 180.0, "Palette");
            for (i, (n, h)) in
                [("Pine", "#1E4035"), ("Grass", "#4F9D5B"), ("Mustard", "#E0AE2B"), ("Slate", "#5B6670"), ("Chalk", "#F1F1EC")]
                    .into_iter()
                    .enumerate()
            {
                swatch(-584.0 + i as f32 * 122.0, 82.0, n, h);
            }
            section(64.0, 62.0, 536.0, 180.0, "Type");
            text(true, 88.0, 80.0, 480.0, 56.0, "Aa Bb Cc");
            text(false, 88.0, 164.0, 480.0, 17.0, "Which typeface, at which sizes?");
            note("green", -600.0, 274.0, 588.0, 134.0, "Do");
            note("red", 12.0, 274.0, 588.0, 134.0, "Don't");
        }
        2 => {
            text(true, -606.0, -430.0, 700.0, 40.0, "Storyboard");
            text(false, -606.0, -372.0, 640.0, 17.0, "Drop a sketch or a still into each frame.");
            let shots = [
                ("1  Opening", "Where are we? Set the place and the light."),
                ("2  Arrival", "Who comes in, and from which side?"),
                ("3  Detail", "Which object do we need to see?"),
                ("4  Turn", "What changes here?"),
                ("5  Reaction", "Who reacts, and how?"),
                ("6  Close", "What is the last thing on screen?"),
            ];
            for (i, (title, caption)) in shots.into_iter().enumerate() {
                let (x, y) = (-600.0 + (i % 3) as f32 * 410.0, -300.0 + (i / 3) as f32 * 360.0);
                section(x, y, 380.0, 214.0, title);
                text(false, x - 6.0, y + 224.0, 380.0, 16.0, caption);
            }
        }
        _ => {
            text(true, -606.0, -430.0, 700.0, 40.0, "Which way?");
            text(false, -606.0, -372.0, 640.0, 17.0, "Put each route in its own frame and compare them side by side.");
            for (i, name) in ["Option A", "Option B", "Option C"].into_iter().enumerate() {
                let x = -600.0 + i as f32 * 410.0;
                section(x, -300.0, 380.0, 500.0, name);
                note("green", x, 220.0, 182.0, 160.0, "What works");
                note("red", x + 198.0, 220.0, 182.0, 160.0, "What doesn't");
            }
        }
    }
    let mut items = out.into_inner();
    for (z, i) in items.iter_mut().enumerate() {
        i.z = z as i32;
    }
    items
}

pub(super) fn layout_card(ui: &mut egui::Ui, which: usize, size: Vec2, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let l = &LAYOUTS[which];
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_STATE);
    let st = ease(ui.ctx(), resp.id.with("act"), selected, T_STATE);
    let r = r.shrink(1.2 * press(ui.ctx(), resp.id, resp.is_pointer_button_down_on()));
    let p = ui.painter();
    p.rect_filled(r, R_MD, lerp_color(th().button, th().button_hover, ht));
    let thumb = Rect::from_min_max(r.min + vec2(6.0, 6.0), pos2(r.right() - 6.0, r.bottom() - 26.0));
    p.rect_filled(thumb, R_XS, th().well);
    let light = th().light;
    let items = ui.ctx().data_mut(|d| d.get_temp::<Arc<Vec<BoardItem>>>(Id::new(("layout_items", which, light))));
    let items = items.unwrap_or_else(|| {
        let v = Arc::new(layout_items(which, light, ui.ctx()));
        ui.ctx().data_mut(|d| d.insert_temp(Id::new(("layout_items", which, light)), v.clone()));
        v
    });
    boards::paint_mini(p, thumb.shrink(4.0), &items, if light { Tone::Light } else { Tone::Dark }, |_| None);
    if st > 0.01 {
        p.rect_stroke(r, R_MD, Stroke::new(2.0_f32, th().accent_bright.gamma_multiply(st)), StrokeKind::Inside);
    }
    if resp.has_focus() {
        focus_ring(p, r.expand(2.5), R_MD + 2.5);
    }
    let fg = lerp_color(th().text_sec, th().text, ht.max(st));
    paint_text_truncated(p, pos2(r.center().x, r.bottom() - 13.0), Align2::CENTER_CENTER, l.name, ty::small(), fg, r.width() - 12.0);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, l.name));
    resp
}

/// With `line`, one line under the cards says what the one at the pointer holds. Without it, a tooltip does.
pub(super) fn layout_picker(ui: &mut egui::Ui, cols: usize, current: Option<usize>, line: bool) -> Option<usize> {
    const GAP: f32 = 8.0;
    let w = ((ui.available_width() - GAP * (cols - 1) as f32) / cols as f32).floor();
    let (mut hit, mut at) = (None, current);
    ui.spacing_mut().item_spacing = Vec2::splat(GAP);
    for row in (0..LAYOUTS.len()).collect::<Vec<_>>().chunks(cols) {
        ui.horizontal(|ui| {
            for &i in row {
                let mut resp = layout_card(ui, i, vec2(w, (w * 0.62).round() + 24.0), current == Some(i));
                if resp.hovered() || resp.has_focus() {
                    at = Some(i);
                }
                if !line {
                    resp = resp.on_hover_text(LAYOUTS[i].about);
                }
                if resp.clicked() {
                    hit = Some(i);
                }
            }
        });
    }
    if line {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        let about = at.map_or("", |i| LAYOUTS[i].about);
        paint_text_truncated(ui.painter(), r.left_center(), Align2::LEFT_CENTER, about, ty::small(), th().text_sec, r.width());
    }
    hit
}

fn big_btn(ui: &mut egui::Ui, icon: Icon, label: &str, keys: Option<&str>, primary: bool, width: Option<f32>) -> egui::Response {
    let g = ui.painter().layout_no_wrap(label.into(), ty::body(), Color32::PLACEHOLDER);
    let kw = keys.map_or(0.0, |k| keycaps_width(ui.painter(), k) + 12.0);
    let w = width.unwrap_or(g.size().x + kw + 54.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 38.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let ht = ease(ui.ctx(), resp.id.with("hov"), resp.hovered() || resp.has_focus(), T_HOVER);
    let br = r.shrink(1.2 * press(ui.ctx(), resp.id, resp.is_pointer_button_down_on()));
    let p = ui.painter();
    let (fill, fg) = if primary {
        (lerp_color(th().accent, th().accent_bright, ht * 0.6), th().on_accent)
    } else {
        (lerp_color(th().button, th().button_hover, ht), th().text)
    };
    p.rect_filled(br, R_MD, fill);
    if resp.has_focus() {
        focus_ring(p, br.expand(2.5), R_MD + 2.5);
    }
    let left = if width.is_some() { r.left() + 14.0 } else { r.left() + 16.0 };
    icons::draw(p, Rect::from_center_size(pos2(left + 8.0, r.center().y), Vec2::splat(16.0)), icon, fg);
    p.galley(pos2(left + 24.0, r.center().y - g.size().y * 0.5), g, fg);
    if let Some(k) = keys {
        keycaps(p, pos2(r.right() - 12.0, r.center().y), k, 1.0);
    }
    resp
}

fn paint_stack(p: &Painter, c: Pos2, t: f32, note: bool, live: f32) {
    let spread = 0.62 + 0.38 * t;
    let cols = [Color32::from_rgb(0x5B, 0x8D, 0xB8), Color32::from_rgb(0xD9, 0x7B, 0x5B), lerp_color(th().button, th().accent, live)];
    for (i, (dx, rot)) in [(-1.0_f32, -13.0_f32), (1.0, 12.0), (0.0, 0.0)].into_iter().enumerate() {
        let ctr = c + vec2(dx * 37.0 * spread, if dx == 0.0 { -5.0 * t } else { 4.0 + 3.0 * t });
        let rad = (rot * spread).to_radians();
        let size = if i == 2 { vec2(60.0, 60.0) } else { vec2(54.0, 54.0) };
        let turn = |v: Vec2| ctr + vec2(v.x * rad.cos() - v.y * rad.sin(), v.x * rad.sin() + v.y * rad.cos());
        let quad = |r: Rect| [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|q| turn(q.to_vec2())).to_vec();
        let card = Rect::from_center_size(Pos2::ZERO, size);
        if i == 2 {
            p.add(lift(Rect::from_center_size(ctr, size), R_MD, Lift::Float));
        }
        let paper = if th().light { Color32::WHITE } else { Color32::from_rgb(0xF1, 0xEF, 0xEA) };
        let rim = Stroke::new(7.0_f32, Color32::from_rgb(0xD5, 0xD1, 0xC9));
        p.add(egui::Shape::convex_polygon(quad(card), paper, rim));
        p.add(egui::Shape::convex_polygon(quad(card), paper, Stroke::new(5.0_f32, paper)));
        let pic = Rect::from_min_max(card.min + vec2(2.0, 2.0), card.max - vec2(2.0, 11.0));
        p.add(egui::Shape::convex_polygon(quad(pic), cols[i], Stroke::NONE));
        if i < 2 && !note {
            let (b, w, h) = (pic.bottom(), pic.width(), pic.height());
            let pt = |x: f32, y: f32| turn(vec2(pic.left() + x * w, b - y * h));
            p.add(egui::Shape::convex_polygon(vec![pt(0.0, 0.0), pt(0.38, 0.62), pt(0.8, 0.0)], veil(255, 160), Stroke::NONE));
            p.circle_filled(pt(0.76, 0.74), 4.0, veil(255, 220));
        } else if i < 2 {
            for k in 0..3 {
                let y = pic.top() + 11.0 + k as f32 * 9.0;
                let x1 = pic.right() - if k == 2 { 22.0 } else { 9.0 };
                p.line_segment([turn(vec2(pic.left() + 9.0, y)), turn(vec2(x1, y))], Stroke::new(2.5_f32, veil(255, 200)));
            }
        } else {
            let (o, arm) = (turn(pic.center().to_vec2()), 9.0 + 3.0 * t);
            let st = Stroke::new(3.0_f32, lerp_color(on_color(th().button), on_color(th().accent), live));
            p.line_segment([o - vec2(arm, 0.0), o + vec2(arm, 0.0)], st);
            p.line_segment([o - vec2(0.0, arm), o + vec2(0.0, arm)], st);
        }
    }
}

impl RefboardApp {
    pub(super) fn start_flow(&mut self) {
        if std::mem::replace(&mut self.flow.started, true) || self.state.settings.welcomed {
            return;
        }
        // opened with a file, so skip the hello screen
        if std::env::args_os().len() > 1 {
            return;
        }
        if has_content(&self.state) {
            self.state.settings.welcomed = true;
            return;
        }
        self.state.settings.pin_topbar = true;
        self.launch = None;
        self.open_welcome();
    }

    fn content_mark(&self) -> (usize, usize) {
        (self.state.boards.len(), self.active_board().items.len())
    }

    pub(super) fn open_welcome(&mut self) {
        self.popup = None;
        self.modal = Some(Modal::Welcome { seen: self.content_mark() });
    }

    pub(super) fn draw_welcome(&mut self, ctx: &egui::Context, seen: (usize, usize)) -> bool {
        let sr = ctx.screen_rect();
        let wide = sr.width() >= 700.0;
        let mut done = false;
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let width = if wide { 680.0 } else { 380.0 };
        let dismissed = self.overlay(ctx, "welcome", width, None, false, if wide { 28 } else { 18 }, |app, ui, _| {
            let since = app.overlay_age(ui.ctx());
            let still = motion::level() == motion::Level::Off;
            let build = if still { 1.0 } else { egui::emath::easing::cubic_out((since / 0.7).clamp(0.0, 1.0)) };
            if build < 1.0 {
                ui.ctx().request_repaint();
            }
            scroll_area(ui, "welcome", (sr.height() - if wide { 80.0 } else { 60.0 }).max(80.0), th().elevated, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let logo = if wide { 52.0 } else { 40.0 };
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), logo), Sense::hover());
                let p = ui.painter().clone();
                crate::brand::mark(&p, Rect::from_min_size(head.min, Vec2::splat(logo)), build);
                let tx = head.left() + logo + 14.0;
                crate::brand::wordmark(&p, pos2(tx, head.top() + logo * 0.32), if wide { 27.0 } else { 22.0 }, th().text);
                paint_text_truncated(&p, pos2(tx, head.bottom() - logo * 0.12), Align2::LEFT_CENTER, crate::brand::TAGLINE, if wide { ty::body() } else { ty::small() }, th().text_sec, head.right() - tx);
                ui.add_space(if wide { 26.0 } else { 16.0 });

                let ways = |app: &mut Self, ui: &mut egui::Ui| {
                    let w = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(say("Bring in what you have", ty::label(), th().text));
                    let c = app.viewport_center_world();
                    if big_btn(ui, Icon::Canvas, "Place images…", None, true, Some(w)).clicked() {
                        app.open_file_picker(c);
                    }
                    if big_btn(ui, Icon::Copy, "Paste", Some(PASTE), false, Some(w)).clicked() {
                        app.paste_clipboard(c);
                    }
                    if big_btn(ui, Icon::Folder, "Open a .refb board…", None, false, Some(w)).clicked() {
                        app.open_board_dialog();
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(w, if wide { 126.0 } else { 34.0 }), Sense::hover());
                    let t = ease(ui.ctx(), Id::new("welcome_drop"), hovering, T_STATE);
                    ui.painter().rect_filled(r, R_MD, th().accent.gamma_multiply(0.2 * t));
                    icons::draw_dashed_rect(ui.painter(), r, 5.0, 4.0, Stroke::new(1.0_f32, lerp_color(th().ink(STRONG), th().accent_bright, t)));
                    let hint = if hovering { "Let go to add them" } else { "or drop files anywhere here" };
                    let mut c = r.center();
                    if wide {
                        paint_stack(ui.painter(), c - vec2(0.0, 14.0), spring(ui.ctx(), Id::new("welcome_fan"), hovering as u8 as f32), false, t);
                        c.y = r.bottom() - 17.0;
                    }
                    ui.painter().text(c, Align2::CENTER_CENTER, hint, ty::small(), lerp_color(th().text_sec, th().text, t));
                };
                let picks = |app: &mut Self, ui: &mut egui::Ui, done: &mut bool| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(say("Or start from a layout", ty::label(), th().text));
                    if let Some(i) = layout_picker(ui, 2, None, true) {
                        app.start_layout(i);
                        *done = true;
                    }
                };
                if wide {
                    ui.horizontal_top(|ui| {
                        let total = ui.available_width();
                        ui.allocate_ui_with_layout(vec2(250.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| ways(app, ui));
                        ui.add_space(30.0);
                        ui.allocate_ui_with_layout(vec2(total - 280.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| picks(app, ui, &mut done));
                    });
                } else {
                    ways(app, ui);
                    ui.add_space(14.0);
                    picks(app, ui, &mut done);
                }
                ui.add_space(if wide { 22.0 } else { 14.0 });
                let (foot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                let skip = Rect::from_min_max(pos2(foot.right() - btn_width(ui, "Start empty"), foot.top()), foot.max);
                let mut b = ui.new_child(egui::UiBuilder::new().max_rect(skip));
                done |= text_btn(&mut b, "Start empty").on_hover_text("Close this and use a blank board (Esc)").clicked();
                let kw = keycaps_width(ui.painter(), FIND);
                let room = skip.left() - foot.left() - kw - 18.0;
                keycaps(ui.painter(), pos2(foot.left() + kw, foot.center().y), FIND, 1.0);
                paint_text_truncated(ui.painter(), pos2(foot.left() + kw + 8.0, foot.center().y), Align2::LEFT_CENTER, if wide { "finds everything, this screen included" } else { "finds everything" }, ty::small(), th().text_sec, room);
            });
        });
        if dismissed || done || self.content_mark() != seen || self.import_active {
            self.state.settings.welcomed = true;
            self.schedule_save();
            return false;
        }
        true
    }

    pub(super) fn start_layout(&mut self, which: usize) {
        if !self.active_board().items.is_empty() {
            self.create_board(LAYOUTS[which].name.into(), 0, Some(which));
            return;
        }
        let light = is_light_bg(&self.active_board().background);
        let items = layout_items(which, light, &self.ctx.clone());
        self.push_undo();
        let ids: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
        self.active_board_mut().items = items;
        self.open_view(Workspace::Moodboard);
        self.selected.clear();
        self.fit_all();
        self.show_arrival(&ids);
        self.schedule_save();
        self.toast_undo_step(format!("{} layout added", LAYOUTS[which].name));
    }

    pub(super) fn draw_empty_state(&mut self, ctx: &egui::Context) {
        let mood = self.workspace == Workspace::Moodboard;
        let white = self.workspace == Workspace::Whiteboard;
        let placing = !matches!(self.tool, Tool::Select | Tool::Pan | Tool::Zoom);
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let busy = matches!(self.modal, Some(Modal::Welcome { .. })) || self.import_active;
        let show = !placing && !busy && !hovering && !self.stage.leaving();
        let t = ease(ctx, Id::new("empty_state_in"), show, T_STATE);
        let tone = Tone::of(&self.active_board().background);
        let area = self.open_canvas();
        let (fg, sub) = (if tone.light() { Color32::from_gray(38) } else { ON_DARK }, tone.quiet());
        if placing && !busy && !matches!(self.interaction, Some(Interaction::Ink { .. })) {
            let what = match self.tool {
                Tool::Sticky => "Click to place a note",
                Tool::Text | Tool::Heading => "Click and type, or drag for a fixed width",
                Tool::Swatch => "Click to place a swatch",
                Tool::Brush => "Drag to draw. Hold Shift for a straight line.",
                Tool::Highlighter => "Drag to highlight",
                Tool::Eraser => "Nothing to erase yet",
                _ => "Drag to draw",
            };
            let p = ctx.layer_painter(LayerId::new(Order::Background, Id::new("canvas_layer")));
            p.text(area.center(), Align2::CENTER_CENTER, what, ty::body(), sub);
        }
        if t <= 0.01 {
            return;
        }
        let narrow = area.width() < 460.0;
        let w = (area.width() - 24.0).min(if mood { 560.0 } else { 440.0 });
        let short = area.height() < 380.0;
        let h_id = Id::new("empty_state_h");
        let last = ctx.data(|d| d.get_temp::<f32>(h_id)).unwrap_or(300.0);
        let top = (area.center().y - last * 0.5).max(area.top() + 6.0);
        let resp = egui::Area::new(Id::new("empty_state"))
            .order(Order::Middle)
            .fixed_pos(pos2(area.center().x - w * 0.5, top + (1.0 - t) * 10.0))
            .constrain(false)
            .interactable(show)
            .show(ctx, |ui| {
                ui.set_opacity(t);
                ui.set_width(w);
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                ui.vertical_centered(|ui| {
                    if !short && !white {
                        let (r, pic) = ui.allocate_exact_size(vec2(190.0, 92.0), Sense::hover());
                        let fan = spring(ui.ctx(), Id::new("empty_fan"), pic.hovered() as u8 as f32);
                        paint_stack(ui.painter(), r.center(), fan, mood, 1.0);
                        ui.add_space(14.0);
                    }
                    let (title, about) = if mood {
                        ("Start your moodboard", "Fill in a layout, or drop images and add notes.")
                    } else if white {
                        ("Nothing drawn yet", "Draw here, or drop an image and draw on it.")
                    } else {
                        (
                            "Drop your references here",
                            crate::win32::on_mac(
                                "Images from a folder or your browser, or a .refb board.",
                                "Image files or a .refb board. From a browser, copy and paste.",
                            ),
                        )
                    };
                    ui.label(say(title, ty::title(), fg));
                    ui.add_space(5.0);
                    ui.label(say(about, ty::body(), sub));
                    ui.add_space(18.0);
                });
                let c = self.viewport_center_world();
                if mood && !short {
                    if let Some(i) = layout_picker(ui, if narrow { 2 } else { 4 }, None, false) {
                        self.start_layout(i);
                    }
                    ui.add_space(10.0);
                }
                let row_id = Id::new(("empty_row", mood, white, narrow));
                let row_w = ui.ctx().data(|d| d.get_temp::<f32>(row_id)).unwrap_or(w);
                ui.horizontal(|ui| {
                    ui.add_space(((w - row_w) * 0.5).max(0.0));
                    let x0 = ui.cursor().left();
                    if white && big_btn(ui, Icon::Brush, "Draw", (!narrow).then_some("B"), true, None).clicked() {
                        self.use_tool(Tool::Brush);
                    }
                    if big_btn(ui, Icon::Canvas, "Place images…", None, !mood && !white, None).clicked() {
                        self.open_file_picker(c);
                    }
                    let k = (!narrow).then_some(PASTE);
                    if !(white && narrow) && big_btn(ui, Icon::Copy, "Paste", k, false, None).clicked() {
                        self.paste_clipboard(c);
                    }
                    if !narrow && !mood && !white && big_btn(ui, Icon::Link, "From the web…", None, false, None).clicked() {
                        self.run_actions(&ui.ctx().clone(), ["add_image_url"]);
                    }
                    if !narrow && mood && big_btn(ui, Icon::Sticky, "Note", Some("N"), false, None).clicked() {
                        self.tool = Tool::Sticky;
                    }
                    let used = ui.min_rect().right() - x0;
                    if (used - row_w).abs() > 0.5 {
                        ui.ctx().data_mut(|d| d.insert_temp(row_id, used));
                        ui.ctx().request_repaint();
                    }
                });
                ui.add_space(20.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
                let hints: &[(&str, &str)] =
                    if narrow { &[(FIND, "find anything")] } else { &[(FIND, "find anything"), ("?", "shortcuts"), (BOARDS, "all boards")] };
                paint_hints(ui.painter(), r.center(), hints, sub);
            });
        let h = resp.response.rect.height();
        if (h - last).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(h_id, h));
            ctx.request_repaint();
        }
        if show && resp.response.secondary_clicked() {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                self.popup_opened_at = Instant::now();
                self.popup = Some(Popup::ContextMenu { pos, item_id: None, world_pt: self.screen_to_world(pos) });
            }
        }
    }

    pub(super) fn draw_drop_target(&self, ctx: &egui::Context) {
        let (n, boards) = ctx.input(|i| {
            let f = &i.raw.hovered_files;
            (f.len(), f.iter().filter(|f| f.path.as_ref().is_some_and(|p| refb::is_refb(p))).count())
        });
        let t = ease(ctx, Id::new("drop_target"), n > 0, T_STATE);
        if t <= 0.01 || matches!(self.modal, Some(Modal::Welcome { .. })) {
            return;
        }
        let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("drop_target")));
        let r = self.canvas_rect.shrink(16.0 - 6.0 * t);
        p.rect_filled(self.canvas_rect, 0.0, Color32::from_black_alpha((90.0 * t) as u8));
        p.rect_filled(r, R_LG, th().accent.gamma_multiply(0.14 * t));
        p.rect_stroke(r, R_LG, Stroke::new(2.0_f32, th().accent_bright.gamma_multiply(t)), StrokeKind::Inside);
        let title = match (n, boards) {
            (0, _) => "Adding…".to_string(),
            (n, b) if b == n => format!("Drop to open {}", count(n, "board")),
            (n, 0) => format!("Drop to add {}", count(n, "image")),
            _ => "Drop to add images and open boards".into(),
        };
        let sub = if boards == n && n > 0 { "Opens as a new board" } else { "They land where you let go" };
        let g = p.layout_no_wrap(title, ty::title(), th().text);
        let s = p.layout_no_wrap(sub.into(), ty::body(), th().text_sec);
        let card = Rect::from_center_size(r.center() + vec2(0.0, (1.0 - t) * 12.0), vec2(g.size().x.max(s.size().x).max(170.0) + 48.0, 176.0));
        let mut p = p.clone();
        p.set_opacity(t);
        paint_card(&p, card, R_LG, th().elevated);
        paint_stack(&p, pos2(card.center().x, card.top() + 62.0), spring(ctx, Id::new("drop_fan"), (n > 0) as u8 as f32), false, 1.0);
        p.galley(pos2(card.center().x - g.size().x * 0.5, card.bottom() - 58.0), g, th().text);
        p.galley(pos2(card.center().x - s.size().x * 0.5, card.bottom() - 32.0), s, th().text_sec);
    }

    pub(super) fn toast_undo_step(&mut self, msg: impl Into<String>) {
        let u = ToastUndo::Step(self.undo_stack.len());
        self.toast_with(msg, u);
    }

    pub(super) fn toast_with(&mut self, msg: impl Into<String>, u: ToastUndo) {
        self.show_toast(msg, false);
        if let Some(t) = &mut self.toast {
            t.3 = Instant::now() + UNDO_TIME;
        }
        self.flow.toast_undo = Some(u);
    }

    /// The button on the message, when it has one.
    pub(super) fn toast_action(&self) -> Option<&'static str> {
        match &self.flow.toast_undo {
            Some(ToastUndo::Step(n)) => (self.undo_stack.len() == *n).then_some("Undo"),
            Some(ToastUndo::Board(..)) => Some("Undo"),
            Some(ToastUndo::Folder) => Some("Open folder"),
            None => None,
        }
    }

    pub(super) fn use_toast_undo(&mut self) {
        match self.flow.toast_undo.take() {
            Some(ToastUndo::Step(_)) => {
                self.undo();
                self.show_toast("Undone", false);
            }
            Some(ToastUndo::Board(at, b)) => {
                let (id, name) = (b.id.clone(), b.name.clone());
                let at = at.min(self.state.boards.len());
                self.state.boards.insert(at, *b);
                self.switch_board(id);
                self.schedule_save();
                self.show_toast(format!("{name} is back"), false);
            }
            Some(ToastUndo::Folder) => {
                let _ = open::that(storage::data_root());
                self.toast = None;
            }
            None => {}
        }
    }

    pub(super) fn delete_with_undo(&mut self) {
        let n = self.delete_selected();
        if n > 0 {
            self.toast_undo_step(format!("Deleted {}", count(n, "item")));
        }
    }
}

fn has_content(s: &AppState) -> bool {
    let fresh = crate::model::default_state();
    let plain = |i: &BoardItem| BoardItem { id: String::new(), ..i.clone() };
    !s.assets.is_empty()
        || s.boards.iter().filter(|b| !b.items.is_empty()).any(|b| {
            !fresh.boards.iter().any(|f| f.items.len() == b.items.len() && f.items.iter().zip(&b.items).all(|(x, y)| plain(x) == plain(y)))
        })
}

fn paint_hints(p: &Painter, c: Pos2, hints: &[(&str, &str)], col: Color32) {
    const BETWEEN: f32 = 20.0;
    let parts: Vec<_> = hints
        .iter()
        .map(|(k, s)| (keycaps_width(p, k), *k, p.layout_no_wrap((*s).into(), ty::small(), col)))
        .collect();
    let total: f32 = parts.iter().map(|(kw, _, g)| kw + 6.0 + g.size().x + BETWEEN).sum::<f32>() - BETWEEN;
    let mut x = c.x - total * 0.5;
    for (kw, k, g) in parts {
        keycaps(p, pos2(x + kw, c.y), k, 1.0);
        x += kw + 6.0;
        let gw = g.size().x;
        p.galley(pos2(x, c.y - g.size().y * 0.5), g, col);
        x += gw + BETWEEN;
    }
}
