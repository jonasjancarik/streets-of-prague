"""Fit the joins between asphalt and granite to the surveyed carriageway.

Work in map metres. A junction can span several tiles and the two directions of
a street can be in different chunks. Collect the graph once, close each junction
at cross sections between actual kerbs, then apply those same cuts on both sides
of a tile boundary. Only the partition of road + sett is allowed to change.
"""

import math
from collections import defaultdict
from dataclasses import dataclass
from itertools import combinations

import numpy as np
import shapely
from pyproj import Transformer
from shapely import LineString, Point, Polygon, STRtree, box, union_all
from shapely.ops import substring

import di_surfaces
from osm_area import COBBLES, THROUGH_RANK


@dataclass(frozen=True)
class Repair:
    lon: float
    lat: float
    material: str
    # Offsets east, north in metres. Only existing road surfacing inside this
    # outline changes. A repair can span several tiles and any map projection.
    outline: tuple
    track: str | None = None  # optional separate material around the tram tracks
    fan: bool | None = None  # optional bond for the whole field


def along(bearing, offsets):
    """Offsets along the street and to its right, converted to east, north."""
    dx, dy = math.sin(math.radians(bearing)), math.cos(math.radians(bearing))
    return tuple((s * dx + t * dy, s * dy - t * dx) for s, t in offsets)


# The street and rail axes provide the geometry. Limits estimated from
# street-level views are approximate. Keep these out of the citywide rules.
REPAIRS = (
    # Újezd × Vítězná. May 2024 (tuAGwBMDdo32v3SydN_Aeg) and June 2026
    # (Ys29W-lYaWMyriajXbTXWw). The car lanes end their setts first.
    Repair(14.4045088, 50.0811657, "sett",
           ((-15, 10), (20, 10), (20, -26.8), (5.66, -28.23),
            (8.20, -53.45), (1.84, -54.1), (-.79, -28.91), (-15, -30.33))),
    # Zborovská × Vítězná, May 2024 (3tQtHu4X105p37gthYR0Ow). Large
    # straight setts under the first angled parking space and across the lane.
    Repair(14.40694885, 50.0809931, "sett",
           ((-7, -4), (5, -4), (5, 12), (-7, 12)), fan=False),
    # Olšanské náměstí. August 2025 (M08Nm3b5LrmI15r-3TYDIg,
    # KQbvzwxhUBDhLL54vTBmRQ). Granite follows the turn to Jičínská.
    Repair(14.4592657, 50.0823937, "road",
           ((-53, 29), (-50, 11), (-21, -2), (6, -48), (35, -42),
            (35, 18), (5, 24), (3, 38)), "sett"),
    # Radlická, May 2024 (zHwRZHjKdI59Szk2TL7Zyw). The parking street
    # beside the platform is cobbled. The tramway itself is hard surfaced.
    Repair(14.4046729, 50.0631875, "road",
           along(342, ((-37, -4), (16, -4), (28, -2.7), (40, -.8), (40, 10), (-37, 10)))),
    # Revoluční, August 2025 (IVp5WwowFJCns92pJHKJmQ). A single lane
    # of fan setts on the east side of the concrete track panels.
    Repair(14.4275673, 50.0919393, "road",
           along(351.3, ((-50, -7), (64, -7), (64, 4), (-50, 4)))),
    Repair(14.4275673, 50.0919393, "sett",
           along(351.3, ((-47, .4), (53, .4), (53, 4), (-47, 4))), fan=True),
    # Palmovka, June 2023 (CIHM0ogKEICAgICJn7G2Zg). One square end to
    # the switch where the two tracks leave the granite apron.
    Repair(14.4738956, 50.1036814, "sett",
           along(63, ((-9, -10), (7.5, -10), (7.5, 8), (-9, 8)))),
    # Sokolovská, August 2025 (uMuqcflBDmFwCM-tGc7TLg). Block paving
    # on the raised tram reservation, asphalt on the flanking lanes.
    Repair(14.4943662, 50.1087727, "road",
           along(61.75, ((-90, -11), (115, -11), (115, 14), (-90, 14))), "sett"),
    # Nádražní, August/September 2025 (AckKVWzx8gBuGNNX-fsZ6A,
    # f4T02EPvLj0sAghvjrGY4Q, cBtxKPlbkXtmwqKffDLGUw). The asphalt
    # between the cobbled lanes follows both tracks to the next turnout.
    Repair(14.40856479, 50.06413683, "sett",
           along(344, ((-24, -11), (56, -7), (210, -3.5), (357, -7.3), (490, -20),
                       (491.4, -7), (358, 5), (210, 8), (-24, 10.5))), "road", fan=False),
    # Pod Paťankou, September 2025 (lFvGDod-W_L3gQH_wsq48w). The asphalt
    # forecourt ends at the pier separating the two granite underpasses.
    Repair(14.39203926, 50.11574185, "road",
           ((-11.35, 8), (15, 8), (15, -17.5), (-4, -17.5))),
)
# The parking lane on the south of Vítězná starts beyond the zebra. Use the
# measured outline of the bay, including the part on the neighbouring tile.
BAY_MATERIAL = {"P5-1418": "road"}


