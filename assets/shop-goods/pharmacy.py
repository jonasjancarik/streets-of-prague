"""Pharmacy window: cartons, creams, old jars and a mortar. See kit.py for how to run it."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape, glass
from stuff import glaze, paper, plain, surface

F = Family("pharmacy", 2048)
rng = random.Random(23)

# ------------------------------------------------------------ cartons

SIZE = {}


def carton(name, w, h, d, edge, gloss=0.30, flap=True):
    """A folded carton standing on z = 0, its picture towards -Y."""
    front = paper(f"box-{name}", f"rx-{name}.webp", gloss, weight=1.5, relief=0.0001)
    side = plain(f"side-{name}", edge, gloss + 0.04, weight=0.5, bevel=0.0006, worn=(0.62, 0.60, 0.55), scale=90, grain=0.0001)
    s = Shape()
    s.box((w, d, h), side, (0, 0, h / 2), 0.0007, faces={"-y": front, "+y": side})
    if flap:  # the tuck flap's line across the top
        s.grid(lambda u, v: ((u - 0.5) * (w - 0.006), -d / 2 + 0.004 + 0.0012 * v, h + 0.0003), 1, 1, plain("slit", (0.05, 0.05, 0.05), 0.9, weight=0.2), (w, 0.001))
    F.prop(f"carton-{name}", s, 35, 10)
    SIZE[name] = (w, h, d)


carton("tea", 0.090, 0.120, 0.055, (0.36, 0.52, 0.24))
carton("pastilles", 0.104, 0.052, 0.022, (0.010, 0.060, 0.030))
carton("vitamin", 0.062, 0.093, 0.050, (0.80, 0.13, 0.005))
carton("plasters", 0.105, 0.070, 0.028, (0.10, 0.45, 0.80))
carton("gel", 0.165, 0.055, 0.042, (0.72, 0.72, 0.70))
carton("spray", 0.046, 0.092, 0.040, (0.01, 0.42, 0.45))

# ------------------------------------------------------------ bottles and jars

white = plain("hdpe", (0.74, 0.74, 0.71), 0.34, weight=0.8, grain=0.0002)
sun = plain("cream-cap", (0.78, 0.42, 0.01), 0.32, weight=0.7)
s = Shape()
s.loft(0.068, 0.036, 0.017, [(0.003, 0.0), (0.0, 0.004), (0.0, 0.128), (0.004, 0.140), (0.010, 0.146)], white, 4)
s.loft(0.050, 0.030, 0.0145, [(0.0, 0.1455), (0.0, 0.176), (0.002, 0.179)], sun, 4)
s.grid(lambda u, v: ((u - 0.5) * 0.046, (v - 0.5) * 0.026, 0.179), 1, 1, sun, (0.046, 0.026))
cream = paper("cream-label", "rx-cream.webp", 0.30, weight=1.5, relief=0.0)
s.grid(lambda u, v: ((u - 0.5) * 0.062, -0.0183 + 0.0008 * (2 * abs(u - 0.5)) ** 4, 0.016 + 0.108 * v), 4, 1, cream, (0.062, 0.108))
F.prop("cream", s, 45, 40)

# A jar of ointment: the round label is its lid.
lid = paper("ointment-lid", "rx-ointment.webp", 0.32, weight=1.5, relief=0.0)
green = plain("ointment-rim", (0.020, 0.085, 0.035), 0.35, weight=0.6)
s = Shape()
s.lathe([(0.030, 0.0), (0.0325, 0.003), (0.0325, 0.022)], 26, white, disc=False)
s.lathe([(0.0350, 0.021), (0.0355, 0.023), (0.0355, 0.0375), (0.0345, 0.0390)], 26, green, disc=False)
s.lathe([(0.0345, 0.0390), (0.020, 0.0390), (0, 0.0390)], 26, lid, disc=True, turn=0.0)
F.prop("ointment", s, 40, 24)

amber = glass("amber", (0.20, 0.062, 0.006), 0.80)
cork = plain("cork", (0.46, 0.30, 0.155), 0.9, vary=0.35, weight=0.7, grain=0.0006, scale=420)
written = paper("labels", "rx-labels.webp", 0.7, weight=1.5)


def named(s, r, z0, z1, arc, which, proud):
    """One of the four labels in the picture, wrapped round a jar."""
    col, row, r0 = which % 2, 1 - which // 2, r + proud

    def at(u, v):
        a = math.radians(-90 - arc / 2 + arc * u)
        return r0 * math.cos(a), r0 * math.sin(a), z0 + (z1 - z0) * v
    s.grid(at, 8, 1, written, (math.radians(arc) * r0, z1 - z0), art=(col / 2 + 0.004, row / 2 + 0.006, col / 2 + 0.496, row / 2 + 0.494))


for which, name, r, h in ((2, "large", 0.043, 0.150), (3, "small", 0.031, 0.108)):
    s = Shape()
    s.lathe([(r * 0.9, 0.0), (r, 0.004), (r, h * 0.62), (r * 0.86, h * 0.72), (r * 0.42, h * 0.80), (r * 0.40, h * 0.93), (r * 0.50, h * 0.94), (r * 0.50, h * 0.985), (r * 0.36, h)], 22, amber, disc=False)
    s.lathe([(r * 0.35, h * 0.86), (r * 0.37, h), (r * 0.40, h * 1.09), (0, h * 1.10)], 14, cork, disc=False)
    named(s, r, h * 0.13, h * 0.50, 110, which, 0.0006)
    F.prop(f"flask-{name}", s, 45, 40)

# Porcelain jars from the old dispensary, blue bands and a lid with a knob.
china = glaze("china", (0.72, 0.71, 0.66), rim=(0.62, 0.59, 0.52), rough=0.11, weight=1.0, crackle=True)
blue = glaze("china-blue", (0.020, 0.055, 0.230), rim=(0.06, 0.12, 0.34), rough=0.12, weight=0.7)
gold = surface("gilt", "tex-steel.webp", (0.72, 0.46, 0.14), 0.2, (0.22, 0.4), 1.0, relief=0.0001, weight=0.5)
for which, name, r, h in ((0, "tall", 0.056, 0.205), (1, "low", 0.050, 0.150)):
    s = Shape()
    foot, top = 0.020, h * 0.80
    s.lathe([(r * 0.86, 0.0), (r * 0.92, 0.006), (r * 0.80, 0.013), (r * 0.80, foot)], 30, blue, disc=False)
    s.lathe([(r * 0.80, foot), (r * 0.97, foot + 0.016), (r, foot + 0.034), (r, top - 0.026), (r * 0.94, top - 0.010)], 30, china, disc=False)
    s.lathe([(r * 0.94, top - 0.010), (r * 0.86, top)], 30, blue, disc=False)
    s.lathe([(r * 0.96, top + 0.0005), (r * 0.99, top + 0.004), (r * 0.94, top + 0.009), (r * 0.62, top + 0.022), (r * 0.22, top + 0.028)], 30, china, disc=False)
    s.lathe([(r * 0.22, top + 0.028), (r * 0.14, top + 0.032), (r * 0.24, top + 0.040), (r * 0.18, top + 0.048), (0, top + 0.051)], 16, gold, disc=False)
    for z in (foot + 0.036, top - 0.030):
        s.label(r, z, z + 0.0022, 360, gold, segs=30, proud=0.0004)
    middle, tall = (foot + top + 0.008) / 2, 0.050 if which == 0 else 0.032
    s.label(r, middle - tall / 2 - 0.0025, middle + tall / 2 + 0.0025, 96, blue, segs=8, proud=0.0004)
    named(s, r, middle - tall / 2, middle + tall / 2, 90, which, 0.0009)
    F.prop(f"jar-{name}", s, 40, 60)

# A brass mortar and pestle.
brass = surface("brass", "tex-steel.webp", (0.60, 0.38, 0.13), 0.20, (0.22, 0.42), 1.0, relief=0.0002, weight=1.0, dirt=1.0)
s = Shape()
s.lathe([(0.046, 0.0), (0.048, 0.005), (0.040, 0.012), (0.034, 0.022), (0.046, 0.038), (0.052, 0.070), (0.055, 0.088), (0.064, 0.100), (0.064, 0.104)], 30, brass, disc=False)
s.lathe([(0.064, 0.104), (0.058, 0.102), (0.050, 0.084), (0.040, 0.050), (0.0, 0.040)], 30, brass, disc=False)
for x in (-1, 1):
    s.tube([(x * 0.050, 0, 0.060), (x * 0.066, 0, 0.062), (x * 0.069, 0, 0.074), (x * 0.054, 0, 0.082)], 0.0055, 8, brass)
with s.at(0.010, -0.004, 0.050, rot=(12, 24, 0)):
    s.lathe([(0.0, 0.0), (0.014, 0.004), (0.016, 0.014), (0.008, 0.030), (0.0065, 0.110), (0.011, 0.122), (0.010, 0.134), (0.0, 0.140)], 14, brass, disc=False)
F.prop("mortar", s, 40, 80)

# ------------------------------------------------------------ stand and show card

lacquer = surface("lacquer", "tex-paint-wood.webp", (0.66, 0.65, 0.60), 0.6, (0.30, 0.5), relief=0.0003, weight=0.6, contrast=0.35, worn=(0.46, 0.36, 0.23), dust=0.1)
for name, w, d, h in (("back", 0.90, 0.17, 0.150), ("front", 0.52, 0.13, 0.070)):
    s = Shape()
    s.box((w, d, 0.016), lacquer, (0, 0, h - 0.008), 0.002, cuts=(4, 1, 1))
    s.box((w - 0.010, 0.014, h - 0.016), lacquer, (0, -d / 2 + 0.010, (h - 0.016) / 2), skip="+x -x +z -z")
    for x in (-1, 1):
        s.box((0.016, d - 0.004, h - 0.016), lacquer, (x * (w / 2 - 0.008), 0, (h - 0.016) / 2), 0.0015, skip="+z -z")
    F.prop(f"step-{name}", s, 35, 20)

show = paper("show-card", "rx-card.webp", 0.55, weight=1.3)
board = plain("card-white", (0.66, 0.63, 0.55), 0.85, weight=0.4)
s = Shape()
with s.at(rot=(-12, 0, 0)):
    s.box((0.200, 0.004, 0.300), board, (0, 0, 0.150), 0.0006, faces={"-y": show})
with s.at(0, 0.100, 0, rot=(10, 0, 0)):
    s.box((0.070, 0.002, 0.195), board, (0, 0, 0.0975))
F.prop("show-card", s, 35, 14)

# ------------------------------------------------------------ the window

g = F.group("pharmacy-remedies", "Cartons in steps, creams, old jars, a mortar and a card about colds", ["pharmacy", "chemist", "herbalist", "health_and_beauty"], 0.98, 0.49)


def put(name, x, y, z, turn=0, tilt=(0, 0), scale=1.0, tint=None):
    g.add(name, x, y, z, turn=turn + rng.uniform(-2.5, 2.5), tilt=tilt, scale=scale, tint=tint or rng.uniform(0.94, 1.0))


g.add("step-back", 0, 0.100)
B, M = 0.150, 0.070
g.add("step-front", 0.140, 0.265, turn=1)
put("jar-tall", -0.390, 0.095, B, 6)
put("jar-low", -0.270, 0.105, B, -8)
g.add("show-card", -0.130, 0.120, B, turn=4)
for k, (x, n) in enumerate(((0.030, 2), (0.126, 2), (0.224, 1))):  # tea, stacked
    for i in range(n):
        put("carton-tea", x + rng.uniform(-0.003, 0.003), 0.095 + rng.uniform(-0.003, 0.003), B + i * 0.1204, -2)
put("flask-large", 0.322, 0.090, B, 14)
put("flask-small", 0.402, 0.110, B, -20)
for i, x in enumerate((-0.080, -0.010, 0.060)):
    put("carton-vitamin", x, 0.262, M, 3)
put("carton-vitamin", -0.043, 0.262, M + 0.0934, -4)
for i, x in enumerate((0.150, 0.206, 0.262, 0.318)):
    put("carton-spray", x, 0.262, M, -3)
put("mortar", -0.390, 0.265, 0, 25)
for x, y, t in ((-0.285, 0.300, 8), (-0.205, 0.292, -5), (-0.246, 0.372, 4)):
    put("cream", x, y, 0, t)
# Ointment: two lying in a stack, one leaning on them with its lid to the street.
put("ointment", -0.390, 0.410, 0, 10)
put("ointment", -0.388, 0.408, 0.0393, 60)
g.add("ointment", -0.310, 0.432, 0.0335, turn=90, tilt=(74, 0), pivot=(0, 0, 0.0195))
for i in range(3):
    put("carton-gel", -0.095 + rng.uniform(-0.005, 0.005), 0.405 + rng.uniform(-0.003, 0.003), i * 0.0553, 2)
for i in range(3):
    put("carton-plasters", 0.075 + rng.uniform(-0.003, 0.003), 0.372 + i * 0.030, 0, -3)
for k, x in enumerate((0.205, 0.320)):
    for i in range(3 - k):
        put("carton-pastilles", x + rng.uniform(-0.004, 0.004), 0.400 + rng.uniform(-0.002, 0.002), i * 0.0523, 1)
put("carton-tea", 0.432, 0.330, 0, -14)
put("carton-pastilles", 0.425, 0.425, 0, -12)

F.rounds = ("ointment", "jar", "mortar", "flask")
F.build()
