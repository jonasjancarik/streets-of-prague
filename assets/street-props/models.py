"""The street props themselves. Each function fills a kit.Mesh; REGISTRY orders them for the game."""
import math, random
from kit import *

# Slots: 0-9 portrait posters lit from behind, 10-14 landscape, 15-19 landscape lit by its
# lamps, 20-39 small notices, 40-49 stickers, 50-59 a digital screen, 60-69 pasted portraits.
CASE, DARK, STEEL, ZINC, CONCRETE = 0x4A504E, 0x2A2D2D, 0x8D9292, 0x9DA3A3, 0x8B877E


def scribble(m, seed, place, w, h, colour=0x15161A):
    """A tag in marker or spray. `place(u, v)` gives the point and normal u right and v up of its middle."""
    r = random.Random(seed)
    a = [r.uniform(0.6, 1.0) for _ in range(4)]
    n = 34
    line = []
    for k in range(n + 1):
        t = k / n
        u = (t - 0.5) * w * 0.8 + 0.13 * w * a[0] * math.sin(t * math.tau * 3 + a[1] * 6)
        v = h * 0.42 * (a[2] * math.sin(t * math.tau * 3.5 + a[3] * 6) * 0.75 + 0.25 * math.cos(t * 23 * a[0]))
        line.append((u, v))
    line.append((line[-1][0] - w * 0.8, -h * 0.5))  # the underline, in one go
    for (u0, v0), (u1, v1) in zip(line, line[1:]):
        q = max(1e-6, math.hypot(u1 - u0, v1 - v0))
        k = 0.055 * h / q
        du, dv = -(v1 - v0) * k, (u1 - u0) * k
        ends = [place(u0 - du, v0 - dv), place(u1 - du, v1 - dv), place(u1 + du, v1 + dv), place(u0 + du, v0 + dv)]
        normal = ends[0][1]
        p = [np.asarray(e[0], float) for e in ends]
        if np.dot(np.cross(p[1] - p[0], p[2] - p[0]), normal) < 0:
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
    """A 240-litre household bin. TINT takes its colour from the instance."""
    b, t, H = (0.225, 0.25), (0.285, 0.34), 0.99
    corner = lambda k, x, z: [(-x, k, -z), (-x, k, z), (x, k, z), (x, k, -z)]
    lo, hi = corner(0.05, *b), corner(H, *t)
    for i in range(4):
        j = (i + 1) % 4
        m.poly([lo[i], lo[j], hi[j], hi[i]], 0xFFFFFF, TINT, 0.6)
    m.poly(lo[::-1], 0x777777, TINT, 0.7)
    m.box((-0.3, H - 0.055, -0.355), (0.3, H, 0.355), 0xE8E8E8, TINT, 0.6, bevel=0 if far else 0.012)
    lid = [(-0.36, H + 0.045), (-0.2, H + 0.085), (0.1, H + 0.085), (0.32, H + 0.05), (0.385, H - 0.02)]
    for (z0, y0), (z1, y1) in zip(lid, lid[1:]):
        m.poly([(-0.305, y0, z0), (-0.305, y1, z1), (0.305, y1, z1), (0.305, y0, z0)], 0xFFFFFF, TINT, 0.5)
    for s in (-1, 1):
        q = [(s * 0.305, y, z) for z, y in lid] + [(s * 0.305, H - 0.01, -0.36)]
        m.poly(q if s < 0 else q[::-1], 0xE0E0E0, TINT, 0.55)
    if far:
        m.box((-0.27, 0, -0.34), (0.27, 0.2, -0.2), 0x17191A)
        return
    m.box((-0.25, 0.3, 0.262), (0.25, 0.33, 0.29), 0xDDDDDD, TINT, 0.6, bevel=0.008)
    for x in (-0.13, 0.13):  # moulded ribs
        m.poly([(x - 0.012, 0.36, 0.292), (x + 0.012, 0.36, 0.292), (x + 0.012, 0.9, 0.342), (x - 0.012, 0.9, 0.342)], 0xC8C8C8, TINT, 0.6)
    m.tube([(-0.24, H + 0.0, -0.36), (-0.24, H + 0.03, -0.42), (0.24, H + 0.03, -0.42), (0.24, H + 0.0, -0.36)], 0.016, 0xD0D0D0, 7, TINT, 0.6)
    m.tube([(-0.29, 0.1, -0.24), (0.29, 0.1, -0.24)], 0.012, 0x777B7B, 6)
    for s in (-1, 1):
        at = m.at
        m.at = (rot("z", math.pi / 2), np.array((s * 0.272, 0.1, -0.24)))
        m.lathe([(0, -0.026), (0.088, -0.026), (0.1, -0.016), (0.1, 0.016), (0.088, 0.026), (0, 0.026)], 0x17191A, 16, PLASTIC, 0.8, sharp=0.9)
        m.at = at
    m.poly([(-0.06, 0.70, 0.3315), (0.06, 0.70, 0.3315), (0.06, 0.77, 0.338), (-0.06, 0.77, 0.338)], 0xE9E6DC, PAPER, 0.7)


