#!/usr/bin/env python3
"""Pinned acceptance check for plans/2026-12-15-structure-seed-search.feature (@S1-@S6).

Expected values come from main c86c5db (range-mode search and locate) through
tests/fixtures/sisters/ (tools/sisters_fixture.py), never from the new code.
Exit 0 only when every scenario passes.
"""
import atexit
import json
import os
import shutil
import subprocess
import sys
import tempfile

ROOT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip()
os.chdir(ROOT)
BIN = os.path.join(ROOT, "target/release/mc-seed-finder")
FIX = os.path.join(ROOT, "tests/fixtures/sisters")
BASE = bool(os.environ.get("VERIFY_GATE_BASE"))
TMP = tempfile.mkdtemp(prefix="verify-structure-seed-")
atexit.register(shutil.rmtree, TMP, True)
MASK48 = (1 << 48) - 1
HUTS = [0, 2, 5, 7, 8, 13]
failed = False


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


def tsv(name):
    with open(os.path.join(FIX, name), encoding="utf-8") as f:
        return [l.rstrip("\n").split("\t") for l in f.readlines()[1:]]


def spec(name, text):
    path = os.path.join(TMP, name)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return path


def locate_fixture():
    want = {}
    for seed, line in tsv("locate.tsv"):
        want.setdefault(int(seed), []).append(json.loads(line))
    return want


ALL = [{"seed": s, "sisters": "all"} for s in HUTS]

# @S1
try:
    code, out, err = run("search", "tests/specs/hut-structure.toml")
    got = sorted(lines(out), key=lambda d: d["seed"]) if code == 0 else None
    report("S1", got == ALL, f"{code} {out} {err}")
except Exception as e:
    report("S1", False, repr(e))

# @S2
try:
    code, out, err = run("search", "tests/specs/hut-biome-structure.toml")
    rows = lines(out) if code == 0 else []
    seeds = [d.get("seed") for d in rows]
    ok = code == 0 and all(set(d) == {"seed"} for d in rows) and len(seeds) == len(set(seeds))
    ok = ok and all(isinstance(n, int) and n & MASK48 in (0, 1) for n in seeds)
    by_upper = {}
    for n in seeds:
        by_upper.setdefault((n >> 48) & 0xFFFF, []).append(n)
    bad = []
    for u, listed in tsv("biome.tsv"):
        want = sorted(int(s) for s in listed.split(",") if s)
        if sorted(by_upper.get(int(u), [])) != want:
            bad.append(f"u={u} got={sorted(by_upper.get(int(u), []))} want={want}")
    report("S2", ok and bool(seeds) and not bad, f"code={code} n={len(seeds)} bad={bad[:3]} err={err.strip()[:200]}")
except Exception as e:
    report("S2", False, repr(e))

# @S3 and @S4
for tag, path, extra in [("S3", "tests/specs/hut-search.toml", {}),
                         ("S4", "tests/specs/hut-structure.toml", {"sisters": "all"})]:
    try:
        want = locate_fixture()
        code, out, err = run("search", path, "--matches")
        rows = sorted(lines(out), key=lambda d: d["seed"]) if code == 0 else []
        ok = code == 0 and [d["seed"] for d in rows] == HUTS
        ok = ok and all(d == {"seed": d["seed"], **extra, "matches": want[d["seed"]]} for d in rows)
        report(tag, ok, f"{code} {out[:300]} {err}")
    except Exception as e:
        report(tag, False, repr(e))

# @S5
try:
    head = 'version = "1.21.4"\n\n[seeds]\n'
    tail = '\n[area]\nmin = [0, 0]\nmax = [95, 511]\n\n[[condition]]\ntype = "structure"\nstructure = "swamp_hut"\n'
    cases = [
        ("both.toml", "range = [0, 16]\nstructure_range = [0, 16]\n",
         "seeds: use range or structure_range, not both"),
        ("neither.toml", "threads = 0\n", "seeds needs range or structure_range"),
        ("big.toml", "structure_range = [0, 281474976710657]\n",
         "seeds.structure_range must lie in 0..=281474976710656 with start below end"),
    ]
    bad = []
    for name, seeds, message in cases:
        code, out, err = run("check", spec(name, head + seeds + tail))
        if code != 2 or message not in err:
            bad.append(f"{name}: {code} {err.strip()}")
    report("S5", not bad, "; ".join(bad))
except Exception as e:
    report("S5", False, repr(e))

# @S6
try:
    point = os.path.join(TMP, "ckpt.json")
    args = ("search", "tests/specs/hut-structure.toml", "--checkpoint", point)
    code, out, err = run(*args)
    first = code == 0 and sorted(lines(out), key=lambda d: d["seed"]) == ALL
    first = first and json.load(open(point, encoding="utf-8")).get("next") == 16
    code2, out2, err2 = run(*args)
    again = code2 == 0 and out2.strip() == ""
    with open(point, "w", encoding="utf-8") as f:
        json.dump({"mode": "structure_range", "range": [0, 16], "next": 8}, f)
    code3, out3, err3 = run(*args)
    resumed = code3 == 0 and sorted(lines(out3), key=lambda d: d["seed"]) == ALL[4:]
    with open(point, "w", encoding="utf-8") as f:
        json.dump({"mode": "structure_range", "range": [0, 15], "next": 8}, f)
    code4, out4, err4 = run(*args)
    mismatch = code4 == 2 and "checkpoint does not match the spec's seeds" in err4
    report("S6", first and again and resumed and mismatch,
           f"first={first} {code} {err.strip()} | again={again} {out2[:100]} | "
           f"resumed={resumed} {out3[:200]} {err3.strip()} | mismatch={mismatch} {code4} {err4.strip()}")
except Exception as e:
    report("S6", False, repr(e))

sys.exit(1 if failed else 0)
