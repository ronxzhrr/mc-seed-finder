"""Independent writer for small Java Edition test worlds."""
import gzip
import struct
import tempfile
import zlib


def scratch():
    return tempfile.TemporaryDirectory()


def string(value):
    data = value.encode()
    return struct.pack(">H", len(data)) + data


def tag(kind, name, data):
    return bytes([kind]) + string(name) + data


def section(y, blocks):
    palette = list(dict.fromkeys(blocks))
    entries = b"".join(tag(8, "Name", string(name)) + b"\0" for name in palette)
    states = tag(9, "palette", struct.pack(">Bi", 10, len(palette)) + entries)
    if len(palette) > 1:
        # Test palettes use four bits through 16 entries, five through 32.
        width = 4 if len(palette) <= 16 else 5
        words = []
        word = offset = 0
        for block in blocks:
            if offset + width > 64:
                words.append(word)
                word = offset = 0
            word |= palette.index(block) << offset
            offset += width
        words.append(word)
        states += tag(12, "data", struct.pack(f">i{len(words)}Q", len(words), *words))
    return tag(1, "Y", struct.pack(">b", y)) + tag(10, "block_states", states + b"\0") + b"\0"


def chunk(sections=(), status="minecraft:full"):
    # Exercise unrelated NBT before Status, including all other payload types.
    extra = b"".join(tag(kind, str(kind), bytes(length))
                     for kind, length in [(2, 2), (3, 4), (4, 8), (5, 4), (6, 8)])
    extra += tag(7, "bytes", struct.pack(">i3s", 3, b"abc"))
    extra += tag(11, "ints", struct.pack(">iii", 2, -1, 2))
    extra += tag(9, "empty", bytes(5))
    data = struct.pack(">Bi", 10, len(sections)) + b"".join(sections)
    return tag(10, "", extra + tag(8, "Status", string(status)) + tag(9, "sections", data) + b"\0")


def write_regions(directory, chunks):
    directory.mkdir(parents=True, exist_ok=True)
    regions = {}
    for (x, z), (compression, payload) in chunks.items():
        path = directory / f"r.{x // 32}.{z // 32}.mca"
        region = regions.setdefault(path, bytearray(8192))
        if payload is not None and compression in (1, 129):
            payload = gzip.compress(payload)
        elif payload is not None and compression in (2, 130):
            payload = zlib.compress(payload)
        if compression & 128:
            if payload is not None:
                (directory / f"c.{x}.{z}.mcc").write_bytes(payload)
            payload = b""
        record = struct.pack(">IB", len(payload) + 1, compression) + payload
        record += bytes(-len(record) % 4096)
        slot = 4 * (x % 32 + 32 * (z % 32))
        struct.pack_into(">I", region, slot, (len(region) // 4096 << 8) | (len(record) // 4096))
        region.extend(record)
    for path, region in regions.items():
        path.write_bytes(region)
