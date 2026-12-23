"""What stands on Prague's flat roofs, each fitted over the plain block of the city's roof
plan (sop-world's osm_buildings/details.rs): lift houses, air conditioners and their ducts,
vents, hatches, skylights, solar panels and phone masts. Joined to the bank by build.py.

The origin is the middle of the block's foot, half the block's half sizes, and an upright
anchor of 1 counts from its top. Everything keeps clear of the block by C.
"""
import math

MASONRY, SLAB, CLAY, STEEL, SOOT, FLASHING, TIMBER, IRON, GLASS, FRAME, PAINT, RUBBER, SHEET, WALL, OPAL, CELL, FAN, LOUVRE, COIL, PLASTIC, YELLOW = range(21)
A = lambda a, o=0.0: (a, o)
C = 0.022


def quad(m, axis, at, X, Y, mat, want, ao=1.0):
    """A level or upright rectangle: axis 0, 1, 2 is held at `at`, the others run X and Y."""
    pts = []
    for u, w in ((0, 0), (1, 0), (1, 1), (0, 1)):
        p = [X[u], Y[w]]
        p.insert(axis, at)
        pts.append(tuple(p))
    n = [0, 0, 0]
    n[axis] = want
    m.poly(pts, mat, n, ao)


def upright(m, X, Z, profile, mat, n, aos=None, top=False):
    """Turn a profile about an upright axis; with `top` heights count from the block's top."""
    assert aos is None or len(aos) == len(profile), profile
    m.lathe(X, Z, profile, mat, n, aos, A(1 if top else 0))


def fan(m, X, Z, near):
    """A fan in the top of a unit: a raised ring, blades, and the wire guard over them."""
    R, n = 0.37, 20 if near else 10
    if near:
        upright(m, X, Z, [(R + 0.045, 0.0), (R + 0.035, 0.085), (R + 0.02, 0.10), (R, 0.10), (R - 0.012, 0.085), (R - 0.012, C + 0.004)], [FRAME] * 4 + [SOOT], n, [0.6, 1, 1, 1, 0.7, 0.3], True)
        disc(m, X, Z, R, C + 0.002, SOOT, n, 0.5)
        for k in range(5):
            t = 2 * math.pi * k / 5
            c, s = math.cos(t), math.sin(t)
            c1, s1 = math.cos(t + 0.75), math.sin(t + 0.75)
            c2, s2 = math.cos(t + 0.62), math.sin(t + 0.62)
            P = lambda x, y, z: ((X[0], X[1] + x), A(1, y), (Z[0], Z[1] + z))
            m.poly([P(0.08 * c, 0.062, 0.08 * s), P((R - .03) * c, 0.066, (R - .03) * s), P((R - .03) * c1, 0.030, (R - .03) * s1), P(0.08 * c2, 0.040, 0.08 * s2)], RUBBER, (0, 1, 0), 0.9)
        upright(m, X, Z, [(0.085, 0.03), (0.085, 0.072), (0.06, 0.08), (0.0, 0.08)], FRAME, 10, None, True)
        disc(m, X, Z, R + 0.012, 0.101, FAN, n)
    else:
        upright(m, X, Z, [(R + 0.045, 0.0), (R + 0.03, 0.10), (R, 0.10)], FRAME, n, [0.6, 1, 1], True)
        disc(m, X, Z, R + 0.004, 0.099, FAN, n)


def disc(m, X, Z, r, y, mat, n, ao=1.0):
    p = lambda k: ((X[0], X[1] + r * math.cos(2 * math.pi * k / n)), A(1, y), (Z[0], Z[1] + r * math.sin(2 * math.pi * k / n)))
    m.poly([p(k) for k in range(n)], mat, (0, 1, 0), ao)


def shell(m, mat, top, near, seam=True):
    """Sides and top just outside the block."""
    m.ring([(C, 0.0), (C, 0.10), (C + (0.004 if near else 0), 0.10)] if near else [(C, 0.0), (C, 0.1)], [IRON, IRON] if near else IRON, [0.5, 0.7, 0.7][: 3 if near else 2])
    m.ring([(C, 0.10), (C, 1.0)], mat, [0.75, 1], lambda v: A(0, v) if v < 0.5 else A(1, 0.0))
    m.ring([(C, 0.0), (C, C - 0.006), (C - 0.012, C)], mat, None, lambda v: A(1, v))
    quad(m, 1, A(1, C), (A(-1, -C + 0.012), A(1, C - 0.012)), (A(-1, -C + 0.012), A(1, C - 0.012)), top, 1)


