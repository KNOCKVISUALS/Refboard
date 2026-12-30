use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_HISTORY: usize = 50;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn uid(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = now_ms();
    format!("{prefix}_{t:x}_{c:x}")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub active_board_id: String,
    #[serde(default)]
    pub settings: Settings,
    /// Lists from older versions. Nothing shows them, they only stay in the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub palettes: Vec<serde_json::Value>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub boards: Vec<Board>,
}

fn default_version() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_grid")]
    pub grid_mode: String,
    #[serde(default = "default_true")]
    pub snap_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_save: bool,
    #[serde(default = "default_one")]
    pub canvas_opacity: f32,
    #[serde(default)]
    pub pin_topbar: bool,
    #[serde(default = "default_gap")]
    pub arrange_gap: f32,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default = "default_motion")]
    pub motion: String,
    #[serde(default)]
    pub welcomed: bool,
    /// Boards made before a board could follow the theme have moved over.
    #[serde(default)]
    pub boards_follow: bool,
    #[serde(default)]
    pub show_fps: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub tray_told: bool,
    #[serde(default = "default_true")]
    pub global_keys: bool,
    #[serde(default = "default_key_show")]
    pub key_show: String,
    #[serde(default = "default_key_paste")]
    pub key_paste: String,
    #[serde(default = "default_key_click_through")]
    pub key_click_through: String,
    #[serde(default = "default_key_eyedropper")]
    pub key_eyedropper: String,
}

impl AppState {
    /// Boards that still have the old default background take the one of the theme, once.
    pub fn follow_theme(&mut self) {
        if std::mem::replace(&mut self.settings.boards_follow, true) {
            return;
        }
        for b in &mut self.boards {
            let sample = b.background == "bg-graphite" && b.preset == "brand-identity";
            if b.background == "bg-charcoal" || sample {
                b.background = BG_THEME.into();
            }
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            grid_mode: default_grid(),
            snap_enabled: true,
            auto_save: true,
            canvas_opacity: 1.0,
            pin_topbar: false,
            arrange_gap: default_gap(),
            theme: "refboard".into(),
            auto_update: true,
            motion: default_motion(),
            welcomed: false,
            boards_follow: true,
            show_fps: false,
            close_to_tray: true,
            tray_told: false,
            global_keys: true,
            key_show: default_key_show(),
            key_paste: default_key_paste(),
            key_click_through: default_key_click_through(),
            key_eyedropper: default_key_eyedropper(),
        }
    }
}

fn default_grid() -> String {
    "none".into()
}
fn default_true() -> bool {
    true
}
fn default_one() -> f32 {
    1.0
}
fn default_gap() -> f32 {
    12.0
}
fn default_motion() -> String {
    "full".into()
}
fn default_key_show() -> String {
    "Ctrl+Shift+F7".into()
}
fn default_key_paste() -> String {
    "Ctrl+Shift+F6".into()
}
fn default_key_click_through() -> String {
    "Ctrl+Shift+F8".into()
}
fn default_key_eyedropper() -> String {
    "Ctrl+Shift+F9".into()
}
fn default_theme() -> String {
    "studio".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub id: String,
    #[serde(default = "default_image_type")]
    pub r#type: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub thumb_name: Option<String>,
    #[serde(default = "default_w")]
    pub width: u32,
    #[serde(default = "default_h")]
    pub height: u32,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub palette: Vec<String>,
    #[serde(default)]
    pub collection_id: Option<String>,
    #[serde(default)]
    pub created_at: u64,
}

fn default_image_type() -> String {
    "image".into()
}
fn default_w() -> u32 {
    800
}
fn default_h() -> u32 {
    600
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "default_one")]
    pub zoom: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub id: String,
    pub name: String,
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default = "default_accent_hex")]
    pub color: String,
    #[serde(default = "default_bg")]
    pub background: String,
    #[serde(default)]
    pub grayscale: bool,
    #[serde(default)]
    pub viewport: Viewport,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub items: Vec<BoardItem>,
}

