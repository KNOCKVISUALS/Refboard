# Refboard — Adobe Photoshop UXP Reference & Moodboard Plugin

A native, dockable, local-first **reference canvas, moodboard workspace, and asset library** built for Adobe Photoshop using **UXP Manifest v5** (Photoshop 23.3.0+ / API v2). Zero build step required — load directly in Adobe UXP Developer Tool.

## Structure

- `manifest.json` — UXP Manifest v5 declaration (`localFileSystem: "request"`, `clipboard: "readAndWrite"`, `network: { domains: "all" }`, `launchProcess: { schemes: ["https", "http"] }`).
- `index.html` — Native dockable panel entry point (`minimumSize: 280x360`, `preferredDockedSize: 460x640`, `preferredFloatingSize: 980x680`).
- `icons/` — `23x23` and `46x46` (`@2x`) dark & light Photoshop theme icons.
- `src/styles/` — Flexbox-only UXP-compatible design system (no CSS Grid, no `backdrop-filter`).
- `src/core/` — Icons, utilities, thumbnail & median-cut palette extraction, atomic local storage (`refboard-state.json` + `.tmp` + `.bak` recovery, `assets/`, `thumbs/`), normalized state + undo/redo stack.
- `src/platform/` — Verified UXP & Photoshop API v2 adapters (`localFileSystem`, `createSessionToken`, `shell.openExternal`, `core.executeAsModal`, `action.batchPlay` with `placeEvent`, `app.createDocument`, `imaging.getPixels` / `imaging.encodeImageData`, `action.addNotificationListener`).
- `src/ui/` — Shared pan/zoom canvas engine (Reference Canvas + Moodboard), Reference Library, collapsible properties Inspector, Modals, and Focus/Side-by-Side Comparison Lightbox.

## Loading in Adobe Photoshop

1. Install **Adobe UXP Developer Tool (UDT)** from Adobe Creative Cloud Desktop.
2. Open **Adobe Photoshop** (23.3.0 or newer; document capture requires 24.4+ for `photoshop.imaging`).
3. In Photoshop, enable developer mode if prompted: *Preferences → Plugins → Enable Developer Mode*, then restart Photoshop.
4. Open **Adobe UXP Developer Tool → Add Plugin** and select `manifest.json` inside this folder.
5. Click **Load** (or **Watch** for live reload).
6. In Photoshop, open **Plugins → Refboard → Refboard** and dock the panel wherever you like.

## Known UXP Limitations

- **External OS drag-and-drop**: Older UXP runtimes restrict dragging files directly from Explorer/Finder onto non-WebView panel surfaces. Native multi-file picking (`+ Add → Import Images…`) is always available and recommended inside Photoshop.
- **Image clipboard paste**: UXP's `navigator.clipboard` reliably exposes text/URLs across versions, while raw binary image clipboard reading depends on the host UXP runtime version.
- **URL image imports & CORS**: External sites that block cross-origin fetches or serve HTML instead of direct image bytes return a clear error rather than failing silently; use *Add Website Reference* for non-image pages.
- **Palette extraction**: Uses 2D Canvas `getImageData` median-cut quantization; if a specific UXP build restricts pixel reads from `HTMLImageElement` onto 2D canvas, a clear error toast is reported.
