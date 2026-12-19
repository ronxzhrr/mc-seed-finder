# Architecture

`mc-seed-finder` is structured as a layered Rust workspace paired with a **File-as-Contract** multi-stage pipeline (`L0 -> L5`) and standalone Python/CUDA companions. Every stage consumes and emits simple, inspectable binary or JSONL files so CPU, SIMD, GPU, and optional Java server verification compose without tight runtime coupling.

## Workspace Crate Layering

```text
                       +----------------------+
                       |    mc-seed-finder    |  (crates/cli)
                       | CLI, presets, rank,  |
                       | pool, scout, search  |
                       +----------+-----------+
                                  |
             +--------------------+--------------------+
             |                    |                    |
             v                    v                    v
        +---------+          +---------+          +---------+
        |   tui   |          | engine  |          |   map   |
        +----+----+          +----+----+          +----+----+
             |                    |                    |
             +------+------+------+------+------+------+
                    |      |      |      |      |
                    v      v      v      v      v
                 +----+ +----+ +------+ +----+ +-----+
                 |spec| |lowy| |nether| |biom| |     |
                 +----+ +--+-+ +---+--+ +--+-+ |     |
                           |       |       |   |     |
                           +-------+---+---+---+     |
                                       |             |
                                       v             |
                                  +---------+        |
                                  |  mcrng  |<-------+
                                  +---------+
```

| Crate | Path | Responsibility |
| :--- | :--- | :--- |
| `mcrng` | `crates/mcrng` | Java LCG (`Random`), `Xoroshiro128++`, octave salt tables, `RandomSpread` structure placement math, and shared Perlin / DoublePerlin noise core. Zero external dependencies. |
| `biome` | `crates/biome` | Overworld 1.20–26.4 climate noise sampling (temperature, humidity, continentalness, erosion, weirdness, depth), spline evaluation, and versioned multi-noise biome lookup trees. |
| `nether` | `crates/nether` | Nether biome sampling and vanilla Nether fortress piece generation (`moveInsideHeights`, bounding-box connectivity, crossroads/chain extraction). |
| `lowy` | `crates/lowy` | Java 1.21.x terrain density, phase-1 cave-entrance prefilter (`Y = -50..-40`), phase-2 63-column footprint height/carver/aquifer evaluation, 1.18+ ore veins, and per-chunk terrain caching. |
| `spec` | `crates/spec` | TOML condition specification parser, strict field/range/version validation (`deny_unknown_fields`), and human-readable `line L, column C` diagnostics. |
| `engine` | `crates/engine` | Multi-threaded Rayon search & locate engine, 48-bit structure quad solvers (`quad`, `monument`, `trial`), 2D Gauss-reduced lattice join (`lattice`), pool binary/JSONL I/O (`pool`), witch AFK volume solver (`afk`), slime/geode/biome-disc finders, and known-seed `scout` scanners. |
| `map` | `crates/map` | Overworld 1:4–1:256 biome renderer, swamp-hut overlay markers, and 8-bit RGB PNG / P6 PPM encoders. |
| `tui` | `crates/tui` | Truecolor half-block (`▀`) terminal map browser and interactive search screen, plus deterministic headless `--frame` / `--keys` test rendering. |
| `mc-seed-finder` | `crates/cli` | Binary entry point exposing `check`, `search`, `locate`, `presets`, `biome`, `map`, `tui`, `scout`, `pool`, and `rank`. |

## The `L0 -> L5` File-as-Contract Pipeline

Rather than running one monolithic search over $2^{64}$ world seeds, deep technical Minecraft hunts narrow the search space through six explicit, resumable stages:

```text
[L0: 48-bit Structure Pools]   L0_witch.bin, L0_monument.bin, L0_trial.bin
              |                (16-byte LE records: seed48, score, meta)
              v
[L1: 2D Lattice Join]          L1_struct.jsonl  -->  pool seeds  -->  L1_seeds.jsonl
              |                (matches two L0 pools across region windows mod 2^48)
              v
[L2: 64-bit Biome Filtering]   search --matches (swamp, deep ocean, SSV, biome discs)
              |                (expands each surviving 48-bit base across 2^16 sisters)
              v
[L3: 64-bit Terrain & Volume]  low_y_hut phase-1/phase-2, quad witch AFK volume,
              |                known-seed scout (caves, veins, biomes, calcite)
              v
[L4: Ideal-Ceiling Ranking]    L4_godseeds.jsonl
              |                (0-100 ideal ceiling, Pareto frontier, Top-K buckets)
              v
[L5: Optional Java Confirm]    tools/stagec/confirm.py & interiors.py
                               (local vanilla server .jar: spawners, vaults, sponges)
```

### L0 — 48-bit Structure Pools (`L0_*.bin`)

- Headerless, sorted streams of fixed **16-byte little-endian records**:
  - `seed48: u64` (low 48 bits, `0..2^48`)
  - `score: u32` (enclosing radius in centi-blocks, `round(radius * 100)`)
  - `meta: u32` (pool-specific metadata; e.g., monument tier `2` or `3`)
- Because the format is headerless and sorted by `seed48`, sharded `--hi A..B` ranges concatenate byte-for-byte with `cat`.
- Writers publish atomically on Unix and Windows via a locked `.part` file (`O_NOFOLLOW` / `FILE_FLAG_OPEN_REPARSE_POINT`, `try_lock`, single-link check, `flush`, `sync_all`, `hard_link`, unlink `.part`) so an interrupted run never leaves a truncated pool behind.

### L1 — 2D Lattice Join (`L1_struct.jsonl`)

