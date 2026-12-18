"""Require each seed-file contract test to run and pass by exact name."""
import subprocess
import sys

required = {
    ("spec", "--lib"): [
        "tests::seeds_accept_file",
        "tests::seed_file_excludes_ranges",
    ],
    ("mc-seed-finder", "--test", "seed_file"): [
        "world_file_matches_range",
        "structure_file_matches_range",
        "file_expands_sisters_in_upper_bit_order",
        "file_matches_keep_fields_in_order",
        "bad_seed_rows_name_the_line",
        "file_metadata_preserves_number_precision",
        "check_defers_opening_seed_file",
        "file_checkpoint_rejects_edits",
        "file_checkpoint_restores_top",
        "pool_seeds_feed_search",
    ],
    ("mc-seed-finder", "--test", "pool_join"): [
        "seeds_stream_has_both_features",
        "pool_seeds_stops_at_limit",
    ],
    ("mc-seed-finder", "--bin", "mc-seed-finder"): [
        "search::tests::sha256_known_answers",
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
print("PASS seed file")
