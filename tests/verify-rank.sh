#!/usr/bin/env bash
# Gate entry for multi-track seed ranking.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-rank.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 02574685e142b7492352ca2b77474ce940319837952edf99cea7e22c308b83b7 ] || { echo "FAIL verify-rank.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
