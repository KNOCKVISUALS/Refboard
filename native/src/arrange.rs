//! Pure auto-arrange / packing algorithms. No UI types, so everything here is unit-testable.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Tight skyline packing. Keeps every item's size.
    Pack,
    /// Uniform cells; images are scaled to fit their cell.
    Grid,
    /// Justified rows of equal height.
    Rows,
    /// Masonry columns of equal width.
    Columns,
}

#[derive(Clone, Copy, Debug)]
pub struct BoxIn {
    pub w: f32,
    pub h: f32,
    /// Images may be resized by Grid / Rows / Columns; notes, text and swatches never are.
    pub scalable: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

/// Arrange `boxes` with `gap` spacing into a block whose proportions approach `aspect` (w / h).
/// Result is in input order, with the block's top-left at the origin.
pub fn arrange(boxes: &[BoxIn], layout: Layout, gap: f32, aspect: f32) -> Vec<Placed> {
    if boxes.is_empty() {
        return Vec::new();
    }
    let gap = gap.max(0.0);
    let aspect = if aspect.is_finite() { aspect.clamp(0.4, 3.0) } else { 1.5 };
    let boxes: Vec<BoxIn> = boxes
        .iter()
        .map(|b| BoxIn { w: b.w.max(1.0), h: b.h.max(1.0), scalable: b.scalable })
        .collect();
    match layout {
        Layout::Pack => pack(&boxes, gap, aspect),
        Layout::Grid => grid(&boxes, gap, aspect),
        Layout::Rows => rows(&boxes, gap, aspect),
        Layout::Columns => columns(&boxes, gap, aspect),
    }
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f32::total_cmp);
    Some(v[v.len() / 2])
}

fn pack(boxes: &[BoxIn], gap: f32, aspect: f32) -> Vec<Placed> {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|&a, &b| {
        boxes[b].h.total_cmp(&boxes[a].h).then(boxes[b].w.total_cmp(&boxes[a].w))
    });
    let area: f32 = boxes.iter().map(|b| (b.w + gap) * (b.h + gap)).sum();
    let widest = boxes.iter().map(|b| b.w + gap).fold(0.0, f32::max);
    let ideal = (area * aspect).sqrt();

    let mut best: Option<(f32, Vec<Placed>)> = None;
    for step in 0..20 {
        let strip = (ideal * (0.7 + step as f32 * 0.05)).max(widest);
        let (placed, w, h) = skyline(boxes, &order, gap, strip);
        let skew = ((w / h) / aspect).ln().abs();
        let score = w * h * (1.0 + 0.3 * skew);
        if best.as_ref().map_or(true, |b| score < b.0) {
            best = Some((score, placed));
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// Bottom-left skyline packing into a strip of fixed width.
fn skyline(boxes: &[BoxIn], order: &[usize], gap: f32, strip: f32) -> (Vec<Placed>, f32, f32) {
    const EPS: f32 = 0.01;
    let mut sky: Vec<(f32, f32, f32)> = vec![(0.0, 0.0, strip)]; // x, y, width
    let mut out = vec![Placed::default(); boxes.len()];
    let (mut max_w, mut max_h) = (1.0_f32, 1.0_f32);

    for &i in order {
        let (w, h) = (boxes[i].w + gap, boxes[i].h + gap);
        let mut best: Option<(f32, f32)> = None; // y, x
        for s in 0..sky.len() {
            let x = sky[s].0;
            if x + w > strip + EPS {
                break;
            }
            let mut y = 0.0_f32;
            for seg in &sky[s..] {
                if seg.0 >= x + w - EPS {
                    break;
                }
                y = y.max(seg.1);
            }
            if best.map_or(true, |b| y < b.0 - EPS) {
                best = Some((y, x));
            }
        }
        // `strip` is at least as wide as the widest box, so x = 0 always fits.
        let (y, x) = best.unwrap_or((max_h, 0.0));
        out[i] = Placed { x, y, scale: 1.0 };
        max_w = max_w.max(x + w);
        max_h = max_h.max(y + h);

        let end = x + w;
        let mut next = Vec::with_capacity(sky.len() + 2);
        for &(sx, sy, sw) in &sky {
            let se = sx + sw;
            if sx < x - EPS {
                next.push((sx, sy, se.min(x) - sx));
            }
            if se > end + EPS {
                let ns = sx.max(end);
                next.push((ns, sy, se - ns));
            }
        }
        next.push((x, y + h, w));
        next.sort_by(|a, b| a.0.total_cmp(&b.0));
        sky = next;
    }
    (out, max_w, max_h)
}

fn grid(boxes: &[BoxIn], gap: f32, aspect: f32) -> Vec<Placed> {
    let fixed = |f: fn(&BoxIn) -> f32| boxes.iter().filter(|b| !b.scalable).map(f).fold(0.0, f32::max);
    let scal = |f: fn(&BoxIn) -> f32| median(boxes.iter().filter(|b| b.scalable).map(f).collect());
    let cw = scal(|b| b.w).unwrap_or(1.0).max(fixed(|b| b.w));
    let ch = scal(|b| b.h).unwrap_or(1.0).max(fixed(|b| b.h));
    let n = boxes.len();
    let cols = ((n as f32 * aspect * (ch + gap) / (cw + gap)).sqrt().round() as usize).clamp(1, n);
    boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let scale = if b.scalable { (cw / b.w).min(ch / b.h) } else { 1.0 };
            Placed {
                x: (i % cols) as f32 * (cw + gap) + (cw - b.w * scale) * 0.5,
                y: (i / cols) as f32 * (ch + gap) + (ch - b.h * scale) * 0.5,
                scale,
            }
        })
        .collect()
}

