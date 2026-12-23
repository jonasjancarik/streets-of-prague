"""A tram line's stops at its ends (build_lines.loop): on the right side of a skip to the
other track and, to the decimetre, where the line's own end is."""

import math
import unittest
from unittest import mock

import build_lines


def angle(line, s):
    """The way the track runs at s, read as the game reads it (src/trams.ts Path.at)."""
    along = 0.0
    for a, b in zip(line["pts"], line["pts"][1:]):
        along += math.dist(a, b)
        if along >= s:
            return math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))
    raise AssertionError(f"{s} is past the end")


class LineEnds(unittest.TestCase):
    def test_stops_at_a_skip_face_along_their_own_track(self):
        for extra in (0.0, 0.03, 0.04, 0.05, 0.06, 0.09):  # (whichever way the length rounds)
            # Out along y = 0 to a stub, across to y = 3.7, back.
            xy = {0: (0.0, 0.0), 1: (50.0, 0.0), 2: (100 + extra, 0.0), 3: (90.0, 3.7), 4: (0.0, 3.7)}
            tags = {"from": "Here", "to": "There"}
            A = (None, tags, [0, 1, 2], [(xy[1], "Middle", None), (xy[2], "There", "B")])
            B = (None, tags, [3, 4], [(xy[3], "There", "A")])
            with mock.patch.object(build_lines, "speed_profile", return_value=[[0, 50]]):
                line = build_lines.loop("6", A, B, ([2, 3], ("jump", 0)), ([4, 0], None), xy, {}, {})
            (turn,), stops = line["turns"], {tuple(s[1:]): s[0] for s in line["stops"]}
            with self.subTest(extra=extra):
                self.assertEqual(stops["There", "B"], turn["at"])
                self.assertEqual(stops["There", "A"], turn["to"])
                self.assertEqual(line["ends"][0], turn["at"])  # (the headsign changes here)
                self.assertAlmostEqual(angle(line, turn["at"]), 0)
                self.assertAlmostEqual(angle(line, turn["to"] + 0.1), 180)


if __name__ == "__main__":
    unittest.main()