def unit(near, make):
    """An air conditioner's outdoor unit. Part 1: one fan in the middle; 2: two."""
    m = make((0.55, 0.5), 0)
    m.high = 1.2
    shell(m, FRAME, FRAME, near)
    # Coils behind a wire net on three sides, the fourth is a door with a handle and a plate.
    e = C + 0.003
    for s in (-1, 1):
        quad(m, 0, A(s, s * e), (A(0, 0.17), A(1, -0.10)), (A(-1, 0.09), A(1, -0.09)), COIL, s, 0.9)
    quad(m, 2, A(-1, -e), (A(-1, 0.09), A(1, -0.09)), (A(0, 0.17), A(1, -0.10)), COIL, -1, 0.9)
    if near:
        for sx in (-1, 1):
            for sz in (-1, 1):
                m.box((A(sx, sx * (C + 0.008) - 0.03), A(sx, sx * (C + 0.008) + 0.012 * sx + 0.018)), (A(0, 0.10), A(1, -0.06)), (A(sz, sz * (C + 0.008) - 0.03), A(sz, sz * (C + 0.008) + 0.012 * sz + 0.018)), FRAME, "yY")
        m.box((A(-1, 0.10), A(0, -0.02)), (A(0, 0.17), A(1, -0.14)), (A(1, C), A(1, C + 0.010)), FRAME, "z")
        m.box((A(0, 0.02), A(1, -0.10)), (A(0, 0.17), A(1, -0.14)), (A(1, C), A(1, C + 0.010)), FRAME, "z")
        m.box((A(0, 0.05), A(0, 0.075)), (A(0, 0.55), A(0, 0.70)), (A(1, C + 0.01), A(1, C + 0.035)), RUBBER, "z")
        quad(m, 2, A(1, C + 0.0115), (A(1, -0.32), A(1, -0.14)), (A(1, -0.34), A(1, -0.22)), PLASTIC, 1)
        # Two lagged pipes that drop out of the back and run off over the roof.
        for k, r in ((0, 0.032), (1, 0.022)):
            z = -0.14 - 0.09 * k
            m.bar((C, 0.34, z), (C + 0.16, 0.30, z), r, RUBBER, ((1, 0, 1), (1, 0, 1)), 6)
            m.bar((C + 0.15, 0.31, z), (C + 0.17, 0.05, z), r, RUBBER, ((1, 0, 1), (1, 0, 1)), 6)
        # Rubber feet on two rails.
    for sz in (-1, 1):
        m.box((A(-1, -0.10), A(1, 0.10)), (A(0, 0.0), A(0, 0.07)), (A(sz, -sz * 0.18 - 0.04), A(sz, -sz * 0.18 + 0.04)), RUBBER, "y")
    m.part = 1
    fan(m, A(0), A(0), near)
    m.part = 2
    for s in (-0.5, 0.5):
        fan(m, A(s), A(0), near)
    return m


