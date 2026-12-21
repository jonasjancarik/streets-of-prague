"""Pictures of a shop-goods group behind a shop window, at 0.5 m, 1.5 m and 4 m.

    blender -b --factory-startup -P assets/shop-goods/preview.py -- OUT public/shop-goods/bistro.glb GROUP [near|far] [night] [views] [cycles]

It loads the finished GLB, so it shows exactly what the game gets. The window is 1.8 m
wide with a sill at 0.62 m, a zone 0.55 m deep and a dim shop behind.
"""
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

out, path, name, *flags = sys.argv[sys.argv.index("--") + 1:]
night, evening = "night" in flags, "evening" in flags
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
bpy.ops.import_scene.gltf(filepath=str(Path(path).resolve()))
wanted = name + (".far" if "far" in flags else "")
for o in list(bpy.data.objects):
    if o.name != wanted:
        bpy.data.objects.remove(o)
group = bpy.data.objects[wanted]
SILL = 0.62
room = "room" in flags  # stand it on the floor, no window
group.location = (0, 0, 2.6 if "hang" in flags else 1.2 if "wall" in flags else 0 if room else SILL)
print("size", [round(v, 3) for v in group.dimensions], "triangles", sum(len(p.vertices) - 2 for p in group.data.polygons))


def material(n, colour, rough=0.8, alpha=1.0, light=0.0):
    m = bpy.data.materials.new(n)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*colour, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Alpha"].default_value = alpha
    if light:
        b.inputs["Emission Color"].default_value = (*colour, 1)
        b.inputs["Emission Strength"].default_value = light
    return m


def box(low, high, mat):
    bpy.ops.mesh.primitive_cube_add(size=1)
    o = bpy.context.object
    o.location, o.scale = [(a + b) / 2 for a, b in zip(low, high)], [b - a for a, b in zip(low, high)]
    o.data.materials.append(mat)
    return o


plaster, dark = material("plaster", (0.50, 0.43, 0.31), 0.9), material("frame", (0.025, 0.055, 0.04), 0.35)
inside, board = material("inside", (0.42, 0.38, 0.33), 0.9), material("sill", (0.52, 0.49, 0.44), 0.5)
stone = material("paving", (0.30, 0.28, 0.26), 0.9)
W, top, front = 0.9, 2.35, -0.57
if room:
    box((-3, -3, -0.02), (3, 1.2, 0), material("floor", (0.20, 0.14, 0.09), 0.4))
    box((-3, 0.02 if "wall" in flags else 1.2, 0), (3, 1.3, 3), plaster)
start = set(bpy.data.objects)
box((-W, front, SILL - 0.04), (W, 0.02, SILL), board)
box((-W, 0.02, 0), (W, 0.04, SILL + 0.14), inside)          # low back panel
box((-3, 2.4, 0), (3, 2.5, 3.2), inside)
box((-3, 0.05, -0.02), (3, 2.5, 0), material("floor", (0.16, 0.11, 0.07), 0.4))
box((-3, front, 2.95), (3, 2.5, 3.0), inside)
for x in (-1, 1):
    box((min(x * W, x * 6), front - 0.02, -0.1), (max(x * W, x * 6), front + 0.28, 9), plaster)
    box((x * W - 0.03, front - 0.03, SILL - 0.05), (x * W + 0.03, front + 0.05, top), dark)
    box((x * W - 0.01, front, SILL), (x * W + 0.01, 0, top), inside)
box((-W, front - 0.02, top), (W, front + 0.28, 9), plaster)
box((-W, front - 0.03, top - 0.03), (W, front + 0.05, top + 0.05), dark)
box((-W, front - 0.05, SILL - 0.05), (W, front + 0.05, SILL + 0.02), dark)
box((-W, front - 0.02, -0.1), (W, front + 0.1, SILL - 0.05), plaster)
box((-40, -60, -0.2), (40, front + 0.1, 0), stone)
box((-40, -16, 0), (40, -15, 12), plaster)
if "noglass" not in flags:
    glass = bpy.data.materials.new("window")
    glass.use_nodes = True
    glass.surface_render_method = "BLENDED"
    t = glass.node_tree
    clear, shine, mix, facing = (t.nodes.new("ShaderNode" + k) for k in ("BsdfTransparent", "BsdfGlossy", "MixShader", "LayerWeight"))
    clear.inputs[0].default_value = (0.93, 0.96, 0.95, 1)
    shine.inputs["Roughness"].default_value = 0.02
    facing.inputs[0].default_value = 0.12
    for a, b in ((facing.outputs["Fresnel"], mix.inputs[0]), (clear.outputs[0], mix.inputs[1]), (shine.outputs[0], mix.inputs[2]), (mix.outputs[0], t.nodes["Material Output"].inputs[0])):
        t.links.new(a, b)
    box((-W, front - 0.004, SILL), (W, front + 0.004, top), glass)

