/*
 * MIT License
 *
 * Native macOS Metal GPU + CPU exact-f64 verifier for L0 ocean monument quad
 * pools. Uses Apple Silicon / macOS Metal compute shaders for the 48-bit
 * integer LCG + diagonal prefilter and verifies every survivor on the CPU with
 * tools/cuda/monument_core.h, emitting sorted 16-byte little-endian records
 * byte-identical to `mc-seed-finder pool monument-quads`.
 *
 * Build:
 *   clang -O3 -fobjc-arc -framework Metal -framework Foundation \
 *     tools/metal/monument_quads.m -o target/release/monument-quads-metal
 */
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>

#include "../cuda/monument_core.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const uint64_t SEEDS_PER_HI = 1ULL << 20;
static const uint32_t MAX_HI = 1U << 28;
static const uint32_t SEEDS_PER_THREAD = 256;
static const uint32_t DEFAULT_BATCH_HI = 4096; /* 2^32 (~4.29B) seeds per dispatch */
static const uint32_t MAX_CANDIDATES = 1U << 22; /* 4M candidate u64s (32 MiB) */

typedef struct {
    uint64_t seed_start;
    uint64_t seed_count;
    int32_t max_d2;
    int32_t min_x1;
    uint32_t out_cap;
    uint32_t _pad;
} DispatchParams;

static NSString *const METAL_SOURCE = @R"MSL(
#include <metal_stdlib>
using namespace metal;

constant ulong LCG_MULT = 0x5DEECE66DUL;
constant ulong MASK48   = 0xFFFFFFFFFFFFUL;
constant ulong X_STEP   = 341873128712UL;
constant ulong Z_STEP   = 132897987541UL;
constant ulong MON_SALT = 10387313UL;
constant uint  SEEDS_PER_THREAD = 256u;
// Exact reciprocal for unsigned 31-bit division by 27:
// q = mulhi(u, 0x97B425EEu) >> 4 == u / 27 for all 0 <= u < 2^31.
constant uint  DIV27_MAGIC = 0x97B425EEu;

struct DispatchParams {
    ulong seed_start;
    ulong seed_count;
    int   max_d2;
    int   min_x1;
    uint  out_cap;
    uint  _pad;
};

static inline int next_int_27(thread ulong &state) {
    for (;;) {
        state = (state * LCG_MULT + 11UL) & MASK48;
        uint u = uint(state >> 17);
        uint q = mulhi(u, DIV27_MAGIC) >> 4;
        uint val = u - q * 27u;
        if (int(u - val + 26u) >= 0) {
            return int(val);
        }
    }
}

static inline void monument_region(
    ulong seed48,
    ulong region_offset,
    int rx,
    int rz,
    thread int &out_x,
    thread int &out_z
) {
    ulong s = (seed48 + MON_SALT + region_offset) & MASK48;
    ulong st = (s ^ LCG_MULT) & MASK48;
    int x1 = next_int_27(st);
    int x2 = next_int_27(st);
    int z1 = next_int_27(st);
    int z2 = next_int_27(st);
    out_x = (rx * 32 + ((x1 + x2) >> 1)) * 16 + 8;
    out_z = (rz * 32 + ((z1 + z2) >> 1)) * 16 + 8;
}

static inline bool check_int_bounds(ulong seed48, int max_d2, int min_x1) {
    ulong s00 = (seed48 + MON_SALT) & MASK48;
    ulong st00 = (s00 ^ LCG_MULT) & MASK48;
    int x1 = next_int_27(st00);
    if (x1 < min_x1) {
        return false;
    }
    int cx00 = (x1 + next_int_27(st00)) >> 1;
    int min_dx = (32 - cx00) * 16;
    if (min_dx * min_dx + 96 * 96 > max_d2) {
        return false;
    }

    int z1 = next_int_27(st00);
    if (z1 < min_x1) {
        return false;
    }
    int cz00 = (z1 + next_int_27(st00)) >> 1;
    int min_dz = (32 - cz00) * 16;
    if (min_dx * min_dx + min_dz * min_dz > max_d2) {
        return false;
    }

    ulong s11 = (seed48 + MON_SALT + X_STEP + Z_STEP) & MASK48;
    ulong st11 = (s11 ^ LCG_MULT) & MASK48;
    int dx_c = 32 + ((next_int_27(st11) + next_int_27(st11)) >> 1) - cx00;
    int dx03 = dx_c * 16;
    if (dx03 * dx03 + min_dz * min_dz > max_d2) {
        return false;
    }
    int dz_c = 32 + ((next_int_27(st11) + next_int_27(st11)) >> 1) - cz00;
    int dz03 = dz_c * 16;
    if (dx03 * dx03 + dz03 * dz03 > max_d2) {
        return false;
    }

    int x10, z10, x01, z01;
    monument_region(seed48, X_STEP, 1, 0, x10, z10);
    monument_region(seed48, Z_STEP, 0, 1, x01, z01);
    int dx12 = x10 - x01;
    int dz12 = z10 - z01;
    return dx12 * dx12 + dz12 * dz12 <= max_d2;
}

