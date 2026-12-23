"""The shared shapes that stand on Prague's roofs: chimneys, roof windows, dormers, dishes,
sweeps' walkways, snow guards, gutters, and from flat.py what stands on flat roofs. One mesh each, near and far, that the shader fits to every size.

  uv run --with numpy python assets/roof-fittings/build.py

Writes rust/assets/roof-fittings.bin and its table rust/crates/sop-render/src/roof_fittings/table.rs.
A corner is an anchor (a share of the half size along x and z) plus an offset in metres, so
that a corbel is 3 cm deep on every chimney. x runs along the ridge, y is up (for windows,
off the roof) and z points at the street (for windows, down the slope).
  anchor.y 1: the height counts from the roof under the corner; 2: z is where the roof reaches it
  anchor.z 2: at the ridge
"""
import math
from pathlib import Path
import numpy as np
import flat

root = Path(__file__).resolve().parents[2]
MASONRY, SLAB, CLAY, STEEL, SOOT, FLASHING, TIMBER, IRON, GLASS, FRAME, PAINT, RUBBER, SHEET, WALL = range(14)


class Mesh:
    def __init__(s, half=(0.45, 0.35), slope=0.9):
        s.v, s.i, s.half, s.slope, s.part, s.ao, s.high = [], [], half, slope, 0, 1.0, 0.0

    def at(s, p):
        """Where a corner lands on a typical size, for windings and flat normals."""
        (ax, ox), (ay, oy), (az, oz) = p
        z = oz + (0 if az == 2 else az * s.half[1])
        y = oy + (s.high - s.slope * abs(z) if ay == 1 else 0)
        if ay == 2:
            z = oz - oy / s.slope
        return np.array([ax * s.half[0] + ox, y, z])

    def poly(s, pts, mat, want=None, ao=None, normals=None):
        q = [s.at(p) for p in pts]
        n = np.cross(q[1] - q[0], q[2] - q[0])
        if len(q) > 3:
            n = n + np.cross(q[2] - q[0], q[3] - q[0])
        n = n / (np.linalg.norm(n) or 1)
        order = range(len(pts))
        if want is not None and n @ np.array(want, float) < 0:
            n, order = -n, [*order][::-1]
        k = len(s.v)
        for j in order:
            m = n if normals is None else np.array(normals[j], float) / np.linalg.norm(normals[j])
            a = s.ao if ao is None else ao[j] if isinstance(ao, (list, tuple)) else ao
            (ax, ox), (ay, oy), (az, oz) = pts[j]
            s.v.append([ax, ay, az, s.part, ox, oy, oz, a, *m, mat])
        for j in range(1, len(pts) - 1):
            s.i += [k, k + j, k + j + 1]

    def box(s, X, Y, Z, mat, skip="", ao=1.0, under=0.55):
        """X, Y, Z: pairs of (anchor, offset); skip any of x X y Y z Z (low, high)."""
        for face, axis, side in (("x", 0, 0), ("X", 0, 1), ("y", 1, 0), ("Y", 1, 1), ("z", 2, 0), ("Z", 2, 1)):
            if face in skip:
                continue
            r = [X, Y, Z]
            a, b = [k for k in range(3) if k != axis]
            pts = []
            for u, w in ((0, 0), (1, 0), (1, 1), (0, 1)):
                p = [None] * 3
                p[axis], p[a], p[b] = r[axis][side], r[a][u], r[b][w]
                pts.append(tuple(p))
            want = [0, 0, 0]
            want[axis] = 1 if side else -1
            s.poly(pts, mat, want, under if face == "y" else ao)

    def ring(s, profile, mats, aos=None, y=lambda v: (0, v)):
        """Sweep (outwards, up) round the rectangle, mitred at the corners."""
        c = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        for k in range(len(profile) - 1):
            (o0, y0), (o1, y1) = profile[k], profile[k + 1]
            m = mats[k] if isinstance(mats, (list, tuple)) else mats
            a = (aos[k], aos[k + 1]) if aos else (1, 1)
            for j in range(4):
                (x0, z0), (x1, z1) = c[j], c[(j + 1) % 4]
                p = lambda x, z, o, v: ((x, x * o), y(v), (z, z * o))
                out = np.array([(x0 + x1) / 2, (z0 + z1) / 2])
                want = (out[0] * (y1 - y0), o0 - o1, out[1] * (y1 - y0))
                s.poly([p(x0, z0, o0, y0), p(x1, z1, o0, y0), p(x1, z1, o1, y1), p(x0, z0, o1, y1)], m, want, [a[0], a[0], a[1], a[1]])

    def lathe(s, X, Z, profile, mat, n=12, aos=None, base=(0, 0), squash=1.0):
        """Turn (radius, up) about an upright axis, smooth round and sharp along."""
        for k in range(len(profile) - 1):
            (r0, y0), (r1, y1) = profile[k], profile[k + 1]
            m = mat[k] if isinstance(mat, (list, tuple)) else mat
            a = (aos[k], aos[k + 1]) if aos else (1, 1)
            for j in range(n):
                t = [2 * math.pi * (j + e) / n for e in (0, 1)]
                p = lambda r, a_, v: ((X[0], X[1] + r * math.cos(a_)), (base[0], base[1] + v), (Z[0], Z[1] + r * math.sin(a_) * squash))
                up = lambda a_: ((y1 - y0) * math.cos(a_), r0 - r1, (y1 - y0) * math.sin(a_))
                pts, ns, ao = [p(r0, t[0], y0), p(r0, t[1], y0), p(r1, t[1], y1), p(r1, t[0], y1)], [up(t[0]), up(t[1]), up(t[1]), up(t[0])], [a[0], a[0], a[1], a[1]]
                if r0 == 0:
                    pts, ns, ao = [pts[0], *pts[2:]], [ns[0], *ns[2:]], [ao[0], *ao[2:]]
                elif r1 == 0:
                    pts, ns, ao = pts[:3], ns[:3], ao[:3]
                s.poly(pts, mat=m, want=up(sum(t) / 2), ao=ao, normals=ns)

    def bar(s, a, b, half, mat, anchor=((0, 0, 0), (0, 0, 0)), sides=4, ao=1.0):
        """A thin rod between two points (offsets; anchors for each end)."""
        a, b = np.array(a, float), np.array(b, float)
        d = b - a
        d /= np.linalg.norm(d)
        u = np.cross(d, (0, 1, 0) if abs(d[1]) < 0.9 else (1, 0, 0))
        u /= np.linalg.norm(u)
        w = np.cross(d, u)
        for j in range(sides):
            t = [2 * math.pi * (j + e) / sides + math.pi / sides for e in (0, 1)]
            o = [math.cos(k) * u + math.sin(k) * w for k in t]
            p = lambda end, k: tuple((anchor[end][c], (a, b)[end][c] + half * o[k][c]) for c in range(3))
            s.poly([p(0, 0), p(0, 1), p(1, 1), p(1, 0)], mat, o[0] + o[1], ao, None if sides < 6 else [o[0], o[1], o[1], o[0]])


