# Refboard 3.9.0 source map

Refboard: a reference and moodboard canvas for Windows and Mac, in Rust (egui + OpenGL).
All code is one crate in `native/`.

## Run and check

From `native/`: `cargo run`, `cargo test`, `cargo build --release`.

- Windows installer: `native/installer.iss` (Inno Setup 6), after the release build.
- Mac app: `native/macos/bundle.sh` on a Mac, or the "Mac app" GitHub workflow.
- Both and the release: push a `v*` tag ("Build and release" workflow).
- Release steps: see `docs/building.md`.

## Root

| Path | What it is |
| --- | --- |
| `README.md` | Project page on GitHub: the story of a fox drawn from an old print, features, install |
| `DESIGN.md` | Design rules; read before changing how anything looks, moves or reads |
| `docs/building.md` | Build, installers, data folders, release steps |
| `docs/release-notes.md` | Text of the next release on GitHub |
| `docs/shortcuts.md` | All shortcuts; update with `native/src/app/commands.rs` |
| `docs/credits.md` | Sources of the page pictures and icons |
| `docs/*.webp`, `docs/*.svg` | Pictures, logo and buttons in `README.md`; `*-still.webp` replaces an animation for reduced motion |
| `docs/social-preview.png` | Link preview, uploaded by hand in the repository settings |
| `.github/workflows/release.yml` | Tests and builds both apps; a `v*` tag also publishes the release |
| `.github/workflows/mac.yml` | Tests, builds and drives the app on macOS; started by `release.yml` |
| `dist-installer/`, `test-build/` | Build outputs, not in git |

## `native/`

| Path | What it is |
| --- | --- |
| `Cargo.toml` | Dependencies and version (`installer.iss` has its own `AppVersion`) |
| `build.rs` | Windows exe icon and version info |
| `installer.iss` | Windows installer and update |
| `macos/bundle.sh`, `macos/Info.plist` | Mac `.app`, `.pkg`, `.dmg` and `.zip` |
| `macos/install.sh` | One-line Mac install without the Gatekeeper block (attached to releases as `install-mac.sh`) |
| `macos/check.swift` | Uses the finished Mac app and takes screenshots |
| `assets/` | Icons, installer artwork, the two ONNX models and class names |
| `tools/build-windows.ps1` | Windows release build with local source paths removed |
| `tools/prepare_isnet.py` | Prepares the background removal model |
| `THIRD-PARTY-NOTICES.txt` | Licences |

## `native/src/`

Entry: `main.rs` starts the window; `app.rs` holds the app, its frame loop and the `app/` modules.

### Data and files

| File | What it is |
| --- | --- |
| `model.rs` | Boards, items, settings |
| `storage.rs` | Data folder, loading and saving |
| `refb.rs` | `.refb` board file (ZIP) |
| `picture.rs` | Draws a board or image to a picture without the GPU |
| `updater.rs` | Finds, verifies and installs GitHub releases (no UI) |

### Pure logic

| File | What it is |
| --- | --- |
| `arrange.rs` | Packing algorithms |
| `crop.rs` | Crop and flip geometry |
| `pins.rs` | Pinterest: larger sizes of a picture, the picture of a pin |
| `palette.rs` | Palette extraction from images |
| `tiers.rs` | Which texture resolution to use |
| `vision.rs` | Local classification, subject masks, fine edge refinement and the background removal helper |
| `vector.rs` | Icon path data to polylines |

### Look and platform

| File | What it is |
| --- | --- |
| `theme.rs` | Colour themes, read through `th()`; strengths for lines and fills |
| `fonts.rs` | Interface and board fonts |
| `icons.rs` | Interface icons |
| `brand.rs` | Mark, wordmark, their colours, icon and installer art |
| `gl_gray.rs` | GPU grayscale |
| `mem.rs` | Image shrinking and memory release |
| `win32.rs`, `mac.rs` | Window integration per platform |
| `drops.rs` | Windows drop target: files, and pictures dragged from a browser |
| `tray.rs` | Windows tray icon, system-wide hotkeys, one running copy per library, saving at shutdown |
| `design_rules.rs` | Test for the checkable parts of `DESIGN.md` |

## `native/src/app/`

| File | What it is |
| --- | --- |
| `canvas.rs` | Painting items and pointer input |
| `commands.rs` | Every action, its keys and place; command palette and shortcuts sheet |
| `shell.rs` | Top bar, tool rail, context bar, bottom HUDs |
| `inspector.rs` | Right-hand panel |
| `overlays.rs` | Popups, dialogs, focus view, toasts |
| `widgets.rs` | Shared widgets, menus, motion; text roles (`ty`), radius, spacing and shadow values |
| `picker.rs` | Colour picker |
| `appearance.rs` | Themes in Settings, window shape |
| `about.rs` | About section |
| `flow.rs` | Welcome, starting layouts, empty boards, drop feedback, toast undo |
| `launch.rs` | Start-up animation |
| `boards.rs` | Board overview; create, copy, delete |
| `arranging.rs` | Auto-arrange and its buttons |
| `global_keys.rs` | Shortcuts that work in any program and their Settings section |
| `ink.rs` | Whiteboard tools, size controls, stroke rendering and eraser hit detection |
| `groups.rs` | Groups and arrow-key nudge |
| `clip.rs` | Copy, cut, paste, duplicate |
| `../screen_pick.rs` | Desktop eyedropper: frozen screen, loupe, click (Windows) |
| `extras.rs` | Crop, flip, value check, eyedropper, click-through, `.refb` |
| `text.rs` | Text and sticky notes |
| `lined.rs` | Lined paper note style |
| `peel.rs` | Note peel effect |
| `rounding.rs` | Rounded corners |
| `motion.rs` | Canvas animation and the Motion setting |
| `shot.rs` | Save a board as a picture |
| `streaming.rs` | Loads visible textures, frees the rest |
| `updates.rs` | Update check and its Settings section |
| `tests.rs`, `share_tests.rs` | Drive the app with synthetic input, no window |
