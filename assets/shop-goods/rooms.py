"""The room behind a shop window as one picture with depth, for trades that have goods here.

  blender -b --factory-startup --python-exit-code 1 -P assets/shop-goods/rooms.py -- OUT_DIR books|pharmacy [--samples 256]

Writes OUT_DIR/room-<trade>.exr and room-<trade>-shell.exr, the same room without what stands
free in it. The view is that of assets/facades/shop-kit.py: squarely from the street, 8 m before the
plane where the window display ends. shop-room-pack.py there turns them into pictures.
Metres as in the shopfront: x to the right, y into the shop, z up from the pavement.
"""
import math
import random
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import MATS, Mat, Shape
from stuff import paper, plain, surface

args = sys.argv[sys.argv.index("--") + 1:]
out, trade = Path(args[0]), args[1]
samples = int(args[args.index("--samples") + 1]) if "--samples" in args else 256
XL, XR, YF, YB, F, TOP = -0.35, 5.60, 0.80, 5.0, 0.12, 3.05
WARM = (1.0, 0.80, 0.56)

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
rng = random.Random(11)
fixed, loose = Shape(), Shape()   # loose: left out of the shell


def glow(name, colour, strength):
    m = Mat(name)
    m.finish((0, 0, 0))
    m.ends["normal"] = m.node("Emission", {"Color": (*colour, 1), "Strength": strength}).outputs[0]
    return name


def lamp(kind, at, power, size=0.1, to=(0, 0, -1), wide=None, angle=100, free=False):
    from mathutils import Vector
    d = bpy.data.lights.new("lamp", kind)
    d.energy, d.color = power * 1.4, WARM
    if kind == "AREA":
        d.shape, d.size, d.size_y = "RECTANGLE", size, wide or size
    else:
        d.shadow_soft_size = size
    if kind == "SPOT":
        d.spot_size, d.spot_blend = math.radians(angle), 0.6
    o = bpy.data.objects.new("lamp", d)
    o.location, o.rotation_euler = at, Vector(to).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(o)


def slab(s, a, b, mat, bevel=0.0, **more):
    s.box([q - p for p, q in zip(a, b)], mat, [(p + q) / 2 for p, q in zip(a, b)], bevel, **more)


def shell(wall, floor, ceiling, skirting):
    s = fixed
    slab(s, (XL, 0.42, F - 0.1), (XR, YB, F), floor)
    slab(s, (XL - 0.1, YF, F), (XL, YB, TOP), wall)
    slab(s, (XR, 0.42, F), (XR + 0.1, YB, TOP), wall)
    slab(s, (XL, YB, F), (XR, YB + 0.1, TOP), wall)
    slab(s, (XL, 0.42, TOP), (XR, YB, TOP + 0.1), ceiling)
    for y0, y1, x in ((YF, YB, XL), (YF, YB, XR - 0.018)):
        slab(s, (x, y0, F), (x + 0.018, y1, F + 0.10), skirting, 0.003)