def parts(g):
    if g.geom_type == "Polygon":
        if not g.is_empty:
            yield g
    elif hasattr(g, "geoms"):
        for piece in g.geoms:
            yield from parts(piece)


def shape(rings):
    p = Polygon(rings[0], rings[1:])
    return p if p.is_valid else p.buffer(0)


def area_only(g):
    if g.geom_type in ("Polygon", "MultiPolygon"):
        return g
    return shapely.MultiPolygon(list(parts(g)))


def material(surface):
    if surface in COBBLES:
        return "sett"
    if surface in ("asphalt", "concrete", "concrete:plates", "concrete:lanes"):
        return "road"
    return None


@dataclass
class Way:
    u: str
    v: str
    line: LineString
    width: float
    rank: int
    surface: str | None
    explicit: bool
    parking: bool
    kerbs: tuple[float, float]  # right, left, looking from u to v

    def outward(self, node):
        return self.line if self.u == node else self.line.reverse()


def streets(edges, survey):
    """Canonical direction also de-duplicates the drive graph's return edges."""
    ways, missing = [], []
    for (u, v, points), edge in sorted(edges.items()):
        line = LineString(points)
        if line.length < .1:
            continue
        surface = material(edge.get("surface"))
        if edge.get("surface") in (None, "", "paved"):
            missing.append(len(ways))
        width = sum(edge.get("kerb") or []) or edge.get("width") or 6.
        rank = THROUGH_RANK.index(edge["hw"]) if edge.get("hw") in THROUGH_RANK else -1
        parking = any(p in ("parallel", "diagonal", "perpendicular") for p in edge.get("park") or [])
        kerbs = tuple(edge.get("kerb") or (width / 2, width / 2))
        ways.append(Way(u, v, line, width, rank, surface, bool(surface), parking, kerbs))
    for i, hint in zip(missing, di_surfaces.match([ways[i].line for i in missing], survey)):
        ways[i].surface = hint
    return ways


def groups(ways, tracks):
    """Absorb short links across divided junctions. Bound diameter so a chain
    of little blocks doesn't turn a whole street into one intersection."""
    at = defaultdict(list)
    points = {}
    for way in ways:
        at[way.u].append(way)
        at[way.v].append(way)
        points[way.u], points[way.v] = way.line.coords[0], way.line.coords[-1]
    mixed = {u for u, arms in at.items() if {a.surface for a in arms} >= {"sett", "road"}}
    # Several short stone links can meet on the diamond of a tram crossing.
    # The *middle* of the diamond has no change of surface at a node.
    nodes = mixed | {u for u in at if len(at[u]) > 1 and any(w.surface == "sett" for w in at[u])}
    owner = {u: {u} for u in nodes}
    for way in sorted((w for w in ways if w.u in nodes and w.v in nodes), key=lambda w: w.line.length):
        a, b = owner[way.u], owner[way.v]
        if a is b or max(len(at[way.u]), len(at[way.v])) < 3:
            continue
        # A long turnout can have one driving node at each end of the
        # switch (e.g. Francouzská). Keep those linked halves together.
        turnout = (way.surface == "sett" and way.explicit and way.line.length <= 43
                   and len(tracks.query(way.line, predicate="dwithin", distance=3.)) > 0)
        if not turnout and way.line.length > 22:
            continue
        if way.surface != "sett" and min(len(at[way.u]), len(at[way.v])) < 3:
            continue
        if any(math.dist(points[u], points[v]) > (62 if turnout else 36) for u in a for v in b):
            continue
        merged = a | b
        for u in merged:
            owner[u] = merged
    for u in sorted(nodes):
        group = owner[u]
        if min(group) != u or not group.intersection(mixed):
            continue
        exits, links = [], []
        for node in sorted(group):
            for arm in at[node]:
                if arm.u in group and arm.v in group:
                    if node == arm.u:
                        links.append(arm)
                else:
                    exits.append((arm, arm.outward(node)))
        yield [points[n] for n in sorted(group)], exits, links


def direction(line, s):
    x, y = line.interpolate(max(s - 2., 0.)).coords[0]
    a, b = line.interpolate(s + 2.).coords[0]
    size = max(math.hypot(a - x, b - y), 1e-6)
    return (a - x) / size, (b - y) / size


def dominant(exits, links, tracks):
    """Continuity first between peers. Don't count two parallel lanes twice.
    A mapped stone crossing over tram tracks is itself a paved area, even if
    every street leaving it is asphalt."""
    for link in links:
        if link.surface == "sett" and link.explicit and link.line.length >= 3 and tracks.intersects(link.line):
            return "sett"
    candidates = []
    for way, line in exits:
        if not way.surface:
            continue
        axis = direction(line, min(line.length * .5, 6.))
        score = (way.rank, int(way.explicit), min(way.width, 16))
        candidates.append((score, way.surface, axis))
    arms = []
    for candidate in sorted(candidates, reverse=True):
        if all(np.dot(candidate[2], a[2]) < .88 for a in arms):
            arms.append(candidate)

    def score(kind):
        match = [a for a in arms if a[1] == kind]
        ranks = [r for (r, explicit, _), _, _ in match if explicit]
        through = any(np.dot(a[2], b[2]) < -.83 for a, b in combinations(match, 2))
        return (max(ranks, default=-2), through, len(match), sum(a[0][2] for a in match))

    asphalt, stone = score("road"), score("sett")
    if asphalt == stone:
        return None  # conserve a genuine ambiguous split
    return "sett" if stone > asphalt else "road"


