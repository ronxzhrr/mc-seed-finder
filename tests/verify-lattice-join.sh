#!/usr/bin/env bash
# Gate entry for the lattice join of structure base pools.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-lattice-join.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 03a7b9e1bb7ce3622a1b066152e03597dcfe35083fcca1e5974eafd18b1be01c ] || { echo "FAIL verify-lattice-join.py changed"; exit 1; }
cargo build --release --locked -q -p engine
exec python3 -I "$py"
