"""Require canyon-crossed huts in the phase 2 fixture and a passing match."""
import subprocess
import sys

# Removing canyon carving in the oracle changes 55 and 16 of these columns.
CANYON_HUTS = {("0", "9888", "9504"), ("0", "-5344", "2704")}
rows = {
    tuple(line.split()[:3])
    for line in open("crates/lowy/tests/fixtures/footprints.txt").read().splitlines()
}
missing = CANYON_HUTS - rows
if missing:
    sys.exit(f"FAIL canyon huts missing from fixture: {sorted(missing)}")
result = subprocess.run(
    ["cargo", "test", "--release", "--locked", "-p", "lowy", "--test", "phase2",
     "every_footprint_matches_oracle", "--", "--exact"],
    stdout=subprocess.PIPE,
    text=True,
)
print(result.stdout, end="")
if result.returncode or "test every_footprint_matches_oracle ... ok" not in result.stdout.splitlines():
    sys.exit("FAIL every_footprint_matches_oracle")
print("PASS lowy canyon hut")
