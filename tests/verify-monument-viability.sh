#!/usr/bin/env bash
# Gate entry for ocean monument biome viability.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-monument-viability.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = eee78154251230247c2c704fc82975c2a168460b71bcbbb520a1ca8aa5a27e4d ] || { echo "FAIL verify-monument-viability.py changed"; exit 1; }
cargo build --release --locked -q -p engine
exec python3 -I "$py"
