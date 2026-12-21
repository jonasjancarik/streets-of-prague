"""Product pictures for the made-up campaigns: a beer mug, a sofa and a lemonade bottle.

blender -b --factory-startup -P assets/street-ads/art.py -- OUT_DIR [mug sofa bottle]
The PNGs feed assets/street-ads/build.py, which keeps them as art.webp.
"""
import bpy, math, random, sys
from mathutils import Vector

args = sys.argv[sys.argv.index("--") + 1:]
out, wanted = args[0], args[1:] or ["mug", "sofa", "bottle"]


def material(name, colour=(1, 1, 1), rough=0.5, metal=0.0, trans=0.0, ior=1.45, emit=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*colour, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    b.inputs["Transmission Weight"].default_value = trans
    b.inputs["IOR"].default_value = ior
    if emit:
        b.inputs["Emission Color"].default_value = (*emit[:3], 1)
        b.inputs["Emission Strength"].default_value = emit[3]
    return m


def lathe(name, profile, mat, steps=96, flutes=0, depth=0.0, band=None):
    verts, faces = [], []
    for r, z in profile:
        for i in range(steps):
            a = math.tau * i / steps
            q = r
            if flutes and band and band[0] < z < band[1]:
                edge = min(1, (z - band[0]) / 0.12, (band[1] - z) / 0.12)
                q = r - depth * edge * (0.5 - 0.5 * math.cos(a * flutes)) ** 0.7
            verts.append((q * math.cos(a), q * math.sin(a), z))
    for j in range(len(profile) - 1):
        for i in range(steps):
            k = (i + 1) % steps
            faces.append((j * steps + i, j * steps + k, (j + 1) * steps + k, (j + 1) * steps + i))
    if profile[0][0] > 1e-4:
        faces.append(tuple(range(steps - 1, -1, -1)))
    if profile[-1][0] > 1e-4:
        n = (len(profile) - 1) * steps
        faces.append(tuple(range(n, n + steps)))
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(mat)
    return o


def scene(bg, cam, target, lens, key=900):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device = "CPU"
    s.cycles.samples = 160
    s.cycles.use_denoising = True
    s.cycles.transmission_bounces = 16
    s.cycles.max_bounces = 20
    s.render.threads_mode = "FIXED"
    s.render.threads = 4
    s.render.resolution_x = s.render.resolution_y = 768
    s.view_settings.view_transform = "AgX"
    s.view_settings.look = "AgX - Medium High Contrast"
    w = bpy.data.worlds.new("w")
    s.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (*bg, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.55
    c = bpy.data.cameras.new("c")
    c.lens = lens
    o = bpy.data.objects.new("c", c)
    bpy.context.collection.objects.link(o)
    o.location = cam
    o.rotation_euler = (Vector(target) - Vector(cam)).to_track_quat("-Z", "Y").to_euler()
    s.camera = o
    for loc, size, power in [((-3, -2.5, 4), 2.5, key), ((3.4, -1, 2.4), 1.2, key * 0.5), ((0.5, 3, 3.4), 2, key * 0.9)]:
        l = bpy.data.lights.new("l", "AREA")
        l.size, l.energy = size, power * 0.2
        q = bpy.data.objects.new("l", l)
        q.location = loc
        q.rotation_euler = (Vector((0, 0, 0.7)) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
        bpy.context.collection.objects.link(q)


def sweep(colour, rough=0.75):
    prof = [(-6, 0)] + [(1.2 + 1.6 * math.sin(a), 1.6 - 1.6 * math.cos(a)) for a in [math.pi / 2 * i / 12 for i in range(13)]] + [(2.8, 8)]
    v = [(x, y, z) for x in (-9, 9) for y, z in prof]
    n = len(prof)
    me = bpy.data.meshes.new("sweep")
    me.from_pydata(v, [], [(i, i + n, i + n + 1, i + 1) for i in range(n - 1)])
    o = bpy.data.objects.new("sweep", me)
    bpy.context.collection.objects.link(o)
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(material("sweep", colour, rough))


def render(name):
    bpy.context.scene.render.filepath = f"{out}/{name}.png"
    bpy.ops.render.render(write_still=True)


def drops(radius, lo, hi, count, seed):
    r = random.Random(seed)
    glass = material("drop", (1, 1, 1), 0.02, 0, 1, 1.33)
    for _ in range(count):
        a, z, s = r.uniform(math.pi, math.tau), r.uniform(lo, hi), r.choice([0.006, 0.009, 0.013, 0.02])
        bpy.ops.mesh.primitive_uv_sphere_add(radius=s, segments=12, ring_count=8, location=(radius * math.cos(a), radius * math.sin(a), z))
        o = bpy.context.object
        o.scale = (1, 1, r.uniform(1, 1.7))
        o.data.materials.append(glass)
        for p in o.data.polygons:
            p.use_smooth = True


if "mug" in wanted:
    # A Czech half-litre handled mug with sunken dimples and a deep wet head.
    scene((0.03, 0.02, 0.01), (0, -4.6, 1.35), (0.13, 0, 0.72), 62, 2600)
    sweep((0.004, 0.026, 0.02), 0.55)
    glass = material("glass", (1, 1, 1), 0.015, 0, 1, 1.5)
    lathe("body", [(0.42, 0), (0.46, 0.02), (0.47, 0.08), (0.455, 0.16), (0.462, 0.7), (0.47, 1.34), (0.452, 1.36), (0.435, 1.33), (0.42, 0.7), (0.41, 0.2), (0.36, 0.14), (0.0, 0.13)], glass, 144, 12, 0.03, (0.18, 1.02))
    beer = material("beer", (1.0, 0.72, 0.22), 0.02, 0, 1, 1.34)
    lathe("beer", [(0.0, 0.135), (0.355, 0.145), (0.405, 0.205), (0.4155, 0.7), (0.424, 1.08), (0.0, 1.08)], beer)
    foam = material("foam", (1.0, 0.95, 0.84), 0.75, emit=(1, 0.9, 0.72, 0.35))
    foam.node_tree.nodes["Principled BSDF"].inputs["Subsurface Weight"].default_value = 0.35
    foam.node_tree.nodes["Principled BSDF"].inputs["Subsurface Radius"].default_value = (0.1, 0.08, 0.05)
    f = lathe("foam", [(0.0, 1.082), (0.424, 1.082), (0.428, 1.33), (0.45, 1.375), (0.47, 1.43), (0.44, 1.5), (0.34, 1.545), (0.2, 1.56), (0.0, 1.565)], foam)
    f.modifiers.new("s", "SUBSURF").render_levels = 2
    t = bpy.data.textures.new("foam", "CLOUDS")
    t.noise_scale = 0.13
    d = f.modifiers.new("d", "DISPLACE")
    d.texture, d.strength, d.mid_level = t, 0.035, 0.5
    # Handle
    cu = bpy.data.curves.new("h", "CURVE")
    cu.dimensions, cu.bevel_depth, cu.bevel_resolution = "3D", 0.055, 8
    sp = cu.splines.new("BEZIER")
    pts = [(0.44, 0, 1.12), (0.74, 0, 1.06), (0.77, 0, 0.62), (0.43, 0, 0.33)]
    sp.bezier_points.add(3)
    for p, co in zip(sp.bezier_points, pts):
        p.co, p.handle_left_type, p.handle_right_type = co, "AUTO", "AUTO"
    o = bpy.data.objects.new("h", cu)
    bpy.context.collection.objects.link(o)
    cu.materials.append(glass)
    drops(0.472, 0.1, 1.3, 170, 4)
    # The photographer's trick: a bright card behind the beer, unseen past the glass.
    bpy.ops.mesh.primitive_plane_add(size=1, location=(0, 0.62, 0.68), rotation=(math.pi / 2, 0, 0))
    card = bpy.context.object
    card.scale = (0.74, 1.15, 1)
    card.data.materials.append(material("card", (0, 0, 0), emit=(1, 0.55, 0.12, 2.6)))
    card.visible_camera = card.visible_diffuse = card.visible_shadow = False
    render("mug")

if "sofa" in wanted:
    scene((0.75, 0.72, 0.68), (-1.9, -6.6, 2.0), (0, 0.1, 0.55), 58, 900)
    sweep((0.83, 0.50, 0.33))
    cloth = material("cloth", (0.045, 0.17, 0.16), 0.95)
    cloth.node_tree.nodes["Principled BSDF"].inputs["Sheen Weight"].default_value = 0.5
    wood = material("wood", (0.42, 0.22, 0.10), 0.4)

    def cushion(size, loc, rot=(0, 0, 0), mat=cloth, bev=0.09):
        bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
        o = bpy.context.object
        o.scale = size
        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
        b = o.modifiers.new("b", "BEVEL")
        b.width, b.segments = bev, 6
        o.modifiers.new("s", "SUBSURF").render_levels = 2
        o.data.materials.append(mat)
        bpy.ops.object.shade_smooth()

    cushion((2.7, 1.02, 0.24), (0, 0, 0.34), bev=0.05)
    for x in (-0.66, 0.66):
        cushion((1.27, 0.92, 0.26), (x, -0.06, 0.56))
        cushion((1.22, 0.27, 0.62), (x, 0.40, 0.95), (-0.2, 0, 0))
    for x in (-1.42, 1.42):
        cushion((0.22, 1.05, 0.62), (x, 0, 0.56), bev=0.08)
    cushion((2.8, 0.2, 0.86), (0, 0.6, 0.72), (-0.1, 0, 0), bev=0.07)
    cushion((0.5, 0.17, 0.48), (-0.98, 0.1, 0.92), (-0.35, 0.12, 0.2), material("mustard", (0.82, 0.43, 0.05), 0.9))
    for x in (-1.25, 1.25):
        for y in (-0.4, 0.42):
            bpy.ops.mesh.primitive_cone_add(radius1=0.022, radius2=0.045, depth=0.24, location=(x, y, 0.12))
            bpy.context.object.data.materials.append(wood)
    # A floor lamp and a rubber plant beside it.
    bpy.ops.mesh.primitive_cylinder_add(radius=0.016, depth=1.9, location=(1.95, 0.35, 0.95))
    brass = material("brass", (0.8, 0.52, 0.2), 0.25, 1)
    bpy.context.object.data.materials.append(brass)
    bpy.ops.mesh.primitive_cylinder_add(radius=0.18, depth=0.03, location=(1.95, 0.35, 0.015))
    bpy.context.object.data.materials.append(brass)
    lathe("shade", [(0.30, 0), (0.17, 0.34)], material("shade", (1, 0.9, 0.7), 0.8, emit=(1, 0.72, 0.38, 1.6))).location = (1.95, 0.35, 1.72)
    render("sofa")

if "bottle" in wanted:
    scene((0.8, 0.9, 0.6), (0, -5.4, 1.4), (0, 0, 1.12), 58, 900)
    sweep((0.80, 0.88, 0.28))
    glass = material("glass", (0.92, 1, 0.9), 0.01, 0, 1, 1.48)
    prof = [(0.0, 0.0), (0.27, 0.0), (0.3, 0.04), (0.3, 1.25), (0.28, 1.45), (0.17, 1.72), (0.115, 1.95), (0.112, 2.2), (0.125, 2.22), (0.125, 2.28), (0.1, 2.28), (0.095, 1.95), (0.15, 1.72), (0.26, 1.45), (0.28, 1.25), (0.28, 0.06), (0, 0.05)]
    lathe("bottle", prof, glass)
    drink = material("drink", (0.98, 0.93, 0.45), 0.02, 0, 1, 1.34)
    lathe("drink", [(0, 0.055), (0.276, 0.065), (0.276, 1.25), (0.256, 1.45), (0.146, 1.72), (0.10, 1.86), (0, 1.86)], drink)
    lathe("cap", [(0.135, 2.2), (0.14, 2.23), (0.128, 2.3), (0, 2.31)], material("cap", (0.05, 0.28, 0.13), 0.3, 0.6), 21)
    lathe("label", [(0.3035, 0.36), (0.3035, 1.08)], material("label", (0.97, 0.96, 0.88), 0.7))
    lathe("band", [(0.3045, 0.44), (0.3045, 0.62)], material("band", (0.05, 0.30, 0.15), 0.7))
    drops(0.303, 0.05, 1.3, 90, 9)
    # Elderflower umbels: dozens of five-petalled florets on branching stems.
    r = random.Random(2)
    petal, eye, stem = material("petal", (1, 1, 0.9), 0.6), material("eye", (0.9, 0.8, 0.2), 0.6), material("stem", (0.2, 0.42, 0.1), 0.6)
    leaf = material("leaf", (0.07, 0.27, 0.06), 0.5)
    fv, ff = [], []
    for k in range(5):
        a = math.tau * k / 5
        b = len(fv)
        for u, v in [(0.004, 0), (0.018, 0.011), (0.034, 0.006), (0.034, -0.006), (0.018, -0.011)]:
            fv.append((u * math.cos(a) - v * math.sin(a), u * math.sin(a) + v * math.cos(a), 0.003 if u > 0.02 else 0))
        ff.append(tuple(range(b, b + 5)))
    fm = bpy.data.meshes.new("f")
    fm.from_pydata(fv, [], ff)
    fm.materials.append(petal)
    for cx, cy, cz, tilt, size in [(-0.62, -0.32, 0.42, 0.5, 0.42), (0.66, -0.2, 0.34, -0.55, 0.46), (0.52, 0.45, 1.0, -0.4, 0.4), (-0.6, 0.5, 0.95, 0.4, 0.42)]:
        root = bpy.data.objects.new("u", None)
        bpy.context.collection.objects.link(root)
        root.location, root.rotation_euler = (cx, cy, cz), (0.75, tilt, r.random())
        for _ in range(230):
            q, a = math.sqrt(r.random()) * size, r.uniform(0, math.tau)
            o = bpy.data.objects.new("f", fm)
            o.location = (q * math.cos(a), q * math.sin(a), 0.1 - q * q * 0.55 + r.uniform(-0.012, 0.012))
            o.rotation_euler = (r.uniform(-0.4, 0.4), r.uniform(-0.4, 0.4), r.random() * 6)
            o.scale = (1.25,) * 3
            o.parent = root
            bpy.context.collection.objects.link(o)
        for i in range(22):
            a, q = math.tau * i / 22, size * r.uniform(0.35, 0.9)
            c = bpy.data.curves.new("s", "CURVE")
            c.dimensions, c.bevel_depth = "3D", 0.005
            p = c.splines.new("POLY")
            p.points.add(1)
            p.points[0].co = (0, 0, -0.32, 1)
            p.points[1].co = (q * math.cos(a), q * math.sin(a), 0.08 - q * q * 0.55, 1)
            c.materials.append(stem)
            o = bpy.data.objects.new("s", c)
            o.parent = root
            bpy.context.collection.objects.link(o)
        for i in range(4):
            a = r.uniform(0, math.tau)
            lm = bpy.data.meshes.new("leaf")
            n = 9
            vs = [(0.62 * t / n, s * 0.13 * math.sin(math.pi * (t / n) ** 0.8), 0.05 * abs(s) - 0.18 * (t / n) ** 2) for t in range(n + 1) for s in (-1, 0, 1)]
            lm.from_pydata(vs, [], [(3 * t + s, 3 * t + s + 1, 3 * t + s + 4, 3 * t + s + 3) for t in range(n) for s in (0, 1)])
            lm.materials.append(leaf)
            o = bpy.data.objects.new("leaf", lm)
            o.parent, o.location, o.rotation_euler = root, (0, 0, -0.12), (0, 0.1, a)
            bpy.context.collection.objects.link(o)
    render("bottle")
