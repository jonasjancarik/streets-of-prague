"""Shared helpers for the landmarks of the native game, one builder file per landmark.

    from kit import Survey, KitAtlas, Building, wall, place, ...

A builder works in its own metres: +X to the right of somebody who looks at the main front,
+Y away from him into the building, Z up from `base` (metres above sea). `Survey(name, ...)`
turns IPR's city model (survey/NAME.json.gz, cut out by tools/swarm/landmarks/survey.py) into
that frame. `place(...)` writes sites/NAME.json; tools/swarm/landmarks/merge.py makes the
game's table of all of them. Nothing here writes a file that two landmarks share.
"""

import gzip
import json
import math
import sys
from pathlib import Path

import numpy as np
import shapely
from PIL import Image
from pyproj import Transformer
from scipy.ndimage import gaussian_filter
from shapely import union_all
from shapely.geometry import Polygon, box
from shapely.geometry.polygon import orient

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
for lib in ["pipeline", "assets/old-town-square", "assets/prague-castle", "assets/national-theatre"]:
    sys.path.insert(0, str(ROOT / lib))
from landmark_colours import parse_glb
from landmark_geometry import Building, at, unit  # noqa: F401
from masonry import Plane, arch, polygons  # noqa: F401
from materials import SCALE  # noqa: F401

GRID = {k: v for k, v in json.loads((ROOT / "rust/assets/landmark-sites-native.json").read_bytes()).items()
        if k in ("bbox", "origin", "tile")}


class Survey:
    """IPR's faces and the mapped outlines in the builder's own metres."""

    def __init__(self, name, centre, angle, base):
        self.name, self.centre, self.angle, self.base = name, np.array(centre, float), angle, base
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        self.axes = np.array([[c, -s], [s, c]])
        raw = json.loads(gzip.decompress((HERE / f"survey/{name}.json.gz").read_bytes()))
        self.osm = {k: [self.local(r) for r in v["rings"]] for k, v in raw["osm"].items()}
        self.touching = [dict(t, rings=[self.local(r) for r in t["rings"]]) for t in raw["touching"]]
        self.faces = [(bid, kind, self.local(ring), [self.local(h) for h in holes])
                      for bid, rows in raw["buildings"].items() for kind, ring, holes in rows]

    def local(self, points):
        p = np.array(points, float)
        xy = (p[:, :2] - self.centre) @ self.axes
        return np.column_stack((xy, p[:, 2] - self.base)) if p.shape[1] > 2 else xy

    def outline(self, grow=0.3):
        """Everything the city model draws of this landmark, seen from above, a little wider.

        The game hides a surveyed triangle when its middle is inside: walls stand on the
        outline, so it has to be wider than the plan. 0.3 m does; more takes a neighbour's wall."""
        plan = [Polygon(r[:, :2]).buffer(0) for _, k, r, _ in self.faces if k != 0]
        plan += [Polygon(r[0]).buffer(0) for r in self.osm.values()]
        return union_all(plan).buffer(grow, join_style="mitre").simplify(0.05)


# ---------------------------------------------------------------- materials

def noise(shape, scale, seed, amount=1.0):
    n = gaussian_filter(np.random.default_rng(seed).normal(size=shape), scale, mode="wrap")
    return n / n.std() * amount


