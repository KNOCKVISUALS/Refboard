use crate::icons::{self, Icon};
use crate::model::{
    bg_color, color_to_hex, is_light_bg, normalize_angle, normalize_hex, now_ms, parse_hex, uid,
    AppState, Asset, Board, BoardItem, SavedPalette, Tool, UndoSnapshot, Viewport, Workspace,
    BOARD_PRESETS, MAX_HISTORY, PS_BACKGROUNDS, STICKY_TONES,
};
use crate::storage::{self, BgWorker, WorkerCmd, WorkerMsg};
use crate::win32;
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Key, LayerId,
    Order, Painter, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2, ViewportCommand, WindowLevel,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MIN_ZOOM: f32 = 0.08;
const MAX_ZOOM: f32 = 5.0;
const TOPBAR_H: f32 = 34.0;
const RAIL_W: f32 = 42.0;
const INSPECTOR_W: f32 = 244.0;
const ACCENT: Color32 = Color32::from_rgb(0x2B, 0x89, 0xB0);
const ACCENT_BRIGHT: Color32 = Color32::from_rgb(0x42, 0xA6, 0xCE);
const CHROME_BG: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
const ELEVATED_BG: Color32 = Color32::from_rgb(0x28, 0x28, 0x28);
const TEXT_PRI: Color32 = Color32::from_rgb(0xE8, 0xE8, 0xEC);
const TEXT_SEC: Color32 = Color32::from_rgb(0x94, 0x94, 0x9E);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x64, 0x64, 0x6E);
const DANGER: Color32 = Color32::from_rgb(0xDF, 0x5A, 0x5A);
const WARNING: Color32 = Color32::from_rgb(0xD8, 0xA0, 0x4A);
const SUCCESS: Color32 = Color32::from_rgb(0x45, 0xB2, 0x7C);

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
        orig: (f32, f32, f32, f32, f32), // x, y, w, h, rot
        aspect: f32,
        keep_aspect: bool,
    },
    Rotate {
        item_id: String,
        side_base_angle: f32,
        center_screen: Pos2,
        start_angle: f32,
        orig_rot: f32,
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
}

enum Modal {
    CreateBoard { name: String, preset: usize },
    RenameBoard { board_id: String, name: String },
    DeleteBoardConfirm { board_id: String, name: String },
    AddUrl { is_image: bool, url: String, title: String, note: String, anchor: (f32, f32) },
    Settings,
}

enum Popup {
    BoardMenu,
    AddMenu,
    ContextMenu { pos: Pos2, item_id: Option<String>, world_pt: Pos2 },
}

struct Lightbox {
    item_id: String,
    compare: bool,
}

pub struct RefboardApp {
    state: AppState,
    worker: BgWorker,
    hwnd: isize,
    textures: HashMap<String, TextureHandle>,
    loading_thumbs: HashSet<String>,
    failed_thumbs: HashSet<String>,
    full_textures: HashMap<String, TextureHandle>,
    loading_full: HashSet<String>,

    // Navigation & UI
    workspace: Workspace,
    tool: Tool,
    selected: Vec<String>,
    editing_id: Option<String>,
    editing_buf: String,
    inspector_open: bool,
    always_on_top: bool,
    maximized: bool,

    // Viewport (synced with active board)
    vp: Viewport,
    vp_target: Option<Viewport>,
    vp_target_speed: f32,
    vp_initialized: bool,
    canvas_rect: Rect,
    context_bar_rect: Rect,
    context_bar_pos: Option<Pos2>,
    zoom_hud_rect: Rect,
    fps_hud_rect: Rect,
    import_card_rect: Rect,

    // Interactions
    interaction: Option<Interaction>,
    snap_guides: Vec<(bool, f32)>, // (is_vertical, world_pos)
    hovered_id: Option<String>,

    // Auto-hiding topbar
    topbar_visible: bool,
    topbar_last_active: Instant,
    topbar_dragging_opacity: bool,
    launch_peek_until: Instant,

    // History & persistence
    undo_stack: Vec<UndoSnapshot>,
    redo_stack: Vec<UndoSnapshot>,
    save_dirty_at: Option<Instant>,

    // Import progress card
    import_batch_id: u64,
    import_total: usize,
    import_done: usize,
    import_active: bool,
    import_hide_at: Option<Instant>,
    import_cancel: Arc<AtomicBool>,

    // Popups, modals, lightbox, toast
    popup: Option<Popup>,
    popup_opened_at: Instant,
    modal: Option<Modal>,
    lightbox: Option<Lightbox>,
    toast: Option<(String, bool, Instant, Instant)>,

    // FPS monitor (auto-hides on idle, pinned on click)
    frame_times: VecDeque<f32>,
    last_frame_instant: Instant,
    fps_pinned: bool,
    fps_active_until: Instant,
    fps_display: f32,
    fps_last_report: Instant,

    // Inspector scratch inputs
    tag_input: String,
    swatch_hex_buf: String,
    swatch_hex_id: String,
}

