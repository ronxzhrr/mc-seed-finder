#!/usr/bin/env python3
"""Pinned acceptance check for plans/2026-12-15-biome-noise.feature (@S1-@S10).

Expected values come from cubiomes c46948910d (tools/biome-oracle, tests/fixtures/biome),
never from this repo's code. Exit 0 only when every scenario passes.
"""
import csv
import json
import os
import subprocess
import sys
import tempfile
from collections import defaultdict

ROOT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip()
os.chdir(ROOT)
BIN = os.path.join(ROOT, "target/debug/mc-seed-finder")
FIX = os.path.join(ROOT, "tests/fixtures/biome")
BASE = bool(os.environ.get("VERIFY_GATE_BASE"))
failed = False


def report(tag, ok, detail=""):
    global failed
    print(("PASS " if ok else "FAIL ") + tag + ("" if ok else ": " + detail[:500]))
    if not ok:
        failed = True
        if BASE:
            sys.exit(1)


def run(*args):
    p = subprocess.run([BIN, *args], capture_output=True, text=True)
    return p.returncode, p.stdout, p.stderr


def lines(out):
    return [json.loads(l) for l in out.splitlines() if l.strip()]


def biome(version, seed, at):
    code, out, err = run("biome", "--version", version, "--seed", str(seed), "--at", at)
    rows = lines(out) if code == 0 else []
    return rows[0]["biome"] if len(rows) == 1 else f"code={code} out={out} err={err}"


def spec(text):
    f = tempfile.NamedTemporaryFile("w", suffix=".toml", delete=False)
    f.write(text)
    f.close()
    return f.name


def xz(rows):
    return sorted((r["x"], r["z"]) for r in rows)


if subprocess.run(["cargo", "build", "-q", "-p", "mc-seed-finder"], capture_output=True).returncode != 0:
    report("build", False, "cargo build -p mc-seed-finder failed")
    sys.exit(1)

FIVE = sorted([(-2400, -2752), (-2320, -2544), (-1952, -2896), (-1824, 304), (-1680, 784)])

# @S1
try:
    code, out, err = run("biome", "--version", "1.21.1", "--seed", "123456789", "--at", "860220,16,708904")
    ok1 = code == 0 and out.splitlines() == ['{"x":860220,"y":16,"z":708904,"biome":"plains"}']
    code2, out2, err2 = run("biome", "--version", "1.20", "--seed", "-4172144997902289642",
                            "--at", "-63620,12,-748880", "--at", "860220,16,708904")
    rows = lines(out2) if code2 == 0 else []
    ok2 = len(rows) == 2 and rows[0]["biome"] == "swamp" and rows[1]["x"] == 860220
    report("S1", ok1 and ok2, f"{code} {out} {err} | {code2} {out2} {err2}")
except Exception as e:
    report("S1", False, repr(e))

# @S2
try:
    got = [biome(v, 0, at) for v, at in [
        ("1.21.1", "-79556,64,-25240"), ("1.21.4", "-79556,64,-25240"),
        ("26.1", "-80000,64,7764"), ("26.2", "-80000,64,7764"),
        ("26.3", "-79408,64,-75116"), ("26.4", "-79408,64,-75116")]]
    want = ["dark_forest", "pale_garden", "desert", "sulfur_caves", "beach", "savanna"]
    report("S2", got == want, str(got))
except Exception as e:
    report("S2", False, repr(e))

# @S3
try:
    c1, _, e1 = run("biome", "--version", "1.19.2", "--seed", "0", "--at", "0,0,0")
    c2, _, e2 = run("biome", "--version", "1.21.4", "--seed", "0", "--at", "1,2")
    c3, _, e3 = run("biome", "--version", "1.21.4", "--seed", "x", "--at", "0,0,0")
    ok = (c1 == 2 and 'unsupported version "1.19.2"' in e1 and c2 == 2 and "invalid --at" in e2
          and c3 == 2 and "invalid seed" in e3)
    report("S3", ok, f"{c1} {e1} | {c2} {e2} | {c3} {e3}")
except Exception as e:
    report("S3", False, repr(e))

