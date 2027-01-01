use super::*;
use crate::arrange::Layout;
use eframe::egui::{Event, Modifiers, PointerButton, RawInput};

#[test]
fn mac_toolbar_leaves_room_for_native_controls() {
    let config = crate::window_viewport(true);
    assert_eq!(config.decorations, Some(true));
    assert_eq!(config.fullsize_content_view, Some(true));
    assert_eq!(config.titlebar_buttons_shown, Some(true));
    assert_eq!(config.title_shown, Some(false));
    assert_eq!(crate::window_viewport(false).decorations, Some(false));
    let ctx = egui::Context::default();
    let mut app = RefboardApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.active_board_mut().name = "Long board name ".repeat(32);
    for width in [320., 360., 479., 480., 519., 520., 759., 760., 859., 860., 960., 999., 1000., 1200., 1279., 1280., 1600.] {
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 500.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.draw_topbar(ctx, 1., true));
        }
        for id in ["win_close", "win_min", "win_max"] {
            assert!(ctx.read_response(Id::new(id)).is_none());
        }
        let rect = |id| ctx.read_response(Id::new(id)).unwrap().rect;
        let board = rect("board_sel_btn");
        let arrange = rect("top_arrange");
        let add = rect("top_add");
        assert!(arrange.right() <= add.left() && add.right() <= width);
        assert!(rect("tab_ref").right() < arrange.left());
        assert!(board.left() >= 80. && board.right() <= rect("tab_ref").left(), "{width}: {board:?}");
        if width >= 520. {
            let home = rect("top_home");
            assert!(home.left() >= 80. && home.right() <= board.left());
        }
    }
}

const SCREEN: Vec2 = vec2(1200.0, 800.0);

pub(super) struct Rig {
    pub(super) ctx: egui::Context,
    pub(super) app: RefboardApp,
    time: f64,
    pub(super) mods: Modifiers,
    screen: Vec2,
    ppp: f32,
    sleep: Duration,
}

impl Rig {
    pub(super) fn new() -> Self {
        let ctx = egui::Context::default();
        let mut app = RefboardApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        app.state = crate::model::default_state();
        app.state.settings.auto_save = false;
        app.vp = Viewport::default();
        app.launch_peek_until = Instant::now();
        let mut r = Self { ctx, app, time: 0.0, mods: Modifiers::NONE, screen: SCREEN, ppp: 1.0, sleep: Duration::ZERO };
        r.frame(vec![]);
        r
    }

    pub(super) fn frame(&mut self, events: Vec<Event>) {
        self.frame_after(0.4, events);
    }

    pub(super) fn frame_after(&mut self, secs: f64, events: Vec<Event>) {
        self.time += secs;
        let out = self.raw(events);
        self.sleep = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        self.ctx.tessellate(out.shapes, self.ppp);
    }

    pub(super) fn raw(&mut self, events: Vec<Event>) -> egui::FullOutput {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)),
            time: Some(self.time),
            max_texture_side: Some(16384),
            modifiers: self.mods,
            events,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.ppp);
        let app = &mut self.app;
        self.ctx.run(input, |ctx| app.ui(ctx))
    }

    pub(super) fn sleep(&self) -> Duration {
        self.sleep
    }

    pub(super) fn key(&mut self, key: Key, mods: Modifiers) {
        self.mods = mods;
        let ev = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: mods };
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
        self.mods = Modifiers::NONE;
    }

    pub(super) fn hover(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![]);
    }

    pub(super) fn button(&mut self, p: Pos2, button: PointerButton, pressed: bool) {
        let modifiers = self.mods;
        self.frame(vec![Event::PointerButton { pos: p, button, pressed, modifiers }]);
    }

    pub(super) fn drag(&mut self, a: Pos2, b: Pos2) {
        self.hover(a);
        self.button(a, PointerButton::Primary, true);
        self.frame(vec![Event::PointerMoved(a.lerp(b, 0.5))]);
        self.frame(vec![Event::PointerMoved(b)]);
        self.button(b, PointerButton::Primary, false);
        self.frame(vec![]);
    }

    pub(super) fn click(&mut self, p: Pos2) {
        self.hover(p);
        self.button(p, PointerButton::Primary, true);
        self.button(p, PointerButton::Primary, false);
        self.frame(vec![]);
    }

    pub(super) fn wait(&mut self, what: &str, done: impl Fn(&RefboardApp) -> bool) {
        for _ in 0..1500 {
            self.frame(vec![]);
            if done(&self.app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        panic!("timed out waiting for {what}");
    }

    pub(super) fn asset(&mut self, w: u32, h: u32) -> String {
        let (_, assets, _) = storage::ensure_dirs();
        let id = uid("ast");
        image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, (x / 256 * 16 + y / 256) as u8]))
            .save(assets.join(format!("{id}.png")))
            .unwrap();
        self.app.state.assets.push(
            serde_json::from_value(serde_json::json!({
                "id": id, "name": "t", "fileName": format!("{id}.png"), "width": w, "height": h
            }))
            .unwrap(),
        );
        id
    }

    pub(super) fn image(&mut self, asset: &str, x: f32, y: f32, w: f32, h: f32) -> String {
        let mut it = BoardItem::new("image", x, y, w, h);
        it.asset_id = Some(asset.into());
        it.z = self.app.next_z();
        let id = it.id.clone();
        self.app.active_board_mut().items.push(it);
        id
    }

    pub(super) fn item(&self, id: &str) -> BoardItem {
        self.app.active_board().items.iter().find(|i| i.id == id).unwrap().clone()
    }

    pub(super) fn at(&self, x: f32, y: f32) -> Pos2 {
        self.app.world_to_screen(pos2(x, y))
    }
}

#[test]
fn deleting_150_images_releases_all_thumbnail_handles_and_keeps_undo() {
    let mut r = Rig::new();
    r.app.active_board_mut().items.clear();
    for n in 0..150 {
        let id = uid("test");
        r.app.state.assets.push(serde_json::from_value(serde_json::json!({"id":id,"name":"test","width":256,"height":256})).unwrap());
        let item = r.image(&id, n as f32 * 50., 0., 100., 100.);
        r.app.selected.push(item);
        r.app.store_texture(&r.ctx, &id, 256, egui::ColorImage::new([256, 256], Color32::WHITE));
    }
    assert_eq!(r.app.textures.len(), 150);
    assert_eq!(r.app.delete_selected(), 150);
    for _ in 0..5 {
        r.frame(vec![]);
    }
    assert!(r.app.textures.is_empty());
    r.app.undo();
    assert_eq!(r.app.active_board().items.len(), 150);
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

#[test]
fn crop_by_dragging_margins_then_undo_and_reset() {
    let mut r = Rig::new();
    let a = r.asset(400, 300);
    let id = r.image(&a, -200.0, -150.0, 400.0, 300.0);
    r.app.selected = vec![id.clone()];
    r.key(Key::C, Modifiers::NONE);
    assert!(r.app.crop.is_some());

    let (from, to) = (r.at(-200.0, 60.0), r.at(-100.0, 60.0));
    r.drag(from, to);
    let (from, to) = (r.at(200.0, 150.0), r.at(120.0, 90.0));
    r.drag(from, to);
    assert!(r.item(&id).crop.is_none(), "nothing is committed until applied");
    r.key(Key::Enter, Modifiers::NONE);

    let it = r.item(&id);
    let c = it.crop.unwrap();
    assert!((c[0] - 0.25).abs() < 0.01 && c[1] == 0.0 && (c[2] - 0.8).abs() < 0.01 && (c[3] - 0.8).abs() < 0.01, "{c:?}");
    assert!(close(it.x, -100.0) && close(it.y, -150.0) && close(it.w, 220.0) && close(it.h, 240.0));

    r.app.undo();
    assert!(r.item(&id).crop.is_none() && close(r.item(&id).w, 400.0));
    r.app.redo();
    r.app.reset_crop(&id);
    let it = r.item(&id);
    assert!(it.crop.is_none() && close(it.x, -200.0) && close(it.w, 400.0) && close(it.h, 300.0));
}

#[test]
fn crop_cancel_and_click_away() {
    let mut r = Rig::new();
    let a = r.asset(400, 300);
    let id = r.image(&a, -200.0, -150.0, 400.0, 300.0);
    r.app.selected = vec![id.clone()];
    for (apply, expect) in [(false, false), (true, true)] {
        r.key(Key::C, Modifiers::NONE);
        let (from, to) = (r.at(200.0, 60.0), r.at(100.0, 60.0));
        r.drag(from, to);
        if apply {
            let away = r.at(0.0, 300.0);
            r.click(away);
        } else {
            r.key(Key::Escape, Modifiers::NONE);
        }
        assert!(r.app.crop.is_none());
        assert_eq!(r.item(&id).crop.is_some(), expect);
        assert_eq!(r.app.selected, vec![id.clone()]);
    }
    r.key(Key::C, Modifiers::NONE);
    r.app.delete_selected();
    r.frame(vec![]);
    assert!(r.app.crop.is_none());
}

#[test]
fn flip_and_grayscale_shortcuts_do_not_trigger_tools() {
    let mut r = Rig::new();
    let a = r.asset(40, 30);
    let id = r.image(&a, -200.0, -150.0, 400.0, 300.0);
    r.app.workspace = Workspace::Moodboard;
    r.app.active_board_mut().items[0].rotation = 30.0;
    r.app.selected = vec![id.clone()];
    r.key(Key::H, Modifiers::SHIFT);
    let it = r.item(&id);
    assert!(it.flip_h && !it.flip_v && close(it.rotation, -30.0));
    r.key(Key::V, Modifiers::SHIFT);
    assert!(r.item(&id).flip_v && close(r.item(&id).rotation, 30.0));
    r.key(Key::U, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(r.item(&id).grayscale && !r.app.active_board().grayscale);
    assert!(r.app.tool == Tool::Select);
    r.key(Key::G, Modifiers::SHIFT);
    assert!(r.app.active_board().grayscale);
    r.key(Key::H, Modifiers::NONE);
    assert!(r.app.tool == Tool::Pan, "plain H still picks the hand tool");
}

#[test]
fn eyedropper_reads_exact_original_pixels() {
    let mut r = Rig::new();
    let a = r.asset(1000, 750);
    let id = r.image(&a, -200.0, -150.0, 400.0, 300.0);
    r.key(Key::I, Modifiers::NONE);
    let p = r.at(-99.9, -49.9);
    r.hover(p);
    r.wait("pixels", |a| a.sampled(0, 0).is_some());
    let px = |x: u32, y: u32| Color32::from_rgb((x % 256) as u8, (y % 256) as u8, (x / 256 * 16 + y / 256) as u8);
    assert_eq!(r.app.sampled(0, 0), Some(px(250, 250)));
    assert_eq!(r.app.sampled(1, -1), Some(px(251, 249)));

    {
        let it = r.app.active_board_mut().items.iter_mut().find(|i| i.id == id).unwrap();
        it.flip_h = true;
        it.crop = Some([0.0, 0.0, 0.5, 1.0]);
    }
    r.hover(p + vec2(0.01, 0.0));
    assert_eq!(r.app.sampled(0, 0), Some(px(374, 250)));
    assert_eq!(r.app.sampled(1, 0), Some(px(373, 250)));

    r.mods = Modifiers::SHIFT;
    r.click(p);
    r.click(p);
    r.mods = Modifiers::NONE;
    let sw: Vec<BoardItem> = r.app.active_board().items.iter().filter(|i| i.r#type == "swatch").cloned().collect();
    assert_eq!(sw.len(), 2);
    assert_eq!(sw[0].hex.as_deref(), Some(color_to_hex(px(374, 250)).as_str()));
    assert!(sw[1].y >= sw[0].y + sw[0].h, "swatches stack instead of overlapping");

    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.eyedropper.is_none());
}

#[test]
fn pack_shortcut_arranges_without_overlap_and_leaves_locked_items() {
    let mut r = Rig::new();
    let a = r.asset(40, 30);
    for i in 0..25 {
        let s = 60.0 + (i * 37 % 200) as f32;
        let id = r.image(&a, (i * 13 % 90) as f32, (i * 29 % 70) as f32, s, s * 0.7);
        if i % 5 == 0 {
            r.app.active_board_mut().items.iter_mut().find(|x| x.id == id).unwrap().rotation = 35.0;
        }
    }
    let locked = r.image(&a, 0.0, 0.0, 100.0, 100.0);
    r.app.active_board_mut().items.last_mut().unwrap().locked = true;
    let before = r.app.active_board().items.clone();

    for layout in [None, Some(Layout::Grid), Some(Layout::Rows), Some(Layout::Columns)] {
        match layout {
            None => r.key(Key::P, Modifiers::COMMAND | Modifiers::CTRL),
            Some(l) => r.app.arrange_items(l),
        }
        assert_eq!((r.item(&locked).x, r.item(&locked).y), (0.0, 0.0));
        let boxes: Vec<Rect> = r
            .app
            .active_board()
            .items
            .iter()
            .map(|i| {
                let c = rotated_rect_corners(Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h)), i.rotation.to_radians());
                Rect::from_points(&c).shrink(0.5)
            })
            .collect();
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                assert!(!boxes[i].intersects(boxes[j]), "{i} overlaps {j}");
            }
        }
        r.app.undo();
        for (x, y) in r.app.active_board().items.iter().zip(&before) {
            assert_eq!((x.x, x.y, x.w, x.h), (y.x, y.y, y.w, y.h));
        }
    }
}

#[test]
fn arranging_inside_a_section_stays_inside_it() {
    let mut r = Rig::new();
    let a = r.asset(40, 30);
    let mut sec = BoardItem::new("section", 0.0, 0.0, 300.0, 200.0);
    sec.title = Some("S".into());
    let sid = sec.id.clone();
    r.app.active_board_mut().items.push(sec);
    let ids: Vec<String> = (0..6).map(|i| r.image(&a, 10.0 + i as f32 * 20.0, 10.0, 160.0, 120.0)).collect();
    r.app.selected = ids.clone();
    r.app.arrange_items(Layout::Pack);
    let s = r.item(&sid);
    let sr = Rect::from_min_size(pos2(s.x, s.y), vec2(s.w, s.h));
    for id in ids {
        let i = r.item(&id);
        assert!(sr.contains_rect(Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h))));
    }
}

