"""Require low-Y phase 1 to match the oracle at max heights -50, -45 and -40, offline."""
import subprocess
import sys

required = {
    "distinct_hut_origins_and_gate_coverage",
    "every_sample_matches_oracle_bits",
    "verdict_and_first_rejection_match_oracle",
    "verdicts_at_other_heights_match_oracle",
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
print("PASS low-Y phase 1 max height")