def handler(near, make):
    """A large air handling unit in insulated panels, or a plant enclosure. Part 1: a
    louvred hood at one end; 2: a round exhaust with a cowl; 3: a duct that turns down."""
    m = make((1.4, 1.0), 0)
    m.high = 1.6
    shell(m, FRAME, FRAME, near)
    e = C + 0.004
    for s in (-1, 1):
        quad(m, 0, A(s, s * e), (A(0, 0.32), A(1, -0.22)), (A(-1, 0.22), A(1, -0.22)), LOUVRE, s)
    if near:
        # Panel joints covered by strips, corner posts, and doors with two handles each.
        for a in (-1, -0.34, 0.34, 1):
            for s in (-1, 1):
                o = -0.03 if a == 1 else 0.03 if a == -1 else 0
                m.box((A(a, o - 0.03), A(a, o + 0.03)), (A(0, 0.10), A(1, C)), (A(s, s * C), A(s, s * (C + 0.014))), STEEL, "yY" + ("z" if s > 0 else "Z"))
        for a in (-0.34, 0.34):
            m.box((A(a, -0.03), A(a, 0.03)), (A(1, C), A(1, C + 0.016)), (A(-1, -C), A(1, C)), STEEL, "y")
        for s in (-1, 1):
            for y in (0.42, 0.95):
                m.box((A(0.34, -0.12), A(0.34, -0.08)), (A(0, y), A(0, y + 0.16)), (A(s, s * C), A(s, s * (C + 0.05))), RUBBER)
        quad(m, 2, A(1, C + 0.003), (A(-1, 0.16), A(-1, 0.42)), (A(1, -0.42), A(1, -0.24)), PLASTIC, 1)
        quad(m, 2, A(1, C + 0.003), (A(0, -0.07), A(0, 0.07)), (A(1, -0.40), A(1, -0.28)), YELLOW, 1)
    for a in (-0.9, -0.3, 0.3, 0.9) if near else ():
        m.box((A(a, -0.05), A(a, 0.05)), (A(0, 0), A(0, 0.09)), (A(-1, -0.12), A(1, 0.12)), SLAB, "y")
    m.part = 1
    x0, x1 = C, 0.42
    pts = lambda z: [(A(1, x0), A(1, -0.04), z), (A(1, x1), A(1, -0.36), z), (A(1, x1), A(1, -0.42), z), (A(1, x0), A(1, -0.42), z)]
    for s in (-1, 1):
        m.poly(pts(A(s, -s * 0.12)), FRAME, (0, 0, s), 0.9)
    Z = (A(-1, 0.12), A(1, -0.12))
    for (i, j), want, mat, ao in (((0, 1), (0.6, 1, 0), FRAME, 1), ((1, 2), (1, 0, 0), FRAME, 1), ((2, 3), (0, -1, 0), SOOT, 0.4)):
        p = pts(Z[0]), pts(Z[1])
        m.poly([p[0][i], p[0][j], p[1][j], p[1][i]], mat, want, ao)
    m.part = 2
    n = 16 if near else 8
    upright(m, A(-0.5), A(0), [(0.29, C), (0.27, 0.05), (0.27, 0.42), (0.30, 0.43), (0.30, 0.48), (0.25, 0.48), (0.25, 0.2)], [FLASHING, STEEL, STEEL, STEEL, STEEL, SOOT], n, [0.7, 0.8, 1, 1, 1, 0.8, 0.2], True)
    upright(m, A(-0.5), A(0), [(0.30, 0.60), (0.40, 0.60), (0.0, 0.76)], [SOOT, STEEL], n, [0.3, 0.6, 1], True)
    disc(m, A(-0.5), A(0), 0.25, 0.40, SOOT, n, 0.1)
    if near:
        for t in (0.6, 2.7, 4.8):
            m.bar((0.28 * math.cos(t), 0.40, 0.28 * math.sin(t)), (0.32 * math.cos(t), 0.62, 0.32 * math.sin(t)), 0.010, STEEL, ((-0.5, 1, 0), (-0.5, 1, 0)))
    m.part = 3
    # A round spiral duct out of the top, over the edge and down through the roof.
    r = 0.24
    y = 0.30
    m.bar((-0.10, y, 0), (r * 0.9, y, 0), r, STEEL, ((0.3, 1, 0), (1, 1, 0)), n, 0.95)
    m.bar((0, C, 0), (0, y + r * 0.6, 0), r * 0.98, STEEL, ((0.3, 1, 0), (0.3, 1, 0)), n, 0.8)
    m.bar((r * 0.9 + 0.12, y + r * 0.35, 0), (r * 0.9 + 0.12, 0, 0), r * 0.98, STEEL, ((1, 1, 0), (1, 0, 0)), n, 0.85)
    if near:
        for a, x in ((0.3, 0.28), (1, -0.05)):
            m.bar((x, y, 0), (x + 0.03, y, 0), r + 0.018, STEEL, ((a, 1, 0), (a, 1, 0)), n)
    upright(m, A(1, r * 0.9 + 0.12), A(0), [(r + 0.10, 0.0), (r + 0.08, 0.05), (r, 0.07)], FLASHING, n, [0.6, 1, 1])
    return m


def kerb(near, make):
    """A small vent shaft: rendered or sheeted, louvred under a sheet lid."""
    m = make((0.45, 0.5), 0)
    m.high = 0.75
    m.ring([(C + 0.14, 0.006), (C + 0.02, 0.03), (C, 0.14)], FLASHING, [0.9, 0.7, 1])
    m.ring([(C, 0.14), (C, 1.0)], WALL, [0.8, 1], lambda v: A(0, v) if v < 0.5 else A(1, 0.0))
    # Openings up under the lid on all sides.
    e = C + 0.003
    for s in (-1, 1):
        quad(m, 0, A(s, s * e), (A(1, -0.22), A(1, -0.02)), (A(-1, 0.10), A(1, -0.10)), LOUVRE, s, 0.7)
        quad(m, 2, A(s, s * e), (A(-1, 0.10), A(1, -0.10)), (A(1, -0.22), A(1, -0.02)), LOUVRE, s, 0.7)
    o = 0.085
    m.ring([(C, 0.02), (o, 0.02), (o, 0.055), (o - 0.006, 0.06)], SHEET, [0.4, 0.5, 1, 1], lambda v: A(1, v))
    # A lid folded to a low hip.
    top = lambda x, z, y=0.06: (A(x, x * (o - 0.006)), A(1, y), A(z, z * (o - 0.006)))
    peak = (A(0), A(1, 0.13), A(0))
    for (x0, z0), (x1, z1) in zip(((-1, -1), (1, -1), (1, 1), (-1, 1)), ((1, -1), (1, 1), (-1, 1), (-1, -1))):
        m.poly([top(x0, z0), top(x1, z1), peak], SHEET, ((x0 + x1) * 0.2, 1, (z0 + z1) * 0.2))
        if near:
            m.bar(tuple(c[1] for c in top(x0, z0, 0.064)), (0, 0.134, 0), 0.009, SHEET, ((x0, 1, z0), (0, 1, 0)))
    return m


