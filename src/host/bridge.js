/* Refboard Native UXP Host Shell Bridge
 * Runs inside the lightweight Photoshop UXP panel hosting the GPU-accelerated WebView2 (<webview>).
 * Handles ALL privileged Photoshop API v2, localFileSystem, clipboard, network, and shell operations.
 */
(function () {
  const webview = document.getElementById('refboard-webview');
  const uxp = require('uxp');
  const ps = require('photoshop');
  const fs = uxp.storage.localFileSystem;
  const formats = uxp.storage.formats;

  const STATE_FILE = 'refboard-state.json';
  const TMP_FILE = 'refboard-state.tmp.json';
  const BAK_FILE = 'refboard-state.bak.json';
  const B64_CHARS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

  let dataFolder = null;
  let assetsFolder = null;
  let thumbsFolder = null;

  function toBase64(buffer) {
    const bytes = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer);
    const len = bytes.length;
    const out = [];
    for (let i = 0; i < len; i += 3) {
      const a = bytes[i];
      const b = i + 1 < len ? bytes[i + 1] : 0;
      const c = i + 2 < len ? bytes[i + 2] : 0;
      const t = (a << 16) | (b << 8) | c;
      out.push(
        B64_CHARS[(t >> 18) & 63] +
        B64_CHARS[(t >> 12) & 63] +
        (i + 1 < len ? B64_CHARS[(t >> 6) & 63] : '=') +
        (i + 2 < len ? B64_CHARS[t & 63] : '=')
      );
    }
    return out.join('');
  }

  function fromBase64(base64) {
    const clean = (base64.indexOf(',') !== -1 ? base64.split(',')[1] : base64).replace(/\s+/g, '');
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
      const t = (lookup[clean.charCodeAt(i)] << 18) |
                (lookup[clean.charCodeAt(i + 1)] << 12) |
                (lookup[clean.charCodeAt(i + 2)] << 6) |
                lookup[clean.charCodeAt(i + 3)];
      if (p < outLen) out[p++] = (t >> 16) & 255;
      if (p < outLen) out[p++] = (t >> 8) & 255;
      if (p < outLen) out[p++] = t & 255;
    }
    return out;
  }

  function mimeFromExt(name) {
    const ext = (name && name.indexOf('.') !== -1) ? name.split('.').pop().toLowerCase() : 'jpg';
    const map = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', gif: 'image/gif', bmp: 'image/bmp', svg: 'image/svg+xml' };
    return map[ext] || 'image/jpeg';
  }

  function extFromName(name, mime) {
    if (name && name.indexOf('.') !== -1) {
      const e = name.split('.').pop().toLowerCase().replace(/[^a-z0-9]/g, '');
      if (e && e.length <= 5) return e === 'jpeg' ? 'jpg' : e;
    }
    if (mime) {
      if (mime.indexOf('png') !== -1) return 'png';
      if (mime.indexOf('webp') !== -1) return 'webp';
      if (mime.indexOf('gif') !== -1) return 'gif';
      if (mime.indexOf('bmp') !== -1) return 'bmp';
    }
    return 'jpg';
  }

  async function ensureFolders() {
    if (dataFolder && assetsFolder && thumbsFolder) return;
    dataFolder = await fs.getDataFolder();
    assetsFolder = await getOrCreate(dataFolder, 'assets');
    thumbsFolder = await getOrCreate(dataFolder, 'thumbs');
  }

  async function getOrCreate(parent, name) {
    try { return await parent.getEntry(name); }
    catch (e) { return await parent.createFolder(name); }
  }

  function getDocInfo() {
    try {
      const doc = ps.app.activeDocument;
      if (!doc) return null;
      return {
        id: doc.id,
        name: doc.name,
        width: Math.round(doc.width),
        height: Math.round(doc.height),
        resolution: Math.round(doc.resolution || 72),
        mode: doc.mode ? String(doc.mode).replace(/^DocumentMode\./i, '') : 'RGB',
        layerCount: doc.layers ? doc.layers.length : 0
      };
    } catch (e) {
      return null;
    }
  }

  function sendToWebview(msg) {
    try {
      webview.postMessage(msg);
    } catch (e) {
      console.error('[Refboard Host] postMessage error:', e);
    }
  }

  // Push active Photoshop document changes to WebView2
  try {
    if (ps.action && ps.action.addNotificationListener) {
      ps.action.addNotificationListener(['select', 'open', 'close', 'make', 'imageSize'], function () {
        sendToWebview({ event: 'ps:docChanged', data: getDocInfo() });
      });
    }
  } catch (e) {}

  async function handleAction(action, payload) {
    await ensureFolders();

    switch (action) {
      case 'host:info': {
        return {
          uxpVersion: (uxp.versions && uxp.versions.uxp) || 'Active',
          host: (uxp.host && uxp.host.name) ? (uxp.host.name + ' ' + uxp.host.version) : 'Photoshop',
          dataPath: dataFolder.nativePath || 'plugin-data:/',
          doc: getDocInfo()
        };
      }

      case 'storage:loadState': {
        const candidates = [STATE_FILE, BAK_FILE];
        for (let i = 0; i < candidates.length; i++) {
          try {
            const entry = await dataFolder.getEntry(candidates[i]);
            const text = await entry.read({ format: formats.utf8 });
            if (text && text.trim()) {
              const parsed = JSON.parse(text);
              if (parsed && parsed.version) {
                return { data: parsed, recoveredFromBackup: i === 1 };
              }
            }
          } catch (e) {}
        }
        return { data: null, recoveredFromBackup: false };
      }

      case 'storage:saveState': {
        const serialized = payload.serialized;
        if (!serialized || serialized.length < 10) {
          throw new Error('Refusing to overwrite state with empty payload.');
        }
        const tmp = await dataFolder.createFile(TMP_FILE, { overwrite: true });
        await tmp.write(serialized, { format: formats.utf8 });
        const check = await tmp.read({ format: formats.utf8 });
        if (!check || check.length !== serialized.length) {
          throw new Error('State verification failed after temp write.');
        }
        try {
          const existing = await dataFolder.getEntry(STATE_FILE);
          const prev = await existing.read({ format: formats.utf8 });
          if (prev && prev.trim()) {
            const bak = await dataFolder.createFile(BAK_FILE, { overwrite: true });
            await bak.write(prev, { format: formats.utf8 });
          }
        } catch (e) {}
        const main = await dataFolder.createFile(STATE_FILE, { overwrite: true });
        await main.write(serialized, { format: formats.utf8 });
        return true;
      }

      case 'storage:saveAsset': {
        const fileName = payload.assetId + '.' + payload.ext;
        const rawBytes = fromBase64(payload.base64);
        const file = await assetsFolder.createFile(fileName, { overwrite: true });
        await file.write(rawBytes, { format: formats.binary });

        let thumbName = null;
        if (payload.thumbDataUrl) {
          try {
            thumbName = payload.assetId + '.jpg';
            const tBytes = fromBase64(payload.thumbDataUrl);
            const tFile = await thumbsFolder.createFile(thumbName, { overwrite: true });
            await tFile.write(tBytes, { format: formats.binary });
          } catch (e) {
            thumbName = null;
          }
        }
        return { fileName: fileName, thumbName: thumbName, nativePath: file.nativePath || null };
      }

      case 'storage:saveThumb': {
        const isPngThumb = payload.thumbDataUrl && payload.thumbDataUrl.indexOf('data:image/png') === 0;
        const thumbName = payload.assetId + (isPngThumb ? '.png' : '.jpg');
        const tBytes = fromBase64(payload.thumbDataUrl);
        const tFile = await thumbsFolder.createFile(thumbName, { overwrite: true });
        await tFile.write(tBytes, { format: formats.binary });
        return { thumbName: thumbName };
      }

      case 'storage:readAssetDataUrl': {
        if (payload.preferThumb && payload.thumbName) {
          try {
            const te = await thumbsFolder.getEntry(payload.thumbName);
            const tb = await te.read({ format: formats.binary });
            return { dataUrl: 'data:' + mimeFromExt(payload.thumbName) + ';base64,' + toBase64(tb), isThumb: true };
          } catch (e) {}
        }
        if (payload.fileName) {
          const entry = await assetsFolder.getEntry(payload.fileName);
          const buf = await entry.read({ format: formats.binary });
          return { dataUrl: 'data:' + mimeFromExt(payload.fileName) + ';base64,' + toBase64(buf), isThumb: false };
        }
        return null;
      }

      case 'storage:deleteAsset': {
        if (payload.fileName) {
          try { const e = await assetsFolder.getEntry(payload.fileName); await e.delete(); } catch (e) {}
        }
        if (payload.thumbName) {
          try { const t = await thumbsFolder.getEntry(payload.thumbName); await t.delete(); } catch (e) {}
        }
        return true;
      }

      case 'storage:clearThumbs': {
        let cleared = 0;
        try {
          const entries = await thumbsFolder.getEntries();
          for (let i = 0; i < entries.length; i++) { await entries[i].delete(); cleared++; }
        } catch (e) {}
        return cleared;
      }

      case 'uxp:pickImages': {
        const entries = await fs.getFileForOpening({
          types: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp'],
          allowMultiple: true
        });
        if (!entries) return [];
        const list = Array.isArray(entries) ? entries : [entries];
        const out = [];
        for (let i = 0; i < list.length; i++) {
          const entry = list[i];
          try {
            const raw = await entry.read({ format: formats.binary });
            const bytes = raw instanceof Uint8Array ? raw : new Uint8Array(raw);
            if (!bytes.byteLength) throw new Error('File is empty.');
            out.push({
              name: entry.name || 'Reference Image',
              ext: extFromName(entry.name),
              base64: toBase64(bytes),
              size: bytes.byteLength
            });
          } catch (err) {
            out.push({ name: (entry && entry.name) || 'Image', error: err.message || 'Unreadable file.' });
          }
        }
        return out;
      }

      case 'uxp:fetchUrl': {
        const resp = await fetch(payload.url);
        if (!resp.ok) throw new Error('Server returned HTTP ' + resp.status);
        const ct = resp.headers.get('content-type') || '';
        if (ct && ct.indexOf('image/') !== 0 && ct.indexOf('octet-stream') === -1) {
          throw new Error('URL did not return an image (got ' + ct + ').');
        }
        const buf = await resp.arrayBuffer();
        const bytes = new Uint8Array(buf);
        const rawName = decodeURIComponent(payload.url.split('/').pop().split('?')[0] || 'web-image');
        return {
          name: rawName,
          ext: extFromName(rawName, ct),
          base64: toBase64(bytes),
          size: bytes.byteLength
        };
      }

      case 'uxp:saveTextFile': {
        const file = await fs.getFileForSaving(payload.defaultName || 'refboard-backup.json', {
          types: [payload.ext || 'json']
        });
        if (!file) return false;
        await file.write(payload.content, { format: formats.utf8 });
        return true;
      }

      case 'uxp:openTextFile': {
        const entry = await fs.getFileForOpening({ types: ['json'] });
        if (!entry) return null;
        return await entry.read({ format: formats.utf8 });
      }

      case 'uxp:openExternal': {
        if (uxp.shell && typeof uxp.shell.openExternal === 'function') {
          await uxp.shell.openExternal(payload.url);
          return true;
        }
        return false;
      }

      case 'uxp:copyText': {
        if (navigator.clipboard) {
          if (typeof navigator.clipboard.writeText === 'function') {
            await navigator.clipboard.writeText(String(payload.text));
            return true;
          }
          if (typeof navigator.clipboard.setContent === 'function') {
            await navigator.clipboard.setContent({ 'text/plain': String(payload.text) });
            return true;
          }
        }
        return false;
      }

      case 'uxp:readClipboardText': {
        if (navigator.clipboard) {
          if (typeof navigator.clipboard.getContent === 'function') {
            const c = await navigator.clipboard.getContent();
            if (c && c['text/plain']) return String(c['text/plain']);
          }
          if (typeof navigator.clipboard.readText === 'function') {
            return await navigator.clipboard.readText();
          }
        }
        return '';
      }

      case 'ps:getDocInfo':
        return getDocInfo();

      case 'ps:placeAsset': {
        const doc = ps.app.activeDocument;
        if (!doc) throw new Error('Open a Photoshop document first before placing a reference.');
        const entry = await assetsFolder.getEntry(payload.fileName);
        const token = fs.createSessionToken(entry);
        await ps.core.executeAsModal(async function () {
          await ps.action.batchPlay([{
            _obj: 'placeEvent',
            null: { _path: token, _kind: 'local' },
            freeTransformCenterState: { _enum: 'quadCenterState', _value: 'QCSAverage' }
          }], {});
        }, { commandName: 'Refboard: Place Reference' });
        return true;
      }

      case 'ps:openNewDoc': {
        const entry = await assetsFolder.getEntry(payload.fileName);
        const token = fs.createSessionToken(entry);
        const w = Math.max(64, Math.min(10000, Math.round(payload.width || 1200)));
        const h = Math.max(64, Math.min(10000, Math.round(payload.height || 900)));
        await ps.core.executeAsModal(async function () {
          await ps.app.createDocument({
            name: (payload.name || 'Refboard Reference').replace(/\.[^.]+$/, ''),
            width: w,
            height: h,
            resolution: 72,
            mode: 'RGBColorMode',
            fill: 'white'
          });
          await ps.action.batchPlay([{
            _obj: 'placeEvent',
            null: { _path: token, _kind: 'local' },
            freeTransformCenterState: { _enum: 'quadCenterState', _value: 'QCSAverage' }
          }], {});
        }, { commandName: 'Refboard: Open Reference in New Document' });
        return true;
      }

      case 'ps:captureDoc': {
        if (!ps.imaging || typeof ps.imaging.getPixels !== 'function') {
          throw new Error('This Photoshop version does not expose the UXP Imaging API (requires PS 24.4+).');
        }
        const doc = ps.app.activeDocument;
        if (!doc) throw new Error('No active Photoshop document to capture.');
        const targetMax = payload.maxEdge || 1600;
        const scale = Math.min(1, targetMax / Math.max(doc.width || 1, doc.height || 1));
        const tw = Math.max(16, Math.round((doc.width || 1) * scale));
        const th = Math.max(16, Math.round((doc.height || 1) * scale));
        let encoded = null;
        await ps.core.executeAsModal(async function () {
          const result = await ps.imaging.getPixels({
            documentID: doc.id,
            applyAlpha: true,
            colorSpace: 'RGB',
            targetSize: { width: tw, height: th }
          });
          try {
            encoded = await ps.imaging.encodeImageData({
              imageData: result.imageData,
              base64: true
            });
          } finally {
            if (result && result.imageData && typeof result.imageData.dispose === 'function') {
              result.imageData.dispose();
            }
          }
        }, { commandName: 'Refboard: Capture Active Document' });
        if (!encoded) throw new Error('Failed to encode captured document pixels.');
        return {
          name: (doc.name || 'Document').replace(/\.[^.]+$/, '') + ' Capture.jpg',
          ext: 'jpg',
          base64: encoded,
          width: tw,
          height: th
        };
      }

      default:
        throw new Error('Unknown host bridge action: ' + action);
    }
  }

  webview.addEventListener('message', async function (event) {
    // Adobe UXP HTMLWebViewElement delivers payloads on event.message (not event.data)
    let msg = event && (event.message !== undefined ? event.message : event.data);
    if (typeof msg === 'string') {
      try { msg = JSON.parse(msg); } catch (e) {}
    }
    if (!msg || !msg.id || !msg.action) {
      console.warn('[Refboard Host] ignored webview message:', event && Object.keys(event));
      return;
    }
    try {
      const result = await handleAction(msg.action, msg.payload || {});
      sendToWebview({ id: msg.id, ok: true, result: result });
    } catch (err) {
      const message = (err && err.number === 9)
        ? 'Photoshop is busy with another modal operation. Finish it and try again.'
        : (err && err.message ? err.message : String(err));
      sendToWebview({ id: msg.id, ok: false, error: message });
    }
  });
})();
