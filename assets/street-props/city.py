"""Second set of street props: the tram and bus shelter in modules, switch cabinets, parking
machine, post boxes, and what hangs on lamp posts and stands in courtyards.

Detail slots 72-87 are the cells of assets/street-ads/details.py; `cut` names a part of one
in its own pixels.
"""
import math, random
import kit
from kit import *

FRAME, FRAME_LIGHT, INNER = 0x4F453A, 0x655A4C, 0x383129  # bronze anodising
PERFORATED = 0x828786


def cut(m, slot, box, a, b, c, d, colour=0xFFFFFF):
    x, y, w, h = box
    m.sheet(slot, a, b, c, d, colour, crop=(x / 512, y / 512, (x + w) / 512, (y + h) / 512))


def plate(m, slot, box, place, w, tilt=0.0, colour=0xE9E9E4):
    """A flat print of width w on a face, at the shape of its cut."""
    h = w * box[3] / box[2]
    c, s = math.cos(tilt), math.sin(tilt)
    cut(m, slot, box, *(place(c * u - s * v, s * u + c * v)[0] for u, v in ((-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2))), colour)


# --- The stop shelter. A bay is 1.5 m of it, its left post included; the last one gets a
# ShelterEnd. z = 0 is the middle of its depth, 1.8 m here and scaled to the real one; the
# roof runs from -0.9 at the back to 1.3 over the kerb.
BAY, BACK, FRONT, POST_Z = 1.5, -0.9, 1.3, -0.78


def roof_y(z):
    """Top of the ribs: the glass falls towards the gutter at the back."""
    return 2.555 + 0.105 * (z - BACK) / (FRONT - BACK)


def bolt(m, p, axis="y", r=0.011, h=0.008, colour=0x9A9890):
    t = {"y": np.eye(3), "z": rot("x", math.pi / 2), "-z": rot("x", -math.pi / 2), "x": rot("z", -math.pi / 2), "-x": rot("z", math.pi / 2)}[axis]
    r0, o0 = m.at
    m.at = (r0 @ t, r0 @ np.asarray(p, float) + o0)
    m.lathe([(r, 0), (r, h * 0.7), (r * 0.8, h), (0, h)], colour, 6, METAL, 0.35, sharp=0.2)
    m.at = (r0, o0)


def shelter_frame(m, x, far):
    """A post with its foot, and the rib it carries."""
    z = POST_Z
    if far:
        m.box((x - 0.035, 0, z - 0.05), (x + 0.035, 2.56, z + 0.05), FRAME, METAL, 0.45, skip="-y+y")
        m.loft([[(x - 0.022, roof_y(q) - h, q), (x + 0.022, roof_y(q) - h, q), (x + 0.022, roof_y(q), q), (x - 0.022, roof_y(q), q)] for q, h in ((BACK, 0.10), (FRONT, 0.05))], FRAME, METAL, 0.45)
        return
    m.box((x - 0.085, 0.0, z - 0.095), (x + 0.085, 0.012, z + 0.095), 0x6B6253, RUSTY, 0.66, bevel=0.002)
    for a in (-0.062, 0.062):
        for b in (-0.072, 0.072):
            bolt(m, (x + a, 0.012, z + b), r=0.010, h=0.016, colour=0x7F776A)
    m.box((x - 0.035, 0.012, z - 0.05), (x + 0.035, 2.52, z + 0.05), FRAME, METAL, 0.42, bevel=0.007)
    for s in (-1, 1):  # the groove along each side of the extrusion that takes the clamps
        a, b = x + s * 0.0352, x + s * 0.0354
        q = [(a, 0.10, z - 0.006), (a, 0.10, z + 0.006), (b, 2.42, z + 0.006), (b, 2.42, z - 0.006)]
        m.poly(q[::-1] if s > 0 else q, 0x0C0A08, PLASTIC, 0.9)
    # The rib is cut from plate: deep over the post, slender at the kerb, a flange on top.
    qs = [BACK + (FRONT - BACK) * k / 10 for k in range(11)]
    deep = lambda q: 0.055 + 0.085 * math.exp(-((q - z) / 0.62) ** 2)
    m.loft([[(x - 0.006, roof_y(q) - deep(q), q), (x + 0.006, roof_y(q) - deep(q), q), (x + 0.006, roof_y(q) - 0.010, q), (x - 0.006, roof_y(q) - 0.010, q)] for q in qs], FRAME, METAL, 0.42)
    for lift in (0.0, None):
        m.loft([[(x - 0.027, (roof_y(q) - 0.010 if lift is not None else roof_y(q) - deep(q)) - 0.0, q), (x + 0.027, roof_y(q) - 0.010 if lift is not None else roof_y(q) - deep(q), q),
            (x + 0.027, roof_y(q) if lift is not None else roof_y(q) - deep(q) + 0.008, q), (x - 0.027, roof_y(q) if lift is not None else roof_y(q) - deep(q) + 0.008, q)] for q in qs], FRAME, METAL, 0.42)
    for s in (-1, 1):  # splice plates over the post
        m.box((x + s * 0.007, 2.40, z - 0.06), (x + s * 0.013, 2.54, z + 0.075), FRAME_LIGHT, METAL, 0.4, bevel=0.002)
        for q in ((2.43, -0.035), (2.43, 0.045), (2.50, -0.035), (2.50, 0.045)):
            bolt(m, (x + s * 0.013, q[0], z + q[1]), "x" if s > 0 else "-x", 0.009, 0.007)
    for q in (-0.62, 0.20, 1.02):  # discs that hold the roof panes
        r0, o0 = m.at
        m.at = (r0, r0 @ np.array((x, roof_y(q), q)) + o0)
        m.lathe([(0.008, 0), (0.008, 0.013), (0.030, 0.013), (0.030, 0.018), (0.022, 0.023), (0, 0.024)], 0xA7AAA8, 14, METAL, 0.25)
        m.at = (r0, o0)


