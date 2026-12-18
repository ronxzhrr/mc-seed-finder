#!/usr/bin/env bash
# Gate entry for the common scout scan and command line.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-scout.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = cbd3cd18d30c84cdf2ddfc0e9c5089bf2f706dad524c28b863b26cf50bc6a394 ] || { echo "FAIL verify-scout.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
