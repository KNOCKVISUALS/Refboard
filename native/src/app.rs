use crate::icons::{self, Icon};
use crate::model::{
    bg_color, color_to_hex, is_light_bg, normalize_angle, normalize_hex, now_ms, parse_hex, uid,
    AppState, Asset, Board, BoardItem, Tone, Tool, UndoSnapshot, Viewport, Workspace,
    BG_THEME, BOARD_PRESETS, MAX_HISTORY, PS_BACKGROUNDS, STICKY_TONES,
};
use crate::pins::ADDRESS;
use crate::storage::{self, BgWorker, WorkerCmd, WorkerMsg};
use crate::tray::{self, Tray, TrayEvent};
use crate::win32::{self, on_mac};
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Key, LayerId,
    Order, Painter, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2, ViewportCommand, WindowLevel,
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod about;
mod appearance;
mod arranging;
mod boards;
mod canvas;
mod clip;
mod commands;
mod extras;
mod flow;
mod global_keys;
mod groups;
mod ink;
mod inspector;
mod lined;
mod launch;
mod motion;
mod overlays;
mod peel;
mod picker;
mod rounding;
mod shell;
mod shot;
mod streaming;
mod text;
mod updates;
mod widgets;
#[cfg(test)]
mod share_tests;
#[cfg(test)]
mod tests;
use extras::{ClickThrough, CropMode, Eyedropper};
use streaming::TexSlot;
use text::*;
use canvas::ON_DARK;
use commands::{action, action_row, keys, tip};
use flow::count;
use widgets::*;
use crate::theme::{self, th, veil, EDGE, HOVER, LINE, SELECT, STRONG};
use crate::gl_gray::GrayPass;
use crate::refb;
use crate::storage::THUMB_EDGE;

const MIN_ZOOM: f32 = 0.08;
const MAX_ZOOM: f32 = 5.0;
const TOPBAR_H: f32 = 40.0;

fn traffic_light_inset(ctx: &egui::Context) -> f32 {
    80.0 / ctx.zoom_factor()
}

const RAIL_W: f32 = 48.0;
const INSPECTOR_W: f32 = 244.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Handle {
    N,
    S,
    E,
    W,
    Nw,
    Ne,
    Se,
    Sw,
}

impl Handle {
    fn base_angle(self) -> f32 {
        match self {
            Handle::N => 0.0,
            Handle::Ne => 45.0,
            Handle::E => 90.0,
            Handle::Se => 135.0,
            Handle::S => 180.0,
            Handle::Sw => 225.0,
            Handle::W => 270.0,
            Handle::Nw => 315.0,
        }
    }

    fn sx_sy(self) -> (f32, f32) {
        match self {
            Handle::N => (0.0, -1.0),
            Handle::S => (0.0, 1.0),
            Handle::E => (1.0, 0.0),
            Handle::W => (-1.0, 0.0),
            Handle::Nw => (-1.0, -1.0),
            Handle::Ne => (1.0, -1.0),
            Handle::Se => (1.0, 1.0),
            Handle::Sw => (-1.0, 1.0),
        }
    }

    fn resize_cursor(self, rot_deg: f32) -> CursorIcon {
        let total = (self.base_angle() + rot_deg).rem_euclid(360.0);
        match ((total / 45.0).round() as i32) % 4 {
            0 => CursorIcon::ResizeVertical,
            1 => CursorIcon::ResizeNeSw,
            2 => CursorIcon::ResizeHorizontal,
            _ => CursorIcon::ResizeNwSe,
        }
    }
}

#[derive(Clone)]
struct DragItem {
    id: String,
    orig_x: f32,
    orig_y: f32,
    w: f32,
    h: f32,
}

enum Interaction {
    Pan {
        start_screen: Pos2,
        orig_vp: (f32, f32),
    },
    Drag {
        start_world: Pos2,
        moved: bool,
        items: Vec<DragItem>,
        others: Vec<Rect>,
    },
    Resize {
        handle: Handle,
        item_id: String,
        start_world: Pos2,
        orig: (f32, f32, f32, f32, f32),
        aspect: f32,
        keep_aspect: bool,
        orig_font: f32,
        from: Pos2,
        moved: bool,
    },
    Rotate {
        item_id: String,
        side_base_angle: f32,
        center_screen: Pos2,
        start_angle: f32,
        orig_rot: f32,
        from: Pos2,
        moved: bool,
    },
    Marquee {
        start_screen: Pos2,
        start_world: Pos2,
    },
    Draw {
        tool: Tool,
        start_world: Pos2,
        cur_world: Pos2,
        start_screen: Pos2,
    },
    ConnectorEnd {
        item_id: String,
        is_start: bool,
        from: Pos2,
        moved: bool,
    },
    Ink {
        tool: Tool,
        pts: Vec<Pos2>,
        cur: Pos2,
    },
    Erase {
        gone: HashSet<String>,
        last: Pos2,
    },
    Zoom {
        at: Pos2,
        last: f32,
        moved: bool,
    },
}

enum Modal {
    CreateBoard { name: String, preset: usize, layout: Option<usize> },
    RenameBoard { board_id: String, name: String },
    DeleteBoardConfirm { board_id: String, name: String },
    AddUrl { is_image: bool, url: String, title: String, note: String, anchor: (f32, f32), wrong: Option<&'static str> },
    Settings,
    Welcome { seen: (usize, usize) },
    Palette(commands::PaletteState),
    Shortcuts,
    Boards { renaming: Option<(String, String)> },
    Quit { error: Option<String> },
}

enum Popup {
    Board,
    Add,
    ShapeTool { pos: Pos2 },
    Swatch { pos: Pos2, hex: String },
    Context { pos: Pos2, item_id: Option<String>, world_pt: Pos2 },
}

struct ImportJob {
    board: String,
    cancel: Arc<AtomicBool>,
    done: usize,
    total: usize,
    stepped: bool,
    open: bool,
}

struct Lightbox {
    item_id: String,
    compare: bool,
}

pub struct RefboardApp {
    ctx: egui::Context,
    state: AppState,
    worker: BgWorker,
    hwnd: isize,
    theme_fade: Option<(crate::theme::Theme, &'static crate::theme::Theme, Instant)>,
    corners_for: Option<bool>,
    window_rounded: bool,
    asset_index: HashMap<String, usize>,
    textures: HashMap<String, TexSlot>,
    loading_tex: HashMap<String, u32>,
    failed_tex: HashMap<String, u32>,
    gray: Option<GrayPass>,
    picture_ids: Option<HashMap<String, u64>>,
    pages: bool,
    picture_to: Option<(PathBuf, u8)>,
    crop: Option<CropMode>,
    eyedropper: Option<Eyedropper>,
    screen_pick: Option<crate::screen_pick::ScreenPick>,
    picker: Option<picker::Picker>,
    radius_step: bool,
    click_through: Option<ClickThrough>,
    global_keys: global_keys::GlobalKeys,
    v_down: bool,
    ctrl_seen: Option<Instant>,
    full_textures: HashMap<String, TextureHandle>,
    loading_full: HashSet<String>,
    trimmer: crate::mem::Trimmer,
    tex_changed: bool,
    tex_count: usize,

    workspace: Workspace,
    tool: Tool,
    shape_group_tool: Tool,
    selected: Vec<String>,
    editing_id: Option<String>,
    editing_buf: String,
    edit: Option<EditSession>,
    edit_rect: Rect,
    sticky_tone: usize,
    inspector_open: bool,
    always_on_top: bool,
    panels_hidden: bool,
    panels_told: bool,
    full_screen: bool,
    was_size: Option<Vec2>,
    window_title: String,
    maximized: bool,

    vp: Viewport,
    vp_target: Option<Viewport>,
    vp_target_speed: f32,
    vp_pull: f32,
    vp_initialized: bool,
    canvas_rect: Rect,
    context_bar_rect: Rect,
    hide_next: bool,
    nudge_at: Option<Instant>,
    context_bar_pos: Option<Pos2>,
    zoom_hud_rect: Rect,
    fps_hud_rect: Rect,
    import_card_rect: Rect,

    interaction: Option<Interaction>,
    ink: ink::Ink,
    snap_guides: Vec<(bool, f32)>,
    glide: Option<arranging::Glide>,
    last_layout: Option<crate::arrange::Layout>,
    gap_changed: bool,
    stage: motion::Stage,
    peels: peel::Peels,
    clip: Option<clip::Clip>,
    alone: Option<String>,
    hovered_id: Option<String>,

    topbar_visible: bool,
    topbar_last_active: Instant,
    launch_peek_until: Instant,

    undo_stack: Vec<UndoSnapshot>,
    redo_stack: Vec<UndoSnapshot>,
    nudge: Option<(Instant, Vec<String>)>,
    drop_focus: bool,
    save_dirty_at: Option<Instant>,
    pending_save: Option<u64>,
    unsaved: bool,
    tray: Option<Tray>,
    #[cfg(windows)]
    drops: Option<crate::drops::Drops>,
    in_tray: bool,
    quitting: bool,

    imports: BTreeMap<u64, ImportJob>,
    import_batch_id: u64,
    import_total: usize,
    import_done: usize,
    import_active: bool,
    import_hide_at: Option<Instant>,

    popup: Option<Popup>,
    popup_opened_at: Instant,
    modal: Option<Modal>,
    lightbox: Option<Lightbox>,
    fx: overlays::Fx,
    toast: Option<(String, bool, Instant, Instant)>,

    frame_times: VecDeque<f32>,
    last_frame_instant: Instant,
    fps_active: Instant,
    fps_display: f32,
    fps_last_report: Instant,

    panel_step: Option<(String, Id)>,
    tag_input: String,
    swatch_hex_buf: String,
    swatch_hex_id: String,
    visual: HashMap<String, String>,
    indexing: bool,
    index_failed: bool,
    cutting: Option<String>,
    palette_seed: u64,
    updates: updates::Updates,
    launch: Option<launch::Launch>,
    flow: flow::Flow,
}

impl RefboardApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (state, found) = storage::load_state();
        crate::theme::set(*crate::theme::by_id(&state.settings.theme));
        cc.egui_ctx.set_visuals(th().visuals());
        cc.egui_ctx.all_styles_mut(|s| {
            use egui::TextStyle::*;
            s.text_styles.extend([(Body, ty::body()), (Button, ty::body()), (Small, ty::small()), (Monospace, ty::value())]);
            s.drag_value_text_style = Monospace;
            s.spacing.tooltip_width = 280.0;
            s.spacing.scroll.floating_allocated_width = 0.0;
            s.spacing.scroll.bar_outer_margin = 2.0;
            s.spacing.scroll.bar_width = 8.0;
            s.spacing.scroll.floating_width = 4.0;
            s.spacing.scroll.dormant_handle_opacity = 0.5;
        });
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        crate::fonts::install(&cc.egui_ctx);
        let vp = state
            .boards
            .iter()
            .find(|b| b.id == state.active_board_id)
            .map(|b| b.viewport.clone())
            .unwrap_or_default();

