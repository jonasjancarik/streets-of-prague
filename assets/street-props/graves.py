"""Prague's cemeteries: graves of a hundred and fifty years, family tombs, the water point.

A grave lies along z with its headstone at the back and faces the path at +z, 1.35 m from the
next. Rows of four share one piece, with single graves for where a tree or a path leaves no
room for a row. Inscriptions are cut by the shader from street-ads/graves.py: which name a
plate shows depends on the piece, so one model gives many graves. Materials: 27 in props.wgsl.
"""
import math, random
import kit
from kit import *
import planting
from planting import clump, rooted, card, unit
from garden import shade

planting.SLOT |= {"wreath": 124, "mums": 125, "fir": 126, "leaves": 127}
GRAVE, GILT, WHITE, CUT, HEBREW = 27, 120, 121, 122, 123
PITCH = 1.35
BLACK, LABRADOR, GREY, PALE, RED, BROWN = 0x1D1E21, 0x2B3134, 0x86888A, 0xA5A6A3, 0x6B4038, 0x4A3A33
SANDSTONE, TERRAZZO, CONCRETE, MARBLE = 0x8B806B, 0x87847B, 0x8F8C84, 0xC4C2BA
IRON, SOIL, BRASS = 0x222527, 0x3D3228, 0xA98A4A
DEAD = (0.25, 0.25, 0.29)  # leaves that have lain since November
UP = np.array((0, 1.0, 0))


def outline(shape, w, h):
    """The front of a headstone from its lower left corner, anticlockwise."""
    a, b = [(-w, 0), (w, 0)], h
    if shape == "arch":
        n = 8 if kit.detail == 1 else 5
        return a + [(w * math.cos(math.pi * k / n), b - 0.55 * w + 0.55 * w * math.sin(math.pi * k / n)) for k in range(n + 1)]
    if shape == "gothic":
        return a + [(w, b - 0.9 * w), (0.72 * w, b - 0.45 * w), (0, b), (-0.72 * w, b - 0.45 * w), (-w, b - 0.9 * w)]
    if shape == "slant":
        return a + [(w, b * 0.80), (w * 0.55, b * 0.90), (-w * 0.2, b * 0.985), (-w, b)]
    if shape == "wave":
        return a + [(w, b * 0.90), (w * 0.6, b * 0.965), (w * 0.15, b), (-w * 0.35, b * 0.97), (-w * 0.7, b * 0.90), (-w, b * 0.86)]
    if shape == "gable":
        return a + [(w, b * 0.87), (0, b), (-w, b * 0.87)]
    if shape == "shoulder":
        return a + [(w, b * 0.84), (w * 0.74, b * 0.84), (w * 0.74, b * 0.90), (w * 0.40, b * 0.98), (0, b), (-w * 0.40, b * 0.98), (-w * 0.74, b * 0.90), (-w * 0.74, b * 0.84), (-w, b * 0.84)]
    return a + [(w, b), (-w, b)]


