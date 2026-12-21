"""Check the GLB index stream on either side of the unsigned-short limit."""

import struct
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

import numpy as np
from landmark_colours import parse_glb
from landmark_finishes import CLAY, METAL, PLASTER, STONE, WOOD, ambient, family
from landmark_geometry import Building
from PIL import Image


class LandmarkIndices(unittest.TestCase):
    def test_index_width_and_values(self):
        for count, component, fmt in [(65535, 5123, "<3H"), (65536, 5125, "<3I")]:
            with self.subTest(count=count), tempfile.TemporaryDirectory() as folder:
                mesh = Building(SimpleNamespace(image=Image.new("RGB", (1, 1)), tiles={}))
                mesh.vertices = [(i * 0.001, 0, 0, 0, 1, 0, 0, 0) for i in range(count)]
                mesh.indices = [0, 1, count - 1]
                path = Path(folder) / "indices.glb"
                mesh.save(path, "index fixture", "")
                doc, data = parse_glb(path.read_bytes())
                primitive = doc["meshes"][0]["primitives"][0]
                accessor = doc["accessors"][primitive["indices"]]
                view = doc["bufferViews"][accessor["bufferView"]]
                self.assertEqual(accessor["componentType"], component)
                self.assertEqual(struct.unpack_from(fmt, data, view["byteOffset"]), tuple(mesh.indices))

                stream = doc["bufferViews"][doc["meshes"][0]["extras"]["finishView"]]
                self.assertEqual(stream["byteLength"], count)
                self.assertEqual(stream["byteOffset"] % 4, 0)


class LandmarkFinishes(unittest.TestCase):
    def test_surface_selection(self):
        self.assertEqual(family("portal-stone", 47), STONE)
        self.assertEqual(family("oak", 143), WOOD)
        self.assertEqual(family("bronze", 47), METAL)
        self.assertEqual(family("round-ended-clay", 191), CLAY)
        self.assertEqual(family("barrel-clay", 191), CLAY)
        self.assertEqual(family("opuka-stone", 255), STONE)
        self.assertEqual(family("petrin-boards", 191), WOOD)
        self.assertEqual(family("incised-limewash", 191), PLASTER)
        self.assertEqual(family("limewash", 191), 0)
        self.assertEqual(family("incised-limewash", 127), 0)
        self.assertEqual(family("boards", 191), 0)
        self.assertEqual(family("clay", 191), 0)
        self.assertEqual(family("stone", 255), 0)
        self.assertEqual(family("opuka-stone", 191), 0)
        for key, width in [
            ("entry-glass", 95),
            ("entrance-sign", 479),
            ("glass", 47),
            ("weathered-ashlar", 191),
        ]:
            self.assertEqual(family(key, width), 0)

    def test_occlusion_only_on_the_side_facing_the_overhang(self):
        p = np.array([[0, 0, 0], [0, 0, 0], [-1, -1, 0.16], [1, -1, 0.16], [0, 1, 0.16]])
        n = np.array([[0, 0, 1], [0, 0, -1]] + [[0, 0, 1]] * 3)
        shade = ambient(p, n, np.array([[2, 3, 4]]))
        self.assertGreater(shade[0], 8)
        self.assertEqual(shade[1], 0)
