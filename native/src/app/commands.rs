use super::*;

#[derive(Clone, Copy)]
pub(super) struct Chord(Key, u8);

const PLAIN: u8 = 0;
const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ANY_SHIFT: u8 = 4;
const ALT: u8 = 16;
const INK: u8 = 8;

fn shifted(key: Key) -> Option<Key> {
    match key {
        Key::OpenBracket => Some(Key::OpenCurlyBracket),
        Key::CloseBracket => Some(Key::CloseCurlyBracket),
        _ => None,
    }
}

impl Chord {
    fn pressed(self, i: &egui::InputState, view: Workspace) -> bool {
        let m = i.modifiers;
        (i.key_pressed(self.0) || shifted(self.0).is_some_and(|k| i.key_pressed(k)))
            && (m.ctrl || m.command) == (self.1 & CTRL != 0)
            && m.alt == (self.1 & ALT != 0)
            && (self.1 & ANY_SHIFT != 0 || m.shift == (self.1 & SHIFT != 0))
            && (view == Workspace::Whiteboard || self.1 & INK == 0)
    }

    fn label(self) -> String {
        let key = match self.0 {
            Key::Delete => on_mac("Del", "Delete"),
            Key::Escape => "Esc",
            Key::Minus => "-",
            Key::Slash => "/",
            Key::Backslash => "\\",
            Key::PageDown => "Page Down",
            Key::PageUp => "Page Up",
            k => k.symbol_or_name(),
        };
        let ctrl = match self.0 {
            _ if self.1 & CTRL == 0 => "",
            Key::Tab => "Ctrl+",
            _ => on_mac("Ctrl+", "Cmd+"),
        };
        let shift = if self.1 & SHIFT != 0 { "Shift+" } else { "" };
        let alt = if self.1 & ALT != 0 { on_mac("Alt+", "Option+") } else { "" };
        format!("{ctrl}{alt}{shift}{key}")
    }
}

pub(super) struct Action {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub icon: Option<Icon>,
    pub keys: &'static [Chord],
    also: &'static str,
}

const fn a(
    id: &'static str,
    name: &'static str,
    group: &'static str,
    icon: Option<Icon>,
    keys: &'static [Chord],
    also: &'static str,
) -> Action {
    Action { id, name, group, icon, keys, also }
}

const APP: &str = "Refboard";
const BOARD: &str = "Boards";
const ADD: &str = "Add";
const TOOL: &str = "Tools";
const EDIT: &str = "Edit";
const IMG: &str = "Images";
const ARR: &str = "Align and layout";
const VIEW: &str = "View";
const WIN: &str = "Window";

