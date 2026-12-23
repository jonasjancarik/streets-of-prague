"""What closes Prague's garages, sheds and transformer houses.

The rows of garages at the edge of the estates have a pair of boarded or sheet steel leaves, or
an up-and-over door of ribbed zinc; those beside family houses often a new sectional one. Every
piece hangs on the wall at z = 0 with its front at +z, the ground at y = 0 and the middle of the
opening at x = 0. An opening is 2.4 by 2.1 m and the game stretches it to the bay. The frame
stands proud of the wall, so that the leaves look set back. Paint comes from the design (materials
22 and 25 in props.wgsl).
"""
import math, random
import kit
from kit import *
from city import bolt, plate, weeds
from garden import shade

TIMBER, COAT = 22, 25
OLD, RUSTED, NEW = 0.66, 0.75, -0.5  # how far the rust has got; below 0, a modern finish
W, H = 1.2, 2.1
FRAME, IRON, CEMENT, DARK = 0x4B4F4C, 0x2B2D2C, 0x9A958A, 0x0B0B0A


def surround(m, w=W, h=H, far=False, proud=0.055, colour=0xFFFFFF, mat=COAT, param=OLD, sill=0.30, wide=0.05):
    """An angle frame, the dark reveal in it, and the sill the leaves close on."""
    m.box((-w - 0.12, -0.9, 0), (w + 0.12, 0.012, sill), CEMENT, STONE, bevel=0 if far else 0.012, skip="-y-z")
    for s in (-1, 1):
        m.box((s * w, 0, 0), (s * (w + wide), h + wide, proud), colour, mat, param, bevel=0 if far else 0.003, skip="-y-z")
    m.box((-w, h, 0), (w, h + wide, proud), colour, mat, param, bevel=0 if far else 0.003, skip="-x+x-z")
    if not far:
        m.poly([(-w, 0.012, 0.006), (w, 0.012, 0.006), (w, h, 0.006), (-w, h, 0.006)], DARK, PLASTIC, 0.9)


def plaster_edge(m, w, h, seed):
    """Where the plaster was made good round the frame: an uneven band."""
    r = random.Random(seed)
    def band(a, b, out):
        n = 16
        for k in range(n):
            t0, t1 = k / n, (k + 1) / n
            p, q = [tuple(a[i] + (b[i] - a[i]) * t for i in (0, 1)) for t in (t0, t1)]
            d0, d1 = (edge[k], edge[k + 1])
            quad = [(p[0], p[1], 0.003), (q[0], q[1], 0.003), (q[0] + out[0] * d1, q[1] + out[1] * d1, 0.001), (p[0] + out[0] * d0, p[1] + out[1] * d0, 0.001)]
            if np.cross(np.subtract(quad[1], quad[0]), np.subtract(quad[2], quad[0]))[2] < 0:
                quad = quad[::-1]
            m.poly(quad, 0xA9A396, STONE)
    for a, b, out in (((-w, 0), (-w, h), (-1, 0)), ((w, 0), (w, h), (1, 0)), ((-w, h), (w, h), (0, 1))):
        edge = [0.045 + 0.022 * math.sin(k * 0.9 + seed) + r.uniform(-0.008, 0.012) for k in range(17)]
        band(a, b, out)


def padlock(m, x, y, z):
    m.box((x - 0.055, y - 0.016, z), (x + 0.055, y + 0.016, z + 0.005), IRON, RUSTY, 0.7, bevel=0.0015)
    m.tube(smooth([(x - 0.013, y - 0.035, z + 0.016), (x - 0.013, y - 0.004, z + 0.016), (x, y + 0.012, z + 0.016), (x + 0.013, y - 0.004, z + 0.016), (x + 0.013, y - 0.035, z + 0.016)], 3), 0.0035, 0xA9ADAC, 6, METAL, 0.3)
    m.box((x - 0.023, y - 0.078, z + 0.006), (x + 0.023, y - 0.034, z + 0.026), 0x9C8248, METAL, 0.35, bevel=0.003)


