#!/usr/bin/env bash
# Build SeedFinder.app: the desktop control panel with its own Python and Tk.
# Usage: build-macos-app.sh <python-dir> <bin-dir> <out.app> [version]
#   python-dir  an extracted python-build-standalone install (the folder with bin/python3)
#   bin-dir     holds mc-seed-finder and, optionally, monument-quads-metal
set -euo pipefail
[ $# -ge 3 ] || { echo "usage: $0 <python-dir> <bin-dir> <out.app> [version]" >&2; exit 2; }
# Resolve symlinks (uv's minor-version dirs are links): cp -R would copy the link itself,
# leaving the bundle pointing outside and breaking its signature.
py=$(cd "$1" && pwd -P)
bins=$2
app=$3
version=${4:-0.0.0}
src=$(cd "$(dirname "$0")/../.." && pwd)
[ -x "$py/bin/python3" ] || { echo "no python3 in $py/bin" >&2; exit 1; }
[ -x "$bins/mc-seed-finder" ] || { echo "no mc-seed-finder in $bins" >&2; exit 1; }
[ ! -e "$app" ] || { echo "$app already exists" >&2; exit 1; }

res=$app/Contents/Resources
mkdir -p "$app/Contents/MacOS" "$res/app/tools/control" "$res/app/tools/stagec" "$res/app/target/release"
cp -R "$py" "$res/python"
cp "$src"/tools/control/{panel,model,runner,ledger,pipeline}.py "$res/app/tools/control/"
cp "$src"/tools/stagec/*.py "$res/app/tools/stagec/"
# panel.py looks for the engine where a repo build puts it; the GPU helper sits beside it.
cp "$bins/mc-seed-finder" "$res/app/target/release/"
[ ! -f "$bins/monument-quads-metal" ] || cp "$bins/monument-quads-metal" "$res/app/target/release/"
cp "$src/LICENSE" "$src/THIRD_PARTY_NOTICES.md" "$src/assets/logo/SeedFinder.icns" "$res/"
# panel.py sets the window icon from the repo path.
mkdir -p "$res/app/assets/logo"
cp "$src/assets/logo/icon-256.png" "$res/app/assets/logo/"

cat >"$app/Contents/MacOS/SeedFinder" <<'EOF'
#!/bin/sh
set -eu
res="$(cd "$(dirname "$0")/../Resources" && pwd)"
export SEED_FINDER_HOME="${SEED_FINDER_HOME:-$HOME/SeedFinder}"
mkdir -p "$SEED_FINDER_HOME"
cd "$SEED_FINDER_HOME"
# -B: never write bytecode into the bundle.
exec "$res/python/bin/python3" -I -B "$res/app/tools/control/panel.py" "$@"
EOF
chmod +x "$app/Contents/MacOS/SeedFinder"

cat >"$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>SeedFinder</string>
  <key>CFBundleIconFile</key><string>SeedFinder</string>
  <key>CFBundleIdentifier</key><string>io.github.ronxzhrr.mc-seed-finder</string>
  <key>CFBundleName</key><string>SeedFinder</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>${version%%-*}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist" >/dev/null
# Ad-hoc signature only: Apple Silicon refuses unsigned code. Not notarized.
codesign --force --deep --sign - "$app"
echo "Built $app"
