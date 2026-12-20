"""L0 → L4 screening for quad-witch + quad-monument hunts, composed from engine CLI calls.

L0  48-bit quad pools, cached in <output>/pools/ (witch once, monuments in 1/64 chunks)
L1  pool join per monument chunk; families taken round-robin, one translation each
L2  each joined seed48 checked only inside its own two 2x2 region windows
L3  remaining required rules in one spec, no --matches, waves of WAVE seeds
L4  Job.decisions: exact matches, scores and interior checks on L3 survivors only
"""
import json
import math
import os
from pathlib import Path
import shutil
import sys
import tempfile
import time

import model
import runner

TOTAL_HI = 1 << 28
CHUNK_HI = 1 << 22
WAVE = 64
GPU_HELPER = ("monument-quads-metal" if sys.platform == "darwin" else
              "monument-quads-cuda.exe" if os.name == "nt" else "monument-quads-cuda")


def backend(engine):
    """hybrid when the GPU helper the engine looks for exists, else CPU SIMD."""
    found = os.environ.get("MC_GPU_BIN", "").strip()
    if (Path(found).is_file() if found else
            (Path(engine).parent/GPU_HELPER).is_file() or shutil.which(GPU_HELPER)):
        return "hybrid"
    return "auto"


def priority(family):
    """Tier-3 monument quads first, then the tighter pair of enclosing radii."""
    return -(family["b_meta"] == 3), family["a_score"]+family["b_score"], family["a"], family["b"]


def positions(families, start):
    """(round, family) in round-robin order: every family's first translation before any second."""
    r, i = start
    deepest = max((f["seeds"] for f in families), default=0)
    while r < deepest:
        while i < len(families):
            if families[i]["seeds"] > r:
                yield r, i
            i += 1
        r, i = r+1, 0


def write(path, text):
    part = path.with_name(path.name+".part")
    part.write_text(text, encoding="utf8")
    os.replace(part, path)