fn rows(boxes: &[BoxIn], gap: f32, aspect: f32) -> Vec<Placed> {
    let target_h = median(boxes.iter().filter(|b| b.scalable).map(|b| b.h).collect()).unwrap_or(1.0);
    let nat: Vec<BoxIn> = boxes
        .iter()
        .map(|b| {
            let k = if b.scalable { target_h / b.h } else { 1.0 };
            BoxIn { w: b.w * k, h: b.h * k, scalable: b.scalable }
        })
        .collect();
    let area: f32 = nat.iter().map(|b| (b.w + gap) * (b.h + gap)).sum();
    let widest = nat.iter().filter(|b| !b.scalable).map(|b| b.w).fold(1.0, f32::max);
    justify(&nat, gap, (area * aspect).sqrt().max(widest), 0.0)
        .iter()
        .zip(boxes)
        .map(|(s, b)| Placed { x: s.x, y: s.y, scale: if b.scalable { s.w / b.w } else { 1.0 } })
        .collect()
}

fn columns(boxes: &[BoxIn], gap: f32, aspect: f32) -> Vec<Placed> {
    let fixed_w = boxes.iter().filter(|b| !b.scalable).map(|b| b.w).fold(0.0, f32::max);
    let col_w = median(boxes.iter().filter(|b| b.scalable).map(|b| b.w).collect())
        .unwrap_or(1.0)
        .max(fixed_w);
    let scales: Vec<f32> = boxes.iter().map(|b| if b.scalable { col_w / b.w } else { 1.0 }).collect();
    let total_h: f32 = boxes.iter().zip(&scales).map(|(b, s)| b.h * s + gap).sum();
    let cols = ((total_h * aspect / (col_w + gap)).sqrt().round() as usize).clamp(1, boxes.len());
    let mut heights = vec![0.0_f32; cols];
    boxes
        .iter()
        .zip(&scales)
        .map(|(b, &scale)| {
            let mut c = 0;
            for i in 1..cols {
                if heights[i] < heights[c] - 0.01 {
                    c = i;
                }
            }
            let p = Placed {
                x: c as f32 * (col_w + gap) + (col_w - b.w * scale) * 0.5,
                y: heights[c],
                scale,
            };
            heights[c] += b.h * scale + gap;
            p
        })
        .collect()
}

