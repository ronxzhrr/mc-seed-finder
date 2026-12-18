#!/usr/bin/env bash
set -euo pipefail

cargo test --locked --release -p mc-seed-finder --test presets_and_scout_all

echo "PASS presets and scout all CLI ergonomics"
