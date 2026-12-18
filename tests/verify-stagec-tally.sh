#!/usr/bin/env bash
# Gate entry for the block tally and server driver.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-stagec-tally.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 42bb587a158531ed52c5b4237939b2394112a1fcb422432e65e8317c3bc20c1d ] || { echo "FAIL verify-stagec-tally.py changed"; exit 1; }
exec python3 -I "$py"
