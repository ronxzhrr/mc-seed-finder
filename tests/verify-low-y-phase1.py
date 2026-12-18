"""Require each low-Y phase-1 oracle test (bit-exact against LowYSwampHutFinderBase), offline."""
import subprocess
import sys

required = {
    "distinct_hut_origins_and_gate_coverage",
    "every_sample_matches_oracle_bits",
    "verdict_and_first_rejection_match_oracle",
}
result = subprocess.run(
    ["cargo", "test", "--release", "--locked", "-p", "lowy"],
    stdout=subprocess.PIPE,
    text=True,
)
print(result.stdout, end="")
if result.returncode:
    sys.exit(result.returncode)
for name in sorted(required):
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS low-Y swamp hut phase 1")
