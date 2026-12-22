"""What people have added to a shopfront: neon, lights, cables, a bell, plates, a bicycle, tables.
Built with the parts of shop_kit.py in the same wall metres; no Blender in here either."""
import math
from random import Random

from shop_kit import DOOR, GF, GG, add, cross, light, norm, scale, sub

STROKES = {
    "O": [[(0.5 + 0.5 * math.sin(a * math.tau / 14), 0.5 + 0.5 * math.cos(a * math.tau / 14)) for a in range(1, 15)]],
    "T": [[(0, 1), (1, 1)], [(0.5, 0.97), (0.5, 0)]], "E": [[(1, 1), (0, 1), (0, 0), (1, 0)], [(0.04, 0.5), (0.8, 0.5)]],
    "V": [[(0, 1), (0.5, 0), (1, 1)]], "N": [[(0, 0), (0, 1), (1, 0), (1, 1)]],
    "Ř": [[(0, 0), (0, 1), (0.8, 1), (0.98, 0.86), (0.98, 0.64), (0.8, 0.5), (0.04, 0.5)], [(0.5, 0.47), (1, 0)], [(0.22, 1.34), (0.5, 1.14), (0.78, 1.34)]],
}


def neon(k, p, word="OTEVŘENO", x=2.24, y=None, size=0.128):
    """Bent glass tube on a clear back, hung behind the pane on two chains."""
    y = y or p.F + 1.80
    z, wide, gap = GG - 0.055, 0.62, 0.32
    for i, letter in enumerate(word):
        x0 = x + i * size * (wide + gap)
        for line in STROKES[letter]:
            k.tube([(x0 + u * size * wide, y + v * size, z) for u, v in line], 0.0048, "neon", 6, False)
    r = x + len(word) * size * (wide + gap)
    for a, b in ((x + 0.12, y + size * 1.05), (r - 0.18, y + size * 1.05)):
        k.tube([(a, b, z - 0.012), (a, p.T - 0.06, z - 0.012)], 0.0016, "steel", 4, False)
    k.box(r - 0.10, p.T - 0.13, r + 0.08, p.T - 0.055, z - 0.05, z + 0.01, "black", 0.004)
    k.tube([(r - 0.03, y + size * 0.5, z - 0.01), (r + 0.03, y + size * 0.9, z - 0.02), (r + 0.01, p.T - 0.13, z - 0.02)], 0.003, "rubber", 5, False)


def beads(k, p):
    """A string of small lights that somebody taped along the frame."""
    w, z = p.W - 0.008, GG - 0.018
    top, low = p.F + 2.14 - 0.075, p.S + 0.12
    path, n = [], 22
    for i in range(n + 1):
        u = i / n
        path.append((DOOR + 0.08 + (w - DOOR - 0.15) * u, top - 0.030 * abs(math.sin(u * math.pi * 5)), z))
    for i in range(1, 15):
        path.append((w - 0.072 + 0.006 * math.sin(i * 2.1), top - (top - low) * i / 14, z))
    k.tube(path, 0.0014, "rubber", 3, False)
    for a, b in zip(path, path[1:]):
        for t in (0.25, 0.75):
            c, r = add(add(a, scale(sub(b, a), t)), (0, -0.007, 0.002)), 0.0042
            for s in ((1, 0), (0, 1), (-1, 0), (0, -1)):
                q = (-s[1], s[0])
                k.poly([add(c, (r * s[0], 0, r * s[1])), add(c, (0, r * 1.5, 0)), add(c, (r * q[0], 0, r * q[1]))], "bead")
                k.poly([add(c, (r * q[0], 0, r * q[1])), add(c, (0, -r * 1.5, 0)), add(c, (r * s[0], 0, r * s[1]))], "bead")


