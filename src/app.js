/* Refboard Main Application Orchestrator */
(function (root) {
  function initIcons() {
    const chev = document.getElementById('board-selector-chevron');
    if (chev) chev.innerHTML = RefIcons.icon('chevronDown', 11, '#787882');
    RefIcons.hydrateIcons(document);
  }

  function syncTopbar() {
    const ui = RefState.getUI();
    const board = RefState.getActiveBoard();

    const nameEl = document.getElementById('board-selector-name');
    if (board && nameEl) nameEl.textContent = board.name;

    document.querySelectorAll('.ws-tab').forEach(function (tab) {
      tab.classList.toggle('is-active', tab.getAttribute('data-workspace') === ui.workspace);
    });

    const isMood = ui.workspace === 'moodboard';
    document.getElementById('canvas-viewport').classList.remove('is-hidden');
    document.getElementById('tool-rail').classList.toggle('is-hidden', !isMood);

    document.querySelectorAll('#tool-rail .tool-btn').forEach(function (btn) {
      btn.classList.toggle('is-active', btn.getAttribute('data-tool') === ui.activeTool);
    });

    const bodyEl = document.querySelector('.workspace-body');
    const sliderEl = document.getElementById('master-opacity-slider');
    const isTauri = typeof RefBridge !== 'undefined' && RefBridge.isTauri;
    const op = RefState.getState() && RefState.getState().settings && typeof RefState.getState().settings.canvasOpacity === 'number'
      ? RefUtils.clamp(RefState.getState().settings.canvasOpacity, isTauri ? 0.15 : 0.1, 1)
      : 1;
    if (isTauri) {
      if (bodyEl) bodyEl.style.opacity = '1';
      RefBridge.call('win:setOpacity', { opacity: op }).catch(function () {});
    } else if (bodyEl) {
      bodyEl.style.opacity = String(op);
    }
    if (sliderEl && document.activeElement !== sliderEl) {
      sliderEl.value = String(Math.round(op * 100));
    }
    if (sliderEl && sliderEl.parentNode) {
      sliderEl.parentNode.title = isTauri
        ? 'Window opacity: ' + Math.round(op * 100) + '% (scroll or double-click to reset)'
        : 'Opacity: ' + Math.round(op * 100) + '% (double-click to reset · UXP limits OS window transparency)';
    }
  }

  function renderContextBar() {
    const bar = document.getElementById('context-bar');
    const ui = RefState.getUI();
    if (!bar) return;
    if (ui.workspace === 'library' || !ui.selectedIds.length) {
      bar.classList.add('is-hidden');
      bar.innerHTML = '';
      return;
    }
    const sel = RefState.getSelectedItems();
    if (!sel.length) { bar.classList.add('is-hidden'); return; }

    const single = sel.length === 1 ? sel[0] : null;
    const allLocked = sel.every(function (i) { return i.locked; });
    const hasGroup = sel.some(function (i) { return !!i.groupId; });
    let html = '<span class="ctx-count">' + sel.length + ' selected</span><div class="ctx-sep"></div>';

    if (single && single.type === 'image') {
      html +=
        ctxBtn('focus', 'maximize', 'Focus / Compare') +
        ctxBtn('fit-toggle', 'fit', single.fit === 'cover' ? 'Switch to Fit' : 'Switch to Fill') +
        ctxBtn('palette', 'palette', 'Extract Palette') +
        (RefPS.isAvailable() ? ctxBtn('ps-place', 'ps', 'Place in PS') : '') +
        '<div class="ctx-sep"></div>';
    } else if (single && single.type === 'swatch') {
      html += ctxBtn('copy-hex', 'copy', 'Copy HEX', single.hex) + '<div class="ctx-sep"></div>';
    } else if (single && single.type === 'link') {
      html += ctxBtn('open-url', 'external', 'Open URL') + '<div class="ctx-sep"></div>';
    }

    if (sel.length >= 2) {
      html +=
        ctxBtn('al-left', 'alignLeft', 'Align Left') +
        ctxBtn('al-ch', 'alignCenterH', 'Align Center') +
        ctxBtn('al-right', 'alignRight', 'Align Right') +
        ctxBtn('al-top', 'alignTop', 'Align Top') +
        ctxBtn('al-cv', 'alignCenterV', 'Align Middle') +
        ctxBtn('al-bot', 'alignBottom', 'Align Bottom') +
        (sel.length >= 3 ? ctxBtn('dist-h', 'distH', 'Distribute Horizontally') + ctxBtn('dist-v', 'distV', 'Distribute Vertically') : '') +
        '<div class="ctx-sep"></div>' +
        ctxBtn('group', 'group', 'Group');
    }
    if (hasGroup) html += ctxBtn('ungroup', 'ungroup', 'Ungroup');

    html +=
      ctxBtn('front', 'bringFront', 'Bring to Front') +
      ctxBtn('back', 'sendBack', 'Send to Back') +
      ctxBtn('dup', 'copy', 'Duplicate (Ctrl+D)') +
      ctxBtn('lock', allLocked ? 'unlock' : 'lock', allLocked ? 'Unlock' : 'Lock', null, allLocked) +
      '<div class="ctx-sep"></div>' +
      ctxBtn('del', 'trash', 'Delete (Del)', null, false, true);

    bar.innerHTML = html;
    bar.classList.remove('is-hidden');

    bar.querySelectorAll('[data-ctx]').forEach(function (btn) {
      btn.onclick = async function () {
        const act = btn.getAttribute('data-ctx');
        if (act === 'focus' && single) RefModals.openLightbox(single.id);
        else if (act === 'fit-toggle' && single) RefState.updateItem(single.id, { fit: single.fit === 'cover' ? 'contain' : 'cover' });
        else if (act === 'palette' && single) await extractPaletteFromItem(single);
        else if (act === 'ps-place' && single) await placeItemInPS(single);
        else if (act === 'copy-hex' && single) { await RefUXP.copyText(single.hex); RefUI.toast('Copied ' + single.hex, 'success'); }
        else if (act === 'open-url' && single) RefUXP.openExternalUrl(single.sourceUrl);
        else if (act === 'al-left') RefState.alignSelected('left');
        else if (act === 'al-ch') RefState.alignSelected('centerH');
        else if (act === 'al-right') RefState.alignSelected('right');
        else if (act === 'al-top') RefState.alignSelected('top');
        else if (act === 'al-cv') RefState.alignSelected('centerV');
        else if (act === 'al-bot') RefState.alignSelected('bottom');
        else if (act === 'dist-h') RefState.distributeSelected('h');
        else if (act === 'dist-v') RefState.distributeSelected('v');
        else if (act === 'group') RefState.groupSelected();
        else if (act === 'ungroup') RefState.ungroupSelected();
        else if (act === 'front') RefState.reorderSelected('front');
        else if (act === 'back') RefState.reorderSelected('back');
        else if (act === 'dup') RefState.duplicateSelected();
        else if (act === 'lock') RefState.toggleLockSelected();
        else if (act === 'del') RefState.deleteSelected();
      };
    });
  }

  function ctxBtn(action, iconName, title, label, active, danger) {
    return '<div role="button" tabindex="0" class="ctx-btn' + (active ? ' is-active' : '') + (danger ? ' is-danger' : '') + '" data-ctx="' + action + '" title="' + RefUtils.escapeHtml(title) + '">' +
      RefIcons.icon(iconName, 13) + (label ? '<span class="ctx-btn-label">' + RefUtils.escapeHtml(label) + '</span>' : '') +
      '</div>';
  }

  /* ================= IMPORT PROGRESS CARD (PureRef Style) ================= */

  let importCancelRequested = false;
  let importHideTimer = 0;

  function showImportProgress(total) {
    importCancelRequested = false;
    if (importHideTimer) { clearTimeout(importHideTimer); importHideTimer = 0; }
    const card = document.getElementById('import-progress');
    const title = document.getElementById('import-progress-title');
    const fill = document.getElementById('import-progress-fill');
    const cancelBtn = document.getElementById('import-progress-cancel');
    if (!card || !fill) return;
    if (title) title.textContent = total === 1 ? 'Opening image' : 'Opening images';
    fill.style.width = '6%';
    card.classList.remove('is-hidden');
    if (cancelBtn) {
      cancelBtn.onclick = function () {
        importCancelRequested = true;
        if (title) title.textContent = 'Cancelling…';
      };
    }
  }

  function updateImportProgress(done, total) {
    const fill = document.getElementById('import-progress-fill');
    if (!fill) return;
    const pct = total > 0 ? Math.max(6, Math.min(100, Math.round((done / total) * 100))) : 100;
    fill.style.width = pct + '%';
  }

  function hideImportProgress(delayMs) {
    if (importHideTimer) clearTimeout(importHideTimer);
    importHideTimer = setTimeout(function () {
      importHideTimer = 0;
      const card = document.getElementById('import-progress');
      const fill = document.getElementById('import-progress-fill');
      if (card) card.classList.add('is-hidden');
      if (fill) fill.style.width = '0%';
    }, delayMs != null ? delayMs : 220);
  }

  function yieldPaint() {
    return new Promise(function (resolve) { requestAnimationFrame(function () { resolve(); }); });
  }

  /* ================= IMPORT PIPELINE ================= */

  async function ingestDroppedPaths(paths, anchorWorldPt) {
    if (!paths || !paths.length || !RefBridge || !RefBridge.isTauri) return;
    const ui = RefState.getUI();
    const basePt = anchorWorldPt || RefCanvas.getViewportCenterWorld();
    const cols = Math.min(3, Math.ceil(Math.sqrt(paths.length)));
    const addedIds = [];
    const cellW = 280;
    const cellGap = 20;
    let maxRowH = 0;
    const totalGridW = Math.min(cols, paths.length) * (cellW + cellGap) - cellGap;
    const startX = Math.round(basePt.x - totalGridW / 2);
    let startY = Math.round(basePt.y - 160);
    let skipped = 0;
    let lastErr = '';

    showImportProgress(paths.length);
    await yieldPaint();

    if (ui.workspace !== 'library') RefState.pushUndo();

    for (let i = 0; i < paths.length; i++) {
      if (importCancelRequested) break;
      const p = paths[i];
      try {
        const assetId = RefUtils.uid('ast');
        const saved = await RefBridge.call('storage:importPath', { path: p, assetId: assetId }, 60000);
        const asset = RefState.addAsset({
          id: assetId,
          type: 'image',
          name: (saved.name || 'Reference').replace(/\.[^.]+$/, ''),
          fileName: saved.fileName,
          thumbName: saved.thumbName || null,
          width: saved.width || 800,
          height: saved.height || 600,
          size: saved.size || 0,
          sourceUrl: '',
          description: ''
        }, true);

        if (ui.workspace !== 'library') {
          const ratio = Math.max(0.2, (asset.width || 800) / Math.max(1, asset.height || 600));
          const w = cellW;
          const h = Math.max(80, Math.min(420, Math.round(w / ratio)));
          const col = addedIds.length % cols;
          if (addedIds.length > 0 && col === 0) {
            startY += maxRowH + cellGap;
            maxRowH = 0;
          }
          const x = startX + col * (cellW + cellGap);
          maxRowH = Math.max(maxRowH, h);

          const item = RefState.addItem({
            type: 'image',
            assetId: asset.id,
            fit: 'contain',
            x: x,
            y: startY,
            w: w,
            h: h
          }, true, true);
          if (item) addedIds.push(item.id);
        }
      } catch (err) {
        skipped++;
        lastErr = err && err.message ? err.message : String(err);
      }
      updateImportProgress(i + 1, paths.length);
      await yieldPaint();
    }

    RefState.scheduleSave();
    RefState.emit('assets');
    if (addedIds.length) {
      RefState.selectIds(addedIds, false);
      RefState.emit('board-items');
      RefCanvas.fitAll();
    }
    hideImportProgress(220);

    if (importCancelRequested) {
      RefUI.toast('Import cancelled (' + addedIds.length + ' added)');
    } else if (skipped > 0 && !addedIds.length) {
      RefUI.toast('Could not drop file(s): ' + lastErr, 'warning', 4000);
    } else if (skipped > 0) {
      RefUI.toast('Added ' + addedIds.length + ' image(s), skipped ' + skipped + ' unsupported', 'warning');
    }
  }

  async function ingestImportedImages(fileRecords, anchorWorldPt) {
    if (!fileRecords || !fileRecords.length) return;
    const valid = fileRecords.filter(function (r) { return !r.error && r.buffer; });
    const errors = fileRecords.filter(function (r) { return !!r.error; });
    if (errors.length) {
      RefUI.toast(errors.length + ' file(s) skipped: ' + errors[0].error, 'warning', 3500);
    }
    if (!valid.length) return;

    const ui = RefState.getUI();
    const basePt = anchorWorldPt || RefCanvas.getViewportCenterWorld();
    const cols = Math.min(3, Math.ceil(Math.sqrt(valid.length)));
    const addedIds = [];
    const needsThumbAssets = [];
    const cellW = 280;
    const cellGap = 20;
    let curX = 0;
    let maxRowH = 0;
    const totalGridW = Math.min(cols, valid.length) * (cellW + cellGap) - cellGap;
    const startX = Math.round(basePt.x - totalGridW / 2);
    let startY = Math.round(basePt.y - 160);

    showImportProgress(valid.length);
    await yieldPaint();

    // Batch undo snapshot ONCE for the whole import batch
    if (ui.workspace !== 'library') RefState.pushUndo();

    for (let i = 0; i < valid.length; i++) {
      if (importCancelRequested) break;
      const rec = valid[i];
      try {
        const headerDims = RefImageUtils.getDimensionsFromBuffer(rec.buffer);
        const finalW = rec.width || (headerDims ? headerDims.width : 800);
        const finalH = rec.height || (headerDims ? headerDims.height : 600);

        const assetId = RefUtils.uid('ast');
        const saved = await RefStorage.saveAssetBinary(assetId, rec.ext, rec.buffer, null);

        // Silent addAsset so we don't rebuild the DOM & save JSON 8 times!
        const asset = RefState.addAsset({
          id: assetId,
          type: 'image',
          name: rec.name.replace(/\.[^.]+$/, ''),
          fileName: saved.fileName,
          thumbName: saved.thumbName,
          width: finalW,
          height: finalH,
          size: rec.size || rec.buffer.byteLength,
          sourceUrl: rec.sourceUrl || '',
          description: rec.description || ''
        }, true);
        if (!saved.thumbName && Math.max(finalW, finalH) > 700) {
          needsThumbAssets.push(asset);
        }

        if (ui.workspace !== 'library') {
          const ratio = Math.max(0.2, (finalW || 800) / Math.max(1, finalH || 600));
          const w = cellW;
          const h = Math.max(80, Math.min(420, Math.round(w / ratio)));
          const col = i % cols;
          if (i > 0 && col === 0) {
            startY += maxRowH + cellGap;
            maxRowH = 0;
          }
          curX = startX + col * (cellW + cellGap);
          maxRowH = Math.max(maxRowH, h);

          // Silent addItem
          const item = RefState.addItem({
            type: 'image',
            assetId: asset.id,
            fit: 'contain',
            x: curX,
            y: startY,
            w: w,
            h: h
          }, true, true);
          if (item) addedIds.push(item.id);
        }
      } catch (err) {
        console.error('[Refboard] ingest error:', rec.name, err);
        RefUI.toast('Failed to import ' + rec.name + ': ' + (err.message || err), 'error', 5000);
      }
      updateImportProgress(i + 1, valid.length);
      await yieldPaint();
    }

    // Flush ONE save + ONE canvas/library render!
    RefState.scheduleSave();
    RefState.emit('assets');
    if (addedIds.length) {
      RefState.selectIds(addedIds, false);
      RefState.emit('board-items');
      RefCanvas.fitAll();
    }
    hideImportProgress(220);

    if (importCancelRequested) {
      RefUI.toast('Import cancelled (' + addedIds.length + ' added)');
    }

    // Automatically build crisp thumbnails via Photoshop API only when NOT in GPU WebView2
    if (needsThumbAssets.length && RefPS.isAvailable() && !RefUXP.isBridge) {
      setTimeout(function () {
        RefCanvas.optimizeThumbnailsWithPS(needsThumbAssets);
      }, 150);
    }
  }

  async function importImagesInteractive(worldPt) {
    try {
      if (typeof RefBridge !== 'undefined' && RefBridge.isTauri) {
        const paths = await RefBridge.call('uxp:pickImagePaths', {}, 120000);
        if (paths && paths.length) await ingestDroppedPaths(paths, worldPt);
        return;
      }
      const picked = await RefUXP.pickImages();
      if (picked && picked.length) await ingestImportedImages(picked, worldPt);
    } catch (err) {
      console.error('[Refboard] file picker error:', err);
      RefUI.toast('File picker error: ' + (err.message || err), 'error', 4500);
    }
  }

  async function importImageFromUrl(url, worldPt, description) {
    const check = RefUtils.validateUrl(url);
    if (!check.valid) { RefUI.toast(check.error, 'error'); return; }
    RefUI.toast('Fetching image from URL…', '', 2000);
    try {
      const fetched = await RefUXP.fetchImageUrl(check.url);
      await ingestImportedImages([{
        name: fetched.name,
        ext: fetched.ext,
        buffer: fetched.buffer,
        size: fetched.size,
        sourceUrl: check.url,
        description: description || ''
      }], worldPt);
    } catch (err) {
      RefUI.toast('Could not load URL image: ' + err.message + ' (Site may block direct access)', 'error', 4500);
    }
  }

  async function pasteFromClipboard(worldPt) {
    const data = await RefUXP.readClipboard();
    if (data.imageBuffer) {
      await ingestImportedImages([{
        name: 'Pasted Reference',
        ext: data.imageExt || 'png',
        buffer: data.imageBuffer,
        size: data.imageBuffer.byteLength
      }], worldPt);
      return;
    }
    if (data.text) {
      const check = RefUtils.validateUrl(data.text);
      if (check.valid) {
        if (/\.(png|jpe?g|webp|gif|bmp)(\?.*)?$/i.test(check.url)) {
          await importImageFromUrl(check.url, worldPt);
        } else {
          const pt = worldPt || RefCanvas.getViewportCenterWorld();
          const asset = RefState.addAsset({ type: 'link', name: check.hostname, sourceUrl: check.url });
          RefState.addItem({ type: 'link', assetId: asset.id, sourceUrl: check.url, title: check.hostname, text: check.url, x: Math.round(pt.x - 130), y: Math.round(pt.y - 70), w: 260, h: 140 });
          RefUI.toast('Pasted link reference', 'success');
        }
      } else {
        const pt = worldPt || RefCanvas.getViewportCenterWorld();
        RefState.addItem({ type: 'sticky', x: Math.round(pt.x - 100), y: Math.round(pt.y - 65), w: 200, h: 130, label: 'Clipboard Note', text: data.text.slice(0, 600), tone: 'paper', bg: '#E6DEC8', fg: '#23201A' });
        RefUI.toast('Pasted text as sticky note', 'success');
      }
      return;
    }
    RefUI.toast('Clipboard has no readable image or text (UXP clipboard limits may apply).', 'warning', 3600);
  }

  /* ================= COLOUR & PHOTOSHOP ACTIONS ================= */

  async function extractPaletteFromAsset(asset, boardItem) {
    if (!asset) return;
    try {
      const url = await RefStorage.resolveAssetUrl(asset, true);
      if (!url) throw new Error('Asset image could not be loaded.');
      const colors = await RefImageUtils.extractPalette(url, 5);
      RefState.updateAsset(asset.id, { palette: colors });
      RefState.savePalette(asset.name + ' Palette', colors, asset.id);
      if (boardItem) {
        addPaletteToBoard(asset.name + ' Palette', colors, boardItem);
      } else {
        RefUI.toast('Extracted ' + colors.length + ' colours', 'success');
      }
      RefInspector.render();
    } catch (err) {
      RefUI.toast('Palette extraction failed: ' + err.message, 'error', 4000);
    }
  }

  async function extractPaletteFromItem(item) {
    await extractPaletteFromAsset(RefState.getAsset(item.assetId), item);
  }

  function addPaletteToBoard(name, colors, nearItem) {
    if (!colors || !colors.length) return;
    const pt = nearItem
      ? { x: nearItem.x, y: nearItem.y + nearItem.h + 14 }
      : RefCanvas.getViewportCenterWorld();
    const w = nearItem ? Math.max(240, Math.min(420, nearItem.w)) : 320;
    const created = RefState.addItem({
      type: 'palette',
      name: name || 'Palette',
      colors: colors,
      x: Math.round(pt.x),
      y: Math.round(pt.y),
      w: w,
      h: 74
    });
    if (created) RefState.selectIds([created.id]);
    RefUI.toast('Added palette strip to board', 'success');
  }

  async function captureFromPhotoshop() {
    try {
      RefUI.toast('Capturing active Photoshop document…', '', 1500);
      const cap = await RefPS.captureActiveDocument(1600);
      await ingestImportedImages([cap]);
    } catch (err) {
      RefUI.toast(err.message, 'error', 4000);
    }
  }

  async function placeAssetInPS(asset) {
    try {
      await RefPS.placeAssetInActiveDoc(asset);
      RefUI.toast('Placed "' + asset.name + '" into Photoshop', 'success');
    } catch (err) {
      RefUI.toast(err.message, 'error', 4000);
    }
  }

  async function placeItemInPS(item) {
    await placeAssetInPS(RefState.getAsset(item.assetId));
  }

  async function openAssetInNewPS(asset) {
    try {
      await RefPS.openAssetInNewDoc(asset);
      RefUI.toast('Opened "' + asset.name + '" in new document', 'success');
    } catch (err) {
      RefUI.toast(err.message, 'error', 4000);
    }
  }

  async function openItemInNewPS(item) {
    await openAssetInNewPS(RefState.getAsset(item.assetId));
  }

  /* ================= MENUS & BINDINGS ================= */

  function openBoardSelectorMenu(anchor) {
    const s = RefState.getState();
    const active = RefState.getActiveBoard();
    const items = [{ section: 'Boards' }];
    s.boards.forEach(function (b) {
      items.push({
        label: b.name,
        swatch: b.color,
        active: b.id === active.id,
        hint: String(b.items.length),
        action: function () {
          RefState.switchBoard(b.id);
          RefCanvas.loadBoardViewport();
        }
      });
    });
    items.push(
      { divider: true },
      { label: 'New Board…', icon: 'plus', action: function () { RefModals.openCreateBoardModal(); } },
      { label: 'Rename Current Board…', icon: 'type', action: function () { RefModals.openRenameBoardModal(active); } },
      { label: 'Duplicate Board', icon: 'copy', action: function () { RefState.duplicateBoard(active.id); RefCanvas.loadBoardViewport(); RefUI.toast('Board duplicated', 'success'); } }
    );
    if (s.boards.length > 1) {
      items.push({
        label: 'Delete Current Board',
        icon: 'trash',
        danger: true,
        action: async function () {
          const ok = await RefUI.confirmDialog('Delete Board', 'Delete "' + active.name + '"? Library assets will remain safe.', 'Delete', true);
          if (ok) { RefState.deleteBoard(active.id); RefCanvas.loadBoardViewport(); RefUI.toast('Board deleted', 'success'); }
        }
      });
    }
    RefUI.openMenu(anchor, items, { minWidth: 224 });
  }

  function openAddMenu(anchor) {
    const center = RefCanvas.getViewportCenterWorld();
    RefUI.openMenu(anchor, [
      { section: 'Import References' },
      { label: 'Import Images…', icon: 'upload', action: function () { importImagesInteractive(center); } },
      { label: 'Paste from Clipboard', icon: 'clipboard', action: function () { pasteFromClipboard(center); } },
      { label: 'Add Image from URL…', icon: 'image', action: function () { RefModals.openAddUrlModal('image', center); } },
      { label: 'Add Website Reference…', icon: 'link', action: function () { RefModals.openAddUrlModal('link', center); } },
      { label: 'Capture Active PS Doc', icon: 'camera', disabled: !RefPS.isAvailable(), action: captureFromPhotoshop },
      { divider: true },
      { section: 'Moodboard Elements' },
      { label: 'Sticky Note', icon: 'sticky', action: function () { switchToMoodAndAdd('sticky', center); } },
      { label: 'Heading', icon: 'heading', action: function () { switchToMoodAndAdd('heading', center); } },
      { label: 'Text Block', icon: 'type', action: function () { switchToMoodAndAdd('text', center); } },
      { label: 'Colour Swatch', icon: 'swatch', action: function () { switchToMoodAndAdd('swatch', center); } },
      { label: 'Section Frame', icon: 'section', action: function () { switchToMoodAndAdd('section', center); } },
      { label: 'Divider Line', icon: 'minus', action: function () { switchToMoodAndAdd('separator', center); } }
    ], { align: 'right', minWidth: 224 });
  }

  function switchToMoodAndAdd(tool, pt) {
    if (RefState.getUI().workspace === 'library') RefState.setUI({ workspace: 'moodboard' }, 'workspace');
    RefCanvas.createToolItemAt(tool, pt);
  }

  function initTopbarAutoHide() {
    const topbar = document.getElementById('topbar');
    const popoverLayer = document.getElementById('popover-layer');
    if (!topbar) return;

    let hideTimer = 0;
    let visible = false;
    let hoveringBar = false;
    let draggingSlider = false;

    const isPopoverOpen = function () {
      return popoverLayer && !popoverLayer.classList.contains('is-hidden');
    };

    const showBar = function () {
      if (hideTimer) { clearTimeout(hideTimer); hideTimer = 0; }
      if (!visible) {
        visible = true;
        document.body.classList.add('topbar-visible');
      }
    };

    const hideBarNow = function () {
      if (hideTimer) { clearTimeout(hideTimer); hideTimer = 0; }
      if (hoveringBar || draggingSlider || isPopoverOpen()) return;
      if (visible) {
        visible = false;
        document.body.classList.remove('topbar-visible');
      }
    };

    const scheduleHide = function (delayMs) {
      if (hideTimer) clearTimeout(hideTimer);
      hideTimer = setTimeout(hideBarNow, delayMs != null ? delayMs : 360);
    };

    topbar.addEventListener('mouseenter', function () {
      hoveringBar = true;
      showBar();
    });
    topbar.addEventListener('mouseleave', function () {
      hoveringBar = false;
      scheduleHide(360);
    });

    const opSlider = document.getElementById('master-opacity-slider');
    if (opSlider) {
      opSlider.addEventListener('mousedown', function () { draggingSlider = true; showBar(); });
      window.addEventListener('mouseup', function () {
        if (draggingSlider) {
          draggingSlider = false;
          if (!hoveringBar) scheduleHide(450);
        }
      });
    }

    window.addEventListener('mousemove', function (ev) {
      if (!visible && ev.clientY > 10) return;
      if (ev.clientY <= 10 || (visible && ev.clientY <= 44)) {
        showBar();
      } else if (!hoveringBar && !draggingSlider && !isPopoverOpen()) {
        scheduleHide(360);
      }
    });

    document.documentElement.addEventListener('mouseleave', function () {
      hoveringBar = false;
      scheduleHide(260);
    });

    // Brief intro peek on launch so controls are discoverable, then glide away smoothly
    showBar();
    scheduleHide(1500);
  }

  function bindGlobalEvents() {
    document.getElementById('board-selector-btn').onclick = function (ev) { openBoardSelectorMenu(ev.currentTarget); };
    document.getElementById('add-menu-btn').onclick = function (ev) { openAddMenu(ev.currentTarget); };
    initTopbarAutoHide();

    // PureRef-style master opacity slider (true OS window opacity in Tauri v2!)
    const opSlider = document.getElementById('master-opacity-slider');
    const isTauri = typeof RefBridge !== 'undefined' && RefBridge.isTauri;
    if (opSlider) {
      const applyOpacityLive = function (pct) {
        const minPct = isTauri ? 15 : 10;
        const clamped = RefUtils.clamp(Math.round(pct), minPct, 100);
        const val = clamped / 100;
        if (isTauri) {
          RefBridge.call('win:setOpacity', { opacity: val }).catch(function () {});
        } else {
          const bodyEl = document.querySelector('.workspace-body');
          if (bodyEl) bodyEl.style.opacity = String(val);
        }
        opSlider.value = String(clamped);
        if (opSlider.parentNode) {
          opSlider.parentNode.title = isTauri
            ? 'Window opacity: ' + clamped + '% (scroll or double-click to reset)'
            : 'Opacity: ' + clamped + '% (double-click to reset · UXP limits OS window transparency)';
        }
        return val;
      };
      opSlider.oninput = function () { applyOpacityLive(Number(opSlider.value)); };
      opSlider.onchange = function () {
        const val = applyOpacityLive(Number(opSlider.value));
        RefState.updateSettings({ canvasOpacity: val });
      };
      opSlider.ondblclick = function () {
        const val = applyOpacityLive(100);
        RefState.updateSettings({ canvasOpacity: val });
        RefUI.toast('Opacity reset to 100%');
      };
      opSlider.addEventListener('wheel', function (ev) {
        ev.preventDefault();
        const delta = ev.deltaY < 0 ? 5 : -5;
        const val = applyOpacityLive(Number(opSlider.value) + delta);
        RefState.updateSettings({ canvasOpacity: val });
      }, { passive: false });
    }

    // Native Frameless Window Controls (Tauri v2)
    if (isTauri) {
      document.body.classList.add('is-tauri');
      let pinned = false;
      const pinBtn = document.getElementById('win-pin-btn');
      const togglePin = async function () {
        pinned = !pinned;
        if (pinBtn) pinBtn.classList.toggle('is-active', pinned);
        try {
          await RefBridge.call('win:setAlwaysOnTop', { pinned: pinned });
          RefUI.toast(pinned ? 'Pinned always on top' : 'Unpinned');
        } catch (e) {
          RefUI.toast('Pin failed: ' + e.message, 'error');
        }
      };
      if (pinBtn) pinBtn.onclick = togglePin;
      const minBtn = document.getElementById('win-min-btn');
      if (minBtn) minBtn.onclick = function () { RefBridge.call('win:minimize', {}); };
      const maxBtn = document.getElementById('win-max-btn');
      if (maxBtn) maxBtn.onclick = function () { RefBridge.call('win:toggleMaximize', {}); };
      const closeBtn = document.getElementById('win-close-btn');
      if (closeBtn) closeBtn.onclick = function () { RefBridge.call('win:close', {}); };
      const topbar = document.getElementById('topbar');
      if (topbar) {
        topbar.addEventListener('dblclick', function (ev) {
          if (ev.target.closest('[role="button"]') || ev.target.closest('input')) return;
          RefBridge.call('win:toggleMaximize', {});
        });
      }
      window.addEventListener('keydown', function (ev) {
        if ((ev.ctrlKey || ev.metaKey) && ev.shiftKey && ev.key.toLowerCase() === 'a') {
          ev.preventDefault();
          togglePin();
        }
      });
    }
    document.getElementById('inspector-toggle-btn').onclick = function () {
      RefState.setUI({ inspectorOpen: !RefState.getUI().inspectorOpen }, 'inspector');
    };
    document.getElementById('inspector-close-btn').onclick = function () {
      RefState.setUI({ inspectorOpen: false }, 'inspector');
    };

    document.querySelectorAll('.ws-tab').forEach(function (tab) {
      tab.onclick = function () {
        RefState.setUI({ workspace: tab.getAttribute('data-workspace'), activeTool: 'select' }, 'workspace');
      };
    });

    document.querySelectorAll('#tool-rail .tool-btn').forEach(function (btn) {
      btn.onclick = function () {
        RefState.setUI({ activeTool: btn.getAttribute('data-tool') }, 'tool');
      };
    });

    // Empty state actions
    document.getElementById('empty-import-btn').onclick = function () { importImagesInteractive(); };
    document.getElementById('empty-capture-btn').onclick = function () {
      if (RefPS.isAvailable()) captureFromPhotoshop();
      else RefUI.toast('Load Refboard inside Photoshop to capture active documents.', 'warning');
    };
    document.getElementById('empty-url-btn').onclick = function () { RefModals.openAddUrlModal('image'); };

    // Zoom HUD
    document.getElementById('zoom-in-btn').onclick = function () { RefCanvas.zoomIn(); };
    document.getElementById('zoom-out-btn').onclick = function () { RefCanvas.zoomOut(); };
    document.getElementById('zoom-level-btn').onclick = function () { RefCanvas.resetZoom(); };
    document.getElementById('zoom-fit-btn').onclick = function () { RefCanvas.fitAll(); };
    document.getElementById('zoom-sel-btn').onclick = function () { RefCanvas.fitSelection(); };

    // Keyboard shortcuts (only when not editing text inputs)
    window.addEventListener('keydown', function (ev) {
      const tag = ev.target && ev.target.tagName ? ev.target.tagName.toLowerCase() : '';
      const isEditing = tag === 'input' || tag === 'textarea' || tag === 'select';
      if (isEditing) return;

      const mod = ev.ctrlKey || ev.metaKey;
      if (ev.code === 'Space' && !ev.repeat) {
        ev.preventDefault();
        RefCanvas.setSpaceHeld(true);
        return;
      }
      if (ev.key === 'Escape') {
        RefUI.closePopover();
        RefState.setUI({ activeTool: 'select' }, 'tool');
        RefState.clearSelection();
        return;
      }
      if (mod && ev.key.toLowerCase() === 'z') {
        ev.preventDefault();
        if (ev.shiftKey) RefState.redo(); else RefState.undo();
        return;
      }
      if (mod && ev.key.toLowerCase() === 'y') {
        ev.preventDefault();
        RefState.redo();
        return;
      }
      if (mod && ev.key.toLowerCase() === 'd') {
        ev.preventDefault();
        RefState.duplicateSelected();
        return;
      }
      if (mod && ev.key.toLowerCase() === 'a' && RefState.getUI().workspace !== 'library') {
        ev.preventDefault();
        RefState.selectAll();
        return;
      }
      if ((ev.key === 'Delete' || ev.key === 'Backspace') && RefState.getUI().workspace !== 'library') {
        const count = RefState.deleteSelected();
        if (count) RefUI.toast('Deleted ' + count + ' item' + (count === 1 ? '' : 's'));
        return;
      }
      if (ev.key === '1') { RefState.setUI({ workspace: 'reference', activeTool: 'select' }, 'workspace'); return; }
      if (ev.key === '2') { RefState.setUI({ workspace: 'moodboard', activeTool: 'select' }, 'workspace'); return; }
      if (ev.key.toLowerCase() === 'i' && !mod) {
        RefState.setUI({ inspectorOpen: !RefState.getUI().inspectorOpen }, 'inspector');
        return;
      }
      if (ev.key.toLowerCase() === 'f' && !mod) {
        if (ev.shiftKey) RefCanvas.fitSelection(); else RefCanvas.fitAll();
        return;
      }
      if (ev.key.toLowerCase() === 'r' && !mod) {
        RefCanvas.rotateSelected(ev.shiftKey ? -90 : 90);
        return;
      }
      if (ev.key === '+' || ev.key === '=') { RefCanvas.zoomIn(); return; }
      if (ev.key === '-') { RefCanvas.zoomOut(); return; }
    });

    window.addEventListener('keyup', function (ev) {
      if (ev.code === 'Space') RefCanvas.setSpaceHeld(false);
    });

    // Global paste support when plugin has focus
    window.addEventListener('paste', async function (ev) {
      const tag = ev.target && ev.target.tagName ? ev.target.tagName.toLowerCase() : '';
      if (tag === 'input' || tag === 'textarea') return;
      const items = ev.clipboardData && ev.clipboardData.items ? Array.from(ev.clipboardData.items) : [];
      for (let i = 0; i < items.length; i++) {
        if (items[i].type && items[i].type.indexOf('image/') === 0) {
          const file = items[i].getAsFile();
          if (file) {
            const buf = await file.arrayBuffer();
            await ingestImportedImages([{ name: 'Pasted Image', ext: RefUtils.extFromName('', file.type), buffer: buf, size: buf.byteLength }]);
            return;
          }
        }
      }
    });
  }

  async function bootstrap() {
    window.addEventListener('error', function (ev) {
      console.error('Refboard runtime error:', ev.message, ev.filename, ev.lineno);
    });
    window.addEventListener('unhandledrejection', function (ev) {
      console.error('Refboard unhandled rejection:', ev.reason);
    });
    // Keyboard activation for accessible div[role="button"] controls (Enter only — never hijack Space from Hand Tool!)
    document.addEventListener('keydown', function (ev) {
      if (ev.key === 'Enter' && ev.target && ev.target.getAttribute && ev.target.getAttribute('role') === 'button') {
        const tag = ev.target.tagName ? ev.target.tagName.toLowerCase() : '';
        if (tag === 'div') {
          ev.preventDefault();
          ev.target.click();
        }
      }
    });
    initIcons();
    if (typeof RefBridge !== 'undefined' && RefBridge.isWebView) {
      await RefBridge.init();
    }
    await RefState.init();
    if (RefState.getUI().workspace === 'library') {
      RefState.setUI({ workspace: 'reference' }, 'workspace');
    }
    RefCanvas.init();
    RefInspector.init();
    bindGlobalEvents();
    syncTopbar();
    renderContextBar();

    RefPS.onDocumentChange(function () {
      if (RefState.getUI().inspectorOpen) RefInspector.render();
    });

    RefState.subscribe(function (reason) {
      syncTopbar();
      if (reason === 'board-items' || reason === 'selection' || reason === 'settings' || reason === 'search' || reason === 'workspace' || reason === 'tool' || reason === 'boards') {
        RefCanvas.render();
        renderContextBar();
        RefInspector.render();
      }
      if (reason === 'inspector' || reason === 'history') {
        RefInspector.render();
      }
    });
  }

  root.RefApp = {
    importImagesInteractive: importImagesInteractive,
    ingestImportedImages: ingestImportedImages,
    ingestDroppedPaths: ingestDroppedPaths,
    importImageFromUrl: importImageFromUrl,
    pasteFromClipboard: pasteFromClipboard,
    extractPaletteFromAsset: extractPaletteFromAsset,
    extractPaletteFromItem: extractPaletteFromItem,
    addPaletteToBoard: addPaletteToBoard,
    captureFromPhotoshop: captureFromPhotoshop,
    placeAssetInPS: placeAssetInPS,
    placeItemInPS: placeItemInPS,
    openAssetInNewPS: openAssetInNewPS,
    openItemInNewPS: openItemInNewPS
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', bootstrap);
  } else {
    bootstrap();
  }
})(window);
