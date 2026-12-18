#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
python3 -I -m unittest discover -s tests/stagec -p 'test_interiors.py' -v
cargo test --locked -p mc-seed-finder --test rank
