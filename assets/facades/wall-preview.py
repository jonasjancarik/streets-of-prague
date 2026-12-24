"""Draws real house fronts close up with the game's own shaders and light, without the game.

  SOP_STREET= SOP_WALLS=walls.bin SOP_FRONTS=lat,lon,metres cargo test -p sop-world --release --lib write_street -- --ignored --nocapture
  uv run --with wgpu --with numpy --with pillow python assets/facades/wall-preview.py walls.bin OUT.png --state PICTURE.json
      [--eye x,y,z --target x,y,z --origin x,y,z] [--shade] [--fov 55] [--size 1600x1000] [--shaders DIR] [--coarse]

--state is the record rust-look.mjs writes beside a picture: its sun, sky and camera are used.
The dump is laid out round its origin, which the test prints. Without a sun map the whole front is
either sunny or, with --shade, in shade; what mouldings shade each other is real. Shop rooms, signs
and plates are left out. --coarse draws the walls that stand in until a close front is ready.
"""
import argparse, json, math, re, time
from pathlib import Path

import numpy as np
import wgpu
from PIL import Image

root = Path(__file__).resolve().parents[2]
a = argparse.ArgumentParser()
a.add_argument("walls"), a.add_argument("out"), a.add_argument("--state", required=True)
triple = lambda s: np.array([float(v) for v in s.split(",")])
a.add_argument("--origin", type=triple, default=np.zeros(3)), a.add_argument("--eye", type=triple), a.add_argument("--target", type=triple)
a.add_argument("--shade", action="store_true"), a.add_argument("--fov", type=float, default=55), a.add_argument("--size", default="1600x1000")
a.add_argument("--shaders", type=Path, default=root / "rust/shaders"), a.add_argument("--turn", type=float, default=0, help="degrees the sun is turned")
a.add_argument("--time", type=int, default=0, help="draw this often and print the milliseconds")
a.add_argument("--only", type=float, default=0, help="metres from the target beyond which walls are left out")
a.add_argument("--coarse", action="store_true", help="draw the walls shown until a close front is ready, and only those")
o = a.parse_args()
W_, H_ = map(int, o.size.split("x"))
read = lambda n: (o.shaders / f"{n}.wgsl").read_text(encoding="utf8")

# ---- The walls ----
raw = np.fromfile(o.walls, "<u4")
floats = raw.view("<f4")
boxes, ground = int(floats[0]), int(floats[1])
relief = raw[2:2 + boxes * 4]
grid = floats[2 + boxes * 4:2 + boxes * 4 + ground].reshape(-1, 3)
walls = floats[2 + boxes * 4 + ground:].reshape(-1, 18).copy()
kind = np.floor(walls[:, 15] + .5)
walls[kind == 9, 15], walls[kind == 9, 13] = 16, 0
kind[kind == 9] = 16
walls, kind = (x[(kind >= 20) == o.coarse] for x in (walls, kind))
n = int(math.sqrt(len(grid)))
i, j = np.meshgrid(np.arange(n - 1), np.arange(n - 1), indexing="ij")
at = (i * n + j).ravel()
floor = np.zeros((len(at) * 6, 18), "f4")
floor[:, :3] = grid[np.stack([at, at + 1, at + n, at + 1, at + n + 1, at + n], 1).ravel()]
floor[:, 4], floor[:, 6:9] = 1, (.16, .155, .145)
floor[:, 9:13] = np.stack([floor[:, 0], floor[:, 1] * 0 + 9, floor[:, 0] * 0 + 40, floor[:, 0] * 0 + 1.3], 1)
floor[:, 13:18] = (0, 1, 2, 0, 1)
state = json.loads(Path(o.state).read_text(encoding="utf8"))
eye = (o.eye if o.eye is not None else np.array(state["camera"]["eye"])) - o.origin
to = (o.target if o.target is not None else np.array(state["camera"]["target"])) - o.origin

# ---- Shaders, put together as the renderer does ----
SUN = "\nfn source_sun_visibility(w:vec3<f32>,n:vec3<f32>)->f32{return %s;}\n" % ("0." if o.shade else "1.")
def lamped(s):
    i, j = s.index("fn source_lamp_from"), s.index("\n\n", s.index("fn source_lamp_light"))
    return s[:i] + "fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{return vec3(0.);}\n" + SUN + s[j:]
