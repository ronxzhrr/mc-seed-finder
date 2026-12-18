#!/usr/bin/env bash
# Gate entry for the known-seed calcite surface scout.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-calcite-columns.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 648a9a1bbc03f05f8bc387b6b32f6c49a9cc8d9442b2d6085f4ea796e00c31d9 ] || { echo "FAIL verify-calcite-columns.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
