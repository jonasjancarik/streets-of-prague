"""Petřín, Chapel of the Holy Sepulchre. The lantern defines the local origin."""

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from shapely.geometry import Polygon

ROOT = Path(__file__).resolve().parents[2]
for lib in ["pipeline", "assets/old-town-square", "assets/prague-castle", "assets/national-theatre"]:
    sys.path.insert(0, str(ROOT / lib))

from craft import Atlas, Building, band, lathe, rod
from masonry import Plane, arch, plane_at
from materials import SCALE
from native_placement import place_native

NAME = "petrin-holy-sepulchre"
CENTRE = np.array([-5008.49, 2651.12])
ANGLE = -.148
BASE = 322.57
# OSM way 159388513. Keep the two paths beside the pilasters open.
OUTLINE = np.array([
    [-2.67, 3.40], [-2.64, 6.31], [2.34, 6.30], [2.35, 3.64],
    [2.78, 3.64], [2.81, -.10], [2.02, -1.97], [.75, -3.1],
    [-1.31, -3.14], [-2.58, -1.88], [-3.13, -.12], [-3.09, 3.41],
])
TAU = math.tau
FRONT = 6.3
CX = -.15
EAVES = 5.86


def textures():
    # The grooves are incised into the limewash to imitate masonry courses.
    lime = Image.new("RGB", (192, 192), (232, 228, 213))
    d = ImageDraw.Draw(lime)
    for i, joints in enumerate([(12, 88, 153), (52, 126), (19, 103), (61, 134)]):
        y = 48 * i
        for offset, colour in [(0, (178, 169, 155)), (1, (248, 243, 229))]:
            d.line((0, y + offset, 191, y + offset), colour)
            for x in joints:
                d.line((x + offset, y + 2, x + offset, y + 47), colour)
    SCALE["incised-limewash"] = (2.24, 2.24)
    return Atlas(512, {"incised-limewash": lime}, {
        "ivory": (238, 233, 217), "cream": (221, 212, 189), "render": (206, 195, 175),
        "plinth": (140, 132, 117), "sandstone": (195, 165, 128),
        "pale-stone": (213, 192, 160), "granite": (150, 145, 137),
        "shadow": (32, 29, 26), "door-wood": (89, 61, 45), "iron": (47, 47, 46),
        "brass": (183, 142, 68), "gold": (238, 185, 71), "patina": (120, 166, 147),
        "dark-copper": (75, 120, 105), "lead": (96, 101, 99),
    })


def star(x, y, radius, count=5, depth=.43):
    angles = np.arange(2 * count) * math.pi / count + math.pi / 2
    return (x, y) + np.column_stack((np.cos(angles), np.sin(angles))) * (
        radius * np.tile([1., depth], count)[:, None]
    )


def grille(wall, u):
    # A setback in the portal reveals a divided timber door behind the grille.
    outer = arch(u, -.08, 1.64, 2.83, "pointed")
    opening = arch(u, -.08, 1.34, 2.59, "pointed")
    wall.cuts.append(Polygon(outer))
    wall.strip(outer, outer, 0, .084, "cream")
    wall.strip(outer, opening, .084, .097, "pale-stone")
    wall.strip(opening, opening, .097, -.38, "sandstone")
    wall.fill(Polygon(opening), "shadow", -.38)
    for sign in (-1, 1):
        cx = u + sign * .312
        wall.relief(arch(cx, .035, .6, 1.55, "square"), -.348, "door-wood", -.38)
        for h in (.18, .86):
            wall.relief(arch(cx, h, .42, .53, "square"), -.33, "shadow", -.348)
            wall.relief(arch(cx, h + .037, .36, .45, "square"), -.306, "door-wood", -.33)
    for x in np.linspace(u - .58, u + .58, 9):
        z = np.interp(x, opening[2:, 0][::-1], opening[2:, 1][::-1])
        rod(wall.mesh, *wall.lift([(x, .04), (x, z)], -.08), .019, "iron")
    for z in (.17, .88, 1.54, 1.93):
        half = np.interp(z, opening[2:9, 1], opening[2:9, 0]) - u
        rod(wall.mesh, *wall.lift([(u - half, z), (u + half, z)], -.07), .025, "iron")
    band(wall.mesh, CX, FRONT - .06, 1.61, .66, -.36, .40, "granite")


