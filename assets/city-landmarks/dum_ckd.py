"""Dům ČKD (Dům Na Můstku), Na Příkopě 388/1 / Na Můstku 9. Alena Šrámková and Jan Šrámek, 1976 to 1983.

x = 0 is the middle of the front on the foot of Wenceslas Square, y = 0 its plane, z = 0 is 195.4 m
above sea. West (x = -10.6) looks on Na Můstku with the top floor on corbels, north (y = 28, 32.5) on
Provaznická. Plan, heights and the two vaults come from IPR's city model, the roof from the aerial
photograph, bays, windows and cladding from photographs (sources/dum-ckd.md)."""

import math
import sys

import numpy as np
import shapely
from PIL import Image, ImageDraw, ImageFont
from shapely import union_all
from shapely.geometry import LineString, Polygon, box
from shapely.geometry.polygon import orient

from kit import (ROOT, Building, KitAtlas, Plane, Survey, aged, flat, moulding, noise, place, prune, slab, turned,
                 unit, wall)

s = Survey("dum-ckd", (-3012.4, 2748.0), 47.79, 195.4)
rng = np.random.default_rng(1983)

# ---------------------------------------------------------------- levels and plan
FOOT = -0.9
SHOP, BAY0, BAY1 = 3.55, 5.0, 10.2
ROWS = [(11.55, 14.15), (15.4, 18.0)]  # second and third floor
CORBEL, TOP0, TOP1, EAVE, RIM = 18.05, 19.4, 22.0, 22.97, 23.73
WEST, OVER, EAST = -10.6, -11.86, 11.58
WIN = 2.05
FRONT = [-6.0 + 3.16 * k for k in range(6)]
SIDE = [2.85 + 3.2 * k for k in range(8)]  # their distance from the front
SETBACK = 24.1  # the top floor ends here, a terrace lies behind it
NW = [(4.69, 29.27), (WEST, 27.69)]
GLASS_Y = 1.5
STONE = (132, 128, 126)
FLAT = [(0.5, 0.5)] * 4  # one colour out of a swatch, so that its grain is not drawn out along a bar


# ---------------------------------------------------------------- pictures
def slabs(tiles, size, across=1, down=1, seed=1):
    """`tiles` variants of one cladding panel side by side, each cut into across x down slabs."""
    w, h = size
    r = np.random.default_rng(seed)
    a = np.asarray(aged(STONE, (w * tiles, h), seed, blotch=3, streaks=3, soot=7, splash=5, patches=0), float).copy()
    a += noise(a.shape[:2], 0.7, seed + 9, 3.5)[:, :, None]
    for i in range(tiles * across):
        for j in range(down):
            x0, x1 = round(i * w / across), round((i + 1) * w / across)
            y0, y1 = round(j * h / down), round((j + 1) * h / down)
            a[y0:y1, x0:x1] += r.normal(0, 3.6) + r.normal(0, 0.8, 3)
            a[y0:y0 + 2, x0:x1] = a[y0:y0 + 2, x0:x1] * 0.45
            a[y0 + 2:y0 + 3, x0:x1] += 9
            a[y0:y1, x0:x0 + 2] = a[y0:y1, x0:x0 + 2] * 0.45
    yy, xx = np.mgrid[:h, :w * tiles]
    for _ in range(4 * tiles):  # the dark knots of this stone
        x, y, q = r.integers(8, w * tiles - 8), r.integers(8, h - 8), r.uniform(1.5, 4)
        a -= (26 * np.exp(-(((xx - x) / q) ** 2 + ((yy - y) / (q * 0.7)) ** 2)))[:, :, None]
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def finish(im, seed, grain=3):
    a = np.asarray(im, float) + noise((im.height, im.width), 5, seed, grain)[:, :, None]
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def office(seed, blind):
    """A big single pane: dim room, ceiling lights, a roller blind, the pale parapet panel at the foot."""
    w, h = 88, 112
    y = np.linspace(0, 1, h)[:, None, None]
    im = Image.fromarray(np.uint8(np.repeat(np.array([92, 104, 112]) * (1 - y) + np.array([44, 50, 54]) * y, w, 1)))
    d = ImageDraw.Draw(im)
    for x in range(6 + seed * 5 % 20, w, 30):
        d.polygon([(x, 20), (x + 16, 20), (x + 12, 26), (x + 1, 26)], fill=(206, 212, 206))
    d.rectangle([0, 74, w, 76], fill=(60, 58, 54))
    for x in range(4, w, 26):
        d.rectangle([x, 62, x + 12, 76], fill=(34, 38, 42))
    d.rectangle([0, 0, w, int(h * blind)], fill=(176, 186, 190))
    d.rectangle([0, h - 9, w, h], fill=(150, 170, 162))
    return finish(im, seed)


def clothes(size, seed, rows=2, floor=True):
    """A lit fashion shop behind glass: rails with clothes, spots, pale back wall."""
    w, h = size
    r = np.random.default_rng(seed)
    im = Image.new("RGB", size, (92, 86, 76))
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, w, h * 0.16], fill=(48, 47, 45))
    for x in range(8, w, 22):
        d.ellipse([x - 1.5, h * 0.1, x + 1.5, h * 0.1 + 3], fill=(248, 226, 178))
    if floor:
        d.rectangle([0, h * 0.93, w, h], fill=(112, 102, 88))
    colours = [(34, 36, 42), (50, 56, 68), (78, 40, 40), (138, 134, 126), (46, 50, 46), (74, 66, 58), (24, 24, 26), (40, 40, 44)]
    for k in range(rows):
        top = h * (0.26 + 0.7 / rows * k)
        x = 3
        while x < w - 5:
            n = int(r.integers(4, 9))
            c = np.array(colours[r.integers(len(colours))])
            long = h * (0.42 if rows > 1 else 0.55) / rows * r.uniform(1.0, 1.35)
            for i in range(n):
                tone = tuple(int(v) for v in np.clip(c + r.normal(0, 9), 0, 255))
                d.rectangle([x, top, x + 3, top + long + r.uniform(-3, 3)], fill=tone)
                x += 4
            x += int(r.integers(3, 12))
        d.line([0, top - 2, w, top - 2], fill=(118, 116, 110))
    a = np.asarray(im, float) * np.linspace(1.1, 0.72, h)[:, None, None]
    return finish(Image.fromarray(np.uint8(np.clip(a, 0, 255))), seed)


def sculpture():
    """The glazed corner from pavement to corbel: dark hall, Vladimír Kopecký's glass column, floors, spots."""
    w, h = 72, 250
    y = np.linspace(0, 1, h)[:, None, None]
    im = Image.fromarray(np.uint8(np.repeat(np.array([54, 62, 64]) * (1 - y) + np.array([66, 62, 54]) * y, w, 1)))
    d = ImageDraw.Draw(im)
    for z in (4.2, 10.9, 14.8):
        v = h * (1 - (z - 0.7) / 17.35)
        d.rectangle([0, v - 3, w, v + 3], fill=(92, 94, 90))
        for x in (12, 60):
            d.ellipse([x - 2, v + 6, x + 2, v + 10], fill=(226, 206, 160))
    for x0, x1, c in ((31, 43, (112, 114, 50)), (35, 39, (160, 152, 74)), (43, 48, (66, 84, 54)), (27, 31, (74, 90, 80))):
        d.rectangle([x0, 14, x1, h * 0.78], fill=c)
    d.rectangle([0, h * 0.86, w, h * 0.9], fill=(150, 134, 92))
    return finish(im, 5)


def doors():
    im = clothes((116, 112), 23, 1)
    d = ImageDraw.Draw(im)
    for x in (2, 30, 58, 86, 113):
        d.rectangle([x - 1, 0, x + 1, 112], fill=(40, 38, 36))
    d.rectangle([0, 26, 116, 29], fill=(40, 38, 36))
    return im


def milk():
    """The clock's white glass."""
    n = 128
    yy, xx = np.mgrid[:n, :n] / n - 0.5
    a = np.array([196, 203, 203]) - (26 * np.hypot(xx, yy))[:, :, None] + noise((n, n), 12, 7, 2.5)[:, :, None]
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def font(px, weight=700):
    f = ImageFont.truetype(str(ROOT / "rust/assets/fonts/Inter.ttf"), px)
    try:
        axes = f.get_variation_axes()
        f.set_variation_by_axes([weight if b"eight" in a["name"] else a["default"] for a in axes])
    except (OSError, AttributeError, NotImplementedError):
        pass
    return f


