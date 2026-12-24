"""Bake the street props for the native game and, with --preview, picture them.

  blender -b --factory-startup -P assets/street-props/build.py -- [--preview DIR] [--glb DIR] [--draft DIR] [--append FuelFascia] [--only Citylight,Hoarding]

--glb writes the near models with their prints, for scripts/render-model.mjs.

Writes rust/assets/street-props.bin and the table that indexes it,
rust/crates/sop-world/src/native_bins/street_props/models.rs (not with --only).
--append FuelFascia leaves every mesh before that one as it is, byte for byte, and bakes only
from there to the end of the list. Another Blender, or another machine's fonts, would change
the older meshes; new ones at the end of models.REGISTRY need nothing else.
--draft writes both to DIR instead, for preview.py --draft DIR; a build in progress reads
the real pair, and fails if they change under it.
"""
import math, re, sys
from pathlib import Path
import numpy as np

here = Path(__file__).resolve().parent
root = here.parents[1]
sys.path[:0] = [str(here)]
import kit, models

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
opt = {args[i]: args[i + 1] for i in range(0, len(args) - 1, 2)}
only = set(opt.get("--only", "").split(",")) - {""}

rows, blob, index, start, first, meshes = [], [], [], 0, 0, {}
table = root / "rust/crates/sop-world/src/native_bins/street_props/models.rs"
kept, old = [], [b"", b""]
if "--append" in opt:
    names = [r[0] for r in models.REGISTRY]
    text = table.read_text(encoding="utf8")
    had = re.search(r"ALL: \[Self; \d+\] = \[(.*?)\]", text).group(1).replace("Self::", "").split(", ")
    n = names.index(opt["--append"])
    assert had[:n] == names[:n], "the bank holds other meshes before that one"
    lines = [l for l in text.split("\n") if l.startswith("    Mesh {")][:n]
    kept = list(zip(names, lines))
    start = max(a + b for l in lines for a, b in (map(int, q) for q in re.findall(r"\[(\d+), (\d+)\]", l)))
    data = (root / "rust/assets/street-props.bin").read_bytes()
    split = 20 * int(re.search(r"VERTICES: usize = (\d+)", text).group(1))
    indices = data[split:split + 4 * start]
    first = int(np.frombuffer(indices, "<u4").max()) + 1
    old = [data[:20 * first], indices]
    models.REGISTRY[:] = models.REGISTRY[n:]
CORNER = np.dtype([("at", "<i2", 4), ("up", "i1", 4), ("paint", "u1", 4), ("t", "<i2", 2)])


def shared(a):
    """Corners packed as vs_prop reads them. Those that agree become one vertex: the vertices,
    and the order the triangles name them."""
    v = np.zeros(len(a), CORNER)
    reach = int(np.ceil(np.abs(a[:, :3]).max() / 32 * 32767))
    v["at"][:, :3], v["at"][:, 3] = np.round(a[:, :3] / (reach / 32767 * 32) * 32767), reach
    v["up"][:, :3] = np.round(a[:, 3:6] * 127)
    v["paint"][:, :3] = np.round(np.sqrt(np.clip(a[:, 6:9], 0, 1)) * 255)
    slot = np.where(a[:, 9] > -0.5, np.floor(a[:, 9] / 2 + 1e-6), 128 - np.round(a[:, 9]))
    v["paint"][:, 3] = slot
    v["t"][:, 0] = np.round(np.where(slot < 128, np.clip(a[:, 9] - 2 * slot, 0, 1), 0) * 32767)
    v["t"][:, 1] = np.round(np.clip(a[:, 10], -1, 1) * 32767)
    _, keep, order = np.unique(v, return_index=True, return_inverse=True)
    rank = np.argsort(np.argsort(keep))  # in the order they are first drawn
    return v[np.sort(keep)], rank[order.ravel()]