def vent(near, make):
    """A stub: part 1 a pipe with a hat, 2 a turbine that turns with the wind, 3 a plastic
    soil vent with a slotted cap, 4 a mushroom exhaust. The block is under the skirt."""
    m = make((0.14, 0.14), 0)
    m.high = 0.5
    n = 14 if near else 7
    R = 0.255
    # A square kerb hides the block whichever head it has.
    m.ring([(0.13, 0.005), (0.04, 0.025), (C, 0.07)], FLASHING, [0.9, 0.7, 1])
    m.ring([(C, 0.07), (C, 1.0), (0.0, 1.01)], [FLASHING, FLASHING], [0.8, 1, 1], lambda v: A(0, v) if v < 0.5 else A(1, (v - 1) * 1.2))
    quad(m, 1, A(1, 0.012), (A(-1), A(1)), (A(-1), A(1)), FLASHING, 1)
    m.part = 1
    upright(m, A(0), A(0), [(0.115, 0.012), (0.085, 0.04), (0.085, 0.30), (0.075, 0.30), (0.07, 0.1)], [FLASHING, STEEL, STEEL, SOOT], n, [0.7, 0.8, 1, 0.9, 0.2], True) if near else upright(m, A(0), A(0), [(0.09, 0.0), (0.085, 0.30)], STEEL, n, [0.7, 0.9], True)
    upright(m, A(0), A(0), [(0.03, 0.355), (0.165, 0.345), (0.168, 0.355), (0.0, 0.43)], STEEL, n, [0.3, 0.5, 1, 1], True)
    if near:
        for t in (0.4, 2.5, 4.6):
            m.bar((0.084 * math.cos(t), 0.25, 0.084 * math.sin(t)), (0.13 * math.cos(t), 0.352, 0.13 * math.sin(t)), 0.006, STEEL, ((0, 1, 0), (0, 1, 0)))
    m.part = 2
    upright(m, A(0), A(0), [(0.14, 0.012), (0.14, 0.10)], STEEL, n, [0.7, 0.9], True)
    vanes = 18 if near else 8
    ring = lambda r, y, t: ((0, r * math.cos(t)), A(1, y), (0, r * math.sin(t)))
    rows = [(0.13, 0.10), (0.195, 0.17), (0.21, 0.24), (0.185, 0.315), (0.10, 0.37)] if near else [(0.13, 0.10), (0.21, 0.23), (0.10, 0.37)]
    for k in range(vanes):
        for i, ((r0, y0), (r1, y1)) in enumerate(zip(rows, rows[1:])):
            twist = 0.35 / (len(rows) - 1)
            a, b = 2 * math.pi * k / vanes, 2 * math.pi * (k + 1) / vanes
            in_ = 0.76 if near else 1
            p = [ring(r0, y0, a + i * twist), ring(r0 * in_, y0, b + i * twist), ring(r1 * in_, y1, b + (i + 1) * twist), ring(r1, y1, a + (i + 1) * twist)]
            t = (a + b) / 2 + i * twist
            w = (math.cos(t), (r0 - r1) / (y1 - y0), math.sin(t))
            m.poly(p, STEEL, w, [1, 0.35, 0.35, 1] if near else 0.85)
    upright(m, A(0), A(0), [(0.105, 0.365), (0.10, 0.38), (0.0, 0.395)], STEEL, n, None, True)
    m.part = 3
    upright(m, A(0), A(0), [(0.062, 0.012), (0.062, 0.24), (0.082, 0.25), (0.082, 0.33), (0.06, 0.35), (0.0, 0.36)], PLASTIC, n, [0.7, 1, 0.7, 1, 1, 1], True)
    m.part = 4
    upright(m, A(0), A(0), [(0.13, 0.012), (0.13, 0.10), (0.12, 0.10)], [STEEL, SOOT], n, [0.6, 0.8, 0.2], True)
    upright(m, A(0), A(0), [(0.12, 0.115), (0.235, 0.115), (0.24, 0.135), (0.20, 0.20), (0.10, 0.24), (0.0, 0.25)], [SOOT, FRAME, FRAME, FRAME, FRAME], n, [0.2, 0.4, 0.9, 1, 1, 1], True)
    return m


