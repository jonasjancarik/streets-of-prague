"""Petrol stations: what the canopy that the game opens (rust fuel_canopies.rs) needs to stand
and to be used.

Four liveries of invented brands: Jiskra (red), Sever (blue), Lípa (green) and Dálka (black and
orange). A piece takes its colours, and the prices on its displays, from its design: materials
28 to 30 in props.wgsl. The fascia, soffit, slab and drain are stretched to the canopy's sides.
Pieces that hang on the roof have y = 0 at the roof's edge (fascia, corner, sign) or at the
soffit (planks, lamp); the others stand on the ground.
"""
import math, random
import kit
from kit import *
from city import bolt, weeds
from garden import shade

LIVERY, DIGIT, YARD = 28, 29, 30
FIRST, SECOND, ACCENT, WHITE = 0.12, 0.37, 0.62, 0.87  # which colour of the livery
SLAB = 0.90  # fuel_canopies::SLAB
STEEL, DARK, RUBBERY, CEMENT = 0xB4B8B8, 0x0D0E0F, 0x17181A, 0xA7A39A


def words(m, text, size, at, colour=0xF4F4F0, mat=PAINT, param=0.5, raised=0.0, align="CENTER", font="Arial Bold.ttf"):
    m.text(text, size, at, colour, font, align, mat, param, raised)


def quad(m, x0, y0, x1, y1, z, colour, mat=PAINT, param=0.5):
    m.poly([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], colour, mat, param)


def disc(m, x, y, z, r, colour, mat=PAINT, param=0.5, n=20, inner=0.0):
    n = sides_of(n)
    p = [(x + r * math.cos(math.tau * k / n), y + r * math.sin(math.tau * k / n), z) for k in range(n)]
    if not inner:
        return m.poly(p, colour, mat, param)
    q = [(x + inner * math.cos(math.tau * k / n), y + inner * math.sin(math.tau * k / n), z) for k in range(n)]
    for k in range(n):
        j = (k + 1) % n
        m.poly([q[k], p[k], p[j], q[j]], colour, mat, param)


def digits(m, places, x, y, h, z, colour, lcd=False, gaps=()):
    """Seven-segment figures, left to right. props.wgsl knows what each place shows and leaves
    out the bars that are off. `gaps` are the places that a point comes after."""
    w, t = h * 0.52, h * 0.115
    s = h * 0.012
    for k in places:
        e = t / 2
        bars = [  # a top, b right up, c right down, d bottom, e left down, f left up, g middle
            [(e, h - t), (w - e, h - t), (w - e * 1.6, h), (e * 1.6, h)],
            [(w - t, h / 2 + s + e), (w, h / 2 + s), (w, h - s - e), (w - t, h - s - t)],
            [(w - t, s + t), (w, s + e), (w, h / 2 - s), (w - t, h / 2 - s - e)],
            [(e * 1.6, 0), (w - e * 1.6, 0), (w - e, t), (e, t)],
            [(0, s + e), (t, s + t), (t, h / 2 - s - e), (0, h / 2 - s)],
            [(0, h / 2 + s), (t, h / 2 + s + e), (t, h - s - t), (0, h - s - e)],
            [(e, h / 2 - e), (w - e, h / 2 - e), (w - e, h / 2 + e), (e, h / 2 + e)],
        ]
        for i, bar in enumerate(bars):
            m.poly([(x + u + 0.10 * v, y + v, z) for u, v in bar], colour, DIGIT, (-1 if lcd else 1) * (k * 7 + i + 0.5) / 256)
        x += w * 1.42
        if k in gaps:
            quad(m, x - w * 0.30, y, x - w * 0.30 + t, y + t, z, 0x0C0D0C if lcd else colour, PLASTIC if lcd else LAMP, 0.6)
            x += w * 0.18


# ------------------------------------------------------------------ the roof's edge

def fascia(m, far=False):
    """2.4 m of the band round the roof: two folded sheets, a light tube along the foot and the
    cap that covers the roof's edge."""
    w, foot, z = 1.2, -SLAB - 0.03, 0.075
    cap = 0.13
    if far:
        m.poly([(-w, foot + 0.11, z), (w, foot + 0.11, z), (w, cap, z), (-w, cap, z)], 0xFFFFFF, LIVERY, FIRST)
        m.poly([(-w, foot, z + 0.02), (w, foot, z + 0.02), (w, foot + 0.11, z + 0.02), (-w, foot + 0.11, z + 0.02)], 0xFFFFFF, LIVERY, -ACCENT)
        m.poly([(-w, cap, z), (w, cap, z), (w, cap, -0.26), (-w, cap, -0.26)], 0xE6E6E6, LIVERY, FIRST)
        m.poly([(w, cap, -0.26), (w, 0, -0.26), (-w, 0, -0.26), (-w, cap, -0.26)][::-1], 0xB9BCBC, METAL, 0.5)
        m.poly([(-w, foot, -0.2), (w, foot, -0.2), (w, foot, z + 0.02), (-w, foot, z + 0.02)], 0xE0E0E0, LIVERY, WHITE)
        return
    band, tube = foot + 0.235, foot + 0.055
    seam = 0.004
    for x0, x1 in ((-w, 0.0), (0.0, w)):
        a, b = x0 + seam, x1 - seam
        # The coloured sheet, folded back at its joints; below it a white one a little proud.
        for y0, y1, d, c in ((band + 0.004, cap - 0.018, z, FIRST), (foot + 0.115, band, z + 0.008, SECOND)):
            quad(m, a, y0, b, y1, d, 0xFFFFFF, LIVERY, c)
            for x, s in ((a, -1), (b, 1)):
                p = [(x, y0, d), (x, y0, d - 0.02), (x, y1, d - 0.02), (x, y1, d)]
                m.poly(p[::-1] if s < 0 else p, 0x9A9A9A, LIVERY, c)
            m.poly([(a, y0, d - 0.03), (b, y0, d - 0.03), (b, y0, d), (a, y0, d)], 0xB0B0B0, LIVERY, c)
        quad(m, x0, foot + 0.1, x1, cap, z - 0.022, DARK, PLASTIC, 0.9)
        for x in (a + 0.05, b - 0.05):
            for y in (band + 0.05, cap - 0.06):
                bolt(m, (x, y, z), "z", 0.006, 0.002, 0x9A9D9D)
    # The tube: an acrylic half-round in aluminium holders.
    n = 7 if kit.detail == 1 else 4
    prof = [(math.sin(math.pi * k / n - math.pi / 2) * 0.050, math.cos(math.pi * k / n - math.pi / 2) * 0.050) for k in range(n + 1)]
    m.grid([[(s * w, tube + u, z + 0.004 + v) for s in (-1, 1)] for u, v in prof], 0xFFFFFF, LIVERY, -ACCENT, sharp=1.2)
    m.box((-w, foot - 0.002, z - 0.06), (w, foot + 0.006, z + 0.012), STEEL, METAL, 0.45, skip="-x+x")
    m.box((-w, foot + 0.104, z - 0.03), (w, foot + 0.112, z + 0.016), STEEL, METAL, 0.45, skip="-x+x")
    for x in (-0.6, 0.6):
        m.box((x - 0.012, foot - 0.002, z), (x + 0.012, foot + 0.112, z + 0.060), STEEL, METAL, 0.42, bevel=0.003)
    # The cap: a folded sheet, falling inwards, with its cover straps.
    m.poly([(-w, cap - 0.03, z + 0.012), (w, cap - 0.03, z + 0.012), (w, cap, z + 0.012), (-w, cap, z + 0.012)], 0xE8E8E8, LIVERY, FIRST)
    m.poly([(-w, cap, z + 0.012), (w, cap, z + 0.012), (w, cap - 0.014, -0.26), (-w, cap - 0.014, -0.26)], 0xE8E8E8, LIVERY, FIRST)
    m.poly([(-w, 0.0, -0.26), (-w, cap - 0.014, -0.26), (w, cap - 0.014, -0.26), (w, 0.0, -0.26)], 0xB9BCBC, METAL, 0.5)
    m.box((-0.05, cap - 0.012, -0.262), (0.05, cap + 0.003, z + 0.015), 0xDADADA, LIVERY, FIRST, bevel=0.002)
    # The return under the edge, where the soffit's planks end in a channel.
    m.poly([(-w, foot, -0.20), (w, foot, -0.20), (w, foot, z - 0.05), (-w, foot, z - 0.05)], 0xE4E6E4, LIVERY, WHITE)
    m.poly([(-w, foot + 0.05, -0.20), (w, foot + 0.05, -0.20), (w, foot, -0.20), (-w, foot, -0.20)], 0xA8AAA8, LIVERY, WHITE)


def corner(m, far=False):
    """The rounded post where two sides of the band meet; its middle on the roof's corner."""
    foot, cap, r = -SLAB - 0.03, 0.13, 0.092
    n = 6 if far else 20
    m.lathe([(r, foot + 0.235), (r, cap)], 0xFFFFFF, n, LIVERY, FIRST)
    m.lathe([(r + 0.006, foot + 0.112), (r + 0.006, foot + 0.235)], 0xFFFFFF, n, LIVERY, SECOND)
    m.lathe([(0, foot), (r * 0.9, foot), (r + 0.030, foot + 0.02), (r + 0.036, foot + 0.055), (r + 0.030, foot + 0.09), (r + 0.004, foot + 0.112)], 0xFFFFFF, n, LIVERY, -ACCENT, sharp=1.0)
    m.lathe([(r + 0.012, cap - 0.03), (r + 0.012, cap), (0, cap + 0.004)], 0xE8E8E8, n, LIVERY, FIRST)


