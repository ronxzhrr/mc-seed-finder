#!/bin/zsh
set -eu
cd "$(dirname "$0")/../.."
export PATH="/Library/Frameworks/Python.framework/Versions/Current/bin:/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$PATH"
bin="target/release/mc-seed-finder"
if [[ ! -x "$bin" ]] || [[ -n "$(find Cargo.toml Cargo.lock crates -type f -newer "$bin" -print -quit)" ]]; then
    cargo build --offline --locked --release -p mc-seed-finder
fi
exec python3 -I tools/control/panel.py