/* ---------------- justified blocks ---------------- */

/// Consecutive items stacked vertically inside a row. Images in a cell share its width.
struct Cell {
    from: usize,
    to: usize,
    fixed: bool,
    /// Images: `width = slope * height + base`. Fixed: `base` is the width.
    slope: f32,
    base: f32,
    /// Width at the preferred size.
    nat_w: f32,
    /// Fixed cells only.
    h: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Spot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// Cost of resizing by `k`: gentle at first, steep past about 1.6x so no single image is sacrificed.
fn strain(k: f32) -> f32 {
    let l = k.ln().abs();
    l * l + 20.0 * (l - 0.47).max(0.0).powi(2)
}

fn cells(nat: &[BoxIn], gap: f32, stack_h: f32) -> Vec<Cell> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < nat.len() {
        let mut j = i + 1;
        let mut h = nat[i].h;
        let limit = if nat[i].scalable { stack_h * 1.15 } else { stack_h };
        while j < nat.len() && j - i < 4 && nat[j].scalable == nat[i].scalable && h + gap + nat[j].h <= limit {
            // Images in one stack end up equally wide, so only stack similar widths.
            let r = nat[j].w / nat[i].w;
            if nat[i].scalable && !(0.55..=1.8).contains(&r) {
                break;
            }
            h += gap + nat[j].h;
            j += 1;
        }
        let k = (j - i) as f32;
        out.push(if nat[i].scalable {
            let s: f32 = nat[i..j].iter().map(|b| b.h / b.w).sum();
            let nat_w = nat[i..j].iter().map(|b| b.w).sum::<f32>() / k;
            Cell { from: i, to: j, fixed: false, slope: 1.0 / s, base: -gap * (k - 1.0) / s, nat_w, h: 0.0 }
        } else {
            let w = nat[i..j].iter().map(|b| b.w).fold(0.0, f32::max);
            Cell { from: i, to: j, fixed: true, slope: 0.0, base: w, nat_w: w, h }
        });
        i = j;
    }
    out
}

/// Height at which this row's images fill `width`, or `None` if that would squash them.
fn solve_row(row: &[Cell], gap: f32, width: f32) -> Option<f32> {
    let slope: f32 = row.iter().map(|c| c.slope).sum();
    let base: f32 = row.iter().map(|c| c.base).sum::<f32>() + gap * (row.len() - 1) as f32;
    if slope <= 0.0 {
        return (base <= width + 0.01).then_some(0.0);
    }
    let nat: f32 = row.iter().map(|c| c.nat_w).sum::<f32>() + gap * (row.len() - 1) as f32;
    let h = ((width - base) / slope).min(((nat * 2.0).max(1.0) - base) / slope);
    let ok = row.len() == 1 || row.iter().all(|c| c.fixed || c.slope * h + c.base >= c.nat_w * 0.35);
    ok.then_some(h)
}