def mark(m, brand, x, y, r, z, raised):
    """The brand's sign: a spark, a compass needle, a lime leaf or a road to the horizon."""
    far = kit.detail < 1
    disc(m, x, y, z, r, 0xFFFFFF, LIVERY, -SECOND if brand != 3 else -ACCENT, 28)
    if not far and raised:
        m.move((x, y, 0), rot("x", math.pi / 2))
        m.lathe([(r, 0), (r, z)], 0xCFCFCF, 28, LIVERY, SECOND)
        m.move()
    z += 0.004
    if brand == 0:
        tip = [(math.cos(0.35 + math.tau * k / 8) * r * (0.24 if k % 2 else 0.86), math.sin(0.35 + math.tau * k / 8) * r * (0.24 if k % 2 else 0.86)) for k in range(8)]
        for a, b in zip(tip, tip[1:] + tip[:1]):
            m.poly([(x, y, z), (x + a[0], y + a[1], z), (x + b[0], y + b[1], z)], 0xFFFFFF, LIVERY, -FIRST)
    elif brand == 1:
        for s, c in ((1, FIRST), (-1, ACCENT)):
            for side in (1, -1):
                p = [(0, s * r * 0.84), (side * r * 0.30, 0), (0, 0)]
                p = p if side * s < 0 else p[::-1]
                m.poly([(x + u, y + v, z) for u, v in p], 0xFFFFFF if side > 0 else 0xB0B0B0, LIVERY, -c)
    elif brand == 2:
        # A heart with a stalk, as a lime leaf is.
        p = []
        for k in range(14 if far else 26):
            t = math.tau * k / (14 if far else 26)
            p.append((0.046 * 16 * math.sin(t) ** 3, 0.046 * (13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t))))
        for a, b in zip(p, p[1:] + p[:1]):
            m.poly([(x, y, z), (x - r * a[0], y - r * a[1], z), (x - r * b[0], y - r * b[1], z)][::1 if a[0] * b[1] - a[1] * b[0] > 0 else -1], 0xFFFFFF, LIVERY, -FIRST)
        quad(m, x - r * 0.035, y - r * 0.5, x + r * 0.035, y + r * 0.88, z + 0.002, 0xFFFFFF, LIVERY, -SECOND)
    else:
        m.poly([(x - r * 0.62, y - r * 0.62, z), (x + r * 0.62, y - r * 0.62, z), (x + r * 0.10, y + r * 0.34, z), (x - r * 0.10, y + r * 0.34, z)], 0xFFFFFF, LIVERY, -FIRST)
        for a, b in ((-0.55, -0.32), (-0.18, 0.02), (0.12, 0.27)):
            quad(m, x - r * 0.05, y + r * a, x + r * 0.05, y + r * b, z + 0.002, 0xFFFFFF, LIVERY, -SECOND)
        quad(m, x - r * 0.72, y + r * 0.40, x + r * 0.72, y + r * 0.50, z, 0xFFFFFF, LIVERY, -FIRST)


NAMES = ("JISKRA", "SEVER", "LÍPA", "DÁLKA")


def sign(m, brand, far=False):
    """The name in lit letters 0.4 m tall, with its mark; the middle of the sign at 0, 0."""
    size, text = 0.50, NAMES[brand]
    wide = {0: 1.90, 1: 1.80, 2: 1.28, 3: 1.76}[brand]
    r = 0.27
    left = -(wide + 0.16 + 2 * r) / 2
    mark(m, brand, left + r, 0.0, r, 0.045, not far)
    x = left + 2 * r + 0.16
    keep = kit.detail
    kit.detail = 1.0
    m.text(text, size, (x, -0.18, 0.022), 0xFFFFFF, "Arial Black.ttf", "LEFT", LIVERY, -SECOND, 0.0 if far or keep < 1 else 0.05)
    kit.detail = keep


# ------------------------------------------------------------------ under the roof

def planks(m, n, far=False):
    """A metre of the ceiling: sheet planks 20 cm wide on hidden rails. y = 0 is the slab."""
    w = 0.2
    for k in range(n):
        a = -n * w / 2 + w * k
        c = shade(0xF2F3F1, (0.97, 1.0, 0.94, 0.99, 0.96)[k % 5])
        y = -0.030
        if far:
            m.poly([(a, y, 0.5), (a, y, -0.5), (a + w, y, -0.5), (a + w, y, 0.5)], shade(c, 0.95), LIVERY, WHITE)
            continue
        e, g = 0.004, 0.007
        P = [(a, y + 0.022), (a + g, y + 0.022), (a + g, y + e), (a + g + e, y), (a + w - e, y), (a + w, y + e)]
        for (x0, y0), (x1, y1), tone in zip(P, P[1:], (0.10, 0.35, 0.85, 1.0, 0.85)):
            m.poly([(x0, y0, 0.5), (x0, y0, -0.5), (x1, y1, -0.5), (x1, y1, 0.5)], shade(c, tone), LIVERY, WHITE)
        for z in (0.4992, -0.4992):  # the butt joint
            m.poly([(a + g, y - 0.0006, z + 0.0006), (a + g, y - 0.0006, z - 0.0006), (a + w, y - 0.0006, z - 0.0006), (a + w, y - 0.0006, z + 0.0006)], 0x3A3B3B, PLASTIC, 0.8)


def lamp(m, far=False):
    """A square light let into the ceiling: a sheet frame, a dished reflector, the glass."""
    y, a, b = -0.032, 0.235, 0.185
    if far:
        m.poly([(-a, y - 0.004, a), (-a, y - 0.004, -a), (a, y - 0.004, -a), (a, y - 0.004, a)], 0xD5D7D6, LIVERY, WHITE)
        m.poly([(-b, y - 0.008, b), (-b, y - 0.008, -b), (b, y - 0.008, -b), (b, y - 0.008, b)], 0xFFFFFF, LIVERY, -WHITE)
        return
    for k in range(4):
        m.move((0, 0, 0), rot("y", math.pi / 2 * k))
        m.poly([(-a, y - 0.012, a), (-b, y - 0.014, b), (b, y - 0.014, b), (a, y - 0.012, a)], 0xD5D7D6, METAL, 0.5)
        m.poly([(-a, y + 0.01, a), (-a, y - 0.012, a), (a, y - 0.012, a), (a, y + 0.01, a)], 0xC5C7C6, METAL, 0.5)
        m.poly([(-b, y - 0.014, b), (-b * 0.72, y + 0.008, b * 0.72), (b * 0.72, y + 0.008, b * 0.72), (b, y - 0.014, b)], 0xE2E2E2, LIVERY, -WHITE)
        bolt(m, (a - 0.02, y - 0.013, a - 0.02), "y", 0.006, -0.002, 0x8D9090)
    m.move()
    c = b * 0.72
    for i in range(3):  # three tubes behind ribbed glass
        z = -c + (i + 0.5) * 2 * c / 3
        t = c / 3
        m.poly([(-c, y + 0.008, z + t), (-c, y + 0.008, z - t), (c, y + 0.008, z - t), (c, y + 0.008, z + t)], (0xFFFFFF, 0xF2F2F2, 0xFFFFFF)[i], LIVERY, -WHITE)
        m.poly([(-c, y + 0.006, z + 0.02), (-c, y + 0.006, z - 0.02), (c, y + 0.006, z - 0.02), (c, y + 0.006, z + 0.02)], 0xFFFFFF, LIVERY, -WHITE)


# ------------------------------------------------------------------ columns

COLUMN = 0.215


def extinguisher(m, x, y, z, turn):
    """Hangs on the column in its bracket: x, y, z the back of its foot, before the turn."""
    red = 0x9E1210
    m.box((x - 0.035, y + 0.10, z), (x + 0.035, y + 0.50, z + 0.008), 0x2A2B2C, RUSTY, 0.55, bevel=0.002)
    m.move(turn @ np.array((x, y, z + 0.085)), turn)
    m.lathe([(0, 0.0), (0.060, 0.0), (0.074, 0.012), (0.075, 0.05), (0.075, 0.40), (0.066, 0.445), (0.040, 0.475), (0.021, 0.485), (0.021, 0.505), (0, 0.505)], red, 18, PAINT, 0.3)
    m.lathe([(0.0765, 0.0), (0.0765, 0.022)], 0x141414, 18, PLASTIC, 0.6)
    m.lathe([(0.0775, 0.36), (0.0775, 0.385)], 0x2A2B2C, 18, METAL, 0.5)
    m.patch(None, 0.0758, 0.0, 0.14, 0.13, 0.17, 0xEDEBE2, 5, mat=PAPER, param=0.5)
    for k in range(4):
        m.patch(None, 0.0772, 0.0, 0.155 + 0.034 * k, 0.10, 0.012 if k else 0.022, 0xA51613 if k == 3 else 0x8A8A88, 4, mat=PAPER, param=0.5)
    m.box((-0.016, 0.505, -0.012), (0.016, 0.545, 0.03), 0x1B1C1D, METAL, 0.5, bevel=0.003)
    for y0, d in ((0.545, 0.012), (0.565, 0.035)):
        m.poly([(-0.012, y0, -0.01), (0.012, y0, -0.01), (0.012, y0 + d, 0.115), (-0.012, y0 + d, 0.115)][::-1], 0x202122, METAL, 0.45)
        m.poly([(-0.012, y0, -0.01), (0.012, y0, -0.01), (0.012, y0 + d, 0.115), (-0.012, y0 + d, 0.115)], 0x202122, METAL, 0.45)
    m.tube(smooth([(0.018, 0.522, 0.01), (0.07, 0.52, 0.02), (0.105, 0.42, 0.02), (0.097, 0.24, 0.02), (0.088, 0.13, 0.02)], 5), 0.0085, 0x121314, 8, RUBBER, 0.6)
    m.tube([(0.088, 0.14, 0.02), (0.084, 0.045, 0.02)], [0.011, 0.017], 0x121314, 8, PLASTIC, 0.5)
    m.move((0, 0, 0), turn)


