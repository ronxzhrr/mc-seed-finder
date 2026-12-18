#!/usr/bin/env bash
# Gate entry for the quad hut solver. The checks live in verify-quad-solve.py.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-quad-solve.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 25ae07369bc9de5ef876eda55bf34206b6b0adb2da07d9d2451eb42362e8f4a2 ] || { echo "FAIL verify-quad-solve.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