def barrier(m, x, z, turn, width=1.5, lamp=True, far=False):
    """A roadworks fence: a striped board over a plain one on two rubber feet."""
    base, off = rot("y", turn), np.array((x, 0, z))
    m.at = (base, off)
    w = width / 2
    for y0, y1, mat, c in ((0.82, 1.07, STRIPE, 0xFFFFFF), (0.22, 0.34, STRIPE, 0xFFFFFF)):
        m.box((-w, y0, -0.012), (w, y1, 0.012), c, mat, 0.6)
    if far:
        return m.move()
    for s in (-1, 1):
        q = s * (w - 0.16)
        m.box((q - 0.02, 0.05, -0.034), (q + 0.02, 1.02, -0.013), ZINC, METAL, 0.4)
        m.box((q - 0.1, 0, -0.38), (q + 0.1, 0.075, 0.38), 0x1F2122, PLASTIC, 0.9, bevel=0.012)
    if lamp:
        q = w - 0.16
        m.box((q - 0.055, 1.07, -0.045), (q + 0.055, 1.12, 0.045), 0x2A2D2E, PLASTIC, 0.6)
        m.at = (base @ rot("x", math.pi / 2), base @ np.array((q, 1.21, 0)) + off)
        m.lathe([(0, -0.04), (0.075, -0.035), (0.09, -0.02), (0.09, 0.02), (0.075, 0.035), (0, 0.04)], 0xFF9A1F, 14, LAMP, 0.7, sharp=0.9)
    m.move()


def works(m, far=False):
    """A hole in the pavement: sand bed, heap of setts, tools, and a fence round it."""
    r = random.Random(5)
    for x, z, a, w in ((0, 1.12, 0.03, 2.9), (0.05, -1.12, math.pi - 0.02, 2.9), (1.62, 0, math.pi / 2 + 0.05, 1.7), (-1.62, 0.04, -math.pi / 2, 1.7)):
        barrier(m, x, z, a, w, lamp=abs(x) < 1, far=far)
    sand = 0xA68A5F
    n = 8 if far else 20
    prof = [(0.72, 0.035), (0.62, 0.09), (0.42, 0.25), (0.2, 0.42), (0.0, 0.47)]
    ring = lambda k, i: ((-0.78 + prof[i][0] * (1 + 0.12 * math.sin(3 * k * math.tau / n + i)) * math.cos(math.tau * k / n)), prof[i][1] * (1 + 0.1 * math.sin(2 * k * math.tau / n + 2 * i)), -0.22 - prof[i][0] * (0.9 + 0.1 * math.cos(5 * k * math.tau / n)) * math.sin(math.tau * k / n))
    for i in range(len(prof) - 1):
        for k in range(n):
            m.poly([ring(k, i), ring(k + 1, i), ring(k + 1, i + 1), ring(k, i + 1)], sand, STONE, 1.0)
    m.poly([(-1.4, 0.034, 0.85), (1.35, 0.034, 0.9), (1.4, 0.034, -0.9), (-1.45, 0.034, -0.85)], 0x8B7552, STONE, 1.0)
    stones = [0x8D8F90, 0x6D7277, 0xA9A6A0, 0x595E63]
    if far:
        m.box((0.3, 0.03, -0.6), (1.05, 0.28, 0.2), 0x83868A, STONE, 0.9)
        return
    for _ in range(95):  # the heap of lifted setts
        a, d = r.uniform(0, math.tau), abs(r.gauss(0, 0.3))
        y = max(0.035, 0.36 * (1 - d / 0.62) + r.uniform(-0.03, 0.03))
        if d > 0.75:
            y = 0.035
        s = r.uniform(0.045, 0.055)
        m.move((0.66 + d * math.cos(a), y + s * 0.6, -0.25 + d * 0.9 * math.sin(a)), rot("y", r.uniform(0, 6)) @ rot("x", r.uniform(-0.6, 0.6)) @ rot("z", r.uniform(-0.6, 0.6)))
        m.box((-s, -s, -s), (s, s, s), r.choice(stones), STONE, 0.9)
    m.move()
    for i in range(9):  # a corner already relaid
        for j in range(4):
            x, z = -1.3 + i * 0.112 + (j % 2) * 0.05, 0.42 + j * 0.112
            m.box((x, 0.03, z), (x + 0.1, 0.075 + r.uniform(0, 0.008), z + 0.1), r.choice(stones), STONE, 0.9, skip="-y")
    # A shovel left standing in the sand, a rubber mallet and a bucket.
    m.tube([(-0.72, 0.36, -0.2), (-0.5, 1.28, -0.02)], 0.017, 0xB08A55, 8, WOOD, 0.5)
    m.move((-0.72, 0.36, -0.2), rot("z", -0.23) @ rot("x", 0.19))
    m.box((-0.12, -0.2, -0.006), (0.12, 0.06, 0.006), 0x5B6063, METAL, 0.45, bevel=0.004)
    m.move((0.05, 0.034, 0.55))
    m.lathe([(0.115, 0), (0.15, 0.27), (0.158, 0.275), (0.15, 0.285), (0.14, 0.27), (0.108, 0.02), (0, 0.02)], 0x23282B, 18, PLASTIC, 0.6)
    m.move((-0.15, 0.06, 0.2), rot("y", 0.7))
    m.box((-0.03, 0, -0.06), (0.03, 0.055, 0.06), 0x15181A, PLASTIC, 0.8, bevel=0.008)
    m.tube([(0, 0.028, 0.05), (0, 0.028, 0.36)], 0.013, 0xB08A55, 6, WOOD, 0.2)
    m.move()


