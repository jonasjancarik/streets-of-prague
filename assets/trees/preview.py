"""Picture a row of street trees with the game's own tree shader, leaf atlas and banks.

  uv run --with wgpu --with numpy --with pillow python assets/trees/preview.py OUT.png \
      [--from=0,95,40] [--at=0,3,0] [--fov 45] [--street] [--species 2] [--bare .8] [--time]
  --before FOLDER   use the older shader (old_trees.wgsl in FOLDER) with the v2 bank

Real sun and sky of a June day at 13 h, with a sun shadow map; the street, the wall and the tonemap are
approximations. --street uses the near models as on foot; without it, the overhead ones.
--time prints how long a picture takes and its
triangles. --shade puts the whole street in a building's shadow.
--colours FILE.npy gives the trees rows of linear colours, such as the real ones of a tile. --forest fills the picture
with crowns. --green near|far|above plants conifers and bushes in a lawn instead: near by, as they are
past the change at 58 m, or as the overhead view has them. --reach measures, on 60 trees seen straight from above, how far the leaves come.
"""
import argparse, gzip, json, math, re, struct
from pathlib import Path
import numpy as np
import wgpu
from PIL import Image

root = Path(__file__).resolve().parents[2]
a = argparse.ArgumentParser()
a.add_argument("out"), a.add_argument("--from", dest="eye", default="0,95,40"), a.add_argument("--at", default="0,3,0")
a.add_argument("--fov", type=float, default=45), a.add_argument("--street", action="store_true"), a.add_argument("--far", action="store_true")
a.add_argument("--species", type=int, default=-1), a.add_argument("--bare", type=float, default=0), a.add_argument("--turn", type=float, default=0)
a.add_argument("--forest", action="store_true"), a.add_argument("--reach", action="store_true"), a.add_argument("--before"), a.add_argument("--time", action="store_true"), a.add_argument("--wood", type=float, default=1), a.add_argument("--size", default="1600x1000"), a.add_argument("--shade", action="store_true"), a.add_argument("--colours"), a.add_argument("--fresh", type=float, default=0)
a.add_argument("--green", choices=["near", "far", "above"]), a.add_argument("--snow", type=float, default=0)
a.add_argument("--slope", type=float, default=0, help="how much the ground rises a metre, away from the eye")
o = a.parse_args()
src = root / "rust/crates/sop-render/src"
read = lambda p: Path(p).read_text(encoding="utf8").replace("\r\n", "\n")

# --- the shader, joined as standing_trees::shader() does ---
fine = read(src / "standing_trees/fine_leaves.rs")
const = lambda n: re.search(rf'const {n}:&str="(.*?)";', fine).group(1)
tree = read(Path(o.before) / "old_trees.wgsl") if o.before else read(root / "rust/shaders/standing_trees.wgsl") + "\n" + read(src / "standing_trees/crowns.wgsl")
def change(s, x, y):
    assert s.count(x) == 1, x
    return s.replace(x, y)
