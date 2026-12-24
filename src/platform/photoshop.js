/* Verified Adobe Photoshop UXP API v2 Adapter
 * Routes cleanly through RefBridge when running inside GPU WebView2,
 * or calls require('photoshop') directly if loaded in a native UXP panel.
 */
(function (root) {
  const isUXPBridge = typeof RefBridge !== 'undefined' && RefBridge.isUXPWebView;
  let ps = null;
  let directPS = false;
  let cachedDocInfo = null;
  let docChangeHandler = null;

  if (!isUXPBridge) {
    try {
      if (typeof require === 'function') {
        ps = require('photoshop');
        if (ps && ps.app && ps.core) directPS = true;
      }
    } catch (e) {
      directPS = false;
    }
  } else {
    RefBridge.on('ps:docChanged', function (info) {
      cachedDocInfo = info || null;
      if (docChangeHandler) docChangeHandler(cachedDocInfo);
    });
  }

  function isAvailable() {
    return isUXPBridge || directPS;
  }

  function getActiveDocumentInfo() {
    if (isUXPBridge) return cachedDocInfo;
    if (!directPS) return null;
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

  async function refreshDocInfo() {
    if (isUXPBridge) {
      try {
        cachedDocInfo = await RefBridge.call('ps:getDocInfo', {});
      } catch (e) {
        cachedDocInfo = null;
      }
      if (docChangeHandler) docChangeHandler(cachedDocInfo);
      return cachedDocInfo;
    }
    const info = getActiveDocumentInfo();
    if (docChangeHandler) docChangeHandler(info);
    return info;
  }

  function onDocumentChange(callback) {
    docChangeHandler = callback;
    if (isUXPBridge) {
      refreshDocInfo();
      return;
    }
    if (!directPS || !ps.action || !ps.action.addNotificationListener) return;
    try {
      ps.action.addNotificationListener(['select', 'open', 'close', 'make', 'imageSize'], function () {
        if (docChangeHandler) docChangeHandler(getActiveDocumentInfo());
      });
    } catch (e) {}
  }

  async function placeAssetInActiveDoc(asset) {
    if (isUXPBridge) {
      if (!asset || !asset.fileName) throw new Error('Source image file is missing.');
      return await RefBridge.call('ps:placeAsset', { fileName: asset.fileName });
    }
    if (!directPS) throw new Error('Photoshop API is only available inside Adobe Photoshop.');
    const doc = ps.app.activeDocument;
    if (!doc) throw new Error('Open a Photoshop document first before placing a reference.');
    const entry = await RefStorage.getAssetFileEntry(asset);
    if (!entry) throw new Error('Source image file is missing from plugin storage.');
    const token = RefUXP.getFS().createSessionToken(entry);
    await ps.core.executeAsModal(async function () {
      await ps.action.batchPlay([{
        _obj: 'placeEvent',
        null: { _path: token, _kind: 'local' },
        freeTransformCenterState: { _enum: 'quadCenterState', _value: 'QCSAverage' }
      }], {});
    }, { commandName: 'Refboard: Place Reference' });
    return true;
  }

  async function openAssetInNewDoc(asset) {
    if (isUXPBridge) {
      if (!asset || !asset.fileName) throw new Error('Source image file is missing.');
      return await RefBridge.call('ps:openNewDoc', {
        fileName: asset.fileName,
        name: asset.name,
        width: asset.width,
        height: asset.height
      });
    }
    if (!directPS) throw new Error('Photoshop API is only available inside Adobe Photoshop.');
    const entry = await RefStorage.getAssetFileEntry(asset);
    if (!entry) throw new Error('Source image file is missing from plugin storage.');
    const token = RefUXP.getFS().createSessionToken(entry);
    await ps.core.executeAsModal(async function () {
      await ps.app.createDocument({
        name: (asset.name || 'Refboard Reference').replace(/\.[^.]+$/, ''),
        width: Math.max(64, Math.min(10000, Math.round(asset.width || 1200))),
        height: Math.max(64, Math.min(10000, Math.round(asset.height || 900))),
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

  async function captureActiveDocument(maxEdge) {
    if (isUXPBridge) {
      const cap = await RefBridge.call('ps:captureDoc', { maxEdge: maxEdge || 1600 }, 30000);
      const bytes = RefImageUtils.base64ToUint8Array(cap.base64);
      return {
        name: cap.name,
        ext: cap.ext || 'jpg',
        buffer: bytes.buffer,
        size: bytes.byteLength,
        width: cap.width,
        height: cap.height
      };
    }
    if (!directPS) throw new Error('Photoshop API is only available inside Adobe Photoshop.');
    const doc = ps.app.activeDocument;
    if (!doc) throw new Error('No active Photoshop document to capture.');
    const targetMax = maxEdge || 1600;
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
        encoded = await ps.imaging.encodeImageData({ imageData: result.imageData, base64: true });
      } finally {
        if (result && result.imageData && typeof result.imageData.dispose === 'function') {
          result.imageData.dispose();
        }
      }
    }, { commandName: 'Refboard: Capture Active Document' });
    const bytes = RefImageUtils.base64ToUint8Array(encoded);
    return {
      name: (doc.name || 'Document').replace(/\.[^.]+$/, '') + ' Capture.jpg',
      ext: 'jpg',
      buffer: bytes.buffer,
      size: bytes.byteLength,
      width: tw,
      height: th
    };
  }

  async function generateThumbnailsBatch() {
    // Inside GPU WebView2, HTML5 2D <canvas> generates thumbnails instantaneously without opening PS docs!
    return [];
  }

  root.RefPS = {
    isAvailable: isAvailable,
    getActiveDocumentInfo: getActiveDocumentInfo,
    refreshDocInfo: refreshDocInfo,
    onDocumentChange: onDocumentChange,
    placeAssetInActiveDoc: placeAssetInActiveDoc,
    openAssetInNewDoc: openAssetInNewDoc,
    captureActiveDocument: captureActiveDocument,
    generateThumbnailsBatch: generateThumbnailsBatch
  };
})(window);
