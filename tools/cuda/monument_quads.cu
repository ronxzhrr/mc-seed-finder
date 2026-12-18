/*
 * MIT License
 *
 * Universal NVIDIA CUDA (T4 / L4 / A100 / H100) generator for L0 ocean
 * monument quad pools. Emits sorted 16-byte little-endian records identical
 * to `mc-seed-finder pool monument-quads --radius R --hi A..B --out FILE`.
 *
 * Build (auto-detect attached GPU architecture, IEEE-754 f64 parity):
 *   nvcc -O3 -arch=native --fmad=false tools/cuda/monument_quads.cu -o monument_quads
 */
#include "monument_core.h"

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <errno.h>
#include <string>
#include <vector>

#define CUDA_CHECK(call)                                                      \
    do {                                                                      \
        cudaError_t err__ = (call);                                           \
        if (err__ != cudaSuccess) {                                           \
            std::fprintf(stderr, "CUDA error at %s:%d: %s\n", __FILE__,       \
                         __LINE__, cudaGetErrorString(err__));                \
            std::exit(1);                                                     \
        }                                                                     \
    } while (0)

static constexpr uint64_t SEEDS_PER_HI = 1ULL << 20;
static constexpr uint32_t MAX_HI = 1U << 28;
static constexpr uint32_t BLOCK_SIZE = 256;
static constexpr uint32_t SEEDS_PER_THREAD = 64;
static constexpr uint32_t DEFAULT_BATCH_HI = 4096; /* 2^32 seeds per launch */
static constexpr uint32_t MAX_HITS_PER_BATCH = 1U << 21; /* 2M records (~32 MB) */

__global__ void monument_quads_kernel(
    uint64_t seed_start,
    uint64_t seed_count,
    double max_radius,
    int32_t max_d2,
    MonumentRecord *out_buf,
    uint32_t out_cap,
    uint32_t *out_count,
    uint32_t *overflow_flag
) {
    uint64_t tid = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    uint64_t stride = (uint64_t)gridDim.x * blockDim.x;
    uint64_t base = tid * SEEDS_PER_THREAD;
    uint64_t step = stride * SEEDS_PER_THREAD;

    for (uint64_t offset = base; offset < seed_count; offset += step) {
        uint64_t limit = offset + SEEDS_PER_THREAD;
        if (limit > seed_count) {
            limit = seed_count;
        }
        for (uint64_t i = offset; i < limit; ++i) {
            MonumentRecord rec;
            if (mcsf_check_monument_quad(seed_start + i, max_radius, max_d2, &rec)) {
                uint32_t idx = atomicAdd(out_count, 1U);
                if (idx < out_cap) {
                    out_buf[idx] = rec;
                } else {
                    atomicExch(overflow_flag, 1U);
                }
            }
        }
    }
}

static bool parse_hi_range(const char *arg, uint32_t *lo, uint32_t *hi) {
    const char *dots = std::strstr(arg, "..");
    if (!dots || dots == arg || dots[2] == '\0') {
        return false;
    }
    char *end1 = nullptr;
    char *end2 = nullptr;
    unsigned long long a = std::strtoull(arg, &end1, 10);
    unsigned long long b = std::strtoull(dots + 2, &end2, 10);
    if (end1 != dots || *end2 != '\0' || a > b || b > MAX_HI) {
        return false;
    }
    *lo = (uint32_t)a;
    *hi = (uint32_t)b;
    return true;
}

static bool write_le_record(FILE *fp, const MonumentRecord &r) {
    uint8_t buf[16];
    for (int i = 0; i < 8; ++i) {
        buf[i] = (uint8_t)((r.seed48 >> (8 * i)) & 0xFFU);
    }
    for (int i = 0; i < 4; ++i) {
        buf[8 + i] = (uint8_t)((r.score >> (8 * i)) & 0xFFU);
        buf[12 + i] = (uint8_t)((r.meta >> (8 * i)) & 0xFFU);
    }
    return std::fwrite(buf, 1, 16, fp) == 16;
}

static void usage() {
    std::fprintf(
        stderr,
        "Usage: monument_quads --radius R --hi A..B --out FILE [--batch-hi N]\n"
        "  R in 0..=160 blocks; A..B selects high 28 bits (0 <= A <= B <= 268435456).\n"
        "  Writes sorted 16-byte LE records atomically via FILE.part.\n"
    );
}

