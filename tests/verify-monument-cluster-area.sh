#!/usr/bin/env bash
# Pinned check: monument_cluster scans the whole area, so a seed from `pool seeds` with its quad
# at window (8,-9) matches with radius 160, and radius only caps the quad's enclosing radius.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

fail=0
for t in monument_cluster_consumes_pool_seeds monument_bounds_and_errors; do
  OUT="$(cargo test --locked -q -p mc-seed-finder --test features "$t" -- --exact 2>&1)"
  if printf '%s' "$OUT" | grep -q 'test result: ok. 1 passed'; then
    printf 'PASS %s\n' "$t"
  else
    printf 'FAIL %s\n%s\n' "$t" "$(printf '%s' "$OUT" | tail -15)"; fail=1
    [ -n "${VERIFY_GATE_BASE:-}" ] && exit 1
  fi
done
exit "$fail"
