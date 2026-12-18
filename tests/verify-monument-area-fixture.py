"""Require dozens of deep monument centers rejected by the area check alone."""
import subprocess
import sys

rows = [
    line.split("\t")
    for line in open("tests/fixtures/monument/viability.tsv").read().splitlines()[1:]
]
area_only = sum(r[6] == "1" and r[7] == "0" for r in rows)
print(f"area-only rejections: {area_only}")
if area_only < 30:
    sys.exit("FAIL fewer than 30 area-only rejections")
result = subprocess.run(
    ["cargo", "test", "--release", "--locked", "-p", "engine", "--lib",
     "monument::tests::monument_viability_matches_oracle", "--", "--exact"],
    stdout=subprocess.PIPE,
    text=True,
)
print(result.stdout, end="")
if result.returncode or "test monument::tests::monument_viability_matches_oracle ... ok" not in result.stdout.splitlines():
    sys.exit("FAIL monument_viability_matches_oracle")
print("PASS monument area fixture")
