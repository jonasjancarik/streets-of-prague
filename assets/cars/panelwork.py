"""Car bodies cut from continuous skins, the way coachwork is drawn and pressed.

A skin is a cubic spline surface over a small net of design points, so highlights run
unbroken along the car. Every panel, lamp and window is a trimmed piece of a skin: an
outline found on the surface, triangulated inside, with the skin's own normals. Shut lines
are real gaps between two panels, and lamps and intakes are real recesses behind them.

Metres, X forward, Y left, Z up. Surfaces are walked in (a, b): metres along and up the skin.
"""

import math

import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt


def spline(keys, x):
    """A smooth curve through a few (x, value) keys: monotone where the keys are."""
    ks = np.array(keys, float)
    x = np.clip(np.asarray(x, float), ks[0, 0], ks[-1, 0])
    h, d = np.diff(ks[:, 0]), np.diff(ks[:, 1]) / np.diff(ks[:, 0])
    m = np.r_[d[0], np.zeros(len(d) - 1), d[-1]]
    for i in range(1, len(d)):
        if d[i - 1] * d[i] > 0:
            w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
            m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i])
    i = np.clip(np.searchsorted(ks[:, 0], x, "right") - 1, 0, len(d) - 1)
    t = (x - ks[i, 0]) / h[i]
    return (
        (1 + 2 * t) * (1 - t) ** 2 * ks[i, 1]
        + t * (1 - t) ** 2 * h[i] * m[i]
        + t * t * (3 - 2 * t) * ks[i + 1, 1]
        + t * t * (t - 1) * h[i] * m[i + 1]
    )


