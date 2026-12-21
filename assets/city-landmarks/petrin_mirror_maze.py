"""Petřín Mirror Maze. Metre coordinates at the gate, X east and Y into the park.

IPR Praha packed tile 49_62 and the photomesh give the roof sections and plan.
The entrance datum follows the installed terrain at the bridge threshold.
"""

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from shapely.geometry import Polygon, box

ROOT = Path(__file__).resolve().parents[2]
for lib in ["pipeline", "assets/old-town-square", "assets/prague-castle", "assets/national-theatre"]:
    sys.path.insert(0, str(ROOT / lib))

from craft import Atlas, Building, band, lathe, rect, rod
from masonry import Plane, arch, plane_at
from materials import SCALE
from native_placement import place_native

NAME = "petrin-mirror-maze"
BASE = 323.03
CENTRE = np.array([-4964., 2646.88])
ANGLE = .026
# A projecting gate, two shoulders and the narrower exhibition hall.
OUTLINE = np.array([[-4.35, 0.], [4.35, 0.], [4.35, 2.12], [8.29, 2.12],
                    [8.29, 7.46], [4.65, 7.46], [4.65, 22.02], [-5.69, 22.02],
                    [-5.69, 7.46], [-8.04, 7.46], [-8.04, 2.12], [-4.35, 2.12]])


def shield_paint(kind):
    # Small heraldic silhouettes. The underlying shield, bevel and rim are solid.
    field, light, gold = "#a62e31", "#fff1ce", "#e7b849"
    im = Image.new("RGB", (96, 120), ["#214887", field, gold, field][kind])
    d = ImageDraw.Draw(im)
    if kind == 1:
        for x, y in [(22, 79), (74, 79), (48, 69)]:
            d.ellipse((x - 22, y, x + 22, y + 56), fill="#27457d")
        for r in [(43, 13, 53, 78), (30, 23, 66, 30), (23, 43, 73, 51)]:
            d.rectangle(r, light)
    elif kind == 3:
        # Raised double tail, mane, bent limbs and crown.
        for x in (74, 83):
            d.line([(51, 72), (x, 54), (x-7, 26), (x-13, 36), (x-8, 48)], light, 5)
        d.polygon([(21, 28), (44, 21), (58, 38), (49, 40), (58, 75),
                   (36, 69), (35, 50), (31, 39), (21, 37)], light)
        for points in [[(42, 48), (22, 49), (14, 33)], [(41, 58), (19, 62), (15, 54)],
                       [(42, 69), (31, 87), (19, 85)], [(51, 67), (69, 81), (60, 94)]]:
            d.line(points, light, 8)
        d.polygon([(29, 22), (25, 10), (34, 15), (39, 6), (44, 14), (53, 10), (49, 21)], gold)
    else:
        for side in (-1, 1):
            wing = [(43, 50), (27, 21), (10, 11), (11, 48), (25, 66), (38, 62)]
            d.polygon([(48 + side * (x - 48), y) for x, y in wing], light if not kind else "#29251e")
            for x in (16, 23, 30):
                u = 48 + side * (x - 48)
                d.line([(u, x + 10), (u, x + 42)], field if not kind else gold, 3)
            d.line([(48, 67), (48 + side * 17, 81), (48 + side * 28, 79)], gold if not kind else field, 5)
        ink = light if not kind else "#29251e"
        d.ellipse((36, 33, 60, 80), ink)
        d.polygon([(36, 73), (60, 73), (55, 96), (48, 102), (40, 96)], ink)
        d.ellipse((34, 18, 54, 43), ink)
        d.polygon([(36, 24), (25, 29), (38, 32)], gold if not kind else field)
        if not kind:
            for j in range(4):
                for i in range(2):
                    x, y = 39 + 6 * (j % 2) + i * 12, 40 + j * 8
                    d.rectangle((x, y, x + 5, y + 7), field)
    return im