def barrel(m, x, y, z, colour=0xFFFFFF, mat=COAT, param=RUSTED):
    for a, b in ((-0.075, -0.003), (0.003, 0.075)):
        m.tube([(x, y + a, z), (x, y + b, z)], 0.012, colour, 8, mat, param)


def strap(m, x, way, y, z, length=0.62):
    """A forged strap hinge from the jamb: it narrows to a rounded end and is bolted through."""
    n, t = 0.022, 0.005
    pts = [(0, -n), (length - 0.03, -n * 0.62), (length, 0), (length - 0.03, n * 0.62), (0, n)]
    face = [(x + way * u, y + v, z + t) for u, v in pts]
    m.poly(face if way > 0 else face[::-1], IRON, RUSTY, 0.66)
    for (a, b), (c, d) in zip(pts, pts[1:] + pts[:1]):
        q = [(x + way * a, y + b, z), (x + way * c, y + d, z), (x + way * c, y + d, z + t), (x + way * a, y + b, z + t)]
        m.poly(q if way > 0 else q[::-1], IRON, RUSTY, 0.66)
    for u in (0.07, 0.24, 0.42, length - 0.05):
        bolt(m, (x + way * u, y, z + t), "z", 0.009, 0.005, 0x3A3B39)
    m.tube([(x - way * 0.004, y - 0.05, z + 0.010), (x - way * 0.004, y + 0.05, z + 0.010)], 0.012, IRON, 8, RUSTY, 0.7)


def boards(m, x0, x1, y0, y1, z, thick, seed, pitch=0.095):
    """Tongued boards, upright: each with its two chamfers and a seam."""
    r = random.Random(seed)
    n = round((x1 - x0) / pitch)
    w, e = (x1 - x0) / n, 0.006
    for k in range(n):
        a, b = x0 + w * k, x0 + w * (k + 1)
        c = shade(0xFFFFFF, r.uniform(0.82, 1.0))
        lift = r.uniform(-0.0015, 0.0015)
        low = y0 + r.uniform(0, 0.012)
        z1 = z + thick + lift
        if kit.detail < 1:
            m.poly([(a, low, z1), (b, low, z1), (b, y1, z1), (a, y1, z1)], c, TIMBER, 0.5)
            continue
        m.poly([(a + e, low, z1), (b - e, low, z1), (b - e, y1, z1), (a + e, y1, z1)], c, TIMBER, 0.5)
        m.poly([(a, low, z1 - 0.007), (a + e, low, z1), (a + e, y1, z1), (a, y1, z1 - 0.007)], shade(c, 0.62), TIMBER, 0.5)
        m.poly([(b - e, low, z1), (b, low, z1 - 0.007), (b, y1, z1 - 0.007), (b - e, y1, z1)], shade(c, 0.62), TIMBER, 0.5)
        m.poly([(a, low, z), (b, low, z), (b, low, z1), (a, low, z1)], shade(c, 0.5), TIMBER, 0.5)


def garage_boards(m, far=False):
    """Two ledged leaves of tongued boards on strap hinges, the padlock in the middle."""
    surround(m, far=far)
    if far:
        for s in (-1, 1):
            m.poly([(min(0, s * W) + 0.006, 0.03, 0.03), (max(0, s * W) - 0.006, 0.03, 0.03), (max(0, s * W) - 0.006, H, 0.03), (min(0, s * W) + 0.006, H, 0.03)], 0xDCDCDC, TIMBER, 0.5)
        return
    plaster_edge(m, W + 0.05, H + 0.05, 3)
    for s in (-1, 1):
        sag = 0.0 if s > 0 else 0.007
        boards(m, min(s * 0.005, s * (W - 0.006)), max(s * 0.005, s * (W - 0.006)), 0.03 - sag, H - 0.012 - sag, 0.010, 0.022, 7 + s)
        for y in (0.33, 1.05, 1.80):
            strap(m, s * (W - 0.01), -s, y - sag, 0.033)
        # A board against the splash, renewed once.
        m.box((s * 0.02, 0.028 - sag, 0.032), (s * (W - 0.02), 0.20 - sag, 0.046), 0xE6E6E6 if s > 0 else 0xBDBDBD, TIMBER, 0.8, bevel=0.003)
        for x in (0.1, 0.6, 1.1):
            for y in (0.07, 0.16):
                bolt(m, (s * x, y - sag, 0.046), "z", 0.006, 0.002, 0x6E655A)
    # The strip that covers the joint, screwed to the right-hand leaf.
    m.box((-0.028, 0.21, 0.032), (0.036, H - 0.02, 0.048), 0xD2D2D2, TIMBER, 0.5, bevel=0.004)
    m.box((-0.13, 1.03, 0.034), (0.15, 1.09, 0.052), IRON, RUSTY, 0.68, bevel=0.002)
    padlock(m, -0.09, 1.045, 0.052)
    m.tube(smooth([(0.17, 0.92, 0.034), (0.17, 0.93, 0.075), (0.17, 1.13, 0.075), (0.17, 1.14, 0.034)], 3), 0.008, IRON, 8, RUSTY, 0.7)
    weeds(m, 5, [(-1.27, 0.06), (1.26, 0.05), (-0.62, 0.30), (0.05, 0.31), (0.9, 0.31), (1.33, 0.12), (-1.33, 0.1)])


