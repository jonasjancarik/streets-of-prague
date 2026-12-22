"""Shared tools for the goods that stand in shop windows.

A family script (bistro.py, corner.py, …) builds props once, bakes them all into one
atlas, and arranges copies of them into groups. Run one with

    blender -b --factory-startup --python-exit-code 1 -P assets/shop-goods/bistro.py

and it writes public/shop-goods/<family>.glb with <family>.webp (base colour, with some
occlusion in it), <family>-normal.webp and <family>-orm.webp (R occlusion, G roughness,
B metalness).

Axes here: X along the shopfront, -Y towards the street, Z up, metres. Origin: middle of
the group's back edge, on the sill. In the GLB that is Y up and +Z towards the street.
Nodes are "<group>", "<group>.mid" and "<group>.far". Each has a "goods" primitive, and "goods-glass"
(blended) for clear glass and for the soft contact shadow on the sill, which is black.
COLOR_0 is linear: occlusion between the things in a group times each copy's own tint.
"""
import json
import math
import random
import struct
import sys
import time
from contextlib import contextmanager
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ART = HERE / "art"
OUT = ROOT / "public/shop-goods"


def euler(x=0, y=0, z=0):
    return (Matrix.Rotation(math.radians(z), 4, "Z") @ Matrix.Rotation(math.radians(y), 4, "Y")
            @ Matrix.Rotation(math.radians(x), 4, "X"))


# ---------------------------------------------------------------- materials