def lettered(m, line, plate, colour, param, z=lambda y: 0.0):
    """A face with its inscription let in: `line` runs round it anticlockwise and `plate` is
    (slot, part, x, y, width, worn). They share corners, so the baked shade runs through."""
    slot, part, px, py, w, worn = plate
    h = w / 1.25
    hole = [(px - w / 2, py - h / 2), (px + w / 2, py - h / 2), (px + w / 2, py + h / 2), (px - w / 2, py + h / 2)]
    turn = lambda q: math.atan2(q[1] - py, q[0] - px) % math.tau
    outer, inner = sorted(line, key=turn), sorted(hole, key=turn)
    P = lambda q: (q[0], q[1], z(q[1]))
    i = j = 0
    n, k = len(outer), len(inner)
    while i < n or j < k:
        a, b = outer[i % n], inner[j % k]
        nexta = turn(outer[i % n]) + math.tau * (i // n) if i < n else 99
        nextb = turn(inner[j % k]) + math.tau * (j // k) if j < k else 99
        before_a, before_b = outer[i - 1], inner[j - 1]
        if nexta < nextb:
            m.poly([P(before_a), P(a), P(before_b)], colour, GRAVE, param)
            i += 1
        else:
            m.poly([P(before_a), P(b), P(before_b)], colour, GRAVE, param)
            j += 1
    words(m, slot, part, px, py, None, w, colour, worn=worn, z_of=z)


def slab(m, line, z0, z1, colour, param, bevel=0.012, mat=GRAVE, y=0.0, x=0.0, back=True, plate=None):
    """An outline cut from stone between z0 and z1, its front arris taken off."""
    b = bevel if kit.detail == 1 else 0
    mid = np.mean(line, 0)
    top = max(q[1] for q in line)
    front = [(x + p[0] + math.copysign(min(b, abs(p[0] - mid[0])), mid[0] - p[0]), y + p[1] - (b if p[1] > 0.4 * top else 0), z1) for p in line]
    edge = [(x + p[0], y + p[1], z1 - b) for p in line]
    rear = [(x + p[0], y + p[1], z0) for p in line]
    if plate:
        lettered(m, [q[:2] for q in front], (*plate[:2], x + plate[2], y + plate[3], *plate[4:]), colour, param, lambda _: z1)
    else:
        m.poly(front, colour, mat, param)
    if back:
        m.poly(rear[::-1], colour, mat, param + 0.25 if param < 0.5 else param)
    n = len(line)
    for i in range(1, n):  # not the foot
        j = (i + 1) % n
        m.poly([rear[i], rear[j], edge[j], edge[i]], colour, mat, param)
        if b:
            m.poly([edge[i], edge[j], front[j], front[i]], colour, mat, param)


def words(m, slot, part, x, y, z, w, colour, lean=0.0, worn=False, z_of=None):
    """A plate of lettering, w wide, its middle at x, y on a face at z."""
    if colour in (PALE, GREY, MARBLE, RED) and slot == GILT:
        slot = WHITE  # painted, and dark on a light stone
    if kit.detail < 1 and w < 0.3 and not z_of:
        return
    h = w / 1.25
    u, v, e = part % 2 / 2, part // 2 / 2 - worn, 0.004
    low, high = (z_of(y - h / 2), z_of(y + h / 2)) if z_of else (z + 0.0016 + lean * h / 2, z + 0.0016 - lean * h / 2)
    m.sheet(slot, (x - w / 2, y - h / 2, low), (x + w / 2, y - h / 2, low), (x + w / 2, y + h / 2, high), (x - w / 2, y + h / 2, high), colour, (u + e, v + e, u + 0.5 - e, v + 0.5 - e))


def ivy(m, at, size, pictures, n, card_size, seed):
    """Ivy: a mat grown over a dome, with shoots hanging over the kerb; up a stone, a bush."""
    r = random.Random(seed)
    before = len(m.v)
    at, size = np.asarray(at, float), np.asarray(size, float)
    if size[1] > 0.32:
        clump(m, at, size, pictures, max(8, round(n * 0.40)), 0.30, seed)
    else:
        f = r.uniform(0, 6)
        dome = lambda x, z: size[1] * math.sqrt(max(0.0, 1 - 0.8 * (x / size[0]) ** 4 - 0.8 * (z / size[2]) ** 4)) * (0.85 + 0.15 * math.sin(7 * x + f) * math.cos(6 * z + f))
        big = 0.56
        across, along = max(2, round(1.5 * size[0] / big)), max(1, round(3.4 * size[2] / big))
        for i in range(across):
            for j in range(along):
                x = ((i + 0.5) / across - 0.5) * 2 * (size[0] - 0.16) + r.uniform(-0.05, 0.05)
                z = ((j + 0.5) / along - 0.5) * 2 * (size[2] - 0.18) + r.uniform(-0.05, 0.05)
                a, w = r.uniform(0, 6.3), big * r.uniform(0.9, 1.15)
                over = lambda u, v: dome(x + (u * math.cos(a) - v * math.sin(a)) * w / 2, z + (u * math.sin(a) + v * math.cos(a)) * w / 2) + 0.03 * math.sin(4 * u + j) * math.cos(3 * v + i)
                lying(m, "ivy", at[0] + x, at[1] + 0.01 * ((i + j) % 3), at[2] + z, w, w, a, over, 4, r.uniform(0.62, 0.90))
        for name, _ in pictures[1:]:
            clump(m, at, size * (0.7, 0.95, 0.8), [(name, 1)], max(4, round(n * 0.05)), 0.22, seed, core=False)
    tint(m, before, (0.85, 0.85, 0.85))


def tint(m, before, tone):
    for row in m.v[before:]:
        row[6:9] = [p * q for p, q in zip(row[6:9], tone)]


def lying(m, name, x, y, z, w, d, turn=0.0, rise=lambda u, v: 0.0, n=1, tone=1.0, part=1.0):
    """A picture from above, laid over what is there."""
    s = 2 * planting.SLOT[name]
    c, k = math.cos(turn), math.sin(turn)
    n = n if kit.detail == 1 else max(1, n // 2)
    P = lambda i, j: (lambda u, v: (x + u * w * c - v * d * k, y + rise(2 * u, 2 * v), z + u * w * k + v * d * c))(j / n - 0.5, 0.5 - i / n)
    for i in range(n):
        for j in range(n):
            q = [P(i, j), P(i, j + 1), P(i + 1, j + 1), P(i + 1, j)]
            m.poly(q, tone if isinstance(tone, tuple) else (tone,) * 3, normals=[UP] * 4, uv=[(s + part * (j + a) / n, 1 - part * (i + b) / n) for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))])


def litter(m, x, y, z, w, d, seed):
    """Fallen leaves blown into a loose drift within w by d."""
    r = random.Random(seed * 31 + w)
    n = max(3, round(w * d * 9)) if kit.detail == 1 else max(1, round(w * d * 3))
    for k in range(n):
        size = min(d, r.uniform(0.26, 0.42)) * (1 if kit.detail == 1 else 1.5)
        a, b = math.sqrt(r.random()) * r.choice((-1, 1)) * r.random(), r.uniform(-1, 1)
        before = len(m.v)
        lying(m, "leaves", x + a * (w - size) / 2, y + 0.002 * k, z + b * (d - size) / 2, size, size, r.uniform(0, 6), tone=tuple(q * r.uniform(0.75, 1.2) for q in DEAD), part=0.5)
        if r.random() < 0.5:  # the other half of the picture
            for row in m.v[before:]:
                row[-2] += 0.5


# --- what people bring

def candle(m, x, y, z, seed=0):
    """A grave light: red, white or yellow glass under a gilt lid. It shines after dark."""
    colour = (0xB4180F, 0xB4180F, 0xD8C9A0, 0xC9780F)[seed % 4]
    r, h = 0.034, 0.105 + 0.03 * (seed % 3)
    m.move((x, y, z))
    if kit.detail < 1:
        m.lathe([(r, 0), (r, h), (0, h + 0.03)], [colour, BRASS], 5, LAMP, 0.35)
        return m.move()
    m.lathe([(r * 0.95, 0), (r * 1.05, 0.004), (r * 1.05, 0.012), (r, 0.016)], BRASS, 12, METAL, 0.35)
    m.lathe([(r, 0.014), (r * 1.04, h * 0.45)], colour, 12, LAMP, 0.55, sharp=2)  # the flame sits low
    m.lathe([(r * 1.04, h * 0.45), (r * 1.02, h * 0.75)], colour, 12, LAMP, 0.28, sharp=2)
    m.lathe([(r * 1.02, h * 0.75), (r, h)], colour, 12, LAMP, 0.10, sharp=2)
    m.lathe([(r * 1.1, h - 0.004), (r * 1.1, h + 0.012), (r * 0.62, h + 0.032), (r * 0.5, h + 0.034), (r * 0.42, h + 0.050), (0, h + 0.054)], BRASS, 12, METAL, 0.35)
    m.move()


def lantern(m, x, y, z, turn=0.0):
    """The heavy sort in cast metal with a small door."""
    m.move((x, y, z), rot("y", turn))
    s = 10 if kit.detail == 1 else 5
    m.lathe([(0.062, 0), (0.062, 0.014), (0.046, 0.030), (0.046, 0.040)], 0x8D9193, s, METAL, 0.42)
    m.lathe([(0.043, 0.040), (0.045, 0.11), (0.043, 0.175)], 0xC8B48A, s, LAMP, 0.32, sharp=2)
    if kit.detail == 1:
        for k in range(4):
            a = math.tau * (k + 0.5) / 4
            m.tube([(0.047 * math.sin(a), 0.036, 0.047 * math.cos(a)), (0.047 * math.sin(a), 0.180, 0.047 * math.cos(a))], 0.0045, 0x8D9193, 5, METAL, 0.42)
    m.lathe([(0.058, 0.173), (0.058, 0.184), (0.034, 0.222), (0.020, 0.234), (0.024, 0.246), (0.010, 0.262), (0, 0.264)], 0x8D9193, s, METAL, 0.40)
    m.move()


def flowers(m, x, y, z, size, kind, seed):
    """Chrysanthemums in a pot, or a bunch in a vase of stone."""
    r = random.Random(seed)
    m.move((x, y, z))
    if kind == "pot":
        m.lathe([(0.055, 0), (0.078, 0.10), (0.086, 0.10), (0.086, 0.125), (0.0, 0.118)], r.choice((0x7A4630, 0x3B2B24, 0x6F7370)), 12, PLASTIC, 0.7)
        up = 0.10
    else:
        c = r.choice((BLACK, GREY, RED))
        m.lathe([(0.060, 0), (0.060, 0.02), (0.042, 0.05), (0.052, 0.17), (0.066, 0.20), (0.050, 0.20), (0.0, 0.19)], c, 12, GRAVE, 0.10)
        up = 0.17
    m.move()
    tone = r.choice(((1, 1, 1), (1.0, 0.80, 0.42), (0.86, 0.42, 0.62), (0.90, 0.34, 0.16), (1, 0.97, 0.9)))
    before = len(m.v)
    n = 3 if kit.detail == 1 else 2
    for k in range(n + 1):
        a = seed + math.pi * k / n
        right = np.array((math.cos(a), 0, math.sin(a))) * size / 2
        c = np.array((x, y + up, z))
        if k < n:
            rows = [(c - right, c + right), (c - right + UP * size * 0.92, c + right + UP * size * 0.92)]
            card(m, "mums", rows, [0.62, 1.0], [tuple(unit(UP * 0.8 + right * d * 4) for d in (-1, 1))] * 2)
        else:  # for whoever looks from above
            side = np.array((-right[2], 0, right[0]))
            q = [(c + side - right + UP * size * 0.50, c + side + right + UP * size * 0.50), (c - side - right + UP * size * 0.66, c - side + right + UP * size * 0.66)]
            card(m, "mums", q, [0.95, 0.95], [(UP, UP)] * 2, (0.10, 0.02, 0.90, 0.62))
    tint(m, before, tone)


def wreath(m, x, y, z, size, turn, lean=0.0):
    ring_ = lambda u, v: 0.06 * size / 0.45 * max(0.0, 1 - ((math.hypot(u, v) - 0.70) / 0.34) ** 2)
    lying(m, "wreath", x, y + 0.012, z, size * 0.96, size * 0.96, turn, lambda u, v: 0.0, 1, 0.5)
    lying(m, "wreath", x, y + 0.020, z, size, size, turn, ring_, 6)


def fir_cover(m, x, y, z, w, d, seed):
    """Fir branches over the bed for the winter."""
    r = random.Random(seed)
    m.box((x - w * 0.42, y - 0.02, z - d * 0.44), (x + w * 0.42, y + 0.022, z + d * 0.44), 0x1A2416, CLOTH, 0.95, skip="-y")
    f = [r.uniform(0, 6) for _ in range(3)]
    wavy = lambda k: lambda u, v: 0.018 * k + 0.018 * math.sin(3 * u + f[0]) * math.cos(4 * v + f[1]) - 0.03 * max(0, abs(u) - 0.75) - 0.03 * max(0, abs(v) - 0.8)
    for k in (0, 1) if kit.detail == 1 else (1,):
        lying(m, "fir", x + 0.02 * k, y + 0.030, z - 0.03 * k, w * 1.06, d * 1.02, 0.05 * (k * 2 - 1), wavy(k), 5, ((0.24, 0.30, 0.30), (0.50, 0.60, 0.58))[k], 0.62)


def bring(m, at, seed, y, z0, z1, w):
    """What lies on this grave today, between z0 and z1."""
    r = random.Random(seed * 7 + 3)
    x = lambda s: at + s * w * 0.32
    free = [(s, f) for s in (-1, 0, 1) for f in (0.12, 0.42)]
    r.shuffle(free)
    for i in range(r.choice((1, 2, 2, 3))):
        s, f = free.pop()
        candle(m, x(s) + r.uniform(-0.03, 0.03), y, z0 + (z1 - z0) * f, r.randrange(12))
    if r.random() < 0.45:
        s, f = free.pop()
        lantern(m, x(s), y, z0 + (z1 - z0) * f, r.uniform(0, 3))
    if r.random() < 0.75:
        s, f = free.pop()
        flowers(m, x(s), y, z0 + (z1 - z0) * f, r.uniform(0.26, 0.36), r.choice(("pot", "vase")), r.randrange(99))
    if r.random() < 0.55:
        wreath(m, at + r.uniform(-0.08, 0.08), y, z0 + (z1 - z0) * 0.76, r.uniform(0.38, 0.48), r.uniform(0, 6))


# --- the graves; x is the middle, all within 1.2 m across and z -1.15 to 1.15

def kerbs(m, x, w, z0, z1, h, wide, colour, param, far, front=True):
    b = 0 if far else 0.010
    for s in (-1, 1):
        lo, hi = sorted((x + s * w, x + s * (w - wide)))
        m.box((lo, -0.12, z0), (hi, h, z1), colour, GRAVE, param, bevel=b, skip="-y-z")
    if front:
        m.box((x - w + wide, -0.12, z1 - wide), (x + w - wide, h, z1), colour, GRAVE, param, bevel=b, skip="-y-x+x")


def plain(m, x, w, h, top, tall, colour, other, y=0.0):
    """Any grave from afar: the lying part and the standing part."""
    m.box((x - w, -0.12, -0.90 if tall else -1.15), (x + w, h, 1.15), other, GRAVE, 0.5, skip="-y-z")
    if tall:
        m.box((x - top, 0, -1.12), (x + top, tall, -0.94), colour, GRAVE, 0.3, skip="-y")


def modern(m, x, seed, far):
    """Polished granite of the last fifty years: frame, cover, plinth and headstone."""
    r = random.Random(seed)
    colour = r.choice((BLACK, BLACK, LABRADOR, GREY, PALE, RED))
    second = colour if r.random() < 0.6 else r.choice((GREY, BLACK, PALE))
    slot = GILT if r.random() < 0.65 else WHITE
    shape, w, h = r.choice(("straight", "slant", "wave", "arch", "straight")), r.uniform(0.38, 0.47), r.uniform(0.62, 0.82)
    if far:
        return plain(m, x, 0.5, 0.20, w, h + 0.24, colour, second)
    kerbs(m, x, 0.50, -1.10, 1.15, 0.17, 0.13, second, 0.10, far)
    m.box((x - 0.48, 0, -1.14), (x + 0.48, 0.25, -0.84), second, GRAVE, 0.10, bevel=0.010, skip="-y")
    slab(m, outline(shape, w, h), -1.09, -0.95, colour, 0.05, 0.012, y=0.25, x=x, plate=(slot, r.randrange(4), 0, h * 0.50, min(2 * w * 0.86, h * 0.72 * 1.25), False))
    half = r.random()
    z = -0.84
    if half < 0.55:  # a cover over the whole of it
        m.box((x - 0.455, 0.13, -0.82), (x + 0.455, 0.215, 1.11), colour, GRAVE, 0.07, bevel=0.012, skip="-y")
        bring(m, x, seed, 0.215, -0.72, 0.95, 0.9)
    elif half < 0.8:  # a bed in front, covered with fir for the winter
        m.box((x - 0.455, 0.13, -0.82), (x + 0.455, 0.215, -0.05), colour, GRAVE, 0.07, bevel=0.012, skip="-y")
        m.box((x - 0.40, 0, -0.06), (x + 0.40, 0.13, 1.03), SOIL, SAND, 0.9, skip="-y-x+x")
        fir_cover(m, x, 0.15, 0.49, 0.80, 1.06, seed)
        bring(m, x, seed, 0.215, -0.74, -0.10, 0.9)
    else:  # gravel
        m.box((x - 0.38, 0, -0.84), (x + 0.38, 0.12, 1.03), 0xB3AFA5, SAND, 0.9, skip="-y-x+x")
        bring(m, x, seed, 0.12, -0.66, 0.90, 0.72)


def pillar_stone(m, x, seed, far):
    """A thick plate leaning back on a short pillar, over a planted bed."""
    r = random.Random(seed)
    colour = r.choice((GREY, PALE, GREY))
    if far:
        return plain(m, x, 0.46, 0.10, 0.40, 0.82, colour, 0x39452B)
    kerbs(m, x, 0.48, -1.05, 1.12, 0.09, 0.07, TERRAZZO, 0.75, far)
    m.box((x - 0.17, 0, -1.02), (x + 0.17, 0.40, -0.86), colour, GRAVE, 0.45, bevel=0.008, skip="-y")
    m.box((x - 0.17, 0, -0.87), (x + 0.17, 0.10, -0.62), colour, GRAVE, 0.45, bevel=0.008, skip="-y")
    tilt = 0.10
    m.move((x, 0.36, -0.93), rot("x", -tilt))
    slab(m, outline("straight", 0.40, 0.56), -0.06, 0.06, colour, 0.40, 0.010, plate=(GILT, r.randrange(4), 0, 0.29, 0.62, True))
    m.move()
    m.box((x - 0.42, 0, -0.62), (x + 0.42, 0.06, 1.05), SOIL, SAND, 0.9, skip="-y-x+x")
    ivy(m, (x - 0.05, 0.02, 0.10), (0.44, 0.17, 0.62), [("ivy", 1)], 80, 0.132, seed)
    clump(m, (x + 0.10, 0.02, 0.72), (0.28, 0.15, 0.28), [("cushions", 1), ("lavender", 1)], 16, 0.20, seed + 1)
    candle(m, x - 0.27, 0.06, -0.55, seed)
    candle(m, x + 0.30, 0.06, -0.52, seed + 5)


def obelisk(m, x, seed, far):
    """A family of the old city: granite needle on steps, a black plate screwed to its foot."""
    r = random.Random(seed)
    colour = r.choice((GREY, 0x6F7274, LABRADOR))
    h = r.uniform(2.35, 2.95)
    if far:
        m.box((x - 0.52, -0.12, -0.55), (x + 0.52, 0.16, 1.15), TERRAZZO, GRAVE, 0.8, skip="-y-z")
        m.box((x - 0.33, 0, -1.15), (x + 0.33, 0.62, -0.55), colour, GRAVE, 0.5, skip="-y")
        a = [(x - 0.23, 0.62, -1.05), (x + 0.23, 0.62, -1.05), (x + 0.23, 0.62, -0.59), (x - 0.23, 0.62, -0.59)]
        top = (x, h, -0.84)
        for i in range(4):
            m.poly([a[(i + 1) % 4], a[i], top], colour, GRAVE, 0.4)
        return
    m.box((x - 0.43, -0.12, -1.18), (x + 0.43, 0.14, -0.42), colour, GRAVE, 0.72, bevel=0.015, skip="-y")
    m.box((x - 0.34, 0.14, -1.12), (x + 0.34, 0.66, -0.52), colour, GRAVE, 0.45, bevel=0.012, skip="-y")
    m.box((x - 0.37, 0.66, -1.15), (x + 0.37, 0.72, -0.49), colour, GRAVE, 0.45, bevel=0.022, skip="-y")
    m.box((x - 0.27, 0.72, -1.07), (x + 0.27, 0.96, -0.57), colour, GRAVE, 0.45, bevel=0.012, skip="-y")
    square = lambda e, y: [(x + e, y, -0.82 + e), (x + e, y, -0.82 - e), (x - e, y, -0.82 - e), (x - e, y, -0.82 + e)]
    slot = CUT if colour != LABRADOR else GILT
    foot, neck, tip = square(0.195, 0.96), square(0.120, h - 0.18), (x, h, -0.82)
    lean = (0.195 - 0.120) / (h - 1.14)
    for i in range(4):  # square() starts at the front right corner and goes round the back
        j = (i + 1) % 4
        m.poly([neck[i], neck[j], tip], colour, GRAVE, 0.40)
        if i < 3:
            m.poly([foot[i], foot[j], neck[j], neck[i]], colour, GRAVE, 0.40)
    lettered(m, [(q[0], q[1]) for q in (foot[3], foot[0], neck[0], neck[3])], (slot, r.randrange(2), x, 1.24, 0.29, False), colour, 0.40 if slot == CUT else 0.05, lambda y: -0.82 + 0.195 - lean * (y - 0.96))
    m.box((x - 0.29, 0.20, -0.52), (x + 0.29, 0.62, -0.495), BLACK, GRAVE, 0.05, bevel=0.004, skip="-z")
    words(m, WHITE, r.randrange(4), x, 0.41, -0.495, 0.48, BLACK)
    for sx in (-0.25, 0.25):
        for y in (0.235, 0.585):
            m.move((x + sx, y, -0.496), rot("x", math.pi / 2))
            m.lathe([(0.013, 0), (0.011, 0.007), (0, 0.009)], 0xB9BCBC, 8, METAL, 0.3)
            m.move()
    # The lid lies on a step, carved with a cross.
    m.box((x - 0.55, -0.12, -0.42), (x + 0.55, 0.10, 1.15), TERRAZZO, GRAVE, 0.85, bevel=0.018, skip="-y")
    rows = [[(x + 0.40 * math.cos(math.pi * k / 6) * 1.0, 0.10 + 0.14 + 0.055 * math.sin(math.pi * k / 6), z) for k in range(7)] for z in (-0.32, 1.02)]
    m.grid(rows[::-1], TERRAZZO, GRAVE, 0.8)
    m.box((x - 0.40, 0.10, -0.32), (x + 0.40, 0.24, 1.02), TERRAZZO, GRAVE, 0.8, skip="-y+y")
    m.poly([(px, py, 1.02) for px, py, _ in rows[1]], TERRAZZO, GRAVE, 0.8)
    m.box((x - 0.045, 0.27, -0.16), (x + 0.045, 0.312, 0.72), TERRAZZO, GRAVE, 0.75, bevel=0.012, skip="-y")
    m.box((x - 0.20, 0.27, 0.10), (x + 0.20, 0.308, 0.19), TERRAZZO, GRAVE, 0.75, bevel=0.012, skip="-y")
    litter(m, x + 0.1, 0.106, 0.85, 0.8, 0.5, 0.3)
    lantern(m, x - 0.24, 0.145, -0.46 - 0.02)
    rooted(m, "fern", (x + 0.50, 0.0, -0.55), 0.55, 0.45, seed, n=4, lean=0.5, tone=0.38)


def iron_cross(m, x, seed, far):
    """A cast cross on a rough block, its enamel plate, and ivy that has the rest."""
    r = random.Random(seed)
    if far:
        m.box((x - 0.24, 0, -1.10), (x + 0.24, 0.55, -0.74), GREY, GRAVE, 0.9, skip="-y")
        m.box((x - 0.035, 0.55, -0.95), (x + 0.035, 1.75, -0.89), IRON, METAL, 0.7, skip="-y")
        m.box((x - 0.30, 1.28, -0.95), (x + 0.30, 1.36, -0.89), IRON, METAL, 0.7)
        m.box((x - 0.42, -0.05, -0.65), (x + 0.42, 0.20, 1.05), 0x2A3A20, CLOTH, 0.95, skip="-y")
        return
    line = lambda e: [(x + dx * e, y, -0.92 + dz * e * 0.8) for dx, dz, y in ((1, 1, 0), (1, -1, 0), (-1, -1, 0), (-1, 1, 0))]
    jag = lambda e, y: [(a + r.uniform(-0.02, 0.02), y + r.uniform(-0.02, 0.02), c + r.uniform(-0.02, 0.02)) for a, _, c in line(e)]
    m.loft([jag(0.30, -0.05), jag(0.27, 0.22), jag(0.23, 0.46), jag(0.15, 0.58)], GREY, GRAVE, 0.95, 0.2)
    c = 0x24272A
    m.tube([(x, 0.50, -0.92), (x, 1.80, -0.92)], 0.027, c, 8, RUSTY, 0.70)
    m.tube([(x - 0.33, 1.36, -0.92), (x + 0.33, 1.36, -0.92)], 0.025, c, 8, RUSTY, 0.70)
    for px, py in ((x - 0.33, 1.36), (x + 0.33, 1.36), (x, 1.82)):  # trefoil ends
        for a in (0, 1, 2):
            t = {x: math.pi / 2}.get(px, 0 if px > x else math.pi) + (a - 1) * 1.6
            m.move((px + 0.035 * math.cos(t), py + 0.035 * math.sin(t), -0.92), rot("x", math.pi / 2))
            m.lathe([(0, -0.020), (0.022, -0.018), (0.030, 0), (0.022, 0.018), (0, 0.020)], c, 8, RUSTY, 0.70, sharp=2)
            m.move()
    n = 10
    for k in range(4):  # rays in the corners
        a = math.pi / 4 + k * math.pi / 2
        m.tube([(x + 0.03 * math.cos(a), 1.36 + 0.03 * math.sin(a), -0.92), (x + 0.17 * math.cos(a), 1.36 + 0.17 * math.sin(a), -0.92)], [0.012, 0.004], c, 5, RUSTY, 0.7)
    m.move((x, 0.86, -0.888), rot("x", math.pi / 2))
    m.lathe([(0.0, 0.0), (0.125, 0.0), (0.12, 0.010), (0, 0.016)], 0xCFCDC4, 18, CERAMIC, 0.2)
    m.move()
    words(m, CUT, r.randrange(4), x, 0.86, -0.873, 0.17, 0xCFCDC4)
    kerbs(m, x, 0.47, -0.72, 1.12, 0.10, 0.08, SANDSTONE, 0.95, far)
    ivy(m, (x, 0.0, 0.18), (0.42, 0.24, 0.92), [("ivy", 1)], 166, 0.145, seed)
    ivy(m, (x + 0.12, 0.10, -0.80), (0.24, 0.34, 0.20), [("ivy", 1)], 46, 0.112, seed + 3)
    if r.random() < 0.6:
        candle(m, x - 0.42, 0.10, 0.95, 2)


def tablet(m, x, seed, far):
    """A tall black tablet between 1890 and 1940, gilt and proud, in a stone surround."""
    r = random.Random(seed)
    around = r.choice((SANDSTONE, GREY, TERRAZZO))
    h = r.uniform(1.30, 1.60)
    if far:
        return plain(m, x, 0.52, 0.16, 0.42, h + 0.38, around, around)
    m.box((x - 0.50, -0.12, -1.18), (x + 0.50, 0.24, -0.66), around, GRAVE, 0.80, bevel=0.018, skip="-y")
    m.box((x - 0.44, 0.24, -1.14), (x + 0.44, 0.34, -0.72), around, GRAVE, 0.75, bevel=0.030, skip="-y")
    shape = r.choice(("gable", "shoulder", "arch"))
    slab(m, outline(shape, 0.42, h), -1.10, -0.84, around, 0.72, 0.020, y=0.34, x=x)
    ph = h * 0.62
    slab(m, outline("arch" if shape == "arch" else "straight", 0.30, ph), -0.845, -0.822, BLACK, 0.05, 0.006, y=0.34 + 0.12, x=x, back=False)
    words(m, GILT, r.randrange(4), x, 0.46 + ph * 0.56, -0.822, 0.54, BLACK)
    if shape != "arch":
        y = 0.34 + h * 0.80
        m.box((x - 0.012, y - 0.07, -0.842), (x + 0.012, y + 0.09, -0.828), BRASS, METAL, 0.4, bevel=0.003)
        m.box((x - 0.045, y + 0.025, -0.842), (x + 0.045, y + 0.048, -0.828), BRASS, METAL, 0.4, bevel=0.003)
    kerbs(m, x, 0.52, -0.66, 1.15, 0.15, 0.12, around, 0.85, far)
    m.box((x - 0.42, 0, -0.66), (x + 0.42, 0.09, 1.05), SOIL, SAND, 0.9, skip="-y-x+x")
    if r.random() < 0.5:
        fir_cover(m, x, 0.11, 0.24, 0.80, 1.50, seed)
        wreath(m, x, 0.16, 0.45, 0.46, seed)
        candle(m, x - 0.25, 0.09, -0.58, seed)
    else:
        ivy(m, (x, 0.02, 0.25), (0.42, 0.20, 0.78), [("ivy", 3), ("cushions", 1)], 140, 0.139, seed)
        flowers(m, x + 0.24, 0.09, -0.56, 0.30, "pot", seed)
    candle(m, x + 0.05, 0.09, -0.57, seed + 7)


def forgotten(m, x, seed, far):
    """Nobody has come for decades: the stone leans, the bed is a hummock of ivy."""
    r = random.Random(seed)
    colour = r.choice((SANDSTONE, TERRAZZO, GREY))
    h, lean, roll = r.uniform(0.75, 1.05), r.uniform(-0.12, 0.16), r.uniform(-0.09, 0.09)
    if far:
        m.move((x, -0.05, -0.98), rot("x", -lean) @ rot("z", roll))
        m.box((-0.33, 0, -0.08), (0.33, h, 0.08), colour, GRAVE, 0.95, skip="-y")
        m.move()
        m.box((x - 0.42, -0.05, -0.80), (x + 0.42, 0.20, 1.0), 0x2B3A21, CLOTH, 0.95, skip="-y")
        return
    m.move((x, -0.08, -0.98), rot("x", -lean) @ rot("z", roll))
    slab(m, outline(r.choice(("gothic", "arch", "shoulder")), 0.33, h), -0.075, 0.075, colour, 0.95, 0.020, plate=(CUT, r.randrange(4), 0, h * 0.50, 0.48, True))
    m.move()
    for s in (-1, 1):  # the kerb has sunk and parted
        m.move((x + s * 0.44, -0.03 + r.uniform(-0.03, 0.02), 0.10), rot("y", r.uniform(-0.05, 0.05)) @ rot("z", r.uniform(-0.15, 0.15)))
        m.box((-0.05, -0.08, -0.85), (0.05, 0.10, 0.85), colour, GRAVE, 1.0, bevel=0.012, skip="-y")
    m.move()
    ivy(m, (x, -0.02, 0.10), (0.52, 0.30, 0.98), [("ivy", 5), ("fern", 1)], 184, 0.152, seed)
    ivy(m, (x - 0.20, 0.10, -0.92), (0.22, 0.42, 0.18), [("ivy", 1)], 46, 0.119, seed + 5)
    litter(m, x, 0.02, 1.0, 1.0, 0.6, seed)


def matzevah(m, x, z, seed, far, new=False):
    """An upright stone alone; the old ones of sandstone and marble stand every way."""
    r = random.Random(seed)
    if new:
        colour, w, h, t, param = r.choice((BLACK, BLACK, GREY, LABRADOR)), r.uniform(0.34, 0.44), r.uniform(1.35, 1.95), 0.16, 0.22
        lean, roll = r.uniform(-0.02, 0.03), r.uniform(-0.015, 0.015)
    else:
        colour, w, h, t, param = r.choice((SANDSTONE, 0x7F7A6E, 0x857B70, 0x8D7A70)), r.uniform(0.27, 0.40), r.uniform(0.75, 1.35), r.uniform(0.10, 0.15), 0.92
        lean, roll = r.uniform(-0.16, 0.22), r.uniform(-0.13, 0.13)
    m.move((x, -0.10, z), rot("y", 0 if new else r.uniform(-0.25, 0.25)) @ rot("x", -lean) @ rot("z", roll))
    if far:
        m.box((-w, 0, -t / 2), (w, h + 0.1, t / 2), colour, GRAVE, param, skip="-y")
        return m.move()
    if new:
        m.box((-w - 0.09, 0, -t / 2 - 0.10), (w + 0.09, 0.32, t / 2 + 0.10), GREY, GRAVE, 0.7, bevel=0.018, skip="-y")
        slab(m, outline(r.choice(("gable", "arch", "shoulder", "straight")), w, h - 0.32), -t / 2, t / 2, colour, 0.05, 0.014, y=0.32, plate=(HEBREW, 2 + r.randrange(2), 0, (h - 0.32) * 0.56, 2 * w * 0.86, False))
        return m.move()
    slab(m, outline(r.choice(("arch", "straight", "gable", "shoulder")), w, h + 0.1), -t / 2, t / 2, colour, 0.95, 0.022, plate=(HEBREW, r.randrange(2), 0, 0.10 + h * 0.42, min(1.72 * w - 0.06, h * 0.62 * 1.25), True))
    e = w * 0.86  # the text lies sunk between two pilasters
    if kit.detail == 1:
        for s in (-1, 1):
            m.box((s * e - 0.022, 0.14, t / 2 - 0.004), (s * e + 0.022, h * 0.80, t / 2 + 0.014), colour, GRAVE, param, bevel=0.007, skip="-z")
        m.box((-e - 0.03, h * 0.80, t / 2 - 0.004), (e + 0.03, h * 0.80 + 0.045, t / 2 + 0.018), colour, GRAVE, param, bevel=0.008, skip="-z")
    m.move()


KINDS = {"modern": modern, "pillar": pillar_stone, "obelisk": obelisk, "cross": iron_cross, "tablet": tablet, "forgotten": forgotten}


def single(kind, seed):
    return lambda m, far=False: KINDS[kind](m, 0.0, seed, far)


def row(kinds, seed):
    def make(m, far=False):
        r = random.Random(seed)
        for k, kind in enumerate(kinds.split()):
            x = (k - 1.5) * PITCH + r.uniform(-0.06, 0.06)
            KINDS[kind](m, x, seed * 10 + k, far)
    return make


def jewish_row(m, far=False, seed=61):
    r = random.Random(seed)
    for k in range(4):
        x = (k - 1.5) * PITCH + r.uniform(-0.08, 0.08)
        matzevah(m, x, -0.85, seed + k * 3, far, True)
        if far:
            m.box((x - 0.44, -0.05, -0.65), (x + 0.44, 0.20, 1.0), 0x2B3A21, CLOTH, 0.95, skip="-y")
        else:
            kerbs(m, x, 0.50, -0.62, 1.12, 0.12, 0.09, GREY, 0.85, far)
            ivy(m, (x, 0.0, 0.25), (0.42, 0.22, 0.88), [("ivy", 1)], 136, 0.145, seed + k)


def old_jewish(m, far=False, seed=83):
    """Layers of burials over one another: stones shoulder to shoulder in two ragged lines."""
    r = random.Random(seed)
    for k in range(6):
        matzevah(m, (k - 2.5) * 0.88 + r.uniform(-0.14, 0.14), -0.65 + r.uniform(-0.18, 0.18), seed + k, far)
    for k in range(5):
        matzevah(m, (k - 2.0) * 1.02 + r.uniform(-0.16, 0.16), 0.50 + r.uniform(-0.20, 0.20), seed + 20 + k, far)
    if not far:
        for k in range(3):
            ivy(m, ((k - 1) * 1.8 + r.uniform(-0.3, 0.3), 0.0, r.uniform(-0.2, 0.9)), (0.5, 0.14, 0.4), [("ivy", 1)], 42, 0.132, seed + k)
            litter(m, (k - 1) * 1.7, 0.03, 0.1, 1.5, 1.3, k * 2.0)


# --- families with means

def column_(m, x, z, y0, y1, r, colour):
    """A fluted Doric shaft with its cushion and slab."""
    n = 40 if kit.detail == 1 else 10
    flute = lambda k, e: e * (1 - 0.075 * abs(math.sin(10 * math.pi * k / n))) if kit.detail == 1 else e
    ring_ = lambda y, e: [(x + flute(k, e) * math.sin(math.tau * k / n), y, z + flute(k, e) * math.cos(math.tau * k / n)) for k in range(n)]
    m.loft([ring_(y0, r), ring_((y0 + y1) / 2, r * 0.96), ring_(y1 - 0.13, r * 0.84)], colour, GRAVE, 0.72, 0.25, caps=False)
    m.move((x, 0, z))
    m.lathe([(r * 0.84, y1 - 0.13), (r * 0.90, y1 - 0.115), (r * 1.12, y1 - 0.06), (0, y1 - 0.06)], colour, 20, GRAVE, 0.72)
    m.move()
    m.box((x - r * 1.18, y1 - 0.06, z - r * 1.18), (x + r * 1.18, y1, z + r * 1.18), colour, GRAVE, 0.72, bevel=0.008)


def railing(m, a, b, h=0.62, colour=0x1F2224):
    """A low wrought fence from a to b on top of a kerb."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    L = np.linalg.norm(b - a)
    P = lambda t, y: a + (b - a) * t + UP * y
    for y in (0.10, h - 0.08):
        m.tube([P(0, y), P(1, y)], 0.010, colour, 5, RUSTY, 0.75)
    n = round(L / 0.16)
    for k in range(n + 1):
        t = k / n
        post_ = k in (0, n)
        m.tube([P(t, 0), P(t, h + (0.10 if post_ else 0.02))], 0.016 if post_ else 0.007, colour, 6 if post_ else 4, RUSTY, 0.75)
        if kit.detail == 1 and not post_:
            m.tube([P(t, h + 0.02), P(t, h + 0.075)], [0.013, 0.001], colour, 5, RUSTY, 0.75)
            if k % 2:
                c = [P(t, 0) + (b - a) / L * 0.055 * math.cos(q) + UP * (0.33 + 0.075 * math.sin(q)) for q in np.linspace(0, math.tau, 13)[:-1]]
                m.tube(c, 0.005, colour, 4, RUSTY, 0.75, closed=True)


def portal_tomb(m, far=False):
    """Granite beam on two columns round a black wall of names, a raised lid before it."""
    c = 0x77797A
    if far:
        m.box((-1.55, -0.1, -1.75), (1.55, 0.35, 1.75), c, GRAVE, 0.8, skip="-y")
        for s in (-1, 1):
            m.box((s * 1.15 - 0.19, 0.35, -1.45), (s * 1.15 + 0.19, 2.2, -1.05), c, GRAVE, 0.7, skip="-y+y")
        m.box((-0.8, 0.35, -1.45), (0.8, 2.2, -1.25), BLACK, GRAVE, 0.1, skip="-y+y")
        m.box((-1.5, 2.2, -1.65), (1.5, 2.6, -0.90), c, GRAVE, 0.7)
        m.box((-0.62, 0.35, -0.75), (0.62, 0.85, 1.35), c, GRAVE, 0.7, skip="-y")
        return
    m.box((-1.60, -0.15, -1.80), (1.60, 0.12, 1.80), c, GRAVE, 0.90, bevel=0.02, skip="-y")
    m.box((-1.45, 0.12, -1.70), (1.45, 0.36, -0.88), c, GRAVE, 0.80, bevel=0.02, skip="-y")
    for s in (-1, 1):
        m.box((s * 1.14 - 0.25, 0.36, -1.55), (s * 1.14 + 0.25, 0.46, -1.02), c, GRAVE, 0.75, bevel=0.015, skip="-y")
        column_(m, s * 1.14, -1.28, 0.46, 2.22, 0.185, c)
        lo, hi = sorted((s * 1.55, s * 1.25))
        m.box((lo, 0.12, -0.88), (hi, 0.44, 1.72), c, GRAVE, 0.88, bevel=0.018, skip="-y")
    m.box((-0.86, 0.36, -1.56), (0.86, 2.22, -1.28), c, GRAVE, 0.75, bevel=0.01, skip="-y")
    m.box((-0.78, 0.46, -1.28), (0.78, 2.12, -1.25), BLACK, GRAVE, 0.05, bevel=0.005, skip="-z")
    for k, (sx, y) in enumerate(((-0.38, 1.66), (0.38, 1.66), (-0.38, 0.98), (0.38, 0.98))):
        words(m, WHITE if k != 1 else GILT, k, sx, y, -1.25, 0.70, BLACK)
    m.box((-1.46, 2.22, -1.60), (1.46, 2.44, -0.96), c, GRAVE, 0.75, bevel=0.012)
    m.box((-1.56, 2.44, -1.68), (1.56, 2.52, -0.86), c, GRAVE, 0.80, bevel=0.022)
    m.box((-1.40, 2.52, -1.58), (1.40, 2.66, -0.98), c, GRAVE, 0.85, bevel=0.03, skip="-y")
    m.box((-0.60, 0.12, -0.70), (0.60, 0.66, 1.30), c, GRAVE, 0.80, bevel=0.012, skip="-y")
    m.box((-0.68, 0.66, -0.76), (0.68, 0.84, 1.38), c, GRAVE, 0.68, bevel=0.025, skip="-y")
    for s in (-1, 1):
        for z in (-0.35, 0.95):  # rings to lift the lid by
            m.tube([(s * 0.69 + s * 0.03 + 0.0 * q, 0.74 - 0.05 + 0.05 * math.cos(q), z + 0.05 * math.sin(q)) for q in np.linspace(0, math.tau, 13)[:-1]], 0.008, IRON, 5, RUSTY, 0.8, closed=True)
    for s in (-1, 1):
        ivy(m, (s * 0.94, 0.12, 0.30), (0.26, 0.20, 0.95), [("ivy", 4), ("fern", 1)], 91, 0.139, 7 + s)
    railing(m, (1.40, 0.44, -0.80), (1.40, 0.44, 1.66))
    lantern(m, -0.35, 0.84, -0.40)
    candle(m, 0.32, 0.84, -0.52, 0)
    candle(m, 0.42, 0.84, -0.40, 6)
    wreath(m, 0.0, 0.84, 0.45, 0.62, 0.4)
    flowers(m, -1.38, 0.44, 1.45, 0.40, "pot", 3)
    litter(m, -0.2, 0.126, 1.58, 2.4, 0.42, 0.0)


def arch_points(w, y0, y1, n):
    """A pointed doorway from its lower right foot over the top to the lower left."""
    out = [(w, y0)]
    for k in range(n + 1):
        a = math.radians(60) * k / n
        out.append((-w + 2 * w * math.cos(a), y1 - 2 * w * math.sin(math.radians(60)) + 2 * w * math.sin(a)))
    return out + [(-x, y) for x, y in out[-2::-1]]


def chapel_tomb(m, far=False):
    """A small Gothic house for the dead: buttresses, steep slabs of a roof, an iron door."""
    c, w, d, wall, top = 0x9A8F78, 1.25, 1.50, 2.35, 3.55
    if far:
        m.box((-w - 0.1, -0.1, -d), (w + 0.1, wall, d), c, GRAVE, 0.95, skip="-y+y")
        for s in (-1, 1):
            m.poly([(s * (w + 0.2), wall - 0.05, s * (d + 0.1)), (s * (w + 0.2), wall - 0.05, -s * (d + 0.1)), (0, top, -s * (d + 0.1)), (0, top, s * (d + 0.1))], 0x6E6A60, GRAVE, 1.0)
            m.poly([(-s * w, wall, s * d), (s * w, wall, s * d), (0, top - 0.1, s * d)], c, GRAVE, 0.95)
        m.box((-0.45, 0.2, d), (0.45, 2.0, d + 0.03), 0x1E2A24, RUSTY, 0.6, skip="-z")
        m.box((-0.04, top, d - 0.05), (0.04, top + 0.6, d + 0.05), c, GRAVE, 0.95, skip="-y")
        return
    door = arch_points(0.47, 0.30, 2.05, 6)
    m.box((-w - 0.16, -0.15, -d - 0.12), (w + 0.16, 0.22, d + 0.12), c, GRAVE, 1.0, bevel=0.03, skip="-y")
    for k in range(2):  # steps
        m.box((-0.75 + 0.1 * k, -0.15, d + 0.10), (0.75 - 0.1 * k, 0.11 * (k + 1), d + 0.72 - 0.30 * k), 0x8B8980, GRAVE, 0.95, bevel=0.015, skip="-y-z")
    for s in (-1, 1):  # side and back walls
        m.box((s * w - 0.001 * s, 0.22, -d), (s * (w - 0.18), wall, d), c, GRAVE, 0.92, skip="-y+y")
        m.poly([(-s * w, 0.22, -d), (-s * w, wall + 0.08, -d), (0, top - 0.02, -d), (0, 0.22, -d)][::-s], c, GRAVE, 0.92)
    # The front round its doorway, in strips from the opening outwards.
    outer = []
    n = len(door)
    border = [(w, 0.22), (w, wall + 0.08), (0, top - 0.02), (-w, wall + 0.08), (-w, 0.22)]
    cum = np.cumsum([0] + [math.dist(p, q) for p, q in zip(border, border[1:])])
    own = np.cumsum([0] + [math.dist(p, q) for p, q in zip(door, door[1:])])
    for t in own / own[-1] * cum[-1]:
        i = min(3, int(np.searchsorted(cum, t, "right")) - 1)
        f = (t - cum[i]) / (cum[i + 1] - cum[i])
        outer.append(tuple(p + (q - p) * f for p, q in zip(border[i], border[i + 1])))
    outer[len(outer) // 2] = border[2]
    for i in range(n - 1):
        a, b, e, f = door[i], door[i + 1], outer[i + 1], outer[i]
        m.poly([(*a, d), (*f, d), (*e, d), (*b, d)], c, GRAVE, 0.92)
        m.poly([(*b, d), (*b, d - 0.16), (*a, d - 0.16), (*a, d)][::-1], shade(c, 0.9), GRAVE, 0.92)
    m.tube([(x * 1.17, y + (0.10 if y > 1.2 else 0), d + 0.012) for x, y in door[1:-1]], 0.042, c, 8, GRAVE, 0.9)  # a moulded hood
    # Two leaves of sheet iron with a cross pierced through each.
    iron = 0x26332D
    m.poly([(x, y, d - 0.13) for x, y in door], iron, RUSTY, 0.52)
    m.box((-0.012, 0.30, d - 0.13), (0.012, 1.98, d - 0.105), iron, RUSTY, 0.5, bevel=0.003, skip="-z")
    for s in (-1, 1):
        for y in (0.42, 1.02, 1.56):
            m.box((s * 0.05, y, d - 0.13), (s * 0.40, y + 0.03, d - 0.112), iron, RUSTY, 0.52, bevel=0.004, skip="-z")
        m.box((s * 0.225 - 0.014, 1.14, d - 0.13), (s * 0.225 + 0.014, 1.48, d - 0.108), 0x3D4B43, RUSTY, 0.5, bevel=0.003, skip="-z")
        m.box((s * 0.225 - 0.075, 1.34, d - 0.13), (s * 0.225 + 0.075, 1.37, d - 0.108), 0x3D4B43, RUSTY, 0.5, bevel=0.003, skip="-z")
    m.tube([(0.05, 1.10, d - 0.10), (0.05, 1.10, d - 0.06), (0.13, 1.10, d - 0.06)], 0.009, BRASS, 6, METAL, 0.5)
    # Roof slabs overlap like boards.
    slope = math.hypot(w + 0.22, top - wall + 0.1)
    for s in (-1, 1):
        n = 5
        for k in range(n):
            f0, f1 = k / n, (k + 1) / n + 0.02
            p = lambda f, lift: (s * (w + 0.22) * (1 - f), wall - 0.10 + (top - wall + 0.1) * f + lift, 0)
            (x0, y0, _), (x1, y1, _) = p(f0, 0.075), p(min(1, f1), 0.03)
            z = d + 0.14
            a = [(x0, y0, z), (x0, y0, -z), (x1, y1, -z), (x1, y1, z)]
            m.poly(a if s > 0 else a[::-1], shade(0x77736A, 0.94 + 0.03 * (k % 3)), GRAVE, 1.0)
            e = [(x0, y0 - (0.05 if k else 0.16), z), (x0, y0 - (0.05 if k else 0.16), -z), (x0, y0, -z), (x0, y0, z)]
            m.poly(e if s > 0 else e[::-1], 0x6A665D, GRAVE, 1.0)
            for zz, flip in ((z, 1), (-z, -1)):
                q = [(x0, y0 - 0.16, zz), (x0, y0, zz), (x1, y1, zz), (x1, y1 - 0.16, zz)]
                m.poly(q if s * flip > 0 else q[::-1], 0x8A8170, GRAVE, 1.0)
        for z in (d - 0.02, -d + 0.02):  # buttresses in two steps
            sz = math.copysign(1, z)
            m.box((s * (w - 0.05), 0.0, z - 0.17 * sz), (s * (w + 0.26), 1.15, z + 0.17 * sz), c, GRAVE, 0.95, bevel=0.018, skip="-y")
            m.box((s * (w - 0.05), 1.15, z - 0.14 * sz), (s * (w + 0.15), 1.95, z + 0.14 * sz), c, GRAVE, 0.95, bevel=0.03, skip="-y")
    m.box((-0.055, top - 0.10, d - 0.02), (0.055, top + 0.62, d + 0.09), c, GRAVE, 0.95, bevel=0.014, skip="-y")
    m.box((-0.22, top + 0.26, d - 0.015), (0.22, top + 0.37, d + 0.085), c, GRAVE, 0.95, bevel=0.014)
    m.box((-0.42, 2.42, d - 0.005), (0.42, 2.74, d + 0.020), MARBLE, GRAVE, 0.45, bevel=0.006, skip="-z")
    words(m, CUT, 0, 0, 2.58, d + 0.020, 0.40, MARBLE)
    ivy(m, (-w - 0.20, 0.0, 0.2), (0.34, 1.25, 0.95), [("ivy", 1)], 210, 0.158, 5)
    rooted(m, "fern", (w + 0.42, 0, 0.6), 0.7, 0.55, 5, tone=0.38)
    candle(m, 0.52, 0.22, d + 0.05, 0)
    lantern(m, -0.58, 0.22, d + 0.05)
    litter(m, 0.2, 0.226, d + 0.28, 0.9, 0.35, 0.2)


def wall_tomb(m, far=False):
    """The rich lay along the cemetery wall: pilasters, a cornice, a cross between two plates."""
    c, w, h = 0x8F8470, 1.80, 2.65
    if far:
        m.box((-w, -0.1, -0.62), (w, h, -0.20), c, GRAVE, 0.95, skip="-y-z")
        m.box((-0.62, h, -0.60), (0.62, h + 0.42, -0.22), c, GRAVE, 0.95, skip="-y-z")
        for s in (-1, 1):
            m.box((s * 1.12 - 0.42, 0.75, -0.20), (s * 1.12 + 0.42, 1.95, -0.17), BLACK, GRAVE, 0.1, skip="-z")
        m.box((-w, -0.1, -0.20), (w, 0.28, 1.05), c, GRAVE, 0.95, skip="-y-z")
        return
    m.box((-w - 0.06, -0.15, -0.62), (w + 0.06, 0.48, -0.10), c, GRAVE, 0.98, bevel=0.025, skip="-y")
    m.box((-w, 0.48, -0.60), (w, h, -0.24), c, GRAVE, 0.92, skip="-y")
    for s in (-1.68, -0.60, 0.60, 1.68):
        m.box((s - 0.13, 0.48, -0.24), (s + 0.13, 0.62, -0.10), c, GRAVE, 0.92, bevel=0.014, skip="-y-z")
        m.box((s - 0.105, 0.62, -0.24), (s + 0.105, h - 0.16, -0.135), c, GRAVE, 0.90, bevel=0.014, skip="-y-z")
        m.box((s - 0.14, h - 0.16, -0.24), (s + 0.14, h, -0.10), c, GRAVE, 0.92, bevel=0.022, skip="-z")
    m.box((-w - 0.04, h, -0.62), (w + 0.04, h + 0.16, -0.08), c, GRAVE, 0.95, bevel=0.012)
    m.box((-w - 0.14, h + 0.16, -0.62), (w + 0.14, h + 0.26, 0.02), c, GRAVE, 1.0, bevel=0.030)
    slab(m, [(-0.74, 0), (0.74, 0), (0.66, 0.16), (0.40, 0.36), (0, 0.50), (-0.40, 0.36), (-0.66, 0.16)], -0.56, -0.12, c, 0.98, 0.025, y=h + 0.26)
    for s in (-1, 1):
        x = s * 1.14
        m.box((x - 0.40, 0.78, -0.24), (x + 0.40, 2.06, -0.205), BLACK, GRAVE, 0.05, bevel=0.006, skip="-z")
        words(m, GILT, 1 if s > 0 else 2, x, 1.72, -0.205, 0.70, BLACK)
        words(m, GILT, 3 if s > 0 else 0, x, 1.12, -0.205, 0.70, BLACK)
        m.move((s * 1.68, h + 0.26, -0.32))  # urns on the corners
        m.lathe([(0.10, 0), (0.10, 0.05), (0.045, 0.09), (0.06, 0.14), (0.13, 0.24), (0.14, 0.32), (0.10, 0.36), (0.12, 0.38), (0.05, 0.44), (0.02, 0.52), (0, 0.54)], c, 18, GRAVE, 0.98)
        m.move()
    # The middle: a niche in shadow with a marble cross.
    m.box((-0.47, 0.62, -0.24), (0.47, 2.44, -0.225), shade(c, 0.62), GRAVE, 0.98, skip="-z")
    m.box((-0.055, 0.82, -0.225), (0.055, 2.22, -0.14), MARBLE, GRAVE, 0.70, bevel=0.012, skip="-z")
    m.box((-0.33, 1.68, -0.225), (0.33, 1.79, -0.14), MARBLE, GRAVE, 0.70, bevel=0.012, skip="-z")
    m.box((-0.24, 0.48, -0.235), (0.24, 0.82, -0.06), MARBLE, GRAVE, 0.75, bevel=0.02, skip="-z-y")
    # In front lie three lids in a kerb.
    m.box((-w, -0.15, -0.12), (w, 0.14, 1.12), c, GRAVE, 1.0, bevel=0.02, skip="-y")
    for k in (-1, 0, 1):
        m.box((k * 1.16 - 0.52, 0.14, 0.00), (k * 1.16 + 0.52, 0.26, 1.02), c, GRAVE, 0.88, bevel=0.022, skip="-y")
        for sx in (-0.3, 0.3):
            m.tube([(k * 1.16 + sx + 0.045 * math.cos(q), 0.268, 0.52 + 0.045 * math.sin(q)) for q in np.linspace(0, math.tau, 13)[:-1]], 0.007, IRON, 5, RUSTY, 0.8, closed=True)
    ivy(m, (-1.70, 0.30, -0.12), (0.34, 1.15, 0.16), [("ivy", 1)], 122, 0.139, 15)
    flowers(m, 1.02, 0.26, 0.22, 0.42, "vase", 11)
    flowers(m, 0.12, 0.26, 0.18, 0.36, "pot", 4)
    lantern(m, -0.18, 0.26, 0.18)
    candle(m, -1.02, 0.26, 0.20, 0)
    candle(m, 1.34, 0.26, 0.26, 5)
    wreath(m, 0.05, 0.26, 0.66, 0.5, 2.0)
    litter(m, -1.1, 0.268, 0.6, 1.1, 0.8, 0.4)


# --- the caretaker's things

def can(m, at, turn, colour=0x2E6B3E):
    """A ten-litre plastic watering can hung by its handle."""
    m.move(at, rot("y", turn))
    far = kit.detail < 1
    loop = lambda y, a, b: [(a * math.cos(t), y, -b * math.sin(t)) for t in (math.tau * k / (6 if far else 14) for k in range(6 if far else 14))]
    m.loft([loop(-0.36, 0.115, 0.080), loop(-0.34, 0.125, 0.088), loop(-0.14, 0.130, 0.090), loop(-0.10, 0.105, 0.075)], colour, PLASTIC, 0.6, 0.6)
    m.tube([(0.11, -0.32, 0), (0.20, -0.24, 0), (0.33, -0.06, 0)], [0.026, 0.020, 0.014], colour, 8, PLASTIC, 0.6)
    m.move(np.asarray(at) + rot("y", turn) @ np.array((0.33, -0.06, 0)), rot("y", turn) @ rot("z", -0.9))
    m.lathe([(0.014, 0), (0.042, 0.05), (0, 0.058)], colour, 10, PLASTIC, 0.6)
    m.move(at, rot("y", turn))
    m.tube(smooth([(0.08, -0.11, 0), (0.05, -0.01, 0), (-0.04, 0.0, 0), (-0.13, -0.07, 0), (-0.125, -0.26, 0)], 3), 0.011, colour, 6, PLASTIC, 0.6)
    m.move()


def water_point(m, far=False):
    """A concrete trough under a tap, and the rack where the cans hang on their chains."""
    if far:
        m.box((-0.55, 0, -0.35), (0.35, 0.72, 0.30), CONCRETE, STONE, 0.9, skip="-y")
        m.box((-0.15, 0.7, -0.45), (-0.05, 1.25, -0.37), 0x5E6466, METAL, 0.6, skip="-y")
        m.box((0.70, 0.95, -0.25), (2.00, 1.35, -0.05), 0x2E6B3E, PLASTIC, 0.6)
        for x in (0.66, 2.04):
            m.box((x - 0.02, 0, -0.17), (x + 0.02, 1.40, -0.13), 0x2F5B45, PAINT, 0.6, skip="-y")
        return
    c = CONCRETE
    for lo, hi in (((-0.55, 0, -0.35), (0.35, 0.74, -0.25)), ((-0.55, 0, 0.20), (0.35, 0.74, 0.30)), ((-0.55, 0, -0.25), (-0.45, 0.74, 0.20)), ((0.25, 0, -0.25), (0.35, 0.74, 0.20))):
        m.box(lo, hi, c, STONE, 0.9, bevel=0.012, skip="-y")
    m.box((-0.45, 0.4, -0.25), (0.25, 0.60, 0.20), 0x1E2A2A, GRAVE, 0.02, skip="-y-x+x-z+z")
    litter(m, -0.1, 0.606, 0.0, 0.62, 0.40, 0.5)
    m.tube([(-0.10, 0, -0.42), (-0.10, 1.18, -0.42), (-0.10, 1.24, -0.38), (-0.10, 1.24, -0.20), (-0.10, 1.18, -0.16), (-0.10, 1.12, -0.16)], 0.017, 0x7C8284, 10, METAL, 0.55)
    m.tube([(-0.10, 1.24, -0.27), (-0.10, 1.31, -0.27)], 0.009, BRASS, 8, METAL, 0.4)
    m.tube([(-0.145, 1.315, -0.27), (-0.055, 1.315, -0.27)], 0.008, 0x2456A0, 8, PLASTIC, 0.5)
    for y in (0.35, 0.9):
        m.box((-0.13, y, -0.445), (-0.07, y + 0.03, -0.35), 0x5E6466, RUSTY, 0.8, bevel=0.003)
    p = 0x2F5B45
    for x in (0.66, 2.04):
        m.tube([(x, -0.1, -0.15), (x, 1.42, -0.15)], 0.021, p, 10, RUSTY, 0.72)
    m.tube([(0.60, 1.38, -0.15), (2.10, 1.38, -0.15)], 0.017, p, 10, RUSTY, 0.72)
    m.tube([(0.66, 0.30, -0.15), (2.04, 0.30, -0.15)], 0.012, p, 8, RUSTY, 0.72)
    for k, colour in enumerate((0x2E6B3E, 0x2E6B3E, None, 0x3A6F86, 0x2E6B3E)):
        x = 0.84 + k * 0.255
        m.tube([(x, 1.38, -0.13), (x, 1.33, -0.105), (x, 1.31, -0.13)], 0.006, 0x8A8F90, 5, METAL, 0.5)
        if colour:
            m.tube([(x + 0.01, 1.36, -0.13), (x + 0.03, 1.24, -0.11), (x + 0.02, 1.16, -0.12), (x + 0.0, 1.22, -0.13)], 0.004, 0x9DA2A3, 4, METAL, 0.5)
            can(m, (x, 1.305, -0.12), math.pi / 2 - 0.25 + 0.17 * math.sin(k * 3.1), colour)
    can(m, (0.62, 0.36, 0.34), 0.7, 0x2E6B3E)  # one was left on the ground
    m.box((1.20, 1.46, -0.155), (1.50, 1.64, -0.145), 0xCFCFC6, PAINT, 0.5, bevel=0.002)
    for x in (1.24, 1.46):
        m.tube([(x, 1.38, -0.152), (x, 1.48, -0.152)], 0.006, p, 5, METAL, 0.5)
    m.text("KONVE VRACEJTE", 0.030, (1.35, 1.565, -0.1442), 0x24503A)
    m.text("NA MÍSTO", 0.030, (1.35, 1.515, -0.1442), 0x24503A)


def grave_waste(m, far=False):
    """An open cage for faded flowers and spent candles."""
    w, d, h = 0.75, 0.50, 1.05
    if far:
        m.box((-w, 0, -d), (w, 0.8, d), 0x4A4A38, CLOTH, 0.95, skip="-y")
        for x in (-w, w):
            m.box((x - 0.02, 0, -d), (x + 0.02, h, -d + 0.04), 0x2F5B45, PAINT, 0.6, skip="-y")
            m.box((x - 0.02, 0, d - 0.04), (x + 0.02, h, d), 0x2F5B45, PAINT, 0.6, skip="-y")
        return
    p = 0x2F5B45
    for x in (-w, w):
        for z in (-d, d):
            m.tube([(x, -0.02, z), (x, h, z)], 0.020, p, 6, RUSTY, 0.80)
    for y in (0.10, h):
        m.tube([(-w, y, -d), (w, y, -d), (w, y, d), (-w, y, d)], 0.014, p, 6, RUSTY, 0.80, closed=True)
    for a, b in (((-w, -d), (w, -d)), ((w, -d), (w, d)), ((w, d), (-w, d)), ((-w, d), (-w, -d))):
        m.grid([[(*(a[0], y), a[1]), (*(b[0], y), b[1])] for y in (0.10, h)], 0x5E6A62, 26, 0.70, back=True)
    r = random.Random(4)
    # The heap: a lumpy mound of stalks with wreaths, pots and lids in it.
    n = 9
    top = lambda x, z: 0.70 + 0.16 * math.cos(x * 2.0) * math.cos(z * 2.6) + 0.05 * math.sin(9 * x + 4 * z) + 0.04 * math.sin(13 * z - 5 * x)
    q = np.linspace(-1, 1, n)
    m.grid([[(x * (w - 0.03), top(x * w, z * d), -z * (d - 0.03)) for x in q] for z in q], lambda i, j: (0x3B3222, 0x4A4028, 0x2C3420)[(i * 5 + j * 3) % 3], CLOTH, 0.95, sharp=0.5)
    for s in (-1, 1):
        m.box((-w + 0.03, 0.05, s * (d - 0.05)), (w - 0.03, 0.68, s * (d - 0.055)), 0x54483A, CLOTH, 0.95, skip="-y+y")
        m.box((s * (w - 0.05), 0.05, -d + 0.03), (s * (w - 0.055), 0.68, d - 0.03), 0x54483A, CLOTH, 0.95, skip="-y+y")
        for k in range(5):  # stalks and leaves pressed against the wire
            t, y = -w + 0.24 + k * 0.26, 0.24 + 0.24 * (k % 2)
            for name, e, tone in (("leaves", 0.26, 0x9A8F86), ("fir", 0.20, 0x8A8570)):
                q = [(t - s * e, y - 0.2), (t + s * e, y - 0.2), (t + s * e, y + 0.24), (t - s * e, y + 0.24)]
                z = s * (d - (0.035 if name == "leaves" else 0.028))
                if name == "leaves" or k % 2:
                    m.sheet(planting.SLOT[name], *[(px, py, z) for px, py in q], tone, (0.1 * k, 0.3, 0.1 * k + 0.55, 0.85))
        for t in (-0.22, 0.2):
            x = s * (w - 0.035)
            m.sheet(planting.SLOT["leaves"], (x, 0.06, t + s * 0.25), (x, 0.06, t - s * 0.25), (x, 0.62, t - s * 0.25), (x, 0.62, t + s * 0.25), 0x9A8F86, (0.2, 0.2, 0.8, 0.8))
    wreath(m, -0.30, top(-0.30, 0.10) + 0.02, 0.10, 0.52, 1.0)
    lying(m, "fir", 0.32, top(0.32, -0.1) + 0.04, -0.10, 0.62, 0.55, 0.8, lambda u, v: -0.08 * (u * u + v * v), 4, 0.62)
    lying(m, "leaves", 0.0, 0.88, 0.0, 1.35, 0.85, 0.0, lambda u, v: top(u * w, v * d) - 0.86, 6, 0.8)
    for k in range(9):
        x, z = r.uniform(-0.6, 0.6), r.uniform(-0.38, 0.38)
        before = len(m.v)
        if k % 3 == 2:
            flowers(m, x, top(x, z) - 0.10, z, 0.30, "pot", k)
        else:
            candle(m, 0, 0, 0, k)
            R = rot("z", r.uniform(0.9, 1.9)) @ rot("y", r.uniform(0, 6))
            for row_ in m.v[before:]:
                row_[:3], row_[3:6] = R @ np.array(row_[:3]) + (x, top(x, z) + 0.035, z), R @ np.array(row_[3:6])
                if row_[9] == -LAMP:
                    row_[9], row_[10] = -PLASTIC, 0.4


REGISTRY = [
    ("GravesModern", row("modern modern modern modern", 3), 13, 320, True),
    ("GravesModernSecond", row("modern pillar modern modern", 11), 13, 320, True),
    ("GravesMixed", row("tablet modern obelisk pillar", 17), 13, 320, True),
    ("GravesMixedSecond", row("modern tablet cross modern", 23), 13, 320, True),
    ("GravesOld", row("obelisk forgotten tablet cross", 29), 13, 320, True),
    ("GravesOldSecond", row("forgotten tablet forgotten obelisk", 37), 13, 320, True),
    ("GravesJewish", jewish_row, 13, 320, True),
    ("GravesJewishSecond", lambda m, far=False: jewish_row(m, far, 97), 13, 320, True),
    ("GravesOldJewish", old_jewish, 13, 320, True),
    ("GravesOldJewishSecond", lambda m, far=False: old_jewish(m, far, 131), 13, 320, True),
    ("GraveModern", single("modern", 41), 13, 320, True),
    ("GraveModernSecond", single("modern", 46), 13, 320, True),
    ("GravePillar", single("pillar", 43), 13, 320, True),
    ("GraveObelisk", single("obelisk", 44), 13, 320, True),
    ("GraveCross", single("cross", 45), 13, 320, True),
    ("GraveTablet", single("tablet", 47), 13, 320, True),
    ("GraveForgotten", single("forgotten", 48), 13, 320, True),
    ("TombPortal", portal_tomb, 18, 700, True),
    ("TombChapel", chapel_tomb, 20, 900, True),
    ("TombWall", wall_tomb, 18, 700, True),
    ("WaterPoint", water_point, 14, 220, True),
    ("GraveWaste", grave_waste, 14, 220, True),
]
