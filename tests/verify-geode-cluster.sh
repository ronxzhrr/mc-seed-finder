#!/usr/bin/env bash
# Gate entry for geode placement and AFK clusters.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-geode-cluster.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 351fff370e1759c7e3b54782313dcc3ed9ce068a4b60f4bac11fbd1fa0e94abf ] || { echo "FAIL verify-geode-cluster.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
