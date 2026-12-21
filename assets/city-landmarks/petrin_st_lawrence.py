"""St Lawrence on Petřín. Rebuild with the pipeline environment.

The main ridge runs along local X. The towers face north across the path
towards the Mirror Maze. Metre sections from IPR Praha tile 49_62.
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

from craft import Atlas, Building, band, lathe, rect, rod
from masonry import Plane, arch, plane_at
from materials import SCALE
from native_placement import place_native
from historic_roofs import rounded_tiles

NAME = "petrin-st-lawrence"
BASE = 324.
CENTRE = np.array([-4974., 2606.])
ANGLE = .087
TAU = math.tau
WEST, EAST = -5.17, 5.77
X, Y = .30, 2.12
OUTLINE = np.array([
    [-15.36, -3.94], [5.37, -8.65], [8.32, -8.18], [8.23, -2.46], [14.22, -2.36],
    [14.22, -1.31], [15.10, -1.06], [15.9, .32], [16.21, 1.8], [16.06, 3.22],
    [15.06, 4.57], [13.5, 5.32], [13.46, 6.34], [8.04, 6.34], [8.02, 9.26],
    [3.49, 9.2], [1.50, 10.74], [0.2, 10.93], [-1.25, 10.58], [-2.92, 9.05],
    [-7.46, 9.], [-7.43, 6.36], [-15.35, 6.36],
])


def replacement_outline():
    # Follow the survey's small notch under the southeast eave. Two taller
    # neighbours share these walls, including coincident triangle centroids.
    # Inset only the party walls by twice the placement tolerance so the
    # original masonry stays closed where it rises above the church roof.
    perimeter = np.insert(OUTLINE, 2, [5.54, -7.47], axis=0)
    perimeter[1:5, 0] -= .16
    perimeter[4:6, 1] += .16
    return perimeter


def textures():
    pane = Image.new("RGB", (96, 160), (55, 59, 61))
    draw = ImageDraw.Draw(pane)
    for i in range(6):
        for j in range(10):
            paint = [(70, 77, 80), (85, 82, 77), (76, 80, 84), (89, 84, 76)]
            draw.rectangle((16*i+1, 16*j+1, 16*i+15, 16*j+15), paint[(3*i+7*j) % 4])
    SCALE["round-ended-clay"] = (2.82, 2.86)
    return Atlas(512, {"pane": pane, "round-ended-clay": rounded_tiles()}, {
        "rose-render": (201, 127, 102), "pale-lime": (220, 151, 123),
        "deep-stucco": (171, 92, 76), "niche-lime": (228, 185, 153),
        "sandstone": (174, 143, 126), "plinth": (122, 102, 90),
        "oak": (81, 50, 37), "dark-oak": (56, 38, 29),
        "bronze": (93, 73, 56), "copper": (99, 145, 128),
        "dark-patina": (62, 92, 81), "lead": (77, 76, 73),
        "iron": (48, 48, 48), "gilt": (223, 172, 80), "shadow": (26, 22, 21),
        "ridge-clay": (161, 82, 53), "carved": (156, 125, 102),
    })


def face_at(mesh, a, b, low, high):
    a, b = np.array(a), np.array(b)
    length = np.linalg.norm(b - a)
    return plane_at(mesh, (a + b) / 2, (b - a) / length, length, low, high), length


def light(f, u, z, w=1.48, h=2.4, *, depth=.29, louvres=False):
    if not f.opening(u, z, w, h, style="round", trim="pale-lime", frame=.104,
                     depth=depth, infill="shadow" if louvres else "pane"):
        raise ValueError(f"Window outside wall at {u}, {z}")
    f.ledge(u, z - .078, w + .19, .104, .145, "sandstone")
    r = w / 2 - .11
    spring = z + h - .11 - r
    if louvres:
        for v in np.arange(z + .18, z + h - .18, .155):
            radius = math.sqrt(max(.01, r*r - max(0, v - spring)**2))
            f.relief(arch(u, v, radius * 2, .073, "square"), -.138, "dark-oak", -depth)
    else:
        for dx in [-r / 2, 0, r / 2]:
            a, b = f.lift([(u + dx, z + .11), (u + dx, spring + math.sqrt(r*r - dx*dx))], -depth + .04)
            rod(f.mesh, a, b, .021, "iron", 4)
        for v in np.linspace(z + .48, spring, 3):
            rod(f.mesh, *f.lift([(u - r, v), (u + r, v)], -depth + .044), .025, "iron", 4)


def door(f, u, z, width=1.53):
    f.opening(u, z, width, 2.72, trim="sandstone", frame=.155, infill="dark-oak")
    for dx in [-.29, .29]:
        for y in [z + .34, z + 1.48]:
            f.relief(arch(u + dx, y, .49, .9, "square"), -.237, "oak", -.28)
    f.relief(arch(u - .086, z + 1.24, .12, .04, "square"), -.165, "gilt", -.28)
    f.ledge(u, z - .024, width + .15, .12, .22, "sandstone")


def pilaster(f, u, z, top, width=.42):
    f.ledge(u, z, width, top - z, .118, "rose-render")
    for v, h, extra in [(z, .24, .14), (z + .24, .11, .065),
                         (top - .36, .12, .05), (top - .24, .24, .14)]:
        f.ledge(u, v, width + extra, h, .20, "pale-lime")


def cornice(f, length, top):
    for y, h, depth, material in [(-.56, .12, .13, "deep-stucco"), (-.44, .19, .19, "pale-lime"),
                                 (-.25, .085, .27, "rose-render"), (-.165, .165, .34, "pale-lime")]:
        f.ledge(length / 2, top + y, length + 2 * depth, h, depth, material)


def cross(mesh, x, y, z, scale):
    lathe(mesh, x, y, [(z, .038), (z + .12, .157), (z + .24, .185), (z + .39, .061)], "gilt", 8)
    base = np.array([x, y, z + .91 * scale])
    for i in range(8):
        a = i * TAU / 8
        delta = np.array([math.cos(a), 0, math.sin(a)]) * scale
        rod(mesh, base, base + delta * (.61 if i % 2 == 0 else .35), .035 if i % 2 == 0 else .018, "gilt", 5)
    rod(mesh, (x, y, z + .22), base, .038, "gilt")
    for pos in [(0, 0, .52), (.52, 0, 0), (-.52, 0, 0)]:
        p = base + np.array(pos) * scale
        lathe(mesh, p[0], y, [(p[2] - .07, .023), (p[2], .064), (p[2] + .07, .023)], "gilt", 6)


def copper_cap(mesh, x, y, profile, ribs=12):
    # The upper lanterns and cornice overhangs are visible from below.
    z, r = profile[0]
    mesh.face([(x + r * math.cos(a), y + r * math.sin(a), z)
               for a in -np.arange(ribs) * TAU / ribs], "dark-patina")
    lathe(mesh, x, y, profile, "copper", ribs)
    for a in np.arange(ribs) * TAU / ribs:
        line = [(x + r * math.cos(a), y + r * math.sin(a), z) for z, r in profile]
        for p, q in zip(line, line[1:]):
            rod(mesh, p, q, .026, "dark-patina", 4)


def belfry(mesh, x):
    y = 6.73
    corners = rect(x, y, 4.47, 4.7)
    for i, (a, b) in enumerate(zip(corners, np.roll(corners, -1, axis=0))):
        f, w = face_at(mesh, a, b, 8.86, 17.14)
        light(f, w / 2, 12.35, 1.56, 2.74, depth=.43, louvres=True)
        for u in [.246, w - .246]:
            pilaster(f, u, 10.76, 16.8, .39)
        f.ledge(w / 2, 10.56, w + .27, .16, .17, "deep-stucco")
        cornice(f, w, 17.14)
        f.finish("rose-render")
        if i == 2:
            f, w = face_at(mesh, a, b, -.68, 9.35)
            light(f, w / 2, 4.31, 1.59, 2.73)
            for u in [.33, w - .33]:
                pilaster(f, u, .49, 9., .49)
            if x < 0:
                door(f, w / 2, .72)
            else:
                f.ledge(w / 2, .89, 1.43, 2.54, .024, "deep-stucco")
            cornice(f, w, 9.35)
            f.bands.append((-.68, .68, "plinth"))
            f.finish("rose-render")
        elif i == (3 if x < 0 else 1):
            f, w = face_at(mesh, a, b, -.68, 9.35)
            cornice(f, w, 9.35)
            f.bands.append((-.68, .68, "plinth"))
            f.finish("rose-render")
    # Bell-shaped cap over a flared square skirt. Four broad scallops at the eaves.
    n = 24
    rings = []
    for z, r, flare, square in [(17.16, 2.71, .31, True), (17.55, 2.06, .15, True),
                                (17.86, 1.76, 0., False)]:
        ring = []
        for a in np.arange(n) * TAU / n:
            c, s = math.cos(a), math.sin(a)
            radius = r / max(abs(c), abs(s)) if square else r
            ring.append((x + radius*c, y + radius*s, z + flare * max(0., math.cos(a*4))))
        rings.append(ring)
    for lo, hi in zip(rings, rings[1:]):
        for i in range(n):
            j = (i + 1) % n
            mesh.face([lo[i], lo[j], hi[j], hi[i]], "copper")
            if i % 2 == 0:
                rod(mesh, lo[i], hi[i], .028, "dark-patina", 4)
    # Fold the metal down over the cornice, including the four raised scallops.
    base = [(a, b, 17.12) for a, b, _ in rings[0]]
    mesh.face(base[::-1], "dark-patina")
    for i, a in enumerate(base):
        j = (i + 1) % n
        mesh.face([a, base[j], rings[0][j], rings[0][i]], "dark-patina")
    # Join the 24-sided skirt to the twelve-sided bulb without daylight slits.
    for i in range(0, n, 2):
        mesh.face([rings[-1][i], rings[-1][i+1], rings[-1][(i+2) % n]], "copper")
    copper_cap(mesh, x, y, [(17.86, 1.76), (18.35, 1.96), (18.94, 1.83),
                            (19.48, 1.36), (19.78, .93), (20., .91)], 12)
    # Freestanding columns, capitals and a suspended bell visible through the gaps.
    for a in np.arange(8) * TAU / 8:
        u, v = x + .764 * math.cos(a), y + .764 * math.sin(a)
        lathe(mesh, u, v, [(19.98, .15), (20.18, .11), (21.34, .095), (21.56, .15)], "dark-patina", 6)
    lathe(mesh, x, y, [(20.35, .50), (20.46, .414), (21.01, .28), (21.14, .106), (21.65, .06)], "bronze", 10)
    copper_cap(mesh, x, y, [(21.5, 1.06), (21.72, .76), (22.08, .96),
                            (22.51, .93), (22.87, .46), (23.17, .11), (23.63, .047)], 8)
    cross(mesh, x, y, 23.62, .83)

def dome(mesh):
    # Radial UVs keep the cut courses level around the crossing. Reduce the
    # row width towards the drum so the clay does not stretch into stripes.
    profile = [(10.5, 6.42), (11.98, 5.86), (13.7, 5.31), (15.25, 4.30), (16.15, 3.40)]
    count = 48
    for i in range(count):
        a, b = [v * TAU / count for v in (i, i + 1)]
        def point(angle, z, r):
            return X + r * math.cos(angle), Y + r * math.sin(angle), z
        for (z, r), (h, s) in zip(profile, profile[1:]):
            pts = [point(a, z, r), point(b, z, r), point(b, h, s), point(a, h, s)]
            start = (i % 3) / 3
            mesh.face(pts, "round-ended-clay", [(start, .62), (start + 1/3, .62),
                                                 (start + 1/3, 0), (start, 0)])
    # Eight recessed windows alternate with narrow masonry panels.
    lathe(mesh, X, Y, [(15.97, 3.49), (16.29, 3.55), (16.42, 3.24)], "pale-lime", 16)
    drum = [(X + 3.25 * math.cos(a), Y + 3.25 * math.sin(a))
            for a in (np.arange(12) - .5) * TAU / 12]
    for i, (a, b) in enumerate(zip(drum, drum[1:] + drum[:1])):
        wall, w = face_at(mesh, a, b, 16.4, 19.07)
        if i % 3 != 1:
            light(wall, w / 2, 16.58, 1.33, 2.22, depth=.23)
        wall.finish("rose-render")
    lathe(mesh, X, Y, [(18.91, 3.25), (19.1, 3.5), (19.21, 3.7)], "pale-lime", 16)
    copper_cap(mesh, X, Y, [(19.19, 3.79), (19.68, 3.4), (20.36, 2.87),
                            (20.85, 2.19), (21.16, 1.24), (21.35, .57), (21.83, .20)], 24)
    cross(mesh, X, Y, 21.77, .97)
    # Round-headed dormers break the tile silhouette on the long slopes.
    for sign in (-1, 1):
        cy = Y + sign * 6.03
        f = plane_at(mesh, (X, cy), (-sign, 0), 2.64, 12.21, 15.42)
        f.shape = Polygon(arch(1.32, 12.21, 2.64, 3.21, "round"))
        light(f, 1.32, 12.72, 1.61, 2.31, depth=.195)
        f.finish("rose-render")
        rim = arch(1.32, 12.21, 2.64, 3.21, "round")
        f.strip(rim, rim, -2.13, 0., "deep-stucco")
        for a, b in zip(rim[2:], rim[3:]):
            rod(mesh, *f.lift([a, b], .065), .114, "ridge-clay", 6)


def figure(mesh, x, y, z, scale):
    def p(u, v, h):
        return np.array([x, y, z]) + np.array([u, v, h]) * scale
    def body(dx, profile):
        lathe(mesh, x + dx * scale, y, [(z + h * scale, r * scale) for h, r in profile], "bronze", 9)
    body(0, [(0, .31), (.09, .27), (.6, .211), (.92, .17), (1.17, .247), (1.28, .11), (1.34, .067)])
    body(.021, [(1.27, .066), (1.36, .141), (1.50, .146), (1.59, .08), (1.62, .032)])
    for sign in [-1, 1]:
        a, b = p(.19*sign, 0, 1.16), p(.26*sign, .094, .89)
        rod(mesh, a, b, .082 * scale, "bronze")
        rod(mesh, b, p(.071*sign, .21, 1.06), .065 * scale, "bronze")
        rod(mesh, p(.17*sign, .197, .035), p(-.04*sign, .16, .91), .045 * scale, "bronze")


def front(mesh):
    # Concave side bays and a projecting central niche face the park.
    outline = [(3.54, 9.02), (1.58, 10.49), (-.98, 10.49), (-2.94, 9.02)]
    for i, (a, b) in enumerate(zip(outline, outline[1:])):
        wall, w = face_at(mesh, a, b, -.68, 9.37)
        if i == 1:
            wall.opening(w / 2, 2.14, 2.12, 5.32, style="round", trim="pale-lime",
                         frame=.103, depth=.84, infill="niche-lime")
            band(mesh, X, 10.074, 1.35, .95, 2.23, .95, "plinth")
            band(mesh, X, 10.074, 1.49, .99, 3.18, .16, "carved")
            figure(mesh, X, 10.042, 3.34, 1.45)
            for dx, dz in [(.29, 0), (0, .38)]:
                rod(mesh, (X - dx, 10.54, 8.04 - dz), (X + dx, 10.54, 8.04 + dz), .055, "gilt")
        else:
            light(wall, w / 2, 4.1, 1.26, 2.91, depth=.38)
        for u in [.12, w - .12]:
            pilaster(wall, u, .68, 9.12, .23)
        wall.bands.append((-.68, .68, "plinth"))
        cornice(wall, w, 9.37)
        wall.finish("rose-render")
    for a, b in zip(outline, outline[1:]):
        tiles(mesh, [(*a, 9.37), (*b, 9.37), (X, 7.68, 10.24)])
    # A continuous masonry backing closes the joints where the sloped
    # bay, pediment and the foot of the tiled dome meet.
    band(mesh, X, 7.46, 6.69, 3.48, .12, 9.41, "rose-render")
    band(mesh, X, 7.43, 6.62, 2.52, 9.48, 1.32, "rose-render")
    # Curved pediment. The ridge follows a series of short tangent segments.
    gable = plane_at(mesh, (X, 9.53), (-1, 0), 7.2, 9.28, 12.57)
    crest = np.array([[-3.6, 9.32], [-3.1, 9.59], [-2.64, 10.16], [-2.31, 10.97],
                      [-2.19, 11.46], [0., 12.53], [2.19, 11.46], [2.31, 10.97],
                      [2.64, 10.16], [3.1, 9.59], [3.6, 9.32]]) + [3.6, 0]
    profile = Polygon(np.vstack((crest, [7.2, 9.04], [0., 9.04])))
    gable.fill(profile, "rose-render")
    gable.fill(profile, "deep-stucco", -3.32)
    for a, b in zip(crest, crest[1:]):
        p, q = gable.lift([a, b], .095)
        r, s = gable.lift([b, a], -3.32)
        tiles(mesh, [p, q, r, s])
        for height, depth, width in [(0., .12, .11), (-.24, .061, .07)]:
            rod(mesh, *gable.lift([a + [0, height], b + [0, height]], depth), width, "pale-lime")
    for u in [-2.08, 0., 2.08]:
        z = 12.52 if u == 0 else 11.49
        band(mesh, X + u, 9.38, .642, .64, z - .063, .224, "carved")
        figure(mesh, X + u, 9.38, z + .161, .81)
    # Relief cartouche and paired scrolls.
    theta = np.arange(16) * TAU / 16
    for rx, rz, depth, mat in [(.73, .86, .145, "pale-lime"), (.565, .685, .195, "deep-stucco")]:
        gable.relief(np.column_stack((3.6 + rx*np.cos(theta), 10.65 + rz*np.sin(theta))), depth, mat)
    for sign in (-1, 1):
        for i in range(5):
            u = 3.6 + sign * (.82 + .226*i)
            z = 10.72 - .175*i
            gable.relief(arch(u, z, .153, .255, "round"), .116, "pale-lime")

def tiles(mesh, points):
    ring = np.array(points, dtype=float)
    normal = np.cross(ring[1] - ring[0], ring[2] - ring[0])
    if normal[2] < 0:
        ring = ring[::-1]
    mesh.face(ring - [0., 0., .028], "oak")
    Plane(mesh, ring).finish("round-ended-clay")


def nave(mesh):
    # Wall segments follow the separate survey pitches at the adjoining wing.
    spans = [
        ((-15.35, 6.36), (-15.35, -3.94), 9.2, [2.26, 4.64]),
        ((-15.35, -3.94), (5.37, -8.65), 9.96, []),
        ((5.37, -8.65), (8.32, -8.18), 9.35, []),
        ((8.32, -8.18), (8.23, -2.46), 9.9, []),
        ((8.23, -2.46), (14.22, -2.36), 9.2, []),
        ((14.22, -2.36), (14.22, -.82), 9.2, []),
        ((13.46, 4.62), (13.46, 6.34), 9.2, []),
        ((13.46, 6.34), (8., 6.34), 9.2, []),
        ((-7.4, 6.36), (-15.35, 6.36), 9.2, [1.32, 3.78, 6.36]),
    ]
    for i, (a, b, top, windows) in enumerate(spans):
        f, w = face_at(mesh, a, b, -1.32, top)
        for u in windows:
            light(f, u, 4.17, 1.44, 2.85)
        if i == 8:
            door(f, 1.32, .56)
            for u in [.31, w - .33]:
                pilaster(f, u, .57, top - .38)
        elif i == 7:
            # Blind arch on the presbytery and a raised stucco surround.
            f.opening(w / 2, 4.03, 1.81, 3.27, style="round", infill="rose-render",
                      frame=.095, trim="pale-lime", depth=.074)
            for u in [.36, w - .38]:
                pilaster(f, u, .42, top - .38)
        elif i == 0:
            door(f, 3.38, .32)
        f.bands.append((-1.32, .55, "plinth"))
        f.finish("rose-render")
        cornice(f, w, top)
    # Semicircular sanctuary at the east end.
    ring = [(13.25 + 2.96 * math.cos(a), 1.91 + 2.86 * math.sin(a))
            for a in np.linspace(-math.pi/2, math.pi/2, 10)]
    for i, (a, b) in enumerate(zip(ring, ring[1:])):
        f, w = face_at(mesh, a, b, -1.32, 9.2)
        if i in (1, 4, 7):
            light(f, w/2, 4., .91, 3.83)
        f.bands.append((-1.32, .48, "plinth"))
        f.finish("rose-render")
        cornice(f, w, 9.2)
        tiles(mesh, [(*a, 9.18), (*b, 9.18), (12.62, 1.88, 13.41)])
    # North faces and southern intersection of clay roofs. Split long pitches
    # at surveyed hips instead of flattening the skewed garden eave.
    ridge_l, ridge_r = (-15.35, 1.66, 13.45), (12.62, 1.88, 13.41)
    nose, heel = (13.46, 6.34, 9.2), (-15.35, 6.36, 9.2)
    tiles(mesh, [ridge_l, ridge_r, nose])
    tiles(mesh, [ridge_l, nose, heel])
    sw, se = (-15.35, -3.94, 9.96), (5.37, -8.65, 9.35)
    hip = (8.32, -8.18, 9.35)
    c, d = (8.23, -2.46, 9.9), (14.22, -2.36, 9.2)
    pivot = (2.89, -2.52, 12.39)
    for tri in [(ridge_l, sw, pivot), (sw, se, pivot), (se, hip, pivot), (hip, c, pivot),
                (pivot, c, ridge_r), (pivot, ridge_r, ridge_l), (c, d, ridge_r),
                (d, (14.22, -.82, 9.2), ridge_r), ((14.22, -.82, 9.2), (*ring[0], 9.18), ridge_r),
                ((*ring[-1], 9.18), (13.46, 6.36, 9.2), ridge_r)]:
        tiles(mesh, tri)
    for a, b in [(ridge_l, ridge_r), (ridge_r, d), (pivot, hip)]:
        rod(mesh, a, b, .114, "ridge-clay", 8)
    # End gable and single raised vent above the side portal.
    mesh.face([(sw[0], sw[1], 9.16), (-15.35, 6.36, 9.16), ridge_l, sw][::-1], "rose-render")
    band(mesh, -14.56, 1.83, .91, 1.04, 12.53, 1.72, "rose-render")
    band(mesh, -14.56, 1.83, 1.08, 1.21, 14.25, .143, "lead")
    for x, y, z in [(-8.84, -1.46, 11.96), (10.13, -.83, 11.38)]:
        band(mesh, x, y, 1.18, 1.28, z - .84, 1.57, "deep-stucco")
        band(mesh, x, y - .66, .90, .064, z - .07, .66, "shadow")
        for j in range(4):
            band(mesh, x, y - .73, .94, .13, z + .147 * j, .055, "lead")
        band(mesh, x, y, 1.38, 1.44, z + .73, .139, "ridge-clay")


if __name__ == "__main__":
    atlas = textures()
    mesh = Building(atlas)
    nave(mesh)
    front(mesh)
    for centre in (WEST, EAST):
        belfry(mesh, centre)
    dome(mesh)
    mesh.save(ROOT / f"public/city-landmarks/{NAME}.glb", "Katedrální chrám sv. Vavřince",
              "Survey © IPR Praha, CC BY 4.0. Custom exterior: Streets of Prague.")
    place_native(NAME, atlas, CENTRE, ANGLE, BASE, replacement_outline(), padding=.08)