        let worker = BgWorker::spawn(cc.egui_ctx.clone());
        let now = Instant::now();
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            state,
            worker,
            hwnd: 0,
            theme_fade: None,
            corners_for: None,
            window_rounded: false,
            asset_index: HashMap::new(),
            textures: HashMap::new(),
            loading_tex: HashMap::new(),
            failed_tex: HashMap::new(),
            gray: cc.gl.as_ref().and_then(|gl| GrayPass::new(gl).ok()),
            picture_ids: None,
            pages: false,
            picture_to: None,
            crop: None,
            eyedropper: None,
            screen_pick: None,
            picker: None,
            radius_step: false,
            click_through: None,
            global_keys: Default::default(),
            v_down: false,
            ctrl_seen: None,
            full_textures: HashMap::new(),
            loading_full: HashSet::new(),
            trimmer: crate::mem::Trimmer::new(now),
            tex_changed: false,
            tex_count: 0,
            workspace: Workspace::Reference,
            tool: Tool::Select,
            shape_group_tool: Tool::Shape,
            selected: Vec::new(),
            editing_id: None,
            editing_buf: String::new(),
            edit: None,
            edit_rect: Rect::NOTHING,
            sticky_tone: 0,
            inspector_open: false,
            always_on_top: false,
            panels_hidden: false,
            panels_told: false,
            full_screen: false,
            was_size: None,
            window_title: String::new(),
            maximized: false,
            vp,
            vp_target: None,
            vp_target_speed: 20.0,
            vp_pull: 1.0,
            vp_initialized: false,
            canvas_rect: Rect::from_min_size(Pos2::ZERO, vec2(1080.0, 720.0)),
            context_bar_rect: Rect::NOTHING,
            hide_next: false,
            nudge_at: None,
            context_bar_pos: None,
            zoom_hud_rect: Rect::NOTHING,
            fps_hud_rect: Rect::NOTHING,
            import_card_rect: Rect::NOTHING,
            interaction: None,
            ink: ink::Ink::default(),
            snap_guides: Vec::new(),
            glide: None,
            last_layout: None,
            gap_changed: false,
            stage: motion::Stage::default(),
            peels: peel::Peels::default(),
            clip: None,
            alone: None,
            hovered_id: None,
            topbar_visible: true,
            topbar_last_active: now,
            launch_peek_until: now + Duration::from_millis(1600),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            nudge: None,
            drop_focus: false,
            save_dirty_at: None,
            pending_save: None,
            unsaved: false,
            tray: None,
            #[cfg(windows)]
            drops: None,
            in_tray: false,
            quitting: false,
            imports: BTreeMap::new(),
            import_batch_id: 0,
            import_total: 0,
            import_done: 0,
            import_active: false,
            import_hide_at: None,
            popup: None,
            popup_opened_at: now,
            modal: None,
            lightbox: None,
            fx: overlays::Fx::default(),
            toast: None,
            frame_times: VecDeque::with_capacity(28),
            last_frame_instant: now,
            fps_active: now,
            fps_display: 0.0,
            fps_last_report: now,
            panel_step: None,
            tag_input: String::new(),
            swatch_hex_buf: String::new(),
            swatch_hex_id: String::new(),
            visual: HashMap::new(),
            indexing: false,
            index_failed: false,
            cutting: None,
            palette_seed: 0,
            updates: updates::Updates::new(),
            launch: None,
            flow: flow::Flow::default(),
        };
        match found {
            storage::Loaded::Fine => {}
            storage::Loaded::FromBackup => app.show_toast("Your boards were read from the backup, because the latest file was damaged.", false),
            storage::Loaded::Damaged => {
                app.show_toast("Your saved boards could not be read. The damaged file is kept in your library folder.", true);
                app.flow.toast_undo = Some(flow::ToastUndo::Folder);
            }
        }
        app
    }

    fn active_board(&self) -> &Board {
        self.state
            .boards
            .iter()
            .find(|b| b.id == self.state.active_board_id)
            .unwrap_or(&self.state.boards[0])
    }

    fn active_board_mut(&mut self) -> &mut Board {
        let id = self.state.active_board_id.clone();
        if let Some(pos) = self.state.boards.iter().position(|b| b.id == id) {
            &mut self.state.boards[pos]
        } else {
            &mut self.state.boards[0]
        }
    }

    fn asset_by_id(&self, id: &str) -> Option<&Asset> {
        self.asset_index.get(id).and_then(|&n| self.state.assets.get(n)).filter(|a| a.id == id)
            .or_else(|| self.state.assets.iter().find(|a| a.id == id))
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        let now = Instant::now();
        let shown = if is_error { 8000 } else { 2900 };
        self.toast = Some((msg.into(), is_error, now, now + Duration::from_millis(shown)));
        self.flow.toast_undo = None;
    }

    fn schedule_save(&mut self) {
        self.unsaved |= !self.state.settings.auto_save;
        self.schedule_view_save();
    }

    fn schedule_view_save(&mut self) {
        if self.state.settings.auto_save {
            self.save_dirty_at = Some(Instant::now() + Duration::from_millis(350));
        }
    }

    fn save_now(&mut self) -> Result<(), String> {
        storage::save_state(&self.state, storage::save_ticket())?;
        (self.save_dirty_at, self.pending_save) = (None, None);
        self.unsaved = false;
        Ok(())
    }

    fn quit(&mut self, ctx: &egui::Context) {
        self.finish_edit();
        self.commit_crop();
        self.sync_vp_to_board();
        if self.unsaved {
            self.leave_tray();
            self.lightbox = None;
            self.modal = Some(Modal::Quit { error: None });
            return;
        }
        if self.save_dirty_at.is_some() || self.pending_save.is_some() {
            if let Err(e) = self.save_now() {
                self.leave_tray();
                self.lightbox = None;
                self.modal = Some(Modal::Quit { error: Some(e) });
                return;
            }
        }
        self.exit(ctx);
    }

    fn exit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
        if let Some(t) = self.tray.as_ref().filter(|_| self.in_tray) {
            t.poke();
        }
    }

    fn leave_tray(&mut self) {
        if std::mem::take(&mut self.in_tray) {
            if let Some(t) = &self.tray {
                t.show();
            }
        }
    }

    fn closes_to_tray(&self) -> bool {
        self.state.settings.close_to_tray && self.tray.as_ref().is_some_and(Tray::has_icon)
    }

    fn close_window(&mut self, ctx: &egui::Context) {
        if !self.closes_to_tray() {
            self.quit(ctx);
            return;
        }
        self.finish_edit();
        self.sync_vp_to_board();
        if self.click_through.is_some() {
            self.toggle_click_through(ctx);
            self.toast = None;
            self.hide_next = true;
            return;
        }
        self.popup = None;
        self.interaction = None;
        let first = !std::mem::replace(&mut self.state.settings.tray_told, true);
        if first {
            self.schedule_view_save();
        }
        if self.save_dirty_at.is_some() {
            if let Err(e) = self.save_now() {
                self.show_toast(format!("Refboard stays open. {}", overlays::save_trouble(&e)), true);
                return;
            }
        }
        if let Some(t) = &self.tray {
            t.hide();
            self.in_tray = true;
            if first {
                t.say("Refboard is still running", "Click its icon to open it again. Right-click the icon to quit.");
            }
        }
    }

    fn tick_tray(&mut self, ctx: &egui::Context) {
        self.tick_screen_pick(ctx);
        if std::mem::take(&mut self.hide_next) {
            self.close_window(ctx);
        }
        if let Some(at) = self.nudge_at {
            let left = at.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.nudge_at = None;
                if let Some(t) = &self.tray {
                    t.nudge_pointer();
                }
            } else {
                ctx.request_repaint_after(left);
            }
        }
        let events = self.tray.as_ref().map(Tray::take).unwrap_or_default();
        for e in events {
            match e {
                TrayEvent::Shown => {
                    self.in_tray = false;
                    ctx.input_mut(|i| i.pointer = Default::default());
                    self.nudge_at = Some(Instant::now() + Duration::from_millis(120));
                }
                TrayEvent::Open(files) => self.open_board_files(files),
                TrayEvent::Quit => self.quit(ctx),
                TrayEvent::Key(k) => self.global_key_pressed(ctx, k),
                TrayEvent::KeysTaken(taken) => self.global_keys_answer(taken),
                TrayEvent::SessionEnd => {
                    self.finish_edit();
                    self.commit_crop();
                    self.sync_vp_to_board();
                    self.exit(ctx);
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            self.close_window(ctx);
            if !self.quitting {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
    }

    fn open_link(&mut self, url: &str) {
        match web_address(url) {
            Some(u) if open::that(&u).is_ok() => {}
            Some(_) => self.show_toast("No browser could be opened", true),
            None => self.show_toast("Only web addresses (http or https) can be opened", true),
        }
    }

    // wake the idle window once when the last edit is ready to save
    fn flush_save_if_due(&mut self, ctx: &egui::Context) {
        let Some(due) = self.save_dirty_at else { return };
        if let Some(delay) = due.checked_duration_since(Instant::now()) {
            ctx.request_repaint_after(delay);
            return;
        }
        let ticket = storage::save_ticket();
        self.save_dirty_at = None;
        if self.worker.tx.send(WorkerCmd::SaveState(Box::new(self.state.clone()), ticket)).is_ok() {
            self.pending_save = Some(ticket);
            self.unsaved = false;
        } else if let Err(e) = self.save_now() {
            self.unsaved = true;
            self.show_toast(overlays::save_trouble(&e), true);
        }
    }

    fn push_undo(&mut self) {
        let snap = UndoSnapshot::of(self.active_board(), self.undo_stack.last());
        self.push_step(snap);
    }

    fn push_step(&mut self, snap: UndoSnapshot) {
        self.undo_stack.push(snap);
        if self.undo_stack.len() > MAX_HISTORY {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.panel_step = None;
    }

    fn undo(&mut self) {
        self.finish_edit();
        while let Some(prev) = self.undo_stack.pop() {
            if let Some(cur) = self.restore(prev) {
                self.redo_stack.push(cur);
                self.show_restored(false);
                return;
            }
        }
    }

    fn redo(&mut self) {
        self.finish_edit();
        while let Some(next) = self.redo_stack.pop() {
            if let Some(cur) = self.restore(next) {
                self.undo_stack.push(cur);
                self.show_restored(true);
                return;
            }
        }
    }

    fn restore(&mut self, mut snap: UndoSnapshot) -> Option<UndoSnapshot> {
        let pos = self.state.boards.iter().position(|b| b.id == snap.board_id)?;
        let mut cur = UndoSnapshot::of(&self.state.boards[pos], Some(&snap));
        if let Some(other) = snap.also.take() {
            if let Some(b) = self.state.boards.iter_mut().find(|b| b.id == other.board_id) {
                cur.also = Some(Box::new(UndoSnapshot::of(b, Some(&other))));
                b.updated_at = now_ms();
                b.items = other.into_items();
            }
        }
        if self.state.active_board_id != snap.board_id {
            self.switch_board(snap.board_id.clone());
        }
        let b = &mut self.state.boards[pos];
        b.background = snap.background.clone();
        b.updated_at = now_ms();
        b.items = snap.into_items();
        self.selected.clear();
        self.editing_id = None;
        self.panel_step = None;
        self.schedule_save();
        Some(cur)
    }

    fn screen_to_world(&self, p: Pos2) -> Pos2 {
        pos2(
            (p.x - self.canvas_rect.left() - self.vp.x) / self.vp.zoom,
            (p.y - self.canvas_rect.top() - self.vp.y) / self.vp.zoom,
        )
    }

    fn world_to_screen(&self, p: Pos2) -> Pos2 {
        pos2(
            self.canvas_rect.left() + self.vp.x + p.x * self.vp.zoom,
            self.canvas_rect.top() + self.vp.y + p.y * self.vp.zoom,
        )
    }

    fn viewport_center_world(&self) -> (f32, f32) {
        let c = self.screen_to_world(self.canvas_rect.center());
        (c.x, c.y)
    }

    fn sync_vp_to_board(&mut self) {
        let vp = self.vp.clone();
        self.active_board_mut().viewport = vp;
    }

    fn zoom_at(&mut self, screen_pt: Pos2, factor: f32) {
        let px = screen_pt.x - self.canvas_rect.left();
        let py = screen_pt.y - self.canvas_rect.top();
        let base = self.vp_target.as_ref().unwrap_or(&self.vp);
        let next = (base.zoom * factor).clamp(MIN_ZOOM.min(base.zoom), MAX_ZOOM);
        let scale = next / base.zoom;
        let nx = px - (px - base.x) * scale;
        let ny = py - (py - base.y) * scale;
        self.fly_to(Viewport { x: nx, y: ny, zoom: next }, false);
    }

    fn fly_to(&mut self, to: Viewport, soft: bool) {
        if !soft {
            self.vp_pull = 1.0;
        } else if self.vp_target.is_none() {
            self.vp_pull = 0.0;
        }
        self.vp_target = Some(to);
        self.vp_target_speed = if soft { 13.0 } else { 20.0 };
    }

    fn scrub_zoom(&mut self, at: Pos2, factor: f32) {
        self.vp_target = None;
        self.zoom_at(at, factor);
        self.vp = self.vp_target.take().unwrap_or_default();
    }

    fn step_camera_animation(&mut self, ctx: &egui::Context) {
        let Some(tgt) = self.vp_target.clone() else { return };
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let off = motion::level() == motion::Level::Off;
        self.vp_pull += (1.0 - self.vp_pull) * (1.0 - (-16.0 * dt).exp());
        let t = if off { 1.0 } else { 1.0 - (-self.vp_target_speed * self.vp_pull * dt).exp() };
        let zoom = self.vp.zoom * (tgt.zoom / self.vp.zoom).powf(t);
        let gap = tgt.zoom - self.vp.zoom;
        let k = if gap.abs() > self.vp.zoom * 0.001 { (zoom - self.vp.zoom) / gap } else { t };
        self.vp.x += (tgt.x - self.vp.x) * k;
        self.vp.y += (tgt.y - self.vp.y) * k;
        self.vp.zoom = zoom;
        let done = (tgt.x - self.vp.x).abs() < 0.25
            && (tgt.y - self.vp.y).abs() < 0.25
            && (tgt.zoom / self.vp.zoom - 1.0).abs() < 0.0005;
        if done {
            self.vp = tgt.clone();
            self.vp_target = None;
            self.sync_vp_to_board();
            self.schedule_view_save();
        } else {
            self.sync_vp_to_board();
            ctx.request_repaint();
        }
    }

    fn reset_zoom(&mut self) {
        let w = self.canvas_rect.width();
        let h = self.canvas_rect.height();
        let (tx, ty) = if let Some(b) = Self::bounds_of_items(&self.active_board().items) {
            (w * 0.5 - (b.left() + b.width() * 0.5), h * 0.5 - (b.top() + b.height() * 0.5))
        } else {
            (w * 0.5, h * 0.5)
        };
        self.fly_to(Viewport { x: tx, y: ty, zoom: 1.0 }, true);
    }

    fn bounds_of_items(items: &[BoardItem]) -> Option<Rect> {
        if items.is_empty() {
            return None;
        }
        let (mut min_x, mut min_y, mut max_x, mut max_y) =
            (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for it in items {
            min_x = min_x.min(it.x);
            min_y = min_y.min(it.y);
            max_x = max_x.max(it.x + it.w);
            max_y = max_y.max(it.y + it.h);
        }
        Some(Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y)))
    }

    fn fit_items(&mut self, items: &[BoardItem]) {
        self.fit_items_up_to(items, 2.2);
    }

    fn open_canvas(&self) -> Rect {
        let r = self.canvas_rect;
        let top = if self.topbar_visible { TOPBAR_H } else { 0.0 };
        let left = if self.has_tools() && !self.panels_hidden { RAIL_W } else { 0.0 };
        Rect::from_min_max(pos2(r.left() + left, r.top() + top), r.max)
    }

    fn fit_items_up_to(&mut self, items: &[BoardItem], most: f32) {
        let all = &self.active_board().items;
        let seen: Vec<BoardItem> = items.iter().map(|i| clip::settled(i, all)).collect();
        let Some(bounds) = clip::bounds(&seen) else {
            self.reset_zoom();
            return;
        };
        let area = self.open_canvas();
        let pad = (area.size().min_elem() * 0.05).clamp(12.0, 48.0);
        let cw = (area.width() - pad * 2.0).max(40.0);
        let ch = (area.height() - pad * 2.0).max(40.0);
        let z = (cw / bounds.width().max(1.0))
            .min(ch / bounds.height().max(1.0))
            .clamp(0.01, most);
        let mid = area.center() - self.canvas_rect.min;
        let tx = mid.x - bounds.center().x * z;
        let ty = mid.y - bounds.center().y * z;
        self.fly_to(Viewport { x: tx, y: ty, zoom: z }, true);
    }

    fn fit_on_screen(&mut self) {
        let items = self.active_board().items.clone();
        self.fit_items_up_to(&items, MAX_ZOOM);
    }

    fn fit_all(&mut self) {
        let items = self.active_board().items.clone();
        self.fit_items(&items);
    }

    fn fit_selection(&mut self) {
        let sel: Vec<BoardItem> = self
            .active_board()
            .items
            .iter()
            .filter(|i| self.selected.contains(&i.id))
            .cloned()
            .collect();
        if sel.is_empty() {
            self.fit_all();
        } else {
            self.fit_items(&sel);
        }
    }

    fn switch_board(&mut self, board_id: String) {
        if self.state.active_board_id == board_id {
            return;
        }
        self.finish_edit();
        self.sync_vp_to_board();
        let at = |id: &str| self.state.boards.iter().position(|b| b.id == id);
        let side = if at(&board_id) < at(&self.state.active_board_id) { -1.0 } else { 1.0 };
        self.state.active_board_id = board_id;
        self.selected.clear();
        self.editing_id = None;
        self.interaction = None;
        self.crop = None;
        self.vp = self.active_board().viewport.clone();
        self.vp_target = None;
        self.vp_initialized = false;
        self.prune_inactive_textures();
        self.schedule_view_save();
        self.show_board(side);
    }

    fn prune_inactive_textures(&mut self) {
        let keep: HashSet<String> = self
            .active_board()
            .items
            .iter()
            .filter_map(|i| i.asset_id.clone())
            .collect();
        self.textures.retain(|id, _| keep.contains(id));
        self.failed_tex.clear();
        self.full_textures.clear();
        self.loading_full.clear();
    }

    fn process_worker_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.worker.rx.try_recv() {
            match msg {
                WorkerMsg::StateSaved(ticket, result) => {
                    // a newer save may already have finished
                    if self.pending_save == Some(ticket) {
                        self.pending_save = None;
                        if let Err(e) = result {
                            self.unsaved = true;
                            self.show_toast(overlays::save_trouble(&e), true);
                        }
                    }
                }
                WorkerMsg::Tagged(id, tags) => {
                    self.visual.insert(id, tags);
                }
                WorkerMsg::Indexed(ok) => {
                    self.indexing = false;
                    self.tex_changed = true;
                    if !ok {
                        self.index_failed = true;
                        self.show_toast("Some images could not be indexed. Search by file name.", true);
                    }
                }
                WorkerMsg::Cut(board, item, old, result) => {
                    self.cutting = None;
                    self.tex_changed = true;
                    let asset = match result {
                        Ok(a) => *a,
                        Err(e) => {
                            self.show_toast(format!("Cannot remove the background. {e}"), true);
                            continue;
                        }
                    };
                    if let Some(pos) = self.state.boards.iter().position(|b| b.id == board) {
                        if let Some(i) =
                            self.state.boards[pos].items.iter().position(|i| i.id == item && i.asset_id.as_ref() == Some(&old) && !i.locked)
                        {
                            self.push_step(UndoSnapshot::of(&self.state.boards[pos], self.undo_stack.last()));
                            if self.state.active_board_id == board {
                                self.start_reveal(&item, &old, &asset.id);
                            }
                            self.state.boards[pos].items[i].asset_id = Some(asset.id.clone());
                            self.state.assets.push(asset);
                            self.schedule_save();
                            self.toast_undo_step("Background removed");
                            continue;
                        }
                    }
                    storage::discard_uncommitted(&asset);
                    self.show_toast("The image changed. Select it and try again.", true);
                }
                WorkerMsg::TextureLoaded {
                    asset_id,
                    tier,
                    image,
                    thumb_name,
                } => {
                    self.loading_tex.remove(&asset_id);
                    self.flow.previews.take(ctx, &asset_id, &image);
                    if self.active_board().items.iter().any(|i| i.asset_id.as_ref() == Some(&asset_id)) {
                        self.store_texture(ctx, &asset_id, tier, image);
                    }
                    if let Some(tn) = thumb_name {
                        if let Some(a) = self.state.assets.iter_mut().find(|a| a.id == asset_id) {
                            a.thumb_name = Some(tn);
                            self.schedule_view_save();
                        }
                    }
                }
                WorkerMsg::TextureFailed { asset_id, tier } => {
                    self.loading_tex.remove(&asset_id);
                    self.failed_tex.insert(asset_id, if tier > THUMB_EDGE { THUMB_EDGE } else { 0 });
                }
                WorkerMsg::PixelsLoaded { asset_id, image } => self.pixels_loaded(asset_id, image),
                WorkerMsg::ClipboardSet { seq } => self.clipboard_set(seq),
                WorkerMsg::BoardOpened(o) => self.board_opened(*o),
                WorkerMsg::FullImageLoaded { asset_id, image } => {
                    if !self.loading_full.remove(&asset_id) {
                        continue;
                    }
                    let tex = ctx.load_texture(format!("full_{asset_id}"), image, streaming::TEX_OPTS);
                    self.full_textures.clear();
                    self.full_textures.insert(asset_id, tex);
                    self.tex_changed = true;
                }
                WorkerMsg::FullImageFailed { asset_id } => {
                    self.loading_full.remove(&asset_id);
                }
                WorkerMsg::PaletteExtracted {
                    asset_id,
                    target_palette_id,
                    colors,
                } => {
                    if let Some(a) = self.state.assets.iter_mut().find(|a| a.id == asset_id) {
                        a.palette = colors.clone();
                    }
                    if let Some(ref pid) = target_palette_id {
                        if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| &i.id == pid && i.r#type == "palette") {
                            slot.colors = Some(colors);
                            if slot.asset_id.is_none() {
                                slot.asset_id = Some(asset_id);
                            }
                        }
                    }
                    self.schedule_save();
                    self.show_toast(
                        if target_palette_id.is_some() {
                            "Palette updated"
                        } else {
                            "Palette added"
                        },
                        false,
                    );
                }
                WorkerMsg::ImportProgress { batch_id, done } => {
                    if let Some(j) = self.imports.get_mut(&batch_id) {
                        j.done = done;
                        self.count_imports();
                    }
                }
                WorkerMsg::ImportedAsset {
                    asset,
                    image,
                    anchor,
                    index,
                    total,
                    batch_id,
                } => {
                    let Some(job) = self.imports.get_mut(&batch_id) else {
                        storage::discard_uncommitted(&asset);
                        continue;
                    };
                    let Some(pos) = self.state.boards.iter().position(|b| b.id == job.board) else {
                        storage::discard_uncommitted(&asset);
                        continue;
                    };
                    let first = !std::mem::replace(&mut job.stepped, true);
                    let board = job.board.clone();
                    let here = board == self.state.active_board_id;
                    let cols = (total as f32).sqrt().ceil().clamp(1.0, 3.0) as usize;
                    let cell_w = 280.0_f32;
                    let gap = 20.0_f32;
                    let total_w = cols.min(total) as f32 * (cell_w + gap) - gap;
                    let col = index % cols;
                    let row = index / cols;
                    let ratio = (asset.width.max(1) as f32 / asset.height.max(1) as f32).max(0.2);
                    let h = (cell_w / ratio).min(420.0).round().max(1.0);
                    let w = (h * ratio).round().max(1.0);
                    let x = (anchor.0 - total_w * 0.5 + col as f32 * (cell_w + gap) + (cell_w - w) * 0.5).round();
                    let y = (anchor.1 - 160.0 + row as f32 * 440.0).round();

                    let mut item = BoardItem::new("image", x, y, w, h);
                    item.asset_id = Some(asset.id.clone());
                    item.fit = Some("contain".into());
                    let id = item.id.clone();

                    let asset_id = asset.id.clone();
                    self.state.assets.push(*asset);
                    self.schedule_save();
                    if first {
                        let snap = UndoSnapshot::of(&self.state.boards[pos], self.undo_stack.last());
                        self.push_step(snap);
                    }
                    let b = &mut self.state.boards[pos];
                    item.z = b.items.iter().map(|i| i.z).max().unwrap_or(0).saturating_add(1);
                    b.items.push(item);
                    if here {
                        self.store_texture(ctx, &asset_id, THUMB_EDGE, image);
                        if first {
                            self.selected.clear();
                        }
                        self.show_arrival(std::slice::from_ref(&id));
                        self.selected.push(id);
                    }
                }
                WorkerMsg::ImportFinished {
                    batch_id,
                    added,
                    skipped,
                    cancelled,
                    last_err,
                } => {
                    let Some(j) = self.imports.get_mut(&batch_id) else { continue };
                    (j.done, j.open) = (j.total, false);
                    let board = j.board.clone();
                    self.count_imports();
                    if self.imports.values().all(|j| !j.open) {
                        self.imports.clear();
                        self.import_hide_at = Some(Instant::now() + Duration::from_millis(260));
                    }
                    if added > 0 {
                        self.schedule_save();
                        if board == self.state.active_board_id {
                            self.fit_all();
                        } else if let Some(b) = self.state.boards.iter().find(|b| b.id == board) {
                            let name = b.name.clone();
                            self.show_toast(format!("Added {} to {name}", count(added, "image")), false);
                        }
                    }
                    if cancelled {
                        self.show_toast(format!("Stopped, {added} added"), false);
                    } else if skipped > 0 && added == 0 {
                        self.show_toast(format!("Nothing was added: {last_err}"), true);
                    } else if skipped > 0 {
                        self.show_toast(
                            format!("Added {}, skipped {skipped} that couldn't be read", count(added, "image")),
                            true,
                        );
                    }
                }
                WorkerMsg::Toast { msg, is_error } => {
                    self.show_toast(msg, is_error);
                }
            }
        }
    }

    fn next_z(&self) -> i32 {
        self.active_board()
            .items
            .iter()
            .map(|i| i.z)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }

    fn add_item(&mut self, mut item: BoardItem, select: bool) {
        self.push_undo();
        item.z = self.next_z();
        let id = item.id.clone();
        self.active_board_mut().items.push(item);
        self.show_arrival(std::slice::from_ref(&id));
        if select {
            self.selected = vec![id];
        }
        self.schedule_save();
    }

    fn begin_import(&mut self, total: usize) -> (u64, Arc<AtomicBool>) {
        self.import_batch_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        let board = self.state.active_board_id.clone();
        self.imports.insert(self.import_batch_id, ImportJob { board, cancel: cancel.clone(), done: 0, total, stepped: false, open: true });
        self.import_active = true;
        self.import_hide_at = None;
        self.count_imports();
        (self.import_batch_id, cancel)
    }

    fn count_imports(&mut self) {
        self.import_done = self.imports.values().map(|j| j.done).sum();
        self.import_total = self.imports.values().map(|j| j.total).sum();
    }

    fn cancel_imports(&mut self) {
        for j in self.imports.values() {
            j.cancel.store(true, Ordering::Relaxed);
        }
        self.imports.retain(|_, j| j.total > 1);
        self.import_hide_at = Some(Instant::now());
        if self.imports.is_empty() {
            self.show_toast("Stopped", false);
        }
    }

    fn start_import_paths(&mut self, paths: Vec<PathBuf>, anchor: (f32, f32)) {
        if paths.is_empty() {
            return;
        }
        let (batch_id, cancel) = self.begin_import(paths.len());
        let _ = self.worker.tx.send(WorkerCmd::ImportPaths { paths, anchor, batch_id, cancel });
    }

    fn open_file_picker(&mut self, anchor: (f32, f32)) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
            .pick_files()
        {
            self.start_import_paths(paths, anchor);
        }
    }

    fn paste_clipboard(&mut self, anchor: (f32, f32)) {
        if self.paste_own(anchor) {
            return;
        }
        let Ok(mut cb) = arboard::Clipboard::new() else {
            self.show_toast("Another app is holding the clipboard. Try again in a moment.", true);
            return;
        };
        if let Ok(img) = cb.get_image() {
            if let Some(rgba) = image::RgbaImage::from_raw(
                img.width as u32,
                img.height as u32,
                img.bytes.into_owned(),
            ) {
                let mut buf = Cursor::new(Vec::new());
                if image::DynamicImage::ImageRgba8(rgba)
                    .write_to(&mut buf, image::ImageFormat::Png)
                    .is_ok()
                {
                    self.start_import_bytes("Pasted Reference.png".into(), buf.into_inner(), anchor);
                    return;
                }
            }
        }
        if let Ok(text) = cb.get_text() {
            let trimmed = text.trim();
            if web_address(trimmed).is_some() && !trimmed.contains(char::is_whitespace) {
                let lower = trimmed.to_lowercase();
                if [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"]
                    .iter()
                    .any(|e| lower.contains(e))
                {
                    self.start_import_url(trimmed.into(), String::new(), anchor);
                } else {
                    let mut item = BoardItem::new("link", anchor.0 - 130.0, anchor.1 - 70.0, 260.0, 140.0);
                    item.title = Some(extract_domain(trimmed));
                    item.source_url = Some(trimmed.into());
                    item.text = Some(trimmed.into());
                    self.add_item(item, true);
                    self.show_toast("Link pasted", false);
                }
            } else if !trimmed.is_empty() {
                let text = trimmed.chars().take(600).collect();
                self.add_note_with_text(text, anchor);
                self.show_toast("Pasted as a note", false);
            }
        } else {
            self.show_toast("Nothing to paste. Copy an image, a link or some text first.", true);
        }
    }

    fn start_import_bytes(&mut self, name: String, bytes: Vec<u8>, anchor: (f32, f32)) {
        let ext = image::guess_format(&bytes).ok().and_then(|f| f.extensions_str().first()).unwrap_or(&"png").to_string();
        let (batch_id, cancel) = self.begin_import(1);
        let _ = self.worker.tx.send(WorkerCmd::ImportBytes { name, ext, bytes, anchor, batch_id, cancel });
    }

    fn start_import_url(&mut self, url: String, note: String, anchor: (f32, f32)) {
        self.start_import_urls(vec![url], None, note, anchor);
    }

    fn start_import_urls(&mut self, urls: Vec<String>, spare: Option<Vec<u8>>, note: String, anchor: (f32, f32)) {
        let (batch_id, cancel) = self.begin_import(1);
        let _ = self.worker.tx.send(WorkerCmd::ImportUrl { urls, spare, note, anchor, batch_id, cancel });
    }

    fn delete_selected(&mut self) -> usize {
        if self.selected.is_empty() {
            return 0;
        }
        self.push_undo();
        let sel = self.with_ink(&self.selected, false);
        self.show_removal(&sel);
        let b = self.active_board_mut();
        let before = b.items.len();
        b.items.retain(|i| !sel.contains(&i.id));
        let count = before - b.items.len();
        self.selected.clear();
        self.editing_id = None;
        if count > 0 {
            self.schedule_save();
        }
        count
    }

    fn toggle_lock_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let sel = self.selected.clone();
        let all_locked = self
            .active_board()
            .items
            .iter()
            .filter(|i| sel.contains(&i.id))
            .all(|i| i.locked);
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) {
                it.locked = !all_locked;
            }
        }
        self.schedule_save();
    }

    fn unlock_all(&mut self) {
        let n = self.active_board().items.iter().filter(|i| i.locked).count();
        if n == 0 {
            return;
        }
        self.push_undo();
        for it in &mut self.active_board_mut().items {
            it.locked = false;
        }
        self.schedule_save();
        self.show_toast(format!("Unlocked {}", count(n, "item")), false);
    }

    fn toggle_full_screen(&mut self, ctx: &egui::Context) {
        self.full_screen = !self.full_screen;
        self.was_size = Some(ctx.screen_rect().size());
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full_screen));
        if self.full_screen {
            self.show_toast("Full screen. Press F to leave.", false);
        }
    }

    fn rotate_selected(&mut self, delta: f32) {
        let sel = self.selected.clone();
        let turns = |i: &BoardItem| sel.contains(&i.id) && !i.locked && i.r#type != "section";
        if !self.active_board().items.iter().any(turns) {
            return;
        }
        self.push_undo();
        let mut before = Vec::new();
        for it in &mut self.active_board_mut().items {
            if turns(it) {
                before.push((it.id.clone(), it.rotation));
                it.rotation = normalize_angle(it.rotation + delta);
            }
        }
        self.schedule_save();
        self.show_turn(&before);
    }

    fn reset_rotation_selected(&mut self) {
        let sel = self.selected.clone();
        if !self.active_board().items.iter().any(|i| sel.contains(&i.id) && !i.locked && i.rotation != 0.0) {
            return;
        }
        self.push_undo();
        let mut before = Vec::new();
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) && !it.locked {
                before.push((it.id.clone(), it.rotation));
                it.rotation = 0.0;
            }
        }
        self.schedule_save();
        self.show_turn(&before);
    }

    fn reorder_selected(&mut self, mode: &str) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let sel = self.with_ink(&self.selected, true);
        let b = self.active_board_mut();
        let mut idxs: Vec<usize> = (0..b.items.len()).collect();
        idxs.sort_by_key(|&i| b.items[i].z);
        let picked = |i: usize| sel.contains(&b.items[i].id);
        let n = idxs.len();
        match mode {
            "forward" => (1..n).rev().for_each(|k| if picked(idxs[k - 1]) && !picked(idxs[k]) { idxs.swap(k - 1, k) }),
            "backward" => (1..n).for_each(|k| if picked(idxs[k]) && !picked(idxs[k - 1]) { idxs.swap(k - 1, k) }),
            "front" => idxs.sort_by_key(|&i| picked(i)),
            _ => idxs.sort_by_key(|&i| !picked(i)),
        }
        for (rank, i) in idxs.into_iter().enumerate() {
            b.items[i].z = rank as i32;
        }
        self.show_landing(&sel);
        self.schedule_save();
    }

    fn group_selected(&mut self) {
        if self.selected.len() < 2 {
            return;
        }
        self.push_undo();
        let gid = uid("grp");
        let sel = self.selected.clone();
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) {
                it.group_id = Some(gid.clone());
            }
        }
        self.show_landing(&sel);
        self.schedule_save();
        self.show_toast("Grouped", false);
    }

    fn ungroup_selected(&mut self) {
        let sel = self.selected.clone();
        if !self.active_board().items.iter().any(|i| sel.contains(&i.id) && i.group_id.is_some()) {
            return;
        }
        self.push_undo();
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) {
                it.group_id = None;
            }
        }
        self.schedule_save();
    }

    fn align_selected(&mut self, mode: &str) {
        let sel = self.selected.clone();
        let unlocked: Vec<BoardItem> = self
            .active_board()
            .items
            .iter()
            .filter(|i| sel.contains(&i.id) && !i.locked)
            .cloned()
            .collect();
        if unlocked.len() < 2 {
            return;
        }
        let Some(bounds) = Self::bounds_of_items(&unlocked) else {
            return;
        };
        self.push_undo();
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) && !it.locked {
                match mode {
                    "left" => it.x = bounds.left(),
                    "centerH" => it.x = bounds.left() + (bounds.width() - it.w) * 0.5,
                    "right" => it.x = bounds.right() - it.w,
                    "top" => it.y = bounds.top(),
                    "centerV" => it.y = bounds.top() + (bounds.height() - it.h) * 0.5,
                    "bottom" => it.y = bounds.bottom() - it.h,
                    _ => {}
                }
            }
        }
        self.schedule_save();
        self.finish_moves(&unlocked);
    }

    fn distribute_selected(&mut self, horizontal: bool) {
        let sel = self.selected.clone();
        let mut idxs: Vec<usize> = self
            .active_board()
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| sel.contains(&i.id) && !i.locked)
            .map(|(idx, _)| idx)
            .collect();
        if idxs.len() < 3 {
            return;
        }
        self.push_undo();
        let before: Vec<BoardItem> = idxs.iter().map(|&i| self.active_board().items[i].clone()).collect();
        let b = self.active_board_mut();
        if horizontal {
            idxs.sort_by(|&a, &c| b.items[a].x.total_cmp(&b.items[c].x));
            let first = b.items[idxs[0]].x;
            let last_r = b.items[*idxs.last().unwrap()].x + b.items[*idxs.last().unwrap()].w;
            let total_w: f32 = idxs.iter().map(|&i| b.items[i].w).sum();
            let gap = (last_r - first - total_w) / (idxs.len() - 1) as f32;
            let mut cur = first;
            for i in idxs {
                b.items[i].x = cur.round();
                cur += b.items[i].w + gap;
            }
        } else {
            idxs.sort_by(|&a, &c| b.items[a].y.total_cmp(&b.items[c].y));
            let first = b.items[idxs[0]].y;
            let last_b = b.items[*idxs.last().unwrap()].y + b.items[*idxs.last().unwrap()].h;
            let total_h: f32 = idxs.iter().map(|&i| b.items[i].h).sum();
            let gap = (last_b - first - total_h) / (idxs.len() - 1) as f32;
            let mut cur = first;
            for i in idxs {
                b.items[i].y = cur.round();
                cur += b.items[i].h + gap;
            }
        }
        self.schedule_save();
        self.finish_moves(&before);
    }

    fn match_selected_size(&mut self, width: bool) {
        let sel = self.selected.clone();
        let unlocked: Vec<BoardItem> = self
            .active_board()
            .items
            .iter()
            .filter(|i| sel.contains(&i.id) && !i.locked)
            .cloned()
            .collect();
        if unlocked.len() < 2 {
            return;
        }
        let (rw, rh) = (unlocked[0].w, unlocked[0].h);
        self.push_undo();
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) && !it.locked {
                let ratio = it.w / it.h.max(1.0);
                if width {
                    it.w = rw;
                    if it.r#type == "image" {
                        it.h = (rw / ratio).max(40.0).round();
                    }
                } else {
                    it.h = rh;
                    if it.r#type == "image" {
                        it.w = (rh * ratio).max(40.0).round();
                    }
                }
            }
        }
        self.schedule_save();
    }

    fn copy_text(&mut self, text: &str, ok_msg: &str) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text.to_string())) {
            Ok(()) => {
                self.show_toast(ok_msg, false)
            }
            Err(_) => self.show_toast("Couldn't copy: another app is holding the clipboard. Try again.", true),
        }
    }

    fn remove_bg(&mut self, item: &BoardItem) {
        if self.cutting.is_some() {
            self.show_toast("Background removal is in progress", false);
            return;
        }
        if item.locked {
            self.show_toast("Unlock the image first", true);
            return;
        }
        if let Some(a) = item.asset_id.as_deref().and_then(|id| self.asset_by_id(id)) {
            if self.worker.tx.send(WorkerCmd::Cut(self.state.active_board_id.clone(), item.id.clone(), Box::new(a.clone()))).is_ok() {
                self.cutting = Some(item.id.clone());
                self.show_toast("Removing background…", false);
            } else {
                self.show_toast("Cannot start background removal. Restart Refboard.", true);
            }
        } else {
            self.show_toast("The original image is missing. Import it again.", true);
        }
    }

    fn request_extract_palette(&mut self, asset_id: &str) {
        if let Some(a) = self.asset_by_id(asset_id) {
            let _ = self.worker.tx.send(WorkerCmd::ExtractPalette {
                asset_id: a.id.clone(),
                file_name: a.file_name.clone(),
                target_palette_id: None,
                seed: 0,
            });
            self.show_toast("Reading the colors…", false);
        }
    }

    fn request_shuffle_palette(
        &mut self,
        asset_id: &str,
        target_palette_id: Option<String>,
    ) {
        self.palette_seed = self.palette_seed.wrapping_add(1).max(1);
        let resolved_target = target_palette_id.or_else(|| {
            self.active_board()
                .items
                .iter()
                .rev()
                .find(|i| i.r#type == "palette" && i.asset_id.as_deref() == Some(asset_id))
                .map(|i| i.id.clone())
        });
        if let Some(a) = self.asset_by_id(asset_id) {
            let _ = self.worker.tx.send(WorkerCmd::ExtractPalette {
                asset_id: a.id.clone(),
                file_name: a.file_name.clone(),
                target_palette_id: resolved_target,
                seed: self.palette_seed,
            });
            self.show_toast("Reading other colors…", false);
        }
    }

    fn hovered_drop_section_id(&self) -> Option<String> {
        let Some(Interaction::Drag { items, moved: true, .. }) = &self.interaction else {
            return None;
        };
        let b = self.active_board();
        if items.iter().any(|di| b.items.iter().any(|x| x.id == di.id && x.r#type == "section")) {
            return None;
        }
        let first = items.first()?;
        let cur = b.items.iter().find(|x| x.id == first.id)?;
        let ctr = pos2(cur.x + cur.w * 0.5, cur.y + cur.h * 0.5);
        b.items
            .iter()
            .rev()
            .find(|x| {
                x.r#type == "section"
                    && Rect::from_min_size(pos2(x.x, x.y), vec2(x.w, x.h)).contains(ctr)
            })
            .map(|x| x.id.clone())
    }

    fn hit_image_swatch(&self, sorted_idx: &[usize], screen_pt: Pos2) -> Option<String> {
        let items = &self.active_board().items;
        for &idx in sorted_idx.iter().rev() {
            let it = &items[idx];
            if it.r#type != "image" || it.rotation.abs() >= 0.01 {
                continue;
            }
            let sz = vec2(it.w * self.vp.zoom, it.h * self.vp.zoom);
            if sz.x <= 88.0 || sz.y <= 48.0 {
                continue;
            }
            let Some(ref aid) = it.asset_id else { continue };
            let Some(asset) = self.asset_by_id(aid) else { continue };
            if asset.palette.is_empty() {
                continue;
            }
            let rect = Rect::from_min_size(self.world_to_screen(pos2(it.x, it.y)), sz);
            let radius = self.corner(it).unwrap_or(0.0);
            let Some((pill, chips)) = image_swatch_rects(rect, asset.palette.len(), radius) else { continue };
            if !pill.contains(screen_pt) {
                continue;
            }
            for (cr, hx) in chips.iter().zip(asset.palette.iter()) {
                if cr.expand(1.5).contains(screen_pt) {
                    return Some(hx.clone());
                }
            }
        }
        None
    }

    fn jump_section(&mut self, dir: i32) {
        let mut secs: Vec<BoardItem> = self
            .active_board()
            .items
            .iter()
            .filter(|i| i.r#type == "section")
            .cloned()
            .collect();
        if secs.is_empty() {
            return;
        }
        secs.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        let cur_idx = self
            .selected
            .first()
            .and_then(|sid| secs.iter().position(|s| &s.id == sid));
        let next_idx = match cur_idx {
            Some(i) => (i as i32 + dir).rem_euclid(secs.len() as i32) as usize,
            None => if dir >= 0 { 0 } else { secs.len() - 1 },
        };
        let target = secs[next_idx].clone();
        self.drop_focus = true;
        self.selected = vec![target.id.clone()];
        let label = target.title.clone().unwrap_or_else(|| "Frame".into());
        self.fit_items(&[target]);
        self.show_toast(format!("Frame: {label} ({} of {})", next_idx + 1, secs.len()), false);
    }

    fn move_selected_to_board(&mut self, target_id: &str) {
        let sel = self.selected.clone();
        if sel.is_empty() || target_id == self.state.active_board_id {
            return;
        }
        let Some(target) = self.state.boards.iter().find(|b| b.id == target_id) else { return };
        let there = UndoSnapshot::of(target, None);
        let mut step = UndoSnapshot::of(self.active_board(), self.undo_stack.last());
        step.also = Some(Box::new(there));
        self.push_step(step);
        self.show_removal(&sel);
        let moved: Vec<BoardItem> = {
            let b = self.active_board_mut();
            let mut out = Vec::new();
            let mut keep = Vec::new();
            for it in b.items.drain(..) {
                if sel.contains(&it.id) {
                    out.push(it);
                } else {
                    keep.push(it);
                }
            }
            b.items = keep;
            out
        };
        let count = moved.len();
        if let Some(tb) = self.state.boards.iter_mut().find(|b| b.id == target_id) {
            let name = tb.name.clone();
            let top = tb.items.iter().map(|i| i.z).max().map_or(0, |z| z.saturating_add(1));
            let low = moved.iter().map(|i| i.z).min().unwrap_or(0);
            tb.items.extend(moved.into_iter().map(|mut i| {
                i.z += top - low;
                i
            }));
            tb.updated_at = now_ms();
            self.selected.clear();
            self.schedule_save();
            self.show_toast(format!("Moved {} to {name}", flow::count(count, "item")), false);
        }
    }

    fn toggle_pin(&mut self, ctx: &egui::Context) {
        self.always_on_top = !self.always_on_top;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.always_on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
        self.show_toast(
            if self.always_on_top {
                "Refboard stays on top of other windows"
            } else {
                "No longer on top"
            },
            false,
        );
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let pasted = self.ctrl_v_pressed(ctx);
        let choosing = self.picker.is_some() && self.eyedropper.is_none();
        if choosing && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.cancel_picker();
            return;
        }
        if commands::typing(ctx) || self.editing_id.is_some() || self.modal.is_some() || self.lightbox.is_some() {
            return;
        }
        if self.tool_mode_keys(ctx) {
            return;
        }
        self.nudge_keys(ctx);
        let mut actions = commands::pressed(ctx, self.workspace);
        if pasted {
            actions.insert(0, if ctx.input(|i| i.modifiers.shift) { "paste_place" } else { "paste" });
        }
        ctx.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Copy => actions.push("copy"),
                    egui::Event::Cut => actions.push("cut"),
                    _ => {}
                }
            }
        });
        if !actions.iter().all(|a| matches!(*a, "eyedropper" | "zoom_in" | "zoom_out" | "fps")) {
            self.picker = None;
        }
        self.run_actions(ctx, actions);
    }

    fn run_actions(&mut self, ctx: &egui::Context, actions: impl IntoIterator<Item = &'static str>) {
        for act in actions {
            match act {
                "esc" if matches!(self.interaction, Some(Interaction::Ink { .. } | Interaction::Erase { .. })) => self.interaction = None,
                "ink_larger" => self.step_width(1),
                "ink_smaller" => self.step_width(-1),
                "ink_swap" => self.swap_ink(),
                "ink_default" => self.default_ink(),
                "deselect" => self.selected.clear(),
                "esc" => {
                    let idle = self.popup.is_none() && self.tool == Tool::Select && self.selected.is_empty();
                    if idle && self.panels_hidden {
                        self.panels_hidden = false;
                    } else if idle && self.full_screen {
                        self.toggle_full_screen(ctx);
                    }
                    self.popup = None;
                    self.tool = Tool::Select;
                    self.editing_id = None;
                    self.selected.clear();
                }
                "pin" => self.toggle_pin(ctx),
                "motion" => self.next_motion(),
                "crop" => self.start_crop_selected(),
                "flip_h" => self.flip_selected(true),
                "flip_v" => self.flip_selected(false),
                "gray" => self.toggle_gray_selected(),
                "gray_board" => self.toggle_board_gray(),
                "eyedropper" => self.toggle_eyedropper(),
                "pack" => self.auto_arrange(),
                "export" => self.export_board_dialog(),
                "pages" => self.pages_dialog(),
                "picture" => self.save_picture_dialog(),
                "open" => self.open_board_dialog(),
                "click_through" => self.toggle_click_through(ctx),
                "sel_all" => {
                    self.selected = self.active_board().items.iter().map(|i| i.id.clone()).collect();
                }
                "undo" => {
                    if self.flow.toast_undo.take().is_some() {
                        self.toast = None;
                    }
                    self.undo();
                }
                "redo" => self.redo(),
                "copy" => self.copy_selected(),
                "cut" => self.cut_selected(),
                "dup" => self.duplicate_selected(),
                "paste" => {
                    let c = self.viewport_center_world();
                    self.paste_clipboard(c);
                }
                "paste_place" => self.paste_in_place(),
                "del" => {
                    self.delete_with_undo();
                }
                "ws_ref" => self.open_view(Workspace::Reference),
                "ws_mood" => self.open_view(Workspace::Moodboard),
                "ws_white" => self.open_view(Workspace::Whiteboard),
                "insp" => {
                    self.inspector_open = !self.inspector_open || self.panels_hidden;
                    self.panels_hidden = false;
                }
                "panels" => {
                    self.panels_hidden = !self.panels_hidden;
                    self.popup = None;
                    self.topbar_visible = !self.panels_hidden;
                    if self.topbar_visible && !self.state.settings.pin_topbar {
                        self.launch_peek_until = Instant::now() + Duration::from_millis(1600);
                    }
                    self.drop_focus = true;
                    if self.panels_hidden && !std::mem::replace(&mut self.panels_told, true) {
                        self.show_toast("Panels hidden. Press Tab to show them.", false);
                    }
                }
                "full_screen" => self.toggle_full_screen(ctx),
                "fit_all" => self.fit_on_screen(),
                "fit_sel" => self.fit_selection(),
                "rot_cw" => self.rotate_selected(90.0),
                "rot_ccw" => self.rotate_selected(-90.0),
                "zoom_in" => {
                    let c = self.canvas_rect.center();
                    self.zoom_at(c, 1.2);
                }
                "zoom_out" => {
                    let c = self.canvas_rect.center();
                    self.zoom_at(c, 1.0 / 1.2);
                }
                "t_select" => self.use_tool(Tool::Select),
                "t_pan" => self.use_tool(Tool::Pan),
                "t_text" => self.use_tool(Tool::Text),
                "t_zoom" => self.use_tool(Tool::Zoom),
                "t_brush" => self.use_tool(Tool::Brush),
                "t_highlighter" => self.use_tool(if self.tool == Tool::Highlighter { Tool::Brush } else { Tool::Highlighter }),
                "t_eraser" => self.use_tool(Tool::Eraser),
                "t_shape_group" => self.use_tool(self.shape_group_tool),
                "sec_next" => self.jump_section(1),
                "sec_prev" => self.jump_section(-1),
                "t_shape_cycle" => {
                    let now = SHAPES.iter().position(|s| s.0 == self.shape_group_tool).unwrap_or(0);
                    let (tool, id) = SHAPES[(now + 1) % SHAPES.len()];
                    self.use_tool(tool);
                    if self.panels_hidden {
                        self.show_toast(action(id).name, false);
                    }
                }
                "t_rect" => self.use_tool(Tool::Shape),
                "t_ellipse" => self.use_tool(Tool::Ellipse),
                "t_line" => self.use_tool(Tool::Separator),
                "t_arrow" => self.use_tool(Tool::Arrow),
                "t_sticky" => self.use_tool(Tool::Sticky),
                "t_swatch" => self.use_tool(Tool::Swatch),
                "t_section" => self.use_tool(Tool::Section),
                "t_heading" => self.use_tool(Tool::Heading),
                "palette" => {
                    self.index_failed = false;
                    self.modal = Some(Modal::Palette(Default::default()));
                }
                "shortcuts" => self.modal = Some(Modal::Shortcuts),
                "settings" => self.modal = Some(Modal::Settings),
                "window_settings" => self.open_settings("window"),
                "about" => self.open_settings("about"),
                "global_keys" => self.open_settings("keys"),
                "themes" => self.open_settings("appearance"),
                "updates" => self.open_settings("updates"),
                "backup" => self.open_settings("storage"),
                "welcome" => self.open_welcome(),
                "save" => match self.save_now() {
                    Ok(()) => self.show_toast("Saved", false),
                    Err(e) => self.show_toast(overlays::save_trouble(&e), true),
                },
                "quit" => self.quit(ctx),
                "boards" => self.modal = Some(Modal::Boards { renaming: None }),
                "new_board" => self.modal = Some(Modal::CreateBoard { name: String::new(), preset: 0, layout: None }),
                "new_whiteboard" => self.new_whiteboard(),
                "rename_board" => {
                    let b = self.active_board();
                    self.modal = Some(Modal::RenameBoard { board_id: b.id.clone(), name: b.name.clone() });
                }
                "dup_board" => self.duplicate_board(&self.state.active_board_id.clone()),
                "delete_board" => self.ask_delete_board(&self.state.active_board_id.clone()),
                "next_board" => self.step_board(1),
                "prev_board" => self.step_board(-1),
                "import" => {
                    let c = self.viewport_center_world();
                    self.open_file_picker(c);
                }
                "add_image_url" | "add_link" => {
                    let anchor = self.viewport_center_world();
                    let is_image = act == "add_image_url";
                    self.modal = Some(Modal::AddUrl { is_image, url: String::new(), title: String::new(), note: String::new(), anchor, wrong: None });
                }
                "group" => self.group_selected(),
                "ungroup" => self.ungroup_selected(),
                "lock" => self.toggle_lock_selected(),
                "unlock_all" => self.unlock_all(),
                "front" | "back" | "forward" | "backward" => self.reorder_selected(act),
                "view_image" => {
                    if let [id] = self.selected.as_slice() {
                        self.open_focus_view(&id.clone());
                    }
                }
                "cutout" => {
                    if let Some(item) = self.active_board().items.iter().find(|i| self.selected.contains(&i.id)).cloned() {
                        self.remove_bg(&item)
                    }
                }
                "palette_of" => {
                    let id = self.selected.first().cloned();
                    let asset = self.active_board().items.iter().find(|i| Some(&i.id) == id.as_ref()).and_then(|i| i.asset_id.clone());
                    if let Some(a) = asset {
                        self.request_extract_palette(&a);
                    }
                }
                "arr_pack" => self.arrange_items(crate::arrange::Layout::Pack),
                "arr_grid" => self.arrange_items(crate::arrange::Layout::Grid),
                "arr_rows" => self.arrange_items(crate::arrange::Layout::Rows),
                "arr_cols" => self.arrange_items(crate::arrange::Layout::Columns),
                "al_left" => self.align_selected("left"),
                "al_center" => self.align_selected("centerH"),
                "al_right" => self.align_selected("right"),
                "al_top" => self.align_selected("top"),
                "al_middle" => self.align_selected("centerV"),
                "al_bottom" => self.align_selected("bottom"),
                "dist_h" => self.distribute_selected(true),
                "dist_v" => self.distribute_selected(false),
                "zoom_100" => self.reset_zoom(),
                "fps" => {
                    let s = &mut self.state.settings;
                    s.show_fps = !s.show_fps;
                    self.schedule_save();
                }
                "pin_topbar" => {
                    let s = &mut self.state.settings;
                    s.pin_topbar = !s.pin_topbar;
                    let on = s.pin_topbar;
                    self.topbar_visible |= on;
                    self.schedule_save();
                    self.show_toast(if on { "Top bar stays visible" } else { "Top bar hides. Move to the top edge to see it." }, false);
                }
                _ => debug_assert!(false, "no such action: {act}"),
            }
        }
    }

    fn ctrl_v_pressed(&mut self, ctx: &egui::Context) -> bool {
        let now = Instant::now();
        let mut hit = false;
        ctx.input(|i| {
            if i.modifiers.command {
                self.ctrl_seen = Some(now);
            }
            for e in &i.events {
                match e {
                    egui::Event::Paste(_) => {
                        hit = true;
                        self.v_down = true;
                    }
                    egui::Event::Key { key: Key::V, pressed: true, .. } => self.v_down = true,
                    egui::Event::Key { key: Key::V, pressed: false, .. } => {
                        let ctrl = self.ctrl_seen.is_some_and(|t| now - t < Duration::from_millis(700));
                        hit |= !self.v_down && ctrl;
                        self.v_down = false;
                    }
                    _ => {}
                }
            }
        });
        hit
    }

    fn handle_os_drops(&mut self, ctx: &egui::Context) {
        let (dropped, pointer) =
            ctx.input(|i| (i.raw.dropped_files.clone(), i.pointer.hover_pos().or_else(|| i.pointer.interact_pos())));
        if dropped.is_empty() {
            return;
        }
        let anchor = pointer
            .map(|p| {
                let w = self.screen_to_world(p);
                (w.x, w.y)
            })
            .unwrap_or_else(|| self.viewport_center_world());
        let mut paths = Vec::new();
        for f in dropped {
            if let Some(p) = f.path {
                paths.push(p);
            } else if f.mime == ADDRESS {
                let urls = f.name.lines().filter_map(web_address).collect();
                self.start_import_urls(urls, f.bytes.map(|b| b.to_vec()), String::new(), anchor);
            } else if let Some(bytes) = f.bytes {
                self.start_import_bytes(f.name, bytes.to_vec(), anchor);
            }
        }
        let (boards, paths): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| refb::is_refb(p));
        self.open_board_files(boards);
        self.start_import_paths(paths, anchor);
    }

    fn draw_window_resize_edges(&self, ctx: &egui::Context) -> bool {
        if self.maximized || self.full_screen || cfg!(target_os = "macos") {
            return false;
        }
        let sr = ctx.screen_rect();
        let m = 5.0;
        let cm = 10.0;
        let ptr = ctx.input(|i| i.pointer.hover_pos());
        let Some(p) = ptr else { return false };
        if self.interaction.is_some() || self.modal.is_some() || self.lightbox.is_some() {
            return false;
        }
        let on_l = p.x <= sr.left() + m;
        let on_r = p.x >= sr.right() - m;
        let on_t = p.y <= sr.top() + m;
        let on_b = p.y >= sr.bottom() - m;
        let near_l = p.x <= sr.left() + cm;
        let near_r = p.x >= sr.right() - cm;
        let near_t = p.y <= sr.top() + cm;
        let near_b = p.y >= sr.bottom() - cm;

        let dir = if (on_l || on_t) && near_l && near_t {
            Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe))
        } else if (on_r || on_t) && near_r && near_t {
            Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw))
        } else if (on_r || on_b) && near_r && near_b {
            Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe))
        } else if (on_l || on_b) && near_l && near_b {
            Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw))
        } else if on_l {
            Some((ResizeDirection::West, CursorIcon::ResizeHorizontal))
        } else if on_r {
            Some((ResizeDirection::East, CursorIcon::ResizeHorizontal))
        } else if on_t {
            Some((ResizeDirection::North, CursorIcon::ResizeVertical))
        } else if on_b {
            Some((ResizeDirection::South, CursorIcon::ResizeVertical))
        } else {
            None
        };

        if let Some((rd, cur)) = dir {
            ctx.set_cursor_icon(cur);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(rd));
                return true;
            }
        }
        false
    }

    fn update_fps_counter(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = (now - self.last_frame_instant).as_secs_f32();
        self.last_frame_instant = now;
        if !self.state.settings.show_fps {
            self.frame_times.clear();
            self.fps_display = 0.0;
            return;
        }
        if dt > 0.0 && dt < 1.5 && (dt < 0.1 || ctx.requested_repaint_last_pass()) {
            self.fps_active = now;
            self.frame_times.push_back(dt);
            if self.frame_times.len() > 24 {
                self.frame_times.pop_front();
            }
        }
        if now.duration_since(self.fps_last_report) >= Duration::from_millis(180)
            && self.frame_times.len() >= 2
        {
            let avg: f32 = self.frame_times.iter().sum::<f32>() / self.frame_times.len() as f32;
            if avg > 0.0 {
                self.fps_display = 1.0 / avg;
            }
            self.fps_last_report = now;
        }
    }
}

