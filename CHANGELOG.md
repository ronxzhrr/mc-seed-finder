# Changelog

## Unreleased

- **Map structure layers**: `map --layers hut,slime,monument,fortress` adds slime chunks, ocean monuments and swamp hut AFK points (monument area counts footprint columns within 128 blocks, max 13456), and Nether fortress pieces grouped by kind to stdout. `--dimension nether` draws Nether biomes, and `--afk LAYER:X,Z` scores that layer at a fixed point instead of searching. The control panel's seed map draws them with a checkbox per layer, a 主世界 / 地獄 switch and one checkbox per fortress piece group, and opens a hit at its own AFK point. A structure list beside the map jumps to each hut, monument, fortress or AFK point; `map --scale` now takes 1 to 256 (each step x2) and the wheel zooms around the cursor; huts, monuments and fortresses become fixed-size icons when their box would be under 6 pixels. Fortress pieces carry `start`, the centre of their fortress's start piece.

- **Seed map tab**: The control panel shows a seed's biome map with hit structures marked; pan, zoom, click to copy `/tp`, save PNG. Hover names the biome under the cursor, a legend lists the biomes in view, and a checkbox hides the structures. `map --ids PATH` writes the biome id of each pixel and `--no-huts` leaves the hut squares out of the image.

- **Windows exe icon**: `build-windows.cmd` links `assets/logo/SeedFinder.res` into `SeedFinder.exe` with the MSVC toolchain, so Explorer, shortcuts and the taskbar show the layered-cube icon. GNU toolchains build without it. `tools/logo/make-win-icon.py` packs the `.ico` and `.res` with no Windows SDK; CI builds the exe through the script and checks every icon image is inside.

- **App icon in use**: `SeedFinder.app` shows the layered-cube icon (`assets/logo/SeedFinder.icns`, named in `Info.plist`), and the control panel window uses it in the title bar, taskbar and Dock on every OS. `tools/logo/make-icns.sh` rebuilds the icon files; CI checks the bundle on macOS.

- **App logo**: an isometric pixel cube in three stacked layers (Overworld grass on top, Nether, End stone at the bottom) in `assets/logo/`, with a side-by-side slab variant. `tools/logo/cube.py` regenerates the SVGs; `assets/logo/logo-canvas.html` is the Strata design file. Not yet wired into the app bundle.

- **macOS app (`SeedFinder.app` in a `.dmg`)**: The desktop control panel ships with its own Python, Tk and engine, so Apple silicon users need no Python or Rust; results go to `~/SeedFinder`. Built by `tools/control/build-macos-app.sh` and attached to each GitHub Release with its checksum. Ad-hoc signed, not notarized.

- **Windows Stage C tests**: tally error tests build expected paths with `Path`, matching the backslash paths printed on Windows.

- **Windows control panel timing**: filter cost uses `time.perf_counter()`, so fast filters no longer measure 0 ms on Windows and the adaptive order stays right; the checkpoint test closes its SQLite connection.

- **Windows CI fix**: `.gitattributes` keeps LF line endings in every checkout, so fixture-parsing tests (`biome_disc`, `disc_scan_matches_oracle`, `locate_biome_disc`) pass on Windows runners.

- **Official Windows Support (`x86_64-pc-windows-msvc` / `x86_64-pc-windows-gnu`)**: Implemented zero-dependency Win32 `kernel32` backends for atomic pool publication (reparse-point rejection + link-count check + lock + hard-link), local timestamps for default `map`/`rank`/`tui` paths (`GetLocalTime`), graceful `Ctrl-C`/`Ctrl-Break`/`Close` checkpoint cancellation (`SetConsoleCtrlHandler`), and interactive `tui` via the Windows Console API; fixed Stage C `server.py` and desktop ledger locking for Windows; added `tools/cuda/build.cmd`, `windows-latest` CI verification, and `windows-x86_64.zip` GitHub Release packaging.

## v0.1.0 (macOS & Linux)

