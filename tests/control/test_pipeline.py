import json
from pathlib import Path
import sys
import tempfile
import tomllib
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/control"))
import model
import pipeline
import runner


def hunt():
    """Quad witch + quad monument + trial, all required: the god-seed shape."""
    c = model.defaults()
    for r in c["rules"].values():
        r["role"] = "off"
    for k in ("witch", "monument", "trial"):
        c["rules"][k].update(role="required", count=4)
    c["rules"]["trial"]["radius"] = 160
    c["batch"] = 2
    return c


def family(a, b, seeds, a_score=100, b_score=100, b_meta=2):
    return dict(a=a, a_score=a_score, a_meta=0, b=b, b_score=b_score, b_meta=b_meta,
                offset=[0, 0], seeds=seeds, ra=40, rb=40)


class Dispatch(unittest.TestCase):
    def test_fast_needs_both_required_quads_and_no_source(self):
        c = hunt()
        self.assertTrue(model.fast(c))
        for change in (dict(pipeline="direct"), dict(source="seeds.jsonl")):
            self.assertFalse(model.fast(dict(c, **change)))
        c["rules"]["monument"]["count"] = 3
        self.assertFalse(model.fast(c))
        c = hunt()
        c["rules"]["witch"]["role"] = "preferred"
        self.assertFalse(model.fast(c))

    def test_old_profiles_keep_direct_scan(self):
        c = hunt()
        del c["pipeline"], c["join_regions"]
        model.upgrade(c)
        self.assertEqual((c["pipeline"], c["join_regions"]), ("direct", 0))
        model.check(c)
        self.assertEqual(model.defaults()["pipeline"], "auto")

    def test_join_radius_from_tier_and_inside_extents(self):
        c = hunt()
        self.assertEqual(model.join_radius(c), 40)  # standard tier, ±100k extents
        c["join_regions"] = 7
        self.assertEqual(model.join_radius(c), 7)
        c["join_regions"] = 0
        c["rules"]["monument"].update(extent=4096, extent_z=0)
        self.assertEqual(model.join_radius(c), 6)  # 4096 // 512 - 2
        c["rules"]["monument"].update(origin_x=-2048)
        self.assertEqual(model.join_radius(c), 2)  # windows around 0 stay inside [-6144, 2048]


class Families(unittest.TestCase):
    def test_round_robin_takes_every_family_before_any_second_translation(self):
        families = [family(1, 2, 3), family(3, 4, 1), family(5, 6, 2)]
        self.assertEqual(list(pipeline.positions(families, [0, 0])),
                         [(0, 0), (0, 1), (0, 2), (1, 0), (1, 2), (2, 0)])
        self.assertEqual(list(pipeline.positions(families, [1, 1])), [(1, 2), (2, 0)])

    def test_priority_puts_tier3_then_tighter_pairs_first(self):
        loose, tight, tier3 = family(1, 1, 1, 9000, 9000), family(2, 2, 1, 100, 100), family(3, 3, 1, 9999, 9999, 3)
        self.assertEqual(sorted([loose, tight, tier3], key=pipeline.priority), [tier3, tight, loose])


