"""What stands in a bistro behind its window: see kit.py for how to run it.

Room items have their origin on the floor in the middle of the footprint, the front towards
the street. The shelf hangs by the middle of its back edge, the lamp from its ceiling rose.
"""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape, glass
from stuff import glaze, paper, plain, wood
import tableware

F = Family("bistro-room", 2048)
tableware.bowls(F)
tableware.sauces(F)
rng = random.Random(21)
clear = glass("clear", (0.30, 0.36, 0.34), 0.13)

# ------------------------------------------------------------ table and what is on it

oak = wood("table-oak", "tex-wood-oak.webp", 0.42, "x", sat=0.92, val=0.80, wear=0.35, rough=(0.28, 0.5), weight=0.95, bevel=0.003)
iron = plain("cast-iron", (0.022, 0.022, 0.024), 0.5, grain=0.0006, scale=90, weight=0.35, bevel=0.003, worn=(0.10, 0.09, 0.08))
T = 0.75
s = Shape()
s.box((0.80, 0.60, 0.026), oak, (0, 0, T - 0.013), 0.004, cuts=(12, 9, 1), skip="-z")
s.box((0.78, 0.58, 0.002), iron, (0, 0, T - 0.027), skip="+z +x -x +y -y")
s.lathe([(0.036, 0.045), (0.030, 0.075), (0.030, T - 0.05), (0.036, T - 0.026)], 12, iron)
for a in range(4):  # a cast cross foot, falling away from the column
    with s.at(0, 0, 0, rot=(0, 0, 45 + 90 * a)):
        s.grid(lambda u, v: (0.02 + 0.32 * u, (0.026 - 0.006 * u) * (1 if v > 0.9 else -1 if v < 0.1 else (v - 0.5) * 1.1), 0.004 + (0.052 - 0.036 * u ** 0.7) * (0 if v in (0, 1) else 1)),
               5, 5, iron, (0.32, 0.12), flip=False)
        s.box((0.045, 0.045, 0.010), iron, (0.325, 0, 0.005), 0.003, skip="-z")
F.prop("table", s, 40, 90)

m = Mat("pho")
p = m.picture("tex-pho.webp", m.coord(kind="UV", scale=(0.97, 0.97, 1), at=(0.015, 0.015, 0)))
g = m.grey(p)
broth = m.ramp(g, (0.12, 0.10), (0.5, 0.34))
pho = m.finish(m.tone(p, sat=1.02, val=0.95), broth, normal=m.bump(g, 0.004, 0.55), weight=1.7)
s = Shape()
s.lathe([(0.0855, 0.0590), (0.06, 0.0605), (0.03, 0.0615), (0, 0.0610)], 20, pho, disc=True)
F.prop("pho", s, 60, 16)

china = glaze("china", (0.70, 0.70, 0.67), rim=(0.60, 0.59, 0.55), rough=0.12, weight=0.9)
s = Shape()


def spoon(u, v):
    """A flat-bottomed soup spoon: its bowl, a neck, and a channelled handle curving up."""
    half = [0.012, 0.0205, 0.0225, 0.017, 0.0095, 0.0078, 0.0078, 0.0085, 0.0100][round(v * 8)]
    side = u * 2 - 1
    return half * side, 0.150 * v, (0.0115 if v < 0.4 else 0.0035) * side * side + 0.060 * max(0, v - 0.3) ** 1.25


s.grid(spoon, 4, 8, china, (0.04, 0.15))
with s.density(0.6):
    s.grid(lambda u, v: tuple(a - (0.0022 if k == 2 else 0) for k, a in enumerate(spoon(u, v))), 4, 8, china, (0.04, 0.15), flip=True)
F.prop("spoon", s, 60, 8)
s = Shape()
s.lathe([(0.030, 0), (0.0315, 0.004), (0.048, 0.017), (0.050, 0.0185), (0.0475, 0.0185), (0.032, 0.0085)], 18, china, disc=True)
dip = plain("dip", (0.16, 0.012, 0.004), 0.06, vary=0.4, scale=260, weight=0.8)
s.lathe([(0.0375, 0.0115), (0, 0.0118)], 18, dip, disc=True)
F.prop("dish", s, 40, 12)

