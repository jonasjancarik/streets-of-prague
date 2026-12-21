"""Bistro and restaurant windows: see kit.py for how to run it and what comes out."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape, glass
from stuff import bottle, cloth, glaze, leaf, paper, plain, soil, wood

F = Family("bistro", 2048)

# ------------------------------------------------------------ bamboo steamers

def bamboo(name, colour, weight=1.0, stitched=False):
    m = Mat(name)
    c = m.coord()
    flat = m.xyz(m.coord(kind="UV"))
    # Fibres run round the hoop.
    round_ = m.node("CombineXYZ", {0: m.math("MULTIPLY", flat[0], 0.7 if not stitched else 0.05), 1: m.xyz(c)[2], 2: 0.0}).outputs[0]
    fibre = m.noise(1, 5, 0.65, coord=m.node("Mapping", {"Vector": round_, "Scale": (14, 900, 1)}).outputs[0])
    broad = m.noise(1, 3, coord=m.node("Mapping", {"Vector": round_, "Scale": (9, 60, 1)}).outputs[0])
    base = m.mix(m.math("ADD", m.math("MULTIPLY", fibre, 0.55), m.math("MULTIPLY", broad, 0.45)),
                 tuple(v * 0.45 for v in colour), tuple(min(1, v * 1.25) for v in colour))
    steam = m.ramp(m.math("ADD", m.xyz(c)[2], m.math("MULTIPLY", m.noise(24, 3, coord=c), 0.02)), (0.010, 0.0), (0.030, 1.0))
    base = m.mix(m.math("MULTIPLY", m.math("SUBTRACT", 1.0, steam), 0.5), base, tuple(v * 0.35 for v in colour))
    height = fibre
    if stitched:
        # Three pairs of cane stitches through the overlap.
        ties = m.math("GREATER_THAN", m.math("PINGPONG", m.math("SUBTRACT", m.math("PINGPONG", m.math("MULTIPLY", flat[0], 3), 0.5), 0.28), 0.12), 0.055)
        hole = m.math("GREATER_THAN", m.math("ABSOLUTE", m.math("SUBTRACT", flat[1], 0.5)), 0.40)
        tie = m.math("MULTIPLY", ties, m.math("SUBTRACT", 1.0, hole))
        base = m.mix(tie, base, (0.43, 0.26, 0.10))
        base = m.mix(m.math("MULTIPLY", m.math("MULTIPLY", ties, hole), 0.5), base, (0.05, 0.03, 0.012))
        height = m.math("ADD", fibre, m.math("MULTIPLY", tie, 6.0))
    base = m.mix(m.math("MULTIPLY", m.cavity(0.010), 0.45), base, tuple(v * 0.15 for v in colour))
    return m.finish(base, m.ramp(fibre, (0.3, 0.62), (0.7, 0.42)), normal=m.bump(height, 0.0003, 0.8, bevel=0.0012), weight=weight)


STRAW = (0.60, 0.38, 0.165)
hoop, tie = bamboo("bamboo", STRAW), bamboo("bamboo-tie", STRAW, 1.2, True)
hoop_old = bamboo("bamboo-old", (0.47, 0.265, 0.10))


def woven():
    m = Mat("bamboo-lid")
    p = m.picture("tex-bamboo-lid.webp")
    grey = m.grey(p)
    c = m.coord()
    p = m.tone(p, sat=0.86, val=0.80)
    p = m.mix(m.ramp(m.noise(22, 4, coord=c), (0.42, 0.0), (0.72, 0.55)), p, m.tone(p, val=0.5))
    p = m.mix(m.math("MULTIPLY", m.cavity(0.02), 0.7), p, m.tone(p, val=0.25))
    return m.finish(p, m.ramp(grey, (0.2, 0.7), (0.7, 0.45)), normal=m.bump(grey, 0.0016, 0.9), weight=1.1)


lid = woven()
R, H = 0.108, 0.056


def tier(mat, turn):
    s = Shape()
    n = 24
    r = R + 0.0035  # the two bands stand out from the wall
    s.lathe([(r, 0.0), (r, 0.014), (R, 0.0145)], n, mat, disc=False)
    with s.density(0.9):
        s.lathe([(R, 0.0145), (R, 0.0355)], n, mat)
    s.lathe([(R, 0.0355), (r, 0.036), (r, H), (R - 0.004, H)], n, mat, disc=False)
    for low, high, a in ((0.0008, 0.0132, turn), (0.0368, H - 0.0008, turn + 9)):
        s.label(R + 0.0035, low, high, 26, tie, 3, a, 0.0014)
    return s


F.prop("tier-a", tier(hoop, -70), 35, 48)
F.prop("tier-b", tier(hoop_old, -112), 35, 48)

s = Shape()
n = 24
s.lathe([(R + 0.005, 0.0), (R + 0.005, 0.0245), (R + 0.003, 0.0262), (R - 0.004, 0.0262), (R - 0.005, 0.0235)], n, hoop, disc=False)
s.lathe([(R - 0.005, 0.0235), (R * 0.72, 0.0278), (R * 0.36, 0.0312), (0, 0.0322)], n, lid, disc=True)
s.label(R + 0.005, 0.001, 0.024, 26, tie, 3, -58, 0.0014)
for a in (0, 1):  # a split-cane loop to lift it by
    with s.at(0, 0, 0.0305, rot=(0, 0, 38 + a * 9)):
        s.tube([(0.030 * math.cos(t), (a - 0.5) * 0.006, 0.015 * math.sin(t)) for t in (math.pi * k / 5 for k in range(6))], 0.0021, 4, hoop_old, caps=False)
F.prop("steamer-lid", s, 35, 56)

# ------------------------------------------------------------ bowls and cups

OUTSIDE = [(0.0325, 0.0), (0.0345, 0.0008), (0.0350, 0.0075), (0.052, 0.0150), (0.0735, 0.0330), (0.0865, 0.0540), (0.0925, 0.0755)]
INSIDE = [(0.0893, 0.0772), (0.0835, 0.0545), (0.0705, 0.0350), (0.0480, 0.0195), (0, 0.0150)]


def bowl(mat, k=1.0, tall=1.0, n=22, part="top", inside=None):
    """In a stack only the bottom one shows its foot and only the top one its inside."""
    def fit(points):
        return [(r * k, z * k * tall) for r, z in points]
    out, inner = fit(OUTSIDE if part in ("bottom", "one") else OUTSIDE[3:]), fit(INSIDE)
    n = round(n * 1.5) if part in ("top", "one") else n  # the free rim is the one that shows its corners
    whole = fit(OUTSIDE)
    total = sum(math.dist(a, b) for a, b in zip(whole, whole[1:]))
    seen = sum(math.dist(a, b) for a, b in zip(out, out[1:]))
    s = Shape()
    s.lathe(out, n, mat, disc=False)
    # The same picture falls on it whether or not the foot is there.
    s.art = [[(u, 1 - (1 - v) * seen / total) for u, v in f] for f in s.art]
    (r, z), (ri, zi) = out[-1], inner[0]
    s.lathe([(r, z), (r - 0.0008, z + 0.0018), (ri, zi), inner[1]], n, inside or mat, disc=False)
    if part in ("top", "one"):
        s.lathe(inner[1:], n, inside or mat, disc=True)
    return s


# A slight wobble from the wheel is in the glaze relief; each copy is turned and tinted.
wave = glaze("glaze-wave", (0.71, 0.72, 0.70), rim=(0.56, 0.55, 0.50), rough=0.11, clay=(0.62, 0.55, 0.46), foot=0.002, band="tex-seigaiha.webp", weight=1.5)
white = glaze("glaze-white", (0.71, 0.72, 0.70), rim=(0.56, 0.55, 0.50), rough=0.11, crackle=True)
tenmoku = glaze("glaze-tenmoku", (0.022, 0.012, 0.008), rim=(0.30, 0.115, 0.03), streak=0.4, rough=0.13, clay=(0.33, 0.20, 0.12), foot=0.010, weight=1.2)
celadon = glaze("glaze-celadon", (0.33, 0.43, 0.34), rim=(0.52, 0.52, 0.42), rough=0.12, clay=(0.40, 0.25, 0.16), foot=0.003, crackle=True, speck=(0.12, 0.09, 0.05), weight=1.2)
for part, far in (("bottom", 40), ("mid", 20), ("top", 44)):
    F.prop(f"bowl-wave-{part}", bowl(wave, part=part, inside=white), 50, far)
    F.prop(f"bowl-tenmoku-{part}", bowl(tenmoku, part=part), 50, far)
    F.prop(f"bowl-celadon-{part}", bowl(celadon, 0.66, 1.05, 16, part), 50, far * 0.6)

stone = glaze("glaze-stone", (0.50, 0.45, 0.37), rim=(0.32, 0.19, 0.10), speck=(0.10, 0.06, 0.035), rough=0.42, foot=0.008)
s = Shape()
s.lathe([(0.029, 0), (0.0335, 0.012), (0.0350, 0.045), (0.0342, 0.088)], 16, stone)
s.lathe([(0.0342, 0.088), (0.0332, 0.0895), (0.0312, 0.0885), (0.0312, 0.045)], 16, stone, disc=False)
F.prop("cup", s, 50, 20)

chop = {}
for key, colour, tip in (("dark", (0.045, 0.016, 0.010), (0.30, 0.02, 0.012)), ("pale", (0.55, 0.36, 0.17), (0.40, 0.24, 0.10))):
    m = Mat(f"chopstick-{key}")
    v = m.xyz()[2]
    band = m.math("GREATER_THAN", v, 0.172)
    grain = m.noise(1, 4, coord=m.coord(scale=(500, 500, 12)))
    base = m.mix(band, m.mix(grain, tuple(c * 0.6 for c in colour), colour), tip)
    chop[key] = m.finish(base, 0.32 if key == "dark" else 0.55, normal=m.bump(grain, 0.0002, 0.5, bevel=0.0008), weight=0.8)
    s = Shape()
    s.tube([(0, 0, 0), (0, 0, 0.225)], [0.0019, 0.0041], 4, chop[key])
    F.prop(f"chopstick-{key}", s, 30, 0)

# ------------------------------------------------------------ bottles

brown = plain("glass-soy", (0.020, 0.007, 0.004), 0.07, weight=0.7, grain=0.0003, scale=30)
red_cap = plain("cap-red", (0.42, 0.018, 0.012), 0.34, weight=0.9)
s = Shape()
body = [(0.0300, 0.0), (0.0325, 0.004), (0.0325, 0.128), (0.0295, 0.147), (0.0190, 0.172), (0.0135, 0.188), (0.0132, 0.206)]
bottle(s, body, 14, brown, (0.0158, 0.203, 0.226), red_cap)
s.label(0.0325, 0.030, 0.092, 170, paper("paper-soy", "label-soy.webp"), body=14)
F.prop("bottle-soy", s, 42, 26)

chilli = plain("sauce-chilli", (0.40, 0.022, 0.008), 0.20, vary=0.35, scale=160, weight=0.7)
green_cap = plain("cap-green", (0.035, 0.22, 0.055), 0.38, weight=0.9)
s = Shape()
bottle(s, [(0.0290, 0.0), (0.0315, 0.004), (0.0313, 0.122), (0.0280, 0.141), (0.0160, 0.152)], 14, chilli)
s.lathe([(0.0195, 0.150), (0.0195, 0.167), (0.0085, 0.171), (0.0045, 0.199), (0, 0.2)], 10, green_cap, disc=False)
s.label(0.0314, 0.028, 0.100, 190, paper("paper-chilli", "label-chilli.webp", 0.35), body=14)
F.prop("bottle-chilli", s, 42, 26)

vinegar = plain("vinegar", (0.70, 0.36, 0.035), 0.08, vary=0.1, scale=20, weight=0.6)
clear = glass("clear", (0.45, 0.52, 0.48), 0.07)
black_cap = plain("cap-black", (0.018, 0.018, 0.020), 0.36, weight=0.9)
s = Shape()
tall = [(0.0262, 0.0), (0.0282, 0.004), (0.0282, 0.150), (0.0255, 0.172), (0.0145, 0.202), (0.0125, 0.240)]
s.lathe([(r - 0.0022, z + (0.003 if i == 0 else 0)) for i, (r, z) in enumerate(tall[:4])] + [(0.0145, 0.194), (0, 0.194)], 12, vinegar, disc=False)
bottle(s, tall, 12, clear, (0.0148, 0.236, 0.258), black_cap)
s.label(0.0282, 0.045, 0.105, 165, paper("paper-vinegar", "label-vinegar.webp"), body=12, proud=0.0005)
F.prop("bottle-vinegar", s, 42, 30)

# ------------------------------------------------------------ snake plant in a pot

m = Mat("snake-leaf")
p = m.picture("tex-snakeplant.webp", m.coord(kind="UV", scale=(1, 0.8, 1)))
g = m.grey(p)
v = m.xyz(m.coord(kind="UV"))[1]
p = m.tone(p, sat=0.85, val=0.80)
p = m.mix(m.ramp(v, (0.0, 0.85), (0.16, 0.0)), p, (0.10, 0.13, 0.045))
p = m.mix(m.ramp(v, (0.955, 0.0), (0.99, 0.9)), p, (0.20, 0.12, 0.05))
p = m.mix(m.ramp(m.noise(30, 4), (0.5, 0.0), (0.8, 0.22)), p, (0.35, 0.36, 0.30))  # dust
ribs = m.noise(1, 3, coord=m.coord(kind="UV", scale=(55, 5, 1)))
blade = m.finish(p, m.ramp(m.noise(18, 3), (0.3, 0.30), (0.7, 0.48)), normal=m.bump(m.math("ADD", ribs, m.math("MULTIPLY", g, 0.4)), 0.0006, 0.6), weight=1.0, occlusion=0.03)
for i, (length, width, bend, twist) in enumerate(((0.56, 0.058, 0.10, 0.7), (0.46, 0.062, 0.18, -0.5), (0.31, 0.050, 0.26, 0.5))):
    F.prop(f"leaf-{i}", leaf(Shape(), length, width, blade, bend, twist, seed=i + 3, steps=7 - i), 60, 10)

earth = soil()
pot = glaze("glaze-pot", (0.055, 0.075, 0.085), rim=(0.20, 0.17, 0.13), speck=(0.24, 0.24, 0.22), rough=0.34, clay=(0.36, 0.22, 0.14), foot=0.013, streak=0.25)
s = Shape()
s.lathe([(0.0575, 0), (0.0720, 0.064), (0.0835, 0.136), (0.0862, 0.1378), (0.0872, 0.1515)], 22, pot)
s.lathe([(0.0872, 0.1515), (0.0810, 0.1525), (0.0785, 0.132)], 22, pot, disc=False)
s.lathe([(0.0787, 0.1345), (0.045, 0.1395), (0, 0.1395)], 14, earth, disc=True)
s.lathe([(0.0890, 0.0), (0.0980, 0.0120), (0.0950, 0.0132), (0.0890, 0.0040), (0.057, 0.0035)], 22, pot, disc=False)
F.prop("pot", s, 45, 60)

# ------------------------------------------------------------ slate, riser, cloth

m = Mat("slate")
p = m.tone(m.picture("menu-chalk.webp"), val=1.25)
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
F.prop("slate", s, 35, 40)

top_wood = wood("riser", "tex-wood-walnut.webp", 0.5, "x", val=1.7, sat=1.05, wear=0.35, rough=(0.30, 0.5))
end_wood = wood("riser-end", "tex-wood-walnut.webp", 0.5, "z", (0.3, 0.2, 0), val=1.6, sat=1.05, wear=0.35, rough=(0.30, 0.5))
s = Shape()
with s.density(0.8):
    s.box((0.44, 0.215, 0.020), top_wood, (0, 0, 0.120), 0.0022, cuts=(8, 4, 1), skip="-z")
    for x in (-0.175, 0.175):
        s.box((0.018, 0.185, 0.110), end_wood, (x, 0, 0.055), 0.0015, skip="+z -z")
    s.box((0.332, 0.014, 0.045), top_wood, (0, -0.052, 0.082), 0.0015, skip="+x -x")
F.prop("riser", s, 35, 36)

indigo = cloth("indigo", (0.030, 0.052, 0.125), (0.010, 0.016, 0.045), threads=1100, stripe=(
    lambda m: m.math("LESS_THAN", m.math("ABSOLUTE", m.math("SUBTRACT", m.math("ABSOLUTE", m.xyz()[0]), 0.178)), 0.004), (0.52, 0.49, 0.41)))
rng = random.Random(4)


def runner(u, v):
    x, y = (u - 0.5) * 0.42, (v - 0.5) * 0.20
    ripple = 0.0016 * math.sin(x * 31 + y * 9) + 0.0012 * math.sin(y * 44 - x * 17)
    edge = max(abs(u - 0.5), abs(v - 0.5)) * 2
    return x + 0.003 * math.sin(y * 30), y + 0.0025 * math.sin(x * 21), 0.0045 + ripple * (0.3 + edge)


s = Shape()
with s.density(0.75):
    s.grid(runner, 10, 6, indigo, (0.42, 0.20))
    s.grid(lambda u, v: tuple(a - (0.0032 if i == 2 else 0) for i, a in enumerate(runner(u, 0))) if v == 0 else runner(u, 0), 10, 1, indigo, (0.42, 0.004))
F.prop("runner", s, 60, 12)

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
top = 0.130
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


def stack(g, kind, count, x, y, z, pitch, light=(0.93, 1.03)):
    for i in range(count):
        part = "bottom" if i == 0 else "top" if i == count - 1 else "mid"
        g.add(f"bowl-{kind}-{part}", x + rng.uniform(-0.0012, 0.0012), y + rng.uniform(-0.0012, 0.0012), z + i * pitch,
              turn=rng.uniform(0, 360), tilt=(rng.uniform(-0.9, 0.9), rng.uniform(-0.9, 0.9)), tint=rng.uniform(*light))


stack(g, "wave", 4, -0.125, 0.362, z, 0.0275)
stack(g, "tenmoku", 3, 0.078, 0.372, z, 0.0275, (0.9, 1.1))
stack(g, "celadon", 4, 0.232, 0.395, 0, 0.0185, (0.9, 1.05))
g.add("cup", -0.300, 0.375, turn=30)
for i in range(9):
    a, lean = i * 2.4 + rng.uniform(-0.3, 0.3), rng.uniform(5, 11)
    # Each leans on the rim, its foot against the far side.
    g.add("chopstick-dark" if i % 3 else "chopstick-pale", -0.300 - 0.016 * math.cos(a), 0.375 + 0.016 * math.sin(a), 0.006,
          turn=rng.uniform(0, 90), tilt=(lean * math.sin(a), lean * math.cos(a)), tint=rng.uniform(0.85, 1.2))
for i in range(2):
    g.add("chopstick-pale", 0.300 + i * 0.012, 0.452 - i * 0.004, 0.0042, tilt=(0, -90), turn=45, tint=1.0 - 0.06 * i)
g.add("slate", 0.335, 0.155, turn=-9)

F.build()
