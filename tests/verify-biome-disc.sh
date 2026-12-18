#!/usr/bin/env bash
# Gate entry for the biome disc point and area queries.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-biome-disc.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 9a36fd75a583626d6f39e832c38662a6a706fac1d47299c48dddc86092ae6dca ] || { echo "FAIL verify-biome-disc.py changed"; exit 1; }
cargo build --release --locked -q -p engine
exec python3 -I "$py"
