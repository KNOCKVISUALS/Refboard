# Building Refboard 3.9.0

Refboard is one Rust crate in `native/`, drawn with egui and OpenGL. [MAP.md](../MAP.md) says what each file is for, and [DESIGN.md](../DESIGN.md) holds the rules for how it looks and reads.

```
cd native
cargo run
cargo test
cargo build --release
```

## Where boards are stored

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\com.refboard.desktop` |
| Mac | `~/Library/Application Support/com.refboard.desktop` |

Set `REFBOARD_DATA_DIR` to use another folder.

An exported `.refb` is an ordinary ZIP that holds `board.json` and the board's images. Opening one always adds a new board.

## Windows installer

From the `native` directory, run `./tools/build-windows.ps1` in PowerShell to build a release without local source paths in diagnostics.

Build `native/installer.iss` with Inno Setup 6, after the release build. If Refboard is already installed, the installer offers **Update**, which replaces only the program file and keeps boards, settings and shortcuts.

## Mac app

The Mac app is the same code. What differs is in `native/src/mac.rs`. On a Mac with Rust and Xcode's command line tools:

```
rustup target add aarch64-apple-darwin x86_64-apple-darwin
native/macos/bundle.sh
```

This makes four things in `dist-installer`, for Apple silicon and Intel (macOS 11 or later):

- `Refboard.app`
- `Refboard-Mac-x.y.z.pkg`, the installer
- `Refboard-Mac-x.y.z.dmg`, to drag from
- `Refboard-Mac-x.y.z.zip`, for the updater in the app

The "Mac app" workflow on GitHub does the same, then installs and uses the app on two Macs. Build releases there, or on macOS 26: an app built with an older SDK behaves differently on new Macs.

## Releasing an update

The app checks this repository's GitHub releases once a day (Settings > Updates). To ship version `x.y.z`:

1. Set `version` in `native/Cargo.toml` and `AppVersion` in `native/installer.iss`, and run `cargo check` to update `Cargo.lock`.
2. Write what is new in `docs/release-notes.md`.
3. Update the three Windows download links and the Install version in `README.md`. Check the version in each documentation page.
4. Commit the release changes. Push the commit and its matching tag. The tag for this release is `v3.9.0`.

The tag starts the "Build and release" workflow. It tests and builds the Windows installer and the Mac files, installs both, and then publishes the release with `Refboard-Setup-x.y.z.exe`, `Refboard-Mac-x.y.z.pkg`, `Refboard-Mac-x.y.z.dmg`, `Refboard-Mac-x.y.z.zip` and `install-mac.sh`. If one step fails, nothing is published. If GitHub had no free Mac ("The job was not acquired by Runner"), choose "Re-run failed jobs" on the page of the run. Pull requests run the same steps without the release.


## Background removal model

The build embeds `native/assets/isnet.onnx`. The app runs locally and needs no model download. To reproduce the model from the original file listed in `native/THIRD-PARTY-NOTICES.txt`, use Python with ONNX 1.24.0 and NumPy 2.6.0. From `native`, run `python tools/prepare_isnet.py path/to/isnet-general-use.onnx target/rebuilt.onnx`. Compare the result with the bundled file before replacing it.

The helper accepts an encoded image on standard input with the `--refboard-matte` argument and writes a transparent PNG to standard output. A nonzero exit indicates failure. It runs before single-instance registration and does not open or modify a board.
