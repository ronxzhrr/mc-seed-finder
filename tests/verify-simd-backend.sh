#!/usr/bin/env bash
set -euo pipefail

cargo test --locked --release -p mcrng
cargo test --locked --release -p lowy --test simd_parity --test oracle --test phase2
cargo test --locked --release -p biome
cargo test --locked --release -p mc-seed-finder --test backend

echo "PASS simd backend bit-exact parity and CLI contract"