def bans(m, y, z):
    """No smoking, engine off, no telephone: three round signs on an aluminium plate."""
    m.box((-0.115, y, z), (0.115, y + 0.66, z + 0.004), 0xEDEEEC, PAINT, 0.4, bevel=0.001)
    for s in (-0.16, 0.16):
        m.box((s * 0.4 - 0.012, y + 0.1, z - 0.05), (s * 0.4 + 0.012, y + 0.12, z), STEEL, METAL, 0.45)
    q = z + 0.005
    for k in range(3):
        cy = y + 0.115 + 0.215 * k
        disc(m, 0, cy, q, 0.098, 0xFFFFFF, PAINT, 0.4, 24)
        ink = 0x101114
        if k == 2:  # a cigarette
            quad(m, -0.055, cy - 0.012, 0.030, cy + 0.008, q + 0.0008, ink)
            quad(m, 0.034, cy - 0.012, 0.054, cy + 0.008, q + 0.0008, ink)
            m.poly([(0.040, cy + 0.018, q + 0.0008), (0.046, cy + 0.018, q + 0.0008), (0.056, cy + 0.045, q + 0.0008), (0.050, cy + 0.045, q + 0.0008)], ink)
        elif k == 1:  # a car from the side
            m.poly([(-0.062, cy - 0.020, q + 0.0008), (0.062, cy - 0.020, q + 0.0008), (0.062, cy + 0.004, q + 0.0008), (-0.062, cy + 0.004, q + 0.0008)], ink)
            m.poly([(-0.040, cy + 0.004, q + 0.0008), (0.036, cy + 0.004, q + 0.0008), (0.020, cy + 0.030, q + 0.0008), (-0.024, cy + 0.030, q + 0.0008)], ink)
            for s in (-0.036, 0.036):
                disc(m, s, cy - 0.022, q + 0.0012, 0.014, ink, n=12)
        else:  # a telephone
            quad(m, -0.022, cy - 0.050, 0.022, cy + 0.046, q + 0.0008, ink)
            quad(m, -0.016, cy - 0.020, 0.016, cy + 0.036, q + 0.0012, 0xE9ECEE)
        disc(m, 0, cy, q + 0.0016, 0.098, 0xB01310, PAINT, 0.4, 28, 0.078)
        a = math.pi / 4
        d, n = (math.cos(a) * 0.082, -math.sin(a) * 0.082), (math.sin(a) * 0.009, math.cos(a) * 0.009)
        m.poly([(-d[0] - n[0], cy - d[1] - n[1], q + 0.002), (d[0] - n[0], cy + d[1] - n[1], q + 0.002), (d[0] + n[0], cy + d[1] + n[1], q + 0.002), (-d[0] + n[0], cy - d[1] + n[1], q + 0.002)], 0xB01310)


def column_(m, far=False):
    """The lower 3 m of a round steel column in aluminium cladding, on its island."""
    r, top = COLUMN, 3.0
    if far:
        m.lathe([(r, -0.05), (r, 2.15)], 0xFFFFFF, 8, LIVERY, WHITE)
        m.lathe([(r + 0.006, 2.15), (r + 0.006, 2.80)], 0xFFFFFF, 8, LIVERY, FIRST)
        m.lathe([(r, 2.80), (r, top)], 0xFFFFFF, 8, LIVERY, WHITE)
        return
    n = 28
    m.lathe([(r + 0.022, -0.06), (r + 0.022, 0.175), (r + 0.004, 0.19)], 0x55585A, n, RUBBER, 0.8)
    m.lathe([(r + 0.004, 0.17), (r + 0.004, 0.46)], 0xB9BCBB, n, BRUSHED, 0.35)
    m.lathe([(r + 0.004, 0.46), (r, 0.463)], 0x707474, n, METAL, 0.5)
    m.lathe([(r, 0.463), (r, 1.496)], 0xFFFFFF, n, LIVERY, WHITE)
    m.lathe([(r - 0.004, 1.496), (r - 0.004, 1.504)], 0x232526, n, PLASTIC, 0.8)
    m.lathe([(r, 1.504), (r, top)], 0xFFFFFF, n, LIVERY, WHITE)
    # Two upright joints of the cladding, and its rivets.
    for a in (0.62, 0.62 + math.pi):
        m.patch(None, r + 0.0006, a, 0.463, 0.006, 1.03, 0x3B3E3F, 1, mat=PLASTIC, param=0.8)
        m.patch(None, r + 0.0006, a, 1.504, 0.006, 1.49, 0x3B3E3F, 1, mat=PLASTIC, param=0.8)
    # The livery's band with the thin accent below it.
    m.lathe([(r, 2.150), (r + 0.007, 2.155), (r + 0.007, 2.795), (r, 2.80)], 0xFFFFFF, n, LIVERY, FIRST)
    m.lathe([(r + 0.004, 2.105), (r + 0.004, 2.150)], 0xFFFFFF, n, LIVERY, ACCENT)
    # Where the pipe down from the roof's gully comes out, and the hatch to clean it.
    m.patch(None, r + 0.0015, 0.0, 0.56, 0.155, 0.23, 0xD6D8D7, 6, mat=PAINT, param=0.4)
    m.patch(None, r + 0.0008, 0.0, 0.553, 0.167, 0.244, 0x55595A, 6, mat=PLASTIC, param=0.8)
    for y in (0.585, 0.765):
        m.move((0, y, r + 0.0015))
        bolt(m, (0.058, 0, -0.003), "z", 0.006, 0.003, 0x8A8D8D)
        m.move()
    # Scrapes from car doors and bumpers, down to the primer.
    rnd = random.Random(12)
    for _ in range(13):
        a, y, w = rnd.uniform(0, math.tau), rnd.choice((rnd.uniform(0.5, 0.75), rnd.uniform(0.9, 1.15))), rnd.uniform(0.05, 0.19)
        m.patch(None, r + 0.0022, a, y, w, rnd.uniform(0.0012, 0.004), rnd.choice((0xA8ABAA, 0x8C8F8E, 0x9A6A60, 0xB9BCBB)), 6, tilt=rnd.uniform(-0.12, 0.12), mat=PAINT, param=0.7)
    for turn in (0, math.pi):
        m.move((0, 0, 0), rot("y", turn))
        bans(m, 1.30, r + 0.05)
        m.move()
    # The extinguisher on the side away from the pumps, under its sign.
    side = rot("y", -math.pi / 2)
    m.move((0, 0, 0), side)
    extinguisher(m, 0, 0.62, r + 0.002, side)
    m.box((-0.085, 1.32, r + 0.012), (0.085, 1.49, r + 0.016), 0xA51613, PAINT, 0.4, bevel=0.001)
    quad(m, -0.018, 1.35, 0.018, 1.43, r + 0.0170, 0xF4F4F0)
    quad(m, -0.010, 1.43, 0.010, 1.445, r + 0.0170, 0xF4F4F0)
    m.poly([(-0.010, 1.447, r + 0.0170), (0.010, 1.447, r + 0.0170), (0.050, 1.462, r + 0.0170), (0.046, 1.470, r + 0.0170), (-0.010, 1.458, r + 0.0170)], 0xF4F4F0)
    m.box((-0.006, 1.33, r - 0.01), (0.006, 1.47, r + 0.012), STEEL, METAL, 0.45)
    m.move()


def shaft(m, far=False):
    """The column above that, 1 m tall, stretched up into the ceiling, with a trim ring."""
    r = COLUMN
    if far:
        m.lathe([(r, 0), (r, 1)], 0xFFFFFF, 8, LIVERY, WHITE)
        return
    m.lathe([(r, 0), (r, 1.0)], 0xFFFFFF, 28, LIVERY, WHITE)
    m.lathe([(r + 0.05, 0.985), (r + 0.05, 0.972), (r, 0.968)][::-1], 0xD2D5D4, 28, PAINT, 0.4)
    for a in (0.62, 0.62 + math.pi):
        m.patch(None, r + 0.0006, a, 0.0, 0.006, 0.96, 0x3B3E3F, 1, mat=PLASTIC, param=0.8)


# ------------------------------------------------------------------ the island

def island(m, half, far=False):
    """A raised pavement with round ends, 1.15 m wide: a steel-edged kerb and concrete inside."""
    r, h = 0.575, 0.16
    n = 3 if far else 10 if kit.detail == 1 else 6
    line = []
    for s in (1, -1):
        for k in range(n + 1):
            a = -math.pi / 2 + math.pi * k / n + (0 if s > 0 else math.pi)
            line.append((s * (half - r) + r * math.cos(a), r * math.sin(a)))
    k = len(line)
    at = lambda i, inset, y: (line[i % k][0] * (1 - inset / half), y, -line[i % k][1] * (1 - inset / r))
    if far:
        for i in range(k):
            m.poly([at(i, 0, -0.25), at(i + 1, 0, -0.25), at(i + 1, 0, h), at(i, 0, h)], 0xBEBAB0, STONE)
        m.poly([at(i, 0, h) for i in range(k)], 0xB5B1A7, STONE)
        return
    rows = ((0.0, -0.25), (0.0, h - 0.055), (-0.006, h - 0.055), (-0.006, h - 0.006), (0.0, h), (0.055, h), (0.058, h - 0.006), (0.066, h - 0.006))
    tones = (0xB3AFA5, 0x6E7071, 0x9A9D9C, 0xB9BCBA, 0xA4A7A6, 0x3A3B3B, 0x77746C)
    kinds = ((STONE, 0.5), (METAL, 0.5), (RUSTY, 0.62), (METAL, 0.35), (METAL, 0.42), (PLASTIC, 0.9), (STONE, 0.5))
    for (d0, y0), (d1, y1), c, (mat, param) in zip(rows, rows[1:], tones, kinds):
        for i in range(k):
            m.poly([at(i, d0, y0), at(i + 1, d0, y0), at(i + 1, d1, y1), at(i, d1, y1)], c, mat, param)
    # Concrete in fields, with a trowelled edge.
    m.poly([at(i, 0.066, h - 0.006) for i in range(k)], 0xB0ACA2, YARD, 0.5)
    for x in ((-half + 1.05, 0.0, half - 1.05) if half > 2.5 else (0.0,)):
        m.box((x - 0.005, h - 0.007, -r + 0.07), (x + 0.005, h - 0.0045, r - 0.07), 0x35342F, STONE, skip="-y")
    # Yellow and black on the ends of the kerb, half of it worn off by tyres.
    rnd = random.Random(5)
    for i in range(k):
        if abs(line[i][0]) < half - r - 0.01 or abs(line[(i + 1) % k][0]) < half - r - 0.01:
            continue
        c = (0xC79A17, 0x1D1D1C)[i % 2]
        lo = h - 0.13 + rnd.uniform(0, 0.03)
        m.poly([at(i, -0.0014, lo), at(i + 1, -0.0014, lo + rnd.uniform(-0.01, 0.02)), at(i + 1, -0.0014, h - 0.057), at(i, -0.0014, h - 0.057)], c, RUSTY, 0.66)
    weeds(m, 17, [(-half * 0.55, r + 0.01), (half * 0.3, r + 0.012), (half * 0.72, -r - 0.01), (-half * 0.2, -r - 0.012), (half + 0.005, 0.12)])


