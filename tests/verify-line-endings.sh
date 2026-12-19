#!/usr/bin/env bash
# Pinned check: a Windows checkout gets LF fixtures (tests split them on "\n") and CRLF batch files.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
test "$(git check-attr eol -- tests/fixtures/biome-disc/disc.tsv)" = "tests/fixtures/biome-disc/disc.tsv: eol: lf"
test "$(git check-attr eol -- crates/engine/src/biome_disc.rs)" = "crates/engine/src/biome_disc.rs: eol: lf"
test "$(git check-attr eol -- tools/control/build-windows.cmd)" = "tools/control/build-windows.cmd: eol: crlf"
test -z "$(git ls-files --eol | awk '$1 != "i/lf" && $1 != "i/-text" && $1 != "i/none"')"
echo "PASS line endings"