#[rustfmt::skip]
pub(super) const ACTIONS: &[Action] = &[
    a("palette", "Find anything", APP, None, &[Chord(Key::F, CTRL)], "search command palette"),
    a("shortcuts", "Keyboard shortcuts", APP, None, &[Chord(Key::Questionmark, ANY_SHIFT), Chord(Key::F1, PLAIN), Chord(Key::K, CTRL | ALT | SHIFT)], "keys help cheat sheet"),
    a("settings", "Settings…", APP, Some(Icon::Settings), &[Chord(Key::K, CTRL), Chord(Key::Comma, CTRL)], "preferences options"),
    a("window_settings", "Window settings…", APP, Some(Icon::PanelTop), &[], "opacity transparency always on top click through tray"),
    a("about", "About Refboard", APP, None, &[], "version credits licence notices"),
    a("global_keys", "Shortcuts in any program…", APP, None, &[], "global hotkeys system keys background tray"),
    a("themes", "Change theme…", APP, Some(Icon::Contrast), &[], "appearance colours dark light"),
    a("motion", "Motion: full, subtle or off", APP, None, &[], "animation effects reduce peel"),
    a("updates", "Check for updates…", APP, None, &[], "version"),
    a("backup", "Storage and backup…", APP, Some(Icon::Folder), &[], "library folder json export import"),
    a("welcome", "Welcome screen", APP, None, &[], "start intro tour help"),
    a("quit", "Quit Refboard", APP, None, &[Chord(Key::Q, CTRL)], "exit close end tray"),

    a("boards", "All boards", BOARD, Some(Icon::Grid), &[Chord(Key::B, CTRL)], "overview switch manage"),
    a("new_board", "New board…", BOARD, Some(Icon::Plus), &[Chord(Key::N, CTRL)], "create layout template"),
    a("new_whiteboard", "New whiteboard", BOARD, Some(Icon::Whiteboard), &[], "create blank draw sketch explain"),
    a("rename_board", "Rename board…", BOARD, Some(Icon::Type), &[Chord(Key::F2, PLAIN)], "name title"),
    a("dup_board", "Duplicate board", BOARD, Some(Icon::Copy), &[], "copy"),
    a("next_board", "Next board", BOARD, None, &[Chord(Key::Tab, CTRL)], "switch"),
    a("prev_board", "Previous board", BOARD, None, &[Chord(Key::Tab, CTRL | SHIFT)], "switch"),
    a("open", "Open board file…", BOARD, Some(Icon::Folder), &[Chord(Key::O, CTRL)], "refb load import"),
    a("export", "Save a copy…", BOARD, Some(Icon::Export), &[Chord(Key::S, CTRL | ALT), Chord(Key::S, CTRL | SHIFT)], "refb export board share file"),
    a("save", "Save", BOARD, None, &[Chord(Key::S, CTRL)], "write store keep"),
    a("picture", "Export image…", BOARD, Some(Icon::Canvas), &[Chord(Key::W, CTRL | ALT | SHIFT), Chord(Key::E, CTRL | ALT)], "png jpg jpeg image picture save share"),
    a("pages", "Export A4 pages…", BOARD, Some(Icon::Export), &[Chord(Key::E, CTRL | SHIFT)], "pdf png jpg jpeg image export share"),
    a("delete_board", "Delete board…", BOARD, Some(Icon::Trash), &[], "remove"),

    a("import", "Place images…", ADD, Some(Icon::Canvas), &[Chord(Key::P, CTRL | SHIFT)], "import add photo picture file open embedded"),
    a("paste", "Paste", ADD, Some(Icon::Copy), &[Chord(Key::V, CTRL)], "clipboard screenshot"),
    a("paste_place", "Paste in place", ADD, None, &[Chord(Key::V, CTRL | SHIFT)], "clipboard same position"),
    a("add_image_url", "Image from the web…", ADD, Some(Icon::Link), &[], "url download"),
    a("add_link", "Website link…", ADD, Some(Icon::Link), &[], "url reference bookmark"),

    a("t_select", "Selection tool", TOOL, Some(Icon::Pointer), &[Chord(Key::V, PLAIN)], "pointer move"),
    a("t_pan", "Hand tool", TOOL, Some(Icon::Hand), &[Chord(Key::H, PLAIN)], "hand move canvas pan"),
    a("t_brush", "Brush tool", TOOL, Some(Icon::Brush), &[Chord(Key::B, PLAIN)], "draw sketch freehand write whiteboard pen pencil paintbrush"),
    a("t_highlighter", "Highlighter tool", TOOL, Some(Icon::Highlighter), &[Chord(Key::B, SHIFT)], "draw marker mark whiteboard"),
    a("t_eraser", "Eraser tool", TOOL, Some(Icon::Eraser), &[Chord(Key::E, ANY_SHIFT)], "rub out remove stroke drawing whiteboard"),
    a("ink_smaller", "Decrease tool size", TOOL, None, &[Chord(Key::OpenBracket, INK)], "thinner brush eraser highlighter line width"),
    a("ink_larger", "Increase tool size", TOOL, None, &[Chord(Key::CloseBracket, INK)], "thicker brush eraser highlighter line width"),
    a("ink_swap", "Switch brush colors", TOOL, None, &[Chord(Key::X, INK)], "foreground background swap"),
    a("ink_default", "Default brush colors", TOOL, None, &[Chord(Key::D, INK)], "foreground background reset black white"),
    a("t_text", "Type tool", TOOL, Some(Icon::Type), &[Chord(Key::T, ANY_SHIFT)], "type write text"),
    a("t_heading", "Heading", TOOL, Some(Icon::Heading), &[], "title text"),
    a("t_sticky", "Note tool", TOOL, Some(Icon::Sticky), &[Chord(Key::N, ANY_SHIFT)], "post-it comment sticky"),
    a("t_swatch", "Swatch tool", TOOL, Some(Icon::Swatch), &[Chord(Key::S, PLAIN)], "color colour"),
    a("t_section", "Frame tool", TOOL, Some(Icon::Section), &[Chord(Key::K, PLAIN), Chord(Key::O, SHIFT)], "group area section artboard"),
    a("t_shape_group", "Shape tool", TOOL, Some(Icon::Square), &[Chord(Key::U, PLAIN)], "draw rectangle ellipse connector line arrow"),
    a("t_shape_cycle", "Next shape tool", TOOL, None, &[Chord(Key::U, SHIFT)], "draw cycle line arrow"),
    a("t_rect", "Rectangle tool", TOOL, Some(Icon::Square), &[Chord(Key::M, PLAIN)], "draw shape box square"),
    a("t_ellipse", "Ellipse tool", TOOL, Some(Icon::Ellipse), &[Chord(Key::L, PLAIN)], "draw shape circle oval"),
    a("t_line", "Line tool", TOOL, Some(Icon::Minus), &[Chord(Key::Backslash, PLAIN)], "draw segment separator"),
    a("t_arrow", "Arrow tool", TOOL, Some(Icon::Arrow), &[], "draw connector"),
    a("t_zoom", "Zoom tool", TOOL, Some(Icon::Zoom), &[Chord(Key::Z, PLAIN)], "magnify scrub"),
    a("eyedropper", "Eyedropper tool", TOOL, Some(Icon::Eyedropper), &[Chord(Key::I, PLAIN)], "eyedropper color sample hex pick colour"),

    a("undo", "Undo", EDIT, Some(Icon::Undo), &[Chord(Key::Z, CTRL)], "back revert"),
    a("redo", "Redo", EDIT, Some(Icon::Redo), &[Chord(Key::Z, CTRL | SHIFT), Chord(Key::Y, CTRL)], "again"),
    a("copy", "Copy", EDIT, Some(Icon::Copy), &[Chord(Key::C, CTRL)], "clipboard photoshop"),
    a("cut", "Cut", EDIT, None, &[Chord(Key::X, CTRL)], "clipboard move"),
    a("dup", "Duplicate", EDIT, Some(Icon::Copy), &[Chord(Key::J, CTRL)], "copy clone layer via"),
    a("del", "Delete", EDIT, Some(Icon::Trash), &[Chord(Key::Delete, ANY_SHIFT), Chord(Key::Backspace, ANY_SHIFT)], "remove"),
    a("sel_all", "Select all", EDIT, None, &[Chord(Key::A, CTRL)], ""),
    a("deselect", "Deselect", EDIT, None, &[Chord(Key::D, CTRL), Chord(Key::A, CTRL | SHIFT)], "none clear selection"),
    a("esc", "Cancel", EDIT, None, &[Chord(Key::Escape, ANY_SHIFT)], "stop leave"),
    a("group", "Group", EDIT, Some(Icon::Group), &[Chord(Key::G, CTRL)], "combine"),
    a("ungroup", "Ungroup", EDIT, Some(Icon::Ungroup), &[Chord(Key::G, CTRL | SHIFT)], "separate"),
    a("lock", "Lock or unlock", EDIT, Some(Icon::Lock), &[Chord(Key::Num2, CTRL), Chord(Key::Slash, CTRL)], "pin freeze"),
    a("unlock_all", "Unlock all", EDIT, None, &[Chord(Key::Num2, CTRL | ALT)], "free"),
    a("front", "Bring to front", EDIT, Some(Icon::BringFront), &[Chord(Key::CloseBracket, CTRL | SHIFT)], "order above layer arrange"),
    a("forward", "Bring forward", EDIT, None, &[Chord(Key::CloseBracket, CTRL)], "order above layer arrange up"),
    a("backward", "Send backward", EDIT, None, &[Chord(Key::OpenBracket, CTRL)], "order below layer arrange down"),
    a("back", "Send to back", EDIT, Some(Icon::SendBack), &[Chord(Key::OpenBracket, CTRL | SHIFT)], "order below layer arrange"),
    a("rot_cw", "Rotate 90° clockwise", EDIT, Some(Icon::RotateCw), &[Chord(Key::R, PLAIN)], "turn 90 clockwise right"),
    a("rot_ccw", "Rotate 90° counterclockwise", EDIT, Some(Icon::RotateCcw), &[Chord(Key::R, SHIFT)], "turn 90 counterclockwise left"),

    a("view_image", "View full size", IMG, Some(Icon::Maximize), &[], "focus compare lightbox zoom"),
    a("crop", "Crop tool", IMG, Some(Icon::Crop), &[Chord(Key::C, PLAIN)], "trim cut"),
    a("flip_h", "Flip horizontal", IMG, Some(Icon::FlipH), &[Chord(Key::H, SHIFT)], "mirror horizontally"),
    a("flip_v", "Flip vertical", IMG, Some(Icon::FlipV), &[Chord(Key::V, SHIFT)], "mirror vertically"),
    a("gray", "Grayscale", IMG, Some(Icon::Contrast), &[Chord(Key::U, CTRL | SHIFT)], "black white desaturate value"),
    a("cutout", "Remove background", IMG, Some(Icon::Cutout), &[], "remove bg cutout transparent"),
    a("palette_of", "Extract palette", IMG, Some(Icon::Palette), &[], "colours colors swatches"),

    a("pack", "Auto-arrange", ARR, Some(Icon::AutoArrange), &[Chord(Key::P, CTRL)], "tidy clean up layout"),
    a("arr_pack", "Pack tightly", ARR, Some(Icon::Pack), &[], "arrange tidy"),
    a("arr_grid", "Arrange in a grid", ARR, Some(Icon::Grid), &[], "tidy"),
    a("arr_rows", "Arrange in rows", ARR, Some(Icon::Rows), &[], "tidy height"),
    a("arr_cols", "Arrange in columns", ARR, Some(Icon::Columns), &[], "tidy width masonry"),
    a("al_left", "Align left edges", ARR, Some(Icon::AlignLeft), &[], ""),
    a("al_center", "Align horizontal centers", ARR, Some(Icon::AlignCenterH), &[], "center"),
    a("al_right", "Align right edges", ARR, Some(Icon::AlignRight), &[], ""),
    a("al_top", "Align top edges", ARR, Some(Icon::AlignTop), &[], ""),
    a("al_middle", "Align vertical centers", ARR, Some(Icon::AlignCenterV), &[], "middle"),
    a("al_bottom", "Align bottom edges", ARR, Some(Icon::AlignBottom), &[], ""),
    a("dist_h", "Distribute horizontal spacing", ARR, Some(Icon::DistH), &[], "distribute horizontal space evenly across"),
    a("dist_v", "Distribute vertical spacing", ARR, Some(Icon::DistV), &[], "distribute vertical space evenly down"),

    a("fit_all", "Fit on screen", VIEW, Some(Icon::Fit), &[Chord(Key::Num0, CTRL)], "zoom to fit everything window board"),
    a("fit_sel", "Zoom to selection", VIEW, Some(Icon::Target), &[], "focus"),
    a("zoom_in", "Zoom in", VIEW, Some(Icon::Plus), &[Chord(Key::Plus, CTRL | ANY_SHIFT), Chord(Key::Equals, CTRL | ANY_SHIFT), Chord(Key::Plus, ANY_SHIFT), Chord(Key::Equals, ANY_SHIFT)], ""),
    a("zoom_out", "Zoom out", VIEW, Some(Icon::Minus), &[Chord(Key::Minus, CTRL | ANY_SHIFT), Chord(Key::Minus, ANY_SHIFT)], ""),
    a("zoom_100", "100%", VIEW, None, &[Chord(Key::Num1, CTRL)], "reset actual size zoom to 100%"),
    a("sec_next", "Next frame", VIEW, None, &[Chord(Key::PageDown, PLAIN)], "jump section"),
    a("sec_prev", "Previous frame", VIEW, None, &[Chord(Key::PageUp, PLAIN)], "jump section"),
    a("ws_ref", "Reference view", VIEW, Some(Icon::Canvas), &[Chord(Key::Num1, ANY_SHIFT)], "workspace canvas images"),
    a("ws_mood", "Moodboard view", VIEW, Some(Icon::Moodboard), &[Chord(Key::Num2, ANY_SHIFT)], "workspace tools"),
    a("ws_white", "Whiteboard view", VIEW, Some(Icon::Whiteboard), &[Chord(Key::Num3, ANY_SHIFT)], "workspace draw sketch explain"),
    a("insp", "Properties panel", VIEW, Some(Icon::Sidebar), &[Chord(Key::F7, PLAIN)], "side panel details properties inspector"),
    a("panels", "Show or hide panels", VIEW, None, &[Chord(Key::Tab, ANY_SHIFT)], "toolbar tools interface clean distraction"),
    a("full_screen", "Full screen mode", VIEW, Some(Icon::Maximize), &[Chord(Key::F, ANY_SHIFT)], "present presentation"),
    a("gray_board", "Value check", VIEW, Some(Icon::Contrast), &[Chord(Key::G, SHIFT)], "whole board grayscale black white"),
    a("fps", "Show or hide frame rate", VIEW, None, &[Chord(Key::F, CTRL | SHIFT)], "fps monitor performance speed"),

    a("pin", "Always on top", WIN, Some(Icon::Pin), &[Chord(Key::F5, CTRL | SHIFT)], "pin float above"),
    a("click_through", "Click-through", WIN, Some(Icon::ClickThrough), &[Chord(Key::F8, CTRL | SHIFT)], "overlay trace ghost"),
    a("pin_topbar", "Keep top bar visible", WIN, Some(Icon::PanelTop), &[], "auto-hide toolbar show"),
];

