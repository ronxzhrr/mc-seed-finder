// Fixture generator for mc-seed-finder biome tests (tests/fixtures/biome/).
// Built against https://github.com/xpple/cubiomes at commit
// c46948910da94c7a1cd4747ac1db78474dc1a531 (MIT, Copyright (c) 2020 Cubitect).
// Writes xoroshiro.tsv, points.tsv, huts.tsv and diffs.tsv to argv[1].
// Map fixtures (tests/fixtures/map) are written by the second mode:
//   ./oracle <outdir> map   writes colours.tsv, grid.tsv and points.tsv to argv[1].
//   ./oracle <outdir> presence   writes cases.tsv, all.tsv, present.tsv and search.tsv
//     (tests/fixtures/biomes-present/) for the biomes_present condition.
// Fortress fixtures (tests/fixtures/fortress) are written by the fourth mode:
//   ./oracle <outdir> fortress   writes fortress.tsv, pieces.tsv, nether.tsv, clear.tsv and search.tsv.
//
// Rebuild: clone cubiomes at that commit into $C, then
//   cc -O2 -w -Wl,-undefined,dynamic_lookup -I$C -o oracle oracle.c \
//     $C/finders.c $C/generator.c $C/layers.c $C/biomenoise.c $C/biomes.c $C/noise.c \
//     $C/util.c $C/carver.c $C/terrainnoise.c $C/quadbase.c $C/sin.c $C/xrms.c \
//     $C/features/fortress.c -lm
//   ./oracle <outdir>
//   ./oracle <outdir> map
//   ./oracle <outdir> presence
//   ./oracle <outdir> fortress
// dynamic_lookup skips cubiomes' loot and the other structure-piece code, which this never calls.
#include "biomenoise.h"
#include "features/fortress.h"
#include "finders.h"
#include "generator.h"
#include "tables/btree21wd.h"
#include "tables/btree264.h"
#include "util.h"
#include <stdio.h>
#include <string.h>

typedef struct { const char *name; int mc; } Ver;
static const Ver VERS[] = {
    {"1.20", MC_1_20}, {"1.21.1", MC_1_21_1}, {"1.21.4", MC_1_21_4},
    {"1.21.5", MC_1_21_5}, {"26.1", MC_26_1}, {"26.2", MC_26_2},
    {"26.3", MC_26_3}, {"26.4", MC_26_4},
};
static const uint64_t SEEDS[] = {
    0, 1, 123456789, (uint64_t)-4172144997902289642LL, (uint64_t)-1,
    (uint64_t)7270935278433236416LL,
};
#define NV (sizeof(VERS) / sizeof(*VERS))
#define NS (sizeof(SEEDS) / sizeof(*SEEDS))

// splitmix64, fixed so the point list is reproducible
static uint64_t sm = 0x9E3779B97F4A7C15ULL;
static uint64_t sm_next(void) {
    uint64_t z = (sm += 0x9E3779B97F4A7C15ULL);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
    return z ^ (z >> 31);
}
static int range(int lo, int hi) { return lo + (int)(sm_next() % (uint64_t)(hi - lo + 1)); }

// Map fixtures: pixel geometry from the "Map geometry" block of
// plans/2026-12-15-seed-map.feature. Sampling is the same as the biome fixtures.
#define MAP_W 16
#define MAP_H 16
#define MAP_Y 64
static const int MAP_SCALES[] = {4, 16, 64, 256};
#define NMS (sizeof(MAP_SCALES) / sizeof(*MAP_SCALES))
static const uint64_t MAP_SEEDS[] = {0, 123456789};
static const int64_t MAP_CX[] = {0, 860220}, MAP_CZ[] = {0, 708904};

// floor division, so negative block coordinates round toward minus infinity
static int64_t fdiv(int64_t a, int64_t b) {
    int64_t q = a / b;
    if (a % b != 0 && (a < 0) != (b < 0)) q--;
    return q;
}

