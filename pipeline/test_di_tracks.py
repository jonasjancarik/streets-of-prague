import unittest
from unittest.mock import patch

import numpy as np
from shapely import LineString, STRtree

from di_tracks import TO_JTSK, TO_WGS, align_tram_bends, key, match, moved
from tram_curves import smooth, spans


class MatchTest(unittest.TestCase):
    # Two surveyed tracks 3 m apart along x, at y = 0 and y = 3.
    AXES = [np.array([[0.0, 0.0], [100.0, 0.0]]), np.array([[0.0, 3.0], [100.0, 3.0]])]

    def test_moves_onto_its_own_axis(self):
        # OSM's track at y = 0.4 moves onto the axis at y = 0.
        nodes = {1: (10.0, 0.4), 2: (20.0, 0.4)}
        got = match(nodes, [[1, 2]], self.AXES)
        self.assertAlmostEqual(got[1][1], 0.0)

    def test_drawn_towards_its_neighbour_keeps_its_own_axis(self):
        # Track A drawn 2 m off towards B: B's axis is nearer to it, but nearer still to
        # B's own line, so A goes to its own axis.
        nodes = {1: (10.0, 2.0), 2: (20.0, 2.0), 3: (10.0, 3.1), 4: (20.0, 3.1)}
        got = match(nodes, [[1, 2], [3, 4]], self.AXES)
        self.assertAlmostEqual(got[1][1], 0.0)
        self.assertAlmostEqual(got[3][1], 3.0)

    def test_crossing_axis_is_not_taken(self):
        # A surveyed axis across the track (another line at a crossing) is left alone.
        nodes = {1: (50.0, 10.0), 2: (50.0, 20.0)}
        got = match(nodes, [[1, 2]], [np.array([[0.0, 11.0], [100.0, 11.0]])])
        self.assertNotIn(1, got)

    def test_far_track_stays(self):
        nodes = {1: (10.0, 8.0), 2: (20.0, 8.0)}
        self.assertEqual(match(nodes, [[1, 2]], self.AXES), {})


class TramBendTest(unittest.TestCase):
    def test_andel_across_way_ends_in_either_direction(self):
        # Nádražní at Anděl. The node common to two ways moved 1.91 m sideways.
        nodes = {1: (-4405.7819, 1388.7344), 2: (-4405.2268, 1384.7853),
                 3: (-4404.8496, 1382.0710)}
        for ways in ([[1, 2], [2, 3]], [[3, 2], [2, 1]]):
            moves = {2: (-4407.1306, 1384.6575), 3: (-4404.9000, 1382.1727)}
            align_tram_bends(nodes, ways, moves)
            self.assertNotIn(1, moves)
            self.assertAlmostEqual(moves[2][0], -4405.257, places=3)
            self.assertAlmostEqual(moves[2][1], 1384.846, places=3)
            self.assertEqual(moves[3], (-4404.9000, 1382.1727))

    def test_line_9_to_jindrisska_runs_forward_after_rounding(self):
        # OSM way 477083005. The first six centimetres at the join used to
        # run back towards Hlavní nádraží. Compare both consumers of the fit.
        nodes = dict(enumerate([(-2381.6581, 2906.1594), (-2384.1777, 2905.2040),
                                (-2393.0034, 2902.3493), (-2397.2838, 2900.9163)]))
        moves = dict(enumerate([(-2382.0521, 2907.2866), (-2382.0156, 2907.3392),
                                (-2393.3479, 2903.3354), (-2397.2359, 2901.3315)]))
        align_tram_bends(nodes, [list(nodes)], moves)
        points = [moves[n] for n in nodes]
        survey = STRtree([])
        route = [points[0]]
        for mid, end in zip(spans(points, survey), points[1:]):
            route.extend(mid)
            route.append(end)
        rails = smooth(LineString(points), survey)
        self.assertEqual(list(rails.coords), route)
        x = [round(p[0], 2) for p in route]
        self.assertEqual(x[:2], [-2382.05, -2384.56])
        self.assertTrue(all(b < a for a, b in zip(x, x[1:])))

    def test_short_final_segment_stays_forward(self):
        # A survey match 2 cm beyond the next point left a 176 degree reversal.
        nodes = {1: (-2029.8731, 3450.1998), 2: (-2025.8580, 3451.4885),
                 3: (-2024.0402, 3452.0662)}
        moves = {1: (-2029.8278, 3450.0132), 2: (-2024.0117, 3452.0607),
                 3: (-2024.0331, 3452.0514)}
        align_tram_bends(nodes, [[1, 2, 3]], moves)
        self.assertTrue(moves[1][0] < moves[2][0] < moves[3][0] - 1.7)
        self.assertTrue(moves[1][1] < moves[2][1] < moves[3][1])

    def test_only_interpolate_an_unmatched_node_between_two_matches(self):
        nodes = {1: (0, 0), 2: (2, .15), 3: (4, 0)}
        moves = {1: (0, 2)}
        align_tram_bends(nodes, [[1, 2, 3]], moves)
        self.assertNotIn(2, moves)
        moves[3] = (4, 2)
        align_tram_bends(nodes, [[1, 2, 3]], moves)
        self.assertEqual(moves[2], (2, 2.15))

    def test_keep_switches_and_original_sharp_bends(self):
        nodes = {1: (0, 0), 2: (2, 0), 3: (4, 0), 4: (2, 2)}
        for ways in ([[1, 2, 3], [2, 4]], [[1, 2, 4]], [[1, 2], [2, 3], [2, 5]]):
            moves = {2: (2, 1.5)}
            align_tram_bends(nodes, ways, moves)
            self.assertEqual(moves, {2: (2, 1.5)})

    def test_do_not_move_the_bend_to_the_next_node(self):
        nodes = {0: (-2, 1.7), 1: (0, 0), 2: (2, 0), 3: (4, 0)}
        moves = {2: (2, -2)}
        align_tram_bends(nodes, [[0, 1, 2, 3]], moves)
        self.assertEqual(moves[2], (2, -.5))

    def test_only_trams_get_the_continuity_check(self):
        def xy(x, y):
            return (-743000 + x, -1045000 + y)

        nodes = {i: TO_WGS.transform(*xy(2 * i, 0)) for i in range(3)}
        lines = [np.array([xy(x - .1, y), xy(x + .1, y)]) for x, y in ((0, 0), (2, 1), (4, 0))]
        for kind, shift in (("tram", 0), ("rail", 1), ("funicular", 1)):
            ways = {0: ({"railway": kind}, [0, 1, 2])}
            with (patch("di_tracks.local", return_value=[None]),
                  patch("di_tracks.axes", return_value={kind: lines})):
                out = moved(nodes, ways)
            x, y = TO_JTSK.transform(*out[key(*nodes[1])])
            self.assertAlmostEqual(x, xy(2, shift)[0], delta=.01)
            self.assertAlmostEqual(y, xy(2, shift)[1], delta=.01)


if __name__ == "__main__":
    unittest.main()
