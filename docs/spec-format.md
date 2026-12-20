# Spec Format and CLI Contract

`check`, `search`, and `locate` read either a TOML spec file or a built-in `--preset <name>`. The `presets`, `biome`, `map`, `tui`, `scout`, `pool`, and `rank` subcommands take their inputs on the command line.

## CLI Overview

```sh
mc-seed-finder [--backend auto|scalar|simd] check (<spec.toml> | --preset <name>)
mc-seed-finder [--backend auto|scalar|simd] search (<spec.toml> | --preset <name>) [--matches] [--checkpoint PATH] [--top K] [--progress SECS] [--live]
mc-seed-finder [--backend auto|scalar|simd] locate (<spec.toml> | --preset <name>) --seed <seed>
mc-seed-finder presets
mc-seed-finder biome --version 1.21.4 --seed 123456789 [--dimension overworld|nether] --at 860220,16,708904
mc-seed-finder map --version 1.21.4 --seed 0 --center 0,0 --size 512x512 --scale 16 --out map.png
mc-seed-finder tui [SPEC.toml | --version 1.21.4 --seed 0]
mc-seed-finder scout <all|biomes|calcite|caves|veins> --seed 0 --version 1.21.4
mc-seed-finder [--backend auto|scalar|simd|gpu|hybrid] pool <quad-huts|trial-quads|monument-quads|join|seeds> ...
mc-seed-finder rank --in FILE [--in FILE ...] [--config rank.toml] [--top K] [--min-ideal-score N] [--out FILE]
```

## Compute Backend Selection (`--backend` / `MC_BACKEND`)

Select the compute backend with `--backend <mode>` (global CLI flag) or the `MC_BACKEND` environment variable. `--backend` overrides `MC_BACKEND`; the default is `auto`.

| Value | Behavior |
| :--- | :--- |
| `auto` | Pure CPU: automatically selects the fastest supported SIMD backend (NEON on `aarch64`, AVX2 on `x86_64`), falling back to scalar. |
| `scalar` | Pure CPU: forces the portable scalar implementation (useful for bit-exact parity checks and diagnostics). |
| `simd` | Pure CPU: explicitly requests the SIMD path (exits with code 2 if unavailable on the host CPU). |
| `gpu` | Pure GPU offload for `pool monument-quads` using the native macOS Metal helper (`tools/metal/build.sh` -> `monument-quads-metal`) or Linux/Windows NVIDIA CUDA helper (`tools/cuda/build.sh` / `tools\cuda\build.cmd` -> `monument-quads-cuda[.exe]`). Exits with code 2 on CPU-only subcommands. |
| `hybrid` | Concurrent CPU + GPU split for `pool monument-quads`: runs CPU Rayon on the lower slice of `--hi A..B` and the native Metal/CUDA GPU helper on the upper slice simultaneously, merging into one sorted, byte-identical `.bin` file. Exits with code 2 on CPU-only subcommands. |

Optional GPU helper environment variables:

- `MC_GPU_BIN`: explicit path to `monument-quads-metal` or `monument-quads-cuda` (otherwise discovered beside the `mc-seed-finder` binary, in `target/release/`, or on `PATH`).
- `MC_GPU_SPLIT`: float in `0.0..=1.0` giving the GPU share of `--hi A..B` in `--backend hybrid` mode (defaults to `0.26` on macOS and `0.85` on Linux/Windows).

All backends (`auto`, `scalar`, `simd`, `gpu`, `hybrid`) produce bit-exact / byte-identical outputs. Invalid `--backend`, `MC_BACKEND`, or `MC_GPU_SPLIT` values exit with code 2.

## Built-In Presets (`presets` / `--preset`)

Run `mc-seed-finder presets` to list all built-in presets with their descriptions and defaults. Any command that accepts a spec path (`check`, `search`, `locate`) also accepts `--preset <name>` in place of `<spec.toml>`:

| Preset | Focus |
| :--- | :--- |
| `god-seed` | Combined technical survival search (quad witch hut + ocean monument quad + low-Y swamp hut + Nether fortress crossroads). |
| `quad-witch` | 4-hut swamp hut cluster (`r <= 128`) with swamp biome verification and spawn volume/AFK calculation. |
| `quad-monument` | 4-monument ocean monument quad (`r <= 160`, deep-ocean + surrounding water viability). |
| `quad-trial` | 4-chamber Java 1.21+ trial chamber cluster (`r <= 160`). |
| `fortress-ssv` | Nether fortress crossroads group (`min_crossroads = 5`) inside `soul_sand_valley`. |
| `low-y-hut` | Java 1.21.x deep-cave low-Y swamp hut (`max_avg_y = -40`) with phase-1 prefilter and phase-2 footprint check. |

