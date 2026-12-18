"""Require the LowY named-noise, three-seed column and CLI checks."""
import subprocess
import sys

for package, target, name in [
    ("lowy", ["--test", "terrain"], "named_noises_match_oracle"),
    ("engine", ["--test", "calcite"], "calcite_columns_match_pieces"),
    ("mc-seed-finder", ["--test", "calcite"], "scout_calcite_cli_contract"),
]:
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", "-p", package, *target, name, "--", "--exact"],
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout, end="")
    if result.returncode:
        sys.exit(result.returncode)
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS calcite columns")