static int map_mode(const char *dir) {
    char path[1024];
    snprintf(path, sizeof path, "%s/colours.tsv", dir);
    FILE *fc = fopen(path, "w");
    if (!fc) { perror(path); return 1; }
    unsigned char col[256][3];
    initBiomeColors(col);
    int have[256] = {0};
    fprintf(fc, "id\tname\tr\tg\tb\n");
    for (int id = 0; id < 256; id++) {
        const char *name = biome2str(MC_NEWEST, id);
        if (!name) continue;
        // initBiomeColors zero-fills, so an unset id reads as black. the_void is
        // the one id it sets to black (0x000000); any other black id is unset.
        int black = !col[id][0] && !col[id][1] && !col[id][2];
        if (black && strcmp(name, "the_void") != 0) continue;
        have[id] = 1;
        fprintf(fc, "%d\t%s\t%d\t%d\t%d\n", id, name, col[id][0], col[id][1], col[id][2]);
    }
    fclose(fc);

    snprintf(path, sizeof path, "%s/grid.tsv", dir);
    FILE *fg = fopen(path, "w");
    if (!fg) { perror(path); return 1; }
    fprintf(fg, "version\tseed\tscale\tx0\tz0\ty\ti\tj\tbiome\n");
    for (size_t v = 0; v < NV; v++)
        for (size_t s = 0; s < sizeof MAP_SEEDS / sizeof *MAP_SEEDS; s++) {
            BiomeNoise bn;
            initBiomeNoise(&bn, VERS[v].mc);
            setBiomeSeed(&bn, MAP_SEEDS[s], 0);
            for (size_t k = 0; k < NMS; k++) {
                int scale = MAP_SCALES[k];
                int64_t x0 = fdiv(MAP_CX[s], scale) * scale - (MAP_W / 2) * scale;
                int64_t z0 = fdiv(MAP_CZ[s], scale) * scale - (MAP_H / 2) * scale;
                int qs = scale / 4, qo = qs / 2; // quart size and offset to its centre

                // genBiomeNoiseScaled at scale 4 must agree with the per-pixel sampling
                int whole[MAP_W * MAP_H] = {0};
                if (scale == 4) {
                    Range r = {.scale = 4, .x = (int)(x0 / 4), .z = (int)(z0 / 4),
                               .sx = MAP_W, .sz = MAP_H, .y = MAP_Y / 4, .sy = 1};
                    genBiomeNoiseScaled(&bn, whole, r, 0);
                }

                for (int j = 0; j < MAP_H; j++)
                    for (int i = 0; i < MAP_W; i++) {
                        int qx = (int)((x0 / scale + i) * qs + qo);
                        int qz = (int)((z0 / scale + j) * qs + qo);
                        int id = sampleBiomeNoise(&bn, NULL, qx, MAP_Y / 4, qz, NULL, 0);
                        if (id < 0 || id > 255 || !have[id]) {
                            fprintf(stderr, "biome id %d has no colour row\n", id);
                            return 1;
                        }
                        if (scale == 4 && whole[j * MAP_W + i] != id) {
                            fprintf(stderr, "genBiomeNoiseScaled mismatch at %d,%d\n", i, j);
                            return 1;
                        }
                        fprintf(fg, "%s\t%llu\t%d\t%lld\t%lld\t%d\t%d\t%d\t%d\n",
                                VERS[v].name, (unsigned long long)MAP_SEEDS[s], scale,
                                (long long)x0, (long long)z0, MAP_Y, i, j, id);
                    }
            }
        }
    fclose(fg);

    snprintf(path, sizeof path, "%s/points.tsv", dir);
    FILE *fp = fopen(path, "w");
    if (!fp) { perror(path); return 1; }
    fprintf(fp, "version\tseed\tx\ty\tz\tbiome\n");
    static const struct { int mc; const char *ver; uint64_t seed; int x, y, z; } PTS[] = {
        {MC_1_21_4, "1.21.4", 0, 0, 64, 0},
        {MC_1_21_1, "1.21.1", 123456789, 860220, 16, 708904},
    };
    for (size_t p = 0; p < sizeof PTS / sizeof *PTS; p++) {
        BiomeNoise bn;
        initBiomeNoise(&bn, PTS[p].mc);
        setBiomeSeed(&bn, PTS[p].seed, 0);
        int id = sampleBiomeNoise(&bn, NULL, (int)fdiv(PTS[p].x, 4), (int)fdiv(PTS[p].y, 4),
                                  (int)fdiv(PTS[p].z, 4), NULL, 0);
        const char *name = biome2str(PTS[p].mc, id);
        if (!name) { fprintf(stderr, "point %zu: biome id %d has no name\n", p, id); return 1; }
        if (p == 1 && strcmp(name, "plains") != 0) {
            fprintf(stderr, "point 1 is %s, expected plains\n", name);
            return 1;
        }
        fprintf(fp, "%s\t%llu\t%d\t%d\t%d\t%s\n", PTS[p].ver, (unsigned long long)PTS[p].seed,
                PTS[p].x, PTS[p].y, PTS[p].z, name);
    }
    fclose(fp);
    return 0;
}

