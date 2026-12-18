#!/usr/bin/env bash
set -euo pipefail
test -f crates/cli/tests/subsets.rs
cargo test --locked --release -p mc-seed-finder --test subsets
cargo build --locked --release
tmp_win="$(mktemp "${TMPDIR:-/tmp}/window-test.XXXXXX")"
trap 'rm -f "$tmp_win"' EXIT
rustc --edition 2024 --test tools/control/window.rs -o "$tmp_win"
"$tmp_win"
python3 -I -m unittest discover -s tests/control -v
python3 -I tests/control/native_smoke.py
python3 -I tests/control/gui_smoke.py
