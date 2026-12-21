"""Intermediate points shared by tiled tram rails and routes, in local metres."""
import math
from functools import lru_cache

import numpy as np
from pyproj import Transformer
from shapely import LineString, Point, STRtree
from shapely.ops import substring

import di_tracks

TOLERANCE = .012  # plus up to 7 mm when written to the centimetre grid


@lru_cache(maxsize=1)
def survey(projection):
    paths = di_tracks.local()
    if not paths:
        return STRtree([])
    tf = Transformer.from_crs("EPSG:4326", projection, always_xy=True)
    lines = []
    for axis in di_tracks.axes(paths)["tram"]:
        lon, lat = di_tracks.TO_WGS.transform(*axis.T)
        lines.append(LineString(np.column_stack(tf.transform(lon, lat))))
    return STRtree(lines)


def surveyed(tree, a, b):
    """Both snapped ends must belong to one unambiguous, short stretch of axis."""
    p, q = Point(a), Point(b)
    matches = []
    for i in tree.query(p, predicate="dwithin", distance=.015):
        line = tree.geometries[i]
        if line.distance(q) > .015:
            continue
        s, t = line.project(p), line.project(q)
        if 0 < abs(t - s) <= 1.08 * math.dist(a, b):
            matches.append((line, s, t))
    if len(matches) != 1:
        return None
    line, s, t = matches[0]
    curve = substring(line, s, t)
    if curve.geom_type != "LineString":
        return None
    # A few survey records double back by centimetres. Even a very short
    # spur would fold both offset rails over themselves.
    mid = list(curve.coords)[1:-1]
    dx, dy = b[0] - a[0], b[1] - a[1]
    length = math.hypot(dx, dy)
    for (x, y), (u, v) in zip([a, *mid], [*mid, b]):
        if (u - x) * dx + (v - y) * dy < .8 * length * math.hypot(u - x, v - y):
            return None
    return mid


def fallback(prev, a, b, following):
    """Hermite interpolation in chord coordinates. Use only this way's neighbours,
    never a different branch at a switch. Limit excursions on unevenly spaced ways."""
    length = math.dist(a, b)
    ux, uy = (b[0] - a[0]) / length, (b[1] - a[1]) / length

    def slope(p, q):
        x, y = q[0] - p[0], q[1] - p[1]
        d = math.hypot(x, y)
        if d < .1 or x * ux + y * uy < .8 * d:
            return 0.
        return (ux * y - uy * x) / d * length / (length + d)

    left, right = slope(prev, a), slope(b, following)
    if max(abs(left), abs(right)) * length / 4 <= TOLERANCE:
        return []
    scale = min(length, 1.6 / max(abs(left), abs(right)))
    points = []
    for i in range(1, 16):
        t = i / 16
        h = scale * t * (1 - t) * ((1 - t) * left - t * right)
        points.append((a[0] + ux * length * t - uy * h, a[1] + uy * length * t + ux * h))
    return points


def spans(points, tree):
    """Yield interior vertices per original edge. Preserve every junction and stop."""
    for i, (a, b) in enumerate(zip(points, points[1:])):
        if math.dist(a, b) < 1:
            yield []
            continue
        mid = surveyed(tree, a, b)
        if mid is None:
            mid = fallback(points[max(0, i - 1)], a, b, points[min(len(points) - 1, i + 2)])
        if mid:
            curve = LineString([a, *mid, b]).simplify(TOLERANCE, preserve_topology=False)
            mid = list(curve.coords)[1:-1]
        yield mid


def smooth(line, tree):
    pts = list(line.coords)
    out = [pts[0]]
    for mid, end in zip(spans(pts, tree), pts[1:]):
        out.extend(mid)
        out.append(end)
    return LineString(out)
