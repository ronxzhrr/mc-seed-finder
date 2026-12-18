"""Require the cubiomes parity and CLI tests, even if a filter matches nothing."""
import subprocess
import sys

for package, names in [
    ("engine", ["slime_chunks_match_cubiomes", "best_cluster_matches_oracle"]),
    ("mc-seed-finder", ["search_slime_cluster", "locate_slime_cluster",
                        "slime_structure_range", "slime_invalid_spec"]),
]:
    for name in names:
        result = subprocess.run(
            ["cargo", "test", "--release", "--locked", "-p", package,
             "--test", "slime", name, "--", "--exact"],
            stdout=subprocess.PIPE, text=True,
        )
        print(result.stdout, end="")
        if result.returncode or f"test {name} ... ok" not in result.stdout.splitlines():
            sys.exit(f"FAIL missing passing test {name}")
print("PASS slime cluster")