for name, make, near, reach, shade in models.REGISTRY:
    if only and name not in only:
        continue
    pair = []
    for detail, far in ((1.0, False), (0.38, False), (1.0, True)):
        # Small pieces need no middle.
        if detail < 1 and len(pair[0]) < 3 * (700 if name in models.PLANTED else 2600):
            pair.append(pair[0][:0])
            continue
        kit.detail = detail
        m = kit.Mesh()
        make(m, far=far)
        a = m.array()
        assert len(a) and np.isfinite(a).all(), name
        pair.append(kit.occlusion(a, 48 if detail == 1 and not far else 24, floor=name != "Hoarding") if shade else a)
    kit.detail = 1.0
    middle = round(near * 2.6) if len(pair[1]) else near
    meshes[name] = pair
    ranges = []
    for a in pair:
        ranges.append((start, len(a)))
        start += len(a)
        if not len(a):
            continue
        corners, order = shared(a)
        blob.append(corners.tobytes())
        index.append((order + first).astype("<u4").tobytes())
        first += len(corners)
    p = np.concatenate(pair)[:, :3]
    rows.append((name, ranges, p.min(0) - 0.01, p.max(0) + 0.01, near, middle, reach))
    print(f"{name}: {len(pair[0])//3} / {len(pair[1])//3} / {len(pair[2])//3} triangles")

draft = Path(opt["--draft"]) if "--draft" in opt else None
if draft or not only:
    data = b"".join([old[0], *blob, old[1], *index])
    (draft or root / "rust/assets").mkdir(exist_ok=True)
    ((draft or root / "rust/assets") / "street-props.bin").write_bytes(data)
    f = lambda v: "[" + ", ".join(f"{x:.3f}" for x in v) + "]"
    rows = kept + [(r[0], f"    Mesh {{ ranges: {[list(k) for k in r[1]]}, bounds: [{f(r[2])}, {f(r[3])}], near: {float(r[4])}, middle: {float(r[5])}, reach: {float(r[6])} }},") for r in rows]
    text = ["//! Generated by assets/street-props/build.py. Index ranges, bounds and distances of the props."]
    text += ["#[derive(Clone, Copy, Debug, PartialEq, Eq)]", "#[repr(u8)]", "pub enum Model {"] + [f"    {r[0]}," for r in rows] + ["}"]
    text += ["impl Model {", f"    pub const ALL: [Self; {len(rows)}] = [" + ", ".join(f"Self::{r[0]}" for r in rows) + "];", "}"]
    text += ["pub struct Mesh {", "    /// Full, middle (none for small pieces) and plain.", "    pub ranges: [[u32; 2]; 3],", "    pub bounds: [[f32; 3]; 2],", "    pub near: f32,", "    pub middle: f32,", "    pub reach: f32,", "}"]
    text += [f"pub const BYTES: usize = {len(data)};", "/// Vertices of 20 bytes; the u32 indices follow them.", f"pub const VERTICES: usize = {first};", f"pub const MESHES: [Mesh; {len(rows)}] = ["]
    text += [r[1] for r in rows] + ["];", ""]
    out = draft / "models.rs" if draft else table
    out.parent.mkdir(exist_ok=True)
    out.write_text("\n".join(text), newline="\n")
    print(len(data), "bytes")

