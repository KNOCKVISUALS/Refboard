/* Atomic persistent storage layer
 * - Inside GPU WebView2 (Photoshop UXP): routes persistent file I/O through RefBridge to
 *   localFileSystem.getDataFolder() (assets/, thumbs/, atomic JSON + .tmp + .bak recovery),
 *   and converts loaded images into lightweight Chromium blob: URLs for instant GPU textures!
 * - Inside Browser Preview: uses localStorage + IndexedDB.
 */
(function (root) {
  const LS_KEY = 'refboard_state_v1';
  const IDB_NAME = 'refboard_assets_v1';
  const IDB_STORE = 'blobs';

  let idbPromise = null;
  const urlCache = new Map();
  const fullLru = [];
  const MAX_FULL_CACHE = 2;
  const inflight = new Map();

  function revokeUrl(u) {
    if (u && u.indexOf('blob:') === 0) {
      try { URL.revokeObjectURL(u); } catch (e) {}
    }
  }

  function cacheFullUrl(assetId, url) {
    const key = 'asset:' + assetId;
    const prevIdx = fullLru.indexOf(key);
    if (prevIdx !== -1) fullLru.splice(prevIdx, 1);
    urlCache.set(key, url);
    fullLru.push(key);
    while (fullLru.length > MAX_FULL_CACHE) {
      const oldest = fullLru.shift();
      if (urlCache.has(oldest)) {
        revokeUrl(urlCache.get(oldest));
        urlCache.delete(oldest);
      }
    }
  }

  function releaseFullUrls() {
    while (fullLru.length) {
      const k = fullLru.pop();
      if (urlCache.has(k)) {
        revokeUrl(urlCache.get(k));
        urlCache.delete(k);
      }
    }
  }

  function pruneToAssetIds(keepSet) {
    Array.from(urlCache.keys()).forEach(function (k) {
      const id = k.replace(/^(asset|thumb):/, '');
      if (!keepSet.has(id)) {
        revokeUrl(urlCache.get(k));
        urlCache.delete(k);
        const li = fullLru.indexOf(k);
        if (li !== -1) fullLru.splice(li, 1);
      }
    });
  }

  function isBridge() {
    return typeof RefBridge !== 'undefined' && RefBridge.isWebView;
  }

  function dataUrlToBlobUrl(dataUrl) {
    try {
      const idx = dataUrl.indexOf(',');
      if (idx === -1) return dataUrl;
      const header = dataUrl.slice(0, idx);
      const mimeMatch = header.match(/data:([^;]+)/);
      const mime = mimeMatch ? mimeMatch[1] : 'image/jpeg';
      const bytes = RefImageUtils.base64ToUint8Array(dataUrl.slice(idx + 1));
      const blob = new Blob([bytes], { type: mime });
      return URL.createObjectURL(blob);
    } catch (e) {
      return dataUrl;
    }
  }

  function bufferToBlobUrl(buffer, mime) {
    try {
      const blob = new Blob([buffer], { type: mime || 'image/jpeg' });
      return URL.createObjectURL(blob);
    } catch (e) {
      return 'data:' + (mime || 'image/jpeg') + ';base64,' + RefImageUtils.arrayBufferToBase64(buffer);
    }
  }

  function openIDB() {
    if (idbPromise) return idbPromise;
    idbPromise = new Promise(function (resolve, reject) {
      if (typeof indexedDB === 'undefined') { reject(new Error('IndexedDB unavailable')); return; }
      const req = indexedDB.open(IDB_NAME, 1);
      req.onupgradeneeded = function () {
        if (!req.result.objectStoreNames.contains(IDB_STORE)) {
          req.result.createObjectStore(IDB_STORE);
        }
      };
      req.onsuccess = function () { resolve(req.result); };
      req.onerror = function () { reject(req.error); };
    });
    return idbPromise;
  }

  async function idbPut(key, val) {
    try {
      const db = await openIDB();
      return await new Promise(function (resolve, reject) {
        const tx = db.transaction(IDB_STORE, 'readwrite');
        tx.objectStore(IDB_STORE).put(val, key);
        tx.oncomplete = resolve;
        tx.onerror = function () { reject(tx.error); };
      });
    } catch (e) { return null; }
  }

  async function idbGet(key) {
    try {
      const db = await openIDB();
      return await new Promise(function (resolve, reject) {
        const tx = db.transaction(IDB_STORE, 'readonly');
        const req = tx.objectStore(IDB_STORE).get(key);
        req.onsuccess = function () { resolve(req.result || null); };
        req.onerror = function () { reject(req.error); };
      });
    } catch (e) { return null; }
  }

  async function idbDelete(key) {
    try {
      const db = await openIDB();
      return await new Promise(function (resolve, reject) {
        const tx = db.transaction(IDB_STORE, 'readwrite');
        tx.objectStore(IDB_STORE).delete(key);
        tx.oncomplete = resolve;
        tx.onerror = function () { reject(tx.error); };
      });
    } catch (e) { return null; }
  }

  async function loadState() {
    if (isBridge()) {
      return await RefBridge.call('storage:loadState', {}, 20000);
    }
    try {
      const raw = localStorage.getItem(LS_KEY);
      if (raw) return { data: JSON.parse(raw), recoveredFromBackup: false };
    } catch (e) {}
    return { data: null, recoveredFromBackup: false };
  }

  async function saveState(stateObj) {
    const serialized = JSON.stringify(stateObj);
    if (!serialized || serialized.length < 10) {
      throw new Error('Refusing to overwrite state with empty payload.');
    }
    if (isBridge()) {
      return await RefBridge.call('storage:saveState', { serialized: serialized }, 20000);
    }
    localStorage.setItem(LS_KEY, serialized);
    return true;
  }

  async function saveAssetBinary(assetId, ext, arrayBuffer, thumbDataUrl) {
    const fileName = assetId + '.' + ext;
    const mime = RefUtils.mimeFromExt(ext);
    const fullBlobUrl = bufferToBlobUrl(arrayBuffer, mime);
    const thumbBlobUrl = thumbDataUrl ? dataUrlToBlobUrl(thumbDataUrl) : null;

    if (isBridge()) {
      const base64 = RefImageUtils.arrayBufferToBase64(arrayBuffer);
      const saved = await RefBridge.call('storage:saveAsset', {
        assetId: assetId,
        ext: ext,
        base64: base64,
        thumbDataUrl: thumbDataUrl || null
      }, 60000);
      if (saved.thumbName) {
        // Don't pin the multi-MB full-res blob in RAM once a thumbnail exists on disk
        revokeUrl(fullBlobUrl);
        if (thumbBlobUrl) {
          urlCache.set('thumb:' + assetId, thumbBlobUrl);
          return {
            fileName: saved.fileName,
            thumbName: saved.thumbName,
            nativePath: saved.nativePath || null,
            url: thumbBlobUrl
          };
        }
        return {
          fileName: saved.fileName,
          thumbName: saved.thumbName,
          nativePath: saved.nativePath || null,
          url: null
        };
      }
      cacheFullUrl(assetId, fullBlobUrl);
      return {
        fileName: saved.fileName,
        thumbName: null,
        nativePath: saved.nativePath || null,
        url: fullBlobUrl
      };
    }

    const fullDataUrl = 'data:' + mime + ';base64,' + RefImageUtils.arrayBufferToBase64(arrayBuffer);
    await idbPut('asset:' + assetId, fullDataUrl);
    if (thumbDataUrl) {
      revokeUrl(fullBlobUrl);
      await idbPut('thumb:' + assetId, thumbDataUrl);
      urlCache.set('thumb:' + assetId, thumbBlobUrl);
    } else {
      cacheFullUrl(assetId, fullBlobUrl);
    }
    return {
      fileName: fileName,
      thumbName: thumbDataUrl ? (assetId + '.jpg') : null,
      nativePath: null,
      url: thumbBlobUrl || fullBlobUrl
    };
  }

  async function saveThumbOnly(assetId, thumbDataUrl) {
    if (!thumbDataUrl) return null;
    const thumbBlobUrl = dataUrlToBlobUrl(thumbDataUrl);
    if (isBridge()) {
      const res = await RefBridge.call('storage:saveThumb', {
        assetId: assetId,
        thumbDataUrl: thumbDataUrl
      }, 30000);
      urlCache.set('thumb:' + assetId, thumbBlobUrl);
      return { thumbName: res.thumbName, url: thumbBlobUrl };
    }
    await idbPut('thumb:' + assetId, thumbDataUrl);
    urlCache.set('thumb:' + assetId, thumbBlobUrl);
    return { thumbName: assetId + '.jpg', url: thumbBlobUrl };
  }

  async function resolveAssetUrl(asset, preferThumb) {
    if (!asset) return null;
    if (asset.remoteUrl && !asset.fileName) return asset.remoteUrl;

    const thumbKey = 'thumb:' + asset.id;
    const assetKey = 'asset:' + asset.id;
    if (preferThumb && urlCache.has(thumbKey)) return urlCache.get(thumbKey);
    if (!preferThumb && urlCache.has(assetKey)) return urlCache.get(assetKey);
    if (preferThumb && !asset.thumbName && urlCache.has(assetKey)) return urlCache.get(assetKey);

    const fetchKey = (preferThumb && asset.thumbName) ? thumbKey : assetKey;
    if (inflight.has(fetchKey)) return inflight.get(fetchKey);

    const promise = (async function () {
      if (isBridge()) {
        const res = await RefBridge.call('storage:readAssetDataUrl', {
          fileName: asset.fileName,
          thumbName: asset.thumbName,
          preferThumb: !!preferThumb
        }, 30000);
        if (res && res.dataUrl) {
          const blobUrl = dataUrlToBlobUrl(res.dataUrl);
          if (res.isThumb) urlCache.set(thumbKey, blobUrl);
          else cacheFullUrl(asset.id, blobUrl);
          return blobUrl;
        }
        return asset.remoteUrl || null;
      }

      const raw = (preferThumb && asset.thumbName ? await idbGet(thumbKey) : null) || await idbGet(assetKey);
      if (raw) {
        const blobUrl = raw.indexOf('data:') === 0 ? dataUrlToBlobUrl(raw) : raw;
        if (preferThumb && asset.thumbName) urlCache.set(thumbKey, blobUrl);
        else cacheFullUrl(asset.id, blobUrl);
        return blobUrl;
      }
      return asset.remoteUrl || null;
    })();

    inflight.set(fetchKey, promise);
    try { return await promise; }
    finally { inflight.delete(fetchKey); }
  }

  async function deleteAssetFiles(asset) {
    if (!asset) return;
    ['asset:' + asset.id, 'thumb:' + asset.id].forEach(function (k) {
      const u = urlCache.get(k);
      if (u && u.indexOf('blob:') === 0) {
        try { URL.revokeObjectURL(u); } catch (e) {}
      }
      urlCache.delete(k);
    });
    if (isBridge()) {
      await RefBridge.call('storage:deleteAsset', { fileName: asset.fileName, thumbName: asset.thumbName });
      return;
    }
    await idbDelete('asset:' + asset.id);
    await idbDelete('thumb:' + asset.id);
  }

  async function clearThumbCache(assets) {
    let cleared = 0;
    Array.from(urlCache.keys()).forEach(function (k) {
      if (k.indexOf('thumb:') === 0) {
        const u = urlCache.get(k);
        if (u && u.indexOf('blob:') === 0) { try { URL.revokeObjectURL(u); } catch (e) {} }
        urlCache.delete(k);
      }
    });
    if (isBridge()) {
      return await RefBridge.call('storage:clearThumbs', {});
    }
    if (assets) {
      for (let i = 0; i < assets.length; i++) { await idbDelete('thumb:' + assets[i].id); cleared++; }
    }
    return cleared;
  }

  async function getStorageInfo() {
    if (isBridge()) {
      const info = RefBridge.getHostInfo();
      return {
        mode: 'UXP Persistent Data Folder (via WebView2 Bridge)',
        path: (info && info.dataPath) || 'plugin-data:/'
      };
    }
    return {
      mode: 'Browser Preview (localStorage + IndexedDB)',
      path: 'Local browser storage'
    };
  }

  root.RefStorage = {
    loadState: loadState,
    saveState: saveState,
    saveAssetBinary: saveAssetBinary,
    saveThumbOnly: saveThumbOnly,
    resolveAssetUrl: resolveAssetUrl,
    releaseFullUrls: releaseFullUrls,
    pruneToAssetIds: pruneToAssetIds,
    deleteAssetFiles: deleteAssetFiles,
    clearThumbCache: clearThumbCache,
    getStorageInfo: getStorageInfo
  };
})(window);