- **Pure CPU SIMD & Compute Backends (`--backend` / `MC_BACKEND`)**: Added zero-dependency bit-exact `aarch64` NEON and `x86_64` AVX2 noise kernels plus 4-wide batched `low_y_hut` phase-1 evaluation (`--backend auto|simd|scalar`).
- **Native GPU & CPU + GPU Hybrid L0 Monument Pools**: Added native macOS Metal (`tools/metal/`) and Linux NVIDIA CUDA (`tools/cuda/build.sh` + `monument_quads.cu`) helpers for `pool monument-quads`, wired into `--backend gpu` (pure GPU offload) and `--backend hybrid` (concurrent CPU + GPU split with `MC_GPU_SPLIT`), producing 16-byte `L0_monument.bin` pools byte-identical to CPU.
- **CLI Ergonomics (`presets`, `--preset`, `scout all`)**: Added 6 built-in presets (`god-seed`, `quad-witch`, `quad-monument`, `quad-trial`, `fortress-ssv`, `low-y-hut`) and unified `scout all` reporting across caves, veins, biomes, and calcite.
- **Smart Desktop Filter Selection (`tools/control/`)**: Added rarity-scaled global scope presets (standard/expedition/extreme), Tier 1–3 dual god-seed recipes, prior-cost first-batch funnel ordering, live execution order display, and hardened launcher/ledger resume handling.
- **Public Release Docs, Examples & CI**: Added comprehensive `README.md`, `docs/spec-format.md`, `docs/architecture.md`, 20 structure reference sheets (`docs/ref/`), 5 validated `examples/*.toml`, `CONTRIBUTING.md`, repository hygiene checks, and macOS + Linux GitHub Actions CI/Release workflows.

### Earlier Development Highlights

- Search and locate report witch hut spawn volume and AFK positions, ocean monument quads and low hut heights.
- `rank` combines search hits and confirmed trial counts to find high-scoring seeds and standouts in each category.
- Search reads world or structure seeds from JSONL files and keeps pool scores and metadata in matched results.
- Count trial spawners and vaults around each matched chamber in a world generated by a local Java server.
- Generate scout windows on a local Java server and count blocks and surface materials in the saved world.
- Source files are rustfmt-clean, checked by a verify script.
- `scout biomes` ranks sites for a known seed by how much space the chosen biomes occupy below the surface.
- `scout calcite` ranks areas on stony peaks by how much surface calcite a known seed may have before carving.
- `scout caves` ranks build sites for a known seed by air volume before carving, with fluids and the largest connected air pocket; both scouts now share one window scan and break ties by straight-line distance, and veins score ore blocks only and flag terrain outside 1.21.x.
- `scout veins` ranks areas near a point by the number of iron and copper ore blocks in large veins for a known seed.
- Search and locate find the AFK spot near the most amethyst geode placements within a search radius of up to 100,000 blocks. Terrain remains unchecked.
- `slime_cluster` searches up to 100,000 blocks from the center, reports the condition and best AFK point, and filters seeds by the number of slime chunks within 128 blocks of that point.
- `lowy` reports blocks before carving, heights before and after carving, and six named terrain noises. It caches one chunk at a time for faster terrain scans.
- Find trial chamber clusters and save four-chamber seed pools using Java 1.21 and later placement rules, including rare redraws.
- Build monument quad pools with tiers based on the unrounded radius, join pools within the unique offset limit, and stream matching seeds and windows as JSON lines.
- Find the largest disc of your chosen biomes at a given height in the Overworld or Nether. Search up to 100,000 blocks from the center and measure disc and coverage radii from 1 to 2,048 blocks.
- The `lowy` phase 2 fixture adds two canyon-crossed swamp huts, so the canyon carver is checked against the oracle.
- Find joined Nether fortresses and rank them by how many crossroads meet your biome filter.
- The monument viability fixture adds 60 seeds of deep centers, so 44 rows test the area check alone.
- The engine finds nearby structure bases and joins two pools by region window, with lazy seed enumeration for each matching pair.
- The engine finds the AFK block that maximizes quad witch hut spawn volume using the four hut boxes at their measured floor heights.
- The engine filters ocean monument quads by checking each deep ocean center and the surrounding water against the full world seed.
- `lowy` phase 2 computes the 63 swamp hut footprint heights, their truncated average and the Y=62 flood count for Minecraft Java 1.21.x.
- The engine finds ocean monument placements in 2×2 region windows and ranks them by enclosing radius (L3 up to 128 blocks, L2 over 128 through 160), before biome checks.
- `pool quad-huts --radius 128 --hi 0..65536` writes sorted structure seeds and enclosing radii in centi-blocks to `out/pools/L0_witch.bin` by default. Use a new `--out FILE` for each range.
- `lowy` phase 1 takes the cave check height (-50..=-40, the oracle default is -40), so huts with floors at -40..-49 are no longer rejected.

