#!/usr/bin/env bash
# Gate entry for quad hut spawn volume.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-quad-volume.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 66c75cbe56462f3185edfa988d7b711ee03481851e9379dd1f91533c84a24414 ] || { echo "FAIL verify-quad-volume.py changed"; exit 1; }
cargo build --release --locked -q -p engine -p lowy
exec python3 -I "$py"
