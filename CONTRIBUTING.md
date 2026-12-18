# Contributing to mc-seed-finder

Thank you for contributing to `mc-seed-finder`. This guide covers the local development workflow, commit conventions, licensing rules, and fixture-backed verification practices used in this repository.

## Development Setup

### Prerequisites

- **Rust:** Stable toolchain matching `rust-version = "1.91"` or newer (Rust 2024 edition).
- **Python (optional):** Python 3.10+ for verification helpers in `tests/`, the desktop control panel in `tools/control/`, and optional local server verification in `tools/stagec/`.
- **C compiler (optional):** `cc` (`clang` or `gcc`) for local CPU parity checks (`tests/verify-cuda-monument-core.sh`) or rebuilding oracle fixtures in `tools/`.

### Required Checks

Run the standard verification suite from the repository root before opening a pull request:

```bash
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked
```

Additional repository checks:

```bash
bash tests/verify-workspace-metadata.sh
bash tests/verify-repo-hygiene.sh
```

Do not weaken, skip, or remove existing tests, assertions, or verification checks to make a build pass.

## Commit Policy

Use [Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<scope>): <subject>
```

- **Types:** `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `chore`.
- **Subject:** Imperative mood, 50 characters or fewer, no trailing period. Describe the observable behavior or code change in plain language so a reader of `git log` understands the change without external context.
- **Body (optional):** Wrap at 72 characters; explain *why* the change is needed and any trade-offs or limitations.
- **Privacy:** Never include personal data, private email addresses, local home paths, machine names, or secrets in commits or source files.

Examples:

- `feat(engine): filter monument quads by deep ocean`
- `fix(cli): reject invalid biome disc scale values`
- `test(lowy): verify canyon carving against oracle`

## License and Dependency Policy

`mc-seed-finder` is released under the [MIT License](LICENSE).

- **Permissive dependencies only:** New crates and tools must use MIT-compatible permissive licenses (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, or Zlib).
- **Disallowed licenses:** Do not introduce GPL, AGPL, SSPL, BUSL, or non-commercial dependencies.
- **Third-party notices:** Preserve all copyright and permission notices for ported algorithms and tables in `THIRD_PARTY_NOTICES.md` and the corresponding per-crate license files (`LICENSE-cubiomes` for `Cubitect/cubiomes` and `LICENSE-lowyswamphut` for `M33Galaxy/LowYSwampHutFinderBase`).

## Fixture-Backed Oracle Verification

- **Self-contained tests:** `cargo test --locked` runs completely offline against checked-in fixtures under `tests/fixtures/` and `crates/lowy/tests/fixtures/`. Contributors do not need external checkouts to build or test the workspace.
- **Regenerating fixtures (optional):** When changing worldgen logic or adding new oracle cases, rebuild the standalone C drivers under `tools/` using environment variables pointing to your local checkouts:
  - `CUBIOMES_DIR` — checkout of `https://github.com/xpple/cubiomes` at commit `c46948910d` (MIT).
  - `LOWY_ORACLE_DIR` — checkout of `https://github.com/M33Galaxy/LowYSwampHutFinderBase` at commit `89df28b` (MIT).
  - Pass `LOWY_ORACLE_DIR` or explicit directory arguments to the scripts in `tools/lowy-oracle/build*.sh`; never hardcode machine-specific paths in code, comments, or scripts.
- **Zero Minecraft server redistribution:** Never commit or distribute Minecraft server `.jar` files, Mojang assets, or generated world saves. The optional verification helpers in `tools/stagec/` require users to provide their own local server `.jar` and explicitly pass `--accept-eula`.

## Repository Hygiene

- Write temporary outputs, pools, and run results under `out/` (gitignored), never to the repository root.
- Do not commit secrets, credentials, `.env` files, personal paths, or large data dumps.
