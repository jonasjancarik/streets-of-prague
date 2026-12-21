"""Staronová synagoga. Rebuild with the pipeline Python environment.

Horizontal sections of IPR Praha BD3_Prah_7-1, building _75255, rounded
to centimetres. X follows the ridge eastward, Y faces Červená's north side.
"""

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from shapely.geometry import Polygon

ROOT = Path(__file__).resolve().parents[2]
for lib in ["pipeline", "assets/old-town-square", "assets/prague-castle", "assets/national-theatre"]:
    sys.path.insert(0, str(ROOT / lib))

from craft import Atlas, Building, rod
from historic_roofs import rounded_tiles
from native_placement import place_native
from masonry import Plane, arch, plane_at
from materials import SCALE

NAME = "old-new-synagogue"
CENTRE = np.array([-3363., 3384.80])
ANGLE = math.radians(6.15)
BASE = 188.
# Aisle eaves from the south-west corner anticlockwise, with the recess
# against the east gable. The two gable walls taper in opposite directions.
OUTER = np.array([
    [-13.28, -10.66, 2.59], [8.74, -10.59, 3.09], [8.35, -5.96, 2.63],
    [7.99, -0.22, 3.89], [11.14, -0.21, 2.63], [10.29, 9.67, 2.63], [-9.47, 9.97, 2.54],
])
HALL = np.array([[-8.28, -6.00], [8.35, -5.96], [7.63, 5.65], [-7.39, 5.68]])


def textures():
    pane = Image.new("RGB", (72, 136), (53, 65, 66))
    draw = ImageDraw.Draw(pane)
    for i in range(-144, 145, 20):
        for side in (-1, 1):
            draw.line((i, 0, i + side * 90, 136), fill=(31, 35, 38), width=2)
    # Atlas builds padded 48 px swatches for the shared metre-scale finishes.
    colors = {"lime": (218, 198, 165), "brick": (133, 85, 66),
              "trim": (185, 164, 135), "sandstone": (158, 135, 107), "plinth": (145, 130, 110),
              "cap-clay": (155, 84, 61), "burnt-brick": (104, 61, 51), "oak": (94, 60, 42), "brass": (183, 142, 80),
              "iron": (53, 51, 49), "lead": (84, 81, 76), "shadow": (38, 33, 32)}
    SCALE["round-ended-clay"] = (2.82, 2.86)
    return Atlas(512, {"leaded": pane, "round-ended-clay": rounded_tiles()}, colors)


def opening(face, x, z, width, height, style, *, panel="leaded", reveal=0.28, bars=False):
    """Carve a splayed opening through the plaster to a recessed pane or leaf."""
    def profile(inset):
        if style == "oculus":
            t = np.arange(24) * (math.tau / 24)
            return (x, z + height / 2) + (width / 2 - inset) * np.column_stack((np.cos(t), np.sin(t)))
        return arch(x, z + inset, width - 2 * inset, height - 2 * inset, style)

    outer = profile(0)
    hole = Polygon(outer)
    if not face.shape.covers(hole) or any(c.intersects(hole) for c in face.cuts):
        raise ValueError(f"Opening outside wall or overlapping at {x, z}: {face.shape.bounds}")
    face.cuts.append(hole)
    lip, inside = profile(.086), profile(.16)
    face.strip(outer, outer, 0, .04, "trim")
    face.strip(outer, lip, .04, .045, "trim")
    face.strip(lip, inside, .045, -reveal, "sandstone")
    face.fill(Polygon(inside), panel, -reveal, (x-width/2, z, width, height))
    if bars:
        # Stop each bar on the curvature of its arch, inside the reveal.
        for i in range(-int((width - .32) / .31), int((width - .32) / .31) + 1):
            u = x + i * .155
            ys = [a[1] + (b[1] - a[1]) * (u - a[0]) / (b[0] - a[0])
                  for a, b in zip(inside, np.roll(inside, -1, axis=0)) if min(a[0], b[0]) <= u < max(a[0], b[0])]
            if ys:
                rod(face.mesh, *face.lift([(u, min(ys)), (u, max(ys))], -reveal + .055), .016, "iron", 4)
        for v in np.arange(z + .32, z + height - width / 2 + .05, .23):
            rod(face.mesh, *face.lift([(x - width / 2 + .14, v), (x + width / 2 - .14, v)], -reveal + .07),
                .018, "iron", 4)


