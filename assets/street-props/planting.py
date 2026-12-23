"""Planting in the gardens of family houses: borders along the fence, a rockery, arborvitae, a
large rhododendron, and ivy and roses on the fences.

Leaves and flowers are cut-out photographs (assets/street-ads/plants.py) on hundreds of small
cards. Every card carries the outward normal of its plant, so a bush is lit as one round
thing, and its colour darkens towards the inside and the ground. A border is 2.6 m along x, a
fence's bay, and 1 m deep with the street towards +z; its soil lies on the lawn.
"""
import math, random
import numpy as np
import kit
from kit import *
from garden import both, leaf, shade
from fence import DOWN

SLOT = {name: 104 + i for i, name in enumerate(("box", "thuja", "juniper", "rhododendron", "rhododendron-flowers", "hydrangea", "rose", "lavender",
                                                "hosta", "grass", "daisies", "phlox", "daylily", "ivy", "cushions", "fern"))}
MULCH, TWIG, INSIDE = 0x463A30, 0x5A4939, 0x1E2A17
UP = np.array((0, 1.0, 0))
unit = lambda v: np.asarray(v, float) / max(1e-9, np.linalg.norm(v))


def card(m, name, rows, colours, normals, crop=(0, 0, 1, 1)):
    """A strip of picture through rows of (left, right) points from its foot to its top, seen
    from both sides. Colour and normal belong to the rows."""
    u0, v0, u1, v1 = crop
    s = 2 * SLOT[name]
    n = len(rows) - 1
    for k in range(n):
        a, b = v1 + (v0 - v1) * k / n, v1 + (v0 - v1) * (k + 1) / n
        q = [rows[k][0], rows[k][1], rows[k + 1][1], rows[k + 1][0]]
        uv = [(s + u0, a), (s + u1, a), (s + u1, b), (s + u0, b)]
        nn = [normals[k][0], normals[k][1], normals[k + 1][1], normals[k + 1][0]]
        c = [(colours[k],) * 3, (colours[k],) * 3, (colours[k + 1],) * 3, (colours[k + 1],) * 3]
        for d in (1, -1):
            m.poly(q[::d], c[::d], normals=nn[::d], uv=uv[::d])


def count(n):
    """Fewer, larger cards further off."""
    return n if kit.detail == 1 else max(5, round(n * 0.36))


GROW = lambda: 1.0 if kit.detail == 1 else 1.55