impl RefboardApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = CHROME_BG;
        visuals.window_fill = ELEVATED_BG;
        visuals.extreme_bg_color = Color32::from_rgb(0x18, 0x18, 0x18);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(0x22, 0x22, 0x22);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(18));
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2C, 0x2C, 0x2C);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(16));
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x38, 0x38, 0x38);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(30));
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0x42, 0x42, 0x42);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);
        visuals.selection.bg_fill = ACCENT.gamma_multiply(0.32);
        visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        visuals.window_corner_radius = CornerRadius::same(7);
        visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(26));
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(120),
        };
        cc.egui_ctx.set_visuals(visuals);

        let (state, recovered) = storage::load_state();
        let vp = state
            .boards
            .iter()
            .find(|b| b.id == state.active_board_id)
            .map(|b| b.viewport.clone())
            .unwrap_or_default();

        let worker = BgWorker::spawn(cc.egui_ctx.clone());
        let now = Instant::now();
        let mut app = Self {
            state,
            worker,
            hwnd: 0,
            textures: HashMap::new(),
            loading_thumbs: HashSet::new(),
            failed_thumbs: HashSet::new(),
            full_textures: HashMap::new(),
            loading_full: HashSet::new(),
            workspace: Workspace::Reference,
            tool: Tool::Select,
            selected: Vec::new(),
            editing_id: None,
            editing_buf: String::new(),
            inspector_open: false,
            always_on_top: false,
            maximized: false,
            vp,
            vp_target: None,
            vp_target_speed: 20.0,
            vp_initialized: false,
            canvas_rect: Rect::from_min_size(Pos2::ZERO, vec2(1080.0, 720.0)),
            context_bar_rect: Rect::NOTHING,
            context_bar_pos: None,
            zoom_hud_rect: Rect::NOTHING,
            fps_hud_rect: Rect::NOTHING,
            import_card_rect: Rect::NOTHING,
            interaction: None,
            snap_guides: Vec::new(),
            hovered_id: None,
            topbar_visible: true,
            topbar_last_active: now,
            topbar_dragging_opacity: false,
            launch_peek_until: now + Duration::from_millis(1600),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            save_dirty_at: None,
            import_batch_id: 0,
            import_total: 0,
            import_done: 0,
            import_active: false,
            import_hide_at: None,
            import_cancel: Arc::new(AtomicBool::new(false)),
            popup: None,
            popup_opened_at: now,
            modal: None,
            lightbox: None,
            toast: None,
            frame_times: VecDeque::with_capacity(28),
            last_frame_instant: now,
            fps_pinned: false,
            fps_active_until: now,
            fps_display: 0.0,
            fps_last_report: now,
            tag_input: String::new(),
            swatch_hex_buf: String::new(),
            swatch_hex_id: String::new(),
        };
        if recovered {
            app.show_toast("Recovered board data from backup snapshot.", false);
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
        self.state.assets.iter().find(|a| a.id == id)
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        let now = Instant::now();
        self.toast = Some((msg.into(), is_error, now, now + Duration::from_millis(2900)));
    }

    fn schedule_save(&mut self) {
        if self.state.settings.auto_save {
            self.save_dirty_at = Some(Instant::now() + Duration::from_millis(350));
        }
    }

    fn flush_save_if_due(&mut self, force: bool) {
        if let Some(due) = self.save_dirty_at {
            if force {
                self.save_dirty_at = None;
                // Synchronous flush on exit/close so changes are guaranteed on disk before process terminates
                let _ = storage::save_state(&self.state);
            } else if Instant::now() >= due {
                self.save_dirty_at = None;
                let _ = self.worker.tx.send(WorkerCmd::SaveState(self.state.clone()));
            }
        }
    }

    fn push_undo(&mut self) {
        let b = self.active_board();
        let snap = UndoSnapshot {
            board_id: b.id.clone(),
            items: b.items.clone(),
            background: b.background.clone(),
        };
        self.undo_stack.push(snap);
        if self.undo_stack.len() > MAX_HISTORY {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self) {
        let Some(prev) = self.undo_stack.pop() else {
            return;
        };
        if let Some(pos) = self.state.boards.iter().position(|b| b.id == prev.board_id) {
            let cur = UndoSnapshot {
                board_id: prev.board_id.clone(),
                items: self.state.boards[pos].items.clone(),
                background: self.state.boards[pos].background.clone(),
            };
            self.redo_stack.push(cur);
            self.state.boards[pos].items = prev.items;
            self.state.boards[pos].background = prev.background;
            self.state.boards[pos].updated_at = now_ms();
            self.state.active_board_id = prev.board_id;
            self.selected.clear();
            self.editing_id = None;
            self.schedule_save();
        }
    }

    fn redo(&mut self) {
        let Some(next) = self.redo_stack.pop() else {
            return;
        };
        if let Some(pos) = self.state.boards.iter().position(|b| b.id == next.board_id) {
            let cur = UndoSnapshot {
                board_id: next.board_id.clone(),
                items: self.state.boards[pos].items.clone(),
                background: self.state.boards[pos].background.clone(),
            };
            self.undo_stack.push(cur);
            self.state.boards[pos].items = next.items;
            self.state.boards[pos].background = next.background;
            self.state.boards[pos].updated_at = now_ms();
            self.state.active_board_id = next.board_id;
            self.selected.clear();
            self.editing_id = None;
            self.schedule_save();
        }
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
        let next = (base.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let scale = next / base.zoom;
        let nx = px - (px - base.x) * scale;
        let ny = py - (py - base.y) * scale;
        self.vp_target = Some(Viewport { x: nx, y: ny, zoom: next });
        self.vp_target_speed = 20.0;
        self.poke_fps();
    }

    fn step_camera_animation(&mut self, ctx: &egui::Context) {
        let Some(tgt) = self.vp_target.clone() else { return };
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.05);
        let t = 1.0 - (-self.vp_target_speed * dt).exp();
        self.vp.x += (tgt.x - self.vp.x) * t;
        self.vp.y += (tgt.y - self.vp.y) * t;
        self.vp.zoom += (tgt.zoom - self.vp.zoom) * t;
        let done = (tgt.x - self.vp.x).abs() < 0.25
            && (tgt.y - self.vp.y).abs() < 0.25
            && (tgt.zoom - self.vp.zoom).abs() < 0.0004;
        if done {
            self.vp = tgt.clone();
            self.vp_target = None;
            self.sync_vp_to_board();
            self.schedule_save();
        } else {
            self.sync_vp_to_board();
            self.poke_fps();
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
        self.vp_target = Some(Viewport { x: tx, y: ty, zoom: 1.0 });
        self.vp_target_speed = 11.5;
        self.poke_fps();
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
        let Some(bounds) = Self::bounds_of_items(items) else {
            self.reset_zoom();
            return;
        };
        let pad = 48.0;
        let cw = (self.canvas_rect.width() - pad * 2.0).max(40.0);
        let ch = (self.canvas_rect.height() - pad * 2.0).max(40.0);
        let z = (cw / bounds.width().max(1.0))
            .min(ch / bounds.height().max(1.0))
            .clamp(MIN_ZOOM, 2.2);
        let tx = self.canvas_rect.width() * 0.5 - bounds.center().x * z;
        let ty = self.canvas_rect.height() * 0.5 - bounds.center().y * z;
        self.vp_target = Some(Viewport { x: tx, y: ty, zoom: z });
        self.vp_target_speed = 11.5;
        self.poke_fps();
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

    fn poke_fps(&mut self) {
        self.fps_active_until = Instant::now() + Duration::from_millis(550);
    }

    fn switch_board(&mut self, board_id: String) {
        if self.state.active_board_id == board_id {
            return;
        }
        self.sync_vp_to_board();
        self.state.active_board_id = board_id;
        self.selected.clear();
        self.editing_id = None;
        self.interaction = None;
        self.vp = self.active_board().viewport.clone();
        self.vp_target = None;
        self.vp_initialized = false;
        self.prune_inactive_textures();
        self.schedule_save();
    }

    /// Free GPU textures belonging to inactive boards immediately — zero idle VRAM/RAM bloat!
    fn prune_inactive_textures(&mut self) {
        let keep: HashSet<String> = self
            .active_board()
            .items
            .iter()
            .filter_map(|i| i.asset_id.clone())
            .collect();
        self.textures.retain(|id, _| keep.contains(id));
        self.loading_thumbs.retain(|id| keep.contains(id));
        self.failed_thumbs.retain(|id| keep.contains(id));
        self.full_textures.clear();
        self.loading_full.clear();
    }

    fn process_worker_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.worker.rx.try_recv() {
            match msg {
                WorkerMsg::ThumbLoaded {
                    asset_id,
                    image,
                    thumb_name,
                } => {
                    self.loading_thumbs.remove(&asset_id);
                    let tex = ctx.load_texture(
                        format!("thumb_{asset_id}"),
                        image,
                        TextureOptions::LINEAR,
                    );
                    self.textures.insert(asset_id.clone(), tex);
                    if let Some(tn) = thumb_name {
                        if let Some(a) = self.state.assets.iter_mut().find(|a| a.id == asset_id) {
                            a.thumb_name = Some(tn);
                            self.schedule_save();
                        }
                    }
                }
                WorkerMsg::ThumbFailed { asset_id } => {
                    self.loading_thumbs.remove(&asset_id);
                    self.failed_thumbs.insert(asset_id);
                }
                WorkerMsg::FullImageLoaded { asset_id, image } => {
                    self.loading_full.remove(&asset_id);
                    let tex = ctx.load_texture(
                        format!("full_{asset_id}"),
                        image,
                        TextureOptions::LINEAR,
                    );
                    self.full_textures.clear();
                    self.full_textures.insert(asset_id, tex);
                }
                WorkerMsg::PaletteExtracted {
                    asset_id,
                    item_id,
                    colors,
                } => {
                    let asset_name = if let Some(a) =
                        self.state.assets.iter_mut().find(|a| a.id == asset_id)
                    {
                        a.palette = colors.clone();
                        a.name.clone()
                    } else {
                        "Palette".into()
                    };
                    self.state.palettes.push(SavedPalette {
                        id: uid("pal"),
                        name: format!("{asset_name} Palette"),
                        colors: colors.clone(),
                        source_asset_id: Some(asset_id),
                        created_at: now_ms(),
                    });
                    if let Some(iid) = item_id {
                        let near = self
                            .active_board()
                            .items
                            .iter()
                            .find(|i| i.id == iid)
                            .map(|i| (i.x, i.y + i.h + 14.0, i.w.clamp(240.0, 420.0)));
                        let (px, py, pw) = near.unwrap_or_else(|| {
                            let c = self.viewport_center_world();
                            (c.0 - 160.0, c.1 - 37.0, 320.0)
                        });
                        let mut p_item = BoardItem::new("palette", px.round(), py.round(), pw, 74.0);
                        p_item.name = Some(format!("{asset_name} Palette"));
                        p_item.colors = Some(colors);
                        self.add_item(p_item, true);
                    }
                    self.schedule_save();
                    self.show_toast("Extracted colour palette", false);
                }
                WorkerMsg::ImportProgress { done, total } => {
                    self.import_active = true;
                    self.import_done = done;
                    self.import_total = total;
                    self.import_hide_at = None;
                }
                WorkerMsg::ImportedAsset {
                    asset,
                    image,
                    anchor,
                    index,
                    total,
                    batch_id,
                } => {
                    if batch_id != self.import_batch_id {
                        continue;
                    }
                    let tex = ctx.load_texture(
                        format!("thumb_{}", asset.id),
                        image,
                        TextureOptions::LINEAR,
                    );
                    self.textures.insert(asset.id.clone(), tex);

                    let cols = (total as f32).sqrt().ceil().clamp(1.0, 3.0) as usize;
                    let cell_w = 280.0_f32;
                    let gap = 20.0_f32;
                    let total_w = cols.min(total) as f32 * (cell_w + gap) - gap;
                    let col = index % cols;
                    let row = index / cols;
                    let ratio = (asset.width.max(1) as f32 / asset.height.max(1) as f32).max(0.2);
                    let h = (cell_w / ratio).clamp(80.0, 420.0).round();
                    let x = (anchor.0 - total_w * 0.5 + col as f32 * (cell_w + gap)).round();
                    let y = (anchor.1 - 160.0 + row as f32 * 440.0).round();

                    let mut item = BoardItem::new("image", x, y, cell_w, h);
                    item.asset_id = Some(asset.id.clone());
                    item.fit = Some("contain".into());
                    let id = item.id.clone();

                    self.state.assets.push(asset);
                    if index == 0 {
                        self.push_undo();
                        self.selected.clear();
                    }
                    let next_z = self.next_z();
                    item.z = next_z;
                    self.active_board_mut().items.push(item);
                    self.selected.push(id);
                }
                WorkerMsg::ImportFinished {
                    batch_id,
                    added,
                    skipped,
                    cancelled,
                    last_err,
                } => {
                    if batch_id == self.import_batch_id {
                        self.import_done = self.import_total;
                        self.import_hide_at = Some(Instant::now() + Duration::from_millis(260));
                    }
                    if added > 0 {
                        self.schedule_save();
                        self.fit_all();
                    }
                    if cancelled {
                        self.show_toast(format!("Import cancelled ({added} added)"), false);
                    } else if skipped > 0 && added == 0 {
                        self.show_toast(format!("Import failed: {last_err}"), true);
                    } else if skipped > 0 {
                        self.show_toast(
                            format!("Added {added} image(s), skipped {skipped}"),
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
            + 1
    }

    fn add_item(&mut self, mut item: BoardItem, select: bool) {
        self.push_undo();
        item.z = self.next_z();
        let id = item.id.clone();
        self.active_board_mut().items.push(item);
        if select {
            self.selected = vec![id];
        }
        self.schedule_save();
    }

    fn start_import_paths(&mut self, paths: Vec<PathBuf>, anchor: (f32, f32)) {
        if paths.is_empty() {
            return;
        }
        self.import_batch_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.import_cancel = cancel.clone();
        self.import_active = true;
        self.import_done = 0;
        self.import_total = paths.len();
        self.import_hide_at = None;
        let _ = self.worker.tx.send(WorkerCmd::ImportPaths {
            paths,
            anchor,
            batch_id: self.import_batch_id,
            cancel,
        });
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
        let Ok(mut cb) = arboard::Clipboard::new() else {
            self.show_toast("Clipboard unavailable", true);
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
                    self.import_batch_id += 1;
                    self.import_active = true;
                    self.import_done = 0;
                    self.import_total = 1;
                    self.import_hide_at = None;
                    let _ = self.worker.tx.send(WorkerCmd::ImportBytes {
                        name: "Pasted Reference.png".into(),
                        ext: "png".into(),
                        bytes: buf.into_inner(),
                        anchor,
                        batch_id: self.import_batch_id,
                    });
                    return;
                }
            }
        }
        if let Ok(text) = cb.get_text() {
            let trimmed = text.trim();
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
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
                    self.show_toast("Pasted link reference", false);
                }
            } else if !trimmed.is_empty() {
                let mut item = BoardItem::new("sticky", anchor.0 - 100.0, anchor.1 - 65.0, 200.0, 130.0);
                item.label = Some("Clipboard Note".into());
                item.text = Some(trimmed.chars().take(600).collect());
                item.tone = Some("paper".into());
                item.bg = Some("#E6DEC8".into());
                item.fg = Some("#23201A".into());
                self.add_item(item, true);
                self.show_toast("Pasted text as sticky note", false);
            }
        } else {
            self.show_toast("Clipboard has no image or text", true);
        }
    }

    fn start_import_url(&mut self, url: String, note: String, anchor: (f32, f32)) {
        self.import_batch_id += 1;
        self.import_active = true;
        self.import_done = 0;
        self.import_total = 1;
        self.import_hide_at = None;
        let _ = self.worker.tx.send(WorkerCmd::ImportUrl {
            url,
            note,
            anchor,
            batch_id: self.import_batch_id,
        });
    }

    fn create_tool_item_at(&mut self, tool: Tool, pt: Pos2) {
        let item = match tool {
            Tool::Heading => {
                let mut i = BoardItem::new("heading", pt.x - 120.0, pt.y - 22.0, 280.0, 44.0);
                i.text = Some("Section Heading".into());
                i.font_size = Some(24.0);
                i.color = Some("#ECECEF".into());
                i.align = Some("left".into());
                i
            }
            Tool::Text => {
                let mut i = BoardItem::new("text", pt.x - 120.0, pt.y - 36.0, 260.0, 80.0);
                i.text = Some("Double-click to add notes or direction.".into());
                i.font_size = Some(13.0);
                i.color = Some("#B2B2BE".into());
                i.align = Some("left".into());
                i
            }
            Tool::Sticky => {
                let mut i = BoardItem::new("sticky", pt.x - 100.0, pt.y - 70.0, 200.0, 140.0);
                i.label = Some("Note".into());
                i.text = Some("Key visual takeaway…".into());
                i.tone = Some("paper".into());
                i.bg = Some("#E6DEC8".into());
                i.fg = Some("#23201A".into());
                i
            }
            Tool::Swatch => {
                let mut i = BoardItem::new("swatch", pt.x - 56.0, pt.y - 70.0, 112.0, 140.0);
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
                i
            }
            _ => return,
        };
        let is_text = matches!(tool, Tool::Heading | Tool::Text | Tool::Sticky);
        let id = item.id.clone();
        let init_buf = item.text.clone().unwrap_or_default();
        self.add_item(item, true);
        self.tool = Tool::Select;
        if is_text {
            self.editing_id = Some(id);
            self.editing_buf = init_buf;
        }
    }

    fn create_tool_item_from_drag(&mut self, tool: Tool, start: Pos2, end: Pos2, shift: bool) {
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
                }
                i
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
                let w = (x2 - start.x).abs().round().max(if tool == Tool::Heading { 120.0 } else { 40.0 });
                let h = (y2 - start.y).abs().round().max(if tool == Tool::Heading { 38.0 } else { 32.0 });
                let mut i = match tool {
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
                    Tool::Sticky => {
                        let mut s = BoardItem::new("sticky", x, y, w.max(120.0), h.max(90.0));
                        s.label = Some("Note".into());
                        s.text = Some("Key visual takeaway…".into());
                        s.tone = Some("paper".into());
                        s.bg = Some("#E6DEC8".into());
                        s.fg = Some("#23201A".into());
                        s
                    }
                    Tool::Heading => {
                        let mut s = BoardItem::new("heading", x, y, w.max(140.0), h.max(38.0));
                        s.text = Some("Section Heading".into());
                        s.font_size = Some(24.0);
                        s.color = Some("#ECECEF".into());
                        s.align = Some("left".into());
                        s
                    }
                    Tool::Text => {
                        let mut s = BoardItem::new("text", x, y, w.max(140.0), h.max(48.0));
                        s.text = Some("Double-click to add notes or direction.".into());
                        s.font_size = Some(13.0);
                        s.color = Some("#B2B2BE".into());
                        s.align = Some("left".into());
                        s
                    }
                    Tool::Swatch => {
                        let mut s = BoardItem::new("swatch", x, y, w.max(76.0), h.max(96.0));
                        s.name = Some("Primary Accent".into());
                        s.hex = Some("#3892BA".into());
                        s
                    }
                    _ => return,
                };
                i.z = self.next_z();
                i
            }
        };
        let is_text = matches!(tool, Tool::Heading | Tool::Text | Tool::Sticky);
        let id = item.id.clone();
        let init_buf = item.text.clone().unwrap_or_default();
        self.add_item(item, true);
        self.tool = Tool::Select;
        if is_text {
            self.editing_id = Some(id);
            self.editing_buf = init_buf;
        }
    }

    fn duplicate_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let mut next_z = self.next_z();
        let sel = self.selected.clone();
        let mut added = Vec::new();
        let clones: Vec<BoardItem> = self
            .active_board()
            .items
            .iter()
            .filter(|i| sel.contains(&i.id))
            .cloned()
            .collect();
        for mut c in clones {
            c.id = uid("obj");
            c.x += 24.0;
            c.y += 24.0;
            c.z = next_z;
            next_z += 1;
            added.push(c.id.clone());
            self.active_board_mut().items.push(c);
        }
        self.selected = added;
        self.schedule_save();
    }

    fn delete_selected(&mut self) -> usize {
        if self.selected.is_empty() {
            return 0;
        }
        self.push_undo();
        let sel = self.selected.clone();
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

    fn rotate_selected(&mut self, delta: f32) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let sel = self.selected.clone();
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) && !it.locked {
                it.rotation = normalize_angle(it.rotation + delta);
            }
        }
        self.schedule_save();
    }

    fn reset_rotation_selected(&mut self) {
        self.push_undo();
        let sel = self.selected.clone();
        for it in &mut self.active_board_mut().items {
            if sel.contains(&it.id) && !it.locked {
                it.rotation = 0.0;
            }
        }
        self.schedule_save();
    }

    fn reorder_selected(&mut self, mode: &str) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let sel = self.selected.clone();
        let b = self.active_board_mut();
        let (min_z, max_z) = b
            .items
            .iter()
            .fold((i32::MAX, i32::MIN), |(mn, mx), i| (mn.min(i.z), mx.max(i.z)));
        for it in &mut b.items {
            if sel.contains(&it.id) {
                match mode {
                    "front" => it.z = max_z + 1,
                    "back" => it.z = min_z - 1,
                    "forward" => it.z += 1,
                    "backward" => it.z -= 1,
                    _ => {}
                }
            }
        }
        // Renormalize z cleanly
        let mut idxs: Vec<usize> = (0..b.items.len()).collect();
        idxs.sort_by_key(|&i| b.items[i].z);
        for (rank, i) in idxs.into_iter().enumerate() {
            b.items[i].z = rank as i32;
        }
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
        self.schedule_save();
        self.show_toast("Grouped selected objects", false);
    }

    fn ungroup_selected(&mut self) {
        self.push_undo();
        let sel = self.selected.clone();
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

    fn ensure_thumb_requested(&mut self, asset_id: &str) {
        if self.textures.contains_key(asset_id)
            || self.loading_thumbs.contains(asset_id)
            || self.failed_thumbs.contains(asset_id)
        {
            return;
        }
        if let Some(a) = self.asset_by_id(asset_id) {
            let cmd = WorkerCmd::LoadThumb {
                asset_id: a.id.clone(),
                file_name: a.file_name.clone(),
                thumb_name: a.thumb_name.clone(),
            };
            self.loading_thumbs.insert(asset_id.into());
            let _ = self.worker.tx.send(cmd);
        }
    }

    fn copy_text(&mut self, text: &str, ok_msg: &str) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text.to_string())) {
            Ok(()) => self.show_toast(ok_msg, false),
            Err(_) => self.show_toast("Could not copy to clipboard", true),
        }
    }

    fn request_extract_palette(&mut self, asset_id: &str, item_id: Option<String>) {
        if let Some(a) = self.asset_by_id(asset_id) {
            let _ = self.worker.tx.send(WorkerCmd::ExtractPalette {
                asset_id: a.id.clone(),
                file_name: a.file_name.clone(),
                item_id,
            });
            self.show_toast("Extracting colours…", false);
        }
    }

    fn move_selected_to_board(&mut self, target_id: &str) {
        let sel = self.selected.clone();
        if sel.is_empty() || target_id == self.state.active_board_id {
            return;
        }
        self.push_undo();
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
            tb.items.extend(moved);
            tb.updated_at = now_ms();
            self.selected.clear();
            self.schedule_save();
            self.show_toast(format!("Moved {count} item(s) to {name}"), false);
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
                "Pinned always on top"
            } else {
                "Unpinned"
            },
            false,
        );
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() || self.modal.is_some() || self.lightbox.is_some() {
            return;
        }
        let mut actions = Vec::new();
        ctx.input(|i| {
            let cmd = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            if i.key_pressed(Key::Escape) {
                actions.push("esc");
            }
            if cmd && shift && i.key_pressed(Key::A) {
                actions.push("pin");
            } else if cmd && i.key_pressed(Key::A) {
                actions.push("sel_all");
            }
            if cmd && i.key_pressed(Key::Z) {
                actions.push(if shift { "redo" } else { "undo" });
            }
            if cmd && i.key_pressed(Key::Y) {
                actions.push("redo");
            }
            if cmd && i.key_pressed(Key::D) {
                actions.push("dup");
            }
            if cmd && i.key_pressed(Key::V) {
                actions.push("paste");
            }
            if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                actions.push("del");
            }
            if !cmd && i.key_pressed(Key::Num1) {
                actions.push("ws_ref");
            }
            if !cmd && i.key_pressed(Key::Num2) {
                actions.push("ws_mood");
            }
            if !cmd && i.key_pressed(Key::I) {
                actions.push("insp");
            }
            if !cmd && i.key_pressed(Key::F) {
                actions.push(if shift { "fit_sel" } else { "fit_all" });
            }
            if !cmd && i.key_pressed(Key::R) {
                actions.push(if shift { "rot_ccw" } else { "rot_cw" });
            }
            if !cmd && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)) {
                actions.push("zoom_in");
            }
            if !cmd && i.key_pressed(Key::Minus) {
                actions.push("zoom_out");
            }
            if !cmd && i.key_pressed(Key::V) {
                actions.push("t_select");
            }
            if !cmd && i.key_pressed(Key::H) {
                actions.push("t_pan");
            }
            if !cmd && i.key_pressed(Key::T) && self.workspace == Workspace::Moodboard {
                actions.push("t_heading");
            }
            if !cmd && i.key_pressed(Key::N) && self.workspace == Workspace::Moodboard {
                actions.push("t_sticky");
            }
            if !cmd && i.key_pressed(Key::C) && self.workspace == Workspace::Moodboard {
                actions.push("t_swatch");
            }
            if !cmd && i.key_pressed(Key::S) && self.workspace == Workspace::Moodboard {
                actions.push("t_section");
            }
        });

        for act in actions {
            match act {
                "esc" => {
                    self.popup = None;
                    self.tool = Tool::Select;
                    self.editing_id = None;
                    self.selected.clear();
                }
                "pin" => self.toggle_pin(ctx),
                "sel_all" => {
                    self.selected = self.active_board().items.iter().map(|i| i.id.clone()).collect();
                }
                "undo" => self.undo(),
                "redo" => self.redo(),
                "dup" => self.duplicate_selected(),
                "paste" => {
                    let c = self.viewport_center_world();
                    self.paste_clipboard(c);
                }
                "del" => {
                    let n = self.delete_selected();
                    if n > 0 {
                        self.show_toast(format!("Deleted {n} item(s)"), false);
                    }
                }
                "ws_ref" => {
                    self.workspace = Workspace::Reference;
                    self.tool = Tool::Select;
                }
                "ws_mood" => {
                    self.workspace = Workspace::Moodboard;
                    self.tool = Tool::Select;
                }
                "insp" => self.inspector_open = !self.inspector_open,
                "fit_all" => self.fit_all(),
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
                "t_select" => self.tool = Tool::Select,
                "t_pan" => self.tool = Tool::Pan,
                "t_heading" => self.tool = Tool::Heading,
                "t_sticky" => self.tool = Tool::Sticky,
                "t_swatch" => self.tool = Tool::Swatch,
                "t_section" => self.tool = Tool::Section,
                _ => {}
            }
        }
    }

    fn handle_os_drops(&mut self, ctx: &egui::Context) {
        let mut paths = Vec::new();
        let mut pointer = None;
        ctx.input(|i| {
            pointer = i.pointer.hover_pos().or_else(|| i.pointer.interact_pos());
            for f in &i.raw.dropped_files {
                if let Some(p) = &f.path {
                    paths.push(p.clone());
                }
            }
        });
        if !paths.is_empty() {
            let anchor = pointer
                .map(|p| {
                    let w = self.screen_to_world(p);
                    (w.x, w.y)
                })
                .unwrap_or_else(|| self.viewport_center_world());
            self.start_import_paths(paths, anchor);
        }
    }

    fn draw_window_resize_edges(&self, ctx: &egui::Context) -> bool {
        if self.maximized {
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

    fn update_topbar_visibility(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let ptr = ctx.input(|i| i.pointer.hover_pos());
        let menu_open = matches!(self.popup, Some(Popup::BoardMenu | Popup::AddMenu));
        let in_top_trigger = ptr
            .map(|p| p.y <= 14.0 || (self.topbar_visible && p.y <= TOPBAR_H + 10.0))
            .unwrap_or(false);

        if self.state.settings.pin_topbar
            || in_top_trigger
            || menu_open
            || self.topbar_dragging_opacity
            || now < self.launch_peek_until
        {
            self.topbar_visible = true;
            self.topbar_last_active = now;
        } else if self.topbar_visible && now.duration_since(self.topbar_last_active) > Duration::from_millis(240) {
            self.topbar_visible = false;
        }
        if !self.state.settings.pin_topbar {
            if self.topbar_visible && now < self.launch_peek_until {
                ctx.request_repaint_after(Duration::from_millis(100));
            } else if self.topbar_visible && !in_top_trigger && !menu_open && !self.topbar_dragging_opacity {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }
    }

    fn update_fps_counter(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = (now - self.last_frame_instant).as_secs_f32();
        self.last_frame_instant = now;
        if dt > 0.0 && dt < 1.5 {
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
        if self.fps_pinned {
            ctx.request_repaint();
        }
    }

    fn draw_topbar(&mut self, ctx: &egui::Context, anim: f32) {
        if anim <= 0.01 {
            return;
        }
        let sr = ctx.screen_rect();
        let y_off = -TOPBAR_H * (1.0 - anim);
        let bar_rect = Rect::from_min_size(pos2(sr.left(), sr.top() + y_off), vec2(sr.width(), TOPBAR_H));
        let alpha = (anim * 245.0) as u8;

        egui::Area::new(Id::new("refboard_topbar_area"))
            .order(Order::Foreground)
            .fixed_pos(bar_rect.min)
            .constrain(false)
            .show(ctx, |ui| {
                let (allocated_rect, _) = ui.allocate_exact_size(bar_rect.size(), Sense::hover());
                let bar_rect = allocated_rect;
                let p = ui.painter().clone();

                p.rect_filled(bar_rect, 0.0, Color32::from_rgba_unmultiplied(34, 34, 34, alpha));
                p.line_segment(
                    [bar_rect.left_bottom(), bar_rect.right_bottom()],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (anim * 16.0) as u8)),
                );

        let compact = bar_rect.width() < 380.0;
        let win_w = if compact { 26.0 } else { 34.0 };
        let btn_w = if compact { 24.0 } else { 32.0 };
        let btn_gap = 2.0;
        let div_pad = if compact { 4.0 } else { 7.0 };
        let ico_sz = if compact { 14.0 } else { 15.0 };

        // Right cluster FIRST so the left board selector knows exact remaining width
        let mut rx = bar_rect.right();

        // Close
        rx -= win_w;
        let close_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 5.0), vec2(win_w, TOPBAR_H - 5.0));
        let close_resp = ui.interact(close_r, Id::new("win_close"), Sense::click()).on_hover_text("Close");
        if close_resp.hovered() {
            p.rect_filled(close_r, 0.0, DANGER);
        }
        icons::draw(
            &p,
            Rect::from_center_size(pos2(close_r.center().x, bar_rect.center().y), vec2(ico_sz, ico_sz)),
            Icon::WinClose,
            if close_resp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(205) },
        );
        if close_resp.clicked() {
            self.flush_save_if_due(true);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        // Maximize
        rx -= win_w;
        let max_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 5.0), vec2(win_w, TOPBAR_H - 5.0));
        let max_resp = ui.interact(max_r, Id::new("win_max"), Sense::click()).on_hover_text("Maximize / Restore");
        if max_resp.hovered() {
            p.rect_filled(max_r, 0.0, Color32::from_white_alpha(18));
        }
        icons::draw(
            &p,
            Rect::from_center_size(pos2(max_r.center().x, bar_rect.center().y), vec2(ico_sz, ico_sz)),
            Icon::WinMax,
            if max_resp.hovered() { TEXT_PRI } else { Color32::from_white_alpha(205) },
        );
        if max_resp.clicked() {
            self.maximized = !self.maximized;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
        }

        // Minimize
        rx -= win_w;
        let min_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 5.0), vec2(win_w, TOPBAR_H - 5.0));
        let min_resp = ui.interact(min_r, Id::new("win_min"), Sense::click()).on_hover_text("Minimize");
        if min_resp.hovered() {
            p.rect_filled(min_r, 0.0, Color32::from_white_alpha(18));
        }
        icons::draw(
            &p,
            Rect::from_center_size(pos2(min_r.center().x, bar_rect.center().y), vec2(ico_sz, ico_sz)),
            Icon::WinMin,
            if min_resp.hovered() { TEXT_PRI } else { Color32::from_white_alpha(205) },
        );
        if min_resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }

        // Pin (Always on Top)
        rx -= win_w;
        let pin_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 5.0), vec2(win_w, TOPBAR_H - 5.0));
        let pin_resp = ui.interact(pin_r, Id::new("win_pin"), Sense::click()).on_hover_text("Always on top (Ctrl+Shift+A)");
        if self.always_on_top {
            p.rect_filled(pin_r, 0.0, ACCENT.gamma_multiply(0.22));
        } else if pin_resp.hovered() {
            p.rect_filled(pin_r, 0.0, Color32::from_white_alpha(18));
        }
        icons::draw(
            &p,
            Rect::from_center_size(pos2(pin_r.center().x, bar_rect.center().y), vec2(ico_sz, ico_sz)),
            Icon::Pin,
            if self.always_on_top { ACCENT_BRIGHT } else if pin_resp.hovered() { TEXT_PRI } else { Color32::from_white_alpha(205) },
        );
        if pin_resp.clicked() {
            self.toggle_pin(ctx);
        }

        // Lock Top Bar Visible / Auto-hide toggle
        rx -= win_w;
        let tb_pin_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 5.0), vec2(win_w, TOPBAR_H - 5.0));
        let tb_tip = if self.state.settings.pin_topbar {
            "Top bar pinned visible (click for auto-hide)"
        } else {
            "Keep top bar visible (currently auto-hide)"
        };
        let tb_pin_resp = ui.interact(tb_pin_r, Id::new("win_pin_topbar"), Sense::click()).on_hover_text(tb_tip);
        let tb_ht = ctx.animate_bool_with_time_and_easing(
            tb_pin_resp.id.with("hov"),
            tb_pin_resp.hovered(),
            0.09,
            egui::emath::easing::cubic_out,
        );
        if self.state.settings.pin_topbar {
            p.rect_filled(tb_pin_r, 0.0, ACCENT.gamma_multiply(0.22));
        } else if tb_ht > 0.01 {
            p.rect_filled(tb_pin_r, 0.0, Color32::from_white_alpha((18.0 * tb_ht) as u8));
        }
        icons::draw(
            &p,
            Rect::from_center_size(pos2(tb_pin_r.center().x, bar_rect.center().y), vec2(ico_sz, ico_sz)),
            Icon::PanelTop,
            if self.state.settings.pin_topbar {
                ACCENT_BRIGHT
            } else {
                lerp_color(Color32::from_white_alpha(205), TEXT_PRI, tb_ht)
            },
        );
        if tb_pin_resp.clicked() {
            self.state.settings.pin_topbar = !self.state.settings.pin_topbar;
            if self.state.settings.pin_topbar {
                self.topbar_visible = true;
            }
            self.schedule_save();
            self.show_toast(
                if self.state.settings.pin_topbar {
                    "Top bar pinned visible"
                } else {
                    "Top bar auto-hide on hover"
                },
                false,
            );
        }

        // Divider
        rx -= div_pad;
        p.line_segment(
            [pos2(rx, bar_rect.center().y - 7.5), pos2(rx, bar_rect.center().y + 7.5)],
            Stroke::new(1.0_f32, Color32::from_white_alpha(30)),
        );
        rx -= div_pad;

        // Inspector toggle
        rx -= btn_w;
        let insp_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 3.0), vec2(btn_w, 28.0));
        let insp_resp = ui.interact(insp_r, Id::new("top_insp"), Sense::click()).on_hover_text("Inspector & Settings (I)");
        draw_icon_btn(ctx, &p, insp_resp.id, insp_r, Icon::Sidebar, ico_sz, self.inspector_open, insp_resp.hovered(), false);
        if insp_resp.clicked() {
            self.inspector_open = !self.inspector_open;
        }

        // Add button (+)
        rx -= btn_w + btn_gap;
        let add_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 3.0), vec2(btn_w, 28.0));
        let add_resp = ui.interact(add_r, Id::new("top_add"), Sense::click()).on_hover_text("Add images or moodboard elements");
        let add_open = matches!(self.popup, Some(Popup::AddMenu));
        draw_icon_btn(ctx, &p, add_resp.id, add_r, Icon::Plus, ico_sz, add_open, add_resp.hovered(), true);
        if add_resp.clicked() {
            if add_open {
                self.popup = None;
            } else {
                self.popup_opened_at = Instant::now();
                self.popup = Some(Popup::AddMenu);
            }
        }

        // Divider
        rx -= div_pad;
        p.line_segment(
            [pos2(rx, bar_rect.center().y - 7.5), pos2(rx, bar_rect.center().y + 7.5)],
            Stroke::new(1.0_f32, Color32::from_white_alpha(30)),
        );
        rx -= div_pad;

        // Moodboard tab
        rx -= btn_w;
        let mood_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 3.0), vec2(btn_w, 28.0));
        let mood_resp = ui.interact(mood_r, Id::new("tab_mood"), Sense::click()).on_hover_text("Moodboard Tools (2)");
        draw_icon_btn(ctx, &p, mood_resp.id, mood_r, Icon::Moodboard, ico_sz, self.workspace == Workspace::Moodboard, mood_resp.hovered(), false);
        if mood_resp.clicked() {
            self.workspace = Workspace::Moodboard;
            self.tool = Tool::Select;
        }

        // Reference tab
        rx -= btn_w + btn_gap;
        let ref_r = Rect::from_min_size(pos2(rx, bar_rect.top() + 3.0), vec2(btn_w, 28.0));
        let ref_resp = ui.interact(ref_r, Id::new("tab_ref"), Sense::click()).on_hover_text("Reference Canvas (1)");
        draw_icon_btn(ctx, &p, ref_resp.id, ref_r, Icon::Canvas, ico_sz, self.workspace == Workspace::Reference, ref_resp.hovered(), false);
        if ref_resp.clicked() {
            self.workspace = Workspace::Reference;
            self.tool = Tool::Select;
        }

        // PureRef master opacity pill slider (true Win32 OS window opacity!)
        if bar_rect.width() > 504.0 {
            rx -= 10.0;
            p.line_segment(
                [pos2(rx, bar_rect.center().y - 7.5), pos2(rx, bar_rect.center().y + 7.5)],
                Stroke::new(1.0_f32, Color32::from_white_alpha(30)),
            );
            rx -= 10.0;

            let sl_w = 82.0;
            rx -= sl_w;
            let sl_r = Rect::from_center_size(pos2(rx + sl_w * 0.5, bar_rect.center().y), vec2(sl_w, 22.0));
            let sl_resp = ui
                .interact(sl_r, Id::new("opacity_slider"), Sense::click_and_drag())
                .on_hover_text(format!(
                    "Window opacity: {}% (scroll or double-click to reset)",
                    (self.state.settings.canvas_opacity * 100.0).round() as i32
                ));
            let track_r = Rect::from_center_size(sl_r.center(), vec2(sl_w, 10.0));
            p.rect_filled(track_r, 5.0, Color32::from_rgb(0x0A, 0x0A, 0x0C));
            p.rect_stroke(track_r, 5.0, Stroke::new(1.0_f32, Color32::from_white_alpha(16)), StrokeKind::Inside);

            if sl_resp.double_clicked() {
                self.state.settings.canvas_opacity = 1.0;
                win32::set_window_opacity(self.hwnd, 1.0);
                self.schedule_save();
                self.show_toast("Opacity reset to 100%", false);
            } else if sl_resp.dragged() || sl_resp.clicked() {
                if let Some(pos) = sl_resp.interact_pointer_pos() {
                    let t = ((pos.x - track_r.left()) / track_r.width()).clamp(0.0, 1.0);
                    let op = 0.15 + t * 0.85;
                    self.state.settings.canvas_opacity = op;
                    win32::set_window_opacity(self.hwnd, op);
                    self.topbar_dragging_opacity = sl_resp.dragged();
                    if sl_resp.clicked() || sl_resp.drag_stopped() {
                        self.schedule_save();
                    }
                }
            }
            if !sl_resp.dragged() {
                if self.topbar_dragging_opacity {
                    self.topbar_dragging_opacity = false;
                    self.schedule_save();
                }
            }
            if sl_resp.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.5 {
                    let delta = if scroll > 0.0 { 0.05 } else { -0.05 };
                    let op = (self.state.settings.canvas_opacity + delta).clamp(0.15, 1.0);
                    self.state.settings.canvas_opacity = op;
                    win32::set_window_opacity(self.hwnd, op);
                    self.schedule_save();
                }
            }
            let frac = ((self.state.settings.canvas_opacity - 0.15) / 0.85).clamp(0.0, 1.0);
            let thumb_x = track_r.left() + 8.0 + frac * (track_r.width() - 16.0);
            p.circle_filled(
                pos2(thumb_x, track_r.center().y),
                if sl_resp.hovered() || sl_resp.dragged() { 8.5 } else { 8.0 },
                if sl_resp.hovered() || sl_resp.dragged() {
                    Color32::from_rgb(0xA6, 0xA6, 0xAE)
                } else {
                    Color32::from_rgb(0x76, 0x76, 0x7E)
                },
            );
        }

        // Left: board selector (clamped strictly to remaining space before `rx`)
        let board_name = self.active_board().name.clone();
        let board_left = bar_rect.left() + if compact { 6.0 } else { 10.0 };
        let max_board_w = (rx - board_left - 6.0).max(0.0);
        let b_right = if max_board_w >= 46.0 {
            let left_font = FontId::proportional(13.0);
            let full_w = ui
                .painter()
                .layout_no_wrap(board_name.clone(), left_font.clone(), TEXT_PRI)
                .size()
                .x
                .min(180.0);
            let desired_w = full_w + 30.0;
            let truncated = desired_w > max_board_w;
            let b_rect = Rect::from_min_size(
                pos2(board_left, bar_rect.top() + 4.0),
                vec2(desired_w.min(max_board_w), 26.0),
            );
            let mut b_resp = ui.interact(b_rect, Id::new("board_sel_btn"), Sense::click());
            if truncated {
                b_resp = b_resp.on_hover_text(&board_name);
            }
            let board_open = matches!(self.popup, Some(Popup::BoardMenu));
            let b_ht = ctx.animate_bool_with_time_and_easing(
                b_resp.id.with("hov"),
                b_resp.hovered() || board_open,
                0.09,
                egui::emath::easing::cubic_out,
            );
            if b_ht > 0.01 {
                p.rect_filled(b_rect, 4.0, Color32::from_white_alpha((b_ht * if board_open { 24.0 } else { 18.0 }) as u8));
            }
            let cp = p.with_clip_rect(b_rect.intersect(bar_rect));
            paint_text_truncated(
                &cp,
                pos2(b_rect.left() + 8.0, b_rect.center().y),
                Align2::LEFT_CENTER,
                &board_name,
                left_font,
                lerp_color(Color32::from_rgb(0xD2, 0xD2, 0xDA), TEXT_PRI, b_ht),
                (b_rect.width() - 28.0).max(0.0),
            );
            icons::draw(
                &cp,
                Rect::from_center_size(pos2(b_rect.right() - 11.0, b_rect.center().y), vec2(12.0, 12.0)),
                Icon::ChevronDown,
                lerp_color(TEXT_MUTED, TEXT_PRI, b_ht * 0.7),
            );
            if b_resp.clicked() {
                if board_open {
                    self.popup = None;
                } else {
                    self.popup_opened_at = Instant::now();
                    self.popup = Some(Popup::BoardMenu);
                }
            }
            b_rect.right()
        } else if max_board_w >= 24.0 {
            let b_rect = Rect::from_min_size(
                pos2(board_left, bar_rect.top() + 4.0),
                vec2(24.0, 26.0),
            );
            let b_resp = ui
                .interact(b_rect, Id::new("board_sel_btn"), Sense::click())
                .on_hover_text(format!("Board: {board_name}"));
            let board_open = matches!(self.popup, Some(Popup::BoardMenu));
            let b_ht = ctx.animate_bool_with_time_and_easing(
                b_resp.id.with("hov"),
                b_resp.hovered() || board_open,
                0.09,
                egui::emath::easing::cubic_out,
            );
            if b_ht > 0.01 {
                p.rect_filled(b_rect, 4.0, Color32::from_white_alpha((b_ht * if board_open { 24.0 } else { 18.0 }) as u8));
            }
            icons::draw(
                &p,
                Rect::from_center_size(b_rect.center(), vec2(13.0, 13.0)),
                Icon::ChevronDown,
                lerp_color(TEXT_SEC, TEXT_PRI, b_ht),
            );
            if b_resp.clicked() {
                if board_open {
                    self.popup = None;
                } else {
                    self.popup_opened_at = Instant::now();
                    self.popup = Some(Popup::BoardMenu);
                }
            }
            b_rect.right()
        } else {
            board_left
        };

        // Window drag region ONLY covers the empty gap between Board Selector and Right Controls —
        // NEVER overlaps a single button or slider!
        let drag_left = b_right + 6.0;
        let drag_right = rx - 6.0;
        if drag_right > drag_left + 8.0 {
            let drag_top = if self.maximized { bar_rect.top() } else { bar_rect.top() + 5.0 };
            let drag_rect = Rect::from_min_max(pos2(drag_left, drag_top), pos2(drag_right, bar_rect.bottom()));
            let bg_resp = ui.interact(drag_rect, Id::new("topbar_drag"), Sense::click_and_drag());
            if bg_resp.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if bg_resp.double_clicked() {
                self.maximized = !self.maximized;
                ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
            }
        }
            });
    }

    fn draw_tool_rail(&mut self, ctx: &egui::Context, top_pad: f32, anim: f32) {
        if anim <= 0.01 {
            return;
        }
        let sr = ctx.screen_rect();
        let x_pos = sr.left() - RAIL_W * (1.0 - anim);
        let rail_size = vec2(RAIL_W, sr.height());
        egui::Area::new(Id::new("refboard_tool_rail_area"))
            .order(Order::Middle)
            .fixed_pos(pos2(x_pos, sr.top()))
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_opacity(anim.clamp(0.0, 1.0));
                let (rail_r, _) = ui.allocate_exact_size(rail_size, Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(rail_r, 0.0, CHROME_BG);
                p.line_segment(
                    [rail_r.right_top(), rail_r.right_bottom()],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(15)),
                );

        let tools: &[Option<(Tool, Icon, &str)>] = &[
            Some((Tool::Select, Icon::Pointer, "Select (V)")),
            Some((Tool::Pan, Icon::Hand, "Pan Canvas (H / Space)")),
            None,
            Some((Tool::Heading, Icon::Heading, "Add Heading (T)")),
            Some((Tool::Text, Icon::Type, "Add Text Block")),
            Some((Tool::Sticky, Icon::Sticky, "Add Sticky Note (N)")),
            Some((Tool::Swatch, Icon::Swatch, "Add Colour Swatch (C)")),
            Some((Tool::Section, Icon::Section, "Add Section Frame (S)")),
            Some((Tool::Separator, Icon::Minus, "Add Divider Line")),
            Some((Tool::Shape, Icon::Square, "Add Shape Frame")),
            Some((Tool::Arrow, Icon::Arrow, "Add Arrow Annotation")),
        ];

        let mut y = rail_r.top() + 6.0 + top_pad;
        let space_held = ctx.input(|i| i.key_down(Key::Space));
        for entry in tools {
            if let Some((t, ic, tip)) = entry {
                let r = Rect::from_center_size(pos2(rail_r.center().x, y + 17.0), vec2(34.0, 34.0));
                let resp = ui.interact(r, Id::new(("tool", *tip)), Sense::click()).on_hover_text(*tip);
                let active = self.tool == *t || (*t == Tool::Pan && space_held);
                draw_icon_btn(ctx, &p, resp.id, r, *ic, 16.0, active, resp.hovered(), false);
                if resp.clicked() {
                    self.tool = *t;
                }
                y += 36.0;
            } else {
                p.line_segment(
                    [pos2(rail_r.center().x - 11.0, y + 5.0), pos2(rail_r.center().x + 11.0, y + 5.0)],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(23)),
                );
                y += 12.0;
            }
        }
            });
    }

    fn draw_inspector(&mut self, ctx: &egui::Context, top_pad: f32, anim: f32) {
        if anim <= 0.01 {
            return;
        }
        let sr = ctx.screen_rect();
        let pos = pos2(sr.right() - INSPECTOR_W * anim, sr.top());
        let size = vec2(INSPECTOR_W, sr.height());
        egui::Area::new(Id::new("refboard_inspector_area"))
            .order(Order::Middle)
            .fixed_pos(pos)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_opacity(anim.clamp(0.0, 1.0));
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(rect, 0.0, CHROME_BG);
                p.line_segment(
                    [rect.left_top(), rect.left_bottom()],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(15)),
                );
                let inner = Rect::from_min_max(
                    pos2(rect.left() + 12.0, rect.top() + top_pad + 8.0),
                    pos2(rect.right() - 12.0, rect.bottom() - 12.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("INSPECTOR").size(10.0).strong().color(TEXT_SEC));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui_icon_btn(ui, Icon::X, 12.0, 22.0, false, false, "Close Inspector (I)").clicked() {
                                self.inspector_open = false;
                            }
                        });
                    });
                    inspector_sep(ui);

                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let sel_count = self.selected.len();
                        if sel_count == 0 {
                            self.draw_board_inspector(ui);
                        } else if sel_count > 1 {
                            self.draw_multi_inspector(ui);
                        } else {
                            let id = self.selected[0].clone();
                            self.draw_single_inspector(ui, &id);
                        }
                    });
                });
            });
    }

    fn draw_board_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("ACTIVE BOARD").size(10.0).strong().color(TEXT_MUTED));
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Name").size(11.0).color(TEXT_SEC));
        let mut name = self.active_board().name.clone();
        if ui.text_edit_singleline(&mut name).changed() {
            self.active_board_mut().name = name;
            self.active_board_mut().updated_at = now_ms();
            self.schedule_save();
        }
        ui.add_space(8.0);

        ui.label(egui::RichText::new("Canvas Background").size(11.0).color(TEXT_SEC));
        ui.add_space(3.0);
        let cur_bg = self.active_board().background.clone();
        ui.horizontal_wrapped(|ui| {
            for (bid, label, col) in PS_BACKGROUNDS {
                let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                ui.painter().rect_filled(r, 4.0, *col);
                let border = if cur_bg == *bid {
                    Stroke::new(2.0_f32, ACCENT)
                } else {
                    Stroke::new(1.0_f32, Color32::from_white_alpha(48))
                };
                ui.painter().rect_stroke(r, 4.0, border, StrokeKind::Inside);
                if resp.on_hover_text(*label).clicked() {
                    self.push_undo();
                    self.active_board_mut().background = (*bid).into();
                    self.schedule_save();
                }
            }
        });
        ui.add_space(8.0);

        ui.label(egui::RichText::new("Grid Guides").size(11.0).color(TEXT_SEC));
        ui.add_space(3.0);
        if let Some(m) = segmented_control(ui, Id::new("seg_grid"), &[("none", "None"), ("dots", "Dots"), ("lines", "Lines")], self.state.settings.grid_mode.as_str()) {
            self.state.settings.grid_mode = m.into();
            self.schedule_save();
        }
        ui.add_space(8.0);

        ui.label(egui::RichText::new("Snap to Objects").size(11.0).color(TEXT_SEC));
        ui.add_space(3.0);
        let snap_cur = if self.state.settings.snap_enabled { "on" } else { "off" };
        if let Some(m) = segmented_control(ui, Id::new("seg_snap"), &[("off", "Off"), ("on", "On")], snap_cur) {
            self.state.settings.snap_enabled = m == "on";
            self.schedule_save();
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Objects").size(11.0).color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.active_board().items.len().to_string())
                        .size(11.0)
                        .color(TEXT_PRI),
                );
            });
        });

        inspector_sep(ui);
        ui.label(egui::RichText::new("HISTORY").size(9.5).strong().color(TEXT_MUTED));
        ui.add_space(4.0);
        let hw = (ui.available_width() - 6.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let can_u = !self.undo_stack.is_empty();
            let can_r = !self.redo_stack.is_empty();
            if ui_pill_btn(ui, "Undo", hw, false, can_u).on_hover_text("Ctrl+Z").clicked() {
                self.undo();
            }
            if ui_pill_btn(ui, "Redo", hw, false, can_r).on_hover_text("Ctrl+Y").clicked() {
                self.redo();
            }
        });

        inspector_sep(ui);
        let fw = ui.available_width();
        if ui_pill_btn(ui, "Settings & Backup…", fw, false, true).clicked() {
            self.modal = Some(Modal::Settings);
        }
    }

    fn draw_multi_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(format!("{} OBJECTS SELECTED", self.selected.len()))
                .size(10.0)
                .strong()
                .color(TEXT_MUTED),
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Align").size(11.0).color(TEXT_SEC));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (mode, ic, tip) in [
                ("left", Icon::AlignLeft, "Align Left"),
                ("centerH", Icon::AlignCenterH, "Align Center"),
                ("right", Icon::AlignRight, "Align Right"),
                ("top", Icon::AlignTop, "Align Top"),
                ("centerV", Icon::AlignCenterV, "Align Middle"),
                ("bottom", Icon::AlignBottom, "Align Bottom"),
            ] {
                if ui_icon_btn(ui, ic, 14.0, 26.0, false, false, tip).clicked() {
                    self.align_selected(mode);
                }
            }
        });
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Distribute").size(11.0).color(TEXT_SEC));
        let can = self.selected.len() >= 3;
        let hw = (ui.available_width() - 6.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui_pill_btn(ui, "Horizontal", hw, false, can).clicked() {
                self.distribute_selected(true);
            }
            if ui_pill_btn(ui, "Vertical", hw, false, can).clicked() {
                self.distribute_selected(false);
            }
        });
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Match Size").size(11.0).color(TEXT_SEC));
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui_pill_btn(ui, "Same Width", hw, false, true).clicked() {
                self.match_selected_size(true);
            }
            if ui_pill_btn(ui, "Same Height", hw, false, true).clicked() {
                self.match_selected_size(false);
            }
        });
        inspector_sep(ui);
        let fw = ui.available_width();
        if ui_pill_btn(ui, "Group Selected", fw, false, true).clicked() {
            self.group_selected();
        }
        ui.add_space(3.0);
        if ui_pill_btn(ui, "Duplicate", fw, false, true).clicked() {
            self.duplicate_selected();
        }
        ui.add_space(3.0);
        if ui_pill_btn(ui, "Delete Selected", fw, true, true).clicked() {
            self.delete_selected();
        }
    }

    fn draw_single_inspector(&mut self, ui: &mut egui::Ui, item_id: &str) {
        let Some(item) = self.active_board().items.iter().find(|i| i.id == item_id).cloned() else {
            return;
        };
        let mut changed_item: Option<BoardItem> = None;
        let mut copy_hex: Option<String> = None;
        let mut extract_for: Option<(String, Option<String>)> = None;
        let mut open_url: Option<String> = None;

        if item.r#type == "image" {
            if let Some(ref aid) = item.asset_id {
                if let Some(asset) = self.asset_by_id(aid).cloned() {
                    ui.label(egui::RichText::new("IMAGE REFERENCE").size(10.0).strong().color(TEXT_MUTED));
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(&asset.name).size(12.0).color(TEXT_PRI));
                    ui.label(
                        egui::RichText::new(format!("{}×{} px", asset.width, asset.height))
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Display Mode").size(11.0).color(TEXT_SEC));
                    ui.add_space(3.0);
                    let fit = item.fit.as_deref().unwrap_or("contain");
                    if let Some(m) = segmented_control(ui, Id::new("seg_fit"), &[("contain", "Fit"), ("cover", "Fill")], if fit == "cover" { "cover" } else { "contain" }) {
                        let mut c = item.clone();
                        c.fit = Some(m.into());
                        changed_item = Some(c);
                    }
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Caption").size(11.0).color(TEXT_SEC));
                    let mut cap = item.caption.clone().unwrap_or_default();
                    if ui.text_edit_singleline(&mut cap).changed() {
                        let mut c = item.clone();
                        c.caption = Some(cap);
                        changed_item = Some(c);
                    }
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Tags").size(11.0).color(TEXT_SEC));
                    ui.horizontal_wrapped(|ui| {
                        for (ti, tag) in asset.tags.iter().enumerate() {
                            if ui.small_button(format!("{tag} ×")).clicked() {
                                if let Some(a) = self.state.assets.iter_mut().find(|x| x.id == *aid) {
                                    a.tags.remove(ti);
                                }
                                self.schedule_save();
                            }
                        }
                    });
                    let tag_resp = ui.add(egui::TextEdit::singleline(&mut self.tag_input).hint_text("Add tag + Enter"));
                    if tag_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        let t = self.tag_input.trim().to_string();
                        if !t.is_empty() {
                            if let Some(a) = self.state.assets.iter_mut().find(|x| x.id == *aid) {
                                if !a.tags.contains(&t) {
                                    a.tags.push(t);
                                }
                            }
                            self.tag_input.clear();
                            self.schedule_save();
                        }
                    }
                    ui.add_space(8.0);
                    if !asset.palette.is_empty() {
                        ui.horizontal(|ui| {
                            for hx in &asset.palette {
                                if let Some(c) = parse_hex(hx) {
                                    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 22.0), Sense::click());
                                    ui.painter().rect_filled(r, 3.0, c);
                                    if resp.on_hover_text(format!("Click to copy {hx}")).clicked() {
                                        copy_hex = Some(hx.clone());
                                    }
                                }
                            }
                        });
                    }
                    if ui.add(egui::Button::new("Extract Colour Palette").min_size(vec2(ui.available_width(), 24.0))).clicked() {
                        extract_for = Some((aid.clone(), Some(item.id.clone())));
                    }
                    ui.add_space(6.0);
                    ui.separator();
                }
            }
        } else if item.r#type == "swatch" {
            ui.label(egui::RichText::new("COLOUR SWATCH").size(10.0).strong().color(TEXT_MUTED));
            let mut nm = item.name.clone().unwrap_or_default();
            ui.label(egui::RichText::new("Name").size(11.0).color(TEXT_SEC));
            if ui.text_edit_singleline(&mut nm).changed() {
                let mut c = item.clone();
                c.name = Some(nm);
                changed_item = Some(c);
            }
            if self.swatch_hex_id != item.id {
                self.swatch_hex_id = item.id.clone();
                self.swatch_hex_buf = item.hex.clone().unwrap_or_else(|| "#3892BA".into());
            }
            ui.label(egui::RichText::new("HEX").size(11.0).color(TEXT_SEC));
            if ui.text_edit_singleline(&mut self.swatch_hex_buf).changed() {
                if let Some(norm) = normalize_hex(&self.swatch_hex_buf) {
                    let mut c = item.clone();
                    c.hex = Some(norm);
                    changed_item = Some(c);
                }
            }
            if let Some(mut col) = parse_hex(item.hex.as_deref().unwrap_or("#3892BA")) {
                if ui.color_edit_button_srgba(&mut col).changed() {
                    let hx = color_to_hex(col);
                    self.swatch_hex_buf = hx.clone();
                    let mut c = item.clone();
                    c.hex = Some(hx);
                    changed_item = Some(c);
                }
            }
            if ui.add(egui::Button::new("Copy HEX").min_size(vec2(ui.available_width(), 24.0))).clicked() {
                copy_hex = Some(item.hex.clone().unwrap_or_else(|| "#3892BA".into()));
            }
            ui.separator();
        } else if item.r#type == "sticky" {
            ui.label(egui::RichText::new("STICKY NOTE").size(10.0).strong().color(TEXT_MUTED));
            let mut txt = item.text.clone().unwrap_or_default();
            if ui.text_edit_multiline(&mut txt).changed() {
                let mut c = item.clone();
                c.text = Some(txt);
                changed_item = Some(c);
            }
            ui.horizontal(|ui| {
                for (tid, name, bg, fg) in STICKY_TONES {
                    if let Some(col) = parse_hex(bg) {
                        let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                        ui.painter().rect_filled(r, 4.0, col);
                        if resp.on_hover_text(*name).clicked() {
                            let mut c = item.clone();
                            c.tone = Some((*tid).into());
                            c.bg = Some((*bg).into());
                            c.fg = Some((*fg).into());
                            changed_item = Some(c);
                        }
                    }
                }
            });
            ui.separator();
        } else if item.r#type == "heading" || item.r#type == "text" {
            ui.label(egui::RichText::new("TEXT").size(10.0).strong().color(TEXT_MUTED));
            let mut txt = item.text.clone().unwrap_or_default();
            if ui.text_edit_multiline(&mut txt).changed() {
                let mut c = item.clone();
                c.text = Some(txt);
                changed_item = Some(c);
            }
            let mut fs = item.font_size.unwrap_or(if item.r#type == "heading" { 24.0 } else { 13.0 });
            if ui.add(egui::Slider::new(&mut fs, 10.0..=96.0).text("Size")).changed() {
                let mut c = item.clone();
                c.font_size = Some(fs);
                changed_item = Some(c);
            }
            if let Some(mut col) = parse_hex(item.color.as_deref().unwrap_or("#ECECEF")) {
                if ui.color_edit_button_srgba(&mut col).changed() {
                    let mut c = item.clone();
                    c.color = Some(color_to_hex(col));
                    changed_item = Some(c);
                }
            }
            ui.separator();
        } else if item.r#type == "section" {
            ui.label(egui::RichText::new("SECTION").size(10.0).strong().color(TEXT_MUTED));
            let mut title = item.title.clone().unwrap_or_else(|| "Section".into());
            if ui.text_edit_singleline(&mut title).changed() {
                let mut c = item.clone();
                c.title = Some(title);
                changed_item = Some(c);
            }
            ui.separator();
        } else if item.r#type == "shape" {
            ui.label(egui::RichText::new("SHAPE").size(9.5).strong().color(TEXT_MUTED));
            ui.add_space(3.0);
            let is_circle = item.shape_kind.as_deref() == Some("circle");
            if let Some(m) = segmented_control(ui, Id::new("seg_shape"), &[("rect", "Rect"), ("circle", "Circle")], if is_circle { "circle" } else { "rect" }) {
                let mut c = item.clone();
                c.shape_kind = Some(m.into());
                changed_item = Some(c);
            }
            inspector_sep(ui);
        } else if item.r#type == "link" {
            ui.label(egui::RichText::new("WEB REFERENCE").size(10.0).strong().color(TEXT_MUTED));
            let mut title = item.title.clone().unwrap_or_default();
            if ui.text_edit_singleline(&mut title).changed() {
                let mut c = item.clone();
                c.title = Some(title);
                changed_item = Some(c);
            }
            if let Some(ref u) = item.source_url {
                if ui.button("Open in Browser").clicked() {
                    open_url = Some(u.clone());
                }
            }
            ui.separator();
        }

        // Geometry & Rotation
        ui.add_space(4.0);
        ui.label(egui::RichText::new("POSITION & SIZE").size(10.0).strong().color(TEXT_MUTED));
        let (mut gx, mut gy, mut gw, mut gh, mut gr) = (item.x, item.y, item.w, item.h, item.rotation);
        let mut geo_changed = false;
        egui::Grid::new("geo_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("X");
            geo_changed |= ui.add(egui::DragValue::new(&mut gx).speed(1.0)).changed();
            ui.end_row();
            ui.label("Y");
            geo_changed |= ui.add(egui::DragValue::new(&mut gy).speed(1.0)).changed();
            ui.end_row();
            ui.label("W");
            geo_changed |= ui.add(egui::DragValue::new(&mut gw).range(20.0..=10000.0).speed(1.0)).changed();
            ui.end_row();
            ui.label("H");
            geo_changed |= ui.add(egui::DragValue::new(&mut gh).range(12.0..=10000.0).speed(1.0)).changed();
            ui.end_row();
            ui.label("Rot °");
            geo_changed |= ui.add(egui::DragValue::new(&mut gr).range(-180.0..=180.0).speed(1.0).suffix("°")).changed();
            ui.end_row();
        });
        if geo_changed {
            let mut c = changed_item.unwrap_or_else(|| item.clone());
            c.x = gx;
            c.y = gy;
            c.w = gw;
            c.h = gh;
            c.rotation = normalize_angle(gr);
            changed_item = Some(c);
        }

        if let Some(updated) = changed_item {
            if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| i.id == item_id) {
                *slot = updated;
                self.schedule_save();
            }
        }
        if let Some(hx) = copy_hex {
            self.copy_text(&hx, &format!("Copied {hx}"));
        }
        if let Some((aid, iid)) = extract_for {
            self.request_extract_palette(&aid, iid);
        }
        if let Some(u) = open_url {
            let _ = open::that(u);
        }

        inspector_sep(ui);
        let fw = ui.available_width();
        let lock_lbl = if item.locked { "Unlock Object" } else { "Lock Object" };
        if ui_pill_btn(ui, lock_lbl, fw, false, true).clicked() {
            self.toggle_lock_selected();
        }
        ui.add_space(3.0);
        if ui_pill_btn(ui, "Duplicate", fw, false, true).clicked() {
            self.duplicate_selected();
        }
        ui.add_space(3.0);
        if ui_pill_btn(ui, "Delete", fw, true, true).clicked() {
            self.delete_selected();
        }
    }

    fn draw_canvas(&mut self, ctx: &egui::Context, top_pad: f32, rail_anim: f32, insp_anim: f32) {
        let sr = ctx.screen_rect();
        let left = sr.left() + RAIL_W * rail_anim;
        let right = sr.right() - INSPECTOR_W * insp_anim;
        self.canvas_rect = Rect::from_min_max(pos2(left, sr.top()), pos2(right.max(left + 40.0), sr.bottom()));

        if !self.vp_initialized {
            self.vp_initialized = true;
            if self.vp.x == 0.0 && self.vp.y == 0.0 && (self.vp.zoom - 1.0).abs() < 0.001 {
                self.vp.x = self.canvas_rect.width() * 0.5;
                self.vp.y = self.canvas_rect.height() * 0.5;
            }
        }

        // Background + optional grid
        let bg_id = self.active_board().background.clone();
        let bg = bg_color(&bg_id);
        let light = is_light_bg(&bg_id);
        let layer = LayerId::new(Order::Background, Id::new("canvas_layer"));
        let p = ctx.layer_painter(layer).with_clip_rect(self.canvas_rect);
        p.rect_filled(self.canvas_rect, 0.0, bg);

        let grid_mode = self.state.settings.grid_mode.as_str();
        if grid_mode == "dots" || grid_mode == "lines" {
            // World-anchored adaptive power-of-2 spacing so the grid stays crisp & locked while zooming/panning
            let mut world_step = 32.0_f32;
            while world_step * self.vp.zoom < 18.0 {
                world_step *= 2.0;
            }
            while world_step * self.vp.zoom > 96.0 {
                world_step *= 0.5;
            }
            let step = world_step * self.vp.zoom;
            let ox = self.vp.x.rem_euclid(step);
            let oy = self.vp.y.rem_euclid(step);
            let gcol = if light {
                Color32::from_black_alpha(if grid_mode == "dots" { 52 } else { 32 })
            } else {
                Color32::from_white_alpha(if grid_mode == "dots" { 48 } else { 28 })
            };
            if grid_mode == "dots" {
                let mut x = self.canvas_rect.left() + ox;
                while x < self.canvas_rect.right() {
                    let mut y = self.canvas_rect.top() + oy;
                    while y < self.canvas_rect.bottom() {
                        p.circle_filled(pos2(x.round(), y.round()), 1.4, gcol);
                        y += step;
                    }
                    x += step;
                }
            } else {
                let st = Stroke::new(1.0_f32, gcol);
                let mut x = self.canvas_rect.left() + ox;
                while x < self.canvas_rect.right() {
                    let sx = x.round() + 0.5;
                    p.line_segment([pos2(sx, self.canvas_rect.top()), pos2(sx, self.canvas_rect.bottom())], st);
                    x += step;
                }
                let mut y = self.canvas_rect.top() + oy;
                while y < self.canvas_rect.bottom() {
                    let sy = y.round() + 0.5;
                    p.line_segment([pos2(self.canvas_rect.left(), sy), pos2(self.canvas_rect.right(), sy)], st);
                    y += step;
                }
            }
        }

        // Pre-request missing thumbnails with ZERO allocation when already loaded
        let mut missing_aids: Vec<String> = Vec::new();
        for it in &self.active_board().items {
            if let Some(ref aid) = it.asset_id {
                if !self.textures.contains_key(aid)
                    && !self.loading_thumbs.contains(aid)
                    && !self.failed_thumbs.contains(aid)
                {
                    missing_aids.push(aid.clone());
                }
            }
        }
        for aid in missing_aids {
            self.ensure_thumb_requested(&aid);
        }

        // Zero-clone index sort (no BoardItem/String copying per frame!)
        let mut sorted_idx: Vec<usize> = (0..self.active_board().items.len()).collect();
        {
            let items = &self.active_board().items;
            sorted_idx.sort_by(|&ai, &bi| {
                let a = &items[ai];
                let b = &items[bi];
                let sa = if a.r#type == "section" { 0 } else { 1 };
                let sb = if b.r#type == "section" { 0 } else { 1 };
                sa.cmp(&sb).then(a.z.cmp(&b.z))
            });
        }

        // Paint every item directly on GPU (zero allocations for moving/rotating/zooming!)
        let mut copy_from_canvas: Option<String> = None;
        {
            let items = &self.active_board().items;
            for &idx in &sorted_idx {
                let item = &items[idx];
                if self.editing_id.as_deref() == Some(item.id.as_str()) {
                    continue; // Drawn by inline TextEdit below
                }
                if let Some(hx) = self.paint_item(&p, item, light) {
                    copy_from_canvas = Some(hx);
                }
            }
        }
        if let Some(hx) = copy_from_canvas {
            self.copy_text(&hx, &format!("Copied {hx}"));
        }

        // Handle inline text editing overlay
        if let Some(eid) = self.editing_id.clone() {
            if let Some(item) = self.active_board().items.iter().find(|i| i.id == eid).cloned() {
                let tl = self.world_to_screen(pos2(item.x, item.y));
                let r = Rect::from_min_size(tl, vec2(item.w * self.vp.zoom, item.h * self.vp.zoom));
                let fg = parse_hex(item.fg.as_deref().or(item.color.as_deref()).unwrap_or("#ECECEF"))
                    .unwrap_or(TEXT_PRI);
                let mut ui = egui::Ui::new(
                    ctx.clone(),
                    Id::new("inline_edit_ui"),
                    egui::UiBuilder::new().max_rect(r).layer_id(layer),
                );
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut self.editing_buf)
                        .font(FontId::proportional(item.font_size.unwrap_or(14.0) * self.vp.zoom.clamp(0.6, 2.0)))
                        .text_color(fg)
                        .desired_width(r.width()),
                );
                if !resp.has_focus() {
                    resp.request_focus();
                }
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.editing_id = None;
                } else if resp.lost_focus() {
                    let val = self.editing_buf.clone();
                    if let Some(slot) = self.active_board_mut().items.iter_mut().find(|i| i.id == eid) {
                        if slot.r#type == "section" {
                            slot.title = Some(val);
                        } else {
                            slot.text = Some(val);
                        }
                        self.schedule_save();
                    }
                    self.editing_id = None;
                }
            }
        }

        // Screen-space hover & selection outlines (always razor-sharp 2px at ANY zoom!)
        let mut custom_rotate_cursor: Option<(Pos2, f32)> = None;
        let ptr_pos = ctx.input(|i| i.pointer.hover_pos());
        let space_held = ctx.input(|i| i.key_down(Key::Space));
        let in_canvas = ptr_pos
            .map(|pt| {
                self.canvas_rect.contains(pt)
                    && !self.context_bar_rect.contains(pt)
                    && !self.zoom_hud_rect.contains(pt)
                    && !self.fps_hud_rect.contains(pt)
                    && !self.import_card_rect.contains(pt)
                    && !(self.topbar_visible && pt.y <= TOPBAR_H)
            })
            .unwrap_or(false)
            && self.modal.is_none()
            && self.lightbox.is_none()
            && self.popup.is_none()
            && !ctx.is_pointer_over_area();

        // Update canvas pointer interactions
        self.handle_canvas_input(ctx, &sorted_idx, in_canvas, space_held, &mut custom_rotate_cursor);

        // Draw snap guides
        for &(is_v, pos) in &self.snap_guides {
            let st = Stroke::new(1.0_f32, ACCENT_BRIGHT);
            if is_v {
                let sx = self.world_to_screen(pos2(pos, 0.0)).x;
                icons::draw_dashed_line(
                    &p,
                    pos2(sx, self.canvas_rect.top()),
                    pos2(sx, self.canvas_rect.bottom()),
                    4.0,
                    3.0,
                    st,
                );
            } else {
                let sy = self.world_to_screen(pos2(0.0, pos)).y;
                icons::draw_dashed_line(
                    &p,
                    pos2(self.canvas_rect.left(), sy),
                    pos2(self.canvas_rect.right(), sy),
                    4.0,
                    3.0,
                    st,
                );
            }
        }

        // Hover outline
        if self.interaction.is_none() {
            if let Some(ref hid) = self.hovered_id {
                if !self.selected.contains(hid) {
                    if let Some(it) = self.active_board().items.iter().find(|i| &i.id == hid) {
                        if !it.locked {
                            self.paint_sel_box(&p, it, false, false, light);
                        }
                    }
                }
            }
        }

        // Selected outlines + handles
        let show_handles = self.selected.len() == 1 && self.editing_id.is_none();
        for &idx in &sorted_idx {
            let item = &self.active_board().items[idx];
            if self.selected.contains(&item.id) {
                self.paint_sel_box(&p, item, true, show_handles && !item.locked, light);
            }
        }

        // Draw live preview for moodboard creation tools
        if let Some(Interaction::Draw {
            tool,
            start_world,
            cur_world,
            ..
        }) = &self.interaction
        {
            let shift = ctx.input(|i| i.modifiers.shift);
            self.paint_draw_preview(&p, *tool, *start_world, *cur_world, shift);
        }

        // Marquee box
        if let Some(Interaction::Marquee { start_screen, .. }) = &self.interaction {
            if let Some(cur) = ptr_pos {
                let r = Rect::from_two_pos(*start_screen, cur);
                p.rect_filled(r, 0.0, ACCENT.gamma_multiply(0.14));
                p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, ACCENT), StrokeKind::Inside);
            }
        }

        // Floating angle readout badge during rotation
        if let Some(Interaction::Rotate { item_id, .. }) = &self.interaction {
            if let Some(it) = self.active_board().items.iter().find(|i| &i.id == item_id) {
                if let Some(cur) = ptr_pos {
                    let lbl = format!("{}°", it.rotation.round() as i32);
                    let pos = pos2(cur.x + 18.0, cur.y - 24.0);
                    let g = p.layout_no_wrap(lbl, FontId::monospace(11.0), TEXT_PRI);
                    let br = Rect::from_min_size(pos, g.size() + vec2(12.0, 6.0));
                    p.rect_filled(br, 4.0, ELEVATED_BG);
                    p.rect_stroke(br, 4.0, Stroke::new(1.0_f32, Color32::from_white_alpha(38)), StrokeKind::Inside);
                    p.galley(br.min + vec2(6.0, 3.0), g, TEXT_PRI);
                }
            }
        }

        // Empty state
        if sorted_idx.is_empty() {
            self.draw_empty_state(ctx, light);
        }

        // Active Hand Tool badge
        if space_held || (self.workspace == Workspace::Moodboard && self.tool == Tool::Pan) {
            let br = Rect::from_min_size(
                pos2(self.canvas_rect.left() + 12.0, self.canvas_rect.top() + 12.0 + top_pad),
                vec2(92.0, 26.0),
            );
            p.rect_filled(br, 4.0, ACCENT);
            icons::draw(&p, Rect::from_center_size(pos2(br.left() + 15.0, br.center().y), vec2(13.0, 13.0)), Icon::Hand, Color32::WHITE);
            p.text(pos2(br.left() + 27.0, br.center().y), Align2::LEFT_CENTER, "Hand Tool", FontId::proportional(11.0), Color32::WHITE);
        }

        // Drop hover overlay
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let dr = self.canvas_rect.shrink(10.0);
            p.rect_filled(dr, 8.0, ACCENT.gamma_multiply(0.12));
            icons::draw_dashed_rect(&p, dr, 8.0, 6.0, Stroke::new(2.0_f32, ACCENT));
            p.text(
                dr.center(),
                Align2::CENTER_CENTER,
                "Drop images to import into board",
                FontId::proportional(14.0),
                TEXT_PRI,
            );
        }

        // Paint crisp GPU rotate cursor above everything when hovering/dragging rotation zone
        if let Some((cp, ang)) = custom_rotate_cursor {
            let fg = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("rot_cursor_layer")));
            ctx.set_cursor_icon(CursorIcon::None);
            icons::draw_rotate_cursor(&fg, cp, ang);
        }
    }

    fn paint_item(&self, p: &Painter, item: &BoardItem, light: bool) -> Option<String> {
        let tl = self.world_to_screen(pos2(item.x, item.y));
        let sz = vec2(item.w * self.vp.zoom, item.h * self.vp.zoom);
        let rect = Rect::from_min_size(tl, sz);
        let rot = item.rotation.to_radians();

        match item.r#type.as_str() {
            "image" => {
                if let Some(ref aid) = item.asset_id {
                    if let Some(tex) = self.textures.get(aid) {
                        let (uv_min, uv_max) = if item.fit.as_deref() == Some("cover") {
                            let ts = tex.size_vec2();
                            let a_r = ts.x / ts.y.max(1.0);
                            let i_r = item.w / item.h.max(1.0);
                            if a_r > i_r {
                                let crop = (1.0 - i_r / a_r) * 0.5;
                                (pos2(crop, 0.0), pos2(1.0 - crop, 1.0))
                            } else {
                                let crop = (1.0 - a_r / i_r) * 0.5;
                                (pos2(0.0, crop), pos2(1.0, 1.0 - crop))
                            }
                        } else {
                            (pos2(0.0, 0.0), pos2(1.0, 1.0))
                        };
                        let corners = rotated_rect_corners(rect, rot);
                        let mut mesh = Mesh::with_texture(tex.id());
                        mesh.vertices = vec![
                            Vertex { pos: corners[0], uv: uv_min, color: Color32::WHITE },
                            Vertex { pos: corners[1], uv: pos2(uv_max.x, uv_min.y), color: Color32::WHITE },
                            Vertex { pos: corners[2], uv: uv_max, color: Color32::WHITE },
                            Vertex { pos: corners[3], uv: pos2(uv_min.x, uv_max.y), color: Color32::WHITE },
                        ];
                        mesh.indices = vec![0, 1, 2, 0, 2, 3];
                        p.add(egui::Shape::mesh(mesh));
                    } else {
                        let corners = rotated_rect_corners(rect, rot);
                        p.add(egui::Shape::convex_polygon(
                            corners.to_vec(),
                            Color32::from_rgb(0x22, 0x22, 0x28),
                            Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
                        ));
                    }
                    if let Some(ref cap) = item.caption {
                        if !cap.is_empty() && sz.x > 60.0 && rot.abs() < 0.01 {
                            let cr = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 20.0), rect.right_bottom());
                            p.rect_filled(cr, 0.0, Color32::from_rgba_unmultiplied(14, 14, 17, 210));
                            let cp = p.with_clip_rect(cr.intersect(p.clip_rect()));
                            paint_text_truncated(
                                &cp,
                                pos2(cr.left() + 6.0, cr.center().y),
                                Align2::LEFT_CENTER,
                                cap,
                                FontId::proportional(11.0),
                                TEXT_PRI,
                                (cr.width() - 12.0).max(0.0),
                            );
                        }
                    }
                }
            }
            "section" => {
                let border = parse_hex(item.border_color.as_deref().unwrap_or("#454552"))
                    .unwrap_or(Color32::from_gray(80));
                let fill = if light {
                    Color32::from_black_alpha(10)
                } else {
                    Color32::from_white_alpha(8)
                };
                p.rect_filled(rect, 6.0, fill);
                icons::draw_dashed_rect(p, rect, 5.0, 4.0, Stroke::new(1.0_f32, border));
                let title = item.title.as_deref().unwrap_or("SECTION").to_uppercase();
                paint_text_truncated(
                    p,
                    pos2(rect.left() + 2.0, rect.top() - 8.0),
                    Align2::LEFT_BOTTOM,
                    &title,
                    FontId::proportional((10.5 * self.vp.zoom).clamp(9.0, 14.0)),
                    if light { Color32::from_gray(50) } else { TEXT_SEC },
                    (rect.width() - 4.0).max(0.0),
                );
            }
            "heading" | "text" => {
                let fg = parse_hex(item.color.as_deref().unwrap_or("#ECECEF")).unwrap_or(TEXT_PRI);
                let fs = (item.font_size.unwrap_or(if item.r#type == "heading" { 24.0 } else { 13.0 })
                    * self.vp.zoom)
                    .clamp(7.0, 120.0);
                let txt = item.text.as_deref().unwrap_or("Text");
                let g = p.layout(txt.into(), FontId::proportional(fs), fg, (rect.width() - 12.0).max(20.0));
                p.galley(rect.min + vec2(6.0, 4.0), g, fg);
            }
            "sticky" => {
                let bg = parse_hex(item.bg.as_deref().unwrap_or("#E6DEC8")).unwrap_or(Color32::from_rgb(230, 222, 200));
                let fg = parse_hex(item.fg.as_deref().unwrap_or("#23201A")).unwrap_or(Color32::from_rgb(35, 32, 26));
                let corners = rotated_rect_corners(rect, rot);
                p.add(egui::Shape::convex_polygon(
                    corners.to_vec(),
                    bg,
                    Stroke::new(1.0_f32, Color32::from_black_alpha(36)),
                ));
                if rot.abs() < 0.01 {
                    let cp = p.with_clip_rect(rect.intersect(p.clip_rect()));
                    let pad_x = 10.0 * self.vp.zoom;
                    let max_w = (rect.width() - 2.0 * pad_x).max(0.0);
                    let lbl = item.label.as_deref().unwrap_or("NOTE").to_uppercase();
                    paint_text_truncated(
                        &cp,
                        rect.min + vec2(pad_x, 10.0 * self.vp.zoom),
                        Align2::LEFT_TOP,
                        &lbl,
                        FontId::proportional((9.0 * self.vp.zoom).clamp(7.0, 13.0)),
                        fg.gamma_multiply(0.55),
                        max_w,
                    );
                    let body = item.text.as_deref().unwrap_or("");
                    let g = cp.layout(
                        body.into(),
                        FontId::proportional((12.5 * self.vp.zoom).clamp(7.0, 28.0)),
                        fg,
                        max_w.max(20.0),
                    );
                    cp.galley(rect.min + vec2(pad_x, 26.0 * self.vp.zoom), g, fg);
                }
            }
            "swatch" => {
                let hx = item.hex.as_deref().unwrap_or("#3892BA");
                let col = parse_hex(hx).unwrap_or(ACCENT);
                p.rect_filled(rect, 5.0, ELEVATED_BG);
                let meta_h = (38.0 * self.vp.zoom).min(rect.height() * 0.42);
                let chip = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - meta_h));
                p.rect_filled(chip, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, col);
                p.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, Color32::from_white_alpha(28)), StrokeKind::Inside);
                if self.vp.zoom > 0.35 {
                    let cp = p.with_clip_rect(rect.intersect(p.clip_rect()));
                    let pad_x = 8.0 * self.vp.zoom;
                    let max_w = (rect.width() - 2.0 * pad_x).max(0.0);
                    paint_text_truncated(
                        &cp,
                        pos2(rect.left() + pad_x, chip.bottom() + 6.0 * self.vp.zoom),
                        Align2::LEFT_TOP,
                        item.name.as_deref().unwrap_or("Swatch"),
                        FontId::proportional((10.5 * self.vp.zoom).clamp(7.0, 15.0)),
                        TEXT_PRI,
                        max_w,
                    );
                    paint_text_truncated(
                        &cp,
                        pos2(rect.left() + pad_x, rect.bottom() - 7.0 * self.vp.zoom),
                        Align2::LEFT_BOTTOM,
                        hx,
                        FontId::monospace((10.0 * self.vp.zoom).clamp(7.0, 14.0)),
                        TEXT_SEC,
                        max_w,
                    );
                }
            }
            "palette" => {
                p.rect_filled(rect, 5.0, ELEVATED_BG);
                let cp = p.with_clip_rect(rect.intersect(p.clip_rect()));
                let hdr_h = (22.0 * self.vp.zoom).min(rect.height() * 0.35);
                let pad_x = (8.0 * self.vp.zoom).clamp(4.0, 10.0);
                let title_max_w = (rect.width() - 2.0 * pad_x).max(0.0);
                if hdr_h >= 8.0 && title_max_w >= 14.0 {
                    let title = item.name.as_deref().unwrap_or("Palette").to_uppercase();
                    paint_text_truncated(
                        &cp,
                        pos2(rect.left() + pad_x, rect.top() + hdr_h * 0.5),
                        Align2::LEFT_CENTER,
                        &title,
                        FontId::proportional((9.5 * self.vp.zoom).clamp(7.0, 13.0)),
                        TEXT_SEC,
                        title_max_w,
                    );
                }
                if let Some(ref cols) = item.colors {
                    if !cols.is_empty() {
                        let n = cols.len();
                        let cw = rect.width() / n as f32;
                        let sw_r = (5.0_f32).min(rect.height() * 0.25).min(cw * 0.5).round() as u8;
                        for (i, hx) in cols.iter().enumerate() {
                            let cr = Rect::from_min_max(
                                pos2(rect.left() + i as f32 * cw, rect.top() + hdr_h),
                                pos2(rect.left() + (i + 1) as f32 * cw, rect.bottom()),
                            );
                            if let Some(c) = parse_hex(hx) {
                                let rad = CornerRadius {
                                    nw: 0,
                                    ne: 0,
                                    sw: if i == 0 { sw_r } else { 0 },
                                    se: if i + 1 == n { sw_r } else { 0 },
                                };
                                cp.rect_filled(cr, rad, c);
                            }
                            if cw > 44.0 {
                                paint_text_truncated(
                                    &cp,
                                    pos2(cr.center().x, cr.bottom() - 8.0),
                                    Align2::CENTER_BOTTOM,
                                    hx,
                                    FontId::monospace(9.0),
                                    Color32::WHITE,
                                    (cw - 4.0).max(0.0),
                                );
                            }
                        }
                    }
                }
                p.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, Color32::from_white_alpha(28)), StrokeKind::Inside);
            }
            "link" => {
                p.rect_filled(rect, 5.0, ELEVATED_BG);
                let cp = p.with_clip_rect(rect.intersect(p.clip_rect()));
                let max_w = (rect.width() - 20.0).max(0.0);
                let dom = extract_domain(item.source_url.as_deref().unwrap_or(""));
                paint_text_truncated(&cp, rect.min + vec2(10.0, 10.0), Align2::LEFT_TOP, &dom, FontId::monospace(10.0), ACCENT_BRIGHT, max_w);
                paint_text_truncated(
                    &cp,
                    rect.min + vec2(10.0, 28.0),
                    Align2::LEFT_TOP,
                    item.title.as_deref().unwrap_or("Web Reference"),
                    FontId::proportional(13.0),
                    TEXT_PRI,
                    max_w,
                );
                if let Some(ref t) = item.text {
                    let g = cp.layout(t.into(), FontId::proportional(11.0), TEXT_SEC, max_w.max(20.0));
                    cp.galley(rect.min + vec2(10.0, 50.0), g, TEXT_SEC);
                }
                p.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, Color32::from_white_alpha(28)), StrokeKind::Inside);
            }
            "separator" => {
                let col = parse_hex(item.color.as_deref().unwrap_or("#6B6B7A")).unwrap_or(Color32::from_gray(110));
                let thick = item.thickness.unwrap_or(1.5) * self.vp.zoom.clamp(0.7, 2.0);
                let a = pos2(
                    rect.left() + item.x1.unwrap_or(0.0) * rect.width(),
                    rect.top() + item.y1.unwrap_or(0.5) * rect.height(),
                );
                let b = pos2(
                    rect.left() + item.x2.unwrap_or(1.0) * rect.width(),
                    rect.top() + item.y2.unwrap_or(0.5) * rect.height(),
                );
                p.line_segment([a, b], Stroke::new(thick, col));
            }
            "shape" => {
                let fill = parse_hex(item.fill.as_deref().unwrap_or("#3892BA14"))
                    .unwrap_or(ACCENT.gamma_multiply(0.08));
                let stroke_c = parse_hex(item.stroke.as_deref().unwrap_or("#3892BA")).unwrap_or(ACCENT);
                let sw = item.stroke_width.unwrap_or(1.5);
                if item.shape_kind.as_deref() == Some("circle") {
                    let rx = rect.width() * 0.5;
                    let ry = rect.height() * 0.5;
                    let pts: Vec<Pos2> = (0..48)
                        .map(|i| {
                            let a = i as f32 / 48.0 * std::f32::consts::TAU;
                            pos2(rect.center().x + rx * a.cos(), rect.center().y + ry * a.sin())
                        })
                        .collect();
                    p.add(egui::Shape::convex_polygon(pts, fill, Stroke::new(sw, stroke_c)));
                } else {
                    let rad = item.radius.unwrap_or(6.0);
                    p.rect_filled(rect, rad, fill);
                    p.rect_stroke(rect, rad, Stroke::new(sw, stroke_c), StrokeKind::Inside);
                }
            }
            "arrow" => {
                let col = parse_hex(item.color.as_deref().unwrap_or("#3892BA")).unwrap_or(ACCENT);
                let a = pos2(
                    rect.left() + item.x1.unwrap_or(0.06) * rect.width(),
                    rect.top() + item.y1.unwrap_or(0.88) * rect.height(),
                );
                let b = pos2(
                    rect.left() + item.x2.unwrap_or(0.92) * rect.width(),
                    rect.top() + item.y2.unwrap_or(0.10) * rect.height(),
                );
                paint_arrow(p, a, b, col, 2.5);
            }
            _ => {}
        }

        if item.locked {
            icons::draw(
                p,
                Rect::from_min_size(pos2(rect.right() - 18.0, rect.top() + 5.0), vec2(12.0, 12.0)),
                Icon::Lock,
                WARNING,
            );
        }
        None
    }

    fn paint_sel_box(&self, p: &Painter, item: &BoardItem, selected: bool, handles: bool, light: bool) {
        let pad = 2.0;
        let tl = self.world_to_screen(pos2(item.x, item.y));
        let r = Rect::from_min_size(tl, vec2(item.w * self.vp.zoom, item.h * self.vp.zoom)).expand(pad);
        let rot = item.rotation.to_radians();
        let corners = rotated_rect_corners(r, rot);

        let col = if !selected {
            if light {
                Color32::from_black_alpha(95)
            } else {
                ACCENT.gamma_multiply(0.55)
            }
        } else if item.locked {
            WARNING
        } else {
            ACCENT
        };
        let st = Stroke::new(2.0_f32, col);
        if item.locked && selected {
            for i in 0..4 {
                icons::draw_dashed_line(p, corners[i], corners[(i + 1) % 4], 5.0, 4.0, st);
            }
        } else {
            p.add(egui::Shape::closed_line(corners.to_vec(), st));
        }

        if handles {
            let is_line = item.r#type == "separator" || item.r#type == "arrow";
            // Corners (14px solid circles -> radius 7)
            for c in &corners {
                p.circle_filled(*c, 7.0, ACCENT);
            }
            if !is_line {
                // Edge midpoints (11px solid circles -> radius 5.5)
                for i in 0..4 {
                    let mid = corners[i].lerp(corners[(i + 1) % 4], 0.5);
                    p.circle_filled(mid, 5.5, ACCENT);
                }
            }
        }
    }

    fn paint_draw_preview(&self, p: &Painter, tool: Tool, s: Pos2, c: Pos2, shift: bool) {
        let s1 = self.world_to_screen(s);
        if tool == Tool::Separator || tool == Tool::Arrow {
            let e = constrain_line(s, c, shift, self.vp.zoom);
            let s2 = self.world_to_screen(e);
            if tool == Tool::Arrow {
                paint_arrow(p, s1, s2, ACCENT, 2.5);
            } else {
                p.line_segment([s1, s2], Stroke::new(2.0_f32, Color32::from_gray(165)));
            }
            for pt in [s1, s2] {
                p.circle_filled(pt, 3.5, Color32::WHITE);
                p.circle_stroke(pt, 3.5, Stroke::new(1.5_f32, ACCENT));
            }
        } else {
            let (mut x2, mut y2) = (c.x, c.y);
            if shift && tool == Tool::Shape {
                let dx = x2 - s.x;
                let dy = y2 - s.y;
                let side = dx.abs().max(dy.abs());
                x2 = s.x + if dx >= 0.0 { side } else { -side };
                y2 = s.y + if dy >= 0.0 { side } else { -side };
            }
            let r = Rect::from_two_pos(s1, self.world_to_screen(pos2(x2, y2)));
            p.rect_filled(r, 4.0, ACCENT.gamma_multiply(0.12));
            if tool == Tool::Section {
                icons::draw_dashed_rect(p, r, 5.0, 4.0, Stroke::new(1.5_f32, ACCENT));
            } else {
                p.rect_stroke(r, 4.0, Stroke::new(1.5_f32, ACCENT), StrokeKind::Inside);
            }
        }
    }

    fn handle_canvas_input(
        &mut self,
        ctx: &egui::Context,
        sorted_idx: &[usize],
        in_canvas: bool,
        space_held: bool,
        custom_rot_cursor: &mut Option<(Pos2, f32)>,
    ) {
        let (ptr_pos, primary_down, middle_down, primary_pressed, primary_released, middle_pressed, double_clicked, secondary_clicked, scroll, raw_scroll, zoom_delta, shift, alt) =
            ctx.input(|i| {
                (
                    i.pointer.hover_pos(),
                    i.pointer.primary_down(),
                    i.pointer.middle_down(),
                    i.pointer.primary_pressed(),
                    i.pointer.primary_released(),
                    i.pointer.button_pressed(egui::PointerButton::Middle),
                    i.pointer.button_double_clicked(egui::PointerButton::Primary),
                    i.pointer.secondary_clicked(),
                    i.smooth_scroll_delta,
                    i.raw_scroll_delta,
                    i.zoom_delta(),
                    i.modifiers.shift,
                    i.modifiers.alt,
                )
            });
        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);

        // Zoom (egui 0.31 routes Ctrl+scroll & trackpad pinch into zoom_delta!) / Pan with wheel
        if in_canvas {
            if let Some(p) = ptr_pos {
                if (zoom_delta - 1.0).abs() > 0.001 {
                    self.zoom_at(p, zoom_delta);
                } else if ctrl && raw_scroll.y.abs() > 0.01 {
                    let factor = (raw_scroll.y * 0.0028).exp();
                    self.zoom_at(p, factor);
                } else if scroll.x.abs() > 0.01 || scroll.y.abs() > 0.01 {
                    self.vp_target = None;
                    if shift && scroll.x.abs() < 0.01 {
                        self.vp.x += scroll.y;
                    } else {
                        self.vp.x += scroll.x;
                        self.vp.y += scroll.y;
                    }
                    self.sync_vp_to_board();
                    self.schedule_save();
                    self.poke_fps();
                }
            }
        }

        // Right-click context menu
        if in_canvas && secondary_clicked {
            if let Some(pos) = ptr_pos {
                let hit = hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos))
                    .map(|i| i.id.clone());
                if let Some(ref hid) = hit {
                    if !self.selected.contains(hid) {
                        self.selected = vec![hid.clone()];
                    }
                }
                self.popup_opened_at = Instant::now();
                self.popup = Some(Popup::ContextMenu {
                    pos,
                    item_id: hit,
                    world_pt: self.screen_to_world(pos),
                });
            }
        }

        // Double-click image -> Lightbox, text/sticky/section -> inline edit, swatch -> copy HEX, link -> open
        if in_canvas && double_clicked {
            if let Some(pos) = ptr_pos {
                if let Some(hit) = hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos)).cloned() {
                    match hit.r#type.as_str() {
                        "image" => {
                            self.lightbox = Some(Lightbox {
                                item_id: hit.id.clone(),
                                compare: false,
                            });
                            if let Some(ref aid) = hit.asset_id {
                                self.request_full_image(aid);
                            }
                        }
                        "heading" | "text" | "sticky" | "section" if !hit.locked => {
                            self.editing_id = Some(hit.id.clone());
                            self.editing_buf = if hit.r#type == "section" {
                                hit.title.clone().unwrap_or_default()
                            } else {
                                hit.text.clone().unwrap_or_default()
                            };
                        }
                        "swatch" => {
                            if let Some(ref hx) = hit.hex {
                                self.copy_text(hx, &format!("Copied {hx}"));
                            }
                        }
                        "link" => {
                            if let Some(ref u) = hit.source_url {
                                let _ = open::that(u);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // Hit-test resize handles / outer rotation ring on single selected unlocked item
        let mut hover_handle: Option<(String, Handle)> = None;
        let mut hover_rot: Option<(String, f32, f32)> = None; // (id, side_base_angle, item_rot)
        if self.interaction.is_none() && in_canvas && self.selected.len() == 1 && self.editing_id.is_none() {
            if let Some(pos) = ptr_pos {
                if let Some(it) = self.active_board().items.iter().find(|i| i.id == self.selected[0]) {
                    if !it.locked {
                        let tl = self.world_to_screen(pos2(it.x, it.y));
                        let r = Rect::from_min_size(tl, vec2(it.w * self.vp.zoom, it.h * self.vp.zoom)).expand(2.0);
                        let is_line = it.r#type == "separator" || it.r#type == "arrow";
                        if let Some(h) = hit_resize_handle(r, it.rotation, pos, is_line) {
                            hover_handle = Some((it.id.clone(), h));
                        } else if !is_line {
                            if let Some(base_ang) = hit_rotate_zone(r, it.rotation, pos) {
                                hover_rot = Some((it.id.clone(), base_ang, it.rotation));
                            }
                        }
                    }
                }
            }
        }

        // Cursor feedback when idle
        if self.interaction.is_none() && in_canvas {
            if space_held || (self.workspace == Workspace::Moodboard && self.tool == Tool::Pan) {
                ctx.set_cursor_icon(CursorIcon::Grab);
            } else if self.workspace == Workspace::Moodboard && self.tool != Tool::Select {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            } else if let Some((_, h)) = hover_handle {
                if let Some(it) = self.active_board().items.iter().find(|i| i.id == self.selected[0]) {
                    ctx.set_cursor_icon(h.resize_cursor(it.rotation));
                }
            } else if let Some((_, base_ang, item_rot)) = hover_rot {
                if let Some(pos) = ptr_pos {
                    *custom_rot_cursor = Some((pos, base_ang + item_rot));
                }
            }
        }

        // Hover item tracking
        if self.interaction.is_none() && in_canvas {
            self.hovered_id = ptr_pos
                .and_then(|pos| hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos)))
                .map(|i| i.id.clone());
        } else if !in_canvas {
            self.hovered_id = None;
        }

        // Start interaction
        if in_canvas && (primary_pressed || middle_pressed) {
            self.popup = None;
            if let Some(pos) = ptr_pos {
                if middle_pressed || space_held || (self.workspace == Workspace::Moodboard && self.tool == Tool::Pan) {
                    self.vp_target = None;
                    self.interaction = Some(Interaction::Pan {
                        start_screen: pos,
                        orig_vp: (self.vp.x, self.vp.y),
                    });
                } else if primary_pressed {
                    if let Some((id, base_ang, orig_rot)) = hover_rot {
                        if let Some(it) = self.active_board().items.iter().find(|i| i.id == id).cloned() {
                            let c = self.world_to_screen(pos2(it.x + it.w * 0.5, it.y + it.h * 0.5));
                            self.push_undo();
                            self.interaction = Some(Interaction::Rotate {
                                item_id: id,
                                side_base_angle: base_ang,
                                center_screen: c,
                                start_angle: (pos.y - c.y).atan2(pos.x - c.x),
                                orig_rot,
                            });
                        }
                    } else if let Some((id, handle)) = hover_handle {
                        if let Some(it) = self.active_board().items.iter().find(|i| i.id == id).cloned() {
                            self.push_undo();
                            self.interaction = Some(Interaction::Resize {
                                handle,
                                item_id: id,
                                start_world: self.screen_to_world(pos),
                                orig: (it.x, it.y, it.w, it.h, it.rotation),
                                aspect: it.w / it.h.max(1.0),
                                keep_aspect: it.r#type == "image",
                            });
                        }
                    } else if self.workspace == Workspace::Moodboard && self.tool != Tool::Select {
                        let sw = self.screen_to_world(pos);
                        self.interaction = Some(Interaction::Draw {
                            tool: self.tool,
                            start_world: sw,
                            cur_world: sw,
                            start_screen: pos,
                        });
                    } else if let Some(hit_id) = hit_test_top_idx(&self.active_board().items, sorted_idx, self.screen_to_world(pos)).map(|i| i.id.clone()) {
                        if shift {
                            if let Some(pos_i) = self.selected.iter().position(|s| s == &hit_id) {
                                self.selected.remove(pos_i);
                            } else {
                                self.selected.push(hit_id.clone());
                            }
                        } else if !self.selected.contains(&hit_id) {
                            self.selected = vec![hit_id.clone()];
                        }
                        let sel_set: HashSet<String> = self.selected.iter().cloned().collect();
                        let drag_items: Vec<DragItem> = self
                            .active_board()
                            .items
                            .iter()
                            .filter(|i| sel_set.contains(&i.id) && !i.locked)
                            .map(|i| DragItem {
                                id: i.id.clone(),
                                orig_x: i.x,
                                orig_y: i.y,
                                w: i.w,
                                h: i.h,
                            })
                            .collect();
                        if !drag_items.is_empty() {
                            let others: Vec<Rect> = self
                                .active_board()
                                .items
                                .iter()
                                .filter(|i| !sel_set.contains(&i.id))
                                .map(|i| Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h)))
                                .collect();
                            self.interaction = Some(Interaction::Drag {
                                start_world: self.screen_to_world(pos),
                                moved: false,
                                items: drag_items,
                                others,
                            });
                        }
                    } else {
                        if !shift {
                            self.selected.clear();
                        }
                        self.interaction = Some(Interaction::Marquee {
                            start_screen: pos,
                            start_world: self.screen_to_world(pos),
                        });
                    }
                }
            }
        }

        // Update active interaction (ZERO allocations!)
        if let Some(pos) = ptr_pos {
            let mut active = self.interaction.take();
            match &mut active {
                Some(Interaction::Pan { start_screen, orig_vp }) => {
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                    self.vp.x = orig_vp.0 + (pos.x - start_screen.x);
                    self.vp.y = orig_vp.1 + (pos.y - start_screen.y);
                    self.poke_fps();
                }
                Some(Interaction::Drag {
                    start_world,
                    moved,
                    items,
                    others,
                }) => {
                    let cur = self.screen_to_world(pos);
                    let mut dx = cur.x - start_world.x;
                    let mut dy = cur.y - start_world.y;
                    if !*moved && (dx * dx + dy * dy) > 4.0 {
                        *moved = true;
                        self.push_undo();
                    }
                    if *moved {
                        self.poke_fps();
                        self.snap_guides.clear();
                        if self.state.settings.snap_enabled && !others.is_empty() && !alt {
                            let (mut min_x, mut min_y, mut max_x, mut max_y) =
                                (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
                            for it in items.iter() {
                                min_x = min_x.min(it.orig_x + dx);
                                min_y = min_y.min(it.orig_y + dy);
                                max_x = max_x.max(it.orig_x + dx + it.w);
                                max_y = max_y.max(it.orig_y + dy + it.h);
                            }
                            let (sdx, sdy, guides) = compute_snap(
                                Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y)),
                                others,
                                7.0 / self.vp.zoom,
                            );
                            dx += sdx;
                            dy += sdy;
                            self.snap_guides = guides;
                        }
                        let rx = dx.round();
                        let ry = dy.round();
                        let b = self.active_board_mut();
                        for di in items.iter() {
                            if let Some(it) = b.items.iter_mut().find(|x| x.id == di.id) {
                                it.x = di.orig_x + rx;
                                it.y = di.orig_y + ry;
                            }
                        }
                    }
                }
                Some(Interaction::Rotate {
                    item_id,
                    side_base_angle,
                    center_screen,
                    start_angle,
                    orig_rot,
                }) => {
                    self.poke_fps();
                    let cur_ang = (pos.y - center_screen.y).atan2(pos.x - center_screen.x);
                    let mut raw = *orig_rot + (cur_ang - *start_angle).to_degrees();
                    if shift {
                        raw = (raw / 15.0).round() * 15.0;
                    } else {
                        let norm = normalize_angle(raw);
                        for snap in [-180.0_f32, -90.0, 0.0, 90.0, 180.0] {
                            if (norm - snap).abs() <= 3.0 {
                                raw = snap;
                                break;
                            }
                        }
                    }
                    let deg = normalize_angle(raw);
                    if let Some(it) = self.active_board_mut().items.iter_mut().find(|x| &x.id == item_id) {
                        it.rotation = deg;
                    }
                    *custom_rot_cursor = Some((pos, *side_base_angle + deg));
                }
                Some(Interaction::Resize {
                    handle,
                    item_id,
                    start_world,
                    orig,
                    aspect,
                    keep_aspect,
                }) => {
                    self.poke_fps();
                    let cur = self.screen_to_world(pos);
                    let dx = cur.x - start_world.x;
                    let dy = cur.y - start_world.y;
                    let (ox, oy, ow, oh, orot) = *orig;
                    let (sin, cos) = orot.to_radians().sin_cos();
                    let ldx = dx * cos + dy * sin;
                    let ldy = -dx * sin + dy * cos;
                    let (sx, sy) = handle.sx_sy();
                    let (min_w, min_h) = (32.0_f32, 24.0_f32);
                    let lock = if *keep_aspect { !shift } else { shift };

                    let mut nw = if sx != 0.0 { (ow + sx * ldx).max(min_w) } else { ow };
                    let mut nh = if sy != 0.0 { (oh + sy * ldy).max(min_h) } else { oh };
                    if lock {
                        if sx == 0.0 {
                            nw = (nh * *aspect).max(min_w);
                            nh = nw / *aspect;
                        } else if sy == 0.0 {
                            nh = (nw / *aspect).max(min_h);
                            nw = nh * *aspect;
                        } else {
                            let s = (nw / ow).max(nh / oh).max(min_w / ow).max(min_h / oh);
                            nw = ow * s;
                            nh = oh * s;
                        }
                    }
                    let dlx = sx * (nw - ow) * 0.5;
                    let dly = sy * (nh - oh) * 0.5;
                    let ncx = (ox + ow * 0.5) + dlx * cos - dly * sin;
                    let ncy = (oy + oh * 0.5) + dlx * sin + dly * cos;
                    if let Some(it) = self.active_board_mut().items.iter_mut().find(|x| &x.id == item_id) {
                        it.x = (ncx - nw * 0.5).round();
                        it.y = (ncy - nh * 0.5).round();
                        it.w = nw.round();
                        it.h = nh.round();
                    }
                    ctx.set_cursor_icon(handle.resize_cursor(orot));
                }
                Some(Interaction::Draw { cur_world, .. }) => {
                    *cur_world = self.screen_to_world(pos);
                }
                Some(Interaction::Marquee { .. }) => {}
                None => {}
            }
            self.interaction = active;
        }

        // Release interaction
        let pan_released = !primary_down && !middle_down && matches!(self.interaction, Some(Interaction::Pan { .. }));
        if pan_released || primary_released || (!primary_down && matches!(self.interaction, Some(Interaction::Drag { .. } | Interaction::Resize { .. } | Interaction::Rotate { .. } | Interaction::Draw { .. } | Interaction::Marquee { .. }))) {
            if let Some(done) = self.interaction.take() {
                self.snap_guides.clear();
                match done {
                    Interaction::Pan { .. } => {
                        self.sync_vp_to_board();
                        self.schedule_save();
                    }
                    Interaction::Drag { moved, .. } if moved => {
                        self.schedule_save();
                    }
                    Interaction::Resize { .. } | Interaction::Rotate { .. } => {
                        self.schedule_save();
                    }
                    Interaction::Draw {
                        tool,
                        start_world,
                        cur_world,
                        start_screen,
                    } => {
                        let dist = ptr_pos
                            .map(|p| (p - start_screen).length())
                            .unwrap_or(0.0);
                        if dist >= 10.0 {
                            self.create_tool_item_from_drag(tool, start_world, cur_world, shift);
                        } else {
                            self.create_tool_item_at(tool, start_world);
                        }
                    }
                    Interaction::Marquee { start_world, .. } => {
                        if let Some(p) = ptr_pos {
                            let end_w = self.screen_to_world(p);
                            let box_r = Rect::from_two_pos(start_world, end_w);
                            if box_r.width() > 4.0 || box_r.height() > 4.0 {
                                let hits: Vec<String> = self
                                    .active_board()
                                    .items
                                    .iter()
                                    .filter(|i| box_r.intersects(Rect::from_min_size(pos2(i.x, i.y), vec2(i.w, i.h))))
                                    .map(|i| i.id.clone())
                                    .collect();
                                if shift {
                                    for h in hits {
                                        if !self.selected.contains(&h) {
                                            self.selected.push(h);
                                        }
                                    }
                                } else {
                                    self.selected = hits;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn draw_empty_state(&mut self, ctx: &egui::Context, light: bool) {
        let r = Rect::from_center_size(self.canvas_rect.center(), vec2(320.0, 140.0));
        let layer = LayerId::new(Order::Middle, Id::new("empty_state"));
        let mut ui = egui::Ui::new(
            ctx.clone(),
            Id::new("empty_state_ui"),
            egui::UiBuilder::new().max_rect(r).layer_id(layer),
        );
        ui.vertical_centered(|ui| {
            let tcol = if light { Color32::from_gray(45) } else { TEXT_SEC };
            let scol = if light { Color32::from_gray(90) } else { TEXT_MUTED };
            let title = if self.workspace == Workspace::Moodboard {
                "Start composing your moodboard"
            } else {
                "Drop references onto your canvas"
            };
            ui.label(egui::RichText::new(title).size(14.0).color(tcol));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Drag images from Explorer, paste screenshots, or click Import.")
                    .size(11.5)
                    .color(scol),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(42.0);
                if ui.add(egui::Button::new("Import Images").fill(ACCENT)).clicked() {
                    let c = self.viewport_center_world();
                    self.open_file_picker(c);
                }
                if ui.button("Add URL").clicked() {
                    let c = self.viewport_center_world();
                    self.modal = Some(Modal::AddUrl {
                        is_image: true,
                        url: String::new(),
                        title: String::new(),
                        note: String::new(),
                        anchor: c,
                    });
                }
            });
        });
    }

    fn draw_context_bar(&mut self, ctx: &egui::Context, top_pad: f32) {
        let show = !self.selected.is_empty() && self.modal.is_none() && self.lightbox.is_none();
        let alpha = ctx.animate_bool_with_time_and_easing(
            Id::new("ctx_bar_anim"),
            show,
            0.14,
            egui::emath::easing::cubic_out,
        );
        if !show || alpha <= 0.01 {
            self.context_bar_rect = Rect::NOTHING;
            return;
        }
        let n = self.selected.len();
        let all_locked = self
            .active_board()
            .items
            .iter()
            .filter(|i| self.selected.contains(&i.id))
            .all(|i| i.locked);
        let has_group = self
            .active_board()
            .items
            .iter()
            .any(|i| self.selected.contains(&i.id) && i.group_id.is_some());
        let single_item = if n == 1 {
            self.active_board()
                .items
                .iter()
                .find(|i| i.id == self.selected[0])
                .cloned()
        } else {
            None
        };

        let sr = ctx.screen_rect();
        let enter_dy = (1.0 - alpha) * -5.0;
        let bar_sz = if self.context_bar_rect.width() > 20.0 {
            self.context_bar_rect.size()
        } else {
            vec2(300.0, 34.0)
        };
        let min_x = sr.left() + 6.0;
        let max_x = (sr.right() - bar_sz.x - 6.0).max(min_x);
        let min_y = if self.state.settings.pin_topbar {
            TOPBAR_H + 4.0
        } else {
            sr.top() + 6.0
        };
        let max_y = (sr.bottom() - bar_sz.y - 6.0).max(min_y);

        let bar_pos = if let Some(saved) = self.context_bar_pos {
            pos2(saved.x.clamp(min_x, max_x), saved.y.clamp(min_y, max_y))
        } else {
            let def_x = (self.canvas_rect.center().x - bar_sz.x * 0.5).clamp(min_x, max_x);
            let def_y = (self.canvas_rect.top() + 10.0 + top_pad).clamp(min_y, max_y);
            pos2(def_x, def_y)
        };

        let area_resp = egui::Area::new(Id::new("context_bar_area"))
            .order(Order::Foreground)
            .fixed_pos(pos2(bar_pos.x, bar_pos.y + enter_dy))
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                egui::Frame::NONE
                    .fill(ELEVATED_BG)
                    .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(28)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(5, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;

                            // Vertical dotted drag grip (stays exactly where dropped, double-click to reset)
                            let (grip_r, grip_resp) = ui.allocate_exact_size(vec2(12.0, 26.0), Sense::click_and_drag());
                            let grip_resp = grip_resp.on_hover_text("Drag to move bar (double-click to reset)");
                            if grip_resp.hovered() || grip_resp.dragged() {
                                ui.ctx().set_cursor_icon(if grip_resp.dragged() {
                                    CursorIcon::Grabbing
                                } else {
                                    CursorIcon::Grab
                                });
                            }
                            if grip_resp.dragged() {
                                let origin = self.context_bar_pos.unwrap_or(self.context_bar_rect.min);
                                let d = grip_resp.drag_delta();
                                self.context_bar_pos = Some(pos2(
                                    (origin.x + d.x).clamp(min_x, max_x),
                                    (origin.y + d.y).clamp(min_y, max_y),
                                ));
                            }
                            if grip_resp.double_clicked() {
                                self.context_bar_pos = None;
                            }
                            let grip_col = if grip_resp.hovered() || grip_resp.dragged() {
                                TEXT_PRI
                            } else {
                                TEXT_MUTED
                            };
                            for row in 0..5 {
                                let gy = grip_r.center().y - 8.0 + row as f32 * 4.0;
                                let bar = Rect::from_center_size(pos2(grip_r.center().x, gy), vec2(4.0, 1.8));
                                ui.painter().rect_filled(bar, 1.0, grip_col);
                            }

                            if n >= 2 {
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(format!("{n}"))
                                        .size(10.5)
                                        .strong()
                                        .color(TEXT_SEC),
                                );
                                ui.add_space(2.0);
                            }
                            ctx_sep(ui);

                            if let Some(ref it) = single_item {
                                if it.r#type == "image" {
                                    if ui_icon_btn(ui, Icon::Maximize, 14.0, 26.0, false, false, "Focus / Compare View").clicked() {
                                        self.lightbox = Some(Lightbox { item_id: it.id.clone(), compare: false });
                                        if let Some(ref aid) = it.asset_id {
                                            self.request_full_image(aid);
                                        }
                                    }
                                    let is_cover = it.fit.as_deref() == Some("cover");
                                    if ui_icon_btn(
                                        ui,
                                        Icon::Fit,
                                        14.0,
                                        26.0,
                                        is_cover,
                                        false,
                                        if is_cover { "Switch to Fit" } else { "Switch to Fill" },
                                    )
                                    .clicked()
                                    {
                                        self.push_undo();
                                        if let Some(s) = self.active_board_mut().items.iter_mut().find(|x| x.id == it.id) {
                                            s.fit = Some(if is_cover { "contain" } else { "cover" }.into());
                                        }
                                        self.schedule_save();
                                    }
                                    if ui_icon_btn(ui, Icon::Palette, 14.0, 26.0, false, false, "Extract Colour Palette").clicked() {
                                        if let Some(ref aid) = it.asset_id {
                                            self.request_extract_palette(aid, Some(it.id.clone()));
                                        }
                                    }
                                    ctx_sep(ui);
                                } else if it.r#type == "swatch" {
                                    if let Some(ref hx) = it.hex {
                                        if ui_icon_btn(ui, Icon::Copy, 14.0, 26.0, false, false, &format!("Copy HEX ({hx})")).clicked() {
                                            self.copy_text(hx, &format!("Copied {hx}"));
                                        }
                                        ctx_sep(ui);
                                    }
                                } else if it.r#type == "link" {
                                    if let Some(ref u) = it.source_url {
                                        if ui_icon_btn(ui, Icon::Link, 14.0, 26.0, false, false, "Open URL in Browser").clicked() {
                                            let _ = open::that(u);
                                        }
                                        ctx_sep(ui);
                                    }
                                }
                            }

                            if n >= 2 {
                                if ui_icon_btn(ui, Icon::AlignLeft, 14.0, 26.0, false, false, "Align Left").clicked() { self.align_selected("left"); }
                                if ui_icon_btn(ui, Icon::AlignCenterH, 14.0, 26.0, false, false, "Align Center").clicked() { self.align_selected("centerH"); }
                                if ui_icon_btn(ui, Icon::AlignRight, 14.0, 26.0, false, false, "Align Right").clicked() { self.align_selected("right"); }
                                if ui_icon_btn(ui, Icon::AlignTop, 14.0, 26.0, false, false, "Align Top").clicked() { self.align_selected("top"); }
                                if ui_icon_btn(ui, Icon::AlignCenterV, 14.0, 26.0, false, false, "Align Middle").clicked() { self.align_selected("centerV"); }
                                if ui_icon_btn(ui, Icon::AlignBottom, 14.0, 26.0, false, false, "Align Bottom").clicked() { self.align_selected("bottom"); }
                                if n >= 3 {
                                    if ui_icon_btn(ui, Icon::DistH, 14.0, 26.0, false, false, "Distribute Horizontally").clicked() { self.distribute_selected(true); }
                                    if ui_icon_btn(ui, Icon::DistV, 14.0, 26.0, false, false, "Distribute Vertically").clicked() { self.distribute_selected(false); }
                                }
                                ctx_sep(ui);
                                if ui_icon_btn(ui, Icon::Group, 14.0, 26.0, false, false, "Group Selected").clicked() { self.group_selected(); }
                            }
                            if has_group {
                                if ui_icon_btn(ui, Icon::Ungroup, 14.0, 26.0, false, false, "Ungroup").clicked() { self.ungroup_selected(); }
                            }

                            if ui_icon_btn(ui, Icon::BringFront, 14.0, 26.0, false, false, "Bring to Front").clicked() { self.reorder_selected("front"); }
                            if ui_icon_btn(ui, Icon::SendBack, 14.0, 26.0, false, false, "Send to Back").clicked() { self.reorder_selected("back"); }
                            if ui_icon_btn(ui, Icon::RotateCcw, 14.0, 26.0, false, false, "Rotate 90° CCW (Shift+R)").clicked() { self.rotate_selected(-90.0); }
                            if ui_icon_btn(ui, Icon::RotateCw, 14.0, 26.0, false, false, "Rotate 90° CW (R)").clicked() { self.rotate_selected(90.0); }
                            if ui_icon_btn(ui, Icon::Copy, 14.0, 26.0, false, false, "Duplicate (Ctrl+D)").clicked() { self.duplicate_selected(); }
                            if ui_icon_btn(
                                ui,
                                if all_locked { Icon::Unlock } else { Icon::Lock },
                                14.0,
                                26.0,
                                all_locked,
                                false,
                                if all_locked { "Unlock" } else { "Lock" },
                            )
                            .clicked()
                            {
                                self.toggle_lock_selected();
                            }
                            ctx_sep(ui);
                            if ui_icon_btn(ui, Icon::Trash, 14.0, 26.0, false, true, "Delete (Del)").clicked() {
                                self.delete_selected();
                            }
                        });
                    });
            });
        self.context_bar_rect = area_resp.response.rect;
    }

    fn draw_bottom_huds(&mut self, ctx: &egui::Context) {
        let light = is_light_bg(&self.active_board().background);
        let fg = if light { Color32::from_gray(42) } else { TEXT_SEC };
        let fg_hi = if light { Color32::from_gray(16) } else { TEXT_PRI };
        let layer = LayerId::new(Order::Foreground, Id::new("bottom_huds"));

        // Bottom-left FPS pill (smooth fade, auto-hides on idle, click to pin continuous)
        let fps_zone = Rect::from_min_size(pos2(self.canvas_rect.left() + 8.0, self.canvas_rect.bottom() - 30.0), vec2(74.0, 22.0));
        let ptr = ctx.input(|i| i.pointer.hover_pos());
        let hovering_fps = ptr.map(|pt| fps_zone.expand(6.0).contains(pt)).unwrap_or(false);
        let active_fps = self.fps_pinned || Instant::now() < self.fps_active_until || hovering_fps;
        let fps_alpha = ctx.animate_bool_with_time_and_easing(
            Id::new("fps_hud_anim"),
            active_fps,
            0.16,
            egui::emath::easing::sin_in_out,
        );
        self.fps_hud_rect = if active_fps { fps_zone } else { Rect::NOTHING };
        if fps_alpha > 0.01 {
            egui::Area::new(Id::new("fps_hud_area"))
                .order(Order::Foreground)
                .fixed_pos(fps_zone.min)
                .constrain(false)
                .show(ctx, |ui| {
                    ui.set_opacity(fps_alpha);
                    let (r, resp) = ui.allocate_exact_size(fps_zone.size(), Sense::click());
                    let resp = resp.on_hover_text("Click to pin live FPS counter");
                    let p = ui.painter();
                    if resp.hovered() {
                        p.rect_filled(r, 4.0, Color32::from_white_alpha(18));
                    }
                    let dot_col = if self.fps_display >= 50.0 {
                        SUCCESS
                    } else if self.fps_display >= 30.0 {
                        WARNING
                    } else {
                        DANGER
                    };
                    p.circle_filled(pos2(r.left() + 8.0, r.center().y), 2.5, dot_col);
                    let txt = if self.fps_display > 0.0 {
                        format!("{} FPS", self.fps_display.round() as i32)
                    } else {
                        "-- FPS".into()
                    };
                    p.text(pos2(r.left() + 15.0, r.center().y), Align2::LEFT_CENTER, txt, FontId::monospace(10.0), dot_col);
                    if resp.clicked() {
                        self.fps_pinned = !self.fps_pinned;
                        self.show_toast(if self.fps_pinned { "Live FPS monitor pinned ON" } else { "FPS monitor auto-hide" }, false);
                    }
                });
        }

        // Bottom-right Zoom HUD (smooth fade on hover like PureRef)
        let zoom_r = Rect::from_min_size(pos2(self.canvas_rect.right() - 190.0, self.canvas_rect.bottom() - 36.0), vec2(174.0, 28.0));
        let show_zoom = ptr.map(|pt| zoom_r.expand(18.0).contains(pt)).unwrap_or(false);
        let zoom_alpha = ctx.animate_bool_with_time_and_easing(
            Id::new("zoom_hud_anim"),
            show_zoom,
            0.16,
            egui::emath::easing::sin_in_out,
        );
        self.zoom_hud_rect = if show_zoom { zoom_r } else { Rect::NOTHING };
        if zoom_alpha > 0.01 {
            egui::Area::new(Id::new("zoom_hud_area"))
                .order(Order::Foreground)
                .fixed_pos(zoom_r.min)
                .constrain(false)
                .show(ctx, |ui| {
                    ui.set_opacity(zoom_alpha);
                    let (zr, _) = ui.allocate_exact_size(zoom_r.size(), Sense::hover());
                    let p = ui.painter().clone();
                    p.rect_filled(zr, 6.0, if light { Color32::from_rgba_unmultiplied(245, 245, 248, 225) } else { Color32::from_rgba_unmultiplied(34, 34, 34, 232) });
                    p.rect_stroke(zr, 6.0, Stroke::new(1.0_f32, Color32::from_white_alpha(20)), StrokeKind::Inside);
                    let mut x = zr.left() + 4.0;
                    let cy = zr.center().y;

                    let out_r = Rect::from_center_size(pos2(x + 13.0, cy), vec2(26.0, 22.0));
                    let out_resp = ui.interact(out_r, Id::new("z_out"), Sense::click()).on_hover_text("Zoom Out (-)");
                    if out_resp.hovered() { p.rect_filled(out_r, 4.0, Color32::from_white_alpha(18)); }
                    icons::draw(&p, Rect::from_center_size(out_r.center(), vec2(14.0, 14.0)), Icon::Minus, if out_resp.hovered() { fg_hi } else { fg });
                    if out_resp.clicked() { let c = self.canvas_rect.center(); self.zoom_at(c, 1.0 / 1.2); }
                    x += 27.0;

                    let pct_r = Rect::from_center_size(pos2(x + 22.0, cy), vec2(44.0, 22.0));
                    let pct_resp = ui.interact(pct_r, Id::new("z_pct"), Sense::click()).on_hover_text("Reset Zoom (100%)");
                    if pct_resp.hovered() { p.rect_filled(pct_r, 4.0, Color32::from_white_alpha(18)); }
                    p.text(pct_r.center(), Align2::CENTER_CENTER, format!("{}%", (self.vp.zoom * 100.0).round() as i32), FontId::monospace(11.0), fg_hi);
                    if pct_resp.clicked() { self.reset_zoom(); }
                    x += 45.0;

                    let in_r = Rect::from_center_size(pos2(x + 13.0, cy), vec2(26.0, 22.0));
                    let in_resp = ui.interact(in_r, Id::new("z_in"), Sense::click()).on_hover_text("Zoom In (+)");
                    if in_resp.hovered() { p.rect_filled(in_r, 4.0, Color32::from_white_alpha(18)); }
                    icons::draw(&p, Rect::from_center_size(in_r.center(), vec2(14.0, 14.0)), Icon::Plus, if in_resp.hovered() { fg_hi } else { fg });
                    if in_resp.clicked() { let c = self.canvas_rect.center(); self.zoom_at(c, 1.2); }
                    x += 31.0;

                    p.line_segment([pos2(x, cy - 7.0), pos2(x, cy + 7.0)], Stroke::new(1.0_f32, Color32::from_white_alpha(30)));
                    x += 5.0;

                    let fit_r = Rect::from_center_size(pos2(x + 13.0, cy), vec2(26.0, 22.0));
                    let fit_resp = ui.interact(fit_r, Id::new("z_fit"), Sense::click()).on_hover_text("Fit All (F)");
                    if fit_resp.hovered() { p.rect_filled(fit_r, 4.0, Color32::from_white_alpha(18)); }
                    icons::draw(&p, Rect::from_center_size(fit_r.center(), vec2(14.0, 14.0)), Icon::Fit, if fit_resp.hovered() { fg_hi } else { fg });
                    if fit_resp.clicked() { self.fit_all(); }
                    x += 27.0;

                    let sel_r = Rect::from_center_size(pos2(x + 13.0, cy), vec2(26.0, 22.0));
                    let sel_resp = ui.interact(sel_r, Id::new("z_sel"), Sense::click()).on_hover_text("Zoom to Selection (Shift+F)");
                    if sel_resp.hovered() { p.rect_filled(sel_r, 4.0, Color32::from_white_alpha(18)); }
                    icons::draw(&p, Rect::from_center_size(sel_r.center(), vec2(14.0, 14.0)), Icon::Target, if sel_resp.hovered() { fg_hi } else { fg });
                    if sel_resp.clicked() { self.fit_selection(); }
                });
        }
        let _ = layer;
    }

    fn draw_import_progress(&mut self, ctx: &egui::Context) {
        if let Some(hide_at) = self.import_hide_at {
            if Instant::now() >= hide_at {
                self.import_active = false;
                self.import_hide_at = None;
            }
        }
        if !self.import_active {
            self.import_card_rect = Rect::NOTHING;
            return;
        }
        let r = Rect::from_center_size(
            pos2(self.canvas_rect.center().x, self.canvas_rect.bottom() - 72.0),
            vec2(300.0, 64.0),
        );
        self.import_card_rect = r;
        egui::Area::new(Id::new("import_prog_area"))
            .order(Order::Foreground)
            .fixed_pos(r.min)
            .constrain(false)
            .show(ctx, |ui| {
                let (cr, _) = ui.allocate_exact_size(r.size(), Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(cr, 10.0, ELEVATED_BG);
                p.rect_stroke(cr, 10.0, Stroke::new(1.0_f32, Color32::from_white_alpha(18)), StrokeKind::Inside);
                let title = if self.import_total <= 1 { "Opening image" } else { "Opening images" };
                p.text(pos2(cr.center().x, cr.top() + 18.0), Align2::CENTER_CENTER, title, FontId::proportional(13.0), TEXT_PRI);

                let track = Rect::from_min_size(pos2(cr.left() + 16.0, cr.bottom() - 22.0), vec2(cr.width() - 56.0, 8.0));
                p.rect_filled(track, 4.0, Color32::from_rgb(0x0D, 0x0D, 0x0F));
                let frac = if self.import_total > 0 {
                    (self.import_done as f32 / self.import_total as f32).clamp(0.06, 1.0)
                } else {
                    0.06
                };
                let fill = Rect::from_min_size(track.min, vec2(track.width() * frac, track.height()));
                p.rect_filled(fill, 4.0, ACCENT);

                let cancel_r = Rect::from_center_size(pos2(cr.right() - 22.0, track.center().y), vec2(20.0, 20.0));
                let resp = ui.interact(cancel_r, Id::new("imp_cancel"), Sense::click()).on_hover_text("Cancel import");
                if resp.hovered() {
                    p.circle_filled(cancel_r.center(), 10.0, Color32::from_white_alpha(26));
                }
                icons::draw(&p, Rect::from_center_size(cancel_r.center(), vec2(12.0, 12.0)), Icon::X, if resp.hovered() { Color32::WHITE } else { TEXT_SEC });
                if resp.clicked() {
                    self.import_cancel.store(true, Ordering::Relaxed);
                }
            });
    }

    fn draw_popups(&mut self, ctx: &egui::Context) {
        let Some(popup) = self.popup.take() else { return };
        let age = (Instant::now() - self.popup_opened_at).as_secs_f32();
        let pop_t = (age / 0.13).clamp(0.0, 1.0);
        let pop_ease = egui::emath::easing::cubic_out(pop_t);
        let pop_dy = (1.0 - pop_ease) * -6.0;
        if pop_t < 1.0 {
            ctx.request_repaint();
        }
        let mut keep = true;
        match popup {
            Popup::BoardMenu => {
                let menu_w = 216.0;
                egui::Area::new(Id::new("board_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos2(10.0, TOPBAR_H + 5.0 + pop_dy))
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            menu_header(ui, "BOARDS");
                            let boards = self.state.boards.clone();
                            for b in &boards {
                                let active = b.id == self.state.active_board_id;
                                let cnt = b.items.len().to_string();
                                if menu_row(ui, menu_w, None, &b.name, Some(&cnt), active, false).clicked() {
                                    self.switch_board(b.id.clone());
                                    keep = false;
                                }
                            }
                            menu_sep(ui);
                            if menu_row(ui, menu_w, Some(Icon::Plus), "New Board…", None, false, false).clicked() {
                                self.modal = Some(Modal::CreateBoard { name: "New Board".into(), preset: 0 });
                                keep = false;
                            }
                            if menu_row(ui, menu_w, Some(Icon::Type), "Rename Current Board…", None, false, false).clicked() {
                                let b = self.active_board();
                                self.modal = Some(Modal::RenameBoard { board_id: b.id.clone(), name: b.name.clone() });
                                keep = false;
                            }
                            if menu_row(ui, menu_w, Some(Icon::Copy), "Duplicate Board", None, false, false).clicked() {
                                let mut dup = self.active_board().clone();
                                dup.id = uid("brd");
                                dup.name = format!("{} Copy", dup.name);
                                dup.created_at = now_ms();
                                dup.updated_at = now_ms();
                                let nid = dup.id.clone();
                                self.state.boards.push(dup);
                                self.switch_board(nid);
                                self.show_toast("Board duplicated", false);
                                keep = false;
                            }
                            if self.state.boards.len() > 1 {
                                menu_sep(ui);
                                if menu_row(ui, menu_w, Some(Icon::Trash), "Delete Current Board", None, false, true).clicked() {
                                    let b = self.active_board();
                                    self.modal = Some(Modal::DeleteBoardConfirm { board_id: b.id.clone(), name: b.name.clone() });
                                    keep = false;
                                }
                            }
                        });
                    });
                let over_top = ctx.input(|i| i.pointer.hover_pos().map(|p| p.y <= TOPBAR_H).unwrap_or(false));
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() && !over_top {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::BoardMenu);
                }
            }
            Popup::AddMenu => {
                let sr = ctx.screen_rect();
                let menu_w = 216.0;
                let compact = sr.width() < 380.0;
                let right_offset = if compact { 170.0 } else { 218.0 };
                let x = (sr.right() - right_offset - menu_w * 0.5).clamp(8.0, (sr.right() - menu_w - 18.0).max(8.0));
                egui::Area::new(Id::new("add_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(pos2(x, TOPBAR_H + 5.0 + pop_dy))
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            let c = self.viewport_center_world();
                            menu_header(ui, "IMPORT REFERENCES");
                            if menu_row(ui, menu_w, Some(Icon::Canvas), "Import Images…", None, false, false).clicked() {
                                self.open_file_picker(c);
                                keep = false;
                            }
                            if menu_row(ui, menu_w, Some(Icon::Copy), "Paste from Clipboard", Some("Ctrl+V"), false, false).clicked() {
                                self.paste_clipboard(c);
                                keep = false;
                            }
                            if menu_row(ui, menu_w, Some(Icon::Link), "Add Image from URL…", None, false, false).clicked() {
                                self.modal = Some(Modal::AddUrl { is_image: true, url: String::new(), title: String::new(), note: String::new(), anchor: c });
                                keep = false;
                            }
                            if menu_row(ui, menu_w, Some(Icon::Link), "Add Website Reference…", None, false, false).clicked() {
                                self.modal = Some(Modal::AddUrl { is_image: false, url: String::new(), title: String::new(), note: String::new(), anchor: c });
                                keep = false;
                            }
                            menu_sep(ui);
                            menu_header(ui, "MOODBOARD ELEMENTS");
                            for (tool, ic, lbl) in [
                                (Tool::Sticky, Icon::Sticky, "Sticky Note"),
                                (Tool::Heading, Icon::Heading, "Heading"),
                                (Tool::Text, Icon::Type, "Text Block"),
                                (Tool::Swatch, Icon::Swatch, "Colour Swatch"),
                                (Tool::Section, Icon::Section, "Section Frame"),
                                (Tool::Separator, Icon::Minus, "Divider Line"),
                            ] {
                                if menu_row(ui, menu_w, Some(ic), lbl, None, false, false).clicked() {
                                    self.workspace = Workspace::Moodboard;
                                    self.create_tool_item_at(tool, pos2(c.0, c.1));
                                    keep = false;
                                }
                            }
                        });
                    });
                let over_top = ctx.input(|i| i.pointer.hover_pos().map(|p| p.y <= TOPBAR_H).unwrap_or(false));
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() && !over_top {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::AddMenu);
                }
            }
            Popup::ContextMenu { pos, item_id, world_pt } => {
                let menu_w = 204.0;
                let clamped = pos2(
                    pos.x.min(ctx.screen_rect().right() - menu_w - 20.0).max(8.0),
                    (pos.y.min(ctx.screen_rect().bottom() - 320.0).max(8.0)) + pop_dy,
                );
                egui::Area::new(Id::new("ctx_menu_area"))
                    .order(Order::Foreground)
                    .fixed_pos(clamped)
                    .show(ctx, |ui| {
                        ui.set_opacity(pop_ease);
                        menu_frame().show(ui, |ui| {
                            ui.set_width(menu_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            if let Some(ref iid) = item_id {
                                let item = self.active_board().items.iter().find(|i| &i.id == iid).cloned();
                                if let Some(it) = item {
                                    if it.r#type == "image" {
                                        if menu_row(ui, menu_w, Some(Icon::Maximize), "Focus / Compare View", None, false, false).clicked() {
                                            self.lightbox = Some(Lightbox { item_id: it.id.clone(), compare: false });
                                            if let Some(ref aid) = it.asset_id { self.request_full_image(aid); }
                                            keep = false;
                                        }
                                        if menu_row(ui, menu_w, Some(Icon::Palette), "Extract Colour Palette", None, false, false).clicked() {
                                            if let Some(ref aid) = it.asset_id { self.request_extract_palette(aid, Some(it.id.clone())); }
                                            keep = false;
                                        }
                                        if menu_row(ui, menu_w, Some(Icon::Fit), "Toggle Fit / Fill", None, false, false).clicked() {
                                            self.push_undo();
                                            if let Some(s) = self.active_board_mut().items.iter_mut().find(|x| x.id == it.id) {
                                                s.fit = Some(if s.fit.as_deref() == Some("cover") { "contain" } else { "cover" }.into());
                                            }
                                            self.schedule_save();
                                            keep = false;
                                        }
                                        menu_sep(ui);
                                    } else if it.r#type == "swatch" {
                                        if let Some(ref hx) = it.hex {
                                            if menu_row(ui, menu_w, Some(Icon::Copy), &format!("Copy HEX ({hx})"), None, false, false).clicked() {
                                                self.copy_text(hx, &format!("Copied {hx}"));
                                                keep = false;
                                            }
                                            menu_sep(ui);
                                        }
                                    } else if it.r#type == "link" {
                                        if let Some(ref u) = it.source_url {
                                            if menu_row(ui, menu_w, Some(Icon::Link), "Open URL in Browser", None, false, false).clicked() {
                                                let _ = open::that(u);
                                                keep = false;
                                            }
                                            menu_sep(ui);
                                        }
                                    }
                                    if menu_row(ui, menu_w, Some(Icon::Copy), "Duplicate", Some("Ctrl+D"), false, false).clicked() { self.duplicate_selected(); keep = false; }
                                    if menu_row(ui, menu_w, Some(if it.locked { Icon::Unlock } else { Icon::Lock }), if it.locked { "Unlock" } else { "Lock" }, None, false, false).clicked() { self.toggle_lock_selected(); keep = false; }
                                    menu_sep(ui);
                                    if menu_row(ui, menu_w, Some(Icon::RotateCw), "Rotate 90° CW", Some("R"), false, false).clicked() { self.rotate_selected(90.0); keep = false; }
                                    if menu_row(ui, menu_w, Some(Icon::RotateCcw), "Rotate 90° CCW", Some("Shift+R"), false, false).clicked() { self.rotate_selected(-90.0); keep = false; }
                                    if it.rotation.abs() > 0.05 {
                                        if menu_row(ui, menu_w, None, "Reset Rotation", None, false, false).clicked() { self.reset_rotation_selected(); keep = false; }
                                    }
                                    menu_sep(ui);
                                    if menu_row(ui, menu_w, Some(Icon::BringFront), "Bring to Front", None, false, false).clicked() { self.reorder_selected("front"); keep = false; }
                                    if menu_row(ui, menu_w, Some(Icon::SendBack), "Send to Back", None, false, false).clicked() { self.reorder_selected("back"); keep = false; }
                                    if self.selected.len() >= 2 {
                                        menu_sep(ui);
                                        if menu_row(ui, menu_w, Some(Icon::Group), "Group Selected", None, false, false).clicked() { self.group_selected(); keep = false; }
                                    }
                                    let others: Vec<(String, String)> = self
                                        .state
                                        .boards
                                        .iter()
                                        .filter(|b| b.id != self.state.active_board_id)
                                        .take(5)
                                        .map(|b| (b.id.clone(), b.name.clone()))
                                        .collect();
                                    if !others.is_empty() {
                                        menu_sep(ui);
                                        menu_header(ui, "MOVE TO BOARD");
                                        for (bid, bname) in others {
                                            if menu_row(ui, menu_w, None, &bname, None, false, false).clicked() {
                                                self.move_selected_to_board(&bid);
                                                keep = false;
                                            }
                                        }
                                    }
                                    menu_sep(ui);
                                    if menu_row(ui, menu_w, Some(Icon::Trash), "Delete", Some("Del"), false, true).clicked() {
                                        self.delete_selected();
                                        keep = false;
                                    }
                                }
                            } else {
                                if menu_row(ui, menu_w, Some(Icon::Canvas), "Import Images…", None, false, false).clicked() { self.open_file_picker((world_pt.x, world_pt.y)); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Copy), "Paste from Clipboard", Some("Ctrl+V"), false, false).clicked() { self.paste_clipboard((world_pt.x, world_pt.y)); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Link), "Add Image URL…", None, false, false).clicked() {
                                    self.modal = Some(Modal::AddUrl { is_image: true, url: String::new(), title: String::new(), note: String::new(), anchor: (world_pt.x, world_pt.y) });
                                    keep = false;
                                }
                                menu_sep(ui);
                                if menu_row(ui, menu_w, Some(Icon::Sticky), "Add Sticky Note", None, false, false).clicked() { self.create_tool_item_at(Tool::Sticky, world_pt); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Type), "Add Text Block", None, false, false).clicked() { self.create_tool_item_at(Tool::Text, world_pt); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Swatch), "Add Colour Swatch", None, false, false).clicked() { self.create_tool_item_at(Tool::Swatch, world_pt); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Section), "Add Section Frame", None, false, false).clicked() { self.create_tool_item_at(Tool::Section, world_pt); keep = false; }
                                menu_sep(ui);
                                if menu_row(ui, menu_w, None, "Select All", Some("Ctrl+A"), false, false).clicked() {
                                    self.selected = self.active_board().items.iter().map(|i| i.id.clone()).collect();
                                    keep = false;
                                }
                                if menu_row(ui, menu_w, Some(Icon::Fit), "Fit All to Screen", Some("F"), false, false).clicked() { self.fit_all(); keep = false; }
                                if menu_row(ui, menu_w, Some(Icon::Target), "Reset Zoom (100%)", None, false, false).clicked() { self.reset_zoom(); keep = false; }
                            }
                        });
                    });
                if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_area() {
                    keep = false;
                }
                if keep {
                    self.popup = Some(Popup::ContextMenu { pos, item_id, world_pt });
                }
            }
        }
    }

    fn draw_modals(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else { return };
        let mut keep = true;
        match &mut modal {
            Modal::CreateBoard { name, preset } => {
                egui::Window::new("New Board").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                    ui.label("Board Name");
                    ui.text_edit_singleline(name);
                    ui.add_space(6.0);
                    ui.label("Preset");
                    egui::ComboBox::from_id_salt("preset_cb")
                        .selected_text(BOARD_PRESETS[*preset].1)
                        .show_ui(ui, |ui| {
                            for (i, (_, lbl, _)) in BOARD_PRESETS.iter().enumerate() {
                                ui.selectable_value(preset, i, *lbl);
                            }
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() { keep = false; }
                        if ui.add(egui::Button::new("Create Board").fill(ACCENT)).clicked() {
                            let (pid, _, col) = BOARD_PRESETS[*preset];
                            let bid = uid("brd");
                            self.state.boards.push(Board {
                                id: bid.clone(),
                                name: if name.trim().is_empty() { "Untitled".into() } else { name.trim().into() },
                                preset: pid.into(),
                                color: col.into(),
                                background: "bg-charcoal".into(),
                                viewport: Viewport::default(),
                                created_at: now_ms(),
                                updated_at: now_ms(),
                                items: Vec::new(),
                            });
                            self.switch_board(bid);
                            self.show_toast("Board created", false);
                            keep = false;
                        }
                    });
                });
            }
            Modal::RenameBoard { board_id, name } => {
                egui::Window::new("Rename Board").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                    ui.text_edit_singleline(name);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() { keep = false; }
                        if ui.add(egui::Button::new("Save").fill(ACCENT)).clicked() {
                            if let Some(b) = self.state.boards.iter_mut().find(|b| &b.id == board_id) {
                                b.name = name.trim().to_string();
                                b.updated_at = now_ms();
                                self.schedule_save();
                            }
                            keep = false;
                        }
                    });
                });
            }
            Modal::DeleteBoardConfirm { board_id, name } => {
                egui::Window::new("Delete Board").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                    ui.label(format!("Delete \"{name}\"? Your saved assets stay safe on disk."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() { keep = false; }
                        if ui.add(egui::Button::new("Delete").fill(DANGER)).clicked() {
                            if self.state.boards.len() > 1 {
                                self.state.boards.retain(|b| &b.id != board_id);
                                let nid = self.state.boards[0].id.clone();
                                self.switch_board(nid);
                                self.show_toast("Board deleted", false);
                            }
                            keep = false;
                        }
                    });
                });
            }
            Modal::AddUrl { is_image, url, title, note, anchor } => {
                egui::Window::new(if *is_image { "Add Image from URL" } else { "Add Website Reference" })
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                    .show(ctx, |ui| {
                        ui.set_min_width(320.0);
                        ui.label("URL");
                        ui.text_edit_singleline(url);
                        if !*is_image {
                            ui.label("Title");
                            ui.text_edit_singleline(title);
                        }
                        ui.label("Notes (optional)");
                        ui.text_edit_singleline(note);
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Cancel").clicked() { keep = false; }
                            if ui.add(egui::Button::new("Add").fill(ACCENT)).clicked() {
                                let raw = url.trim().to_string();
                                let normalized = if raw.starts_with("http://") || raw.starts_with("https://") {
                                    raw
                                } else {
                                    format!("https://{raw}")
                                };
                                if *is_image {
                                    self.start_import_url(normalized, note.clone(), *anchor);
                                } else {
                                    let mut item = BoardItem::new("link", anchor.0 - 130.0, anchor.1 - 70.0, 260.0, 140.0);
                                    item.title = Some(if title.trim().is_empty() { extract_domain(&normalized) } else { title.trim().into() });
                                    item.source_url = Some(normalized.clone());
                                    item.text = Some(if note.trim().is_empty() { normalized } else { note.trim().into() });
                                    self.add_item(item, true);
                                    self.show_toast("Website reference saved", false);
                                }
                                keep = false;
                            }
                        });
                    });
            }
            Modal::Settings => {
                egui::Window::new("Refboard Settings").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                    ui.set_min_width(340.0);
                    ui.label(egui::RichText::new("RUNTIME & STORAGE").size(10.0).strong().color(TEXT_MUTED));
                    ui.label("Engine: Native Rust GPU (eframe + glow, zero WebView2)");
                    ui.label(format!("Data: {}", storage::data_root().display()));
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.state.settings.snap_enabled, "Smart snap & alignment guides");
                    ui.checkbox(&mut self.state.settings.auto_save, "Automatic local persistence");
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    if ui.add(egui::Button::new("Export Board Metadata (JSON)").min_size(vec2(ui.available_width(), 24.0))).clicked() {
                        if let Some(path) = rfd::FileDialog::new().set_file_name("refboard-backup.json").add_filter("JSON", &["json"]).save_file() {
                            if let Ok(json) = serde_json::to_string_pretty(&self.state) {
                                let _ = std::fs::write(path, json);
                                self.show_toast("Backup exported", false);
                            }
                        }
                    }
                    if ui.add(egui::Button::new("Import Metadata Backup (JSON)").min_size(vec2(ui.available_width(), 24.0))).clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                            if let Ok(text) = std::fs::read_to_string(path) {
                                if let Ok(parsed) = serde_json::from_str::<AppState>(&text) {
                                    self.state = parsed;
                                    self.selected.clear();
                                    self.prune_inactive_textures();
                                    self.vp = self.active_board().viewport.clone();
                                    self.vp_target = None;
                                    self.vp_initialized = false;
                                    self.schedule_save();
                                    self.show_toast("Backup imported", false);
                                    keep = false;
                                } else {
                                    self.show_toast("Invalid backup JSON", true);
                                }
                            }
                        }
                    }
                    if ui.add(egui::Button::new("Clear Thumbnail Cache").min_size(vec2(ui.available_width(), 24.0))).clicked() {
                        let n = storage::clear_thumb_cache();
                        for a in &mut self.state.assets {
                            a.thumb_name = None;
                        }
                        self.textures.clear();
                        self.loading_thumbs.clear();
                        self.failed_thumbs.clear();
                        self.schedule_save();
                        self.show_toast(format!("Cleared {n} cached thumbnail(s)"), false);
                    }
                    ui.add_space(8.0);
                    if ui.add(egui::Button::new("Done").fill(ACCENT)).clicked() {
                        self.schedule_save();
                        keep = false;
                    }
                });
            }
        }
        if keep {
            self.modal = Some(modal);
        }
    }

    fn request_full_image(&mut self, asset_id: &str) {
        if self.full_textures.contains_key(asset_id) || self.loading_full.contains(asset_id) {
            return;
        }
        let cmd = self.asset_by_id(asset_id).map(|a| WorkerCmd::LoadFull {
            asset_id: a.id.clone(),
            file_name: a.file_name.clone(),
        });
        if let Some(cmd) = cmd {
            self.loading_full.insert(asset_id.into());
            let _ = self.worker.tx.send(cmd);
        }
    }

    fn draw_lightbox(&mut self, ctx: &egui::Context) {
        let Some(mut lb) = self.lightbox.take() else { return };
        let images: Vec<BoardItem> = self
            .active_board()
            .items
            .iter()
            .filter(|i| i.r#type == "image")
            .cloned()
            .collect();
        if images.is_empty() {
            return;
        }
        let mut idx = images.iter().position(|i| i.id == lb.item_id).unwrap_or(0);
        let sr = ctx.screen_rect();
        let layer = LayerId::new(Order::Foreground, Id::new("lightbox_layer"));
        let p = ctx.layer_painter(layer);
        p.rect_filled(sr, 0.0, Color32::from_rgba_unmultiplied(12, 12, 14, 242));

        let mut close = false;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close = true;
        }
        if images.len() > 1 {
            if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                idx = (idx + images.len() - 1) % images.len();
                lb.item_id = images[idx].id.clone();
                if let Some(ref aid) = images[idx].asset_id {
                    self.request_full_image(aid);
                }
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                idx = (idx + 1) % images.len();
                lb.item_id = images[idx].id.clone();
                if let Some(ref aid) = images[idx].asset_id {
                    self.request_full_image(aid);
                }
            }
        }

        let area = sr.shrink2(vec2(56.0, 68.0));
        let cur = &images[idx];
        let tex_a = cur.asset_id.as_ref().and_then(|aid| self.full_textures.get(aid).or_else(|| self.textures.get(aid)));
        if lb.compare && images.len() > 1 {
            let next = &images[(idx + 1) % images.len()];
            let half_l = Rect::from_min_max(area.min, pos2(area.center().x - 8.0, area.bottom()));
            let half_r = Rect::from_min_max(pos2(area.center().x + 8.0, area.top()), area.max);
            if let Some(ta) = tex_a {
                paint_fitted_tex(&p, half_l, ta);
            }
            if let Some(ref aid) = next.asset_id {
                if let Some(tb) = self.full_textures.get(aid).or_else(|| self.textures.get(aid)) {
                    paint_fitted_tex(&p, half_r, tb);
                }
            }
        } else if let Some(ta) = tex_a {
            paint_fitted_tex(&p, area, ta);
        }

        let bar = Rect::from_min_size(pos2(sr.left() + 18.0, sr.top() + 14.0), vec2(sr.width() - 36.0, 32.0));
        let mut ui = egui::Ui::new(
            ctx.clone(),
            Id::new("lb_ui"),
            egui::UiBuilder::new().max_rect(bar).layer_id(layer),
        );
        ui.horizontal(|ui| {
            let title = cur
                .asset_id
                .as_deref()
                .and_then(|aid| self.asset_by_id(aid))
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Reference".into());
            ui.label(egui::RichText::new(format!("{title}  ({}/{})", idx + 1, images.len())).color(TEXT_PRI));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close (Esc)").clicked() {
                    close = true;
                }
                if images.len() > 1 && ui.selectable_label(lb.compare, "Compare Side-by-Side").clicked() {
                    lb.compare = !lb.compare;
                }
                if ui.button("Extract Palette").clicked() {
                    if let Some(ref aid) = cur.asset_id {
                        self.request_extract_palette(aid, Some(cur.id.clone()));
                    }
                }
            });
        });

        if close {
            // Immediately free full-res GPU texture when closing Lightbox!
            self.full_textures.clear();
            self.loading_full.clear();
        } else {
            self.lightbox = Some(lb);
        }
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if matches!(self.toast, Some((_, _, _, exp)) if now >= exp) {
            self.toast = None;
            return;
        }
        let Some((ref msg, is_err, started, exp)) = self.toast else { return };
        let in_t = ((now - started).as_secs_f32() / 0.14).clamp(0.0, 1.0);
        let out_rem = (exp - now).as_secs_f32();
        let out_t = (out_rem / 0.24).clamp(0.0, 1.0);
        let alpha = egui::emath::easing::cubic_out(in_t).min(egui::emath::easing::cubic_in_out(out_t));
        let slide_y = (1.0 - egui::emath::easing::cubic_out(in_t)) * 10.0
            + (1.0 - egui::emath::easing::cubic_in_out(out_t)) * 8.0;

        egui::Area::new(Id::new("toast_area"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0 + slide_y))
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                egui::Frame::NONE
                    .fill(if is_err { Color32::from_rgb(0x4A, 0x20, 0x20) } else { ELEVATED_BG })
                    .stroke(Stroke::new(1.0_f32, if is_err { DANGER } else { Color32::from_white_alpha(30) }))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 0,
                        color: Color32::from_black_alpha(110),
                    })
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(msg).size(11.5).color(TEXT_PRI));
                    });
            });

        if in_t < 1.0 || out_rem < 0.26 {
            ctx.request_repaint();
        } else {
            let sleep_ms = ((out_rem - 0.24) * 1000.0).max(16.0) as u64;
            ctx.request_repaint_after(Duration::from_millis(sleep_ms));
        }
    }
}

