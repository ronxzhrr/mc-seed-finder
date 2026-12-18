#!/usr/bin/env bash
# Gate entry for plans/2026-12-15-biomes-present.feature (@S1-@S4): verify-gate runs scripts with bash.
# The checks live in verify-biomes-present.py; its hash is fixed here, so pinning this file pins both.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-biomes-present.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 92b8e4badc3e8cbc0f8f328e7d6fee832dfa94a92b7f58172b69b68dc721011f ] || { echo "FAIL verify-biomes-present.py changed"; exit 1; }
cargo build --locked -q -p mc-seed-finder
exec python3 -I "$py"
