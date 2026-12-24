use image::DynamicImage;

/// Median-cut colour palette extraction matching Refboard's JS palette extractor.
pub fn extract_palette(img: &DynamicImage, count: usize) -> Vec<String> {
    let small = img.thumbnail(80, 80).to_rgba8();
    let mut pixels: Vec<[u8; 3]> = small
        .pixels()
        .filter(|p| p[3] >= 128)
        .map(|p| [p[0], p[1], p[2]])
        .collect();

    if pixels.is_empty() {
        return vec!["#3892BA".into(), "#1E1E1E".into(), "#ECECEF".into()];
    }

    let mut boxes = vec![pixels.drain(..).collect::<Vec<[u8; 3]>>()];
    while boxes.len() < count {
        // Split the box with the largest channel range
        let mut best_idx = None;
        let mut best_range = 0i32;
        let mut best_ch = 0usize;
        for (idx, b) in boxes.iter().enumerate() {
            if b.len() < 4 {
                continue;
            }
            let (mut min_c, mut max_c) = ([255u8; 3], [0u8; 3]);
            for p in b {
                for ch in 0..3 {
                    min_c[ch] = min_c[ch].min(p[ch]);
                    max_c[ch] = max_c[ch].max(p[ch]);
                }
            }
            for ch in 0..3 {
                let range = max_c[ch] as i32 - min_c[ch] as i32;
                if range > best_range {
                    best_range = range;
                    best_idx = Some(idx);
                    best_ch = ch;
                }
            }
        }
        let Some(idx) = best_idx else { break };
        if best_range < 8 {
            break;
        }
        let mut b = boxes.swap_remove(idx);
        b.sort_unstable_by_key(|p| p[best_ch]);
        let mid = b.len() / 2;
        let right = b.split_off(mid);
        boxes.push(b);
        boxes.push(right);
    }

    let mut colors: Vec<([u8; 3], usize)> = boxes
        .into_iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let (mut r, mut g, mut bl) = (0u64, 0u64, 0u64);
            for p in &b {
                r += p[0] as u64;
                g += p[1] as u64;
                bl += p[2] as u64;
            }
            let n = b.len() as u64;
            ([(r / n) as u8, (g / n) as u8, (bl / n) as u8], b.len())
        })
        .collect();

    colors.sort_by(|a, b| b.1.cmp(&a.1));
    colors
        .into_iter()
        .take(count)
        .map(|([r, g, b], _)| format!("#{r:02X}{g:02X}{b:02X}"))
        .collect()
}
