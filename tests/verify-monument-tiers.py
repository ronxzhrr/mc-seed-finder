"""Require placement, circle, tier, window and brute-force tests to pass offline."""
import subprocess
import sys

runs = [
    (["-p", "engine", "--lib", "monument::tests::"], "monument::tests::", {
        "monument_block_centers",
        "monument_window_radii",
        "monument_tier_limits",
        "monument_translated_quad",
        "monument_regions_need_only_touch_the_square",
        "monument_quads_match_brute_force",
    }),
    (["-p", "mcrng", "--lib", "monument_parity"], "tests::", {"monument_parity"}),
]
for args, prefix, required in runs:
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", *args],
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout, end="")
    if result.returncode:
        sys.exit(result.returncode)
    for name in sorted(required):
        if f"test {prefix}{name} ... ok" not in result.stdout.splitlines():
            sys.exit(f"FAIL missing passing test {name}")
print("PASS ocean monument placement and quad tiers")
