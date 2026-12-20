"""Pack square PNGs into SeedFinder.ico and SeedFinder.res (Windows exe icon, no rc.exe needed).

usage: python3 tools/logo/make-win-icon.py <out_dir> <png>...
Each PNG is stored as is (PNG-in-ICO, Windows Vista+). The .res holds RT_ICON 1..n plus
RT_GROUP_ICON 1; MSVC link.exe takes it as an input file.
"""
import struct
import sys
from pathlib import Path

RT_ICON, RT_GROUP_ICON = 3, 14
LANG_EN_US = 0x0409


def png_size(data):
    assert data[:8] == b"\x89PNG\r\n\x1a\n" and data[12:16] == b"IHDR", "not a PNG"
    w, h = struct.unpack(">II", data[16:24])
    assert w == h and w <= 256, "icon images must be square, at most 256 px"
    return w


def entry_dims(w):
    return 0 if w == 256 else w  # 0 means 256 in ICO and group entries


def ico(images):
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    for w, data in images:
        out += struct.pack("<BBBBHHII", entry_dims(w), entry_dims(w), 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    return out + b"".join(d for _, d in images)


def res_entry(rtype, name, flags, data):
    # 32-byte header with ordinal type and name, then data padded to 4 bytes.
    head = struct.pack("<IIHHHHIHHII", len(data), 32, 0xFFFF, rtype, 0xFFFF, name, 0, flags, LANG_EN_US, 0, 0)
    return head + data + b"\0" * (-len(data) % 4)


def res(images):
    out = struct.pack("<IIHHHHIHHII", 0, 32, 0xFFFF, 0, 0xFFFF, 0, 0, 0, 0, 0, 0)  # empty first entry marks a 32-bit .res
    group = struct.pack("<HHH", 0, 1, len(images))
    for i, (w, data) in enumerate(images, 1):
        out += res_entry(RT_ICON, i, 0x1010, data)
        group += struct.pack("<BBBBHHIH", entry_dims(w), entry_dims(w), 0, 0, 1, 32, len(data), i)
    return out + res_entry(RT_GROUP_ICON, 1, 0x1030, group)


def check_res(blob, images):
    """Walk the .res back: every icon is there byte for byte and the group lists them all."""
    pos, icons, group = 0, {}, None
    while pos < len(blob):
        size, hsize, _, rtype, _, name = struct.unpack_from("<IIHHHH", blob, pos)
        data = blob[pos + hsize:pos + hsize + size]
        if rtype == RT_ICON:
            icons[name] = data
        elif rtype == RT_GROUP_ICON:
            group = data
        pos += hsize + size + (-size % 4)
    assert pos == len(blob) and group is not None
    assert struct.unpack_from("<HHH", group) == (0, 1, len(images))
    for i, (_, data) in enumerate(images, 1):
        assert icons[i] == data


if __name__ == "__main__":
    out_dir = Path(sys.argv[1])
    images = sorted(((png_size(d), d) for d in (Path(p).read_bytes() for p in sys.argv[2:])), key=lambda x: x[0])
    assert images, "give at least one PNG"
    blob = res(images)
    check_res(blob, images)
    (out_dir / "SeedFinder.ico").write_bytes(ico(images))
    (out_dir / "SeedFinder.res").write_bytes(blob)
    print("wrote SeedFinder.ico SeedFinder.res:", ", ".join(str(w) for w, _ in images), "px")
