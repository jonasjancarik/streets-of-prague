"""Look at the cars exactly as the native game assembles them, without the game.

Reads the packed street bodies in rust/assets (street-road-v1, street-extra-v1, …), gives
them a paint colour and the shader's finishes, and renders each class from eye height.

blender -b --factory-startup -P assets/cars/preview_street.py -- OUT [class,class] [paint #rrggbb] [views] [far] [old] [kit=1+9]
blender -b --factory-startup -P assets/cars/preview_street.py -- OUT row=CARS.json

CARS.json lists cars parked nose to tail: {"kind": "hatch_old", "paint": "#e8e6e1", "kit": [4, 5], "dirt": 5}.
"""

import gzip
import json
import math
import struct
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from packets import CLASSES, OLD as OLDER, ROOT, geometry, packets

argv = sys.argv[sys.argv.index("--") + 1 :]
OUT = Path(argv[0])
OUT.mkdir(parents=True, exist_ok=True)
ROW = json.loads(Path(argv[1][4:]).read_text()) if len(argv) > 1 and argv[1].startswith("row=") else None
ONLY = argv[1].split(",") if len(argv) > 1 and argv[1] != "all" else None
PAINT = argv[2] if len(argv) > 2 else "#8d9398"
VIEWS = argv[3].split(",") if len(argv) > 3 else ["front", "side", "rear"]
OLD = "old" in argv[4:]  # the older hatch and estate
SMALL = "small" in argv[4:]
FAR = SMALL or "far" in argv[4:]  # or the still smaller ones for the end of the street
KIT = next(([int(k) for k in a[4:].split("+")] for a in argv[4:] if a.startswith("kit=")), [])  # kit=1+2+9
CAMERAS = {  # eye position and target, as shares of the car's length ahead and metres
    "front": ((0.95, -2.6, 1.6), (0.04, 0, 0.62)),
    "side": ((0.0, -6.4, 1.25), (0.0, 0, 0.72)),
    "rear": ((-0.95, -2.6, 1.6), (-0.04, 0, 0.62)),
    "nose": ((1.05, -0.7, 1.15), (0.3, 0, 0.6)),
    "tail": ((-1.05, -0.7, 1.15), (-0.3, 0, 0.7)),
    "screen": ((0.50, -0.62, 1.72), (0.12, -0.05, 1.02)),
    "corner": ((0.62, -1.75, 0.75), (0.36, -0.7, 0.45)),
    "chin": ((0.66, -1.9, 0.5), (0.40, -0.6, 0.32)),
    "heel": ((-0.66, -1.9, 0.5), (-0.40, -0.6, 0.36)),
    "top": ((-0.25, -2.2, 6.5), (0, 0, 0.5)),
}



