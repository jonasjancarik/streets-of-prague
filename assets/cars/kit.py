"""Things owners add to their cars, fitted to every close street body.

blender -b --factory-startup --python-exit-code 1 -P assets/cars/kit.py

Each piece is one numbered part. sop-render's city_cars/kit.rs picks the parts of a car
from its own number, and the vertex shader folds away the rest, so one shared body gives
roof racks, winter wheels, tradesmen's vans and parking tickets without another draw.
Everything is fitted by casting rays at the finished body, so run it again when a packet in
rust/assets (street-road, street-extra, formed-sedan, formed-coupe) changes.

Writes rust/assets/street-kit-v1.bin.gz, read by sop-world's near_traffic/kit.rs.
"""

import gzip
import hashlib
import json
import math
import struct
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from packets import CLASSES, OLD, ROOT, geometry, packets

# Part numbers, in step with city_cars/kit.rs.
BARS, BOX, CAPS, STEEL, SCREEN, TICKET, CLUTTER, SHADE, TOWBAR, VISORS, OVAL, FLYER, CHILD, TRADE, COURIER = range(1, 16)
VANS = ("van", "smallvan")
PAINT, METAL, FABRIC, PLASTIC = 1, 2, 3, 4  # finish codes, as near/finish.wgsl reads them
CHARCOAL = (0.016, 0.017, 0.019)
RUBBER = (0.022, 0.023, 0.024)
ALLOY = (0.42, 0.43, 0.44)
SILVER = (0.36, 0.375, 0.39)
WHITE = (0.72, 0.73, 0.71)


