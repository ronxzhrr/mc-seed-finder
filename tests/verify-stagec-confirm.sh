#!/usr/bin/env bash
# Gate entry for structure match confirmation.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
py="$(dirname "$0")/verify-stagec-confirm.py"
[ "$(shasum -a 256 < "$py" | cut -d' ' -f1)" = 5c2a70dfb99e73931087e9b46ea6c9923a3ae8b0343cfa28b7223e37c3299b90 ] || { echo "FAIL verify-stagec-confirm.py changed"; exit 1; }
exec python3 -I "$py"
