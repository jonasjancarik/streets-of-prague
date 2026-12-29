"""Vídeňská bankovní jednota, Na Příkopě 390/3-5. Josef Zasche and Alexander Neumann, 1906 to 1908.

x = 0 is the middle of the front, y = 0 its left end, z = 0 is 195.4 m above sea; the west wall stands
against Dům ČKD. Plan, heights and yards come from IPR's city model. Thirteen axes, floors, cornice and
attic were measured in photographs (sources/na-prikope-3.md). The front on Provaznická and the yards
are plain guesses in the model's heights."""

import json
import math

import numpy as np
import shapely
from PIL import Image, ImageDraw, ImageFont
from shapely import union_all
from shapely.geometry import LineString, Polygon, box
from shapely.geometry.polygon import orient

from kit import (ROOT, Building, KitAtlas, Plane, Survey, add_glb, aged, moulding, noise, place, polygons, prune, slab,
                 unit, wall)

s = Survey("na-prikope-3", (-2989.96, 2772.739), 47.79, 195.4)
FOOT = -0.9
W0, W1 = -21.8, 21.7  # the front's ends; u runs from 0 to 43.5 along it
WIDE = W1 - W0
MID = 21.75
SIDE = [2.6, 5.65, 8.7]
PORTAL = 12.4
AXES = [*SIDE, PORTAL, MID - 6.2, MID - 3.1, MID, MID + 3.1, MID + 6.2, WIDE - PORTAL, *[WIDE - u for u in SIDE[::-1]]]
ROWS = [(13.2, 15.8), (17.6, 19.65), (21.2, 23.0)]
STONE = (166, 154, 130)
FLAT = [(0.5, 0.5)] * 4


# ---------------------------------------------------------------- pictures
def finish(im, seed, grain=3):
    a = np.asarray(im, float) + noise((im.height, im.width), 5, seed, grain)[:, :, None]
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def ashlar(size, across, down, seed, colour=STONE, joint=0.62):
    """Big smooth slabs with fine joints, sooty and washed by the rain."""
    w, h = size
    r = np.random.default_rng(seed)
    a = np.asarray(aged(colour, size, seed, blotch=5, streaks=5, soot=9, splash=4, patches=0), float).copy()
    a += noise(a.shape[:2], 0.8, seed + 5, 3)[:, :, None]
    for j in range(down):
        shift = (j % 2) * w / across / 2
        y0, y1 = round(j * h / down), round((j + 1) * h / down)
        for i in range(across):
            x0 = round(i * w / across + shift) % w
            cols = np.arange(x0, x0 + round(w / across)) % w
            a[y0:y1, cols] += r.normal(0, 4.5) + r.normal(0, 1, 3)
            a[y0:y1, [x0, (x0 + 1) % w]] *= joint
        a[y0:y0 + 2] *= joint
        a[y0 + 2:y0 + 3] += 9
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def room(seed, curtain):
    """An office window: dim room, pale curtains drawn aside."""
    w, h = 72, 116
    y = np.linspace(0, 1, h)[:, None, None]
    im = Image.fromarray(np.uint8(np.repeat(np.array([84, 94, 100]) * (1 - y) + np.array([42, 44, 46]) * y, w, 1)))
    d = ImageDraw.Draw(im)
    for side in (0, 1):
        for i in range(int(w * curtain / 4)):
            x = i * 4 if not side else w - 4 - i * 4
            t = 168 + 18 * math.sin(i * 1.7 + seed)
            d.rectangle([x, 0, x + 3, h], fill=(int(t), int(t * 0.98), int(t * 0.93)))
    if seed % 2:
        d.ellipse([w * 0.42, 12, w * 0.58, 20], fill=(214, 206, 180))
    return finish(im, seed)


def shop(size, seed, tones):
    """A lit shop: shelves, goods, spots under a dark ceiling."""
    w, h = size
    r = np.random.default_rng(seed)
    im = Image.new("RGB", size, (112, 100, 82))
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, w, h * 0.15], fill=(44, 42, 40))
    for x in range(8, w, 20):
        d.ellipse([x - 3, h * 0.12, x + 3, h * 0.12 + 5], fill=(236, 226, 198))
    for k in range(4):
        z = h * (0.36 + 0.165 * k)
        x = 4
        while x < w - 12:
            n, t = int(r.integers(6, 15)), h * r.uniform(0.05, 0.12)
            c = np.array(tones[r.integers(len(tones))]) + r.normal(0, 10, 3)
            d.rectangle([x, z - t, x + n, z], fill=tuple(int(v) for v in np.clip(c, 0, 255)))
            x += n + int(r.integers(2, 7))
        d.rectangle([0, z, w, z + 2], fill=(150, 138, 116))
    d.rectangle([0, h * 0.93, w, h], fill=(96, 86, 74))
    a = np.asarray(im, float) * np.linspace(1.08, 0.75, h)[:, None, None]
    return finish(Image.fromarray(np.uint8(np.clip(a, 0, 255))), seed)


def font(px, weight=700):
    f = ImageFont.truetype(str(ROOT / "rust/assets/fonts/Inter.ttf"), px)
    try:
        f.set_variation_by_axes([weight if b"eight" in a["name"] else a["default"] for a in f.get_variation_axes()])
    except (OSError, AttributeError, NotImplementedError):
        pass
    return f


