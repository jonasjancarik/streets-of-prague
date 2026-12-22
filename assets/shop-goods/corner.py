"""Večerka windows: fruit in crates, and groceries on a step. See kit.py for how to run it."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape, glass
from stuff import bottle, drink, paper, plain, surface

F = Family("corner", 2048)
rng = random.Random(11)
clear = glass("clear", (0.30, 0.36, 0.34), 0.13)

# ------------------------------------------------------------ fruit


def skin(name, picture, colour_shift=(0.5, 1.0, 1.0), rough=(0.32, 0.5), relief=0.0006, scale=(1, 1, 1), stalk=None, weight=1.0, blotch=0.0):
    m = Mat(name)
    p = m.picture(picture, m.coord(kind="UV", scale=scale))
    grey = m.grey(p)
    p = m.tone(p, *colour_shift)
    if blotch:
        p = m.mix(m.math("MULTIPLY", m.ramp(m.noise(45, 4, 0.6), (0.58, 0.0), (0.68, 1.0)), blotch), p, (0.16, 0.085, 0.03))
    if stalk:  # the dimple round the stalk
        v = m.xyz(m.coord(kind="UV"))[1]
        p = m.mix(m.ramp(v, (0.90, 0.0), (0.985, 1.0)), p, stalk)
    r = m.ramp(m.noise(30, 3), (0.3, rough[0]), (0.7, rough[1]))
    return m.finish(p, r, normal=m.bump(grey, relief, 0.8), weight=weight, occlusion=0.03)


# Fruit is open underneath, where nobody sees it.
orange = skin("orange", "tex-orange.webp", (0.512, 1.05, 0.88), (0.34, 0.48), 0.0012, (3, 1.5, 1), (0.10, 0.14, 0.03))
for name, k in (("a", 0.95), ("b", 1.03)):
    s = Shape()
    s.lathe([(0.0290, 0.0095), (0.0365, 0.028), (0.0345, 0.048), (0.0225, 0.0650), (0.0060, 0.0705), (0, 0.0685)], 13, orange, disc=False, squash=lambda x, y, z: (x * k, y / k))
    F.prop(f"orange-{name}", s, 70, 11)
apple = skin("apple", "tex-apple.webp", (0.5, 0.95, 0.85), (0.20, 0.34), 0.0002, (2, 1, 1), (0.20, 0.16, 0.05))
stalk = plain("stalk", (0.10, 0.06, 0.03), 0.9, weight=0.6)
s = Shape()
s.lathe([(0.0290, 0.0120), (0.0375, 0.035), (0.0340, 0.057), (0.0190, 0.0690), (0.0065, 0.0655), (0, 0.0590)], 13, apple, disc=False,
        squash=lambda x, y, z: (x * (1 + 0.025 * math.cos(5 * math.atan2(y, x))), y * (1 + 0.025 * math.cos(5 * math.atan2(y, x)))))
s.tube([(0, 0, 0.058), (0.002, 0.001, 0.068), (0.006, 0.002, 0.077)], [0.0011, 0.0010, 0.0014], 3, stalk)
F.prop("apple", s, 70, 11)
s = Shape()  # and one that shows its blossom end
with s.at(0, 0, 0.069, rot=(180, 0, 0)):
    s.lathe([(0, 0.008), (0.005, 0.0030), (0.020, 0.002), (0.0335, 0.020), (0.0372, 0.040), (0.0310, 0.060)], 13, apple, disc=False)
F.prop("apple-down", s, 70, 11)

m = Mat("tomato")
p = m.picture("tex-tomato.webp", m.coord(kind="UV", scale=(1.45, 1.45, 1), at=(-0.225, -0.225, 0)), extend="CLIP")
z = m.xyz(m.node("NewGeometry").outputs["Normal"])[2]
away = m.node("VectorMath", {0: m.coord(kind="UV"), 1: (0.5, 0.5, 0)}, operation="DISTANCE").outputs["Value"]
black = m.ramp(away, (0.27, 0.0), (0.335, 1.0))
p = m.mix(m.math("MAXIMUM", m.ramp(z, (0.0, 1.0), (0.25, 0.0)), black), p, (0.42, 0.018, 0.008))
tomato = m.finish(p, m.ramp(m.noise(30, 3), (0.3, 0.13), (0.7, 0.24)), normal=m.bump(m.grey(p), 0.001, 0.5), weight=1.0, occlusion=0.03)
s = Shape()
ribs = lambda x, y, z: (x * (1 + 0.03 * math.cos(5 * math.atan2(y, x))), y * (1 + 0.03 * math.cos(5 * math.atan2(y, x))))
s.lathe([(0.0250, 0.0075), (0.0340, 0.022)], 14, tomato, disc=True, squash=ribs)
s.lathe([(0.0340, 0.022), (0.0320, 0.038), (0.0210, 0.0500), (0.008, 0.0500), (0, 0.0475)], 14, tomato, disc=True, squash=ribs)
F.prop("tomato", s, 70, 10)

earth = skin("potato", "tex-potato.webp", (0.5, 0.85, 0.70), (0.75, 0.9), 0.0015, (2, 1.2, 1), weight=0.9, blotch=0.4)
for i in range(3):
    r = random.Random(i + 40)
    ph = [r.random() * 6.3 for _ in range(4)]
    s = Shape()
    s.lathe([(0, 0.0), (0.017, 0.004), (0.0275, 0.018), (0.0280, 0.034), (0.0180, 0.050), (0, 0.055)], 13, earth, disc=False,
            squash=lambda x, y, z: (x * 1.42 * (1 + 0.09 * math.sin(z * 90 + ph[0])) + 0.004 * math.sin(z * 70 + ph[1]), y * (1 + 0.10 * math.sin(z * 80 + ph[2]))))
    F.prop(f"potato-{i}", s, 80, 10)

peel = skin("banana", "tex-banana.webp", (0.503, 1.12, 0.98), (0.42, 0.6), 0.0004, weight=1.1)
m = Mat("banana-end")
tip = m.finish(m.mix(m.noise(300, 3), (0.035, 0.024, 0.012), (0.11, 0.085, 0.03)), 0.9, weight=0.9)
s = Shape()
for i, (a, reach, low) in enumerate(((-34, 1.0, 0.0), (-17, 1.04, 0.0), (0, 1.06, 0.001), (17, 1.02, 0.0), (33, 0.96, 0.0), (-8, 0.93, 0.030), (12, 0.90, 0.031))):
    with s.at(0, 0, low, rot=(0, 0, a)):  # fingers fan out from the crown and rest on their tips
        path = [(0, -0.012, 0.056), (0, -0.045, 0.0625), (0, -0.088, 0.057), (0, -0.128, 0.041), (0, -0.156, 0.021), (0, -0.166, 0.008)]
        path = [(x, y * reach, z) for x, y, z in path]
        s.tube(path, [0.0065, 0.0145, 0.0178, 0.0172, 0.0115, 0.0045], 6, peel, caps=False)
        s.tube([path[-1], (0, path[-1][1] - 0.003, path[-1][2] - 0.006)], [0.0046, 0.0036], 5, tip)
s.tube([(0, 0.008, 0.066), (0, -0.018, 0.064)], [0.017, 0.013], 7, tip)
F.prop("bananas", s, 70, 90)

PINE = dict(picture="tex-wood-pine.webp", colour=(0.44, 0.30, 0.165), span=0.42, rough=(0.62, 0.82), relief=0.0007, weight=0.8, worn=(0.50, 0.39, 0.25), dirt=0.8, rub=0.15, dust=0.15)
pine = surface("fruit-pine", grain="x", shift=(0.1, 0.3, 0.2), **PINE)
pine_v = surface("fruit-pine-end", grain="y", shift=(0.4, 0.2, 0), **PINE)
CW, CD, CH, B = 0.415, 0.300, 0.105, 0.007
s = Shape()
for i in range(3):
    s.box((CW, 0.090, 0.005), pine, (0, (i - 1) * 0.100, 0.0035), skip="+x -x")
for x in (-1, 1):
    s.box((0.010, CD - 2 * B, CH), pine_v, (x * (CW / 2 - 0.005), 0, CH / 2), 0.0012, skip="-z")
    for y in (-1, 1):
        s.box((0.020, 0.020, CH + 0.022), pine_v, (x * (CW / 2 - 0.020), y * (CD / 2 - B - 0.010), (CH + 0.022) / 2), 0.0012, skip="-z")
for y in (-1, 1):
    for z, h in ((0.028, 0.044), (0.080, 0.044)):
        s.box((CW, B, h), pine, (0, y * (CD / 2 - B / 2), z), 0.0012)
F.prop("fruit-crate", s, 35, 70)
m = Mat("tissue")
n = m.noise(30, 5, 0.65)
tissue = m.finish(m.ramp(n, (0.3, (0.035, 0.040, 0.16)), (0.7, (0.075, 0.085, 0.30))), 0.8, normal=m.bump(n, 0.006, 0.8), weight=0.35)
s = Shape()
s.grid(lambda u, v: ((u - 0.5) * (CW - 0.024), (v - 0.5) * (CD - 0.018), 0.010 + 0.006 * math.sin(u * 23) * math.sin(v * 17) + 0.055 * max(0, abs(2 * v - 1) - 0.86) / 0.14 + 0.05 * max(0, abs(2 * u - 1) - 0.9) / 0.1),
       10, 8, tissue, (CW, CD))
F.prop("tissue", s, 60, 12)
batten = surface("batten", "tex-wood-pine.webp", (0.30, 0.20, 0.11), 0.42, (0.6, 0.8), weight=0.5, dirt=0.8)
s = Shape()
s.box((0.86, 0.042, 0.078), batten, (0, 0, 0.039), 0.002, cuts=(6, 1, 1), skip="-z")
F.prop("batten", s, 35, 12)

m = Mat("cards")
cards = m.finish(m.tone(m.picture("cards-price.webp"), 0.5, 1.0, 0.93), 0.4, weight=1.5)
wire = surface("wire", "tex-steel.webp", (0.52, 0.52, 0.51), 0.20, (0.3, 0.5), 1.0, weight=0.5)
back = plain("card-back", (0.72, 0.71, 0.68), 0.6, weight=0.3)
for i, name in enumerate(("apple", "orange", "tomato", "banana", "pepper", "cucumber", "potato", "lemon", "onion")):
    if name in ("pepper", "cucumber", "lemon", "onion"):
        continue
    col, row = i % 3, 2 - i // 3
    s = Shape()
    s.tube([(0, 0.0032, 0.0), (0, 0.0032, 0.115)], 0.0011, 4, wire, caps=False)
    with s.at(0, 0, 0.085):
        s.grid(lambda u, v: ((u - 0.5) * 0.090, 0.0008 * math.cos(u * 3), 0.068 * v), 2, 1, cards, (0.090, 0.068), art=(col / 3 + 0.004, row / 3 + 0.004, col / 3 + 0.329, row / 3 + 0.329))
        s.grid(lambda u, v: ((0.5 - u) * 0.090, 0.0014 + 0.0008 * math.cos(3 - u * 3), 0.068 * v), 2, 1, back, (0.090, 0.068))
    F.prop(f"card-{name}", s, 40, 14)

# ------------------------------------------------------------ groceries

tin = surface("tin", "tex-steel.webp", (0.60, 0.59, 0.56), 0.20, (0.22, 0.36), 1.0, relief=0.0001, weight=0.7)
R, H = 0.0365, 0.108
for name in ("peas", "tomato", "goulash"):
    m = Mat(f"can-{name}")
    p = m.tone(m.picture(f"label-can-{name}.webp"), 0.5, 0.92, 0.90)
    ribs = m.wave(24, m.coord(), 0, "Z", 0)
    scuffed = m.math("MULTIPLY", m.edge(0.0012, 4), 0.5)
    lab = m.finish(m.mix(scuffed, p, (0.60, 0.58, 0.52)), m.ramp(m.noise(40, 3), (0.3, 0.30), (0.7, 0.45)), normal=m.bump(ribs, 0.0003, 0.5), weight=1.35)
    s = Shape()
    s.lathe([(R, 0.0), (R + 0.0012, 0.0015), (R + 0.0012, 0.004), (R, 0.006)], 18, tin, disc=False)
    s.lathe([(R, 0.006), (R, H - 0.006)], 18, lab, disc=False)
    s.lathe([(R, H - 0.006), (R + 0.0012, H - 0.004), (R + 0.0012, H - 0.0008), (R - 0.0008, H)], 18, tin, disc=False)
    s.lathe([(R - 0.0008, H), (R - 0.0025, H - 0.0045), (0.024, H - 0.0045), (0.022, H - 0.0036), (0, H - 0.0036)], 18, tin, disc=True)
    F.prop(f"can-{name}", s, 35, 24)

P = 0.0440
petals = [(0.030, 0.0), (0.0405, 0.012), (P, 0.035), (P, 0.112), (P - 0.0022, 0.120), (P, 0.128), (P, 0.222), (0.0400, 0.250), (0.0260, 0.286), (0.0145, 0.306), (0.0135, 0.318)]
pet = glass("pet", (0.55, 0.68, 0.72), 0.20)
for name, liquid, cap in (("water", None, (0.05, 0.16, 0.45)), ("cola", drink("cola", (0.050, 0.016, 0.006), (0.010, 0.003, 0.0015), 0.10), (0.55, 0.14, 0.01)),
                          ("malina", drink("malina", (0.72, 0.045, 0.085), (0.36, 0.008, 0.022), 0.10, bubbles=0.25), (0.75, 0.74, 0.70))):
    lid = plain(f"lid-{name}", cap, 0.4, weight=0.7, grain=0.0003)
    s = Shape()
    if liquid:
        s.lathe(petals[:8] + [(0.0330, 0.268)], 16, liquid, disc=False)
        s.lathe([(0.0330, 0.268), (0, 0.268)], 16, liquid, disc=True)
        s.lathe([(0.0332, 0.268), (0.0260, 0.286), (0.0145, 0.306), (0.0135, 0.318)], 16, pet, disc=False)
    else:
        s.lathe(petals, 16, pet, disc=False)
        s.lathe([(0.0325, 0.2705), (0, 0.2705)], 12, glass("skin", (0.75, 0.84, 0.86), 0.30), disc=True)
    s.lathe([(0.0155, 0.314), (0.0155, 0.3285), (0.0145, 0.3300), (0, 0.3300)], 14, lid, disc=False)
    s.label(P, 0.130, 0.220, 360, paper(f"pet-{name}", f"label-{name}.webp", 0.30, weight=1.35, relief=0.0003), segs=16, facing=-90, proud=0.0005)
    F.prop(f"pet-{name}", s, 40, 64)

amber = drink("amber", (0.075, 0.026, 0.006), (0.020, 0.006, 0.002), 0.06, weight=0.7)
crown = surface("crown", "tex-steel.webp", (0.62, 0.42, 0.13), 0.15, (0.25, 0.4), 0.9, weight=0.9)
s = Shape()
bottle(s, [(0.0310, 0.0), (0.0335, 0.004), (0.0335, 0.150), (0.0290, 0.176), (0.0165, 0.205), (0.0135, 0.250)], 16, amber)
s.lathe([(0.0160, 0.2475), (0.0150, 0.2530), (0.0115, 0.2560), (0, 0.2562)], 14, crown, disc=False)
s.label(0.0335, 0.050, 0.112, 146, paper("beer-label", "label-beer.webp", 0.5, weight=1.7), body=16)
F.prop("beer", s, 40, 28)

for name in ("salt", "paprika", "onion"):
    m = Mat(f"bag-{name}")
    foil = m.grey(m.picture("tex-foil.webp", m.node("Mapping", {"Vector": m.coord(turn=(90, 0, 0)), "Scale": (5, 5, 5)}).outputs[0], box=True))
    v = m.xyz(m.coord(kind="UV"))[1]
    seal = m.math("MAXIMUM", m.math("LESS_THAN", v, 0.045), m.math("GREATER_THAN", v, 0.955))
    teeth = m.math("MULTIPLY", m.wave(150, m.coord(), 0, "X", 0), seal)
    p = m.tone(m.picture(f"bag-crisps-{name}.webp", m.coord(kind="UV", scale=(1, 0.95, 1), at=(0, 0.025, 0))), 0.5, 0.95, 0.90)
    p = m.mix(1.0, p, m.ramp(foil, (0.05, 0.75), (0.5, 1.0)), "MULTIPLY")
    film = m.finish(p, m.ramp(foil, (0.1, 0.36), (0.6, 0.20)), 0.0, normal=m.bump(m.math("ADD", foil, m.math("MULTIPLY", teeth, 0.35)), 0.0030, 0.8), weight=1.2)
    r = random.Random(name)
    ph = [r.random() * 6.3 for _ in range(4)]

    def pillow(side):
        def fn(u, v):
            a, b = 2 * u - 1, 2 * v - 1
            full = (1 - abs(a) ** 2.4) ** 0.62 * (1 - abs(b) ** 5) ** 0.8 if abs(b) < 0.93 else 0.0
            w = 0.190 * (1 - 0.06 * (1 - abs(b) ** 3))  # the filled middle pulls the sides in
            lump = 1 + 0.13 * math.sin(u * 7 + ph[0]) * math.sin(v * 9 + ph[1])
            pinch = 0.0035 * math.sin(u * 25 + ph[2]) * max(0, abs(b) - 0.45) * (1 - abs(a))
            return a * w / 2, side * (0.034 * full * lump + pinch * (abs(b) < 0.93)) + 0.0016 * math.sin(a * 4 + ph[3]) * (abs(b) > 0.9), 0.265 * v
        return fn
    s = Shape()
    s.grid(pillow(-1), 8, 9, film, (0.190, 0.265))
    with s.density(0.4):
        s.grid(pillow(1), 4, 5, film, (0.190, 0.265), flip=True)
    F.prop(f"crisps-{name}", s, 70, 50)


def carton(name, w, h, d, front, side, top=None, puff=0.0, bevel=0.0012, rough=0.4):
    """Standing on its bottom edge, the front towards the street, its back at y = d / 2."""
    a, b = paper(f"{name}-front", front, rough, 1.4), paper(f"{name}-side", side, rough, 1.0)
    s = Shape()
    s.box((w, d, h), a, (0, 0, h / 2), bevel, faces={"+x": b, "-x": b, "+z": top or b, "+y": a}, skip="-z")
    if puff:  # paper swells where it is full
        s.v = [type(v)((v.x * (1 + puff * math.sin(math.pi * v.z / h)), v.y * (1 + 2 * puff * math.sin(math.pi * v.z / h)), v.z)) for v in s.v]
    F.prop(name, s, 40, 10)


carton("muesli", 0.190, 0.285, 0.066, "box-muesli.webp", "side-muesli.webp", plain("muesli-top", (0.78, 0.30, 0.012), 0.45, weight=0.6))
carton("tea", 0.130, 0.0975, 0.066, "box-tea.webp", "side-tea.webp", plain("tea-top", (0.012, 0.060, 0.055), 0.45, weight=0.6))
s = Shape()
face, long_side = paper("biscuits-front", "box-biscuits.webp", 0.3, 1.4), paper("biscuits-side", "side-biscuits.webp", 0.3, 1.2)
s.box((0.215, 0.052, 0.086), face, (0, 0, 0.043), 0.0012, faces={"+z": long_side, "+x": plain("biscuits-end", (0.10, 0.030, 0.018), 0.4, weight=0.6), "-x": plain("biscuits-end2", (0.76, 0.68, 0.50), 0.4, weight=0.6)}, skip="-z")
F.prop("biscuits", s, 40, 10)
s = Shape()  # the same packet lying on its back
s.box((0.215, 0.086, 0.052), face, (0, 0, 0.026), 0.0012, faces={"-y": long_side, "+y": long_side, "+x": "biscuits-end", "-x": "biscuits-end2"}, skip="-z")
F.prop("biscuits-flat", s, 40, 10)
# A paper bag: slack, with a folded top.
sack, sack_side = paper("flour-front", "box-flour.webp", 0.85, 1.4, relief=0.0006), paper("flour-side", "side-flour.webp", 0.85, 1.1, relief=0.0006)
s = Shape()
fw, fd, fh = 0.108, 0.072, 0.162


def swell(x, y, z):
    k = math.sin(math.pi * min(1, z / fh) ** 0.8)
    return x * (1 + 0.03 * k), y * (1 + 0.11 * k * (1 - (2 * x / fw) ** 2 * 0.6)), z + 0.0015 * math.sin(x * 90 + y * 60)


for turn, w, d, mat in ((0, fw, fd, sack), (90, fd, fw, sack_side), (180, fw, fd, sack), (270, fd, fw, sack_side)):
    c_, s_ = math.cos(math.radians(turn)), math.sin(math.radians(turn))

    def wall(u, v, w=w, d=d, c_=c_, s_=s_):
        x, y = (u - 0.5) * w, -d / 2
        return swell(x * c_ - y * s_, x * s_ + y * c_, v * fh)
    s.grid(wall, 4, 4, mat, (w, fh))
white = plain("flour-top", (0.74, 0.73, 0.69), 0.9, weight=0.7, grain=0.0008)
s.grid(lambda u, v: swell((u - 0.5) * fw, (v - 0.5) * fd, fh), 4, 2, white, (fw, fd))
s.box((fw * 0.98, 0.026, 0.0035), white, (0, -0.004, fh + 0.0025), 0.0008, skip="-z")
F.prop("flour", s, 50, 14)

STEP = dict(picture="tex-paint-wood.webp", colour=(0.50, 0.485, 0.44), contrast=0.35, rough=(0.42, 0.62), relief=0.0005, worn=(0.30, 0.22, 0.14), wear=0.9, dirt=0.7)
white_top = surface("step-top", span=0.30, grain="y", weight=0.75, bevel=0.003, dust=0.45, **STEP)
white_face = surface("step-face", span=0.30, grain="y", weight=0.7, bevel=0.003, **STEP)
SW, SD, SH = 0.62, 0.185, 0.165
s = Shape()
s.box((SW, SD, 0.018), white_top, (0, 0, SH - 0.009), 0.0025, cuts=(8, 3, 1))
s.box((SW - 0.036, 0.012, SH - 0.018), white_face, (0, -SD / 2 + 0.022, (SH - 0.018) / 2), skip="+x -x +z -z")
for x in (-1, 1):
    s.box((0.018, SD - 0.008, SH - 0.018), white_face, (x * (SW / 2 - 0.009), 0, (SH - 0.018) / 2), 0.002, skip="+z -z")
F.prop("step", s, 35, 24)

# ------------------------------------------------------------ groups

TILT = 15
ct, st = math.cos(math.radians(TILT)), math.sin(math.radians(TILT))
g = F.group("corner-fruit", "Crates of apples, oranges and tomatoes, bananas, potatoes", ["convenience", "greengrocer", "supermarket", "variety_store"], 1.00, 0.49)


def crate(cx, gy, z, items, size, card, gaps=(), second=()):
    """A crate tipped towards the street with fruit in staggered rows; gaps are what was sold."""
    def put(prop, lx, ly, lz, **kw):
        y, h = ly * ct - lz * st, ly * st + lz * ct
        kw["tilt"] = (TILT + kw.pop("lean", 0), kw.pop("roll", 0))
        g.add(prop, cx + lx, gy - y, z + h, **kw)
    put("fruit-crate", 0, 0, 0, tint=rng.uniform(0.9, 1.05))
    put("tissue", 0, 0, 0.006)
    cols, row, spots = int((CW - 0.024) / size), 0, []
    y = -(CD / 2 - B - size / 2 - 0.002)
    while y < CD / 2 - B - size * 0.45:
        off = size / 2 if row % 2 else 0
        x = -(CW - 0.024) / 2 + size / 2 + off
        while x < (CW - 0.024) / 2 - size * 0.45:
            spots.append((x, y, 0.016))
            x += size * 1.015
        y += size * 0.875
        row += 1
    for i, (x, y, h) in enumerate(spots):
        if i in gaps:
            continue
        t = rng.uniform(0.86, 1.08)
        put(items[i % len(items)], x + rng.uniform(-0.002, 0.002), y + rng.uniform(-0.002, 0.002), h, turn=0, lean=rng.uniform(-28, 28), roll=rng.uniform(-28, 28), scale=rng.uniform(0.94, 1.02), tint=(t, t * rng.uniform(0.94, 1.04), t))
    for i, (x, y) in enumerate(second):
        t = rng.uniform(0.88, 1.08)
        put(items[(i * 2 + 1) % len(items)], x, y, 0.016 + size * 0.74, turn=0, lean=rng.uniform(-35, 35), roll=rng.uniform(-35, 35), scale=rng.uniform(0.95, 1.02), tint=(t, t, t), far=i % 2 == 0)
    put(card, rng.uniform(-0.05, 0.05), CD / 2 - 0.030, 0.045, lean=-TILT)


g.add("batten", 0, 0.045)
crate(-0.275, 0.165, 0.012, ["apple", "apple", "apple-down"], 0.0755, "card-apple", gaps=(1, 2, 7), second=((-0.110, 0.070), (-0.030, 0.085), (0.060, 0.075), (0.130, 0.060), (0.095, 0.010), (-0.075, 0.010)))
crate(0.165, 0.165, 0.012, ["orange-a", "orange-b"], 0.0740, "card-orange", gaps=(3,), second=((-0.120, 0.075), (-0.045, 0.080), (0.035, 0.070), (0.115, 0.080), (-0.080, 0.010), (0.075, 0.005)))
g.add("bananas", -0.375, 0.325, 0.0, turn=-4)
g.add("bananas", -0.150, 0.322, 0.0, turn=7, scale=0.95, tint=(1.0, 0.96, 0.85))
g.add("card-banana", -0.262, 0.487, -0.083, turn=4)
for i, (x, y, z) in enumerate(((0.000, 0.375, 0), (0.058, 0.405, 0), (0.072, 0.365, 0), (0.010, 0.425, 0), (0.115, 0.410, 0), (0.040, 0.398, 0.040), (0.090, 0.398, 0.041), (0.135, 0.360, 0), (0.140, 0.450, 0))):
    t = rng.uniform(0.82, 1.08)
    g.add(f"potato-{i % 3}", x, y, z, turn=rng.uniform(0, 180), tilt=(rng.uniform(-8, 8), rng.uniform(-8, 8)), tint=t, scale=rng.uniform(0.9, 1.12))
g.add("card-potato", 0.035, 0.474, -0.083, turn=-5)
for i, (x, y, z) in enumerate(((0.250, 0.375, 0), (0.318, 0.382, 0), (0.386, 0.372, 0), (0.284, 0.434, 0), (0.352, 0.432, 0), (0.425, 0.430, 0), (0.318, 0.408, 0.042), (0.375, 0.410, 0.043))):
    g.add("tomato", x, y, z, turn=rng.uniform(0, 360), tilt=(rng.uniform(-22, 22), rng.uniform(-22, 22)), scale=rng.uniform(0.94, 1.06), tint=rng.uniform(0.88, 1.08))
g.add("card-tomato", 0.300, 0.476, -0.083, turn=6)

g = F.group("corner-groceries", "Bottles, tins, cartons and crisps on and round a step", ["convenience", "supermarket", "variety_store"], 0.98, 0.49)
for x, y, kind, turn in ((-0.440, 0.060, "water", 8), (-0.345, 0.055, "water", -25), (-0.250, 0.062, "cola", 5), (-0.395, 0.150, "malina", -12), (-0.298, 0.152, "cola", 14)):
    g.add(f"pet-{kind}", x, y, turn=turn, tint=rng.uniform(0.94, 1.04))
sx, sy = 0.165, 0.100
g.add("step", sx, sy, turn=0.6)
for x, y, z, turn, lean in ((-0.090, 0.085, SH, 4, 0), (0.050, 0.055, SH, -2, 0), (0.062, 0.128, SH, -9, 0)):
    g.add("muesli", x, y, z, turn=turn, tint=rng.uniform(0.9, 1.0))
for x, y, z, turn in ((0.215, 0.060, SH, 3), (0.330, 0.062, SH, -4), (0.222, 0.135, SH, -10)):
    g.add("flour", x, y, z, turn=turn, tint=rng.uniform(0.93, 1.0))
for x, y, turn in ((0.300, 0.140, 10), (0.372, 0.148, -18), (0.438, 0.128, 30), (0.425, 0.055, 0)):
    g.add("beer", x, y, SH, turn=turn)
cx, cy = 0.030, 0.300
for x, z, kind, turn in ((-0.076, 0, "goulash", 5), (0.0, 0, "peas", -22), (0.077, 0, "goulash", 12), (-0.038, 1, "peas", 8), (0.039, 1, "tomato", -10), (0.002, 2, "tomato", 14)):
    # The label's middle sits half way round.
    g.add(f"can-{kind}", cx + x, cy + rng.uniform(-0.003, 0.003), z * (H - 0.0008), turn=90 + turn, tint=rng.uniform(0.93, 1.03))
for i in range(3):
    g.add("biscuits-flat", -0.340 + rng.uniform(-0.012, 0.012), 0.285 + rng.uniform(-0.007, 0.007), i * 0.0522, turn=rng.uniform(-6, 6), tint=rng.uniform(0.92, 1.0))
g.add("biscuits", -0.330, 0.395, 0, turn=-7, tilt=(0, 0))
for i, (x, y, z, turn) in enumerate(((-0.150, 0.385, 0, 9), (-0.146, 0.383, 0.0977, 3), (-0.120, 0.300, 0, -4))):
    g.add("tea", x, y, z, turn=turn, tint=rng.uniform(0.92, 1.04))
g.add("crisps-paprika", 0.225, 0.262, 0.002, turn=5, tilt=(14, 0))
g.add("crisps-salt", 0.385, 0.268, 0.002, turn=-6, tilt=(15, 0))
g.add("crisps-onion", 0.300, 0.340, 0.002, turn=-3, tilt=(21, 2))
g.add("can-peas", 0.135, 0.390, 0, turn=74)
g.add("can-tomato", 0.050, 0.410, 0, turn=110)

g = F.group("corner-extra", "To fill a wide sill: tins, flour, lemonade", ["convenience", "supermarket", "variety_store"], 0.46, 0.45)
for x, y, kind, turn in ((-0.170, 0.070, "malina", 6), (-0.075, 0.062, "water", -14), (-0.120, 0.150, "malina", -20)):
    g.add(f"pet-{kind}", x, y, turn=turn, tint=rng.uniform(0.94, 1.04))
for x, y, z, turn in ((0.045, 0.075, 0, 4), (0.165, 0.078, 0, -5), (0.095, 0.165, 0, 12)):
    g.add("flour", x, y, z, turn=turn, tint=rng.uniform(0.93, 1.0))
for x, y, z, kind, turn in ((-0.105, 0.290, 0, "goulash", 8), (-0.028, 0.300, 0, "tomato", -20), (0.050, 0.292, 0, "goulash", 15), (-0.066, 0.296, 1, "tomato", 5), (0.140, 0.340, 0, "peas", -30)):
    g.add(f"can-{kind}", x, y, z * (H - 0.0008), turn=90 + turn, tint=rng.uniform(0.93, 1.03))
g.add("tea", -0.030, 0.405, 0, turn=5)

F.rounds = ("orange", "apple", "tomato", "potato")
F.build()