#[test]
fn textures_follow_zoom_and_off_screen_ones_are_freed() {
    let mut r = Rig::new();
    let a0 = r.asset(1600, 1200);
    let (_, _, thumbs) = storage::ensure_dirs();
    image::RgbImage::new(512, 384).save(thumbs.join(format!("{a0}.jpg"))).unwrap();
    r.app.state.assets[0].thumb_name = Some(format!("{a0}.jpg"));
    let base = r.app.state.assets[0].clone();
    for i in 0..300 {
        let mut a = base.clone();
        a.id = format!("{a0}_{i}");
        r.app.state.assets.push(a);
        r.image(&format!("{a0}_{i}"), (i % 20) as f32 * 320.0, (i / 20) as f32 * 240.0, 300.0, 225.0);
    }
    r.app.vp = Viewport { x: 10.0, y: 10.0, zoom: 0.18 };
    r.wait("all proxies", |a| a.textures.len() == 300);
    assert!(r.app.textures.values().all(|s| s.tier == 128 && s.tex.size()[0] <= 128));
    let mb = |a: &RefboardApp| a.textures.values().map(|s| crate::tiers::bytes(s.tex.size())).sum::<usize>() >> 20;
    assert!(mb(&r.app) < 24, "{} MB", mb(&r.app));

    let first = format!("{a0}_0");
    r.app.vp = Viewport { x: 0.0, y: 0.0, zoom: 4.0 };
    r.wait("sharp texture", |a| a.textures.get(&first).is_some_and(|s| s.tier == 2048));
    assert!(r.app.loading_tex.len() <= 6);
    let off: usize = r
        .app
        .textures
        .values()
        .filter(|s| s.last_seen.elapsed() > Duration::from_millis(50))
        .map(|s| crate::tiers::bytes(s.tex.size()))
        .sum();
    assert!(off <= crate::tiers::TEXTURE_BUDGET);

    r.app.vp = Viewport { x: -90000.0, y: 0.0, zoom: 4.0 };
    r.frame(vec![]);
    std::thread::sleep(Duration::from_millis(1700));
    r.frame(vec![]);
    assert!(!r.app.textures.contains_key(&first));
}

#[test]
fn missing_files_do_not_retry_forever() {
    let mut r = Rig::new();
    let a = r.asset(20, 20);
    r.app.state.assets[0].file_name = Some("nope.png".into());
    r.image(&a, 0.0, 0.0, 100.0, 100.0);
    r.wait("failure", |x| x.failed_tex.contains_key(&a));
    for _ in 0..5 {
        r.frame(vec![]);
    }
    assert!(r.app.loading_tex.is_empty());
}

#[test]
fn board_file_round_trip_through_the_app() {
    let mut r = Rig::new();
    let a = r.asset(64, 48);
    let id = r.image(&a, 5.0, 6.0, 200.0, 150.0);
    r.app.active_board_mut().items[0].flip_h = true;
    r.app.active_board_mut().name = "Trip".into();
    let boards = r.app.state.boards.len();
    let path = storage::data_root().join("trip.refb");
    r.app.export_board_to(path.clone());
    r.wait("export", |_| path.exists());
    r.app.open_board_files(vec![path.clone(), "ignored.txt".into()]);
    assert!(r.app.flow.started);
    r.wait("open", |a| a.state.boards.len() == boards + 1);
    let b = r.app.active_board();
    assert_eq!(b.name, "Trip");
    assert_ne!(b.items[0].id, id);
    assert!(b.items[0].flip_h);
    let new_asset = b.items[0].asset_id.clone().unwrap();
    assert_ne!(new_asset, a);
    r.wait("texture of opened board", |x| x.textures.contains_key(&new_asset));
}

#[test]
fn ctrl_v_is_detected_with_text_and_with_image_only_clipboards() {
    let mut r = Rig::new();
    let mut feed = |mods: Modifiers, events: Vec<Event>| {
        r.time += 0.05;
        let input = RawInput { time: Some(r.time), modifiers: mods, events, ..Default::default() };
        let mut hit = false;
        let app = &mut r.app;
        let _ = r.ctx.run(input, |ctx| hit |= app.ctrl_v_pressed(ctx));
        hit
    };
    let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
    let v = |pressed, modifiers| Event::Key { key: Key::V, physical_key: None, pressed, repeat: false, modifiers };
    assert!(feed(ctrl, vec![Event::Paste("hi".into())]));
    assert!(!feed(ctrl, vec![v(false, ctrl)]));
    assert!(!feed(ctrl, vec![]));
    assert!(feed(Modifiers::NONE, vec![v(false, Modifiers::NONE)]));
    std::thread::sleep(Duration::from_millis(720));
    assert!(!feed(Modifiers::NONE, vec![v(true, Modifiers::NONE)]));
    assert!(!feed(Modifiers::NONE, vec![v(false, Modifiers::NONE)]));
}

#[test]
fn every_panel_and_menu_draws_at_every_window_size() {
    for screen in [vec2(320.0, 240.0), vec2(700.0, 420.0), SCREEN] {
        let mut r = Rig::new();
        r.screen = screen;
        let a = r.asset(64, 48);
        let one = r.image(&a, -60.0, -40.0, 120.0, 90.0);
        r.image(&a, 90.0, -40.0, 120.0, 90.0);
        r.app.inspector_open = true;
        r.app.state.settings.pin_topbar = true;
        r.app.state.boards[0].items[0].crop = Some([0.1, 0.1, 0.9, 0.9]);
        for sel in 0..3 {
            r.app.selected = r.app.active_board().items.iter().take(sel).map(|i| i.id.clone()).collect();
            let hit = (sel > 0).then(|| one.clone());
            r.app.popup = Some(Popup::Context { pos: pos2(100.0, 100.0), item_id: hit, world_pt: Pos2::ZERO });
            r.hover(pos2(screen.x * 0.4, screen.y * 0.6));
            r.app.popup = Some(Popup::Board);
            r.frame(vec![]);
            r.app.popup = Some(Popup::Add);
            r.frame(vec![]);
            r.app.popup = None;
        }
        r.app.selected = vec![one.clone()];
        r.app.start_crop(&one);
        r.frame(vec![]);
        r.app.crop = None;
        r.app.toggle_board_gray();
        r.app.toggle_eyedropper();
        r.hover(pos2(screen.x * 0.4, screen.y * 0.5));
        r.app.stop_eyedropper();
        r.app.lightbox = Some(Lightbox { item_id: one, compare: true });
        r.frame(vec![]);
    }
}

#[test]
fn boards_saved_by_older_versions_still_load() {
    let old = r##"{"version":1,"activeBoardId":"b","settings":{"gridMode":"dots"},"boards":[{"id":"b","name":"Old","items":[{"id":"i","type":"image","x":1,"y":2,"w":3,"h":4,"assetId":"a","fit":"cover"}]}]}"##;
    let s: AppState = serde_json::from_str(old).unwrap();
    let it = &s.boards[0].items[0];
    assert!(it.crop.is_none() && !it.flip_h && !it.grayscale && !s.boards[0].grayscale);
    assert_eq!(s.settings.arrange_gap, 12.0);
    assert_eq!(s.settings.theme, "studio");
    assert_eq!(crate::model::default_state().settings.theme, "refboard");
}

#[test]
fn boards_from_before_take_the_background_of_the_theme_once() {
    let old = r##"{"version":1,"activeBoardId":"a","settings":{},"boards":[{"id":"a","name":"A"},{"id":"b","name":"B","background":"bg-charcoal"},{"id":"c","name":"C","background":"bg-slate"},{"id":"d","name":"D","preset":"brand-identity","background":"bg-graphite"},{"id":"e","name":"E","background":"bg-graphite"}]}"##;
    let mut s: AppState = serde_json::from_str(old).unwrap();
    s.follow_theme();
    let now = |s: &AppState| s.boards.iter().map(|b| b.background.clone()).collect::<Vec<_>>();
    assert_eq!(now(&s), [BG_THEME, BG_THEME, "bg-slate", BG_THEME, "bg-graphite"]);
    s.boards[0].background = "bg-charcoal".into();
    s.follow_theme();
    assert_eq!(s.boards[0].background, "bg-charcoal", "a choice made later stays");
}

#[test]
fn settings_accept_a_swipe_across_motion_options() {
    let mut r = Rig::new();
    r.app.state.settings.motion = "full".into();
    r.app.modal = Some(Modal::Settings);
    for _ in 0..5 { r.frame(vec![]); }
    let option = |i: usize| r.ctx.read_response(Id::new("set_motion").with(i)).unwrap().rect.center();
    let (full, off) = (option(0), option(2));
    r.drag(full, off);
    assert_eq!(r.app.state.settings.motion, "off");
    r.drag(off, full);
    assert_eq!(r.app.state.settings.motion, "full");
}

#[test]
fn whiteboard_tab_and_background_override_work_together() {
    let mut r = Rig::new();
    r.app.state.settings.pin_topbar = true;
    for _ in 0..4 { r.frame(vec![]); }
    let tab = |name| r.ctx.read_response(Id::new(name)).unwrap().rect.center();
    let (first, last) = (tab("tab_ref"), tab("tab_white"));
    r.drag(first, last);
    assert!(r.app.workspace == Workspace::Whiteboard && r.app.tool == Tool::Brush);
    r.app.new_whiteboard();
    let white = r.app.active_board().background.clone();
    assert_ne!(white, BG_THEME);
    r.app.match_board_theme();
    assert_eq!(r.app.active_board().background, BG_THEME);
    r.app.run_actions(&r.ctx, ["undo"]);
    assert_eq!(r.app.active_board().background, white);
}

#[test]
fn the_board_and_its_inks_follow_the_theme() {
    let mut r = Rig::new();
    let a = r.asset(64, 48);
    let img = r.image(&a, 0.0, 0.0, 200.0, 200.0);
    let text = |id: &str, x: f32, color: &str| {
        let mut i = BoardItem::new("text", x, 50.0, 80.0, 20.0);
        (i.id, i.text, i.color, i.z) = (id.into(), Some("Hello".into()), Some(color.into()), 9);
        i
    };
    r.app.active_board_mut().items.extend([
        text("on_board", 600.0, "#ECECEF"),
        text("on_image", 40.0, "#ECECEF"),
        text("own", 800.0, "#FFFFFF"),
    ]);
    let go = |r: &mut Rig, id: &str| {
        r.app.set_theme(id);
        r.frame(vec![]);
        std::thread::sleep(Duration::from_millis(270));
        r.frame(vec![]);
    };
    let ink = |r: &Rig, id: &str| {
        let it = r.app.active_board().items.iter().find(|i| i.id == id).unwrap();
        r.app.shown(it).color.clone().unwrap()
    };
    assert_eq!(r.app.active_board().background, BG_THEME);
    for t in crate::theme::THEMES {
        go(&mut r, t.id);
        assert_eq!(bg_color(&r.app.active_board().background), t.board);
        assert_eq!(ink(&r, "on_board"), if t.light { "#1E1E1E" } else { "#ECECEF" }, "{}", t.id);
        assert_eq!((ink(&r, "on_image"), ink(&r, "own")), ("#ECECEF".into(), "#FFFFFF".into()), "{}", t.id);
    }
    r.app.active_board_mut().background = "bg-charcoal".into();
    go(&mut r, "daylight");
    assert_eq!(bg_color(&r.app.active_board().background), Color32::from_rgb(0x1D, 0x1D, 0x1D));
    assert_eq!(ink(&r, "on_board"), "#ECECEF");
    assert!(r.app.active_board().items.iter().any(|i| i.id == img));
}

#[test]
fn themes_cross_fade_and_the_picker_draws_in_all_of_them() {
    let mut r = Rig::new();
    assert_eq!(th().id, "refboard");
    for t in crate::theme::THEMES {
        r.app.set_theme(t.id);
        r.app.inspector_open = true;
        r.app.modal = Some(Modal::Settings);
        r.frame(vec![]);
        std::thread::sleep(Duration::from_millis(270));
        r.frame(vec![]);
        assert_eq!(th(), *t);
        assert!(r.app.theme_fade.is_none());
        assert_eq!(r.ctx.style().visuals.panel_fill, t.chrome);
    }
    r.app.state.settings.theme = "from-a-newer-version".into();
    r.frame(vec![]);
    std::thread::sleep(Duration::from_millis(270));
    r.frame(vec![]);
    assert_eq!(th().id, "refboard");
}

#[test]
fn chrome_animations_settle_and_the_idle_app_sleeps() {
    let mut r = Rig::new();
    let a = r.asset(64, 48);
    let id = r.image(&a, -60.0, -40.0, 120.0, 90.0);
    r.wait("texture", |x| x.textures.contains_key(&a));
    r.app.state.settings.pin_topbar = true;
    let settle = |r: &mut Rig, what: &str| {
        for _ in 0..80 {
            r.frame(vec![]);
            if r.sleep > Duration::from_millis(1) {
                return;
            }
        }
        panic!("still repainting continuously: {what}");
    };
    settle(&mut r, "at rest");
    r.key(Key::Num2, Modifiers::NONE);
    settle(&mut r, "tool rail in");
    r.key(Key::S, Modifiers::NONE);
    settle(&mut r, "tool highlight moved");
    r.app.tool = Tool::Select;
    r.app.selected = vec![id];
    r.app.inspector_open = true;
    settle(&mut r, "context bar and inspector");
    r.hover(pos2(SCREEN.x - 20.0, 17.0));
    settle(&mut r, "hovering a button");
    r.app.popup = Some(Popup::Board);
    settle(&mut r, "menu");
}

#[test]
fn tool_rail_floats_over_the_canvas_and_takes_its_own_clicks() {
    for screen in [vec2(320.0, 240.0), SCREEN] {
        let mut r = Rig::new();
        r.screen = screen;
        r.app.state.settings.pin_topbar = true;
        r.key(Key::Num2, Modifiers::NONE);
        for _ in 0..20 {
            r.frame(vec![]);
        }
        let n = r.app.active_board().items.len();
        let mut picked = Vec::new();
        let mut y = TOPBAR_H + 6.0;
        while y < screen.y {
            r.app.tool = Tool::Select;
            r.click(pos2(24.0, y));
            if !picked.contains(&r.app.tool) {
                picked.push(r.app.tool);
            }
            y += 8.0;
        }
        let want = if screen == SCREEN { 8 } else { 6 };
        assert_eq!(picked.len(), want, "{screen:?}: {picked:?}");
        assert_eq!(r.app.active_board().items.len(), n);
    }
}

