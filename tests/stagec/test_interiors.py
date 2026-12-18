import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/stagec"))
import interiors as app


def piece(name, x, end):
    return {"pool_element": {"location": "minecraft:trial_chambers/" + name},
            "BB": [x, 0, 0, end, 8, 8], "rotation": "NONE"}


def world(pieces, blocks, kind="trial_chambers"):
    palette = [{"Name": "minecraft:air"}]
    word = 0
    for x, name in blocks.items():
        entry = {"Name": "minecraft:" + name.split()[0]}
        if name.startswith("vault"):
            entry["Properties"] = {"ominous": name.split()[1]}
        word |= len(palette) << (4*x)
        palette.append(entry)
    return {"Status": "minecraft:full",
            "structures": {"starts": {"minecraft:" + kind: {"Children": pieces}}},
            "sections": [{"Y": 0, "block_states": {"palette": palette, "data": [word]+[0]*255}}]}


def trial():
    rooms = [piece("chamber/chamber_8", 0, 4), piece("hallway/encounter_4", 5, 6),
             piece("corridor/straight_6", 7, 9)]
    towers = [0, 1, 2, 3, 5, 7]
    rooms += [piece("spawner/" + ("slow_ranged" if x < 7 else "melee") + "/skeleton",
                    x, x) for x in towers]
    return world(rooms, {**dict.fromkeys(towers, "trial_spawner"), 4: "vault false",
                         6: "vault true"})


