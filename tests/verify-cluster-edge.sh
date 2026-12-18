#!/usr/bin/env bash
# Pinned check: structure_cluster finds clusters whose regions are only partly inside the area,
# and never reports a member outside it. Expected quad = the Java-verified seed-0 quad of quad-hut.toml.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

fail=0
ok()  { printf 'PASS %s\n' "$1"; }
bad() { printf 'FAIL %s: %s\n' "$1" "$2"; fail=1; [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1; }

cargo build -q -p mc-seed-finder 2>/dev/null || { bad build "cargo build -p mc-seed-finder failed"; exit 1; }
BIN="target/debug/mc-seed-finder"

# Tight box around the quad: same quad as the wide area.
OUT="$("$BIN" locate tests/specs/quad-hut-tight.toml --seed 0 2>&1)"; CODE=$?
if [ "$CODE" = 0 ] && python3 -c '
import json, sys
lines = [json.loads(l) for l in sys.argv[1].splitlines()]
assert len(lines) == 1, lines
d = lines[0]
assert d["window"] == [-4, 1] and d["radius"] == 240.1, d
assert sorted(map(tuple, d["members"])) == sorted([(-1520, 880), (-1456, 1024), (-1680, 784), (-1696, 1264)]), d
' "$OUT"; then ok tight-box; else bad tight-box "code=$CODE out=$OUT"; fi

# Box one block short of the east member: no quad, but a trio with every member inside.
OUT="$("$BIN" locate tests/specs/quad-hut-cut.toml --seed 0 2>&1)"; CODE=$?
if [ "$CODE" = 0 ] && python3 -c '
import json, sys
lines = [json.loads(l) for l in sys.argv[1].splitlines()]
assert [d["condition"] for d in lines] == ["three"], lines
d = lines[0]
assert len(d["members"]) == 3, d
assert all(-1696 <= x <= -1457 and 784 <= z <= 1264 for x, z in d["members"]), d
assert d["radius"] <= 300, d
' "$OUT"; then ok cut-box; else bad cut-box "code=$CODE out=$OUT"; fi

exit "$fail"
