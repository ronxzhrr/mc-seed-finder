"""Require every CLI pool scenario, including the independent placement scan."""
import subprocess
import sys

cli = ["-p", "mc-seed-finder", "--test", "pool_join"]
required = {name: cli for name in (
    "monument_quads_match_brute_force",
    "monument_pool_tiers",
    "join_requires_unique_displacement",
    "join_jsonl_matches_lattice",
    "seeds_stream_has_both_features",
    "pool_join_cli_errors",
    "pool_seeds_stops_at_limit",
)}
engine = ["-p", "engine", "--lib"]
required["monument::bases::tests::bounds_include_java_retries_and_wraps"] = engine
required["monument::tests::quads_just_outside_tier_three_round_to_128"] = engine
binary = ["-p", "mc-seed-finder", "--bin", "mc-seed-finder"]
required["pool::tests::monument_meta_uses_unrounded_radius"] = binary
required["pool::tests::stale_side_file_is_replaced_and_removed"] = binary
required["quad_pool_known_seed_and_no_overwrite"] = [
    "-p", "mc-seed-finder", "--test", "scenarios"
]
for name, target in required.items():
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", *target, name, "--", "--exact"],
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout, end="")
    if result.returncode:
        sys.exit(result.returncode)
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS pool join")