A = lambda a, o=0.0: (a, o)
FLUE = 0.074
TOP = 0.24  # of the crown over the city model's own box (its cap ends at 0.08)


def flues(n):
    return [(-0.5, 0.0), (0.5, 0.0)] if n == 2 else [(-0.64, 0.0), (0, 0.0), (0.64, 0.0)]


def crown(m, n, out, mat, near):
    """The top course with its flues, square holes going down into the dark."""
    y0, y1 = 0.09, TOP
    m.ring([(out, y0), (out, y1 - 0.012), (out - 0.012, y1)], mat, [0.7, 1, 1])
    xs = [A(-1, -(out - 0.012))]
    for a, o in flues(n):
        xs += [A(a, o - FLUE), A(a, o + FLUE)]
    xs.append(A(1, out - 0.012))
    zs = [A(-1, -(out - 0.012)), A(0, -FLUE), A(0, FLUE), A(1, out - 0.012)]
    for i in range(len(xs) - 1):
        for k in range(3):
            hole = k == 1 and i % 2 == 1
            if hole and not near:
                m.poly([(xs[i], A(0, y1), zs[1]), (xs[i + 1], A(0, y1), zs[1]), (xs[i + 1], A(0, y1), zs[2]), (xs[i], A(0, y1), zs[2])], SOOT, (0, 1, 0), 0.25)
            elif not hole:
                # Mortar laid to a fall, so that rain runs off.
                m.poly([(xs[i], A(0, y1), zs[k]), (xs[i + 1], A(0, y1), zs[k]), (xs[i + 1], A(0, y1), zs[k + 1]), (xs[i], A(0, y1), zs[k + 1])], SLAB, (0, 1, 0), 1)
            else:
                lo, hi, X, Z = y0 + 0.002, y1, (xs[i], xs[i + 1]), (zs[1], zs[2])
                for axis in (0, 2):
                    for e in (0, 1):
                        p = lambda t, v: ((X[e], A(0, v), Z[t]) if axis == 0 else (X[t], A(0, v), Z[e]))
                        want = [0, 0, 0]
                        want[axis] = 1 - 2 * e
                        m.poly([p(0, lo), p(1, lo), p(1, hi), p(0, hi)], SOOT, want, [0.05, 0.05, 0.7, 0.7])
                m.poly([(X[0], A(0, lo), Z[0]), (X[1], A(0, lo), Z[0]), (X[1], A(0, lo), Z[1]), (X[0], A(0, lo), Z[1])], SOOT, (0, 1, 0), 0.03)


