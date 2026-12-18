#!/usr/bin/env bash
# Gate entry for the monument viability fixture's area-only coverage.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-monument-area-fixture.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = dd3a3542960f5776bc7eb71cc1e4003e28270d3fa9e1566f8cae02a918481408 ] || { echo "FAIL verify-monument-area-fixture.py changed"; exit 1; }
cargo build --release --locked -q -p engine
exec python3 -I "$py"
