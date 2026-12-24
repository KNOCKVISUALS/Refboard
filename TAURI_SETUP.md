# Running Refboard as a Standalone Tauri v2 (Rust) Desktop App

Refboard is now configured as a **frameless, GPU-accelerated Tauri v2 desktop app** (`src-tauri/`) reusing the exact same fast WebView2 canvas (`app.html` → `dist/`), while keeping the original Photoshop UXP plugin files intact in the repo root.

## What You Get in the Tauri v2 App
- **True frameless window** (zero Photoshop tab bar) with drag-anywhere topbar (`data-tauri-drag-region`) and double-click maximize/restore.
- **True OS-level window opacity** (`15%–100%`) via native Win32 `SetLayeredWindowAttributes` — see Photoshop, Figma, or Blender *through* Refboard at full refresh rate.
- **Native Always-on-Top Pin** (`Ctrl+Shift+A` or top-right pin button).
- **Native Rust backend** (`src-tauri/src/lib.rs`):
  - Background-threaded atomic JSON persistence (`%APPDATA%\com.refboard.desktop\refboard-state.json` + `.tmp` + `.bak` recovery).
  - Fast native parallel-safe `560px` thumbnail generation via Rust `image` crate (preserves PNG/WebP transparency).
  - Native multi-file open/save pickers (`rfd`), URL image fetching (`ureq`, zero CORS limits), clipboard text + screenshot image paste (`arboard`), and external link opening (`open`).
- **Locked to monitor refresh rate** (60 Hz on low-end laptops, 240 Hz on 240 Hz displays) with ~0% idle CPU/GPU.

## One-Time Prerequisites (Windows)

`Node.js` and `Edge WebView2` are already installed on your machine. You only need **Rust** and **MSVC C++ Build Tools**:

```powershell
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

After both finish, **close and reopen your terminal**, then verify:

```powershell
rustc --version
cargo --version
```

## Install CLI & Run Refboard

```powershell
npm install
npm run dev
```

## Build Optimized Release Installer (`.exe` / `.msi`)

```powershell
npm run build
```

The release binary uses `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`, and `panic = "abort"` for the smallest, fastest startup possible (~5–10 MB installer).

Outputs appear in:
- `src-tauri/target/release/bundle/nsis/` (`.exe` setup installer)
- `src-tauri/target/release/bundle/msi/` (`.msi` installer)
