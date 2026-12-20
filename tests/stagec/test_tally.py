import json
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from pathlib import Path

from regions import chunk, scratch, section, write_regions

TOOL = Path(__file__).resolve().parents[2] / "tools/stagec/tally.py"
AIR = "minecraft:air"
STONE = "minecraft:stone"
CALCITE = "minecraft:calcite"


class TallyTests(unittest.TestCase):
    def setUp(self):
        tmp = scratch()
        self.addCleanup(tmp.cleanup)
        self.region = Path(tmp.name)
        self.windows = self.region / "windows.jsonl"

    def tally(self, windows, *args, code=0):
        self.windows.write_text("".join(json.dumps(w) + "\n" for w in windows))
        proc = subprocess.run(
            [sys.executable, "-I", TOOL, "--region", self.region, "--windows", self.windows, *args],
            capture_output=True, text=True, timeout=10)
        self.assertEqual(proc.returncode, code, proc.stderr)
        self.assertNotIn("Traceback", proc.stderr)
        if code:
            self.assertTrue(proc.stderr.strip())
            self.assertIn("tally:", proc.stderr)
            return proc.stderr
        return [json.loads(line) for line in proc.stdout.splitlines()]

    def test_counts_synthetic_region(self):
        chunks = {}
        blocks = {}
        for cx, compression in enumerate([2, 1]):
            sections = []
            for y, n in [(-4, 1), (-3, 5), (-2, 17), (-1, 16)]:
                values = [f"minecraft:block_{(i * 7 + i // 16 + cx) % n}" for i in range(4096)]
                sections.append(section(y, values))
                for i, name in enumerate(values):
                    blocks[cx * 16 + i % 16, y * 16 + i // 256, i // 16 % 16] = name
            chunks[cx, 0] = compression, chunk(sections)
        write_regions(self.region, chunks)
        windows = [dict(x=8, z=0, size=16, score=7), dict(x=15, z=4, size=3),
                   dict(x=0, z=0, size=16)]
        rows = self.tally(windows, "--ymin", "-62", "--ymax", "-2")
        self.assertEqual(len(rows), len(windows))
        for window, row in zip(windows, rows):
            x, z, size = window["x"], window["z"], window["size"]
            columns = [(a, b) for a in range(x, x + size) for b in range(z, z + size)]
            expected = Counter(blocks[a, y, b] for a, b in columns for y in range(-62, -1))
            surface = Counter(blocks[a, -2, b] for a, b in columns)
            self.assertEqual(row, dict(x=x, z=z, size=size, complete=True,
                                       counts=expected, surface=surface))
            self.assertEqual(list(row["counts"]), sorted(expected))
            self.assertEqual(list(row["surface"]), sorted(surface))

    def test_surface_and_air(self):
        low = [AIR] * 4096
        low[3840] = CALCITE
        low[3841] = STONE
        high = ["minecraft:cave_air"] * 4096
        high[1] = "minecraft:water"
        high[256] = "minecraft:void_air"
        high[512] = STONE  # outside the requested range
        data = chunk([section(0, high), section(-1, low)])
        write_regions(self.region, {(-1, -1): (3, data)})
        row, = self.tally([dict(x=-16, z=-16, size=2)], "--ymin", "-1", "--ymax", "1")
        self.assertEqual(row["surface"], {CALCITE: 1, "minecraft:water": 1})
        self.assertEqual(row["counts"], {CALCITE: 1, STONE: 1, AIR: 2, "minecraft:water": 1,
                                         "minecraft:void_air": 1, "minecraft:cave_air": 6})

    def test_missing_and_partial(self):
        solid = [section(-4, [STONE] * 4096)]
        write_regions(self.region, {(0, 0): (2, chunk(solid)),
                                    (2, 0): (2, chunk(solid, "minecraft:noise"))})
        rows = self.tally([dict(x=x, z=0, size=2) for x in [15, 32, 512]], "--ymax", "-64")
        self.assertEqual([row["complete"] for row in rows], [False] * 3)
        self.assertEqual([row["counts"] for row in rows], [{STONE: 2}, {STONE: 4}, {}])

    def test_bad_compression(self):
        write_regions(self.region, {(0, 0): (4, chunk())})
        error = self.tally([dict(x=0, z=0, size=1)], code=2)
        self.assertEqual(error, f"tally: unsupported compression 4 in {self.region / 'r.0.0.mca'}\n")

    def test_system_temp_directory(self):
        self.assertEqual(self.region.parent, Path(tempfile.gettempdir()))

    def test_external_chunks(self):
        data = chunk([section(19, [CALCITE] * 4096)])
        write_regions(self.region, {(-33, 35): (129, data), (-32, 35): (130, data),
                                    (-31, 35): (131, data)})
        windows = [dict(x=x, z=560, size=1) for x in (-528, -512, -496)]
        rows = self.tally(windows, "--ymin", "319", "--ymax", "319")
        self.assertEqual(rows, [dict(w, complete=True, counts={CALCITE: 1},
                                     surface={CALCITE: 1}) for w in windows])

    def test_missing_external_chunk(self):
        write_regions(self.region, {(-33, 35): (130, None)})
        error = self.tally([dict(x=-528, z=560, size=1)], code=2)
        self.assertEqual(error, f"tally: missing external chunk {self.region / 'c.-33.35.mcc'}\n")

    def test_y_range(self):
        for lo, hi in [(-65, 0), (0, 320), (1, 0), (-66, -65), (320, 321)]:
            with self.subTest(lo=lo, hi=hi):
                error = self.tally([dict(x=0, z=0, size=1)], "--ymin", str(lo),
                                   "--ymax", str(hi), code=2)
                self.assertEqual(error, "tally: y range must be within -64..319\n")

    def test_sparse_sections(self):
        solid = [section(-4, [STONE] * 4096)]
        write_regions(self.region, {(0, 0): (2, chunk(solid)),
                                    (1, 0): (2, chunk(solid, "minecraft:noise"))})
        full, partial = self.tally([dict(x=x, z=0, size=1) for x in [0, 16]])
        self.assertEqual(full["counts"], {STONE: 16, AIR: 368})
        self.assertEqual(partial["counts"], {STONE: 16})
        self.assertFalse(partial["complete"])

    def test_invalid_input(self):
        window = dict(x=0, z=0, size=1)
        self.tally([dict(window, size=0)], code=2)
        self.tally([window], "--ymin", "4", "--ymax", "2", code=2)
        write_regions(self.region, {(0, 0): (2, chunk()[:-1])})
        self.tally([window], code=2)
