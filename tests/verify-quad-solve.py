"""Require each quad solver acceptance test, including on a checkout with no quad tests."""
import subprocess
import sys

required = {
    "quad::tests::quad_bases_match_brute_force",
    "quad::tests::move_to_preserves_huts",
    "quad::tests::rejected_draw_uses_full_check",
}
result = subprocess.run(
    ["cargo", "test", "--release", "--locked", "-p", "engine", "quad", "--", "--include-ignored"],
    stdout=subprocess.PIPE,
    text=True,
)
print(result.stdout, end="")
if result.returncode:
    sys.exit(result.returncode)
for name in sorted(required):
    if f"test {name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS quad hut solver")