impl eframe::App for RefboardApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Grab Win32 HWND once and apply persisted window opacity
        if self.hwnd == 0 {
            self.hwnd = win32::extract_hwnd(frame);
            if self.hwnd != 0 && self.state.settings.canvas_opacity < 0.999 {
                win32::set_window_opacity(self.hwnd, self.state.settings.canvas_opacity);
            }
        }

        // Sync maximize state with OS (e.g. Win+Up / Win+Arrow snapping)
        if let Some(m) = ctx.input(|i| i.viewport().maximized) {
            self.maximized = m;
        }

        self.process_worker_messages(ctx);
        self.flush_save_if_due(false);
        self.handle_os_drops(ctx);
        self.handle_shortcuts(ctx);
        self.step_camera_animation(ctx);
        self.update_fps_counter(ctx);
        self.update_topbar_visibility(ctx);

        let topbar_anim = ctx.animate_bool_with_time_and_easing(
            Id::new("topbar_anim"),
            self.topbar_visible,
            0.17,
            egui::emath::easing::cubic_in_out,
        );
        let rail_anim = ctx.animate_bool_with_time_and_easing(
            Id::new("rail_anim"),
            self.workspace == Workspace::Moodboard,
            0.18,
            egui::emath::easing::cubic_out,
        );
        let insp_anim = ctx.animate_bool_with_time_and_easing(
            Id::new("insp_anim"),
            self.inspector_open,
            0.18,
            egui::emath::easing::cubic_out,
        );
        let top_pad = TOPBAR_H * topbar_anim;

        let _ = self.draw_window_resize_edges(ctx);
        self.draw_canvas(ctx, top_pad, rail_anim, insp_anim);
        self.draw_tool_rail(ctx, top_pad, rail_anim);
        self.draw_inspector(ctx, top_pad, insp_anim);
        self.draw_context_bar(ctx, top_pad);
        self.draw_bottom_huds(ctx);
        self.draw_import_progress(ctx);
        self.draw_topbar(ctx, topbar_anim);
        self.draw_popups(ctx);
        self.draw_modals(ctx);
        self.draw_lightbox(ctx);
        self.draw_toast(ctx);

        // Subtle outer border on frameless unmaximized window
        if !self.maximized {
            let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("win_border")));
            p.rect_stroke(
                ctx.screen_rect(),
                0.0,
                Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
                StrokeKind::Inside,
            );
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_save_if_due(true);
    }
}

