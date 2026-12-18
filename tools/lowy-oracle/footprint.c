/* LowYSwampHutFinderBase 89df28b (MIT). Read seed x z lines. Emit those
 * fields, direction, 63 heights (z varies fastest), wet count and the
 * height/flood verdict at -40. Deliberately exclude biome eligibility. */
#include <stdio.h>
#include "eval.h"

int main(void) {
    static lysh_search_ctx ctx;
    lysh_phase1_opts opts = {0};
    opts.pre_26_2 = 1;
    long long seed, last = 0;
    int x, z, have = 0;
    while (scanf("%lld %d %d", &seed, &x, &z) == 3) {
        if (!have || last != seed) {
            if (have) lysh_search_ctx_free(&ctx);
            lysh_search_ctx_init(&ctx, (uint64_t)seed, &opts, -40);
            last = seed;
            have = 1;
        }
        lysh_hut_result r = lysh_eval_hut(&ctx, x, z, -40);
        /* Recover the individual heights behind eval.c's sum. */
        int heights[63], skip = r.flooded;
        for (int i = 0; skip && i < 63; ++i) {
            heights[i] = lysh_phase2_height_pre_carver(&ctx.p2, x + i/r.size_z, z + i%r.size_z);
            if (heights[i] > 64) skip = 0;
        }
        int sum = 0;
        for (int i = 0; i < 63; ++i) {
            if (!skip) heights[i] = lysh_phase2_height(&ctx.p2, x + i/r.size_z, z + i%r.size_z);
            sum += heights[i];
        }
        if (sum != r.sum_h || sum / 63 != r.avg_y) {
            fprintf(stderr, "inconsistent footprint for %lld %d %d\n", seed, x, z);
            return 1;
        }
        printf("%lld %d %d %d", seed, x, z, r.dir);
        for (int i = 0; i < 63; ++i) printf(" %d", heights[i]);
        printf(" %d %d\n", r.wet_columns, r.avg_y <= -40 && !r.flooded);
    }
    if (have) lysh_search_ctx_free(&ctx);
    return !feof(stdin) || ferror(stdin) || ferror(stdout);
}
