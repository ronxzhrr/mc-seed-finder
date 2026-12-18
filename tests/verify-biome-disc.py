"""Require each exact point, scan and CLI test against the cubiomes fixtures."""
import subprocess
import sys

for package, names in {
    "engine": [
        "disc_points_match_oracle",
        "disc_scan_matches_oracle",
        "biome_disc::tests::partitioned_samples_keep_the_same_best",
    ],
    "mc-seed-finder": [
        "search_biome_disc",
        "locate_biome_disc",
        "biome_disc_rejects_bad_specs",
        "locate_ties_and_empty_window",
        "coverage_changes_the_winner",
        "biome_disc_checks_full_integer_ranges",
        "biome_disc_rejects_zero_minimum_and_local_area",
        "biome_disc_search_matches_use_condition_id",
    ],
}.items():
    for name in names:
        target = ["--lib"] if "::" in name else ["--test", "biome_disc"]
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
print("PASS biome disc")
