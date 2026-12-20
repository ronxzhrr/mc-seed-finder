from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/"tools/control"))
import seedmap


class SeedMapTest(unittest.TestCase):
    def test_map_command_for_view(self):
        args = seedmap.command("engine", "1.21.4", 123, (100, -200), (640, 480), 16, "map.png", "ids.bin")
        self.assertEqual(args, ["engine", "map", "--version", "1.21.4", "--seed", "123",
                                "--center", "100,-200", "--size", "640x480", "--scale", "16",
                                "--out", "map.png", "--ids", "ids.bin", "--no-huts"])

    def test_map_command_with_huts_and_no_ids(self):
        args = seedmap.command("engine", "1.21.4", 123, (100, -200), (640, 480), 16, "map.png", huts=True)
        self.assertEqual(args, ["engine", "map", "--version", "1.21.4", "--seed", "123",
                                "--center", "100,-200", "--size", "640x480", "--scale", "16",
                                "--out", "map.png"])

    def test_result_reads_one_json_line(self):
        out = '{"path":"m.png","huts":[[1,2]],"biomes":{"6":"swamp"}}\n'
        self.assertEqual(seedmap.parse_result(out),
                         {"path": "m.png", "huts": [[1, 2]], "biomes": {"6": "swamp"}})

    def test_biome_at_reads_row_major_and_stops_at_edges(self):
        ids = bytes([1, 2, 3, 6, 7, 8])  # 3 wide, 2 tall
        self.assertEqual(seedmap.biome_at(ids, 3, 0, 0), 1)
        self.assertEqual(seedmap.biome_at(ids, 3, 2, 0), 3)
        self.assertEqual(seedmap.biome_at(ids, 3, 0, 1), 6)
        self.assertIsNone(seedmap.biome_at(ids, 3, 3, 0))
        self.assertIsNone(seedmap.biome_at(ids, 3, 0, 2))
        self.assertIsNone(seedmap.biome_at(ids, 3, -1, 0))

    def test_legend_lists_most_pixels_first(self):
        ids = bytes([1, 6, 6, 1, 6, 0])
        names = {"0": "ocean", "1": "plains", "6": "swamp"}
        self.assertEqual(seedmap.legend(ids, names),
                         [("swamp", 6, 3), ("plains", 1, 2), ("ocean", 0, 1)])

    def test_pixel_and_block_round_trip(self):
        centre, size, scale = (100, -200), (640, 480), 16
        self.assertEqual(seedmap.to_block(0, 0, centre, size, scale), (-5024, -4048))
        self.assertEqual(seedmap.to_pixel(100, -200, centre, size, scale), (320, 240))

    def test_zoom_steps_stay_in_range(self):
        self.assertEqual(seedmap.zoom(16, -1), 4)
        self.assertEqual(seedmap.zoom(4, -1), 4)
        self.assertEqual(seedmap.zoom(64, 1), 256)
        self.assertEqual(seedmap.zoom(256, 1), 256)

    def test_chosen_rules_give_positions(self):
        chosen = {"hut": {"hit": {"x": 120, "z": -340}},
                  "monument": {"hit": {"center": [800, 96]}},
                  "slime": {"hit": {"x": 5}}}
        rules = {"hut": {}, "monument": {}, "slime": {}}
        self.assertEqual(seedmap.positions(chosen, rules), {"hut": [120, -340], "monument": [800, 96]})

    def test_nether_rules_give_no_position(self):
        chosen = {"fortress": {"hit": {"x": 10, "z": 20}},
                  "disc": {"hit": {"center": [30, 40]}},
                  "hut": {"hit": {"x": 120, "z": -340}}}
        rules = {"fortress": {}, "disc": {"dimension": "nether"}, "hut": {}}
        self.assertEqual(seedmap.positions(chosen, rules), {"hut": [120, -340]})

    def test_overworld_disc_keeps_position(self):
        chosen = {"disc": {"hit": {"center": [30, 40]}}}
        self.assertEqual(seedmap.positions(chosen, {"disc": {"dimension": "overworld"}}),
                         {"disc": [30, 40]})

    def test_old_row_has_no_markers_and_opens_at_origin(self):
        row = {"seed": 7}
        self.assertEqual(seedmap.markers(row), [])
        self.assertEqual(seedmap.centre(row), (0, 0))

    def test_row_opens_on_first_position(self):
        row = {"seed": 123, "positions": {"hut": [120, -340]}}
        self.assertEqual(seedmap.centre(row), (120, -340))
        self.assertEqual(seedmap.markers(row), [("hut", 120, -340)])


if __name__ == "__main__":
    unittest.main()