class InteriorTests(unittest.TestCase):
    def test_switches(self):
        for c, e, n in [(False, False, 1), (True, False, 5), (False, True, 2), (True, True, 6)]:
            result = app.trial(lambda x, z: trial(), 0, 0, c, e)
            self.assertEqual(result["counts"], dict(trial_spawner=6, effective_trial_spawner=n,
                             vault=2, normal_vault=1, ominous_vault=1))
            self.assertEqual(result["spawners"][0]["xyz"], [0, 0, 0])
            self.assertEqual(result["spawners"][0]["type"], "slow_ranged")
            self.assertEqual(len(result["rooms"]), 3)

    def test_incomplete_and_limits(self):
        chunk = trial()
        pieces = chunk["structures"]["starts"]["minecraft:trial_chambers"]["Children"]
        pieces[0]["BB"][3] = 16
        with self.assertRaises(ValueError):
            app.trial(lambda x, z: None if x else chunk, 0, 0, False, False)
        pieces[0]["BB"][3] = 1000000000
        with self.assertRaises(ValueError):
            app.trial(lambda x, z: chunk, 0, 0, False, False)
        with patch.object(app.time, "monotonic", return_value=10):
            with self.assertRaises(TimeoutError):
                app.check_time(10)

    def test_rank_gate(self):
        hit = dict(unverified=["jigsaw"], members=[[0, 0], [16, 0]], radius=8)
        rows = [json.dumps(dict(seed=i, ideal_score=s, matches=[hit, hit, {"members":[[32,0]]}],
                                tags=["jackpot"])).encode() for i,s in enumerate([39, 40, 50])]
        chosen = list(app.select(iter(rows + [b"bad"]), 40, 2, "trial"))
        self.assertEqual([r["seed"] for r, _ in chosen], [1, 2])
        self.assertEqual(chosen[0][1], [(0, 0), (16, 0)])

    def test_monument(self):
        data = world([{"BB":[0,0,0,15,10,15],"O":2}],
                     {0:"wet_sponge",1:"wet_sponge",10:"wet_sponge",12:"gold_block"}, "monument")
        r = app.monument(lambda x,z: data, 8, 8)
        self.assertEqual(r["orientation"], 2)
        self.assertEqual(r["counts"], dict(wet_sponge=3, sponge_rooms=2, gold_block=1))
        self.assertEqual(r["gold"], [[12,0,0]])

    def test_shortlist(self):
        def row(seed, count, radius):
            hit = dict(unverified=["jigsaw"], members=[[i*16, 0] for i in range(count)],
                       radius=radius)
            return json.dumps(dict(seed=seed, matches=[hit]))
        rows = [row(8, 2, 10), row(7, 4, 21), row(2, 3, 20), row(3, 3, 18), row(1, 3, 18)]
        self.assertEqual([r["seed"] for r, _ in app.shortlist(rows, 2, 3, 20)], [1, 3])

    def test_standard_monument_all_facings(self):
        # Independent world coordinates for BB = [100, 39, -200, 157, 61, -143]
        # (a=100, b=39, c=-200, d=157, f=-143) from Java StructurePiece
        # getWorldX/getWorldZ for local (u, y, v) = (10,2,23), (15,2,28),
        # (18,2,23), (10,6,23) -> grid rooms (0,0,0), (0,0,0), (1,0,0), (0,1,0).
        cases = [
            (0, "south", [(110, 41, -177), (115, 41, -172), (118, 41, -177), (110, 45, -177)]),
            (1, "west",  [(134, 41, -190), (129, 41, -185), (134, 41, -182), (134, 45, -190)]),
            (2, "north", [(110, 41, -166), (115, 41, -171), (118, 41, -166), (110, 45, -166)]),
            (3, "east",  [(123, 41, -190), (128, 41, -185), (123, 41, -182), (123, 45, -190)]),
        ]
        for orientation, facing, positions in cases:
            start = world([{"BB":[100,39,-200,157,61,-143],"O":orientation}], {}, "monument")
            found = [(list(p), {"Name":"minecraft:wet_sponge"}, [0]) for p in positions]
            with patch.object(app, 'blocks', return_value=found):
                r = app.monument(lambda x,z: start, 128, -172)
            self.assertEqual(r["facing"], facing)
            self.assertTrue(r["standard_grid"])
            self.assertEqual(r["counts"]["sponge_rooms"], 3)
            self.assertEqual([room["grid"] for room in r["sponge_rooms"]],
                             [(0, 0, 0), (0, 1, 0), (1, 0, 0)])
            self.assertEqual(len(r["sponge_rooms"][0]["wet_sponges"]), 2)

    def test_skip_incomplete_and_ambiguous(self):
        from argparse import Namespace
        opts = Namespace(worlds=Path("unused"), generate=False, kind="trial",
                         include_chamber_8=False, include_encounter_4=False)
        data = trial()
        data["structures"]["starts"]["minecraft:trial_chambers"]["Children"].append(
            piece("hallway/encounter_2", 0, 4))
        hit = dict(unverified=["jigsaw"], members=[[0,0]])
        row = dict(seed=7, matches=[hit], ideal_score=50)
        with patch.object(app.server, "setting", return_value="7"), patch.object(
                app.tally, "read_chunk", return_value=data):
            out = app.analyze(opts, row, [(0,0)], float("inf"))
        self.assertIsNone(out["stagec"]["total"]["effective_trial_spawner"])
        self.assertIn("jigsaw", hit["unverified"])
        self.assertIn("ambiguous", out["stagec"]["members"][0]["error"])


    def test_verified_stop(self):
        def result(seed, n, complete):
            return dict(seed=seed, stagec=dict(complete=complete, total=dict(effective_trial_spawner=n)))
        board = app.TrialBest(90)
        self.assertFalse(board.observe(result(1, 99, False)))
        self.assertFalse(board.observe(result(2, 81, True)))
        self.assertFalse(board.observe(result(3, 84, True)))
        self.assertEqual(board.seed, 3)
        self.assertTrue(board.observe(result(4, 90, True)))
        self.assertEqual(board.seed, 4)
        default = app.TrialBest(None)
        self.assertFalse(default.observe(result(9, 200, True)))
        self.assertEqual(default.count, 200)
    def test_cli_saved_region_stops_before_second_seed(self):
        import struct
        import subprocess
        from regions import chunk, scratch, section, string, tag, write_regions

        def saved(x, room):
            template = tag(8, "location", string("minecraft:trial_chambers/" + room))
            child = tag(10, "pool_element", template + bytes(1))
            child += tag(11, "BB", struct.pack(">7i", 6, x, 0, 0, x+9, 8, 8)) + bytes(1)
            pieces = tag(9, "Children", struct.pack(">Bi", 10, 1) + child)
            start = tag(10, "minecraft:trial_chambers", pieces + bytes(1))
            structures = tag(10, "structures", tag(10, "starts", start + bytes(1)) + bytes(1))
            blocks = ["minecraft:trial_spawner"] + ["minecraft:air"] * 4095
            return 2, chunk([section(0, blocks)])[:-1] + structures + bytes(1)

        with scratch() as tmp:
            root = Path(tmp)
            world = root / "42"
            write_regions(world / "world/region", {
                (0, 0): saved(0, "chamber/chamber_8"),
                (-1, 0): saved(-16, "hallway/encounter_4")})
            (world / "server.properties").write_text("level-seed=42\n")
            hit = dict(unverified=["jigsaw"], members=[[0, 0], [-16, 0]], radius=8)
            rows = [dict(seed=n, ideal_score=50, matches=[hit]) for n in (42, 43)]
            path = root / "input"
            path.write_text("".join(json.dumps(r)+"\n" for r in rows))
            cmd = [sys.executable, "-I", app.__file__, "trial", "--worlds", tmp,
                   "--matches", str(path), "--include-encounter-4", "--stop-at-effective", "1"]
            proc = subprocess.run(cmd, text=True, capture_output=True, timeout=10)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            row = json.loads(proc.stdout)
            self.assertEqual(row["stagec"]["total"]["effective_trial_spawner"], 1)
            self.assertEqual(row["stagec"]["total"]["trial_spawner"], 2)
            self.assertEqual(json.loads(proc.stderr)["stop"], "target")
            self.assertNotIn("jigsaw", row["matches"][0]["unverified"])
            for flag, bad in [("--top", "0"), ("--budget", "nan"), ("--timeout", "inf")]:
                invalid = subprocess.run(cmd+[flag, bad], capture_output=True, timeout=10)
                self.assertEqual(invalid.returncode, 2)
                self.assertFalse(invalid.stdout)

    def test_config_and_template_inventory(self):
        chunk = trial()
        config = "minecraft:trial_chamber/melee/zombie/normal"
        chunk["block_entities"] = [dict(x=7, y=0, z=0, id="minecraft:trial_spawner",
                                        normal_config=config)]
        report = app.trial(lambda x, z: chunk, 0, 0, False, False)
        self.assertEqual(report["spawners"][-1]["normal_config"], config)
        self.assertEqual(report["spawners"][-1]["type"], "melee")
        self.assertEqual(report["pieces"][0]["template"], "chamber/chamber_8")
        self.assertEqual(report["pieces"][0]["box"], [0, 0, 0, 4, 8, 8])
        self.assertEqual(report["spawner_types"], {"slow_ranged": 5, "melee": 1})

    def test_duplicate_section_cannot_inflate_score(self):
        chunk = trial()
        chunk["sections"] *= 2
        with self.assertRaises(ValueError):
            app.trial(lambda x, z: chunk, 0, 0, True, True)