def clump(m, at, size, pictures, n, card_size, seed, low=-0.15, core=True, far=False, lift=0.35):
    """A bush: cards over an ellipsoid of half axes `size`, looking outwards and a little up.
    `pictures` are (name, share); the first ones sit lowest."""
    r = random.Random(seed)
    at, size = np.asarray(at, float), np.asarray(size, float)
    n, s0 = (max(6, round(n * 0.17)), card_size * 1.85) if far else (count(n), card_size * GROW())
    if core:
        k = 0.62
        rows = [(max(0.001, math.cos(t)) * k, math.sin(t) * k) for t in np.linspace(-0.5, math.pi / 2, 4 if far else 6)]
        before = len(m.v)
        m.move().lathe(rows, INSIDE, 7 if far else 10, CLOTH, 0.95, sharp=3)
        for row in m.v[before:]:
            row[3:6] = unit(np.array(row[3:6]) / size)
            row[:3] = at + np.array(row[:3]) * size
    names = [p for p, _ in pictures]
    shares = [w for _, w in pictures]
    foot = at[1] + size[1] * low
    # Shoots of different years: the outline swells and dips.
    f = [r.uniform(0, 6.3) for _ in range(4)]
    swell = lambda o, a: 1 + 0.13 * math.sin(2 * a + f[0] + 2 * o[1]) + 0.10 * math.sin(3 * a + f[1] - 3 * o[1]) + 0.07 * math.sin(5 * a + f[2]) * math.cos(4 * o[1] + f[3])
    for i in range(n):
        y = 1 - (1 - low) * (i + 0.5) / n
        a = i * 2.39996 + r.uniform(-0.3, 0.3)
        q = math.sqrt(max(0, 1 - y * y))
        out = np.array((q * math.cos(a), y, q * math.sin(a)))
        deep = (r.uniform(0.78, 1.0) + (0.12 if r.random() < 0.12 else 0) if i % 4 else r.uniform(0.55, 0.75)) * swell(out, a)
        c = at + out * size * deep
        c[1] = max(c[1], 0.05 + s0 * 0.25)
        # Those on top stand half upright, or a low eye would see them along the edge.
        b = a + (r.uniform(-2.2, 2.2) if y > 0.75 else 0)
        level = np.array((math.cos(b), 0, math.sin(b))) * max(q, 0.75)
        face = unit((level + UP * y * 0.62) / size + np.array((r.uniform(-1, 1), r.uniform(-0.3, 0.9), r.uniform(-1, 1))) * 0.45 / size.mean())
        way = unit(UP * (1 - lift) + out * lift + np.array((r.uniform(-1, 1), 0, r.uniform(-1, 1))) * 0.35)
        right = np.cross(way, face)
        if np.linalg.norm(right) < 0.1:
            right = np.array((math.cos(a), 0, math.sin(a)))
        right = unit(right)
        up = unit(np.cross(face, right))
        s = s0 * r.uniform(0.75, 1.2)
        tone = (0.42 + 0.58 * min(1, max(0, (c[1] - foot) / (size[1] * (1 - low))))) * (1 if deep > 0.77 else 0.62) * r.uniform(0.84, 1.0)
        name = r.choices(names, shares)[0]
        L, R = c - right * s / 2, c + right * s / 2
        P = [(L - up * s / 2, R - up * s / 2), (L + up * s / 2, R + up * s / 2)]
        N = [tuple(unit((p - at) / size ** 1.5 + UP * 0.35) for p in row) for row in P]
        flip = r.random() < 0.5
        card(m, name, P, [tone * 0.86, tone], N, (1, 0, 0, 1) if flip else (0, 0, 1, 1))


def rooted(m, name, at, wide, high, seed, n=5, lean=0.28, top=2, far=False, tone=1.0):
    """What grows in a tuft: its picture from the side on cards that fan out of one foot, and
    for the view from above a few that lie over."""
    r = random.Random(seed)
    at = np.asarray(at, float)
    n, top = (2, 2) if far else (n if kit.detail == 1 else max(3, n - 2), top)
    turn = r.uniform(0, math.pi)
    for i in range(n + top):
        lying = i >= n
        a = turn + (math.pi * i / n if not lying else math.pi * (i - n) / max(1, top) + 0.4) + r.uniform(-0.15, 0.15)
        right = np.array((math.cos(a), 0, math.sin(a)))
        side = np.array((-right[2], 0, right[0])) * (1 if i % 2 else -1)
        tilt = r.uniform(0.85, 1.1) if lying else lean * r.uniform(0.3, 1.2)
        s = r.uniform(0.85, 1.12) * (0.8 if lying else 1)
        rows, cols, ns = [], [], []
        steps = 1 if far else 2 if kit.detail == 1 else 1
        for k in range(steps + 1):
            t = k / steps
            bend = tilt * (0.6 + 0.5 * t)
            c = at + (UP * math.cos(bend) + side * math.sin(bend)) * high * s * t + side * (0.03 + (0.12 * high if lying else 0)) + UP * (0.25 * high if lying else 0)
            w = right * wide * s / 2
            rows.append((c - w, c + w))
            cols.append((0.42 + 0.58 * t if not lying else 0.7 + 0.3 * t) * tone)
            ns.append(tuple(unit(UP * 0.9 + side * 0.35 + right * d * 0.6 + side * t * 0.3) for d in (-1, 1)))
        card(m, name, rows, cols, ns, (0, 0, 1, 1) if r.random() < 0.5 else (1, 0, 0, 1))


