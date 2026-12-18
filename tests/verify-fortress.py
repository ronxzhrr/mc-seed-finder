#!/usr/bin/env python3
"""Pinned acceptance check for plans/2026-12-15-fortress-crossroads.feature (@S1-@S6).

Expected values come from cubiomes c46948910d (tools/fortress-oracle, tests/fixtures/fortress),
the feature text and the design decisions, never from this repo's code. Exit 0 only when
every scenario passes. Temporary specs for each case are written to a scratch folder.
"""
import atexit
import csv
import json
import os
import shutil
import subprocess
import sys
import tempfile
from collections import defaultdict
from functools import cache

ROOT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip()
os.chdir(ROOT)
BIN = os.path.join(ROOT, "target/debug/mc-seed-finder")
FIX = os.path.join(ROOT, "tests/fixtures/fortress")
BASE = bool(os.environ.get("VERIFY_GATE_BASE"))
TMP = tempfile.mkdtemp(prefix="verify-fortress-")
atexit.register(shutil.rmtree, TMP, True)
failed = False

VERSIONS = ["1.20", "1.21.4", "26.4"]
SEEDS = ["0", "123456789", "-4172144997902289642"]
AREA_MIN, AREA_MAX = -1296, 1295  # regions -3..=2 of 27 chunks (432 blocks)
UNVERIFIED = ["height", "voronoi"]


def report(tag, ok, detail=""):
    global failed
    print(("PASS " if ok else "FAIL ") + tag + ("" if ok else ": " + detail[:500]))
    if not ok:
        failed = True
        if BASE:
            sys.exit(1)


def run(*args):
    p = subprocess.run([BIN, *args], capture_output=True, text=True, encoding="utf-8")
    return p.returncode, p.stdout, p.stderr


def lines(out):
    return [json.loads(l) for l in out.splitlines() if l.strip()]


