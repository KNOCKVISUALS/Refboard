#!/bin/bash
# Builds Refboard.app for Apple silicon and Intel, and the .pkg, .dmg and .zip that carry it.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=../dist-installer
app=$out/Refboard.app
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export MACOSX_DEPLOYMENT_TARGET=11.0

cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/refboard-native" \
  target/{aarch64,x86_64}-apple-darwin/release/refboard-native
sed "s/@VERSION@/$version/g" macos/Info.plist > "$app/Contents/Info.plist"
cp THIRD-PARTY-NOTICES.txt "$app/Contents/Resources/"

# Drawn from the geometry in src/brand.rs: cargo test --release brand_assets -- --ignored
icons=$work/icon.iconset
mkdir "$icons"
for px in 16 32 128 256 512; do
  sips -z $px $px assets/icon-mac.png --out "$icons/icon_${px}x${px}.png" >/dev/null
  sips -z $((px * 2)) $((px * 2)) assets/icon-mac.png --out "$icons/icon_${px}x${px}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/icon.icns"

# "-" signs without an identity, which Apple silicon requires at the least.
codesign --force --sign "${SIGN_IDENTITY:--}" "$app"
codesign --verify --deep --strict "$app"

mkdir "$work/dmg"
ditto "$app" "$work/dmg/Refboard.app"
ln -s /Applications "$work/dmg/Applications"
hdiutil create -quiet -ov -volname Refboard -srcfolder "$work/dmg" -format UDZO "$out/Refboard-Mac-$version.dmg"
rm -f "$out/Refboard-Mac-$version.zip"
ditto -c -k --keepParent "$app" "$out/Refboard-Mac-$version.zip"
# The installer puts the app in /Applications. Not relocatable, or it would update whatever other
# copy it finds instead; owned by the person at the Mac, or the in-app updater could not replace it.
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
  "$out/Refboard-Mac-$version.pkg"
ls -lh "$out"
