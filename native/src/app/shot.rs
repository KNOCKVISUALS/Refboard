use super::extras::rotated_size;
use super::*;
use crate::picture::{self, Shot};

const PX_PER_UNIT: f32 = 2.0;
const MAX_SIDE: u32 = 8192;
const MAX_AREA: u64 = 40_000_000;
const MARGIN: f32 = 24.0;
const MARGIN_PT: f32 = 28.0;
const FOLDED: f32 = 24.0;

fn visible(items: &[BoardItem], order: Vec<usize>, only: Option<&[String]>) -> Vec<BoardItem> {
    let folded: Vec<Rect> =
        items.iter().filter(|i| i.r#type == "section" && i.collapsed).map(extras::item_rect).collect();
    order
        .into_iter()
        .map(|n| &items[n])
        .filter(|i| only.is_none_or(|o| o.contains(&i.id)))
        .filter(|i| i.r#type == "section" || !folded.iter().any(|r| r.contains(extras::item_rect(i).center())))
        .cloned()
        .collect()
}

fn covered(shown: &[BoardItem], all: &[BoardItem], zoom: f32) -> Rect {
    let mut b = Rect::NOTHING;
    for i in shown {
        let r = extras::item_rect(i);
        b = b.union(match i.r#type.as_str() {
            "arrow" => {
                let (from, _, to, _) = arrow_endpoints_world(all, i);
                let label = i.text.as_deref().map_or(0, |t| t.trim().chars().count()) as f32;
                let mid = Rect::from_center_size(from.lerp(to, 0.5), vec2(label * 7.0, 20.0) / zoom);
                let line = Rect::from_two_pos(from, to);
                if label > 0.0 { line.union(mid) } else { line }
            }
            "section" if i.collapsed => Rect::from_min_size(r.min, vec2(r.width(), FOLDED / zoom)),
            _ => Rect::from_center_size(r.center(), rotated_size(i)),
        });
    }
    b
}

fn frame(shown: &[BoardItem], all: &[BoardItem], ppp: f32, max_side: u32, max_area: u64) -> Option<(f32, Rect, [u32; 2])> {
    let mut zoom = PX_PER_UNIT / ppp;
    for _ in 0..200 {
        let b = covered(shown, all, zoom);
        if !b.is_finite() || b.width() < 0.0 || b.height() < 0.0 {
            return None;
        }
        let pad = (MARGIN * zoom).max(MARGIN_PT);
        let px = (b.size() * zoom + Vec2::splat(pad * 2.0)) * ppp;
        let (w, h) = (px.x.ceil().max(1.0) as f64, px.y.ceil().max(1.0) as f64);
        let over = (w / max_side.max(1) as f64).max(h / max_side.max(1) as f64).max((w * h / max_area.max(1) as f64).sqrt());
        if over <= 1.0 {
            return Some((zoom, b.expand(pad / zoom), [w as u32, h as u32]));
        }
        zoom *= (0.995 / over) as f32;
    }
    None
}

fn sheets(items: &[BoardItem]) -> Vec<Vec<String>> {
    let mut blocks: Vec<(Rect, Vec<String>)> = Vec::new();
    for item in items {
        let mut r = covered(std::slice::from_ref(item), items, 1.);
        let mut ids = vec![item.id.clone()];
        while let Some(j) = blocks.iter().position(|(b, _)| b.intersects(r) && b.intersect(r).area() > 0.) {
            let (b, more) = blocks.swap_remove(j);
            r = r.union(b);
            ids.extend(more);
        }
        blocks.push((r, ids));
    }
    blocks.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()).then(a.0.left().total_cmp(&b.0.left())));
    let mut pages: Vec<(Rect, Vec<String>)> = vec![];
    for (r, ids) in blocks {
        if let Some((b, list)) = pages.iter_mut().find(|(b, _)| {
            let u = b.union(r);
            u.width() <= 1120. && u.height() <= 740.
        }) {
            *b = b.union(r);
            list.extend(ids);
        } else {
            pages.push((r, ids))
        }
    }
    pages.into_iter().map(|(_, ids)| ids).collect()
}

impl RefboardApp {
    fn print_items(&self, only: Option<&[String]>) -> Vec<BoardItem> {
        self.paint_order()
            .into_iter()
            .map(|n| &self.active_board().items[n])
            .filter(|i| only.is_none_or(|ids| ids.contains(&i.id)))
            .map(|i| {
                let mut item = i.clone();
                item.collapsed = false;
                item
            })
            .collect()
    }

