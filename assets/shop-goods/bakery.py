"""Bakery windows: bread and rolls, and cakes. See kit.py for how to run it."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape
from stuff import cloth, glaze, plain, surface

F = Family("bakery", 2048)
rng = random.Random(7)

# ------------------------------------------------------------ baked things


def crust(name, picture, relief=0.004, rough=(0.62, 0.45), val=0.86, hue=0.519, sat=1.0, weight=1.2, underside=(0.37, 0.215, 0.10)):
    """A picture from above on a modelled loaf; the lighter it is the higher it stands."""
    m = Mat(name)
    p = m.picture(picture)
    grey = m.grey(p)
    c = m.coord()
    p = m.tone(p, hue, sat, val)
    # Below the widest part the picture ends: baked crust carries on.
    z = m.node("SeparateXYZ", {"Vector": m.node("NewGeometry").outputs["Normal"]}).outputs[2]
    # So does the black round the picture, which may only show near the rim.
    from_middle = m.node("VectorMath", {0: m.coord(kind="UV"), 1: (0.5, 0.5, 0)}, operation="DISTANCE").outputs["Value"]
    black = m.math("MULTIPLY", m.ramp(grey, (0.02, 1.0), (0.06, 0.0)), m.math("GREATER_THAN", from_middle, 0.40))
    below = m.math("MAXIMUM", m.ramp(z, (0.0, 1.0), (0.22, 0.0)), black)
    fine = m.noise(160, 5, 0.65, coord=c)
    p = m.mix(below, p, m.mix(fine, tuple(v * 0.55 for v in underside), tuple(v * 1.35 for v in underside)))
    height = m.math("ADD", grey, m.math("MULTIPLY", fine, 0.12))
    return m.finish(p, m.ramp(grey, (0.2, rough[1]), (0.8, rough[0])), normal=m.bump(height, relief, 0.8), weight=weight, occlusion=0.03)


def bun(s, w, d, rings, mat, segs=24, shape=None, zoom=0.94):
    """Rings of (share of the radius, height) from the middle of the top down to the foot."""
    off = s._island()
    rows = []
    for k, z in rings:
        row = []
        for i in range(segs):
            a = 2 * math.pi * i / segs
            x, y, h = k * math.cos(a), k * math.sin(a), z
            if shape:
                x, y, h = shape(x, y, h, a, k)
            row.append(((x * w / 2, y * d / 2, h), (0.5 + 0.5 * zoom * k * math.cos(a), 0.5 + 0.5 * zoom * k * math.sin(a))))
        rows.append(row)
    ids = [[s.vert(p[0]) for p in row] if rings[j][0] > 1e-6 else [s.vert(row[0][0])] * segs for j, row in enumerate(rows)]
    # Unrolled flat for the atlas: radius is the way along the surface.
    along, span = [0.0], 0.0
    for a, b in zip(rings, rings[1:]):
        span += math.hypot((b[0] - a[0]) * (w + d) / 4, b[1] - a[1])
        along.append(span)
    widest = max(range(len(rings)), key=lambda j: rings[j][0])

    def uv(i, j, below):
        a = 2 * math.pi * i / segs
        r = along[j] if not below else span - along[j] + rings[-1][0] * (w + d) / 4
        side = off + (1.0 if below else 0.0)
        flip = -1 if below else 1
        return side + flip * r * math.cos(a) * w * 2 / (w + d), r * math.sin(a) * d * 2 / (w + d)
    for j in range(len(rings) - 1):
        for i in range(segs):
            corners = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
            if rings[j][0] <= 1e-6:
                corners = corners[:3]
            low = j >= widest
            s.face([ids[b][a % segs] for a, b in corners], [uv(a, b, low) for a, b in corners], [rows[b][a % segs][1] for a, b in corners], mat)


def dome(h, foot=0.80, flat=2.3, n=5):
    """A baked profile: rounded top, widest a third of the way up, a narrower foot."""
    rings = [(k, h * (0.34 + 0.66 * (1 - k ** flat) ** 0.62)) for k in (0, *(math.sin(math.pi / 2 * i / n) for i in range(1, n)), 1.0)]
    return rings + [(0.965, h * 0.14), (foot, 0.0)]


long_crust = crust("loaf-long", "tex-loaf-long.webp", 0.006)
round_crust = crust("loaf-round", "tex-loaf-round.webp", 0.010, val=1.0)
s = Shape()
bun(s, 0.300, 0.158, dome(0.098), long_crust, 26, lambda x, y, z, a, k: (x * (1 - 0.05 * abs(math.sin(a)) ** 3), y * (1 + 0.05 * math.sin(a * 2 + 1)), z * (1 + 0.04 * math.sin(a * 3))))
F.prop("loaf-long", s, 60, 40)
s = Shape()
bun(s, 0.238, 0.230, dome(0.112), round_crust, 26, lambda x, y, z, a, k: (x * (1 + 0.025 * math.sin(a * 3)), y, z * (1 + 0.05 * math.sin(a * 2 + 0.6))))
F.prop("loaf-round", s, 60, 40)

# A loaf cut in half: the crust behind, the crumb in front (towards -Y).
m = Mat("crumb")
p = m.picture("tex-bread-cut.webp", m.coord(kind="UV", scale=(0.95, 0.95, 1), at=(0.025, 0.025, 0)))
grey = m.grey(p)
crumb = m.finish(p, 0.93, normal=m.bump(grey, 0.004, 0.8), weight=1.5)
s = Shape()
bun(s, 0.158, 0.290, dome(0.098), long_crust, 24, lambda x, y, z, a, k: (x, max(y, 0.0), z))
for f, art in zip(s.f, s.art):  # the picture lies along the loaf
    art[:] = [(v, u) for u, v in art]
face = [(0.079 * 0.80, 0.0), (0.0765, 0.0137), (0.079, 0.0333)] + [(0.079 * k, 0.098 * (0.34 + 0.66 * (1 - k ** 2.3) ** 0.62)) for k in (0.951, 0.809, 0.588, 0.309, 0)]
face = face + [(-x, z) for x, z in reversed(face[:-1])]
off = s._island()
s.face([s.vert((x, -0.0002, z)) for x, z in face], [(off + x, z) for x, z in face], [(0.5 + x / 0.158, z / 0.098) for x, z in face], crumb)
F.prop("loaf-half", s, 50, 40)
# and one slice lying flat
s = Shape()
rim = list(reversed(face))
with s.at(rot=(90, 0, 0)):
    s.slab([(x, z) for x, z in face], 0.0, 0.013, crumb, side=long_crust)
s.art = [[(0.5 + x / 0.158, z / 0.098) for x, z in a] if len(a) > 4 else [(0.4, 0.3)] * len(a) for a in s.art]
F.prop("slice", s, 40, 12)

kaiser = crust("kaiserka", "tex-kaiserka.webp", 0.006, (0.68, 0.54))
s = Shape()
bun(s, 0.098, 0.096, dome(0.047, 0.78, n=3), kaiser, 16, lambda x, y, z, a, k: (x * (1 + 0.03 * math.cos(5 * a)), y * (1 + 0.03 * math.cos(5 * a)), z))
F.prop("kaiserka", s, 60, 14)
plait = crust("houska", "tex-houska.webp", 0.007, (0.62, 0.48))
s = Shape()
bun(s, 0.128, 0.082, dome(0.046, 0.78, n=3), plait, 16, lambda x, y, z, a, k: (x * (1 + 0.03 * math.cos(6 * a)), y * (1 + 0.05 * math.cos(6 * a)), z))
F.prop("houska", s, 60, 14)
roll = crust("rohlik", "tex-rohlik.webp", 0.005, (0.66, 0.52), weight=1.3, hue=0.506, val=0.95)
for name, bend in (("a", 0.006), ("b", -0.010)):
    s = Shape()
    bun(s, 0.175, 0.043, dome(0.037, 0.75, n=3), roll, 18, lambda x, y, z, a, k: (x, y * (1 + 0.05 * math.sin(x * 9)) + bend * 40 * (x * x - 0.4), z * (1 + 0.05 * math.sin(x * 8 + 1))))
    F.prop(f"rohlik-{name}", s, 60, 12)

for name, picture in (("plum", "tex-crumb-kolac.webp"), ("poppy", "tex-kolac-poppy.webp"), ("curd", "tex-kolac-curd.webp")):
    s = Shape()
    bun(s, 0.108, 0.106, [(0, 0.0175), (0.45, 0.0170), (0.72, 0.0165), (0.82, 0.0235), (1.0, 0.0120), (0.93, 0.0)],
        crust(f"kolac-{name}", picture, 0.004, (0.64, 0.46), weight=1.4), 18,
        lambda x, y, z, a, k: (x * (1 + 0.012 * math.sin(a * 3)), y, z * (1 + 0.05 * math.sin(a * 2 + 2))))
    F.prop(f"kolac-{name}", s, 60, 24)

m = Mat("caramel")
p = m.picture("tex-choux.webp")
g_ = m.grey(p)
caramel = m.finish(m.tone(p, 0.512, 1.0, 0.62), 0.12, normal=m.bump(g_, 0.006, 0.8), weight=1.3, occlusion=0.02)
m = Mat("choux")
n = m.noise(70, 5, 0.65)
choux = m.finish(m.ramp(n, (0.3, (0.30, 0.135, 0.04)), (0.7, (0.56, 0.32, 0.12))), 0.7, normal=m.bump(n, 0.004), weight=0.9)
cream = plain("cream", (0.84, 0.76, 0.58), 0.45, vary=0.05, scale=40, grain=0.0008, weight=0.9, dirt=0.3)
s = Shape()
ruffle = lambda x, y, z, a, k: (x * (1 + 0.035 * math.cos(6 * a)), y * (1 + 0.035 * math.cos(6 * a)), z)
s.lathe([(0.035, 0.0), (0.0435, 0.011), (0.038, 0.022)], 16, choux, disc=False)
s.lathe([(0.036, 0.0205), (0.0440, 0.030), (0.036, 0.038)], 20, cream, disc=False, squash=lambda x, y, z: tuple(v * (1 + 0.05 * math.cos(6 * math.atan2(y, x))) for v in (x, y)))
with s.at(0, 0, 0.036):
    bun(s, 0.090, 0.089, [(0, 0.0238), (0.55, 0.0225), (0.87, 0.0150), (1.0, 0.0050), (0.95, 0.0)], caramel, 20, ruffle)
F.prop("vetrnik", s, 60, 24)

# ------------------------------------------------------------ what they lie on

PINE = dict(picture="tex-wood-pine.webp", colour=(0.40, 0.265, 0.135), span=0.42, rough=(0.62, 0.82), relief=0.0007, weight=0.75, worn=(0.50, 0.39, 0.25), dirt=0.8, rub=0.15, dust=0.2)
pine = surface("crate-pine", grain="x", boards=("Y", 0.081, 0.1215), **PINE)
pine_v = surface("crate-pine-v", grain="z", shift=(0.3, 0.1, 0), **PINE)
s = Shape()
CW, CD, CH = 0.42, 0.235, 0.19
for i in range(3):  # upside down, so its bottom boards make a shelf
    s.box((CW, 0.073, 0.010), pine, (0, (i - 1) * 0.081, CH - 0.005), 0.0015, cuts=(7, 1, 1))
for y in (-1, 1):
    for z in (0.035, 0.105):
        s.box((CW, 0.009, 0.058), pine, (0, y * (CD / 2 - 0.0045), z), 0.0015 if y < 0 else 0, skip="+y" if y < 0 else "-y")
for x in (-1, 1):
    for y in (-1, 1):
        s.box((0.022, 0.022, CH - 0.011), pine_v, (x * (CW / 2 - 0.016), y * (CD / 2 - 0.021), (CH - 0.011) / 2), skip="+z -z")
    s.box((0.009, CD - 0.02, 0.058), pine_v, (x * (CW / 2 - 0.0305), 0, 0.105))
F.prop("crate", s, 35, 60)

oak = surface("board", "tex-wood-oak.webp", (0.30, 0.175, 0.080), 0.30, (0.45, 0.66), relief=0.0006, weight=0.9, bevel=0.004, worn=(0.42, 0.30, 0.17), rub=0.3)
s = Shape()
s.box((0.36, 0.200, 0.020), oak, (0, 0, 0.010), 0.005, cuts=(7, 4, 1), skip="-z")
F.prop("board", s, 35, 24)
steel = surface("tray-steel", "tex-steel.webp", (0.46, 0.46, 0.45), 0.20, (0.28, 0.50), 1.0, relief=0.00015, weight=0.8, dirt=0.8)
m = Mat("baking-paper")
n = m.noise(26, 4, 0.6)
paper = m.finish(m.ramp(n, (0.3, (0.52, 0.42, 0.28)), (0.7, (0.64, 0.54, 0.39))), 0.6, normal=m.bump(n, 0.0012, 0.6), weight=0.4)
s = Shape()
TW, TD = 0.36, 0.250
s.grid(lambda u, v: ((u - 0.5) * (TW - 0.022), (v - 0.5) * (TD - 0.022), 0.0030 + 0.0008 * math.sin(u * 19) * math.sin(v * 14)), 10, 7, paper, (TW - 0.02, TD - 0.02))
s.loft(TW, TD, 0.022, [(0.012, 0.0), (0.005, 0.0150), (0.0, 0.0165), (0.0, 0.0185), (0.0045, 0.0180), (0.0115, 0.0030)], steel, 3)
F.prop("tray", s, 35, 24)

m = Mat("wicker")
p = m.picture("tex-wicker.webp", m.coord(kind="UV", scale=(2, 0.62, 1)))
rods = m.grey(p)
p = m.mix(m.math("MULTIPLY", m.cavity(0.02), 0.6), m.tone(p, 0.5, 0.85, 0.72), (0.03, 0.018, 0.008))
wicker = m.finish(p, 0.62, normal=m.bump(rods, 0.005, 0.9), weight=1.0)
oval = lambda x, y, z: (x * 1.22, y * 0.86)
s = Shape()
s.lathe([(0.112, 0.0), (0.126, 0.040), (0.140, 0.095)], 26, wicker, disc=False, squash=oval)
s.lathe([(0.137, 0.095), (0.120, 0.030)], 20, wicker, disc=False, squash=oval)
for k in range(2):
    s.tube([(0.1385 * 1.22 * math.cos(t), 0.1385 * 0.86 * math.sin(t), 0.098 + 0.0050 * math.sin(t * 8 + k * math.pi)) for t in (2 * math.pi * j / 26 for j in range(26))], 0.0055, 4, wicker, closed=True)
F.prop("basket", s, 50, 100)
linen = cloth("linen", (0.62, 0.56, 0.45), (0.36, 0.31, 0.23), threads=1000, weight=0.6,
              stripe=(lambda m: m.math("LESS_THAN", m.math("ABSOLUTE", m.math("SUBTRACT", m.xyz(m.coord(kind="UV"))[1], 0.90)), 0.030), (0.30, 0.045, 0.040)))
s = Shape()


def liner(u, v):
    """A cloth lining the basket, its corners hanging over the rim."""
    a = 2 * math.pi * u
    corner = 0.5 + 0.5 * math.cos(4 * a + 0.5)
    r = [0.0, 0.075, 0.116, 0.1335, 0.1490, 0.1530][round(v * 5)]
    z = [0.030, 0.030, 0.050, 0.1085, 0.1085, 0.094 - 0.046 * corner][round(v * 5)]
    if v > 0.5:
        r += 0.0030 * math.sin(a * 5 + 1) * (v - 0.4) * 2
        z += 0.0022 * math.sin(a * 7)
    return r * 1.22 * math.cos(a), r * 0.86 * math.sin(a), z


s.grid(liner, 30, 5, linen, (0.95, 0.26), closed=True, flip=True)
F.prop("liner", s, 70, 60)

china = glaze("china", (0.70, 0.69, 0.64), rim=(0.60, 0.57, 0.50), rough=0.12, weight=0.7)
s = Shape()
s.lathe([(0.062, 0.0), (0.058, 0.006), (0.020, 0.016), (0.0145, 0.045), (0.034, 0.100)], 16, china, disc=False)
s.lathe([(0.034, 0.100), (0.128, 0.108), (0.140, 0.116)], 30, china, disc=False)
s.lathe([(0.140, 0.116), (0.1385, 0.1185), (0.126, 0.1115), (0.07, 0.1110), (0, 0.1110)], 30, china, disc=True)
F.prop("cake-stand", s, 45, 40)

jug = surface("jug", "tex-stoneware.webp", (0.42, 0.33, 0.215), 0.10, (0.16, 0.32), relief=0.0006, weight=1.0, worn=(0.20, 0.10, 0.05), wear=0.8)
s = Shape()
s.lathe([(0.044, 0.0), (0.058, 0.030), (0.063, 0.075), (0.050, 0.125), (0.038, 0.150), (0.043, 0.176)], 20, jug, disc=False)
s.lathe([(0.043, 0.176), (0.0400, 0.177), (0.034, 0.150), (0.030, 0.110)], 20, jug, disc=False)
F.prop("jug", s, 60, 24)
m = Mat("wheat")
c = m.coord()
grain_ = m.wave(28, c, 1.0, "Z")
wheat = m.finish(m.mix(m.noise(90, 3), (0.34, 0.21, 0.075), (0.66, 0.47, 0.20)), 0.8, normal=m.bump(grain_, 0.002, 0.8), weight=1.0)
s = Shape()
s.tube([(0, 0, 0), (0.004, 0, 0.15), (0.012, 0, 0.27)], [0.0013, 0.0012, 0.0011], 3, wheat, caps=False)
with s.at(0.012, 0, 0.268, rot=(0, 10, 0)):
    for k in range(5):  # grains in two rows
        for side in (-1, 1):
            with s.at(side * 0.0032, 0, 0.004 + k * 0.0108 + (0.0045 if side > 0 else 0), rot=(0, side * 20, 0)):
                s.lathe([(0.0014, 0.0), (0.0043, 0.0060), (0, 0.0165)], 3, wheat, disc=False, squash=lambda x, y, z: (x, y * 1.35))
    for a in range(6):
        t = a * 1.05
        s.grid(lambda u, v: (0.003 * math.cos(t) + 0.016 * v * math.cos(t) + (u - 0.5) * 0.0011 * (1 - v), 0.016 * v * math.sin(t), 0.018 + 0.006 * a + 0.075 * v), 1, 1, wheat, (0.002, 0.07))
F.prop("wheat", s, 50, 26)

NAMES = ["loaf", "sour", "rohlik", "kaiserka", "houska", "plum", "poppy", "curd", "vetrnik"]
m = Mat("cards")
p = m.picture("cards-bakery.webp")
cards = m.finish(m.tone(p, 0.5, 1.0, 0.95), 0.85, normal=m.bump(m.noise(500, 3), 0.00015, 0.4), weight=1.5)
back = plain("card-back", (0.62, 0.55, 0.42), 0.9, weight=0.3)
for i, name in enumerate(NAMES):
    col, row = i % 3, 2 - i // 3
    s = Shape()
    with s.at(rot=(-16, 0, 0)):
        s.grid(lambda u, v: ((u - 0.5) * 0.078, 0.0004 * math.sin(u * 3), 0.052 * v), 1, 1, cards, (0.078, 0.052), art=(col / 3 + 0.004, row / 3 + 0.004, col / 3 + 0.329, row / 3 + 0.329))
        s.grid(lambda u, v: ((0.5 - u) * 0.078, 0.0008, 0.052 * v), 1, 1, back, (0.078, 0.052))
    with s.at(0, 0.0288, 0, rot=(16, 0, 0)):
        s.grid(lambda u, v: ((0.5 - u) * 0.078, 0.0, 0.052 * v), 1, 1, back, (0.078, 0.052))
    F.prop(f"card-{name}", s, 30, 2)

# ------------------------------------------------------------ groups


def pile(g, kinds, spots, lean=(-7, 7), far=1):
    """spots: x, y (from the back), z, turn, and optional tilt."""
    for i, (x, y, z, turn, *tilt) in enumerate(spots):
        shade = rng.uniform(0.84, 1.08)
        g.add(kinds[i % len(kinds)], x + rng.uniform(-0.003, 0.003), y + rng.uniform(-0.003, 0.003), z, turn=turn + rng.uniform(-6, 6),
              tilt=tilt[0] if tilt else (rng.uniform(*lean), rng.uniform(*lean)), scale=rng.uniform(0.94, 1.05), tint=(shade, shade * rng.uniform(0.96, 1.0), shade * rng.uniform(0.92, 1.0)), far=i % far == 0)


g = F.group("bakery-bread", "Loaves on a crate and a board, rohlíky in a basket, wheat in a jug", ["bakery", "pastry", "confectionery", "deli"], 0.96, 0.49)
x = -0.245
g.add("crate", x, 0.135, turn=2)
pile(g, ["loaf-long"], [(x - 0.080, 0.150, CH, 82), (x + 0.085, 0.140, CH, 97)], (-1, 1))
pile(g, ["loaf-round"], [(x + 0.000, 0.125, CH + 0.088, 20, (-9, 3))])
g.add("card-loaf", x + 0.095, 0.245, CH, turn=-6)
g.add("jug", 0.055, 0.105, turn=30)
for i in range(10):
    a, lean = i * 2.4, 3 + 14 * math.sqrt(i / 10)
    r = 0.026 * math.sqrt(i / 10)
    # Ears nod outwards; the lean is about the jug's mouth.
    g.add("wheat", 0.055 + r * 0.5 * math.cos(a), 0.105 - r * 0.5 * math.sin(a), 0.030 + rng.uniform(-0.012, 0.020), turn=rng.uniform(-30, 30),
          tilt=(lean * math.sin(a), lean * math.cos(a)), scale=rng.uniform(0.92, 1.10), tint=rng.uniform(0.85, 1.12), far=i % 3 == 0)
bx, by = 0.300, 0.165
g.add("basket", bx, by, turn=4)
g.add("liner", bx, by, turn=4)
rolls = [(bx + dx, by + dy, z, t) for dx, dy, z, t in (
    (-0.034, -0.052, 0.040, 6), (0.034, -0.018, 0.040, -5), (-0.036, 0.018, 0.040, 4), (0.030, 0.052, 0.040, -7),
    (0.030, -0.046, 0.071, -9), (-0.036, -0.008, 0.072, 12), (0.034, 0.026, 0.072, -4), (-0.030, 0.050, 0.073, 9),
    (-0.020, -0.034, 0.102, 26), (0.046, 0.002, 0.103, -30), (-0.034, 0.030, 0.103, -14), (0.010, 0.006, 0.130, 48))]
pile(g, ["rohlik-a", "rohlik-b", "rohlik-a"], rolls)
g.add("card-rohlik", bx - 0.075, by + 0.160, 0, turn=5)
g.add("board", -0.230, 0.375, turn=-4)
g.add("loaf-half", -0.300, 0.345, 0.020, turn=38, tint=0.97)
g.add("slice", -0.185, 0.425, 0.0205, turn=20, tilt=(90, 0))
g.add("slice", -0.172, 0.418, 0.0335, turn=-14, tilt=(93, 0), tint=0.96)
pile(g, ["loaf-round"], [(0.035, 0.345, 0.0, 200, (0, 0))])
g.add("card-sour", 0.050, 0.478, 0, turn=-4)
pile(g, ["kaiserka", "houska"], [(0.195, 0.400, 0.0, 10), (0.300, 0.420, 0.0, 25), (0.395, 0.385, 0.0, -20), (0.375, 0.330, 0.0, 70)], (-2, 2))

g = F.group("bakery-sweet", "Koláče on a tray, větrníky on a cake stand, houska in a basket", ["bakery", "pastry", "confectionery", "cafe"], 0.96, 0.49)
tx, ty = -0.270, 0.345
g.add("tray", tx, ty, turn=2)
kinds = ["kolac-plum", "kolac-poppy", "kolac-curd"]
for row in range(2):
    for col in range(3):
        pile(g, [kinds[col]], [(tx - 0.113 + col * 0.113, ty - 0.056 + row * 0.112, 0.0035, rng.uniform(0, 360), (0, 0))])
pile(g, ["kolac-plum", "kolac-curd"], [(tx - 0.055, ty + 0.010, 0.025, 40, (3, -5)), (tx + 0.060, ty - 0.035, 0.026, 140, (-4, 3))])
for i, name in enumerate(("plum", "poppy", "curd")):
    g.add(f"card-{name}", tx - 0.115 + i * 0.115, ty + 0.139 - (0.004 if i == 1 else 0), 0, turn=rng.uniform(-7, 7))
g.add("crate", -0.255, 0.115, turn=-1, tint=0.92)
pile(g, ["kaiserka"], [(-0.385 + i * 0.102, 0.085, CH, 30 * i) for i in range(4)] + [(-0.335, 0.172, CH, 5), (-0.232, 0.168, CH, 50), (-0.090, 0.180, CH, 80)], (-1, 1))
pile(g, ["kaiserka", "houska"], [(-0.330, 0.120, CH + 0.040, 15), (-0.222, 0.118, CH + 0.041, 60)])
g.add("card-kaiserka", -0.185, 0.226, CH, turn=-9)
sx, sy = 0.075, 0.330
g.add("cake-stand", sx, sy)
top = 0.1112
pile(g, ["vetrnik"], [(sx + 0.083 * math.cos(a), sy - 0.083 * math.sin(a), top, i * 77, (0, 0)) for i, a in enumerate(2 * math.pi * k / 5 + 0.3 for k in range(5))])
pile(g, ["vetrnik"], [(sx + 0.002, sy, top + 0.052, 12, (2, -2))])
g.add("card-vetrnik", sx + 0.015, 0.476, 0, turn=4)
bx, by = 0.310, 0.150
g.add("basket", bx, by, turn=-5, tint=0.94)
g.add("liner", bx, by, turn=-5)
pile(g, ["houska"], [(bx + dx, by + dy, z, t) for dx, dy, z, t in ((-0.085, -0.03, 0.042, 60), (-0.01, -0.055, 0.042, 5), (0.08, -0.03, 0.043, -50), (-0.06, 0.045, 0.043, 10), (0.045, 0.045, 0.043, -20),
                                                                 (-0.045, -0.008, 0.078, 80), (0.040, -0.004, 0.080, 25))])
g.add("card-houska", bx - 0.010, by + 0.155, 0, turn=-5)
pile(g, ["kolac-poppy", "kolac-curd"], [(0.265, 0.410, 0.0, 0, (0, 0)), (0.385, 0.395, 0.0, 90, (0, 0)), (0.325, 0.385, 0.0225, 30, (3, 4))])

g = F.group("bakery-extra", "To fill a wide sill: loaves, a pile of rolls, a stack of koláče", ["bakery", "deli"], 0.50, 0.47)
pile(g, ["loaf-round"], [(-0.120, 0.150, 0.0, 130, (0, 0))])
pile(g, ["loaf-long"], [(0.125, 0.125, 0.0, 8, (0, 0)), (0.105, 0.150, 0.086, 24, (-3, 4))])
g.add("board", 0.040, 0.350, turn=5, tint=0.9)
pile(g, ["houska", "kaiserka"], [(-0.070, 0.310, 0.020, 15), (0.035, 0.300, 0.020, 60), (0.145, 0.310, 0.020, -20), (-0.030, 0.395, 0.020, 80), (0.080, 0.400, 0.020, 5), (0.000, 0.350, 0.058, 35), (0.095, 0.355, 0.058, -40)], (-3, 3))
g.add("card-houska", -0.185, 0.395, 0, turn=8)

F.rounds = ("kaiserka", "houska", "rohlik", "liner", "cake-stand", "vetrnik")
F.build()