def chimney(near):
    m = Mesh()
    b = 0.012  # clear of the city model's own block
    # The stack, from under the tiles to the head.
    for sx in (-1, 1):
        for z0, z1 in ((-1, 2), (2, 1)):
            zo = lambda z: A(z, 0 if z == 2 else z * b)
            m.poly([(A(sx, sx * b), A(1, -0.15), zo(z0)), (A(sx, sx * b), A(1, -0.15), zo(z1)), (A(sx, sx * b), A(0, -0.225), zo(z1)), (A(sx, sx * b), A(0, -0.225), zo(z0))], MASONRY, (sx, 0, 0))
    for sz in (-1, 1):
        m.poly([(A(-1, -b), A(1, -0.15), A(sz, sz * b)), (A(1, b), A(1, -0.15), A(sz, sz * b)), (A(1, b), A(0, -0.225), A(sz, sz * b)), (A(-1, -b), A(0, -0.225), A(sz, sz * b))], MASONRY, (0, 0, sz))
    # Sheet dressed up the brick and out over the tiles.
    up, out = 0.17, 0.15
    for sx in (-1, 1):
        for z0, z1 in ((-1, 2), (2, 1)):
            P = lambda z, o, h, far=0: (A(sx, sx * o), A(1, h), A(z, 0 if z == 2 else z * (b + far)))
            m.poly([P(z0, b, up), P(z1, b, up), P(z1, b + 0.012, up - 0.006), P(z0, b + 0.012, up - 0.006)], FLASHING, (sx * 0.2, 1, 0))
            m.poly([P(z0, b + 0.012, up - 0.006), P(z1, b + 0.012, up - 0.006), P(z1, b + 0.018, 0.035), P(z0, b + 0.018, 0.035)], FLASHING, (sx, 0, 0), [1, 1, 0.6, 0.6])
            m.poly([P(z0, b + 0.018, 0.035, out), P(z1, b + 0.018, 0.035, out), P(z1, out, 0.026, out), P(z0, out, 0.026, out)], FLASHING, (0, 1, 0), [0.6, 0.6, 1, 1])
            if near:
                m.poly([P(z0, out, 0.026, out), P(z1, out, 0.026, out), P(z1, out + 0.004, -0.05, out), P(z0, out + 0.004, -0.05, out)], FLASHING, (sx, 0, 0), 0.7)
    for sz in (-1, 1):
        P = lambda x, o, h, w=0: (A(x, x * (b + 0.012 + w)), A(1, h), A(sz, sz * o))
        m.poly([P(-1, b, up), P(1, b, up), P(1, b + 0.012, up - 0.006), P(-1, b + 0.012, up - 0.006)], FLASHING, (0, 1, sz * 0.2))
        m.poly([P(-1, b + 0.012, up - 0.006), P(1, b + 0.012, up - 0.006), P(1, b + 0.02, 0.04), P(-1, b + 0.02, 0.04)], FLASHING, (0, 0, sz), [1, 1, 0.6, 0.6])
        m.poly([P(-1, b + 0.02, 0.04), P(1, b + 0.02, 0.04), P(1, out + 0.05, 0.03), P(-1, out + 0.05, 0.03)], FLASHING, (0, 1, 0), [0.6, 0.6, 1, 1])
        if near:
            m.poly([P(-1, out + 0.05, 0.03), P(1, out + 0.05, 0.03), P(1, out + 0.054, -0.06), P(-1, out + 0.054, -0.06)], FLASHING, (0, 0, sz), 0.7)
    # 1: a head corbelled out in three courses, the lowest a rowlock.
    m.part = 1
    e = 0.008 if near else 0
    steps = [(0.030, -0.225, -0.150), (0.062, -0.150, -0.075), (0.092, -0.075, 0.09)]
    prof, aos, last = [], [], b
    for o, y0, y1 in steps:
        prof += [(last, y0), (o - e, y0)] + ([(o, y0 + e)] if near else []) + [(o, y1 - e)] + ([(o - e, y1)] if near else [])
        aos += [0.45, 0.6] + ([0.75] if near else []) + [1] + ([1] if near else [])
        last = o - e
    prof.append((0.0, 0.0901))
    aos.append(0.8)
    m.ring(prof, MASONRY, aos)
    # 2: a plain stack under a cast slab with a drip.
    m.part = 2
    m.ring([(b, -0.225), (b, -0.03)], MASONRY, [1, 0.6])
    m.ring([(b, -0.03), (0.085, -0.03), (0.085, -0.022), (0.105, -0.022), (0.105, 0.07), (0.093, 0.082), (0, 0.0901)], SLAB, [0.4, 0.5, 0.5, 0.7, 1, 1, 0.8])
    # 3, 4: the crown with two flues or three.
    for part, n in ((3, 2), (4, 3)):
        m.part = part
        crown(m, n, 0.03, MASONRY, near)
    # 5-6, 7-9: clay pots; 10-11, 12-14: steel liners with a hat.
    part = 5
    sides = 12 if near else 6
    for n in (2, 3):
        for a, o in flues(n):
            m.part = part
            part += 1
            if near:
                m.lathe(A(a, o), A(0), [(0.150, 0.0), (0.112, 0.05)], SLAB, sides, [0.8, 0.8], A(0, TOP))
                m.lathe(A(a, o), A(0), [(0.110, 0.03), (0.092, 0.30), (0.108, 0.315), (0.112, 0.345), (0.104, 0.36), (0.083, 0.36), (0.075, 0.15), (0, 0.15)], [CLAY] * 5 + [SOOT] * 2, sides, [0.7, 1, 0.8, 1, 1, 1, 0.1, 0.05], A(0, TOP))
            else:
                m.lathe(A(a, o), A(0), [(0.115, 0.0), (0.098, 0.36), (0.0, 0.34)], [CLAY, SOOT], sides, [0.8, 1, 0.3], A(0, TOP))
    for n in (2, 3):
        for a, o in flues(n):
            m.part = part
            part += 1
            if near:
                m.lathe(A(a, o), A(0), [(0.118, 0.004), (0.112, 0.012), (0.081, 0.018)], STEEL, sides, None, A(0, TOP))
                m.lathe(A(a, o), A(0), [(0.080, 0.0), (0.080, 0.215), (0.086, 0.22), (0.086, 0.245), (0.080, 0.25), (0.076, 0.25), (0.074, 0.05), (0, 0.05)], [STEEL] * 5 + [SOOT] * 2, sides, [0.8, 1, 1, 1, 1, 0.8, 0.1, 0.05], A(0, TOP))
                m.lathe(A(a, o), A(0), [(0.02, 0.36), (0.148, 0.327), (0.152, 0.322), (0.150, 0.332), (0.0, 0.40)], STEEL, sides, [0.4, 0.5, 0.8, 1, 1], A(0, TOP))
                for t in (0.5, 2.6, 4.7):
                    c, d = math.cos(t), math.sin(t)
                    m.bar((o + 0.083 * c, TOP + 0.2, 0.083 * d), (o + 0.118 * c, TOP + 0.338, 0.118 * d), 0.007, STEEL, ((a, 0, 0), (a, 0, 0)))
            else:
                m.lathe(A(a, o), A(0), [(0.085, 0.0), (0.085, 0.27)], STEEL, sides, [0.7, 0.6], A(0, TOP))
                m.lathe(A(a, o), A(0), [(0.150, 0.325), (0.0, 0.40)], STEEL, sides, None, A(0, TOP))
    # 15: a curved sheet on four legs over the whole head.
    m.part = 15
    N = 6 if near else 2
    arc = lambda t: (t, (TOP + 0.40 + 0.09 * math.cos(t * math.pi / 2)))
    for k in range(N):
        (t0, h0), (t1, h1) = arc(-1 + 2 * k / N), arc(-1 + 2 * (k + 1) / N)
        for d, want in ((0.0, 1), (-0.006, -1)):
            P = lambda x, t, h: (A(x, x * 0.07), A(0, h + d), A(t, t * 0.09))
            nn = [(0, want, want * t * 0.45) for t in (t0, t0, t1, t1)]
            m.poly([P(-1, t0, h0), P(1, t0, h0), P(1, t1, h1), P(-1, t1, h1)], SHEET, (0, want, 0), 1 if want > 0 else 0.45, nn)
    for sx in (-1, 1):
        for sz in (-1, 1):
            m.bar((sx * -0.03, TOP - 0.02, sz * -0.01), (sx * 0.0, TOP + 0.405, sz * 0.03), 0.013 if near else 0.02, IRON, ((sx, 0, sz), (sx, 0, sz)))
    if near:
        # 16: the sweep's little iron door, with its frame and catch.
        m.part = 16
        P = lambda x0, x1, y0, y1, z0, z1, mat: m.box((A(0, x0), A(0, x1)), (A(1, y0), A(1, y1)), (A(1, z0), A(1, z1)), mat, "z")
        P(-0.125, 0.125, 0.30, 0.66, 0.005, 0.022, IRON)
        P(-0.10, 0.10, 0.325, 0.635, 0.01, 0.034, IRON)
        P(0.06, 0.085, 0.46, 0.50, 0.03, 0.05, IRON)
        for y in (0.38, 0.56):
            P(-0.115, -0.09, y, y + 0.045, 0.02, 0.042, IRON)
        # 17: iron bands that hold a tired stack together.
        m.part = 17
        for y in (-0.36, -0.72):
            m.ring([(b, y), (b + 0.007, y), (b + 0.007, y + 0.045), (b, y + 0.045)], IRON, [0.6, 0.8, 1, 1])
        for sx in (-1, 1):
            for sz in (-1, 1):
                m.box((A(sx, sx * (b + 0.006) - 0.022), A(sx, sx * (b + 0.006) + 0.022)), (A(0, -0.78), A(0, -0.27)), (A(sz, sz * (b + 0.006) - 0.022), A(sz, sz * (b + 0.006) + 0.022)), IRON)
    # 19: a flat slab on short legs over the flues, against the rain.
    m.part = 19
    y0 = TOP + 0.15
    for sx in (-1, 1):
        for sz in (-1, 1):
            m.box((A(sx, -sx * 0.02 - 0.045), A(sx, -sx * 0.02 + 0.045)), (A(0, TOP - 0.01), A(0, y0)), (A(sz, -sz * 0.02 - 0.045), A(sz, -sz * 0.02 + 0.045)), MASONRY, "yY", 0.7)
    m.box((A(-1, -0.085), A(1, 0.085)), (A(0, y0), A(0, y0 + 0.055)), (A(-1, -0.085), A(1, 0.085)), SLAB, under=0.3)
    # 18: a lightning rod in two eyes, and its wire down to the roof.
    m.part = 18
    X, Z = b + 0.05, 0.10
    side = lambda y0, y1, h, a0=0, a1=0, n=4: m.bar((X, y0, Z), (X, y1, Z), h, IRON, ((1, a0, 0), (1, a1, 0)), n)
    if near:
        side(-0.62, 0.95, 0.009, n=5), side(0.95, 1.35, 0.005), side(0.05, -0.62, 0.004, 1, 0, 3)
        for y in (-0.56, -0.30):
            m.bar((b - 0.01, y, Z), (X, y, Z), 0.007, IRON, ((1, 0, 0), (1, 0, 0)))
    else:
        side(-0.62, 1.35, 0.011, n=3)
    return m


