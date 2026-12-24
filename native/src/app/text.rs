//! Text and sticky-note tools: creating, editing, laying out and painting them.
//!
//! Painting and the inline editor share [`text_galley`] and [`place_text`], so text never moves
//! or changes size when editing starts or ends.

use super::*;
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{epaint::TextShape, Galley, Modifiers};

const PAD_X: f32 = 6.0;
const PAD_Y: f32 = 4.0;
const STICKY_SIDE: f32 = 200.0;
const STICKY_PAD: f32 = 16.0;
/// Largest text size of a new note; it shrinks from here to stay inside the paper.
const STICKY_FONT: f32 = 20.0;
const STICKY_MIN_FONT: f32 = 10.0;
/// Notes made before 3.2 have no font size of their own.
const OLD_STICKY_FONT: f32 = 12.5;
/// Space between a note and the one added beside it.
const NOTE_GAP: f32 = 24.0;
const MAX_FONT_PX: f32 = 400.0;
/// Sizes on screen of new text: easy to read at arm's length, and a heading clearly above it.
const TEXT_FONT: f32 = 18.0;
const HEADING_FONT: f32 = 32.0;
/// A new swatch: enough colour to judge it by, with a label that can be read.
pub(super) const SWATCH: Vec2 = vec2(144.0, 176.0);
pub(super) const SWATCH_FONT: f32 = 14.0;

/// Whole sizes, except for tiny ones.
fn font_step(fs: f32) -> f32 {
    if fs >= 10.0 { fs.round() } else { (fs * 10.0).round() / 10.0 }
}

/// Text size after switching between text and heading.
pub(super) fn other_size(item: &BoardItem, heading: bool) -> f32 {
    let k = HEADING_FONT / TEXT_FONT;
    font_step(base_font(item) * if heading { k } else { 1.0 / k })
}

fn scale_of(item: &BoardItem) -> f32 {
    item.scale.unwrap_or(1.0)
}

/// One stretch of inline editing, from the double-click to the click away: a single undo step.
pub(super) struct EditSession {
    id: String,
    before: UndoSnapshot,
    /// The item as it was, serialized; tells whether anything changed.
    original: String,
    /// The item was just made, so the undo step of its creation covers the typing too.
    created: bool,
    first_frame: bool,
}

pub(super) fn is_textual(item: &BoardItem) -> bool {
    matches!(item.r#type.as_str(), "text" | "heading")
}

pub(super) fn is_sticky(item: &BoardItem) -> bool {
    item.r#type == "sticky"
}

pub(super) fn base_font(item: &BoardItem) -> f32 {
    item.font_size.unwrap_or(if is_sticky(item) {
        OLD_STICKY_FONT
    } else if item.is_heading || item.r#type == "heading" {
        24.0
    } else {
        14.0
    })
}

fn label_of(item: &BoardItem) -> Option<&str> {
    item.label.as_deref().filter(|l| !l.trim().is_empty())
}

/// Left, right, top and bottom padding in board units.
fn padding(ctx: &egui::Context, item: &BoardItem) -> [f32; 4] {
    if !is_sticky(item) {
        [PAD_X, PAD_X, PAD_Y, PAD_Y]
    } else if lined::is_lined(item) {
        lined::padding(ctx, item)
    } else if label_of(item).is_some() {
        [10.0, 10.0, 26.0, 8.0]
    } else {
        [STICKY_PAD * scale_of(item); 4]
    }
}

fn align_factor(item: &BoardItem) -> f32 {
    match item.align.as_deref() {
        Some("center") => 0.5,
        Some("right") => 1.0,
        _ => 0.0,
    }
}

fn text_color(item: &BoardItem) -> Color32 {
    let (hex, fallback) = if is_sticky(item) { (&item.fg, "#23201A") } else { (&item.color, "#ECECEF") };
    parse_hex(hex.as_deref().unwrap_or(fallback)).unwrap_or(Color32::GRAY)
}

pub(super) fn rotate_about(c: Pos2, p: Pos2, rad: f32) -> Pos2 {
    let (s, k) = rad.sin_cos();
    let d = p - c;
    c + vec2(d.x * k - d.y * s, d.x * s + d.y * k)
}

/// Lay out styled text. Lines are aligned within `box_w`, and the galley starts at x = 0
/// whatever the alignment, which is what the text editor needs to place its cursor.
fn text_galley(ctx: &egui::Context, item: &BoardItem, text: &str, fs: f32, box_w: f32, color: Color32) -> Arc<Galley> {
    let line = Stroke::new((fs * 0.07).clamp(1.0, 4.0), color);
    let ruled = lined::is_lined(item);
    let fmt = TextFormat {
        font_id: if ruled { FontId::new(fs, lined::family(ctx)) } else { crate::fonts::board(fs) },
        line_height: ruled.then(|| lined::line_height(fs)),
        color,
        italics: item.italic,
        underline: if item.underline { line } else { Stroke::NONE },
        strikethrough: if item.strikethrough { line } else { Stroke::NONE },
        ..Default::default()
    };
    let mut job = LayoutJob::single_section(text.to_owned(), fmt);
    job.wrap.max_width = if item.auto_width && !is_sticky(item) { f32::INFINITY } else { box_w.max(1.0) };
    if ruled && !item.bullet_list {
        job.sections[0].leading_space = lined::indent(fs);
    }
    let g = ctx.fonts(|f| f.layout_job(job));
    let k = align_factor(item);
    if k == 0.0 && !ruled {
        return g;
    }
    let mut g = (*g).clone();
    let w = box_w.max(g.rect.width());
    for row in &mut g.rows {
        let d = vec2(((w - row.rect.width()) * k).round(), 0.0);
        row.rect = row.rect.translate(d);
        row.visuals.mesh.translate(d);
        row.visuals.mesh_bounds = row.visuals.mesh_bounds.translate(d);
        for gl in &mut row.glyphs {
            gl.pos += d;
        }
        if let (true, Some(first)) = (ruled, row.glyphs.first()) {
            // Centre the letters in the ruled line height, as CSS does.
            let up = vec2(0.0, (first.line_height - first.font_height) * 0.5);
            row.visuals.mesh.translate(up);
            row.visuals.mesh_bounds = row.visuals.mesh_bounds.translate(up);
            row.glyphs.iter_mut().for_each(|gl| gl.pos += up);
        }
        g.mesh_bounds = g.mesh_bounds.union(row.visuals.mesh_bounds);
    }
    g.rect.max.x = g.rect.min.x + w;
    Arc::new(g)
}

