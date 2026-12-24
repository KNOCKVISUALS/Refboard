/* Image helpers: pure-JS base64 (zero btoa dependency), binary header dimension parser, timeout-safe loadImage, palette extraction */
(function (root) {
  const B64_CHARS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

  function arrayBufferToBase64(buffer) {
    const bytes = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer);
    const len = bytes.length;
    const out = [];
    for (let i = 0; i < len; i += 3) {
      const a = bytes[i];
      const b = i + 1 < len ? bytes[i + 1] : 0;
      const c = i + 2 < len ? bytes[i + 2] : 0;
      const triplet = (a << 16) | (b << 8) | c;
      out.push(
        B64_CHARS[(triplet >> 18) & 63] +
        B64_CHARS[(triplet >> 12) & 63] +
        (i + 1 < len ? B64_CHARS[(triplet >> 6) & 63] : '=') +
        (i + 2 < len ? B64_CHARS[triplet & 63] : '=')
      );
    }
    return out.join('');
  }

  function base64ToUint8Array(base64) {
    const clean = (base64.indexOf(',') !== -1 ? base64.split(',')[1] : base64).replace(/\s+/g, '');
    if (typeof atob === 'function') {
      const bin = atob(clean);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      return bytes;
    }
    // Pure-JS fallback if atob is unavailable
    const lookup = new Uint8Array(128);
    for (let i = 0; i < B64_CHARS.length; i++) lookup[B64_CHARS.charCodeAt(i)] = i;
    const len = clean.length;
    let pad = 0;
    if (clean[len - 1] === '=') pad++;
    if (clean[len - 2] === '=') pad++;
    const outLen = Math.floor((len * 3) / 4) - pad;
    const out = new Uint8Array(outLen);
    let p = 0;
    for (let i = 0; i < len; i += 4) {
      const e1 = lookup[clean.charCodeAt(i)];
      const e2 = lookup[clean.charCodeAt(i + 1)];
      const e3 = lookup[clean.charCodeAt(i + 2)];
      const e4 = lookup[clean.charCodeAt(i + 3)];
      const t = (e1 << 18) | (e2 << 12) | (e3 << 6) | e4;
      if (p < outLen) out[p++] = (t >> 16) & 255;
      if (p < outLen) out[p++] = (t >> 8) & 255;
      if (p < outLen) out[p++] = t & 255;
    }
    return out;
  }

  /* Pure-JS binary dimension reader (PNG, JPEG, GIF, BMP, WebP) — instant & zero DOM dependency */
  function getDimensionsFromBuffer(arrayBuffer) {
    try {
      const buf = arrayBuffer instanceof Uint8Array ? arrayBuffer : new Uint8Array(arrayBuffer);
      const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);

      if (buf.length >= 24 && buf[0] === 0x89 && buf[1] === 0x50 && buf[2] === 0x4E && buf[3] === 0x47) {
        return { width: view.getUint32(16, false), height: view.getUint32(20, false) };
      }
      if (buf.length >= 10 && buf[0] === 0x47 && buf[1] === 0x49 && buf[2] === 0x46) {
        return { width: view.getUint16(6, true), height: view.getUint16(8, true) };
      }
      if (buf.length >= 26 && buf[0] === 0x42 && buf[1] === 0x4D) {
        return { width: Math.abs(view.getInt32(18, true)), height: Math.abs(view.getInt32(22, true)) };
      }
      if (buf.length >= 4 && buf[0] === 0xFF && buf[1] === 0xD8) {
        let offset = 2;
        while (offset + 9 < buf.length) {
          if (buf[offset] !== 0xFF) { offset++; continue; }
          const marker = buf[offset + 1];
          if (marker === 0xD8 || marker === 0xD9 || marker === 0x01 || (marker >= 0xD0 && marker <= 0xD7)) {
            offset += 2;
            continue;
          }
          const len = view.getUint16(offset + 2, false);
          if (marker === 0xC0 || marker === 0xC1 || marker === 0xC2 || marker === 0xC3) {
            return { height: view.getUint16(offset + 5, false), width: view.getUint16(offset + 7, false) };
          }
          if (len < 2) break;
          offset += 2 + len;
        }
      }
      if (buf.length >= 30 && buf[0] === 0x52 && buf[1] === 0x49 && buf[2] === 0x46 && buf[3] === 0x46 &&
        buf[8] === 0x57 && buf[9] === 0x45 && buf[10] === 0x42 && buf[11] === 0x50) {
        const chunk = String.fromCharCode(buf[12], buf[13], buf[14], buf[15]);
        if (chunk === 'VP8X' && buf.length >= 30) {
          return {
            width: 1 + (buf[24] | (buf[25] << 8) | (buf[26] << 16)),
            height: 1 + (buf[27] | (buf[28] << 8) | (buf[29] << 16))
          };
        }
        if (chunk === 'VP8 ' && buf.length >= 30) {
          return { width: view.getUint16(26, true) & 0x3FFF, height: view.getUint16(28, true) & 0x3FFF };
        }
        if (chunk === 'VP8L' && buf.length >= 25) {
          const b0 = buf[21], b1 = buf[22], b2 = buf[23], b3 = buf[24];
          return {
            width: 1 + (((b1 & 0x3F) << 8) | b0),
            height: 1 + (((b3 & 0x0F) << 10) | (b2 << 2) | ((b1 & 0xC0) >> 6))
          };
        }
      }
    } catch (e) { }
    return null;
  }

  /* Timeout-safe loadImage — NEVER hangs inside UXP if detached Image doesn't fire onload */
  function loadImage(src, timeoutMs) {
    return new Promise(function (resolve, reject) {
      let done = false;
      const timer = setTimeout(function () {
        if (!done) { done = true; reject(new Error('Image decode timed out.')); }
      }, timeoutMs || 2500);
      try {
        const img = new Image();
        if (/^https?:\/\//i.test(src)) img.crossOrigin = 'anonymous';
        img.onload = function () { if (!done) { done = true; clearTimeout(timer); resolve(img); } };
        img.onerror = function () { if (!done) { done = true; clearTimeout(timer); reject(new Error('Could not decode image.')); } };
        img.src = src;
      } catch (err) {
        if (!done) { done = true; clearTimeout(timer); reject(err); }
      }
    });
  }

  /* Generate a crisp lightweight JPEG thumbnail (maxEdge ~640px) without ever blocking import.
   * Uses a hidden attached-safe Image + 2D Canvas with strict timeout.
   */
  async function generateThumbnail(src, maxEdge, quality, ext) {
    const limit = maxEdge || 640;
    const q = quality || 0.78;
    const img = await loadImage(src, 1800);
    const nw = img.naturalWidth || img.width || 0;
    const nh = img.naturalHeight || img.height || 0;
    if (!nw || !nh || Math.max(nw, nh) <= limit) {
      return null; // Already small enough!
    }
    const scale = limit / Math.max(nw, nh);
    const tw = Math.max(16, Math.round(nw * scale));
    const th = Math.max(16, Math.round(nh * scale));
    const canvas = document.createElement('canvas');
    canvas.width = tw;
    canvas.height = th;
    const ctx = canvas.getContext('2d');
    if (!ctx || typeof ctx.drawImage !== 'function') return null;
    ctx.drawImage(img, 0, 0, tw, th);
    if (typeof canvas.toDataURL !== 'function') return null;
    // Preserve transparency for PNG/WebP thumbnails instead of filling alpha with black in JPEG
    const keepAlpha = ext === 'png' || ext === 'webp' || (src && /\.png(\?|$)/i.test(src));
    const out = canvas.toDataURL(keepAlpha ? 'image/png' : 'image/jpeg', q);
    if (out && out.indexOf('data:image/') === 0 && out.length > 64) {
      return out;
    }
    return null;
  }

  /* Non-blocking metadata helper: reads exact dimensions synchronously from binary header */
  async function readImageMetaAndThumb(src, buffer) {
    const headerDims = buffer ? getDimensionsFromBuffer(buffer) : null;
    return {
      width: headerDims ? headerDims.width : 800,
      height: headerDims ? headerDims.height : 600,
      thumbDataUrl: null
    };
  }

  /* Real median-cut color quantization from an image source */
  async function extractPalette(src, count) {
    const targetCount = count || 5;
    const img = await loadImage(src, 3000);
    const canvas = document.createElement('canvas');
    const size = 96;
    const ratio = (img.naturalWidth || 1) / (img.naturalHeight || 1);
    canvas.width = ratio >= 1 ? size : Math.max(8, Math.round(size * ratio));
    canvas.height = ratio >= 1 ? Math.max(8, Math.round(size / ratio)) : size;
    const ctx = canvas.getContext('2d');
    if (!ctx || typeof ctx.drawImage !== 'function' || typeof ctx.getImageData !== 'function') {
      throw new Error('This Photoshop/UXP runtime does not expose 2D canvas pixel reading.');
    }
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const pixels = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    const samples = [];
    for (let i = 0; i < pixels.length; i += 4) {
      if (pixels[i + 3] < 140) continue;
      samples.push([pixels[i], pixels[i + 1], pixels[i + 2]]);
    }
    if (!samples.length) throw new Error('No opaque pixels found.');

    function channelRange(list) {
      let minR = 255, maxR = 0, minG = 255, maxG = 0, minB = 255, maxB = 0;
      for (let i = 0; i < list.length; i++) {
        const p = list[i];
        if (p[0] < minR) minR = p[0]; if (p[0] > maxR) maxR = p[0];
        if (p[1] < minG) minG = p[1]; if (p[1] > maxG) maxG = p[1];
        if (p[2] < minB) minB = p[2]; if (p[2] > maxB) maxB = p[2];
      }
      const rR = maxR - minR, gR = maxG - minG, bR = maxB - minB;
      if (rR >= gR && rR >= bR) return { channel: 0, range: rR };
      if (gR >= rR && gR >= bR) return { channel: 1, range: gR };
      return { channel: 2, range: bR };
    }

    let buckets = [samples];
    while (buckets.length < targetCount) {
      let splitIdx = -1, maxRange = -1, splitChannel = 0;
      for (let i = 0; i < buckets.length; i++) {
        if (buckets[i].length < 8) continue;
        const info = channelRange(buckets[i]);
        if (info.range > maxRange) { maxRange = info.range; splitIdx = i; splitChannel = info.channel; }
      }
      if (splitIdx === -1 || maxRange < 6) break;
      const target = buckets.splice(splitIdx, 1)[0];
      target.sort(function (a, b) { return a[splitChannel] - b[splitChannel]; });
      const mid = Math.floor(target.length / 2);
      buckets.push(target.slice(0, mid));
      buckets.push(target.slice(mid));
    }

    const palette = buckets.map(function (b) {
      let r = 0, g = 0, bl = 0;
      for (let i = 0; i < b.length; i++) { r += b[i][0]; g += b[i][1]; bl += b[i][2]; }
      return { hex: RefUtils.rgbToHex(r / b.length, g / b.length, bl / b.length), weight: b.length };
    });
    palette.sort(function (a, b) { return b.weight - a.weight; });

    const out = [];
    for (let i = 0; i < palette.length; i++) {
      const c = RefUtils.hexToRgb(palette[i].hex);
      const dup = out.some(function (existing) {
        const e = RefUtils.hexToRgb(existing);
        return Math.abs(c.r - e.r) + Math.abs(c.g - e.g) + Math.abs(c.b - e.b) < 28;
      });
      if (!dup) out.push(palette[i].hex);
    }
    return out.slice(0, targetCount);
  }

  root.RefImageUtils = {
    arrayBufferToBase64: arrayBufferToBase64,
    base64ToUint8Array: base64ToUint8Array,
    getDimensionsFromBuffer: getDimensionsFromBuffer,
    loadImage: loadImage,
    generateThumbnail: generateThumbnail,
    readImageMetaAndThumb: readImageMetaAndThumb,
    extractPalette: extractPalette
  };
})(window);