Giving both a `<spec.toml>` path and `--preset <name>`, or passing an unknown preset name, exits with code 2.

## `map`

```sh
mc-seed-finder map --version 1.21.4 --seed 0 --center 0,0 --size 512x512 --scale 16 --out map.png
```

Flags, all optional except `--version` and `--seed`:

| Flag | Default | Meaning |
| :--- | :--- | :--- |
| `--version V`, `--seed S` | required | Supported version; signed 64-bit seed |
| `--center X,Z` | `0,0` | Block at the center of the view |
| `--size WxH` | `512x512` | Pixels; each side `1..=4096` |
| `--scale S` | `16` | Blocks per pixel: `1`, `2`, `4`, `8`, `16`, `32`, `64`, `128`, or `256`. Below 4 several pixels share one biome quart (4 blocks) |
| `--y Y` | `64` | Block height the biome is sampled at |
| `--out PATH` | `out/<YYYYMMDD-HHMMSS>-map-<seed>/map.png` | `.png` (8-bit RGB) or `.ppm` (P6); parent folders are created |
| `--ids PATH` | none | Also write raw biome ids: w*h bytes, one u8 per pixel, row 0 north. Stdout JSON then adds "biomes": {"<id>": "<name>"} for ids in the grid |
| `--no-huts` | off | Leave the hut markers out of the image; stdout huts is unchanged |
| `--layers LIST` | none | Comma list of `hut`, `slime`, `monument`, `fortress`; adds the stdout keys below. The image is unchanged. `slime.chunks` is `null` above scale 16, `monuments` and `monument_afk` above scale 16, `fortress` above scale 4 |
| `--dimension D` | `overworld` | `overworld` or `nether`. Nether colours the image from Nether biomes (`--ids` names them) and has no huts; it allows only the `fortress` layer |
| `--afk LAYER:X,Z` | searched | Score one layer's AFK result (`LAYER` is `hut`, `slime` or `monument`) at this block column instead of searching; repeat for several layers, each once. Layers without one keep searching; a point for a layer not in `--layers` is ignored |

Each pixel shows the biome at its quart. Swamp huts that pass the swamp check and lie in the view get a black 3x3 marker (unless `--no-huts`). Row 0 is north.

Output: one JSON line on stdout, keys in this order: `path`, `width`, `height`, `scale`, `x0`, `z0`, `y`, `huts` (`[[x,z],...]`, sorted by `x` then `z`). `x0` and `z0` are the view's north-west block. Exit 0.

With `--layers`, these keys follow (after `biomes` when `--ids` is set), only for the layers asked for:

| Layer | Key | Value |
| :--- | :--- | :--- |
| `slime` | `slime` | `{"chunks": [[cx,cz],...] or null, "afk": {"x","z","count"}}`. `chunks` lists every slime chunk touching the view, `null` above scale 16. `afk` is `best_cluster` over the view centre with radius `min(w,h)/2 * scale` (at least 6); `count` is slime chunks whose centre is within 128 blocks. With `--afk slime:X,Z` the point is scored as given |
| `monument` | `monuments`, `monument_afk` | `monuments`: viable monument centres whose 58x58 footprint (centre -29..+28) touches the view. `monument_afk`: `{"x","z","area","count"}` or `null` with none in view. `area` is footprint columns within 128 blocks of the point (max 13456 for four, 3364 for one; the 24 sphere is ignored); the search takes monuments within 128 blocks of the view; `count` is the monuments that contribute |
| `hut` | `hut_afk`, `hut_boxes` | `hut_afk`: `{"x","y","z","blocks"}` or `null`: the best spawnable-block count over every 2 to 4 huts in view that can share a 128 sphere (hut height from the terrain sampler). With `--afk hut:X,Z` only the height is searched. `hut_boxes`: `[[x0,y0,z0,x1,y1,z1],...]`, one per entry of `huts` in the same order, the inclusive hut box (7x9 or 9x7 in x and z, whichever way the hut faces) from the same terrain sampler |
| `fortress` | `fortress` | `[{"kind","group","box":[x0,y0,z0,x1,y1,z1],"start":[x,z]},...]`: pieces touching the view, `start` the block x,z at the centre of that fortress's start piece (the same for every piece of one fortress), `kind` in snake case, `group` one of `crossroads` (start, crossing), `bridge` (bridge, stairs, entrance, room), `spawner` (throne), `wart` (wart_room), `corridor` (the rest); end pieces are left out |