def door(face, x):
    opening(face, x, .48, 1.64, 2.35, "round", panel="oak", reveal=.26)
    for i in range(-4, 5):
        dx = i * .13
        h = 1.39 + math.sqrt(.66 ** 2 - dx ** 2)
        face.relief(arch(x + dx, .65, .121, h, "square"), -.227, "oak", -.26)
    for height in (.96, 2.07):
        face.relief(arch(x - .1, height, 1.10, .062, "square"), -.195, "iron", -.24)
        for dx in (-.58, -.32, 0, .32):
            rod(face.mesh, *[face.lift([(x + dx, height + .031)], d)[0] for d in (-.20, -.175)], .017, "brass")
    face.relief(arch(x + .52, 1.45, .054, .22, "square"), -.187, "brass", -.23)
    face.relief(arch(x + .44, 1.58, .18, .026, "square"), -.12, "brass", -.20)
    face.ledge(x, .45, 1.70, .2, .28, "plinth")


def buttress(face, x, base, width=.98, depth=1.1):
    face.ledge(x, base, width, 5.19 - base, depth, "lime")
    top = 6.24
    for sign in (-1, 1):
        u = x + sign * width / 2
        cap = [face.lift([(u, z)], d)[0] for z, d in ((5.19, 0), (5.19, depth), (top, 0))]
        face.mesh.face(cap[::-sign], "lime")
    a, b = x - width / 2 - .05, x + width / 2 + .05
    low = face.lift([(a, 5.15), (b, 5.15)], depth + .08)
    high = face.lift([(b, top), (a, top)], 0)
    roof(face.mesh, [*low, *high])
    face.ledge(x, 5.04, width + .12, .11, depth + .06, "trim")


def gable(mesh, east):
    # The five steps belong to the Maiselova end only. The east wall has
    # a continuous rake and recessed Gothic tracery around the attic door.
    a, b = HALL[[1, 2] if east else [3, 0]]
    width = np.linalg.norm(b - a)
    half = width / 2
    wall = plane_at(mesh, (a + b) / 2, (b - a) / width, width, -.55 if east else 3.35, 7.65)
    centre = half
    if east:
        for x in (-2.56, 2.56):
            opening(wall, centre + x, 3.98, 1.46, 1.46, "oculus", reveal=.44)
        # The ladder intentionally starts well above the pavement.
        for z in np.arange(2.94, 8.15, .32):
            rungs = [wall.lift([(centre + x, z)], d)[0] for x, d in ((-1.10, 0), (-1.10, .19),
                                                                         (-.68, .19), (-.68, 0))]
            for start, end in zip(rungs, rungs[1:]):
                rod(mesh, start, end, .018, "iron", 5)
        wall.bands.append((-.55, .4, "plinth"))
    else:
        for x in (-2.48, 2.48):
            opening(wall, centre + x, 3.74, 1.35, 2.44, "pointed", reveal=.46)
    buttress(wall, centre, -.38 if east else 3.6)
    wall.finish("lime")
    wall.ledge(centre, 7.46, width + .12, .12, .115, "sandstone")
    wall.ledge(centre, 7.58, width + .16, .08, .14, "lead")

    if east:
        top = [(width, 7.65), (centre + .13, 19.15), (centre - .13, 19.15), (0, 7.65)]
    else:
        steps = [(width, 7.65)]
        for i in range(5):
            # Each horizontal ledge clears the tiles behind it.
            h = 10.1 + 2.13 * i
            steps.extend([(steps[-1][0], h), (width - (i + 1) * width / 11, h)])
        steps.append((steps[-1][0], 19.63))
        top = steps + [(width - x, h) for x, h in reversed(steps)]
    wall.shape = Polygon(top)
    wall.bands, wall.cuts = [], []
    outline = np.array(top)
    wall.strip(outline, outline, -.34, 0, "burnt-brick")
    # The back is visible above the roof on both sides of the raised parapet.
    rear = Plane(mesh, wall.lift(outline[::-1], -.34))
    rear.finish("brick")
    if east:
        for dx, w, h in [(-3.92, 1.19, 2.30), (-2.24, 1.6, 5.58), (0, 1.92, 8.96),
                         (2.24, 1.6, 5.58), (3.92, 1.19, 2.30)]:
            x = centre + dx
            outer = arch(x, 7.72, w, h, "pointed")
            inner = arch(x, 7.81, w - .22, h - .26, "pointed")
            wall.strip(outer, outer, 0, .14, "burnt-brick")
            wall.strip(outer, inner, .14, .14, "cap-clay")
            wall.strip(inner, inner, .14, 0, "burnt-brick")
            if dx:
                opening(wall, x, 7.96, .64, h * .53, "pointed", reveal=.17, panel="shadow")
        opening(wall, centre, 7.84, 1.18, 2.16, "pointed", reveal=.21, panel="oak")
        opening(wall, centre, 13.0, .57, 1.5, "pointed", reveal=.21, panel="shadow")
    else:
        for i in range(-4, 5):
            x = centre + i * 1.06
            h = min(9.70, 10.0 - 1.94 * abs(i))
            wall.ledge(x, 7.65, .21, h, .17, "burnt-brick")
            wall.ledge(x, 7.65 + h, .34, .12, .22, "cap-clay")
        for i in range(-4, 4):
            wall.ledge(centre + (i + .5) * 1.06, 15.72 - 1.94 * abs(i + .5), .9, .13, .12, "burnt-brick")
        for x in (-.53, .53):
            opening(wall, centre + x, 8.56, .53, 1.2, "square", reveal=.21, panel="shadow")
    wall.finish("brick")


