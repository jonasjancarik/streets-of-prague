"""Writes the parts of shop_kit.py for the game: rust/assets/shop-kit-v1.bin.

  blender -b -P assets/facades/shop-kit-export.py [-- GOODS.glb#GROUP ...]

The window goods come from public/shop-goods, one group at a time: bistro.glb#bistro-noodles
becomes the parts goods:noodles and goods-glass:noodles, books.glb#books-wide goods:books-wide.

Every corner is a straight sum of the shopfront's measures (width, height, sill ...), so the
game can set a part to any size without stretching its sections. Shade in the corners is
worked out here by casting rays from each corner in the assembled front.
"""
import math
import random
import struct
import sys
import zlib
from dataclasses import astuple, replace
from pathlib import Path

from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shop_kit  # noqa: E402
import shop_life  # noqa: E402

FIELDS = ("W", "T", "S", "F", "H", "R")
RANGE = {"W": (2.0, 5.6), "T": (2.62, 3.2), "S": (0.5, 0.8), "F": (0.04, 0.45), "H": (0.3, 0.6), "R": (0.8, 1.4)}


def run(part, p):
    k = shop_kit.Kit()
    part(k, p)
    return k.faces


def shade(p):
    """Rays against the whole front, its wall and the pavement."""
    wide = p.W > 4
    parts = (shop_kit.opening, shop_kit.joinery2 if wide else shop_kit.joinery, shop_kit.stallriser, shop_kit.door, shop_kit.step,
             shop_kit.display, shop_kit.awning_wide if wide else shop_kit.awning, shop_kit.sign)
    faces = [f for part in parts for f in run(part, p) if f[1] != "glass"]
    W, T = p.W, p.T
    wall = [((-5, 0, 0), (0, 0, 0), (0, 6, 0), (-5, 6, 0)), ((W, 0, 0), (W + 5, 0, 0), (W + 5, 6, 0), (W, 6, 0)),
            ((0, T, 0), (W, T, 0), (W, 6, 0), (0, 6, 0)), ((-5, 0, 4), (W + 5, 0, 4), (W + 5, 0, -1), (-5, 0, -1))]
    verts, polys = [], []
    for pts in [f[0] for f in faces] + wall:
        polys.append(list(range(len(verts), len(verts) + len(pts))))
        verts += [Vector(q) for q in pts]
    tree = BVHTree.FromPolygons(verts, polys)
    rays = []
    for i in range(96):
        r, a = math.sqrt((i + 0.5) / 96), i * 2.399963
        rays.append((r * math.cos(a), r * math.sin(a), math.sqrt(1 - r * r)))

    def at(point, normal, inward):
        n = Vector(normal).normalized()
        a = n.orthogonal().normalized()
        b = n.cross(a)
        o = Vector(point) + n * 0.004 + inward * 0.004
        light = 0.0
        for x, y, z in rays:
            hit = tree.ray_cast(o, a * x + b * y + n * z, 1.5)
            light += 1 if hit[0] is None else min(1, hit[3] / 1.5) * 0.55
        return light / len(rays)
    return at


def fit(part, base):
    """Solves every corner for its sum of measures, and checks it on other shopfronts."""
    zero = run(part, base)
    columns = []
    for f in FIELDS:
        moved = run(part, replace(base, **{f: getattr(base, f) + 0.05}))
        assert [(m, len(q)) for q, m, _, _ in moved] == [(m, len(q)) for q, m, _, _ in zero], f"{part.__name__} changes shape with {f}"
        columns.append([[tuple((b - a) / 0.05 for a, b in zip(u, v)) for u, v in zip(a[0], b[0])] for a, b in zip(zero, moved)])
    out = []
    size = astuple(base)
    for i, (pts, mat, uv, nor) in enumerate(zero):
        rows = []
        for j, q in enumerate(pts):
            by = [[round(columns[k][i][j][c], 6) for k in range(6)] for c in range(3)]
            rows.append([[q[c] - sum(s * w for s, w in zip(size, by[c])), *by[c]] for c in range(3)])
        out.append((rows, mat, uv, nor))
    rng = random.Random(2)
    for _ in range(12):
        p = shop_kit.P(**{f: rng.uniform(*RANGE[f]) for f in FIELDS})
        for (rows, *_), (pts, *_) in zip(out, run(part, p), strict=True):
            for row, q in zip(rows, pts):
                for c in range(3):
                    v = row[c][0] + sum(s * w for s, w in zip(astuple(p), row[c][1:]))
                    assert abs(v - q[c]) < 2e-3, f"{part.__name__}: a corner is {v - q[c]:.4f} m off at {p}"
    return out