def cone(m, far=False):
    m.box((-0.19, 0, -0.19), (0.19, 0.035, 0.19), 0x1E2021, PLASTIC, 0.8, bevel=0 if far else 0.01)
    m.lathe([(0.135, 0.035), (0.107, 0.17), (0.083, 0.28), (0.062, 0.38), (0.042, 0.47), (0.03, 0.52), (0.0, 0.52)], [0xE4491A, 0xF2F0EA, 0xE4491A, 0xF2F0EA, 0xE4491A, 0xC23B12], 6 if far else 20, PLASTIC, 0.5)


def skip(m, far=False):
    """A builders' skip: dented sheet steel in the hirer's colour, full of plaster, brick and boards."""
    r, c = random.Random(3), 0xFFFFFF  # tinted by the shader, one of five firms
    A, B, inner = [(-1.05, 0.12), (1.05, 0.12), (1.7, 1.12), (-1.7, 1.12)], 0.86, 0x6B5748
    nx, ny = (1, 1) if far else (30, 9)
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
            rows.append([(s * u * half, 0.12 + v, s * (B + dent(u, v) * (0 < i < ny))) for u in (j / nx * 2 - 1 for j in range(nx + 1))])
        m.grid(rows, c, RUSTY, dirty, sharp=1.0)
        q = [(x * 0.985, y, s * (B - 0.075)) for x, y in A]
        m.poly(q[::-1] if s > 0 else q, inner, RUSTY, 0.95)
        n = 1 if far else 9
        rows = [[(s * (1.05 + 0.65 * i / ny + 0.6 * dent(s * 0.7 + z, i / ny) * (0 < i < ny)), 0.12 + i / ny, -s * z * B) for z in (j / n * 2 - 1 for j in range(n + 1))] for i in range(ny + 1)]
        m.grid(rows, c, RUSTY, lambda i, j: dirty(i, j * nx / n), sharp=1.0)
        q = [(s * 0.98, 0.12, B), (s * 0.98, 0.12, -B), (s * 1.63, 1.12, -B), (s * 1.63, 1.12, B)]
        m.poly(q if s > 0 else q[::-1], inner, RUSTY, 0.95)
    n = 6 if far else 24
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
        m.loft(rows, colour, STONE, 0.9, 0.6)
        if r.random() < 0.6:
            q = [ring((r.uniform(-0.01, 0.01), 0.031 + y, -0.1 * long), (0, 0, 1), (1, 0, 0), long * 0.6 * f, 0.10 * f, 9, 2.4) for y, f in ((0, 1.05), (0.006, 0.9), (0.010, 0.5))]
            m.loft(q, 0xA8A196, STONE, 0.95, 0.9)

    def lay(x, z, sink, tilt=0.6):
        m.move((x, high(x, z) + sink, z), rot("y", r.uniform(0, 6)) @ rot("x", r.uniform(-tilt, tilt)) @ rot("z", r.uniform(-tilt, tilt)))

    for _ in range(60):
        x, z = r.uniform(-1.27, 1.27), r.uniform(-0.68, 0.68)
        lay(x, z, 0.008)
        if r.random() < 0.55:
            brick(r.choice([0x8A4B36, 0x99583F, 0x76432F, 0xA4715A]))
        else:
            lump(r.uniform(0.08, 0.17), r.choice([0xB3AA9C, 0xA39C90, 0xBDB6A9, 0x8C877F]))
    for _ in range(170):  # crumbs and chips between them, half buried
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
        m.box((x - 0.03, y0, z - 0.03), (x + 0.03, y1, z + 0.03), colour, METAL, 0.45, skip="-y+y")
    else:
        m.tube([(x, y0, z), (x, y1, z)], 0.025, colour, 7, METAL, 0.45, caps=False)


