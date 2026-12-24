"""The winter timetable leaves out the seasonal ferries: they are kept, and one it has wins."""
import unittest

from build_river import ALL_YEAR, with_seasonal


class Seasonal(unittest.TestCase):
    def test_winter_keeps_them_in_order(self):
        lines = with_seasonal([{"ref": "P2"}, {"ref": "P1"}])
        self.assertEqual([line["ref"] for line in lines], ["P1", "P2", "P4", "P5", "P6"])
        for line in lines[2:]:
            self.assertNotIn(line["ref"], ALL_YEAR)
            self.assertEqual(len(line["mins"]), len(line["stops"]) - 1)

    def test_summer_timetable_wins(self):
        new = {"ref": "P5", "name": "from the timetable"}
        self.assertEqual([line for line in with_seasonal([new]) if line["ref"] == "P5"], [new])


if __name__ == "__main__":
    unittest.main()