#[test]
fn auto_arrange_button_works_on_narrow_windows() {
    for w in [320.0, 380.0, 519.0, 1200.0] {
        let mut r = Rig::new();
        r.screen = vec2(w, 400.0);
        r.app.state.settings.pin_topbar = true;
        let a = r.asset(40, 30);
        for _ in 0..4 {
            r.image(&a, 0.0, 0.0, 100.0, 80.0);
        }
        r.frame(vec![]);
        r.frame(vec![]);
        let btn = r.ctx.read_response(Id::new("top_arrange")).expect("button is shown").rect;
        assert!(btn.left() > 0.0 && btn.right() < w);
        r.click(btn.center());
        assert_eq!(r.app.undo_stack.len(), 1, "width {w}");
    }
}

#[test]
fn context_bar_stays_on_screen_and_off_the_rail_when_narrow() {
    let mut r = Rig::new();
    r.screen = vec2(320.0, 400.0);
    r.app.workspace = Workspace::Moodboard;
    let a = r.asset(40, 30);
    let id = r.image(&a, 0.0, 0.0, 100.0, 80.0);
    r.app.selected = vec![id];
    for _ in 0..10 {
        r.frame(vec![]);
    }
    let b = r.app.context_bar_rect;
    assert!(b.left() >= RAIL_W && b.right() <= r.screen.x, "{b:?}");
    assert!(b.height() <= 38. && b.width() <= 230., "{b:?}");
    r.click(pos2(b.right() - 19., b.center().y));
    assert!(matches!(&r.app.popup, Some(Popup::Context { item_id: Some(id), .. }) if id == &r.app.selected[0]));
}

#[test]
fn board_files_stay_reachable_with_many_boards() {
    let mut r = Rig::new();
    r.app.state.settings.pin_topbar = true;
    r.app.inspector_open = true;
    for n in 0..50 {
        second_board(&mut r);
        let b = r.app.state.boards.last_mut().unwrap();
        b.name = format!("Recent board {n}");
        b.updated_at = b.created_at + n;
    }
    for _ in 0..5 { r.frame(vec![]); }
    assert!(drawn(&mut r, "Export A4 pages").is_empty());
    assert_eq!(drawn(&mut r, "Snap to other items").len(), 1);
    let board = r.ctx.read_response(Id::new("board_sel_btn")).unwrap().rect;
    r.click(board.center());
    r.settle();
    assert_eq!(drawn(&mut r, "Recent board ").len(), 3);
    for label in ["All boards", "Rename board", "Open board file", "Export A4 pages"] {
        let entries = drawn(&mut r, label);
        assert_eq!(entries.len(), 1, "{label}");
        assert!(entries[0].0.y + entries[0].1.y <= r.screen.y);
    }
    let (at, size) = drawn(&mut r, "Rename board")[0];
    r.click(at + size * 0.5);
    assert!(matches!(r.app.modal, Some(Modal::RenameBoard { .. })));
}

#[test]
fn window_controls_are_in_settings_at_every_width() {
    for width in [320., 420., 760., 1440.] {
        let mut r = Rig::new();
        r.screen.x = width;
        r.app.state.settings.pin_topbar = true;
        for _ in 0..4 { r.frame(vec![]); }
        assert!(r.ctx.read_response(Id::new("win_menu")).is_none());
        let gear = r.ctx.read_response(Id::new("top_settings")).unwrap().rect;
        r.click(gear.center());
        r.settle();
        let (pos, size) = drawn(&mut r, "Window")[0];
        r.click(pos + size * 0.5);
        r.settle();
        assert_eq!(r.app.fx.settings_tab, "window", "{width}");
        assert_eq!(drawn(&mut r, "Window opacity").len(), 1);
        let (pos, size) = drawn(&mut r, "Always on top")[0];
        r.click(pos + size * 0.5);
        assert!(r.app.always_on_top);
        assert!(matches!(r.app.modal, Some(Modal::Settings)));
    }
}

impl Rig {
    pub(super) fn settle(&mut self) {
        for _ in 0..40 {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)),
                time: Some(self.time),
                ..Default::default()
            };
            let app = &mut self.app;
            let out = self.ctx.run(input, |ctx| app.ui(ctx));
            if out.viewport_output.values().all(|v| v.repaint_delay > Duration::from_millis(5)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("still animating");
    }
}

#[test]
fn mac_viewer_preserves_the_traffic_light_area() {
    let mut r = Rig::new();
    let aid = r.asset(320, 240);
    let one = r.image(&aid, 0., 0., 320., 240.);
    r.image(&aid, 340., 0., 320., 240.);
    r.app.lightbox = Some(Lightbox { item_id: one, compare: true });
    for width in [320., 480., 719., 720., 1080., 1440.] {
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 300.))),
                ..Default::default()
            };
            let _ = r.ctx.run(input, |ctx| r.app.draw_lightbox(ctx, true));
        }
        let title = r.ctx.read_response(Id::new("focus_title")).unwrap().rect;
        assert!(title.left() >= 80. && title.width() > 0.);
        let mut right = title.right();
        for label in ["Remove background", "Extract palette", "Compare", "Close"] {
            let rect = r.ctx.read_response(Id::new(("focus_btn", label))).unwrap().rect;
            assert!(rect.left() >= right && rect.right() <= width);
            right = rect.right();
        }
    }
}

#[test]
fn viewer_toolbar_fits_long_names_and_keeps_actions_still() {
    for width in [320., 480., 640., 654., 820., 1080., 1440.] {
        let mut r = Rig::new();
        r.screen = vec2(width, 320.);
        let aid = r.asset(320, 240);
        r.app.state.assets.iter_mut().find(|a| a.id == aid).unwrap().name = "portrait_1234567890".repeat(10);
        let one = r.image(&aid, 0., 0., 320., 240.);
        r.image(&aid, 340., 0., 320., 240.);
        r.app.lightbox = Some(Lightbox { item_id: one.clone(), compare: false });
        r.settle();
        let rect = |r: &Rig, label| r.ctx.read_response(Id::new(("focus_btn", label))).unwrap().rect;
        let mut right = r.ctx.read_response(Id::new("focus_title")).unwrap().rect.right();
        for label in ["Remove background", "Extract palette", "Compare", "Close"] {
            let b = rect(&r, label);
            assert!(b.left() >= right && b.right() <= width && b.bottom() <= TOPBAR_H, "{width} {label} {b:?}");
            right = b.right();
        }
        let cut = rect(&r, "Remove background");
        let compare = rect(&r, "Compare");
        r.click(compare.center());
        assert!(r.app.lightbox.as_ref().unwrap().compare);
        r.app.cutting = Some(one);
        r.frame(vec![]);
        assert_eq!(cut, rect(&r, "Remove background"));
        assert_eq!(compare, rect(&r, "Compare"));
        r.click(compare.center());
        assert!(!r.app.lightbox.as_ref().unwrap().compare);
    }
}

#[test]
fn focus_view_buttons_receive_clicks() {
    for screen in [vec2(320.0, 240.0), SCREEN] {
        let mut r = Rig::new();
        r.screen = screen;
        r.app.state.settings.pin_topbar = true;
        let a = r.asset(400, 300);
        let one = r.image(&a, -200.0, -150.0, 400.0, 300.0);
        let two = r.image(&a, 300.0, -150.0, 400.0, 300.0);
        r.app.state.assets[0].palette = vec!["#112233".into(), "#445566".into()];
        let open = |r: &mut Rig| {
            r.app.lightbox = Some(Lightbox { item_id: one.clone(), compare: false });
            r.frame(vec![]);
            r.frame(vec![]);
        };
        let id = |r: &Rig| r.app.lightbox.as_ref().map(|l| l.item_id.clone());
        let small = screen.x < 640.0;

        open(&mut r);
        r.settle();
        let inset = if small { 28.0 } else { 34.0 };
        r.click(pos2(screen.x - inset, screen.y * 0.5));
        assert_eq!(id(&r), Some(two.clone()));
        r.key(Key::ArrowRight, Modifiers::NONE);
        assert_eq!(id(&r), Some(one.clone()));

        r.click(screen.to_pos2() * 0.5);
        assert!(id(&r).is_some());
        r.click(pos2(screen.x - 30.0, 30.0));
        assert!(id(&r).is_none(), "close button at {screen:?}");
        r.settle();
        assert_eq!(r.app.selected, Vec::<String>::new(), "clicks must not reach the canvas");

        open(&mut r);
        r.click(pos2(4.0, screen.y - 4.0));
        assert!(id(&r).is_none());
        open(&mut r);
        r.key(Key::Escape, Modifiers::NONE);
        assert!(id(&r).is_none());
    }
}

#[test]
fn dialogs_answer_enter_escape_and_buttons() {
    for screen in [vec2(320.0, 240.0), SCREEN] {
        let mut r = Rig::new();
        r.screen = screen;
        let boards = r.app.state.boards.len();
        let new = || Some(Modal::CreateBoard { name: "Fresh".into(), preset: 0, layout: None });

        r.app.modal = new();
        r.frame(vec![]);
        r.key(Key::Escape, Modifiers::NONE);
        assert!(r.app.modal.is_none() && r.app.state.boards.len() == boards);

        r.app.modal = new();
        r.frame(vec![]);
        r.frame(vec![Event::Text("er".into())]);
        r.key(Key::Enter, Modifiers::NONE);
        assert!(r.app.modal.is_none());
        assert_eq!(r.app.active_board().name, "Fresher", "the name field has focus on opening");
        r.settle();

        for tab in ["appearance", "window", "keys", "storage", "updates", "about"] {
            r.app.modal = Some(Modal::Settings);
            r.app.fx.show_tab(tab);
            r.frame(vec![]);
            r.settle();
            let d = r.app.fx.dialog_rect(Rect::from_min_size(Pos2::ZERO, screen));
            assert!(d.height() > 60.0 && d.height() <= screen.y, "{tab}: {d:?}");
            r.click(d.right_top() + vec2(-27.0, 34.0));
            assert!(r.app.modal.is_none(), "{tab} at {screen:?}");
        }
    }
}

#[test]
fn menus_close_with_an_animation_that_ends() {
    let mut r = Rig::new();
    r.app.popup = Some(Popup::Context { pos: pos2(300.0, 200.0), item_id: None, world_pt: Pos2::ZERO });
    r.frame(vec![]);
    r.frame(vec![]);
    r.click(pos2(900.0, 700.0));
    assert!(r.app.popup.is_none());
    r.settle();
}

fn typed(r: &mut Rig, s: &str) {
    r.frame(vec![Event::Text(s.into())]);
    r.frame(vec![]);
}

fn last(r: &Rig) -> BoardItem {
    r.app.active_board().items.last().unwrap().clone()
}

fn drawn(r: &mut Rig, what: &str) -> Vec<(Pos2, Vec2)> {
    fn walk(s: &egui::Shape, what: &str, out: &mut Vec<(Pos2, Vec2)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, what, out)),
            egui::Shape::Text(t) if t.galley.text().contains(what) => out.push((t.pos, t.galley.rect.size())),
            _ => {}
        }
    }
    r.time += 0.4;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, r.screen)),
        time: Some(r.time),
        max_texture_side: Some(16384),
        ..Default::default()
    };
    let app = &mut r.app;
    let full = r.ctx.run(input, |ctx| app.ui(ctx));
    let mut out = Vec::new();
    full.shapes.iter().for_each(|s| walk(&s.shape, what, &mut out));
    out
}

#[test]
fn text_tool_types_in_place_and_commits() {
    let mut r = Rig::new();
    r.key(Key::T, Modifiers::NONE);
    assert!(r.app.tool == Tool::Text && r.app.workspace == Workspace::Moodboard, "T works from the reference view");
    let undo = r.app.undo_stack.len();
    let at = pos2(600.0, 400.0);
    r.click(at);
    let id = r.app.editing_id.clone().expect("editing right away");
    assert_eq!(r.item(&id).text.as_deref(), Some(""), "the placeholder is not text");
    assert!(!drawn(&mut r, "Type something").is_empty());
    typed(&mut r, "Hello N T");
    assert!(drawn(&mut r, "Type something").is_empty());
    let narrow = r.item(&id).w;
    typed(&mut r, " wider");
    assert!(r.item(&id).w > narrow);
    let (x, p) = (r.item(&id).x, r.app.edit_rect.center());
    r.drag(p, p + vec2(20.0, 0.0));
    assert!(r.app.editing_id.is_some() && r.item(&id).x == x);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.editing_id.is_none());
    assert_eq!(r.item(&id).text.as_deref(), Some("Hello N T wider"));
    assert_eq!(r.app.selected, vec![id.clone()]);
    assert_eq!(r.app.undo_stack.len(), undo + 1);
    assert!(r.app.active_board().items.len() == 1 && r.app.tool == Tool::Select);

    r.key(Key::Enter, Modifiers::NONE);
    assert!(r.app.editing_id.is_some());
    typed(&mut r, "New");
    typed(&mut r, "er");
    r.click(pos2(200.0, 700.0));
    assert!(r.app.editing_id.is_none() && r.app.selected.is_empty());
    assert_eq!(r.item(&id).text.as_deref(), Some("Newer"));
    assert_eq!(r.app.undo_stack.len(), undo + 2);
    r.app.undo();
    assert_eq!(r.item(&id).text.as_deref(), Some("Hello N T wider"));
    r.app.undo();
    assert!(r.app.active_board().items.is_empty());
    r.app.redo();
    r.app.redo();
    assert_eq!(r.item(&id).text.as_deref(), Some("Newer"));
}

