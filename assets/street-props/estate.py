"""What stands on the grass between Prague's blocks of flats: the carpet-beating frame, washing
lines, the concrete table-tennis table, a sandpit and a climbing dome from the 1970s."""
import math, random
import kit
from kit import *
from city import bolt, cut, plate, weeds
import models as M

CONCRETE = 0x9C978B


def pipe(m, a, b, r, colour, n=14, mat=PAINT, param=0.55, caps=False):
    m.tube([a, b], r, colour, n if kit.detail == 1 else 8, mat, param, caps=caps)


def weld(m, p, r, axis="z", colour=0x5B4630):
    """The bead where one tube meets another, always the first place to rust."""
    if kit.detail < 1:
        return
    m.move(p, {"y": np.eye(3), "z": rot("x", math.pi / 2), "x": rot("z", math.pi / 2)}[axis])
    m.lathe([(r * 0.98, -0.006), (r * 1.10, -0.003), (r * 1.12, 0.002), (r * 0.98, 0.007)], colour, 14, RUSTY, 0.7)
    m.move()


def footing(m, x, z, r, seed, wide=0.15):
    """A blob of concrete round a post, half sunk in the soil, with grass against it."""
    if kit.detail < 1:
        return
    q = random.Random(seed)
    N = 14
    rings = []
    for f, y in ((1.0, -0.30), (0.96, 0.012), (0.80, 0.030), (r / wide, 0.036)):
        rings.append([(x + wide * f * (1 + 0.10 * math.sin(3 * t + seed) + 0.05 * math.cos(5 * t)) * math.cos(t), y + (0.006 * math.sin(4 * t + seed) if y > 0 else 0), z - wide * f * (1 + 0.10 * math.sin(3 * t + seed)) * math.sin(t)) for t in (math.tau * k / N for k in range(N))])
    m.loft(rings, CONCRETE, STONE, 0.9, caps=False)
    weeds(m, seed, [(x + wide * 1.02 * math.cos(t), z + wide * 1.02 * math.sin(t)) for t in (q.uniform(0, math.tau) for _ in range(7))])


# --- The carpet-beating frame.
CLOTHS = 87  # the cell of assets/street-ads/details.py with the washing
RUG, LINEN, TEE, JEANS, SHIRT = (2, 2, 168, 252), (2, 258, 168, 252), (176, 2, 332, 252), (176, 258, 150, 252), (332, 258, 178, 252)


def printed(m, rows, box, colour=0xFFFFFF, uv=None, whole=False):
    """A cloth through rows of points (from the top down, left to right), seen from both sides,
    with a cut of the cloth cell over it. uv(i, j) of 0..1 may repeat or mirror it."""
    P = np.asarray(rows, float)
    n, k = P.shape[0] - 1, P.shape[1] - 1
    N = np.zeros_like(P)
    for i in range(n + 1):
        for j in range(k + 1):
            N[i, j] = np.cross(P[max(i - 1, 0), j] - P[min(i + 1, n), j], P[i, max(j - 1, 0)] - P[i, min(j + 1, k)])
    x, y, w, h = box
    slot = CLOTHS + (16 if whole else 0)
    # Half a texel in, or the neighbour shows.
    at = lambda u, v: (2 * slot + (x + 1 + u * (w - 2)) / 512, (y + 1 + v * (h - 2)) / 512)
    uv = uv or (lambda i, j: (j / k, i / n))
    for i in range(n):
        for j in range(k):
            ids = [(i + 1, j), (i + 1, j + 1), (i, j + 1), (i, j)]
            t = [at(*uv(a, b)) for a, b in ids]
            q, v = [P[a, b] for a, b in ids], [N[a, b] for a, b in ids]
            m.poly(q, colour, uv=t, normals=v)
            m.poly(q[::-1], colour, uv=t[::-1], normals=[-e for e in v[::-1]])


