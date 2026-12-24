"""The street props themselves. Each function fills a kit.Mesh; REGISTRY orders them for the game."""
import math, random
import kit
from kit import *

# Slots: 72-87 are the small print of city.py. 0-9 portrait posters lit from behind, 10-14 landscape, 15-19 landscape lit by its
# lamps, 20-39 small notices, 40-49 stickers, 50-59 a digital screen, 60-69 pasted portraits.
CASE, DARK, STEEL, ZINC, CONCRETE = 0x4A504E, 0x2A2D2D, 0x8D9292, 0x9DA3A3, 0x8B877E


# Hand-style letters: strokes through points, in a cell one high.
LETTERS = {
    "A": (0.62, [[(0.0, -0.05), (0.14, 0.55), (0.30, 1.04), (0.36, 0.5), (0.52, -0.02)], [(0.02, 0.30), (0.30, 0.36), (0.66, 0.44)]]),
    "E": (0.52, [[(0.52, 0.96), (0.22, 1.0), (0.06, 0.78), (0.14, 0.55), (0.38, 0.54)], [(0.14, 0.55), (0.0, 0.24), (0.12, 0.0), (0.54, 0.10)]]),
    "F": (0.52, [[(0.62, 1.08), (0.30, 0.96), (0.10, 0.98), (0.08, 0.5), (0.0, -0.18)], [(0.04, 0.52), (0.24, 0.56), (0.46, 0.62)]]),
    "K": (0.62, [[(0.06, 1.05), (0.05, 0.5), (0.0, -0.08)], [(0.60, 1.12), (0.34, 0.72), (0.07, 0.46), (0.36, 0.26), (0.70, -0.16)]]),
    "O": (0.60, [[(0.34, 0.98), (0.10, 0.80), (0.02, 0.36), (0.20, 0.0), (0.46, 0.18), (0.52, 0.66), (0.30, 1.0), (0.12, 0.90)]]),
    "R": (0.60, [[(0.0, -0.06), (0.07, 0.5), (0.08, 0.98)], [(-0.06, 0.90), (0.26, 1.06), (0.48, 0.80), (0.30, 0.52), (0.08, 0.46), (0.34, 0.22), (0.62, -0.12)]]),
    "S": (0.52, [[(0.56, 0.98), (0.28, 1.06), (0.06, 0.80), (0.26, 0.54), (0.46, 0.28), (0.24, -0.02), (-0.06, 0.10)]]),
    "U": (0.60, [[(0.02, 1.0), (0.02, 0.36), (0.18, 0.0), (0.40, 0.16), (0.50, 0.62), (0.52, 1.02), (0.50, 0.42), (0.62, -0.04)]]),
    "Z": (0.56, [[(-0.02, 0.94), (0.28, 1.0), (0.54, 0.94), (0.26, 0.48), (0.0, 0.02), (0.32, 0.04), (0.64, -0.06)]]),
}


def scribble(m, seed, place, w, h, colour=0x15161A):
    """A writer's tag in marker: slanted letters with a chisel nib, a flourish, a stray dot.
    `place(u, v)` gives the point and normal u right and v up of its middle."""
    r = random.Random(seed)
    word = ["ZEK", "SEFO", "RAKS", "OZER", "FAKE", "SURO"][seed % 6]
    strokes, x = [], 0.0
    for k, c in enumerate(word):
        wide, lines = LETTERS[c]
        up, tall, lean = r.uniform(-0.06, 0.06), (1.22 if k == 0 else r.uniform(0.86, 1.02)), r.uniform(0.16, 0.26)
        for line in lines:
            strokes.append([(x + px * tall + lean * py + r.uniform(-0.02, 0.02), up + py * tall + r.uniform(-0.02, 0.02)) for px, py in line])
        x += wide * tall * r.uniform(0.86, 0.98)
    swoop = [(x + 0.30, 0.30), (x + 0.02, -0.22), (x * 0.5, -0.30), (0.0, -0.20), (-0.22, -0.34), (x * 0.4, -0.44)]
    strokes += [swoop, [(x + 0.24, 0.92), (x + 0.30, 1.04)], [(x + 0.35, 0.90), (x + 0.41, 1.02)]]
    wide = max(p[0] for q in strokes for p in q) + 0.24
    fit = min(w / wide, h / 1.75)
    nib = 0.085 * fit
    for line in strokes:
        pts = [np.array((p[0] * fit - (wide / 2 - 0.22) * fit, (p[1] - 0.40) * fit)) for p in smooth([(p[0], p[1], 0) for p in line], 5)]
        rows = []
        for i, p in enumerate(pts):
            d = pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]
            a = math.atan2(d[1], d[0])
            t = i / (len(pts) - 1)
            # The nib is held at 40 degrees; strokes start full and leave the wall quickly.
            half = nib * (0.42 + 0.58 * abs(math.sin(a - 0.70))) * min(1, 0.6 + 6 * t) * (1 - 0.65 * max(0, t - 0.8) / 0.2) / 2
            side = np.array((-math.sin(a), math.cos(a))) * half
            rows.append((p - side, p + side))
        for (a0, a1), (b0, b1) in zip(rows, rows[1:]):
            ends = [place(*a0), place(*b0), place(*b1), place(*a1)]
            q = [np.asarray(e[0], float) for e in ends]
            if np.dot(np.cross(q[1] - q[0], q[2] - q[0]), ends[0][1]) < 0:
                ends = ends[::-1]
            m.poly([e[0] for e in ends], colour, PAPER, 0.7, normals=[e[1] for e in ends])


def flat(x, y, z, s=1):
    """A place on a face at z that looks along +z, or -z with s = -1."""
    return lambda u, v: ((x + u * s, y + v, z), (0, 0, s))


def round_(radius, a, y):
    return lambda u, v: ((radius * math.sin(a + u / radius), y + v, radius * math.cos(a + u / radius)), (math.sin(a + u / radius), 0, math.cos(a + u / radius)))


def sticker(m, slot, place, w=0.13, tilt=0.0):
    c, s, h = math.cos(tilt), math.sin(tilt), w * 0.65
    q = [place(c * u - s * v, s * u + c * v)[0] for u, v in ((-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2))]
    m.sheet(slot, *q, colour=0xE9E5DA)


BRONZE, BRONZE_LIGHT, SEAM = 0x4B463F, 0x5D574E, 0x070707


def louvres(m, x0, x1, y0, y1, z, n, colour):
    """Tilted slats on both faces, thick enough to catch the light on their upper edge."""
    pitch = (y1 - y0) / n
    for s in (1, -1):
        for k in range(n):
            y = y0 + pitch * (k + 0.5)
            q = [(y - pitch * 0.42, z), (y - pitch * 0.30, z + 0.004), (y + pitch * 0.34, z - 0.028), (y + pitch * 0.30, z - 0.034)]
            for (a, b), (c, d) in zip(q, q[1:]):
                f = [(x0, a, b * s), (x1, a, b * s), (x1, c, d * s), (x0, c, d * s)]
                m.poly(f if s > 0 else f[::-1], colour, METAL, 0.42)


def screw(m, x, y, z, s=1, r=0.007, colour=0x8A8D8C):
    q = [(x + r * math.cos(math.tau * k / 8), y + r * math.sin(math.tau * k / 8), z + 0.0016 * s) for k in range(8)]
    m.poly(q if s > 0 else q[::-1], colour, METAL, 0.3)
    q = [(x - r * 0.75, y - 0.0012, z + 0.002 * s), (x + r * 0.75, y - 0.0012, z + 0.002 * s), (x + r * 0.75, y + 0.0012, z + 0.002 * s), (x - r * 0.75, y + 0.0012, z + 0.002 * s)]
    m.poly(q if s > 0 else q[::-1], 0x1A1A1A)


def light_case(m, x, y0, y1, d, far, slots=(0, 1), colour=None):
    """A backlit case 1.32 m wide between y0 and y1, centred on x. The door is a sheet of glass
    with a black printed border, hung in a frame; the poster is 26 mm behind it."""
    colour = BRONZE if colour is None else colour
    w, gx = 0.66, 0.625
    px, p0 = 0.585, y0 + 0.075
    p1 = p0 + 1.73
    top = y1
    if far:
        m.box((x - w, y0, -d), (x + w, top, d), colour, METAL, 0.45)
    else:
        for a, b in ((-w, -w + 0.022), (w - 0.022, w)):  # frame: stiles, sill and head
            m.box((x + a, y0, -d), (x + b, top, d), colour, METAL, 0.42, bevel=0.006)
        m.box((x - w + 0.022, y0, -d), (x + w - 0.022, y0 + 0.026, d), colour, METAL, 0.42, bevel=0.005)
        m.box((x - w + 0.022, top - 0.026, -d), (x + w - 0.022, top, d), colour, METAL, 0.42, bevel=0.005)
        g0, g1 = y0 + 0.031, top - 0.031
        for s in (1, -1):
            m.move((x, 0, 0), rot("y", 0 if s > 0 else math.pi))
            z = d - 0.004
            m.poly([(-w + 0.022, y0 + 0.026, z - 0.034), (w - 0.022, y0 + 0.026, z - 0.034), (w - 0.022, top - 0.026, z - 0.034), (-w + 0.022, top - 0.026, z - 0.034)], SEAM, PLASTIC, 0.9)
            hole = [(px, p0), (px, p1), (-px, p1), (-px, p0)]
            pane = [(gx + 0.008, g0), (gx + 0.008, g1), (-gx - 0.008, g1), (-gx - 0.008, g0)]
            for k in range(4):
                a, b, c, e = pane[k], pane[(k + 1) % 4], hole[(k + 1) % 4], hole[k]
                m.poly([(*a, z), (*b, z), (*c, z), (*e, z)], 0x050506, GLASS, 0.06)
                m.poly([(*b, z), (*a, z), (*a, z - 0.008), (*b, z - 0.008)], 0x2E3A36, GLASS, 0.15)  # the pane's own edge
                m.poly([(*e, z), (*c, z), (*c, z - 0.026), (*e, z - 0.026)], 0x101112, PLASTIC, 0.6)
            for px_ in (-0.4, 0.4):  # two locks in the sill, hinges under the head
                screw(m, px_, y0 + 0.013, d, r=0.0085)
                m.box((px_ - 0.045, top - 0.022, d - 0.002), (px_ + 0.045, top - 0.006, d + 0.004), BRONZE_LIGHT, METAL, 0.4, bevel=0.002)
        m.move()
    for i, s in zip(slots, (1, -1)):
        z = (d - 0.029 if not far else d + 0.003) * s
        m.sheet(i, (x - px * s, p0, z), (x + px * s, p0, z), (x + px * s, p1, z), (x - px * s, p1, z))


def citylight(m, far=False):
    """The city's free-standing panel: bronze uprights to the ground, a louvred head and a plinth."""
    w, d, h = 0.70, 0.085, 2.72
    if far:
        m.box((-w, 0.08, -d), (w, 0.6, d), BRONZE, METAL, 0.5)
        m.box((-w, 2.44, -d), (w, h, d), BRONZE, METAL, 0.5)
        light_case(m, 0, 0.6, 2.44, d, True)
        return
    m.box((-0.74, 0, -0.14), (0.74, 0.012, 0.14), 0x55524C, RUSTY, 0.62, bevel=0.003)
    for x in (-0.69, 0.69):  # uprights are half-round extrusions with a cap
        m.move((x, 0, 0))
        m.lathe([(0.0, 0.012), (0.052, 0.012), (0.052, h), (0.047, h + 0.008), (0, h + 0.012)], BRONZE, 14, METAL, 0.4)
        m.box((-0.03, 0.012, -d - 0.018), (0.03, h - 0.004, d + 0.018), BRONZE, METAL, 0.4, bevel=0.012)
        m.move()
        for z in (-0.118, 0.118):
            m.move((x, 0, z))
            m.lathe([(0.014, 0.012), (0.014, 0.024), (0.008, 0.024), (0.008, 0.038), (0, 0.039)], 0x837D73, 6, RUSTY, 0.85, sharp=0.2)
        m.move()
    m.box((-0.64, 0.045, -0.062), (0.64, 0.58, 0.062), BRONZE, METAL, 0.5, bevel=0.008)
    for s in (1, -1):  # service hatch with a seam, vents and four screws
        m.move(turn=rot("y", 0 if s > 0 else math.pi))
        m.box((-0.602, 0.082, 0.0622), (0.602, 0.548, 0.0626), SEAM)
        m.box((-0.598, 0.086, 0.0622), (0.598, 0.544, 0.066), BRONZE, METAL, 0.5, bevel=0.0025)
        for x in (-0.575, 0.575):
            for y in (0.11, 0.52):
                screw(m, x, y, 0.066)
        for k in range(6):
            m.box((-0.2, 0.14 + 0.02 * k, 0.0662), (0.2, 0.148 + 0.02 * k, 0.0668), SEAM, PLASTIC, 0.9)
    m.move()
    sticker(m, 40, flat(0.36, 0.33, 0.0678), 0.13, 0.12)
    sticker(m, 47, flat(-0.42, 0.24, 0.0678), 0.085, -0.3)
    sticker(m, 44, flat(0.31, 0.41, -0.0678, -1), 0.12, -0.08)
    scribble(m, 4, flat(-0.28, 0.38, -0.069, -1), 0.44, 0.17, 0xB9BCC0)
    light_case(m, 0, 0.6, 2.44, d, False)
    m.box((-0.64, 2.44, -0.045), (0.64, h - 0.03, 0.045), SEAM, PLASTIC, 0.9)
    louvres(m, -0.655, 0.655, 2.455, h - 0.03, d - 0.004, 6, BRONZE)
    m.box((-0.66, h - 0.03, -d - 0.006), (0.66, h - 0.004, d + 0.006), BRONZE, METAL, 0.45, bevel=0.006)


def lamp_panel(m, far=False):
    """The panel bolted to a lamp post, which stands at the origin. It reaches out along +x."""
    x, y0, y1, d = 0.86, 2.22, 4.08, 0.075
    light_case(m, x, y0, y1, d, far)
    if far:
        for y in (y0 + 0.3, y1 - 0.3):
            m.box((0, y - 0.03, -0.03), (0.22, y + 0.03, 0.03), BRONZE, METAL, 0.5)
        return
    for y in (y0 + 0.28, y1 - 0.28):
        m.box((0.09, y - 0.035, -0.03), (0.21, y + 0.035, 0.03), BRONZE, METAL, 0.5, bevel=0.004)
        m.move((0, y, 0))
        m.lathe([(0.098, -0.03), (0.102, -0.027), (0.102, 0.027), (0.098, 0.03)], 0x8F9492, 20, METAL, 0.4)  # strap round the post
        m.box((-0.13, -0.022, -0.012), (-0.095, 0.022, 0.012), 0x8F9492, METAL, 0.4, bevel=0.003)
        m.move()
        for z in (-0.031, 0.031):
            screw(m, 0.15, y, z, 1 if z > 0 else -1, 0.009)


def digital(m, far=False):
    """A slim LED totem: black glass from edge to edge and a cooling grille in the foot."""
    w, d, h = 0.64, 0.085, 2.72
    glass = 0x0B0C0D
    if far:
        m.box((-w, 0, -d), (w, h, d), glass, GLASS, 0.1)
    else:
        m.box((-w, 0, -d), (w, h, d), 0x1B1D1E, METAL, 0.35, bevel=0.012, skip="+z-z")
        for s in (0, math.pi):
            m.move(turn=rot("y", s))
            m.poly([(-w + 0.012, 0.52, d), (w - 0.012, 0.52, d), (w - 0.012, h - 0.012, d), (-w + 0.012, h - 0.012, d)], glass, GLASS, 0.1)
            m.poly([(-w + 0.012, 0.012, d), (w - 0.012, 0.012, d), (w - 0.012, 0.52, d), (-w + 0.012, 0.52, d)], 0x25282A, METAL, 0.5)
            for k in range(9):
                y, z = 0.11 + 0.036 * k, d + 0.002
                m.poly([(-0.46, y, z), (0.46, y, z), (0.46, y + 0.016, z), (-0.46, y + 0.016, z)], 0x050505)
        m.move()
    for i, s in enumerate((1, -1)):
        z = (d + 0.0025) * s
        m.sheet(50 + i, (-0.585 * s, 0.76, z), (0.585 * s, 0.76, z), (0.585 * s, 2.49, z), (-0.585 * s, 2.49, z))


def column(m, far=False):
    """The glazed advertising column of the 2000s: three curved bays, two posters in each."""
    body, light = BRONZE, BRONZE_LIGHT
    sides = 12 if far else 36
    if far:
        m.lathe([(0.66, 0), (0.66, 0.24), (0.61, 0.26), (0.61, 3.4), (0.67, 3.43), (0.67, 3.66), (0.4, 3.7), (0, 3.71)], body, sides)
    else:
        m.lathe([(0.655, 0), (0.67, 0.012), (0.67, 0.205), (0.66, 0.222), (0.625, 0.228)], 0x77736C, sides, STONE, 0.75)
        m.lathe([(0.612, 0.228), (0.612, 0.236), (0.62, 0.238), (0.62, 3.40)], [SEAM, body, body], sides, METAL, 0.42)
        crown = [(0.62, 3.40), (0.66, 3.404), (0.668, 3.412), (0.668, 3.436)]
        for k in range(5):  # louvred head
            y = 3.436 + 0.036 * k
            crown += [(0.632, y + 0.006), (0.664, y + 0.030), (0.667, y + 0.036)]
        crown += [(0.674, 3.622), (0.674, 3.65), (0.66, 3.664), (0.5, 3.682), (0, 3.70)]
        m.lathe(crown, body, sides, METAL, 0.42, sharp=0.35)
    half = math.radians(51.5)
    for bay in range(3):
        c = math.tau * bay / 3
        for k in range(2):
            m.patch(3 * k + bay, 0.632, c, 0.33 + k * 1.52, 0.632 * half * 2 - 0.05, 1.50, steps=4 if far else 10)
        if far:
            continue
        for a in (c - half, c + half):  # the curved pane's frame
            m.move(turn=rot("y", a))
            m.box((-0.014, 0.235, 0.61), (0.014, 3.4, 0.652), light, METAL, 0.45, skip="-z")
        m.move()
        m.lathe([(0.643, 0.235), (0.643, 0.33)], 0x232626, 10, GLASS, 0.2, arc=(c - half, c + half))
        m.lathe([(0.643, 3.35), (0.643, 3.4)], 0x232626, 10, GLASS, 0.2, arc=(c - half, c + half))
        m.lathe([(0.637, 1.83), (0.637, 1.85)], 0x232626, 10, GLASS, 0.2, arc=(c - half, c + half))
        a = c + math.pi / 3
        for y in (0.6, 2.9):  # locks on the mullion
            m.move((0.619 * math.sin(a), y, 0.619 * math.cos(a)), rot("y", a))
            m.box((-0.018, -0.018, 0), (0.018, 0.018, 0.006), 0xA9ADA9, METAL, 0.3)
        m.move()
        for k, (slot, y, tilt) in enumerate(((40, 1.38, 0.1), (45, 1.61, -0.16), (42, 1.24, -0.05), (48, 1.7, 0.2))):
            if (k + bay) % 2 == 0:
                m.patch(slot + bay, 0.624, a + 0.02 * (k - 1.5), y, 0.115, 0.075, colour=0xE9E5DA, steps=2, tilt=tilt)
        scribble(m, 20 + bay, round_(0.625, a, 0.95 + 0.1 * bay), 0.17, 0.12, [0x15161A, 0x2A3E8C, 0x15161A][bay])


