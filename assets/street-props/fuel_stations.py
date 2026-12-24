"""Prague's petrol stations and their canopies, for the pieces of fuel.py in the native game.

  uv run --with osmium --with numpy --with pyproj --with shapely python \
      assets/street-props/fuel_stations.py praha.osm.pbf MAP_FOLDER

The map draws a canopy as a block down to the ground, like any other building. This takes the
stations and their roofs from an OpenStreetMap extract (© OpenStreetMap contributors, ODbL)
and looks in the finished map for the surveyed block over each. It writes
rust/assets/fuel-stations-v1.json. For every canopy that stands clear of other buildings:

  ring   its outline in ten-millionths of a degree, longitude first, counterclockwise
  top    the height of its edge on the map's scale, or null where the block is drawn from
         OpenStreetMap's outline and height

A canopy surveyed as one body with the shop is left out: it stays a block. So do the few in
SOLID, which the game's test petrol_stations_on_the_map found bare. Brands are left out too. The game's are invented.
"""
import collections, gzip, json, math, sys
from pathlib import Path
import numpy as np, osmium
from pyproj import Transformer
from shapely import make_valid
from shapely.geometry import Point, Polygon
from shapely.ops import unary_union

source, folder = sys.argv[1], Path(sys.argv[2])
fuel, roofs = [], []
# Too low to go under, or without a free place for a column.
SOLID = {"way/812876072", "way/812876074", "way/1222488753", "way/254192747"}


class Map(osmium.SimpleHandler):
    def node(self, n):
        if n.tags.get("amenity") == "fuel":
            fuel.append((f"node/{n.id}", dict(n.tags), [(n.location.lon, n.location.lat)]))

    def area(self, a):
        t = a.tags
        kind = "way" if a.from_way() else "relation"
        station = t.get("amenity") == "fuel"
        if station or t.get("building") in ("roof", "canopy"):
            for r in a.outer_rings():
                (fuel if station else roofs).append((f"{kind}/{a.orig_id()}", dict(t), [(p.lon, p.lat) for p in r][:-1]))


Map().apply_file(source, locations=True)
index = json.loads((folder / "index.json").read_text(encoding="utf8"))
w, s, e, n = index["bbox_wgs84"]
project = Transformer.from_crs("EPSG:4326", f"+proj=tmerc +lat_0={(s + n) / 2} +lon_0={(w + e) / 2} +k=1 +ellps=WGS84 +units=m", always_xy=True)
local = lambda p: project.transform(*p)
degrees = lambda p: [round(v * 1e7) for v in project.transform(*p, direction="INVERSE")]


def read(path):
    raw = path.read_bytes()
    return gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw


tiles, blocks = {}, {}


def tile(i, j):
    if (i, j) not in tiles:
        path = folder / f"tiles/{i}_{j}.json"
        tiles[i, j] = json.loads(read(path)) if path.exists() else None
    return tiles[i, j]


def bodies(i, j):
    """The surveyed buildings of a tile, each as its triangles in metres and their numbers."""
    if (i, j) in blocks:
        return blocks[i, j]
    t, out = tile(i, j), []
    path = next((p for p in (folder / f"tiles/{i}_{j}.ipr.bin", folder / f"tiles/{i}_{j}.ipr.bin.gz") if p.exists()), None)
    if t and t.get("ipr") and path:
        raw = read(path)
        k = int(np.frombuffer(raw[:4], "<u4")[0])
        a = np.frombuffer(raw[8:8 + 18 * k], "<i2").reshape(k, 3, 3)
        p = np.stack([a[..., 0] / 100 + t["box"][0], a[..., 2] / 100 + t["box"][1], a[..., 1] / 100], -1)
        _, corner = np.unique(a.reshape(-1, 3), axis=0, return_inverse=True)
        corner = corner.reshape(-1, 3)
        up = list(range(int(corner.max()) + 1)) if k else []

        def root(x):
            while up[x] != x:
                up[x] = up[up[x]]
                x = up[x]
            return x

        for c in corner:
            up[root(c[1])] = root(c[0])
            up[root(c[2])] = root(c[0])
        groups = collections.defaultdict(list)
        for at, c in enumerate(corner):
            groups[root(c[0])].append(at)
        out = [(p[g], np.array(g)) for g in groups.values()]
    blocks[i, j] = out
    return out


def outline(polygon):
    ring = list(polygon.simplify(0.12).exterior.coords)[:-1]
    return ring if Polygon(ring).exterior.is_ccw else ring[::-1]


