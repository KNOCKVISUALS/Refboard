use super::*;
use crate::brand;

const BUILD: f32 = 0.58;
const CLEAR: f32 = 0.27;
// short exit when you click during the intro
const CUT: f32 = 0.10;

pub(super) struct Launch {
    t: f32,
    cut: Option<(f32, f32)>,
}

impl Launch {
    fn cover(&self) -> f32 {
        match self.cut {
            Some((left, from)) => from * (left / CUT).max(0.0),
            None => 1.0 - egui::emath::easing::cubic_in_out(((self.t - BUILD) / CLEAR).clamp(0.0, 1.0)),
        }
    }
}

impl RefboardApp {
    pub fn play_launch(&mut self) {
        if self.state.settings.motion != "off" {
            self.launch = Some(Launch { t: 0.0, cut: None });
        }
    }

    pub(super) fn draw_launch(&mut self, ctx: &egui::Context) {
        let Some(l) = &mut self.launch else { return };
        let (dt, busy) = ctx.input(|i| {
            let busy = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::PointerButton { .. } | egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::MouseWheel { .. }
                ) || matches!(e, egui::Event::Paste(_))
            });
            (i.unstable_dt.min(0.034), busy || !i.raw.dropped_files.is_empty())
        });
        if busy && l.cut.is_none() {
            l.cut = Some((CUT, l.cover()));
        }
        let cover = l.cover();
        if cover <= 0.004 {
            self.launch = None;
            return;
        }
        let mut area = ctx.screen_rect();
        if self.topbar_visible {
            area.min.y += TOPBAR_H;
        }
        let mut p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("launch")));
        p.set_clip_rect(area);
        p.rect_filled(area, CornerRadius::ZERO, th().chrome.gamma_multiply(cover));

        let t = (l.t / BUILD).min(1.0);
        let side = (area.width().min(area.height()) * 0.2).clamp(48.0, 88.0);
        let leave = (1.0 - cover) * 0.06;
        let c = area.center() - vec2(0.0, side * 0.28);
        let mut art = p.clone();
        let art_a = (cover * 2.0 - 1.0).max(0.0);
        art.set_opacity(art_a);
        brand::mark(&art, Rect::from_center_size(c, Vec2::splat(side * (1.0 + leave))), t);
        let name = egui::emath::easing::cubic_out(((t - 0.45) / 0.45).clamp(0.0, 1.0));
        if name > 0.0 {
            let size = side * 0.36;
            let w = brand::wordmark_width(size);
            art.set_opacity(art_a * name);
            brand::wordmark(&art, pos2(c.x - w * 0.5, c.y + side * 0.9 + (1.0 - name) * 7.0), size, th().text);
        }

        l.t += dt;
        if let Some((left, _)) = &mut l.cut {
            *left -= dt;
        }
        ctx.request_repaint();
    }
}