#[test]
fn empty_text_disappears_but_empty_notes_stay() {
    let mut r = Rig::new();
    let undo = r.app.undo_stack.len();
    r.key(Key::T, Modifiers::NONE);
    r.click(pos2(600.0, 400.0));
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.active_board().items.is_empty() && r.app.undo_stack.len() == undo);

    r.key(Key::N, Modifiers::NONE);
    r.click(pos2(600.0, 400.0));
    typed(&mut r, "note");
    r.key(Key::Enter, Modifiers::COMMAND | Modifiers::CTRL);
    assert!(r.app.editing_id.is_none());
    let n = last(&r);
    assert_eq!((n.text.as_deref(), n.w, n.h, n.label), (Some("note"), 200.0, 200.0, None));

    r.app.create_tool_item_at(Tool::Text, pos2(-300.0, 0.0));
    r.frame(vec![]);
    typed(&mut r, "x");
    r.key(Key::Escape, Modifiers::NONE);
    r.key(Key::Enter, Modifiers::NONE);
    r.frame(vec![Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    r.key(Key::Escape, Modifiers::NONE);
    assert_eq!(r.app.active_board().items.len(), 1);
    r.app.undo();
    assert_eq!(last(&r).text.as_deref(), Some("x"));
}

#[test]
fn text_does_not_move_when_editing_ends() {
    for zoom in [0.37, 1.0, 2.6] {
        for align in ["left", "center", "right"] {
            for (tool, bold) in [(Tool::Text, false), (Tool::Heading, true), (Tool::Sticky, false)] {
                for bullets in [false, true] {
                    let mut r = Rig::new();
                    r.app.vp.zoom = zoom;
                    r.app.create_tool_item_at(tool, pos2(10.0, 10.0));
                    let id = r.app.editing_id.clone().unwrap();
                    {
                        let it = r.app.active_board_mut().items.last_mut().unwrap();
                        it.align = Some(align.into());
                        it.bold = bold;
                    }
                    r.frame(vec![]);
                    if bullets {
                        let p = r.ctx.layer_painter(LayerId::background());
                        r.app.toggle_text_prop(&id, "bullet", &p);
                    }
                    typed(&mut r, "Quick brown fox");
                    r.key(Key::Enter, Modifiers::NONE);
                    typed(&mut r, "jumps");
                    let mut a = drawn(&mut r, "jumps");
                    r.key(Key::Escape, Modifiers::NONE);
                    let mut b = drawn(&mut r, "jumps");
                    a.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
                    b.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
                    assert_eq!(a.len(), b.len());
                    for (a, b) in a.iter().zip(&b) {
                        assert!((a.0 - b.0).length() < 0.51 && (a.1 - b.1).length() < 0.51, "{zoom} {align} {tool:?} {bullets}: {a:?} {b:?}");
                    }
                    assert_eq!(r.item(&id).text.as_deref(), Some("Quick brown fox\njumps"));
                }
            }
        }
    }
}

#[test]
fn dragged_text_wraps_and_handles_resize_it() {
    let mut r = Rig::new();
    r.key(Key::T, Modifiers::NONE);
    r.drag(pos2(500.0, 300.0), pos2(650.0, 330.0));
    typed(&mut r, "several words that need more than a single line");
    r.key(Key::Escape, Modifiers::NONE);
    let a = last(&r);
    assert!(!a.auto_width && close(a.w, 150.0) && a.h > 50.0);
    let p = r.at(a.x + a.w, a.y + a.h * 0.5);
    r.drag(p, p + vec2(250.0, 0.0));
    let b = last(&r);
    assert!(close(b.w, 400.0) && b.h < a.h && b.font_size == a.font_size && close(b.x, a.x));
    let p = r.at(b.x + b.w, b.y + b.h);
    r.drag(p, p + vec2(200.0, 0.0));
    let c = last(&r);
    assert!(c.font_size.unwrap() > b.font_size.unwrap() * 1.4 && close(c.x, b.x) && c.w > 550.0, "{c:?}");
}

#[test]
fn notes_shrink_text_then_grow_and_shrink_back() {
    let mut r = Rig::new();
    r.app.create_tool_item_at(Tool::Sticky, Pos2::ZERO);
    r.frame(vec![]);
    let long = "lorem ipsum dolor sit amet ".repeat(4);
    typed(&mut r, &long);
    let id = last(&r).id;
    assert_eq!(r.item(&id).h, 200.0, "text shrinks first");
    typed(&mut r, &long.repeat(6));
    assert!(r.item(&id).h > 220.0);
    let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
    r.key(Key::A, ctrl);
    typed(&mut r, "short");
    assert_eq!((r.item(&id).h, r.item(&id).text.as_deref()), (200.0, Some("short")));

    let ctx = r.ctx.clone();
    r.app.set_sticky_tone(&ctx, &id, 5);
    r.key(Key::Tab, Modifiers::NONE);
    let n = last(&r);
    assert!(n.id != id && r.app.editing_id == Some(n.id.clone()));
    assert_eq!((n.x, n.y, n.tone.as_deref()), (r.item(&id).x + 224.0, r.item(&id).y, Some("blue")));
    r.key(Key::Escape, Modifiers::NONE);
    r.app.create_tool_item_at(Tool::Sticky, pos2(0.0, 600.0));
    assert_eq!(last(&r).tone.as_deref(), Some("blue"));
    r.key(Key::Escape, Modifiers::NONE);

    r.app.selected = vec![id.clone()];
    let it = r.item(&id);
    let p = r.at(it.x + 100.0, it.y + 200.0) + vec2(0.0, 42.0);
    let n = r.app.active_board().items.len();
    r.click(p);
    assert_eq!(r.app.active_board().items.len(), n + 1);
    assert_eq!((last(&r).x, last(&r).y), (it.x, it.y + 224.0));
}

#[test]
fn typing_spaces_never_pans_and_old_notes_keep_their_look() {
    let mut r = Rig::new();
    let mut old = BoardItem::new("sticky", -100.0, -70.0, 200.0, 140.0);
    old.label = Some("Note".into());
    old.text = Some("Old body".into());
    old.rotation = 20.0;
    r.app.active_board_mut().items.push(old.clone());
    assert_eq!((drawn(&mut r, "NOTE").len(), drawn(&mut r, "Old body").len()), (1, 1));
    r.app.create_tool_item_at(Tool::Text, pos2(-300.0, 200.0));
    r.frame(vec![]);
    let vp = r.app.vp.clone();
    r.frame(vec![Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }, Event::Text(" ".into())]);
    typed(&mut r, "a b");
    r.drag(pos2(900.0, 700.0), pos2(1000.0, 760.0));
    assert!(r.app.vp.x == vp.x || r.app.editing_id.is_none());
    r.app.create_tool_item_at(Tool::Text, pos2(-300.0, 300.0));
    r.frame(vec![]);
    typed(&mut r, "zz");
    let n = r.app.active_board().items.len();
    r.app.undo();
    r.frame(vec![]);
    assert!(r.app.active_board().items.len() == n - 1 && r.app.editing_id.is_none() && r.app.edit.is_none());
}

#[test]
fn tab_in_a_note_adds_a_neighbour() {
    let mut r = Rig::new();
    r.key(Key::N, Modifiers::NONE);
    let p = pos2(600.0, 400.0);
    r.click(p);
    r.frame(vec![Event::Text("one".into())]);
    r.key(Key::Tab, Modifiers::NONE);
    assert!(!r.app.panels_hidden);
    r.frame(vec![Event::Text("two".into())]);
    r.key(Key::Escape, Modifiers::NONE);
    let texts: Vec<_> = r.app.active_board().items.iter().filter_map(|i| i.text.clone()).collect();
    assert!(texts.contains(&"one".to_string()) && texts.contains(&"two".to_string()), "{texts:?}");
}

#[test]
fn lined_paper_is_a_note_style_that_grows_with_its_writing() {
    let mut r = Rig::new();
    let ctx = r.ctx.clone();
    r.key(Key::N, Modifiers::NONE);
    r.click(pos2(600.0, 400.0));
    typed(&mut r, "one");
    r.key(Key::Escape, Modifiers::NONE);
    let id = last(&r).id;
    let before = r.item(&id);
    let tone = STICKY_TONES.iter().position(|t| t.0 == lined::TONE).unwrap();
    r.app.set_sticky_tone(&ctx, &id, tone);
    r.frame(vec![]);
    r.frame(vec![]);
    let it = r.item(&id);
    assert_eq!((it.x, it.y, it.w, it.h), (before.x, before.y, 300.0, 200.0));
    r.app.undo();
    assert_eq!(r.item(&id).w, 200.0);
    r.app.redo();

    r.app.create_tool_item_at(Tool::Sticky, pos2(0.0, 600.0));
    r.frame(vec![]);
    typed(&mut r, &"words and more words ".repeat(20));
    let n = last(&r);
    assert_eq!((n.tone.as_deref(), n.w, n.font_size), (Some("lined"), 300.0, Some(20.0)));
    assert!(n.h > 300.0, "{}", n.h);
}

#[test]
fn the_launch_moment_is_short_and_gives_way_to_input() {
    let mut r = Rig::new();
    r.app.state.settings.motion = "off".into();
    r.app.play_launch();
    assert!(r.app.launch.is_none());

    r.app.state.settings.motion = "full".into();
    r.app.play_launch();
    let mut frames = 0;
    while r.app.launch.is_some() {
        r.frame(vec![]);
        frames += 1;
        assert!(frames < 40);
    }

    r.app.play_launch();
    r.frame(vec![]);
    r.key(Key::N, Modifiers::NONE);
    assert!(r.app.tool == Tool::Sticky);
    for _ in 0..4 {
        r.frame(vec![]);
    }
    assert!(r.app.launch.is_none());
}

#[test]
fn every_action_runs_on_a_full_and_on_an_empty_board() {
    let skip = ["import", "open", "export", "pages", "picture", "paste", "click_through"];
    for full in [false, true] {
        for a in commands::ACTIONS.iter().filter(|a| !skip.contains(&a.id)) {
            let mut r = Rig::new();
            if full {
                let img = r.asset(40, 30);
                r.app.selected = (0..3).map(|i| r.image(&img, i as f32 * 120.0, 0.0, 100.0, 80.0)).collect();
            }
            let ctx = r.ctx.clone();
            r.app.run_actions(&ctx, [a.id]);
            r.frame(vec![]);
            r.frame(vec![]);
        }
    }
}

#[test]
fn the_palette_finds_and_runs_things_from_the_keyboard() {
    let mut r = Rig::new();
    let open = |r: &mut Rig, s: &str| {
        r.key(Key::F, Modifiers::CTRL);
        assert!(matches!(r.app.modal, Some(Modal::Palette(_))));
        r.frame(vec![Event::Text(s.into())]);
    };
    open(&mut r, "sticky");
    r.key(Key::Enter, Modifiers::NONE);
    assert!(r.app.modal.is_none());
    assert!(r.app.tool == Tool::Sticky && r.app.workspace == Workspace::Moodboard);

    let first = r.app.state.active_board_id.clone();
    open(&mut r, "brand direction");
    r.key(Key::Enter, Modifiers::NONE);
    assert_ne!(r.app.state.active_board_id, first, "boards are found by name");

    r.app.selected.clear();
    open(&mut r, "crop");
    r.key(Key::Enter, Modifiers::NONE);
    assert!(r.app.modal.is_some() && r.app.toast.is_some() && r.app.crop.is_none());
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.modal.is_none());
    r.settle();
}

#[test]
fn keyboard_focus_on_a_button_does_not_switch_shortcuts_off() {
    let mut r = Rig::new();
    r.app.state.settings.pin_topbar = true;
    r.frame(vec![]);
    r.key(Key::Tab, Modifiers::NONE);
    r.frame(vec![]);
    r.key(Key::N, Modifiers::NONE);
    assert_eq!(r.app.tool, Tool::Sticky);
}

#[test]
fn deleting_items_offers_them_back() {
    let mut r = Rig::new();
    let a = r.asset(40, 30);
    let id = r.image(&a, 0.0, 0.0, 100.0, 80.0);
    r.app.selected = vec![id.clone()];
    r.key(Key::Delete, Modifiers::NONE);
    assert!(r.app.active_board().items.is_empty() && r.app.toast_action().is_some());
    r.frame(vec![]);
    let b = r.ctx.memory(|m| m.area_rect(Id::new("toast_undo"))).expect("undo button");
    r.click(b.center());
    assert_eq!(r.app.active_board().items[0].id, id);
    assert!(!r.app.toast_action().is_some());

    r.app.selected = vec![id];
    r.key(Key::Delete, Modifiers::NONE);
    r.app.create_tool_item_at(Tool::Swatch, Pos2::ZERO);
    assert!(!r.app.toast_action().is_some());
}

#[test]
fn boards_can_be_deleted_and_brought_back_but_never_the_last() {
    let mut r = Rig::new();
    let ids: Vec<String> = r.app.state.boards.iter().map(|b| b.id.clone()).collect();
    r.app.ask_delete_board(&ids[1]);
    assert!(matches!(r.app.modal, Some(Modal::DeleteBoardConfirm { .. })));
    r.frame(vec![]);
    r.key(Key::Enter, Modifiers::NONE);
    assert_eq!(r.app.state.boards.len(), 1);
    r.app.use_toast_undo();
    assert_eq!(r.app.state.boards.iter().map(|b| b.id.clone()).collect::<Vec<_>>(), ids);
    assert_eq!(r.app.state.active_board_id, ids[1]);
    assert_eq!(r.app.active_board().items.len(), 8);

    r.app.ask_delete_board(&ids[0]);
    assert_eq!(r.app.state.boards.len(), 1);
    r.app.delete_board(&ids[1]);
    assert_eq!(r.app.state.boards.len(), 1);
}

#[test]
fn layouts_fill_an_empty_board_and_leave_a_used_one_alone() {
    for i in 0..flow::LAYOUTS.len() {
        let mut r = Rig::new();
        r.app.start_layout(i);
        let items = &r.app.active_board().items;
        assert!(items.len() >= 6 && items.iter().all(|i| i.w > 0.0 && i.h > 0.0));
        let ids: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids.len(), items.len());
        let n = items.len();
        r.settle();
        let boards = r.app.state.boards.len();
        r.app.start_layout(i);
        assert_eq!(r.app.state.boards.len(), boards + 1);
        assert_eq!(r.app.active_board().items.len(), n);
        r.app.switch_board(r.app.state.boards[0].id.clone());
        r.app.undo();
        assert!(r.app.active_board().items.is_empty());
    }
}

#[test]
fn the_welcome_greets_only_newcomers_and_ends_when_something_arrives() {
    let mut r = Rig::new();
    r.app.open_board_files(vec!["ignored.txt".into()]);
    r.app.start_flow();
    r.frame(vec![]);
    assert!(matches!(r.app.modal, Some(Modal::Welcome { .. })) && r.app.state.settings.pin_topbar);
    r.app.create_tool_item_at(Tool::Swatch, Pos2::ZERO);
    r.frame(vec![]);
    assert!(r.app.modal.is_none() && r.app.state.settings.welcomed);

    let mut r = Rig::new();
    r.app.create_tool_item_at(Tool::Swatch, Pos2::ZERO);
    r.app.start_flow();
    assert!(r.app.modal.is_none() && r.app.state.settings.welcomed && !r.app.state.settings.pin_topbar);
}

