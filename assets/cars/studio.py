"""Judge a car body before the game sees it: painted, in clay and in striped light.

blender -b --factory-startup -P assets/cars/studio.py -- OUT KIND LOOKS VIEWS [glb=a.glb] [module]

KIND names a packed street body; its wheels and cabin are always used, and its shell too unless
glb= gives a new street GLB. LOOKS: paint, dirt, clay, zebra. "form" as the glb shows bare skins.
"""

import math
import sys
from pathlib import Path

import bpy
import bmesh
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from packets import geometry, packets

argv = sys.argv[sys.argv.index("--") + 1 :]
OUT, KIND, LOOKS, VIEWS = Path(argv[0]), argv[1], argv[2].split(","), argv[3].split(",")
GLB = next((a[4:] for a in argv[4:] if a.startswith("glb=")), None)
OPTIONS = dict(a.split("=", 1) for a in argv[4:] if "=" in a)
PAINT = next((a[6:] for a in argv[4:] if a.startswith("paint=")), "#e8e6e1")
TAG = next((a[4:] for a in argv[4:] if a.startswith("tag=")), "new" if GLB else "old")
OUT.mkdir(parents=True, exist_ok=True)
CAMERAS = {  # eye, target, lens
    "side": ((0, -13, 0.95), (0, 0, 0.72), 85),
    "front": ((5.6, -4.6, 1.55), (0.15, 0, 0.66), 50),
    "rear": ((-5.6, -4.6, 1.55), (-0.15, 0, 0.68), 50),
    "top": ((0, -0.01, 12), (0, 0, 0.5), 70),
    "nose": ((6.5, 0, 0.9), (0, 0, 0.68), 60),
    "tail": ((-6.5, 0, 0.95), (0, 0, 0.72), 60),
    "close": ((3.5, -2.1, 1.5), (1.65, -0.5, 0.62), 42),
    "lamp": ((-3.6, -1.75, 1.35), (-1.95, -0.55, 0.72), 42),
    "flank": ((-0.9, -2.7, 1.55), (-0.3, -0.7, 0.78), 35),
    "wheel": ((2.05, -2.2, 0.75), (1.35, -0.8, 0.42), 45),
    "plate": ((-3.4, -0.5, 1.0), (-2.2, 0.0, 0.76), 70),
    "eye": ((2.9, -1.3, 1.1), (2.1, -0.62, 0.66), 55),
    "bay": ((1.9, -1.9, 0.6), (1.46, -0.8, 0.45), 50),
    "game": ((-7.5, -7.5, 5.2), (0, 0, 0.5), 45),
}


