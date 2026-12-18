"""Check the actual quad-hut pool binary, independently of the Rust reader."""
import math
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


def check(ok, detail):
    if not ok:
        sys.exit(f"FAIL {detail}")


with tempfile.TemporaryDirectory(dir="target") as tmp:
    path = Path(tmp) / "L0_witch.bin"
    args = ["target/release/mc-seed-finder", "pool", "quad-huts",
            "--radius", "128", "--hi", "2690..2691", "--out", path]
    first = subprocess.run(args, capture_output=True, text=True)
    check(first.returncode == 0 and not first.stderr and path.is_file(), f"S1 {first}")
    data = path.read_bytes()
    check(len(data) % 16 == 0, "S1 partial record")
    records = list(struct.iter_unpack("<QII", data))
    seeds = [seed for seed, _, _ in records]
    check(seeds == sorted(set(seeds)) and 2820688292 in seeds
          and all(seed >> 20 == 2690 for seed in seeds), f"S1 seeds {seeds[:10]}")
    check(first.stdout == f"quad-huts radius 128 hi 2690..2691: {len(data) // 16} bases\n",
          f"S1 summary {first.stdout!r}")
    print("PASS S1 quad-hut seeds and count")

    # Scanning all 2^20 low bits leaves just one seed with both diagonals <= 256.
    # Origins (368,352), (368,544), (528,512) support the circle at (432,448).
    # The fourth, (512,368), lies inside it.
    radius = math.hypot(64, 96)
    check(radius <= 128 and records == [(2820688292, round(radius * 100), 0)],
          f"S2 records {records[:10]}")
    print("PASS S2 enclosing radius and metadata")

    again = subprocess.run(args, capture_output=True, text=True)
    check(again.returncode != 0 and again.stderr and not again.stdout
          and path.read_bytes() == data, f"S3 overwrite {again}")
    print("PASS S3 existing pool preserved")