def pasted(m, seed, dome, far=False):
    """A plastered cylinder with years of posters on it, some torn, some fresh."""
    R, H = 0.6, 3.05
    r = random.Random(seed)
    sides = 12 if far else 32
    m.lathe([(0.66, 0), (0.66, 0.3), (0.64, 0.33), (0.6, 0.335)], 0x24463A if dome else 0x77736B, sides, PAINT if dome else STONE, 0.6 if dome else 0.9)
    m.lathe([(0.6, 0.335), (0.6, H)], 0xA39D8F, sides, STONE, 0.9)
    if dome:  # the older pattern, with a cast green cornice and a bell roof
        m.lathe([(0.6, H - 0.05), (0.64, H - 0.04), (0.65, H), (0.72, H + 0.05), (0.735, H + 0.09), (0.72, H + 0.12), (0.62, H + 0.15), (0.52, H + 0.22), (0.4, H + 0.34), (0.24, H + 0.44), (0.09, H + 0.49), (0.06, H + 0.52)], 0x24463A, sides, param=0.5, sharp=0.7)
        m.lathe([(0.06, H + 0.52), (0.075, H + 0.55), (0.07, H + 0.6), (0.03, H + 0.64), (0, H + 0.65)], 0x24463A, 6 if far else 12, param=0.5, sharp=0.9)
    else:
        m.lathe([(0.6, H - 0.04), (0.665, H - 0.03), (0.672, H + 0.02), (0.62, H + 0.055), (0.0, H + 0.2)], 0x5C625F, sides, METAL, 0.55)
    lift = 0.03 if far else 0.0  # the coarse cylinder's flats would bury a print
    layer = 0.0
    for _ in range(44):  # torn remains and blanked-out sheets under the current ones
        layer += 0.00012
        w, h = r.uniform(0.18, 0.8), r.uniform(0.12, 0.7)
        args = r.uniform(0, math.tau), r.uniform(0.36, H - 0.1 - h), w, h, r.choice([0xD8D2C2, 0xC9C1AC, 0xE6E2D8, 0xB9AE97, 0x9DB0B4, 0xC9A79A, 0xE0D49A]), 4, r.uniform(-0.05, 0.05), PAPER, 0.9
        if not far:
            m.patch(None, R + 0.0032 + layer, *args)
    a, slot = 0.0, 0
    while a + 0.585 / R < math.tau - 0.02:  # a course of B1 posters, then notices wherever they fit
        w = 0.585
        layer += 0.0008
        m.patch(60 + slot % 9, R + 0.004 + lift + layer, a + w / R / 2, 1.42 + r.uniform(-0.05, 0.05), w, 0.865, steps=2 if far else 6, tilt=r.uniform(-0.012, 0.012), colour=r.choice([0xFFFFFF, 0xF6F2EA, 0xEDE9E0]))
        a += w / R + r.uniform(0.005, 0.06)
        slot += 1
    if not far:
        scribble(m, seed, round_(0.664, 2.1, 0.17), 0.5, 0.16, 0xC4C7C2 if dome else 0x1B1C20)
        scribble(m, seed + 3, round_(0.664, 5.0, 0.18), 0.36, 0.14, 0x9E2C3A)
    order = r.sample(range(12), 12)
    for y in (0.38, 0.72, 2.34):
        a = r.uniform(0, 0.8)
        end = a + math.tau - 0.75
        while a < end:
            if r.random() < (0.92 if y > 1 else 0.72):
                layer += 0.0002
                w = r.choice([0.42, 0.42, 0.36])
                order.append(order.pop(0))
                m.patch(20 + order[0], R + 0.006 + lift + layer, a + w / R / 2, y + r.uniform(-0.03, 0.07), w, w * 1.412, steps=2 if far else 4, tilt=r.uniform(-0.05, 0.05), colour=r.choice([0xFFFFFF, 0xF3EDDF, 0xE4DED0]))
            a += r.uniform(0.72, 0.86)


def vinyl(m, slot, s, W, H, z):
    """A printed sheet laced into its frame. It pulls at every eyelet and never hangs quite flat."""
    nx, ny, pitch = 36, 10, W * 2 / 9
    r = random.Random(slot)
    long = [(r.uniform(0.5, 1.6), r.uniform(-1.4, 1.4), r.uniform(0, 6), r.uniform(0.002, 0.0045)) for _ in range(4)]

    def at(i, j):
        x, y = (j / nx * 2 - 1) * W, (i / ny * 2 - 1) * H
        edge = min(H - abs(y), W - abs(x))
        pull = 0.007 * math.cos(math.tau * (x + W) / pitch) * math.exp(-(H - abs(y)) / 0.16) + 0.006 * math.cos(math.tau * (y + H) / 0.4) * math.exp(-(W - abs(x)) / 0.16)
        wave = sum(k * math.sin(a * x * 3 + b * y * 3 + c) for a, b, c, k in long) * min(1, edge / 0.2)
        return np.array((x * s, y, s * (z - pull + wave)))

    P = [[at(i, j) for j in range(nx + 1)] for i in range(ny + 1)]
    N = lambda i, j: np.cross(P[i][min(nx, j + 1)] - P[i][max(0, j - 1)], P[min(ny, i + 1)][j] - P[max(0, i - 1)][j])
    for i in range(ny):
        for j in range(nx):
            ids = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
            m.poly([P[a][b] for a, b in ids], 0xFFFFFF, normals=[N(a, b) for a, b in ids], uv=[(2 * slot + b / nx, 1 - a / ny) for a, b in ids])
    for k in range(10):
        for y in (-H, H):
            lace(m, (-W + pitch * k) * s * 0.985, y, 0, 1, z * s, s)
    for k in range(1, 6):
        for x in (-W, W):
            lace(m, x, -H + 0.4 * k, 1, 0, z * s, s)


def lace(m, x, y, ax, ay, z, s):
    """One eyelet with the cord that ties it to the frame."""
    if kit.detail < 1:
        return
    a, b = math.copysign(0.03, x) * ax, math.copysign(0.03, y) * ay
    m.move((x - a, y - b, z + 0.004 * s), rot("x", math.pi / 2 * s))
    m.lathe([(0.009, 0), (0.017, 0.002), (0.009, 0.004)], 0xA9ACA8, 8, METAL, 0.3)
    m.move()
    m.tube([(x - a, y - b, z + 0.004 * s), (x + a * 0.6, y + b * 0.6, z + 0.016 * s), (x + a * 1.9, y + b * 1.9, z + 0.008 * s)], 0.004, 0x24292A, 4, PLASTIC, 0.8, caps=False)


def channel(m, a, b, w, t, out, colour, param=0.62):
    """A rolled channel from a to b: a web and two flanges, open towards `out`."""
    a, b, out = (np.asarray(v, float) for v in (a, b, out))
    d = (b - a) / np.linalg.norm(b - a)
    side = np.cross(d, out)
    k = 0.007
    outline = [(-w / 2, 0), (w / 2, 0), (w / 2, t), (w / 2 - k, t), (w / 2 - k, k), (-w / 2 + k, k), (-w / 2 + k, t), (-w / 2, t)]
    rows = [[p + side * u + out * v for u, v in outline] for p in (a, b)]
    m.grid(rows, colour, RUSTY, param, True, 0.3)


def board(m, faces, lit, far=False, wall=False):
    """A 5.1 x 2.4 m billboard: vinyl laced into a steel frame on a post, or fixed to a wall."""
    frame, W, H, E = 0x4B564E, 2.55, 1.2, 0.055
    y = 0.0 if wall else 3.98
    back = 0.0 if wall else (0.16 if faces == 1 else -0.30)
    front = 0.14 if wall else 0.30
    slot = 15 if lit else 10
    m.move((0, y, 0))
    if far:
        m.box((-W - 0.12, -H - 0.12, back), (W + 0.12, H + 0.12, front), frame, RUSTY, 0.6)
        for i in range(faces):
            s = 1 if i == 0 else -1
            m.sheet(slot + i, (-W * s, -H, (front + 0.004) * s), (W * s, -H, (front + 0.004) * s), (W * s, H, (front + 0.004) * s), (-W * s, H, (front + 0.004) * s))
    else:
        o, lip = 0.12, front + 0.022
        for x0, y0, x1, y1 in ((-W - o, H + E, W + o, H + o), (-W - o, -H - o, W + o, -H - E), (-W - o, -H - E, -W - E, H + E), (W + E, -H - E, W + o, H + E)):
            m.box((x0, y0, back if faces == 1 else -lip), (x1, y1, lip), frame, RUSTY, 0.60, bevel=0.006)
        for x in (-W, -W / 3, W / 3, W):  # bolted joint plates, where the rust starts
            for q in (-H - 0.088, H + 0.088):
                for s in (1, -1)[:faces]:
                    m.box((x - 0.07, q - 0.030, min(lip * s, (lip + 0.006) * s)), (x + 0.07, q + 0.030, max(lip * s, (lip + 0.006) * s)), frame, RUSTY, 0.72, bevel=0.002)
                    for e in (-0.045, 0.045):
                        m.move((x + e, y + q, (lip + 0.006) * s), rot("x", math.pi / 2 * s))
                        m.lathe([(0.013, 0), (0.013, 0.008), (0.007, 0.008), (0.007, 0.014), (0, 0.014)], 0x6B5140, 6, RUSTY, 0.85, sharp=0.2)
                        m.move((0, y, 0))
        for i in range(faces):
            s = 1 if i == 0 else -1
            z = (front - 0.045) * s
            for k in range(3):  # the boards behind the sheet, seen round its edge
                x0, x1 = -W - E + (W + E) * 2 * k / 3 + 0.002, -W - E + (W + E) * 2 * (k + 1) / 3 - 0.002
                q = [(x0, -H - E, z), (x1, -H - E, z), (x1, H + E, z), (x0, H + E, z)]
                m.poly(q if s > 0 else q[::-1], 0x6E6A60, METAL, 0.8)
            keep = m.at
            vinyl_at = len(m.v)
            m.move()
            vinyl(m, slot + i, s, W, H, front - 0.012)
            for row in m.v[vinyl_at:]:
                row[1] += y
            m.at = keep
        if faces == 1 and not wall:  # behind: corrugated sheet on rails, hung from channels
            xs = np.linspace(-W - 0.05, W + 0.05, 61)
            wave = lambda k: 0.205 if k % 4 in (0, 1) else 0.225
            m.grid([[(-xs[k], q, wave(k)) for k in range(61)] for q in (-H - 0.05, H + 0.05)], 0x9A9C97, RUSTY, 0.56, sharp=0.2)
            m.move((0, y, 0))
            for q in (-0.85, 0.0, 0.85):
                channel(m, (-W - 0.05, q, 0.20), (W + 0.05, q, 0.20), 0.08, 0.045, (0, 0, -1), ZINC, 0.55)
            for x in (-1.9, -0.65, 0.65, 1.9):
                channel(m, (x, -H - 0.1, 0.155), (x, H + 0.1, 0.155), 0.10, 0.05, (0, 0, -1), ZINC, 0.58)
    if lit:
        for i in range(faces):
            s = 1 if i == 0 else -1
            for x in (-1.7, 0, 1.7):
                z = front * s
                m.move((0, y, 0))
                if not far:
                    m.box((x - 0.05, H + 0.12, z * 0.5 - 0.04), (x + 0.05, H + 0.135, z * 0.5 + 0.04), 0x5D6260, METAL, 0.5, bevel=0.002)
                    m.tube(smooth([(x, H + 0.13, z * 0.5), (x, H + 0.26, z * 0.7), (x, H + 0.29, z + 0.35 * s), (x, H + 0.24, z + 0.78 * s)], 4), 0.016, 0x5D6260, 8)
                    m.tube(smooth([(x + 0.02, H + 0.13, z * 0.4), (x + 0.024, H + 0.24, z * 0.7), (x + 0.03, H + 0.25, z + 0.35 * s), (x + 0.02, H + 0.21, z + 0.76 * s)], 3), 0.0045, 0x141617, 5, PLASTIC, 0.7)
                m.move((x, y + H + 0.20, z + 0.86 * s), rot("x", 0.75 * s))
                if far:
                    m.box((-0.17, -0.035, -0.09), (0.17, 0.035, 0.09), 0x303435, METAL, 0.45)
                else:  # a cast floodlight: finned back, framed glass
                    m.box((-0.17, -0.030, -0.095), (0.17, 0.012, 0.095), 0x3A3F40, METAL, 0.5, bevel=0.012)
                    for k in range(9):
                        m.box((-0.13 + 0.032 * k - 0.003, 0.012, -0.075), (-0.13 + 0.032 * k + 0.003, 0.042, 0.075), 0x3A3F40, METAL, 0.5, skip="-y")
                    m.box((-0.172, -0.038, -0.097), (0.172, -0.030, 0.097), 0x2A2E2F, METAL, 0.4, bevel=0.003)
                z0 = -0.0365 if far else -0.0386
                m.poly([(-0.15, z0, -0.075), (0.15, z0, -0.075), (0.15, z0, 0.075), (-0.15, z0, 0.075)], 0xFFF4DE, LAMP, 1.0)
    m.move()
    if wall:
        return
    top = y + (0.95 if faces == 1 else -H - 0.12)
    if far:
        m.box((-0.15, 0, -0.15), (0.15, top, 0.15), STEEL, METAL, 0.6)
        return
    # A rolled tube on a bolted plate, stiffened by gussets, in a concrete foot.
    m.lathe([(0.165, 0.1), (0.165, 0.22), (0.165, 0.7), (0.165, top - 0.3), (0.165, top), (0, top + 0.01)], [0x7E807A, STEEL, STEEL, STEEL, STEEL], 24, RUSTY, 0.58)
    m.lathe([(0.168, 0.105), (0.186, 0.108), (0.178, 0.122), (0.166, 0.128)], 0x6A5F54, 24, RUSTY, 0.8)  # the weld
    m.lathe([(0.1655, 2.02), (0.168, 2.022), (0.168, 2.03), (0.1655, 2.032)], STEEL, 24, RUSTY, 0.62)
    m.box((-0.29, 0.08, -0.29), (0.29, 0.105, 0.29), 0x7E807A, RUSTY, 0.74, bevel=0.003)
    for k, (a, h) in enumerate(((0.3, 1.52), (0.9, 1.34), (-0.5, 1.63), (2.9, 1.45), (3.6, 1.6))):
        m.patch(40 + k * 3 % 10, 0.168 + 0.001 * k, a, h, 0.12, 0.078, colour=0xE9E5DA, steps=4, tilt=0.25 * math.sin(k * 2.3))
    scribble(m, 31, round_(0.169, 0.1, 1.12), 0.26, 0.14)
    m.box((-0.42, -0.2, -0.38), (0.42, 0.08, 0.38), CONCRETE, STONE, 0.9, bevel=0.025)
    for k in range(4):
        m.move(turn=rot("y", math.pi / 2 * k))
        for s in (-0.006, 0.006):
            q = [(s, 0.105, 0.16), (s, 0.105, 0.27), (s, 0.13, 0.27), (s, 0.3, 0.175), (s, 0.3, 0.16)]
            m.poly(q if s < 0 else q[::-1], 0x7E807A, RUSTY, 0.7)
        q = [(-0.006, 0.13, 0.27), (0.006, 0.13, 0.27), (0.006, 0.3, 0.175), (-0.006, 0.3, 0.175)]
        m.poly(q, 0x7E807A, RUSTY, 0.8)
        m.move(rot("y", math.pi / 2 * k) @ np.array((0.225, 0.105, 0.225)))
        m.lathe([(0.030, 0), (0.030, 0.004), (0.022, 0.004), (0.022, 0.024), (0.013, 0.024), (0.013, 0.05), (0, 0.052)], 0x6B5140, 6, RUSTY, 0.86, sharp=0.2)
    m.move()
    if faces == 1:
        for h in (-0.85, 0.0, 0.85):  # welded brackets from the post to the channels
            m.box((-0.70, y + h - 0.05, 0.085), (0.70, y + h + 0.05, 0.106), STEEL, RUSTY, 0.6, bevel=0.003)
        m.box((-0.17, y - 0.95, 0.0), (0.17, y + 0.95, 0.087), STEEL, RUSTY, 0.58, bevel=0.004)
        for s in (-1, 1):  # braces from the post up to the outer channels
            m.tube([(s * 0.13, y - 1.65, 0.02), (s * 1.86, y - 0.98, 0.10)], 0.03, STEEL, 10, RUSTY, 0.62)
    else:
        m.box((-1.9, top - 0.02, -0.12), (1.9, top + 0.13, 0.12), STEEL, RUSTY, 0.6, bevel=0.006)
        for s in (-1, 1):
            m.tube([(s * 0.13, top - 0.7, 0), (s * 1.5, top - 0.01, 0)], 0.035, STEEL, 10, RUSTY, 0.62)


def print_plane(m, far=False):
    """One portrait print of unit size, scaled by its instance to a shelter's light box."""
    m.sheet(9, (-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0))


