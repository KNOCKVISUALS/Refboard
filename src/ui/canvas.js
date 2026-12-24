/* Shared Freeform Pan & Zoom Canvas Engine (Reference Canvas + Moodboard Workspace) */
(function (root) {
  const MIN_ZOOM = 0.08;
  const MAX_ZOOM = 5;
  const SNAP_THRESHOLD = 7;

  let viewportEl, worldEl, objectsEl, selOverlayEl, guidesSvg, marqueeEl, emptyEl, zoomLabelEl, panBadgeEl;
  let vp = { x: 0, y: 0, zoom: 1 };
  let spaceHeld = false;
  let interaction = null;
  let editingId = null;
  let hoveredItemId = null;
  let selOverlaySig = '';
  let selBoxNodes = [];
  let hoverBoxEl = null;
  let angleBadgeEl = null;
  let resolvedUrls = new Map();
  let itemNodeMap = new Map();
  let rafId = 0;
  let cachedRect = { left: 0, top: 0, width: 800, height: 600 };
  let thumbQueue = [];
  let thumbWorkerActive = false;
  let queuedThumbIds = new Set();
  let lastGuidesSig = '';
  let moveRafId = 0;
  const pendingMoveEv = { clientX: 0, clientY: 0, shiftKey: false, altKey: false };
  let interactTimer = 0;
  let lastAppliedZoom = 1;
  let nodeMetaList = [];

  // Live FPS Meter state (zero per-frame timer allocations)
  let fpsPillEl = null;
  let fpsTextEl = null;
  let fpsActive = false;
  let fpsContinuous = false;
  let fpsRafId = 0;
  let fpsFrameTimes = [];
  let fpsLastReport = 0;
  let fpsLastFrame = 0;
  let fpsLastPoke = 0;

  // Optimize button state
  let optBtnEl = null;
  let optTextEl = null;
  let optimizingThumbs = false;

  function setInteracting(active) {
    if (!viewportEl) return;
    if (interactTimer) { clearTimeout(interactTimer); interactTimer = 0; }
    if (active) {
      viewportEl.classList.add('is-interacting');
      pokeFpsMeter();
    } else {
      interactTimer = setTimeout(function () {
        interactTimer = 0;
        viewportEl.classList.remove('is-interacting');
      }, 150);
    }
  }

  function updateFpsUI(fps) {
    if (!fpsPillEl || !fpsTextEl) return;
    const rounded = Math.round(fps);
    fpsTextEl.textContent = rounded + ' FPS';
    fpsPillEl.classList.toggle('is-good', rounded >= 50);
    fpsPillEl.classList.toggle('is-warn', rounded >= 30 && rounded < 50);
    fpsPillEl.classList.toggle('is-low', rounded < 30);
  }

  function fpsTick(now) {
    fpsRafId = 0;
    if (fpsLastFrame > 0) {
      const dt = now - fpsLastFrame;
      if (dt > 0 && dt < 2000) {
        fpsFrameTimes.push(dt);
        if (fpsFrameTimes.length > 24) fpsFrameTimes.shift();
      }
    }
    fpsLastFrame = now;
    if (now - fpsLastReport >= 180 && fpsFrameTimes.length >= 2) {
      let sum = 0;
      for (let i = 0; i < fpsFrameTimes.length; i++) sum += fpsFrameTimes[i];
      updateFpsUI(1000 / (sum / fpsFrameTimes.length));
      fpsLastReport = now;
    }
    if (fpsActive && now - fpsLastPoke > 550) {
      fpsActive = false;
    }
    if (fpsActive || fpsContinuous) {
      fpsRafId = requestAnimationFrame(fpsTick);
    } else {
      fpsLastFrame = 0;
    }
  }

  function pokeFpsMeter() {
    if (!fpsPillEl) return;
    fpsLastPoke = performance.now();
    fpsActive = true;
    if (!fpsRafId) {
      fpsLastFrame = 0;
      fpsRafId = requestAnimationFrame(fpsTick);
    }
  }

  function toggleFpsContinuous() {
    fpsContinuous = !fpsContinuous;
    const stack = fpsPillEl ? fpsPillEl.parentNode : null;
    if (stack) stack.classList.toggle('is-pinned', fpsContinuous);
    if (fpsContinuous) {
      fpsFrameTimes = [];
      fpsLastFrame = 0;
      if (!fpsRafId) fpsRafId = requestAnimationFrame(fpsTick);
      RefUI.toast('Live FPS monitor pinned ON');
    } else if (!fpsActive && fpsTextEl) {
      fpsTextEl.textContent = '-- FPS';
      fpsPillEl.classList.remove('is-good', 'is-warn', 'is-low');
    }
  }

  function getUnoptimizedBoardAssets() {
    const b = RefState.getActiveBoard();
    if (!b) return [];
    const seen = new Set();
    const out = [];
    for (let i = 0; i < b.items.length; i++) {
      const it = b.items[i];
      if (it.type !== 'image' || !it.assetId || seen.has(it.assetId)) continue;
      seen.add(it.assetId);
      const a = RefState.getAsset(it.assetId);
      if (a && a.fileName && !a.thumbName && Math.max(a.width || 0, a.height || 0) > 700) {
        out.push(a);
      }
    }
    return out;
  }

  function updateOptimizeButton() {
    if (!optBtnEl || !optTextEl || optimizingThumbs) return;
    // Inside GPU WebView2, HTML5 2D <canvas> automatically generates thumbnails silently in background.
    if (RefUXP.isBridge) {
      optBtnEl.classList.add('is-hidden');
      return;
    }
    if (!RefPS.isAvailable()) {
      optBtnEl.classList.add('is-hidden');
      return;
    }
    const pending = getUnoptimizedBoardAssets();
    if (pending.length > 0) {
      optTextEl.textContent = 'Optimize ' + pending.length + ' image' + (pending.length === 1 ? '' : 's') + ' (60fps)';
      optBtnEl.classList.remove('is-hidden');
    } else {
      optBtnEl.classList.add('is-hidden');
    }
  }

  function hotSwapAssetThumb(assetId, url) {
    resolvedUrls.set(assetId, url);
    if (!objectsEl) return;
    const imgs = objectsEl.querySelectorAll('img[data-aid="' + assetId + '"]');
    for (let i = 0; i < imgs.length; i++) {
      imgs[i].src = url;
    }
  }

  async function optimizeThumbnailsWithPS(targetAssets) {
    if (optimizingThumbs || !RefPS.isAvailable()) return 0;
    const list = targetAssets || getUnoptimizedBoardAssets();
    if (!list.length) return 0;
    optimizingThumbs = true;
    if (optBtnEl && optTextEl) {
      optBtnEl.classList.remove('is-hidden');
      optBtnEl.classList.add('is-busy');
      optTextEl.textContent = 'Optimizing 0/' + list.length + '…';
    }
    let count = 0;
    try {
      const results = await RefPS.generateThumbnailsBatch(list, 560, function (done, total, asset, saved) {
        if (optTextEl) optTextEl.textContent = 'Optimizing ' + done + '/' + total + '…';
        asset.thumbName = saved.thumbName;
        hotSwapAssetThumb(asset.id, saved.url);
      });
      count = results.length;
      if (count > 0) {
        RefState.scheduleSave();
        RefUI.toast('Optimized ' + count + ' thumbnail' + (count === 1 ? '' : 's') + ' for smooth 60 FPS', 'success');
      } else {
        RefUI.toast('No thumbnails needed optimization.', '');
      }
    } catch (err) {
      console.error('[Refboard] optimize thumbs failed:', err);
      RefUI.toast('Thumbnail optimization failed: ' + (err.message || err), 'error', 4000);
    } finally {
      optimizingThumbs = false;
      if (optBtnEl) optBtnEl.classList.remove('is-busy');
      updateOptimizeButton();
    }
    return count;
  }

  function refreshViewportRect() {
    if (!viewportEl) return;
    const r = viewportEl.getBoundingClientRect();
    if (r && r.width > 0) cachedRect = { left: r.left, top: r.top, width: r.width, height: r.height };
  }

  function enqueueThumb(asset) {
    // Runs natively in GPU WebView2 Chromium AND browser preview (~5ms per photo, zero PS tab flashing!)
    if (RefUXP.isUXP && !RefUXP.isBridge) return;
    if (!asset || asset.type !== 'image' || asset.thumbName || !asset.fileName) return;
    if (Math.max(asset.width || 0, asset.height || 0) <= 560) return;
    if (queuedThumbIds.has(asset.id)) return;
    queuedThumbIds.add(asset.id);
    thumbQueue.push(asset);
    if (!thumbWorkerActive) processNextThumb();
  }

  async function processNextThumb() {
    if (!thumbQueue.length) { thumbWorkerActive = false; return; }
    thumbWorkerActive = true;
    const asset = thumbQueue.shift();
    try {
      const fullUrl = await RefStorage.resolveAssetUrl(asset, false);
      if (fullUrl) {
        const ext = RefUtils.extFromName(asset.fileName);
        const thumbData = await RefImageUtils.generateThumbnail(fullUrl, 560, 0.78, ext);
        if (thumbData) {
          const saved = await RefStorage.saveThumbOnly(asset.id, thumbData);
          if (saved && saved.thumbName) {
            asset.thumbName = saved.thumbName;
            hotSwapAssetThumb(asset.id, saved.url);
            if (typeof RefStorage.releaseFullUrls === 'function') RefStorage.releaseFullUrls();
            RefState.scheduleSave();
          }
        }
      }
    } catch (e) { }
    setTimeout(processNextThumb, 80);
  }

  function init() {
    viewportEl = document.getElementById('canvas-viewport');
    worldEl = document.getElementById('canvas-world');
    objectsEl = document.getElementById('canvas-objects');
    selOverlayEl = document.getElementById('selection-overlay');
    guidesSvg = document.getElementById('canvas-guides-svg');
    marqueeEl = document.getElementById('marquee-box');
    emptyEl = document.getElementById('canvas-empty');
    zoomLabelEl = document.getElementById('zoom-level-btn');
    panBadgeEl = document.getElementById('pan-mode-badge');
    fpsPillEl = document.getElementById('fps-pill');
    fpsTextEl = document.getElementById('fps-text');
    optBtnEl = document.getElementById('optimize-thumbs-btn');
    optTextEl = document.getElementById('optimize-thumbs-text');

    if (viewportEl && !angleBadgeEl) {
      angleBadgeEl = document.createElement('div');
      angleBadgeEl.className = 'sel-angle-badge is-hidden';
      viewportEl.appendChild(angleBadgeEl);
    }

    if (fpsPillEl) fpsPillEl.onclick = toggleFpsContinuous;
    if (optBtnEl) optBtnEl.onclick = function () { optimizeThumbnailsWithPS(); };

    document.getElementById('canvas-empty-icon').innerHTML = RefIcons.icon('image', 18);
    document.getElementById('drop-overlay-icon').innerHTML = RefIcons.icon('upload', 24);
    const panIcon = document.getElementById('pan-mode-icon');
    if (panIcon) panIcon.innerHTML = RefIcons.icon('hand', 12, '#FFFFFF');

    bindEvents();
    loadBoardViewport();
    render();
  }

  function loadBoardViewport() {
    const b = RefState.getActiveBoard();
    if (!b || !viewportEl) return;
    // Free blob URLs from inactive boards immediately so RAM stays lean
    const activeIds = new Set();
    for (let i = 0; i < b.items.length; i++) {
      if (b.items[i].assetId) activeIds.add(b.items[i].assetId);
    }
    Array.from(resolvedUrls.keys()).forEach(function (id) {
      if (!activeIds.has(id)) resolvedUrls.delete(id);
    });
    if (typeof RefStorage.pruneToAssetIds === 'function') {
      RefStorage.pruneToAssetIds(activeIds);
    }
    refreshViewportRect();
    const saved = b.viewport || { x: 0, y: 0, zoom: 1 };
    if (saved.x === 0 && saved.y === 0 && saved.zoom === 1 && cachedRect.width > 0) {
      vp = { x: cachedRect.width / 2, y: cachedRect.height / 2, zoom: 1 };
    } else {
      vp = { x: saved.x, y: saved.y, zoom: saved.zoom };
    }
    applyViewportTransform();
  }

  const HANDLE_BASE_ANGLE = { n: 0, ne: 45, e: 90, se: 135, s: 180, sw: 225, w: 270, nw: 315 };
  const RESIZE_CURSORS = ['ns-resize', 'nesw-resize', 'ew-resize', 'nwse-resize'];
  // Windows-style closed vector silhouette: crisp 1px black border, solid white fill, zero muddy overlap
  const ROT_PATH = 'M 6.18 11.59 A 9.9 9.9 0 0 1 17.82 11.59 L 19.08 9.85 L 20.61 14.55 L 15.67 14.54 L 16.94 12.8 A 8.4 8.4 0 0 0 7.06 12.8 L 8.33 14.54 L 3.39 14.55 L 4.92 9.85 Z';
  const ROTATE_CURSORS = [0, 45, 90, 135, 180, 225, 270, 315].map(function (ang) {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="22" height="22" viewBox="0 0 24 24">' +
      '<path transform="rotate(' + ang + ' 12 12)" d="' + ROT_PATH + '" fill="#FFFFFF" stroke="#000000" stroke-width="1.15" stroke-linejoin="round"/>' +
      '</svg>';
    return 'url("data:image/svg+xml,' + encodeURIComponent(svg) + '") 11 11, default';
  });

  function normalizeAngle(deg) {
    let a = ((deg || 0) % 360 + 360) % 360;
    if (a > 180) a -= 360;
    return Math.abs(a) < 0.05 ? 0 : Math.round(a * 10) / 10;
  }

  function rotatedCursor(dir, rotDeg) {
    const base = HANDLE_BASE_ANGLE[dir];
    if (base == null) return 'default';
    const total = ((base + (rotDeg || 0)) % 360 + 360) % 360;
    return RESIZE_CURSORS[Math.round(total / 45) % 4];
  }

  function rotatedRotateCursor(side, rotDeg) {
    const base = HANDLE_BASE_ANGLE[side];
    if (base == null) return 'default';
    const total = ((base + (rotDeg || 0)) % 360 + 360) % 360;
    return ROTATE_CURSORS[Math.round(total / 45) % 8];
  }

  function applyItemTransform(el, item, tx, ty) {
    const rot = item.rotation || 0;
    if (tx || ty) {
      el.style.transform = rot
        ? ('translate3d(' + tx + 'px, ' + ty + 'px, 0) rotate(' + rot + 'deg)')
        : ('translate3d(' + tx + 'px, ' + ty + 'px, 0)');
    } else {
      el.style.transform = rot ? ('rotate(' + rot + 'deg)') : '';
    }
  }

  function showAngleBadge(clientX, clientY, deg) {
    if (!angleBadgeEl) return;
    const label = Math.round(normalizeAngle(deg)) + '°';
    angleBadgeEl.textContent = label;
    angleBadgeEl.style.left = Math.round(clientX - cachedRect.left + 16) + 'px';
    angleBadgeEl.style.top = Math.round(clientY - cachedRect.top - 26) + 'px';
    angleBadgeEl.classList.remove('is-hidden');
  }

  function hideAngleBadge() {
    if (angleBadgeEl) angleBadgeEl.classList.add('is-hidden');
  }

  function layoutItemMeta(m, forceSize) {
    const item = m.item;
    if (forceSize) {
      if (item.x !== m.lx) { m.lx = item.x; m.el.style.left = item.x + 'px'; }
      if (item.y !== m.ly) { m.ly = item.y; m.el.style.top = item.y + 'px'; }
      if (item.w !== m.lw) { m.lw = item.w; m.el.style.width = item.w + 'px'; }
      if (item.h !== m.lh) { m.lh = item.h; m.el.style.height = item.h + 'px'; }
      applyItemTransform(m.el, item, 0, 0);
    }
  }

  function layoutItemNode(el, item) {
    el.style.left = item.x + 'px';
    el.style.top = item.y + 'px';
    el.style.width = item.w + 'px';
    el.style.height = item.h + 'px';
    applyItemTransform(el, item, 0, 0);
    const m = el._refMeta;
    if (m) { m.lx = item.x; m.ly = item.y; m.lw = item.w; m.lh = item.h; }
  }

  /* Screen-space PureRef selection overlay — ZERO layout & ZERO cursor re-parse during drag/pan */
  function positionSelBox(box, item) {
    const pad = 2;
    const sx = Math.round(vp.x + item.x * vp.zoom) - pad;
    const sy = Math.round(vp.y + item.y * vp.zoom) - pad;
    const sw = Math.max(2, Math.round(item.w * vp.zoom)) + pad * 2;
    const sh = Math.max(2, Math.round(item.h * vp.zoom)) + pad * 2;
    const rot = item.rotation || 0;
    const rotBucket = Math.round(((rot % 360) + 360) / 45) % 8;

    let meta = box._selMeta;
    if (!meta) {
      meta = {
        sw: -1, sh: -1, rotBucket: -1, lastTf: '',
        handles: Array.prototype.map.call(box.querySelectorAll('[data-handle]'), function (el) {
          return { el: el, dir: el.getAttribute('data-handle') };
        }),
        rotZones: Array.prototype.map.call(box.querySelectorAll('[data-rotate-side]'), function (el) {
          return { el: el, side: el.getAttribute('data-rotate-side') };
        })
      };
      box._selMeta = meta;
    }

    if (sw !== meta.sw) { meta.sw = sw; box.style.width = sw + 'px'; }
    if (sh !== meta.sh) { meta.sh = sh; box.style.height = sh + 'px'; }

    const tf = rot
      ? ('translate3d(' + sx + 'px, ' + sy + 'px, 0) rotate(' + rot + 'deg)')
      : ('translate3d(' + sx + 'px, ' + sy + 'px, 0)');
    if (tf !== meta.lastTf) {
      meta.lastTf = tf;
      box.style.transform = tf;
    }

    // Only touch cursors when the item actually crosses a 45° rotation bucket (never on drag/pan!)
    if (rotBucket !== meta.rotBucket) {
      meta.rotBucket = rotBucket;
      for (let i = 0; i < meta.handles.length; i++) {
        meta.handles[i].el.style.cursor = rotatedCursor(meta.handles[i].dir, rot);
      }
      for (let i = 0; i < meta.rotZones.length; i++) {
        meta.rotZones[i].el.style.cursor = rotatedRotateCursor(meta.rotZones[i].side, rot);
      }
    }
  }

  function updateSelectionOverlay(forceRebuild) {
    if (!selOverlayEl) return;
    const b = RefState.getActiveBoard();
    const ui = RefState.getUI();
    if (!b) { selOverlayEl.innerHTML = ''; selBoxNodes = []; selOverlaySig = ''; hoverBoxEl = null; return; }

    const selSet = new Set(ui.selectedIds);
    const selectedItems = b.items.filter(function (i) { return selSet.has(i.id); });
    const single = selectedItems.length === 1 ? selectedItems[0] : null;
    const showHandles = !!(single && !single.locked && editingId !== single.id);
    const sig = selectedItems.map(function (i) { return i.id + (i.locked ? 'L' : ''); }).join(',') +
      '|h:' + (showHandles ? '1' : '0') +
      '|e:' + (editingId || '') +
      '|q:' + (ui.searchQuery || '');

    if (forceRebuild || sig !== selOverlaySig) {
      selOverlaySig = sig;
      selOverlayEl.innerHTML = '';
      selBoxNodes = [];
      hoverBoxEl = null;

      // Subtle constant 2px hover box
      const hb = document.createElement('div');
      hb.className = 'sel-box is-hover is-hidden';
      selOverlayEl.appendChild(hb);
      hoverBoxEl = hb;

      // Constant 2px selection boxes
      selectedItems.forEach(function (item) {
        const box = document.createElement('div');
        box.className = 'sel-box' + (item.locked ? ' is-locked' : '');
        box.setAttribute('data-sel-id', item.id);
        if (showHandles && single && item.id === single.id) {
          const isLine = item.type === 'separator' || item.type === 'arrow';
          if (!isLine) {
            // Invisible outer rotation ring along all 4 edges & 4 corners
            ['n', 'e', 's', 'w', 'nw', 'ne', 'se', 'sw'].forEach(function (side) {
              const rz = document.createElement('div');
              rz.className = 'sel-rot-zone ' + side;
              rz.setAttribute('data-rotate', '1');
              rz.setAttribute('data-rotate-side', side);
              rz.setAttribute('data-item-id', item.id);
              box.appendChild(rz);
            });
            // Invisible full-edge hit strips so users can resize from anywhere along any edge like PureRef
            ['n', 's', 'e', 'w'].forEach(function (edge) {
              const strip = document.createElement('div');
              strip.className = 'sel-edge ' + edge;
              strip.setAttribute('data-handle', edge);
              strip.setAttribute('data-item-id', item.id);
              box.appendChild(strip);
            });
          }
          const dirs = isLine
            ? ['nw', 'ne', 'sw', 'se']
            : ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];
          dirs.forEach(function (dir) {
            const h = document.createElement('div');
            h.className = 'sel-handle ' + dir;
            h.setAttribute('data-handle', dir);
            h.setAttribute('data-item-id', item.id);
            box.appendChild(h);
          });
        }
        selOverlayEl.appendChild(box);
        selBoxNodes.push({ item: item, el: box });
      });
    }

    for (let i = 0; i < selBoxNodes.length; i++) {
      positionSelBox(selBoxNodes[i].el, selBoxNodes[i].item);
    }

    if (hoverBoxEl) {
      const showHover = !interaction && hoveredItemId && !selSet.has(hoveredItemId);
      if (showHover) {
        const hItem = b.items.find(function (i) { return i.id === hoveredItemId; });
        if (hItem && !hItem.locked) {
          positionSelBox(hoverBoxEl, hItem);
          hoverBoxEl.classList.remove('is-hidden');
        } else {
          hoverBoxEl.classList.add('is-hidden');
        }
      } else {
        hoverBoxEl.classList.add('is-hidden');
      }
    }
  }

  function applyViewportTransform(forceSize) {
    // Pure GPU-composited world transform — identical architecture to PureRef & Figma!
    if (worldEl) {
      worldEl.style.transform = 'translate3d(' + vp.x.toFixed(2) + 'px, ' + vp.y.toFixed(2) + 'px, 0) scale(' + vp.zoom.toFixed(4) + ')';
    }
    if (forceSize && nodeMetaList.length) {
      for (let i = 0; i < nodeMetaList.length; i++) {
        layoutItemMeta(nodeMetaList[i], true);
      }
    }
    if (lastAppliedZoom !== vp.zoom) {
      lastAppliedZoom = vp.zoom;
      if (zoomLabelEl) zoomLabelEl.textContent = Math.round(vp.zoom * 100) + '%';
    }
    updateSelectionOverlay(false);
  }

  function scheduleViewportApply() {
    if (rafId) return;
    rafId = requestAnimationFrame(function () {
      rafId = 0;
      applyViewportTransform(false);
    });
  }

  function screenToWorld(clientX, clientY) {
    return {
      x: (clientX - cachedRect.left - vp.x) / vp.zoom,
      y: (clientY - cachedRect.top - vp.y) / vp.zoom
    };
  }

  function getViewportCenterWorld() {
    return {
      x: (cachedRect.width / 2 - vp.x) / vp.zoom,
      y: (cachedRect.height / 2 - vp.y) / vp.zoom
    };
  }

  function zoomAt(clientX, clientY, factor) {
    const px = clientX - cachedRect.left;
    const py = clientY - cachedRect.top;
    const nextZoom = RefUtils.clamp(vp.zoom * factor, MIN_ZOOM, MAX_ZOOM);
    const scale = nextZoom / vp.zoom;
    vp.x = px - (px - vp.x) * scale;
    vp.y = py - (py - vp.y) * scale;
    vp.zoom = nextZoom;
    scheduleViewportApply();
    RefState.setViewport(vp);
  }

  function setZoomCentered(nextZoom) {
    const rect = viewportEl.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    zoomAt(cx, cy, nextZoom / vp.zoom);
  }

  function resetZoom() {
    const b = RefState.getActiveBoard();
    const rect = viewportEl.getBoundingClientRect();
    vp = { x: rect.width / 2, y: rect.height / 2, zoom: 1 };
    if (b && b.items.length) {
      const bounds = RefUtils.boundsOfObjects(b.items);
      if (bounds) {
        vp.x = rect.width / 2 - (bounds.x + bounds.w / 2);
        vp.y = rect.height / 2 - (bounds.y + bounds.h / 2);
      }
    }
    applyViewportTransform();
    RefState.setViewport(vp);
  }

  function fitObjects(objs) {
    const rect = viewportEl.getBoundingClientRect();
    if (!objs || !objs.length || rect.width < 20) {
      resetZoom();
      return;
    }
    const bounds = RefUtils.boundsOfObjects(objs);
    const pad = 48;
    const scaleX = (rect.width - pad * 2) / Math.max(1, bounds.w);
    const scaleY = (rect.height - pad * 2) / Math.max(1, bounds.h);
    const nextZoom = RefUtils.clamp(Math.min(scaleX, scaleY), MIN_ZOOM, 2.2);
    vp.zoom = nextZoom;
    vp.x = rect.width / 2 - (bounds.x + bounds.w / 2) * nextZoom;
    vp.y = rect.height / 2 - (bounds.y + bounds.h / 2) * nextZoom;
    applyViewportTransform();
    RefState.setViewport(vp);
  }

  function fitAll() {
    const b = RefState.getActiveBoard();
    fitObjects(b ? b.items : []);
  }

  function fitSelection() {
    const sel = RefState.getSelectedItems();
    if (!sel.length) { fitAll(); return; }
    fitObjects(sel);
  }

  function setSpaceHeld(held) {
    if (spaceHeld === held) return;
    spaceHeld = held;
    updateCursorClass();
  }

  function updateCursorClass() {
    if (!viewportEl) return;
    const ui = RefState.getUI();
    const isPanTool = ui.activeTool === 'pan' && ui.workspace === 'moodboard';
    const isDraggingPan = interaction && interaction.mode === 'pan';
    const isCreate = ui.workspace === 'moodboard' && ui.activeTool !== 'select' && ui.activeTool !== 'pan';

    viewportEl.classList.toggle('is-panning', spaceHeld);
    viewportEl.classList.toggle('tool-pan', isPanTool);
    viewportEl.classList.toggle('tool-create', isCreate);

    if (isDraggingPan) {
      viewportEl.style.cursor = 'grabbing';
    } else if (spaceHeld || isPanTool) {
      viewportEl.style.cursor = 'grab';
    } else if (isCreate) {
      viewportEl.style.cursor = 'crosshair';
    } else {
      viewportEl.style.cursor = 'default';
    }

    if (panBadgeEl) {
      panBadgeEl.classList.toggle('is-hidden', !(spaceHeld || isPanTool));
    }

    // Briefly highlight the Moodboard Hand rail button when Space is held
    const handBtn = document.querySelector('#tool-rail [data-tool="pan"]');
    if (handBtn) {
      handBtn.classList.toggle('is-active', spaceHeld || isPanTool);
    }
  }

  function matchesSearch(item, q) {
    if (!q) return true;
    const ql = q.toLowerCase();
    const asset = item.assetId ? RefState.getAsset(item.assetId) : null;
    const haystack = [
      item.caption, item.text, item.title, item.name, item.hex, item.sourceUrl, item.label,
      asset ? asset.name : '',
      asset ? asset.description : '',
      asset && asset.tags ? asset.tags.join(' ') : '',
      asset ? asset.sourceUrl : ''
    ].filter(Boolean).join(' ').toLowerCase();
    return haystack.indexOf(ql) !== -1;
  }

  function clearGuides() {
    if (!guidesSvg || lastGuidesSig === '') return;
    lastGuidesSig = '';
    while (guidesSvg.firstChild) guidesSvg.removeChild(guidesSvg.firstChild);
  }

  function drawGuides(lines) {
    if (!guidesSvg) return;
    if (!lines || !lines.length) { clearGuides(); return; }
    const sig = lines.map(function (l) { return l.type + Math.round(l.pos); }).join('|');
    if (sig === lastGuidesSig) return;
    lastGuidesSig = sig;
    while (guidesSvg.firstChild) guidesSvg.removeChild(guidesSvg.firstChild);
    const ns = 'http://www.w3.org/2000/svg';
    for (let i = 0; i < lines.length; i++) {
      const l = lines[i];
      const line = document.createElementNS(ns, 'line');
      if (l.type === 'v') {
        const sx = Math.round(vp.x + l.pos * vp.zoom) + 0.5;
        line.setAttribute('x1', String(sx));
        line.setAttribute('y1', '0');
        line.setAttribute('x2', String(sx));
        line.setAttribute('y2', String(cachedRect.height || 2000));
      } else {
        const sy = Math.round(vp.y + l.pos * vp.zoom) + 0.5;
        line.setAttribute('x1', '0');
        line.setAttribute('y1', String(sy));
        line.setAttribute('x2', String(cachedRect.width || 2000));
        line.setAttribute('y2', String(sy));
      }
      line.setAttribute('stroke', '#4E8DF5');
      line.setAttribute('stroke-width', '1');
      line.setAttribute('stroke-dasharray', '4 3');
      guidesSvg.appendChild(line);
    }
  }

  function computeSnap(dragBounds, others) {
    const threshold = SNAP_THRESHOLD / vp.zoom;
    let dx = 0, dy = 0;
    let bestX = threshold + 0.01;
    let bestY = threshold + 0.01;
    let lineX = null, lineY = null;

    const myXs = [dragBounds.x, dragBounds.x + dragBounds.w / 2, dragBounds.x + dragBounds.w];
    const myYs = [dragBounds.y, dragBounds.y + dragBounds.h / 2, dragBounds.y + dragBounds.h];

    for (let i = 0; i < others.length; i++) {
      const o = others[i];
      const oXs = [o.x, o.x + o.w / 2, o.x + o.w];
      const oYs = [o.y, o.y + o.h / 2, o.y + o.h];
      for (let a = 0; a < 3; a++) {
        for (let b = 0; b < 3; b++) {
          const diffX = oXs[b] - myXs[a];
          if (Math.abs(diffX) < bestX) {
            bestX = Math.abs(diffX);
            dx = diffX;
            lineX = oXs[b];
          }
          const diffY = oYs[b] - myYs[a];
          if (Math.abs(diffY) < bestY) {
            bestY = Math.abs(diffY);
            dy = diffY;
            lineY = oYs[b];
          }
        }
      }
    }

    const guides = [];
    if (lineX !== null) guides.push({ type: 'v', pos: lineX });
    if (lineY !== null) guides.push({ type: 'h', pos: lineY });
    return { dx: dx, dy: dy, guides: guides };
  }

  function applyBoardBackground() {
    const b = RefState.getActiveBoard();
    const s = RefState.getState();
    if (!viewportEl || !b || !s) return;
    RefUtils.CANVAS_BACKGROUNDS.forEach(function (bg) { viewportEl.classList.remove(bg.id); });
    viewportEl.classList.add(b.background || 'bg-charcoal');
    viewportEl.classList.toggle('show-dots', s.settings.gridMode === 'dots');
    viewportEl.classList.toggle('show-lines', s.settings.gridMode === 'lines');
  }

  function render() {
    const b = RefState.getActiveBoard();
    const ui = RefState.getUI();
    const settings = RefState.getState().settings;
    if (!objectsEl || !b) return;

    applyBoardBackground();
    updateCursorClass();

    const isEmpty = b.items.length === 0;
    if (emptyEl) {
      emptyEl.classList.toggle('is-hidden', !isEmpty);
      const t = document.getElementById('canvas-empty-title');
      const sub = document.getElementById('canvas-empty-subtitle');
      if (ui.workspace === 'moodboard') {
        if (t) t.textContent = 'Start composing your moodboard';
        if (sub) sub.textContent = 'Pick a tool on the left rail for notes, swatches, headings, or sections—or import images.';
      } else {
        if (t) t.textContent = 'Drop references onto your canvas';
        if (sub) sub.textContent = 'Import local images, paste a URL, capture your Photoshop document, or press Add.';
      }
    }

    const sorted = b.items.slice().sort(function (a, c) {
      if (a.type === 'section' && c.type !== 'section') return -1;
      if (c.type === 'section' && a.type !== 'section') return 1;
      return (a.z || 0) - (c.z || 0);
    });

    const selSet = new Set(ui.selectedIds);
    const hasQuery = ui.searchQuery && ui.searchQuery.trim().length > 0;
    const frag = document.createDocumentFragment();
    itemNodeMap = new Map();
    nodeMetaList = [];

    sorted.forEach(function (item) {
      const el = document.createElement('div');
      el.className = 'board-item type-' + item.type;
      el.setAttribute('data-id', item.id);
      el.style.zIndex = item.type === 'section' ? 0 : (10 + (item.z || 0));
      itemNodeMap.set(item.id, el);

      if (selSet.has(item.id)) el.classList.add('is-selected');
      if (item.locked) el.classList.add('is-locked');
      if (hasQuery) {
        if (matchesSearch(item, ui.searchQuery)) el.classList.add('is-search-match');
        else el.classList.add('is-dimmed');
      }

      if (item.type === 'image') {
        renderImageItem(el, item, settings);
      } else if (item.type === 'section') {
        renderSectionItem(el, item);
      } else if (item.type === 'heading' || item.type === 'text') {
        renderTextItem(el, item);
      } else if (item.type === 'sticky') {
        renderStickyItem(el, item);
      } else if (item.type === 'swatch') {
        renderSwatchItem(el, item);
      } else if (item.type === 'palette') {
        renderPaletteItem(el, item);
      } else if (item.type === 'link') {
        renderLinkItem(el, item);
      } else if (item.type === 'separator') {
        renderSeparatorItem(el, item);
      } else if (item.type === 'shape') {
        renderShapeItem(el, item);
      } else if (item.type === 'arrow') {
        renderArrowItem(el, item);
      }

      // Badges (lock / group)
      if (item.locked || item.groupId) {
        const brow = document.createElement('div');
        brow.className = 'item-badge-row';
        if (item.groupId) {
          const gb = document.createElement('span');
          gb.className = 'item-badge';
          gb.innerHTML = RefIcons.icon('group', 10);
          brow.appendChild(gb);
        }
        if (item.locked) {
          const lb = document.createElement('span');
          lb.className = 'item-badge is-lock';
          lb.innerHTML = RefIcons.icon('lock', 10);
          brow.appendChild(lb);
        }
        el.appendChild(brow);
      }

      // (Selection outline & 8 handles are now rendered in screen-space #selection-overlay so they stay razor-sharp 1px at any zoom!)

      const textEl = (item.type === 'heading' || item.type === 'text')
        ? el.firstChild
        : (item.type === 'sticky' ? el.querySelector('.item-sticky-body') : null);
      const meta = {
        item: item,
        el: el,
        textEl: textEl,
        baseFontSize: item.fontSize || (item.type === 'heading' ? 24 : 13),
        lx: NaN, ly: NaN, lw: NaN, lh: NaN, lfs: NaN, hidden: false
      };
      el._refMeta = meta;
      nodeMetaList.push(meta);

      frag.appendChild(el);
    });

    objectsEl.innerHTML = '';
    objectsEl.appendChild(frag);
    refreshViewportRect();
    lastAppliedZoom = -1;
    selOverlaySig = '';
    applyViewportTransform(true);
    updateSelectionOverlay(true);
    updateOptimizeButton();
  }

  function renderImageItem(el, item, settings) {
    const asset = RefState.getAsset(item.assetId);
    const wrap = document.createElement('div');
    let fitClass = 'fit-contain';
    if (item.fit === 'cover') {
      fitClass = 'fit-cover';
    } else if (asset && asset.width && asset.height && item.w && item.h) {
      const aRatio = asset.width / asset.height;
      const iRatio = item.w / item.h;
      if (Math.abs(aRatio - iRatio) < 0.04) fitClass = 'fit-auto';
    }
    wrap.className = 'item-image-wrap ' + fitClass;

    if (!asset) {
      wrap.innerHTML = '<div class="item-missing">' + RefIcons.icon('image', 18) + '<span style="margin-top:6px">Missing asset</span></div>';
      el.appendChild(wrap);
      return;
    }

    const img = document.createElement('img');
    img.alt = asset.name || 'Reference';
    img.draggable = false;
    img.decoding = 'async';
    img.setAttribute('data-aid', asset.id);
    let triedFallback = false;
    img.onerror = function () {
      if (!triedFallback && asset.fileName && RefUXP.isUXP) {
        triedFallback = true;
        console.warn('[Refboard] plugin-data:/ failed, trying base64 fallback for', asset.fileName);
        RefStorage.resolveAssetUrl(asset, false, true).then(function (dataUrl) {
          if (dataUrl && img.isConnected) {
            resolvedUrls.set(asset.id, dataUrl);
            img.src = dataUrl;
          } else {
            wrap.innerHTML = '<div class="item-missing">' + RefIcons.icon('image', 18) + '<span style="margin-top:6px">' + RefUtils.escapeHtml(asset.name || 'Image failed to render') + '</span></div>';
          }
        });
        return;
      }
      console.error('[Refboard] image failed to render:', asset.name, asset.fileName);
      wrap.innerHTML = '<div class="item-missing">' + RefIcons.icon('image', 18) + '<span style="margin-top:6px">' + RefUtils.escapeHtml(asset.name || 'Image failed to render') + '</span></div>';
    };
    const cached = resolvedUrls.get(asset.id);
    if (cached) {
      img.src = cached;
      if (!asset.thumbName) enqueueThumb(asset);
    } else {
      // Always prefer lightweight cached thumbnail on the canvas for smooth 60fps pan/zoom
      RefStorage.resolveAssetUrl(asset, true).then(function (url) {
        if (url) {
          resolvedUrls.set(asset.id, url);
          if (img.isConnected) img.src = url;
          if (!asset.thumbName) enqueueThumb(asset);
        } else {
          wrap.innerHTML = '<div class="item-missing">' + RefIcons.icon('image', 18) + '<span style="margin-top:6px">Asset unavailable</span></div>';
        }
      });
    }
    wrap.appendChild(img);

    const capText = item.caption || (settings.showCaptions && asset.name ? '' : '');
    if (capText) {
      const cap = document.createElement('div');
      cap.className = 'item-image-caption';
      cap.textContent = capText;
      wrap.appendChild(cap);
    }
    el.appendChild(wrap);
  }

  function renderSectionItem(el, item) {
    const sec = document.createElement('div');
    sec.className = 'item-section';
    if (item.borderColor) sec.style.borderColor = item.borderColor;
    if (item.fill) sec.style.background = item.fill;
    const header = document.createElement('div');
    header.className = 'item-section-header';
    if (editingId === item.id) {
      const inp = document.createElement('input');
      inp.className = 'insp-input';
      inp.style.height = '20px';
      inp.style.width = '180px';
      inp.value = item.title || 'Section';
      header.appendChild(inp);
      setTimeout(function () { inp.focus(); inp.select(); }, 0);
      const commit = function () {
        editingId = null;
        RefState.updateItem(item.id, { title: inp.value.trim() || 'Section' });
      };
      inp.onblur = commit;
      inp.onkeydown = function (ev) {
        ev.stopPropagation();
        if (ev.key === 'Enter') commit();
        if (ev.key === 'Escape') { editingId = null; render(); }
      };
    } else {
      header.textContent = item.title || 'Section';
    }
    sec.appendChild(header);
    el.appendChild(sec);
  }

  function renderTextItem(el, item) {
    const box = document.createElement('div');
    box.className = 'item-text-box' + (item.type === 'heading' ? ' is-heading' : '');
    box.style.fontSize = (item.fontSize || (item.type === 'heading' ? 24 : 13)) + 'px';
    box.style.color = item.color || (item.type === 'heading' ? '#ECECEF' : '#B6B6C2');
    box.style.textAlign = item.align || 'left';
    box.style.fontWeight = item.fontWeight || (item.type === 'heading' ? '600' : '400');

    if (editingId === item.id) {
      const ta = document.createElement('textarea');
      ta.className = 'item-text-editor';
      ta.value = item.text || '';
      box.appendChild(ta);
      setTimeout(function () { ta.focus(); ta.select(); }, 0);
      const commit = function () {
        editingId = null;
        RefState.updateItem(item.id, { text: ta.value });
      };
      ta.onblur = commit;
      ta.onkeydown = function (ev) {
        ev.stopPropagation();
        if (ev.key === 'Escape') { editingId = null; render(); }
      };
    } else {
      box.style.whiteSpace = 'pre-wrap';
      box.textContent = item.text || (item.type === 'heading' ? 'Heading' : 'Double-click to edit text…');
    }
    el.appendChild(box);
  }

  function renderStickyItem(el, item) {
    const note = document.createElement('div');
    note.className = 'item-sticky';
    note.style.background = item.bg || '#E6DEC8';
    note.style.color = item.fg || '#23201A';

    const lbl = document.createElement('div');
    lbl.className = 'item-sticky-label';
    lbl.textContent = item.label || 'Note';
    note.appendChild(lbl);

    const body = document.createElement('div');
    body.className = 'item-sticky-body';
    if (editingId === item.id) {
      const ta = document.createElement('textarea');
      ta.className = 'item-text-editor';
      ta.value = item.text || '';
      body.appendChild(ta);
      setTimeout(function () { ta.focus(); ta.select(); }, 0);
      const commit = function () {
        editingId = null;
        RefState.updateItem(item.id, { text: ta.value });
      };
      ta.onblur = commit;
      ta.onkeydown = function (ev) {
        ev.stopPropagation();
        if (ev.key === 'Escape') { editingId = null; render(); }
      };
    } else {
      body.textContent = item.text || 'Double-click to write a note…';
    }
    note.appendChild(body);
    el.appendChild(note);
  }

  function renderSwatchItem(el, item) {
    const hex = RefUtils.normalizeHex(item.hex) || '#4E8DF5';
    const wrap = document.createElement('div');
    wrap.className = 'item-swatch';
    const chip = document.createElement('div');
    chip.className = 'item-swatch-chip';
    chip.style.background = hex;
    wrap.appendChild(chip);

    const meta = document.createElement('div');
    meta.className = 'item-swatch-meta';
    const name = document.createElement('div');
    name.className = 'item-swatch-name';
    name.textContent = item.name || 'Swatch';
    meta.appendChild(name);

    const row = document.createElement('div');
    row.className = 'item-swatch-row';
    const code = document.createElement('span');
    code.className = 'item-swatch-hex';
    code.textContent = hex;
    const cp = document.createElement('div'); cp.setAttribute('role', 'button'); cp.tabIndex = 0;
    cp.className = 'item-swatch-copy';
    cp.textContent = 'Copy';
    cp.addEventListener('mousedown', function (ev) { ev.stopPropagation(); });
    cp.addEventListener('click', async function (ev) {
      ev.stopPropagation();
      const ok = await RefUXP.copyText(hex);
      RefUI.toast(ok ? 'Copied ' + hex : 'Could not copy to clipboard', ok ? 'success' : 'error');
    });
    row.appendChild(code);
    row.appendChild(cp);
    meta.appendChild(row);
    wrap.appendChild(meta);
    el.appendChild(wrap);
  }

  function renderPaletteItem(el, item) {
    const wrap = document.createElement('div');
    wrap.className = 'item-palette';
    const hdr = document.createElement('div');
    hdr.className = 'item-palette-header';
    hdr.innerHTML = '<span>' + RefUtils.escapeHtml(item.name || 'Palette') + '</span><span>' + (item.colors ? item.colors.length : 0) + ' colors</span>';
    wrap.appendChild(hdr);

    const row = document.createElement('div');
    row.className = 'item-palette-swatches';
    (item.colors || []).forEach(function (hex) {
      const cell = document.createElement('div');
      cell.className = 'item-palette-cell';
      cell.style.background = hex;
      cell.title = 'Click to copy ' + hex;
      cell.innerHTML = '<span>' + hex + '</span>';
      cell.addEventListener('mousedown', function (ev) { ev.stopPropagation(); });
      cell.addEventListener('click', async function (ev) {
        ev.stopPropagation();
        const ok = await RefUXP.copyText(hex);
        RefUI.toast(ok ? 'Copied ' + hex : 'Copy failed', ok ? 'success' : 'error');
      });
      row.appendChild(cell);
    });
    wrap.appendChild(row);
    el.appendChild(wrap);
  }

  function renderLinkItem(el, item) {
    const wrap = document.createElement('div');
    wrap.className = 'item-link';
    const dom = RefUtils.extractDomain(item.sourceUrl || '');
    wrap.innerHTML =
      '<div class="item-link-domain">' + RefUtils.escapeHtml(dom) + '</div>' +
      '<div class="item-link-title">' + RefUtils.escapeHtml(item.title || dom || 'Website Reference') + '</div>' +
      '<div class="item-link-desc">' + RefUtils.escapeHtml(item.text || item.sourceUrl || '') + '</div>' +
      '<div class="item-link-footer"><span>Web Reference</span><span>Double-click to open</span></div>';
    el.appendChild(wrap);
  }

  function renderSeparatorItem(el, item) {
    const wrap = document.createElement('div');
    wrap.className = 'item-separator';
    const col = item.color || '#6B6B7A';
    const thick = item.thickness || 1.5;

    if (typeof item.x1 === 'number' && typeof item.y1 === 'number' && typeof item.x2 === 'number' && typeof item.y2 === 'number') {
      const w = Math.max(1, item.w || 100);
      const h = Math.max(1, item.h || 14);
      const ns = 'http://www.w3.org/2000/svg';
      const svg = document.createElementNS(ns, 'svg');
      svg.setAttribute('class', 'item-separator-svg');
      svg.setAttribute('viewBox', '0 0 ' + w + ' ' + h);
      const line = document.createElementNS(ns, 'line');
      line.setAttribute('x1', String(item.x1 * w));
      line.setAttribute('y1', String(item.y1 * h));
      line.setAttribute('x2', String(item.x2 * w));
      line.setAttribute('y2', String(item.y2 * h));
      line.setAttribute('stroke', col);
      line.setAttribute('stroke-width', String(thick));
      line.setAttribute('stroke-linecap', 'round');
      line.setAttribute('vector-effect', 'non-scaling-stroke');
      svg.appendChild(line);
      wrap.appendChild(svg);
    } else {
      const line = document.createElement('div');
      line.className = 'item-separator-line';
      if (item.color) line.style.background = item.color;
      line.style.height = thick + 'px';
      wrap.appendChild(line);
    }
    el.appendChild(wrap);
  }

  function renderShapeItem(el, item) {
    const s = document.createElement('div');
    s.className = 'item-shape';
    s.style.background = item.fill || 'rgba(78, 141, 245, 0.08)';
    s.style.border = (item.strokeWidth || 1.5) + 'px solid ' + (item.stroke || '#4E8DF5');
    s.style.borderRadius = item.shapeKind === 'circle' ? '9999px' : ((item.radius != null ? item.radius : 6) + 'px');
    el.appendChild(s);
  }

  function renderArrowItem(el, item) {
    const col = item.color || '#4E8DF5';
    const w = Math.max(1, item.w || 100);
    const h = Math.max(1, item.h || 100);
    const x1 = (typeof item.x1 === 'number' ? item.x1 : 0.06) * w;
    const y1 = (typeof item.y1 === 'number' ? item.y1 : 0.88) * h;
    const x2 = (typeof item.x2 === 'number' ? item.x2 : 0.92) * w;
    const y2 = (typeof item.y2 === 'number' ? item.y2 : 0.10) * h;

    // Draw arrowhead geometry directly in true pixel space (zero non-uniform distortion at any angle!)
    const angle = Math.atan2(y2 - y1, x2 - x1);
    const headLen = 11;
    const spread = Math.PI / 6.5;
    const ax = x2 - headLen * Math.cos(angle - spread);
    const ay = y2 - headLen * Math.sin(angle - spread);
    const bx = x2 - headLen * Math.cos(angle + spread);
    const by = y2 - headLen * Math.sin(angle + spread);
    const sx2 = x2 - (headLen * 0.65) * Math.cos(angle);
    const sy2 = y2 - (headLen * 0.65) * Math.sin(angle);

    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('class', 'item-arrow-svg');
    svg.setAttribute('viewBox', '0 0 ' + w + ' ' + h);

    const line = document.createElementNS(ns, 'line');
    line.setAttribute('x1', String(x1));
    line.setAttribute('y1', String(y1));
    line.setAttribute('x2', String(sx2));
    line.setAttribute('y2', String(sy2));
    line.setAttribute('stroke', col);
    line.setAttribute('stroke-width', '2.5');
    line.setAttribute('stroke-linecap', 'round');
    svg.appendChild(line);

    const head = document.createElementNS(ns, 'polygon');
    head.setAttribute('points', x2 + ',' + y2 + ' ' + ax + ',' + ay + ' ' + bx + ',' + by);
    head.setAttribute('fill', col);
    svg.appendChild(head);

    el.appendChild(svg);
  }

  /* Constrain line endpoints to 0/45/90 degrees when Shift held, or near-axis snap */
  function constrainLineEnd(start, end, shiftKey) {
    const dx = end.x - start.x;
    const dy = end.y - start.y;
    if (shiftKey) {
      const len = Math.hypot(dx, dy);
      if (len < 1) return { x: end.x, y: end.y };
      const angle = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
      return {
        x: start.x + Math.cos(angle) * len,
        y: start.y + Math.sin(angle) * len
      };
    }
    // Gentle straight-axis snap when dragging almost perfectly horizontal/vertical
    const snapPx = 5 / vp.zoom;
    if (Math.abs(dy) < snapPx && Math.abs(dx) > snapPx * 2) {
      return { x: end.x, y: start.y };
    }
    if (Math.abs(dx) < snapPx && Math.abs(dy) > snapPx * 2) {
      return { x: start.x, y: end.y };
    }
    return { x: end.x, y: end.y };
  }

  function worldToScreen(pt) {
    return {
      x: vp.x + pt.x * vp.zoom,
      y: vp.y + pt.y * vp.zoom
    };
  }

  function drawToolPreview(tool, startWorld, curWorld, shiftKey) {
    if (!guidesSvg) return;
    lastGuidesSig = '__draw__';
    while (guidesSvg.firstChild) guidesSvg.removeChild(guidesSvg.firstChild);
    const ns = 'http://www.w3.org/2000/svg';
    const s1 = worldToScreen(startWorld);

    if (tool === 'separator' || tool === 'arrow') {
      const endWorld = constrainLineEnd(startWorld, curWorld, shiftKey);
      const s2 = worldToScreen(endWorld);
      if (tool === 'arrow') {
        const defs = document.createElementNS(ns, 'defs');
        const marker = document.createElementNS(ns, 'marker');
        marker.setAttribute('id', 'preview_arr');
        marker.setAttribute('markerWidth', '9');
        marker.setAttribute('markerHeight', '9');
        marker.setAttribute('refX', '7.5');
        marker.setAttribute('refY', '4.5');
        marker.setAttribute('orient', 'auto');
        const head = document.createElementNS(ns, 'path');
        head.setAttribute('d', 'M0,0.5 L8.5,4.5 L0,8.5 Z');
        head.setAttribute('fill', '#4E8DF5');
        marker.appendChild(head);
        defs.appendChild(marker);
        guidesSvg.appendChild(defs);
      }
      const line = document.createElementNS(ns, 'line');
      line.setAttribute('x1', String(s1.x));
      line.setAttribute('y1', String(s1.y));
      line.setAttribute('x2', String(s2.x));
      line.setAttribute('y2', String(s2.y));
      line.setAttribute('stroke', tool === 'arrow' ? '#4E8DF5' : '#9AA0B2');
      line.setAttribute('stroke-width', tool === 'arrow' ? '2.5' : '2');
      line.setAttribute('stroke-linecap', 'round');
      if (tool === 'arrow') line.setAttribute('marker-end', 'url(#preview_arr)');
      guidesSvg.appendChild(line);

      // Endpoint dots for crisp Photoshop-like feedback
      [s1, s2].forEach(function (pt) {
        const dot = document.createElementNS(ns, 'circle');
        dot.setAttribute('cx', String(pt.x));
        dot.setAttribute('cy', String(pt.y));
        dot.setAttribute('r', '3.5');
        dot.setAttribute('fill', '#FFFFFF');
        dot.setAttribute('stroke', '#4E8DF5');
        dot.setAttribute('stroke-width', '1.5');
        guidesSvg.appendChild(dot);
      });
      return;
    }

    // Box-based tools (shape, section, sticky, text, heading, swatch)
    let x1 = startWorld.x, y1 = startWorld.y, x2 = curWorld.x, y2 = curWorld.y;
    if (shiftKey && tool === 'shape') {
      const dx = x2 - x1, dy = y2 - y1;
      const side = Math.max(Math.abs(dx), Math.abs(dy));
      x2 = x1 + (dx >= 0 ? side : -side);
      y2 = y1 + (dy >= 0 ? side : -side);
    }
    const p1 = worldToScreen({ x: Math.min(x1, x2), y: Math.min(y1, y2) });
    const p2 = worldToScreen({ x: Math.max(x1, x2), y: Math.max(y1, y2) });
    const pw = Math.max(1, p2.x - p1.x);
    const ph = Math.max(1, p2.y - p1.y);

    const rect = document.createElementNS(ns, 'rect');
    rect.setAttribute('x', String(p1.x));
    rect.setAttribute('y', String(p1.y));
    rect.setAttribute('width', String(pw));
    rect.setAttribute('height', String(ph));
    rect.setAttribute('rx', tool === 'section' ? '6' : '4');
    rect.setAttribute('fill', tool === 'sticky' ? 'rgba(230, 222, 200, 0.22)' : 'rgba(78, 141, 245, 0.12)');
    rect.setAttribute('stroke', '#4E8DF5');
    rect.setAttribute('stroke-width', '1.5');
    if (tool === 'section') rect.setAttribute('stroke-dasharray', '5 4');
    guidesSvg.appendChild(rect);
  }

  function createToolItemFromDrag(tool, startWorld, endWorld, shiftKey) {
    let created = null;

    if (tool === 'separator' || tool === 'arrow') {
      const endPt = constrainLineEnd(startWorld, endWorld, shiftKey);
      const minX = Math.min(startWorld.x, endPt.x);
      const minY = Math.min(startWorld.y, endPt.y);
      const rawW = Math.abs(endPt.x - startWorld.x);
      const rawH = Math.abs(endPt.y - startWorld.y);
      const pad = 6; // generous clickable hit box even for perfectly horizontal/vertical lines
      const boxW = Math.max(16, Math.round(rawW + (rawW < 12 ? pad * 2 : 0)));
      const boxH = Math.max(14, Math.round(rawH + (rawH < 12 ? pad * 2 : 0)));
      const ox = rawW < 12 ? Math.round(minX - (boxW - rawW) / 2) : Math.round(minX);
      const oy = rawH < 12 ? Math.round(minY - (boxH - rawH) / 2) : Math.round(minY);
      const x1 = (startWorld.x - ox) / boxW;
      const y1 = (startWorld.y - oy) / boxH;
      const x2 = (endPt.x - ox) / boxW;
      const y2 = (endPt.y - oy) / boxH;

      if (tool === 'separator') {
        created = RefState.addItem({
          type: 'separator',
          x: ox, y: oy, w: boxW, h: boxH,
          x1: x1, y1: y1, x2: x2, y2: y2,
          color: '#6B6B7A', thickness: 1.5
        });
      } else {
        created = RefState.addItem({
          type: 'arrow',
          x: ox, y: oy, w: boxW, h: boxH,
          x1: x1, y1: y1, x2: x2, y2: y2,
          color: '#4E8DF5'
        });
      }
    } else {
      let x1 = startWorld.x, y1 = startWorld.y, x2 = endWorld.x, y2 = endWorld.y;
      if (shiftKey && tool === 'shape') {
        const dx = x2 - x1, dy = y2 - y1;
        const side = Math.max(Math.abs(dx), Math.abs(dy));
        x2 = x1 + (dx >= 0 ? side : -side);
        y2 = y1 + (dy >= 0 ? side : -side);
      }
      const x = Math.round(Math.min(x1, x2));
      const y = Math.round(Math.min(y1, y2));
      const w = Math.max(tool === 'heading' ? 120 : 40, Math.round(Math.abs(x2 - x1)));
      const h = Math.max(tool === 'heading' ? 36 : 32, Math.round(Math.abs(y2 - y1)));

      if (tool === 'section') {
        created = RefState.addItem({ type: 'section', x: x, y: y, w: w, h: h, title: 'New Section', borderColor: '#454552' });
      } else if (tool === 'shape') {
        created = RefState.addItem({ type: 'shape', x: x, y: y, w: w, h: h, shapeKind: 'rect', fill: 'rgba(78, 141, 245, 0.08)', stroke: '#4E8DF5', strokeWidth: 1.5, radius: 6 });
      } else if (tool === 'sticky') {
        created = RefState.addItem({ type: 'sticky', x: x, y: y, w: Math.max(120, w), h: Math.max(90, h), label: 'Note', text: 'Key visual takeaway…', tone: 'paper', bg: '#E6DEC8', fg: '#23201A' });
      } else if (tool === 'heading') {
        created = RefState.addItem({ type: 'heading', x: x, y: y, w: Math.max(140, w), h: Math.max(38, h), text: 'Section Heading', fontSize: 24, color: '#ECECEF', align: 'left' });
      } else if (tool === 'text') {
        created = RefState.addItem({ type: 'text', x: x, y: y, w: Math.max(140, w), h: Math.max(48, h), text: 'Double-click to add creative notes, typography specs, or direction.', fontSize: 13, color: '#B2B2BE', align: 'left' });
      } else if (tool === 'swatch') {
        created = RefState.addItem({ type: 'swatch', x: x, y: y, w: Math.max(76, w), h: Math.max(96, h), name: 'Primary Accent', hex: '#4E8DF5' });
      }
    }

    if (created) {
      RefState.setUI({ activeTool: 'select' }, 'tool');
      RefState.selectIds([created.id]);
      if (tool === 'heading' || tool === 'text' || tool === 'sticky') {
        editingId = created.id;
        render();
      }
    }
  }

  function createToolItemAt(tool, worldPt) {
    let created = null;
    if (tool === 'heading') {
      created = RefState.addItem({ type: 'heading', x: Math.round(worldPt.x - 120), y: Math.round(worldPt.y - 22), w: 280, h: 44, text: 'Section Heading', fontSize: 24, color: '#ECECEF', align: 'left' });
    } else if (tool === 'text') {
      created = RefState.addItem({ type: 'text', x: Math.round(worldPt.x - 120), y: Math.round(worldPt.y - 36), w: 260, h: 80, text: 'Double-click to add creative notes, typography specs, or direction.', fontSize: 13, color: '#B2B2BE', align: 'left' });
    } else if (tool === 'sticky') {
      created = RefState.addItem({ type: 'sticky', x: Math.round(worldPt.x - 100), y: Math.round(worldPt.y - 70), w: 200, h: 140, label: 'Note', text: 'Key visual takeaway…', tone: 'paper', bg: '#E6DEC8', fg: '#23201A' });
    } else if (tool === 'swatch') {
      created = RefState.addItem({ type: 'swatch', x: Math.round(worldPt.x - 56), y: Math.round(worldPt.y - 70), w: 112, h: 140, name: 'Primary Accent', hex: '#4E8DF5' });
    } else if (tool === 'section') {
      created = RefState.addItem({ type: 'section', x: Math.round(worldPt.x - 200), y: Math.round(worldPt.y - 140), w: 400, h: 280, title: 'New Section', borderColor: '#454552' });
    } else if (tool === 'separator') {
      created = RefState.addItem({ type: 'separator', x: Math.round(worldPt.x - 160), y: Math.round(worldPt.y - 6), w: 320, h: 12, color: '#4B4B58', thickness: 1 });
    } else if (tool === 'shape') {
      created = RefState.addItem({ type: 'shape', x: Math.round(worldPt.x - 80), y: Math.round(worldPt.y - 60), w: 160, h: 120, shapeKind: 'rect', fill: 'rgba(78, 141, 245, 0.08)', stroke: '#4E8DF5', strokeWidth: 1.5, radius: 6 });
    } else if (tool === 'arrow') {
      created = RefState.addItem({ type: 'arrow', x: Math.round(worldPt.x - 60), y: Math.round(worldPt.y - 50), w: 120, h: 100, color: '#4E8DF5' });
    }
    if (created) {
      RefState.setUI({ activeTool: 'select' }, 'tool');
      RefState.selectIds([created.id]);
      if (tool === 'heading' || tool === 'text' || tool === 'sticky') {
        editingId = created.id;
        render();
      }
    }
  }

  function showContextMenu(clientX, clientY, hitItem) {
    const ui = RefState.getUI();
    if (hitItem) {
      if (ui.selectedIds.indexOf(hitItem.id) === -1) {
        RefState.selectIds([hitItem.id]);
      }
      const sel = RefState.getSelectedItems();
      const b = RefState.getActiveBoard();
      const otherBoards = RefState.getState().boards.filter(function (x) { return x.id !== b.id; });
      const menuItems = [];

      if (hitItem.type === 'image') {
        menuItems.push({ label: 'Focus / Compare View', icon: 'maximize', action: function () { RefModals.openLightbox(hitItem.id); } });
        menuItems.push({ label: 'Extract Colour Palette', icon: 'palette', action: function () { RefApp.extractPaletteFromItem(hitItem); } });
        menuItems.push({ label: 'Toggle Fit / Fill', icon: 'fit', action: function () { RefState.updateItem(hitItem.id, { fit: hitItem.fit === 'cover' ? 'contain' : 'cover' }); } });
        menuItems.push({ divider: true });
        if (RefPS.isAvailable()) {
          menuItems.push({ label: 'Place in Active PS Document', icon: 'ps', action: function () { RefApp.placeItemInPS(hitItem); } });
          menuItems.push({ label: 'Open in New PS Document', icon: 'external', action: function () { RefApp.openItemInNewPS(hitItem); } });
          menuItems.push({ divider: true });
        }
      } else if (hitItem.type === 'swatch') {
        menuItems.push({ label: 'Copy HEX (' + hitItem.hex + ')', icon: 'copy', action: async function () { await RefUXP.copyText(hitItem.hex); RefUI.toast('Copied ' + hitItem.hex, 'success'); } });
        menuItems.push({ divider: true });
      } else if (hitItem.type === 'link' && hitItem.sourceUrl) {
        menuItems.push({ label: 'Open URL in Browser', icon: 'external', action: function () { RefUXP.openExternalUrl(hitItem.sourceUrl); } });
        menuItems.push({ divider: true });
      }

      menuItems.push(
        { label: 'Duplicate', icon: 'copy', hint: 'Ctrl+D', action: function () { RefState.duplicateSelected(); } },
        { label: sel.every(function (i) { return i.locked; }) ? 'Unlock' : 'Lock', icon: sel.every(function (i) { return i.locked; }) ? 'unlock' : 'lock', action: function () { RefState.toggleLockSelected(); } },
        { divider: true },
        { label: 'Rotate 90° CW', icon: 'rotateCw', hint: 'R', action: function () { rotateSelected(90); } },
        { label: 'Rotate 90° CCW', icon: 'rotateCcw', hint: 'Shift+R', action: function () { rotateSelected(-90); } }
      );
      if (sel.some(function (i) { return !!i.rotation; })) {
        menuItems.push({ label: 'Reset Rotation', action: function () { resetRotationSelected(); } });
      }
      menuItems.push(
        { divider: true },
        { label: 'Bring to Front', icon: 'bringFront', action: function () { RefState.reorderSelected('front'); } },
        { label: 'Bring Forward', action: function () { RefState.reorderSelected('forward'); } },
        { label: 'Send Backward', action: function () { RefState.reorderSelected('backward'); } },
        { label: 'Send to Back', icon: 'sendBack', action: function () { RefState.reorderSelected('back'); } }
      );

      if (sel.length >= 2) {
        menuItems.push({ divider: true });
        menuItems.push({ label: 'Group Selected', icon: 'group', action: function () { RefState.groupSelected(); } });
      }
      if (sel.some(function (i) { return !!i.groupId; })) {
        menuItems.push({ label: 'Ungroup', icon: 'ungroup', action: function () { RefState.ungroupSelected(); } });
      }

      if (otherBoards.length) {
        menuItems.push({ divider: true });
        menuItems.push({ section: 'Move to Board' });
        otherBoards.slice(0, 5).forEach(function (ob) {
          menuItems.push({
            label: ob.name,
            swatch: ob.color,
            action: function () {
              const moved = RefState.moveItemsToBoard(RefState.getUI().selectedIds, ob.id);
              RefUI.toast('Moved ' + moved + ' item' + (moved === 1 ? '' : 's') + ' to ' + ob.name, 'success');
            }
          });
        });
      }

      menuItems.push(
        { divider: true },
        { label: 'Delete', icon: 'trash', hint: 'Del', danger: true, action: function () { RefState.deleteSelected(); } }
      );
      RefUI.openMenu({ x: clientX, y: clientY }, menuItems, { minWidth: 210 });
    } else {
      const worldPt = screenToWorld(clientX, clientY);
      RefUI.openMenu({ x: clientX, y: clientY }, [
        { label: 'Import Images…', icon: 'upload', action: function () { RefApp.importImagesInteractive(worldPt); } },
        { label: 'Paste from Clipboard', icon: 'clipboard', action: function () { RefApp.pasteFromClipboard(worldPt); } },
        { label: 'Add Image URL…', icon: 'link', action: function () { RefModals.openAddUrlModal('image', worldPt); } },
        { divider: true },
        { label: 'Add Sticky Note', icon: 'sticky', action: function () { createToolItemAt('sticky', worldPt); } },
        { label: 'Add Text Block', icon: 'type', action: function () { createToolItemAt('text', worldPt); } },
        { label: 'Add Colour Swatch', icon: 'swatch', action: function () { createToolItemAt('swatch', worldPt); } },
        { label: 'Add Section Frame', icon: 'section', action: function () { createToolItemAt('section', worldPt); } },
        { divider: true },
        { label: 'Select All', hint: 'Ctrl+A', action: function () { RefState.selectAll(); } },
        { label: 'Fit All to Screen', icon: 'fit', hint: 'F', action: fitAll },
        { label: 'Reset Zoom (100%)', action: resetZoom }
      ], { minWidth: 204 });
    }
  }

  function bindEvents() {
    viewportEl.addEventListener('wheel', function (ev) {
      ev.preventDefault();
      setInteracting(true);
      // Normalize Windows mouse wheel line units (deltaMode === 1) vs trackpad pixel units
      const mult = ev.deltaMode === 1 ? 18 : (ev.deltaMode === 2 ? 120 : 1);
      const dx = (ev.deltaX || 0) * mult;
      const dy = (ev.deltaY || 0) * mult;

      if (ev.ctrlKey || ev.metaKey) {
        // Smooth exponential cursor-centered zoom
        const factor = Math.exp(-dy * 0.0022);
        zoomAt(ev.clientX, ev.clientY, factor);
      } else {
        // Plain wheel/trackpad pans smoothly; Shift+wheel scrolls horizontally
        if (ev.shiftKey && dx === 0) {
          vp.x -= dy;
        } else {
          vp.x -= dx;
          vp.y -= dy;
        }
        scheduleViewportApply();
        RefState.setViewport(vp);
      }
      setInteracting(false);
    }, { passive: false });

    window.addEventListener('resize', function () {
      refreshViewportRect();
      scheduleViewportApply();
    });

    window.addEventListener('blur', function () {
      if (spaceHeld) setSpaceHeld(false);
    });

    viewportEl.addEventListener('mousedown', function (ev) {
      if (ev.target.closest('.zoom-hud') || ev.target.closest('.hud-left-stack') || ev.target.closest('.canvas-empty')) {
        return;
      }
      // Keep canvas focused so Space/Delete/Ctrl+D shortcuts work immediately
      if (!editingId && typeof viewportEl.focus === 'function') {
        try { viewportEl.focus(); } catch (e) { }
      }
      if (editingId && !ev.target.closest('.item-text-editor') && !ev.target.closest('.item-section-header')) {
        return;
      }
      if (ev.button === 1 || spaceHeld || (RefState.getUI().workspace === 'moodboard' && RefState.getUI().activeTool === 'pan')) {
        ev.preventDefault();
        interaction = { mode: 'pan', startX: ev.clientX, startY: ev.clientY, origX: vp.x, origY: vp.y };
        viewportEl.classList.add('is-dragging-canvas');
        viewportEl.style.cursor = 'grabbing';
        setInteracting(true);
        return;
      }
      if (ev.button !== 0) return;

      // Rotation handle?
      const rotEl = ev.target.closest('[data-rotate]');
      if (rotEl) {
        ev.stopPropagation();
        ev.preventDefault();
        const itemId = rotEl.getAttribute('data-item-id');
        const item = RefState.getActiveBoard().items.find(function (i) { return i.id === itemId; });
        if (!item || item.locked) return;
        refreshViewportRect();
        RefState.pushUndo();
        const cx = cachedRect.left + vp.x + (item.x + item.w / 2) * vp.zoom;
        const cy = cachedRect.top + vp.y + (item.y + item.h / 2) * vp.zoom;
        const startCur = rotatedRotateCursor(rotEl.getAttribute('data-rotate-side') || 'n', item.rotation || 0);
        interaction = {
          mode: 'rotate',
          itemId: itemId,
          side: rotEl.getAttribute('data-rotate-side') || 'n',
          cx: cx,
          cy: cy,
          startAngle: Math.atan2(ev.clientY - cy, ev.clientX - cx),
          origRot: item.rotation || 0,
          lastCursor: startCur
        };
        viewportEl.classList.add('is-rotating');
        viewportEl.style.cursor = startCur;
        setInteracting(true);
        showAngleBadge(ev.clientX, ev.clientY, item.rotation || 0);
        return;
      }

      // Resize handle or full-edge strip?
      const handleEl = ev.target.closest('[data-handle]');
      if (handleEl) {
        ev.stopPropagation();
        const itemId = handleEl.getAttribute('data-item-id');
        const dir = handleEl.getAttribute('data-handle');
        const item = RefState.getActiveBoard().items.find(function (i) { return i.id === itemId; });
        if (!item || item.locked) return;
        refreshViewportRect();
        RefState.pushUndo();
        interaction = {
          mode: 'resize',
          dir: dir,
          itemId: itemId,
          startW: screenToWorld(ev.clientX, ev.clientY),
          orig: { x: item.x, y: item.y, w: item.w, h: item.h, rotation: item.rotation || 0 },
          aspect: item.w / Math.max(1, item.h),
          keepAspect: item.type === 'image'
        };
        setInteracting(true);
        return;
      }

      // Moodboard creation tool active? Photoshop-style click-and-drag draw!
      const ui = RefState.getUI();
      if (ui.workspace === 'moodboard' && ui.activeTool !== 'select' && ui.activeTool !== 'pan') {
        refreshViewportRect();
        const startWorld = screenToWorld(ev.clientX, ev.clientY);
        interaction = {
          mode: 'draw',
          tool: ui.activeTool,
          startWorld: startWorld,
          curWorld: startWorld,
          startClientX: ev.clientX,
          startClientY: ev.clientY,
          dragged: false
        };
        setInteracting(true);
        return;
      }

      const itemEl = ev.target.closest('.board-item');
      if (itemEl) {
        const id = itemEl.getAttribute('data-id');
        const already = ui.selectedIds.indexOf(id) !== -1;
        if (ev.shiftKey) {
          RefState.selectIds([id], true);
        } else if (!already) {
          RefState.selectIds([id], false);
        }
        const selected = RefState.getSelectedItems();
        if (selected.length && !selected.every(function (i) { return i.locked; })) {
          refreshViewportRect();
          const b = RefState.getActiveBoard();
          const startWorld = screenToWorld(ev.clientX, ev.clientY);
          const selSet = new Set(RefState.getUI().selectedIds);
          const others = b.items.filter(function (i) { return !selSet.has(i.id); });
          interaction = {
            mode: 'drag',
            startWorld: startWorld,
            moved: false,
            items: selected.filter(function (i) { return !i.locked; }).map(function (i) {
              return { id: i.id, obj: i, el: itemNodeMap.get(i.id) || null, origX: i.x, origY: i.y, w: i.w, h: i.h };
            }),
            others: others
          };
        }
        return;
      }

      // Start marquee selection
      if (!ev.shiftKey) RefState.clearSelection();
      const rect = viewportEl.getBoundingClientRect();
      interaction = {
        mode: 'marquee',
        startClientX: ev.clientX,
        startClientY: ev.clientY,
        startX: ev.clientX - rect.left,
        startY: ev.clientY - rect.top,
        startWorld: screenToWorld(ev.clientX, ev.clientY)
      };
    });

    function flushPointerMove() {
      moveRafId = 0;
      const ev = pendingMoveEv;
      if (!interaction || !ev) return;
      pokeFpsMeter();

      if (interaction.mode === 'pan') {
        vp.x = interaction.origX + (ev.clientX - interaction.startX);
        vp.y = interaction.origY + (ev.clientY - interaction.startY);
        applyViewportTransform(false);
        return;
      }
      if (interaction.mode === 'drag') {
        const cur = screenToWorld(ev.clientX, ev.clientY);
        let dx = cur.x - interaction.startWorld.x;
        let dy = cur.y - interaction.startWorld.y;
        if (!interaction.moved && (dx * dx + dy * dy) > 4) {
          interaction.moved = true;
          RefState.pushUndo();
          setInteracting(true);
          for (let i = 0; i < interaction.items.length; i++) {
            if (interaction.items[i].el) interaction.items[i].el.classList.add('is-dragging');
          }
        }
        if (!interaction.moved) return;

        // Snap only against other items when enabled (skip while Alt held)
        const settings = RefState.getState().settings;
        if (settings.snapEnabled && interaction.others.length && !ev.altKey) {
          let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
          for (let i = 0; i < interaction.items.length; i++) {
            const it = interaction.items[i];
            const ox = it.origX + dx, oy = it.origY + dy;
            if (ox < minX) minX = ox;
            if (oy < minY) minY = oy;
            if (ox + it.w > maxX) maxX = ox + it.w;
            if (oy + it.h > maxY) maxY = oy + it.h;
          }
          const snap = computeSnap({ x: minX, y: minY, w: maxX - minX, h: maxY - minY }, interaction.others);
          dx += snap.dx;
          dy += snap.dy;
          drawGuides(snap.guides);
        } else {
          clearGuides();
        }

        // Pure GPU translate3d (+ rotation) drag — ZERO layout, ZERO repaint (PureRef-grade smoothness!)
        const rx = Math.round(dx);
        const ry = Math.round(dy);
        for (let i = 0; i < interaction.items.length; i++) {
          const it = interaction.items[i];
          it.obj.x = it.origX + rx;
          it.obj.y = it.origY + ry;
          if (it.el) {
            applyItemTransform(it.el, it.obj, rx, ry);
          }
        }
        // Keep constant 2px screen-space selection boxes locked to dragged items
        for (let i = 0; i < selBoxNodes.length; i++) {
          positionSelBox(selBoxNodes[i].el, selBoxNodes[i].item);
        }
        return;
      }
      if (interaction.mode === 'rotate') {
        const curAngle = Math.atan2(ev.clientY - interaction.cy, ev.clientX - interaction.cx);
        let rawDeg = interaction.origRot + (curAngle - interaction.startAngle) * (180 / Math.PI);
        if (ev.shiftKey) {
          rawDeg = Math.round(rawDeg / 15) * 15;
        } else {
          const snaps = [-180, -90, 0, 90, 180];
          const norm = normalizeAngle(rawDeg);
          for (let s = 0; s < snaps.length; s++) {
            if (Math.abs(norm - snaps[s]) <= 3) { rawDeg = snaps[s]; break; }
          }
        }
        const deg = normalizeAngle(rawDeg);
        const obj = RefState.getActiveBoard().items.find(function (i) { return i.id === interaction.itemId; });
        if (obj) {
          obj.rotation = deg;
          const el = itemNodeMap.get(obj.id);
          if (el) applyItemTransform(el, obj, 0, 0);
          for (let i = 0; i < selBoxNodes.length; i++) {
            positionSelBox(selBoxNodes[i].el, selBoxNodes[i].item);
          }
          const nextCur = rotatedRotateCursor(interaction.side, deg);
          if (nextCur !== interaction.lastCursor) {
            interaction.lastCursor = nextCur;
            viewportEl.style.cursor = nextCur;
          }
          showAngleBadge(ev.clientX, ev.clientY, deg);
        }
        return;
      }
      if (interaction.mode === 'resize') {
        const cur = screenToWorld(ev.clientX, ev.clientY);
        const dx = cur.x - interaction.startW.x;
        const dy = cur.y - interaction.startW.y;
        const o = interaction.orig;
        const rad = (o.rotation || 0) * Math.PI / 180;
        const cos = Math.cos(rad);
        const sin = Math.sin(rad);
        // Project world pointer delta into item's local rotated axis frame
        const ldx = dx * cos + dy * sin;
        const ldy = -dx * sin + dy * cos;

        const d = interaction.dir;
        const sx = d.indexOf('e') !== -1 ? 1 : (d.indexOf('w') !== -1 ? -1 : 0);
        const sy = d.indexOf('s') !== -1 ? 1 : (d.indexOf('n') !== -1 ? -1 : 0);
        const minW = 32;
        const minH = 24;
        const lockRatio = interaction.keepAspect ? !ev.shiftKey : ev.shiftKey;

        let nw = sx !== 0 ? Math.max(minW, o.w + sx * ldx) : o.w;
        let nh = sy !== 0 ? Math.max(minH, o.h + sy * ldy) : o.h;

        if (lockRatio) {
          if (sx === 0) {
            nw = Math.max(minW, nh * interaction.aspect);
            nh = nw / interaction.aspect;
          } else if (sy === 0) {
            nh = Math.max(minH, nw / interaction.aspect);
            nw = nh * interaction.aspect;
          } else {
            let scale = Math.max(nw / o.w, nh / o.h);
            scale = Math.max(scale, minW / o.w, minH / o.h);
            nw = o.w * scale;
            nh = o.h * scale;
          }
        }

        // Shift center along local axes so the opposite edge/corner stays pinned in world space
        const dlx = sx * (nw - o.w) / 2;
        const dly = sy * (nh - o.h) / 2;
        const ocx = o.x + o.w / 2;
        const ocy = o.y + o.h / 2;
        const ncx = ocx + dlx * cos - dly * sin;
        const ncy = ocy + dlx * sin + dly * cos;

        const obj = RefState.getActiveBoard().items.find(function (i) { return i.id === interaction.itemId; });
        if (obj) {
          obj.x = Math.round(ncx - nw / 2);
          obj.y = Math.round(ncy - nh / 2);
          obj.w = Math.round(nw);
          obj.h = Math.round(nh);
          const el = itemNodeMap.get(obj.id);
          if (el) layoutItemNode(el, obj);
          for (let i = 0; i < selBoxNodes.length; i++) {
            positionSelBox(selBoxNodes[i].el, selBoxNodes[i].item);
          }
        }
        return;
      }
      if (interaction.mode === 'draw') {
        const curWorld = screenToWorld(ev.clientX, ev.clientY);
        interaction.curWorld = curWorld;
        const screenDist = Math.hypot(ev.clientX - interaction.startClientX, ev.clientY - interaction.startClientY);
        if (screenDist >= 6) {
          interaction.dragged = true;
          drawToolPreview(interaction.tool, interaction.startWorld, curWorld, ev.shiftKey);
        } else {
          clearGuides();
        }
        return;
      }
      if (interaction.mode === 'marquee') {
        const cx = ev.clientX - cachedRect.left;
        const cy = ev.clientY - cachedRect.top;
        marqueeEl.classList.remove('is-hidden');
        marqueeEl.style.left = Math.min(interaction.startX, cx) + 'px';
        marqueeEl.style.top = Math.min(interaction.startY, cy) + 'px';
        marqueeEl.style.width = Math.abs(cx - interaction.startX) + 'px';
        marqueeEl.style.height = Math.abs(cy - interaction.startY) + 'px';
      }
    }

    window.addEventListener('mousemove', function (ev) {
      if (!interaction) return;
      pendingMoveEv.clientX = ev.clientX;
      pendingMoveEv.clientY = ev.clientY;
      pendingMoveEv.shiftKey = ev.shiftKey;
      pendingMoveEv.altKey = ev.altKey;
      if (!moveRafId) moveRafId = requestAnimationFrame(flushPointerMove);
    });

    window.addEventListener('mouseup', function (ev) {
      if (moveRafId) { cancelAnimationFrame(moveRafId); moveRafId = 0; }
      if (!interaction) return;
      setInteracting(false);
      const mode = interaction.mode;
      if (mode === 'draw') {
        clearGuides();
        const endWorld = screenToWorld(ev.clientX, ev.clientY);
        const screenDist = Math.hypot(ev.clientX - interaction.startClientX, ev.clientY - interaction.startClientY);
        if (screenDist >= 10) {
          createToolItemFromDrag(interaction.tool, interaction.startWorld, endWorld, ev.shiftKey);
        } else {
          // Quick click fallback places a default-sized element
          createToolItemAt(interaction.tool, interaction.startWorld);
        }
        interaction = null;
        return;
      }
      if (mode === 'pan') {
        viewportEl.classList.remove('is-dragging-canvas');
        interaction = null;
        updateCursorClass();
        RefState.setViewport(vp);
        return;
      } else if (mode === 'drag' && interaction.moved) {
        clearGuides();
        for (let i = 0; i < interaction.items.length; i++) {
          const it = interaction.items[i];
          if (it.el) {
            it.el.classList.remove('is-dragging');
            layoutItemNode(it.el, it.obj);
          }
        }
        RefState.scheduleSave();
        RefState.emit('board-items');
      } else if (mode === 'rotate') {
        viewportEl.classList.remove('is-rotating');
        viewportEl.style.cursor = '';
        updateCursorClass();
        hideAngleBadge();
        RefState.scheduleSave();
        RefState.emit('board-items');
      } else if (mode === 'resize') {
        RefState.scheduleSave();
        RefState.emit('board-items');
      } else if (mode === 'marquee') {
        marqueeEl.classList.add('is-hidden');
        const endW = screenToWorld(ev.clientX, ev.clientY);
        const box = {
          x: Math.min(interaction.startWorld.x, endW.x),
          y: Math.min(interaction.startWorld.y, endW.y),
          w: Math.abs(endW.x - interaction.startWorld.x),
          h: Math.abs(endW.y - interaction.startWorld.y)
        };
        if (box.w > 4 || box.h > 4) {
          const hits = RefState.getActiveBoard().items
            .filter(function (i) { return RefUtils.rectsIntersect(box, i); })
            .map(function (i) { return i.id; });
          RefState.selectIds(hits, ev.shiftKey);
        }
      }
      interaction = null;
    });

    viewportEl.addEventListener('dblclick', function (ev) {
      const itemEl = ev.target.closest('.board-item');
      if (!itemEl) return;
      const id = itemEl.getAttribute('data-id');
      const item = RefState.getActiveBoard().items.find(function (i) { return i.id === id; });
      if (!item) return;
      if (item.type === 'image') {
        RefModals.openLightbox(item.id);
      } else if (item.type === 'heading' || item.type === 'text' || item.type === 'sticky' || item.type === 'section') {
        if (!item.locked) {
          editingId = item.id;
          render();
        }
      } else if (item.type === 'swatch') {
        RefUXP.copyText(item.hex).then(function () {
          RefUI.toast('Copied ' + item.hex, 'success');
        });
      } else if (item.type === 'link' && item.sourceUrl) {
        RefUXP.openExternalUrl(item.sourceUrl);
      }
    });

    viewportEl.addEventListener('contextmenu', function (ev) {
      ev.preventDefault();
      const itemEl = ev.target.closest('.board-item');
      let hit = null;
      if (itemEl) {
        const id = itemEl.getAttribute('data-id');
        hit = RefState.getActiveBoard().items.find(function (i) { return i.id === id; });
      }
      showContextMenu(ev.clientX, ev.clientY, hit);
    });

    // Crisp screen-space hover outline tracking
    viewportEl.addEventListener('mousemove', function (ev) {
      if (interaction) return;
      const itemEl = ev.target && ev.target.closest ? ev.target.closest('.board-item') : null;
      const nextId = itemEl ? itemEl.getAttribute('data-id') : null;
      if (nextId !== hoveredItemId) {
        hoveredItemId = nextId;
        updateSelectionOverlay(false);
      }
    });
    viewportEl.addEventListener('mouseleave', function () {
      if (hoveredItemId) {
        hoveredItemId = null;
        updateSelectionOverlay(false);
      }
    });

    // Drag & Drop external files into canvas (Tauri v2 native OS drop + HTML5 fallback)
    const dropOverlay = document.getElementById('drop-overlay');
    const isTauri = typeof RefBridge !== 'undefined' && RefBridge.isTauri;

    if (isTauri && window.__TAURI__) {
      const handleTauriDropEvent = function (event) {
        const p = event && event.payload ? event.payload : null;
        if (!p) return;
        const type = p.type || (event.event === 'tauri://drag-drop' ? 'drop' : (event.event === 'tauri://drag-enter' ? 'enter' : (event.event === 'tauri://drag-leave' ? 'leave' : 'over')));
        if (type === 'enter') {
          dropOverlay.classList.remove('is-hidden');
        } else if (type === 'leave') {
          dropOverlay.classList.add('is-hidden');
        } else if (type === 'drop') {
          dropOverlay.classList.add('is-hidden');
          const paths = Array.isArray(p.paths) ? p.paths : [];
          if (!paths.length) return;
          refreshViewportRect();
          let pt = getViewportCenterWorld();
          if (p.position && typeof p.position.x === 'number' && typeof p.position.y === 'number') {
            const dpr = window.devicePixelRatio || 1;
            pt = screenToWorld(p.position.x / dpr, p.position.y / dpr);
          }
          RefApp.ingestDroppedPaths(paths, pt);
        }
      };

      try {
        if (window.__TAURI__.webviewWindow && typeof window.__TAURI__.webviewWindow.getCurrentWebviewWindow === 'function') {
          window.__TAURI__.webviewWindow.getCurrentWebviewWindow().onDragDropEvent(handleTauriDropEvent);
        } else if (window.__TAURI__.event && typeof window.__TAURI__.event.listen === 'function') {
          window.__TAURI__.event.listen('tauri://drag-enter', handleTauriDropEvent);
          window.__TAURI__.event.listen('tauri://drag-leave', handleTauriDropEvent);
          window.__TAURI__.event.listen('tauri://drag-drop', handleTauriDropEvent);
        }
      } catch (e) {
        console.error('[Refboard] Failed to attach Tauri drag-drop listener:', e);
      }
    } else {
      let dragCounter = 0;
      viewportEl.addEventListener('dragenter', function (ev) {
        ev.preventDefault();
        dragCounter++;
        dropOverlay.classList.remove('is-hidden');
      });
      viewportEl.addEventListener('dragover', function (ev) {
        ev.preventDefault();
      });
      viewportEl.addEventListener('dragleave', function () {
        dragCounter = Math.max(0, dragCounter - 1);
        if (dragCounter === 0) dropOverlay.classList.add('is-hidden');
      });
      viewportEl.addEventListener('drop', async function (ev) {
        ev.preventDefault();
        dragCounter = 0;
        dropOverlay.classList.add('is-hidden');
        const pt = screenToWorld(ev.clientX, ev.clientY);
        const files = ev.dataTransfer && ev.dataTransfer.files ? Array.from(ev.dataTransfer.files) : [];
        if (files.length) {
          const read = await RefUXP.readDOMFileList(files);
          await RefApp.ingestImportedImages(read, pt);
        } else {
          const text = ev.dataTransfer && ev.dataTransfer.getData ? ev.dataTransfer.getData('text/uri-list') || ev.dataTransfer.getData('text/plain') : '';
          if (text && RefUtils.validateUrl(text).valid) {
            RefApp.importImageFromUrl(text, pt);
          }
        }
      });
    }
  }

  function rotateSelected(deltaDeg) {
    const sel = RefState.getSelectedItems().filter(function (i) { return !i.locked; });
    if (!sel.length) return;
    RefState.pushUndo();
    sel.forEach(function (i) {
      i.rotation = normalizeAngle((i.rotation || 0) + deltaDeg);
    });
    RefState.scheduleSave();
    RefState.emit('board-items');
  }

  function resetRotationSelected() {
    const sel = RefState.getSelectedItems().filter(function (i) { return !i.locked && i.rotation; });
    if (!sel.length) return;
    RefState.pushUndo();
    sel.forEach(function (i) { i.rotation = 0; });
    RefState.scheduleSave();
    RefState.emit('board-items');
  }

  function invalidateAssetUrl(assetId) {
    resolvedUrls.delete(assetId);
  }

  root.RefCanvas = {
    init: init,
    render: render,
    loadBoardViewport: loadBoardViewport,
    getViewportCenterWorld: getViewportCenterWorld,
    fitAll: fitAll,
    fitSelection: fitSelection,
    resetZoom: resetZoom,
    setZoomCentered: setZoomCentered,
    zoomIn: function () { setZoomCentered(vp.zoom * 1.2); },
    zoomOut: function () { setZoomCentered(vp.zoom / 1.2); },
    setSpaceHeld: setSpaceHeld,
    rotateSelected: rotateSelected,
    resetRotationSelected: resetRotationSelected,
    createToolItemAt: createToolItemAt,
    invalidateAssetUrl: invalidateAssetUrl,
    optimizeThumbnailsWithPS: optimizeThumbnailsWithPS,
    updateOptimizeButton: updateOptimizeButton,
    getResolvedUrl: function (id) { return resolvedUrls.get(id) || null; }
  };
})(window);