def step(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def loop_net(columns):
    """Mirror a half ring of design points (…, n, 3) across the car's centre plane at both ends."""
    flip = np.array([1, -1, 1])
    return np.concatenate([columns[..., 1:2, :] * flip, columns, columns[..., -2:-1, :] * flip], axis=-2)


def round_curve(ring, u):
    """Uniform cubic spline; u counts the columns of the half ring from its first."""
    i = np.clip(np.floor(u).astype(int), 0, ring.shape[-2] - 4)
    t = (u - i)[:, None]
    w = [(1 - t) ** 3 / 6, (3 * t**3 - 6 * t**2 + 4) / 6, (-3 * t**3 + 3 * t**2 + 3 * t + 1) / 6, t**3 / 6]
    return sum(w[k] * ring[..., i + k, :] for k in range(4))


def clamped(rows, v):
    """Weights of `rows` design rows at v in 0..1: cubic, reaching the first and last row."""
    knots = np.r_[[0] * 3, np.linspace(0, 1, rows - 2), [1] * 3]
    v = np.clip(v, 0, 1 - 1e-9)[:, None]
    n = ((knots[None, :-1] <= v) & (v < knots[None, 1:])).astype(float)
    for d in (1, 2, 3):
        left, right = knots[d:-1] - knots[: -d - 1], knots[d + 1 :] - knots[1:-d]
        a = np.divide(v - knots[None, : -d - 1], left, out=np.zeros((len(v), len(left))), where=left > 0)
        b = np.divide(knots[None, d + 1 :] - v, right, out=np.zeros((len(v), len(right))), where=right > 0)
        n = a * n[:, :-1] + b * n[:, 1:]
    return n


class Skin3:
    """A surface f(s, t) with s and t in 0..1, walked in metres."""

    def __init__(self, f, out, relief=None, turn=11.0, reach=(0.20, 0.14)):
        self.f, self.relief = f, relief
        s = np.linspace(0, 1, 801)
        t = np.linspace(0, 1, 401)
        along = [np.r_[0, np.cumsum(np.linalg.norm(np.diff(f(s, np.full_like(s, k)), axis=0), axis=1))] for k in (0.35, 0.65)]
        up = [np.r_[0, np.cumsum(np.linalg.norm(np.diff(f(np.full_like(t, k), t), axis=0), axis=1))] for k in (0.2, 0.5, 0.8)]
        self.s, self.a, self.t, self.b = s, sum(along) / 2, t, sum(up) / 3
        self.size = np.array([self.a[-1], self.b[-1]])
        self.sign = 1.0
        mid = self.size[None] * 0.5
        if (self.normal(mid) @ np.array(out(self.point(mid)[0]) if callable(out) else out))[0] < 0:
            self.sign = -1.0
        # Sample where the skin turns, not evenly: a door needs few points, a crease many.
        self.cols = self.stations(0, turn, reach[0])
        self.rows = self.stations(1, turn, reach[1])
        self.net = None
        self.extra = None

    def raw(self, p):
        return self.f(np.interp(p[:, 0], self.a, self.s), np.interp(p[:, 1], self.b, self.t))

    def bare(self, p):
        e = 4e-4
        lo, hi = np.zeros(2), self.size
        da, db = np.array([[e, 0]]), np.array([[0, e]])
        u = self.raw(np.clip(p + da, lo, hi)) - self.raw(np.clip(p - da, lo, hi))
        v = self.raw(np.clip(p + db, lo, hi)) - self.raw(np.clip(p - db, lo, hi))
        n = np.cross(u, v) * self.sign
        return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)

    def surface(self, p):
        q = self.raw(p)
        return q + self.bare(p) * self.relief(q)[:, None] if self.relief else q

    def normal(self, p):
        p = np.asarray(p, float)
        if not self.relief:
            return self.bare(p)
        e = 1e-3
        lo, hi = np.zeros(2), self.size
        da, db = np.array([[e, 0]]), np.array([[0, e]])
        u = self.surface(np.clip(p + da, lo, hi)) - self.surface(np.clip(p - da, lo, hi))
        v = self.surface(np.clip(p + db, lo, hi)) - self.surface(np.clip(p - db, lo, hi))
        n = np.cross(u, v) * self.sign
        return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)

    def point(self, p, lift=0.0):
        p = np.asarray(p, float)
        q = self.surface(p)
        return q + self.normal(p) * np.reshape(lift, (-1, 1)) if np.any(lift) else q

    def stations(self, axis, turn, reach):
        fine = np.linspace(0, self.size[axis], 900)
        cost = np.zeros(899)
        for k in np.linspace(0.06, 0.94, 12):
            p = np.zeros((900, 2))
            p[:, axis], p[:, 1 - axis] = fine, k * self.size[1 - axis]
            n = self.bare(p)
            bend = np.degrees(np.arccos(np.clip((n[1:] * n[:-1]).sum(1), -1, 1)))
            cost = np.maximum(cost, bend / turn)
        cost = np.maximum(cost, np.diff(fine) / reach)
        total = np.r_[0, np.cumsum(cost)]
        return np.interp(np.linspace(0, total[-1], int(math.ceil(total[-1])) + 1), total, fine)

    def along(self, axis, value, b, end=0):
        """Where the skin passes x (axis 0) or y (axis 1) at height b; for y, towards the tail or nose."""
        a = np.linspace(0, self.size[0], 1600)
        b = np.atleast_1d(b)
        out = []
        for v, h in zip(np.broadcast_to(value, b.shape), b):
            q = self.surface(np.c_[a, np.full_like(a, h)])
            half = slice(None) if axis == 0 else slice(0, 400) if end < 0 else slice(1200, None)
            k, w = q[half, axis], a[half]
            i = np.argsort(k)
            out.append((np.interp(v, k[i], w[i]), h))
        return np.array(out)

    def find(self, spots):
        """Where the skin is, seen from the side ("x", x, z), an end ("y", y, z) or above ("p", x, y).

        A fourth value keeps the search to points whose hidden coordinate has its sign.
        """
        if self.net is None:
            a, b = np.meshgrid(np.linspace(0, self.size[0], 420), np.linspace(0, self.size[1], 120), indexing="ij")
            self.net = np.c_[a.ravel(), b.ravel()]
            self.net_at = self.surface(self.net)
        out = []
        for kind, one, two, *far in spots:
            if kind == "ab":
                out.append((one, two))
                continue
            axes = {"x": (0, 2), "y": (1, 2), "p": (0, 1)}[kind]
            want = np.array([one, two])
            miss = ((self.net_at[:, axes] - want) ** 2).sum(1)
            if far:
                hidden = {"x": 1, "y": 0, "p": 2}[kind]
                miss = miss + (self.net_at[:, hidden] * far[0] < 0) * 9
            p = self.net[miss.argmin()].copy()
            for _ in range(8):
                e = 5e-4
                q = self.surface(np.array([p, p + (e, 0), p - (e, 0), p + (0, e), p - (0, e)]))[:, axes]
                j = np.c_[(q[1] - q[2]) / (2 * e), (q[3] - q[4]) / (2 * e)]
                move = np.linalg.lstsq(j, want - q[0], rcond=0.02)[0]
                p = np.clip(p + np.clip(move, -0.05, 0.05), 0, self.size)
            out.append(tuple(p))
        return np.array(out, float)


