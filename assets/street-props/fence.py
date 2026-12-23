"""The street fences of Prague's villa quarters, as they were built between the wars.

A bay runs along x from the middle of its post at 0 to the middle of the next at 2.6 m, and the
game stretches it a little to fit. The street is at +z. The ground is at 0 at the higher end;
everything solid goes on down to -1 m, for on a slope the fence climbs in steps, bay by bay.
Every bay has the post on its left; the last post of a run is a piece of its own. Timber takes
its paint and its age from the design (see material 22 in props.wgsl).
"""
import math, random
import kit
from kit import *
from city import weeds
from garden import shade

PAINTED, BRICKWORK, RUBBLE = 22, 23, 24
RUN, POST = 0.2, 0.4  # brickwork: bond along a wall, or round a post; 0.4 more where it is glazed
BAY, DOWN = 2.6, -1.0
CEMENT, SLAB = 0xA39D90, 0xB4AEA0
IRON, STEEL, YELLOW = 0x23292A, 0x6C736F, 0xCBBD9C


def pyramid(m, half, y, rise, colour, mat=STONE, over=0.0, lip=0.05):
    """A slab with a low pyramid on it, a drip edge all round."""
    h = half + over
    m.box((-h, y, -h), (h, y + lip, h), colour, mat, bevel=0.008, skip="" if kit.detail == 1 else "-y")
    top, c = (0, y + lip + rise, 0), [(-h, y + lip, h), (h, y + lip, h), (h, y + lip, -h), (-h, y + lip, -h)]
    for k in range(4):
        m.poly([c[k], c[(k + 1) % 4], top], colour, mat)


def block(m, half, y0, y1, colour, mat, param=0.5, bevel=0.0, skip="-y"):
    m.box((-half, y0, -half), (half, y1, half), colour, mat, param, bevel, skip)


def wall(m, x0, x1, y0, y1, half, colour, mat, param=0.5, bevel=0.0, skip="-x+x-y"):
    m.box((x0, y0, -half), (x1, y1, half), colour, mat, param, bevel, skip)


# --- Posts, each round x = 0.
def post_brick(m, far=False, colour=0xCDC5B0, base=CEMENT):
    """Pale sand-lime brick on a cement foot, under a cast pyramid."""
    if far:
        block(m, 0.18, DOWN, 1.33, colour, BRICKWORK, POST)
        return pyramid(m, 0.18, 1.33, 0.13, SLAB, over=0.045, lip=0.06)
    block(m, 0.2, DOWN, 0.32, base, STONE, bevel=0.012)
    block(m, 0.18, 0.32, 1.33, colour, BRICKWORK, POST, 0.006)
    m.box((-0.2, 1.255, -0.2), (0.2, 1.33, 0.2), colour, BRICKWORK, RUN, 0.006)
    pyramid(m, 0.18, 1.33, 0.13, SLAB, over=0.055, lip=0.055)


def post_clinker(m, far=False, colour=0x5F5049):
    """Hard-burnt clinker from the ground up, capped with a course on edge that oversails."""
    if far:
        block(m, 0.19, DOWN, 1.47, colour, BRICKWORK, POST + 0.4)
        return
    block(m, 0.19, DOWN, 1.35, colour, BRICKWORK, POST + 0.4, 0.005)
    m.box((-0.215, 1.35, -0.215), (0.215, 1.39, 0.215), colour, BRICKWORK, RUN + 0.4, 0.005)
    n = 6 if kit.detail == 1 else 3
    for k in range(n):  # bricks on edge
        w = 0.45 / n
        x = -0.225 + w * k
        m.box((x + 0.004, 1.39, -0.225), (x + w - 0.004, 1.47, 0.225), shade(colour, (1.0, 0.85, 1.1)[k % 3]), GRANITE, bevel=0.007, skip="-y")
    m.box((-0.215, 1.385, -0.215), (0.215, 1.46, 0.215), 0x8E887B, STONE, skip="-y")


def post_slim(m, far=False, high=1.42):
    """Cast on the ground outside the workshop: a square concrete post with a weathered top."""
    if far:
        return block(m, 0.075, DOWN, high, CEMENT, STONE)
    e, h = 0.016, 0.075
    foot = [(-h + e, h), (h - e, h), (h, h - e), (h, -h + e), (h - e, -h), (-h + e, -h), (-h, -h + e), (-h, h - e)]
    loop = lambda y, k: [(x * k, y, z * k) for x, z in foot]
    m.loft([loop(DOWN, 1), loop(high - 0.05, 1), loop(high, 0.45)], CEMENT, STONE, sharp=0.3)


def post_plaster(m, far=False, colour=0xCFC4A8):
    """Of the grander villas: rendered, with a base, a moulded head and a bun on it."""
    if far:
        block(m, 0.23, DOWN, 1.86, colour, STONE)
        return pyramid(m, 0.23, 1.86, 0.2, SLAB, over=0.06, lip=0.08)
    block(m, 0.265, DOWN, 0.5, 0x9A9282, STONE, bevel=0.014)
    block(m, 0.23, 0.5, 1.78, colour, STONE, bevel=0.012)
    for x in (-1, 1):  # sunk panels, front and back
        z = 0.2305 * x
        for a, b, c, d in ((-0.15, 0.62, 0.15, 0.635), (-0.15, 1.625, 0.15, 1.64), (-0.15, 0.62, -0.135, 1.64), (0.135, 0.62, 0.15, 1.64)):
            m.box((a, b, z - 0.006), (c, d, z + 0.006), shade(colour, 0.93), STONE)
    m.box((-0.25, 1.74, -0.25), (0.25, 1.79, 0.25), colour, STONE, bevel=0.018)
    m.box((-0.285, 1.79, -0.285), (0.285, 1.86, 0.285), SLAB, STONE, bevel=0.014)
    m.box((-0.2, 1.86, -0.2), (0.2, 1.90, 0.2), SLAB, STONE, bevel=0.012, skip="-y")
    m.move((0, 1.90, 0)).lathe([(0.12, 0), (0.095, 0.02), (0.14, 0.045), (0.165, 0.10), (0.14, 0.16), (0.07, 0.195), (0.0, 0.205)], SLAB, 24, STONE, sharp=1.1)
    m.move()


