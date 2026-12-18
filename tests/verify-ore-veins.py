"""Require each independent ore-vein acceptance test to actually run."""
import subprocess
import sys

for package, target, name in [
    ("lowy", ["--test", "veins"], "vein_blocks_match_cubiomes"),
    ("lowy", ["--test", "veins"], "vein_window_count_is_exact"),
    ("lowy", ["--lib"], "veins::tests::vein_noise_bits_match_cubiomes"),
    ("mc-seed-finder", ["--test", "scout_veins"], "scout_veins_cli_contract"),
    ("mc-seed-finder", ["--test", "scout_veins"], "scout_veins_breaks_ties_by_distance_then_origin"),
]:
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", "-p", package,
         *target, name, "--", "--exact"],
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout, end="")
    if result.returncode:
        sys.exit(result.returncode)
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS ore veins")