def shutter(k, p):
    """Rolled up: the box under the lintel, its guides down both sides and the bottom bar."""
    t, b = p.T - 0.012, p.T - 0.175
    k.box(0.012, b, p.W - 0.012, t, GF, -0.030, "case", 0.004)
    for x in (0.012, p.W - 0.040):
        k.box(x, 0.46, x + 0.028, b, GF, GF + 0.034, "alu", 0.002)
        k.front(x + 0.010, 0.47, x + 0.018, b, GF + 0.0345, "dark")
    k.box(0.045, b - 0.028, p.W - 0.045, b + 0.002, GF + 0.004, GF + 0.028, "alu", 0.003)
    for x in (0.6, p.W - 0.6):
        k.box(x - 0.03, b - 0.034, x + 0.03, b - 0.026, GF + 0.004, GF + 0.045, "alu", 0.002)


def wires(k, p):
    """Bell, junction box, cable clipped along the wall, a vent and the house's own plates."""
    x, y = -0.36, 1.42
    k.box(x - 0.045, y - 0.07, x + 0.045, y + 0.07, 0.02, 0.043, "alu", 0.004)
    for i in range(2):
        k.disc(x + 0.018, y + 0.022 - i * 0.052, 0.043, 0.009, 0.004, "steel", 10)
        k.front(x - 0.036, y + 0.013 - i * 0.052, x + 0.002, y + 0.031 - i * 0.052, 0.0434, "label")
    x, y = p.W + 0.40, 3.02
    k.box(x - 0.055, y - 0.055, x + 0.055, y + 0.055, 0.02, 0.066, "plastic", 0.006)
    for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        k.disc(x + a * 0.040, y + b * 0.040, 0.066, 0.006, 0.001, "steel", 6)
    k.tube([(x, y + 0.055, 0.035), (x + 0.004, y + 0.35, 0.030), (x - 0.01, 3.90, 0.030)], 0.005, "rubber", 5)
    k.tube([(x - 0.055, y, 0.035), (x - 0.20, y - 0.012, 0.030), (p.W + 0.02, y + 0.10, 0.034)], 0.005, "rubber", 5)
    k.tube([(x + 0.02, y - 0.055, 0.035), (x + 0.02, 2.2, 0.030), (x + 0.045, 1.75, 0.032), (x + 0.02, 1.32, 0.030)], 0.004, "white-cable", 5)
    for q in (3.35, 3.65, 2.7, 2.3):
        k.box(x - 0.006, q, x + 0.034, q + 0.012, 0.022, 0.040, "plastic", 0.002)
    # Kitchen vent with bent louvres.
    l, b, r, t = p.W + 0.72, 2.42, p.W + 1.08, 2.78
    k.ring(l, b, r, t, [(0, 0.02), (0, 0.044), (0.004, 0.048), (0.026, 0.048), (0.030, 0.040), (0.030, 0.0)], "zinc")
    k.front(l + 0.03, b + 0.03, r - 0.03, t - 0.03, 0.004, "dark")
    for i in range(7):
        y = b + 0.045 + i * 0.041
        lean = 0.004 * math.sin(i * 2.7)
        k.run(l + 0.030, r - 0.030, [(y - 0.010 + lean, 0.044), (y - 0.007 + lean, 0.046), (y + 0.026, 0.014), (y + 0.023, 0.012)], "zinc", False)
    # Enamel plates: number on the street in blue, number in the district in red.
    for x0, y0, x1, y1, m in ((-0.72, 2.46, -0.52, 2.62, "print:blue"), (-0.76, 2.66, -0.48, 2.86, "print:red")):
        k.box(x0, y0, x1, y1, 0.024, 0.031, "plastic", 0.003)
        k.front(x0 + 0.003, y0 + 0.003, x1 - 0.003, y1 - 0.003, 0.0315, m, [(0, 0), (1, 0), (1, 1), (0, 1)])


