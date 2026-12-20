#!/usr/bin/env bash
# The control panel's L0 → L4 pool pipeline and short-circuit direct scan.
set -euo pipefail
test -f tools/control/pipeline.py
test -f tests/control/test_pipeline.py
bash tests/verify-control.sh