def carpet(m, at, wide, deep, seed, turn=0.0, tone=1.0, far=False):
    """Cushion plants grown into a mat: the picture from above, domed, over its own copy."""
    r = random.Random(seed)
    x, y, z = at
    layers = 1 if far else 3 if kit.detail == 1 else 2
    n = 2 if far else 4
    for q in range(layers):
        k, h = 1 - 0.12 * q, 0.016 * q
        c, s = math.cos(turn + 1.3 * q), math.sin(turn + 1.3 * q)
        P = lambda i, j: (lambda u, v: np.array((x + (u * c - v * s) * wide * k, y + h + 0.17 * min(wide, deep) * max(0, 1 - (2 * u) ** 2) * max(0, 1 - (2 * v) ** 2) ** 0.8, z + (u * s + v * c) * deep * k)))(j / n - 0.5, 0.5 - i / n)
        for i in range(n):
            pts = [[P(i + a, j) for j in range(n + 1)] for a in (0, 1)]
            for j in range(n):
                q4 = [pts[0][j], pts[0][j + 1], pts[1][j + 1], pts[1][j]]
                s0 = 2 * SLOT["cushions"]
                uv = [(s0 + (j + a) / n, 1 - (i + b) / n) for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))]
                N = [unit(UP + (p - np.array((x, y, z))) * (1.2, 0, 1.2) / min(wide, deep)) for p in q4]
                m.poly(q4, [((0.55 + 0.15 * q if layers > 1 else 0.8) + 0.15 * (0 < i + b < n and 0 < j + a < n),) * 3 for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))] if tone == 1 else (tone,) * 3, normals=N, uv=uv)


def hosta(m, x, y, z, size, kind, seed, far=False):
    """Broad ribbed leaves on their stalks, arching out in three storeys."""
    r = random.Random(seed)
    crop = ((0, 0, .5, .5), (.5, 0, 1, .5), (0, .5, .5, 1), (.5, .5, 1, 1))[kind]
    dim = (1, 1, 0.72, 0.9)[kind]
    if far:
        for k in range(6):
            a = math.tau * k / 6
            blade(m, "hosta", (x, y + 0.10, z), a, size * 1.0, size * 0.75, 0.5, 0.45, crop, 0.85 * dim, 1)
        return
    for storey, (n, long_, up) in enumerate(((9, 1.0, 0.18), (8, 0.88, 0.42), (5, 0.66, 0.75))):
        n = n if kit.detail == 1 else max(4, n - 3)
        for k in range(n):
            a = math.tau * (k + 0.35 * storey) / n + r.uniform(-0.2, 0.2)
            L = size * long_ * r.uniform(0.85, 1.12)
            blade(m, "hosta", (x + 0.05 * math.cos(a), y + size * up * 0.55, z + 0.05 * math.sin(a)), a, L, L * 0.72, up * 0.9, 0.55, crop, (0.55 + 0.2 * storey + r.uniform(0, 0.08)) * dim, 3 if kit.detail == 1 else 2)


def blade(m, name, o, way, long_, wide, rise, droop, crop, tone, steps=3):
    """One pictured leaf from its foot at o towards the bearing `way`: it rises, then hangs,
    and is cupped along the rib."""
    o, d = np.asarray(o, float), np.array((math.cos(way), 0, math.sin(way)))
    side = np.array((d[2], 0, -d[0]))
    line = [o + d * long_ * t * (1 - 0.12 * t) + UP * long_ * (rise * t - droop * t * t) for t in np.linspace(0, 1, steps + 1)]
    mid = (crop[0] + crop[2]) / 2
    for s, part in ((-1, (crop[0], crop[1], mid, crop[3])), (1, (mid, crop[1], crop[2], crop[3]))):
        rows, cols, ns = [], [], []
        for k, c in enumerate(line):
            e = c + side * s * wide / 2 + UP * wide * 0.13
            rows.append((e, c) if s < 0 else (c, e))
            cols.append(tone * (0.7 + 0.3 * k / steps))
            n = unit(UP * 0.9 + d * (0.1 + 0.5 * k / steps) - side * s * 0.25)
            ns.append((n, n))
        card(m, name, rows, cols, ns, part)


def fern(m, x, y, z, size, seed, far=False):
    r = random.Random(seed)
    n = 5 if far else 13 if kit.detail == 1 else 8
    for k in range(n):
        third = r.randrange(3) / 3
        blade(m, "fern", (x, y, z), math.tau * k / n + r.uniform(-0.2, 0.2), size * r.uniform(0.8, 1.15), size * 0.36, r.uniform(0.75, 1.15), r.uniform(0.55, 0.8), (third + 0.005, 0, third + 0.328, 1), r.uniform(0.75, 0.98), 1 if far else 4 if kit.detail == 1 else 2)