def aerial(near):
    """A television aerial on a tube clamped to the stack. The origin is on the mast near the
    stack's head, x where it looks; half.x is half the boom of the upper one."""
    m = Mesh((0.55, 0.1), 0)
    top = 1.9
    m.bar((0, -0.75, 0), (0, top, 0), 0.019 if near else 0.021, STEEL, sides=8 if near else 3)

    def boom(y, start, end, h):
        for k in range(4):
            t = [math.pi / 2 * (k + e) for e in (-0.5, 0.5)]
            p = [(A(0, y + h * math.sin(u)), A(0, h * math.cos(u))) for u in t]
            m.poly([(A(start), *p[0]), (A(end), *p[0]), (A(end), *p[1]), (A(start), *p[1])], STEEL, (0, math.sin(sum(t) / 2), math.cos(sum(t) / 2)))

    def yagi(y, start, end, sizes, h):
        rod = (lambda a, b, r, f, n=4: m.bar(a, b, r, STEEL, f, n)) if near else (lambda a, b, r, f, n=3: m.bar(a, b, r * 1.35, STEEL, f, 3))
        boom(y, start, end, h)
        for k, w in enumerate(sizes):
            a = start + (end - start) * (0.03 + 0.94 * k / (len(sizes) - 1))
            rod((0, y + h, -w), (0, y + h, w), 0.0045 if near else 0.007, ((a, 0, 0), (a, 0, 0)))
    # 1: the common one for UHF, a mesh reflector behind and a looped dipole.
    m.part = 1
    yagi(top - 0.09, -0.62, 1.35, [0.16] * 2 + [0.15, 0.145, 0.14, 0.135, 0.13, 0.125, 0.12, 0.115] if near else [0.16, 0.15, 0.135, 0.12], 0.011)
    for s in (-1, 1):
        for k in range(4 if near else 2):
            d = 0.05 + (0.055 if near else 0.12) * k
            m.bar((-d * 0.55, top - 0.09 + s * d, -0.21), (-d * 0.55, top - 0.09 + s * d, 0.21), 0.0045 if near else 0.007, STEEL, ((-0.62, 0, 0), (-0.62, 0, 0)), 4 if near else 3)
    if near:
        m.box((A(-0.42, -0.03), A(-0.42, 0.03)), (A(0, top - 0.085), A(0, top - 0.04)), (A(0, -0.03), A(0, 0.03)), RUBBER)
        for s in (-1, 1):
            m.bar((0, top - 0.055, s * 0.03), (0, top - 0.055, s * 0.15), 0.005, STEEL, ((-0.42, 0, 0), (-0.42, 0, 0)))
            m.bar((0, top - 0.02, s * 0.0), (0, top - 0.02, s * 0.15), 0.005, STEEL, ((-0.42, 0, 0), (-0.42, 0, 0)))
            m.bar((0, top - 0.055, s * 0.15), (0, top - 0.02, s * 0.15), 0.005, STEEL, ((-0.42, 0, 0), (-0.42, 0, 0)))
    # 2: the old one for VHF below it, with elements as wide as a man's reach.
    m.part = 2
    yagi(top - 0.62, -0.95, 0.95, [0.84, 0.74, 0.70, 0.66] if near else [0.84, 0.72, 0.66], 0.012)
    m.part = 0
    if near:
        # Clamps, the amplifier's box and the cable down the tube.
        for y in (-0.62, -0.22):
            m.box((A(0, -0.034), A(0, 0.034)), (A(0, y), A(0, y + 0.03)), (A(0, -0.034), A(0, 0.034)), IRON)
        for y in (top - 0.11, top - 0.64):
            m.box((A(0, -0.03), A(0, 0.03)), (A(0, y), A(0, y + 0.045)), (A(0, -0.026), A(0, 0.026)), STEEL)
        m.box((A(0, 0.018), A(0, 0.06)), (A(0, 0.82), A(0, 0.93)), (A(0, -0.04), A(0, 0.04)), RUBBER)
        m.bar((0.012, -0.72, 0.021), (0.012, top - 0.12, 0.021), 0.0045, RUBBER, sides=3)
    return m