#[test]
fn panels_and_empty_boards_draw_and_settle_at_every_size() {
    for screen in [vec2(320.0, 240.0), vec2(420.0, 700.0), vec2(1080.0, 720.0)] {
        let mut r = Rig::new();
        r.screen = screen;
        for id in ["palette", "shortcuts", "welcome", "boards", "new_board"] {
            let ctx = r.ctx.clone();
            r.app.run_actions(&ctx, [id]);
            r.frame(vec![]);
            assert!(r.app.modal.is_some(), "{id}");
            if !matches!(id, "palette" | "new_board") {
                r.settle();
            }
            r.key(Key::Escape, Modifiers::NONE);
            assert!(r.app.modal.is_none(), "{id}");
        }
        for ws in [Workspace::Reference, Workspace::Moodboard] {
            r.app.workspace = ws;
            r.settle();
        }
        r.app.open_settings("window");
        r.frame(vec![]);
        r.settle();
    }
}

#[test]
fn escape_while_naming_a_board_keeps_the_overview_and_the_old_name() {
    let mut r = Rig::new();
    let (id, name) = (r.app.state.boards[0].id.clone(), r.app.state.boards[0].name.clone());
    r.app.modal = Some(Modal::Boards { renaming: Some((id.clone(), name.clone())) });
    r.frame(vec![]);
    r.frame(vec![]);
    r.frame(vec![Event::Text("New".into())]);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(matches!(&r.app.modal, Some(Modal::Boards { renaming: None })), "still open");
    assert_eq!(r.app.state.boards[0].name, name);
    r.app.modal = Some(Modal::Boards { renaming: Some((id, name)) });
    r.frame(vec![]);
    r.frame(vec![]);
    r.frame(vec![Event::Text("New".into())]);
    r.key(Key::Enter, Modifiers::NONE);
    assert_eq!(r.app.state.boards[0].name, "New", "typing replaces the selected name");
}

#[test]
fn stickers_already_on_boards_stay_as_ordinary_images() {
    let mut r = Rig::new();
    let a = r.asset(512, 512);
    let old = serde_json::json!({
        "id": "s1", "type": "image", "assetId": a, "sticker": "heart", "x": 40.0, "y": 60.0, "w": 104.0, "h": 104.0, "rotation": 12.0
    });
    let it: BoardItem = serde_json::from_value(old).unwrap();
    assert_eq!((it.r#type.as_str(), it.asset_id.as_deref(), it.w, it.rotation), ("image", Some(a.as_str()), 104.0, 12.0));
    assert!(serde_json::to_value(&it).unwrap().get("sticker").is_none());
    r.app.active_board_mut().items = vec![it];
    r.wait("the picture", |app| app.tex(&a).is_some());
    r.app.selected = vec!["s1".into()];
    assert!(r.app.blocked("crop").is_none() && r.app.blocked("view_image").is_none());
}

const NO: Modifiers = Modifiers::NONE;

fn with_swatch() -> (Rig, String, Pos2) {
    let mut r = Rig::new();
    let mut it = BoardItem::new("swatch", 0.0, 0.0, 76.0, 96.0);
    it.hex = Some("#3892BA".into());
    let id = it.id.clone();
    r.app.active_board_mut().items = vec![it];
    let at = r.at(30.0, 30.0);
    (r, id, at)
}

#[test]
fn a_click_on_a_swatch_chooses_its_colour_in_one_undo_step() {
    let (mut r, id, at) = with_swatch();
    let steps = r.app.undo_stack.len();
    r.click(at);
    assert!(r.app.picker.is_some());
    assert_eq!(r.app.undo_stack.len(), steps, "looking changes nothing");
    for c in [Color32::RED, Color32::GREEN, Color32::from_rgb(1, 2, 3)] {
        r.app.pick(c);
        r.frame(vec![]);
        assert_eq!(r.item(&id).hex, Some(color_to_hex(c)), "shown at once");
    }
    assert_eq!(r.app.undo_stack.len(), steps + 1);
    let away = at + vec2(-300.0, 200.0);
    r.click(away);
    assert!(r.app.picker.is_none());
    assert_eq!(r.item(&id).hex.as_deref(), Some("#010203"), "clicking away keeps it");
    r.key(Key::Z, Modifiers::CTRL);
    assert_eq!(r.item(&id).hex.as_deref(), Some("#3892BA"));

    r.click(at);
    r.app.pick(Color32::RED);
    r.key(Key::Escape, NO);
    assert!(r.app.picker.is_none());
    assert_eq!(r.item(&id).hex.as_deref(), Some("#3892BA"));
    assert_eq!((r.app.undo_stack.len(), r.app.redo_stack.len()), (steps, 1));

    r.click(at);
    r.app.pick(Color32::RED);
    r.app.pick(Color32::BLUE);
    r.key(Key::Z, Modifiers::CTRL);
    assert!(r.app.picker.is_none());
    assert_eq!(r.item(&id).hex.as_deref(), Some("#3892BA"));
}

#[test]
fn the_field_and_the_colour_code_change_the_swatch() {
    let (mut r, id, at) = with_swatch();
    r.click(at);
    r.frame(vec![]);
    let field = r.at(76.0, 0.0) + vec2(12.0 + 10.0, 10.0);
    r.drag(field + vec2(20.0, 20.0), field + vec2(204.0, 0.0));
    let c = parse_hex(r.item(&id).hex.as_deref().unwrap()).unwrap();
    assert!(c.r() == 0 && c.b() == 255, "full saturation of the same hue: {c:?}");
    assert!(r.app.picker.is_some());
    r.click(field + vec2(80.0, 128.0 + 10.0 + 12.0 + 12.0 + 14.0));
    typed(&mut r, "#ABCDEF");
    assert_eq!(r.item(&id).hex.as_deref(), Some("#ABCDEF"));
    r.key(Key::Enter, NO);
    assert!(r.app.picker.is_none());
    r.app.undo();
    assert_eq!(r.item(&id).hex.as_deref(), Some("#3892BA"));

    for size in [vec2(320.0, 240.0), vec2(420.0, 320.0), vec2(420.0, 700.0)] {
        r.screen = size;
        r.app.state.settings.pin_topbar = true;
        r.app.open_picker(picker::Of::Swatch(id.clone()), None, false);
        r.frame(vec![]);
        r.frame(vec![]);
        let card = r.app.picker.as_ref().unwrap().rect;
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(card), "{card:?} in {size:?}");
        r.app.picker = None;
    }
}

#[test]
fn only_a_plain_click_on_an_unlocked_swatch_opens_the_picker() {
    let (mut r, id, at) = with_swatch();
    r.drag(at, at + vec2(80.0, 40.0));
    assert!(r.app.picker.is_none() && r.item(&id).x > 10.0, "dragging moves it");
    r.app.undo();
    r.click(at);
    r.click(at);
    assert!(r.app.picker.is_none(), "a second click closes it");
    r.mods = Modifiers::SHIFT;
    r.click(at);
    r.mods = NO;
    assert!(r.app.picker.is_none(), "shift only selects");
    r.frame_after(1.0, vec![Event::PointerMoved(at)]);
    for pressed in [true, false, true, false] {
        r.frame_after(0.05, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: NO }]);
    }
    assert!(r.app.picker.is_some());
    r.key(Key::Escape, NO);
    r.app.active_board_mut().items[0].locked = true;
    r.click(at);
    assert!(r.app.picker.is_none(), "locked");
}

#[test]
fn placing_a_swatch_leads_into_its_colour() {
    let mut r = Rig::new();
    r.app.workspace = Workspace::Moodboard;
    r.app.tool = Tool::Swatch;
    r.click(pos2(500.0, 300.0));
    assert!(r.app.picker.is_some());
    r.app.pick(Color32::RED);
    r.frame(vec![]);
    assert_eq!(last(&r).hex.as_deref(), Some("#FF0000"));
    r.app.undo();
    assert!(r.app.active_board().items.is_empty(), "placing and choosing are one step");
    r.frame(vec![]);
    assert!(r.app.picker.is_none());
}

#[test]
fn single_colours_of_a_palette_can_be_chosen() {
    let mut r = Rig::new();
    let mut it = BoardItem::new("palette", 0.0, 0.0, 200.0, 80.0);
    it.colors = Some(["#111111", "#222222", "#333333", "#444444"].map(String::from).to_vec());
    let id = it.id.clone();
    r.app.active_board_mut().items = vec![it];
    let (title, third) = (r.at(100.0, 8.0), r.at(125.0, 50.0));
    r.click(title);
    assert!(r.app.picker.is_none());
    r.click(third);
    r.app.pick(Color32::WHITE);
    let cols = r.item(&id).colors.unwrap();
    assert_eq!(cols, ["#111111", "#222222", "#FFFFFF", "#444444"]);
}

#[test]
fn the_eyedropper_picks_for_the_open_picker() {
    let (mut r, id, at) = with_swatch();
    let a = r.asset(400, 300);
    r.image(&a, -500.0, -150.0, 400.0, 300.0);
    r.click(at);
    r.key(Key::I, NO);
    assert!(r.app.eyedropper.is_some() && r.app.picker.is_some());
    let q = r.at(-400.0, -50.0);
    r.hover(q);
    r.wait("pixels", |a| a.sampled(0, 0).is_some());
    let want = color_to_hex(r.app.sampled(0, 0).unwrap());
    r.click(q);
    assert!(r.app.eyedropper.is_none() && r.app.picker.is_some());
    assert_eq!(r.item(&id).hex, Some(want));
}

#[test]
fn the_frame_rate_is_a_setting_and_lets_the_app_sleep() {
    let mut r = Rig::new();
    let shown = |r: &mut Rig| {
        r.frame(vec![]);
        r.app.fps_hud_rect.is_positive()
    };
    r.hover(pos2(80.0, 780.0));
    assert!(!shown(&mut r), "off means off, also with the pointer there");
    r.key(Key::F, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(r.app.state.settings.show_fps && shown(&mut r));
    // let the tooltip close before measuring idle frames
    r.hover(pos2(600.0, 400.0));
    let mut idle = 0;
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(120));
        r.frame_after(0.12, vec![]);
        if r.sleep() > Duration::from_millis(600) {
            idle += 1;
            if idle == 3 {
                break;
            }
        } else {
            idle = 0;
        }
    }
    assert_eq!(idle, 3, "frame counter still requests a repaint in {:?}", r.sleep());
    let old = r#"{"gridMode":"dots"}"#;
    assert!(!serde_json::from_str::<crate::model::Settings>(old).unwrap().show_fps);
}

#[test]
fn settings_and_about_are_one_click_away_at_every_width() {
    for w in [320.0, 420.0, 700.0, 1200.0] {
        let mut r = Rig::new();
        r.screen.x = w;
        r.app.state.settings.pin_topbar = true;
        for _ in 0..4 {
            r.frame(vec![]);
        }
        let gear = r.ctx.read_response(Id::new("top_settings")).unwrap().rect;
        assert!(gear.left() > 0.0 && gear.right() < w);
        r.click(gear.center());
        assert!(matches!(r.app.modal, Some(Modal::Settings)), "{w}");
        r.app.modal = None;
        r.app.run_actions(&r.ctx.clone(), ["about"]);
        assert!(matches!(r.app.modal, Some(Modal::Settings)) && r.app.fx.settings_tab == "about");
    }
}

#[test]
fn swatch_labels_never_overlap_or_leave_their_strip() {
    use super::canvas::swatch_label_tops;
    let (top, name_h, hex_h) = (100.0, 10.0, 9.0);
    for room in 0..60 {
        let bottom = top + room as f32;
        let (name, hex) = swatch_label_tops(top, bottom, name_h, hex_h);
        assert_eq!(name.is_some(), room >= 10);
        assert_eq!(hex.is_some(), room >= 19);
        if let Some(y) = name {
            assert!(y >= top && y + name_h <= bottom);
        }
        if let (Some(n), Some(h)) = (name, hex) {
            assert!(h >= n + name_h - 0.001 && h + hex_h <= bottom + 0.001);
        }
    }
}

#[test]
fn the_board_pattern_suits_every_display() {
    use super::canvas::GridLook;
    for (ppp, w, h, line, dot) in [
        (1.0, 1366.0, 768.0, 1.0, 1.25),
        (1.0, 1920.0, 1080.0, 1.0, 1.25),
        (1.5, 1920.0, 1080.0, 2.0, 1.875),
        (1.0, 2560.0, 1440.0, 2.0, 1.667),
        (1.0, 1440.0, 2560.0, 2.0, 1.667),
        (1.0, 3840.0, 2160.0, 3.0, 2.5),
        (2.0, 3840.0, 2160.0, 3.0, 2.5),
        (3.0, 3840.0, 2160.0, 4.0, 3.75),
    ] {
        let l = GridLook::on(ppp, Some(vec2(w, h)));
        assert!((l.line * ppp - line).abs() < 0.01 && (l.dot * ppp - dot).abs() < 0.01, "{w}x{h} at {ppp}: {l:?}");
        assert!(l.spread >= 1.0);
    }
    assert_eq!(GridLook::on(1.5, None), GridLook::on(1.5, Some(vec2(1920.0, 1080.0))));
}

#[test]
fn ctrl_0_fits_the_whole_board_in_the_free_part_of_the_window() {
    for (n, mood) in [(1, false), (2, true), (3, true)] {
        let mut r = Rig::new();
        r.app.workspace = if mood { Workspace::Moodboard } else { Workspace::Reference };
        r.app.state.settings.pin_topbar = true;
        let mut items = vec![BoardItem::new("shape", 5000.0, 3000.0, 60.0, 40.0)];
        if n > 1 {
            items.push(BoardItem { rotation: 90.0, ..BoardItem::new("shape", -400.0, 0.0, 2000.0, 100.0) });
        }
        if n > 2 {
            items.push(BoardItem::new("shape", -60000.0, 0.0, 100.0, 100.0));
        }
        r.app.active_board_mut().items = items.clone();
        r.frame(vec![]);
        r.key(Key::Num0, Modifiers::CTRL);
        r.settle();
        let b = clip::bounds(&items).unwrap();
        let on = Rect::from_min_max(r.app.world_to_screen(b.min), r.app.world_to_screen(b.max));
        let area = r.app.open_canvas();
        assert!(area.top() >= TOPBAR_H && area.expand(0.5).contains_rect(on), "{n}: {on:?} in {area:?}");
        assert!((on.center() - area.center()).length() < 1.5);
        let filled = (on.width() / area.width()).max(on.height() / area.height());
        assert!(n == 1 || filled > 0.85, "{n}: {filled}");
        r.key(Key::Num1, Modifiers::CTRL);
        r.settle();
        assert!((r.app.vp.zoom - 1.0).abs() < 0.01);
    }
}