def hatch(near, make):
    """The way up on to the roof: an insulated lid on an upstand. Part 1: rails round it."""
    m = make((0.55, 0.6), 0)
    m.high = 0.55
    m.ring([(C + 0.16, 0.006), (C + 0.03, 0.03), (C, 0.16)], FLASHING, [0.9, 0.7, 1])
    m.ring([(C, 0.16), (C, 1.0)], FLASHING, [0.8, 0.9], lambda v: A(0, v) if v < 0.5 else A(1, 0.0))
    m.ring([(C, -0.05), (0.06, -0.05), (0.06, 0.05), (0.045, 0.065)], FRAME, [0.4, 0.5, 1, 1], lambda v: A(1, v))
    quad(m, 1, A(1, 0.065), (A(-1, -0.045), A(1, 0.045)), (A(-1, -0.045), A(1, 0.045)), FRAME, 1)
    if near:
        # Hinges behind, a handle and a padlocked hasp in front.
        for a in (-0.6, 0.6):
            m.box((A(a, -0.05), A(a, 0.05)), (A(1, -0.02), A(1, 0.075)), (A(-1, -0.085), A(-1, -0.05)), IRON)
        m.box((A(0, -0.02), A(0, 0.02)), (A(1, -0.14), A(1, 0.03)), (A(1, 0.055), A(1, 0.075)), IRON)
        m.box((A(0, -0.028), A(0, 0.028)), (A(1, -0.18), A(1, -0.12)), (A(1, 0.066), A(1, 0.092)), STEEL)
    m.part = 1
    h = 0.018 if near else 0.024
    P = lambda sx, y, sz: ((sx, sx * 0.40), A(0, y), (sz, sz * 0.40))
    for sx in (-1, 1):
        for sz in (-1, 1):
            m.bar((sx * 0.40, 0, sz * 0.40), (sx * 0.40, 1.1, sz * 0.40), h, STEEL, ((sx, 0, sz), (sx, 0, sz)), 6 if near else 3)
        for y in (0.55, 1.1):
            m.bar((sx * 0.40, y, -0.40), (sx * 0.40, y, 0.40), h, STEEL, ((sx, 0, -1), (sx, 0, 1)), 6 if near else 3)
    for y in (0.55, 1.1):
        m.bar((-0.40, y, -0.40), (0.40, y, -0.40), h, STEEL, ((-1, 0, -1), (1, 0, -1)), 6 if near else 3)
    return m


def skylight(near, make):
    """A long roof light: an upstand and a vault of opal sheet between ribs."""
    m = make((2.2, 0.6), 0)
    m.high = 0.32
    m.ring([(C + 0.18, 0.006), (C + 0.03, 0.03), (C, 0.14)], FLASHING, [0.9, 0.7, 1])
    m.ring([(C, 0.14), (C, 1.0)], FLASHING, [0.8, 0.9], lambda v: A(0, v) if v < 0.5 else A(1, 0.0))
    m.ring([(C, -0.02), (0.05, -0.02), (0.05, 0.03), (0.0, 0.034)], FRAME, [0.4, 0.6, 1, 1], lambda v: A(1, v))
    N = 8 if near else 4
    arc = lambda t, d=0.0: (A(math.sin(t) * 0.985, 0), A(1, 0.03 + (0.30 + d) * math.cos(t) + d))
    T = [-math.pi / 2 + math.pi * k / N for k in range(N + 1)]
    for t0, t1 in zip(T, T[1:]):
        (z0, y0), (z1, y1) = arc(t0), arc(t1)
        nn = lambda t: (0, math.cos(t) * 0.62 + 0.02, math.sin(t) * 0.35)
        m.poly([(A(-1), y0, z0), (A(1), y0, z0), (A(1), y1, z1), (A(-1), y1, z1)], OPAL, nn((t0 + t1) / 2), None, [nn(t0), nn(t0), nn(t1), nn(t1)])
        for a in (-1, -0.6, -0.2, 0.2, 0.6, 1) if near else (-1, -0.33, 0.33, 1):
            w = 0.022 if near else 0.03
            (z2, y2), (z3, y3) = arc(t0, 0.014), arc(t1, 0.014)
            m.poly([(A(a, -w), y2, z2), (A(a, w), y2, z2), (A(a, w), y3, z3), (A(a, -w), y3, z3)], STEEL, nn((t0 + t1) / 2), None, [nn(t0), nn(t0), nn(t1), nn(t1)])
    for s in (-1, 1):
        pts = [(A(s, 0.002 * s), y, z) for z, y in (arc(t) for t in T)]
        m.poly(pts, OPAL, (s, 0, 0), 0.9)
    return m