int main(int argc, char **argv) {
    double radius = -1.0;
    uint32_t hi_start = 0;
    uint32_t hi_end = 0;
    bool has_hi = false;
    uint32_t batch_hi = DEFAULT_BATCH_HI;
    std::string out_path;

    for (int i = 1; i < argc; ++i) {
        if (std::strcmp(argv[i], "--help") == 0 || std::strcmp(argv[i], "-h") == 0) {
            usage();
            return 0;
        }
        if (i + 1 >= argc) {
            std::fprintf(stderr, "missing value for %s\n", argv[i]);
            return 2;
        }
        if (std::strcmp(argv[i], "--radius") == 0) {
            char *end = nullptr;
            radius = std::strtod(argv[++i], &end);
            if (*end != '\0' || !std::isfinite(radius) || radius < 0.0 || radius > MCSF_MON_MAX_R) {
                std::fprintf(stderr, "invalid --radius\n");
                return 2;
            }
        } else if (std::strcmp(argv[i], "--hi") == 0) {
            if (!parse_hi_range(argv[++i], &hi_start, &hi_end)) {
                std::fprintf(stderr, "invalid --hi A..B\n");
                return 2;
            }
            has_hi = true;
        } else if (std::strcmp(argv[i], "--out") == 0) {
            out_path = argv[++i];
        } else if (std::strcmp(argv[i], "--batch-hi") == 0) {
            char *end = nullptr;
            unsigned long v = std::strtoul(argv[++i], &end, 10);
            if (*end != '\0' || v == 0 || v > MAX_HI) {
                std::fprintf(stderr, "invalid --batch-hi\n");
                return 2;
            }
            batch_hi = (uint32_t)v;
        } else {
            std::fprintf(stderr, "unexpected argument %s\n", argv[i]);
            return 2;
        }
    }

    if (radius < 0.0 || !has_hi || out_path.empty()) {
        usage();
        return 2;
    }

    /* Never overwrite an existing published pool file. */
    FILE *exists = std::fopen(out_path.c_str(), "rb");
    if (exists) {
        std::fclose(exists);
        std::fprintf(stderr, "%s: already exists\n", out_path.c_str());
        return 2;
    }

    int device = 0;
    cudaDeviceProp prop;
    CUDA_CHECK(cudaGetDevice(&device));
    CUDA_CHECK(cudaGetDeviceProperties(&prop, device));
    std::fprintf(stderr, "GPU: %s (sm_%d%d, %d SMs)\n",
                 prop.name, prop.major, prop.minor, prop.multiProcessorCount);

    std::string part_path = out_path + ".part";
    FILE *fp = std::fopen(part_path.c_str(), "wb");
    if (!fp) {
        std::fprintf(stderr, "%s: %s\n", part_path.c_str(), std::strerror(errno));
        return 1;
    }

    MonumentRecord *d_buf = nullptr;
    uint32_t *d_count = nullptr;
    uint32_t *d_overflow = nullptr;
    CUDA_CHECK(cudaMalloc(&d_buf, (size_t)MAX_HITS_PER_BATCH * sizeof(MonumentRecord)));
    CUDA_CHECK(cudaMalloc(&d_count, sizeof(uint32_t)));
    CUDA_CHECK(cudaMalloc(&d_overflow, sizeof(uint32_t)));

    std::vector<MonumentRecord> host_buf;
    int32_t max_d2 = mcsf_max_diag_d2(radius);
    uint64_t total_hits = 0;
    uint64_t total_l3 = 0;

    uint32_t grid = (uint32_t)prop.multiProcessorCount * 32U;
    if (grid < 1024U) {
        grid = 1024U;
    }

    for (uint32_t cur = hi_start; cur < hi_end; ) {
        uint32_t chunk = hi_end - cur;
        if (chunk > batch_hi) {
            chunk = batch_hi;
        }
        uint64_t seed_start = (uint64_t)cur * SEEDS_PER_HI;
        uint64_t seed_count = (uint64_t)chunk * SEEDS_PER_HI;

        CUDA_CHECK(cudaMemset(d_count, 0, sizeof(uint32_t)));
        CUDA_CHECK(cudaMemset(d_overflow, 0, sizeof(uint32_t)));

        monument_quads_kernel<<<grid, BLOCK_SIZE>>>(
            seed_start, seed_count, radius, max_d2,
            d_buf, MAX_HITS_PER_BATCH, d_count, d_overflow
        );
        CUDA_CHECK(cudaGetLastError());
        CUDA_CHECK(cudaDeviceSynchronize());

        uint32_t h_count = 0;
        uint32_t h_overflow = 0;
        CUDA_CHECK(cudaMemcpy(&h_count, d_count, sizeof(uint32_t), cudaMemcpyDeviceToHost));
        CUDA_CHECK(cudaMemcpy(&h_overflow, d_overflow, sizeof(uint32_t), cudaMemcpyDeviceToHost));

        if (h_overflow || h_count > MAX_HITS_PER_BATCH) {
            std::fprintf(stderr, "buffer overflow (%u hits); rerun with smaller --batch-hi\n", h_count);
            std::fclose(fp);
            std::remove(part_path.c_str());
            return 1;
        }

        if (h_count > 0) {
            host_buf.resize(h_count);
            CUDA_CHECK(cudaMemcpy(
                host_buf.data(), d_buf,
                (size_t)h_count * sizeof(MonumentRecord), cudaMemcpyDeviceToHost
            ));
            std::sort(host_buf.begin(), host_buf.end(),
                      [](const MonumentRecord &a, const MonumentRecord &b) {
                          return a.seed48 < b.seed48;
                      });
            for (const auto &r : host_buf) {
                if (!write_le_record(fp, r)) {
                    std::fprintf(stderr, "write failed: %s\n", std::strerror(errno));
                    std::fclose(fp);
                    std::remove(part_path.c_str());
                    return 1;
                }
                if (r.meta == 3U) {
                    total_l3++;
                }
            }
            total_hits += h_count;
        }
        cur += chunk;
    }

    if (std::fflush(fp) != 0 || std::fclose(fp) != 0) {
        std::fprintf(stderr, "flush/close failed: %s\n", std::strerror(errno));
        std::remove(part_path.c_str());
        return 1;
    }
    if (std::rename(part_path.c_str(), out_path.c_str()) != 0) {
        std::fprintf(stderr, "rename %s -> %s failed: %s\n",
                     part_path.c_str(), out_path.c_str(), std::strerror(errno));
        return 1;
    }

    CUDA_CHECK(cudaFree(d_buf));
    CUDA_CHECK(cudaFree(d_count));
    CUDA_CHECK(cudaFree(d_overflow));

    std::printf("monument-quads radius %g hi %u..%u: %llu bases (L3: %llu)\n",
                radius, hi_start, hi_end,
                (unsigned long long)total_hits,
                (unsigned long long)total_l3);
    return 0;
}
