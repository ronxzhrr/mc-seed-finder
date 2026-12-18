#!/usr/bin/env bash
set -euo pipefail
test -f tests/control/test_control.py
test -f tools/control/panel.py
cargo build --release --locked
python3 -I -m unittest discover -s tests/control -v
