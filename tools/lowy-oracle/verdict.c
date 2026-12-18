/* Phase-1 verdicts from LowYSwampHutFinderBase 89df28b (MIT) for the lowy tests.
 *
 * Reads "seed x z" lines on stdin, prints "seed x z reject" per line, where
 * reject is the oracle's LYSH_P1_* code (10 = accept). Version 1.19.x~26.1,
 * normal preset. Build and usage: tools/lowy-oracle/build.sh.
 */
#include <stdio.h>
#include <stdlib.h>

#include "phase1.h"

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "usage: verdict <max_height> < huts\n");
        return 2;
    }
    int max_height = atoi(argv[1]);
    if (max_height < -50 || max_height > -40) {
        fprintf(stderr, "max_height must be in -50..-40 (lowy MAX_HEIGHTS)\n");
        return 2;
    }
    lysh_phase1_opts opts = {0};
    opts.pre_26_2 = 1;
    static lysh_phase1 p;
    long long seed, last = 0;
    int x, z, have = 0;
    while (scanf("%lld %d %d", &seed, &x, &z) == 3) {
        if (!have || seed != last) {
            lysh_phase1_init(&p, (uint64_t)seed, &opts);
            last = seed;
            have = 1;
        }
        lysh_phase1_result r;
        lysh_phase1_check_ex(&p, &opts, x, z, max_height, &r, NULL);
        printf("%lld %d %d %d\n", seed, x, z, r.reject);
    }
    return 0;
}
