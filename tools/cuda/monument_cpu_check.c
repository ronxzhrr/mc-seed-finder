/*
 * MIT License
 *
 * Host CPU test harness for tools/cuda/monument_core.h.
 * Compiles with standard C11 (no NVIDIA GPU required) and emits the exact
 * 16-byte little-endian pool format so CI / local machines can verify
 * byte-for-byte parity against `mc-seed-finder pool monument-quads`.
 */
#include "monument_core.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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

int main(int argc, char **argv) {
    if (argc != 5) {
        fprintf(stderr, "Usage: %s <radius> <hi_start> <hi_end> <out_file>\n", argv[0]);
        return 2;
    }
    double radius = strtod(argv[1], NULL);
    uint64_t hi_start = strtoull(argv[2], NULL, 10);
    uint64_t hi_end = strtoull(argv[3], NULL, 10);
    FILE *fp = fopen(argv[4], "wb");
    if (!fp) {
        fprintf(stderr, "%s: %s\n", argv[4], strerror(errno));
        return 1;
    }
    int32_t max_d2 = mcsf_max_diag_d2(radius);
    uint64_t count = 0;
    for (uint64_t hi = hi_start; hi < hi_end; ++hi) {
        uint64_t base = hi << 20;
        for (uint64_t lo = 0; lo < (1ULL << 20); ++lo) {
            MonumentRecord rec;
            if (mcsf_check_monument_quad(base + lo, radius, max_d2, &rec)) {
                if (!write_le_record(fp, &rec)) {
                    fclose(fp);
                    return 1;
                }
                count++;
            }
        }
    }
    fclose(fp);
    printf("cpu-check radius %g hi %llu..%llu: %llu bases\n",
           radius, (unsigned long long)hi_start, (unsigned long long)hi_end,
           (unsigned long long)count);
    return 0;
}
