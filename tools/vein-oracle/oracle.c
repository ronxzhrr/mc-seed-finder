// https://github.com/xpple/cubiomes c46948910da94c7a1cd4747ac1db78474dc1a531
// MIT License, Copyright (c) 2020 Cubitect. See the notice in crates/lowy/src/veins.rs.
// Writes one byte per getOreVeinBlockAt result (255 for -1) to stdout and a
// sample of the four scaled double-Perlin outputs to the file in argv[1].
// argv[2] receives coarse scores for the CLI test's 64x64 windows.
// Rebuild and regenerate from the repository root on Linux. Section GC drops
// unrelated structure functions. -fwrapv preserves getSeedAt's Java overflow.
// Use the audited xpple/cubiomes checkout. On macOS replace -Wl,--gc-sections
// with -Wl,-dead_strip in the compile command.
//   C="${CUBIOMES_DIR:?Set CUBIOMES_DIR to an xpple/cubiomes c46948910d checkout}"
//   # If cloning fresh: git clone https://github.com/xpple/cubiomes.git "$C"
//   # git -C "$C" checkout --detach c46948910da94c7a1cd4747ac1db78474dc1a531
//   mkdir -p out tests/fixtures/ore-veins
//   cc -O2 -w -ffp-contract=off -fwrapv -ffunction-sections -Wl,--gc-sections -I"$C" -o out/vein-oracle tools/vein-oracle/oracle.c "$C/finders.c" "$C/noise.c" -lm
//   out/vein-oracle tests/fixtures/ore-veins/noises.tsv tests/fixtures/ore-veins/coarse.tsv > tests/fixtures/ore-veins/ids.bin
#include "finders.h"
#include <stdio.h>

static uint64_t state = 1;

static int draw(int min, int count) {
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return min + (int)(state % count);
}

static int coarse(const char *path) {
    OreVeinParameters p;
    if (!initOreVeinNoise(&p, 5, MC_1_18)) return 1;
    FILE *out = fopen(path, "w");
    if (!out) return 1;
    fprintf(out, "# tools/vein-oracle/oracle.c seed 5 radius 128 stride 4: x z ore raw\n");
    for (int x = -128; x < 128; x += 64) {
        for (int z = -128; z < 128; z += 64) {
            if ((x+32)*(x+32) + (z+32)*(z+32) > 128*128) continue;
            int ore = 0, raw = 0;
            for (int a = x; a < x+64; a += 4)
                for (int b = z; b < z+64; b += 4)
                    for (int y = -60; y <= 50; y += 4) {
                        int id = getOreVeinBlockAt(a, y, b, &p);
                        ore += id == IRON_ORE || id == COPPER_ORE;
                        raw += id == RAW_IRON_BLOCK || id == RAW_COPPER_BLOCK;
                    }
            fprintf(out, "%d\t%d\t%d\t%d\n", x, z, ore, raw);
        }
    }
    return ferror(out) || fclose(out);
}

int main(int argc, char **argv) {
    FILE *out = argc == 3 ? fopen(argv[1], "w") : NULL;
    if (!out) return 1;
    fprintf(out, "# tools/vein-oracle/oracle.c generates this file and ids.bin (100000 points per seed, xorshift64).\n");
    fprintf(out, "# seed\tx\ty\tz\tore_veininess\tore_vein_a\tore_vein_b\tore_gap\n");
    const int64_t seeds[] = {0, 123456789, -42};
    for (int i = 0; i < 3; i++) {
        OreVeinParameters p;
        if (!initOreVeinNoise(&p, seeds[i], MC_1_18)) return 1;
        for (int j = 0; j < 100000; j++) {
            int x = draw(-30000, 60001);
            int y = draw(-64, 125);
            int z = draw(-30000, 60001);
            if (putchar((uint8_t)getOreVeinBlockAt(x, y, z, &p)) == EOF) return 1;
            if (j < 256) {
                fprintf(out, "%lld\t%d\t%d\t%d\t%.17g\t%.17g\t%.17g\t%.17g\n",
                    (long long)seeds[i], x, y, z,
                    sampleDoublePerlin(&p.oreVeininess, x*1.5, y*1.5, z*1.5),
                    sampleDoublePerlin(&p.oreVeinA, x*4, y*4, z*4),
                    sampleDoublePerlin(&p.oreVeinB, x*4, y*4, z*4),
                    sampleDoublePerlin(&p.oreGap, x, y, z));
            }
        }
    }
    return ferror(out) || fclose(out) || fflush(stdout) || coarse(argv[2]);
}