def post_stone(m, far=False, colour=0xB3AA94):
    """Prague marlstone laid in rough courses, under a flat slab."""
    block(m, 0.22, DOWN, 1.32, colour, RUBBLE, bevel=0.012)
    m.box((-0.265, 1.32, -0.265), (0.265, 1.40, 0.265), SLAB, STONE, bevel=0.012, skip="" if not far else "-y")
    if not far:
        pyramid(m, 0.235, 1.40, 0.05, SLAB, lip=0.012)


def post_tube(m, far=False):
    if far:
        return block(m, 0.028, DOWN, 1.42, STEEL, PAINT)
    m.move((0, 0, 0)).lathe([(0.03, DOWN), (0.03, 1.40), (0.034, 1.40), (0.034, 1.425), (0.02, 1.445), (0, 1.45)], STEEL, 14, RUSTY, 0.72)
    m.move()


def post_bars(m, far=False):
    """Smooth yellow facing brick under a thin cast slab."""
    block(m, 0.19, DOWN, 1.5, YELLOW, BRICKWORK, POST + 0.4, 0.005 if not far else 0)
    m.box((-0.225, 1.5, -0.225), (0.225, 1.565, 0.225), SLAB, STONE, bevel=0.01)


# --- What fills a bay.
def laths(m, x0, x1, y0, y1, wide=0.048, gap=0.052, z=0.032, thick=0.022, far=False, seed=3, tops=None, back=True):
    """Upright planed laths nailed to the street side of two rails."""
    r = random.Random(seed)
    n = max(1, round((x1 - x0 + gap) / (wide + gap)))
    step = (x1 - x0 + gap) / n
    for k in range(n):
        a = x0 + step * k
        b = a + step - gap
        top = y1 if tops is None else tops((k + 0.5) / n)
        if far:
            m.poly([(a, y0, z), (b, y0, z), (b, top, z), (a, top, z)], 0xFFFFFF, PAINTED, 0.5)
            m.poly([(b, y0, z), (a, y0, z), (a, top, z), (b, top, z)], 0xFFFFFF, PAINTED, 0.5)
            continue
        slip, lean = r.uniform(-0.003, 0.003), r.uniform(-0.003, 0.003)
        if r.random() < 0.03 and kit.detail == 1:
            lean *= 5
        m.move((a, 0, 0), rot("z", lean))
        m.box((0, y0 + slip, z - thick / 2), (b - a, top + slip, z + thick / 2), 0xFFFFFF, PAINTED, 0.5, 0.004)
        if kit.detail == 1:
            for y in (y0 + 0.09, y1 - 0.09):  # rusty nail heads
                c = ((b - a) / 2 + r.uniform(-0.006, 0.006), y + r.uniform(-0.008, 0.008), z + thick / 2 + 0.0008)
                m.poly([(c[0] + 0.0045 * math.cos(q * 1.0472), c[1] + 0.0045 * math.sin(q * 1.0472), c[2]) for q in range(6)], 0x5A3524, PAINT, 0.9)
        m.move()


def rails(m, x0, x1, ys, far=False, wide=0.045, tall=0.075, z=0.0):
    for y in ys:
        m.box((x0, y - tall / 2, z - wide / 2), (x1, y + tall / 2, z + wide / 2 - 0.002), 0xFFFFFF, PAINTED, 0.8, 0.005, "-x+x")


def cover(m, x0, x1, y, far=False, half=0.05):
    """The top board, sloped to shed the rain."""
    p = [(half, y), (half, y + 0.022), (-half, y + 0.038), (-half, y)]
    q = lambda x: [(x, b, a) for a, b in p]
    A, B = q(x0), q(x1)
    for k in range(4):
        j = (k + 1) % 4
        m.poly([A[k], B[k], B[j], A[j]], 0xFFFFFF, PAINTED, 0.8)
    if not far:
        m.poly(A[::-1], 0xFFFFFF, PAINTED, 0.8), m.poly(B, 0xFFFFFF, PAINTED, 0.8)


def tiles(m, x0, x1, y, half, far=False):
    """A plinth's sloping course of fired tiles, falling to the street."""
    clay = 0x6A4B41
    lo, hi = y, y + 0.105
    if far:
        m.poly([(x0, lo, half + 0.03), (x1, lo, half + 0.03), (x1, hi, -half - 0.02), (x0, hi, -half - 0.02)], clay, GRANITE, 0.6)
        m.poly([(x1, y - 0.03, -half - 0.02), (x0, y - 0.03, -half - 0.02), (x0, hi, -half - 0.02), (x1, hi, -half - 0.02)], CEMENT, STONE)
        return
    n = 12 if kit.detail == 1 else 6
    r = random.Random(8)
    w = (x1 - x0) / n
    for k in range(n):
        a, b = x0 + w * k + 0.003, x0 + w * (k + 1) - 0.003
        d = r.uniform(-0.003, 0.003)
        c = shade(clay, r.choice((0.82, 0.95, 1.0, 1.0, 1.12)))
        f, g = half + 0.035, -half - 0.025
        P = lambda x, y, z: (x, y + d, z)
        top = [P(a, lo + 0.012, f), P(b, lo + 0.012, f), P(b, hi + 0.012, g), P(a, hi + 0.012, g)]
        m.poly(top, c, GRANITE, 0.6)
        m.poly([P(a, lo - 0.01, f), P(b, lo - 0.01, f), top[1], top[0]], shade(c, 0.9), GRANITE, 0.6)
        m.poly([P(a, lo - 0.01, f), top[0], top[3], P(a, hi - 0.01, g)], shade(c, 0.8), GRANITE, 0.6)
        m.poly([P(b, hi - 0.01, g), top[2], top[1], P(b, lo - 0.01, f)], shade(c, 0.8), GRANITE, 0.6)
        m.poly([P(b, hi - 0.01, g), P(a, hi - 0.01, g), top[3], top[2]], c, GRANITE, 0.6)
    # Mortar under and between them.
    m.poly([(x0, lo + 0.004, half + 0.02), (x1, lo + 0.004, half + 0.02), (x1, hi + 0.004, -half - 0.01), (x0, hi + 0.004, -half - 0.01)], 0x8E887B, STONE)
    m.poly([(x1, y - 0.02, -half - 0.01), (x0, y - 0.02, -half - 0.01), (x0, hi, -half - 0.01), (x1, hi, -half - 0.01)], CEMENT, STONE)


