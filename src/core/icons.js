/* Crisp UXP-safe inline SVG icon set
 * Adobe Photoshop UXP does NOT reliably inherit fill="none" or stroke from root <svg>.
 * Every child primitive MUST declare its own explicit fill/stroke attributes!
 */
(function (root) {
  const RAW = {
    logo: '<rect x="2" y="2" width="8" height="11" rx="1.5" fill="#ECECEF" stroke="none"/><rect x="12" y="2" width="10" height="6" rx="1.5" fill="#3892BA" stroke="none"/><rect x="12" y="10" width="10" height="12" rx="1.5" fill="#ECECEF" stroke="none"/><rect x="2" y="15" width="8" height="7" rx="1.5" fill="#9A9AA4" stroke="none"/>',
    canvas: '<rect x="3" y="4" width="18" height="16" rx="2"/><rect x="6" y="7" width="5" height="6" rx="1"/><rect x="13" y="7" width="5" height="4" rx="1"/><rect x="13" y="13" width="5" height="4" rx="1"/>',
    moodboard: '<rect x="3" y="3.5" width="7.5" height="9.5" rx="1.4"/><rect x="13.5" y="3.5" width="7.5" height="5" rx="1.4"/><rect x="13.5" y="11" width="7.5" height="9.5" rx="1.4"/><rect x="3" y="15.5" width="7.5" height="5" rx="1.4"/>',
    library: '<path d="M4 5h6l2 2h8a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
    x: '<path d="M6 6l12 12M18 6L6 18"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    minus: '<path d="M5.5 12h13"/>',
    chevronDown: '<path d="M7.5 10l4.5 4.5 4.5-4.5"/>',
    chevronLeft: '<path d="M15 6l-6 6 6 6"/>',
    chevronRight: '<path d="M9 6l6 6-6 6"/>',
    undo: '<path d="M7 7H3v4"/><path d="M3 11a8 8 0 1 1 2.3 5.7"/>',
    redo: '<path d="M17 7h4v4"/><path d="M21 11a8 8 0 1 0-2.3 5.7"/>',
    sliders: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8M4 12h16"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
    sidebar: '<rect x="3" y="4.5" width="18" height="15" rx="2"/><path d="M15 4.5v15"/>',
    more: '<circle cx="12" cy="5.5" r="1.4" fill="__COLOR__" stroke="none"/><circle cx="12" cy="12" r="1.4" fill="__COLOR__" stroke="none"/><circle cx="12" cy="18.5" r="1.4" fill="__COLOR__" stroke="none"/>',
    pointer: '<path d="M6 3.5l13 8.8-5.7 1.3L10.7 19.5 6 3.5z"/>',
    hand: '<path d="M18 11.2V6.6a1.4 1.4 0 0 0-2.8 0v3.6M15.2 9.4V4.8a1.4 1.4 0 0 0-2.8 0v5.2M12.4 9.8V5.6a1.4 1.4 0 0 0-2.8 0v7.6l-1.9-1.9a1.45 1.45 0 0 0-2.05 2.05l4.2 5.15a4 4 0 0 0 3.1 1.5H15a3.8 3.8 0 0 0 3.8-3.8v-5a1.4 1.4 0 0 0-2.8 0"/>',
    heading: '<path d="M6.5 5.5v13M17.5 5.5v13M6.5 12h11"/>',
    type: '<path d="M5.5 7.5v-2h13v2M12 5.5v13M9.2 18.5h5.6"/>',
    sticky: '<path d="M5.5 4.5h13a1.5 1.5 0 0 1 1.5 1.5v8.5l-5.5 5.5H6a1.5 1.5 0 0 1-1.5-1.5V6a1.5 1.5 0 0 1 1-1.5z"/><path d="M14.5 20v-4.5a1 1 0 0 1 1-1H20"/>',
    swatch: '<rect x="5" y="4" width="14" height="16" rx="2"/><rect x="5" y="4" width="14" height="9.5" rx="2" fill="__COLOR__" opacity="0.28" stroke="none"/><path d="M5 13.5h14M8.5 16.8h4.5"/>',
    palette: '<circle cx="12" cy="12" r="8.5"/><circle cx="9.2" cy="9.5" r="1.2" fill="__COLOR__" stroke="none"/><circle cx="14.5" cy="9" r="1.2" fill="__COLOR__" stroke="none"/><circle cx="8.5" cy="14" r="1.2" fill="__COLOR__" stroke="none"/><circle cx="14" cy="14.8" r="1.4" fill="__COLOR__" stroke="none"/>',
    section: '<rect x="4" y="6.5" width="16" height="13" rx="1.8" stroke-dasharray="3.2 2.4"/><path d="M4.5 3.5h5"/>',
    square: '<rect x="4.5" y="4.5" width="15" height="15" rx="2"/>',
    circle: '<circle cx="12" cy="12" r="8"/>',
    arrow: '<path d="M5.5 18.5l13-13M11.5 5.5h7v7"/>',
    image: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.6"/><path d="M21 16l-5-5-6 6-2-2-5 5"/>',
    link: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1.5 1.5"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1.5-1.5"/>',
    external: '<path d="M14 4h6v6M20 4L10 14M18 13v5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h5"/>',
    upload: '<path d="M12 16V4M7 9l5-5 5 5M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/>',
    clipboard: '<rect x="8" y="3" width="8" height="3" rx="1"/><path d="M8 5H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2"/>',
    camera: '<path d="M4 8a2 2 0 0 1 2-2h2l1.5-2h5L16 6h2a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8z"/><circle cx="12" cy="13" r="3.5"/>',
    lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    unlock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 7.6-1.7"/>',
    trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1l1-13M10 11v6M14 11v6"/>',
    copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h9"/>',
    group: '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/><path d="M14 5h5v5M5 14v5h5"/>',
    ungroup: '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>',
    bringFront: '<rect x="8" y="8" width="12" height="12" rx="1.5" fill="__COLOR__" opacity="0.25" stroke="none"/><rect x="4" y="4" width="12" height="12" rx="1.5"/>',
    sendBack: '<rect x="4" y="4" width="12" height="12" rx="1.5" fill="__COLOR__" opacity="0.25" stroke="none"/><rect x="8" y="8" width="12" height="12" rx="1.5"/>',
    fit: '<path d="M4 9V5a1 1 0 0 1 1-1h4M15 4h4a1 1 0 0 1 1 1v4M20 15v4a1 1 0 0 1-1 1h-4M9 20H5a1 1 0 0 1-1-1v-4"/>',
    target: '<circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="2" fill="__COLOR__" stroke="none"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/>',
    grid: '<path d="M3 9h18M3 15h18M9 3v18M15 3v18"/>',
    list: '<path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01"/>',
    alignLeft: '<path d="M4 4v16M8 7h10v3H8zM8 14h6v3H8z"/>',
    alignCenterH: '<path d="M12 4v16M6 7h12v3H6zM8 14h8v3H8z"/>',
    alignRight: '<path d="M20 4v16M6 7h10v3H6zM10 14h6v3h-6z"/>',
    alignTop: '<path d="M4 4h16M7 8v10h3V8zM14 8v6h3V8z"/>',
    alignCenterV: '<path d="M4 12h16M7 6v12h3V6zM14 8v8h3V8z"/>',
    alignBottom: '<path d="M4 20h16M7 6v10h3V6zM14 10v6h3v-6z"/>',
    distH: '<path d="M4 4v16M20 4v16"/><rect x="9" y="7" width="6" height="10" rx="1"/>',
    distV: '<path d="M4 4h16M4 20h16"/><rect x="7" y="9" width="10" height="6" rx="1"/>',
    ps: '<rect x="3" y="3" width="18" height="18" rx="3"/><path d="M8 16V8h3.2a2.2 2.2 0 0 1 0 4.4H8M16.5 11.2c-.8-.6-2.4-.5-2.4.7s2.6 1 2.6 2.6c0 1.4-1.8 1.8-2.9 1"/>',
    maximize: '<path d="M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7"/>',
    compare: '<rect x="3" y="5" width="8" height="14" rx="1"/><rect x="13" y="5" width="8" height="14" rx="1"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    folder: '<path d="M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6z"/>',
    tag: '<path d="M3 12V4h8l9 9-8 8-9-9z"/><circle cx="7.5" cy="7.5" r="1.2" fill="__COLOR__" stroke="none"/>',
    download: '<path d="M12 4v12M7 11l5 5 5-5M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/>',
    pin: '<path d="M9.5 4.5h5l-.8 5.2 2.8 2.8h-9l2.8-2.8-.8-5.2z"/><path d="M12 12.5v7"/>',
    winMin: '<path d="M5.5 12h13"/>',
    winMax: '<rect x="5.5" y="5.5" width="13" height="13" rx="1.4"/>',
    winClose: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
    rotateCw: '<path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/>',
    rotateCcw: '<path d="M3 12a9 9 0 1 0 2.64-6.36"/><path d="M3 3v6h6"/>'
  };

  function stampChildAttrs(inner, col) {
    // Inject explicit fill="none" stroke="..." on every child tag that doesn't already specify fill=
    return inner.replace(/<(path|rect|circle|line|polyline|polygon)([^>]*?)\/>/g, function (full, tag, attrs) {
      if (/\bfill=/.test(attrs)) {
        return '<' + tag + attrs + '/>';
      }
      return '<' + tag + attrs + ' fill="none" stroke="' + col + '" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>';
    });
  }

  function icon(name, size, color) {
    const s = size || 15;
    const col = color || '#D0D0D8';
    let inner = (RAW[name] || RAW.square).replace(/__COLOR__/g, col);
    inner = stampChildAttrs(inner, col);
    return '<svg xmlns="http://www.w3.org/2000/svg" width="' + s + '" height="' + s +
      '" viewBox="0 0 24 24" style="display:block;flex-shrink:0">' + inner + '</svg>';
  }

  function hydrateIcons(container) {
    const scope = container || document;
    const nodes = scope.querySelectorAll('[data-icon]');
    for (let i = 0; i < nodes.length; i++) {
      const el = nodes[i];
      const name = el.getAttribute('data-icon');
      const sz = parseInt(el.getAttribute('data-icon-size'), 10) || 15;
      const col = el.getAttribute('data-icon-color') || '#D0D0D8';
      if (name && !el.querySelector('svg')) {
        el.innerHTML = icon(name, sz, col);
      }
    }
  }

  root.RefIcons = { icon: icon, hydrateIcons: hydrateIcons };
})(window);