/// Text size a note uses so that everything fits on `h` units of paper, and the height it needs.
fn sticky_fit(ctx: &egui::Context, item: &BoardItem, text: &str, h: f32) -> (f32, f32) {
    let [left, right, top, bottom] = padding(ctx, item);
    let max = base_font(item);
    let inner_w = (item.w - left - right).max(8.0);
    if lined::is_lined(item) {
        // The writing keeps to the rules; the sheet gets longer instead.
        return (max, text_galley(ctx, item, text, max, inner_w, Color32::WHITE).rect.height() + top + bottom);
    }
    let longest = ctx.fonts(|f| {
        let id = crate::fonts::board(max);
        text.split_whitespace()
            .map(|w| w.chars().map(|c| f.glyph_width(&id, c)).sum::<f32>())
            .fold(0.0, f32::max)
    });
    let min = (STICKY_MIN_FONT * scale_of(item)).min(max);
    let mut fs = max;
    loop {
        let need = text_galley(ctx, item, text, fs, inner_w, Color32::WHITE).rect.height() + top + bottom;
        let words_fit = longest * fs / max <= inner_w;
        if fs <= min || (need <= h + 0.5 && words_fit) {
            return (fs, need);
        }
        fs = (fs * 0.9).max(min);
    }
}

/// Where an item's text goes for a given (unrotated) screen rect: origin, box width, font size.
fn place_text(ctx: &egui::Context, item: &BoardItem, text: &str, rect: Rect, zoom: f32) -> (Pos2, f32, f32) {
    let [left, right, top, _] = padding(ctx, item);
    let fs = if is_sticky(item) { sticky_fit(ctx, item, text, item.h).0 } else { base_font(item) };
    (
        rect.min + vec2(left, top) * zoom,
        (rect.width() - (left + right) * zoom).max(1.0),
        (fs * zoom).clamp(0.5, MAX_FONT_PX),
    )
}

/// Resize an item around the point of its box given as fractions, honouring its rotation.
fn resize_around(item: &mut BoardItem, w: f32, h: f32, ax: f32, ay: f32) {
    let rad = item.rotation.to_radians();
    let c = pos2(item.x + item.w * 0.5, item.y + item.h * 0.5);
    let off = |w: f32, h: f32| vec2((ax - 0.5) * w, (ay - 0.5) * h);
    let anchor = rotate_about(c, c + off(item.w, item.h), rad);
    let nc = rotate_about(anchor, anchor - off(w, h), rad);
    (item.x, item.y, item.w, item.h) = (nc.x - w * 0.5, nc.y - h * 0.5, w, h);
}

/// Make the box match the text: auto-width text gets as wide as its longest line, fixed-width
/// text only changes height, notes grow once their text cannot shrink any further.
pub(super) fn fit_text(item: &mut BoardItem, ctx: &egui::Context) {
    let display = format_text_display(item.text.as_deref().unwrap_or(""), item.bullet_list);
    if is_sticky(item) {
        let base = item.min_h.unwrap_or(item.h);
        let (_, need) = sticky_fit(ctx, item, &display, base);
        let h = base.max(need).ceil();
        if h > base {
            item.min_h = Some(base);
        }
        resize_around(item, item.w, h, 0.0, 0.0);
    } else if is_textual(item) {
        let box_w = if item.auto_width { 1.0 } else { item.w - 2.0 * PAD_X };
        let g = text_galley(ctx, item, &display, base_font(item), box_w, Color32::WHITE);
        let w = if item.auto_width { (g.rect.width() + 2.0 * PAD_X).ceil().max(2.0 * PAD_X + 2.0) } else { item.w };
        let ax = align_factor(item);
        resize_around(item, w, (g.rect.height() + 2.0 * PAD_Y).ceil(), ax, 0.0);
    }
}

pub(super) fn auto_fit_text_item(item: &mut BoardItem, p: &Painter) {
    fit_text(item, p.ctx());
}

/// Older versions sized short text to its content without recording it. Such an item keeps
/// growing with its text; anything that wraps or was stretched keeps its width.
fn adopt_auto_width(item: &mut BoardItem, ctx: &egui::Context) {
    if !is_textual(item) || item.auto_width {
        return;
    }
    let mut probe = item.clone();
    probe.auto_width = true;
    fit_text(&mut probe, ctx);
    if (item.w - probe.w).abs() <= 10.0 {
        item.auto_width = true;
    }
}

