pub const PROXY: u32 = 256;
pub const TIERS: [u32; 5] = [PROXY, 512, 1024, 2048, 4096];
pub const PROXY_ZOOM: f32 = 0.3;
const PROXY_MAX_EDGE: f32 = 400.0;
pub const TEXTURE_BUDGET: usize = 40 * 1024 * 1024;
const OFFSCREEN_MIN: usize = 8 * 1024 * 1024;

pub fn offscreen_budget(on_screen: usize) -> usize {
    TEXTURE_BUDGET.saturating_sub(on_screen).max(OFFSCREEN_MIN)
}

// 12 mb of decoding at once is plenty
const IN_FLIGHT_BUDGET: usize = 12 * 1024 * 1024;

pub fn may_load(in_flight: usize, tier: u32) -> bool {
    // always let one through, even a huge one
    in_flight == 0 || in_flight + load_cost(tier) <= IN_FLIGHT_BUDGET
}

pub fn load_cost(tier: u32) -> usize {
    tier as usize * tier as usize * 3
}

pub fn wanted(edge_px: f32, zoom: f32, source_edge: u32, max_side: u32, current: Option<u32>) -> u32 {
    let pick = if zoom < PROXY_ZOOM && edge_px <= PROXY_MAX_EDGE {
        PROXY
    } else {
        TIERS.into_iter().find(|t| *t as f32 * 1.15 >= edge_px).unwrap_or(TIERS[4])
    };
    let cap = TIERS.into_iter().find(|t| *t >= source_edge).unwrap_or(TIERS[4]);
    let gpu = TIERS.into_iter().rev().find(|t| *t <= max_side).unwrap_or(PROXY);
    let pick = pick.min(cap).min(gpu);
    match current {
        Some(c) if c > pick && c <= cap && c <= gpu && zoom >= PROXY_ZOOM && edge_px > pick as f32 * 0.9 => c,
        _ => pick,
    }
}

pub fn bytes(size: [usize; 2]) -> usize {
    size[0] * size[1] * 4 * 4 / 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_zoom_uses_proxies() {
        assert_eq!(wanted(80.0, 0.29, 8000, 16384, Some(2048)), 256);
        assert_eq!(wanted(280.0, 1.0, 8000, 16384, None), 256);
        assert_eq!(wanted(500.0, 1.0, 8000, 16384, None), 512);
        assert_eq!(wanted(1500.0, 5.0, 8000, 16384, None), 2048);
        assert_eq!(wanted(900.0, 0.2, 8000, 16384, None), 1024);
    }

    #[test]
    fn never_exceeds_source_or_gpu() {
        assert_eq!(wanted(4000.0, 5.0, 700, 16384, None), 1024);
        assert_eq!(wanted(9999.0, 5.0, 9000, 2048, None), 2048);
    }

    #[test]
    fn budgets_hold() {
        const MB: usize = 1024 * 1024;
        assert_eq!(offscreen_budget(0), 40 * MB);
        assert_eq!(offscreen_budget(30 * MB), 10 * MB);
        assert_eq!(offscreen_budget(500 * MB), 8 * MB);
        for tier in TIERS {
            assert!(may_load(0, tier), "a lone image always loads");
            let mut used = 0;
            while may_load(used, tier) {
                used += load_cost(tier);
            }
            assert!(used <= (12 * MB).max(load_cost(tier)));
        }
        assert!(!may_load(load_cost(2048), 2048));
        assert!(may_load(2 * load_cost(1024), 1024));
    }

    #[test]
    fn hysteresis_prevents_flapping() {
        assert_eq!(wanted(560.0, 1.0, 8000, 16384, Some(1024)), 1024);
        assert_eq!(wanted(300.0, 1.0, 8000, 16384, Some(1024)), 512);
    }
}
