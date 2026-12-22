"""Bookshop and stationer's windows. See kit.py for how to run it."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape
from stuff import paper, plain, surface

F = Family("books", 2048)
rng = random.Random(5)

# ------------------------------------------------------------ books

m = Mat("pages")
c = m.coord()
leaves = m.noise(1, 3, 0.6, coord=m.coord(scale=(60, 900, 60)))  # books lie with their thickness along Y
pages = m.finish(m.mix(leaves, (0.52, 0.46, 0.34), (0.80, 0.75, 0.62)), 0.9, normal=m.bump(leaves, 0.0008, 0.7), weight=0.7)

BOOKS = {  # width, height, thickness, spine colour, hard cover
    "tramvaj": (0.140, 0.210, 0.030, (0.020, 0.040, 0.110), True),
    "zahrada": (0.130, 0.195, 0.024, (0.66, 0.60, 0.44), True),
    "ledar": (0.140, 0.210, 0.034, (0.010, 0.012, 0.016), False),
    "kucharka": (0.180, 0.270, 0.026, (0.10, 0.18, 0.32), True),
    "houby": (0.140, 0.210, 0.036, (0.62, 0.58, 0.48), False),
    "jezek": (0.200, 0.300, 0.014, (0.62, 0.24, 0.04), True),
    "praha": (0.220, 0.330, 0.028, (0.025, 0.025, 0.028), True),
    "hvezdy": (0.140, 0.210, 0.026, (0.010, 0.016, 0.050), True),
    "basne": (0.110, 0.165, 0.010, (0.44, 0.42, 0.38), False),
    "dejiny": (0.160, 0.240, 0.046, (0.120, 0.012, 0.018), True),
}


def book(name, w, h, t, colour, hard, gap=0.0, front=None):
    """Standing, front cover towards -Y, spine at -X, foot on z = 0."""
    cover = front or paper(f"cover-{name}", f"book-{name}.webp", 0.32 if hard else 0.24, weight=1.35, relief=0.0001)
    cloth_ = plain(f"spine-{name}", colour, 0.4, weight=0.6, bevel=0.001, worn=tuple(min(1, v * 1.6 + 0.12) for v in colour), scale=220)
    lip, board = (0.003, 0.0026) if hard else (0.0, 0.0006)
    s = Shape()
    a = math.degrees(math.atan2(gap, w)) if gap else 0.0
    with s.at(-w / 2, -t / 2 + board, 0, rot=(0, 0, -a)):  # the front board hinges at the spine
        s.box((w, board, h), cloth_, (w / 2, -board / 2, h / 2), 0.0008, faces={"-y": cover})
    s.box((w, board, h), cloth_, (0, t / 2 - board / 2, h / 2), 0.0008 if hard else 0)
    s.box((w - 2 * lip, t - 2 * board, h - 2 * lip), pages, (-lip * 0.2, 0, h / 2), skip="-x")
    # A rounded back.
    n = 4
    s.grid(lambda u, v: (-w / 2 - 0.0035 * math.sin(math.pi * u) * (1 if hard else 0.3), (0.5 - u) * t, h * v), n, 1, cloth_, (t, h))
    F.prop(f"book-{name}", s, 35, 12)


for name, spec in BOOKS.items():
    book(name, *spec, gap=0.004 if name in ("jezek", "kucharka") else 0.0)
marbled = paper("cover-marble", "notebook-marble.webp", 0.45, weight=1.2)
BOOKS["marble"] = (0.120, 0.180, 0.018, (0.030, 0.034, 0.060), True)
book("marble", *BOOKS["marble"], front=marbled)
school = paper("cover-school", "notebook-school.webp", 0.8, weight=1.2)
s = Shape()
s.box((0.148, 0.0035, 0.210), school, (0, 0, 0.105), faces={"+x": pages, "+z": pages})
F.prop("sesit", s, 35, 6)

# One lying open: two rising halves of the block on their boards, the fold in the middle.
spread = paper("spread", "book-spread.webp", 0.72, weight=1.5)
board_ = plain("spread-board", (0.055, 0.110, 0.060), 0.45, weight=0.5, scale=220)
s = Shape()
s.box((0.312, 0.218, 0.003), board_, (0, 0, 0.0015), 0.0006, skip="-z")


def leaf(u):
    """Height of the open page, u from one fore-edge to the other."""
    k = abs(u - 0.5) * 2
    return 0.0065 + 0.0125 * math.sin(math.pi * min(1, k * 1.9) / 2) ** 0.8 - 0.0050 * k


s.grid(lambda u, v: ((u - 0.5) * 0.300, (v - 0.5) * 0.210, leaf(u)), 18, 1, spread, (0.32, 0.210))
for end in (-1, 1):  # head and foot, then the fore-edges
    s.grid(lambda u, v: ((u - 0.5) * 0.300 * -end, end * 0.105, 0.003 + (leaf(0.5 + (u - 0.5) * -end) - 0.003) * v), 18, 1, pages, (0.30, 0.012))
    s.grid(lambda u, v: (end * 0.150, (u - 0.5) * 0.210 * end, 0.003 + (leaf(0.0) - 0.003) * v), 1, 1, pages, (0.21, 0.012))
F.prop("open-book", s, 50, 30)

# Rows of spines, each its own depth and height, from pictures of twelve.
SPINES = []
for part in "ab":
    m = Mat(f"spines-{part}")
    p = m.picture(f"spines-{part}.webp")
    worn = m.math("MULTIPLY", m.edge(0.0018, 5), m.ramp(m.noise(90, 3), (0.42, 0.0), (0.60, 1.0)))
    p = m.mix(m.math("MULTIPLY", worn, 0.6), m.tone(p, 0.5, 0.92, 0.88), (0.62, 0.56, 0.46))
    SPINES.append(m.finish(p, m.ramp(m.noise(60, 3), (0.3, 0.32), (0.7, 0.5)), normal=m.bump(m.noise(600, 3), 0.0002, 0.5, bevel=0.0015), weight=1.35))
dull = plain("covers-dull", (0.10, 0.095, 0.09), 0.5, weight=0.35, vary=0.3, scale=30)
for i in range(24):
    r = random.Random(i + 3)
    h, d, t = r.uniform(0.190, 0.238), r.uniform(0.130, 0.160), r.uniform(0.018, 0.036)
    s = Shape()
    s.grid(lambda u, v: ((u - 0.5) * t, -d / 2 - 0.0028 * math.sin(math.pi * u), h * v), 4, 1, SPINES[i // 12], (t, h), art=(i % 12 / 12 + 0.002, 0.0, (i % 12 + 1) / 12 - 0.002, 1.0))
    s.box((t, d, h), dull, (0, 0, h / 2), skip="-y -z +z")
    s.box((t - 0.005, d - 0.006, h - 0.006), pages, (0, -0.002, h / 2), skip="-y +x -x -z")
    F.prop(f"spine-{i}", s, 40, 8)
    BOOKS[f"spine-{i}"] = (t, h, d)

# ------------------------------------------------------------ stands, card, globe

m = Mat("acrylic-black")
stand = surface("stand", "tex-steel.webp", (0.040, 0.040, 0.042), 0.20, (0.30, 0.5), 0.6, relief=0.0001, weight=0.5)
s = Shape()
for x in (-0.045, 0.045):  # a bent wire easel
    s.tube([(x, -0.050, 0.022), (x, -0.052, 0.006), (x, -0.036, 0.004), (x, 0.016, 0.0035), (x * 0.8, 0.070, 0.003)], 0.0018, 5, stand)
    s.tube([(x, 0.002, 0.004), (x * 0.95, 0.034, 0.130)], 0.0018, 5, stand)
s.tube([(-0.0428, 0.034, 0.130), (0.0428, 0.034, 0.130)], 0.0018, 5, stand, caps=False)
s.tube([(-0.036, 0.070, 0.003), (0.036, 0.070, 0.003)], 0.0018, 5, stand, caps=False)
F.prop("easel", s, 60, 40)

s = Shape()
card_front, card_back = paper("card-news", "card-novinky.webp", 0.8, weight=1.3), plain("card-white", (0.66, 0.62, 0.53), 0.85, weight=0.4)
with s.at(rot=(-14, 0, 0)):
    s.grid(lambda u, v: ((u - 0.5) * 0.150, 0.0010 * math.sin(u * 3), 0.100 * v), 2, 1, card_front, (0.150, 0.100))
    s.grid(lambda u, v: ((0.5 - u) * 0.150, 0.0010 + 0.0010 * math.sin(3 - u * 3), 0.100 * v), 2, 1, card_back, (0.150, 0.100))
with s.at(0, 0.048, 0, rot=(14, 0, 0)):
    s.grid(lambda u, v: ((0.5 - u) * 0.150, 0, 0.100 * v), 1, 1, card_back, (0.150, 0.100))
F.prop("card-news", s, 30, 6)

m = Mat("globe")
p = m.picture("tex-globe.webp")
age = m.noise(9, 5, 0.65)
p = m.mix(m.math("MULTIPLY", m.ramp(age, (0.45, 0.0), (0.8, 1.0)), 0.35), m.tone(p, 0.5, 0.95, 0.85), (0.35, 0.24, 0.11))
world = m.finish(p, m.ramp(age, (0.3, 0.16), (0.7, 0.32)), normal=m.bump(m.noise(300, 3), 0.0001, 0.4), weight=1.0)
brass = surface("brass", "tex-steel.webp", (0.56, 0.36, 0.13), 0.20, (0.24, 0.42), 1.0, relief=0.0001, weight=0.8, dirt=0.9)
walnut = surface("walnut", "tex-wood-walnut.webp", (0.085, 0.040, 0.018), 0.30, (0.20, 0.36), relief=0.0003, weight=0.8, worn=(0.26, 0.14, 0.06), rub=0.2)
R = 0.105
s = Shape()
with s.at(0, 0, 0.205, rot=(0, 23, 0)):
    prof = [(R * math.sin(math.pi * k / 14), -R * math.cos(math.pi * k / 14)) for k in range(15)]
    prof[0], prof[-1] = (0, -R), (0, R)
    s.lathe(prof, 28, world, disc=False, turn=0.13)
    # half a meridian from pole to pole
    arc = [math.radians(-94 + 188 * k / 16) for k in range(17)]
    for k0, k1 in ((0.108, 0.116),):
        s.grid(lambda u, v: ((k0 + (k1 - k0) * 1) * math.cos(-math.pi / 2 + math.pi * u) * 1.0, (0.5 - v) * 0.010, (k1) * math.sin(-math.pi / 2 + math.pi * u)), 16, 1, brass, (0.36, 0.010))
        s.grid(lambda u, v: (k0 * math.cos(-math.pi / 2 + math.pi * u), (v - 0.5) * 0.010, k0 * math.sin(-math.pi / 2 + math.pi * u)), 16, 1, brass, (0.34, 0.010))
        for side in (-1, 1):
            s.grid(lambda u, v: ((k0 + (k1 - k0) * (v if side > 0 else 1 - v)) * math.cos(-math.pi / 2 + math.pi * u), side * 0.005, (k0 + (k1 - k0) * (v if side > 0 else 1 - v)) * math.sin(-math.pi / 2 + math.pi * u)), 16, 1, brass, (0.35, 0.008))
    for z in (-1, 1):
        s.tube([(0, 0, z * 0.1045), (0, 0, z * 0.121)], 0.0035, 8, brass)
s.lathe([(0.070, 0.0), (0.072, 0.006), (0.066, 0.016), (0.030, 0.024), (0.013, 0.036), (0.011, 0.060), (0.017, 0.072), (0.010, 0.084), (0.008, 0.094)], 22, walnut, disc=False)
F.prop("globe", s, 40, 90)

# ------------------------------------------------------------ pens and pencils

tin_lid, tin_ = paper("tin-lid", "tin-pencils.webp", 0.28, weight=1.4), surface("tin", "tex-steel.webp", (0.62, 0.60, 0.55), 0.20, (0.22, 0.36), 1.0, relief=0.0001, weight=0.7)
s = Shape()
s.loft(0.215, 0.105, 0.007, [(0.001, 0.0), (0.0, 0.001), (0.0, 0.0115), (0.0011, 0.0118), (0.0020, 0.0022)], tin_, 2)
s.grid(lambda u, v: ((u - 0.5) * 0.212, (v - 0.5) * 0.102, 0.0022), 1, 1, tin_, (0.212, 0.102))
F.prop("pencil-tin", s, 35, 14)
s = Shape()
s.box((0.215, 0.012, 0.105), tin_, (0, 0, 0.0525), 0.0016, faces={"-y": tin_lid}, skip="-z")
F.prop("pencil-tin-shut", s, 35, 10)
COLOURS = [(0.62, 0.02, 0.02), (0.75, 0.16, 0.01), (0.80, 0.42, 0.02), (0.80, 0.68, 0.05), (0.22, 0.48, 0.04), (0.02, 0.24, 0.07), (0.02, 0.34, 0.36), (0.03, 0.15, 0.50), (0.05, 0.03, 0.30), (0.28, 0.04, 0.32), (0.22, 0.09, 0.03), (0.02, 0.02, 0.022)]
m = Mat("pencil-wood")
cedar = m.finish(m.mix(m.noise(1, 3, coord=m.coord(scale=(600, 600, 60))), (0.50, 0.28, 0.13), (0.72, 0.47, 0.25)), 0.8, weight=1.2)
# Each colour has its own paint in the picture: the game keeps no tints.
for i, colour in enumerate(COLOURS):
    m = Mat(f"pencil-{i}")
    n = m.noise(40, 3)
    paint = m.finish(m.mix(n, tuple(v * 0.86 for v in colour), colour), 0.24, normal=m.bump(m.noise(200, 2), 0.0001, 0.4), weight=0.8)
    for name, long in (("long", 0.175), ("short", 0.140), ("tin", 0.0812)):
        s = Shape()
        s.tube([(0, 0, 0), (0, 0, long)], 0.0037, 6, paint)
        s.tube([(0, 0, long), (0, 0, long + 0.013)], [0.0036, 0.0013], 6, cedar, caps=False)
        s.tube([(0, 0, long + 0.0122), (0, 0, long + 0.0172)], [0.00135, 0.0002], 5, paint, caps=False)
        F.prop(f"pencil-{name}-{i}", s, 30, 12)
stone = surface("cup", "tex-stoneware.webp", (0.30, 0.36, 0.38), 0.10, (0.20, 0.36), relief=0.0006, weight=0.9, worn=(0.24, 0.13, 0.07), wear=0.8)
s = Shape()
s.lathe([(0.036, 0.0), (0.039, 0.004), (0.0405, 0.095), (0.0398, 0.0975)], 20, stone, disc=False)
s.lathe([(0.0398, 0.0975), (0.0368, 0.095), (0.0350, 0.030)], 20, stone, disc=False)
s.lathe([(0.0355, 0.030), (0, 0.030)], 12, stone, disc=True)
F.prop("cup", s, 40, 24)

# ------------------------------------------------------------ what they stand on

STEP = dict(picture="tex-tabletop.webp", span=0.60, colour=(0.34, 0.235, 0.115), rough=(0.34, 0.52), relief=0.0004, weight=0.75, bevel=0.003, worn=(0.46, 0.35, 0.22), wear=0.7, rub=0.1, dust=0.25)
oak = surface("step-oak", grain="x", **STEP)
for name, w, h in (("low", 0.92, 0.115), ("cube", 0.300, 0.215)):
    d = 0.170 if name == "low" else 0.200
    s = Shape()
    s.box((w, d, 0.018), oak, (0, 0, h - 0.009), 0.002, cuts=(8 if w > 0.5 else 3, 3, 1))
    s.box((w - 0.036, 0.016, h - 0.018), oak, (0, -d / 2 + 0.012, (h - 0.018) / 2), skip="+x -x +z -z")
    for x in (-1, 1):
        s.box((0.018, d - 0.004, h - 0.018), oak, (x * (w / 2 - 0.009), 0, (h - 0.018) / 2), 0.0015, skip="+z -z")
    F.prop(f"step-{name}", s, 35, 20)

# ------------------------------------------------------------ groups


def show(g, name, x, y, z, turn=0, lean=15):
    """A book on an easel, leaning back."""
    w, h, t = BOOKS[name][:3]
    c_, s_ = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    g.add("easel", x, y, z, turn=turn)
    off = 0.032  # the book's foot sits in the hooks, in front of the easel's middle
    g.add(f"book-{name}", x + off * s_, y + off * c_, z + 0.0075, yaw=turn, tilt=(-lean, 0))


def heap(g, names, x, y, z, turn=0):
    """Books lying in a pile, spines to the street."""
    for name in names:
        w, h, t = BOOKS[name][:3]
        g.add(f"book-{name}", x + rng.uniform(-0.006, 0.006), y + rng.uniform(-0.006, 0.006), z + t / 2, yaw=90 + turn + rng.uniform(-9, 9), tilt=(-90, 0), pivot=(0, 0, h / 2))
        z += t


def row(g, x, y, z, order, lean_last=0):
    for i in order:
        t, h, d = BOOKS[f"spine-{i}"]
        g.add(f"spine-{i}", x + t / 2, y + rng.uniform(-0.006, 0.006), z, turn=rng.uniform(-1.5, 1.5), tint=rng.uniform(0.92, 1.05))
        x += t + 0.0012
    return x


g = F.group("books-new", "New novels on easels, piles, a row of spines, a globe", ["books", "library", "gift"], 0.98, 0.49)
g.add("step-low", 0, 0.105)
top = 0.115
end = row(g, -0.440, 0.085, top, [0, 14, 6, 3, 17, 10, 1, 21, 8, 13, 2])
g.add("globe", 0.055, 0.105, top, turn=-20)
show(g, "praha", 0.290, 0.100, top, turn=-7)
show(g, "tramvaj", -0.375, 0.330, 0, turn=6)
show(g, "ledar", -0.222, 0.335, 0, turn=-3)
g.add("open-book", 0.002, 0.378, 0, turn=5)
show(g, "hvezdy", 0.418, 0.325, 0, turn=-9)
heap(g, ["dejiny", "houby", "tramvaj"], 0.243, 0.385, 0, turn=5)
g.add("card-news", -0.020, 0.240, 0, turn=3)

g = F.group("books-stationery", "Picture and cookery books, notebooks, pencils in a tin and a cup", ["stationery", "books", "gift", "toys"], 0.98, 0.49)
g.add("step-cube", -0.310, 0.125, turn=3)
show(g, "jezek", -0.310, 0.105, 0.215, turn=5)
show(g, "kucharka", -0.040, 0.130, 0, turn=2)
show(g, "houby", 0.160, 0.135, 0, turn=-6)
for i, (x, turn) in enumerate(((0.300, -4), (0.306, -9), (0.313, -14))):
    g.add("sesit", x, 0.125 + i * 0.020, 0, turn=turn, tilt=(-13, 0), tint=1.0 - 0.05 * i)
show(g, "marble", 0.410, 0.250, 0, turn=-14)
heap(g, ["marble", "zahrada", "basne"], -0.375, 0.330, 0, turn=12)
g.add("pencil-tin", 0.035, 0.400)
g.add("pencil-tin-shut", 0.050, 0.262, turn=3, tilt=(-12, 0))
for i, colour in enumerate(COLOURS):
    if i in (4, 9):
        continue  # two are out
    x = 0.035 - 0.0945 + i * 0.0172
    y = 0.352 + rng.uniform(-0.0015, 0.0015)
    # They lie in the tin, points to the street; it is a small tin, so they are cut to its length.
    g.add(f"pencil-tin-{i}", x, y, 0.0060, tilt=(90, 0))
cx, cy = 0.255, 0.330
g.add("cup", cx, cy)
for i in range(9):
    a, lean = i * 2.4, rng.uniform(6, 12)
    x, y = cx - 0.018 * math.cos(a), cy + 0.018 * math.sin(a)
    g.add(f"pencil-{'long' if i % 3 else 'short'}-{(i * 5) % 12}", x, y, 0.032, tilt=(lean * math.sin(a), lean * math.cos(a)))
g.add("pencil-long-4", 0.165, 0.425, 0.0037, yaw=80, tilt=(90, 0))
g.add("sesit", -0.190, 0.375, 0.002, yaw=14, tilt=(-90, 0), pivot=(0, 0, 0.105))
g.add("sesit", -0.185, 0.380, 0.0058, yaw=4, tilt=(-90, 0), pivot=(0, 0, 0.105), tint=0.94)

F.join("books-wide", "Both bookshop windows side by side", ["books", "stationery"], 1.90, [("books-new", -0.46), ("books-stationery", 0.49)])
F.build()
