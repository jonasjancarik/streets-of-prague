"""Prague's cemeteries, for the graves of the native game.

  uv run --with osmium python assets/street-props/cemeteries.py praha.osm.pbf

The map's tiles know a cemetery only as a park. This takes the outlines from an OpenStreetMap
extract (© OpenStreetMap contributors, ODbL) and writes rust/assets/cemeteries-v1.json: for
each its kind, the way its paths run (degrees anticlockwise from east, up to a quarter turn)
and its rings of [longitude, latitude] in millionths of a degree, outer first.
"""
import json, math, sys
from pathlib import Path
import osmium

OLD = ("malostranský", "bývalý", "německý", "toleranční")
found, ways = [], []


def area(ring):
    k = 111320 * math.cos(math.radians(50.08))
    p = [(x * k, y * 111195) for x, y in ring]
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(p, p[1:] + p[:1]))) / 2


def inside(p, ring):
    odd = False
    for a, b in zip(ring, ring[1:] + ring[:1]):
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]:
            odd = not odd
    return odd


def turn(rings):
    """The commonest direction of the paths inside, and half as much of the wall."""
    xs, ys = zip(*rings[0])
    lines = [(a, b, 0.5) for r in rings for a, b in zip(r, r[1:] + r[:1])]
    for (x0, y0, x1, y1), line in ways:
        if x0 < max(xs) and x1 > min(xs) and y0 < max(ys) and y1 > min(ys):
            lines += [(a, b, 1) for a, b in zip(line, line[1:]) if inside(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), rings[0])]
    votes = [0.0] * 90
    for a, b, w in lines:
        dx, dy = (b[0] - a[0]) * math.cos(math.radians(50.08)), b[1] - a[1]
        at, share = math.degrees(math.atan2(dy, dx)) % 90, w * math.hypot(dx, dy)
        for k in range(-6, 7):
            votes[int(at + k) % 90] += share * (1 - abs(k) / 7)
    return votes.index(max(votes))


class Cemeteries(osmium.SimpleHandler):
    def way(self, w):
        if w.tags.get("highway") in ("footway", "path", "service", "pedestrian", "track"):
            line = [(n.lon * 1e6, n.lat * 1e6) for n in w.nodes if n.location.valid()]
            if len(line) > 1:
                xs, ys = zip(*line)
                ways.append(((min(xs), min(ys), max(xs), max(ys)), line))

    def area(self, a):
        t = a.tags
        if t.get("landuse") != "cemetery" and t.get("amenity") != "grave_yard" or t.get("cemetery") == "pet" or t.get("animal"):
            return
        name = t.get("name", "").lower()
        jewish = t.get("religion") == "jewish"
        old = "abandoned" in t or "disused" in t or any(w in name for w in OLD) or jewish and "nový" not in name
        kind = ("jewish-old" if old else "jewish") if jewish else "old" if old else "town"
        for outer in a.outer_rings():
            rings = [[(n.lon, n.lat) for n in r][:-1] for r in [outer, *a.inner_rings(outer)]]
            if area(rings[0]) >= 250:
                found.append((a.orig_id(), kind, [[[round(x * 1e6), round(y * 1e6)] for x, y in r] for r in rings if area(r) >= 20]))


Cemeteries().apply_file(sys.argv[1], locations=True)
found.sort(key=lambda f: (f[0], f[2][0][0]))
out = Path(__file__).resolve().parents[2] / "rust/assets/cemeteries-v1.json"
out.write_text("[\n" + ",\n".join(json.dumps({"kind": k, "turn": turn(r), "rings": r}, separators=(",", ":")) for _, k, r in found) + "\n]\n", encoding="utf8", newline="\n")
print(len(found), {k: sum(f[1] == k for f in found) for k in ("town", "old", "jewish", "jewish-old")}, out.stat().st_size, "bytes")