    pub(super) fn pages_dialog(&mut self) {
        if let Some(mut path) = rfd::FileDialog::new()
            .add_filter("Landscape A4 PDF", &["pdf"])
            .add_filter("Landscape A4 PNG", &["png"])
            .add_filter("Landscape A4 JPG", &["jpg", "jpeg"])
            .set_file_name(self.board_file_name())
            .save_file()
        {
            if !path.extension().is_some_and(|e| ["pdf", "jpg", "jpeg", "png"].iter().any(|s| e.eq_ignore_ascii_case(s))) {
                path.as_mut_os_string().push(".pdf");
            }
            self.commit_crop();
            self.finish_edit();
            self.pages = true;
            self.picture_to = Some((path, 1));
            self.show_toast("Preparing A4 pages…", false);
            self.ctx.request_repaint();
        }
    }

    pub(super) fn save_picture_dialog(&mut self) {
        let name = self.board_file_name();
        let picked = rfd::FileDialog::new()
            .add_filter("PNG picture", &["png"])
            .add_filter("JPG picture", &["jpg", "jpeg"])
            .set_file_name(format!("{name}.png"))
            .save_file();
        if let Some(path) = picked {
            self.save_picture_to(path);
        }
    }

    pub(super) fn save_picture_to(&mut self, path: PathBuf) {
        self.commit_crop();
        self.finish_edit();
        let known = path.extension().is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|k| e.eq_ignore_ascii_case(k)));
        let path = if known {
            path
        } else {
            let mut s = path.into_os_string();
            s.push(".png");
            s.into()
        };
        self.show_toast("Saving picture…", false);
        self.pages = false;
        self.picture_to = Some((path, 1));
        self.ctx.request_repaint();
    }

    pub(super) fn tick_picture(&mut self, ctx: &egui::Context) {
        let Some((path, wait)) = self.picture_to.take() else { return };
        if wait > 0 {
            if self.active_board().items.iter().any(lined::is_lined) {
                lined::load_font(ctx);
            }
            self.picture_to = Some((path, wait - 1));
            ctx.request_repaint();
            return;
        }
        if self.pages {
            let shown = self.print_items(None);
            let mut atlas = None;
            let pages = sheets(&shown)
                .iter()
                .map(|ids| {
                    let mut page = self.shoot(ctx, Some(ids), MAX_SIDE, MAX_AREA)?;
                    if let Some(previous) = &atlas {
                        if page.font.as_ref() == std::sync::Arc::as_ref(previous) {
                            page.font = previous.clone();
                        }
                    }
                    atlas = Some(page.font.clone());
                    Some(page)
                })
                .collect::<Option<Vec<_>>>();
            self.pages = false;
            if let Some(pages) = pages.filter(|p| !p.is_empty()) {
                self.worker.picture(picture::Job::Pages(pages), picture::To::File(path));
            } else {
                self.show_toast("No printable items. Check the board.", true)
            }
            return;
        }
        match self.shoot(ctx, None, MAX_SIDE, MAX_AREA) {
            Some(shot) => {
                self.worker.picture(picture::Job::Board(Box::new(shot)), picture::To::File(path));
            }
            None => self.show_toast("There is nothing on this board to export", true),
        }
    }

    pub(super) fn shoot(&mut self, ctx: &egui::Context, only: Option<&[String]>, max_side: u32, max_area: u64) -> Option<Shot> {
        let ppp = ctx.pixels_per_point();
        let mut shown = if self.pages && only.is_some() {
            self.print_items(only)
        } else {
            visible(&self.active_board().items, self.paint_order(), only)
        };
        let (zoom, area, size) = if self.pages && only.is_some() {
            let mut z = 2. / ppp;
            for _ in 0..8 {
                let b = covered(&shown, &self.active_board().items, z);
                if !b.is_finite() {
                    return None;
                }
                z = z.min(2300. / (b.width().max(1.) * ppp)).min(1520. / (b.height().max(1.) * ppp));
            }
            let center = covered(&shown, &self.active_board().items, z).center();
            (z, Rect::from_min_size(center - vec2(1240., 825.) / (ppp * z), Vec2::ZERO), [2480, 1754])
        } else {
            frame(&shown, &self.active_board().items, ppp, max_side, max_area)?
        };

        let mut files = Vec::new();
        let mut ids = HashMap::new();
        for i in &mut shown {
            i.locked = false;
            let Some(a) = i.asset_id.as_deref().filter(|a| i.r#type == "image" && !ids.contains_key(*a)) else { continue };
            if let Some(asset) = self.asset_by_id(a) {
                ids.insert(a.to_string(), files.len() as u64);
                files.push(asset.file_name.clone());
            }
        }

        let view = Rect::from_min_size(Pos2::ZERO, vec2(size[0] as f32, size[1] as f32) / ppp);
        let vp = Viewport { x: -area.left() * zoom, y: -area.top() * zoom, zoom };
        let was = (
            std::mem::replace(&mut self.vp, vp),
            std::mem::replace(&mut self.canvas_rect, view),
            self.hovered_id.take(),
            std::mem::take(&mut self.peels),
            self.gray.take(),
            self.interaction.take(),
            self.picture_ids.replace(ids),
        );
        let bg_id = self.active_board().background.clone();
        let light = is_light_bg(&bg_id);
        let layer = LayerId::new(Order::Background, Id::new("picture_layer"));
        let p = Painter::new(ctx.clone(), layer, view);
        for i in &shown {
            self.paint_item(&p, i, light);
        }
        if self.pages && only.is_some() {
            let right = pos2(2410. / ppp, 1685. / ppp);
            if light {
                p.rect_filled(Rect::from_min_max(right - vec2(280., 42.) / ppp, right + vec2(26., 42.) / ppp), 12., Color32::from_gray(56));
            }
            crate::brand::watermark(&p, right, 36. / ppp);
        }
        (self.vp, self.canvas_rect, self.hovered_id, self.peels, self.gray, self.interaction, self.picture_ids) = was;

        let shapes = ctx.graphics_mut(|g| std::mem::take(g.entry(layer)));
        let parts = ctx
            .tessellate(shapes.all_entries().cloned().collect(), ppp)
            .into_iter()
            .filter_map(|c| match c.primitive {
                egui::epaint::Primitive::Mesh(m) => Some((c.clip_rect, m)),
                egui::epaint::Primitive::Callback(_) => None,
            })
            .collect();
        let glyphs = ctx.fonts(|f| f.image());
        let font = egui::ColorImage { size: glyphs.size, pixels: glyphs.srgba_pixels(None).collect() };
        Some(Shot { size, ppp, bg: bg_color(&bg_id), gray: self.active_board().grayscale, parts, font: font.into(), files })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::*;

    const PAD: f32 = 2.0 * MARGIN_PT;

    fn shoot(r: &mut Rig, only: Option<&[String]>, side: u32, area: u64) -> Option<Shot> {
        let ctx = r.ctx.clone();
        let mut out = None;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            out = r.app.shoot(ctx, only, side, area);
            let left = ctx.graphics_mut(|g| g.entry(LayerId::new(Order::Background, Id::new("picture_layer"))).is_empty());
            assert!(left, "nothing of the picture reaches the screen");
        });
        out
    }

    fn whole(r: &mut Rig) -> Shot {
        shoot(r, None, MAX_SIDE, MAX_AREA).unwrap()
    }

    fn put(r: &mut Rig, kind: &str, x: f32, y: f32, w: f32, h: f32) -> usize {
        let items = &mut r.app.active_board_mut().items;
        items.push(BoardItem::new(kind, x, y, w, h));
        items.len() - 1
    }

    fn empty() -> Rig {
        let mut r = Rig::new();
        r.app.active_board_mut().items.clear();
        r
    }

    fn size(w: f32, h: f32) -> [u32; 2] {
        let pad = (MARGIN * 2.0).max(MARGIN_PT) * 2.0;
        [(w * 2.0 + pad).ceil() as u32, (h * 2.0 + pad).ceil() as u32]
    }

    fn painted(s: &Shot) -> Rect {
        s.parts.iter().fold(Rect::NOTHING, |b, (_, m)| b.union(m.calc_bounds()))
    }

    #[test]
    fn a_picture_can_be_larger_than_the_window() {
        let mut r = empty();
        put(&mut r, "swatch", 0.0, 0.0, 100.0, 100.0);
        put(&mut r, "swatch", 2000.0, 1500.0, 100.0, 100.0);
        let s = whole(&mut r);
        let all = Rect::from_min_size(Pos2::ZERO, vec2(s.size[0] as f32, s.size[1] as f32));
        assert!(all.width() > 4000.0);
        assert!(s.parts.iter().any(|(clip, m)| clip.contains_rect(m.calc_bounds()) && m.calc_bounds().right() > 4000.0));
    }

    #[test]
    fn a_picture_leaves_the_screen_as_it_was() {
        let mut r = empty();
        let a = r.asset(64, 48);
        let id = r.image(&a, 0.0, 0.0, 200.0, 150.0);
        put(&mut r, "sticky", 220.0, 0.0, 200.0, 200.0);
        r.app.active_board_mut().items[0].locked = true;
        r.app.vp = Viewport { x: 12.0, y: 34.0, zoom: 0.7 };
        r.app.hovered_id = Some(id.clone());
        r.app.selected = vec![id.clone()];
        r.app.interaction = Some(Interaction::Pan { start_screen: Pos2::ZERO, orig_vp: (1.0, 2.0) });
        let (canvas, items) = (r.app.canvas_rect, r.app.active_board().items.clone());
        let s = whole(&mut r);
        assert_eq!(s.size, size(420.0, 200.0));
        assert_eq!(r.app.vp, Viewport { x: 12.0, y: 34.0, zoom: 0.7 });
        assert_eq!((r.app.canvas_rect, r.app.hovered_id.as_ref()), (canvas, Some(&id)));
        assert!(matches!(r.app.interaction, Some(Interaction::Pan { .. })));
        assert!(r.app.picture_ids.is_none() && r.app.active_board().items == items);
        assert_eq!(r.app.selected, vec![id]);
    }

    #[test]
    fn images_go_by_number_and_carry_their_own_grayscale() {
        let mut r = empty();
        let (a, b) = (r.asset(64, 48), r.asset(32, 32));
        r.image(&a, 0.0, 0.0, 100.0, 75.0);
        r.image(&b, 110.0, 0.0, 75.0, 75.0);
        let again = r.image(&a, 200.0, 0.0, 100.0, 75.0);
        r.image("gone", 310.0, 0.0, 50.0, 50.0);
        r.app.active_board_mut().items.iter_mut().find(|i| i.id == again).unwrap().grayscale = true;
        let s = whole(&mut r);
        assert_eq!(s.files, vec![Some(format!("{a}.png")), Some(format!("{b}.png"))]);
        let used: Vec<u64> = s
            .parts
            .iter()
            .filter_map(|(_, m)| match m.texture_id {
                egui::TextureId::User(n) => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(used, vec![0, 2, 1]);
        assert!(!s.gray);
        r.app.active_board_mut().grayscale = true;
        assert!(whole(&mut r).gray);
    }

    #[test]
    fn turned_items_and_section_titles_fit() {
        let mut r = empty();
        let n = put(&mut r, "shape", 0.0, 0.0, 300.0, 100.0);
        r.app.active_board_mut().items[n].rotation = 90.0;
        assert_eq!(whole(&mut r).size, size(100.0, 300.0));

        let mut r = empty();
        let n = put(&mut r, "section", 0.0, 0.0, 400.0, 300.0);
        r.app.active_board_mut().items[n].title = Some("Light".into());
        let s = whole(&mut r);
        let (b, all) = (painted(&s), vec2(s.size[0] as f32, s.size[1] as f32) / s.ppp);
        assert!(b.min.x >= 0.0 && b.min.y >= 0.0 && b.max.x <= all.x && b.max.y <= all.y, "{b:?} in {all:?}");
        assert!(b.min.y < MARGIN * 2.0, "the title is there");
    }

    #[test]
    fn connectors_count_where_they_really_run() {
        let mut r = empty();
        put(&mut r, "shape", 0.0, 0.0, 100.0, 100.0);
        put(&mut r, "shape", 600.0, 400.0, 100.0, 100.0);
        let ids: Vec<String> = r.app.active_board().items.iter().map(|i| i.id.clone()).collect();
        let n = put(&mut r, "arrow", 9000.0, 9000.0, 10.0, 10.0);
        let it = &mut r.app.active_board_mut().items[n];
        (it.start_item_id, it.start_side) = (Some(ids[0].clone()), Some(1));
        (it.end_item_id, it.end_side) = (Some(ids[1].clone()), Some(3));
        let s = whole(&mut r);
        assert_eq!(s.size, size(700.0, 500.0));
        let (b, all) = (painted(&s), vec2(s.size[0] as f32, s.size[1] as f32) / s.ppp);
        assert!(Rect::from_min_size(Pos2::ZERO, all).contains_rect(b), "{b:?} in {all:?}");
    }

    #[test]
    fn folded_sections_hide_what_is_in_them() {
        let mut r = empty();
        let n = put(&mut r, "section", 0.0, 0.0, 400.0, 300.0);
        let inside = put(&mut r, "shape", 50.0, 50.0, 100.0, 100.0);
        r.app.active_board_mut().items[n].collapsed = true;
        let inside = r.app.active_board().items[inside].id.clone();
        assert_eq!(whole(&mut r).size, size(400.0, FOLDED / 2.0));
        assert!(shoot(&mut r, Some(std::slice::from_ref(&inside)), MAX_SIDE, MAX_AREA).is_none());
        r.app.active_board_mut().items[n].collapsed = false;
        assert_eq!(shoot(&mut r, Some(&[inside]), MAX_SIDE, MAX_AREA).unwrap().size, size(100.0, 100.0));
        assert!(shoot(&mut empty(), None, MAX_SIDE, MAX_AREA).is_none());
    }

    #[test]
    fn large_boards_stay_within_the_limits() {
        for (w, h) in [(60_000.0, 40_000.0), (100_000.0, 50.0), (50.0, 100_000.0), (5_000.0, 5_000.0)] {
            for (side, area) in [(MAX_SIDE, MAX_AREA), (4096, 16_000_000)] {
                let mut r = empty();
                put(&mut r, "shape", -w / 2.0, 0.0, 100.0, 40.0);
                put(&mut r, "shape", w / 2.0 - 100.0, h - 40.0, 100.0, 40.0);
                let [x, y] = shoot(&mut r, None, side, area).unwrap().size;
                assert!(x.max(y) <= side && x as u64 * y as u64 <= area, "{x} x {y}");
                assert!(x.max(y) as f32 > side as f32 * 0.98 || x as f64 * y as f64 > area as f64 * 0.95, "{x} x {y} is needlessly small");
                assert!(x as f32 > PAD && y as f32 >= PAD);
            }
        }
    }

    #[test]
    fn landscape_pages_keep_overlaps_and_watermark() {
        let mut r = empty();
        put(&mut r, "sticky", 0., 0., 300., 240.);
        put(&mut r, "shape", 250., 100., 240., 240.);
        put(&mut r, "shape", 3000., 100., 2000., 3000.);
        let ids = sheets(&r.app.active_board().items);
        assert_eq!(ids.iter().map(Vec::len).collect::<Vec<_>>(), [2, 1]);
        r.app.pages = true;
        let shots = ids.iter().map(|page| shoot(&mut r, Some(page), MAX_SIDE, MAX_AREA).unwrap()).collect::<Vec<_>>();
        let dir = std::env::temp_dir().join(uid("landscape"));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["pdf", "jpg", "png"] {
            picture::save_pages(&shots, &dir, &dir.join(format!("print.{ext}"))).unwrap();
        }
        let bytes = std::fs::read(dir.join("print.pdf")).unwrap();
        assert!(String::from_utf8_lossy(&bytes).contains("/Count 2"));
        for name in ["print.png", "print-002.png", "print.jpg", "print-002.jpg"] {
            let page = image::open(dir.join(name)).unwrap().into_rgb8();
            assert_eq!(page.dimensions(), (2480, 1754));
            assert!(page.rows().skip(1640).flat_map(|row| row.skip(2100)).filter(|p| p[0] > 235 && p[1] > 235 && p[2] > 235).count() > 500);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_waits_a_frame_and_always_has_a_known_ending() {
        let mut r = empty();
        put(&mut r, "shape", 0.0, 0.0, 100.0, 100.0);
        r.app.save_picture_to("Board v1.2".into());
        assert_eq!(r.app.picture_to, Some(("Board v1.2.png".into(), 1)));
        r.app.save_picture_to("a.JPG".into());
        assert_eq!(r.app.picture_to, Some(("a.JPG".into(), 1)));
        r.app.picture_to = None;
    }
}