Errors: one line on stderr, exit 2, checked in command-line order (first bad argument wins):

- `invalid --scale: use 1, 2, 4, 8, 16, 32, 64, 128 or 256`
- `invalid --size: each side 1..=4096`
- `unsupported version "<V>"`
- `invalid --out: use .png or .ppm`
- `invalid --center: use X,Z`
- `invalid --center: view leaves the block range`
- `unknown layer "<name>"`, `invalid --dimension: use overworld or nether`, `invalid --afk: use LAYER:X,Z` (also a repeated layer)
- `layer <name> is overworld only` (`slime`, `monument`, `hut` with `--dimension nether`), `layer fortress is nether only`

## `tui`

```sh
mc-seed-finder tui --version 1.21.4 --seed 0      # map screen
mc-seed-finder tui examples/quad-witch.toml       # search screen
```

Requires an interactive terminal with truecolor ANSI support (macOS, Linux, or Windows 10+ Terminal / ConHost). A spec path opens the Search screen; `--version` with `--seed` opens the Map screen. Giving both is an error.

Map screen: each cell shows two pixels (`▀`, north on top). The last line is the status line:
`seed S · V · 1:SC · centre X,Z · B`, where `B` is the biome at quart `(floor(X/4), 16, floor(Z/4))`.

| Key | Map screen |
| :--- | :--- |
| arrows | pan by a quarter of the view on that axis |
| `+` / `-` | zoom out / in by 4, within `1:4..1:256`, center kept |
| `g`, then `X,Z`, then Enter | jump there (`Esc` cancels; bad text does nothing) |
| `e` | export a 512x512 PNG of the current center and scale to the default `map` path |
| `q` | back to the Search screen, or quit |

Search screen: the search does not start automatically. Hits are listed as `seed <n>`, sorted, selected row marked `> `.
Status: `running|stopped|done · N hit(s) · M seeds · K seeds/s`.

| Key | Search screen |
| :--- | :--- |
| `s` | start, or stop a running search |
| Up / Down | select a hit |
| Enter | open the selected hit on the Map screen (center = spec area center, or `0,0`) |
| `q` | quit |

Headless test mode (no terminal required): `--frame WxH --keys "<tokens>" [--wait]`. Tokens are space-separated: one character, or `Left Right Up Down Enter Esc`; `""` means no keys. `--wait` waits for every worker after each key. Prints `H` lines of `W` characters (no color); the last is the status line. Exit 0.

## `biome`

```sh
mc-seed-finder biome --version V --seed S [--dimension overworld|nether] --at X,Y,Z [--at X,Y,Z ...]
```

Samples the version's biome table at 1:4 scale (`floor(block / 4)` per axis, so blocks `-4..-1` share a cell). The game's final 1:1 Voronoi zoom is omitted.

Each `--at` produces one JSON line in input order with the original block coordinates:

```json
{"x":860220,"y":16,"z":708904,"biome":"plains"}
```

## `pool`

- `mc-seed-finder pool quad-huts --radius R --hi A..B [--out FILE]`: writes every 48-bit structure seed with a quad swamp hut at region window `(0, 0)` whose 4 hut origins fit in a circle of radius `<= R` blocks. `--hi A..B` selects the high 28 bits of the seed, `B` excluded (`B <= 2^28`). Default `out/pools/L0_witch.bin`.
  - File format: headerless 16-byte little-endian records (`seed48: u64, score: u32, meta: u32`), sorted by `seed48`, no duplicates.
  - `score`: enclosing radius in centi-blocks, `round(radius * 100)`; lower is better. `meta` is `0`.
  - An existing `FILE` is never overwritten (exits non-zero). Ranges concatenate byte-for-byte.
  - Atomic publication (Unix and Windows): writes `<FILE minus extension>.part` without following symlinks/reparse points, locks it, verifies link count is 1, flushes and syncs, hard-links to `FILE`, and removes the side file.
  - Stdout: `quad-huts radius R hi A..B: N bases`.