def foot(m, seed, far, half):
    """What the broom misses along the foot of the plinth."""
    if far or kit.detail < 1:
        return
    r = random.Random(seed)
    weeds(m, seed, [(r.uniform(0.35, 2.3), half + 0.02) for _ in range(3)])


def bay_brick(m, far=False):
    """Orechovka: white-painted laths between posts of pale brick, on a tiled plinth."""
    post_brick(m, far)
    a, b = 0.18, BAY - 0.18
    wall(m, a, b, DOWN, 0.36, 0.14, CEMENT, STONE, skip="-x+x-y+y")
    tiles(m, a, b, 0.36, 0.14, far)
    laths(m, a + 0.03, b - 0.03, 0.51, 1.20, far=far)
    if far:
        rails(m, a, b, (0.62, 1.10), far)
    else:
        rails(m, a, b, (0.60, 1.11), far)
        for x in (0.95, 1.65):  # iron stays let into the plinth
            m.box((x - 0.012, 0.42, -0.035), (x + 0.012, 1.15, -0.025), 0x3A3632, RUSTY, 0.8, skip="-y")
    cover(m, a, b, 1.20, far)
    foot(m, 11, far, 0.14)


def bay_clinker(m, far=False):
    """Cukrovarnicka: a framed field of laths between brown clinker posts, clinker plinth."""
    post_clinker(m, far)
    a, b, c = 0.19, BAY - 0.19, 0x5F5049
    wall(m, a, b, DOWN, 0.43 if far else 0.36, 0.15, c, BRICKWORK, RUN + 0.4)
    if not far:
        n = 28 if kit.detail == 1 else 9
        w = (b - a) / n
        r = random.Random(4)
        m.box((a, 0.355, -0.15), (b, 0.425, 0.15), 0x8E887B, STONE, skip="-x+x-y")
        for k in range(n):  # the coping: bricks on edge
            m.box((a + w * k + 0.004, 0.36, -0.165), (a + w * (k + 1) - 0.004, 0.434, 0.165), shade(c, r.choice((0.78, 0.92, 1.0, 1.08, 1.2))), GRANITE, bevel=0.006, skip="-y")
    rails(m, a, b, (0.52, 1.24), far, 0.06, 0.08, -0.01)
    laths(m, a + 0.05, b - 0.05, 0.545, 1.215, 0.042, 0.040, 0.012, 0.024, far, 5)
    if not far:
        for x in (a, b - 0.05):  # the frame's stiles
            m.box((x, 0.48, -0.04), (x + 0.05, 1.28, 0.02), 0xFFFFFF, PAINTED, 0.5, 0.005)
        m.box((BAY / 2 - 0.02, 0.43, -0.05), (BAY / 2 + 0.02, 1.2, -0.035), 0x3A3632, RUSTY, 0.8, skip="-y")
    cover(m, a, b, 1.28, far, 0.06)
    foot(m, 12, far, 0.15)


def bay_slim(m, far=False):
    """Pod Vyhlidkou: dark laths close together between slim concrete posts."""
    post_slim(m, far)
    a, b = 0.075, BAY - 0.075
    wall(m, a, b, DOWN, 0.24, 0.055, CEMENT, STONE, bevel=0.008)
    rails(m, a, b, (0.46, 1.16), far, 0.05, 0.08, -0.012)
    laths(m, a + 0.012, b - 0.012, 0.285, 1.30, 0.045, 0.038, 0.026, 0.02, far, 7)
    cover(m, a, b, 1.30, far, 0.045)
    foot(m, 13, far, 0.055)


