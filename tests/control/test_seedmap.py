from pathlib import Path
import sys
import unittest
import zlib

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

    def test_afk_points_pair_each_rule_with_its_layer(self):
        row = {"afks": {"witch": [-1824, 47, 304], "slime": [8, 70, -16], "monument": [10, 20, 30]}}
        self.assertEqual(seedmap.afk_points(row),
                         {"hut": (-1824, 304), "slime": (8, -16), "monument": (10, 30)})
        self.assertEqual(seedmap.afk_points({"afks": {"witch": [1, 2, 3], "hut": [4, 5, 6]}}), {"hut": (1, 3)})

    def test_afk_points_skip_unknown_rules_and_old_rows(self):
        self.assertEqual(seedmap.afk_points({"seed": 7}), {})
        self.assertEqual(seedmap.afk_points({"afks": None}), {})
        # trial and low Y hits have no layer; a point without all three coordinates is no engine point
        self.assertEqual(seedmap.afk_points({"afks": {"trial": [1, 2, 3], "witch": [1, 2], "slime": None}}), {})

    def test_view_centre_follows_the_dimension(self):
        self.assertEqual(seedmap.convert_centre((-500, -700), "nether"), (-63, -88))
        self.assertEqual(seedmap.convert_centre((-63, -88), "overworld"), (-504, -704))
        self.assertEqual(seedmap.convert_centre((800, 16), "nether"), (100, 2))

    def test_command_adds_layer_dimension_and_afk_args(self):
        args = seedmap.command("engine", "1.21.4", 1, (0, 0), (64, 64), 16, "m.png",
                               layers=("slime", "hut"), afk={"slime": (-8, 12), "hut": (3, 4)})
        self.assertEqual(args[args.index("--layers"):],
                         ["--layers", "slime,hut", "--afk", "hut:3,4", "--afk", "slime:-8,12", "--no-huts"])
        none = seedmap.command("engine", "1.21.4", 1, (0, 0), (64, 64), 16, "m.png", afk={})
        self.assertNotIn("--afk", none)
        nether = seedmap.command("engine", "1.21.4", 1, (0, 0), (64, 64), 16, "m.png",
                                 layers=("fortress",), dimension="nether")
        self.assertEqual(nether[nether.index("--layers"):],
                         ["--layers", "fortress", "--dimension", "nether", "--no-huts"])
        plain = seedmap.command("engine", "1.21.4", 1, (0, 0), (64, 64), 16, "m.png", dimension="overworld")
        self.assertNotIn("--dimension", plain)

    def test_rects_in_pixels(self):
        centre, size = (0, 0), (64, 64)  # scale 16: origin (-512, -512)
        self.assertEqual(seedmap.chunk_rect(0, 0, centre, size, 16), (32, 32, 33, 33))
        self.assertEqual(seedmap.chunk_rect(-1, 2, centre, size, 4), (28, 40, 32, 44))
        # engine boxes have inclusive maxima: a 58-block monument spans 58 blocks
        self.assertEqual(seedmap.box_rect([-29, 60, -29, 28, 90, 28], centre, size, 1), (3, 3, 61, 61))
        self.assertEqual(seedmap.box_rect([0, 0, 0, 15, 5, 15], centre, size, 16), (32, 32, 33, 33))
        self.assertEqual(seedmap.circle_box(0, 0, 128, centre, size, 16), (24, 24, 40, 40))
        self.assertEqual(seedmap.circle_box(0, 0, 24, centre, size, 16), (30.5, 30.5, 33.5, 33.5))

    def test_fortress_groups_are_ordered_with_zh_labels(self):
        self.assertEqual(seedmap.FORTRESS_GROUPS,
                         [("crossroads", "十字路口"), ("bridge", "橋"), ("spawner", "烈焰人生怪磚"),
                          ("wart", "地獄疙瘩"), ("corridor", "走廊")])

    def test_hidden_layers_names_null_data_only(self):
        out = {"slime": {"chunks": None, "afk": {}}, "monuments": [], "monument_afk": None}
        self.assertEqual(seedmap.hidden_layers(out, ("hut", "slime", "monument")), ["史萊姆區塊"])
        out["monuments"] = None
        self.assertEqual(seedmap.hidden_layers(out, ("hut", "slime", "monument")), ["史萊姆區塊", "海底神殿"])
        self.assertEqual(seedmap.hidden_layers({"fortress": None}, ("fortress",)), ["地獄堡壘"])
        self.assertEqual(seedmap.hidden_layers({"fortress": []}, ("fortress",)), [])
        self.assertEqual(seedmap.hidden_layers(out, ()), [])

    def test_slime_png_fills_chunk_pixels_with_alpha(self):
        data = seedmap.slime_png([(0, 0), (-1, 2), (500, 500)], (0, 0), (64, 64), 16)
        pos, chunks = 8, {}
        while pos < len(data):
            n = int.from_bytes(data[pos:pos+4], "big")
            chunks[data[pos+4:pos+8]] = data[pos+8:pos+8+n]
            pos += 12+n
        self.assertEqual(chunks[b"IHDR"][:8], (64).to_bytes(4, "big")*2)
        raw = zlib.decompress(chunks[b"IDAT"])
        row = lambda y: raw[y*(64*4+1)+1:(y+1)*(64*4+1)]
        self.assertEqual(row(32)[32*4:33*4], bytes((61, 220, 95, 110)))
        self.assertEqual(row(32)[31*4:32*4], bytes(4))
        self.assertEqual(row(34)[31*4:32*4], bytes((61, 220, 95, 110)))  # chunk (-1, 2)
        self.assertEqual(sum(1 for y in range(64) for i in range(64) if row(y)[i*4+3]), 2)


if __name__ == "__main__":
    unittest.main()