- `mc-seed-finder pool trial-quads --radius R --hi A..B [--out FILE]`: quad trial chambers (Java 1.21+): 34-chunk regions (544 blocks), separation 12, salt `94251327`, Java `nextInt(22)` including rejected draws. Default `out/pools/L0_trial.bin`.
- `mc-seed-finder pool monument-quads --radius R --hi A..B [--out FILE]`: quad ocean monuments, `R` in `0..=160` blocks. Uses a `1e-9`-block tolerance on the unrounded enclosing radius. `score` = radius in centi-blocks; `meta` = tier from unrounded radius (`3` up to 128 blocks, `2` above 128 up to 160). Default `out/pools/L0_monument.bin`.
- `mc-seed-finder pool join --a FILE --ra RA --b FILE --rb RB [--out FILE]`: joins two pools across region windows. `RA`, `RB` are nonnegative integer radii in regions (512 blocks); `2*(RA+RB)` must be below `12354965`, else exit 2 (`invalid --ra/--rb: 2*(ra+rb) must be below 12354965`). Outputs JSON lines (`a`, `a_score`, `a_meta`, `b`, `b_score`, `b_meta`, `offset`, `seeds`, `ra`, `rb`). Default `out/pools/L1_struct.jsonl`.
  - Note: two pools sliced to the same small `--hi` range typically join to nothing because their seeds differ by less than a lattice step; join one full pool (e.g. full `quad-huts` `0..268435456`) against a sliced or full second pool.
- `mc-seed-finder pool seeds --in FILE [--limit N] [--out FILE]`: expands joined families to JSON lines (`seed48`, `a_window`, `b_window`, `a_score`, `a_meta`, `b_score`, `b_meta`), stdout by default; stops after `N` lines. Output is directly usable as `[seeds] file`.

## TOML Spec Example

```toml
version = "1.21.4"          # exact patch; must be in the supported list (1.20..1.21.11, 26.1..26.4)
biome_check = true          # optional, defaults to true for both search and locate

[seeds]                     # search input; ignored by locate
range = [0, 1000000]        # world seeds: inclusive start, exclusive end; start < end
# structure_range = [0, 1048576]   # or: 48-bit structure seeds, 0 <= start < end <= 2^48
# file = "candidates.jsonl"        # or: JSONL seed file, relative to spec dir or absolute (exactly one of the three)
threads = 0                 # 0 = all cores

[area]                      # default block bounds for every condition, inclusive
min = [-2048, -2048]
max = [2047, 2047]

[[condition]]
id = "quad"                 # optional, unique; used in output
type = "structure_cluster"
structure = "swamp_hut"
count = 4                   # 2..=4, from one 2x2 region window
radius = 128                # all chosen structures within this many blocks of one point

[[condition]]
type = "structure"          # at least one structure in the area
structure = "swamp_hut"
area = { min = [0, 0], max = [95, 511] }   # optional per-condition override

[[condition]]
type = "fortress_crossroads"
min_crossroads = 5
biome = "soul_sand_valley"
biome_clear_radius = 64

[[condition]]
type = "biomes_present"
center = [0, 0]
radius = 2000
scale = 16                  # optional: 4, 16 (default), 64, or 256
y = 64                      # optional: block height, default 64
biomes = "all"              # or a list of biome ids
exclude = ["deep_dark"]
```

## General Rules

- All conditions must hold (logical AND). At least one `[[condition]]` is required.
- Unknown keys, types, structures, or biomes, and unsupported versions exit with code 2.
- Parse errors start with `line L, column C:`. For a field inside a condition, `toml` points at its `[[condition]]` header.
- Supported versions: `1.20`..`1.20.6`, `1.21`..`1.21.11`, and `26.1`..`26.4`.

## Condition Reference

### `structure` and `structure_cluster`

