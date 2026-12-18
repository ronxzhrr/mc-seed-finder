#!/usr/bin/env bash
# Gate entry for plans/2026-12-15-fortress-crossroads.feature (@S1-@S6): verify-gate runs scripts with bash.
# The checks live in verify-fortress.py; its hash is fixed here, so pinning this file pins both.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-fortress.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 766e04044bc7b8f6d9731841200d14124df3737daf4df9c9ee8bae4149dec524 ] || { echo "FAIL verify-fortress.py changed"; exit 1; }
cargo build --locked -q -p mc-seed-finder
exec python3 -I "$py"