// Presence fixtures: biomes_present D1 geometry (plans/2026-12-15-biomes-present-design.md).
// Pixels are the map view's quart centres; a pixel counts when its block centre
// (4·qx, 4·qz) lies within radius of (cx, cz).
#define PRES_Y 64
typedef struct { int64_t cx, cz, radius; int scale; } Disc;
static const Disc DISCS[] = {
    {0, 0, 512, 16},               // seed 0, 1.21.4 and 26.4 (present.tsv is disc 0)
    {0, 0, 1024, 64},              // seed 0
    {860220, 708904, 256, 4},      // seed 123456789
    {-5000, 3000, 768, 16},        // seed 123456789
};
static const Disc SEARCH_DISC = {0, 0, 256, 16};
static const char *SEARCH_BIOME = "jungle"; // 9 of seeds 0..63 (mushroom_fields has none)

// Leaf ids of the climate tree. cubiomes' climateToBiome picks the tree by version and
// keeps its BiomeTree literals local, so the same literals are repeated here from its
// table headers. A leaf is a node get_resulting_node can return; its id is (node >> 48) & 0xFF.
// leaf_walk follows every child of every node, without climateToBiome's distance pruning,
// so the list is every structurally reachable leaf. A sampled id outside it is an error.
static const BiomeTree BT_1_21_4 = {btree21wd_steps, &btree21wd_param[0][0], btree21wd_nodes,
    btree21wd_order, sizeof(btree21wd_nodes) / sizeof(uint64_t), MC_1_21_4};
static const BiomeTree BT_26_4 = {btree264_steps, &btree264_param[0][0], btree264_nodes,
    btree264_order, sizeof(btree264_nodes) / sizeof(uint64_t), MC_26_4};
static int bad_index;
static void leaf_walk(const BiomeTree *bt, uint32_t idx, uint32_t depth, unsigned char seen[256]) {
    if (idx >= bt->len) { bad_index = 1; return; }
    if (bt->steps[depth] == 0) { seen[(bt->nodes[idx] >> 48) & 0xFF] = 1; return; }
    uint32_t step;
    do { step = bt->steps[depth]; depth++; } while (idx + step >= bt->len);
    uint16_t inner = bt->nodes[idx] >> 48;
    for (uint32_t i = 0; i < bt->order; i++) {
        leaf_walk(bt, inner, depth, seen);
        inner += step;
        if (inner >= bt->len) break;
    }
}

