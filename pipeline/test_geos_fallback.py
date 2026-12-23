"""geos_fallback.py: an overlay GEOS gives up on is made again; one that works is untouched."""

import contextlib
import io
import unittest
from unittest import mock

import numpy as np
import shapely
from shapely.geometry import Polygon, box
from shapely.ops import unary_union

import geos_fallback

A, B = box(0, 0, 10, 10), box(5, 5, 15, 15)


def failing(name, times):
    """The plain overlay, failing the first `times` calls."""
    real, left = getattr(shapely, name).plain, [times]

    def make(*args, **kwargs):
        if left[0]:
            left[0] -= 1
            raise shapely.errors.GEOSException("TopologyException: found non-noded intersection")
        return real(*args, **kwargs)
    return make


class Fallback(unittest.TestCase):
    def quiet(self):
        return contextlib.redirect_stderr(io.StringIO())

    def test_what_works_is_as_before(self):
        said = io.StringIO()
        with contextlib.redirect_stderr(said):
            for name in geos_fallback.PAIRS:
                new, old = getattr(shapely, name), getattr(shapely, name).plain
                self.assertEqual(new(A, B).wkb, old(A, B).wkb)
                self.assertTrue(all(shapely.equals_exact(new([A, B], B), old([A, B], B))))
                self.assertEqual(new(A, B, grid_size=1).wkb, old(A, B, grid_size=1).wkb)
            self.assertEqual(unary_union([A, B]).wkb, shapely.union_all.plain([A, B]).wkb)
        self.assertEqual(said.getvalue(), "")

    def test_a_failed_pair_is_made_again(self):
        for name in geos_fallback.PAIRS:
            for times in (1, 2, 4):
                with self.quiet(), mock.patch.object(shapely, name, geos_fallback._pair(name, failing(name, times))):
                    self.assertAlmostEqual(getattr(A, name)(B).area, getattr(shapely, name).plain(A, B).area, 6)

    def test_an_array_and_a_union(self):
        with self.quiet(), mock.patch.object(shapely, "difference", geos_fallback._pair("difference", failing("difference", 2))):
            got = shapely.difference(np.array([A, B], dtype=object), B)
        self.assertEqual([g.area for g in got], [75, 0])
        with self.quiet(), mock.patch.object(shapely, "union_all", geos_fallback._all(failing("union_all", 2))):
            self.assertAlmostEqual(unary_union([A, B]).area, 175, 6)

    def test_it_says_so_and_gives_up_in_the_end(self):
        said = io.StringIO()
        with contextlib.redirect_stderr(said), mock.patch.object(shapely, "union", geos_fallback._pair("union", failing("union", 1))):
            A.union(B)
        self.assertIn("union made again", said.getvalue())
        with mock.patch.object(shapely, "union", geos_fallback._pair("union", failing("union", 99))):
            with self.assertRaises(shapely.errors.GEOSException):
                A.union(B)


if __name__ == "__main__":
    unittest.main()
