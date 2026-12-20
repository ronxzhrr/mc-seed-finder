"""Pure view maths for the control panel's seed map. No tkinter here."""
from collections import Counter
import json

import model

SCALES = (4, 16, 64, 256)


def command(engine, version, seed, centre, size, scale, out, ids=None, huts=False):
    x, z = centre
    w, h = size
    args = [engine, "map", "--version", version, "--seed", str(seed), "--center", f"{x},{z}",
            "--size", f"{w}x{h}", "--scale", str(scale), "--out", out]
    if ids is not None:
        args += ["--ids", ids]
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
