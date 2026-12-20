#!/usr/bin/env python3
"""Pinned acceptance check for plans/2026-12-15-seed-map.feature (@S1-@S7).

Expected values come from cubiomes c46948910d (tools/biome-oracle, tests/fixtures/map),
the feature text and the biome fixtures, never from this repo's code. @S8 (speed) is
checked by the tester. Exit 0 only when every scenario passes.
"""
import atexit
import csv
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from collections import defaultdict

ROOT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip()
os.chdir(ROOT)
BIN = os.path.join(ROOT, "target/debug/mc-seed-finder")
FIX = os.path.join(ROOT, "tests/fixtures/map")
BASE = bool(os.environ.get("VERIFY_GATE_BASE"))
TMP = tempfile.mkdtemp(prefix="verify-map-")
atexit.register(shutil.rmtree, TMP, True)
failed = False

W, H = 80, 24
CENTRE = {"0": (0, 0), "123456789": (860220, 708904)}
HUTS_ORDER = [[-2400, -2752], [-2320, -2544], [-1952, -2896], [-1824, 304], [-1680, 784]]


def report(tag, ok, detail=""):
    global failed
    print(("PASS " if ok else "FAIL ") + tag + ("" if ok else ": " + detail[:500]))
    if not ok:
        failed = True
        if BASE:
            sys.exit(1)


def run(*args, cwd=None):
    p = subprocess.run([BIN, *args], capture_output=True, text=True, encoding="utf-8", cwd=cwd)
    return p.returncode, p.stdout, p.stderr


def lines(out):
    return [json.loads(l) for l in out.splitlines() if l.strip()]


