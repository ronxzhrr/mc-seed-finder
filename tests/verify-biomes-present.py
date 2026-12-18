#!/usr/bin/env python3
"""Pinned acceptance check for plans/2026-12-15-biomes-present.feature (@S1-@S4).

Expected values come from cubiomes c46948910d (tools/biome-oracle, presence mode) through
tests/fixtures/biomes-present/, never from this repo's code. Exit 0 only when every scenario passes.
"""
import atexit
import csv
import json
import os
import shutil
import subprocess
import sys
import tempfile

ROOT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip()
os.chdir(ROOT)
BIN = os.path.join(ROOT, "target/debug/mc-seed-finder")
FIX = os.path.join(ROOT, "tests/fixtures/biomes-present")
BASE = bool(os.environ.get("VERIFY_GATE_BASE"))
TMP = tempfile.mkdtemp(prefix="verify-biomes-present-")
atexit.register(shutil.rmtree, TMP, True)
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
        return list(csv.DictReader(f, delimiter="\t"))


def spec_text(version, cx, cz, radius, scale, y, biomes_line, extra=""):
    # area is ignored by biomes_present (D6) but must be a valid block box
    return (f'version = "{version}"\n\n'
            f"[area]\nmin = [{cx - radius}, {cz - radius}]\nmax = [{cx + radius}, {cz + radius}]\n\n"
            f"[[condition]]\ntype = \"biomes_present\"\ncenter = [{cx}, {cz}]\nradius = {radius}\n"
            f"scale = {scale}\ny = {y}\n{biomes_line}\n{extra}")


def write_spec(name, text):
    path = os.path.join(TMP, name)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return path


def list_toml(ids):
    return "biomes = [" + ", ".join(f'"{i}"' for i in ids) + "]"


# @S1
try:
    rows = tsv("cases.tsv")
    bad = []
    for n, r in enumerate(rows):
        ids = r["biomes"].split(",")
        cx, cz, radius = int(r["cx"]), int(r["cz"]), int(r["radius"])
        path = write_spec(f"case{n}.toml", spec_text(r["version"], cx, cz, radius, int(r["scale"]),
                                                    int(r["y"]), list_toml(ids)))
        code, out, err = run("locate", path, "--seed", r["seed"])
        if r["pass"] == "1":
            found = lines(out)
            ok = (code == 0 and len(found) == 1 and found[0].get("found") == len(ids)
                  and found[0].get("center") == [cx, cz] and found[0].get("radius") == radius)
        else:
            ok = code == 0 and out.strip() == ""
        if not ok:
            bad.append(f"row {n} ({r['version']} seed {r['seed']} pass {r['pass']}): exit {code} out {out.strip()[:120]} err {err.strip()[:120]}")
    passes = {v: {r["pass"] for r in rows if r["version"] == v} for v in {r["version"] for r in rows}}
    cover = len(rows) >= 8 and all(p == {"0", "1"} for p in passes.values())
    if not cover:
        bad.append(f"fixture coverage: {len(rows)} rows, pass values {passes}")
    report("S1", not bad, "; ".join(bad) if bad else f"{len(rows)} rows")
except Exception as e:
    report("S1", False, repr(e))

# @S2
try:
    present = tsv("present.tsv")
    present_ids = [r["biome"] for r in present]
    all_ids = [r["id"] for r in tsv("all.tsv") if r["version"] == "1.21.4"]
    if not set(present_ids) <= set(all_ids):
        raise ValueError("present.tsv holds an id missing from all.tsv")
    exclude = [i for i in all_ids if i not in present_ids]
    pos = write_spec("all.toml", spec_text("1.21.4", 0, 0, 512, 16, 64, 'biomes = "all"',
                                          "exclude = " + json.dumps(exclude) + "\n"))
    code, out, err = run("locate", pos, "--seed", "0")
    hits = lines(out)
    ok1 = code == 0 and len(hits) == 1 and hits[0].get("found") == len(present_ids)
    neg = write_spec("all-neg.toml", spec_text("1.21.4", 0, 0, 512, 16, 64, 'biomes = "all"',
                                              "exclude = " + json.dumps(exclude[1:]) + "\n"))
    code2, out2, err2 = run("locate", neg, "--seed", "0")
    ok2 = code2 == 0 and out2.strip() == ""
    report("S2", ok1 and ok2,
           f"all: exit {code} out {out.strip()[:120]} err {err.strip()[:120]} | minus one: exit {code2} out {out2.strip()[:120]}")
except Exception as e:
    report("S2", False, repr(e))

# @S3
try:
    code, out, err = run("search", "tests/specs/biomes-present-search.toml")
    seeds = sorted(int(s["seed"]) for s in lines(out))
    want = sorted(int(r["seed"]) for r in tsv("search.tsv"))
    report("S3", code == 0 and bool(want) and seeds == want,
           f"exit {code} got {seeds} want {want} err {err.strip()[:120]}")
except Exception as e:
    report("S3", False, repr(e))

# @S4
try:
    code, out, err = run("check", "tests/specs/biomes-present-bad-scale.toml")
    report("S4", code == 2 and "invalid scale: use 4, 16, 64 or 256" in err,
           f"exit {code} err {err.strip()[:200]}")
except Exception as e:
    report("S4", False, repr(e))

sys.exit(1 if failed else 0)
