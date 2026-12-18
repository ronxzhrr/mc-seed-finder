#!/usr/bin/env bash
# Gate entry for trial chamber placement, pools and cluster search.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-trial-chambers.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = c7e45507ba474e988830af3b3713840a5dd0cfaf93c280d5d319aac919e81385 ] || { echo "FAIL verify-trial-chambers.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