def solar(near, make):
    """One module of a row that faces south, a metre wide: cells in an aluminium frame, tilted
    18 degrees on ballasted feet, with its wind plate. half.y is half the depth in plan."""
    m = make((0.5, 0.8), 0)
    m.high = 0.52
    # The block rises from 0.15 at the front (+z) to 0.15 over its own height behind.
    F, B = (lambda d: A(0, 0.15 + d)), (lambda d: A(1, 0.15 + d))
    g = 0.012
    # z shares: -1 at the back (high), 1 in front (low). Heights between them need no anchor
    # of their own, since a module only has edges at its two ends.
    x0, x1 = A(-1, g), A(1, -g)
    zb, zf = A(-1, -0.03), A(1, 0.03)
    lift = 0.035
    m.poly([(x0, B(lift), zb), (x1, B(lift), zb), (x1, F(lift), zf), (x0, F(lift), zf)], CELL, (0, 1, 0.32), 1)
    if near:
        # Frame round the glass, with depth.
        for X in ((A(-1, g), A(-1, g + 0.022)), (A(1, -g - 0.022), A(1, -g))):
            m.poly([(X[0], B(lift + 0.003), zb), (X[1], B(lift + 0.003), zb), (X[1], F(lift + 0.003), zf), (X[0], F(lift + 0.003), zf)], STEEL, (0, 1, 0.32))
        for s in (-1, 1):
            X = A(s, -s * g)
            m.poly([(X, B(lift + 0.003), zb), (X, F(lift + 0.003), zf), (X, F(-0.004), zf), (X, B(-0.004), zb)], STEEL, (s, 0, 0), 0.7)
        m.box((x0, x1), (F(-0.004), F(lift + 0.004)), (A(1, 0.024), A(1, 0.040)), STEEL, "")
        m.box((x0, x1), (B(-0.004), B(lift + 0.004)), (A(-1, -0.040), A(-1, -0.024)), STEEL, "")
        # Concrete kerbstones that hold the row down.
        m.box((A(-0.5, -0.10), A(-0.5, 0.10)), (A(0, 0.0), A(0, 0.11)), (A(1, 0.02), A(1, 0.36)), SLAB, "y")
        m.box((A(-0.5, -0.02), A(-0.5, 0.02)), (A(0, 0.10), A(0, 0.16)), (A(1, 0.0), A(1, 0.30)), STEEL, "y")
    # The wind plate behind, folded, just clear of the block's own back.
    m.poly([(A(-1), A(0, 0.02), A(-1, -0.10)), (A(1), A(0, 0.02), A(-1, -0.10)), (A(1), B(0.0), A(-1, -C)), (A(-1), B(0.0), A(-1, -C))], STEEL, (0, 0.2, -1), [0.6, 0.6, 1, 1])
    return m


def duct(near, make):
    """A run of rectangular duct on low feet, with a flange at every joint. The run is along x."""
    m = make((2.5, 0.27), 0)
    m.high = 0.5
    m.ring([(C, 0.0), (C, 1.0), (C - 0.01, 1.002)], STEEL, [0.55, 1, 1], lambda v: A(0, 0.06) if v < 0.5 else A(1, C if v == 1.0 else C + 0.008))
    quad(m, 1, A(1, C + 0.008), (A(-1, -C + 0.01), A(1, C - 0.01)), (A(-1, -C + 0.01), A(1, C - 0.01)), STEEL, 1)
    f = C + (0.030 if near else 0.034)
    for a in (-0.99, -0.6, -0.2, 0.2, 0.6, 0.99) if near else (-0.98, -0.33, 0.33, 0.98):
        w = 0.022 if near else 0.03
        m.box((A(a, -w), A(a, w)), (A(0, 0.05), A(1, f)), (A(-1, -f), A(1, f)), STEEL, "y")
        if near:
            m.box((A(a, 0.10), A(a, 0.16)), (A(0, 0.0), A(0, 0.08)), (A(-1, -0.12), A(1, 0.12)), SLAB, "y")
    return m


