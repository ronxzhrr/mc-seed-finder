#!/usr/bin/env bash
# Gate entry: locate with a biome check scales linearly (checks live in verify-locate-scale.py, pinned by hash here).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-locate-scale.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 0f67f3396eefeb9fb455d8b4e8e91c0060a8aed3409f474294a6d8403e6e4c38 ] || { echo "FAIL verify-locate-scale.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
