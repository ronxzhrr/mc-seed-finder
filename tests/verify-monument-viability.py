"""Require monument placement, center and area parity with cubiomes."""
import subprocess
import sys

required = {
    "monument_viability_matches_oracle",
    "viable_quads_use_upper_seed_bits",
}
prefix = "monument::tests::"
result = subprocess.run(
    ["cargo", "test", "--release", "--locked", "-p", "engine", "--lib", "--",
     "--exact", *(prefix + name for name in sorted(required))],
    stdout=subprocess.PIPE,
    text=True,
)
print(result.stdout, end="")
if result.returncode:
    sys.exit(result.returncode)
for name in sorted(required):
    if f"test {prefix}{name} ... ok" not in result.stdout.splitlines():
        sys.exit(f"FAIL missing passing test {name}")
print("PASS ocean monument biome viability")
