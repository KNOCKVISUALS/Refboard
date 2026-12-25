//! Every action in one table: its name, its keys and where it belongs. The shortcuts themselves,
//! tooltips, the command palette and the shortcuts sheet all read it, so they cannot disagree.

use super::*;

/// A key with its modifiers.
#[derive(Clone, Copy)]
pub(super) struct Chord(Key, u8);

const PLAIN: u8 = 0;
const CTRL: u8 = 1;
const SHIFT: u8 = 2;
/// Shift makes no difference.
const ANY_SHIFT: u8 = 4;
/// Only while the moodboard tools are on screen.
const MOOD: u8 = 8;
const ALT: u8 = 16;

impl Chord {
    fn pressed(self, i: &egui::InputState, mood: bool) -> bool {
        let m = i.modifiers;
        i.key_pressed(self.0)
            && (m.ctrl || m.command) == (self.1 & CTRL != 0)
            && m.alt == (self.1 & ALT != 0)
            && (self.1 & ANY_SHIFT != 0 || m.shift == (self.1 & SHIFT != 0))
            && (mood || self.1 & MOOD == 0)
    }

    /// "Ctrl+Shift+A"
    fn label(self) -> String {
        let key = match self.0 {
            Key::Delete => on_mac("Del", "Delete"),
            Key::Escape => "Esc",
            Key::Minus => "-",
            k => k.symbol_or_name(),
        };
        // Cmd+Tab belongs to macOS, so switching boards stays on Ctrl there.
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
    /// Other words someone may search for.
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
const ARR: &str = "Arrange";
const VIEW: &str = "View";
const WIN: &str = "Window";

#[rustfmt::skip]
pub(super) const ACTIONS: &[Action] = &[
    a("palette", "Find anything", APP, None, &[Chord(Key::K, CTRL)], "search command palette"),
    a("shortcuts", "Keyboard shortcuts", APP, None, &[Chord(Key::Questionmark, ANY_SHIFT), Chord(Key::F1, PLAIN)], "keys help cheat sheet"),
    a("settings", "Settings…", APP, Some(Icon::Settings), &[Chord(Key::Comma, CTRL)], "preferences options"),
    a("about", "About Refboard", APP, None, &[], "version credits licence notices"),
    a("themes", "Change theme…", APP, Some(Icon::Contrast), &[], "appearance colours dark light"),
    a("motion", "Motion: full, subtle or off", APP, None, &[], "animation effects reduce peel"),
    a("updates", "Check for updates…", APP, None, &[], "version"),
    a("backup", "Storage and backup…", APP, Some(Icon::Folder), &[], "library folder json export import"),
    a("welcome", "Welcome screen", APP, None, &[], "start intro tour help"),

    a("boards", "All boards", BOARD, Some(Icon::Grid), &[Chord(Key::B, CTRL)], "overview switch manage"),
    a("new_board", "New board…", BOARD, Some(Icon::Plus), &[Chord(Key::N, CTRL)], "create layout template"),
    a("rename_board", "Rename board…", BOARD, Some(Icon::Type), &[Chord(Key::F2, PLAIN)], "name title"),
    a("dup_board", "Duplicate board", BOARD, Some(Icon::Copy), &[], "copy"),
    a("next_board", "Next board", BOARD, None, &[Chord(Key::Tab, CTRL)], "switch"),
    a("prev_board", "Previous board", BOARD, None, &[Chord(Key::Tab, CTRL | SHIFT)], "switch"),
    a("open", "Open board file…", BOARD, Some(Icon::Folder), &[Chord(Key::O, CTRL)], "refb load import"),
    a("export", "Export board…", BOARD, Some(Icon::Export), &[Chord(Key::E, CTRL)], "refb save share file"),
    a("picture", "Save as picture…", BOARD, Some(Icon::Canvas), &[Chord(Key::E, CTRL | SHIFT)], "png jpg jpeg image export share"),
    a("delete_board", "Delete board…", BOARD, Some(Icon::Trash), &[], "remove"),

    a("import", "Import images…", ADD, Some(Icon::Canvas), &[Chord(Key::I, CTRL)], "add photo picture file open"),
    a("paste", "Paste", ADD, Some(Icon::Copy), &[Chord(Key::V, CTRL)], "clipboard screenshot"),
    a("add_image_url", "Image from the web…", ADD, Some(Icon::Link), &[], "url download"),
    a("add_link", "Website link…", ADD, Some(Icon::Link), &[], "url reference bookmark"),

    a("t_select", "Select", TOOL, Some(Icon::Pointer), &[Chord(Key::V, PLAIN)], "pointer move"),
    a("t_pan", "Pan", TOOL, Some(Icon::Hand), &[Chord(Key::H, PLAIN)], "hand move canvas"),
    a("t_text", "Text", TOOL, Some(Icon::Type), &[Chord(Key::T, ANY_SHIFT)], "type write"),
    a("t_heading", "Heading", TOOL, Some(Icon::Heading), &[], "title text"),
    a("t_sticky", "Sticky note", TOOL, Some(Icon::Sticky), &[Chord(Key::N, ANY_SHIFT)], "post-it comment"),
    a("t_swatch", "Colour swatch", TOOL, Some(Icon::Swatch), &[Chord(Key::C, MOOD)], "color"),
    a("t_section", "Section frame", TOOL, Some(Icon::Section), &[Chord(Key::S, ANY_SHIFT | MOOD)], "group area"),
    a("t_shape_group", "Line, shape or arrow", TOOL, Some(Icon::Square), &[Chord(Key::U, MOOD)], "draw rectangle circle connector"),
    a("t_shape_cycle", "Next line, shape or arrow", TOOL, None, &[Chord(Key::U, SHIFT | MOOD)], "draw cycle"),
    a("eyedropper", "Pick a colour", TOOL, Some(Icon::Eyedropper), &[Chord(Key::E, PLAIN)], "eyedropper color sample hex"),

    a("undo", "Undo", EDIT, Some(Icon::Undo), &[Chord(Key::Z, CTRL)], "back revert"),
    a("redo", "Redo", EDIT, Some(Icon::Redo), &[Chord(Key::Y, CTRL), Chord(Key::Z, CTRL | SHIFT)], "again"),
    a("copy", "Copy", EDIT, Some(Icon::Copy), &[Chord(Key::C, CTRL)], "clipboard photoshop"),
    a("cut", "Cut", EDIT, None, &[Chord(Key::X, CTRL)], "clipboard move"),
    a("dup", "Duplicate", EDIT, Some(Icon::Copy), &[Chord(Key::D, CTRL | ANY_SHIFT)], "copy clone"),
    a("del", "Delete", EDIT, Some(Icon::Trash), &[Chord(Key::Delete, ANY_SHIFT), Chord(Key::Backspace, ANY_SHIFT)], "remove"),
    a("sel_all", "Select all", EDIT, None, &[Chord(Key::A, CTRL)], ""),
    a("esc", "Clear selection", EDIT, None, &[Chord(Key::Escape, ANY_SHIFT)], "deselect none cancel"),
    a("group", "Group", EDIT, Some(Icon::Group), &[Chord(Key::G, CTRL)], "combine"),
    a("ungroup", "Ungroup", EDIT, Some(Icon::Ungroup), &[Chord(Key::G, CTRL | SHIFT)], "separate"),
    a("lock", "Lock or unlock", EDIT, Some(Icon::Lock), &[Chord(Key::L, CTRL)], "pin freeze"),
    a("front", "Bring to front", EDIT, Some(Icon::BringFront), &[Chord(Key::CloseBracket, PLAIN)], "order above layer"),
    a("back", "Send to back", EDIT, Some(Icon::SendBack), &[Chord(Key::OpenBracket, PLAIN)], "order below layer"),
    a("rot_cw", "Rotate right", EDIT, Some(Icon::RotateCw), &[Chord(Key::R, PLAIN)], "turn 90 clockwise"),
    a("rot_ccw", "Rotate left", EDIT, Some(Icon::RotateCcw), &[Chord(Key::R, SHIFT)], "turn 90 counterclockwise"),

    a("view_image", "View full size", IMG, Some(Icon::Maximize), &[], "focus compare lightbox zoom"),
    a("crop", "Crop", IMG, Some(Icon::Crop), &[Chord(Key::C, SHIFT)], "trim cut"),
    a("flip_h", "Flip horizontally", IMG, Some(Icon::FlipH), &[Chord(Key::H, SHIFT)], "mirror"),
    a("flip_v", "Flip vertically", IMG, Some(Icon::FlipV), &[Chord(Key::V, SHIFT)], "mirror"),
    a("gray", "Grayscale", IMG, Some(Icon::Contrast), &[Chord(Key::G, PLAIN)], "black white desaturate value"),
    a("palette_of", "Extract palette", IMG, Some(Icon::Palette), &[], "colours colors swatches"),

    a("pack", "Auto-arrange", ARR, Some(Icon::AutoArrange), &[Chord(Key::P, CTRL)], "tidy clean up layout"),
    a("arr_pack", "Pack tightly", ARR, Some(Icon::Pack), &[], "arrange tidy"),
    a("arr_grid", "Arrange in a grid", ARR, Some(Icon::Grid), &[], "tidy"),
    a("arr_rows", "Arrange in rows", ARR, Some(Icon::Rows), &[], "tidy height"),
    a("arr_cols", "Arrange in columns", ARR, Some(Icon::Columns), &[], "tidy width masonry"),
    a("al_left", "Align left", ARR, Some(Icon::AlignLeft), &[], ""),
    a("al_center", "Align centre", ARR, Some(Icon::AlignCenterH), &[], "center"),
    a("al_right", "Align right", ARR, Some(Icon::AlignRight), &[], ""),
    a("al_top", "Align top", ARR, Some(Icon::AlignTop), &[], ""),
    a("al_middle", "Align middle", ARR, Some(Icon::AlignCenterV), &[], ""),
    a("al_bottom", "Align bottom", ARR, Some(Icon::AlignBottom), &[], ""),
    a("dist_h", "Space evenly across", ARR, Some(Icon::DistH), &[], "distribute horizontal"),
    a("dist_v", "Space evenly down", ARR, Some(Icon::DistV), &[], "distribute vertical"),

    a("fit_all", "Fit board on screen", VIEW, Some(Icon::Fit), &[Chord(Key::Num0, ALT), Chord(Key::F, PLAIN)], "zoom to fit everything window"),
    a("fit_sel", "Zoom to selection", VIEW, Some(Icon::Target), &[Chord(Key::F, SHIFT)], "focus"),
    a("zoom_in", "Zoom in", VIEW, Some(Icon::Plus), &[Chord(Key::Plus, ANY_SHIFT), Chord(Key::Equals, ANY_SHIFT)], ""),
    a("zoom_out", "Zoom out", VIEW, Some(Icon::Minus), &[Chord(Key::Minus, ANY_SHIFT)], ""),
    a("zoom_100", "Zoom to 100%", VIEW, None, &[Chord(Key::Num0, PLAIN)], "reset actual size"),
    a("sec_next", "Next section", VIEW, None, &[Chord(Key::Tab, PLAIN)], "jump"),
    a("sec_prev", "Previous section", VIEW, None, &[Chord(Key::Tab, SHIFT)], "jump"),
    a("ws_ref", "Reference view", VIEW, Some(Icon::Canvas), &[Chord(Key::Num1, ANY_SHIFT)], "workspace canvas images"),
    a("ws_mood", "Moodboard view", VIEW, Some(Icon::Moodboard), &[Chord(Key::Num2, ANY_SHIFT)], "workspace tools"),
    a("insp", "Inspector", VIEW, Some(Icon::Sidebar), &[Chord(Key::I, ANY_SHIFT)], "side panel details properties"),
    a("gray_board", "Value check", VIEW, Some(Icon::Contrast), &[Chord(Key::G, SHIFT)], "whole board grayscale black white"),
    a("fps", "Show or hide frame rate", VIEW, None, &[Chord(Key::F, CTRL | SHIFT)], "fps monitor performance speed"),

    a("pin", "Always on top", WIN, Some(Icon::Pin), &[Chord(Key::A, CTRL | SHIFT)], "pin float above"),
    a("click_through", "Click-through", WIN, Some(Icon::ClickThrough), &[Chord(Key::F8, CTRL | SHIFT)], "overlay trace ghost"),
    a("pin_topbar", "Keep top bar visible", WIN, Some(Icon::PanelTop), &[], "auto-hide toolbar show"),
];

/// Pointer moves worth knowing, for the shortcuts sheet.
const MOUSE: &[(&str, &str)] = &[
    ("Pan", "Space+drag"),
    ("Pan", "Middle drag"),
    ("Zoom", on_mac("Ctrl+wheel", "Cmd+wheel")),
    ("View an image, edit text", "Double-click"),
    ("Move without snapping", on_mac("Alt+drag", "Option+drag")),
    ("Move a little", "Arrow keys"),
    ("Move ten times as far", "Shift+Arrow keys"),
    ("Pick one from a group", on_mac("Ctrl+Click", "Cmd+Click")),
    ("Pick a shape tool", "Right-click"),
];

pub(super) fn action(id: &str) -> &'static Action {
    ACTIONS.iter().find(|a| a.id == id).unwrap_or(&ACTIONS[0])
}

/// The first shortcut of an action, or nothing.
pub(super) fn keys(id: &str) -> Option<String> {
    action(id).keys.first().map(|c| c.label())
}

/// "Auto-arrange (Ctrl+P)", or `text` in place of the name.
pub(super) fn tip(id: &str, text: &str) -> String {
    let a = action(id);
    let text = if text.is_empty() { a.name.trim_end_matches('…') } else { text };
    match keys(id) {
        Some(k) => format!("{text} ({k})"),
        None => text.into(),
    }
}

/// Menu row for an action, with its own icon, name and shortcut.
pub(super) fn action_row(ui: &mut egui::Ui, width: f32, id: &str) -> egui::Response {
    let a = action(id);
    menu_row(ui, width, a.icon, a.name, keys(id).as_deref(), false, matches!(id, "del" | "delete_board"))
}

/// Something is being typed, so plain letters are text. A button that merely has keyboard focus
/// doesn't count.
pub(super) fn typing(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

/// Actions whose keys were pressed this frame. Copy, cut and paste are recognised elsewhere.
pub(super) fn pressed(ctx: &egui::Context, mood: bool) -> Vec<&'static str> {
    ctx.input(|i| {
        ACTIONS.iter().filter(|a| !matches!(a.id, "paste" | "copy" | "cut") && a.keys.iter().any(|c| c.pressed(i, mood))).map(|a| a.id).collect()
    })
}

/* ---------------- command palette ---------------- */

#[derive(Default)]
pub(super) struct PaletteState {
    query: String,
    at: usize,
}

#[derive(Clone, PartialEq, Debug)]
enum Target {
    Act(&'static str),
    Theme(&'static str),
    Board(String),
    Item(String),
}

struct Hit {
    target: Target,
    icon: Option<Icon>,
    name: String,
    group: String,
    keys: Option<String>,
    /// Why it can't be used right now.
    blocked: Option<&'static str>,
    score: i32,
}

/// How well `query` matches, or `None`. Every word has to appear somewhere; hits in the name, at
/// its start and at word starts count more. Initials work too ("fv" finds "Flip vertically").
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

const LIST_MAX: usize = 40;

impl RefboardApp {
    /// Why an action can't do anything right now, in words that say what to do about it.
    pub(super) fn blocked(&self, id: &str) -> Option<&'static str> {
        let items = &self.active_board().items;
        let n = self.selected.len();
        let image = || items.iter().any(|i| i.r#type == "image" && self.selected.contains(&i.id));
        let why = |bad: bool, msg: &'static str| bad.then_some(msg);
        match id {
            "undo" => why(self.undo_stack.is_empty(), "Nothing to undo"),
            "redo" => why(self.redo_stack.is_empty(), "Nothing to redo"),
            "copy" | "cut" | "dup" | "del" | "lock" | "front" | "back" | "rot_cw" | "rot_ccw" | "esc" | "fit_sel" => {
                why(n == 0, "Select something first")
            }
            "ungroup" => why(
                !items.iter().any(|i| i.group_id.is_some() && self.selected.contains(&i.id)),
                "Select a group first",
            ),
            "group" => why(n < 2, "Select two or more first"),
            a if a.starts_with("al_") => why(n < 2, "Select two or more first"),
            "dist_h" | "dist_v" => why(n < 3, "Select three or more first"),
            "flip_h" | "flip_v" => why(!image(), "Select an image first"),
            "crop" | "view_image" | "palette_of" => why(n != 1 || !image(), "Select one image first"),
            "sel_all" | "fit_all" | "pack" | "export" | "picture" => why(items.is_empty(), "This board is empty"),
            a if a.starts_with("arr_") => why(items.is_empty(), "This board is empty"),
            "sec_next" | "sec_prev" => why(!items.iter().any(|i| i.r#type == "section"), "No sections on this board"),
            "next_board" | "prev_board" => why(self.state.boards.len() < 2, "There is only one board"),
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
        let listed = |a: &&Action| !matches!(a.id, "palette" | "t_shape_cycle");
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
            // Recently used, then what suits the moment, then everything else that can be used.
            let mut out: Vec<Hit> = self.flow.recent.iter().map(|id| act(action(id), "Recent", 0)).collect();
            let suggested: &[&str] = if !self.selected.is_empty() {
                &["dup", "crop", "palette_of", "front", "group", "lock"]
            } else if self.active_board().items.is_empty() {
                &["import", "paste", "new_board", "open"]
            } else {
                &["import", "pack", "fit_all", "t_sticky", "boards"]
            };
            let fresh = |id: &str, out: &[Hit]| !out.iter().any(|h| matches!(&h.target, Target::Act(a) if *a == id));
            for id in suggested {
                if fresh(id, &out) && self.blocked(id).is_none() {
                    out.push(act(action(id), "Suggested", 0));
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
            if let Some(s) = score(q, t.name, "theme appearance colours") {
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
        if q.chars().count() >= 2 {
            for it in &self.active_board().items {
                let asset = it.asset_id.as_deref().filter(|_| it.r#type == "image").and_then(|a| self.asset_by_id(a));
                let own = [&it.title, &it.text, &it.caption, &it.name].into_iter().flatten().find(|s| !s.trim().is_empty());
                let name = own.map(String::as_str).or(asset.map(|a| a.name.as_str())).unwrap_or("");
                let also = asset.map(|a| format!("{} {}", a.name, a.tags.join(" "))).unwrap_or_default();
                let also = format!("{also} {}", it.hex.as_deref().unwrap_or(""));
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
                    target: Target::Item(it.id.clone()),
                    icon: Some(icon),
                    name: name.split_whitespace().take(14).collect::<Vec<_>>().join(" "),
                    group: format!("{kind} on this board"),
                    keys: None,
                    blocked: None,
                    score: s - 1500,
                });
            }
        }
        out.sort_by_key(|h| std::cmp::Reverse(h.score));
        out.truncate(LIST_MAX);
        out
    }

    /// Returns false once the palette is done with.
    pub(super) fn draw_palette(&mut self, ctx: &egui::Context, st: &mut PaletteState) -> bool {
        const ROW: f32 = 34.0;
        let sr = ctx.screen_rect();
        let hits = self.hits(&st.query);
        let last = hits.len().saturating_sub(1);
        // Taken before the text field sees them, or they would move its cursor.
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

        let dismissed = self.overlay(ctx, "palette", 540.0, Some(top), true, 8, |_, ui, first| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            paint_search(ui.painter(), Rect::from_center_size(pos2(bar.left() + 18.0, bar.center().y), Vec2::splat(15.0)), th().text_sec);
            let field = Rect::from_min_max(pos2(bar.left() + 36.0, bar.top() + 9.0), pos2(bar.right() - 44.0, bar.bottom() - 4.0));
            let resp = ui.put(
                field,
                egui::TextEdit::singleline(&mut st.query)
                    .id(Id::new("palette_query"))
                    .frame(false)
                    .hint_text(egui::RichText::new("Search actions, boards, notes and images").color(th().text_muted))
                    .font(FontId::proportional(15.0))
                    .text_color(th().text)
                    .desired_width(f32::INFINITY),
            );
            if resp.changed() {
                st.at = 0;
            }
            if !resp.has_focus() {
                resp.request_focus();
            }
            keycaps(ui.painter(), pos2(bar.right() - 6.0, bar.center().y), "Esc", 1.0);
            inspector_sep(ui);
            if hits.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
                let p = ui.painter();
                let msg = format!("Nothing called \"{}\"", st.query.trim());
                paint_text_truncated(p, r.center() - vec2(0.0, 10.0), Align2::CENTER_CENTER, &msg, FontId::proportional(13.0), th().text, r.width() - 20.0);
                p.text(r.center() + vec2(0.0, 12.0), Align2::CENTER_CENTER, "Try another word, like \"tidy\" or \"mirror\".", FontId::proportional(11.5), th().text_sec);
                return;
            }
            egui::ScrollArea::vertical().id_salt("palette_list").max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                let w = ui.available_width();
                let (list, _) = ui.allocate_exact_size(vec2(w, ROW * hits.len() as f32), Sense::hover());
                let row = |i: f32| Rect::from_min_size(pos2(list.left(), list.top() + i * ROW), vec2(w, ROW)).shrink2(vec2(2.0, 1.0));
                // The highlight glides to the current row.
                let at = if first { st.at as f32 } else { spring(ui.ctx(), Id::new("palette_slide"), st.at as f32) };
                let p = ui.painter().clone();
                p.rect_filled(row(at.clamp(0.0, last as f32)), R_SM, th().accent.gamma_multiply(0.24));
                for (i, h) in hits.iter().enumerate() {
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
                    paint_hit(&p, r, h, st.at == i);
                }
                if up || down {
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
                // Tools are drawn with the moodboard's rail, so bring it along.
                if id.starts_with("t_") && !matches!(id, "t_select" | "t_pan") {
                    self.workspace = Workspace::Moodboard;
                }
                self.run_actions(ctx, [id]);
            }
            Target::Theme(id) => self.set_theme(id),
            Target::Board(id) => self.switch_board(id),
            Target::Item(id) => {
                self.selected = vec![id];
                self.fit_selection();
            }
        }
    }

    /* ---------------- shortcuts sheet ---------------- */

    pub(super) fn draw_shortcuts(&mut self, ctx: &egui::Context) -> bool {
        const COL: f32 = 226.0;
        const GAP: f32 = 30.0;
        let sr = ctx.screen_rect();
        let width = (sr.width() - 20.0).min(COL * 3.0 + GAP * 2.0 + 46.0);
        let mut close = false;
        let dismissed = self.overlay(ctx, "shortcuts", width, None, true, 18, |_, ui, _| {
            close = overlay_title(ui, "Keyboard shortcuts", "Plain letters work whenever you're not typing.");
            let w = ui.available_width() - 8.0;
            let cols = (((w + GAP) / (COL + GAP)).floor() as usize).clamp(1, 3);
            let cw = (w - GAP * (cols - 1) as f32) / cols as f32;
            // Groups go to whichever column is shortest so far.
            let mut groups: Vec<(&str, Vec<(String, String)>)> = Vec::new();
            for g in [ADD, TOOL, EDIT, IMG, ARR, VIEW, BOARD, WIN, APP] {
                let rows: Vec<_> = ACTIONS
                    .iter()
                    .filter(|a| a.group == g && !a.keys.is_empty())
                    .map(|a| (a.name.trim_end_matches('…').to_string(), a.keys[0].label()))
                    .collect();
                if !rows.is_empty() {
                    groups.push((g, rows));
                }
            }
            groups.push(("Mouse", MOUSE.iter().map(|m| (m.0.into(), m.1.into())).collect()));
            const ROW: f32 = 21.5;
            const HEAD: f32 = 22.0;
            const AFTER: f32 = 13.0;
            groups.sort_by_key(|g| std::cmp::Reverse(g.1.len()));
            let mut heights = [0.0_f32; 3];
            let mut placed = Vec::new();
            for (g, rows) in groups {
                let c = (0..cols).min_by(|&a, &b| heights[a].total_cmp(&heights[b])).unwrap_or(0);
                placed.push((c, heights[c], g, rows));
                heights[c] += HEAD + ROW * placed.last().map_or(0, |p| p.3.len()) as f32 + AFTER;
            }
            let tall = heights.iter().copied().fold(0.0, f32::max) - AFTER;
            egui::ScrollArea::vertical().max_height((sr.height() - 110.0).max(60.0)).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(w, tall), Sense::hover());
                let p = ui.painter();
                for (c, y, g, rows) in placed {
                    let x = r.left() + c as f32 * (cw + GAP);
                    let y = r.top() + y;
                    p.text(pos2(x, y + 9.0), Align2::LEFT_CENTER, g, FontId::proportional(12.0), th().accent_bright);
                    for (i, (name, keys)) in rows.iter().enumerate() {
                        let cy = y + HEAD + ROW * (i as f32 + 0.5);
                        let kw = keycaps(p, pos2(x + cw, cy), keys, 1.0);
                        paint_text_truncated(p, pos2(x, cy), Align2::LEFT_CENTER, name, FontId::proportional(12.0), th().text, cw - kw - 8.0);
                    }
                }
            });
        });
        !(dismissed || close)
    }
}

fn paint_hit(p: &Painter, r: Rect, h: &Hit, current: bool) {
    let dim = if h.blocked.is_some() { 0.55 } else { 1.0 };
    let c = pos2(r.left() + 18.0, r.center().y);
    let col = if current { th().accent_bright } else { th().text_sec }.gamma_multiply(dim);
    match h.icon {
        Some(i) => icons::draw(p, Rect::from_center_size(c, Vec2::splat(14.0)), i, col),
        None => {
            p.circle_filled(c, 2.0, col);
        }
    }
    let mut right = r.right() - 10.0;
    if let Some(k) = &h.keys {
        right -= keycaps(p, pos2(right, r.center().y), k, dim) + 10.0;
    }
    let side = h.blocked.unwrap_or(&h.group);
    let g = p.layout_no_wrap(side.into(), FontId::proportional(11.0), th().text_sec);
    let name_w = p.layout_no_wrap(h.name.clone(), FontId::proportional(13.0), th().text).size().x;
    let left = r.left() + 36.0;
    if left + name_w.min(110.0) + g.size().x + 14.0 < right {
        right -= g.size().x;
        p.galley(pos2(right, r.center().y - g.size().y * 0.5), g, th().text_sec);
        right -= 12.0;
    }
    paint_text_truncated(p, pos2(left, r.center().y), Align2::LEFT_CENTER, &h.name, FontId::proportional(13.0), th().text.gamma_multiply(dim), right - left);
}

#[cfg(test)]
mod tests {
    use super::*;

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
