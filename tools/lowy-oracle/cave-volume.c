/* Write per-chunk air and combined water/lava counts before carving, Y -64..320.
 * Uses LowYSwampHutFinderBase 89df28b (MIT, Copyright (c) 2026 M33Galaxy,
 * SunnySlopes), normal preset. The separate biome oracle uses
 * https://github.com/xpple/cubiomes at c46948910da94c7a1cd4747ac1db78474dc1a531
 * (MIT, Copyright (c) 2020 Cubitect). This driver only links LowY.
 *
 * Rebuild and regenerate from the repo root with bash:
 *   mkdir -p out/cave-volume tests/fixtures/cave-volume
 *   src="${LOWY_ORACLE_DIR:?Set LOWY_ORACLE_DIR to a LowYSwampHutFinderBase 89df28b checkout}/src"
 *   cc -O2 -ffp-contract=off -std=c11 -include stddef.h -D_POSIX_C_SOURCE=200809L -I"$src" \
 *      -o out/cave-volume/oracle tools/lowy-oracle/cave-volume.c \
 *      "$src"/{rng,noise,structure,climate,caves,spline,terrain,column_top,density,interp_noise,aquifer,carver,phase2}.c -lm
 *   out/cave-volume/oracle > tests/fixtures/cave-volume/chunks.tsv
 */
#include <stdio.h>
#include "phase2.h"
#include "column_top.h"

static int column_top(void *terrain, int x, int z) {
    return lysh_preliminary_surface_level(terrain, x, z);
}

int main(void) {
    const long long seeds[] = {0, 123456789, -42};
    const int chunks[][2] = {
        {0, 0}, {-1, -1}, {1, -2}, {-7, 11}, {27, 49}, {-121, -37}, {936, -847}, {-543, 239}
    };
    static lysh_phase2 p;
    puts("# tools/lowy-oracle/cave-volume.c (LowY 89df28b, y=-64..320): seed cx cz air water+lava");
    for (size_t i = 0; i < sizeof(seeds) / sizeof(*seeds); ++i) {
        lysh_phase2_init(&p, (uint64_t)seeds[i], 0);
        lysh_phase2_set_column_top(&p, column_top, &p.terrain);
        if (!p.carve) return 1;
        for (size_t j = 0; j < sizeof(chunks) / sizeof(*chunks); ++j) {
            int cx = chunks[j][0], cz = chunks[j][1], air = 0, fluid = 0;
            for (int x = cx * 16; x < cx * 16 + 16; ++x)
                for (int z = cz * 16; z < cz * 16 + 16; ++z)
                    for (int y = -64; y < 320; ++y) {
                        lysh_block_state b = lysh_phase2_block_at(&p, x, y, z);
                        air += b == LYSH_BLOCK_AIR;
                        fluid += b == LYSH_BLOCK_WATER || b == LYSH_BLOCK_LAVA;
                    }
            printf("%lld\t%d\t%d\t%d\t%d\n", seeds[i], cx, cz, air, fluid);
        }
        lysh_phase2_free(&p);
    }
    return fflush(stdout) || ferror(stdout);
}