- Structure positions are chunk origins `(chunk_x * 16, chunk_z * 16)`.
- `swamp_hut`: spacing 32, separation 8, salt `14357620`, linear spread. With `biome_check = true`, each hut must be in `swamp` at quart `(chunk_x * 4 + 2, 79, chunk_z * 4 + 2)` (reports `"unverified":["surface"]`; with `biome_check = false`, `"unverified":["biome"]`).
- `trial_chambers` (`structure_cluster` only, Java 1.21+): `count` `2..=4`, `radius` in blocks; spacing 34, separation 12, salt `94251327`. With `biome_check = true`, checks biome at the rotated start piece's generated Y (`"unverified":["jigsaw"]`; with `biome_check = false`, `["biome","jigsaw"]`).
- Cluster rule: checks every 2x2 region window touching the area; area must cross a region border on both axes (else exit 2). Picks the `count`-member subset with smallest enclosing circle `<= radius`. Each member set is reported once.
- For `structure = "swamp_hut"` with `count = 4`, `locate` and `search --matches` also emit `volume` (`0..=1764` spawnable blocks) and `afk` (`[x, y, z]`), omitted on `"sisters":"all"` lines. Optional `min_volume` (`0..=1764`) requires full world seeds even with `biome_check = false`.

### `monument_cluster`

- Keys: `count = 4` (required), `radius` (blocks, `>= 0`, required), `tier` (`2` or `3`, default `2`), optional `id`, `area`.
- Scans every 2x2 monument region window (512 blocks each) touching the area; all four centers must lie inside the area.
- `radius` caps the quad's enclosing-circle radius (not distance from origin). Tier 3 requires radius `<= 128`; tier 2 accepts up to `160`.
- `biome_check = true` verifies deep-ocean center and surrounding water checks for all four monuments, adding `viable = true` and `"unverified":["surface"]`.

### `nearby_cluster`

- Keys: `structure` (`"swamp_hut"` or `"monument"`), `count` (`2` or `3`), `radius` (blocks, required), optional `id`, `area`, `tier` (monument only), `min_volume` (swamp_hut only).
- `swamp_hut`: `radius` `0..=256`, optional `min_volume` `0..=441 * count`. Computes exact terrain-aware spawn `volume` and `afk` `[x, y, z]` (omitted on `"sisters":"all"` lines).
- `monument`: `radius` `0..=160`, optional `tier` (`2` or `3`, default `2`). Emits `subset` (`2` or `3`) alongside `center`, `members`, `radius`, `tier`, and `viable = true` when `biome_check = true`.

### `low_y_hut`

- Keys: `radius` (blocks, `>= 0`, required), `max_avg_y` (`-64..=0`, default `-40`), optional `id`, `area`.
- Checks swamp huts inside both `area` and `[-radius, radius]` on both axes.
- With `biome_check = true` and `max_avg_y <= -40`, runs the `lowy` phase-1 cave-entrance prefilter (`max_height = max_avg_y.clamp(-50, -40)`) before biome and phase-2 footprint checks, skipping >99.99% of huts on wide scans.
- Keeps huts with phase-2 `avg_y <= max_avg_y` (mean of 63 footprint heights truncated toward zero) and fewer than 63 flooded columns. Emits `condition`, `x`, `z`, `avg_y`.

### `biomes_present`

- Keys: `center`, `radius` (blocks), `scale` (`4`, `16`, `64`, or `256`; default `16`), `y` (default `64`), `biomes` (`"all"` or list of Overworld biome IDs), `exclude` (optional list). `area` is ignored.
- Side length `2 * ceil(radius / scale) + 1` must be `<= 4096`. Counts pixels whose quart satisfies `(4*qx - cx)^2 + (4*qz - cz)^2 <= radius^2`.
- Passes when every wanted biome appears in the disc; always evaluates the version's real biome tree even when `biome_check = false`.

### `fortress_crossroads`

- Keys: `min_crossroads` (`0..=10`, required), `biome` (optional), `biome_clear_radius` (`0..=512`, default `0`, requires `biome`), optional `id`, `area`.
- Selects Nether fortresses whose start chunk origin lies in `area`, applies vanilla `moveInsideHeights(48, 70)`, and transitively joins fortresses whose shifted piece boxes touch or overlap in 3D.
- Crossroads are `Start` or `BRIDGE_CROSSING` pieces. With `biome`, each crossroads qualifies when every quart in the inclusive square of `biome_clear_radius` around its box center matches `biome`.
- Emits `x`, `z`, `crossroads`, `crossroads_total`, `chain`, `fortresses`, optional `best`/`nearest`, and `unverified` (`["height"]` or `["height","voronoi"]`).

### `slime_cluster`

