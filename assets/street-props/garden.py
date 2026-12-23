"""What stands in the gardens of Prague's family houses: the surveyed sheds, and a greenhouse,
a trampoline, a pool, stacked firewood and vegetable beds.

A shed is 3.1 x 2.4 m, 2.3 m to the top of its walls and 0.45 more to the ridge, along x; the
game stretches it to the surveyed one. The door faces +z.
"""
import math, random
import kit
from kit import *
from city import bolt, weeds
from estate import pipe

CONCRETE = 0x9C978B
SOIL = 0x4A3A2C


def shade(c, k):
    return sum(min(255, max(0, round(((c >> s) & 255) * k))) << s for s in (16, 8, 0))


def both(m, pts, colour, mat=CLOTH, param=0.8, normals=None):
    m.poly(pts, colour, mat, param, normals)
    m.poly(pts[::-1], colour, mat, param, [-np.asarray(n, float) for n in normals[::-1]] if normals else None)


def leaf(m, o, way, length, width, colour, lift=0.4, droop=0.5, steps=3):
    """A leaf from o towards the bearing `way`, folded along its rib: it rises, then hangs."""
    o, d = np.asarray(o, float), np.array((math.cos(way), 0, math.sin(way)))
    side = np.array((-d[2], 0, d[0]))
    steps = steps if kit.detail == 1 else 2
    rib = [o + d * length * t * (1 - 0.15 * t) + np.array((0, length * (lift * t - droop * t * t), 0)) for t in (k / steps for k in range(steps + 1))]
    wide = [width / 2 * math.sin(math.pi * (0.12 + 0.80 * k / steps)) ** 0.8 for k in range(steps + 1)]
    wide[-1] = 0.0
    up = np.array((0, 1.0, 0))
    for k in range(steps):
        for s in (1, -1):
            a, b = rib[k], rib[k + 1]
            c, e = b + side * s * wide[k + 1] + up * wide[k + 1] * 0.35, a + side * s * wide[k] + up * wide[k] * 0.35
            q = [a, b, c, e] if s < 0 else [a, e, c, b]
            n = [up * 0.8 + d * 0.25 + side * -s * 0.35] * 4
            both(m, q, shade(colour, 1.0 if s > 0 else 0.88), CLOTH, 0.7, n)


def strip(m, a, b, across, thick, colour, param, gap=0.0025, top=None):
    """A board from a to b, `across` wide, whose face stands `thick` proud: the face and its two
    rounded edges. `top` moves the far end's corners along the board, for a sloping cut."""
    a, b, w = (np.asarray(v, float) for v in (a, b, across))
    n = np.cross(b - a, w)
    n = -n / np.linalg.norm(n) * thick
    u = w / np.linalg.norm(w)
    along = (b - a) / np.linalg.norm(b - a)
    t0, t1 = top or (0, 0)
    e = min(0.004, thick * 0.4)
    A = [a + u * gap, a + u * gap + n * 0.7, a + u * (gap + e) + n, a + w - u * (gap + e) + n, a + w - u * gap + n * 0.7, a + w - u * gap]
    B = [p - a + b + along * (t0 + (t1 - t0) * max(0, min(1, np.dot(p - a, u) / np.linalg.norm(w)))) for p in A]
    cols = [shade(colour, 0.45), shade(colour, 0.85), colour, shade(colour, 0.85), shade(colour, 0.45)]
    for k in range(5) if kit.detail == 1 else (2,):
        q = [A[k], A[k + 1], B[k + 1], B[k]]
        if np.dot(np.cross(q[1] - q[0], q[2] - q[0]), n if k in (1, 2, 3) else (u if k == 4 else -u)) < 0:
            q = q[::-1]
        m.poly(q, cols[k], WOOD, param)


# --- Sheds.
W, D, H, RISE, EAVE = 3.1, 2.4, 2.3, 0.45, 0.15


def roof_at(z):
    return H + RISE * (1 - abs(z) / (D / 2))


SHEDS = (
    dict(wall=0x6B4A33, trim=0x4C3525, upright=True, roof="felt", felt=0x4B4A4A),
    dict(wall=0x5E7260, trim=0xCFC9B8, upright=False, roof="felt", felt=0x6E4B40),
    dict(wall=0x9A9184, trim=0x7C7264, upright=True, roof="waves", felt=0x8F8D86),
)