/// Rows that all span exactly `width`, broken where holes and resizing are smallest overall.
fn justify(nat: &[BoxIn], gap: f32, width: f32, stack_h: f32) -> Vec<Spot> {
    let cells = cells(nat, gap, stack_h);
    let total: f32 = nat.iter().map(|b| (b.w + gap) * (b.h + gap)).sum::<f32>().max(1.0);
    let n = cells.len();
    let mut best = vec![(f32::INFINITY, 0usize); n + 1]; // cost, start of the last row
    best[0].0 = 0.0;
    for i in 0..n {
        let min_w = |c: &Cell| if c.fixed { c.base } else { c.nat_w * 0.35 };
        let mut least = 0.0;
        for j in i + 1..=n {
            least += min_w(&cells[j - 1]) + if j > i + 1 { gap } else { 0.0 };
            if j > i + 1 && least > width {
                break;
            }
            let row = &cells[i..j];
            let Some(h) = solve_row(row, gap, width) else { continue };
            let row_h = row.iter().filter(|c| c.fixed).map(|c| c.h).fold(h, f32::max);
            let mut used = gap * (row.len() - 1) as f32 * row_h;
            let mut distort = 0.0;
            for c in row {
                if c.fixed {
                    used += nat[c.from..c.to].iter().map(|b| b.w * b.h + gap * b.w).sum::<f32>() - gap * c.base;
                } else {
                    let w = c.slope * h + c.base;
                    used += w * h;
                    distort += nat[c.from..c.to].iter().map(|b| strain(w / b.w)).sum::<f32>();
                }
            }
            let hole = (width * row_h - used).max(0.0) / total;
            let cost = best[i].0 + hole * 6.0 + distort / nat.len() as f32;
            if cost < best[j].0 {
                best[j] = (cost, i);
            }
        }
    }
    let mut breaks = vec![n];
    while let Some(&e) = breaks.last().filter(|e| **e > 0) {
        breaks.push(best[e].1);
    }
    breaks.reverse();

    let mut out = vec![Spot::default(); nat.len()];
    let mut y = 0.0;
    for r in breaks.windows(2) {
        let row = &cells[r[0]..r[1]];
        let h = solve_row(row, gap, width).unwrap_or(0.0);
        let mut x = 0.0;
        let mut row_h = h;
        for c in row {
            let w = if c.fixed { c.base } else { c.slope * h + c.base };
            let mut cy = y;
            for i in c.from..c.to {
                let (iw, ih) = if c.fixed { (nat[i].w, nat[i].h) } else { (w, w * nat[i].h / nat[i].w) };
                out[i] = Spot { x, y: cy, w: iw, h: ih };
                cy += ih + gap;
            }
            row_h = row_h.max(c.h);
            x += w + gap;
        }
        y += row_h + gap;
    }
    out
}

fn transposed(b: &[BoxIn]) -> Vec<BoxIn> {
    b.iter().map(|b| BoxIn { w: b.h, h: b.w, scalable: b.scalable }).collect()
}

/* ---------------- one-click arrange ---------------- */

/// How good a finished layout is. Everything is 0 when perfect.
#[derive(Clone, Copy, Debug)]
struct Quality {
    /// Share of the block's area that is neither item nor gap.
    holes: f32,
    /// Share of the right and bottom edges no item reaches.
    ragged: f32,
    /// Difference from the wanted proportions.
    skew: f32,
    /// How far items stray from their preferred sizes.
    distort: f32,
    /// How far items stray from their place in the reading order.
    order: f32,
}

impl Quality {
    fn cost(&self) -> f32 {
        self.holes * 2.0 + self.ragged * 0.3 + self.skew * 0.35 + self.distort + self.order * 0.6
    }
}

fn extent(s: &[Spot]) -> (f32, f32) {
    s.iter().fold((1.0, 1.0), |(w, h), s| (f32::max(w, s.x + s.w), f32::max(h, s.y + s.h)))
}

fn judge(spots: &[Spot], nat: &[BoxIn], gap: f32, aspect: f32) -> Quality {
    let (w, h) = extent(spots);
    let used: f32 = spots.iter().map(|s| (s.w + gap) * (s.h + gap)).sum();
    let right: f32 = spots.iter().filter(|s| s.x + s.w > w - 1.0).map(|s| s.h + gap).sum();
    let bottom: f32 = spots.iter().filter(|s| s.y + s.h > h - 1.0).map(|s| s.w + gap).sum();
    let n = spots.len() as f32;
    let distort = spots.iter().zip(nat).map(|(s, b)| strain(s.w / b.w)).sum::<f32>() / n;
    let centers: Vec<(f32, f32, f32)> = spots.iter().map(|s| (s.x + s.w * 0.5, s.y + s.h * 0.5, s.h)).collect();
    let order = reading_order(&centers).iter().enumerate().map(|(r, &i)| r.abs_diff(i) as f32).sum::<f32>() / (n * n);
    Quality {
        holes: (1.0 - used / ((w + gap) * (h + gap))).max(0.0),
        ragged: (2.0 - right / (h + gap) - bottom / (w + gap)).max(0.0) * 0.5,
        skew: ((w / h) / aspect).ln().abs(),
        distort,
        order,
    }
}

