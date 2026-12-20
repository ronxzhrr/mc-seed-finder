"""Pure view maths for the control panel's seed map. No tkinter here."""
from collections import Counter
import json
import struct
import zlib

import model

SCALES = (1, 2, 4, 8, 16, 32, 64, 128, 256)
# Entry label of each layer's AFK point; the panel pins the layer's --afk to a clicked one.
AFK_ENTRY = dict(slime="史萊姆 AFK", hut="小屋 AFK", monument="神殿 AFK")
FORTRESS_GROUPS = [("crossroads", "十字路口"), ("bridge", "橋"), ("spawner", "烈焰人生怪磚"),
                   ("wart", "地獄疙瘩"), ("corridor", "走廊")]
NULL_AT_SCALE = {"slime": ("史萊姆區塊", lambda r: (r.get("slime") or {}).get("chunks", 0)),
                 "monument": ("海底神殿", lambda r: r.get("monuments", 0)),
                 "fortress": ("地獄堡壘", lambda r: r.get("fortress", 0))}


def command(engine, version, seed, centre, size, scale, out, ids=None, huts=False,
            layers=(), dimension="overworld", afk=None):
    x, z = centre
    w, h = size
    args = [engine, "map", "--version", version, "--seed", str(seed), "--center", f"{x},{z}",
            "--size", f"{w}x{h}", "--scale", str(scale), "--out", out]
    if ids is not None:
        args += ["--ids", ids]
    if layers:
        args += ["--layers", ",".join(layers)]
    if dimension == "nether":
        args += ["--dimension", "nether"]
    for layer, (x, z) in sorted((afk or {}).items()):
        args += ["--afk", f"{layer}:{x},{z}"]
    return args if huts else args + ["--no-huts"]


def parse_result(stdout):
    """The engine's stdout: one JSON line; warnings go to stderr."""
    return json.loads(stdout)


def biome_at(ids, w, px, py):
    """Biome id of pixel (px, py), or None outside the view."""
    i = py * w + px
    return ids[i] if 0 <= px < w and 0 <= i < len(ids) else None


def legend(ids, names):
    """[(name, id, count)] for each biome in the grid, most pixels first."""
    rows = [(names[str(i)], i, n) for i, n in Counter(ids).items()]
    return sorted(rows, key=lambda r: (-r[2], r[1]))


def origin(centre, size, scale):
    # Same maths as View.centred in crates/map/src/lib.rs; // is floor division like div_euclid.
    x, z = centre
    w, h = size
    return x // scale * scale - w // 2 * scale, z // scale * scale - h // 2 * scale


def to_block(px, py, centre, size, scale):
    x0, z0 = origin(centre, size, scale)
    return x0 + px * scale, z0 + py * scale


def to_pixel(x, z, centre, size, scale):
    x0, z0 = origin(centre, size, scale)
    return (x-x0) // scale, (z-z0) // scale


def zoom(scale, steps):
    """steps < 0 zooms in (smaller scale), > 0 zooms out; clamps to SCALES."""
    i = min(max(SCALES.index(scale)+steps, 0), len(SCALES)-1)
    return SCALES[i]