class Mat:
    """A procedural Cycles material whose outputs can be baked one at a time."""

    def __init__(self, name):
        self.m = bpy.data.materials.new(name)
        self.m.use_nodes = True
        self.t = self.m.node_tree
        self.t.nodes.clear()
        self.out = self.t.nodes.new("ShaderNodeOutputMaterial")
        self.weight = 1.0

    def node(self, kind, inputs=(), **attrs):
        n = self.t.nodes.new("ShaderNode" + kind)
        for k, v in attrs.items():
            setattr(n, k, v)
        for k, v in dict(inputs).items():
            self.set(n.inputs[k], v)
        return n

    def set(self, socket, value):
        if isinstance(value, bpy.types.NodeSocket):
            self.t.links.new(value, socket)
        elif isinstance(value, (tuple, list)) and len(value) == 3 and socket.type == "RGBA":
            socket.default_value = (*value, 1)
        elif isinstance(value, (int, float)) and socket.type == "RGBA":
            socket.default_value = (value, value, value, 1)
        else:
            socket.default_value = value

    def coord(self, scale=(1, 1, 1), at=(0, 0, 0), turn=(0, 0, 0), kind="Object"):
        # "at" is where a point sits in its own prop; the bake joins them all.
        c = (self.node("UVMap", uv_map="art").outputs[0] if kind == "UV"
             else self.node("Attribute", attribute_name="at").outputs["Vector"])
        return self.node("Mapping", {"Vector": c, "Scale": scale, "Location": at,
                                     "Rotation": [math.radians(a) for a in turn]}).outputs[0]

    def noise(self, scale=10, detail=4, rough=0.5, coord=None, warp=0.0):
        return self.node("TexNoise", {"Vector": coord or self.coord(), "Scale": scale, "Detail": detail,
                                      "Roughness": rough, "Distortion": warp}).outputs["Fac"]

    def cells(self, scale=10, coord=None, feature="F1", jitter=1.0):
        return self.node("TexVoronoi", {"Vector": coord or self.coord(), "Scale": scale, "Randomness": jitter},
                         feature=feature).outputs["Distance"]

    def wave(self, scale, coord=None, warp=0.0, axis="X", detail=2):
        return self.node("TexWave", {"Vector": coord or self.coord(), "Scale": scale, "Distortion": warp,
                                     "Detail": detail}, bands_direction=axis).outputs["Fac"]

    def xyz(self, coord=None):
        return self.node("SeparateXYZ", {"Vector": coord or self.coord()}).outputs

    def ramp(self, fac, *stops, smooth=False):
        n = self.node("ValToRGB", {"Fac": fac})
        r = n.color_ramp
        r.interpolation = "EASE" if smooth else "LINEAR"
        while len(r.elements) < len(stops):
            r.elements.new(0.5)
        for e, (at, c) in zip(r.elements, sorted(stops, key=lambda s: s[0])):
            e.position = at
            e.color = (*c, 1) if isinstance(c, (tuple, list)) else (c, c, c, 1)
        return n.outputs[0]

    def mix(self, fac, a, b, how="MIX"):
        n = self.node("Mix", data_type="RGBA", blend_type=how)
        n.clamp_result = True
        self.set(n.inputs[0], fac)
        self.set(n.inputs[6], a)
        self.set(n.inputs[7], b)
        return n.outputs[2]

    def math(self, op, a, b=0.0, c=0.0, clamp=False):
        n = self.node("Math", operation=op, use_clamp=clamp)
        for i, v in enumerate((a, b, c)):
            self.set(n.inputs[i], v)
        return n.outputs[0]

    def picture(self, name, coord=None, box=False, colour=True, extend="REPEAT"):
        path = ART / name
        image = bpy.data.images.load(str(path), check_existing=True)
        image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
        n = self.node("TexImage", {"Vector": coord or self.coord(kind="UV")}, image=image, extension=extend)
        if box:
            n.projection, n.projection_blend = "BOX", 0.15
        return n.outputs[0]

    def grey(self, colour):
        return self.node("RGBToBW", {"Color": colour}).outputs[0]

    def tone(self, colour, hue=0.5, sat=1.0, val=1.0):
        return self.node("HueSaturation", {"Color": colour, "Hue": hue, "Saturation": sat, "Value": val}).outputs[0]

    def edge(self, radius=0.002, gain=6.0):
        """1 on convex or concave edges, 0 on faces: for wear and pooled glaze."""
        soft = self.node("Bevel", {"Radius": radius}, samples=16).outputs[0]
        hard = self.node("NewGeometry").outputs["Normal"]
        dot = self.node("VectorMath", {0: soft, 1: hard}, operation="DOT_PRODUCT").outputs["Value"]
        return self.math("MULTIPLY", self.math("SUBTRACT", 1.0, dot), gain, clamp=True)

    def dusty(self, base, amount=0.35, colour=(0.42, 0.40, 0.37), up=True, scale=22):
        """Household dust: patchy, and only where it can settle."""
        patch = self.ramp(self.noise(scale, 5, 0.65), (0.30, 0.25), (0.70, 1.0))
        if up:
            z = self.node("SeparateXYZ", {"Vector": self.node("NewGeometry").outputs["Normal"]}).outputs[2]
            patch = self.math("MULTIPLY", patch, self.ramp(z, (0.55, 0.0), (0.95, 1.0)))
        return self.mix(self.math("MULTIPLY", patch, amount), base, colour)

    def splash(self, base, height, colour=(0.20, 0.175, 0.145)):
        """Dried street water and grit, thick at the ground and gone at this height."""
        z = self.xyz()[2]
        spots = self.noise(1, 5, 0.75, coord=self.coord(scale=(70, 70, 28)))
        reach = self.math("SUBTRACT", 1.0, self.math("DIVIDE", z, height), clamp=True)
        return self.mix(self.ramp(self.math("ADD", self.math("MULTIPLY", reach, 0.55), self.math("MULTIPLY", spots, 0.62)),
                                  (0.50, 0.0), (0.78, 0.75)), base, colour)

    def cavity(self, distance=0.02):
        """1 in corners and creases, 0 in the open: for dirt."""
        ao = self.node("AmbientOcclusion", {"Distance": distance}, samples=16, only_local=True).outputs["AO"]
        return self.math("SUBTRACT", 1.0, ao, clamp=True)

    def bump(self, height, depth=0.001, strength=1.0, under=None, bevel=0.0):
        inputs = {"Height": height, "Distance": depth, "Strength": strength}
        if under is None and bevel:
            under = self.node("Bevel", {"Radius": bevel}, samples=16).outputs[0]
        if under is not None:
            inputs["Normal"] = under
        return self.node("Bump", inputs).outputs[0]

    def finish(self, base, rough=0.5, metal=0.0, normal=None, bevel=0.0, weight=1.0, occlusion=0.1):
        """weight: how much atlas room it gets; occlusion: reach of the baked occlusion, metres."""
        if normal is None and bevel:
            normal = self.node("Bevel", {"Radius": bevel}, samples=16).outputs[0]
        self.weight = weight
        ao = self.node("AmbientOcclusion", {"Distance": occlusion}, samples=24, only_local=True).outputs["AO"]
        orm = self.node("CombineColor", {0: ao, 1: rough, 2: metal}).outputs[0]
        shader = self.node("BsdfPrincipled", {"Base Color": base, "Roughness": rough, "Metallic": metal})
        if normal is not None:
            self.set(shader.inputs["Normal"], normal)
        self.ends = {"base": self.node("Emission", {"Color": base}).outputs[0],
                     "orm": self.node("Emission", {"Color": orm}).outputs[0],
                     "normal": shader.outputs[0]}
        self.target = self.node("TexImage")
        self.t.nodes.active = self.target
        MATS[self.m.name] = self
        return self.m.name

    def aim(self, end, image):
        self.t.links.new(self.ends[end], self.out.inputs[0])
        self.target.image = image
        self.t.nodes.active = self.target


MATS = {}
GLASS = {}


def glass(name, colour=(0.8, 0.9, 0.88), alpha=0.16):
    """Clear glass or liquid behind it: goes to the blended primitive with these factors."""
    GLASS[name] = (*colour, alpha)
    if name not in bpy.data.materials:
        bpy.data.materials.new(name)
    return name


# ---------------------------------------------------------------- shapes