# @S4
try:
    groups = defaultdict(list)
    with open(os.path.join(FIX, "points.tsv")) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            groups[(r["version"], r["seed"])].append(r)
    bad = []
    total = 0
    for (version, seed), rows in groups.items():
        args = ["biome", "--version", version, "--seed", seed]
        for r in rows:
            args += ["--at", f"{int(r['qx'])*4},{int(r['qy'])*4},{int(r['qz'])*4}"]
        code, out, err = run(*args)
        got = [d["biome"] for d in lines(out)] if code == 0 else []
        want = [r["biome"] for r in rows]
        total += len(want)
        if got != want:
            bad.append(f"{version} {seed}: code={code} err={err.strip()} "
                       f"diff={[(w, g) for w, g in zip(want, got) if w != g][:3]} n={len(got)}/{len(want)}")
    report("S4", total == 1920 and not bad, f"rows={total} " + "; ".join(bad[:3]))
except Exception as e:
    report("S4", False, repr(e))

HUT = """version = "{v}"
{extra}
[area]
min = [-4096, -4096]
max = [4095, 4095]

[[condition]]
type = "structure"
structure = "swamp_hut"
"""

# @S5
try:
    code, out, err = run("locate", "tests/specs/hut-biome.toml", "--seed", "0")
    rows = lines(out) if code == 0 else []
    ok = xz(rows) == FIVE and len(rows) == 5 and all(r["unverified"] == ["surface"] for r in rows)
    report("S5", ok, f"{code} {out} {err}")
except Exception as e:
    report("S5", False, repr(e))

# @S6
try:
    want = defaultdict(set)
    pairs = set()
    with open(os.path.join(FIX, "huts.tsv")) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            pairs.add((r["version"], r["seed"]))
            if r["viable"] == "1":
                want[(r["version"], r["seed"])].add((int(r["chunk_x"]) * 16, int(r["chunk_z"]) * 16))
    bad = []
    for version, seed in sorted(pairs):
        path = spec(HUT.format(v=version, extra=""))
        code, out, err = run("locate", path, "--seed", seed)
        os.unlink(path)
        got = set(xz(lines(out))) if code == 0 else None
        if got != want[(version, seed)]:
            bad.append(f"{version} {seed}: code={code} err={err.strip()} got={got} want={want[(version, seed)]}")
    report("S6", len(pairs) == 48 and not bad, f"pairs={len(pairs)} " + "; ".join(bad[:3]))
except Exception as e:
    report("S6", False, repr(e))

# @S7
try:
    code, out, err = run("locate", "tests/specs/hut-biome-off.toml", "--seed", "0")
    rows = lines(out) if code == 0 else []
    ok = len(rows) == 256 and len(set(xz(rows))) == 256 and all(r["unverified"] == ["biome"] for r in rows)
    report("S7", ok, f"{code} n={len(rows)} {err}")
except Exception as e:
    report("S7", False, repr(e))

# @S8
try:
    code, out, err = run("locate", "tests/specs/trio-biome.toml", "--seed", "0")
    rows = lines(out) if code == 0 else []
    ok1 = (len(rows) == 1 and rows[0]["window"] == [-5, -6] and rows[0]["radius"] == 255.0
           and sorted(map(tuple, rows[0]["members"])) == sorted([(-2400, -2752), (-2320, -2544), (-1952, -2896)]))
    code2, out2, err2 = run("locate", "tests/specs/quad-biome.toml", "--seed", "0")
    report("S8", ok1 and code2 == 0 and out2 == "", f"{code} {out} {err} | {code2} {out2} {err2}")
except Exception as e:
    report("S8", False, repr(e))

# @S9
try:
    code, out, err = run("search", "tests/specs/hut-biome-search.toml")
    code2, out2, err2 = run("search", "tests/specs/hut-biome-search-off.toml")
    seeds2 = sorted(d["seed"] for d in lines(out2)) if code2 == 0 else None
    report("S9", code == 0 and out.splitlines() == ['{"seed":0}'] and seeds2 == [0, 1],
           f"{code} {out} {err} | {code2} {out2} {err2}")
except Exception as e:
    report("S9", False, repr(e))

# @S10
try:
    code, out, err = run("locate", "tests/specs/hut-biome-26.toml", "--seed", "0")
    rows = lines(out) if code == 0 else []
    ok1 = xz(rows) == FIVE and all(r["unverified"] == ["surface"] for r in rows)
    code2, out2, err2 = run("search", "tests/specs/hut-biome-search-26.toml")
    report("S10", ok1 and code2 == 0 and err2 == "" and out2.splitlines() == ['{"seed":0}'],
           f"{code} {out} {err} | {code2} {out2} {err2}")
except Exception as e:
    report("S10", False, repr(e))

sys.exit(1 if failed else 0)