def zoom_at(centre, size, scale, new_scale, px, py):
    """View centre that keeps the block under pixel (px, py) there after the scale changes.

    The new origin is aligned to new_scale, so the block moves by less than one new pixel."""
    bx, bz = to_block(px, py, centre, size, scale)
    w, h = size
    return bx + (w//2-px)*new_scale, bz + (h//2-py)*new_scale


def too_small(box_px, min_px=6):
    """True when a pixel box (left, top, right, bottom) is under min_px on both sides."""
    left, top, right, bottom = box_px
    return max(right-left, bottom-top) < min_px


def fit_scale(size, radius=128):
    """Smallest scale of at least 2 at which a circle of `radius` blocks fits the canvas."""
    return next((s for s in SCALES if s >= 2 and 2*radius/s <= min(size)), SCALES[-1])


def fortress_groups(pieces):
    """{start (x, z): [piece, ...]}: the engine's fortress pieces grouped per fortress."""
    groups = {}
    for piece in pieces:
        groups.setdefault(tuple(piece["start"]), []).append(piece)
    return groups


def entries(stdout, layers, dimension, size=(640, 480)):
    """[(label, x, z, scale)] for the structure list: what the engine reported for the ticked layers.

    A single structure opens at scale 1, an AFK point at the scale where its 128 circle fits `size`."""
    out = []
    if dimension == "nether":
        if any(k.startswith("fortress") for k in layers):
            for (x, z), pieces in fortress_groups(stdout.get("fortress") or []).items():
                crossroads = sum(p["group"] == "crossroads" for p in pieces)
                out.append((f"堡壘 · {x}, {z} · 十字路口 {crossroads}", x, z, 1))
        return out
    wide = fit_scale(size)
    if "slime" in layers and stdout.get("slime"):
        a = stdout["slime"]["afk"]
        out.append((f'{AFK_ENTRY["slime"]} · {a["count"]} 區塊 · {a["x"]}, {a["z"]}', a["x"], a["z"], wide))
    if "hut" in layers:
        a = stdout.get("hut_afk")
        if a:
            out.append((f'{AFK_ENTRY["hut"]} · {a["blocks"]} 格 · {a["x"]}, {a["y"]}, {a["z"]}', a["x"], a["z"], wide))
        out += [(f"小屋 · {x}, {z}", x, z, 1) for x, z in stdout.get("huts") or []]
    if "monument" in layers:
        a = stdout.get("monument_afk")
        if a:
            out.append((f'{AFK_ENTRY["monument"]} · {a["area"]} / 13456 · {a["x"]}, {a["z"]}', a["x"], a["z"], wide))
        out += [(f"神殿 · {x}, {z}", x, z, 1) for x, z in stdout.get("monuments") or []]
    return out


def afk_layer(label):
    """The layer whose AFK point a list entry names, else None."""
    return next((k for k, text in AFK_ENTRY.items() if label.startswith(text)), None)


def position(hit):
    pos = hit.get("center", (hit.get("x"), hit.get("z")))
    return None if pos is None or None in pos else list(pos)


def positions(chosen, rules):
    """Structure position per rule for a hit row; Nether rules and rules without a position are left out."""
    found = {k: position(v["hit"]) for k, v in chosen.items() if not model.is_nether_rule(k, rules[k])}
    return {k: pos for k, pos in found.items() if pos is not None}


def markers(row):
    return [(k, x, z) for k, (x, z) in row.get("positions", {}).items()]


def centre(row):
    """Where a hit opens: its first structure position, else the origin."""
    return next(iter(markers(row)), ("", 0, 0))[1:]


# Map layer that scores a rule's hit AFK point; only witch clusters carry an engine afk today.
AFK_LAYER = dict(witch="hut")


def afk_points(row):
    """{layer: (x, z)} for each hit rule with an engine AFK point [x, y, z] stored in the row."""
    found = {}
    for k, p in (row.get("afks") or {}).items():
        if k in AFK_LAYER and AFK_LAYER[k] not in found and p and len(p) == 3:
            found[AFK_LAYER[k]] = (p[0], p[2])
    return found


def convert_centre(centre, dimension):
    """View centre in the dimension switched to: Nether blocks are Overworld blocks / 8, rounded down."""
    x, z = centre
    return (x//8, z//8) if dimension == "nether" else (x*8, z*8)


def hidden_layers(stdout, layers):
    """zh names of the asked layers the engine left out (null) because the view is too zoomed out."""
    return [NULL_AT_SCALE[k][0] for k in layers if k in NULL_AT_SCALE and NULL_AT_SCALE[k][1](stdout) is None]


def rect(x0, z0, x1, z1, centre, size, scale):
    """Pixel box (left, top, right, bottom) of the block box x0..x1, z0..z1 (x1, z1 exclusive)."""
    ox, oz = origin(centre, size, scale)
    return (x0-ox)/scale, (z0-oz)/scale, (x1-ox)/scale, (z1-oz)/scale


def chunk_rect(cx, cz, centre, size, scale):
    return rect(cx*16, cz*16, cx*16+16, cz*16+16, centre, size, scale)


def box_rect(box, centre, size, scale):
    """Pixel box of an engine box [x0,y0,z0,x1,y1,z1], whose maxima are inclusive blocks."""
    return rect(box[0], box[2], box[3]+1, box[5]+1, centre, size, scale)


def circle_box(x, z, radius, centre, size, scale):
    return rect(x-radius, z-radius, x+radius, z+radius, centre, size, scale)


def slime_png(chunks, centre, size, scale, rgba=(61, 220, 95, 110)):
    """RGBA PNG bytes of the view with each slime chunk filled; Tk blends the alpha over the map."""
    w, h = size
    px = bytearray(w*h*4)
    for cx, cz in chunks:
        l0, t0, r0, b0 = chunk_rect(cx, cz, centre, size, scale)
        l, t = int(l0), int(t0)
        r, b = l+max(round(r0-l0), 1), t+max(round(b0-t0), 1)
        l, r, t, b = max(l, 0), min(r, w), max(t, 0), min(b, h)
        if l < r:
            for y in range(t, b):
                px[(y*w+l)*4:(y*w+r)*4] = bytes(rgba)*(r-l)
    def chunk(tag, data):
        body = tag + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))
    raw = b"".join(b"\0" + bytes(px[y*w*4:(y+1)*w*4]) for y in range(h))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
