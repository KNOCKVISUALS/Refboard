#!/bin/bash
set -euo pipefail
mount=$(mktemp -d)
hdiutil attach -readonly -nobrowse -mountpoint "$mount" dist-installer/Refboard-Mac-*.dmg
trap 'hdiutil detach "$mount"' EXIT
test "$(readlink "$mount/Applications")" = /Applications
test ! -e /Applications/Refboard.app
ditto "$mount/Refboard.app" /Applications/Refboard.app
lipo /Applications/Refboard.app/Contents/MacOS/refboard-native -verify_arch arm64 x86_64
codesign --verify --deep --strict /Applications/Refboard.app
