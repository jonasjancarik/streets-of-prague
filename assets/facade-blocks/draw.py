"""Renders the sample fronts of the façade block sets without the game.

  SOP_BLOCKS=C:/tmp/blocks.json node scripts/rust-worktree.mjs cargo test -p sop-world \
      --release --lib draw_sets -- --ignored --nocapture
  blender -b -P assets/facade-blocks/draw.py -- C:/tmp/blocks.json OUT_DIR [names] [views]

Views: front, street (from the opposite pavement), near (2 m), close (0.7 m from a
first-floor window), parts (colours by part, faces seen from behind in red).
The materials stand in for the game's shaders; look there before finishing a set.
"""
import json
import math
import os
import sys

import bpy

args = sys.argv[sys.argv.index("--") + 1:]
source, out = args[0], args[1]
names = args[2].split(",") if len(args) > 2 and args[2] else None
views = args[3].split(",") if len(args) > 3 else ["front", "street", "near", "close"]
os.makedirs(out, exist_ok=True)
WALL = {"borivojova": (.36, .33, .25), "moravska": (.52, .45, .31), "belehradska": (.27, .24, .20),
        "nerudova": (.50, .20, .10), "balbinova": (.55, .47, .33), "burgher": (.55, .47, .30),
        "interwar": (.25, .21, .15), "sorela": (.52, .42, .27), "postwar": (.45, .38, .34)}
PLASTER, REVEAL, STUCCO, PAINT, PANE = 0, 2, 3, 11, 16


def node(tree, kind, inputs=None, **settings):
    n = tree.nodes.new(kind)
    for key, value in settings.items():
        setattr(n, key, value)
    for key, value in (inputs or {}).items():
        if isinstance(value, bpy.types.NodeSocket):
            tree.links.new(value, n.inputs[key])
        else:
            n.inputs[key].default_value = value
    return n