def guard(m, far=False):
    """A hoop of steel pipe before the end of an island; it spans z."""
    r = 0.044
    path = [(0, -0.20, -0.42), (0, 0.62, -0.42), (0, 0.80, -0.36), (0, 0.86, -0.24), (0, 0.86, 0.24), (0, 0.80, 0.36), (0, 0.62, 0.42), (0, -0.20, 0.42)]
    if far:
        m.tube([path[0], path[1], path[3], path[4], path[6], path[7]], r, 0xC79A17, 4, PAINT, 0.5, caps=False)
        return
    line = [path[0], (0, 0.30, -0.42)] + smooth(path[1:-1], 5) + [(0, 0.30, 0.42), path[-1]]
    m.tube(line, r, 0xC99A14, 14, RUSTY, 0.64)
    for z in (-0.42, 0.42):
        m.move((0, 0, z))
        for y in (0.22, 0.42):  # bands of black
            m.lathe([(r + 0.001, y), (r + 0.001, y + 0.10)], 0x1A1A19, 14, RUSTY, 0.62)
        m.lathe([(0.10, 0.0), (0.10, 0.010), (r + 0.004, 0.012), (r + 0.004, 0.02), (r, 0.02)], 0x8A8D8C, 14, RUSTY, 0.6)
        for k in range(4):
            a = math.pi / 4 + math.pi / 2 * k
            bolt(m, (0.077 * math.cos(a), 0.010, 0.077 * math.sin(a)), "y", 0.010, 0.010)
        m.move()


# ------------------------------------------------------------------ the pump

FUELS = ((0x0E7A3C, "95", "E5"), (0x0B5BA8, "98", "E5"), (0x15171A, "D", "B7"), (0xB5121B, "D+", "B7"))


def nozzle(m, x, y, z, colour):
    """Hangs in its boot, spout down and back into the pump; its handle and lever stand out."""
    k = (0, 0, 0)
    m.tube(smooth([(x, y - 0.16, z - 0.035), (x, y - 0.07, z + 0.004), (x, y + 0.01, z + 0.030)], 3), 0.0105, 0xA9ADAD, 10, METAL, 0.3)
    m.tube([(x, y - 0.045, z + 0.012), (x, y + 0.012, z + 0.034)], [0.026, 0.021], colour, 10, PLASTIC, 0.5)
    m.tube(smooth([(x, y + 0.005, z + 0.032), (x, y + 0.055, z + 0.052), (x, y + 0.115, z + 0.058), (x, y + 0.185, z + 0.046)], 3), [0.024] * 3 + [0.021] * 3 + [0.016] * 4 if kit.detail == 1 else 0.020, colour, 10, PLASTIC, 0.55)
    if kit.detail < 1:
        return
    m.tube(smooth([(x, y + 0.020, z + 0.068), (x, y + 0.055, z + 0.092), (x, y + 0.125, z + 0.092), (x, y + 0.165, z + 0.064)], 3), 0.0055, 0x2B2D2E, 6, METAL, 0.4)
    m.tube(smooth([(x, y + 0.030, z + 0.060), (x, y + 0.075, z + 0.076), (x, y + 0.120, z + 0.074)], 3), 0.006, 0x1A1B1C, 6, PLASTIC, 0.5)


def boot(m, x, y, z, w=0.092):
    """The pocket that a nozzle hangs in."""
    a, b = y - 0.20, y + 0.03
    deep = z - 0.075
    for p, c in (([(x - w / 2, a, deep), (x + w / 2, a, deep), (x + w / 2, b, deep), (x - w / 2, b, deep)], 0x0A0B0C),
                 ([(x - w / 2, a, z), (x - w / 2, a, deep), (x - w / 2, b, deep), (x - w / 2, b, z)][::-1], 0x202224),
                 ([(x + w / 2, a, deep), (x + w / 2, a, z), (x + w / 2, b, z), (x + w / 2, b, deep)][::-1], 0x202224),
                 ([(x - w / 2, a, z), (x + w / 2, a, z), (x + w / 2, a, deep), (x - w / 2, a, deep)], 0x2A2C2E),
                 ([(x - w / 2, b, deep), (x + w / 2, b, deep), (x + w / 2, b, z), (x - w / 2, b, z)], 0x151617)):
        m.poly(p, c, PLASTIC, 0.6)


