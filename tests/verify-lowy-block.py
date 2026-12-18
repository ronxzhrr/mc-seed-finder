"""Require all three public terrain queries to match their LowY fixtures."""
import subprocess
import sys
from pathlib import Path

required = [
    "blocks_match_oracle", "heights_match_oracle", "named_noises_match_oracle",
    "strip_matches_oracle",
]
for topic in ("blocks", "heights", "noises", "strip"):
    path = Path(f"crates/lowy/tests/fixtures/{topic}.tsv")
    if not path.is_file() or not 0 < path.stat().st_size < 1_000_000:
        sys.exit(f"FAIL missing, empty or oversized fixture {path}")

result = subprocess.run(
    ["cargo", "test", "--locked", "--release", "-p", "lowy", "--test", "terrain",
     "--", "--exact", *required],
    stdout=subprocess.PIPE,
    text=True,
)
print(result.stdout, end="")
if result.returncode:
    sys.exit(result.returncode)
for name in required:
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS lowy block, height and named noise queries")