const MOUSE: &[(&str, &str)] = &[
    ("Pan", "Space+drag"),
    ("Zoom", on_mac("Alt+wheel", "Option+wheel")),
    ("Zoom", on_mac("Ctrl+Space+drag", "Cmd+Space+drag")),
    ("View an image, edit text", "Double-click"),
    ("Duplicate", on_mac("Alt+drag", "Option+drag")),
    ("Move without snapping", on_mac("Ctrl+drag", "Cmd+drag")),
    ("Resize from the center", on_mac("Alt+drag", "Option+drag")),
    ("Move a little", "Arrow keys"),
    ("Move ten times as far", "Shift+Arrow keys"),
    ("Pick one from a group", on_mac("Ctrl+Click", "Cmd+Click")),
    ("Pick a shape tool", "Right-click"),
    ("Draw or move straight", "Shift+drag"),
];

pub(super) fn action(id: &str) -> &'static Action {
    ACTIONS.iter().find(|a| a.id == id).unwrap_or(&ACTIONS[0])
}

pub(super) fn used_by(key: Key, ctrl: bool, alt: bool, shift: bool) -> Option<&'static Action> {
    let same = |c: &Chord| {
        c.0 == key && (c.1 & CTRL != 0) == ctrl && (c.1 & ALT != 0) == alt && (c.1 & ANY_SHIFT != 0 || (c.1 & SHIFT != 0) == shift)
    };
    ACTIONS.iter().find(|a| a.keys.iter().any(same))
}