def shelter_bay(m, far=False, worn=False):
    h = BAY / 2
    shelter_frame(m, -h, far)
    z = POST_Z
    if far:
        m.box((-h, 2.42, z - 0.03), (h, 2.50, z + 0.03), FRAME, METAL, 0.45, skip="-x+x")
        m.box((-h, 0.90, z - 0.02), (h, 0.94, z + 0.02), FRAME, METAL, 0.45, skip="-x+x")
        m.box((-h, 0.20, z - 0.02), (h, 0.24, z + 0.02), FRAME, METAL, 0.45, skip="-x+x")
        m.box((-h, 2.585, FRONT), (h, 2.695, FRONT + 0.03), FRAME, METAL, 0.45, skip="-x+x")
        m.box((-h, 2.50, BACK - 0.09), (h, 2.565, BACK), FRAME, METAL, 0.45, skip="-x+x")
        for q in (-0.15, 0.62):
            m.box((-h, roof_y(q) - 0.035, q - 0.015), (h, roof_y(q) - 0.004, q + 0.015), FRAME, METAL, 0.45, skip="-x+x")
        m.box((-0.52, 2.395, z + 0.05), (0.52, 2.418, z + 0.11), 0xFFF1D8, LAMP, 1.0)
        return
    a, b = -h + 0.035, h - 0.035
    # Head beam, hand rail and foot rail between the posts.
    m.box((a, 2.425, z - 0.030), (b, 2.505, z + 0.030), FRAME, METAL, 0.42, bevel=0.005, skip="-x+x")
    m.tube([(a, 0.92, z + 0.045), (b, 0.92, z + 0.045)], 0.021, FRAME_LIGHT, 14, METAL, 0.32, caps=False)
    m.box((a, 0.190, z - 0.020), (b, 0.235, z + 0.020), FRAME, METAL, 0.45, bevel=0.004, skip="-x+x")
    for x in (a + 0.012, b - 0.012):  # brackets of the hand rail
        m.box((x - 0.012, 0.898, z - 0.02), (x + 0.012, 0.942, z + 0.045), FRAME, METAL, 0.42, bevel=0.003)
    for x in (a + 0.02, b - 0.02):  # clamps on the back pane, rubber showing
        for y in (0.36, 1.32, 2.26):
            m.box((x - 0.022, y - 0.030, z - 0.013), (x + 0.022, y + 0.030, z + 0.013), 0x17181A, RUBBER, 0.8, bevel=0.002)
            for s in (-1, 1):
                m.box((x - 0.024, y - 0.026, z + s * 0.013), (x + 0.024, y + 0.026, z + s * 0.021), 0x9EA19F, METAL, 0.28, bevel=0.003)
                bolt(m, (x, y, z + s * 0.021), "z" if s > 0 else "-z", 0.007, 0.004, 0x6F7371)
    # Purlins under the glass, and rubber strips where it lies.
    for q in (-0.15, 0.62):
        y = roof_y(q)
        m.box((-h + 0.006, y - 0.042, q - 0.016), (h - 0.006, y - 0.006, q + 0.016), FRAME, METAL, 0.42, bevel=0.004, skip="-x+x")
        m.box((-h + 0.03, y - 0.006, q - 0.010), (h - 0.03, y + 0.001, q + 0.010), 0x141414, RUBBER, 0.9, skip="-x+x-y")
    # Front fascia: a folded sheet with a drip lip and a joint at every bay.
    f = [(2.578, 0.0), (2.578, 0.034), (2.592, 0.040), (2.690, 0.040), (2.702, 0.032), (2.702, -0.030), (2.697, -0.030), (2.697, 0.0)]
    for (y0, z0), (y1, z1) in zip(f, f[1:]):
        m.poly([(-h + 0.002, y0, FRONT + z0), (h - 0.002, y0, FRONT + z0), (h - 0.002, y1, FRONT + z1), (-h + 0.002, y1, FRONT + z1)], FRAME, METAL, 0.40)
    m.poly([(h - 0.002, 2.578, FRONT), (-h + 0.002, 2.578, FRONT), (-h + 0.002, 2.697, FRONT), (h - 0.002, 2.697, FRONT)], INNER, METAL, 0.6)
    m.box((-h - 0.002, 2.580, FRONT + 0.004), (-h + 0.002, 2.700, FRONT + 0.0385), 0x090807, PLASTIC, 0.9)
    # Gutter at the back, a trough with leaves and a brown tide in it.
    g = [(2.560, BACK + 0.004), (2.500, BACK + 0.004), (2.490, BACK - 0.010), (2.490, BACK - 0.085), (2.500, BACK - 0.095), (2.565, BACK - 0.095)]
    for (y0, z0), (y1, z1) in zip(g, g[1:]):
        q = [(-h, y0, z0), (-h, y1, z1), (h, y1, z1), (h, y0, z0)]
        m.poly(q[::-1], FRAME, METAL, 0.45)
        m.poly([(p[0], p[1] + 0.003, p[2] + (0.002 if p[2] < BACK - 0.05 else -0.002)) for p in q], 0x2C261F, RUSTY, 0.70)
    m.poly([(-h, 2.507, BACK - 0.093), (-h, 2.507, BACK + 0.002), (h, 2.507, BACK + 0.002), (h, 2.507, BACK - 0.093)], 0x231C14, SAND, 0.95)
    r = random.Random(8 + worn)
    for k in range(9):  # curled leaves above the silt
        x, q, t = r.uniform(-h + 0.05, h - 0.05), BACK - 0.045 + r.uniform(-0.02, 0.02), r.uniform(0, 6)
        s, y = r.uniform(0.022, 0.036), 2.512 + r.uniform(0, 0.012)
        c = r.choice([0x5E3D1C, 0x7A5522, 0x4A3018, 0x8A6A2A])
        u, v = np.array((math.cos(t), 0, math.sin(t))) * s, np.array((-math.sin(t), 0, math.cos(t))) * s * 0.7
        o = np.array((x, y, q))
        for e in (-1, 1):
            m.poly([o - u, o + e * v + (0, 0.010, 0), o + u] if e > 0 else [o + u, o + e * v + (0, 0.010, 0), o - u], c, CLOTH, 0.8)
    # A sealed strip light under the head beam.
    m.box((-0.56, 2.418, z + 0.036), (0.56, 2.440, z + 0.122), FRAME_LIGHT, METAL, 0.4, bevel=0.004)
    m.box((-0.53, 2.398, z + 0.044), (0.53, 2.418, z + 0.114), 0xFFF1D8, LAMP, 1.0, bevel=0.006, skip="+y")
    for x in (-0.545, 0.545):
        m.box((x - 0.016, 2.396, z + 0.042), (x + 0.016, 2.420, z + 0.116), 0x9EA19F, PLASTIC, 0.5, bevel=0.004)
    # What people stick on posts.
    front = lambda x, y: (lambda u, v: ((x + u, y + v, z + 0.0508), (0, 0, 1)))
    M.sticker(m, 41, front(-h, 1.58), 0.062, 0.12)
    if worn:
        M.sticker(m, 44, front(-h, 1.50), 0.060, -0.2)
        M.sticker(m, 47, front(-h, 1.73), 0.062, 0.05)
        plate(m, 81, (0, 160, 160, 160), lambda u, v: ((-h + u, 1.36 + v, z + 0.0509), (0, 0, 1)), 0.064, 0.2, FRAME)
        for x, y, cut_, w in ((0.25, 2.463, (256, 170, 250, 170), 0.10), (-0.32, 2.465, (10, 340, 240, 170), 0.11)):
            plate(m, 78, cut_, lambda u, v, x=x, y=y: ((x + u, y + v, z + 0.0308), (0, 0, 1)), w, 0, FRAME)


def shelter_end(m, far=False):
    shelter_frame(m, 0, far)
    if far:
        return
    # End caps of the fascia and the gutter.
    m.box((0.0, 2.576, FRONT - 0.004), (0.006, 2.704, FRONT + 0.042), FRAME, METAL, 0.4, bevel=0.001)
    m.box((0.0, 2.488, BACK - 0.097), (0.006, 2.568, BACK + 0.006), FRAME, METAL, 0.4, bevel=0.001)
    # The down pipe, which has been hit once.
    z = BACK - 0.045
    m.tube([(-0.05, 2.49, z), (-0.05, 1.10, z), (-0.044, 0.72, z + 0.006), (-0.05, 0.40, z), (-0.05, 0.06, z), (-0.05, 0.035, z - 0.07)], 0.024, FRAME, 12, METAL, 0.45)
    for y in (0.5, 1.5, 2.3):
        m.box((-0.078, y - 0.010, z - 0.027), (-0.022, y + 0.010, POST_Z - 0.05), 0x9EA19F, METAL, 0.35, bevel=0.002)


