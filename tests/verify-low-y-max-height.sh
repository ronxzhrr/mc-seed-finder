#!/usr/bin/env bash
# Gate entry for low-Y phase 1 with a configurable cave check height.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-low-y-max-height.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = fbd0747fdc75355104d0a405888a50ce9cf919bd71f610d05b39ab3047673238 ] || { echo "FAIL verify-low-y-max-height.py changed"; exit 1; }
cargo build --release --locked -q -p lowy
exec python3 -I "$py"
