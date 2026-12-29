# Building Refboard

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

The "Mac app" workflow on GitHub does the same and keeps the files with the run. Build releases there, or on macOS 26: an app built with an older SDK behaves differently on new Macs.

## Releasing an update

The app checks this repository's GitHub releases once a day (Settings > Updates). To ship version `x.y.z`:

1. Set `version` in `native/Cargo.toml` and `AppVersion` in `native/installer.iss`, then build both.
2. Publish a normal release, marked latest, with these files attached: `Refboard-Setup-x.y.z.exe`, `Refboard-Mac-x.y.z.pkg`, `Refboard-Mac-x.y.z.dmg`, `Refboard-Mac-x.y.z.zip` and `install-mac.sh`.
3. In `README.md`, change the version in the Windows download links (three places) and in the first line of "Install".
