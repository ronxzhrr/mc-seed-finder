#!/usr/bin/env bash
# Pin the exact Rust regressions and CLI acceptance checks together.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-fortress-review.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 2a6ad8c01f916505423ff34ca28b7831cc4efbc82573fdb1de3cf32df12649df ] || { echo "FAIL verify-fortress-review.py changed"; exit 1; }
cargo build --locked -q -p mc-seed-finder
exec python3 -I "$py"