def roof(mesh, corners):
    pts = np.array(corners)
    if np.cross(pts[1] - pts[0], pts[2] - pts[0])[2] < 0:
        pts = pts[::-1]
    if not Polygon(pts[:, :2]).is_valid:
        raise ValueError(f"Crossed roof edges: {corners}")
    # A backing closes hairline cracks between separately quantized UV repeats.
    mesh.face(pts - [0, 0, .04], "oak")
    Plane(mesh, pts).finish("round-ended-clay")


def dormer(mesh, x, north):
    # Small slatted vents under swept tile hoods on both pitches.
    sign = 1 if north else -1
    slope = (5.88 if north else 6.19) / 11.30
    def at(u, z, depth=0):
        return [x + u, sign * (slope * (18.9 - z) + depth), z]

    z, h = 9.41, 10.02
    y = at(0, z)[1]
    panel = plane_at(mesh, (x, y), (-sign, 0), 1.13, z - .02, h)
    panel.finish("shadow")
    for v in np.arange(z + .035, h, .09):
        panel.ledge(.565, v, 1.12, .039, .035, "lead")
    for p in (0, .565, 1.13):
        panel.ledge(p, z - .02, .055, h - z + .02, .06, "oak")
    for u in (-.565, .565):
        pts = [at(u, z), at(u, h, slope * (h-z)), at(u, h)]
        mesh.face(pts if sign * u > 0 else pts[::-1], "oak")
    d = slope * (h - z) + .1
    roof(mesh, [at(-.68, h, d), at(.68, h, d), at(.68, 11.10, -.03), at(-.68, 11.10, -.03)])
    rod(mesh, at(-.68, h, d), at(.68, h, d), .046, "cap-clay")


def hall(mesh):
    for east in (True, False):
        gable(mesh, east)
    for north in (True, False):
        a, b = HALL[[2, 3] if north else [0, 1]]
        length = np.linalg.norm(b - a)
        face = plane_at(mesh, (a + b) / 2, (b - a) / length, length, 3.35, 7.65)
        for offset in (-5.85, -2.04, 2.04, 5.85):
            opening(face, length / 2 + offset, 3.82 if north else 4.12, 1.26,
                    2.55 if north else 2.27, "pointed", reveal=.47)
        for offset in (-3.82, 3.82):
            buttress(face, length / 2 + offset, 3.65)
        face.finish("lime")
        # Copper gutter and standoffs, with rainwater pipes dropping onto the low roofs.
        face.ledge(length / 2, 7.46, length, .18, .13, "trim")
        gutter = face.lift([(-.04, 7.59), (length + .04, 7.59)], .20)
        rod(mesh, *gutter, .097, "lead", 8)
        for x in np.linspace(.31, length - .31, 16):
            rod(mesh, face.lift([(x, 7.29)])[0], face.lift([(x, 7.56)], .22)[0], .022, "iron", 4)
        for x in (.22, length - .22):
            rod(mesh, *face.lift([(x, 3.76), (x, 7.62)], .14), .071, "lead")
        lo = face.lift([(.1, 7.60), (length - .1, 7.60)], .21)
        hi = [[7.99, 0., 18.9], [-7.82, 0., 18.9]]
        roof(mesh, [*lo, *(hi[::-1] if north else hi)])
        for x in (-3.38, 3.38):
            dormer(mesh, x, north)
    rod(mesh, *hi, .12, "cap-clay", 10)