def tsv(name):
    with open(os.path.join(FIX, name), encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


COLOURS = {int(r["id"]): (int(r["r"]), int(r["g"]), int(r["b"])) for r in tsv("colours.tsv")}
COLOUR_BY_NAME = {r["name"]: COLOURS[int(r["id"])] for r in tsv("colours.tsv")}


def read_ppm(path):
    with open(path, "rb") as f:
        data = f.read()
    m = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", data)
    if not m:
        raise ValueError("not a P6 PPM with maxval 255")
    w, h = int(m.group(1)), int(m.group(2))
    body = data[m.end():]
    if len(body) != 3 * w * h:
        raise ValueError(f"PPM body {len(body)} bytes, want {3 * w * h}")
    return w, h, body


def ppm_px(body, w, i, j):
    o = 3 * (j * w + i)
    return tuple(body[o:o + 3])


def png_ihdr(path):
    with open(path, "rb") as f:
        head = f.read(33)
    if head[:8] != b"\x89PNG\r\n\x1a\n" or head[12:16] != b"IHDR":
        raise ValueError("no PNG signature and IHDR")
    w, h = struct.unpack(">II", head[16:24])
    return w, h, head[24], head[25]


def marked(huts, x0, z0, scale, w, h):
    # cells covered by a 3x3 marker centred on each hut's pixel, clipped to the map
    cells = set()
    for hx, hz in huts:
        ci = (hx - x0) // scale
        cj = (hz - z0) // scale
        for dj in (-1, 0, 1):
            for di in (-1, 0, 1):
                i, j = ci + di, cj + dj
                if 0 <= i < w and 0 <= j < h:
                    cells.add((i, j))
    return cells


def tui_frame(head, keys, wait=False):
    args = ["tui", *head, "--frame", "80x24", "--keys", keys, *(["--wait"] if wait else [])]
    code, out, err = run(*args)
    if code != 0:
        return None, f"code={code} err={err.strip()}"
    rows = out[:-1].split("\n") if out.endswith("\n") else out.split("\n")
    if len(rows) != H or any(len(r) != W for r in rows):
        return None, f"frame shape {len(rows)} rows, lengths {[len(r) for r in rows][:5]}"
    return [r.rstrip(" ") for r in rows], ""


def status_fields(rows):
    return rows[-1].split(" · ") if rows else []


# @S1
try:
    groups = defaultdict(dict)
    for r in tsv("grid.tsv"):
        key = (r["version"], r["seed"], int(r["scale"]))
        groups[key][(int(r["i"]), int(r["j"]))] = (int(r["biome"]), int(r["x0"]), int(r["z0"]), int(r["y"]))
    bad = []
    checked = 0
    for (version, seed, scale), cells in sorted(groups.items()):
        cx, cz = CENTRE[seed]
        out_path = os.path.join(TMP, "case.ppm")
        code, out, err = run("map", "--version", version, "--seed", seed, "--center", f"{cx},{cz}",
                             "--size", "16x16", "--scale", str(scale), "--out", out_path)
        tag = f"{version} {seed} {scale}"
        if code != 0:
            bad.append(f"{tag}: code={code} err={err.strip()}")
            continue
        meta = lines(out)[0]
        _, x0, z0, y = next(iter(cells.values()))
        if (meta.get("x0"), meta.get("z0"), meta.get("y"), meta.get("scale")) != (x0, z0, y, scale) \
                or (meta.get("width"), meta.get("height")) != (16, 16):
            bad.append(f"{tag}: meta {meta}")
            continue
        w, h, body = read_ppm(out_path)
        skip = marked(meta["huts"], x0, z0, scale, 16, 16)
        for (i, j), (biome, _, _, _) in cells.items():
            if (i, j) in skip:
                continue
            checked += 1
            if ppm_px(body, 16, i, j) != COLOURS[biome]:
                bad.append(f"{tag} pixel {i},{j}: got {ppm_px(body, 16, i, j)} want {COLOURS[biome]}")
                break
    n_cells = sum(len(c) for c in groups.values())
    report("S1", len(groups) == 64 and n_cells == 16384 and not bad,
           f"groups={len(groups)} cells={n_cells} checked={checked} " + "; ".join(bad[:3]))
except Exception as e:
    report("S1", False, repr(e))

# @S2
try:
    p = os.path.join(TMP, "p.ppm")
    code, out, err = run("map", "--version", "1.21.1", "--seed", "123456789", "--center", "860220,708904",
                         "--size", "1x1", "--scale", "4", "--y", "16", "--out", p)
    w, h, body = read_ppm(p)
    code2, out2, err2 = run("biome", "--version", "1.21.1", "--seed", "123456789", "--at", "860220,16,708904")
    rows = lines(out2) if code2 == 0 else []
    ok = (code == 0 and (w, h) == (1, 1) and body == bytes(COLOUR_BY_NAME["plains"])
          and len(rows) == 1 and rows[0]["biome"] == "plains")
    report("S2", ok, f"{code} {err} | {code2} {out2} {err2}")
except Exception as e:
    report("S2", False, repr(e))

# @S3
try:
    p = os.path.join(TMP, "m.ppm")
    code, out, err = run("map", "--version", "1.21.4", "--seed", "0", "--center", "0,0", "--size", "512x512",
                         "--scale", "16", "--out", p)
    rows = lines(out) if code == 0 else []
    m = rows[0] if len(rows) == 1 else {}
    meta_ok = (all(m.get(k) == v for k, v in {"x0": -4096, "z0": -4096, "width": 512, "height": 512,
                                                 "scale": 16, "y": 64}.items())
               and m.get("huts") == HUTS_ORDER)
    w, h, body = read_ppm(p)
    px_ok = (w, h) == (512, 512) and ppm_px(body, 512, 106, 84) == (0, 0, 0)
    p26 = os.path.join(TMP, "m26.ppm")
    code2, out2, err2 = run("map", "--version", "26.2", "--seed", "0", "--center", "0,0", "--size", "512x512",
                            "--scale", "16", "--out", p26)
    rows2 = lines(out2) if code2 == 0 else []
    ok2 = len(rows2) == 1 and rows2[0].get("huts") == HUTS_ORDER
    report("S3", meta_ok and px_ok and ok2, f"{code} {out} {err} | {code2} {out2} {err2}")
except Exception as e:
    report("S3", False, repr(e))

# @S4
try:
    cases = [
        (["map", "--version", "1.21.4", "--seed", "0", "--scale", "3"],
         "invalid --scale: use 1, 2, 4, 8, 16, 32, 64, 128 or 256"),
        (["map", "--version", "1.21.4", "--seed", "0", "--size", "5000x10"],
         "invalid --size: each side 1..=4096"),
        (["map", "--version", "1.19.2", "--seed", "0"],
         'unsupported version "1.19.2"'),
        (["map", "--version", "1.21.4", "--seed", "0", "--out", "x.jpg"],
         "invalid --out: use .png or .ppm"),
    ]
    bad = []
    for args, msg in cases:
        code, out, err = run(*args, cwd=TMP)
        if code != 2 or err.splitlines() != [msg]:
            bad.append(f"{args[-2:]}: code={code} err={err!r}")
    report("S4", not bad, "; ".join(bad))
except Exception as e:
    report("S4", False, repr(e))

# @S5
try:
    cwd = tempfile.mkdtemp(dir=TMP)
    code, out, err = run("map", "--version", "1.21.4", "--seed", "0", cwd=cwd)
    rows = lines(out) if code == 0 else []
    m = rows[0] if len(rows) == 1 else {}
    path = m.get("path", "")
    on_disk = os.path.join(cwd, path)
    shaped = re.fullmatch(r"out/\d{8}-\d{6}-map-0/map\.png", path) is not None
    exists = shaped and os.path.isfile(on_disk)
    ihdr = png_ihdr(on_disk) if exists else (0, 0, 0, 0)
    ok = (code == 0 and exists and ihdr == (512, 512, 8, 2)
          and m.get("scale") == 16 and m.get("x0") == -4096 and m.get("z0") == -4096 and m.get("y") == 64)
    report("S5", ok, f"{code} {out} {err} ihdr={ihdr}")
except Exception as e:
    report("S5", False, repr(e))

# @S6
try:
    point = [r for r in tsv("points.tsv")
             if r["version"] == "1.21.4" and r["seed"] == "0" and (r["x"], r["y"], r["z"]) == ("0", "64", "0")]
    b = point[0]["biome"]
    base = ["--version", "1.21.4", "--seed", "0"]
    rows, e0 = tui_frame(base, "")
    ok0 = rows is not None and rows[-1] == f"seed 0 · 1.21.4 · 1:16 · centre 0,0 · {b}"
    rows1, e1 = tui_frame(base, "+")
    f1 = status_fields(rows1)
    ok1 = len(f1) == 5 and f1[2] == "1:64" and f1[3] == "centre 0,0"
    rows2, e2 = tui_frame(base, "- - - -")
    f2 = status_fields(rows2)
    ok2 = len(f2) == 5 and f2[2] == "1:4"
    rows3, e3 = tui_frame(base, "Right")
    f3 = status_fields(rows3)
    ok3 = len(f3) == 5 and f3[2] == "1:16" and f3[3] == "centre 320,0"
    report("S6", ok0 and ok1 and ok2 and ok3,
           f"base={rows[-1] if rows else e0} | +={rows1[-1] if rows1 else e1} | "
           f"---={rows2[-1] if rows2 else e2} | Right={rows3[-1] if rows3 else e3}")
except Exception as e:
    report("S6", False, repr(e))

# @S7
try:
    spec = ["tests/specs/hut-biome-search.toml"]
    rows, e0 = tui_frame(spec, "s", wait=True)
    hits = []
    if rows:
        for r in rows[:-1]:
            m = re.search(r"(?:^|\s)seed (-?\d+)(?:\s|$)", r)
            if m:
                hits.append(m.group(1))
    ok1 = rows is not None and hits == ["0"] and rows[-1].startswith("done · 1 hit · 2 seeds")
    rows2, e2 = tui_frame(spec, "s Enter", wait=True)
    ok2 = rows2 is not None and rows2[-1].startswith("seed 0 · 1.21.4 · 1:16")
    report("S7", ok1 and ok2,
           f"search={rows[-1] if rows else e0} hits={hits} | open={rows2[-1] if rows2 else e2}")
except Exception as e:
    report("S7", False, repr(e))

sys.exit(1 if failed else 0)
