#!/usr/bin/env bash
set -euo pipefail
if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "SKIP verify-metal-monument.sh (macOS only)"
    exit 0
fi
cd "$(git rev-parse --show-toplevel)"
cargo build --locked --release -p mc-seed-finder
bash tools/metal/build.sh

tmp="$(mktemp -d "${TMPDIR:-/tmp}/metal-monument.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

BIN="target/release/mc-seed-finder"

# 1. Range containing known L3 quad seed 156105864941672 (hi = 148874154).
"$BIN" --backend scalar pool monument-quads --radius 160 --hi 148874152..148874156 --out "$tmp/cpu_l3.bin"
"$BIN" --backend gpu    pool monument-quads --radius 160 --hi 148874152..148874156 --out "$tmp/gpu_l3.bin"
"$BIN" --backend hybrid pool monument-quads --radius 160 --hi 148874152..148874156 --out "$tmp/hyb_l3.bin"
cmp "$tmp/cpu_l3.bin" "$tmp/gpu_l3.bin"
cmp "$tmp/cpu_l3.bin" "$tmp/hyb_l3.bin"
test -s "$tmp/cpu_l3.bin"

# 2. L2 boundary range (seed 139354573855024, hi = 132898877) at radius 128.
"$BIN" --backend scalar pool monument-quads --radius 128 --hi 132898876..132898879 --out "$tmp/cpu128.bin"
"$BIN" --backend gpu    pool monument-quads --radius 128 --hi 132898876..132898879 --out "$tmp/gpu128.bin"
"$BIN" --backend hybrid pool monument-quads --radius 128 --hi 132898876..132898879 --out "$tmp/hyb128.bin"
cmp "$tmp/cpu128.bin" "$tmp/gpu128.bin"
cmp "$tmp/cpu128.bin" "$tmp/hyb128.bin"

# 3. 4.29B-seed range (hi 0..4096) comparing pure CPU, pure Metal GPU, and CPU+GPU hybrid.
"$BIN" --backend auto   pool monument-quads --radius 160 --hi 0..4096 --out "$tmp/cpu4k.bin"
"$BIN" --backend gpu    pool monument-quads --radius 160 --hi 0..4096 --out "$tmp/gpu4k.bin"
"$BIN" --backend hybrid pool monument-quads --radius 160 --hi 0..4096 --out "$tmp/hyb4k.bin"
cmp "$tmp/cpu4k.bin" "$tmp/gpu4k.bin"
cmp "$tmp/cpu4k.bin" "$tmp/hyb4k.bin"

echo "PASS macOS Metal GPU and CPU+GPU hybrid pool monument-quads are byte-identical to CPU"