- The `lowy` crate filters Minecraft Java 1.21.x swamp hut origins for low floors using phase-1 noise checks at Y=-50.
- `search` ranks clusters by radius with `--top K`, saves rankings with `--checkpoint` on interruption, and with `--live`, `--top` or `--progress SECS` logs each hit (time since the last one) and heartbeats to stderr.
- The engine library (no CLI command yet) can solve four-hut placements in one region window and translate matching structure seeds to any other window.
- `locate` with a biome check scales with the hut count again: ±200,000 blocks went from 56 s to 2 s.
- `check`, `search` and `locate` over TOML specs; swamp hut and hut cluster conditions
- `structure_cluster` finds clusters on unaligned area edges; areas only need to cross a region border on both axes
- `locate` prints each `structure_cluster` pair once instead of once per overlapping window
- License changed from proprietary to MIT
- Swamp huts must sit in a swamp biome (cubiomes port, 1.20 to 26.4); `biome_check = false` keeps placement-only results; new `biome` command; 26.2+ version flag removed
- Specs accept the 26.x biome names `sulfur_caves`, `dappled_forest` and `ice_caves`
- Cluster search checks each hut's biome once per seed instead of once per window
- New `map` command draws a biome PNG or PPM with swamp huts marked; new `tui` command browses maps and runs searches in the terminal
- New `biomes_present` condition: a seed passes when every wanted biome appears inside a disc around a point, with `scale` and `y` options
- `search` can enumerate 48-bit structure seeds (`structure_range`) and expands to sister seeds only for biome checks; new `--matches` and `--checkpoint` flags
- `mcrng` holds the shared xoroshiro generator and octave salt table for `biome` and `lowy`; results are unchanged.
- `--top` no longer computes hut terrain volume it does not print.
- `search` with a seed file and `--matches` or `--top` locates each hit in parallel, with output order unchanged.
- The workspace compiles for Windows (`x86_64-pc-windows-gnu`). `tui` and pool files need Unix, search has no graceful Ctrl-C stop, and `map` and `rank` need `--out` on Windows.
- `mcrng::noise` shares the Perlin and DoublePerlin core between `biome` and `lowy` with explicit wrap and scaling modes; results are unchanged.
- `monument_cluster` scans the full area and uses `radius` as the maximum quad radius, so it accepts translated windows from `pool seeds`. Scan cost now grows with the area, not the radius.
- Add shared `[workspace.package]` metadata across all crates, `THIRD_PARTY_NOTICES.md`, per-crate third-party license files, and a Mojang non-affiliation notice in `README.md`.
- Add standalone CUDA ocean monument quad pool generator (`tools/cuda/`) for NVIDIA T4/L4/A100/H100 GPUs, producing 16-byte pool files byte-identical to `pool monument-quads`.
- `low_y_hut` runs the `lowy` phase-1 prefilter before swamp biome and phase-2 footprint checks when `biome_check = true` and `max_avg_y <= -40`, speeding wide scans from minutes to under a second per seed.
- `rank` scores seeds against an absolute 0–100 ideal-limit ceiling instead of batch rarity, separating monument radii within each tier, breaking full-volume witch ties by lower AFK height, and adding `ideal_score` and `min_ideal_score` audit filtering.
- Inspect ranked Java worlds with `python3 -I tools/stagec/interiors.py --help`. Trial reports keep vaults and raw counts, independently opt in to chamber_8 and encounter_4 towers, and support a verified stop target. Monument reports locate wet sponges and gold. Re-run rank on trial output to score effective towers.
- Run `python3 -I tools/control/panel.py` after `cargo build --release --locked` for the desktop control panel (Python 3.10+ with Tk). Configure ten finders, weighted profiles, benchmarks and timed search with checkpoints. Run saved profiles headlessly with `python3 -I tools/control/runner.py PROFILE.json`.
- Select a finder independently of enabling it, toggle it with Space and configure exact two- or three-hut spawn volume or two- and three-monument groups. Existing profiles retain radius scoring. The new Rust condition is `nearby_cluster`. On Windows with Rust and Python 3.10+ with Tk on PATH, run `tools\control\build-windows.cmd` and start `target\release\SeedFinder.exe` from the checkout.