/// Indices of `(center x, center y, height)` boxes, left to right in bands from top to bottom.
pub fn reading_order(items: &[(f32, f32, f32)]) -> Vec<usize> {
    let half = median(items.iter().map(|i| i.2).collect()).unwrap_or(1.0).max(1.0) * 0.5;
    let mut idx: Vec<usize> = (0..items.len()).collect();
    idx.sort_by(|&a, &b| items[a].1.total_cmp(&items[b].1));
    let mut from = 0;
    while from < idx.len() {
        let top = items[idx[from]].1;
        let to = (from..idx.len()).find(|&k| items[idx[k]].1 > top + half).unwrap_or(idx.len());
        idx[from..to].sort_by(|&a, &b| items[a].0.total_cmp(&items[b].0).then(a.cmp(&b)));
        from = to;
    }
    idx
}

/// Preferred sizes: bigger images stay bigger, but extremes are pulled towards the middle.
/// The images' total area is kept, so arranging never grows or shrinks a board.
fn preferred(boxes: &[BoxIn]) -> Vec<BoxIn> {
    let side = |b: &BoxIn| (b.w * b.h).sqrt();
    let Some(mid) = median(boxes.iter().filter(|b| b.scalable).map(side).collect()) else {
        return boxes.to_vec();
    };
    let pull = |b: &BoxIn| (side(b) / mid).powf(0.6).clamp(0.42, 1.9) * mid / side(b);
    let (mut before, mut after) = (0.0, 0.0);
    for b in boxes.iter().filter(|b| b.scalable) {
        before += b.w * b.h;
        after += b.w * b.h * pull(b).powi(2);
    }
    let keep = (before / after).sqrt();
    boxes
        .iter()
        .map(|b| {
            let k = if b.scalable { pull(b) * keep } else { 1.0 };
            BoxIn { w: b.w * k, h: b.h * k, scalable: b.scalable }
        })
        .collect()
}

/// Is what is on screen already as tidy as what we would produce?
fn already_tidy(boxes: &[BoxIn], at: &[(f32, f32)], gap: f32, aspect: f32, best: &Quality) -> bool {
    let min = at.iter().fold((f32::INFINITY, f32::INFINITY), |m, p| (m.0.min(p.0), m.1.min(p.1)));
    let now: Vec<Spot> =
        boxes.iter().zip(at).map(|(b, p)| Spot { x: p.0 - min.0, y: p.1 - min.1, w: b.w, h: b.h }).collect();
    let q = judge(&now, boxes, gap, aspect);
    let messier = q.holes > best.holes + 0.03 || q.ragged > best.ragged + 0.18;
    if messier && q.cost() > best.cost() + 0.02 {
        return false;
    }
    // Redo a tidy block only when the window shape changed enough to be worth resizing things.
    if q.skew > best.skew + 0.4 && q.skew * 0.35 > best.cost() + 0.12 {
        return false;
    }
    now.iter().enumerate().all(|(i, a)| {
        now[i + 1..].iter().all(|b| {
            let sx = (b.x - a.x - a.w).max(a.x - b.x - b.w);
            let sy = (b.y - a.y - a.h).max(a.y - b.y - b.h);
            sx.max(sy) >= gap - 0.6
        })
    })
}

