#!/usr/bin/env bash
# Gate entry for the seed map biome ids: the map writes one id per pixel and skips huts, and the panel helpers pass.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo build --release --locked -p mc-seed-finder
cargo test --locked --release -p mc-seed-finder --test map_ids
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
target/release/mc-seed-finder map --version 1.21.4 --seed 0 --center 0,0 --size 512x512 --scale 16 \
  --ids "$dir/ids.bin" --no-huts --out "$dir/m.ppm" > "$dir/out.json"
[ "$(wc -c < "$dir/ids.bin" | tr -d ' ')" -eq "$((512 * 512))" ] || { echo "FAIL ids size is not w*h"; exit 1; }
grep -q '"biomes"' "$dir/out.json" || { echo "FAIL stdout has no biomes"; exit 1; }
python3 -I -m unittest discover -s tests/control -p test_seedmap.py