def cross_section(paved, point, axis):
    """The connected kerb-to-kerb interval under the street, never across an
    island or median. Extend slightly so polygonization reaches both kerbs."""
    x, y = point.coords[0]
    dx, dy = axis
    if dx * dx + dy * dy < .99:
        return None
    ray = LineString([(x + dy * d, y - dx * d) for d in (-21., 21.)])
    for part in shapely.get_parts(paved.intersection(ray)):
        if part.length < 1.8 or part.distance(point) > .02:
            continue
        a, b = part.coords[0], part.coords[-1]
        if max(math.dist(point.coords[0], end) for end in (a, b)) > 20.95:
            return None
        return LineString([(a[0] - dy * .04, a[1] + dx * .04), (b[0] + dy * .04, b[1] - dx * .04)])
    return None


def gate(paved, way, line, minimum):
    """Walk outward past the corner radius until the kerbs straighten."""
    limit = min(line.length * .65, 17.)
    if limit < minimum:
        return None
    samples = []
    for s in np.arange(minimum, limit + .01, 1.):
        cut = cross_section(paved, line.interpolate(s), direction(line, s))
        if cut is not None and cut.length <= max(way.width * 1.6, way.width + 3.):
            samples.append((s, cut))
            if len(samples) >= 3:
                first, mid, last = samples[-3:]
                if (s - first[0] <= 2.01 and abs(first[1].length - last[1].length) < .45
                        and abs(mid[1].length - last[1].length) < .3):
                    return mid[1]
    return min((c for _, c in samples), key=lambda c: c.length, default=None)


def cells(paved, gates, bounds):
    """Only take closed cells. An unmodelled exit, open parking court or
    incomplete junction near the edge of a map mustn't flood into a block."""
    lines = union_all([paved.boundary, *gates])
    for piece in shapely.get_parts(shapely.polygonize([lines])):
        if (piece.area > .2 and not piece.intersects(bounds.boundary)
                and paved.contains(piece.representative_point())):
            yield piece


def apron_gates(paved, nodes, exits, tracks):
    """Find every opening of a broad switch, including the ones without a
    driving edge (a tram on its own track, a turning lane or a median cut).
    Probe around the junction at increasing offsets. Keep straight kerb-to-
    kerb sections, never the probing contour itself."""
    axes = [line for _, line in exits] + _line_parts(tracks)
    for radius in (10., 14., 18., 22., 26.):
        ring = nodes.convex_hull.buffer(radius, quad_segs=12).boundary
        openings = _line_parts(paved.intersection(ring))
        if len(openings) < 2:
            continue
        cuts = []
        for opening in openings:
            a, b = opening.coords[0], opening.coords[-1]
            width = math.dist(a, b)
            if width < .1 or opening.length > 1.12 * width or width > 39:
                break
            # Use the nearest crossing axis to square the cut to the street.
            # Prefer the station with the narrow, parallel kerbs beyond the
            # corner. If there's no map axis here the chord still spans the gap.
            middle = opening.interpolate(.5, normalized=True)
            normal = ((b[1] - a[1]) / width, (a[0] - b[0]) / width)
            candidates = []
            for line in axes:
                if not opening.intersects(line):
                    continue
                v = direction(line, line.project(middle))
                if abs(np.dot(normal, v)) < .7:
                    continue
                cut = cross_section(paved, middle, v)
                if cut and .65 * width < cut.length < 1.2 * width:
                    candidates.append((cut.length, middle.distance(line), cut))
            if candidates:
                cuts.append(min(candidates, key=lambda x: x[:2])[2])
            else:
                dx, dy = .04 * normal[1], -.04 * normal[0]
                cuts.append(LineString([(a[0] + dx, a[1] + dy), (b[0] - dx, b[1] - dy)]))
        else:
            yield cuts


def junction(paved, bounds, points, exits, links, tracks):
    if len(exits) < 2:
        return
    centre = Point(points[0])
    gates = []
    if len(exits) == 2 and not links:
        # A change in the middle of a street stays at the mapped station.
        (_, a), (_, b) = exits
        if np.dot(direction(a, 0), direction(b, 0)) > -.8:
            return
        axis = direction(LineString([a.interpolate(3), b.interpolate(3)]), 3)
        middle = cross_section(paved, centre, axis)
        if middle is None:
            return
        gates.append(middle)
        for way, line in exits:
            cut = gate(paved, way, line, 5.)
            if cut is not None:
                gates.append(cut)
        for piece in cells(paved, gates, bounds):
            for way, line in exits:
                if piece.contains(line.interpolate(1.)):
                    yield piece, way.surface
        return
    kind = dominant(exits, links, tracks)
    if not kind:
        return
    for way, line in exits:
        cut = gate(paved, way, line, 6. if way.surface == kind else 4.)
        if cut is not None:
            gates.append(cut)
    nodes = shapely.MultiPoint(points)

    def centre_pieces(cuts):
        for piece in cells(paved, cuts, bounds):
            if piece.distance(nodes) < .1 or any(
                    piece.contains(link.line.interpolate(.5, normalized=True)) for link in links):
                yield piece

    inner = list(centre_pieces(gates)) if len(gates) > 1 else []
    if not inner and tracks.distance(nodes) < 10:
        for cuts in apron_gates(paved, nodes, exits, tracks):
            inner = list(centre_pieces(cuts))
            if inner:
                break
    for piece in inner:
        yield piece, kind