def shed(m, make=0, far=False):
    k = SHEDS[make]
    wall, trim = k["wall"], k["trim"]
    r = random.Random(50 + make)
    if far:
        m.box((-W / 2, -0.7, -D / 2), (W / 2, H, D / 2), wall, WOOD, 0.5 if k["upright"] else 0.8, skip="-y+y")
        for s in (-1, 1):
            g = [(s * W / 2, H, s * D / 2), (s * W / 2, H, -s * D / 2), (s * W / 2, H + RISE, 0)]
            m.poly(g, wall, WOOD, 0.5)
            low, edge = H - RISE * EAVE / (D / 2), D / 2 + EAVE
            q = [(-s * (W / 2 + EAVE), low, s * edge), (s * (W / 2 + EAVE), low, s * edge), (s * (W / 2 + EAVE), H + RISE + 0.02, 0), (-s * (W / 2 + EAVE), H + RISE + 0.02, 0)]
            both(m, q, k["felt"], SAND, 0.9)
        m.box((0.20, 0.05, D / 2), (1.06, 1.95, D / 2 + 0.02), trim, WOOD, 0.5, skip="-z")
        m.box((-1.05, 1.05, D / 2), (-0.35, 1.65, D / 2 + 0.02), 0x20282B, GLASS, 0.2, skip="-z")
        m.lathe([(0.28, 0.0), (0.29, 0.88), (0.0, 0.86)], 0x2C5078, 8, PLASTIC, 0.5) if make != 1 else None
        return
    # On a slope the corner blocks and the skirt below show.
    for x in (-W / 2 + 0.10, 0, W / 2 - 0.10):
        for z in (-D / 2 + 0.08, D / 2 - 0.08):
            m.box((x - 0.10, -0.85, z - 0.095), (x + 0.10, 0.02, z + 0.095), CONCRETE, STONE, 0.9, bevel=0.008)
    m.box((-W / 2 + 0.05, -0.80, -D / 2 + 0.05), (W / 2 - 0.05, 0.03, D / 2 - 0.05), 0x3B3630, STONE, 0.95, skip="-y+y")
    for s in (-1, 1):
        m.box((-W / 2, 0.02, s * (D / 2 - 0.10)), (W / 2, 0.10, s * (D / 2 - 0.002)), trim, WOOD, 0.8, bevel=0.005)
        m.box((s * (W / 2 - 0.10), 0.02, -D / 2), (s * (W / 2 - 0.002), 0.10, D / 2), trim, WOOD, 0.2, bevel=0.005)
    # Boards, each a little different, left out where the door and the window are.
    holes = [(0.20, 1.06, 0.0, 1.96), (-1.05, -0.35, 1.05, 1.66)]
    tone = lambda: shade(wall, r.uniform(0.86, 1.12))
    y0, thick = 0.06, 0.019
    for side in range(4):
        long = side % 2 == 0
        half = (W if long else D) / 2
        m.move(turn=rot("y", side * math.pi / 2))
        out = (D if long else W) / 2 - thick
        top = lambda q: H + 0.02 if long else roof_at(max(-D / 2, min(D / 2, q))) - 0.01
        n = round(2 * half / 0.118)
        w = 2 * half / n
        if k["upright"]:
            for j in range(n):
                a = -half + j * w
                spans, c = [], tone()
                cut = [h for h in holes if side == 0 and a < h[1] - 0.03 and a + w > h[0] + 0.03]
                low = y0 - r.uniform(0, 0.012)
                for h in cut:
                    if h[2] > low:
                        spans.append((low, h[2]))
                    low = h[3]
                spans.append((low, None))
                for lo, hi in spans:
                    end = hi if hi is not None else min(top(a), top(a + w)) if long else top(a)
                    strip(m, (a, lo, out), (a, end, out), (w, 0, 0), thick, c, 0.5, top=(0, 0) if hi is not None or long else (0, top(a + w) - top(a)))
        else:
            rows = round((roof_at(0) - y0) / 0.132)
            for j in range(rows):
                y = y0 + j * 0.132
                reach = half if long or y < H - 0.10 else max(0, (1 - (y + 0.132 - H) / RISE)) * half
                if long and y > H - 0.02 or reach < 0.08:
                    continue
                spans = [(-reach, reach)]
                for h in holes if side == 0 else []:
                    if y < h[3] - 0.03 and y + 0.132 > h[2] + 0.03:
                        spans = [p for a, b in spans for p in ((a, min(b, h[0])), (max(a, h[1]), b)) if p[1] - p[0] > 0.02]
                c = tone()
                for a, b in spans:  # weatherboards, each lapping over the one below
                    hi = min(y + 0.140, top(0))
                    q = [(a, y, out + 0.026), (b, y, out + 0.026), (b, hi, out + 0.008), (a, hi, out + 0.008)]
                    m.poly(q, c, WOOD, 0.8)
                    m.poly([(a, y, out), (b, y, out), (b, y, out + 0.026), (a, y, out + 0.026)], shade(c, 0.6), WOOD, 0.8)
            if not long:  # what the short boards leave open below the roof
                m.poly([(-half, H - 0.10, out + 0.006), (half, H - 0.10, out + 0.006), (half, H, out + 0.006), (0, H + RISE - 0.01, out + 0.006), (-half, H, out + 0.006)], shade(wall, 0.8), WOOD, 0.8)
        m.move()
    e = D / 2
    for x in (-W / 2, W / 2):  # corner boards
        for z in (-e, e):
            s, t = math.copysign(1, x), math.copysign(1, z)
            m.box((x - s * 0.075, 0.05, z - t * 0.01), (x + s * 0.018, H, z + t * 0.018), trim, WOOD, 0.5, bevel=0.003)
            m.box((x - s * 0.01, 0.05, z - t * 0.075), (x + s * 0.018, H, z + t * 0.018), trim, WOOD, 0.5, bevel=0.003)
    # The window: a cross in a deep frame, dusty glass, a jar and a tin behind it.
    x0, x1, a, b = holes[1]
    m.box((x0, a, e - 0.05), (x1, b, e - 0.045), 0x2A3233, GLASS, 0.75)
    for p, q in (((x0 - 0.05, a - 0.02), (x1 + 0.05, a + 0.035)), ((x0 - 0.05, b - 0.035), (x1 + 0.05, b + 0.05)), ((x0 - 0.05, a), (x0 + 0.03, b)), ((x1 - 0.03, a), (x1 + 0.05, b)), (((x0 + x1) / 2 - 0.014, a), ((x0 + x1) / 2 + 0.014, b)), ((x0, (a + b) / 2 - 0.012), (x1, (a + b) / 2 + 0.012))):
        deep = 0.03 if q[0] - p[0] > 0.1 or q[1] - p[1] < 0.7 and q[0] - p[0] > 0.05 else 0.016
        m.box((p[0], p[1], e - 0.06), (q[0], q[1], e + (deep if p[0] < x0 or q[0] > x1 else -0.02)), trim, WOOD, 0.8 if q[0] - p[0] > 0.2 else 0.5, bevel=0.003)
    m.box((x0 - 0.08, a - 0.045, e), (x1 + 0.08, a - 0.018, e + 0.10), trim, WOOD, 0.8, bevel=0.004)
    # The door: boards on two ledges and a brace, strap hinges, a hasp and its padlock.
    x0, x1, a, b = holes[0]
    door = shade(wall, 0.92) if make != 1 else 0x6C8070
    for j in range(7):
        w = (x1 - x0 - 0.02) / 7
        strip(m, (x0 + 0.01 + j * w, 0.055 + 0.004 * (j % 3), e - 0.030), (x0 + 0.01 + j * w, b - 0.012, e - 0.030), (w, 0, 0), 0.022, shade(door, r.uniform(0.9, 1.1)), 0.5)
    m.box((x0, 0.0, e - 0.09), (x1, b, e - 0.034), 0x15120F, WOOD, 0.5, skip="-z")
    for y in (0.30, 1.62):
        m.box((x0 + 0.03, y, e - 0.010), (x1 - 0.03, y + 0.11, e + 0.013), shade(door, 0.95), WOOD, 0.8, bevel=0.004)
        m.box((x0 - 0.02, y + 0.035, e + 0.013), (x0 + 0.46, y + 0.070, e + 0.018), 0x37322E, RUSTY, 0.6, bevel=0.001)
        for q in (0.06, 0.20, 0.36):
            bolt(m, (x0 + q, y + 0.052, e + 0.018), "z", 0.010, 0.005, 0x4A443E)
    d = np.array((x1 - x0 - 0.20, 1.62 - 0.41, 0))
    u = np.array((-d[1], d[0], 0)) / np.linalg.norm(d) * 0.05
    o = np.array((x0 + 0.10, 0.41, 0))
    for z, flip in ((e + 0.011, 1),):
        m.poly([(*(o - u)[:2], z), (*(o + d - u)[:2], z), (*(o + d + u)[:2], z), (*(o + u)[:2], z)][::flip], shade(door, 0.9), WOOD, 0.8)
    for q, t in ((-u, 1), (u, -1)):
        s = [(*(o + q)[:2], e - 0.010), (*(o + d + q)[:2], e - 0.010), (*(o + d + q)[:2], e + 0.011), (*(o + q)[:2], e + 0.011)]
        m.poly(s[::t], shade(door, 0.6), WOOD, 0.8)
    m.box((x0 - 0.075, 0.03, e - 0.02), (x0, b + 0.075, e + 0.026), trim, WOOD, 0.5, bevel=0.003)
    m.box((x1, 0.03, e - 0.02), (x1 + 0.075, b + 0.075, e + 0.026), trim, WOOD, 0.5, bevel=0.003)
    m.box((x0, b, e - 0.02), (x1, b + 0.075, e + 0.026), trim, WOOD, 0.8, bevel=0.003)
    m.box((x1 - 0.13, 1.045, e - 0.008), (x1 + 0.045, 1.085, e + 0.030), 0x57504A, RUSTY, 0.5, bevel=0.001)
    m.tube([(x1 - 0.015, 1.045, e + 0.036), (x1 - 0.015, 1.010, e + 0.036), (x1 + 0.015, 1.010, e + 0.036), (x1 + 0.015, 1.045, e + 0.036)], 0.0035, 0xA9ABA8, 8, METAL, 0.3)
    m.box((x1 - 0.024, 0.960, e + 0.026), (x1 + 0.024, 1.012, e + 0.046), 0x9A7B3C, METAL, 0.4, bevel=0.003)
    m.box((x0 + 0.02, -0.10, e + 0.02), (x1 - 0.02, 0.005, e + 0.34), 0xA39D90, STONE, 0.9, bevel=0.012)  # a paver for a step
    # The roof: rafter ends, barge boards, then felt in courses or corrugated sheets.
    slope = math.atan2(RISE, D / 2)
    L = (D / 2 + EAVE) / math.cos(slope)
    ex = W / 2 + EAVE
    for s in (1, -1):
        m.move((0, H + RISE, 0), rot("y", 0 if s > 0 else math.pi) @ rot("x", slope))
        # Now z runs down the slope and y stands out of it.
        m.box((-ex, -0.026, 0.0), (ex, -0.008, L), 0x8A745A, WOOD, 0.8)
        for x in np.linspace(-W / 2 + 0.05, W / 2 - 0.05, 6):
            m.box((x - 0.025, -0.095, L - 0.40), (x + 0.025, -0.027, L - 0.015), 0x7A6248, WOOD, 0.2, bevel=0.003)
        for x in (-ex, ex):
            t = math.copysign(1, x)
            m.box((x - t * 0.002, -0.125, -0.02), (x + t * 0.020, 0.012, L), trim, WOOD, 0.2, bevel=0.003)
        if k["roof"] == "felt":
            # Strips of mineral felt from the eave up, their lower edges lifting a little.
            N = 26 if kit.detail == 1 else 8
            for c in range(4):
                z0, z1 = max(0.0, L - (c + 1) * L / 4 - 0.05), L - c * L / 4 + (0.02 if c == 0 else 0)
                shadeof = shade(k["felt"], 0.92 + 0.05 * ((c * 7 + (s > 0)) % 4))
                wave = [0.0035 * math.sin(5.3 * i + 2 * c) + 0.0035 * math.sin(1.7 * i + c + s) for i in range(N + 1)]
                xs = np.linspace(-ex - 0.018, ex + 0.018, N + 1)
                m.grid([[(x, 0.004 + 0.002 * c + max(0, h) + 0.007, z1 + 0.004 * math.sin(3 * i + c)) for i, (x, h) in enumerate(zip(xs, wave))], [(x, 0.002 + 0.002 * c, z0) for x in xs]], shadeof, SAND, 0.95, sharp=1.2)
                m.grid([[(x, -0.008, z1 + 0.003 * math.sin(3 * i + c)) for i, x in enumerate(xs)], [(x, 0.004 + 0.002 * c + max(0, h) + 0.007, z1 + 0.004 * math.sin(3 * i + c)) for i, (x, h) in enumerate(zip(xs, wave))]], shade(shadeof, 0.55), SAND, 0.95)
            # Cushions of moss on the shady side.
            for _ in range(26 if s < 0 else 7):
                x, z, q = r.uniform(-ex, ex), L - L / 4 * r.randrange(0, 4) + r.uniform(-0.05, 0.0), r.uniform(0.012, 0.045)
                o0 = m.at
                m.at = (o0[0] @ rot("y", r.uniform(0, 6)), o0[0] @ np.array((x, 0.006, min(z, L - 0.02))) + o0[1])
                m.lathe([(q, -0.006), (q * 0.86, q * 0.26), (q * 0.5, q * 0.44), (0, q * 0.5)], r.choice([0x5B6534, 0x6D7440, 0x4C5830]), 8, SAND, 0.95, sharp=1.5)
                m.at = o0
        else:
            N = 116 if kit.detail == 1 else 58
            xs = np.linspace(-ex, ex, N + 1)
            wave = lambda x: 0.021 * math.cos(math.tau * x / 0.1778)
            for lo, hi, up in ((L * 0.46, L + 0.03, 0.022), (0.0, L * 0.56, 0.028)):
                for part, c in ((0, k["felt"]),):
                    m.grid([[(x, up + wave(x), hi) for x in xs], [(x, up + wave(x), lo) for x in xs]], lambda i, j: shade(c, 0.90 + 0.10 * math.cos(math.tau * xs[j] / 0.1778)), STONE, 0.95, sharp=1.5)
                    m.grid([[(x, up - 0.006 + wave(x), hi) for x in xs], [(x, up + wave(x), hi) for x in xs]], shade(c, 0.6), STONE, 0.95)
            for z in (0.14, L * 0.52, L - 0.10):
                for x in np.arange(-ex + 0.09, ex, 0.3556 * 2):
                    q = round(x / 0.1778) * 0.1778
                    o0 = m.at
                    m.at = (o0[0], o0[0] @ np.array((q, 0.046, z)) + o0[1])
                    m.lathe([(0.016, 0), (0.014, 0.004), (0.006, 0.006), (0.006, 0.012), (0, 0.013)], 0x6B4B38, 8, RUSTY, 0.6)
                    m.at = o0
            for _ in range(22 if s < 0 else 8):
                x, z, q = r.uniform(-ex, ex), r.uniform(0.1, L), r.uniform(0.02, 0.05)
                x = (round(x / 0.1778 - 0.5) + 0.5) * 0.1778
                o0 = m.at
                m.at = (o0[0], o0[0] @ np.array((x, 0.002, z)) + o0[1])
                m.lathe([(q, 0), (q * 0.8, q * 0.3), (0, q * 0.42)], r.choice([0x6A6B45, 0x7F7D52, 0x57603A]), 8, SAND, 0.95, sharp=1.5)
                m.at = o0
        m.move()
    ridge = 0.026 if k["roof"] == "felt" else 0.052
    m.grid([[(x, H + RISE + ridge - abs(z) * 0.40 * (1 if abs(z) > 0.02 else 0.4), z) for x in (-ex - 0.02, 0, ex + 0.02)] for z in (0.14, 0.05, 0.012, -0.012, -0.05, -0.14)], shade(k["felt"], 0.85) if k["roof"] == "felt" else 0x8B8E8C, SAND if k["roof"] == "felt" else METAL, 0.8, sharp=1.0, back=True)
    # The gutter along the front, and the butt that it fills.
    gy, gz = H - RISE * EAVE / (D / 2) - 0.035, D / 2 + EAVE + 0.055
    arc = [math.pi + math.pi * j / 10 for j in range(11)]
    zinc = 0x8B9294
    m.grid([[(x, gy + 0.055 * math.sin(a), gz + 0.055 * math.cos(a)) for a in arc] for x in (ex, -ex)], zinc, METAL, 0.45, sharp=1.2, back=True)
    m.tube([(-ex, gy, gz + 0.056), (ex, gy, gz + 0.056)], 0.006, zinc, 8, METAL, 0.45)
    for x in np.linspace(-1.5, 1.5, 5):
        m.tube([(x, gy + 0.004, gz + 0.062), (x, gy - 0.045, gz + 0.040), (x, gy - 0.060, gz), (x, gy - 0.045, gz - 0.042), (x, gy + 0.02, gz - 0.058)], 0.004, 0x6D7273, 5, METAL, 0.5)
    if make != 1:
        bx, bz = -W / 2 + 0.36, D / 2 + 0.36
        pipe(m, (bx, gy - 0.05, gz), (bx, gy - 0.16, gz), 0.032, zinc, 14, METAL, 0.45)
        m.tube(smooth([(bx, gy - 0.14, gz), (bx, gy - 0.30, gz + 0.02), (bx, 1.12, bz - 0.05), (bx, 0.96, bz)], 4), 0.032, zinc, 14, METAL, 0.45)
        blue = 0x2F5F92 if make == 0 else 0x35506B
        m.move((bx, 0, bz))
        m.lathe([(0.0, 0.10), (0.262, 0.10), (0.284, 0.12), (0.290, 0.26), (0.290, 0.36), (0.302, 0.375), (0.302, 0.392), (0.290, 0.407), (0.290, 0.62), (0.302, 0.635), (0.302, 0.652), (0.290, 0.667), (0.286, 0.90), (0.278, 0.955), (0.284, 0.965), (0.284, 0.985), (0.262, 0.985), (0.262, 0.86), (0.0, 0.86)], [blue] * 17 + [0x1C2422], 36, PLASTIC, 0.45, sharp=0.9)
        m.lathe([(0.262, 0.861), (0.0, 0.8612)], 0x1F2A26, 24, GLASS, 0.2)
        for a in (0.4, 2.5, 4.6):
            m.move((bx + 0.20 * math.cos(a), 0, bz + 0.20 * math.sin(a)), rot("y", a))
            m.box((-0.12, -0.05, -0.06), (0.12, 0.10, 0.06), 0x8C5A45, GRANITE, 0.9, bevel=0.006)
        m.move((bx, 0, bz))
        m.tube([(0.10, 0.20, 0.27), (0.12, 0.20, 0.32)], 0.012, 0x8C7440, 8, METAL, 0.4)
        m.tube([(0.12, 0.205, 0.32), (0.122, 0.165, 0.325)], 0.010, 0x8C7440, 8, METAL, 0.4)
        m.tube([(0.10, 0.232, 0.31), (0.14, 0.232, 0.31)], 0.005, 0x8A3530, 6, PLASTIC, 0.4)
        m.move()
    tools(m, make)
    weeds(m, 70 + make, [(x, s * (e + 0.03)) for s in (-1, 1) for x in (-1.4, -1.05, -0.6, -0.1, 0.12, 1.2, 1.5)] + [(s * (W / 2 + 0.03), z) for s in (-1, 1) for z in (-0.9, -0.3, 0.2, 0.8)])