impl eframe::App for RefboardApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.hwnd == 0 {
            self.hwnd = win32::extract_hwnd(frame);
            win32::set_window_icons(self.hwnd);
            if self.hwnd != 0 && self.state.settings.canvas_opacity < 0.999 {
                win32::set_window_opacity(self.hwnd, self.state.settings.canvas_opacity);
            }
            #[cfg(windows)]
            if self.hwnd != 0 {
                let wake = ctx.clone();
                self.drops = Some(crate::drops::Drops::listen(self.hwnd, move || wake.request_repaint()));
            }
        }

        #[cfg(target_os = "macos")]
        self.open_board_files(crate::mac::take_opened());

        if self.tray.is_none() && self.hwnd != 0 {
            let wake = ctx.clone();
            self.tray = Tray::start(self.hwnd, &storage::data_root(), self.state.settings.close_to_tray, move || wake.request_repaint());
        }
        self.sync_global_keys();
        self.tick_tray(ctx);
        if self.in_tray {
            self.process_worker_messages(ctx);
            self.flush_save_if_due(ctx);
            if let Some(t) = self.tray.as_ref().filter(|_| self.quitting) {
                t.poke();
            }
            ctx.request_repaint_after(Duration::from_secs(86_400));
            return;
        }

        self.start_flow();
        self.ui(ctx);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.max_texture_side = Some(raw.max_texture_side.unwrap_or(4096).min(4096));
        #[cfg(windows)]
        if let Some(d) = &self.drops {
            d.feed(raw, _ctx.pixels_per_point());
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.pending_save.is_some() || self.unsaved || self.save_dirty_at.is_some() {
            let _ = storage::save_last(&self.state);
        }
        storage::finish_pictures(Duration::from_secs(20));
        self.tray = None;
        tray::release();
        self.updates.on_exit();
    }
}

