#!/usr/bin/env bash
set -euo pipefail
# Require both suites, even when discover would accept an empty suite.
test -f tests/stagec/test_interiors.py
grep -q '^fn trial_rank_uses_effective_towers_only_after_complete_analysis' crates/cli/tests/rank.rs
bash tests/verify-interiors.sh
