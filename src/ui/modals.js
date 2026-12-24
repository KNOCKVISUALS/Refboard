/* Modals & Lightbox / Side-by-Side Comparison Viewer */
(function (root) {
  function openCreateBoardModal() {
    let selectedPreset = 'art-direction';
    const wrap = document.createElement('div');
    wrap.innerHTML =
      '<div class="insp-field"><label class="insp-label">Board Name</label>' +
      '<input class="insp-input" id="mb-name" placeholder="e.g. Autumn Campaign Direction" /></div>' +
      '<div class="insp-field" style="margin-top:10px"><label class="insp-label">Creative Category</label>' +
      '<div class="preset-chips">' +
      RefUtils.BOARD_PRESETS.map(function (p) {
        return '<div role="button" tabindex="0" class="preset-chip' + (p.id === selectedPreset ? ' is-active' : '') + '" data-preset="' + p.id + '">' + RefUtils.escapeHtml(p.label) + '</div>';
      }).join('') + '</div></div>';

    wrap.querySelectorAll('[data-preset]').forEach(function (chip) {
      chip.onclick = function () {
        selectedPreset = chip.getAttribute('data-preset');
        wrap.querySelectorAll('[data-preset]').forEach(function (c) { c.classList.remove('is-active'); });
        chip.classList.add('is-active');
      };
    });

    RefUI.openModal({
      title: 'Create New Board',
      body: wrap,
      buttons: [
        { label: 'Cancel', className: 'btn-secondary' },
        {
          label: 'Create Board',
          className: 'btn-primary',
          onClick: function () {
            const name = wrap.querySelector('#mb-name').value.trim() || 'Untitled Board';
            RefState.createBoard(name, selectedPreset);
            RefCanvas.loadBoardViewport();
            RefUI.toast('Created "' + name + '"', 'success');
          }
        }
      ]
    });
    setTimeout(function () { const i = document.getElementById('mb-name'); if (i) i.focus(); }, 0);
  }

  function openRenameBoardModal(board) {
    const wrap = document.createElement('div');
    wrap.innerHTML = '<div class="insp-field"><label class="insp-label">Board Name</label><input class="insp-input" id="rb-name" value="' + RefUtils.escapeHtml(board.name) + '" /></div>';
    RefUI.openModal({
      title: 'Rename Board',
      body: wrap,
      buttons: [
        { label: 'Cancel', className: 'btn-secondary' },
        {
          label: 'Save',
          className: 'btn-primary',
          onClick: function () {
            const val = wrap.querySelector('#rb-name').value.trim();
            if (!val) return false;
            RefState.renameBoard(board.id, val);
            RefUI.toast('Board renamed', 'success');
          }
        }
      ]
    });
    setTimeout(function () { const i = document.getElementById('rb-name'); if (i) { i.focus(); i.select(); } }, 0);
  }

  function openCreateCollectionModal() {
    const wrap = document.createElement('div');
    wrap.innerHTML = '<div class="insp-field"><label class="insp-label">Collection Name</label><input class="insp-input" id="col-name" placeholder="e.g. Packaging Textures" /></div>';
    RefUI.openModal({
      title: 'New Collection',
      body: wrap,
      buttons: [
        { label: 'Cancel', className: 'btn-secondary' },
        {
          label: 'Create',
          className: 'btn-primary',
          onClick: function () {
            const val = wrap.querySelector('#col-name').value.trim();
            if (!val) return false;
            RefState.createCollection(val);
            RefUI.toast('Collection created', 'success');
          }
        }
      ]
    });
    setTimeout(function () { const i = document.getElementById('col-name'); if (i) i.focus(); }, 0);
  }

  function openRenameCollectionModal(col) {
    const wrap = document.createElement('div');
    wrap.innerHTML = '<div class="insp-field"><label class="insp-label">Collection Name</label><input class="insp-input" id="rcol-name" value="' + RefUtils.escapeHtml(col.name) + '" /></div>';
    RefUI.openModal({
      title: 'Rename Collection',
      body: wrap,
      buttons: [
        { label: 'Cancel', className: 'btn-secondary' },
        {
          label: 'Save',
          className: 'btn-primary',
          onClick: function () {
            const val = wrap.querySelector('#rcol-name').value.trim();
            if (!val) return false;
            RefState.renameCollection(col.id, val);
          }
        }
      ]
    });
  }

  function openAddUrlModal(kind, worldPt) {
    const isImage = kind === 'image';
    const wrap = document.createElement('div');
    wrap.innerHTML =
      '<div class="insp-field"><label class="insp-label">' + (isImage ? 'Direct Image URL' : 'Website URL') + '</label>' +
      '<input class="insp-input" id="url-input" placeholder="https://example.com/' + (isImage ? 'image.jpg' : 'article') + '" /></div>' +
      (!isImage ? '<div class="insp-field"><label class="insp-label">Title (optional)</label><input class="insp-input" id="url-title" placeholder="Creative reference title" /></div>' : '') +
      '<div class="insp-field"><label class="insp-label">Notes (optional)</label><input class="insp-input" id="url-note" placeholder="Why you saved this…" /></div>' +
      '<div class="form-hint">' + (isImage
        ? 'Fetches the image directly into your local library. Sites that block cross-origin requests will report an error rather than failing silently.'
        : 'Saves a clickable reference card on your board and in the Library.') + '</div>' +
      '<div class="form-error is-hidden" id="url-err"></div>';

    RefUI.openModal({
      title: isImage ? 'Add Image from URL' : 'Add Website Reference',
      body: wrap,
      buttons: [
        { label: 'Cancel', className: 'btn-secondary' },
        {
          label: isImage ? 'Import Image' : 'Save Link',
          className: 'btn-primary',
          close: false,
          onClick: async function () {
            const errEl = wrap.querySelector('#url-err');
            errEl.classList.add('is-hidden');
            const raw = wrap.querySelector('#url-input').value;
            const check = RefUtils.validateUrl(raw);
            if (!check.valid) {
              errEl.textContent = check.error;
              errEl.classList.remove('is-hidden');
              return false;
            }
            const note = wrap.querySelector('#url-note').value.trim();
            if (isImage) {
              RefUI.closeModal();
              await RefApp.importImageFromUrl(check.url, worldPt, note);
            } else {
              const title = (wrap.querySelector('#url-title').value.trim()) || check.hostname;
              const center = worldPt || RefCanvas.getViewportCenterWorld();
              const asset = RefState.addAsset({
                type: 'link',
                name: title,
                sourceUrl: check.url,
                description: note
              });
              RefState.addItem({
                type: 'link',
                assetId: asset.id,
                sourceUrl: check.url,
                title: title,
                text: note || check.url,
                x: Math.round(center.x - 130),
                y: Math.round(center.y - 70),
                w: 260,
                h: 140
              });
              RefUI.closeModal();
              RefUI.toast('Website reference saved', 'success');
            }
          }
        }
      ]
    });
    setTimeout(function () { const i = document.getElementById('url-input'); if (i) i.focus(); }, 0);
  }

  async function openSettingsModal() {
    const info = await RefStorage.getStorageInfo();
    const uxpInfo = RefUXP.getUXPVersionInfo();
    const doc = RefPS.getActiveDocumentInfo();
    const s = RefState.getState();

    const wrap = document.createElement('div');
    wrap.innerHTML =
      '<div class="insp-section" style="padding-top:0">' +
      '  <div class="insp-section-title">Runtime &amp; Storage</div>' +
      '  <div class="insp-kv"><span class="insp-kv-k">Environment</span><span class="insp-kv-v">' + RefUtils.escapeHtml(uxpInfo.runtime) + '</span></div>' +
      '  <div class="insp-kv"><span class="insp-kv-k">UXP Version</span><span class="insp-kv-v">' + RefUtils.escapeHtml(uxpInfo.version) + '</span></div>' +
      '  <div class="insp-kv"><span class="insp-kv-k">Storage</span><span class="insp-kv-v">' + RefUtils.escapeHtml(info.mode) + '</span></div>' +
      '  <div class="insp-kv"><span class="insp-kv-k">Active PS Doc</span><span class="insp-kv-v">' + (doc ? RefUtils.escapeHtml(doc.name) : 'None') + '</span></div>' +
      '</div>' +
      '<div class="insp-section">' +
      '  <div class="insp-section-title">Preferences</div>' +
      '  <label style="display:flex;align-items:center;font-size:12px;margin-bottom:6px;cursor:pointer">' +
      '    <input type="checkbox" id="set-snap" style="margin-right:8px"' + (s.settings.snapEnabled ? ' checked' : '') + ' /> Smart snap &amp; alignment guides' +
      '  </label>' +
      '  <label style="display:flex;align-items:center;font-size:12px;cursor:pointer">' +
      '    <input type="checkbox" id="set-autosave" style="margin-right:8px"' + (s.settings.autoSave ? ' checked' : '') + ' /> Automatic local persistence' +
      '  </label>' +
      '</div>' +
      '<div class="insp-section insp-actions-stack" style="border-bottom:none;padding-bottom:0">' +
      '  <div class="insp-section-title">Data Management</div>' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="set-export">Export Board Metadata (JSON)</div>' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="set-import">Import Metadata Backup (JSON)</div>' +
      '  <div role="button" tabindex="0" class="btn-secondary btn-sm btn-full" id="set-clear-thumbs">Clear Thumbnail Cache</div>' +
      '  <div class="form-hint">Boards &amp; assets are stored locally on your device. No cloud account or sign-in required.</div>' +
      '</div>';

    wrap.querySelector('#set-snap').onchange = function (e) { RefState.updateSettings({ snapEnabled: e.target.checked }); };
    wrap.querySelector('#set-autosave').onchange = function (e) { RefState.updateSettings({ autoSave: e.target.checked }); };
    wrap.querySelector('#set-export').onclick = async function () {
      const ok = await RefUXP.saveTextFile('refboard-backup.json', RefState.exportBackupJSON(), 'json');
      if (ok) RefUI.toast('Backup exported', 'success');
    };
    wrap.querySelector('#set-import').onclick = async function () {
      try {
        const txt = await RefUXP.openTextFile();
        if (!txt) return;
        await RefState.importBackupJSON(txt);
        RefCanvas.loadBoardViewport();
        RefUI.closeModal();
        RefUI.toast('Backup imported successfully', 'success');
      } catch (err) {
        RefUI.toast('Import failed: ' + err.message, 'error');
      }
    };
    wrap.querySelector('#set-clear-thumbs').onclick = async function () {
      const n = await RefStorage.clearThumbCache(RefState.getState().assets);
      RefUI.toast('Cleared ' + n + ' cached thumbnail(s)', 'success');
    };

    RefUI.openModal({
      title: 'Refboard Settings',
      body: wrap,
      buttons: [{ label: 'Done', className: 'btn-primary' }]
    });
  }

  /* Distraction-Free Focus Viewer & Side-by-Side Image Comparison */
  function openLightbox(initialItemId) {
    const layer = document.getElementById('lightbox-layer');
    const board = RefState.getActiveBoard();
    if (!layer || !board) return;
    const images = board.items.filter(function (i) { return i.type === 'image'; });
    if (!images.length) return;

    let idx = Math.max(0, images.findIndex(function (i) { return i.id === initialItemId; }));
    let compareMode = false;

    function draw() {
      const cur = images[idx];
      const nextItem = images.length > 1 ? images[(idx + 1) % images.length] : null;
      const curAsset = RefState.getAsset(cur.assetId);
      const nextAsset = nextItem ? RefState.getAsset(nextItem.assetId) : null;

      layer.innerHTML =
        '<div class="lightbox-topbar">' +
        '  <div class="lightbox-title">' + RefUtils.escapeHtml(curAsset ? curAsset.name : 'Reference') + (compareMode && nextAsset ? '  vs  ' + RefUtils.escapeHtml(nextAsset.name) : '') + '</div>' +
        '  <div class="lightbox-actions">' +
        (images.length > 1 ? '<div role="button" tabindex="0" class="btn-secondary btn-sm' + (compareMode ? ' is-active' : '') + '" id="lb-compare">' + RefIcons.icon('compare', 12) + '<span style="margin-left:4px">Compare</span></div>' : '') +
        (curAsset ? '<div role="button" tabindex="0" class="btn-secondary btn-sm" id="lb-pal">Palette</div>' : '') +
        (RefPS.isAvailable() && curAsset ? '<div role="button" tabindex="0" class="btn-primary btn-sm" id="lb-ps">Place in PS</div>' : '') +
        '    <div role="button" tabindex="0" class="icon-btn" id="lb-close" title="Close (Esc)">' + RefIcons.icon('x', 16) + '</div>' +
        '  </div>' +
        '</div>' +
        '<div class="lightbox-stage">' +
        (images.length > 1 ? '<div role="button" tabindex="0" class="lightbox-nav prev" id="lb-prev">' + RefIcons.icon('chevronLeft', 18) + '</div>' : '') +
        '  <div class="lightbox-pane"><img id="lb-img-a" alt="" /><div class="lightbox-pane-caption">' +
            (curAsset ? RefUtils.escapeHtml(curAsset.name + ' · ' + (curAsset.width || '?') + '×' + (curAsset.height || '?')) : '') +
        '  </div></div>' +
        (compareMode && nextAsset
          ? '<div class="lightbox-pane"><img id="lb-img-b" alt="" /><div class="lightbox-pane-caption">' +
            RefUtils.escapeHtml(nextAsset.name + ' · ' + (nextAsset.width || '?') + '×' + (nextAsset.height || '?')) +
            '</div></div>'
          : '') +
        (images.length > 1 ? '<div role="button" tabindex="0" class="lightbox-nav next" id="lb-next">' + RefIcons.icon('chevronRight', 18) + '</div>' : '') +
        '</div>';

      layer.classList.remove('is-hidden');

      if (curAsset) {
        RefStorage.resolveAssetUrl(curAsset, false).then(function (u) {
          const el = document.getElementById('lb-img-a');
          if (u && el) el.src = u;
        });
      }
      if (compareMode && nextAsset) {
        RefStorage.resolveAssetUrl(nextAsset, false).then(function (u) {
          const el = document.getElementById('lb-img-b');
          if (u && el) el.src = u;
        });
      }

      const closeFn = function () {
        layer.classList.add('is-hidden');
        layer.innerHTML = '';
        window.removeEventListener('keydown', keyFn);
        if (typeof RefStorage.releaseFullUrls === 'function') RefStorage.releaseFullUrls();
      };
      const prevBtn = document.getElementById('lb-prev');
      if (prevBtn) prevBtn.onclick = function () { idx = (idx - 1 + images.length) % images.length; draw(); };
      const nextBtn = document.getElementById('lb-next');
      if (nextBtn) nextBtn.onclick = function () { idx = (idx + 1) % images.length; draw(); };
      const cmpBtn = document.getElementById('lb-compare');
      if (cmpBtn) cmpBtn.onclick = function () { compareMode = !compareMode; draw(); };
      const palBtn = document.getElementById('lb-pal');
      if (palBtn) palBtn.onclick = function () { RefApp.extractPaletteFromAsset(curAsset, cur); };
      const psBtn = document.getElementById('lb-ps');
      if (psBtn) psBtn.onclick = function () { RefApp.placeAssetInPS(curAsset); };
      document.getElementById('lb-close').onclick = closeFn;

      function keyFn(ev) {
        if (ev.key === 'Escape') closeFn();
        if (ev.key === 'ArrowLeft' && images.length > 1) { idx = (idx - 1 + images.length) % images.length; draw(); }
        if (ev.key === 'ArrowRight' && images.length > 1) { idx = (idx + 1) % images.length; draw(); }
      }
      window.addEventListener('keydown', keyFn);
    }

    draw();
  }

  root.RefModals = {
    openCreateBoardModal: openCreateBoardModal,
    openRenameBoardModal: openRenameBoardModal,
    openCreateCollectionModal: openCreateCollectionModal,
    openRenameCollectionModal: openRenameCollectionModal,
    openAddUrlModal: openAddUrlModal,
    openSettingsModal: openSettingsModal,
    openLightbox: openLightbox
  };
})(window);
