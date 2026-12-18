"""Count blocks in scout windows from Java Edition 1.21 region files."""
import argparse
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import struct
import sys
import zlib

AIR = {"minecraft:air", "minecraft:cave_air", "minecraft:void_air"}
WINDOW_HELP = ("scout JSON lines; x,z is the minimum block corner, through "
               "x+size-1,z+size-1 inclusive")


def read_windows(path):
    with path.open(encoding="utf-8") as stream:
        for number, line in enumerate(stream, 1):
            try:
                row = json.loads(line)
                x, z, size = row["x"], row["z"], row["size"]
                if any(type(value) is not int for value in (x, z, size)) or size <= 0:
                    raise ValueError("expected integer x,z and positive integer size")
            except (KeyError, ValueError, TypeError) as error:
                raise ValueError(f"{path}:{number}: invalid window ({error})") from error
            yield x, z, size


def chunks(x, z, size):
    for cz in range(z // 16, (z + size - 1) // 16 + 1):
        for cx in range(x // 16, (x + size - 1) // 16 + 1):
            yield cx, cz


def read_exact(stream, length):
    data = stream.read(length)
    if len(data) != length:
        raise ValueError("truncated data")
    return data


class NBT:
    def __init__(self, data):
        self.stream = BytesIO(data)
        self.size = len(data)

    def number(self, fmt):
        return struct.unpack(">" + fmt, read_exact(self.stream, struct.calcsize(">" + fmt)))[0]

    def string(self):
        data = read_exact(self.stream, self.number("H"))
        # Java's modified UTF-8 encodes NUL and UTF-16 surrogates separately.
        return data.replace(b"\xc0\x80", b"\0").decode("utf-8", "surrogatepass")

    def length(self):
        count = self.number("i")
        if count < 0 or count > self.size - self.stream.tell():
            raise ValueError("invalid NBT length")
        return count

    def payload(self, kind):
        if 1 <= kind <= 6:
            return self.number("bhiqfd"[kind - 1])
        if kind == 8:
            return self.string()
        if kind == 9:
            element = self.number("B")
            count = self.length()
            if element > 12 or (element == 0 and count):
                raise ValueError("invalid NBT list type")
            return [self.payload(element) for _ in range(count)]
        if kind == 10:
            compound = {}
            while (child := self.number("B")) != 0:
                name = self.string()
                compound[name] = self.payload(child)
            return compound
        if kind in (7, 11, 12):
            count = self.length()
            fmt = f">{count}" + {7: "b", 11: "i", 12: "q"}[kind]
            return struct.unpack(fmt, read_exact(self.stream, struct.calcsize(fmt)))
        raise ValueError(f"unknown NBT tag {kind}")

    def root(self):
        if self.number("B") != 10:
            raise ValueError("expected NBT root compound")
        self.string()
        root = self.payload(10)
        if self.stream.tell() != self.size:
            raise ValueError("trailing NBT data")
        return root


def read_chunk(region, cx, cz):
    """Return the saved chunk, or None for a missing file or empty slot."""
    path = region / f"r.{cx // 32}.{cz // 32}.mca"
    try:
        stream = path.open("rb")
    except FileNotFoundError:
        return None
    with stream:
        stream.seek(4 * (cx % 32 + 32 * (cz % 32)))
        location = int.from_bytes(read_exact(stream, 4), "big")
        if not location:
            return None
        sector, sectors = divmod(location, 256)
        if sector < 2 or not sectors:
            raise ValueError(f"invalid chunk location in {path}")
        stream.seek(sector * 4096)
        length, flags = struct.unpack(">IB", read_exact(stream, 5))
        compression = flags & 127
        if compression not in (1, 2, 3):
            raise ValueError(f"unsupported compression {compression} in {path}")
        if length < 1 or length + 4 > sectors * 4096:
            raise ValueError(f"invalid chunk length in {path}")
        if flags & 128:
            external = region / f"c.{cx}.{cz}.mcc"
            try:
                data = external.read_bytes()
            except FileNotFoundError:
                raise ValueError(f"missing external chunk {external}") from None
        else:
            data = read_exact(stream, length - 1)
    try:
        if compression != 3:
            data = zlib.decompress(data, 31 if compression == 1 else 15)
        return NBT(data).root()
    except (zlib.error, ValueError) as error:
        raise ValueError(f"chunk {cx},{cz} in {path}: {error}") from error


def unpack_states(palette, words):
    bits = max(4, (len(palette) - 1).bit_length())
    per_word = 64 // bits
    mask = (1 << bits) - 1
    if len(words) != (4096 + per_word - 1) // per_word:
        raise ValueError("invalid packed block count")
    blocks = []
    for word in words:
        for _ in range(min(per_word, 4096 - len(blocks))):
            blocks.append(palette[word & mask])
            word >>= bits
    return blocks


def count_chunk(chunk, cx, cz, window, ymin, ymax, counts, surface):
    x, z, size = window
    xs = range(max(0, x - 16 * cx), min(16, x + size - 16 * cx))
    zs = range(max(0, z - 16 * cz), min(16, z + size - 16 * cz))
    columns = [dz * 16 + dx for dz in zs for dx in xs]
    sections = {s["Y"]: s["block_states"] for s in chunk.get("sections", [])
                if "block_states" in s}
    # Work downwards, dropping columns as soon as their surface is known.
    top = {}
    uncovered = ymax - ymin + 1
    for sy in sorted(sections, reverse=True):
        first = max(0, ymin - 16 * sy)
        stop = min(16, ymax + 1 - 16 * sy)
        if first >= stop:
            continue
        uncovered -= stop - first
        states = sections[sy]
        palette = [entry["Name"] for entry in states["palette"]]
        if not palette or not all(isinstance(name, str) for name in palette):
            raise ValueError("invalid block palette")
        if len(palette) == 1:
            name = palette[0]
            counts[name] += (stop - first) * len(columns)
            if name not in AIR:
                for column in columns:
                    top.setdefault(column, name)
            continue
        blocks = unpack_states(palette, states["data"])
        if len(columns) == 256:
            counts.update(blocks[first * 256:stop * 256])
        else:
            counts.update(blocks[dy * 256 + column] for dy in range(first, stop)
                          for column in columns)
        for column in columns:
            if column in top:
                continue
            for dy in range(stop - 1, first - 1, -1):
                name = blocks[dy * 256 + column]
                if name not in AIR:
                    top[column] = name
                    break
    # Only a finished chunk implies air for omitted sections.
    if uncovered and chunk.get("Status") == "minecraft:full":
        counts["minecraft:air"] += uncovered * len(columns)
    surface.update(top.values())


def tally(region, window, ymin, ymax):
    counts = Counter()
    surface = Counter()
    complete = True
    for cx, cz in chunks(*window):
        chunk = read_chunk(region, cx, cz)
        if chunk is None or chunk.get("Status") != "minecraft:full":
            complete = False
        if chunk is not None:
            count_chunk(chunk, cx, cz, window, ymin, ymax, counts, surface)
    x, z, size = window
    return dict(x=x, z=z, size=size, complete=complete,
                counts=dict(sorted(counts.items())), surface=dict(sorted(surface.items())))


def main():
    parser = argparse.ArgumentParser(prog="tally", description=__doc__)
    parser.add_argument("--region", required=True, type=Path)
    parser.add_argument("--windows", required=True, type=Path, help=WINDOW_HELP)
    parser.add_argument("--ymin", type=int, default=-64)
    parser.add_argument("--ymax", type=int, default=319)
    args = parser.parse_args()
    try:
        if not -64 <= args.ymin <= args.ymax <= 319:
            raise ValueError("y range must be within -64..319")
        if not args.region.is_dir():
            raise ValueError(f"not a region directory: {args.region}")
        for window in read_windows(args.windows):
            print(json.dumps(tally(args.region, window, args.ymin, args.ymax)))
    except (OSError, ValueError, LookupError, TypeError, RecursionError) as error:
        print(f"tally: {error}", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
