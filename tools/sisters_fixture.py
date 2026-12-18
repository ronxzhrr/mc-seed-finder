"""Write tests/fixtures/sisters/ from a range-mode binary (main c86c5db), never from the new code.

Usage: python3 -I tools/sisters_fixture.py <binary> <repo root>
"""

import json
import pathlib
import subprocess
import sys
import tempfile

UPPERS = sorted({0, 1, 12345, 32767, 32768, 65535} | {k * 257 for k in range(256)})
LOCATE_SEEDS = [0, 2, 5, 7, 8, 13]
BIOME_SPEC = """version = "1.21.4"

[seeds]
range = [{lo}, {hi}]
threads = 1

[area]
min = [-2560, -3072]
max = [-2049, -2561]

[[condition]]
type = "structure"
structure = "swamp_hut"
"""


def signed(u):
    base = u << 48
    return base - (1 << 64) if base >= 1 << 63 else base


def run(binary, *args):
    out = subprocess.run([binary, *args], capture_output=True, text=True, check=True)
    return [line for line in out.stdout.splitlines() if line.strip()]


def main():
    binary, root = sys.argv[1], pathlib.Path(sys.argv[2])
    dest = root / "tests/fixtures/sisters"
    dest.mkdir(parents=True, exist_ok=True)
    rows = ["upper\tseeds"]
    with tempfile.TemporaryDirectory() as tmp:
        spec = pathlib.Path(tmp) / "s.toml"
        for u in UPPERS:
            lo = signed(u)
            spec.write_text(BIOME_SPEC.format(lo=lo, hi=lo + 2))
            seeds = sorted(json.loads(l)["seed"] for l in run(binary, "search", str(spec)))
            rows.append(f"{u}\t{','.join(map(str, seeds))}")
    (dest / "biome.tsv").write_text("\n".join(rows) + "\n")
    rows = ["seed\tline"]
    for seed in LOCATE_SEEDS:
        for line in run(binary, "locate", str(root / "tests/specs/hut-search.toml"), "--seed", str(seed)):
            rows.append(f"{seed}\t{line}")
    (dest / "locate.tsv").write_text("\n".join(rows) + "\n")


if __name__ == "__main__":
    main()