fn default_preset() -> String {
    "art-direction".into()
}
fn default_accent_hex() -> String {
    "#3892BA".into()
}
fn default_bg() -> String {
    BG_THEME.into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardItem {
    pub id: String,
    pub r#type: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "default_item_w")]
    pub w: f32,
    #[serde(default = "default_item_h")]
    pub h: f32,
    #[serde(default)]
    pub z: i32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub fit: Option<String>,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub crop: Option<[f32; 4]>,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub flip_v: bool,
    #[serde(default)]
    pub grayscale: bool,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub font_size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub align: Option<String>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strikethrough: bool,
    #[serde(default)]
    pub is_heading: bool,
    #[serde(default)]
    pub bullet_list: bool,
    #[serde(default)]
    pub auto_width: bool,
    #[serde(default)]
    pub min_h: Option<f32>,
    #[serde(default)]
    pub tone: Option<String>,
    #[serde(default)]
    pub bg: Option<String>,
    #[serde(default)]
    pub fg: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub hex: Option<String>,
    #[serde(default)]
    pub colors: Option<Vec<String>>,
    #[serde(default)]
    pub border_color: Option<String>,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub stroke: Option<String>,
    #[serde(default)]
    pub stroke_width: Option<f32>,
    #[serde(default)]
    pub shape_kind: Option<String>,
    #[serde(default)]
    pub radius: Option<f32>,
    #[serde(default)]
    pub x1: Option<f32>,
    #[serde(default)]
    pub y1: Option<f32>,
    #[serde(default)]
    pub x2: Option<f32>,
    #[serde(default)]
    pub y2: Option<f32>,
    #[serde(default)]
    pub thickness: Option<f32>,
    /// The path of a stroke, as parts of its width and height.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(default)]
    pub start_item_id: Option<String>,
    #[serde(default)]
    pub start_side: Option<u8>,
    #[serde(default)]
    pub end_item_id: Option<String>,
    #[serde(default)]
    pub end_side: Option<u8>,
    #[serde(default)]
    pub connector_style: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
}

fn default_item_w() -> f32 {
    240.0
}
fn default_item_h() -> f32 {
    160.0
}

impl BoardItem {
    pub fn new(kind: &str, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            id: uid("obj"),
            r#type: kind.into(),
            x,
            y,
            w,
            h,
            z: 0,
            rotation: 0.0,
            locked: false,
            group_id: None,
            asset_id: None,
            fit: None,
            caption: None,
            crop: None,
            flip_h: false,
            flip_v: false,
            grayscale: false,
            text: None,
            title: None,
            label: None,
            font_size: None,
            scale: None,
            color: None,
            align: None,
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            is_heading: false,
            bullet_list: false,
            auto_width: false,
            min_h: None,
            tone: None,
            bg: None,
            fg: None,
            name: None,
            hex: None,
            colors: None,
            border_color: None,
            collapsed: false,
            fill: None,
            stroke: None,
            stroke_width: None,
            shape_kind: None,
            radius: None,
            x1: None,
            y1: None,
            x2: None,
            y2: None,
            thickness: None,
            points: Vec::new(),
            opacity: None,
            start_item_id: None,
            start_side: None,
            end_item_id: None,
            end_side: None,
            connector_style: None,
            source_url: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct UndoSnapshot {
    pub board_id: String,
    pub items: Vec<Arc<BoardItem>>,
    pub background: String,
    pub also: Option<Box<UndoSnapshot>>,
}

impl UndoSnapshot {
    pub fn of(board: &Board, neighbour: Option<&UndoSnapshot>) -> Self {
        let known: HashMap<&str, &Arc<BoardItem>> = neighbour
            .filter(|n| n.board_id == board.id)
            .map(|n| n.items.iter().map(|i| (i.id.as_str(), i)).collect())
            .unwrap_or_default();
        let items = board
            .items
            .iter()
            .map(|i| match known.get(i.id.as_str()) {
                Some(&k) if **k == *i => k.clone(),
                _ => Arc::new(i.clone()),
            })
            .collect();
        Self { board_id: board.id.clone(), items, background: board.background.clone(), also: None }
    }

    pub fn into_items(self) -> Vec<BoardItem> {
        self.items.into_iter().map(|i| Arc::try_unwrap(i).unwrap_or_else(|i| (*i).clone())).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workspace {
    Reference,
    Moodboard,
    Whiteboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pan,
    Heading,
    Text,
    Sticky,
    Swatch,
    Section,
    Separator,
    Shape,
    Ellipse,
    Arrow,
    Zoom,
    Brush,
    Highlighter,
    Eraser,
}

/// The background that takes its colour from the theme. The others stay as they are in every theme.
pub const BG_THEME: &str = "bg-theme";

pub const PS_BACKGROUNDS: &[(&str, &str, Color32)] = &[
    ("bg-pure-dark", "Pure Black", Color32::from_rgb(0x00, 0x00, 0x00)),
    ("bg-charcoal", "Charcoal", Color32::from_rgb(0x1D, 0x1D, 0x1D)),
    ("bg-graphite", "Dark Gray", Color32::from_rgb(0x28, 0x28, 0x28)),
    ("bg-warm-dark", "Medium Gray", Color32::from_rgb(0x53, 0x53, 0x53)),
    ("bg-slate", "Light Gray", Color32::from_rgb(0xB8, 0xB8, 0xB8)),
    ("bg-studio-light", "Pure White", Color32::from_rgb(0xFF, 0xFF, 0xFF)),
];

pub fn bg_color(id: &str) -> Color32 {
    if id == BG_THEME {
        return crate::theme::th().board;
    }
    for (bid, _, col) in PS_BACKGROUNDS {
        if *bid == id {
            return *col;
        }
    }
    Color32::from_rgb(0x1D, 0x1D, 0x1D)
}

/// How light a board is. The two greys in the middle need stronger inks than the ends.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Dark,
    Medium,
    Gray,
    Light,
}

impl Tone {
    pub fn of(id: &str) -> Self {
        match id {
            "bg-warm-dark" => Self::Medium,
            "bg-slate" => Self::Gray,
            "bg-studio-light" => Self::Light,
            BG_THEME if crate::theme::th().light => Self::Light,
            _ => Self::Dark,
        }
    }

    pub fn light(self) -> bool {
        matches!(self, Self::Gray | Self::Light)
    }

    /// The colour of quiet words that lie on the bare board.
    pub fn quiet(self) -> Color32 {
        Color32::from_gray([0xA8, 0xD8, 0x44, 0x54][self as usize])
    }
}

pub fn is_light_bg(id: &str) -> bool {
    Tone::of(id).light()
}

pub const STICKY_TONES: &[(&str, &str, &str, &str)] = &[
    ("yellow", "Yellow", "#FFE299", "#1E1E1E"),
    ("orange", "Orange", "#FFD3A8", "#1E1E1E"),
    ("red", "Red", "#FFC7C2", "#1E1E1E"),
    ("pink", "Pink", "#FFC2EC", "#1E1E1E"),
    ("violet", "Violet", "#DCCCFF", "#1E1E1E"),
    ("blue", "Blue", "#A8DAFF", "#1E1E1E"),
    ("teal", "Teal", "#B3F4EF", "#1E1E1E"),
    ("green", "Green", "#B3EFBD", "#1E1E1E"),
    ("gray", "Gray", "#E6E6E6", "#1E1E1E"),
    ("paper", "Warm Paper", "#E6DEC8", "#23201A"),
    ("sage", "Muted Sage", "#C9D8CB", "#1C241E"),
    ("slate", "Cool Slate", "#C7D2E2", "#1B212A"),
    ("blush", "Soft Clay", "#E2CFC8", "#2A1F1C"),
    ("charcoal", "Ink Dark", "#2A2A32", "#ECECEF"),
    ("lined", "Lined Paper", "#F5F5F0", "#000000"),
];

pub const BOARD_PRESETS: &[(&str, &str, &str)] = &[
    ("brand-identity", "Brand Identity", "#4E8DF5"),
    ("poster-design", "Poster Design", "#E07A5F"),
    ("album-artwork", "Album Artwork", "#9B7EDE"),
    ("editorial", "Editorial", "#6FB98F"),
    ("typography", "Typography", "#D8A04A"),
    ("packaging", "Packaging", "#58B4C4"),
    ("ui-inspiration", "UI Inspiration", "#5E81F4"),
    ("photography", "Photography", "#B8B8C2"),
    ("art-direction", "Art Direction", "#D96B98"),
];

pub fn parse_hex(input: &str) -> Option<Color32> {
    let h = input.trim().trim_start_matches('#');
    // people paste all kinds of stuff in here
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    if h.len() == 3 {
        let r = u8::from_str_radix(&h[0..1].repeat(2), 16).ok()?;
        let g = u8::from_str_radix(&h[1..2].repeat(2), 16).ok()?;
        let b = u8::from_str_radix(&h[2..3].repeat(2), 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else if h.len() == 6 {
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else if h.len() == 8 {
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        let a = u8::from_str_radix(&h[6..8], 16).ok()?;
        Some(Color32::from_rgba_unmultiplied(r, g, b, a))
    } else {
        None
    }
}

pub fn normalize_hex(input: &str) -> Option<String> {
    let c = parse_hex(input)?;
    Some(format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()))
}

pub fn color_to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn normalize_angle(deg: f32) -> f32 {
    let mut a = deg.rem_euclid(360.0);
    if a > 180.0 {
        a -= 360.0;
    }
    if a.abs() < 0.05 {
        0.0
    } else {
        (a * 10.0).round() / 10.0
    }
}

pub fn default_state() -> AppState {
    let ref_id = uid("brd");
    let mood_id = uid("brd");
    let t = now_ms();

    let mut sec = BoardItem::new("section", -380.0, -210.0, 760.0, 400.0);
    sec.z = 0;
    sec.title = Some("Creative Direction".into());
    sec.border_color = Some("#3A3A44".into());

    let mut hdg = BoardItem::new("heading", -348.0, -176.0, 440.0, 46.0);
    hdg.z = 1;
    hdg.text = Some("Quiet, Editorial, Tactile.".into());
    hdg.font_size = Some(28.0);
    hdg.color = Some("#ECECEF".into());

    let mut txt = BoardItem::new("text", -348.0, -120.0, 380.0, 72.0);
    txt.z = 2;
    txt.text = Some("Combine high-contrast neutral photography with restrained studio blues, generous negative space, and clean grotesque typography.".into());
    txt.font_size = Some(13.0);
    txt.color = Some("#A0A0AA".into());

    let mut sep = BoardItem::new("separator", -348.0, -28.0, 690.0, 12.0);
    sep.z = 3;
    sep.color = Some("#3F3F4A".into());

    let mut st = BoardItem::new("sticky", -348.0, 4.0, 210.0, 146.0);
    st.z = 4;
    st.label = Some("Note".into());
    st.text = Some("Drop your key visual references here, then extract a palette directly into this board.".into());
    st.tone = Some("paper".into());
    st.bg = Some("#E6DEC8".into());
    st.fg = Some("#23201A".into());

    let mut sw1 = BoardItem::new("swatch", -110.0, 4.0, 112.0, 146.0);
    sw1.z = 5;
    sw1.name = Some("Studio Charcoal".into());
    sw1.hex = Some("#1A1A1D".into());

    let mut sw2 = BoardItem::new("swatch", 16.0, 4.0, 112.0, 146.0);
    sw2.z = 6;
    sw2.name = Some("Accent Blue".into());
    sw2.hex = Some("#3892BA".into());

    let mut sw3 = BoardItem::new("swatch", 142.0, 4.0, 112.0, 146.0);
    sw3.z = 7;
    sw3.name = Some("Warm Bone".into());
    sw3.hex = Some("#E6DEC8".into());

    AppState {
        version: 1,
        active_board_id: ref_id.clone(),
        settings: Settings::default(),
        collections: vec![],
        palettes: vec![],
        assets: vec![],
        boards: vec![
            Board {
                id: ref_id,
                name: "Studio References".into(),
                preset: "art-direction".into(),
                color: "#3892BA".into(),
                background: BG_THEME.into(),
                grayscale: false,
                viewport: Viewport::default(),
                created_at: t,
                updated_at: t,
                items: vec![],
            },
            Board {
                id: mood_id,
                name: "Brand Direction 01".into(),
                preset: "brand-identity".into(),
                color: "#D8A04A".into(),
                background: BG_THEME.into(),
                grayscale: false,
                viewport: Viewport::default(),
                created_at: t,
                updated_at: t,
                items: vec![sec, hdg, txt, sep, st, sw1, sw2, sw3],
            },
        ],
    }
}

#[cfg(test)]
mod hex_tests {
    use super::parse_hex;

    #[test]
    fn odd_colour_codes_are_refused_without_a_crash() {
        for bad in ["\u{e9}a", "\u{e9}\u{e9}\u{e9}", "+12", "+12345", "", "#", "12345g", "\u{20ac}"] {
            assert!(parse_hex(bad).is_none(), "{bad}");
        }
        assert!(parse_hex("#4E8DF5").is_some() && parse_hex("abc").is_some());
    }
}