def rounded(corners, radius=0.0, turns=5):
    """Round the corners of an outline in (a, b). `radius` may be one per corner."""
    c = np.asarray(corners, float)
    n = len(c)
    radii = np.broadcast_to(radius, n)
    out = []
    for i in range(n):
        p, q, r = c[i - 1], c[i], c[(i + 1) % n]
        u, v = p - q, r - q
        lu, lv = np.linalg.norm(u), np.linalg.norm(v)
        cut = min(radii[i], lu * 0.48, lv * 0.48)
        if cut < 1e-5:
            out.append(q)
            continue
        start, end = q + u / lu * cut, q + v / lv * cut
        for t in np.linspace(0, 1, turns + 1):
            out.append((1 - t) ** 2 * start + 2 * t * (1 - t) * q + t * t * end)
    return np.array(out)


def dense(line, gap=0.05, closed=True):
    line = np.asarray(line, float)
    ends = np.roll(line, -1, 0) if closed else line[1:]
    out = []
    for p, q in zip(line, ends):
        n = max(1, math.ceil(np.linalg.norm(q - p) / gap - 1e-6))
        out.extend(p + (q - p) * k / n for k in range(n))
    if not closed:
        out.append(line[-1])
    return np.array(out)


def flow(line, parts=None, gap=0.05):
    """A smooth curve through every point of an open line, cut `parts` times between two points
    or at most `gap` apart."""
    line = np.asarray(line, float)
    way = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    if parts:
        t = np.concatenate([np.linspace(p, q, parts, endpoint=False) for p, q in zip(way, way[1:])] + [way[-1:]])
    else:
        t = np.linspace(0, way[-1], max(2, math.ceil(way[-1] / gap) + 1))
    return np.c_[spline(list(zip(way, line[:, 0])), t), spline(list(zip(way, line[:, 1])), t)]


def inset(loop, by):
    """Move an outline inwards (or out, if negative) by `by`, in (a, b)."""
    loop = np.asarray(loop, float)
    turn = np.roll(loop, -1, 0) - loop
    area = (loop[:, 0] * np.roll(loop[:, 1], -1) - np.roll(loop[:, 0], -1) * loop[:, 1]).sum()
    e = turn / np.maximum(np.linalg.norm(turn, axis=1, keepdims=True), 1e-9)
    side = np.c_[-e[:, 1], e[:, 0]] * np.sign(area)
    both = np.roll(side, 1, 0) + side
    size = np.maximum((both * both).sum(1, keepdims=True), 0.6)
    return loop + both * 2 * by / size


def inside(loop, p):
    x, y = p[:, 0][:, None], p[:, 1][:, None]
    a, b = loop, np.roll(loop, -1, 0)
    up = (a[None, :, 1] > y) != (b[None, :, 1] > y)
    rise = b[:, 1] - a[:, 1]
    cross = a[None, :, 0] + (y - a[None, :, 1]) * (b[:, 0] - a[:, 0]) / np.where(rise == 0, 1e-12, rise)
    return (up & (x < cross)).sum(1) % 2 == 1


def distance(loop, p):
    a = loop[None]
    d = (np.roll(loop, -1, 0) - loop)[None]
    w = p[:, None] - a
    t = np.clip((w * d).sum(2) / np.maximum((d * d).sum(2), 1e-12), 0, 1)
    return np.sqrt((((w - d * t[..., None]) ** 2).sum(2)).min(1))


def trim(skin, loop, gap=0.002, soft=None):
    """Draw an outline in by half a shut line, except where it runs along the skin's own edge
    or along `soft`, a line where the same panel goes on as another piece."""
    loop = np.asarray(loop, float)
    far = np.linalg.norm(np.roll(loop, 1, 0) - loop, axis=1) > 2e-4
    loop = dense(loop[far], 0.085)  # a long edge has to follow the skin, not cut across it
    out = inset(loop, gap)
    for k in (0, 1):
        for edge in (0, skin.size[k]):
            on = np.abs(loop[:, k] - edge) < 1e-6
            out[on, k] = edge
    if soft is not None and len(soft):
        same = ((loop[:, None] - soft[None]) ** 2).sum(2).min(1) < 1e-12
        out[same] = loop[same]
    return np.clip(out, 0, skin.size)


