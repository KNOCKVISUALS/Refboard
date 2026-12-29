#!/bin/bash
# installs the newest refboard:
# curl -fsSL https://github.com/KNOCKVISUALS/Refboard/releases/latest/download/install-mac.sh | bash
set -euo pipefail

main() {
  local repo=https://github.com/KNOCKVISUALS/Refboard/releases tag url dir work
  [ "$(uname)" = Darwin ] || { echo "This only works on a Mac."; exit 1; }
  if pgrep -xq refboard-native; then
    echo "Refboard is open. Quit it, then run this again."
    exit 1
  fi
  url=${REFBOARD_URL:-}
  if [ -z "$url" ]; then
    tag=$(curl -fsSI -o /dev/null -w '%{redirect_url}' "$repo/latest")
    tag=${tag##*/}
    url=$repo/download/$tag/Refboard-Mac-${tag#v}.zip
  fi
  work=$(mktemp -d)
  trap "rm -rf '$work'" EXIT
  echo "Downloading Refboard…"
  curl -fL --progress-bar -o "$work/app.zip" "$url"
  ditto -x -k "$work/app.zip" "$work"
  codesign --verify --deep --strict "$work/Refboard.app"
  dir=/Applications
  [ -w "$dir" ] || { dir=$HOME/Applications; mkdir -p "$dir"; }
  rm -rf "$dir/Refboard.app"
  ditto "$work/Refboard.app" "$dir/Refboard.app"
  echo "Refboard is in $dir. Opening it now."
  open "$dir/Refboard.app"
}

main