def banner():
    w, h = 132, 256
    x = np.arange(w)
    fold = 7 * np.sin(x / 5.2) + 5 * np.sin(x / 2.3 + 1)
    im = Image.fromarray(np.uint8(np.clip(np.repeat((30 + fold)[None, :, None], h, 0) * (1, 0.94, 0.95), 0, 255)))
    d = ImageDraw.Draw(im)
    d.text((w / 2, h * 0.46), "MANHATTAN", font=font(19, 800), fill=(196, 34, 38), anchor="mm")
    d.text((w / 2, h * 0.53), "móda na Můstku", font=font(12, 500), fill=(214, 210, 204), anchor="mm")
    return finish(im, 4, 2)


def metro_sign():
    im = Image.new("RGB", (384, 56), (18, 74, 52))
    d = ImageDraw.Draw(im)
    for x, c, t in ((10, (0, 140, 72), "A"), (60, (232, 176, 30), "B")):
        d.rectangle([x, 8, x + 42, 48], fill=c)
        d.text((x + 21, 28), t, font=font(32, 800), fill=(248, 248, 244) if t == "A" else (24, 24, 22), anchor="mm")
    d.text((122, 28), "Můstek", font=font(32, 700), fill=(240, 242, 238), anchor="lm")
    return im


def sheet_metal(colour, size, across, down, seed, drip):
    """Roofing sheets with their seams; `drip` lets the rain leave marks."""
    w, h = size
    r = np.random.default_rng(seed)
    a = np.array(colour, float) + (noise((h, w), 16, seed, drip) + noise((h, w), 3, seed + 1, drip * 0.4))[:, :, None] * (1, 0.8, 0.85)
    for i in range(across):
        for j in range(down):
            x0, x1, y0, y1 = i * w // across, (i + 1) * w // across, j * h // down, (j + 1) * h // down
            a[y0:y1, x0:x1] += r.normal(0, 4)
            a[y0:y0 + 2, x0:x1] -= 34
            a[y0 + 2:y0 + 3, x0:x1] += 14
            a[y0:y1, x0:x0 + 1] -= 24
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def louvres():
    y = np.arange(192)
    a = np.array([164, 168, 170]) + (26 * (y % 12 < 7) - 40 * (y % 12 > 9))[:, None, None] + noise((192, 256), 12, 41, 5)[:, :, None]
    a[:, ::64] -= 45
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def leaves():
    r = np.random.default_rng(12)
    im = Image.new("RGB", (128, 128), (52, 58, 34))
    d = ImageDraw.Draw(im)
    for _ in range(1500):
        x, y, q = r.uniform(0, 128), r.uniform(0, 128), r.uniform(1, 3)
        c = np.array([88, 98, 52]) + r.normal(0, 15) + r.normal(0, 7, 3)
        d.ellipse([x - q, y - q * 0.6, x + q, y + q * 0.6], fill=tuple(int(v) for v in np.clip(c, 0, 255)))
    return im


atlas = KitAtlas(
    2048,
    panes={
        **{f"pane-{i}": office(i + 1, b) for i, b in enumerate((0.0, 0.32, 0.62))},
        **{f"pane-{i + 3}": clothes((88, 112), 40 + i, 2, False) for i in range(2)},
        "shop-0": clothes((240, 120), 7, 2), "shop-1": clothes((240, 120), 11, 2, False),
        "corner-glass": sculpture(), "entry-glass": doors(), "sky-glass": finish(Image.new("RGB", (64, 64), (108, 124, 134)), 3, 5),
    },
    pictures={
        "aged-pier-trim": slabs(4, (140, 312), 1, 5, 21), "aged-slab-trim": slabs(4, (140, 160), 1, 1, 22),
        "aged-band-trim": slabs(4, (256, 160), 4, 1, 23), "aged-course-trim": slabs(1, (512, 500), 3, 8, 24),
        "aged-party-plaster": aged((168, 160, 148), (256, 256), 7, soot=14, patches=4),
        "aged-lap-copper": sheet_metal((142, 166, 154), (428, 300), 3, 6, 31, 11),
        "aged-seam-metal": sheet_metal((86, 88, 92), (320, 320), 6, 1, 32, 5),
        "aged-slate-metal": sheet_metal((62, 66, 72), (320, 320), 5, 2, 33, 5),
        "aged-felt-concrete": sheet_metal((74, 74, 76), (400, 400), 4, 1, 34, 3),
        "aged-cap-trim": slabs(1, (150, 168), 1, 1, 26), "aged-louvre-metal": louvres(), "clock-face": milk(), "banner": banner(), "metro-board": metro_sign(), "foliage": leaves(),
    },
    colours={
        "reveal-trim": (112, 106, 103), "floor-step": (128, 124, 118),
        "ceiling-plaster": (196, 192, 184), "inside-plaster": (120, 112, 100), "blank-metal": (152, 158, 155),
        "frame-metal": (74, 70, 66), "silver-metal": (146, 148, 148), "arch-metal": (66, 61, 56), "ladder-metal": (76, 92, 98),
        "black-metal": (32, 32, 33), "duct-metal": (176, 180, 182), "sign-white": (178, 24, 28),
        "gold-gilt": (226, 188, 74), "goldedge-gilt": (150, 112, 36),
    },
)
m = Building(atlas)
parts, _last = {}, [0]


def tally(name):
    n = len(m.indices) // 3
    parts[f"{name} {len(parts)}"] = n - _last[0]
    _last[0] = n


# ---------------------------------------------------------------- shapes
def beam(a, b, look, w, t, mat):
    """A bar from a to b, w wide, standing t out of the surface that looks towards `look`."""
    a, b, look = (np.array(v, float) for v in (a, b, look))
    side, look = unit(np.cross(b - a, look)) * w / 2, unit(look)
    top = look * t
    m.face([a + side + top, b + side + top, b - side + top, a - side + top], mat, FLAT)
    m.face([a + side, b + side, b + side + top, a + side + top], mat, FLAT)
    m.face([a - side + top, b - side + top, b - side, a - side], mat, FLAT)


def tube(a, b, r, mat, sides=4):
    a, b = np.array(a, float), np.array(b, float)
    d = unit(b - a)
    u = unit(np.cross(d, (0, 0, 1) if abs(d[2]) < 0.9 else (1, 0, 0)))
    v = np.cross(d, u)
    ring = [u * math.cos(t) * r + v * math.sin(t) * r for t in np.arange(sides) * math.tau / sides]
    for p, q in zip(ring, ring[1:] + ring[:1]):
        m.face([a + p, a + q, b + q, b + p], mat)


def rect(u0, z0, u1, z1):
    return np.array([(u0, z0), (u1, z0), (u1, z1), (u0, z1)])


def hole(p, u0, z0, u1, z1, depth, mat="reveal-trim"):
    r = rect(u0, z0, u1, z1)
    p.cuts.append(Polygon(r))
    p.strip(r, r, 0, -depth, mat)


def corner_hole(p, u0, z0, u1, z1, depth, pane, spread, left):
    """Glass that runs on round a corner of the house; `left` says at which end the corner is.
    Returns the clear width. The post in the corner is made by `post`."""
    p.cuts.append(box(u0, z0, u1, z1))
    P = lambda u, z, d: p.lift((u, z), d)
    a, b = (u0 + depth, u1) if left else (u0, u1 - depth)
    lo, hi = (u0, u1) if left else (a, b)
    m.face([P(lo, z0, 0), P(hi, z0, 0), P(hi, z0, -depth), P(lo, z0, -depth)], "reveal-trim")
    m.face([P(lo, z1, -depth), P(hi, z1, -depth), P(hi, z1, 0), P(lo, z1, 0)], "reveal-trim")
    if left:
        m.face([P(u1, z0, -depth), P(u1, z0, 0), P(u1, z1, 0), P(u1, z1, -depth)], "reveal-trim")
    else:
        m.face([P(u0, z0, 0), P(u0, z0, -depth), P(u0, z1, -depth), P(u0, z1, 0)], "reveal-trim")
    p.fill(box(a, z0, b, z1), pane, -depth, spread)


def post(x, y, size, z0, z1, mat):
    slab(m, box(x + 0.015, y + 0.015, x + size + 0.02, y + size + 0.02), z0, z1, mat, top=False, bottom=False)


def pbar(p, a, b, d, w=0.055, t=0.07, mat="frame-metal"):
    beam(p.lift(a, d), p.lift(b, d), p.normal, w, t, mat)