def scaffold(m, braced, far=False):
    """One bay and one lift of a frame scaffold: 2.5 m wide, 2 m high, the wall at z = 0."""
    a, b = 0.36, 1.1
    for x in (-1.25, 1.25):
        for z in (a, b):
            post(m, x, z, 0, 2.0, far)
        if not far:
            for y in (1.62, 1.92):
                m.tube([(x, y, a), (x, y, b)], 0.02, TUBE, 5, METAL, 0.45, caps=False)
    for y in (0.5, 1.0):
        if far:
            m.box((-1.25, y - 0.02, b - 0.02), (1.25, y + 0.02, b + 0.02), TUBE, METAL, 0.45, skip="-x+x")
        else:
            m.tube([(-1.25, y, b + 0.03), (1.25, y, b + 0.03)], 0.02, TUBE, 6, METAL, 0.45, caps=False)
    m.box((-1.25, 0.0, b - 0.045), (1.25, 0.15, b - 0.015), PLANK, WOOD, 0.8, skip="" if far else "-y")
    if far:
        m.box((-1.25, 1.95, a), (1.25, 2.0, b), PLANK, WOOD, 0.8)
    else:
        for k in range(3):  # the deck of three boards, with hooks over the frame
            z = a + 0.02 + 0.235 * k
            m.box((-1.24, 1.95, z), (1.24, 1.995, z + 0.225), [0xA08560, 0x957A56, 0xAB916C][k], WOOD, 0.8)
    if braced and not far:
        m.tube([(-1.22, 0.05, b + 0.05), (1.22, 1.95, b + 0.05)], 0.02, TUBE, 6, METAL, 0.45)
        for x in (-0.18, 0.18):  # a ladder up to the next deck
            m.box((0.55 + x - 0.018, 0.02, 0.7), (0.55 + x + 0.018, 2.1, 0.735), 0xC4C9C8, METAL, 0.4)
        for k in range(7):
            m.box((0.38, 0.18 + 0.28 * k, 0.705), (0.72, 0.21 + 0.28 * k, 0.73), 0xC4C9C8, METAL, 0.4)


