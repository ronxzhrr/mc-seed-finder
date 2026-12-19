#!/usr/bin/env bash
# Pinned check: tools/cuda/monument_core.h produces byte-for-byte identical
# 16-byte LE records to `mc-seed-finder pool monument-quads`, including L3
# and exact L2 boundary seeds. Runs on CPU (no NVIDIA GPU required).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

cargo build --release --locked -q -p mc-seed-finder
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

CC="${CC:-$(command -v cc || command -v gcc || command -v clang)}"
exe_ext=""
case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) exe_ext=".exe" ;;
esac
"$CC" -O3 -std=c11 -Wall -Wextra -Werror -ffp-contract=off \
  tools/cuda/monument_cpu_check.c -lm -o "$tmp/monument_cpu_check${exe_ext}"

if command -v python3 >/dev/null 2>&1 && python3 -c "import sys" >/dev/null 2>&1; then
    PYTHON=python3
else
    PYTHON=python
fi

"$PYTHON" -I - "$tmp" <<'PY'
import filecmp, os, pathlib, struct, subprocess, sys

tmp = pathlib.Path(sys.argv[1])
ext = ".exe" if os.name == "nt" else ""
rust_bin = pathlib.Path(f"target/release/mc-seed-finder{ext}")
c_bin = tmp / f"monument_cpu_check{ext}"

cases = [
    ("r160_0_512", "160", 0, 512, None),
    ("r128_l3_known", "128", 148874150, 148874160, (156105864941672, 12674, 3)),
    ("r160_l2_boundary", "160", 132898874, 132898882, (139354573855024, 16000, 2)),
    ("r150_mid", "150", 1000, 1256, None),
]

for name, radius, lo, hi, must_contain in cases:
    r_out = tmp / f"{name}_rust.bin"
    c_out = tmp / f"{name}_c.bin"
    subprocess.run(
        [str(rust_bin), "pool", "monument-quads", "--radius", radius,
         "--hi", f"{lo}..{hi}", "--out", str(r_out)],
        check=True, stdout=subprocess.PIPE, text=True,
    )
    subprocess.run(
        [str(c_bin), radius, str(lo), str(hi), str(c_out)],
        check=True, stdout=subprocess.PIPE, text=True,
    )
    if not filecmp.cmp(r_out, c_out, shallow=False):
        sys.exit(f"FAIL {name}: binary output mismatch")
    data = c_out.read_bytes()
    if len(data) % 16 != 0:
        sys.exit(f"FAIL {name}: non-multiple of 16 bytes")
    records = [struct.unpack_from("<QII", data, i) for i in range(0, len(data), 16)]
    if any(records[i][0] >= records[i + 1][0] for i in range(len(records) - 1)):
        sys.exit(f"FAIL {name}: records not strictly sorted")
    if must_contain is not None and must_contain not in records:
        sys.exit(f"FAIL {name}: missing expected record {must_contain}")
    print(f"PASS {name} ({len(records)} bases, byte-exact)")

print("PASS cuda monument core")
PY
