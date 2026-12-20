#!/usr/bin/env bash
# Build assets/logo/SeedFinder.icns, icon-256.png, SeedFinder.ico and SeedFinder.res from assets/logo/icon-1024.png (macOS: sips, iconutil).
# icon-1024.png is icon.svg rendered with a transparent background (Strata: render the icon artboard at scale 1).
set -euo pipefail
cd "$(dirname "$0")/../../assets/logo"
set=$(mktemp -d)/SeedFinder.iconset
mkdir -p "$set"
for n in 16 32 128 256 512; do
    sips -z "$n" "$n" icon-1024.png --out "$set/icon_${n}x${n}.png" >/dev/null
    sips -z $((n * 2)) $((n * 2)) icon-1024.png --out "$set/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o SeedFinder.icns
cp "$set/icon_256x256.png" icon-256.png
# Windows exe icon: the sizes Explorer and the taskbar ask for.
win=$(dirname "$set")/win
mkdir -p "$win"
for n in 16 24 32 48 64 256; do
    sips -z "$n" "$n" icon-1024.png --out "$win/$n.png" >/dev/null
done
python3 -I ../../tools/logo/make-win-icon.py . "$win"/*.png
rm -r "$(dirname "$set")"
echo "wrote SeedFinder.icns icon-256.png"
