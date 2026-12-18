"""Require the lattice, independent window scans and real placement checks."""
import subprocess
import sys

required = {
    "window_of_roundtrip",
    "basis_is_reduced",
    "windows_match_move_to",
    "index_matches_brute_force",
    "join_matches_brute_force",
    "real_pools_join",
    "shortest_across_the_whole_torus",
    "asymmetric_join_at_the_corner",
}
result = subprocess.run(
    ["cargo", "test", "--release", "--locked", "-p", "engine", "--lib", "lattice::tests::"],
    stdout=subprocess.PIPE,
    text=True,
)
print(result.stdout, end="")
if result.returncode:
    sys.exit(result.returncode)
for name in sorted(required):
    if f"test lattice::tests::{name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS lattice join")
