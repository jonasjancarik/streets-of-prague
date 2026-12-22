"""Blender side of scripts/render-model.mjs: a bit of Prague street around some models."""
import math, sys
from pathlib import Path
import bmesh
import bpy
from mathutils import Vector

out, night, gap, *files = sys.argv[sys.argv.index("--") + 1:]
night = night == "night"
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def material(name, colour, rough=0.9, brick=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    shader = m.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*colour, 1)
    shader.inputs["Roughness"].default_value = rough
    if brick:
        tex = m.node_tree.nodes.new("ShaderNodeTexBrick")
        coord = m.node_tree.nodes.new("ShaderNodeTexCoord")
        m.node_tree.links.new(coord.outputs["Object"], tex.inputs["Vector"])
        tex.inputs["Color1"].default_value = (*colour, 1)
        tex.inputs["Color2"].default_value = (*[c * 0.7 for c in colour], 1)
        tex.inputs["Mortar"].default_value = (*[c * 0.35 for c in colour], 1)
        tex.inputs["Scale"].default_value = 1
        tex.inputs["Brick Width"].default_value = brick
        tex.inputs["Row Height"].default_value = brick
        tex.inputs["Mortar Size"].default_value = 0.006
        m.node_tree.links.new(tex.outputs["Color"], shader.inputs["Base Color"])
    return m


def box(name, low, high, mat):
    bpy.ops.mesh.primitive_cube_add(size=1)
    o = bpy.context.object
    o.name, o.location = name, [(a + b) / 2 for a, b in zip(low, high)]
    o.scale = [b - a for a, b in zip(low, high)]
    bpy.ops.object.transform_apply(location=True, scale=True)
    o.data.materials.append(mat)


# Models stand on a mosaic pavement, X along the street, facing the road at -Y.
x, tall, deep = 0.0, 0.0, 0.0
for path in files:
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(Path(path).resolve()))
    new = [o for o in bpy.data.objects if o not in before]
    # A street car's own ends are in its trim; the plain ones left on its body are never
    # drawn (src/car.ts), so hide them here too. Its wheels are added by the game.
    if any("_street_trim" in o.name for o in new):
        for o in new:
            if o.type == "MESH" and "_street_trim" not in o.name:
                stale = {i for i, m in enumerate(o.data.materials)
                         if m and m.name.split(".")[0] in ("Lamp", "Tail", "Plate", "Bumper")}
                mesh = bmesh.new()
                mesh.from_mesh(o.data)
                bmesh.ops.delete(mesh, geom=[f for f in mesh.faces if f.material_index in stale], context="FACES")
                mesh.to_mesh(o.data)
                mesh.free()
    bpy.context.view_layer.update()
    points = [o.matrix_world @ Vector(c) for o in new if o.type == "MESH" for c in o.bound_box]
    low = Vector(map(min, zip(*points)))
    high = Vector(map(max, zip(*points)))
    shift = Vector((x - low.x, -(low.y + high.y) / 2, -low.z))
    for o in new:
        if o.parent is None:
            o.matrix_world.translation += shift
    print(f"{Path(path).name}: {high.x - low.x:.2f} x {high.y - low.y:.2f} x {high.z - low.z:.2f} m, "
          f"{sum(len(p.vertices) - 2 for o in new if o.type == 'MESH' for p in o.data.polygons)} triangles")
    x += high.x - low.x + float(gap)
    tall, deep = max(tall, high.z - low.z), max(deep, high.y - low.y)
wide = x - float(gap)
back, kerb = deep / 2 + 1.6, -deep / 2 - 0.5
box("pavement", (-60, kerb, -0.3), (60 + wide, back, 0), material("mosaic", (0.42, 0.39, 0.35), brick=0.07))
box("road", (-60, kerb - 60, -0.5), (60 + wide, kerb, -0.12), material("asphalt", (0.09, 0.09, 0.095)))
box("wall", (-60, back, -0.3), (60 + wide, back + 1, 14), material("plaster", (0.62, 0.53, 0.38)))
# A person's height for scale.
box("person", (-1.2, -0.12, 0), (-0.8, 0.12, 1.75), material("grey", (0.3, 0.3, 0.32)))

world = bpy.data.worlds.new("sky")
scene.world = world
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.02, 0.03, 0.06, 1) if night else (0.45, 0.6, 0.85, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.25 if night else 0.7
if night:
    for at in (-7, wide / 2 + 5, wide + 14):
        bpy.ops.object.light_add(type="POINT", location=(at, kerb + 0.4, 6.5))
        bpy.context.object.data.energy, bpy.context.object.data.color = 420, (1, 0.74, 0.45)
else:
    bpy.ops.object.light_add(type="SUN", rotation=(math.radians(42), 0, math.radians(-32)))
    bpy.context.object.data.energy, bpy.context.object.data.angle = 3.4, 0.01

scene.render.engine = "BLENDER_EEVEE"
scene.eevee.taa_render_samples = 24
scene.render.resolution_x, scene.render.resolution_y = 1280, 800
scene.view_settings.view_transform = "AgX"
scene.view_settings.exposure = 1.4 if night else 0
camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
scene.collection.objects.link(camera)
scene.camera = camera
middle, size = Vector((wide / 2, 0, tall / 2)), max(wide, tall * 1.6, deep, 1.2)
views = {
    "eye": ((wide / 2 - size * 0.5, kerb - size * 0.62, 1.65 - 0.12), middle, 50),
    "close": ((wide / 2 + size * 0.42, -deep / 2 - size * 0.62, 1.6), middle, 50),
    "third": ((wide / 2 - size * 0.4 - 2, kerb - size * 0.55 - 3, 3.6), middle, 52),
    "overhead": ((wide / 2, -0.01, 62), Vector((wide / 2, 0, 0)), 32),
}
for name, (at, target, fov) in views.items():
    camera.location = at
    camera.rotation_euler = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    camera.data.angle = math.radians(fov)
    scene.render.filepath = f"{out}-{name}{'-night' if night else ''}.png"
    bpy.ops.render.render(write_still=True)