GRID = .00001  # resolve intersections without moving original cm survey vertices


def _polygon(g):
    return [[[round(x, 5), round(y, 5)] for x, y in ring.coords[:-1]]
            for ring in [g.exterior, *g.interiors]]


def partition(road, sett, changes):
    """Derive both materials from one footprint and a single set of cuts.
    Keep sub-mm precision at new vertices on surveyed (cm grid) kerb edges."""
    old = union_all(sett, grid_size=GRID)
    original_asphalt = union_all(road, grid_size=GRID)
    # Where source ribbons overlapped, ground_render drew road above sett.
    # Establish the effective partition first, especially at tram crossings.
    stone = area_only(shapely.difference(old, original_asphalt, grid_size=GRID)) if sett else Polygon()
    overlap = old.area - stone.area
    if not changes and overlap < .000001:
        return road, sett
    paved = union_all(road + sett, grid_size=GRID)
    for zone, material in changes:
        if material == "sett":
            stone = shapely.union(stone, zone, grid_size=GRID)
        else:
            stone = shapely.difference(stone, zone, grid_size=GRID)
        stone = area_only(stone)
    stone = area_only(shapely.intersection(paved, stone, grid_size=GRID))
    # Even a sub-mm tongue can run several metres and create two visible
    # courses of edging. Retain the cut if it removed one of those.
    if overlap < .000001 and shapely.symmetric_difference(old, stone, grid_size=GRID).area < .000005:
        return road, sett
    asphalt = area_only(shapely.difference(paved, stone, grid_size=GRID))
    # A polygon thinner than a sett on an interior contact is a cutting scrap.
    # Reassign it to its neighbour. Never throw away an isolated kerb island.
    def scraps(g, other):
        return [p for p in parts(g) if p.area < 15 and (p.area < .035 or p.buffer(-.095).is_empty)
                and p.boundary.intersection(other.boundary).length > .1]
    add, remove = scraps(asphalt, stone), scraps(stone, asphalt)
    if add or remove:
        stone = area_only(shapely.difference(union_all([stone, *add], grid_size=GRID),
                                             union_all(remove, grid_size=GRID), grid_size=GRID))
        asphalt = area_only(shapely.difference(paved, stone, grid_size=GRID))
    return list(parts(asphalt)), list(parts(stone))


def query(tree, bounds):
    return tree.geometries[tree.query(bounds)]


def nearby(tree, bounds):
    return area_only(union_all(shapely.intersection(query(tree, bounds), bounds), grid_size=GRID))


def to_kerb(bay, boundary):
    """Reconcile the parking survey with the road survey. A long bay side
    can drift across the kerb by a few cm. Extend only that side, keeping
    the inner line, ends and tile cuts fixed. partition clips to the road."""
    if bay.geom_type != "Polygon" or bay.interiors or len(bay.exterior.coords) != 5:
        return bay
    pts = np.asarray(bay.exterior.coords)[:-1]
    for i in range(4):
        a, b, c, d = np.roll(pts, -i, axis=0)
        if math.dist(a, b) < 1.5 * max(math.dist(a, d), math.dist(b, c)):
            continue
        if all(boundary.distance(Point(p)) < .45 for p in (a, (a + b) / 2, b)):
            extended = Polygon([a + .25 * (a - d), b + .25 * (b - c), c, d])
            if extended.is_valid:
                return extended
    return bay


def surveyed_stone(ways, paved):
    """Only extend the weak municipal paving hint across the street it names.
    The centreline is often a metre off centre. Use the measured kerb on
    each side, allowing for variation in width between measuring stations."""
    at = defaultdict(set)
    for w in ways:
        at[w.u].add(w.surface)
        at[w.v].add(w.surface)
    for way in ways:
        if way.explicit or way.surface != "sett" or way.line.length < 6:
            continue
        right, left = (min(v + (.4 if way.parking else 1.), 8.) for v in way.kerbs)
        sides = [way.line.buffer(width, single_sided=True, join_style="mitre", mitre_limit=1.5)
                 for width in (-right, left)]
        # Close the outside of a bend only where the paving continues.
        for node, end in [(way.u, 0), (way.v, -1)]:
            if at[node] == {"sett"}:
                sides.append(Point(way.line.coords[end]).buffer(max(left, right)))
        for p in parts(nearby(paved, union_all(sides, grid_size=GRID))):
            if p.intersection(way.line).length >= 2:
                yield p, "sett"


def _line_parts(line):
    return [p for p in shapely.get_parts(shapely.line_merge(line)) if p.length > .01]


