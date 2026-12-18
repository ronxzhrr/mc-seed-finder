#!/usr/bin/env bash
# Gate entry for the known-seed large ore vein scout.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-ore-veins.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 46eca40803f4a99347b7cb19cf5b959921fce3489fb39754e3ec87c0b3a8c493 ] || { echo "FAIL verify-ore-veins.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
