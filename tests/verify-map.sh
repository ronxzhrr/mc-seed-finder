#!/usr/bin/env bash
# Gate entry for plans/2026-12-15-seed-map.feature (@S1-@S7): verify-gate runs scripts with bash.
# The checks live in verify-map.py; its hash is fixed here, so pinning this file pins both.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-map.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 977da801289c5372720cbfc3aea95675e421eee31737164d4452a11c5abbea97 ] || { echo "FAIL verify-map.py changed"; exit 1; }
cargo build --locked -q -p mc-seed-finder
exec python3 -I "$py"
