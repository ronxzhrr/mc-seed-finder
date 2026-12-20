#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
test -f tools/control/seedmap.py
python3 -I -m unittest discover -s tests/control -p test_seedmap.py -v
