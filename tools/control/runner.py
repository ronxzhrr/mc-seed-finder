"""Run the same bounded search jobs from a profile or from the Tk panel."""
import argparse
from collections import defaultdict
from itertools import islice
import json
import math
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ledger
import model

ENGINE = model.ROOT/"target"/"release"/("mc-seed-finder.exe" if os.name == "nt" else "mc-seed-finder")
DETAIL = model.ROOT/"tools"/"stagec"/"interiors.py"

# Empirical (reference_extent, reference_ms, pass_rate) priors so the very
# first batch runs fast, selective checks before wide terrain scans like low_y.
PRIOR_COST = dict(
    hut=(1024, 0.2, 0.70),
    slime=(1024, 3.0, 0.30),
    geode=(1024, 4.0, 0.30),
    monument=(100000, 5.0, 0.02),
    biomes=(1024, 8.0, 0.30),
    disc=(1024, 12.0, 0.30),
    witch=(100000, 85.0, 0.01),
    trial=(100000, 115.0, 0.50),
    fortress=(12500, 115.0, 0.30),
    low=(300000, 450.0, 0.05),
)


def prior_cost(key, rule):
    if key == "trial" and int(rule.get("count", 2)) == 4 and int(rule.get("radius", 256)) <= 160:
        ref_dist, ref_ms, pass_rate = (100000, 35.0, 0.02)
    else:
        ref_dist, ref_ms, pass_rate = PRIOR_COST.get(key, (1024, 10.0, 0.5))
    if key in ("slime", "geode", "disc", "biomes"):
        dist = max(1, int(rule.get("radius", ref_dist)))
    elif key == "low":
        dist = max(1, min(int(rule.get("extent", ref_dist)), int(rule.get("radius", ref_dist))))
    else:
        dx = max(1, int(rule.get("extent", ref_dist)))
        dz = int(rule.get("extent_z", 0)) or dx
        dist = math.sqrt(dx * dz)
    scale = max(0.05, (dist / ref_dist) ** 2)
    return (ref_ms * scale) / max(0.001, 1.0 - pass_rate)


class Stopped(Exception):
    pass


def _kill_tree(proc):
    if os.name == "posix":
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    else:
        flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
        try:
            res = subprocess.run(
                ["taskkill", "/T", "/F", "/PID", str(proc.pid)],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                creationflags=flags,
                timeout=5,
                check=False,
            )
        except (OSError, subprocess.SubprocessError):
            res = None
        if res is None or (res.returncode not in (0, 128) and proc.poll() is None):
            try:
                proc.kill()
            except OSError:
                pass


