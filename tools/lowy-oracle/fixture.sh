#!/bin/sh
# Oracle phase-1 verdicts for every hut origin of the phase1.jsonl fixture.
#   sh tools/lowy-oracle/fixture.sh <verdict-binary> <max_height>
set -eu
cut -d, -f1-3 "$(dirname "$0")/../../crates/lowy/tests/fixtures/phase1.jsonl" \
  | tr -d '[' | tr , ' ' | "$1" "$2"