def garage_sheet(m, far=False):
    """Two leaves of sheet steel, folded across so that they don't drum, in angle frames."""
    surround(m, far=far)
    z = 0.024
    for s in (-1, 1):
        a, b = sorted((s * 0.006, s * (W - 0.008)))
        if far:
            m.poly([(a, 0.03, z), (b, 0.03, z), (b, H - 0.01, z), (a, H - 0.01, z)], 0xF4F4F4, COAT, OLD)
            continue
        e = 0.042
        for y0, y1 in ((0.035, 0.98), (0.98, H - 0.012)):
            lo, hi = (a + e, y0 + (e if y0 < 0.5 else e / 2)), (b - e, y1 - (e if y0 > 0.5 else e / 2))
            mid = ((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, z + 0.012)
            c = [(lo[0], lo[1], z), (hi[0], lo[1], z), (hi[0], hi[1], z), (lo[0], hi[1], z)]
            for k in range(4):
                m.poly([c[k], c[(k + 1) % 4], mid], (0xF4F4F4, 0xFFFFFF, 0xEDEDED, 0xF8F8F8)[k], COAT, RUSTED if y0 < 0.5 else OLD)
        for x0, y0, x1, y1 in ((a, 0.03, b, 0.03 + e), (a, H - 0.012 - e, b, H - 0.012), (a, 0.03 + e, a + e, H - 0.012 - e), (b - e, 0.03 + e, b, H - 0.012 - e), (a + e, 0.96, b - e, 1.00)):
            m.box((x0, y0, 0.008), (x1, y1, z + 0.009), 0xE4E4E4, COAT, RUSTED if y0 < 0.1 else OLD, bevel=0.0025, skip="-z")
        for x, y in ((a + e, 0.03 + e), (b - e, 0.03 + e), (a + e, 1.0), (b - e, 1.0), (a + e, H - 0.055), (b - e, H - 0.055)):  # weld beads
            m.box((x - 0.012, y - 0.004, z), (x + 0.012, y + 0.004, z + 0.012), 0x9A8D80, RUSTY, 0.8, bevel=0.003)
        for y in (0.28, 1.05, 1.86):
            barrel(m, s * (W + 0.002), y, 0.062)
        # Slits for air under a pressed hood.
        for k in range(4):
            y = 1.80 + 0.038 * k
            x = s * 0.60
            m.poly([(x - 0.17, y, z + 0.012), (x + 0.17, y, z + 0.012), (x + 0.17, y + 0.010, z + 0.026), (x - 0.17, y + 0.010, z + 0.026)], DARK, PLASTIC, 0.9)
            m.poly([(x - 0.17, y + 0.010, z + 0.026), (x + 0.17, y + 0.010, z + 0.026), (x + 0.17, y + 0.026, z + 0.010), (x - 0.17, y + 0.026, z + 0.010)], 0xFFFFFF, COAT, OLD)
    if far:
        return
    plaster_edge(m, W + 0.05, H + 0.05, 9)
    m.box((-0.03, 0.05, 0.033), (0.022, H - 0.03, 0.039), 0xF0F0F0, COAT, OLD, bevel=0.001)
    # A lock case, its cover plate and handle, and a hasp added after a break-in.
    m.box((0.05, 1.03, 0.030), (0.17, 1.21, 0.050), 0xE0E0E0, COAT, RUSTED, bevel=0.003)
    m.box((0.095, 1.055, 0.050), (0.125, 1.185, 0.054), 0x8C8F8D, METAL, 0.45, bevel=0.0015)
    m.tube(smooth([(0.11, 1.155, 0.054), (0.11, 1.155, 0.088), (0.10, 1.153, 0.096), (0.0, 1.148, 0.094)], 3), 0.0085, 0x8C8F8D, 8, METAL, 0.42)
    m.box((-0.12, 0.70, 0.040), (0.12, 0.745, 0.046), IRON, RUSTY, 0.7, bevel=0.0015)
    padlock(m, -0.055, 0.715, 0.046)
    weeds(m, 8, [(-1.28, 0.05), (1.27, 0.06), (0.4, 0.31), (-0.8, 0.31), (1.33, 0.2)])


def ribs(w, z, pitch=0.105, deep=0.013):
    """A folded sheet seen from above, from -w to w."""
    n = round(2 * w / pitch)
    p = 2 * w / n
    out = [(-w, z)]
    for k in range(n):
        x = -w + p * k
        out += [(x + p * 0.30, z), (x + p * 0.38, z + deep), (x + p * 0.80, z + deep), (x + p * 0.88, z)]
    return out + [(w, z)]


ZINC = 0xA2A7A7


def garage_tilt(m, art=None, zinc=True, far=False):
    """An up-and-over door of ribbed sheet on a tube frame, its lock in the middle. `art` is what
    was sprayed on it: a slot, its cell and where it lies."""
    colour, mat, param = (ZINC, RUSTY, 0.56) if zinc else (0xFFFFFF, COAT, OLD)
    surround(m, far=far, colour=0x8E9493 if zinc else 0xE6E6E6, mat=RUSTY if zinc else COAT, param=0.60 if zinc else OLD, wide=0.06)
    w, y0, y1 = W - 0.045, 0.085, H - 0.055
    prof = ribs(w, 0.020) if not far else [(-w, 0.026), (w, 0.026)]
    for (a, za), (b, zb) in zip(prof, prof[1:]):
        m.poly([(a, y0, za), (b, y0, zb), (b, y1, zb), (a, y1, za)], colour, mat, param)
    for slot, cell, at in art or ():
        up = 0.0012
        spray(m, prof, up, slot, cell, at, colour)
    c = 0x868C8C if zinc else 0xDDDDDD
    for lo, hi in (((-W + 0.006, 0.022, 0.012), (W - 0.006, y0, 0.040)), ((-W + 0.006, y1, 0.012), (W - 0.006, H - 0.008, 0.040)), ((-W + 0.006, y0, 0.012), (-w, y1, 0.040)), ((w, y0, 0.012), (W - 0.006, y1, 0.040))):
        m.box(lo, hi, c, mat, param, bevel=0 if far else 0.003, skip="-z")
    if far:
        return
    plaster_edge(m, W + 0.06, H + 0.06, 13)
    m.box((-W + 0.01, 0.010, 0.014), (W - 0.01, 0.026, 0.034), 0x17181A, RUBBER, 0.9)
    # Handle: a cast T on a round rose, with the cylinder under it.
    for x, y, r in ((0.0, 0.98, 0.036), (0.0, 0.90, 0.016)):
        m.move((x, y, 0.033), rot("x", math.pi / 2))
        m.lathe([(r, 0), (r, 0.004), (r * 0.8, 0.007), (0, 0.007)], 0x2A2B2B if r > 0.02 else 0xB9AA74, 18, PLASTIC if r > 0.02 else METAL, 0.4)
        m.move()
    m.tube([(0, 0.98, 0.038), (0, 0.98, 0.072)], 0.009, 0x222323, 10, PLASTIC, 0.45)
    m.tube(smooth([(-0.062, 0.976, 0.070), (-0.03, 0.98, 0.076), (0.03, 0.98, 0.076), (0.062, 0.976, 0.070)], 3), 0.009, 0x222323, 10, PLASTIC, 0.45)
    for s in (-1, 1):  # rivets along the frame, and the arm's pivot at the foot
        for k in range(8):
            bolt(m, (s * (W - 0.026), 0.16 + 0.25 * k, 0.040), "z", 0.005, 0.002, 0xA5AAA9)
        m.box((s * (W - 0.004), 0.28, 0.040), (s * (W - 0.05), 0.40, 0.047), 0x6D7272, METAL, 0.5, bevel=0.002)
        bolt(m, (s * (W - 0.027), 0.34, 0.047), "z", 0.011, 0.007)
    weeds(m, 15, [(-1.29, 0.05), (1.28, 0.05), (0.1, 0.31), (-0.5, 0.31), (0.75, 0.31)])


def spray(m, prof, up, slot, cell, at, colour):
    """Paint that follows the folds: `at` is left, foot, width and height on the door."""
    x0, y0, w, h = at
    u0, v0, cw, ch = cell
    U = lambda x: 2 * slot + (u0 + cw * (x - x0) / w) / 512
    pts = [(x0, None)] + [p for p in prof if x0 < p[0] < x0 + w] + [(x0 + w, None)]
    level = lambda x: next(za + (zb - za) * (x - a) / max(b - a, 1e-9) for (a, za), (b, zb) in zip(prof, prof[1:]) if a <= x <= b)
    pts = [(x, (level(x) if z is None else z) + up) for x, z in pts]
    for (a, za), (b, zb) in zip(pts, pts[1:]):
        m.poly([(a, y0, za), (b, y0, zb), (b, y0 + h, zb), (a, y0 + h, za)], colour, uv=[(U(a), (v0 + ch) / 512), (U(b), (v0 + ch) / 512), (U(b), v0 / 512), (U(a), v0 / 512)])


# Lettering in outline, and quick tags beside it.
FIRST = ((76, (0, 100, 512, 300), (-1.08, 0.42, 1.95, 1.14)), (78, (256, 0, 256, 172), (0.55, 1.44, 0.55, 0.37)))
SECOND = ((77, (0, 100, 512, 300), (-0.95, 0.30, 2.02, 1.18)), (79, (0, 172, 256, 172), (-1.08, 1.42, 0.60, 0.40)))
TAGS = ((78, (0, 172, 256, 172), (-0.98, 0.95, 0.95, 0.64)), (78, (256, 344, 256, 168), (0.12, 0.55, 0.86, 0.56)), (79, (0, 344, 256, 168), (0.20, 1.35, 0.70, 0.46)))


def garage_sections(m, far=False):
    """A new sectional door: four insulated panels, each with a shallow groove, that ride up
    under the ceiling."""
    surround(m, far=far, colour=0xF2F2F2, param=NEW, wide=0.075, proud=0.040)
    w, z, n = W - 0.002, 0.022, 4
    if far:
        m.poly([(-w, 0.012, z), (w, 0.012, z), (w, H, z), (-w, H, z)], 0xFFFFFF, COAT, NEW)
        return
    h = (H - 0.040) / n
    rows = [(0.040, z - 0.008)]
    for k in range(n):
        y = 0.040 + h * k
        rows += [(y + 0.004, z), (y + h * 0.5 - 0.010, z), (y + h * 0.5 - 0.004, z - 0.005), (y + h * 0.5 + 0.004, z - 0.005), (y + h * 0.5 + 0.010, z), (y + h - 0.004, z), (y + h, z - 0.008)]
    for (a, za), (b, zb) in zip(rows, rows[1:]):
        m.poly([(-w, a, za), (w, a, za), (w, b, zb), (-w, b, zb)], 0xFFFFFF if abs(za - zb) < 1e-6 else 0xC8C8C8, COAT, NEW)
    m.box((-w, 0.012, 0.004), (w, 0.040, 0.030), 0x141516, RUBBER, 0.9, bevel=0.004)
    # The pull at the foot, and a sticker of the firm that fitted it.
    m.box((-0.11, 0.20, z), (0.11, 0.235, z + 0.007), 0x202122, PLASTIC, 0.4, bevel=0.003)
    m.box((-0.085, 0.208, z + 0.007), (0.085, 0.216, z + 0.018), 0x202122, PLASTIC, 0.4, bevel=0.002)


def eaves(m, far=False):
    """The front edge of a flat roof over one bay of 3 m: a folded sheet over a fascia board, and a
    gutter. y = 0 is the top of the wall."""
    x = 1.5
    m.box((-x, -0.20, 0), (x, 0.0, 0.10), 0xD8D8D8, COAT, OLD, skip="-x+x-z" if far else "-z")
    if far:
        m.box((-x, -0.13, 0.10), (x, -0.035, 0.20), 0xCFCFCF, COAT, OLD, skip="-x+x-z")
        return
    m.poly([(-x, 0.0, 0.135), (x, 0.0, 0.135), (x, 0.045, 0.0), (-x, 0.045, 0.0)], 0xE8E8E8, COAT, OLD)
    m.poly([(-x, -0.030, 0.128), (x, -0.030, 0.128), (x, 0.0, 0.135), (-x, 0.0, 0.135)], 0xE8E8E8, COAT, OLD)
    m.poly([(-x, -0.030, 0.128), (-x, 0.0, 0.10), (x, 0.0, 0.10), (x, -0.030, 0.128)], 0x505050, COAT, OLD)
    # A half-round gutter with its bead, falling a little towards the pipe.
    n = 8 if kit.detail == 1 else 5
    prof = [(math.cos(math.pi + math.pi * k / n) * 0.058, math.sin(math.pi + math.pi * k / n) * 0.058) for k in range(n + 1)]
    for r0, flip in ((1.0, 1), (0.93, -1)):
        rows = [[(s * (x - 0.002), -0.055 + v * r0 - (0.012 if s > 0 else 0), 0.172 + u * r0) for s in (-1, 1)] for u, v in prof]
        rows = rows if flip > 0 else rows[::-1]
        m.grid(rows, 0xD0D0D0 if flip > 0 else 0x707070, COAT, OLD, sharp=1.2)
    m.tube([(-x, -0.053, 0.232), (x, -0.065, 0.232)], 0.008, 0xD8D8D8, 6, COAT, OLD, caps=False)
    for k in range(4):
        q = -1.2 + 0.8 * k
        m.tube(smooth([(q, -0.02, 0.102), (q, -0.075, 0.112), (q, -0.120, 0.165), (q, -0.085, 0.222), (q, -0.048, 0.236)], 3), 0.005, 0x9A9A9A, 5, COAT, OLD)


def spout(m, far=False):
    """The pipe from the gutter: 2.6 m from the ground to the gutter's foot."""
    x, z, r = 0.0, 0.060, 0.038
    if far:
        m.tube([(x, 0.05, z), (x, 2.55, z)], r, 0xD0D0D0, 6, COAT, OLD, caps=False)
        return
    m.tube(smooth([(x, 0.10, z + 0.085), (x, 0.135, z + 0.045), (x, 0.20, z), (x, 0.30, z)], 3) + [(x, 1.25, z)], r, 0xD2D2D2, 14, COAT, OLD)
    m.tube([(x, 1.20, z), (x, 2.28, z)], r * 1.05, 0xD8D8D8, 14, COAT, OLD)
    m.tube(smooth([(x, 2.26, z), (x, 2.38, z + 0.01), (x, 2.48, z + 0.095), (x, 2.60, z + 0.112)], 4), r, 0xD2D2D2, 14, COAT, OLD)
    for y in (0.42, 1.24, 2.16):
        m.tube(ring((x, y, z), (1, 0, 0), (0, 0, 1), r * 2.2, r * 2.2, 12, 2), 0.006, 0x8E8E8E, 5, COAT, OLD, closed=True)
        m.box((x - 0.008, y - 0.008, 0), (x + 0.008, y + 0.008, z - r), 0x8E8E8E, COAT, OLD, skip="-z+z")


def yard_door(m, far=False):
    """A narrow boarded door in a steel frame, 0.86 by 1.96 m, for a shed or a store."""
    w, h = 0.43, 1.96
    surround(m, w, h, far, sill=0.22, wide=0.045)
    if far:
        m.poly([(-w, 0.02, 0.03), (w, 0.02, 0.03), (w, h, 0.03), (-w, h, 0.03)], 0xDCDCDC, TIMBER, 0.5)
        return
    plaster_edge(m, w + 0.045, h + 0.045, 21)
    boards(m, -w + 0.004, w - 0.004, 0.025, h - 0.01, 0.010, 0.022, 31)
    for y in (0.32, 1.62):
        strap(m, w - 0.01, -1, y, 0.033, 0.56)
    m.box((-0.40, 0.96, 0.032), (-0.345, 1.16, 0.037), 0x8C8F8D, METAL, 0.45, bevel=0.0015)
    m.tube(smooth([(-0.372, 1.11, 0.037), (-0.372, 1.11, 0.072), (-0.362, 1.108, 0.080), (-0.262, 1.104, 0.078)], 3), 0.0085, 0x8C8F8D, 8, METAL, 0.42)
    padlock(m, -0.37, 0.72, 0.033)
    weeds(m, 33, [(-0.50, 0.05), (0.49, 0.06), (0.2, 0.23)])


def yard_window(m, far=False):
    """A steel window with three wired panes behind bars, 0.9 by 0.55 m; y = 0 is its sill."""
    w, h = 0.45, 0.55
    m.poly([(-w, 0, 0.012), (w, 0, 0.012), (w, h, 0.012), (-w, h, 0.012)], 0x1C2326, GLASS, 0.2)
    for lo, hi in (((-w - 0.04, -0.04, 0), (w + 0.04, 0, 0.035)), ((-w - 0.04, h, 0), (w + 0.04, h + 0.04, 0.035)), ((-w - 0.04, 0, 0), (-w, h, 0.035)), ((w, 0, 0), (w + 0.04, h, 0.035))):
        m.box(lo, hi, 0xE8E8E8, COAT, OLD, bevel=0 if far else 0.003, skip="-z")
    if far:
        return
    for x in (-0.15, 0.15):
        m.box((x - 0.011, 0, 0.010), (x + 0.011, h, 0.026), 0xE0E0E0, COAT, RUSTED, bevel=0.002, skip="-z")
    m.box((-w - 0.09, -0.075, 0), (w + 0.09, -0.04, 0.085), CEMENT, STONE, bevel=0.008)
    for k in range(7):
        x = -0.39 + 0.13 * k
        m.tube([(x, -0.03, 0.055), (x, h + 0.03, 0.055)], 0.006, IRON, 7, RUSTY, 0.72)
    for y in (0.08, h - 0.08):
        m.box((-w - 0.03, y - 0.012, 0.046), (w + 0.03, y + 0.012, 0.051), IRON, RUSTY, 0.72, bevel=0.001)
        for s in (-1, 1):
            m.box((s * (w + 0.018), y - 0.012, 0.0), (s * (w + 0.03), y + 0.012, 0.05), IRON, RUSTY, 0.72)


def power_door(m, far=False):
    """The steel doors of a transformer house, 1.7 by 2.2 m, with louvres and their warnings."""
    w, h, c = 0.85, 2.2, 0x7F8A80
    surround(m, w, h, far, colour=shade(c, 0.9), mat=RUSTY, param=0.60, sill=0.35)
    z = 0.026
    for s in (-1, 1):
        a, b = sorted((s * 0.004, s * (w - 0.006)))
        m.box((a, 0.025, 0.008), (b, h - 0.01, z), c, RUSTY, 0.60, bevel=0 if far else 0.003, skip="-z")
        if far:
            for y0, y1 in ((0.22, 0.72), (1.62, 2.0)):
                m.poly([(a + 0.1, y0, z + 0.004), (b - 0.1, y0, z + 0.004), (b - 0.1, y1, z + 0.004), (a + 0.1, y1, z + 0.004)], shade(c, 0.55), RUSTY, 0.60)
            continue
        for y0, y1, n in ((0.22, 0.72, 11), (1.62, 2.0, 8)):
            x0, x1 = a + 0.10, b - 0.10
            m.poly([(x0, y0, z + 0.001), (x1, y0, z + 0.001), (x1, y1, z + 0.001), (x0, y1, z + 0.001)], DARK, PLASTIC, 0.9)
            p = (y1 - y0) / n
            for k in range(n):
                y = y0 + p * k
                m.poly([(x0, y, z + 0.018), (x1, y, z + 0.018), (x1, y + p * 0.92, z + 0.002), (x0, y + p * 0.92, z + 0.002)], shade(c, 1.05), RUSTY, 0.66)
                m.poly([(x0, y, z + 0.003), (x1, y, z + 0.003), (x1, y, z + 0.018), (x0, y, z + 0.018)][::-1], shade(c, 0.4), RUSTY, 0.7)
            for lo, hi in (((x0 - 0.018, y0 - 0.018, z), (x1 + 0.018, y0, z + 0.022)), ((x0 - 0.018, y1, z), (x1 + 0.018, y1 + 0.018, z + 0.022)), ((x0 - 0.018, y0, z), (x0, y1, z + 0.022)), ((x1, y0, z), (x1 + 0.018, y1, z + 0.022))):
                m.box(lo, hi, c, RUSTY, 0.62, bevel=0.002, skip="-z")
        for y in (0.30, 1.10, 1.90):
            m.tube([(s * (w + 0.002), y - 0.07, 0.062), (s * (w + 0.002), y + 0.07, 0.062)], 0.012, c, 8, RUSTY, 0.72)
    on = lambda x, y: (lambda u, v: ((x + u, y + v, z + 0.0015), (0, 0, 1)))
    plate(m, 74, (4, 4, 124, 124), on(0.42, 1.36), 0.24, 0, c)
    if far:
        return
    plaster_edge(m, w + 0.05, h + 0.05, 27)
    plate(m, 74, (4, 134, 252, 90), on(0.42, 1.12), 0.26)
    plate(m, 74, (262, 134, 246, 90), on(-0.42, 1.38), 0.24)
    plate(m, 78, (256, 172, 256, 172), on(-0.42, 1.02), 0.52, 0.06, c)
    m.box((0.035, 0.90, z), (0.085, 1.10, z + 0.010), 0x2B2D2D, PLASTIC, 0.5, bevel=0.004)
    m.box((0.045, 0.93, z + 0.010), (0.075, 1.075, z + 0.028), 0x1D1F1F, PLASTIC, 0.45, bevel=0.006)
    padlock(m, 0.06, 0.82, z)
    weeds(m, 41, [(-0.92, 0.06), (0.93, 0.05), (0.3, 0.36), (-0.4, 0.36)])


REGISTRY = [
    ("GarageBoards", garage_boards, 20, 500, True),
    ("GarageSheet", garage_sheet, 20, 500, True),
    ("GarageRibbed", lambda m, far=False: garage_tilt(m, zinc=False, far=far), 20, 500, True),
    ("GarageZinc", lambda m, far=False: garage_tilt(m, far=far), 20, 500, True),
    ("GarageZincFirst", lambda m, far=False: garage_tilt(m, FIRST, far=far), 20, 500, True),
    ("GarageZincSecond", lambda m, far=False: garage_tilt(m, SECOND, far=far), 20, 500, True),
    ("GarageZincTags", lambda m, far=False: garage_tilt(m, TAGS, far=far), 20, 500, True),
    ("GarageSections", garage_sections, 20, 500, True),
    ("GarageEaves", eaves, 16, 400, False),
    ("GarageSpout", spout, 14, 160, True),
    ("YardDoor", yard_door, 16, 300, True),
    ("YardWindow", yard_window, 16, 300, True),
    ("PowerDoor", power_door, 18, 400, True),
]