// Marks in have[] every biome id sampled inside the disc.
static void disc_present(const BiomeNoise *bn, const Disc *d, unsigned char have[256]) {
    int64_t s = d->scale, qs = s / 4, qo = qs / 2;
    int64_t k = (d->radius + s - 1) / s; // n = 2k + 1 pixels per side, as map::View::centred
    int64_t x0 = fdiv(d->cx, s) * s - k * s, z0 = fdiv(d->cz, s) * s - k * s;
    memset(have, 0, 256);
    for (int64_t j = 0; j <= 2 * k; j++)
        for (int64_t i = 0; i <= 2 * k; i++) {
            int64_t qx = (x0 / s + i) * qs + qo, qz = (z0 / s + j) * qs + qo;
            int64_t dx = 4 * qx - d->cx, dz = 4 * qz - d->cz;
            if (dx * dx + dz * dz > d->radius * d->radius) continue;
            have[sampleBiomeNoise(bn, NULL, (int)qx, PRES_Y / 4, (int)qz, NULL, 0)] = 1;
        }
}

// Edge rows, appended after the rows of presence_mode. Candidates are scale-4 discs at seed 0,
// centres on the 4-block grid, radii from this list (each 4 × a hypotenuse, so circles hold
// lattice pixels). pass 0 names an id the square view samples outside the disc: a view that
// skips the disc test finds it. pass 1 names an id sampled only on the circle (d² == r²): a
// test that drops the boundary (`>=` for `>`) misses it.
static const int EDGE_RADII[] = {20, 40, 52, 60, 68, 80, 100, 104, 116, 120, 136, 140, 148,
                                 160, 164, 172, 180, 184, 200};
#define NEDGE_R (sizeof(EDGE_RADII) / sizeof(*EDGE_RADII))
#define EDGE_TRIES 2000

// inside: ids with d² < r²; circle: ids with d² == r²; square: ids with d² > r² in the square.
static void disc_edges(const BiomeNoise *bn, const Disc *d, unsigned char inside[256],
                       unsigned char circle[256], unsigned char square[256]) {
    int64_t s = d->scale, qs = s / 4, qo = qs / 2;
    int64_t k = (d->radius + s - 1) / s;
    int64_t x0 = fdiv(d->cx, s) * s - k * s, z0 = fdiv(d->cz, s) * s - k * s;
    int64_t r2 = d->radius * d->radius;
    memset(inside, 0, 256);
    memset(circle, 0, 256);
    memset(square, 0, 256);
    for (int64_t j = 0; j <= 2 * k; j++)
        for (int64_t i = 0; i <= 2 * k; i++) {
            int64_t qx = (x0 / s + i) * qs + qo, qz = (z0 / s + j) * qs + qo;
            int64_t dx = 4 * qx - d->cx, dz = 4 * qz - d->cz;
            int64_t d2 = dx * dx + dz * dz;
            int id = sampleBiomeNoise(bn, NULL, (int)qx, PRES_Y / 4, (int)qz, NULL, 0);
            if (d2 < r2) inside[id] = 1;
            else if (d2 == r2) circle[id] = 1;
            else square[id] = 1;
        }
}

// Appends at most one pass-0 and one pass-1 row for one version (seed 0). Returns 1 on error.
static int edge_rows(FILE *fc, const char *ver, int mc, const unsigned char leaf[256]) {
    BiomeNoise bn;
    initBiomeNoise(&bn, mc);
    setBiomeSeed(&bn, 0, 0);
    sm = 0x9E3779B97F4A7C15ULL; // restart the candidate stream for each version
    int want0 = 1, want1 = 1;
    for (int n = 0; n < EDGE_TRIES && (want0 || want1); n++) {
        Disc d = {4 * range(-500, 500), 4 * range(-500, 500), EDGE_RADII[n % NEDGE_R], 4};
        unsigned char inside[256], circle[256], square[256];
        disc_edges(&bn, &d, inside, circle, square);
        int P[256], np = 0;
        for (int id = 0; id < 256; id++) {
            if (!inside[id] && !circle[id] && !square[id]) continue;
            if (!leaf[id]) { fprintf(stderr, "sampled id %d is not a leaf\n", id); return 1; }
            if (inside[id] || circle[id]) P[np++] = id;
        }
        if (np < 2) continue;
        int X = -1, Y = -1; // X: square only, Y: circle only (not strictly inside)
        for (int id = 0; id < 256; id++) {
            if (X < 0 && square[id] && !inside[id] && !circle[id]) X = id;
            if (Y < 0 && circle[id] && !inside[id]) Y = id;
        }
        // same columns as the rows above: version seed cx cz radius scale y biomes pass
        if (want0 && X >= 0) {
            fprintf(fc, "%s\t0\t%lld\t%lld\t%lld\t%d\t%d\t%s,%s,%s\t0\n", ver, (long long)d.cx,
                    (long long)d.cz, (long long)d.radius, d.scale, PRES_Y,
                    biome2str(mc, P[0]), biome2str(mc, P[np - 1]), biome2str(mc, X));
            want0 = 0;
        }
        if (want1 && Y >= 0) {
            int Q = P[0] == Y ? P[1] : P[0];
            fprintf(fc, "%s\t0\t%lld\t%lld\t%lld\t%d\t%d\t%s,%s\t1\n", ver, (long long)d.cx,
                    (long long)d.cz, (long long)d.radius, d.scale, PRES_Y, biome2str(mc, Y),
                    biome2str(mc, Q));
            want1 = 0;
        }
    }
    if (want0) fprintf(stderr, "%s: no square-only edge row in %d candidates\n", ver, EDGE_TRIES);
    if (want1) fprintf(stderr, "%s: no circle-only edge row in %d candidates\n", ver, EDGE_TRIES);
    return 0;
}

