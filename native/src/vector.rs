//! Path data from `assets/icons.txt` (absolute M, L, C and Z only) as polylines.

use eframe::egui::{pos2, Pos2};

/// One run of points; closed runs repeat their first point at the end.
pub type Line = Vec<Pos2>;

/// `steps`: straight pieces per curve.
pub fn parse(d: &str, steps: usize) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut rest = d;
    while !rest.is_empty() {
        let end = rest[1..].find(|c: char| c.is_ascii_uppercase()).map_or(rest.len(), |i| i + 1);
        let v: Vec<f32> = rest[1..end].split(' ').filter_map(|n| n.parse().ok()).collect();
        match (rest.as_bytes()[0], out.last_mut()) {
            (b'M', _) if v.len() == 2 => out.push(vec![pos2(v[0], v[1])]),
            (b'L', Some(l)) if v.len() == 2 => l.push(pos2(v[0], v[1])),
            (b'C', Some(l)) if v.len() == 6 => {
                let [a, b, c, e] = [l[l.len() - 1], pos2(v[0], v[1]), pos2(v[2], v[3]), pos2(v[4], v[5])];
                l.extend((1..=steps).map(|i| {
                    let t = i as f32 / steps as f32;
                    let u = 1.0 - t;
                    let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    pos2(
                        a.x * k[0] + b.x * k[1] + c.x * k[2] + e.x * k[3],
                        a.y * k[0] + b.y * k[1] + c.y * k[2] + e.y * k[3],
                    )
                }));
            }
            (b'Z', Some(l)) => {
                if l[0].distance(l[l.len() - 1]) > 0.001 {
                    l.push(l[0]);
                }
            }
            _ => {}
        }
        rest = &rest[end..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_become_lines() {
        let l = parse("M1 2L3 4C3 5 4 6 5 6ZM.5 -1L2 2", 4);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0][0], l[0][6], l[0].len()), (pos2(1.0, 2.0), pos2(1.0, 2.0), 7));
        assert_eq!(l[1], vec![pos2(0.5, -1.0), pos2(2.0, 2.0)]);
    }
}