def window(near):
    """A pivot window: flashing dressed to the tiles, clad frame, rubber, glass set back."""
    m = Mesh((0.4, 0.6), 0)
    y = lambda v: (0, v)
    if near:
        prof = [(0.125, 0.006), (0.115, 0.030), (0.030, 0.038), (0.022, 0.060), (0.012, 0.062), (0.012, 0.108), (0.004, 0.116),
                (-0.024, 0.116), (-0.026, 0.104), (-0.031, 0.104), (-0.033, 0.114), (-0.062, 0.112), (-0.070, 0.104), (-0.071, 0.088), (-0.078, 0.080)]
        mats = [FLASHING] * 4 + [FRAME] * 3 + [RUBBER] * 2 + [FRAME] * 4 + [RUBBER]
        aos = [0.8, 1, 0.7, 0.7, 0.8, 1, 1, 0.9, 0.2, 0.2, 0.9, 1, 0.9, 0.5, 0.5]
    else:
        prof, mats, aos = [(0.12, 0.01), (0.012, 0.04), (0.012, 0.11), (-0.066, 0.11), (-0.075, 0.08)], [FLASHING, FRAME, FRAME, RUBBER], [0.8, 0.8, 1, 0.9, 0.5]
    m.ring(prof, mats, aos, y)
    g = -0.0775
    m.poly([(A(-1, -g), A(0, 0.081), A(-1, -g)), (A(1, g), A(0, 0.081), A(-1, -g)), (A(1, g), A(0, 0.081), A(1, g)), (A(-1, -g), A(0, 0.081), A(1, g))], GLASS, (0, 1, 0))
    # The cover over the pivot side, thicker than the rest.
    m.box((A(-1, -0.018), A(1, 0.018)), (A(0, 0.05), A(0, 0.138)), (A(-1, -0.03), A(-1, 0.062)), FRAME, "y", 1)
    if near:
        m.box((A(-1, 0.10), A(1, -0.10)), (A(0, 0.10), A(0, 0.122)), (A(-1, 0.062), A(-1, 0.080)), RUBBER, "yz", 0.7)
    # The apron below, soft sheet pressed into the hollows of the tiles.
    n = 12 if near else 1
    P = lambda t, z, h: (A(t, t * 0.10), A(0, h), A(1, z))
    wave = lambda k: 0.030 + 0.0035 * math.sin(k * 2.2) * (near and 1)
    for k in range(n):
        t0, t1 = -1 + 2 * k / n, -1 + 2 * (k + 1) / n
        m.poly([P(t0, 0.03, 0.040), P(t1, 0.03, 0.040), P(t1, 0.24, wave(k + 1)), P(t0, 0.24, wave(k))], FLASHING, (0, 1, 0), [0.7, 0.7, 1, 1])
        if near:
            m.poly([P(t0, 0.24, wave(k)), P(t1, 0.24, wave(k + 1)), P(t1, 0.243, 0.0), P(t0, 0.243, 0.0)], FLASHING, (0, 0, 1), 0.6)
    # 1: a roller shutter's housing and its rails.
    m.part = 1
    m.box((A(-1, -0.03), A(1, 0.03)), (A(0, 0.05), A(0, 0.215)), (A(-1, -0.10), A(-1, 0.07)), FRAME, "y", 1)
    for sx in (-1, 1):
        m.box((A(sx, sx * 0.0 - 0.02), A(sx, sx * 0.0 + 0.02)), (A(0, 0.10), A(0, 0.145)), (A(-1, 0.07), A(1, -0.02)), FRAME, "y", 1)
    # 2, 3: glazing bars of an old iron skylight, two panes or three.
    for part, at in ((2, (0,)), (3, (-0.34, 0.34))):
        m.part = part
        for a in at:
            m.box((A(a, -0.013), A(a, 0.013)), (A(0, 0.075), A(0, 0.100)), (A(-1, 0.07), A(1, -0.07)), FRAME, "yzZ", 1)
    # 4: a blind drawn halfway behind the glass is left to the shader.
    return m


