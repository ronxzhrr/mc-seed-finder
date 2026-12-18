#!/usr/bin/env bash
# Gate entry for the known-seed biome volume scout.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-biome-volume.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 94373aacae23675027a348f07c66da305235457bf07eb0311045fff13e3f817c ] || { echo "FAIL verify-biome-volume.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
