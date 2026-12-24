/* Core utility helpers: IDs, escaping, URL validation, colour math, geometry */
(function (root) {
  function uid(prefix) {
    const rand = Math.random().toString(36).slice(2, 8);
    const ts = Date.now().toString(36).slice(-4);
    return (prefix || 'id') + '_' + ts + rand;
  }

  function clone(obj) {
    return JSON.parse(JSON.stringify(obj));
  }

  function clamp(val, min, max) {
    return Math.min(max, Math.max(min, val));
  }

  function escapeHtml(str) {
    if (str == null) return '';
    return String(str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function normalizeHex(input) {
    if (!input) return null;
    let h = String(input).trim().replace(/^#/, '');
    if (/^[0-9a-fA-F]{3}$/.test(h)) {
      h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2];
    }
    if (!/^[0-9a-fA-F]{6}$/.test(h)) return null;
    return '#' + h.toUpperCase();
  }

  function hexToRgb(hex) {
    const norm = normalizeHex(hex);
    if (!norm) return null;
    return {
      r: parseInt(norm.slice(1, 3), 16),
      g: parseInt(norm.slice(3, 5), 16),
      b: parseInt(norm.slice(5, 7), 16)
    };
  }

  function rgbToHex(r, g, b) {
    const to = (v) => clamp(Math.round(Number(v) || 0), 0, 255).toString(16).padStart(2, '0').toUpperCase();
    return '#' + to(r) + to(g) + to(b);
  }

  function contrastText(hex) {
    const rgb = hexToRgb(hex);
    if (!rgb) return '#ECECEF';
    const lum = (0.299 * rgb.r + 0.587 * rgb.g + 0.114 * rgb.b) / 255;
    return lum > 0.62 ? '#1A1A1D' : '#F4F4F6';
  }

  function validateUrl(raw) {
    if (!raw || typeof raw !== 'string') return { valid: false, error: 'Enter a URL.' };
    let trimmed = raw.trim();
    if (!/^https?:\/\//i.test(trimmed)) {
      trimmed = 'https://' + trimmed;
    }
    try {
      const parsed = new URL(trimmed);
      if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
        return { valid: false, error: 'Only http:// and https:// URLs are supported.' };
      }
      if (!parsed.hostname || parsed.hostname.indexOf('.') === -1) {
        return { valid: false, error: 'URL must contain a valid domain name.' };
      }
      return { valid: true, url: parsed.toString(), hostname: parsed.hostname.replace(/^www\./, '') };
    } catch (e) {
      return { valid: false, error: 'Please enter a valid web URL.' };
    }
  }

  function extractDomain(raw) {
    const v = validateUrl(raw);
    return v.valid ? v.hostname : raw || '';
  }

  function formatBytes(bytes) {
    if (!bytes || bytes <= 0) return '—';
    if (bytes < 1024) return bytes + ' B';
    if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + ' KB';
    return (bytes / (1024 * 1024)).toFixed(2) + ' MB';
  }

  function extFromName(name, mime) {
    if (name && name.indexOf('.') !== -1) {
      const ext = name.split('.').pop().toLowerCase().replace(/[^a-z0-9]/g, '');
      if (ext && ext.length <= 5) return ext === 'jpeg' ? 'jpg' : ext;
    }
    if (mime) {
      if (mime.indexOf('png') !== -1) return 'png';
      if (mime.indexOf('webp') !== -1) return 'webp';
      if (mime.indexOf('gif') !== -1) return 'gif';
      if (mime.indexOf('svg') !== -1) return 'svg';
      if (mime.indexOf('bmp') !== -1) return 'bmp';
    }
    return 'jpg';
  }

  function mimeFromExt(ext) {
    const map = {
      png: 'image/png',
      jpg: 'image/jpeg',
      jpeg: 'image/jpeg',
      webp: 'image/webp',
      gif: 'image/gif',
      svg: 'image/svg+xml',
      bmp: 'image/bmp'
    };
    return map[(ext || '').toLowerCase()] || 'image/jpeg';
  }

  function boundsOfObjects(objs) {
    if (!objs || !objs.length) return null;
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (let i = 0; i < objs.length; i++) {
      const o = objs[i];
      minX = Math.min(minX, o.x);
      minY = Math.min(minY, o.y);
      maxX = Math.max(maxX, o.x + o.w);
      maxY = Math.max(maxY, o.y + o.h);
    }
    return { x: minX, y: minY, w: maxX - minX, h: maxY - minY };
  }

  function rectsIntersect(a, b) {
    return !(a.x + a.w < b.x || b.x + b.w < a.x || a.y + a.h < b.y || b.y + b.h < a.y);
  }

  function debounce(fn, ms) {
    let t = null;
    return function () {
      const args = arguments;
      const ctx = this;
      if (t) clearTimeout(t);
      t = setTimeout(function () {
        t = null;
        fn.apply(ctx, args);
      }, ms);
    };
  }

  const BOARD_PRESETS = [
    { id: 'brand-identity', label: 'Brand Identity', color: '#4E8DF5' },
    { id: 'poster-design', label: 'Poster Design', color: '#E07A5F' },
    { id: 'album-artwork', label: 'Album Artwork', color: '#9B7EDE' },
    { id: 'editorial', label: 'Editorial', color: '#6FB98F' },
    { id: 'typography', label: 'Typography', color: '#D8A04A' },
    { id: 'packaging', label: 'Packaging', color: '#58B4C4' },
    { id: 'ui-inspiration', label: 'UI Inspiration', color: '#5E81F4' },
    { id: 'photography', label: 'Photography', color: '#B8B8C2' },
    { id: 'art-direction', label: 'Art Direction', color: '#D96B98' }
  ];

  const STICKY_TONES = [
    { id: 'paper', name: 'Warm Paper', bg: '#E6DEC8', fg: '#23201A' },
    { id: 'sand', name: 'Sand', bg: '#E2C9A2', fg: '#272017' },
    { id: 'sage', name: 'Sage', bg: '#C6D4C2', fg: '#1D241C' },
    { id: 'slate', name: 'Cool Slate', bg: '#C2CDD9', fg: '#1A2129' },
    { id: 'rose', name: 'Dusty Rose', bg: '#DFC5C8', fg: '#291D1F' },
    { id: 'charcoal', name: 'Dark Note', bg: '#2C2C33', fg: '#ECECEF' }
  ];

  /* Adobe Photoshop authentic workspace & pasteboard grays */
  const CANVAS_BACKGROUNDS = [
    { id: 'bg-pure-dark', label: 'PS Black', swatch: '#000000' },
    { id: 'bg-charcoal', label: 'PS Darkest', swatch: '#1E1E1E' },
    { id: 'bg-graphite', label: 'PS Dark Gray', swatch: '#282828' },
    { id: 'bg-warm-dark', label: 'PS Medium Gray', swatch: '#535353' },
    { id: 'bg-slate', label: 'PS Light Gray', swatch: '#B8B8B8' },
    { id: 'bg-studio-light', label: 'PS White', swatch: '#FFFFFF' }
  ];

  root.RefUtils = {
    uid: uid,
    clone: clone,
    clamp: clamp,
    escapeHtml: escapeHtml,
    normalizeHex: normalizeHex,
    hexToRgb: hexToRgb,
    rgbToHex: rgbToHex,
    contrastText: contrastText,
    validateUrl: validateUrl,
    extractDomain: extractDomain,
    formatBytes: formatBytes,
    extFromName: extFromName,
    mimeFromExt: mimeFromExt,
    boundsOfObjects: boundsOfObjects,
    rectsIntersect: rectsIntersect,
    debounce: debounce,
    BOARD_PRESETS: BOARD_PRESETS,
    STICKY_TONES: STICKY_TONES,
    CANVAS_BACKGROUNDS: CANVAS_BACKGROUNDS
  };
})(window);
