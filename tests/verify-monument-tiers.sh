#!/usr/bin/env bash
# Gate entry for ocean monument placement and quad tiers.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-monument-tiers.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 2fc22c07f8e208226145d4722448e6108f5cdc2047a48a83c451545b16f5b2d0 ] || { echo "FAIL verify-monument-tiers.py changed"; exit 1; }
cargo build --release --locked -q -p engine
exec python3 -I "$py"