if "--preview" in opt or "--glb" in opt:
    import bpy
    from mathutils import Vector
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device, s.cycles.samples, s.cycles.use_denoising = "CPU", 24, True
    s.render.threads_mode, s.render.threads = "FIXED", 2
    s.view_settings.view_transform = "Standard"
    s.world = bpy.data.worlds.new("w")
    s.world.use_nodes = True
    s.world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.65, 0.8, 1)
    sheets = {k: bpy.data.images.load(str(root / f"rust/assets/street-ads-{k}.webp")) for k in "ab"}

    def material(name, image=None, glow=0):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        t, b = m.node_tree, m.node_tree.nodes["Principled BSDF"]
        c = t.nodes.new("ShaderNodeVertexColor")
        c.layer_name = "c"
        b.inputs["Roughness"].default_value = 0.5
        if image:
            i, x = t.nodes.new("ShaderNodeTexImage"), t.nodes.new("ShaderNodeMixRGB")
            i.image, x.blend_type, x.inputs[0].default_value = image, "MULTIPLY", 1
            t.links.new(i.outputs[0], x.inputs[1])
            t.links.new(c.outputs[0], x.inputs[2])
            t.links.new(x.outputs[0], b.inputs["Base Color"])
            if "--glb" in opt:
                t.links.new(i.outputs[0], b.inputs["Base Color"])
            if glow:
                t.links.new(i.outputs[0], b.inputs["Emission Color"])
                b.inputs["Emission Strength"].default_value = glow
        else:
            t.links.new(c.outputs[0], b.inputs["Base Color"])
        return m

    mats = [material("plain"), material("a", sheets["a"]), material("b", sheets["b"]), material("a-lit", sheets["a"], 1.6), material("b-lit", sheets["b"], 0.4)]

    def rect(slot, base=3):
        """The same slot rules as props.wgsl: which sheet, and x, y, w, h on it."""
        if slot >= 104:
            return 2, (512 * ((slot - 104) % 4) + 2, 4096 + 512 * ((slot - 104) // 4) + 2, 508, 508)
        if slot >= 72:
            return 2, (512 * ((slot - 72) % 4) + 2, 2048 + 512 * ((slot - 72) % 16 // 4) + 2, 508, 508)
        if slot < 10 or slot >= 50:
            i = 13 + base % 2 if slot == 70 else (base + 5 * (slot % 10)) % 13
            return 1, (409 * (i % 5) + 1, 604 * (i // 5) + 1, 408, 603)
        if slot < 20:
            i = (base + slot) % 8
            return 2, (1024 * (i % 2) + 1, 483 * (i // 2) + 1, 1022, 481)
        if slot < 40:
            return 1, (4 + 170 * ((base + slot) % 12), 1815, 160, 226)
        return 2, (4 + 170 * ((base + slot) % 12), 1938, 160, 104)

    for name, (full, _, simple) in meshes.items():
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        shift = max(np.ptp(full[:, 0]) * 1.35, 0.4)
        for arr, dx in ((full, 0.0), (simple, shift))[:1 if "--glb" in opt else 2]:
            me = bpy.data.meshes.new(name)
            me.from_pydata([(p[0] + dx, -p[2], p[1]) for p in arr[:, :3]], [], [(i, i + 1, i + 2) for i in range(0, len(arr), 3)])
            col, uv = me.color_attributes.new("c", "FLOAT_COLOR", "CORNER"), me.uv_layers.new(name="uv")
            for m in mats:
                me.materials.append(m)
            for i, v in enumerate(arr):
                col.data[i].color = (*v[6:9], 1)
                if v[9] >= 0:
                    slot = int(min(arr[i // 3 * 3 + j][9] for j in range(3)) // 2)
                    k, (x, y, w, h) = rect(slot, 3 if "--preview" in opt else [r[0] for r in models.REGISTRY].index(name))
                    uv.data[i].uv = ((x + (v[9] - 2 * slot) * w) / 2048, 1 - (y + v[10] * h) / (8192 if k == 2 else 2048))
                    lit = slot < 10 or 50 <= slot < 60 or 15 <= slot < 20 or slot == 83
                    me.polygons[i // 3].material_index = k + 2 if lit and "--glb" in opt else k
            me.color_attributes.active_color = col
            me.normals_split_custom_set([(v[3], -v[5], v[4]) for v in arr])
            bpy.context.collection.objects.link(bpy.data.objects.new(name, me))
        if "--glb" in opt:
            path = Path(opt["--glb"]) / f"{name}.glb"
            path.parent.mkdir(parents=True, exist_ok=True)
            bpy.ops.export_scene.gltf(filepath=str(path), export_vertex_color="ACTIVE", export_all_vertex_colors=False)
            continue
        lo, hi = np.minimum(full[:, :3].min(0), [9, 0, 9]), full[:, :3].max(0)
        right = shift + simple[:, 0].max()
        span = right - lo[0]
        size = max(span, (hi[1] - lo[1]) * 1.35)
        g = bpy.data.meshes.new("g")
        g.from_pydata([(-60, -60, 0), (60, -60, 0), (60, 60, 0), (-60, 60, 0)], [], [(0, 1, 2, 3)])
        if name not in ("Hoarding", "Print"):
            bpy.context.collection.objects.link(bpy.data.objects.new("g", g))
        l = bpy.data.lights.new("l", "SUN")
        l.energy, l.angle = 3.2, 0.02
        o = bpy.data.objects.new("l", l)
        o.rotation_euler = (0.85, 0.15, -0.6)
        bpy.context.collection.objects.link(o)
        c = bpy.data.cameras.new("c")
        c.lens, c.sensor_width = 50, 36
        o = bpy.data.objects.new("c", c)
        target = Vector(((lo[0] + right) / 2, 0, (lo[1] + hi[1]) / 2))
        o.location = target + Vector((-0.45, -1.45, 0.12)) * size
        o.rotation_euler = (target - o.location).to_track_quat("-Z", "Y").to_euler()
        bpy.context.collection.objects.link(o)
        s.camera = o
        s.render.resolution_x, s.render.resolution_y = 1200, int(1200 * min(1.1, max(0.55, (hi[1] - lo[1]) * 1.3 / span)))
        s.render.filepath = str(Path(opt["--preview"]) / f"{name}.png")
        bpy.ops.render.render(write_still=True)
