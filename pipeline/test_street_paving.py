"""Junction ownership, geometry invariants and already published map compatibility."""
import json
import unittest
import zlib

from shapely import LineString, Point, Polygon, box, union_all

import di_surfaces
import pack_street_paving as bank
import street_paving as paving


META = {"crs": "+proj=tmerc +lat_0=50 +lon_0=14 +k=1 +ellps=WGS84 +units=m"}


def edge(u, v, points, surface, width=8, **more):
    return {"u": u, "v": v, "pts": points, "hw": "residential", "surface": surface, "width": width, **more}


def tile(road, sett, drive, i=0, rails=()):
    return {"i": i, "j": 0, "drive": drive, "rails": rails, "roads": {
        "road": [paving._polygon(p) for p in paving.parts(road)],
        "sett": [paving._polygon(p) for p in paving.parts(sett)],
    }}


def surfaces(t):
    return [union_all([paving.shape(p) for p in t["roads"][k]]) for k in ("road", "sett")]


def fit(tiles, survey=(), repairs=()):
    plan = paving.Paving()
    for t in tiles:
        plan.collect(t["i"], t, t, t.get("sections", []))
    plan.prepare(META, survey, repairs)
    for t in tiles:
        plan.apply(t["i"], t)
    return plan


class StreetPaving(unittest.TestCase):
    def assert_partition(self, footprint, fitted):
        asphalt, stone = fitted
        self.assertTrue(asphalt.is_valid and stone.is_valid)
        self.assertLess(asphalt.intersection(stone).area, .00001)
        self.assertLess(footprint.symmetric_difference(asphalt.union(stone)).area, .0001)

    @staticmethod
    def junction(stone=True):
        # A triangular nose of the side road reaches well into the through road.
        area = box(-50, -6, 50, 6).union(box(-4, 0, 4, 50))
        arm = Polygon([(-4, 6), (0, -4), (4, 6), (4, 50), (-4, 50)])
        through, side = ("sett", "asphalt") if stone else ("asphalt", "sett")
        drive = [edge("a", "j", [(-50, 0), (0, 0)], through, 12),
                 edge("j", "b", [(0, 0), (50, 0)], through, 12),
                 edge("j", "c", [(0, 0), (0, 50)], side)]
        return area, tile(arm if stone else area - arm, area - arm if stone else arm, drive)

    def test_equal_rank_through_street_and_square_cut_beyond_corner(self):
        for stone in (True, False):
            area, t = self.junction(stone)
            fit([t])
            fitted = surfaces(t)
            self.assert_partition(area, fitted)
            self.assertTrue(fitted[int(stone)].contains(Point(0, 4)))
            self.assertTrue(fitted[int(not stone)].contains(Point(0, 15)))
            (x, y, a, b), = t["streetPaving"]["joints"]
            self.assertEqual(y, b)
            self.assertGreaterEqual(y, 6)
            self.assertAlmostEqual(abs(x - a), 8)

    def test_same_cut_and_frame_on_both_sides_of_tile_boundary(self):
        area, t = self.junction()
        a, b = surfaces(t)
        reverse = [edge(e["v"], e["u"], e["pts"][::-1], e["surface"], e["width"]) for e in t["drive"]]
        left, right = [box(i, -20, j, 60) for i, j in [(-50, 0), (0, 50)]]
        west = tile(a.intersection(left), b.intersection(left), t["drive"][:2], 0)
        east = tile(a.intersection(right), b.intersection(right), reverse, 1)
        fit([east, west])
        fit([t])
        split = [union_all(pair) for pair in zip(surfaces(west), surfaces(east))]
        self.assert_partition(area, split)
        self.assertLess(split[1].symmetric_difference(surfaces(t)[1]).area, .0001)
        self.assertEqual(west["streetPaving"]["lay"], east["streetPaving"]["lay"])
        self.assertEqual(west["streetPaving"]["joints"][0][1], east["streetPaving"]["joints"][0][1])
        self.assertEqual(len(west["streetPaving"]["joints"]), 1)

    def test_in_line_change_stays_at_surveyed_station(self):
        area = box(-30, -4, 30, 4)
        old = Polygon([(-30, -4), (0, -4), (3, 0), (0, 4), (-30, 4)])
        t = tile(area - old, old, [edge("a", "j", [(-30, 0), (0, 0)], "sett"),
                                   edge("j", "b", [(0, 0), (30, 0)], "asphalt")])
        fit([t])
        self.assertTrue(surfaces(t)[1].equals(box(-30, -4, 0, 4)))

    def test_long_thin_tips_are_removed_without_losing_real_insets(self):
        area = box(-20, -5, 20, 5)
        half = box(-20, -5, 0, 5)
        for width in (.001, .6, 2.8):
            point = Polygon([(0, -width / 2), (4, 0), (0, width / 2)])
            for stone in (True, False):
                old = half.union(point)
                t = tile(area - old if stone else old, old if stone else area - old, [])
                fit([t])
                self.assert_partition(area, surfaces(t))
                self.assertLess(surfaces(t)[int(stone)].symmetric_difference(half).area, .00001)
                self.assertAlmostEqual(sum(LineString([(x, y), (a, b)]).length
                                           for x, y, a, b in t["streetPaving"]["joints"]), 10.)
        bay = half.union(box(0, -1.1, 5, 1.1))
        t = tile(area - bay, bay, [])
        fit([t])
        self.assertTrue(surfaces(t)[1].equals(bay))

    def test_rounded_wedge_ends_at_a_real_kerb_only(self):
        # On Kampa a few short edges round the apex. A bevel alone would
        # still leave an asphalt stripe running through the fan paving.
        area = box(0, -6, 25, 6)
        rounded = Polygon([(0, 2.4), (1.6, 1.1), (2.5, .5), (10, -2.5), (9.7, -2.7),
                           (8.9, -2.2), (7.7, -1.7), (6.5, -1.3), (5.2, -1), (0, 0)])
        # With another few cm at the tip, the first pass bevels one corner.
        original = Polygon([(0, 2.32), (.78, 1.71), (1.63, 1.16), (2.54, .69), (3.49, .32),
                            (10.65, -2.12), (10.25, -2.38), (9.05, -1.76), (7.85, -1.3),
                            (6.61, -.94), (5.33, -.71), (0, 0)])
        bay = box(0, -5, 4.7, -2.9)
        for wedge in (rounded, original):
            patches = bay.union(wedge)
            for stone in (False, True):
                a, s = (area - patches, patches) if stone else (patches, area - patches)
                t = tile(a, s, [])
                fit([t])
                self.assert_partition(area, surfaces(t))
                self.assertTrue(surfaces(t)[int(stone)].equals(bay))
        # The same two endpoints at a tile clip in a wider road.
        seam = LineString(rounded.exterior.coords[:-1])
        wider = paving.STRtree([area, box(-5, -6, 0, 6)])
        self.assertFalse(list(paving.kerb_wedge(seam, wider)))

    def test_returning_shoulder_removes_only_the_piece_at_the_tip(self):
        # A small jog at the shoulder crosses the closing chord. The line
        # itself stays simple. Leave the little lobe behind the cut alone.
        seam = LineString([(4.9, 1.01), (5, 1), (0, 0), (9, 0), (12, -6)])
        tip, = paving.narrow_tips(seam)
        self.assertTrue(tip.is_valid)
        self.assertTrue(tip.covers(Point(0, 0)))
        self.assertTrue(tip.contains(Point(3, .3)))
        self.assertFalse(tip.intersects(Point(5, 1)))

    def test_isolated_points_merge_but_insets_and_traffic_islands_survive(self):
        area = box(-25, -10, 25, 10)
        refuge = box(-14, -2, -13, -1)
        footprint = area - refuge
        square = box(6, -2, 8, 2)
        large = Polygon([(10, -5), (22, 0), (10, 5)])
        around_refuge = Polygon([(-15, -3), (-9, 0), (-15, 3)]) - refuge
        keep = union_all([square, large, around_refuge])
        # A detached triangle across a map cut. The sharp corner can be
        # either the starting vertex of the closed ring or an interior one.
        patch = Polygon([(4, 0), (-3, -1), (-3, 1)])
        for i in range(3):
            pts = list(patch.exterior.coords)[:-1]
            ring = LineString(pts[i:] + pts[:i+1])
            self.assertTrue(next(paving.narrow_tips(ring)).equals(patch))
        for stone in (False, True):
            island = keep.union(patch)
            a, s = (footprint - island, island) if stone else (island, footprint - island)
            tiles = [tile(a & clip, s & clip, [], i)
                     for i, clip in enumerate((box(-25, -10, 0, 10), box(0, -10, 25, 10)))]
            fit(tiles)
            fitted = [union_all(pair) for pair in zip(*(surfaces(t) for t in tiles))]
            self.assert_partition(footprint, fitted)
            self.assertTrue(fitted[int(stone)].equals(keep))

    def test_short_point_at_a_kerb_is_removed(self):
        area = box(-10, -3, 10, 3)
        half = box(-10, -3, 0, 3)
        point = Polygon([(0, 2.45), (.6, 2.8), (0, 3)])
        t = tile(area - half - point, half.union(point), [])
        fit([t])
        self.assert_partition(area, surfaces(t))
        self.assertLess(surfaces(t)[1].symmetric_difference(half).area, .01)

    def test_adjacent_points_and_short_shoulders(self):
        # Trimming just the outer point on Bratří Čapků exposes a second
        # point. On Terezínská the short shoulder disappears at 25 cm.
        cases = [
            (box(-10, -2.16, 4, 4), Point(-1, .45),
             [(-.96, -2.16), (-1.59, -.47), (-.56, .56), (0, 0), (.62, .61),
              (-2.90, .78), (-2.88, 1.21), (-10, .48), (-10, -2.16)]),
            (box(-5, -8, 3.3, 7.31), Point(-.38, -.29),
             [(3.3, -6.13), (-1.73, -6.82), (-1.49, -4.41), (-.36, -.66), (0, 0),
              (-.81, -.16), (-2.68, 7.31), (-5, 7.31), (-5, -8), (3.3, -8)]),
        ]
        for area, tip, points in cases:
            old = Polygon(points)
            self.assertTrue(old.contains(tip))
            t = tile(area - old, old, [])
            fit([t])
            self.assert_partition(area, surfaces(t))
            a, s = surfaces(t)
            self.assertTrue(a.contains(tip))
            self.assertTrue(s.contains(Point(-2.7, .1)))

    def test_broad_point_is_bevelled_without_cutting_the_whole_lane(self):
        area = box(-25, -12, 25, 12)
        half = box(-25, -12, 0, 12)
        old = half.union(Polygon([(0, -4), (8, 0), (0, 4)]))
        t = tile(area - old, old, [])
        fit([t])
        a, s = surfaces(t)
        self.assert_partition(area, (a, s))
        self.assertTrue(a.contains(Point(7.7, 0)))
        self.assertTrue(s.contains(Point(3, 0)))
        self.assertTrue(s.covers(half))

    def test_second_cut_stays_inside_a_bowed_kerb(self):
        # The chord between the two shoulders clips the pavement. Move
        # it back a stone rather than filling the bite out of the street.
        notch = Polygon([(0, -1), (.15, 0), (0, 1)])
        area = box(0, -5, 12, 5) - notch
        patch = Polygon([(0, -1), (3, 0), (0, 1)]) - notch
        t = tile(patch, area - patch, [])
        fit([t])
        a, s = surfaces(t)
        self.assert_partition(area, (a, s))
        self.assertTrue(s.contains(Point(2.8, 0)))
        self.assertTrue(a.contains(Point(.19, 0)))
        self.assertFalse(a.union(s).contains(Point(.1, 0)))

    def test_stone_side_street_can_turn_only_at_a_full_width_course(self):
        area, t = self.junction()
        t["roads"] = {"road": [], "sett": [paving._polygon(area)]}
        t["drive"][-1]["surface"] = "sett"
        fit([t])
        self.assert_partition(area, surfaces(t))
        a, b = [paving.shape(p) for p in t["roads"]["sett"]]
        self.assertAlmostEqual(a.boundary.intersection(b.boundary).length, 8)
        self.assertEqual(sorted(angle % 180 for angle in t["streetPaving"]["lay"]), [0, 90])
        self.assertEqual(t["streetPaving"]["joints"], [])

    def test_crossing_on_a_divided_street_uses_its_mapped_stone_links(self):
        area = box(-50, -8, 50, 8).union(box(-5, -50, 5, 50))
        middle = box(-3, -3, 3, 3)
        drive = [edge("a", "s", [(0, -50), (0, -3)], "asphalt", 10),
                 edge("s", "n", [(0, -3), (0, 3)], "sett", 10),
                 edge("n", "b", [(0, 3), (0, 50)], "asphalt", 10)]
        for node, y in (("s", -3), ("n", 3)):
            drive.extend([edge(node, node+side, [(0, y), (x, y)], "asphalt", 8)
                          for side, x in (("w", -50), ("e", 50))])
        t = tile(area - middle, middle, drive, rails=[{"kind": "tram", "pts": [(-50, 0), (50, 0)]}])
        fit([t])
        a, s = surfaces(t)
        self.assert_partition(area, (a, s))
        self.assertTrue(s.covers(box(-4.9, -7.9, 4.9, 7.9)))
        self.assertTrue(a.contains(Point(40, 0)))

    def test_deck_clearance_does_not_restore_removed_stones(self):
        area = box(-20, -4, 20, 4)
        t = tile(Polygon(), area, [edge("a", "b", [(-20, 0), (20, 0)], "sett")])
        plan = fit([t])
        previous = t["roads"]
        t["roads"] = dict(previous, sett=[paving._polygon(p) for p in
                                          (box(-20, -4, -4, 4), box(4, -4, 20, 4))])
        plan.after_decks(previous, t)
        self.assertFalse(surfaces(t)[1].contains(Point(0, 0)))
        self.assertEqual(t["streetPaving"]["lay"], plan.results[0]["streetPaving"]["lay"] * 2)

    def test_survey_fills_unknown_only_and_ignores_different_levels(self):
        road = box(-20, -4, 20, 4)
        axes = [(LineString([(-23, 1), (23, 1)]), "sett")]
        for surface, bridge, expect in [(None, False, True), ("paved", False, True),
                                         ("asphalt", False, False), (None, True, False)]:
            t = tile(road, Polygon(), [edge("a", "b", [(-20, 0), (20, 0)], surface, bridge=bridge)])
            fit([t], axes)
            self.assertEqual(surfaces(t)[1].contains(Point(0, 0)), expect)
            self.assert_partition(road, surfaces(t))
        self.assertEqual(di_surfaces.match([LineString([(0, -10), (0, 10)]),
                                            LineString([(-20, 5), (20, 5)])], axes), [None, None])
        self.assertEqual(di_surfaces.match([axes[0][0]], axes + [(axes[0][0], "road")]), [None])
        self.assertEqual(di_surfaces.match([axes[0][0]], []), [None])

    def test_survey_attributes_belong_to_their_own_ground_record(self):
        section = """<osapok:ZaznamObjektu><atr:TypUsekuPozemniKomunikace>1</atr:TypUsekuPozemniKomunikace>
        <atr:UrovenUmisteniObjektuDI>0</atr:UrovenUmisteniObjektuDI>
        <atr:PrevazujiciPovrch>3</atr:PrevazujiciPovrch>
        <gml:posList>0 0 0 3 2 0</gml:posList></osapok:ZaznamObjektu>"""
        text = section.replace(">0<", ">1<") + section.replace(">3<", ">2<") + section
        (points, kind), = list(di_surfaces.records(text))
        self.assertEqual((points.tolist(), kind), ([[0., 0.], [3., 2.]], "sett"))

    def test_survey_reaches_offset_kerbs_in_both_directions(self):
        area = Polygon([(-25, -5.2), (25, -5.5), (25, 1.6), (-25, 1.6)])
        court = box(-10, 2.8, 10, 10)
        axis = [(-25, 0), (25, 0)]
        for u, v, points, kerb in [("a", "b", axis, [5.3, 1.6]), ("b", "a", axis[::-1], [1.6, 5.3])]:
            t = tile(area.union(court), Polygon(), [edge(u, v, points, None, kerb=kerb)])
            fit([t], [(LineString(axis), "sett")])
            a, s = surfaces(t)
            self.assert_partition(area.union(court), (a, s))
            self.assertTrue(a.equals(court))
            self.assertTrue(s.equals(area))

    def test_surveyed_parking_lane_keeps_its_own_surface(self):
        area = box(-25, -5, 25, 5)
        t = tile(area, Polygon(), [edge("a", "b", [(-25, 0), (25, 0)], None, 10)])
        bay = box(-12, -5, 12, -3)
        t["sections"] = [{"code": "sample", "bays": [paving._polygon(bay)]}]
        fit([t], [(LineString([(-25, 0), (25, 0)]), "sett")])
        a, s = surfaces(t)
        self.assert_partition(area, (a, s))
        self.assertTrue(a.equals(bay))
        self.assertTrue(s.contains(Point(1, 0)))

    def test_diagonal_end_of_parking_does_not_cut_a_point_in_a_junction(self):
        # A marked bay on a wholly asphalt side street ends diagonally.
        # The whole street should change material in one line.
        area, t = self.junction()
        bay = Polygon([(1, 4), (4, 7), (4, 39), (1, 39)])
        t["sections"] = [{"code": "sample", "bays": [paving._polygon(bay)]}]
        t["roads"]["road"] = [paving._polygon(box(-4, 0, 4, 50))]
        t["roads"]["sett"] = [paving._polygon(area - box(-4, 0, 4, 50))]
        fit([t])
        self.assert_partition(area, surfaces(t))
        (x, y, a, b), = t["streetPaving"]["joints"]
        self.assertEqual(y, b)
        self.assertAlmostEqual(abs(x - a), 8)
        self.assertTrue(surfaces(t)[1].contains(Point(1.5, 5)))

    def test_existing_edge_along_a_bay_survives_a_junction_cut(self):
        area = box(-30, -5, 30, 5)
        bay = box(-18, -5, 18, -3)
        plan = paving.Paving()
        plan.tiles[0] = ([bay], [area - bay])
        plan.bays = [(bay, None)]
        [(retained, kind)], checked = plan._parking([(box(-9, -6, 9, 6), "sett")], 0)
        self.assertFalse(checked)
        self.assertEqual(kind, "road")
        self.assertTrue(retained.intersection(area).equals(bay))

    def test_slightly_skewed_bay_leaves_no_wedge_along_kerb(self):
        area = box(-25, -5, 25, 5)
        t = tile(Polygon(), area, [])
        bay = Polygon([(-12, -5.3), (12, -4.9), (12, -3), (-12, -3)])
        t["sections"] = [{"code": "P5-1418", "bays": [paving._polygon(bay)]}]
        fit([t])
        a, s = surfaces(t)
        self.assert_partition(area, (a, s))
        self.assertTrue(a.equals(box(-12, -5, 12, -3)))
        self.assertEqual(len(t["streetPaving"]["joints"]), 3)

    def test_checked_repair_has_priority_over_inferred_bay_material(self):
        area = box(-25, -5, 25, 5)
        t = tile(area, Polygon(), [edge("a", "b", [(-25, 0), (25, 0)], None, 10)])
        t["sections"] = [{"code": "sample", "bays": [paving._polygon(box(-12, -5, 12, -3))]}]
        repair = paving.Repair(14, 50, "sett", ((-20, -8), (20, -8), (20, 1), (-20, 1)))
        fit([t], [(LineString([(-25, 0), (25, 0)]), "sett")], [repair])
        self.assertTrue(surfaces(t)[1].equals(area))

    def test_override_on_tram_switch_preserves_island_and_other_ground(self):
        footprint = box(-10, -30, 10, 30) - box(4, -5, 6, 5)
        rails = [{"kind": "tram", "pts": [(x, -30), (x, 30)]} for x in (-1.6, 1.6)]
        t = tile(footprint, Polygon(), [edge("a", "b", [(0, -30), (0, 30)], "asphalt")], rails=rails)
        t["roads"]["bed_grass"] = grass = [[[[4, -5], [6, 0], [4, 5]]]]
        repair = paving.Repair(14, 50, "sett", ((-20, 40), (20, 40), (20, -8), (3, -8),
                                                (3, -21), (-3, -21), (-3, -8), (-20, -8)))
        fit([t], repairs=[repair])
        a, s = surfaces(t)
        self.assert_partition(footprint, (a, s))
        self.assertTrue(s.contains(Point(8, 0)) and s.contains(Point(1.6, -18)))
        self.assertTrue(a.contains(Point(8, -18)) and a.contains(Point(0, -22)))
        self.assertEqual(t["streetPaving"]["lay"], [0])
        self.assertIs(t["roads"]["bed_grass"], grass)
        self.assertEqual(len(t["streetPaving"]["joints"]), 5)

    def test_overlap_retains_effective_asphalt_and_does_not_fill_hole(self):
        area = box(-20, -5, 20, 5) - box(-15, -2, -13, 2)
        t = tile(box(0, -5, 20, 5), area, [])
        fit([t])
        self.assert_partition(area, surfaces(t))
        self.assertTrue(surfaces(t)[0].contains(Point(8, 0)))

    def test_curved_double_track_and_asphalt_lanes_keep_separate_surfaces(self):
        area = box(-25, -12, 25, 12)
        rails = [{"kind": "tram", "pts": [(-25, y), (0, y), (12, y + 3), (25, y + 8)]}
                 for y in (-1.6, 1.6)]
        t = tile(Polygon(), area, [], rails=rails)
        repair = paving.Repair(14, 50, "road", paving.along(90, ((-20, -14), (20, -14),
                                                                (20, 14), (-20, 14))), "sett")
        fit([t], repairs=[repair])
        a, s = surfaces(t)
        self.assert_partition(area, (a, s))
        for x, y in [(-18, 0), (0, 0), (12, 3)]:
            self.assertTrue(s.covers(LineString([(x, y - 2.4), (x, y + 2.4)])))
            self.assertTrue(a.contains(Point(x, y - 5)) and a.contains(Point(x, y + 5)))
        self.assertTrue(s.contains(Point(21, -6)))
        no_rails = tile(Polygon(), area, [])
        fit([no_rails], repairs=[repair])
        self.assertTrue(surfaces(no_rails)[1].equals(area))

    def test_reference_pattern_keeps_its_direction_across_tiles(self):
        axis = [edge("a", "b", [(-20, 0), (20, 0)], "sett")]
        tiles = [tile(Polygon(), box(x, -4, x + 20, 4), axis, i) for i, x in enumerate((-20, 0))]
        repair = paving.Repair(14, 50, "sett", ((-20, -5), (0, -5), (0, 5), (-20, 5)), fan=True)
        fit(tiles, repairs=[repair])
        for t in tiles:
            self.assertEqual(t["streetPaving"]["lay"], [270])
        straight = paving.Repair(14, 50, "sett", ((0, -5), (20, -5), (20, 5), (0, 5)), fan=False)
        fit(tiles, repairs=[repair, straight])
        for t in tiles:
            self.assertEqual(t["streetPaving"]["lay"], [90])

    def test_fresh_asphalt_only_tile_opts_out_of_legacy_corrections(self):
        area = box(-25, -5, 25, 5)
        t = tile(area, Polygon(), [])
        del t["roads"]["sett"]
        plan = fit([t])
        self.assertNotIn(0, plan.results)
        previous = t["roads"]
        t["roads"] = {"road": [paving._polygon(box(-25, -5, 0, 5))]}
        plan.after_decks(previous, t)
        self.assertEqual(t["streetPaving"], {"lay": [], "joints": []})

    def test_pack_reuses_forward_and_reverse_runs_and_is_source_bound(self):
        _, before = self.junction()
        _, after = self.junction()
        result = fit([after]).results[0]
        key, blob = bank.patch(before, result)
        diff = json.loads(zlib.decompress(blob))
        _, points = bank.original(before)
        points.extend(diff["added"])
        for name, polygons in diff["roads"].items():
            decoded = [[[list(points[i+d]) for i, n in ring for d in range(0, n, 1 if n > 0 else -1)]
                        for ring in poly] for poly in polygons]
            self.assertEqual(decoded, after["roads"][name])
        before["roads"]["sett"][0][0][0][0] += .01
        self.assertNotEqual(key, bank.original(before)[0])


if __name__ == "__main__":
    unittest.main()