def rock(m, x, y, z, w, h, d, seed, colour=0xA39C8E, far=False):
    """A quarried stone, half sunk: flat faces broken along planes, worn at the arrises."""
    r = random.Random(seed)
    # A flattish bed face on top, steep breaks all round.
    turn = r.uniform(0, 6)
    planes = [(unit((r.uniform(-0.25, 0.25), 1, r.uniform(-0.25, 0.25))), r.uniform(0.62, 0.8))]
    planes += [(unit((math.cos(turn + math.tau * k / 6 + r.uniform(-0.4, 0.4)), r.uniform(-0.1, 0.55), math.sin(turn + math.tau * k / 6 + r.uniform(-0.4, 0.4)))), r.uniform(0.55, 0.82)) for k in range(6)]
    planes += [(unit((r.gauss(0, 1), r.uniform(0.3, 1), r.gauss(0, 1))), r.uniform(0.74, 0.9)) for _ in range(5)]
    a, b = (4, 8) if far else (14, 26) if kit.detail == 1 else (6, 12)
    rows = []
    for i in range(a + 1):
        t = -0.6 + (math.pi / 2 + 0.6) * i / a
        row = []
        for j in range(b):
            f = -math.tau * j / b
            v = np.array((math.cos(t) * math.cos(f), math.sin(t), math.cos(t) * math.sin(f)))
            k = min([1.0] + [c / max(1e-3, float(v @ p)) for p, c in planes if v @ p > 0.05])
            k *= 1 + 0.012 * math.sin(7 * f + seed) * math.cos(5 * t + 2 * f) + (0 if far else r.uniform(-0.006, 0.006))
            row.append((x + v[0] * k * w / 2, y + v[1] * k * h, z + v[2] * k * d / 2))
        rows.append(row)
    m.grid(rows, colour, GRANITE, 0.9, wrap=True, sharp=0.38)


def soil(m, wide, deep, seed, high=0.06, far=False):
    """The bed: bark and earth with a wandering edge, heaped a little."""
    r = random.Random(seed)
    phase = [r.uniform(0, 6) for _ in range(4)]
    a, b = (2, 10) if far else (7, 34) if kit.detail == 1 else (4, 18)
    rows = []
    for i in range(a + 1):
        k = 1 - i / a
        row = []
        for j in range(b):
            f = -math.tau * j / b
            c, s = math.cos(f), math.sin(f)
            e = (abs(c) ** 5 + abs(s) ** 5) ** -0.2 * (1 + 0.025 * math.sin(5 * f + phase[0]) + 0.02 * math.sin(9 * f + phase[1]))
            y = -0.05 if i == 0 else high * (1 - k ** 3) * (1 if far else 0.85 + 0.3 * r.random()) + 0.012
            row.append((c * e * k * wide / 2, y, s * e * k * deep / 2))
        rows.append(row)
    m.grid(rows, MULCH, SAND, 0.95, wrap=True, sharp=1.2)
    if far or kit.detail < 1:
        return
    # Chips of bark, some on edge, some on the grass.
    for _ in range(150):
        x, z = r.uniform(-0.5, 0.5) * wide * 1.0, r.uniform(-0.5, 0.5) * deep * 1.02
        f, t, l, w = r.uniform(0, math.tau), r.uniform(-0.5, 0.5), r.uniform(0.02, 0.055), r.uniform(0.008, 0.02)
        u, v = np.array((math.cos(f), math.sin(t) * 0.6, math.sin(f))) * l, np.array((-math.sin(f), r.uniform(-0.4, 0.4), math.cos(f))) * w
        inside = max(abs(2 * x / wide), abs(2 * z / deep)) < 0.93
        c = np.array((x, (high + 0.014) if inside else 0.01, z))
        q = [c - u - v, c - u + v, c + u + v * 0.6, c + u - v * 0.7]
        m.poly(q, r.choice([0x6B4C34, 0x7D5C40, 0x4A3526, 0x8C6C4E]), WOOD, 0.8, normals=[UP] * 4)


