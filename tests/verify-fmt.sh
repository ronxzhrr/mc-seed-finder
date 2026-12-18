#!/usr/bin/env bash
# Gate entry: the workspace is rustfmt-clean.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo fmt --all --check
