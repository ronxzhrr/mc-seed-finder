#!/usr/bin/env bash
# Pinned check: low_y_hut runs lowy phase 1 before cubiomes swamp biome checks
# and phase 2 when biome_check is enabled and max_avg_y <= -40.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

fail=0
OUT="$(cargo test --locked -q -p engine --lib tests::low_y_hut_skips_biome_noise_when_phase1_rejects_all -- --exact 2>&1)"
if printf '%s' "$OUT" | grep -q 'test result: ok. 1 passed'; then
  printf 'PASS low_y_hut_skips_biome_noise_when_phase1_rejects_all\n'
else
  printf 'FAIL low_y_hut_skips_biome_noise_when_phase1_rejects_all\n%s\n' "$(printf '%s' "$OUT" | tail -15)"
  fail=1
  [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1
fi

for t in low_y_huts_match_footprints low_y_hut_wide_scan_finds_deep_hut; do
  OUT="$(cargo test --release --locked -q -p mc-seed-finder --test features "$t" -- --exact 2>&1)"
  if printf '%s' "$OUT" | grep -q 'test result: ok. 1 passed'; then
    printf 'PASS %s\n' "$t"
  else
    printf 'FAIL %s\n%s\n' "$t" "$(printf '%s' "$OUT" | tail -15)"
    fail=1
    [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1
  fi
done
exit "$fail"
