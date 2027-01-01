use image::ImageEncoder;
use image::{imageops::FilterType, DynamicImage};
use std::sync::Arc;
use tract_onnx::prelude::*;

const EDGE: usize = 768;

pub fn model(cut: bool) -> TractResult<Arc<TypedRunnableModel>> {
    let (bytes, n): (&[u8], usize) = if cut {
        (include_bytes!("../assets/isnet.onnx"), EDGE)
    } else {
        (include_bytes!("../assets/mobilenet.onnx"), 224)
    };
    let mut m = tract_onnx::onnx()
        .model_for_read(&mut std::io::Cursor::new(bytes))?
        .with_input_fact(0, f32::fact([1, 3, n, n]).into())?;
    let first = m.output_outlets()?[0];
    m.select_output_outlets(&[first])?;
    m.into_optimized()?.into_runnable()
}
fn predict(net: &Arc<TypedRunnableModel>, img: &DynamicImage, n: usize) -> TractResult<Vec<f32>> {
    let rgb = img
        .resize_exact(n as u32, n as u32, FilterType::Triangle)
        .into_rgb8();
    let input = tract_ndarray::Array4::from_shape_fn((1, 3, n, n), |(_, c, y, x)| {
        let v = rgb.get_pixel(x as u32, y as u32)[c] as f32 / 255.;
        if n == EDGE {
            v - 0.5
        } else {
            (v - [0.485, 0.456, 0.406][c]) / [0.229, 0.224, 0.225][c]
        }
    });
    let out = net.run(tvec!(input.into_tensor().into()))?;
    Ok(out[0]
        .to_plain_array_view::<f32>()?
        .iter()
        .copied()
        .collect())
}
pub fn labels(net: &Arc<TypedRunnableModel>, img: &DynamicImage) -> TractResult<String> {
    let values = predict(net, img, 224)?;
    let mut classes: Vec<_> = include_str!("../assets/classes.txt")
        .lines()
        .zip(values)
        .enumerate()
        .collect();
    classes.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    let mut words = String::new();
    for (idx, (name, _)) in classes.into_iter().take(5) {
        words.push_str(name);
        words.push(' ');
        words.push_str(match idx {
            281..=285 => "cat kitten ",
            151..=268 => "dog puppy ",
            7..=24 | 80..=100 | 127..=146 => "bird ",
            _ => "",
        });
    }
    Ok(words)
}

type Rgb = [f32; 3];
fn rgb(p: &image::Rgba<u8>) -> Rgb {
    [p[0] as f32, p[1] as f32, p[2] as f32]
}
fn sub(a: Rgb, b: Rgb) -> Rgb {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: Rgb, b: Rgb) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn matte(img: &mut image::RgbaImage, mask: &image::GrayImage) {
    let (w, h) = img.dimensions();
    let radius = (w.max(h) / 64).clamp(6, 64) as i32;
    let mut edge = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let prior = mask.get_pixel(x, y)[0] as f32 / 255.;
            let original = img.get_pixel(x, y);
            if original[3] == 0 {
                continue;
            }
            let dx = (radius / 3) as u32;
            let mut a = prior;
            if !(0.025..0.975).contains(&prior) {
                let fg = prior > 0.5;
                if [
                    (x.saturating_sub(dx), y),
                    ((x + dx).min(w - 1), y),
                    (x, y.saturating_sub(dx)),
                    (x, (y + dx).min(h - 1)),
                ]
                .iter()
                .all(|&(u, v)| (mask.get_pixel(u, v)[0] > 127) == fg)
                {
                    let p = img.get_pixel_mut(x, y);
                    if !fg {
                        p[3] = 0;
                    }
                    continue;
                }
            }
            let color = rgb(original);
            let mut samples = [[0f32; 4]; 2];
            for (i, j) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                for d in [1, radius / 3, 2 * radius / 3, radius, radius * 2] {
                    let u = (x as i32 + i * d).clamp(0, w as i32 - 1) as u32;
                    let v = (y as i32 + j * d).clamp(0, h as i32 - 1) as u32;
                    let m = mask.get_pixel(u, v)[0];
                    if m > 15 && m < 240 {
                        continue;
                    }
                    let p = rgb(img.get_pixel(u, v));
                    let delta = sub(color, p);
                    let weight = 1. / (1. + d as f32 / radius as f32 + dot(delta, delta) / 5200.);
                    let s = &mut samples[(m > 127) as usize];
                    for c in 0..3 {
                        s[c] += p[c] * weight
                    }
                    s[3] += weight;
                }
            }
            let mut output = *original;
            if samples.iter().all(|s| s[3] > 0.) {
                let [bg, fg] = samples.map(|s| [s[0] / s[3], s[1] / s[3], s[2] / s[3]]);
                let axis = sub(fg, bg);
                let diff = sub(color, bg);
                let contrast = dot(axis, axis);
                let fraction = (dot(diff, axis) / (contrast + 0.01)).clamp(0., 1.);
                let err = sub(diff, axis.map(|v| v * fraction));
                let trust = contrast / (contrast + 650.) / (1. + dot(err, err) / 1000.);
                a += trust * (fraction - a);
                if a > 0.04 && a < 0.98 {
                    for c in 0..3 {
                        let correction = (diff[c] * (1. - a) / a.max(0.22)).clamp(-56., 56.);
                        output[c] = (color[c] + correction * trust).round().clamp(0., 255.) as u8;
                    }
                }
            }
            let alpha = ((a - 0.015) / 0.97).clamp(0., 1.);
            output[3] = (original[3] as f32 * alpha).round() as u8;
            edge.push((x, y, output));
        }
        // nearby rows still need the original colors
        if y % 128 == 127 {
            let ready = edge.partition_point(|&(_, v, _)| v + 2 * radius as u32 <= y);
            for (u, v, p) in edge.drain(..ready) {
                img.put_pixel(u, v, p)
            }
        }
    }
    for (x, y, p) in edge {
        img.put_pixel(x, y, p)
    }
}