def linear(code):
    c = [int(code[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return np.array([v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c])


def far():
    """The cut-down bodies for overhead and beyond the close range (far_bodies.mjs)."""
    raw = gzip.open(ROOT / "rust/assets/traffic-far-v1.bin.gz").read()
    at = 8
    for turn, kind in enumerate([*CLASSES, *OLDER] * 2):
        n, m = struct.unpack_from("<2I", raw, at)
        rows = np.frombuffer(raw, np.dtype([("p", "<i2", 3), ("n", "i1", 3), ("c", "u1", 3), ("t", "u1"), ("_", "u1")]), n, at + 8)
        index = np.frombuffer(raw, "<u2", m, at + 8 + n * 14)
        at += 8 + n * 14 + m * 2
        v = np.zeros((n, 13), "<f4")
        v[:, :3], v[:, 3:6] = rows["p"] / 4096, rows["n"] / 127
        v[:, 6:9], v[:, 12] = (rows["c"] / 255) ** 2, rows["t"]
        body = {"class": kind, "vertex_count": n, "index_count": m, "vertex_offset": 0, "index_offset": n * 52}
        body |= {"groups": [{"count": m}], "bounds": [v[:, :3].min(0).tolist(), v[:, :3].max(0).tolist()]}
        if OLD != kind.endswith("_old") or SMALL != (turn >= len(CLASSES) + len(OLDER)):
            continue
        body["class"] = kind.removesuffix("_old")
        yield body, v.tobytes() + index.astype("<u4").tobytes(), 0


def kits():
    """The optional parts kit.py fitted to each class."""
    raw, at, out = gzip.open(ROOT / "rust/assets/street-kit-v1.bin.gz").read(), 8, {}
    for kind in [*CLASSES, *OLDER]:
        n, m = struct.unpack_from("<2I", raw, at)
        v = np.frombuffer(raw, "<f4", n * 13, at + 8).reshape(n, 13)
        index = np.frombuffer(raw, "<u4", m, at + 8 + n * 52).reshape(-1, 3)
        at += 8 + n * 52 + m * 4
        out[kind] = v, index
    return out


def material(glass):
    m = bpy.data.materials.new("glass" if glass else "body")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    for attr, slot in (("tone", "Base Color"), ("rough", "Roughness"), ("metal", "Metallic"), ("cover", "Alpha")):
        a = nodes.new("ShaderNodeAttribute")
        a.attribute_name = attr
        links.new(a.outputs["Color" if attr == "tone" else "Fac"], bsdf.inputs[slot])
    if glass:
        m.surface_render_method = "BLENDED"
    return m


def load(body, raw, base, PAINT=PAINT, KIT=KIT, OLD=OLD, dirt=0, at=(0, 0, 0)):
    v, idx, split = geometry(body, raw, base)
    if FAR and not KIT:
        idx = idx[v[idx[:, 0], 12] < 16]
        split = len(idx)
    if KIT and FAR:
        idx = idx[np.isin(np.floor(v[idx[:, 0], 12] / 16), [0, *KIT])]
        split = len(idx)
    elif KIT:
        extra, more = kits()[body["class"] + ("_old" if OLD else "")]
        more = more[np.isin(np.floor(extra[more[:, 0], 12] / 16), KIT)] + len(v)
        v, idx, split = np.r_[v, extra], np.r_[more, idx], split + len(more)
    own = np.floor(v[:, 12]).astype(int) % 16
    code = np.round((v[:, 12] % 1) * 16).astype(int)
    tone = v[:, 6:9] * np.where((own & 1)[:, None] == 1, linear(PAINT), 1.0)
    luma = v[:, 6:9] @ np.array([0.3, 0.59, 0.11])
    wheel = v[:, 11] < 0
    if dirt:  # the still part of car_film in city_cars/dust.wgsl
        sill = 1 - np.clip((v[:, 1] - 0.22) / 0.64, 0, 1)
        tail = np.clip((-1.25 - v[:, 0]) / 0.85, 0, 1) * (1 - np.clip((v[:, 1] - 1) / 0.5, 0, 1))
        film = max(0, dirt - 2) / 5 * np.clip(0.1 + 0.4 * sill + 0.27 * tail, 0, 0.72)
        film[(luma < 0.04) & (v[:, 8] > v[:, 6] * 1.2)] *= 0.35
        tone = tone + (np.array([0.205, 0.18, 0.145]) - tone) * film[:, None]
    rough = np.where(own & 1, 0.28, 0.55)
    rough[code == 2] = 0.12
    rough[np.isin(code, (3, 4))] = 0.8
    rough[code == 5] = 0.15
    rough[wheel] = np.where(luma[wheel] > 0.1, 0.3, 0.85)
    metal = np.where((code == 2) | (wheel & (luma > 0.1)), 0.8, 0.0)
    for part in (0, 1):
        faces = idx[:split] if part == 0 else idx[split:]
        if not len(faces):
            continue
        used, where = np.unique(faces, return_inverse=True)
        p = v[used]
        mesh = bpy.data.meshes.new(body["class"])
        mesh.from_pydata(np.c_[p[:, 0], -p[:, 2], p[:, 1]].tolist(), [], where.reshape(-1, 3).tolist())
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        mesh.normals_split_custom_set_from_vertices(np.c_[p[:, 3], -p[:, 5], p[:, 4]].tolist())
        c = mesh.attributes.new("tone", "FLOAT_COLOR", "POINT")
        c.data.foreach_set("color", np.c_[tone[used], np.ones(len(used))].astype("f4").ravel())
        cover = np.ones(len(used)) if part == 0 else np.where(code[used] == 8, 0.12, np.where(code[used] == 7, 0.7, 0.5))
        for name, values in (("rough", rough[used] if part == 0 else np.full(len(used), 0.05)), ("metal", metal[used]), ("cover", cover)):
            a = mesh.attributes.new(name, "FLOAT", "POINT")
            a.data.foreach_set("value", values.astype("f4"))
        ob = bpy.data.objects.new(body["class"], mesh)
        mesh.materials.append(material(part))
        ob.location = at
        bpy.context.scene.collection.objects.link(ob)


bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "BLENDER_EEVEE"
scene.eevee.taa_render_samples = 24
scene.eevee.use_raytracing = True
scene.render.resolution_x, scene.render.resolution_y = 960, 600
scene.view_settings.view_transform = "AgX"
world = bpy.data.worlds.new("sky")
scene.world = world
world.use_nodes = True
sky = world.node_tree.nodes.new("ShaderNodeTexSky")
sky.sky_type = "PREETHAM" if "PREETHAM" in [i.identifier for i in sky.bl_rna.properties["sky_type"].enum_items] else sky.sky_type
world.node_tree.links.new(sky.outputs[0], world.node_tree.nodes["Background"].inputs[0])
world.node_tree.nodes["Background"].inputs[1].default_value = 0.35
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 3.0, 0.01
sun.rotation_euler = (math.radians(42), math.radians(12), math.radians(25))
scene.collection.objects.link(sun)
bpy.ops.mesh.primitive_plane_add(size=200)
road = bpy.data.materials.new("road")
road.use_nodes = True
road.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.09, 0.09, 0.095, 1)
road.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
bpy.context.object.data.materials.append(road)
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
cam.data.lens = 40
scene.collection.objects.link(cam)
scene.camera = cam
fixed = set(scene.objects)


def shoot(name, eye, aim):
    cam.location = eye
    cam.rotation_euler = (Vector(aim) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(OUT / f"{name}.png")
    bpy.ops.render.render(write_still=True)


def row():
    """Parked cars along a kerb at y = 1.15, seen from the road and from above."""
    known = {b["class"]: (b, r, o) for b, r, o in packets()}
    known |= {b["class"] + "_old": (b, r, o) for b, r, o in packets(old=True)}
    x = 0.0
    for car in ROW:
        body, raw, base = known[car["kind"]]
        low, high = body["bounds"][0][0], body["bounds"][1][0]
        load(body, raw, base, car["paint"], car.get("kit", []), car["kind"].endswith("_old"), car.get("dirt", 0), (x - low, 0, 0))
        x += high - low + 0.75
    for low, high, tone in (((-30, 1.15, 0), (x + 30, 4.2, 0.12), (0.2, 0.19, 0.17)), ((-30, 4.2, 0), (x + 30, 5, 12), (0.5, 0.43, 0.3))):
        bpy.ops.mesh.primitive_cube_add(size=1, location=[(a + b) / 2 for a, b in zip(low, high)])
        bpy.context.object.scale = [b - a for a, b in zip(low, high)]
        m = bpy.data.materials.new("plain")
        m.use_nodes = True
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*tone, 1)
        m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
        bpy.context.object.data.materials.append(m)
    scene.render.resolution_x, scene.render.resolution_y = 1600, 800
    cam.data.lens = 26
    shoot("eye", (x * 0.62, -5.2, 1.65), (x * 0.62 - 7, 0.6, 0.5))
    shoot("back", (x * 0.38, -5.2, 1.65), (x * 0.38 + 7, 0.6, 0.5))
    cam.data.lens = 34
    shoot("third", (x * 0.75, -8.5, 4.2), (x * 0.45, 0.6, 0.3))
    cam.data.lens = 46
    shoot("above", (x / 2, -0.01, 46), (x / 2, 0, 0))


if ROW:
    row()
    sys.exit()

for body, raw, base in far() if FAR else packets(OLD):
    if ONLY and body["class"] not in ONLY:
        continue
    load(body, raw, base)
    length = body["bounds"][1][0] - body["bounds"][0][0]
    for view in VIEWS:
        eye, aim = (Vector((p[0] * length, p[1], p[2])) for p in CAMERAS[view])
        cam.location = eye
        cam.rotation_euler = (aim - eye).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(OUT / f"{body['class']}-{view}.png")
        bpy.ops.render.render(write_still=True)
    for o in set(scene.objects) - fixed:
        bpy.data.objects.remove(o)
