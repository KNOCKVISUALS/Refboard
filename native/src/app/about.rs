use super::*;
use crate::brand;
use crate::updater;

const REPO: &str = "https://github.com/KNOCKVISUALS/Refboard";

impl RefboardApp {
    pub(super) fn about_section(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let w = ui.available_width();

        let (card, resp) = ui.allocate_exact_size(vec2(w, 150.0), Sense::click());
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        let shown = Id::new("about_mark");
        if resp.clicked() && self.state.settings.motion != "off" {
            ctx.data_mut(|d| d.insert_temp(shown, 0.0_f32));
        }
        let mut t = ctx.data(|d| d.get_temp::<f32>(shown)).unwrap_or(1.0);
        if t < 1.0 {
            t = (t + ctx.input(|i| i.stable_dt).min(0.034) / 0.7).min(1.0);
            ctx.data_mut(|d| d.insert_temp(shown, t));
            ctx.request_repaint();
        }
        let p = ui.painter().with_clip_rect(card.intersect(ui.clip_rect()));
        p.rect_filled(card, R_MD, th().well);
        let step = 14.0;
        let (nx, ny) = ((card.width() / step) as i32, (card.height() / step) as i32);
        let first = card.center() - vec2((nx / 2) as f32, (ny / 2) as f32) * step;
        for (x, y) in (0..=ny).flat_map(|y| (0..=nx).map(move |x| (x, y))) {
            let c = first + vec2(x as f32, y as f32) * step;
            if card.shrink(5.0).contains(c) {
                p.circle_filled(c, 0.8, th().ink(EDGE));
            }
        }
        p.rect_stroke(card, R_MD, Stroke::new(1.0_f32, th().ink(LINE)), StrokeKind::Inside);

        let (side, size, gap) = (68.0_f32.min(w * 0.2), 38.0_f32.min(w * 0.11), 18.0_f32.min(w * 0.05));
        let word = brand::wordmark_width(size);
        let left = card.center().x - (side + gap + word) * 0.5;
        let lockup = Rect::from_center_size(card.center(), vec2(side + gap + word, side)).expand2(vec2(12.0, 8.0));
        p.rect_filled(lockup, R_MD, th().well);
        brand::mark(&p, Rect::from_center_size(pos2(left + side * 0.5, card.center().y), Vec2::splat(side)), t);
        brand::wordmark(&p, pos2(left + side + gap, card.center().y), size, th().text);

        ui.add_space(12.0);
        ui.label(say(brand::TAGLINE, ty::head(), th().text));
        ui.add_space(2.0);
        ui.label(
            say(on_mac("Reference and moodboard canvas for Windows.", "Reference and moodboard canvas for Mac."), ty::body(), th().text_sec),
        );
        ui.label(say(format!("Version {}", updater::CURRENT), ty::body(), th().text_sec));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (label, url) in [("GitHub", REPO), ("Release notes", updater::RELEASES_PAGE)] {
                if text_btn(ui, label).on_hover_text(url).clicked() {
                    let _ = open::that(url);
                }
            }
        });
        group_sep(ui);
        ui.label(say("Icons", ty::label(), th().text));
        ui.add_space(2.0);
        ui.label(
            say("Solar by 480 Design (CC BY 4.0) and Vadivam by Praveen Juge (MIT), both changed a little for Refboard.", ty::small(), th().text_sec),
        );
        ui.add_space(4.0);
        // egui centres the triangle in the indent; this puts it at the left edge
        ui.spacing_mut().indent = 12.0;
        egui::CollapsingHeader::new(say("Full notices", ty::small(), th().text_sec)).id_salt("notices").show(ui, |ui| {
            ui.label(say(include_str!("../../THIRD-PARTY-NOTICES.txt"), ty::small(), th().text_sec));
        });
    }
}
