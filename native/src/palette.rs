use image::DynamicImage;

#[derive(Clone, Copy)]
struct OkPixel {
    l: f32,
    a: f32,
    b: f32,
    w: f32,
}

#[inline]
fn srgb_to_linear(u: u8) -> f32 {
    let c = u as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

#[inline]
fn rgb_to_oklab(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let r = srgb_to_linear(r);
    let g = srgb_to_linear(g);
    let b = srgb_to_linear(b);

    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;

    let l_ = l.max(0.0).cbrt();
    let m_ = m.max(0.0).cbrt();
    let s_ = s.max(0.0).cbrt();

    (
        0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    )
}

#[inline]
fn oklab_to_rgb(l: f32, a: f32, b: f32) -> [u8; 3] {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let bl = -0.0041960863 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;

    [linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(bl)]
}

#[inline]
fn ok_dist2(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    let dl = a.0 - b.0;
    let da = a.1 - b.1;
    let db = a.2 - b.2;
    dl * dl + da * da + db * db
}

#[inline]
fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[inline]
fn rand_f32(state: &mut u64) -> f32 {
    ((xorshift64(state) >> 40) as f32) / ((1u64 << 24) as f32)
}

pub fn extract_palette_seeded(img: &DynamicImage, count: usize, seed: u64) -> Vec<String> {
    let count = count.max(1);
    let small = img.thumbnail(128, 128).to_rgba8();
    let mode = if seed == 0 { 0 } else { seed % 4 };

    let mut pixels: Vec<OkPixel> = Vec::with_capacity((small.width() * small.height()) as usize);
    for p in small.pixels() {
        if p[3] < 128 {
            continue;
        }
        let (l, a, b) = rgb_to_oklab(p[0], p[1], p[2]);
        let chroma = (a * a + b * b).sqrt();

        let mut w = match mode {
            0 => {
                let mut v = 1.0 + chroma * 6.5;
                if l < 0.08 || l > 0.95 {
                    v *= 0.35;
                }
                v
            }
            1 => {
                let mut v = 0.45 + chroma * 12.0;
                if l < 0.10 || l > 0.93 {
                    v *= 0.3;
                }
                v
            }
            2 => {
                (0.8 + chroma * 6.0) * (1.3 - l * 0.65).max(0.25)
            }
            _ => {
                (0.8 + chroma * 6.0) * (0.55 + l * 0.75)
            }
        };
        if w < 0.05 {
            w = 0.05;
        }
        pixels.push(OkPixel { l, a, b, w });
    }

    if pixels.is_empty() {
        return vec!["#3892BA".into(), "#1D1D1D".into(), "#ECECEF".into()];
    }

    let k = (count * 2 + 2).clamp(count, 12).min(pixels.len());
    let mut rng = seed ^ 0xA5A5_5A5A_1234_5678;

    let mut centroids: Vec<(f32, f32, f32)> = Vec::with_capacity(k);
    if seed == 0 {
        let first = pixels
            .iter()
            .max_by(|x, y| x.w.total_cmp(&y.w))
            .unwrap();
        centroids.push((first.l, first.a, first.b));
    } else {
        let total_w: f32 = pixels.iter().map(|p| p.w).sum();
        let mut r = rand_f32(&mut rng) * total_w;
        let mut chosen = pixels[0];
        for p in &pixels {
            r -= p.w;
            if r <= 0.0 {
                chosen = *p;
                break;
            }
        }
        centroids.push((chosen.l, chosen.a, chosen.b));
    }

    let mut min_d2 = vec![f32::INFINITY; pixels.len()];
    for _ in 1..k {
        let last = *centroids.last().unwrap();
        let mut sum_wd = 0.0_f32;
        for (i, p) in pixels.iter().enumerate() {
            let d2 = ok_dist2((p.l, p.a, p.b), last);
            if d2 < min_d2[i] {
                min_d2[i] = d2;
            }
            sum_wd += p.w * min_d2[i];
        }
        if sum_wd <= 1e-8 {
            break;
        }
        if seed == 0 {
            let (best_i, _) = min_d2
                .iter()
                .enumerate()
                .max_by(|(i, da), (j, db)| (pixels[*i].w * *da).total_cmp(&(pixels[*j].w * *db)))
                .unwrap();
            let p = pixels[best_i];
            centroids.push((p.l, p.a, p.b));
        } else {
            let mut r = rand_f32(&mut rng) * sum_wd;
            let mut idx = pixels.len() - 1;
            for (i, p) in pixels.iter().enumerate() {
                r -= p.w * min_d2[i];
                if r <= 0.0 {
                    idx = i;
                    break;
                }
            }
            let p = pixels[idx];
            centroids.push((p.l, p.a, p.b));
        }
    }

    let actual_k = centroids.len();
    let mut assign = vec![0usize; pixels.len()];
    let mut sum_l = vec![0.0_f32; actual_k];
    let mut sum_a = vec![0.0_f32; actual_k];
    let mut sum_b = vec![0.0_f32; actual_k];
    let mut sum_w = vec![0.0_f32; actual_k];

    for _ in 0..10 {
        sum_l.fill(0.0);
        sum_a.fill(0.0);
        sum_b.fill(0.0);
        sum_w.fill(0.0);

        for (i, p) in pixels.iter().enumerate() {
            let mut best_c = 0;
            let mut best_d = f32::INFINITY;
            for (ci, c) in centroids.iter().enumerate() {
                let d = ok_dist2((p.l, p.a, p.b), *c);
                if d < best_d {
                    best_d = d;
                    best_c = ci;
                }
            }
            assign[i] = best_c;
            sum_l[best_c] += p.l * p.w;
            sum_a[best_c] += p.a * p.w;
            sum_b[best_c] += p.b * p.w;
            sum_w[best_c] += p.w;
        }

        for ci in 0..actual_k {
            if sum_w[ci] > 1e-6 {
                centroids[ci] = (
                    sum_l[ci] / sum_w[ci],
                    sum_a[ci] / sum_w[ci],
                    sum_b[ci] / sum_w[ci],
                );
            }
        }
    }

    struct Cluster {
        lab: (f32, f32, f32),
        score: f32,
        hex: String,
    }

    let mut clusters: Vec<Cluster> = (0..actual_k)
        .filter(|&ci| sum_w[ci] > 1e-5)
        .map(|ci| {
            let lab = centroids[ci];
            let chroma = (lab.1 * lab.1 + lab.2 * lab.2).sqrt();
            let [r, g, b] = oklab_to_rgb(lab.0, lab.1, lab.2);
            let jitter = if seed == 0 {
                1.0
            } else {
                0.75 + rand_f32(&mut rng) * 0.55
            };
            let score = sum_w[ci] * (1.0 + chroma * 2.5) * jitter;
            Cluster {
                lab,
                score,
                hex: format!("#{r:02X}{g:02X}{b:02X}"),
            }
        })
        .collect();

    clusters.sort_by(|a, b| b.score.total_cmp(&a.score));

    let mut picked: Vec<Cluster> = Vec::with_capacity(count);
    for min_dist in [0.11_f32, 0.06, 0.02, 0.0] {
        let min_d2 = min_dist * min_dist;
        for c in &clusters {
            if picked.len() >= count {
                break;
            }
            if picked.iter().any(|p| p.hex == c.hex) {
                continue;
            }
            if picked.iter().all(|p| ok_dist2(p.lab, c.lab) >= min_d2) {
                picked.push(Cluster {
                    lab: c.lab,
                    score: c.score,
                    hex: c.hex.clone(),
                });
            }
        }
        if picked.len() >= count {
            break;
        }
    }

    picked.into_iter().map(|c| c.hex).collect()
}