def edging(m, wide, z, seed, far=False):
    """Clinkers set on their corners along the front, as grandfather did."""
    r = random.Random(seed)
    n = round(wide / 0.105)
    if far:
        return m.box((-wide / 2, -0.03, z - 0.03), (wide / 2, 0.085, z + 0.03), 0x7A4A38, CERAMIC, 0.8, skip="-y")
    for i in range(n):
        x = -wide / 2 + wide * (i + 0.5) / n
        c = np.array((x, -0.012 + r.uniform(-0.01, 0.008), z + r.uniform(-0.008, 0.008)))
        m.move(c, rot("y", r.uniform(-0.05, 0.05)) @ rot("z", 0.72 + r.uniform(-0.07, 0.07)))
        m.box((-0.055, -0.11, -0.033), (0.055, 0.11, 0.033), r.choice([0x8A4E3A, 0x7C4433, 0x965A44, 0x6B3E32]), CERAMIC, 0.8, bevel=0.005, skip="-y")
    m.move()





# --- The pieces.
def bed_roses(m, far=False):
    """Roses behind lavender, edged with bricks: the cottage garden's front row."""
    soil(m, 2.62, 1.0, 3, far=far)
    edging(m, 2.5, -0.47, 5, far)
    for i, (x, h) in enumerate(((-0.98, 0.95), (-0.32, 0.82), (0.36, 1.0), (1.02, 0.86))):
        z = 0.10 + 0.05 * (i % 2)
        rooted(m, "rose", (x, 0.05, z), 0.50, 0.62 * h, 11 + i, 4, 0.40, 0, far, 0.8)
        clump(m, (x, 0.58 * h, z), (0.34, 0.36 * h, 0.28), [("rose", 1)], 26, 0.42, 31 + i, -0.5, core=False, far=far, lift=0.6)
    for i in range(6):
        x = -1.10 + 0.44 * i
        rooted(m, "lavender", (x, 0.04, -0.26 + 0.03 * (i % 2)), 0.52, 0.46 + 0.05 * (i % 3), 51 + i, 5, 0.42, 2, far)


def bed_summer(m, far=False):
    """Perennials that flower one after another."""
    soil(m, 2.62, 1.0, 8, far=far)
    for i, (name, x, z, w, h) in enumerate((("phlox", -0.94, 0.16, 0.68, 0.90), ("daisies", -0.44, 0.22, 0.52, 0.80), ("daisies", -0.12, 0.12, 0.50, 0.70), ("grass", 0.46, 0.18, 1.00, 1.08), ("phlox", 1.02, 0.17, 0.62, 0.78),
                                            ("daylily", -0.60, -0.16, 0.80, 0.66), ("daisies", 0.90, -0.14, 0.44, 0.52), ("lavender", 0.16, -0.20, 0.54, 0.48), ("daylily", 0.52, -0.22, 0.60, 0.50), ("lavender", -1.08, -0.22, 0.50, 0.42))):
        rooted(m, name, (x, 0.04, z), w, h, 61 + i, 6, 0.40, 3, far)
    for i, (x, w) in enumerate(((-0.86, 0.42), (-0.30, 0.50), (0.24, 0.40), (0.74, 0.46), (1.14, 0.30))):
        carpet(m, (x, 0.045, -0.41), w, 0.30, 71 + i, i * 1.1, far=far)


def bed_shade(m, far=False):
    """For the north side: rhododendron, hydrangea, hostas and ferns."""
    soil(m, 2.62, 1.0, 13, far=far)
    clump(m, (-0.72, 0.46, 0.10), (0.56, 0.50, 0.40), [("rhododendron", 1), ("rhododendron-flowers", 1.3)], 50, 0.58, 81, -0.55, far=far)
    clump(m, (0.62, 0.40, 0.14), (0.52, 0.42, 0.36), [("hydrangea", 1)], 44, 0.56, 82, -0.55, far=far)
    for i, (x, z, s, k) in enumerate(((-0.22, -0.26, 0.36, 1), (0.36, -0.32, 0.32, 0), (1.10, -0.24, 0.34, 2), (-1.12, -0.28, 0.28, 3))):
        hosta(m, x, 0.05, z, s, k, 91 + i, far)
    fern(m, 0.02, 0.05, 0.22, 0.62, 95, far)
    fern(m, 1.17, 0.05, 0.24, 0.50, 96, far)
    fern(m, 0.74, 0.05, -0.34, 0.36, 97, far)
    if not far:
        carpet(m, (-0.60, 0.045, -0.40), 0.36, 0.22, 98, 0.6)