def aged(base, size=(256, 256), seed=1, blotch=5.0, streaks=6.0, soot=26.0, splash=14.0, patches=2):
    """Old plaster or stone for one storey, top edge under a cornice, bottom edge on a ledge.

    Repeats sideways. Soot under the ledge above, rain streaks down from it, dirt that splashes
    up from the ledge below, slow blotches, a few repairs in a slightly other colour."""
    w, h = size
    y = np.linspace(0, 1, h)[:, None]
    rng = np.random.default_rng(seed)
    tone = noise((h, w), 14, seed, blotch) + noise((h, w), 4, seed + 1, blotch * 0.45) + noise((h, w), 0.8, seed + 2, 1.6)
    runs = gaussian_filter(rng.normal(size=w), 1.6, mode="wrap")
    runs = np.clip(runs / runs.std() - 0.5, 0, None)
    length = np.clip(0.5 + 0.3 * noise((w,), 3, seed + 3), 0.12, 1.0)
    tone -= streaks * runs * np.clip(1 - y / length, 0, 1)
    edge = np.clip(0.09 + 0.03 * noise((w,), 6, seed + 4), 0.03, 0.2)
    tone -= soot * np.exp(-y / edge) + splash * np.exp(-(1 - y) / 0.07)
    colour = np.array(base, float) + tone[:, :, None] * np.array([1.0, 0.98, 0.93])
    xx, yy = np.meshgrid(np.arange(w), np.arange(h))
    for _ in range(patches):
        px, py = rng.random() * w, (0.2 + 0.55 * rng.random()) * h
        pw, ph = (0.03 + 0.06 * rng.random(2)) * (w, h)
        inside = (np.minimum((xx - px) % w, (px - xx) % w) < pw) & (np.abs(yy - py) < ph)
        colour += gaussian_filter(inside.astype(float), 1.2)[:, :, None] * rng.uniform(-9, 8)
    return Image.fromarray(np.uint8(np.clip(colour, 0, 255)))


class KitAtlas:
    """One JPEG for the whole model.

    Glass always lives in the top left corner (a quarter of the width, a quarter of the
    height), and nothing else does: the game's table then stays the same when the atlas changes.
      panes     {name: image} window panes, glazed doors
      pictures  {name: image} everything drawn: aged walls, inscriptions, patterned roofs
      colours   {name: rgb}   48 px swatches; the name's last word picks the game's finish
                              (...-plaster, -stone, -sandstone, -trim, -metal, -slate, -tile, -oak)
    A picture whose name starts with `aged-` keeps the finish of its last word at any size."""

    def __init__(self, size, panes, pictures, colours, seed=1410):
        self.image = Image.new("RGB", (size, size), (128, 121, 108))
        self.tiles = {}
        q = size // 4
        self._pack(panes, [(0, 0, q, q)])
        rng = np.random.default_rng(seed)
        rest = dict(pictures)
        for name, colour in colours.items():
            n = rng.normal(0, 4.5, (48, 48))
            n += 4 * gaussian_filter(n, 3, mode="wrap")
            rest[name] = Image.fromarray(np.uint8(np.clip(np.array(colour) + n[:, :, None], 0, 255)))
        self._pack(rest, [(q, 0, size - q, q), (0, q, size, size - q)])

    def _pack(self, images, free):
        for name, im in sorted(images.items(), key=lambda kv: (-max(kv[1].size), kv[0])):
            w, h = im.size
            fits = [(fw * fh, i) for i, (_, _, fw, fh) in enumerate(free) if fw >= w + 8 and fh >= h + 8]
            if not fits:
                raise ValueError(f"no room in the atlas for {name} {im.size}")
            x, y, fw, fh = free.pop(min(fits)[1])
            if fw - w > fh - h:
                free += [(x + w + 8, y, fw - w - 8, fh), (x, y + h + 8, w + 8, fh - h - 8)]
            else:
                free += [(x + w + 8, y, fw - w - 8, h + 8), (x, y + h + 8, fw, fh - h - 8)]
            tile = np.pad(np.asarray(im.convert("RGB")), ((4, 4), (4, 4), (0, 0)), mode="edge")
            self.image.paste(Image.fromarray(tile), (x, y))
            self.tiles[name] = (x + 4.5, y + 4.5, w - 1, h - 1)

    def uv(self, key, t):
        x, y, w, h = self.tiles[key]
        t = min(1.0, max(0.0, t[0])), min(1.0, max(0.0, t[1]))  # never into the neighbour: the game refuses mixed finishes
        return (x + w * t[0]) / self.image.width, (y + h * t[1]) / self.image.height