@cache
def tsv(name):
    with open(os.path.join(FIX, name), encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def spec(version, min_crossroads, extra="", seed=0):
    text = (f'version = "{version}"\n\n[seeds]\nrange = [{seed}, {seed+1}]\n\n'
            f"[area]\nmin = [{AREA_MIN}, {AREA_MIN}]\nmax = [{AREA_MAX}, {AREA_MAX}]\n\n"
            f'[[condition]]\ntype = "fortress_crossroads"\nmin_crossroads = {min_crossroads}\n{extra}')
    fd, path = tempfile.mkstemp(dir=TMP, suffix=".toml")
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(text)
    return path


def locate(version, seed, min_crossroads, extra=""):
    code, out, err = run("locate", spec(version, min_crossroads, extra), "--seed", seed)
    return code, (lines(out) if code == 0 else []), err


def adjacent(a, b):
    # inclusive block boxes [x0, y0, z0, x1, y1, z1]: touching faces or overlapping, in 3D
    return all(a[i] <= b[i + 3] + 1 and b[i] <= a[i + 3] + 1 for i in range(3))


def components(items, linked):
    parent = list(range(len(items)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for i in range(len(items)):
        for j in range(i + 1, len(items)):
            if linked(items[i], items[j]):
                parent[find(i)] = find(j)
    out = defaultdict(list)
    for i, item in enumerate(items):
        out[find(i)].append(item)
    return list(out.values())


@cache
def groups(version, seed, shifted=True):
    """Joined groups from the cubiomes pieces: (frozenset of [x, z] starts, crossroads, chain)."""
    origin = {(r["rx"], r["rz"]): (int(r["x"]), int(r["z"]))
              for r in tsv("fortress.tsv") if r["version"] == version and r["seed"] == seed
              and r["kind"] == "fortress"}
    pieces = defaultdict(list)
    shifts = {(r["rx"], r["rz"]): int(r["shift"]) for r in tsv("heights.tsv")
              if r["version"] == version and r["seed"] == seed}
    for r in tsv("pieces.tsv") + tsv("pieces-negative.tsv"):
        if r["version"] == version and r["seed"] == seed:
            box = [int(r[k]) for k in ("x0", "y0", "z0", "x1", "y1", "z1")]
            if shifted:
                dy = shifts[(r["rx"], r["rz"])]
                box[1] += dy
                box[4] += dy
            pieces[origin[(r["rx"], r["rz"])]].append((r["type"] in ("0", "2"), box))
    starts = sorted(pieces)
    bounds = {m: [fn(p[1][i] for p in pieces[m]) for i, fn in enumerate([min]*3 + [max]*3)]
              for m in starts}
    def touches(a, b):
        return adjacent(bounds[a], bounds[b]) and any(
            adjacent(p[1], q[1]) for p in pieces[a] for q in pieces[b])

    joined = components(starts, touches)
    out = []
    for members in joined:
        cross = [box for m in members for is_cross, box in pieces[m] if is_cross]
        chain = max((len(c) for c in components(cross, adjacent)), default=0)
        out.append((frozenset(members), len(cross), chain))
    return out


def got_groups(rows):
    return sorted((frozenset(tuple(f) for f in o["fortresses"]), o["crossroads"], o["chain"]) for o in rows)


def key(gs):
    return sorted(gs, key=lambda g: (sorted(g[0]), g[1], g[2]))


def check_marks(rows, want):
    def first(members):
        return tuple(min(members, key=lambda p: (p[0] // 432, p[1] // 432)))

    def distance(group):
        x, z = first(group[0])
        return x*x + z*z, x, z

    if not want:
        return not rows
    best = first(min(want, key=lambda g: (-g[1], distance(g)))[0])
    nearest = first(min(want, key=distance)[0])
    for row in rows:
        point = (row["x"], row["z"])
        if point != first(row["fortresses"]) or list(point) != row["fortresses"][0]:
            return False
        if row.get("best", False) is not (point == best):
            return False
        if row.get("nearest", False) is not (point == nearest):
            return False
    return True


# @S1
try:
    bad = []
    n = 0
    for version in VERSIONS:
        for seed in SEEDS:
            want = sorted((int(r["x"]), int(r["z"])) for r in tsv("fortress.tsv")
                          if r["version"] == version and r["seed"] == seed and r["kind"] == "fortress")
            code, rows, err = locate(version, seed, 0)
            got = sorted(tuple(f) for o in rows for f in o.get("fortresses", []))
            n += len(want)
            if code != 0 or got != want or any(o.get("unverified") != ["height"]
                                              or o["crossroads_total"] != o["crossroads"] for o in rows):
                bad.append(f"{version} {seed}: code={code} err={err.strip()} got={got[:3]} want={want[:3]}")
    report("S1", n == 162 and not bad, f"fortresses={n} " + "; ".join(bad[:3]))
except Exception as e:
    report("S1", False, repr(e))

# Bastion rolls where the old fixed offsets disagreed with cubiomes.
try:
    cases = defaultdict(dict)
    for r in tsv("variants.tsv"):
        if r["old"] != r["fortress"]:
            cases[r["seed"]][(int(r["x"]), int(r["z"]))] = r["fortress"] == "1"
    bad = []
    for seed, expected in cases.items():
        code, rows, err = locate("1.21.4", seed, 0)
        got = {tuple(p) for o in rows for p in o["fortresses"]}
        if code or any((p in got) != viable for p, viable in expected.items()):
            bad.append(seed)
    report("bastion variants", sum(map(len, cases.values())) == 52 and not bad, repr(bad))
except Exception as e:
    report("bastion variants", False, repr(e))

# @S2
try:
    bad = []
    raw = defaultdict(int)
    sizes = defaultdict(int)
    tens = []
    for seed in SEEDS:
        for g in groups("1.21.4", seed, shifted=False):
            raw[g[1]] += 1
        want = groups("1.21.4", seed)
        for g in want:
            sizes[g[1]] += 1
        code, rows, err = locate("1.21.4", seed, 0)
        if code != 0 or key(got_groups(rows)) != key(want) or not check_marks(rows, want):
            bad.append(f"{seed}: code={code} err={err.strip()}")
        code, rows, err = locate("1.21.4", seed, 6)
        tens += [g for g in got_groups(rows)] if code == 0 else [("error", err.strip())]
        passing = [g for g in want if g[1] >= 6]
        if code or key(got_groups(rows)) != key(passing) or not check_marks(rows, passing):
            bad.append(f"{seed} min_crossroads=6: code={code} err={err.strip()}")
    ok = (dict(raw) == {5: 50, 10: 2} and dict(sizes) == {5: 52, 10: 1}
          and len(tens) == 1 and not bad)
    report("S2", ok, f"sizes={dict(sizes)} tens={len(tens)} " + "; ".join(bad[:3]))
except Exception as e:
    report("S2", False, repr(e))

# @S3
try:
    code, out, err = run("search", "tests/specs/fortress-only.toml")
    got = sorted(int(o["seed"]) for o in lines(out)) if code == 0 else None
    want = sorted(int(r["seed"]) for r in tsv("search.tsv"))
    report("S3", got == want, f"code={code} err={err.strip()} got={got} want={want}")
except Exception as e:
    report("S3", False, repr(e))

# @S4
try:
    clear = {(r["version"], r["seed"], int(r["x"]), int(r["z"])): r for r in tsv("clear.tsv")}
    bad = []
    n = 0
    start_passes = 0
    for version in VERSIONS:
        for seed in SEEDS:
            scored = []
            totals = {}
            for members, total, chain in groups(version, seed):
                records = [clear[(version, seed, x, z)] for x, z in members]
                score = sum(int(r["crossroads"]) for r in records)
                start_passes += sum(int(r["start"]) for r in records)
                if (total != sum(int(r["crossroads_total"]) for r in records)
                        or any((r["pass"] == "1") != (int(r["crossroads"]) >= 1) for r in records)):
                    bad.append("inconsistent clear fixture")
                totals[members] = total
                scored.append((members, score, chain))
            for minimum in (0, 1, 4, 5):
                want = [g for g in scored if g[1] >= minimum]
                code, rows, err = locate(version, seed, minimum, 'biome = "soul_sand_valley"\nbiome_clear_radius = 64\n')
                if minimum == 1:
                    n += len(want)
                if (code or key(got_groups(rows)) != key(want) or not check_marks(rows, want)
                        or any(o.get("unverified") != UNVERIFIED or o["crossroads_total"] !=
                               totals[frozenset(map(tuple, o["fortresses"]))] for o in rows)):
                    bad.append(f"{version} {seed}: minimum={minimum} code={code} got={len(rows)} want={len(want)}")
    report("S4", n == 21 and start_passes == 18 and not bad, f"clear_pass={n} " + "; ".join(bad[:3]))
except Exception as e:
    report("S4", False, repr(e))

# Filtered score, including ties by seed.
try:
    expected = {int(r["seed"]): int(r["crossroads"]) for r in tsv("ranked.tsv")}
    top = [{"seed": s, "score": expected[s]} for s in sorted(expected, key=lambda s: (-expected[s], s))[:5]]
    code, out, err = run("search", "tests/specs/fortress-ranked.toml", "--top", "5", "--matches")
    rows = lines(out)
    ok = (code == 0 and rows[-1] == {"top": top, "complete": True}
          and sorted(r["seed"] for r in rows[:-1]) == sorted(expected)
          and all(len(r["matches"]) == 1 and r["matches"][0]["crossroads"] == expected[r["seed"]]
                  and r["matches"][0]["best"] and r["matches"][0]["nearest"] for r in rows[:-1]))
    report("fortress top", ok, f"code={code} err={err.strip()} got={rows[-1:]}")
except Exception as e:
    report("fortress top", False, repr(e))

# The maximum across multiple passing groups can be far from the nearest.
try:
    seed = 123456789
    score = max(g[1] for g in groups("1.21.4", str(seed)))
    code, out, err = run("search", spec("1.21.4", 1, seed=seed), "--top", "1")
    want = {"top": [{"seed": seed, "score": score}], "complete": True}
    report("joined top", code == 0 and score == 10 and lines(out)[-1] == want, out + err)
except Exception as e:
    report("joined top", False, repr(e))

# @S5
try:
    groups = defaultdict(list)
    for r in tsv("nether.tsv"):
        groups[(r["version"], r["seed"])].append(r)
    bad = []
    total = 0
    for (version, seed), rows in groups.items():
        args = ["biome", "--version", version, "--seed", seed, "--dimension", "nether"]
        for r in rows:
            args += ["--at", f"{int(r['qx']) * 4},0,{int(r['qz']) * 4}"]
        code, out, err = run(*args)
        got = [d["biome"] for d in lines(out)] if code == 0 else []
        want = [r["biome"] for r in rows]
        total += len(want)
        if got != want:
            bad.append(f"{version} {seed}: code={code} err={err.strip()} "
                       f"diff={[(w, g) for w, g in zip(want, got) if w != g][:3]} n={len(got)}/{len(want)}")
    report("S5", total == 1800 and not bad, f"rows={total} " + "; ".join(bad[:3]))
except Exception as e:
    report("S5", False, repr(e))

# @S6
try:
    c1, _, e1 = run("check", spec("1.21.4", 11))
    c2, _, e2 = run("check", spec("1.21.4", 0, "biome_clear_radius = 64\n"))
    ok = (c1 == 2 and "min_crossroads must be 0..=10" in e1 and c2 == 2 and "biome_clear_radius needs biome" in e2)
    report("S6", ok, f"{c1} {e1.strip()} | {c2} {e2.strip()}")
except Exception as e:
    report("S6", False, repr(e))

sys.exit(1 if failed else 0)