def mesh2(outline, holes, cols, rows, pad=0.35, extra=None):
    """Triangles inside an outline and outside its holes, on the skin's own stations.

    Points are joined as if the stations were evenly spaced, so that long thin cells along a
    crease stay in line with it instead of being cut across.
    """
    grid = lambda p: np.c_[np.interp(p[:, 0], cols, np.arange(len(cols))), np.interp(p[:, 1], rows, np.arange(len(rows)))]
    true = lambda p: np.c_[np.interp(p[:, 0], np.arange(len(cols)), cols), np.interp(p[:, 1], np.arange(len(rows)), rows)]
    exact = np.concatenate([np.asarray(l, float) for l in (outline, *holes)])
    loops = [grid(np.asarray(l, float)) for l in (outline, *holes)]
    a, b = np.meshgrid(np.arange(len(cols)), np.arange(len(rows)), indexing="ij")
    room = pad
    p = np.c_[a.ravel(), b.ravel()].astype(float)
    keep = inside(loops[0], p) & (distance(loops[0], p) > room)
    for hole in loops[1:]:
        keep &= ~inside(hole, p) & (distance(hole, p) > room)
    p = p[keep]
    if extra is not None and len(extra):
        # Rings of points round the wheels, where the skin turns faster than its stations.
        extra = grid(extra)
        own = inside(loops[0], extra) & (distance(loops[0], extra) > 0.08)
        for hole in loops[1:]:
            own &= ~inside(hole, extra) & (distance(hole, extra) > 0.08)
        extra = extra[own]
        if len(extra) and len(p):
            p = p[(((p[:, None] - extra[None]) ** 2).sum(2)).min(1) > 0.4**2]
        p = np.concatenate([p, extra])
    points, edges = [], []
    for loop in loops:
        k = len(points)
        points += [Vector(q) for q in loop]
        edges += [(k + i, k + (i + 1) % len(loop)) for i in range(len(loop))]
    points += [Vector(q) for q in p]
    at, _, faces, *_ = delaunay_2d_cdt(points, edges, [], 0, 1e-7)
    at = np.array([tuple(q) for q in at])
    tri = np.array([f for f in faces if len(f) == 3])
    mid = at[tri].mean(1)
    good = inside(loops[0], mid)
    for hole in loops[1:]:
        good &= ~inside(hole, mid)
    e, f = at[tri[:, 1]] - at[tri[:, 0]], at[tri[:, 2]] - at[tri[:, 0]]
    good &= np.abs(e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0]) > 1e-10
    back = true(at)
    back[: len(exact)] = exact  # outlines keep their exact place
    return back, tri[good]