def pump_side(m, kinds, side, seed):
    """One side of the pump, seen by the driver: display and terminal left, the hoses right."""
    z = 0.265
    rnd = random.Random(seed)
    n = len(kinds)
    # Left tower: cabinet below, terminal and display above.
    m.box((-0.60, 0.20, 0.0), (-0.045, 0.90, z), 0xFFFFFF, LIVERY, FIRST, bevel=0.012, skip="-z")
    m.box((-0.60, 0.90, 0.0), (-0.045, 0.925, z + 0.004), 0xFFFFFF, LIVERY, ACCENT, bevel=0.003, skip="-z")
    m.box((-0.575, 0.925, 0.0), (-0.07, 1.62, z - 0.02), 0xC6CACB, BRUSHED, 0.38, bevel=0.006, skip="-z")
    # The cabinet's door: a shadow joint, two locks and the maker's plate.
    for x0, y0, x1, y1 in ((-0.565, 0.235, -0.080, 0.240), (-0.565, 0.865, -0.080, 0.870), (-0.565, 0.240, -0.560, 0.865), (-0.085, 0.240, -0.080, 0.865)):
        quad(m, x0, y0, x1, y1, z + 0.0007, 0x101112, PLASTIC, 0.8)
    for y in (0.33, 0.77):
        disc(m, -0.545, y, z + 0.0015, 0.011, 0x9DA1A1, METAL, 0.4, 12)
    quad(m, -0.22, 0.27, -0.10, 0.33, z + 0.0012, 0xC9CCCA, METAL, 0.4)
    for k in range(3):
        quad(m, -0.212, 0.281 + 0.015 * k, -0.212 + rnd.uniform(0.05, 0.1), 0.286 + 0.015 * k, z + 0.0018, 0x2C2E30, PAPER)
    # Display: a black pane, pale fields with figures in it, a printed scale of words.
    d = z - 0.0185
    m.box((-0.555, 1.215, d - 0.01), (-0.090, 1.600, d + 0.012), 0x141618, PLASTIC, 0.35, bevel=0.004, skip="-z")
    e = d + 0.0125
    for y, h, places, gaps, word in ((1.475, 0.072, range(16, 22), (19,), "Kč"), (1.355, 0.072, range(22, 26), (23,), "litrů"), (1.245, 0.052, range(26, 30), (27,), "Kč / litr")):
        quad(m, -0.525, y - 0.014, -0.215, y + h + 0.014, e + 0.0004, 0x8FA17C, LAMP, 0.5)
        w = h * 0.52 * 1.42
        x = -0.228 - len(places) * w - 0.09 * h * 1.0
        digits(m, places, x, y, h, e + 0.001, 0x0C0D0C, True, gaps)
        words(m, word, 0.030, (-0.200, y + 0.012, e), 0xE9EBE8, PAPER, 0.5, align="LEFT")
    # The card terminal: screen, reader, keypad and slot, and the paper's outlet.
    t = z - 0.0195
    m.box((-0.545, 0.950, t), (-0.300, 1.190, t + 0.022), 0x24272A, PLASTIC, 0.45, bevel=0.005, skip="-z")
    quad(m, -0.525, 1.105, -0.415, 1.172, t + 0.0225, 0x2C5C86, LAMP, 0.7)
    quad(m, -0.525, 1.105, -0.415, 1.172, t + 0.0222, 0x26394A, GLASS, 0.2)
    for i in range(4):
        for k in range(3):
            c = {0: 0x9C1C18, 1: 0xC8A21C, 2: 0x2E8B3A}[k] if i == 0 else 0xB9BDBD
            x, y = -0.522 + 0.036 * k, 0.962 + 0.033 * i
            m.box((x, y, t + 0.022), (x + 0.028, y + 0.024, t + 0.0265), c, METAL if i else PLASTIC, 0.4, bevel=0.002, skip="-z")
    for k in range(4):  # where to hold the card: four waves
        r0 = 0.012 + 0.009 * k
        pts = [(-0.372 + r0 * math.cos(a), 1.140 + r0 * math.sin(a), t + 0.0228) for a in (-0.7, -0.35, 0, 0.35, 0.7)]
        for p, q in zip(pts, pts[1:]):
            s = 0.0032
            m.poly([p, q, (q[0] - s, q[1], q[2]), (p[0] - s, p[1], p[2])], 0xE9ECEE, PAPER)
    m.box((-0.398, 0.985, t + 0.021), (-0.316, 1.003, t + 0.034), 0x0B0C0D, PLASTIC, 0.5, bevel=0.003, skip="-z")
    quad(m, -0.394, 0.992, -0.320, 0.996, t + 0.0345, 0x3FA34D, LAMP, 0.9)
    m.box((-0.270, 0.955, t), (-0.100, 1.075, t + 0.014), 0x3A3E41, METAL, 0.45, bevel=0.004, skip="-z")
    quad(m, -0.250, 0.985, -0.120, 0.993, t + 0.0145, 0x060606, PLASTIC, 0.9)
    m.poly([(-0.225, 0.990, t + 0.015), (-0.160, 0.990, t + 0.015), (-0.160, 0.945, t + 0.030), (-0.225, 0.945, t + 0.030)][::-1], 0xF1F1EC, PAPER, 0.6)
    words(m, "ÚČTENKA", 0.018, (-0.185, 1.045, t + 0.0145), 0xE6E8E6, PAPER)
    # Stickers: the yearly check, the age of the paint shows round them.
    disc(m, -0.150, 1.140, t + 0.0008, 0.030, 0xE9E6D8, PAPER, 0.5, 18)
    disc(m, -0.150, 1.140, t + 0.0012, 0.025, 0x2E8FA3, PAPER, 0.5, 18, 0.015)
    # Right part: a skirt, the back wall with a pocket for every nozzle, the labels.
    m.box((-0.045, 0.20, 0.0), (0.60, 0.62, z - 0.055), 0xFFFFFF, LIVERY, FIRST, bevel=0.010, skip="-z")
    q = z - 0.075
    for i, k in enumerate(kinds):
        x = 0.0 + 0.555 * (i + 0.5) / n
        w = 0.555 / n
        colour, name, kind = FUELS[k]
        a, b = x - w / 2, x + w / 2
        # The wall round the pocket, in four pieces.
        for x0, y0, x1, y1 in ((a, 0.60, b, 0.80), (a, 1.03, b, 1.625), (a, 0.80, x - 0.046, 1.03), (x + 0.046, 0.80, b, 1.03)):
            quad(m, x0, y0, x1, y1, q, 0x4B5053, PAINT, 0.45)
        boot(m, x, 1.0, q)
        m.box((x - 0.060, 0.785, q), (x + 0.060, 0.800, q + 0.016), colour, PLASTIC, 0.5, bevel=0.003, skip="-z")
        nozzle(m, x, 0.985, q - 0.004, colour if k != 2 else 0x1D1F21)
        # Colour field with the kind of fuel, and the round or square sign the law asks for.
        quad(m, a + 0.006, 1.255, b - 0.006, 1.585, q + 0.001, colour, PAINT, 0.4)
        words(m, name, 0.105 if len(name) < 2 else 0.088, (x, 1.475, q + 0.002), 0xF6F6F2, PAPER)
        if kind[0] == "E":
            disc(m, x, 1.385, q + 0.002, 0.041, 0xF6F6F2, PAPER, 0.5, 20, 0.035)
        else:
            for x0, y0, x1, y1 in ((-0.038, -0.038, 0.038, -0.032), (-0.038, 0.032, 0.038, 0.038), (-0.038, -0.032, -0.032, 0.032), (0.032, -0.032, 0.038, 0.032)):
                quad(m, x + x0, 1.385 + y0, x + x1, 1.385 + y1, q + 0.002, 0xF6F6F2, PAPER)
        words(m, kind, 0.040, (x, 1.371, q + 0.002), 0xF6F6F2, PAPER)
        for s, l in ((0, 0.075), (1, 0.055)):
            quad(m, x - l / 2, 1.300 - 0.016 * s, x + l / 2, 1.306 - 0.016 * s, q + 0.002, 0xF6F6F2, PAPER)
        # The hose: out of the head, down in a loop and up to the nozzle's handle.
        low = 0.40 + rnd.uniform(-0.04, 0.05)
        out = q + 0.165 + rnd.uniform(-0.01, 0.02)
        side = rnd.uniform(-0.020, 0.020)
        line = [(x + 0.030, 1.735, q + 0.055), (x + 0.032, 1.66, q + 0.085), (x + 0.034, 1.35, q + 0.150), (x + 0.036 + side, 0.80, out + 0.03), (x + 0.030 + side, low + 0.05, out + 0.01), (x + 0.008 + side, low, out - 0.02), (x - 0.016 + side, low + 0.07, out - 0.045), (x - 0.010, 0.90, q + 0.115), (x, 1.10, q + 0.082), (x, 1.168, q + 0.044)]
        m.tube(smooth(line, 4), 0.0125, 0x141516, 8, RUBBER, 0.55)
        if kit.detail == 1:
            m.tube([(x + 0.030, 1.775, q + 0.050), (x + 0.030, 1.700, q + 0.066)], 0.018, 0x8F9393, 10, METAL, 0.4)
            m.tube([(x + 0.0325, 1.64, q + 0.090), (x + 0.0330, 1.56, q + 0.106)], 0.0165, 0xB4B8B8, 10, METAL, 0.35)
    for i in range(1, n):  # thin joints between the fields
        x = 0.555 * i / n
        quad(m, x - 0.002, 1.255, x + 0.002, 1.585, q + 0.0016, 0x202224, PLASTIC, 0.8)
    # The head that bridges both, with the pump's number lit.
    m.box((-0.62, 1.62, 0.0), (0.60, 1.80, z - 0.030), 0xFFFFFF, LIVERY, WHITE, bevel=0.008, skip="-z")
    m.box((-0.64, 1.80, 0.0), (0.62, 2.18, z + 0.010), 0xFFFFFF, LIVERY, FIRST, bevel=0.014, skip="-z")
    m.box((-0.64, 1.785, 0.0), (0.62, 1.80, z + 0.016), 0xFFFFFF, LIVERY, -ACCENT, bevel=0.004, skip="-z")
    quad(m, -0.56, 1.86, -0.28, 2.12, z + 0.0112, 0xFFFFFF, LIVERY, -SECOND)
    for k, x in ((30, -0.545), (31, -0.445)):  # a single figure keeps to the right
        digits(m, (k + 2 * side,), x, 1.90, 0.18, z + 0.0125, 0x17181A, True)
    words(m, "SAMOOBSLUHA", 0.052, (0.16, 2.02, z + 0.0112), 0xF6F6F2, PAPER)
    words(m, "natankujte, zaplaťte u pokladny", 0.030, (0.16, 1.955, z + 0.0112), 0xF6F6F2, PAPER, font="Arial.ttf")
    words(m, "nebo kartou zde", 0.030, (0.16, 1.912, z + 0.0112), 0xF6F6F2, PAPER, font="Arial.ttf")


def pump(m, kinds, far=False):
    """A pump for four sorts on both sides, 1.25 m along the island and 2.2 m tall."""
    if far:
        m.box((-0.60, 0.16, -0.24), (0.60, 0.90, 0.24), 0xF4F4F4, LIVERY, FIRST, skip="-y")
        m.box((-0.58, 0.90, -0.20), (-0.05, 1.70, 0.20), 0xB9BDBE, METAL, 0.45, skip="-y")
        for s in (-1, 1):
            p = [(-0.53, 1.22), (-0.10, 1.22), (-0.10, 1.60), (-0.53, 1.60)]
            m.poly([(s * x, y, s * 0.205) for x, y in p] if s > 0 else [(-x, y, -0.205) for x, y in p], 0x1B1E20, PLASTIC, 0.4)
        m.box((-0.05, 0.90, -0.14), (0.58, 1.70, 0.14), 0x55595C, PAINT, 0.5, skip="-y")
        n = len(kinds)
        for s in (-1, 1):
            for i, k in enumerate(kinds):
                x = 0.555 * (i + 0.5) / n
                w = 0.05
                m.poly([(s * (x - w), 1.26, s * 0.146), (s * (x + w), 1.26, s * 0.146), (s * (x + w), 1.58, s * 0.146), (s * (x - w), 1.58, s * 0.146)], FUELS[k][0], PAINT, 0.4)
                m.poly([(s * (x - 0.014), 0.42, s * 0.29), (s * (x + 0.014), 0.42, s * 0.29), (s * (x + 0.014), 1.70, s * 0.20), (s * (x - 0.014), 1.70, s * 0.20)], 0x141516, RUBBER, 0.6)
        m.box((-0.64, 1.70, -0.27), (0.62, 2.18, 0.27), 0xFFFFFF, LIVERY, FIRST)
        return
    # The frame on the island: plinth, two posts at the right and the pipe chest between them.
    m.box((-0.60, 0.150, -0.25), (0.60, 0.200, 0.25), 0x232527, PLASTIC, 0.7, bevel=0.004)
    m.box((-0.045, 0.60, -0.186), (0.58, 1.63, 0.186), 0x3C4043, PAINT, 0.5, skip="-y+y-z+z")
    m.box((-0.045, 0.60, -0.108), (0.58, 1.63, 0.108), 0x1C1E20, PLASTIC, 0.6, skip="-y+y-x+x")  # nobody looks through it
    m.box((0.555, 0.60, -0.205), (0.60, 1.64, 0.205), 0xBFC3C4, BRUSHED, 0.35, bevel=0.004)
    for s in (0, 1):  # seen from the other side the hoses are on its right again
        m.move((0, 0, 0), rot("y", math.pi * s))
        pump_side(m, kinds, s, 3 + 3 * s)
        m.move()


# ------------------------------------------------------------------ beside the pump

