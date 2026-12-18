"""Require exact cubiomes placement, AFK and CLI comparisons."""
import subprocess
import sys

for package, target, names in [
    ("engine", ["--test", "geode"], (
        "geode_positions_match_cubiomes",
        "geode_cluster_matches_oracle",
        "geode_ties_prefer_lower_x_then_lower_z",
        "geode_grid_includes_the_boundary_and_can_be_empty",
        "geode_cluster_checks_the_full_seed_and_block_range",
    )),
    ("engine", ["--lib"], (
        "tests::needs_world_seed_follows_biome_check_and_biomes_present",
    )),
    ("mc-seed-finder", ["--test", "geode"], (
        "search_geode_cluster",
        "locate_geode_cluster",
        "geode_match_uses_id_or_index",
        "geode_radius_limit",
    )),
]:
    for name in names:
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
print("PASS geode cluster")