pub(super) fn format_text_display(raw: &str, bullet_list: bool) -> String {
    if !bullet_list {
        return raw.to_string();
    }
    raw.split('\n')
        .map(|l| {
            let trimmed = l.trim_start();
            if trimmed.is_empty() || trimmed.starts_with("• ") {
                l.to_string()
            } else {
                format!("• {trimmed}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn strip_bullets(s: &str) -> String {
    s.split('\n').map(|l| l.strip_prefix("• ").unwrap_or(l)).collect::<Vec<_>>().join("\n")
}

/// Keep bullets in front of the lines while a list is being typed. Deleting into a bullet joins
/// the line to the one above. `cursor` counts characters; returns the text and the new cursor.
fn normalize_bullets(s: &str, cursor: usize) -> (String, usize) {
    let (mut out, mut cur, mut start) = (String::new(), cursor as isize, 0usize);
    for (i, line) in s.split('\n').enumerate() {
        let len = line.chars().count();
        let here = (start..=start + len).contains(&cursor);
        if let Some(rest) = line.strip_prefix('•').filter(|r| !r.starts_with(' ')) {
            if i > 0 {
                out.push_str(rest);
                cur -= if cursor > start { 2 } else if cursor == start { 1 } else { 0 };
            } else {
                out.push_str("• ");
                out.push_str(rest);
                cur += (cursor > start) as isize;
            }
        } else {
            if i > 0 {
                out.push('\n');
            }
            if !line.starts_with('•') && (here || !line.is_empty()) {
                out.push_str("• ");
                cur += if cursor >= start { 2 } else { 0 };
            }
            out.push_str(line);
        }
        start += len + 1;
    }
    (out, cur.max(0) as usize)
}

pub(super) fn rounded_quad(r: Rect, radius: f32, rad: f32) -> Vec<Pos2> {
    let radius = radius.min(r.width().min(r.height()) * 0.5);
    let i = r.shrink(radius);
    let corners = [(i.right_top(), -90.0_f32), (i.right_bottom(), 0.0), (i.left_bottom(), 90.0), (i.left_top(), 180.0)];
    corners
        .into_iter()
        .flat_map(|(c, a0)| (0..4).map(move |k| c + radius * Vec2::angled((a0 + k as f32 * 30.0).to_radians())))
        .map(|p| rotate_about(r.center(), p, rad))
        .collect()
}

fn paint_paper(p: &Painter, rect: Rect, bg: Color32, zoom: f32, rad: f32) {
    paint_paper_shadow(p, rect, zoom, rad);
    p.add(egui::Shape::convex_polygon(rounded_quad(rect, 3.0 * zoom, rad), bg, Stroke::NONE));
}

fn paint_paper_shadow(p: &Painter, rect: Rect, zoom: f32, rad: f32) {
    if rect.width() > 24.0 {
        for i in 0..6 {
            let r = rect.expand((i as f32 * 1.7 - 2.0) * zoom).translate(vec2(0.0, 5.0 * zoom));
            let pts = rounded_quad(r, (3.0 + i as f32 * 2.0) * zoom, rad);
            p.add(egui::Shape::convex_polygon(pts, Color32::from_black_alpha(9), Stroke::NONE));
        }
    }
}

fn paint_galley(p: &Painter, item: &BoardItem, g: Arc<Galley>, at: Pos2, center: Pos2, color: Color32, zoom: f32) {
    let rad = item.rotation.to_radians();
    let draw = |at: Pos2, g: Arc<Galley>| {
        p.add(TextShape::new(rotate_about(center, at, rad), g, color).with_angle(rad));
    };
    if item.bold || item.is_heading || item.r#type == "heading" {
        draw(at + vec2(bold_offset(zoom), 0.0), g.clone());
    }
    draw(at, g);
}

fn bold_offset(zoom: f32) -> f32 {
    0.7 * zoom.clamp(0.6, 3.0)
}

/// Size of a new note in the given colour or style.
fn note_size(tone: usize) -> Vec2 {
    if STICKY_TONES[tone].0 == lined::TONE { lined::SIZE } else { Vec2::splat(STICKY_SIDE) }
}

fn new_note(tone: usize, x: f32, y: f32, w: f32, h: f32, scale: f32) -> BoardItem {
    let mut i = BoardItem::new("sticky", x.round(), y.round(), w.round(), h.round());
    let (id, _, bg, fg) = STICKY_TONES[tone.min(STICKY_TONES.len() - 1)];
    i.tone = Some(id.into());
    i.bg = Some(bg.into());
    i.fg = Some(fg.into());
    i.text = Some(String::new());
    i.font_size = Some(font_step(STICKY_FONT * scale));
    i.scale = Some(scale);
    i
}

impl RefboardApp {
    /* ---------------- painting ---------------- */

    pub(super) fn item_screen_rect(&self, item: &BoardItem) -> Rect {
        Rect::from_min_size(self.world_to_screen(pos2(item.x, item.y)), vec2(item.w, item.h) * self.vp.zoom)
    }

    /// Text, headings and sticky notes.
    pub(super) fn paint_text_item(&self, p: &Painter, item: &BoardItem) {
        if is_sticky(item) {
            if self.paint_peeled(p, item) {
                return;
            }
            self.paint_note_shadow(p, item);
            self.paint_note_sheet(p, item);
        }
        self.paint_writing(p, item);
    }

    /// What a note lying flat casts on the board.
    pub(super) fn paint_note_shadow(&self, p: &Painter, item: &BoardItem) {
        let (rect, rad, zoom) = (self.item_screen_rect(item), item.rotation.to_radians(), self.vp.zoom);
        if lined::is_lined(item) {
            let on = self.hovered_id.as_deref() == Some(item.id.as_str());
            let k = base_font(item) / STICKY_FONT * zoom;
            lined::paint_shadow(p, rect, k, rad, lined::hover(p.ctx(), item, on));
        } else {
            paint_paper_shadow(p, rect, zoom * scale_of(item), rad);
        }
    }

    /// The bare paper. Its first shape is the whole sheet; peeling relies on that.
    pub(super) fn paint_note_sheet(&self, p: &Painter, item: &BoardItem) {
        let (rect, rad, zoom) = (self.item_screen_rect(item), item.rotation.to_radians(), self.vp.zoom);
        let bg = parse_hex(item.bg.as_deref().unwrap_or("#E6DEC8")).unwrap_or(Color32::LIGHT_YELLOW);
        if lined::is_lined(item) {
            lined::load_font(p.ctx());
            lined::paint_sheet(p, rect, base_font(item) / STICKY_FONT * zoom, rad, bg);
        } else {
            p.add(egui::Shape::convex_polygon(rounded_quad(rect, 3.0 * zoom * scale_of(item), rad), bg, Stroke::NONE));
        }
    }

    /// Everything written on an item, without its background.
    pub(super) fn paint_writing(&self, p: &Painter, item: &BoardItem) {
        let zoom = self.vp.zoom;
        let rect = self.item_screen_rect(item);
        let rad = item.rotation.to_radians();
        let color = text_color(item);
        let upright = p.with_clip_rect(rect.intersect(p.clip_rect()));
        let tp = if is_sticky(item) && rad.abs() < 0.01 { &upright } else { p };
        if let (true, Some(label)) = (is_sticky(item), label_of(item)) {
            let mut job = LayoutJob::simple_singleline(
                label.to_uppercase(),
                FontId::proportional((9.0 * zoom).clamp(0.5, 60.0)),
                color.gamma_multiply(0.55),
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width((rect.width() - 20.0 * zoom).max(8.0));
            let g = tp.layout_job(job);
            let at = rotate_about(rect.center(), rect.min + vec2(10.0, 10.0) * zoom, rad);
            tp.add(TextShape::new(at, g, color).with_angle(rad));
        }
        let display = format_text_display(item.text.as_deref().unwrap_or(""), item.bullet_list);
        if display.is_empty() {
            return;
        }
        let (at, box_w, fs) = place_text(p.ctx(), item, &display, rect, zoom);
        if fs < 1.5 {
            return; // Smaller than a pixel or two: nothing readable to draw.
        }
        let g = text_galley(p.ctx(), item, &display, fs, box_w, color);
        paint_galley(tp, item, g, at, rect.center(), color, zoom);
    }

    /// The note that follows the pointer while the sticky tool is active.
    pub(super) fn paint_note_ghost(&self, p: &Painter, rect: Rect) {
        let bg = parse_hex(STICKY_TONES[self.sticky_tone].2).unwrap_or(Color32::LIGHT_YELLOW);
        let mut gp = p.clone();
        gp.set_opacity(0.65);
        let zoom = self.vp.zoom * self.reading_scale();
        if STICKY_TONES[self.sticky_tone].0 == lined::TONE {
            lined::load_font(p.ctx()); // Ready by the time the note is placed.
            lined::paint_shadow(&gp, rect, zoom, 0.0, 0.0);
            lined::paint_sheet(&gp, rect, zoom, 0.0, bg);
        } else {
            paint_paper(&gp, rect, bg, zoom, 0.0);
        }
    }

    pub(super) fn note_ghost_rect(&self, pointer: Pos2) -> Rect {
        Rect::from_center_size(pointer, note_size(self.sticky_tone) * self.reading_scale() * self.vp.zoom)
    }

    /* ---------------- creating ---------------- */

    /// How much larger than its usual size something new has to be to look right at this zoom.
    /// In steps, so that things placed at much the same zoom come out the same size.
    pub(super) fn reading_scale(&self) -> f32 {
        let z = self.vp.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        2.0_f32.powf((-2.0 * z.log2()).round() / 2.0)
    }

    pub(super) fn default_text_color(&self) -> &'static str {
        if is_light_bg(&self.active_board().background) { "#1E1E1E" } else { "#ECECEF" }
    }

    /// Drop pasted text onto the board as a note.
    pub(super) fn add_note_with_text(&mut self, text: String, center: (f32, f32)) {
        let k = self.reading_scale();
        let s = note_size(self.sticky_tone) * k;
        let mut i = new_note(self.sticky_tone, center.0 - s.x * 0.5, center.1 - s.y * 0.5, s.x, s.y, k);
        i.text = Some(text);
        fit_text(&mut i, &self.ctx);
        self.add_item(i, true);
    }

    pub(super) fn create_tool_item_at(&mut self, tool: Tool, pt: Pos2) {
        let ctx = &self.ctx.clone();
        let k = self.reading_scale();
        let item = match tool {
            Tool::Heading | Tool::Text => self.new_text(ctx, tool, pt, None),
            Tool::Sticky => {
                let s = note_size(self.sticky_tone) * k;
                new_note(self.sticky_tone, pt.x - s.x * 0.5, pt.y - s.y * 0.5, s.x, s.y, k)
            }
            Tool::Swatch => {
                let s = SWATCH * k;
                let mut i = BoardItem::new("swatch", (pt.x - s.x * 0.5).round(), (pt.y - s.y * 0.5).round(), s.x.round(), s.y.round());
                i.scale = Some(k);
                i.name = Some("Primary Accent".into());
                i.hex = Some("#3892BA".into());
                i
            }
            Tool::Section => {
                let mut i = BoardItem::new("section", pt.x - 200.0, pt.y - 140.0, 400.0, 280.0);
                i.title = Some("New Section".into());
                i.border_color = Some("#454552".into());
                i
            }
            Tool::Separator => {
                let mut i = BoardItem::new("separator", pt.x - 160.0, pt.y - 6.0, 320.0, 12.0);
                i.x1 = Some(0.0);
                i.y1 = Some(0.5);
                i.x2 = Some(1.0);
                i.y2 = Some(0.5);
                i.color = Some("#6B6B7A".into());
                i.thickness = Some(1.5);
                i
            }
            Tool::Shape => {
                let mut i = BoardItem::new("shape", pt.x - 80.0, pt.y - 60.0, 160.0, 120.0);
                i.shape_kind = Some("rect".into());
                i.fill = Some("#3892BA14".into());
                i.stroke = Some("#3892BA".into());
                i.stroke_width = Some(1.5);
                i.radius = Some(6.0);
                i
            }
            Tool::Arrow => {
                let mut i = BoardItem::new("arrow", pt.x - 60.0, pt.y - 50.0, 120.0, 100.0);
                i.x1 = Some(0.06);
                i.y1 = Some(0.88);
                i.x2 = Some(0.92);
                i.y2 = Some(0.10);
                i.color = Some("#3892BA".into());
                i.connector_style = Some("elbow".into());
                i
            }
            _ => return,
        };
        self.place_new(ctx, tool, item);
    }

    /// Empty text whose first line is centred on the pointer; `width` makes it wrap.
    fn new_text(&self, ctx: &egui::Context, tool: Tool, pt: Pos2, width: Option<f32>) -> BoardItem {
        let heading = tool == Tool::Heading;
        let mut i = BoardItem::new(if heading { "heading" } else { "text" }, pt.x - PAD_X, pt.y, width.unwrap_or(0.0), 0.0);
        i.is_heading = heading;
        i.auto_width = width.is_none();
        i.text = Some(String::new());
        i.font_size = Some(font_step(if heading { HEADING_FONT } else { TEXT_FONT } * self.reading_scale()));
        i.color = Some(self.default_text_color().into());
        i.align = Some("left".into());
        fit_text(&mut i, ctx);
        if width.is_none() {
            i.y -= i.h * 0.5;
        }
        i
    }

    fn place_new(&mut self, ctx: &egui::Context, tool: Tool, item: BoardItem) {
        let id = item.id.clone();
        self.add_item(item, true);
        self.tool = Tool::Select;
        if matches!(tool, Tool::Heading | Tool::Text | Tool::Sticky) {
            self.begin_edit(ctx, &id, true);
        } else if tool == Tool::Swatch {
            self.open_picker(picker::Of::Swatch(id), None, true);
        }
    }

    pub(super) fn create_tool_item_from_drag(&mut self, tool: Tool, start: Pos2, end: Pos2, shift: bool) {
        let ctx = &self.ctx.clone();
        let k = self.reading_scale();
        let item = match tool {
            Tool::Separator | Tool::Arrow => {
                let e = constrain_line(start, end, shift, self.vp.zoom);
                let min_x = start.x.min(e.x);
                let min_y = start.y.min(e.y);
                let rw = (e.x - start.x).abs();
                let rh = (e.y - start.y).abs();
                let pad = 6.0;
                let bw = (rw + if rw < 12.0 { pad * 2.0 } else { 0.0 }).max(16.0).round();
                let bh = (rh + if rh < 12.0 { pad * 2.0 } else { 0.0 }).max(14.0).round();
                let ox = if rw < 12.0 {
                    (min_x - (bw - rw) * 0.5).round()
                } else {
                    min_x.round()
                };
                let oy = if rh < 12.0 {
                    (min_y - (bh - rh) * 0.5).round()
                } else {
                    min_y.round()
                };
                let mut i = BoardItem::new(
                    if tool == Tool::Separator { "separator" } else { "arrow" },
                    ox,
                    oy,
                    bw,
                    bh,
                );
                i.x1 = Some((start.x - ox) / bw);
                i.y1 = Some((start.y - oy) / bh);
                i.x2 = Some((e.x - ox) / bw);
                i.y2 = Some((e.y - oy) / bh);
                if tool == Tool::Separator {
                    i.color = Some("#6B6B7A".into());
                    i.thickness = Some(1.5);
                } else {
                    i.color = Some("#3892BA".into());
                    i.connector_style = Some("elbow".into());
                    // Snap start & end to nearest object edge midpoints (FigJam connectors!)
                    let items = &self.active_board().items;
                    let max_d = 32.0 / self.vp.zoom;
                    if let Some((sid, sside, sp)) = nearest_connector_anchor(items, start, max_d, None) {
                        i.start_item_id = Some(sid);
                        i.start_side = Some(sside);
                        let _ = sp;
                    }
                    let excl = i.start_item_id.as_deref();
                    if let Some((eid, eside, ep)) = nearest_connector_anchor(items, end, max_d, excl) {
                        i.end_item_id = Some(eid);
                        i.end_side = Some(eside);
                        let _ = ep;
                    }
                }
                i
            }
            Tool::Text | Tool::Heading => {
                let w = (end.x - start.x).abs().round().max(48.0 * k);
                self.new_text(ctx, tool, pos2(start.x.min(end.x) + PAD_X, start.y.min(end.y)), Some(w))
            }
            Tool::Sticky => {
                let r = Rect::from_two_pos(start, end);
                let min_w = if STICKY_TONES[self.sticky_tone].0 == lined::TONE { 180.0 } else { 120.0 };
                new_note(self.sticky_tone, r.left(), r.top(), r.width().max(min_w * k), r.height().max(120.0 * k), k)
            }
            _ => {
                let (mut x2, mut y2) = (end.x, end.y);
                if shift && tool == Tool::Shape {
                    let dx = x2 - start.x;
                    let dy = y2 - start.y;
                    let side = dx.abs().max(dy.abs());
                    x2 = start.x + if dx >= 0.0 { side } else { -side };
                    y2 = start.y + if dy >= 0.0 { side } else { -side };
                }
                let x = start.x.min(x2).round();
                let y = start.y.min(y2).round();
                let w = (x2 - start.x).abs().round().max(40.0);
                let h = (y2 - start.y).abs().round().max(32.0);
                match tool {
                    Tool::Section => {
                        let mut s = BoardItem::new("section", x, y, w, h);
                        s.title = Some("New Section".into());
                        s.border_color = Some("#454552".into());
                        s
                    }
                    Tool::Shape => {
                        let mut s = BoardItem::new("shape", x, y, w, h);
                        s.shape_kind = Some("rect".into());
                        s.fill = Some("#3892BA14".into());
                        s.stroke = Some("#3892BA".into());
                        s.stroke_width = Some(1.5);
                        s.radius = Some(6.0);
                        s
                    }
                    Tool::Swatch => {
                        let mut s = BoardItem::new("swatch", x, y, w.max(96.0 * k), h.max(112.0 * k));
                        s.scale = Some(k);
                        s.name = Some("Primary Accent".into());
                        s.hex = Some("#3892BA".into());
                        s
                    }
                    _ => return,
                }
            }
        };
        self.place_new(ctx, tool, item);
    }

    /// A note joined to `target` by a connector.
    pub(super) fn quick_spawn_connected(&mut self, target: &BoardItem, side: u8) {
        let ctx = &self.ctx.clone();
        let (ap, norm) = item_anchor_world(target, side);
        let k = self.reading_scale();
        let s = note_size(self.sticky_tone) * k;
        let c = ap + norm * (Vec2::splat(72.0 * k) + s * 0.5);
        let note = new_note(self.sticky_tone, c.x - s.x * 0.5, c.y - s.y * 0.5, s.x, s.y, k);
        let note_id = note.id.clone();

        let mut arrow = BoardItem::new("arrow", ap.x.round(), ap.y.round(), 100.0, 40.0);
        arrow.color = Some("#3892BA".into());
        arrow.connector_style = Some("elbow".into());
        arrow.start_item_id = Some(target.id.clone());
        arrow.start_side = Some(side);
        arrow.end_item_id = Some(note_id.clone());
        arrow.end_side = Some((side + 2) % 4);

        self.add_item(note, false);
        self.add_item(arrow, false);
        self.undo_stack.pop(); // One undo removes both.
        self.selected = vec![note_id.clone()];
        self.begin_edit(ctx, &note_id, true);
    }

    /// Add a note of the same size and colour next to `from`, and start typing in it.
    pub(super) fn add_adjacent_note(&mut self, ctx: &egui::Context, from: &BoardItem, side: u8) {
        let dir = [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)][side as usize % 4];
        let base_h = from.min_h.unwrap_or(from.h);
        let mut r = Rect::from_min_size(pos2(from.x, from.y), vec2(from.w, from.h));
        let mut size = vec2(from.w, base_h);
        loop {
            let c = r.center() + dir * ((r.size() + size) * 0.5 + Vec2::splat(NOTE_GAP * scale_of(from)));
            let min = if dir.y == 0.0 { pos2(c.x - size.x * 0.5, from.y) } else { c - size * 0.5 };
            let next = Rect::from_min_size(min, size);
            let hit = self.active_board().items.iter().find(|i| {
                is_sticky(i) && next.shrink(1.0).intersects(Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h)))
            });
            match hit {
                Some(o) => r = Rect::from_min_size(pos2(o.x, o.y), vec2(o.w, o.h)),
                None => {
                    r = next;
                    break;
                }
            }
        }
        size = r.size();
        let mut note = new_note(self.sticky_tone, r.left(), r.top(), size.x, size.y, scale_of(from));
        if from.scale.is_some() {
            note.font_size = from.font_size; // Also when its writing was made larger or smaller.
        }
        note.tone = from.tone.clone();
        note.bg = from.bg.clone();
        note.fg = from.fg.clone();
        note.rotation = 0.0;
        let id = note.id.clone();
        self.add_item(note, true);
        self.begin_edit(ctx, &id, true);
    }

    /// Screen positions of the four "add a note" buttons around the selected note.
    pub(super) fn note_plus_buttons(&self, pointer: Option<Pos2>) -> Option<(BoardItem, [Pos2; 4])> {
        if self.selected.len() != 1 || self.editing_id.is_some() || self.tool != Tool::Select {
            return None;
        }
        let it = self.active_board().items.iter().find(|i| i.id == self.selected[0] && is_sticky(i) && !i.locked)?;
        let r = self.item_screen_rect(it);
        if it.rotation.abs() > 0.01 || r.width() < 48.0 || !r.expand(56.0).contains(pointer?) {
            return None;
        }
        // Outside the ring that starts a rotation.
        let d = 42.0;
        let c = r.center();
        Some((
            it.clone(),
            [pos2(c.x, r.top() - d), pos2(r.right() + d, c.y), pos2(c.x, r.bottom() + d), pos2(r.left() - d, c.y)],
        ))
    }

    /* ---------------- editing ---------------- */

    pub(super) fn begin_edit(&mut self, ctx: &egui::Context, id: &str, created: bool) {
        self.finish_edit();
        let b = self.active_board();
        let Some(mut item) = b.items.iter().find(|i| i.id == id && !i.locked).cloned() else { return };
        let before = UndoSnapshot::of(b, self.undo_stack.last());
        let original = serde_json::to_string(&item).unwrap_or_default();
        self.editing_buf = match item.r#type.as_str() {
            "section" => item.title.clone().unwrap_or_default(),
            _ => format_text_display(item.text.as_deref().unwrap_or(""), item.bullet_list),
        };
        if item.bullet_list {
            self.editing_buf = normalize_bullets(&self.editing_buf, usize::MAX >> 2).0;
        }
        if !created {
            adopt_auto_width(&mut item, ctx);
        }
        if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| i.id == id) {
            slot.auto_width = item.auto_width;
        }
        // Existing text starts selected, so typing replaces it and a click places the cursor.
        let mut st = TextEditState::default();
        let n = self.editing_buf.chars().count();
        st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(if created { n } else { 0 }), CCursor::new(n))));
        st.store(ctx, Self::editor_id(id));
        self.editing_id = Some(id.into());
        self.edit = Some(EditSession { id: id.into(), before, original, created, first_frame: true });
        ctx.request_repaint();
    }

    fn editor_id(item_id: &str) -> Id {
        Id::new(("inline_text", item_id))
    }

    /// Leave the inline editor, keeping what was typed. Text left empty disappears.
    pub(super) fn finish_edit(&mut self) {
        self.editing_id = None;
        self.edit_rect = Rect::NOTHING;
        let Some(s) = self.edit.take() else { return };
        if self.state.active_board_id != s.before.board_id {
            return;
        }
        let buf = std::mem::take(&mut self.editing_buf);
        let Some(pos) = self.active_board().items.iter().position(|i| i.id == s.id) else { return };
        let item = &mut self.active_board_mut().items[pos];
        match item.r#type.as_str() {
            "section" => item.title = Some(buf),
            "arrow" => item.text = Some(buf.trim().to_string()).filter(|t| !t.is_empty()),
            _ => {}
        }
        let gone = is_textual(item) && item.text.as_deref().unwrap_or("").trim().is_empty();
        let changed = serde_json::to_string(item).unwrap_or_default() != s.original;
        if gone {
            self.active_board_mut().items.remove(pos);
            self.selected.retain(|i| *i != s.id);
            if s.created {
                // It never really existed, so neither should its undo step.
                if self.undo_stack.last().is_some_and(|u| u.items.iter().all(|i| i.id != s.id)) {
                    self.undo_stack.pop();
                }
                self.schedule_save();
                return;
            }
        }
        if !s.created && (changed || gone) {
            self.undo_stack.push(s.before);
            if self.undo_stack.len() > MAX_HISTORY {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
        if changed || gone {
            self.active_board_mut().updated_at = now_ms();
            self.schedule_save();
        }
    }

    /// Store the editor's text in the item and refit its box.
    fn sync_edit(&mut self, ctx: &egui::Context, id: &str) {
        let buf = self.editing_buf.clone();
        if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| i.id == id) {
            slot.text = Some(if slot.bullet_list { strip_bullets(&buf) } else { buf });
            fit_text(slot, ctx);
        }
        self.schedule_save();
        ctx.request_repaint();
    }

    pub(super) fn draw_inline_editor(&mut self, ctx: &egui::Context, p: &Painter, layer: LayerId, light: bool) {
        match (&self.edit, self.editing_id.clone()) {
            (None, None) => return,
            (None, Some(id)) => self.begin_edit(ctx, &id, false),
            // Something else closed the editor (another tool, a menu command).
            (Some(s), now) if now.as_deref() != Some(s.id.as_str()) => self.finish_edit(),
            _ => {}
        }
        let Some(eid) = self.editing_id.clone() else { return };
        let Some(mut item) = self.active_board().items.iter().find(|i| i.id == eid).cloned() else {
            self.edit = None;
            self.editing_id = None;
            return;
        };
        let wid = Self::editor_id(&eid);
        let first = self.edit.as_mut().is_some_and(|s| std::mem::replace(&mut s.first_frame, false));
        let elsewhere = ctx.memory(|m| m.focused()).is_some_and(|f| f != wid) && !first;
        let singleline = matches!(item.r#type.as_str(), "section" | "arrow");
        let (done, tab) = ctx.input_mut(|i| {
            let enter = i.consume_key(Modifiers::COMMAND, Key::Enter)
                || (singleline && i.consume_key(Modifiers::NONE, Key::Enter));
            let tab = is_sticky(&item) && i.consume_key(Modifiers::NONE, Key::Tab);
            (enter || i.key_pressed(Key::Escape), tab)
        });
        if done || tab || elsewhere || self.modal.is_some() || self.lightbox.is_some() {
            self.finish_edit();
            if let Some(it) = self.active_board().items.iter().find(|i| i.id == eid).cloned() {
                self.paint_item(p, &it, light);
                if tab {
                    self.add_adjacent_note(ctx, &it, 1);
                }
            }
            ctx.request_repaint();
            return;
        }
        ctx.memory_mut(|m| m.request_focus(wid));

        if singleline {
            let r = if item.r#type == "arrow" {
                let (a, _, b, _) = arrow_endpoints_world(&self.active_board().items, &item);
                Rect::from_center_size(self.world_to_screen(a.lerp(b, 0.5)), vec2(180.0, 24.0))
            } else {
                self.paint_item(p, &item, light);
                let chev = section_collapse_rect(self.item_screen_rect(&item));
                Rect::from_min_size(pos2(chev.right() + 2.0, chev.center().y - 12.0), vec2(220.0, 24.0))
            };
            self.edit_rect = r;
            p.rect_filled(r, 5.0, th().elevated);
            p.rect_stroke(r, 5.0, Stroke::new(1.0_f32, th().accent), StrokeKind::Inside);
            let mut ui = self.editor_ui(ctx, layer, r.shrink2(vec2(7.0, 4.0)));
            ui.add(
                egui::TextEdit::singleline(&mut self.editing_buf)
                    .id(wid)
                    .frame(false)
                    .margin(egui::Margin::ZERO)
                    .font(FontId::proportional(12.0))
                    .text_color(th().text)
                    .desired_width(f32::INFINITY),
            );
            return;
        }

        // Editing happens upright; the tilt comes back when the editor closes.
        item.rotation = 0.0;
        let zoom = self.vp.zoom;
        let rect = self.item_screen_rect(&item);
        self.edit_rect = rect;
        if is_sticky(&item) {
            let mut paper = item.clone();
            paper.text = None;
            self.paint_text_item(p, &paper);
        }
        let outline = rect.expand(if is_sticky(&item) { 2.0 } else { 1.0 });
        p.rect_stroke(outline, 2.0, Stroke::new(1.5_f32, self.board_accent()), StrokeKind::Outside);

        let color = text_color(&item);
        let (at, box_w, fs) = place_text(ctx, &item, &self.editing_buf, rect, zoom);
        let empty = matches!(self.editing_buf.as_str(), "" | "• ");
        if empty {
            let mut ghost = item.clone();
            (ghost.underline, ghost.strikethrough, ghost.auto_width) = (false, false, true);
            let hint = format_text_display("Type something", item.bullet_list);
            let faint = color.gamma_multiply(0.4 * (self.unrolled(&eid) * 1.6 - 0.6).max(0.0));
            let g = text_galley(ctx, &ghost, &hint, fs, box_w, faint);
            let dx = (box_w - g.rect.width()).min(0.0) * align_factor(&item);
            paint_galley(p, &item, g, at + vec2(dx, 0.0), rect.center(), faint, zoom);
        }
        // Room for the characters typed this frame, before the box has caught up.
        let w = if item.auto_width { box_w + 6.0 * fs } else { box_w };
        let mut ui = self.editor_ui(ctx, layer, Rect::from_min_size(at, vec2(w, rect.height().max(fs * 2.0))));
        ui.visuals_mut().text_cursor.stroke = Stroke::new((fs * 0.08).clamp(1.5, 4.0), color);
        let mut layouter = |ui: &egui::Ui, s: &str, _: f32| text_galley(ui.ctx(), &item, s, fs, box_w, color);
        let out = egui::TextEdit::multiline(&mut self.editing_buf)
            .id(wid)
            .frame(false)
            .margin(egui::Margin::ZERO)
            .font(crate::fonts::board(fs))
            .desired_width(w)
            .desired_rows(1)
            .layouter(&mut layouter)
            .show(&mut ui);
        if item.bold || item.is_heading || item.r#type == "heading" {
            // Same second pass that makes painted text bold.
            let g = text_galley(ctx, &item, &self.editing_buf, fs, box_w, color);
            p.galley(at + vec2(bold_offset(zoom), 0.0), g, color);
        }
        if out.response.changed() {
            if item.bullet_list {
                let cur = out.cursor_range.map_or(0, |c| c.primary.ccursor.index);
                let (text, cur) = normalize_bullets(&self.editing_buf, cur);
                if text != self.editing_buf {
                    self.editing_buf = text;
                    let mut st = out.state.clone();
                    st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(cur))));
                    st.store(ctx, wid);
                }
            }
            self.sync_edit(ctx, &eid);
        }
    }

    fn editor_ui(&self, ctx: &egui::Context, layer: LayerId, r: Rect) -> egui::Ui {
        let b = egui::UiBuilder::new().max_rect(r).layer_id(layer);
        let mut ui = egui::Ui::new(ctx.clone(), Id::new("inline_edit_ui"), b);
        ui.set_clip_rect(self.canvas_rect);
        ui
    }

    /* ---------------- styling ---------------- */

    /// Change one text item or note: an undo step of its own, or part of the running edit.
    fn restyle(&mut self, ctx: &egui::Context, id: &str, change: impl FnOnce(&mut BoardItem)) {
        let editing = self.editing_id.as_deref() == Some(id);
        if !editing {
            self.push_undo();
        }
        let mut list = None;
        if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| i.id == id) {
            adopt_auto_width(slot, ctx);
            let was = slot.bullet_list;
            change(slot);
            fit_text(slot, ctx);
            list = (was != slot.bullet_list).then_some(slot.bullet_list);
        }
        if let (true, Some(on)) = (editing, list) {
            self.editing_buf = if on {
                normalize_bullets(&self.editing_buf, usize::MAX >> 2).0
            } else {
                strip_bullets(&self.editing_buf)
            };
            let mut st = TextEditState::default();
            st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(self.editing_buf.chars().count()))));
            st.store(ctx, Self::editor_id(id));
        }
        self.schedule_save();
        ctx.request_repaint();
    }

    pub(super) fn toggle_text_prop(&mut self, item_id: &str, prop: &str, p: &Painter) {
        self.restyle(p.ctx(), item_id, |slot| match prop {
            "bold" => slot.bold = !slot.bold,
            "italic" => slot.italic = !slot.italic,
            "underline" => slot.underline = !slot.underline,
            "strike" => slot.strikethrough = !slot.strikethrough,
            "heading" => {
                let next_h = !(slot.is_heading || slot.r#type == "heading");
                slot.is_heading = next_h;
                slot.r#type = if next_h { "heading" } else { "text" }.into();
                slot.font_size = Some(other_size(slot, next_h));
            }
            "bullet" => slot.bullet_list = !slot.bullet_list,
            "align" => {
                slot.align = Some(
                    match slot.align.as_deref() {
                        Some("center") => "right",
                        Some("right") => "left",
                        _ => "center",
                    }
                    .into(),
                )
            }
            "smaller" | "larger" => {
                let step = if prop == "larger" { 1.2 } else { 1.0 / 1.2 };
                slot.font_size = Some(font_step(base_font(slot) * step).clamp(2.0, 400.0));
            }
            _ => {}
        });
    }

    /// Bold, italic, lists, alignment and size, for text and notes. Works while editing too.
    pub(super) fn text_style_buttons(&mut self, ui: &mut egui::Ui, it: &BoardItem) {
        let is_h = it.is_heading || it.r#type == "heading";
        let align = match it.align.as_deref() {
            Some("center") => Icon::AlignCenterH,
            Some("right") => Icon::AlignRight,
            _ => Icon::AlignLeft,
        };
        for (prop, icon, on, tip) in [
            ("bold", Icon::Bold, it.bold, "Bold"),
            ("italic", Icon::Italic, it.italic, "Italic"),
            ("underline", Icon::Underline, it.underline, "Underline"),
            ("strike", Icon::Strikethrough, it.strikethrough, "Strikethrough"),
            ("heading", Icon::Heading, is_h, "Toggle Heading"),
            ("bullet", Icon::BulletList, it.bullet_list, "Bulleted List"),
            ("align", align, false, "Text Alignment (left / center / right)"),
            ("smaller", Icon::Minus, false, "Smaller Text"),
            ("larger", Icon::Plus, false, "Larger Text"),
        ] {
            if prop == "heading" && is_sticky(it) {
                continue;
            }
            if ui_icon_btn(ui, icon, 13.0, 26.0, on, false, tip).clicked() {
                self.toggle_text_prop(&it.id, prop, ui.painter());
            }
        }
    }

    /// The note's colour, opening a palette of all note colours.
    pub(super) fn sticky_color_buttons(&mut self, ui: &mut egui::Ui, item: &BoardItem) {
        let col = |hex: &str| parse_hex(hex).unwrap_or(Color32::LIGHT_YELLOW);
        let (r, resp) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
        ui.painter().circle_filled(r.center(), 8.0, col(item.bg.as_deref().unwrap_or("#E6DEC8")));
        if lined::is_lined(item) {
            lined::paint_chip(ui.painter(), r.center(), 8.0);
        }
        ui.painter().circle_stroke(r.center(), 8.0, Stroke::new(1.5_f32, th().ink(if resp.hovered() { 160 } else { 70 })));
        let resp = resp.on_hover_text("Note Colour");
        let popup = ui.make_persistent_id("sticky_colors");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        let mut pick = None;
        egui::popup::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(5.0 * 28.0);
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for row in 0..STICKY_TONES.len().div_ceil(5) {
                ui.horizontal(|ui| {
                    for (i, (id, name, bg, _)) in STICKY_TONES.iter().enumerate().skip(row * 5).take(5) {
                        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                        let on = item.tone.as_deref() == Some(*id);
                        let ring = if on { Stroke::new(2.0_f32, th().accent) } else { Stroke::new(1.0_f32, th().ink(60)) };
                        ui.painter().circle_filled(r.center(), if resp.hovered() { 11.0 } else { 9.5 }, col(bg));
                        ui.painter().circle_stroke(r.center(), if on || resp.hovered() { 11.5 } else { 9.5 }, ring);
                        if *id == lined::TONE {
                            lined::paint_chip(ui.painter(), r.center(), 9.0);
                        }
                        if resp.on_hover_text(*name).clicked() {
                            pick = Some(i);
                        }
                    }
                });
            }
        });
        if let Some(i) = pick {
            ui.memory_mut(|m| m.close_popup());
            self.set_sticky_tone(ui.ctx(), &item.id, i);
        }
    }

    pub(super) fn set_sticky_tone(&mut self, ctx: &egui::Context, item_id: &str, tone: usize) {
        let (id, _, bg, fg) = STICKY_TONES[tone];
        self.sticky_tone = tone; // New notes use the colour picked last.
        let old = self.active_board().items.iter().find(|i| i.id == item_id && i.tone.as_deref() != Some(id)).cloned();
        self.restyle(ctx, item_id, |s| {
            s.tone = Some(id.into());
            s.bg = Some(bg.into());
            s.fg = Some(fg.into());
            let least = lined::SIZE.x * base_font(s) / STICKY_FONT;
            if id == lined::TONE && s.w < least {
                // Room for the margin and a few words; no smaller than a new sheet.
                let h = s.min_h.unwrap_or(s.h);
                s.min_h = Some(h);
                resize_around(s, least, h, 0.0, 0.0);
            }
        });
        if let Some(old) = old {
            self.show_recolor(old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullets_follow_typing() {
        assert_eq!(normalize_bullets("a", 1), ("• a".into(), 3));
        // Enter starts a new bullet, and the cursor lands behind it.
        assert_eq!(normalize_bullets("• a\n", 4), ("• a\n• ".into(), 6));
        // Backspace on the empty bullet (its space is gone) returns to the line above.
        assert_eq!(normalize_bullets("• a\n•", 5), ("• a".into(), 3));
        assert_eq!(normalize_bullets("• a\n•bc\n• d", 5), ("• abc\n• d".into(), 3));
        assert_eq!(strip_bullets("• a\n\n• b"), "a\n\nb");
        assert_eq!(format_text_display("a\n\nb", true), "• a\n\n• b");
    }
}