- Keys: `center` `[x, z]`, `radius` (`0..=100000`), `min_chunks`, optional `id`. `area` does not restrict the disc.
- Evaluates AFK candidates on the 8-block grid within `radius` of `center`, counting slime chunks whose center `(16*cx+8, 16*cz+8)` lies within 128 blocks horizontally. Depends only on the low 48 bits; emits `x`, `z`, `chunks`, `condition` with no `unverified`.

### `geode_cluster`

- Keys: `center` `[x, z]`, `radius` (`0..=100000`), `min_geodes`, optional `id`. `area` does not restrict the disc.
- Uses 1.18+ placement (full 64-bit seed, salt `20002`, 1/24 per chunk). Evaluates AFK candidates on the 8-block grid; counts geodes within 128 blocks horizontally. Emits `x`, `z`, `geodes`, `cracked`, `condition`, `"unverified":["terrain"]`.

### `biome_disc`

- Keys: `biomes` (nonempty list), `center` `[x, z]`, `radius` (`0..=100000`), `min_radius` (`1..=cap`); optional `dimension` (`overworld` default, or `nether`), `y` (`64`), `scale` (`4` or `16`, default `4`), `cap` (`1..=2048`, default `512`), `coverage_radius` (`1..=2048`) + `min_coverage` (`0..=1`, both or neither), `id`. Condition-level `area` is invalid.
- Runs even with `biome_check = false`. Emits `biomes`, `condition`, `radius`, `x`, `y`, `z`, optional `coverage`, `"unverified":["voronoi"]`.

## `scout`

Known-seed resource scouts (never used as a search gate):

```sh
mc-seed-finder scout <all|biomes|calcite|caves|veins> --seed S --version V [--center X,Z] [--radius R] [--window W] [--top N]
```

Common flags: `--center` defaults to `0,0` (within `±30,000,000`), `--window` is a multiple of 16 in `16..=256` (default `64`), `--top` is `1..=100` (default `10`). Windows are aligned to multiples of `W`, fit inside the world border, and have centers within `R` of `--center`.

- `scout all --seed S --version V [--center X,Z] [--radius R] [--window W] [--top N]`: runs the full known-seed scouting suite (`caves`, `veins`, `biomes`, `calcite`) and emits tagged JSON lines summarizing top windows for each resource category.
- `scout caves` (Java 1.21.x, default `--radius 2000`, `--y -64..64`): ranks windows by air volume before carving; emits `y`, `air`, `water` (water + lava), `pocket` (largest face-connected air component), `coarse`, `"unverified":["carvers"]`.
- `scout veins` (Java 1.18+, default `--radius 4000`, `--ore iron|copper|both`): port of cubiomes `getOreVeinBlockAt`; iron `y -60..=-8`, copper `y 0..=50`; scores ore blocks only in solid pre-carver terrain; emits `ore`, `iron`, `copper`, `raw_blocks`, `filler`, `coarse`, `"unverified":["interpolation","carvers"]` (plus `"terrain_version"` outside 1.21.x).
- `scout biomes` (Java 1.21.x, required `--biomes a[,b...]`, default `--radius 512`, `--y -64..320`): exact count (no coarse pass) of 4x4x4 quart cells matching the listed Overworld biomes below pre-carver surface; emits `y`, `biomes`, `cells`, `blocks`, `per_biome`, `"unverified":["voronoi"]`.
- `scout calcite` (Java 1.21.x, default `--radius 4000`): ranks estimated surface calcite columns in `stony_peaks` before carving; emits `columns`, `stony_peaks`, `coarse`, `"unverified":["calcite_rule","voronoi","carvers"]`.

## `rank`

```sh
mc-seed-finder rank --in FILE [--in FILE ...] [--config rank.toml] [--top K] [--min-ideal-score N] [--out FILE]
```

Merges JSONL search hits and Stage C confirmations by signed 64-bit `seed`, deduplicating exact matches and preserving unknown metadata.

- **Ideal-limit quality `Q` (`0..1`)**:
  - `witch`: `volume / 1764 * 0.90`; at full volume (`>= 1764`), low AFK `y` adds `((80 - y) / 144).clamp(0, 1) * 0.10`.
  - `monument`: full quads only (`subset` absent); tier 3 maps radius `128..64` to `0.85..1.00`, tier 2 maps `160..128` to `0.30..0.70`.
  - `low_y`: `((-40 - avg_y) / 18).clamp(0, 1)^1.5` (practical ceiling `-58`).
  - `fortress`: `crossroads <= 5` maps to `0..0.45` (plus up to `0.05` `chain` bonus at `crossroads == 5`); `6..10` maps linearly to `0.60..1.00`.
  - `trial`: `stagec.total.effective_trial_spawner / 80` (falling back to `stagec.total.trial_spawner / 80` on legacy confirmations; explicit `null` is unscored).
  - `slime`: `chunks / 30`; `geode`: `geodes / 20`; `biome_disc`: `coverage` (else `radius / 128`).
