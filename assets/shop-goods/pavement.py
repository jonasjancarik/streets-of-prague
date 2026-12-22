"""What cafés and pubs put out on the pavement: see kit.py for how to run it.

Origins are on the ground in the middle of the footprint. People walk right up to these,
so they have all three levels.
"""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import Family, Mat, Shape, glass
from stuff import drink, paper, plain, surface
import tableware

F = Family("pavement", 2048)
rng = random.Random(33)
clear = glass("clear", (0.30, 0.36, 0.34), 0.13)
steel = surface("steel", "tex-steel.webp", (0.52, 0.52, 0.51), 0.20, (0.26, 0.44), 1.0, relief=0.0001, weight=0.6)
lip = glass("lip", (0.70, 0.78, 0.75), 0.34)
GREEN, PRIMER, RUST = (0.020, 0.058, 0.040), (0.16, 0.15, 0.135), (0.17, 0.070, 0.028)
frame = surface("frame-green", "tex-paint-metal.webp", GREEN, 0.30, (0.28, 0.46), relief=0.0003, weight=0.6, bevel=0.0012, worn=RUST, wear=0.9, dirt=0.7, chips=1.0, splash=0.22)

# ------------------------------------------------------------ folding chair

slat = surface("slat", "tex-slat.webp", (0.235, 0.165, 0.105), 0.30, (0.50, 0.74), relief=0.0006, weight=1.25, bevel=0.0025, worn=(0.30, 0.25, 0.19), wear=0.7, rub=0.25, dirt=0.8,
               boards=("Y", 0.046, 0.198))
s = Shape()
for x in (-1, 1):
    # The long bars run from the front feet to the top of the back, the short ones the other way.
    s.tube([(x * 0.192, -0.215, 0.0), (x * 0.192, -0.020, 0.34), (x * 0.192, 0.095, 0.545), (x * 0.192, 0.155, 0.68), (x * 0.192, 0.200, 0.82)], 0.0088, 8, frame)
    s.tube([(x * 0.170, 0.225, 0.0), (x * 0.170, -0.165, 0.440)], 0.0088, 8, frame)
    s.tube([(x * 0.181, -0.190, 0.438), (x * 0.181, 0.045, 0.438)], 0.0085, 6, frame)
    s.tube([(x * 0.160, -0.0002, 0.255), (x * 0.204, -0.0002, 0.255)] if x > 0 else [(x * 0.204, -0.0002, 0.255), (x * 0.160, -0.0002, 0.255)], 0.0062, 7, steel)
for y, z in ((-0.180, 0.060), (0.172, 0.060)):
    s.tube([(-0.19, y, z), (0.19, y, z)], 0.0062, 6, frame, caps=False)
for i in range(6):
    s.box((0.388, 0.040, 0.015), slat, (rng.uniform(-0.0015, 0.0015), -0.175 + i * 0.046, 0.4545 + rng.uniform(-0.0006, 0.0006)), 0.003)
for y, z, tilt in ((0.143, 0.675, -20), (0.181, 0.775, -18)):
    with s.at(0, y, z, rot=(tilt, 0, 0)):
        def curve(u):
            return 0.020 * (1 - (2 * u - 1) ** 2) - 0.006
        n = 8
        s.grid(lambda u, v: ((u - 0.5) * 0.376, curve(u) - 0.006, (v - 0.5) * 0.072), n, 1, slat, (0.376, 0.072))
        s.grid(lambda u, v: ((0.5 - u) * 0.376, curve(u) + 0.006, (v - 0.5) * 0.072), n, 1, slat, (0.376, 0.072))
        s.grid(lambda u, v: ((u - 0.5) * 0.376, curve(u) - 0.006 + 0.012 * v, 0.036), n, 1, slat, (0.376, 0.012))
        s.grid(lambda u, v: ((0.5 - u) * 0.376, curve(u) - 0.006 + 0.012 * v, -0.036), n, 1, slat, (0.376, 0.012))