def edge(p, u0, z0, u1, z1, d, w=0.07, t=0.08, mat="frame-metal"):
    k = w / 2
    for a, b in (((u0, z0 + k), (u1, z0 + k)), ((u0, z1 - k), (u1, z1 - k)), ((u0 + k, z0), (u0 + k, z1)), ((u1 - k, z0), (u1 - k, z1))):
        pbar(p, a, b, d, w, t, mat)


def window(p, u, z0, z1, pane, w=WIN, depth=0.18, u0=None):
    """One undivided pane in a deep reveal."""
    a = u - w / 2 if u0 is None else u0
    hole(p, a, z0, a + w, z1, depth)
    p.fill(box(a, z0, a + w, z1), pane, -depth, (a, z0, w, z1 - z0))
    edge(p, a, z0, a + w, z1, -depth, 0.05, 0.03)


def grid(p, u0, z0, u1, z1, cols, rows, pane, depth=0.16, mat="frame-metal"):
    """A glass wall between the piers, flush with the stone."""
    hole(p, u0, z0, u1, z1, depth)
    p.fill(box(u0, z0, u1, z1), pane, -depth, (u0, z0, u1 - u0, z1 - z0))
    for i in range(1, cols):
        u = u0 + (u1 - u0) * i / cols
        pbar(p, (u, z0), (u, z1), -depth, mat=mat)
    for j in range(1, rows):
        z = z0 + (z1 - z0) * j / rows
        pbar(p, (u0, z), (u1, z), -depth, 0.05, 0.05, mat)
    edge(p, u0, z0, u1, z1, -depth, mat=mat)


def bay(p, u0, z0, u1, z1, out=0.85, inset=1.0):
    """The oriel windows of the former café: a glass box with all four sides sloping to the wall."""
    p.cuts.append(box(u0, z0, u1, z1))
    a0, a1, b0, b1 = u0 + inset, u1 - inset, z0 + inset, z1 - inset
    P = lambda u, z, d=0.0: p.lift((u, z), d)
    look = lambda a, b, c: np.cross(b - a, c - a)
    levels = [b0 + (b1 - b0) * k / 3 for k in range(4)]
    n = 6
    us = [a0 + (a1 - a0) * i / n for i in range(n + 1)]
    # front: a row of blank panels, two rows of glass
    p.fill(box(a0, levels[1], a1, b1), "shop-1", out, (a0, levels[1], a1 - a0, b1 - levels[1]))
    p.fill(box(a0, b0, a1, levels[1]), "blank-metal", out)
    for u in us:
        pbar(p, (u, b0), (u, b1), out)
    for z in levels:
        pbar(p, (a0, z), (a1, z), out, 0.06)
    # upper and lower slope
    for za, zb, silver in ((b1, z1, True), (b0, z0, False)):
        q = [P(a0, za, out), P(a1, za, out), P(u1, zb), P(u0, zb)]
        q = q if zb > za else q[::-1]
        m.face(q, "sky-glass" if silver else "shop-1", [(0.2, 1), (0.8, 1), (1, 0), (0, 0)] if zb > za else [(0, 1), (1, 1), (0.8, 0), (0.2, 0)])
        nn = look(*q[:3])
        mat = "silver-metal" if silver else "frame-metal"
        for u in us[1:-1]:
            beam(P(u, za, out), P(u, zb), nn, 0.055, 0.05, mat)
        for a, u in ((a0, u0), (a1, u1)):
            beam(P(a, za, out), P(u, zb), nn, 0.09, 0.07, "silver-metal")
        beam(P(u0, zb), P(u1, zb), nn, 0.08, 0.05, mat)
    # the two cheeks
    for a, u, left in ((a0, u0, True), (a1, u1, False)):
        order = (lambda q: q) if left else (lambda q: q[::-1])
        for j in range(3):
            za, zb = levels[j], levels[j + 1]
            uv = [(0, 1), (1, 1), (1, 0), (0, 0)]
            m.face(order([P(u, za), P(a, za, out), P(a, zb, out), P(u, zb)]), "blank-metal" if j == 0 else "sky-glass", order(uv))
        m.face(order([P(u, b1), P(a, b1, out), P(u, z1)]), "sky-glass", order([(0, 1), (1, 1), (0, 0)]))
        m.face(order([P(u, z0), P(a, b0, out), P(u, b0)]), "sky-glass", order([(0, 1), (1, 0), (0, 0)]))
        q = order([P(u, b0), P(a, b0, out), P(a, b1, out)])
        nn = look(*q)
        for z in levels:
            beam(P(u, z), P(a, z, out), nn, 0.055, 0.05, "silver-metal" if left else "frame-metal")
        beam(P(u, z0), P(u, z1), nn, 0.08, 0.06, "frame-metal")


def recess(p, u0, u1, z1, depth, floor, back="entry-glass", lintel="reveal-trim"):
    """An open entrance: stone cheeks, plaster ceiling with light strips, glazed doors at the back."""
    p.cuts.append(box(u0, FOOT, u1, z1))
    P = lambda u, z, d: p.lift((u, z), d)
    m.face([P(u0, FOOT, 0), P(u0, FOOT, -depth), P(u0, z1, -depth), P(u0, z1, 0)], lintel)
    m.face([P(u1, FOOT, -depth), P(u1, FOOT, 0), P(u1, z1, 0), P(u1, z1, -depth)], lintel)
    m.face([P(u0, z1, -depth), P(u1, z1, -depth), P(u1, z1, 0), P(u0, z1, 0)], "ceiling-plaster")
    m.face([P(u0, floor, 0), P(u1, floor, 0), P(u1, floor, -depth), P(u0, floor, -depth)], "floor-step")
    n = max(1, round((u1 - u0) / 2.7))
    for i in range(n):
        a, b = u0 + (u1 - u0) * i / n, u0 + (u1 - u0) * (i + 1) / n
        p.fill(box(a, floor, b, z1), back, -depth, (a, floor, b - a, z1 - floor))
        pbar(p, (b, floor), (b, z1), -depth, 0.09, 0.08)
    pbar(p, (u0, floor + 2.35), (u1, floor + 2.35), -depth, 0.1, 0.09)


def coping(path, profile, step=1.35):
    """A moulding out of single slabs."""
    pts = [np.array(path[0], float)]
    for a, b in zip(path, path[1:]):
        a, b = np.array(a, float), np.array(b, float)
        n = max(1, round(np.linalg.norm(b - a) / step))
        pts += [a + (b - a) * i / n for i in range(1, n + 1)]
    moulding(m, pts, profile, "aged-cap-trim")


_turn = [0]


