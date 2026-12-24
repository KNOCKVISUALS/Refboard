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

    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.max(0.0).cbrt();
    let m_ = m.max(0.0).cbrt();
    let s_ = s.max(0.0).cbrt();

    (
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    )
}

#[inline]
fn oklab_to_rgb(l: f32, a: f32, b: f32) -> [u8; 3] {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r = 4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3;
    let g = -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3;
    let bl = -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3;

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

/// Perceptual Oklab weighted K-Means++ palette extraction.
/// `seed == 0`: deterministic rich & prominent palette.
/// `seed > 0`: shuffles sampling emphasis & cluster seeds strictly from the image's own pixels.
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

        // Downweight crushed shadows & clipped highlights unless shuffling for highlights/moods
        let mut w = match mode {
            0 => {
                let mut v = 1.0 + chroma * 6.5;
                if l < 0.08 || l > 0.95 {
                    v *= 0.35;
                }
                v
            }
            1 => {
                // Vibrant accents emphasis
                let mut v = 0.45 + chroma * 12.0;
                if l < 0.10 || l > 0.93 {
                    v *= 0.3;
                }
                v
            }
            2 => {
                // Rich mid-dark & atmospheric tones
                (0.8 + chroma * 6.0) * (1.3 - l * 0.65).max(0.25)
            }
            _ => {
                // Bright & airy tones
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

    // Seed K-Means++ centroids
    let mut centroids: Vec<(f32, f32, f32)> = Vec::with_capacity(k);
    if seed == 0 {
        // Pick highest-weighted pixel as first seed deterministically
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

    // Score clusters by prominence + perceptual richness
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

    // Greedy diverse selection in Oklab space so swatches are distinct & rich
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