pub(super) fn keys(id: &str) -> Option<String> {
    action(id).keys.first().map(|c| c.label())
}

pub(super) fn tip(id: &str, text: &str) -> String {
    let a = action(id);
    let text = if text.is_empty() { a.name.trim_end_matches('…') } else { text };
    match keys(id) {
        Some(k) => format!("{text} ({k})"),
        None => text.into(),
    }
}

pub(super) fn action_row(ui: &mut egui::Ui, width: f32, id: &str) -> egui::Response {
    let a = action(id);
    menu_row(ui, width, a.icon, a.name, keys(id).as_deref(), false, matches!(id, "del" | "delete_board"))
}

pub(super) fn typing(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

pub(super) fn pressed(ctx: &egui::Context, view: Workspace) -> Vec<&'static str> {
    ctx.input(|i| {
        ACTIONS.iter().filter(|a| !matches!(a.id, "paste" | "paste_place" | "copy" | "cut") && a.keys.iter().any(|c| c.pressed(i, view))).map(|a| a.id).collect()
    })
}

#[derive(Default)]
pub(super) struct PaletteState {
    query: String,
    at: usize,
    results: Vec<Hit>,
    last_query: Option<String>,
    indexed: usize,
    checked: bool,
}

#[derive(Clone, PartialEq, Debug)]
enum Target {
    Act(&'static str),
    Theme(&'static str),
    Board(String),
    Item(String, String),
}

struct Hit {
    target: Target,
    icon: Option<Icon>,
    name: String,
    group: String,
    keys: Option<String>,
    blocked: Option<&'static str>,
    score: i32,
}

fn score(query: &str, name: &str, also: &str) -> Option<i32> {
    let name = name.to_lowercase();
    let also = also.to_lowercase();
    let word_start = |text: &str, i: usize| text[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
    let mut total = 0;
    for w in query.to_lowercase().split_whitespace() {
        let find = |text: &str| {
            text.match_indices(w).map(|(i, _)| if i == 0 { 3 } else { word_start(text, i) as i32 * 2 }).max()
        };
        total += if let Some(s) = find(&name) {
            40 + s * 10
        } else if let Some(s) = find(&also) {
            10 + s * 5
        } else if name.split_whitespace().filter_map(|p| p.chars().next()).collect::<String>().starts_with(w) {
            15
        } else {
            return None;
        };
    }
    Some(total * 100 - name.len() as i32)
}

impl RefboardApp {
    pub(super) fn blocked(&self, id: &str) -> Option<&'static str> {
        let items = &self.active_board().items;
        let n = self.selected.len();
        let image = || items.iter().any(|i| i.r#type == "image" && self.selected.contains(&i.id));
        let why = |bad: bool, msg: &'static str| bad.then_some(msg);
        match id {
            "undo" => why(self.undo_stack.is_empty(), "Nothing to undo"),
            "redo" => why(self.redo_stack.is_empty(), "Nothing to redo"),
            "copy" | "cut" | "dup" | "del" | "lock" | "front" | "back" | "forward" | "backward" | "rot_cw" | "rot_ccw" | "deselect" | "fit_sel" => {
                why(n == 0, "Select something first")
            }
            "unlock_all" => why(!items.iter().any(|i| i.locked), "Nothing is locked"),
            "ungroup" => why(
                !items.iter().any(|i| i.group_id.is_some() && self.selected.contains(&i.id)),
                "Select a group first",
            ),
            "group" => why(n < 2, "Select two or more items first"),
            a if a.starts_with("al_") => why(n < 2, "Select two or more items first"),
            "dist_h" | "dist_v" => why(n < 3, "Select three or more items first"),
            "flip_h" | "flip_v" => why(!image(), "Select an image first"),
            "cutout" if self.cutting.is_some() => Some("Already processing an image"),
            "crop" | "view_image" | "palette_of" | "cutout" => why(n != 1 || !image(), "Select one image first"),
            "sel_all" | "fit_all" | "pack" | "export" | "picture" | "pages" => why(items.is_empty(), "This board is empty"),
            a if a.starts_with("arr_") => why(items.is_empty(), "This board is empty"),
            "sec_next" | "sec_prev" => why(!items.iter().any(|i| i.r#type == "section"), "No frames on this board"),
            "next_board" | "prev_board" => why(self.state.boards.len() < 2, "There is only one board"),
            "global_keys" => why(!cfg!(target_os = "windows"), "Only on Windows"),
            "delete_board" => why(self.state.boards.len() < 2, "The last board can't be deleted"),
            _ => None,
        }
    }

    fn hits(&self, query: &str) -> Vec<Hit> {
        let q = query.trim();
        let act = |a: &'static Action, group: &str, score: i32| Hit {
            target: Target::Act(a.id),
            icon: a.icon,
            name: a.name.into(),
            group: group.into(),
            keys: keys(a.id),
            blocked: self.blocked(a.id),
            score,
        };
        let listed = |a: &&Action| !matches!(a.id, "palette" | "t_shape_group" | "t_shape_cycle" | "esc");
        let board = |b: &Board, score: i32| Hit {
            target: Target::Board(b.id.clone()),
            icon: Some(Icon::Moodboard),
            name: b.name.clone(),
            group: format!("Board, {}", count(b.items.len(), "item")),
            keys: None,
            blocked: None,
            score,
        };
        let others = || self.state.boards.iter().filter(|b| b.id != self.state.active_board_id);
        if q.is_empty() {
            let mut out: Vec<Hit> = self.flow.recent.iter().map(|id| act(action(id), "Recent", 0)).collect();
            let suggested: &[&str] = if !self.selected.is_empty() {
                &["dup", "crop", "palette_of", "cutout", "front", "group", "lock"]
            } else if self.active_board().items.is_empty() {
                &["import", "paste", "new_board", "open"]
            } else {
                &["import", "pack", "fit_all", "t_sticky", "boards"]
            };
            let fresh = |id: &str, out: &[Hit]| !out.iter().any(|h| matches!(&h.target, Target::Act(a) if *a == id));
            for id in suggested {
                if fresh(id, &out) && self.blocked(id).is_none() {
                    out.push(act(action(id), "", 0));
                }
            }
            out.extend(others().take(5).map(|b| board(b, 0)));
            for a in ACTIONS.iter().filter(listed) {
                if fresh(a.id, &out) && self.blocked(a.id).is_none() {
                    out.push(act(a, a.group, 0));
                }
            }
            return out;
        }
        let mut out: Vec<Hit> = Vec::new();
        for a in ACTIONS.iter().filter(listed) {
            if let Some(s) = score(q, a.name, &format!("{} {}", a.also, a.group)) {
                let mut h = act(a, a.group, s);
                h.score -= h.blocked.is_some() as i32 * 2500;
                out.push(h);
            }
        }
        for t in crate::theme::THEMES {
            if let Some(s) = score(q, t.name, "theme appearance colors") {
                out.push(Hit {
                    target: Target::Theme(t.id),
                    icon: Some(Icon::Contrast),
                    name: t.name.into(),
                    group: "Theme".into(),
                    keys: None,
                    blocked: None,
                    score: s - 600,
                });
            }
        }
        out.extend(others().filter_map(|b| score(q, &b.name, "board").map(|s| board(b, s + 300))));
        if !q.is_empty() {
            let assets: HashMap<_, _> = self.state.assets.iter().map(|a| (a.id.as_str(), a)).collect();
            for b in &self.state.boards {
                for it in &b.items {
                    let asset = it.asset_id.as_deref().filter(|_| it.r#type == "image").and_then(|a| assets.get(a).copied());
                    let own = [&it.title, &it.text, &it.caption, &it.name].into_iter().flatten().find(|s| !s.trim().is_empty());
                    let name = own.map(String::as_str).or(asset.map(|a| a.name.as_str())).unwrap_or("");
                    let also = asset.map(|a| format!("{} {}", a.name, a.tags.join(" "))).unwrap_or_default();
                    let fields = [&it.title, &it.text, &it.caption, &it.name, &it.label, &it.source_url, &it.hex]
                        .into_iter()
                        .flatten()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(" ");
                    let extra = asset
                        .map(|a| format!("{} {} {}", a.description, a.source_url, self.visual.get(&a.id).map_or("", String::as_str)))
                        .unwrap_or_default();
                    let also = format!("{also} {fields} {extra} {}", it.colors.as_deref().unwrap_or_default().join(" "));
                    let name = if name.is_empty() { it.label.as_deref().unwrap_or(&it.r#type) } else { name };
                    let Some(s) = score(q, name, &also).filter(|_| !name.is_empty()) else { continue };
                    let (icon, kind) = match it.r#type.as_str() {
                        "image" => (Icon::Canvas, "Image"),
                        "sticky" => (Icon::Sticky, "Note"),
                        "swatch" => (Icon::Swatch, "Swatch"),
                        "section" => (Icon::Section, "Section"),
                        "link" => (Icon::Link, "Link"),
                        "heading" => (Icon::Heading, "Heading"),
                        _ => (Icon::Type, "Text"),
                    };
                    out.push(Hit {
                        target: Target::Item(b.id.clone(), it.id.clone()),
                        icon: Some(icon),
                        name: name.split_whitespace().take(14).collect::<Vec<_>>().join(" "),
                        group: format!("{kind} / {}", b.name),
                        keys: None,
                        blocked: None,
                        score: s - 1500,
                    });
                }
            }
        }
        out.sort_by_key(|h| std::cmp::Reverse(h.score));
        out
    }

    pub(super) fn draw_palette(&mut self, ctx: &egui::Context, st: &mut PaletteState) -> bool {
        const ROW: f32 = 44.0;
        let sr = ctx.screen_rect();
        if !st.checked && !self.indexing && st.query.trim().chars().count() >= 2 && !self.index_failed {
            st.checked = true;
            let ids: HashSet<_> = self.state.boards.iter().flat_map(|b| &b.items).filter_map(|i| i.asset_id.as_ref()).collect();
            let batch: Vec<_> =
                self.state.assets.iter().filter(|a| ids.contains(&a.id) && !self.visual.contains_key(&a.id)).cloned().collect();
            if !batch.is_empty() {
                self.indexing = self.worker.tx.send(WorkerCmd::Index(batch)).is_ok();
            }
        }
        let indexing = self.indexing;
        if st.last_query.as_deref() != Some(&st.query) || st.indexed != self.visual.len() {
            st.results = self.hits(&st.query);
            st.last_query = Some(st.query.clone());
            st.indexed = self.visual.len();
        }
        let hits = &st.results;
        let last = hits.len().saturating_sub(1);
        let (up, down, enter) = ctx.input_mut(|i| {
            let m = egui::Modifiers::NONE;
            (i.consume_key(m, Key::ArrowUp), i.consume_key(m, Key::ArrowDown), i.consume_key(m, Key::Enter))
        });
        st.at = st.at.min(last);
        if down {
            st.at = if st.at == last { 0 } else { st.at + 1 };
        } else if up {
            st.at = if st.at == 0 { last } else { st.at - 1 };
        }
        let mut run = enter.then_some(st.at);
        let top = (sr.height() * 0.14).clamp(10.0, 120.0);
        let list_h = (ROW * 9.5).min(sr.height() - top - 100.0).max(ROW);
        let moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);

        let dismissed = self.overlay(ctx, "palette", 540.0, Some(top), true, 8, |app, ui, first| {
            let since = app.overlay_age(ctx);
            ui.spacing_mut().item_spacing.y = 0.0;
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            paint_search(ui.painter(), Rect::from_center_size(pos2(bar.left() + 20.0, bar.center().y), Vec2::splat(16.0)), th().text_sec);
            let field = Rect::from_min_max(pos2(bar.left() + 34.0, bar.top() + 9.0), pos2(bar.right() - 44.0, bar.bottom() - 4.0));
            let resp = ui.put(
                field,
                egui::TextEdit::singleline(&mut st.query)
                    .id(Id::new("palette_query"))
                    .frame(false)
                    .hint_text(egui::RichText::new(if bar.width() < 380.0 { "Search everything" } else { "Search actions, boards, notes and images" }).color(th().text_muted))
                    .font(FontId::proportional(15.0))
                    .text_color(th().text)
                    .desired_width(f32::INFINITY),
            );
            if resp.changed() {
                st.at = 0;
                run = None;
                ctx.request_repaint();
            }
            if !resp.has_focus() {
                resp.request_focus();
            }
            keycaps(ui.painter(), pos2(bar.right() - 6.0, bar.center().y), "Esc", 1.0);
            inspector_sep(ui);
            if indexing {
                ui.label("Searching image content…");
                if hits.is_empty() {
                    return;
                }
            }
            if hits.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
                let p = ui.painter();
                let msg = format!("No matches for \"{}\"", st.query.trim());
                paint_text_truncated(
                    p,
                    r.center() - vec2(0.0, 10.0),
                    Align2::CENTER_CENTER,
                    &msg,
                    FontId::proportional(13.0),
                    th().text,
                    r.width() - 20.0,
                );
                p.text(
                    r.center() + vec2(0.0, 12.0),
                    Align2::CENTER_CENTER,
                    "Try another word, like \"tidy\" or \"mirror\".",
                    FontId::proportional(13.0),
                    th().text_sec,
                );
                return;
            }
            scroll_area(ui, "palette_list", list_h, th().elevated, |ui| {
                let w = ui.available_width();
                let (list, _) = ui.allocate_exact_size(vec2(w, ROW * hits.len() as f32), Sense::hover());
                let row = |i: f32| Rect::from_min_size(pos2(list.left(), list.top() + i * ROW), vec2(w, ROW)).shrink2(vec2(2.0, 1.0));
                let at = if first { st.at as f32 } else { spring(ui.ctx(), Id::new("palette_slide"), st.at as f32) };
                let p = ui.painter().clone();
                p.rect_filled(row(at.clamp(0.0, last as f32)), R_SM, th().accent.gamma_multiply(0.24));
                let first_row = ((ui.clip_rect().top() - list.top()) / ROW).floor().max(0.) as usize;
                for (i, h) in hits.iter().enumerate().skip(first_row).take(12) {
                    let r = row(i as f32);
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let resp = ui.interact(r.expand2(vec2(0.0, 1.0)), Id::new(("palette_row", i)), Sense::click());
                    if resp.hovered() && moved {
                        st.at = i;
                    }
                    if resp.clicked() {
                        run = Some(i);
                    }
                    let mut row_p = p.clone();
                    if motion::level() == motion::Level::Full && st.query.is_empty() {
                        let t = ((since - i.min(8) as f32 * 0.03) / 0.15).clamp(0., 1.);
                        if t < 1. {
                            ctx.request_repaint();
                        }
                        row_p.multiply_opacity(egui::emath::easing::cubic_out(t));
                    }
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, h.blocked.is_none(), format!("{} {}", h.name, h.group))
                    });
                    let preview = match &h.target {
                        Target::Item(board,item) if board == &app.state.active_board_id => app.active_board().items.iter()
                            .find(|it| &it.id == item).and_then(|it| it.asset_id.as_deref()).and_then(|id| app.tex(id)),
                        _ => None,
                    };
                    paint_hit(&row_p, r, h, st.at == i, preview);
                }
                if up || down || resp.changed() {
                    ui.scroll_to_rect(row(st.at as f32), None);
                }
            });
        });
        if let Some(h) = run.and_then(|i| hits.get(i)) {
            if let Some(why) = h.blocked {
                self.show_toast(why, false);
                return true;
            }
            self.go_to(ctx, h.target.clone());
            return false;
        }
        !dismissed
    }

    fn go_to(&mut self, ctx: &egui::Context, t: Target) {
        match t {
            Target::Act(id) => {
                self.flow.recent.retain(|r| *r != id);
                self.flow.recent.insert(0, id);
                self.flow.recent.truncate(3);
                self.run_actions(ctx, [id]);
            }
            Target::Theme(id) => self.set_theme(id),
            Target::Board(id) => self.switch_board(id),
            Target::Item(board, id) => {
                if board != self.state.active_board_id {
                    self.switch_board(board);
                }
                if let Some(item) = self.active_board().items.iter().find(|i| i.id == id) {
                    let center = extras::item_rect(item).center();
                    let hidden =
                        |i: &BoardItem| i.collapsed && i.r#type == "section" && i.id != id && extras::item_rect(i).contains(center);
                    if self.active_board().items.iter().any(hidden) {
                        self.push_undo();
                        for i in &mut self.active_board_mut().items {
                            if hidden(i) {
                                i.collapsed = false;
                            }
                        }
                        self.schedule_save();
                    }
                }
                self.selected = vec![id];
                self.fit_selection();
            }
        }
    }

    pub(super) fn draw_shortcuts(&mut self, ctx: &egui::Context) -> bool {
        const COL: f32 = 226.0;
        const GAP: f32 = 30.0;
        let sr = ctx.screen_rect();
        let width = (sr.width() - 20.0).min(COL * 4.0 + GAP * 3.0 + 40.0);
        let mut close = false;
        let dismissed = self.overlay(ctx, "shortcuts", width, None, true, 20, |app, ui, _| {
            close = overlay_title(ui, "Keyboard shortcuts", "Plain letters work whenever you're not typing.");
            let w = ui.available_width();
            let cols = (((w + GAP) / (COL + GAP)).floor() as usize).clamp(1, 4);
            let cw = (w - GAP * (cols - 1) as f32) / cols as f32;
            let mut groups: Vec<(&str, Vec<(String, String)>)> = Vec::new();
            for g in [TOOL, EDIT, VIEW, IMG, ARR, ADD, BOARD, WIN, APP] {
                let rows: Vec<_> = ACTIONS
                    .iter()
                    .filter(|a| a.group == g && !a.keys.is_empty())
                    .map(|a| (a.name.trim_end_matches('…').to_string(), a.keys[0].label()))
                    .collect();
                if !rows.is_empty() {
                    groups.push((g, rows));
                }
            }
            let anywhere = app.global_key_rows();
            if !anywhere.is_empty() {
                groups.push(("In any program", anywhere));
            }
            groups.push(("Mouse", MOUSE.iter().map(|m| (m.0.into(), m.1.into())).collect()));
            const ROW: f32 = 23.0;
            const HEAD: f32 = 24.0;
            const AFTER: f32 = 14.0;
            let mut heights = [0.0_f32; 4];
            let mut placed = Vec::new();
            for (g, rows) in groups {
                let c = (0..cols).min_by(|&a, &b| heights[a].total_cmp(&heights[b])).unwrap_or(0);
                placed.push((c, heights[c], g, rows));
                heights[c] += HEAD + ROW * placed.last().map_or(0, |p| p.3.len()) as f32 + AFTER;
            }
            let tall = heights.iter().copied().fold(0.0, f32::max) - AFTER;
            scroll_area(ui, "shortcuts", (sr.height() - 122.0).max(60.0), th().elevated, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(w, tall), Sense::hover());
                let p = ui.painter();
                for (c, y, g, rows) in placed {
                    let x = r.left() + c as f32 * (cw + GAP);
                    let y = r.top() + y;
                    p.text(pos2(x, y + 9.0), Align2::LEFT_CENTER, g, ty::label(), th().text);
                    for (i, (name, keys)) in rows.iter().enumerate() {
                        let cy = y + HEAD + ROW * (i as f32 + 0.5);
                        let kw = keycaps(p, pos2(x + cw, cy), keys, 1.0);
                        paint_text_truncated(p, pos2(x, cy), Align2::LEFT_CENTER, name, ty::small(), th().text, cw - kw - 8.0);
                    }
                }
            });
        });
        !(dismissed || close)
    }
}