def carpet_frame(m, rug=False, far=False):
    green = 0x5C6B5C
    W, H, L, R = 1.02, 1.62, 1.02, 0.030
    if far:
        for x in (-W, W):
            m.box((x - R, 0, -R), (x + R, H, R), green, PAINT, 0.6, skip="-y")
        for y in (H, L):
            m.box((-W, y - R, -R), (W, y + R, R), green, PAINT, 0.6)
        if rug:
            for z in (-0.05, 0.05):
                m.box((-0.55, 0.60, z - 0.006), (0.83, H + 0.035, z + 0.006), 0x6A3230, CLOTH, 0.8)
        return
    # One bent tube makes both posts and the top bar; a second is welded in below.
    bend = 0.13
    path = [(-W, -0.3, 0), (-W, 0.5, 0), (-W, H - bend, 0)]
    path += [(-W + bend - bend * math.cos(a), H - bend + bend * math.sin(a), 0) for a in (math.pi / 8 * k for k in range(1, 5))]
    path += [(-p[0], p[1], 0) for p in path[::-1]]
    m.tube(path, R, green, 18, PAINT, 0.55, caps=False)
    pipe(m, (-W, L, 0), (W, L, 0), 0.024, green)
    for x in (-W, W):
        weld(m, (x - math.copysign(R, x), L, 0), 0.024, "x")
        footing(m, x, 0, R, 7 if x < 0 else 11)
        # Paint gone at the foot and where the carpets rub.
        pipe(m, (x, 0.02, 0), (x, 0.10 + 0.03 * (x > 0), 0), R + 0.0009, 0x5B4630, 18, RUSTY, 0.8)
    pipe(m, (-0.62, H, 0), (0.58, H, 0), R + 0.0007, 0x9B9C95, 18, METAL, 0.34)
    if not rug:
        return
    n, k = (44, 20) if kit.detail == 1 else (20, 10)
    r = random.Random(4)
    width, front, back = 1.36, 0.98, 0.92
    total = front + back + math.pi * (R + 0.006)
    rows = []
    for i in range(n + 1):
        s = i / n * total
        row = []
        for j in range(k + 1):
            u = (j / k - 0.5) * width
            wave = lambda drop: 0.016 * math.sin(5.1 * u + 1.2) * min(1, drop * 2.2) + 0.009 * math.sin(13 * u + 2.6 * drop) * min(1, drop * 1.6)
            if s < front:
                d = front - s
                p = (u * (1 - 0.02 * d) + 0.012 * d, H - d, R + 0.006 + 0.020 * d + wave(d))
            elif s > front + math.pi * (R + 0.006):
                d = s - front - math.pi * (R + 0.006)
                p = (u * (1 - 0.02 * d) - 0.008 * d, H - d, -R - 0.006 - 0.018 * d + wave(d) * 0.8)
            else:
                a = (s - front) / (R + 0.006)
                p = (u, H + (R + 0.006) * math.sin(a), (R + 0.006) * math.cos(a))
            row.append((p[0] + 0.14, p[1], p[2]))
        rows.append(row)
    # A quarter of the pattern, mirrored about the middle. Rows run from the front hem over the bar.
    turned = [r for r in rows]
    printed(m, turned[::-1], RUG, 0xD8CFC4, lambda i, j: (1 - abs(2 * j / k - 1), 1 - abs(2 * i / n - 1)), True)
    for row, near in ((rows[0], 1), (rows[-1], -1)):  # fringes
        P = np.array(row)
        for q in np.linspace(0, k, 90 if kit.detail == 1 else 20):
            j = min(k - 1, int(q))
            p = P[j] + (P[j + 1] - P[j]) * (q - j)
            t = p + (r.uniform(-0.006, 0.006), -r.uniform(0.045, 0.062), r.uniform(-0.004, 0.004))
            e = np.array((0.0030, 0, 0))
            m.poly([p - e, t - e * 0.7, t + e * 0.7, p + e], 0xB9A983, CLOTH, 0.8, normals=[(0, 0.2, 1)] * 4)
            m.poly([p + e, t + e * 0.7, t - e * 0.7, p - e], 0xB9A983, CLOTH, 0.8, normals=[(0, 0.2, -1)] * 4)


