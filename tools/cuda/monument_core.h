/*
 * MIT License
 *
 * Shared 48-bit ocean monument quad solver core for CPU verification and
 * NVIDIA CUDA (T4 / L4 / A100 / H100). Matches crates/engine/src/monument.rs
 * and crates/cli/src/pool.rs byte-for-byte.
 */
#ifndef MC_SEED_FINDER_MONUMENT_CORE_H
#define MC_SEED_FINDER_MONUMENT_CORE_H

#include <math.h>
#include <stdint.h>

#ifdef __CUDACC__
#define MCSF_HD __host__ __device__
#else
#define MCSF_HD
#endif

#define MCSF_LCG_MULT   0x5DEECE66DULL
#define MCSF_MASK48     0xFFFFFFFFFFFFULL
#define MCSF_X_STEP     341873128712ULL
#define MCSF_Z_STEP     132897987541ULL
#define MCSF_MON_SALT   10387313ULL
#define MCSF_MON_MAX_R  160.0
#define MCSF_MON_L3_R   128.0
#define MCSF_MON_TIE    1e-9

typedef struct {
    uint64_t seed48;
    uint32_t score;
    uint32_t meta;
} MonumentRecord;

#if defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
_Static_assert(sizeof(MonumentRecord) == 16, "MonumentRecord must be 16 bytes");
#elif defined(__cplusplus) && __cplusplus >= 201103L
static_assert(sizeof(MonumentRecord) == 16, "MonumentRecord must be 16 bytes");
#endif

MCSF_HD static inline int32_t mcsf_next_int_27(uint64_t *state) {
    for (;;) {
        *state = (*state * MCSF_LCG_MULT + 11ULL) & MCSF_MASK48;
        int32_t bits = (int32_t)(*state >> 17);
        int32_t val = bits % 27;
        /* Java / Rust wrapping check: bits - val + 26 >= 0 in signed i32. */
        if ((int32_t)((uint32_t)bits - (uint32_t)val + 26U) >= 0) {
            return val;
        }
    }
}

MCSF_HD static inline void mcsf_monument_region(
    uint64_t seed48,
    uint64_t region_offset,
    int32_t rx,
    int32_t rz,
    int32_t *out_x,
    int32_t *out_z
) {
    uint64_t s = (seed48 + MCSF_MON_SALT + region_offset) & MCSF_MASK48;
    uint64_t st = (s ^ MCSF_LCG_MULT) & MCSF_MASK48;
    int32_t x1 = mcsf_next_int_27(&st);
    int32_t x2 = mcsf_next_int_27(&st);
    int32_t z1 = mcsf_next_int_27(&st);
    int32_t z2 = mcsf_next_int_27(&st);
    *out_x = (rx * 32 + ((x1 + x2) / 2)) * 16 + 8;
    *out_z = (rz * 32 + ((z1 + z2) / 2)) * 16 + 8;
}

MCSF_HD static inline double mcsf_circle_max_r2(
    const int32_t pts[4][2],
    double cx,
    double cz
) {
    double best = 0.0;
    for (int i = 0; i < 4; ++i) {
        double dx = (double)pts[i][0] - cx;
        double dz = (double)pts[i][1] - cz;
        double d2 = dx * dx + dz * dz;
        if (d2 > best) {
            best = d2;
        }
    }
    return best;
}

/* Exact port of crates/engine/src/cluster.rs::smallest_circle for count = 4. */
MCSF_HD static inline double mcsf_smallest_circle_4(const int32_t pts[4][2]) {
    double best_r = INFINITY;
    for (int i = 0; i < 4; ++i) {
        double x = (double)pts[i][0];
        double z = (double)pts[i][1];
        for (int j = i + 1; j < 4; ++j) {
            double bx = (double)pts[j][0] - x;
            double bz = (double)pts[j][1] - z;
            double r = sqrt(mcsf_circle_max_r2(pts, x + bx / 2.0, z + bz / 2.0));
            if (r < best_r) {
                best_r = r;
            }
            for (int k = j + 1; k < 4; ++k) {
                double cx = (double)pts[k][0] - x;
                double cz = (double)pts[k][1] - z;
                double det = 2.0 * (bx * cz - bz * cx);
                if (det != 0.0) {
                    double b2 = bx * bx + bz * bz;
                    double c2 = cx * cx + cz * cz;
                    double r3 = sqrt(mcsf_circle_max_r2(
                        pts,
                        x + (b2 * cz - c2 * bz) / det,
                        z + (bx * c2 - cx * b2) / det
                    ));
                    if (r3 < best_r) {
                        best_r = r3;
                    }
                }
            }
        }
    }
    return best_r;
}

