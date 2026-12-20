#!/usr/bin/env bash
# Gate entry for the seed map layer helpers in the control panel (pure seedmap.py, no Tk needed).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
python3 -I -c 'import sys; sys.path.insert(0, "tools/control"); import seedmap; seedmap.FORTRESS_GROUPS; seedmap.hidden_layers; seedmap.circle_box'
python3 -I -m unittest discover -s tests/control -p test_seedmap.py -v
