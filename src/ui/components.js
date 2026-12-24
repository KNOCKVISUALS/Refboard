/* Reusable UI primitives: Toasts, Popover Menus, Confirm Modal */
(function (root) {
  let activePopoverClose = null;

  function toast(message, kind, durationMs) {
    const container = document.getElementById('toast-container');
    if (!container) return;
    const el = document.createElement('div');
    el.className = 'toast' + (kind ? ' is-' + kind : '');
    el.textContent = message;
    container.appendChild(el);
    setTimeout(function () {
      el.style.opacity = '0';
      el.style.transition = 'opacity 180ms ease';
      setTimeout(function () {
        if (el.parentNode) el.parentNode.removeChild(el);
      }, 200);
    }, durationMs || 2600);
  }

  function closePopover() {
    const layer = document.getElementById('popover-layer');
    if (layer) {
      layer.innerHTML = '';
      layer.classList.add('is-hidden');
    }
    if (activePopoverClose) {
      const fn = activePopoverClose;
      activePopoverClose = null;
      fn();
    }
  }

  function openMenu(anchorOrPoint, items, opts) {
    closePopover();
    const layer = document.getElementById('popover-layer');
    if (!layer) return;
    const menu = document.createElement('div');
    menu.className = 'popover-menu';
    if (opts && opts.minWidth) menu.style.minWidth = opts.minWidth + 'px';

    items.forEach(function (item) {
      if (item.divider) {
        const div = document.createElement('div');
        div.className = 'menu-divider';
        menu.appendChild(div);
        return;
      }
      if (item.section) {
        const sec = document.createElement('div');
        sec.className = 'menu-section-label';
        sec.textContent = item.section;
        menu.appendChild(sec);
        return;
      }
      const btn = document.createElement('div'); btn.setAttribute('role', 'button'); btn.tabIndex = 0;
      btn.className = 'menu-item' +
        (item.active ? ' is-active' : '') +
        (item.danger ? ' is-danger' : '');
      if (item.disabled) { btn.classList.add('is-disabled'); btn.setAttribute('aria-disabled', 'true'); }

      const left = document.createElement('span');
      left.className = 'menu-item-left';
      if (item.swatch) {
        const sw = document.createElement('span');
        sw.style.width = '11px';
        sw.style.height = '11px';
        sw.style.borderRadius = '3px';
        sw.style.background = item.swatch;
        sw.style.border = '1px solid rgba(255,255,255,0.22)';
        sw.style.marginRight = '8px';
        sw.style.flexShrink = '0';
        left.appendChild(sw);
      } else if (item.icon) {
        const ic = document.createElement('span');
        ic.className = 'menu-item-icon';
        ic.innerHTML = RefIcons.icon(item.icon, 13);
        left.appendChild(ic);
      }
      const lbl = document.createElement('span');
      lbl.className = 'menu-item-label';
      lbl.textContent = item.label;
      left.appendChild(lbl);
      btn.appendChild(left);

      if (item.hint) {
        const h = document.createElement('span');
        h.className = 'menu-item-hint';
        h.textContent = item.hint;
        btn.appendChild(h);
      } else if (item.checked) {
        const ck = document.createElement('span');
        ck.className = 'menu-item-hint';
        ck.innerHTML = RefIcons.icon('check', 12);
        btn.appendChild(ck);
      }

      btn.addEventListener('click', function (ev) {
        ev.stopPropagation();
        closePopover();
        if (item.action) item.action();
      });
      menu.appendChild(btn);
    });

    layer.innerHTML = '';
    layer.appendChild(menu);
    layer.classList.remove('is-hidden');

    // Compute anchored coordinates clamped inside viewport
    let leftPx = 12;
    let topPx = 44;
    if (anchorOrPoint && typeof anchorOrPoint.getBoundingClientRect === 'function') {
      const r = anchorOrPoint.getBoundingClientRect();
      leftPx = opts && opts.align === 'right' ? r.right - menu.offsetWidth : r.left;
      topPx = r.bottom + 4;
    } else if (anchorOrPoint && typeof anchorOrPoint.x === 'number') {
      leftPx = anchorOrPoint.x;
      topPx = anchorOrPoint.y;
    }

    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const mw = menu.offsetWidth || 200;
    const mh = menu.offsetHeight || 160;
    leftPx = Math.max(8, Math.min(vw - mw - 8, leftPx));
    topPx = Math.max(8, Math.min(vh - mh - 8, topPx));
    menu.style.left = leftPx + 'px';
    menu.style.top = topPx + 'px';

    layer.onclick = function (ev) {
      if (ev.target === layer) closePopover();
    };
  }

  function closeModal() {
    const layer = document.getElementById('modal-layer');
    if (layer) {
      layer.innerHTML = '';
      layer.classList.add('is-hidden');
      layer.onclick = null;
    }
  }

  function openModal(opts) {
    closePopover();
    const layer = document.getElementById('modal-layer');
    if (!layer) return null;
    const card = document.createElement('div');
    card.className = 'modal-card' + (opts.wide ? ' is-wide' : '');

    const header = document.createElement('div');
    header.className = 'modal-header';
    const title = document.createElement('div');
    title.className = 'modal-title';
    title.textContent = opts.title || '';
    const closeBtn = document.createElement('div'); closeBtn.setAttribute('role', 'button'); closeBtn.tabIndex = 0;
    closeBtn.className = 'icon-btn-tiny';
    closeBtn.innerHTML = RefIcons.icon('x', 14);
    closeBtn.addEventListener('click', closeModal);
    header.appendChild(title);
    header.appendChild(closeBtn);
    card.appendChild(header);

    const body = document.createElement('div');
    body.className = 'modal-body';
    if (typeof opts.body === 'string') {
      body.innerHTML = opts.body;
    } else if (opts.body instanceof Node) {
      body.appendChild(opts.body);
    }
    card.appendChild(body);

    if (opts.buttons && opts.buttons.length) {
      const footer = document.createElement('div');
      footer.className = 'modal-footer';
      opts.buttons.forEach(function (b) {
        const btn = document.createElement('div'); btn.setAttribute('role', 'button'); btn.tabIndex = 0;
        btn.className = b.className || 'btn-secondary';
        btn.textContent = b.label;
        btn.addEventListener('click', function () {
          if (b.onClick) {
            const res = b.onClick(card);
            if (res !== false && b.close !== false) closeModal();
          } else if (b.close !== false) {
            closeModal();
          }
        });
        footer.appendChild(btn);
      });
      card.appendChild(footer);
    }

    layer.innerHTML = '';
    layer.appendChild(card);
    layer.classList.remove('is-hidden');
    layer.onclick = function (ev) {
      if (ev.target === layer) closeModal();
    };
    return card;
  }

  function confirmDialog(title, message, confirmLabel, isDanger) {
    return new Promise(function (resolve) {
      let settled = false;
      const done = function (val) {
        if (!settled) { settled = true; resolve(val); }
      };
      openModal({
        title: title,
        body: '<p style="margin:0;color:var(--text-secondary);font-size:12px;line-height:1.5">' + RefUtils.escapeHtml(message) + '</p>',
        buttons: [
          { label: 'Cancel', className: 'btn-secondary', onClick: function () { done(false); } },
          { label: confirmLabel || 'Confirm', className: isDanger ? 'btn-danger' : 'btn-primary', onClick: function () { done(true); } }
        ]
      });
      const layer = document.getElementById('modal-layer');
      const oldClick = layer.onclick;
      layer.onclick = function (ev) {
        if (ev.target === layer) done(false);
        if (oldClick) oldClick(ev);
      };
    });
  }

  root.RefUI = {
    toast: toast,
    openMenu: openMenu,
    closePopover: closePopover,
    openModal: openModal,
    closeModal: closeModal,
    confirmDialog: confirmDialog
  };
})(window);