def plaque():
    # A small interpretive nameplate. Keep its ink out of the wood shader.
    body = Image.new("RGB", (148, 148), "#bd9158")
    ink = "#493327"
    d = ImageDraw.Draw(body)
    d.rectangle((5, 5, 142, 142), outline=ink, width=2)
    d.rectangle((9, 9, 138, 138), outline=ink)
    path = ROOT / "trailer/media/DMSans-Medium.ttf"
    title = ImageFont.truetype(str(path), 16)
    for y, line in [(57, "ZRCADLOVÉ"), (78, "BLUDIŠTĚ")]:
        d.text((74, y), line, anchor="mm", fill=ink, font=title)
    d.line((25, 96, 123, 96), ink, 2)
    d.text((74, 113), "PETŘÍN", anchor="mm", fill=ink, font=title.font_variant(size=13))
    # Three miniature turrets echo the silhouette above the entrance.
    for x, h in [(59, 7), (74, 12), (89, 7)]:
        d.rectangle((x-4, 33, x+4, 39), fill=ink)
        d.polygon([(x-6, 32), (x, 32-h), (x+6, 32)], fill=ink)
    return body


def textures():
    y, _ = np.indices((192, 192))
    # Painted tongue-and-groove cladding. Each board retains its own colour.
    tone = np.random.default_rng(1891).normal(0, 3, 12)[y // 16]
    tone += 8 * (y % 16 == 1) - 36 * (y % 16 == 0) - 8 * (y % 16 == 15)
    boards = Image.fromarray(np.uint8(np.clip((236, 208, 142) + tone[:, :, None], 0, 255)))
    SCALE["petrin-boards"] = (4.8, 2.64)
    images = {"petrin-boards": boards, "maze-plaque": plaque(), **{f"crest{i}": shield_paint(i) for i in range(4)}}
    return Atlas(512, images, {
        "ivory-trim": (229, 220, 199), "foundation-stone": (120, 115, 105),
        "shadow": (26, 23, 21), "oak": (75, 49, 35), "edge-wood": (109, 75, 51),
        "door-wood": (105, 73, 44), "lead": (76, 80, 77), "iron": (50, 49, 46),
        "bronze": (96, 70, 50), "brass": (183, 122, 54), "gold": (222, 169, 69), "copper": (99, 150, 135),
        "dark-patina": (53, 90, 80), "green-metal": (78, 123, 112),
        "felt": (73, 69, 63), "skylight-glass": (183, 201, 202), "pane": (53, 59, 57),
        "butter-wood": (235, 206, 145),
    })


def surround(wall, layers):
    for (a, front, material), (b, back, _) in zip(layers, layers[1:]):
        wall.strip(a, b, front, back, material)


def shields(wall):
    for kind, (x, z) in enumerate([(2.14, 7.18), (4.35, 7.18), (6.56, 7.18), (4.35, 8.29)]):
        p = np.array([[-.39, .48], [-.36, -.16], [-.29, -.28], [-.15, -.4],
                      [0., -.47], [.15, -.4], [.29, -.28], [.36, -.16], [.39, .48]])
        rim, face = p + (x, z), p * .91 + (x, z)
        surround(wall, [(rim, 0., "oak"), (rim, .091, "gold"), (face, .128, None)])
        wall.fill(Polygon(face), f"crest{kind}", .128, (x - .36, z - .44, .72, .88))


def portal(wall):
    m = wall.mesh
    x = 4.35
    frame = arch(x, -.12, 5.34, 6.66, "square")
    wall.cuts.append(Polygon(frame))
    # Rectangular lintel around a deeply splayed Gothic portal.
    surround(wall, [(frame, 0., "oak"), (frame, .17, "edge-wood"),
                    (arch(x, -.1, 5.13, 6.51, "square"), .24, "oak"),
                    (arch(x, -.08, 4.88, 6.38, "square"), .09, None)])
    def ogive(w, peak):
        a = arch(x, -.07, w, peak + .07, "pointed")
        a[2:, 1] = peak - (peak - a[2:, 1]) * .60
        return a
    outer = ogive(4.39, 6.08)
    wall.fill(box(1.91, -.08, 6.79, 6.3).difference(Polygon(outer)), "oak", .09)
    inner = ogive(3.79, 5.73)
    surround(wall, [(outer, .09, "edge-wood"), (ogive(4.22, 5.99), .18, "oak"),
                    (ogive(4.14, 5.93), .11, "edge-wood"), (ogive(4.03, 5.88), .16, "oak"),
                    (inner, .015, "oak"), (inner, -1.02, None)])
    wall.fill(Polygon(inner), "shadow", -1.02)
    for dx in [-.84, .84]:
        wall.relief(arch(x + dx, .04, 1.64, 3.17, "square"), -.975, "door-wood", -1.02)
        for z, h in [(.42, .98), (1.66, 1.38)]:
            wall.relief(arch(x + dx, z, 1.37, h, "square"), -.945,
                        "pane" if z > 1. else "oak", -.975)
    band(m, 0, .51, 3.84, 1.04, -.11, .16, "foundation-stone")
    # Trim every iron bar to the inner arch.
    for u in np.linspace(-1.8, 1.8, 19):
        h = np.interp(x + u, inner[2:, 0][::-1], inner[2:, 1][::-1])
        rod(m, (u, .16, .05), (u, .16, h), .023, "iron", 6)
    for z in (.36, 1.29, 2.77, 3.8, 4.41, 4.92):
        half = np.interp(z, inner[2:9, 1], inner[2:9, 0]) - x
        rod(m, (-half, .14, z), (half, .14, z), .029, "iron")
    for sign in (-1, 1):
        cx = x + sign * 3.12
        wall.ledge(cx, 1.84, .78, .79, .054, "brass")
        if sign == 1:
            wall.fill(box(cx - .38, 1.855, cx + .38, 2.615), "maze-plaque",
                      .061, (cx - .38, 1.855, .76, .76))
        else:
            for i, length in enumerate([.39, .54, .48, .57, .41, .32]):
                wall.relief(arch(cx, 2.46 - i * .089, length, .027, "square"), .063, "oak", .054)
        for dx in (-.335, .335):
            for z in (1.893, 2.577):
                p, q = (wall.lift([(cx + dx, z)], t)[0] for t in (.054, .074))
                rod(m, p, q, .019, "bronze", 6)
        # A pair of narrow pull handles on the recessed inner timber doors.
        u = x + sign * .154
        for z in (1.075, 1.405):
            p, q = (wall.lift([(u, z)], t)[0] for t in (-.98, -.847))
            rod(m, p, q, .029, "brass")
        rod(m, *wall.lift([(u, 1.049), (u, 1.431)], -.847), .025, "brass")
        wall.ledge(x + sign * 1.81, .02, .16, 1.52, .26, "lead")
        a, b = np.array([sign * 2.25, -.26, 5.94]), np.array([sign * 1.81, -.26, 1.54])
        rod(m, a, b, .031, "iron")
        for step in np.arange(.04, 1., .055):
            centre = a + (b - a) * step
            rod(m, centre - [0, 0, .064], centre + [0, 0, .064], .053, "lead", 5)
    shields(wall)

def siding(mesh):
    for i, (a, b) in enumerate(zip(OUTLINE, np.roll(OUTLINE, -1, axis=0))):
        length = np.linalg.norm(b - a)
        height = 9.15 if i in (0, 1, 11) else 7.15
        f = plane_at(mesh, (a + b) / 2, (b - a) / length, length, -4.25, height)
        f.bands.extend([(-4.25, -.58, "foundation-stone"), (-.58, .36, "oak")])
        if i == 0:
            portal(f)
        elif i == 6:
            # Service entrance in the return beneath the roof lantern.
            opening = arch(length / 2, -2.95, 1.94, 2.67, "square")
            f.cuts.append(Polygon(opening))
            f.strip(opening, opening, 0, -.21, "oak")
            f.fill(Polygon(opening), "oak", -.21)
            for dx in [-.47, .47]:
                f.relief(arch(length / 2 + dx, -2.9, .88, 2.56, "square"), -.17, "edge-wood", -.21)
                f.relief(arch(length / 2 + dx, -1.32, .75, .87, "square"), -.15, "pane", -.17)
        f.finish("petrin-boards")
        # White interlocking corner blocks alternate on the two returns.
        for end, corner in [(0, i), (1, (i + 1) % len(OUTLINE))]:
            if corner not in (0, 1, 3, 4, 6, 7, 9, 10):
                continue
            for j in range(round((height - .36) / .4)):
                width = .41 if (j + end) % 2 else .65
                f.ledge(length - width / 2 if end else width / 2, .36 + j * .4,
                        width, .382, .096, "ivory-trim")
        if height < 9:
            f.ledge(length / 2, 6.98, length, .17, .11, "lead")
    # Two slopes meet above the transverse exhibition space. Standing seams
    # and end cappings give the roof a scale from overhead.
    for y0, y1, low, high, material in [(7.46, 16., 7.15, 7.61, "felt"),
                                         (16., 22.02, 7.61, 7.15, "skylight-glass")]:
        mesh.face([(-5.69, y0, low), (4.65, y0, low), (4.65, y1, high), (-5.69, y1, high)], material)
        for x in (-5.69, 4.65):
            mesh.face([(x, y0, 7.08), (x, y1, 7.08), (x, y1, high), (x, y0, low)][::1 if x > 0 else -1], "lead")
        for x in np.linspace(-5.69, 4.65, 14):
            rod(mesh, (x, y0, low), (x, y1, high), .033, "lead", 4)
        if material == "skylight-glass":
            for t in np.linspace(0, 1, 5):
                y = y0 + t * (y1 - y0)
                z = low + t * (high - low)
                rod(mesh, (-5.69, y, z), (4.65, y, z), .038, "lead", 4)
    band(mesh, .125, 4.79, 16.33, 5.34, 7.08, .11, "felt")
    # Crenellated side wings with corbels and splayed arrow slits.
    for x0, x1 in [(-8.04, -4.35), (4.35, 8.29)]:
        w = x1 - x0
        x = (x0 + x1) / 2
        band(mesh, x, 2.04, w, .46, 6.51, 1.07, "butter-wood")
        for i in range(4):
            u = x0 + (i + .5) * w / 4
            band(mesh, u, 2.04, .56, .46, 7.58, .51, "butter-wood")
            band(mesh, u, 2.04, .59, .49, 8.09, .065, "lead")
            band(mesh, u, 1.79, .085, .046, 6.81, 1.04, "shadow")
            band(mesh, u, 1.79, .175, .046, 6.77, .12, "shadow")
            band(mesh, u, 2.01, .19, .37, 6.13, .38, "ivory-trim")
            band(mesh, u, 2.055, .153, .24, 6.01, .12, "ivory-trim")
        side = x1 if x1 > 0 else x0
        band(mesh, side, 4.86, .34, 5.2, 6.65, .93, "butter-wood")
        for v in np.linspace(2.64, 7.16, 6):
            band(mesh, side, v, .34, .55, 7.58, .51, "butter-wood")
            band(mesh, side, v, .39, .59, 8.09, .065, "lead")
    # Two vent stacks on the flat part.
    for x, y in [(-4.37, 14.7), (3.85, 12.34)]:
        band(mesh, x, y, .58, .65, 7.29, .45, "lead")
        band(mesh, x, y, .73, .78, 7.74, .087, "green-metal")


def vane(mesh, x, y, z, size):
    lathe(mesh, x, y, [(z - .08, .042), (z + .34, .028), (z + size, .017)], "brass", 6)
    lathe(mesh, x, y, [(z + .08, .05), (z + .14, .11), (z + .24, .10), (z + .31, .035)], "gold", 8)
    for dz in [size - .14, size - .33]:
        rod(mesh, (x - .22, y, z + dz), (x + .58, y, z + dz), .025, "dark-patina", 5)
    for dx in [.23, .36, .51]:
        rod(mesh, (x + dx, y, z + size - .38), (x + dx, y, z + size - .10), .021, "dark-patina", 4)


def turret(mesh, x, y, central=False):
    # Octagonal enclosed lantern with recessed slits on all eight faces.
    r = .55 if central else .46
    bottom, eaves, peak = (13.27, 14.81, 17.21) if central else (9.49, 11.31, 13.23)
    phase = math.pi / 8
    if central:
        lathe(mesh, x, y, [(11.36, .42), (12.96, .42), (13.27, .61)], "green-metal", 8, phase)
    else:
        lathe(mesh, x, y, [(8.32, .07), (8.53, .19), (8.77, .19), (8.85, .29),
                           (9.03, .29), (9.12, .39), (9.29, .39), (9.49, .51)], "ivory-trim", 8, phase)
    for i in range(8):
        t = i * math.pi / 4
        a, b = math.cos(t), math.sin(t)
        w = 2 * r * math.sin(phase)
        f = plane_at(mesh, np.array([x, y]) + r * math.cos(phase) * np.array([a, b]),
                     [-b, a], w, bottom, eaves)
        slit = arch(w / 2, eaves - 1.04, .142, .61, "square")
        f.cuts.append(Polygon(slit))
        f.strip(slit, slit, 0., -.076, "dark-patina")
        f.fill(Polygon(slit), "shadow", -.076)
        f.finish("green-metal")
    lathe(mesh, x, y, [(eaves - .1, r), (eaves, r + .112),
                       (eaves + .39, r * .83), (peak, .044)], "copper", 8, phase)
    for i in range(8):
        a = phase + i * math.pi / 4
        edge = np.array([math.cos(a), math.sin(a)])
        p = [(*((x, y) + edge * radius), z) for z, radius in [
            (eaves, r + .112), (eaves + .39, r * .83), (peak, .044)]]
        for a, b in zip(p, p[1:]):
            rod(mesh, a, b, .014, "dark-patina", 4)
    vane(mesh, x, y, peak, 1.12 if central else .88)


def gate_roof(mesh):
    # East-west hip roof above the timber gallery.
    ring = rect(0., 2.44, 8.7, 4.88)
    back = plane_at(mesh, (0, 4.88), (-1, 0), 8.7, 7.1, 9.15)
    back.finish("petrin-boards")
    for z, width, depth in [(9.05, 8.91, 5.09), (9.24, 9.10, 5.25), (9.43, 9.19, 5.31)]:
        band(mesh, 0, 2.44, width, depth, z, .19, "ivory-trim")
    band(mesh, 0, 2.44, 9.17, 5.29, 9.62, .14, "dark-patina")
    for a, b in zip(ring, np.roll(ring, -1, axis=0)):
        length = np.linalg.norm(b - a)
        gallery = plane_at(mesh, (a + b) / 2, (b - a) / length, length, 9.76, 11.04)
        n = round(length / .606)
        for j in range(n):
            x = length * (j + .5) / n
            slit = arch(x, 10.36, .093, .25, "square")
            gallery.cuts.append(Polygon(slit))
            gallery.strip(slit, slit, 0., -.086, "dark-patina")
            gallery.fill(Polygon(slit), "shadow", -.086)
            gallery.ledge(x - .18, 9.8, .044, 1.13, .046, "dark-patina")
        for z, h in [(9.81, .08), (10.13, .065), (10.91, .126)]:
            gallery.ledge(length / 2, z, length, h, .066, "dark-patina")
        gallery.finish("green-metal")
    a, b, c, d = [(*p, 11.04) for p in ring]
    left, right = (-1.84, 2.44, 12.26), (1.84, 2.44, 12.26)
    for pts in [[a, b, right, left], [b, c, right], [c, d, left, right], [d, a, left]]:
        mesh.face(pts, "copper")
        for t in np.linspace(.075, .925, 8):
            low = (1 - t) * np.array(pts[0]) + t * np.array(pts[1])
            high = (1 - t) * np.array(pts[-1]) + t * np.array(pts[2])
            rod(mesh, low, high, .021, "green-metal", 4)
    for x in [-4.25, -1.44, 1.44, 4.25]:
        for y in [.08, 4.8]:
            turret(mesh, x, y)
    turret(mesh, -.16, 2.79, True)


if __name__ == "__main__":
    atlas = textures()
    mesh = Building(atlas)
    siding(mesh)
    gate_roof(mesh)
    mesh.save(ROOT / f"public/city-landmarks/{NAME}.glb", "Zrcadlové bludiště na Petříně",
              "Survey © IPR Praha, CC BY 4.0. Custom exterior: Streets of Prague.")
    place_native(NAME, atlas, CENTRE, ANGLE, BASE, OUTLINE)