tree = change(tree, "@interpolate(flat) kind:u32};", f"@interpolate(flat) kind:u32{const('FIELDS')}}};")
tree = change(tree, "o.state=vec4(bare,own,year,leafy);return o;", f"o.state=vec4(bare,own,year,leafy);{const('AXES')}return o;")
tree = change(tree, "i.tuft.z>=0.&&frame.weather.w<.5", "i.tuft.z>=0.&&frame.weather.w>.5")
head = "@fragment fn fs_tree(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{"
tree = change(tree, head, read(src / "standing_trees/fine_leaves.wgsl") + "\n" + head + const("FRAGMENT"))
tree = change(tree, "if(i.tuft.z>=0.){let rim=smoothstep(.72,.94,length(i.tuft.xy));c*=mix(1.,.5,rim);}n=select(-n,n,front);", "c*=leaf_state.w;n=leaf_state.xyz;")
at = tree.index("@fragment fn fs_tree(")
end = tree.index(" c*=1.-frame.weather.y", at)
alpha = tree[at:end].replace("||i.part.y< -1.5", "").replace("*card_facing(i)", "").replace(head[:-1], "@fragment fn fs_tree_shadow(i:Out,@builtin(front_facing) front:bool)")
bindings = re.search(r'const BINDINGS: &str = r#"(.*?)"#', read(src / "source_shaders.rs"), re.S).group(1).replace("source_cloud(world),1.)", "0.,1.)" if o.shade else "source_sun_visibility(world,n),1.)")
code = "\n".join([read(root / "rust/shaders/material_closure.wgsl"), read(root / "rust/shaders/light_models.wgsl"), bindings, """
struct SunMap{matrix:mat4x4<f32>};
@group(2) @binding(0) var<uniform> sunmap:SunMap;
@group(2) @binding(1) var sundepth:texture_depth_2d;
@group(2) @binding(2) var suncompare:sampler_comparison;
fn source_sun_visibility(world:vec3<f32>,normal:vec3<f32>)->f32{let p=sunmap.matrix*vec4(world+normal*.06,1.);let uv=p.xy*vec2(.5,-.5)+.5;var s=0.;
 for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){s+=textureSampleCompareLevel(sundepth,suncompare,uv+vec2(f32(x),f32(y))/4096.,p.z-.0012);}}return s/9.;}
fn source_apply_fog(c:vec4<f32>,depth:f32)->vec4<f32>{return c;}
fn canvas(p:vec3<f32>)->vec3<f32>{return vec3(0.);}""", tree, alpha + "}", """
struct G{@builtin(position) clip:vec4<f32>,@location(0) w:vec3<f32>,@location(1) n:vec3<f32>};
@vertex fn vs_ground(@builtin(vertex_index) k:u32)->G{var q=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));let c=q[k%6u];var w=vec3(c.x*200.,0.,c.y*200.);var n=vec3(0.,1.,0.);
 if(k>=6u){w=vec3(c.x*200.,c.y*9.+9.,-12.);n=vec3(0.,0.,1.);}w+=vec3(BASEX,0.,BASEZ);w.y+=SLOPE*(w.z-(BASEZ));return G(camera.view_projection*vec4(w,1.),w,n);}
@fragment fn fs_ground(i:G)->@location(0) vec4<f32>{let p=i.w-vec3(BASEX,0.,BASEZ);var c=vec3(.085,.083,.085);let e=abs(p.z);
 if(e>4.2){let t=floor(p.xz*vec2(3.,3.));c=mix(vec3(.30,.27,.22),vec3(.38,.35,.30),hash12(t));let j=fract(p.xz*3.);if(min(j.x,j.y)<.06){c*=.7;}}
 if(i.n.z>.5){c=vec3(.52,.46,.34);let g=fract(p.xy*vec2(.33,.28));if(g.x>.33&&g.x<.67&&g.y>.25&&g.y<.8){c=vec3(.05,.06,.07);}}
 return vec4(source_lambert(c,i.n,i.w),1.);}"""])
BASE = np.array([-4096., 0, -2504.])
code = code.replace("SLOPE", str(o.slope)).replace("BASEX", str(BASE[0])).replace("BASEZ", str(BASE[2]))
if o.green: code = code.replace("if(i.n.z>.5){", "if(p.z>2.){c=mix(vec3(.045,.085,.018),vec3(.085,.13,.035),hash12(floor(p.xz*22.)));}if(i.n.z>.5){")
device = wgpu.gpu.request_adapter_sync(power_preference="high-performance").request_device_sync()
module = device.create_shader_module(code=code)


def bank(name):
    raw = gzip.decompress((root / "rust/assets" / name).read_bytes())
    n = lambda k: struct.unpack_from("<I", raw, k)[0]
    h = 64 + n(12)
    m = json.loads(raw[64:h])
    cut = h + m["vertices"] * 108
    return m["parts"], raw[h:cut], raw[cut:]


v = "v2" if o.before else "v3"
parts, vb, ib = bank(f"standing-trees-{v}.bin.gz")
shades = {}
if o.street:
    ww, wvb, wib = bank(f"standing-tree-wood-{v}.bin.gz")
    shift, first = len(vb) // 108, len(ib) // 4
    for p in ww:
        if p["detail"] == .5 and not o.before: shades[p["kind"]] = [p["shadow"][0] + first, p["shadow"][1]]
        if p["detail"] == o.wood: parts[p["kind"]] = dict(p, first=p["first"] + first)
    vb, ib = vb + wvb, ib + (np.frombuffer(wib, "<u4") + shift).tobytes()

