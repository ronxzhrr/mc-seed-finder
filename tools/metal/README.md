# macOS Metal GPU Accelerator (`L0_monument`)

Native macOS Metal compute accelerator for `mc-seed-finder pool monument-quads`.

- **Architecture**: GPU prefilter + CPU exact verification.
  - **Metal GPU**: runs the 48-bit integer LCG monument placement and 2x2 diagonal bounds across Apple Silicon / macOS GPU threads (with zero CPU usage during dispatch).
  - **CPU**: verifies every surviving candidate in exact IEEE-754 `f64` using [`tools/cuda/monument_core.h`](../cuda/monument_core.h), producing 16-byte little-endian `L0_monument.bin` records byte-identical to `mc-seed-finder pool monument-quads`.
- **Dependencies**: Built-in macOS Command Line Tools (`clang` + Metal/Foundation frameworks). Zero third-party dependencies.

## Build

```bash
bash tools/metal/build.sh
```

This builds `target/release/monument-quads-metal`. Once built, `mc-seed-finder` discovers it automatically for both pure-GPU and CPU+GPU hybrid runs:

```bash
# Pure Metal GPU offload (leaves CPU cores idle)
target/release/mc-seed-finder --backend gpu pool monument-quads --radius 160 --hi 0..32768 --out out/pools/L0_monument.bin

# Concurrent CPU + Metal GPU hybrid (default 26% GPU / 74% CPU; tune with MC_GPU_SPLIT)
target/release/mc-seed-finder --backend hybrid pool monument-quads --radius 160 --hi 0..32768 --out out/pools/L0_monument.bin
```

## Parity Verification

```bash
bash tests/verify-metal-monument.sh
```