def scooter(m, far=False, fallen=False):
    """A shared scooter of the invented operator Jede, on its stand or knocked over."""
    body, dark, teal, rubber = 0xE4E6E1, 0x24282A, 0x12998C, 0x1B1C1D
    lean = rot("x", 1.40) if fallen else rot("x", -0.10)
    m.move((0, 0.085 if fallen else 0.008, 0), lean)
    F, R, W = -0.60, 0.50, 0.125  # wheel centres and radius
    if far:
        m.box((-0.42, 0.11, -0.085), (0.40, 0.19, 0.085), dark)
        m.box((-0.60, 0.15, -0.035), (-0.52, 0.62, 0.035), teal)
        m.box((-0.54, 0.6, -0.03), (-0.46, 1.17, 0.03), body)
        m.box((-0.47, 1.16, -0.25), (-0.42, 1.2, 0.25), dark)
        for x in (F, R):
            m.box((x - 0.11, 0.0, -0.025), (x + 0.11, 0.23, 0.025), rubber)
        m.move()
        return
    base = m.at
    for x in (F, R):  # tyre with a tread, wheel disc and motor cap
        m.at = (base[0] @ rot("x", math.pi / 2), base[1] + base[0] @ np.array((x, W, 0)))
        m.lathe([(0.086, -0.022), (0.106, -0.026), (0.119, -0.018), (W, -0.007), (W, 0.007), (0.119, 0.018), (0.106, 0.026), (0.086, 0.022)], rubber, 22, PLASTIC, 0.82, sharp=1.2)
        m.lathe([(0, -0.036), (0.034, -0.036), (0.040, -0.031), (0.046, -0.022), (0.078, -0.015), (0.087, -0.021), (0.087, 0.021), (0.078, 0.015), (0.046, 0.022), (0.040, 0.031), (0.034, 0.036), (0, 0.036)], [0x8E9494, 0x8E9494, dark, 0x5A6062, dark, dark, dark, 0x5A6062, dark, 0x8E9494, 0x8E9494], 22, METAL, 0.38)
    m.at = base
    # One casting runs from the tail through the deck and up the swan neck.
    path = [((0.43, 0.150), 0.13, 0.045), ((0.415, 0.152), 0.155, 0.075), ((0.34, 0.150), 0.168, 0.092), ((0.0, 0.146), 0.170, 0.092), ((-0.31, 0.150), 0.166, 0.092), ((-0.385, 0.165), 0.135, 0.090), ((-0.445, 0.195), 0.100, 0.088), ((-0.495, 0.243), 0.078, 0.086), ((-0.532, 0.305), 0.070, 0.080), ((-0.552, 0.37), 0.066, 0.076)]
    rings = []
    for i, ((x, y), w, h) in enumerate(path):
        (x0, y0), (x1, y1) = path[max(0, i - 1)][0], path[min(len(path) - 1, i + 1)][0]
        t = np.array((x1 - x0, y1 - y0, 0)) / math.hypot(x1 - x0, y1 - y0)
        rings.append(ring((x, y, 0), (0, 0, 1), (t[1], -t[0], 0), w, h, 20, 4.5))
    m.loft(rings, lambda i, j: teal if 1 < i < 4 and j in (0, 9, 10, 19) else dark, PLASTIC, 0.5, 0.9)
    m.box((-0.33, 0.190, -0.071), (0.385, 0.195, 0.071), rubber, PLASTIC, 0.92, bevel=0.002)
    for k in range(9):
        m.box((-0.31, 0.195, -0.060 + 0.015 * k - 0.0035), (0.365, 0.1965, -0.060 + 0.015 * k + 0.0035), 0x2C2E2F, PLASTIC, 0.95, skip="-x+x-y")
    # Stem: head tube, painted lower length, pale upper length, all leaning back a little.
    S = lambda y: (-0.600 + (y - 0.17) * 0.145, y, 0)
    up = np.array((0.145, 1, 0)) / math.hypot(0.145, 1)
    front = np.array((up[1], -up[0], 0))
    section = lambda y, w, h: ring(S(y), (0, 0, 1), front, w, h, 14, 2.8)
    m.loft([section(y, w, h) for y, w, h in ((0.268, 0.050, 0.052), (0.276, 0.058, 0.060), (0.41, 0.058, 0.060), (0.418, 0.050, 0.052))], dark, METAL, 0.45)
    m.loft([section(y, 0.050, 0.066) for y in (0.40, 0.55, 0.74)], teal, PAINT, 0.35, caps=False)
    m.loft([section(y, 0.0505, 0.0665) for y in (0.738, 0.748)], 0x101112, PLASTIC, 0.7, caps=False)
    m.loft([section(y, 0.050, 0.066) for y in (0.746, 0.95, 1.13)], body, PAINT, 0.35, caps=False)
    m.loft([section(y, w, h) for y, w, h in ((1.125, 0.056, 0.074), (1.14, 0.062, 0.084), (1.19, 0.064, 0.092), (1.205, 0.056, 0.082))], dark, PLASTIC, 0.45, 0.5)
    for z in (-0.041, 0.041):  # fork
        m.loft([ring((x, y, z), (0, 0, 1), (1, 0, 0), 0.016, w, 8, 2.6) for x, y, w in ((-0.587, 0.272, 0.046), (-0.592, 0.22, 0.036), (-0.600, 0.15, 0.034), (-0.600, 0.105, 0.036))][::-1], dark, METAL, 0.45)
    m.loft([ring((-0.586, y, 0), (0, 0, 1), (1, 0, 0), 0.10, 0.052, 12, 4) for y in (0.262, 0.284)], dark, METAL, 0.45)
    for cx, a0, a1, w in ((F, 0.55, 2.75, 0.062), (R, 0.15, 2.45, 0.066)):  # mudguards, curved both ways
        rows = []
        for k in range(10):
            a = a0 + (a1 - a0) * k / 9
            rows.append([(cx + (W + 0.017 - 0.012 * abs(q) ** 3) * math.cos(a), W + (W + 0.017 - 0.012 * abs(q) ** 3) * math.sin(a), q * w / 2) for q in (-1, -0.6, 0, 0.6, 1)])
        m.grid(rows, dark, PLASTIC, 0.5, sharp=1.2, back=True)
    m.loft([ring((R + x, y, 0), (0, 0, 1), (0, 1, 0), 0.052, 0.030, 10, 3) for x, y in ((0.150, 0.150), (0.139, 0.152))], 0xA51D18, LAMP, 0.6)
    # Handlebar, grips, levers, bell, and the cables that loop into the stem.
    m.tube([(-0.415, 1.178, -0.255), (-0.432, 1.190, -0.17), (-0.447, 1.193, -0.06), (-0.447, 1.193, 0.06), (-0.432, 1.190, 0.17), (-0.415, 1.178, 0.255)], 0.0125, dark, 10, METAL, 0.45)
    for s in (-1, 1):
        a, b = np.array((-0.4295, 1.188, s * 0.158)), np.array((-0.4145, 1.1775, s * 0.262))
        at = lambda t: a + (b - a) * t
        m.tube([at(t) for t in (0, 0.03, 0.06, 0.12, 0.92, 0.95, 1)], [0.021, 0.022, 0.0175, 0.0165, 0.017, 0.0205, 0.019], rubber, 12, PLASTIC, 0.9)
        m.tube([(-0.452, 1.186, s * 0.118), (-0.474, 1.176, s * 0.135), (-0.482, 1.166, s * 0.18), (-0.470, 1.157, s * 0.235)], [0.008, 0.007, 0.0055, 0.006], 0xA2A7A6, 7, METAL, 0.35)
        m.box((-0.462, 1.176, s * 0.128 - 0.014), (-0.428, 1.205, s * 0.128 + 0.014), dark, PLASTIC, 0.5, bevel=0.005)
        m.tube(smooth([(-0.476, 1.176, s * 0.125), (-0.530, 1.165, s * 0.095), (-0.548, 1.09, s * 0.055), (-0.522, 1.0, s * 0.032), (-0.486, 0.96, s * 0.022)], 3), 0.0032, 0x0E0F10, 5, PLASTIC, 0.7)
    # Display, with a phone clamp above it, and the code to scan.
    m.box((-0.468, 1.196, -0.040), (-0.418, 1.213, 0.040), dark, PLASTIC, 0.35, bevel=0.006)
    m.box((-0.458, 1.2128, -0.030), (-0.428, 1.2134, 0.030), 0x0B1411, GLASS, 0.1)
    for z in (-0.045, 0.045):
        m.box((-0.462, 1.206, z - 0.006), (-0.424, 1.246, z + 0.006), dark, PLASTIC, 0.6, bevel=0.003)
    lamp = [ring(np.array(S(1.05)) + front * -k, (0, 0, 1), up, w, h, 12, 3) for k, w, h in ((0.030, 0.036, 0.062), (0.040, 0.034, 0.060), (0.043, 0.026, 0.050))]
    m.loft(lamp, lambda i, j: dark if i == 0 else 0xF4F8F6, LAMP, 0.55)
    r = random.Random(5)
    plate = lambda u, v, k: tuple(np.array(S(0.885)) + front * (0.0345 + k) + up * v + np.array((0, 0, -u)))
    quad = lambda u, v, w, h, k, c: m.poly([plate(u, v, k), plate(u + w, v, k), plate(u + w, v + h, k), plate(u, v + h, k)], c, PAPER, 0.5)
    quad(-0.021, -0.036, 0.042, 0.072, 0.0, 0xF4F4F0)
    for i in range(8):
        for j in range(8):
            corner = (i < 3 and j < 3) or (i < 3 and j > 4) or (i > 4 and j > 4)
            if corner and (i, j) not in ((1, 1), (1, 6), (6, 6)) or not corner and r.random() < 0.5:
                quad(-0.018 + 0.0045 * i, -0.008 + 0.0045 * j, 0.0045, 0.0045, 0.0004, 0x111213)
    for k in range(2):
        quad(-0.016, -0.028 + 0.008 * k, 0.032 - 0.010 * k, 0.003, 0.0004, 0x55595A)
    for s in (1, -1):  # the operator's name up the stem and along the deck
        o = m.at
        m.at = (o[0] @ rot("y", 0 if s > 0 else math.pi), o[1])
        stem, near = m.at, 0.0256
        m.at = (stem[0] @ rot("z", s * -math.atan(0.145) + math.pi / 2), stem[1] + stem[0] @ np.array((s * S(0.575)[0], 0.575, near)))
        m.text("Jede", 0.062, (0, -0.017, 0), 0xF2F4F0, "bahnschrift.ttf")
        m.at = o
    for s in (-1, 1):  # twin legs of the stand
        leg = [(-0.10, 0.11, s * 0.045), (0.0, 0.088, s * 0.052), (0.06, 0.086, s * 0.055), (0.085, 0.088, s * 0.058)] if fallen else [(-0.10, 0.11, s * 0.045), (-0.055, 0.045, s * 0.085), (-0.045, 0.006, s * 0.108), (-0.02, 0.003, s * 0.112)]
        m.tube(leg, 0.0075, 0x8E9494, 7, METAL, 0.45)
    m.move()
    m.settle(lean @ np.array((-0.05, 0.30, 0)) + base[1])


def wheelie(m, far=False):
    """A 240-litre household bin: dark moulded body, and a lid whose colour says what goes in."""
    body, H = 0x33373A, 1.0
    if far:
        lo, hi = [[(x * a, y, z * b) for x, z in ((-1, -1), (-1, 1), (1, 1), (1, -1))] for y, a, b in ((0.03, 0.22, 0.25), (H, 0.29, 0.35))]
        for i in range(4):
            j = (i + 1) % 4
            m.poly([lo[i], lo[j], hi[j], hi[i]], body, PLASTIC, 0.6)
        m.box((-0.295, H - 0.02, -0.36), (0.295, H + 0.055, 0.37), 0xFFFFFF, TINT, 0.6)
        m.box((-0.28, 0, -0.35), (0.28, 0.2, -0.2), 0x17191A)
        return
    loop = lambda y, w, d, z, n=32, k=6.5: ring((0, y, z), (0, 0, 1), (1, 0, 0), d, w, n, k)
    # Set in at the back below 0.27, where the wheels go.
    shape = [(0.030, 0.40, 0.40, 0.045), (0.042, 0.43, 0.43, 0.045), (0.235, 0.452, 0.452, 0.052), (0.285, 0.470, 0.585, -0.008), (0.300, 0.474, 0.592, -0.008), (0.62, 0.516, 0.638, -0.004), (0.925, 0.548, 0.682, 0.0), (0.935, 0.580, 0.716, 0.0), (0.985, 0.584, 0.720, 0.0), (H, 0.572, 0.708, 0.0)]
    m.loft([loop(*q) for q in shape], body, PLASTIC, 0.56, 0.45)
    front = lambda y: np.interp(y, [q[0] for q in shape], [q[3] + q[2] / 2 for q in shape])
    side = lambda y: np.interp(y, [q[0] for q in shape], [q[1] / 2 for q in shape])
    for x in (-0.155, 0.155):  # ribs drawn up the front, and one up each side
        m.loft([ring((x, y, front(y) - 0.002), (0, 0, 1), (1, 0, 0), 0.016, w, 8, 4) for y, w in ((0.33, 0.010), (0.36, 0.022), (0.84, 0.022), (0.87, 0.010))], body, PLASTIC, 0.56, 0.9)
    for s in (-1, 1):
        for z in (-0.12, 0.13):
            m.loft([ring((s * (side(y) - 0.002), y, z), (0, 0, 1), (1, 0, 0), w, 0.016, 8, 4) for y, w in ((0.36, 0.010), (0.39, 0.022), (0.87, 0.022), (0.90, 0.010))], body, PLASTIC, 0.56, 0.9)
    # The comb bar the lorry lifts it by, held off the body on little webs.
    m.loft([ring((x, 0.915, 0.386), (0, 1, 0), (0, 0, 1), h, t, 12, 5) for x, h, t in ((-0.225, 0.040, 0.010), (-0.217, 0.052, 0.016), (0.217, 0.052, 0.016), (0.225, 0.040, 0.010))], body, PLASTIC, 0.5, 0.6)
    m.box((-0.215, 0.925, 0.335), (0.215, 0.938, 0.384), body, PLASTIC, 0.56)
    for k in range(7):
        x = -0.195 + 0.065 * k
        m.poly([(x, 0.86, front(0.86)), (x, 0.90, 0.383), (x, 0.926, 0.383), (x, 0.926, front(0.92))], body, PLASTIC, 0.56)
        m.poly([(x, 0.86, front(0.86)), (x, 0.90, 0.383), (x, 0.926, 0.383), (x, 0.926, front(0.92))][::-1], body, PLASTIC, 0.56)
    # The lid: skirt, rolled edge, a groove, and a shallow dome that falls to the front.
    fall = lambda q, k: np.array((q[0], q[1] - 0.030 * k * (q[2] / 0.36) - 0.006 * (abs(q[0]) / 0.29) ** 3, q[2]))
    lid = [(H - 0.016, 1.0, 0), (H + 0.016, 1.0, 0.2), (H + 0.028, 0.975, 0.5), (H + 0.036, 0.90, 1), (H + 0.031, 0.875, 1), (H + 0.052, 0.80, 1), (H + 0.064, 0.50, 1), (H + 0.068, 0.006, 1)]
    m.loft([[fall(q, k) for q in loop(y, 0.604 * w, 0.735 * w, 0.004)] for y, w, k in lid], 0xFFFFFF, TINT, 0.5, 0.5, caps=False)
    m.loft([[p + np.array((0, -0.05 * (1 - (x / 0.13) ** 4) * 0.2, 0)) for p in ring((x, H - 0.008, 0.386), (0, 1, 0), (0, 0, 1), 0.016, 0.052, 10, 4)] for x in (-0.13, -0.115, -0.05, 0.05, 0.115, 0.13)], 0xFFFFFF, TINT, 0.5, 0.7)
    # Hinges and the push bar behind.
    for s in (-1, 1):
        m.loft([ring((s * 0.20, y, z), (0, 0, 1), (1, 0, 0), d, 0.042, 10, 4) for y, z, d in ((0.88, -0.345, 0.02), (0.955, -0.385, 0.075), (0.985, -0.395, 0.075), (1.0, -0.395, 0.045))], body, PLASTIC, 0.56, 0.7)
        m.tube([(s * 0.165, H - 0.005, -0.375), (s * 0.235, H - 0.005, -0.375)], 0.017, 0xF0F0F0, 10, TINT, 0.5)
    m.tube([(-0.235, 0.970, -0.408), (0.235, 0.970, -0.408)], 0.0155, body, 12, PLASTIC, 0.45)
    m.tube([(-0.275, 0.10, -0.232), (0.275, 0.10, -0.232)], 0.011, 0x777B7B, 8, RUSTY, 0.8)
    at = m.at
    for s in (-1, 1):
        m.at = at
        m.loft([ring((s * 0.17, y, -0.20), (0, 0, 1), (1, 0, 0), d, 0.03, 8, 5) for y, d in ((0.075, 0.09), (0.13, 0.11), (0.27, 0.17))], body, PLASTIC, 0.6, 0.7)
        m.at = (rot("z", -s * math.pi / 2), np.array((s * 0.252, 0.10, -0.232)))
        m.lathe([(0.0, -0.026), (0.075, -0.026), (0.092, -0.024), (0.100, -0.014), (0.100, 0.014), (0.092, 0.024), (0.078, 0.026), (0.074, 0.012), (0.034, 0.008), (0.028, 0.030), (0.012, 0.032), (0.0, 0.028)], [0x17181A] * 7 + [0x2A2D2F] * 4, 24, PLASTIC, 0.85, sharp=0.7)
    m.at = at
    # The hauliers' label, printed and half rubbed off, on the front.
    z = lambda y: front(y) + 0.0015
    m.poly([(-0.055, 0.70, z(0.70)), (0.055, 0.70, z(0.70)), (0.055, 0.785, z(0.785)), (-0.055, 0.785, z(0.785))], 0xD9D6CB, PAPER, 0.7)
    r = random.Random(8)
    x = -0.046
    while x < 0.044:
        w = r.choice((0.0014, 0.0022, 0.0036))
        m.poly([(x, 0.712, z(0.712) + 0.0006), (x + w, 0.712, z(0.712) + 0.0006), (x + w, 0.742, z(0.742) + 0.0006), (x, 0.742, z(0.742) + 0.0006)], 0x1A1A1A, PAPER, 0.7)
        x += w + r.choice((0.0016, 0.003))
    m.poly([(-0.046, 0.755, z(0.755) + 0.0006), (0.030, 0.755, z(0.755) + 0.0006), (0.030, 0.772, z(0.772) + 0.0006), (-0.046, 0.772, z(0.772) + 0.0006)], 0x2E6B45, PAPER, 0.7)


def barrier(m, x, z, turn, width=1.45, lamp=True, far=False, colour=0xB02A1C):
    """A moulded plastic roadworks barrier: reflective board above, bars, toe board, rubber feet."""
    base, off = rot("y", turn), np.array((x, 0, z))
    m.at = (base, off)
    w = width / 2 - 0.012
    if far:
        m.box((-w, 0.77, -0.02), (w, 0.99, 0.02), 0xFFFFFF, STRIPE, 0.6)
        m.box((-w, 0.13, -0.02), (w, 0.32, 0.02), colour, PLASTIC, 0.7)
        return m.move()
    if kit.detail < 1:
        for y0, y1 in ((0.755, 0.995), (0.12, 0.31), (0.66, 0.70)):
            m.box((-w, y0, -0.02), (w, y1, 0.02), colour, PLASTIC, 0.62)
        for s in (-1, 1):
            z, q = s * 0.0215, s * (w - 0.024)
            quad = [(-w + 0.075, 0.785, z), (w - 0.075, 0.785, z), (w - 0.075, 0.965, z), (-w + 0.075, 0.965, z)]
            m.poly(quad if s > 0 else quad[::-1], 0xFFFFFF, STRIPE, 0.6)
            m.box((q - 0.022, 0.05, -0.022), (q + 0.022, 1.0, 0.022), colour, PLASTIC, 0.62, skip="-y")
            m.box((q - 0.105, 0, -0.38), (q + 0.105, 0.07, 0.38), 0x202020, RUBBER, 0.95, skip="-y")
        n = round((2 * w - 0.1) / 0.135)
        for i in range(1, n):
            q = -w + 0.024 + (2 * w - 0.048) * i / n
            m.box((q - 0.015, 0.30, -0.012), (q + 0.015, 0.67, 0.012), colour, PLASTIC, 0.62, skip="-y+y-x+x")
        if lamp:
            q = w - 0.024
            m.box((q - 0.08, 1.0, -0.035), (q + 0.08, 1.14, 0.035), 0xD79A12, PLASTIC, 0.5)
            m.at = (base @ rot("x", math.pi / 2), base @ np.array((q, 1.235, 0)) + off)
            m.lathe([(0.0, -0.045), (0.09, -0.040), (0.105, 0.0), (0.09, 0.040), (0.0, 0.045)], 0xE8820F, 16, LAMP, 0.7)
        return m.move()
    for s in (-1, 1):  # hollow end posts, waisted where the hooks sit
        rows = [ring((s * (w - 0.024), y, 0), (0, 0, 1), (1, 0, 0), k, k, 8, 5) for y, k in ((0.05, 0.036), (0.08, 0.047), (0.985, 0.047), (1.0, 0.036))]
        m.loft(rows, colour, PLASTIC, 0.62, 0.6)
        m.box((s * w - 0.006, 0.60, -0.012), (s * w + 0.010, 0.66, 0.012), colour, PLASTIC, 0.62, bevel=0.003)
    board = lambda y0, y1, t: m.loft([ring((q, (y0 + y1) / 2, 0), (0, 1, 0), (0, 0, 1), (y1 - y0) * k, t * k, 12, 9) for q, k in ((-w + 0.04, 0.97), (-w + 0.05, 1), (w - 0.05, 1), (w - 0.04, 0.97))], colour, PLASTIC, 0.62, 0.6)
    board(0.755, 0.995, 0.042)
    board(0.12, 0.31, 0.036)
    board(0.66, 0.70, 0.034)
    for s in (-1, 1):  # the foil, set in a shallow frame, its corners lifting
        m.box((-w + 0.075, 0.785, s * 0.0205), (w - 0.075, 0.965, s * 0.0222), 0xFFFFFF, STRIPE, 0.6)
    n = max(4, round((2 * w - 0.1) / 0.135))
    for i in range(1, n):
        q = -w + 0.024 + (2 * w - 0.048) * i / n
        m.loft([ring((q, y, 0), (0, 0, 1), (1, 0, 0), 0.026, 0.034, 6, 3) for y in (0.30, 0.67)], colour, PLASTIC, 0.62, 0.9, caps=False)
    for s in (-1, 1):  # feet pressed from old tyres: sloped ends, a socket, the grip hole
        q = s * (w - 0.024)
        m.loft([ring((q, y, 0), (0, 0, 1), (1, 0, 0), d, b, 12, 7) for y, d, b in ((0.0, 0.76, 0.215), (0.012, 0.78, 0.225), (0.055, 0.76, 0.215), (0.095, 0.40, 0.18), (0.103, 0.37, 0.165))], 0x202020, RUBBER, 0.95, 0.5)
        for e in (-1, 1):
            m.box((q - 0.05, 0.0555, e * 0.27 - 0.022), (q + 0.05, 0.0795, e * 0.27 + 0.022), 0x0B0B0B, PLASTIC, 0.95)
    if lamp:  # a battery lamp: yellow case, black clamp, ribbed amber lens on both sides
        q = w - 0.024
        m.box((q - 0.03, 0.985, -0.03), (q + 0.03, 1.03, 0.03), 0x1A1C1D, PLASTIC, 0.7, bevel=0.005)
        m.loft([ring((q, y, 0), (0, 0, 1), (1, 0, 0), 0.075 * k, 0.17 * k, 16, 6) for y, k in ((1.025, 0.93), (1.035, 1), (1.13, 1), (1.14, 0.95))], 0xD79A12, PLASTIC, 0.5, 0.6)
        m.at = (base @ rot("x", math.pi / 2), base @ np.array((q, 1.235, 0)) + off)
        m.lathe([(0.0, -0.030), (0.099, -0.030), (0.105, -0.022), (0.105, 0.022), (0.099, 0.030), (0.0, 0.030)], 0xD79A12, 24, PLASTIC, 0.5)
        for s in (-1, 1):
            lens = [(0.090, 0.030), (0.086, 0.037), (0.064, 0.043), (0.060, 0.041), (0.034, 0.048), (0.0, 0.050)]
            m.at = (base @ rot("x", s * math.pi / 2), base @ np.array((q, 1.235, 0)) + off)
            # Brightest where the bulb shines straight through, dark in the grooves.
            m.lathe(lens, [0x9A4A06, 0xDE7A10, 0x7A3804, 0xEE9420, 0xFFC45A], 20, LAMP, 0.55, sharp=0.9)
    m.move()