def rod(m, a, b, half, colour=IRON, mat=RUSTY, param=0.62, far=False, skip=""):
    """A square bar, upright or level."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    e = np.array([0 if abs(b[k] - a[k]) > 1e-6 else half for k in range(3)])
    m.box(a - e, b + e, colour, mat, param, skip=skip)


def bay_bars(m, far=False):
    """Of the thirties: square bars in a flat frame over a high wall of yellow brick."""
    c = YELLOW
    post_bars(m, far)
    a, b = 0.19, BAY - 0.19
    wall(m, a, b, DOWN, 0.62, 0.16, c, BRICKWORK, RUN + 0.4)
    wall(m, a, b, 0.62, 0.675, 0.19, SLAB, STONE, bevel=0.01, skip="-x+x")
    x0, x1, y0, y1 = a + 0.04, b - 0.04, 0.75, 1.42
    n = 17
    for k in range(n):
        x = x0 + (x1 - x0) * (k + 0.5) / n
        if far:
            for s in (1, -1):
                q = [(x - 0.008, y0, 0), (x + 0.008, y0, 0), (x + 0.008, y1, 0), (x - 0.008, y1, 0)]
                m.poly(q[::s], STEEL, PAINT, 0.6)
        else:
            rod(m, (x, y0, 0), (x, y1, 0), 0.007, STEEL, skip="+y-y")
    for y in (y0, y1):
        m.box((x0, y - 0.005, -0.02), (x1, y + 0.005, 0.02), STEEL, RUSTY, 0.7, skip="" if not far else "-x+x")
    for x in (x0, x1):
        m.box((x - 0.005, y0, -0.02), (x + 0.005, y1, 0.02), STEEL, RUSTY, 0.7)
    if not far:
        for x, s in ((x0, -1), (x1, 1)):  # lugs leaded into the posts
            for y in (0.88, 1.29):
                m.box((x, y - 0.012, -0.012), (x + s * 0.045, y + 0.012, 0.012), STEEL, RUSTY, 0.85)
        for x in (0.95, 1.65):
            rod(m, (x, 0.67, 0), (x, 0.75, 0), 0.009, STEEL, param=0.85)
    foot(m, 14, far, 0.16)


def spear(m, x, y, z=0.0, size=1.0, colour=IRON):
    m.move((x, y, z)).lathe([(0.007, 0), (0.013 * size, 0.012), (0.007, 0.024), (0.019 * size, 0.05), (0.010 * size, 0.085), (0.0, 0.13 * size)], colour, 6, RUSTY, 0.62)
    m.move()


def scroll(m, x, y, high, flip=1, z=0.0, colour=IRON):
    """An upright S of flat iron, both ends curled in."""
    n = 26 if kit.detail == 1 else 8
    p, pts = np.zeros(2), [np.zeros(2)]
    for k in range(n):  # the bend grows towards the ends
        t = (k + 0.5) / n * 2 - 1
        a = 5.6 * abs(t) ** 2.6
        p = p + np.array((math.sin(a), math.cos(a))) / n
        pts.append(p)
    pts = np.array(pts)
    pts -= (pts[0] + pts[-1]) / 2
    pts *= high / (pts[:, 1].max() - pts[:, 1].min())
    m.tube([(x + flip * q[0], y + q[1], z) for q in pts], 0.0055, colour, 4, RUSTY, 0.62)


def ironwork(m, x0, x1, y0, y1, far, pitch=0.105, points=True):
    """Bars, every other one taller, through two rails, with a band of scrolls below."""
    n = max(3, 2 * round((x1 - x0) / pitch / 2) + 1)
    at = lambda k: x0 + (x1 - x0) * (k + 0.5) / n
    band = y0 + 0.27
    for k in range(n):
        x, tall = at(k), k % 2 == 0
        top = y1 + (0.10 if tall else -0.02)
        low = y0 if tall else band
        if far:
            for s in (1, -1):
                q = [(x - 0.009, low, 0), (x + 0.009, low, 0), (x + 0.004, top + 0.09, 0), (x - 0.004, top + 0.09, 0)]
                m.poly(q[::s], IRON, PAINT, 0.6)
        else:
            rod(m, (x, low, 0), (x, top, 0), 0.0075, skip="-y")
            if points:
                spear(m, x, top, size=1.0 if tall else 0.85)
            if kit.detail == 1:
                m.box((x - 0.013, y1 - 0.075, -0.013), (x + 0.013, y1 - 0.055, 0.013), IRON, RUSTY, 0.6)  # collars
    for y in (y0 + 0.03, band, y1 - 0.09):
        m.box((x0 - 0.05, y - 0.011, -0.011 if not far else -0.006), (x1 + 0.05, y + 0.011, 0.011 if not far else 0.006), IRON, RUSTY, 0.66, skip="-x+x")
    if not far:
        for k in range(1, n, 2):
            scroll(m, at(k), (y0 + 0.03 + band) / 2, 0.21, 1 if k % 4 == 1 else -1)


def bay_iron(m, far=False):
    """Bubenec: wrought iron with leaf points between rendered posts, on a rendered wall."""
    post_plaster(m, far)
    a, b = 0.23, BAY - 0.23
    wall(m, a, b, DOWN, 0.5, 0.17, 0xC4B99E, STONE)
    wall(m, a, b, 0.5, 0.57, 0.205, SLAB, STONE, bevel=0.014, skip="-x+x")
    ironwork(m, a + 0.05, b - 0.05, 0.63, 1.58, far)
    if not far:
        for x in (0.9, 1.7):
            rod(m, (x, 0.56, 0), (x, 0.66, 0), 0.01, param=0.85)
    foot(m, 15, far, 0.17)


def bay_stone(m, far=False):
    """Marlstone rubble with pale laths, their tops cut in a shallow sag between the posts."""
    post_stone(m, far)
    a, b = 0.22, BAY - 0.22
    wall(m, a, b, DOWN, 0.50, 0.17, 0xB3AA94, RUBBLE)
    wall(m, a, b, 0.50, 0.565, 0.20, SLAB, STONE, bevel=0.012, skip="-x+x")
    sag = lambda t: 1.17 + 0.10 * (2 * t - 1) ** 2
    laths(m, a + 0.03, b - 0.03, 0.615, 1.2, 0.07, 0.045, 0.034, 0.022, far, 9, sag)
    rails(m, a, b, (0.70, 1.06), far)
    foot(m, 16, far, 0.17)


def weave(m, x0, x1, y0, y1, pitch, wide, colour=0x7A827C, z=0.0):
    """Woven diamond wire: each wire a ribbon, seen from both sides."""
    w, h = x1 - x0, y1 - y0
    n = round((w + h) / pitch)
    for way in (0, 1):
        for k in range(1, n):
            s = (w + h) * k / n
            p, q = (min(s, w), max(0, s - w)), (max(0, s - h), min(s, h))
            if way:
                p, q = (w - p[0], p[1]), (w - q[0], q[1])
            d = np.array((q[0] - p[0], q[1] - p[1]))
            L = np.linalg.norm(d)
            if L < 0.02:
                continue
            u = np.array((-d[1], d[0])) / L * wide / 2
            P = [(x0 + e[0] + f * u[0], y0 + e[1] + f * u[1], z + 0.0015 * (1 if way else -1)) for e, f in ((p, 1), (p, -1), (q, -1), (q, 1))]
            nz = np.cross(np.subtract(P[1], P[0]), np.subtract(P[2], P[0]))[2]
            P = P if nz > 0 else P[::-1]
            m.poly(P, colour, METAL, 0.5), m.poly(P[::-1], colour, METAL, 0.5)


def frame(m, x0, x1, y0, y1, colour, far=False, size=0.03, z=0.0):
    t = 0.004 if not far else size / 2
    for y, s in ((y0, 1), (y1, -1)):
        m.box((x0, y, z - size / 2), (x1, y + s * t, z + size / 2), colour, RUSTY, 0.72, skip="-x+x" if far else "")
        if not far:
            m.box((x0, y, z + size / 2 - t), (x1, y + s * size, z + size / 2), colour, RUSTY, 0.72)
    for x, s in ((x0, 1), (x1, -1)):
        m.box((x, y0, z - size / 2), (x + s * t, y1, z + size / 2), colour, RUSTY, 0.72, skip="-y+y")
        if not far:
            m.box((x, y0, z + size / 2 - t), (x + s * size, y1, z + size / 2), colour, RUSTY, 0.72)


def bay_mesh(m, far=False):
    """Baba: steel tube and woven wire over a low concrete kerb, all lightness."""
    post_tube(m, far)
    a, b = 0.03, BAY - 0.03
    wall(m, a - 0.03, b + 0.03, DOWN, 0.28, 0.06, CEMENT, STONE, bevel=0.01, skip="-x+x-y")
    x0, x1, y0, y1 = a + 0.025, b - 0.025, 0.34, 1.34
    frame(m, x0, x1, y0, y1, STEEL, far)
    pitch, wide = (0.24, 0.007) if far else (0.062, 0.0032) if kit.detail == 1 else (0.124, 0.0050)
    weave(m, x0 + 0.004, x1 - 0.004, y0 + 0.004, y1 - 0.004, pitch, wide, z=-0.008)
    if not far:
        for x, s in ((x0, -1), (x1, 1)):
            for y in (0.5, 1.18):
                m.box((x, y - 0.014, -0.004), (x + s * 0.03, y + 0.014, 0.004), STEEL, RUSTY, 0.85)
    foot(m, 17, far, 0.06)


# --- The later suburbs: what stood in place of these from the 1960s on.
ENAMEL = -0.34  # steel in one of the fence paints, by the design (material 12 in props.wgsl)
GRIT, SPLIT = 0x9C9484, 0xB3A48A


def tube(m, a, b, half, far=False, skip=""):
    a, b = np.asarray(a, float), np.asarray(b, float)
    e = np.array([0 if abs(b[k] - a[k]) > 1e-6 else half for k in range(3)])
    m.box(a - e, b + e, 0xFFFFFF, RUSTY, ENAMEL, 0 if far else min(0.004, half * 0.3), skip)


def post_frame(m, far=False):
    """A square steel post with a welded lid."""
    tube(m, (0, DOWN, 0), (0, 1.50, 0), 0.035, far)
    if not far:
        m.box((-0.04, 1.50, -0.04), (0.04, 1.508, 0.04), 0xFFFFFF, RUSTY, ENAMEL)


def bar(m, a, b, wide, thick, z=0.0, far=False):
    """A flat bar at any slant in the panel's plane."""
    a, b = np.array((*a, z)), np.array((*b, z))
    u = (b - a) / np.linalg.norm(b - a)
    side, n = np.array((-u[1], u[0], 0)) * wide / 2, np.array((0, 0, thick / 2))
    P = [a - side, b - side, b + side, a + side]
    if np.cross(P[1] - P[0], P[2] - P[0])[2] < 0:
        P = P[::-1]
    m.poly([q + n for q in P], 0xFFFFFF, RUSTY, ENAMEL), m.poly([q - n for q in P[::-1]], 0xFFFFFF, RUSTY, ENAMEL)
    if not far:
        for i in (0, 1, 2, 3):
            q, r = P[i], P[(i + 1) % 4]
            m.poly([q - n, r - n, r + n, q + n], 0xFFFFFF, RUSTY, ENAMEL)


