#!/usr/bin/env bash
# Gate entry for the finer seed map zoom: map --scale 1 to 256 and the panel's zoom and list helpers.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo build --release --locked -p mc-seed-finder
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
for scale in 1 8; do
  target/release/mc-seed-finder map --version 1.21.4 --seed 1 --center 0,0 --size 64x64 --scale "$scale" \
    --out "$dir/m$scale.png" > /dev/null
  test -s "$dir/m$scale.png"
done
if target/release/mc-seed-finder map --version 1.21.4 --seed 1 --scale 3 --out "$dir/bad.png" 2> "$dir/err"; then
  echo "FAIL --scale 3 was accepted"
  exit 1
fi
test "$(cat "$dir/err")" = "invalid --scale: use 1, 2, 4, 8, 16, 32, 64, 128 or 256"
python3 -I -c 'import sys; sys.path.insert(0, "tools/control"); import seedmap; seedmap.zoom_at; seedmap.entries'
python3 -I -m unittest discover -s tests/control -p test_seedmap.py -v
