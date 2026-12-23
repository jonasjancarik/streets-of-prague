"""Draws the detailed fronts of a real street, on its own slope, without the game.

  SOP_STREET=C:/tmp/street.bin SOP_FRONTS=50.0845,14.4530,60 node scripts/rust-worktree.mjs cargo test \
      -p sop-world --release --lib write_street -- --ignored --nocapture
  blender -b -P assets/facade-blocks/street.py -- C:/tmp/street.bin OUT.png x,y,z x,y,z [lens] [more cameras…]

Points are metres east, north and up from the place. The materials stand in for the game's
shaders and the pictures of plain windows are missing: judge shapes and heights here.
"""
import math
import os
import sys

import bpy
import numpy as np

args = sys.argv[sys.argv.index("--") + 1:]
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../..")
raw = np.fromfile(args[0], "<f4")
n = int(raw[0])
ground = raw[1:1 + n * n * 3].reshape(-1, 3)
v = raw[1 + n * n * 3:].reshape(-1, 12)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def flat(p):
    return np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1)


def material(name, base=None, rough=.85, metal=0., image=None, coat=0.):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    tree = m.node_tree
    s = tree.nodes["Principled BSDF"]
    s.inputs["Roughness"].default_value = rough
    s.inputs["Metallic"].default_value = metal
    s.inputs["Coat Weight"].default_value = coat
    if image:
        t = tree.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(image)
        tree.links.new(t.outputs[0], s.inputs["Base Color"])
        tree.links.new(t.outputs[1], s.inputs["Alpha"])
    elif base:
        s.inputs["Base Color"].default_value = (*base, 1)
    else:
        a = tree.nodes.new("ShaderNodeVertexColor")
        a.layer_name = "tint"
        tree.links.new(a.outputs[0], s.inputs["Base Color"])
    return m


def mesh(name, points, faces, mats, which=None, tint=None, uv=None):
    m = bpy.data.meshes.new(name)
    m.from_pydata(points.tolist(), [], faces)
    for k in mats:
        m.materials.append(k)
    if which is not None:
        m.polygons.foreach_set("material_index", which)
    if tint is not None:
        m.color_attributes.new("tint", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.c_[tint, np.ones(len(tint))].ravel())
    if uv is not None:
        m.uv_layers.new(name="uv").data.foreach_set("uv", uv.ravel())
    scene.collection.objects.link(bpy.data.objects.new(name, m))


grid = [(i * n + j, i * n + j + 1, (i + 1) * n + j + 1, (i + 1) * n + j) for i in range(n - 1) for j in range(n - 1)]
mesh("ground", flat(ground), grid, [material("ground", (.16, .155, .15))])
kind = np.rint(v[::3, 8]).astype(int)
value = v[::3, 9]
sheet = (kind == 13) & (value < 0)
slot = np.zeros(len(kind), int)
for k, s in {3: 1, 4: 2, 2: 1, 11: 3, 12: 3, 5: 3, 13: 3, 8: 4, 15: 5, 6: 6, 1: 7, 7: 7, 9: 7, 16: 7, -1: 7}.items():
    slot[kind == k] = s
slot[(kind == 1) & (np.rint(v[::3, 6]) == -1)] = 0
slot[sheet] = 8
tint = v[:, 3:6].copy()
house = np.repeat(np.isin(kind, [0, 1, 2, 10]), 3)
tint[np.repeat(kind == 5, 3)] = (.16, .08, .05)
mesh("street", flat(v[:, :3]), [(i, i + 1, i + 2) for i in range(0, len(v), 3)], [
    material("wall"), material("stone", (.52, .47, .39)), material("granite", (.30, .29, .28)), material("paint", rough=.45),
    material("iron", (.03, .03, .032), .5), material("zinc", (.42, .43, .44), .4, .8), material("brass", (.55, .38, .12), .3, 1.),
    material("glass", (.02, .025, .03), .05, coat=1.), material("sheet", image=os.path.join(root, "rust/assets/shop-art-v1.webp"), rough=.6),
], slot, tint, np.stack([v[:, 3], 1 - v[:, 4] * (4608 + 960) / 4608], 1))
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 3.2, .0093
sun.rotation_euler = (math.radians(42), 0, math.radians(float(os.environ.get("SUN", "-40"))))
scene.collection.objects.link(sun)
scene.world = bpy.data.worlds.new("sky")
scene.world.use_nodes = True
scene.world.node_tree.nodes["Background"].inputs[0].default_value = (.62, .74, .92, 1)
camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
scene.collection.objects.link(camera)
scene.camera = camera
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 20
scene.cycles.use_denoising = True
# Cut-out letters stand in up to ten layers.
scene.cycles.transparent_max_bounces = 40
scene.render.threads_mode = "FIXED"
scene.render.threads = int(os.environ.get("THREADS", "2"))
scene.view_settings.view_transform = "AgX"
scene.render.resolution_x, scene.render.resolution_y = 1300, 800
from mathutils import Vector
for i in range(1, len(args), 4):
    out, eye, at, lens = args[i:i + 4]
    eye, at = (Vector(map(float, p.split(","))) for p in (eye, at))
    # Heights count from the ground under the point.
    for p in (eye, at):
        near = ground[np.argmin((ground[:, 0] - p.x) ** 2 + (-ground[:, 2] - p.y) ** 2)]
        p.z += near[1]
    camera.location = eye
    camera.rotation_euler = (at - eye).to_track_quat("-Z", "Y").to_euler()
    camera.data.lens = float(lens)
    scene.render.filepath = os.path.abspath(out)
    bpy.ops.render.render(write_still=True)
