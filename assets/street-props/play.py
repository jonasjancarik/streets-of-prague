"""Prague's playgrounds and outdoor gyms.

Every piece stands on y = 0 and lies on its own soft ground: rubber tiles or fine gravel with
an edging, sunk a little so that a slope doesn't lift it. Painted sheet and panels take the
playground's colour (RUSTY below 0 in props.wgsl), the picket fence one of the old paints. Most
frames are larch or robinia on zinc shoes, as the makers sell them to the city's districts.
"""
import math, random
import kit
from kit import *
from city import bolt
from garden import shade
from fence import laths, latch

PAINTED = 22
LARCH, ROBINIA, ZINC, DARK, ROPE = 0x9A7448, 0x8F7C5E, 0xA4A8A8, 0x222526, 0x8E2A22
RUBBER_RED, RUBBER_GREEN, GRAVEL = 0x6E3D30, 0x3F5A41, 0x968F84
# The grain of timber: along x, upright, along z.
ALONG, UP, DEEP = 0.8, 0.5, 0.2
TINTED = -0.14  # a panel in the playground's colour, a little scratched


def panel(m, outline, z, thick, colour, mat=RUSTY, param=TINTED, holes=()):
    """A sheet cut along `outline` (x, y), its front at z + thick / 2; `holes` go through."""
    from mathutils import Vector
    from mathutils.geometry import tessellate_polygon
    loops = [[(float(p[0]), float(p[1])) for p in loop] for loop in (outline, *holes)]
    area = lambda loop: sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(loop, loop[1:] + loop[:1]))
    loops = [loop if (area(loop) > 0) == (k == 0) else loop[::-1] for k, loop in enumerate(loops)]
    points = [p for loop in loops for p in loop]
    f, b = z + thick / 2, z - thick / 2
    for t in tessellate_polygon([[Vector((x, y, 0)) for x, y in loop] for loop in loops]):
        q = [points[i] for i in t]
        if (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]) < 0:
            q = q[::-1]
        m.poly([(x, y, f) for x, y in q], colour, mat, param)
        m.poly([(x, y, b) for x, y in q[::-1]], colour, mat, param)
    for loop in loops:
        for p, q in zip(loop, loop[1:] + loop[:1]):
            m.poly([(*p, b), (*q, b), (*q, f), (*p, f)], shade(colour, 0.8), mat, param)


def disc(x, y, r, n=20):
    n = kit.sides_of(n)
    return [(x + r * math.cos(math.tau * k / n), y + r * math.sin(math.tau * k / n)) for k in range(n)]


def flat(points, steps=3):
    """A rounded outline through the points, closed."""
    q = [(x / 100, y / 100, 0) for x, y in points]
    s = smooth([*q, q[0]], steps)
    return [(p[0], p[1]) for p in s[:-1]]