def linear(code):
    c = [int(code[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return [v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c]


bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


SKY = OPTIONS.get("sky")  # an equirectangular .hdr; preview only, never part of the game
WHEELS = OPTIONS.get("wheels")  # wheels from src/streetWheels.ts, as the packets hold vertices


def packed():
    body, raw, base = next(x for x in packets() if x[0]["class"] == KIND)
    v, idx, split = geometry(body, raw, base)
    if GLB:
        keep = ((v[idx[:, 0], 11] < 0) & (not WHEELS)) | (v[idx[:, 0], 11] == 13)
        split, idx = int(keep[:split].sum()), idx[keep]
    code = np.round((v[:, 12] % 1) * 16).astype(int)
    own = np.floor(v[:, 12]).astype(int) % 16
    luma = v[:, 6:9] @ np.array([0.3, 0.59, 0.11])
    wheel = v[:, 11] < 0
    kinds = np.where((own & 1) & ~wheel, 1, np.where((code == 2) | (wheel & (luma > 0.1)), 2, 0))
    out = []
    for part, faces in enumerate((idx[:split], idx[split:])):
        for kind in range(3):
            some = faces[kinds[faces[:, 0]] == kind]
            if not len(some):
                continue
            used, where = np.unique(some, return_inverse=True)
            p = v[used]
            mesh = bpy.data.meshes.new("packed")
            mesh.from_pydata(np.c_[p[:, 0], -p[:, 2], p[:, 1]].tolist(), [], where.reshape(-1, 3).tolist())
            mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
            mesh.normals_split_custom_set_from_vertices(np.c_[p[:, 3], -p[:, 5], p[:, 4]].tolist())
            c = mesh.attributes.new("tone", "FLOAT_COLOR", "POINT")
            c.data.foreach_set("color", np.c_[p[:, 6:9], np.ones(len(p))].astype("f4").ravel())
            ob = bpy.data.objects.new("packed", mesh)
            scene.collection.objects.link(ob)
            mesh.materials.append(finish("Window" if part else ("Tyre", "Paint", "Chrome")[kind], "tone"))
            out.append(ob)
    return out


def finish(name, attribute=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    b = nodes["Principled BSDF"]
    if name in ("Paint", "DoorPaint"):
        b.inputs["Base Color"].default_value = (*linear(PAINT), 1)
        b.inputs["Metallic"].default_value = 0.0
        b.inputs["Roughness"].default_value = 0.42
        b.inputs["Coat Weight"].default_value = 1.0
        b.inputs["Coat Roughness"].default_value = 0.03
    elif name in ("Window", "RearWindow", "LensCover"):
        b.inputs["Base Color"].default_value = (0.012, 0.018, 0.02, 1)
        b.inputs["Roughness"].default_value = 0.02
        b.inputs["Alpha"].default_value = {"Window": 0.42, "RearWindow": 0.75, "LensCover": 0.10}[name]
        m.surface_render_method = "BLENDED"
    elif name == "Chrome":
        b.inputs["Metallic"].default_value = 0.9
        b.inputs["Roughness"].default_value = 0.22
    else:
        b.inputs["Roughness"].default_value = 0.6
    if attribute and name not in ("Paint", "Window"):
        a = nodes.new("ShaderNodeAttribute")
        a.attribute_name = attribute
        links.new(a.outputs["Color"], b.inputs["Base Color"])
    return m


def plain(kind):
    """One material over everything: matt clay, or stripes that bend with the surface."""
    m = bpy.data.materials.new(kind)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    if kind == "clay":
        b = nodes["Principled BSDF"]
        b.inputs["Base Color"].default_value = (0.34, 0.33, 0.31, 1)
        b.inputs["Roughness"].default_value = 0.55
        return m
    nodes.remove(nodes["Principled BSDF"])
    where = nodes.new("ShaderNodeTexCoord")
    split = nodes.new("ShaderNodeSeparateXYZ")
    wave = nodes.new("ShaderNodeMath")
    wave.operation, wave.inputs[1].default_value = "MULTIPLY", 34
    sine = nodes.new("ShaderNodeMath")
    sine.operation = "SINE"
    ramp = nodes.new("ShaderNodeMapRange")
    ramp.inputs["From Min"].default_value, ramp.inputs["From Max"].default_value = -0.12, 0.12
    ramp.inputs["To Min"].default_value, ramp.inputs["To Max"].default_value = 0.03, 0.85
    glow = nodes.new("ShaderNodeEmission")
    links.new(where.outputs["Reflection"], split.inputs[0])
    links.new(split.outputs["Z"], wave.inputs[0])
    links.new(wave.outputs[0], sine.inputs[0])
    links.new(sine.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs[0], glow.inputs["Color"])
    links.new(glow.outputs[0], nodes["Material Output"].inputs["Surface"])
    return m


def bare():
    """The skins alone, before anything is cut from them."""
    from estate_form import skins

    out = []
    for skin in skins():
        a, b = np.meshgrid(skin.cols, skin.rows, indexing="ij")
        p = np.c_[a.ravel(), b.ravel()]
        at, n = skin.point(p), skin.normal(p)
        w = len(skin.rows)
        faces = [(i * w + j, (i + 1) * w + j, (i + 1) * w + j + 1, i * w + j + 1) for i in range(len(skin.cols) - 1) for j in range(w - 1)]
        for side in (1, -1) if skin.size[0] > 3.9 else (1,):
            mesh = bpy.data.meshes.new("skin")
            mesh.from_pydata((at * (1, side, 1)).tolist(), [], faces if side > 0 else [f[::-1] for f in faces])
            mesh.polygons.foreach_set("use_smooth", [True] * len(faces))
            mesh.normals_split_custom_set_from_vertices((n * (1, side, 1)).tolist())
            mesh.materials.append(finish("Paint"))
            ob = bpy.data.objects.new("skin", mesh)
            scene.collection.objects.link(ob)
            out.append(ob)
        print("skin", skin.size.round(3), len(skin.cols), "x", len(skin.rows), at.min(0).round(3), at.max(0).round(3))
    return out


def rolled():
    v = np.fromfile(WHEELS, "<f4").reshape(-1, 13)
    mesh = bpy.data.meshes.new("packed")
    mesh.from_pydata(np.c_[v[:, 0], -v[:, 2], v[:, 1]].tolist(), [], np.arange(len(v)).reshape(-1, 3).tolist())
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    mesh.normals_split_custom_set_from_vertices(np.c_[v[:, 3], -v[:, 5], v[:, 4]].tolist())
    c = mesh.attributes.new("tone", "FLOAT_COLOR", "POINT")
    c.data.foreach_set("color", np.c_[v[:, 6:9], np.ones(len(v))].astype("f4").ravel())
    bright = v[:, 6:9].max(1).reshape(-1, 3).max(1) > 0.12
    mesh.materials.append(finish("Tyre", "tone"))
    mesh.materials.append(finish("Chrome", "tone"))
    mesh.polygons.foreach_set("material_index", bright.astype("i4"))
    ob = bpy.data.objects.new("packed", mesh)
    scene.collection.objects.link(ob)
    return [ob]


def dusty(m):
    """Road film as the game lays it on: thickest at the sills and behind the wheels."""
    nodes, links = m.node_tree.nodes, m.node_tree.links
    b = nodes["Principled BSDF"]
    where, cut, noise = nodes.new("ShaderNodeNewGeometry"), nodes.new("ShaderNodeSeparateXYZ"), nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value = 7, 9
    links.new(where.outputs["Position"], cut.inputs[0])
    links.new(where.outputs["Position"], noise.inputs["Vector"])
    low = nodes.new("ShaderNodeMapRange")
    for k, x in zip(("From Min", "From Max", "To Min", "To Max"), (0.95, 0.22, 0.05, 0.95)):
        low.inputs[k].default_value = x
    links.new(cut.outputs["Z"], low.inputs[0])
    mask = nodes.new("ShaderNodeMath")
    mask.operation = "MULTIPLY"
    links.new(low.outputs[0], mask.inputs[0])
    links.new(noise.outputs[0], mask.inputs[1])
    mix = nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.inputs[6].default_value = b.inputs["Base Color"].default_value
    mix.inputs[7].default_value = (0.20, 0.17, 0.13, 1)
    links.new(mask.outputs[0], mix.inputs[0])
    links.new(mix.outputs[2], b.inputs["Base Color"])
    coat = nodes.new("ShaderNodeMapRange")
    coat.inputs["To Min"].default_value, coat.inputs["To Max"].default_value = 0.9, 0.0
    coat.inputs["From Max"].default_value = 0.6
    links.new(mask.outputs[0], coat.inputs[0])
    links.new(coat.outputs[0], b.inputs["Coat Weight"])


car = packed()
if WHEELS:
    car += rolled()
if GLB == "form":
    car += bare()
elif GLB:
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(Path(GLB).resolve()))
    new = [o for o in bpy.data.objects if o not in before and o.type == "MESH"]
    count = {}
    for o in new:
        for i, m in enumerate(o.data.materials):
            name = m.name.split(".")[0]
            count[name] = count.get(name, 0) + sum(p.material_index == i for p in o.data.polygons)
            if name in ("Paint", "DoorPaint", "Window", "RearWindow", "LensCover"):
                o.data.materials[i] = finish(name)
    print("triangles", sum(count.values()), dict(sorted(count.items(), key=lambda x: -x[1])))
    car += new

scene.render.engine = "BLENDER_EEVEE"
scene.eevee.taa_render_samples = 32
scene.eevee.use_raytracing = True
scene.render.resolution_x, scene.render.resolution_y = 1200, 675
scene.view_settings.view_transform = "AgX"
world = bpy.data.worlds.new("sky")
scene.world = world
world.use_nodes = True
nodes, links = world.node_tree.nodes, world.node_tree.links
# An overcast sky over a dark street and a line of houses: what a parked car reflects.
where, split = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeSeparateXYZ")
ramp = nodes.new("ShaderNodeValToRGB")
links.new(where.outputs["Generated"], split.inputs[0])
links.new(split.outputs["Z"], ramp.inputs[0])
e = ramp.color_ramp.elements
e[0].position, e[0].color = 0.0, (0.09, 0.085, 0.08, 1)
e[1].position, e[1].color = 1.0, (0.62, 0.72, 0.90, 1)
for at, tone in ((0.02, (0.16, 0.14, 0.115, 1)), (0.30, (0.22, 0.19, 0.15, 1)), (0.36, (0.85, 0.89, 0.95, 1))):
    e.new(at).color = tone
links.new(ramp.outputs[0], nodes["Background"].inputs[0])
nodes["Background"].inputs[1].default_value = 0.9
if SKY:
    photo, turn, seat = nodes.new("ShaderNodeTexEnvironment"), nodes.new("ShaderNodeMapping"), nodes.new("ShaderNodeTexCoord")
    photo.image = bpy.data.images.load(str(Path(SKY).resolve()))
    turn.inputs["Rotation"].default_value[2] = math.radians(float(OPTIONS.get("turn", 0)))
    links.new(seat.outputs["Generated"], turn.inputs[0])
    links.new(turn.outputs[0], photo.inputs[0])
    links.new(photo.outputs[0], nodes["Background"].inputs[0])
    nodes["Background"].inputs[1].default_value = float(OPTIONS.get("light", 1))
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 0.0 if SKY else 2.6, 0.03
sun.rotation_euler = (math.radians(48), math.radians(8), math.radians(-28))
scene.collection.objects.link(sun)
bpy.ops.mesh.primitive_plane_add(size=300)
road = bpy.data.materials.new("road")
road.use_nodes = True
road.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.11, 0.11, 0.112, 1)
road.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.85
bpy.context.object.data.materials.append(road)
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
scene.collection.objects.link(cam)
scene.camera = cam

for look in LOOKS:
    # Clay and stripes cover the shell only; the wheels keep their own finish.
    cover = None if look in ("paint", "dirt") else plain(look)
    if look == "dirt":
        for m in {s.material for o in car for s in o.material_slots if s.material}:
            if m.name.split(".")[0] in ("Paint", "DoorPaint"):
                dusty(m)
    kept = {}
    if cover:
        for o in car if not GLB else [o for o in car if o.name.split(".")[0] != "packed"]:
            kept[o] = list(o.data.materials)
            for i in range(len(o.data.materials)):
                o.data.materials[i] = cover
    for view in VIEWS:
        eye, aim, lens = CAMERAS[view]
        cam.location = eye
        cam.data.lens = lens
        cam.rotation_euler = (Vector(aim) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(OUT / f"{TAG}-{look}-{view}.png")
        bpy.ops.render.render(write_still=True)
    for o, was in kept.items():
        for i, m in enumerate(was):
            o.data.materials[i] = m
