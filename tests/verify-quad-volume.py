"""Require the named spawn-volume tests to pass, including the release-only oracles."""
import subprocess
import sys

runs = {
    ("engine", "afk"): {
        "flat_huts_fit_spawn_shell",
        "inner_radius_excludes_middle_hut",
        "shell_boundaries_match_java",
        "partial_coverage_breaks_ties_by_player_position",
        "spawn_volume_matches_exhaustive",
        "spawn_volume_matches_exhaustive_when_spread",
        "real_quad_boxes_match_exhaustive",
    },
    ("lowy", "quad_volume"): {"real_quad_uses_average_ground_heights"},
}
for (package, target), required in runs.items():
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", "-p", package, "--test", target],
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout, end="")
    if result.returncode:
        sys.exit(result.returncode)
    for name in sorted(required):
        if f"test {name} ... ok" not in result.stdout.splitlines():
            sys.exit(f"FAIL missing passing test {name}")
print("PASS quad hut spawn volume")
