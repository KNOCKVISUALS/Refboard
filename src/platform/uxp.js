/* Unified Platform Adapter
 * Supports:
 *   1. GPU WebView2 inside Photoshop UXP (via RefBridge RPC to src/host/bridge.js)
 *   2. Direct UXP panel fallback (if ever loaded outside WebView)
 *   3. Regular browser preview
 */
(function (root) {
  const isBridge = typeof RefBridge !== 'undefined' && RefBridge.isWebView;
  let uxpMod = null;
  let directUXP = false;

  if (!isBridge) {
    try {
      if (typeof require === 'function') {
        uxpMod = require('uxp');
        if (uxpMod && uxpMod.storage && uxpMod.storage.localFileSystem) {
          directUXP = true;
        }
      }
    } catch (e) {
      directUXP = false;
    }
  }

  function getFS() { return directUXP ? uxpMod.storage.localFileSystem : null; }
  function getFormats() { return directUXP ? uxpMod.storage.formats : null; }
  function getImageTypes() { return ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp']; }

  async function pickImages() {
    if (isBridge) {
      const items = await RefBridge.call('uxp:pickImages', {}, 120000);
      if (!items || !items.length) return [];
      return items.map(function (it) {
        if (it.error || !it.base64) return { name: it.name || 'Image', error: it.error || 'Empty file.' };
        const bytes = RefImageUtils.base64ToUint8Array(it.base64);
        return {
          name: it.name,
          ext: it.ext,
          buffer: bytes.buffer,
          size: it.size || bytes.byteLength
        };
      });
    }

    if (directUXP) {
      const fs = getFS();
      const formats = getFormats();
      const entries = await fs.getFileForOpening({ types: getImageTypes(), allowMultiple: true });
      if (!entries) return [];
      const list = Array.isArray(entries) ? entries : [entries];
      const out = [];
      for (let i = 0; i < list.length; i++) {
        const entry = list[i];
        try {
          const raw = await entry.read({ format: formats.binary });
          const buffer = raw instanceof ArrayBuffer ? raw : raw.buffer.slice(raw.byteOffset || 0, (raw.byteOffset || 0) + raw.byteLength);
          out.push({ name: entry.name || 'Reference Image', ext: RefUtils.extFromName(entry.name), buffer: buffer, size: buffer.byteLength });
        } catch (err) {
          out.push({ name: (entry && entry.name) || 'Image', error: err.message || 'Unreadable file.' });
        }
      }
      return out;
    }

    return new Promise(function (resolve) {
      const input = document.getElementById('fallback-file-input');
      if (!input) { resolve([]); return; }
      input.value = '';
      input.onchange = async function () {
        const files = Array.from(input.files || []);
        resolve(await readDOMFileList(files));
      };
      input.click();
    });
  }

  async function readDOMFileList(files) {
    const out = [];
    for (let i = 0; i < files.length; i++) {
      const f = files[i];
      if (!f.type || f.type.indexOf('image/') !== 0) {
        out.push({ name: f.name, error: 'Unsupported file type. Import PNG, JPG, WebP, GIF, or BMP.' });
        continue;
      }
      try {
        const buf = await f.arrayBuffer();
        out.push({ name: f.name || 'Reference Image', ext: RefUtils.extFromName(f.name, f.type), buffer: buf, size: buf.byteLength });
      } catch (err) {
        out.push({ name: f.name, error: 'Failed to read file.' });
      }
    }
    return out;
  }

  async function fetchImageUrl(url) {
    if (isBridge) {
      const res = await RefBridge.call('uxp:fetchUrl', { url: url }, 30000);
      const bytes = RefImageUtils.base64ToUint8Array(res.base64);
      return { name: res.name, ext: res.ext, buffer: bytes.buffer, size: res.size || bytes.byteLength };
    }
    const resp = await fetch(url);
    if (!resp.ok) throw new Error('Server returned HTTP ' + resp.status);
    const ct = resp.headers.get('content-type') || '';
    if (ct && ct.indexOf('image/') !== 0 && ct.indexOf('octet-stream') === -1) {
      throw new Error('URL did not return an image (got ' + ct + ').');
    }
    const buffer = await resp.arrayBuffer();
    const rawName = decodeURIComponent(url.split('/').pop().split('?')[0] || 'web-image');
    return { name: rawName, ext: RefUtils.extFromName(rawName, ct), buffer: buffer, size: buffer.byteLength };
  }

  async function saveTextFile(defaultName, content, ext) {
    if (isBridge) {
      return await RefBridge.call('uxp:saveTextFile', { defaultName: defaultName, content: content, ext: ext || 'json' });
    }
    if (directUXP) {
      const file = await getFS().getFileForSaving(defaultName, { types: [ext || 'json'] });
      if (!file) return false;
      await file.write(content, { format: getFormats().utf8 });
      return true;
    }
    const blob = new Blob([content], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url; a.download = defaultName; a.click();
    setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
    return true;
  }

  async function openTextFile() {
    if (isBridge) {
      return await RefBridge.call('uxp:openTextFile', {});
    }
    if (directUXP) {
      const entry = await getFS().getFileForOpening({ types: ['json'] });
      if (!entry) return null;
      return await entry.read({ format: getFormats().utf8 });
    }
    return new Promise(function (resolve) {
      const inp = document.createElement('input');
      inp.type = 'file'; inp.accept = '.json,application/json';
      inp.onchange = async function () {
        const file = inp.files && inp.files[0];
        if (!file) { resolve(null); return; }
        resolve(await file.text());
      };
      inp.click();
    });
  }

  async function openExternalUrl(url) {
    const valid = RefUtils.validateUrl(url);
    if (!valid.valid) return false;
    if (isBridge) return await RefBridge.call('uxp:openExternal', { url: valid.url });
    if (directUXP && uxpMod.shell && typeof uxpMod.shell.openExternal === 'function') {
      await uxpMod.shell.openExternal(valid.url);
      return true;
    }
    window.open(valid.url, '_blank', 'noopener,noreferrer');
    return true;
  }

  async function copyText(text) {
    if (isBridge) {
      try {
        const ok = await RefBridge.call('uxp:copyText', { text: String(text) });
        if (ok) return true;
      } catch (e) {}
    }
    try {
      if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
        await navigator.clipboard.writeText(String(text));
        return true;
      }
    } catch (e) {}
    try {
      const ta = document.createElement('textarea');
      ta.value = String(text);
      ta.style.position = 'fixed'; ta.style.opacity = '0';
      document.body.appendChild(ta); ta.select();
      const ok = document.execCommand('copy');
      document.body.removeChild(ta);
      return ok;
    } catch (e) { return false; }
  }

  async function readClipboard() {
    const result = { text: null, imageBuffer: null, imageExt: null };
    if (isBridge && RefBridge.isTauri) {
      try {
        const img = await RefBridge.call('uxp:readClipboardImage', {});
        if (img && img.base64) {
          const bytes = RefImageUtils.base64ToUint8Array(img.base64);
          result.imageBuffer = bytes.buffer;
          result.imageExt = img.ext || 'png';
          return result;
        }
      } catch (e) {}
    }
    try {
      if (navigator.clipboard && typeof navigator.clipboard.read === 'function') {
        const items = await navigator.clipboard.read();
        for (let i = 0; i < items.length; i++) {
          const item = items[i];
          const imgType = item.types.find(function (t) { return t.indexOf('image/') === 0; });
          if (imgType) {
            const blob = await item.getType(imgType);
            result.imageBuffer = await blob.arrayBuffer();
            result.imageExt = RefUtils.extFromName('', imgType);
            return result;
          }
        }
      }
    } catch (e) {}

    if (isBridge) {
      try {
        const txt = await RefBridge.call('uxp:readClipboardText', {});
        if (txt) { result.text = txt; return result; }
      } catch (e) {}
    }
    try {
      if (navigator.clipboard && typeof navigator.clipboard.readText === 'function') {
        const txt = await navigator.clipboard.readText();
        if (txt) result.text = txt;
      }
    } catch (e) {}
    return result;
  }

  function getUXPVersionInfo() {
    if (isBridge && RefBridge.isTauri) {
      const info = RefBridge.getHostInfo();
      return {
        runtime: 'Tauri v2 (Rust + WebView2)',
        version: info ? info.uxpVersion : '2.0.0',
        host: 'Desktop App'
      };
    }
    if (isBridge) {
      const info = RefBridge.getHostInfo();
      return {
        runtime: 'Adobe UXP + GPU WebView2',
        version: info ? info.uxpVersion : 'WebView2',
        host: info ? info.host : 'Photoshop'
      };
    }
    if (directUXP) {
      return {
        runtime: 'Adobe UXP (Direct)',
        version: (uxpMod.versions && uxpMod.versions.uxp) || 'Active',
        host: (uxpMod.host && uxpMod.host.name) ? (uxpMod.host.name + ' ' + uxpMod.host.version) : 'Photoshop'
      };
    }
    return { runtime: 'Browser Preview', version: 'N/A' };
  }

  root.RefUXP = {
    isUXP: directUXP,
    isBridge: isBridge,
    isHostConnected: isBridge || directUXP,
    getFS: getFS,
    getFormats: getFormats,
    pickImages: pickImages,
    readDOMFileList: readDOMFileList,
    fetchImageUrl: fetchImageUrl,
    saveTextFile: saveTextFile,
    openTextFile: openTextFile,
    openExternalUrl: openExternalUrl,
    copyText: copyText,
    readClipboard: readClipboard,
    getUXPVersionInfo: getUXPVersionInfo
  };
})(window);