# --- Washing lines.
def cloth(m, line, x0, x1, drop, box, colour=0xFFFFFF, seed=0, over=0.0, cells=(9, 14), uv=None):
    """A piece hung on the cord at z = `line` = (z, height at x), with pegs along its top."""
    z0, cord = line
    n, k = cells if kit.detail == 1 else (max(3, cells[0] // 2), max(4, cells[1] // 2))
    r = random.Random(seed)
    f1, f2, p1, p2 = r.uniform(7, 11), r.uniform(17, 25), r.uniform(0, 6), r.uniform(0, 6)
    wind, skew = r.uniform(-0.04, 0.09), r.uniform(-0.03, 0.03)
    pegs = max(2, round((x1 - x0) / 0.42) + 1)
    rows = []
    for i in range(n + 1):
        v = i / n
        row = []
        for j in range(k + 1):
            u = j / k
            d = v * drop
            loose = min(1.0, d * 2.5 + 0.12)
            x = x0 + (x1 - x0) * u + skew * d + 0.012 * loose * math.cos(f1 * u * 2 + p1)
            # Folds start at the pegs and open towards the hem; between pegs the top sags.
            z = z0 + loose * (0.030 * math.sin(f1 * (x0 + (x1 - x0) * u) + p1 + d) + 0.014 * math.sin(f2 * x + p2 + 2 * d)) + wind * d * d + 0.004
            y = cord(x) + 0.004 - d - 0.020 * (0.5 - 0.5 * math.cos(math.tau * u * (pegs - 1))) * (1 - v)
            row.append((x, y, z))
        rows.append(row)
    printed(m, rows, box, colour, uv)
    if kit.detail == 1:
        for q in range(pegs):
            x = x0 + 0.02 + (x1 - x0 - 0.04) * q / (pegs - 1)
            peg(m, x, cord(x), z0, r.choice([0xB99A66, 0xB99A66, 0x3F6A8C, 0x9C4A40, 0xB59A4A, 0x557A58]), r.uniform(-0.12, 0.12))


def linen(m, line, x0, x1, drop, colour=0xFFFFFF, seed=0, cells=(9, 20)):
    """Bed linen doubled over the cord, its print repeated by mirroring."""
    fold = lambda t: 1 - abs(t % 2 - 1)
    n, k = cells if kit.detail == 1 else (cells[0] // 2, cells[1] // 2)
    # The print must turn at a column of points.
    w, h = max(1, round((x1 - x0) / 0.62)), max(1, round(drop / 0.93))
    k = max(1, round(k / w)) * w
    if kit.detail < 1:
        cloth(m, line, x0, x1, drop, LINEN, colour, seed, cells=(n * 2, k * 2), uv=lambda i, j: (fold(j / k * w), fold(i / max(3, n) * h)))
    else:
        cloth(m, line, x0, x1, drop, LINEN, colour, seed, cells=(n, k), uv=lambda i, j: (fold(j / k * w), fold(i / n * h)))
    z, cord = line
    cloth(m, (z - 0.016, cord), x0 + 0.01, x1 - 0.02, drop * 0.94, LINEN, colour, seed, cells=(6, 12))


def peg(m, x, y, z, colour, tilt):
    mat = WOOD if colour == 0xB99A66 else PLASTIC
    for s in (-1, 1):
        m.move((x, y, z), rot("z", tilt) @ rot("x", s * 0.10))
        m.box((-0.0048, -0.026, s * 0.0052 - 0.0030), (0.0048, 0.044, s * 0.0052 + 0.0030), colour, mat, 0.6, bevel=0.001)
    m.move()


def washing_line(m, laundry=False, far=False):
    steel = 0x7E8886
    S, H, A = 2.15, 1.86, 0.62
    zs = [-0.56, -0.19, 0.19, 0.56]
    sag = 0.075 if laundry else 0.035
    cord = lambda x: H + 0.012 - sag * (1 - (x / S) ** 2)
    if far:
        for x in (-S, S):
            m.box((x - 0.025, 0, -0.025), (x + 0.025, H, 0.025), steel, METAL, 0.6, skip="-y")
            m.box((x - 0.022, H - 0.03, -A), (x + 0.022, H + 0.014, A), steel, METAL, 0.6)
        if laundry:
            for z, x0, x1, d, c in ((-0.56, -1.7, 0.1, 0.92, 0xC9CED0), (-0.56, 0.3, 1.8, 0.92, 0xB9C4CF), (0.19, -1.6, -0.5, 0.7, 0x8FA3B5), (0.19, -0.2, 1.3, 0.6, 0x9B5148), (0.56, -1.2, 0.9, 0.55, 0xB8B09B)):
                m.box((x0, cord(0) - d, z - 0.004), (x1, cord(0), z + 0.004), c, CLOTH, 0.7)
        return
    for x in (-S, S):
        s = math.copysign(1, x)
        pipe(m, (x, -0.3, 0), (x, H, 0), 0.030, steel, 16, PAINT, 0.6)
        m.tube([(x, H - 0.012, -A), (x, H - 0.012, A)], 0.021, steel, 14, PAINT, 0.6)
        weld(m, (x, H - 0.034, 0), 0.030, "y")
        # A brace on the side that the cords pull from, and hooks for them.
        pipe(m, (x + s * 0.42, 0.02, 0), (x, 1.20, 0), 0.017, steel, 10, PAINT, 0.6)
        footing(m, x, 0, 0.030, int(20 + 3 * s))
        footing(m, x + s * 0.42, 0, 0.017, int(30 + 3 * s), 0.09)
        for z in zs:
            m.tube([(x, H + 0.006, z), (x, H + 0.022, z), (x - s * 0.010, H + 0.030, z), (x - s * 0.020, H + 0.022, z), (x - s * 0.018, H + 0.010, z)], 0.0032, 0x8D8A80, 6, METAL, 0.5)
    for i, z in enumerate(zs):
        pts = [(x, cord(x), z) for x in np.linspace(-S + 0.015, S - 0.015, 17 if kit.detail == 1 else 7)]
        m.tube(pts, 0.0024, (0x5F87A8, 0xC9C5B6, 0xC9C5B6, 0x6B8F61)[i], 5, PLASTIC, 0.6, caps=False)
        # The knot, and a tail left over.
        if kit.detail == 1:
            m.tube(smooth([(S - 0.03, cord(S) + 0.002, z + 0.004), (S - 0.05, cord(S) - 0.012, z + 0.008), (S - 0.055, cord(S) - 0.07 - 0.02 * i, z + 0.012)], 3), 0.0024, 0xC9C5B6, 5, PLASTIC, 0.6)
    if not laundry:
        if kit.detail == 1:  # pegs that someone forgot
            for x, z, c in ((-1.31, -0.19, 0xB99A66), (-1.22, -0.19, 0xB99A66), (0.64, 0.19, 0x2F6FA5), (1.02, 0.56, 0xB99A66), (1.05, 0.56, 0xC2453A)):
                peg(m, x, cord(x), z, c, 0.1)
        return
    at = lambda i: (zs[i], cord)
    # Bed linen at the back, towels, trousers, then shirts and the small things in front.
    linen(m, at(0), -1.92, -0.24, 0.98, 0xF2EEE4, 1)
    linen(m, at(0), 0.02, 1.84, 0.96, 0xCBD6DE, 3)
    for x, w, c, q in ((-1.74, 0.50, 0x5E8086, 4), (-1.16, 0.50, 0xA8665C, 5), (-0.60, 0.42, 0xB9A878, 6)):
        cloth(m, at(1), x, x + w, 0.84, LINEN, c, q, cells=(7, 8), uv=lambda i, j: (0.30 + 0.05 * j / 8, 0.30 + 0.06 * i / 7))
    cloth(m, at(1), 0.12, 0.58, 1.02, JEANS, 0x4A5E80, 7, cells=(10, 8))
    cloth(m, at(1), 0.72, 1.18, 1.00, JEANS, 0x7D745F, 8, cells=(10, 8))
    cloth(m, at(1), 1.30, 1.72, 0.94, JEANS, 0x4B4C50, 9, cells=(10, 8))
    cloth(m, at(2), -1.66, -1.06, 0.98, SHIRT, 0xAFC2D6, 10, cells=(9, 9))
    cloth(m, at(2), -0.98, -0.18, 0.70, TEE, 0xFFFFFF, 11, cells=(8, 10))
    cloth(m, at(2), -0.08, 0.70, 0.68, TEE, 0x865650, 12, cells=(8, 10))
    cloth(m, at(2), 0.92, 1.52, 0.98, SHIRT, 0x7F9079, 13, cells=(9, 9))
    for k, x in enumerate((-1.62, -1.47, -1.30, -1.15, -0.95, -0.81)):
        sock(m, at(3), x, (0x2B2D31, 0x2B2D31, 0xBFBDB4, 0xBFBDB4, 0x7E5750, 0x55677A)[k], k)
    cloth(m, at(3), -0.52, -0.04, 0.42, TEE, 0xC9B98C, 14, cells=(6, 8))
    cloth(m, at(3), 0.08, 0.56, 0.42, TEE, 0x7C95A8, 15, cells=(6, 8))
    cloth(m, at(3), 0.70, 1.00, 0.56, JEANS, 0x8C6F78, 16, cells=(6, 6))


def sock(m, line, x, colour, seed):
    z, cord = line
    r = random.Random(seed)
    path = [(0, 0.0), (0.002, -0.10), (0.004, -0.19), (0.022, -0.235), (0.062, -0.262), (0.092, -0.268)]
    rows = []
    for i, (dx, dy) in enumerate(path):
        w = (0.044, 0.041, 0.040, 0.046, 0.043, 0.026)[i]
        flat = 1 if i < 3 else 0.55
        rows.append([(x + dx + w * math.cos(a) * flat, cord(x) + dy + (0 if i < 3 else w * math.cos(a) * -0.7), z + 0.010 * math.sin(a) + 0.03 * -dy * r.uniform(0.9, 1)) for a in (math.tau * k / 8 for k in range(8))])
    m.grid(rows, colour, CLOTH, 0.75, wrap=True, sharp=1.4, back=True)
    if kit.detail == 1:
        peg(m, x, cord(x), z, r.choice([0xB99A66, 0x2F6FA5, 0xD9B63A]), r.uniform(-0.1, 0.1))


# --- The concrete table.
def ping_pong(m, far=False):
    L, W, H = 1.37, 0.7625, 0.76
    paint = 0x5E7468
    if far:
        m.box((-L, H - 0.07, -W), (L, H, W), paint, PAINT, 0.7)
        for x in (-0.85, 0.85):
            m.box((x - 0.07, 0, -0.5), (x + 0.07, H - 0.07, 0.5), CONCRETE, STONE, 0.9, skip="-y+y")
        for a, b in (((-L, -0.01), (L, 0.01)), ((-L, W - 0.02), (L, W)), ((-L, -W), (L, -W + 0.02)), ((-L, -W), (-L + 0.02, W)), ((L - 0.02, -W), (L, W))):
            m.box((a[0], H, a[1]), (b[0], H + 0.002, b[1]), 0xC9C7BC, PAINT, 0.8, skip="-y")
        m.box((-0.004, H, -W - 0.05), (0.004, H + 0.15, W + 0.05), 0x7D8584, METAL, 0.5)
        return
    # The slab: grey terrazzo below, a worn coat of green on top, chipped at two corners.
    m.box((-L, H - 0.072, -W), (L, H - 0.0006, W), CONCRETE, GRANITE, 0.8, bevel=0.012)
    chip = [(-L + 0.016, -W + 0.075), (-L + 0.05, -W + 0.04), (-L + 0.085, -W + 0.016), (L - 0.016, -W + 0.016), (L - 0.016, W - 0.11), (L - 0.06, W - 0.05), (L - 0.12, W - 0.016), (-L + 0.016, W - 0.016)]
    m.poly([(x, H, z) for x, z in chip[::-1]], paint, PAINT, 0.72)
    e = H + 0.0008
    for a, b in (((-L + 0.05, W - 0.036), (L - 0.13, W - 0.016)), ((-L + 0.095, -W + 0.016), (L - 0.016, -W + 0.036)), ((-L + 0.016, -W + 0.085), (-L + 0.036, W - 0.016)), ((L - 0.036, -W + 0.016), (L - 0.016, W - 0.12)), ((-L + 0.036, -0.0015), (L - 0.036, 0.0015))):
        m.poly([(a[0], e, b[1]), (b[0], e, b[1]), (b[0], e, a[1]), (a[0], e, a[1])], 0xC9C7BC, PAINT, 0.85)
    for x in (-0.86, 0.86):
        # Tapered pedestals on a plate, damp at the foot.
        q = lambda y, w, d: [(x - d, y, w), (x + d, y, w), (x + d, y, -w), (x - d, y, -w)]
        m.loft([q(-0.30, 0.50, 0.087), q(0.12, 0.49, 0.080), q(H - 0.13, 0.36, 0.062), q(H - 0.072, 0.44, 0.075)], CONCRETE, STONE, 0.9, sharp=0.2)
        weeds(m, 60 + int(x * 3), [(x + s * 0.09, z) for s in (-1, 1) for z in (-0.42, -0.2, 0.05, 0.31)])
    # The net: folded sheet with slots punched through, bolted down with two angles.
    net = 0x7D8584
    y0, y1 = H + 0.012, H + 0.1525
    xs = np.linspace(-W - 0.02, W + 0.02, 24)
    for a, b in zip(xs, xs[1:]):
        w = (b - a) * 0.17
        m.box((-0.002, y0, a), (0.002, y1 - 0.016, a + w), net, METAL, 0.42, skip="-y+y")
        m.box((-0.002, y0, b - w), (0.002, y1 - 0.016, b), net, METAL, 0.42, skip="-y+y")
    for y in (y0, (y0 + y1) / 2 - 0.012, y1 - 0.018):
        m.box((-0.0022, y, xs[0]), (0.0022, y + 0.016, xs[-1]), net, METAL, 0.42)
    m.tube([(0, y1, xs[0]), (0, y1, xs[-1])], 0.005, 0x9FA5A2, 8, METAL, 0.3)
    for z in (-W + 0.10, W - 0.10):
        for s in (-1, 1):
            m.box((s * 0.002, H, z - 0.03), (s * 0.05, H + 0.004, z + 0.03), 0x6B6253, RUSTY, 0.7)
            m.box((s * 0.002, H, z - 0.03), (s * 0.006, H + 0.06, z + 0.03), 0x6B6253, RUSTY, 0.7)
            bolt(m, (s * 0.032, H + 0.004, z), r=0.009, h=0.010, colour=0x7F776A)
    # What the table collects: tags, leaves, a bat and a ball.
    top = lambda x, z, a: (lambda u, v: ((x + u * math.cos(a) + v * math.sin(a), H + 0.0014, z + u * math.sin(a) - v * math.cos(a)), (0, 1, 0)))
    plate(m, 78, (0, 0, 256, 172), top(-0.62, 0.28, 0.25), 0.52, 0, paint)
    plate(m, 79, (0, 344, 256, 168), top(0.78, -0.30, -2.8), 0.44, 0, paint)
    plate(m, 78, (0, 172, 256, 172), lambda u, v: ((-0.42 + u, H - 0.036 + v, W + 0.0007), (0, 0, 1)), 0.09, 0, CONCRETE)
    r = random.Random(3)
    for _ in range(9):
        x, z, a, s = r.uniform(-L + 0.1, L - 0.1), r.uniform(-W + 0.1, W - 0.1), r.uniform(0, math.tau), r.uniform(0.022, 0.036)
        P = lambda u, v, y: (x + s * (u * math.cos(a) - v * math.sin(a)), H + 0.003 + y, z + s * (u * math.sin(a) + v * math.cos(a)))
        c = r.choice([0x8A6A30, 0x7A4F28, 0xA8873C, 0x6B5A30])
        for w in (1, -1):
            q = [P(-1, 0, 0.0), P(-0.3, 0.55 * w, 0.008), P(0.5, 0.42 * w, 0.010), P(1.1, 0, 0.004)]
            m.poly(q[::-1] if w > 0 else q, c, CLOTH, 0.8)
    m.move((0.44, H + 0.001, 0.36), rot("y", 0.7))
    face = [(0.076 * math.cos(t), 0.006, 0.080 * math.sin(t)) for t in (math.tau * k / 26 for k in range(26))]
    m.poly(face[::-1], 0x7A2F2A, RUBBER, 0.8)
    m.loft([[(x, y, z) for x, _, z in face[::-1]] for y in (0.0, 0.006)], 0xB08A58, WOOD, 0.6, sharp=0.2, caps=False)
    m.box((-0.013, 0.0, 0.070), (0.013, 0.018, 0.175), 0xA37B48, WOOD, 0.6, bevel=0.005)
    m.move((0.30, H + 0.020, 0.47))
    m.lathe([(0, -0.020)] + [(0.020 * math.sin(t), -0.020 * math.cos(t)) for t in (math.pi * k / 10 for k in range(1, 10))] + [(0, 0.020)], 0xD8D2C4, 18, PLASTIC, 0.5, sharp=1.2)
    m.move()


# --- The sandpit.
def sandpit(m, far=False):
    A, B, H = 1.62, 1.44, 0.24
    if far:
        m.box((-A + 0.1, 0, -A + 0.1), (A - 0.1, 0.10, A - 0.1), 0xA3937A, SAND, 0.9, skip="-y")
        for s in (-1, 1):
            m.box((-A, 0, s * A - (0.16 if s > 0 else 0)), (A, H, s * A + (0.16 if s < 0 else 0)), CONCRETE, STONE, 0.9, skip="-y")
            m.box((s * A - (0.16 if s > 0 else 0), 0, -A), (s * A + (0.16 if s < 0 else 0), H, A), 0x8C6A48, WOOD, 0.8, skip="-y")
        return
    # Four concrete kerbs with wooden seats screwed on.
    for t in range(4):
        m.move(turn=rot("y", t * math.pi / 2))
        m.box((-A, -0.30, B), (A - 0.16, H - 0.032, A), CONCRETE, STONE, 0.9, bevel=0.012)
        for k in range(2):
            z = B - 0.03 + 0.112 * k
            warp = 0.004 * math.sin(3 * t + k)
            m.box((-A + 0.02, H - 0.031 + warp, z), (A - 0.24, H + 0.004 + warp, z + 0.104), (0x9A7750, 0x8A6A47, 0xA5835C, 0x7E6345)[(t + k) % 4], WOOD, 0.75, bevel=0.005)
            for x in (-1.45, -0.1, 1.24):
                bolt(m, (x, H + 0.004 + warp, z + 0.052), r=0.008, h=0.003, colour=0x8D8A80)
    m.move()
    weeds(m, 5, [(x, s * (A + 0.01)) for s in (-1, 1) for x in (-1.3, -0.7, 0.1, 0.8, 1.35)] + [(s * (A + 0.01), z) for s in (-1, 1) for z in (-1.2, -0.3, 0.6)])
    # Sand dug over: heaps, holes and footprints, lower in the middle.
    n = 46 if kit.detail == 1 else 16
    r = random.Random(8)
    heaps = [(-0.62, 0.42, 0.34, 0.15), (0.70, -0.50, 0.26, 0.10), (0.35, 0.72, 0.16, -0.07), (-0.55, -0.62, 0.20, -0.08), (0.95, 0.55, 0.30, 0.05), (-1.1, -0.1, 0.25, 0.05)]
    prints = [(r.uniform(-1.2, 1.2), r.uniform(-1.2, 1.2), r.uniform(0.05, 0.09), -r.uniform(0.010, 0.022)) for _ in range(40)]

    def height(x, z):
        y = 0.085 + 0.035 * (max(abs(x), abs(z)) / B) ** 3 + 0.012 * math.sin(3.1 * x + 1) * math.cos(2.7 * z)
        return y + sum(h * math.exp(-((x - a) ** 2 + (z - b) ** 2) / (w * w)) for a, b, w, h in heaps + prints)

    g = np.linspace(-B, B, n + 1)
    m.grid([[(x, height(x, z), z) for x in g] for z in g[::-1]], 0xA3937A, SAND, 0.9, sharp=1.2)
    if kit.detail < 1:
        return
    # Toys: a bucket, a spade stuck in the heap, a mould and what came out of it, a ball.
    put = lambda x, z, a=0.0, tilt=0.0, lift=0.0: m.move((x, height(x, z) + lift, z), rot("y", a) @ rot("z", tilt))
    put(0.12, 0.05, 0.4, 0.22, -0.012)
    m.lathe([(0, 0.004), (0.058, 0.004), (0.058, 0), (0.078, 0.130), (0.083, 0.131), (0.083, 0.137), (0.076, 0.137), (0.057, 0.010), (0, 0.010)], 0x9A3B33, 24, PLASTIC, 0.45, sharp=0.6)
    m.tube(smooth([(0.081, 0.128, 0), (0.075, 0.05, 0.075), (0.0, 0.02, 0.110), (-0.075, 0.05, 0.075), (-0.081, 0.128, 0)], 5), 0.0028, 0xD8D2C4, 6, PLASTIC, 0.5)
    put(-0.52, 0.48, 1.0, 0.45, -0.05)
    m.tube([(0, 0.05, 0), (0, 0.27, 0)], 0.009, 0x2F6FA5, 10, PLASTIC, 0.45)
    m.tube([(0, 0.27, -0.034), (0, 0.27, 0.034)], 0.010, 0x2F6FA5, 10, PLASTIC, 0.45)
    m.grid([[(0.010 * math.cos(q * 1.4), y, w * q) for q in np.linspace(-1, 1, 7)] for y, w in ((-0.10, 0.012), (-0.08, 0.034), (-0.02, 0.044), (0.055, 0.042))], 0x2F6FA5, PLASTIC, 0.45, back=True)
    for x, z in ((0.66, 0.16), (0.80, 0.10), (0.73, 0.28)):
        put(x, z)
        m.lathe([(0.052, -0.02), (0.046, 0.050), (0.040, 0.054), (0, 0.055)], 0x8F8068, 16, SAND, 0.9, sharp=0.5)
    put(0.52, 0.02, 0.8)
    star = lambda s, y: [(s * (1 if k % 2 == 0 else 0.55) * math.cos(math.tau * k / 10), y, -s * (1 if k % 2 == 0 else 0.55) * math.sin(math.tau * k / 10)) for k in range(10)]
    m.loft([star(0.058, 0.0), star(0.050, 0.028), star(0.044, 0.032)], 0xBFA14A, PLASTIC, 0.45, sharp=0.3)
    m.move((-0.95, height(-0.95, -0.72) + 0.092, -0.72), rot("x", 0.5))
    m.lathe([(0.10 * math.sin(math.pi * k / 16), -0.10 * math.cos(math.pi * k / 16)) for k in range(17)], 0xC8C2B0, 28, PLASTIC, 0.4, sharp=1.2)
    for a in (0.0, math.pi / 2):
        m.move((-0.95, height(-0.95, -0.72) + 0.092, -0.72), rot("x", 0.5) @ rot("y", a))
        m.lathe([(0.1006 * math.sin(math.pi * k / 16), -0.1006 * math.cos(math.pi * k / 16)) for k in range(17)], 0x2F6FA5 if a else 0x9A3B33, 4, PLASTIC, 0.4, sharp=1.2, arc=(0, 0.7))
    m.move()


# --- The climbing dome.
def climber(m, far=False):
    R, r0 = 1.45, 0.021
    colours = (0x8A4B43, 0xA8925A, 0x587083, 0x667A68)  # four paints of the 1970s, bleached
    ribs, levels = 8, (0.35, 0.72, 1.05, 1.30)
    top = 1.42
    at = lambda a, t: (R * math.cos(t) * math.cos(a), 0.02 + (top - 0.02) * math.sin(t), R * math.cos(t) * math.sin(a))
    n = 6 if far else 14
    for k in range(ribs):
        a = math.tau * k / ribs
        path = [at(a, math.pi / 2 * i / n) for i in range(n)]
        path = ([(path[0][0], -0.30, path[0][2])] if not far else []) + path + [(0.10 * math.cos(a), top + 0.005, 0.10 * math.sin(a))]
        m.tube(path, r0 if not far else 0.028, colours[k % 4], 3 if far else 12, PAINT, 0.55, caps=False)
        if not far:
            footing(m, at(a, 0)[0], at(a, 0)[2], r0, 40 + k, 0.11)
    for i, y in enumerate(levels):
        t = math.asin((y - 0.02) / (top - 0.02))
        q = [at(math.tau * k / ribs, t) for k in range(ribs)]
        if far:
            m.tube(q, 0.026, colours[(i + 1) % 4], 3, PAINT, 0.55, closed=True)
            continue
        for a, b in zip(q, q[1:] + q[:1]):  # straight rungs between the ribs, worn bright
            a, b = np.array(a), np.array(b)
            pipe(m, a, b, 0.0165, colours[(i + 1) % 4], 12)
            pipe(m, a + (b - a) * 0.24, a + (b - a) * 0.76, 0.0171, 0x9FA09A, 12, METAL, 0.32)
    m.tube([(0.10 * math.cos(math.tau * k / 24), top + 0.005, 0.10 * math.sin(math.tau * k / 24)) for k in range(24 if not far else 6)] if not far else [(0.1 * math.cos(math.tau * k / 6), top, 0.1 * math.sin(math.tau * k / 6)) for k in range(6)], r0 if not far else 0.028, 0x9FA09A, 10 if not far else 3, METAL, 0.35, closed=True)
