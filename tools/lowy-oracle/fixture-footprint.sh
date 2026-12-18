#!/bin/sh
# sh tools/lowy-oracle/fixture-footprint.sh <footprint-binary> > crates/lowy/tests/fixtures/footprints.txt
# Keep all phase-1 passes at -40, plus 35 early rejects per seed for
# ordinary terrain. The first two additional origins are lysh-cli scan
# hits. The next 36 are placements screened for deep caves without biome
# filtering. The next pair are fully wet with maximum pre-carver heights
# 64 and 65. Carving would change 27 columns in the first and changes
# 8 in the second. The final two are crossed by canyons: removing canyon
# carving changes 55 and 16 of their columns. Fixed inputs avoid
# repeating a world scan.
set -eu
{
    awk '$4 == 10 || n[$1]++ < 35 { print $1, $2, $3 }' \
        "$(dirname "$0")/../../crates/lowy/tests/fixtures/verdicts-40.txt"
    cat <<'HUTS'
-143551518615525778 12008512 -681920
42 -4313008 3066192
0 -5079872 9045264
0 -5061840 -1217264
0 -4973408 -10103440
0 -4634288 -1337120
0 -4578784 4478464
0 -4466544 -6643536
0 -4322576 7543920
0 -4227904 9700640
0 -3969312 8060272
0 -3921040 -9564832
0 -3837200 -3245232
0 -3793216 -191792
42 -5031216 -1183408
42 -4987360 2314992
42 -4976336 -3312112
42 -4940032 3729920
42 -4924672 10186880
42 -4786096 4266288
42 -4617920 1482048
42 -4531056 5741168
42 -4474272 -4818400
42 -4233184 5626192
42 -4199152 6232368
42 -4169552 -5203824
-1 -5104080 -606560
-1 -5101504 9824000
-1 -5071296 9020448
-1 -4819328 928576
-1 -4801888 -1649968
-1 -4503456 -6415280
-1 -4469472 -8340640
-1 -4367024 5576896
-1 -4340048 -2629072
-1 -4226784 6594416
-1 -4205024 -9998672
-1 -4160832 3992576
0 -5039872 29993296
0 -5082064 29993056
0 9888 9504
0 -5344 2704
HUTS
} | "$1"