/* ==================== HELPER FUNCTIONS ==================== */

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

fn draw_icon_btn(
    ctx: &egui::Context,
    p: &Painter,
    id: Id,
    r: Rect,
    icon: Icon,
    sz: f32,
    active: bool,
    hovered: bool,
    accent_hover: bool,
) {
    let ht = ctx.animate_bool_with_time_and_easing(id.with("hov"), hovered, 0.09, egui::emath::easing::cubic_out);
    let at = ctx.animate_bool_with_time_and_easing(id.with("act"), active, 0.12, egui::emath::easing::cubic_out);

    if at > 0.01 {
        p.rect_filled(r, 5.0, Color32::from_white_alpha((at * 28.0) as u8));
        p.rect_stroke(
            r,
            5.0,
            Stroke::new(1.0_f32, Color32::from_white_alpha((at * 22.0) as u8)),
            StrokeKind::Inside,
        );
    }
    if ht > 0.01 && at < 0.99 {
        let h_alpha = ht * (1.0 - at);
        let bg = if accent_hover {
            ACCENT.gamma_multiply(h_alpha)
        } else {
            Color32::from_white_alpha((h_alpha * 18.0) as u8)
        };
        p.rect_filled(r, 5.0, bg);
    }
    let rest_col = Color32::from_white_alpha(195);
    let hov_col = if accent_hover { Color32::WHITE } else { TEXT_PRI };
    let col = lerp_color(lerp_color(rest_col, hov_col, ht), Color32::WHITE, at);
    icons::draw(p, Rect::from_center_size(r.center(), vec2(sz, sz)), icon, col);
}