def bin_set(m, far=False):
    """What stands between the pumps: a waste bin with its flap, the towel box, the bucket with
    a squeegee and a can of screen wash."""
    if far:
        m.box((-0.21, 0.16, -0.19), (0.21, 1.42, 0.19), 0x9FA4A4, METAL, 0.5, skip="-y")
        m.box((-0.212, 0.95, -0.192), (0.212, 1.18, 0.192), 0xFFFFFF, LIVERY, FIRST, skip="-y+y")
        return
    f = 0.16
    m.box((-0.20, f, -0.18), (0.20, f + 0.03, 0.18), 0x1D1F20, PLASTIC, 0.7)
    m.box((-0.215, f + 0.03, -0.19), (0.215, 1.27, 0.19), 0xBDC1C1, BRUSHED, 0.40, bevel=0.018)
    m.box((-0.225, 1.27, -0.20), (0.225, 1.42, 0.20), 0xFFFFFF, LIVERY, FIRST, bevel=0.022)
    for s in (0, math.pi):
        m.move((0, 0, 0), rot("y", s))
        z = 0.19
        # The bin's mouth, with a liner that shows.
        m.box((-0.15, 0.82, z - 0.01), (0.15, 1.00, z + 0.012), 0x2A2D2F, PLASTIC, 0.5, bevel=0.010, skip="-z")
        quad(m, -0.125, 0.845, 0.125, 0.975, z + 0.0125, 0x050505, PLASTIC, 0.9)
        rnd = random.Random(7 + round(s))
        edge = [(-0.125 + 0.025 * k, 0.848 + rnd.uniform(0.012, 0.040)) for k in range(11)]
        for (x0, y0), (x1, y1) in zip(edge, edge[1:]):
            m.poly([(x0, 0.846, z + 0.0135), (x1, 0.846, z + 0.0135), (x1, y1, z + 0.007), (x0, y0, z + 0.007)], 0x2F5C8C, PLASTIC, 0.35)
        quad(m, -0.190, f + 0.075, -0.186, 0.78, z + 0.0006, 0x17181A, PLASTIC, 0.8)
        quad(m, 0.186, f + 0.075, 0.190, 0.78, z + 0.0006, 0x17181A, PLASTIC, 0.8)
        quad(m, -0.190, 0.776, 0.190, 0.780, z + 0.0006, 0x17181A, PLASTIC, 0.8)
        disc(m, 0.150, 0.70, z + 0.002, 0.012, 0x6C7070, METAL, 0.4, 12)
        # Paper towels: a hatch, and the next sheet hanging out.
        m.box((-0.135, 1.075, z - 0.01), (0.135, 1.215, z + 0.008), 0xE6E8E6, PLASTIC, 0.4, bevel=0.008, skip="-z")
        quad(m, -0.105, 1.095, 0.105, 1.120, z + 0.0085, 0x0A0A0A, PLASTIC, 0.9)
        rows = [[(-0.070 + 0.035 * k, 1.108 - 0.045 * j, z + 0.010 + 0.022 * j + 0.006 * math.sin(k * 2.1 + j)) for k in range(5)] for j in range(4)][::-1]
        m.grid(rows, 0x6FA9CF, CLOTH, 0.5, back=True)
        words(m, "UTĚRKY", 0.030, (0, 1.165, z + 0.0085), 0x23272B, PAPER)
        words(m, "Děkujeme za návštěvu", 0.034, (0, 1.330, 0.2006), 0xF6F6F2, PAPER, font="Arial Bold.ttf")
        m.move()
    # The bucket hangs at the side; the squeegee stands in dirty water.
    m.move((-0.225 - 0.115, 0.74, 0.0))
    m.lathe([(0, 0), (0.082, 0), (0.088, 0.008), (0.104, 0.235), (0.112, 0.238), (0.112, 0.250), (0.100, 0.250), (0.086, 0.150)], 0x1E5A96, 20, PLASTIC, 0.5)
    m.lathe([(0.0905, 0.150), (0, 0.150)], 0x4A5347, 20, GLASS, 0.2)
    m.tube(smooth([(-0.045, 0.16, 0.02), (0.0, 0.33, 0.01), (0.055, 0.52, -0.01), (0.075, 0.60, -0.015)], 3), 0.0115, 0x23262A, 8, PLASTIC, 0.5)
    m.tube([(0.052, 0.51, -0.009), (0.079, 0.615, -0.016)], 0.0145, 0xB02018, 8, PLASTIC, 0.5)
    m.box((-0.085, 0.115, -0.09), (-0.030, 0.150, 0.13), 0x2A2D30, PLASTIC, 0.6, bevel=0.004)
    m.box((-0.080, 0.150, -0.085), (-0.050, 0.176, 0.125), 0xC4B443, CLOTH, 0.5, bevel=0.004)
    m.move()
    m.box((-0.345, 0.955, -0.115), (-0.215, 0.966, 0.115), 0x5C6062, METAL, 0.45, bevel=0.002)
    # A can of screen wash that someone put down on the island.
    m.move((-0.36, f, 0.03), rot("y", 0.3))
    m.box((-0.070, 0, -0.105), (0.070, 0.235, 0.105), 0x2B7FC0, PLASTIC, 0.4, bevel=0.020)
    m.box((-0.018, 0.232, 0.030), (0.018, 0.262, 0.075), 0xD8D8D4, PLASTIC, 0.4, bevel=0.004)
    m.tube(smooth([(0, 0.225, 0.020), (0, 0.275, 0.000), (0, 0.275, -0.060), (0, 0.225, -0.085)], 3), 0.011, 0x2B7FC0, 8, PLASTIC, 0.4)
    m.box((0.0702, 0.045, -0.080), (0.0712, 0.185, 0.080), 0xF0F0EA, PAPER, 0.5)
    m.move()


# ------------------------------------------------------------------ the price totem

ROWS = (("NATURAL 95", 0x0E7A3C), ("DIESEL", 0x15171A), ("NATURAL 98", 0x0B5BA8), ("LPG", 0xB57A08))


def service(m, k, x, y, s, z):
    """White squares with what else there is: the wash, coffee, the toilet, air."""
    m.box((x - s, y - s, z), (x + s, y + s, z + 0.003), 0xF2F2EE, PAINT, 0.4, skip="-z")
    ink, q = 0x1B2A44, z + 0.004
    if k == 0:
        quad(m, x - s * 0.66, y - s * 0.50, x + s * 0.66, y - s * 0.12, q, ink)
        m.poly([(x - s * 0.44, y - s * 0.12, q), (x + s * 0.44, y - s * 0.12, q), (x + s * 0.26, y + s * 0.22, q), (x - s * 0.26, y + s * 0.22, q)], ink)
        for i in range(4):
            quad(m, x + s * (-0.51 + 0.30 * i), y + s * 0.42, x + s * (-0.43 + 0.30 * i), y + s * 0.74, q, 0x2E8FC8)
    elif k == 1:
        m.poly([(x - s * 0.40, y - s * 0.40, q), (x + s * 0.22, y - s * 0.40, q), (x + s * 0.34, y + s * 0.18, q), (x - s * 0.52, y + s * 0.18, q)], ink)
        disc(m, x + s * 0.40, y - s * 0.08, q, s * 0.24, ink, n=14, inner=s * 0.13)
        quad(m, x - s * 0.62, y - s * 0.60, x + s * 0.44, y - s * 0.50, q, ink)
        for i in range(3):
            quad(m, x + s * (-0.35 + 0.22 * i), y + s * 0.34, x + s * (-0.29 + 0.22 * i), y + s * 0.66, q, ink)
    elif k == 2:
        words(m, "WC", s * 1.15, (x, y - s * 0.40, q), ink, PAINT)
    else:
        disc(m, x, y, q, s * 0.60, ink, n=20, inner=s * 0.34)
        disc(m, x, y, q, s * 0.12, ink, n=10)


def totem(m, far=False):
    """The price board by the road, 6.4 m tall, lit, the same from both sides."""
    w, t = 0.86, 0.19
    base, top = 0.30, 6.40
    if far:
        m.box((-w, 0.0, -t), (w, 1.55, t), 0xF4F4F4, LIVERY, SECOND, skip="-y+y")
        m.box((-w, 1.55, -t), (w, 4.85, t), 0xF4F4F4, LIVERY, SECOND, skip="-y+y")
        m.box((-w, 4.85, -t), (w, top, t), 0xFFFFFF, LIVERY, -FIRST, skip="-y")
        for s in (-1, 1):
            for k in range(4):
                y = 4.12 - 0.76 * k
                m.poly([(s * -0.74, y, s * (t + 0.004)), (s * 0.74, y, s * (t + 0.004)), (s * 0.74, y + 0.60, s * (t + 0.004)), (s * -0.74, y + 0.60, s * (t + 0.004))], 0x101214, PLASTIC, 0.4)
                m.poly([(s * -0.05, y + 0.14, s * (t + 0.008)), (s * 0.66, y + 0.14, s * (t + 0.008)), (s * 0.66, y + 0.46, s * (t + 0.008)), (s * -0.05, y + 0.46, s * (t + 0.008))], 0xC98A2A, LAMP, 0.5)
        return
    # A concrete foot with the steel plates, then the box.
    m.box((-1.05, -0.45, -0.42), (1.05, 0.10, 0.42), CEMENT, STONE, bevel=0.02, skip="-y")
    for s in (-1, 1):
        m.box((s * 0.62 - 0.16, 0.10, -0.26), (s * 0.62 + 0.16, 0.120, 0.26), 0x8A8E8D, RUSTY, 0.6, bevel=0.003)
        m.box((s * 0.62 - 0.07, 0.115, -0.07), (s * 0.62 + 0.07, base + 0.02, 0.07), 0x6F7473, RUSTY, 0.58)
        for a in (-0.12, 0.12):
            for b in (-0.21, 0.21):
                bolt(m, (s * 0.62 + a, 0.120, b), "y", 0.014, 0.022)
    m.box((-w, base, -t + 0.02), (w, top - 0.02, t - 0.02), 0xD8DAD8, LIVERY, SECOND, skip="-z+z")
    for s in (-1, 1):  # lit edges
        m.box((s * w, base + 0.02, -0.035), (s * (w + 0.022), top - 0.04, 0.035), 0xFFFFFF, LIVERY, -ACCENT, bevel=0.008)
    for turn in (0, math.pi):
        m.move((0, 0, 0), rot("y", turn))
        z = t
        # Panels of acrylic in aluminium rails: the head, four rows, services, the foot.
        for y0, y1, c, lit in ((4.90, top, FIRST, True), (1.55, 4.88, SECOND, False), (0.86, 1.53, FIRST, True), (base, 0.84, SECOND, False)):
            m.box((-w, y0, z - 0.03), (w, y1, z), 0xFFFFFF if lit else 0xE8E8E8, LIVERY, -c if lit else c, bevel=0.006, skip="-z")
        for y in (0.85, 1.54, 4.89):
            m.box((-w - 0.004, y - 0.012, z - 0.012), (w + 0.004, y + 0.012, z + 0.008), 0xAEB2B2, METAL, 0.4, bevel=0.003)
        for k, (name, colour) in enumerate(ROWS):
            y = 4.12 - 0.76 * k
            m.box((-0.76, y, z - 0.02), (0.76, y + 0.62, z + 0.018), 0x0E1012, PLASTIC, 0.35, bevel=0.012, skip="-z")
            q = z + 0.0188
            quad(m, -0.725, y + 0.07, -0.185, y + 0.55, q, colour, PAINT, 0.4)
            head, _, tail = name.rpartition(" ")
            if head:
                words(m, tail, 0.27, (-0.455, y + 0.27, q + 0.001), 0xFFFFFF, PAPER)
                words(m, head, 0.088, (-0.455, y + 0.135, q + 0.001), 0xFFFFFF, PAPER)
            else:
                words(m, name, 0.135 if len(name) > 3 else 0.20, (-0.455, y + 0.24, q + 0.001), 0xFFFFFF, PAPER)
            digits(m, range(4 * k, 4 * k + 4), -0.135, y + 0.175, 0.27, q + 0.002, 0xFFA51E, False, (4 * k + 1,))
            words(m, "Kč/l", 0.050, (0.700, y + 0.085, q + 0.001), 0xC9CCCA, PAPER)
        for k in range(4):
            service(m, k, -0.585 + 0.39 * k, 1.195, 0.155, z + 0.0005)
        words(m, "NONSTOP 24 h", 0.135, (0, 0.55, z + 0.001), 0x1A1B1D, PAPER)
        # Service doors: two locks and a warning.
        for x in (-0.80, 0.80):
            for y in (0.42, 0.74):
                disc(m, x, y, z + 0.002, 0.010, 0x55595A, METAL, 0.4, 10)
        m.move()
    m.box((-w - 0.01, top - 0.02, -t - 0.012), (w + 0.01, top + 0.02, t + 0.012), 0xB4B8B8, METAL, 0.42, bevel=0.005)
    weeds(m, 23, [(-1.07, 0.1), (1.06, -0.2), (0.3, 0.44), (-0.5, -0.43), (0.8, 0.43)])