def handled(m, x, z, lean, length, head, seed):
    """A long-handled tool leaning on the front wall, its head up or down."""
    top = np.array((x + lean, length * 0.985, D / 2 + 0.035))
    foot = np.array((x, 0.0, z))
    ash = random.Random(seed).choice([0xA98B5E, 0x9A7C54, 0xB59A70])
    d = top - foot
    m.tube([foot + d * t for t in (0.0 if head != "spade" else 0.24, 0.5, 1.0)], 0.0145, ash, 10, WOOD, 0.5)
    steel = 0x6E6A64
    if head == "spade":
        a, b = foot + d * 0.24, foot
        side = np.array((1, 0, 0))
        pts = [(a, 0.018), (foot + d * 0.215, 0.085), (foot + d * 0.12, 0.092), (foot + d * 0.05, 0.078), (b, 0.006)]
        bulge = np.array((0, 0, 0.018))
        m.grid([[p - side * w, p - side * w * 0.4 - bulge * (w > 0.02), p + side * w * 0.4 - bulge * (w > 0.02), p + side * w] for p, w in pts[::-1]], steel, METAL, 0.45, back=True)
        t = foot + d
        m.tube([t - side * 0.05, t + side * 0.05], 0.013, ash, 10, WOOD, 0.8)
    elif head == "rake":
        t = foot + d * 0.985
        m.tube([t - (0.20, 0, 0), t + (0.20, 0, 0)], 0.010, steel, 6, RUSTY, 0.6)
        for q in np.linspace(-0.19, 0.19, 12):
            m.tube([t + (q, 0, 0), t + (q, -0.012, 0.045), t + (q, -0.035, 0.072)], [0.0040, 0.0035, 0.0015], steel, 4, RUSTY, 0.6)
    elif head == "broom":
        t = foot + d * 0.94
        r = random.Random(seed)
        for _ in range(70 if kit.detail == 1 else 20):  # birch twigs bound with wire
            a, w = r.uniform(0, math.tau), r.uniform(0.0, 0.022)
            o = t + (w * math.cos(a), 0, w * math.sin(a))
            m.tube([o - d * 0.02, o + (0.05 * math.cos(a) * r.uniform(0.6, 1.6), 0.22, 0.02 * math.sin(a)), o + (0.10 * math.cos(a) * r.uniform(0.5, 1.7), r.uniform(0.40, 0.52), 0.025 * math.sin(a))], [0.0030, 0.0022, 0.0008], r.choice([0x4A3426, 0x5B4130, 0x3E2C22]), 3, WOOD, 0.5)
        for q in (0.0, 0.05, 0.10):
            m.tube([t + (0.027 * math.cos(a), 0.02 + q, 0.027 * math.sin(a)) for a in (math.tau * i / 10 for i in range(10))], 0.0022, 0x7B7A74, 4, METAL, 0.5, closed=True)


def flowerpot(m, x, z, h=0.13, r=0.075, turn=(0, 0), y=0.0, colour=0xA35F40):
    m.move((x, y, z), rot("x", turn[0]) @ rot("z", turn[1]))
    m.lathe([(0, 0.0), (r * 0.66, 0.0), (r * 0.93, h * 0.76), (r * 1.06, h * 0.76), (r * 1.09, h * 0.98), (r * 1.05, h), (r * 0.96, h), (r * 0.62, 0.012), (0, 0.012)], colour, 22, CERAMIC, 0.9, sharp=0.5)
    m.move()


def boot(m, x, z, turn, colour):
    m.move((x, 0.0, z), rot("y", turn))
    rings = [ring((0, 0.012, 0.045), (1, 0, 0), (0, 0, -1), 0.088, 0.275, 20, 2.6), ring((0, 0.055, 0.040), (1, 0, 0), (0, 0, -1), 0.092, 0.265, 20, 2.6), ring((0, 0.095, -0.005), (1, 0, 0), (0, 0, -1), 0.090, 0.175, 20, 2.4), ring((0, 0.17, -0.030), (1, 0, 0), (0, 0, -1), 0.090, 0.118, 20, 2.2), ring((0, 0.29, -0.028), (1, 0, 0), (0, 0, -1), 0.112, 0.128, 20, 2.1), ring((0.004, 0.335, -0.024), (1, 0, 0), (0, 0, -1), 0.116, 0.130, 20, 2.1), ring((0.004, 0.334, -0.024), (1, 0, 0), (0, 0, -1), 0.104, 0.118, 20, 2.1), ring((0.004, 0.20, -0.026), (1, 0, 0), (0, 0, -1), 0.086, 0.110, 20, 2.1)]
    m.loft(rings, lambda i, j: 0x2A2B28 if i == 0 else 0x1A1B19 if i == 6 else colour, RUBBER, 0.6, 1.0)
    m.move()


def tools(m, make):
    e = D / 2
    handled(m, 1.36, e + 0.30, 0.07, 1.10, "spade", 1 + make)
    handled(m, 1.52, e + 0.26, -0.04, 1.62, "rake" if make != 2 else "broom", 5 + make)
    if make == 0:
        boot(m, 1.13, e + 0.26, 0.2, 0x4B5A3C)
        boot(m, 1.24, e + 0.22, -0.35, 0x4B5A3C)
    if make == 1:
        # A coil of hose on a hook, pots by the wall.
        for i in range(7):
            q = 0.17 + 0.006 * (i % 3)
            m.tube([(-0.02 + q * math.sin(t) * 0.92, 1.32 + 0.02 * (i % 2) + q * math.cos(t) * 1.12, e + 0.035 + 0.013 * i) for t in (math.tau * j / 28 for j in range(28))], 0.0085, 0x4F6E3C, 8, RUBBER, 0.5, closed=True)
        m.tube([(-0.02, 1.52, e), (-0.02, 1.50, e + 0.14), (-0.02, 1.54, e + 0.15)], 0.007, 0x4C4742, 6, RUSTY, 0.6)
        for x, z, h, q, t in ((-1.30, 0.17, 0.20, 0.115, (0, 0)), (-1.06, 0.15, 0.15, 0.09, (0, 0)), (-1.12, 0.36, 0.13, 0.075, (0, 0)), (-0.86, 0.24, 0.13, 0.075, (1.75, 0.0))):
            flowerpot(m, x, e + z, h, q, t, 0.0 if t[0] == 0 else 0.075)
        flowerpot(m, -1.06, e + 0.15, 0.14, 0.084, (0.03, 0.05), 0.045)
        r = random.Random(9)  # a pelargonium that is still doing well
        for _ in range(46 if kit.detail == 1 else 14):
            a, q = r.uniform(0, math.tau), r.uniform(0, 0.10)
            leaf(m, (-1.30 + q * math.cos(a), 0.19 + r.uniform(0, 0.13), e + 0.17 + q * math.sin(a)), a, r.uniform(0.05, 0.08), 0.07, r.choice([0x4F6B38, 0x5E7A42, 0x44602F]), 0.3, 0.5, 2)
        for x, y, z in ((-1.33, 0.40, 0.15), (-1.24, 0.37, 0.22), (-1.36, 0.36, 0.25)):
            for _ in range(14):
                a, u = r.uniform(0, math.tau), r.uniform(-0.6, 1)
                o = np.array((x + 0.026 * math.cos(a), y + 0.022 * u, e + z + 0.026 * math.sin(a)))
                leaf(m, o, a, 0.020, 0.020, 0xA83A36, 0.4, 0.3, 2)
            m.tube([(x + 0.02, 0.22, e + 0.18), (x, y, e + z)], 0.002, 0x5E7A42, 4, CLOTH, 0.7)
    # A ladder on two hooks along the back.
    for y in (1.12, 1.46):
        m.box((-1.30, y, -e - 0.075), (1.22, y + 0.055, -e - 0.045), 0x9A8A72, WOOD, 0.8, bevel=0.004)
    for x in np.arange(-1.12, 1.2, 0.28):
        m.tube([(x, 1.15, -e - 0.060), (x, 1.48, -e - 0.060)], 0.014, 0x8E7D64, 8, WOOD, 0.5)
    for x in (-0.95, 0.85):
        m.tube([(x, 1.40, -e), (x, 1.40, -e - 0.11), (x, 1.47, -e - 0.12)], 0.008, 0x4C4742, 6, RUSTY, 0.6)
    if make == 2:
        r = random.Random(2)  # planks and a sheet of tin kept for later
        for i in range(5):
            m.move((-0.2 + 0.04 * i, 0.0, -e - 0.12 - 0.034 * i), rot("x", 0.10 + 0.01 * i))
            m.box((-0.9 - 0.1 * (i % 3), 0.0, -0.014), (0.9 + 0.12 * (i % 2), 0.16, 0.014), r.choice([0x8E8577, 0x7C705F, 0xA0927C]), WOOD, 0.8, bevel=0.003)
        m.move()


