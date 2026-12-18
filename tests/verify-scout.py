"""Run the shared scout ranking and CLI checks by exact name."""
import subprocess
import sys

for package, target, name in [
    ("mc-seed-finder", ["--test", "scout"], "scout_help_and_validation"),
    ("mc-seed-finder", ["--test", "scout"], "scout_terrain_versions"),
    ("mc-seed-finder", ["--test", "scout"], "scout_veins_coarse_excludes_raw"),
    ("mc-seed-finder", ["--test", "scout"], "scout_caves_prefers_diagonal_to_farther_axis"),
    ("engine", ["--lib"], "scout::windows::tests::shortlist_then_rerank"),
    ("engine", ["--lib"], "scout::windows::tests::closed_radius_and_border"),
    ("mc-seed-finder", ["--test", "scout_veins"], "scout_veins_cli_contract"),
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
print("PASS scout")
