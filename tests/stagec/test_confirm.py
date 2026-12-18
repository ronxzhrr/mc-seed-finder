"""Exercise confirmation through the CLI with synthetic saved chunks only."""
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest
from zipfile import ZipFile

from regions import chunk, scratch, section, write_regions
from test_server import FAKE

TOOL = Path(__file__).resolve().parents[2] / "tools/stagec/confirm.py"
# Simulate a chunk that was full at flush but incomplete in the final save.
FINAL_SAVE = """
if Path("final").exists():
    shutil.copytree("final", "world/region", dirs_exist_ok=True)
"""


def saved(spawners, vaults, status="minecraft:full"):
    blocks = ["minecraft:trial_spawner"] * spawners + ["minecraft:vault"] * vaults
    blocks.extend(["minecraft:air"] * (4096 - len(blocks)))
    return 2, chunk([section(-4, blocks)], status)


def member(x, z, spawners, vaults, complete=True):
    return {"x": x, "z": z, "complete": complete,
            "counts": {"trial_spawner": spawners, "vault": vaults}}


class ConfirmTests(unittest.TestCase):
    def setUp(self):
        tmp = scratch()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.worlds = self.root / "worlds"
        java = self.root / "fake-java"
        java.write_text(f"#!{sys.executable} -I\n" + FAKE + FINAL_SAVE)
        java.chmod(0o755)
        self.jar = self.root / "fallback" / "server.jar"
        self.jar.parent.mkdir()
        with ZipFile(self.jar, "w") as jar:
            jar.writestr("version.json", '{"id":"1.21.4"}')

    def confirm(self, lines, *args, code=0):
        path = self.root / "matches.jsonl"
        with path.open("wb") as stream:
            for row in lines:
                stream.write(row if isinstance(row, bytes) else (json.dumps(row) + "\n").encode())
        result = subprocess.run(
            [sys.executable, "-I", TOOL, "--java", "./fake-java", "--jar", self.jar,
             "--worlds", self.worlds, "--matches", path, "--timeout", "3", *args],
            env={"PATH": str(self.root) + os.pathsep + os.defpath},
            cwd=self.root, text=True, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, code, result.stderr)
        self.assertNotIn("Traceback", result.stderr)
        if code:
            self.assertIn("confirm:", result.stderr)
        return result

    def test_confirm_locate_batch(self):
        world = self.worlds / "0"
        empty = (2, chunk())
        chunks = {(x, z): empty for z in range(-172, -156)
                  for start in (-192, -161, -130) for x in range(start, start + 16)}
        chunks[-184, -164] = saved(23, 27)
        chunks[-153, -164] = saved(16, 30)
        chunks[-122, -164] = saved(0, 4)
        write_regions(world / "partial", chunks)
        lines = [
            {"condition": 0, "members": [[-2944, -2624], [-2448, -2624]],
             "center": [-2696.0, -2624.0], "radius": 248.0, "unverified": ["jigsaw"]},
            {"condition": "next", "members": [[-1952, -2624]], "unverified": ["biome", "jigsaw"]},
        ]
        result = self.confirm(lines, "--seed", "0", "--accept-eula")
        first, second = map(json.loads, result.stdout.splitlines())
        self.assertEqual(list(first), ["condition", "members", "center", "radius", "stagec"])
        self.assertEqual(first.pop("stagec"), {
            "version": "1.21.4", "box": 256, "y": [-64, 40],
            "members": [member(-2944, -2624, 23, 27), member(-2448, -2624, 16, 30)],
            "total": {"trial_spawner": 39, "vault": 57}})
        del lines[0]["unverified"]
        self.assertEqual(first, lines[0])
        self.assertEqual(second["unverified"], ["biome"])
        self.assertEqual(second["stagec"]["members"], [member(-1952, -2624, 0, 4)])
        self.assertEqual(second["stagec"]["total"], {"trial_spawner": 0, "vault": 4})
        commands = (world / "commands").read_text().splitlines()
        self.assertEqual(commands.count("stop"), 1)
        self.assertIn("forceload add -3072 -2752 -2817 -2497", commands)
        self.assertRegex(result.stderr, r"^confirm: seed 0, 3 windows, 768 chunks, \d+\.\d+ s\n$")

    def test_confirm_top(self):
        write_regions(self.worlds / "7/partial", {(0, 0): saved(1, 2)})
        first = {"seed": 7, "members": [[8, 8]]}
        result = self.confirm([first, {"seed": 8}, b"\xff"], "--top", "1", "--box", "16",
                              "--accept-eula", "--seed", "7")
        self.assertEqual(json.loads(result.stdout)["stagec"]["members"], [member(8, 8, 1, 2)])
        self.assertFalse((self.worlds / "8").exists())

    def test_confirm_box_and_height(self):
        world = self.worlds / "11"
        blocks = ["minecraft:vault"] * 4096
        write_regions(world / "partial", {(0, 0): (2, chunk([section(0, blocks)]))})
        row = {"seed": 11, "members": [[8, 8]]}
        result = self.confirm([row], "--java", "fake-java", "--xmx", "2G", "--accept-eula",
                              "--box", "3", "--ymin", "5", "--ymax", "6")
        self.assertEqual(json.loads(result.stdout)["stagec"]["members"], [member(8, 8, 0, 18)])
        self.assertIn("forceload add 7 7 9 9", (world / "commands").read_text().splitlines())
        self.assertEqual(json.loads((world / "args").read_text())[0], "-Xmx2G")
        (world / "server.properties").write_text("level-seed=12\n")
        self.assertIn("seed mismatch", self.confirm([row], code=2).stderr)

    def test_confirm_seed_errors(self):
        row = {"members": [[0, 0]]}
        self.assertIn("--seed", self.confirm([row], code=2).stderr)
        self.assertIn("seed", self.confirm([dict(row, seed=4)], "--seed", "3", code=2).stderr)
        self.assertFalse(self.worlds.exists())

    def test_confirm_incomplete(self):
        world = self.worlds / "-3"
        write_regions(world / "partial", {(0, 0): saved(1, 2), (1, 0): saved(2, 0)})
        write_regions(world / "final", {(0, 0): saved(1, 2), (1, 0): saved(2, 0, "minecraft:light")})
        row = {"seed": -3, "members": [[8, 8], [24, 8]], "unverified": ["jigsaw"]}
        result = self.confirm([row], "--accept-eula", "--box", "16")
        line = json.loads(result.stdout)
        self.assertEqual(line["unverified"], ["jigsaw"])
        self.assertEqual(line["stagec"]["members"], [member(8, 8, 1, 2), member(24, 8, 2, 0, False)])

    def test_confirm_missing_members(self):
        rows = [{"seed": 2, "members": [[0, 0]]}, {"seed": 3, "condition": 0}]
        result = self.confirm(rows, "--accept-eula", code=2)
        self.assertIn("line 2", result.stderr)
        self.assertIn("members", result.stderr)
        self.assertEqual(result.stdout, "")
        for line in (b"{broken", b"\xff"):
            self.assertIn("line 2", self.confirm([rows[0], line], code=2).stderr)
        self.assertFalse(self.worlds.exists())

    def test_confirm_search_order(self):
        for seed in (-5, 7):
            write_regions(self.worlds / str(seed) / "partial",
                          {(0, 0): saved(1, abs(seed)), (1, 0): saved(2, 1)})
        self.jar.write_bytes(b"fake jar")
        rows = [
            {"seed": -5, "sisters": "all", "matches": [
                {"members": [[8, 8]], "unverified": ["jigsaw"]},
                {"members": [[24, 8]], "unverified": ["biome", "jigsaw"]}]},
            {"seed": 7, "matches": [{"members": [[8, 8]]}]},
            {"seed": -5, "matches": [{"members": [[24, 8]]}]},
        ]
        args = ("--box", "16", "--blocks", "vault,stone", "--ymin", "-64", "--ymax", "-64")
        result = self.confirm(rows, *args, "--accept-eula")
        lines = list(map(json.loads, result.stdout.splitlines()))
        self.assertEqual([line["seed"] for line in lines], [-5, 7, -5])
        self.assertEqual(lines[0]["sisters"], "all")
        self.assertEqual(lines[0]["matches"], [{"members": [[8, 8]]},
                                              {"members": [[24, 8]], "unverified": ["biome"]}])
        self.assertEqual(lines[0]["stagec"], {
            "version": None, "box": 16, "y": [-64, -64],
            "members": [{"x": x, "z": 8, "complete": True, "counts": {"vault": n, "stone": 0}}
                        for x, n in [(8, 5), (24, 1)]], "total": {"vault": 6, "stone": 0}})
        self.assertEqual([line["stagec"]["total"]["vault"] for line in lines], [6, 7, 1])
        self.assertEqual(len(result.stderr.splitlines()), 2)
        commands = (self.worlds / "-5/commands").read_text().splitlines()
        self.assertEqual(commands.count("stop"), 1)
        again = self.confirm(rows[:1], *args)
        self.assertEqual(json.loads(again.stdout), lines[0])

    def test_confirm_timeout_and_eula(self):
        row = {"members": [[8, 8]], "seed": 1}
        self.assertIn("EULA", self.confirm([row], code=2).stderr)
        world = self.worlds / "1"
        (world / "hang").touch()
        result = self.confirm([row], "--accept-eula", "--timeout", "0.5", code=3)
        self.assertIn("timeout", result.stderr)
        self.assertEqual((world / "commands").read_text(), "stop\n")

    def test_confirm_invalid_input(self):
        row = {"members": [[8, 8]], "seed": 1}
        for bad in ({"seed": True}, {"seed": 2**63}, {"members": []},
                    {"members": [[1, 2, 3]]}, {"members": [[1, False]]}):
            with self.subTest(bad=bad):
                self.assertIn("line 1", self.confirm([row | bad], code=2).stderr)
        for args in [("--box", "0"), ("--top", "-1"), ("--ymax", "320"),
                     ("--blocks", "vault,"), ("--timeout", "nan"), ("--accept",)]:
            with self.subTest(args=args):
                self.confirm([row], *args, code=2)
        self.assertFalse(self.worlds.exists())