def entrance(wall):
    u = 2.49
    grille(wall, u)
    for side in (-1, 1):
        x = u + side * 1.58
        # Low stone seats and stepped feet either side of the door.
        for dx in (-.43, .43):
            wall.ledge(x + dx, -.49, .24, .81, .39, "plinth")
        wall.ledge(x, .32, 1.31, .144, .48, "granite")
        for z in (1.29, 1.81, 2.33):
            wall.ledge(x + side * .06, z, 1.69, .082, .061, "ivory")
        for dx in (-.24, 0., .24):
            for dz in (-.24, 0., .24):
                a, b = x + dx, 4.35 + dz
                wall.ledge(a, b - .09, .04, .18, .047, "cream")
                wall.ledge(a, b + .012, .15, .043, .052, "cream")
    # Three relief seals framed by dentils, below the two fields of crosses.
    for x, z, w, h in [(u, 3.93, 1.14, 1.62), (u - 1.58, 3.26, 1., .86),
                        (u + 1.58, 3.26, 1., .86)]:
        for sign in (-1, 1):
            wall.ledge(x + sign*w/2, z - h/2, .081, h, .068, "cream")
            wall.ledge(x, z + sign*h/2 - .047, w + .1, .094, .068, "cream")
            for dx in np.linspace(-w/2, w/2, 10):
                wall.ledge(x + dx, z + sign*h/2 - .035, .068, .07, .099, "cream")
        wall.relief(star(x, z, .24 * h, 8, .64), .06, "cream")
        wall.relief(star(x, z, .20 * h, 8, .64), .082, "ivory", .06)

def emblem(wall, u, i):
    # The animal and leaf panels are simplified to low-relief silhouettes.
    z = 3.37
    if i in (0, 8):
        wall.ledge(u, z - .36, .083, .71, .05, "cream")
        wall.ledge(u, z + .071, .45, .087, .055, "cream")
    elif i in (1, 5):
        for dx, dz in [(-.175, .1), (.175, .1), (0., -.17)]:
            wall.relief(star(u + dx, z + dz, .149), .067, "cream")
    elif i == 3:
        for j in range(3):
            wall.ledge(u, z + j * .23 - .28, .18, .18, .052, "cream")
    elif i == 6:
        shape = np.array([[-.31, .15], [-.18, .08], [.12, .09], [.19, .23], [.24, .12],
                          [.35, .08], [.18, .01], [.15, -.17], [.11, -.17], [.08, -.04],
                          [-.13, -.09], [-.25, -.18], [-.16, -.01]])
        wall.relief(shape + (u, z), .062, "cream")
    else:
        wall.relief(star(u, z, .33, {2: 6, 4: 8, 7: 9}[i], .58), .058, "cream")


def chapel(mesh):
    # Walk clockwise as seen from the entrance, from west around the apse.
    arc = np.array([
        [-2.84, 3.48], [-2.84, 1.71], [-2.84, -.08], [-2.43, -1.65],
        [-1.08, -2.83], [.65, -2.83], [1.93, -1.85], [2.54, -.08],
        [2.54, 1.71], [2.54, 3.48],
    ])
    outline = np.vstack([arc, [2.34, 3.48], [2.34, FRONT], [-2.64, FRONT], [-2.64, 3.48]])
    for i, (a, b) in enumerate(zip(outline, np.roll(outline, -1, axis=0))):
        length = np.linalg.norm(b - a)
        u = length / 2
        wall = plane_at(mesh, (a + b) / 2, (b - a) / length, length, -2.2, EAVES)
        if i < 9:
            wall.bands.append((-2.2, .79, "plinth"))
            wall.ledge(u, .71, length, .165, .17, "sandstone")
            outer = arch(u, 3.93, length + .009, 1.24, "pointed")
            inner = arch(u, 3.93, length - .26, 1.063, "pointed")
            wall.strip(outer, inner, .112, .117, "pale-stone")
            wall.strip(inner, inner, .117, .0, "cream")
            wall.strip(outer, outer, 0., .112, "ivory")
            emblem(wall, u, 8 - i)
        else:
            wall.bands.append((-2.2, .19, "plinth"))
            if i == 11:
                entrance(wall)
        wall.finish("incised-limewash")
        # Cornice wraps the small returns as well as the long walls.
        for z, h, depth, colour in [(5.44, .09, .084, "cream"), (5.53, .18, .113, "ivory"),
                                    (5.71, .089, .17, "pale-stone"), (5.799, .08, .184, "dark-copper")]:
            wall.ledge(u, z, length + .125, h, depth, colour)
    for i, (x, y) in enumerate(arc):
        lathe(mesh, x, y, [(.84, .213), (1., .213), (1.09, .14)], "sandstone", 8)
        lathe(mesh, x, y, [(1.076, .152), (1.22, .136), (3.68, .122),
                           (3.75, .16), (3.84, .17), (3.97, .24)],
              "sandstone" if i % 3 else "pale-stone", [8, 12, 6, 4, 10][i % 5], math.pi / 4)
    Plane(mesh, np.column_stack((outline, np.full(len(outline), EAVES)))).finish("patina")
    for x in np.linspace(-2.39, 2.09, 9):
        band(mesh, x, 3.88, .036, 4.80, EAVES, .038, "dark-copper")


