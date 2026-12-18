"""Rebuild the static inputs to crates/lowy/src/phase2 from oracle 89df28b.

python3 tools/lowy-oracle/tables.py <checkout> terrain > terrain_table.rs
python3 tools/lowy-oracle/tables.py <checkout> sin > sin-quarter.bin
"""
import argparse
from pathlib import Path
import re
import struct
import sys


def f32(value):
    return struct.pack("<f", value)


def literal(token):
    """Shortest decimal precision that preserves the original float."""
    value = float(token.strip().removesuffix("f"))
    for precision in range(1, 10):
        text = format(value, f".{precision}g")
        if f32(float(text)) == f32(value):
            return text if "." in text or "e" in text else text + ".0"
    raise ValueError(token)


def terrain(root):
    source = (root / "src/terrain_table.h").read_text(encoding="utf-8")

    def array(name):
        body = source.split(f"LYSH_TERRAIN_{name}[] = {{", 1)[1].split("};", 1)[0]
        return body.strip().rstrip(",")

    floats = [literal(v) for v in array("FLOATS").split(",")]
    children = [int(v) for v in array("CHILD").split(",")]
    nodes = re.findall(r"\{([^}]+)\}", array("NODES"))
    for line in (root / "LICENSE").read_text(encoding="utf-8").strip().splitlines():
        print(("//! " + line).rstrip())
    print("""//!
//! LowYSwampHutFinderBase 89df28b terrain_table.h. Each knot stores
//! (location, derivative, child index), with the original f32 bits.

use super::terrain::Node::{self, Constant, Spline};
""")
    for name, symbol in [("OFFSET", "OFFSET"), ("FACTOR", "FACTOR"), ("PEAKS", "PEAK")]:
        index = source.split(f"#define LYSH_TERRAIN_SURFACE_{symbol}")[1].split()[0]
        print(f"pub(super) const {name}: usize = {int(index)};")
    print(f"\npub(super) static NODES: [Node; {len(nodes)}] = [")
    for row in nodes:
        *args, constant = row.split(",")
        kind, axis, count, loc, der, child = map(int, args)
        if kind == 1:
            print(f"    Constant({literal(constant)}),")
        else:
            print(f"    Spline({axis}, &[")
            for i in range(count):
                print(f"        ({floats[loc+i]}, {floats[der+i]}, {children[child+i]}),")
            print("    ]),")
    print("];")


def sine(root):
    source = (root / "src/sin_table.h").read_text(encoding="utf-8")
    entries = re.findall(r"(-?0x[0-9a-f.]+p[-+]?\d+)f", source)
    values = [float.fromhex(token) for token in entries]
    if len(values) != 65536:
        raise ValueError("expected 65536 sine values")
    for i, value in enumerate(values):
        j = i & 32767
        reflected = values[min(j, 32768 - j)]
        expected = f32(-reflected if i > 32768 else reflected)
        if i == 32768:
            expected = struct.pack("<I", 0x250D3132)
        if f32(value) != expected:
            raise ValueError(f"cannot reconstruct sine entry {i}")
    sys.stdout.buffer.write(b"".join(map(f32, values[:16385])))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("table", choices=("terrain", "sin"))
    args = parser.parse_args()
    (terrain if args.table == "terrain" else sine)(args.checkout)