def books():
    oak = dict(picture="tex-wood-oak.webp", rough=(0.45, 0.7), dirt=0.5)
    wood = surface("case", colour=(0.30, 0.175, 0.085), span=0.55, relief=0.0004, worn=(0.44, 0.29, 0.16), grain="z", **oak)
    shelf = surface("shelf", colour=(0.32, 0.19, 0.095), span=0.55, relief=0.0004, worn=(0.46, 0.31, 0.17), **oak)
    floor = surface("floor", colour=(0.27, 0.165, 0.085), span=0.9, relief=0.0008, boards=("Y", 0.12, 0.0), rub=0.25, **oak)
    plaster = surface("plaster", "tex-stoneware.webp", (0.60, 0.53, 0.41), 1.3, (0.75, 0.92), relief=0.0006, contrast=0.12, dirt=0.4)
    white = surface("ceiling", "tex-stoneware.webp", (0.66, 0.62, 0.54), 1.6, (0.8, 0.95), relief=0.0004, contrast=0.10)
    iron = surface("iron", "tex-iron.webp", (0.035, 0.035, 0.037), 0.3, (0.35, 0.6), 0.6)
    rug = surface("rug", "tex-linen.webp", (0.20, 0.035, 0.030), 0.5, (0.9, 1.0), relief=0.0015)
    m = Mat("pages")
    leaves = m.noise(1, 3, 0.6, coord=m.coord(scale=(260, 260, 40)))
    pages = m.finish(m.mix(leaves, (0.50, 0.44, 0.32), (0.76, 0.70, 0.57)), 0.9)
    backs, sides = [], [plain(f"side-{i}", c, 0.5, scale=60) for i, c in enumerate(((0.03, 0.035, 0.06), (0.16, 0.03, 0.03), (0.42, 0.38, 0.30), (0.05, 0.09, 0.06)))]
    for part in "ab":
        for k, (hue, sat, val) in enumerate(((0.5, 0.85, 0.85), (0.56, 0.75, 0.70), (0.45, 0.70, 0.95))):
            backs.append(paper(f"backs-{part}{k}", f"spines-{part}.webp", 0.42, tone=(sat, val)))
            tone = next(n for n in MATS[backs[-1]].t.nodes if n.type == "HUE_SAT")
            tone.inputs["Hue"].default_value = hue
    fronts = [paper(f"front-{n}", f"book-{n}.webp", 0.3) for n in ("tramvaj", "zahrada", "ledar", "kucharka", "houby", "jezek", "hvezdy", "dejiny", "praha")]
    shell(plaster, floor, white, wood)

    def volume(s, x, t, h, d):
        """A book in a shelf of its own axes: x along it, back towards -y."""
        i = rng.randrange(12)
        s.grid(lambda u, v: (x + u * t, -d - 0.003 * math.sin(math.pi * u), h * v), 2, 1, rng.choice(backs), (t, h), art=(i / 12 + 0.003, 0, (i + 1) / 12 - 0.003, 1))
        s.box((t, d, h), rng.choice(sides), (x + t / 2, -d / 2, h / 2), skip="-y -z +z")
        s.box((t - 0.004, d - 0.004, 0.001), pages, (x + t / 2, -d / 2, h - 0.004), skip="-z")

    def cover(s, x, w, lean=12, front=None):
        with s.at(x, -0.10, 0.0, rot=(-lean, 0, 0)):
            s.box((w, 0.022, w * 1.5), pages, (w / 2, 0, w * 0.75), faces={"-y": front or rng.choice(fronts), "-x": sides[0], "+y": sides[0]})

    def pile(s, x, y, z, n, turn=0):
        with s.at(x, y, z, rot=(0, 0, turn)):
            at = 0.0
            for k in range(n):
                t, w = rng.uniform(0.016, 0.036), rng.uniform(0.13, 0.17)
                with s.at(rng.uniform(-0.01, 0.01), rng.uniform(-0.01, 0.01), at + t / 2, rot=(0, 0, rng.uniform(-6, 6))):
                    s.box((w, w * 1.48, t), rng.choice(sides), faces={"+z": rng.choice(fronts), "+x": pages, "+y": pages})
                at += t + 0.0004
        return z + at

    def row(s, wide, room, deep):
        """Fills one shelf: mostly upright, some leaning, a cover shown, a gap here and there."""
        x = rng.uniform(0.004, 0.02)
        while x < wide - 0.05:
            what = rng.random()
            if what < 0.035 and x < wide - 0.22:
                cover(s, x + 0.01, rng.uniform(0.13, 0.17))
                x += 0.20
            elif what < 0.05:
                x += rng.uniform(0.05, 0.14)
            elif what < 0.065 and x < wide - 0.26:
                pile(s, x + 0.12, -0.13, 0, rng.randint(2, 5), 90)
                x += 0.25
            else:
                h0, d0 = rng.uniform(0.18, min(0.26, room - 0.03)), rng.uniform(0.12, 0.17)
                for _ in range(rng.randint(3, 11)):
                    t = rng.uniform(0.012, 0.040)
                    if x + t > wide - 0.01:
                        break
                    h = min(room - 0.02, h0 + rng.uniform(-0.018, 0.018))
                    if rng.random() < 0.05 and x + t + 0.05 < wide:
                        with s.at(x, 0, 0, rot=(0, -9, 0)):
                            volume(s, 0.0, t, h * 0.96, d0)
                        x += t + 0.045
                    else:
                        volume(s, x, t, h, d0 + rng.uniform(-0.008, 0.008))
                        x += t + rng.uniform(0.0005, 0.002)

    def case(at, turn, wide, high=2.42, deep=0.26, pitch=0.315):
        """at: its left back corner on the floor, facing -y before the turn."""
        s = fixed
        with s.at(*at, rot=(0, 0, turn)):
            for x in (0, wide - 0.022):
                s.box((0.022, deep, high), wood, (x + 0.011, -deep / 2, high / 2), 0.0015)
            s.box((wide, 0.010, high), wood, (wide / 2, -0.005, high / 2), skip="+y")
            s.box((wide, deep, 0.09), wood, (wide / 2, -deep / 2 + 0.01, 0.045))
            s.box((wide + 0.05, deep + 0.04, 0.045), shelf, (wide / 2, -deep / 2 - 0.01, high + 0.02), 0.004, steps=2)
            s.box((wide + 0.02, deep + 0.015, 0.05), shelf, (wide / 2, -deep / 2 - 0.005, high - 0.03), 0.003)
            z = 0.09
            while z < high - 0.25:
                s.box((wide - 0.044, deep - 0.012, 0.022), shelf, (wide / 2, -deep / 2 + 0.002, z), 0.0015)
                with s.at(0.024, -0.050, z + 0.0115):
                    row(s, wide - 0.05, min(pitch, high - 0.08 - z) - 0.024, deep)
                z += pitch

    for i in range(4):
        case((XL, 4.70 - i * 0.92 - 0.90, F), 90, 0.90)
    for i in range(3):
        case((XR, 4.70 - i * 0.92, F), -90, 0.90)
    for i in range(6):
        case((XL + 0.03 + i * 0.985, YB, F), 0, 0.975)

    # The table in the middle, with new books on it.
    s = loose
    tx, ty, tw, td, th = 2.05, 2.55, 1.70, 0.80, 0.76
    s.box((tw, td, 0.034), shelf, (tx, ty, F + th - 0.017), 0.003, steps=2)
    s.box((tw - 0.14, td - 0.14, 0.09), wood, (tx, ty, F + th - 0.08))
    for x in (-1, 1):
        for y in (-1, 1):
            s.box((0.055, 0.055, th - 0.03), wood, (tx + x * (tw / 2 - 0.07), ty + y * (td / 2 - 0.07), F + (th - 0.03) / 2), 0.003)
    for i in range(6):
        for j in range(3):
            if (i, j) in ((1, 1), (4, 2)):
                continue
            x, y = tx - 0.68 + i * 0.27 + rng.uniform(-0.015, 0.015), ty - 0.26 + j * 0.25
            top = pile(s, x, y, F + th, rng.randint(1, 3 + 2 * j), rng.uniform(-6, 6))
            if j == 2 and i % 2:
                with s.at(x - 0.07, y + 0.06, top):
                    cover(s, 0, 0.14)
    # The counter by the right wall, a lamp on it.
    cx, cy = 4.62, 3.55
    s.box((1.15, 0.55, 0.96), wood, (cx, cy, F + 0.48), 0.004, cuts=(3, 1, 1))
    s.box((1.23, 0.63, 0.035), shelf, (cx, cy, F + 0.978), 0.004, steps=2)
    pile(s, cx - 0.38, cy - 0.10, F + 0.996, 5, 8)
    pile(s, cx + 0.05, cy - 0.14, F + 0.996, 2, -5)
    shade = plain("shade", (0.030, 0.12, 0.075), 0.25, scale=60)
    with s.at(cx + 0.36, cy, F + 0.996):
        s.lathe([(0.075, 0), (0.075, 0.012), (0.010, 0.022), (0.008, 0.30), (0, 0.30)], 24, iron, disc=False)
        s.lathe([(0.10, 0.25), (0.085, 0.30), (0.045, 0.345), (0.012, 0.355)], 28, shade, disc=False)
        s.lathe([(0.012, 0.352), (0.043, 0.342), (0.083, 0.298), (0.098, 0.25)], 28, glow("shade-in", WARM, 5), disc=False)
    # A ladder against the back wall's cases.
    for x in (-0.19, 0.19):
        s.tube([(3.55 + x, 4.22, F), (3.55 + x * 0.9, 4.69, F + 2.32)], 0.017, 8, shelf)
    for k in range(8):
        f = (k + 0.7) / 8.4
        s.tube([(3.36, 4.22 + 0.47 * f, F + 2.32 * f), (3.74, 4.22 + 0.47 * f, F + 2.32 * f)], 0.012, 8, shelf)
    slab(s, (0.85, 1.75, F), (3.30, 3.45, F + 0.007), rug, 0.002)
    # Three opal globes over the table, a track over the shelves.
    opal = glow("opal", (1.0, 0.80, 0.58), 1.7)
    for x in (1.10, 2.62, 4.15):
        z, y = F + 2.18, 2.55
        s.tube([(x, y, z + 0.11), (x, y, TOP)], 0.004, 6, iron)
        with s.at(x, y, z):
            s.lathe([(0.115 * math.sin(math.pi * k / 12), -0.115 * math.cos(math.pi * k / 12)) for k in range(13)], 28, opal, disc=False)
            s.lathe([(0.040, 0.100), (0.040, 0.135), (0.0, 0.140)], 18, iron, disc=False)
        lamp("POINT", (x, y - 0.0, z - 0.16), 26, 0.10)
    for x0, x1, y0, y1, to in ((XL + 0.75, XL + 0.80, 1.1, 4.5, (-0.62, 0, -1)), (XR - 0.80, XR - 0.75, 1.9, 4.5, (0.62, 0, -1)), (0.4, 5.2, 4.20, 4.25, (0, 0.55, -1))):
        slab(fixed, (x0, y0, TOP - 0.05), (x1, y1, TOP - 0.02), iron)
        n = max(3, round(max(x1 - x0, y1 - y0) / 0.95))
        for k in range(n):
            f = (k + 0.5) / n
            lamp("SPOT", (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f, TOP - 0.12), 42, 0.03, to, angle=85)