/*
 * Lossless integer bound for max squared distance between any two centers
 * in a quad of enclosing radius <= max_radius (+ TIE), capped at (2*160)^2.
 */
MCSF_HD static inline int32_t mcsf_max_diag_d2(double max_radius) {
    double d = 2.0 * (max_radius + MCSF_MON_TIE);
    double d2 = floor(d * d);
    int32_t cap = (int32_t)(2 * 160) * (2 * 160);
    if (d2 >= (double)cap) {
        return cap;
    }
    if (d2 < 0.0) {
        return -1;
    }
    return (int32_t)d2;
}

/*
 * Check a 48-bit structure seed at region window (0, 0).
 * Returns 1 and fills *out if it forms an L2 or L3 quad within max_radius + TIE.
 */
MCSF_HD static inline int mcsf_check_monument_quad(
    uint64_t seed48,
    double max_radius,
    int32_t max_d2,
    MonumentRecord *out
) {
    /* Region (0, 0): early-exit after just 2 draws (cx00) and 4 draws (cx00, cz00). */
    uint64_t s00 = (seed48 + MCSF_MON_SALT) & MCSF_MASK48;
    uint64_t st00 = (s00 ^ MCSF_LCG_MULT) & MCSF_MASK48;
    int32_t x1 = mcsf_next_int_27(&st00);
    int32_t x2 = mcsf_next_int_27(&st00);
    int32_t cx00 = (x1 + x2) / 2;
    /* cx11 >= 32 and cz11 - cz00 >= 6 chunks (96 blocks) always. */
    int32_t min_dx = (32 - cx00) * 16;
    if (min_dx * min_dx + 96 * 96 > max_d2) {
        return 0;
    }

    int32_t z1 = mcsf_next_int_27(&st00);
    int32_t z2 = mcsf_next_int_27(&st00);
    int32_t cz00 = (z1 + z2) / 2;
    int32_t min_dz = (32 - cz00) * 16;
    if (min_dx * min_dx + min_dz * min_dz > max_d2) {
        return 0;
    }

    /* Region (1, 1): finish first diagonal before checking (1, 0) and (0, 1). */
    uint64_t s11 = (seed48 + MCSF_MON_SALT + MCSF_X_STEP + MCSF_Z_STEP) & MCSF_MASK48;
    uint64_t st11 = (s11 ^ MCSF_LCG_MULT) & MCSF_MASK48;
    int32_t dx_c = 32 + ((mcsf_next_int_27(&st11) + mcsf_next_int_27(&st11)) / 2) - cx00;
    int32_t dx03 = dx_c * 16;
    if (dx03 * dx03 + min_dz * min_dz > max_d2) {
        return 0;
    }
    int32_t dz_c = 32 + ((mcsf_next_int_27(&st11) + mcsf_next_int_27(&st11)) / 2) - cz00;
    int32_t dz03 = dz_c * 16;
    if (dx03 * dx03 + dz03 * dz03 > max_d2) {
        return 0;
    }

    int32_t pts[4][2];
    pts[0][0] = cx00 * 16 + 8;
    pts[0][1] = cz00 * 16 + 8;
    pts[3][0] = (cx00 + dx_c) * 16 + 8;
    pts[3][1] = (cz00 + dz_c) * 16 + 8;

    /* Regions (1, 0) and (0, 1): check second diagonal. */
    mcsf_monument_region(seed48, MCSF_X_STEP, 1, 0, &pts[1][0], &pts[1][1]);
    mcsf_monument_region(seed48, MCSF_Z_STEP, 0, 1, &pts[2][0], &pts[2][1]);
    int32_t dx12 = pts[1][0] - pts[2][0];
    int32_t dz12 = pts[1][1] - pts[2][1];
    if (dx12 * dx12 + dz12 * dz12 > max_d2) {
        return 0;
    }

    double radius = mcsf_smallest_circle_4(pts);
    if (radius > max_radius + MCSF_MON_TIE || radius > MCSF_MON_MAX_R + MCSF_MON_TIE) {
        return 0;
    }
    uint32_t meta = (radius <= MCSF_MON_L3_R + MCSF_MON_TIE) ? 3U : 2U;
    uint32_t score = (uint32_t)llround(radius * 100.0);
    out->seed48 = seed48;
    out->score = score;
    out->meta = meta;
    return 1;
}

#endif /* MC_SEED_FINDER_MONUMENT_CORE_H */
