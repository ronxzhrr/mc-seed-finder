/* Write exact calcite, stony peaks and stride-four calcite counts for three
 * 64x64 windows. The surface rule is unverified. The pieces come from
 * LowYSwampHutFinderBase 89df28b (MIT, Copyright (c) 2026 M33Galaxy,
 * SunnySlopes), normal preset, and https://github.com/xpple/cubiomes
 * c46948910da94c7a1cd4747ac1db78474dc1a531 (MIT, Copyright (c) 2020 Cubitect).
 *
 * Rebuild and regenerate from the repo root with bash on Linux:
 *   mkdir -p out/calcite tests/fixtures/calcite
 *   L="${LOWY_ORACLE_DIR:?Set LOWY_ORACLE_DIR to a LowYSwampHutFinderBase 89df28b checkout}/src"
 *   C="${CUBIOMES_DIR:?Set CUBIOMES_DIR to an xpple/cubiomes c46948910d checkout}"
 *   cc -O2 -w -ffp-contract=off -ffunction-sections -fdata-sections -Wl,--gc-sections -include stddef.h -I"$L" -I"$C" \
 *       -o out/calcite/oracle tools/lowy-oracle/calcite.c \
 *       "$L"/{rng,noise,structure,climate,caves,spline,terrain,column_top,density,interp_noise,aquifer,carver,phase2}.c \
 *       "$C"/{generator,layers,biomenoise,biomes,noise}.c -lm
 *   out/calcite/oracle > tests/fixtures/calcite/windows.tsv
 */
#include <math.h>
#include <stdio.h>
#include "phase2.h"
#include "column_top.h"
#include "noise.h"
#include "generator.h"

static int column_top(void *terrain, int x, int z) {
    return lysh_preliminary_surface_level(terrain, x, z);
}

static void recount(long long seed, int x0, int z0) {
    static lysh_phase2 p;
    static Generator g;
    lysh_dblnoise noise;
    lysh_phase2_init(&p, seed, 0);
    lysh_phase2_set_column_top(&p, column_top, &p.terrain);
    lysh_dblnoise_from_seed_id(&noise, seed, "minecraft:calcite");
    setupGenerator(&g, MC_1_21_4, 0);
    applySeed(&g, DIM_OVERWORLD, seed);

    int peaks = 0, columns = 0, coarse = 0;
    for (int x = x0; x < x0 + 64; ++x) {
        for (int z = z0; z < z0 + 64; ++z) {
            int h = lysh_phase2_height_pre_carver(&p, x, z) - 1;
            while (h >= -64 && lysh_phase2_block_at(&p, x, h, z) != LYSH_BLOCK_NULL)
                --h;
            if (h < -64 || getBiomeAt(&g, 4, x >> 2, h >> 2, z >> 2) != stony_peaks)
                continue;
            ++peaks;
            if (fabs(lysh_dblnoise_sample(&noise, x, 0, z)) <= 0.0125) {
                ++columns;
                coarse += (x % 4 == 0 && z % 4 == 0);
            }
        }
    }
    lysh_phase2_free(&p);
    printf("%lld\t%d\t%d\t%d\t%d\t%d\n", seed, x0, z0, columns, peaks, coarse);
}

int main(void) {
    puts("# tools/lowy-oracle/calcite.c MC_1_21_4 64x64: seed x z columns stony_peaks coarse");
    recount(0, 1280, 2432);
    recount(1, -2944, -192);
    recount(2, -1408, 2880);
    return fflush(stdout) || ferror(stdout);
}
