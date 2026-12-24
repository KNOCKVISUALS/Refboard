/* Collapsible Properties Inspector — context-aware for canvas items, multi-select, library assets & boards */
(function (root) {
  let bodyEl = null;

  function init() {
    bodyEl = document.getElementById('inspector-body');
    render();
  }

  function render() {
    if (!bodyEl) return;
    const ui = RefState.getUI();
    const inspectorEl = document.getElementById('inspector');
    if (inspectorEl) inspectorEl.classList.toggle('is-closed', !ui.inspectorOpen);
    const toggleBtn = document.getElementById('inspector-toggle-btn');
    if (toggleBtn) toggleBtn.classList.toggle('is-active', ui.inspectorOpen);

    if (!ui.inspectorOpen) return;

    if (ui.workspace === 'library') {
      const asset = RefState.getAsset(ui.selectedAssetId);
      if (!asset) {
        bodyEl.innerHTML = '<div class="insp-empty">Select a reference in the library to view or edit its metadata, tags, and collection.</div>';
        return;
      }
      renderAssetInspector(asset, null);
      return;
    }

    const sel = RefState.getSelectedItems();
    if (!sel.length) {
      renderBoardInspector();
      return;
    }
    if (sel.length > 1) {
      renderMultiInspector(sel);
      return;
    }
    renderSingleItemInspector(sel[0]);
  }

  function renderBoardInspector() {
    const b = RefState.getActiveBoard();
    const s = RefState.getState();
    const doc = RefPS.getActiveDocumentInfo();
    if (!b) return;

    const bgSwatches = RefUtils.CANVAS_BACKGROUNDS.map(function (bg) {
      return '<div role="button" tabindex="0" class="swatch-dot-btn' + (b.background === bg.id ? ' is-active' : '') + '" data-board-bg="' + bg.id + '" title="' + bg.label + '" style="background:' + bg.swatch + '"></div>';
    }).join('');

    const psSection = doc
      ? '<div class="insp-kv"><span class="insp-kv-k">Document</span><span class="insp-kv-v" style="max-width:130px;overflow:hidden;text-overflow:ellipsis">' + RefUtils.escapeHtml(doc.name) + '</span></div>' +
        '<div class="insp-kv"><span class="insp-kv-k">Canvas</span><span class="insp-kv-v">' + doc.width + '×' + doc.height + ' px</span></div>' +
        '<div class="insp-kv"><span class="insp-kv-k">Mode</span><span class="insp-kv-v">' + RefUtils.escapeHtml(doc.mode) + ' · ' + doc.resolution + ' ppi</span></div>' +
        '<div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" style="margin-top:8px" id="insp-capture-ps">Capture as Reference</div>'
      : '<div style="font-size:11px;color:var(--text-muted);line-height:1.45">' +
        (RefPS.isAvailable() ? 'No active document open in Photoshop.' : 'Running in preview mode. Load inside Photoshop to enable live document capture &amp; placement.') +
        '</div>';

    const canUndo = RefState.canUndo();
    const canRedo = RefState.canRedo();

    bodyEl.innerHTML =
      '<div class="insp-section">' +
      '  <div class="insp-section-title">Active Board</div>' +
      '  <div class="insp-field"><label class="insp-label">Name</label><input class="insp-input" id="insp-board-name" value="' + RefUtils.escapeHtml(b.name) + '" /></div>' +
      '  <div class="insp-field"><label class="insp-label">Background</label><div class="swatch-dots">' + bgSwatches + '</div></div>' +
      '  <div class="insp-field"><label class="insp-label">Grid Guides</label>' +
      '    <div class="insp-segmented">' +
      '      <div role="button" tabindex="0" class="insp-seg-btn' + (s.settings.gridMode === 'none' ? ' is-active' : '') + '" data-grid="none">None</div>' +
      '      <div role="button" tabindex="0" class="insp-seg-btn' + (s.settings.gridMode === 'dots' ? ' is-active' : '') + '" data-grid="dots">Dots</div>' +
      '      <div role="button" tabindex="0" class="insp-seg-btn' + (s.settings.gridMode === 'lines' ? ' is-active' : '') + '" data-grid="lines">Lines</div>' +
      '    </div>' +
      '  </div>' +
      '  <div class="insp-field"><label class="insp-label">Snap to Objects</label>' +
      '    <div class="insp-segmented">' +
      '      <div role="button" tabindex="0" class="insp-seg-btn' + (!s.settings.snapEnabled ? ' is-active' : '') + '" data-snap="0">Off</div>' +
      '      <div role="button" tabindex="0" class="insp-seg-btn' + (s.settings.snapEnabled ? ' is-active' : '') + '" data-snap="1">On</div>' +
      '    </div>' +
      '  </div>' +
      '  <div class="insp-kv" style="margin-top:6px"><span class="insp-kv-k">Objects</span><span class="insp-kv-v">' + b.items.length + '</span></div>' +
      '</div>' +
      '<div class="insp-section">' +
      '  <div class="insp-section-title">History</div>' +
      '  <div class="insp-row">' +
      '    <div role="button" tabindex="0" class="btn-secondary btn-sm' + (canUndo ? '' : ' is-disabled') + '" id="insp-undo-btn" title="Undo (Ctrl+Z)">' + RefIcons.icon('undo', 12) + '<span style="margin-left:5px">Undo</span></div>' +
      '    <div role="button" tabindex="0" class="btn-secondary btn-sm' + (canRedo ? '' : ' is-disabled') + '" id="insp-redo-btn" title="Redo (Ctrl+Y)">' + RefIcons.icon('redo', 12) + '<span style="margin-left:5px">Redo</span></div>' +
      '  </div>' +
      '</div>' +
      '<div class="insp-section">' +
      '  <div class="insp-section-title">Photoshop Document</div>' + psSection +
      '</div>' +
      '<div class="insp-section">' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="insp-settings-btn">' + RefIcons.icon('sliders', 12) + '<span style="margin-left:6px">Settings &amp; Backup…</span></div>' +
      '</div>';

    const nameInp = document.getElementById('insp-board-name');
    if (nameInp) nameInp.onchange = function () { RefState.renameBoard(b.id, nameInp.value); };
    bodyEl.querySelectorAll('[data-board-bg]').forEach(function (btn) {
      btn.addEventListener('click', function () { RefState.setBoardBackground(btn.getAttribute('data-board-bg')); });
    });
    bodyEl.querySelectorAll('[data-grid]').forEach(function (btn) {
      btn.addEventListener('click', function () { RefState.updateSettings({ gridMode: btn.getAttribute('data-grid') }); });
    });
    bodyEl.querySelectorAll('[data-snap]').forEach(function (btn) {
      btn.addEventListener('click', function () { RefState.updateSettings({ snapEnabled: btn.getAttribute('data-snap') === '1' }); });
    });
    const undoBtn = document.getElementById('insp-undo-btn');
    if (undoBtn) undoBtn.addEventListener('click', function () { RefState.undo(); });
    const redoBtn = document.getElementById('insp-redo-btn');
    if (redoBtn) redoBtn.addEventListener('click', function () { RefState.redo(); });
    const settingsBtn = document.getElementById('insp-settings-btn');
    if (settingsBtn) settingsBtn.addEventListener('click', function () { RefModals.openSettingsModal(); });
    const capBtn = document.getElementById('insp-capture-ps');
    if (capBtn) capBtn.addEventListener('click', function () { RefApp.captureFromPhotoshop(); });
  }

  function renderMultiInspector(sel) {
    const canDist = sel.length >= 3;
    bodyEl.innerHTML =
      '<div class="insp-section">' +
      '  <div class="insp-section-title">' + sel.length + ' Objects Selected</div>' +
      '  <div class="insp-field"><label class="insp-label">Align</label>' +
      '    <div class="insp-row">' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-al="left" title="Align Left">' + RefIcons.icon('alignLeft', 12) + '</div>' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-al="centerH" title="Align Center">' + RefIcons.icon('alignCenterH', 12) + '</div>' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-al="right" title="Align Right">' + RefIcons.icon('alignRight', 12) + '</div>' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-al="top" title="Align Top">' + RefIcons.icon('alignTop', 12) + '</div>' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-al="centerV" title="Align Middle">' + RefIcons.icon('alignCenterV', 12) + '</div>' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-al="bottom" title="Align Bottom">' + RefIcons.icon('alignBottom', 12) + '</div>' +
      '    </div>' +
      '  </div>' +
      '  <div class="insp-field"><label class="insp-label">Distribute</label>' +
      '    <div class="insp-row">' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-dist="h"' + (canDist ? '' : ' aria-disabled="true"') + '>Horizontal</div>' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" data-dist="v"' + (canDist ? '' : ' aria-disabled="true"') + '>Vertical</div>' +
      '    </div>' +
      '  </div>' +
      '  <div class="insp-field"><label class="insp-label">Match Size (Compare)</label>' +
      '    <div class="insp-row">' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" id="insp-match-w">Same Width</div>' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" id="insp-match-h">Same Height</div>' +
      '    </div>' +
      '  </div>' +
      '</div>' +
      '<div class="insp-section insp-actions-stack">' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="insp-group-btn">Group Selected</div>' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="insp-dup-btn">Duplicate</div>' +
      '  <div role="button" tabindex="0" class="btn-danger btn-sm btn-full" id="insp-del-btn">Delete Selected</div>' +
      '</div>';

    bodyEl.querySelectorAll('[data-al]').forEach(function (b) {
      b.onclick = function () { RefState.alignSelected(b.getAttribute('data-al')); };
    });
    bodyEl.querySelectorAll('[data-dist]').forEach(function (b) {
      b.onclick = function () { RefState.distributeSelected(b.getAttribute('data-dist')); };
    });
    document.getElementById('insp-match-w').onclick = function () { RefState.matchSelectedSize('w'); };
    document.getElementById('insp-match-h').onclick = function () { RefState.matchSelectedSize('h'); };
    document.getElementById('insp-group-btn').onclick = function () { RefState.groupSelected(); RefUI.toast('Grouped selected objects', 'success'); };
    document.getElementById('insp-dup-btn').onclick = function () { RefState.duplicateSelected(); };
    document.getElementById('insp-del-btn').onclick = function () { RefState.deleteSelected(); };
  }

  function renderSingleItemInspector(item) {
    if (item.type === 'image') {
      const asset = RefState.getAsset(item.assetId);
      renderAssetInspector(asset, item);
      return;
    }

    let typeSpecific = '';
    if (item.type === 'swatch') {
      const rgb = RefUtils.hexToRgb(item.hex) || { r: 78, g: 141, b: 245 };
      typeSpecific =
        '<div class="insp-section">' +
        '  <div class="insp-section-title">Colour Swatch</div>' +
        '  <div class="insp-field"><label class="insp-label">Name</label><input class="insp-input" id="sw-name" value="' + RefUtils.escapeHtml(item.name || '') + '" /></div>' +
        '  <div class="insp-field"><label class="insp-label">HEX</label>' +
        '    <div class="insp-row">' +
        '      <input type="color" id="sw-picker" value="' + (RefUtils.normalizeHex(item.hex) || '#4E8DF5') + '" style="flex:0 0 32px;height:25px;padding:0;border:1px solid var(--border-default);background:transparent;border-radius:3px" />' +
        '      <input class="insp-input" id="sw-hex" value="' + RefUtils.escapeHtml(item.hex || '#4E8DF5') + '" />' +
        '    </div>' +
        '  </div>' +
        '  <div class="insp-field"><label class="insp-label">RGB</label>' +
        '    <div class="insp-row">' +
        '      <input class="insp-input" id="sw-r" type="number" min="0" max="255" value="' + rgb.r + '" />' +
        '      <input class="insp-input" id="sw-g" type="number" min="0" max="255" value="' + rgb.g + '" />' +
        '      <input class="insp-input" id="sw-b" type="number" min="0" max="255" value="' + rgb.b + '" />' +
        '    </div>' +
        '  </div>' +
        '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="sw-copy-btn">Copy HEX Value</div>' +
        '</div>';
    } else if (item.type === 'sticky') {
      const toneBtns = RefUtils.STICKY_TONES.map(function (t) {
        return '<div role="button" tabindex="0" class="swatch-dot-btn' + (item.bg === t.bg ? ' is-active' : '') + '" data-tone="' + t.id + '" title="' + t.name + '" style="background:' + t.bg + '"></div>';
      }).join('');
      typeSpecific =
        '<div class="insp-section">' +
        '  <div class="insp-section-title">Sticky Note</div>' +
        '  <div class="insp-field"><label class="insp-label">Label</label><input class="insp-input" id="st-label" value="' + RefUtils.escapeHtml(item.label || 'Note') + '" /></div>' +
        '  <div class="insp-field"><label class="insp-label">Text</label><textarea class="insp-textarea" id="st-text">' + RefUtils.escapeHtml(item.text || '') + '</textarea></div>' +
        '  <div class="insp-field"><label class="insp-label">Tone</label><div class="swatch-dots">' + toneBtns + '</div></div>' +
        '</div>';
    } else if (item.type === 'heading' || item.type === 'text') {
      typeSpecific =
        '<div class="insp-section">' +
        '  <div class="insp-section-title">' + (item.type === 'heading' ? 'Heading' : 'Text Block') + '</div>' +
        '  <div class="insp-field"><label class="insp-label">Content</label><textarea class="insp-textarea" id="tx-text">' + RefUtils.escapeHtml(item.text || '') + '</textarea></div>' +
        '  <div class="insp-row">' +
        '    <div class="insp-field"><label class="insp-label">Size (px)</label><input class="insp-input" id="tx-size" type="number" min="10" max="96" value="' + (item.fontSize || 14) + '" /></div>' +
        '    <div class="insp-field"><label class="insp-label">Colour</label><input class="insp-input" id="tx-color" type="color" value="' + (RefUtils.normalizeHex(item.color) || '#ECECEF') + '" style="padding:1px" /></div>' +
        '  </div>' +
        '  <div class="insp-field"><label class="insp-label">Alignment</label>' +
        '    <div class="insp-segmented">' +
        '      <div role="button" tabindex="0" class="insp-seg-btn' + (item.align === 'left' ? ' is-active' : '') + '" data-talign="left">Left</div>' +
        '      <div role="button" tabindex="0" class="insp-seg-btn' + (item.align === 'center' ? ' is-active' : '') + '" data-talign="center">Center</div>' +
        '      <div role="button" tabindex="0" class="insp-seg-btn' + (item.align === 'right' ? ' is-active' : '') + '" data-talign="right">Right</div>' +
        '    </div>' +
        '  </div>' +
        '</div>';
    } else if (item.type === 'section') {
      typeSpecific =
        '<div class="insp-section">' +
        '  <div class="insp-section-title">Section Frame</div>' +
        '  <div class="insp-field"><label class="insp-label">Title</label><input class="insp-input" id="sec-title" value="' + RefUtils.escapeHtml(item.title || 'Section') + '" /></div>' +
        '  <div class="insp-field"><label class="insp-label">Border Colour</label><input class="insp-input" id="sec-border" type="color" value="' + (RefUtils.normalizeHex(item.borderColor) || '#454552') + '" style="padding:1px" /></div>' +
        '</div>';
    } else if (item.type === 'shape') {
      typeSpecific =
        '<div class="insp-section">' +
        '  <div class="insp-section-title">Shape</div>' +
        '  <div class="insp-field"><label class="insp-label">Kind</label>' +
        '    <div class="insp-segmented">' +
        '      <div role="button" tabindex="0" class="insp-seg-btn' + (item.shapeKind !== 'circle' ? ' is-active' : '') + '" data-shkind="rect">Rect</div>' +
        '      <div role="button" tabindex="0" class="insp-seg-btn' + (item.shapeKind === 'circle' ? ' is-active' : '') + '" data-shkind="circle">Circle</div>' +
        '    </div>' +
        '  </div>' +
        '  <div class="insp-field"><label class="insp-label">Stroke</label><input class="insp-input" id="sh-stroke" type="color" value="' + (RefUtils.normalizeHex(item.stroke) || '#4E8DF5') + '" style="padding:1px" /></div>' +
        '</div>';
    } else if (item.type === 'link') {
      typeSpecific =
        '<div class="insp-section">' +
        '  <div class="insp-section-title">Web Reference</div>' +
        '  <div class="insp-field"><label class="insp-label">Title</label><input class="insp-input" id="lk-title" value="' + RefUtils.escapeHtml(item.title || '') + '" /></div>' +
        '  <div class="insp-field"><label class="insp-label">URL</label><input class="insp-input" id="lk-url" value="' + RefUtils.escapeHtml(item.sourceUrl || '') + '" /></div>' +
        '  <div class="insp-field"><label class="insp-label">Notes</label><textarea class="insp-textarea" id="lk-text">' + RefUtils.escapeHtml(item.text || '') + '</textarea></div>' +
        '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="lk-open">Open in Browser</div>' +
        '</div>';
    }

    bodyEl.innerHTML =
      typeSpecific +
      geometrySection(item) +
      '<div class="insp-section insp-actions-stack">' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="insp-item-lock">' + (item.locked ? 'Unlock Object' : 'Lock Object') + '</div>' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="insp-item-dup">Duplicate</div>' +
      '  <div role="button" tabindex="0" class="btn-danger btn-sm btn-full" id="insp-item-del">Delete</div>' +
      '</div>';

    bindGeometryInputs(item);
    bindItemSpecific(item);
    document.getElementById('insp-item-lock').onclick = function () { RefState.toggleLockSelected(); };
    document.getElementById('insp-item-dup').onclick = function () { RefState.duplicateSelected(); };
    document.getElementById('insp-item-del').onclick = function () { RefState.deleteSelected(); };
  }

  function renderAssetInspector(asset, boardItem) {
    if (!asset) {
      bodyEl.innerHTML = '<div class="insp-empty">Asset data is missing from local storage.</div>';
      return;
    }
    const cols = RefState.getState().collections;
    const colOpts = '<option value="">Unfiled</option>' + cols.map(function (c) {
      return '<option value="' + c.id + '"' + (asset.collectionId === c.id ? ' selected' : '') + '>' + RefUtils.escapeHtml(c.name) + '</option>';
    }).join('');
    const tagChips = (asset.tags || []).map(function (t, idx) {
      return '<span class="tag-chip">' + RefUtils.escapeHtml(t) + '<div role="button" tabindex="0" data-rm-tag="' + idx + '" title="Remove tag">×</div></span>';
    }).join('');

    const palHtml = asset.palette && asset.palette.length
      ? '<div class="palette-result-row">' + asset.palette.map(function (hx) {
          return '<div class="palette-result-chip" data-copy-hex="' + hx + '" title="Click to copy ' + hx + '" style="background:' + hx + '"></div>';
        }).join('') + '</div>' +
        '<div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="insp-add-palette-board">Add Palette to Board</div>'
      : '';

    bodyEl.innerHTML =
      '<div class="insp-section">' +
      '  <div class="insp-preview-thumb"><img id="insp-asset-img" alt="" /></div>' +
      '  <div class="insp-field"><label class="insp-label">Name</label><input class="insp-input" id="as-name" value="' + RefUtils.escapeHtml(asset.name || '') + '" /></div>' +
      (boardItem
        ? '<div class="insp-field"><label class="insp-label">Caption (on board)</label><input class="insp-input" id="as-caption" value="' + RefUtils.escapeHtml(boardItem.caption || '') + '" placeholder="Optional overlay caption" /></div>' +
          '<div class="insp-field"><label class="insp-label">Display Mode</label>' +
          '  <div class="insp-segmented">' +
          '    <div role="button" tabindex="0" class="insp-seg-btn' + (boardItem.fit !== 'cover' ? ' is-active' : '') + '" data-fit="contain">Fit</div>' +
          '    <div role="button" tabindex="0" class="insp-seg-btn' + (boardItem.fit === 'cover' ? ' is-active' : '') + '" data-fit="cover">Fill</div>' +
          '  </div>' +
          '</div>'
        : '') +
      '  <div class="insp-kv"><span class="insp-kv-k">Dimensions</span><span class="insp-kv-v">' + (asset.width || '—') + '×' + (asset.height || '—') + ' px</span></div>' +
      '  <div class="insp-kv"><span class="insp-kv-k">File Size</span><span class="insp-kv-v">' + RefUtils.formatBytes(asset.size) + '</span></div>' +
      '</div>' +
      (boardItem ? geometrySection(boardItem) : '') +
      '<div class="insp-section">' +
      '  <div class="insp-section-title">Details &amp; Tags</div>' +
      '  <div class="insp-field"><label class="insp-label">Collection</label><select class="insp-select" id="as-col">' + colOpts + '</select></div>' +
      '  <div class="insp-field"><label class="insp-label">Source URL</label>' +
      '    <div class="insp-row">' +
      '      <input class="insp-input" id="as-url" value="' + RefUtils.escapeHtml(asset.sourceUrl || '') + '" placeholder="https://…" />' +
      '      <div role="button" tabindex="0" class="btn-secondary btn-sm" style="flex:0 0 auto" id="as-url-open" title="Open URL">' + RefIcons.icon('external', 11) + '</div>' +
      '    </div>' +
      '  </div>' +
      '  <div class="insp-field"><label class="insp-label">Tags</label>' +
      '    <input class="insp-input" id="as-tag-input" placeholder="Type tag and press Enter" />' +
      '    <div class="tag-list">' + tagChips + '</div>' +
      '  </div>' +
      '  <div class="insp-field"><label class="insp-label">Description</label><textarea class="insp-textarea" id="as-desc">' + RefUtils.escapeHtml(asset.description || '') + '</textarea></div>' +
      '</div>' +
      (asset.type === 'image'
        ? '<div class="insp-section">' +
          '  <div class="insp-section-title">Colour Palette</div>' +
          palHtml +
          '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" style="margin-top:5px" id="insp-extract-pal">' + (asset.palette ? 'Re-extract Palette' : 'Extract Palette') + '</div>' +
          '</div>' +
          '<div class="insp-section insp-actions-stack">' +
          '  <div class="insp-section-title">Photoshop</div>' +
          '  <div role="button" tabindex="0" class="btn-primary btn-sm btn-full' + (RefPS.isAvailable() ? '' : ' is-disabled') + '" id="insp-ps-place"' + (RefPS.isAvailable() ? '' : ' aria-disabled="true" title="Available inside Photoshop"') + '>Place in Active Document</div>' +
          '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full' + (RefPS.isAvailable() ? '' : ' is-disabled') + '" id="insp-ps-new"' + (RefPS.isAvailable() ? '' : ' aria-disabled="true" title="Available inside Photoshop"') + '>Open in New Document</div>' +
          '</div>'
        : '');

    const imgEl = document.getElementById('insp-asset-img');
    if (imgEl && asset.type === 'image') {
      RefStorage.resolveAssetUrl(asset, true).then(function (url) {
        if (url && imgEl.isConnected) imgEl.src = url;
      });
    }

    document.getElementById('as-name').onchange = function (e) { RefState.updateAsset(asset.id, { name: e.target.value.trim() || asset.name }); };
    document.getElementById('as-col').onchange = function (e) { RefState.updateAsset(asset.id, { collectionId: e.target.value || null }); };
    document.getElementById('as-url').onchange = function (e) { RefState.updateAsset(asset.id, { sourceUrl: e.target.value.trim() }); };
    document.getElementById('as-desc').onchange = function (e) { RefState.updateAsset(asset.id, { description: e.target.value }); };
    document.getElementById('as-url-open').onclick = function () {
      if (asset.sourceUrl) RefUXP.openExternalUrl(asset.sourceUrl);
      else RefUI.toast('Add a source URL first.', 'warning');
    };

    const tagInp = document.getElementById('as-tag-input');
    tagInp.onkeydown = function (ev) {
      if (ev.key === 'Enter') {
        ev.preventDefault();
        const val = tagInp.value.trim();
        if (!val) return;
        const next = (asset.tags || []).slice();
        if (next.indexOf(val) === -1) next.push(val);
        tagInp.value = '';
        RefState.updateAsset(asset.id, { tags: next });
        render();
      }
    };
    bodyEl.querySelectorAll('[data-rm-tag]').forEach(function (btn) {
      btn.onclick = function () {
        const idx = parseInt(btn.getAttribute('data-rm-tag'), 10);
        const next = (asset.tags || []).slice();
        next.splice(idx, 1);
        RefState.updateAsset(asset.id, { tags: next });
        render();
      };
    });

    if (boardItem) {
      const cap = document.getElementById('as-caption');
      if (cap) cap.onchange = function () { RefState.updateItem(boardItem.id, { caption: cap.value }); };
      bodyEl.querySelectorAll('[data-fit]').forEach(function (b) {
        b.onclick = function () { RefState.updateItem(boardItem.id, { fit: b.getAttribute('data-fit') }); render(); };
      });
      bindGeometryInputs(boardItem);
    }

    const extBtn = document.getElementById('insp-extract-pal');
    if (extBtn) extBtn.onclick = function () { RefApp.extractPaletteFromAsset(asset, boardItem); };
    const addPalBtn = document.getElementById('insp-add-palette-board');
    if (addPalBtn) addPalBtn.onclick = function () { RefApp.addPaletteToBoard(asset.name + ' Palette', asset.palette, boardItem); };

    bodyEl.querySelectorAll('[data-copy-hex]').forEach(function (chip) {
      chip.onclick = async function () {
        const hx = chip.getAttribute('data-copy-hex');
        await RefUXP.copyText(hx);
        RefUI.toast('Copied ' + hx, 'success');
      };
    });

    const placeBtn = document.getElementById('insp-ps-place');
    if (placeBtn) placeBtn.onclick = function () { RefApp.placeAssetInPS(asset); };
    const newBtn = document.getElementById('insp-ps-new');
    if (newBtn) newBtn.onclick = function () { RefApp.openAssetInNewPS(asset); };
  }

  function geometrySection(item) {
    const rot = Math.round((item.rotation || 0) * 10) / 10;
    return '<div class="insp-section">' +
      '  <div class="insp-section-title">Position &amp; Size</div>' +
      '  <div class="insp-row">' +
      '    <div class="insp-field"><label class="insp-label">X</label><input class="insp-input" id="geo-x" type="number" value="' + Math.round(item.x) + '" /></div>' +
      '    <div class="insp-field"><label class="insp-label">Y</label><input class="insp-input" id="geo-y" type="number" value="' + Math.round(item.y) + '" /></div>' +
      '  </div>' +
      '  <div class="insp-row">' +
      '    <div class="insp-field"><label class="insp-label">W</label><input class="insp-input" id="geo-w" type="number" min="20" value="' + Math.round(item.w) + '" /></div>' +
      '    <div class="insp-field"><label class="insp-label">H</label><input class="insp-input" id="geo-h" type="number" min="12" value="' + Math.round(item.h) + '" /></div>' +
      '  </div>' +
      '  <div class="insp-field"><label class="insp-label">Rotation (°)</label><input class="insp-input" id="geo-rot" type="number" min="-180" max="180" step="1" value="' + rot + '" /></div>' +
      '</div>';
  }

  function bindGeometryInputs(item) {
    ['x', 'y', 'w', 'h'].forEach(function (k) {
      const inp = document.getElementById('geo-' + k);
      if (!inp) return;
      inp.onchange = function () {
        const val = Math.round(Number(inp.value) || 0);
        const patch = {};
        patch[k] = (k === 'w' ? Math.max(20, val) : (k === 'h' ? Math.max(12, val) : val));
        RefState.updateItem(item.id, patch);
      };
    });
    const rotInp = document.getElementById('geo-rot');
    if (rotInp) {
      rotInp.onchange = function () {
        let deg = ((Number(rotInp.value) || 0) % 360 + 360) % 360;
        if (deg > 180) deg -= 360;
        RefState.updateItem(item.id, { rotation: Math.abs(deg) < 0.05 ? 0 : Math.round(deg * 10) / 10 });
      };
    }
  }

  function bindItemSpecific(item) {
    if (item.type === 'swatch') {
      const applyHex = function (raw) {
        const norm = RefUtils.normalizeHex(raw);
        if (!norm) return;
        RefState.updateItem(item.id, { hex: norm });
        render();
      };
      document.getElementById('sw-name').onchange = function (e) { RefState.updateItem(item.id, { name: e.target.value }); };
      document.getElementById('sw-picker').oninput = function (e) { applyHex(e.target.value); };
      document.getElementById('sw-hex').onchange = function (e) { applyHex(e.target.value); };
      ['r', 'g', 'b'].forEach(function () {
        const rEl = document.getElementById('sw-r');
        const gEl = document.getElementById('sw-g');
        const bEl = document.getElementById('sw-b');
        const fn = function () { applyHex(RefUtils.rgbToHex(rEl.value, gEl.value, bEl.value)); };
        rEl.onchange = fn; gEl.onchange = fn; bEl.onchange = fn;
      });
      document.getElementById('sw-copy-btn').onclick = async function () {
        await RefUXP.copyText(item.hex);
        RefUI.toast('Copied ' + item.hex, 'success');
      };
    } else if (item.type === 'sticky') {
      document.getElementById('st-label').onchange = function (e) { RefState.updateItem(item.id, { label: e.target.value }); };
      document.getElementById('st-text').onchange = function (e) { RefState.updateItem(item.id, { text: e.target.value }); };
      bodyEl.querySelectorAll('[data-tone]').forEach(function (btn) {
        btn.onclick = function () {
          const t = RefUtils.STICKY_TONES.find(function (x) { return x.id === btn.getAttribute('data-tone'); });
          if (t) { RefState.updateItem(item.id, { tone: t.id, bg: t.bg, fg: t.fg }); render(); }
        };
      });
    } else if (item.type === 'heading' || item.type === 'text') {
      document.getElementById('tx-text').onchange = function (e) { RefState.updateItem(item.id, { text: e.target.value }); };
      document.getElementById('tx-size').onchange = function (e) { RefState.updateItem(item.id, { fontSize: RefUtils.clamp(Number(e.target.value) || 14, 10, 96) }); };
      document.getElementById('tx-color').oninput = function (e) { RefState.updateItem(item.id, { color: e.target.value }); };
      bodyEl.querySelectorAll('[data-talign]').forEach(function (btn) {
        btn.onclick = function () { RefState.updateItem(item.id, { align: btn.getAttribute('data-talign') }); render(); };
      });
    } else if (item.type === 'section') {
      document.getElementById('sec-title').onchange = function (e) { RefState.updateItem(item.id, { title: e.target.value }); };
      document.getElementById('sec-border').oninput = function (e) { RefState.updateItem(item.id, { borderColor: e.target.value }); };
    } else if (item.type === 'shape') {
      bodyEl.querySelectorAll('[data-shkind]').forEach(function (btn) {
        btn.onclick = function () { RefState.updateItem(item.id, { shapeKind: btn.getAttribute('data-shkind') }); render(); };
      });
      document.getElementById('sh-stroke').oninput = function (e) { RefState.updateItem(item.id, { stroke: e.target.value }); };
    } else if (item.type === 'link') {
      document.getElementById('lk-title').onchange = function (e) { RefState.updateItem(item.id, { title: e.target.value }); };
      document.getElementById('lk-url').onchange = function (e) { RefState.updateItem(item.id, { sourceUrl: e.target.value }); };
      document.getElementById('lk-text').onchange = function (e) { RefState.updateItem(item.id, { text: e.target.value }); };
      document.getElementById('lk-open').onclick = function () { RefUXP.openExternalUrl(item.sourceUrl); };
    }
  }

  root.RefInspector = { init: init, render: render };
})(window);