def bed_evergreen(m, far=False):
    """Low conifers, clipped box and stones: the bed that asks for nothing."""
    soil(m, 2.62, 1.0, 18, far=far)
    cone(m, (-0.98, 0.04, 0.12), 0.27, 1.25, 80, 0.30, 101, far)
    clump(m, (0.10, 0.18, 0.08), (0.68, 0.30, 0.40), [("juniper", 1)], 64, 0.50, 102, -0.4, far=far, lift=0.75)
    clump(m, (1.00, 0.30, 0.08), (0.34, 0.33, 0.33), [("box", 1)], 60, 0.33, 103, -0.75, far=far)
    clump(m, (-0.46, 0.17, -0.20), (0.21, 0.20, 0.21), [("box", 1)], 34, 0.26, 104, -0.75, far=far)
    rock(m, 0.62, 0.02, -0.28, 0.42, 0.24, 0.30, 4, far=far)
    rock(m, -0.98, 0.0, -0.30, 0.34, 0.20, 0.26, 7, 0x968F84, far)
    rooted(m, "grass", (0.24, 0.04, -0.32), 0.46, 0.44, 105, 5, 0.5, 2, far)
    if not far:
        rock(m, 0.92, 0.02, -0.38, 0.20, 0.11, 0.16, 9)
        carpet(m, (-0.72, 0.05, -0.38), 0.40, 0.24, 106, 0.4)
        carpet(m, (1.10, 0.05, -0.32), 0.34, 0.26, 107, 2.0)


def cone(m, at, r0, high, n, size, seed, far=False):
    """Arborvitae: a spindle of fans that point upwards."""
    r = random.Random(seed)
    at = np.asarray(at, float)
    f = [r.uniform(0, 6.3) for _ in range(3)]
    wide = lambda t: r0 * min(1, 0.80 + 1.6 * t) * (1 - t ** 1.6) ** 0.85 + 0.015
    swell = lambda t, a: 1 + 0.10 * math.sin(2 * a + 5 * t + f[0]) + 0.08 * math.sin(3 * a - 9 * t + f[1]) + 0.06 * math.sin(a + 17 * t + f[2])
    ts = [0, 0.12, 0.35, 0.6, 0.82, 0.97]
    before = len(m.v)
    m.move(at).lathe([(wide(t) * 0.66, t * high * 0.96) for t in ts], 0x34461F if far else INSIDE, 6 if far else 10, CLOTH, 0.95, sharp=3)
    m.move()
    n, s0 = (max(12, round(n * 0.18)), size * 1.9) if far else (count(n), size * GROW())
    for i in range(n):
        t = 1 - ((i + 0.5) / n) ** 0.66
        a = i * 2.39996 + r.uniform(-0.3, 0.3)
        out = np.array((math.cos(a), 0, math.sin(a)))
        s = s0 * r.uniform(0.8, 1.2) * (1 - 0.35 * t)
        c = at + out * wide(t) * r.uniform(0.70, 1.0) * swell(t, a) + UP * (t * high * 0.93 + 0.05)
        side = np.array((-out[2], 0, out[0]))
        right = unit(side + out * r.uniform(-0.75, 0.75))
        # Seen from above, upright fans would leave only the dark inside.
        up = unit(UP + out * (r.uniform(-0.95, -0.5) if far else r.uniform(0.05, 0.40)) + side * r.uniform(-0.25, 0.25))
        tone = (0.52 + 0.48 * t) * r.uniform(0.82, 1.0)
        P = [(c - right * s / 2 - up * s * 0.35, c + right * s / 2 - up * s * 0.35), (c - right * s / 2 + up * s * 0.65, c + right * s / 2 + up * s * 0.65)]
        N = [tuple(unit(out * 1.0 + right * d * 0.4 + UP * (0.25 + 0.5 * t)) for d in (-1, 1)) for _ in P]
        card(m, "thuja", P, [tone * 0.72, tone], N, (0, 0, 1, 1) if r.random() < 0.5 else (1, 0, 0, 1))
    # The tip.
    for k in range(4 if not far else 2):
        a = 0.3 + 0.8 * k
        w = np.array((math.cos(a), 0, math.sin(a))) * r0 * (0.55 - 0.08 * k)
        c = at + UP * high * (0.80 + 0.03 * k)
        out = np.array((-w[2], 0, w[0]))
        card(m, "thuja", [(c - w, c + w), (c - w * 0.6 + UP * high * 0.20, c + w * 0.6 + UP * high * 0.20)], [0.8, 1.0], [(unit(UP * 0.5 - w / r0 + out), unit(UP * 0.5 + w / r0 + out))] * 2)