def lift(near, make):
    """A lift house: rendered walls, a door, louvres, a lamp and a slab roof with a sheet
    edge. Part 1: an iron ladder; 2: a television mast; 3: a phone mast's three panels;
    5: vents through the roof."""
    m = make((1.8, 2.0), 0)
    m.high = 2.7
    m.ring([(C + 0.02, 0.0), (C + 0.02, 0.24), (C, 0.25)], FLASHING, [0.5, 0.8, 0.8])
    m.ring([(C, 0.25), (C, 1.0)], WALL, [0.8, 0.85], lambda v: A(0, v) if v < 0.5 else A(1, -0.02))
    o = 0.17
    m.ring([(C, -0.02), (o, -0.02), (o, 0.10), (o + 0.012, 0.10), (o + 0.012, 0.135), (o - 0.05, 0.145)], [SLAB, SLAB, SHEET, SHEET, SHEET], [0.35, 0.5, 0.8, 0.9, 1, 1], lambda v: A(1, v))
    quad(m, 1, A(1, 0.142), (A(-1, -o + 0.05), A(1, o - 0.05)), (A(-1, -o + 0.05), A(1, o - 0.05)), FLASHING, 1)

    def door(x):
        z = A(1, C + 0.004)
        if near:
            m.box((A(0, x - 0.50), A(0, x + 0.50)), (A(0, 0.16), A(0, 2.18)), (A(1, C), A(1, C + 0.045)), IRON, "z")
            m.box((A(0, x - 0.44), A(0, x + 0.44)), (A(0, 0.20), A(0, 2.12)), (A(1, C + 0.04), A(1, C + 0.056)), SHEET, "z")
            m.box((A(0, x + 0.33), A(0, x + 0.37)), (A(0, 1.08), A(0, 1.26)), (A(1, C + 0.05), A(1, C + 0.075)), STEEL, "z")
            m.box((A(0, x + 0.24), A(0, x + 0.37)), (A(0, 1.17), A(0, 1.19)), (A(1, C + 0.075), A(1, C + 0.095)), STEEL)
            m.box((A(0, x - 0.55), A(0, x + 0.55)), (A(0, 0.0), A(0, 0.16)), (A(1, C), A(1, 0.42)), SLAB, "yz")
            quad(m, 2, A(1, C + 0.0575), (A(0, x - 0.07), A(0, x + 0.09)), (A(0, 1.54), A(0, 1.66)), YELLOW, 1)
        else:
            m.box((A(0, x - 0.47), A(0, x + 0.47)), (A(0, 0.16), A(0, 2.15)), (A(1, C), A(1, C + 0.05)), SHEET, "z")
        # A lamp over it.
        m.box((A(0, x - 0.09), A(0, x + 0.09)), (A(0, 2.26), A(0, 2.36)), (A(1, C), A(1, C + 0.11)), PLASTIC, "z")

    door(-0.55)
    # Louvres low and high on the other sides, with a sheet frame.
    for s in (-1, 1):
        X, Y, Z = A(s, s * (C + 0.004)), (A(1, -0.95), A(1, -0.35)), (A(0, -0.45), A(0, 0.45))
        quad(m, 0, X, Y, Z, LOUVRE, s, 0.9)
        if near:
            for q in ((Y[0], Y[1], A(0, -0.49), A(0, -0.45)), (Y[0], Y[1], A(0, 0.45), A(0, 0.49)), (A(1, -0.99), A(1, -0.95), A(0, -0.49), A(0, 0.49)), (A(1, -0.35), A(1, -0.31), A(0, -0.49), A(0, 0.49))):
                m.box((A(s, s * C), A(s, s * (C + 0.03))), q[:2], q[2:], SHEET)
    if near:
        # Conduits up the wall to a junction box.
        for k in range(3):
            m.bar((0.75 + 0.05 * k, 0.05, C + 0.014), (0.75 + 0.05 * k, 1.55, C + 0.014), 0.011, PLASTIC, ((0, 0, 1), (0, 0, 1)), 5)
        m.box((A(0, 0.70), A(0, 0.95)), (A(0, 1.50), A(0, 1.84)), (A(1, C), A(1, C + 0.10)), PLASTIC, "z")
    m.part = 1
    X = A(-1, -C - 0.20)
    h = 0.018 if near else 0.026
    for z in (-0.95, -0.55):
        m.bar((-C - 0.20, 0.25, z), (-C - 0.20, 1.05, z), h, IRON, ((-1, 0, 0), (-1, 1, 0)), 6 if near else 3)
        for y in (0.45, 1.6):
            m.bar((-C, y, z), (-C - 0.20, y, z), h, IRON, ((-1, 0, 0), (-1, 0, 0)), 4)
        m.bar((-C - 0.20, 1.05, z), (0.35, 1.05, z), h, IRON, ((-1, 1, 0), (-1, 1, 0)), 6 if near else 3)
        m.bar((0.35, 1.05, z), (0.35, 0.14, z), h, IRON, ((-1, 1, 0), (-1, 1, 0)), 6 if near else 3)
    rungs = 9 if near else 4
    for k in range(rungs):
        y = 0.35 + 2.0 * k / (rungs - 1)
        m.bar((-C - 0.20, y, -0.95), (-C - 0.20, y, -0.55), h * 0.7, IRON, ((-1, 0, 0), (-1, 0, 0)), 4 if near else 3)
    m.part = 2
    mast(m, near, 0.4, 0.3)
    m.part = 3
    phone(m, near, -0.1, -0.25)
    m.part = 5
    n = 10 if near else 6
    for x, z, r, H in ((0.55, -0.55, 0.16, 0.55), (0.55, 0.1, 0.09, 0.4)):
        upright(m, A(x), A(z), [(r + 0.06, 0.14), (r, 0.18), (r, H)], [FLASHING, STEEL], n, [0.7, 0.8, 1], True)
        upright(m, A(x), A(z), [(r * 0.5, H + 0.04), (r * 1.7, H + 0.03), (0.0, H + 0.14)], STEEL, n, [0.4, 0.5, 1], True)
    return m