# ---------------------------------------------------------------- shapes

def wall(mesh, a, b, z0, z1):
    """A vertical Plane from a to b (plan points), a on the left of somebody who looks at it.
    u = 0 is at a, v is Z. Openings: append to .cuts, or use Plane.opening."""
    a, b = np.array(a, float), np.array(b, float)
    p = Plane(mesh, np.array([[*a, z0], [*b, z0], [*b, z1], [*a, z1]]))
    p.origin = np.array([*a, 0.0])
    p.length = float(np.linalg.norm(b - a))
    p.shape = box(0, z0, p.length, z1)
    return p


def weathered(p, material, z0, z1, metres=8.0, u0=None, u1=None):
    """Fills what is left of the wall between two ledges with an `aged` picture, its top at z1."""
    a, _, b, _ = p.shape.bounds
    a, b = a if u0 is None else u0, b if u1 is None else u1
    zone = p.shape.intersection(box(a, z0, b, z1))
    if p.cuts:
        zone = zone.difference(union_all(p.cuts))
    shift = float(np.dot(p.origin, p.right)) % metres  # so that two walls don't start alike
    for i in range(math.floor((a + shift) / metres), math.ceil((b + shift) / metres)):
        x = i * metres - shift
        p.fill(zone.intersection(box(x, z0, x + metres, z1)), material, 0, (x, z0, metres, z1 - z0))


def moulding(mesh, path, profile, material, closed=False, caps=True):
    """Runs a profile along a plan path, sticking out on the right hand of its direction.

    profile: [(out, z), ...] from the bottom up, mitred at the corners. An entry may carry a
    material of its own for the strip that starts there: (out, z, "aged-stone")."""
    path = np.array(path, float)
    n = len(path)
    seg = [unit(path[(i + 1) % n] - path[i]) for i in range(n if closed else n - 1)]
    normal = [np.array([d[1], -d[0]]) for d in seg]
    out = []
    for i in range(n):
        before = normal[i - 1] if closed or i else normal[0]
        after = normal[i % len(normal)] if closed or i < n - 1 else normal[-1]
        m = before + after
        out.append(m / max(0.35, np.dot(m, after)))
    rows = [[at(path[i] + out[i] * p[0], p[1]) for p in profile] for i in range(n)]
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        for k in range(len(profile) - 1):
            mesh.face([rows[i][k], rows[j][k], rows[j][k + 1], rows[i][k + 1]],
                      profile[k][2] if len(profile[k]) > 2 else material)
    if caps and not closed:
        plan = Polygon([p[:2] for p in profile])
        if plan.is_valid and plan.area > 1e-5:
            for i, end in ((0, False), (n - 1, True)):
                for tri in shapely.get_parts(shapely.constrained_delaunay_triangles(plan)):
                    pts = np.array(orient(tri, 1).exterior.coords)[:3]
                    corners = [at(path[i] + out[i] * u, v) for u, v in pts]
                    mesh.face(corners[::-1] if end else corners, material)


def flat(mesh, shape, z, material, down=False):
    for poly in polygons(shape):
        for tri in shapely.get_parts(shapely.constrained_delaunay_triangles(poly)):
            mesh.face([at(p, z) for p in np.array(orient(tri, -1 if down else 1).exterior.coords)[:3]], material)


def slab(mesh, shape, z0, z1, material, top=True, bottom=True, top_material=None):
    """A plan shape (shapely) as a block."""
    for poly in polygons(shape):
        poly = orient(poly, 1)
        for ring in (poly.exterior, *poly.interiors):
            r = np.array(ring.coords)[:-1]
            for a, b in zip(r, np.roll(r, -1, axis=0)):
                mesh.face([at(a, z0), at(b, z0), at(b, z1), at(a, z1)], material)
        if top:
            flat(mesh, poly, z1, top_material or material)
        if bottom:
            flat(mesh, poly, z0, material, down=True)