def thuja(m, far=False):
    cone(m, (0, 0, 0), 0.50, 2.7, 270, 0.38, 111, far)
    if not far:
        soil(m, 1.05, 1.05, 23, 0.03)


def rhododendron(m, far=False):
    """An old bush as high as a person."""
    clump(m, (0, 0.72, 0), (1.05, 0.88, 0.95), [("rhododendron", 1), ("rhododendron-flowers", 1.2)], 150, 0.78, 121, -0.75, far=far)
    if not far:
        soil(m, 1.9, 1.75, 28, 0.03)


def rockery(m, far=False):
    """The Sunday gardener's alpine heap: marlstone, dwarf conifers, stonecrop and thyme."""
    top = lambda x, z: 0.42 * max(0, 1 - (x / 1.35) ** 2 - (z / 0.95) ** 2) ** 0.8
    r = random.Random(33)
    a, b = (3, 12) if far else (9, 30) if kit.detail == 1 else (5, 16)
    rows = []
    for i in range(a + 1):
        k = 1 - i / a
        rows.append([(lambda x, z: (x, -0.05 if i == 0 else top(x, z) + (0 if far else r.uniform(-0.012, 0.012)), z))(1.33 * k * math.cos(f), 0.93 * k * math.sin(f)) for f in (-math.tau * j / b for j in range(b))])
    m.grid(rows, MULCH, SAND, 0.95, wrap=True, sharp=1.2)
    stones = [(-1.02, 0.46, 0.52, 0.30, 0.40), (-0.42, 0.74, 0.58, 0.28, 0.36), (0.26, 0.78, 0.50, 0.26, 0.34), (0.88, 0.58, 0.56, 0.32, 0.42), (1.18, 0.02, 0.44, 0.26, 0.48), (-1.22, -0.12, 0.40, 0.24, 0.46),
              (-0.46, 0.22, 0.46, 0.26, 0.34), (0.42, 0.24, 0.52, 0.28, 0.36), (0.02, -0.18, 0.44, 0.28, 0.32), (-0.72, -0.60, 0.50, 0.26, 0.36), (0.12, -0.80, 0.56, 0.24, 0.34), (0.82, -0.56, 0.46, 0.28, 0.38)]
    for i, (x, z, w, h, d) in enumerate(stones):
        rock(m, x, top(x, z) - 0.03, z, w, h, d, 40 + i, [0xB3A88F, 0xA79D88, 0xBCB098, 0x9A9486][i % 4], far)
    clump(m, (0.62, top(0.62, -0.1) + 0.12, -0.12), (0.52, 0.24, 0.38), [("juniper", 1)], 54, 0.38, 131, -0.3, far=far, lift=0.8)
    cone(m, (-0.32, top(-0.32, -0.12), -0.14), 0.17, 0.80, 46, 0.22, 132, far)
    clump(m, (-0.86, top(-0.86, 0.1) + 0.11, 0.12), (0.19, 0.17, 0.19), [("box", 1)], 30, 0.24, 133, -0.7, far=far)
    rooted(m, "daylily", (0.10, top(0.1, 0.42), 0.46), 0.52, 0.46, 134, 5, 0.45, 2, far)
    rooted(m, "lavender", (-0.28, top(-0.28, -0.5), -0.50), 0.44, 0.40, 135, 5, 0.45, 2, far)
    rooted(m, "grass", (0.52, top(0.52, -0.5), -0.44), 0.46, 0.46, 136, 5, 0.5, 2, far)
    for i, (x, z, w) in enumerate(((-0.70, 0.52, 0.42), (-0.06, 0.58, 0.40), (0.56, 0.54, 0.46), (1.00, 0.24, 0.36), (-0.12, 0.20, 0.34), (-1.00, -0.36, 0.38), (-0.30, -0.72, 0.42), (0.46, -0.72, 0.40))):
        carpet(m, (x, top(x, z) + 0.02, z), w * 1.35, w * 1.05, 141 + i, i * 0.9, far=far)


