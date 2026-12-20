#!/usr/bin/env bash
# Pinned check: Python tests build expected paths with Path, not "{dir}/name",
# so they match the backslash paths the tools print on Windows.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
if grep -nE '\}/[A-Za-z0-9._-]' tests/stagec/*.py tests/control/*.py; then exit 1; fi
python3 -I -m unittest discover -s tests/stagec
