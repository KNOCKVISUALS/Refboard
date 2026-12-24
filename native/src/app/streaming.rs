//! Adaptive texture streaming: load what is visible, free what is not.

use super::*;
use super::extras::rotated_size;
use crate::crop;
use crate::storage::{TexJob, THUMB_EDGE};
use crate::tiers;
use eframe::egui::TextureFilter;

/// Trilinear filtering with a full mip chain: shrunken images stay smooth instead of shimmering.
pub(super) const TEX_OPTS: TextureOptions = TextureOptions {
    mipmap_mode: Some(TextureFilter::Linear),
    ..TextureOptions::LINEAR
};
const MAX_TEX_JOBS: usize = 6;
const DROP_SHARP_AFTER: Duration = Duration::from_millis(1500);

pub(super) struct TexSlot {
    pub tex: TextureHandle,
    pub tier: u32,
    pub src_edge: u32,
    pub last_seen: Instant,
}

impl RefboardApp {
    pub(super) fn tex(&self, asset_id: &str) -> Option<&TextureHandle> {
        self.textures.get(asset_id).map(|s| &s.tex)
    }

    pub(super) fn store_texture(&mut self, ctx: &egui::Context, asset_id: &str, tier: u32, image: egui::ColorImage) {
        let Some(asset) = self.asset_by_id(asset_id) else { return };
        let src_edge = asset.width.max(asset.height).max(1);
        let tex = ctx.load_texture(format!("img_{asset_id}"), image, TEX_OPTS);
        self.textures.insert(asset_id.into(), TexSlot { tex, tier, src_edge, last_seen: Instant::now() });
        self.tex_changed = true;
    }

