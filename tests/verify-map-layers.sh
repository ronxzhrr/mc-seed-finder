#!/usr/bin/env bash
# Gate entry for the seed map structure layers: --layers keys in stdout, the Nether view, AFK maths and the map_layers tests.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo build --release --locked -p mc-seed-finder
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
target/release/mc-seed-finder map --version 1.21.4 --seed 0 --center 0,0 --size 512x512 --scale 16 \
  --layers slime,monument,hut --out "$dir/over.png" > "$dir/over.json"
target/release/mc-seed-finder map --version 1.21.4 --seed 0 --center 0,0 --size 256x256 --scale 4 \
  --dimension nether --layers fortress --out "$dir/nether.png" > "$dir/nether.json"
python3 -I -c '
import json, sys
over = json.load(open(sys.argv[1]))
for key in ("slime", "monuments", "monument_afk", "hut_afk"):
    assert key in over, "FAIL overworld stdout lacks " + key
assert set(over["slime"]) == {"chunks", "afk"}, "FAIL slime keys"
assert over["monument_afk"] is None or set(over["monument_afk"]) == {"x", "z", "area", "count"}, "FAIL monument_afk keys"
assert "fortress" not in over, "FAIL fortress without --layers fortress"
nether = json.load(open(sys.argv[2]))
assert nether["fortress"], "FAIL nether stdout has no fortress pieces"
for piece in nether["fortress"]:
    assert set(piece) == {"kind", "group", "box", "start"}, "FAIL piece keys"
    assert piece["group"] in ("crossroads", "bridge", "spawner", "wart", "corridor"), "FAIL group"
    assert len(piece["box"]) == 6, "FAIL box"
' "$dir/over.json" "$dir/nether.json"
cargo test --locked --release -p mc-seed-finder --test map_layers
cargo test --locked --release -p engine afk_area