class Shape:
    """Vertices, faces, metre-true UVs for the atlas and 0..1 "art" UVs for pictures."""

    def __init__(self):
        self.v, self.f, self.uv, self.art, self.mat, self.weight = [], [], [], [], [], []
        self.m = Matrix.Identity(4)
        self.island = 0
        self.w = 1.0

    @contextmanager
    def at(self, x=0, y=0, z=0, rot=(0, 0, 0), scale=1.0):
        old = self.m
        size = scale if isinstance(scale, (tuple, list)) else (scale,) * 3
        self.m = old @ Matrix.Translation((x, y, z)) @ euler(*rot) @ Matrix.Diagonal((*size, 1))
        yield self
        self.m = old

    @contextmanager
    def density(self, w):
        old, self.w = self.w, self.w * w
        yield self
        self.w = old

    def _island(self):
        self.island += 1
        return self.island * 50.0

    def vert(self, p):
        self.v.append(self.m @ Vector(p))
        return len(self.v) - 1

    def face(self, idx, uv, art, mat):
        self.f.append(tuple(idx))
        self.uv.append([(u * self.w, v * self.w) for u, v in uv])
        self.art.append(list(art))
        self.mat.append(mat)

    def grid(self, fn, nu, nv, mat, size, closed=False, flip=False, art=(0, 0, 1, 1), keep=None):
        """fn(u, v) -> point, u and v from 0 to 1; size: its width and height in metres."""
        off = self._island()
        cols = nu if closed else nu + 1
        ids = [[self.vert(fn(i / nu, j / nv)) for i in range(cols)] for j in range(nv + 1)]
        for j in range(nv):
            for i in range(nu):
                if keep and not keep(i, j):
                    continue
                corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                if flip:
                    corners.reverse()
                self.face([ids[b][a % cols] for a, b in corners],
                          [(off + a / nu * size[0], b / nv * size[1]) for a, b in corners],
                          [(art[0] + a / nu * (art[2] - art[0]), art[1] + b / nv * (art[3] - art[1])) for a, b in corners], mat)

    def lathe(self, profile, segs, mat, disc=None, turn=0.0, squash=None):
        """Turn (radius, z) points about Z. Going up the outside, or down the inside."""
        off = self._island()
        rmax = max(r for r, _ in profile)
        rise = sum(abs(b[1] - a[1]) for a, b in zip(profile, profile[1:]))
        run = sum(abs(b[0] - a[0]) for a, b in zip(profile, profile[1:]))
        disc = run > rise * 1.4 if disc is None else disc
        length = [0.0]
        for a, b in zip(profile, profile[1:]):
            length.append(length[-1] + math.dist(a, b))
        if disc:  # radius on the picture is distance along the surface
            inner = profile[0][0] < profile[-1][0]
            start = profile[0][0] if inner else profile[-1][0]
            along = [start + (l if inner else length[-1] - l) for l in length]
        rings = []
        for r, z in profile:
            if r < 1e-6:
                rings.append([self.vert((0, 0, z))] * segs)
            else:
                ring = []
                for i in range(segs):
                    a = 2 * math.pi * (i / segs + turn)
                    x, y = r * math.cos(a), r * math.sin(a)
                    if squash:
                        x, y = squash(x, y, z)
                    ring.append(self.vert((x, y, z)))
                rings.append(ring)

        def uv(i, j):
            a = 2 * math.pi * (i / segs + turn)
            if disc:
                return off + along[j] * math.cos(a), along[j] * math.sin(a)
            return off + i / segs * 2 * math.pi * rmax, length[j]

        def art(i, j):
            a = 2 * math.pi * i / segs
            if disc:
                k = along[j] / max(along)
                return 0.5 + 0.5 * k * math.cos(a), 0.5 + 0.5 * k * math.sin(a)
            return i / segs, length[j] / length[-1]

        for j in range(len(profile) - 1):
            for i in range(segs):
                corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                if profile[j][0] < 1e-6:
                    corners = [(i, j), (i + 1, j + 1), (i, j + 1)]
                elif profile[j + 1][0] < 1e-6:
                    corners = [(i, j), (i + 1, j), (i, j + 1)]
                self.face([rings[b][a % segs] for a, b in corners], [uv(*c) for c in corners], [art(*c) for c in corners], mat)

    def label(self, r, z0, z1, arc, mat, segs=8, facing=-90, proud=0.0004, r1=None, body=0):
        """A paper label wrapped round a bottle, reading left to right from outside.

        body: the bottle's own segments, so that the label's facets lie on the bottle's.
        """
        r0, r1 = r + proud, (r if r1 is None else r1) + proud
        if body:
            segs = max(1, round(arc / 360 * body))
            arc = segs * 360 / body
            facing = (round((facing - arc / 2) / 360 * body)) * 360 / body + arc / 2
        a0 = math.radians(facing - arc / 2)

        def at(u, v):
            a, rr = a0 + math.radians(arc) * u, r0 + (r1 - r0) * v
            return rr * math.cos(a), rr * math.sin(a), z0 + (z1 - z0) * v
        self.grid(at, segs, 1, mat, (math.radians(arc) * r0, math.hypot(z1 - z0, r1 - r0)))

    def box(self, size, mat, at=(0, 0, 0), bevel=0.0, steps=1, cuts=(1, 1, 1), skip="", faces=None):
        """A box from its middle. skip: sides left out, of "+x -x +y -y +z -z"."""
        b = bmesh.new()
        bmesh.ops.create_cube(b, size=1)
        bmesh.ops.scale(b, vec=size, verts=b.verts)
        for axis, n in enumerate(cuts):
            for k in range(1, n):
                co, no = [0, 0, 0], [0, 0, 0]
                co[axis], no[axis] = size[axis] * (k / n - 0.5), 1
                bmesh.ops.bisect_plane(b, geom=b.verts[:] + b.edges[:] + b.faces[:], plane_co=co, plane_no=no)
        if bevel:
            sharp = [e for e in b.edges if e.calc_face_angle(0) > 1]
            bmesh.ops.bevel(b, geom=sharp, offset=bevel, segments=steps, profile=0.5, affect="EDGES")
        b.normal_update()
        off = [self._island() for _ in range(6)]
        ids = {v: self.vert(v.co + Vector(at)) for v in b.verts}
        dropped = skip.split()
        for f in b.faces:
            n = f.normal
            axis = max((2, 1, 0), key=lambda i: round(abs(n[i]), 3))
            side = f"{'+' if n[axis] > 0 else '-'}{'xyz'[axis]}"
            if side in dropped and abs(n[axis]) > 0.999:
                continue
            p, q = {0: (1, 2), 1: (0, 2), 2: (0, 1)}[axis]
            flip = -1 if side in ("-x", "+y", "-z") else 1
            uv = [(flip * v.co[p], v.co[q]) for v in f.verts]
            base = off[axis * 2 + (n[axis] > 0)]
            self.face([ids[v] for v in f.verts], [(base + u, w) for u, w in uv],
                      [(u / size[p] + 0.5, w / size[q] + 0.5) for u, w in uv], (faces or {}).get(side, mat))
        b.free()

    def tube(self, path, r, segs, mat, caps=True, closed=False):
        """A round bar along points; r is one radius or one for each point."""
        pts = [Vector(p) for p in path]
        n = len(pts)
        radii = r if isinstance(r, (list, tuple)) else [r] * n
        off = self._island()
        rings, up = [], None
        for i, p in enumerate(pts):
            a = pts[(i - 1) % n] if closed else pts[max(i - 1, 0)]
            b = pts[(i + 1) % n] if closed else pts[min(i + 1, n - 1)]
            d = (b - a).normalized()
            if up is None:
                up = d.orthogonal().normalized()
            up = (up - d * up.dot(d)).normalized()
            side = d.cross(up)
            rings.append([self.vert(p + (up * math.cos(t) + side * math.sin(t)) * radii[i])
                          for t in (2 * math.pi * k / segs for k in range(segs))])
        length = [0.0]
        for i in range(n if closed else n - 1):
            length.append(length[-1] + (pts[(i + 1) % n] - pts[i]).length)
        big = max(radii)
        for i in range(len(length) - 1):
            for k in range(segs):
                corners = [(k, i), (k + 1, i), (k + 1, i + 1), (k, i + 1)]
                self.face([rings[b % n][a % segs] for a, b in corners],
                          [(off + a / segs * 2 * math.pi * big, length[b]) for a, b in corners],
                          [(a / segs, length[b] / length[-1]) for a, b in corners], mat)
        if caps and not closed:
            for ring, at, flip in ((rings[0], 0, True), (rings[-1], n - 1, False)):
                off = self._island()
                order = range(segs - 1, -1, -1) if flip else range(segs)
                c = [(math.cos(2 * math.pi * k / segs), math.sin(2 * math.pi * k / segs)) for k in order]
                self.face([ring[k] for k in order], [(off + x * radii[at], y * radii[at]) for x, y in c],
                          [(0.5 + x / 2, 0.5 + y / 2) for x, y in c], mat)

    def loft(self, w, d, r, rings, mat, corner=3, disc=None):
        """A rounded rectangle carried through (inset, z) rings: trays, trims, soft boxes.

        Rings run up the outside, over the rim and down the inside, as for lathe.
        """
        off = self._island()
        rows = []
        for inset, z in rings:
            x, y, k = w / 2 - inset, d / 2 - inset, max(0.0004, r - inset)
            row = []
            for q, (cx, cy) in enumerate(((x - k, y - k), (k - x, y - k), (k - x, k - y), (x - k, k - y))):
                for i in range(corner + 1):
                    a = math.pi / 2 * (q + i / corner)
                    row.append((cx + k * math.cos(a), cy + k * math.sin(a), z))
            rows.append(row)
        n = len(rows[0])
        run, along = [0.0], [0.0]
        for i in range(n):
            run.append(run[-1] + math.dist(rows[0][i], rows[0][(i + 1) % n]))
        for a, b in zip(rings, rings[1:]):
            along.append(along[-1] + math.dist(a, b))
        ids = [[self.vert(p) for p in row] for row in rows]
        for j in range(len(rings) - 1):
            for i in range(n):
                corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                self.face([ids[b][a % n] for a, b in corners], [(off + run[a], along[b]) for a, b in corners],
                          [(run[a] / run[-1], along[b] / along[-1]) for a, b in corners], mat)

    def slab(self, outline, low, high, mat, side=None, bevel=0.0):
        """Stand a flat outline (counter-clockwise x, y) up between two heights."""
        n = len(outline)
        for z, flip in ((high, False), (low, True)):
            off = self._island()
            pts = list(reversed(outline)) if flip else outline
            self.face([self.vert((x, y, z)) for x, y in pts], [(off + (-x if flip else x), y) for x, y in pts], pts, mat)
        off, run = self._island(), 0.0
        a = [self.vert((x, y, low)) for x, y in outline]
        b = [self.vert((x, y, high)) for x, y in outline]
        for i in range(n):
            j, step = (i + 1) % n, math.dist(outline[i], outline[(i + 1) % n])
            uv = [(off + run, low), (off + run + step, low), (off + run + step, high), (off + run, high)]
            self.face([a[i], a[j], b[j], b[i]], uv, uv, side or mat)
            run += step

    def object(self, name, angle=40):
        me = bpy.data.meshes.new(name)
        me.from_pydata([tuple(v) for v in self.v], [], self.f)
        names = list(dict.fromkeys(self.mat))
        for n in names:
            me.materials.append(bpy.data.materials[n])
        me.polygons.foreach_set("material_index", [names.index(m) for m in self.mat])
        me.polygons.foreach_set("use_smooth", [True] * len(self.f))
        for layer, data in (("UVMap", self.uv), ("art", self.art)):
            uv = me.uv_layers.new(name=layer)
            uv.data.foreach_set("uv", [c for f in data for p in f for c in p])
        me.uv_layers.active = me.uv_layers["UVMap"]
        me.validate()
        me.update()
        at = me.attributes.new("at", "FLOAT_VECTOR", "POINT")
        at.data.foreach_set("vector", [c for v in self.v for c in v])
        me.set_sharp_from_angle(angle=math.radians(angle))
        o = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(o)
        return o