def scaffold_base(m, far=False):
    """The lowest lift: a boarded canopy that people walk under, 2.5 m to the first deck."""
    a, b, c = 0.36, 1.1, 1.72
    for x in (-1.25, 1.25):
        for z, top in ((a, 2.5), (b, 2.5), (c, 2.95)):
            post(m, x, z, 0, top, far)
            if not far:
                m.box((x - 0.15, 0, z - 0.11), (x + 0.15, 0.045, z + 0.11), PLANK, WOOD, 0.8)
                m.box((x - 0.075, 0.045, z - 0.075), (x + 0.075, 0.053, z + 0.075), TUBE, METAL, 0.4)
        for y0, y1, colour in ((0.3, 0.65, 0xC5281F), (0.65, 1.0, 0xF0EEE8), (1.0, 1.35, 0xC5281F), (1.35, 1.7, 0xF0EEE8)):
            m.box((x - 0.038, y0, c - 0.038), (x + 0.038, y1, c + 0.038), colour, PLASTIC, 0.6, skip="-y+y" if y1 < 1.7 else "-y")
        if not far:
            for y in (2.1, 2.42):
                m.tube([(x, y, a), (x, y, c)], 0.02, TUBE, 5, METAL, 0.45, caps=False)
    # The canopy, tipped up over the pavement, and its fascia.
    n = 1 if far else 6
    lo, hi = np.array((0, 2.44, a)), np.array((0, 2.82, c + 0.16))
    for k in range(n):
        p, q = lo + (hi - lo) * k / n, lo + (hi - lo) * (k + 0.96) / n
        w = 1.25
        top = [(-w, p[1] + 0.03, p[2]), (-w, q[1] + 0.03, q[2]), (w, q[1] + 0.03, q[2]), (w, p[1] + 0.03, p[2])]
        colour = [0xA08560, 0x8F7552, 0xAC9370, 0x9A805C][k % 4]
        m.poly(top, colour, WOOD, 0.8)
        m.poly([(x, y - 0.03, z) for x, y, z in top][::-1], colour, WOOD, 0.8)
    m.box((-1.25, 2.72, c + 0.15), (1.25, 3.02, c + 0.18), 0x8A7150, WOOD, 0.8)
    m.box((-1.25, 2.45, b - 0.02), (1.25, 2.5, b + 0.02), TUBE, METAL, 0.45)
    if not far:
        m.move((0, 2.36, 1.0))  # a bulkhead lamp under the boards
        m.box((-0.11, 0, -0.05), (0.11, 0.07, 0.05), 0x2A2D2E, PLASTIC, 0.6)
        m.box((-0.09, -0.03, -0.035), (0.09, 0, 0.035), 0xFFE2B0, LAMP, 1.0)
        m.move()


def scaffold_net(m, far=False):
    """Debris netting laced to one bay and lift, slack between the ties."""
    n, k = (2, 2) if far else (10, 8)
    z = lambda x, y: 1.17 + 0.05 * math.sin(math.pi * (x / 2.5 + 0.5)) * math.sin(math.pi * y / 2) + 0.018 * math.sin(x * 9 + 2.2 * y) * math.sin(math.pi * y / 2)
    P = lambda i, j: ((i / n - 0.5) * 2.5, j / k * 2.0)
    N = lambda x, y: (-(z(x + 0.01, y) - z(x - 0.01, y)) / 0.02, -(z(x, y + 0.01) - z(x, y - 0.01)) / 0.02, 1)
    for i in range(n):
        for j in range(k):
            q = [P(i, j), P(i + 1, j), P(i + 1, j + 1), P(i, j + 1)]
            m.poly([(x, y, z(x, y)) for x, y in q], 0xFFFFFF, NET, 0.9, normals=[N(x, y) for x, y in q])
            m.poly([(x, y, z(x, y) - 0.004) for x, y in q][::-1], 0x9A9A9A, NET, 0.9, normals=[tuple(-v for v in N(x, y)) for x, y in q][::-1])


def banner(m, far=False):
    """A landscape print of unit size, for sheets hung on scaffolds and gables."""
    m.sheet(10, (-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0))


def wall_painting(m, far=False):
    """An old painted advert of unit size, laid on a gable."""
    m.sheet(70, (-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0))