/// One-click arrange. `boxes` come in the order they should be read, `at` is each one's current
/// top-left. Tries many justified and packed blocks and returns the best, or `None` when the
/// current layout is already as good.
pub fn smart(boxes: &[BoxIn], at: &[(f32, f32)], gap: f32, aspect: f32) -> Option<Vec<Placed>> {
    let mut placed = smart_once(boxes, at, gap, aspect)?;
    // Settle now, so that pressing the button again finds nothing left to improve.
    for _ in 0..3 {
        let now: Vec<BoxIn> = boxes
            .iter()
            .zip(&placed)
            .map(|(b, p)| BoxIn { w: b.w * p.scale, h: b.h * p.scale, scalable: b.scalable })
            .collect();
        let at: Vec<(f32, f32)> = placed.iter().map(|p| (p.x, p.y)).collect();
        let Some(next) = smart_once(&now, &at, gap, aspect) else { break };
        for (p, n) in placed.iter_mut().zip(next) {
            *p = Placed { x: n.x, y: n.y, scale: p.scale * n.scale };
        }
    }
    Some(placed)
}

fn smart_once(boxes: &[BoxIn], at: &[(f32, f32)], gap: f32, aspect: f32) -> Option<Vec<Placed>> {
    if boxes.is_empty() {
        return None;
    }
    let gap = gap.max(0.0);
    let aspect = if aspect.is_finite() { aspect.clamp(0.4, 3.0) } else { 1.5 };
    let boxes: Vec<BoxIn> =
        boxes.iter().map(|b| BoxIn { w: b.w.max(1.0), h: b.h.max(1.0), scalable: b.scalable }).collect();
    let nat = preferred(&boxes);
    let flipped = transposed(&nat);
    let area: f32 = nat.iter().map(|b| (b.w + gap) * (b.h + gap)).sum();

    // Big boards have so many ways to break rows that a few widths already give a clean fit.
    let widths: &[f32] =
        if boxes.len() > 150 { &[0.94, 1.0, 1.06] } else { &[0.8, 0.88, 0.94, 1.0, 1.06, 1.14, 1.25] };

    let mut best: Option<(f32, Quality, Vec<Spot>)> = None;
    let mut consider = |spots: Vec<Spot>| {
        let q = judge(&spots, &nat, gap, aspect);
        if best.as_ref().map_or(true, |b| q.cost() < b.0) {
            best = Some((q.cost(), q, spots));
        }
    };
    for (src, ratio, columns) in [(&nat, aspect, false), (&flipped, 1.0 / aspect, true)] {
        let mid = median(src.iter().map(|b| b.h).collect()).unwrap_or(1.0);
        let widest = src.iter().filter(|b| !b.scalable).map(|b| b.w).fold(1.0, f32::max);
        for &k in widths {
            let width = ((area * ratio).sqrt() * k).max(widest);
            for stack in [0.0, 1.0, 1.5, 2.1] {
                let mut spots = justify(src, gap, width, mid * stack);
                if columns {
                    for s in &mut spots {
                        *s = Spot { x: s.y, y: s.x, w: s.h, h: s.w };
                    }
                }
                consider(spots);
            }
        }
    }
    // Mostly notes and text: nothing can stretch, so tight packing may beat straight rows.
    if nat.iter().any(|b| !b.scalable) {
        let packed = pack(&nat, gap, aspect);
        consider(packed.iter().zip(&nat).map(|(p, b)| Spot { x: p.x, y: p.y, w: b.w, h: b.h }).collect());
    }
    let (_, q, spots) = best?;
    if at.len() == boxes.len() && already_tidy(&boxes, at, gap, aspect, &q) {
        return None;
    }
    Some(spots.iter().zip(&boxes).map(|(s, b)| Placed { x: s.x, y: s.y, scale: if b.scalable { s.w / b.w } else { 1.0 } }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(n: usize, mixed: bool) -> Vec<BoxIn> {
        let mut s = 7u64;
        let mut r = |lo: f32, hi: f32| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            lo + (hi - lo) * ((s >> 40) as f32 / (1u64 << 24) as f32)
        };
        (0..n)
            .map(|i| BoxIn { w: r(60.0, 600.0), h: r(40.0, 500.0), scalable: !(mixed && i % 4 == 0) })
            .collect()
    }

    fn rects(b: &[BoxIn], p: &[Placed]) -> Vec<(f32, f32, f32, f32)> {
        b.iter().zip(p).map(|(b, p)| (p.x, p.y, p.x + b.w * p.scale, p.y + b.h * p.scale)).collect()
    }

    #[test]
    fn no_layout_ever_overlaps_or_breaks_the_gap() {
        for layout in [Layout::Pack, Layout::Grid, Layout::Rows, Layout::Columns] {
            for n in [1, 2, 3, 9, 40, 150] {
                for mixed in [false, true] {
                    for gap in [0.0, 12.0] {
                        let b = sample(n, mixed);
                        let p = arrange(&b, layout, gap, 1.6);
                        assert_eq!(p.len(), n);
                        let r = rects(&b, &p);
                        for i in 0..n {
                            assert!(p[i].scale > 0.0 && p[i].x >= -0.1 && p[i].y >= -0.1);
                            if !b[i].scalable {
                                assert_eq!(p[i].scale, 1.0);
                            }
                            for j in i + 1..n {
                                let sep_x = (r[j].0 - r[i].2).max(r[i].0 - r[j].2);
                                let sep_y = (r[j].1 - r[i].3).max(r[i].1 - r[j].3);
                                assert!(
                                    sep_x.max(sep_y) >= gap - 0.5,
                                    "{layout:?} n={n} mixed={mixed} gap={gap}: {:?} vs {:?}", r[i], r[j]
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pack_is_dense_and_keeps_sizes() {
        let b = sample(80, false);
        let p = arrange(&b, Layout::Pack, 0.0, 1.5);
        assert!(p.iter().all(|p| p.scale == 1.0));
        let r = rects(&b, &p);
        let w = r.iter().map(|r| r.2).fold(0.0, f32::max);
        let h = r.iter().map(|r| r.3).fold(0.0, f32::max);
        let used: f32 = b.iter().map(|b| b.w * b.h).sum();
        assert!(used / (w * h) > 0.8, "density {}", used / (w * h));
    }

    #[test]
    fn handles_empty_and_degenerate_input() {
        assert!(arrange(&[], Layout::Pack, 10.0, 1.0).is_empty());
        let z = [BoxIn { w: 0.0, h: 0.0, scalable: true }; 3];
        for l in [Layout::Pack, Layout::Grid, Layout::Rows, Layout::Columns] {
            assert!(arrange(&z, l, 0.0, f32::NAN).iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        }
    }

    /// Rough board: items scattered with overlaps. Notes are note-sized.
    fn board(n: usize, seed: u64, notes: bool) -> (Vec<BoxIn>, Vec<(f32, f32)>) {
        let mut s = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
        let mut r = move |lo: f32, hi: f32| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            lo + (hi - lo) * ((s >> 40) as f32 / (1u64 << 24) as f32)
        };
        let boxes: Vec<BoxIn> = (0..n)
            .map(|i| {
                if notes && i % 5 == 2 {
                    return BoxIn { w: r(120.0, 260.0), h: r(60.0, 200.0), scalable: false };
                }
                let (side, ratio) = (r(80.0, 600.0), [0.67, 0.8, 1.0, 1.5, 1.78][r(0.0, 4.99) as usize]);
                BoxIn { w: side * f32::sqrt(ratio), h: side / f32::sqrt(ratio), scalable: true }
            })
            .collect();
        let at = (0..n).map(|_| (r(0.0, 2000.0), r(0.0, 1200.0))).collect();
        (boxes, at)
    }

    fn apply(b: &[BoxIn], p: &[Placed]) -> (Vec<BoxIn>, Vec<(f32, f32)>, Vec<Spot>) {
        let nb: Vec<BoxIn> =
            b.iter().zip(p).map(|(b, p)| BoxIn { w: b.w * p.scale, h: b.h * p.scale, scalable: b.scalable }).collect();
        let at = p.iter().map(|p| (p.x, p.y)).collect();
        let sp = nb.iter().zip(p).map(|(b, p)| Spot { x: p.x, y: p.y, w: b.w, h: b.h }).collect();
        (nb, at, sp)
    }

    #[test]
    fn smart_is_clean_dense_and_stable() {
        for notes in [false, true] {
            let (mut worst, mut sum, mut old, mut runs) = (0.0_f32, [0.0_f32; 5], [0.0_f32; 5], 0.0);
            for n in [2, 3, 5, 8, 13, 30, 80] {
                for seed in 0..12 {
                    for gap in [0.0, 12.0] {
                        let (b, at) = board(n, seed + n as u64 * 100, notes);
                        let nat = preferred(&b);
                        let p = smart(&b, &at, gap, 1.6).expect("scattered boards are never tidy");
                        let (nb, nat_at, sp) = apply(&b, &p);
                        for i in 0..n {
                            assert!(p[i].x >= -0.1 && p[i].y >= -0.1 && p[i].scale > 0.2 && p[i].scale < 6.0, "{:?}", p[i]);
                            assert!(b[i].scalable || p[i].scale == 1.0);
                            for j in i + 1..n {
                                let (a, c) = (sp[i], sp[j]);
                                let sx = (c.x - a.x - a.w).max(a.x - c.x - c.w);
                                let sy = (c.y - a.y - a.h).max(a.y - c.y - c.h);
                                assert!(sx.max(sy) >= gap - 0.5, "n={n} seed={seed} {a:?} {c:?}");
                            }
                        }
                        // Pressing again changes nothing at all.
                        assert!(smart(&nb, &nat_at, gap, 1.6).is_none(), "n={n} seed={seed} notes={notes}");
                        if n >= 5 {
                            let q = judge(&sp, &nat, gap, 1.6);
                            let o = pack(&b, gap, 1.6);
                            let oq = judge(&apply(&b, &o).2, &b, gap, 1.6);
                            for (k, (a, c)) in [(q.holes, oq.holes), (q.ragged, oq.ragged), (q.skew, oq.skew), (q.distort, oq.distort), (q.order, oq.order)].into_iter().enumerate() {
                                sum[k] += a;
                                old[k] += c;
                            }
                            worst = worst.max(q.holes);
                            runs += 1.0;
                            let area = |b: &[BoxIn]| b.iter().map(|b| b.w * b.h).sum::<f32>();
                            let grew = area(&nb) / area(&b);
                            assert!((0.6..if notes { 2.5 } else { 1.6 }).contains(&grew), "n={n} seed={seed}: area x{grew}");
                        }
                    }
                }
            }
            println!("notes={notes} [holes ragged skew distort order] smart {:.3?} pack {:.3?} worst holes {worst:.3}", sum.map(|v| v / runs), old.map(|v| v / runs));
            assert!(sum[0] / runs < if notes { 0.12 } else { 0.01 });
        }
    }

    #[test]
    fn smart_edge_cases_and_speed() {
        let z = [BoxIn { w: 0.0, h: 0.0, scalable: true }; 4];
        let at = [(0.0, 0.0); 4];
        assert!(smart(&[], &[], 5.0, 1.0).is_none());
        assert!(smart(&z, &at, 80.0, f32::NAN).unwrap().iter().all(|p| p.x.is_finite() && p.scale > 0.0));
        let (b, at) = board(500, 9, true);
        let t = std::time::Instant::now();
        let p = smart(&b, &at, 12.0, 1.6).unwrap();
        println!("500 items: {:?}", t.elapsed());
        let q = judge(&apply(&b, &p).2, &preferred(&b), 12.0, 1.6);
        assert!(q.holes < 0.1 && q.ragged < 0.2, "{q:?}");
    }

    #[test]
    fn a_new_gap_or_window_shape_rearranges_a_tidy_board() {
        let (b, at) = board(20, 3, false);
        let p = smart(&b, &at, 12.0, 1.6).unwrap();
        let (b, at, _) = apply(&b, &p);
        assert!(smart(&b, &at, 40.0, 1.6).is_some());
        assert!(smart(&b, &at, 0.0, 1.6).is_some());
        assert!(smart(&b, &at, 12.0, 0.6).is_some());
    }
}
