"""Bistro and restaurant windows: see kit.py for how to run it and what comes out."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape, glass
from stuff import cloth, plain, wood
import tableware

F = Family("bistro", 2048)

tableware.steamers(F)
tableware.bowls(F)
tableware.sauces(F)
tableware.snake_plant(F)

# ------------------------------------------------------------ slate, riser, cloth

m = Mat("slate")
p = m.tone(m.picture("menu-lunch.webp"), val=1.2)
slate = m.finish(p, m.ramp(m.grey(p), (0.05, 0.66), (0.5, 0.95)), normal=m.bump(m.noise(500, 3), 0.0002, 0.5), weight=1.9)
frame_h = wood("frame-h", "tex-wood-walnut.webp", 0.40, "x", sat=0.9, val=1.35, wear=0.5)
frame_v = wood("frame-v", "tex-wood-walnut.webp", 0.40, "z", (0.2, 0.1, 0), sat=0.9, val=1.35, wear=0.5)
chalk = plain("chalk", (0.80, 0.80, 0.76), 0.95, weight=0.6)
W, T, B, D = 0.275, 0.385, 0.024, 0.016
s = Shape()
with s.at(0, 0, 0.012, rot=(-11, 0, 0)):
    s.grid(lambda u, v: ((u - 0.5) * (W - 2 * B + 0.004), -0.004, B - 0.002 + v * (T - 2 * B + 0.004)), 1, 1, slate, (W - 2 * B, T - 2 * B))
    s.box((W - 2 * B + 0.004, 0.003, T - 2 * B + 0.004), frame_h, (0, 0.0, T / 2), skip="-y")
    for z in (B / 2, T - B / 2):
        s.box((W, D, B), frame_h, (0, -0.002, z), 0.0025)
    for x in (-1, 1):
        s.box((B, D - 0.001, T - 2 * B), frame_v, (x * (W - B) / 2, -0.002, T / 2), 0.0025, skip="+z -z")
    s.box((W * 0.86, 0.020, 0.007), frame_h, (0, -0.019, 0.012), 0.0015)
    with s.at(0.035, -0.021, 0.0205, rot=(0, 90, 7)):
        s.tube([(0, 0, -0.022), (0, 0, 0.022)], 0.005, 8, chalk)
    with s.at(-0.062, -0.0195, 0.0205, rot=(0, 90, -14)):
        s.tube([(0, 0, -0.012), (0, 0, 0.012)], 0.005, 8, chalk)
    with s.at(0, 0.008, T * 0.72, rot=(24, 0, 0)):  # the strut behind
        s.box((0.03, 0.008, T * 0.76), frame_v, (0, 0.003, -T * 0.375), 0.0015)
F.prop("slate", s, 35, 34)

top_wood = wood("riser", "tex-wood-walnut.webp", 0.5, "x", val=1.7, sat=1.05, wear=0.35, rough=(0.30, 0.5))
end_wood = wood("riser-end", "tex-wood-walnut.webp", 0.5, "z", (0.3, 0.2, 0), val=1.6, sat=1.05, wear=0.35, rough=(0.30, 0.5))
s = Shape()
with s.density(0.8):
    s.box((0.44, 0.215, 0.020), top_wood, (0, 0, 0.120), 0.0022, cuts=(8, 4, 1), skip="-z")
    for x in (-0.175, 0.175):
        s.box((0.018, 0.185, 0.110), end_wood, (x, 0, 0.055), 0.0015, skip="+z -z")
    s.box((0.332, 0.014, 0.045), top_wood, (0, -0.052, 0.082), 0.0015, skip="+x -x")
F.prop("riser", s, 35, 26)

indigo = cloth("indigo", (0.030, 0.052, 0.125), (0.010, 0.016, 0.045), threads=1100, stripe=(
    lambda m: m.math("LESS_THAN", m.math("ABSOLUTE", m.math("SUBTRACT", m.math("ABSOLUTE", m.xyz()[0]), 0.178)), 0.004), (0.52, 0.49, 0.41)))
rng = random.Random(4)


L, FOLD = 0.42, 0.055


def runner(u, v):
    """A cloth laid down in a hurry: one end turned back on itself, the front edge wavy."""
    along, y = u * L, (v - 0.5) * 0.20
    x, z = along - L / 2, 0.0045
    if along < FOLD:  # the turned-back end lies on top
        x, z = 2 * FOLD - along - L / 2 + 0.004 * math.sin(v * 5), 0.0125 + 0.003 * math.sin(v * 9)
    elif along < FOLD + 0.012:
        z = 0.0075
    front = max(0.0, 1 - v * 3.2)
    z += 0.0014 * math.sin(x * 31 + y * 9) + front * (0.0055 + 0.0055 * math.sin(x * 47 + 1.2))
    return x + 0.004 * math.sin(y * 30), y + 0.0055 * math.sin(x * 23 + 0.4) * (1.2 - v), z


s = Shape()
stops = [0, 0.065, FOLD / L, (FOLD + 0.012) / L] + [0.16 + 0.84 * k / 11 for k in range(1, 12)]
across = [0, 0.12, 0.3, 0.55, 0.8, 1]
with s.density(0.75):
    s.grid(lambda u, v: runner(stops[round(u * (len(stops) - 1))], across[round(v * 5)]), len(stops) - 1, 5, indigo, (L, 0.20))
    # The hem gives the edge its thickness.
    s.grid(lambda u, v: tuple(a - (0.0028 * (1 - v) if k == 2 else 0) for k, a in enumerate(runner(stops[round(u * (len(stops) - 1))], 0))),
           len(stops) - 1, 1, indigo, (L, 0.003))
F.prop("runner", s, 60, 12)

# A ring that a wet cup left on the sill.
stain = glass("stain", (0.10, 0.05, 0.02), 0.30)
s = Shape()
s.grid(lambda u, v: ((0.0285 + 0.0032 * v) * math.cos(u * 5.4), (0.0285 + 0.0032 * v) * math.sin(u * 5.4), 0.0022), 22, 1, stain, (0.16, 0.003), flip=True)
F.prop("ring", s, 60, 0)

# ------------------------------------------------------------ groups

g = F.group("bistro-noodles", "Noodle bar: steamers, bowls, sauces, a snake plant and a chalked lunch menu",
            ["bistro", "restaurant", "fast_food", "asian"], 0.96, 0.49)
rng = random.Random(11)
g.add("pot", -0.385, 0.150, turn=20)
for i, (kind, a, r, lean) in enumerate(((0, 10, 0.012, 2), (0, 130, 0.022, 7), (0, 250, 0.024, 8), (1, 75, 0.034, 6), (1, 185, 0.030, 10), (1, 285, 0.036, 9),
                                        (2, 215, 0.052, 17), (2, 270, 0.050, 13), (2, 150, 0.049, 15), (2, 335, 0.045, 4))):
    k = rng.uniform(0.86, 1.1)
    t = math.radians(a)
    shade = rng.uniform(0.8, 1.05)
    # A leaf bends towards its own -Y after the turn, so face that outwards.
    g.add(f"leaf-{kind}", -0.385 + r * math.cos(t), 0.150 - r * math.sin(t), 0.134, turn=a + rng.uniform(75, 105) - 180,
          tilt=(lean * math.sin(t), lean * math.cos(t)), scale=k, tint=(shade, shade * rng.uniform(0.95, 1.02), shade * 0.95))
g.add("riser", -0.055, 0.125)
top, H = 0.130, 0.056  # the stand, and one steamer tier
x, y = -0.150, 0.120
g.add("tier-b", x, y, top, turn=14)
g.add("tier-a", x + 0.002, y - 0.001, top + H, turn=-21, tint=(0.95, 0.93, 0.9))
g.add("tier-b", x - 0.002, y + 0.002, top + 2 * H, turn=52, tint=1.05)
g.add("steamer-lid", x + 0.001, y, top + 3 * H, turn=8)
g.add("bottle-soy", 0.012, 0.095, top, turn=6)
g.add("bottle-soy", 0.079, 0.080, top, turn=-17, tint=0.94)
g.add("bottle-chilli", 0.052, 0.168, top, turn=11)
g.add("bottle-vinegar", 0.122, 0.150, top, turn=-9)
g.add("runner", -0.030, 0.365, turn=-3)
z = 0.0055


def stack(g, kind, count, x, y, z, pitch, light=(0.93, 1.03), slip=0.0):
    for i in range(count):
        if i == count - 1:  # the last one was put back carelessly
            x, z = x + slip, z + slip * 0.35
        part = "bottom" if i == 0 else "top" if i == count - 1 else "mid"
        g.add(f"bowl-{kind}-{part}", x + rng.uniform(-0.0012, 0.0012), y + rng.uniform(-0.0012, 0.0012), z + i * pitch,
              turn=rng.uniform(0, 360), tilt=(rng.uniform(-0.9, 0.9), rng.uniform(-0.9, 0.9)), tint=rng.uniform(*light))


stack(g, "wave", 4, -0.125, 0.362, z, 0.0275)
stack(g, "tenmoku", 3, 0.078, 0.372, z, 0.0275, (0.9, 1.1), slip=0.007)
stack(g, "celadon", 4, 0.232, 0.395, 0, 0.0185, (0.9, 1.05))
g.add("cup", -0.300, 0.375, turn=30)
for i in range(9):
    a, lean = i * 2.4 + rng.uniform(-0.3, 0.3), rng.uniform(5, 11)
    # Each leans on the rim, its foot against the far side.
    g.add("chopstick-dark" if i % 3 else "chopstick-pale", -0.300 - 0.016 * math.cos(a), 0.375 + 0.016 * math.sin(a), 0.006,
          turn=rng.uniform(0, 90), tilt=(lean * math.sin(a), lean * math.cos(a)), tint=rng.uniform(0.85, 1.2))
for i in range(2):
    g.add("chopstick-pale", 0.300 + i * 0.012, 0.452 - i * 0.004, 0.0042, tilt=(0, -90), turn=45, tint=1.0 - 0.06 * i)
g.add("ring", 0.395, 0.405)
g.add("slate", 0.335, 0.155, turn=-9)

F.rounds = ("bowl", "cup", "tier")
F.build()
