/* Generate blocks.tsv, heights.tsv, strip.tsv and noises.tsv from LowYSwampHutFinderBase
 * 89df28b (MIT, Copyright (c) 2026 M33Galaxy, SunnySlopes), normal preset.
 * The separate biome oracle uses https://github.com/xpple/cubiomes at
 * c46948910da94c7a1cd4747ac1db78474dc1a531 (MIT, Copyright (c) 2020 Cubitect).
 * These queries use only LowY.
 *
 * From the repo root:
 *   mkdir -p out
 *   sh tools/lowy-oracle/build-blocks.sh "${LOWY_ORACLE_DIR:?Set LOWY_ORACLE_DIR to a LowYSwampHutFinderBase 89df28b checkout}" out/blocks
 *   out/blocks blocks > crates/lowy/tests/fixtures/blocks.tsv
 *   out/blocks heights > crates/lowy/tests/fixtures/heights.tsv
 *   out/blocks strip > crates/lowy/tests/fixtures/strip.tsv
 *   out/blocks noises > crates/lowy/tests/fixtures/noises.tsv
 */
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include "phase2.h"
#include "noise.h"
#include "column_top.h"

/* Same aquifer callback as lysh_search_ctx_init in eval.c. */
static int column_top(void *terrain, int x, int z) {
    return lysh_preliminary_surface_level(terrain, x, z);
}

static uint32_t state = 0x41b30c2d;

static int draw(int range) {
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    return (int)(state % range);
}

static void init_terrain(lysh_phase2 *p, long long seed) {
    lysh_phase2_init(p, (uint64_t)seed, 0);
    lysh_phase2_set_column_top(p, column_top, &p->terrain);
    if (!p->carve) exit(EXIT_FAILURE);
}

static void strip(long long seed) {
    static lysh_phase2 p;
    const int ys[] = {-64, -40, 0, 62, 63, 100};
    const int bounds[][2] = {{-18, -14}, {-2, 1}};
    init_terrain(&p, seed);
    for (size_t i = 0; i < sizeof(bounds) / sizeof(*bounds); ++i) {
        int lo = bounds[i][0], hi = bounds[i][1];
        for (int x = lo; x <= hi; ++x) {
            for (int z = lo; z <= hi; ++z) {
                int height = lysh_phase2_height(&p, x, z);
                int pre = lysh_phase2_height_pre_carver(&p, x, z);
                for (size_t j = 0; j < sizeof(ys) / sizeof(*ys); ++j) {
                    int y = ys[j];
                    printf("%lld\t%d\t%d\t%d\t%d\t%d\t%d\n", seed, x, z, y,
                           lysh_phase2_block_at(&p, x, y, z), height, pre);
                }
            }
        }
    }
    lysh_phase2_free(&p);
}

static void terrain(long long seed, int blocks) {
    static lysh_phase2 p;
    init_terrain(&p, seed);
    for (int i = 0; i < (blocks ? 4096 : 1024); ++i) {
        int x = draw(40001) - 20000;
        int z = draw(40001) - 20000;
        if (blocks) {
            int y = draw(384) - 64;
            printf("%lld\t%d\t%d\t%d\t%d\n", seed, x, y, z,
                   lysh_phase2_block_at(&p, x, y, z));
        } else {
            int height = lysh_phase2_height(&p, x, z);
            int pre = lysh_phase2_height_pre_carver(&p, x, z);
            printf("%lld\t%d\t%d\t%d\t%d\n", seed, x, z, height, pre);
        }
    }
    lysh_phase2_free(&p);
}

static void noises(long long seed) {
    const char *ids[] = {"minecraft:calcite", "minecraft:surface",
                         "minecraft:ore_veininess", "minecraft:ore_vein_a",
                         "minecraft:ore_vein_b", "minecraft:ore_gap"};
    for (size_t i = 0; i < sizeof(ids) / sizeof(*ids); ++i) {
        lysh_dblnoise noise;
        lysh_dblnoise_from_seed_id(&noise, (uint64_t)seed, ids[i]);
        /* Equal samples per seed and id to keep the TSV below 1 MB. */
        for (int j = 0; j < 1500; ++j) {
            int x = draw(40001) - 20000;
            int y = draw(384) - 64;
            int z = draw(40001) - 20000;
            printf("%lld\t%s\t%d\t%d\t%d\t%.17g\n", seed,
                   ids[i] + strlen("minecraft:"), x, y, z,
                   lysh_dblnoise_sample(&noise, x, y, z));
        }
    }
}

int main(int argc, char **argv) {
    if (argc != 2) return 1;
    if (!strcmp(argv[1], "noises")) {
        puts("# tools/lowy-oracle/blocks.c noises (LowY 89df28b): seed id x y z value");
        noises(0);
        noises(123456789);
    } else if (!strcmp(argv[1], "strip")) {
        puts("# tools/lowy-oracle/blocks.c strip (LowY 89df28b): seed x z y block height height_pre_carver");
        /* Both squares vary by column, and carving changes five heights. */
        strip(451);
    } else {
        int blocks = !strcmp(argv[1], "blocks");
        if (!blocks && strcmp(argv[1], "heights")) return 1;
        printf("# tools/lowy-oracle/blocks.c %s (LowY 89df28b): seed x %s\n", argv[1],
               blocks ? "y z block (0 solid, 1 air, 2 water, 3 lava)" : "z height height_pre_carver");
        terrain(0, blocks);
        terrain(123456789, blocks);
        terrain(-42, blocks);
    }
    return fflush(stdout) || ferror(stdout);
}