def barrow(m):
    """A builder's wheelbarrow with a little wet mortar left in it. The wheel points to +x."""
    green, o = 0x35573A, m.at

    def put(at, turn=np.eye(3)):
        m.at = (o[0] @ turn, o[0] @ np.asarray(at, float) + o[1])

    tray = [(0.300, 0.30, 0.46, 0.00), (0.315, 0.36, 0.53, 0.00), (0.45, 0.50, 0.72, 0.02), (0.575, 0.62, 0.90, 0.05)]
    loop = lambda y, d, l, c, k=0: ring((c, y, 0), (0, 0, 1), (1, 0, 0), d - k, l - k, 20, 4.5)
    m.loft([loop(*t) for t in tray], green, RUSTY, lambda i, j: (0.75, 0.7, 0.62, 0.9)[i], 0.8, caps=False)
    m.poly(loop(*tray[0])[::-1], green, RUSTY, 0.8)
    m.grid([[p for p in loop(*t, 0.006)[::-1]] for t in tray], 0x7E7A70, RUSTY, 0.8, True, 0.8)
    m.tube(loop(0.577, 0.625, 0.905, 0.05), 0.009, green, 6, RUSTY, 0.9, closed=True)
    m.grid([[((x * 2 - 1) * 0.29 * (1 - 0.1 * abs(z * 2 - 1)) + 0.01, 0.385 + 0.03 * math.sin(5 * x + 2) * math.sin(4 * z + 1) - 0.03 * x, (z * 2 - 1) * 0.20) for z in (j / 10 for j in range(11))] for x in (i / 12 for i in range(13))], 0x77746C, STONE, 1.0, sharp=1.4)
    steel = 0x4A4F50
    for s in (-1, 1):
        m.tube(smooth([(-0.86, 0.60, s * 0.29), (-0.62, 0.55, s * 0.28), (-0.30, 0.31, s * 0.20), (0.22, 0.27, s * 0.15), (0.55, 0.195, s * 0.075)], 4), 0.016, steel, 8, RUSTY, 0.7)
        m.tube([(-0.875, 0.603, s * 0.2905), (-0.745, 0.576, s * 0.2855)], 0.021, 0x141414, 10, PLASTIC, 0.85)
        m.tube(smooth([(-0.32, 0.33, s * 0.205), (-0.37, 0.06, s * 0.235), (-0.34, 0.013, s * 0.235), (-0.20, 0.013, s * 0.225), (-0.15, 0.06, s * 0.22), (0.02, 0.28, s * 0.17)], 3), 0.013, steel, 8, RUSTY, 0.75)
        m.tube([(0.36, 0.44, s * 0.17), (0.55, 0.195, s * 0.075)], 0.011, steel, 6, RUSTY, 0.7)
    m.tube([(-0.35, 0.10, -0.23), (-0.35, 0.10, 0.23)], 0.010, steel, 6, RUSTY, 0.7)
    put((0.55, 0.195, 0), rot("x", math.pi / 2))
    m.lathe([(0.12, -0.036), (0.150, -0.045), (0.178, -0.040), (0.193, -0.022), (0.195, 0.0), (0.193, 0.022), (0.178, 0.040), (0.150, 0.045), (0.12, 0.036)], 0x1B1B1A, 24, RUBBER, 0.92, sharp=0.9)
    m.lathe([(0.0, -0.020), (0.03, -0.055), (0.035, -0.022), (0.105, -0.018), (0.122, -0.036), (0.122, 0.036), (0.105, 0.018), (0.035, 0.022), (0.03, 0.055), (0.0, 0.020)], 0xA2A5A2, 20, RUSTY, 0.8)
    m.at = o


