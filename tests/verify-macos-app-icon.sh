#!/usr/bin/env bash
# macOS only: build-macos-app.sh puts the app icon in the bundle and names it in Info.plist.
# Uses stub python and engine files, so it checks bundle layout, not the panel itself.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/py/bin" "$tmp/bin"
printf '#!/bin/sh\n' >"$tmp/py/bin/python3"
printf '#!/bin/sh\n' >"$tmp/bin/mc-seed-finder"
chmod +x "$tmp/py/bin/python3" "$tmp/bin/mc-seed-finder"
bash tools/control/build-macos-app.sh "$tmp/py" "$tmp/bin" "$tmp/SeedFinder.app" 0.0.0 >/dev/null
res=$tmp/SeedFinder.app/Contents/Resources
test "$(plutil -extract CFBundleIconFile raw "$tmp/SeedFinder.app/Contents/Info.plist")" = SeedFinder
cmp "$res/SeedFinder.icns" assets/logo/SeedFinder.icns
cmp "$res/app/assets/logo/icon-256.png" assets/logo/icon-256.png
codesign --verify --deep "$tmp/SeedFinder.app"
echo "macos app icon ok"