def pharmacy():
    oak = dict(picture="tex-wood-oak.webp", rough=(0.4, 0.65), dirt=0.5)
    top_ = surface("counter-top", colour=(0.27, 0.155, 0.075), span=0.55, relief=0.0003, **oak)
    paint = surface("cabinet", "tex-paint-wood.webp", (0.56, 0.57, 0.50), 0.7, (0.35, 0.55), relief=0.0003, contrast=0.3, worn=(0.40, 0.31, 0.20))
    panel = surface("panel", "tex-paint-wood.webp", (0.50, 0.52, 0.45), 0.7, (0.35, 0.55), relief=0.0003, contrast=0.3)
    plaster = surface("plaster", "tex-stoneware.webp", (0.50, 0.56, 0.46), 1.3, (0.75, 0.92), relief=0.0006, contrast=0.12, dirt=0.4)
    white = surface("ceiling", "tex-stoneware.webp", (0.68, 0.66, 0.60), 1.6, (0.8, 0.95), relief=0.0004, contrast=0.10)
    dark, light_ = (surface(f"tile-{k}", "tex-stoneware.webp", c, 0.7, (0.22, 0.45), relief=0.0003, contrast=0.6, bevel=0.001) for k, c in (("dark", (0.055, 0.060, 0.058)), ("light", (0.52, 0.49, 0.42))))
    brass = surface("brass", "tex-steel.webp", (0.60, 0.38, 0.13), 0.2, (0.25, 0.45), 1.0)
    iron = plain("black", (0.02, 0.02, 0.022), 0.4)
    enamel = plain("enamel", (0.70, 0.68, 0.60), 0.25)
    shell(plaster, dark, white, panel)
    a = 0.30
    for i in range(int((XR - XL) / a) + 1):
        for j in range(int((YB - 0.5) / a) + 1):
            x, y = XL + (i + 0.5) * a, 0.5 + (j + 0.5) * a
            fixed.box((a - 0.004, a - 0.004, 0.004), light_ if (i + j) % 2 else dark, (x, y, F + 0.002), 0.0008, skip="-z")
    goods = []
    for name, w, h, d, c in (("tea", 0.090, 0.120, 0.055, (0.36, 0.52, 0.24)), ("pastilles", 0.104, 0.052, 0.022, (0.01, 0.06, 0.03)), ("vitamin", 0.062, 0.093, 0.05, (0.8, 0.13, 0.005)),
                             ("plasters", 0.105, 0.070, 0.028, (0.10, 0.45, 0.80)), ("gel", 0.165, 0.055, 0.042, (0.72, 0.72, 0.70)), ("spray", 0.046, 0.092, 0.040, (0.01, 0.42, 0.45)), ("cream", 0.062, 0.150, 0.036, (0.78, 0.42, 0.01))):
        goods.append((paper(f"front-{name}", f"rx-{name}.webp", 0.3), plain(f"side-{name}", c, 0.35, scale=60), w, h, d))
    for k, c in enumerate(((0.70, 0.70, 0.68), (0.05, 0.12, 0.36), (0.42, 0.06, 0.08), (0.62, 0.50, 0.30))):   # plain cartons between them
        m = plain(f"plain-{k}", c, 0.4, scale=60)
        goods.append((m, m, rng.uniform(0.05, 0.10), rng.uniform(0.07, 0.14), 0.05))

    def facings(s, wide, room, last=[None]):
        x = 0.015
        while x < wide - 0.12:
            pick = rng.choice([g for g in goods if g is not last[0]])
            last[0] = pick
            front, side, w, h, d = pick
            high = max(1, int((room - 0.03) / h)) if h < 0.08 else 1
            for _ in range(rng.randint(2, 5)):
                if x + w > wide - 0.01:
                    break
                for k in range(rng.randint(max(1, high - 1), high)):
                    s.box((w, d, h), side, (x + w / 2, -0.10 + rng.uniform(-0.006, 0.006), h * (k + 0.5)), faces={"-y": front})
                    if front == side:   # a printed panel and two lines of type
                        for z0, z1, x0, x1, mat in ((0.42, 0.92, 0.07, 0.93, enamel), (0.70, 0.80, 0.16, 0.80, iron), (0.54, 0.58, 0.16, 0.62, iron)):
                            y = -0.10 - d / 2 - (0.0075 if mat == iron else 0.0070)
                            s.grid(lambda u, v: (x + w * (x0 + (x1 - x0) * u), y, h * (k + z0 + (z1 - z0) * v)), 1, 1, mat, (w * (x1 - x0), h * (z1 - z0)))
                x += w + rng.uniform(0.002, 0.006)
            x += rng.uniform(0.01, 0.06)

    def dresser(at, turn, wide, high=2.45, drawers=True):
        s = fixed
        with s.at(*at, rot=(0, 0, turn)):
            deep, low = 0.42, 0.92
            s.box((wide, deep, low), panel, (wide / 2, -deep / 2, low / 2 + 0.0), 0.002)
            s.box((wide + 0.02, deep + 0.03, 0.030), top_, (wide / 2, -deep / 2 - 0.008, low + 0.015), 0.003, steps=2)
            n, rows_ = max(2, round(wide / 0.24)), 4
            w, h = (wide - 0.03) / n, (low - 0.13) / rows_
            for i in range(n):
                for j in range(rows_):   # small drawers with a knob and an enamel plate
                    x, z = 0.015 + (i + 0.5) * w, 0.10 + (j + 0.5) * h
                    s.box((w - 0.010, 0.016, h - 0.010), paint, (x, -deep - 0.006, z), 0.002, skip="+y")
                    s.box((w * 0.52, 0.003, 0.034), enamel, (x, -deep - 0.0150, z + h * 0.18), 0.001, skip="+y")
                    with s.at(x, -deep - 0.014, z - h * 0.16, rot=(90, 0, 0)):
                        s.lathe([(0.006, 0.0), (0.005, 0.010), (0.012, 0.018), (0.009, 0.026), (0, 0.028)], 10, brass, disc=False)
            back = 0.24
            for x in (0.011, wide - 0.011):
                s.box((0.022, back, high - low), paint, (x, -back / 2, (high + low) / 2 + 0.015), 0.0015)
            s.box((wide, 0.010, high - low), panel, (wide / 2, -0.005, (high + low) / 2), skip="+y")
            s.box((wide + 0.05, back + 0.05, 0.05), paint, (wide / 2, -back / 2 - 0.01, high + 0.02), 0.006, steps=2)
            z = low + 0.03
            while z < high - 0.2:
                if z > low + 0.05:
                    s.box((wide - 0.044, back - 0.01, 0.018), paint, (wide / 2, -back / 2, z), 0.0015)
                with s.at(0.024, -0.06, z + 0.0095):
                    facings(s, wide - 0.05, 0.24)
                z += 0.248

    for i in range(3):
        dresser((XL, 4.55 - i * 1.10 - 1.08, F), 90, 1.08)
    for i in range(2):
        dresser((XR, 4.55 - i * 1.10, F), -90, 1.08)
    for i in range(5):
        dresser((XL + 0.03 + i * 1.182, YB, F), 0, 1.172)
    # The counter across the room, with a till, a tray of pastilles and a brass scale.
    s, cx, cy = loose, 2.75, 3.10
    s.box((2.60, 0.55, 0.94), paint, (cx, cy, F + 0.47), 0.004)
    for k in range(5):
        s.box((0.44, 0.014, 0.66), panel, (cx - 1.02 + k * 0.51, cy - 0.279, F + 0.50), 0.006, steps=2)
    s.box((2.70, 0.64, 0.040), top_, (cx, cy, F + 0.960), 0.005, steps=2)
    z = F + 0.980
    with s.at(cx + 0.80, cy + 0.02, z, rot=(0, 0, 14)):
        s.box((0.20, 0.16, 0.02), iron, (0, 0.02, 0.01), 0.004)
        s.box((0.04, 0.03, 0.14), iron, (0, 0.03, 0.08))
        with s.at(0, 0, 0.27, rot=(-8, 0, 0)):
            s.box((0.40, 0.020, 0.25), iron, (0, 0, 0), 0.004)
    for k in range(4):
        front, side, w, h, d = goods[1]
        for j in range(3 - k // 2):
            s.box((w, d, h), side, (cx - 0.95 + k * 0.108, cy - 0.20, z + h * (j + 0.5)), faces={"-y": front})
    with s.at(cx - 0.18, cy, z):   # scale
        s.box((0.30, 0.14, 0.05), top_, (0, 0, 0.025), 0.004)
        s.lathe([(0.018, 0.05), (0.010, 0.07), (0.008, 0.30), (0.014, 0.32), (0, 0.335)], 12, brass, disc=False)
        s.tube([(-0.17, 0, 0.300), (0, 0, 0.310), (0.17, 0, 0.300)], 0.005, 8, brass)
        for x in (-0.165, 0.165):
            for q in range(3):
                t = q * 2.1
                s.tube([(x, 0, 0.298), (x + 0.055 * math.cos(t), 0.055 * math.sin(t), 0.135)], 0.0012, 5, brass)
            s.lathe([(0.0, 0.118), (0.045, 0.124), (0.062, 0.136)], 18, brass, disc=True)
            s.lathe([(0.062, 0.137), (0.045, 0.1255), (0.0, 0.1195)], 18, brass, disc=True)
    # A lit green cross over the dressers, opal bowls on the ceiling.
    green = glow("cross", (0.03, 1.0, 0.22), 1.6)
    for w, h in ((0.36, 0.12), (0.12, 0.36)):
        fixed.box((w, 0.03, h), green, (2.625, 4.72, F + 2.70), 0.002)
    opal = glow("opal", (1.0, 0.86, 0.68), 1.6)
    for x in (1.25, 4.00):
        with s.at(x, 2.55, TOP - 0.60):
            s.tube([(0, 0, 0.12), (0, 0, 0.60)], 0.006, 8, brass)
            s.lathe([(0.0, -0.085), (0.08, -0.075), (0.135, -0.035), (0.150, 0.015)], 28, opal, disc=False)
            s.lathe([(0.150, 0.015), (0.125, 0.060), (0.050, 0.105), (0.020, 0.13), (0, 0.13)], 28, opal, disc=False)
        lamp("POINT", (x, 2.55, TOP - 0.80), 36, 0.12)
    for x0, y0, x1, y1, n, to in ((XL + 0.85, 1.3, XL + 0.85, 4.3, 4, (-0.62, 0, -1)), (XR - 0.85, 2.4, XR - 0.85, 4.3, 3, (0.62, 0, -1)), (0.6, 4.05, 4.7, 4.05, 5, (0, 0.62, -1))):
        for k in range(n):
            f = (k + 0.5) / n
            lamp("SPOT", (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f, TOP - 0.03), 30, 0.03, to, angle=95)


{"books": books, "pharmacy": pharmacy}[trade]()
# What the window's own lamps throw back into the room.
lamp("AREA", (1.8, 0.86, 2.5), 30, 3.0, (0, 1, -0.55), 0.5)
for m in MATS.values():
    m.t.links.new(m.ends["normal"], m.out.inputs[0])
fixed.object("fixed", 35)
free = loose.object("loose", 35)

prefs = bpy.context.preferences.addons["cycles"].preferences if "cycles" in bpy.context.preferences.addons else None
if prefs is None:
    bpy.ops.preferences.addon_enable(module="cycles")
    prefs = bpy.context.preferences.addons["cycles"].preferences
prefs.compute_device_type = "OPTIX"
prefs.get_devices()
for d in prefs.devices:
    d.use = d.type == "OPTIX"
r, c = scene.render, scene.cycles
r.engine = "CYCLES"
c.device, c.samples, c.use_denoising, c.denoiser = "GPU", samples, True, "OPTIX"
c.max_bounces, c.sample_clamp_indirect = 10, 8
r.resolution_x, r.resolution_y, r.pixel_aspect_x, r.pixel_aspect_y = 1024, 1024, 2.0, 1.0   # twice as wide as high
scene.view_layers[0].use_pass_z = True
cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
scene.collection.objects.link(cam)
scene.camera = cam
wide = XR - XL
cam.location, cam.rotation_euler = ((XL + XR) / 2, YF - 8.0, 1.55), (math.radians(90), 0, 0)
cam.data.sensor_width, cam.data.lens = wide, 8.0
cam.data.shift_y = (0.08 + wide / 4 - 1.55) / wide
cam.data.clip_start = 8.0
if hasattr(r.image_settings, "media_type"):
    r.image_settings.media_type = "MULTI_LAYER_IMAGE"
r.image_settings.file_format, r.image_settings.color_depth = "OPEN_EXR_MULTILAYER", "32"
for name, hide in ((f"room-{trade}", False), (f"room-{trade}-shell", True)):
    free.hide_render = hide
    r.filepath = str(out / f"{name}.exr")
    bpy.ops.render.render(write_still=True)
    print("wrote", name, flush=True)