def turned(mesh, x, y, profile, material, sides=20, squash=1.0, phase=0.0):
    """Turned shape with smooth sides. profile: [(z, radius), ...] from the bottom up."""
    prof = np.array(profile, float)
    d = np.diff(prof, axis=0)
    side = np.array([unit(np.array([h, -r]) + 1e-9) for h, r in d])  # outward, up
    ring = np.arange(sides + 1) * math.tau / sides + phase
    for k, ((z, r), (h, s)) in enumerate(zip(prof, prof[1:])):
        lo = hi = side[k]
        if k and np.dot(side[k - 1], side[k]) > 0.8:
            lo = unit(side[k - 1] + side[k])
        if k + 1 < len(side) and np.dot(side[k + 1], side[k]) > 0.8:
            hi = unit(side[k + 1] + side[k])
        for a, b in zip(ring, ring[1:]):
            pts, nn = [], []
            for t, rad, height, m in ((a, r, z, lo), (b, r, z, lo), (b, s, h, hi), (a, s, h, hi)):
                if rad <= 1e-4 and t == (b if rad == r else a):
                    continue  # a point, not an edge
                pts.append((x + rad * math.cos(t), y + rad * math.sin(t) * squash, height))
                nn.append((math.cos(t) * m[0], math.sin(t) * m[0], m[1]))
            if len(pts) > 2:
                mesh.face(pts, material, None, nn)
    if prof[-1][1] > 1e-3:
        z, r = prof[-1]
        mesh.face([(x + r * math.cos(t), y + r * math.sin(t) * squash, z) for t in ring[:-1]], material)


def add_glb(mesh, path, material, origin=(0, 0, 0), heading=0.0, scale=1.0):
    """Puts the triangles of another GLB (a figure, a vase) into this model with one material.

    The file is y-up as Blender writes it. Here it stands on `origin` and what faced +Z in the
    file (Blender's -Y) looks towards -Y at heading 0 (degrees, anticlockwise from above). Its
    own textures are ignored, its normals are kept. Returns the number of triangles."""
    doc, blob = parse_glb(Path(path).read_bytes())
    kinds = {5120: ("i1", 127), 5121: ("u1", 255), 5122: ("<i2", 32767), 5123: ("<u2", 65535), 5125: ("<u4", 1), 5126: ("<f4", 1)}

    def read(i):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        dtype, full = kinds[a["componentType"]]
        n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        size = np.dtype(dtype).itemsize
        got = np.ndarray((a["count"], n), dtype, blob, v.get("byteOffset", 0) + a.get("byteOffset", 0),
                         (v.get("byteStride", n * size), size))
        return got.astype(int) if a["type"] == "SCALAR" else got.astype(float) / (full if a.get("normalized") else 1)

    c, s = math.cos(math.radians(heading)), math.sin(math.radians(heading))
    turn = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])
    count = 0
    for node in doc["nodes"]:
        if "mesh" not in node:
            continue
        x, y, z, w = node.get("rotation", (0, 0, 0, 1))
        rot = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        size = np.array(node.get("scale", (1, 1, 1)), float)
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            p = (read(prim["attributes"]["POSITION"]) * size) @ rot.T + np.array(node.get("translation", (0, 0, 0)))
            n = (read(prim["attributes"]["NORMAL"]) / size) @ rot.T
            p, n = [np.column_stack((q[:, 0], -q[:, 2], q[:, 1])) @ turn.T for q in (p, n)]
            n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]
            p = p * scale + np.array(origin, float)
            ix = read(prim["indices"]).ravel() if "indices" in prim else np.arange(len(p))
            for tri in ix.reshape(-1, 3):
                mesh.face(p[tri], material, None, n[tri])
                count += 1
    return count