steel = plain("steel", (0.56, 0.56, 0.55), 0.26, 1.0, grain=0.0002, scale=60, dirt=0.6, weight=0.7)
m = Mat("napkins")
layers = m.wave(1, m.coord(scale=(260, 6, 6)), 1.2, "X", 3)
napkins = m.finish(m.mix(layers, (0.55, 0.54, 0.51), (0.80, 0.79, 0.76)), 0.95, normal=m.bump(layers, 0.0012, 0.8), weight=0.9)
s = Shape()
s.box((0.105, 0.075, 0.004), steel, (0, 0, 0.002), 0.0012, skip="-z")
for x in (-1, 1):
    s.grid(lambda u, v: (x * (0.036 + 0.004 * math.sin(v * 3.0)), (u - 0.5) * 0.105 * (1 if v < 0.55 else max(0.03, 1 - ((v - 0.55) / 0.45) ** 2) ** 0.5) * x, 0.003 + 0.092 * v), 6, 6, steel, (0.105, 0.09))
    s.grid(lambda u, v: (x * (0.0345 + 0.004 * math.sin(v * 3.0)), -(u - 0.5) * 0.105 * (1 if v < 0.55 else max(0.03, 1 - ((v - 0.55) / 0.45) ** 2) ** 0.5) * x, 0.003 + 0.092 * v), 6, 6, steel, (0.105, 0.09))
s.box((0.058, 0.116, 0.104), napkins, (0.001, 0.0, 0.057), 0.004, cuts=(1, 2, 1), skip="-z")
with s.at(0.004, -0.004, 0.106, rot=(6, 14, 4)):  # one pulled half out
    s.grid(lambda u, v: ((u - 0.5) * 0.010 + 0.006 * math.sin(v * 4 + u), (v - 0.5) * 0.112, 0.026 * math.sin(u * 3.0) * (0.6 + 0.4 * v)), 4, 4, napkins, (0.05, 0.11))
F.prop("napkin-holder", s, 45, 24)

tissue = plain("tissue", (0.78, 0.77, 0.74), 0.95, vary=0.05, grain=0.0022, scale=34, weight=0.6, dirt=0.7)
crumple = random.Random(8)
bumps = [[crumple.uniform(0.15, 1) for _ in range(9)] for _ in range(8)]


def crumpled(u, v):
    i, j = round(u * 8), round(v * 7)
    rise = bumps[j][i] * math.sin(min(max(u, 0.05), 0.95) * math.pi) ** 0.6 * math.sin(min(max(v, 0.05), 0.95) * math.pi) ** 0.6
    pull = 1 - 0.32 * abs(v - 0.5) - 0.25 * bumps[j][(i + 4) % 9]
    return (u - 0.5) * 0.105 * pull + 0.007 * bumps[j][i], (v - 0.5) * 0.085 * pull + 0.012 * bumps[j][(i + 3) % 9], 0.002 + 0.036 * rise


s = Shape()
s.grid(crumpled, 8, 7, tissue, (0.12, 0.1))
F.prop("crumpled-napkin", s, 50, 12)

tea = plain("tea", (0.62, 0.46, 0.09), 0.07, vary=0.12, scale=30, weight=0.6)
s = Shape()
s.lathe([(0.0285, 0.007), (0.0325, 0.072), (0, 0.072)], 16, tea, disc=False)
s.lathe([(0.0290, 0.0), (0.0305, 0.004), (0.0375, 0.125), (0.0365, 0.1262), (0.0355, 0.125), (0.0335, 0.074)], 16, clear, disc=False)
F.prop("tea-glass", s, 40, 24)


def chopsticks(g, x, y, z, count, seed):
    r = random.Random(seed)
    g.add("cup", x, y, z, turn=r.uniform(0, 360))
    for i in range(count):
        a, lean = i * 2.4 + r.uniform(-0.3, 0.3), r.uniform(5, 11)
        g.add("chopstick-dark" if i % 3 else "chopstick-pale", x - 0.016 * math.cos(a), y + 0.016 * math.sin(a), z + 0.009,
              turn=r.uniform(0, 90), tilt=(lean * math.sin(a), lean * math.cos(a)), tint=r.uniform(0.85, 1.2))


