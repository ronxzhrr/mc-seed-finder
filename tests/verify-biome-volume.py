"""Require the C oracle comparison and the known-seed CLI contract."""
import subprocess
import sys

for package, target, name in [
    ("engine", ["--lib"], "scout::biomes::tests::biome_volume_matches_oracle"),
    ("mc-seed-finder", ["--test", "scout_biomes"], "scout_biomes_cli_contract"),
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
print("PASS biome volume")
