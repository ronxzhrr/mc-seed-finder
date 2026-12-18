/*
 * https://github.com/xpple/cubiomes c46948910da94c7a1cd4747ac1db78474dc1a531
 * MIT License, Copyright (c) 2020 Cubitect.
 * Supplement monument/viability.tsv with the four centers and biome checks
 * for two pool-join/bases.tsv quads, first bare and then the first viable
 * sister of each. With "huts", write the biome at each footprint origin's
 * chunk center at y=319, in the input order.
 * Rebuild and regenerate from the repository root with Bash:
 *   C="${CUBIOMES_DIR:?Set CUBIOMES_DIR to an xpple/cubiomes c46948910d checkout}"
 *   mkdir -p out tests/fixtures/god-seed-features
 *   cc -O2 -w -ffunction-sections -Wl,--gc-sections -I"$C" -o out/features-oracle tools/god-seed-features-oracle.c "$C"/{finders,generator,layers,biomenoise,biomes,noise,util,carver,terrainnoise,quadbase,sin,xrms}.c -lm
 *   out/features-oracle > tests/fixtures/god-seed-features/monuments.tsv
 *   out/features-oracle huts < crates/lowy/tests/fixtures/footprints.txt > tests/fixtures/god-seed-features/huts.tsv
 */
#include "finders.h"
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv)
{
    Generator g;
    if (argc == 2 && !strcmp(argv[1], "huts")) {
        setupGenerator(&g, MC_1_21_4, 0);
        char line[1024];
        puts("# seed x z biome (tools/god-seed-features-oracle.c huts)");
        while (fgets(line, sizeof line, stdin)) {
            long long seed;
            int x, z;
            if (sscanf(line, "%lld%d%d", &seed, &x, &z) != 3) return 1;
            applySeed(&g, DIM_OVERWORLD, seed);
            int biome = getBiomeAt(&g, 4, x/4+2, 79, z/4+2);
            printf("%lld\t%d\t%d\t%d\n", seed, x, z, biome);
        }
        return 0;
    }
    if (argc != 1) return 1;
    setupGenerator(&g, MC_1_21_1, 0);
    puts("# seed rx rz x z center deep viable (tools/god-seed-features-oracle.c)");
    const uint64_t bases[] = {139354573855024ULL, 156105864941672ULL};
    for (int b = 0; b < 2; b++) {
        for (uint64_t u = 0; u < 65536; u++) {
            uint64_t seed = bases[b] | (u << 48);
            applySeed(&g, DIM_OVERWORLD, seed);
            Pos p[4];
            int ok[4], all = 1;
            for (int i = 0; i < 4; i++) {
                if (!getStructurePos(Monument, MC_1_21_1, seed, i%2, i/2, &p[i])) return 1;
                ok[i] = isViableStructurePos(Monument, &g, p[i].x, p[i].z, 0);
                all &= ok[i] != 0;
            }
            if (u && !all) continue;
            for (int i = 0; i < 4; i++) {
                int x = p[i].x + 8, z = p[i].z + 8;
                int biome = getBiomeAt(&g, 4, x>>2, 36>>2, z>>2);
                printf("%lld\t%d\t%d\t%d\t%d\t%d\t%d\t%d\n", (long long)seed,
                       i%2, i/2, x, z, biome, isDeepOcean(biome), ok[i]);
            }
            if (all) break;
        }
    }
}
