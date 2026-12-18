#!/usr/bin/env bash
# Pinned check: `check` accepts the 26.x biome names the biome crate knows
# (ids 187-189 in crates/biome/src/tree.rs) and still rejects unknown names.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

fail=0
ok()  { printf 'PASS %s\n' "$1"; }
bad() { printf 'FAIL %s: %s\n' "$1" "$2"; fail=1; [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1; }

cargo build --locked -q -p mc-seed-finder 2>/dev/null || { bad build "cargo build -p mc-seed-finder failed"; exit 1; }
BIN="target/debug/mc-seed-finder"
ERRF="$(mktemp)"
run() { OUT="$("$BIN" "$@" 2>"$ERRF")"; CODE=$?; ERR="$(cat "$ERRF")"; }

run check tests/specs/biomes-26x.toml
[ "$CODE" = 0 ] && [ "$OUT" = "ok: 1 condition(s), version 26.4" ] && ok names-26x || bad names-26x "code=$CODE out=$OUT err=$ERR"

BAD="$(mktemp)"
sed 's/"ice_caves"/"ice_cavez"/' tests/specs/biomes-26x.toml >"$BAD"
run check "$BAD"
[ "$CODE" = 2 ] && grep -qF 'unknown biome "ice_cavez"' <<<"$ERR" && ok unknown-name || bad unknown-name "code=$CODE err=$ERR"

rm -f "$ERRF" "$BAD"
exit $fail
