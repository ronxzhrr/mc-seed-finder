#!/usr/bin/env bash
# Gate entry for plans/2026-12-15-seed-map.feature (@S1-@S7): verify-gate runs scripts with bash.
# The checks live in verify-map.py; its hash is fixed here, so pinning this file pins both.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-map.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = c91bf4df03aebe913d21d07fc8e94e436b8ca4db87bd99a5a7229090cb2c563b ] || { echo "FAIL verify-map.py changed"; exit 1; }
cargo build --locked -q -p mc-seed-finder
exec python3 -I "$py"