def dormer(near):
    """A small gabled dormer: plastered front, sheet cheeks and roof. The origin is the
    foot of the front on the roof; z points out of it. 1.25 m wide, 1.55 m to the ridge."""
    m = Mesh((0.625, 0.5), 0.8)
    W, H, G, f = 0.64, 1.15, 1.55, 0.012
    P = lambda x, y, z=f: (A(0, x), A(0, y), A(0, z))
    R = lambda x, y, z=0: (A(0, x), A(2, y), A(0, z))  # on the roof at that height
    # The front, with an opening 0.80 by 0.86 whose reveal is 9 cm deep.
    x, lo, hi, d = 0.37, 0.20, 1.02, 0.10
    F = f + d  # the front stands proud of the old one, so that the reveal is real
    fr = lambda *q: m.poly([P(a, b, F) for a, b in q], WALL, (0, 0, 1))
    fr((-W, -0.12), (W, -0.12), (W, lo), (-W, lo)); fr((-W, lo), (-x, lo), (-x, hi), (-W, hi)); fr((x, lo), (W, lo), (W, hi), (x, hi))
    fr((-W, hi), (W, hi), (W, H), (-W, H)); fr((-W, H), (W, H), (0, G))
    for (a, b), (c, e), want in (((-x, lo), (-x, hi), (1, 0, 0)), ((x, lo), (x, hi), (-1, 0, 0)), ((-x, hi), (x, hi), (0, -1, 0)), ((-x, lo), (x, lo), (0, 1, 0))):
        m.poly([P(a, b, f + 0.004), P(c, e, f + 0.004), P(c, e, F), P(a, b, F)], WALL, want, [0.4, 0.4, 0.8, 0.8])
    m.poly([P(-x, lo, f + 0.028), P(x, lo, f + 0.028), P(x, hi, f + 0.028), P(-x, hi, f + 0.028)], GLASS, (0, 0, 1))
    if near:
        # Timber casements: frame, mullion, a bar across at two thirds.
        t = 0.055
        B = lambda x0, x1, y0, y1, z1: m.box((A(0, x0), A(0, x1)), (A(0, y0), A(0, y1)), (A(0, f + 0.01), A(0, f + z1)), PAINT, "z", 0.9, 0.7)
        B(-x, -x + t, lo, hi, 0.055); B(x - t, x, lo, hi, 0.055); B(-x, x, lo, lo + t, 0.055); B(-x, x, hi - t, hi, 0.055)
        B(-0.045, 0.045, lo, hi, 0.062); B(-x, x, 0.72, 0.75, 0.05)
        # Surround, and a sill of folded sheet.
        for q in ((-x - 0.07, -x, lo, hi + 0.07), (x, x + 0.07, lo, hi + 0.07), (-x - 0.07, x + 0.07, hi, hi + 0.07)):
            m.box((A(0, q[0]), A(0, q[1])), (A(0, q[2]), A(0, q[3])), (A(0, F), A(0, F + 0.018)), WALL, "z")
        m.poly([P(-x - 0.09, lo + 0.012, f + 0.05), P(x + 0.09, lo + 0.012, f + 0.05), P(x + 0.09, lo - 0.02, F + 0.05), P(-x - 0.09, lo - 0.02, F + 0.05)], SHEET, (0, 1, 0))
        m.poly([P(-x - 0.09, lo - 0.02, F + 0.05), P(x + 0.09, lo - 0.02, F + 0.05), P(x + 0.09, lo - 0.045, F + 0.05), P(-x - 0.09, lo - 0.045, F + 0.05)], SHEET, (0, 0, 1))
        m.poly([P(-x - 0.09, lo - 0.045, F + 0.05), P(x + 0.09, lo - 0.045, F + 0.05), P(x + 0.09, lo - 0.04, F), P(-x - 0.09, lo - 0.04, F)], SHEET, (0, -1, 0), 0.5)
    for s in (-1, 1):
        # Cheeks in sheet, then the roof with its overhang, verge board and drip.
        m.poly([P(s * W, -0.12, F), P(s * W, H, F), R(s * W, H), R(s * W, -0.1)], SHEET, (s, 0, 0), [0.7, 0.8, 0.8, 0.7])
        e, k = 0.11, (G - H) / 0.625
        eave, y0, top = W + e, H - k * (e + W - 0.625) + 0.045, G + 0.045
        o = F + 0.13
        nn = (s * k, 1, 0)
        m.poly([P(s * eave, y0, o), P(0, top, o), R(0, top, 0.02), R(s * eave, y0, 0.02)], SHEET, nn)
        m.poly([P(s * eave, y0 - 0.035, o), P(0, top - 0.035, o), P(0, top - 0.035, F), P(s * eave, y0 - 0.035, F)], TIMBER, (-s * k, -1, 0), [0.6, 0.6, 0.4, 0.4])
        m.poly([P(s * eave, y0, o), P(0, top, o), P(0, top - 0.10, o), P(s * eave, y0 - 0.10, o)], PAINT, (0, 0, 1))
        m.poly([P(s * eave, y0, o), R(s * eave, y0), R(s * eave, y0 - 0.05), P(s * eave, y0 - 0.05, o)], SHEET, (s, 0, 0), 0.9)
        m.poly([P(s * eave, y0 - 0.05, o), R(s * eave, y0 - 0.05), R(s * W, y0 - 0.02), P(s * W, y0 - 0.02, o)], SHEET, (0, -1, 0), 0.45)
        if near:
            # Standing seams, one every 45 cm back from the front, and the flashed foot.
            for z in (o - 0.45, o - 0.90):
                m.poly([P(s * eave, y0 + 0.024, z), P(0, top + 0.024, z), P(0, top, z + 0.012), P(s * eave, y0, z + 0.012)], SHEET, (0, 0.2, 1))
                m.poly([P(s * eave, y0 + 0.024, z), P(0, top + 0.024, z), P(0, top, z - 0.012), P(s * eave, y0, z - 0.012)], SHEET, (0, 0.2, -1))
            m.poly([P(s * (W + 0.002), 0.03, F), R(s * (W + 0.002), G * 0.72, 0.035), R(s * (W + 0.13), G * 0.72, 0.035), P(s * (W + 0.13), 0.03, F)], FLASHING, (0, 1, 0), 0.8)
    m.bar((0, G + 0.052, F + 0.13), (0, G + 0.052, 0), 0.022, SHEET, ((0, 0, 0), (0, 2, 0)), 6 if near else 4)
    # The apron in front.
    m.poly([(A(0, -W - 0.13), A(1, 0.05), A(0, F)), (A(0, W + 0.13), A(1, 0.05), A(0, F)), (A(0, W + 0.13), A(1, 0.03), A(0, F + 0.17)), (A(0, -W - 0.13), A(1, 0.03), A(0, F + 0.17))], FLASHING, (0, 1, 0.5), [0.6, 0.6, 1, 1])
    return m