def track_strip(lines):
    """Fill between paired tracks, leaving about 65 cm beyond each rail.
    Close small gaps through turnouts before trimming the outside shoulder."""
    return union_all(lines).buffer(2.55).buffer(-1.15).simplify(.015)


def shared(road, sett):
    if not road or not sett:
        return LineString()
    return union_all(road).boundary.intersection(union_all(sett).boundary)


def narrow_tips(seam, setback=0., tolerance=.25):
    """Where the boundary runs out and almost directly back, reconnect
    the two sides at the mouth of the tip. Use the actual boundary for
    the rest of the patch, including any intermediate survey vertices."""
    pts = np.asarray(seam.simplify(tolerance).coords)
    if seam.is_ring:
        # A small isolated triangle can be wholly enclosed by the other
        # material. Check the first corner too, whatever vertex GEOS chose
        # for the start of the ring. Keep large islands and square insets.
        island = Polygon(seam)
        if not .00001 < island.area < 18.:
            return
        pts = np.vstack((pts[-2], pts))
    d = np.diff(pts, axis=0)
    lengths = np.linalg.norm(d, axis=1)
    d /= np.maximum(lengths, 1.e-6)[:, None]
    turns = (d[:-1] * d[1:]).sum(axis=1)
    if seam.is_ring:
        if np.any(turns < -.5):
            yield island
        return
    for i in np.flatnonzero(turns < -.5):
        a, b, c = [seam.project(Point(p)) for p in pts[i:i+3]]
        # A corner sharper than an equilateral triangle. The distance
        # between points one metre along its two legs gives the width
        # of the cut per metre of setback. On a large wedge bevel only
        # the point, without cutting across the full width of a street.
        spread = np.linalg.norm(d[i] + d[i+1])
        span = min(b - a, c - b, 8., 3.45 / max(spread, .01)) - setback
        if span < .4:
            continue
        # Snap to both shoulders if the difference is shorter than one
        # stone. A tiny edge left on just one side can kink the border.
        if not setback and max(b - a, c - b) <= span + .12:
            tip = substring(seam, a, c)
        else:
            tip = substring(seam, b - span, b + span)
        # A triangular tongue at most one lane across. A rectangular
        # inset has right-angled corners and never reaches this point.
        if len(tip.coords) < 3 or math.dist(tip.coords[0], tip.coords[-1]) > min(3.5, 1.03 * span):
            continue
        patch = Polygon(tip.coords)
        if not patch.is_valid:
            # A surveyed shoulder can curve back across the line closing
            # the mouth. Take only the piece touching the apex.
            apex = Point(pts[i+1])
            patch = min(parts(shapely.make_valid(patch)), key=apex.distance, default=Polygon())
        if .00001 < patch.area < 18.:
            yield patch


def kerb_wedge(seam, paved):
    """A rounded point can leave an entire wedge attached to a straight kerb.
    Remove the whole inset only if the mouth lies on the surveyed boundary.
    A map tile edge or the end of a shared segment is insufficient."""
    mouth = LineString([seam.coords[0], seam.coords[-1]])
    if mouth.length > min(3.5, .5 * seam.length):
        return
    patch = Polygon(seam)
    if not patch.is_valid or not .00001 < patch.area < 18.:
        return
    # A thin rounded nib can look like a short straight line at one
    # resolution. A real taper also occupies much less than a full bay.
    depth = max(mouth.distance(Point(q)) for q in seam.coords)
    if patch.area > .75 * depth * mouth.length:
        return
    if not any(next(narrow_tips(seam, tolerance=t), None) is not None for t in (.35, .1)):
        return
    boundary = nearby(paved, mouth.buffer(.05)).boundary
    if boundary.buffer(.001).covers(mouth):
        yield patch