def material(name, base, roughness, metallic=0., grain=0., stains=False):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.use_backface_culling = True
    tree = m.node_tree
    shader = tree.nodes["Principled BSDF"]
    tint = node(tree, "ShaderNodeVertexColor", layer_name="tint").outputs[0]
    at = node(tree, "ShaderNodeNewGeometry").outputs["Position"]
    colour = tint
    if stains:
        cloud = node(tree, "ShaderNodeTexNoise", {"Vector": at, "Scale": .8, "Detail": 7., "Roughness": .62})
        streaks = node(tree, "ShaderNodeTexNoise", {
            "Vector": node(tree, "ShaderNodeVectorMath", {0: at, 1: (14., 14., .5)}, operation="MULTIPLY").outputs[0],
            "Scale": 1., "Detail": 4.})
        rain = node(tree, "ShaderNodeVertexColor", layer_name="rain").outputs[0]
        run = node(tree, "ShaderNodeMath", {0: rain, 1: node(tree, "ShaderNodeMapRange", {
            0: streaks.outputs[0], 1: .42, 2: .66}).outputs[0]}, operation="MULTIPLY")
        dirt = node(tree, "ShaderNodeMapRange", {0: cloud.outputs[0], 1: .35, 2: .72, 3: .82, 4: 1.08})
        colour = node(tree, "ShaderNodeMix", {6: tint, 7: dirt.outputs[0], 0: 1.}, data_type="RGBA", blend_type="MULTIPLY").outputs[2]
        colour = node(tree, "ShaderNodeMix", {0: node(tree, "ShaderNodeMath", {0: run.outputs[0], 1: .6}, operation="MULTIPLY").outputs[0],
                                              6: colour, 7: (.09, .08, .065, 1)}, data_type="RGBA").outputs[2]
    if base:
        shader.inputs["Base Color"].default_value = (*base, 1)
    else:
        tree.links.new(colour, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    if grain:
        fine = node(tree, "ShaderNodeTexNoise", {"Vector": at, "Scale": 170., "Detail": 4.})
        broad = node(tree, "ShaderNodeTexNoise", {"Vector": at, "Scale": 9., "Detail": 3.})
        height = node(tree, "ShaderNodeMath", {0: broad.outputs[0], 1: 5., 2: fine.outputs[0]}, operation="MULTIPLY_ADD")
        # A worn edge: the bevel node rounds what is modelled sharp.
        round_ = node(tree, "ShaderNodeBevel", {"Radius": .004}, samples=4)
        bump = node(tree, "ShaderNodeBump", {"Height": height.outputs[0], "Strength": .5, "Distance": grain, "Normal": round_.outputs[0]})
        tree.links.new(bump.outputs[0], shader.inputs["Normal"])
    return m


def glass():
    """Dark room and curtains (the tint) under a reflecting pane."""
    m = material("pane", None, 1.)
    shader = m.node_tree.nodes["Principled BSDF"]
    shader.inputs["Coat Weight"].default_value = 1.
    shader.inputs["Coat Roughness"].default_value = .015
    shader.inputs["Coat IOR"].default_value = 1.6
    return m


def cloth(code, w):
    """The household behind a pane, roughly as native_finish.wgsl draws it."""
    household = int(w * .5 + .001)
    u, v = (code - 300) % 2, (w - household * 2) / .98
    pick = lambda salt: math.modf(abs(math.sin(household * 12.9898 + salt * 78.233) * 43758.5453))[0]
    room = (.018 + .02 * v,) * 3
    if household < 1:
        return room
    if pick(1) < .40:
        fold = .5 + .5 * math.sin(u * 70 + 1.6 * math.sin(u * 23))
        return tuple(c * (.30 + .28 * fold) for c in (.86, .85, .78))
    if pick(1) < .58 and min(u, 1 - u) < .16 + .2 * pick(4):
        return (.30, .22, .14)
    if pick(1) < .70 and v > .3 + .5 * pick(5):
        return (.45, .41, .32)
    return room


def subdivided(points, n):
    """A pane in strips, so that the cloth's folds land on vertices."""
    a, b, c, d = points
    mix = lambda p, q, t: [p[i] + (q[i] - p[i]) * t for i in range(len(p))]
    for i in range(n):
        low = [mix(a, b, i / n), mix(a, b, (i + 1) / n)]
        high = [mix(d, c, i / n), mix(d, c, (i + 1) / n)]
        for k in range(6):
            yield [mix(low[0], high[0], k / 6), mix(low[1], high[1], k / 6), mix(low[1], high[1], (k + 1) / 6), mix(low[0], high[0], (k + 1) / 6)]


def box(scene, name, low, high, colour):
    x, y, z = low
    u, v, w = high
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(x, y, z), (u, y, z), (u, v, z), (x, v, z), (x, y, w), (u, y, w), (u, v, w), (x, v, w)], [],
                     [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*colour, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .9
    mesh.materials.append(m)
    scene.collection.objects.link(bpy.data.objects.new(name, mesh))


for front in json.load(open(source, encoding="utf8")):
    if names and front["name"] not in names:
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    wall = WALL.get(front["name"], (.5, .46, .38))
    dressed = tuple(c * .76 + d * .30 for c, d in zip(wall, (.67, .61, .50)))
    slots = {"wall": (None, .92, 0., .0012, True), "stone": (None, .85, 0., .0008, True), "paint": (None, .38, 0., 0., False),
             "iron": ((.025, .026, .028), .45, .6, 0., False), "zinc": ((.42, .43, .44), .42, .8, 0., False),
             "brass": ((.55, .38, .12), .3, 1., 0., False)}
    made = [material(k, *v) for k, v in slots.items()] + [glass()]
    slot = {PLASTER: 0, 10: 0, REVEAL: 1, STUCCO: 1, 4: 1, PAINT: 2, 5: 2, 8: 3, 15: 4, 6: 5, PANE: 6, 7: 6, 1: 6, 9: 6}
    verts, faces, tints, rains, which = [], [], [], [], []
    for kind, ao, paint, points in front["faces"]:
        pane = kind == PANE and points[0][4] >= 300
        pieces = subdivided(points, 24) if pane and len(points) == 4 else [points]
        for q in pieces:
            start = len(verts)
            verts += [(p[0], -p[2], p[1]) for p in q]
            faces.append(tuple(range(start, len(verts))))
            which.append(slot.get(kind, 2))
            for p in q:
                base = cloth(p[4], p[5]) if pane else paint or {PLASTER: wall, 10: wall, 5: (.16, .08, .05)}.get(kind, dressed)
                # The renderer makes its own shade; keep only what tells of dirt.
                tints.append((*base, 1))
                code = p[4] - 200 if kind == PLASTER and 200 <= p[4] < 300 else 0
                rain = code - 2 * int(code / 2)
                rains.append((rain, rain, rain, 1))
    mesh = bpy.data.meshes.new("front")
    mesh.from_pydata(verts, [], faces)
    for m in made:
        mesh.materials.append(m)
    mesh.polygons.foreach_set("material_index", which)
    for name, values in (("tint", tints), ("rain", rains)):
        layer = mesh.color_attributes.new(name, "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", [c for v in values for c in v])
    scene = bpy.context.scene
    scene.collection.objects.link(bpy.data.objects.new("front", mesh))
    w, h = front["width"], front["height"]
    box(scene, "pavement", (-30, -3.2, -.3), (w + 30, 0, 0), (.30, .29, .28))
    box(scene, "road", (-30, -11, -.4), (w + 30, -3.2, -.13), (.09, .09, .09))
    box(scene, "opposite", (-30, -30, 0), (w + 30, -15, h * .95), (.45, .38, .28))
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.data.angle = 4.2, .0093
    sun.data.color = (1, .95, .87)
    sun.rotation_euler = (math.radians(47), 0, math.radians(-40))
    scene.collection.objects.link(sun)
    scene.world = bpy.data.worlds.new("sky")
    scene.world.use_nodes = True
    sky = scene.world.node_tree.nodes["Background"]
    ramp = node(scene.world.node_tree, "ShaderNodeValToRGB", {0: node(scene.world.node_tree, "ShaderNodeSeparateXYZ", {
        0: node(scene.world.node_tree, "ShaderNodeTexCoord").outputs["Generated"]}).outputs[2]})
    ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (.75, .82, .92, 1), (.20, .38, .78, 1)
    scene.world.node_tree.links.new(ramp.outputs[0], sky.inputs[0])
    sky.inputs[1].default_value = .85
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.sensor_fit = "HORIZONTAL"
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 4
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    for view in views:
        size = (1300, 1000)
        first = front["ground"] if "ground" in front else 4.4
        bay = front.get("bay", w / 6)
        place, turn, lens = {
            "front": ((w * .5, -h * 1.45, h * .46), (90, 0, 0), 52),
            "street": ((w * .5 - 7.5, -9.5, 1.7), (103, 0, -34), 68),
            "near": ((w * .5 - 2.6, -2.4, 1.7), (108, 0, -42), 74),
            "close": ((bay * 1.5 + .9, -1.5, first + 1.5), (92, 0, 32), 62),
            "parts": ((w * .5, -h * 1.45, h * .46), (90, 0, 0), 52),
        }[view]
        camera.location = place
        camera.rotation_euler = tuple(math.radians(a) for a in turn)
        camera.data.angle = math.radians(lens)
        if view == "parts":
            for m in made:
                tree = m.node_tree
                red = node(tree, "ShaderNodeEmission", {0: (1, 0, 0, 1)})
                mix = node(tree, "ShaderNodeMixShader", {0: node(tree, "ShaderNodeNewGeometry").outputs["Backfacing"],
                                                         1: tree.nodes["Principled BSDF"].outputs[0], 2: red.outputs[0]})
                tree.links.new(mix.outputs[0], tree.nodes["Material Output"].inputs["Surface"])
        scene.render.resolution_x, scene.render.resolution_y = size
        scene.render.filepath = os.path.join(out, f"{front['name']}-{view}.png")
        bpy.ops.render.render(write_still=True)