impl RefboardApp {
    fn ui(&mut self, ctx: &egui::Context) {
        if let Some(m) = ctx.input(|i| i.viewport().maximized) {
            self.maximized = m;
        }
        if let Some(f) = ctx.input(|i| i.viewport().fullscreen) {
            self.full_screen = f;
        }

        self.tick_motion(ctx);
        self.tick_theme(ctx);
        theme::set_over_light_board(is_light_bg(&self.active_board().background));
        let title = format!("{} - Refboard", self.active_board().name);
        if title != self.window_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
        self.tick_click_through(ctx);
        self.tick_updates(ctx);
        self.process_worker_messages(ctx);
        self.handle_os_drops(ctx);
        self.handle_shortcuts(ctx);
        self.step_camera_animation(ctx);
        self.update_fps_counter(ctx);
        self.update_topbar_visibility(ctx);

        let size = ctx.screen_rect().size();
        if let Some(was) = self.was_size.take_if(|was| *was != size) {
            let d = (size - was) * 0.5;
            for v in [Some(&mut self.vp), self.vp_target.as_mut()].into_iter().flatten() {
                (v.x, v.y) = (v.x + d.x, v.y + d.y);
            }
        }
        let pace = |on: bool| motion::secs(if on { T_STATE } else { 0.13 });
        let topbar_anim = ctx.animate_bool_with_time_and_easing(
            Id::new("topbar_anim"),
            self.topbar_visible,
            pace(self.topbar_visible),
            egui::emath::easing::cubic_out,
        );
        let rail_anim = ctx.animate_bool_with_time_and_easing(
            Id::new("rail_anim"),
            self.has_tools() && !self.panels_hidden,
            pace(!self.panels_hidden),
            egui::emath::easing::cubic_out,
        );
        let insp_anim = ctx.animate_bool_with_time_and_easing(
            Id::new("insp_anim"),
            self.inspector_open && !self.panels_hidden,
            pace(!self.panels_hidden),
            egui::emath::easing::cubic_out,
        );
        let top_pad = TOPBAR_H * topbar_anim;

        let _ = self.draw_window_resize_edges(ctx);
        self.tick_picture(ctx);
        self.draw_canvas(ctx, top_pad, rail_anim, insp_anim);
        self.draw_tool_rail(ctx, top_pad, rail_anim);
        self.draw_inspector(ctx, top_pad, insp_anim);
        self.draw_context_bar(ctx, top_pad);
        self.draw_crop_bar(ctx, top_pad);
        self.draw_status_badges(ctx, top_pad);
        self.draw_bottom_huds(ctx);
        self.draw_import_progress(ctx);
        self.draw_update_card(ctx);
        let native_buttons = cfg!(target_os = "macos");
        self.draw_topbar(ctx, topbar_anim, native_buttons);
        self.draw_popups(ctx);
        self.draw_picker(ctx);
        self.draw_modals(ctx);
        self.drop_previews();
        self.draw_lightbox(ctx, native_buttons);
        self.draw_eyedropper(ctx);
        self.end_radius_step(ctx);
        self.draw_drop_target(ctx);

        self.draw_toast(ctx);
        self.draw_launch(ctx);
        if std::mem::take(&mut self.drop_focus) {
            ctx.memory_mut(|m| m.focused().map(|f| m.surrender_focus(f)));
        }
        self.tick_memory(ctx);
        self.flush_save_if_due(ctx);

        if !self.maximized && !self.full_screen {
            let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("win_border")));
            p.rect_stroke(
                ctx.screen_rect(),
                self.window_radius(),
                Stroke::new(1.0_f32, th().ink(EDGE)),
                StrokeKind::Inside,
            );
        }
    }
}