sunny = lambda s: s.replace("light.radiance.rgb*vec3(1.-light.cloud.z", "light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z")
base = lamped(read("native_windows")) + read("street_mirror") + "\n" + read("pane_mirror") + "\n" + read("household") + "\n"
tags = "\n".join(read(n) for n in ("street_tags", "wall_materials", "block_surface", "native_relief")) + "\n"
renderer = (o.shaders.parent / "crates/sop-render/src/native_stone.rs").read_text(encoding="utf8")
stone = lamped(read("building_stone_gpu"))
first, second = stone.split("// NATIVE_STREET_TAGS")
piece = lambda name: re.search(r'let %s="(.*?)";' % name, renderer, re.S).group(1)
second = second.replace("let rgba=max(vec4(direct+indirect+", piece("relief"), 1)
second, rest = second.split("let diffuse=color_at(input,f,width);let nv=relief_view(input,f);")
stone = first + piece("paint") + second + "read_stone(input,f,width);let diffuse=color_at(input,f,width);let nv=block_view(input,f);" + rest + "\n" + tags + read("native_stone")
families = {(0,): (sunny(base + tags + read("native_masonry")), "fs_masonry"), (1, 5): (sunny(base + read("native_windows_fragment")), "fs_windows"), (2, 3, 4): (sunny(stone), "fs_hdr"),
            (6, 8, 15): (sunny(base + tags + read("native_metals")), "fs_metals"), (7, 10, 14, 16): (sunny(base + tags + read("native_finish")), "fs_finish"),
            (20, 21): (sunny(base + read("native_shell")), "fs_shell"),
            (11, 12): (sunny(base + tags + read("native_enamel") + "\n" + read("native_paint")), "fs_paint")}

adapter = wgpu.gpu.request_adapter_sync(power_preference="high-performance")
features = [f for f in ("texture-compression-bc",) if f in adapter.features]
device = adapter.request_device_sync(required_features=features, required_limits={"max-sampled-textures-per-shader-stage": 16, "max-buffer-size": 1 << 30})