def toilet(m, far=False):
    """A builders' portable toilet, blue with a pale roof."""
    blue, pale, w, H = 0x1F5E9C, 0xDDE3E2, 0.55, 2.12
    m.box((-w - 0.03, 0.04, -w - 0.03), (w + 0.03, 0.16, w + 0.03), 0x2B3034, PLASTIC, 0.8)
    m.box((-w, 0.16, -w), (w, H, w), blue, PLASTIC, 0.55, bevel=0 if far else 0.03)
    roof = [(w + 0.02, H - 0.02), (w + 0.02, H + 0.05), (w - 0.14, H + 0.2)]
    for (a, y0), (b, y1) in zip(roof, roof[1:]):
        for k in range(4):
            m.move(turn=rot("y", math.pi / 2 * k))
            m.poly([(-a, y0, a), (a, y0, a), (b, y1, b), (-b, y1, b)], pale, PLASTIC, 0.5)
    m.move()
    a, y = roof[-1]
    m.poly([(-a, y, a), (a, y, a), (a, y, -a), (-a, y, -a)], pale, PLASTIC, 0.5)
    if far:
        m.box((-0.36, 0.2, w), (0.36, 2.0, w + 0.012), pale, PLASTIC, 0.5)
        return
    for x in (-0.4, 0.4):
        m.box((x - 0.035, 0.18, w), (x + 0.035, 2.06, w + 0.02), blue, PLASTIC, 0.5, bevel=0.006)
    m.box((-0.36, 0.2, w + 0.001), (0.36, 2.02, w + 0.018), pale, PLASTIC, 0.5, bevel=0.006)
    for y0, y1 in ((0.32, 0.88), (1.02, 1.72)):
        m.box((-0.27, y0, w + 0.018), (0.27, y1, w + 0.026), 0xC9D0CF, PLASTIC, 0.6, bevel=0.004)
    m.box((0.24, 1.0, w + 0.018), (0.33, 1.12, w + 0.04), 0x24282B, PLASTIC, 0.5, bevel=0.005)
    m.box((0.262, 1.085, w + 0.04), (0.308, 1.105, w + 0.0415), 0x2F9B4C)
    for s in (-1, 1):  # vents and ribs down the sides
        for k in range(7):
            m.box((s * w, 1.78 + 0.03 * k, -0.3), (s * (w + 0.008), 1.795 + 0.03 * k, 0.3), 0x12395F, PLASTIC, 0.7)
        for z in (-0.3, 0, 0.3):
            m.box((s * w, 0.25, z - 0.04), (s * (w + 0.015), 1.7, z + 0.04), 0x24679F, PLASTIC, 0.55, bevel=0.006)
    m.tube([(0.4, H, -0.4), (0.4, H + 0.36, -0.4)], 0.045, 0x2B3034, 10, PLASTIC, 0.7)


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
    m.move((0.96, 0.054, -0.02), rot("y", 0.10) @ rot("z", 0.195))  # a chipboard shelf against the arm, one board gone
    for x0, y0, x1, y1 in ((-0.28, 0, -0.262, 1.5), (0.262, 0, 0.28, 1.5), (-0.262, 0.02, 0.262, 0.038), (-0.262, 0.5, 0.262, 0.518), (-0.262, 1.482, 0.262, 1.5)):
        m.box((x0, y0, -0.13), (x1, y1, 0.13), 0xA58B66, WOOD, 0.5 if x1 - x0 < 0.1 else 0.8, bevel=0 if far else 0.0015)
        if not far and x1 - x0 > 0.1:
            m.box((x0, y0 + 0.002, 0.1301), (x1, y1 - 0.002, 0.1306), 0xC9B48C, PLASTIC, 0.5)  # peeling edge strip
    m.box((-0.28, 0, -0.134), (0.28, 1.5, -0.13), 0x8C7758, PAPER, 0.8)
    for x, y, z, a, k in ((0.45, 0, 0.62, 0.4, 0.2), (0.05, 0, 0.72, -0.2, 0.17), (0.4, 0.325, 0.6, 0.9, 0.15)):
        m.move((x, y, z), rot("y", a))
        tone, H, D = r.choice([0xA58A68, 0xB0967A, 0x978061]), k * 1.6, k * 0.75
        if far:
            m.box((-k, 0, -D), (k, H, D), tone, PAPER, 0.9)
            continue
        sag = lambda q, t: q * (1 + 0.035 * math.sin(math.pi * t))
        m.loft([[(x * sag(k, t), H * t, z * sag(D, t)) for x, z in ((-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1), (1, 0), (1, -1), (0, -1))] for t in (0, 0.3, 0.6, 1)], tone, PAPER, 0.9, 0.6, caps=False)
        m.poly([(-k * 0.97, H * 0.93, D * 0.97), (k * 0.97, H * 0.93, D * 0.97), (k * 0.97, H * 0.93, -D * 0.97), (-k * 0.97, H * 0.93, -D * 0.97)], 0x5E4630, PAPER, 0.9)
        for s, t in ((1, 0.5), (-1, 0.9)):  # flaps standing open
            q = [(-k, H, s * D), (k, H, s * D), (k * 0.99, H + D * 0.8 * math.sin(t), s * (D + D * 0.8 * math.cos(t))), (-k * 0.99, H + D * 0.8 * math.sin(t), s * (D + D * 0.8 * math.cos(t)))]
            m.poly(q, tone, PAPER, 0.9)
            m.poly(q[::-1], 0x8F6D48, PAPER, 0.9)
        for s in (1, -1):
            m.poly([(-0.025 * s, 0, s * (D * 1.036 + 0.002)), (0.025 * s, 0, s * (D * 1.036 + 0.002)), (0.025 * s, H * 0.6, s * (D * 1.036 + 0.002)), (-0.025 * s, H * 0.6, s * (D * 1.036 + 0.002))], 0xC2A878, PLASTIC, 0.35)
    m.move()


