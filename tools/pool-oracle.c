/*
 * https://github.com/xpple/cubiomes c46948910da94c7a1cd4747ac1db78474dc1a531
 * MIT License, Copyright (c) 2020 Cubitect. Uses the inline rng.h routines
 * (including Java's rejection loop), so no cubiomes objects need linking.
 * Writes TSV of selected quad bases, scores, tiers and row-major placements.
 * Rebuild and regenerate from the repository root with Bash:
 *   C="${CUBIOMES_DIR:?Set CUBIOMES_DIR to an xpple/cubiomes c46948910d checkout}"
 *   mkdir -p out tests/fixtures/pool-join
 *   cc -O2 -I"$C" tools/pool-oracle.c -lm -o out/pool-oracle
 *   out/pool-oracle > tests/fixtures/pool-join/bases.tsv
 */
#include "rng.h"
#include <math.h>
#include <stdio.h>
#include <inttypes.h>

typedef struct { double x, z; } Point;

static Point place(uint64_t base, int x, int z, int monument)
{
    uint64_t rng;
    setSeed(&rng, base + x*341873128712ULL + z*132897987541ULL
              + (monument ? 10387313 : 14357620));
    int u = nextInt(&rng, monument ? 27 : 24);
    if (monument) u = (u + nextInt(&rng, 27)) / 2;
    int v = nextInt(&rng, monument ? 27 : 24);
    if (monument) v = (v + nextInt(&rng, 27)) / 2;
    return (Point){512*x + 16*u + 8*monument, 512*z + 16*v + 8*monument};
}

// A disk of fixed radius covering distinct points can be moved until at
// least two lie on its boundary. Try both possible centers for each pair.
static int fits(const Point p[4], double r)
{
    for (int i=0; i<4; i++) for (int j=0; j<i; j++) {
        double x = p[i].x - p[j].x, z = p[i].z - p[j].z;
        double h2 = r*r/(x*x+z*z) - 0.25;
        if (h2 < 0) continue;
        for (int sign=-1; sign<=1; sign+=2) {
            double h = sign * sqrt(h2);
            double cx = p[j].x + x/2 - z*h, cz = p[j].z + z/2 + x*h;
            int k;
            for (k=0; k<4; k++)
                if (hypot(cx-p[k].x, cz-p[k].z) > r + 1e-10) break;
            if (k == 4) return 1;
        }
    }
    return 0;
}

static void emit(uint64_t base, int monument)
{
    Point p[4];
    for (int i=0; i<4; i++) p[i] = place(base, i%2, i/2, monument);
    double lo = 0, hi = 160;
    if (!fits(p, hi)) return;
    for (int i=0; i<45; i++) {
        double mid = (lo+hi)/2;
        if (fits(p, mid)) hi = mid;
        else lo = mid;
    }
    printf("%" PRIu64 "\t%ld\t%d", base, lround(100*hi),
           monument ? (fits(p, 128) ? 3 : 2) : 0);
    for (int i=0; i<4; i++) printf("\t%.0f\t%.0f", p[i].x, p[i].z);
    puts("");
}

int main(void)
{
    puts("seed48\tscore\tmeta\tx0\tz0\tx1\tz1\tx2\tz2\tx3\tz3");
    // Input examples from the hut and monument windows, then a dense scan.
    emit(16544581, 0);
    emit(186970927609016ULL, 1);
    emit(156105864941672ULL, 1);
    emit(139354573855024ULL, 1);
    for (uint64_t s = 829ULL<<20; s < 857ULL<<20; s++) {
        Point a = place(s, 0, 0, 1), d = place(s, 1, 1, 1);
        if (hypot(a.x-d.x, a.z-d.z) <= 320) emit(s, 1);
    }
}