pub fn cutout(img: DynamicImage) -> TractResult<image::RgbaImage> {
    let raw = predict(&model(true)?, &img, EDGE)?;
    let lo = raw.iter().copied().fold(1f32, f32::min);
    let hi = raw.iter().copied().fold(0f32, f32::max);
    if hi < 0.4 || hi - lo < 0.08 {
        return Err(
            std::io::Error::other("No clear subject. Try an image with more contrast.").into(),
        );
    }
    let mask = image::GrayImage::from_fn(EDGE as u32, EDGE as u32, |x, y| {
        image::Luma([((raw[y as usize * EDGE + x as usize] - lo) * 255. / (hi - lo)).round() as u8])
    });
    let mut rgba = img.into_rgba8();
    let mask = image::imageops::resize(&mask, rgba.width(), rgba.height(), FilterType::CatmullRom);
    matte(&mut rgba, &mask);
    if rgba.width().max(rgba.height()) < 960 {
        let sharp = image::imageops::unsharpen(&rgba, 0.8, 5);
        for (p, s) in rgba.pixels_mut().zip(sharp.pixels()) {
            if p[3] > 245 {
                for c in 0..3 {
                    p[c] = ((p[c] as u16 + s[c] as u16) / 2) as u8;
                }
            }
        }
    }
    Ok(rgba)
}

pub fn run_helper() -> TractResult<()> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::io::stdin().lock().read_to_end(&mut bytes)?;
    let img = image::load_from_memory(&bytes)?;
    drop(bytes);
    let out = cutout(img)?;
    image::codecs::png::PngEncoder::new(std::io::stdout().lock()).write_image(
        out.as_raw(),
        out.width(),
        out.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(())
}

#[test]
fn strands_and_partial_alpha_survive() {
    let mut source = image::RgbaImage::from_fn(64, 64, |x, y| {
        let c = if x < 32 || (y == 31 && x < 37) {
            30
        } else if x == 32 {
            140
        } else {
            250
        };
        image::Rgba([c, c, c, if y == 3 { 100 } else { 255 }])
    });
    let mask = image::GrayImage::from_fn(64, 64, |x, _| {
        image::Luma([((36. - x as f32) * 32.).clamp(0., 255.) as u8])
    });
    matte(&mut source, &mask);
    assert!(source.get_pixel(34, 31)[3] > 200);
    assert!(source.get_pixel(34, 28)[3] < 25);
    assert!((90..165).contains(&source.get_pixel(32, 24)[3]));
    assert!(source.get_pixel(32, 24)[0] < 130);
    assert_eq!(source.get_pixel(8, 3)[3], 100);
}
#[test]
fn embedded_models_run() {
    let img = image::load_from_memory(include_bytes!("../assets/icon-mac.png")).unwrap();
    assert!(!labels(&model(false).unwrap(), &img).unwrap().is_empty());
    let out = cutout(img).unwrap();
    assert!(out.pixels().any(|p| p[3] > 200));
}
