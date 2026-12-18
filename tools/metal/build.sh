#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
out="${1:-target/release/monument-quads-metal}"
mkdir -p "$(dirname "$out")"
clang -O3 -fobjc-arc -framework Metal -framework Foundation \
    tools/metal/monument_quads.m -o "$out"
echo "Built $out"