g = F.group("bistro-table-laid", "Laid table for one: phở half eaten, sauces, napkins, tea", ["bistro", "restaurant", "asian"], 0.80, 0.60, "floor")
g.add("table", 0, 0)
g.add("bowl-wave-one", -0.110, 0.085, T, turn=70)
g.add("pho", -0.110, 0.085, T, turn=200)
g.add("spoon", -0.150, 0.045, T + 0.052, turn=35, tilt=(26, -10))
for i in range(2):
    g.add("chopstick-dark", -0.150 + i * 0.016, -0.030 - i * 0.006, T + 0.0850, tilt=(90.6, 5 - 7 * i), tint=1.1)
g.add("dish", 0.055, 0.165, T, turn=40)
g.add("tea-glass", 0.075, 0.005, T, turn=11)
g.add("napkin-holder", 0.235, -0.135, T, turn=62)
g.add("crumpled-napkin", 0.200, 0.190, T, turn=30)
g.add("bottle-chilli", 0.120, -0.185, T, turn=24)
g.add("bottle-fish", 0.052, -0.205, T, turn=-14)
g.add("bottle-soy", -0.022, -0.178, T, turn=8, tint=0.95)
chopsticks(g, -0.115, -0.200, T, 8, 5)

# ------------------------------------------------------------ bentwood chair

beech = wood("bentwood", "tex-wood-walnut.webp", 0.5, "z", sat=1.1, val=2.0, wear=0.9, rough=(0.22, 0.42), weight=0.42, bevel=0.004)
beech_flat = wood("bentwood-flat", "tex-wood-walnut.webp", 0.5, "x", sat=1.1, val=2.0, wear=0.9, rough=(0.22, 0.42), weight=0.42, bevel=0.004)
m = Mat("cane")
p = m.picture("tex-cane.webp", m.coord(kind="UV", scale=(1.7, 1.7, 1)))
g_ = m.grey(p)
worn = m.ramp(m.noise(9, 3), (0.4, 0.0), (0.7, 0.35))
cane = m.finish(m.mix(worn, m.tone(p, sat=0.8, val=0.85), m.tone(p, sat=0.6, val=0.55)), 0.5, normal=m.bump(g_, 0.0015, 0.8), weight=0.6)
s = Shape()
SEAT = 0.455
s.lathe([(0.172, SEAT + 0.004), (0.09, SEAT + 0.001), (0, SEAT - 0.002)], 20, cane, disc=True)
s.lathe([(0.194, SEAT - 0.030), (0.2025, SEAT - 0.022), (0.2025, SEAT + 0.001), (0.196, SEAT + 0.009), (0.176, SEAT + 0.009), (0.171, SEAT + 0.003)], 24, beech_flat, disc=False)
s.lathe([(0, SEAT - 0.030), (0.194, SEAT - 0.030)], 24, beech_flat, disc=True)


def smooth(points, n):
    """Catmull-Rom through the points."""
    out = []
    p = [points[0], *points, points[-1]]
    for i in range(1, len(p) - 2):
        for k in range(n):
            t = k / n
            out.append(tuple(0.5 * (2 * p[i][a] + (p[i + 1][a] - p[i - 1][a]) * t + (2 * p[i - 1][a] - 5 * p[i][a] + 4 * p[i + 1][a] - p[i + 2][a]) * t * t
                                    + (3 * p[i][a] - p[i - 1][a] - 3 * p[i + 1][a] + p[i + 2][a]) * t ** 3) for a in range(3)))
    return out + [points[-1]]


half = [(-0.185, 0.225, 0.0), (-0.178, 0.178, 0.25), (-0.186, 0.150, SEAT - 0.01), (-0.192, 0.185, 0.62), (-0.165, 0.222, 0.78), (-0.090, 0.243, 0.865)]
back = half + [(0, 0.247, 0.885)] + [(-x, y, z) for x, y, z in reversed(half)]
path = smooth(back, 3)
s.tube(path, [0.0125 + 0.004 * math.exp(-((q[2] - SEAT) / 0.12) ** 2) for q in path], 7, beech)
inner = [(-0.118, 0.158, SEAT + 0.004), (-0.122, 0.186, 0.60), (-0.098, 0.216, 0.73), (0, 0.232, 0.79), (0.098, 0.216, 0.73), (0.122, 0.186, 0.60), (0.118, 0.158, SEAT + 0.004)]
s.tube(smooth(inner, 3), 0.0095, 6, beech, caps=False)
for x in (-1, 1):
    s.tube([(x * 0.205, -0.205, 0.0), (x * 0.176, -0.160, 0.24), (x * 0.126, -0.118, SEAT - 0.026)], [0.0110, 0.0145, 0.0180], 7, beech)
