#!/usr/bin/env bash
# Gate entry for plans/2026-12-15-biome-noise.feature: verify-gate runs scripts with bash.
# The checks live in verify-biome.py; its hash is fixed here, so pinning this file pins both.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-biome.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 893ea25fad34b36cef4f69f64fc81beab36bd7c0ca5d232afca94cb14dad3f05 ] || { echo "FAIL verify-biome.py changed"; exit 1; }
cargo build --locked -q -p mc-seed-finder
exec python3 -I "$py"