class Shop:
    """Puts trimmed pieces of skins into a coachwork mesh, with the skins' normals."""

    def __init__(self, mesh, side=1):
        self.mesh, self.side = mesh, side

    def add(self, mat, points, normals, tris):
        flip = np.array([1, self.side, 1])
        points, normals = np.asarray(points) * flip, np.asarray(normals) * flip
        used, where = np.unique(tris, return_inverse=True)
        base, m = len(m_points := self.mesh.points), self.mesh
        for k, i in enumerate(used):
            m.surface_normals[base + k] = Vector(normals[i])
            m_points.append(Vector(points[i]))
        t = where.reshape(-1, 3)
        q = points[used][t]
        face = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
        good = (face * normals[used][t].mean(1)).sum(1) >= 0
        for tri, ok in zip(t, good):
            i, j, k = (int(v) + base for v in tri)
            m.faces.append((i, j, k) if ok else (i, k, j))
            m.finishes.append(mat)

    def panel(self, mat, skin, outline, holes=(), lift=0.0, pad=0.35, back=False, every=1):
        at, tri = mesh2(outline, holes, skin.cols[::every], skin.rows[::every], pad, skin.extra if every == 1 else None)
        self.add(mat, skin.point(at, lift), skin.normal(at) * (-1 if back else 1), tri)

    def sheet(self, mat, loop, at, normal, holes=(), step=0.3):
        """A nearly flat piece: `at` lifts its own (p, q) outline into the car."""
        lo, hi = loop.min(0), loop.max(0)
        cols, rows = (np.linspace(a, b, max(3, int((b - a) / step) + 2)) for a, b in zip(lo, hi))
        p, tri = mesh2(loop, holes, cols, rows)
        self.add(mat, at(p), np.broadcast_to(np.array(normal, float), (len(p), 3)).copy(), tri)

    def band(self, mat, rings, normals, closed=True):
        """Quads between equal rows of points."""
        n = len(rings[0])
        points, normals = np.concatenate(rings), np.concatenate(normals)
        tris = []
        for r in range(len(rings) - 1):
            for i in range(n if closed else n - 1):
                a, b = r * n + i, r * n + (i + 1) % n
                tris += [(a, b, b + n), (a, b + n, a + n)]
        self.add(mat, points, normals, np.array(tris))

    def strip(self, mat, skin, low, high, rows=5, n=40):
        """A lofted band of the skin between two lines that run side by side."""

        def even(line):
            line = np.asarray(line, float)
            d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
            t = np.linspace(0, d[-1], n)
            return np.c_[np.interp(t, d, line[:, 0]), np.interp(t, d, line[:, 1])]

        a, b = even(low), even(high)
        cuts = [a + (b - a) * t for t in np.linspace(0, 1, rows)]
        self.band(mat, [skin.point(c) for c in cuts], [skin.normal(c) for c in cuts], False)

    def edge(self, mat, skin, line, depth, closed=True, lean=0.0, roll=0.0, start=0.0):
        """The turned-in edge of a panel (or the wall of a recess) along an outline.

        `roll` rounds the first few millimetres, as folded steel is.
        """
        line = np.asarray(line, float)
        n, p = skin.normal(line), skin.point(line, start)
        ends = (np.roll(p, -1, 0) - np.roll(p, 1, 0)) if closed else np.gradient(p, axis=0)
        along = ends / np.maximum(np.linalg.norm(ends, axis=1, keepdims=True), 1e-9)
        out = np.cross(along, n)
        area = (line[:, 0] * np.roll(line[:, 1], -1) - np.roll(line[:, 0], -1) * line[:, 1]).sum()
        out *= np.sign(area) * skin.sign * (1 if lean >= 0 else 1)
        if roll:
            rings = [p, p + out * roll * 0.6 - n * roll * 0.4, p + out * roll - n * roll * 1.4]
            sides = [n, (n + out) / math.sqrt(2), out]
            rings.append(rings[-1] - n * depth)
            sides.append(out)
        else:
            rings, sides = [p, p - n * depth + out * lean], [out, out]
        self.band(mat, rings, sides, closed)
        return rings[-1]

    def seam(self, skin, line, width=0.013, sink=0.007, mat="DoorSeam", closed=False):
        """The dark bottom of a shut line, below the two panels it separates."""
        line = np.asarray(line, float)
        ends = (np.roll(line, -1, 0) - np.roll(line, 1, 0)) if closed else np.gradient(line, axis=0)
        e = ends / np.maximum(np.linalg.norm(ends, axis=1, keepdims=True), 1e-9)
        side = np.c_[-e[:, 1], e[:, 0]] * width / 2
        n = skin.normal(line)
        self.band(mat, [skin.point(line + side, -sink), skin.point(line - side, -sink)], [n, n], closed)

    def moulding(self, mat, skin, line, width, height, lift=0.0, closed=False, flat=False):
        """A strip laid along a line on the skin, with rounded edges or a flat face."""
        line = np.asarray(line, float)
        ends = (np.roll(line, -1, 0) - np.roll(line, 1, 0)) if closed else np.gradient(line, axis=0)
        e = ends / np.maximum(np.linalg.norm(ends, axis=1, keepdims=True), 1e-9)
        across = np.c_[-e[:, 1], e[:, 0]]
        n = skin.normal(line)
        p = skin.point(line)
        wide = skin.point(line + across * 0.004) - skin.point(line - across * 0.004)
        wide /= np.maximum(np.linalg.norm(wide, axis=1, keepdims=True), 1e-9)
        rows, sides = [], []
        shape = ((-0.5, 0, -1), (-0.38, 0.8, -0.6), (0, 1, 0), (0.38, 0.8, 0.6), (0.5, 0, 1))
        if flat:
            shape = ((-0.5, 0, -1), (-0.5, 1, -0.45), (0.5, 1, 0.45), (0.5, 0, 1))
        for x, h, tilt in shape:
            rows.append(p + wide * x * width + n * (lift + h * height))
            s = n * (1 - abs(tilt)) + wide * tilt
            sides.append(s / np.linalg.norm(s, axis=1, keepdims=True))
        self.band(mat, rows, sides, closed)

    def tube(self, mat, points, radius, sides=8):
        flip = np.array([1, self.side, 1])
        self.mesh.tube(mat, [Vector(p) for p in np.asarray(points) * flip], radius, sides)

    def ball(self, mat, at, size, cols=14, rows=7):
        self.mesh.ellipsoid(mat, (at[0], at[1] * self.side, at[2]), size, cols, rows)