s.tube([(0.163 * math.cos(t), 0.158 * math.sin(t) + 0.008, 0.245) for t in (2 * math.pi * k / 18 for k in range(18))], 0.0085, 6, beech_flat, closed=True)
F.prop("chair-wood", s, 40, 220)
g = F.group("bistro-chair-wood", "Bentwood café chair with a cane seat", ["bistro", "restaurant", "cafe", "pub"], 0.44, 0.48, "floor")
g.add("chair-wood", 0, 0)

# ------------------------------------------------------------ till counter

green = plain("green-paint", (0.030, 0.085, 0.062), 0.42, vary=0.10, scale=40, grain=0.0004, weight=0.4, bevel=0.002, worn=(0.26, 0.19, 0.11), dirt=0.8)
m = Mat("counter-front")
c = m.coord()
z = m.xyz(c)[2]
n = m.noise(18, 4, coord=c)
base = m.mix(m.ramp(n, (0.3, 0.0), (0.7, 1.0)), (0.026, 0.074, 0.054), (0.036, 0.098, 0.072))
scuffs = m.math("MULTIPLY", m.ramp(m.noise(1, 5, 0.7, coord=m.coord(scale=(40, 40, 9))), (0.56, 0.0), (0.66, 1.0)), m.ramp(z, (0.10, 1.0), (0.42, 0.0)))
base = m.mix(m.math("MULTIPLY", scuffs, 0.6), base, (0.20, 0.17, 0.12))
base = m.mix(m.math("MULTIPLY", m.edge(0.002, 5), m.ramp(m.noise(50, 3, coord=c), (0.45, 0.0), (0.65, 0.8))), base, (0.24, 0.17, 0.10))
base = m.mix(m.math("MULTIPLY", m.cavity(0.012), 0.75), base, (0.008, 0.016, 0.012))
grain = m.noise(1, 4, coord=m.coord(scale=(220, 220, 7)))
front = m.finish(base, m.ramp(n, (0.3, 0.34), (0.7, 0.5)), normal=m.bump(grain, 0.0004, 0.5, bevel=0.002), weight=0.5)
counter_top = wood("counter-top", "tex-wood-oak.webp", 0.48, "x", (0.13, 0.31, 0), sat=0.95, val=0.60, wear=0.5, rough=(0.22, 0.42), weight=0.85, bevel=0.004)
kick = plain("kick", (0.02, 0.02, 0.02), 0.6, weight=0.25)
W, D, TOP = 1.20, 0.55, 0.95
s = Shape()
s.box((W, D, 0.036), counter_top, (0, 0, TOP - 0.018), 0.005, cuts=(16, 7, 1), skip="-z")
boards = 12
wide = (W - 0.08) / boards
xs, ys = [], []
for i in range(boards):  # matched boards with a V between them
    for u, y in ((0.0, 0.007), (0.055, 0.0), (0.945, 0.0)):
        xs.append(-W / 2 + 0.04 + (i + u) * wide)
        ys.append(-D / 2 + 0.035 + y)
xs.append(W / 2 - 0.04)
ys.append(-D / 2 + 0.042)
k = len(xs) - 1
s.grid(lambda u, v: (xs[round(u * k)], ys[round(u * k)], 0.09 + v * (TOP - 0.036 - 0.09)), k, 1, front, (W - 0.08, TOP - 0.126))
s.box((W - 0.066, 0.016, 0.060), green, (0, -D / 2 + 0.030, 0.115), 0.004, skip="+y")
for x in (-1, 1):
    s.box((0.02, D - 0.06, TOP - 0.13), green, (x * (W / 2 - 0.040), 0.010, 0.09 + (TOP - 0.126) / 2), 0.003, skip="+z -z")
s.box((W - 0.14, D - 0.14, 0.09), kick, (0, 0.02, 0.045), skip="+z -z")
F.prop("counter", s, 30, 70)