F.prop("chair-metal", s, 40, 150)
g = F.group("bistro-chair-metal", "Folding steel chair with oiled slats", ["bistro", "restaurant", "cafe", "pub"], 0.41, 0.46, "floor")
g.add("chair-metal", 0, 0)

# ------------------------------------------------------------ table, ashtray, beer



def used_top(m, base, rough):
    """Rings where wet glasses stood, rain dried on the paint, chips along the rim gone to rust."""
    c = m.coord()
    chips = m.math("MULTIPLY", m.edge(0.004, 6), m.ramp(m.noise(60, 4, 0.65, coord=c), (0.46, 0.0), (0.54, 1.0)))
    chips = m.math("MAXIMUM", chips, m.ramp(m.noise(34, 3, 0.55, coord=c), (0.735, 0.0), (0.75, 1.0)))
    base = m.mix(chips, base, m.mix(m.noise(180, 3, coord=c), RUST, PRIMER))
    rings = 0.0
    for x, y, r in ((-0.02, -0.13, 0.034), (0.10, 0.02, 0.036), (0.085, 0.045, 0.036), (-0.17, 0.02, 0.032)):
        d = m.node("VectorMath", {0: c, 1: (x, y, 0.73)}, operation="DISTANCE").outputs["Value"]
        ring = m.ramp(m.math("ABSOLUTE", m.math("SUBTRACT", d, r)), (0.0008, 1.0), (0.0026, 0.0))
        rings = m.math("MAXIMUM", rings, m.math("MULTIPLY", ring, m.ramp(m.noise(28, 2, coord=c), (0.40, 0.0), (0.60, 1.0))))
    drops = m.ramp(m.math("ABSOLUTE", m.math("SUBTRACT", m.cells(46, c), 0.30)), (0.02, 1.0), (0.07, 0.0))  # edges of dried drops
    film = m.math("MULTIPLY", m.ramp(m.noise(6, 5, 0.7, coord=c), (0.42, 0.0), (0.80, 0.30)), m.math("ADD", 0.45, m.math("MULTIPLY", drops, 0.55)))
    base = m.mix(m.math("MAXIMUM", film, m.math("MULTIPLY", rings, 0.5)), base, (0.19, 0.20, 0.175))
    return base, m.math("ADD", rough, m.math("ADD", m.math("MULTIPLY", film, 0.7), m.math("MULTIPLY", chips, 0.35)), clamp=True)


top = surface("table-top", "tex-paint-metal.webp", (0.024, 0.070, 0.048), 0.30, (0.24, 0.40), relief=0.0003, weight=1.45, bevel=0.002, dirt=0.4, chips=0.9, more=used_top)
s = Shape()
T = 0.73
s.lathe([(0.3005, T - 0.003), (0.294, T), (0.24, T), (0.18, T), (0.12, T), (0.06, T), (0, T)], 56, top, disc=True)
s.lathe([(0.292, T - 0.030), (0.3005, T - 0.026), (0.3035, T - 0.012), (0.3005, T - 0.003)], 56, frame, disc=False)
s.lathe([(0, T - 0.016), (0.292, T - 0.016)], 18, frame, disc=True)
for a in (0, 1):
    y, half = 0.225 * (1 if a else -1), 0.200 if a else 0.182
    for x in (-half, half):
        s.tube([(x, y, 0.0), (x, -y * 0.72, T - 0.020)], 0.0095, 8, frame)
    s.tube([(-half, y * 0.86, 0.060), (half, y * 0.86, 0.060)], 0.0075, 6, frame, caps=False)
F.prop("pavement-table", s, 40, 110)