def shelter_glass(m, far=False, kind=0):
    """The back pane of a bay, 10 mm of toughened glass with polished edges."""
    x, y0, y1, z, d = BAY / 2 - 0.045, 0.245, 2.40, POST_Z, 0.005
    face = lambda s: [(-x * s, y0, z + d * s), (x * s, y0, z + d * s), (x * s, y1, z + d * s), (-x * s, y1, z + d * s)]
    m.poly(face(1), 0x6E8478, PANE, 0.30)
    if far:
        return
    for a, b in (((-x, y0), (-x, y1)), ((x, y1), (x, y0)), ((-x, y1), (x, y1))):  # green edges
        m.poly([(a[0], a[1], z - d), (b[0], b[1], z - d), (b[0], b[1], z + d), (a[0], a[1], z + d)], 0x2F5C49, PANE, 0.2)
    e = z + d + 0.001
    cut(m, 86, (0, 0, 508, 300), (-x, y0, e), (x, y0, e), (x, y1, e), (-x, y1, e))
    if kind == 1:
        cut(m, 85, (4, 0, 504, 250), (-0.62, 1.05, e + 0.001), (0.62, 1.05, e + 0.001), (0.62, 1.67, e + 0.001), (-0.62, 1.67, e + 0.001))
        cut(m, 79, (4, 180, 246, 160), (-0.60, 1.12, e + 0.0015), (0.10, 1.12, e + 0.0015), (0.10, 1.58, e + 0.0015), (-0.60, 1.58, e + 0.0015))
        cut(m, 78, (4, 172, 246, 170), (0.18, 0.42, e + 0.0015), (0.62, 0.42, e + 0.0015), (0.62, 0.72, e + 0.0015), (0.18, 0.72, e + 0.0015))
        cut(m, 80, (262, 16, 240, 210), (0.26, 1.42, e + 0.002), (0.50, 1.42, e + 0.002), (0.50, 1.63, e + 0.002), (0.26, 1.63, e + 0.002))
    elif kind == 2:  # one tag from a marker, two stickers
        cut(m, 85, (4, 0, 504, 250), (0.62, 0.85, e + 0.001), (-0.62, 0.85, e + 0.001), (-0.62, 1.47, e + 0.001), (0.62, 1.47, e + 0.001))
        cut(m, 78, (4, 4, 246, 164), (-0.34, 1.28, e + 0.0015), (0.12, 1.31, e + 0.0015), (0.10, 1.62, e + 0.0015), (-0.36, 1.59, e + 0.0015))
        cut(m, 81, (164, 170, 170, 160), (0.30, 1.38, e + 0.0015), (0.39, 1.37, e + 0.0015), (0.40, 1.46, e + 0.0015), (0.31, 1.47, e + 0.0015))
        cut(m, 81, (176, 336, 170, 160), (0.43, 1.52, e + 0.0015), (0.53, 1.53, e + 0.0015), (0.52, 1.62, e + 0.0015), (0.42, 1.61, e + 0.0015))
    elif kind == 3:  # torn notices one beside the other, a small tag across the last
        cut(m, 80, (4, 16, 246, 230), (-0.52, 1.36, e + 0.0015), (-0.27, 1.36, e + 0.0015), (-0.27, 1.59, e + 0.0015), (-0.52, 1.59, e + 0.0015))
        cut(m, 80, (4, 262, 246, 230), (-0.22, 1.30, e + 0.0015), (0.03, 1.31, e + 0.0015), (0.02, 1.54, e + 0.0015), (-0.23, 1.53, e + 0.0015))
        cut(m, 79, (262, 340, 246, 160), (0.12, 0.62, e + 0.0015), (0.56, 0.60, e + 0.0015), (0.57, 0.88, e + 0.0015), (0.13, 0.90, e + 0.0015))
        cut(m, 81, (336, 0, 172, 164), (0.34, 1.66, e + 0.0015), (0.44, 1.66, e + 0.0015), (0.44, 1.75, e + 0.0015), (0.34, 1.75, e + 0.0015))
    else:
        cut(m, 85, (0, 250, 508, 258), (-0.55, 0.98, e + 0.001), (0.60, 0.98, e + 0.001), (0.60, 1.56, e + 0.001), (-0.55, 1.56, e + 0.001))
        cut(m, 81, (0, 0, 160, 160), (0.44, 1.60, e + 0.0015), (0.55, 1.60, e + 0.0015), (0.55, 1.71, e + 0.0015), (0.44, 1.71, e + 0.0015))


def shelter_roof_glass(m, far=False, leafy=False):
    """The tinted pane over a bay. Rain washes the leaves down to the gutter; pigeons do the rest."""
    x, t = BAY / 2 - 0.006, 0.013
    a, b = BACK - 0.03, FRONT - 0.02
    y = lambda q: roof_y(q) + t
    m.poly([(-x, y(b), b), (x, y(b), b), (x, y(a), a), (-x, y(a), a)], 0x356B52, PANE, 0.75)
    up = lambda q, e: (y(q) + e)
    on = lambda slot, box, x0, x1, q0, q1, lift, tint=0xFFFFFF: cut(m, slot, box, *((sx, up(q, lift), q) for sx, q in ((x0, q0), (x1, q0), (x1, q1), (x0, q1))), tint)
    if leafy:
        on(82, (0, 0, 508, 150), -x, x, a + 0.36, a + 0.03, 0.004, 0x8F8878)
        on(82, (260, 330, 170, 120), 0.10, 0.44, 0.40, 0.16, 0.004, 0x8F8878)
    else:
        on(82, (90, 160, 250, 90), 0.0, 0.62, a + 0.24, a + 0.03, 0.004, 0x8F8878)
    if far:
        return
    m.poly([(-x, y(b) - 0.008, b), (x, y(b) - 0.008, b), (x, y(b), b), (-x, y(b), b)], 0x2A5241, PANE, 0.2)
    on(86, (0, 0, 508, 300), x, -x, a, b, 0.002)
    if leafy:
        on(86, (0, 310, 508, 190), -x, x * 0.9, 0.95, 0.35, 0.003)
    else:
        on(86, (250, 310, 258, 190), -0.6, -0.05, 0.2, -0.25, 0.003)