fn paint_hit(p: &Painter, r: Rect, h: &Hit, current: bool, preview: Option<&TextureHandle>) {
    let dim = if h.blocked.is_some() { 0.55 } else { 1.0 };
    let c = pos2(r.left() + 18.0, r.center().y);
    let col = if current { th().accent_bright } else { th().text_sec }.gamma_multiply(dim);
    if let Some(tex) = preview {
        let size = tex.size_vec2();
        let rect = Rect::from_center_size(c, size * (26. / size.max_elem()));
        p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)), Color32::WHITE);
    } else { match h.icon {
        Some(i) => icons::draw(p, Rect::from_center_size(c, Vec2::splat(14.0)), i, col),
        None => {
            p.circle_filled(c, 2.0, col);
        }
    }
    }
    let mut right = r.right() - 10.0;
    if let Some(k) = &h.keys {
        right -= keycaps(p, pos2(right, r.center().y), k, dim) + 10.0;
    }
    let side = h.blocked.unwrap_or(&h.group);
    if matches!(h.target,Target::Item(..)) {
        let left = r.left() + 39.;
        let w = right - left;
        paint_text_truncated(p, pos2(left, r.center().y - 8.), Align2::LEFT_CENTER, &h.name, crate::fonts::strong(14.), th().text, w);
        paint_text_truncated(p, pos2(left, r.center().y + 8.), Align2::LEFT_CENTER, side, FontId::proportional(12.), th().text_sec, w);
        return;
    }
    let g = p.layout_no_wrap(side.into(), FontId::proportional(13.0), th().text_sec);
    let name_w = p.layout_no_wrap(h.name.clone(), FontId::proportional(13.0), th().text).size().x;
    let left = r.left() + 36.0;
    if left + name_w.min(110.0) + g.size().x + 14.0 < right {
        right -= g.size().x;
        p.galley(pos2(right, r.center().y - g.size().y * 0.5), g, th().text_sec);
        right -= 12.0;
    }
    paint_text_truncated(p, pos2(left, r.center().y), Align2::LEFT_CENTER, &h.name, ty::body(), th().text.gamma_multiply(dim), right - left);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_includes_other_boards_and_all_fields() {
        let mut r = super::super::tests::Rig::new();
        let mut b = r.app.active_board().clone();
        b.id = uid("board");
        b.items.clear();
        for _ in 0..51 {
            let mut item = BoardItem::new("sticky", 0., 0., 100., 100.);
            item.title = Some("Animal".into());
            item.text = Some("Black cat".into());
            b.items.push(item);
        }
        let id = b.id.clone();
        r.app.state.boards.push(b);
        let hits = r.app.hits("cat");
        let targets: Vec<_> = hits.iter().filter(|h| matches!(&h.target,Target::Item(b,_) if b==&id)).collect();
        assert_eq!(targets.len(), 51);
        r.app.go_to(&r.ctx, targets[0].target.clone());
        assert_eq!(r.app.state.active_board_id, id);
        assert_eq!(r.app.selected.len(), 1);
    }

    #[test]
    fn no_two_actions_share_a_shortcut() {
        let mut seen: Vec<((Key, u8), bool, bool, &str)> = Vec::new();
        for a in ACTIONS {
            for c in a.keys {
                let ctrl = c.1 & CTRL != 0;
                let shifts: &[bool] = if c.1 & ANY_SHIFT != 0 { &[false, true] } else { &[c.1 & SHIFT != 0] };
                for &s in shifts {
                    if let Some(o) = seen.iter().find(|o| (o.0, o.1, o.2) == ((c.0, c.1 & ALT), ctrl, s)) {
                        panic!("{} and {} both use {}", o.3, a.id, c.label());
                    }
                    seen.push(((c.0, c.1 & ALT), ctrl, s, a.id));
                }
            }
        }
        for (i, a) in ACTIONS.iter().enumerate() {
            assert!(!ACTIONS[..i].iter().any(|b| b.id == a.id || b.name == a.name), "{} twice", a.id);
        }
    }

    #[test]
    fn search_ranks_names_first_and_knows_other_words() {
        let best = |q: &str| {
            let mut v: Vec<_> = ACTIONS.iter().filter_map(|a| score(q, a.name, a.also).map(|s| (s, a.id))).collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.0));
            v.first().map(|x| x.1)
        };
        assert_eq!(best("crop"), Some("crop"));
        assert_eq!(best("mirror"), Some("flip_v"));
        assert_eq!(best("tidy"), Some("pack"));
        assert_eq!(best("board new"), Some("new_board"));
        assert_eq!(best("fv"), Some("flip_v"));
        assert_eq!(best("zzz"), None);
        assert_eq!(score("é", "Café board", ""), Some(4000 - 11));
    }
}