def sett(m, r, size, colour, h=None, under=False, bedded=False):
    """A split mosaic stone: sides taper downward, edges worn, no two alike."""
    h = h or size
    jitter = lambda: np.array((r.uniform(-0.05, 0.05), 0, r.uniform(-0.05, 0.05))) * size
    a, b, turn = size * r.uniform(0.92, 1.06), size * r.uniform(0.92, 1.06), [jitter() for _ in range(4)]
    rows = []
    if kit.detail < 1:
        return m.box((-a / 2, -h / 2, -b / 2), (a / 2, h / 2, b / 2), colour, GRANITE, 0.9, skip="-y")
    for y, k in ((0.0, 0.96), (0.5, 0.88)) if bedded else ((-0.5, 0.80), (0.38, 1.0), (0.5, 0.88)):
        q = ring((0, y * h, 0), (0, 0, 1), (1, 0, 0), a * k, b * k, 8, 7)
        rows.append([p + turn[i // 2] for i, p in enumerate(q)])
    m.loft(rows, colour, GRANITE, 0.9, 0.5, caps=False)
    m.poly(rows[-1], colour, GRANITE, 0.9)
    if under:
        m.poly(rows[0][::-1], colour, GRANITE, 0.9)


def works(m, far=False):
    """A mosaic pavement being relaid: sand bed and heap, lifted setts, tools, and a fence round it."""
    r = random.Random(5)
    for x, z, a, w in ((-0.74, 1.12, 0.03, 1.45), (0.73, 1.10, -0.02, 1.45), (0.76, -1.12, math.pi - 0.02, 1.45), (-0.71, -1.10, math.pi + 0.03, 1.45), (1.60, -0.02, math.pi / 2 + 0.05, 1.8), (-1.60, 0.03, -math.pi / 2, 1.8)):
        barrier(m, x, z, a, w, lamp=(x, z) in ((0.73, 1.10), (-0.71, -1.10)), far=far, colour=r.choice((0xB02A1C, 0xA8382B, 0xB5442F, 0x9E2A20)))
    waves = [(r.uniform(3, 17), r.uniform(3, 17), r.uniform(0, 6), r.uniform(0.6, 1)) for _ in range(9)]
    noise = lambda x, z: sum(k * math.sin(a * x + b * z + e) for a, b, e, k in waves) / 9

    def pile(x, z, cx, cz, R, H, seed):
        dx, dz = x - cx, (z - cz) * 1.08
        a = math.atan2(dz, dx)
        q = 1 - math.hypot(dx, dz) / (R * (1 + 0.09 * math.sin(3 * a + seed) + 0.05 * math.sin(7 * a + 2 * seed)))
        return H * (math.log1p(math.exp(min(40, 13 * q))) / 13 - 0.03)

    def height(x, z):
        sand = pile(x, z, -0.72, -0.34, 0.62, 0.50, 1)
        sand -= 0.10 * math.exp(-(((x + 0.42) / 0.16) ** 2 + ((z + 0.12) / 0.14) ** 2))  # where the shovel has bitten
        stones = pile(x, z, 0.62, -0.42, 0.50, 0.30, 4)
        return max(0.030 + 0.011 * noise(x, z), sand + 0.03 + 0.012 * noise(2 * x, 2 * z), stones + 0.02)

    nx, nz = (10, 7) if far else (38, 26) if kit.detail == 1 else (18, 12)
    rows = []
    for i in range(nx + 1):
        row = []
        for j in range(nz + 1):
            u, v = i / nx * 2 - 1, j / nz * 2 - 1
            edge = max(abs(u), abs(v))
            k = 1 - 0.10 * (abs(u) ** 6) * (abs(v) ** 6) * 1.6
            x, z = u * 1.36 * k + 0.035 * noise(3 * v, 5 * u) * edge, v * 0.90 * k + 0.045 * noise(4 * u, 3 * v) * edge
            row.append((x, 0.001 if edge > 0.999 else height(x, z) * min(1, (1 - edge) * 9 + 0.25), z))
        rows.append(row)

    def tone(i, j):
        x, y, z = rows[i][j]
        damp = max(0, min(1, 0.55 + 0.45 * noise(0.8 * x, 1.0 * z) - 2.2 * max(0, y - 0.06)))
        dust = max(0, min(1, pile(x, z, 0.62, -0.42, 0.50, 0.30, 4) / 0.08))
        mix = lambda p, q, t: tuple(a + (b - a) * t for a, b in zip(srgb(p), srgb(q)))
        return mix(mix(0xB49C73, 0x7D6747, damp), mix(0x77756F, 0x55524C, damp), dust)

    m.grid(rows, [[tone(i, j) for j in range(nz + 1)] for i in range(nx + 1)], SAND, 1.0, sharp=1.4)
    if far:
        return
    greys = [0xB9B4A8, 0xA9A59B, 0xC4BFB2, 0x9A978F, 0x74777A, 0x5C6064]
    full = kit.detail == 1
    for k in range(105) if full else range(0, 105, 5):  # the heap of lifted setts, and those that rolled off
        a, d = r.uniform(0, math.tau), 0.50 * r.uniform(0, 1) ** 0.62 if k < 90 else r.uniform(0.50, 0.68)
        x, z = 0.62 + d * math.cos(a), -0.42 + 0.92 * d * math.sin(a)
        if abs(z) > 0.90 or x > 1.38:
            continue
        s = r.uniform(0.060, 0.080) * (1 if full else 1.7)
        lean = 0.9 if k < 90 else 0.15
        m.move((x, height(x, z) + s * (0.30 if k < 90 else 0.42), z), rot("y", r.uniform(0, 6)) @ rot("x", r.uniform(-lean, lean)) @ rot("z", r.uniform(-lean, lean)))
        sett(m, r, s, r.choice(greys[:4]) if r.random() < 0.8 else r.choice(greys[4:]), under=True)
    if not full:  # from the middle distance the relaid corner is one low slab
        m.box((-1.30, 0.02, 0.29), (-0.24, 0.052, 0.86), 0x9B978D, GRANITE, 0.9)
    for j in range(8) if full else ():  # what has been relaid, in rows that end raggedly against the string
        for i in range(17 - r.randint(0, 3) - j // 2):
            x, z = -1.27 + i * 0.0705 + (j % 2) * 0.03 + r.uniform(-0.003, 0.003), 0.82 - j * 0.0705 + r.uniform(-0.003, 0.003)
            m.move((x, 0.028 + r.uniform(-0.002, 0.002), z), rot("y", r.uniform(-0.06, 0.06)) @ rot("x", r.uniform(-0.03, 0.03)) @ rot("z", r.uniform(-0.03, 0.03)))
            dark = (i + j) % 9 == 4 or (i - j) % 9 == 4  # the net of dark stones usual in Prague
            sett(m, r, 0.066, r.choice(greys[4:] if dark else greys[:4]), 0.055, bedded=True)
    m.move()
    for x in (-1.30, 0.10):  # the mason's string between two steel pins
        m.tube([(x, 0.0, 0.235), (x + 0.01, 0.21, 0.23)], 0.006, 0x6D6A66, 8, RUSTY, 0.8)
    m.tube([(-1.29, 0.10, 0.232), (-0.6, 0.096, 0.232), (0.105, 0.10, 0.232)], 0.0016, 0xD9E23A, 4, PLASTIC, 0.7)
    # A shovel left standing in the sand: ash handle with a crook, dished blade with a rolled shoulder.
    foot, lean = np.array((-0.80, 0.42, -0.30)), rot("z", -0.20) @ rot("x", 0.14)
    m.move(foot, lean)
    m.tube(smooth([(0, 0.10, 0.012), (0, 0.35, 0.03), (0, 0.8, 0.0), (0, 1.12, -0.01)], 5), [0.0175] * 14 + [0.019, 0.021], 0xA9834F, 10, WOOD, 0.5)
    m.tube([(0, 0.02, 0.004), (0, 0.17, 0.018)], [0.022, 0.021], 0x54585A, 12, RUSTY, 0.7)
    blade = [[((v * 2 - 1) * (0.115 + 0.006 * math.sin(u * 3)) * (1 if u < 0.7 else 1 - 0.9 * (u - 0.7) ** 1.6), 0.06 - 0.29 * u - 0.03 * (1 - (v * 2 - 1) ** 2) * (u > 0.9), 0.020 * (v * 2 - 1) ** 2 - 0.012 * math.sin(u * 2.4)) for v in (j / 8 for j in range(9))] for u in (i / 9 for i in range(10))]
    m.grid([q[::-1] for q in blade], 0x74777A, RUSTY, lambda i, j: 0.6 + 0.03 * i, sharp=1.2, back=True)
    m.move((0.66, 0.030, 0.40), rot("y", 2.92))
    barrow(m)
    m.move((-0.12, 0.030, -0.42))  # a mason's bucket, crusted inside, its bail fallen to one side
    m.lathe([(0.0, 0.0), (0.108, 0.0), (0.113, 0.006), (0.146, 0.245), (0.152, 0.248), (0.154, 0.262), (0.158, 0.270), (0.154, 0.277), (0.147, 0.272), (0.141, 0.25), (0.120, 0.09), (0.0, 0.085)], [0x1D1F20] * 9 + [0x6E6B64] * 2, 28, PLASTIC, 0.75)
    m.tube(smooth([(0.152, 0.262, 0.0), (0.135, 0.245, 0.09), (0.0, 0.215, 0.172), (-0.135, 0.245, 0.09), (-0.152, 0.262, 0.0)], 5), 0.0032, 0x8C8F8E, 6, METAL, 0.45)
    m.move((-0.18, 0.066, 0.12), rot("y", 0.5))  # the paviour's hammer, laid down
    m.loft([ring((0, 0, z), (1, 0, 0), (0, 1, 0), a, b, 12, 5) for z, a, b in ((-0.075, 0.030, 0.030), (-0.070, 0.036, 0.036), (-0.02, 0.036, 0.036), (0.02, 0.040, 0.030), (0.085, 0.052, 0.006))], 0x5A5E60, RUSTY, 0.7, 0.6)
    m.tube([(0.015, 0, 0), (0.16, -0.008, 0), (0.33, -0.018, 0)], [0.012, 0.0145, 0.015], 0xA9834F, 10, WOOD, 0.8)
    m.move()


def cone(m, far=False):
    """A 50 cm road cone with two reflective sleeves, on a foot of pressed rubber."""
    red, white = 0xD6401A, 0xE9E7E0
    if far:
        m.box((-0.19, 0, -0.19), (0.19, 0.035, 0.19), 0x1E2021, PLASTIC, 0.8)
        m.lathe([(0.135, 0.035), (0.107, 0.17), (0.083, 0.28), (0.062, 0.38), (0.03, 0.52), (0.0, 0.52)], [red, white, red, white, red], 6, PLASTIC, 0.5)
        return
    m.loft([ring((0, y, 0), (0, 0, 1), (1, 0, 0), w, w, 24, 9) for y, w in ((0.0, 0.365), (0.006, 0.380), (0.024, 0.380), (0.034, 0.350))], 0x232425, RUBBER, 0.9, 0.5)
    for a in range(4):  # drain notches in the foot
        c, s = math.cos(a * math.pi / 2), math.sin(a * math.pi / 2)
        at = m.at
        m.at = (rot("y", a * math.pi / 2), np.zeros(3))
        m.box((-0.035, 0.0, 0.186), (0.035, 0.014, 0.1915), 0x0A0A0A, PLASTIC, 0.95)
        m.at = at
    k = lambda y: 0.138 - (y - 0.034) * 0.226
    sleeve = lambda y0, y1: [(k(y0) + 0.0005, y0), (k(y0) + 0.0022, y0 + 0.001), (k(y1) + 0.0022, y1 - 0.001), (k(y1) + 0.0005, y1)]
    prof = [(0.158, 0.034), (0.152, 0.044), (k(0.055), 0.058)] + sleeve(0.165, 0.265) + sleeve(0.345, 0.425) + [(k(0.50), 0.50), (0.0315, 0.512), (0.026, 0.514), (0.022, 0.505), (0.022, 0.40)]
    m.lathe(prof, [red, red, red, white, white, white, red, white, white, white, red, red, red, 0x3A130A, 0x1A0A06], 32, PLASTIC, 0.45, sharp=0.6)


def skip(m, far=False):
    """A builders' skip: dented sheet steel in the hirer's colour, full of plaster, brick and boards."""
    r, c = random.Random(3), 0xFFFFFF  # tinted by the shader, one of five firms
    A, B, inner = [(-1.05, 0.12), (1.05, 0.12), (1.7, 1.12), (-1.7, 1.12)], 0.86, 0x6B5748
    nx, ny = (1, 1) if far else (30, 9) if kit.detail == 1 else (10, 4)
    waves = [(r.uniform(2, 6), r.uniform(3, 7), r.uniform(0, 6)) for _ in range(5)]
    dent = lambda u, v: 0 if far else 0.007 * sum(math.sin(a * u + b * v + e) for a, b, e in waves) - 0.045 * math.exp(-((u - 0.55) ** 2 + (v - 0.62) ** 2) * 22) - 0.03 * math.exp(-((u + 0.8) ** 2 + (v - 0.35) ** 2) * 16)
    # How readily the paint has gone: the floor line that drags, the rim that is struck, the ends.
    near = lambda x, reach: math.exp(-((x / reach) ** 2))
    dirty = lambda i, j: -(0.55 + 0.42 * max(near(i / ny, 0.13), 0.75 * near(1 - i / ny, 0.10), 0.7 * near(j / nx, 0.05), 0.7 * near(1 - j / nx, 0.05)))
    for s in (-1, 1):
        rows = []
        for i in range(ny + 1):
            v = i / ny
            half = 1.05 + 0.65 * v
            rows.append([(s * u * half, 0.12 + v, s * (B + dent(u, v) * (0 < i < ny) * min(1, 6 * (1 - abs(u))))) for u in (j / nx * 2 - 1 for j in range(nx + 1))])
        m.grid(rows, c, RUSTY, dirty, sharp=1.0)
        q = [(x * 0.992, y, s * (B - (0.012 if y > 1 else 0.075))) for x, y in A]  # up under the rim
        m.poly(q[::-1] if s > 0 else q, inner, RUSTY, 0.95)
        n = 1 if far else 9 if kit.detail == 1 else 3
        rows = [[(s * (1.05 + 0.65 * i / ny + 0.6 * dent(s * 0.7 + z, i / ny) * (0 < i < ny) * min(1, 3 * (1 - abs(z)))), 0.12 + i / ny, -s * z * B) for z in (j / n * 2 - 1 for j in range(n + 1))] for i in range(ny + 1)]
        m.grid(rows, c, RUSTY, lambda i, j: dirty(i, j * nx / n), sharp=1.0)
        q = [(s * 0.98, 0.12, B), (s * 0.98, 0.12, -B), (s * 1.688, 1.12, -B), (s * 1.688, 1.12, B)]
        m.poly(q[::-1] if s > 0 else q, inner, RUSTY, 0.95)
    n = 6 if far else 24 if kit.detail == 1 else 12
    bumps = [(r.random(), r.random(), r.uniform(-0.05, 0.07), r.uniform(60, 260)) for _ in range(26)]
    heap = lambda u, v: 0.70 + 0.32 * math.exp(-((u - 0.45) ** 2 + (v - 0.5) ** 2) * 6) + sum(k * math.exp(-((u - a) ** 2 * 4 + (v - b) ** 2) * w) for a, b, k, w in bumps)
    h = [[heap(i / n, j / n) + (0 if far else r.uniform(-0.006, 0.006)) for j in range(n + 1)] for i in range(n + 1)]
    P = lambda i, j: ((i / n * 2 - 1) * 1.42, h[i][j], (j / n * 2 - 1) * (B - 0.075))
    m.grid([[P(i, j) for j in range(n + 1)] for i in range(n + 1)], 0x9A9184, STONE, 1.0, sharp=1.4)
    if far:
        return
    top = 1.12
    loop = [(-1.72, top, B + 0.02), (1.72, top, B + 0.02), (1.72, top, -B - 0.02), (-1.72, top, -B - 0.02)]
    for a, b in zip(loop, loop[1:] + loop[:1]):  # rolled rim, a box section worn to bare steel
        d = np.subtract(b, a) / np.linalg.norm(np.subtract(b, a))
        side = np.cross(d, (0, 1, 0))
        m.loft([ring(np.asarray(a) - d * 0.03, side, (0, 1, 0), 0.075, 0.065, 12, 4), ring(np.asarray(b) + d * 0.03, side, (0, 1, 0), 0.075, 0.065, 12, 4)], c, RUSTY, -0.82, 0.9)
    for x in (-0.95, -0.35, 0.35, 0.95):  # folded ribs, wide at the foot
        for s in (-1, 1):
            rows = [ring((x * (0.92 + 0.16 * v), 0.13 + 0.94 * v, s * (B + 0.02)), (s, 0, 0), (0, 0, s), 0.075, 0.075, 8, 6) for v in (0, 0.5, 1)]
            m.loft([q[::-1] for q in rows], c, RUSTY, -0.66, 0.7)
    for s in (-1, 1):
        for x in (-1.16, 1.16):  # lifting trunnions on a doubler plate
            m.box((x - 0.11, 0.66, s * B - 0.012), (x + 0.11, 0.90, s * B + 0.016), c, RUSTY, -0.8, bevel=0.004)
            base = m.at
            m.at = (rot("x", s * math.pi / 2), np.array((x, 0.78, s * (B + 0.012))))
            m.lathe([(0.052, 0), (0.052, 0.015), (0.036, 0.02), (0.036, 0.10), (0.058, 0.104), (0.058, 0.118), (0, 0.12)], [0x55504A, 0x55504A, 0x8A8680, 0x8A8680, 0x6A645C, 0x6A645C], 14, METAL, 0.45)
            m.at = base
        o = m.at
        m.move((0, 0, 0), rot("y", 0 if s > 0 else math.pi))
        m.text("ODVOZ SUTI", 0.15, (0, 0.70, B + 0.020), 0xE9E6DC, mat=RUSTY, param=0.58)
        m.text("KONTEJNERY VRBA", 0.075, (0, 0.585, B + 0.020), 0xE9E6DC, mat=RUSTY, param=0.58)
        for x in (-1.0, 1.0):  # reflective corner marks
            m.at = (rot("y", 0 if s > 0 else math.pi), np.zeros(3))
            for k in range(4):
                e = x * 1.40 - 0.10 + 0.05 * k
                m.poly([(e, 0.96, B + 0.017), (e + 0.05, 0.96, B + 0.017), (e + 0.085, 1.05, B + 0.017), (e + 0.035, 1.05, B + 0.017)], 0xB01A16 if k % 2 else 0xD9D9D4, PLASTIC, 0.4)
        m.at = o
    high = lambda x, z: h[max(0, min(n, round((x / 1.42 + 1) / 2 * n)))][max(0, min(n, round((z / (B - 0.075) + 1) / 2 * n)))]

    def lump(k, colour):
        """A broken piece of plaster or concrete: worn round, with one flat old face."""
        cut = r.uniform(0.15, 0.4)
        rows = []
        for y in (-0.5, -0.42, -0.15, 0.15, cut, cut + 0.02):
            f = (1 - (abs(y) / 0.56) ** 2.5) ** 0.5
            q = ring((0, y * k, 0), (0, 0, 1), (1, 0, 0), k * f * 1.3, k * f * 1.7, 8, 2.6)
            for e in q:
                e += np.array([r.uniform(-0.07, 0.07) * k for _ in range(3)])
            rows.append(q)
        m.loft(rows, colour, STONE, 0.95, 0.75)

    def brick(colour):
        """Half or all of a brick; the broken end is ragged, and old mortar sticks to one bed."""
        long = r.choice([0.27, 0.27, 0.16, 0.12])
        rows = [ring((0, 0, x * long / 2), (1, 0, 0), (0, 1, 0), 0.128 * f, 0.063 * f, 8, 14) for x, f in ((-1, 0.94), (-0.97, 1), (0.3, 1), (0.9, 0.99), (1, 0.72))]
        if long < 0.2:
            for q in rows[3:]:
                for e in q:
                    e += np.array((r.uniform(-0.012, 0.012), r.uniform(-0.008, 0.008), r.uniform(-0.03, 0.02)))
        m.loft(rows, colour, CERAMIC, 0.9, 0.6)
        if r.random() < 0.6:
            q = [ring((r.uniform(-0.01, 0.01), 0.031 + y, -0.1 * long), (0, 0, 1), (1, 0, 0), long * 0.6 * f, 0.10 * f, 9, 2.4) for y, f in ((0, 1.05), (0.006, 0.9), (0.010, 0.5))]
            m.loft(q, 0xA8A196, STONE, 0.95, 0.9)

    def lay(x, z, sink, tilt=0.6):
        m.move((x, high(x, z) + sink, z), rot("y", r.uniform(0, 6)) @ rot("x", r.uniform(-tilt, tilt)) @ rot("z", r.uniform(-tilt, tilt)))

    for _ in range(60 if kit.detail == 1 else 26):
        x, z = r.uniform(-1.27, 1.27), r.uniform(-0.68, 0.68)
        lay(x, z, 0.008)
        if r.random() < 0.55:
            brick(r.choice([0x8A4B36, 0x99583F, 0x76432F, 0xA4715A]))
        else:
            lump(r.uniform(0.08, 0.17), r.choice([0xB3AA9C, 0xA39C90, 0xBDB6A9, 0x8C877F]))
    for _ in range(170 if kit.detail == 1 else 0):  # crumbs and chips between them, half buried
        x, z = r.uniform(-1.3, 1.3), r.uniform(-0.72, 0.72)
        lay(x, z, 0.0, 1.5)
        k = r.uniform(0.012, 0.034)
        base = ring((0, -0.3 * k, 0), (0, 0, 1), (1, 0, 0), k * r.uniform(1, 2), k * r.uniform(1, 2), 5, 2)
        tip, tone = np.array((r.uniform(-0.3, 0.3) * k, 0.6 * k, r.uniform(-0.3, 0.3) * k)), r.choice([0xB0A89B, 0x9A9184, 0x8F5240, 0xC2BBAF])
        for a, b in zip(base, base[1:] + base[:1]):
            m.poly([a, b, tip], tone, STONE, 0.95)
    for k in range(6):
        m.move((-0.45 + 0.17 * k, 1.03 + 0.03 * k, -0.30 + 0.12 * k), rot("y", r.uniform(-0.5, 0.35)) @ rot("z", 0.10 + 0.05 * k) @ rot("x", r.uniform(-0.7, 0.7)))
        m.box((-1.0 + 0.1 * (k % 3), -0.013, -0.06), (0.8, 0.013, 0.06), r.choice([0x9A7A52, 0x7F6546, 0xB9B4A6]), WOOD, 0.8, bevel=0.002)
    m.move((0.75, 1.03, 0.30), rot("y", 0.7) @ rot("z", 0.35))  # a gutter end, a cement sack
    m.tube([(-0.55, 0, 0), (0.45, 0.02, 0)], 0.055, 0x77756E, 12, METAL, 0.6, caps=False)
    m.move((-0.78, 0.98, 0.22), rot("y", 0.5) @ rot("z", -0.2))
    m.cushion((0.55, 0.13, 0.36), 0xA79C86, 4, puff=0.35, n=40, piping=False, square=4, creases=11)
    m.move()


TUBE, PLANK = 0xA7ADAD, 0xA08560


def post(m, x, z, y0, y1, far, colour=TUBE):
    if far:
        m.box((x - 0.024, y0, z - 0.024), (x + 0.024, y1, z + 0.024), colour, METAL, 0.45, skip="-y+y")
    else:  # 48 mm galvanised tube; the lift above sits over a spigot, in a collar
        r, o = m.at
        m.at = (r, r @ np.array((x, y0, z)) + o)
        m.lathe([(0.0242, 0.0), (0.0242, 0.004), (0.0280, 0.006), (0.0280, 0.052), (0.0242, 0.056), (0.0242, y1 - y0)], colour, 12, METAL, 0.46, sharp=0.6)
        m.at = (r, o)


def wedge(m, x, y, z):
    """The housing a rail drops into, and the wedge hammered through it."""
    m.box((x - 0.020, y - 0.034, z + 0.018), (x + 0.020, y + 0.034, z + 0.052), 0x8F9595, METAL, 0.5, bevel=0.005)
    m.box((x - 0.004, y - 0.060, z + 0.030), (x + 0.004, y + 0.062, z + 0.044), 0x6F6A62, RUSTY, 0.85)


def frame(m, x, a, b, y=1.93):
    """What joins two posts: the U-shaped transom the decks hang on, and its corner plates."""
    m.box((x - 0.022, y - 0.026, a), (x + 0.022, y + 0.022, b), 0x9DA3A3, METAL, 0.5, bevel=0.004)
    for z, s in ((a, 1), (b, -1)):
        for t in (-0.003, 0.003):
            q = [(x + t, y - 0.026, z + s * 0.022), (x + t, y - 0.026, z + s * 0.17), (x + t, y - 0.075, z + s * 0.17), (x + t, y - 0.24, z + s * 0.060), (x + t, y - 0.24, z + s * 0.022)]
            m.poly(q if (t > 0) != (s > 0) else q[::-1], 0x9DA3A3, METAL, 0.5)


def deck(m, z0, z1, y=1.985):
    """A framed deck: phenolic ply between aluminium rails, hooked over the transoms."""
    alu = 0xB4B8B8
    m.box((-1.20, y - 0.012, z0 + 0.024), (1.20, y, z1 - 0.024), 0x6B533B, WOOD, 0.8)
    for z in (z0, z1 - 0.026):
        m.box((-1.215, y - 0.062, z), (1.215, y + 0.003, z + 0.026), alu, METAL, 0.42, bevel=0.003)
    for x in (-1.205, -0.42, 0.38, 1.175):
        m.box((x, y - 0.052, z0 + 0.024), (x + 0.03, y - 0.012, z1 - 0.024), alu, METAL, 0.42, skip="+y")
    for s in (-1, 1):
        for z in (z0 + 0.045, z1 - 0.085):
            q = [(s * 1.205, y - 0.030), (s * 1.270, y - 0.006), (s * 1.276, y - 0.040), (s * 1.268, y - 0.040), (s * 1.255, y - 0.014), (s * 1.205, y - 0.045)]
            for k, face in ((z, -1), (z + 0.04, 1)):
                p = [(u, v, k) for u, v in q]
                m.poly(p if (s > 0) != (face > 0) else p[::-1], alu, METAL, 0.45)
            for (u, v), (w, t) in zip(q[:3], q[1:3]):
                p = [(u, v, z), (u, v, z + 0.04), (w, t, z + 0.04), (w, t, z)]
                m.poly(p if s > 0 else p[::-1], alu, METAL, 0.45)


def scaffold(m, braced, far=False):
    """One bay and one lift of a frame scaffold: 2.5 m wide, 2 m high, the wall at z = 0."""
    a, b = 0.36, 1.1
    for x in (-1.25, 1.25):
        for z in (a, b):
            post(m, x, z, 0, 2.0, far)
    if far:
        for y in (0.5, 1.0):
            m.box((-1.25, y - 0.02, b - 0.02), (1.25, y + 0.02, b + 0.02), TUBE, METAL, 0.45, skip="-x+x")
        m.box((-1.25, 0.0, b - 0.045), (1.25, 0.15, b - 0.015), PLANK, WOOD, 0.8)
        m.box((-1.25, 1.93, a), (1.25, 2.0, b), 0x6B533B, WOOD, 0.8)
        return
    for x in (-1.25, 1.25):
        frame(m, x, a, b)
        for y in (0.5, 1.0):
            wedge(m, x, y, b)
    for y in (0.5, 1.0):  # rails, their ends pressed flat to enter the housings
        m.loft([ring((x, y, b + 0.036), (0, 1, 0), (0, 0, 1), h, w, 10, k) for x, h, w, k in ((-1.247, 0.052, 0.010, 4), (-1.18, 0.050, 0.012, 4), (-1.13, 0.038, 0.038, 2), (1.13, 0.038, 0.038, 2), (1.18, 0.050, 0.012, 4), (1.247, 0.052, 0.010, 4))], TUBE, METAL, 0.46, 0.8)
    m.box((-1.205, 0.006, b - 0.050), (1.205, 0.150, b - 0.022), PLANK, WOOD, 0.8, bevel=0.004)
    for s in (-1, 1):  # toe board: steel shoes over ends painted red
        m.box((s * 1.10, 0.004, b - 0.0515), (s * 1.17, 0.152, b - 0.0205), 0xA8301F, WOOD, 0.8)
        m.box((s * 1.17, 0.002, b - 0.054), (s * 1.232, 0.154, b - 0.018), 0x9DA3A3, METAL, 0.5, bevel=0.002)
    deck(m, a + 0.030, a + 0.360)
    deck(m, a + 0.372, a + 0.702)
    if not braced:
        return
    m.tube([(-1.235, 0.12, b + 0.075), (1.235, 1.86, b + 0.075)], 0.0212, TUBE, 12, METAL, 0.46)
    for x, y in ((-1.235, 0.12), (1.235, 1.86)):  # swivel couplers, rusty at the bolts
        m.box((x - 0.034, y - 0.036, b + 0.020), (x + 0.034, y + 0.036, b + 0.094), 0x858A89, RUSTY, 0.72, bevel=0.012)
        m.tube([(x + 0.02, y + 0.028, b + 0.088), (x + 0.02, y + 0.028, b + 0.125)], 0.007, 0x6F6A62, 6, RUSTY, 0.9)
    foot, head = np.array((0.02, 0.0, 0)), np.array((0.62, 2.02, 0))
    for z in (0.62, 0.92):  # an aluminium ladder up to the next deck
        m.loft([ring(p + (0, 0, z), (0, 0, 1), (1, 0, 0), 0.024, 0.060, 10, 5) for p in (foot, head)], 0xC4C9C8, METAL, 0.38, 0.6)
    for k in range(7):
        p = foot + (head - foot) * (0.10 + 0.133 * k)
        m.tube([p + (0, 0, 0.625), p + (0, 0, 0.915)], 0.0145, 0xC4C9C8, 10, METAL, 0.38, caps=False)
    m.tube([(-1.25, 1.72, 0.0), (-1.25, 1.72, a + 0.05)], 0.021, TUBE, 10, METAL, 0.46)  # tied to the wall
    m.box((-1.285, 1.685, a - 0.03), (-1.215, 1.755, a + 0.03), 0x858A89, RUSTY, 0.72, bevel=0.010)


def scaffold_base(m, far=False):
    """The lowest lift: a boarded canopy that people walk under, 2.5 m to the first deck."""
    a, b, c = 0.36, 1.1, 1.72
    r = random.Random(12)
    for x in (-1.25, 1.25):
        for z, top in ((a, 2.5), (b, 2.5), (c, 2.90)):
            post(m, x, z, 0 if far else 0.26, top, far)
            if far:
                continue
            # A sawn sole board, the jack's plate on it, its thread and its two-armed nut.
            t = r.uniform(-0.12, 0.12)
            m.at = (rot("y", t), np.array((x, 0, z)))
            m.box((-0.17, 0, -0.115), (0.17, 0.045, 0.115), r.choice((0x8F7552, 0x7C684C, 0x9A8462)), WOOD, 0.8, bevel=0.004)
            m.box((-0.075, 0.045, -0.075), (0.075, 0.052, 0.075), 0x8E9494, RUSTY, 0.72, bevel=0.002)
            thread = [(0.0165 if i % 2 else 0.0190, 0.052 + 0.0085 * i) for i in range(20)]
            m.lathe(thread + [(0.0165, 0.262)], 0x8A857C, 10, RUSTY, 0.8, sharp=0.2)
            m.lathe([(0.018, 0.212), (0.031, 0.214), (0.031, 0.254), (0.027, 0.262)], 0x9DA3A3, 12, RUSTY, 0.72)
            m.tube([(-0.105, 0.232, 0), (0.105, 0.232, 0)], 0.0095, 0x9DA3A3, 8, RUSTY, 0.75)
            m.move()
        red, white = 0xB5241C, 0xE6E3DB
        if far:
            for y0, y1, colour in ((0.3, 0.65, red), (0.65, 1.0, white), (1.0, 1.35, red), (1.35, 1.7, white)):
                m.box((x - 0.038, y0, c - 0.038), (x + 0.038, y1, c + 0.038), colour, PLASTIC, 0.6)
        else:  # split foam sleeves pushed over the outer posts
            m.at = (np.eye(3), np.array((x, 0, c)))
            for k in range(5):
                y = 0.31 + 0.30 * k
                m.lathe([(0.026, y), (0.040, y + 0.003), (0.046, y + 0.012), (0.046, y + 0.286), (0.040, y + 0.295), (0.026, y + 0.298)], white if k % 2 else red, 16, PLASTIC, 0.7, sharp=1.0)
            m.move()
            frame(m, x, a, b, 2.43)
            m.tube([(x, 2.36, b - 0.02), (x, 2.62, c + 0.12)], 0.0212, TUBE, 10, METAL, 0.46)
            for z, y in ((b, 2.375), (c, 2.565)):
                m.box((x - 0.034, y - 0.036, z - 0.036), (x + 0.034, y + 0.036, z + 0.036), 0x858A89, RUSTY, 0.72, bevel=0.012)
    # The canopy tips up over the pavement: boards on two bearers, and a fascia.
    lo, hi = np.array((0, 2.52, a)), np.array((0, 2.80, c + 0.16))
    if far:
        m.poly([(-1.25, lo[1] + 0.03, lo[2]), (-1.25, hi[1] + 0.03, hi[2]), (1.25, hi[1] + 0.03, hi[2]), (1.25, lo[1] + 0.03, lo[2])], PLANK, WOOD, 0.8)
        m.poly([(-1.25, lo[1], lo[2]), (1.25, lo[1], lo[2]), (1.25, hi[1], hi[2]), (-1.25, hi[1], hi[2])], PLANK, WOOD, 0.8)
        m.box((-1.25, 2.72, c + 0.15), (1.25, 3.02, c + 0.18), 0x8A7150, WOOD, 0.8)
        m.box((-1.25, 2.45, b - 0.02), (1.25, 2.5, b + 0.02), TUBE, METAL, 0.45)
        return
    angle = math.atan2(hi[1] - lo[1], hi[2] - lo[2])
    n, long = 7, math.hypot(hi[1] - lo[1], hi[2] - lo[2])
    greys = [0xA08560, 0x8B7657, 0xAC9370, 0x857660, 0x9A805C]
    for k in range(n):
        m.at = (rot("x", -angle) @ rot("y", r.uniform(-0.004, 0.004)), lo + (hi - lo) * ((k + 0.5) / n))
        e = long / n / 2 - r.uniform(0.002, 0.006)
        m.box((-1.25 + r.uniform(0, 0.012), 0.0, -e), (1.25 - r.uniform(0, 0.012), 0.030, e), r.choice(greys), WOOD, 0.8, bevel=0.003)
    m.move()
    for z in (0.66, 1.30, 1.70):
        y = lo[1] + (hi[1] - lo[1]) * (z - a) / (hi[2] - a)
        m.box((-1.25, y - 0.082, z - 0.04), (1.25, y - 0.002, z + 0.04), 0x8F7552, WOOD, 0.8, bevel=0.003)
    for k in range(2):
        m.box((-1.25 + r.uniform(0, 0.01), 2.70 + 0.165 * k, c + 0.170), (1.25 - r.uniform(0, 0.01), 2.86 + 0.165 * k, c + 0.195), greys[k * 2], WOOD, 0.8, bevel=0.003)
    m.tube([(-1.25, 2.45, b), (1.25, 2.45, b)], 0.0212, TUBE, 10, METAL, 0.46, caps=False)
    # A caged bulkhead lamp under the boards, and the flex that feeds it.
    m.at = (np.eye(3), np.array((0.0, 2.545, 0.98)))
    m.loft([ring((0, y, 0), (0, 0, 1), (1, 0, 0), 0.115 * k, 0.215 * k, 18, 3) for y, k in ((-0.028, 0.94), (-0.022, 1.0), (0.040, 1.0), (0.046, 0.95))], 0x2A2D2E, PLASTIC, 0.6, 0.6)
    m.loft([ring((0, y, 0), (0, 0, 1), (1, 0, 0), 0.090 * k, 0.185 * k, 18, 2.6) for y, k in ((-0.060, 0.55), (-0.052, 0.82), (-0.028, 1.0))], 0xFFE2B0, LAMP, 1.0, 1.2)
    for x in (-0.055, 0.0, 0.055):
        m.tube(smooth([(x, -0.026, -0.052), (x, -0.066, -0.034), (x, -0.074, 0.0), (x, -0.066, 0.034), (x, -0.026, 0.052)], 2), 0.0028, 0x2A2D2E, 5, METAL, 0.5)
    m.move()
    m.tube(smooth([(0.10, 2.56, 0.98), (0.4, 2.545, 1.02), (0.8, 2.50, 1.07), (1.24, 2.485, 1.09)], 4), 0.0045, 0x141414, 6, PLASTIC, 0.7)


def scaffold_net(m, far=False):
    """Debris netting laced to one bay and lift: drawn in at the ties, slack between them."""
    n, k = (2, 2) if far else (16, 12)

    def z(x, y):
        belly = math.sin(math.pi * (x / 2.5 + 0.5)) * math.sin(math.pi * y / 2)
        # Creases run in from the ties every 50 cm up both posts, and along the lifts.
        away = (1.25 - abs(x)) / 1.25
        pull = math.cos(4 * math.pi * y) * math.exp(-5 * away) + 0.7 * math.cos(4 * math.pi * x) * math.exp(-5 * min(y, 2 - y))
        return 1.185 + 0.060 * belly - 0.014 * pull + 0.012 * math.sin(7 * x + 5 * y) * belly

    P = lambda i, j: ((i / n - 0.5) * 2.5, j / k * 2.0)
    N = lambda x, y: (-(z(x + 0.01, y) - z(x - 0.01, y)) / 0.02, -(z(x, y + 0.01) - z(x, y - 0.01)) / 0.02, 1)
    for i in range(n):
        for j in range(k):
            q = [P(i, j), P(i + 1, j), P(i + 1, j + 1), P(i, j + 1)]
            m.poly([(x, y, z(x, y)) for x, y in q], 0xFFFFFF, NET, 0.9, normals=[N(x, y) for x, y in q])
            m.poly([(x, y, z(x, y) - 0.004) for x, y in q][::-1], 0x9A9A9A, NET, 0.9, normals=[tuple(-v for v in N(x, y)) for x, y in q][::-1])
    if far:
        return
    for s in (-1, 1):  # cable ties round the post, tails out
        for y in (0.25, 0.75, 1.25, 1.75):
            m.tube([(s * 1.215, y, z(s * 1.215, y) + 0.004), (s * 1.232, y + 0.006, z(s * 1.232, y) + 0.012), (s * 1.249, y, z(s * 1.249, y) + 0.004)], 0.0024, 0xE4E4DE, 4, PLASTIC, 0.6)


def banner(m, far=False):
    """A landscape print of unit size, for sheets hung on scaffolds and gables."""
    m.sheet(10, (-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0))


def wall_painting(m, far=False):
    """An old painted advert of unit size, laid on a gable."""
    m.sheet(70, (-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0))


def toilet(m, far=False):
    """A builders' portable toilet: corrugated blue panels between corner posts, a pale domed roof."""
    blue, deep, pale, w, H = 0x1F5E9C, 0x184B80, 0xDDE3E2, 0.55, 2.12
    if far:
        m.box((-w - 0.03, 0.04, -w - 0.03), (w + 0.03, 0.16, w + 0.03), 0x2B3034, PLASTIC, 0.8)
        m.box((-w, 0.16, -w), (w, H, w), blue, PLASTIC, 0.55)
        for k in range(4):
            m.move(turn=rot("y", math.pi / 2 * k))
            m.poly([(-w, H, w), (w, H, w), (0.36, H + 0.17, 0.36), (-0.36, H + 0.17, 0.36)], pale, PLASTIC, 0.5)
        m.move()
        m.poly([(-0.36, H + 0.17, 0.36), (0.36, H + 0.17, 0.36), (0.36, H + 0.17, -0.36), (-0.36, H + 0.17, -0.36)], pale, PLASTIC, 0.5)
        m.box((-0.36, 0.2, w), (0.36, 2.0, w + 0.012), pale, PLASTIC, 0.5)
        return
    loop = lambda y, k, sq=9, n=32: ring((0, y, 0), (0, 0, 1), (1, 0, 0), 2 * k, 2 * k, n, sq)
    for s in (-1, 1):  # skids under a moulded floor pan
        m.box((s * 0.42 - 0.05, 0.0, -0.60), (s * 0.42 + 0.05, 0.075, 0.60), 0x8F7552, WOOD, 0.2, bevel=0.006)
    m.loft([loop(y, k) for y, k in ((0.075, 0.555), (0.085, 0.580), (0.165, 0.585), (0.180, 0.565))], 0x2B3034, PLASTIC, 0.8, 0.6)
    for x in (-1, 1):
        for z in (-1, 1):  # corner posts
            m.loft([ring((x * (w - 0.035), y, z * (w - 0.035)), (0, 0, 1), (1, 0, 0), 0.085, 0.085, 12, 4) for y in (0.17, H)], deep, PLASTIC, 0.5, 0.9, caps=False)
    wave = lambda u, n: math.tanh(2.4 * math.sin(math.tau * n * u))

    def panel(x0, x1, y0, y1, z, folds, depth, colour, steps):
        """A blow-moulded sheet: folds that die out into a flat margin."""
        rows = []
        for y in (y0, y0 + 0.05, y0 + 0.085, y1 - 0.085, y1 - 0.05, y1):
            f = 0 if y in (y0, y0 + 0.05, y1 - 0.05, y1) else 1
            rows.append([(x0 + (x1 - x0) * i / steps, y, z + f * depth * wave(i / steps, folds) * (0 < i < steps)) for i in range(steps + 1)])
        m.grid(rows, colour, PLASTIC, 0.52, sharp=0.6)

    for k in range(1, 4):  # three closed walls, each with a grille under the eaves
        m.at = (rot("y", math.pi / 2 * k), np.zeros(3))
        panel(-0.48, 0.48, 0.17, 1.76, w - 0.030, 7, 0.011, blue, 56 if kit.detail == 1 else 14)
        m.box((-0.48, 1.76, w - 0.075), (0.48, H, w - 0.065), 0x0B1826, PLASTIC, 0.8)
        for i in range(8):
            y = 1.785 + 0.036 * i
            m.poly([(-0.48, y, w - 0.022), (0.48, y, w - 0.022), (0.48, y + 0.030, w - 0.055), (-0.48, y + 0.030, w - 0.055)], blue, PLASTIC, 0.52)
            m.poly([(-0.48, y - 0.004, w - 0.055), (0.48, y - 0.004, w - 0.055), (0.48, y, w - 0.022), (-0.48, y, w - 0.022)], blue, PLASTIC, 0.52)
        m.box((-0.03, 1.76, w - 0.05), (0.03, H, w - 0.016), blue, PLASTIC, 0.52, bevel=0.004)
    m.move()
    # Door frame, and the leaf hung a little open of its frame all round.
    for x0, x1, y0, y1 in ((-0.49, -0.395, 0.17, H), (0.395, 0.49, 0.17, H), (-0.40, 0.40, 2.035, H), (-0.40, 0.40, 0.17, 0.205)):
        m.box((x0, y0, w - 0.075), (x1, y1, w - 0.012), deep, PLASTIC, 0.5, bevel=0.008)
    m.box((-0.40, 0.20, w - 0.085), (0.40, 2.04, w - 0.07), 0x070B10, PLASTIC, 0.9)
    m.loft([ring((0, 1.12, z), (1, 0, 0), (0, 1, 0), 0.775 * a, 1.815 * b, 24, 24) for z, a, b in ((w - 0.055, 1, 1), (w - 0.016, 1, 1), (w - 0.008, 0.985, 0.993))], pale, PLASTIC, 0.5, 0.5)
    ys = [0.217, 0.25, 0.29, 0.325, 0.60, 0.905, 0.94, 0.98, 1.015, 1.40, 1.755, 1.79, 1.90, 2.018]
    fold = lambda x, y: 0.0070 * (1 + wave((x + 0.305) / 0.52, 4)) if -0.306 < x < 0.216 and (0.32 < y < 0.91 or 1.01 < y < 1.76) else 0.0
    xs = [-0.383] + [-0.305 + 0.52 * i / 36 for i in range(37)] + [0.27, 0.33, 0.383]
    m.grid([[(x, y, w - 0.0075 + fold(x, y)) for x in xs] for y in ys], pale, PLASTIC, 0.5, sharp=0.6)
    for y in (0.36, 1.12, 1.88):  # hinges
        m.tube([(-0.402, y - 0.05, w + 0.002), (-0.402, y + 0.05, w + 0.002)], 0.013, 0x24282B, 10, PLASTIC, 0.6)
        m.box((-0.400, y - 0.04, w - 0.012), (-0.345, y + 0.04, w - 0.002), 0x24282B, PLASTIC, 0.6, bevel=0.003)
    m.loft([ring((0.295, 1.08, z), (1, 0, 0), (0, 1, 0), 0.105 * k, 0.215 * k, 20, 5) for z, k in ((w - 0.009, 1), (w + 0.014, 1), (w + 0.021, 0.93))], 0x24282B, PLASTIC, 0.5, 0.6)
    m.box((0.262, 1.125, w + 0.021), (0.328, 1.152, w + 0.0225), 0x2F9B4C, PLASTIC, 0.4)
    m.loft([ring((0.295, 1.045, z), (1, 0, 0), (0, 1, 0), 0.034 * k, 0.105 * k, 14, 3) for z, k in ((w + 0.020, 0.9), (w + 0.046, 1), (w + 0.054, 0.8))], 0x15181A, PLASTIC, 0.45, 0.8)
    m.text("OBSAZENO  VOLNO", 0.013, (0.295, 1.160, w + 0.0216), 0xD9DDDC, mat=PLASTIC, param=0.5)
    m.text("WC", 0.17, (-0.045, 1.845, w - 0.0072), blue, mat=PLASTIC, param=0.5)
    # Roof: an eaves band, then a translucent dome with a moulded step, and the vent stack.
    m.loft([loop(y, k) for y, k in ((H - 0.035, 0.560), (H - 0.030, 0.585), (H + 0.030, 0.588), (H + 0.045, 0.575), (H + 0.050, 0.535), (H + 0.095, 0.515), (H + 0.135, 0.455), (H + 0.165, 0.32), (H + 0.176, 0.16), (H + 0.178, 0.004))], pale, PLASTIC, 0.42, 0.55)
    o = m.at
    m.at = (np.eye(3), np.array((0.40, H + 0.05, -0.40)))
    m.lathe([(0.062, 0.0), (0.060, 0.02), (0.045, 0.028), (0.045, 0.30), (0.050, 0.302), (0.050, 0.312), (0.030, 0.316), (0.030, 0.335), (0.068, 0.337), (0.064, 0.352), (0.0, 0.366)], 0x2B3034, 18, PLASTIC, 0.65)
    m.at = o


def dumped(m, far=False):
    """Someone's old sofa, a shelf and boxes left beside the containers."""
    r, cloth, worn = random.Random(8), 0x6E4A40, 0x7C574B
    turn = rot("y", 0.12)
    put = lambda x, y, z, t=np.eye(3): m.move(np.array((-0.35, 0, 0)) + turn @ np.array((x, y, z)), turn @ t)
    if far:
        put(0, 0, 0)
        m.box((-0.85, 0.08, -0.4), (0.85, 0.44, 0.42), cloth, PAPER, 0.9)
        m.box((-0.85, 0.3, -0.46), (0.85, 0.86, -0.22), cloth, PAPER, 0.9)
        for s in (-1, 1):
            m.box((s * 0.80 - 0.12, 0.08, -0.44), (s * 0.80 + 0.12, 0.6, 0.44), cloth, PAPER, 0.9)
    else:
        put(0, 0.23, 0)
        m.box((-0.74, -0.13, -0.40), (0.74, 0.09, 0.385), cloth, CLOTH, 0.5, bevel=0.012)
        for x in (-0.25, 0.25):  # seams down the front rail
            m.tube([(x, -0.125, 0.386), (x, 0.085, 0.386)], 0.003, 0x4A322B, 4, CLOTH, 0.5, caps=False)
        for x in (-0.37, 0.37):
            put(x, 0.60, -0.27, rot("x", math.pi / 2 - 0.16))
            m.cushion((0.735, 0.21, 0.62), cloth, 3 + int(x > 0), puff=0.32, sag=0.10, creases=9)
        for s in (-1, 1):  # arms, upholstered over a board
            put(s * 0.845, 0.345, -0.005, rot("z", math.pi / 2))
            m.cushion((0.53, 0.20, 0.84), cloth, 6 + s, puff=0.10, square=12, creases=3)
        put(-0.37, 0.405, 0.055)
        m.cushion((0.725, 0.165, 0.66), worn, 11, puff=0.22, sag=0.38, creases=10)
        put(0.42, 0.46, 0.27, rot("y", 0.45) @ rot("x", 0.62))  # one cushion pulled out
        m.cushion((0.725, 0.165, 0.66), worn, 12, puff=0.26, sag=0.12, creases=8)
        put(0, 0, 0)
        for x in (-0.76, 0.76):
            for z in (-0.32, 0.32):
                m.tube([(x, 0.10, z), (x * 1.02, 0.0, z * 1.04)], [0.026, 0.017], 0x4A3526, 10, WOOD, 0.5)
    lean = np.array((0.96, 0.054, -0.02)), rot("y", 0.10) @ rot("z", 0.195)
    m.move(*lean)  # a shelf of printed chipboard against the arm, one board gone
    foil, core = 0xB9986B, 0xC2A171
    boards = (((-0.28, 0.0), (-0.262, 1.5)), ((0.262, 0.0), (0.28, 1.5)), ((-0.262, 0.02), (0.262, 0.038)), ((-0.262, 0.5), (0.262, 0.518)), ((-0.262, 1.482), (0.262, 1.5)))
    for k, ((x0, y0), (x1, y1)) in enumerate(boards):
        upright = x1 - x0 < 0.1
        m.box((x0, y0, -0.13), (x1, y1, 0.129), foil, WOOD, 0.5 if upright else 0.8, bevel=0 if far else 0.0008)
        if far:
            continue
        # The edge strip holds here and is gone there; bare board shows its chips, swollen by rain.
        long0, long1 = (y0, y1) if upright else (x0, x1)
        cut = long0 + (long1 - long0) * (0.30, 0.62, 0.45, 0.80, 0.55)[k]
        for a0, a1, colour, mat, z in ((long0, cut, core, BOARD, 0.1302), (cut, long1, 0xCBAE7E, WOOD, 0.1306)):
            lo, hi = ((x0, a0), (x1, a1)) if upright else ((a0, y0), (a1, y1))
            m.box((*lo, 0.128), (*hi, z), colour, mat, 0.5 if upright else 0.8)
        if upright:  # the row of peg holes, and cam bolts with one lost cover
            inner = x1 if k == 0 else x0
            s = 1 if k == 0 else -1
            for z in (-0.09, 0.09):
                for i in range(9):
                    y = 0.62 + 0.075 * i
                    c = [(inner + s * 0.0004, y + 0.0025 * math.cos(t), z + s * 0.0025 * math.sin(t)) for t in (math.tau * q / 6 for q in range(6))]
                    m.poly(c, 0x120D08, PAPER, 0.9)
    if not far:
        # A corner has blown and crumbled; the strip hangs off it in a curl.
        ragged = [(0.262, 0.0), (0.262, 0.085), (0.268, 0.060), (0.272, 0.047), (0.277, 0.028), (0.281, 0.0)]
        m.loft([[(x + 0.003 * (z > 0), y, z) for x, y in ragged] for z in (0.1315, 0.090)], core, BOARD, 0.8, 0.3)
        curl = [(0.271 + 0.010 * math.sin(3 * t), 0.86 - 0.36 * t, 0.133 + 0.085 * t ** 1.6 + 0.018 * math.sin(6 * t)) for t in (i / 12 for i in range(13))]
        m.grid([[np.array(p) + (0.0085, 0, 0), np.array(p) - (0.0085, 0, 0)] for p in curl], 0xCBAE7E, WOOD, 0.5, back=True)
        r2 = random.Random(5)  # what is left of the hardboard back, torn along the pins
        torn = [(-0.28 + 0.56 * i / 14, 0.50 + 0.30 * math.sin(i * 0.9) * (0.2 + i / 14) + r2.uniform(-0.05, 0.05)) for i in range(15)]
        for (xa, ya), (xb, yb) in zip(torn, torn[1:]):
            m.poly([(xa, 0.0, -0.1312), (xb, 0.0, -0.1312), (xb, yb, -0.1312), (xa, ya, -0.1312)], 0x7D6547, CARD, 0.8)
            m.poly([(xb, 0.0, -0.1335), (xa, 0.0, -0.1335), (xa, ya, -0.1335), (xb, yb, -0.1335)], 0x5E4A33, CARD, 0.8)
    else:
        m.box((-0.28, 0, -0.134), (0.28, 0.7, -0.13), 0x7D6547, PAPER, 0.8)
    for n, (x, y, z, a, k) in enumerate(((0.45, 0, 0.62, 0.4, 0.2), (0.05, 0, 0.72, -0.2, 0.17), (0.4, 0.325, 0.6, 0.9, 0.15))):
        m.move((x, y, z), rot("y", a))
        tone, H, D = (0xA98B62, 0xB59A76, 0x9C8158)[n], k * 1.6, k * 0.75
        if far:
            m.box((-k, 0, -D), (k, H, D), tone, PAPER, 0.9)
            continue
        q = random.Random(20 + n)
        # The walls belly out where it was packed, sink at the wet foot, and crease at a knocked corner.
        steps, levels = 7, 7
        knock = q.choice((0, 1, 2, 3))

        def wall(side, u, t):
            """`u` runs -1 to 1 along a side, `t` 0 to 1 up it."""
            half, deep = (k, D) if side % 2 == 0 else (D, k)
            belly = 0.045 * k * (1 - u * u) * math.sin(math.pi * min(1, t * 1.15)) + 0.012 * k * math.sin(5 * u + 7 * t + side + n)
            belly -= 0.10 * k * math.exp(-((t - 0.55) ** 2 * 30 + (abs(u) - 1) ** 2 * 14)) * (side == knock)
            slump = 0.045 * k * math.exp(-t * 6)
            p = np.array((u * (half + slump * 0.5), H * t, deep + belly + slump))
            return rot("y", side * math.pi / 2) @ p

        for side in range(4):
            m.grid([[wall(side, i / steps * 2 - 1, j / levels) for i in range(steps + 1)] for j in range(levels + 1)], tone, CARD, 0.9, sharp=1.2)
        inside = 0.985
        m.grid([[(x * k * inside, H * (0.80 + 0.03 * math.sin(4 * x + 3 * z + n)), z * D * inside) for z in (-1, 0, 1)] for x in (-1, 0, 1)], 0x5E4630, CARD, 0.9)
        for side in range(4):  # flaps: cut board, two sheets with the flutes between
            half, deep = (k, D) if side % 2 == 0 else (D, k)
            open_, long = (0.55, 1.05, 0.25, 1.35)[(side + n) % 4], min(half, deep) * 0.92
            base = rot("y", side * math.pi / 2)
            bend = lambda u, t: base @ np.array((u * half * (1 - 0.03 * t), H + math.sin(open_ - 0.35 * t) * long * t, deep + math.cos(open_ - 0.35 * t) * long * t))
            up = lambda u, t: bend(u, t) + base @ np.array((0, 0.0045 * math.cos(open_), -0.0045 * math.sin(open_)))
            ts = (0, 0.12, 0.5, 1)
            m.grid([[bend(u, t) for u in (1, 0.3, -0.3, -1)] for t in ts], tone, CARD, 0.9, sharp=1.2)
            m.grid([[up(u, t) for u in (-1, -0.3, 0.3, 1)] for t in ts], 0x9A7D57, CARD, 0.9, sharp=1.2)
            m.poly([bend(-1, 1), bend(1, 1), up(1, 1), up(-1, 1)], 0x6B5237, BOARD, 0.9)
            for u in (-1, 1):
                strip = [[bend(u, t), up(u, t)] if u > 0 else [up(u, t), bend(u, t)] for t in ts]
                m.grid(strip, 0x6B5237, BOARD, 0.9)
        for side in (0, 2):  # brown tape down the seam: lapped over the edge, torn off raggedly
            stop = q.uniform(0.35, 0.6)
            rows = [[wall(side, u, t) + rot("y", side * math.pi / 2) @ np.array((0, 0, 0.0012)) for u in (-0.024 / k, 0, 0.024 / k)] for t in (0, 0.12, 0.25, stop)]
            rows[-1][0][1] += 0.012
            rows[-1][1][1] -= 0.010
            m.grid(rows, 0x9C7440, PLASTIC, 0.22)
        if n != 1:  # handling marks, printed in black
            m.at = (m.at[0], m.at[1])
            z = D + 0.045 * k + 0.012 * k + 0.003
            for x0 in (-0.62, -0.38):
                x0 *= k
                for pts in ([(-0.10, 0.40), (0.10, 0.40), (0.0, 0.62)], [(-0.035, 0.14), (0.035, 0.14), (0.035, 0.40), (-0.035, 0.40)]):
                    m.poly([(x0 + a * k, H * 0.42 + b * k, z) for a, b in pts], 0x2A2119, PAPER, 0.8)
            m.text("KŘEHKÉ", 0.26 * k, (0.40 * k, H * 0.60, z), 0x2A2119)
    m.move()


def keg(m, seed):
    """A 50 litre keg: 395 mm across, 532 high, spun from sheet, with two rolling hoops and
    hand holes in the top ring. It has been dropped, rolled and stacked for years."""
    r, n = random.Random(seed), 28 if kit.detail == 1 else 12
    knocks = [(r.uniform(0, math.tau), r.uniform(0.07, 0.46), r.uniform(0.018, 0.05), r.uniform(0.004, 0.013)) for _ in range(10)]

    def at(t, radius, y, give=1.0):
        dent = sum(d * math.exp(-(((math.remainder(t - a, math.tau) * 0.19) ** 2 + (y - h) ** 2) / w ** 2)) for a, h, w, d in knocks)
        q = radius - dent * give
        return np.array((q * math.cos(t), y, -q * math.sin(t)))

    angles = [math.tau * j / n for j in range(n)]
    wall = lambda profile, colour, param, mat=BRUSHED, give=1.0, sharp=0.5: m.grid([[at(t, q, y, give) for t in angles] for q, y in profile], colour, mat, param, wrap=True, sharp=sharp)
    steel, dull = 0xA9ABAA, 0x86888A
    wall([(0.170, 0.0), (0.186, 0.0), (0.188, 0.044), (0.183, 0.050)], dull, 0.62, give=0.3)  # foot ring
    wall([(0.183, 0.050), (0.176, 0.056), (0.183, 0.075), (0.1905, 0.095), (0.1905, 0.166)], steel, 0.36)
    for y in (0.180, 0.342):  # rolling hoops, dulled by the cellar floor
        wall([(0.1905, y - 0.014), (0.1970, y - 0.004), (0.1970, y + 0.004), (0.1905, y + 0.014)], dull, 0.60, give=0.4, sharp=0.9)
    levels = [0.194, 0.24, 0.262, 0.285, 0.328]
    wall([(0.1905, y) for y in levels[:2]], steel, 0.36)
    wall([(0.1909, y) for y in levels[1:4]], 0x1C5B34, 0.45, mat=PAINT)  # the brewery's colour
    wall([(0.1905, y) for y in levels[3:]], steel, 0.36)
    wall([(0.1905, 0.356), (0.1905, 0.41), (0.186, 0.436), (0.176, 0.452), (0.182, 0.460)], steel, 0.36)
    # The top ring, with a hand hole on either side.
    hole = lambda j: j % (n // 2) < max(2, n // 9)
    for low, high in ((0.460, 0.474), (0.474, 0.504), (0.504, 0.527)):
        for j in range(n):
            t, u = angles[j], math.tau * (j + 1) / n
            if low == 0.474 and hole(j):
                for y, up in ((low, 1), (high, -1)):  # the sheet's edge, turned over
                    q = [at(t, 0.188, y, 0.3), at(u, 0.188, y, 0.3), at(u, 0.182, y, 0.3), at(t, 0.182, y, 0.3)]
                    m.poly(q if up > 0 else q[::-1], dull, BRUSHED, 0.6)
                continue
            for radius, out in ((0.188, 1), (0.182, -1)):
                q = [at(t, radius, low, 0.3), at(u, radius, low, 0.3), at(u, radius, high, 0.3), at(t, radius, high, 0.3)]
                normals = [np.array((out * math.cos(k), 0, -out * math.sin(k))) for k in (t, u, u, t)]
                m.poly(q if out > 0 else q[::-1], dull, BRUSHED, 0.58, normals=normals if out > 0 else normals[::-1])
    wall([(0.188, 0.527), (0.185, 0.532), (0.182, 0.527)], dull, 0.5, give=0.3, sharp=1.2)
    wall([(0.182, 0.462), (0.165, 0.474), (0.10, 0.491), (0.034, 0.496)], steel, 0.45, give=0.0)
    m.lathe([(0.034, 0.496), (0.034, 0.510), (0.028, 0.514), (0.026, 0.508), (0.012, 0.506), (0.010, 0.512), (0, 0.513)], dull, 12, BRUSHED, 0.4)


def crate(m, colour, full, seed):
    """A crate for twenty half-litre bottles, 400 by 300 by 270 mm, moulded in one piece."""
    r = random.Random(seed)
    pale = tuple(0.62 * a + 0.38 * b for a, b in zip(srgb(colour), srgb(0xB9BDB4)))
    X, Z, H = 0.200, 0.150, 0.270
    m.box((-X + 0.006, 0, -Z + 0.006), (X - 0.006, 0.022, Z - 0.006), colour, PLASTIC, 0.6)
    for turn, w, d in ((0, X, Z), (1, Z, X), (2, X, Z), (3, Z, X)):
        base, off = m.at
        spin = rot("y", turn * math.pi / 2)
        m.at = (base @ spin, off)
        long = turn % 2 == 0
        m.box((-w + 0.012, 0.016, d - 0.014), (w - 0.012, 0.150, d - 0.004), colour, PLASTIC, 0.6)
        m.box((-w + 0.012, 0.138, d - 0.013), (w - 0.012, 0.150, d), colour, PLASTIC, 0.6, bevel=0.003)
        m.box((-w + 0.012, 0.010, d - 0.013), (w - 0.012, 0.026, d), colour, PLASTIC, 0.6, bevel=0.003)
        m.box((-w + 0.010, 0.226, d - 0.015), (w - 0.010, H, d), colour, PLASTIC, 0.6, bevel=0.004)
        # Edges have rubbed pale on tarmac and other crates.
        for y in (H - 0.002, 0.0115):
            m.tube([(-w + 0.016, y, d - 0.0022), (w - 0.016, y, d - 0.0022)], 0.0032, pale, 6, PLASTIC, 0.85, caps=False)
        for x in ((-0.075, 0.075) if long else (0.072, -0.072)):  # window posts; the ends leave a hand hole
            m.box((x - 0.008, 0.146, d - 0.012), (x + 0.008, 0.230, d - 0.002), colour, PLASTIC, 0.6)
        for x in ((-0.165, -0.150, 0.150, 0.165) if long else (-0.118, -0.104, 0.104, 0.118)):  # stiffening ribs
            m.box((x - 0.002, 0.026, d - 0.005), (x + 0.002, 0.138, d - 0.0005), colour, PLASTIC, 0.6)
        m.text("LEDŇÁK" if long else "0,5 l", 0.066 if long else 0.040, (0, 0.056 if long else 0.066, d - 0.0042), pale, mat=PLASTIC, param=0.75, raised=0.0028)
        m.at = (base @ spin, off + base @ spin @ np.array((w - 0.018, 0, d - 0.018)))  # rounded corner post
        arc = [(0.018 * math.sin(k), 0.018 * math.cos(k)) for k in (i * math.pi / 6 for i in range(4))]
        section = [(-0.010, 0.018)] + arc + [(0.018, -0.010), (0.008, -0.010), (-0.010, 0.008)]
        m.loft([[(x, y, z) for x, z in section] for y in (0.004, H - 0.003)], colour, PLASTIC, 0.6)
        m.at = (base, off)
    if kit.detail < 1:
        return
    for i in range(1, 5):  # the partitions between bottles
        m.box((-X + 0.08 * i - 0.0015, 0.02, -Z + 0.01), (-X + 0.08 * i + 0.0015, 0.12, Z - 0.01), colour, PLASTIC, 0.6)
    for j in range(1, 4):
        m.box((-X + 0.01, 0.02, -Z + 0.075 * j - 0.0015), (X - 0.01, 0.12, -Z + 0.075 * j + 0.0015), colour, PLASTIC, 0.6)
    for i in range(5):
        for j in range(4):
            if r.random() > full:
                continue
            base, off = m.at
            m.at = (base, off + base @ np.array((-0.16 + 0.08 * i, 0.022, -0.1125 + 0.075 * j)))
            m.lathe([(0.0325, 0.10), (0.0325, 0.150), (0.029, 0.168), (0.0165, 0.200), (0.0140, 0.232), (0.010, 0.237), (0.009, 0.20)], 0x3B2412, 8, GLASS, 0.12)
            m.at = (base, off)


def kegs(m, far=False):
    """Empties outside a pub: steel kegs and a stack of plastic beer crates."""
    r = random.Random(2)
    for k, (x, y, z) in enumerate([(-0.55, 0, 0.0), (-0.14, 0, 0.05), (-0.56, 0, 0.41), (-0.36, 0.532, 0.14)]):
        m.move((x, y, z), rot("y", r.uniform(0, 6)))
        if far:
            m.lathe([(0.186, 0), (0.191, 0.525), (0, 0.49)], 0xA9ABAA, 8, BRUSHED, 0.4, sharp=0.35)
        else:
            keg(m, 30 + k)
    for k in range(4):
        m.move((0.4 + r.uniform(-0.01, 0.01), 0.263 * k, 0.05 + r.uniform(-0.012, 0.012)), rot("y", r.uniform(-0.05, 0.05)))
        c = [0x1C6B3C, 0x226F3E, 0xA3231E, 0x1C6B3C][k]
        if far:
            m.box((-0.2, 0, -0.15), (0.2, 0.265, 0.15), c, PLASTIC, 0.6)
        else:
            crate(m, c, (0, 0, 0.3, 0.75)[k], 40 + k)
    m.move()


def charger(m, far=False):
    """A kerbside charging post for electric cars: a moulded case, a glass face each side, one cable up."""
    white = 0xE4E7E5
    if far:
        m.box((-0.17, 0, -0.11), (0.17, 1.52, 0.11), white, PAINT, 0.4)
        m.box((-0.13, 1.02, -0.112), (0.13, 1.44, 0.112), 0x0D1113, PAINT, 0.2)
        return
    m.box((-0.24, 0, -0.17), (0.24, 0.045, 0.17), CONCRETE, STONE, 0.9, bevel=0.008)
    loop = lambda y, a, b: ring((0, y, 0), (0, 0, 1), (1, 0, 0), b, a, 28, 5.5)
    m.loft([loop(y, a, b) for y, a, b in ((0.045, 0.350, 0.230), (0.130, 0.350, 0.230), (0.134, 0.340, 0.220))], 0x3A3F42, PAINT, 0.55, 0.5, caps=False)
    m.loft([loop(y, a, b) for y, a, b in ((0.134, 0.352, 0.232), (0.138, 0.356, 0.236), (0.962, 0.356, 0.236), (0.966, 0.352, 0.232))], white, PLASTIC, 0.36, 0.5, caps=False)
    m.loft([loop(y, a, b) for y, a, b in ((0.966, 0.346, 0.226), (0.974, 0.346, 0.226))], 0x0C0D0E, PAINT, 0.6, 0.5, caps=False)
    m.loft([loop(y, a, b) for y, a, b in ((0.974, 0.352, 0.232), (0.978, 0.356, 0.236), (1.50, 0.356, 0.236), (1.525, 0.340, 0.220), (1.533, 0.300, 0.180))], white, PLASTIC, 0.36, 0.5)
    for s in (0, math.pi):
        m.move(turn=rot("y", s))
        m.loft([ring((0, 1.245, z), (1, 0, 0), (0, 1, 0), 0.262 * k, 0.455 * k, 24, 8) for z, k in ((0.114, 1), (0.1205, 1), (0.1225, 0.99))], 0x0A0C0E, GLASS, 0.1, 0.5)
        m.box((-0.085, 1.27, 0.1226), (0.085, 1.385, 0.1232), 0x6FD9C0, LAMP, 0.5)
        m.text("VOLNÁ", 0.040, (0, 1.335, 0.1236), 0x0A1512, mat=PAPER)
        m.text("22 kW  AC", 0.022, (0, 1.293, 0.1236), 0x0A1512, mat=PAPER)
        for r0 in (0.018, 0.028, 0.038):  # where to hold the card
            m.tube([(r0 * math.sin(t), 1.135 + r0 * math.cos(t), 0.1232) for t in (0.55 + 0.17 * i for i in range(13))], 0.0018, 0xC9D0CF, 4, PAPER, 0.5)
        m.box((-0.128, 1.482, 0.1165), (0.128, 1.490, 0.1192), 0x39C98F, LAMP, 0.9)
        m.at = (rot("y", s) @ rot("x", math.pi / 2), rot("y", s) @ np.array((0, 0.845, 0.112)))
        m.lathe([(0.0, 0.004), (0.030, 0.004), (0.030, 0.016), (0.046, 0.022), (0.052, 0.014), (0.054, 0.0)][::-1], [0x24282B] * 4 + [0x060606], 24, PLASTIC, 0.5)
        for k in range(12):
            y = 0.24 + 0.022 * k
            m.at = (rot("y", s), np.zeros(3))
            if k < 8:
                m.box((-0.10, y, 0.1172), (0.10, y + 0.008, 0.1186), 0x15181A, PLASTIC, 0.8)
        m.move()
    # The tethered cable: plug home in its holster, a loop hung over the hook, the slack to the foot.
    m.at = (rot("x", 1.25), np.array((0, 0.862, 0.165)))
    m.loft([ring((0, y, 0), (0, 0, 1), (1, 0, 0), a, b, 16, 2.6) for y, a, b in ((-0.052, 0.056, 0.060), (0.02, 0.058, 0.062), (0.06, 0.044, 0.050), (0.13, 0.036, 0.040), (0.17, 0.026, 0.028))], 0x1B1E20, PLASTIC, 0.5, 0.9)
    m.move()
    path = smooth([(0, 0.92, 0.325), (0.02, 0.86, 0.392), (0.09, 0.62, 0.36), (0.17, 0.42, 0.24), (0.235, 0.40, 0.10), (0.245, 0.62, 0.02), (0.232, 0.93, -0.01), (0.205, 1.02, -0.02), (0.225, 0.90, -0.045), (0.27, 0.45, -0.05), (0.27, 0.17, -0.03), (0.215, 0.105, -0.01), (0.17, 0.10, 0.0)], 4)
    m.tube(path, 0.0115, 0x1E4C8C, 10, PLASTIC, 0.55)
    m.box((0.172, 0.985, -0.045), (0.235, 1.003, 0.010), 0x3A3F42, METAL, 0.5, bevel=0.004)


def temporary_sign(m, far=False):
    """No stopping while the street is swept: a sign on a tube in a rubber foot, put out a week ahead."""
    m.box((-0.42, 0, -0.2), (0.42, 0.11, 0.2), 0x2A2B2B, PLASTIC, 0.85, bevel=0 if far else 0.02)
    m.move((0, 0, 0), rot("z", 0.018))
    post(m, 0, 0, 0.1, 2.72, far, 0x9BA0A0)
    y, z, n = 2.36, 0.034, 12 if far else 40
    disc = lambda r, dz: [(r * math.sin(-math.tau * k / n), y + r * math.cos(math.tau * k / n), z + dz) for k in range(n)]
    m.poly(disc(0.35, 0), 0xB3161E, PAINT, 0.35)
    m.poly(disc(0.35, -0.004)[::-1], 0x9BA0A0, METAL, 0.5)
    m.poly(disc(0.287, 0.002), 0x1D4E9E, PAINT, 0.35)
    c, k = math.sqrt(0.5), 0.031
    m.poly([(-0.285 * c - k * c, y + 0.285 * c - k * c, z + 0.004), (0.285 * c - k * c, y - 0.285 * c - k * c, z + 0.004), (0.285 * c + k * c, y - 0.285 * c + k * c, z + 0.004), (-0.285 * c + k * c, y + 0.285 * c + k * c, z + 0.004)], 0xB3161E, PAINT, 0.35)
    m.box((-0.33, 1.62, 0.03), (0.33, 1.95, z), 0xF1F1EC, PAINT, 0.4)
    if not far:
        m.text("ČIŠTĚNÍ ULICE", 0.082, (0, 1.84, z + 0.002))
        m.text("ve středu", 0.076, (0, 1.745, z + 0.002))
        m.text("8–14 h", 0.076, (0, 1.65, z + 0.002))
        for q in (1.7, 1.87, 2.2, 2.5):
            m.box((-0.045, q - 0.015, -0.03), (0.045, q + 0.015, 0.03), 0x7E8484, METAL, 0.5)
    m.move()


def water_barrier(m, far=False):
    """Three plastic barriers filled with water, red and white by turns, one knocked askew."""
    for k, (x, z, a, c) in enumerate(((-1.03, 0.0, 0.02, 0xC4261D), (0.0, 0.03, -0.03, 0xE9E7E0), (1.02, -0.05, 0.13, 0xC4261D))):
        m.move((x, 0, z), rot("y", a))
        if far:
            prof = [(0.21, 0), (0.21, 0.13), (0.1, 0.3), (0.06, 0.78)]
            for (d0, y0), (d1, y1) in zip(prof, prof[1:]):
                for s in (-1, 1):
                    m.poly([(-0.5 * s, y0, d0 * s), (0.5 * s, y0, d0 * s), (0.5 * s, y1, d1 * s), (-0.5 * s, y1, d1 * s)], c, PLASTIC, 0.55)
            for s in (-1, 1):
                q = [(0.5 * s, y, d * s) for d, y in prof] + [(0.5 * s, y, -d * s) for d, y in prof[::-1]]
                m.poly(q[::-1], c, PLASTIC, 0.55)
            m.poly([(-0.5, 0.78, 0.06), (0.5, 0.78, 0.06), (0.5, 0.78, -0.06), (-0.5, 0.78, -0.06)], c, PLASTIC, 0.55)
            continue
        # Blown in a mould: every edge is round, and the walls bow with the water in them.
        shape = [(0.0, 0.395, 0.965), (0.012, 0.418, 0.988), (0.115, 0.424, 0.990), (0.150, 0.404, 0.986), (0.275, 0.236, 0.980), (0.310, 0.206, 0.978), (0.50, 0.190, 0.974), (0.70, 0.156, 0.972), (0.745, 0.148, 0.970), (0.772, 0.126, 0.955), (0.780, 0.092, 0.925)]
        loop = lambda y, d, l: [p + np.array((0, 0, math.copysign(0.008 * (1 - (2 * p[0]) ** 2) * math.exp(-((y - 0.06) / 0.1) ** 2), p[2]))) for p in ring((0, y, 0), (0, 0, 1), (1, 0, 0), d, l, 44, 11)]
        m.loft([loop(*q) for q in shape], c, PLASTIC, 0.5, 0.75)
        for s in (-1, 1):
            for px in (-0.25, 0.25):  # fork pockets, and stiffening panels pressed into each face
                m.box((px - 0.09, 0.0, s * 0.2205), (px + 0.09, 0.075, s * 0.20), 0x0F0F0F, PLASTIC, 0.95)
                slope = 0.013
                y0, y1, d = 0.375, 0.655, lambda y: s * (np.interp(y, [q[0] for q in shape], [q[1] / 2 for q in shape]))
                o = m.at
                lean = math.atan2(abs(d(y0)) - abs(d(y1)), y1 - y0)
                m.at = (o[0] @ rot("y", 0 if s > 0 else math.pi) @ rot("x", -lean), o[0] @ np.array((px, (y0 + y1) / 2, d((y0 + y1) / 2))) + o[1])
                m.loft([ring((0, 0, q), (1, 0, 0), (0, 1, 0), 0.40 * f, 0.27 * g, 20, 7) for q, f, g in ((-0.004, 1, 1), (slope * 0.6, 0.975, 0.96), (slope, 0.93, 0.90))], c, PLASTIC, 0.5, 0.9)
                m.at = o
            m.loft([ring((s * 0.492, y, 0), (0, 0, 1), (1, 0, 0), 0.052, 0.046, 12, 3) for y in (0.20, 0.735)], c, PLASTIC, 0.5, 0.9)  # the tongue that locks to the next
        o = m.at
        m.at = (o[0], o[0] @ np.array((0.22, 0.778, 0)) + o[1])
        m.lathe([(0.050, 0.0), (0.050, 0.010), (0.041, 0.013), (0.041, 0.026), (0.036, 0.030), (0.0, 0.030)], [c, c, 0x1A1A1A, 0x1A1A1A, 0x1A1A1A], 20, PLASTIC, 0.55)
        m.at = (o[0] @ rot("x", math.pi / 2), o[0] @ np.array((-0.40, 0.055, 0.205)) + o[1])
        m.lathe([(0.024, 0.0), (0.024, 0.016), (0.0, 0.016)], 0x1A1A1A, 14, PLASTIC, 0.55)  # drain plug
        m.at = o
    m.move()


def folding_chair(m, paint, wood, seed, far=False):
    """The folding steel chair of every beer garden: round bar, oiled slats. Its front is +z.
    After assets/shop-goods/pavement.py."""
    r = random.Random(seed)
    bar = lambda path, q, sides=8, caps=True: m.tube([(x, y, z) for x, z, y in path], q, paint, sides, PAINT, 0.42, caps=caps)
    for x in (-1, 1):
        bar([(x * 0.192, 0.215, 0.0), (x * 0.192, 0.020, 0.34), (x * 0.192, -0.095, 0.545), (x * 0.192, -0.155, 0.68), (x * 0.192, -0.200, 0.82)][:: 4 if far else 1], 0.0088, 3 if far else 8, not far)
        bar([(x * 0.170, -0.225, 0.0), (x * 0.170, 0.165, 0.440)], 0.0088, 3 if far else 8, not far)
        if far:
            continue
        bar([(x * 0.181, 0.190, 0.438), (x * 0.181, -0.045, 0.438)], 0.0085, 6)
        m.tube([(x * 0.158, 0.255, 0.0002), (x * 0.205, 0.255, 0.0002)], 0.0062, 0x8E9090, 7, METAL, 0.4)
    if far:
        m.box((-0.194, 0.447, -0.075), (0.194, 0.462, 0.195), wood, WOOD, 0.8)
        m.poly([(-0.188, 0.64, -0.137), (0.188, 0.64, -0.137), (0.188, 0.81, -0.196), (-0.188, 0.81, -0.196)], wood, WOOD, 0.8)
        m.poly([(-0.188, 0.81, -0.201), (0.188, 0.81, -0.201), (0.188, 0.64, -0.142), (-0.188, 0.64, -0.142)], wood, WOOD, 0.8)
        return
    for z, y in ((0.180, 0.060), (-0.172, 0.060)):
        bar([(-0.19, z, y), (0.19, z, y)], 0.0062, 6, False)

    def age():
        k, grey = r.uniform(0.80, 1.14), r.uniform(0.0, 0.22)
        c = srgb(wood)
        return tuple(k * ((1 - grey) * v + grey * 0.8 * sum(c) / 3) for v in c)

    for i in range(6):
        y, x = 0.4545 + r.uniform(-0.0008, 0.0008), r.uniform(-0.002, 0.002)
        m.box((x - 0.194, y - 0.0075, 0.155 - 0.046 * i), (x + 0.194, y + 0.0075, 0.195 - 0.046 * i), age(), WOOD, 0.8, bevel=0.003)
    base, off = m.at
    for z, y, tilt in ((-0.143, 0.675, 20), (-0.181, 0.775, 18)):  # two curved back slats
        m.at = (base @ rot("x", -math.radians(tilt)), off + base @ np.array((0, y, z)))
        curve = lambda u: -(0.020 * (1 - (2 * u - 1) ** 2) - 0.006)
        n = 8 if kit.detail == 1 else 4
        loops = [[(0.376 * (k / n - 0.5), h, curve(k / n) + d) for h, d in ((-0.036, -0.004), (-0.033, -0.006), (0.033, -0.006), (0.036, -0.004), (0.036, 0.004), (0.033, 0.006), (-0.033, 0.006), (-0.036, 0.004))] for k in range(n + 1)]
        m.loft(loops, age(), WOOD, 0.9, 0.9)
    m.at = (base, off)


def pavement_table(m, cafe, far=False):
    """A round folding table with two chairs drawn up along the kerb, as pubs and cafés put
    out: an ashtray and two beers on one, two cups on the other."""
    paint, wood, top = (0x26292B, 0x9C7A50, 0x2C2F31) if cafe else (0x17382A, 0x7E5F3E, 0x1B4231)
    T = 0.73
    if far:
        m.lathe([(0.295, T - 0.03), (0.303, T - 0.01), (0.0, T)], [paint, top], 10, PAINT, 0.4)
    else:
        m.lathe([(0.0, T - 0.016), (0.292, T - 0.0161)], paint, 24, PAINT, 0.6)
        m.lathe([(0.286, T - 0.016), (0.292, T - 0.030), (0.3005, T - 0.026), (0.3035, T - 0.012), (0.3005, T - 0.003), (0.294, T), (0.15, T), (0.0, T)], [paint] * 3 + [top] * 4, 40, PAINT, 0.36, sharp=0.9)
    for z, half in ((0.225, 0.200), (-0.225, 0.182)):
        for x in (-half, half):
            m.tube([(x, 0.0, z), (x, T - 0.020, -z * 0.72)], 0.0095, paint, 3 if far else 8, PAINT, 0.42, caps=not far)
        if not far:
            m.tube([(-half, 0.060, z * 0.86), (half, 0.060, z * 0.86)], 0.0075, paint, 6, PAINT, 0.42, caps=False)
            for x in (-half, half):
                m.box((x - 0.011, 0, z - 0.011), (x + 0.011, 0.020, z + 0.011), 0x1A1A1A, PLASTIC, 0.8)
    for k, (x, z, turn) in enumerate(((0.62, 0.03, -78), (-0.57, -0.02, 96))):
        m.move((x, 0, z), rot("y", math.radians(turn)))
        folding_chair(m, paint, wood, 5 + k + 2 * cafe, far)
    if far:
        return m.move()
    if cafe:
        for x, z, turn, left in ((0.13, 0.06, 0.5, 0.030), (-0.14, -0.05, 2.7, 0.012)):
            m.move((x, T, z), rot("y", turn))
            china, inside = 0xE9E6DE, 0x24130A
            m.lathe([(0.030, 0.0), (0.040, 0.003), (0.071, 0.013), (0.072, 0.015), (0.040, 0.007), (0.0, 0.006)], china, 24, CERAMIC, 0.2)
            m.lathe([(0.020, 0.007), (0.024, 0.010), (0.036, 0.026), (0.041, 0.050), (0.0415, 0.064), (0.0385, 0.064), (0.036, 0.010 + left), (0.0, 0.010 + left)], [china] * 6 + [inside], 22, CERAMIC, 0.2, sharp=1.1)
            m.tube(smooth([(0.038, 0.054, 0), (0.058, 0.055, 0), (0.060, 0.036, 0), (0.036, 0.024, 0)], 4), 0.0038, china, 6, CERAMIC, 0.2)
            m.move((x, T, z), rot("y", turn + 0.9))
            m.tube([(-0.010, 0.0125, 0.052), (0.050, 0.0155, 0.052)], 0.0022, 0xB4B6B6, 4, METAL, 0.25)  # spoon
            m.loft([ring((0.060 + q, 0.0155, 0.052), (0, 0, 1), (0, 1, 0), 0.020 * k, 0.004, 8, 2) for q, k in ((-0.012, 0.3), (-0.004, 0.9), (0.006, 1.0), (0.015, 0.5))], 0xB4B6B6, METAL, 0.25)
        m.move((0.01, T, 0.17), rot("y", 0.3))
        m.lathe([(0.030, 0.0), (0.033, 0.060), (0.030, 0.060), (0.028, 0.030), (0.0, 0.030)], [0xD9D5CA] * 3 + [0x8F6A44], 16, CERAMIC, 0.3)  # sugar
        for k in range(6):
            m.box((-0.018 + 0.006 * k, 0.03, -0.010 + 0.004 * (k % 3)), (-0.0135 + 0.006 * k, 0.092 - 0.004 * (k % 2), 0.012 + 0.004 * (k % 3)), (0xEFE9DC, 0x9A6A3A, 0xEFE9DC)[k % 3], CARD, 0.8)
        return m.move()
    m.move((0.05, T, -0.08), rot("y", 0.4))
    m.lathe([(0.040, 0.0), (0.049, 0.004), (0.054, 0.025), (0.056, 0.026), (0.052, 0.0255), (0.045, 0.008), (0.0, 0.009)], [0x8F9190] * 5 + [0x4A4744], 24, METAL, 0.45)
    r = random.Random(3)
    for k in range(5):  # stubs
        a, d = r.uniform(0, 6), r.uniform(0.0, 0.026)
        x, z, q = d * math.cos(a), d * math.sin(a), r.uniform(0, 3)
        u = np.array((math.cos(q), 0.04, math.sin(q)))
        o = np.array((x, 0.0125 + 0.002 * (k % 2), z))
        m.tube([o - u * 0.010, o + u * 0.008], 0.0038, 0xB87434, 6, PAPER, 0.9)
        m.tube([o + u * 0.008, o + u * 0.018], 0.0038, 0xDAD6CC, 6, PAPER, 0.9)
    for x, z, turn, left in ((0.15, 0.07, 0.4, 0.118), (-0.13, -0.02, 2.4, 0.062)):
        m.move((x, T, z), rot("y", turn))
        m.box((-0.047, 0, -0.047), (0.047, 0.0016, 0.047), 0xD9CDB4, CARD, 0.9)
        # A half-litre mug. The glass itself is only seen where nothing is behind it.
        m.lathe([(0.038, 0.002), (0.041, 0.008), (0.039, 0.016), (0.040, left)], [0xB9C2BE, 0xB9C2BE, 0xAE6410], 20, GLASS, 0.1, sharp=1.2)
        m.lathe([(0.040, left), (0.0402, left + 0.020), (0.036, left + 0.026), (0.020, left + 0.029), (0.0, left + 0.027)], 0xF1E7CE, 20, SAND, 0.9, sharp=1.2)
        if left < 0.1:  # the empty part: rim and four ribs catch the light
            for a in range(8):
                t = math.tau * a / 8
                m.tube([(0.0402 * math.cos(t), left + 0.02, 0.0402 * math.sin(t)), (0.041 * math.cos(t), 0.143, 0.041 * math.sin(t))], 0.0013, 0xAEB9B4, 4, GLASS, 0.1, caps=False)
        m.tube(ring((0, 0.143, 0), (0, 0, 1), (1, 0, 0), 0.082, 0.082, 20, 2), 0.0022, 0xC4CDC8, 5, GLASS, 0.1, closed=True)
        m.tube(smooth([(0.039, 0.122, 0), (0.064, 0.124, 0), (0.074, 0.105, 0), (0.072, 0.055, 0), (0.060, 0.036, 0), (0.039, 0.036, 0)], 4), [0.0065] * 100, 0xB3BDB8, 7, GLASS, 0.1)
    m.move()


def a_board(m, far=False):
    """The folding pavement board with today's menu chalked on both sides."""
    W, H, lean, pine = 0.58, 1.00, math.radians(13), 0x9A7348
    long = H / math.cos(lean)
    r = random.Random(12)
    for back in (0, 1):
        side = rot("y", math.pi * back)
        m.at = (side @ rot("x", -lean), side @ np.array((0, H, 0.004)))
        def age():
            k = r.uniform(0.85, 1.12)
            return tuple(c * k for c in srgb(pine))

        for x in (-1, 1):
            q = x * (W - 0.045) / 2
            m.box((q - 0.0225, -long, 0.001), (q + 0.0225, 0, 0.023), age(), WOOD, 0.5, bevel=0 if far else 0.003)
            if not far:
                m.box((q - 0.0227, -long - 0.001, 0.0008), (q + 0.0227, -long + 0.030, 0.0232), 0x5A4835, WOOD, 0.5)  # wet feet
        for y in (-0.030, -0.835):
            m.box((-W / 2 + 0.045, y - 0.025, 0.002), (W / 2 - 0.045, y + 0.025, 0.022), age(), WOOD, 0.8, bevel=0 if far else 0.003, skip="-x+x")
        w, y0, y1, z = W / 2 - 0.045, -0.810, -0.055, 0.015
        m.sheet(71, (-w, y0, z), (w, y0, z), (w, y1, z), (-w, y1, z))
        m.poly([(w, y0, 0.004), (-w, y0, 0.004), (-w, y1, 0.004), (w, y1, 0.004)], 0x4A3A2A, BOARD, 0.8)
        if not far:
            for x in (-1, 1):  # corner screws
                for y in (-0.030, -0.835):
                    screw(m, x * (W / 2 - 0.022), y, 0.0232)
    m.move()
    if far:
        return
    for x in (-1, 1):
        m.box((x * 0.18 - 0.030, H - 0.002, -0.020), (x * 0.18 + 0.030, H + 0.0035, 0.020), 0x7C7E7C, RUSTY, 0.6, bevel=0.001)
        m.tube([(x * 0.18 - 0.03, H + 0.004, 0), (x * 0.18 + 0.03, H + 0.004, 0)], 0.0045, 0x7C7E7C, 6, METAL, 0.5)
        m.tube([(x * 0.262, 0.52 - 0.055 * (1 - t * t), 0.112 * t) for t in (-1, -0.6, -0.2, 0.2, 0.6, 1)], 0.0024, 0x8A8C8A, 4, METAL, 0.5, caps=False)  # the chain that stops it


# name, builder, how far away the full model is drawn, how far the plain one, occlusion
REGISTRY = [
    ("Citylight", citylight, 45, 420, True),
    ("LampPanel", lamp_panel, 45, 420, True),
    ("DigitalCitylight", digital, 45, 420, True),
    ("GlazedColumn", column, 45, 420, True),
    ("PastedColumn", lambda m, far=False: pasted(m, 11, True, far), 45, 420, True),
    ("PastedColumnOld", lambda m, far=False: pasted(m, 29, False, far), 45, 420, True),
    ("Billboard", lambda m, far=False: board(m, 1, False, far), 48, 900, True),
    ("DoubleBillboard", lambda m, far=False: board(m, 2, False, far), 48, 900, True),
    ("LitBillboard", lambda m, far=False: board(m, 1, True, far), 48, 900, True),
    ("LitDoubleBillboard", lambda m, far=False: board(m, 2, True, far), 48, 900, True),
    ("Hoarding", lambda m, far=False: board(m, 1, True, far, True), 70, 900, False),
    ("Print", print_plane, 420, 420, False),
    ("Scooter", scooter, 28, 160, True),
    ("FallenScooter", lambda m, far=False: scooter(m, far, True), 28, 160, True),
    ("WheelieBin", wheelie, 20, 200, True),
    ("PavingWorks", works, 22, 260, True),
    ("Cone", cone, 25, 160, True),
    ("Skip", skip, 20, 300, True),
    ("ScaffoldBase", scaffold_base, 24, 700, False),
    ("Scaffold", lambda m, far=False: scaffold(m, False, far), 24, 700, False),
    ("ScaffoldBraced", lambda m, far=False: scaffold(m, True, far), 24, 700, False),
    ("ScaffoldNet", scaffold_net, 45, 700, False),
    ("Banner", banner, 700, 700, False),
    ("WallPainting", wall_painting, 700, 700, False),
    ("Toilet", toilet, 24, 260, True),
    ("DumpedFurniture", dumped, 16, 180, True),
    ("Kegs", kegs, 14, 140, True),
    ("Charger", charger, 18, 160, True),
    ("TemporarySign", temporary_sign, 30, 200, True),
    ("WaterBarrier", water_barrier, 20, 240, True),
    ("PubTable", lambda m, far=False: pavement_table(m, False, far), 12, 110, True),
    ("CafeTable", lambda m, far=False: pavement_table(m, True, far), 12, 110, True),
    ("ABoard", a_board, 22, 140, True),
]

import city, estate, fence, fuel, garage, garden, graves, planting, play, sports  # noqa: E402,E401  (they borrow the helpers above)

REGISTRY += [
    ("ShelterBay", city.shelter_bay, 22, 700, True),
    ("ShelterBayWorn", lambda m, far=False: city.shelter_bay(m, far, True), 22, 700, True),
    ("ShelterEnd", city.shelter_end, 22, 700, True),
    ("ShelterGlass", city.shelter_glass, 22, 420, False),
    ("ShelterGlassTagged", lambda m, far=False: city.shelter_glass(m, far, 1), 22, 420, False),
    ("ShelterRoofGlass", city.shelter_roof_glass, 22, 420, False),
    ("ShelterRoofLeaves", lambda m, far=False: city.shelter_roof_glass(m, far, True), 22, 420, False),
    ("ShelterBench", city.shelter_bench, 14, 260, True),
    ("ShelterTimes", city.shelter_times, 16, 200, True),
    ("ShelterBoard", city.shelter_board, 22, 260, False),
    ("ShelterCase", city.shelter_case, 30, 700, True),
    ("Cabinet", lambda m, far=False: city.cabinet(m, 0, far), 16, 260, True),
    ("CabinetSilver", lambda m, far=False: city.cabinet(m, 1, far), 16, 260, True),
    ("CabinetTelecom", lambda m, far=False: city.cabinet(m, 2, far), 16, 260, True),
    ("CabinetBlue", lambda m, far=False: city.cabinet(m, 3, far), 16, 260, True),
    ("ParkingMachine", city.parking_machine, 14, 260, True),
    ("PostBox", lambda m, far=False: city.post_box(m, False, far), 14, 200, True),
    ("WallPostBox", lambda m, far=False: city.post_box(m, True, far), 14, 200, True),
    ("CarpetFrame", estate.carpet_frame, 18, 260, True),
    ("CarpetFrameRug", lambda m, far=False: estate.carpet_frame(m, True, far), 18, 260, True),
    ("WashingLines", estate.washing_line, 18, 240, True),
    ("Laundry", lambda m, far=False: estate.washing_line(m, True, far), 20, 260, True),
    ("ConcreteTable", estate.ping_pong, 18, 260, True),
    ("Sandpit", estate.sandpit, 20, 300, True),
    ("ClimbingDome", estate.climber, 22, 300, True),
    ("Shed", lambda m, far=False: garden.shed(m, 0, far), 24, 1200, True),
    ("ShedGreen", lambda m, far=False: garden.shed(m, 1, far), 24, 1200, True),
    ("ShedGrey", lambda m, far=False: garden.shed(m, 2, far), 24, 1200, True),
    ("Greenhouse", garden.greenhouse, 22, 420, True),
    ("GreenhouseGlass", garden.greenhouse_glass, 22, 420, False),
    ("Trampoline", garden.trampoline, 22, 420, True),
    ("Pool", garden.pool, 22, 420, True),
    ("PoolWater", garden.pool_water, 22, 420, False),
    ("Woodpile", garden.woodpile, 20, 300, True),
    ("GardenBeds", garden.beds, 20, 300, True),
    ("FenceBrick", fence.bay_brick, 13, 170, True),
    ("FenceClinker", fence.bay_clinker, 13, 170, True),
    ("FenceSlim", fence.bay_slim, 13, 170, True),
    ("FenceBars", fence.bay_bars, 13, 170, True),
    ("FenceIron", fence.bay_iron, 13, 170, True),
    ("FenceStone", fence.bay_stone, 13, 170, True),
    ("FenceMesh", fence.bay_mesh, 13, 170, True),
    ("PostBrick", fence.post_brick, 13, 170, True),
    ("PostClinker", fence.post_clinker, 13, 170, True),
    ("PostSlim", fence.post_slim, 13, 170, True),
    ("PostBars", fence.post_bars, 13, 170, True),
    ("PostPlaster", fence.post_plaster, 13, 170, True),
    ("PostStone", fence.post_stone, 13, 170, True),
    ("PostTube", fence.post_tube, 13, 170, True),
    ("GateLaths", lambda m, far=False: fence.gate(m, "laths", fence.GATE, far), 13, 170, True),
    ("GateIron", lambda m, far=False: fence.gate(m, "iron", fence.GATE, far), 13, 170, True),
    ("WicketLaths", lambda m, far=False: fence.gate(m, "laths", fence.WICKET, far), 13, 170, True),
    ("WicketIron", lambda m, far=False: fence.gate(m, "iron", fence.WICKET, far), 13, 170, True),
    ("FenceFrame", fence.bay_frame, 13, 170, True),
    ("FenceBlock", fence.bay_block, 13, 170, True),
    ("PostFrame", fence.post_frame, 13, 170, True),
    ("PostBlock", fence.post_block, 13, 170, True),
    ("GateFrame", lambda m, far=False: fence.gate(m, "frame", fence.GATE, far), 13, 170, True),
    ("GatePlanks", lambda m, far=False: fence.gate(m, "planks", fence.GATE, far), 13, 170, True),
    ("WicketFrame", lambda m, far=False: fence.gate(m, "frame", fence.WICKET, far), 13, 170, True),
    ("WicketPlanks", lambda m, far=False: fence.gate(m, "planks", fence.WICKET, far), 13, 170, True),
    ("LetterBox", fence.letter_box, 13, 120, True),
    ("BedRoses", planting.bed_roses, 17, 260, True),
    ("BedSummer", planting.bed_summer, 17, 260, True),
    ("BedShade", planting.bed_shade, 17, 260, True),
    ("BedEvergreen", planting.bed_evergreen, 17, 260, True),
    ("Rockery", planting.rockery, 18, 260, True),
    ("Thuja", planting.thuja, 20, 420, True),
    ("Rhododendron", planting.rhododendron, 20, 420, True),
    ("Ivy", planting.ivy, 16, 260, False),
    ("ClimbingRose", planting.climbing_rose, 16, 260, False),
] + garage.REGISTRY + sports.REGISTRY + graves.REGISTRY + play.REGISTRY + fuel.REGISTRY + [
    # Other dirt for the panes of a shelter, so no tag hangs twice at one stop.
    ("ShelterGlassMarked", lambda m, far=False: city.shelter_glass(m, far, 2), 22, 420, False),
    ("ShelterGlassPapered", lambda m, far=False: city.shelter_glass(m, far, 3), 22, 420, False),
]
# Cards of leaves thin out by steps, however few they are.
PLANTED = {"BedRoses", "BedSummer", "BedShade", "BedEvergreen", "Rockery", "Thuja", "Rhododendron", "Ivy", "ClimbingRose"}