# The number native_shop_kit.wgsl knows each material by, its colour (sRGB) unless the shop
# chooses one, and whether it lies behind the glass, where the shop's own lamps light it.
LOOK = {
    "stone": (0, None, 0), "paint": (1, 0x1D3A2C, 0), "tile": (2, 0x174A3A, 0), "grout": (3, 0x8B877B, 0), "steel": (4, 0xB9BAB8, 0), "alu": (5, 0xA7A9A8, 0),
    "brass": (6, 0xB08A45, 0), "zinc": (7, 0x8D9294, 0), "case": (8, 0x4A4642, 0), "sign-case": (8, 0x33363A, 0), "rubber": (9, 0x141414, 0), "seal": (9, 0x57544D, 0),
    "dark": (9, 0x050505, 0), "white-cable": (9, 0xC4BEB0, 0), "plastic": (9, 0xC9C5BA, 0), "label": (9, 0xDEDBD0, 0), "tape": (9, 0xB9A878, 0),
    "cloth": (10, 0x2A5A3F, 0), "cloth2": (10, 0xD9D0B4, 0), "hem": (10, 0x24503A, 0), "cloth-under": (11, 0x2A5A3F, 0), "cloth2-under": (11, 0xD9D0B4, 0),
    "sign": (12, None, 0), "print": (13, None, 1), "bulb": (14, 0xFFC890, 1), "neon": (15, 0xFF2436, 1), "bead": (16, 0xFFBE62, 1),
    "lining": (17, 0xB9B09C, 1), "ceiling": (17, 0x8F897A, 1), "floor": (17, 0x8D877C, 1), "mat": (17, 0x24211F, 1), "black": (17, 0x18181A, 1), "board": (18, 0x9C7850, 1),
    "glass": (30, None, 0), "plaster": (31, None, 0),
}
mats, blobs, shades = [], [], {}
PARTS = {**shop_kit.PARTS, "neon": (shop_life.neon, shop_kit.P()), "beads": (shop_life.beads, shop_kit.P()), "shutter": (shop_life.shutter, shop_kit.P())}
for q in ("hours", "stickers-cards", "wifi", "dog", "no-icecream", "pull", "poster", "job"):
    def only(k, p, q=q):
        o = shop_kit.Kit()
        shop_kit.prints(o, p)
        k.faces.extend(f for f in o.faces if f[1] == "print:" + q)
    only.__name__ = "print:" + q
    PARTS["print:" + q] = (only, shop_kit.P())
for name, (part, base) in PARTS.items():
    if base not in shades:
        shades[base] = shade(base)
    at, faces, flat = shades[base], fit(part, base), run(part, base)
    blob = struct.pack("<B", len(name)) + name.encode() + struct.pack("<I", len(faces))
    count = 0
    for (rows, mat, uv, nor), (pts, *_) in zip(faces, flat):
        if mat.startswith("print:"):     # what it shows travels as a part of its own
            mat = "print"
        if mat not in mats:
            mats.append(mat)
        n = (Vector(pts[1]) - Vector(pts[0])).cross(Vector(pts[2]) - Vector(pts[0]))
        if n.length < 1e-12:
            n = (Vector(pts[2]) - Vector(pts[0])).cross(Vector(pts[-1]) - Vector(pts[0]))
        middle = sum((Vector(q) for q in pts), Vector()) / len(pts)
        blob += struct.pack("<BBB", mats.index(mat), len(rows), (uv is not None) + 2 * (nor is not None))
        count += len(rows) - 2
        for j, row in enumerate(rows):
            v = Vector(pts[j])
            inward = (middle - v).normalized() if (middle - v).length > 1e-6 else Vector()
            # The panel of a lamp box lies against its own frame, where every ray is stopped.
            light = 0.8 if mat == "sign" else at(v, nor[j] if nor else n, inward)
            blob += struct.pack("<21f", *row[0], *row[1], *row[2]) + struct.pack("<B", round(255 * light))
            if uv:
                blob += struct.pack("<2f", *uv[j])
            if nor:
                blob += struct.pack("<3f", *nor[j])
    blobs.append(blob)
    print(f"{name}: {len(faces)} faces, {count} triangles")


