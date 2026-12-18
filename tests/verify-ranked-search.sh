#!/usr/bin/env bash
# Gate entry: ranked search resumes after cancellation (checks live in verify-ranked-search.py, pinned by hash here).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-ranked-search.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = f9f247d86a61ba2cb29a50c17a0e00c6c8ffa1d7ae906d46200cd58b6b3a0507 ] || { echo "FAIL verify-ranked-search.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
