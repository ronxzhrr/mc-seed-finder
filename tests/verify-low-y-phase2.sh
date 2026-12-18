#!/usr/bin/env bash
# Gate entry for low-Y footprint heights and flooding.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-low-y-phase2.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 2dabed271228aa2a0d58f31c4195a3d9d5798f24ee6e606abba5537d2f937bb8 ] || { echo "FAIL verify-low-y-phase2.py changed"; exit 1; }
cargo build --release --locked -q -p lowy
exec python3 -I "$py"
