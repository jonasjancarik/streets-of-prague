import unittest

from shapely import LineString, STRtree

from tram_curves import TOLERANCE, smooth, spans


class TramCurveTest(unittest.TestCase):
    def test_surveyed_arc_in_both_directions(self):
        arc = LineString([(0, 0), (1, .2), (2, .35), (3, .4), (4, .35), (5, .2), (6, 0)])
        tree = STRtree([arc, LineString([(0, 3), (6, 3)])])
        chord = LineString([(0, 0), (6, 0)])
        curve = smooth(chord, tree)
        self.assertLessEqual(curve.hausdorff_distance(arc), TOLERANCE)
        self.assertEqual(list(curve.coords), list(smooth(chord.reverse(), tree).coords)[::-1])

    def test_ambiguous_switch_stays_on_its_way(self):
        tree = STRtree([LineString([(0, 0), (2, y), (4, 0)]) for y in [-.3, .3]])
        self.assertEqual(list(spans([(0, 0), (4, 0)], tree)), [[]])

    def test_survey_spur_cannot_fold_the_rail_back(self):
        tree = STRtree([LineString([(0, 0), (2, 0), (1.95, .04), (4, 0)])])
        self.assertEqual(list(spans([(0, 0), (4, 0)], tree)), [[]])

    def test_straights_and_short_edges(self):
        points = [(0, 0), (10, 0), (10, 0), (10.4, 0), (25, 0)]
        self.assertEqual(list(spans(points, STRtree([]))), [[], [], [], []])

    def test_fallback_keeps_the_junction_and_rounds_the_bend(self):
        a, b, c = (0, 0), (5, 0), (10, 2)
        pts = list(smooth(LineString([a, b, c]), STRtree([])).coords)
        self.assertEqual((pts[0], pts[-1]), (a, c))
        i = pts.index(b)
        self.assertGreater(i, 1)
        self.assertLess(i, len(pts) - 2)
        self.assertLess(pts[i - 1][1], 0)
        self.assertGreater(pts[i + 1][1], 0)
