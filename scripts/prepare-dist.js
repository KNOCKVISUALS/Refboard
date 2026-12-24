/* Copies the shared WebView2 frontend into dist/ with app.html -> dist/index.html
 * Leaves the Photoshop UXP plugin files (root index.html, manifest.json, src/host/) untouched.
 */
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const DIST = path.join(ROOT, 'dist');

function rmSafe(p) {
  if (fs.existsSync(p)) fs.rmSync(p, { recursive: true, force: true });
}

function copyDir(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, entry.name);
    const d = path.join(dst, entry.name);
    if (entry.isDirectory()) copyDir(s, d);
    else fs.copyFileSync(s, d);
  }
}

rmSafe(DIST);
fs.mkdirSync(DIST, { recursive: true });

// Copy app.html as dist/index.html for Tauri v2
fs.copyFileSync(path.join(ROOT, 'app.html'), path.join(DIST, 'index.html'));

// Copy frontend source folders (exclude src/host which is UXP-only)
for (const sub of ['core', 'platform', 'styles', 'ui']) {
  copyDir(path.join(ROOT, 'src', sub), path.join(DIST, 'src', sub));
}
fs.copyFileSync(path.join(ROOT, 'src', 'app.js'), path.join(DIST, 'src', 'app.js'));

console.log('[prepare-dist] Built clean dist/ for Tauri v2.');