def goods(path, group):
    """One group of window goods: its solids as modelled for a few metres off, its glass from close
    to, since that is only a few faces. Their texture stays where it is on
    the atlas; the glass ones carry a colour and how much they cover instead of a normal."""
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    solid, clear = [], []
    for name, glass in ((group + ".mid", False), (group, True)):
        o = bpy.context.scene.objects[name]
        for m in [m for m in o.modifiers]:
            o.modifiers.remove(m)
        at = o.matrix_world
        mesh = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        mesh.calc_loop_triangles()
        uv, tint = mesh.uv_layers[0].data, mesh.color_attributes[0].data
        for t in mesh.loop_triangles:
            if ("glass" in o.data.materials[t.material_index].name) != glass:
                continue
            corners = []
            for i, v in zip(t.loops, t.vertices):
                p, n, c = at @ mesh.vertices[v].co, mesh.corner_normals[i].vector, tint[i].color
                # Blender's z is up and its y points into the shop.
                corners.append(((p.x, p.z, -p.y), (n.x, n.z, -n.y), uv[i].uv[:], c))
            (clear if glass else solid).append(corners)
        o.to_mesh_clear()
    return solid, clear


for given in sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else ():
    path, group = given.rsplit("#", 1)
    family = group.split("-", 1)[0]
    bistro = family == "bistro"
    called = group.split("-", 1)[1] if bistro else group
    # The bistro's bowls begin by the door; the others stand in the middle of their window.
    aside = 0.16 if bistro else 0.51
    for kind, faces in zip(("goods", "goods-glass"), goods(path, group)):
        blob = kind + ":" + called
        blob = struct.pack("<B", len(blob)) + blob.encode() + struct.pack("<I", len(faces))
        mat = kind if bistro or kind == "goods-glass" else f"goods-{family}"
        if mat not in mats:
            mats.append(mat)
            LOOK[mat] = ({"goods": 19, "goods-books": 21, "goods-pharmacy": 22, "goods-glass": 40}[mat], None, 1)
        for corners in faces:
            blob += struct.pack("<BBB", mats.index(mat), 3, 3)
            for (x, y, z), n, (u, v), c in corners:
                # In the middle of the display, on its board.
                blob += struct.pack("<21f", x + aside, 0.5, 0, 0, 0, 0, 0, y + 0.057, 0, 0, 1, 0, 0, 0, z - 0.765, 0, 0, 0, 0, 0, 0)
                level = c[3] if kind == "goods-glass" else sum(c[:3]) / 3
                blob += struct.pack("<B2f3f", min(255, round(255 * level)), u, 1 - v, *(c[:3] if kind == "goods-glass" else n))
        blobs.append(blob)
        print(f"{kind}:{called}: {len(faces)} triangles")
head = b"SHOPKIT1" + struct.pack("<B", len(mats)) + b"".join(struct.pack("<B", len(m)) + m.encode() + struct.pack("<BiB", LOOK[m][0], -1 if LOOK[m][1] is None else LOOK[m][1], LOOK[m][2]) for m in mats)
data = head + struct.pack("<B", len(blobs)) + b"".join(blobs)
path = Path(__file__).resolve().parents[2] / "rust/assets/shop-kit-v1.bin"
path.write_bytes(zlib.compress(data, 9))
print(mats)
print(f"wrote {path}: {len(data)} bytes, {path.stat().st_size} packed")
