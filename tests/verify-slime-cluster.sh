#!/usr/bin/env bash
# Gate entry for slime chunk coverage.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-slime-cluster.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 0d4a7013c44cc7dda324ce00665c09255cd91d6ff33b13538d17e702136c8dac ] || { echo "FAIL verify-slime-cluster.py changed"; exit 1; }
exec python3 -I "$py"
