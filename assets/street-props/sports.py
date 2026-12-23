"""Goals, hoops, nets and fences of Prague's pitches and courts.

Every piece stands on the ground at y = 0 and faces the field at +z. A goal has its goal line
at z = 0; a hoop its ring over the origin; a net runs along x. The fence and the catch net are
bays the game stretches along x, each with the post at its left end. The cords are drawn by the
shader (material 26 in props.wgsl): whole cells near by, a thin veil further off.
"""
import math, random
import kit
from kit import *
from city import bolt
from garden import shade

CORD = 26
GOAL, CATCH, FINE, WIRE = 0.10, 0.30, 0.50, 0.70  # which net; the shader has the sizes
ZINC, IRON, DARK, CONCRETE = 0xA4A8A8, 0x33373A, 0x17191A, 0x9A968C
RED, WHITE, GREEN, ORANGE = 0xA5281E, 0xD9D8D0, 0x24503A, 0xC4501A


def net(m, rows, colour, kind):
    m.grid(rows, colour, CORD, kind, sharp=1.5, back=True)


def turned(m, x, profile, *rest):
    """Turned round the post at x."""
    m.move((x, 0, 0))
    m.lathe(profile, *rest)
    m.move()


def between(a, b, n):
    return [tuple(p + (q - p) * k / n for p, q in zip(a, b)) for k in range(n + 1)]