def table(k, x, z, floor, top="wood", w=0.62, d=0.62, h=0.735):
    """A cafe table: edge-banded top on a cast foot."""
    y, c = floor + h, 0.05
    path = [(x - w / 2 + c, z + d / 2), (x + w / 2 - c, z + d / 2), (x + w / 2, z + d / 2 - c), (x + w / 2, z - d / 2 + c),
            (x + w / 2 - c, z - d / 2), (x - w / 2 + c, z - d / 2), (x - w / 2, z - d / 2 + c), (x - w / 2, z + d / 2 - c)]
    k.poly([(a, y, b) for a, b in path], top, [((a - x) / w + 0.5, (b - z) / d + 0.5) for a, b in path])
    k.poly([(a, y - 0.026, b) for a, b in path][::-1], "black")
    for (a, b), (e, f) in zip(path, path[1:] + path[:1]):
        k.poly([(a, y - 0.026, b), (e, y - 0.026, f), (e, y, f), (a, y, b)], "black")
    k.tube([(x, floor + 0.03, z), (x, y - 0.03, z)], 0.030, "black", 10, False)
    for a in range(4):
        t = a * math.pi / 2 + math.pi / 4
        k.tube([(x, floor + 0.075, z), (x + 0.10 * math.cos(t), floor + 0.050, z + 0.10 * math.sin(t)), (x + 0.27 * math.cos(t), floor + 0.016, z + 0.27 * math.sin(t))], 0.016, "black", 6)


def pendant(k, x, z, top, drop, r=0.17):
    """An enamelled shade on a flex."""
    y = top - drop
    k.tube([(x, top, z), (x, y + 0.15, z)], 0.0035, "rubber", 5, False)
    k.tube([(x, top - 0.03, z), (x, top, z)], 0.04, "black", 12)
    n, shape = 24, [(0.022, 0.16), (0.030, 0.13), (0.070, 0.105), (0.125, 0.065), (r - 0.006, 0.012), (r, 0.0)]
    for (a, h), (b, g) in zip(shape, shape[1:]):
        for i in range(n):
            t, u = i * math.tau / n, (i + 1) * math.tau / n
            q = [(x + b * math.cos(t), y + g, z + b * math.sin(t)), (x + b * math.cos(u), y + g, z + b * math.sin(u)),
                 (x + a * math.cos(u), y + h, z + a * math.sin(u)), (x + a * math.cos(t), y + h, z + a * math.sin(t))]
            nor = [norm((math.cos(v), 0.8, math.sin(v))) for v in (t, u, u, t)]
            k.poly(q[::-1], "enamel", None, nor[::-1])
            k.poly([add(v, (0, -0.0015, 0)) for v in q], "enamel-in", None, [scale(v, -1) for v in nor])
    for i in range(10):
        t, u = i * math.tau / 10, (i + 1) * math.tau / 10
        for (a, h), (b, g) in (((0.0, -0.002), (0.022, 0.006)), ((0.022, 0.006), (0.030, 0.035)), ((0.030, 0.035), (0.016, 0.075))):
            k.poly([(x + a * math.cos(t), y + h, z + a * math.sin(t)), (x + a * math.cos(u), y + h, z + a * math.sin(u)),
                    (x + b * math.cos(u), y + g, z + b * math.sin(u)), (x + b * math.cos(t), y + g, z + b * math.sin(t))], "bulb-warm")


def planter(k, x, z, seed=3, w=0.72, d=0.30, h=0.42):
    """A zinc trough with a box bush that needs water."""
    k.box(x - w / 2, 0.01, x + w / 2, h, z - d / 2, z + d / 2, "zinc", 0.006, True)
    k.top(x - w / 2 + 0.01, x + w / 2 - 0.01, h + 0.001, z - d / 2 + 0.01, z + d / 2 - 0.01, "soil")
    r = Random(seed)
    for _ in range(1500):
        a, b = r.random() * math.tau, math.acos(r.uniform(-0.55, 1))
        q = r.uniform(0.72, 1.0) * (0.9 + 0.16 * math.sin(a * 3) * math.sin(b * 5))
        o = (math.sin(b) * math.cos(a), math.cos(b), math.sin(b) * math.sin(a))
        c = (x + o[0] * q * w * 0.52, h + 0.17 + o[1] * q * 0.27, z + o[2] * q * d * 0.66)
        n = norm(add(o, (r.uniform(-0.7, 0.7), r.uniform(-0.3, 0.8), r.uniform(-0.7, 0.7))))
        e = norm(cross(n, (r.random(), r.random(), r.random() + 0.1)))
        f = cross(n, e)
        s = r.uniform(0.011, 0.018)
        k.poly([add(c, scale(e, -s)), add(c, scale(f, -s * 0.6)), add(c, scale(e, s)), add(c, scale(f, s * 0.6))], "leaf" if r.random() < 0.93 else "leaf-dry")