def board(text, back, front, size=(300, 46)):
    im = Image.new("RGB", size, back)
    ImageDraw.Draw(im).text((size[0] / 2, size[1] / 2), text, font=font(30), fill=front, anchor="mm")
    return finish(im, 3, 2)


def metro_sign():
    im = Image.new("RGB", (384, 56), (18, 74, 52))
    d = ImageDraw.Draw(im)
    for x, c, t in ((10, (0, 140, 72), "A"), (60, (232, 176, 30), "B")):
        d.rectangle([x, 8, x + 42, 48], fill=c)
        d.text((x + 21, 28), t, font=font(32, 800), fill=(248, 248, 244) if t == "A" else (24, 24, 22), anchor="mm")
    d.text((122, 28), "Můstek", font=font(32, 700), fill=(240, 242, 238), anchor="lm")
    return im


def hall():
    """Behind the metro's doors: a lit hall, stairs going down between two rails."""
    w, h = 150, 130
    im = Image.new("RGB", (w, h), (120, 116, 106))
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, w, 26], fill=(150, 148, 140))
    for x in (28, 75, 122):
        d.rectangle([x - 14, 8, x + 14, 13], fill=(240, 238, 226))
    d.rectangle([30, 34, w - 30, 92], fill=(74, 70, 64))
    for i in range(9):
        d.rectangle([30 - i * 2, 92 + i * 4, w - 30 + i * 2, 95 + i * 4], fill=(150 - i * 6, 146 - i * 6, 136 - i * 6))
    for a, b in (((30, 74), (4, 118)), ((w - 30, 74), (w - 4, 118))):
        d.line([a, b], fill=(196, 198, 196), width=3)
    return finish(im, 14)


def door():
    im = Image.new("RGB", (120, 250), (46, 40, 34))
    d = ImageDraw.Draw(im)
    for x in (8, 64):
        for y0, y1 in ((8, 60), (70, 176), (186, 240)):
            d.rectangle([x, y0, x + 48, y1], outline=(84, 72, 54), width=3)
        d.rectangle([x + 9, 80, x + 39, 166], fill=(30, 34, 36))
    d.rectangle([58, 0, 61, 250], fill=(24, 21, 18))
    return finish(im, 8)


def patina(size, seed):
    a = np.array([90, 112, 97], float) + (noise((size[1], size[0]), 9, seed, 9) + noise((size[1], size[0]), 2.5, seed + 1, 6))[:, :, None] * (1, 0.85, 0.9)
    a -= np.linspace(0, 1, size[1])[:, None, None] * 10
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def felt(colour, seed):
    a = np.array(colour, float) + (noise((300, 300), 20, seed, 5) + noise((300, 300), 2, seed + 1, 3))[:, :, None]
    a[:, ::75] -= 16
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


GOODS = [(150, 60, 58), (62, 88, 124), (196, 176, 132), (70, 106, 80), (208, 200, 186), (52, 50, 56), (182, 120, 62)]
atlas = KitAtlas(
    2048,
    panes={**{f"pane-{i}": room(i + 1, c) for i, c in enumerate((0.16, 0.3, 0.1, 0.42))},
           "shop-wide": shop((440, 210), 5, GOODS), "pane-hall": hall(), "shop-1": shop((230, 130), 9, GOODS[::-1])},
    pictures={
        "aged-ashlar-trim": ashlar((620, 460), 3, 4, 11), "aged-smooth-trim": ashlar((256, 256), 1, 2, 12),
        "aged-base-trim": ashlar((420, 300), 3, 3, 13, (150, 140, 120)),
        "aged-yard-plaster": aged((176, 166, 146), (256, 256), 7, soot=12, patches=3),
        "aged-street-plaster": aged((186, 176, 152), (256, 256), 8, soot=18, patches=1),
        "aged-frieze-patina": patina((420, 128), 21), "aged-figure-patina": patina((256, 256), 25),
        "aged-figure-stone": aged((158, 148, 126), (256, 256), 26, blotch=6, soot=10, patches=0),
        "aged-roof-concrete": felt((92, 90, 88), 31), "aged-slope-metal": felt((104, 74, 62), 33),
        "door-picture": door(), "sign-books": board("KNIHY U ATLANTA", (22, 24, 28), (236, 228, 206)),
        "sign-bags": board("KABELKY", (26, 40, 32), (150, 214, 120)), "metro-board": metro_sign(),
    },
    colours={"reveal-trim": (138, 127, 107), "panel-trim": (156, 144, 121), "dark-metal": (48, 44, 38), "white-woodwork": (206, 202, 190),
             "fascia-metal": (64, 88, 90), "seam-metal": (84, 88, 84), "gilt-gold": (150, 118, 56), "shield-gold": (196, 152, 62),
             "floor-step": (120, 114, 104), "green-patina": (80, 100, 87), "soffit-plaster": (176, 166, 146)})
m = Building(atlas)
parts, _last = {}, [0]


def tally(name):
    n = len(m.indices) // 3
    parts[f"{name} {len(parts)}"] = n - _last[0]
    _last[0] = n


# ---------------------------------------------------------------- shapes
def beam(a, b, look, w, t, mat):
    a, b, look = (np.array(v, float) for v in (a, b, look))
    side, look = unit(np.cross(b - a, look)) * w / 2, unit(look)
    top = look * t
    m.face([a + side + top, b + side + top, b - side + top, a - side + top], mat, FLAT)
    m.face([a + side, b + side, b + side + top, a + side + top], mat, FLAT)
    m.face([a - side + top, b - side + top, b - side, a - side], mat, FLAT)