fn ui_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    icon_sz: f32,
    btn_sz: f32,
    active: bool,
    danger: bool,
    tip: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(btn_sz, btn_sz), Sense::click());
    let hovered = resp.hovered();
    let ht = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hov"), hovered, 0.09, egui::emath::easing::cubic_out);
    let at = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("act"), active, 0.12, egui::emath::easing::cubic_out);
    let p = ui.painter();
    if at > 0.01 {
        p.rect_filled(r, 4.0, ACCENT.gamma_multiply(0.24 * at));
        p.rect_stroke(r, 4.0, Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.55 * at)), StrokeKind::Inside);
    }
    if ht > 0.01 && at < 0.99 {
        let ha = ht * (1.0 - at);
        p.rect_filled(
            r,
            4.0,
            if danger { DANGER.gamma_multiply(0.22 * ha) } else { Color32::from_white_alpha((20.0 * ha) as u8) },
        );
    }
    let hov_col = if danger { DANGER } else { TEXT_PRI };
    let col = lerp_color(lerp_color(TEXT_SEC, hov_col, ht), ACCENT_BRIGHT, at);
    icons::draw(p, Rect::from_center_size(r.center(), vec2(icon_sz, icon_sz)), icon, col);
    resp.on_hover_text(tip)
}

fn inspector_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 13.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)],
        Stroke::new(1.0_f32, Color32::from_white_alpha(16)),
    );
}