ash = surface("ashtray", "tex-steel.webp", (0.40, 0.40, 0.39), 0.12, (0.30, 0.50), 1.0, relief=0.0002, weight=1.3)
m = Mat("ash")
n = m.noise(300, 5, 0.7)
cinder = m.finish(m.ramp(n, (0.3, (0.05, 0.05, 0.05)), (0.6, (0.32, 0.31, 0.30)), (0.8, (0.55, 0.54, 0.52))), 0.98, normal=m.bump(n, 0.004), weight=1.0)
butt = plain("cigarette", (0.80, 0.78, 0.74), 0.9, weight=1.2)
tip = plain("cigarette-tip", (0.62, 0.34, 0.13), 0.85, weight=1.2, vary=0.25, scale=300)
s = Shape()
s.lathe([(0.040, 0.0), (0.049, 0.004), (0.054, 0.025), (0.056, 0.026)], 28, ash, disc=False)
s.lathe([(0.056, 0.026), (0.052, 0.0255), (0.045, 0.006)], 28, ash, disc=False)
s.lathe([(0.0455, 0.0075), (0, 0.0090)], 16, cinder, disc=True)
for x, y, z, turn, tilt, burnt in ((0.010, 0.012, 0.0115, 30, 90, 0.010), (-0.016, 0.004, 0.0115, 115, 88, 0.006), (0.002, -0.018, 0.0135, 200, 84, 0.014), (-0.040, -0.028, 0.0275, 38, 77, 0.018)):
    with s.at(x, y, z, rot=(0, tilt, turn)):
        s.tube([(0, 0, 0.0), (0, 0, 0.020)], 0.0038, 6, tip)
        s.tube([(0, 0, 0.020), (0, 0, 0.020 + burnt)], 0.0038, 6, butt, caps=False)
        s.tube([(0, 0, 0.020 + burnt), (0, 0, 0.0235 + burnt)], [0.0037, 0.0026], 6, cinder)
F.prop("ashtray", s, 40, 16)

beer = drink("beer", (1.0, 0.56, 0.06), (0.80, 0.30, 0.012), bubbles=0.7)
m = Mat("foam")
n = m.cells(330)
froth = m.ramp(n, (0.05, (0.62, 0.54, 0.38)), (0.35, (0.84, 0.79, 0.66)), (0.7, (0.90, 0.87, 0.78)))
low = m.math("ADD", m.xyz()[2], m.math("MULTIPLY", m.math("SUBTRACT", m.noise(210, 4, 0.7), 0.5), 0.007))
froth = m.mix(m.ramp(m.math("MULTIPLY", m.math("SUBTRACT", low, 0.056), 100), (0.10, 1.0), (0.42, 0.0)), froth, (1.0, 0.56, 0.06))
foam = m.finish(froth, 0.75, normal=m.bump(n, 0.0018, 0.8), weight=1.4)
s = Shape()
# The beer fills the glass to its wall, and the foam climbs it a little.
s.lathe([(0.0309, 0.008), (0.0337, 0.0575)], 22, beer, disc=False)
s.lathe([(0.0337, 0.0575), (0.0340, 0.0655)], 22, foam, disc=False)
s.lathe([(0.0340, 0.0655), (0.0318, 0.0632), (0.0200, 0.0618), (0, 0.0622)], 22, foam, disc=True)
s.lathe([(0.0312, 0.007), (0.0385, 0.1415)], 22, clear, disc=False)
s.lathe([(0.0300, 0.0), (0.0312, 0.007)], 22, lip, disc=False)  # the thick foot and the lip catch the light
s.lathe([(0.0385, 0.1415), (0.0380, 0.1435), (0.0368, 0.1425)], 22, lip, disc=False)
s.lathe([(0.0368, 0.1425), (0.0330, 0.066)], 22, clear, disc=False)
s.lathe([(0.0350, 0.098), (0.0334, 0.070)], 18, glass("lace", (0.85, 0.82, 0.72), 0.22), disc=False)  # foam left on the glass
F.prop("beer-glass", s, 40, 24)
s = Shape()
s.box((0.094, 0.094, 0.0016), plain("coaster-edge", (0.60, 0.55, 0.45), 0.95, weight=0.4), (0, 0, 0.0008),
      faces={"+z": paper("coaster", "label-beer.webp", 0.9, weight=1.8)}, skip="-z")