def texture(layers, fmt="rgba8unorm-srgb", mips=True):
    h, w = layers[0].shape[:2]
    count = int(math.log2(min(h, w))) + 1 if mips else 1
    x = device.create_texture(size=(w, h, len(layers)), format=fmt, mip_level_count=count, usage="TEXTURE_BINDING|COPY_DST")
    for i, p in enumerate(layers):
        for k in range(count):
            device.queue.write_texture({"texture": x, "mip_level": k, "origin": (0, 0, i)}, np.ascontiguousarray(p), {"bytes_per_row": p.shape[1] * 4}, (p.shape[1], p.shape[0], 1))
            if k + 1 < count:
                q = p[:p.shape[0] // 2 * 2, :p.shape[1] // 2 * 2].astype("f4") / 255
                if fmt.endswith("srgb"):
                    q[..., :3] = np.where(q[..., :3] <= .04045, q[..., :3] / 12.92, ((q[..., :3] + .055) / 1.055) ** 2.4)
                m = (q[::2, ::2] + q[1::2, ::2] + q[::2, 1::2] + q[1::2, 1::2]) / 4
                if fmt.endswith("srgb"):
                    m[..., :3] = np.where(m[..., :3] <= .0031308, m[..., :3] * 12.92, 1.055 * m[..., :3] ** (1 / 2.4) - .055)
                p = (np.clip(m, 0, 1) * 255 + .5).astype("u1")
    return x


def blocks(data, side=1024, layers=14):
    count = int(math.log2(side)) + 1
    x = device.create_texture(size=(side, side, layers), format="bc7-rgba-unorm", mip_level_count=count, usage="TEXTURE_BINDING|COPY_DST")
    at = 0
    for layer in range(layers):
        for k in range(count):
            q = max(1, (side >> k) + 3 >> 2)
            device.queue.write_texture({"texture": x, "mip_level": k, "origin": (0, 0, layer)}, data[at:at + q * q * 16], {"bytes_per_row": q * 16}, (q * 4, q * 4, 1))
            at += q * q * 16
    assert at == len(data)
    return x


pic = lambda p: np.asarray(Image.open(root / p).convert("RGBA"))
atlas = pic("public/facades.webp").copy()
atlas[..., 3] = pic("public/facades-mask.webp")[..., 0]
atlas = [atlas[r * 512:r * 512 + 512, c * 256:c * 256 + 256] for r in range(24) for c in range(6)]
grain = lambda p: np.frombuffer((root / p).read_bytes(), "u1").reshape(256, 256, 1).repeat(4, 2)
scans = blocks((root / "rust/assets/wall-materials.bc7").read_bytes()) if "texture-compression-bc" in features else texture([pic("rust/assets/wall-materials.webp")[i * 512:i * 512 + 512] for i in range(14)], "rgba8unorm")
TEX = {"facade_atlas": texture(atlas), "masonry_mask": texture([pic("public/street-facade-masks.webp")], "rgba8unorm"), "wall_scans": scans,
       "strips": texture([pic("public/reflections.webp")[::-1]]), "plaster": texture([pic("public/street-plaster.webp")[::-1]], "rgba8unorm"),
       "source_noise": texture([grain("rust/crates/sop-render/assets/noise-r8.bin")], "rgba8unorm", False), "clouds": texture([grain("rust/crates/sop-render/assets/cloud-r8.bin")], "rgba8unorm")}
# How much a rough surface mirrors, by roughness across and facing down: Lazarov's fit.
rough, facing = np.meshgrid((np.arange(64) + .5) / 64, (np.arange(64) + .5) / 64)
q = [rough * m + c for m, c in ((-1, 1), (-.0275, .0425), (-.572, 1.04), (.022, -.04))]
a004 = np.minimum(q[0] ** 2, 2 ** (-9.28 * facing)) * q[0] + q[1]
TEX["dfg"] = texture([(np.clip(np.dstack([-1.04 * a004 + q[2], 1.04 * a004 + q[3], rough * 0, rough * 0 + 1]), 0, 1) * 255 + .5).astype("u1")], "rgba8unorm", False)
blank = texture([np.zeros((4, 4, 4), "u1") + 128], "rgba8unorm", False)
smooth = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", address_mode_u="repeat", address_mode_v="repeat", max_anisotropy=4)
clamp = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", max_anisotropy=4)

buf = lambda d: device.create_buffer_with_data(data=np.asarray(d, "<f4").tobytes(), usage="UNIFORM")
v4 = lambda v, w=0.0: [*v[:3], w]
s, dome = state["shared_lighting"]["source"], state["shared_lighting"]["atmosphere"]["state"]["dome"]
q, c, z = s["sun_direction"], math.cos(math.radians(o.turn)), math.sin(math.radians(o.turn))
sun = [q[0] * c + q[2] * z, q[1], -q[0] * z + q[2] * c]
light = [*v4(sun), *v4(s["sun_radiance"]), *v4(s["hemi_sky"]), *v4(s["hemi_ground"]), .05, .05, .05, 13, *v4([.05] * 3), .2, .3, .3, 2400, s["exposure"], 0, 0, 0]
atmosphere = [*v4(dome["zenith"]), *v4(dome["horizon"]), *[0] * 40, *np.eye(4).ravel(), *[0] * 12]
f = (to - eye) / np.linalg.norm(to - eye); r = np.cross(f, (0, 1, 0)); r /= np.linalg.norm(r); u = np.cross(r, f)
V = np.array([[*r, -r @ eye], [*u, -u @ eye], [*-f, f @ eye], [0, 0, 0, 1]])
near, far, t = .1, 500., 1 / math.tan(math.radians(o.fov) / 2)
P = np.array([[t * H_ / W_, 0, 0, 0], [0, t, 0, 0], [0, 0, far / (near - far), near * far / (near - far)], [0, 0, -1, 0]])
data = json.loads((root / "rust/assets/close-facade-data-v1.json").read_text(encoding="utf8"))
tables = sum((data[k] for k in ("f_up", "f_door", "f_wall", "f_mod", "f_panel", "f_elevation", "f_street_width", "f_bay", "f_ground", "f_storey")), [])
m3 = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]
UNI = {"camera": buf([*(P @ V).T.ravel(), *eye, 1]), "frame": buf([0, 1e4, 0, 0, 0, 1, 1, 0]), "light": buf(light), "atmosphere": buf(atmosphere), "lamp_frame": buf([0] * 8), "tables": buf(tables + [0] * (544 - len(tables))),
       "relief_bank": device.create_buffer_with_data(data=np.resize(np.append(relief, np.zeros(16000 - len(relief), "u4")), 16000).tobytes(), usage="UNIFORM"),
       "transforms": buf([*P.T.ravel(), *V.T.ravel(), *[x * 100 for x in sun], 1, 0, 0, 0, 1, *np.eye(4).ravel(), *m3, *m3])}


