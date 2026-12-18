#!/usr/bin/env bash
# Gate entry for the known-seed cave volume scout.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-cave-volume.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 42f556f7b77d2c27c0c6f11a1f612b85e578509c1e1a04d628b3b62b8c3af988 ] || { echo "FAIL verify-cave-volume.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