def bay_frame(m, far=False):
    """Welded at home or in a co-operative's workshop: a tube frame in three fields, upright flats
    and a lozenge in every field, over a wall in gritty render."""
    post_frame(m, far)
    wall(m, 0.0, BAY, DOWN, 0.46, 0.11, GRIT, STONE, 0.9)
    wall(m, 0.0, BAY, 0.46, 0.505, 0.14, CEMENT, STONE, bevel=0.01, skip="")
    x0, x1, y0, y1 = 0.075, BAY - 0.075, 0.585, 1.44
    for y in (y0, y1):
        tube(m, (x0, y, 0), (x1, y, 0), 0.0175, far, "-x+x")
    fields = [x0 + (x1 - x0) * k / 3 for k in range(4)]
    for x in fields:
        tube(m, (x, y0, 0), (x, y1, 0), 0.0175, far, "-y+y")
    ym = (y0 + y1) / 2
    for a, b in zip(fields, fields[1:]):
        c, w, h = (a + b) / 2, (b - a) / 2 - 0.02, (y1 - y0) / 2 - 0.02
        corners = [(c - w, ym), (c, ym + h), (c + w, ym), (c, ym - h)]
        for i in range(4):
            bar(m, corners[i], corners[(i + 1) % 4], 0.022, 0.006, 0.010, far)
        inner = [(c - w * 0.5, ym), (c, ym + h * 0.5), (c + w * 0.5, ym), (c, ym - h * 0.5)]
        for i in range(4):
            bar(m, inner[i], inner[(i + 1) % 4], 0.022, 0.006, 0.010, far)
        n = 7
        for k in range(1, n):
            x = a + (b - a) * k / n
            bar(m, (x, y0 + 0.017), (x, y1 - 0.017), 0.020, 0.005, 0.0, far)
        if not far:
            m.move((c, ym, 0.014), rot("x", math.pi / 2)).lathe([(0.045, 0), (0.045, 0.004), (0.012, 0.016), (0, 0.018)], 0xFFFFFF, 14, RUSTY, ENAMEL)
            m.move()
    if not far:
        for y in (0.72, 1.30):  # welded to the posts by short flats
            for x, s in ((x0, -1), (x1, 1)):
                m.box((x + s * 0.017, y - 0.015, -0.004), (x + s * 0.045, y + 0.015, 0.004), 0xFFFFFF, RUSTY, ENAMEL)
        r = random.Random(5)  # knocks at the slab's edge, where the grit has come off
        for _ in range(3):
            x = 0.3 + 2.0 * r.random()
            m.box((x, 0.30, 0.108), (x + 0.10 + 0.1 * r.random(), 0.34 + 0.05 * r.random(), 0.1115), 0x7C766B, STONE, 0.95)
    foot(m, 23, far, 0.11)


