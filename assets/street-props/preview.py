"""Picture the street props with the game's own shader, sheets and mesh bank, without the game.

  uv run --with wgpu --with numpy --with pillow python assets/street-props/preview.py OUT.png \
      Citylight,LampPanel@2.4 [--night] [--from 2.2,1.6,4] [--at 0,1.4,0] [--fov 45] [--far] [--turn 20] [--design 3]

Models stand 2 m apart, or at the offset after @. Light is what a June day at 13 h and
22 h gives; there are no cast shadows, lamps or neighbours.
"""
import argparse, json, math, re, time
from pathlib import Path
import numpy as np
import wgpu
from PIL import Image

root = Path(__file__).resolve().parents[2]
a = argparse.ArgumentParser()
a.add_argument("out"), a.add_argument("models", help="Name@x, Name@x:y:z, Name@x:y:z:turn or Name@x:y:z:turn:design, comma separated")
a.add_argument("--night", action="store_true"), a.add_argument("--far", action="store_true"), a.add_argument("--middle", action="store_true")
a.add_argument("--from", dest="eye", default="1.6,1.65,4.2"), a.add_argument("--at", default="")
a.add_argument("--fov", type=float, default=45), a.add_argument("--turn", type=float, default=0), a.add_argument("--design", type=int, default=3)
a.add_argument("--origin", default="-4150,0,-2500", help="where in the city, for the precision of its coordinates")
a.add_argument("--scene", help="a real place written by the test write_yards of sop-world, round the origin; it goes with '' for the models")
a.add_argument("--draft", help="a folder written by build.py --draft, in place of the game's bank")
o = a.parse_args()


def busy():
    """A benchmark has the machine to itself (scripts/game-lock.mjs)."""
    for p in (Path.home() / ".cache/streets-of-prague/running").glob("*.json"):
        try:
            e = json.loads(p.read_text())
        except (OSError, ValueError):
            continue
        if e.get("kind") == "bench" and e.get("status") == "running":
            return True


while busy():
    time.sleep(1)

src = root / "rust/crates/sop-render/src"
def asset(name, folder=root / "rust/assets"):
    """The draft's own copy, if it has one."""
    return Path(o.draft, name) if o.draft and Path(o.draft, name).exists() else folder / name


read = lambda p: p.read_text(encoding="utf8")
# In place of the lamp map: a street lamp's warm pool, and what the lit units throw.
lamp = """fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{
 let d=length((w.xz-vec2(%f,%f))/vec2(2.6,3.4));let own=max(1.-d*d,0.);
 return %f*(vec3(.16,.115,.07)+vec3(.34,.33,.31)*own*own);}""" % (*[float(v) for v in o.origin.split(",")][::2], float(o.night))
code = "\n".join([lamp, "fn source_sun_visibility(world:vec3<f32>,normal:vec3<f32>)->f32{return 1.;}", read(root / "rust/shaders/eye_relative.wgsl"), read(root / "rust/shaders/material_closure.wgsl"), read(root / "rust/shaders/light_models.wgsl"),
                  read(src / "furniture_bins/bins.wgsl"), read(asset("props.wgsl", src / "furniture_bins")), "fn bins_fog(c:vec4<f32>,depth:f32)->vec4<f32>{return c;}"])
device = wgpu.gpu.request_adapter_sync(power_preference="high-performance").request_device_sync()
module = device.create_shader_module(code=code)

rs = read(Path(o.draft or root / "rust/crates/sop-world/src/native_bins/street_props") / "models.rs")
names = re.search(r"ALL: \[Self; \d+\] = \[(.*?)\]", rs).group(1).replace("Self::", "").split(", ")
ranges = [[[int(v) for v in m[k:k + 2]] for k in (0, 2, 4)] for m in re.findall(r"ranges: \[\[(\d+), (\d+)\], \[(\d+), (\d+)\], \[(\d+), (\d+)\]\]", rs)]
bank = (Path(o.draft or root / "rust/assets") / "street-props.bin").read_bytes()
split = 20 * int(re.search(r"VERTICES: usize = (\d+)", rs).group(1))
corner = np.dtype([("at", "<i2", 4), ("up", "i1", 4), ("paint", "u1", 4), ("t", "<i2", 2)])
bank = np.frombuffer(bank[:split], corner)[np.frombuffer(bank[split:], "<u4")]

