#!/usr/bin/env bash
# Gate entry for public LowY terrain queries.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py=tests/verify-lowy-block.py
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 9c11deae8a199ea13c54c4e71f8a48edf4bbfb46d73274075eff8ab27c3d5aa7 ] || { echo "FAIL verify-lowy-block.py changed"; exit 1; }
exec python3 -I "$py"