# ---------------------------------------------------------------- family

class Family:
    def __init__(self, name, size=2048, seed=1):
        self.name, self.size = name, size
        self.props, self.far, self.groups = {}, {}, {}
        self.rounds = ()  # beginnings of the names of props that must stay round in the middle version
        self.random = random.Random(seed)
        bpy.ops.wm.read_factory_settings(use_empty=True)
        MATS.clear()
        GLASS.clear()
        self.clock = time.time()

    def log(self, *words):
        print(f"[{time.time() - self.clock:6.1f}s]", *words, flush=True)

    def prop(self, name, shape, angle=40, far=20):
        """far: how many triangles it keeps in the far version, 0 to leave it out."""
        o = shape.object(name, angle)
        o.location.x = len(self.props) * 3.0
        self.props[name], self.far[name] = o, far
        return name

    def group(self, name, label, trades, width, depth, stands="sill"):
        """stands: "sill" (origin in the middle of the back edge), "floor" (middle of the
        footprint) or "" (fixed to a wall or ceiling, so it throws no shadow below)."""
        g = Group(self, name, label, trades, width, depth, stands)
        self.groups[name] = g
        return g

    def join(self, name, label, trades, width, parts):
        """Groups side by side as one, for a wide sill. parts: (group, its x)."""
        g = self.group(name, label, trades, width, max(self.groups[p].depth for p, _ in parts))
        for part, x in parts:
            g.items += [(prop, Matrix.Translation((x, 0, 0)) @ m, tint, far) for prop, m, tint, far in self.groups[part].items]
        return g

    def pack(self):
        solid = []
        for o in self.props.values():
            uv = o.data.uv_layers["UVMap"].data
            for p in o.data.polygons:
                name = o.data.materials[p.material_index].name
                w = MATS[name].weight if name in MATS else 0.0
                for i in p.loop_indices:
                    uv[i].uv = uv[i].uv * w
            if any(m.name in MATS for m in o.data.materials):
                solid.append(o)
        bpy.ops.object.select_all(action="DESELECT")
        for o in solid:
            o.select_set(True)
        bpy.context.view_layer.objects.active = solid[0]
        before = sum(self._area(o) for o in solid)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.select_all(action="SELECT")
        bpy.ops.uv.pack_islands(rotate=True, rotate_method="CARDINAL", scale=True, margin_method="FRACTION",
                                margin=5 / self.size, shape_method="CONCAVE")
        bpy.ops.object.mode_set(mode="OBJECT")
        after = sum(self._area(o) for o in solid)
        self.log(f"atlas {after:.0%} full, {math.sqrt(after / before) * self.size / 1000:.2f} px/mm at weight 1")
        self.solid = solid

    @staticmethod
    def _area(o):
        uv = np.empty(len(o.data.loops) * 2)
        o.data.uv_layers["UVMap"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        total = 0.0
        for p in o.data.polygons:
            q = uv[p.loop_start:p.loop_start + p.loop_total]
            total += abs(np.dot(q[:, 0], np.roll(q[:, 1], 1)) - np.dot(q[:, 1], np.roll(q[:, 0], 1))) / 2
        return total

    def bake(self, quick=False):
        scene = bpy.context.scene
        scene.render.engine = "CYCLES"
        prefs = bpy.context.preferences.addons["cycles"].preferences
        for kind in ("OPTIX", "CUDA"):
            try:
                prefs.compute_device_type = kind
                break
            except TypeError:
                pass
        prefs.get_devices()
        for d in prefs.devices:
            d.use = True
        scene.cycles.device = "GPU"
        n = self.size
        images = {}
        copies = []
        for o in self.solid:
            c = o.copy()
            c.data = o.data.copy()
            scene.collection.objects.link(c)
            copies.append(c)
        for o in bpy.data.objects:
            o.hide_render = True
        bpy.ops.object.select_all(action="DESELECT")
        for c in copies:
            c.select_set(True)
        whole = bpy.context.view_layer.objects.active = copies[0]
        bpy.ops.object.join()
        whole.hide_render = False
        whole.data.uv_layers.active = whole.data.uv_layers["UVMap"]
        for end, samples in (("base", 32), ("orm", 48), ("normal", 32)):
            image = bpy.data.images.new(f"{self.name}-{end}", n, n, float_buffer=True, is_data=True)
            for m in MATS.values():
                m.aim(end, image)
            scene.cycles.samples = 4 if quick else samples
            scene.cycles.use_denoising = False
            bpy.ops.object.bake(type="NORMAL" if end == "normal" else "EMIT", use_clear=True, margin=6, margin_type="EXTEND")
            px = np.empty(n * n * 4, np.float32)
            image.pixels.foreach_get(px)
            images[end] = px.reshape(n, n, 4)
            self.log("baked", end)
        bpy.data.objects.remove(whole)
        base, orm, normal = images["base"], images["orm"], images["normal"]
        # Half of the occlusion goes into the colour, for renderers that ignore the map.
        base[..., :3] *= 0.5 + 0.5 * orm[..., :1]
        srgb = np.where(base[..., :3] <= 0.0031308, base[..., :3] * 12.92,
                        1.055 * np.clip(base[..., :3], 1e-6, 1) ** (1 / 2.4) - 0.055)
        base[..., :3] = np.clip(srgb, 0, 1)
        OUT.mkdir(parents=True, exist_ok=True)
        for end, px, quality in (("", base, 88), ("-orm", orm, 88), ("-normal", normal, 92)):
            px[..., 3] = 1
            image = bpy.data.images.new("save", n, n, is_data=True)
            image.pixels.foreach_set(np.clip(px, 0, 1).ravel())
            image.file_format = "WEBP"
            image.filepath_raw = str(OUT / f"{self.name}{end}.webp")
            image.save(quality=quality)
        self.log("saved the atlas")

    def build(self):
        quick = "--quick" in sys.argv
        used = {item[0] for g in self.groups.values() for item in g.items}
        for name in [n for n in self.props if n not in used]:
            bpy.data.objects.remove(self.props.pop(name))
        self.pack()
        if "--no-bake" not in sys.argv:
            self.bake(quick)
        nodes = []
        for g in self.groups.values():
            near, mid, far = g.mesh(0), g.mesh(1), g.mesh(2)
            print(f"{g.name}: {near.count} triangles near, {mid.count} middle, {far.count} far")
            used = {}
            for prop, *_ in g.items:
                used[prop] = used.get(prop, 0) + sum(len(p.vertices) - 2 for p in self.props[prop].data.polygons)
            print("    ", ", ".join(f"{k} {v}" for k, v in sorted(used.items(), key=lambda kv: -kv[1])))
            nodes += [(g.name, near), (f"{g.name}.mid", mid), (f"{g.name}.far", far)]
        write_glb(OUT / f"{self.name}.glb", self.name, nodes, {g.name: g.about() for g in self.groups.values()})
        self.log("wrote", f"{self.name}.glb")


class Baked:
    """Plain vertex arrays for one node: opaque and blended corners."""


class Group:
    def __init__(self, family, name, label, trades, width, depth, stands):
        self.family, self.name, self.label, self.trades = family, name, label, trades
        self.width, self.depth, self.stands, self.items = width, depth, stands, []

    def about(self):
        return {"stands": self.stands, "label": self.label, "trades": self.trades, "width": self.width, "depth": self.depth}

    def add(self, prop, x=0, y=0, z=0, turn=0, tilt=(0, 0), scale=1.0, tint=(1, 1, 1), far=True, yaw=0, pivot=(0, 0, 0)):
        """y: how far its middle is in front of the back edge (positive towards the street).

        turn spins it on its own foot, then tilt leans it, then yaw swings the leaning thing round.
        pivot: the point of the prop that lands on x, y, z.
        """
        size = scale if isinstance(scale, (tuple, list)) else (scale,) * 3
        m = (Matrix.Translation((x, -y, z)) @ euler(0, 0, yaw) @ euler(tilt[0], tilt[1], 0) @ euler(0, 0, turn)
             @ Matrix.Diagonal((*size, 1)) @ Matrix.Translation([-v for v in pivot]))
        self.items.append((prop, m, tint if isinstance(tint, (tuple, list)) else (tint,) * 3, far))
        return self

    def mesh(self, level):
        """level: 0 near, 1 middle, 2 far."""
        far = level == 2
        cache, points, normals, tangents, uvs, tints, solid, polys = {}, [], [], [], [], [], [], []
        base = 0
        for prop, m, tint, wanted in self.items:
            keep = self.family.far[prop] if level else 0
            if far and not (wanted and keep):
                continue
            if level == 1:  # halfway between the two in ratio
                full = sum(len(q.vertices) - 2 for q in self.family.props[prop].data.polygons)
                keep = max(8, 1.15 * math.sqrt(full * keep)) if keep else full
                # The shopfronts show this level from 1.5 m, where round things must stay round.
                keep = max(keep, 0.62 * full) if prop.startswith(tuple(self.family.rounds)) else keep
            if prop not in cache:
                cache[prop] = corners(self.family.props[prop], keep)
            p, n, t, uv, mats = cache[prop]
            r = np.array(m.to_3x3())
            inv = np.linalg.inv(r).T
            q = p @ r.T + np.array(m.translation)
            nn = n @ inv.T
            nn /= np.linalg.norm(nn, axis=1, keepdims=True) + 1e-9
            tt = t[:, :3] @ r.T
            tt /= np.linalg.norm(tt, axis=1, keepdims=True) + 1e-9
            points.append(q)
            normals.append(nn)
            tangents.append(np.hstack([tt, t[:, 3:]]))
            uvs.append(uv)
            colour = np.ones((len(q), 4))
            colour[:, :3] = tint
            clear = np.zeros(len(q), bool)
            for i, name in enumerate(mats):
                if name in GLASS:
                    colour[i] = GLASS[name]
                    clear[i] = True
            tints.append(colour)
            solid.append(~clear)
        p, n, t, uv, c, ok = (np.concatenate(a) for a in (points, normals, tangents, uvs, tints, solid))
        tri = p.reshape(-1, 3, 3)
        opaque = ok[::3]
        near, away = (0.0, -0.5) if self.stands == "sill" else (self.depth / 2 + 0.08, -self.depth / 2 - 0.08)
        w = self.width / 2 + (0.02 if self.stands == "sill" else 0.08)
        faces = [tuple(map(tuple, f)) for f in tri[opaque]]
        verts = [Vector(v) for f in faces for v in f]
        things = BVHTree.FromPolygons(verts, [(i, i + 1, i + 2) for i in range(0, len(verts), 3)])
        light = occlusion(things, p, n, floor=bool(self.stands))
        c[:, :3] *= np.where(ok, 0.12 + 0.88 * light, 1)[:, None]
        # The soft shadow that the group throws on the sill.
        step = (0.065, 0.10, 0.17)[level]
        nx, ny = max(2, round(w * 2 / step)), max(2, round((near - away) / step))
        gx, gy = np.linspace(-w, w, nx + 1), np.linspace(near, away, ny + 1)
        sill = np.array([(x, y, 0.0015) for y in gy for x in gx])
        up = np.tile([0.0, 0.0, 1.0], (len(sill), 1))
        shade = 1 - occlusion(things, sill, up, floor=False, reach=0.4)
        for k, (x, y, _) in enumerate(sill):  # fades out at the rim, except at the back
            edge = min((w - abs(x)) / 0.05, (y - away) / 0.02, 1, 1 if self.stands == "sill" else (near - y) / 0.05)
            shade[k] *= max(edge, 0)
        quads = []
        for j in range(ny if self.stands else 0):
            for i in range(nx):
                a = j * (nx + 1) + i
                q = (a, a + nx + 1, a + nx + 2, a + 1)
                if max(shade[k] for k in q) > 0.02:
                    quads += [q[0], q[1], q[2], q[0], q[2], q[3]]
        b = Baked()
        s = np.array(quads, int).reshape(-1)
        flat = np.tile([1.0, 0.0, 0.0, 1.0], (len(s), 1))
        ink = np.zeros((len(s), 4))
        ink[:, 3] = shade[s] * 0.8
        keep = ~ok
        b.solid = (p[ok], n[ok], t[ok], uv[ok], c[ok])
        b.clear = (np.vstack([sill[s], p[keep]]), np.vstack([up[s], n[keep]]), np.vstack([flat, t[keep]]),
                   np.vstack([np.zeros((len(s), 2)), uv[keep]]), np.vstack([ink, c[keep]]))
        b.count = (len(b.solid[0]) + len(b.clear[0])) // 3
        return b


def corners(o, keep):
    """Triangle corners of a prop in its own space, after decimation if asked."""
    me = o.data.copy()
    size = sum(len(q.vertices) - 2 for q in me.polygons)
    keep = min(1, keep / size) if keep else 1
    if keep < 1:
        tmp = bpy.data.objects.new("tmp", me)
        bpy.context.scene.collection.objects.link(tmp)
        weld = tmp.modifiers.new("weld", "WELD")
        weld.merge_threshold = 0.0002
        mod = tmp.modifiers.new("less", "DECIMATE")
        mod.ratio = keep
        deps = bpy.context.evaluated_depsgraph_get()
        me = bpy.data.meshes.new_from_object(tmp.evaluated_get(deps))
        bpy.data.objects.remove(tmp)
    b = bmesh.new()
    b.from_mesh(me)
    bmesh.ops.triangulate(b, faces=b.faces[:])
    b.to_mesh(me)
    b.free()
    me.uv_layers.active = me.uv_layers["UVMap"]
    me.calc_tangents(uvmap="UVMap")
    count = len(me.loops)
    p = np.array([me.vertices[l.vertex_index].co[:] for l in me.loops])
    n = np.array([l.normal[:] for l in me.loops])
    t = np.array([(*l.tangent, l.bitangent_sign) for l in me.loops])
    if keep < 1:
        # Thinning folds sheets onto themselves, and their normals cancel out: use the face's own.
        side = np.cross(p[1::3] - p[::3], p[2::3] - p[::3])
        long = np.linalg.norm(side, axis=1, keepdims=True)
        side = np.repeat(np.where(long > 1e-12, side / np.maximum(long, 1e-12), (0.0, 0.0, 1.0)), 3, 0)
        off = (np.sum(n * side, 1) < 0.1) | (np.linalg.norm(n, axis=1) < 0.9)
        n[off] = side[off]
    lost = np.linalg.norm(t[:, :3], axis=1) < 0.5
    t[lost, :3] = [Vector(v).orthogonal().normalized() for v in n[lost]] if lost.any() else t[lost, :3]
    uv = np.empty(count * 2)
    me.uv_layers["UVMap"].data.foreach_get("uv", uv)
    mats = [None] * count
    for poly in me.polygons:
        for i in poly.loop_indices:
            mats[i] = me.materials[poly.material_index].name
    return p, n, t, uv.reshape(-1, 2), mats


# Directions over a hemisphere, more of them near the normal, the same every run.
RAYS = [(math.sqrt(u) * math.cos(a), math.sqrt(u) * math.sin(a), math.sqrt(1 - u))
        for u, a in (((i + 0.5) / 40, i * 2.399963) for i in range(40))]


def occlusion(things, points, normals, floor, reach=0.25):
    out, seen = np.empty(len(points)), {}
    for k, (p, n) in enumerate(zip(points, normals)):
        key = (*np.round(p, 4), *np.round(n, 2))
        if key not in seen:
            z = Vector(n)
            x = z.orthogonal().normalized()
            y = z.cross(x)
            at, open_ = Vector(p) + z * 0.0025, 0.0
            for a, b, c in RAYS:
                d = x * a + y * b + z * c
                hit = things.ray_cast(at, d, reach)[3]
                if floor and d.z < -1e-4 and at.z > 0:
                    down = -at.z / d.z
                    if down < reach and (hit is None or down < hit):
                        # The sill sends some light back up.
                        open_ += 0.45 + 0.55 * down / reach
                        continue
                # What stands close by is lit too and passes some of it on.
                open_ += 1 if hit is None else 0.24 + 0.56 * hit / reach
            seen[key] = open_ / len(RAYS)
        out[k] = seen[key]
    return out


# ---------------------------------------------------------------- glb

def write_glb(path, atlas, nodes, groups):
    views, accessors, meshes, data = [], [], [], bytearray()

    def put(a, kind, comp, target, bounds=False, norm=False):
        while len(data) % 4:
            data.append(0)
        raw = a.tobytes()
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(raw), "target": target})
        data.extend(raw)
        acc = {"bufferView": len(views) - 1, "componentType": comp, "count": len(a) if kind != "SCALAR" else a.size, "type": kind}
        if norm:
            acc["normalized"] = True
        if bounds:
            acc["min"], acc["max"] = a.min(0).tolist(), a.max(0).tolist()
        accessors.append(acc)
        return len(accessors) - 1

    def turn(a):  # Z up to Y up
        return np.stack([a[:, 0], a[:, 2], -a[:, 1]], 1)

    for name, mesh in nodes:
        prims = []
        for material, (p, n, t, uv, c) in ((0, mesh.solid), (1, mesh.clear)):
            if not len(p):
                continue
            flat = np.hstack([turn(p), turn(n), turn(t[:, :3]), t[:, 3:], uv[:, :1], 1 - uv[:, 1:]]).astype(np.float32)
            rgba = np.round(np.clip(c, 0, 1) * 65535).astype(np.uint16)
            key = np.hstack([np.round(flat, 5), rgba])
            _, first, index = np.unique(key, axis=0, return_index=True, return_inverse=True)
            index = index.ravel()
            # Vertices in the order that triangles use them.
            order = np.full(len(first), -1)
            seen = np.sort(np.unique(index, return_index=True)[1])
            order[index[seen]] = np.arange(len(seen))
            flat, rgba, index = flat[seen], rgba[seen], order[index]
            wide = len(flat) > 65535
            prims.append({"material": material, "attributes": {
                "POSITION": put(flat[:, :3], "VEC3", 5126, 34962, bounds=True),
                "NORMAL": put(flat[:, 3:6], "VEC3", 5126, 34962), "TANGENT": put(flat[:, 6:10], "VEC4", 5126, 34962),
                "TEXCOORD_0": put(flat[:, 10:12], "VEC2", 5126, 34962), "COLOR_0": put(rgba, "VEC4", 5123, 34962, norm=True)},
                "indices": put(index.astype(np.uint32 if wide else np.uint16), "SCALAR", 5125 if wide else 5123, 34963)})
        meshes.append({"name": name, "primitives": prims})

    def texture(i):
        return {"index": i}
    doc = {
        "asset": {"version": "2.0", "generator": "assets/shop-goods/kit.py"},
        "extensionsUsed": ["EXT_texture_webp"], "extensionsRequired": ["EXT_texture_webp"],
        "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": [{"name": n, "mesh": i, **({"extras": groups[n]} if n in groups else {})} for i, (n, _) in enumerate(nodes)],
        "meshes": meshes, "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": 0}],
        "images": [{"uri": f"{atlas}{end}.webp", "mimeType": "image/webp"} for end in ("", "-normal", "-orm")],
        "samplers": [{"magFilter": 9729, "minFilter": 9987}],
        "textures": [{"sampler": 0, "extensions": {"EXT_texture_webp": {"source": i}}} for i in range(3)],
        "materials": [
            {"name": "goods", "normalTexture": texture(1), "occlusionTexture": texture(2),
             "pbrMetallicRoughness": {"baseColorTexture": texture(0), "metallicRoughnessTexture": texture(2)}},
            {"name": "goods-glass", "alphaMode": "BLEND", "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 0.06}}]}
    while len(data) % 4:
        data.append(0)
    doc["buffers"][0]["byteLength"] = len(data)
    text = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(data)))
        f.write(struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(data), b"BIN\0") + bytes(data))