ground = np.zeros(6, corner)  # 30 m of dry earth
for v, (x, z) in zip(ground, ((-30, 12), (30, 12), (30, -30), (-30, 12), (30, -30), (-30, -30))):
    v["at"], v["up"], v["paint"], v["t"] = (round(x / 30 * 32767), 0, round(z / 30 * 32767), round(30 / 32 * 32767)), (0, 127, 0, 0), (125, 121, 114, 128 + 4), (0, 29490)
scene = np.zeros(0, corner)
if o.scene:
    raw = np.fromfile(o.scene, "<f4")
    n, reach = int(raw[0]), 96
    v, placed = raw[1:1 + 9 * n].reshape(-1, 9), raw[1 + 9 * n:].reshape(-1, 18)
    scene = np.zeros(n, corner)
    scene["at"][:, :3], scene["at"][:, 3] = np.round(v[:, :3] / reach * 32767), 32767
    scene["up"][:, :3], scene["paint"][:, :3] = np.round(v[:, 3:6] * 127), np.round(np.sqrt(np.clip(v[:, 6:9], 0, 1)) * 255)
    scene["paint"][:, 3], scene["t"][:, 1] = 128 + 4, 29490
data = np.concatenate([bank, ground, scene])
vertices = device.create_buffer_with_data(data=data.tobytes(), usage="VERTEX")

base = np.array([float(v) for v in o.origin.split(",")])
draws, poses = [], []


def pose(offset, turn, edition):
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    m = np.array([[c, 0, -s, edition], [0, 1, 0, 0], [s, 0, c, 0], [*(base + offset), 1]], "<f4")
    poses.append(m)


for i, entry in enumerate(o.models.split(",") if o.models else []):
    name, _, at = entry.partition("@")
    level = ranges[names.index(name)]
    start, count = level[2] if o.far else level[1] if o.middle and level[1][1] else level[0]
    at = [float(v) for v in at.split(":")] if at else [2.0 * i]
    x, y, z, turn, design = at + [0, 0, 0, o.design + 5 * i][len(at) - 1:]
    pose((x, y, z), o.turn + turn, design)
    draws.append((start, count))
if o.scene:
    for p in placed:
        m = p[2:].reshape(4, 4).copy()
        m[0, 3], m[3, :3] = p[1], m[3, :3] + base
        poses.append(m)
        level = ranges[int(p[0])]
        draws.append(level[2 if np.linalg.norm(p[14:17] - [float(q) for q in o.eye.split(",")]) > 20 else 0])
    pose((0, 0, 0), 0, 0)
    poses[-1][:3, :3] *= 3  # a piece reaches 32 m at most, this one 96
    draws.append((len(bank) + 6, len(scene)))
else:
    pose((0, 0, 0), 0, 0)
    draws.append((len(bank), 6))
poses = np.array(poses)

W, H = 1600, 1000
eye = np.array([float(v) for v in o.eye.split(",")])
at = np.array([float(v) for v in o.at.split(",")]) if o.at else np.array([poses[:-1, 3, 0].mean() - base[0], 1.35, 0])
f = (at - eye) / np.linalg.norm(at - eye)
r = np.cross(f, (0, 1, 0))
r /= np.linalg.norm(r)
u = np.cross(r, f)
E = base + eye
view = np.array([[*r, -r @ E], [*u, -u @ E], [*-f, f @ E], [0, 0, 0, 1]])
near, far, t = 0.2, 6000.0, 1 / math.tan(math.radians(o.fov) / 2)
proj = np.array([[t * H / W, 0, 0, 0], [0, t, 0, 0], [0, 0, far / (near - far), near * far / (near - far)], [0, 0, -1, 0]])
camera = np.concatenate([(proj @ view).T.astype("<f4").ravel(), [*E, 1]]).astype("<f4")
if o.night:
    sun, radiance, sky, low, exposure = (-0.308, 0.766, 0.564), (0.0496, 0.0689, 0.124), (0.071, 0.0843, 0.192), (0.0228, 0.0166, 0.0297), 1.032
