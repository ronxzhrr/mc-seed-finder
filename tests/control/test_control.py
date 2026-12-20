from contextlib import closing
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import MagicMock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/control"))
import model
import runner


def demo():
    c = model.defaults()
    c.update(start=0, end=6, batch=2, benchmark=2, threads=1, minimum=0, target=100)
    for r in c["rules"].values():
        r["role"] = "off"
    c["rules"]["hut"].update(role="required", weight=3, biome=False, extent=1024)
    return c


class Control(unittest.TestCase):
    def test_data_home(self):
        code = "import sys; sys.path.insert(0, '.'); import model; c = model.defaults(); print(c['output']); print(c['worlds'])"
        run = lambda env: subprocess.run([sys.executable, "-I", "-c", code], cwd=ROOT/"tools/control",
                                         env=env, capture_output=True, text=True, check=True).stdout.splitlines()
        env = {k: v for k, v in os.environ.items() if k != "SEED_FINDER_HOME"}
        self.assertEqual(run(env), [str(ROOT/"out"/"control"), str(ROOT/"out"/"worlds")])
        with tempfile.TemporaryDirectory() as home:
            self.assertEqual(run({**env, "SEED_FINDER_HOME": home}),
                             [str(Path(home)/"control"), str(Path(home)/"worlds")])

    def test_weights(self):
        c = demo()
        r = c["rules"]
        r["low"].update(role="preferred", weight=1)
        r["monument"].update(role="record", weight=100)
        self.assertEqual(model.score(c, {"hut":100, "low":0}), 75)
        self.assertEqual(model.score(c, {"hut":100}, upper=True), 100)
        r["hut"]["weight"] = 0
        self.assertIsNone(model.score(c, {"hut":None, "low":100}))
        self.assertEqual(model.score(c, {"hut":100, "low":100}), 100)
        r["low"]["floor"] = 90
        self.assertEqual(model.score(c, {"hut":100, "low":89}), 0)

    def test_quality(self):
        rules = demo()["rules"]
        self.assertEqual(model.quality("low", rules["low"], {"avg_y":-58}), 100)
        self.assertEqual(model.quality("low", rules["low"], {"avg_y":-40}), 0)
        self.assertEqual(model.quality("trial", rules["trial"], {"effective":100}), 100)
        self.assertEqual(model.quality("trial", rules["trial"], {"effective":40}), 50)
        self.assertEqual(model.quality("witch", rules["witch"], {"volume":1764}), 100)
        self.assertEqual(model.grade(99.9), "SSS+")

    def test_engine_contract(self):
        c = demo()
        for key, r in c["rules"].items():
            r["role"] = "preferred"
        self.assertEqual(len(c["rules"]), 10)
        runner.Job(c).validate()
        c["rules"]["witch"]["count"] = 3
        c["rules"]["fortress"]["biome_name"] = "soul_sand_valley"
        c["rules"]["disc"].update(coverage_radius=50, min_coverage=0.4)
        runner.Job(c).validate()
        c["rules"]["monument"]["tier"] = 9
        with self.assertRaises(ValueError):
            runner.Job(c).validate()

    def test_prune(self):
        c = demo()
        c["minimum"] = 95
        c["rules"]["low"].update(role="preferred", weight=1)
        job = runner.Job(c)
        called = []
        def probe(key, seeds):
            called.append(key)
            return {}
        job.probe = probe
        self.assertEqual(job.batch([2, 3], ["hut", "low"]), {})
        self.assertEqual(called, ["hut"])

    def test_benchmark(self):
        c = demo()
        stats = runner.Job(c).measure()
        self.assertEqual(stats["hut"]["pass_rate"], 1)
        self.assertGreater(stats["hut"]["p95_ms"], 0)
        self.assertGreater(stats["hut"]["rate"], 0)

    def test_continuous_target_resume(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = demo()
            c.update(mode="target", output=tmp)
            job = runner.Job(c)
            folder = job.run()
            path = folder / "hits.jsonl"
            self.assertEqual(len(path.read_text().splitlines()), 1)
            runner.Job(c).run(folder)
            rows = [json.loads(s) for s in path.read_text().splitlines()]
            self.assertEqual([r["seed"] for r in rows], [0, 1])
            self.assertIsNone(rows[0]["since_last_hit_s"])
            self.assertGreaterEqual(rows[1]["since_last_hit_s"], 0)
            self.assertEqual(rows[1]["checked_since_last"], 1)
            c["mode"] = "continuous"
            with self.assertRaises(ValueError):
                runner.Job(c).run(folder)
            folder = runner.Job(c).run()
            self.assertEqual(len((folder / "hits.jsonl").read_text().splitlines()), 6)
            runner.Job(c).run(folder)
            self.assertEqual(len((folder / "hits.jsonl").read_text().splitlines()), 6)

    def test_file_duplicates(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp)/"input.jsonl"
            p.write_text('{"seed":-2}\n{"seed":3}\n{"seed":-2}\n')
            c = demo()
            c.update(source=str(p), output=tmp)
            folder = runner.Job(c).run()
            rows = [json.loads(s) for s in (folder/"hits.jsonl").read_text().splitlines()]
            self.assertEqual([r["seed"] for r in rows], [-2, 3, -2])
            self.assertIsNone(rows[1]["since_same_seed_s"])
            self.assertGreaterEqual(rows[2]["since_same_seed_s"], 0)
            p.write_text('{"seed":55}\n')
            with self.assertRaises(ValueError):
                runner.Job(c).run(folder)

    def test_limits(self):
        for name, bad in [("batch", 0), ("timeout", 0), ("budget", float("nan")),
                          ("minimum", 101), ("end", 0), ("threads", -1)]:
            c = demo()
            c[name] = bad
            with self.assertRaises(ValueError):
                runner.Job(c).validate()

    def test_target_stops_before_next_interior(self):
        c = demo()
        c.update(mode="target",target=90)
        c["rules"]["trial"].update(role="required", interior=True, weight=2)
        job = runner.Job(c)
        calls = []
        job.probe = lambda key,seeds: {s:[dict(radius=20-s)] for s in seeds}
        def detail(key, seed, hit):
            calls.append(seed)
            return dict(hit, effective=82, counts={"vault":99})
        job.detail = detail
        rows = job.batch([1,2,3],job.order())
        self.assertEqual(calls,[1])
        self.assertEqual(rows[1]["score"],100)
        self.assertEqual(rows[1]["tie"],82)

    def test_quality_grade_controls(self):
        c = demo()
        c["grades"]["SSS+"] = 99.5
        self.assertEqual(model.grade(99.6,c["grades"]),"SSS+")
        c["grades"]["SS"] = 99.8
        with self.assertRaises(ValueError):
            model.check(c)

    def test_preference_miss_and_record_only(self):
        c = demo()
        c["rules"]["slime"].update(role="preferred",weight=1)
        c["rules"]["geode"].update(role="record",weight=99999)
        job = runner.Job(c)
        job.probe = lambda key,seeds: dict(hut={1:[{}]},slime={},geode={1:[{"geodes":8}]})[key]
        row = job.batch([1],job.order())[1]
        self.assertEqual(row["score"],75)
        self.assertEqual(row["metrics"]["geode"],8)

    def test_order_and_bounded_command(self):
        c = demo()
        c["rules"]["slime"].update(role="required")
        job = runner.Job(c, stats=dict(slime=dict(mean_ms=1, pass_rate=.3),
                                       hut=dict(mean_ms=10, pass_rate=.9)))
        self.assertEqual(job.order(),["slime","hut"])
        with self.assertRaises(TimeoutError):
            job.command([sys.executable,"-c","import time; time.sleep(3)"],.04)

    def test_recover_lagging_checkpoint(self):
        import sqlite3
        with tempfile.TemporaryDirectory() as tmp:
            c = demo()
            c.update(output=tmp)
            folder = runner.Job(c).run()
            # closing(): a connection's own "with" only commits, and Windows cannot delete an open file.
            with closing(sqlite3.connect(folder/".checkpoint.sqlite")) as db, db:
                db.execute("DELETE FROM state")
                db.execute("DELETE FROM seen")
            runner.Job(c).run(folder)
            rows = (folder/"hits.jsonl").read_text().splitlines()
            self.assertEqual(len(rows),6)

    def test_fortress_and_biome_control(self):
        c = demo()
        r = c["rules"]["fortress"]
        r.update(role="required", min_fortresses=2, biome_name="soul_sand_valley",
                 biome_clear_radius=32)
        job = runner.Job(c)
        job.validate()
        job.command = lambda args,timeout: b'{"seed":0,"matches":[{"chain":3,"fortresses":[[0,0]]}]}'
        self.assertEqual(job.probe("fortress",[0]),{})

    def test_early_pruning_before_details_and_fast_limit(self):
        c = demo()
        c["rules"]["trial"].update(role="preferred", interior=True, weight=1)
        c["minimum"]=95
        c["rules"]["hut"]["ideal"]=2.
        job = runner.Job(c)
        job.probe=lambda k,seeds: {s:[dict(radius=20-s)] for s in seeds}
        job.detail=lambda *a: self.fail("cannot reach minimum")
        self.assertEqual(job.batch([1,2,3],job.order()),{})
        c["minimum"]=30
        c.update(strategy="fast",top=1)
        job.detail=lambda k,s,h: dict(h,effective=80)
        self.assertEqual(list(job.batch([1,2,3],job.order())),[3])

    def test_only_measure_one_and_sample_distribution(self):
        c = demo()
        c["rules"]["low"].update(role="preferred")
        stats = runner.Job(c).measure("hut")
        self.assertEqual(list(stats), ["hut"])
        self.assertEqual(stats["hut"]["quality"], 100)
        self.assertEqual(stats["hut"]["observed"], 1)

    def test_record_cannot_break_tie(self):
        c = demo()
        c["rules"]["trial"].update(role="record")
        job = runner.Job(c)
        job.probe = lambda key,seeds:{1:[dict(radius=80)]}
        self.assertIsNone(job.batch([1],job.order())[1]["tie"])

    def test_mixed_weight_fractional(self):
        c = demo()
        c["rules"]["hut"]["weight"]=0.5
        c["rules"]["slime"].update(role="preferred", weight=1.5)
        model.check(c)
        self.assertEqual(model.score(c,{"hut":100,"slime":0}),25)

    def test_adaptive_cost_order(self):
        c = demo()
        c["rules"]["slime"].update(role="required")
        job = runner.Job(c)
        job.probe = lambda key,seeds: {seed:[{}] for seed in seeds} if key=="hut" else {}
        job.batch([1,2], job.order())
        self.assertEqual(job.order(),["slime","hut"])

    def test_adaptive_cost_order_coarse_clock(self):
        # Windows time.monotonic() ticks every ~15.6 ms; a fast probe must still measure above 0.
        real = time.monotonic
        with patch("time.monotonic", lambda: real() // .0156 * .0156):
            self.test_adaptive_cost_order()

    def test_weight_only_trial_incomplete_stops_without_hit(self):
        c = demo()
        c["rules"]["trial"].update(role="required",interior=True)
        job = runner.Job(c)
        job.probe = lambda key,seeds:{1:[dict(radius=60)]}
        job.command = lambda *a: b'{"stagec":{"complete":false}}'
        with self.assertRaises(ValueError):
            job.batch([1], job.order())

    def test_interrupted_detail_keeps_each_finished_hit(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = demo()
            c.update(output=tmp,end=3,batch=3)
            c["rules"]["trial"].update(role="required",interior=True)
            job = runner.Job(c)
            job.probe = lambda k,seeds:{s:[dict(radius=60)] for s in seeds}
            def detail(k,seed,hit):
                if seed==1:
                    job.stop.set()
                    job.poll()
                return dict(hit,effective=90)
            job.detail=detail
            folder=job.run()
            path=folder/"hits.jsonl"
            self.assertEqual([json.loads(line)["seed"] for line in path.read_text().splitlines()],[0])
            resumed=runner.Job(c)
            resumed.probe=job.probe
            resumed.detail=lambda k,s,h: dict(h,effective=85)
            resumed.run(folder)
            self.assertEqual([json.loads(line)["seed"] for line in path.read_text().splitlines()],[0,1,2])

    def test_windows_command_uses_process_group_and_taskkill_tree(self):
        c = demo()
        job = runner.Job(c)
        fake_proc = MagicMock()
        fake_proc.pid = 43210
        fake_proc.poll.side_effect = [None, None, 0]
        fake_proc.wait.return_value = 0
        fake_proc.returncode = 0
        with patch.object(runner.os, "name", "nt"), \
                patch.object(runner.subprocess, "CREATE_NO_WINDOW", 0x08000000, create=True), \
                patch.object(runner.subprocess, "CREATE_NEW_PROCESS_GROUP", 0x00000200, create=True), \
                patch.object(runner.subprocess, "Popen", return_value=fake_proc) as popen, \
                patch.object(runner.subprocess, "run") as run_cmd:
            run_cmd.return_value.returncode = 0
            poll_calls = 0
            def stop_on_second():
                nonlocal poll_calls
                poll_calls += 1
                if poll_calls >= 2:
                    raise runner.Stopped("stopped")
            job.poll = stop_on_second
            with self.assertRaises(runner.Stopped):
                job.command(["python", "interiors.py"], 10)
        flags = popen.call_args.kwargs["creationflags"]
        self.assertEqual(flags, 0x08000000 | 0x00000200)
        self.assertFalse(popen.call_args.kwargs["start_new_session"])
        run_cmd.assert_called_once()
        self.assertEqual(run_cmd.call_args.args[0], ["taskkill", "/T", "/F", "/PID", "43210"])
        self.assertEqual(run_cmd.call_args.kwargs["creationflags"], 0x08000000)
        fake_proc.kill.assert_not_called()

        # Fallback to proc.kill() when taskkill is unavailable.
        fallback_proc = MagicMock()
        fallback_proc.pid = 43211
        fallback_proc.poll.return_value = None
        with patch.object(runner.os, "name", "nt"), \
                patch.object(runner.subprocess, "CREATE_NO_WINDOW", 0x08000000, create=True), \
                patch.object(runner.subprocess, "run", side_effect=FileNotFoundError):
            runner._kill_tree(fallback_proc)
        fallback_proc.kill.assert_called_once()

    def test_torn_last_line_truncates_and_resumes(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = demo()
            c.update(mode="target", output=tmp, end=4)
            folder = runner.Job(c).run()
            path = folder / "hits.jsonl"
            original = path.read_bytes()
            self.assertEqual(len(original.splitlines()), 1)
            # Simulate crash mid-write past the committed watermark.
            with path.open("ab") as stream:
                stream.write(b'{"seed":1,"score":100')
            runner.Job(c).run(folder)
            rows = [json.loads(line) for line in path.read_text().splitlines()]
            self.assertEqual([r["seed"] for r in rows], [0, 1])

    def test_failed_detail_is_cached_for_duplicate_seeds(self):
        c = demo()
        c["rules"]["trial"].update(role="required", interior=True, min_effective=50)
        job = runner.Job(c)
        job.probe = lambda key, seeds: {s: [dict(radius=40)] for s in seeds}
        calls = []
        def detail(key, seed, hit):
            calls.append(seed)
            return dict(hit, effective=10)
        job.detail = detail
        decisions = list(job.decisions([7, 7], job.order()))
        self.assertEqual(decisions, [None, None])
        self.assertEqual(calls, [7])

    def test_prior_order_runs_cheap_filters_before_low_y(self):
        c = model.defaults()
        c["rules"]["hut"]["role"] = "off"
        for k in ("low", "witch", "monument", "fortress"):
            c["rules"][k]["role"] = "required"
        job = runner.Job(c)
        self.assertEqual(job.order(), ["monument", "witch", "fortress", "low"])

        # Extreme witch recipe: witch (200k) must run before low_y (500k).
        w = model.defaults()
        model.apply_recipe(w, "極限女巫")
        self.assertEqual(runner.Job(w).order(), ["witch", "low"])

        # Measured stats still override priors once observed.
        measured = runner.Job(
            c,
            stats=dict(
                low=dict(mean_ms=1.0, pass_rate=0.0),
                monument=dict(mean_ms=500.0, pass_rate=0.5),
                witch=dict(mean_ms=200.0, pass_rate=0.5),
                fortress=dict(mean_ms=300.0, pass_rate=0.5),
            ),
        )
        self.assertEqual(measured.order()[0], "low")