def split_face(m, x0, x1, y0, y1, z, face, tone, seed):
    """One face of a block split off by a blade: rough, with a chipped edge."""
    r, n, k = random.Random(seed), 5 if kit.detail == 1 else 2, 4 if kit.detail == 1 else 2
    rows = []
    for j in range(k + 1):
        row = []
        for i in range(n + 1):
            edge = i in (0, n) or j in (0, k)
            d = -0.007 if edge else 0.016 * r.random() - 0.001
            u = x0 + (x1 - x0) * i / n + (0 if i in (0, n) else (r.random() - 0.5) * 0.02)
            v = y0 + (y1 - y0) * j / k + (0 if j in (0, k) else (r.random() - 0.5) * 0.014)
            row.append(face(u, v, z + d))
        rows.append(row)
    m.grid(rows, tone, STONE, 0.92, sharp=0.35)


def split_blocks(m, x0, x1, y0, y1, half, seed, ends, far):
    """A wall or a post of split blocks, 39 by 19 cm, their joints a finger wide and set back."""
    if far:
        return m.box((x0, y0, -half), (x1, y1, half), SPLIT, STONE, 0.9, skip="-y" if ends else "-x+x-y")
    j = half - 0.012
    m.box((x0 + (0.012 if ends else 0), y0, -j), (x1 - (0.012 if ends else 0), y1, j), 0x8E8474, STONE, 0.95, skip="-y" if ends else "-x+x-y")
    r = random.Random(seed)
    courses = round((y1 - max(y0, -0.2)) / 0.2)
    for c in range(courses):
        top = y1 - 0.2 * c
        shift = 0.195 if c % 2 and not ends else 0
        n = max(1, round((x1 - x0) / 0.4))
        w = (x1 - x0) / n
        cuts = [x0 + w * k + shift * w / 0.4 for k in range(-1, n + 2)]
        for a, b in zip(cuts, cuts[1:]):
            a, b = max(a, x0) + 0.005, min(b, x1) - 0.005
            if b - a < 0.03:
                continue
            tone = shade(SPLIT, 0.80 + 0.36 * r.random())
            for s in (1, -1):
                split_face(m, a, b, top - 0.195, top - 0.005, half, (lambda u, v, d: (u, v, d)) if s > 0 else (lambda u, v, d, m_=a + b: (m_ - u, v, -d)), tone, r.random())
        if ends:
            for s in (1, -1):
                split_face(m, -half + 0.005, half - 0.005, top - 0.195, top - 0.005, half, lambda u, v, d, s=s: (s * d, v, -s * u), shade(SPLIT, 0.80 + 0.36 * r.random()), r.random())


def post_block(m, far=False):
    """Split concrete blocks under a cast cap, as the builders' merchants have sold them since the
    nineties."""
    if far:
        m.box((-0.195, DOWN, -0.195), (0.195, 1.60, 0.195), SPLIT, STONE, 0.9, skip="-y")
        return pyramid(m, 0.195, 1.60, 0.07, SLAB, over=0.03, lip=0.05)
    m.box((-0.18, DOWN, -0.18), (0.18, -0.2, 0.18), 0x8E8474, STONE, 0.95, skip="-y")
    split_blocks(m, -0.195, 0.195, -0.2, 1.60, 0.195, 31, True, far)
    pyramid(m, 0.195, 1.60, 0.07, SLAB, over=0.035, lip=0.05)


