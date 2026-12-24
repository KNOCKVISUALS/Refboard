const fs = require('fs');
const path = require('path');
const vm = require('vm');

const ROOT = path.resolve(__dirname, '..');

function mustExist(rel) {
  const p = path.join(ROOT, rel);
  if (!fs.existsSync(p)) throw new Error('Missing file: ' + rel);
  return p;
}

// 1. Validate JSON configs
const pkg = JSON.parse(fs.readFileSync(mustExist('package.json'), 'utf8'));
const tauriConf = JSON.parse(fs.readFileSync(mustExist('src-tauri/tauri.conf.json'), 'utf8'));
const caps = JSON.parse(fs.readFileSync(mustExist('src-tauri/capabilities/default.json'), 'utf8'));
const manifest = JSON.parse(fs.readFileSync(mustExist('manifest.json'), 'utf8'));
console.log('Configs OK:', pkg.name, 'v' + pkg.version, '| Tauri:', tauriConf.productName, '| UXP Manifest v' + manifest.manifestVersion);

// 2. Validate Tauri icons
for (const ic of tauriConf.bundle.icon) {
  mustExist(path.join('src-tauri', ic));
}
console.log('Tauri icons OK (' + tauriConf.bundle.icon.length + ' files).');

// 3. Validate dist/ output & JS syntax
const distHtml = fs.readFileSync(mustExist('dist/index.html'), 'utf8');
const refs = [...distHtml.matchAll(/(?:src|href)="([^"]+)"/g)].map(m => m[1]);
for (const r of refs) mustExist(path.join('dist', r));
const jsFiles = refs.filter(r => r.endsWith('.js'));
for (const f of jsFiles) {
  new vm.Script(fs.readFileSync(path.join(ROOT, 'dist', f), 'utf8'), { filename: f });
}
console.log('dist/ OK:', refs.length, 'refs,', jsFiles.length, 'JS files syntax-checked.');

// 4. Validate host bridge JS syntax
new vm.Script(fs.readFileSync(mustExist('src/host/bridge.js'), 'utf8'), { filename: 'src/host/bridge.js' });

// 5. Cross-check RPC actions against BOTH Rust lib.rs and UXP host bridge.js
const rustCode = fs.readFileSync(mustExist('src-tauri/src/lib.rs'), 'utf8');
const rustActions = new Set([...rustCode.matchAll(/"([a-z]+:[A-Za-z]+)"\s*=>/g)].map(m => m[1]));
const uxpCode = fs.readFileSync(mustExist('src/host/bridge.js'), 'utf8');
const uxpActions = new Set([...uxpCode.matchAll(/case '([^']+)'/g)].map(m => m[1]));

const clientFiles = [
  'src/platform/bridge-client.js',
  'src/platform/uxp.js',
  'src/platform/photoshop.js',
  'src/core/storage.js',
  'src/app.js'
];
const tauriOnly = new Set(['win:setOpacity', 'win:setAlwaysOnTop', 'win:minimize', 'win:toggleMaximize', 'win:close', 'win:startDrag', 'uxp:readClipboardImage', 'uxp:pickImagePaths', 'storage:importPath']);
const uxpOnly = new Set(['ps:placeAsset', 'ps:openNewDoc', 'ps:captureDoc']);

let checked = 0;
for (const f of clientFiles) {
  const code = fs.readFileSync(path.join(ROOT, f), 'utf8');
  for (const m of code.matchAll(/RefBridge\.call\('([^']+)'/g)) {
    const act = m[1];
    checked++;
    if (!uxpOnly.has(act) && !rustActions.has(act)) {
      throw new Error('Action missing in Rust backend lib.rs: ' + act + ' (from ' + f + ')');
    }
    if (!tauriOnly.has(act) && !uxpActions.has(act)) {
      throw new Error('Action missing in UXP host bridge.js: ' + act + ' (from ' + f + ')');
    }
  }
}
console.log('RPC parity OK:', checked, 'calls verified across', rustActions.size, 'Rust handlers &', uxpActions.size, 'UXP handlers.');

// 6. Verify all DOM IDs referenced in app.js & canvas.js exist in app.html
const appHtml = fs.readFileSync(mustExist('app.html'), 'utf8');
const appIds = new Set([...appHtml.matchAll(/id="([^"]+)"/g)].map(m => m[1]));
for (const f of ['src/app.js', 'src/ui/canvas.js']) {
  const code = fs.readFileSync(path.join(ROOT, f), 'utf8');
  for (const m of code.matchAll(/getElementById\('([^']+)'\)/g)) {
    if (!appIds.has(m[1])) console.warn('WARN missing ID in app.html:', m[1], 'in', f);
  }
}

// 7. Verify capabilities allow frameless window controls
if (!caps.permissions.includes('core:window:allow-start-dragging') || !caps.permissions.includes('core:window:allow-set-always-on-top')) {
  throw new Error('Missing required window permissions in capabilities/default.json');
}

// 8. Check Cargo.toml / main.rs / build.rs exist
mustExist('src-tauri/Cargo.toml');
mustExist('src-tauri/build.rs');
mustExist('src-tauri/src/main.rs');

console.log('All Tauri v2 + UXP validation checks PASSED!');