class Pipeline:
    def __init__(self, job, log):
        self.job, self.log, self.c = job, log, job.c
        self.run_dir = log.folder
        self.pools = Path(self.c["output"])/"pools"
        self.pools.mkdir(parents=True, exist_ok=True)
        self.witch, self.monument = self.c["rules"]["witch"], self.c["rules"]["monument"]
        self.radius = model.join_radius(self.c)
        self.state_path = self.run_dir/"pipeline.json"
        self.state = (json.loads(self.state_path.read_text(encoding="utf8"))
                      if self.state_path.is_file() else dict(chunk=0, pos=[0, 0], done=[]))
        self.l2_path = self.run_dir/"l2_survivors.jsonl"

    def stage(self, name, text, fraction=None):
        self.job.notify("stage", dict(stage=name, text=text, fraction=fraction))

    def save(self):
        write(self.state_path, json.dumps(self.state))

    def engine(self, args, timeout=math.inf):
        return self.job.command([runner.ENGINE, *args], timeout)

    def build(self, path, args):
        """Write a pool or join file once; a crash leaves only a .part file behind."""
        if path.is_file():
            return path
        part = path.with_name(path.name+".part")
        part.unlink(missing_ok=True)
        self.engine([*args, "--out", str(part)])
        os.replace(part, path)
        return path

    def l0(self, chunk):
        r = self.witch["radius"]
        self.stage("L0", f"L0 女巫四連池 r≤{r}（只建一次）")
        witch = self.build(self.pools/f"witch_r{r}.bin",
                           ["pool", "quad-huts", "--radius", str(r), "--hi", f"0..{TOTAL_HI}"])
        r = self.monument["radius"]
        lo = chunk*CHUNK_HI
        mode = backend(runner.ENGINE)
        self.stage("L0", f"L0 神殿四連池 區塊 {chunk+1}/{TOTAL_HI//CHUNK_HI}（{mode}）", chunk*CHUNK_HI/TOTAL_HI)
        (self.pools/f"monument_r{r}").mkdir(exist_ok=True)
        monument = self.build(self.pools/f"monument_r{r}"/f"chunk_{chunk:02d}.bin",
                              ["--backend", mode, "pool", "monument-quads", "--radius", str(r),
                               "--hi", f"{lo}..{lo+CHUNK_HI}"])
        if self.monument["tier"] == 3:
            data = monument.read_bytes()
            kept = b"".join(data[i:i+16] for i in range(0, len(data), 16)
                            if int.from_bytes(data[i+12:i+16], "little") >= 3)
            monument = self.run_dir/f"monument_tier3_{chunk:02d}.bin"
            monument.write_bytes(kept)
        return witch, monument

    def l1(self, chunk):
        witch, monument = self.l0(chunk)
        self.stage("L1", f"L1 合併 ±{self.radius*512:,} 格內的雙四連家族")
        joined = self.build(self.run_dir/f"l1_chunk_{chunk:02d}_r{self.radius}.jsonl",
                            ["pool", "join", "--a", str(witch), "--ra", str(self.radius),
                             "--b", str(monument), "--rb", str(self.radius)])
        lines = joined.read_text(encoding="utf8").splitlines()
        return sorted((json.loads(line) for line in lines if line.strip()), key=priority)

    def translation(self, family, r):
        """The r-th seed48 of one family, from pool seeds."""
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/"family.jsonl"
            path.write_text(json.dumps(family)+"\n", encoding="utf8")
            raw = self.engine(["pool", "seeds", "--in", str(path), "--limit", str(r+1)], self.c["timeout"])
        return json.loads(raw.splitlines()[-1])

    def l2(self, families):
        """Check the next batch of seed48 rows; False once the chunk has no positions left."""
        picked, after = [], None
        for pos in positions(families, self.state["pos"]):
            if len(picked) == self.c["batch"]:
                after = pos
                break
            picked.append(pos)
        if not picked:
            return False
        groups = {}
        for r, i in picked:
            row = self.translation(families[i], r)
            groups.setdefault((tuple(row["a_window"]), tuple(row["b_window"])), []).append(row["seed48"])
        start = time.monotonic()
        for n, ((a, b), seeds) in enumerate(groups.items(), 1):
            name = f"{a[0]},{a[1]}|{b[0]},{b[1]}"
            if name in self.state["done"]:
                continue
            self.job.boundary()
            hits = self.job.screen(["witch", "monument"], [dict(seed48=s) for s in seeds],
                                   areas=dict(witch=model.window(a), monument=model.window(b)),
                                   timeout=self.c["timeout"]*len(seeds))
            if hits:
                with self.l2_path.open("a", encoding="utf8") as stream:
                    stream.writelines(json.dumps(dict(seed=s))+"\n" for s in hits)
                    stream.flush()
                    os.fsync(stream.fileno())
            self.state["done"].append(name)
            self.save()
            rate = n*65536*len(seeds)/max(.001, time.monotonic()-start)
            self.stage("L2", f"L2 單視窗展開 {n}/{len(groups)} 組 · {rate:,.0f} seeds/s", n/len(groups))
        self.state.update(pos=list(after) if after else [max(f["seeds"] for f in families), 0], done=[])
        self.save()
        return after is not None

    def survivors(self):
        if not self.l2_path.is_file():
            return []
        seen, order = set(), []
        for line in self.l2_path.read_text(encoding="utf8").splitlines():
            if line.endswith("}"):
                seed = json.loads(line)["seed"]
                if seed not in seen:
                    seen.add(seed)
                    order.append(seed)
        return order

    def l3(self):
        """Screen pending L2 survivors, then score L3 survivors. True when the target is met."""
        job, log, state = self.job, self.log, self.log.state
        keys = [k for k in job.order() if self.c["rules"][k]["role"] == "required"
                and k not in ("witch", "monument")]
        pending = self.survivors()[state["checked"]:]
        for start in range(0, len(pending), WAVE):
            job.boundary()
            wave = pending[start:start+WAVE]
            base = state["checked"]
            def live(line, size=len(wave)):
                try:
                    event = json.loads(line)
                except ValueError:
                    return
                if event.get("event") == "progress":
                    self.stage("L3", f"L3 短路精篩 {event.get('checked', 0)}/{size} · "
                               f"命中 {event.get('hits', 0)}", event.get("checked", 0)/size)
            passed = set(job.screen(keys, [dict(seed=s) for s in wave], timeout=self.c["timeout"]*len(wave),
                                    on_line=live)) if keys else set(wave)
            self.stage("L4", f"L4 精算 {len(passed)} 顆神種候選")
            decisions = job.decisions([s for s in wave if s in passed], job.order())
            for n, seed in enumerate(wave, 1):
                result = next(decisions, None) if seed in passed else None
                if result is not None:
                    row = log.hit(result, base+n, 0)
                    job.notify("hit", row)
                    if self.c["mode"] == "target" and row["score"] >= self.c["target"]:
                        return True
            state.update(checked=base+len(wave))
            log.save()
            job.notify("progress", dict(state))
        return False

    def run(self):
        while self.state["chunk"] < TOTAL_HI//CHUNK_HI:
            self.job.boundary()
            families = self.l1(self.state["chunk"])
            while True:
                more = self.l2(families)
                if self.l3():
                    return "target"
                if not more:
                    break
            self.state.update(chunk=self.state["chunk"]+1, pos=[0, 0], done=[])
            self.save()
        return "target" if self.l3() else "exhausted"
