# Refboard for Windows and Mac

<img src="native/assets/icon.png" width="96" alt="Refboard mark: an R made of a tall reference, a pinned one and a peeled note">

**Your references, pinned up while you work.**

A native reference and moodboard canvas: drop images in, arrange them in one click, pin the window over your work. Written in Rust (egui + OpenGL). Boards stay on your computer.

On a Mac, use `Cmd` where the table says `Ctrl` and `Option` where it says `Alt`. Only switching boards keeps `Ctrl+Tab`.

| Feature | How |
| --- | --- |
| Auto-arrange | The top-bar button or `Ctrl+P`: sizes images into one clean block, for the selection or the whole board. Pack, grid, rows and columns are in the right-click menu |
| Crop (original file untouched) | `Shift+C`, drag the edges, `Enter` applies, `Esc` cancels, `Shift` keeps the aspect ratio at corners |
| Flip horizontal / vertical | `Shift+H` / `Shift+V` |
| Grayscale | `G` for selected images, `Shift+G` for the whole board |
| Eyedropper | `E`, click copies the HEX, `Shift`+click adds a swatch, `Esc` exits. On Windows it reads any pixel on the desktop, and `Ctrl+Shift+F9` starts it from any program |
| Always on top | `Ctrl+Shift+A` |
| Tray (Windows) | Closing the window keeps Refboard next to the clock. Click the icon to show it, right-click it to quit. `Ctrl+Q` quits from the window. Settings > General turns this off |
| Shortcuts in any program (Windows) | `Ctrl+Shift+F7` shows or hides Refboard, `Ctrl+Shift+F6` pastes the clipboard onto the current board, `Ctrl+Shift+F8` is click-through, `Ctrl+Shift+F9` is the eyedropper. They also work while Refboard is minimized or in the tray. Change them or turn them off in Settings > Keys |
| Save now | `Ctrl+S`, for when automatic saving is off |
| Click-through | `Ctrl+Shift+F8` turns it on and off, also while another app has focus |
| Portable board file | `Ctrl+E` exports a `.refb`, `Ctrl+O` or drag and drop opens one |
| Copy, cut, paste | `Ctrl+C`, `Ctrl+X`, `Ctrl+V`, also between boards. Other apps get the image, a picture of the selection, or the text |
| Save as picture | `Ctrl+Shift+E` saves the whole board as PNG or JPG |
| Fit on screen | `Alt+0` (or `F`) shows the whole board as large as the window allows; `Shift+F` does the same for the selection |
| Groups | `Ctrl+G`; a click takes the whole group, `Ctrl`+click one item of it |
| Nudge | Arrow keys, `Shift` for ten times as far |
| Text | `T`: click to type, drag for a fixed width. `Esc` or clicking away keeps the text |
| Sticky note | `N`; `Tab` adds a note beside it, colours are in the bar above |
| Focus view | Double-click an image: compare, extract its palette, copy colours |
| Themes | Settings > Appearance |

A `.refb` is an ordinary ZIP holding `board.json` and the board's images. Opening one always adds a new board.

Icons are from [Solar](https://www.figma.com/community/file/1166831539721848736) (CC BY 4.0) and [Vadivam](https://github.com/praveenjuge/vadivam) (MIT), by way of [icons-d2](https://github.com/godwin159/icons-d2). See [THIRD-PARTY-NOTICES.txt](native/THIRD-PARTY-NOTICES.txt).

## Brand notes

The full rules, including what is banned, are in [DESIGN.md](DESIGN.md).

- **Mark**: an R laid out like a board. The stem is a tall reference, the bowl a pinned one, the leg a note with its corner peeled. Leave a sixth of its width clear around it, and do not recolour, outline or tilt it.
- **Colour**: neutral mid greys, so the interface never tints the images being judged. Yellow `#F2B233`, the note in the mark, is for what is live or selected. Coral `#EA552F` belongs to the mark only. The default theme is "Refboard".
- **Type**: Segoe UI and Segoe UI Semibold in the interface, Helvetica Neue on a Mac; notes and text boxes keep the bundled font so saved boards never reflow. The wordmark is drawn, not typed.
- **Voice**: short and concrete. Say what happens ("Your boards are saved first"), use the names on the buttons, no exclamation marks.

Mark, wordmark and their colours live in `native/src/brand.rs`. After changing them, rebuild the icon and installer art from `native/` with `cargo test --release brand_assets -- --ignored`.

Boards are stored in `%APPDATA%\com.refboard.desktop` (set `REFBOARD_DATA_DIR` to use another folder), on a Mac in `~/Library/Application Support/com.refboard.desktop`.

```
cd native
cargo test
cargo build --release
```

The installer is built from `native/installer.iss` with Inno Setup 6, after the release build.
If Refboard is already installed, it offers **Update**, which replaces only the program file and keeps boards,
settings and shortcuts. Set `AppVersion` at the top of the script for each release.

### Mac

The Mac app is the same code; what differs is in `native/src/mac.rs`. On a Mac with Rust and Xcode's command line tools:

```
rustup target add aarch64-apple-darwin x86_64-apple-darwin
native/macos/bundle.sh
```

This makes `Refboard.app` for Apple silicon and Intel (macOS 11 or later), `Refboard-Mac-x.y.z.pkg` (the installer),
`Refboard-Mac-x.y.z.dmg` to drag from and
`Refboard-Mac-x.y.z.zip` for the in-app updater, all in `dist-installer`. The "Mac app" workflow on GitHub does the same and
keeps the files with the run. Build releases there, or on macOS 26: an app built with an older SDK behaves differently on new Macs.

The app is not notarized by Apple, so macOS blocks a downloaded `.pkg` or `.dmg`. To install without the block, paste this in Terminal:

```
curl -fsSL https://github.com/KNOCKVISUALS/Refboard/releases/latest/download/install-mac.sh | bash
```

With the `.pkg`: open it once, then choose **Open Anyway** in System Settings > Privacy & Security.

## Releasing an update

The app checks this repository's GitHub releases once a day (Settings > Updates). To ship version `x.y.z`:

 1. Set `version` in `native/Cargo.toml` and `AppVersion` in `native/installer.iss`, then build both.
 2. Publish a normal release, marked latest, with `Refboard-Setup-x.y.z.exe`, `Refboard-Mac-x.y.z.pkg`, `Refboard-Mac-x.y.z.dmg`, `Refboard-Mac-x.y.z.zip` and `install-mac.sh` attached.