black = plain("till-plastic", (0.020, 0.021, 0.023), 0.45, grain=0.0004, scale=160, weight=0.6, bevel=0.002)
m = Mat("till-screen")
p = m.picture("screen-till.webp")
smear = m.ramp(m.noise(26, 5, 0.7), (0.35, 0.0), (0.75, 1.0))
screen = m.finish(m.mix(m.math("MULTIPLY", smear, 0.10), p, (0.45, 0.45, 0.45)), m.ramp(smear, (0.0, 0.06), (1.0, 0.24)), weight=1.4)
s = Shape()
s.box((0.20, 0.19, 0.018), black, (0, 0.02, 0.009), 0.005, skip="-z")
with s.at(0, 0.045, 0.016, rot=(-14, 0, 0)):
    s.box((0.075, 0.028, 0.15), black, (0, 0, 0.07), 0.005, skip="-z")
with s.at(0, 0.005, 0.205, rot=(-24, 0, 0)):
    s.box((0.335, 0.030, 0.262), black, (0, 0.0, 0), 0.006)
    s.grid(lambda u, v: ((u - 0.5) * 0.300, -0.0158, (v - 0.5) * 0.226), 1, 1, screen, (0.300, 0.226))
    s.box((0.090, 0.016, 0.034), black, (0.0, 0.022, 0.085), 0.003)  # the customer's little display