def pipeline(code, entry):
    module = device.create_shader_module(code=code)
    groups = {}
    for g, b, k, n, t in re.findall(r"@group\((\d)\)\s*@binding\((\d+)\)\s*var(<uniform>)?\s*(\w+)\s*:\s*([^;]+);", code):
        groups.setdefault(int(g), {})[int(b)] = (n, "uniform" if k else t)
    layouts, binds = [], []
    for g in range(4):
        e, r = [], []
        for b, (n, t) in sorted(groups.get(g, {}).items()):
            v = {"binding": b, "visibility": "VERTEX|FRAGMENT"}
            if t == "uniform":
                v["buffer"] = {"type": "uniform"}; res = {"buffer": UNI[n]}
            elif t == "sampler":
                v["sampler"] = {"type": "filtering"}; res = clamp if n in ("shop_sampler", "facade_sampler", "masonry_mask_sampler") else smooth
            else:
                many = "2d-array" if "array" in t else "2d"
                v["texture"] = {"sample_type": "float", "view_dimension": many}
                res = TEX.get(n, blank).create_view(dimension=many)
            e.append(v); r.append({"binding": b, "resource": res})
        layouts.append(device.create_bind_group_layout(entries=e))
        binds.append(device.create_bind_group(layout=layouts[-1], entries=r))
    return binds, device.create_render_pipeline(layout=device.create_pipeline_layout(bind_group_layouts=layouts), multisample={"count": 4},
        vertex={"module": module, "entry_point": "vs_main", "buffers": [{"array_stride": 72, "attributes": [{"format": f, "offset": q, "shader_location": l} for f, q, l in
            (("float32x3", 0, 0), ("float32x3", 12, 4), ("float32x3", 24, 3), ("float32x4", 36, 1), ("float32x4", 52, 2), ("float32", 68, 5))]}]},
        primitive={"topology": "triangle-list", "cull_mode": "back"}, depth_stencil={"format": "depth32float", "depth_write_enabled": True, "depth_compare": "less-equal"},
        fragment={"module": module, "entry_point": entry, "targets": [{"format": "rgba16float"}]})


colour = device.create_texture(size=(W_, H_, 1), format="rgba16float", sample_count=4, usage="RENDER_ATTACHMENT")
flat = device.create_texture(size=(W_, H_, 1), format="rgba16float", usage="RENDER_ATTACHMENT|COPY_SRC")
depth = device.create_texture(size=(W_, H_, 1), format="depth32float", sample_count=4, usage="RENDER_ATTACHMENT")
if o.only:
    away = np.hypot(*(walls[:, [0, 2]].reshape(-1, 3, 2).mean(1) - to[[0, 2]]).T)
    keep = np.repeat(away < o.only, 3)
    walls, kind = walls[keep], kind[keep]
draws = []
for kinds, (code, entry) in families.items():
    v = walls[np.isin(kind, kinds)]
    if 2 in kinds:
        v = np.concatenate([v, floor])
    if len(v):
        draws.append((*pipeline(code, entry), device.create_buffer_with_data(data=v.astype("<f4").tobytes(), usage="VERTEX"), len(v), entry))


def draw():
    e = device.create_command_encoder()
    p = e.begin_render_pass(color_attachments=[{"view": colour.create_view(), "resolve_target": flat.create_view(), "clear_value": [*dome["horizon"], 1], "load_op": "clear", "store_op": "store"}],
        depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"})
    for binds, pipe, verts, count, entry in draws:
        p.set_pipeline(pipe)
        for g, b in enumerate(binds):
            p.set_bind_group(g, b)
        p.set_vertex_buffer(0, verts)
        p.draw(count)
    p.end()
    return e


device.queue.submit([draw().finish()])
raw = np.frombuffer(device.queue.read_texture({"texture": flat}, {"bytes_per_row": W_ * 8}, (W_, H_, 1)), "<f2").reshape(H_, W_, 4)[..., :3].astype("f4")
x = np.nan_to_num(raw) * s["exposure"]
x = np.clip((x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14), 0, 1)
Image.fromarray((255 * np.where(x <= .0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - .055)).astype("u1")).save(o.out)
bad = ~np.isfinite(raw) | (np.abs(raw) > 1000)
print(o.out, len(walls) // 3, "triangles,", int(bad.sum()), "invalid")
if o.time:
    took = []
    for _ in range(6):
        t0 = time.perf_counter()
        for _ in range(o.time):
            device.queue.submit([draw().finish()])
        device.queue.read_texture({"texture": flat}, {"bytes_per_row": W_ * 8}, (W_, 1, 1))
        took.append((time.perf_counter() - t0) * 1000 / o.time)
    print("milliseconds a picture:", " ".join(f"{t:.2f}" for t in sorted(took)))
if bad.any():
    raise SystemExit("values that aren't finite or are above 1000")