def shelter_bench(m, far=False):
    """2.4 m of folded, perforated steel on brackets from the back rail; wooden slats warm half
    of it. It stands where the plain bench stood, 0.4 m before the back."""
    L, z0, z1, y = 1.2, -0.20, 0.20, 0.455
    if far:
        m.box((-L, y - 0.04, z0), (L, y, z1), PERFORATED, METAL, 0.45)
        m.box((-L, y + 0.17, z0 - 0.02), (L, y + 0.36, z0), PERFORATED, METAL, 0.45)
        for x in (-0.8, 0.8):
            m.box((x - 0.03, 0, z0 - 0.02), (x + 0.03, y - 0.04, z0 + 0.06), FRAME, METAL, 0.5)
        return
    seat = [(y - 0.045, z1 - 0.012), (y - 0.040, z1 - 0.002), (y - 0.012, z1), (y - 0.003, z1 - 0.005), (y, z1 - 0.016), (y - 0.006, 0.08), (y - 0.010, -0.02), (y - 0.004, -0.12), (y + 0.012, z0 + 0.020), (y + 0.030, z0 + 0.004)]
    m.grid([[(x, a, b) for x in (-L, -0.4, 0.4, L)] for a, b in seat], PERFORATED, METAL, 0.36, back=True)
    back = [(y + 0.17, z0 - 0.004), (y + 0.185, z0 - 0.008), (y + 0.34, z0 - 0.050), (y + 0.355, z0 - 0.060), (y + 0.356, z0 - 0.074)]
    m.grid([[(x, a, b) for x in (-L, L)] for a, b in back], PERFORATED, METAL, 0.36, back=True)
    if kit.detail == 1:  # punched slots, staggered from row to row
        def height(q):
            pts = seat[4:]
            for (a0, b0), (a1, b1) in zip(pts, pts[1:]):
                if b1 <= q <= b0:
                    return a0 + (a1 - a0) * (b0 - q) / (b0 - b1)
        for row in range(8):
            q = 0.155 - 0.038 * row
            for k in range(47):
                x = -L + 0.045 + 0.05 * k + 0.025 * (row % 2)
                if x > L - 0.03:
                    continue
                e = [(x + 0.017 * u, height(q + 0.0055 * v) + 0.0012, q + 0.0055 * v) for u, v in ((-1, 0), (-0.75, 0.9), (0.75, 0.9), (1, 0), (0.75, -0.9), (-0.75, -0.9))]
                m.poly(e, 0x0B0C0C, PLASTIC, 0.9)
        for row in range(3):
            f = 0.25 + 0.25 * row
            yy, zz = y + 0.185 + 0.155 * f, z0 - 0.008 - 0.042 * f
            for k in range(47):
                x = -L + 0.045 + 0.05 * k + 0.025 * (row % 2)
                if x < L - 0.03:
                    m.poly([(x + 0.017 * u, yy + 0.0055 * v, zz - 0.0015 * v + 0.0014) for u, v in ((-1, 0), (-0.75, -0.9), (0.75, -0.9), (1, 0), (0.75, 0.9), (-0.75, 0.9))], 0x0B0C0C, PLASTIC, 0.9)
    for x in (-0.85, 0.0, 0.85):  # brackets cut from plate, and the leg with its foot
        for part in (((y - 0.014, 0.150), (y - 0.052, 0.140), (y - 0.150, z0 + 0.045), (y - 0.150, z0 - 0.030), (y - 0.010, z0 - 0.030)), ((y - 0.010, z0 + 0.012), (y - 0.150, z0 - 0.030), (y - 0.010, z0 - 0.052), (y + 0.345, z0 - 0.088), (y + 0.342, z0 - 0.066), (y + 0.17, z0 - 0.012))):
            m.loft([[(x + s, a, b) for a, b in part] for s in (-0.005, 0.005)], FRAME, METAL, 0.42, sharp=0.3)
        m.box((x - 0.025, 0.01, z0 - 0.020), (x + 0.025, y - 0.10, z0 + 0.030), FRAME, METAL, 0.45, bevel=0.004)
        m.box((x - 0.06, 0, z0 - 0.06), (x + 0.06, 0.010, z0 + 0.07), 0x6B6253, RUSTY, 0.7, bevel=0.002)
        for s in (-0.042, 0.042):
            bolt(m, (x + s, 0.010, z0 + 0.052), r=0.008, h=0.012, colour=0x7F776A)
    for x in (-0.42, 0.42):  # arm rests
        m.tube(smooth([(x, y - 0.004, 0.15), (x, y + 0.17, 0.165), (x, y + 0.215, 0.10), (x, y + 0.205, -0.10), (x, y + 0.165, z0 + 0.0)], 5), 0.013, 0xA7AAA8, 10, METAL, 0.28)
    # Left behind: a paper cup with its lid, and yesterday's free paper.
    m.move((-0.93, y - 0.004, -0.05), rot("y", 0.7))
    m.lathe([(0.0285, 0.0), (0.0285, 0.002), (0.040, 0.098), (0.0415, 0.099)], [0xB9B2A2, 0xD9D3C4, 0xD9D3C4], 20, CARD, 0.8)
    m.lathe([(0.0345, 0.040), (0.0375, 0.072)], 0x7A4B2A, 20, CARD, 0.9)
    m.lathe([(0.043, 0.097), (0.0435, 0.103), (0.040, 0.106), (0.038, 0.114), (0.035, 0.1145), (0.034, 0.108), (0, 0.108)], 0x1A1A1A, 20, PLASTIC, 0.35)
    m.move((0.98, y + 0.001, 0.02), rot("y", -0.35))
    r = random.Random(4)
    for k in range(3):
        w, d, t = 0.145, 0.105, 0.004 * k
        o = np.array((r.uniform(-0.006, 0.006), t, r.uniform(-0.006, 0.006)))
        rows = [[o + (w * u, 0.004 + 0.012 * max(0, u) ** 3 * (k + 1) + 0.006 * math.sin(3 * u + 2 * v + k), d * v) for u in (-1, -0.4, 0.2, 0.6, 1)] for v in (1, 0, -1)]
        m.grid(rows, 0xC9C5B8, PAPER, 0.9, back=True)
    top = [o + (w * u, 0.0055 + 0.012 * 3 * max(0, u) ** 3 + 0.006 * math.sin(3 * u + 2 * v + 2), d * v) for u, v in ((-0.95, 0.95), (0.2, 0.95), (0.2, -0.95), (-0.95, -0.95))]
    m.sheet(27, *top, colour=0xD6D2C6)
    m.move()


def shelter_times(m, far=False):
    """The timetable case on the back pane: a bronze frame, glass, and four sheets behind it."""
    z, w, y0, y1 = POST_Z + 0.055, 0.52, 1.06, 1.74
    if far:
        m.box((-w, y0, z), (w, y1, z + 0.03), FRAME, METAL, 0.45)
        cut(m, 72, (2, 4, 506, 504), (-0.49, 1.10, z + 0.032), (0.03, 1.10, z + 0.032), (0.03, 1.70, z + 0.032), (-0.49, 1.70, z + 0.032))
        cut(m, 73, (4, 4, 504, 504), (0.05, 1.10, z + 0.032), (0.49, 1.10, z + 0.032), (0.49, 1.70, z + 0.032), (0.05, 1.70, z + 0.032))
        return
    m.box((-w, y0, z - 0.004), (w, y1, z + 0.006), INNER, METAL, 0.5, skip="+z")
    m.poly([(-w, y0, z + 0.006), (w, y0, z + 0.006), (w, y1, z + 0.006), (-w, y1, z + 0.006)], 0xB9B8B0, PLASTIC, 0.6)
    for a, b in (((-w, y0), (w, y0 + 0.028)), ((-w, y1 - 0.028), (w, y1)), ((-w, y0 + 0.028), (-w + 0.028, y1 - 0.028)), ((w - 0.028, y0 + 0.028), (w, y1 - 0.028))):
        m.box((*a, z), (*b, z + 0.036), FRAME, METAL, 0.40, bevel=0.005)
    e = z + 0.012
    H = 0.576
    x = -0.480
    for slot, box, wide, tilt in ((72, (2, 4, 350, 504), 0.400, 0.0), (72, (356, 4, 152, 246), 0.160, 0.02), (73, (4, 4, 338, 504), 0.386, 0.0)):
        h = wide * box[3] / box[2]
        yy = 1.112 if slot == 72 and box[0] < 9 else 1.112 if slot == 73 else 1.40
        plate(m, slot, box, lambda u, v, x=x, yy=yy, h=h, wide=wide: ((x + wide / 2 + u, yy + h / 2 + v, e), (0, 0, 1)), wide, tilt)
        if box[0] == 356:
            plate(m, 72, (356, 256, 152, 252), lambda u, v, x=x: ((x + 0.08 + u, 1.245 + v, e), (0, 0, 1)), 0.158, -0.012)
        x += wide + 0.008
    for q in (-0.30, 0.30):  # locks
        m.move((q, y1 - 0.014, z + 0.036), rot("x", math.pi / 2))
        m.lathe([(0.009, 0), (0.009, 0.003), (0.006, 0.004), (0, 0.004)], 0x9EA19F, 12, METAL, 0.3)
        m.move()
    M.sticker(m, 43, lambda u, v: ((0.30 + u, y0 + 0.013 + v, z + 0.0365), (0, 0, 1)), 0.036, 0.03)
    plate(m, 74, (388, 4, 120, 124), lambda u, v: ((0.63 + u, 1.66 + v, POST_Z + 0.0085), (0, 0, 1)), 0.13, 0.01)


def shelter_board(m, far=False):
    """The departure board, hung from two purlins and read from both sides."""
    w, h, d, y = 0.62, 0.155, 0.052, 2.335
    m.box((-w, y - h, -d), (w, y + h, d), 0x202224, METAL, 0.45, bevel=0.010, skip="" if far else "")
    for s in (1, -1):
        t = rot("y", 0 if s > 0 else math.pi)
        m.move(turn=t)
        z = d + 0.0012
        if not far:
            m.box((-w + 0.012, y - h + 0.012, d - 0.001), (w - 0.012, y + h - 0.012, d + 0.0008), 0x060606, PLASTIC, 0.7, skip="-z")
        row = 0 if s > 0 else 2
        cut(m, 83, (0, 128 * row, 512, 124), (-0.575, y - 0.139, z), (0.575, y - 0.139, z), (0.575, y + 0.139, z), (-0.575, y + 0.139, z))
        if not far:
            m.box((-w - 0.004, y + h - 0.004, d - 0.006), (w + 0.004, y + h + 0.004, d + 0.050), 0x202224, METAL, 0.45, bevel=0.003)  # a hood against the sun
    m.move()
    for x in (-0.42, 0.42):
        m.box((x - 0.018, y + h, -0.018), (x + 0.018, 2.60, 0.018), FRAME, METAL, 0.45, bevel=0 if far else 0.003)


