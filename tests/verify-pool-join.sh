#!/usr/bin/env bash
# Gate entry for monument pools, joined families and streamed seeds.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-pool-join.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = bba7542c8fe31f68ba00c8beaa5712b9e7c9732f43138a7ec0a5379ea91c5292 ] || { echo "FAIL verify-pool-join.py changed"; exit 1; }
exec python3 -I "$py"
