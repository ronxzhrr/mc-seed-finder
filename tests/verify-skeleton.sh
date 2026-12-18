#!/usr/bin/env bash
# Pinned acceptance check for plans/2026-12-14-skeleton.feature (@S1-@S8).
# Expected values come from real Java java.util.Random, not from this repo's code.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

fail=0
ok()  { printf 'PASS %s\n' "$1"; }
bad() { printf 'FAIL %s: %s\n' "$1" "$2"; fail=1; [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1; }

cargo build -q -p mc-seed-finder 2>/dev/null || { bad build "cargo build -p mc-seed-finder failed"; exit 1; }
BIN="target/debug/mc-seed-finder"

run() { OUT="$("$BIN" "$@" 2>/tmp/mcsf-verify-err.$$)"; CODE=$?; ERR="$(cat /tmp/mcsf-verify-err.$$)"; rm -f /tmp/mcsf-verify-err.$$; }

# @S1
run check tests/specs/valid-all-types.toml
[ "$CODE" = 0 ] && [ "$OUT" = "ok: 4 condition(s), version 1.21.4" ] && ok S1 || bad S1 "code=$CODE out=$OUT err=$ERR"

# @S2
run check tests/specs/bad-type.toml
[ "$CODE" = 2 ] && grep -qF 'unknown condition type "foo"' <<<"$ERR" && ok S2 || bad S2 "code=$CODE err=$ERR"

# @S3
run check tests/specs/bad-version.toml
[ "$CODE" = 2 ] && grep -qF 'unsupported version "1.19.2"' <<<"$ERR" && ok S3 || bad S3 "code=$CODE err=$ERR"

# @S4
run locate tests/specs/hut-region.toml --seed 123456789
if [ "$CODE" = 0 ] && python3 -c '
import json,sys
lines=[l for l in sys.stdin.read().splitlines() if l.strip()]
assert len(lines)==1, lines
d=json.loads(lines[0])
assert d["x"]==1600 and d["z"]==-3328, d
assert d["unverified"]==["biome"], d
' <<<"$OUT"; then ok S4; else bad S4 "code=$CODE out=$OUT err=$ERR"; fi

# @S5
run search tests/specs/hut-search.toml
if [ "$CODE" = 0 ] && python3 -c '
import json,sys
seeds=sorted(json.loads(l)["seed"] for l in sys.stdin.read().splitlines() if l.strip())
assert seeds==[0,2,5,7,8,13], seeds
' <<<"$OUT"; then ok S5; else bad S5 "code=$CODE out=$OUT err=$ERR"; fi

# @S6
run locate tests/specs/quad-hut.toml --seed 0
if [ "$CODE" = 0 ] && python3 -c '
import json,sys
lines=[l for l in sys.stdin.read().splitlines() if l.strip()]
assert len(lines)==1, lines
d=json.loads(lines[0])
assert d["window"]==[-4,1], d
assert abs(d["radius"]-240.1)<1e-9, d
' <<<"$OUT"; then ok S6; else bad S6 "code=$CODE out=$OUT err=$ERR"; fi

# @S7
run search tests/specs/fortress-only.toml
if [ "$CODE" = 0 ] && python3 -c '
import json,sys
seeds=sorted(json.loads(l)["seed"] for l in sys.stdin.read().splitlines() if l.strip())
assert seeds==[0,1,2,3,4,5,6,7,8,9,10,11,12,14,15], seeds
' <<<"$OUT"; then ok S7; else bad S7 "code=$CODE out=$OUT err=$ERR"; fi

# @S8 (unit tests in crates/mcrng) and every other test
cargo test -q --workspace >/dev/null 2>&1 && ok "S8+cargo-test" || bad "S8+cargo-test" "cargo test --workspace failed"
grep -q -- '-1155484576' crates/mcrng/src/*.rs 2>/dev/null && grep -q -- '-4964420948893066024' crates/mcrng/src/*.rs \
  && grep -q -- '-54' crates/mcrng/src/*.rs && ok "S8-values-present" || bad "S8-values-present" "mcrng tests miss feature values"

exit $fail