def shelter_case(m, far=False):
    """The lit poster that ends the shelter, on its own two feet and tied to the roof."""
    d, y0, y1 = 0.075, 0.40, 2.26
    M.light_case(m, 0, y0, y1, d, far, (0, 1), FRAME)
    for x in (-0.55, 0.55):
        m.box((x - 0.035, 0.012 if not far else 0, -0.035), (x + 0.035, y0, 0.035), FRAME, METAL, 0.42, bevel=0 if far else 0.006)
        m.box((x - 0.022, y1, -0.022), (x + 0.022, 2.60, 0.022), FRAME, METAL, 0.42, bevel=0 if far else 0.004)
        if not far:
            m.box((x - 0.09, 0, -0.09), (x + 0.09, 0.012, 0.09), 0x6B6253, RUSTY, 0.66, bevel=0.002)
            for a in (-0.065, 0.065):
                for b in (-0.065, 0.065):
                    bolt(m, (x + a, 0.012, b), r=0.010, h=0.016, colour=0x7F776A)
    if not far:
        M.sticker(m, 40, M.flat(0.52, y0 + 0.052, d + 0.0012), 0.055, 0.06)
        M.sticker(m, 46, M.flat(-0.46, y0 + 0.050, -d - 0.0012, -1), 0.058, -0.1)


# --- Boxes of the pavement: switch cabinets, the parking machine and post boxes.
def skin(m, slot, base, profile, y0, y1, art, cell=(0, 0, 512, 512), s=1):
    """A painted face with a picture sprayed over all of it. `profile` is (x, z) from left to
    right as seen; `art` is where the picture's cell lies on it: left, bottom, width, height.
    Outside of it the paint is bare, since every cell has a clear rim."""
    ax, ay, aw, ah = art
    zs = lambda x: float(np.interp(x, [p[0] for p in profile], [p[1] for p in profile]))
    xs = sorted({p[0] for p in profile} | {x for x in (ax, ax + aw) if profile[0][0] < x < profile[-1][0]})
    ys = sorted({y0, y1} | {y for y in (ay, ay + ah) if y0 < y < y1})
    clip = lambda v: min(1.0, max(0.0, v))
    cx, cy, cw, ch = (v / 512 for v in cell)
    slot += 16  # the same cell, covering a whole face
    def uv(x, y, bare=False):
        if bare:
            return 2 * slot, 0.0
        return 2 * slot + cx + cw * clip((x - ax) / aw), cy + ch * (1 - clip((y - ay) / ah))
    for (a, b) in zip(xs, xs[1:]):
        for (c, d) in zip(ys, ys[1:]):
            q = [(a, c), (b, c), (b, d), (a, d)]
            bare = not (ax < (a + b) / 2 < ax + aw and ay < (c + d) / 2 < ay + ah)
            m.poly([(x * s, y, zs(x) * s) for x, y in q], base, uv=[uv(*p, bare) for p in q])


def weeds(m, seed, places):
    """What grows out of the joint along a foot: tufts of grass and a dandelion's rosette."""
    if kit.detail < 1:
        return
    r = random.Random(seed)
    for x, z in places:
        for _ in range(r.randrange(5, 10)):
            a, h, w = r.uniform(0, math.tau), r.uniform(0.04, 0.13), r.uniform(0.002, 0.004)
            o = np.array((x + r.uniform(-0.02, 0.02), 0, z + r.uniform(-0.012, 0.012)))
            d, side = np.array((math.cos(a), 0, math.sin(a))), np.array((-math.sin(a), 0, math.cos(a))) * w
            lean = r.uniform(0.15, 0.7) * h
            p, t = o + d * lean * 0.35 + (0, h * 0.65, 0), o + d * lean + (0, h, 0)
            c = r.choice([0x5E6E33, 0x6F7A3A, 0x4C5F2C, 0x8A8248])
            for e in (1, -1):
                q = [o - side * e, o + side * e, p + side * e * 0.8, t, p - side * e * 0.8]
                m.poly(q, c, CLOTH, 0.8, normals=[(0.3 * d[0], 1, 0.3 * d[2])] * 5)


def bottle(m, x, y, z, colour=0x20351B, seed=0):
    m.move((x, y, z), rot("y", seed))
    m.lathe([(0.026, 0), (0.0315, 0.004), (0.0325, 0.02), (0.0325, 0.125), (0.029, 0.150), (0.0155, 0.185), (0.0135, 0.215), (0.0155, 0.218), (0.0155, 0.228), (0.012, 0.230), (0.011, 0.20)], colour, 18, GLASS, 0.1)
    m.patch(27, 0.0329, 0.3, 0.035, 0.085, 0.075, 0xD8D2C0, steps=5)
    m.move()