# ------------------------------------------------------------------ tanks, air and water

def vents(m, far=False):
    """The pipes that let the tanks breathe: four, 4.2 m tall, each with its flame arrester."""
    colours = (0x0E7A3C, 0x15171A, 0x0B5BA8, 0xB5121B)
    if far:
        for k in range(4):
            x = -0.48 + 0.32 * k
            m.tube([(x, -0.1, 0), (x, 4.2 + 0.0 * k, 0)], 0.034, 0xC2C6C5, 4, METAL, 0.45)
            m.box((x - 0.07, 4.18, -0.07), (x + 0.07, 4.32, 0.07), 0x9EA2A2, METAL, 0.45)
        return
    m.box((-0.78, -0.35, -0.24), (0.78, 0.07, 0.24), CEMENT, STONE, bevel=0.015, skip="-y")
    for s in (-1, 1):  # the stand
        m.box((s * 0.68 - 0.03, 0.07, -0.03), (s * 0.68 + 0.03, 2.35, 0.03), 0xA7ACAB, RUSTY, 0.58, bevel=0.003)
        m.box((s * 0.68 - 0.08, 0.07, -0.08), (s * 0.68 + 0.08, 0.082, 0.08), 0x9DA2A1, RUSTY, 0.62, bevel=0.002)
        for a, b in ((-0.055, -0.055), (0.055, 0.055), (-0.055, 0.055), (0.055, -0.055)):
            bolt(m, (s * 0.68 + a, 0.082, b), "y", 0.009, 0.010)
    for y in (0.75, 2.25):
        m.box((-0.71, y - 0.02, -0.068), (0.71, y + 0.02, -0.030), 0xA7ACAB, RUSTY, 0.58, bevel=0.002)
    r = 0.030
    for k in range(4):
        x = -0.48 + 0.32 * k
        top = 4.10 + (0.0, 0.05, 0.02, 0.07)[k]
        m.tube([(x, 0.02, 0), (x, top, 0)], r, 0xC4C8C7, 14, METAL, 0.42, caps=False)
        m.move((x, 0, 0))
        m.lathe([(r + 0.0015, 1.32), (r + 0.0015, 1.52)], colours[k], 14, PAINT, 0.4)
        m.lathe([(0.052, 0.070), (0.052, 0.082), (r, 0.084)], 0x9DA2A1, 14, RUSTY, 0.6)
        # The arrester: a flanged drum under a hood, with gauze between.
        m.lathe([(r, top - 0.02), (0.055, top), (0.055, top + 0.012), (0.046, top + 0.014), (0.046, top + 0.075), (0.055, top + 0.077), (0.055, top + 0.089), (0.040, top + 0.091), (0.040, top + 0.130)], 0x8E9393, 16, METAL, 0.45)
        m.lathe([(0.0405, top + 0.094), (0.0405, top + 0.128)], 0x2A2C2C, 16, PLASTIC, 0.8)
        m.lathe([(0.0, top + 0.135), (0.066, top + 0.118), (0.070, top + 0.124), (0.052, top + 0.158), (0.0, top + 0.172)], 0x9DA2A1, 16, METAL, 0.42)
        for y in (0.75, 2.25):
            m.tube([(-r - 0.006, y, -0.034), (-r - 0.006, y, 0.006), (0, y, r + 0.008), (r + 0.006, y, 0.006), (r + 0.006, y, -0.034)], 0.005, 0x8E9393, 6, METAL, 0.45)
        m.move()
        # Its plate.
        m.box((x - 0.060, 1.66, r + 0.002), (x + 0.060, 1.74, r + 0.005), 0xF0F0EA, PAINT, 0.4, bevel=0.001)
        words(m, ("BA 95", "NM", "BA 98", "NM+")[k], 0.036, (x, 1.687, r + 0.0056), 0x15171A, PAPER)
    m.box((-0.20, 1.90, 0.036), (0.20, 2.17, 0.040), 0xE8C21A, PAINT, 0.4, bevel=0.002)
    words(m, "ZÁKAZ KOUŘENÍ", 0.042, (0, 2.095, 0.0406), 0x121314, PAPER)
    words(m, "A MANIPULACE", 0.042, (0, 2.040, 0.0406), 0x121314, PAPER)
    words(m, "S OTEVŘENÝM OHNĚM", 0.036, (0, 1.985, 0.0406), 0x121314, PAPER)
    words(m, "do vzdálenosti 5 m", 0.028, (0, 1.935, 0.0406), 0x121314, PAPER)
    for y in (0.75, 2.25):
        for s in (-0.195, 0.195):
            m.box((s - 0.01, 1.92, -0.03), (s + 0.01, 2.15, 0.036), 0x8E9393, METAL, 0.45) if y > 2 else None
    weeds(m, 41, [(-0.80, 0.05), (0.79, 0.12), (0.2, 0.26), (-0.3, -0.25)])


def fillers(m, far=False):
    """Where the tanker is coupled: five covers in a strip of concrete, each ringed with the
    colour of what goes in, and the post to earth the lorry."""
    w, d = 1.75, 0.52
    y = 0.010
    colours = (0x0E7A3C, 0x0E7A3C, 0x15171A, 0x0B5BA8, 0xB5121B)
    m.box((-w, -0.02, -d), (w, y, d), 0xA5A198, STONE, bevel=0 if far else 0.008, skip="-y")
    for k in range(5):
        x = -1.36 + 0.66 * k
        n = 8 if far else 24
        ring_ = lambda r0, r1, h, c, mat, p: [m.poly([(x + r0 * math.cos(a), y + h, -r0 * math.sin(a)), (x + r1 * math.cos(a), y + h, -r1 * math.sin(a)), (x + r1 * math.cos(b), y + h, -r1 * math.sin(b)), (x + r0 * math.cos(b), y + h, -r0 * math.sin(b))], c, mat, p) for a, b in ((math.tau * i / n, math.tau * (i + 1) / n) for i in range(n))]
        ring_(0.205, 0.265, 0.0012, colours[k], RUSTY, 0.60)
        m.poly([(x + 0.205 * math.cos(math.tau * i / n), y + 0.002, -0.205 * math.sin(math.tau * i / n)) for i in range(n)], 0x6D7070, RUSTY, 0.60)
        if far:
            continue
        ring_(0.188, 0.200, 0.0028, 0x101111, PLASTIC, 0.9)
        for i in range(-4, 5):  # treads
            for j in range(-4, 5):
                if math.hypot(i, j) * 0.040 < 0.165 and (i + j) % 2 == 0 and abs(i) + abs(j) > 1:
                    u, v = x + i * 0.040, j * 0.040
                    m.box((u - 0.013, y + 0.002, v - 0.004), (u + 0.013, y + 0.0055, v + 0.004), 0x808484, METAL, 0.5, skip="-y")
        m.box((x - 0.035, y + 0.0022, -0.012), (x + 0.035, y + 0.0026, 0.012), 0x0C0D0D, PLASTIC, 0.9, skip="-y")
        # The label is set in the concrete beside it.
        m.move((x, y + 0.001, 0.375), rot("x", -math.pi / 2))
        m.box((-0.13, -0.035, 0), (0.13, 0.035, 0.002), 0xD8D9D4, METAL, 0.45, bevel=0.001, skip="-z")
        words(m, ("BA 95 - T1", "BA 95 - T2", "NM - T3", "BA 98 - T4", "NM+ - T5")[k], 0.040, (0, -0.014, 0.0026), 0x15171A, PAPER)
        m.move()
    if not far:
        m.tube([(1.62, 0.0, -0.40), (1.62, 0.52, -0.40)], 0.020, 0xB8931A, 10, RUSTY, 0.6)
        m.box((1.585, 0.42, -0.385), (1.655, 0.50, -0.372), 0xB87333, METAL, 0.45, bevel=0.003)
        weeds(m, 51, [(-1.77, 0.2), (1.76, -0.1), (0.4, 0.53), (-0.9, -0.53)])