def straighten(tiles, ways, tracks, *, tip_setback=None, paved=None):
    """Remove Voronoi teeth on unresolved contacts. Work across tile cuts and
    keep both ends on their original kerbs. Protect bays and long insets. A
    candidate may transfer a single material, never cut across a hole or remove
    an island of some third surface."""
    mixed = [(a, b) for a, b in tiles.values() if a and b]
    seams = union_all([shared(a, b) for a, b in mixed])
    road, stone = (STRtree([p for pair in mixed for p in pair[i]]) for i in range(2))
    axes = STRtree([w.line for w in ways]) if tip_setback is None else None

    def transfer(wedge):
        asphalt, setts = nearby(road, wedge).area, nearby(stone, wedge).area
        if max(asphalt, setts) > .995 * wedge.area:
            yield wedge, "sett" if asphalt > setts else "road"

    for seam in _line_parts(seams):
        if seam.length < 1. or len(seam.coords) <= 2:
            continue
        if seam.is_ring and tip_setback != 0.:
            continue
        if seam.length - math.dist(seam.coords[0], seam.coords[-1]) < .02:
            continue
        if tip_setback is not None:
            # Resolve a whole kerbside taper before bevelling the last few
            # centimetres of its tip. That bevel can hide the larger wedge.
            if paved is not None and not seam.is_ring:
                whole = [c for tip in kerb_wedge(seam, paved) for c in transfer(tip)]
                if whole:
                    yield from whole
                    continue
            cuts = [c for tip in narrow_tips(seam, tip_setback) for c in transfer(tip)]
            if paved is not None and not cuts and not seam.is_ring:
                # On a short leg one sett can account for the whole turn.
                for tip in narrow_tips(seam, tolerance=.10):
                    yield from transfer(tip)
            yield from cuts
            continue
        chord = LineString([seam.coords[0], seam.coords[-1]])
        short = seam.length < 32 and 1.6 < chord.length < 23
        near = axes.query(seam, predicate="dwithin", distance=4.)
        parking = any(ways[i].parking for i in near)
        across = short and any(
            ways[i].line.intersects(chord)
            and abs(np.dot(direction(chord, 0), direction(ways[i].line, ways[i].line.project(chord.centroid)))) < .45
            for i in near)
        # A long parallel join cutting lengthwise through the rails gets a
        # continuous strip out to the far rail shoulder. Isolated transverse
        # crossings and separate ballasted or grass beds don't qualify.
        if chord.length > 18 and seam.length < chord.length * 1.3 and not parking:
            rail = [r for r in query(tracks, seam.buffer(5.)) if r.distance(seam) < 5.]
            if rail:
                bed = track_strip(rail)
                if seam.intersection(bed).length > .75 * seam.length:
                    strip = bed.intersection(chord.buffer(5., cap_style="flat"))
                    if nearby(stone, strip).area > .25 * strip.area:
                        yield strip, "sett"
                        continue
        if across and not parking and seam.hausdorff_distance(chord) < min(3.5, .45 * chord.length):
            for wedge in shapely.get_parts(shapely.polygonize([seam.union(chord)])):
                if .012 < wedge.area < 24:
                    yield from transfer(wedge)


def joints(road, sett):
    """The actual common edge only. A kerb or a tile clip isn't a material join."""
    if not road or not sett:
        return []
    boundary = shared(road, sett)
    runs = []
    for line in _line_parts(boundary):
        coords = list(line.simplify(.003).coords)
        for a, b in zip(coords, coords[1:]):
            if math.dist(a, b) > .35:
                runs.append([*a, *b])
    return sorted(runs)


def course_changes(ways, stones, tracks):
    """Separate long stone streets at a side street's mouth, or square to a
    substantial bend. Without these cuts, one direction can spread through
    dozens of connected blocks. Never split the middle of a tram switch."""
    at = defaultdict(list)
    for way in ways:
        if way.surface == "sett":
            at[way.u].append(way)
            at[way.v].append(way)

    def safe(cut):
        if cut is None or cut.length > 23:
            return False
        axis = direction(cut, 0)
        for i in tracks.query(cut, predicate="intersects"):
            rail = tracks.geometries[i]
            if abs(np.dot(axis, direction(rail, rail.project(cut.centroid)))) > .34:
                return False
        return True

    for node, arms in at.items():
        if len(arms) < 2:
            continue
        directions = [direction(arm.outward(node), 4.) for arm in arms]
        # A pair of straight continuations keeps the same courses through the
        # junction. Cut the side arms only. Ties at a cross go to the wider pair.
        pair = min(combinations(range(len(arms)), 2),
                   key=lambda ab: (round(float(np.dot(directions[ab[0]], directions[ab[1]])), 1),
                                   -sum(arms[i].width for i in ab)))
        through = pair if np.dot(directions[pair[0]], directions[pair[1]]) < -.94 else ()
        for i, way in enumerate(arms):
            if i in through or way.line.length < 16:
                continue
            line = way.outward(node)
            start = Point(line.coords[0])
            if not len(stones.query(start, predicate="intersects")):
                continue
            paved = nearby(stones, start.buffer(27.))
            cut = gate(paved, way, line, 5.)
            if safe(cut) and cut.distance(paved.boundary) < .001:
                yield cut
    for way in ways:
        if way.surface != "sett" or way.line.length < 36:
            continue
        points = list(way.line.simplify(1.5).coords)
        last = 0.
        for a, corner, b in zip(points, points[1:], points[2:]):
            p = Point(corner)
            s = way.line.project(p)
            if min(s - last, way.line.length - s) < 16:
                continue
            if np.dot(direction(LineString([a, corner]), 0), direction(LineString([corner, b]), 0)) > .96:
                continue
            paved = nearby(stones, p.buffer(24.))
            cut = cross_section(paved, p, direction(way.line, s))
            if safe(cut) and cut.length < way.width + 2.:
                yield cut
                last = s