#[test]
fn new_things_look_the_same_size_at_every_zoom() {
    for zoom in [0.08, 0.2, 0.45, 0.9, 1.0, 1.1, 2.0, 5.0] {
        for (tool, side, font) in [(Tool::Sticky, 200.0, 20.0), (Tool::Swatch, 144.0, 0.0), (Tool::Text, 0.0, 18.0), (Tool::Heading, 0.0, 32.0)] {
            let mut r = Rig::new();
            r.app.vp.zoom = zoom;
            r.app.create_tool_item_at(tool, Pos2::ZERO);
            let it = last(&r);
            let near = |is: f32, want: f32| want == 0.0 || (is / want).log2().abs() < 0.3;
            assert!(near(it.w * zoom, side), "{tool:?} at {zoom}: {}", it.w * zoom);
            assert!(near(it.font_size.unwrap_or(0.0) * zoom, font), "{tool:?} at {zoom}: {:?}", it.font_size);
        }
    }
    let mut r = Rig::new();
    for zoom in [0.86, 1.0, 1.18] {
        r.app.vp.zoom = zoom;
        assert_eq!(r.app.reading_scale(), 1.0);
    }
}

#[test]
fn a_note_beside_a_large_one_matches_it() {
    let mut r = Rig::new();
    let ctx = r.ctx.clone();
    r.app.vp.zoom = 0.25;
    r.app.create_tool_item_at(Tool::Sticky, Pos2::ZERO);
    let a = last(&r);
    r.app.vp.zoom = 1.0;
    r.app.add_adjacent_note(&ctx, &a, 1);
    let b = last(&r);
    assert_eq!((b.w, b.h, b.font_size, b.scale, b.x), (a.w, a.h, a.font_size, a.scale, a.x + a.w + 96.0));
}

#[test]
fn dragging_spacing_in_details_moves_the_items() {
    let mut r = Rig::new();
    let a = r.asset(40, 30);
    let ids: Vec<String> = (0..3).map(|i| r.image(&a, i as f32 * 130.0 - 190.0, 0.0, 120.0, 90.0)).collect();
    r.app.inspector_open = true;
    r.app.arrange_items(Layout::Rows);
    let gap = |r: &Rig| {
        let rects: Vec<Rect> = ids.iter().map(|id| r.item(id)).map(|i| Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h))).collect();
        let apart = |a: Rect, b: Rect| (b.left() - a.right()).max(a.left() - b.right()).max(b.top() - a.bottom()).max(a.top() - b.bottom());
        (0..3).map(|i| apart(rects[i], rects[(i + 1) % 3])).fold(f32::INFINITY, f32::min)
    };
    for selected in [Vec::new(), ids.clone()] {
        r.app.selected = selected;
        r.wait("the panel", |_| true);
        r.frame(vec![]);
        let (at, size) = drawn(&mut r, "Spacing")[0];
        let start = at + vec2(size.x + 20.0, size.y * 0.5 + 25.0);
        let (before, undo) = (r.app.state.settings.arrange_gap, r.app.undo_stack.len());
        r.drag(start, start + vec2(if before < 40.0 { 60.0 } else { -10.0 }, 0.0));
        let now = r.app.state.settings.arrange_gap;
        assert_ne!(now, before, "the slider moved");
        assert!((gap(&r) - now).abs() < 0.6, "gap {} should be {now}", gap(&r));
        assert_eq!(r.app.undo_stack.len(), undo + 1, "one drag is one undo step");
    }
}

fn plain_box(r: &mut Rig, x: f32) -> String {
    let it = BoardItem::new("shape", x, 0.0, 100.0, 80.0);
    let id = it.id.clone();
    r.app.active_board_mut().items.push(it);
    id
}

fn second_board(r: &mut Rig) -> (String, String) {
    let first = r.app.state.active_board_id.clone();
    let mut b = r.app.active_board().clone();
    b.id = uid("b");
    b.items.clear();
    let id = b.id.clone();
    r.app.state.boards.push(b);
    (first, id)
}

fn arrival(asset: &str, batch_id: u64, index: usize) -> storage::WorkerMsg {
    storage::WorkerMsg::ImportedAsset {
        asset: serde_json::from_value(serde_json::json!({ "id": asset, "name": "t", "fileName": "t.png", "width": 4, "height": 4 })).unwrap(),
        image: egui::ColorImage::new([4, 4], Color32::RED),
        anchor: (0.0, 0.0),
        index,
        total: 2,
        batch_id,
    }
}

#[test]
fn deleting_a_board_cancels_only_its_imports_and_drops_late_files() {
    let mut r = Rig::new();
    let (tx, rx) = std::sync::mpsc::channel();
    r.app.worker.rx = rx;
    let (first, second) = second_board(&mut r);
    let (one, cancel) = r.app.begin_import(2);
    r.app.switch_board(second);
    let (two, keep) = r.app.begin_import(2);
    r.app.delete_board(&first);
    assert!(cancel.load(Ordering::Relaxed) && !keep.load(Ordering::Relaxed));
    let id = uid("ast");
    let (_, assets, thumbs) = storage::ensure_dirs();
    let name = format!("{id}.png");
    let mut late = arrival(&id, one, 0);
    if let WorkerMsg::ImportedAsset { asset, .. } = &mut late {
        asset.file_name = Some(name.clone());
        asset.thumb_name = Some(name.clone());
    }
    for dir in [&assets, &thumbs] {
        std::fs::write(dir.join(&name), [1]).unwrap();
    }
    tx.send(late).unwrap();
    tx.send(arrival("kept", two, 0)).unwrap();
    r.frame(vec![]);
    assert!(r.app.asset_by_id("kept").is_some() && r.app.asset_by_id(&id).is_none());
    assert!(!assets.join(&name).exists() && !thumbs.join(&name).exists());
}

#[test]
fn images_land_on_the_board_where_their_import_started() {
    let mut r = Rig::new();
    let (tx, rx) = std::sync::mpsc::channel();
    r.app.worker.rx = rx;
    let (first, second) = second_board(&mut r);
    let had = r.app.active_board().items.len();
    let (one, _) = r.app.begin_import(2);
    r.app.switch_board(second.clone());
    let (two, _) = r.app.begin_import(2);
    for m in [arrival("a", one, 0), arrival("b", two, 0), arrival("c", one, 1), arrival("late", 999, 0)] {
        tx.send(m).unwrap();
    }
    r.frame(vec![]);
    let on = |r: &Rig, id: &str| r.app.state.boards.iter().find(|b| b.id == id).unwrap().items.len();
    assert_eq!((on(&r, &first), on(&r, &second)), (had + 2, 1));
    assert_eq!(r.app.undo_stack.len(), 2, "one step for each import");
    r.app.undo();
    r.app.undo();
    assert_eq!((on(&r, &first), on(&r, &second)), (had, 0));
    assert_eq!(r.app.state.active_board_id, first);
}

#[test]
fn a_stopped_single_import_adds_nothing() {
    let mut r = Rig::new();
    let (batch, cancel) = r.app.begin_import(1);
    r.app.cancel_imports();
    assert!(cancel.load(Ordering::Relaxed) && !r.app.imports.contains_key(&batch));
    r.frame(vec![]);
    r.frame(vec![]);
    assert!(!r.app.import_active);
}

#[test]
fn moving_to_another_board_is_undone_on_both() {
    let mut r = Rig::new();
    r.app.active_board_mut().items.clear();
    let (first, second) = second_board(&mut r);
    let id = plain_box(&mut r, 0.0);
    r.app.selected = vec![id.clone()];
    r.app.move_selected_to_board("gone");
    assert_eq!(r.app.active_board().items.len(), 1, "a missing board takes nothing");
    r.app.selected = vec![id];
    r.app.move_selected_to_board(&second);
    let counts = |r: &Rig| -> Vec<usize> {
        [&first, &second].iter().map(|id| r.app.state.boards.iter().find(|b| b.id == **id).unwrap().items.len()).collect()
    };
    assert_eq!(counts(&r), [0, 1]);
    r.app.undo();
    assert_eq!(counts(&r), [1, 0]);
    r.app.redo();
    assert_eq!(counts(&r), [0, 1]);
}

#[test]
fn undo_skips_boards_that_are_gone() {
    let mut r = Rig::new();
    let (first, second) = second_board(&mut r);
    let id = plain_box(&mut r, 0.0);
    r.app.selected = vec![id];
    r.app.duplicate_selected();
    let had = r.app.active_board().items.len();
    r.app.switch_board(second.clone());
    r.app.push_undo();
    r.app.switch_board(first);
    r.app.state.boards.retain(|b| b.id != second);
    r.app.undo();
    assert_eq!(r.app.active_board().items.len(), had - 1);
}

#[test]
fn nothing_to_do_leaves_no_undo_step() {
    let mut r = Rig::new();
    r.app.active_board_mut().items.clear();
    let id = plain_box(&mut r, 0.0);
    r.app.selected = vec![id.clone()];
    r.app.ungroup_selected();
    r.app.reset_rotation_selected();
    assert!(r.app.undo_stack.is_empty());
    let corner = r.at(100.0, 80.0);
    r.click(corner);
    assert!(r.app.undo_stack.is_empty(), "a click on a handle changes nothing");
    r.app.selected = vec![id.clone()];
    r.drag(corner, corner + vec2(60.0, 60.0));
    assert!(r.item(&id).w > 110.0);
    assert_eq!(r.app.undo_stack.len(), 1);
}

#[test]
fn leaving_with_unsaved_changes_asks_first() {
    let mut r = Rig::new();
    r.app.state.settings.auto_save = false;
    r.app.schedule_view_save();
    assert!(!r.app.unsaved, "looking around is not a change");
    r.app.schedule_save();
    let ctx = r.ctx.clone();
    r.app.quit(&ctx);
    assert!(matches!(r.app.modal, Some(Modal::Quit { error: None })) && !r.app.quitting);
    r.frame(vec![]);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.modal.is_none() && r.app.unsaved && !r.app.quitting);
    r.key(Key::S, Modifiers::CTRL | Modifiers::COMMAND);
    assert!(!r.app.unsaved);
    r.app.quit(&ctx);
    assert!(r.app.quitting);
}

#[test]
fn links_open_only_web_addresses() {
    assert_eq!(web_address(" HTTPS://a.b/C ").as_deref(), Some("HTTPS://a.b/C"));
    assert!(web_address("http://a.b").is_some());
    for bad in ["file:///C:/x.exe", "C:\\x.exe", "javascript:alert(1)", "\\\\host\\x", "a.b", ""] {
        assert!(web_address(bad).is_none(), "{bad}");
    }
}

#[test]
fn looking_at_a_tiny_item_in_details_keeps_its_size_and_locked_ones_stay() {
    let mut r = Rig::new();
    let id = plain_box(&mut r, 0.0);
    let it = r.app.active_board_mut().items.iter_mut().find(|i| i.id == id).unwrap();
    (it.w, it.h) = (3.0, 2.0);
    r.app.selected = vec![id.clone()];
    r.app.inspector_open = true;
    for _ in 0..4 {
        r.frame(vec![]);
    }
    assert_eq!((r.item(&id).w, r.item(&id).h), (3.0, 2.0));
    assert!(r.app.undo_stack.is_empty());
}

pub(super) const STATES: [&str; 44] = [
    "empty", "mood", "palette", "shortcuts", "welcome", "boards", "new_board", "settings:appearance", "settings:window", "settings:keys", "settings:storage", "settings:updates",
    "settings:about", "boardmenu", "addmenu", "ctx0", "ctx1", "ctx2", "shapemenu", "swatchmenu", "crop", "lightbox", "compare", "insp0", "insp1", "insp2",
    "eyedropper", "import", "quit", "quiterr", "url", "delete", "toast", "sel1", "sel2", "seltext", "selshape", "selarrow", "clickthrough",
    "white", "whitepen", "whitemarker", "whitenote", "selink",
];