if room:
    for o in set(bpy.data.objects) - start:
        bpy.data.objects.remove(o)

world = bpy.data.worlds.new("sky")
scene.world = world
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.02, 0.03, 0.06, 1) if night else (0.50, 0.62, 0.82, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.3 if night else 1.0
if not night:
    bpy.ops.object.light_add(type="SUN", rotation=(math.radians(48), 0, math.radians(-38)))
    bpy.context.object.data.energy, bpy.context.object.data.angle = 3.2, 0.01
if evening:  # low warm sun just gone behind the houses, lamps on inside
    bpy.context.object.hide_render = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.40, 0.50, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.28
for x in (-0.5, 0.5):  # spotlights at the head of the window
    bpy.ops.object.light_add(type="SPOT", location=(x, front + 0.12, top - 0.05), rotation=(math.radians(14), 0, 0))
    lamp = bpy.context.object.data
    lamp.energy, lamp.color, lamp.spot_size, lamp.spot_blend, lamp.shadow_soft_size = 26 if night or evening else 16, (1, 0.85, 0.66), 1.6, 0.8, 0.03
bpy.ops.object.light_add(type="AREA", location=(0, 1.4, 2.9))
bpy.context.object.data.energy, bpy.context.object.data.size = 40, 2
bpy.context.object.data.color = (1, 0.88, 0.74)
if room:
    bpy.context.object.location, bpy.context.object.data.energy = (-0.8, -1.4, 2.4), 60

if "cycles" in flags:
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising = 96, True
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    scene.cycles.device = "GPU"
else:
    scene.render.engine = "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 48
    scene.eevee.use_raytracing = True
scene.render.resolution_x, scene.render.resolution_y = 1500, 1000
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Medium High Contrast"
scene.view_settings.exposure = 0.9 if night else 0.75 if evening else 0.25
camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
scene.collection.objects.link(camera)
scene.camera = camera
camera.data.clip_start = 0.02
low = SILL + 0.16
views = {
    "050": ((-0.10, front - 0.50, 1.42), (-0.02, -0.22, low), 62),
    "050r": ((0.34, front - 0.42, 1.30), (0.16, -0.22, low), 60),
    "050l": ((-0.40, front - 0.42, 1.30), (-0.24, -0.22, low + 0.03), 60),
    "150": ((-0.45, front - 1.50, 1.62), (0.02, -0.2, low + 0.12), 50),
    "400": ((0.9, front - 4.0, 1.65), (0, 0, 1.25), 40),
    "above": ((0, -0.24, 2.3), (0, -0.2401, 0.6), 48),
}
if room:
    size = max(group.dimensions.z, group.dimensions.x * 1.1, 0.35)
    mid = group.location.z + sum(v[2] for v in group.bound_box) / 8
    views = {"side": ((-size * 0.85, -size * 1.35, mid + size * 0.55), (0, 0, mid), 52),
             "front": ((size * 0.35, -size * 1.5, 1.6), (0, 0, mid), 45),
             "close": ((size * 0.35, -size * 0.75, mid + size * 0.75), (0, 0, mid + size * 0.22), 48)}
picked = [v for v in views if v in flags] or (["side", "close"] if room else ["050", "150"])
Path(out).parent.mkdir(parents=True, exist_ok=True)
for v in picked:
    at, target, fov = views[v]
    camera.location = at
    camera.rotation_euler = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    camera.data.angle = math.radians(fov)
    scene.render.filepath = f"{out}-{v}{'-night' if night else '-evening' if evening else ''}{'-far' if 'far' in flags else ''}.png"
    bpy.ops.render.render(write_still=True)