    /// Load what is (nearly) visible at the resolution it needs, and free what is not.
    pub(super) fn stream_textures(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let ppp = ctx.pixels_per_point();
        let max_side = ctx.input(|i| i.max_texture_side) as u32;
        let view = self.canvas_rect.expand2(self.canvas_rect.size() * 0.35);
        let center = self.canvas_rect.center();
        let zoom = self.vp.zoom;
        // Don't swap resolutions mid-gesture; only fill in images that have nothing to show.
        let settled = self.vp_target.is_none() && self.interaction.is_none();

        let mut need: HashMap<&str, (f32, f32)> = HashMap::new(); // asset -> (edge px, distance)
        let id = &self.state.active_board_id;
        let Some(board) = self.state.boards.iter().find(|b| &b.id == id).or(self.state.boards.first()) else { return };
        for it in &board.items {
            let Some(aid) = it.asset_id.as_deref().filter(|_| it.r#type == "image") else { continue };
            let c = self.world_to_screen(pos2(it.x + it.w * 0.5, it.y + it.h * 0.5));
            if !view.intersects(Rect::from_center_size(c, rotated_size(it) * zoom)) {
                continue;
            }
            // A crop shows only part of the image, so the whole image must be that much sharper.
            let [l, t, r, b] = crop::sane(it.crop);
            let edge = (it.w / (r - l)).max(it.h / (b - t)) * zoom * ppp;
            let e = need.entry(aid).or_insert((0.0, f32::INFINITY));
            *e = (e.0.max(edge), e.1.min((c - center).length_sq()));
        }
        let mut focus_zoom = zoom;
        if let Some(lb) = &self.lightbox {
            focus_zoom = 1.0;
            let imgs: Vec<&BoardItem> = board.items.iter().filter(|i| i.r#type == "image").collect();
            let at = imgs.iter().position(|i| i.id == lb.item_id).unwrap_or(0);
            for k in 0..imgs.len().min(2) {
                if let Some(aid) = imgs[(at + k) % imgs.len()].asset_id.as_deref() {
                    if self.full_textures.contains_key(aid) || self.loading_full.contains(aid) {
                        continue; // The focus view has its own sharp copy; don't hold two.
                    }
                    need.insert(aid, (self.canvas_rect.size().max_elem() * ppp, -1.0));
                }
            }
        }

        let mut jobs: Vec<(bool, f32, &str, u32)> = Vec::new();
        for (&aid, &(edge, dist)) in &need {
            let slot = self.textures.get_mut(aid);
            let have = slot.as_ref().map(|s| s.tier);
            let src_edge = match slot {
                Some(s) => {
                    s.last_seen = now;
                    s.src_edge
                }
                None => match self.state.assets.iter().find(|a| a.id == aid) {
                    Some(a) => a.width.max(a.height).max(1),
                    None => continue,
                },
            };
            let mut want = tiers::wanted(edge, focus_zoom, src_edge, max_side, have);
            if let Some(&cap) = self.failed_tex.get(aid) {
                if cap == 0 {
                    continue;
                }
                want = want.min(cap);
            }
            if have != Some(want) && (have.is_none() || settled) && !self.loading_tex.contains_key(aid) {
                jobs.push((have.is_some(), dist, aid, want));
            }
        }
        jobs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut in_flight: usize = self.loading_tex.values().map(|&t| tiers::load_cost(t)).sum();
        for (_, _, aid, tier) in jobs {
            if self.loading_tex.len() >= MAX_TEX_JOBS || !tiers::may_load(in_flight, tier) {
                break; // Each finished job triggers a repaint, which queues the next.
            }
            if let Some(a) = self.state.assets.iter().find(|a| a.id == aid) {
                in_flight += tiers::load_cost(tier);
                self.loading_tex.insert(aid.into(), tier);
                let _ = self.worker.tex_tx.send(TexJob::Texture {
                    asset_id: a.id.clone(),
                    file_name: a.file_name.clone(),
                    thumb_name: a.thumb_name.clone(),
                    tier,
                });
            }
        }

        // Off-screen: sharp versions go quickly, small ones once they add up.
        let mut waiting = false;
        self.textures.retain(|_, s| {
            let off = s.last_seen != now;
            let expired = off && s.tier > THUMB_EDGE && now - s.last_seen > DROP_SHARP_AFTER;
            waiting |= off && !expired && s.tier > THUMB_EDGE;
            !expired
        });
        let on_screen: usize =
            self.textures.values().filter(|s| s.last_seen == now).map(|s| tiers::bytes(s.tex.size())).sum();
        let budget = tiers::offscreen_budget(on_screen);
        let mut idle: Vec<(Instant, usize, String)> = Vec::new();
        let mut total = 0;
        for (k, s) in self.textures.iter().filter(|(_, s)| s.last_seen != now) {
            let b = tiers::bytes(s.tex.size());
            total += b;
            idle.push((s.last_seen, b, k.clone()));
        }
        if total > budget {
            idle.sort_by_key(|e| e.0);
            for (_, b, k) in idle {
                if total <= budget {
                    break;
                }
                self.textures.remove(&k);
                total -= b;
            }
        }
        if waiting {
            ctx.request_repaint_after(DROP_SHARP_AFTER);
        }
    }

    /// Once loading has settled, hand memory that is no longer needed back to Windows.
    pub(super) fn tick_memory(&mut self, ctx: &egui::Context) {
        let count = self.textures.len() + self.full_textures.len() + self.eyedropper.is_some() as usize;
        let changed = std::mem::take(&mut self.tex_changed) || count != self.tex_count;
        self.tex_count = count;
        let busy = self.interaction.is_some()
            || self.vp_target.is_some()
            || self.import_active
            || !self.loading_tex.is_empty()
            || !self.loading_full.is_empty()
            || ctx.input(|i| !i.events.is_empty());
        let (release, wait) = self.trimmer.tick(Instant::now(), changed, busy);
        if release {
            crate::mem::release_unused();
        } else if let Some(wait) = wait {
            ctx.request_repaint_after(wait);
        }
    }

    pub(super) fn texture_stats(&self) -> String {
        let b: usize = self.textures.values().map(|s| tiers::bytes(s.tex.size())).sum();
        format!("{} image textures in VRAM ({:.1} MB)", self.textures.len(), b as f32 / 1048576.0)
    }
}