# --- The greenhouse: 5 bays of aluminium and glass, tomatoes on both sides of the path.
GL, GW, GE, GR = 3.10, 1.94, 1.32, 1.98


def green_y(z):
    return GR - (GR - GE) * abs(z) / (GW / 2)


def tomato(m, x, z, seed, tall):
    r = random.Random(seed)
    lean = lambda y: 0.03 * math.sin(3 * y + seed)
    m.tube([(x, 0.02, z), (x, tall + 0.05, z * 0.72)], 0.0018, 0xC9C2AE, 4, CLOTH, 0.8, caps=False)
    m.tube([(x + lean(y), y, z * (1 - 0.28 * y / tall)) for y in np.linspace(0.10, tall, 7)], [0.008, 0.008, 0.0075, 0.007, 0.006, 0.005, 0.003], 0x6B7E45, 6, CLOTH, 0.8)
    n = 15 if kit.detail == 1 else 9
    for i in range(n):
        y = 0.30 + (tall - 0.30) * i / n
        a = i * 2.4 + seed
        o = np.array((x + lean(y), y, z * (1 - 0.28 * y / tall)))
        long = 0.30 * (1 - 0.45 * i / n) * r.uniform(0.85, 1.15)
        d = np.array((math.cos(a), 0, math.sin(a) * 0.8))
        c = r.choice([0x4C6B35, 0x5A7A3E, 0x3F5C2E, 0x66793F]) if i > 2 else r.choice([0x8C8747, 0x7A7A40])
        at = lambda t: o + d * long * t + np.array((0, long * (0.22 * t - 0.62 * t * t), 0))
        m.tube([at(0), at(0.5), at(0.95)], [0.0028, 0.002, 0.001], c, 3, CLOTH, 0.8, caps=False)
        for t, turn in ((0.38, 1.0), (0.42, -1.0), (0.68, 0.9), (0.72, -0.9), (0.95, 0.0)):
            leaf(m, at(t), a + turn, long * r.uniform(0.34, 0.46), long * 0.24, shade(c, r.uniform(0.9, 1.1)), 0.05, 0.55, 2)
    for i in range(3):  # trusses, ripe at the bottom
        y = 0.42 + 0.36 * i
        a = seed * 1.7 + 2.2 * i
        for q in range(5 if kit.detail == 1 else 3):
            s = 0.026 * (1 - 0.06 * q)
            m.move((x + lean(y) + 0.06 * math.cos(a) + 0.022 * (q % 2 - 0.5), y - 0.036 * q, z * 0.86 + 0.06 * math.sin(a) + 0.02 * (q % 3 - 1)))
            m.lathe([(0, -s * 0.86)] + [(s * math.sin(t), -s * 0.86 * math.cos(t)) for t in (math.pi * j / 5 for j in range(1, 5))] + [(0, s * 0.74)], ((0xA83226, 0xB04A2A, 0xB8772F), (0xB5822F, 0x93923F, 0x7C8A42), (0x74863F,) * 3)[i][min(2, q // 2)], 8, CERAMIC, 0.3, sharp=1.4)
        m.move()


def greenhouse(m, far=False):
    alu = 0xA9AFAE
    L2, W2 = GL / 2, GW / 2
    xs = np.linspace(-L2, L2, 6)
    if far:
        for x in (-L2, 0, L2):
            for s in (-1, 1):
                m.box((x - 0.02, -0.3, s * W2 - 0.02), (x + 0.02, GE, s * W2 + 0.02), alu, METAL, 0.5, skip="-y")
                m.tube([(x, GE, s * W2), (x, GR, 0)], 0.024, alu, 3, METAL, 0.5, caps=False)
        for y, z in ((0.05, W2), (0.05, -W2), (GE, W2), (GE, -W2), (GR, 0)):
            m.box((-L2, y - 0.03, z - 0.02), (L2, y + 0.03, z + 0.02), alu, METAL, 0.5)
        for s in (-1, 1):
            m.box((-L2 + 0.05, -0.2, s * 0.32), (L2 - 0.05, 0.16, s * (W2 - 0.03)), SOIL, SAND, 0.95, skip="-y")
            m.box((-L2 + 0.15, 0.16, s * 0.42), (L2 - 0.5, 1.35, s * (W2 - 0.14)), 0x4E6B38, CLOTH, 0.8, skip="-y")
        return
    # A row of concrete kerbs carries the frame.
    for s in (-1, 1):
        m.box((-L2 - 0.05, -0.60, s * (W2 + 0.03)), (L2 + 0.05, 0.05, s * (W2 - 0.03)), CONCRETE, STONE, 0.9, bevel=0.008)
        m.box((s * (L2 + 0.03), -0.60, -W2), (s * (L2 - 0.03), 0.05, W2), CONCRETE, STONE, 0.9, bevel=0.008)
    bar = lambda a, b, w=0.024, d=0.030: extrusion(m, a, b, w, d, alu)
    for s in (-1, 1):
        for y in (0.07, GE):
            m.box((-L2, y - 0.020, s * W2 - 0.018), (L2, y + 0.022, s * W2 + 0.018), alu, METAL, 0.42, bevel=0.003)
        m.box((-L2, 0.70, s * W2 - 0.008), (L2, 0.716, s * W2 + 0.010), alu, METAL, 0.42)
        for x in xs:
            bar((x, 0.05, s * W2), (x, GE, s * W2))
            bar((x, GE, s * W2), (x, GR, 0))
            for y in (0.10, 1.26):
                bolt(m, (x, y, s * (W2 + 0.018)), "z" if s > 0 else "-z", 0.007, 0.006)
        # Gutter, and the braces at the ends.
        m.grid([[(x, GE + 0.012 + 0.030 * math.sin(a), s * (W2 + 0.045) + 0.030 * math.cos(a)) for a in (math.pi + math.pi * j / 6 for j in range(7))] for x in (L2 + 0.02, -L2 - 0.02)], alu, METAL, 0.45, sharp=1.2, back=True)
        bar((-L2, 0.10, s * (W2 - 0.02)), (xs[1], GE - 0.04, s * (W2 - 0.02)), 0.016, 0.004)
        bar((L2, 0.10, s * (W2 - 0.02)), (xs[4], GE - 0.04, s * (W2 - 0.02)), 0.016, 0.004)
    m.box((-L2 - 0.01, GR - 0.022, -0.024), (L2 + 0.01, GR + 0.024, 0.024), alu, METAL, 0.42, bevel=0.005)
    for t in (-1, 1):
        x = t * L2
        m.box((x - 0.018, 0.05, -W2), (x + 0.018, 0.09, W2), alu, METAL, 0.42, bevel=0.003)
        m.box((x - 0.016, GE + 0.10, -0.84), (x + 0.016, GE + 0.135, 0.84), alu, METAL, 0.42, bevel=0.003)
        for z in (-0.36, 0.36):
            bar((x, 0.05, z), (x, green_y(z), z))
    # The sliding door in the +x end stands half open on its rail.
    x = L2 + 0.030
    m.box((x - 0.012, 1.60, -0.44), (x + 0.020, 1.635, 1.16), alu, METAL, 0.42, bevel=0.003)
    bar((L2, 1.60, 1.14), (L2, green_y(0.90) - 0.02, 0.93), 0.016, 0.006)
    for z in (0.02, 0.72):
        m.box((x - 0.008, 0.09, z - 0.018), (x + 0.018, 1.60, z + 0.018), alu, METAL, 0.42, bevel=0.003)
    for y in (0.10, 0.82, 1.56):
        m.box((x - 0.008, y, 0.02), (x + 0.018, y + 0.035, 0.72), alu, METAL, 0.42, bevel=0.003)
    m.tube([(x + 0.018, 0.96, 0.075), (x + 0.050, 0.98, 0.075), (x + 0.050, 1.10, 0.075), (x + 0.018, 1.12, 0.075)], 0.006, 0x2A2C2C, 8, PLASTIC, 0.5)
    # A roof light propped open.
    a, b = xs[1] + 0.015, xs[2] - 0.015
    o = np.array((0, GR + 0.028, 0.03))
    tilt = math.atan2(GR - GE, W2) - 0.42
    p = lambda x, d: (x, o[1] - d * math.sin(tilt), o[2] + d * math.cos(tilt))
    for u, v in ((p(a, 0), p(b, 0)), (p(a, 0.56), p(b, 0.56)), (p(a, 0), p(a, 0.56)), (p(b, 0), p(b, 0.56))):
        extrusion(m, u, v, 0.022, 0.014, alu)
    m.tube([p((a + b) / 2, 0.55), ((a + b) / 2, green_y(0.62) + 0.01, 0.62)], 0.004, 0x54585A, 6, METAL, 0.4)
    # Inside: pavers down the middle, dug beds with a board along each.
    for i in range(6):
        x0 = -L2 + 0.05 + i * 0.505
        m.box((x0, -0.1, -0.20 + 0.01 * (i % 2)), (x0 + 0.49, 0.035 + 0.004 * (i % 3), 0.20 + 0.01 * (i % 2)), shade(0xA09A8E, 0.94 + 0.04 * (i % 3)), STONE, 0.9, bevel=0.006)
    r = random.Random(6)
    n = 40 if kit.detail == 1 else 14
    for s in (-1, 1):
        m.box((-L2 + 0.04, -0.1, s * 0.27), (L2 - 0.04, 0.17, s * 0.295), 0x7B6248, WOOD, 0.8, bevel=0.003)
        bump = [[r.uniform(-0.014, 0.018) for _ in range(9)] for _ in range(n + 1)]
        rows = [[(x, 0.13 + bump[i][j] + 0.02 * math.sin(math.pi * j / 8), s * (0.295 + (W2 - 0.04 - 0.295) * j / 8)) for j in range(9)] for i, x in enumerate(np.linspace(-L2 + 0.04, L2 - 0.04, n + 1))]
        m.grid(rows if s < 0 else rows[::-1], SOIL, SAND, 0.95, sharp=1.2)
    for i, x in enumerate((-1.28, -0.86, -0.44, -0.02, 0.40)):
        tomato(m, x, -0.62, 3 + i, 1.52 - 0.05 * (i % 3))
    for i, x in enumerate((-1.20, -0.76, -0.30)):
        tomato(m, x, 0.62, 13 + i, 1.46 - 0.06 * (i % 2))
    # Cucumbers' place is taken by a bench with pots and seedlings, a can below it.
    for x in (0.28, 1.36):
        for z in (0.34, 0.88):
            m.box((x - 0.02, 0.10, z - 0.02), (x + 0.02, 0.74, z + 0.02), 0x8E7A5E, WOOD, 0.5, bevel=0.003)
    for i in range(5):
        m.box((0.22, 0.74, 0.32 + i * 0.118), (1.42, 0.762, 0.32 + i * 0.118 + 0.104), r.choice([0x9A8464, 0x8A7558, 0xA8926F]), WOOD, 0.8, bevel=0.003)
    for i in range(9):
        x, z = 0.32 + 0.125 * i, 0.44 + 0.17 * (i % 3)
        flowerpot(m, x, z, 0.095, 0.052, y=0.762, colour=0xA35F40 if i % 4 else 0x2F3230)
        m.move((x, 0.846, z))
        m.lathe([(0.049, 0), (0, 0.004)], 0x3A2C22, 14, SAND, 0.95)
        m.move()
        for q in range(6 if kit.detail == 1 else 3):
            leaf(m, (x, 0.85 + 0.012 * q, z), i + q * 2.1, 0.055 + 0.006 * (i % 4), 0.032, r.choice([0x6C8E45, 0x5C7E3C]), 0.8, 0.5, 2)
    watering_can(m, 0.72, 0.52)


def extrusion(m, a, b, w, d, colour):
    """A glazing bar: a narrow box from a to b, w wide along x or z and d deep."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    t = (b - a) / np.linalg.norm(b - a)
    x = np.array((1.0, 0, 0)) if abs(t[0]) < 0.9 else np.array((0, 0, 1.0))
    x = x - t * np.dot(x, t)
    x /= np.linalg.norm(x)
    y = np.cross(t, x)
    q = lambda p: [p + x * (u * w / 2) + y * (v * d / 2) for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    m.loft([q(a), q(b)], colour, METAL, 0.42, sharp=0.2)


def watering_can(m, x, z):
    c = 0x7F8A86
    m.move((x, 0.15, z), rot("y", 0.6))
    m.loft([ring((0, y, 0), (1, 0, 0), (0, 0, -1), w, w * 0.72, 24, 2) for y, w in ((0, 0.205), (0.004, 0.215), (0.23, 0.205), (0.25, 0.190), (0.252, 0.150))], c, METAL, 0.45, 0.6)
    m.tube(smooth([(0.10, 0.05, 0), (0.20, 0.13, 0), (0.33, 0.29, 0)], 4), [0.020] * 5 + [0.014] * 4, c, 12, METAL, 0.45)
    m.move((x, 0.15, z), rot("y", 0.6))
    m.tube([(0.325, 0.285, 0), (0.365, 0.335, 0)], [0.014, 0.042], 0x9A7B3C, 18, METAL, 0.4)
    m.tube(smooth([(0.03, 0.25, 0), (0.0, 0.34, 0), (-0.10, 0.33, 0), (-0.15, 0.22, 0), (-0.105, 0.09, 0)], 5), 0.008, c, 8, METAL, 0.45)
    m.move()


def pane(m, pts, dirt=0.5, tint=0x9FB5AC):
    m.poly(pts, tint, PANE, dirt)


def greenhouse_glass(m, far=False):
    L2, W2 = GL / 2, GW / 2
    xs = np.linspace(-L2, L2, 2 if far else 6)
    for s in (-1, 1):
        for i, (a, b) in enumerate(zip(xs, xs[1:])):
            a, b = a + 0.006, b - 0.006
            q = [(a, 0.09, s * W2), (b, 0.09, s * W2), (b, GE - 0.02, s * W2), (a, GE - 0.02, s * W2)]
            pane(m, q[::s], 0.18 if (i + s) % 3 else 0.32)
            if s > 0 and i == 1 and not far:
                continue  # below the open light only the lower half is glazed
            q = [(a, GE + 0.02, s * (W2 - 0.01)), (b, GE + 0.02, s * (W2 - 0.01)), (b, GR - 0.01, s * 0.02), (a, GR - 0.01, s * 0.02)]
            pane(m, q[::s], 0.36 if (i * 2 + s) % 3 else 0.26)
    if not far:
        a, b = xs[1] + 0.006, xs[2] - 0.006
        pane(m, [(a, GE + 0.02, W2 - 0.01), (b, GE + 0.02, W2 - 0.01), (b, green_y(0.62), 0.62), (a, green_y(0.62), 0.62)], 0.5)
        tilt = math.atan2(GR - GE, W2) - 0.42
        p = lambda x, d: (x, GR + 0.028 - d * math.sin(tilt), 0.03 + d * math.cos(tilt))
        pane(m, [p(a, 0.56), p(b, 0.56), p(b, 0), p(a, 0)], 0.5)
    for t in (-1, 1):
        x = t * L2
        for z0, z1 in ((-W2, -0.36), (0.36, W2)) + (((-0.36, 0.36),) if t < 0 else ()):
            q = [(x, 0.09, z1), (x, 0.09, z0), (x, green_y(z0) - 0.02, z0)] + ([(x, GR - 0.02, 0)] if z0 < 0 < z1 else []) + [(x, green_y(z1) - 0.02, z1)]
            pane(m, q[::t], 0.4)
    x = L2 + 0.034
    if not far:
        pane(m, [(x, 0.12, 0.72), (x, 0.12, 0.02), (x, 1.58, 0.02), (x, 1.58, 0.72)], 0.3)


# --- The trampoline.
def trampoline(m, far=False):
    R, H0 = 1.53, 0.80
    zinc, pad = 0x9EA4A4, 0x3F6E54
    N = 48 if not far and kit.detail == 1 else 24 if not far else 18
    at = lambda r, y, k, n=None: (r * math.sin(math.tau * k / (n or N)), y, r * math.cos(math.tau * k / (n or N)))
    if far:
        m.lathe([(R + 0.03, H0 - 0.05), (R + 0.03, H0), (R - 0.27, H0 + 0.01)], [zinc, pad], N, PLASTIC, 0.6)
        m.lathe([(R - 0.27, H0 - 0.01), (0, H0 - 0.03)], 0x1B1C1D, N, CLOTH, 0.8)
        m.poly([at(R - 0.02, H0 - 0.06, k) for k in range(N)][::-1], 0x1B1C1D, CLOTH, 0.8)
        for k in range(6):
            x, _, z = at(R + 0.06, 0, k, 6)
            m.box((x - 0.022, 0, z - 0.022), (x + 0.022, 2.5, z + 0.022), 0x33393B, PLASTIC, 0.7, skip="-y")
        return
    m.tube([at(R, H0 - 0.03, k) for k in range(N)], 0.021, zinc, 12, METAL, 0.4, closed=True)
    # Legs: three W-shaped tubes, two uprights and a foot along the ground each.
    for k in range(3):
        a0, a1 = 2 * k + 0.0, 2 * k + 1.0
        p, q = np.array(at(R + 0.002, 0, a0, 6)), np.array(at(R + 0.002, 0, a1, 6))
        up = np.array((0, 1, 0))
        path = [p + up * (H0 - 0.05), p + up * 0.10, p * 0.985 + (q - p) * 0.03 + up * 0.028, p * 0.95 + (q - p) * 0.10 + up * 0.020, q * 0.95 + (p - q) * 0.10 + up * 0.020, q * 0.985 + (p - q) * 0.03 + up * 0.028, q + up * 0.10, q + up * (H0 - 0.05)]
        m.tube(path, 0.019, zinc, 12, METAL, 0.4)
    # The mat hangs a little; webbing round its hem, a spring from every ring.
    M = R - 0.24
    sag = lambda r: H0 - 0.035 - 0.05 * (1 - (r / M) ** 2)
    prof = [(M * t, sag(M * t)) for t in (1.0, 0.8, 0.6, 0.4, 0.2, 0.0)]
    m.lathe(prof, 0x1E1F21, N, CLOTH, 0.85, sharp=1.5)
    m.lathe([(r, y - 0.004) for r, y in prof[::-1]], 0x1E1F21, N, CLOTH, 0.85, sharp=1.5)
    m.lathe([(M + 0.012, sag(M) + 0.002), (M - 0.035, sag(M) + 0.005)], 0x4A4D50, N, CLOTH, 0.8)
    if kit.detail == 1:
        for k in range(66):
            a, b = np.array(at(M + 0.005, H0 - 0.034, k, 66)), np.array(at(R - 0.018, H0 - 0.030, k, 66))
            m.tube([a, a + (b - a) * 0.22], 0.0022, 0xB2B6B6, 4, METAL, 0.3)
            m.tube([a + (b - a) * 0.2, a + (b - a) * 0.8], 0.0085, 0xA6AAAA, 7, METAL, 0.35)
            m.tube([a + (b - a) * 0.78, b], 0.0022, 0xB2B6B6, 4, METAL, 0.3)
    # The pad over the springs: welted foam in six panels, faded by the sun, one seam torn.
    r = random.Random(3)
    for k in range(6):
        c = shade(pad, r.uniform(0.92, 1.10))
        lo, hi = N // 6 * k, N // 6 * (k + 1)
        rows = []
        for q, y in ((R - 0.27, 0.004), (R - 0.262, 0.024), (R - 0.18, 0.034), (R - 0.05, 0.030), (R + 0.030, 0.022), (R + 0.042, 0.0), (R + 0.044, -0.05)):
            rows.append([(np.array(at(q + 0.004 * math.sin(2.4 * j), H0 + y + 0.004 * math.sin(1.7 * j + q * 9) * (0.02 < y), j)) + (0, -0.006 * (j in (lo, hi)), 0)) for j in range(lo, hi + 1)])
        m.grid(rows[::-1], c, PLASTIC, 0.55, sharp=1.1)
        m.grid([rows[0], rows[-2]], shade(c, 0.4), PLASTIC, 0.7)
        x = at(1, 0, lo)
        m.tube([(x[0] * q, H0 + y, x[2] * q) for q, y in ((R - 0.268, 0.012), (R - 0.18, 0.031), (R - 0.03, 0.027), (R + 0.045, -0.01))], 0.0045, shade(pad, 0.6), 5, PLASTIC, 0.6)
    # Poles in foam sleeves, tied to the legs; caps, a cord from cap to cap.
    P = R + 0.065
    for k in range(6):
        x, _, z = at(P, 0, k + 0.5 * 0, 6)
        pipe(m, (x, 0.10, z), (x, 0.98, z), 0.016, zinc, 12, METAL, 0.4)
        m.move((x, 0, z))
        m.lathe([(0.0, 0.93), (0.030, 0.93), (0.031, 1.6), (0.030, 2.47), (0.020, 2.475)], 0x2E3436, 16, RUBBER, 0.8, sharp=0.6)
        m.lathe([(0.026, 2.46), (0.027, 2.50), (0.018, 2.525), (0, 2.53)], 0x1C1E1F, 14, PLASTIC, 0.5)
        m.move()
        for y in (0.30, 0.62):
            m.tube([(x * (P + 0.022 * c1) / P + z / P * 0.022 * s1, y, z * (P + 0.022 * c1) / P - x / P * 0.022 * s1) for c1, s1 in ((math.cos(t), math.sin(t)) for t in (math.tau * j / 10 for j in range(10)))], 0.004, 0x6D7273, 5, METAL, 0.4, closed=True)
        for y in (0.98, 1.72, 2.44):  # ties
            m.tube([(x, y, z), (x * (R - 0.05) / P, y - 0.01, z * (R - 0.05) / P)], 0.004, 0x202223, 5, CLOTH, 0.8)
    # The net, drawn in between the poles; the shader opens its weave. A flap at the way in.
    top, low = 2.44, H0 + 0.02
    K = 72 if kit.detail == 1 else 36
    rows = []
    for i in range(7):
        v = i / 6
        y = low + (top - low) * v
        row = []
        for j in range(K + 1):
            f = j / K * 6 % 1
            slack = 4 * f * (1 - f)
            q = R - 0.05 - 0.085 * slack * (0.45 + 0.55 * math.sin(math.pi * (0.15 + 0.7 * v))) - 0.10 * (1 - v) ** 3
            row.append((q * math.sin(math.tau * j / K), y - 0.07 * slack * v ** 3, q * math.cos(math.tau * j / K)))
        rows.append(row)
    m.grid(rows, 0x1C1E20, NET, -0.9, sharp=1.5, back=True)
    m.tube([rows[-1][j] for j in range(K)], 0.005, 0x25282A, 5, CLOTH, 0.8, closed=True)
    # The ladder and what was left beside it, a ball on the mat.
    m.move(turn=rot("y", 0.47))
    for x in (-0.17, 0.17):
        m.tube([(x, 0.0, R + 0.44), (x, H0 - 0.01, R + 0.05), (x, H0 + 0.015, R + 0.0), (x, H0 - 0.03, R - 0.03)], 0.013, zinc, 10, METAL, 0.4)
    for y in (0.18, 0.40, 0.61):
        z = R + 0.44 - 0.39 * y / (H0 - 0.01)
        m.box((-0.175, y - 0.010, z - 0.032), (0.175, y + 0.010, z + 0.032), zinc, METAL, 0.42, bevel=0.006)
    m.move()
    for x, z, a, c in ((1.16, 1.72, 0.5, 0xB9B4A8), (1.02, 1.84, 0.1, 0xB9B4A8), (0.40, 2.02, 2.1, 0x9C5A64), (0.27, 1.95, 1.4, 0x9C5A64)):
        shoe(m, x, z, a, c)
    m.move((-0.55, sag(0.7) + 0.108, -0.42), rot("x", 0.7))
    ball(m, 0.108, 0xCFC8B8, 0xA3403A)
    m.move()
    weeds(m, 90, [at(R + 0.02, 0, k + 0.1, 6)[::2] for k in range(6)])


def ball(m, r, a, b):
    for k in range(6):
        m.lathe([(r * math.sin(math.pi * j / 14), -r * math.cos(math.pi * j / 14)) for j in range(15)], (a, b)[k % 2], 5, PLASTIC, 0.4, sharp=1.4, arc=(math.tau * k / 6, math.tau * (k + 1) / 6))


def shoe(m, x, z, turn, colour):
    m.move((x, 0.0, z), rot("y", turn))
    s = lambda y, w, l, c: ring((0, y, c), (1, 0, 0), (0, 0, -1), w, l, 18, 2.5)
    m.loft([s(0.0, 0.070, 0.205, 0), s(0.018, 0.076, 0.212, 0), s(0.021, 0.070, 0.205, 0)], 0xDAD6CC, RUBBER, 0.6, 0.5)
    m.loft([s(0.021, 0.069, 0.203, 0), s(0.045, 0.068, 0.190, -0.004), s(0.066, 0.058, 0.118, -0.040), s(0.078, 0.060, 0.100, -0.046), s(0.077, 0.048, 0.086, -0.046), s(0.045, 0.046, 0.084, -0.046)], lambda i, j: 0x2B2622 if i >= 4 else colour, CLOTH, 0.8, 0.9)
    m.move()


# --- The pool above the ground.
PR, PH, WATER = 1.83, 0.92, 0.76


def pool(m, far=False):
    liner, inside, frame = 0x5E8FA8, 0x74B4C6, 0xC3C8C8
    N = 60 if not far and kit.detail == 1 else 30 if not far else 16
    if far:
        m.lathe([(PR, 0), (PR, PH), (PR + 0.03, PH + 0.02), (PR - 0.05, PH + 0.02), (PR - 0.05, 0.05), (0, 0.05)], [liner, frame, frame, inside, inside], N, PLASTIC, 0.5)
        return
    # The wall bellies out between the posts and is drawn in at them.
    posts = 12
    def wall(r, y, k):
        f = k / N * posts % 1
        b = 0.030 * 4 * f * (1 - f) * math.sin(math.pi * min(1, (y + 0.02) / PH)) if y > 0 else 0
        a = math.tau * k / N
        return ((r + b) * math.sin(a), y, (r + b) * math.cos(a))
    rows = [[wall(PR - 0.01, y, k) for k in range(N)] for y in (0.0, 0.10, 0.28, 0.50, 0.72, PH - 0.02)]
    m.grid(rows, liner, PLASTIC, 0.45, wrap=True, sharp=1.3)
    for y in (0.20, 0.215):  # welds and a paler band printed on the liner
        m.tube([wall(PR - 0.008, y, k) for k in range(N)], 0.0022, shade(liner, 1.25), 4, PLASTIC, 0.5, closed=True)
    m.lathe([(PR - 0.035, PH - 0.02), (PR - 0.045, 0.10), (PR - 0.12, 0.035), (0, 0.030)], inside, N, PLASTIC, 0.35, sharp=1.4)
    # A tile line printed inside above the water.
    for k in range(N):
        a, b = math.tau * k / N, math.tau * (k + 1) / N
        q = [(PR - 0.0385, a, 0.76), (PR - 0.0385, b, 0.76), (PR - 0.0365, b, 0.86), (PR - 0.0365, a, 0.86)]
        m.poly([(r * math.sin(t), y, r * math.cos(t)) for r, t, y in q[::-1]], (0x3F7F9C, 0x8CC3CF)[k % 2], PLASTIC, 0.4)
    # Frame: posts with feet, rails that push into tees.
    at = lambda r, y, k: (r * math.sin(math.tau * k / posts), y, r * math.cos(math.tau * k / posts))
    for k in range(posts):
        m.tube([at(PR + 0.055, 0.02, k), at(PR + 0.012, PH - 0.02, k)], 0.021, frame, 14, PAINT, 0.4)
        m.move(at(PR + 0.057, 0, k))
        m.lathe([(0, 0), (0.05, 0), (0.05, 0.012), (0.027, 0.022), (0.025, 0.05), (0.02, 0.05)], 0x8E9698, 16, PLASTIC, 0.5, sharp=0.5)
        m.move()
        a, b = np.array(at(PR + 0.004, PH, k)), np.array(at(PR + 0.004, PH, k + 1))
        m.tube([a, b], 0.024, frame, 14, PAINT, 0.38, caps=False)
        c = at(PR + 0.005, PH, k)
        t = np.array((math.cos(math.tau * k / posts), 0, -math.sin(math.tau * k / posts)))
        for s in (-1, 1):
            m.tube([np.array(c), np.array(c) + s * t * 0.085 - np.array((c[0], 0, c[2])) * 0.010], 0.030, 0x5F6B72, 14, PLASTIC, 0.5)
        m.tube([(c[0], PH - 0.10, c[2]), (c[0], PH, c[2])], 0.030, 0x5F6B72, 14, PLASTIC, 0.5)
    # The ladder over the wall.
    m.move(turn=rot("y", 0.26 + math.tau / 4))
    for x in (-0.24, 0.24):
        m.tube(smooth([(x, 0.0, PR + 0.46), (x, 0.70, PR + 0.24), (x, 1.32, PR + 0.12), (x, 1.44, PR + 0.0), (x, 1.32, PR - 0.12), (x, 0.70, PR - 0.24), (x, 0.06, PR - 0.42)], 4), 0.017, 0xBFC5C5, 12, METAL, 0.3)
    for y in (0.22, 0.46, 0.70, 0.94):
        for s in (1, -1):
            z = PR + s * (0.12 + (0.46 - 0.12) * (1 - y / 1.32) ** 1.0 * (1 if s > 0 else 0.88))
            m.box((-0.25, y - 0.012, z - 0.034), (0.25, y + 0.012, z + 0.034), 0xD6D8D4, PLASTIC, 0.6, bevel=0.005)
    m.box((-0.25, 1.05, PR - 0.10), (0.25, 1.075, PR + 0.10), 0xD6D8D4, PLASTIC, 0.6, bevel=0.006)
    # Filter: pump, tank and two ribbed hoses.
    m.move(turn=rot("y", 0.26 - math.tau * 0.30))
    m.box((-0.24, 0.0, PR + 0.36), (0.24, 0.045, PR + 0.72), 0x9C978B, STONE, 0.9, bevel=0.01)
    o = np.array((-0.08, 0.045, PR + 0.54))
    m.move(rot("y", 0.26 - math.tau * 0.30) @ o, rot("y", 0.26 - math.tau * 0.30))
    m.lathe([(0, 0), (0.115, 0), (0.118, 0.02), (0.118, 0.27), (0.128, 0.275), (0.128, 0.305), (0.110, 0.31), (0.070, 0.35), (0, 0.355)], [0x4E5B66] * 4 + [0x2A2F33] * 4, 28, PLASTIC, 0.5, sharp=0.6)
    for k in range(18):
        a = math.tau * k / 18
        m.box((0.126 * math.cos(a) - 0.006, 0.275, 0.126 * math.sin(a) - 0.006), (0.126 * math.cos(a) + 0.006, 0.305, 0.126 * math.sin(a) + 0.006), 0x2A2F33, PLASTIC, 0.5)
    m.move(turn=rot("y", 0.26 - math.tau * 0.30))
    m.tube([(0.03, 0.12, PR + 0.54), (0.19, 0.12, PR + 0.54)], 0.062, 0x333A3F, 22, PLASTIC, 0.5)
    m.tube([(0.19, 0.12, PR + 0.54), (0.20, 0.12, PR + 0.54)], 0.056, 0x15181A, 18, PLASTIC, 0.6)
    for pts in ([(-0.08, 0.26, PR + 0.43), (-0.14, 0.28, PR + 0.26), (-0.22, 0.62, PR + 0.13), (-0.24, 0.66, PR - 0.01)], [(-0.02, 0.10, PR + 0.43), (0.14, 0.05, PR + 0.30), (0.22, 0.14, PR + 0.16), (0.24, 0.24, PR + 0.0)]):
        path = smooth(pts, 14)
        m.tube(path, [0.0185 + 0.0028 * (i % 2) for i in range(len(path))], 0x6E8EA0, 10, PLASTIC, 0.5)
        m.tube([path[-1], np.array(path[-1]) + (0, 0, 0.05)], 0.034, 0xC9CCCA, 14, PLASTIC, 0.5)
    m.move()
    # On the water: a swimming ring, the chlorine float, leaves.
    m.move((0.52, WATER + 0.035, -0.48), rot("x", 0.03))
    for k in range(8):
        n = 5 if kit.detail == 1 else 3
        a = [math.tau * (k + j / n) / 8 for j in range(n + 1)]
        rows = [[((0.33 + 0.085 * math.cos(t)) * math.sin(u), 0.085 * math.sin(t), (0.33 + 0.085 * math.cos(t)) * math.cos(u)) for u in a] for t in (math.tau * j / 14 for j in range(15))]
        m.grid(rows, (0xCFC9BC, 0x9A5A50)[k % 2], PLASTIC, 0.3, sharp=1.4)
    m.move((-0.75, WATER, 0.38))
    m.lathe([(0.0, -0.03), (0.05, -0.03), (0.082, 0.0), (0.082, 0.016), (0.05, 0.030), (0.045, 0.06), (0, 0.064)], [0xE1DED4] * 4 + [0x3F7F9C] * 2, 24, PLASTIC, 0.4, sharp=0.7)
    r = random.Random(5)
    for _ in range(17):
        a, q = r.uniform(0, math.tau), PR * (1 - r.random() ** 2 * 0.8) - 0.12
        m.move((q * math.sin(a), WATER + 0.004, q * math.cos(a)))
        leaf(m, (0, 0, 0), r.uniform(0, 6), r.uniform(0.045, 0.075), 0.038, r.choice([0x8A7A35, 0x6F7F3B, 0x9A6B34, 0x7C5A32]), 0.06, 0.06, 2)
    m.move()
    weeds(m, 77, [at(PR + 0.09, 0, k + 0.3)[::2] for k in range(posts)])


def pool_water(m, far=False):
    n = 16 if far else 40
    ringof = lambda q: [(q * math.sin(math.tau * k / n), WATER, q * math.cos(math.tau * k / n)) for k in range(n)]
    pane(m, ringof(PR - 0.04 if not far else PR - 0.05), 0.0, 0x6FB3BE)


# --- Firewood under a tin roof, and the block it was split on.
def woodpile(m, far=False):
    A, HP, DP = 1.25, 1.36, 0.36
    if far:
        m.box((-A, 0.08, -DP / 2), (A, HP, DP / 2), 0x94765A, WOOD, 0.2, skip="-y")
        m.poly([(-A - 0.1, HP + 0.10, DP / 2 + 0.17), (A + 0.1, HP + 0.10, DP / 2 + 0.17), (A + 0.1, HP + 0.24, -DP / 2 - 0.10), (-A - 0.1, HP + 0.24, -DP / 2 - 0.10)], 0x8C8E8A, METAL, 0.6)
        return
    r = random.Random(12)
    m.box((-A + 0.02, 0.09, -0.12), (A - 0.02, HP - 0.09, 0.12), 0x231A13, WOOD, 0.2)  # no daylight between the logs
    for x in (-A - 0.05, 0.0, A + 0.05):  # posts and bearers
        for z in (-0.13, 0.13):
            top = HP + (0.05 if z > 0 else 0.17)
            if x or z < 0:
                m.box((x - 0.035, -0.3, z - 0.035 - 0.09 * (x == 0)), (x + 0.035, top, z + 0.035 - 0.09 * (x == 0)), 0x7E6A52, WOOD, 0.5, bevel=0.004)
    for z in (-0.12, 0.12):
        m.box((-A - 0.05, 0.02, z - 0.04), (A + 0.05, 0.085, z + 0.04), 0x6F5C47, WOOD, 0.8, bevel=0.004)
    heart = [0xC0A078, 0xB08E66, 0xCBAE86, 0xA98660, 0xB89A78, 0x9C8468]
    bark = [0x5C4C3E, 0x6E5E4E, 0x4B3D33, 0xA9A296]
    y = 0.088
    while y < HP - 0.06:
        x, row = -A + 0.012, []
        level = r.uniform(0.090, 0.112)
        while x < A - 0.05:
            w = min(r.uniform(0.085, 0.150), A - 0.008 - x)
            row.append((x, w))
            x += w + 0.004
        for x, w in row:
            h = level * r.uniform(0.90, 1.04)
            kind = r.random()
            cx, cy = x + w / 2, y + h / 2
            n = 9
            if kind < 0.22:  # a round one
                pts = [(cx + w / 2 * math.cos(t), cy + h / 2 * math.sin(t)) for t in (math.tau * k / n for k in range(n))]
                split = n
            else:  # halves and quarters: bark on one side, clean faces on the others
                turn = r.choice([0, 1]) if kind < 0.8 else 2
                arc = [(cx - w / 2 + w * k / 5, cy - h / 2 + h * (0.30 + 0.70 * math.sin(math.pi * (0.12 + 0.76 * k / 5)))) for k in range(6)][::-1]
                foot = [(cx - w * 0.40, cy - h / 2), (cx + w * 0.42, cy - h / 2)] if turn != 1 else [(cx - w * 0.05, cy - h / 2), (cx + w * 0.14, cy - h / 2)]
                pts = arc + foot
                if turn == 1:
                    pts = [(px, 2 * cy - py) for px, py in pts][::-1]
                split = 6 if turn != 1 else -6
            end = r.uniform(-0.022, 0.022)
            z0, z1 = -DP / 2 + end, DP / 2 + end
            slant = r.uniform(-0.03, 0.03)
            c, b = shade(r.choice(heart), r.uniform(0.86, 1.08)), r.choice(bark)
            front = [(px, py, z1 + slant * (px - cx) / w) for px, py in pts]
            back = [(px, py, z0) for px, py in pts]
            m.poly(front, c, WOOD, 0.2)
            m.poly(back[::-1], shade(c, 0.9), WOOD, 0.2)
            k = len(pts)
            for j in range(k):
                i = (j + 1) % k
                skin = split == n or (split == 6 and j < 5) or (split == -6 and j >= k - 5 - (k - 8) and j != k - 1)
                p, q = pts[j], pts[i]
                m.poly([back[j], back[i], front[i], front[j]], shade(b if skin else c, r.uniform(0.85, 1.05)), WOOD, 0.2)
        y += level + 0.001
    # A tin sheet with bricks on it.
    xs = np.linspace(-A - 0.14, A + 0.14, 110 if kit.detail == 1 else 45)
    P = lambda x, z, d=0.0: (x, HP + 0.115 - 0.32 * (z - 0.15) + 0.009 * math.sin(math.tau * x / 0.076) + d + 0.012 * math.sin(2.1 * x), z)
    for d in (0.0, ):
        m.grid([[P(x, z) for x in xs] for z in (0.34, 0.05, -0.28)], lambda i, j: 0x8F9390 if (j // 9 + i) % 3 else 0x868983, RUSTY, 0.22, sharp=1.5, back=True)
    for z in (-0.17, 0.15):
        m.box((-A - 0.08, P(0, z)[1] - 0.065, z - 0.02), (A + 0.08, P(0, z)[1] - 0.012, z + 0.02), 0x7E6A52, WOOD, 0.8, bevel=0.003)
    for x, z, a in ((-0.95, 0.10, 0.3), (0.1, -0.05, -0.2), (1.02, 0.12, 0.1), (0.35, -0.06, 0.05)):
        m.move((x, P(x, z)[1] + 0.012, z), rot("x", 0.31) @ rot("y", a))
        m.box((-0.12, 0, -0.057), (0.12, 0.065, 0.057), r.choice([0x8E5A46, 0x9A6650, 0x7F5040]), GRANITE, 0.95, bevel=0.005)
    # The chopping block, the axe in it, splinters round about.
    o = np.array((0.55, 0, 0.82))
    m.move(o)
    m.lathe([(0.205, -0.05), (0.19, 0.06), (0.172, 0.20), (0.170, 0.415), (0.160, 0.425)], 0x5F5042, 22, WOOD, 0.5, sharp=0.8)
    m.lathe([(0.160, 0.425), (0.10, 0.421), (0, 0.423)], [0xB39670, 0xA5875F], 22, WOOD, 0.2)
    m.move(o + (0.02, 0.418, 0.01), rot("y", 0.7) @ rot("z", 0.55))
    head = lambda x, h, w: [(x, -h, -w), (x, -h, w), (x, h, w), (x, h, -w)]
    m.move(o + (0.03, 0.44, 0.0), rot("y", 0.7) @ rot("z", -0.95))
    m.loft([head(-0.055, 0.030, 0.016), head(0.0, 0.026, 0.014), head(0.06, 0.040, 0.007), head(0.105, 0.055, 0.0008)], 0x57585A, METAL, 0.4, sharp=0.3)
    m.tube(smooth([(-0.024, -0.05, 0), (-0.024, 0.12, 0), (-0.035, 0.36, 0), (-0.018, 0.58, 0), (-0.040, 0.66, 0)], 4), 0.0145, 0xAA8A58, 10, WOOD, 0.5)
    m.move()
    for _ in range(60 if kit.detail == 1 else 0):
        a, q, s = r.uniform(0, math.tau), r.uniform(0.18, 0.62), r.uniform(0.02, 0.07)
        x, z, t = o[0] + q * math.cos(a), o[2] + q * math.sin(a) * 0.8, r.uniform(0, 6)
        d, w = np.array((math.cos(t), 0, math.sin(t))) * s, np.array((-math.sin(t), 0, math.cos(t))) * s * 0.18
        c = np.array((x, 0.036 + r.uniform(0, 0.008), z))
        m.poly([c - d - w, c - d + w, c + d + w * 0.4 + (0, 0.008, 0), c + d - w * 0.4 + (0, 0.008, 0)], r.choice(heart), WOOD, 0.8, normals=[(0, 1, 0)] * 4)
    for x, z, t in ((0.12, 0.74, 0.5), (0.24, 0.92, 1.3), (0.95, 1.02, -0.4)):
        m.move((x, 0.02, z), rot("y", t))
        q = [(-0.06, 0.0), (0.06, 0.0), (0.045, 0.06), (0.0, 0.085), (-0.05, 0.055)]
        c = r.choice(heart)
        m.loft([[(px, py, pz) for px, py in q] for pz in (-0.17, 0.17)], lambda i, j: 0x5C4C3E if j in (2, 3) else c, WOOD, 0.2, 0.4, caps=False)
        m.poly([(px, py, 0.17) for px, py in q], c, WOOD, 0.2)
        m.poly([(px, py, -0.17) for px, py in q][::-1], c, WOOD, 0.2)
    m.move()


# --- Raised beds: lettuces and onions in one, beans on poles in the other.
def beds(m, far=False):
    A, B, HB = 1.20, 0.55, 0.27
    centres = (-0.78, 0.78)
    if far:
        for z in centres:
            m.box((-A, 0, z - B), (A, HB, z + B), 0x7F6850, WOOD, 0.8, skip="-y+y")
            m.poly([(-A, HB - 0.03, z + B), (A, HB - 0.03, z + B), (A, HB - 0.03, z - B), (-A, HB - 0.03, z - B)], SOIL, SAND, 0.95)
        for i in range(8):
            for z in (-1.05, -0.62):
                m.box((-1.05 + 0.28 * i, HB, z - 0.10), (-0.85 + 0.28 * i, HB + 0.12, z + 0.10), 0x6F8E47, CLOTH, 0.8, skip="-y")
        for x in (-0.6, 0.6):
            m.move((x, 0, 0.78)).lathe([(0.42, HB), (0.30, 1.1), (0.05, 1.95)], 0x4E6E38, 6, CLOTH, 0.8)
        m.move()
        return
    r = random.Random(21)
    n = 40 if kit.detail == 1 else 14
    for z in centres:
        for s in (-1, 1):
            for k in range(2):
                y = -0.02 + k * 0.142
                c = r.choice([0xA38C70, 0x94805F, 0xAE997E])
                m.box((-A, y, z + s * B), (A, y + 0.138, z + s * (B - 0.028)), c, WOOD, 0.8, bevel=0.004)
                m.box((s * A, y, z - B + 0.03), (s * (A - 0.028), y + 0.138, z + B - 0.03), shade(c, 0.95), WOOD, 0.2, bevel=0.004)
            for x in (-A + 0.06, 0, A - 0.06):
                m.box((x - 0.03, -0.35, z + s * (B - 0.03)), (x + 0.03, HB + 0.03, z + s * (B - 0.08)), 0x6F5C47, WOOD, 0.5, bevel=0.004)
        rows = [[(x, HB - 0.045 + r.uniform(-0.010, 0.014) + 0.018 * math.cos(math.tau * (v - z) / 0.36), v) for x in np.linspace(-A + 0.028, A - 0.028, n + 1)] for v in np.linspace(z + B - 0.028, z - B + 0.028, 15)]
        m.grid(rows, SOIL, SAND, 0.95, sharp=1.2)
    y = HB - 0.035
    # Lettuces, one row red, one place already cut.
    for i in range(8):
        for j, z in enumerate((-1.14, -0.80)):
            if (i, j) == (5, 0):
                continue
            x, s = -1.02 + 0.29 * i + r.uniform(-0.02, 0.02), r.uniform(0.80, 1.12)
            tone = [0x86A052, 0x7A964A, 0x94AA5E] if j == 0 else [0x7A4A48, 0x6C5442, 0x8A5A50]
            for t, (count, size, lift) in enumerate(((9, 0.150, 0.35), (8, 0.125, 0.75), (6, 0.095, 1.25), (4, 0.065, 1.8))):
                for q in range(count if kit.detail == 1 else count // 2):
                    a = math.tau * q / count + t * 0.4 + i
                    leaf(m, (x + 0.012 * math.cos(a), y + 0.012 * t, z + 0.012 * math.sin(a)), a, size * s * r.uniform(0.9, 1.1), size * s * 0.95, shade(tone[(q + t) % 3], 0.92 + 0.07 * t), lift, 0.45 + 0.1 * t, 2)
            m.move((x, y + 0.03, z))
            m.lathe([(0.052 * s, 0.0), (0.060 * s, 0.03), (0.046 * s, 0.062), (0.018 * s, 0.076), (0, 0.078)], [shade(tone[2], k) for k in (1.0, 1.12, 1.2, 1.2)], 9, CLOTH, 0.7, sharp=1.4)
            m.move()
    # Onions between the lettuces and the edge.
    for i in range(22 if kit.detail == 1 else 9):
        x = -1.08 + 2.16 * i / (21 if kit.detail == 1 else 8)
        m.move((x, y - 0.006, -0.44))
        m.lathe([(0.012, -0.01), (0.022, 0.008), (0.016, 0.028), (0.006, 0.045)], 0xB08C58, 8, PAPER, 0.5, sharp=1.2)
        m.move()
        for q in range(5):
            a = r.uniform(0, math.tau)
            h, l = r.uniform(0.22, 0.36), r.uniform(0.04, 0.14)
            m.tube([(x, y + 0.03, -0.44), (x + l * 0.35 * math.cos(a), y + h * 0.7, -0.44 + l * 0.35 * math.sin(a)), (x + l * math.cos(a), y + h * (1 if q else 0.55), -0.44 + l * math.sin(a))], [0.0045, 0.0042, 0.0008], r.choice([0x5F8050, 0x6C8C5A, 0x7E9460]), 4, CLOTH, 0.7, caps=False)
    # Beans climb two wigwams of hazel poles.
    for x0 in (-0.60, 0.60):
        top = np.array((x0, 1.98, 0.78))
        for k in range(6):
            a = math.tau * k / 6 + 0.3
            foot = np.array((x0 + 0.40 * math.cos(a), y - 0.1, 0.78 + 0.40 * math.sin(a)))
            tip = top + (top - foot) * r.uniform(0.05, 0.13)
            m.tube([foot, (foot + tip) / 2 + (r.uniform(-0.01, 0.01), 0, r.uniform(-0.01, 0.01)), tip], [0.012, 0.011, 0.008], r.choice([0x7B6248, 0x6A5540]), 7, WOOD, 0.5)
            high = r.uniform(0.80, 1.04)
            count = 25 if kit.detail == 1 else 11
            vine = []
            for q in range(count):
                t = 0.06 + (high - 0.06) * q / count
                p = foot + (top - foot) * t
                w = 8.5 * t * math.pi + k
                o = p + np.array((0.016 * math.cos(w), 0, 0.016 * math.sin(w)))
                vine.append(o)
                if r.random() < 0.88:
                    b = r.uniform(0, math.tau)
                    s = r.uniform(0.09, 0.145) * (1.1 - 0.35 * t)
                    c = r.choice([0x52753A, 0x46672F, 0x608244, 0x3E5C2C])
                    e = o + np.array((0.05 * math.cos(b), 0.02, 0.05 * math.sin(b)))
                    for d in (-1.1, 0, 1.1):  # three to a stalk, hanging
                        leaf(m, e, b + d, s, s * 0.78, shade(c, r.uniform(0.9, 1.1)), 0.02, 0.75, 2)
                if r.random() < 0.13 and t > 0.25:
                    m.tube([o, o + (0.02, -0.05, 0.01), o + (0.016, -0.15, 0.012)], [0.002, 0.0055, 0.0015], 0x7C9A50, 5, CLOTH, 0.6)
                elif r.random() < 0.12 and t > 0.4:
                    for d in range(3):
                        leaf(m, o + (0.02, 0.01 * d, 0.01), b + 2 * d, 0.022, 0.022, 0xB5503E, 0.5, 0.2, 2)
            m.tube(vine, 0.0028, 0x6B8248, 4, CLOTH, 0.8, caps=False)
        for q in range(4):
            m.tube([top + (0.030 * math.cos(t), -0.02 + 0.011 * q, 0.030 * math.sin(t)) for t in (math.tau * j / 10 for j in range(10))], 0.003, 0xB9A77E, 4, CLOTH, 0.9, closed=True)
    weeds(m, 33, [(x, z + s * (B + 0.02)) for z in centres for s in (-1, 1) for x in (-1.0, -0.45, 0.2, 0.85)])