def bay_block(m, far=False):
    """Two courses of split blocks and five stained planks, level, with rounded edges."""
    post_block(m, far)
    a, b = 0.18, BAY - 0.18
    split_blocks(m, a, b, -0.2 if not far else DOWN, 0.40, 0.095, 37, False, far)
    if not far:
        m.box((a, DOWN, -0.085), (b, -0.2, 0.085), 0x8E8474, STONE, 0.95, skip="-x+x-y")
    wall(m, a, b, 0.40, 0.445, 0.125, SLAB, STONE, bevel=0.01, skip="-x+x")
    r = random.Random(8)
    for k in range(5):
        y = 0.505 + 0.202 * k
        lift = (r.random() - 0.5) * 0.008
        m.box((a + 0.012, y + lift, 0.012), (b - 0.012, y + 0.165 + lift, 0.036), 0xFFFFFF, PAINTED, 0.8, 0 if far else 0.007, "" if not far else "-x+x")
        if not far:
            for x in (0.42, BAY / 2, BAY - 0.42):  # coach bolts to the uprights behind
                for dy in (0.045, 0.12):
                    m.move((x, y + dy + lift, 0.036), rot("x", math.pi / 2)).lathe([(0.0085, 0), (0.007, 0.004), (0, 0.0055)], 0x8D918F, 9, METAL, 0.45)
            m.move()
    for x in (0.42, BAY / 2, BAY - 0.42):
        m.box((x - 0.02, 0.445, -0.028), (x + 0.02, 1.47, 0.012), 0x6C7170, RUSTY, 0.6, skip="-y")
    foot(m, 24, far, 0.095)


def leaf_of_planks(m, w, y0, y1, way, far):
    """A steel frame with level planks, for the block posts."""
    lo, hi = sorted((0.0, w * way))
    for x in (lo + 0.02, hi - 0.02):
        m.box((x - 0.02, y0, -0.028), (x + 0.02, y1, 0.012), 0x6C7170, RUSTY, 0.6)
    n = round((y1 - y0) / 0.2)
    for k in range(n):
        y = y0 + (y1 - y0) * k / n + 0.015
        m.box((lo, y, 0.012), (hi, y + 0.165, 0.036), 0xFFFFFF, PAINTED, 0.8, 0 if far else 0.007)
    if not far:
        for y in (y0 + 0.2, y1 - 0.2):
            m.move((-way * 0.03, y - 0.04, 0)).lathe([(0.014, 0), (0.014, 0.09), (0, 0.095)], IRON, 8, RUSTY, 0.7)
            m.move()


def leaf_of_frame(m, w, y0, y1, way, far):
    """To match the welded panels: a pressed sheet below, flats and a lozenge above."""
    lo, hi = sorted((0.0, w * way))
    for x in (lo, hi):
        tube(m, (x, y0, 0), (x, y1, 0), 0.0175, far)
    mid = y0 + (y1 - y0) * 0.4
    for y in (y0 + 0.018, mid, y1 - 0.018):
        tube(m, (lo, y, 0), (hi, y, 0), 0.0175, far, "-x+x")
    m.box((lo + 0.017, y0 + 0.03, -0.003), (hi - 0.017, mid - 0.015, 0.003), 0xFFFFFF, RUSTY, ENAMEL)
    n = max(3, round(w / 0.13))
    for k in range(1, n):
        x = lo + (hi - lo) * k / n
        bar(m, (x, mid + 0.017), (x, y1 - 0.03), 0.020, 0.005, 0.0, far)
    c, ym, h, half = (lo + hi) / 2, (mid + y1) / 2, (y1 - mid) / 2 - 0.02, (hi - lo) / 2 - 0.02
    p = [(c - half, ym), (c, ym + h), (c + half, ym), (c, ym - h)]
    for i in range(4):
        bar(m, p[i], p[(i + 1) % 4], 0.022, 0.006, 0.010, far)
    if not far:
        for y in (y0 + 0.2, y1 - 0.2):
            m.move((-way * 0.03, y - 0.04, 0)).lathe([(0.014, 0), (0.014, 0.09), (0, 0.095)], IRON, 8, RUSTY, 0.8)
            m.move()


# --- Gates. The opening's middle is at 0; the leaves stand open into the garden.
def leaf_of_laths(m, w, y0, y1, way, far, seed):
    """From its hinges at x = 0 towards `way`, framed and braced."""
    x = lambda v: v * way
    lo, hi = sorted((x(0.0), x(w)))
    rails(m, lo, hi, (y0 + 0.12, y1 - 0.12), far, 0.04, 0.09, -0.012)
    laths(m, lo + 0.004, hi - 0.004, y0, y1, 0.055, 0.045, 0.022, 0.022, far, seed)
    if far:
        return
    p, q = np.array((x(0.06), y0 + 0.17, -0.034)), np.array((x(w - 0.06), y1 - 0.17, -0.034))
    u = (q - p) / np.linalg.norm(q - p)
    side = np.array((-u[1], u[0], 0)) * 0.04
    P = [p - side, q - side, q + side, p + side]
    if np.cross(P[1] - P[0], P[2] - P[0])[2] > 0:
        P = P[::-1]
    m.poly(P, 0xFFFFFF, PAINTED, 0.8)
    for y in (y0 + 0.12, y1 - 0.12):  # strap hinges, and the pins in the post
        m.box((x(-0.03), y - 0.018, 0.034), (x(0.42), y + 0.018, 0.040), IRON, RUSTY, 0.75)
        m.move((x(-0.03), y - 0.03, 0.03)).lathe([(0.012, 0), (0.012, 0.07), (0, 0.075)], IRON, 8, RUSTY, 0.75)
        m.move()


