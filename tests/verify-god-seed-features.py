"""Require the parser, binary and underlying oracle checks by exact name."""
import subprocess
import sys

required = {
    ("spec", "--test", "features"): [
        "min_volume_only_for_four_huts",
        "monument_count_tier_and_radius",
        "low_y_height_and_radius",
    ],
    ("mc-seed-finder", "--test", "features"): [
        "witch_volume_and_afk_use_ground_heights",
        "witch_volume_rejects_other_clusters",
        "structure_seed_lines_leave_out_sister_terrain",
        "monument_quads_follow_cubiomes",
        "monument_bounds_and_errors",
        "low_y_huts_match_footprints",
        "low_y_bad_height_exits_two",
    ],
    ("lowy", "--test", "quad_volume"): [
        "real_quad_uses_average_ground_heights",
    ],
    ("engine", "--lib"): [
        "monument::tests::monument_viability_matches_oracle",
        "monument::tests::viable_quads_use_upper_seed_bits",
    ],
    ("lowy", "--test", "phase2"): [
        "every_footprint_matches_oracle",
    ],
}
for target, names in required.items():
    for name in names:
        result = subprocess.run(
            ["cargo", "test", "--release", "--locked", "-p", *target, name, "--", "--exact"],
            stdout=subprocess.PIPE,
            text=True,
        )
        print(result.stdout, end="")
        if result.returncode:
            sys.exit(result.returncode)
        if f"test {name} ... ok" not in result.stdout.splitlines():
            sys.exit(f"FAIL missing passing test {name}")
print("PASS god seed features")
