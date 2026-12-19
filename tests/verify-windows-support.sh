#!/usr/bin/env bash
# Pinned check: Official Windows support across CLI, pools, local timestamps,
# TUI Console API, desktop launcher, Stage C server helper, and CI/Release.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

if command -v python3 >/dev/null 2>&1 && python3 -c "import sys" >/dev/null 2>&1; then
    PYTHON=python3
else
    PYTHON=python
fi

# 1. Confirm no Unix-only runtime stubs remain in Rust crates.
"$PYTHON" -I - <<'PY'
import pathlib, sys

forbidden = [
    "pool publication needs Unix",
    "local time needs Unix",
    "tui needs a Unix terminal",
]
for rel in ("crates/cli/src", "crates/map/src", "crates/tui/src"):
    for path in sorted(pathlib.Path(rel).rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        for needle in forbidden:
            if needle in text:
                sys.exit(f"FAIL {path} still contains Unix-only stub {needle!r}")
print("PASS zero Unix-only runtime stubs in cli/map/tui")
PY

# 2. Cross-check Windows target when rustup x86_64-pc-windows-gnu is available.
if command -v rustup >/dev/null 2>&1 && rustup target list --installed --toolchain stable 2>/dev/null | grep -q '^x86_64-pc-windows-gnu$'; then
    bash tests/verify-unix-only-libc.sh
    echo "PASS Windows target cross-check (workspace + window.rs)"
fi

# 3. Run Rust unit tests for cross-platform timestamp, TUI key mapping, and pool/backend.
cargo test --locked --release -p map run_stamp_has_expected_layout
cargo test --locked --release -p tui windows_key_events_map_to_tui_keys
cargo test --locked --release -p mc-seed-finder --test backend

# 4. Run tools/control/window.rs unit tests.
tmp_win="$(mktemp -d)"
trap 'rm -rf "$tmp_win"' EXIT
exe_ext=""
case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) exe_ext=".exe" ;;
esac
rustc --edition 2024 -D warnings --test tools/control/window.rs -o "$tmp_win/window-test${exe_ext}"
"$tmp_win/window-test${exe_ext}"

# 5. Run Python Windows-specific behavior unit tests (control + stagec).
"$PYTHON" -I -m unittest discover -s tests/control -k test_windows_command_uses_process_group_and_taskkill_tree
"$PYTHON" -I -m unittest discover -s tests/stagec -k test_windows_generate_omits_nice_and_accepts_backslash_java -k test_windows_shutdown_kills_process_tree

echo "PASS official Windows support checks"