else:
    sun, radiance, sky, low, exposure = (0.45, 0.72, 0.53), (3.9, 2.996, 2.056), (0.677, 0.815, 1.193), (0.311, 0.258, 0.162), 0.842
light = np.array([*sun, 0, *radiance, 0, *sky, 0, *low, 0, *sky, 0, *low, 0, 0, 0, 0, 1, 0, 0, 0, 0], "<f4")
options = np.array([1, 1, float(o.night), 0], "<f4")

buf = lambda d, usage: device.create_buffer_with_data(data=d.tobytes(), usage=usage)


def texture(pixels, fmt, mips=True):
    levels = [pixels]
    while mips and not any(v % 2 for v in levels[-1].shape[:2]):
        p = levels[-1].astype("f4")
        if fmt.endswith("srgb"):
            p = np.where(p / 255 <= 0.04045, p / 255 / 12.92, ((p / 255 + 0.055) / 1.055) ** 2.4)
        p = (p[::2, ::2] + p[1::2, ::2] + p[::2, 1::2] + p[1::2, 1::2]) / 4
        if fmt.endswith("srgb"):
            p = 255 * np.where(p <= 0.0031308, p * 12.92, 1.055 * p ** (1 / 2.4) - 0.055)
        levels.append(np.clip(p + 0.5, 0, 255).astype("u1") if pixels.dtype == np.uint8 else p.astype("f4"))
    h, w = pixels.shape[:2]
    x = device.create_texture(size=(w, h, 1), format=fmt, mip_level_count=len(levels), usage="TEXTURE_BINDING|COPY_DST")
    for k, p in enumerate(levels):
        device.queue.write_texture({"texture": x, "mip_level": k}, np.ascontiguousarray(p), {"bytes_per_row": p.shape[1] * p.shape[2] * p.itemsize}, (p.shape[1], p.shape[0], 1))
    return x.create_view()


picture = lambda p, fmt="rgba8unorm-srgb": texture(np.asarray(Image.open(p).convert("RGBA")), fmt)
n = 64  # Karis' fit of the split-sum table
nv, rough = np.meshgrid((np.arange(n) + 0.5) / n, (np.arange(n) + 0.5) / n)  # x roughness, y n.v below
rough, nv = nv, rough
q = [rough * a + b for a, b in ((-1, 1), (-0.0275, 0.0425), (-0.572, 1.04), (0.022, -0.04))]
a004 = np.minimum(q[0] ** 2, 2 ** (-9.28 * nv)) * q[0] + q[1]
dfg = np.stack([-1.04 * a004 + q[2], 1.04 * a004 + q[3], 0 * nv, 0 * nv + 1], -1)
dfg = texture((np.clip(dfg, 0, 1) * 255).astype("u1"), "rgba8unorm", False)
white = texture(np.zeros((4, 4, 4), "u1"), "rgba8unorm", False)
smooth = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", address_mode_u="repeat", address_mode_v="repeat", max_anisotropy=8)
stage = lambda entry, glass: device.create_render_pipeline(layout="auto", multisample={"count": 4},
    vertex={"module": module, "entry_point": "vs_prop", "buffers": [{"array_stride": 20, "attributes": [
        {"format": "snorm16x4", "offset": 0, "shader_location": 0}, {"format": "snorm8x4", "offset": 8, "shader_location": 1},
        {"format": "unorm8x4", "offset": 12, "shader_location": 2}, {"format": "snorm16x2", "offset": 16, "shader_location": 3}]}]},
    primitive={"topology": "triangle-list", "cull_mode": "none" if glass else "back"}, depth_stencil={"format": "depth32float", "depth_write_enabled": not glass, "depth_compare": "less-equal"},
    fragment={"module": module, "entry_point": entry, "targets": [{"format": "rgba16float", **({"blend": {k: {"src_factor": "one", "dst_factor": "one-minus-src-alpha", "operation": "add"} for k in ("color", "alpha")}} if glass else {})}]})
