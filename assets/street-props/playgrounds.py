"""Prague's playgrounds and outdoor gyms, for the pieces of play.py in the native game.

  uv run --with osmium python assets/street-props/playgrounds.py praha.osm.pbf

The map's tiles know a playground only as a patch of ground, and four kinds of what stands in
it. This takes the places from an OpenStreetMap extract (© OpenStreetMap contributors, ODbL)
and writes rust/assets/playgrounds-v1.json: for each whether it is a gym, whether it is mapped
as fenced, its outline or only a point, and the mapped pieces that the tiles leave out, all in
millionths of a degree, longitude first.
"""
import json, math, sys
from pathlib import Path
import osmium

# What a mapped piece becomes. Swings, slides, spring riders and sandpits are in the tiles.
KINDS = {"seesaw": "seesaw", "basketswing": "nest", "roundabout": "roundabout", "spinner": "spinner", "structure": "tower", "playhouse": "house",
         "climbingframe": "climb", "climbing": "climb", "climbingwall": "climb", "climbing_net": "climb", "bridge": "climb"}
K = 111320 * math.cos(math.radians(50.08))
places, pieces = [], []


def area(ring):
    p = [(x / 1e6 * K, y / 1e6 * 111195) for x, y in ring]
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(p, p[1:] + p[:1]))) / 2


def inside(p, ring):
    odd = False
    for a, b in zip(ring, ring[1:] + ring[:1]):
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]:
            odd = not odd
    return odd


def outdoors(t):
    return (t.get("indoor", "no") == "no" and t.get("location") not in ("indoor", "underground", "roof", "rooftop")
            and all(t.get(k, "0") == "0" for k in ("level", "layer")) and "disused" not in t and "abandoned" not in t)


class Map(osmium.SimpleHandler):
    def look(self, t, ring):
        if not outdoors(t):
            return
        if kind := KINDS.get(t.get("playground")):
            pieces.append((kind, [round(sum(p[k] for p in ring) / len(ring)) for k in (0, 1)]))
        gym = t.get("leisure") == "fitness_station"
        if gym or t.get("leisure") == "playground":
            if len(ring) == 1 or area(ring) >= 20:
                places.append({"gym": gym, "fenced": t.get("barrier") in ("fence", "hedge", "wall") or t.get("fenced") == "yes", "ring": ring, "has": []})

    def node(self, n):
        if n.tags:
            self.look(n.tags, [[round(n.location.lon * 1e6), round(n.location.lat * 1e6)]])

    def area(self, a):
        for outer in a.outer_rings():
            self.look(a.tags, [[round(n.lon * 1e6), round(n.lat * 1e6)] for n in outer][:-1])


Map().apply_file(sys.argv[1], locations=True)
rings = [p for p in places if len(p["ring"]) > 2]
near = lambda p, q, d: math.hypot((p[0] - q[0]) / 1e6 * K, (p[1] - q[1]) / 1e6 * 111195) < d
points = [p for p in places if len(p["ring"]) == 1 and not any(r["gym"] == p["gym"] and (inside(p["ring"][0], r["ring"]) or any(near(p["ring"][0], q, 12) for q in r["ring"])) for r in rings)]
# Single machines of one gym are often mapped one by one.
alone = []
for p in points:
    if not any(q["gym"] == p["gym"] and near(q["ring"][0], p["ring"][0], 16) for q in alone):
        alone.append(p)
found = sorted(rings + alone, key=lambda p: (p["ring"][0], len(p["ring"])))
lost = 0
for kind, at in pieces:
    home = next((p for p in found if not p["gym"] and (inside(at, p["ring"]) if len(p["ring"]) > 2 else near(at, p["ring"][0], 14))), None)
    if home:
        home["has"].append([kind, *at])
    else:
        lost += 1
for p in found:
    p["has"].sort()
out = Path(__file__).resolve().parents[2] / "rust/assets/playgrounds-v1.json"
out.write_text("[\n" + ",\n".join(json.dumps(p, separators=(",", ":")) for p in found) + "\n]\n", encoding="utf8", newline="\n")
print(len(found), "places,", sum(p["gym"] for p in found), "of them gyms,", sum(len(p["ring"]) == 1 for p in found), "points,", len(pieces), "pieces,", lost, "without a place,", sum(p["fenced"] for p in found), "fenced,", out.stat().st_size, "bytes")
