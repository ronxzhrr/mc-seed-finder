// Nether fortress fixtures for https://github.com/xpple/cubiomes
// c46948910da94c7a1cd4747ac1db78474dc1a531. MIT notice below.
// From the worktree root, with C pointing to that read-only checkout:
//   mkdir -p out
//   sed 's/return count;/extern uint64_t final_rng; final_rng = rng; return count;/' "$C/features/fortress.c" > out/fortress-rng.c
//   cc -O2 -ffp-contract=off -w -ffunction-sections -fdata-sections -Wl,--gc-sections -I"$C" -I"$C/features" -o out/fortress-oracle tools/fortress-oracle/oracle.c out/fortress-rng.c "$C"/{finders,generator,layers,biomenoise,biomes,noise,util,carver,terrainnoise,quadbase,sin,xrms}.c -lm
//   out/fortress-oracle tests/fixtures/fortress
// Writes fortress, pieces, pieces-negative, heights, clear, nether, search,
// variants and ranked TSVs. The build exposes the last RNG state without
// changing generation. Only the post-generation shift models vanilla directly.
/*
MIT License

Copyright (c) 2020 Cubitect

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/
#include "features/fortress.h"
#include "generator.h"
#include "util.h"
#include <stdio.h>
#include <stdlib.h>

uint64_t final_rng;
typedef struct { const char *name; int mc; } Ver;
// splitmix64, fixed so the point list is reproducible
static uint64_t sm = 0x9E3779B97F4A7C15ULL;
static uint64_t sm_next(void) {
    uint64_t z = (sm += 0x9E3779B97F4A7C15ULL);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
    return z ^ (z >> 31);
}
static int range(int lo, int hi) { return lo + (int)(sm_next() % (uint64_t)(hi - lo + 1)); }
// Fortress fixtures: regions rx, rz in -3..=2 (27 chunks each) for these versions and seeds.
static const Ver FVERS[] = {{"1.20", MC_1_20}, {"1.21.4", MC_1_21_4}, {"26.4", MC_26_4}};
static const uint64_t FSEEDS[] = {0, 123456789, (uint64_t)-4172144997902289642LL};
#define NFV (sizeof(FVERS) / sizeof(*FVERS))
#define NFS (sizeof(FSEEDS) / sizeof(*FSEEDS))
#define FREG_LO (-3)
#define FREG_HI 2
#define SEARCH_SEEDS 16 // tests/specs/fortress-only.toml: range = [0, 16), end exclusive
#define PIECE_MAX 4096
static Piece fpieces[PIECE_MAX];

static FILE *open_tsv(const char *dir, const char *name, const char *header) {
    char path[1024];
    snprintf(path, sizeof path, "%s/%s", dir, name);
    FILE *f = fopen(path, "w");
    if (!f) { perror(path); exit(1); }
    fputs(header, f);
    return f;
}

// Fills fpieces with the fortress at p and returns the piece count.
static int fortress_pieces(int mc, uint64_t seed, Pos p) {
    int n = getFortressPieces(fpieces, PIECE_MAX, mc, seed, p.x >> 4, p.z >> 4);
    if (n >= PIECE_MAX) { fprintf(stderr, "piece buffer full\n"); exit(1); }
    return n;
}

static int shift_y(int n) {
    int lo = fpieces[0].bb0.y, hi = fpieces[0].bb1.y;
    for (int i = 1; i < n; i++) {
        if (fpieces[i].bb0.y < lo) lo = fpieces[i].bb0.y;
        if (fpieces[i].bb1.y > hi) hi = fpieces[i].bb1.y;
    }
    int span = 70 - 48 + 1 - (hi - lo + 1);
    return 48 + (span > 1 ? nextInt(&final_rng, span) : 0) - lo;
}

static int crossroads(Piece *p) {
    return p->type == FORTRESS_START || p->type == BRIDGE_CROSSING;
}

static int clear(const Generator *g, Piece *p, int radius) {
    int x = (p->bb0.x + p->bb1.x) >> 1, z = (p->bb0.z + p->bb1.z) >> 1;
    for (int qx = (x - radius) >> 2; qx <= (x + radius) >> 2; qx++)
        for (int qz = (z - radius) >> 2; qz <= (z + radius) >> 2; qz++)
            if (getBiomeAt(g, 4, qx, 0, qz) != soul_sand_valley) return 0;
    return 1;
}

static int count(int n, const Generator *g, int radius) {
    int score = 0;
    for (int i = 0; i < n; i++)
        if (crossroads(&fpieces[i]) && (!g || clear(g, &fpieces[i], radius))) score++;
    return score;
}

static void extra_cases(const char *dir) {
    FILE *fv = open_tsv(dir, "variants.tsv", "seed\trx\trz\tx\tz\trotation\tstart\told\tfortress\n");
    FILE *fr = open_tsv(dir, "ranked.tsv", "seed\tcrossroads\n");
    const int mc = MC_1_21_4;
    int changed = 0;
    Generator g;
    setupGenerator(&g, mc, 0);
    for (int seed = 1; seed <= 128; seed++) {
        applySeed(&g, DIM_NETHER, seed);
        for (int rx = FREG_LO; rx <= FREG_HI; rx++)
            for (int rz = FREG_LO; rz <= FREG_HI; rz++) {
                Pos p;
                getStructurePos(Fortress, mc, seed, rx, rz, &p);
                int viable = isViableStructurePos(Fortress, &g, p.x, p.z, 0);
                if (viable && rx == 0 && rz == 0) {
                    // One region, hence no joins. Radius zero, minimum one.
                    int score = count(fortress_pieces(mc, seed, p), &g, 0);
                    if (score) fprintf(fr, "%d\t%d\n", seed, score);
                }
                if (!getStructurePos(Bastion, mc, seed, rx, rz, &p)) continue;
                StructureVariant sv;
                getVariant(&sv, Bastion, mc, seed, p.x, p.z, -1);
                int qx = p.x / 4 + (sv.rotation == 1 || sv.rotation == 2 ? -2 : 2);
                int qz = p.z / 4 + (sv.rotation >= 2 ? -2 : 2);
                int old = getBiomeAt(&g, 4, qx, 8, qz) == basalt_deltas;
                changed += old != viable;
                fprintf(fv, "%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\n",
                        seed, rx, rz, p.x, p.z, sv.rotation, sv.start, old, viable);
            }
    }
    fprintf(stderr, "%d changed bastion rolls\n", changed);
    if (changed < 20) exit(1);
    fclose(fv);
    fclose(fr);
}

int main(int argc, char **argv) {
    if (argc != 2) return 1;
    const char *dir = argv[1];
    extra_cases(dir);
    const char *header = "version\tseed\trx\trz\tidx\ttype\trot\tx0\ty0\tz0\tx1\ty1\tz1\n";
    FILE *positive = open_tsv(dir, "pieces.tsv", header);
    FILE *negative = open_tsv(dir, "pieces-negative.tsv", header);
    FILE *fh = open_tsv(dir, "heights.tsv", "version\tseed\trx\trz\tshift\n");
    FILE *fc = open_tsv(dir, "clear.tsv", "version\tseed\tx\tz\tcrossroads\tcrossroads_total\tstart\tpass\n");

    FILE *ff = open_tsv(dir, "fortress.tsv", "version\tseed\trx\trz\tx\tz\tkind\tcrossroads\n");
    FILE *fn = open_tsv(dir, "nether.tsv", "version\tseed\tqx\tqz\tbiome\n");
    FILE *fs = open_tsv(dir, "search.tsv", "seed\n");

    for (size_t s = 0; s < NFS; s++)
        for (size_t v = 0; v < NFV; v++) {
            uint64_t seed = FSEEDS[s];
            int mc = FVERS[v].mc;
            const char *ver = FVERS[v].name;
            Generator g;
            setupGenerator(&g, mc, 0);
            applySeed(&g, DIM_NETHER, seed);

            for (int rx = FREG_LO; rx <= FREG_HI; rx++)
                for (int rz = FREG_LO; rz <= FREG_HI; rz++) {
                    Pos p;
                    if (!getStructurePos(Fortress, mc, seed, rx, rz, &p)) continue;
                    int viable = isViableStructurePos(Fortress, &g, p.x, p.z, 0);
                    int cr = 0;
                    if (viable) {
                        int n = fortress_pieces(mc, seed, p);
                        cr = count(n, NULL, 0);
                        FILE *fp = (int64_t)seed < 0 ? negative : positive;
                        fprintf(fh, "%s\t%lld\t%d\t%d\t%d\n", ver, (long long)seed, rx, rz, shift_y(n));
                        for (int i = 0; i < n; i++)
                            fprintf(fp, "%s\t%lld\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\n",
                                    ver, (long long)seed, rx, rz, i, fpieces[i].type, fpieces[i].rot,
                                    fpieces[i].bb0.x, fpieces[i].bb0.y, fpieces[i].bb0.z,
                                    fpieces[i].bb1.x, fpieces[i].bb1.y, fpieces[i].bb1.z);
                        int score = count(n, &g, 64);
                        fprintf(fc, "%s\t%lld\t%d\t%d\t%d\t%d\t%d\t%d\n", ver, (long long)seed,
                                p.x, p.z, score, cr, clear(&g, &fpieces[0], 64), score >= 1);
                    }
                    fprintf(ff, "%s\t%lld\t%d\t%d\t%d\t%d\t%s\t%d\n", ver, (long long)seed, rx, rz, p.x, p.z,
                            viable ? "fortress" : "bastion", cr);
                }

            // 200 points per (version, seed) from the splitmix stream
            for (int i = 0; i < 200; i++) {
                int qx = range(-2000, 2000), qz = range(-2000, 2000);
                const char *name = biome2str(mc, getBiomeAt(&g, 4, qx, 0, qz));
                if (!name) { fprintf(stderr, "nether point %d has no biome name\n", i); return 1; }
                fprintf(fn, "%s\t%lld\t%d\t%d\t%s\n", ver, (long long)seed, qx, qz, name);
            }
        }

    // search: seeds whose fortress in the search area has at least 5 crossroads (1.21.4)
    for (uint64_t seed = 0; seed < SEARCH_SEEDS; seed++) {
        Generator g;
        setupGenerator(&g, MC_1_21_4, 0);
        applySeed(&g, DIM_NETHER, seed);
        int hit = 0;
        for (int rx = FREG_LO; rx <= FREG_HI; rx++)
            for (int rz = FREG_LO; rz <= FREG_HI; rz++) {
                Pos p;
                if (!getStructurePos(Fortress, MC_1_21_4, seed, rx, rz, &p)) continue;
                if (p.x < -512 || p.x > 511 || p.z < -512 || p.z > 511) continue;
                if (!isViableStructurePos(Fortress, &g, p.x, p.z, 0)) continue;
                if (count(fortress_pieces(MC_1_21_4, seed, p), NULL, 0) >= 5) hit = 1;
            }
        if (hit) fprintf(fs, "%lld\n", (long long)seed);
    }

    fclose(ff);
    fclose(positive);
    fclose(negative);
    fclose(fh);
    fclose(fc);
    fclose(fn);
    fclose(fs);
    return 0;
}
