"""Rotunda sv. Martina, Vyšehrad. Rebuild with the pipeline Python environment.

IPR Praha BD3_Prah_7-2, building _123645. X points toward the apse. The
curved walls fit OSM way 560209917. Survey eave heights are in metres Bpv.
"""

import math
import sys
from pathlib import Path

import numpy as np
import shapely
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter
from shapely.geometry import Point, Polygon, box
from shapely.geometry.polygon import orient

ROOT = Path(__file__).resolve().parents[2]
for lib in ["pipeline", "assets/old-town-square", "assets/prague-castle", "assets/national-theatre"]:
    sys.path.insert(0, str(ROOT / lib))

from craft import Atlas, Building, lathe, rod
from masonry import Plane, arch, polygons
from native_placement import place_native

NAME = "st-martin-rotunda"
CENTRE = np.array([-3153.65, 446.75])
ANGLE = math.radians(11)
BASE = 231.
NAVE = 4.46
APSE = 2.71
EAST = 4.16
TAU = math.tau


def placement(atlas):
    # The survey extrudes the eaves down to the ground. Its off-centre
    # western wall lies outside the masonry fit by up to 68 cm.
    nave = Point(-.28, -.17).buffer(4.82, quad_segs=5)
    apse = Point(3.98, .02).buffer(2.98, quad_segs=4)
    outline = nave.union(apse)
    place_native(NAME, atlas, CENTRE, ANGLE, BASE, np.array(outline.exterior.coords)[:-1])


def opuka():
    """Low, uneven courses of warm grey marlstone with chipped corners."""
    rng = np.random.default_rng(123645)
    y, x = np.indices((256, 256))

    def chipped():
        return gaussian_filter(rng.normal(size=x.shape), 1.1, mode="wrap") * 2.7

    # Warp the mortar seams slightly. All noise wraps at the tile boundaries.
    u = (x + chipped()) % 256
    v = (y + chipped()) % 256
    image = np.full((256, 256, 3), (122., 112., 100.))
    rows = np.linspace(0, 256, 17)
    rows[1:-1] += rng.uniform(-3, 3, 15)
    for lo, hi in zip(rows, rows[1:]):
        lengths = rng.uniform(19, 43, rng.integers(7, 11))
        ends = np.cumsum(lengths * (256 / lengths.sum()))
        phase = (u + rng.uniform(0, 256)) % 256
        index = np.searchsorted(ends, phase)
        dx = np.minimum(phase - np.r_[0, ends][index], ends[index] - phase)
        dy = np.minimum(v - lo, hi - v)
        edge = np.minimum(np.minimum(dx, dy), (dx + dy - 1.65) * .63)
        chips = edge > .77
        stone = rng.normal(0, 17, len(ends))[index]
        tint = rng.normal(0, 8, len(ends))[index]
        tint = np.stack((tint, .3 * tint, -.8 * tint), axis=-1)
        grain = (stone - 20 * (edge < 1.7) + 10 * (v < lo + 3))[:, :, None]
        image[chips] = (np.array((177, 161, 139)) + tint + grain)[chips]
    noise = rng.normal(0, 6, x.shape) + 6 * chipped()
    return Image.fromarray(np.uint8(np.clip(image + noise[:, :, None], 0, 255)))