# --- a street of trees, as tree_instances/compose.rs fits them ---
r = np.random.default_rng(11)
lin = lambda h: [((h >> k & 255) / 255 / 12.92 if (h >> k & 255) / 255 < .04045 else ((h >> k & 255) / 255 + .055) ** 2.4 / 1.055 ** 2.4) for k in (16, 8, 0)]
rows = []
for side in (-1, 1):
    for k in range(9):
        x, z = (k - 4) * 8.5 + r.uniform(-.6, .6), side * 5.6
        radius = 2.0 if (k * 3 + side) % 7 == 0 else r.uniform(3.2, 6.1)
        tall = r.uniform(1, 1.35)
        h, deep = radius * r.uniform(1.6, 2.2) * tall, r.uniform(.85, 1.15) * tall
        h = max(h, 3.4)
        if o.species == 5:  # (a ginkgo's own measures, tree_instances/placement.rs)
            radius = 1.8 + (radius - 2) * .39
            deep = 3.1 * .42 / .75
            h = 3.1 * radius - .75 * deep * radius
        t = r.uniform(0, np.pi)
        sx, sy, sz = radius * r.uniform(.9, 1.1), radius * deep, radius * r.uniform(.9, 1.1)
        m = [math.cos(t) * sx, 0, -math.sin(t) * sx, 0, 0, sy, 0, 0, math.sin(t) * sz, 0, math.cos(t) * sz, 0, *(BASE + [x, h + o.slope * z, z]), 1]
        colour = np.array(lin([0x6f9440, 0x7f9c45, 0x5f8638][r.integers(3)])) + r.uniform(-.02, .02)
        year = r.random() * .98 + 4 * round(h / (radius * deep) * 128)
        if o.colours: colour = np.load(o.colours)[len(rows) % len(np.load(o.colours))][:3]
        species = o.species if o.species >= 0 else (0 if side < 0 else 1 + k // 3)
        rows.append((int(radius >= 5), [*m, *colour, year, *r.uniform(.82, 1.12, 8)], species))
if o.forest or o.reach:
    made, rows = rows, []
    for k in range(17 * 12 if o.forest else 60):
        q = made[k % len(made)] if o.forest else (k % 2, *made[k % len(made)][1:])
        v = list(q[1])
        across, gap = (17, 7.6) if o.forest else (10, 16.)
        t, size = r.uniform(0, np.pi), r.uniform(3.4, 6.2) if o.forest else 5.
        v[:16] = [math.cos(t) * size, 0, -math.sin(t) * size, 0, 0, size * 1.1, 0, 0, math.sin(t) * size, 0, math.cos(t) * size, 0, BASE[0] + (k % across - (across - 1) / 2) * gap, 9., BASE[2] + (k // across - (12 if o.forest else 6) / 2 + .5) * gap, 1]
        if o.reach: v[20:] = [1.] * 8
        rows.append((q[0], v, q[2]))
packs, draws, shadows, triangles = [], [], [], 0
if o.green:
    # (species, place, radius, height), as compose.rs makes them. 9 to 11 are bushes.
    r, old = np.random.default_rng(5), len(parts) == 10
    plants = [(7, -15, 5, 2.9, 10.5), (8, -7.5, 6, 3.3, 12.), (7, 0, 5, 2.6, 8.6), (7, 5.2, 7, 1.5, 4.6), (8, 11, 5, 2.9, 9.5), (7, 18, 6, 3.6, 14.)]
    plants += [(9, -11, 11, 1.4, 1.7), (10, -7.2, 11.5, 1.2, 1.5), (11, -3.6, 11, 1.6, .85), (9, .2, 11.4, 1.2, 1.35), (10, 3.8, 11, 1., 1.25), (11, 7., 11.5, 1.3, .7), (9, 10.6, 11, 1.6, 1.6)]
    if o.forest: plants = [((7, 7, 8)[(k * 7 + k // 14) % 3], (k % 14 - 6.5) * 6.2, (k // 14 - 4.5) * 6.2, r.uniform(2.2, 3.8), 0) for k in range(140)]
    todo = {}
    for species, x, z, wide, tall in plants:
        bush, t = species > 8, r.uniform(0, np.pi)
        tall = tall or wide * r.uniform(3.1, 3.9)
        up = tall / 1.12 if bush else wide * r.uniform(.9, 1.1) * tall / wide / 3.3
        h = .37 * up if bush else tall - 1.4 * up
        colour = np.array(lin([0x3f5e3a, 0x34523a, 0x4a6842][r.integers(3)] if not bush else [0x5a7a38, 0x68883e, 0x4e6c3a][r.integers(3)])) + r.uniform(-.008, .008)
        year = 1. if species in (7, 8, 10, 11) else 2. + r.random() * .98
        if not bush and not old: year += 4 * round(h / up * 128)
        kinds = {"near": [8] if old else [species + 3], "far": [8], "above": [2, 8]}[o.green] if bush else [3, 9] if old else [{7: (3, 9), 8: (11, 10)}[species][o.green == "near"]]
        m = [math.cos(t) * wide, 0, -math.sin(t) * wide, 0, 0, up, 0, 0, math.sin(t) * wide, 0, math.cos(t) * wide, 0, *(BASE + [x, h + o.slope * z, z]), 1]
        row = np.array([*m, *colour, year, *r.uniform(.9, 1.1, 8)], "<f4").tobytes()
        for kind in kinds: todo.setdefault(kind, []).append(row + struct.pack("<4I", kind, species, int(o.slope * 32767) << 16, 0))
    for kind, mine in sorted(todo.items()):
        p = parts[kind]
        draws.append((p["count"], len(mine), p["first"], len(packs)))
        # What the game lets cast a shadow.
        f, c = p.get("shadow") or (p["first"], p["count"])
        if not (old and kind == 9) and (kind != 8 or o.green != "above"): shadows.append((c, len(mine), f, len(packs)))
        triangles += p["count"] // 3 * len(mine)
        packs += mine
    rows = []
for kind in () if o.green else ((4, 5) if o.street and not o.far else (0, 1) if o.street else (0, 1, 6, 7)):
    mine = [q for q in rows if q[0] == kind % 2]
    if not mine: continue
    p = parts[kind]
    f, c = p["simple"] if o.street and p.get("simple") else (p["first"], p["count"])
    draws.append((c, len(mine), f, len(packs)))
    sf, sc = shades.get(kind) or p.get("shadow") or (f, c)
    if len(shadows) < 2: shadows.append((sc, len(mine), sf, len(packs)))
    triangles += c // 3 * len(mine)
    packs += [np.array(q[1], "<f4").tobytes() + struct.pack("<4I", kind, q[2], int(o.slope * 32767) << 16, 0) for q in mine]

W, H = (1600, 960) if o.reach else map(int, o.size.split("x"))
vec = lambda s: np.array([float(k) for k in s.split(",")])
def look(eye, at, up=(0, 1, 0)):
    f = (at - eye) / np.linalg.norm(at - eye)
    s = np.cross(f, up); s /= np.linalg.norm(s)
    u = np.cross(s, f)
    return np.array([[*s, -s @ eye], [*u, -u @ eye], [*-f, f @ eye], [0, 0, 0, 1]])
eye = BASE + vec(o.eye)
if o.reach: eye, o.at, o.fov = BASE + [0, 3009., .01], "0,9,0", 2 * math.degrees(math.atan(48 / 3000))
near, far, t = 100. if o.reach else .1, 5000., 1 / math.tan(math.radians(o.fov) / 2)
proj = np.array([[t * H / W, 0, 0, 0], [0, t, 0, 0], [0, 0, far / (near - far), near * far / (near - far)], [0, 0, -1, 0]])
camera = np.array([*(proj @ look(eye, BASE + vec(o.at))).T.ravel(), *eye, 1], "<f4")
sun = np.array([.45, .72, .53]); sun /= np.linalg.norm(sun)
S = 48.
sunview = np.array([[1 / S, 0, 0, 0], [0, 1 / S, 0, 0], [0, 0, -1 / 200, 0], [0, 0, 0, 1]]) @ look(BASE + sun * 100, BASE)
suncam = np.array([*sunview.T.ravel(), *(BASE + sun * 100), 1], "<f4")
light = np.array([*sun, 0, 3.9, 2.996, 2.056, 0, .677, .815, 1.193, 0, .311, .258, .162, 0, .677, .815, 1.193, 0, .311, .258, .162, 0, 0, 0, 0, 1, 0, 0, 0, 0], "<f4")
frame = np.zeros(32, "<f4")
frame[0], frame[2] = o.turn, o.fresh
frame[6] = o.snow
frame[4], frame[7], frame[8:12] = o.bare, float(not (o.street or o.green in ("near", "far"))), (3, .3, .93, .37)

buf = lambda d, usage: device.create_buffer_with_data(data=d if isinstance(d, bytes) else d.tobytes(), usage=usage)
def texture(pixels, srgb=True):
    fmt = "rgba8unorm-srgb" if srgb else "rgba8unorm"
    levels = [pixels]
    while min(levels[-1].shape[:2]) > 1:
        p = levels[-1].astype("f4") / 255
        e = p[..., :3]
        if srgb: p = np.dstack([np.where(e <= .04045, e / 12.92, ((e + .055) / 1.055) ** 2.4), p[..., 3:]])
        p = (p[::2, ::2] + p[1::2, ::2] + p[::2, 1::2] + p[1::2, 1::2]) / 4
        e = p[..., :3]
        if srgb: p = np.dstack([np.where(e <= .0031308, e * 12.92, 1.055 * e ** (1 / 2.4) - .055), p[..., 3:]])
        levels.append(np.clip(p * 255 + .5, 0, 255).astype("u1"))
    h, w = pixels.shape[:2]
    x = device.create_texture(size=(w, h, 1), format=fmt, mip_level_count=len(levels), usage="TEXTURE_BINDING|COPY_DST")
    for k, p in enumerate(levels):
        device.queue.write_texture({"texture": x, "mip_level": k}, np.ascontiguousarray(p), {"bytes_per_row": p.shape[1] * 4}, (p.shape[1], p.shape[0], 1))
    return x.create_view()
picture = lambda p: texture(np.asarray(Image.open(p).convert("RGBA"))[::-1])
files = ("public/street-trees.webp", "public/bark.webp") if o.before else ("rust/assets/tree-leaves.webp", "rust/assets/tree-bark.webp")
smooth = dict(mag_filter="linear", min_filter="linear", mipmap_filter="linear", max_anisotropy=4)
sampler = device.create_sampler(**smooth)
around = device.create_sampler(address_mode_u="repeat", address_mode_v="repeat", **smooth)
blank = texture(np.zeros((1, 1, 4), "u1"), False)
sm = device.create_texture(size=(4096, 4096, 1), format="depth32float", usage="RENDER_ATTACHMENT|TEXTURE_BINDING")
groups = {1: {0: {"buffer": buf(frame, "UNIFORM")}, 1: {"buffer": buf(b"".join(packs), "STORAGE")}, 2: picture(root / files[0]), 3: picture(root / files[1]), 4: sampler, 5: around},
          2: {0: {"buffer": buf(np.array(sunview.T.ravel(), "<f4"), "UNIFORM")}, 1: sm.create_view(), 2: device.create_sampler(compare="less", mag_filter="linear", min_filter="linear")},
          3: {0: {"buffer": buf(light, "UNIFORM")}, 1: blank, 2: sampler, 3: blank, 4: sampler}}
B, F = wgpu.ShaderStage.VERTEX | wgpu.ShaderStage.FRAGMENT, {"sample_type": "float", "view_dimension": "2d"}
U, X = {"buffer": {"type": "uniform"}}, {"sampler": {"type": "filtering"}}
T = {"texture": F}
def layout(*e): return device.create_bind_group_layout(entries=[dict(binding=k, visibility=B, **q) for k, q in enumerate(e)])
ls = [layout(U), layout(U, {"buffer": {"type": "read-only-storage"}}, T, T, X, X), layout(U, {"texture": {"sample_type": "depth", "view_dimension": "2d"}}, {"sampler": {"type": "comparison"}}), layout(U, T, X, T, X)]
none = layout()
bind = lambda k, e: device.create_bind_group(layout=ls[k], entries=[{"binding": b, "resource": q} for b, q in e.items()])
fmts = ["float32x3"] * 6 + ["float32x2", "float32x4", "float32x3"]
offs = [0, 12, 24, 36, 48, 60, 72, 80, 96]
buffers = [{"array_stride": 108, "attributes": [{"format": f, "offset": k, "shader_location": n} for n, (f, k) in enumerate(zip(fmts, offs))]}]
def pipe(vs, fs, shadow=False, bufs=buffers):
    return device.create_render_pipeline(layout=device.create_pipeline_layout(bind_group_layouts=[ls[0], ls[1], none if shadow else ls[2], ls[3]]), multisample={"count": 1 if shadow else 4},
        vertex={"module": module, "entry_point": vs, "buffers": bufs}, primitive={"topology": "triangle-list", "cull_mode": "none"},
        depth_stencil={"format": "depth32float", "depth_write_enabled": True, "depth_compare": "less"}, fragment={"module": module, "entry_point": fs, "targets": [] if shadow else [{"format": "rgba16float"}]})
trees, caster, floor = pipe("vs_tree", "fs_tree"), pipe("vs_tree", "fs_tree_shadow", True), pipe("vs_ground", "fs_ground", bufs=[])
vertices, indices = buf(vb, "VERTEX"), buf(ib, "INDEX")
colour = device.create_texture(size=(W, H, 1), format="rgba16float", sample_count=4, usage="RENDER_ATTACHMENT")
flat = device.create_texture(size=(W, H, 1), format="rgba16float", usage="RENDER_ATTACHMENT|COPY_SRC")
depth = device.create_texture(size=(W, H, 1), format="depth32float", sample_count=4, usage="RENDER_ATTACHMENT")
bound = {k: bind(k, e) for k, e in groups.items()}
eyes, suns = bind(0, {0: {"buffer": buf(camera, "UNIFORM")}}), bind(0, {0: {"buffer": buf(suncam, "UNIFORM")}})
empty = device.create_bind_group(layout=none, entries=[])


def crowns(p):
    p.set_vertex_buffer(0, vertices)
    p.set_index_buffer(indices, "uint32")
    for c, n, f, s in draws: p.draw_indexed(c, n, f, 0, s)


def render(q=None):
    e = device.create_command_encoder()
    stamp = {} if q is None else {"timestamp_writes": {"query_set": q, "beginning_of_pass_write_index": 0, "end_of_pass_write_index": 1}}
    p = e.begin_render_pass(color_attachments=[], depth_stencil_attachment={"view": sm.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"}, **stamp)
    p.set_pipeline(caster); p.set_bind_group(0, suns); p.set_bind_group(1, bound[1]); p.set_bind_group(2, empty); p.set_bind_group(3, bound[3])
    p.set_vertex_buffer(0, vertices); p.set_index_buffer(indices, "uint32")
    for c, n, f, s in shadows: p.draw_indexed(c, n, f, 0, s)
    p.end()
    if q is not None: stamp["timestamp_writes"] = dict(stamp["timestamp_writes"], beginning_of_pass_write_index=2, end_of_pass_write_index=3)
    p = e.begin_render_pass(color_attachments=[{"view": colour.create_view(), "resolve_target": flat.create_view(), "clear_value": [.42, .58, .85, 1], "load_op": "clear", "store_op": "store"}],
        depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"}, **stamp)
    p.set_bind_group(0, eyes)
    for k, g in bound.items(): p.set_bind_group(k, g)
    if not o.reach: p.set_pipeline(floor); p.draw(12)
    p.set_pipeline(trees); crowns(p)
    p.end()
    return e


if o.time:
    # Wall time of many pictures: a tile renderer's timestamps overlap from pass to pass.
    import time
    got, best = device.create_buffer(size=4, usage="COPY_SRC|COPY_DST"), []
    for _ in range(9):
        t = time.perf_counter()
        for _ in range(30): device.queue.submit([render().finish()])
        device.queue.read_buffer(got)
        best.append((time.perf_counter() - t) / 30 * 1000)
    print("ms per picture with its shadow map: best %.2f, median %.2f" % (min(best), np.median(best)), "| triangles", triangles, "trees", len(rows) or len(packs))
device.queue.submit([render().finish()])
raw = np.frombuffer(device.queue.read_texture({"texture": flat}, {"bytes_per_row": W * 8}, (W, H, 1)), "<f2").reshape(H, W, 4)[..., :3].astype("f4")
print(int((~np.isfinite(raw).all(-1)).sum()), "invalid pixels")
if o.reach:
    # The camera is far up, so that a pixel is the same length everywhere: 160 x 96 m.
    shade = np.abs(raw - np.array([.42, .58, .85])).sum(-1) > .02
    k = W / 160.
    yy, xx = np.mgrid[:H, :W]
    out = []
    for q in rows:
        cx, cy = W / 2 + (q[1][12] - BASE[0]) * k, H / 2 + (q[1][14] - BASE[2]) * k
        d = np.hypot(xx - cx, yy - cy) / k / 5.
        mine = shade & (d < 1.6)
        ang = np.arctan2(yy - cy, xx - cx)
        far = [d[mine & (np.abs((ang - a + np.pi) % (2 * np.pi) - np.pi) < .13)].max(initial=0) for a in np.arange(24) * np.pi / 12]
        out.append((np.mean(far), np.max(far), math.sqrt(mine.sum() / math.pi) / k / 5.))
    out = np.array(out)
    for kind in (0, 1): print("kind", kind, "mean reach %.3f, furthest %.3f (worst tree %.3f), radius of equal area %.3f" % (*out[kind::2].mean(0)[:2], out[kind::2, 1].max(), out[kind::2, 2].mean()))
x = np.nan_to_num(raw) * .842
x = np.clip((x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14), 0, 1)
Image.fromarray((255 * np.where(x <= .0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - .055)).astype("u1")).save(o.out)
