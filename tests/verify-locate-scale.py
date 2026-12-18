"""Locate with a biome check must scale with the hut count, not its square.

Seed 0, swamp huts within ±200,000 blocks (610,000 regions, 7,334 swamp huts).
The quadratic cache took 56-75 s here; a linear one takes a few seconds.
Expected output hash comes from main bbccafe, so the fix must not change any line.
"""
import hashlib
import subprocess
import sys
import time

BIN = "target/release/mc-seed-finder"
SPEC = "tests/specs/locate-scale.toml"
SHA = "964f3da8fdb1bd252e3fef3ef32444077fedeed27a681be53ffc098c5e9a2f67"
LINES = 7334
LIMIT_S = 10.0

t = time.monotonic()
try:
    out = subprocess.run(
        [BIN, "locate", SPEC, "--seed", "0"], capture_output=True, check=True, timeout=LIMIT_S
    ).stdout
except subprocess.TimeoutExpired:
    print(f"FAIL locate took over {LIMIT_S:.0f} s")
    sys.exit(1)
dt = time.monotonic() - t
ok = True
if out.count(b"\n") != LINES:
    print(f"FAIL expected {LINES} lines, got {out.count(b'\n')}")
    ok = False
if hashlib.sha256(out).hexdigest() != SHA:
    print("FAIL output differs from main")
    ok = False
print(f"{'PASS' if ok else 'FAIL'} locate swamp huts ±200000 in {dt:.2f} s")
sys.exit(0 if ok else 1)
