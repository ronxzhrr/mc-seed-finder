import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]/"tools/control"))
import model
import runner


class Native(unittest.TestCase):
    def test_legacy(self):
        c=model.defaults()
        c["rules"]["witch"].pop("exact_volume",None)
        c["rules"]["monument"].pop("count",None)
        c["rules"]["witch"]["count"]=2
        model.upgrade(c)
        model.check(c)
        self.assertEqual(c["rules"]["monument"]["count"],4)
        self.assertTrue(model.radial("witch",c["rules"]["witch"]))
        self.assertIn('type = "structure_cluster"',model.spec(c,"witch"))

    def test_real_profiles(self):
        for k,seed,n,goal in [("witch",1407375204674607,2,882),("witch",1407375204674607,3,1323),
                              ("monument",15074279630606440,3,0)]:
            c=model.defaults()
            c["rules"]["hut"]["role"]="off"
            r=c["rules"][k]
            r.update(role="required",count=n,origin_x=512,origin_z=512,extent=511,radius=128)
            if goal:
                r.update(min_volume=goal,ideal=float(goal))
            model.check(c)
            self.assertIn("nearby_cluster",model.spec(c,k))
            hits=runner.Job(c).probe(k,[seed])[seed]
            self.assertTrue(all(len(h["members"])==n for h in hits))
            if goal:
                self.assertTrue(all(h["volume"]==goal for h in hits))
            else:
                self.assertEqual(len(hits),4)
            with tempfile.TemporaryDirectory() as directory:
                c.update(output=directory,start=seed,end=seed+1)
                row=json.loads((runner.Job(c).run()/"hits.jsonl").read_text())
                self.assertEqual(row["seed"],seed)
                if goal:
                    self.assertEqual(row["score"],100)
                    self.assertEqual(row["metrics"][k],goal)

    def test_bounds(self):
        c=model.defaults()
        r=c["rules"]["witch"]
        r.update(role="required",count=2,min_volume=883)
        with self.assertRaisesRegex(ValueError,"882"):
            model.check(c)
        r.update(min_volume=0,role="off")
        c["rules"]["monument"].update(role="required",count=3,radius=161)
        with self.assertRaisesRegex(ValueError,"160"):
            model.check(c)

    def test_launchers_avoid_stale_binary_and_cwd_hijack(self):
        root = Path(__file__).resolve().parents[2]
        mac = (root / "tools/control/SeedFinder.command").read_text(encoding="utf8")
        self.assertIn("-newer", mac)
        win_cmd = (root / "tools/control/build-windows.cmd").read_text(encoding="utf8")
        self.assertIn("NoDefaultCurrentDirectoryInExePath", win_cmd)
        self.assertIn("$PATH:pythonw.exe", win_cmd)
        win_rs = (root / "tools/control/window.rs").read_text(encoding="utf8")
        self.assertNotIn('Command::new("pythonw.exe")', win_rs)

    def test_witch_exact_volume_ideal_rescale_helper(self):
        import panel
        self.assertEqual(panel.scaled_witch_ideal("1764.0", 2, True), 882.0)
        self.assertEqual(panel.scaled_witch_ideal("1764", 3, True), 1323.0)
        self.assertIsNone(panel.scaled_witch_ideal("700.0", 2, True))
        self.assertIsNone(panel.scaled_witch_ideal("1764.0", 2, False))
        self.assertIsNone(panel.scaled_witch_ideal("not-a-number", 2, True))

    def test_rarity_scope_scaling_and_uniform_clamp(self):
        c = model.defaults()
        self.assertEqual(c["scope_mode"], "rarity")
        self.assertEqual(c["scope_tier"], "standard")
        self.assertEqual(c["rules"]["witch"]["extent"], 100000)
        self.assertEqual(c["rules"]["monument"]["extent"], 100000)
        self.assertEqual(c["rules"]["low"]["extent"], 300000)
        self.assertEqual(c["rules"]["low"]["radius"], 300000)
        self.assertEqual(c["rules"]["fortress"]["extent"], 12500)
        self.assertEqual(c["rules"]["hut"]["extent"], 1024)
        self.assertEqual(c["rules"]["slime"]["radius"], 1024)

        # Count changes adjust cluster rarity range automatically.
        c["rules"]["witch"]["count"] = 2
        model.apply_scope(c)
        self.assertEqual(c["rules"]["witch"]["extent"], 2048)
        c["rules"]["witch"]["count"] = 3
        model.apply_scope(c)
        self.assertEqual(c["rules"]["witch"]["extent"], 8192)
        c["rules"]["witch"]["count"] = 4
        model.apply_scope(c)
        self.assertEqual(c["rules"]["witch"]["extent"], 100000)

        # Expedition & extreme tiers scale low_y to 500k/1M and fortress to 25k/50k Nether.
        c["scope_tier"] = "expedition"
        model.apply_scope(c)
        self.assertEqual(c["rules"]["low"]["extent"], 500000)
        self.assertEqual(c["rules"]["low"]["radius"], 500000)
        self.assertEqual(c["rules"]["witch"]["extent"], 200000)
        self.assertEqual(c["rules"]["fortress"]["extent"], 25000)

        c["scope_tier"] = "extreme"
        model.apply_scope(c)
        self.assertEqual(c["rules"]["fortress"]["extent"], 50000)
        self.assertEqual(c["rules"]["low"]["extent"], 1000000)

        # Shared Overworld hub center projects 1:8 into Nether rules.
        c["scope_x"] = 8000
        c["scope_z"] = -4000
        c["rules"]["witch"]["custom_scope"] = True
        c["rules"]["witch"]["extent"] = 7777
        c["rules"]["witch"]["origin_x"] = 123
        model.apply_scope(c)
        self.assertEqual((c["rules"]["hut"]["origin_x"], c["rules"]["hut"]["origin_z"]), (8000, -4000))
        self.assertEqual((c["rules"]["fortress"]["origin_x"], c["rules"]["fortress"]["origin_z"]), (1000, -500))
        # Custom override stays intact.
        self.assertEqual(c["rules"]["witch"]["extent"], 7777)
        self.assertEqual(c["rules"]["witch"]["origin_x"], 123)

        # Uniform mode clamps bounded engine conditions safely so all 10 rules validate.
        c["rules"]["witch"]["custom_scope"] = False
        c["scope_mode"] = "uniform"
        c["scope_radius"] = 150000
        for r in c["rules"].values():
            r["role"] = "preferred"
        model.apply_scope(c)
        self.assertEqual(c["rules"]["hut"]["extent"], 150000)
        self.assertEqual(c["rules"]["low"]["radius"], 150000)
        self.assertEqual(c["rules"]["slime"]["radius"], 100000)
        self.assertEqual(c["rules"]["biomes"]["radius"], 8188)
        self.assertEqual(c["rules"]["fortress"]["extent"], 18750)
        runner.Job(c).validate()

    def test_legacy_upgrade_preserves_custom_scope(self):
        c = model.defaults()
        for k in ("scope_mode", "scope_tier", "scope_x", "scope_z", "scope_radius"):
            c.pop(k, None)
        for r in c["rules"].values():
            r.pop("custom_scope", None)
        c["rules"]["witch"]["extent"] = 4096
        model.upgrade(c)
        model.check(c)
        self.assertEqual(c["scope_mode"], "custom")
        self.assertTrue(c["rules"]["witch"]["custom_scope"])
        self.assertEqual(c["rules"]["witch"]["extent"], 4096)

    def test_recipes_apply_and_validate(self):
        self.assertGreaterEqual(len(model.RECIPES), 7)
        for name in model.RECIPES:
            c = model.defaults()
            model.apply_recipe(c, name)
            model.check(c)
            runner.Job(c).validate()
        # Mode B (Tier 1 required: 4x trial + low_y; Tier 2/3 preferred)
        b = model.defaults()
        model.apply_recipe(b, "綜合神種（T1 必備）")
        self.assertEqual(b["rules"]["trial"]["role"], "required")
        self.assertEqual(b["rules"]["trial"]["count"], 4)
        self.assertEqual(b["rules"]["trial"]["radius"], 160)
        self.assertEqual(b["rules"]["low"]["role"], "required")
        self.assertEqual(b["rules"]["fortress"]["role"], "preferred")
        self.assertEqual(b["rules"]["fortress"]["min_chain"], 4)
        self.assertEqual(b["rules"]["witch"]["role"], "preferred")
        self.assertEqual(b["rules"]["monument"]["role"], "preferred")
        self.assertEqual(b["rules"]["low"]["weight"] + b["rules"]["trial"]["weight"], 60.0)
        self.assertEqual(b["rules"]["witch"]["extent"], 100000)
        self.assertEqual(b["rules"]["monument"]["extent"], 100000)
        self.assertEqual(b["rules"]["low"]["extent"], 300000)
        self.assertEqual(b["rules"]["fortress"]["extent"], 12500)
        for secondary in ("hut", "slime", "geode", "disc", "biomes"):
            self.assertEqual(b["rules"][secondary]["role"], "off")
        self.assertEqual(runner.Job(b).order(), ["trial", "low", "monument", "witch", "fortress"])

        # Mode A (All Tier 1-3 required, reverse cost funnel: cheapest first, low_y last)
        a = model.defaults()
        model.apply_recipe(a, "全都要神種（全必要）")
        for k in ("low", "trial", "fortress", "witch", "monument"):
            self.assertEqual(a["rules"][k]["role"], "required")
        self.assertEqual(runner.Job(a).order(), ["monument", "trial", "witch", "fortress", "low"])
        a["scope_tier"] = "extreme"
        model.apply_scope(a)
        self.assertEqual(runner.Job(a).order(), ["monument", "trial", "witch", "fortress", "low"])

        c = model.defaults()
        model.apply_recipe(c, "極限女巫")
        self.assertEqual(c["rules"]["low"]["extent"], 500000)
        model.apply_recipe(c, "地獄堡壘")
        self.assertEqual(c["rules"]["fortress"]["min_chain"], 4)

    def test_benchmark_advice(self):
        hint = model.benchmark_advice({
            "monument": dict(pass_rate=0.0, mean_ms=5.0),
            "low": dict(pass_rate=0.2, mean_ms=400.0),
        })
        self.assertIn("深海神殿群聚", hint)
        self.assertIn("低 Y 女巫小屋", hint)