class Job:
    def __init__(self, config, notify=lambda *a: None, stats=None):
        self.c = model.upgrade(config)
        self.notify = notify
        self.stats = dict(stats or {})
        self.stop = threading.Event()
        self.pause = threading.Event()
        self.deadline = math.inf
        self.reason = "exhausted"

    def poll(self):
        if self.stop.is_set():
            raise Stopped("stopped")
        if time.monotonic() >= self.deadline:
            raise Stopped("budget")

    def boundary(self):
        self.poll()
        if self.pause.is_set():
            self.notify("status", "已暫停")
            while self.pause.is_set():
                self.poll()
                self.stop.wait(0.15)
            self.notify("status", "搜尋中")

    def command(self, args, timeout, on_line=None):
        """Run one engine call. on_line gets each stderr line while it runs."""
        self.poll()
        until = time.monotonic()+timeout
        with tempfile.TemporaryFile() as output, tempfile.TemporaryFile() as errors:
            flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
            if os.name != "posix":
                flags |= getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0)
            proc = subprocess.Popen(args, stdout=output,
                                    stderr=subprocess.PIPE if on_line else errors,
                                    stdin=subprocess.DEVNULL,
                                    start_new_session=os.name == "posix",
                                    creationflags=flags)
            if on_line:
                def pump():
                    for line in proc.stderr:
                        errors.write(line)
                        try:
                            on_line(line.decode(errors="replace").strip())
                        except Exception:  # a bad log line must not stop draining the pipe
                            pass
                reader = threading.Thread(target=pump, daemon=True)
                reader.start()
            try:
                while proc.poll() is None:
                    self.poll()
                    if time.monotonic() >= until:
                        raise TimeoutError(f"工作超過 {timeout} 秒，請縮小批次或範圍")
                    if os.fstat(output.fileno()).st_size > 64*1024*1024:
                        raise ValueError("單批結果超過 64 MiB，請縮小範圍")
                    try:
                        proc.wait(0.08)
                    except subprocess.TimeoutExpired:
                        pass
            finally:
                if proc.poll() is None:
                    _kill_tree(proc)
                    try:
                        proc.wait(5)
                    except subprocess.TimeoutExpired:
                        try:
                            proc.kill()
                        except OSError:
                            pass
                        proc.wait(5)
                if on_line:
                    reader.join(5)
            if proc.returncode:
                # The engine's error is the last thing it wrote, after any live log lines.
                errors.seek(max(0, errors.seek(0, os.SEEK_END)-4096))
                raise ValueError(errors.read().decode(errors="replace").strip() or str(proc.returncode))
            if output.tell() > 64*1024*1024:
                raise ValueError("結果過大，請縮小批次")
            output.seek(0)
            return output.read()

    def validate(self):
        model.check(self.c)
        if not ENGINE.is_file():
            raise ValueError("請先建置 cargo build --release --locked")
        for k, rule in self.c["rules"].items():
            if rule["role"] != "off":
                try:
                    self.probe(k, [])
                except ValueError as exc:
                    raise ValueError(model.NAMES[k]+" · "+str(exc)) from exc
        if self.c["generate"] and not Path(self.c["jar"]).is_file():
            raise ValueError("請選擇原版伺服器 JAR")

    def screen(self, keys, rows, areas=None, timeout=None, on_line=None):
        """World seeds passing every key, without --matches: the engine stops at the
        first hit per condition and skips exact volumes. rows are seed or seed48 dicts."""
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            config = folder/"screen.toml"
            config.write_text(model.toml(self.c, keys, areas), encoding="utf8")
            with (folder/"batch.jsonl").open("w", encoding="utf8") as stream:
                for row in rows:
                    print(json.dumps(row), file=stream)
            args, limit = [ENGINE, "search", config], timeout or self.c["timeout"]
            if on_line:
                raw = self.command(args+["--live", "--progress", "2"], limit, on_line)
            else:
                raw = self.command(args, limit)
        seeds = []
        for line in raw.splitlines():
            if line.strip():
                row = json.loads(line)
                # Without biome checks a seed48 row prints once for all 65536 sisters.
                # shortcut: expands every sister into L3, slow when quad rules skip biomes; carry seed48 rows into L3 if that matters.
                if row.get("sisters") == "all":
                    seeds.extend((u << 48) | row["seed"] for u in range(65536))
                else:
                    seeds.append(row["seed"])
        return seeds

    def probe(self, key, seeds):
        if seeds and self.c["rules"][key]["role"] == "required":
            # Only seeds that pass the cheap early-exit check pay for --matches detail.
            passed = set(self.screen([key], [dict(seed=s) for s in seeds]))
            seeds = [s for s in seeds if s in passed]
            if not seeds:
                return {}
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            config = folder/"condition.toml"
            config.write_text(model.spec(self.c, key), encoding="utf8")
            with (folder/"batch.jsonl").open("w", encoding="utf8") as stream:
                for seed in seeds:
                    print(json.dumps(dict(seed=seed)), file=stream)
            raw = self.command([ENGINE, "search", config, "--matches"], self.c["timeout"])
        result = {}
        rule = self.c["rules"][key]
        for line in raw.splitlines():
            row = json.loads(line)
            hits = row["matches"]
            if key == "fortress":
                hits = [h for h in hits if h["chain"] >= rule["min_chain"]
                        and len(h["fortresses"]) >= rule["min_fortresses"]]
            if hits:
                result[row["seed"]] = hits
        return result

    def measure(self, only=None):
        self.deadline = time.monotonic()+self.c["budget"]
        self.validate()
        samples = [s for s, _ in islice(ledger.source(self.c, 0, self.poll), self.c["benchmark"])]
        if not samples:
            raise ValueError("沒有樣本")
        result = {}
        for key, rule in self.c["rules"].items():
            if rule["role"] == "off" or (only is not None and key != only):
                continue
            times, passed, observed, qualities = [], 0, [], []
            for seed in samples:
                self.boundary()
                self.notify("status", f"{model.NAMES[key]} · {len(times)+1}/{len(samples)}")
                # perf_counter: monotonic() ticks every ~15.6 ms on Windows.
                start = time.perf_counter()
                matches = self.probe(key, [seed]).get(seed)
                times.append(time.perf_counter()-start)
                if matches:
                    passed += 1
                    if key != "trial" or not rule["interior"]:
                        winner = self.choose(key,matches)
                        observed.append(winner["value"])
                        qualities.append(winner["q"])
            n = len(times)
            result[key] = dict(n=n, pass_rate=passed/n, mean_ms=1000*sum(times)/n,
                               observed=sum(observed)/passed if observed else None,
                               quality=sum(qualities)/passed if qualities else None,
                               p95_ms=1000*sorted(times)[math.ceil(.95*n)-1], rate=n/sum(times))
            self.notify("benchmark", (key, result[key]))
        if not result:
            raise ValueError("請先啟用要測試的項目")
        self.stats.update(result)
        return result

    def order(self):
        def cost(k):
            rule = self.c["rules"][k]
            priority = {"required":0, "preferred":1, "record":2}[rule["role"]]
            m = self.stats.get(k)
            unit = m["mean_ms"]/max(.001, 1-m["pass_rate"]) if m else prior_cost(k, rule)
            return priority, unit
        return sorted((k for k,r in self.c["rules"].items() if r["role"] != "off"), key=cost)

    def detail(self, key, seed, hit):
        c, r = self.c, self.c["rules"][key]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/"selected.jsonl"
            path.write_text(json.dumps(dict(seed=seed, ideal_score=0, matches=[hit]))+"\n",
                            encoding="utf8")
            args = [sys.executable, "-I", "-B", DETAIL, key, "--worlds", c["worlds"], "--matches", path,
                    "--timeout", str(c["detail_timeout"]), "--budget", str(c["detail_timeout"])]
            if key == "trial":
                for opt in ("include_chamber_8", "include_encounter_4"):
                    if r[opt]:
                        args.append("--"+opt.replace("_", "-"))
            if c["generate"]:
                args.extend(["--generate","--jar", str(Path(c["jar"]).resolve()),
                             "--java", c["java"], "--xmx", c["xmx"]])
            out = json.loads(self.command(args, c["detail_timeout"]+135))
        report = out["stagec" if key == "trial" else "monument_interior"]
        if not report["complete"]:
            raise ValueError(f"Seed {seed} {model.NAMES[key]} 區塊不完整，補齊世界後再續跑")
        totals = report["total"]
        hit = dict(hit, counts=totals)
        if key == "trial":
            hit["effective"] = totals["effective_trial_spawner"]
            hit["unverified"] = out["matches"][0].get("unverified", [])
        return hit

    def choose(self, k, hits):
        r = self.c["rules"][k]
        def merit(h):
            value = model.metric(k, r, h)
            reverse = model.radial(k, r) or r["ideal"] < r["zero"]
            return model.quality(k,r,h), -value if reverse else value
        winner = max(hits, key=merit)
        q, tie = merit(winner)
        return dict(q=q, tie=tie, value=model.metric(k,r,winner), hit=winner)

    def batch(self, seeds, order):
        return {row["seed"]:row for row in self.decisions(seeds, order) if row is not None}

    def decisions(self, seeds, order):
        """Yield one decision per input so slow later worlds cannot hide earlier hits."""
        c = self.c
        values = {seed:{} for seed in seeds}
        chosen = defaultdict(dict)
        pending = defaultdict(dict)
        for k in order:
            if not values:
                break
            self.boundary()
            rule = c["rules"][k]
            start = time.perf_counter()
            results = self.probe(k, list(values))
            # Cost is per input seed; update after each batch without changing
            # weights or the fixed scoring denominator.
            ms = 1000*(time.perf_counter()-start)/len(values)
            previous = self.stats.get(k)
            fraction = len(results)/len(values)
            if previous:
                ms = .7*previous["mean_ms"] + .3*ms
                fraction = .7*previous["pass_rate"] + .3*fraction
            self.stats[k] = dict(mean_ms=ms, pass_rate=fraction)
            for seed in list(values):
                hits = results.get(seed)
                if not hits:
                    values[seed][k] = None
                elif rule.get("interior"):
                    pending[seed][k] = hits
                    if k == "monument":
                        values[seed][k] = self.choose(k, hits)["q"]
                else:
                    chosen[seed][k] = self.choose(k, hits)
                    values[seed][k] = chosen[seed][k]["q"]
                upper = model.score(c, values[seed], upper=True)
                if upper is None or upper < c["minimum"]:
                    del values[seed]

        def preliminary(seed):
            trial = pending[seed].get("trial")
            radius = min(h["radius"] for h in trial) if trial else 0
            return -model.score(c, values[seed], upper=True), radius, seed
        ranked = sorted(values, key=preliminary)
        result = {}
        # Shortlist by potential, then stop in original input order. No later
        # world should fail a job that already has its first qualifying hit.
        if c["strategy"] == "fast":
            selected = set(islice((s for s in ranked if pending[s]), c["top"]))
            ranked = [s for s in ranked if not pending[s] or s in selected]
        eligible = set(ranked)
        for seed in seeds:
            self.boundary()
            if seed not in eligible:
                yield None
                continue
            if seed in result:
                yield result[seed]
                continue
            for k, hits in pending[seed].items():
                r = c["rules"][k]
                if k == "monument":
                    hits = [self.choose(k, hits)["hit"]]
                detailed = []
                for h in hits:
                    self.boundary()
                    final = self.detail(k, seed, h)
                    if k != "trial" or final["effective"] >= r["min_effective"]:
                        detailed.append(final)
                if detailed:
                    chosen[seed][k] = self.choose(k, detailed)
                    values[seed][k] = chosen[seed][k]["q"]
                else:
                    values[seed][k] = None
            score = model.score(c, values[seed])
            if score is None or score < c["minimum"] or not any(
                    c["rules"][k]["role"] != "record" and v is not None and
                    v >= c["rules"][k]["floor"] for k,v in values[seed].items()):
                result[seed] = None
                yield None
                continue
            primary = c["primary"]
            tie = chosen[seed].get(primary, {}).get("tie")
            if (c["rules"][primary]["role"] == "record" or
                    (tie is not None and values[seed][primary] < c["rules"][primary]["floor"])):
                tie = None
            result[seed] = dict(seed=seed, score=score, grade=model.grade(score,c["grades"]),
                                tie=tie,
                                metrics={k:v["value"] for k,v in chosen[seed].items()},
                                counts={k:v["hit"]["counts"] for k,v in chosen[seed].items()
                                        if "counts" in v["hit"]},
                                unverified={k:v["hit"]["unverified"] for k,v in chosen[seed].items()
                                            if v["hit"].get("unverified")})
            yield result[seed]
            if c["mode"] == "target" and score >= c["target"]:
                break

    def run(self, resume=None):
        c = self.c
        self.deadline = time.monotonic()+c["budget"]
        self.validate()
        log = ledger.Ledger(c, resume, self.poll)
        with log.open():
            state = log.state
            self.notify("folder", (str(log.folder), state["length"]))
            self.notify("progress", dict(state))
            inputs = ledger.source(c, state["offset"], self.poll)
            order = self.order()
            self.notify("order", order)
            try:
                if model.fast(c):
                    import pipeline
                    self.reason = pipeline.Pipeline(self, log).run()
                    log.save()
                    self.notify("progress", dict(state))
                while not model.fast(c):
                    self.boundary()
                    rows = list(islice(inputs, c["batch"]))
                    if not rows:
                        break
                    updated = self.order()
                    if updated != order:
                        order = updated
                        self.notify("order", order)
                    decisions = self.decisions([seed for seed, _ in rows], order)
                    base = state["checked"]
                    saved = time.monotonic()
                    for n, ((_, offset), result) in enumerate(zip(rows, decisions), 1):
                        if result is not None:
                            row = log.hit(result, base+n, offset)
                            self.notify("hit", row)
                            if c["mode"] == "target" and row["score"] >= c["target"]:
                                self.reason = "target"
                                break
                        else:
                            state.update(checked=base+n, offset=offset)
                        if time.monotonic()-saved >= 1:
                            log.save()
                            self.notify("progress", dict(state))
                            saved = time.monotonic()
                    log.save()
                    self.notify("progress", dict(state))
                    if self.reason == "target":
                        break
            except Stopped as exc:
                log.save()
                self.notify("progress", dict(state))
                self.reason = str(exc)
            finally:
                inputs.close()
        self.notify("done", self.reason)
        return log.folder


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("profile", type=Path)
    parser.add_argument("--resume", type=Path)
    parser.add_argument("--benchmark", action="store_true")
    flags = parser.parse_args()
    profile = json.loads(flags.profile.read_text(encoding="utf8"))
    job = Job(profile.get("profile", profile), lambda event, data: print(event, data, file=sys.stderr)
              if event in ("folder", "done", "order") else None)
    if flags.benchmark:
        print(json.dumps(job.measure(), indent=2))
    else:
        job.run(flags.resume)
