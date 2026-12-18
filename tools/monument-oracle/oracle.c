// Fixture generator for ocean monument biome viability (Java 1.21.1).
// Built against https://github.com/xpple/cubiomes (MIT, Copyright (c) 2020 Cubitect).
// For each seed and each region (rx, rz) in -R..R-1, prints one TSV row
// (the extra seeds print deep centers only):
//   seed rx rz x z center deep viable
// x, z = block center (chunk*16+8); center = biome id at (x>>2, 36>>2, z>>2);
// deep = isDeepOcean(center); viable = isViableStructurePos(Monument, ...).
#include "finders.h"
#include "generator.h"
#include <stdio.h>

static const long long SEEDS[] = {
    0, 1, 42, -1, 123456789, -4172144997902289642LL, 140737488355328LL,
    9223372036854775807LL, -143551518615525778LL, 20261216,
};
// Seeds past FULL are 1..EXTRA scaled by a large odd constant.
enum { FULL = sizeof SEEDS / sizeof *SEEDS, EXTRA = 60 };

int main(void) {
    const int R = 12;
    Generator g;
    setupGenerator(&g, MC_1_21_1, 0);
    printf("seed\trx\trz\tx\tz\tcenter\tdeep\tviable\n");
    for (size_t s = 0; s < FULL + EXTRA; s++) {
        uint64_t seed = s < FULL ? (uint64_t)SEEDS[s] : (s - FULL + 1) * 0x9E3779B97F4A7C15ULL;
        applySeed(&g, DIM_OVERWORLD, seed);
        for (int rx = -R; rx < R; rx++) {
            for (int rz = -R; rz < R; rz++) {
                Pos p;
                if (!getStructurePos(Monument, MC_1_21_1, seed, rx, rz, &p)) continue;
                int x = p.x + 8, z = p.z + 8;
                int center = getBiomeAt(&g, 4, x >> 2, 36 >> 2, z >> 2);
                // Extra seeds only add deep centers, where the area check decides.
                if (s >= FULL && !isDeepOcean(center)) continue;
                int viable = isViableStructurePos(Monument, &g, p.x, p.z, 0);
                printf("%lld\t%d\t%d\t%d\t%d\t%d\t%d\t%d\n", (long long)seed, rx, rz, x, z,
                       center, isDeepOcean(center), viable);
            }
        }
    }
    return 0;
}