def cabinet(m, kind, far=False):
    """A power or signal cabinet on its concrete foot. Both long sides have doors: the map does
    not say which one the pavement sees."""
    base = (0xA5A8A1, 0x9A9E99, 0x67736A, 0xB2AB97)[kind]
    mat = PLASTIC if kind != 2 else PAINT
    W, D, Y0, Y1 = 0.405, 0.165, 0.135, 1.195
    cap = tuple(c * 0.82 for c in srgb(base))
    art = {0: ((78, (0, 0, 256, 172), (-0.36, 0.62, 0.34, 0.23)), (79, (256, 172, 256, 170), (0.02, 0.20, 0.36, 0.24))),
           1: ((76, (0, 0, 512, 512), (-0.41, 0.16, 0.82, 0.86)), (78, (0, 344, 256, 168), (-0.33, 0.45, 0.60, 0.42))),
           2: ((79, (0, 0, 512, 172), (-0.39, 0.42, 0.78, 0.30)), (79, (0, 344, 256, 168), (-0.30, 0.30, 0.62, 0.45))),
           3: ((77, (0, 0, 512, 512), (-0.41, 0.10, 0.82, 0.86)), (78, (256, 0, 256, 344), (-0.05, 0.25, 0.42, 0.62)))}[kind]
    if far:
        m.box((-W, 0, -D - 0.01), (W, Y0, D + 0.01), 0x8C887F, STONE, 0.9)
        m.box((-W, Y0, -D), (W, Y1, D), base, mat, 0.55, skip="+z-z")
        for s, (slot, cell, at) in zip((1, -1), art):
            skin(m, slot, base, [(-W, D), (W, D)], Y0, Y1, at, cell, s)
        m.box((-W - 0.02, Y1, -D - 0.02), (W + 0.02, Y1 + 0.05, D + 0.02), cap, mat, 0.6)
        return
    r = random.Random(30 + kind)
    m.box((-W - 0.01, -0.06, -D - 0.015), (W + 0.01, Y0 - 0.022, D + 0.015), 0x8C887F, STONE, 0.9, bevel=0.006)
    m.box((-W + 0.012, Y0 - 0.022, -D + 0.012), (W - 0.012, Y0, D - 0.012), SEAMS, PLASTIC, 0.9)
    for x in (-W, W):
        m.box((x, Y0, -D), (x - math.copysign(0.02, x), Y1, D), base, mat, 0.55, bevel=0.0)
    # Doors: ribbed plastic, or folded steel with louvres.
    ribs = [(-W, D)]
    if kind != 2:
        for k in range(12):
            x = -0.352 + 0.064 * k
            if abs(x) < 0.03:
                continue
            ribs += [(x - 0.0105, D), (x - 0.0065, D + 0.0045), (x + 0.0065, D + 0.0045), (x + 0.0105, D)]
    ribs = sorted(ribs + [(W, D)])
    for s, (slot, cell, at) in zip((1, -1), art):
        skin(m, slot, base, ribs, Y0, Y1 - 0.0, at, cell, s)
        m.move(turn=rot("y", 0 if s > 0 else math.pi))
        z = D + (0.0008 if kind == 2 else 0.0050)
        for a, b, c, d in ((-W + 0.012, Y0 + 0.010, W - 0.012, Y0 + 0.016), (-W + 0.012, Y1 - 0.022, W - 0.012, Y1 - 0.016), (-W + 0.012, Y0 + 0.010, -W + 0.018, Y1 - 0.016), (W - 0.018, Y0 + 0.010, W - 0.012, Y1 - 0.016), (-0.003, Y0 + 0.016, 0.003, Y1 - 0.022)):
            m.poly([(a, b, z), (c, b, z), (c, d, z), (a, d, z)], SEAMS, PLASTIC, 0.9)
        # The swing handle over its lock, beside the middle seam.
        m.box((0.016, 0.62, D), (0.060, 0.84, D + 0.012), 0x2B2D2D, PLASTIC, 0.5, bevel=0.005)
        m.box((0.026, 0.66, D + 0.012), (0.050, 0.825, D + 0.026), 0x1D1F1F, PLASTIC, 0.45, bevel=0.006)
        m.move((rot("y", 0 if s > 0 else math.pi) @ np.array((0.038, 0.638, D + 0.012))), rot("y", 0 if s > 0 else math.pi) @ rot("x", math.pi / 2))
        m.lathe([(0.011, 0), (0.011, 0.003), (0.008, 0.0045), (0, 0.0045)], 0xB4B6B3, 14, METAL, 0.3)
        m.move(turn=rot("y", 0 if s > 0 else math.pi))
        for y in (0.28, 0.66, 1.04):  # hinges
            for x in (-1, 1):
                m.tube([(x * (W - 0.004), y - 0.032, D + 0.004), (x * (W - 0.004), y + 0.032, D + 0.004)], 0.0075, 0x4B4E4D if kind != 2 else base, 8, METAL, 0.5)
        if kind == 2:
            for x in (-0.20, 0.20):
                for k in range(6):
                    y = 0.98 + 0.024 * k
                    m.poly([(x - 0.11, y, D + 0.001), (x + 0.11, y, D + 0.001), (x + 0.11, y + 0.013, D + 0.009), (x - 0.11, y + 0.013, D + 0.009)], base, PAINT, 0.5)
                    m.poly([(x - 0.11, y + 0.013, D + 0.009), (x + 0.11, y + 0.013, D + 0.009), (x + 0.11, y + 0.0165, D + 0.001), (x - 0.11, y + 0.0165, D + 0.001)], SEAMS, PLASTIC, 0.9)
        e = D + 0.0062 if kind != 2 else D + 0.0016
        on = lambda x, y: (lambda u, v: ((x + u, y + v, e), (0, 0, 1)))
        if kind == 2:
            plate(m, 74, (256, 360, 252, 148), on(-0.20, 0.86), 0.17)
            plate(m, 80, (0, 0, 256, 240), on(0.21, 0.52), 0.21, 0.05, base)
        else:
            plate(m, 74, (4, 4, 124, 124), on(-0.20, 1.055), 0.105, 0, base)
            plate(m, 74, (262, 134, 246, 90) if s > 0 else (4, 134, 252, 90), on(0.20, 1.06), 0.17)
        if s > 0:
            M.sticker(m, 42 + kind, on(-0.10, 0.97), 0.085, r.uniform(-0.2, 0.2))
            M.sticker(m, 47, on(0.26, 0.93), 0.075, r.uniform(-0.3, 0.3))
            plate(m, 81, ((8, 176, 156, 170), (330, 0, 170, 160), (174, 176, 160, 170), (330, 180, 170, 160))[kind], on(0.30, 0.80), 0.085, 0.15, base)
        else:
            plate(m, 80, ((256, 0, 256, 240), (0, 260, 256, 250), (256, 260, 256, 250), (256, 0, 256, 240))[kind], on(-0.21, 0.74), 0.24, -0.04, base)
        m.move()
    # Tags on the narrow sides too.
    for s, cell in ((1, (0, 172, 256, 172)), (-1, (256, 344, 256, 168))):
        m.move(turn=rot("y", s * math.pi / 2))
        skin(m, 78 if kind != 2 else 79, base, [(-D, W + 0.0004), (D, W + 0.0004)], Y0, Y1, (-0.15, 0.45 + 0.1 * s, 0.30, 0.21), cell)
        m.move()
    # The lid: a shallow roof with a drip edge, sun-bleached on top.
    m.box((-W - 0.004, Y1, -D - 0.004), (W + 0.004, Y1 + 0.012, D + 0.004), SEAMS, PLASTIC, 0.9)
    lid = lambda y, g: [(-W - g, y, D + g), (W + g, y, D + g), (W + g, y, -D - g), (-W - g, y, -D - g)]
    m.loft([lid(Y1 + 0.010, 0.022), lid(Y1 + 0.036, 0.024), lid(Y1 + 0.044, 0.018), lid(Y1 + 0.062, -0.07)], cap, mat, 0.6, sharp=0.2)
    if kind == 1:
        bottle(m, 0.23, Y1 + 0.060, 0.02, seed=1.0)
    if kind == 3:
        m.move((-0.16, Y1 + 0.061, -0.01), rot("y", 0.6))
        m.lathe([(0.0285, 0.0), (0.0285, 0.002), (0.040, 0.098), (0.0415, 0.099), (0.039, 0.098), (0.028, 0.006), (0, 0.006)], 0xC9C1AF, 18, CARD, 0.8)
        m.move()
    weeds(m, 50 + kind, [(r.uniform(-W, W), (D + 0.02) * r.choice((-1, 1))) for _ in range(6)] + [((W + 0.02) * r.choice((-1, 1)), r.uniform(-D, D)) for _ in range(2)])


SEAMS = 0x101111