class Files(unittest.TestCase):
    def pipe(self, tmp, c=None):
        c = c or dict(hunt(), output=tmp)
        log = type("Log", (), dict(folder=Path(tmp), state=dict(checked=0)))()
        return pipeline.Pipeline(runner.Job(c), log)

    def test_torn_survivor_line_is_ignored_then_cut(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = self.pipe(tmp)
            p.l2_path.write_bytes(b'{"seed":1}\n{"seed":2}\n{"se')
            self.assertEqual(p.survivors(), [1, 2])
            p.job.screen = lambda *a, **k: [3]
            p.translation = lambda fam, r: dict(seed48=7, a_window=[0, 0], b_window=[0, 1])
            p.l2([family(1, 1, 1)])
            self.assertEqual(p.l2_path.read_bytes(), b'{"seed":1}\n{"seed":2}\n{"seed": 3}\n')
            self.assertEqual(p.survivors(), [1, 2, 3])

    def test_tier3_hunt_keeps_only_tier3_families(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = dict(hunt(), output=tmp)
            c["rules"]["monument"]["tier"] = 3
            p = self.pipe(tmp, c)
            p.l0 = lambda chunk: (Path("w.bin"), Path("m.bin"))
            (Path(tmp)/f"l1_chunk_00_r{p.radius}.jsonl").write_text(
                "".join(json.dumps(f)+"\n" for f in (family(1, 1, 1), family(2, 2, 1, b_meta=3))))
            self.assertEqual([f["a"] for f in p.l1(0)], [2])

    def test_sisters_all_rows_expand_to_every_world_seed(self):
        job = runner.Job(hunt())
        job.command = lambda args, timeout: b'{"seed":5,"sisters":"all"}\n{"seed":9}\n'
        seeds = job.screen(["witch"], [dict(seed48=5)])
        self.assertEqual(len(seeds), 65537)
        self.assertEqual((seeds[0], seeds[1], seeds[-1]), (5, (1 << 48) | 5, 9))


class Specs(unittest.TestCase):
    def test_one_window_bounds(self):
        self.assertEqual(model.window([3, -2]), ([1536, -1024], [2559, -1]))

    def test_single_spec_unchanged_and_combined_spec_has_each_area(self):
        c = hunt()
        single = tomllib.loads(model.spec(c, "trial"))
        self.assertEqual(len(single["condition"]), 1)
        self.assertNotIn("area", single["condition"][0])
        c["rules"]["low"].update(role="required", biome=False)
        c["rules"]["fortress"].update(role="required")
        spec = tomllib.loads(model.toml(c, ["trial", "low", "fortress"]))
        self.assertEqual([x["id"] for x in spec["condition"]], ["trial", "low", "fortress"])
        self.assertFalse(spec["biome_check"])  # superset screen: L4 rechecks each rule's own setting
        lo, hi = model.area(c["rules"]["fortress"])
        self.assertEqual(spec["condition"][2]["area"], dict(min=lo, max=hi))

    def test_engine_accepts_combined_and_window_specs(self):
        job = runner.Job(hunt())
        c = job.c
        c["rules"]["low"].update(role="required")
        c["rules"]["fortress"].update(role="required", biome_name="soul_sand_valley", biome_clear_radius=128)
        self.assertEqual(job.screen(["trial", "low", "fortress"], []), [])
        hits = job.screen(["witch", "monument"], [dict(seed48=5)],
                          areas=dict(witch=model.window([0, 0]), monument=model.window([1, 1])))
        self.assertTrue(all(h & ((1 << 48)-1) == 5 for h in hits))


class DirectScan(unittest.TestCase):
    def test_required_rule_screens_without_matches_before_detail(self):
        c = model.defaults()
        c["rules"]["hut"].update(role="required", biome=False)
        job = runner.Job(c)
        calls = []
        def command(args, timeout):
            batch = Path(args[2]).parent/"batch.jsonl"
            seeds = [json.loads(line)["seed"] for line in batch.read_text().splitlines()]
            calls.append(("--matches" in args, seeds))
            if "--matches" in args:
                return b"".join(json.dumps(dict(seed=s, matches=[{}])).encode()+b"\n" for s in seeds)
            return b'{"seed":2}\n'
        job.command = command
        self.assertEqual(list(job.probe("hut", [1, 2, 3])), [2])
        self.assertEqual(calls, [(False, [1, 2, 3]), (True, [2])])
        calls.clear()
        c["rules"]["hut"]["role"] = "preferred"
        job.probe("hut", [1, 2, 3])
        self.assertEqual(calls, [(True, [1, 2, 3])])


class Run(unittest.TestCase):
    """Job.run on the pool pipeline with engine calls replaced by fakes."""

    def fake(self, job, screened, stop_after=None):
        families = [family(1, 1, 2), family(2, 2, 1, b_meta=3)]
        def translation(self, fam, r):
            seed48 = fam["a"]*10+r
            return dict(seed48=seed48, a_window=[seed48, 0], b_window=[seed48, 1])
        def screen(keys, rows, areas=None, timeout=None, on_line=None):
            screened.append((keys, rows, areas))
            if stop_after and len(screened) == stop_after:
                job.stop.set()
            if keys == ["witch", "monument"]:
                return [rows[0]["seed48"] + (1 << 48)]
            return [r["seed"] for r in rows if r["seed"] % 2]  # L3 keeps odd seed48s
        job.screen = screen
        job.probe = lambda key, seeds: {s: [dict(radius=40, center=[0, 0], volume=1764)] for s in seeds}
        return [patch.object(pipeline.Pipeline, "l1", lambda self, chunk: sorted(families, key=pipeline.priority)),
                patch.object(pipeline.Pipeline, "translation", translation),
                patch.object(pipeline, "TOTAL_HI", pipeline.CHUNK_HI)]

    def run_job(self, c, folder=None, stop_after=None):
        job = runner.Job(c)
        screened = []
        patches = self.fake(job, screened, stop_after)
        for p in patches:
            p.start()
        try:
            with patch.object(job, "validate", lambda: None):
                folder = job.run(folder)
        finally:
            for p in patches:
                p.stop()
        return job, folder, screened

    def test_l2_uses_one_window_per_structure_and_l3_feeds_l4(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = hunt()
            c["output"] = tmp
            job, folder, screened = self.run_job(c)
            self.assertEqual(job.reason, "exhausted")
            l2 = [s for s in screened if s[0] == ["witch", "monument"]]
            # Tier-3 family 2 first, then family 1's two translations: seed48 20, 10, 11.
            self.assertEqual([s[1][0]["seed48"] for s in l2], [20, 10, 11])
            self.assertEqual(l2[0][2], dict(witch=model.window([20, 0]), monument=model.window([20, 1])))
            self.assertTrue(all(s[0] == ["trial"] for s in screened if s not in l2))
            hits = [json.loads(x)["seed"] for x in (folder/"hits.jsonl").read_text().splitlines()]
            self.assertEqual(hits, [11 + (1 << 48)])
            self.assertTrue((Path(tmp)/"pools").is_dir())

    def test_stopped_run_resumes_without_repeating_finished_windows(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = hunt()
            c["output"] = tmp
            job, folder, first = self.run_job(c, stop_after=1)
            self.assertEqual(job.reason, "stopped")
            job, folder, second = self.run_job(c, folder)
            self.assertEqual(job.reason, "exhausted")
            windows = [s[1][0]["seed48"] for s in first + second if s[0] == ["witch", "monument"]]
            self.assertEqual(windows, [20, 10, 11])
            hits = [json.loads(x)["seed"] for x in (folder/"hits.jsonl").read_text().splitlines()]
            self.assertEqual(hits, [11 + (1 << 48)])


if __name__ == "__main__":
    unittest.main()
