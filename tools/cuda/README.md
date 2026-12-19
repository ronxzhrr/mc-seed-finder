# CUDA L0 Pool Acceleration (`tools/cuda/`)

Standalone MIT-licensed NVIDIA CUDA accelerator for `mc-seed-finder pool monument-quads` on Linux and Windows, following the File-as-Contract format (headerless sorted 16-byte little-endian records: `seed48: u64, score: u32, meta: u32`).

Outputs are **byte-for-byte identical** to `mc-seed-finder pool monument-quads` and feed directly into `mc-seed-finder pool join` on macOS, Linux, or Windows.

## Supported GPUs

All modern NVIDIA architectures work with the same source:
- **T4** (`sm_75`), **RTX 20xx/30xx/40xx** (`sm_75`–`sm_89`) — integer LCG + early-exit runs at full speed (double-precision circle check runs on < 1 in 2,000,000 seeds).
- **L4** (`sm_89`) — cloud / workstation GPU.
- **A100** (`sm_80`) / **H100** (`sm_90`) — datacenter GPU.

## Build (Linux or Windows with NVIDIA CUDA Toolkit)

Use the helper script to auto-detect your attached GPU architecture (`--fmad=false` preserves exact IEEE-754 `f64` parity with Rust):

```bash
bash tools/cuda/build.sh
```

On Windows (Command Prompt with `nvcc` on `PATH`):

```bat
tools\cuda\build.cmd
```

This builds `target/release/monument-quads-cuda` (or `target\release\monument-quads-cuda.exe` on Windows; override architecture with `CUDA_ARCH=sm_89` or output path as the first argument).

## Run via `mc-seed-finder` (Pure GPU or CPU + GPU Hybrid)

Once `target/release/monument-quads-cuda` is built, `mc-seed-finder` discovers it automatically:

```bash
# Pure GPU offload
mc-seed-finder --backend gpu pool monument-quads --radius 160 --hi 0..4194304 --out out/pools/L0_mon_000.bin

# CPU + GPU hybrid (splits --hi across CPU and CUDA GPU concurrently; tune via MC_GPU_SPLIT)
mc-seed-finder --backend hybrid pool monument-quads --radius 160 --hi 0..4194304 --out out/pools/L0_mon_000.bin
```

Or invoke the standalone binary directly:

```bash
# L3 true quads only (radius <= 128, faster early exit)
./target/release/monument-quads-cuda --radius 128 --hi 0..268435456 --out L0_monument_L3.bin
```

## Local CPU Parity Verification (no GPU needed)

`monument_core.h` is shared between CUDA device code, macOS Metal host verification, and standard C11:

```bash
bash tests/verify-cuda-monument-core.sh
```
