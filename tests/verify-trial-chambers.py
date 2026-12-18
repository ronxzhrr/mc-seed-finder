"""Require the cubiomes fixtures, complete pool comparison and CLI checks."""
import subprocess
import sys

for name in (
    "trial_positions_match_cubiomes",
    "trial_quads_match_brute_force",
    "trial_cluster_search",
):
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", "-p", "mc-seed-finder",
         "--test", "trial", name, "--", "--exact"],
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout, end="")
    if result.returncode:
        sys.exit(result.returncode)
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS trial chambers")