static int presence_mode(const char *dir) {
    static const struct { const char *name; int mc; const BiomeTree *tree; } PV[] = {
        {"1.21.4", MC_1_21_4, &BT_1_21_4}, {"26.4", MC_26_4, &BT_26_4},
    };
    static const uint64_t PSEEDS[] = {0, 123456789};
    unsigned char leaf[2][256] = {{0}};
    for (size_t v = 0; v < 2; v++) {
        leaf_walk(PV[v].tree, 0, 0, leaf[v]);
        if (bad_index) { fprintf(stderr, "btree index out of range\n"); return 1; }
    }

    char path[1024];
    snprintf(path, sizeof path, "%s/all.tsv", dir);
    FILE *fa = fopen(path, "w");
    if (!fa) { perror(path); return 1; }
    fprintf(fa, "version\tid\n");
    for (size_t v = 0; v < 2; v++)
        for (int id = 0; id < 256; id++) {
            if (!leaf[v][id]) continue;
            const char *name = biome2str(PV[v].mc, id);
            if (!name) { fprintf(stderr, "leaf %d of %s has no name\n", id, PV[v].name); return 1; }
            fprintf(fa, "%s\t%s\n", PV[v].name, name);
        }
    fclose(fa);

    snprintf(path, sizeof path, "%s/cases.tsv", dir);
    FILE *fc = fopen(path, "w");
    if (!fc) { perror(path); return 1; }
    fprintf(fc, "version\tseed\tcx\tcz\tradius\tscale\ty\tbiomes\tpass\n");
    snprintf(path, sizeof path, "%s/present.tsv", dir);
    FILE *fpr = fopen(path, "w");
    if (!fpr) { perror(path); return 1; }
    fprintf(fpr, "version\tseed\tcx\tcz\tradius\tscale\ty\tbiome\n");

    for (size_t v = 0; v < 2; v++)
        for (size_t s = 0; s < 2; s++) {
            BiomeNoise bn;
            initBiomeNoise(&bn, PV[v].mc);
            setBiomeSeed(&bn, PSEEDS[s], 0);
            for (size_t c = 0; c < 2; c++) {
                const Disc *d = &DISCS[2 * s + c];
                unsigned char have[256];
                disc_present(&bn, d, have);

                // present ids, ascending; each must be a leaf the tree can return
                int P[256], np = 0;
                for (int id = 0; id < 256; id++) {
                    if (!have[id]) continue;
                    if (!leaf[v][id]) { fprintf(stderr, "sampled id %d is not a leaf\n", id); return 1; }
                    P[np++] = id;
                }
                if (np < 2) { fprintf(stderr, "disc holds %d biomes, need 2\n", np); return 1; }
                int absent = -1;
                for (int id = 0; id < 256 && absent < 0; id++)
                    if (leaf[v][id] && !have[id]) absent = id;
                if (absent < 0) { fprintf(stderr, "no absent leaf\n"); return 1; }

                // pass 1: 2-3 present ids; pass 0: 2 present ids plus one absent leaf
                int pick1[3] = {P[0], P[np / 2], P[np - 1]}, n1 = np >= 3 ? 3 : 2;
                int pick0[2] = {P[0], P[np - 1]};
                for (int pass = 1; pass >= 0; pass--) {
                    fprintf(fc, "%s\t%llu\t%lld\t%lld\t%lld\t%d\t%d\t",
                            PV[v].name, (unsigned long long)PSEEDS[s], (long long)d->cx,
                            (long long)d->cz, (long long)d->radius, d->scale, PRES_Y);
                    if (pass) {
                        for (int i = 0; i < n1; i++)
                            fprintf(fc, "%s%s", i ? "," : "", biome2str(PV[v].mc, pick1[i]));
                    } else {
                        fprintf(fc, "%s,%s,%s", biome2str(PV[v].mc, pick0[0]),
                                biome2str(PV[v].mc, pick0[1]), biome2str(PV[v].mc, absent));
                    }
                    fprintf(fc, "\t%d\n", pass);
                }

                if (v == 0 && s == 0 && c == 0)
                    for (int i = 0; i < np; i++)
                        fprintf(fpr, "%s\t%llu\t%lld\t%lld\t%lld\t%d\t%d\t%s\n", PV[v].name,
                                (unsigned long long)PSEEDS[s], (long long)d->cx,
                                (long long)d->cz, (long long)d->radius, d->scale, PRES_Y,
                                biome2str(PV[v].mc, P[i]));
            }
        }
    for (size_t v = 0; v < 2; v++)
        if (edge_rows(fc, PV[v].name, PV[v].mc, leaf[v])) return 1;
    fclose(fc);
    fclose(fpr);

    // search: seeds in 0..64 whose 1.21.4 disc holds SEARCH_BIOME
    int sid = -1;
    for (int id = 0; id < 256 && sid < 0; id++) {
        const char *name = biome2str(MC_1_21_4, id);
        if (name && strcmp(name, SEARCH_BIOME) == 0) sid = id;
    }
    if (sid < 0) { fprintf(stderr, "no id for %s\n", SEARCH_BIOME); return 1; }
    snprintf(path, sizeof path, "%s/search.tsv", dir);
    FILE *fs = fopen(path, "w");
    if (!fs) { perror(path); return 1; }
    fprintf(fs, "seed\n");
    for (uint64_t seed = 0; seed < 64; seed++) {
        BiomeNoise bn;
        initBiomeNoise(&bn, MC_1_21_4);
        setBiomeSeed(&bn, seed, 0);
        unsigned char have[256];
        disc_present(&bn, &SEARCH_DISC, have);
        if (have[sid]) fprintf(fs, "%llu\n", (unsigned long long)seed);
    }
    fclose(fs);
    return 0;
}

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

