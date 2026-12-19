#!/usr/bin/env bash
# Pinned check: every workspace member inherits MIT license and shared metadata,
# third-party MIT notices and Mojang disclaimer are present, and no .jar is tracked.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

if command -v python3 >/dev/null 2>&1 && python3 -c "import sys" >/dev/null 2>&1; then
    PYTHON=python3
else
    PYTHON=python
fi

"$PYTHON" -I - <<'PY'
import json, pathlib, subprocess, sys

meta = json.loads(
    subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
        text=True,
    )
)
pkgs = meta["packages"]
assert len(pkgs) >= 9, f"expected >= 9 workspace crates, got {len(pkgs)}"
for p in pkgs:
    name = p["name"]
    assert p["license"] == "MIT", f"{name}: license={p['license']!r}"
    assert p["edition"] == "2024", f"{name}: edition={p['edition']!r}"
    assert p["rust_version"] == "1.91", f"{name}: rust_version={p['rust_version']!r}"
    assert p["description"], f"{name}: missing description"
    assert p["keywords"], f"{name}: missing keywords"
    assert p["categories"], f"{name}: missing categories"

notices = pathlib.Path("THIRD_PARTY_NOTICES.md").read_text(encoding="utf-8")
for needle in [
    "Copyright (c) 2020 Cubitect",
    "Copyright (c) 2026 M33Galaxy, SunnySlopes",
    "Not an official Minecraft product",
]:
    assert needle in notices, f"THIRD_PARTY_NOTICES.md missing {needle!r}"

readme = pathlib.Path("README.md").read_text(encoding="utf-8")
assert "Not an official Minecraft product" in readme, "README.md missing Mojang disclaimer"

for path in [
    "LICENSE",
    "crates/biome/LICENSE-cubiomes",
    "crates/mcrng/LICENSE-cubiomes",
    "crates/mcrng/LICENSE-lowyswamphut",
    "crates/lowy/LICENSE-lowyswamphut",
    "crates/lowy/LICENSE-cubiomes",
    "crates/nether/LICENSE-cubiomes",
]:
    assert pathlib.Path(path).is_file(), f"missing license file {path}"

jars = subprocess.check_output(["git", "ls-files", "*.jar"], text=True).strip()
assert not jars, f"tracked jar files found: {jars}"

print(f"PASS workspace metadata ({len(pkgs)} crates, notices, zero jars)")
PY