def pbar(p, a, b, d, w=0.06, t=0.05, mat="white-woodwork"):
    beam(p.lift(a, d), p.lift(b, d), p.normal, w, t, mat)


def rect(u0, z0, u1, z1):
    return np.array([(u0, z0), (u1, z0), (u1, z1), (u0, z1)], float)


def block(p, u0, z0, u1, z1, d0, d1, mat, uv=None):
    """A box on the wall from depth d0 to d1."""
    r = rect(u0, z0, u1, z1)
    p.strip(r, r, d0, d1, mat)
    p.fill(Polygon(r), mat, d1, uv or (u0, z0, max(u1 - u0, 1.5), max(z1 - z0, 1.5)))


def sashes(p, u0, z0, u1, z1, d, transom=0.68):
    k = 0.04
    for a, b in (((u0, z0 + k), (u1, z0 + k)), ((u0, z1 - k), (u1, z1 - k)), ((u0 + k, z0), (u0 + k, z1)), ((u1 - k, z0), (u1 - k, z1))):
        pbar(p, a, b, d, 0.08)
    z = z0 + (z1 - z0) * transom
    pbar(p, (u0, z), (u1, z), d, 0.09, 0.06)
    pbar(p, ((u0 + u1) / 2, z0), ((u0 + u1) / 2, z), d, 0.08, 0.055)


def window(p, u, z0, z1, pane, w=1.22, front=0.0, depth=0.32, mark=True):
    r = rect(u - w / 2, z0, u + w / 2, z1)
    if mark:
        p.cuts.append(Polygon(r))
    p.strip(r, r, front, -depth, "reveal-trim")
    p.fill(Polygon(r), pane, -depth, (u - w / 2, z0, w, z1 - z0))
    sashes(p, u - w / 2, z0, u + w / 2, z1, -depth)
    return Polygon(r)


def courses(p, material, w, h, depth=0, shape=None):
    shape = shape if shape is not None else (p.shape.difference(union_all(p.cuts)) if p.cuts else p.shape)
    if shape.is_empty:
        return
    a, b, c, d = shape.bounds
    for i in range(math.floor(a / w), math.ceil(c / w)):
        for j in range(math.floor(b / h), math.ceil(d / h)):
            p.fill(shape.intersection(box(i * w, j * h, i * w + w, j * h + h)), material, depth, (i * w, j * h, w, h))


class Catch:
    def __init__(self):
        self.p, self.n = [], []

    def face(self, p, material, uv, n):
        self.p.append(p)
        self.n.append(n)