def mast(m, near, x, z):
    """A shared aerial mast in guy wires, with three yagis and a dish."""
    n = 8 if near else 3
    top = 3.4
    m.bar((0, 0.1, 0), (0, top, 0), 0.028 if near else 0.034, STEEL, ((x, 1, z), (x, 1, z)), n)
    f = ((x, 1, z), (x, 1, z))
    for t in (0.5, 2.6, 4.7) if near else ():
        c, s = math.cos(t), math.sin(t)
        m.bar((0, 2.1, 0), (1.1 * c, 0.15, 1.1 * s), 0.004, IRON, f, 3)
    for y, turn, L, rods, w in ((3.25, 0.3, 0.75, 9, 0.15), (2.75, 1.5, 0.6, 7, 0.17), (2.25, 0.3, 0.55, 4, 0.55)):
        c, s = math.cos(turn), math.sin(turn)
        m.bar((-0.3 * c, y, -0.3 * s), (L * c, y, L * s), 0.011 if near else 0.016, STEEL, f, 4 if near else 3)
        k_ = rods if near else 3
        for k in range(k_):
            a = -0.26 + (L + 0.24) * k / (k_ - 1)
            m.bar((a * c + w * s, y + 0.012, a * s - w * c), (a * c - w * s, y + 0.012, a * s + w * c), 0.0045 if near else 0.009, STEEL, f, 4 if near else 3)
    if near:
        m.box((A(x, 0.02), A(x, 0.14)), (A(1, 1.2), A(1, 1.42)), (A(z, -0.09), A(z, 0.09)), PLASTIC)


def phone(m, near, x, z):
    """A pole with three sector panels, their radio boxes and cables."""
    n = 10 if near else 5
    H = 3.7
    m.bar((0, 0.1, 0), (0, H, 0), 0.055, STEEL, ((x, 1, z), (x, 1, z)), n)
    f = ((x, 1, z), (x, 1, z))
    for j in range(3):
        t = 0.6 + 2 * math.pi * j / 3
        c, s = math.cos(t), math.sin(t)
        P = lambda d, y, w: (A(x, d * c - w * s), A(1, y), A(z, d * s + w * c))

        def slab(d0, d1, y0, y1, w, mat, ao=1.0):
            for a, b, want in (((d1, -w), (d1, w), (c, 0, s)), ((d0, w), (d0, -w), (-c, 0, -s)), ((d0, -w), (d1, -w), (s, 0, -c)), ((d1, w), (d0, w), (-s, 0, c))):
                m.poly([P(a[0], y0, a[1]), P(b[0], y0, b[1]), P(b[0], y1, b[1]), P(a[0], y1, a[1])], mat, want, ao)
            for y, up in ((y0, -1), (y1, 1)):
                m.poly([P(d0, y, -w), P(d1, y, -w), P(d1, y, w), P(d0, y, w)], mat, (0, up, 0), ao)
        slab(0.24, 0.36, 1.75, 3.75, 0.145, PLASTIC)
        if near:
            for y in (2.0, 3.45):
                m.bar((0.05 * c, y, 0.05 * s), (0.25 * c, y, 0.25 * s), 0.022, IRON, f, 4)
            slab(0.10, 0.22, 1.05, 1.45, 0.13, PLASTIC, 0.9)
            for w in (-0.05, 0.05):
                m.bar(tuple(v[1] for v in P(0.30, 1.76, w)), tuple(v[1] for v in P(0.16, 1.44, w)), 0.009, RUBBER, f, 4)
    if near:
        for k in range(3):
            m.bar((-0.06 - 0.02 * k, 1.1, 0.03), (-0.06 - 0.02 * k, 0.15, 0.03), 0.012, RUBBER, f, 4)
        m.box((A(x, 0.25), A(x, 0.85)), (A(1, 0.15), A(1, 0.95)), (A(z, 0.35), A(z, 0.75)), PLASTIC, "y")


KINDS = (("UNIT", unit), ("HANDLER", handler), ("KERB", kerb), ("VENT", vent), ("HATCH", hatch), ("SKYLIGHT", skylight), ("SOLAR", solar), ("DUCT", duct), ("LIFT", lift))
