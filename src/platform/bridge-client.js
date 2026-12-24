/* Unified RPC Bridge Client
 * Seamlessly supports:
 *   1. Tauri v2 (Rust backend via window.__TAURI__.core.invoke)
 *   2. Adobe Photoshop UXP <webview> (via window.uxpHost.postMessage)
 *   3. Standalone browser preview (no bridge)
 */
(function (root) {
  const isTauri = typeof window !== 'undefined' &&
    !!window.__TAURI__ &&
    !!window.__TAURI__.core &&
    typeof window.__TAURI__.core.invoke === 'function';

  const isUXPWebView = !isTauri &&
    typeof window !== 'undefined' &&
    !!window.uxpHost &&
    typeof window.uxpHost.postMessage === 'function';

  const isWebView = isTauri || isUXPWebView;

  let seq = 1;
  const pending = new Map();
  const eventListeners = new Map();
  let hostInfo = null;

  if (isUXPWebView) {
    window.addEventListener('message', function (ev) {
      let msg = ev && (ev.data !== undefined ? ev.data : ev.message);
      if (typeof msg === 'string') {
        try { msg = JSON.parse(msg); } catch (e) {}
      }
      if (!msg || typeof msg !== 'object') return;

      if (msg.event) {
        const list = eventListeners.get(msg.event);
        if (list) {
          list.forEach(function (fn) {
            try { fn(msg.data); } catch (e) { console.error(e); }
          });
        }
        return;
      }

      if (msg.id && pending.has(msg.id)) {
        const entry = pending.get(msg.id);
        pending.delete(msg.id);
        clearTimeout(entry.timer);
        if (msg.ok) entry.resolve(msg.result);
        else entry.reject(new Error(msg.error || 'Host bridge error'));
      }
    });
  }

  function call(action, payload, timeoutMs) {
    if (isTauri) {
      return window.__TAURI__.core.invoke('refboard_dispatch', {
        action: action,
        payload: payload || {}
      });
    }
    if (!isUXPWebView) {
      return Promise.reject(new Error('Host bridge is not available.'));
    }
    return new Promise(function (resolve, reject) {
      const id = 'rpc_' + (seq++) + '_' + Date.now().toString(36);
      const timer = setTimeout(function () {
        if (pending.has(id)) {
          pending.delete(id);
          reject(new Error('Host action timed out: ' + action));
        }
      }, timeoutMs || 60000);
      pending.set(id, { resolve: resolve, reject: reject, timer: timer });
      window.uxpHost.postMessage({ id: id, action: action, payload: payload || {} });
    });
  }

  function on(eventName, fn) {
    if (!eventListeners.has(eventName)) eventListeners.set(eventName, new Set());
    eventListeners.get(eventName).add(fn);
    return function () {
      const s = eventListeners.get(eventName);
      if (s) s.delete(fn);
    };
  }

  async function init() {
    if (!isWebView) return null;
    try {
      hostInfo = await call('host:info', {}, 15000);
      return hostInfo;
    } catch (e) {
      console.error('[Refboard Bridge] host:info failed:', e);
      return null;
    }
  }

  root.RefBridge = {
    isTauri: isTauri,
    isUXPWebView: isUXPWebView,
    isWebView: isWebView,
    call: call,
    on: on,
    init: init,
    getHostInfo: function () { return hostInfo; }
  };
})(window);
