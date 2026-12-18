#!/usr/bin/env bash
# Gate entry for JSONL search and pool seed metadata.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-seed-file.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = adcc32e496dba138d2ffe6c117ea038e303275256dd26ac1cfa9e12dbcc64b6c ] || { echo "FAIL verify-seed-file.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