def bicycle(k, x, z, lean=0.16, paint="bike"):
    """A city bicycle against the wall, its wheels along x. It leans towards the wall."""
    start = len(k.faces)
    R, base = 0.335, 1.08
    rear, front = (0.0, R, 0.0), (base, R, 0.0)
    bb, seat, head, fork = (0.44, 0.29, 0), (0.27, 0.80, 0), (0.86, 0.86, 0), (0.92, 0.68, 0)
    for hub in (rear, front):
        for rad, r, m, n in ((R - 0.016, 0.016, "tyre", 7), (R - 0.040, 0.008, "steel", 5)):
            k.tube([(hub[0] + rad * math.cos(i * math.tau / 40), hub[1] + rad * math.sin(i * math.tau / 40), 0) for i in range(41)], r, m, n, False)
        k.tube([add(hub, (0, 0, -0.045)), add(hub, (0, 0, 0.045))], 0.020, "steel", 8)
        for i in range(28):
            a, s = i * math.tau / 28, (1 if i % 2 else -1)
            k.tube([add(hub, (0.018 * math.cos(a + 1.3 * s), 0.018 * math.sin(a + 1.3 * s), 0.028 * s)), add(hub, ((R - 0.045) * math.cos(a), (R - 0.045) * math.sin(a), 0))], 0.0011, "steel", 3, False)
        k.tube([(hub[0] + (R + 0.022) * math.cos(t), hub[1] + (R + 0.022) * math.sin(t), 0) for t in [math.radians(a) for a in range(20, 175, 12)]], 0.020, "black", 6)
    for a, b, r in ((bb, seat, 0.015), (seat, head, 0.014), (bb, fork, 0.017), (head, fork, 0.017)):
        k.tube([a, b], r, paint, 8, False)
    for s in (-1, 1):
        k.tube([add(bb, (0, 0, 0.02 * s)), add(rear, (0, 0, 0.055 * s))], 0.009, paint, 6, False)
        k.tube([add(seat, (0, -0.03, 0.012 * s)), add(rear, (0, 0, 0.055 * s))], 0.008, paint, 6, False)
        k.tube([fork, (0.955, 0.60, 0.042 * s), add(front, (0, 0, 0.050 * s))], 0.010, paint, 6, False)
        k.tube([add(rear, (0, 0, 0.06 * s)), (-0.05, 0.72, 0.06 * s)], 0.005, "steel", 5, False)
        k.tube([(-0.17, 0.72, 0.06 * s), (0.25, 0.72, 0.06 * s)], 0.006, "steel", 5)
    k.tube([(0.27, 0.80, 0), (0.235, 0.93, 0)], 0.012, "steel", 8)
    x0 = h0 = w0 = 0
    for i in range(7):       # saddle
        u = i / 6
        w, h, q = 0.085 * (1 - u) ** 0.6 + 0.016, 0.955 - 0.012 * math.sin(math.pi * u), 0.12 + 0.27 * u
        if i:
            k.poly([(x0, h0, w0), (q, h, w), (q, h, -w), (x0, h0, -w0)], "saddle")
            for s in (1, -1):
                side = [(x0, h0 - 0.045, w0 * 0.7 * s), (q, h - 0.035, w * 0.7 * s), (q, h, w * s), (x0, h0, w0 * s)]
                k.poly(side if s > 0 else side[::-1], "saddle")
        x0, h0, w0 = q, h, w
    k.tube([head, (0.845, 0.98, 0), (0.86, 1.01, 0)], 0.012, "steel", 8)
    for s in (1, -1):
        k.tube([(0.86, 1.01, 0), (0.86, 1.04, 0.12 * s), (0.78, 1.05, 0.26 * s), (0.68, 1.04, 0.29 * s)], 0.011, "steel", 7)
        k.tube([(0.74, 1.045, 0.276 * s), (0.62, 1.035, 0.296 * s)], 0.017, "black", 8)
        k.tube([(0.83, 1.035, 0.15 * s), (0.84, 1.01, 0.2 * s), (0.75, 1.01, 0.285 * s)], 0.004, "steel", 4)
    k.tube([(0.85, 1.03, 0.1), (0.95, 1.0, 0.08), (0.90, 0.75, 0.02)], 0.0025, "rubber", 4, False)
    k.tube([(bb[0] + 0.095 * math.cos(i * math.tau / 20), bb[1] + 0.095 * math.sin(i * math.tau / 20), 0.048) for i in range(21)], 0.006, "steel", 5, False)
    for s, a in ((1, 0.6), (-1, 0.6 + math.pi)):
        e = (bb[0] + 0.17 * math.cos(a), bb[1] + 0.17 * math.sin(a), 0.062 * s)
        k.tube([(bb[0], bb[1], 0.055 * s), e], 0.009, "steel", 6)
        k.box(e[0] - 0.045, e[1] - 0.012, e[0] + 0.045, e[1] + 0.012, min(0.07 * s, 0.155 * s), max(0.07 * s, 0.155 * s), "black", 0.003, True)
    for y in (0.095, -0.03):
        k.tube([(bb[0], bb[1] + y, 0.048), (rear[0], R + (0.035 if y > 0 else -0.035), 0.048)], 0.004, "dark", 4, False)
    k.tube([(0.97, 0.80, 0), (1.005, 0.80, 0)], 0.036, "steel", 12)
    for i in range(11):      # wire basket
        u = i / 10
        for s in (1, -1):
            k.tube([(0.93 + 0.26 * u, 0.80, 0.13 * s), (0.92 + 0.30 * u, 1.03, 0.17 * s)], 0.0016, "black", 3, False)
        k.tube([(1.19, 0.80, -0.13 + 0.26 * u), (1.22, 1.03, -0.17 + 0.34 * u)], 0.0016, "black", 3, False)
        k.tube([(0.93, 0.80, -0.13 + 0.26 * u), (0.92, 1.03, -0.17 + 0.34 * u)], 0.0016, "black", 3, False)
        k.tube([(0.93 + 0.26 * u, 0.80, -0.13), (0.93 + 0.26 * u, 0.80, 0.13)], 0.0016, "black", 3, False)
    for y, a in ((0.80, 0.0), (0.92, 0.5), (1.03, 1.0)):
        x0, x1, w = 0.93 - 0.01 * a, 1.19 + 0.03 * a, 0.13 + 0.04 * a
        k.tube([(x0, y, -w), (x1, y, -w), (x1, y, w), (x0, y, w), (x0, y, -w)], 0.0035, "black", 5, False)
    c, s = math.cos(lean), math.sin(lean)
    lay = lambda q: (q[0], q[1] * c + q[2] * s, q[2] * c - q[1] * s)
    for i in range(start, len(k.faces)):
        pts, mat, uv, nor = k.faces[i]
        k.faces[i] = ([add(lay(q), (x, 0, z)) for q in pts], mat, uv, nor and [lay(q) for q in nor])