pub(super) fn posed(state: &'static str, screen: Vec2, zoom: f32) -> Rig {
    let mut r = Rig::new();
    (r.screen, r.ppp) = (screen, zoom);
    r.app.state.settings.pin_topbar = true;
    if !matches!(state, "empty" | "mood" | "white" | "whitepen" | "whitemarker") {
        let a = r.asset(64, 48);
        r.image(&a, -60.0, -40.0, 120.0, 90.0);
        r.image(&a, 90.0, -40.0, 120.0, 90.0);
    } else {
        r.app.active_board_mut().items.clear();
    }
    if matches!(state, "mood" | "shapemenu" | "swatchmenu" | "seltext" | "selshape" | "selarrow") {
        r.app.workspace = Workspace::Moodboard;
    }
    if state.starts_with("white") || state == "selink" {
        r.app.open_view(Workspace::Whiteboard);
    }
    let ids: Vec<String> = r.app.active_board().items.iter().rev().take(2).map(|i| i.id.clone()).collect();
    let ctx = r.ctx.clone();
    r.frame(vec![]);
    let low = pos2(screen.x - 20.0, screen.y - 20.0);
    match state {
        "palette" | "shortcuts" | "welcome" | "boards" | "new_board" => r.app.run_actions(&ctx, [state]),
        s if s.starts_with("settings:") => {
            r.app.modal = Some(Modal::Settings);
            r.app.fx.settings_tab = ["appearance", "window", "keys", "storage", "updates", "about"].into_iter().find(|t| s.ends_with(t)).unwrap();
        }
        "boardmenu" => r.app.popup = Some(Popup::Board),
        "addmenu" => r.app.popup = Some(Popup::Add),
        "ctx0" => r.app.popup = Some(Popup::Context { pos: low, item_id: None, world_pt: Pos2::ZERO }),
        "ctx1" | "ctx2" => {
            r.app.selected = ids[..if state == "ctx1" { 1 } else { 2 }].to_vec();
            r.app.popup = Some(Popup::Context { pos: low, item_id: Some(ids[0].clone()), world_pt: Pos2::ZERO });
        }
        "shapemenu" => r.app.popup = Some(Popup::ShapeTool { pos: pos2(50.0, screen.y - 30.0) }),
        "swatchmenu" => r.app.popup = Some(Popup::Swatch { pos: low, hex: "#112233".into() }),
        "crop" => {
            r.app.selected = vec![ids[0].clone()];
            r.app.start_crop(&ids[0]);
        }
        "lightbox" | "compare" => r.app.lightbox = Some(Lightbox { item_id: ids[0].clone(), compare: state == "compare" }),
        "insp0" => r.app.inspector_open = true,
        "insp1" | "insp2" | "sel1" | "sel2" => {
            r.app.inspector_open = state.starts_with("insp");
            r.app.selected = ids[..if state.ends_with('1') { 1 } else { 2 }].to_vec();
        }
        "seltext" | "selshape" | "selarrow" => {
            let mut it = BoardItem::new(match state { "seltext" => "text", "selshape" => "shape", _ => "arrow" }, 0.0, 0.0, 120.0, 60.0);
            it.text = Some("Some words".into());
            r.app.selected = vec![it.id.clone()];
            r.app.active_board_mut().items.push(it);
        }
        "white" => r.app.tool = Tool::Select,
        "whitemarker" => r.app.use_tool(Tool::Highlighter),
        "whitenote" => r.app.use_tool(Tool::Sticky),
        "selink" => {
            let mut it = BoardItem::new("stroke", 0.0, 0.0, 120.0, 60.0);
            it.points = vec![[0.1, 0.1], [0.9, 0.9]];
            r.app.tool = Tool::Select;
            r.app.inspector_open = true;
            r.app.selected = vec![it.id.clone()];
            r.app.active_board_mut().items.push(it);
        }
        "eyedropper" => r.app.toggle_eyedropper(),
        "import" => {
            r.app.begin_import(12);
        }
        "quit" => r.app.modal = Some(Modal::Quit { error: None }),
        "quiterr" => r.app.modal = Some(Modal::Quit { error: Some("The boards could not be written (There is not enough space on the disk. (os error 112))".into()) }),
        "url" => r.app.modal = Some(Modal::AddUrl { is_image: false, url: String::new(), title: String::new(), note: String::new(), anchor: (0.0, 0.0), wrong: None }),
        "delete" => r.app.modal = Some(Modal::DeleteBoardConfirm { board_id: "x".into(), name: "A board with quite a long name in it".into() }),
        "toast" => r.app.show_toast("Your saved boards could not be read. The damaged file is kept in your library folder.", true),
        "clickthrough" => r.app.toggle_click_through(&ctx),
        _ => {}
    }
    for _ in 0..4 {
        r.frame(vec![Event::PointerMoved(pos2(screen.x * 0.5, screen.y * 0.5))]);
    }
    r
}

#[test]
fn no_text_is_cut_off_at_any_window_size() {
    fn walk(s: &egui::Shape, clip: Rect, layer: usize, out: &mut Vec<(Rect, Rect, String, usize)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, layer, out)),
            egui::Shape::Text(t) if !t.galley.text().trim().is_empty() && t.angle == 0.0 => {
                let r = Rect::from_min_size(t.pos + t.galley.mesh_bounds.min.to_vec2(), t.galley.mesh_bounds.size());
                out.push((r, clip, t.galley.text().replace('\n', " "), layer));
            }
            _ => {}
        }
    }
    let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for screen in [
        vec2(320.0, 240.0),
        vec2(320.0, 700.0),
        vec2(420.0, 320.0),
        vec2(600.0, 400.0),
        vec2(853.0, 480.0),
        vec2(960.0, 540.0),
        vec2(1080.0, 720.0),
        vec2(1920.0, 1080.0),
        vec2(3440.0, 1440.0),
        vec2(1400.0, 240.0),
    ] {
        for state in STATES {
            let mut r = posed(state, screen, 1.0);
            r.time += 0.4;
            let full = r.raw(vec![]);
            let all = Rect::from_min_size(Pos2::ZERO, screen);
            let mut texts = Vec::new();
            full.shapes.iter().enumerate().for_each(|(n, s)| walk(&s.shape, s.clip_rect, n, &mut texts));
            for (rect, clip, text, _) in &texts {
                let clip = *clip;
                let name: String = text.chars().take(38).collect();
                let size = format!("{}x{}", screen.x, screen.y);
                let sideways = rect.left() < clip.left() - 1.0 || rect.right() > clip.right() + 1.0;
                let off = !all.expand(1.0).contains_rect(*rect);
                let shown = rect.intersects(clip);
                if shown && sideways {
                    seen.entry(format!("CUT  {state}: {name}")).or_default().push(format!("{size} by {:.0}", (rect.right() - clip.right()).max(clip.left() - rect.left())));
                } else if off && !shown && clip.width() > 0.0 && all.contains_rect(clip) {
                    continue;
                } else if off && clip.contains_rect(*rect) {
                    seen.entry(format!("OFF  {state}: {name}")).or_default().push(size);
                }
            }
        }
    }
    assert!(seen.is_empty(), "{seen:#?}");
}

#[test]
fn a_dropped_picture_without_a_file_lands_on_the_board() {
    let mut r = Rig::new();
    let mut webp = Cursor::new(Vec::new());
    image::RgbaImage::new(30, 20).write_to(&mut webp, image::ImageFormat::WebP).unwrap();
    let at = pos2(500.0, 420.0);
    let world = r.app.screen_to_world(at);
    let mut input = RawInput { events: vec![Event::PointerMoved(at)], ..Default::default() };
    input.dropped_files.push(egui::DroppedFile { name: "cat.jfif".into(), bytes: Some(webp.into_inner().into()), ..Default::default() });
    let app = &mut r.app;
    let _ = r.ctx.run(input, |ctx| app.ui(ctx));
    r.wait("the picture", |a| !a.active_board().items.is_empty() && a.imports.is_empty());
    let it = r.app.active_board().items[0].clone();
    assert!(close(it.x + it.w * 0.5, world.x), "{} is not at {}", it.x + it.w * 0.5, world.x);
    let asset = r.app.state.assets.iter().find(|a| Some(&a.id) == it.asset_id.as_ref()).unwrap();
    assert_eq!((asset.name.as_str(), asset.width, asset.height), ("cat", 30, 20));
    assert!(asset.file_name.as_ref().unwrap().ends_with(".webp"));
}

#[test]
fn keys_match_photoshop_and_illustrator() {
    let table = [
        ("t_select", "V"), ("t_brush", "B"), ("t_eraser", "E"), ("eyedropper", "I"), ("crop", "C"), ("t_section", "K"),
        ("t_text", "T"), ("t_shape_group", "U"), ("t_rect", "M"), ("t_ellipse", "L"), ("t_line", "\\"), ("t_pan", "H"),
        ("t_zoom", "Z"), ("ink_swap", "X"), ("ink_default", "D"), ("ink_smaller", "["), ("ink_larger", "]"),
        ("full_screen", "F"), ("panels", "Tab"), ("dup", "Ctrl+J"), ("deselect", "Ctrl+D"), ("group", "Ctrl+G"),
        ("front", "Ctrl+Shift+]"), ("forward", "Ctrl+]"), ("backward", "Ctrl+["), ("back", "Ctrl+Shift+["),
        ("lock", "Ctrl+2"), ("unlock_all", "Ctrl+Alt+2"), ("fit_all", "Ctrl+0"), ("zoom_100", "Ctrl+1"), ("settings", "Ctrl+K"),
        ("palette", "Ctrl+F"), ("import", "Ctrl+Shift+P"), ("export", "Ctrl+Alt+S"), ("picture", "Ctrl+Alt+Shift+W"),
        ("redo", "Ctrl+Shift+Z"), ("gray", "Ctrl+Shift+U"),
    ];
    for (id, key) in table {
        assert_eq!(action(id).id, id);
        assert_eq!(keys(id).as_deref().map(|k| k.replace("Cmd", "Ctrl").replace("Option", "Alt")).as_deref(), Some(key), "{id}");
    }
}

#[test]
fn every_key_does_one_thing_in_every_view() {
    let all = |on: bool| if on { [false, true].to_vec() } else { vec![false] };
    for view in [Workspace::Reference, Workspace::Moodboard, Workspace::Whiteboard] {
        for key in Key::ALL {
            for (ctrl, alt, shift) in all(true).into_iter().flat_map(|c| all(true).into_iter().flat_map(move |a| [(c, a, false), (c, a, true)])) {
                let mods = Modifiers { ctrl, alt, shift, command: ctrl, ..Default::default() };
                let ctx = egui::Context::default();
                let event = Event::Key { key: *key, physical_key: None, pressed: true, repeat: false, modifiers: mods };
                let mut hits = Vec::new();
                let _ = ctx.run(RawInput { events: vec![event], modifiers: mods, ..Default::default() }, |c| hits = commands::pressed(c, view));
                assert!(hits.len() < 2, "{key:?} {mods:?}: {hits:?}");
            }
        }
    }
}

fn swatches(r: &mut Rig, at: &[(f32, f32)]) -> Vec<String> {
    r.app.active_board_mut().items.clear();
    r.app.state.settings.snap_enabled = false;
    let items: Vec<BoardItem> =
        at.iter().enumerate().map(|(z, a)| BoardItem { z: z as i32, ..BoardItem::new("swatch", a.0, a.1, 100.0, 80.0) }).collect();
    r.app.active_board_mut().items = items.clone();
    items.into_iter().map(|i| i.id).collect()
}

#[test]
fn alt_drag_leaves_the_original_and_moves_a_copy() {
    let mut r = Rig::new();
    let id = swatches(&mut r, &[(0.0, 0.0)]);
    let from = r.at(50.0, 40.0);
    r.mods = Modifiers::ALT;
    r.drag(from, from + vec2(150.0, 60.0));
    r.mods = Modifiers::NONE;
    let items = r.app.active_board().items.clone();
    assert_eq!((items.len(), items[0].x, items[0].y), (2, 0.0, 0.0));
    assert!((items[1].x - 150.0).abs() < 1.0 && r.app.selected == vec![items[1].id.clone()]);
    assert_eq!(r.app.undo_stack.len(), 1);
    r.app.undo();
    assert_eq!(r.app.active_board().items.len(), 1);
    assert_eq!(r.app.active_board().items[0].id, id[0]);
}

#[test]
fn shift_keeps_a_move_straight_and_alt_resizes_from_the_center() {
    let mut r = Rig::new();
    let id = swatches(&mut r, &[(0.0, 0.0)]);
    let from = r.at(50.0, 40.0);
    r.hover(from);
    r.button(from, PointerButton::Primary, true);
    r.mods = Modifiers::SHIFT;
    for k in 1..=5 {
        r.frame(vec![Event::PointerMoved(from + vec2(30.0, 4.0) * k as f32)]);
    }
    r.button(from + vec2(150.0, 20.0), PointerButton::Primary, false);
    r.mods = Modifiers::NONE;
    let it = r.item(&id[0]);
    assert!(it.y == 0.0 && (it.x - 150.0).abs() < 2.0, "{} {}", it.x, it.y);

    r.settle();
    let edge = r.at(it.x + 100.0, 40.0);
    r.mods = Modifiers::ALT;
    r.drag(edge, edge + vec2(30.0, 0.0));
    r.mods = Modifiers::NONE;
    let wide = r.item(&id[0]);
    assert_eq!((wide.w, wide.x + wide.w * 0.5), (160.0, it.x + 50.0));
}

#[test]
fn order_keys_move_one_step_or_all_the_way() {
    let mut r = Rig::new();
    let id = swatches(&mut r, &[(0.0, 0.0), (200.0, 0.0), (400.0, 0.0), (600.0, 0.0)]);
    let order = |r: &Rig| {
        let mut v = r.app.active_board().items.clone();
        v.sort_by_key(|i| i.z);
        v.iter().map(|i| id.iter().position(|d| *d == i.id).unwrap()).collect::<Vec<_>>()
    };
    r.app.selected = vec![id[0].clone()];
    let ctrl = Modifiers::CTRL;
    r.key(Key::CloseBracket, ctrl);
    assert_eq!(order(&r), [1, 0, 2, 3]);
    r.key(Key::CloseBracket, ctrl | Modifiers::SHIFT);
    assert_eq!(order(&r), [1, 2, 3, 0]);
    r.app.selected = vec![id[3].clone(), id[0].clone()];
    r.key(Key::OpenBracket, ctrl);
    assert_eq!(order(&r), [1, 3, 0, 2]);
    r.key(Key::OpenCurlyBracket, ctrl | Modifiers::SHIFT);
    assert_eq!(order(&r), [3, 0, 1, 2]);
}

#[test]
fn unlock_all_and_paste_in_place() {
    let mut r = Rig::new();
    let id = swatches(&mut r, &[(0.0, 0.0), (900.0, 700.0)]);
    r.app.selected = vec![id[1].clone()];
    r.key(Key::Num2, Modifiers::CTRL);
    assert!(r.item(&id[1]).locked);
    r.key(Key::Num2, Modifiers::CTRL | Modifiers::ALT);
    assert!(!r.item(&id[1]).locked);
    r.app.copy_selected();
    r.mods = Modifiers::CTRL | Modifiers::SHIFT | Modifiers::COMMAND;
    r.frame(vec![Event::Paste("x".into())]);
    r.mods = Modifiers::NONE;
    let new = r.item(&r.app.selected[0].clone());
    assert!(new.id != id[1] && (new.x, new.y) == (900.0, 700.0));
}