def leaf_of_iron(m, w, y0, y1, way, far):
    """An iron leaf: a pressed sheet below, bars and a curl above."""
    lo, hi = sorted((0.0, w * way))
    size = 0.034
    for x in (lo, hi):
        m.box((x - size / 2 if x else -size / 2, y0, -size / 2), (x + size / 2, y1, size / 2), IRON, RUSTY, 0.68)
    mid = y0 + (y1 - y0) * 0.36
    for y in (y0 + 0.02, mid, y1 - 0.02):
        m.box((lo, y - 0.017, -size / 2), (hi, y + 0.017, size / 2), IRON, RUSTY, 0.68, skip="-x+x")
    n = max(1, round(w / 0.5))
    for k in range(n):  # sheets pressed to a low pyramid
        a, b = lo + (hi - lo) * k / n + 0.012, lo + (hi - lo) * (k + 1) / n - 0.012
        for z in (1, -1):
            c = [(a, y0 + 0.037, 0), (b, y0 + 0.037, 0), (b, mid - 0.017, 0), (a, mid - 0.017, 0)][::z]
            top = ((a + b) / 2, (y0 + mid) / 2, 0.03 * z)
            for i in range(4):
                m.poly([c[i], c[(i + 1) % 4], top], shade(IRON, 1.15), RUSTY, 0.7)
    bars = max(2, round(w / 0.12))
    for k in range(bars):
        x = lo + (hi - lo) * (k + 0.5) / bars
        if far:
            for s in (1, -1):
                m.poly([(x - 0.008, mid, 0), (x + 0.008, mid, 0), (x + 0.008, y1, 0), (x - 0.008, y1, 0)][::s], IRON, PAINT, 0.6)
        else:
            rod(m, (x, mid, 0), (x, y1, 0), 0.007)
            spear(m, x, y1, size=0.8)
            if k:
                scroll(m, x - (hi - lo) / bars / 2, (mid + y1) / 2, 0.30, 1 if k % 2 else -1)
    if not far:
        for y in (y0 + 0.2, y1 - 0.2):
            m.move((-way * 0.03, y - 0.04, 0)).lathe([(0.014, 0), (0.014, 0.09), (0, 0.095)], IRON, 8, RUSTY, 0.8)
            m.move()


def latch(m, x, y, way):
    """The lock's box with a lever on both sides."""
    m.box((x - 0.045, y - 0.06, -0.02), (x + 0.045, y + 0.06, 0.045), 0x2B2D2C, RUSTY, 0.7, 0.004)
    for z, s in ((0.045, 1), (-0.02, -1)):
        m.tube([(x, y + 0.02, z), (x, y + 0.02, z + s * 0.035), (x - way * 0.10, y + 0.02, z + s * 0.035)], 0.007, 0x9A8D6A, 6, METAL, 0.35)


def by_the_gate(m, x, far):
    """A letter box and the bell on the bay left of the gate, where the postman stands."""
    c = 0x37423C
    if far:
        return m.box((x - 0.15, 0.72, 0.045), (x + 0.15, 1.10, 0.15), c, PAINT, skip="-z")
    m.box((x - 0.15, 0.72, 0.045), (x + 0.15, 1.06, 0.15), c, RUSTY, 0.6, 0.006)
    m.poly([(x - 0.165, 1.055, 0.175), (x + 0.165, 1.055, 0.175), (x + 0.165, 1.10, 0.04), (x - 0.165, 1.10, 0.04)], shade(c, 1.1), RUSTY, 0.62)
    m.poly([(x - 0.165, 1.043, 0.175), (x + 0.165, 1.043, 0.175), (x + 0.165, 1.055, 0.175), (x - 0.165, 1.055, 0.175)], c, RUSTY, 0.62)
    m.box((x - 0.115, 0.985, 0.15), (x + 0.115, 1.012, 0.157), shade(c, 1.35), RUSTY, 0.6)  # the flap
    m.box((x - 0.05, 0.86, 0.15), (x + 0.05, 0.90, 0.152), 0xD8D4C6, PAPER)
    m.move((x + 0.09, 0.80, 0.15), rot("x", math.pi / 2)).lathe([(0.011, 0), (0.011, 0.006), (0, 0.007)], 0xA89B76, 10, METAL, 0.35)
    m.move()
    m.box((x + 0.21, 0.93, 0.045), (x + 0.28, 1.07, 0.075), 0xB8B2A2, PLASTIC, 0.4, 0.005)  # the bell
    m.move((x + 0.245, 0.965, 0.075), rot("x", math.pi / 2)).lathe([(0.012, 0), (0.012, 0.006), (0.0, 0.009)], 0x1C1D1E, 10, PLASTIC, 0.4)
    m.move()
    m.box((x + 0.222, 1.0, 0.075), (x + 0.268, 1.045, 0.0765), 0xE4E0D2, PAPER)


GATE, WICKET = 3.2, 1.35  # between the middles of the posts


def gate(m, kind, wide, far=False):
    """A pair of leaves for the car, or one for people."""
    half, inset = wide / 2, 0.24
    two = wide > 2
    w = half - inset - 0.01 if two else wide - 2 * inset - 0.02
    for way, angle in ((1, 1.50), (-1, 1.43)) if two else ((1, 1.12),):
        m.move()
        if kind == "iron":
            piece = lambda: leaf_of_iron(m, w, 0.07, 1.38, way, far)
        elif kind == "frame":
            piece = lambda: leaf_of_frame(m, w, 0.07, 1.44, way, far)
        elif kind == "planks":
            piece = lambda: leaf_of_planks(m, w, 0.07, 1.47, way, far)
        else:
            piece = lambda: leaf_of_laths(m, w, 0.08, 1.24, way, far, 21 + way)
        before = len(m.v)
        piece()
        if not far and way == 1:
            m.move(), latch(m, (w - 0.05) * way, 0.86, way)
        turn, off = rot("y", way * angle), np.array((-way * (half - inset), 0, -0.02))
        for row in m.v[before:]:
            row[:3], row[3:6] = turn @ np.array(row[:3]) + off, turn @ np.array(row[3:6])
    m.move()
    # The sill the leaves close on.
    m.box((-half + 0.1, DOWN, -0.09), (half - 0.1, 0.012, 0.09), 0x8D877A, STONE, bevel=0.006, skip="-y")
    if not two:
        by_the_gate(m, -half - 0.62, far)