// BRIDGE_CROSSING pieces among fpieces[0..n). The start piece is FORTRESS_START, so it is never counted.
static int crossings(int n) {
    int c = 0;
    for (int i = 0; i < n; i++) c += fpieces[i].type == BRIDGE_CROSSING;
    return c;
}

// Nether biome at quart (qx, qz), y 0, is soul_sand_valley.
static int is_ssv(const Generator *g, int mc, int qx, int qz) {
    const char *name = biome2str(mc, getBiomeAt(g, 4, qx, 0, qz));
    return name && strcmp(name, "soul_sand_valley") == 0;
}

static int fortress_mode(const char *dir) {
    FILE *ff = open_tsv(dir, "fortress.tsv", "version\tseed\trx\trz\tx\tz\tkind\tcrossroads\n");
    FILE *fp = open_tsv(dir, "pieces.tsv", "version\tseed\trx\trz\tidx\ttype\trot\tx0\ty0\tz0\tx1\ty1\tz1\n");
    FILE *fc = open_tsv(dir, "clear.tsv", "version\tseed\tx\tz\tcrossroads\tpass\n");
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
                        cr = crossings(n);
                        for (int i = 0; i < n; i++)
                            fprintf(fp, "%s\t%lld\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\n",
                                    ver, (long long)seed, rx, rz, i, fpieces[i].type, fpieces[i].rot,
                                    fpieces[i].bb0.x, fpieces[i].bb0.y, fpieces[i].bb0.z,
                                    fpieces[i].bb1.x, fpieces[i].bb1.y, fpieces[i].bb1.z);
                        if (cr >= 1) {
                            // every quart within 64 blocks of each crossing's box centre must be soul sand valley
                            int pass = 1;
                            for (int i = 0; i < n; i++) {
                                if (fpieces[i].type != BRIDGE_CROSSING) continue;
                                int cxb = (fpieces[i].bb0.x + fpieces[i].bb1.x) >> 1;
                                int czb = (fpieces[i].bb0.z + fpieces[i].bb1.z) >> 1;
                                for (int64_t qx = fdiv(cxb - 64, 4); qx <= fdiv(cxb + 64, 4); qx++)
                                    for (int64_t qz = fdiv(czb - 64, 4); qz <= fdiv(czb + 64, 4); qz++)
                                        if (!is_ssv(&g, mc, (int)qx, (int)qz)) pass = 0;
                            }
                            fprintf(fc, "%s\t%lld\t%d\t%d\t%d\t%d\n", ver, (long long)seed, p.x, p.z, cr, pass);
                        }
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

    // search: seeds whose fortress in the search area has at least 4 crossings (1.21.4)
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
                if (crossings(fortress_pieces(MC_1_21_4, seed, p)) >= 4) hit = 1;
            }
        if (hit) fprintf(fs, "%lld\n", (long long)seed);
    }

    fclose(ff);
    fclose(fp);
    fclose(fc);
    fclose(fn);
    fclose(fs);
    return 0;
}