def barrel_tiles():
    # The long convex caps run straight down the three cones, with the
    # joints in the pans offset half a course from those in the caps.
    y, x = np.indices((192, 192))
    crown = np.cos(TAU * x / 16)
    lap = (y + 8 * (crown < 0)) % 192
    fired = np.random.default_rng(16).normal(0, 11, (12, 12))[lap // 16, (x + 8) % 192 // 16]
    tone = 14 * crown + fired - 33 * (lap % 16 == 15) + 8 * (lap % 16 < 2)
    return Image.fromarray(np.uint8(np.clip((162, 83, 55) + tone[:, :, None], 0, 255)))


def textures():
    pane = Image.new("RGB", (72, 152), (32, 38, 42))
    draw = ImageDraw.Draw(pane)
    glass = [(64, 87, 107), (104, 57, 48), (103, 91, 64), (55, 74, 81)]
    for i, y in enumerate(range(0, 164, 12)):
        for j, x in enumerate(range(12 * (i % 2), 86, 24)):
            draw.polygon(((x, y - 10), (x + 10, y), (x, y + 10), (x - 10, y)), glass[(i + j) % 4])

    band = Image.new("RGB", (320, 24), (181, 151, 117))
    font = ImageFont.truetype(str(ROOT / "trailer/media/DMSans-Medium.ttf"), 18)
    inscription = "SANCTE MARTINE ORA PRO NOBIS"
    for y, color in [(13, (220, 189, 145)), (12, (69, 53, 42))]:
        ImageDraw.Draw(band).text((160, y), inscription, color, font, anchor="mm")
    colors = {"jamb": (196, 174, 143), "trim": (211, 190, 163), "carving": (176, 150, 117),
              "sandstone": (158, 135, 105), "stone": (178, 160, 137), "plinth": (130, 120, 109),
              "step": (161, 152, 145), "fired-clay": (108, 57, 39), "lime": (215, 200, 178),
              "clay": (165, 82, 55), "lead": (90, 86, 81), "iron": (51, 49, 45),
              "bronze": (119, 89, 49), "gold": (213, 173, 93), "oak": (105, 68, 46),
              "dark-oak": (75, 50, 37), "shadow": (46, 37, 34)}
    return Atlas(512, {"opuka-stone": opuka(), "barrel-clay": barrel_tiles(),
                       "leaded": pane, "inscription": band}, colors)


class Drum(Plane):
    """Unroll the curved wall for arched cuts. X is distance around the drum."""

    def __init__(self, mesh, x, radius, sides, azimuth=0.):
        self.mesh = mesh
        self.x, self.radius, self.sides, self.azimuth = x, radius, sides, azimuth
        self.cuts = []

    def lift(self, points, depth=0):
        u, z = np.asarray(points).T
        a = self.azimuth + u / self.radius
        r = self.radius + depth
        return np.column_stack((self.x + r * np.cos(a), r * np.sin(a), z))

    def walls(self, lo, hi, material, repeats=1, *, depth=0., inside=False):
        # Split both the curve and the UV repeats before triangulating.
        width = self.radius * TAU / self.sides
        repeats_width = self.sides // repeats
        assert repeats_width * repeats == self.sides
        span = width * repeats_width
        for i in range(self.sides):
            x = (i - self.sides / 2) * width
            for row, z in enumerate(np.arange(lo, hi, 3.12)):
                face = box(x, z, x + width, min(hi, z + 3.12))
                for hole in self.cuts:
                    if hole.intersects(face):
                        face = face.difference(hole)
                uvbox = (x - ((i + 3 * row) % repeats_width) * width, z, span, 3.12)
                if inside:
                    # Back faces of the open belfry are visible through the arches.
                    for part in polygons(face):
                        for tri in shapely.get_parts(shapely.constrained_delaunay_triangles(part)):
                            pts = np.array(orient(tri, -1).exterior.coords)[:3]
                            self.mesh.face(self.lift(pts, depth), material)
                else:
                    self.fill(face, material, depth, uvbox if repeats > 1 else None)

    def bands(self, profile):
        # The first listed point is the lower radius. Successive radii
        # describe a continuous profile, including undersides and ledges.
        for (z, r, _), (h, s, mat) in zip(profile, profile[1:]):
            for i in range(self.sides):
                a, b = np.array([i, i + 1]) * TAU * self.radius / self.sides
                self.mesh.face([*self.lift([(a, z), (b, z)], r), *self.lift([(b, h), (a, h)], s)], mat)


def window(drum, x, bottom, w, h):
    # Glass and the iron guard sit well inside the splayed opening.
    def ring(inset):
        return arch(x, bottom + inset, w - 2 * inset, h - 2 * inset, "round")

    outer, jamb, splay, pane = [ring(m * w) for m in (0., .12, .23, .257)]
    drum.cuts.append(Polygon(outer))
    drum.strip(outer, outer, -.04, .055, "sandstone")
    drum.strip(outer, jamb, .055, .045, "trim")
    drum.strip(jamb, splay, .045, -.35, "jamb")
    drum.strip(splay, pane, -.35, -.355, "lead")
    drum.fill(Polygon(pane), "leaded", -.36, (x - w / 2, bottom, w, h))
    drum.relief(arch(x, bottom - .04, w + .11, .13, "square"), .1, "carving", -.04)
    for u in (-.115 * w, .115 * w):
        rod(drum.mesh, *drum.lift([(x + u, bottom + .2 * w), (x + u, bottom + h - .25 * w)], -.275),
            .015, "iron", 5)
    for z in np.arange(bottom + .46, bottom + h - .35, .37):
        rod(drum.mesh, *drum.lift([(x - .29 * w, z), (x + .29 * w, z)], -.27), .016, "iron", 5)


def apse(mesh):
    drum = Drum(mesh, EAST, APSE, 40)
    window(drum, 0, 2.58, .92, 1.96)
    drum.walls(-1., 6.13, "opuka-stone", 5)
    drum.bands([(-1., .08, None), (.38, .08, "plinth"), (.5, -.01, "step")])
    # Thin lesenes support the blind arcade under the conch.
    pitch = APSE * math.pi / 12
    for i in range(-6, 7, 4):
        drum.relief(arch(i * pitch, .36, .22, 5.24, "square"), .115, "stone", -.035)
    for i in range(-6, 6):
        x = (i + .5) * pitch
        a = arch(x, 5.48, pitch, .45, "round")
        b = arch(x, 5.48, pitch - .19, .355, "round")
        drum.relief(np.vstack((a[1:], a[0], b[0], b[:0:-1])), .115, "jamb", -.04)
        drum.relief(arch(x - pitch / 2, 5.43, .2, .14, "square"), .15, "trim", -.035)
    drum.bands([(5.82, -.02, None), (6.06, .12, "stone"), (6.13, .19, "jamb"),
                (6.31, .19, "trim"), (6.44, .29, "lead"), (6.57, .29, "fired-clay")])
    cone(mesh, EAST, 3., 6.57, .08, 7.5, 6, 8)


def blocked_portal(drum):
    """The earlier western doorway was filled in with a separate run of masonry."""
    outer = arch(0, .35, 2.28, 3.55, "round")
    inner = arch(0, .35, 1.85, 3.28, "round")
    for ring in (outer, inner):
        ring[2:, 1] = 3.11 + .54 * (ring[2:, 1] - 3.11)

    # Break the bond at the jambs. Clip narrow vertical slices so the
    # infill follows the curvature of the main wall.
    infill = Polygon(inner)
    for x in np.linspace(-1., .75, 8):
        piece = infill.intersection(box(x, 0., x + .25, 4.))
        drum.fill(piece, "opuka-stone", .019, (-1.24, .33, 3.4, 3.12))

    frame = np.vstack((outer[1:], outer[0], inner[0], inner[:0:-1]))
    drum.relief(frame, .04, "plinth", -.05)
    for i, (a, b) in enumerate(zip(outer[2:-1], outer[3:])):
        block = np.array([a, b, inner[i + 3], inner[i + 2]])
        centre = block.mean(0)
        drum.relief(centre + .95 * (block - centre), .076, "sandstone" if i % 3 else "stone", .034)
    for side in (-1, 1):
        for i in range(8):
            z = .35 + i * .319
            block = arch(side * 1.031, z, .212, .305, "square")
            drum.relief(block, .066, "sandstone" if i % 3 else "step", .033)


def nave(mesh):
    drum = Drum(mesh, 0., NAVE, 64, math.pi)
    for i in (-1, 0, 1):
        window(drum, i * NAVE * math.pi / 2, 5.51, 1.16, 2.11)
    portal(mesh, drum)
    blocked_portal(drum)
    drum.walls(-1.85, 9.02, "opuka-stone", 8)
    drum.bands([(-1.86, .068, None), (.24, .068, "plinth"), (.32, -.02, "step")])
    drum.bands([(8.66, -.03, None), (8.77, .09, "stone"), (8.88, .09, "trim"),
                (9., .19, "carving"), (9.17, .19, "jamb"), (9.24, .31, "lead"), (9.39, .31, "fired-clay")])
    cone(mesh, 0, 4.77, 9.39, 1.34, 11.48, 9, 12)


def archivolt(face, z):
    # The inscription follows a recessed band between concentric mouldings.
    t = np.linspace(0, math.pi, 33)
    unit = np.column_stack((np.cos(t), np.sin(t)))
    profile = [(1.29, -.285, None), (1.29, .222, "jamb"), (1.245, .30, "trim"),
               (1.185, .30, "jamb"), (1.15, .235, "carving"), (.932, .235, "inscription"),
               (.923, .28, "trim"), (.889, .315, "jamb"), (.838, .324, "trim"),
               (.788, .274, "carving"), (.788, .068, "jamb")]
    for (r, d, _), (s, e, mat) in zip(profile, profile[1:]):
        front = face.lift(unit * r + (0, z), d)
        back = face.lift(unit * s + (0, z), e)
        for i in range(len(t) - 1):
            u, w = 1 - t[i:i+2] / math.pi
            uv = [(u, 0), (w, 0), (w, 1), (u, 1)] if mat == "inscription" else None
            face.mesh.face([front[i], front[i+1], back[i+1], back[i]], mat, uv)

    # A stone tympanum with a carved cross, roundel and six-petal rosettes.
    face.fill(Polygon(unit * .788 + (0, z)), "sandstone", .068)
    a = TAU * np.arange(24) / 24
    ring = np.column_stack((np.cos(a), np.sin(a)))
    centre = (0, z + .348)
    face.relief(ring * .305 + centre, .109, "jamb", .06)
    face.relief(ring * .254 + centre, .118, "carving", .105)
    arm = np.array([[-.074, .215], [-.043, .048], [-.215, .077]])
    cross = []
    for _ in range(4):
        cross.extend(arm)
        arm = arm @ [[0., 1.], [-1., 0.]]
    face.relief(np.array(cross) + centre, .153, "trim", .117)
    for x in (-.495, .495):
        petals = .108 + .041 * np.cos(6 * a)
        face.relief(ring * petals[:, None] + (x, z + .214), .113, "trim", .067)
        face.relief(ring[::3] * .043 + (x, z + .214), .136, "carving", .11)


def leaves(face):
    face.relief(arch(0, .46, 1.54, 2.24, "square"), -.21, "shadow", -.29)
    for side in (-1, 1):
        for i in range(6):
            x = side * (.067 + i * .12)
            mat = "dark-oak" if i in (0, 3) else "oak"
            face.relief(arch(x, .515, .116, 2.14, "square"), -.185, mat, -.219)
        for z in (.83, 2.25):
            face.relief(arch(side * .42, z - .032, .59, .064, "square"), -.151, "iron", -.19)
            for sign in (-1, 1):
                # Curl the two arms of each strap back around the rivets.
                t = np.linspace(-math.pi / 2, .88 * math.pi, 9)
                pts = np.column_stack((side * (.35 - .113 * np.cos(t)), z + sign * .115 * (1 + np.sin(t))))
                pts = face.lift(pts, -.151)
                for a, b in zip(pts, pts[1:]):
                    rod(face.mesh, a, b, .019, "iron", 5)
            for x in (.151, .457, .644):
                rod(face.mesh, *[face.lift([(side * x, z)], d)[0] for d in (-.18, -.133)], .017, "bronze", 7)
        face.relief(arch(side * .115, 1.37, .093, .25, "round"), -.142, "iron", -.212)
        a = np.arange(12) * TAU / 12
        pull = face.lift(np.column_stack((side * .115 + .07 * np.cos(a), 1.49 + .07 * np.sin(a))), -.097)
        for p, q in zip(pull, np.roll(pull, 1, axis=0)):
            rod(face.mesh, p, q, .012, "bronze", 5)
        rod(face.mesh, *[face.lift([(side * .115, 1.56)], d)[0] for d in (-.175, -.077)], .022, "bronze", 8)


def portal(mesh, drum):
    # The doorway projects from a curved wall, but its oak doors, imposts,
    # archivolt and inscription are planar, facing the southern path.
    drum.cuts.append(box(NAVE * math.pi / 2 - .765, .46, NAVE * math.pi / 2 + .765, 2.7))
    face = Plane(mesh, np.array([[0, -NAVE, 0.], [1, -NAVE, 0.], [0, -NAVE, 1.]]))
    for j in range(3):
        mesh.box(-1.32 + .045 * j, -5.34 + .29 * j, 1.32 - .045 * j, -4.13, -.18, .24 + .135 * j, "step")

    def block(x, z, width, height, d, mat):
        face.relief(arch(x, z, width, height, "square"), d, mat, -.29)

    for side in (-1, 1):
        block(side * 1.005, .478, .568, 2.22, .076, "sandstone")
        block(side * 1.009, .505, .615, .22, .296, "carving")
        for j in range(6):
            block(side * 1.155, .723 + j * .292, .246, .285, .215, "jamb" if j % 3 else "carving")
        lathe(mesh, .919 * side, -NAVE - .161, [(.7, .163), (.789, .163), (.849, .129),
              (.896, .148), (.942, .118), (2.31, .118), (2.356, .149), (2.399, .139),
              (2.491, .179), (2.535, .179)], "trim", 12)
        block(side * 1.015, 2.465, .595, .086, .315, "carving")
        block(side * 1.015, 2.551, .658, .15, .36, "trim")
    block(0, 2.61, 1.511, .096, .126, "jamb")
    leaves(face)
    archivolt(face, 2.7)
    # The embedded cannonball sits above the present entrance.
    angles = np.linspace(-1.48, 1.48, 9)
    ball = [(4.49 + .106 * math.sin(t), .106 * math.cos(t)) for t in angles]
    lathe(mesh, 0., -NAVE, ball, "iron", 16)


def tile_lips(mesh, x, radius, z, count):
    """Continue each painted cap past the eaves as an open clay half-pipe."""
    up = np.array([0., 0., 1.])
    profile = np.array([[.073, 0.], [.052, .047], [0., .067], [-.052, .047], [-.073, 0.]])
    for angle in TAU * np.arange(count) / count:
        out = np.array([math.cos(angle), math.sin(angle), 0.])
        offsets = profile @ np.array([np.cross(up, out), up])
        origin = np.array([x, 0., z - .047]) + (radius + .044) * out
        outer = origin + offsets
        inner = origin + .73 * offsets
        tail = outer - .131 * out + .018 * up
        if x == EAST and np.linalg.norm(origin[:2]) < NAVE - .2:
            continue  # Hidden inside the nave at the apse junction.
        normals = offsets + .14 * profile[:, 1, None] * out
        normals /= np.linalg.norm(normals, axis=1)[:, None]
        uv = [(.5, .5)] * 4
        for i in range(len(offsets) - 1):
            j = i + 1
            mesh.face([outer[i], outer[j], inner[j], inner[i]], "clay", uv, [out] * 4)
            mesh.face([outer[i], tail[i], tail[j], outer[j]], "clay", uv, normals[[i, i, j, j]])


def cone(mesh, x, r0, z0, r1, z1, repeats, rows):
    """Three narrowing runs of tiles, changing count only at a horizontal lap."""
    tile_lips(mesh, x, r0, z0, repeats * 12)
    sides = 72
    a = TAU * np.arange(sides + 1) / sides
    circle = np.column_stack((np.cos(a), np.sin(a)))
    normals = np.column_stack((circle * (z1 - z0), np.full(len(a), r0 - r1)))
    normals /= np.linalg.norm(normals, axis=1)[:, None]
    counts = {9: (9, 6, 4), 6: (6, 4, 2), 4: (4, 3, 1)}[repeats]
    for k, count in enumerate(counts):
        v0, v1 = np.round(np.array([k, k + 1]) * rows / 3)
        f = np.array([v0, v1]) / rows
        lo, hi = r0 + (r1 - r0) * f
        z, h = z0 + (z1 - z0) * f
        size = sides // count
        for i in range(sides):
            xy = circle[i:i+2]
            lower = np.column_stack((xy * lo + (x, 0), [z, z]))
            upper = np.column_stack((xy * hi + (x, 0), [h, h]))
            u = (i % size) / size
            w = u + 1 / size
            uv = [(u, 1 - v0 / 12), (w, 1 - v0 / 12), (w, 1 - v1 / 12), (u, 1 - v1 / 12)]
            mesh.face([*lower, *upper[::-1]], "barrel-clay", uv, normals[[i, i+1, i+1, i]])


def lantern(mesh):
    radius = 1.435
    drum = Drum(mesh, 0., radius, 48, math.pi / 4)
    for i in range(4):
        x = (i - 1.5) * radius * math.pi / 2
        # The twin arches share a single free-standing column. Keep one
        # continuous cut so a strip of wall cannot hide the shaft.
        def pair(width, z, h):
            a = arch(x + width / 2, z, width, h, "round")
            b = arch(x - width / 2, z, width, h, "round")
            return np.vstack((b[0], a[1:], b[3:]))

        outer = pair(.746, 11.63, 1.82)
        hole = pair(.674, 11.725, 1.635)
        drum.cuts.append(Polygon(outer))
        drum.strip(outer, hole, 0., .064, "trim")
        drum.strip(hole, hole, .064, -.394, "jamb")
        drum.strip(hole, outer, -.394, -.34, "sandstone")
        u, v, _ = drum.lift([(x, 0.)], -.15)[0]
        lathe(mesh, u, v, [(11.67, .181), (11.81, .181), (11.89, .125), (11.94, .106),
                           (12.74, .098), (12.79, .138), (12.84, .121), (12.96, .18), (13.05, .18)],
              "carving", 10)
        drum.relief(arch(x, 12.93, .36, .12, "square"), .094, "trim", -.4)
    drum.walls(11.25, 13.56, "lime")
    drum.walls(11.25, 13.56, "sandstone", depth=-.34, inside=True)
    # Sills close the inner edge of the roof. The top cap is seen from below.
    lathe(mesh, 0, 0, [(11.14, 1.42), (11.36, 1.54), (11.47, 1.51), (11.47, 1.42)], "lead", 48)
    drum.bands([(13.49, -.02, None), (13.57, .086, "stone"), (13.68, .15, "trim"),
                (13.76, .25, "lead"), (13.85, .25, "fired-clay")])
    circle = np.arange(48) * -TAU / 48
    mesh.face([(1.45 * math.cos(a), 1.45 * math.sin(a), 13.55) for a in circle], "dark-oak")
    cone(mesh, 0., 1.685, 13.85, .09, 15.58, 4, 9)
    lathe(mesh, 0., 0., [(15.38, .29), (15.66, .089), (15.73, .084)], "lead", 16)
    lathe(mesh, 0., 0., [(15.68, .01), (15.75, .127), (15.84, .147),
                         (15.94, .115), (15.99, .015)], "gold", 12)
    mesh.box(-.041, -.04, .041, .04, 15.9, 16.91, "iron")
    mesh.box(-.355, -.04, .355, .04, 16.49, 16.57, "iron")
    for x, z in [(-.355, 16.53), (.355, 16.53), (0., 16.91)]:
        lathe(mesh, x, 0., [(z-.072, .023), (z, .072), (z+.072, .012)], "gold", 7)


if __name__ == "__main__":
    atlas = textures()
    mesh = Building(atlas)
    nave(mesh)
    apse(mesh)
    lantern(mesh)
    mesh.save(ROOT / f"public/city-landmarks/{NAME}.glb", "Rotunda sv. Martina",
              "Survey © IPR Praha, CC BY 4.0. Footprint © OpenStreetMap contributors, ODbL. "
              "Custom exterior by Streets of Prague.", extent=20)
    placement(atlas)