kernel void monument_quads_prefilter(
    constant DispatchParams &params [[buffer(0)]],
    device ulong *out_seeds         [[buffer(1)]],
    device atomic_uint *out_count   [[buffer(2)]],
    device atomic_uint *overflow    [[buffer(3)]],
    uint gid                        [[thread_position_in_grid]]
) {
    ulong offset = ulong(gid) * SEEDS_PER_THREAD;
    if (offset >= params.seed_count) {
        return;
    }
    ulong limit = offset + SEEDS_PER_THREAD;
    if (limit > params.seed_count) {
        limit = params.seed_count;
    }
    int max_d2 = params.max_d2;
    int min_x1 = params.min_x1;
    for (ulong i = offset; i < limit; ++i) {
        ulong seed48 = params.seed_start + i;
        if (check_int_bounds(seed48, max_d2, min_x1)) {
            uint idx = atomic_fetch_add_explicit(out_count, 1u, memory_order_relaxed);
            if (idx < params.out_cap) {
                out_seeds[idx] = seed48;
            } else {
                atomic_store_explicit(overflow, 1u, memory_order_relaxed);
            }
        }
    }
}
)MSL";

static int parse_hi_range(const char *arg, uint32_t *lo, uint32_t *hi) {
    const char *dots = strstr(arg, "..");
    if (!dots || dots == arg || dots[2] == '\0') {
        return 0;
    }
    char *end1 = NULL;
    char *end2 = NULL;
    unsigned long long a = strtoull(arg, &end1, 10);
    unsigned long long b = strtoull(dots + 2, &end2, 10);
    if (end1 != dots || *end2 != '\0' || a > b || b > MAX_HI) {
        return 0;
    }
    *lo = (uint32_t)a;
    *hi = (uint32_t)b;
    return 1;
}

static int cmp_record(const void *a, const void *b) {
    uint64_t sa = ((const MonumentRecord *)a)->seed48;
    uint64_t sb = ((const MonumentRecord *)b)->seed48;
    return (sa > sb) - (sa < sb);
}

static int write_le_record(FILE *fp, const MonumentRecord *r) {
    uint8_t buf[16];
    for (int i = 0; i < 8; ++i) {
        buf[i] = (uint8_t)((r->seed48 >> (8 * i)) & 0xFFU);
    }
    for (int i = 0; i < 4; ++i) {
        buf[8 + i] = (uint8_t)((r->score >> (8 * i)) & 0xFFU);
        buf[12 + i] = (uint8_t)((r->meta >> (8 * i)) & 0xFFU);
    }
    return fwrite(buf, 1, 16, fp) == 16;
}

static void usage(void) {
    fprintf(
        stderr,
        "Usage: monument-quads-metal --radius R --hi A..B --out FILE [--batch-hi N]\n"
        "  R in 0..=160 blocks; A..B selects high 28 bits (0 <= A <= B <= 268435456).\n"
        "  Runs integer LCG prefilter on macOS Metal GPU and verifies exact f64 on CPU.\n"
    );
}