int main(int argc, char **argv) {
    if (argc == 3 && strcmp(argv[2], "map") == 0) return map_mode(argv[1]);
    if (argc == 3 && strcmp(argv[2], "presence") == 0) return presence_mode(argv[1]);
    if (argc == 3 && strcmp(argv[2], "fortress") == 0) return fortress_mode(argv[1]);
    if (argc != 2) { fprintf(stderr, "usage: oracle <outdir> [map|presence|fortress]\n"); return 2; }
    char path[1024];

    // xoroshiro: seed -> first 4 nextLong values
    snprintf(path, sizeof path, "%s/xoroshiro.tsv", argv[1]);
    FILE *fx = fopen(path, "w");
    fprintf(fx, "seed\tl0\tl1\tl2\tl3\n");
    for (size_t s = 0; s < NS; s++) {
        Xoroshiro xr;
        xSetSeed(&xr, SEEDS[s]);
        fprintf(fx, "%lld", (long long)SEEDS[s]);
        for (int i = 0; i < 4; i++) fprintf(fx, "\t%lld", (long long)xNextLong(&xr));
        fprintf(fx, "\n");
    }
    fclose(fx);

    // points: quart coords -> six climate params and biome, per version and seed
    snprintf(path, sizeof path, "%s/points.tsv", argv[1]);
    FILE *fp = fopen(path, "w");
    fprintf(fp, "version\tseed\tqx\tqy\tqz\tt\th\tc\te\td\tw\tbiome\n");
    for (size_t s = 0; s < NS; s++) {
        BiomeNoise bn;
        int pts[40][3];
        for (int i = 0; i < 40; i++) {
            int far = i < 30;
            pts[i][0] = far ? range(-250000, 250000) : range(-500, 500);
            pts[i][2] = far ? range(-250000, 250000) : range(-500, 500);
            pts[i][1] = range(-16, 79);
        }
        for (size_t v = 0; v < NV; v++) {
            initBiomeNoise(&bn, VERS[v].mc);
            setBiomeSeed(&bn, SEEDS[s], 0);
            Generator g;
            setupGenerator(&g, VERS[v].mc, 0);
            applySeed(&g, DIM_OVERWORLD, SEEDS[s]);
            for (int i = 0; i < 40; i++) {
                int qx = pts[i][0], qy = pts[i][1], qz = pts[i][2];
                int64_t np[6];
                int id = sampleBiomeNoise(&bn, np, qx, qy, qz, NULL, 0);
                int gid = getBiomeAt(&g, 4, qx, qy, qz);
                if (gid != id) { fprintf(stderr, "getBiomeAt mismatch\n"); return 1; }
                fprintf(fp, "%s\t%lld\t%d\t%d\t%d", VERS[v].name, (long long)SEEDS[s], qx, qy, qz);
                for (int k = 0; k < 6; k++) fprintf(fp, "\t%lld", (long long)np[k]);
                fprintf(fp, "\t%s\n", biome2str(VERS[v].mc, id));
            }
        }
    }
    fclose(fp);

    // huts: swamp hut chunk per region and cubiomes' viability verdict
    snprintf(path, sizeof path, "%s/huts.tsv", argv[1]);
    FILE *fh = fopen(path, "w");
    fprintf(fh, "version\tseed\trx\trz\tchunk_x\tchunk_z\tviable\n");
    for (size_t s = 0; s < NS; s++) {
        for (size_t v = 0; v < NV; v++) {
            Generator g;
            setupGenerator(&g, VERS[v].mc, 0);
            applySeed(&g, DIM_OVERWORLD, SEEDS[s]);
            for (int rx = -8; rx < 8; rx++)
                for (int rz = -8; rz < 8; rz++) {
                    Pos p;
                    if (!getStructurePos(Swamp_Hut, VERS[v].mc, SEEDS[s], rx, rz, &p)) continue;
                    int ok = isViableStructurePos(Swamp_Hut, &g, p.x, p.z, 0) ? 1 : 0;
                    fprintf(fh, "%s\t%lld\t%d\t%d\t%d\t%d\t%d\n", VERS[v].name,
                            (long long)SEEDS[s], rx, rz, p.x >> 4, p.z >> 4, ok);
                }
        }
    }
    fclose(fh);

    // diffs: points where neighbouring biome trees disagree (seed 0, qy 16)
    snprintf(path, sizeof path, "%s/diffs.tsv", argv[1]);
    FILE *fd = fopen(path, "w");
    fprintf(fd, "seed\tqx\tqy\tqz\tversion_a\tbiome_a\tversion_b\tbiome_b\n");
    static const int PAIRS[][2] = {{1, 2}, {2, 3}, {4, 5}, {5, 6}, {6, 7}};
    for (size_t p = 0; p < sizeof PAIRS / sizeof *PAIRS; p++) {
        BiomeNoise ba, bb;
        initBiomeNoise(&ba, VERS[PAIRS[p][0]].mc);
        setBiomeSeed(&ba, 0, 0);
        initBiomeNoise(&bb, VERS[PAIRS[p][1]].mc);
        setBiomeSeed(&bb, 0, 0);
        int found = 0;
        for (int qx = -20000; qx <= 20000 && found < 3; qx += 37)
            for (int qz = -20000; qz <= 20000 && found < 3; qz += 37) {
                int ia = sampleBiomeNoise(&ba, NULL, qx, 16, qz, NULL, 0);
                int ib = sampleBiomeNoise(&bb, NULL, qx, 16, qz, NULL, 0);
                if (ia == ib) continue;
                fprintf(fd, "0\t%d\t16\t%d\t%s\t%s\t%s\t%s\n", qx, qz,
                        VERS[PAIRS[p][0]].name, biome2str(VERS[PAIRS[p][0]].mc, ia),
                        VERS[PAIRS[p][1]].name, biome2str(VERS[PAIRS[p][1]].mc, ib));
                found++;
            }
    }
    fclose(fd);
    return 0;
}