def parking_machine(m, far=False):
    """Pay and display: a grey column with a raked desk, a solar panel over it and the blue P.
    The desk looks along -z, away from the cars."""
    body, dark, W = 0x59626A, 0x23282C, 0.175
    turn = rot("y", math.pi)
    m.move(turn=turn)
    outline = [(0.10, -0.145), (1.36, -0.145), (1.36, 0.02), (1.22, 0.085), (0.86, 0.150), (0.80, 0.150), (0.10, 0.150)]  # y, z
    if far:
        m.box((-0.20, 0, -0.16), (0.20, 0.10, 0.16), 0x85827A, STONE, 0.9)
    else:
        m.box((-0.22, -0.05, -0.18), (0.22, 0.035, 0.18), 0x85827A, STONE, 0.9, bevel=0.008)
        m.box((-W - 0.012, 0.035, -0.150), (W + 0.012, 0.10, 0.158), dark, METAL, 0.6, bevel=0.004)
    m.loft([[(x, y, z) for y, z in outline] for x in ((-W, W) if far else (-W, -W + 0.03, W - 0.03, W))], body, PAINT, 0.45, sharp=0.2)
    def front(y, off=0.0):
        z = float(np.interp(y, [0.10, 0.86, 1.22, 1.36], [0.150, 0.150, 0.085, 0.02])) + off
        return z
    def label(box, x0, x1, y0, y1, off, slot=75, colour=0xFFFFFF):
        cut(m, slot, box, (x0, y0, front(y0, off)), (x1, y0, front(y0, off)), (x1, y1, front(y1, off)), (x0, y1, front(y1, off)), colour)
    if far:
        label((4, 4, 330, 504), -0.15, 0.15, 0.36, 0.80, 0.003)
        label((340, 178, 168, 330), -0.13, 0.05, 0.87, 1.20, 0.004)
    else:
        for x in (-W, W):  # side trims, folded round the edge
            m.tube([(x * 1.045, y, z) for y, z in ((0.11, 0.150), (0.86, 0.150), (1.22, 0.085), (1.355, 0.022), (1.358, -0.14))], 0.0065, 0x3A4147, 8, METAL, 0.4)
        label((4, 4, 330, 504), -0.140, 0.140, 0.372, 0.800, 0.0025)
        def pad(x0, x1, y0, y1, h, colour, mat=PLASTIC, param=0.45, b=0.004):
            m.loft([[(x0 + g, y0 + g, front(y0 + g, t)), (x1 - g, y0 + g, front(y0 + g, t)), (x1 - g, y1 - g, front(y1 - g, t)), (x0 + g, y1 - g, front(y1 - g, t))] for g, t in ((0, -0.002), (0, h - b), (b, h))], colour, mat, param, sharp=0.2)
        pad(-0.158, 0.158, 0.354, 0.826, 0.0018, 0x2A2F33, PAINT, 0.45, 0.001)  # dark panels behind print and keys
        pad(-0.158, 0.158, 0.842, 1.216, 0.0018, 0x2A2F33, PAINT, 0.45, 0.001)
        pad(-0.150, 0.050, 1.070, 1.205, 0.012, dark)  # the display, deep in its bezel
        label((340, 178, 168, 110), -0.135, 0.035, 1.082, 1.193, 0.0128)
        m.poly([(-0.150, 1.208, front(1.208, 0.052)), (0.050, 1.208, front(1.208, 0.052)), (0.050, 1.214, front(1.214, 0.0)), (-0.150, 1.214, front(1.214, 0.0))], dark, METAL, 0.5)
        m.poly([(-0.150, 1.207, front(1.207, 0.0)), (0.050, 1.207, front(1.207, 0.0)), (0.050, 1.207, front(1.207, 0.052)), (-0.150, 1.207, front(1.207, 0.052))], 0x101213, METAL, 0.6)
        pad(-0.150, 0.050, 0.876, 1.058, 0.007, 0x9EA3A3, BRUSHED, 0.4)  # keys: cut from the print, each on its own cap
        for k in range(20):
            x, y = -0.143 + 0.0475 * (k % 4), 1.048 - 0.0345 * (k // 4)
            pad(x, x + 0.041, y - 0.030, y, 0.0125, 0x2A2E30, PLASTIC, 0.5, 0.0015)
            label((350 + 38 * (k % 4) + 2, 304 + 38 * (k // 4) + 2, 30, 30), x + 0.003, x + 0.038, y - 0.028, y - 0.002, 0.0130)
        pad(0.070, 0.155, 1.075, 1.205, 0.022, 0x191C1E, PLASTIC, 0.35, 0.008)  # contactless reader
        for k in range(4):
            m.tube([(0.112 + (0.012 + 0.009 * k) * math.cos(t), 1.128 + (0.012 + 0.009 * k) * math.sin(t), front(1.128 + (0.012 + 0.009 * k) * math.sin(t), 0.0225)) for t in (0.8, 1.2, 1.57, 1.94, 2.34)], 0.0011, 0xC9CDCB, 4, PAPER, 0.7)
        pad(0.070, 0.155, 0.955, 1.060, 0.010, 0xA9ACA9, BRUSHED, 0.35)  # coins and cards
        pad(0.107, 0.114, 0.985, 1.045, 0.0108, 0x050505)
        pad(0.128, 0.148, 1.005, 1.025, 0.016, 0xC9A23A, METAL, 0.35)
        pad(0.070, 0.155, 0.880, 0.945, 0.010, 0x2B3033)
        pad(0.080, 0.145, 0.909, 0.914, 0.0108, 0x030303)
        # The tray for the ticket, with one that nobody took.
        m.box((-0.105, 0.225, 0.146), (0.105, 0.330, 0.160), 0x9EA3A3, BRUSHED, 0.4, bevel=0.004)
        m.box((-0.088, 0.238, 0.158), (0.088, 0.316, 0.1606), 0x050606, PLASTIC, 0.9)
        m.loft([[(-0.086, 0.314, 0.1615), (0.086, 0.314, 0.1615), (0.086, 0.312, 0.1655), (-0.086, 0.312, 0.1655)], [(-0.086, 0.258, 0.172), (0.086, 0.258, 0.172), (0.086, 0.258, 0.176), (-0.086, 0.258, 0.176)]][::-1], 0x5F6A70, GLASS, 0.15)
        m.poly([(-0.02, 0.240, 0.1640), (0.042, 0.243, 0.1665), (0.036, 0.300, 0.1640), (-0.026, 0.296, 0.1622)], 0xE6E3D8, PAPER, 0.85)
        # Door seam and two locks; dents of parked boots at the foot.
        for a, b, c, d in ((-0.160, 0.115, 0.160, 0.119), (-0.160, 0.115, -0.156, 0.835), (0.156, 0.115, 0.160, 0.835), (-0.160, 0.832, 0.160, 0.836), (-0.160, 0.345, 0.160, 0.349)):
            m.poly([(a, b, 0.1508), (c, b, 0.1508), (c, d, 0.1508), (a, d, 0.1508)], SEAMS, PLASTIC, 0.9)
        for y in (0.20, 0.36):
            m.move(turn @ np.array((0.143, y, 0.150)), turn @ rot("x", math.pi / 2))
            m.lathe([(0.010, 0), (0.010, 0.004), (0.007, 0.005), (0, 0.005)], 0xB4B6B3, 14, METAL, 0.3)
            m.move(turn=turn)
        on = lambda x, y, o=0.0032: (lambda u, v: ((x + u, y + v, front(y + v, o)), (0, 0, 1)))
        M.sticker(m, 41, on(-0.095, 0.165), 0.075, 0.1)
        plate(m, 81, (170, 0, 160, 160), on(0.085, 0.175), 0.070, -0.2, body)
        m.move()
        # The back, towards the street: service plate, vents, a tag; the sides carry the P.
        skin(m, 78, body, [(-W + 0.004, 0.1455), (W - 0.004, 0.1455)], 0.12, 1.34, (-0.155, 0.50, 0.31, 0.22), (0, 344, 256, 168))
        for k in range(7):
            m.box((-0.10, 1.10 + 0.022 * k, 0.1458), (0.10, 1.109 + 0.022 * k, 0.1464), SEAMS, PLASTIC, 0.9)
        plate(m, 74, (4, 360, 246, 148), lambda u, v: ((-0.06 + u, 0.30 + v, 0.1470), (0, 0, 1)), 0.15, 0.03)
        for s in (1, -1):
            m.move(turn=rot("y", s * math.pi / 2))
            plate(m, 75, (340, 4, 168, 168), lambda u, v: ((-0.01 * s + u, 0.98 + v, W + 0.0012), (0, 0, 1)), 0.20)
            M.sticker(m, 44 + s, lambda u, v: ((0.03 + u, 0.72 + v, W + 0.0012), (0, 0, 1)), 0.09, 0.2 * s)
            plate(m, 79, (0, 344, 256, 168) if s > 0 else (256, 0, 256, 172), lambda u, v: ((-0.005 + u, 0.44 + v, W + 0.0010), (0, 0, 1)), 0.25, 0.08, body)
        m.move(turn=turn)
    # Mast, sign and solar panel.
    top = 1.36
    if far:
        m.box((-0.02, top, -0.09), (0.02, 1.86, -0.05), 0x7E8584, METAL, 0.45)
    else:
        m.move(turn @ np.array((0, 0, -0.07)))
        m.lathe([(0.045, top), (0.045, top + 0.008), (0.024, top + 0.012), (0.024, 1.90), (0.020, 1.905), (0, 1.905)], 0x7E8584, 16, METAL, 0.4)
        m.move(turn=turn)
    for s in (1, -1):
        m.move(turn @ np.array((0, 0, -0.07)), turn @ rot("y", 0 if s > 0 else math.pi))
        cut(m, 75, (340, 4, 168, 168), (-0.155, 1.49, 0.030), (0.155, 1.49, 0.030), (0.155, 1.80, 0.030), (-0.155, 1.80, 0.030), 0x1B4F94)
    m.move(turn @ np.array((0, 0, -0.07)), turn)
    m.box((-0.160, 1.485, -0.0292), (0.160, 1.805, 0.0292), 0xA9AFAE, METAL, 0.4, bevel=0 if far else 0.006)
    tilt = rot("x", 0.62)
    m.move(turn @ np.array((0, 1.93, -0.075)), turn @ tilt)
    m.box((-0.175, -0.012, -0.135), (0.175, 0.008, 0.135), 0x8E9594, METAL, 0.4, bevel=0 if far else 0.004)
    m.poly([(-0.163, 0.0085, 0.123), (0.163, 0.0085, 0.123), (0.163, 0.0085, -0.123), (-0.163, 0.0085, -0.123)], 0x0C1424, GLASS, 0.1)
    if not far:
        for k in range(1, 6):
            x = -0.163 + 0.326 * k / 6
            m.box((x - 0.0008, 0.0085, -0.123), (x + 0.0008, 0.0092, 0.123), 0x8F979C, METAL, 0.4, skip="-y")
        for z in (-0.041, 0.041):
            m.box((-0.163, 0.0085, z - 0.0008), (0.163, 0.0092, z + 0.0008), 0x8F979C, METAL, 0.4, skip="-y")
    m.move()
    if not far:
        weeds(m, 61, [(-0.21, 0.12), (0.20, 0.165), (0.05, -0.185)])


ORANGE = 0xD9691A


def post_box(m, wall=False, far=False):
    """The orange letter box: folded sheet, a lid that oversails the slot, enamel plates. On its
    own post it looks along -z, on a wall along +z."""
    turn = np.eye(3) if wall else rot("y", math.pi)
    m.move(turn=turn)
    W, D, Y0, Y1 = 0.172, 0.112, 0.895, 1.335
    if far:
        m.box((-W, Y0, -D), (W, Y1, D), ORANGE, PAINT, 0.4)
        m.loft([[(x, Y1, -D), (x, Y1 + 0.065, -D), (x, Y1 + 0.02, D + 0.02), (x, Y1, D + 0.02)] for x in (-W - 0.012, W + 0.012)], ORANGE, PAINT, 0.4)
        cut(m, 84, (4, 4, 504, 150), (-0.15, 1.20, D + 0.003), (0.15, 1.20, D + 0.003), (0.15, 1.29, D + 0.003), (-0.15, 1.29, D + 0.003))
        cut(m, 84, (4, 160, 250, 348), (-0.13, 0.93, D + 0.003), (0.02, 0.93, D + 0.003), (0.02, 1.14, D + 0.003), (-0.13, 1.14, D + 0.003))
        if not wall:
            m.box((-0.028, 0, -0.028), (0.028, Y0, 0.028), 0x6B6F6E, METAL, 0.5)
        return m.move()
    # Body with soft vertical edges, a rolled bead round the foot.
    loop = lambda y, g=0.0: ring((0, y, 0), (0, 0, 1), (1, 0, 0), 2 * (D + g), 2 * (W + g), 28, 12)
    m.loft([loop(Y0, -0.010), loop(Y0, 0.004), loop(Y0 + 0.006, 0.007), loop(Y0 + 0.014, 0.004), loop(Y0 + 0.018), loop(Y1)], ORANGE, PAINT, 0.36, sharp=0.6)
    # The door: raised sheet with a shadow gap, hinge and barrel lock.
    m.box((-0.152, 0.918, D - 0.001), (0.152, 1.178, D + 0.0012), SEAMS, PLASTIC, 0.9)
    m.box((-0.149, 0.921, D), (0.149, 1.175, D + 0.0065), ORANGE, PAINT, 0.36, bevel=0.002)
    m.tube([(-0.153, 0.94, D + 0.004), (-0.153, 1.155, D + 0.004)], 0.0055, ORANGE, 8, PAINT, 0.4)
    m.move(turn @ np.array((0.128, 1.045, D + 0.0065)), turn @ rot("x", math.pi / 2))
    m.lathe([(0.015, 0), (0.015, 0.002), (0.010, 0.003), (0.010, 0.006), (0.0085, 0.007), (0, 0.007)], 0xB4B6B3, 18, METAL, 0.28)
    m.move(turn=turn)
    m.box((0.1268, 1.040, D + 0.0135), (0.1292, 1.050, D + 0.0142), 0x050505)
    on = lambda x, y, z=D + 0.0075: (lambda u, v: ((x + u, y + v, z), (0, 0, 1)))
    plate(m, 84, (4, 160, 250, 348), on(-0.062, 1.048), 0.168)
    plate(m, 84, (260, 286, 248, 222), on(0.082, 0.965), 0.088, 0.02)
    M.sticker(m, 47, on(0.082, 1.125), 0.070, -0.12)
    # Slot: a dark mouth behind a sprung flap, worn bright along the lower lip.
    m.box((-0.128, 1.262, D - 0.002), (0.128, 1.305, D + 0.0008), 0x060505, PLASTIC, 0.9)
    m.grid([[(x, y, z) for x in (-0.126, 0.126)] for y, z in ((1.264, D + 0.013), (1.268, D + 0.0145), (1.300, D + 0.004), (1.306, D + 0.002))], ORANGE, PAINT, 0.34, back=True)
    m.tube([(-0.126, 1.264, D + 0.0135), (0.126, 1.264, D + 0.0135)], 0.0022, 0xB7A48E, 6, METAL, 0.28)
    m.box((-0.134, 1.252, D), (0.134, 1.258, D + 0.012), ORANGE, PAINT, 0.36, bevel=0.002)
    # The horn plate under it.
    plate(m, 84, (4, 4, 504, 150), on(0, 1.216, D + 0.0012), 0.222)
    # A folded lid, sloping forward, with rolled ends.
    side = [(Y1 - 0.004, D + 0.030), (Y1 - 0.004, D + 0.034), (Y1 + 0.020, D + 0.036), (Y1 + 0.028, D + 0.026), (Y1 + 0.070, -D + 0.01), (Y1 + 0.066, -D - 0.006), (Y1 - 0.004, -D - 0.006)]
    m.loft([[(x, y, z) for y, z in side[::-1]] for x in (-W - 0.016, -W - 0.013, W + 0.013, W + 0.016)], ORANGE, PAINT, 0.36, sharp=0.25)
    # Sides: a tag, a scraped sticker, and the box's number.
    for s in (1, -1):
        m.move(turn=turn @ rot("y", s * math.pi / 2))
        if s > 0:
            plate(m, 84, (260, 160, 248, 120), on(0, 1.24, W + 0.0012), 0.13)
            plate(m, 81, (0, 340, 160, 170), on(0.02, 1.08, W + 0.0012), 0.095, 0.1, ORANGE)
        else:
            plate(m, 78, (0, 0, 256, 172), on(0.0, 1.10, W + 0.0012), 0.20, 0.06, ORANGE)
    m.move(turn=turn)
    if wall:
        for y in (0.98, 1.27):
            m.box((-0.11, y - 0.02, -D - 0.022), (0.11, y + 0.02, -D + 0.002), 0x5A5E5D, METAL, 0.5, bevel=0.003)
        return m.move()
    m.tube([(0, 0.01, 0), (0, Y0 + 0.004, 0)], 0.030, 0x6B6F6E, 18, METAL, 0.45)
    m.lathe([(0.030, Y0 - 0.035), (0.040, Y0 - 0.030), (0.075, Y0 - 0.006), (0.075, Y0)], 0x6B6F6E, 18, METAL, 0.45, sharp=0.7)
    m.box((-0.085, 0, -0.085), (0.085, 0.010, 0.085), 0x6B6253, RUSTY, 0.72, bevel=0.002)
    for a in (-0.062, 0.062):
        for b in (-0.062, 0.062):
            bolt(m, (a, 0.010, b), r=0.009, h=0.015, colour=0x7F776A)
    m.patch(43, 0.0308, 0.2, 0.60, 0.06, 0.04, 0xE9E5DA, steps=4, tilt=0.12)
    m.patch(45, 0.0308, 2.6, 0.72, 0.065, 0.042, 0xE9E5DA, steps=4, tilt=-0.2)
    m.move()
    weeds(m, 71, [(0.07, 0.09), (-0.09, 0.02)])


import models as M  # noqa: E402  (models.py lists these at its end)