fn ui_pill_btn(ui: &mut egui::Ui, label: &str, width: f32, danger: bool, enabled: bool) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(24.0), 25.0), sense);
    let ht = ui.ctx().animate_bool_with_time_and_easing(
        resp.id.with("hov"),
        enabled && resp.hovered(),
        0.09,
        egui::emath::easing::cubic_out,
    );
    let bg_rest = if danger {
        DANGER.gamma_multiply(0.10)
    } else {
        Color32::from_rgb(0x2D, 0x2D, 0x2D)
    };
    let bg_hov = if danger {
        DANGER.gamma_multiply(0.22)
    } else {
        Color32::from_rgb(0x3A, 0x3A, 0x3A)
    };
    let p = ui.painter();
    let fill = if enabled { lerp_color(bg_rest, bg_hov, ht) } else { Color32::from_rgb(0x26, 0x26, 0x26) };
    let border = if danger && enabled {
        DANGER.gamma_multiply(0.25 + 0.25 * ht)
    } else {
        Color32::from_white_alpha((16.0 + ht * 18.0) as u8)
    };
    p.rect_filled(r, 4.0, fill);
    p.rect_stroke(r, 4.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let fg = if !enabled {
        TEXT_MUTED.gamma_multiply(0.55)
    } else if danger {
        lerp_color(DANGER, Color32::from_rgb(0xFF, 0x7A, 0x7A), ht)
    } else {
        lerp_color(Color32::from_rgb(0xD8, 0xD8, 0xDC), Color32::WHITE, ht)
    };
    p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(11.5), fg);
    resp
}