- Translating a `RandomSpread` structure pattern from region window `(0, 0)` to `(wx, wz)` shifts its 48-bit structure seed by `wx * X_STEP + wz * Z_STEP (mod 2^48)`.
- `engine::lattice` applies Gauss lattice basis reduction to compute a minimum-infinity-norm window `window_of(d)` in $O(1)$ arithmetic. The shortest nonzero lattice vector has infinity norm **12,354,965** regions, guaranteeing a unique join offset whenever `2 * (RA + RB) < 12,354,965`.
- A uniform grid over the reduced fundamental parallelogram joins two L0 pools in near-linear time and outputs joined families (`L1_struct.jsonl`), which `pool seeds` lazily expands into `[seeds] file` JSONL rows.

### L2 & L3 — 64-bit Biome, Terrain, and Resource Filtering

- Surviving 48-bit structure seeds expand across their $2^{16}$ upper-bit sisters only when a condition depends on the full 64-bit world seed (biomes, terrain, geodes).
- Cheap gates always run before expensive ones:
  - `low_y_hut` runs the 1.21.x phase-1 cave-entrance prefilter (`erosion`, `temperature`, `ridge`, `entrance`, `cheese`, `continentalness`, `floodedness`) before biome checks and phase-2 63-column footprint evaluation, eliminating >99.99% of candidate huts before full terrain generation.
  - `structure_cluster` and `monument_cluster` deduplicate overlapping 2x2 windows and cache per-seed biome lookups.
  - `search` supports wave-based atomic checkpoints (`--checkpoint`) with SHA-256 input fingerprinting for seed files and live JSONL progress telemetry (`--live`).

### L4 — Ideal-Ceiling & Pareto Ranker (`L4_godseeds.jsonl`)

- `mc-seed-finder rank` merges multiple JSONL hit files and Stage C confirmations by signed 64-bit `seed`.
- Each active category scores on an absolute **0–100 ideal ceiling** (`ideal_score`) weighted by distance decay (`score = ideal_score * D`), rather than batch-relative percentiles that drift between runs.
- Extreme outliers (`avg_y <= -55`, `monument tier >= 3`, `trial_spawner >= 80`) earn the `jackpot` tag and bypass `min_ideal_score` and `sister_cap`.
- Survivors are selected from the union of jackpots, a 6-axis Pareto frontier, and six specialized Top-K buckets (`overall`, `ultra_low_y`, `max_trial`, `best_monument`, `compact_hub`, `lowy_river`).

### L5 — Optional Local Java Server Verification (`tools/stagec/`)

- Jigsaw expansion (trial chambers), carved caves, and exact monument interiors depend on full vanilla chunk generation.
- `tools/stagec/` drives a **user-supplied** local vanilla Minecraft server `.jar` in offline mode (`127.0.0.1`, `spawnChunkRadius 0`), forceloads only the candidate chunk windows, flushes region files (`.mca`/`.mcc`), and tallies block inventories (`trial_spawner`, `vault`, `wet_sponge`, `gold_block`, etc.) back into the JSONL stream for re-ranking.
- No Minecraft `.jar` is ever bundled, downloaded, or distributed by `mc-seed-finder`.

## Compute Backend Contract

`mc-seed-finder` separates mathematical definitions from hardware execution via `--backend auto|scalar|simd|gpu|hybrid` (or `MC_BACKEND`):

1. **Bit-Exact Pure CPU SIMD (`auto` / `simd` / `scalar`)**:
   - Hot Perlin/DoublePerlin and terrain density loops provide zero-dependency SIMD kernels alongside a portable scalar reference path (`crates/mcrng/src/simd.rs`).
   - `auto` dispatches to the best supported instruction set on the host (`aarch64` NEON or `x86_64` AVX2) and falls back cleanly to scalar.
   - `scalar` and `simd` use explicit non-FMA IEEE-754 operations and are verified for bit-for-bit identical floating-point results across test fixtures.
2. **Native GPU & CPU + GPU Hybrid L0 Acceleration (`tools/metal/` & `tools/cuda/`)**:
   - Full $2^{48}$ ocean monument quad enumeration is embarrassingly parallel over 48-bit LCG states.
   - **macOS Metal (`tools/metal/monument_quads.m`)**: runs the 48-bit integer LCG prefilter on Apple Silicon / macOS Metal GPUs and verifies surviving candidates on the CPU in exact IEEE-754 `f64` via `tools/cuda/monument_core.h`. Built with system `clang` (`bash tools/metal/build.sh`).
   - **Linux & Windows NVIDIA CUDA (`tools/cuda/monument_quads.cu`)**: shares `tools/cuda/monument_core.h` (verified on CPU via `tests/verify-cuda-monument-core.sh`) and compiles with `--fmad=false` (`bash tools/cuda/build.sh` on Linux, `tools\cuda\build.cmd` on Windows) for exact IEEE-754 `f64` parity on T4, L4, A100, H100, and RTX GPUs.
   - `--backend gpu` delegates `pool monument-quads` to the platform GPU helper; `--backend hybrid` splits `--hi A..B` into two contiguous slices executed concurrently on CPU Rayon and the GPU helper (`MC_GPU_SPLIT`), publishing one sorted, byte-identical 16-byte `L0_monument.bin` atomically.
3. **Desktop Control Panel (`tools/control/`)**:
   - A stdlib Python 3.10+ / Tk frontend (`panel.py`) and headless runner (`runner.py`) orchestrate the compiled `mc-seed-finder` binary over generated TOML specs, supporting weighted profiles, pruning by upper-bound score, local micro-benchmarks, and resumable ledgers.