- **Ceiling normalization & distance decay**: active category weights normalize to a 100-point ideal ceiling (`share = 100 * w / active_weight`). Distance decay `D = 0.25 + 0.75 / (1 + (distance / d0)^1.5)` (`d0` default `100000`). Per category: `ideal_score = share * Q`, `score = ideal_score * D`.
- **Jackpot & audit gate**: any seed with `avg_y <= -55`, `monument tier >= 3`, or `trial_spawner >= 80` is tagged `jackpot` and bypasses both `min_ideal_score` and `sister_cap` (default `2` per low 48 bits).
- **Pareto & buckets**: 6-axis Pareto frontier (`witch Q`, `-avg_y`, `trial spawners`, `monument Q`, `crossroads`, `-hub radius`) plus Top-K (default 20) buckets: `overall`, `ultra_low_y`, `max_trial`, `best_monument`, `compact_hub`, `lowy_river`.
- **Output**: default `out/YYYYMMDD-HHMMSS-rank/L4_godseeds.jsonl`. TOML config keys: `top`, `d0`, `sister_cap`, `min_ideal_score`, `[w]`, `[jackpot]`.

## Stage C (Optional Local Java Server Verification)

Python 3.10+ stdlib helpers under `tools/stagec/` verify candidate windows against a locally supplied vanilla Java 1.21.4 server `.jar`. No Minecraft server binary is bundled or downloaded; `--accept-eula` must be passed explicitly.

- `python3 -I tools/stagec/server.py --jar PATH --java PATH|NAME --world DIR --seed S --windows FILE [--accept-eula] [--timeout 900] [--xmx 4G]`
- `python3 -I tools/stagec/tally.py --region DIR --windows FILE [--ymin -64] [--ymax 319]`
- `python3 -I tools/stagec/confirm.py --jar PATH --java PATH|NAME --worlds DIR --matches FILE [--seed S] [--top N] [--blocks trial_spawner,vault] [--box 256] [--ymin -64] [--ymax 40] [--accept-eula] [--timeout 1800] [--xmx 4G]`
- `python3 -I tools/stagec/interiors.py <trial|monument> --matches FILE --worlds DIR [--min-ideal-score N] [--top 10] [--trial-only --min-chambers 2 --max-radius R] [--include-chamber-8] [--include-encounter-4] [--stop-at-effective N] [--generate --jar PATH --java PATH --xmx 4G] [--timeout 300] [--budget 1800]`

## Search & Locate Output Contract

- `check`: `ok: <n> condition(s), version <v>` on stdout, exit 0.
- `search`: one JSON line per hit seed (`{"seed": <i64>}`). With `structure_range` and placement-only conditions, prints `{"seed": s, "sisters": "all"}`; otherwise expands to 65,536 sister world seeds.
- `search` with `[seeds] file`: reads JSONL rows containing exactly one of `seed` (`i64`) or `seed48` (`0..2^48`). With `--matches`, attaches `"in"` carrying the extra input fields. Checkpoints fingerprint the input file with SHA-256 and refuse a modified file on resume.
- `search --matches`: attaches `"matches"` (same objects emitted by `locate`).
- `search --checkpoint PATH`: atomically saves progress (`temp + rename`) across waves; handles `SIGINT`/`SIGTERM` on Unix and `Ctrl-C`/`Ctrl-Break`/`Close` on Windows gracefully.
- `search --top K`: tracks the top `K` hits (lowest cluster radius, or highest fortress crossroads count) and appends `{"top": [...], "complete": true|false}`.
- `--live`, `--top`, or `--progress SECS` emit JSONL hit/progress events to stderr (plain `search` keeps stderr empty).
- `locate`: one JSON line per match (`condition`, coordinates, condition-specific fields, and `unverified`).
- A closed stdout pipe (`| head`) exits cleanly with code 0. Errors print one line to stderr and exit 2.