int main(int argc, char **argv) {
    @autoreleasepool {
        double radius = -1.0;
        uint32_t hi_start = 0;
        uint32_t hi_end = 0;
        int has_hi = 0;
        uint32_t batch_hi = DEFAULT_BATCH_HI;
        const char *out_path = NULL;

        for (int i = 1; i < argc; ++i) {
            if (strcmp(argv[i], "--help") == 0 || strcmp(argv[i], "-h") == 0) {
                usage();
                return 0;
            }
            if (i + 1 >= argc) {
                fprintf(stderr, "missing value for %s\n", argv[i]);
                return 2;
            }
            if (strcmp(argv[i], "--radius") == 0) {
                char *end = NULL;
                radius = strtod(argv[++i], &end);
                if (*end != '\0' || !isfinite(radius) || radius < 0.0 || radius > MCSF_MON_MAX_R) {
                    fprintf(stderr, "invalid --radius\n");
                    return 2;
                }
            } else if (strcmp(argv[i], "--hi") == 0) {
                if (!parse_hi_range(argv[++i], &hi_start, &hi_end)) {
                    fprintf(stderr, "invalid --hi A..B\n");
                    return 2;
                }
                has_hi = 1;
            } else if (strcmp(argv[i], "--out") == 0) {
                out_path = argv[++i];
            } else if (strcmp(argv[i], "--batch-hi") == 0) {
                char *end = NULL;
                unsigned long v = strtoul(argv[++i], &end, 10);
                if (*end != '\0' || v == 0 || v > MAX_HI) {
                    fprintf(stderr, "invalid --batch-hi\n");
                    return 2;
                }
                batch_hi = (uint32_t)v;
            } else {
                fprintf(stderr, "unexpected argument %s\n", argv[i]);
                return 2;
            }
        }

        if (radius < 0.0 || !has_hi || !out_path || out_path[0] == '\0') {
            usage();
            return 2;
        }

        FILE *exists = fopen(out_path, "rb");
        if (exists) {
            fclose(exists);
            fprintf(stderr, "%s: already exists\n", out_path);
            return 2;
        }

        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device) {
            fprintf(stderr, "No Metal GPU device available on this machine\n");
            return 2;
        }
        fprintf(stderr, "GPU (Metal): %s\n", [[device name] UTF8String]);

        NSError *err = nil;
        id<MTLLibrary> library = [device newLibraryWithSource:METAL_SOURCE options:nil error:&err];
        if (!library) {
            fprintf(stderr, "Metal shader compile failed: %s\n",
                    err ? [[err localizedDescription] UTF8String] : "unknown");
            return 1;
        }
        id<MTLFunction> fn = [library newFunctionWithName:@"monument_quads_prefilter"];
        id<MTLComputePipelineState> pipeline = [device newComputePipelineStateWithFunction:fn error:&err];
        if (!pipeline) {
            fprintf(stderr, "Metal pipeline creation failed: %s\n",
                    err ? [[err localizedDescription] UTF8String] : "unknown");
            return 1;
        }
        id<MTLCommandQueue> queue = [device newCommandQueue];
        if (!queue) {
            fprintf(stderr, "Metal command queue creation failed\n");
            return 1;
        }

        size_t part_len = strlen(out_path) + 6;
        char *part_path = (char *)malloc(part_len);
        if (!part_path) {
            fprintf(stderr, "out of memory\n");
            return 1;
        }
        snprintf(part_path, part_len, "%s.part", out_path);
        FILE *fp = fopen(part_path, "wb");
        if (!fp) {
            fprintf(stderr, "%s: %s\n", part_path, strerror(errno));
            free(part_path);
            return 1;
        }

        id<MTLBuffer> buf_seeds = [device newBufferWithLength:(size_t)MAX_CANDIDATES * sizeof(uint64_t)
                                                      options:MTLResourceStorageModeShared];
        id<MTLBuffer> buf_count = [device newBufferWithLength:sizeof(uint32_t)
                                                      options:MTLResourceStorageModeShared];
        id<MTLBuffer> buf_over  = [device newBufferWithLength:sizeof(uint32_t)
                                                      options:MTLResourceStorageModeShared];
        if (!buf_seeds || !buf_count || !buf_over) {
            fprintf(stderr, "Metal buffer allocation failed\n");
            fclose(fp);
            remove(part_path);
            free(part_path);
            return 1;
        }

        int32_t max_d2 = mcsf_max_diag_d2(radius);
        int32_t min_c00 = 27;
        for (int32_t c = 0; c <= 26; ++c) {
            int32_t min_dx = (32 - c) * 16;
            if (min_dx * min_dx + 96 * 96 <= max_d2) {
                min_c00 = c;
                break;
            }
        }
        int32_t min_x1 = 2 * min_c00 - 26;
        if (min_x1 < 0) {
            min_x1 = 0;
        }
        uint64_t total_hits = 0;
        uint64_t total_l3 = 0;
        NSUInteger tg_width = pipeline.maxTotalThreadsPerThreadgroup;
        if (tg_width > 256) {
            tg_width = 256;
        }

        MonumentRecord *verified = NULL;
        size_t verified_cap = 0;

        for (uint32_t cur = hi_start; cur < hi_end; ) {
            uint32_t chunk = hi_end - cur;
            if (chunk > batch_hi) {
                chunk = batch_hi;
            }
            uint64_t seed_start = (uint64_t)cur * SEEDS_PER_HI;
            uint64_t seed_count = (uint64_t)chunk * SEEDS_PER_HI;

            *(uint32_t *)[buf_count contents] = 0;
            *(uint32_t *)[buf_over contents] = 0;

            DispatchParams params = {
                .seed_start = seed_start,
                .seed_count = seed_count,
                .max_d2 = max_d2,
                .min_x1 = min_x1,
                .out_cap = MAX_CANDIDATES,
                ._pad = 0,
            };

            id<MTLCommandBuffer> cmd = [queue commandBuffer];
            id<MTLComputeCommandEncoder> enc = [cmd computeCommandEncoder];
            [enc setComputePipelineState:pipeline];
            [enc setBytes:&params length:sizeof(params) atIndex:0];
            [enc setBuffer:buf_seeds offset:0 atIndex:1];
            [enc setBuffer:buf_count offset:0 atIndex:2];
            [enc setBuffer:buf_over offset:0 atIndex:3];

            uint64_t total_threads = (seed_count + SEEDS_PER_THREAD - 1) / SEEDS_PER_THREAD;
            MTLSize grid_size = MTLSizeMake((NSUInteger)total_threads, 1, 1);
            MTLSize group_size = MTLSizeMake(tg_width, 1, 1);
            [enc dispatchThreads:grid_size threadsPerThreadgroup:group_size];
            [enc endEncoding];
            [cmd commit];
            [cmd waitUntilCompleted];
            if ([cmd status] != MTLCommandBufferStatusCompleted) {
                NSError *cmdErr = [cmd error];
                fprintf(stderr, "Metal dispatch failed: %s\n",
                        cmdErr ? [[cmdErr localizedDescription] UTF8String] : "unknown");
                fclose(fp);
                remove(part_path);
                free(part_path);
                free(verified);
                return 1;
            }

            uint32_t cand_count = *(uint32_t *)[buf_count contents];
            uint32_t overflow = *(uint32_t *)[buf_over contents];
            if (overflow || cand_count > MAX_CANDIDATES) {
                fprintf(stderr, "candidate buffer overflow (%u); rerun with smaller --batch-hi\n",
                        cand_count);
                fclose(fp);
                remove(part_path);
                free(part_path);
                free(verified);
                return 1;
            }

            if (cand_count > 0) {
                if (cand_count > verified_cap) {
                    verified_cap = cand_count;
                    MonumentRecord *next = (MonumentRecord *)realloc(
                        verified, verified_cap * sizeof(MonumentRecord));
                    if (!next) {
                        fprintf(stderr, "out of memory\n");
                        fclose(fp);
                        remove(part_path);
                        free(part_path);
                        free(verified);
                        return 1;
                    }
                    verified = next;
                }
                const uint64_t *cands = (const uint64_t *)[buf_seeds contents];
                size_t kept = 0;
                for (uint32_t j = 0; j < cand_count; ++j) {
                    MonumentRecord rec;
                    if (mcsf_check_monument_quad(cands[j], radius, max_d2, &rec)) {
                        verified[kept++] = rec;
                    }
                }
                if (kept > 1) {
                    qsort(verified, kept, sizeof(MonumentRecord), cmp_record);
                }
                for (size_t j = 0; j < kept; ++j) {
                    if (!write_le_record(fp, &verified[j])) {
                        fprintf(stderr, "write failed: %s\n", strerror(errno));
                        fclose(fp);
                        remove(part_path);
                        free(part_path);
                        free(verified);
                        return 1;
                    }
                    if (verified[j].meta == 3U) {
                        total_l3++;
                    }
                }
                total_hits += kept;
            }
            cur += chunk;
        }

        free(verified);
        if (fflush(fp) != 0 || fclose(fp) != 0) {
            fprintf(stderr, "flush/close failed: %s\n", strerror(errno));
            remove(part_path);
            free(part_path);
            return 1;
        }
        if (rename(part_path, out_path) != 0) {
            fprintf(stderr, "rename %s -> %s failed: %s\n", part_path, out_path, strerror(errno));
            remove(part_path);
            free(part_path);
            return 1;
        }
        free(part_path);

        printf("monument-quads radius %g hi %u..%u: %llu bases (L3: %llu)\n",
               radius, hi_start, hi_end,
               (unsigned long long)total_hits,
               (unsigned long long)total_l3);
        return 0;
    }
}