def kegs(m, far=False):
    """Empties outside a pub: steel kegs and a stack of plastic beer crates."""
    r = random.Random(2)
    n = 8 if far else 16
    spots = [(-0.55, 0, 0.0), (-0.14, 0, 0.05), (-0.56, 0, 0.41), (-0.36, 0.585, 0.14)]
    for x, y, z in spots:
        m.move((x, y, z), rot("y", r.uniform(0, 6)))
        body = [(0.17, 0.0), (0.19, 0.012), (0.19, 0.05), (0.172, 0.065), (0.19, 0.09), (0.193, 0.19), (0.198, 0.2), (0.193, 0.21), (0.193, 0.37), (0.198, 0.38), (0.193, 0.39), (0.19, 0.49), (0.172, 0.515), (0.19, 0.53), (0.19, 0.575), (0.18, 0.585), (0.172, 0.575), (0.165, 0.52), (0.03, 0.535), (0.03, 0.56), (0, 0.56)]
        m.lathe(body if not far else [(0.19, 0), (0.193, 0.58), (0, 0.53)], 0xA9AEAE, n, METAL, 0.3, sharp=0.35)
        if not far:
            m.lathe([(0.1935, 0.24), (0.1935, 0.34)], 0x1C5B34, n, PAINT, 0.4)
    for k in range(4):
        m.move((0.4 + r.uniform(-0.01, 0.01), 0.27 * k, 0.05 + r.uniform(-0.012, 0.012)), rot("y", r.uniform(-0.05, 0.05)))
        c = [0x1C6B3C, 0x1C6B3C, 0xA3231E, 0x1C6B3C][k]
        if far:
            m.box((-0.2, 0, -0.15), (0.2, 0.265, 0.15), c, PLASTIC, 0.6)
            continue
        m.box((-0.2, 0, -0.15), (0.2, 0.025, 0.15), c, PLASTIC, 0.6)
        for s in (-1, 1):
            for y0, y1 in ((0.02, 0.15), (0.225, 0.265)):
                m.box((-0.2, y0, s * 0.15), (0.2, y1, s * 0.138), c, PLASTIC, 0.6)
                m.box((s * 0.2, y0, -0.15), (s * 0.188, y1, 0.15), c, PLASTIC, 0.6)
            for x in (-0.19, 0, 0.19):
                m.box((x - 0.012, 0.15, s * 0.149), (x + 0.012, 0.225, s * 0.139), c, PLASTIC, 0.6)
            m.box((s * 0.199, 0.15, -0.149), (s * 0.189, 0.225, -0.09), c, PLASTIC, 0.6)
            m.box((s * 0.199, 0.15, 0.09), (s * 0.189, 0.225, 0.149), c, PLASTIC, 0.6)
        if k == 3 or r.random() < 0.5:
            for i in range(5):
                for j in range(4):
                    if k > 1 and r.random() < 0.6:
                        x, z = -0.15 + 0.075 * i, -0.108 + 0.072 * j
                        at = m.at
                        m.at = (at[0], at[1] + at[0] @ np.array((x, 0.03, z)))
                        m.lathe([(0.029, 0.1), (0.029, 0.14), (0.013, 0.2), (0, 0.235)], 0x3B2412, 6, GLASS, 0.15)
                        m.at = at
    m.move()