def dish(near):
    """A 70 cm dish on its bracket; z is where it looks, tilted 32 degrees up. The origin
    is the foot of the mast."""
    m = Mesh((0.3, 0.3), 0)
    c, s = math.cos(math.radians(24)), math.sin(math.radians(24))
    turn = lambda x, y, z: (x, 0.62 + y * c + z * s, 0.10 - y * s + z * c)
    P = lambda q: tuple(A(0, v) for v in turn(*q))
    N, rings = (18, 4) if near else (8, 1)
    bowl = lambda r: 0.10 * (r / 0.35) ** 2
    for back in (0, 1):
        for k in range(rings):
            r0, r1 = 0.35 * k / rings, 0.35 * (k + 1) / rings
            for j in range(N):
                t = [2 * math.pi * (j + e) / N for e in (0, 1)]
                q = [(r0 * math.cos(a), 1.08 * r0 * math.sin(a), bowl(r0) - 0.008 * back) for a in t] + [(r1 * math.cos(a), 1.08 * r1 * math.sin(a), bowl(r1) - 0.008 * back) for a in t[::-1]]
                q = q[1:] if k == 0 else q
                want = np.array(turn(0, 0, -1 if back else 1)) - np.array(turn(0, 0, 0))
                m.poly([P(v) for v in q], FRAME, want, 0.8 if back else 1)
    m.bar((0, -0.25, 0), (0, 0.72, 0), 0.021, STEEL, sides=8 if near else 4)
    m.bar(turn(0, 0, 0), (0, 0.62, 0), 0.03, STEEL)
    if near:
        m.bar(turn(0, -0.37, 0.10), turn(0, -0.10, 0.42), 0.011, STEEL)
        m.bar(turn(0, -0.12, 0.40), turn(0, -0.02, 0.33), 0.030, RUBBER, sides=8)
        m.poly([P((0.03 * math.cos(a), -0.02 + 0.03 * math.sin(a), 0.33)) for a in np.arange(8) * math.pi / 4], PAINT, np.array(turn(0, 0, -1)) - np.array(turn(0, 0, 0)))
        m.box((A(0, -0.07), A(0, 0.07)), (A(0, 0.55), A(0, 0.70)), (A(0, 0.02), A(0, 0.05)), STEEL)
    return m


def walkway(near):
    """The sweep's plank along the ridge, on iron trestles standing on both slopes. The
    origin is the ridge at its middle; it reaches half.x either way."""
    m = Mesh((1.2, 0.17), 0.8)
    y = 0.30
    for k in range(2):
        z0 = -0.165 + 0.17 * k
        m.box((A(-1, 0.012 * k), A(1, -0.03 * k)), (A(0, y), A(0, y + 0.036)), (A(0, z0), A(0, z0 + 0.158)), TIMBER)
    for a in (-0.82, 0, 0.82) if near else (-0.8, 0.8):
        for s in (-1, 1):
            m.bar((0, y - 0.015, s * 0.10), (0, 0.03, s * 0.34), 0.012, IRON, ((a, 0, 0), (a, 1, 0)))
        m.bar((0, y - 0.012, -0.19), (0, y - 0.012, 0.19), 0.014, IRON, ((a, 0, 0), (a, 0, 0)))
        if near:
            for s in (-1, 1):
                m.bar((0, 0.028, s * 0.22), (0, 0.020, s * 0.50), 0.011, IRON, ((a, 1, 0), (a, 1, 0)))
    return m


def guard(near):
    """A snow guard: a low iron grating on hooks, along the eaves. Reaches half.x either way
    from the origin; the roof falls to z."""
    m = Mesh((3.0, 0.1), 0.8)
    for y in (0.055, 0.115, 0.175) if near else (0.06, 0.165):
        rail(m, y, 0.008 if near else 0.014)
    n = 9 if near else 3
    for k in range(n):
        a = -0.97 + 1.94 * k / (n - 1)
        m.box((A(a, -0.004), A(a, 0.004)) if near else (A(a, -0.01), A(a, 0.01)), (A(0, 0.0), A(0, 0.20)), (A(0, -0.014), A(0, 0.014)), IRON, "yY" if not near else "y")
        if near:
            m.bar((0, 0.17, 0), (0, 0.018, -0.24), 0.007, IRON, ((a, 0, 0), (a, 1, 0)))
    return m


