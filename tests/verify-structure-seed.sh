#!/usr/bin/env bash
# Gate entry for plans/2026-12-15-structure-seed-search.feature (@S1-@S6): verify-gate runs scripts with bash.
# The checks live in verify-structure-seed.py; its hash is fixed here, so pinning this file pins both.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-structure-seed.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = ab6d71641b29edba2382e0204c823ea6963477da803167d9768bd71901b85d15 ] || { echo "FAIL verify-structure-seed.py changed"; exit 1; }
cargo build --release --locked -q -p mc-seed-finder
exec python3 -I "$py"
