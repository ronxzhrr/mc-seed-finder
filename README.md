# mc-seed-finder

English | [繁體中文](./README.zh-TW.md)

Fast Minecraft Java 1.20–1.21.x / 26.x seed finder in Rust: filter seeds with TOML conditions, locate structures on a known seed, and scout resources.

## Features

- **TOML specs and presets**: describe the seed you want in one file, or run a built-in preset.
- **Structure clusters**: quad witch huts, ocean monument quads, trial chamber quads, nearby 2–3 structure groups.
- **Low-Y swamp huts**: Java 1.21.x deep-cave hut check with real terrain, carver and aquifer evaluation.
- **Nether fortresses**: crossroads groups, optionally inside one biome such as `soul_sand_valley`.
- **Known-seed scout**: rank caves, iron/copper ore veins, underground biomes and calcite near any point.
- **48-bit pools**: enumerate structure-seed bases, join two pools, then expand to full world seeds.
- **CPU and GPU**: pure CPU with SIMD (NEON / AVX2), or Metal (macOS) / CUDA (Linux & Windows) for monument pools. All modes give identical output.

## Searchers

Conditions you can put in a spec (`[[condition]]`). All conditions must hold. Full keys: [`docs/spec-format.md`](./docs/spec-format.md).

| Condition | Finds | Seed bits |
| :--- | :--- | :--- |
| `structure` | A swamp hut inside an area | 48 (64 with biome check) |
| `structure_cluster` | 2–4 swamp huts or trial chambers within a radius | 48 (64 with biome check) |
| `monument_cluster` | 4 ocean monuments within a radius (tier 2 or 3) | 48 (64 with biome check) |
| `nearby_cluster` | 2–3 swamp huts or monuments within a radius | 48 (64 with biome check) |
| `low_y_hut` | Swamp huts sunk deep into caves (`max_avg_y`) | 64 |
| `biomes_present` | Every listed biome inside a disc | 64 |
| `fortress_crossroads` | Joined Nether fortresses with many crossroads | 48 (64 with biome) |
| `slime_cluster` | AFK spots with many slime chunks | 48 |
| `geode_cluster` | AFK spots with many amethyst geodes | 64 |
| `biome_disc` | A large area of one biome (Overworld or Nether) | 64 |

Commands:

| Command | Does |
| :--- | :--- |
| `check` | Validate a spec or preset |
| `search` | Scan a seed range, structure-seed range or seed file for matches |
| `locate` | List matching positions on one seed |
| `presets` | List built-in presets (`god-seed`, `quad-witch`, `quad-monument`, `quad-trial`, `fortress-ssv`, `low-y-hut`) |
| `scout` | `caves`, `veins`, `biomes`, `calcite`, or `all` on a known seed |
| `pool` | `quad-huts`, `monument-quads`, `trial-quads`, `join`, `seeds` |
| `rank` | Score and rank JSONL hits |
| `biome` | Biome at one block |
| `map` | Render an Overworld biome map to PNG |
| `tui` | Terminal map browser |

Results that depend on mechanics not checked bit-exact against the game carry an `unverified` list (for example `surface`, `carvers`, `voronoi`).

## How it works

A Rust workspace of small crates:

| Crate | Role |
| :--- | :--- |
| `mcrng` | Java random, Xoroshiro, noise, structure placement |
| `biome` | Overworld climate and biome lookup |
| `nether` | Nether biomes and fortress pieces |
| `lowy` | 1.21.x terrain, caves, aquifers, ore veins |
| `spec` | TOML spec parser and validation |
| `engine` | Search, locate, pools, scouts |
| `map`, `tui` | Biome map image and terminal viewer |
| `mc-seed-finder` | The CLI (`crates/cli`) |

Searches narrow step by step, cheap checks first:

1. **L0**: 48-bit structure pools (`.bin`).
2. **L1**: join two pools.
3. **L2**: biome checks on full 64-bit seeds.
4. **L3**: terrain checks (low-Y huts, AFK volume).
5. **L4**: rank the survivors.
6. **L5** (optional): confirm in a local Java server you supply.

More: [`docs/architecture.md`](./docs/architecture.md).