def gutter(near):
    """A half-round sheet gutter hung under the eaves. The origin is the roof's lower edge at
    its middle; it reaches half.x either way, and the roof falls to z."""
    m = Mesh((3.0, 0.1), 0.8)
    R, cy, cz = 0.075, -0.045, 0.055
    n = 8 if near else 4
    arc = [math.pi * (1 + k / n) for k in range(n + 1)]
    spot = lambda t, r: (cy + r * math.sin(t), cz + r * math.cos(t))

    def strip(x0, x1, r, sign, mat, ao):
        for t0, t1 in zip(arc, arc[1:]):
            q = [(*x, *spot(t, r)) for t, xs in ((t0, (x0, x1)), (t1, (x1, x0))) for x in xs]
            pts = [((a, o), (0, y), (0, z)) for a, o, y, z in q]
            out = lambda t: (0, sign * math.sin(t), sign * math.cos(t))
            shade = lambda t: ao if ao else 0.55 + 0.42 * math.sin(t)
            m.poly(pts, mat, out((t0 + t1) / 2), [shade(t0)] * 2 + [shade(t1)] * 2, [out(t0), out(t0), out(t1), out(t1)])

    strip(A(-1), A(1), R, 1, SHEET, 0.8)
    strip(A(-1), A(1), R - 0.003, -1, SHEET, None)
    # The sheet under the last tiles that leads the water in.
    m.poly([(A(-1), A(1, 0.012), A(0, -0.10)), (A(1), A(1, 0.012), A(0, -0.10)), (A(1), A(0, -0.012), A(0, 0.03)), (A(-1), A(0, -0.012), A(0, 0.03))], SHEET, (0, 1, 0.4))
    if near:
        # The rolled front edge, the stopped ends of the run (1 and 2) and a strap every 85 cm.
        bead(m, cy + 0.002, cz + R, 0.008)
        for e in (-1, 1):
            m.part = 1 if e < 0 else 2
            m.poly([(A(e), A(0, y), A(0, z)) for y, z in (spot(t, R) for t in arc)], SHEET, (e, 0, 0), 0.8)
            m.poly([(A(e, -0.002 * e), A(0, y), A(0, z)) for y, z in (spot(t, R) for t in arc)], SHEET, (-e, 0, 0), 0.6)
        m.part = 0
        for k in range(7):
            a = -0.96 + 1.92 * k / 6
            strip(A(a, -0.014), A(a, 0.014), R + 0.005, 1, IRON, 0.8)
    return m


def bead(m, y, z, h):
    for k in range(4):
        t0, t1 = math.pi / 2 * (k - 0.5), math.pi / 2 * (k + 0.5)
        p = lambda t: (A(0, y + h * math.sin(t)), A(0, z + h * math.cos(t)))
        m.poly([(A(-1), *p(t0)), (A(1), *p(t0)), (A(1), *p(t1)), (A(-1), *p(t1))], SHEET, (0, math.sin((t0 + t1) / 2), math.cos((t0 + t1) / 2)))


def rail(m, y, h):
    for (y0, z0), (y1, z1), want in (((h, -h), (h, h), (0, 1, 0)), ((h, h), (-h, h), (0, 0, 1)), ((-h, h), (-h, -h), (0, -1, 0)), ((-h, -h), (h, -h), (0, 0, -1))):
        m.poly([(A(-1), A(0, y + y0), A(0, z0)), (A(1), A(0, y + y0), A(0, z0)), (A(1), A(0, y + y1), A(0, z1)), (A(-1), A(0, y + y1), A(0, z1))], IRON, want)


def build():
    kinds = (("CHIMNEY", chimney), ("WINDOW", window), ("DORMER", dormer), ("DISH", dish), ("WALKWAY", walkway), ("GUARD", guard), ("GUTTER", gutter), ("AERIAL", aerial),
             *((name, lambda near, make=make: make(near, Mesh)) for name, make in flat.KINDS))
    v, i, table = [], [], []
    for name, make in kinds:
        row = []
        for near in (True, False):
            m = make(near)
            row.append((len(i), len(m.i)))
            i += [len(v) + k for k in m.i]
            v += m.v
        table.append((name, row))
        print(name, [n // 3 for _, n in row], "triangles")
    v = np.array(v, "<f4")
    # Halves for what is measured in metres, bytes for the rest.
    data = np.zeros(len(v), np.dtype([("anchor", "<f2", 4), ("offset", "<f2", 4), ("up", "i1", 4), ("kind", "u1", 4)]))
    data["anchor"], data["offset"] = v[:, :4], v[:, 4:8]
    data["up"][:, :3] = np.round(v[:, 8:11] * 127)
    data["kind"][:, 0] = v[:, 11]
    blob = data.tobytes() + np.array(i, "<u2").tobytes()
    blob += b"\0" * (-len(blob) % 4)
    (root / "rust/assets/roof-fittings.bin").write_bytes(blob)
    assert len(v) < 65536
    out = root / "rust/crates/sop-render/src/roof_fittings"
    out.mkdir(exist_ok=True)
    (out / "table.rs").write_text("// Written by assets/roof-fittings/build.py. Per kind: first index and count, near then far.\n"
        f"pub const VERTICES: usize = {len(v)};\npub const INDICES: usize = {len(i)};\npub const RANGES: [[[u32; 2]; 2]; {len(table)}] = [\n"
        + "".join(f"    [[{a}, {b}], [{c}, {d}]], // {name}\n" for name, ((a, b), (c, d)) in table) + "];\n", newline="\n")
    print(len(v), "vertices,", len(blob), "bytes")


if __name__ == "__main__":
    build()