def goal_net(m, w, h, top, deep, colour, far, slack=0.16, torn=None):
    """A net from the bar back over `top` metres, then down to the ground at `deep`."""
    n, r = (1, 1) if far else (28, 9) if kit.detail == 1 else (12, 5)
    dip = lambda f, amount: 0 if far else amount * math.sin(math.pi * f) * (0.8 + 0.2 * math.sin(f * 23))
    roof = [[(x, h - dip(j / r, 0.05) - dip(i / n, 0.09) * (j / r), -top * j / r) for i, (x, _, _) in enumerate(between((w, 0, 0), (-w, 0, 0), n))] for j in range(r + 1)]
    back = [[(x, h - (h - 0.02) * j / r - dip(i / n, 0.09) * (1 - j / r), -top - (deep - top) * j / r - dip(j / r, slack) * (0.4 + 0.6 * math.sin(math.pi * i / n))) for i, (x, _, _) in enumerate(between((w, 0, 0), (-w, 0, 0), n))] for j in range(r + 1)]
    if torn != "bare":
        net(m, roof, colour, GOAL)
        if torn:  # a corner has come off its hooks and lies on the ground
            for j in range(r // 2, r + 1):
                for i in range(n // 2):
                    x, y, z = back[j][i]
                    pull = (1 - i / (n / 2)) * (j - r // 2 + 1) / (r / 2 + 1)
                    back[j][i] = (x - 0.55 * pull, y + 0.30 * pull * (1 - j / r) + 0.03 * math.sin(i * 1.7) + 0.02, z + 0.75 * pull)
        net(m, back, colour, GOAL)
    for s in (-1, 1):
        if torn == "bare" or torn and s > 0:
            continue
        side = []
        for j in range(r + 1):
            f = j / r
            z1 = -top - (deep - top) * f
            row = [(s * (w + dip(f, 0.05) * math.sin(math.pi * k / max(1, r))), h - (h - 0.02) * f - dip(k / r, 0.05) * (1 - f), z1 * k / r) for k in range(r + 1)]
            side.append(row if s < 0 else row[::-1])
        net(m, side, colour, GOAL)
    if torn != "bare" and not far:  # the cords it hangs on
        for row in (roof[0], back[-1]):
            m.tube(row, 0.004, shade(colour, 0.8), 5, CLOTH, 0.8)


def hooks(m, w, h, colour):
    for k in range(-6, 7):
        m.box((k * w / 6.5 - 0.012, h - 0.035, -0.075), (k * w / 6.5 + 0.012, h - 0.015, -0.045), colour, PLASTIC, 0.6)
    for s in (-1, 1):
        for k in range(1, 7):
            m.box((s * w - 0.01, k * h / 7 - 0.012, -0.075), (s * w + 0.01, k * h / 7 + 0.012, -0.045), colour, PLASTIC, 0.6)


def goal_full(m, far=False):
    """The full goal of a football club: oval white aluminium, the net on bent arms."""
    w, h, r = 3.66 + 0.06, 2.44 + 0.06, 0.06
    paint = 0xDCDDD8
    if far:
        for s in (-1, 1):
            m.box((s * w - r, 0, -r), (s * w + r, h + r, r), paint, PAINT, 0.4, skip="-y")
        m.box((-w + r, h - r, -r), (w - r, h + r, r), paint, PAINT, 0.4, skip="-x+x")
    else:
        for s in (-1, 1):
            m.tube([(s * w, -0.25, 0), (s * w, h, 0)], r, paint, 20, RUSTY, 0.52)
            m.box((s * w - 0.075, -0.05, -0.075), (s * w + 0.075, 0.012, 0.075), 0x6E716D, METAL, 0.6, bevel=0.006)
        m.tube([(-w - r, h, 0), (w + r, h, 0)], r, paint, 20, RUSTY, 0.52)
        hooks(m, w, h, 0xB9BAB4)
    for s in (-1, 1):
        arm = smooth([(s * w, h, 0), (s * w, h + 0.02, -0.45), (s * w, h - 0.05, -0.80), (s * w, h - 0.35, -0.98), (s * w, 0.02, -2.0)], 1 if far else 4)
        m.tube(arm, 0.021, ZINC, 4 if far else 10, METAL, 0.45)
    m.tube([(-w, 0.035, -2.0), (w, 0.035, -2.0)], 0.021, ZINC, 4 if far else 10, METAL, 0.5)
    goal_net(m, w - 0.02, h - 0.05, 0.86, 1.95, 0xD6D6CE, far, 0.20)
    if not far:
        for x in (-2.2, 0.3, 2.4):  # pegs, and a drink left behind the net
            m.tube([(x, -0.05, -2.04), (x, 0.10, -2.04), (x, 0.10, -1.98)], 0.006, IRON, 6, RUSTY, 0.8)
        m.lathe([(0.0, 0.0), (0.031, 0.0), (0.033, 0.02), (0.033, 0.13), (0.012, 0.19), (0.012, 0.215), (0, 0.215)], 0x6B8FA0, 12, PLASTIC, 0.2)


def banded(m, a, b, half, first, far, param=0.62):
    """A square tube in red and white fields, as the rules of handball ask."""
    a, b = np.array(a, float), np.array(b, float)
    length = np.linalg.norm(b - a)
    n = max(2, round(length / 0.28))
    axis = int(np.argmax(np.abs(b - a)))
    if far:
        n = min(n, 7)
    for k in range(n):
        p, q = a + (b - a) * k / n, a + (b - a) * (k + 1) / n
        lo, hi = np.minimum(p, q), np.maximum(p, q)
        for i in range(3):
            if i != axis:
                lo[i], hi[i] = lo[i] - half, hi[i] + half
        inner = "".join(s + "xyz"[axis] for s in "-+")
        m.box(tuple(lo), tuple(hi), RED if (k + first) % 2 else WHITE, RUSTY, param, bevel=0 if far else 0.007, skip=inner if 0 < k < n - 1 else "")


def goal_small(m, far=False, torn=None, banding=True):
    """Three by two metres, for handball and for every asphalt pitch of the estates."""
    w, h, e = 1.54, 2.04, 0.04
    if banding:
        for s in (-1, 1):
            banded(m, (s * w, 0.0, 0), (s * w, h - e, 0), e, 0, far)
        banded(m, (-w - e, h, 0), (w + e, h, 0), e, 1, far)
    else:
        for s in (-1, 1):
            m.box((s * w - e, 0, -e), (s * w + e, h - e, e), ZINC, METAL, 0.5, bevel=0 if far else 0.007)
        m.box((-w - e, h - e, -e), (w + e, h + e, e), ZINC, METAL, 0.5, bevel=0 if far else 0.007)
    sides = 4 if far else 10
    for s in (-1, 1):
        m.tube(smooth([(s * w, h, -e), (s * w, h, -0.45), (s * w, h - 0.09, -0.72), (s * w, h - 0.40, -0.82), (s * w, 0.03, -1.05)], 1 if far else 4), 0.017, ZINC, sides, RUSTY if banding else METAL, 0.72 if banding else 0.5)
        m.tube([(s * w, 0.03, -0.04), (s * w, 0.03, -1.05)], 0.017, ZINC, sides, METAL, 0.55)
    m.tube([(-w, 0.03, -1.05), (w, 0.03, -1.05)], 0.017, ZINC, sides, METAL, 0.55)
    if not far:
        hooks(m, w - 0.01, h, 0x9A9B96)
        for s in (-1, 1):
            m.box((s * w - 0.09, -0.04, -0.09), (s * w + 0.09, 0.010, 0.09), IRON, RUSTY, 0.8, bevel=0.003)
            for x in (-0.065, 0.065):
                bolt(m, (s * w + x, 0.010, 0.065), "y", 0.010)
    goal_net(m, w - 0.02, h - 0.06, 0.62, 1.03, 0xC9C8BC if banding else 0x35608C, far, 0.12, torn)
    if torn == "bare" and not far:  # what is left of the net
        r = random.Random(5)
        for x in (-1.3, -0.95, -0.2, 0.62, 1.25):
            y, pts = h - 0.05, []
            for k in range(6):
                pts.append((x + 0.02 * math.sin(k * 2 + x), y - k * r.uniform(0.03, 0.07), -0.06 - 0.008 * k))
            m.tube(pts, 0.004, 0xB5B4A8, 5, CLOTH, 0.8)


def ring_and_net(m, z, y, far, chain=False):
    m.move((0, y, z))
    if far:
        m.tube([(0.228 * math.sin(a), 0, 0.228 * math.cos(a)) for a in np.linspace(0, math.tau, 9)[:-1]], 0.011, ORANGE, 3, RUSTY, 0.6, closed=True)
        rows = [[(r * math.sin(a), -d, r * math.cos(a)) for a in np.linspace(0, math.tau, 7)] for r, d in ((0.12, 0.42), (0.225, 0.0))]
        net(m, rows, 0xC9C9C2, FINE)
        m.move()
        return
    turn = lambda r, y, a: (r * math.sin(a), y, r * math.cos(a))
    m.tube([turn(0.234, 0, a) for a in np.linspace(0, math.tau, 41)[:-1]], 0.0095, ORANGE, 10, RUSTY, 0.68, closed=True)
    colour, mat = (0x8E9294, METAL) if chain else (0xD2D1C8, CLOTH)
    shape = [(0.232, -0.012), (0.205, -0.10), (0.172, -0.19), (0.142, -0.28), (0.128, -0.36), (0.135, -0.43)]
    for k in range(12):
        m.tube([turn(0.236, 0.0, math.tau * k / 12), turn(0.240, -0.016, math.tau * k / 12), turn(0.230, -0.020, math.tau * k / 12)], 0.003, ORANGE, 5, METAL, 0.5)
        for way in (-1, 1):
            pts = [turn(r, y, math.tau * (k + way * i * 0.5) / 12) for i, (r, y) in enumerate(shape)]
            m.tube(pts if chain else smooth(pts, 2), 0.0032 if chain else 0.0038, colour, 5, mat, 0.45 if chain else 0.85)
    m.move()


def board(m, w, h, y, z, far, edge=0x1C1E20, face=0xD5D4CB):
    """The board: white laminate over plywood, its square and border painted on."""
    m.box((-w / 2, y, z - 0.022), (w / 2, y + h, z), face, PAINT, 0.45, bevel=0 if far else 0.004)
    t, up = z + 0.0012, y + 0.15
    def bar(x0, y0, x1, y1):
        m.poly([(x0, y0, t), (x1, y0, t), (x1, y1, t), (x0, y1, t)], edge, PAINT, 0.55)
    b = 0.05
    bar(-w / 2 + 0.01, y + 0.01, w / 2 - 0.01, y + 0.01 + b)
    bar(-w / 2 + 0.01, y + h - 0.01 - b, w / 2 - 0.01, y + h - 0.01)
    for s in (-1, 1):
        x = s * (w / 2 - 0.01 - b / 2)
        bar(x - b / 2, y + 0.01 + b, x + b / 2, y + h - 0.01 - b)
        bar(s * 0.27 - b / 2, up, s * 0.27 + b / 2, up + 0.45)
    bar(-0.27 + b / 2, up + 0.45 - b, 0.27 - b / 2, up + 0.45)
    bar(-0.27 + b / 2, up, 0.27 - b / 2, up + b)
    if not far:
        m.box((-0.09, y + 0.05, z), (0.09, y + 0.20, z + 0.008), ORANGE, RUSTY, 0.7, bevel=0.002)
        for x in (-0.065, 0.065):
            for v in (0.075, 0.175):
                bolt(m, (x, y + v, z + 0.008), "z", 0.009)
        for s in (-1, 1):  # the arms of the ring
            m.tube([(s * 0.075, y + 0.115, z + 0.006), (s * 0.075, y + 0.115, z + 0.155)], 0.008, ORANGE, 8, RUSTY, 0.68)
        for x in np.linspace(-w / 2 + 0.12, w / 2 - 0.12, 4):
            for v in (0.10, h - 0.10):
                bolt(m, (x, y + v, z), "z", 0.007)


def hoop_post(m, far=False, chain=False, paint=None):
    """A hoop on a bent steel pole, its foot behind the base line."""
    y, z = 2.90, -0.375
    wide, tall = (1.20, 0.90) if chain else (1.80, 1.05)
    pole, colour, mat, param = -1.95, paint or ZINC, RUSTY if paint else METAL, 0.70 if paint else 0.5
    sides = 6 if far else 18
    bend = [(0, -0.05, pole), (0, 2.55, pole), (0, 2.92, pole + 0.10), (0, 3.18, pole + 0.40), (0, 3.28, pole + 0.80), (0, 3.33, z - 0.10)]
    m.tube(bend if far else smooth(bend, 5), 0.070, colour, sides, mat, param)
    if not far:
        m.box((-0.24, -0.25, pole - 0.24), (0.24, 0.03, pole + 0.24), CONCRETE, STONE, bevel=0.018)
        m.box((-0.13, 0.03, pole - 0.13), (0.13, 0.044, pole + 0.13), colour, mat, param, bevel=0.003)
        for sx in (-1, 1):
            for sz in (-1, 1):
                bolt(m, (sx * 0.10, 0.044, pole + sz * 0.10), "y", 0.013)
            m.poly([(sx * 0.004, 0.044, pole + 0.07), (sx * 0.004, 0.044, pole + 0.125), (sx * 0.004, 0.20, pole + 0.07)][::sx], colour, mat, param)
    # Struts that keep the board straight, and its frame of angle iron.
    m.tube([(0, 2.35, pole + 0.03), (0, 2.98, z - 0.10)], 0.024, colour, 4 if far else 10, mat, param)
    for s in (-1, 1):
        m.box((s * 0.42 - 0.022, y + 0.06, z - 0.062), (s * 0.42 + 0.022, y + tall - 0.06, z - 0.022), colour, mat, param, bevel=0 if far else 0.003)
    for v in (0.12, 0.43, tall - 0.15):
        m.box((-wide / 3, y + v - 0.022, z - 0.10), (wide / 3, y + v + 0.022, z - 0.062), colour, mat, param, bevel=0 if far else 0.003)
    board(m, wide, tall, y, z, far, edge=0x1C1E20 if not chain else 0xA5281E)
    ring_and_net(m, 0, 3.05, far, chain)


def goal_hoop(m, far=False):
    """The goal with a hoop over it that every estate's playing ground has."""
    goal_small(m, far, None, banding=False)
    sides = 6 if far else 14
    for s in (-1, 1):
        m.tube([(s * 0.36, 2.0, -0.04), (s * 0.36, 3.72, -0.04)], 0.030, ZINC, sides, METAL, 0.5)
        m.tube([(s * 0.36, 2.55, -0.05), (s * 1.10, 2.08, -0.03)], 0.017, ZINC, 4 if far else 10, METAL, 0.5)
    for y in (2.98, 3.58):
        m.box((-0.50, y - 0.02, -0.01), (0.50, y + 0.02, 0.03), ZINC, METAL, 0.5, bevel=0 if far else 0.003)
    board(m, 1.20, 0.90, 2.90, 0.056, far, edge=0x23406E)
    ring_and_net(m, 0.056 + 0.385, 3.05, far, True)


def long_net(m, w, y0, y1, dip, colour, tape, far, side_tape=True):
    """A net along x between two posts, its upper cord hanging `dip` lower in the middle."""
    n, r = (4, 1) if far else (40, 6)
    top = lambda f: y1 - dip * 4 * f * (1 - f)
    rows = []
    for j in range(r + 1):
        v = j / r
        rows.append([(w - 2 * w * i / n, y0 + (top(i / n) - y0) * v, 0.0 if far else 0.018 * math.sin(i * 0.8 + j) * math.sin(math.pi * v)) for i in range(n + 1)])
    rows = [row[::-1] for row in rows]
    net(m, rows, colour, FINE)
    band = lambda lo, hi: [[(x, lo(i / n), z) for i, (x, _, z) in enumerate(rows[-1])], [(x, hi(i / n), z) for i, (x, _, z) in enumerate(rows[-1])]]
    for s in (-1, 1):
        q = [[(x, y, s * 0.006) for x, y, _ in row] for row in band(lambda f: top(f) - 0.055, lambda f: top(f) + 0.004)]
        m.grid(q if s > 0 else q[::-1], tape, CLOTH, 0.75, sharp=1.5)
    if not far:
        m.tube([(x, top(i / n) + 0.004, 0) for i, (x, _, _) in enumerate(rows[-1])], 0.007, tape, 6, CLOTH, 0.75)


def tennis_net(m, far=False):
    w = 6.40
    for s in (-1, 1):
        if far:
            m.box((s * w - 0.04, 0, -0.04), (s * w + 0.04, 1.09, 0.04), GREEN, PAINT, 0.4, skip="-y")
            continue
        m.tube([(s * w, -0.05, 0), (s * w, 1.09, 0)], 0.040, GREEN, 18, RUSTY, 0.60)
        turned(m, s * w, [(0.040, 1.09), (0.043, 1.10), (0.036, 1.118), (0, 1.124)], DARK, 18, PLASTIC, 0.4)
        turned(m, s * w, [(0.041, 0.0), (0.075, 0.0), (0.075, 0.010), (0.041, 0.014)], GREEN, 18, RUSTY, 0.7)
        m.tube([(s * w, 1.075, 0), (s * (w - 0.10), 1.06, 0)], 0.003, 0x8F9494, 5, METAL, 0.4)
        for y in (0.12, 0.5, 0.85):  # laced to the post
            m.tube([(s * (w - 0.05), y, 0), (s * (w - 0.0), y + 0.01, 0.043), (s * (w + 0.041), y, 0), (s * w, y - 0.01, -0.043), (s * (w - 0.05), y, 0)], 0.003, WHITE, 5, CLOTH, 0.8)
    if not far:  # the winch with its crank
        m.box((w - 0.03, 0.70, 0.038), (w + 0.03, 0.84, 0.085), 0x8F9494, METAL, 0.45, bevel=0.006)
        m.tube([(w, 0.77, 0.085), (w, 0.77, 0.11), (w + 0.02, 0.66, 0.112), (w + 0.02, 0.66, 0.17)], 0.006, 0x8F9494, 8, METAL, 0.4)
    long_net(m, w - 0.06, 0.025, 1.07, 0.156, 0x14181A, 0xDCDBD2, far)
    for s in (-1, 1):  # the strap in the middle
        q = [(-0.025, 0.0, s * 0.012), (0.025, 0.0, s * 0.012), (0.025, 0.920, s * 0.012), (-0.025, 0.920, s * 0.012)]
        m.poly(q if s > 0 else q[::-1], 0xDCDBD2, CLOTH, 0.75)


def volley_net(m, far=False):
    w, h = 5.10, 2.43
    for s in (-1, 1):
        x = s * w
        m.tube([(x, -0.05, 0), (x, 2.55, 0)], 0.045, 0x2E5A86, 5 if far else 16, RUSTY, 0.60)
        if not far:
            turned(m, x, [(0.045, 2.55), (0.048, 2.555), (0.0, 2.575)], DARK, 16, PLASTIC, 0.4)
            turned(m, x, [(0.047, 0.0), (0.09, 0.0), (0.09, 0.012), (0.047, 0.016)], IRON, 18, RUSTY, 0.75)
        for y in (h - 0.02, h - 0.98):
            m.tube([(x, y, 0), (s * 4.72, y - 0.01, 0)], 0.004, 0xC9C8BE, 3 if far else 5, CLOTH, 0.8)
        # Red and white rods where the ball may cross.
        for k in range(1 if far else 9):
            lo = h - 0.98 + 0.2 * k
            m.tube([(s * 4.5, lo, 0.02), (s * 4.5, h + 0.80 if far else lo + 0.2, 0.02)], 0.006, RED if k % 2 else WHITE, 3 if far else 6, PLASTIC, 0.4)
    long_net(m, 4.72, h - 1.0, h, 0.03, 0x1B1D1E, 0xD8D7CE, far)
    for s in (-1, 1):
        q = [[(x, y, s * 0.006) for x in (-4.72, 0, 4.72)] for y in (h - 1.0, h - 0.945)]
        m.grid(q if s > 0 else q[::-1], 0xD8D7CE, CLOTH, 0.75)


def umpire_chair(m, far=False):
    """The high chair beside a tennis net: painted timber gone grey, and a sunshade's stub."""
    wood, mat = 0x9A9484, WOOD
    b = 0 if far else 0.005
    legs = [((s * 0.36, 0, 0.44), (s * 0.27, 1.62, 0.20)) for s in (-1, 1)] + [((s * 0.36, 0, -0.40), (s * 0.27, 2.36, -0.22)) for s in (-1, 1)]
    for p, q in legs:
        d = np.subtract(q, p)
        rings = [[(p[0] + d[0] * t + x, p[1] + d[1] * t, p[2] + d[2] * t + z) for x, z in ((-0.03, -0.022), (-0.03, 0.022), (0.03, 0.022), (0.03, -0.022))] for t in (0, 1)]
        m.loft(rings, wood, mat, 0.8)
    for k in range(5):  # the steps up the front
        y = 0.28 + 0.27 * k
        t = y / 1.62
        x, z = 0.36 - 0.09 * t, 0.44 - 0.24 * t
        m.box((-x, y - 0.014, z - 0.05), (x, y + 0.014, z + 0.05), shade(wood, 1.1), mat, 0.8, bevel=b)
    for k in range(5):
        z = -0.20 + 0.095 * k
        m.box((-0.31, 1.62, z), (0.31, 1.642, z + 0.082), shade(wood, 1.0 + 0.05 * (k % 2)), mat, 0.75, bevel=b)
    for k in range(3):
        y = 1.86 + 0.155 * k
        m.box((-0.30, y, -0.262 + 0.01 * k), (0.30, y + 0.12, -0.240 + 0.01 * k), shade(wood, 1.05 - 0.05 * (k % 2)), mat, 0.75, bevel=b)
    for s in (-1, 1):
        m.box((s * 0.31 - 0.035, 1.90, -0.24), (s * 0.31 + 0.035, 1.925, 0.26), shade(wood, 1.1), mat, 0.75, bevel=b)
        m.box((s * 0.29 - 0.018, 1.60, 0.17), (s * 0.29 + 0.018, 1.90, 0.21), wood, mat, 0.8, bevel=b)
        if not far:
            m.box((s * 0.335 - 0.012, 0.55, -0.36), (s * 0.335 + 0.012, 0.60, 0.36), wood, mat, 0.8, bevel=b)
            for y in (0.28, 0.82, 1.36):
                bolt(m, (s * (0.36 - 0.09 * y / 1.62 + 0.032), y, 0.44 - 0.24 * y / 1.62), "x" if s > 0 else "-x", 0.009)
    if not far:
        m.box((0.13, 1.925, 0.10), (0.35, 1.932, 0.24), 0x6A4A30, WOOD, 0.7, bevel=0.002) # a board to write on
        m.poly([(0.15, 1.9335, 0.225), (0.33, 1.9335, 0.225), (0.33, 1.9335, 0.115), (0.15, 1.9335, 0.115)], 0xD9D7CC, PAPER, 0.7)


def fence_post(m, h, far, x, colour=GREEN):
    if far:
        m.box((x - 0.03, 0, -0.03), (x + 0.03, h, 0.03), colour, PAINT, 0.45, skip="-y")
        return
    m.tube([(x, -0.4, 0), (x, h, 0)], 0.030, colour, 14, RUSTY, 0.60)
    turned(m, x, [(0.032, h - 0.012), (0.034, h), (0.026, h + 0.014), (0, h + 0.020)], DARK, 14, PLASTIC, 0.4)
    turned(m, x, [(0.0, 0.018), (0.09, 0.012), (0.115, -0.02), (0.115, -0.1)][::-1], CONCRETE, 12, STONE)


def court_fence(m, far=False, sheet=False):
    """Three metres of wire net, three metres high, round a court; clubs hang a green sheet on it."""
    h, w = 3.0, 1.5
    fence_post(m, h, far, -w)
    sides = 3 if far else 8
    for y in (h - 0.03, 1.5, 0.06):
        if far and y == 1.5:
            continue
        m.tube([(-w, y, -0.035), (w, y, -0.035)], 0.0025 if not far else 0.004, GREEN, sides, PLASTIC, 0.5)
    m.tube([(-w, h, 0), (w, h, 0)], 0.021, GREEN, 4 if far else 12, RUSTY, 0.60)
    n = 1 if far else 12
    rows = [[(-w + 2 * w * i / n, 0.03 + (h - 0.05) * j / (1 if far else 6), -0.035 + (0 if far else 0.010 * math.sin(i * 2.1 + j * 1.3))) for i in range(n + 1)] for j in range(2 if far else 7)]
    net(m, rows, 0x3E6A50, WIRE)
    if not far:
        for y in (0.4, 0.95, 1.5, 2.05, 2.6):
            m.tube([(-w + 0.032, y, -0.02), (-w, y + 0.01, 0.033), (-w - 0.032, y, -0.02), (-w, y - 0.01, -0.040), (-w + 0.032, y, -0.02)], 0.002, 0x8F9494, 5, METAL, 0.5)
    if sheet:
        low, high, z = 0.10, 2.06, 0.012
        k = 1 if far else 30
        v = 1 if far else 10
        belly = lambda i, j: 0 if far else 0.030 * math.sin(math.pi * j / v) * (0.6 + 0.4 * math.sin(i * 0.9)) + 0.008 * math.sin(i * 2.3 + j)
        lace = lambda i: 0 if far else 0.018 * abs(math.sin(math.pi * i / 5))
        sheet_rows = [[(-w + 0.045 + (2 * w - 0.09) * i / k, low + (high - low) * j / v - lace(i) * (j / v), z + belly(i, j)) for i in range(k + 1)] for j in range(v + 1)]
        # Bleached along the top, splashed with clay along the foot, darker in the folds.
        tone = [[srgb(shade(0x37473F, 0.95 + 0.30 * j / v + 0.10 * math.sin(i * 0.9) + 0.05 * math.sin(i * 5.1 + j))) for i in range(k + 1)] for j in range(v + 1)]
        if not far:
            for j, mix in ((0, 0.55), (1, 0.20)):
                tone[j] = [tuple(a * (1 - mix * f) + b * mix * f for a, b in zip(c, srgb(0x7A5038))) for i, c in enumerate(tone[j]) for f in (0.7 + 0.3 * math.sin(i * 2.7),)]
        m.grid(sheet_rows, tone, CLOTH, 0.85, sharp=1.5, back=True)
        if not far:
            for i in range(0, k + 1, 5):
                x, y, zz = sheet_rows[-1][i]
                for yy in (y - 0.02, low + 0.02):
                    m.tube([(x, yy, zz + 0.004), (x + 0.012, yy + 0.02, -0.02), (x, yy + 0.03, -0.045), (x - 0.012, yy + 0.02, -0.02), (x, yy, zz + 0.004)], 0.0025, WHITE, 5, CLOTH, 0.8)


def catch_post(m, far=False):
    if far:
        m.tube([(0, 0, 0), (0, 5.25, 0)], 0.05, ZINC, 5, METAL, 0.5)
        return
    m.box((-0.22, -0.3, -0.22), (0.22, 0.025, 0.22), CONCRETE, STONE, bevel=0.02)
    m.tube([(0, -0.05, 0), (0, 2.6, 0)], 0.057, ZINC, 18, METAL, 0.5)
    m.tube([(0, 2.55, 0), (0, 5.25, 0)], 0.045, ZINC, 18, METAL, 0.5)
    m.lathe([(0.057, 2.6), (0.061, 2.604), (0.045, 2.65)], ZINC, 18, METAL, 0.45)
    m.lathe([(0.046, 5.24), (0.048, 5.25), (0.0, 5.27)], DARK, 18, PLASTIC, 0.4)


def catch_net(m, far=False, lamp=False):
    """Eight metres of net against stray balls, on a tall post; with `lamp` a post that also lights the field."""
    h, w = 5.0, 4.0
    tall = 9.0 if lamp else 5.25
    if far:
        m.tube([(-w, 0, 0), (-w, 2.6, 0)], 0.057, ZINC, 5, METAL, 0.5)
        m.tube([(-w, 2.6, 0), (-w, tall, 0)], 0.042, ZINC, 5, METAL, 0.5)
    else:
        None
        m.box((-w - 0.22, -0.3, -0.22), (-w + 0.22, 0.025, 0.22), CONCRETE, STONE, bevel=0.02)
        for a, b, r in ((-0.05, 2.6, 0.057), (2.55, tall if not lamp else 5.6, 0.045)) + (((5.5, tall, 0.035),) if lamp else ()):
            m.tube([(-w, a, 0), (-w, b, 0)], r, ZINC, 18, METAL, 0.5)
        for y, r in ((2.6, 0.057),) + (((5.6, 0.045),) if lamp else ()):
            turned(m, -w, [(r, y), (r + 0.004, y + 0.004), (r - 0.012, y + 0.05)], ZINC, 18, METAL, 0.45)
    if not far:
        m.move((-w, 0, 0))
        for y in (0.15, 1.35, 2.5, 3.75, h - 0.02):  # hooks
            m.tube([(0, y, 0.04), (0.02, y, 0.085), (0.045, y + 0.02, 0.085), (0.045, y + 0.045, 0.085)], 0.005, IRON, 6, RUSTY, 0.7)
        m.move()
    n, r = (4, 1) if far else (32, 8)
    top = lambda f: h - 0.34 * 4 * f * (1 - f)
    rows = [[(-w + 2 * w * i / n, 0.05 + (top(i / n) - 0.05 - (0 if far else 0.045 * abs(math.sin(math.pi * i / 4)))) * j / r, (0 if far else 0.10 * math.sin(math.pi * i / n) * math.sin(math.pi * j / r) * (1 + 0.3 * math.sin(i))) + 0.05) for i in range(n + 1)] for j in range(r + 1)]
    net(m, rows, 0x2B3A33, CATCH)
    m.tube([(-w + 2 * w * i / n, top(i / n), 0.05) for i in range(n + 1)], 0.005, 0x55595A, 3 if far else 6, METAL, 0.5)
    if lamp:
        z = 0.12
        m.box((-w - 0.45, tall - 0.06, -0.03), (-w + 0.45, tall, 0.03), ZINC, METAL, 0.5, bevel=0 if far else 0.004)
        for s in (-1, 1):
            m.move((-w + s * 0.30, tall + 0.20, z), rot("x", 0.55))
            m.box((-0.19, -0.16, -0.10), (0.19, 0.16, 0.06), IRON, PLASTIC, 0.5, bevel=0 if far else 0.02)
            m.poly([(-0.165, -0.135, 0.0605), (0.165, -0.135, 0.0605), (0.165, 0.135, 0.0605), (-0.165, 0.135, 0.0605)], 0xB9C3C6, GLASS, 0.1)
            m.move()
            if not far:
                for side in (-1, 1):
                    m.tube([(-w + s * 0.30 + side * 0.20, tall - 0.02, 0.0), (-w + s * 0.30 + side * 0.20, tall + 0.21, z - 0.02)], 0.010, ZINC, 8, METAL, 0.5)
        if not far:  # the box with the switch, and its cable
            m.box((-w - 0.10, 1.35, 0.055), (-w + 0.10, 1.70, 0.17), 0x9C9F99, RUSTY, 0.60, bevel=0.006)
            m.tube([(-w + 0.06, 1.70, 0.10), (-w + 0.055, 2.4, 0.075), (-w + 0.045, 5.6, 0.06), (-w + 0.03, tall - 0.05, 0.05)], 0.008, DARK, 6, RUBBER, 0.7)


def dugout(m, far=False):
    """The bench of a football club under a bent clear roof, four metres long."""
    w, b = 2.0, 0 if far else 0.004
    curve = [(0.02, -0.62), (0.75, -0.66), (1.30, -0.60), (1.68, -0.38), (1.88, 0.02), (1.95, 0.42)]
    pts = curve if far else [(y, z) for y, z, _ in smooth([(y, z, 0) for y, z in curve], 4)]
    for k in range(5 if not far else 2):
        x = -w + 2 * w * k / (4 if not far else 1)
        m.tube([(x, y, z) for y, z in pts], 0.022, 0x2D4F7C, 4 if far else 10, RUSTY, 0.62)
        m.tube([(x, 0.03, -0.62), (x, 0.03, 0.26)], 0.022, 0x2D4F7C, 4 if far else 10, RUSTY, 0.66)
    for y, z in (pts[-1], pts[0]) + (() if far else (pts[len(pts) // 2],)):
        m.tube([(-w, y, z), (w, y, z)], 0.018, 0x2D4F7C, 4 if far else 8, RUSTY, 0.62)
    # Sheets of clouded plastic, green with age toward the foot.
    n = len(pts)
    for s, d in ((1, 0.0), (-1, -0.008)):
        rows = [[(x, y + d * 0.5, z + d) for x in np.linspace(-w, w, 2 if far else 9)] for y, z in pts]
        tone = [[srgb(shade(0xB3BDB6, 0.62 + 0.38 * min(1, i / (n * 0.35)))) for _ in rows[0]] for i in range(n)]
        m.grid(rows if s > 0 else rows[::-1], tone if s > 0 else tone[::-1], PLASTIC, 0.35, sharp=1.5)
    for s in (-1, 1):
        wall = [(s * w, y, z) for y, z in pts] + [(s * w, 0.55, 0.22), (s * w, 0.02, 0.22)]
        c = (s * w, 0.9, -0.2)
        for p, q in zip(wall, wall[1:] + wall[:1]):
            for way in (1, -1):
                m.poly([c, p, q][::way], shade(0x9FAAA2, 0.92), PLASTIC, 0.35)
    if not far:
        for x in np.linspace(-1.75, 1.75, 8):  # screws with caps
            for y, z in (pts[3], pts[n // 2 + 2]):
                m.box((x - 0.012, y - 0.012, z + 0.001), (x + 0.012, y + 0.012, z + 0.022), 0x3B3F42, PLASTIC, 0.5, bevel=0.004)
    # Shell seats on a beam.
    m.box((-1.85, 0.36, -0.26), (1.85, 0.41, -0.21), 0x55595A, METAL, 0.5, bevel=b)
    for k in range(6):
        x = -1.55 + 0.62 * k
        colour = 0x1F4E8C if k != 3 else 0xB8B9B2  # one was replaced
        prof = [(0.445, 0.02), (0.425, -0.02), (0.418, -0.20), (0.43, -0.34), (0.50, -0.40), (0.72, -0.44)]
        if not far:
            prof = [(y, z) for y, z, _ in smooth([(y, z, 0) for y, z in prof], 2)]
        for s in (1, -1):
            rows = [[(x + u * 0.21, y + 0.03 * u * u - (0.006 if s < 0 else 0), z + (0.045 * u * u if i > len(prof) * 0.6 else 0) - (0.006 if s < 0 else 0)) for u in ((-1, 1) if far else np.linspace(-1, 1, 7))] for i, (y, z) in enumerate(prof)]
            m.grid(rows if s > 0 else rows[::-1], colour, PLASTIC, 0.4, sharp=1.5)
    if not far:
        for x in (-1.2, 0.05, 1.3):
            m.tube([(x, 0.0, -0.235), (x, 0.37, -0.235)], 0.022, 0x55595A, 10, METAL, 0.5)
            m.box((x - 0.07, 0, -0.30), (x + 0.07, 0.008, -0.17), 0x55595A, METAL, 0.5, bevel=0.002)
        for x, z, c in ((0.42, 0.10, 0x6B8FA0), (0.52, 0.07, 0x7DA0AC), (-1.72, -0.05, 0x6B8FA0)):
            m.move((x, 0, z))
            m.lathe([(0.0, 0.0), (0.036, 0.0), (0.037, 0.02), (0.037, 0.17), (0.013, 0.235), (0.013, 0.262), (0, 0.262)], c, 12, PLASTIC, 0.2)
        m.move((1.50, 0, 0.12), rot("y", 0.4))
        body = [(-0.27, 0.06, 0.08), (-0.265, 0.18, 0.19), (-0.24, 0.24, 0.235), (-0.10, 0.27, 0.235), (0.05, 0.26, 0.22), (0.24, 0.24, 0.235), (0.265, 0.18, 0.19), (0.27, 0.06, 0.08)]
        m.loft([ring((x, h / 2 + 0.002 + 0.02 * (h < 0.2), 0), (0, 0, -1), (0, 1, 0), d, h, 20, 3.2) for x, d, h in body], 0x22262C, CLOTH, 0.9)
        m.tube([(-0.23, 0.241, 0.0), (0.0, 0.247, 0.0), (0.23, 0.241, 0.0)], 0.004, 0x8E9294, 5, METAL, 0.4)
        m.tube(smooth([(-0.16, 0.22, 0.05), (-0.13, 0.33, 0.06), (0.13, 0.33, 0.06), (0.16, 0.22, 0.05)], 4), 0.011, 0x15171A, 8, CLOTH, 0.9)
        m.move()


REGISTRY = [
    ("GoalFull", goal_full, 24, 500, False),
    ("GoalBanded", goal_small, 18, 400, False),
    ("GoalTorn", lambda m, far=False: goal_small(m, far, "torn"), 18, 400, False),
    ("GoalBare", lambda m, far=False: goal_small(m, far, "bare"), 18, 400, False),
    ("GoalHoop", goal_hoop, 20, 400, False),
    ("HoopPost", hoop_post, 20, 400, False),
    ("HoopChain", lambda m, far=False: hoop_post(m, far, True, 0x2F5E46), 20, 400, False),
    ("TennisNet", tennis_net, 20, 350, False),
    ("VolleyNet", volley_net, 20, 350, False),
    ("UmpireChair", umpire_chair, 18, 300, True),
    ("CourtFence", court_fence, 16, 350, False),
    ("CourtFenceSheet", lambda m, far=False: court_fence(m, far, True), 16, 350, False),
    ("CourtPost", lambda m, far=False: fence_post(m, 3.0, far, 0), 14, 300, False),
    ("CatchPost", catch_post, 16, 450, False),
    ("CatchNet", catch_net, 20, 450, False),
    ("CatchNetLamp", lambda m, far=False: catch_net(m, far, True), 20, 500, False),
    ("Dugout", dugout, 20, 400, True),
]