## Install and quickstart

Platforms: macOS, Linux, and Windows (x86_64).

Needs Rust 1.91 or newer.

```sh
git clone https://github.com/ronxzhrr/mc-seed-finder.git
cd mc-seed-finder
cargo build --release --locked
```

The binary is `target/release/mc-seed-finder` (or `target\release\mc-seed-finder.exe` on Windows). For the optional desktop control panel on Windows (Python 3.10+ with Tk on `PATH`), run `tools\control\build-windows.cmd` and start `target\release\SeedFinder.exe`.

On Apple silicon Macs the desktop control panel also ships as `SeedFinder-<version>-macos-arm64.dmg` on the [Releases](https://github.com/ronxzhrr/mc-seed-finder/releases) page. It needs no Python or Rust. Drag `SeedFinder.app` to Applications. The app is not notarized, so macOS blocks it until you run `xattr -dr com.apple.quarantine /Applications/SeedFinder.app` once. Results go to `~/SeedFinder`. To build the app yourself: `cargo build --release --locked`, `bash tools/metal/build.sh` (GPU helper), then `tools/control/build-macos-app.sh <python-build-standalone dir> target/release SeedFinder.app`. The panel's Seed map tab shows any seed's biome map with each hit's structures marked. Hovering names the biome under the cursor, a legend lists the biomes in view, and the "顯示結構" checkbox hides the structure markers.

```sh
mc-seed-finder presets
mc-seed-finder search --preset quad-witch --matches --top 5
mc-seed-finder locate examples/fortress-ssv.toml --seed 0
mc-seed-finder scout all --seed 0 --version 1.21.4
```

More example specs: [`examples/`](./examples/).

## Development

```sh
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked
```

- Tests run offline against checked-in fixtures. No other repo is needed.
- Regenerating fixtures (optional): point `CUBIOMES_DIR` and `LOWY_ORACLE_DIR` at local checkouts of the projects in [License and credits](#license-and-credits).
- GPU helpers (optional): `bash tools/metal/build.sh` (macOS), `bash tools/cuda/build.sh` (Linux, needs `nvcc`), or `tools\cuda\build.cmd` (Windows, needs `nvcc`).

Rules, commit style and dependency policy: [`CONTRIBUTING.md`](./CONTRIBUTING.md).

## License and credits

Released under the [MIT License](./LICENSE).

Parts of this project are ported from these MIT-licensed projects. Their notices are kept in [`THIRD_PARTY_NOTICES.md`](./THIRD_PARTY_NOTICES.md) and the `LICENSE-*` files in each crate:

- [cubiomes](https://github.com/Cubitect/cubiomes) by Cubitect, ported from the [xpple/cubiomes](https://github.com/xpple/cubiomes) fork at `c46948910d`: noise, biomes, Nether fortresses, ore veins, monuments, geodes, trial chambers.
- [LowYSwampHutFinderBase](https://github.com/M33Galaxy/LowYSwampHutFinderBase) by M33Galaxy and SunnySlopes, at `89df28b`: 1.21 noise mode and low-Y hut terrain checks.

Rust crates used: `rayon`, `serde`, `serde_json`, `toml`, `png`, `libc` (Unix), and their dependencies. All are under permissive licenses.

Structure reference notes: [`docs/ref/README.md`](./docs/ref/README.md).

## Disclaimer

- This software is provided **"AS IS", without warranty of any kind**. The authors and contributors are not liable for any claim, damage or loss arising from its use. See [`LICENSE`](./LICENSE).
- Results can be wrong. Some mechanics are marked `unverified`. Always check a seed in-game before you rely on it.
- The authors take no responsibility for lost worlds, wasted play or compute time, hardware load from long CPU/GPU runs, or data loss.
- **Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.** Minecraft is a trademark of Mojang. This project contains no Minecraft code or assets.
- The optional server check in `tools/stagec/` never bundles, downloads or distributes Minecraft. You supply your own server `.jar` and accept the Minecraft EULA yourself (`--accept-eula`).
- Follow the rules of any server or community where you use these results. The authors take no responsibility for how you use them.
