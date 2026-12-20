"""Draw the app mark: an isometric pixel cube split into Overworld, Nether and End.

--split x: three vertical slabs side by side. --split z: three stacked layers.
Prints SVG to stdout. Textures come from a seeded RNG, so output is stable.
usage: python3 tools/logo/cube.py [--split x|z] [--gap N] [--bg] [--size PX] > mark.svg
"""
import argparse
import math
import random
from xml.etree import ElementTree

N = 18          # pixels per cube edge
SLAB = N // 3   # each world gets a third
SHADE = {"top": 1.0, "front": 0.80, "side": 0.62}

# Original palettes. Each world: top, side, fringe depth, fringe palette.
WORLDS = [
    (["#6fb33f", "#5e9e34", "#7fc24a", "#4f8a2b"], ["#8a5a3b", "#7a4e33", "#9a6844", "#6a432c"], 3, ["#5e9e34", "#4f8a2b"]),
    (["#b02a2a", "#952222", "#c43a32", "#7d1c1c"], ["#6e2626", "#5a1e1e", "#843030", "#4a1818"], 2, ["#952222", "#b02a2a"]),
    (["#e6e3a6", "#d6d394", "#efedba", "#c3bf82"], ["#e6e3a6", "#d6d394", "#efedba", "#c3bf82"], 0, []),
]


def shade(hex_color, k):
    r, g, b = (int(hex_color[i:i + 2], 16) for i in (1, 3, 5))
    return "#%02x%02x%02x" % tuple(min(255, round(c * k)) for c in (r, g, b))


def project(x, y, z, s):
    return ((x - y) * math.cos(math.pi / 6) * s, (x + y) * 0.5 * s - z * s)


def pick(rng, pal):
    return rng.choices(pal, weights=[5, 3, 2, 1][:len(pal)])[0]


def side_color(rng, world, depth_from_top, u):
    _, side, fringe, fpal = world
    drip = fringe and (u * 7 + 3) % 5 == 0  # ragged fringe: some columns drip one pixel lower
    if depth_from_top < fringe + (1 if drip else 0):
        return pick(rng, fpal)
    return pick(rng, side)


def box(k, origin, size, draw):
    """Pixel faces +x, +y, +z of a box at origin (x, y, z) with size (w, d, h), in that paint order."""
    rng = random.Random(1000 + k)
    world = WORLDS[k]
    (bx, by, bz), (w, d, h) = origin, size
    for y in range(d):
        for z in range(h):
            X = bx + w
            draw([(X, by + y, bz + z), (X, by + y + 1, bz + z), (X, by + y + 1, bz + z + 1), (X, by + y, bz + z + 1)],
                 shade(side_color(rng, world, h - 1 - z, y), SHADE["side"]))
    for x in range(w):
        for z in range(h):
            Y = by + d
            draw([(bx + x, Y, bz + z), (bx + x + 1, Y, bz + z), (bx + x + 1, Y, bz + z + 1), (bx + x, Y, bz + z + 1)],
                 shade(side_color(rng, world, h - 1 - z, x + k * w), SHADE["front"]))
    for x in range(w):
        for y in range(d):
            Z = bz + h
            draw([(bx + x, by + y, Z), (bx + x + 1, by + y, Z), (bx + x + 1, by + y + 1, Z), (bx + x, by + y + 1, Z)],
                 shade(pick(rng, world[0]), SHADE["top"]))


def boxes(split, gap):
    """(world index, origin, size) in paint order, back to front."""
    if split == "x":
        return [(k, (k * (SLAB + gap), 0, 0), (SLAB, N, N)) for k in range(3)]
    # z: End at the bottom, Overworld on top; paint bottom first.
    return [(k, (0, 0, (2 - k) * (SLAB + gap)), (N, N, SLAB)) for k in (2, 1, 0)]


def svg(split, gap, size, bg):
    items = boxes(split, gap)
    corners = [(ox + dx * w, oy + dy * d, oz + dz * h)
               for _, (ox, oy, oz), (w, d, h) in items for dx in (0, 1) for dy in (0, 1) for dz in (0, 1)]
    pts = [project(*c, 1) for c in corners]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    pad = 0.18 if bg else 0.04
    s = size * (1 - 2 * pad) / max(max(xs) - min(xs), max(ys) - min(ys))
    ox = size / 2 - (min(xs) + max(xs)) / 2 * s
    oy = size / 2 - (min(ys) + max(ys)) / 2 * s
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" width="%d" height="%d">'
             % (size, size, size, size)]
    if bg:
        # macOS icon grid: 824/1024 body, ~185/1024 corner radius
        m, body = size * 100 / 1024, size * 824 / 1024
        parts.append('<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#26314a"/>'
                     '<stop offset="1" stop-color="#121722"/></linearGradient></defs>')
        parts.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="%.1f" fill="url(#sky)"/>'
                     % (m, m, body, body, size * 185 / 1024))

    for k, origin, sz in items:
        # One path per colour per box; faces of one box never overlap, so order inside a box is free.
        paths = {}
        box(k, origin, sz, lambda quad, fill: paths.setdefault(fill, []).append(
            "M" + "L".join("%.1f %.1f" % (ox + a * s, oy + b * s) for a, b in (project(*q, 1) for q in quad)) + "Z"))
        # same-colour stroke hides anti-aliased seams between neighbouring pixels
        parts += ['<path d="%s" fill="%s" stroke="%s" stroke-width="%.2f"/>' % ("".join(d), c, c, size / 1024)
                  for c, d in paths.items()]
    parts.append("</svg>")
    return "\n".join(parts)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--split", choices=["x", "z"], default="x")
    ap.add_argument("--gap", type=float, default=1.0)
    ap.add_argument("--size", type=int, default=1024)
    ap.add_argument("--bg", action="store_true")
    a = ap.parse_args()
    assert N % 3 == 0, "N must split into three equal parts"
    out = svg(a.split, a.gap, a.size, a.bg)
    ElementTree.fromstring(out)  # self-check: well-formed SVG
    print(out)