def ivy(m, far=False):
    """Ivy over a fence's bay from the garden side: the whole of the inside, a thick crest and
    long shoots down the street side. From x = 0 to 2.6, 1 m high; the game stretches it."""
    grown(m, [("ivy", 1)], 150, 0.62, 151, far)


def climbing_rose(m, far=False):
    """Canes tied along the fence, all in flower on the sunny crest."""
    r = random.Random(161)
    if not far:
        for k in range(5):
            y, x0 = 0.35 + 0.15 * k, r.uniform(0.2, 1.0)
            m.tube(smooth([(1.25, -0.05, -0.22), (1.25 + (x0 - 0.6) * 0.4, y * 0.5, -0.20), (x0 if k % 2 else 2.6 - x0, y, -0.15), (0.05 if k % 2 else 2.55, y + 0.12, -0.14)], 4), [0.010] * 6 + [0.007] * 7, 0x5E6A3E, 6, WOOD, 0.6)
    grown(m, [("rose", 1)], 100, 0.44, 162, far, low=0.30)


def grown(m, pictures, n, size, seed, far, low=0.0):
    r = random.Random(seed)
    n, s0 = (30, size * 1.6) if far else (count(n), size * GROW())
    hill = lambda x: 1.02 + 0.07 * math.sin(2.1 * x + seed) + 0.05 * math.sin(5.3 * x)
    for i in range(n):
        x = 2.6 * ((i * 0.618034) % 1)
        part = r.random()
        s = s0 * r.uniform(0.6, 1.1)
        if part < 0.30:  # the crest
            y, z = hill(x) + r.uniform(-0.08, 0.05), r.uniform(-0.16, 0.14)
            face = unit((r.uniform(-0.4, 0.4), r.uniform(0.2, 0.8), z * 6 + r.uniform(-0.6, 0.6)))
            y -= 0.18 * s
        elif part < 0.78:  # the garden side
            y, z = low + (hill(x) - low) * r.uniform(0.05, 0.98), -0.18 - r.uniform(0, 0.09)
            face = unit((r.uniform(-0.45, 0.45), r.uniform(-0.05, 0.6), -1))
        else:  # hanging over the street
            y, z = hill(x) - abs(r.gauss(0, 0.26)) - 0.06, 0.12 + r.uniform(0, 0.07)
            y = max(y - 0.25 * s, 0.34)
            face = unit((r.uniform(-0.45, 0.45), r.uniform(-0.05, 0.6), 1))
        c = np.array((x, max(y, s * 0.35), z))
        right = unit(np.cross(UP + np.array((r.uniform(-0.5, 0.5), 0, 0)), face))
        up = unit(np.cross(face, right))
        tone = (0.52 + 0.48 * min(1, y / 1.0)) * r.uniform(0.80, 1.0)
        P = [(c - right * s / 2 - up * s / 2, c + right * s / 2 - up * s / 2), (c - right * s / 2 + up * s / 2, c + right * s / 2 + up * s / 2)]
        N = [tuple(unit(face * 0.8 + UP * (0.25 + 0.5 * (k > 0)) + right * d * 0.35) for d in (-1, 1)) for k in (0, 1)]
        card(m, r.choice(pictures)[0], P, [tone * 0.8, tone], N, (0, 0, 1, 1) if r.random() < 0.5 else (1, 0, 0, 1))