fn segmented_control<'a>(
    ui: &mut egui::Ui,
    id: Id,
    options: &[(&'a str, &'a str)],
    current: &str,
) -> Option<&'a str> {
    let w = ui.available_width().max(60.0);
    let h = 25.0;
    let (track, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    ui.painter().rect_filled(track, 5.0, Color32::from_rgb(0x18, 0x18, 0x18));
    ui.painter().rect_stroke(
        track,
        5.0,
        Stroke::new(1.0_f32, Color32::from_white_alpha(14)),
        StrokeKind::Inside,
    );
    let count = options.len().max(1);
    let pad = 2.0;
    let seg_w = (track.width() - pad * 2.0) / count as f32;
    let mut picked = None;
    for (i, (val, lbl)) in options.iter().enumerate() {
        let sr = Rect::from_min_size(
            pos2(track.left() + pad + i as f32 * seg_w, track.top() + pad),
            vec2(seg_w, h - pad * 2.0),
        );
        let seg_id = id.with(i);
        let resp = ui.interact(sr, seg_id, Sense::click());
        let active = *val == current;
        let at = ui.ctx().animate_bool_with_time_and_easing(seg_id.with("act"), active, 0.12, egui::emath::easing::cubic_out);
        let ht = ui.ctx().animate_bool_with_time_and_easing(seg_id.with("hov"), resp.hovered() && !active, 0.08, egui::emath::easing::cubic_out);
        if at > 0.01 {
            ui.painter().rect_filled(sr, 3.5, Color32::from_rgb(0x36, 0x36, 0x36).gamma_multiply(at));
            ui.painter().rect_stroke(sr, 3.5, Stroke::new(1.0_f32, Color32::from_white_alpha((26.0 * at) as u8)), StrokeKind::Inside);
        } else if ht > 0.01 {
            ui.painter().rect_filled(sr, 3.5, Color32::from_white_alpha((10.0 * ht) as u8));
        }
        let fg = lerp_color(lerp_color(TEXT_SEC, TEXT_PRI, ht), Color32::WHITE, at);
        ui.painter().text(sr.center(), Align2::CENTER_CENTER, *lbl, FontId::proportional(11.0), fg);
        if resp.clicked() && !active {
            picked = Some(*val);
        }
    }
    picked
}

