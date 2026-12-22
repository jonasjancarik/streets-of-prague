"""The survey lists many trees several times; the map gets each of them once."""

import contextlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import numpy as np
from pyproj import Transformer

import ipr_trees

METRE = 1 / 111200  # of latitude, in degrees


class TreeCopiesTest(unittest.TestCase):
    def distinct(self, rows):
        return ipr_trees.distinct(np.array(rows, dtype=float).reshape(-1, 3)).tolist()

    def test_exact_copies_become_one_tree(self):
        tree, other = [14.4921816, 50.1231831, 0], [14.4921608, 50.1232367, 1]
        self.assertEqual(self.distinct([tree, other, tree, tree, other, tree, tree]), [tree, other])
        self.assertEqual(self.distinct([]), [])
        self.assertEqual(self.distinct([tree]), [tree])

    def test_a_tree_surveyed_again_close_by_goes_and_a_neighbour_stays(self):
        a = [14.4, 50.08, 0]
        again, neighbour = [14.4, 50.08 + 0.5 * METRE, 0], [14.4, 50.08 + 0.9 * METRE, 0]
        self.assertEqual(self.distinct([a, again, neighbour]), [a, neighbour])

    def test_a_chain_of_near_trees_is_not_swallowed_by_its_first(self):
        chain = [[14.4, 50.08 + k * 0.45 * METRE, 0] for k in range(3)]
        self.assertEqual(self.distinct(chain), [chain[0], chain[2]])

    def test_a_known_kind_survives_from_any_copy(self):
        self.assertEqual(self.distinct([[14.4, 50.08, 0], [14.4, 50.08, 1], [14.4, 50.08, 2]]), [[14.4, 50.08, 1]])
        self.assertEqual(self.distinct([[14.4, 50.08, 2], [14.4, 50.08, 0]]), [[14.4, 50.08, 2]])

    def test_merge_gives_a_repeated_tree_once(self):
        tf = Transformer.from_crs("EPSG:4326", "+proj=tmerc +lat_0=50.08 +lon_0=14.4 +ellps=WGS84 +units=m", always_xy=True)
        rows = [[14.4, 50.08, 0]] * 5 + [[14.4002, 50.08, 1]] * 2
        with patch.object(ipr_trees, "_table", None), patch.object(ipr_trees, "download", lambda: rows):
            merged = ipr_trees.merge([[50.0, 0.0], [0.5, 0.0, 2]], (14.39, 50.07, 14.41, 50.09), tf)
        self.assertEqual(merged, [[50.0, 0.0], [0.0, 0.0, 2], [14.3, 0.0, 1]])


class BuiltTilesTest(unittest.TestCase):
    def setUp(self):
        stack = contextlib.ExitStack()
        self.addCleanup(stack.close)
        self.root = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        (self.root / "map" / "tiles").mkdir(parents=True)

    def tile(self, name, text):
        (self.root / "map" / "tiles" / name).write_bytes(text.encode())

    def run_on_map(self):
        done = ipr_trees.thin_tiles(self.root / "map", self.root / "out", jobs=1)
        return done, {p.name: p.read_bytes().decode() for p in (self.root / "out" / "tiles").glob("*")}

    def test_only_the_trees_change_and_only_in_tiles_with_copies(self):
        # Numbers as JavaScript writes them (1e-7, 3) must come through untouched.
        head, tail = '{"i":0,"areas":{"wood":[[1e-7,3,"Žižkov"]]},', ',"weirs":[],"last":-0.50}'
        self.tile("0_0.json", head + '"trees":[[1.5,2,0,9.1,3.2],[1.5,2,1,9.1,3.2],[8,2]]' + tail)
        self.tile("1_0.json", head + '"trees":[[100.1,2],[104,2]]' + tail)
        self.tile("2_0.json", head + '"trees":[]' + tail)
        done, out = self.run_on_map()
        self.assertEqual(out, {"0_0.json": head + '"trees":[[1.5,2,1,9.1,3.2],[8,2]]' + tail})
        self.assertEqual((done["trees"], done["copies"], done["kinds"], done["changed"]), (5, 1, 1, ["0_0.json"]))

    def test_moved_trees_are_numbered_again(self):
        # The native survey's list has the same name and refers to trees by their number.
        text = '{"trees":%s,"nativePaint":{},"nativeTerrain":{"repairs":[[7,1.0]],"trees":%s,"fit":{"box":[1]}},"last":2}'
        self.tile("0_0.json", text % ("[[1,1],[1,1],[5,5],[1,1],[9,9]]", "[[1,1.4,1],[2,5.5,5],[4,9.123456789012344,9]]"))
        _, out = self.run_on_map()
        self.assertEqual(out, {"0_0.json": text % ("[[1,1],[5,5],[9,9]]", "[[1,5.5,5],[2,9.123456789012344,9]]")})

    def test_copies_either_side_of_a_tile_edge_become_one(self):
        self.tile("0_0.json", '{"trees":[[249.9,5]]}')
        self.tile("1_0.json", '{"trees":[[250.1,5,1],[260,5]]}')
        _, out = self.run_on_map()
        self.assertEqual({k: json.loads(v)["trees"] for k, v in out.items()},
                         {"0_0.json": [[249.9, 5, 1]], "1_0.json": [[260, 5]]})


if __name__ == "__main__":
    unittest.main()
