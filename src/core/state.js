/* Normalized application state, Undo/Redo history, autosave, and board geometry actions */
(function (root) {
  const MAX_HISTORY = 50;
  const listeners = new Set();
  let undoStack = [];
  let redoStack = [];
  let state = null;
  let ui = {
    workspace: 'reference', // 'reference' | 'moodboard' | 'library'
    activeTool: 'select',
    selectedIds: [],
    searchQuery: '',
    inspectorOpen: false,
    libraryViewMode: 'grid',
    libraryFilterType: 'all',
    libraryCollectionId: 'all',
    librarySort: 'recent',
    selectedAssetId: null,
    saveStatus: 'saved'
  };

  function createDefaultState() {
    const refBoardId = RefUtils.uid('brd');
    const moodBoardId = RefUtils.uid('brd');
    return {
      version: 1,
      activeBoardId: refBoardId,
      settings: {
        gridMode: 'none', // PureRef matte dark default ('none' | 'dots' | 'lines')
        snapEnabled: true,
        showCaptions: true,
        autoSave: true,
        canvasOpacity: 1
      },
      collections: [
        { id: 'col_inspiration', name: 'General Inspiration', createdAt: Date.now() },
        { id: 'col_type', name: 'Typography & Print', createdAt: Date.now() }
      ],
      palettes: [],
      assets: [],
      boards: [
        {
          id: refBoardId,
          name: 'Studio References',
          preset: 'art-direction',
          color: '#4E8DF5',
          background: 'bg-charcoal',
          viewport: { x: 0, y: 0, zoom: 1 },
          createdAt: Date.now(),
          updatedAt: Date.now(),
          items: []
        },
        {
          id: moodBoardId,
          name: 'Brand Direction 01',
          preset: 'brand-identity',
          color: '#D8A04A',
          background: 'bg-graphite',
          viewport: { x: 0, y: 0, zoom: 1 },
          createdAt: Date.now(),
          updatedAt: Date.now(),
          items: [
            {
              id: RefUtils.uid('obj'),
              type: 'section',
              x: -380,
              y: -210,
              w: 760,
              h: 400,
              z: 0,
              title: 'Creative Direction',
              locked: false,
              groupId: null,
              borderColor: '#3A3A44'
            },
            {
              id: RefUtils.uid('obj'),
              type: 'heading',
              x: -348,
              y: -176,
              w: 440,
              h: 46,
              z: 1,
              text: 'Quiet, Editorial, Tactile.',
              fontSize: 28,
              color: '#ECECEF',
              align: 'left',
              locked: false,
              groupId: null
            },
            {
              id: RefUtils.uid('obj'),
              type: 'text',
              x: -348,
              y: -120,
              w: 380,
              h: 72,
              z: 2,
              text: 'Combine high-contrast neutral photography with restrained studio blues, generous negative space, and clean grotesque typography.',
              fontSize: 13,
              color: '#A0A0AA',
              align: 'left',
              locked: false,
              groupId: null
            },
            {
              id: RefUtils.uid('obj'),
              type: 'separator',
              x: -348,
              y: -28,
              w: 690,
              h: 12,
              z: 3,
              color: '#3F3F4A',
              locked: false,
              groupId: null
            },
            {
              id: RefUtils.uid('obj'),
              type: 'sticky',
              x: -348,
              y: 4,
              w: 210,
              h: 146,
              z: 4,
              label: 'Note',
              text: 'Drop your key visual references here, then extract a palette directly into this board.',
              tone: 'paper',
              bg: '#E6DEC8',
              fg: '#23201A',
              locked: false,
              groupId: null
            },
            {
              id: RefUtils.uid('obj'),
              type: 'swatch',
              x: -110,
              y: 4,
              w: 112,
              h: 146,
              z: 5,
              name: 'Studio Charcoal',
              hex: '#1A1A1D',
              locked: false,
              groupId: null
            },
            {
              id: RefUtils.uid('obj'),
              type: 'swatch',
              x: 16,
              y: 4,
              w: 112,
              h: 146,
              z: 6,
              name: 'Accent Blue',
              hex: '#4E8DF5',
              locked: false,
              groupId: null
            },
            {
              id: RefUtils.uid('obj'),
              type: 'swatch',
              x: 142,
              y: 4,
              w: 112,
              h: 146,
              z: 7,
              name: 'Warm Bone',
              hex: '#E6DEC8',
              locked: false,
              groupId: null
            }
          ]
        }
      ]
    };
  }

  function subscribe(fn) {
    listeners.add(fn);
    return function () { listeners.delete(fn); };
  }

  function emit(reason) {
    listeners.forEach(function (fn) {
      try { fn(reason || 'update'); } catch (e) { console.error(e); }
    });
  }

  const scheduleSave = RefUtils.debounce(async function () {
    if (!state || !state.settings.autoSave) return;
    try {
      ui.saveStatus = 'saving';
      await RefStorage.saveState(state);
      ui.saveStatus = 'saved';
      emit('save-status');
    } catch (e) {
      ui.saveStatus = 'error';
      console.error('Autosave failed:', e);
      emit('save-status');
      if (root.RefUI && root.RefUI.toast) {
        root.RefUI.toast('Failed to save board data: ' + e.message, 'error');
      }
    }
  }, 350);

  function snapshotBoardItems() {
    const b = getActiveBoard();
    if (!b) return null;
    return { boardId: b.id, items: RefUtils.clone(b.items), background: b.background };
  }

  function pushUndo() {
    const snap = snapshotBoardItems();
    if (!snap) return;
    undoStack.push(snap);
    if (undoStack.length > MAX_HISTORY) undoStack.shift();
    redoStack = [];
    emit('history');
  }

  function canUndo() { return undoStack.length > 0; }
  function canRedo() { return redoStack.length > 0; }

  function undo() {
    if (!undoStack.length) return false;
    const prev = undoStack.pop();
    const curBoard = state.boards.find(function (b) { return b.id === prev.boardId; });
    if (!curBoard) return false;
    redoStack.push({ boardId: curBoard.id, items: RefUtils.clone(curBoard.items), background: curBoard.background });
    curBoard.items = prev.items;
    curBoard.background = prev.background;
    curBoard.updatedAt = Date.now();
    state.activeBoardId = curBoard.id;
    ui.selectedIds = [];
    scheduleSave();
    emit('board-items');
    emit('history');
    return true;
  }

  function redo() {
    if (!redoStack.length) return false;
    const next = redoStack.pop();
    const curBoard = state.boards.find(function (b) { return b.id === next.boardId; });
    if (!curBoard) return false;
    undoStack.push({ boardId: curBoard.id, items: RefUtils.clone(curBoard.items), background: curBoard.background });
    curBoard.items = next.items;
    curBoard.background = next.background;
    curBoard.updatedAt = Date.now();
    state.activeBoardId = curBoard.id;
    ui.selectedIds = [];
    scheduleSave();
    emit('board-items');
    emit('history');
    return true;
  }

  async function init() {
    const loaded = await RefStorage.loadState();
    if (loaded && loaded.data && Array.isArray(loaded.data.boards) && loaded.data.boards.length) {
      state = loaded.data;
      if (!state.settings) state.settings = { gridMode: 'none', snapEnabled: true, showCaptions: true, autoSave: true };
      if (!state.collections) state.collections = [];
      if (!state.assets) state.assets = [];
      if (!state.palettes) state.palettes = [];
      if (!state.boards.some(function (b) { return b.id === state.activeBoardId; })) {
        state.activeBoardId = state.boards[0].id;
      }
      // One-time v1.2 PureRef cleanup: remove legacy dot grid & clear stale pre-WebView2 PS thumbnails
      if (!state._v12Clean) {
        state.settings.gridMode = 'none';
        state.assets.forEach(function (a) { a.thumbName = null; });
        state._v12Clean = true;
        try { await RefStorage.clearThumbCache(state.assets); } catch (e) {}
        try { await RefStorage.saveState(state); } catch (e) {}
      }
      if (loaded.recoveredFromBackup && root.RefUI) {
        setTimeout(function () {
          root.RefUI.toast('Recovered board data from backup snapshot.', 'warning');
        }, 500);
      }
    } else {
      state = createDefaultState();
      state._v12Clean = true;
      await RefStorage.saveState(state);
    }
    emit('init');
  }

  function getState() { return state; }
  function getUI() { return ui; }

  function setUI(patch, reason) {
    Object.assign(ui, patch);
    emit(reason || 'ui');
  }

  function getActiveBoard() {
    if (!state) return null;
    return state.boards.find(function (b) { return b.id === state.activeBoardId; }) || state.boards[0] || null;
  }

  function getAsset(assetId) {
    if (!state || !assetId) return null;
    return state.assets.find(function (a) { return a.id === assetId; }) || null;
  }

  function getSelectedItems() {
    const b = getActiveBoard();
    if (!b || !ui.selectedIds.length) return [];
    const set = new Set(ui.selectedIds);
    return b.items.filter(function (i) { return set.has(i.id); });
  }

  function selectIds(ids, addMode) {
    const b = getActiveBoard();
    if (!b) return;
    let next;
    if (addMode) {
      const s = new Set(ui.selectedIds);
      ids.forEach(function (id) {
        if (s.has(id)) s.delete(id); else s.add(id);
      });
      next = Array.from(s);
    } else {
      next = Array.from(new Set(ids));
    }
    // Expand group selections automatically
    const groupIds = new Set();
    b.items.forEach(function (item) {
      if (next.indexOf(item.id) !== -1 && item.groupId) groupIds.add(item.groupId);
    });
    if (groupIds.size) {
      b.items.forEach(function (item) {
        if (item.groupId && groupIds.has(item.groupId) && next.indexOf(item.id) === -1) {
          next.push(item.id);
        }
      });
    }
    ui.selectedIds = next;
    emit('selection');
  }

  function clearSelection() {
    if (!ui.selectedIds.length) return;
    ui.selectedIds = [];
    emit('selection');
  }

  function selectAll() {
    const b = getActiveBoard();
    if (!b) return;
    ui.selectedIds = b.items.map(function (i) { return i.id; });
    emit('selection');
  }

  function nextZ(board) {
    let max = 0;
    for (let i = 0; i < board.items.length; i++) {
      if ((board.items[i].z || 0) > max) max = board.items[i].z || 0;
    }
    return max + 1;
  }

  function addItem(item, skipUndo, silent) {
    const b = getActiveBoard();
    if (!b) return null;
    if (!skipUndo) pushUndo();
    const record = Object.assign({
      id: RefUtils.uid('obj'),
      x: 0,
      y: 0,
      w: 240,
      h: 180,
      z: item.type === 'section' ? 0 : nextZ(b),
      locked: false,
      groupId: null
    }, item);
    b.items.push(record);
    b.updatedAt = Date.now();
    if (!silent) {
      scheduleSave();
      emit('board-items');
    }
    return record;
  }

  function updateItem(id, patch, opts) {
    const b = getActiveBoard();
    if (!b) return null;
    const item = b.items.find(function (i) { return i.id === id; });
    if (!item) return null;
    if (!(opts && opts.skipUndo)) pushUndo();
    Object.assign(item, patch);
    b.updatedAt = Date.now();
    scheduleSave();
    emit(opts && opts.reason ? opts.reason : 'board-items');
    return item;
  }

  function updateItemsBulk(patches, skipUndo) {
    const b = getActiveBoard();
    if (!b || !patches.length) return;
    if (!skipUndo) pushUndo();
    const map = new Map();
    patches.forEach(function (p) { map.set(p.id, p.patch); });
    b.items.forEach(function (item) {
      if (map.has(item.id)) Object.assign(item, map.get(item.id));
    });
    b.updatedAt = Date.now();
    scheduleSave();
    emit('board-items');
  }

  function deleteSelected() {
    const b = getActiveBoard();
    if (!b || !ui.selectedIds.length) return 0;
    const sel = new Set(ui.selectedIds);
    const removable = b.items.filter(function (i) { return sel.has(i.id) && !i.locked; });
    if (!removable.length) return 0;
    pushUndo();
    const remIds = new Set(removable.map(function (i) { return i.id; }));
    b.items = b.items.filter(function (i) { return !remIds.has(i.id); });
    b.updatedAt = Date.now();
    ui.selectedIds = ui.selectedIds.filter(function (id) { return !remIds.has(id); });
    scheduleSave();
    emit('board-items');
    emit('selection');
    return removable.length;
  }

  function duplicateSelected() {
    const b = getActiveBoard();
    const sel = getSelectedItems();
    if (!b || !sel.length) return [];
    pushUndo();
    const groupMap = {};
    const newIds = [];
    sel.forEach(function (item) {
      const copy = RefUtils.clone(item);
      copy.id = RefUtils.uid('obj');
      copy.x += 26;
      copy.y += 26;
      copy.z = nextZ(b);
      copy.locked = false;
      if (copy.groupId) {
        if (!groupMap[copy.groupId]) groupMap[copy.groupId] = RefUtils.uid('grp');
        copy.groupId = groupMap[copy.groupId];
      }
      b.items.push(copy);
      newIds.push(copy.id);
    });
    b.updatedAt = Date.now();
    ui.selectedIds = newIds;
    scheduleSave();
    emit('board-items');
    emit('selection');
    return newIds;
  }

  function reorderSelected(direction) {
    const b = getActiveBoard();
    if (!b || !ui.selectedIds.length) return;
    pushUndo();
    const sorted = b.items.slice().sort(function (a, c) { return (a.z || 0) - (c.z || 0); });
    const sel = new Set(ui.selectedIds);
    if (direction === 'front') {
      const rest = sorted.filter(function (i) { return !sel.has(i.id); });
      const chosen = sorted.filter(function (i) { return sel.has(i.id); });
      rest.concat(chosen).forEach(function (item, idx) { item.z = idx + 1; });
    } else if (direction === 'back') {
      const chosen = sorted.filter(function (i) { return sel.has(i.id); });
      const rest = sorted.filter(function (i) { return !sel.has(i.id); });
      chosen.concat(rest).forEach(function (item, idx) { item.z = idx + 1; });
    } else if (direction === 'forward') {
      for (let i = sorted.length - 2; i >= 0; i--) {
        if (sel.has(sorted[i].id) && !sel.has(sorted[i + 1].id)) {
          const tmp = sorted[i]; sorted[i] = sorted[i + 1]; sorted[i + 1] = tmp;
        }
      }
      sorted.forEach(function (item, idx) { item.z = idx + 1; });
    } else if (direction === 'backward') {
      for (let i = 1; i < sorted.length; i++) {
        if (sel.has(sorted[i].id) && !sel.has(sorted[i - 1].id)) {
          const tmp = sorted[i]; sorted[i] = sorted[i - 1]; sorted[i - 1] = tmp;
        }
      }
      sorted.forEach(function (item, idx) { item.z = idx + 1; });
    }
    b.updatedAt = Date.now();
    scheduleSave();
    emit('board-items');
  }

  function groupSelected() {
    const sel = getSelectedItems();
    if (sel.length < 2) return false;
    pushUndo();
    const gid = RefUtils.uid('grp');
    sel.forEach(function (i) { i.groupId = gid; });
    scheduleSave();
    emit('board-items');
    return true;
  }

  function ungroupSelected() {
    const sel = getSelectedItems().filter(function (i) { return !!i.groupId; });
    if (!sel.length) return false;
    pushUndo();
    sel.forEach(function (i) { i.groupId = null; });
    scheduleSave();
    emit('board-items');
    return true;
  }

  function toggleLockSelected() {
    const sel = getSelectedItems();
    if (!sel.length) return;
    pushUndo();
    const allLocked = sel.every(function (i) { return i.locked; });
    sel.forEach(function (i) { i.locked = !allLocked; });
    scheduleSave();
    emit('board-items');
    emit('selection');
  }

  function alignSelected(mode) {
    const sel = getSelectedItems().filter(function (i) { return !i.locked; });
    if (sel.length < 2) return;
    const bounds = RefUtils.boundsOfObjects(sel);
    pushUndo();
    sel.forEach(function (item) {
      if (mode === 'left') item.x = bounds.x;
      if (mode === 'centerH') item.x = bounds.x + (bounds.w - item.w) / 2;
      if (mode === 'right') item.x = bounds.x + bounds.w - item.w;
      if (mode === 'top') item.y = bounds.y;
      if (mode === 'centerV') item.y = bounds.y + (bounds.h - item.h) / 2;
      if (mode === 'bottom') item.y = bounds.y + bounds.h - item.h;
    });
    scheduleSave();
    emit('board-items');
  }

  function distributeSelected(axis) {
    const sel = getSelectedItems().filter(function (i) { return !i.locked; });
    if (sel.length < 3) return;
    pushUndo();
    if (axis === 'h') {
      sel.sort(function (a, b) { return a.x - b.x; });
      const first = sel[0].x;
      const lastRight = sel[sel.length - 1].x + sel[sel.length - 1].w;
      const totalW = sel.reduce(function (s, i) { return s + i.w; }, 0);
      const gap = (lastRight - first - totalW) / (sel.length - 1);
      let cursor = first;
      sel.forEach(function (item) {
        item.x = Math.round(cursor);
        cursor += item.w + gap;
      });
    } else {
      sel.sort(function (a, b) { return a.y - b.y; });
      const first = sel[0].y;
      const lastBottom = sel[sel.length - 1].y + sel[sel.length - 1].h;
      const totalH = sel.reduce(function (s, i) { return s + i.h; }, 0);
      const gap = (lastBottom - first - totalH) / (sel.length - 1);
      let cursor = first;
      sel.forEach(function (item) {
        item.y = Math.round(cursor);
        cursor += item.h + gap;
      });
    }
    scheduleSave();
    emit('board-items');
  }

  function matchSelectedSize(dim) {
    const sel = getSelectedItems().filter(function (i) { return !i.locked; });
    if (sel.length < 2) return;
    const ref = sel[0];
    pushUndo();
    sel.slice(1).forEach(function (item) {
      const ratio = item.w / (item.h || 1);
      if (dim === 'w') {
        item.w = ref.w;
        if (item.type === 'image') item.h = Math.max(40, Math.round(ref.w / ratio));
      } else {
        item.h = ref.h;
        if (item.type === 'image') item.w = Math.max(40, Math.round(ref.h * ratio));
      }
    });
    scheduleSave();
    emit('board-items');
  }

  /* Board CRUD */
  function createBoard(name, presetId) {
    const preset = RefUtils.BOARD_PRESETS.find(function (p) { return p.id === presetId; }) || RefUtils.BOARD_PRESETS[0];
    const b = {
      id: RefUtils.uid('brd'),
      name: (name || 'Untitled Board').trim(),
      preset: preset.id,
      color: preset.color,
      background: 'bg-charcoal',
      viewport: { x: 0, y: 0, zoom: 1 },
      createdAt: Date.now(),
      updatedAt: Date.now(),
      items: []
    };
    state.boards.push(b);
    state.activeBoardId = b.id;
    ui.selectedIds = [];
    scheduleSave();
    emit('boards');
    emit('board-items');
    return b;
  }

  function duplicateBoard(boardId) {
    const src = state.boards.find(function (b) { return b.id === boardId; });
    if (!src) return null;
    const copy = RefUtils.clone(src);
    copy.id = RefUtils.uid('brd');
    copy.name = src.name + ' Copy';
    copy.createdAt = Date.now();
    copy.updatedAt = Date.now();
    copy.items.forEach(function (i) { i.id = RefUtils.uid('obj'); });
    state.boards.push(copy);
    state.activeBoardId = copy.id;
    ui.selectedIds = [];
    scheduleSave();
    emit('boards');
    emit('board-items');
    return copy;
  }

  function renameBoard(boardId, newName) {
    const b = state.boards.find(function (x) { return x.id === boardId; });
    if (!b || !newName || !newName.trim()) return;
    b.name = newName.trim();
    b.updatedAt = Date.now();
    scheduleSave();
    emit('boards');
  }

  function deleteBoard(boardId) {
    if (state.boards.length <= 1) return false;
    state.boards = state.boards.filter(function (b) { return b.id !== boardId; });
    if (state.activeBoardId === boardId) {
      state.activeBoardId = state.boards[0].id;
    }
    ui.selectedIds = [];
    scheduleSave();
    emit('boards');
    emit('board-items');
    return true;
  }

  function switchBoard(boardId) {
    if (!state.boards.some(function (b) { return b.id === boardId; })) return;
    state.activeBoardId = boardId;
    ui.selectedIds = [];
    scheduleSave();
    emit('boards');
    emit('board-items');
    emit('selection');
  }

  function moveItemsToBoard(itemIds, targetBoardId) {
    const src = getActiveBoard();
    const dst = state.boards.find(function (b) { return b.id === targetBoardId; });
    if (!src || !dst || src.id === dst.id) return 0;
    const set = new Set(itemIds);
    const moving = src.items.filter(function (i) { return set.has(i.id) && !i.locked; });
    if (!moving.length) return 0;
    pushUndo();
    const movIds = new Set(moving.map(function (i) { return i.id; }));
    src.items = src.items.filter(function (i) { return !movIds.has(i.id); });
    moving.forEach(function (item) {
      item.z = nextZ(dst);
      dst.items.push(item);
    });
    src.updatedAt = Date.now();
    dst.updatedAt = Date.now();
    ui.selectedIds = [];
    scheduleSave();
    emit('board-items');
    emit('selection');
    return moving.length;
  }

  /* Library Asset & Collection CRUD */
  function addAsset(asset, silent) {
    const record = Object.assign({
      id: RefUtils.uid('ast'),
      type: 'image', // 'image' | 'link' | 'palette'
      name: 'Untitled',
      tags: [],
      description: '',
      sourceUrl: '',
      collectionId: null,
      createdAt: Date.now()
    }, asset);
    state.assets.unshift(record);
    if (!silent) {
      scheduleSave();
      emit('assets');
    }
    return record;
  }

  function updateAsset(assetId, patch) {
    const a = getAsset(assetId);
    if (!a) return;
    Object.assign(a, patch);
    scheduleSave();
    emit('assets');
    emit('board-items');
  }

  function countBoardsUsingAsset(assetId) {
    let count = 0;
    state.boards.forEach(function (b) {
      if (b.items.some(function (i) { return i.assetId === assetId; })) count++;
    });
    return count;
  }

  async function deleteAsset(assetId) {
    const a = getAsset(assetId);
    if (!a) return;
    state.assets = state.assets.filter(function (x) { return x.id !== assetId; });
    state.boards.forEach(function (b) {
      b.items = b.items.filter(function (i) { return i.assetId !== assetId; });
    });
    ui.selectedIds = [];
    if (ui.selectedAssetId === assetId) ui.selectedAssetId = null;
    await RefStorage.deleteAssetFiles(a);
    scheduleSave();
    emit('assets');
    emit('board-items');
    emit('selection');
  }

  function createCollection(name) {
    const c = { id: RefUtils.uid('col'), name: name.trim(), createdAt: Date.now() };
    state.collections.push(c);
    scheduleSave();
    emit('assets');
    return c;
  }

  function renameCollection(id, name) {
    const c = state.collections.find(function (x) { return x.id === id; });
    if (!c || !name.trim()) return;
    c.name = name.trim();
    scheduleSave();
    emit('assets');
  }

  function deleteCollection(id) {
    state.collections = state.collections.filter(function (x) { return x.id !== id; });
    state.assets.forEach(function (a) {
      if (a.collectionId === id) a.collectionId = null;
    });
    if (ui.libraryCollectionId === id) ui.libraryCollectionId = 'all';
    scheduleSave();
    emit('assets');
  }

  function savePalette(name, colors, sourceAssetId) {
    const p = {
      id: RefUtils.uid('pal'),
      name: name || 'Extracted Palette',
      colors: colors,
      sourceAssetId: sourceAssetId || null,
      createdAt: Date.now()
    };
    state.palettes.unshift(p);
    scheduleSave();
    emit('assets');
    return p;
  }

  function updateSettings(patch) {
    Object.assign(state.settings, patch);
    scheduleSave();
    emit('settings');
  }

  function setBoardBackground(bgClass) {
    const b = getActiveBoard();
    if (!b) return;
    pushUndo();
    b.background = bgClass;
    b.updatedAt = Date.now();
    scheduleSave();
    emit('settings');
    emit('board-items');
  }

  const scheduleViewportSave = RefUtils.debounce(function () {
    scheduleSave();
  }, 1200);

  function setViewport(vp) {
    const b = getActiveBoard();
    if (!b) return;
    b.viewport = { x: vp.x, y: vp.y, zoom: vp.zoom };
    scheduleViewportSave();
  }

  function exportBackupJSON() {
    return JSON.stringify(state, null, 2);
  }

  async function importBackupJSON(jsonText) {
    const parsed = JSON.parse(jsonText);
    if (!parsed || !Array.isArray(parsed.boards) || !parsed.boards.length) {
      throw new Error('Invalid Refboard backup file.');
    }
    state = parsed;
    ui.selectedIds = [];
    undoStack = [];
    redoStack = [];
    await RefStorage.saveState(state);
    emit('boards');
    emit('assets');
    emit('board-items');
    emit('selection');
    emit('settings');
  }

  root.RefState = {
    init: init,
    subscribe: subscribe,
    emit: emit,
    getState: getState,
    getUI: getUI,
    setUI: setUI,
    getActiveBoard: getActiveBoard,
    getAsset: getAsset,
    getSelectedItems: getSelectedItems,
    selectIds: selectIds,
    clearSelection: clearSelection,
    selectAll: selectAll,
    pushUndo: pushUndo,
    canUndo: canUndo,
    canRedo: canRedo,
    undo: undo,
    redo: redo,
    addItem: addItem,
    updateItem: updateItem,
    updateItemsBulk: updateItemsBulk,
    deleteSelected: deleteSelected,
    duplicateSelected: duplicateSelected,
    reorderSelected: reorderSelected,
    groupSelected: groupSelected,
    ungroupSelected: ungroupSelected,
    toggleLockSelected: toggleLockSelected,
    alignSelected: alignSelected,
    distributeSelected: distributeSelected,
    matchSelectedSize: matchSelectedSize,
    createBoard: createBoard,
    duplicateBoard: duplicateBoard,
    renameBoard: renameBoard,
    deleteBoard: deleteBoard,
    switchBoard: switchBoard,
    moveItemsToBoard: moveItemsToBoard,
    addAsset: addAsset,
    updateAsset: updateAsset,
    countBoardsUsingAsset: countBoardsUsingAsset,
    deleteAsset: deleteAsset,
    createCollection: createCollection,
    renameCollection: renameCollection,
    deleteCollection: deleteCollection,
    savePalette: savePalette,
    updateSettings: updateSettings,
    setBoardBackground: setBoardBackground,
    setViewport: setViewport,
    nextZ: nextZ,
    exportBackupJSON: exportBackupJSON,
    importBackupJSON: importBackupJSON,
    scheduleSave: scheduleSave
  };
})(window);
