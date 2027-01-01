#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=../dist-installer
app=$out/Refboard.app
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export MACOSX_DEPLOYMENT_TARGET=11.0

flags=("${CARGO_ENCODED_RUSTFLAGS:-}")
if [[ -z "${flags[0]}" ]]; then
  read -ra flags <<< "${RUSTFLAGS:-}"
fi
flags+=("--remap-path-prefix=$HOME=home" "--remap-path-prefix=$PWD=refboard")
export CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f'; echo "${flags[*]}")
cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/refboard-native" \
  target/{aarch64,x86_64}-apple-darwin/release/refboard-native
sed "s/@VERSION@/$version/g" macos/Info.plist > "$app/Contents/Info.plist"
cp THIRD-PARTY-NOTICES.txt "$app/Contents/Resources/"

icons=$work/icon.iconset
mkdir "$icons"
for px in 16 32 128 256 512; do
  sips -z $px $px assets/icon-mac.png --out "$icons/icon_${px}x${px}.png" >/dev/null
  sips -z $((px * 2)) $((px * 2)) assets/icon-mac.png --out "$icons/icon_${px}x${px}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/icon.icns"

xattr -cr "$app"
codesign --force --sign "${SIGN_IDENTITY:--}" "$app"
codesign --verify --deep --strict "$app"

mkdir "$work/dmg"
ditto "$app" "$work/dmg/Refboard.app"
ln -s /Applications "$work/dmg/Applications"
hdiutil create -quiet -ov -volname Refboard -srcfolder "$work/dmg" -format UDZO "$out/Refboard-Mac-$version.dmg"
rm -f "$out/Refboard-Mac-$version.zip"
ditto -c -k --keepParent "$app" "$out/Refboard-Mac-$version.zip"
mkdir -p "$work/root" "$work/scripts"
ditto "$app" "$work/root/Refboard.app"
pkgbuild --analyze --root "$work/root" "$work/component.plist" >/dev/null
plutil -replace 0.BundleIsRelocatable -bool NO "$work/component.plist"
cat > "$work/scripts/postinstall" <<'SH'
#!/bin/sh
user=$(stat -f %Su /dev/console)
[ "$user" = root ] || chown -R "$user" "$2/Refboard.app"
SH
chmod +x "$work/scripts/postinstall"
pkgbuild --root "$work/root" --component-plist "$work/component.plist" --scripts "$work/scripts" \
  --identifier com.refboard.desktop --version "$version" --install-location /Applications \
  "$work/app.pkg"
cat > "$work/distribution.xml" <<XML
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
  <title>Refboard</title>
  <options customize="never" require-scripts="false" hostArchitectures="arm64,x86_64"/>
  <domains enable_anywhere="false" enable_currentUserHome="false" enable_localSystem="true"/>
  <volume-check><allowed-os-versions><os-version min="11.0"/></allowed-os-versions></volume-check>
  <choices-outline><line choice="app"/></choices-outline>
  <choice id="app" title="Refboard"><pkg-ref id="com.refboard.desktop"/></choice>
  <pkg-ref id="com.refboard.desktop" version="$version">app.pkg</pkg-ref>
</installer-gui-script>
XML
productbuild --distribution "$work/distribution.xml" --package-path "$work" "$out/Refboard-Mac-$version.pkg"
cp macos/install.sh "$out/install-mac.sh"
ls -lh "$out"