def lantern(mesh):
    # IPR Praha records the six sides of the lantern and the peak of the cap.
    phase = np.arange(6) * TAU / 6
    ring = np.column_stack((np.cos(phase), np.sin(phase)))
    lathe(mesh, 0, 0, [(5.84, 2.52), (5.99, 2.55), (6.11, 2.41)], "cream", 6)
    for p, q in zip(ring, np.roll(ring, -1, axis=0)):
        for distance in (1.99, 2.35):
            x, y = p * distance
            lathe(mesh, x, y, [(6.08, .214), (6.23, .216), (6.28, .16), (6.38, .145),
                               (7.94, .132), (8.02, .156), (8.11, .143), (8.24, .218),
                               (8.37, .231)], "sandstone", 10)
            lathe(mesh, x, y, [(6.55, .141), (6.59, .168), (6.66, .167), (6.71, .14)],
                  "pale-stone", 10)
        # Through arches with a soffit and both interior and exterior faces.
        a, b = 2.51 * p, 2.51 * q
        wall = plane_at(mesh, (a + b) / 2, q - p, 2.51, 8.33, 9.32)
        opening = arch(1.255, 7.77, 1.79, 1.33, "round")
        panel = wall.shape.difference(Polygon(opening))
        wall.fill(panel, "ivory")
        inner = plane_at(mesh, (a + b) / 2 - wall.normal[:2] * .62,
                         p - q, 2.51, 8.33, 9.32)
        inner.fill(panel, "cream")
        # Clip the arched reveal to the spring line of the lintel.
        line = np.array(panel.exterior.coords)[:-1]
        for c, d in zip(line, np.roll(line, -1, axis=0)):
            if max(c[1], d[1]) < 9.31 and abs(c[0] - d[0]) > .001:
                mesh.face([*wall.lift([c, d]), *wall.lift([d, c], -.62)], "pale-stone")
    # Cap the underside so looking up through a column pair reveals the vault.
    mesh.face([(*p, 9.31) for p in (ring * 2.57)[::-1]], "cream")
    lathe(mesh, 0, 0, [(9.29, 2.53), (9.34, 2.64), (9.43, 2.64), (9.48, 2.69)], "ivory", 6)
    profile = [(9.47, 2.72), (9.57, 2.68), (9.71, 2.36), (10.06, 2.13),
               (10.55, 1.96), (10.98, 1.55), (11.32, .94), (11.46, .30)]
    # The round copper brim projects past the hexagonal arcade. Close its
    # underside so the sky cannot show through from the north footway.
    mesh.face([(2.72 * math.cos(a), 2.72 * math.sin(a), 9.47)
               for a in -np.arange(24) * TAU / 24], "dark-copper")
    lathe(mesh, 0, 0, profile, "patina", 24)
    for x, y in ring:
        for (z, r), (h, s) in zip(profile, profile[1:]):
            rod(mesh, (x*r, y*r, z), (x*s, y*s, h), .032, "dark-copper", 5)
    lathe(mesh, 0, 0, [(11.43, .28), (11.51, .1), (11.64, .22),
                       (11.79, .19), (11.91, .048), (12.04, .045)], "gold", 12)
    points = [(.37*math.sin(a), 0., 12.36 - .37*math.cos(a))
              for a in np.linspace(-2.21, 2.21, 17)]
    for i, (a, b) in enumerate(zip(points, points[1:])):
        rod(mesh, a, b, .019 + .007 * min(i, 15-i), "gold")
    rod(mesh, (0, 0, 11.99), (0, 0, 12.56), .021, "brass")
    finial = plane_at(mesh, (0, .03), (-1, 0), .54, 12.19, 12.85)
    finial.relief(star(.27, 12.53, .242, 6), .016, "gold", -.07)
    reverse = plane_at(mesh, (0, -.04), (1, 0), .54, 12.19, 12.85)
    reverse.fill(Polygon(star(.27, 12.53, .242, 6)), "gold")


if __name__ == "__main__":
    atlas = textures()
    mesh = Building(atlas)
    chapel(mesh)
    lantern(mesh)
    mesh.save(ROOT / f"public/city-landmarks/{NAME}.glb", "Kaple Božího hrobu",
              "Survey © IPR Praha, CC BY 4.0. Custom exterior: Streets of Prague.")
    place_native(NAME, atlas, CENTRE, ANGLE, BASE, OUTLINE)