pipelines = [stage("fs_prop", False), stage("fs_pane", True)]
views = [
    {0: {"buffer": buf(camera, "UNIFORM")}},
    {0: {"buffer": buf(poses, "STORAGE")}, 1: {"buffer": buf(options, "UNIFORM")}},
    {0: picture(root / "rust/assets/street-ads-a.webp"), 1: smooth, 2: picture(root / "rust/assets/street-ads-b.webp"),
     3: picture(asset("street-materials-a.webp"), "rgba8unorm"), 4: picture(asset("street-materials-b.webp"), "rgba8unorm"), 5: smooth},
    {0: {"buffer": buf(light, "UNIFORM")}, 1: dfg, 2: smooth, 3: white, 4: smooth},
]
colour = device.create_texture(size=(W, H, 1), format="rgba16float", sample_count=4, usage="RENDER_ATTACHMENT")
flat = device.create_texture(size=(W, H, 1), format="rgba16float", usage="RENDER_ATTACHMENT|COPY_SRC")
depth = device.create_texture(size=(W, H, 1), format="depth32float", sample_count=4, usage="RENDER_ATTACHMENT")
encoder = device.create_command_encoder()
back = [0.02, 0.022, 0.035, 1] if o.night else [0.55, 0.53, 0.48, 1]
p = encoder.begin_render_pass(color_attachments=[{"view": colour.create_view(), "resolve_target": flat.create_view(), "clear_value": back, "load_op": "clear", "store_op": "store"}],
    depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"})
p.set_vertex_buffer(0, vertices)
GLASS = {"ShelterGlass", "ShelterGlassTagged", "ShelterGlassMarked", "ShelterGlassPapered", "ShelterRoofGlass", "ShelterRoofLeaves", "GreenhouseGlass", "PoolWater"}  # as `pane` in props.rs
kinds = [entry.partition("@")[0] in GLASS for entry in (o.models.split(",") if o.models else [])] + [False] * len(poses)
# What the glass doesn't read is not in its automatic layout.
UNUSED = {(1, 2, 0), (1, 2, 3), (1, 2, 4), (1, 2, 5), (1, 3, 1), (1, 3, 2)}
for k, pipeline in enumerate(pipelines):
    if k and not any(kinds):
        break
    p.set_pipeline(pipeline)
    for g, entries in enumerate(views):
        layout = pipeline.get_bind_group_layout(g)
        p.set_bind_group(g, device.create_bind_group(layout=layout, entries=[{"binding": n, "resource": v} for n, v in entries.items() if (k, g, n) not in UNUSED]))
    for i, (start, count) in enumerate(draws):
        if kinds[i] == bool(k):
            p.draw(count, 1, start, i)
p.end()
device.queue.submit([encoder.finish()])
raw = np.frombuffer(device.queue.read_texture({"texture": flat}, {"bytes_per_row": W * 8}, (W, H, 1)), "<f2").reshape(H, W, 4)[..., :3].astype("f4")
bad = ~np.isfinite(raw).all(-1)
print(f"{int(bad.sum())} invalid pixels")
x = np.nan_to_num(raw) * exposure
x = np.clip((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0, 1)
Image.fromarray((255 * np.where(x <= 0.0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - 0.055)).astype("u1")).save(o.out)