def srgb(code):
    c = [int(code[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c)


class Kit:
    """Triangles for one class, in the game's axes: x ahead, y up, z to the car's right."""

    def __init__(self, body, raw, base):
        self.kind = body["class"]
        self.v, self.tri, self.solid = geometry(body, raw, base)
        self.bounds = (body["bounds"][0][0], body["bounds"][1][0])
        self.mounts = np.array(body["wheel_mounts"]).reshape(4, 4)
        self.rows, self.index = [], []
        tag = self.v[self.tri[:, 0], 11]
        rest = tag >= 0
        solid = np.arange(len(self.tri)) < self.solid
        self.skin = self.tree(rest & (tag != 13))
        self.glass = self.tree(rest & ~solid)
        self.inside = self.tree(solid & (tag == 13))

    def tree(self, mask):
        return BVHTree.FromPolygons(self.v[:, :3].tolist(), self.tri[mask].tolist())

    def cast(self, tree, origin, way, reach=9.0):
        hit = tree.ray_cast(Vector(origin), Vector(way).normalized(), reach)
        return (hit[0], hit[1]) if hit[0] is not None else (None, None)

    def roof(self, x, z):
        hit, _ = self.cast(self.skin, (x, 4, z), (0, -1, 0))
        return hit.y if hit else 0

    def flat(self, part, points, colour, code=0, hinge=(0, 0, 0), normal=None, own=0):
        """One convex polygon, wound so that its front faces `normal`."""
        points = [Vector(p) for p in points]
        face = (points[1] - points[0]).cross(points[2] - points[0])
        if face.length < 1e-9 and len(points) > 3:
            face = (points[2] - points[0]).cross(points[3] - points[0])
        if normal is not None and face.dot(Vector(normal)) < 0:
            points.reverse()
            face = -face
        if face.length < 1e-10:
            return
        face.normalize()
        at = len(self.rows)
        self.rows += [(*p, *face, *colour, *hinge, part * 16 + own + code / 16) for p in points]
        for i in range(1, len(points) - 1):
            self.index += [at, at + i, at + i + 1]

    def grid(self, part, rows, colour, code=0, hinge=(0, 0, 0), out=None, own=0, closed=False):
        """A smooth sheet through rows of points. `out` is any point behind the surface."""
        rows = [[Vector(p) for p in row] for row in rows]
        n, m = len(rows), len(rows[0])
        at = len(self.rows)
        # Orient by the whole sheet, then keep one winding.
        sign = 0.0
        for i in range(n - 1):
            for j in range(m - 1):
                f = (rows[i + 1][j] - rows[i][j]).cross(rows[i][j + 1] - rows[i][j])
                sign += f.dot(rows[i][j] - Vector(out)) if out is not None else 0
        turn = -1 if sign < 0 else 1
        for i in range(n):
            for j in range(m):
                a = rows[min(i + 1, n - 1)][j] - rows[max(i - 1, 0)][j]
                b = rows[i][(j + 1) % (m - 1) if closed else min(j + 1, m - 1)] - rows[i][(j - 1) % (m - 1) if closed else max(j - 1, 0)]
                normal = a.cross(b) * turn
                if normal.length < 1e-10:
                    normal = (rows[i][j] - Vector(out)) if out is not None else Vector((0, 1, 0))
                normal.normalize()
                self.rows.append((*rows[i][j], *normal, *colour, *hinge, part * 16 + own + code / 16))
        for i in range(n - 1):
            for j in range(m - 1):
                a, b, c, d = (at + (i + x) * m + j + y for x, y in ((0, 0), (1, 0), (1, 1), (0, 1)))
                for t in ((a, b, c), (a, c, d)):
                    p = [Vector(self.rows[k][:3]) for k in t]
                    if (p[1] - p[0]).cross(p[2] - p[0]).length > 1e-9:
                        self.index += t if turn > 0 else t[::-1]

    def box(self, part, centre, size, colour, code=0, turn=0.0, tilt=None, hinge=(0, 0, 0)):
        """An upright box turned about the vertical, or standing on the normal `tilt`."""
        up = Vector(tilt).normalized() if tilt else Vector((0, 1, 0))
        ahead = Vector((math.cos(turn), 0, math.sin(turn)))
        ahead = (ahead - up * ahead.dot(up)).normalized()
        side = ahead.cross(up)
        c = Vector(centre)
        a, b, d = ahead * size[0] / 2, up * size[1] / 2, side * size[2] / 2
        for n, u, w in ((a, b, d), (b, d, a), (d, a, b)):
            for s in (1, -1):
                self.flat(part, [c + n * s + u * i + w * j for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))], colour, code, hinge, n * s)

    def tube(self, part, path, radius, colour, code=0, sides=8, squash=1.0, caps=True):
        path = [Vector(p) for p in path]
        rings = []
        for i, p in enumerate(path):
            ahead = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            side = ahead.cross(Vector((0, 1, 0)))
            side = side.normalized() if side.length > 1e-4 else Vector((0, 0, 1))
            up = side.cross(ahead)
            rings.append([p + side * radius * math.cos(t) + up * radius * squash * math.sin(t) for t in (math.tau * k / sides for k in range(sides + 1))])
        middle = path[len(path) // 2]
        for i in range(len(rings) - 1):
            self.grid(part, rings[i : i + 2], colour, code, out=(path[i] + path[i + 1]) / 2, closed=True)
        if caps:
            for ring, p in ((rings[0], path[0]), (rings[-1], path[-1])):
                self.flat(part, ring[:-1], colour, code, normal=p - middle)

    # What each class carries.

    def bars(self):
        """Two aerofoil bars on feet. Vans carry a ladder on theirs."""
        lo, hi = self.span()
        fore, aft = hi - 0.30, max(lo + 0.35, hi - 1.15)
        if self.kind in VANS:
            fore, aft = hi - 0.35, lo + 0.45
        lift, places = 0.085, []
        for x in (fore, aft):
            edge = self.edge(x) - 0.075
            y = self.roof(x, edge) + lift
            self.tube(BARS, [(x, y, z) for z in (-edge - 0.05, 0, edge + 0.05)], 0.034, ALLOY, METAL, 8, 0.42)
            for s in (-1, 1):
                foot = self.roof(x, s * edge)
                self.box(BARS, (x, (foot + y) / 2 - 0.006, s * edge), (0.085, y - foot + 0.012, 0.055), CHARCOAL, PLASTIC)
            places.append((x, y))
        return places

    def span(self):
        """How far aft and ahead the metal of the roof runs level."""
        top = max(self.roof(x, 0.0) for x in np.linspace(-1.5, 1, 26))
        xs = [x for x in np.linspace(-2.5, 2.0, 91) if self.roof(x, 0.3) > top - 0.13]
        return min(xs), max(xs)

    def edge(self, x):
        y = self.roof(x, 0.0)
        zs = [z for z in np.linspace(0.2, 1.1, 91) if self.roof(x, z) > y - 0.10]
        return max(zs)

    def carrier(self, places):
        if self.kind in VANS:
            (fore, y0), (aft, y1) = places
            for z in (-0.33, 0.02):
                a, b = Vector((fore + 0.35, y0 + 0.055, z)), Vector((aft - 0.35, y1 + 0.055, z))
                self.box(BOX, (a + b) / 2, ((a - b).length, 0.062, 0.026), ALLOY, METAL, tilt=(-(y0 - y1), fore - aft, 0))
            n = 12
            for i in range(n):
                t = (i + 0.5) / n
                x, y = fore + 0.35 + (aft - fore - 0.7) * t, y0 + (y1 - y0) * t + 0.055
                self.tube(BOX, [(x, y, -0.33), (x, y, 0.02)], 0.014, ALLOY, METAL, 6, caps=False)
            return
        # A narrow glossy box, higher at the back, that overhangs the screen a little.
        (fore, y0), (aft, y1) = places
        middle, y = (fore + aft) / 2 + 0.10, max(y0, y1) + 0.02
        length, wide, tall, z = (1.62, 0.70, 0.27, 0.10) if self.kind in ("mini", "hatch") else (1.95, 0.74, 0.30, 0.12)
        rows = []
        for i in range(17):
            t = i / 16 * 2 - 1
            end = (1 - abs(t) ** 5) ** 0.5 if abs(t) < 1 else 0
            top = tall * end * (0.88 - 0.20 * max(0, t) ** 1.5 + 0.12 * (1 - t) / 2)
            half = wide / 2 * (1 - abs(t) ** 6 * 0.45) * (0.55 + 0.45 * end)
            row = []
            for k in range(15):
                a = math.pi * k / 14
                c, s = math.cos(a), math.sin(a)
                row.append((middle + t * length / 2, y + 0.05 + top * abs(s) ** 0.55, z + half * math.copysign(abs(c) ** 0.42, c)))
            rows.append(row)
        self.grid(BOX, rows, CHARCOAL, PAINT, out=(middle, y, z))
        under = [[(r[0][0], y + 0.05, r[0][2]), (r[0][0], y, z), (r[-1][0], y + 0.05, r[-1][2])] for r in rows]
        self.grid(BOX, under, RUBBER, PLASTIC, out=(middle, y + 0.3, z))
        for s in (0, 14):  # the seam between lid and base
            self.tube(BOX, [Vector(r[s]) + Vector((0, 0.004, 0)) for r in rows], 0.006, (0.2, 0.2, 0.2), PLASTIC, 4)

    def wheels(self):
        """Clip-on trims over the alloys, and the bare steel wheels winter tyres live on."""
        turning = (self.v[:, 11] < 0) & (self.v[:, 11] >= -1)
        for (x, y, z, _) in self.mounts:
            s = math.copysign(1, z)
            own = turning & (np.abs(self.v[:, 9] - x) < 0.01) & (np.sign(self.v[:, 10]) == s)
            p = self.v[own]
            r = np.hypot(p[:, 0] - x, p[:, 1] - y) / y
            hub, tyre = np.abs(p[r < 0.7, 2]).max(), np.abs(p[(r > 0.74) & (r < 0.84), 2]).max()
            hinge = tuple(p[0, 9:12])
            rim = 0.735 * y

            def at(radius, turn, out):
                return (x + radius * math.cos(turn), y + radius * math.sin(turn), s * out)

            def ring(part, profile, colour, code=METAL, sides=22):
                self.grid(part, [[at(a, math.tau * k / sides, b) for k in range(sides + 1)] for a, b in profile], colour, code, hinge, (x, y, s * (hub - 0.4)), closed=True)

            face = max(hub + 0.006, tyre - 0.004)
            # The trim: a shallow dish with paired slots near its edge and a plain boss.
            ring(CAPS, [(rim, tyre - 0.006), (rim * 0.97, face + 0.004), (rim * 0.90, face + 0.007)], SILVER)
            ring(CAPS, [(rim * 0.60, face + 0.012), (rim * 0.40, face + 0.010), (rim * 0.25, face + 0.013), (rim * 0.17, face + 0.018), (rim * 0.001, face + 0.020)], SILVER)
            count = 9
            for i in range(count):
                a = math.tau * (i + 0.5) / count
                for part_, lo, hi, colour, drop in ((CAPS, -0.36, 0.36, SILVER, 0.0), (CAPS, 0.36, 0.64, (0.012, 0.012, 0.013), 0.010)):
                    n = 3 if drop == 0 else 1
                    turns = [a + (lo + (hi - lo) * k / n) * math.tau / count for k in range(n + 1)]
                    self.grid(part_, [[at(rim * 0.90, t, face + 0.007 - drop) for t in turns], [at(rim * 0.60, t, face + 0.012 - drop) for t in turns]], colour, METAL if drop == 0 else PLASTIC, hinge, (x, y, s * (hub - 0.4)))
            # The steel wheel: black, holes round a raised ring, a bright cap on the hub.
            black = (0.028, 0.029, 0.031)
            ring(STEEL, [(rim, tyre - 0.004), (rim * 0.965, face + 0.002), (rim * 0.93, face - 0.004), (rim * 0.80, face - 0.002)], black, PLASTIC)
            ring(STEEL, [(rim * 0.62, face + 0.004), (rim * 0.50, face + 0.010), (rim * 0.36, face + 0.004), (rim * 0.24, face + 0.003)], black, PLASTIC)
            ring(STEEL, [(rim * 0.215, face + 0.004), (rim * 0.20, face + 0.018), (rim * 0.12, face + 0.022), (rim * 0.001, face + 0.022)], (0.18, 0.185, 0.19), METAL, 16)
            count = 12
            for i in range(count):
                a = math.tau * i / count
                for lo, hi, colour, drop in ((-0.27, 0.27, (0.004, 0.004, 0.004), 0.008), (0.27, 0.73, black, 0)):
                    turns = [a + (lo + (hi - lo) * k / 2) * math.tau / count for k in range(3)]
                    self.grid(STEEL, [[at(rim * 0.80, t, face - 0.002 - drop) for t in turns], [at(rim * 0.62, t, face + 0.004 - drop) for t in turns]], colour, PLASTIC, hinge, (x, y, s * (hub - 0.4)))
            for i in range(5):  # wheel bolts
                t = math.tau * i / 5
                c = [at(rim * 0.30 + 0.009 * math.cos(u), t + 0.12 * math.sin(u), face + 0.012) for u in (math.tau * k / 6 for k in range(6))]
                self.flat(STEEL, c, (0.10, 0.10, 0.10), METAL, hinge, (0, 0, s))

    def screen(self, z, height):
        """A place on the windscreen, its normal towards the road, and the way up the glass."""
        hit, n = self.cast(self.glass, (4, height, z), (-1, 0, 0))
        if hit is None or hit.x < -0.2:
            return None
        n = n if n.x > 0 else -n
        return hit, n, (Vector((0, 1, 0)) - n * n.y).normalized()

    def pane(self, part, centre, size, colour, *, inside=0.004, shape=0, code=0, turn=0.0, lift=0.0):
        """A sticker behind the windscreen, seen from outside."""
        found = self.screen(centre[0], centre[1])
        if not found:
            return
        hit, n, up = found
        across = n.cross(up)
        if turn:
            up, across = up * math.cos(turn) + across * math.sin(turn), across * math.cos(turn) - up * math.sin(turn)
        c = hit - n * (inside - lift)
        if shape:
            points = [c + across * size[0] / 2 * math.cos(t) + up * size[1] / 2 * math.sin(t) for t in (math.tau * k / shape for k in range(shape))]
        else:
            points = [c + across * size[0] / 2 * i + up * size[1] / 2 * j for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        self.flat(part, points, colour, code, normal=n)

    def base(self):
        """The lowest height at which the screen shows, near the car's middle."""
        for h in np.arange(0.7, 1.6, 0.01):
            if self.screen(0.1, h):
                return h
        raise ValueError(self.kind)

    def stickers(self):
        """The square motorway stamps old cars never scraped off, and a round green one."""
        low = self.base()
        z = 0.52 if self.kind != "mini" else 0.46
        for k, colour in enumerate(("#c9b13a", "#4f8a5b", "#b9553c")):
            self.pane(SCREEN, (z - 0.02, low + 0.085 + k * 0.052), (0.066, 0.062), srgb(colour))
            self.pane(SCREEN, (z - 0.02, low + 0.085 + k * 0.052), (0.044, 0.026), WHITE, inside=0.002)
        self.pane(SCREEN, (z - 0.115, low + 0.082), (0.072, 0.072), srgb("#3f7f4a"), shape=16)
        self.pane(SCREEN, (z - 0.115, low + 0.082), (0.052, 0.052), WHITE, inside=0.002, shape=16)

    def dash(self, z, back=0.10):
        """The top of the dashboard this far behind the foot of the glass."""
        low = self.base()
        found = self.screen(z, low + 0.02)
        if not found:
            return None
        x = found[0].x - back
        glass, _ = self.cast(self.glass, (x, 3, z), (0, -1, 0))
        if glass is None:
            return None
        hit, n = self.cast(self.inside, (x, glass.y - 0.02, z), (0, -1, 0), 0.6)
        return (hit, n if n.y > 0 else -n) if hit else None

    def lay(self, part, z, back, size, colour, turn=0.0, thick=0.002, code=0, lift=0.0):
        found = self.dash(z, back)
        if found:
            hit, n = found
            self.box(part, hit + n * (thick / 2 + 0.004 + lift), (size[0], thick, size[1]), colour, code, turn, n)

    def dashboard(self):
        # The driver sits on the left, so the right side of the shelf collects paper.
        self.lay(TICKET, 0.30, 0.11, (0.15, 0.062), WHITE, 0.25)
        self.lay(TICKET, 0.30, 0.11, (0.09, 0.040), (0.42, 0.44, 0.47), 0.25, lift=0.002)
        self.lay(TICKET, -0.02, 0.10, (0.11, 0.15), srgb("#1f5fae"), -0.1)  # the clock card for blue bays
        self.lay(TICKET, -0.02, 0.095, (0.045, 0.075), WHITE, -0.1, lift=0.002)
        self.lay(CLUTTER, 0.42, 0.13, (0.12, 0.23), srgb("#6d8fa8"), 0.12, 0.075)  # paper tissues
        self.lay(CLUTTER, 0.42, 0.13, (0.05, 0.09), WHITE, 0.3, 0.115)
        self.lay(CLUTTER, 0.12, 0.13, (0.19, 0.27), srgb("#c8bfa8"), 0.4, 0.012)  # folded map and post
        self.lay(CLUTTER, 0.10, 0.12, (0.21, 0.11), srgb("#a8442f"), 0.9, 0.006, lift=0.012)
        self.lay(CLUTTER, -0.24, 0.11, (0.075, 0.16), CHARCOAL, -0.3, 0.05)  # glasses case

    def shade(self):
        """A folded silver mat behind the windscreen of a car left in the sun."""
        low = self.base()
        top = low
        while self.screen(0.013, top + 0.02) and top < 2.4:
            top += 0.02
        columns, rows = 21, []
        for h in (low + 0.035, (low + top) / 2, top - 0.045):
            # Out to the pillars and no further: the quarter-lights beyond are glass too.
            half = 0.2
            while any(self.screen(half + d, h) and self.screen(-half - d, h) for d in (0.01, 0.02)):
                half += 0.01
            half -= 0.02
            row = []
            for i in range(columns):
                # One ray can slip between two panes of the mesh, so try beside it as well.
                z = (i / (columns - 1) * 2 - 1) * half
                found = next((f for dz, dh in ((0, 0), (0.004, 0.003), (-0.004, 0.003), (0.009, -0.004), (-0.009, -0.004), (0.015, 0.008), (-0.015, 0.008)) if (f := self.screen(z + dz, h + dh))), None)
                if found:
                    row.append(found[0] - found[1] * (0.018 + 0.016 * (i % 2)))
            rows.append(row)
        if min(map(len, rows)) == columns:
            self.grid(SHADE, rows, (0.50, 0.51, 0.52), METAL, out=(-1, 0.8, 0))

    def towbar(self):
        tail = min(self.v[(self.v[:, 11] >= 0) & (np.abs(self.v[:, 2]) < 0.1) & (self.v[:, 1] < 0.55), 0])
        y = 0.36 if self.kind not in ("pickup", "van") else 0.45
        dark = (0.035, 0.035, 0.036)
        self.tube(TOWBAR, [(tail + 0.12, y - 0.06, 0), (tail - 0.01, y - 0.06, 0), (tail - 0.07, y - 0.045, 0), (tail - 0.095, y, 0), (tail - 0.095, y + 0.05, 0)], 0.017, dark, PLASTIC, 8)
        rows = [[(tail - 0.095 + 0.027 * math.cos(a) * math.cos(b), y + 0.068 + 0.027 * math.sin(a), 0.027 * math.cos(a) * math.sin(b)) for b in (math.tau * k / 10 for k in range(11))] for a in (-1.2, -0.6, 0, 0.6, 1.2, 1.57)]
        self.grid(TOWBAR, rows, (0.30, 0.30, 0.31), METAL, out=(tail - 0.095, y + 0.068, 0), closed=True)

    def visors(self):
        """Smoked strips over the side windows, on the doors so that they open with them."""
        for door in (1, 2, 3, 4):
            mask = (self.v[self.tri[:, 0], 11] == door) & (np.arange(len(self.tri)) >= self.solid)
            ids = np.unique(self.tri[mask])
            if not len(ids):
                continue
            p = self.v[ids]
            s = math.copysign(1, p[:, 2].mean())
            hinge = tuple(p[0, 9:12])
            lo, hi = p[:, 0].min(), p[:, 0].max()
            top, bottom = [], []
            for x in np.linspace(lo + 0.03, hi - 0.03, 13):
                near = p[np.abs(p[:, 0] - x) < 0.06]
                y = near[:, 1].max()
                hit, _ = self.cast(self.glass, (x, y - 0.012, 3 * s), (0, 0, -s))
                low, _ = self.cast(self.glass, (x, y - 0.062, 3 * s), (0, 0, -s))
                if hit is None or low is None:
                    continue
                top.append(hit + Vector((0, 0.022, s * 0.006)))
                bottom.append(low + Vector((0, 0, s * 0.026)))
            if len(top) > 4:
                middle = [(a + b) / 2 + Vector((0, 0, s * 0.006)) for a, b in zip(top, bottom)]
                self.grid(VISORS, [top, middle, bottom], (0.012, 0.012, 0.013), 0, hinge, (np.mean([lo, hi]), 0.8, 0))

    def tail(self, y, z):
        hit, n = self.cast(self.skin, (-6, y, z), (1, 0, 0))
        return (hit, n if n.x < 0 else -n) if hit else (None, None)

    def write(self, part, text, size, place, colour, code=0, hinge=(0, 0, 0), bold=True, align="CENTER"):
        """Lettering, each corner put on the body by place(across, up) -> (point, normal)."""
        curve = bpy.data.curves.new("words", "FONT")
        curve.body, curve.size, curve.align_x, curve.resolution_u = text, size, align, 1
        curve.font = FONT
        curve.offset = size * (0.018 if bold else 0)
        ob = bpy.data.objects.new("words", curve)
        bpy.context.scene.collection.objects.link(ob)
        bpy.context.view_layer.update()
        mesh = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        mesh.calc_loop_triangles()
        ok = True
        spots = []
        for q in mesh.vertices:
            point, n = place(q.co.x, q.co.y)
            spots.append((point, n))
            ok &= point is not None
        if ok:
            at = len(self.rows)
            self.rows += [(*p, *n, *colour, *hinge, part * 16 + code / 16) for p, n in spots]
            for t in mesh.loop_triangles:
                a, b, c = t.vertices
                face = (spots[b][0] - spots[a][0]).cross(spots[c][0] - spots[a][0])
                if face.length > 1e-9:
                    self.index += [at + i for i in ((a, b, c) if face.dot(spots[a][1]) > 0 else (c, b, a))]
        bpy.data.objects.remove(ob)
        if not ok:
            print("  no room for", text, "on", self.kind)

    def oval(self):
        """The white CZ oval that older cars still wear, low on the left of the tail."""
        ring = [(k * 0.094 * math.cos(t), k * 0.066 * math.sin(t)) for k in (0.35, 0.7, 1) for t in (math.tau * i / 20 for i in range(20))]
        for z in (-0.52, -0.46, -0.40, -0.35):
            for y in (0.78, 0.84, 0.72, 0.90, 0.66, 0.96, 0.60, 1.02):
                spots = [self.tail(y + b, z + a)[0] for a, b in ring]
                if not all(spots) or not all(self.painted(p) for p in spots[::3]):
                    continue
                # One smooth panel, with no shut line, lamp or step in it.
                p = np.array(spots)
                side = np.c_[np.ones(len(p)), p[:, 1] - y, p[:, 2] - z, (p[:, 1] - y) ** 2, (p[:, 2] - z) ** 2]
                off = side @ np.linalg.lstsq(side, p[:, 0], rcond=None)[0] - p[:, 0]
                if np.abs(off).max() < 0.0012 and np.ptp(p[:, 0]) < 0.05:
                    def place(a, b, d=0.004):
                        p, n = self.tail(y + b, z + a)  # read from behind, where right is the car's own right
                        return (p + n * d, n) if p else (None, None)
                    return self.badge(place)
        print("  no oval on", self.kind)

    def badge(self, place):
        def disc(w, h, colour, d):
            """Laid on in rings, since no tail is quite flat."""
            at = len(self.rows)
            spots = [place(0, 0, d)] + [place(k * w * math.cos(t), k * h * math.sin(t), d) for k in (0.5, 1) for t in (math.tau * i / 18 for i in range(18))]
            self.rows += [(*p, *n, *colour, 0, 0, 0, OVAL * 16) for p, n in spots]
            for i in range(18):
                j = (i + 1) % 18
                for t in ((0, 1 + i, 1 + j), (1 + i, 19 + i, 19 + j), (1 + i, 19 + j, 1 + j)):
                    a, b, c = (spots[k][0] for k in t)
                    self.index += [at + k for k in (t if (b - a).cross(c - a).dot(spots[0][1]) > 0 else t[::-1])]
        disc(0.078, 0.050, (0.01, 0.01, 0.01), 0.002)
        disc(0.073, 0.045, WHITE, 0.0035)
        self.write(OVAL, "CZ", 0.062, lambda a, b: place(a, b - 0.021, 0.005), (0.01, 0.01, 0.01))

    def painted(self, point):
        """Whether the nearest corner of the body is painted metal."""
        d = np.linalg.norm(self.v[:, :3] - np.array(point), axis=1)
        d[(self.v[:, 11] < 0) | (self.v[:, 11] > 4)] = 9
        return int(self.v[int(d.argmin()), 12]) % 16 == 1

    def flyer(self):
        """A card pushed under the wiper: somebody buys old cars for cash."""
        low = self.base()
        self.pane(FLYER, (-0.36, low + 0.115), (0.105, 0.148), srgb("#e2c52c"), lift=0.012, turn=0.16)
        for k, (w, h, colour) in enumerate(((0.082, 0.024, "#b3271e"), (0.082, 0.018, "#1a1a1a"), (0.060, 0.012, "#1a1a1a"))):
            self.pane(FLYER, (-0.36 + 0.006 * (1 - k), low + 0.150 - k * 0.026), (w, h), srgb(colour), lift=0.014, turn=0.16)
        side = self.v[self.tri[:, 0], 11] == 1
        mask = side & (np.arange(len(self.tri)) >= self.solid)
        if mask.any():  # and another behind the rubber of the driver's window
            p = self.v[np.unique(self.tri[mask])]
            hinge, x = tuple(p[0, 9:12]), p[:, 0].mean() - 0.12
            low = p[np.abs(p[:, 0] - x) < 0.08][:, 1].min()
            s = math.copysign(1, p[:, 2].mean())
            for size, colour, d in (((0.09, 0.055), "#e2c52c", 0.005), ((0.066, 0.018), "#b3271e", 0.007)):
                corners = [self.cast(self.glass, (x + a * size[0] / 2, low + 0.040 + b * size[1] / 2, 3 * s), (0, 0, -s))[0] for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                if all(corners):
                    self.flat(FLYER, [c + Vector((0, 0, s * d)) for c in corners], srgb(colour), 0, hinge, (0, 0, s))

    def child(self, layout):
        """A child's seat behind the front passenger, and a cushion on the shelf."""
        x, _, wide = layout
        top, _ = self.cast(self.inside, (x + 0.16, 1.15, wide * 0.27), (0, -1, 0), 1.0)
        if top is None:
            return
        seat = Vector((x + 0.06, top.y - 0.02, wide * 0.27))
        red, dark = srgb("#7d2f33"), (0.02, 0.02, 0.023)
        self.box(CHILD, seat + Vector((0.05, 0.10, 0)), (0.36, 0.16, 0.42), dark, FABRIC)
        self.box(CHILD, seat + Vector((-0.13, 0.44, 0)), (0.13, 0.62, 0.40), dark, FABRIC, tilt=(-0.18, 1, 0))
        self.box(CHILD, seat + Vector((-0.07, 0.38, 0)), (0.07, 0.42, 0.25), red, FABRIC, tilt=(-0.18, 1, 0))
        for s in (-1, 1):
            self.box(CHILD, seat + Vector((-0.03, 0.62, s * 0.18)), (0.20, 0.25, 0.05), dark, FABRIC, tilt=(-0.18, 1, 0))
            self.box(CHILD, seat + Vector((0.07, 0.24, s * 0.20)), (0.30, 0.07, 0.05), dark, FABRIC)

    def side(self, x, y, s):
        """The outermost metal around here, so that lettering bridges the shut lines."""
        spots = [self.cast(self.skin, (x + a, y, 3 * s), (0, 0, -s))[0] for a in (0, -0.02, 0.02)]
        zs = [abs(p.z) for p in spots if p and p.z * s > 0.6]
        return max(zs) * s if zs else None

    def flank(self, s, reading):
        """Lettering on one side of a van, always read from outside."""
        def place(a, b, d=0.004):
            x, y = reading[0] + a * s, reading[1] + b
            z = self.side(x, y, s)
            if z is None:
                return None, None
            slope = (self.side(x, y + 0.08, s) or z) - (self.side(x, y - 0.08, s) or z)
            return Vector((x, y, z + s * d)), Vector((0, -slope * s / 0.16, s)).normalized()
        return place

    def liveries(self):
        """A parcel firm and a one-man trade, both invented, on white and silver vans."""
        big = self.kind == "van"
        doors = self.v[(self.v[:, 11] > 0) & (self.v[:, 11] < 5)]
        ahead = doors[:, 0].min() - 0.10  # behind the cab doors
        aft = self.bounds[0] + 0.30
        x, wide = (ahead + aft) / 2, ahead - aft
        # The sliding door's rail runs across at waist height: names above it, the rest below.
        high, low = (1.40, 0.93) if big else (1.27, 0.86)
        orange, navy, grey = srgb("#e0761c"), srgb("#2c3f6e"), (0.03, 0.03, 0.035)
        trade = ("Truhlářství U Dubu", "okna · dveře · podlahy") if big else ("Instalatér Kapka", "voda · topení · plyn")
        ink = srgb("#23563b") if big else srgb("#1d4f91")
        for s in (-1, 1):
            name, under = self.flank(s, (x, high)), self.flank(s, (x, low))
            self.write(COURIER, "SOJKA", wide * 0.24, name, navy)
            self.write(COURIER, "balíky po Praze", wide * 0.088, under, orange)
            self.write(TRADE, trade[0], wide * 0.105, name, ink)
            self.write(TRADE, trade[1], wide * 0.066, under, grey, bold=False)
        # The name again on the left tail door.
        def behind(a, b, d=0.004):
            p, n = self.tail((0.92 if big else 0.84) + b, -0.36 + a)
            return (p + n * d, n) if p else (None, None)
        self.write(COURIER, "SOJKA", 0.145, behind, navy)
        self.write(COURIER, "balíky po Praze", 0.058, lambda a, b: behind(a, b - 0.075), orange)

    def fit(self, layout):
        car = self.kind not in ("coupe", "pickup", "classic")
        if car and self.kind != "taxi":
            self.carrier(self.bars())
        if self.kind not in ("coupe", "pickup"):
            self.wheels()
        self.stickers()
        self.dashboard()
        self.shade()
        self.flyer()
        if self.kind != "coupe":
            self.towbar()
        if self.kind not in ("coupe", "classic"):
            self.visors()
        if self.kind in VANS:
            self.liveries()
        else:
            self.oval()
            if layout is not None:
                self.child(layout)


bpy.ops.wm.read_factory_settings(use_empty=True)
FONT = bpy.data.fonts.load(str(Path(bpy.utils.resource_path("LOCAL")) / "datafiles/fonts/Inter.woff2"))
found = {body["class"]: (body, raw, base) for body, raw, base in packets()}
found |= {body["class"] + "_old": (body, raw, base) for body, raw, base in packets(old=True)}
packed, report = [], {}
for kind in [*CLASSES, *OLD]:
    body, raw, base = found[kind]
    kit = Kit(body, raw, base)
    # Seats are x, z and width; the rear one is a bench across the car.
    seats = np.array(body["cabin_layout"][9:]).reshape(-1, 3)
    rear = [q for q in seats if q[2] > 0.9]
    kit.fit(rear[0] if rear else None)
    rows = np.array(kit.rows, "<f4")
    index = np.array(kit.index, "<u4")
    assert np.isfinite(rows).all() and len(index) % 3 == 0 and index.max() < len(rows)
    assert np.allclose(np.linalg.norm(rows[:, 3:6], axis=1), 1, atol=1e-3)
    parts = np.floor(rows[:, 12] / 16).astype(int)
    assert (parts[index.reshape(-1, 3)] == parts[index.reshape(-1, 3)[:, :1]]).all()
    packed += [struct.pack("<2I", len(rows), len(index)), rows.tobytes(), index.tobytes()]
    report[kind] = {"vertices": len(rows), "triangles": len(index) // 3, "parts": sorted(set(parts.tolist())), "seats": seats.round(2).tolist()}
    print(kind, json.dumps(report[kind]))
raw = b"SOPKIT01" + b"".join(packed)
(ROOT / "rust/assets/street-kit-v1.bin.gz").write_bytes(gzip.compress(raw, 9, mtime=0))
digest = hashlib.sha256(raw).hexdigest()
inputs = {n: hashlib.sha256(gzip.open(ROOT / f"rust/assets/{n}-v1.bin.gz").read()).hexdigest() for n in ("street-road", "street-extra", "street-old", "formed-sedan", "formed-coupe")}
(ROOT / "rust/assets/street-kit-v1.json").write_text(json.dumps({"bytes": len(raw), "sha256": digest, "inputs": inputs, "bodies": report}, indent=2) + "\n")
print(len(raw), digest)