FORMS = {}
path = ROOT / "assets/ornament/figure-youth/figure-youth.glb"  # Rodin's Age of Bronze, CC0 scan
data = path.read_bytes()
about = json.loads(data[20:20 + int.from_bytes(data[12:16], "little")])
catch, at = Catch(), 0
add_glb(catch, path, "aged-figure-stone")
for node in about["nodes"]:
    if "mesh" in node:
        n = sum(about["accessors"][q["indices"]]["count"] // 3 for q in about["meshes"][node["mesh"]]["primitives"])
        p, q = np.array(catch.p[at:at + n]), np.array(catch.n[at:at + n])
        keep = (p[..., 2].min(1) > 0.042) & (p[..., 2].max(1) > 0.064)  # without the scan's own plinth
        FORMS[node["name"].split("_")[-1]] = p[keep], q[keep]
        at += n


def stand(p, u, z, d, height, level, mat, mirror=False, turn=0.0, wide=1.0):
    """A figure with its middle d before the wall; `turn` degrees to its left."""
    q, n = FORMS[level]
    if mirror:
        q, n = q[:, ::-1] * (-1, 1, 1), n[:, ::-1] * (-1, 1, 1)
    c, s_ = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    R = np.array([[c, s_, 0], [-s_, c, 0], [0, 0, 1]])
    q, n = q @ R * (height * wide, height * wide, height), n @ R
    uv = np.clip(np.stack(((q[..., 0] + q[..., 1]) / 3.6 + 0.5, 0.97 - q[..., 2] / (height * 1.05)), -1), 0, 1)
    side = np.cross((0, 0, 1), p.normal)
    basis = np.stack((side, -p.normal, (0, 0, 1)))  # right, into the wall, up
    for a, b, t in zip(q, n, uv):
        m.face(p.lift((u, z), d) + a @ basis, mat, t, b @ basis)


# ---------------------------------------------------------------- the front
f = wall(m, (W0, 0), (W1, 0.3), FOOT, 24.5)
half = [(0, 26.7), (1.4, 26.7), (1.4, 27.5), (3.3, 27.5), (3.3, 26.25), (6.9, 26.25), (6.9, 27.35), (8.0, 27.35), (8.0, 27.15), (MID, 28.6)]
attic = [*half, *[(WIDE - u, z) for u, z in half[-2::-1]]]
f.shape = Polygon([(WIDE, FOOT), *attic[::-1], (0, FOOT)])

# upper floors: every axis stands in a shallow recess, with a panel between the windows
for k, u in enumerate(AXES):
    portal = k in (3, 9)
    low = 13.0 if not portal else 12.95
    zone = box(u - 0.74, low, u + 0.74, 23.12)
    f.cuts.append(zone)
    r = rect(u - 0.74, low, u + 0.74, 23.12)
    f.strip(r, r, 0, -0.12, "reveal-trim")
    glass = [window(f, u, z0, z1, f"pane-{(k * 3 + j) % 4}", front=-0.12, mark=False) for j, (z0, z1) in enumerate(ROWS)]
    f.fill(zone.difference(union_all(glass)), "aged-smooth-trim", -0.12, (u - 0.74, low, 3.4, 3.4 * 3))
    for z0, z1 in ((ROWS[0][1], ROWS[1][0]), (ROWS[1][1], ROWS[2][0])):
        a, b = z0 + 0.32, z1 - 0.2
        for w in (0.52, 0.36):
            q = rect(u - w, a + 0.52 - w, u + w, b - 0.52 + w)
            for c, d in zip(q, np.roll(q, -1, 0)):
                pbar(f, c, d, -0.12, 0.05, 0.035, "panel-trim")
        oval = np.column_stack((u + 0.1 * np.cos(np.arange(8) * math.tau / 8), (a + b) / 2 + 0.17 * np.sin(np.arange(8) * math.tau / 8)))
        f.relief(oval, -0.06, "dark-metal", -0.12)
        block(f, u - 0.7, z1 - 0.13, u + 0.7, z1 - 0.02, -0.12, -0.02, "panel-trim")
    block(f, u - 0.6, 23.86, u + 0.6, 24.02, 0, 0.05, "dark-metal")
tally("windows")

# slim gilt panels between the windows of the side groups
for u in (4.12, 7.18, WIDE - 4.12, WIDE - 7.18):
    q = rect(u - 0.23, 21.2, u + 0.23, 22.95)
    f.cuts.append(Polygon(q))
    f.strip(q, q, 0, -0.05, "gilt-gold")
    f.fill(Polygon(q), "panel-trim", -0.05)
    for c, d in zip(q, np.roll(q, -1, 0)):
        pbar(f, c, d, -0.05, 0.12, 0.055, "gilt-gold")
    block(f, u - 0.08, 22.1, u + 0.08, 22.7, -0.05, 0.02, "dark-metal")

# Franz Metzner's bronze relief round the five middle windows of the top floor
band = box(MID - 7.7, 20.95, MID + 7.7, 23.72)
holes = union_all([box(u - 0.74, 20, u + 0.74, 23.12) for u in AXES[4:9]])
band = band.difference(holes)
f.fill(band, "aged-frieze-patina", 0.06, (MID - 7.7, 20.95, 15.4 / 1.0, 2.77))
for poly in polygons(band):
    ring = np.array(orient(poly, 1).exterior.coords)[:-1]
    f.strip(ring, ring, 0, 0.06, "green-patina")
for i, u in enumerate([MID - 6.95, *[MID + 3.1 * k + 1.55 * 1 for k in (-2, -1, 0, 1)], MID + 6.95]):
    stand(f, u, 21.0, 0.1, 2.45, "far" if "far" in FORMS else sorted(FORMS)[0], "aged-figure-patina", mirror=i % 2 == 0, wide=1.15)
f.fill(Polygon(), "green-patina")
tally("relief")


# the arched windows of the banking floor
def arched(u, z0, spring, w, extra=0.0):
    r = w / 2 + extra
    t = np.radians(np.linspace(0, 180, 11))
    return np.array([(u - r, z0), (u + r, z0), *[(u + r * math.cos(a), spring + r * math.sin(a)) for a in t]])


for k, u in enumerate(AXES):
    inner = arched(u, 7.9, 10.15, 1.44)
    outer = arched(u, 7.78, 10.15, 1.44, 0.2)
    f.cuts.append(Polygon(outer).buffer(0))
    ring = [0, *range(1, len(outer))]
    f.strip(outer, outer, 0, 0.07, "panel-trim")
    f.fill(Polygon(outer).buffer(0).difference(Polygon(inner).buffer(0)), "aged-smooth-trim", 0.07, (u - 1, 7.9, 3.4, 3.4))
    f.strip(inner, inner, 0.07, -0.34, "reveal-trim")
    f.fill(Polygon(inner).buffer(0), f"pane-{(k * 2 + 1) % 4}", -0.34, (u - 0.72, 7.9, 1.44, 3.0))
    d = -0.34
    for a, b in (((u - 0.68, 7.9), (u - 0.68, 10.15)), ((u + 0.68, 7.9), (u + 0.68, 10.15)), ((u, 7.9), (u, 10.15)), ((u - 0.72, 7.95), (u + 0.72, 7.95))):
        pbar(f, a, b, d, 0.08)
    pbar(f, (u - 0.72, 10.0), (u + 0.72, 10.0), d, 0.1, 0.07)
    for a, b in zip(inner[2:], inner[3:]):
        pbar(f, a, b, d, 0.12)
    pbar(f, (u, 10.0), (u, 10.85), d, 0.06)
tally("arched floor")

# ground floor: three wide shops and the two portals
SHOPS = [(1.25, 10.05, "shop-wide", "fascia-metal", None, 5), (14.75, 19.45, "shop-1", "dark-metal", "sign-bags", 3), (19.85, 23.65, "shop-1", "dark-metal", "sign-books", 3),
         (24.05, 28.75, "shop-1", "dark-metal", "metro-board", 3), (WIDE - 10.05, WIDE - 1.25, "shop-wide", "fascia-metal", None, 5)]
# The metro's entrance (Můstek): the map leads a footway 4.7 m into the house here, 3 m wide.
P0, P1, PORCH, HIGH = 24.05, 27.1, 4.85, 3.4
for u0, u1, pane, fascia, sign, n in SHOPS:
    r = rect(u0, 0.12, u1, 6.35)
    if u0 == P0:
        r = np.array([(P0, FOOT), (P1, FOOT), (P1, 0.12), (u1, 0.12), (u1, 6.35), (P0, 6.35)])
        f.cuts.append(Polygon(r))
        f.strip(r, r, 0, -0.45, "reveal-trim")
        f.fill(box(P1, 0.12, u1, 0.42), "dark-metal", -0.45)
        f.fill(box(P1, 0.42, u1, 5.3).union(box(P0, HIGH, u1, 5.3)), pane, -0.45, (u0, 0.42, u1 - u0, 4.88))
        block(f, u0, 5.3, u1, 6.35, -0.45, -0.08, fascia)
        block(f, 24.45, 5.52, 28.35, 6.12, -0.08, -0.02, sign, (24.45, 5.52, 3.9, 0.6))
        for a, b in (((P1, 0.12), (P1, 5.3)), ((u1 - 0.05, 0.42), (u1 - 0.05, 5.3)), ((P0, HIGH), (u1, HIGH)), ((P0 + 1.5, HIGH), (P0 + 1.5, 5.3))):
            pbar(f, a, b, -0.45, 0.1, 0.08, "dark-metal")
        continue
    f.cuts.append(Polygon(r))
    f.strip(r, r, 0, -0.45, "reveal-trim")
    block(f, u0, 0.12, u1, 0.42, -0.45, -0.03, "dark-metal")  # flush, so that the map's ground behind it stays hidden
    f.fill(box(u0, 0.42, u1, 5.3), pane, -0.45, (u0, 0.42, u1 - u0, 4.88))
    block(f, u0, 5.3, u1, 6.35, -0.45, -0.08, fascia)
    if sign:
        w = min(u1 - u0 - 0.4, 3.9)
        c = (u0 + u1) / 2
        block(f, c - w / 2, 5.52, c + w / 2, 6.12, -0.08, -0.02, sign, (c - w / 2, 5.52, w, 0.6))
    for i in range(n + 1):
        u = min(max(u0 + (u1 - u0) * i / n, u0 + 0.05), u1 - 0.05)
        pbar(f, (u, 0.42), (u, 5.3), -0.45, 0.09, 0.08, "dark-metal")
    pbar(f, (u0, 3.1), (u1, 3.1), -0.45, 0.08, 0.07, "dark-metal")
for u in (PORTAL, WIDE - PORTAL):
    r = rect(u - 1.05, 0.1, u + 1.05, 5.1)
    f.cuts.append(Polygon(rect(u - 2.05, FOOT, u + 2.05, 6.42)))
    f.strip(r, r, 0.12, -0.9, "reveal-trim")
    f.fill(Polygon(r), "door-picture", -0.9, (u - 1.05, 0.1, 2.1, 5.0))
    jamb = Polygon(rect(u - 2.05, FOOT, u + 2.05, 6.42))
    f.fill(jamb.difference(Polygon(r)), "aged-base-trim", 0.12, (u - 2.05, 0, 4.2, 3.2))
    f.strip(np.array(jamb.exterior.coords)[:-1][::-1] if not jamb.exterior.is_ccw else np.array(jamb.exterior.coords)[:-1],
            np.array(jamb.exterior.coords)[:-1][::-1] if not jamb.exterior.is_ccw else np.array(jamb.exterior.coords)[:-1], 0, 0.12, "reveal-trim")
    for side in (-1, 1):
        c = u + side * 1.55
        block(f, c - 0.5, FOOT, c + 0.5, 1.05, 0.12, 0.86, "aged-base-trim")
        block(f, c - 0.44, 1.05, c + 0.46, 1.2, 0.12, 0.82, "panel-trim")
        stand(f, c, 0.99, 0.38, 4.1, "near", "aged-figure-stone", mirror=side > 0, turn=-14 * side, wide=1.18)
        block(f, c - 0.5, 5.02, c + 0.5, 5.42, 0.12, 0.72, "aged-smooth-trim")
    block(f, u - 2.2, 5.42, u + 2.2, 6.3, 0.0, 0.82, "aged-smooth-trim", (u - 2.2, 5.42, 4.4, 2.6))
    block(f, u - 2.28, 6.3, u + 2.28, 6.46, 0.0, 0.92, "panel-trim")
    block(f, u - 1.5, 6.46, u + 1.5, 7.35, 0.0, 0.7, "dark-metal")
    for i in range(9):
        pbar(f, (u - 1.4 + 0.35 * i, 6.5), (u - 1.4 + 0.35 * i, 7.3), 0.7, 0.05, 0.035, "gilt-gold")
    # the balcony and the hood of the window over the portal
    block(f, u - 1.05, 11.85, u + 1.05, 12.95, 0.0, 0.8, "green-patina")
    block(f, u - 1.12, 12.88, u + 1.12, 13.0, 0.0, 0.88, "dark-metal")
    block(f, u - 0.8, 11.55, u + 0.8, 11.85, 0.0, 0.55, "green-patina")
    for i in range(5):
        pbar(f, (u - 0.8 + 0.4 * i, 12.05), (u - 0.8 + 0.4 * i, 12.75), 0.8, 0.16, 0.05, "dark-metal")
    block(f, u - 1.1, 16.05, u + 1.1, 16.25, 0.0, 0.34, "panel-trim")
    block(f, u - 0.75, 16.25, u + 0.75, 16.5, 0.0, 0.26, "panel-trim")
tally("ground floor")
low = box(-1, FOOT - 1, WIDE + 1, 7.5)
rest = f.shape.difference(union_all(f.cuts))
courses(f, "aged-base-trim", 4.2, 3.0, 0, rest.intersection(low))
courses(f, "aged-ashlar-trim", 4.6, 3.41, 0, rest.difference(low))


def run(u0, u1, profile, mat):
    moulding(m, [f.lift((u, 0.0), 0)[:2] for u in (u0, u1)], profile, mat)


for a, b in ((0, PORTAL - 1.5), (PORTAL + 1.5, WIDE - PORTAL - 1.5), (WIDE - PORTAL + 1.5, WIDE)):
    run(a, b, [(0, 7.5), (0.1, 7.54), (0.14, 7.7), (0, 7.76)], "panel-trim")
for a, b in ((0, PORTAL - 1.05), (PORTAL + 1.05, WIDE - PORTAL - 1.05), (WIDE - PORTAL + 1.05, WIDE)):
    run(a, b, [(0, 12.0), (0.09, 12.04), (0.12, 12.2), (0, 12.27)], "panel-trim")
for a, b in ((0, 10.3), (WIDE - 10.3, WIDE)):
    run(a, b, [(0, 24.2), (0.16, 24.26), (0.2, 24.42), (0.34, 24.5), (0.34, 24.62), (0, 24.72)], "aged-smooth-trim")
run(10.3, WIDE - 10.3, [(0, 24.1), (0.2, 24.16), (0.26, 24.34), (0.95, 24.42), (0.95, 24.72), (1.0, 24.74), (1.0, 24.9), (0, 25.06)], "aged-smooth-trim")
run(10.35, WIDE - 10.35, [(0.72, 24.9), (0.9, 24.94), (0.9, 25.12), (0.72, 25.16)], "green-patina")
tally("cornices")

# the attic's thickness, its back and the two pairs of bronze men with a shield
top = np.array(attic)
THICK = 0.55
for a, b in zip(top, top[1:]):
    m.face([f.lift(a, -THICK), f.lift(a, 0), f.lift(b, 0), f.lift(b, -THICK)][::1], "seam-metal", FLAT)
back = f.shape.intersection(box(0, 26.0, WIDE, 40))
for poly in polygons(back):
    for tri in shapely.get_parts(shapely.constrained_delaunay_triangles(poly)):
        pts = np.array(orient(tri, -1).exterior.coords)[:3]
        m.face([f.lift(q, -THICK) for q in pts], "aged-smooth-trim", [(q[0] / 3 % 1, 0.5) for q in pts])
NICHES = [(3.3, 6.9), (WIDE - 6.9, WIDE - 3.3)]
for u0, u1 in NICHES:
    P = lambda u, z, d: f.lift((u, z), d)
    m.face([P(u0, 26.25, -THICK), P(u1, 26.25, -THICK), P(u1, 26.25, -1.3), P(u0, 26.25, -1.3)], "floor-step")
    for a, b, c, d in ((u0 - 0.12, u1 + 0.12, 1.3, 1.42), (u0 - 0.12, u0, THICK, 1.3), (u1, u1 + 0.12, THICK, 1.3)):
        slab(m, Polygon([P(u, 0, -y)[:2] for u, y in ((a, c), (b, c), (b, d), (a, d))]), 26.2, 27.3, "aged-smooth-trim", bottom=False)
    c = (u0 + u1) / 2
    for side in (-1, 1):
        stand(f, c + side * 0.78, 26.11, -0.5, 2.85, "middle", "aged-figure-patina", mirror=side > 0, turn=-62 * side, wide=1.12)
        beam(f.lift((c + side * 0.78, 28.45), -0.5), f.lift((c + side * 0.16, 28.72), -0.42), f.normal, 0.13, 0.1, "green-patina")
        beam(f.lift((c + side * 0.78, 28.45), -0.42), f.lift((c + side * 0.16, 28.72), -0.34), -f.normal, 0.13, 0.1, "green-patina")
    shield = np.array([(c - 0.26, 28.98), (c - 0.24, 28.6), (c, 28.4), (c + 0.24, 28.6), (c + 0.26, 28.98)])
    f.relief(shield, -0.32, "shield-gold", -0.46)
    m.face([f.lift(q, -0.46) for q in shield[[0, 4, 3, 1]][::1]], "green-patina")
for u, t in ((0, 1), (WIDE, -1)):  # the attic's ends
    q = [f.lift((u, z), d) for z, d in ((26.55, -THICK), (26.55, 0), (26.7, 0), (26.7, -THICK))]
    m.face(q[::t], "aged-smooth-trim")
tally("attic")


CORNERS = np.array([q[:2] for _, kind, ring, _ in s.faces for q in ring])


def snap(x, y):
    """The city model's own corner nearest to here, so that my walls meet its walls."""
    q = CORNERS[np.linalg.norm(CORNERS - (x, y), axis=1).argmin()]
    assert np.linalg.norm(q - (x, y)) < 0.2, (x, y, q)
    return tuple(q)


# ---------------------------------------------------------------- roofs behind it, sides
def height(u):
    """The roof's height behind the attic."""
    v = min(u, WIDE - u)
    return 26.55 if v < 3 else 26.7 + (28.1 - 26.7) * (v - 3) / (MID - 3)


def sheet(shape, mat, zf=height):
    for i in range(-1, 12):
        part = shape.intersection(box(i * 4, -20, i * 4 + 4, 20))
        for poly in polygons(part):
            for tri in shapely.get_parts(shapely.constrained_delaunay_triangles(poly)):
                ring = np.array(orient(tri, 1).exterior.coords)[:3]
                mid = tri.centroid.x
                pts = []
                for u, y in ring:
                    z = zf(min(max(u, 3.0001), WIDE - 3.0001)) if 3 < min(mid, WIDE - mid) else zf(u if min(u, WIDE - u) < 3 else mid)
                    pts.append((*f.lift((u, 0.0), -y)[:2], z))
                m.face(pts, mat, [((u - i * 4) / 4, y / 8) for u, y in ring])


deck = Polygon([(0, THICK), (WIDE, THICK), (WIDE + 0.72, 7.45), (-0.09, 7.45)]).difference(union_all([box(a, 0, b, 1.3) for a, b in NICHES]))
for zone in (box(-1, 0, 3, 9), box(3, 0, MID, 9), box(MID, 0, WIDE - 3, 9), box(WIDE - 3, 0, WIDE + 2, 9)):
    sheet(deck.intersection(zone), "aged-roof-concrete")
for u, sign in ((3, -1), (WIDE - 3, 1)):
    a, b = f.lift((u, 0.0), -THICK), f.lift((u, 0.0), -7.45)
    q = [(*a[:2], 26.55), (*b[:2], 26.55), (*b[:2], 26.7), (*a[:2], 26.7)]
    m.face(q if sign > 0 else q[::-1], "aged-smooth-trim")
for a, b, hi in (((-21.8, 7.24), (-9.3, 7.34), 27.95), ((-9.3, 7.34), (-0.1, 7.44), 28.5), ((-0.1, 7.44), (19.3, 7.14), 28.5), ((19.3, 7.14), (22.3, 7.04), 28.5)):
    courses(wall(m, a, b, 26.3, hi), "aged-yard-plaster", 6, 6)  # what shows under the wings' edge
for a, b, hi in ((snap(-21.87, 7.21), (W0, 0), 26.55), ((W1, 0.3), snap(22.4, 7.0), 26.55)):
    k = wall(m, a, b, FOOT, hi)
    courses(k, "aged-yard-plaster", 6, 6)
    line = LineString([np.array(a) + (np.array(b) - a) * (0.0 if a[0] < 0 else 0.6 / 7), np.array(a) + (np.array(b) - a) * (6.65 / 7.2 if a[0] < 0 else 1)])
    slab(m, line.buffer(0.13, cap_style="flat"), 26.4, 26.72, "seam-metal")
tally("front roof")

# ---------------------------------------------------------------- the wings behind, out of the city model
edges = {}
for _, kind, ring, inner in s.faces:
    if kind == 2 or (ring[:, 1].max() < 7.6 and ring[:, 1].min() < 6.6):
        continue
    p = Plane(m, ring, inner)
    if p.shape.area < 0.05:
        continue
    n = p.normal
    if kind == 0 and ring[:, 1].min() > 31 and (n[1] > 0.9 or ring[:, 2].max() < 25.3):
        continue  # Provaznická, below
    if kind == 0:
        a, z0, b, z1 = p.shape.bounds
        if abs(n[2]) < 0.05 and b - a > 8 and z1 - z0 > 10:  # yard fronts have windows
            count = int((b - a - 1) // 3.2)
            for i in range(count):
                u = a + (b - a) * (i + 0.5) / count
                z = 13.4 if z0 > 5 or True else z0
                while z + 1.9 < z1 - 0.8:
                    if p.shape.contains(box(u - 0.7, z - 0.1, u + 0.7, z + 2.0)):
                        window(p, u, z, z + 1.9, f"pane-{(i + int(z)) % 4}", 1.15, depth=0.16)
                    z += 3.45
        courses(p, "aged-yard-plaster", 6, 6)
    else:
        for a, b in zip(ring, np.roll(ring, -1, 0)):
            edges.setdefault(tuple(sorted((tuple(np.round(a, 1)), tuple(np.round(b, 1))))), []).append((a, b))
        courses(p, "aged-roof-concrete" if abs(n[2]) > 0.93 else "aged-slope-metal", 4, 4)
tally("wings")
# Sheet metal over the free roof edges: the city model's roofs and walls miss each other by a few centimetres.
for number, found in enumerate(edges.values()):
    a, b = found[0]
    run_ = (b - a)[:2]
    if len(found) > 1 or np.linalg.norm(run_) < 0.25:
        continue
    e = 0.04 + 0.006 * (number % 5)  # so that two that meet don't share a face
    out = np.array([run_[1], -run_[0], 0]) / np.linalg.norm(run_)
    along = (b - a) / np.linalg.norm(b - a) * 0.03
    a, b = a - along, b + along
    q = [(out * d + (0, 0, z)) for d, z in ((e, -0.12), (e, e / 2), (-0.02 - e, e / 2), (-0.02 - e, -0.12))]
    for i in range(4):
        c, d = q[i], q[(i + 1) % 4]
        m.face([a + c, b + c, b + d, a + d], "seam-metal", FLAT)
    m.face([a + c for c in q], "seam-metal", FLAT)
    m.face([b + c for c in q[::-1]], "seam-metal", FLAT)
for x, y, z0, z1 in ((24.64, 20.75, FOOT, 13.0), (6.35, 14.52, 12.5, 24.6), (25.4, 31.7, FOOT, 16.2)):  # and over three open corners
    if x > 7:
        x, y = min(CORNERS, key=lambda c: np.hypot(c[0] - x, c[1] - y))
    slab(m, box(x - 0.08, y - 0.08, x + 0.08, y + 0.08), z0, z1, "aged-yard-plaster")
tally("flashing")

for a, b, hi in ((snap(25.4, 31.8), snap(4.2, 32.3), 16.3), (snap(4.2, 32.3), snap(-5.7, 32.42), 25.1), (snap(-5.7, 32.42), snap(-8.22, 32.39), 25.1)):
    k = wall(m, a, b, FOOT, hi)
    count = max(1, round((k.length - 0.8) / 3.1))
    for i in range(count):
        u = 0.4 + (k.length - 0.8) * (i + 0.5) / count
        for j, z in enumerate((5.2, 8.7, 12.2, 15.7, 19.2, 22.2)):
            if z + 2.6 < hi:
                window(k, u, z, z + (2.0 if j < 5 else 1.7), f"pane-{(i * 3 + j) % 4}", 1.2, depth=0.22)
        if (i + 1) % 4 == 0:
            r = rect(u - 1.1, -0.15, u + 1.1, 3.3)
            k.cuts.append(Polygon(r))
            k.strip(r, r, 0, -0.35, "reveal-trim")
            k.fill(Polygon(r), "door-picture", -0.35, (u - 1.1, -0.15, 2.2, 3.45))
        else:
            window(k, u, 1.0, 3.3, f"pane-{(i + 1) % 4}", 1.7, depth=0.25)
    courses(k, "aged-street-plaster", 5, 5)
    moulding(m, [a, b], [(0, 4.0), (0.12, 4.05), (0.12, 4.2), (0, 4.28)], "panel-trim")
    moulding(m, [a, b], [(0, hi - 0.45), (0.2, hi - 0.35), (0.34, hi - 0.12), (0.34, hi), (-0.2, hi + 0.06)], "panel-trim")
tally("Provaznická")

plan = union_all([Polygon(r[0]).buffer(0) for r in s.osm.values()]).buffer(-0.35)
hollow = [box(W0 + u0 - 0.2, -2, W0 + u1 + 0.2, 1.3) for u0, u1, *_ in SHOPS] + [box(W0 + u - 1.3, -2, W0 + u + 1.3, 1.8) for u in (PORTAL, WIDE - PORTAL)] + [box(W0 + P0 - 0.05, -2, W0 + P1 + 0.05, PORCH + 0.1)]
prune(m, plan.difference(union_all(hollow)), ground=FOOT + 0.1, parts=parts)
# the porch: seen only from inside, so it comes after the pruning
at = lambda u, d: f.lift((u, 0.0), -d)[:2]
for a, b, pane in ((at(P0, 0.45), at(P0, PORCH), True), (at(P1, PORCH), at(P1, 0.45), True), (at(P0, PORCH), at(P1, PORCH), False)):
    k = wall(m, a, b, FOOT, HIGH)
    L = k.length
    if pane:
        k.fill(box(0, FOOT, L, HIGH), "aged-ashlar-trim", 0, (0, -1.2, 5.4, 4.7))
        pbar(k, (0.2, 1.0), (L - 0.2, 1.0), 0, 0.06, 0.07, "gilt-gold")
    else:
        k.fill(box(0, FOOT, L, HIGH), "dark-metal")
        for i in range(2):
            k.fill(box(0.12 + i * L / 2, 0.3, L / 2 * (i + 1) - 0.12, 2.75), "pane-hall", 0.03, (0.12 + i * L / 2, 0.3, L / 2 - 0.24, 2.45))
            pbar(k, (L / 2 + (i - 0.5) * 0.3, 0.9), (L / 2 + (i - 0.5) * 0.3, 1.5), 0.03, 0.04, 0.05, "gilt-gold")
q = [f.lift((u, z), -d) for u, d, z in ((P0, 0, HIGH), (P0, PORCH, HIGH), (P1, PORCH, HIGH), (P1, 0, HIGH))]
low = [f.lift((u, z), -d) for u, d, z in ((P0, 0, 0.03), (P1, 0, 0.03), (P1, PORCH, 0.03), (P0, PORCH, 0.03))]
m.face([q[0] + f.normal * -0.45, q[1], q[2], q[3] + f.normal * -0.45], "soffit-plaster")
m.face(low, "floor-step")
m.save(ROOT / "public/city-landmarks/na-prikope-3.glb", "Vídeňská bankovní jednota",
       "Survey © IPR Praha, CC BY 4.0. Footprint © OpenStreetMap contributors. Figures after a CC0 scan, Cleveland Museum of Art. Exterior: Streets of Prague.",
       extent=64)
next_door = union_all([Polygon(t["rings"][0]).buffer(0) for t in s.touching]).buffer(0.08)
outline = s.outline().difference(next_door)
outline = max(getattr(outline, "geoms", [outline]), key=lambda q: q.area).simplify(0.05)
place(s, outline=outline, views={"front": (0, 0, 0, 1), "left": (W0 + 8, 0, 0.5, 1), "back": (0, 32, 0, -1)})
