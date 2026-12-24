"""A small mesh kit for the native street props. Metres, y up, +z is the front.

Every vertex is position, normal, linear colour and uv; build.py packs it in 20 bytes. A
uv.x of 0 or more is print: 2 * slot + u, with v from the top. Below 0 it is -material, and
uv.y is that material's own number (see props.wgsl).

`detail` is 1 for the full model. For the middle one it is less, and round things get fewer
sides, edges lose their bevels and lettering goes.
"""
import math, random
from pathlib import Path
import numpy as np

PAINT, METAL, GLASS, STONE, PLASTIC, LAMP, WOOD, PAPER, NET, STRIPE, TINT, RUSTY, CLOTH, SAND, GRANITE, CERAMIC, CARD, BOARD, RUBBER, BRUSHED, PANE = range(1, 22)
detail = 1.0


def sides_of(n, least=6):
    return n if detail == 1 or n <= least else max(least, 2 * round(n * detail / 2))


def srgb(h):
    if not isinstance(h, int):
        return tuple(h)
    v = [((h >> s) & 255) / 255 for s in (16, 8, 0)]
    return tuple(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in v)


def rot(axis, a):
    c, s = math.cos(a), math.sin(a)
    return np.array({"x": [[1, 0, 0], [0, c, -s], [0, s, c]], "y": [[c, 0, s], [0, 1, 0], [-s, 0, c]], "z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}[axis])


def ring(centre, right, up, w, h, n=16, square=3.0):
    """A closed loop round `centre`: an ellipse at square 2, a rounded box above it."""
    centre, right, up = (np.asarray(v, float) for v in (centre, right, up))
    n = sides_of(n, 8 if square > 3 else 6)
    out = []
    for k in range(n):
        c, s = math.cos(math.tau * (k + 0.5) / n), math.sin(math.tau * (k + 0.5) / n)
        if square >= 6:  # nearly a box: spend the points on its corners
            c, s = (math.copysign(abs(q) ** (2 / square), q) for q in (c, s))
        else:
            r = (abs(c) ** square + abs(s) ** square) ** (-1 / square)
            c, s = r * c, r * s
        out.append(centre + right * (w / 2 * c) + up * (h / 2 * s))
    return out


def smooth(points, steps=4):
    """The points joined by a flowing curve that passes through each."""
    steps = max(1, round(steps * detail))
    P = [np.asarray(p, float) for p in points]
    P = [2 * P[0] - P[1]] + P + [2 * P[-1] - P[-2]]
    out = []
    for a, b, c, d in zip(P, P[1:], P[2:], P[3:]):
        for k in range(steps):
            t = k / steps
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    return out + [P[-2]]


def font_file(name):
    """The bank's lettering was cut from Windows' fonts; a Mac has the Arials and a DIN."""
    for folder in ("C:/Windows/Fonts/", "/System/Library/Fonts/Supplemental/"):
        for n in (name, {"Arial.ttf": "arial.ttf", "Arial Bold.ttf": "arialbd.ttf", "Arial Black.ttf": "ariblk.ttf"}.get(name), "DIN Alternate Bold.ttf"):
            if n and Path(folder + n).exists():
                return folder + n
    raise FileNotFoundError(name)


class Mesh:
    def __init__(self):
        self.v = []  # rows of 11 floats, three to a triangle
        self.at = (np.eye(3), np.zeros(3))

    def move(self, offset=(0, 0, 0), turn=np.eye(3)):
        """Where the next pieces go."""
        self.at = (np.asarray(turn, float), np.asarray(offset, float))
        return self

    def tri(self, p, n, colour, uv):
        r, o = self.at
        for i in range(3):
            q, m = r @ np.asarray(p[i], float) + o, r @ np.asarray(n[i], float)
            self.v.append([*q, *(m / max(1e-9, np.linalg.norm(m))), *(colour[i] if isinstance(colour, list) else colour), *uv[i]])

    def poly(self, pts, colour, mat=PAINT, param=0.5, normals=None, uv=None):
        pts = [np.asarray(p, float) for p in pts]
        n = np.zeros(3)
        for i in range(1, len(pts) - 1):
            n = n + np.cross(pts[i] - pts[0], pts[i + 1] - pts[0])
        if np.linalg.norm(n) < 1e-12:
            return
        normals = normals or [n] * len(pts)
        uv = uv or [(-mat, param)] * len(pts)
        c = [srgb(k) for k in colour] if isinstance(colour, list) else srgb(colour)
        for i in range(1, len(pts) - 1):
            ids = (0, i, i + 1)
            if np.linalg.norm(np.cross(pts[i] - pts[0], pts[i + 1] - pts[0])) > 1e-10:
                self.tri([pts[k] for k in ids], [normals[k] for k in ids], [c[k] for k in ids] if isinstance(c, list) else c, [uv[k] for k in ids])

    def sheet(self, slot, a, b, c, d, colour=0xFFFFFF, crop=(0, 0, 1, 1)):
        """Print on a quad: bottom left, bottom right, top right, top left."""
        u0, v0, u1, v1 = crop
        self.poly([a, b, c, d], colour, uv=[(2 * slot + u0, v1), (2 * slot + u1, v1), (2 * slot + u1, v0), (2 * slot + u0, v0)])

    def box(self, lo, hi, colour, mat=PAINT, param=0.5, bevel=0.0, skip=""):
        lo, hi = np.minimum(lo, hi).astype(float), np.maximum(lo, hi).astype(float)
        b = min(bevel, *((hi - lo) / 2.01)) if bevel and detail == 1 else 0
        for axis in range(3):
            for side in (0, 1):
                if ("-", "+")[side] + "xyz"[axis] in skip:
                    continue
                u, w = (axis + 1) % 3, (axis + 2) % 3
                q = []
                for s, t in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    p = np.zeros(3)
                    p[axis] = (lo, hi)[side][axis]
                    p[u] = hi[u] - b if s else lo[u] + b
                    p[w] = hi[w] - b if t else lo[w] + b
                    q.append(p)
                self.poly(q if side else q[::-1], colour, mat, param)
        if not b:
            return
        mid, half = (lo + hi) / 2, (hi - lo) / 2

        def outward(p, way):
            self.poly(p[::-1] if np.dot(np.cross(p[1] - p[0], p[2] - p[0]), way) < 0 else p, colour, mat, param)

        for axis in range(3):  # twelve chamfers, then eight corners
            u, w = (axis + 1) % 3, (axis + 2) % 3
            for s in (-1, 1):
                for t in (-1, 1):
                    p = []
                    for k, l in ((-1, 0), (1, 0), (1, 1), (-1, 1)):
                        q = np.zeros(3)
                        q[axis] = k * (half[axis] - b)
                        q[u] = s * (half[u] - (b if l else 0))
                        q[w] = t * (half[w] - (0 if l else b))
                        p.append(mid + q)
                    out = np.zeros(3)
                    out[u], out[w] = s, t
                    outward(p, out)
        for s in (-1, 1):
            for t in (-1, 1):
                for r in (-1, 1):
                    k = np.array((s, t, r), float)
                    outward([mid + k * (half - b * (1 - np.eye(3)[i])) for i in range(3)], k)

    def lathe(self, profile, colour, sides=24, mat=PAINT, param=0.5, sharp=0.5, arc=(0, math.tau)):
        """Turn (radius, y) round the y axis, bottom to top. Bends over `sharp` radians stay hard."""
        n, sides = len(profile), sides_of(sides)
        cols = colour if isinstance(colour, list) else [colour] * (n - 1)
        seg = [math.atan2(profile[i][0] - profile[i + 1][0], profile[i + 1][1] - profile[i][1]) for i in range(n - 1)]
        for i in range(n - 1):
            (r0, y0), (r1, y1) = profile[i], profile[i + 1]
            lo = (seg[i] + seg[i - 1]) / 2 if i and abs(seg[i] - seg[i - 1]) < sharp else seg[i]
            hi = (seg[i] + seg[i + 1]) / 2 if i + 2 < n and abs(seg[i] - seg[i + 1]) < sharp else seg[i]
            for k in range(sides):
                a, b = (arc[0] + (arc[1] - arc[0]) * j / sides for j in (k, k + 1))
                P = lambda r, t, y: (r * math.sin(t), y, r * math.cos(t))
                N = lambda e, t: (math.cos(e) * math.sin(t), math.sin(e), math.cos(e) * math.cos(t))
                self.poly([P(r0, a, y0), P(r0, b, y0), P(r1, b, y1), P(r1, a, y1)], cols[i], mat, param, [N(lo, a), N(lo, b), N(hi, b), N(hi, a)])

    def tube(self, path, radius, colour, sides=8, mat=METAL, param=0.4, closed=False, caps=True):
        path, sides = [np.asarray(p, float) for p in path], sides_of(sides, 4)
        rings, last = [], None
        for i, p in enumerate(path):
            a = path[i - 1] if i or closed else p
            b = path[(i + 1) % len(path)] if i + 1 < len(path) or closed else p
            d = b - a
            d = d / np.linalg.norm(d)
            if last is None:
                last = np.cross(d, (0, 1, 0) if abs(d[1]) < 0.9 else (1, 0, 0))
            last = last - d * np.dot(last, d)
            last = last / np.linalg.norm(last)
            side = np.cross(d, last)
            r = radius[i] if isinstance(radius, (list, tuple)) else radius
            rings.append([(p + r * (math.cos(t) * last + math.sin(t) * side), math.cos(t) * last + math.sin(t) * side) for t in (math.tau * k / sides for k in range(sides))])
        for i in range(len(rings) - (0 if closed else 1)):
            A, B = rings[i], rings[(i + 1) % len(rings)]
            for k in range(sides):
                j = (k + 1) % sides
                self.poly([A[k][0], A[j][0], B[j][0], B[k][0]], colour, mat, param, [A[k][1], A[j][1], B[j][1], B[k][1]])
        if caps and not closed:
            self.poly([p for p, _ in rings[0]][::-1], colour, mat, param)
            self.poly([p for p, _ in rings[-1]], colour, mat, param)

    def patch(self, slot, radius, centre, y0, w, h, colour=0xFFFFFF, steps=5, tilt=0.0, mat=None, param=0.5, crop=(0, 0, 1, 1)):
        """A sheet pasted on a cylinder, its middle at angle `centre`."""
        grid = []
        for j in (0, 1):
            row = []
            for k in range(steps + 1):
                s = k / steps * 2 - 1
                x, y = s * w / 2, (j - 0.5) * h
                x, y = x * math.cos(tilt) - y * math.sin(tilt), x * math.sin(tilt) + y * math.cos(tilt)
                a = centre + x / radius
                row.append(((radius * math.sin(a), y0 + h / 2 + y, radius * math.cos(a)), (math.sin(a), 0, math.cos(a)), (2 * (slot or 0) + crop[0] + (crop[2] - crop[0]) * k / steps, crop[3] if j == 0 else crop[1])))
            grid.append(row)
        for k in range(steps):
            q = [grid[0][k], grid[0][k + 1], grid[1][k + 1], grid[1][k]]
            uv = [p[2] for p in q] if mat is None else [(-mat, param)] * 4
            self.poly([p[0] for p in q], colour, normals=[p[1] for p in q], uv=uv)

    def grid(self, rows, colour, mat=PAINT, param=0.5, wrap=False, sharp=0.7, back=False):
        """A smooth surface through rows of points; bends over `sharp` radians stay hard.
        It faces cross(along a row, from row to row). colour may be f(row, column) of a cell,
        or a list of rows of a colour for every point; param may be f(row, column) of a point."""
        P = np.asarray(rows, float)
        a, b = P.shape[0] - 1, P.shape[1] - (0 if wrap else 1)
        at = lambda i, j: P[i, j % P.shape[1]]
        face = np.zeros((a, b, 3))
        for i in range(a):
            for j in range(b):
                n = np.cross(at(i + 1, j + 1) - at(i, j), at(i + 1, j) - at(i, j + 1))
                face[i, j] = n / max(1e-12, np.linalg.norm(n))

        def normal(i, j, ci, cj):
            total = np.zeros(3)
            for x in (ci - 1, ci):
                for y in (cj - 1, cj):
                    if wrap:
                        y %= b
                    if 0 <= x < a and 0 <= y < b and np.dot(face[x, y], face[i, j]) > math.cos(sharp):
                        total += face[x, y]
            return total if np.linalg.norm(total) > 1e-9 else face[i, j]

        for i in range(a):
            for j in range(b):
                ids = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
                c = colour(i, j) if callable(colour) else [colour[x][y % P.shape[1]] for x, y in ids] if isinstance(colour, list) else colour
                uv = [(-mat, param(x, y) if callable(param) else param) for x, y in ids]
                pts, ns = [at(x, y) for x, y in ids], [normal(i, j, x, y) for x, y in ids]
                self.poly(pts, c, normals=ns, uv=uv)
                if back:
                    self.poly(pts[::-1], c[::-1] if isinstance(c, list) else c, normals=[-n for n in ns[::-1]], uv=uv[::-1])

    def loft(self, rings, colour, mat=PAINT, param=0.5, sharp=0.7, caps=True):
        """Skin over closed loops of equal length, each seen anticlockwise from the next."""
        self.grid(rings, colour, mat, param, True, sharp)
        if caps:
            pick = lambda f, i: f(i, 0) if callable(f) else f
            self.poly(rings[0][::-1], pick(colour, 0), mat, pick(param, 0))
            self.poly(rings[-1], pick(colour, len(rings) - 2), mat, pick(param, len(rings) - 2))

    def cushion(self, size, colour, seed=1, puff=0.25, sag=0.0, n=40, piping=True, square=9.0, creases=7):
        """An upholstered cushion round the origin: side panel, welted seams, a full or sat-in top."""
        w, h, d = size
        r = random.Random(seed)
        folds = [(r.uniform(0, math.tau), r.uniform(0.55, 0.9), r.uniform(0.005, 0.014), r.uniform(0.09, 0.16)) for _ in range(creases)]
        seat = (r.uniform(-0.15, 0.15), r.uniform(-0.1, 0.2))
        profile = [(0.0, -0.5), (0.7, -0.5), (0.96, -0.45), (1.0, -0.36), (1.0, 0.36), (0.96, 0.45), (0.86, 0.5), (0.72, 0.5), (0.54, 0.5), (0.32, 0.5), (0.0, 0.5)]

        def loop(k, f):
            out = []
            for q in ring((0, h * f, 0), (0, 0, 1), (1, 0, 0), max(k, 0.004) * d, max(k, 0.004) * w, n, square):
                u, v = 2 * q[0] / w, 2 * q[2] / d
                dome = max(0, 1 - u * u) ** 0.8 * max(0, 1 - v * v) ** 0.8
                if f > 0.4:
                    q[1] += h * (puff * dome - sag * math.exp(-((u - seat[0]) ** 2 + (v - seat[1]) ** 2) * 2.6))
                    turn = math.atan2(v, u)
                    for a, at, deep, wide in folds:
                        away = abs((turn - a + math.pi) % math.tau - math.pi)
                        q[1] -= deep * math.exp(-((away / wide) ** 2)) * math.exp(-(((k - at) / 0.22) ** 2))
                elif f < -0.4:
                    q[1] -= h * 0.4 * puff * dome
                out.append(q)
            return out

        self.loft([loop(k, f) for k, f in profile], colour, CLOTH, 0.5, 0.9, caps=False)
        if piping:
            for f in (-0.40, 0.40):
                self.tube(ring((0, h * f, 0), (0, 0, 1), (1, 0, 0), d * 0.999, w * 0.999, n, square), 0.0065, tuple(c * 0.8 for c in srgb(colour)), 4, CLOTH, 0.5, closed=True)

    def text(self, words, size, origin, colour=0x15161A, font="bahnschrift.ttf", align="CENTER", mat=PAPER, param=0.7, raised=0.0):
        """Lettering that faces +z, for the few words that have no place on a sheet; `raised`
        moulds it that far out of the surface."""
        if detail < 1:
            return
        import bpy
        c = bpy.data.curves.new("t", "FONT")
        c.body, c.size, c.align_x, c.resolution_u, c.fill_mode = words, size, align, 1, "FRONT"
        c.extrude = raised / 2
        path = font_file(font)
        c.font = bpy.data.fonts.load(path, check_existing=True)
        o = bpy.data.objects.new("t", c)
        bpy.context.scene.collection.objects.link(o)
        bpy.context.view_layer.update()
        me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        me.calc_loop_triangles()
        x, y, z = origin
        for t in me.loop_triangles:
            p = [me.vertices[i].co for i in t.vertices]
            q = [(x + v.x, y + v.y, z + v.z + raised / 2) for v in p]
            if not raised and (p[1] - p[0]).cross(p[2] - p[0]).z < 0:
                q = q[::-1]
            self.poly(q, colour, mat, param)
        bpy.data.objects.remove(o)

    def settle(self, weight):
        """Let the whole mesh come to rest on level ground, as it stands now, with its centre
        of mass at `weight`. It turns onto the hull face under that point."""
        import bmesh
        pts = np.array([row[:3] for row in self.v])
        weight = np.asarray(weight, float)
        for _ in range(12):
            bm = bmesh.new()
            for q in np.unique(np.round(pts, 4), axis=0):
                bm.verts.new(q)
            bmesh.ops.convex_hull(bm, input=bm.verts)
            under = None
            for f in bm.faces:
                n = np.array(f.normal)
                a = np.array(f.verts[0].co)
                if np.dot(n, a - weight) < 0:
                    n = -n
                if n[1] < -1e-3:
                    drop = np.dot(n, a - weight) / -n[1]
                    q = weight - np.array((0, drop, 0))
                    c = [np.array(v.co) for v in f.verts]
                    side = [np.dot(np.cross(c[(i + 1) % len(c)] - c[i], q - c[i]), n) for i in range(len(c))]
                    if all(v >= -1e-9 for v in side) or all(v <= 1e-9 for v in side):
                        under = n
                        break
            bm.free()
            if under is None or under[1] < -0.999999:
                break
            axis = np.cross(under, (0, -1, 0))
            angle = math.asin(min(1, np.linalg.norm(axis)))
            k = axis / np.linalg.norm(axis)
            K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
            R = np.eye(3) + math.sin(angle) * K + (1 - math.cos(angle)) * K @ K
            pts, weight = pts @ R.T, R @ weight
            for row in self.v:
                row[:3], row[3:6] = R @ np.array(row[:3]), R @ np.array(row[3:6])
        low = pts[:, 1].min()
        for row in self.v:
            row[1] -= low

    def array(self):
        return np.array(self.v, dtype=np.float64).reshape(-1, 11)


def occlusion(arrays, rays=48, reach=0.7, floor=True, strength=0.85):
    """Darken the colour of vertices that see little sky. Framed prints stay clean: with only
    their corners to shade, the frame would dim the whole poster."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    rng = random.Random(7)
    dirs = []
    while len(dirs) < rays:
        d = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1)))
        if d.length > 0.1:
            dirs.append(d.normalized())
    pts = [Vector(q) for q in arrays[:, :3]]
    faces = [(i, i + 1, i + 2) for i in range(0, len(pts), 3)]
    if floor:
        n = len(pts)
        pts += [Vector((-9, 0, -9)), Vector((-9, 0, 9)), Vector((9, 0, 9)), Vector((9, 0, -9))]
        faces += [(n, n + 1, n + 2), (n, n + 2, n + 3)]
    tree = BVHTree.FromPolygons(pts, faces)
    seen = {}
    for i, row in enumerate(arrays):
        if 0 <= row[9] < 40 or 100 <= row[9] < 120 or row[9] >= 144 or row[9] == -PANE:
            continue
        key = tuple(np.round(row[:6], 4))
        if key not in seen:
            n = Vector(row[3:6])
            q = Vector(row[:3]) + n * 0.004
            hit = total = 0.0
            for d in dirs:
                k = d.dot(n)
                if k <= 0.05:
                    continue
                total += k
                at = tree.ray_cast(q, d, reach)
                if at[0] is not None:
                    hit += k * (1 - at[3] / reach) ** 0.5
            seen[key] = 1 - strength * hit / max(total, 1e-6)
        arrays[i, 6:9] *= seen[key]
    return arrays