F.prop("coaster", s, 40, 10)
tableware.crumpled_napkin(F)
g = F.group("bistro-pavement-table", "Round folding table: ashtray in use, half a beer", ["bistro", "restaurant", "cafe", "pub"], 0.61, 0.61, "floor")
g.add("pavement-table", 0, 0)
g.add("ashtray", 0.085, -0.060, T, turn=25)
g.add("coaster", -0.095, 0.080, T, turn=17)
g.add("beer-glass", -0.098, 0.083, T + 0.0016, turn=40)
g.add("coaster", 0.125, 0.130, T, turn=-38, tint=0.93)
g.add("crumpled-napkin", -0.010, -0.165, T, turn=80, scale=0.8)

# ------------------------------------------------------------ A-board

m = Mat("aboard-chalk")
p = m.picture("menu-aboard.webp")
p = m.splash(m.tone(p, val=1.12), 0.42)
chalk = m.finish(p, m.ramp(m.grey(p), (0.05, 0.6), (0.5, 0.95)), normal=m.bump(m.noise(400, 3), 0.0002, 0.5), weight=1.2)
m = Mat("blackboard")
n = m.noise(12, 5, 0.65, coord=m.coord(scale=(1, 1, 2.5)))
wiped = m.noise(1, 5, 0.7, coord=m.coord(scale=(14, 60, 60), turn=(0, 12, 0)))  # yesterday's menu, wiped off
b = m.ramp(m.math("ADD", m.math("MULTIPLY", n, 0.5), m.math("MULTIPLY", wiped, 0.5)), (0.38, (0.016, 0.017, 0.018)), (0.66, (0.085, 0.087, 0.086)))
blackboard = m.finish(m.splash(b, 0.42), m.ramp(wiped, (0.3, 0.55), (0.7, 0.9)), normal=m.bump(m.noise(400, 3), 0.0002, 0.5), weight=0.5)
PINE = dict(picture="tex-wood-pine.webp", colour=(0.27, 0.165, 0.066), span=0.34, rough=(0.36, 0.60), relief=0.0005, weight=0.9, bevel=0.003,
            worn=(0.20, 0.155, 0.11), wear=0.9, rub=0.3, dirt=1.0, splash=0.34)
rail = surface("aboard-h", grain="x", **PINE)
stile = surface("aboard-v", grain="z", shift=(0.1, 0.3, 0), **PINE)
AW, AH, LEAN = 0.58, 1.00, 13
long = AH / math.cos(math.radians(LEAN))
s = Shape()
for back in (False, True):
    with s.at(0, 0, 0, rot=(0, 0, 180 if back else 0)), s.at(0, -0.004, AH, rot=(-LEAN, 0, 0)):
        for x in (-1, 1):
            s.box((0.045, 0.022, long), stile, (x * (AW - 0.045) / 2, -0.012, -long / 2), 0.003)
        for z in (-0.030, -0.835):
            s.box((AW - 0.09, 0.020, 0.050), rail, (0, -0.012, z), 0.003, skip="+x -x")
        face = chalk if not back else blackboard
        s.grid(lambda u, v: ((u - 0.5) * (AW - 0.09), -0.014, -0.810 + 0.755 * v), 1, 1, face, (AW - 0.09, 0.755))
        with s.density(0.5):
            s.grid(lambda u, v: ((0.5 - u) * (AW - 0.09), -0.004, -0.810 + 0.755 * v), 1, 1, blackboard, (AW - 0.09, 0.755))
for x in (-1, 1):
    s.box((0.050, 0.034, 0.004), steel, (x * 0.18, 0, AH + 0.001), 0.001)
    s.tube([(x * 0.266, -0.118 * t, 0.52 - 0.055 * (1 - t * t)) for t in (-1, -0.5, 0, 0.5, 1)], 0.0022, 4, steel, caps=False)
F.prop("a-board", s, 35, 60)
g = F.group("bistro-a-board", "Folding pavement board with today's menu", ["bistro", "restaurant", "cafe"], AW, 0.50, "floor")
g.add("a-board", 0, 0)

F.build()