fn ctx_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(7.0, 16.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(r.center().x, r.top() + 1.0), pos2(r.center().x, r.bottom() - 1.0)],
        Stroke::new(1.0_f32, Color32::from_white_alpha(28)),
    );
}

fn menu_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(ELEVATED_BG)
        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(26)))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(5, 5))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(120),
        })
}

fn menu_header(ui: &mut egui::Ui, label: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    ui.painter().text(
        pos2(r.left() + 10.0, r.center().y + 1.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(9.5),
        TEXT_MUTED,
    );
}

fn menu_sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(r.left() + 4.0, r.center().y), pos2(r.right() - 4.0, r.center().y)],
        Stroke::new(1.0_f32, Color32::from_white_alpha(18)),
    );
}

fn menu_row(
    ui: &mut egui::Ui,
    width: f32,
    icon: Option<Icon>,
    label: &str,
    right_text: Option<&str>,
    active: bool,
    danger: bool,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(width, 27.0), Sense::click());
    let hovered = resp.hovered() || resp.has_focus();
    let ht = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hov"), hovered, 0.08, egui::emath::easing::cubic_out);
    if ht > 0.01 {
        let bg = if danger {
            DANGER.gamma_multiply(0.18 * ht)
        } else {
            Color32::from_white_alpha((18.0 * ht) as u8)
        };
        ui.painter().rect_filled(r, 4.0, bg);
    } else if active {
        ui.painter().rect_filled(r, 4.0, ACCENT.gamma_multiply(0.18));
    }

    let p = ui.painter();
    let icon_cx = r.left() + 16.0;
    let tx = r.left() + 29.0;
    if let Some(ic) = icon {
        let ic_col = if danger {
            DANGER
        } else if active {
            ACCENT_BRIGHT
        } else if hovered {
            TEXT_PRI
        } else {
            TEXT_SEC
        };
        icons::draw(p, Rect::from_center_size(pos2(icon_cx, r.center().y), vec2(13.0, 13.0)), ic, ic_col);
    } else if active {
        p.circle_filled(pos2(icon_cx, r.center().y), 2.5, ACCENT_BRIGHT);
    }

    let right_w = if let Some(rt) = right_text {
        let w = p.layout_no_wrap(rt.to_string(), FontId::proportional(10.5), TEXT_MUTED).size().x;
        p.text(
            pos2(r.right() - 8.0, r.center().y),
            Align2::RIGHT_CENTER,
            rt,
            FontId::proportional(10.5),
            if active { ACCENT_BRIGHT.gamma_multiply(0.85) } else { TEXT_MUTED },
        );
        w + 14.0
    } else {
        8.0
    };

    let fg = if danger {
        if hovered { Color32::from_rgb(0xFF, 0x7A, 0x7A) } else { DANGER }
    } else if active {
        Color32::WHITE
    } else if hovered {
        TEXT_PRI
    } else {
        Color32::from_rgb(0xD4, 0xD4, 0xD8)
    };
    let max_lbl_w = (r.right() - right_w - tx).max(0.0);
    paint_text_truncated(
        p,
        pos2(tx, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        fg,
        max_lbl_w,
    );
    resp
}

fn paint_text_truncated(
    p: &Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
) {
    if max_width < 8.0 || text.is_empty() {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font_id, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    let g = p.layout_job(job);
    let r = align.anchor_size(pos, g.size());
    p.galley(r.min, g, color);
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

fn hit_test_top_idx<'a>(items: &'a [BoardItem], sorted_idx: &[usize], world_pt: Pos2) -> Option<&'a BoardItem> {
    for &idx in sorted_idx.iter().rev() {
        let it = &items[idx];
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
    // Midpoint circles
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
    // Full-length invisible edge hit strips (PureRef behavior!)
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

fn paint_fitted_tex(p: &Painter, rect: Rect, tex: &TextureHandle) {
    let ts = tex.size_vec2();
    let scale = (rect.width() / ts.x.max(1.0)).min(rect.height() / ts.y.max(1.0));
    let sz = ts * scale;
    let dst = Rect::from_center_size(rect.center(), sz);
    p.image(tex.id(), dst, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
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
