#!/usr/bin/env bash
# Gate entry: the workspace and tools/control/window.rs compile for Windows, so libc stays Unix-only and every libc call is behind cfg(unix).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
# rustup toolchain: Homebrew cargo has no Windows std; needs `rustup target add x86_64-pc-windows-gnu` on stable.
# Homebrew rustup installs no rustc proxy, so cargo would find Homebrew rustc on PATH: name the toolchain's rustc.
# Warnings fail too: a Unix-only import left unused on Windows shows up only here.
RUSTFLAGS="-D warnings" RUSTC="$(rustup which --toolchain stable rustc)" rustup run stable cargo check --locked --workspace --all-targets --target x86_64-pc-windows-gnu
tmp_meta="$(mktemp -d)"
trap 'rm -rf "$tmp_meta"' EXIT
"$(rustup which --toolchain stable rustc)" --edition 2024 -D warnings --emit=metadata --target x86_64-pc-windows-gnu tools/control/window.rs -o "$tmp_meta/window.rmeta"