def panel(p, u0, u1, z0, z1, kind):
    """Fills what is left between u0..u1, z0..z1 with one of four variants of a cladding picture."""
    if u1 - u0 < 0.02 or z1 - z0 < 0.02:
        return
    zone = p.shape.intersection(box(u0, z0, u1, z1))
    if p.cuts:
        zone = zone.difference(union_all(p.cuts))
    _turn[0] += 1
    k = (_turn[0] * 7 + _turn[0] // 4) % 4
    w = u1 - u0
    p.fill(zone, f"aged-{kind}-trim", 0, (u0 - k * w, z0, 4 * w, z1 - z0))


def clad(p, spans, zones):
    """spans: [(u0, u1)] of the windows. zones: (z0, z1, "pier" | "band"). A pier zone holds the windows of
    a floor: narrow courses between them. A band runs over them: tall slabs, one square one over each pier."""
    a, _, b, _ = p.shape.bounds
    marks = [a, *[u for q in spans for u in q], b]
    for z0, z1, kind in zones:
        for i, (u0, u1) in enumerate(zip(marks, marks[1:])):
            stone = i % 2 == 0
            if kind == "pier":
                if stone:
                    n = max(1, round((u1 - u0) / 1.5))
                    for j in range(n):
                        panel(p, u0 + (u1 - u0) * j / n, u0 + (u1 - u0) * (j + 1) / n, z0, z1, "pier")
                else:
                    panel(p, u0, u1, z0, z1, "pier")
            else:
                n = max(1, round((u1 - u0) / (1.5 if stone else 2.7)))
                for j in range(n):
                    panel(p, u0 + (u1 - u0) * j / n, u0 + (u1 - u0) * (j + 1) / n, z0, z1, "slab" if stone else "band")


def courses(p, material="aged-course-trim", w=4.6, h=4.16):
    shape = p.shape.difference(union_all(p.cuts)) if p.cuts else p.shape
    a, b, c, d = shape.bounds
    for i in range(math.floor(a / w), math.ceil(c / w)):
        for j in range(math.floor(b / h), math.ceil(d / h)):
            p.fill(shape.intersection(box(i * w, j * h, i * w + w, j * h + h)), material, 0, (i * w, j * h, w, h))


def spans(centres, w=WIN):
    return [(c - w / 2, c + w / 2) for c in sorted(centres)]


GLYPHS = {  # strokes in a box 1 high
    "M": (0.86, [[(0.1, 0), (0.1, 1)], [(0.76, 0), (0.76, 1)], [(0.1, 0.93), (0.43, 0.3), (0.76, 0.93)]]),
    "A": (0.76, [[(0.08, 0), (0.38, 0.95), (0.68, 0)], [(0.2, 0.3), (0.56, 0.3)]]),
    "N": (0.74, [[(0.1, 0), (0.1, 1)], [(0.64, 0), (0.64, 1)], [(0.12, 0.93), (0.62, 0.07)]]),
    "H": (0.74, [[(0.1, 0), (0.1, 1)], [(0.64, 0), (0.64, 1)], [(0.1, 0.5), (0.64, 0.5)]]),
    "T": (0.66, [[(0, 0.9), (0.66, 0.9)], [(0.33, 0), (0.33, 0.9)]]),
}


def sign(p, words, u, z, high, depth=0.16):
    """Red letters standing off the stone."""
    gap = 0.12
    x = u - high * (sum(GLYPHS[c][0] + gap for c in words) - gap) / 2
    for c in words:
        w, lines = GLYPHS[c]
        shape = union_all([LineString(q).buffer(0.1, cap_style="flat", join_style="mitre") for q in lines]).intersection(box(-0.05, 0, w + 0.05, 1))
        ring = np.array(shape.exterior.coords)[:-1] * high + (x, z)
        holes = [np.array(q.coords)[:-1] * high + (x, z) for q in shape.interiors]
        ring = ring if Polygon(ring).exterior.is_ccw else ring[::-1]
        p.strip(ring, ring, 0.05, depth, "sign-white")
        for q in holes:
            q = q[::-1] if Polygon(q).exterior.is_ccw else q
            p.strip(q, q, 0.05, depth, "sign-white")
        p.fill(Polygon(ring, holes), "sign-white", depth)
        x += (w + gap) * high


ZONES = [(FOOT, 1.0, "pier"), (1.0, SHOP, "pier"), (SHOP, BAY0, "band"), (BAY0, (BAY0 + BAY1) / 2, "pier"), ((BAY0 + BAY1) / 2, BAY1, "pier"),
         (BAY1, ROWS[0][0], "band"), (*ROWS[0], "pier"), (ROWS[0][1], ROWS[1][0], "band"), (*ROWS[1], "pier")]

# ---------------------------------------------------------------- the front on the square
f = wall(m, (OVER, 0), (EAST, 0), FOOT, EAVE)
U = lambda x: x - OVER
f.shape = Polygon([(U(WEST), FOOT), (U(EAST), FOOT), (U(EAST), EAVE), (0, EAVE), (0, TOP0 - 0.2), (U(WEST), CORBEL)])
CORNER = -8.3  # the glazed corner reaches so far
corner_hole(f, U(WEST), 0.6, U(CORNER), CORBEL, 0.12, "corner-glass", (U(WEST), 0.6, CORNER - WEST, CORBEL - 0.6), True)
post(WEST, 0, 0.12, 0.6, CORBEL, "frame-metal")
for i in range(1, 5):
    x = U(WEST) + (CORNER - WEST) * i / 4
    pbar(f, (min(max(x, U(WEST) + 0.05), U(CORNER) - 0.04), 0.6), (min(max(x, U(WEST) + 0.05), U(CORNER) - 0.04), CORBEL), -0.12, 0.055, 0.1)
LADDER = [0.63, 3.3, 4.2] + [4.2 + 1.065 * k for k in range(1, 13)] + [CORBEL - 0.04]
for z in LADDER:
    pbar(f, (U(WEST) + 0.1, z), (U(CORNER), z), -0.12, 0.05, 0.07)
for k, x in enumerate(FRONT):
    window(f, U(x), *ROWS[0], f"pane-{3 + k % 2}")
    window(f, U(x), *ROWS[1], f"pane-{(k * 2) % 3}")
    window(f, U(x), TOP0, TOP1, f"pane-{(k + 1) % 3}")
corner_hole(f, 0.0, TOP0, U(CORNER), TOP1, 0.1, "pane-1", (0, TOP0, U(CORNER), TOP1 - TOP0), True)
post(OVER, 0, 0.1, TOP0, TOP1, "blank-metal")
for x in (U(WEST) - 0.05, U(CORNER) - 0.05):
    pbar(f, (x, TOP0), (x, TOP1), -0.1, 0.1, 0.1, "blank-metal")
for z in (TOP0 + 0.03, TOP1 - 0.03):
    pbar(f, (0.08, z), (U(CORNER), z), -0.1, 0.06, 0.06)
BAYS = [(FRONT[k] + FRONT[k + 1]) / 2 for k in (0, 2, 4)]
HALF = (3.16 + WIN) / 2
for i, x in enumerate(BAYS):
    bay(f, U(x) - HALF, BAY0, U(x) + HALF, BAY1)
    if i == 1:
        recess(f, U(x) - HALF, U(x) + HALF, SHOP, 2.2, 0.72)
    else:
        grid(f, U(x) - HALF, 0.72, U(x) + HALF, SHOP, 5, 1, "shop-0", 0.35)
    sign(f, "MANHATTAN", U(x), 3.95, 0.6)
low = [(U(WEST), U(CORNER)), *[(U(x) - HALF, U(x) + HALF) for x in BAYS]]
rows = [(U(WEST), U(CORNER)), *spans([U(x) for x in FRONT])]
lower = Polygon([(U(WEST), FOOT), (U(EAST), FOOT), (U(EAST), CORBEL), (U(WEST), CORBEL)])
whole, f.shape = f.shape, f.shape.intersection(lower)
clad(f, low, ZONES[:5])
clad(f, rows, [*ZONES[5:], (ROWS[1][1], CORBEL, "band")])
f.shape = whole.difference(lower)
clad(f, [(0, U(CORNER)), *spans([U(x) for x in FRONT])], [(CORBEL, TOP0, "band"), (TOP0, TOP1, "pier"), (TOP1, EAVE, "band")])
tally("front")

# ---------------------------------------------------------------- Na Můstku: below the corbels
NORTH = NW[1][1]
g = wall(m, (WEST, NORTH), (WEST, 0), FOOT, CORBEL)
V = lambda y: NORTH - y
corner_hole(g, V(1.05), 0.6, V(0), CORBEL, 0.12, "corner-glass", (V(1.05), 0.6, 2.3, CORBEL - 0.6), False)
for y in (1.01, 0.56):
    pbar(g, (V(y), 0.6), (V(y), CORBEL), -0.12, 0.055, 0.1)
for z in LADDER:
    pbar(g, (V(1.05), z), (V(0.1), z), -0.12, 0.05, 0.07)
for k, y in enumerate(SIDE):
    window(g, V(y), *ROWS[0], f"pane-{3 + (k + 1) % 2}")
    window(g, V(y), *ROWS[1], f"pane-{k % 3}")
PAIRS = [(SIDE[k] + SIDE[k + 1]) / 2 for k in (0, 2, 4, 6)]
HALF2 = (3.2 + WIN) / 2
for y in PAIRS:
    grid(g, V(y) - HALF2, BAY0, V(y) + HALF2, BAY1, 8, 6, "shop-1")
y = PAIRS[0]
grid(g, V(y) - HALF2, 0.75, V(y) + HALF2, SHOP, 8, 1, "shop-0", 0.3)
pbar(g, (V(y) - HALF2 + 0.1, SHOP - 0.1), (V(y) - HALF2 + 2.3, 0.8), -0.3, 0.3, 0.12, "reveal-trim")  # the stair behind the glass
y = PAIRS[1]
grid(g, V(y) - HALF2, 0.65, V(y) + HALF2, SHOP, 4, 1, "shop-0", 0.5)
pbar(g, (V(y) - HALF2 + 0.12, BAY0 + 2.2), (V(y) - HALF2 + 1.6, BAY0 + 0.05), -0.16, 0.28, 0.12, "reveal-trim")
y = PAIRS[2]
recess(g, V(y) - HALF2, V(y) + HALF2, 4.15, 2.4, 0.5)
sign(g, "MANHATTAN", V(y), 4.3, 0.5)
for y in (SIDE[6], SIDE[7]):  # two banners in shallow niches, a pair of lamps over each
    u = V(y)
    hole(g, u - WIN / 2, 0.95, u + WIN / 2, 4.55, 0.18)
    g.fill(box(u - WIN / 2, 0.95, u + WIN / 2, 4.55), "banner", -0.05, (u - WIN / 2, 0.95, WIN, 3.6))
    for du in (-0.55, 0.35):
        a = g.lift((u + du, 4.78), 0)
        b = g.lift((u + du, 4.86), 1.05)
        tube(a, b, 0.025, "black-metal")
        c = g.lift((u + du, 4.78), 1.15)
        slab(m, Polygon([(c[0] - 0.13, c[1] - 0.09), (c[0] + 0.13, c[1] - 0.09), (c[0] + 0.13, c[1] + 0.09), (c[0] - 0.13, c[1] + 0.09)]),
             c[2] - 0.12, c[2] + 0.1, "black-metal")
corner = [(V(1.05), V(0))]
low = sorted([(V(q) - HALF2, V(q) + HALF2) for q in PAIRS[:3]] + spans([V(SIDE[6]), V(SIDE[7])]) + corner)
clad(g, low, ZONES[:3])
clad(g, sorted([(V(q) - HALF2, V(q) + HALF2) for q in PAIRS] + corner), ZONES[3:5])
clad(g, sorted(spans([V(q) for q in SIDE]) + corner), [*ZONES[5:], (ROWS[1][1], CORBEL, "band")])
tally("Na Můstku")

# the sloping underside and the top floor on it
LIP = TOP0 - 0.2
END = NORTH - 0.13
c = Plane(m, np.array([(WEST, 0, CORBEL), (WEST, NORTH, CORBEL), (OVER, END, LIP), (OVER, 0, LIP)]))
if c.normal[2] > 0:
    c = Plane(m, np.array([(OVER, 0, LIP), (OVER, END, LIP), (WEST, NORTH, CORBEL), (WEST, 0, CORBEL)]))
a, _, b, _ = c.shape.bounds
v0, v1 = c.shape.bounds[1], c.shape.bounds[3]
n = 18
for i in range(n):
    u0, u1 = a + (b - a) * i / n, a + (b - a) * (i + 1) / n
    c.fill(c.shape.intersection(box(u0, v0, u1, v1)), "aged-slab-trim", 0, (u0 - (i % 4) * (u1 - u0), v0, 4 * (u1 - u0), v1 - v0))
h = wall(m, (OVER, SETBACK), (OVER, 0), LIP, EAVE)
W = lambda y: SETBACK - y
for k, y in enumerate(SIDE[:7]):
    window(h, W(y), TOP0, TOP1, f"pane-{(k * 2 + 1) % 3}")
corner_hole(h, W(1.05), TOP0, W(0), TOP1, 0.1, "pane-1", (W(1.05), TOP0, 2.3, TOP1 - TOP0), False)
for y in (1.0,):
    pbar(h, (W(y), TOP0), (W(y), TOP1), -0.1, 0.1, 0.1, "blank-metal")
top = sorted([*spans([W(q) for q in SIDE[:7]]), (W(1.05), W(0))])
clad(h, top, [(LIP, TOP0, "band"), (TOP0, TOP1, "pier"), (TOP1, EAVE, "band")])
lip = wall(m, (OVER, END), (OVER, SETBACK), LIP, TOP0)
clad(lip, [], [(LIP, TOP0, "band")])
tally("top floor")

# ---------------------------------------------------------------- Provaznická: the lower part with its terrace
q = wall(m, NW[0], (OVER, END), FOOT, TOP0)
L = q.length
X = lambda x: (NW[0][0] - x) / (NW[0][0] - OVER) * L
q.shape = Polygon([(0, FOOT), (X(WEST), FOOT), (X(WEST), CORBEL), (L, LIP), (L, TOP0), (0, TOP0)])
BACK = [-6.85, -3.65, -0.45, 2.75]
for k, x in enumerate(BACK):
    window(q, X(x), *ROWS[0], f"pane-{3 + k % 2}")
    window(q, X(x), *ROWS[1], f"pane-{(k + 2) % 3}")
    window(q, X(x), 6.6, 9.4, "pane-4")
recess(q, X(-2.6), X(-7.9), SHOP, 1.7, -0.12, "entry-glass")
u0, u1 = X(-2.6), X(-7.9)
q.fill(box(u0, SHOP - 0.62, u1, SHOP), "metro-board", 0.06, (u0, SHOP - 0.62, u1 - u0, 0.62))
r = rect(u0, SHOP - 0.62, u1, SHOP)
board_back = [q.lift(v, -0.06) for v in r[::-1]]  # only seen from inside the entrance: made after prune()
q.strip(r, r, -0.06, 0.06, "frame-metal")
P = lambda u, z, d=0.0: q.lift((u, z), d)  # a sloping pane over the way to the metro
pane = [P(u0, SHOP + 0.1, 1.0), P(u1, SHOP + 0.1, 1.0), P(u1, 5.4), P(u0, 5.4)]
m.face(pane, "sky-glass")
nn = np.cross(pane[1] - pane[0], pane[2] - pane[0])
for i in range(6):
    t = i / 5
    beam(pane[0] * (1 - t) + pane[1] * t, pane[3] * (1 - t) + pane[2] * t, nn, 0.06, 0.06, "silver-metal")
tube(pane[0], pane[1], 0.06, "silver-metal", 6)
m.face([P(u0, SHOP + 0.1), P(u0, SHOP + 0.1, 1.0), P(u0, 5.4)][::-1], "sky-glass", [(0, 1), (1, 1), (0, 0)])
m.face([P(u1, SHOP + 0.1), P(u1, SHOP + 0.1, 1.0), P(u1, 5.4)], "sky-glass", [(0, 1), (1, 1), (0, 0)])
m.face([P(u0, SHOP + 0.1), P(u1, SHOP + 0.1), P(u1, SHOP + 0.1, 1.0), P(u0, SHOP + 0.1, 1.0)], "ceiling-plaster")
# the porch that the map's second way to the metro runs through, under the corner of the taller part
PORCH = box(2.3, 25.0, 7.1, 32.7)
PORCH_TOP, PORCH_FLOOR = 3.3, -0.2
q.cuts.append(box(0, FOOT, X(2.3), PORCH_TOP))
low = [(0, X(2.3)), (u0, u1)]
clad(q, low, ZONES[:2])
clad(q, spans([X(x) for x in BACK]), [(SHOP, 5.4, "band"), (5.4, 6.6, "band"), (6.6, 9.4, "pier"), (9.4, ROWS[0][0], "band"), *ZONES[6:], (ROWS[1][1], TOP0, "band")])
tally("Provaznická, lower part")

# the top floor behind the terrace
t = wall(m, (4.7, SETBACK), (OVER, SETBACK), 18.9, EAVE)
T = lambda x: 4.7 - x
for k, x in enumerate((-10.2, -6.85, -3.65, -0.45, 2.75)):
    window(t, T(x), TOP0, TOP1, f"pane-{k % 3}", 1.1 if k == 0 else WIN)
marks = sorted([(T(-10.2) - 0.55, T(-10.2) + 0.55), *spans([T(x) for x in BACK])])
clad(t, marks, [(18.9, TOP0, "band"), (TOP0, TOP1, "pier"), (TOP1, EAVE, "band")])
terrace = Polygon([(OVER + 0.3, SETBACK), (4.7, SETBACK), (4.7, 29.0), (OVER + 0.3, 27.3)])
flat(m, terrace, 18.9, "floor-step")
coping([NW[0], (OVER, END), (OVER, SETBACK)], [(0.03, TOP0 - 0.02), (0.03, TOP0 + 0.05), (-0.42, TOP0 + 0.05), (-0.42, 18.9)])

# ---------------------------------------------------------------- the taller part on Provaznická
RIDGE, GUTTER = 29.84, 25.15
e = wall(m, (25.18, 32.39), (4.69, 32.53), FOOT, GUTTER)
E = lambda x: 25.18 - x
SIX = [6.45 + 3.36 * k for k in range(6)]
for k, x in enumerate(SIX):
    window(e, E(x), 6.6, 9.4, f"pane-{3 + k % 2}")
    window(e, E(x), *ROWS[0], f"pane-{(k + 1) % 3}")
    window(e, E(x), *ROWS[1], f"pane-{(k * 2) % 3}")
    window(e, E(x), TOP0, TOP1, f"pane-{(k * 2 + 1) % 3}")
e.cuts.append(box(E(7.1), FOOT, E(4.69), PORCH_TOP))
for a, b in ((8.4, 13.4), (14.8, 19.8)):
    grid(e, E(b), 0.35, E(a), SHOP, 5, 1, "shop-0", 0.3)
low = sorted([(E(7.1), E(4.69)), (E(13.4), E(8.4)), (E(19.8), E(14.8))])
clad(e, low, ZONES[:2])
clad(e, spans([E(x) for x in SIX]), [(SHOP, BAY0, "band"), (BAY0, 6.6, "band"), (6.6, 9.4, "pier"), (9.4, ROWS[0][0], "band"), *ZONES[6:],
                                  (ROWS[1][1], TOP0, "band"), (TOP0, TOP1, "pier"), (TOP1, 23.6, "band"), (23.6, GUTTER, "band")])
moulding(m, [(25.18, 32.39), (4.69, 32.53)], [(0.0, GUTTER - 0.12), (0.22, GUTTER - 0.05), (0.22, GUTTER + 0.06), (-0.2, GUTTER + 0.16)], "frame-metal")
slope = Plane(m, np.array([(25.18, 32.39, GUTTER), (4.69, 32.53, GUTTER), (4.69, 28.86, RIDGE), (25.84, 28.87, RIDGE)]))
z0 = slope.shape.bounds[1]
for k, x in enumerate(SIX):  # roof windows
    u = slope.flat(np.array([[x, 32.45, GUTTER]]))[0][0]
    a = rect(u - 0.45, z0 + 1.7, u + 0.45, z0 + 3.1)
    slope.cuts.append(Polygon(a))
    slope.strip(a, a, 0, 0.12, "frame-metal")
    slope.fill(Polygon(a), "sky-glass", 0.12, (u - 0.45, z0 + 1.7, 0.9, 1.4))
    edge(slope, u - 0.45, z0 + 1.7, u + 0.45, z0 + 3.1, 0.12, 0.09, 0.04)
courses(slope, "aged-slate-metal", 4.0, 4.0)
tube((4.69, 32.55, GUTTER), (4.69, 28.83, RIDGE + 0.03), 0.07, "frame-metal")  # the verges
tube((25.18, 32.41, GUTTER), (25.84, 28.84, RIDGE + 0.03), 0.07, "frame-metal")
# its west side, seen over the terrace and the roof
w = wall(m, (4.69, 32.53), (4.69, 22.85), FOOT, RIDGE)
Y = lambda y: 32.53 - y
w.shape = Polygon([(0, FOOT), (Y(29.2), FOOT), (Y(29.2), 18.9), (Y(SETBACK), 18.9), (Y(SETBACK), 23.0), (Y(22.85), 23.0), (Y(22.85), RIDGE), (Y(28.86), RIDGE), (0, GUTTER)])
w.cuts.append(box(0, FOOT, Y(29.2), PORCH_TOP))
window(w, Y(26.6), TOP0, TOP1, "pane-2")
courses(w)
courses(wall(m, (4.69, 22.85), (5.2, 22.85), 22.0, RIDGE))
# yard and party walls
for a, b, hi in (((EAST, 0), (11.55, 14.46), 24), ((11.55, 14.46), (11.62, 17.38), 23.0), ((11.62, 17.38), (12.91, 19.56), RIDGE),
                 ((12.91, 19.56), (25.47, 20.06), RIDGE), ((25.47, 20.06), (25.84, 28.87), RIDGE)):
    k = wall(m, a, b, FOOT, hi)
    if b == (25.47, 20.06):
        for z in (7.0, *[r0 for r0, _ in ROWS], TOP0, 23.4, 26.4):
            for i in range(4):
                window(k, 1.9 + 2.95 * i, z, z + 1.9, f"pane-{i % 3}", 1.5, 0.18)
    if a == (EAST, 0):
        k.shape = Polygon([(0, FOOT), (k.length, FOOT), (k.length, 23.0), (1.48, 23.0), (1.48, 22.9), (0, 22.9)])
    courses(k, "aged-party-plaster", 6.0, 6.0)
k = wall(m, (25.84, 28.87), (25.18, 32.39), FOOT, RIDGE)
k.shape = Polygon([(0, FOOT), (k.length, FOOT), (k.length, GUTTER), (0, RIDGE)])
courses(k, "aged-party-plaster", 6.0, 6.0)
# the porch's inside
x0, y0, x1, y1 = PORCH.bounds
north = lambda x: 29.03 if x < 4.69 else 32.5
for a, b, back in (((x0, y0), (x0, 29.0), 0), ((x1, y0), (x0, y0), 1), ((x1, 32.5), (x1, y0), 0)):
    # these look into the porch: their outside is the open side
    k = wall(m, b, a, PORCH_FLOOR - 0.3, PORCH_TOP)
    if back:
        k.cuts.append(box(0.3, PORCH_FLOOR, k.length - 0.3, 2.6))
        for i in range(2):
            u = 0.3 + (k.length - 0.6) / 2 * i
            k.fill(box(u, PORCH_FLOOR, u + (k.length - 0.6) / 2, 2.6), "entry-glass", 0, (u, PORCH_FLOOR, (k.length - 0.6) / 2, 2.6 - PORCH_FLOOR))
        edge(k, 0.3, PORCH_FLOOR, k.length - 0.3, 2.6, 0, 0.1, 0.06)
        k.fill(box(0.9, 2.66, k.length - 0.9, 3.2), "metro-board", 0.05, (0.9, 2.66, k.length - 1.8, 0.54))
    courses(k)
inside = Polygon([(x0, y0), (x1, y0), (x1, 32.51), (4.69, 32.53), (4.69, 29.27), (x0, 29.02)])
flat(m, inside, PORCH_FLOOR, "floor-step")
flat(m, inside, PORCH_TOP, "ceiling-plaster", down=True)
tally("Provaznická, taller part")

# ---------------------------------------------------------------- roofs
LOW0, LOW1 = -1.44, 4.95  # the low vault, then the one with the clock
chamfer = [(0.03, EAVE - 0.05), (0.03, EAVE + 0.03), (-1.28, RIM), (-1.48, RIM), (-1.48, 22.9)]
coping([(4.69, SETBACK), (OVER, SETBACK), (OVER, 0), (EAST, 0)], chamfer)
main = box(OVER + 1.4, 1.4, LOW0 + 0.1, SETBACK - 1.4)
for shape, z in ((main, 23.0), (box(LOW0, 22.7, 4.8, SETBACK - 1.4), 23.0), (Polygon([(4.7, 22.8), (11.5, 22.8), (11.5, 17.3), (12.9, 19.5), (25.5, 20), (25.9, 28.9), (4.7, 28.9)]), RIDGE - 0.35)):
    x0, y0, x1, y1 = shape.bounds
    for i in range(math.ceil((x1 - x0) / 4)):
        for j in range(math.ceil((y1 - y0) / 4)):
            a, b = x0 + 4 * i, y0 + 4 * j
            part = shape.intersection(box(a, b, a + 4, b + 4))
            for poly in getattr(part, "geoms", [part]):
                if poly.geom_type != "Polygon" or poly.is_empty:
                    continue
                for tri in shapely.get_parts(shapely.constrained_delaunay_triangles(poly)):
                    ring = np.array(orient(tri, 1).exterior.coords)[:3]
                    m.face([(x, y, z) for x, y in ring], "aged-felt-concrete", [((x - a) / 4, (y - b) / 4) for x, y in ring])


def hedge(a, b, z, width, seed, high=0.5):
    """Low planting behind the parapet: a lumpy strip."""
    r = np.random.default_rng(seed)
    a, b = np.array(a, float), np.array(b, float)
    d = unit(b - a)
    side = np.array([-d[1], d[0]])
    n = max(2, round(np.linalg.norm(b - a) / 0.42))
    tops = np.convolve(r.random(n + 5) ** 2, np.ones(3) / 3, "valid")[: n + 1] * high * 2 + 0.08
    rows = []
    for i in range(n + 1):
        c = a + (b - a) * i / n
        rows.append([np.array([*(c + side * width * u + d * r.uniform(-0.1, 0.1)), z + tops[i] * k * r.uniform(0.7, 1.2)])
                     for u, k in ((-0.55, 0), (-0.42, 0.7), (0, 1), (0.42, 0.7), (0.55, 0))])
    for i in range(n):
        for k in range(4):
            u0, u1 = (i % 4) / 4, (i % 4 + 1) / 4
            m.face([rows[i][k], rows[i][k + 1], rows[i + 1][k + 1], rows[i + 1][k]][::-1], "foliage", [(u0, k / 4), (u0, (k + 1) / 4), (u1, (k + 1) / 4), (u1, k / 4)][::-1])


hedge((OVER + 1.85, 1.9), (OVER + 1.85, 22.2), 23.0, 0.75, 1, 1.0)
hedge((-9.4, 1.95), (LOW0 - 0.1, 1.95), 23.0, 0.7, 2, 0.95)
hedge((OVER + 0.9, 26.6), (4.3, 28.2), 18.9, 0.8, 3, 1.0)
tally("roofs")

# ---------------------------------------------------------------- the two vaults
REAR = 22.85


def shell(points, mats, seam=4.28):
    """Roofing along y over a profile [(x, z)], going from left to right."""
    pts = np.array(points, float)
    d = np.diff(pts, axis=0)
    size = np.linalg.norm(d, axis=1)
    nor = np.column_stack((-d[:, 1], d[:, 0])) / size[:, None]
    run = 0.0
    n = round((REAR - GLASS_Y) / seam)
    for i in range(len(d)):
        na, nb = nor[i], nor[i]
        if i and nor[i - 1] @ nor[i] > 0.85:
            na = unit(nor[i - 1] + nor[i])
        if i + 1 < len(d) and nor[i + 1] @ nor[i] > 0.85:
            nb = unit(nor[i + 1] + nor[i])
        steps = max(1, math.ceil(size[i] / 3.0))
        for k in range(steps):
            a, b = pts[i] + d[i] * k / steps, pts[i] + d[i] * (k + 1) / steps
            ln = size[i] / steps
            v0 = 0.0 if run + ln > 3.001 or steps > 1 else run
            run = v0 + ln
            for j in range(n):
                y0, y1 = GLASS_Y + (REAR - GLASS_Y) * j / n, GLASS_Y + (REAR - GLASS_Y) * (j + 1) / n
                m.face([(a[0], y1, a[1]), (a[0], y0, a[1]), (b[0], y0, b[1]), (b[0], y1, b[1])], mats[i],
                       [(1, v0 / 3), (0, v0 / 3), (0, run / 3), (1, run / 3)], [(na[0], 0, na[1])] * 2 + [(nb[0], 0, nb[1])] * 2)


def arc(cx, cz, r, a0, a1, n):
    return [(cx + r * math.cos(t), cz + r * math.sin(t)) for t in np.radians(np.linspace(a0, a1, n + 1))]


R1, S1 = 1.85, 25.25  # the low one: a quarter circle, then nearly flat
LOWTOP = [(LOW1, 27.35)]
quarter = arc(LOW0 + R1, S1, R1, 180, 90, 8)
shell([(LOW0, 23.0), *quarter, *LOWTOP], ["aged-lap-copper"] * 9 + ["aged-seam-metal"])
R2, S2 = (EAST - LOW1) / 2, 29.28
CX = (EAST + LOW1) / 2
half = arc(CX, S2, R2, 180, 0, 16)
shell([(LOW1, 27.35), *half, (EAST, 23.0)], ["aged-lap-copper"] * 17 + ["aged-party-plaster"])


def on_low(x):
    return S1 + R1 + (27.35 - S1 - R1) * (x - LOW0 - R1) / (LOW1 - LOW0 - R1)


for y in (4.2, 9.0, 13.8, 18.6):  # round rooflights
    for x, z in ((2.55, on_low(2.55)), (CX - 0.35, S2 + R2 - 0.02)):
        turned(m, x, y, [(z - 0.12, 0.62), (z + 0.2, 0.62), (z + 0.2, 0.5)], "duct-metal", 14)
        turned(m, x, y, [(z + 0.18, 0.52), (z + 0.32, 0.36), (z + 0.38, 0.0)], "blank-metal", 12)
# back gables
b = wall(m, (EAST, REAR), (LOW0, REAR), 22.9, S2 + R2)
B = lambda x: EAST - x
b.shape = Polygon([(B(x), z) for x, z in [(LOW0, 22.9), *quarter, (LOW1, 27.35), *half, (EAST, 22.9)]]).buffer(0)
window(b, B(1.6), 23.9, 26.2, "pane-0", 3.2, 0.12)
courses(b, "aged-seam-metal", 4.0, 4.0)
tally("vaults")

# ---------------------------------------------------------------- their glass fronts and the clock
v = wall(m, (LOW0, GLASS_Y), (EAST, GLASS_Y), 23.0, S2 + R2)
K = lambda x: x - LOW0
BEAM = 26.55  # the bar under the clock
BAND = 0.38


def ribbon(outer, inner, front=0.12, back=-0.3, mat="arch-metal"):
    """A frame between two open outlines, both going the same way (left to right over the top)."""
    P = lambda q, d: v.lift(q, d)
    for (a, b), (c, d) in zip(zip(outer, outer[1:]), zip(inner, inner[1:])):
        m.face([P(c, front), P(d, front), P(b, front), P(a, front)], mat, FLAT)
        m.face([P(a, front), P(b, front), P(b, back), P(a, back)], mat, FLAT)
        m.face([P(c, back), P(d, back), P(d, front), P(c, front)], mat, FLAT)


loc = lambda pts: [(K(x), z) for x, z in pts]
out1 = [(LOW0 - 0.06, 23.0), *arc(LOW0 + R1, S1, R1 + 0.06, 180, 90, 8), (LOW1, 27.41)]
in1 = [(LOW0 + BAND, 23.0), *arc(LOW0 + R1, S1, R1 - BAND, 180, 90, 8), (LOW1, 27.35 - BAND)]
out2 = [(LOW1 - 0.06, 23.0), *arc(CX, S2, R2 + 0.06, 180, 0, 20), (EAST + 0.03, 23.0)]
in2 = [(LOW1 + BAND, 23.0), *arc(CX, S2, R2 - BAND, 180, 0, 20), (EAST - BAND, 23.0)]
ribbon(loc(out1), loc(in1))
ribbon(loc(out2), loc(in2), 0.16)
x0, x1 = K(LOW1 + BAND), K(EAST - BAND)
a = rect(x0, BEAM - 0.2, x1, BEAM + 0.2)
v.fill(Polygon(a), "arch-metal", 0.12)
v.strip(a, a, -0.3, 0.12, "arch-metal")
D = -0.12
glass1 = Polygon(loc(in1) + [(K(LOW1), 23.0)]).buffer(0)
v.fill(glass1, "sky-glass", D, (0, 23, K(LOW1), 4.5))
glass2 = box(x0, 23.0, x1, BEAM - 0.2)
v.fill(glass2, "sky-glass", D, (x0, 23, x1 - x0, 3.4))
face = Polygon(loc(in2)).buffer(0).intersection(box(0, BEAM + 0.2, 20, 40))
v.fill(face, "clock-face", D, (x0, BEAM, x1 - x0, S2 + R2 - BEAM))


def bars(shape, us, zs, w=0.06, t=0.08, mat="frame-metal"):
    a, b, c, d = shape.bounds
    for u in us:
        cut = LineString([(u, b), (u, d)]).intersection(shape)
        for q in getattr(cut, "geoms", [cut]):
            if q.length > 0.05:
                pbar(v, q.coords[0], q.coords[-1], D, w, t, mat)
    for z in zs:
        cut = LineString([(a, z), (c, z)]).intersection(shape)
        for q in getattr(cut, "geoms", [cut]):
            if q.length > 0.05:
                pbar(v, q.coords[0], q.coords[-1], D, w, t - 0.02, mat)


n = 10
bars(glass1, [K(LOW0 + BAND) + (K(LOW1) - K(LOW0 + BAND)) * i / n for i in range(1, n)], (24.2, 25.4, 26.3))
bars(glass2, [x0 + (x1 - x0) * i / 10 for i in range(1, 10)], (24.4, 25.45))
DIAL = (K(CX), S2 - 0.1)
RO, RT, RI = 2.3, 2.08, 1.25
disc = Polygon(DIAL + RO * np.column_stack((np.cos(np.linspace(0, math.tau, 49)[:-1]), np.sin(np.linspace(0, math.tau, 49)[:-1]))))
pitch = (x1 - x0) / 8
bars(face.difference(disc), [DIAL[0] + pitch * i for i in range(-3, 4)], [DIAL[1] + pitch * 1.17 * i for i in range(-2, 4)], 0.05, 0.07)


def hoop(r0, r1, n, d0=D, d1=D + 0.084, mat="black-metal"):
    ang = np.linspace(0, math.tau, n + 1)
    for a, b in zip(ang, ang[1:]):
        p0, p1, q0, q1 = ((DIAL[0] + r * math.cos(t), DIAL[1] + r * math.sin(t)) for r, t in ((r0, a), (r0, b), (r1, a), (r1, b)))
        m.face([v.lift(p, d1) for p in (q0, q1, p1, p0)], mat)
        m.face([v.lift(q0, d0), v.lift(q1, d0), v.lift(q1, d1), v.lift(q0, d1)], mat)


def ray(angle, r0, r1, w, t=0.09, mat="black-metal"):
    e = np.array((math.sin(angle), math.cos(angle)))
    pbar(v, DIAL + e * r0, DIAL + e * r1, D, w, t, mat)


hoop(RO - 0.06, RO, 48)
hoop(RT - 0.05, RT, 48)
hoop(RI - 0.05, RI, 32)
for i in range(60):
    ray(math.tau * i / 60, RT, RO, 0.045 if i % 5 else 0.08)
for i in range(12):
    ray(math.tau * i / 12, 0.0 if i % 3 == 0 else RI, RT, 0.055 if i % 3 else 0.075)
turned_hub = [(DIAL[0] + 0.13 * math.cos(t), DIAL[1] + 0.13 * math.sin(t)) for t in np.arange(12) * math.tau / 12]
v.fill(Polygon(turned_hub), "goldedge-gilt", D + 0.17)


def ladder(cx, cz, r, a0, a1, y, foot=None):
    """The curved ladder that stands off the vault behind the glass front."""
    for dy in (0.0, 0.5):
        line = arc(cx, cz, r, a0, a1, 9)
        if foot:
            line = [(line[0][0], foot), *line]
        for p, q in zip(line, line[1:]):
            tube((p[0], y + dy, p[1]), (q[0], y + dy, q[1]), 0.03, "ladder-metal")
    for x, z in arc(cx, cz, r, a0, a1, 14):
        tube((x, y, z), (x, y + 0.5, z), 0.02, "ladder-metal", 3)
    for a in np.radians(np.linspace(a0 - 4, a1 + 4, 4)):  # what holds it off the copper
        for dy in (0.0, 0.5):
            tube(*[(cx + q * math.cos(a), y + dy, cz + q * math.sin(a)) for q in (r, r - 0.5)], 0.022, "ladder-metal")


ladder(CX, S2, R2 + 0.42, 180, 84, GLASS_Y + 0.4, 27.5)
ladder(LOW0 + R1, S1, R1 + 0.4, 180, 92, GLASS_Y + 0.4, 23.6)
tally("clock")

# ---------------------------------------------------------------- plant on the back roof
Z = RIDGE - 0.35


def unit_box(x0, y0, x1, y1, z0, z1, fans=(0, 0)):
    slab(m, box(x0, y0, x1, y1), z0, z1, "aged-louvre-metal", bottom=False, top_material="blank-metal")
    slab(m, box(x0 - 0.06, y0 - 0.06, x1 + 0.06, y1 + 0.06), z1 - 0.25, z1 - 0.12, "blank-metal")
    for i in range(fans[0]):
        for j in range(fans[1]):
            x, y = x0 + (x1 - x0) * (i + 0.5) / fans[0], y0 + (y1 - y0) * (j + 0.5) / fans[1]
            r = 0.42 * min((x1 - x0) / fans[0], (y1 - y0) / fans[1])
            turned(m, x, y, [(z1, r), (z1 + 0.16, r), (z1 + 0.16, r * 0.86)], "blank-metal", 12)
            flat(m, Polygon([(x + r * 0.88 * math.cos(t), y + r * 0.88 * math.sin(t)) for t in np.arange(12) * math.tau / 12]), z1 + 0.1, "black-metal")


unit_box(12.4, 21.35, 16.05, 23.1, Z, 32.5, (3, 2))
unit_box(18.0, 21.5, 21.65, 23.2, Z, 32.6, (3, 2))
unit_box(22.6, 21.6, 24.6, 24.0, Z, 31.4, (1, 1))
unit_box(5.6, 24.0, 8.2, 27.6, Z, 31.5, (1, 2))
for i in range(6):
    x = 12.6 + 1.5 * i
    tube((x, 24.4, Z + 0.55), (x, 27.6, Z + 0.55), 0.3, "duct-metal", 8)
    tube((x, 24.4, Z + 0.2), (x, 24.4, Z + 1.1), 0.24, "duct-metal", 8)
slab(m, box(11.9, 27.3, 21.4, 28.1), Z, Z + 0.9, "duct-metal", bottom=False)
slab(m, box(9.4, 23.6, 11.4, 26.4), Z, Z + 0.8, "blank-metal", bottom=False)
coping([(11.62, 17.38), (12.91, 19.56), (25.47, 20.06), (25.84, 28.87), (4.69, 28.86), (4.69, 22.9)],
         [(0.03, RIDGE - 0.1), (0.03, RIDGE + 0.05), (-0.3, RIDGE + 0.05), (-0.3, Z)])
tally("plant")

# ---------------------------------------------------------------- what nobody sees goes, then the hands
PLAN = Polygon([(WEST, 0), (EAST, 0), (11.55, 17.38), (12.91, 19.56), (25.47, 20.06), (25.84, 28.87), (25.18, 32.39), (4.7, 32.53), NW[0], NW[1]])
closed = PLAN.buffer(-0.3)
for hollow in (PORCH.buffer(0.35), box(BAYS[1] - HALF - 0.35, -1, BAYS[1] + HALF + 0.35, 2.5), box(-8.3, 25.6, -2.2, 30), box(WEST - 1, PAIRS[2] - HALF2 - 0.35, WEST + 2.7, PAIRS[2] + HALF2 + 0.35)):
    closed = closed.difference(hollow)
prune(m, closed, ground=FOOT + 0.1, parts=parts)
m.face(board_back, "frame-metal", FLAT)

if "--backs" in sys.argv:
    from collections import Counter
    size = m.atlas.image.width
    seen = Counter()
    for i in m.indices[-3 * 1500::3]:
        x, _, y, *_, u, w = m.vertices[i]
        key = next((n for n, (a, b, c, d) in m.atlas.tiles.items() if a - 1 <= u * size <= a + c + 1 and b - 1 <= w * size <= b + d + 1), "?")
        seen[key] += 1
    print(seen)


def hands():
    """Eight flat hands at noon as the last 64 vertices: the game turns them (Dial in models/landmarks.rs).

    It wants eight, and this clock has one face, so four thin layers give each hand some body."""
    out = []
    for layer, (d, grow, mat) in enumerate(((0.10, 0.035, "goldedge-gilt"), (0.12, 0.02, "goldedge-gilt"), (0.14, 0.0, "gold-gilt"), (0.16, -0.03, "gold-gilt"))):
        for period, length, width, lift in ((720, 1.28, 0.085, 0.0), (60, 1.98, 0.062, 0.065)):
            w = width + grow
            shape = np.array([[0, -0.62], [w, -0.58], [w, 0], [w * 0.85, length - 0.05], [0, length], [-w * 0.85, length - 0.05], [-w, 0], [-w, -0.58]])
            first = len(m.vertices)
            v.fill(Polygon(DIAL + shape), mat, D + d + lift)
            x, y, z = v.lift(DIAL, D + d + lift)
            out.append(dict(first=first, count=len(m.vertices) - first, period=period, pivot=[x, z, -y], right=[1, 0]))
    assert all(h["count"] == 8 for h in out) and out[0]["first"] == len(m.vertices) - 64
    return out


m.save(ROOT / "public/city-landmarks/dum-ckd.glb", "Dům ČKD",
       "Survey © IPR Praha, CC BY 4.0. Footprint © OpenStreetMap contributors. Exterior: Streets of Prague.",
       extent=64, extras={"clockHands": hands()})
# The house next door has a model of its own (na_prikope_3.py), which brings the shared walls: the two
# belong together, because either outline takes some of the other's old walls.
next_door = union_all([Polygon(t["rings"][0]).buffer(0) for t in s.touching]).buffer(0.08)
outline = s.outline().difference(next_door)
outline = max(getattr(outline, "geoms", [outline]), key=lambda q: q.area).simplify(0.05)
place(s, outline=outline, modern=True, views={
    "front": (0, 0, 0, 1), "mustek": (WEST, 12, 1, 0), "corner": (WEST, 0, 0.7, 0.7), "provaznicka": (-3, 28.5, 0, -1)})