def prune(mesh, inside, ground=0.0, parts=None):
    """Drops every triangle that nobody outside can see, just before save(). Needs embreex.

    From several points of each triangle it looks in many directions; if all of them end at
    another face, the triangle is hidden: backs of blocks, walls behind pilasters, insides.
    `inside` (shapely, plan): the closed house without its porches and passages; nobody looks up
    from in there. Below `ground` nothing is kept. `parts` {name: triangles in the order made}
    prints how many of each are left.

    Then it looks at the whole house from 140 sides like somebody outside. What shows there stays, and
    where a back shows (an open underside, a sheet without thickness) the face gets its other side."""
    from embreex.mesh_construction import TriangleMesh
    from embreex.rtcore_scene import EmbreeScene
    v = np.array([p[:3] for p in mesh.vertices])  # y up, z south
    tri = v[np.array(mesh.indices).reshape(-1, 3)]
    n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    size = np.linalg.norm(n, axis=1)
    n /= np.maximum(size, 1e-12)[:, None]
    lid = [[(x, ground, -y) for x, y in t.exterior.coords[:3]] for q in polygons(inside)
           for t in shapely.get_parts(shapely.constrained_delaunay_triangles(q))]
    scene = EmbreeScene()
    TriangleMesh(scene, np.concatenate((tri, lid)).astype("f4"))
    k = np.arange(96) + 0.5  # evenly over the sphere
    up, turn = 1 - 2 * k / 96, k * math.pi * (3 - math.sqrt(5))
    ways = np.column_stack((np.cos(turn) * np.sqrt(1 - up**2), up, np.sin(turn) * np.sqrt(1 - up**2)))
    ways = ways[np.random.default_rng(4).permutation(96)]
    seen = np.zeros(len(tri), bool)
    longest = np.max([np.linalg.norm(tri[:, i] - tri[:, i - 1], axis=1) for i in range(3)], axis=0)
    fine = np.clip(np.ceil(longest / 0.3), 3, 40).astype(int)  # a point every 0.3 m, so that a corner that shows counts
    for steps in np.unique(fine):
        group = np.flatnonzero(fine == steps)
        grid = [(i + 0.12, j + 0.12, steps - i - j - 0.24) for i in range(steps) for j in range(steps - i)]
        for spot in np.random.default_rng(steps).permutation(np.array(grid)) / steps:
            group = group[~seen[group]]
            if not len(group):
                break
            p = np.einsum("i,tij->tj", spot, tri[group]) + n[group] * 0.003
            for way in ways:
                left = np.flatnonzero(~seen[group] & (n[group] @ way > 0.05) & (p[:, 1] > ground))
                if len(left):
                    hit = scene.run(p[left].astype("f4"), np.repeat(way[None], len(left), 0).astype("f4"))
                    seen[group[left[hit < 0]]] = True
    backs = np.zeros(len(tri), int)
    middle, reach = (v.min(0) + v.max(0)) / 2, np.linalg.norm(np.ptp(v, axis=0)) / 2 + 1
    dice = np.random.default_rng(9)
    for rise in (-50, -30, -14, -4, 8, 25, 50):
        for turn in range(20):
            e, a = math.radians(rise), math.radians(18 * turn + rise)
            to = np.array((math.sin(a) * math.cos(e), -math.sin(e), math.cos(a) * math.cos(e)))
            side = np.array((math.cos(a), 0, -math.sin(a)))
            top = np.cross(side, to)
            w, h = (np.abs((v - middle) @ q).max() for q in (side, top))
            x, y = np.meshgrid(np.arange(-w, w, 0.07), np.arange(-h, h, 0.07))
            spots = np.column_stack((x.ravel(), y.ravel())) + dice.uniform(-0.035, 0.035, (x.size, 2))
            p = middle - to * reach + spots[:, :1] * side + spots[:, 1:] * top
            hit = scene.run(p.astype("f4"), np.repeat(to[None], len(p), 0).astype("f4"))
            hit = hit[(hit >= 0) & (hit < len(tri))]
            front = n[hit] @ to < 0
            seen[hit[front]] = True
            backs += np.bincount(hit[~front & (n[hit] @ to > 0.02)], minlength=len(tri))
    seen &= size > 1e-9
    index = np.array(mesh.indices).reshape(-1, 3)
    shown = backs * 0.07**2 / 20  # square metres, from an average side
    both = np.flatnonzero((backs > np.where(size < 0.04, 0, 1)) & (shown > size / 2 * 0.004) & (size > 1e-9))
    if len(both):  # their other side, 8 mm behind, with the normals turned
        start = len(mesh.vertices)
        for t in both:
            for i in index[t][::-1]:
                q = mesh.vertices[i]
                mesh.vertices.append((*(np.array(q[:3]) - n[t] * 0.008), -q[3], -q[4], -q[5], *q[6:]))
        both = np.arange(len(both) * 3).reshape(-1, 3) + start
    index = np.concatenate((index[seen], both))
    used, new = np.unique(index, return_inverse=True)
    print(f"prune: {len(tri):,} triangles, {int(seen.sum()):,} can be seen, {len(both)} got their other side")
    if parts:
        ends = np.cumsum([0, *parts.values()])
        left = {}
        for name, a, b in zip(parts, ends, ends[1:]):
            name = name.rstrip(" 0123456789")
            left[name] = left.get(name, 0) + int(seen[a:b].sum())
        print(left)
    mesh.vertices = [mesh.vertices[i] for i in used]
    mesh.indices = new.ravel().tolist()
    mesh.known = {}
    return seen


