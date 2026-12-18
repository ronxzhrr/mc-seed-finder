"""Require the low-Y footprint, flood count and gate tests to pass offline."""
import subprocess
import sys

required = {
    "low_hut_truncates_toward_zero",
    "flooded_hut_is_rejected",
    "every_footprint_matches_oracle",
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
print("PASS low-Y phase 2")
