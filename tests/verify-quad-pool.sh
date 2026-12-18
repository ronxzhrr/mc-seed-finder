#!/usr/bin/env bash
# Gate entry for the quad swamp hut base pool.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-quad-pool.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 234d0edf4e0140a5db8bce148072e64c7e26978326ae8b536d1697138cfb3e6c ] || { echo "FAIL verify-quad-pool.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