# ---------------------------------------------------------------- the game

def place(survey, *, outline=None, street=0, modern=False, views=None, replaces=None):
    """Writes sites/NAME.json. `views` are for the preview: {name: (x, y, look_x, look_y)}, a point
    on the wall in the builder's metres and the way somebody looks who stands before it."""
    w, s, e, n = GRID["bbox"]
    geo = Transformer.from_crs(f"+proj=tmerc +lat_0={(s + n) / 2} +lon_0={(w + e) / 2} +ellps=WGS84 +units=m", 4326, always_xy=True)
    name, centre = survey.name, survey.centre
    area = survey.outline() if outline is None else outline
    rows, seen = [], set()

    def tile(p):
        return tuple(math.floor((p[i] + GRID["origin"][i]) / GRID["tile"]) for i in (0, 1))

    for poly in polygons(area):
        rings = [np.array(r.coords)[:-1] @ survey.axes.T + centre for r in (poly.exterior, *poly.interiors)]
        rows.append([np.round(r, 3).tolist() for r in rings])
        for a, b in zip(rings[0], np.roll(rings[0], -1, axis=0)):
            seen |= {tile(a + (b - a) * t) for t in np.linspace(0, 1, 40)}
    home = tile(np.array(area.centroid.coords[0]) @ survey.axes.T + centre)
    keys = [f"{i}_{j}" for i, j in [home, *sorted(seen - {home})]]
    out = dict(
        model=dict(name=name, file=f"city-landmarks/{name}.glb", elevation=survey.base, floor=False,
                   origin=np.round(geo.transform(*centre), 9).tolist(),
                   axis=np.round(geo.transform(*(centre + 100 * survey.axes[:, 0])), 9).tolist(),
                   glass=dict(panes=[[0, 0, 16383, 16383]], street=street, strength=56 if modern else 14)),
        site=dict(name=name, home=keys[0], tiles=keys, polygons=rows),
        preview=dict(centre=centre.tolist(), angle=survey.angle, base=survey.base, views=views or {}),
    )
    if replaces:  # frozen placements that this one takes over
        out["replaces"] = list(replaces)
    path = HERE / f"sites/{name}.json"
    path.parent.mkdir(exist_ok=True)
    path.write_text(json.dumps(out, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{path.name}: tiles {keys}, {sum(len(r) for p in rows for r in p)} outline points")