def charger(m, far=False):
    """A kerbside charging post for electric cars, with its cable hung up."""
    m.box((-0.2, 0, -0.14), (0.2, 0.06, 0.14), CONCRETE, STONE, 0.9)
    m.box((-0.17, 0.06, -0.11), (0.17, 1.52, 0.11), 0xE4E7E5, PAINT, 0.4, bevel=0 if far else 0.02)
    m.box((-0.171, 1.32, -0.111), (0.171, 1.44, 0.111), 0x1B8A6B, PAINT, 0.4)
    if far:
        return
    for s in (0, math.pi):
        m.move(turn=rot("y", s))
        m.box((-0.12, 1.06, 0.109), (0.12, 1.24, 0.113), 0x0D1113, GLASS, 0.1)
        m.box((-0.08, 1.12, 0.1125), (0.05, 1.18, 0.1135), 0x5BE0B0, LAMP, 0.8)
        m.box((-0.06, 0.8, 0.109), (0.06, 0.96, 0.135), 0x1D2123, PLASTIC, 0.6, bevel=0.01)
        m.poly([(-0.05, 1.355, 0.1125), (0.0, 1.355, 0.1125), (0.055, 1.405, 0.1125), (0.0, 1.405, 0.1125)], 0xFFFFFF)
    m.move()
    loop = [(0.0, 0.88, 0.14), (0.02, 0.8, 0.2), (0.1, 0.5, 0.2), (0.2, 0.28, 0.15), (0.26, 0.35, 0.08), (0.24, 0.62, 0.05), (0.21, 0.86, 0.03), (0.175, 0.92, 0.02)]
    m.tube(loop, 0.014, 0x17191A, 7, PLASTIC, 0.7)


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
        m.text("středa 7. 10.", 0.076, (0, 1.745, z + 0.002))
        m.text("8–14 h", 0.076, (0, 1.65, z + 0.002))
        for q in (1.7, 1.87, 2.2, 2.5):
            m.box((-0.045, q - 0.015, -0.03), (0.045, q + 0.015, 0.03), 0x7E8484, METAL, 0.5)
    m.move()


def water_barrier(m, far=False):
    """Three plastic barriers filled with water, red and white by turns, one knocked askew."""
    for k, (x, z, a, c) in enumerate(((-1.03, 0.0, 0.02, 0xC4261D), (0.0, 0.03, -0.03, 0xE9E7E0), (1.02, -0.05, 0.13, 0xC4261D))):
        m.move((x, 0, z), rot("y", a))
        prof = [(0.21, 0), (0.21, 0.13), (0.1, 0.3), (0.075, 0.74), (0.06, 0.78)]
        for (d0, y0), (d1, y1) in zip(prof, prof[1:]):
            for s in (-1, 1):
                q = [(-0.5 * s, y0, d0 * s), (0.5 * s, y0, d0 * s), (0.5 * s, y1, d1 * s), (-0.5 * s, y1, d1 * s)]
                m.poly(q, c, PLASTIC, 0.55)
        for s in (-1, 1):
            q = [(0.5 * s, y, -d * s) for d, y in prof[::-1]]
            r = [(0.5 * s, y, d * s) for d, y in prof]
            m.poly((r + q)[::-1], c, PLASTIC, 0.55)
        m.poly([(-0.5, 0.78, 0.06), (0.5, 0.78, 0.06), (0.5, 0.78, -0.06), (-0.5, 0.78, -0.06)], c, PLASTIC, 0.55)
        if far:
            continue
        for s in (-1, 1):  # forklift slots and moulded panels
            for px in (-0.25, 0.25):
                m.box((px - 0.09, 0.0, s * 0.2115), (px + 0.09, 0.07, s * 0.205), 0x141414, PLASTIC, 0.9)
                m.box((px - 0.18, 0.4, s * 0.093), (px + 0.18, 0.66, s * 0.082), c, PLASTIC, 0.6, bevel=0.004)
        m.lathe([(0.045, 0.78), (0.045, 0.8), (0, 0.8)], 0x1A1A1A, 14, PLASTIC, 0.6)
    m.move()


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
    ("WheelieBin", wheelie, 30, 200, True),
    ("PavingWorks", works, 40, 260, True),
    ("Cone", cone, 25, 160, True),
    ("Skip", skip, 26, 300, True),
    ("ScaffoldBase", scaffold_base, 45, 700, False),
    ("Scaffold", lambda m, far=False: scaffold(m, False, far), 40, 700, False),
    ("ScaffoldBraced", lambda m, far=False: scaffold(m, True, far), 40, 700, False),
    ("ScaffoldNet", scaffold_net, 45, 700, False),
    ("Banner", banner, 700, 700, False),
    ("WallPainting", wall_painting, 700, 700, False),
    ("Toilet", toilet, 35, 260, True),
    ("DumpedFurniture", dumped, 20, 180, True),
    ("Kegs", kegs, 25, 140, True),
    ("Charger", charger, 28, 160, True),
    ("TemporarySign", temporary_sign, 30, 200, True),
    ("WaterBarrier", water_barrier, 30, 240, True),
]