def bed(m, x0, x1, z0, z1, kind, far, worn=(), seed=1):
    """The soft ground under a piece, `worn` being hollows (x, z, radius, depth)."""
    e = 0.06
    tiles = kind == "rubber"
    top = 0.03 if tiles else 0.055
    if far:  # over its edging, whose shade would fall on all of it
        m.box((x0, -0.3, z0), (x1, top, z1), 0x9A968C if tiles else 0x86694A, STONE if tiles else WOOD, 0.85 if tiles else ALONG, skip="-y")
        y, e = top + 0.012, 0.08
        two = tiles and abs(math.sin(seed * 1.7)) < 0.6
        m.box((x0 + e, top - 0.01, z0 + e), (x1 - e, y, z1 - e), RUBBER_RED if tiles else GRAVEL, RUBBER if tiles else SAND, 0.92, skip=("-y", "+y") if two else "-y")
        if two:  # red and green, four at a time
            u, v = x0 + e, z0 + e
            n, k = max(1, round((x1 - x0 - 2 * e) / 0.5)), max(1, round((z1 - z0 - 2 * e) / 0.5))
            a, b = (x1 - x0 - 2 * e) / n, (z1 - z0 - 2 * e) / k
            for i in range(0, n, 2):
                for j in range(0, k, 2):
                    p, q, s, t = u + i * a, u + min(n, i + 2) * a, v + j * b, v + min(k, j + 2) * b
                    m.poly([(p, y, t), (q, y, t), (q, y, s), (p, y, s)], RUBBER_RED if (i // 2 + j // 2) % 3 else RUBBER_GREEN, RUBBER, 0.92)
        return
    for a, b in (((x0, z0), (x1, z0 + e)), ((x0, z1 - e), (x1, z1)), ((x0, z0 + e), (x0 + e, z1 - e)), ((x1 - e, z0 + e), (x1, z1 - e))):
        m.box((a[0], -0.3, a[1]), (b[0], top + 0.012, b[1]), 0x9A968C if tiles else 0x86694A, STONE if tiles else WOOD, 0.85 if tiles else ALONG if b[0] - a[0] > b[1] - a[1] else DEEP, bevel=0.008, skip="-y")
    x0, x1, z0, z1 = x0 + e, x1 - e, z0 + e, z1 - e
    if tiles:
        r = random.Random(seed)
        n, k = max(1, round((x1 - x0) / 0.5)), max(1, round((z1 - z0) / 0.5))
        a, b = (x1 - x0) / n, (z1 - z0) / k
        two = abs(math.sin(seed * 1.7)) < 0.6
        for i in range(n):
            for j in range(k):
                tone = shade(RUBBER_GREEN if two and (i // 2 + j // 2) % 3 == 0 else RUBBER_RED, r.uniform(0.86, 1.1))
                m.box((x0 + i * a, -0.02, z0 + j * b), (x0 + (i + 1) * a, top + r.uniform(-0.002, 0.002), z0 + (j + 1) * b), tone, RUBBER, 0.9, bevel=0.005, skip="-y")
        return
    n, k = (round(v * (7 if kit.detail == 1 else 2.5)) for v in (x1 - x0, z1 - z0))

    def high(x, z):
        edge = min(x - x0, x1 - x, z - z0, z1 - z)
        y = top - 0.012 + 0.014 * math.sin(2.9 * x + seed) * math.cos(2.3 * z) + 0.006 * math.sin(11 * x + 3 * z) * math.sin(9 * z)
        y -= sum(d * math.exp(-((x - a) ** 2 + (z - b) ** 2) / (w * w)) for a, b, w, d in worn)
        return max(0.012, y) if edge > 0.02 else top - 0.03
    # A close row along the edging keeps its shade there.
    xs, zs = (np.concatenate([[a], np.linspace(a + 0.07 * s, b - 0.07 * s, j), [b]]) for a, b, s, j in ((x0, x1, 1, n), (z1, z0, -1, k)))
    tone = lambda x, z: shade(GRAVEL, 0.96 + 0.05 * math.sin(1.9 * x + seed) * math.cos(1.6 * z + x) + 0.06 * math.sin(5.1 * z + 2.3 * x) - 1.6 * max(0, top - 0.02 - high(x, z)))
    m.grid([[(x, high(x, z), z) for x in xs] for z in zs], [[tone(x, z) for x in xs] for z in zs], SAND, 0.95, sharp=1.2)


def post(m, x, z, high, far, half=0.05, cap=True, colour=LARCH, low=0.10):
    """A planed larch post on a zinc shoe, with a cap in the playground's colour."""
    if far:
        m.box((x - half, 0, z - half), (x + half, high, z + half), colour, WOOD, UP, skip="-y")
        return
    # In lengths, so that the shade of its foot and its roof stays there.
    cuts = [low, low + 0.22, high - 0.35, high]
    for k in range(3):
        m.box((x - half, cuts[k], z - half), (x + half, cuts[k + 1], z + half), colour, WOOD, UP, skip="+y" if k < 2 else "")
    for s in (-1, 1):
        m.box((x + s * (half + 0.003) - 0.003, -0.2, z - 0.03), (x + s * (half + 0.003) + 0.003, low + 0.16, z + 0.03), ZINC, METAL, 0.5)
        for y in (low + 0.05, low + 0.12):
            m.move((x + s * (half + 0.006), y, z), rot("z", -s * math.pi / 2))
            m.lathe([(0.0125, 0), (0.0125, 0.004), (0.009, 0.008), (0, 0.008)], 0x9A9890, 8, METAL, 0.4)
            m.move()
    if cap:
        m.box((x - half - 0.006, high - 0.012, z - half - 0.006), (x + half + 0.006, high + 0.012, z + half + 0.006), 0xFFFFFF, RUSTY, TINTED, bevel=0.008)


def rail(m, a, b, wide=0.045, tall=0.09, colour=LARCH, far=False):
    """A board on edge between two points of equal height, along x or z."""
    lo, hi = np.minimum(a, b).astype(float), np.maximum(a, b).astype(float)
    k = 2 if hi[0] - lo[0] > hi[2] - lo[2] else 0
    lo[k], hi[k] = lo[k] - wide / 2, hi[k] + wide / 2
    lo[1], hi[1] = lo[1] - tall / 2, hi[1] + tall / 2
    m.box(tuple(lo), tuple(hi), colour, WOOD, DEEP if k else ALONG, bevel=0 if far else 0.006)


def deck(m, x0, x1, z0, z1, y, far, seed=2):
    if far:
        m.box((x0, y - 0.10, z0), (x1, y, z1), shade(LARCH, 0.9), WOOD, ALONG)
        return
    r = random.Random(seed)
    n = max(2, round((z1 - z0) / 0.118))
    w = (z1 - z0) / n
    for k in range(n):
        m.box((x0, y - 0.03, z0 + k * w + 0.004), (x1, y + r.uniform(-0.002, 0.002), z0 + (k + 1) * w - 0.004), shade(LARCH, r.uniform(0.72, 1.02)), WOOD, ALONG, bevel=0.004)
    for x in (x0 + 0.02, x1 - 0.02):
        m.box((x - 0.025, y - 0.13, z0), (x + 0.025, y - 0.031, z1), shade(LARCH, 0.8), WOOD, DEEP)


def rope(m, path, r=0.008, colour=ROPE, sides=6):
    m.tube(path, r, colour, sides, CLOTH, 0.7, caps=False)


def chain(m, a, b, far):
    """Short links from a to b; a plain bar once they can't be told apart."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    if far or kit.detail < 1:
        m.tube([a, b], 0.006 if far else 0.005, 0x8E9291, 3 if far else 4, METAL, 0.45, caps=False)
        return
    long = np.linalg.norm(b - a)
    d = (b - a) / long
    u = np.cross(d, (0, 0, 1))
    u /= np.linalg.norm(u)
    w = np.cross(d, u)
    n = round(long / 0.034)
    for k in range(n):
        c, s = a + d * long * (k + 0.5) / n, u if k % 2 else w
        ring_ = [c + d * 0.021 * p + s * 0.0095 * q for p, q in ((1, 0), (0.6, 1), (-0.6, 1), (-1, 0), (-0.6, -1), (0.6, -1))]
        m.tube(ring_, 0.0032, 0x9A9E9D, 3, METAL, 0.4, closed=True)


def slide(m, x, z, y, colour, mat, param, far, wide=0.25, seed=0):
    """From a deck's edge at z down towards +z, with a run-out."""
    run = y / math.tan(math.radians(36))
    path = [(y + 0.02, 0.0), (y + 0.02, 0.22), (y - 0.08, 0.44), (y * 0.55 + 0.12, 0.42 + run * 0.45), (0.42, 0.40 + run * 0.86), (0.30, 0.62 + run * 0.90), (0.27, 1.05 + run * 0.90), (0.20, 1.16 + run * 0.90)]
    pts = [(0, p[0], p[1]) for p in path] if far else smooth([(0, p[0], p[1]) for p in path], 4)
    half = [(1.12, 0.150), (1.09, 0.172), (1.03, 0.166), (0.99, 0.135), (0.96, 0.040), (0.82, 0.008), (0.45, 0.0), (0.0, 0.0)] if not far else [(1.05, 0.16), (0.95, 0.0), (0.0, 0.0)]
    section = [(-u, v) for u, v in half] + [(u, v) for u, v in half[-2::-1]]
    rows = []
    for i, p in enumerate(pts):
        d = np.subtract(pts[min(i + 1, len(pts) - 1)], pts[max(i - 1, 0)])
        up = np.array((0, d[2], -d[1])) / np.linalg.norm(d)
        low = 0.35 + 0.65 * min(1, i / (len(pts) * 0.12)) if i < len(pts) * 0.12 else 1
        rows.append([(x + u * wide, p[1] + up[1] * v * low, z + p[2] + up[2] * v * low) for u, v in section])
    m.grid(rows[::-1], colour, mat, param, sharp=0.9, back=True)
    if far:
        m.box((x - 0.02, 0, z + 0.7 + run * 0.9), (x + 0.02, 0.26, z + 0.74 + run * 0.9), ZINC, METAL, 0.5)
        return
    for zz, yy in ((z + 0.42 + run * 0.45, y * 0.55 + 0.10), (z + 0.80 + run * 0.90, 0.27)):
        for s in (-1, 1):
            m.tube([(x + s * (wide - 0.05), -0.2, zz), (x + s * (wide - 0.05), yy, zz)], 0.019, ZINC, 10, METAL, 0.5)
        m.tube([(x - wide + 0.03, yy - 0.012, zz), (x + wide - 0.03, yy - 0.012, zz)], 0.015, ZINC, 8, METAL, 0.5)
    for s in (-1, 1):  # cheeks beside the sitting board
        m.move((x + s * (wide + 0.055), 0, z), rot("y", math.pi / 2))
        panel(m, [(-0.02, y - 0.02), (-0.30, y + 0.02), (-0.36, y + 0.16), (-0.30, y + 0.42), (-0.10, y + 0.66), (-0.02, y + 0.68)], 0, 0.018, 0xFFFFFF)
        m.move()
    m.tube([(x - wide - 0.05, y + 0.62, z + 0.03), (x + wide + 0.05, y + 0.62, z + 0.03)], 0.017, ZINC, 10, METAL, 0.35)


def roof(m, x, z, half, low, rise, far, over=0.16):
    """Two sloping panels over a tower, their ridge along z, and the gables between."""
    w, d = half + over, half + over
    if far:
        for s in (-1, 1):
            q = [(x + s * w, low, z + s * d), (x + s * w, low, z - s * d), (x, low + rise, z - s * d), (x, low + rise, z + s * d)]
            m.poly(q, 0xFFFFFF, RUSTY, TINTED)
            m.poly(q[::-1], 0xFFFFFF, RUSTY, TINTED)
        for s in (-1, 1):
            q = [(x - s * half, low + 0.08, z + s * half), (x + s * half, low + 0.08, z + s * half), (x, low + rise * 0.96, z + s * half)]
            m.poly(q, 0xA8382C, PLASTIC, 0.45)
        return
    a, long = math.atan2(rise, w), math.hypot(rise, w)
    for s in (-1, 1):
        m.move((x, low + rise, z), rot("y", 0 if s > 0 else math.pi) @ rot("z", -a))
        m.box((-0.004, -0.018, -d), (long, 0.0, d), 0xFFFFFF, RUSTY, TINTED, bevel=0.004)
        for u in (0.10, long - 0.24):  # screws through to the rafters
            for q in (-half + 0.02, half - 0.02):
                m.move((x, low + rise, z), rot("y", 0 if s > 0 else math.pi) @ rot("z", -a))
                bolt(m, (u, 0.0, q), r=0.010, h=0.004)
        m.move()
    m.tube([(x, low + rise + 0.004, z - d), (x, low + rise + 0.004, z + d)], 0.016, ZINC, 8, METAL, 0.5)
    r = (rise - 0.10) * half / w
    for s in (-1, 1):
        gable = [(-half, 0.02), (half, 0.02), (half, 0.10), (0.03, rise * 0.95), (-0.03, rise * 0.95), (-half, 0.10)]
        m.move((x, low, z + s * (half - 0.01)))
        panel(m, gable, 0, 0.016, 0xA8382C, PLASTIC, 0.5, holes=[disc(0, 0.10 + r * 0.42, 0.075)])
        m.move()


def guard(m, x0, x1, y, z, kind, far, axis="x", at=0.0):
    """The side of a deck between two posts: a cut panel, or bars."""
    w = x1 - x0
    m.move(*((at, 0, 0), np.eye(3)) if axis == "x" else ((at, 0, 0), rot("y", -math.pi / 2)))
    if kind == "bars":
        for h in (0.10, 0.72):
            m.tube([(x0, y + h, z), (x1, y + h, z)], 0.017, ZINC, 4 if far else 10, METAL, 0.45)
        for k in range(1, 3 if far else 9):
            x = x0 + w * k / (3 if far else 9)
            m.tube([(x, y + 0.10, z), (x, y + 0.72, z)], 0.009, ZINC, 3 if far else 7, METAL, 0.45, caps=False)
    else:
        outline = [(x0, y + 0.05), (x1, y + 0.05), (x1, y + 0.66)] + ([] if far else [(x0 + w * (0.5 + 0.5 * math.cos(q)), y + 0.66 + 0.10 * math.sin(q)) for q in np.linspace(0, math.pi, 9)[1:-1]]) + [(x0, y + 0.66)]
        cut = {"window": [disc((x0 + x1) / 2, y + 0.40, 0.15)], "holes": [disc(x0 + w * k / 4, y + 0.30 + 0.12 * (k % 2), 0.055, 14) for k in (1, 2, 3)]}[kind]
        panel(m, outline, z, 0.018, 0xFFFFFF, holes=() if far else cut)
    m.move()


def holds(m, spots, seed):
    """Climbing holds: lumps of coloured resin, each with its screw."""
    r = random.Random(seed)
    base = m.at
    for x, y, z in spots:
        turn, offset = base
        m.move(offset + turn @ np.array((x, y, z)), turn @ rot("x", math.pi / 2) @ rot("y", r.uniform(0, 6)))
        s = r.uniform(0.85, 1.2)
        m.lathe([(0.050 * s, 0), (0.054 * s, 0.012), (0.046 * s, 0.034), (0.026 * s, 0.045), (0.010, 0.040), (0, 0.036)], r.choice((0xB5362A, 0xC79A22, 0x2F64A0, 0x3E7F46)), 9, PLASTIC, 0.6, sharp=0.9)
    m.move(base[1], base[0])


def play_tower(m, far=False):
    """Two towers with a wobbly bridge between them: a roof and a slide on one, a climbing wall,
    a net and a pole on the other."""
    Y, h = 1.45, 0.62
    A, B = -1.70, 1.65
    bed(m, -3.0, 4.1, -2.3, 4.9, "gravel", far, [(A, 4.1, 0.5, 0.05), (A, 4.6, 0.4, 0.04), (3.6, 0, 0.35, 0.04), (B, -1.9, 0.5, 0.03)], 3)
    for x in (A, B):
        for sx in (-1, 1):
            for sz in (-1, 1):
                post(m, x + sx * h, sz * h, 2.62 if x == A else 2.35, far, cap=x == B)
        deck(m, x - h + 0.05, x + h - 0.05, -h - 0.04, h + 0.04, Y, far, 3 if x == A else 4)
        for sz in (-1, 1):
            rail(m, (x - h, Y - 0.08, sz * (h + 0.06)), (x + h, Y - 0.08, sz * (h + 0.06)), far=far)
        if not far:  # braces low down, and a shop counter under the deck
            for sz in (-1, 1):
                rail(m, (x - h, 0.42, sz * h), (x + h, 0.42, sz * h), 0.04, 0.07)
    roof(m, A, 0, h, 2.58, 0.62, far)
    slide(m, A, h, Y, 0xB02A20, PLASTIC, 0.35, far)
    guard(m, A - h + 0.05, A + h - 0.05, Y, -h, "window", far)
    guard(m, -h + 0.05, h - 0.05, Y, 0, "holes", far, "z", A - h)
    guard(m, B - h + 0.05, B - 0.12, Y, h, "bars", far)
    # The bridge hangs between them.
    x0, x1 = A + h + 0.05, B - h - 0.05
    dip = lambda x, d: d * (1 - (2 * (x - x0) / (x1 - x0) - 1) ** 2)
    n = 2 if far else 13
    if far:
        m.box((x0, Y - 0.12, -0.42), (x1, Y - 0.07, 0.42), shade(LARCH, 0.85), WOOD, DEEP)
    else:
        w = (x1 - x0) / n
        for k in range(n):
            x = x0 + (k + 0.5) * w
            slope = (dip(x + 0.05, 0.13) - dip(x - 0.05, 0.13)) / 0.1
            m.move((x, Y - 0.03 - dip(x, 0.13), 0), rot("z", -math.atan(slope) + 0.03 * math.sin(k * 2.3)))
            m.box((-w * 0.40, -0.018, -0.42), (w * 0.40, 0.018, 0.42), shade(LARCH, 0.75 + 0.05 * (k * 7 % 5)), WOOD, DEEP, bevel=0.006)
            m.move()
    for s in (-1, 1):
        low = [(x, Y - 0.05 - dip(x, 0.13), s * 0.40) for x in np.linspace(x0 - 0.05, x1 + 0.05, 3 if far else 12)]
        high = [(x, Y + 0.72 - dip(x, 0.10), s * 0.52) for x in np.linspace(x0 - 0.05, x1 + 0.05, 3 if far else 12)]
        if not far:
            m.tube(low, 0.009, 0x8E9291, 5, METAL, 0.5)
        rope(m, high, 0.014 if not far else 0.018, sides=8 if not far else 3)
        if not far:
            mid = [(p + q) / 2 for p, q in zip(np.array(low), np.array(high))]
            rope(m, mid, 0.008)
            for k in range(len(low) - 1):
                rope(m, [low[k], mid[k + 1], high[k]], 0.007, sides=5)
    # The climbing wall behind the second tower leans on its deck.
    lean = math.atan2(1.05, Y)
    m.move((B, 0, -h - 1.09), rot("x", lean))
    long = math.hypot(1.05, Y)
    if far:
        m.box((-h, 0, -0.02), (h, long, 0.02), shade(LARCH, 0.95), WOOD, ALONG)
    else:
        for k in range(10):
            m.box((-h + 0.02, k * long / 10 + 0.003, -0.018), (h - 0.02, (k + 1) * long / 10 - 0.003, 0.018), shade(LARCH, 0.82 + 0.06 * (k * 3 % 4)), WOOD, ALONG, bevel=0.005)
        for s in (-1, 1):
            m.box((s * (h - 0.10) - 0.03, 0, 0.018), (s * (h - 0.10) + 0.03, long, 0.075), shade(LARCH, 0.7), WOOD, UP)
        m.move((B, 0, -h - 1.09), rot("x", lean) @ rot("y", math.pi))
        holds(m, [(x, y, 0.018) for x, y in ((-0.42, 0.25), (-0.05, 0.32), (0.36, 0.22), (-0.25, 0.62), (0.18, 0.70), (0.45, 0.58), (-0.45, 0.98), (-0.02, 1.05), (0.33, 1.02), (-0.22, 1.36), (0.20, 1.40), (0.46, 1.38))], 4)
    m.move()
    rope(m, [(B, Y + 0.55, -h), (B, Y + 0.10, -h - 0.10), (B, 0.55, -h - 0.78)], 0.012, 0xC9BFA4, 8 if not far else 3)
    m.tube([(B - h, Y + 0.6, -h), (B + h, Y + 0.6, -h)], 0.017, ZINC, 4 if far else 10, METAL, 0.4)
    # A net at the end, and a pole to slide down beside it.
    p0, p1 = (B + h + 0.02, Y - 0.03), (B + h + 1.15, 0.02)
    cols, rows = (3, 3) if far else (6, 7)
    node = lambda i, j: (p0[0] + (p1[0] - p0[0]) * j / rows, p0[1] + (p1[1] - p0[1]) * j / rows - 0.05 * math.sin(math.pi * j / rows), -0.55 + 1.10 * i / cols)
    r = 0.014 if far else 0.0085
    for i in range(cols + 1):
        rope(m, [node(i, j) for j in range(rows + 1)], r, 0x2C4E86, 3 if far else 6)
    for j in range(1, rows + 1):
        rope(m, [node(i, j) for i in range(cols + 1)], r, 0x2C4E86, 3 if far else 6)
    if not far:
        for i in range(cols + 1):
            for j in range(1, rows):
                c = np.array(node(i, j))
                m.box(tuple(c - 0.015), tuple(c + 0.015), 0x1C1D1E, PLASTIC, 0.6, bevel=0.005)
        m.tube([(p1[0], 0.03, -0.62), (p1[0], 0.03, 0.62)], 0.03, ZINC, 10, METAL, 0.5)
    m.tube([(B + 0.28, -0.2, h + 0.55), (B + 0.28, 2.25, h + 0.55), (B + 0.28, 2.25, h)] if far else [(B + 0.28, -0.2, h + 0.55)] + [(B + 0.28, 2.05 + 0.2 * math.sin(q), h + 0.35 + 0.2 * math.cos(q)) for q in np.linspace(0, math.pi / 2, 6)] + [(B + 0.28, 2.25, h)], 0.021, 0xB5B9B8, 4 if far else 12, METAL, 0.25)


def play_house(m, far=False):
    """For the smallest: one low deck under a roof, steps, a short steel slide and a counter."""
    Y, h = 0.95, 0.55
    bed(m, -1.5, 1.5, -2.0, 3.35, "rubber", far, seed=2)
    for sx in (-1, 1):
        for sz in (-1, 1):
            post(m, sx * h, sz * h, 2.0, far, cap=False)
    deck(m, -h + 0.05, h - 0.05, -h - 0.04, h + 0.04, Y, far, 6)
    for sz in (-1, 1):
        rail(m, (-h, Y - 0.08, sz * (h + 0.06)), (h, Y - 0.08, sz * (h + 0.06)), far=far)
    roof(m, 0, 0, h, 1.96, 0.55, far)
    slide(m, 0, h, Y, 0xB8BCBB, BRUSHED, 0.3, far, 0.23)
    guard(m, -h + 0.05, h - 0.05, Y, 0, "window", far, "z", -h)
    guard(m, -h + 0.05, h - 0.05, Y, 0, "holes", far, "z", h)
    # Steps between two strings, with handrails.
    n = 4
    foot = -h - 1.05
    for s in (-1, 1):
        a, b = np.array((s * 0.40, 0.03, foot)), np.array((s * 0.40, Y - 0.02, -h - 0.02))
        m.move((s * 0.40, 0.02, foot), rot("x", -math.atan2(Y, b[2] - a[2])))
        m.box((-0.02, -0.06, 0), (0.02, 0.06, np.linalg.norm(b - a)), shade(LARCH, 0.8), WOOD, DEEP, bevel=0 if far else 0.005)
        m.move()
        if not far:
            m.tube(smooth([(s * 0.46, 0.02, foot + 0.10), (s * 0.46, 0.66, foot + 0.12), (s * 0.46, 0.80, foot + 0.24), (s * 0.46, Y + 0.60, -h - 0.12), (s * 0.46, Y + 0.62, -h + 0.03)], 5), 0.017, ZINC, 10, METAL, 0.4)
    for k in range(1 if far else n):
        f = (k + 0.6) / n
        z, y = foot + 1.05 * f, Y * f
        m.box((-0.38, y - 0.03, z - 0.10), (0.38, y, z + 0.10), shade(LARCH, 0.9), WOOD, ALONG, bevel=0 if far else 0.006)
    if far:
        return
    # A shop counter below, an abacus on the guard above it.
    m.box((-h - 0.20, 0.52, -h + 0.06), (-h + 0.05, 0.55, h - 0.06), 0xC79A22, PLASTIC, 0.5, bevel=0.008)
    for s in (-1, 1):
        m.box((-h - 0.14, 0.40, s * 0.35 - 0.015), (-h - 0.05, 0.52, s * 0.35 + 0.015), shade(LARCH, 0.8), WOOD, 0.8)
    for j, y in enumerate((1.12, 1.24)):
        m.tube([(h + 0.045, y, -0.40), (h + 0.045, y, 0.40)], 0.006, ZINC, 6, METAL, 0.4)
        for k in range(6):
            m.move((h + 0.045, y, -0.34 + 0.058 * k + (0.22 if k > 3 - j else 0)), rot("x", math.pi / 2))
            m.lathe([(0.010, -0.022), (0.026, -0.018), (0.030, 0), (0.026, 0.018), (0.010, 0.022)], (0xB5362A, 0xC79A22, 0x2F64A0)[(k + j) % 3], 12, PLASTIC, 0.45, sharp=1.2)
            m.move()


def frame(m, w, high, splay, far):
    """The A-frame of a swing: larch legs in zinc sleeves under a zinc beam."""
    for s in (-1, 1):
        for t in (-1, 1):
            a, b = np.array((s * (w + 0.22), 0.0, t * splay)), np.array((s * w, high, t * 0.045))
            long = np.linalg.norm(b - a)
            d = (b - a) / long
            side = np.cross(d, (1, 0, 0))
            side /= np.linalg.norm(side)
            other = np.cross(d, side)
            R = np.column_stack([other, d, side])
            if np.linalg.det(R) < 0:
                R[:, 0] *= -1
            m.move(a, R)
            q = 0.055
            # In lengths, as `post` has it.
            cuts = [0.0, long - 0.1] if far else [0.215, 0.33, long - 0.40, long - 0.275]
            for y0, y1 in zip(cuts, cuts[1:]):
                m.box((-q, y0, -q), (q, y1, q), LARCH, WOOD, UP, skip="" if far else ("-y", "+y"))
            if not far:
                m.box((-q - 0.006, -0.25, -q - 0.006), (q + 0.006, 0.22, q + 0.006), ZINC, METAL, 0.5, bevel=0.012)
                m.box((-q - 0.006, long - 0.28, -q - 0.006), (q + 0.006, long + 0.02, q + 0.006), ZINC, METAL, 0.5, bevel=0.012)
                for y in (0.14, long - 0.2):
                    m.tube([(-q - 0.018, y, 0), (q + 0.018, y, 0)], 0.009, 0x8D9190, 8, METAL, 0.4)
            m.move()
    m.tube([(-w - 0.12, high + 0.02, 0), (w + 0.12, high + 0.02, 0)], 0.044, ZINC, 5 if far else 18, METAL, 0.5)


def hanger(m, x, high, far):
    if far:
        return
    m.move((x, high + 0.02, 0), rot("z", math.pi / 2))
    m.lathe([(0.050, -0.022), (0.053, -0.018), (0.053, 0.018), (0.050, 0.022)], 0x8D9190, 18, METAL, 0.45)
    m.move()
    m.box((x - 0.012, high - 0.075, -0.012), (x + 0.012, high - 0.02, 0.012), 0x8D9190, METAL, 0.4, bevel=0.004)


def play_swing(m, far=False):
    """Two seats: a flat one, left askew, and a cradle for toddlers."""
    H = 2.25
    bed(m, -2.05, 2.05, -1.95, 1.95, "rubber", far, seed=5)
    frame(m, 1.55, H, 0.95, far)
    for x, seat, lean, twist in ((-0.72, "flat", 0.035, 0.22), (0.72, "cradle", -0.01, -0.10)):
        y = 0.46 if seat == "flat" else 0.58
        gap, hang = 0.21, 0.24
        off = lean * (H - y)
        R = rot("y", twist)
        top = [(x + s * hang, H - 0.07, 0) for s in (-1, 1)]
        for s, t in zip((-1, 1), top):
            hanger(m, x + s * hang, H, far)
            low = np.array((x, y, off)) + R @ np.array((s * gap, 0.02 if seat == "flat" else 0.20, 0))
            chain(m, t, low, far)
        m.move((x, y, off), R)
        if seat == "flat":
            m.box((-0.22, -0.018, -0.09), (0.22, 0.018, 0.09), 0x1D1E1F, RUBBER, 0.8, bevel=0 if far else 0.014)
            if not far:
                for s in (-1, 1):
                    m.box((s * 0.205 - 0.012, -0.022, -0.05), (s * 0.205 + 0.012, 0.024, 0.05), ZINC, METAL, 0.4, bevel=0.004)
        else:
            tone = 0x1D1E1F
            loop = lambda y, a, b: [(a * math.cos(q), y, -b * math.sin(q)) for q in (math.tau * k / (6 if far else 20) for k in range(6 if far else 20))]
            m.grid([loop(0.20, 0.185, 0.165), loop(0.12, 0.180, 0.160), loop(0.11, 0.165, 0.145), loop(0.19, 0.168, 0.148), loop(0.20, 0.185, 0.165)][::-1], tone, RUBBER, 0.8, wrap=True, sharp=0.9, back=True)
            m.box((-0.16, -0.02, -0.13), (0.16, 0.012, 0.13), tone, RUBBER, 0.8, bevel=0 if far else 0.02)
            for q in (0.35, 0.65, 1.0, 1.35, 1.65) if not far else (0.5, 1.5):  # straps, with room for two legs in front
                a = math.pi * q
                m.tube([(0.15 * math.cos(a), 0.0, -0.12 * math.sin(a)), (0.172 * math.cos(a), 0.12, -0.152 * math.sin(a))], 0.018, tone, 6, RUBBER, 0.8)
            m.tube([(0, 0.0, 0.12), (0, 0.13, 0.152)], 0.022, tone, 4 if far else 8, RUBBER, 0.8)
        m.move()


def play_nest(m, far=False):
    """A net in a padded ring, wide enough for four, under a steel frame."""
    H, w = 2.3, 1.25
    bed(m, -1.85, 1.85, -2.35, 2.35, "gravel", far, [(0, 0, 0.9, 0.055), (0, 1.3, 0.5, 0.03), (0, -1.3, 0.5, 0.03)], 8)
    for s in (-1, 1):
        for t in (-1, 1):
            m.tube([(s * (w + 0.28), -0.2 if not far else 0, t * 1.05), (s * w, H, t * 0.03)], 0.045, 0xFFFFFF, 5 if far else 16, RUSTY, TINTED)
        if not far:
            m.box((s * w - 0.07, H - 0.05, -0.08), (s * w + 0.07, H + 0.07, 0.08), ZINC, METAL, 0.45, bevel=0.012)
    m.tube([(-w - 0.10, H + 0.01, 0), (w + 0.10, H + 0.01, 0)], 0.045, ZINC, 5 if far else 16, METAL, 0.45)
    R, y = 0.52, 0.50
    n = 8 if far else 28
    m.move((0.0, y, 0.05), rot("x", 0.05) @ rot("y", 0.3))
    ring_ = [(R * math.cos(math.tau * k / n), 0, R * math.sin(math.tau * k / n)) for k in range(n)]
    m.tube(ring_, 0.045, 0x2B2D30, 4 if far else 10, CLOTH, 0.8, closed=True)
    if not far:  # the lashing round the ring
        for k in range(0, 84):
            a = math.tau * k / 84
            c, u = np.array((R * math.cos(a), 0, R * math.sin(a))), np.array((math.cos(a), 0, math.sin(a)))
            m.tube([c + 0.046 * (u * math.cos(q) + np.array((0, 1, 0)) * math.sin(q)) for q in np.linspace(0, math.tau, 6)[:-1]], 0.004, ROPE, 3, CLOTH, 0.8, closed=True)
    sag = lambda p, q: -0.12 * max(0, 1 - (p * p + q * q) / (R * R))
    for k in range(-1 if far else -4, 2 if far else 5):
        o = k * (0.25 if far else 0.105)
        half = math.sqrt(max(0, R * R - o * o))
        for flip in (0, 1):
            line = [(t * half, o) if flip else (o, t * half) for t in np.linspace(-1, 1, 3 if far else 9)]
            rope(m, [(p, sag(p, q), q) for p, q in line], 0.012 if far else 0.0075, ROPE, 3 if far else 6)
    m.move()
    for s in (-1, 1):
        hanger(m, s * 0.62, H, far)
        for t in (-1, 1):
            end = (R * math.cos(math.pi / 4 * (1 if s * t > 0 else -1) + (0 if s > 0 else math.pi)), y + 0.03, 0.05 + t * R * 0.70)
            rope(m, [(s * 0.62, H - 0.07, 0), (s * abs(end[0]), end[1], end[2])], 0.013, 0x2B2D30, 3 if far else 8)


def coil(m, y0, y1, r, turns, thick, far, x=0.0):
    if far:
        m.lathe([(r, y0), (r, y1)], 0xFFFFFF, 6, RUSTY, TINTED)
        return
    n = round(turns * (14 if kit.detail == 1 else 8))
    ends = lambda f: min(1, max(0, (f - 0.10) / 0.80))
    m.tube([(x + r * math.cos(math.tau * turns * k / n), y0 + thick + (y1 - y0 - 2 * thick) * ends(k / n), r * math.sin(math.tau * turns * k / n)) for k in range(n + 1)], thick, 0xFFFFFF, 8, RUSTY, -0.3)


def rider(m, body, details, seat, grip, step, far, wide=0.13):
    """A figure cut from two panels on a spring."""
    m.box((-0.24, -0.12, -0.24), (0.24, 0.035, 0.24), 0x9A968C, STONE, 0.9, bevel=0 if far else 0.01, skip="-y")
    if not far:
        m.lathe([(0.15, 0.035), (0.15, 0.047), (0.10, 0.047)], ZINC, 20, METAL, 0.5)
        for k in range(4):
            a = math.tau * (k + 0.5) / 4
            bolt(m, (0.125 * math.cos(a), 0.047, 0.125 * math.sin(a)))
    coil(m, 0.045, 0.34, 0.085, 5.5, 0.0125, far)
    m.box((-0.14, 0.335, -wide + 0.01), (0.14, 0.355, wide - 0.01), ZINC, METAL, 0.5)
    m.move((0, 0.15, 0))
    for s in (-1, 1):
        panel(m, body, s * wide, 0.019, 0xFFFFFF)
        if not far:
            for k, (outline, colour, holes) in enumerate(details):
                panel(m, outline, s * (wide + 0.0125 + 0.0012 * k), 0.007, colour, PLASTIC, 0.5, holes)
    (x0, x1, y) = seat
    m.box((x0, y - 0.018, -wide - 0.03), (x1, y + 0.004, wide + 0.03), 0xB5362A, PLASTIC, 0.5, bevel=0 if far else 0.009)
    for (x, y), out in ((grip, 0.15), (step, 0.14)):
        m.tube([(x, y, -wide - out), (x, y, wide + out)], 0.0145, ZINC, 4 if far else 10, METAL, 0.4)
        if not far:
            for s in (-1, 1):
                m.tube([(x, y, s * (wide + 0.03)), (x, y, s * (wide + out + 0.004))], 0.0195, 0x1D1E1F, 12, RUBBER, 0.7)
    m.move()


def play_horse(m, far=False):
    body = [(-36, 24), (-47, 30), (-50, 44), (-44, 55), (-34, 52), (-22, 46), (-6, 43), (8, 45), (17, 56), (21, 70), (25, 83), (30, 75), (43, 66), (51, 55), (47, 47), (37, 50), (32, 43), (35, 30), (28, 20), (8, 16), (-14, 16)]
    mane = [(8, 46), (17, 57), (21, 71), (25, 82), (27, 75), (24, 62), (19, 50), (13, 45)]
    tail = [(-37, 25), (-46, 31), (-49, 44), (-44, 53), (-40, 47), (-42, 36), (-36, 28)]
    girth = [(-18, 17), (-6, 17), (-7, 42), (-20, 44)]
    flatter = lambda q: flat(q, 1 if far else 3)
    rider(m, flatter(body), [(flat(mane, 2), 0x2A2320, ()), (flat(tail, 2), 0x2A2320, ()), (flat(girth, 1), 0xB5362A, ()), (disc(0.375, 0.635, 0.016, 12), 0xE8E6DE, ())], (-0.24, 0.06, 0.475), (0.18, 0.62), (0.04, 0.235), far)


def play_car(m, far=False):
    body = [(-52, 18), (-54, 34), (-48, 44), (-34, 46), (-27, 41), (-20, 38), (-2, 38), (6, 42), (10, 58), (17, 59), (25, 44), (44, 40), (54, 32), (55, 18), (0, 15)]
    wheel = lambda x: [(disc(x, 0.17, 0.125, 24), 0x1D1E1F, ()), (disc(x, 0.17, 0.055, 16), 0xD9D8D0, ())]
    stripe = [(-50, 26), (-49, 31), (0, 31), (50, 29), (51, 25)]
    rider(m, flat(body, 1 if far else 3), [(flat(stripe, 1), 0xD9D8D0, ()), *wheel(-0.33), *wheel(0.34), (disc(0.475, 0.335, 0.032, 14), 0xE2C95A, ())], (-0.26, 0.02, 0.405), (0.13, 0.52), (0.10, 0.19), far)


def play_seesaw(m, far=False):
    """A larch beam on two springs, at rest a little to one side, tyres sunk under its ends."""
    bed(m, -2.1, 2.1, -0.8, 0.8, "gravel", far, [(-1.75, 0.35, 0.3, 0.03), (1.75, -0.35, 0.3, 0.03)], 11)
    tilt = 0.10
    for x in (-0.13, 0.13):
        if not far:
            coil(m, 0.03, 0.50, 0.075, 6, 0.0125, far, x)
    if far:
        m.box((-0.18, 0, -0.08), (0.18, 0.5, 0.08), 0xFFFFFF, RUSTY, TINTED)
    m.move((0, 0.56, 0), rot("z", tilt))
    m.box((-1.62, -0.06, -0.06), (1.62, 0.06, 0.06), LARCH, WOOD, ALONG, bevel=0 if far else 0.014)
    if not far:
        m.box((-0.24, -0.075, -0.075), (0.24, 0.02, 0.075), ZINC, METAL, 0.5, bevel=0.006)
    for s in (-1, 1):
        m.move((0, 0.56, 0), rot("z", tilt) @ rot("y", 0 if s > 0 else math.pi) @ rot("x", -math.pi / 2))
        seat = [(1.20, -0.13), (1.50, -0.16), (1.62, -0.10), (1.65, 0), (1.62, 0.10), (1.50, 0.16), (1.20, 0.13), (1.12, 0)]
        panel(m, seat if far else smooth([(x, y, 0) for x, y in seat + seat[:1]], 3)[:-1], 0.072, 0.02, 0xFFFFFF)
        m.move((0, 0.56, 0), rot("z", tilt) @ rot("y", 0 if s > 0 else math.pi))
        m.tube([(1.02, 0.05, 0), (1.02, 0.30, 0)], 0.017, ZINC, 4 if far else 10, METAL, 0.4)
        m.tube([(1.02, 0.30, -0.17), (1.02, 0.30, 0.17)], 0.016, ZINC, 4 if far else 10, METAL, 0.35)
        if not far:
            for t in (-1, 1):
                m.tube([(1.02, 0.30, t * 0.07), (1.02, 0.30, t * 0.18)], 0.021, 0x1D1E1F, 12, RUBBER, 0.7)
        if not far:  # half a tyre
            prof = [(0.17, -0.075), (0.27, -0.085), (0.29, -0.06), (0.295, 0.0), (0.29, 0.06), (0.27, 0.085), (0.17, 0.075)]
            m.move((s * 1.45, -0.02, 0), rot("x", math.pi / 2) @ rot("y", math.pi / 2))
            m.lathe(prof, 0x1D1E1F, 22, RUBBER, 0.85, sharp=0.9)
        m.move()


def play_roundabout(m, far=False):
    R, y = 0.95, 0.13
    bed(m, -2.0, 2.0, -2.0, 2.0, "rubber", far, seed=9)
    m.lathe([(R - 0.10, 0.035), (R, 0.055), (R, y), (R - 0.02, y + 0.004), (0, y + 0.004)], [DARK, ZINC, ZINC, 0x8E9392], 12 if far else 40, METAL, 0.55)
    if not far:  # tread plate
        for i in range(-9, 10):
            for j in range(-9, 10):
                x, z = i * 0.095, j * 0.095
                if kit.detail == 1 and x * x + z * z < (R - 0.08) ** 2 and x * x + z * z > 0.10:
                    a = math.pi / 4 if (i + j) % 2 else -math.pi / 4
                    c, s = math.cos(a), math.sin(a)
                    q = [(x + 0.022 * c, z + 0.022 * s), (x - 0.006 * s, z + 0.006 * c), (x - 0.022 * c, z - 0.022 * s), (x + 0.006 * s, z - 0.006 * c)]
                    m.poly([(u, y + 0.0065, v) for u, v in q[::-1]], 0xB3B7B6, METAL, 0.35)
    m.lathe([(0.055, y), (0.055, 0.74), (0.045, 0.76)], 0xFFFFFF, 6 if far else 18, RUSTY, TINTED)
    m.lathe([(0.0, 0.735), (0.24, 0.735), (0.255, 0.745), (0.255, 0.765), (0.24, 0.775), (0, 0.775)], 0xB5362A, 8 if far else 28, PLASTIC, 0.45)
    for k in range(4):
        a = math.tau * k / 4 + 0.35
        at = lambda r, y, w=0.0: (r * math.cos(a) - w * math.sin(a), y, r * math.sin(a) + w * math.cos(a))
        side = 0.24
        path = [at(R - 0.10, y, -side), at(R - 0.10, 0.66, -side), at(R - 0.13, 0.78, -side + 0.09), at(R - 0.13, 0.78, side - 0.09), at(R - 0.10, 0.66, side), at(R - 0.10, y, side)]
        m.tube(path if far else smooth(path, 4), 0.018, 0xFFFFFF, 4 if far else 10, RUSTY, TINTED)
        seat = [at(0.42, 0.42, -0.15), at(0.70, 0.42, -0.20), at(0.70, 0.42, 0.20), at(0.42, 0.42, 0.15)]
        if far:
            m.poly(seat[::-1], 0xC79A22, PLASTIC, 0.5)
        else:
            m.loft([[(p[0], p[1] - 0.012, p[2]) for p in seat[::-1]], [(p[0], p[1] + 0.012, p[2]) for p in seat[::-1]]], 0xC79A22, PLASTIC, 0.5, sharp=0.3)
            m.tube([at(0.05, 0.40), at(R - 0.10, 0.40)], 0.014, ZINC, 8, METAL, 0.45)
            m.tube([at(0.56, y), at(0.56, 0.41)], 0.016, ZINC, 8, METAL, 0.45)


def play_spinner(m, far=False):
    """A pole to spin round on, standing in a dish."""
    bed(m, -1.15, 1.15, -1.15, 1.15, "rubber", far, seed=5)
    n = 8 if far else 40
    m.lathe([(0.10, 0.02), (0.10, 0.10)], STEEL, n, RUSTY, 0.25)
    m.lathe([(0.0, 0.115), (0.20, 0.115), (0.27, 0.16), (0.285, 0.20), (0.300, 0.20), (0.285, 0.14), (0.22, 0.09), (0.0, 0.085)], 0xFFFFFF, n, RUSTY, TINTED)
    pole = [(0, 0.10, 0), (0.0, 0.60, 0), (0.05, 1.00, 0), (0.04, 1.40, 0), (0.0, 1.62, 0)]
    m.tube(pole if far else smooth(pole, 5), 0.021, ZINC, 5 if far else 16, METAL, 0.4)
    ring = [(0.17 * math.cos(t), 1.62 + 0.02 * math.sin(2 * t), 0.17 * math.sin(t)) for t in np.linspace(0, 2 * math.pi, 9 if far else 33)]
    m.tube(ring, 0.017, 0xB5362A, 4 if far else 10, PLASTIC, 0.5)
    if not far:
        for k in range(3):
            t = k * 2 * math.pi / 3
            m.tube([(0, 1.60, 0), (0.16 * math.cos(t), 1.62, 0.16 * math.sin(t))], 0.012, ZINC, 9, METAL, 0.4)
        m.lathe([(0.026, 1.585), (0.03, 1.60), (0.03, 1.635), (0.018, 1.65), (0, 1.652)], ZINC, 16, METAL, 0.45)
        for k in range(24):  # studs to stand on
            t, r = k * 2.39996, 0.035 + 0.030 * math.sqrt(k)
            m.move((r * math.cos(t), 0.115, r * math.sin(t)))
            m.lathe([(0.008, 0), (0.006, 0.004), (0, 0.0045)], DARK, 7, RUBBER, 0.8)
        m.move()


def play_pyramid(m, far=False):
    """A mast with a net of ropes over four corners, for climbing to the top."""
    H, R = 3.5, 2.35
    bed(m, -2.75, 2.75, -2.75, 2.75, "gravel", far, [(0, 0, 0.6, 0.03)], 14)
    m.lathe([(0.055, -0.2), (0.055, H + 0.08), (0.075, H + 0.09), (0.085, H + 0.15), (0.06, H + 0.22), (0, H + 0.24)], [0xFFFFFF, 0xB5362A, 0xB5362A, 0xB5362A, 0xB5362A], 6 if far else 20, RUSTY, TINTED)
    levels = (0.62, 1.10, 1.58, 2.06, 2.54, 3.02) if not far else (0.7, 1.6, 2.5)

    def node(k, y, inner=1.0):
        """Point k of eight round the pyramid at height y: corners and the middles between."""
        r = R * (1 - (y - 0.12) / (H - 0.12)) * inner
        a, b = [(r * math.cos(q), r * math.sin(q)) for q in (math.pi / 4 + math.pi / 2 * (k // 2), math.pi / 4 + math.pi / 2 * (k // 2 + 1))]
        if k % 2 == 0:
            return np.array((a[0], y, a[1]))
        return np.array(((a[0] + b[0]) / 2 * 0.97, y - 0.02, (a[1] + b[1]) / 2 * 0.97))

    def line(a, b, r, colour, sag=0.03):
        if far:
            rope(m, [a, b], 0.017, colour, 3)
        else:
            rope(m, [a, (a + b) / 2 - np.array((0, sag, 0)), b], r, colour, 6)
    top = np.array((0, H, 0))
    for k in range(8):
        foot = node(k, 0.10 if k % 2 == 0 else 0.30)
        line(top, foot, 0.011 if k % 2 == 0 else 0.008, ROPE, 0.02)
        if k % 2 == 0 and not far:  # turnbuckle and anchor
            d = (top - foot) / np.linalg.norm(top - foot)
            m.tube([foot - d * 0.12, foot + d * 0.26], 0.017, ZINC, 8, METAL, 0.45)
            m.box((foot[0] - 0.10, -0.1, foot[2] - 0.10), (foot[0] + 0.10, 0.045, foot[2] + 0.10), 0x9A968C, STONE, 0.9, bevel=0.01, skip="-y")
    for i, y in enumerate(levels):
        for k in range(8):
            line(node(k, y), node((k + 1) % 8, y), 0.0085, 0x24508C if i % 2 else ROPE)
        if far:
            continue
        for k in range(0, 8):
            line(node(k, y, 0.45), node((k + 1) % 8, y, 0.45), 0.008, 0x24508C if i % 2 else ROPE)
            line(node(k, y), node(k, y, 0.45), 0.008, 0x24508C, 0.02)
            if i % 2 == 0:
                line(node(k, y, 0.45), np.array((0, y + 0.25, 0)), 0.008, ROPE, 0.02)
            for inner in (1.0, 0.45):
                c = node(k, y, inner)
                m.box(tuple(c - 0.016), tuple(c + 0.016), DARK, PLASTIC, 0.5, bevel=0.006)


def log(m, a, b, r, seed, far, bark=ROBINIA, ends=True):
    """A robinia trunk as it grew: crooked, tapering, planed of its bark and gone grey."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    way = (ALONG, UP, DEEP)[int(np.argmax(np.abs(b - a)))]
    if far:
        m.tube([a, b], r, bark, 5, WOOD, way)
        return
    g = random.Random(seed)
    d = (b - a) / np.linalg.norm(b - a)
    u = np.cross(d, (0.3, 0.2, 0.9))
    u /= np.linalg.norm(u)
    w = np.cross(d, u)
    n = 7
    bend, turn = g.uniform(0.02, 0.055), g.uniform(0, 6)
    spine = [a + (b - a) * k / (n - 1) + (u * math.sin(turn + k * 1.1) + w * math.cos(turn * 1.7 + k * 1.4)) * bend * math.sin(math.pi * k / (n - 1)) for k in range(n)]
    path = smooth(spine, 3)
    sides = kit.sides_of(13)
    rows = []
    for i, p in enumerate(path):
        f = i / (len(path) - 1)
        rr = r * (1.10 - 0.25 * f) * (1 + 0.05 * math.sin(f * 17 + seed))
        rows.append([p + rr * (1 + 0.07 * math.sin(3 * q + seed + 2 * f) + 0.05 * math.sin(5 * q - f * 4)) * (u * math.cos(q) + w * math.sin(q)) for q in (math.tau * k / sides for k in range(sides))])
    m.grid(rows, lambda i, j: shade(bark, 0.82 + 0.14 * math.sin(j * 2.4 + seed) + 0.03 * math.sin(i * 0.7 + j)), WOOD, way, wrap=True, sharp=1.2)
    m.poly([tuple(p) for p in rows[-1]], shade(LARCH, 1.05), WOOD, 0.8)
    m.poly([tuple(p) for p in rows[0][::-1]], shade(LARCH, 1.05), WOOD, 0.8)


def play_logs(m, far=False):
    """Crooked robinia trunks with a net on one side and rungs on the other, and stumps to step on."""
    bed(m, -3.1, 3.1, -2.2, 2.3, "gravel", far, [(-1.0, 1.7, 0.6, 0.03), (0.8, -1.6, 0.6, 0.03)], 17)
    H = 2.15
    tops = [np.array((x, H + e, 0.0)) for x, e in ((-1.75, 0.05), (0.0, 0.18), (1.75, 0.0))]
    for k, t in enumerate(tops):
        log(m, (t[0] - 0.1 + 0.1 * k, -0.2, 1.25), t + np.array((0.02, 0.32, -0.16)), 0.075, 3 + k, far)
        log(m, (t[0] + 0.12 - 0.1 * k, -0.2, -1.2), t + np.array((-0.06, 0.26, 0.17)), 0.072, 13 + k, far)
    log(m, tops[0] - np.array((0.35, 0.03, 0)), tops[1] + np.array((0.12, -0.04, 0)), 0.068, 23, far)
    log(m, tops[1] - np.array((0.15, 0.10, 0)), tops[2] + np.array((0.38, 0.02, 0)), 0.066, 25, far)
    log(m, (-1.95, 0.10, 1.32), (1.95, 0.12, 1.30), 0.062, 27, far)
    cols, rows = (4, 3) if far else (11, 7)
    node = lambda i, j: np.array((-1.6 + 3.2 * i / cols, 0.16 + (H - 0.10) * j / rows, 1.28 - 1.24 * j / rows + 0.10 * math.sin(math.pi * j / rows) * math.sin(math.pi * i / cols)))
    for i in range(cols + 1):
        rope(m, [node(i, j) for j in range(rows + 1)], 0.015 if far else 0.009, 0xB79A62, 3 if far else 6)
    for j in range(1, rows):
        rope(m, [node(i, j) for i in range(cols + 1)], 0.015 if far else 0.009, 0xB79A62, 3 if far else 6)
        if not far and kit.detail == 1:
            for i in range(cols + 1):
                c = node(i, j)
                m.box(tuple(c - 0.017), tuple(c + 0.017), shade(0xB79A62, 0.7), CLOTH, 0.8, bevel=0.007)
    for j in range(2 if far else 4):  # rungs behind
        f = (j + 1) / (3 if far else 5)
        log(m, (-1.95, 2.1 * f, -1.2 + 1.2 * f - 0.07), (0.12, 2.1 * f + 0.05, -1.2 + 1.2 * f - 0.07), 0.038, 31 + j, far)
    r = random.Random(6)
    for k, (x, z) in enumerate(((2.55, -1.2), (2.75, -0.45), (2.5, 0.3), (2.78, 1.05), (2.45, 1.7))):
        h, w = r.uniform(0.18, 0.42), r.uniform(0.12, 0.16)
        n = 6 if far else 16
        loop = lambda y, g=1.0: [(x + w * g * (1 + 0.06 * math.sin(3 * q + k)) * math.cos(q), y, z - w * g * (1 + 0.06 * math.sin(3 * q + k)) * math.sin(q)) for q in (math.tau * i / n for i in range(n))]
        m.grid([loop(-0.1), loop(h - 0.015), loop(h, 0.92)] if not far else [loop(0), loop(h)], shade(ROBINIA, 0.9), WOOD, UP, wrap=True)
        m.poly(loop(h, 0.92 if not far else 1), shade(LARCH, 1.0), WOOD, 0.8)


BAY = 2.0


def fence_post(m, x, far, high=1.02):
    if far:
        m.box((x - 0.04, 0, -0.04), (x + 0.04, high, 0.04), 0xFFFFFF, PAINTED, 0.5, skip="-y")
        return
    m.box((x - 0.04, 0.05, -0.04), (x + 0.04, high, 0.04), 0xFFFFFF, PAINTED, 0.5, bevel=0.008)
    m.box((x - 0.045, -0.2, -0.03), (x - 0.039, 0.20, 0.03), ZINC, METAL, 0.5)
    m.box((x + 0.039, -0.2, -0.03), (x + 0.045, 0.20, 0.03), ZINC, METAL, 0.5)


def play_fence(m, far=False):
    """A bay of low pickets, its post at the left end."""
    h = BAY / 2
    fence_post(m, -h, far)
    for y in (0.27, 0.74):
        m.box((-h + 0.04, y - 0.035, -0.02), (h - 0.04, y + 0.035, 0.018), 0xFFFFFF, PAINTED, 0.5, bevel=0 if far else 0.005)
    laths(m, -h + 0.07, h - 0.07, 0.08, 0.92, 0.070, 0.062, 0.030, 0.021, far, 5, lambda f: 0.92 + 0.035 * math.sin(math.pi * f))


def play_post(m, far=False):
    fence_post(m, 0, far)


def play_gate(m, far=False):
    """The way in, left ajar."""
    w = 0.56
    for x in (-w, w):
        fence_post(m, x, far, 1.14)
    first = len(m.v)
    a, b = 0.02, 2 * w - 0.12
    for y in (0.27, 0.74):
        m.box((a, y - 0.035, -0.02), (b, y + 0.035, 0.018), 0xFFFFFF, PAINTED, 0.5, bevel=0 if far else 0.005)
    laths(m, a, b, 0.08, 0.92, 0.070, 0.055, 0.030, 0.021, far, 9)
    if not far:
        latch(m, b - 0.05, 0.80, 1)
        for y in (0.27, 0.74):
            m.box((-0.04, y - 0.012, 0.018), (0.26, y + 0.012, 0.0235), 0x2B2D2C, RUSTY, 0.6)
    turn = rot("y", 0.55)
    for row in m.v[first:]:  # the leaf swings on its left post
        row[:3], row[3:6] = turn @ np.array(row[:3]) + (-w + 0.05, 0, 0), turn @ np.array(row[3:6])


def board(m, cell, far):
    """A rule board on two zinc posts; `cell` picks one of the two boards of details."""
    w, y0, y1 = 0.33, 0.92, 1.80
    for s in (-1, 1):
        m.tube([(s * (w + 0.035), -0.2 if not far else 0, 0), (s * (w + 0.035), y1 + 0.10, 0)], 0.024, 0x4C5653, 4 if far else 14, RUSTY, 0.25)
        if not far:
            m.move((s * (w + 0.035), y1 + 0.10, 0))
            m.lathe([(0.027, -0.02), (0.027, 0.004), (0.016, 0.012), (0, 0.014)], 0x1D1E1F, 14, PLASTIC, 0.5)
            for y in (y0 + 0.10, y1 - 0.10):
                m.move()
                m.box((s * (w + 0.035) - 0.030, y - 0.014, -0.030), (s * (w + 0.035) + 0.030, y + 0.014, 0.030), ZINC, METAL, 0.45, bevel=0.004)
            m.move()
    m.box((-w, y0, 0.006), (w, y1, 0.012), 0xB9BCBA, METAL, 0.5)
    z = 0.0135
    m.sheet(124 + cell, (-w + 0.004, y0 + 0.004, z), (w - 0.004, y0 + 0.004, z), (w - 0.004, y1 - 0.004, z), (-w + 0.004, y1 - 0.004, z), crop=(0, -1, 1, -0.002))


STEEL = 0x55595B


def clamp(m, x, y, z, far):
    if not far:
        m.move((x, y, z))
        m.lathe([(0.056, -0.045), (0.063, -0.040), (0.063, 0.040), (0.056, 0.045)], 0xFFFFFF, 16, RUSTY, TINTED)
        m.move()


def gym_bars(m, far=False):
    """A workout frame: bars at four heights, a ladder overhead, wall bars and parallel bars."""
    bed(m, -3.3, 3.3, -2.3, 2.3, "rubber", far, seed=21)
    P = {"a": (-2.2, -0.8, 2.6), "b": (-0.6, -0.8, 2.6), "c": (1.4, -0.8, 2.6), "d": (-0.6, 0.8, 2.6), "e": (1.4, 0.8, 2.6), "f": (2.8, -0.8, 1.6)}
    for x, z, h in P.values():
        m.tube([(x, -0.2 if not far else 0, z), (x, h, z)], 0.05, STEEL, 5 if far else 18, RUSTY, 0.22)
        if not far:
            m.move((x, h, z))
            m.lathe([(0.053, -0.03), (0.053, 0.006), (0.035, 0.022), (0, 0.026)], 0x1D1E1F, 18, PLASTIC, 0.5)
            m.move()
    def bar(p, q, y, r=0.017):
        (x0, z0, _), (x1, z1, _) = P[p], P[q]
        m.tube([(x0, y, z0), (x1, y, z1)], r, 0xB0B4B3, 4 if far else 12, METAL, 0.3)
        clamp(m, x0, y, z0, far)
        clamp(m, x1, y, z1, far)
    bar("a", "b", 2.35), bar("b", "c", 2.45), bar("d", "e", 2.45), bar("b", "d", 2.20), bar("c", "e", 2.05), bar("c", "f", 1.35)
    if not far:
        for k in range(1, 7):
            x = -0.6 + 2.0 * k / 7
            m.tube([(x, 2.45, -0.8), (x, 2.45, 0.8)], 0.016, 0xB0B4B3, 10, METAL, 0.3)
        for k in range(5):
            bar("a", "b", 0.45 + 0.36 * k, 0.016)
    else:
        for y in (0.6, 1.2, 1.8):
            bar("a", "b", y)
    for z in (0.35, 0.95):  # parallel bars in front
        path = [(-2.6, -0.2 if not far else 0, z), (-2.6, 1.10, z), (-2.52, 1.20, z), (-1.28, 1.20, z), (-1.20, 1.10, z), (-1.20, -0.2 if not far else 0, z)]
        m.tube(path if far else smooth(path, 4), 0.021, 0xFFFFFF, 4 if far else 12, RUSTY, TINTED)
    # A sloping bench with a bar to hook the feet under.
    m.move((2.45, 0, 0.55), rot("y", 0.12))
    a, b = (0.32, 0.0, 1.15), (0.78, 0, -0.35)
    m.move((2.45, 0.32, 1.45), rot("y", 0.0) @ rot("x", 0.32))
    m.box((-0.17, 0, -1.35), (0.17, 0.035, 0.05), 0xFFFFFF, RUSTY, TINTED, bevel=0 if far else 0.012)
    m.move()
    for z, y in ((1.40, 0.32), (0.22, 0.72)):
        for s in (-1, 1):
            m.tube([(2.45 + s * 0.13, 0, z), (2.45 + s * 0.13, y, z)], 0.021, STEEL, 4 if far else 10, RUSTY, 0.25)
    m.tube([(2.22, 0.95, 0.14), (2.68, 0.95, 0.14)], 0.018, 0xB0B4B3, 4 if far else 10, METAL, 0.35)
    for s in (-1, 1):
        m.tube([(2.45 + s * 0.13, 0.72, 0.22), (2.45 + s * 0.13, 0.95, 0.14)], 0.016, STEEL, 4 if far else 8, RUSTY, 0.25)


def grip(m, a, b):
    m.tube([a, b], 0.021, 0x1D1E1F, 12, RUBBER, 0.7)


def machine_foot(m, far, r=0.07, high=1.35):
    m.box((-0.45, -0.2, -0.45), (0.45, 0.03, 0.45), 0x9A968C, STONE, 0.9, bevel=0 if far else 0.012, skip="-y")
    m.tube([(0, 0, 0), (0, high, 0)], r, STEEL, 6 if far else 22, RUSTY, 0.22)
    if not far:
        m.lathe([(0.15, 0.03), (0.15, 0.042), (0.07, 0.042)], STEEL, 22, RUSTY, 0.4)
        for k in range(6):
            bolt(m, (0.12 * math.cos(math.tau * k / 6), 0.042, 0.12 * math.sin(math.tau * k / 6)))
        m.move((0, high, 0))
        m.lathe([(r + 0.004, -0.03), (r + 0.004, 0.006), (r * 0.6, 0.026), (0, 0.030)], 0x1D1E1F, 22, PLASTIC, 0.5)
        m.move()


def gym_walker(m, far=False):
    """Two pairs of swinging footboards either side of a post, to stride on the spot."""
    machine_foot(m, far)
    for s in (-1, 1):
        x = s * 0.42
        m.tube([(0, 1.12, 0), (s * 0.80, 1.12, 0)], 0.030, 0xFFFFFF, 5 if far else 14, RUSTY, TINTED)
        hoop = [(s * 0.14, 1.12, 0), (s * 0.14, 1.12, 0.26), (s * 0.20, 1.30, 0.32), (s * 0.66, 1.30, 0.32), (s * 0.72, 1.12, 0.26), (s * 0.72, 1.12, 0)]
        m.tube(hoop if far else smooth(hoop, 4), 0.017, 0xB0B4B3, 4 if far else 10, METAL, 0.35)
        if not far:
            grip(m, (s * 0.27, 1.307, 0.325), (s * 0.40, 1.307, 0.325))
            grip(m, (s * 0.46, 1.307, 0.325), (s * 0.59, 1.307, 0.325))
        for t, swing in ((-1, 0.26), (1, -0.20)):
            m.move((x + t * 0.13, 1.12, 0), rot("x", swing * s))
            m.tube([(0, 0, 0), (0, -0.90, 0)], 0.022, 0xFFFFFF, 4 if far else 12, RUSTY, TINTED)
            m.box((-0.065, -0.925, -0.16), (0.065, -0.895, 0.20), 0x1D1E1F, PLASTIC, 0.6, bevel=0 if far else 0.012)
            if not far:
                for z in np.linspace(-0.12, 0.16, 8):
                    m.box((-0.055, -0.895, z - 0.006), (0.055, -0.891, z + 0.006), 0x2B2D2E, PLASTIC, 0.7)
                m.box((-0.062, -0.93, -0.165), (0.062, -0.86, -0.152), 0x1D1E1F, PLASTIC, 0.6, bevel=0.006)
                m.move((x + t * 0.13, 1.12, 0), rot("x", swing * s) @ rot("z", math.pi / 2))
                m.lathe([(0.030, -0.035), (0.042, -0.032), (0.042, 0.032), (0.030, 0.035)], ZINC, 16, METAL, 0.4)
            m.move()


def gym_press(m, far=False):
    """Two seats back to back that rise as the legs push off."""
    machine_foot(m, far, high=1.45)
    for s in (-1, 1):
        face = rot("y", 0 if s > 0 else math.pi)
        m.move(turn=face)
        for y in (0.98, 0.52):
            m.tube([(0, y, 0), (0, y - 0.02, 0.36)], 0.022, 0xFFFFFF, 4 if far else 12, RUSTY, TINTED)
        m.tube([(0, 0.28, 0), (0, 0.24, 0.95), (0, 0.50, 1.02)], 0.026, STEEL, 4 if far else 12, RUSTY, 0.25)
        m.tube([(-0.24, 0.50, 1.02), (0.24, 0.50, 1.02)], 0.018, STEEL, 4 if far else 10, RUSTY, 0.25)
        if far:
            m.box((-0.2, 0.46, 0.20), (0.2, 0.50, 0.58), 0x1D1E1F, PLASTIC, 0.5)
            m.box((-0.2, 0.55, 0.16), (0.2, 1.00, 0.20), 0x1D1E1F, PLASTIC, 0.5)
        else:
            shell = [(0.42, 0.60), (0.455, 0.60), (0.475, 0.50), (0.465, 0.34), (0.49, 0.25), (0.58, 0.20), (0.80, 0.165), (0.98, 0.14), (1.02, 0.12)]
            rows = [[(0.20 * u * (1 - 0.25 * max(0, i - 6) / 3), y + 0.03 * u * u * (1 if i < 5 else 0.2), z + (0.035 * u * u if i > 4 else 0)) for u in np.linspace(-1, 1, 9)] for i, (y, z) in enumerate(shell)]
            m.grid(rows, 0x24272A, PLASTIC, 0.45, sharp=0.9, back=True)
            for x in (-0.16, 0.16):
                m.box((x - 0.07, 0.42, 0.985), (x + 0.07, 0.60, 1.005), 0xFFFFFF, RUSTY, TINTED, bevel=0.008)
                for y in (0.46, 0.51, 0.56):
                    m.box((x - 0.055, y - 0.006, 0.980), (x + 0.055, y + 0.006, 0.985), DARK, RUBBER, 0.8)
            for t in (-1, 1):
                m.tube(smooth([(t * 0.06, 0.50, 0.28), (t * 0.25, 0.48, 0.32), (t * 0.27, 0.60, 0.42), (t * 0.27, 0.66, 0.52)], 4), 0.014, STEEL, 9, RUSTY, 0.25)
                grip(m, (t * 0.27, 0.62, 0.445), (t * 0.27, 0.665, 0.535))
    m.move()


REGISTRY = [
    ("PlayTower", play_tower, 15, 460, True),
    ("PlayHouse", play_house, 14, 460, True),
    ("PlaySwing", play_swing, 14, 420, True),
    ("PlayNest", play_nest, 14, 420, True),
    ("PlayHorse", play_horse, 11, 200, True),
    ("PlayCar", play_car, 11, 200, True),
    ("PlaySeesaw", play_seesaw, 13, 260, True),
    ("PlayRoundabout", play_roundabout, 13, 320, True),
    ("PlaySpinner", play_spinner, 12, 260, True),
    ("PlayPyramid", play_pyramid, 15, 460, True),
    ("PlayLogs", play_logs, 15, 460, True),
    ("PlayFence", play_fence, 12, 220, True),
    ("PlayPost", play_post, 12, 220, True),
    ("PlayGate", play_gate, 12, 220, True),
    ("PlayRules", lambda m, far=False: board(m, 0, far), 12, 180, True),
    ("GymBars", gym_bars, 14, 420, True),
    ("GymWalker", gym_walker, 12, 240, True),
    ("GymPress", gym_press, 12, 240, True),
    ("GymRules", lambda m, far=False: board(m, 1, far), 12, 180, True),
]