def aisles(mesh):
    # A warped hipped roof wraps around the hall. Preserve the folds between
    # the IPR triangles and lay a raised run of ridge tiles along each hip.
    sw, se, corner, recess, tip, ne, nw = OUTER
    left = [-8.28, -6.00, 4.06]
    right = [6.67, -5.97, 4.40]
    rear_left = [-7.39, 5.68, 3.77]
    rear_right = [7.63, 5.65, 3.79]
    for outer, inner in [([sw, se], [left, right]), ([nw, sw], [rear_left, left]),
                         ([ne, nw], [rear_right, rear_left]), ([tip, ne], [recess, rear_right])]:
        roof(mesh, [*outer, inner[0]])
        roof(mesh, [*inner, outer[1]])
        rod(mesh, outer[0], inner[0], .087, "cap-clay")
    roof(mesh, [se, corner, right])
    rod(mesh, nw, rear_left, .087, "cap-clay")
    # The short triangular return closes the east end of the south lean-to.
    mesh.face([right, corner, [8.35, -5.96, 4.4]], "lime")

    for i, (a, b) in enumerate(zip(OUTER, np.roll(OUTER, -1, axis=0))):
        if i == 2:  # bare east end of the prayer hall
            continue
        width = np.linalg.norm(b[:2] - a[:2])
        wall = Plane(mesh, np.array([[*a[:2], -.65], [*b[:2], -.65], b, a]))
        wall.bands.append((-.65, .79 if i in (0, 6) else .44, "plinth"))
        if i == 0:
            # Červená's entrance sits at the end of the little OSM approach
            # way. Continue the front into a pitched hood over the arch.
            x = 3.24
            edge = np.interp(x, [0, width], [a[2], b[2]])
            wall.shape = wall.shape.union(Polygon([(x - 1.40, edge - .2), (x + 1.40, edge - .2),
                                                   (x, 3.67)]))
            door(wall, x)
            for dx in (-1.4, 1.4):
                rim = wall.lift([(x + dx, edge - .08), (x, 3.68)], .18)
                end = wall.lift([(x, 3.68), (x + dx, edge - .08)], -2.93)
                roof(mesh, [*rim, *end])
                rod(mesh, *rim, .072, "cap-clay")
            for u in (6.43, 9.72, 13.00, 16.25, 19.58):
                opening(wall, u, 1.23, 1.04, 1.19, "square", bars=True)
        elif i in (1, 3):
            opening(wall, width * .50, .79, 1.23, 1.48, "round", bars=True)
        elif i == 4:
            for u in (1.90, 4.76, 7.72):
                opening(wall, u, .73, .94, 1.31, "square", bars=True)
        elif i == 5:
            for u in (1.93, 5.47, 8.97, 12.64, 16.53):
                opening(wall, u, 1.07, 1.76, 1.28, "round", bars=True)
        else:
            for u in (1.32, 4.77, 8.17, 11.57, 14.97, 18.56):
                opening(wall, u, 1.13, 1.01, 1.12, "square", bars=True)
        wall.finish("lime")
        for p, q in ((0, 1.96), (4.52, width)) if i == 0 else ((0, width),):
            start, end = [a + (b - a) * (d / width) for d in (p, q)]
            rod(mesh, start, end, .095, "cap-clay", 8)
            rod(mesh, start - [0, 0, .15], end - [0, 0, .15], .08, "trim", 6)


if __name__ == "__main__":
    atlas = textures()
    mesh = Building(atlas)
    hall(mesh)
    aisles(mesh)
    mesh.save(ROOT / f"public/city-landmarks/{NAME}.glb", "Staronová synagoga",
              "Survey © IPR Praha, CC BY 4.0. Custom exterior: Streets of Prague.")
    place_native(NAME, atlas, CENTRE, ANGLE, BASE, OUTER[:, :2])
