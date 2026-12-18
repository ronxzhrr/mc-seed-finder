#!/usr/bin/env bash
# Gate entry for canyon-crossed huts in the lowy phase 2 fixture.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py=tests/verify-lowy-canyon-hut.py
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 9b097ad361c9274ded74cb374d4293fa3787ce28503dfe5bcdd294235f5d8e0a ] || { echo "FAIL verify-lowy-canyon-hut.py changed"; exit 1; }
exec python3 -I "$py"
