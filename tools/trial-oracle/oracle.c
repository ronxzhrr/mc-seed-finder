// https://github.com/xpple/cubiomes c46948910da94c7a1cd4747ac1db78474dc1a531
// MIT, Copyright (c) 2020 Cubitect. From the workspace root (Linux, bash):
// C="${CUBIOMES_DIR:?Set CUBIOMES_DIR to an xpple/cubiomes c46948910d checkout}"
// mkdir -p out tests/fixtures/trial
// cc -O2 -ffp-contract=off -w -ffunction-sections -fdata-sections -Wl,--gc-sections -I"$C" -o out/trial-oracle tools/trial-oracle/oracle.c "$C"/{finders,generator,layers,biomenoise,biomes,noise,util,carver,terrainnoise,quadbase,sin,xrms}.c -lm
// out/trial-oracle positions > tests/fixtures/trial/positions.tsv
// out/trial-oracle quads 260 > tests/fixtures/trial/quads.tsv
// Writes chunk origins and viability, or every fitting window for seeds 0..255.
#include "finders.h"
#include <assert.h>
#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static Pos position(Generator *g, int rx, int rz) {
    // Vanilla LINEAR spread retries rejected draws. getFeaturePos skips them.
    StructureConfig config;
    if (!getStructureConfig(Trial_Chambers, g->mc, &config)) abort();
    uint64_t seed;
    setSeed(&seed, g->seed + rx*341873128712ULL + rz*132897987541ULL + config.salt);
    Pos p;
    p.x = (rx * config.regionSize + nextInt(&seed, config.chunkRange)) * 16;
    p.z = (rz * config.regionSize + nextInt(&seed, config.chunkRange)) * 16;
    return p;
}

static int viable(Generator *g, Pos p) {
    return !!isViableStructurePos(Trial_Chambers, g, p.x, p.z, 0);
}

static void positions(void) {
    const int versions[] = {MC_1_21_1, MC_1_21_4, MC_26_4};
    const char *names[] = {"1.21.1", "1.21.4", "26.4"};
    // The extra two seeds put INT_MAX on the first or second draw at (0,0).
    const int64_t seeds[] = {0, 123456789, -4172144997902289642LL,
                             142379893508074LL, 147114960246993LL};
    puts("# tools/trial-oracle/oracle.c positions: version seed rx rz x z viable");
    Generator g;
    for (int v = 0; v < 3; v++) {
        setupGenerator(&g, versions[v], 0);
        for (int s = 0; s < 5; s++) {
            applySeed(&g, DIM_OVERWORLD, seeds[s]);
            int n = s < 3 ? 6 : 0;
            for (int x = -n; x <= n; x++) for (int z = -n; z <= n; z++) {
                Pos p = position(&g, x, z);
                printf("%s\t%" PRId64 "\t%d\t%d\t%d\t%d\t%d\n",
                       names[v], seeds[s], x, z, p.x, p.z, viable(&g, p));
            }
        }
    }
}

typedef struct { double x, z, r; } Circle;
static double norm(Pos p) { return p.x*p.x + p.z*p.z; }

// Enumerate boundary sets independently, using absolute-coordinate determinants.
static Circle enclosing(const Pos p[4]) {
    Circle best = {0, 0, INFINITY};
    for (int i = 0; i < 4; i++) for (int j = i+1; j < 4; j++) {
        Pos a = p[i], b = p[j];
        for (int k = j; k < 4; k++) {
            double x = (a.x+b.x)/2., z = (a.z+b.z)/2.;
            if (k != j) {
                Pos c = p[k];
                double d = 2.*(a.x*(b.z-c.z) + b.x*(c.z-a.z) + c.x*(a.z-b.z));
                if (!d) continue;
                x = (norm(a)*(b.z-c.z)+norm(b)*(c.z-a.z)+norm(c)*(a.z-b.z))/d;
                z = (norm(a)*(c.x-b.x)+norm(b)*(a.x-c.x)+norm(c)*(b.x-a.x))/d;
            }
            double r = 0;
            for (int l = 0; l < 4; l++) r = fmax(r, hypot(p[l].x-x, p[l].z-z));
            if (r < best.r) best = (Circle){x, z, r};
        }
    }
    return best;
}

static void quads(int limit) {
    printf("# tools/trial-oracle/oracle.c quads %d: 1.21.4 [-2176,2175]^2; seed wx wz radius cx cz viable x0 z0 ... x3 z3\n", limit);
    Generator g;
    setupGenerator(&g, MC_1_21_4, 0);
    for (int s = 0; s <= 255; s++) {
        applySeed(&g, DIM_OVERWORLD, s);
        for (int x = -4; x < 3; x++) for (int z = -4; z < 3; z++) {
            Pos p[] = {position(&g,x,z), position(&g,x+1,z),
                       position(&g,x,z+1), position(&g,x+1,z+1)};
            Circle c = enclosing(p);
            if (c.r > limit) continue;
            int ok = 1;
            for (int i = 0; i < 4; i++) ok &= viable(&g, p[i]);
            printf("%d\t%d\t%d\t%.17g\t%.17g\t%.17g\t%d", s,x,z,c.r,c.x,c.z,ok);
            for (int i = 0; i < 4; i++) printf("\t%d\t%d", p[i].x, p[i].z);
            putchar('\n');
        }
    }
}

int main(int argc, char **argv) {
    if (argc == 2 && !strcmp(argv[1], "positions")) positions();
    else if (argc == 3 && !strcmp(argv[1], "quads")) quads(atoi(argv[2]));
    else return 1;
    return ferror(stdout);
}