#[test]
fn tab_hides_the_panels_and_there_is_always_a_way_back() {
    let mut r = Rig::new();
    r.app.state.settings.pin_topbar = true;
    r.app.inspector_open = true;
    r.key(Key::Num2, Modifiers::NONE);
    r.settle();
    r.app.launch_peek_until = Instant::now() + Duration::from_secs(2);
    r.frame(vec![Event::PointerMoved(pos2(100.0, 4.0))]);
    r.key(Key::Tab, Modifiers::NONE);
    assert!(r.app.panels_hidden && !r.app.topbar_visible);
    r.settle();
    assert!(r.app.panels_hidden && !r.app.topbar_visible);
    assert!(r.app.canvas_rect.width() == SCREEN.x && r.ctx.memory(|m| m.focused()).is_none());
    r.key(Key::Tab, Modifiers::NONE);
    r.settle();
    assert!(!r.app.panels_hidden && r.app.topbar_visible && r.app.canvas_rect.width() < SCREEN.x);
    for back in [Key::Escape, Key::F7] {
        r.key(Key::Tab, Modifiers::NONE);
        r.app.selected.clear();
        r.key(back, Modifiers::NONE);
        assert!(!r.app.panels_hidden && r.app.inspector_open, "{back:?}");
    }
}

#[test]
fn f_fills_the_screen_and_escape_leaves() {
    let mut r = Rig::new();
    r.key(Key::F, Modifiers::NONE);
    assert!(r.app.full_screen);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(!r.app.full_screen);
}

#[test]
fn the_zoom_tool_clicks_and_scrubs_in_every_view() {
    for view in [Key::Num1, Key::Num2, Key::Num3] {
        let mut r = Rig::new();
        swatches(&mut r, &[(0.0, 0.0)]);
        r.key(view, Modifiers::NONE);
        r.key(Key::Z, Modifiers::NONE);
        let at = pos2(600.0, 400.0);
        let under = r.app.screen_to_world(at);
        r.click(at);
        r.settle();
        assert!((r.app.vp.zoom - 1.5).abs() < 0.01, "{}", r.app.vp.zoom);
        assert!(r.app.screen_to_world(at).distance(under) < 0.5);
        r.mods = Modifiers::ALT;
        r.click(at);
        r.mods = Modifiers::NONE;
        r.settle();
        assert!((r.app.vp.zoom - 1.0).abs() < 0.01);
        r.drag(at, at + vec2(100.0, 0.0));
        r.settle();
        assert!(r.app.vp.zoom > 2.0 && r.app.active_board().items.len() == 1 && r.app.undo_stack.is_empty());
    }
}

#[test]
fn l_draws_an_ellipse_and_shift_u_goes_round_the_shapes() {
    let mut r = Rig::new();
    r.key(Key::Num3, Modifiers::NONE);
    r.key(Key::L, Modifiers::NONE);
    r.drag(pos2(400.0, 300.0), pos2(600.0, 400.0));
    assert_eq!(last(&r).shape_kind.as_deref(), Some("circle"));
    let mut seen = Vec::new();
    for _ in 0..4 {
        r.key(Key::U, Modifiers::SHIFT);
        seen.push(r.app.tool);
    }
    assert_eq!(seen, [Tool::Separator, Tool::Arrow, Tool::Shape, Tool::Ellipse]);
}

#[test]
fn full_screen_keeps_the_middle_of_the_board_in_the_middle() {
    let mut r = Rig::new();
    r.settle();
    let middle = |r: &Rig| r.app.screen_to_world(r.screen.to_pos2() * 0.5);
    let was = middle(&r);
    r.key(Key::F, Modifiers::NONE);
    r.screen = SCREEN + vec2(700.0, 280.0);
    r.settle();
    assert!(middle(&r).distance(was) < 0.5, "{was:?} {:?}", middle(&r));
}

#[test]
fn old_lists_nobody_shows_stay_in_the_file() {
    let old = r##"{"collections":[{"id":"c","name":"Mine"}],"palettes":[{"id":"p","colors":["#112233"]}],"_v12Clean":true}"##;
    let state: crate::model::AppState = serde_json::from_str(old).unwrap();
    let new = serde_json::to_string(&state).unwrap();
    assert!(new.contains("Mine") && new.contains("#112233") && !new.contains("_v12Clean"));
}

#[test]
fn a_wrong_address_is_explained_under_its_field() {
    use super::overlays::address_problem;
    for good in ["https://example.com/photo.jpg", " example.com ", "http://localhost:3000/a", "example.com/a?b=c.d"] {
        assert_eq!(address_problem(good), None, "{good}");
    }
    for bad in ["", "  ", "photo", "two words.com", "file:///C:/a.jpg", "https://", "https://photo"] {
        assert!(address_problem(bad).is_some(), "{bad}");
    }

    let mut r = Rig::new();
    let items = r.app.active_board().items.len();
    r.app.modal = Some(Modal::AddUrl { is_image: false, url: String::new(), title: String::new(), note: String::new(), anchor: (0.0, 0.0), wrong: None });
    r.frame(vec![]);
    r.frame(vec![]);
    r.key(Key::Enter, Modifiers::NONE);
    assert!(matches!(r.app.modal, Some(Modal::AddUrl { wrong: Some(_), .. })), "the dialog stays and says why");
    r.frame(vec![Event::Text("example.com".into())]);
    assert!(matches!(r.app.modal, Some(Modal::AddUrl { wrong: None, .. })), "typing takes the message away");
    r.key(Key::Enter, Modifiers::NONE);
    assert!(r.app.modal.is_none());
    assert_eq!(r.app.active_board().items.len(), items + 1);
}

#[test]
fn a_failed_save_says_what_to_do() {
    use super::overlays::save_trouble;
    assert!(save_trouble("could not write (There is not enough space on the disk. (os error 112))").contains("full"));
    assert!(save_trouble("could not write (Access is denied. (os error 5))").contains("permissions"));
    assert!(save_trouble("something else (os error 55)").contains("could not be saved"));
}

#[test]
fn the_pages_of_settings_keep_one_place() {
    fn find(s: &egui::Shape, word: &str) -> Option<Pos2> {
        match s {
            egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, word)),
            egui::Shape::Text(t) if t.galley.text() == word => Some(t.pos),
            _ => None,
        }
    }
    for screen in [vec2(1200.0, 800.0), vec2(420.0, 640.0)] {
        let mut r = Rig::new();
        r.screen = screen;
        r.app.modal = Some(Modal::Settings);
        let mut first = None;
        for tab in ["appearance", "window", "keys", "storage", "updates", "about"] {
            r.app.fx.show_tab(tab);
            r.settle();
            let shapes = r.raw(vec![]).shapes;
            let at = ["Settings", "Storage"].map(|w| shapes.iter().find_map(|s| find(&s.shape, w)).unwrap_or_else(|| panic!("{w} on {tab}")));
            assert_eq!(*first.get_or_insert(at), at, "{tab} at {screen}");
        }
    }
}

#[test]
fn every_ink_and_button_can_be_read() {
    use crate::theme::tests::contrast;
    let mut bad = Vec::new();
    let mut check = |what: String, fg: Color32, bg: Color32, min: f32| {
        let k = contrast(bg.blend(fg), bg);
        if k < min {
            bad.push(format!("{what}: {k:.2} < {min}"));
        }
    };
    for (id, name, bg) in PS_BACKGROUNDS {
        let tone = Tone::of(id);
        for (ink, min) in ink::INKS.iter().zip([7.0, 4.5, 2.1]) {
            check(format!("{} on {name}", ink[tone as usize]), parse_hex(ink[tone as usize]).unwrap(), *bg, if tone.light() || min < 7.0 { min } else { 6.0 });
        }
        let frame = bg.blend(if tone.light() { Color32::from_black_alpha(10) } else { crate::theme::veil(255, 14) });
        check(format!("quiet words in a frame on {name}"), tone.quiet(), frame, 4.5);
        for t in crate::theme::THEMES {
            check(format!("{} marks on {name}", t.id), canvas::accent_on(t, id), *bg, 3.0);
        }
    }
    for v in 0..=255u8 {
        for c in [Color32::from_gray(v), Color32::from_rgb(v, 0x91, 0xE6), Color32::from_rgb(0xE0, v, 0x40), Color32::from_rgb(0x20, 0xA0, v)] {
            check(format!("code on {c:?}"), on_color(c), c, 4.5);
        }
    }
    for t in crate::theme::THEMES {
        crate::theme::set(*t);
        for (look, name) in [(overlays::Look::Plain, "plain"), (overlays::Look::Primary, "primary"), (overlays::Look::Danger, "danger"), (overlays::Look::Quiet, "quiet")] {
            for h in [0.0, 0.5, 1.0] {
                let (fill, fg) = overlays::look_colors(look, h);
                check(format!("{} {name} button, hover {h}", t.id), fg, t.elevated.blend(fill), 4.5);
            }
        }
        check(format!("{} edge of a colour dot", t.id), t.text_muted, t.elevated, 3.0);
    }
    crate::theme::set(crate::theme::THEMES[0]);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn palette_codes_can_be_read_on_every_color() {
    fn walk(s: &egui::Shape, out: &mut Vec<(String, Color32)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => out.push((t.galley.text().into(), t.galley.job.sections[0].format.color)),
            _ => {}
        }
    }
    let mut r = Rig::new();
    r.app.active_board_mut().items.clear();
    let mut it = BoardItem::new("palette", 0.0, 0.0, 200.0, 80.0);
    it.colors = Some(vec!["#F5F0E0".into(), "#101010".into()]);
    r.app.active_board_mut().items.push(it);
    r.frame(vec![]);
    let mut texts = Vec::new();
    r.raw(vec![]).shapes.iter().for_each(|s| walk(&s.shape, &mut texts));
    let ink = |code: &str| texts.iter().find(|t| t.0 == code).map(|t| t.1);
    assert_eq!(ink("#F5F0E0"), Some(Color32::BLACK));
    assert_eq!(ink("#101010"), Some(Color32::WHITE));
}

#[test]
fn the_view_switch_lights_up_with_its_thumb() {
    fn walk(s: &egui::Shape, out: &mut Vec<(String, Color32)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) if t.pos.y < 40.0 => out.push((t.galley.text().into(), t.fallback_color)),
            _ => {}
        }
    }
    let words = |r: &mut Rig, dt: f64| {
        r.time += dt;
        let mut out = Vec::new();
        r.raw(vec![]).shapes.iter().for_each(|s| walk(&s.shape, &mut out));
        ["Reference", "Moodboard", "Whiteboard"].map(|w| out.iter().find(|t| t.0 == w).unwrap_or_else(|| panic!("{w}")).1)
    };
    for (motion, quick) in [("full", false), ("subtle", false), ("off", true)] {
        let mut r = Rig::new();
        r.screen = vec2(1400.0, 800.0);
        r.app.state.settings.pin_topbar = true;
        r.app.state.settings.motion = motion.into();
        r.settle();
        let (dim, lit) = (th().faint(0.0), th().text);
        assert_eq!(words(&mut r, 0.016), [lit, dim, dim], "{motion}");

        r.app.open_view(Workspace::Whiteboard);
        let mut last = words(&mut r, 0.016);
        if quick {
            assert_eq!(last, [dim, dim, lit]);
            continue;
        }
        let mut passed = false;
        for _ in 0..30 {
            let now = words(&mut r, 0.016);
            assert!(now[0].r() <= last[0].r() && now[2].r() >= last[2].r(), "{motion}: one goes down, the other up");
            passed |= now[1] != dim;
            last = now;
        }
        assert_eq!(last, [dim, dim, lit], "{motion}: at rest within half a second");
        assert_eq!(passed, motion == "full", "{motion}: only a thumb that travels lights the one between");

        r.app.open_view(Workspace::Reference);
        for _ in 0..5 {
            words(&mut r, 0.016);
        }
        r.app.open_view(Workspace::Moodboard);
        for _ in 0..40 {
            last = words(&mut r, 0.016);
        }
        assert_eq!(last, [dim, lit, dim], "{motion}");
    }
}

#[test]
fn tab_restores_both_bars_even_when_unpinned() {
    let mut r = Rig::new();
    r.key(Key::Num2, Modifiers::NONE);
    r.app.state.settings.pin_topbar = false;
    r.frame(vec![Event::PointerMoved(pos2(300.0, 300.0))]);
    r.key(Key::Tab, Modifiers::NONE);
    assert!(r.app.panels_hidden && !r.app.topbar_visible);
    r.key(Key::Tab, Modifiers::NONE);
    assert!(!r.app.panels_hidden && r.app.topbar_visible);
    assert!(!r.app.state.settings.pin_topbar);
}

#[test]
fn autosave_reloads_idle_edit() {
    // a separate process gives this test its own board folder
    if std::env::var_os("REFBOARD_AUTOSAVE_TEST_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "app::tests::autosave_reloads_idle_edit", "--nocapture"])
            .env("REFBOARD_AUTOSAVE_TEST_CHILD", "1")
            .output().unwrap();
        let log = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && log.contains("1 passed"), "{log} {}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    let mut r = Rig::new();
    r.app.state.settings.auto_save = true;
    r.settle();
    let id = r.app.state.active_board_id.clone();
    r.app.rename_board(&id, "First edit");
    r.app.rename_board(&id, "Last edit");
    r.frame(vec![]);
    assert!(r.sleep() <= Duration::from_millis(350));
    std::thread::sleep(Duration::from_millis(370));
    r.wait("idle save", |a| a.pending_save.is_none() && a.save_dirty_at.is_none());
    assert!(!r.app.unsaved);
    r.app.state.settings.auto_save = false;
    r.app.rename_board(&id, "Manual edit");
    r.frame(vec![]);
    assert!(r.app.unsaved && r.app.save_dirty_at.is_none());
    let (saved, _) = storage::load_state();
    assert_eq!(saved.boards.iter().find(|b| b.id == id).unwrap().name, "Last edit");
}

#[test]
fn only_the_current_save_can_report_a_failure() {
    let mut r = Rig::new();
    let (tx, rx) = std::sync::mpsc::channel();
    r.app.worker.rx = rx;
    r.app.pending_save = Some(12);
    r.app.unsaved = false;
    tx.send(WorkerMsg::StateSaved(11, Err("old error".into()))).unwrap();
    r.frame(vec![]);
    assert_eq!(r.app.pending_save, Some(12));
    assert!(!r.app.unsaved);
    tx.send(WorkerMsg::StateSaved(12, Err("Access is denied. (os error 5)".into()))).unwrap();
    r.frame(vec![]);
    assert!(r.app.pending_save.is_none() && r.app.unsaved);
    assert!(r.app.toast.as_ref().is_some_and(|t| t.1 && t.0.contains("permissions")));
    r.app.quit(&r.ctx);
    assert!(matches!(r.app.modal, Some(Modal::Quit { .. })));
}