def surveyed(body, over):
    """The outline and edge height of a body that is this canopy and nothing else."""
    v, _ = body
    lo, hi = v[..., :2].min((0, 1)), v[..., :2].max((0, 1))
    b = over.bounds
    if lo[0] > b[2] or lo[1] > b[3] or hi[0] < b[0] or hi[1] < b[1]:
        return None
    normal = np.cross(v[:, 1] - v[:, 0], v[:, 2] - v[:, 0])
    top = v[normal[:, 2] > 0.5 * np.linalg.norm(normal, axis=1)]
    faces = [q for q in (make_valid(Polygon(t[:, :2])) for t in top) if q.area > 1e-4]
    if not faces:
        return None
    whole = unary_union([f.buffer(0.02) for f in faces]).buffer(-0.02)
    if whole.geom_type != "Polygon":
        whole = max(whole.geoms, key=lambda g: g.area) if whole.geom_type == "MultiPolygon" else None
    if whole is None or whole.area < 12:
        return None
    shared = whole.intersection(over).area
    if shared < 0.3 * min(whole.area, over.area):
        return None
    ring = outline(whole)
    edge = [z for x, y, z in top.reshape(-1, 3) if whole.exterior.distance(Point(x, y)) < 0.3]
    level = float(np.median(edge))
    foot, low = float(v[..., 2].min()), float(top[..., 2].min())
    good = whole.intersection(over.buffer(1.5)).area > 0.8 * whole.area and low > level - 0.45 and level - foot > 3.7
    return dict(good=good, ring=ring, top=round(level, 2), area=whole.area, low=level - low, high=float(v[..., 2].max()) - level, foot=level - foot, body=body)


stations, taken, count = [], set(), collections.Counter()
for name, tags, ring in sorted(fuel):
    spot = [local(p) for p in ring]
    here = Polygon(spot) if len(spot) > 2 else Point(spot[0])
    mine = [(r, Polygon([local(p) for p in r[2]])) for r in roofs if r[0] not in taken]
    mine = [(r, q) for r, q in mine if q.is_valid and q.area > 15 and q.distance(here) < 30]
    if not mine:
        continue
    every = unary_union([q.buffer(0.3) for _, q in mine])
    canopies = []
    for r, q in mine:
        taken.add(r[0])
        if r[0] in SOLID:
            count["nothing to stand on"] += 1
            continue
        i, j = (int((q.centroid.coords[0][k] + index["origin"][k]) // index["tile"]) for k in (0, 1))
        near = [(x, y) for x in (i - 1, i, i + 1) for y in (j - 1, j, j + 1)]
        row = next((b for x, y in near for b in (tile(x, y) or {}).get("buildings", []) if b.get("id") == r[0] and b.get("own")), None)
        home = next(((x, y) for x, y in near if any(b.get("id") == r[0] and b.get("own") for b in (tile(x, y) or {}).get("buildings", []))), None)
        if not row:
            count["not on the map"] += 1
            continue
        found = [(at, f) for at in near for b in bodies(*at) if (f := surveyed(b, q))]
        if row.get("noIpr") or not tile(*home).get("ipr"):
            if any(f["area"] > 0.3 * q.area for _, f in found) or row["h"] < 3.8:
                count["drawn, over a surveyed body"] += 1
                continue
            good = [dict(ring=outline(q), top=None)]
            count["drawn from OpenStreetMap"] += 1
        else:
            good = [f for at, f in found if f["good"]]
            count["surveyed, open" if good else "surveyed, one body with a shop" if found else "surveyed, no body"] += 1
            if "-v" in sys.argv:
                for at, f in found:
                    print(r[0], at, round(q.area), {k: v if isinstance(v, bool) else round(v, 1) for k, v in f.items() if k not in ("ring", "body")})
        for f in good:
            if f["top"] is not None:
                key = tuple(np.round(np.mean(f["ring"], 0)).astype(int))
                if key in taken:
                    continue
                taken.add(key)
            canopies.append({"way": r[0], "top": f["top"], "ring": [degrees(p) for p in f["ring"]]})
    if canopies:
        middle = unary_union([Polygon(spot)] if len(spot) > 2 else [here]).centroid.coords[0]
        stations.append({"at": degrees(middle), "lpg": tags.get("fuel:lpg") == "yes", "lorries": tags.get("hgv") in ("yes", "designated") or tags.get("fuel:HGV_diesel") == "yes", "canopies": canopies})
out = Path(__file__).resolve().parents[2] / "rust/assets/fuel-stations-v1.json"
out.write_text("[\n" + ",\n".join(json.dumps(p, separators=(",", ":")) for p in stations) + "\n]\n", encoding="utf8", newline="\n")
print(len(stations), "stations", sum(len(p["canopies"]) for p in stations), "canopies", dict(count), out.stat().st_size, "bytes")