fn web_address(s: &str) -> Option<String> {
    let s = s.trim();
    let scheme = s.split_once("://")?.0.to_ascii_lowercase();
    matches!(scheme.as_str(), "http" | "https").then(|| s.to_string())
}

fn rotated_rect_corners(r: Rect, rad: f32) -> [Pos2; 4] {
    let c = r.center();
    let (s, cs) = rad.sin_cos();
    let rot = |pt: Pos2| {
        let dx = pt.x - c.x;
        let dy = pt.y - c.y;
        pos2(c.x + dx * cs - dy * s, c.y + dx * s + dy * cs)
    };
    [
        rot(r.left_top()),
        rot(r.right_top()),
        rot(r.right_bottom()),
        rot(r.left_bottom()),
    ]
}

fn world_to_local(r: Rect, rot_deg: f32, p: Pos2) -> Vec2 {
    let c = r.center();
    let (s, cs) = rot_deg.to_radians().sin_cos();
    let dx = p.x - c.x;
    let dy = p.y - c.y;
    vec2(dx * cs + dy * s, -dx * s + dy * cs)
}

fn hit_test_top_idx<'a>(items: &'a [BoardItem], sorted_idx: &[usize], world_pt: Pos2, reach: f32) -> Option<&'a BoardItem> {
    for &idx in sorted_idx.iter().rev() {
        let it = &items[idx];
        if ink::is_stroke(it) {
            if ink::touches(it, world_pt, reach) {
                return Some(it);
            }
            continue;
        }
        let r = Rect::from_min_size(pos2(it.x, it.y), vec2(it.w, it.h));
        let local = world_to_local(r, it.rotation, world_pt);
        if local.x.abs() <= it.w * 0.5 && local.y.abs() <= it.h * 0.5 {
            return Some(it);
        }
    }
    None
}