class Paving:
    def __init__(self):
        self.edges = {}
        self.rails = set()
        self.bays = []
        self.tiles = {}
        self.results = {}

    def collect(self, key, ground, streets, sections=()):
        for section in sections:
            for rings in section.get("bays") or []:
                self.bays.append((shape(rings), BAY_MATERIAL.get(section.get("code"))))
        for e in streets.get("drive", []):
            if e.get("bridge") or e.get("tunnel") or len(e["pts"]) < 2:
                continue
            u, v = e["u"], e["v"]
            points = tuple(map(tuple, e["pts"]))
            record = {k: e[k] for k in ("hw", "width", "kerb", "park", "surface") if k in e}
            if u > v:
                u, v, points = v, u, points[::-1]
                if record.get("kerb"):
                    record["kerb"] = record["kerb"][::-1]
            self.edges.setdefault((u, v, points), record)
        for r in ground.get("rails", []):
            if r["kind"] == "tram" and not r.get("tunnel") and not r.get("bridge") and len(r["pts"]) >= 2:
                self.rails.add(tuple(map(tuple, r["pts"])))
        roads = ground.get("roads", {})
        if roads.get("road") or roads.get("sett"):
            self.tiles[key] = tuple([shape(p) for p in roads.get(name, [])] for name in ("road", "sett"))

    def _junctions(self, ways, tracks, paved):
        for points, exits, links in groups(ways, tracks):
            xs, ys = zip(*points)
            bounds = box(min(xs) - 32, min(ys) - 32, max(xs) + 32, max(ys) + 32)
            area = nearby(paved, bounds)
            if area.is_empty:
                continue
            rails = union_all(query(tracks, bounds))
            yield from junction(area, bounds, points, exits, links, rails)

    def _parking(self, changes, surveyed):
        """A street's paving needn't continue over the parking lane. Retain
        a distinct, consistently surfaced kerbside bay under a new junction.
        Don't infer a surface from a parking restriction or its pricing zone."""
        inferred, checked = [], []
        patches = STRtree([p for p, _ in changes])
        road, stone = (STRtree([p for pair in self.tiles.values() for p in pair[i]]) for i in range(2))
        for bay, known in self.bays:
            kind = known
            if not known:
                hit = patches.query(bay, predicate="intersects")
                if not len(hit) or bay.area < 3.:
                    continue
                asphalt, setts = nearby(road, bay), nearby(stone, bay)
                kind = "road" if asphalt.area >= .97 * bay.area else "sett" if setts.area >= .97 * bay.area else None
                if not kind or all(changes[i][1] == kind for i in hit):
                    continue
                # The parking survey ends at the last legal space, sometimes
                # on a diagonal (Zborovská at Vítězná). Carry the junction cut
                # through both parking lanes unless an existing material edge
                # follows the bay. A DI hint applies to the carriageway only.
                if not any(i < surveyed and changes[i][1] != kind for i in hit):
                    other = stone if kind == "road" else road
                    neighbour = nearby(other, bay.buffer(.45))
                    if bay.boundary.intersection(neighbour.buffer(.45)).length < .2 * bay.length:
                        continue
            bounds = bay.buffer(.65)
            kerbs = nearby(road, bounds).union(nearby(stone, bounds)).boundary
            if known or kerbs.intersection(bay.buffer(.15)).length > 1.:
                (checked if known else inferred).append((to_kerb(bay, kerbs), kind))
        return inferred, checked

    def _cut(self, changes, resolve_overlaps=False):
        patches = STRtree([p for p, _ in changes])
        for key, (road, sett) in self.tiles.items():
            geometry = road + sett
            if not geometry:
                continue
            hit = patches.query(geometry, predicate="intersects")
            if not hit.size and not (resolve_overlaps and road and sett):
                continue
            asphalt, stones = partition(road, sett, [changes[i] for i in sorted(set(hit[1]))])
            if asphalt is road:
                continue
            self.tiles[key] = asphalt, stones
            self.results[key] = {}

    def _divide(self, ways, tracks):
        stones = STRtree([p for _, sett in self.tiles.values() for p in sett])
        cuts = STRtree(list(course_changes(ways, stones, tracks)))
        for key, (road, sett) in self.tiles.items():
            fields = []
            for poly in sett:
                crossing = cuts.query(poly, predicate="intersects")
                if not len(crossing):
                    fields.append(poly)
                    continue
                lines = union_all([poly.boundary, *cuts.geometries[crossing]], grid_size=GRID)
                pieces = [p for p in shapely.get_parts(shapely.polygonize([lines]))
                          if poly.contains(p.representative_point())]
                if len(pieces) > 1 and min(p.area for p in pieces) > .3:
                    fields.extend(pieces)
                else:
                    fields.append(poly)
            if len(fields) > len(sett):
                self.tiles[key] = road, fields
                self.results[key] = {}

    def prepare(self, meta, survey=None, repairs=REPAIRS):
        if survey is None:
            survey = di_surfaces.read(meta["crs"], meta["bbox_wgs84"])
        ways = streets(self.edges, survey)
        self.edges.clear()
        project = Transformer.from_crs(4326, meta["crs"], always_xy=True)
        tracks = STRtree([LineString(r) for r in sorted(self.rails)])
        self.rails.clear()
        paved = STRtree([p for pair in self.tiles.values() for polys in pair for p in polys])
        changes = list(surveyed_stone(ways, paved))
        surveyed = len(changes)
        changes.extend(self._junctions(ways, tracks, paved))
        parking, checked = self._parking(changes, surveyed)
        self.bays.clear()
        self._cut(changes, resolve_overlaps=True)
        self._cut(list(straighten(self.tiles, ways, tracks)))
        # A fitted strip can leave a narrow point at either end. Look for
        # these on the new outline, before restoring bays and checked cuts.
        self._cut(list(straighten(self.tiles, ways, tracks, tip_setback=0.)) + parking)
        # A curved kerb can bow across the closing chord, or the end of
        # an inferred bay can expose another point. Try once more, one
        # stone back from either shoulder. The same single-material and
        # width checks still apply. Keep checked parking outlines intact.
        self._cut(list(straighten(self.tiles, ways, tracks, tip_setback=.25)))
        # Two back-to-back corners can conceal a wider point until we
        # trim the second one. Recheck the new outline once at full reach.
        final = list(straighten(self.tiles, ways, tracks, tip_setback=0., paved=paved)) + checked
        bonds = []
        # A checked repair wins over both inferred junctions and way attributes.
        for repair in repairs:
            x, y = project.transform(repair.lon, repair.lat)
            area = Polygon([(x + dx, y + dy) for dx, dy in repair.outline])
            if repair.fan is not None:
                bonds.append((area, repair.fan))
            if repair.track:
                rail = tracks.query(area, predicate="intersects")
                if not len(rail):
                    continue
                final.append((area, repair.material))
                final.append((track_strip(tracks.geometries[rail]).intersection(area), repair.track))
            else:
                final.append((area, repair.material))
        self._cut(final)
        self._divide(ways, tracks)
        for key, result in self.results.items():
            a, b = self.tiles[key]
            result["roads"] = {"road": [_polygon(p) for p in a], "sett": [_polygon(p) for p in b]}
        self._lay(ways, tracks, bonds)
        self.tiles.clear()

    def _lay(self, ways, tracks, bonds):
        streets = STRtree([way.line for way in ways if way.surface == "sett"])
        pieces = []
        for key, (road, sett) in self.tiles.items():
            if sett:
                self.results.setdefault(key, {})["streetPaving"] = {
                    "lay": [-1] * len(sett),
                    "joints": joints(road, sett),
                }
                pieces.extend((key, index, poly) for index, poly in enumerate(sett))
        # A map tile edge is not a construction joint. Join the labels of
        # pieces with a common edge; point contacts at a corner don't count.
        tree = STRtree([p for _, _, p in pieces])
        parent = list(range(len(pieces)))

        def root(i):
            while i != parent[i]:
                parent[i] = parent[parent[i]]
                i = parent[i]
            return i

        for i, j in tree.query(tree.geometries, predicate="intersects").T:
            if (i < j and pieces[i][0] != pieces[j][0]
                    and pieces[i][2].intersection(pieces[j][2]).length > .05):
                parent[root(i)] = root(j)
        frames = defaultdict(list)
        for i, (_, _, poly) in enumerate(pieces):
            frames[root(i)].append(laying(poly, streets, tracks))
        choices = {k: max(options)[2] for k, options in frames.items()}
        for area, fan in bonds:
            for i in tree.query(area, predicate="intersects"):
                field = root(i)
                if choices[field] >= 0 and area.contains(pieces[i][2].representative_point()):
                    choices[field] = choices[field] % 180 + (180 if fan else 0)
        for i, (key, index, _) in enumerate(pieces):
            self.results[key]["streetPaving"]["lay"][index] = choices[root(i)]

    def apply(self, key, tile):
        result = self.results.get(key, {})
        if "roads" in result:
            tile["roads"] = {**tile["roads"], **result["roads"]}
        if "streetPaving" in result:
            tile["streetPaving"] = result["streetPaving"]
        elif tile["roads"].get("road"):
            # A new survey may leave an older map's asphalt outline intact
            # but no longer call for any granite here. Mark that decision
            # explicitly so the legacy correction cannot restore the stone.
            tile["streetPaving"] = {"lay": [], "joints": []}

    @staticmethod
    def after_decks(previous, tile):
        """A bridge cut can split or reorder a piece. Retain its parent frame."""
        roads = tile["roads"]
        if (not previous.get("sett") or "streetPaving" not in tile
                or all(previous.get(k) is roads.get(k) for k in ("road", "sett"))):
            return
        parents = STRtree([shape(p) for p in previous["sett"]])
        lay = tile["streetPaving"]["lay"]
        road, sett = ([shape(p) for p in roads.get(k, [])] for k in ("road", "sett"))
        tile["streetPaving"] = {"lay": [lay[parents.nearest(p.representative_point())] for p in sett],
                                "joints": joints(road, sett)}


def laying(poly, streets, tracks):
    # One laying frame for the whole piece. At a switch the straight through
    # rail is a better guide than the fan of diverging turnouts.
    for network in (tracks, streets):
        axes = []
        for line in query(network, poly):
            if line.intersection(poly).length < .5:
                continue
            points = list(line.simplify(.35).coords)
            for a, b in zip(points, points[1:]):
                angle = round(math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))) % 180
                axes.append((LineString([a, b]).intersection(poly).length, angle))
        if axes:
            length, angle = max(axes)
            across = (angle + 90) % 180
            # The second half turn denotes the small fan setts. Use a stable
            # choice independent of triangulation. Tram setts are large blocks.
            return (int(network is tracks), length,
                    across + (180 if network is streets and (angle * 37) % 13 < 7 else 0))
    return -1, 0., -1  # boundary-derived direction on unlabelled pieces
