#!/bin/sh
# Build the phase-1 verdict driver against a LowYSwampHutFinderBase checkout
# (github.com/M33Galaxy/LowYSwampHutFinderBase, MIT, commit 89df28b).
# Bit-exact results need -ffp-contract=off (oracle CMakeLists.txt).
# rng.h uses size_t without including stddef.h, hence -include.
#
#   sh tools/lowy-oracle/build.sh <oracle-checkout> <out-binary>
#   LOWY_ORACLE_DIR=/path/to/LowYSwampHutFinderBase sh tools/lowy-oracle/build.sh <out-binary>
#   sh tools/lowy-oracle/fixture.sh <out-binary> -40 > crates/lowy/tests/fixtures/verdicts-40.txt
set -eu
if [ "$#" -eq 2 ]; then
    oracle_dir="$1"
    out="$2"
elif [ "$#" -eq 1 ] && [ -n "${LOWY_ORACLE_DIR:-}" ]; then
    oracle_dir="$LOWY_ORACLE_DIR"
    out="$1"
else
    echo "usage: sh $0 <lowy-oracle-dir> <out-binary>" >&2
    echo "   or: LOWY_ORACLE_DIR=<lowy-oracle-dir> sh $0 <out-binary>" >&2
    exit 2
fi
src="$oracle_dir/src"
cc -O2 -ffp-contract=off -std=c11 -include stddef.h -I"$src" -o "$out" "$(dirname "$0")/verdict.c" \
  "$src/rng.c" "$src/noise.c" "$src/climate.c" "$src/caves.c" "$src/phase1.c" -lm