s.tube([(0.05, 0.10, 0.012), (0.09, 0.15, 0.006), (0.16, 0.17, 0.005), (0.23, 0.15, 0.005)], 0.0035, 5, black, caps=False)
F.prop("till", s, 40, 40)
s = Shape()  # a card reader on its cradle
with s.at(0, 0, 0.022, rot=(16, 0, 0)):
    s.box((0.074, 0.150, 0.024), black, (0, 0, 0.008), 0.006)
    s.box((0.058, 0.055, 0.002), plain("reader-screen", (0.10, 0.16, 0.20), 0.1, weight=0.8), (0, 0.036, 0.0205), 0.0005, skip="-z")
    keys = plain("keys", (0.30, 0.31, 0.32), 0.6, weight=0.8)
    for i in range(9):
        s.box((0.013, 0.0085, 0.003), keys, ((i % 3 - 1) * 0.0185, -0.012 - (i // 3) * 0.0145, 0.021), skip="-z")
F.prop("card-reader", s, 40, 12)

m = Mat("lucky-cat")
c = m.coord()
x, y, z = m.xyz(c)
face_at = m.node("CombineXYZ", {0: m.math("ADD", m.math("DIVIDE", x, 0.100), 0.5), 1: m.math("ADD", m.math("DIVIDE", m.math("SUBTRACT", z, 0.131), 0.100), 0.5), 2: 0.0}).outputs[0]
face = m.picture("cat-face.webp", face_at, extend="CLIP")
on_face = m.math("MULTIPLY", m.math("LESS_THAN", y, -0.012), m.math("MULTIPLY", m.math("GREATER_THAN", z, 0.0985), m.math("LESS_THAN", m.math("ABSOLUTE", x), 0.046)))
white_c = m.mix(m.ramp(m.noise(40, 3, coord=c), (0.3, 0.0), (0.7, 1.0)), (0.72, 0.70, 0.64), (0.80, 0.79, 0.74))
base = m.mix(on_face, white_c, m.mix(1.0, white_c, face, "MULTIPLY"))
patch = m.math("MULTIPLY", m.math("GREATER_THAN", y, 0.0), m.ramp(m.noise(17, 1, coord=c), (0.53, 0.0), (0.55, 1.0)))
base = m.mix(patch, base, (0.42, 0.16, 0.03))
base = m.mix(m.math("MULTIPLY", m.cavity(0.01), 0.6), base, (0.25, 0.2, 0.15))
porcelain = m.finish(m.dusty(base, 0.3), 0.13, normal=m.bump(m.noise(60, 2, coord=c), 0.0006, 0.4), weight=1.5)
cat_red = plain("cat-red", (0.45, 0.015, 0.012), 0.22, weight=1.2)
gold = plain("cat-gold", (0.72, 0.42, 0.10), 0.28, 0.9, weight=1.4, grain=0.0006, scale=60)


def ball(s, x, y, z, rx, ry, rz, mat, n=14, m=8, rot=(0, 0, 0)):
    with s.at(x, y, z, rot=rot, scale=(rx, ry, rz)), s.density((rx + rz) / 2):
        s.lathe([(math.sin(math.pi * k / m) if 0 < k < m else 0, -math.cos(math.pi * k / m)) for k in range(m + 1)], n, mat, disc=False)


s = Shape()
ball(s, 0, 0.004, 0.052, 0.054, 0.046, 0.058, porcelain, 16, 8)
ball(s, 0, -0.002, 0.128, 0.0500, 0.0425, 0.0420, porcelain, 18, 10)
for side in (-1, 1):
    ball(s, side * 0.030, -0.030, 0.013, 0.018, 0.026, 0.013, porcelain, 10, 5)
    with s.at(side * 0.029, 0.0, 0.158, rot=(0, side * 16, 0)):
        s.lathe([(0.0155, 0.0), (0.0110, 0.016), (0, 0.027)], 8, porcelain, disc=False)
        s.grid(lambda u, v: ((u - 0.5) * 0.016 * (1 - v * 0.9), -0.0148 + 0.0135 * v, 0.003 + 0.018 * v), 2, 1, cat_red, (0.016, 0.02))
s.tube([(-0.044, -0.010, 0.075), (-0.062, -0.016, 0.098), (-0.063, -0.018, 0.135), (-0.058, -0.021, 0.158)], [0.0145, 0.0135, 0.0130, 0.0125], 9, porcelain)
ball(s, -0.057, -0.026, 0.166, 0.0150, 0.0155, 0.0150, porcelain, 10, 6)
s.tube([(0.044, -0.012, 0.072), (0.046, -0.036, 0.058), (0.026, -0.050, 0.050)], [0.0135, 0.0130, 0.0125], 8, porcelain)
s.lathe([(0.0425, 0.0865), (0.0440, 0.0905), (0.0425, 0.0945)], 16, cat_red, disc=False)
ball(s, 0, -0.043, 0.0855, 0.0075, 0.0075, 0.0075, gold, 8, 5)
with s.at(0.006, -0.0535, 0.046, rot=(4, 0, 6), scale=(1, 1, 1)):
    with s.at(rot=(90, 0, 0)):
        s.lathe([(0.0205, 0.0), (0.0205, 0.0040), (0.0185, 0.0052)], 14, gold, disc=False, squash=lambda x, y, z: (x * 0.78, y))
        s.lathe([(0.0185, 0.0052), (0.0165, 0.0040), (0, 0.0040)], 14, gold, disc=True, squash=lambda x, y, z: (x * 0.78, y))
s.lathe([(0.052, -0.006), (0.056, -0.004), (0.056, 0.004), (0.050, 0.006)], 16, cat_red, disc=False)
F.prop("lucky-cat", s, 50, 60)

coins = plain("coins", (0.78, 0.66, 0.42), 0.38, 0.8, vary=0.35, scale=260, weight=0.8, grain=0.002)
s = Shape()
s.lathe([(0.036, 0.004), (0.0375, 0.030), (0.022, 0.036), (0, 0.040)], 12, coins, disc=False)
for i in range(7):
    a = i * 2.4
    with s.at(0.018 * math.cos(a), 0.018 * math.sin(a), 0.037 - i * 0.0002, rot=(20 * math.sin(a * 3), 17 * math.cos(a * 2), 0)):
        s.lathe([(0.0115, 0.0), (0.0115, 0.0018)], 8, coins, disc=False)
        s.lathe([(0.0115, 0.0018), (0, 0.0018)], 8, coins, disc=True)
s.lathe([(0.0375, 0.0), (0.0400, 0.005), (0.0400, 0.085), (0.0350, 0.097), (0.0360, 0.110), (0.0345, 0.110)], 14, clear, disc=False)
F.prop("tip-jar", s, 40, 20)

# Boxes for taking away, folded flat and stacked, and a spike of paid bills.
card = plain("carton", (0.46, 0.33, 0.20), 0.85, vary=0.12, grain=0.0004, scale=90, weight=0.45)
s = Shape()
for i in range(5):
    with s.at(rng.uniform(-0.004, 0.004), rng.uniform(-0.004, 0.004), i * 0.0305, rot=(0, 0, rng.uniform(-5, 5))):
        s.box((0.17, 0.13, 0.029), card, (0, 0, 0.0145), 0.003, skip="-z")
F.prop("cartons", s, 30, 20)

g = F.group("bistro-counter-till", "Till counter: screen, card reader, lucky cat, tips, stacked cups and bowls", ["bistro", "fast_food", "cafe"], 1.20, 0.55, "floor")
g.add("counter", 0, 0)
g.add("till", 0.130, -0.030, TOP, turn=-38)
g.add("card-reader", 0.330, 0.165, TOP, turn=17)
g.add("lucky-cat", -0.175, 0.150, TOP + 0.006, turn=-6)
g.add("tip-jar", -0.040, 0.185, TOP, turn=5)
for x, y, count in ((-0.300, -0.05, 2), (-0.372, -0.035, 3), (-0.335, 0.028, 2)):
    for i in range(count):
        g.add("cup", x + rng.uniform(-0.002, 0.002), y + rng.uniform(-0.002, 0.002), TOP + i * 0.0885, turn=rng.uniform(0, 360), tint=rng.uniform(0.88, 1.06))
for i in range(4):
    part = ("bottom", "mid", "mid", "top")[i]
    g.add(f"bowl-tenmoku-{part}", -0.480 + rng.uniform(-0.002, 0.002), 0.110, TOP + i * 0.0275, turn=rng.uniform(0, 360), tilt=(rng.uniform(-1, 1), 0), tint=rng.uniform(0.9, 1.1))
g.add("cartons", 0.480, -0.060, TOP, turn=8)
g.add("bottle-soy", 0.470, 0.150, TOP, turn=-20)

# ------------------------------------------------------------ pendant lamp

enamel = plain("enamel-green", (0.020, 0.075, 0.055), 0.16, vary=0.06, scale=20, weight=0.55, bevel=0.0015, worn=(0.02, 0.018, 0.016), dirt=0.3)
inside_white = plain("enamel-white", (0.80, 0.78, 0.72), 0.22, vary=0.04, scale=20, weight=0.5)
brass = plain("brass", (0.62, 0.42, 0.16), 0.3, 1.0, weight=0.5, vary=0.2, worn=(0.75, 0.58, 0.28))
flex = plain("flex", (0.03, 0.028, 0.026), 0.8, weight=0.4)
bulb = plain("bulb", (1.0, 0.80, 0.50), 0.3, vary=0.0, weight=0.5, dirt=0.0)
s = Shape()
s.lathe([(0.045, -0.022), (0.047, -0.004), (0.047, 0.0)], 14, brass, disc=False)
s.lathe([(0.004, -0.028), (0.045, -0.022)], 14, brass, disc=True)
s.tube([(0, 0, -0.62), (0.0015, 0.001, -0.42), (-0.001, 0, -0.2), (0, 0, -0.02)], 0.0034, 5, flex, caps=False)
s.lathe([(0.0385, -0.705), (0.0375, -0.690), (0.031, -0.680), (0.031, -0.655), (0.018, -0.632), (0.006, -0.610)], 14, brass, disc=False)
shade = [(0.034, -0.700), (0.070, -0.712), (0.120, -0.745), (0.158, -0.795), (0.176, -0.856)]
s.lathe([(0.180, -0.866), (0.1825, -0.861), (0.176, -0.856)], 30, enamel, disc=False)
s.lathe(list(reversed(shade)), 30, enamel, disc=False)
s.lathe([(r - 0.0015, z - 0.0015) for r, z in shade] + [(0.180, -0.866)], 30, inside_white, disc=False)
s.lathe([(0, -0.838), (0.022, -0.832), (0.030, -0.808), (0.024, -0.780), (0.014, -0.755), (0.014, -0.715)], 12, bulb, disc=False)
F.prop("lamp", s, 40, 130)
g = F.group("bistro-lamp", "Enamel pendant lamp; the bulb is 0.81 m below the ceiling rose", ["bistro", "restaurant", "cafe", "pub"], 0.37, 0.37, "")
g.add("lamp", 0, 0)

F.build()
