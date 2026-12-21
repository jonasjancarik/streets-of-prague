"""Renders the sample fronts of the façade block sets without the game.

  SOP_BLOCKS=C:/tmp/blocks.json node scripts/rust-worktree.mjs cargo test -p sop-world \
      --release draw_sets -- --ignored --nocapture
  blender -b -P assets/facade-blocks/draw.py -- C:/tmp/blocks.json OUT_DIR [names] [near]

Colours only tell the parts apart; the game's materials are its shaders.
"""
import json
import math
import os
import sys

import bpy

args = sys.argv[sys.argv.index("--") + 1:]
source, out = args[0], args[1]
names = args[2].split(",") if len(args) > 2 and args[2] else None
near = len(args) > 3
os.makedirs(out, exist_ok=True)
WALL = {"borivojova": (.42, .40, .32), "moravska": (.62, .55, .40), "belehradska": (.27, .24, .20),
        "nerudova": (.50, .20, .10), "balbinova": (.55, .47, .33)}

for front in json.load(open(source, encoding="utf8")):
    if names and front["name"] not in names:
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    wall = WALL.get(front["name"], (.5, .46, .38))
    light = tuple(min(1, c * 1.35 + .05) for c in wall)
    colour = {0: wall, 1: (.03, .04, .05), 2: light, 3: light, 4: (.3, .3, .3), 5: (.16, .08, .05), 6: (.6, .45, .15),
              7: (.03, .04, .05), 8: (.03, .03, .035), 15: (.55, .56, .57), 16: (.035, .045, .055), 9: (.04, .05, .06)}
    verts, faces, tints = [], [], []
    for kind, ao, paint, points in front["faces"]:
        start = len(verts)
        verts += [(p[0], -p[2], p[1]) for p in points]
        faces.append(tuple(range(start, len(verts))))
        base = paint or colour.get(kind, (.6, .1, .6))
        if kind == 0 and points[0][4] < 0:
            base = tuple(c * .9 for c in base)
        tints += [tuple(c * ao * p[3] for c in base) + (1,) for p in points]
    mesh = bpy.data.meshes.new("front")
    mesh.from_pydata(verts, [], faces)
    layer = mesh.color_attributes.new("tint", "FLOAT_COLOR", "CORNER")
    for loop, poly in ((i, p) for p in mesh.polygons for i in p.loop_indices):
        layer.data[loop].color = tints[mesh.loops[loop].vertex_index]
    material = bpy.data.materials.new("front")
    material.use_nodes = True
    material.use_backface_culling = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    attribute = nodes.new("ShaderNodeVertexColor")
    attribute.layer_name = "tint"
    links.new(attribute.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
    nodes["Principled BSDF"].inputs["Roughness"].default_value = .8
    # Faces seen from behind are holes in the game: show them in red.
    geometry = nodes.new("ShaderNodeNewGeometry")
    red = nodes.new("ShaderNodeEmission")
    red.inputs[0].default_value = (1, 0, 0, 1)
    mix = nodes.new("ShaderNodeMixShader")
    links.new(geometry.outputs["Backfacing"], mix.inputs[0])
    links.new(nodes["Principled BSDF"].outputs[0], mix.inputs[1])
    links.new(red.outputs[0], mix.inputs[2])
    links.new(mix.outputs[0], nodes["Material Output"].inputs["Surface"])
    mesh.materials.append(material)
    scene = bpy.context.scene
    scene.collection.objects.link(bpy.data.objects.new("front", mesh))
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.data.angle = 3.4, .01
    sun.rotation_euler = (math.radians(48), 0, math.radians(38))
    scene.collection.objects.link(sun)
    scene.world = bpy.data.worlds.new("sky")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (.55, .68, .9, 1)
    scene.world.node_tree.nodes["Background"].inputs[1].default_value = .75
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    w, h = front["width"], front["height"]
    if near:
        camera.location = (w * .36, -5.2, 1.7)
        camera.rotation_euler = (math.radians(112), 0, math.radians(-14))
        camera.data.angle = math.radians(80)
    else:
        camera.location = (w * .5, -h * 1.35, h * .42)
        camera.rotation_euler = (math.radians(92), 0, 0)
        camera.data.angle = math.radians(50)
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 12
    scene.cycles.use_denoising = False
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 4
    scene.render.resolution_x, scene.render.resolution_y = 1500, 1150
    scene.view_settings.view_transform = "Standard"
    scene.render.filepath = os.path.join(out, front["name"] + ("-near" if near else "") + ".png")
    bpy.ops.render.render(write_still=True)