fn hit_resize_handle(r: Rect, rot_deg: f32, screen_pt: Pos2, is_line: bool) -> Option<Handle> {
    let l = world_to_local(r, rot_deg, screen_pt);
    let hw = r.width() * 0.5;
    let hh = r.height() * 0.5;
    let cr = 9.0;
    for (pt, h) in [
        (vec2(-hw, -hh), Handle::Nw),
        (vec2(hw, -hh), Handle::Ne),
        (vec2(hw, hh), Handle::Se),
        (vec2(-hw, hh), Handle::Sw),
    ] {
        if (l - pt).length() <= cr {
            return Some(h);
        }
    }
    if is_line {
        return None;
    }
    for (pt, h) in [
        (vec2(0.0, -hh), Handle::N),
        (vec2(0.0, hh), Handle::S),
        (vec2(hw, 0.0), Handle::E),
        (vec2(-hw, 0.0), Handle::W),
    ] {
        if (l - pt).length() <= 8.0 {
            return Some(h);
        }
    }
    let edge = 5.5;
    if l.x.abs() <= hw - 8.0 {
        if (l.y + hh).abs() <= edge {
            return Some(Handle::N);
        }
        if (l.y - hh).abs() <= edge {
            return Some(Handle::S);
        }
    }
    if l.y.abs() <= hh - 8.0 {
        if (l.x - hw).abs() <= edge {
            return Some(Handle::E);
        }
        if (l.x + hw).abs() <= edge {
            return Some(Handle::W);
        }
    }
    None
}

