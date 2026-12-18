#!/bin/sh
# sh tools/lowy-oracle/build-footprint.sh <oracle-checkout at 89df28b> <out-binary>
# or: LOWY_ORACLE_DIR=<oracle-checkout> sh tools/lowy-oracle/build-footprint.sh <out-binary>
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
driver="$(dirname "$0")/footprint.c"
set --
for unit in rng noise structure climate caves phase1 biome spline terrain column_top \
            density interp_noise aquifer carver phase2 eval search; do
    set -- "$@" "$src/$unit.c"
done
cc -O2 -ffp-contract=off -std=c11 -include stddef.h -D_POSIX_C_SOURCE=200809L \
   -I"$src" -o "$out" "$driver" "$@" -pthread -lm