def litter(k, p, seed=7):
    r = Random(seed)
    for i in range(17):
        a = r.random() * math.tau
        d, e = (math.cos(a), 0, math.sin(a)), (r.uniform(-0.6, 2.6), 0.0055, 0.18 + abs(r.gauss(0, 0.45)))
        k.tube([e, add(e, scale(d, 0.017))], 0.0038, "filter", 6)
        if i % 3:
            k.tube([add(e, scale(d, 0.017)), add(e, scale(d, r.uniform(0.022, 0.034)))], 0.0036, "paper", 6)


def house(k, p, left=-6.5, right=12.0):
    """The late nineteenth-century house around it: ruled render over a coarser foot, a string course, windows."""
    outer, top, foot, rows = 0.153, 4.02, 0.86, 8
    high = (top - foot) / rows
    for row in range(rows):
        b, t = foot + row * high + 0.011, foot + (row + 1) * high - 0.011
        step = [0.55 * (row % 2) + 1.1 * i for i in range(14)]
        if b < p.T + outer:
            runs = [(left, -outer, [-outer - s for s in step]), (p.W + outer, right, [p.W + outer + s for s in step])]
        else:
            runs = [(left, right, [left + s for s in step])]
        for l, e, marks in runs:
            marks = [l] + sorted(m for m in marks if l + 0.2 < m < e - 0.2) + [e]
            for a, c in zip(marks, marks[1:]):
                k.box(a + (0.011 if a != l else 0), b, c - (0.011 if c != e else 0), t, -0.02, 0.022, "plaster", 0.011)
    for l, e in ((left, -outer - 0.019), (p.W + outer + 0.019, right)):
        k.run(l, e, [(0, 0.045), (foot - 0.03, 0.045), (foot, 0.018)], "plinth", False)
        k.front(l, foot - 0.02, e, p.T + outer + 0.4, -0.012, "plaster")
    k.front(left, p.T + outer, right, top + 0.05, -0.012, "plaster")
    k.run(left, right, [(4.0, 0.0), (4.02, 0.045), (4.06, 0.05), (4.10, 0.09), (4.18, 0.10), (4.22, 0.15), (4.27, 0.16), (4.275, 0.0)], "plaster", False)
    k.run(left, right, [(4.268, 0.166), (4.277, 0.166), (4.31, 0.0)], "zinc", False)
    # Upper floors: smooth render with windows in moulded surrounds.
    floors, cols = [(5.05, 7.05), (8.55, 10.45)], [-4.7, -2.5, -0.35, 1.8, 3.95, 6.1, 8.3, 10.5]
    ys = [4.28] + [v for q in floors for v in q] + [13.0]
    for i, (b, t) in enumerate(zip(ys, ys[1:])):
        if i % 2 == 0:
            k.front(left, b, right, t, 0.0, "plaster")
        else:
            xs = [left] + [v for c in cols for v in (c - 0.55, c + 0.55)] + [right]
            for a, c in list(zip(xs, xs[1:]))[::2]:
                k.front(a, b, c, t, 0.0, "plaster")
    for f, (b, t) in enumerate(floors):
        for n, c in enumerate(cols):
            l, e, tr = c - 0.55, c + 0.55, b + (t - b) * 0.70
            k.ring(l, b, e, t, [(0, 0.0), (0, -0.20)], "plaster")
            k.arch(l, e, t, [(0, 0.0), (0, 0.03), (0.015, 0.04), (0.10, 0.04), (0.11, 0.05), (0.15, 0.05), (0.155, 0.0)], "plaster", b)
            k.run(l - 0.20, e + 0.20, [(b - 0.12, 0.0), (b - 0.10, 0.06), (b - 0.05, 0.08), (b - 0.03, 0.12), (b, 0.12), (b + 0.02, -0.05)], "plaster")
            if f == 0:
                k.run(l - 0.24, e + 0.24, [(t + 0.30, 0.0), (t + 0.32, 0.05), (t + 0.36, 0.06), (t + 0.40, 0.13), (t + 0.45, 0.14), (t + 0.47, 0.0)], "plaster")
            for q in ((l, b, c, tr), (c, b, e, tr), (l, tr, c, t), (c, tr, e, t)):
                light(k, *q, "window-paint")
            lit = (f, n) in ((0, 3), (1, 1))
            k.front(l, b, e, t, GG - 0.35, "home-lit" if lit else "home-dark")
            for a, d in ((l, l + 0.26), (e - 0.26, e)):
                k.front(a, b, d, t, GG - 0.10, "curtain-lit" if lit else "curtain")
    # Downpipe with its brackets and iron foot.
    x = left + 3.1
    k.tube([(x, 1.35, 0.115), (x, 13.0, 0.115)], 0.055, "zinc", 14)
    k.tube([(x, 0.02, 0.115), (x, 1.40, 0.115)], 0.062, "iron", 14)
    for y in (1.45, 3.6, 6.3, 9.2):
        k.tube([(x, y, 0.115), (x, y + 0.03, 0.115)], 0.066, "zinc", 14)
    # Meter cabinet let into the foot of the wall.
    l = p.W + 1.72
    k.box(l, 0.42, l + 0.78, 1.60, 0.03, 0.062, "cabinet", 0.005)
    for y in (0.60, 1.42):
        k.disc(l + 0.70, y, 0.062, 0.016, 0.004, "steel", 12)