def air_post(m, far=False):
    """Air and water for a car's wheels and screen: a cabinet with a gauge and two hoses."""
    if far:
        m.box((-0.21, 0.0, -0.16), (0.21, 1.05, 0.16), 0xF4F4F4, LIVERY, FIRST, skip="-y")
        m.box((-0.21, 1.05, -0.16), (0.21, 1.50, 0.16), 0xF4F4F4, LIVERY, SECOND, skip="-y")
        return
    m.box((-0.34, -0.25, -0.28), (0.34, 0.06, 0.28), CEMENT, STONE, bevel=0.012, skip="-y")
    m.box((-0.20, 0.06, -0.15), (0.20, 0.11, 0.15), 0x1D1F20, PLASTIC, 0.7)
    m.box((-0.21, 0.11, -0.16), (0.21, 1.02, 0.16), 0xFFFFFF, LIVERY, FIRST, bevel=0.018)
    m.box((-0.215, 1.02, -0.165), (0.215, 1.04, 0.165), 0xFFFFFF, LIVERY, ACCENT, bevel=0.003)
    m.box((-0.21, 1.04, -0.16), (0.21, 1.50, 0.16), 0xFFFFFF, LIVERY, SECOND, bevel=0.020)
    z = 0.160
    # The gauge: a dial behind glass, with set points; two buttons.
    m.move((-0.075, 1.275, z), rot("x", math.pi / 2))
    m.lathe([(0.098, 0), (0.098, 0.022), (0.088, 0.026), (0.088, 0.014)], 0x2A2D2F, 24, METAL, 0.4)
    m.move()
    disc(m, -0.075, 1.275, z + 0.012, 0.088, 0xF4F4EE, PAPER, 0.5, 24)
    for k in range(13):
        a = math.radians(225 - 22.5 * k)
        r0 = 0.066 if k % 2 else 0.058
        u, v = math.cos(a), math.sin(a)
        n = (-v * 0.0018, u * 0.0018)
        m.poly([(-0.075 + u * r0 + s * n[0], 1.275 + v * r0 + s * n[1], z + 0.0126) if i < 2 else (-0.075 + u * 0.078 + s * n[0], 1.275 + v * 0.078 + s * n[1], z + 0.0126) for i, s in enumerate((1, -1, -1, 1))], 0x15171A, PAPER)
    a = math.radians(118)
    m.poly([(-0.075 - 0.004, 1.275, z + 0.014), (-0.075 + 0.004, 1.275, z + 0.014), (-0.075 + math.cos(a) * 0.068, 1.275 + math.sin(a) * 0.068, z + 0.014)], 0xB01310, PAINT, 0.4)
    words(m, "bar", 0.022, (-0.075, 1.215, z + 0.0128), 0x15171A, PAPER)
    for k, c in enumerate((0x2E8B3A, 0xB01310)):
        m.move((0.115, 1.315 - 0.09 * k, z), rot("x", math.pi / 2))
        m.lathe([(0.026, 0), (0.026, 0.008), (0.020, 0.009), (0.020, 0.020), (0, 0.022)], c, 16, PLASTIC, 0.4)
        m.move()
        words(m, "+-"[k], 0.040, (0.165, 1.302 - 0.09 * k, z + 0.001), 0x15171A, PAPER)
    words(m, "VZDUCH", 0.075, (0, 0.905, z + 0.001), 0xF6F6F2, PAPER)
    words(m, "VODA", 0.075, (0, 0.815, z + 0.001), 0xF6F6F2, PAPER)
    words(m, "zdarma", 0.042, (0, 1.425, z + 0.001), 0x15171A, PAPER, font="Arial.ttf")
    # The hoses: the black one coiled on its hook, the green one thrown over and left.
    for x, c, seed, n in ((-0.085, 0x141516, 3, 4), (0.105, 0x1E6B34, 8, 3)):
        r = random.Random(seed)
        m.tube([(x, 0.70, z), (x, 0.70, z + 0.10)], 0.012, 0x9DA2A1, 10, METAL, 0.4)
        m.tube([(x, 0.70, z + 0.10), (x, 0.725, z + 0.115)], 0.012, 0x9DA2A1, 10, METAL, 0.4)
        line = [(x - 0.03, 0.60, z + 0.004), (x - 0.03, 0.60, z + 0.03)]
        for k in range(n * 8 + 1):
            t = math.tau * k / 8
            wide = 0.075 + 0.010 * math.sin(k * 1.7 + seed)
            tall = 0.205 + r.uniform(-0.012, 0.012)
            line.append((x + wide * math.sin(t), 0.715 - tall + tall * math.cos(t), z + 0.022 + 0.066 * k / (n * 8)))
        end = [(x + 0.10, 0.48, z + 0.10), (x + 0.115, 0.30, z + 0.11), (x + 0.13, 0.16, z + 0.10)] if n == 3 else [(x + 0.05, 0.62, z + 0.11), (x + 0.03, 0.80, z + 0.06)]
        m.tube(smooth(line + end, 2), 0.0095, c, 7, RUBBER, 0.6)
    m.move((-0.055, 0.80, z + 0.055))
    m.box((-0.018, -0.02, -0.016), (0.018, 0.07, 0.016), 0xA9ADAD, METAL, 0.35, bevel=0.004)
    m.move()
    weeds(m, 61, [(-0.36, 0.1), (0.35, -0.1), (0.1, 0.29)])


# ------------------------------------------------------------------ the ground

def slab(m, far=False):
    """4 m of concrete yard, cast in fields with sealed joints; stains are in the shader."""
    w, y = 2.0, 0.0
    if far:
        m.poly([(-w, y, w), (w, y, w), (w, y, -w), (-w, y, -w)], 0xC4C0B6, YARD, 0.5)
        return
    j, c = 0.007, 0.006
    a = w - j
    n = 4
    at = lambda i: -a + 2 * a * i / n
    for i in range(n):
        for k in range(n):
            m.poly([(at(i), y, at(k + 1)), (at(i + 1), y, at(k + 1)), (at(i + 1), y, at(k)), (at(i), y, at(k))], 0xC4C0B6, YARD, 0.5)
    for k in range(4):  # the arris and the seal
        m.move((0, 0, 0), rot("y", math.pi / 2 * k))
        m.poly([(-a - c, y - 0.004, a + c), (a + c, y - 0.004, a + c), (a, y, a), (-a, y, a)], 0x8F8B82, YARD, 0.5)
        m.poly([(-w, y - 0.0045, w), (w, y - 0.0045, w), (a + c, y - 0.004, a + c), (-a - c, y - 0.004, a + c)], 0x1B1B1A, RUBBER, 0.8)
        m.poly([(-w, y - 0.30, w), (w, y - 0.30, w), (w, y - 0.0045, w), (-w, y - 0.0045, w)], 0x77746C, STONE)
    m.move()


def drain(m, far=False):
    """4 m of channel with a cast grate, let in along the edge of the concrete."""
    w, d, y = 2.0, 0.085, 0.002
    if far:
        m.poly([(-w, y, d), (w, y, d), (w, y, -d), (-w, y, -d)], 0x4B4E4E, METAL, 0.6)
        return
    for s in (-1, 1):
        lo, hi = sorted((s * d, s * (d - 0.014)))
        m.box((-w, -0.03, lo), (w, y + 0.002, hi), 0x9A9E9D, RUSTY, 0.58, skip="-y-x+x")
        lo, hi = sorted((s * d, s * (d + 0.07)))
        m.box((-w, -0.03, lo), (w, y - 0.001, hi), 0xA8A49A, STONE, skip="-y-x+x")
    m.poly([(-w, y - 0.012, d - 0.014), (w, y - 0.012, d - 0.014), (w, y - 0.012, -d + 0.014), (-w, y - 0.012, -d + 0.014)], 0x0B0C0C, PLASTIC, 0.9)
    n = 8 if kit.detail == 1 else 4
    for k in range(n):  # sections of grate, each with its cross bars
        a, b = -w + 2 * w * k / n + 0.004, -w + 2 * w * (k + 1) / n - 0.004
        for z0, z1 in ((-0.070, -0.052), (-0.008, 0.008), (0.052, 0.070)):
            m.poly([(a, y, z1), (b, y, z1), (b, y, z0), (a, y, z0)], 0x5E6262, RUSTY, 0.60)
        bars = 16 if kit.detail == 1 else 6
        for i in range(bars + 1):
            x = a + (b - a) * i / bars
            t = 0.0055 if kit.detail == 1 else 0.012
            m.poly([(x - t, y, 0.070), (x + t, y, 0.070), (x + t, y, -0.070), (x - t, y, -0.070)], 0x5E6262, RUSTY, 0.60)
        for x in (a + 0.02, b - 0.02):
            disc_ = [(x + 0.008 * math.cos(t), y + 0.001, -0.008 * math.sin(t)) for t in (math.tau * q / 8 for q in range(8))]
            m.poly(disc_, 0x9DA2A1, METAL, 0.45)


REGISTRY = [
    ("FuelFascia", fascia, 16, 900, False),
    ("FuelCorner", corner, 16, 900, False),
    ("FuelSignJiskra", lambda m, far=False: sign(m, 0, far), 60, 900, False),
    ("FuelSignSever", lambda m, far=False: sign(m, 1, far), 60, 900, False),
    ("FuelSignLipa", lambda m, far=False: sign(m, 2, far), 60, 900, False),
    ("FuelSignDalka", lambda m, far=False: sign(m, 3, far), 60, 900, False),
    ("FuelSoffit", lambda m, far=False: planks(m, 5, far), 14, 260, False),
    ("FuelPlank", lambda m, far=False: planks(m, 1, far), 14, 160, False),
    ("FuelLamp", lamp, 14, 420, False),
    ("FuelColumn", column_, 13, 500, True),
    ("FuelShaft", shaft, 20, 500, False),
    ("FuelIsland", lambda m, far=False: island(m, 3.2, far), 14, 260, True),
    ("FuelIslandShort", lambda m, far=False: island(m, 1.9, far), 14, 260, True),
    ("FuelPump", lambda m, far=False: pump(m, (0, 1, 2, 3), far), 9, 420, True),
    ("FuelPumpTwo", lambda m, far=False: pump(m, (2, 0, 2), far), 9, 420, True),
    ("FuelGuard", guard, 12, 260, True),
    ("FuelBin", bin_set, 10, 260, True),
    ("FuelTotem", totem, 26, 1200, True),
    ("FuelVents", vents, 14, 420, True),
    ("FuelFillers", fillers, 12, 200, True),
    ("FuelAir", air_post, 11, 260, True),
    ("FuelSlab", slab, 12, 260, False),
    ("FuelDrain", drain, 12, 160, False),
]
