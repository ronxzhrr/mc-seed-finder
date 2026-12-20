#!/usr/bin/env bash
# Pinned check: tools/control/build-macos-app.sh makes a SeedFinder.app that runs the
# control panel with its own Python, Tk, engine and GPU helper, and writes nothing into
# the bundle. Needs a macOS GUI login session (opens a Tk window for a few seconds).
# Python input: MACOS_APP_PYTHON (a python-build-standalone install), else uv's managed
# Python; its minor version must match the one release.yml pins.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

fail=0
ok()  { printf 'PASS %s\n' "$1"; }
bad() { printf 'FAIL %s: %s\n' "$1" "$2"; fail=1; [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1; }

[ "$(uname -s)" = Darwin ] || { bad platform "needs macOS"; exit 1; }
[ "$(launchctl managername)" = Aqua ] || { bad session "needs a GUI login session"; exit 1; }
[ -x tools/control/build-macos-app.sh ] || { bad script "tools/control/build-macos-app.sh missing"; exit 1; }
PY="${MACOS_APP_PYTHON:-}"
[ -n "$PY" ] || PY="$(dirname "$(dirname "$(uv python find --managed-python 3 2>/dev/null)")")"
[ -x "$PY/bin/python3" ] || { bad python "no python-build-standalone install (set MACOS_APP_PYTHON)"; exit 1; }
PIN="$(grep -oE 'cpython-3\.[0-9]+' .github/workflows/release.yml | head -1 | sed 's/cpython-//')"
HAVE="$("$PY/bin/python3" -I -c 'import sys; print("%d.%d" % sys.version_info[:2])')"
[ -n "$PIN" ] && [ "$PIN" = "$HAVE" ] && ok python-minor || bad python-minor "release.yml pins $PIN, input is $HAVE"

cargo build --release --locked -q -p mc-seed-finder || { bad build "cargo build failed"; exit 1; }
bash tools/metal/build.sh target/release/monument-quads-metal >/dev/null || { bad metal "metal helper build failed"; exit 1; }

TMP="$(cd "$(mktemp -d)" && pwd -P)"
APP="$TMP/SeedFinder.app"
HOME_DIR="$TMP/home"
tools/control/build-macos-app.sh "$PY" target/release "$APP" 9.9.9-rc.1 >/dev/null || { bad bundle "build-macos-app.sh failed"; exit 1; }
RES="$APP/Contents/Resources"
BPY="$RES/python/bin/python3"
BIN="$RES/app/target/release"

codesign --verify --deep --strict "$APP" 2>/dev/null && ok signature || bad signature "codesign --verify failed"
[ "$(plutil -extract CFBundleShortVersionString raw "$APP/Contents/Info.plist")" = 9.9.9-rc.1 ] &&
  [ "$(plutil -extract CFBundleVersion raw "$APP/Contents/Info.plist")" = 9.9.9 ] && ok plist-version || bad plist-version "versions wrong"

OUT="$(SEED_FINDER_HOME="$HOME_DIR" "$BPY" -I -B -c "
import sys, tkinter; sys.path.insert(0, '$RES/app/tools/control')
import model, runner
tkinter.Tcl()
c = model.defaults()
print(runner.ENGINE.is_file(), str(runner.ENGINE).startswith('$RES/'), c['output'], c['worlds'])
" 2>&1)"
[ "$OUT" = "True True $HOME_DIR/control $HOME_DIR/worlds" ] && ok bundled-paths || bad bundled-paths "$OUT"

"$BIN/mc-seed-finder" presets >/dev/null 2>&1 && ok bundled-engine || bad bundled-engine "engine did not run"
[ -x "$BIN/monument-quads-metal" ] && ok bundled-metal || bad bundled-metal "GPU helper missing beside the engine"

# Full Tk run (benchmark, run, resume, pause, stop) on the bundled Python and engine.
# gui_smoke.py finds tools/control two folders up, so give it a tree whose tools/ is the bundle's.
mkdir -p "$TMP/tree/tests/control"
cp tests/control/gui_smoke.py "$TMP/tree/tests/control/"
ln -s "$RES/app/tools" "$TMP/tree/tools"
"$BPY" -I -B "$TMP/tree/tests/control/gui_smoke.py" >"$TMP/gui.log" 2>&1 && ok gui-smoke || bad gui-smoke "$(tail -5 "$TMP/gui.log")"

SEED_FINDER_HOME="$HOME_DIR" "$APP/Contents/MacOS/SeedFinder" >"$TMP/launch.log" 2>&1 &
PID=$!
sleep 4
if kill -0 "$PID" 2>/dev/null; then ok launcher-stays-up; kill "$PID"; wait "$PID" 2>/dev/null
else bad launcher-stays-up "exited: $(cat "$TMP/launch.log")"; fi
[ -d "$HOME_DIR" ] && ok data-home || bad data-home "SEED_FINDER_HOME not created"
codesign --verify --deep --strict "$APP" 2>/dev/null && ok bundle-unchanged || bad bundle-unchanged "a run wrote into the bundle"

rm -rf "$TMP"
exit $fail
