#!/usr/bin/env bash
# Gate entry for hut volume, monument quads and low-Y huts.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-god-seed-features.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = cb3e140323b19e6e1ef41207edd2359d04c1df803bdfbf1580cfafb056b0eb54 ] || { echo "FAIL verify-god-seed-features.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
