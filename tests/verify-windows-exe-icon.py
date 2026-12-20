"""SeedFinder.exe carries the app icon: every image of assets/logo/SeedFinder.ico sits in the exe.

usage: python -I tests/verify-windows-exe-icon.py <SeedFinder.exe>
"""
import struct
import sys
from pathlib import Path

exe = Path(sys.argv[1]).read_bytes()
ico = (Path(__file__).resolve().parents[1] / "assets" / "logo" / "SeedFinder.ico").read_bytes()
_, kind, count = struct.unpack_from("<HHH", ico)
assert kind == 1 and count > 0, "SeedFinder.ico is not an icon file"
missing = []
for i in range(count):
    w, _, _, _, _, _, size, offset = struct.unpack_from("<BBBBHHII", ico, 6 + 16 * i)
    if ico[offset:offset + size] not in exe:
        missing.append(w or 256)
if missing:
    sys.exit("icon images missing from the exe: %s px" % missing)
print("exe icon ok: %d images" % count)
