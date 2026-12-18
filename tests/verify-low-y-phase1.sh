#!/usr/bin/env bash
# Gate entry for the low-Y swamp hut phase-1 oracle tests.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-low-y-phase1.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 3c9a483a7d42429f7ec1425119d12691ff2feef7e7e654e4b780fa8d551e3ea7 ] || { echo "FAIL verify-low-y-phase1.py changed"; exit 1; }
cargo build --release --locked -q -p lowy
exec python3 -I "$py"