fn hit_rotate_zone(r: Rect, rot_deg: f32, screen_pt: Pos2) -> Option<f32> {
    let l = world_to_local(r, rot_deg, screen_pt);
    let hw = r.width() * 0.5;
    let hh = r.height() * 0.5;
    let outer = 26.0;
    let inner = 4.0;
    if l.x.abs() > hw + outer || l.y.abs() > hh + outer {
        return None;
    }
    if l.x.abs() <= hw + inner && l.y.abs() <= hh + inner {
        return None;
    }
    let left = l.x < -hw;
    let right = l.x > hw;
    let top = l.y < -hh;
    let bottom = l.y > hh;
    Some(match (left, right, top, bottom) {
        (true, false, true, false) => 315.0,
        (false, true, true, false) => 45.0,
        (false, true, false, true) => 135.0,
        (true, false, false, true) => 225.0,
        (false, false, true, false) => 0.0,
        (false, true, false, false) => 90.0,
        (false, false, false, true) => 180.0,
        (true, false, false, false) => 270.0,
        _ => 0.0,
    })
}

const SHAPES: [(Tool, &str); 4] =
    [(Tool::Shape, "t_rect"), (Tool::Ellipse, "t_ellipse"), (Tool::Separator, "t_line"), (Tool::Arrow, "t_arrow")];

