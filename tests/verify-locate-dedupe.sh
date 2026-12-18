#!/usr/bin/env bash
# Pinned check: locate prints each structure_cluster member set once, even when
# overlapping 2x2 windows share the same pair of regions.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

cargo build -q --offline --locked -p mc-seed-finder 2>/dev/null || { echo "FAIL build"; exit 1; }
BIN="target/debug/mc-seed-finder"

fail=0
for seed in 0 1 2 3 4 5 6 7; do
  OUT="$("$BIN" locate tests/specs/pair-wide.toml --seed "$seed" 2>&1)"; CODE=$?
  if [ "$CODE" = 0 ] && python3 -c '
import json, sys
lines = [json.loads(l) for l in sys.argv[1].splitlines()]
keys = [tuple(sorted(map(tuple, d["members"]))) for d in lines]
assert len(keys) == len(set(keys)), "duplicate member sets"
assert all(d["radius"] <= 400 for d in lines)
' "$OUT"; then echo "PASS seed $seed"; else echo "FAIL seed $seed: code=$CODE"; fail=1; [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1; fi
done
exit "$fail"
