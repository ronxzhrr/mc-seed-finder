#!/usr/bin/env bash
# Pinned check: filter cost stays measurable under a Windows-like ~15.6 ms clock,
# and the checkpoint test closes its SQLite connection (Windows cannot delete an open file).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo build --release --locked -q -p mc-seed-finder
out="$(python3 -I -m unittest discover -s tests/control -k test_adaptive_cost_order_coarse_clock -k test_recover_lagging_checkpoint 2>&1)"
echo "$out" | tail -3
grep -q "^Ran 2 tests" <<<"$out"
grep -q 'closing(sqlite3.connect(folder/".checkpoint.sqlite"))' tests/control/test_control.py
