#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
test -f tools/control/seedmap.py
python3 -I -m unittest discover -s tests/control -p test_seedmap.py -v