fn constrain_line(start: Pos2, end: Pos2, shift: bool, zoom: f32) -> Pos2 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    if shift {
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1.0 {
            return end;
        }
        let step = std::f32::consts::FRAC_PI_4;
        let ang = (dy.atan2(dx) / step).round() * step;
        return pos2(start.x + ang.cos() * len, start.y + ang.sin() * len);
    }
    let snap = 5.0 / zoom;
    if dy.abs() < snap && dx.abs() > snap * 2.0 {
        return pos2(end.x, start.y);
    }
    if dx.abs() < snap && dy.abs() > snap * 2.0 {
        return pos2(start.x, end.y);
    }
    end
}

fn compute_snap(drag: Rect, others: &[Rect], threshold: f32) -> (f32, f32, Vec<(bool, f32)>) {
    let (mut dx, mut dy) = (0.0, 0.0);
    let (mut best_x, mut best_y) = (threshold + 0.01, threshold + 0.01);
    let (mut lx, mut ly) = (None, None);
    let my_x = [drag.left(), drag.center().x, drag.right()];
    let my_y = [drag.top(), drag.center().y, drag.bottom()];

    for o in others {
        let o_x = [o.left(), o.center().x, o.right()];
        let o_y = [o.top(), o.center().y, o.bottom()];
        for a in 0..3 {
            for b in 0..3 {
                let d_x = o_x[b] - my_x[a];
                if d_x.abs() < best_x {
                    best_x = d_x.abs();
                    dx = d_x;
                    lx = Some(o_x[b]);
                }
                let d_y = o_y[b] - my_y[a];
                if d_y.abs() < best_y {
                    best_y = d_y.abs();
                    dy = d_y;
                    ly = Some(o_y[b]);
                }
            }
        }
    }
    let mut g = Vec::new();
    if let Some(x) = lx {
        g.push((true, x));
    }
    if let Some(y) = ly {
        g.push((false, y));
    }
    (dx, dy, g)
}

fn paint_arrow(p: &Painter, a: Pos2, b: Pos2, col: Color32, width: f32) {
    let d = b - a;
    let ang = d.y.atan2(d.x);
    let head = 11.0;
    let spread = std::f32::consts::PI / 6.5;
    let tip_back = b - vec2(ang.cos(), ang.sin()) * (head * 0.65);
    let p1 = b - vec2((ang - spread).cos(), (ang - spread).sin()) * head;
    let p2 = b - vec2((ang + spread).cos(), (ang + spread).sin()) * head;
    p.line_segment([a, tip_back], Stroke::new(width, col));
    p.add(egui::Shape::convex_polygon(vec![b, p1, p2], col, Stroke::NONE));
}

fn item_anchor_world(item: &BoardItem, side: u8) -> (Pos2, Vec2) {
    match side {
        0 => (pos2(item.x + item.w * 0.5, item.y), vec2(0.0, -1.0)),
        1 => (pos2(item.x + item.w, item.y + item.h * 0.5), vec2(1.0, 0.0)),
        2 => (pos2(item.x + item.w * 0.5, item.y + item.h), vec2(0.0, 1.0)),
        _ => (pos2(item.x, item.y + item.h * 0.5), vec2(-1.0, 0.0)),
    }
}

fn nearest_connector_anchor(
    items: &[BoardItem],
    world_pt: Pos2,
    max_dist: f32,
    exclude_id: Option<&str>,
) -> Option<(String, u8, Pos2)> {
    let mut best: Option<(f32, String, u8, Pos2)> = None;
    for it in items {
        if matches!(it.r#type.as_str(), "arrow" | "separator" | "stroke") || exclude_id == Some(it.id.as_str()) {
            continue;
        }
        for side in 0..4u8 {
            let (ap, _) = item_anchor_world(it, side);
            let d = (ap - world_pt).length();
            if d <= max_dist && best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, it.id.clone(), side, ap));
            }
        }
    }
    best.map(|(_, id, side, pt)| (id, side, pt))
}

fn section_collapse_rect(screen_rect: Rect) -> Rect {
    Rect::from_min_size(pos2(screen_rect.left() + 4.0, screen_rect.top() - 22.0), vec2(16.0, 16.0))
}

fn arrow_endpoints_world(items: &[BoardItem], item: &BoardItem) -> (Pos2, Option<u8>, Pos2, Option<u8>) {
    let (wa, sa) = if let (Some(ref sid), Some(side)) = (&item.start_item_id, item.start_side) {
        if let Some(target) = items.iter().find(|x| &x.id == sid) {
            let (pt, _) = item_anchor_world(target, side);
            (pt, Some(side))
        } else {
            (pos2(item.x + item.x1.unwrap_or(0.06) * item.w, item.y + item.y1.unwrap_or(0.88) * item.h), None)
        }
    } else {
        (pos2(item.x + item.x1.unwrap_or(0.06) * item.w, item.y + item.y1.unwrap_or(0.88) * item.h), None)
    };
    let (wb, sb) = if let (Some(ref eid), Some(side)) = (&item.end_item_id, item.end_side) {
        if let Some(target) = items.iter().find(|x| &x.id == eid) {
            let (pt, _) = item_anchor_world(target, side);
            (pt, Some(side))
        } else {
            (pos2(item.x + item.x2.unwrap_or(0.92) * item.w, item.y + item.y2.unwrap_or(0.10) * item.h), None)
        }
    } else {
        (pos2(item.x + item.x2.unwrap_or(0.92) * item.w, item.y + item.y2.unwrap_or(0.10) * item.h), None)
    };
    (wa, sa, wb, sb)
}

fn paint_curved_arrow(
    p: &Painter,
    a: Pos2,
    sa: Option<u8>,
    b: Pos2,
    sb: Option<u8>,
    col: Color32,
    width: f32,
) -> Pos2 {
    let normal = |side: Option<u8>| match side {
        Some(0) => vec2(0.0, -1.0),
        Some(1) => vec2(1.0, 0.0),
        Some(2) => vec2(0.0, 1.0),
        Some(_) => vec2(-1.0, 0.0),
        None => Vec2::ZERO,
    };
    let dist = (b - a).length().max(40.0);
    let ctrl = (dist * 0.42).clamp(32.0, 160.0);
    let na = normal(sa);
    let nb = normal(sb);
    let c1 = a + if na == Vec2::ZERO { (b - a) * 0.35 } else { na * ctrl };
    let c2 = b + if nb == Vec2::ZERO { (a - b) * 0.35 } else { nb * ctrl };
    let steps = 28;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let pt = pos2(
            mt * mt * mt * a.x + 3.0 * mt * mt * t * c1.x + 3.0 * mt * t * t * c2.x + t * t * t * b.x,
            mt * mt * mt * a.y + 3.0 * mt * mt * t * c1.y + 3.0 * mt * t * t * c2.y + t * t * t * b.y,
        );
        pts.push(pt);
    }
    let st = Stroke::new(width, col);
    for i in 0..pts.len().saturating_sub(2) {
        p.line_segment([pts[i], pts[i + 1]], st);
    }
    paint_arrow(p, pts[pts.len() - 2], b, col, width);
    pts[steps / 2]
}

fn paint_elbow_arrow(
    p: &Painter,
    a: Pos2,
    sa: Option<u8>,
    b: Pos2,
    sb: Option<u8>,
    col: Color32,
    width: f32,
) -> Pos2 {
    let stub = 22.0_f32;
    let normal = |side: Option<u8>| match side {
        Some(0) => vec2(0.0, -1.0),
        Some(1) => vec2(1.0, 0.0),
        Some(2) => vec2(0.0, 1.0),
        Some(_) => vec2(-1.0, 0.0),
        None => Vec2::ZERO,
    };
    let na = normal(sa);
    let nb = normal(sb);
    let a1 = a + na * stub;
    let b1 = b + nb * stub;
    let pts = if (na.x != 0.0 && nb.x != 0.0) || (na.y == 0.0 && nb.y == 0.0) {
        let mx = (a1.x + b1.x) * 0.5;
        vec![a, a1, pos2(mx, a1.y), pos2(mx, b1.y), b1, b]
    } else if na.y != 0.0 && nb.y != 0.0 {
        let my = (a1.y + b1.y) * 0.5;
        vec![a, a1, pos2(a1.x, my), pos2(b1.x, my), b1, b]
    } else if na.x != 0.0 {
        vec![a, a1, pos2(b1.x, a1.y), b1, b]
    } else {
        vec![a, a1, pos2(a1.x, b1.y), b1, b]
    };
    let st = Stroke::new(width, col);
    for w in pts.windows(2) {
        if w[0] != w[1] {
            if w[1] == b {
                paint_arrow(p, w[0], b, col, width);
            } else {
                p.line_segment([w[0], w[1]], st);
            }
        }
    }
    let mid_i = pts.len() / 2;
    pts[mid_i.saturating_sub(1)].lerp(pts[mid_i], 0.5)
}

fn image_swatch_rects(rect: Rect, count: usize, radius: f32) -> Option<(Rect, Vec<Rect>)> {
    let n = count.max(1);
    let chip = 14.0_f32;
    let gap = 3.0_f32;
    let pad = 4.0_f32;
    let total_w = n as f32 * chip + (n.saturating_sub(1)) as f32 * gap + pad * 2.0;
    let total_h = chip + pad * 2.0;
    let pill = Rect::from_min_size(
        rect.max - vec2(total_w, total_h) - Vec2::splat(6.0_f32.max(rounding::corner_inset(radius) + 2.0)),
        vec2(total_w, total_h),
    );
    if radius > 0.0 && !rect.shrink(rounding::corner_inset(radius)).contains_rect(pill) {
        return None;
    }
    let mut chips = Vec::with_capacity(n);
    for i in 0..n {
        let x = pill.left() + pad + i as f32 * (chip + gap);
        chips.push(Rect::from_min_size(pos2(x, pill.top() + pad), vec2(chip, chip)));
    }
    Some((pill, chips))
}

fn extract_domain(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or(raw)
        .to_string()
}
