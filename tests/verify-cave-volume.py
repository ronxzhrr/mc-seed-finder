"""Require all three independent cave volume checks to run and pass."""
import subprocess
import sys

for package, target, name in [
    ("engine", ["--lib"], "scout::caves::tests::cave_tally_matches_oracle"),
    ("engine", ["--lib"], "scout::caves::tests::pocket_flood_fill_on_synthetic_grid"),
    ("mc-seed-finder", ["--test", "caves"], "scout_caves_cli_contract"),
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
print("PASS cave volume")
