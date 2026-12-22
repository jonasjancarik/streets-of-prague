"""Picture a tram with the game's own tram shader and models, without the game.

  uv run --with wgpu --with numpy --with pillow python assets/trams/preview.py OUT.png front,side,roof \
      [--kind T3] [--old] [--far] [--night] [--wet 1] [--snow 1] [--open 0.6] [--bank .codex-attachments/native-beta-1fc762a18d6a/tram-services-v2.bin]

Views are named below, or --from=x,y,z --at=x,y,z --fov 45 in the tram's own metres
(x forward, y up, z to the door side). --old shows the model in the shared bank, which is
what the game drew before t3.mjs. The light is a June day at 13 h, or night with one lamp:
no clouds, fog, neighbours or lamp map; the sun's shadow is a plain one. The game decides.
"""
import argparse, gzip, json, math, re, struct, time
from pathlib import Path
import numpy as np
import wgpu
from PIL import Image

root = Path(__file__).resolve().parents[2]
VIEWS = {  # eye, target, field of view
    "front": ((13.0, 1.65, 4.4), (6.0, 1.75, 0), 42), "nose": ((9.2, 1.6, 2.3), (6.5, 1.5, 0.2), 50), "side": ((1.0, 1.7, 10.5), (1.0, 1.75, 0), 60),
    "door": ((3.2, 1.6, 4.4), (4.4, 1.45, 1.2), 48), "bogie": ((2.0, 0.95, 4.0), (3.3, 0.6, 1.1), 46), "roof": ((10.5, 8.2, 7.5), (2.4, 3.0, 0), 42),
    "panto": ((7.0, 5.0, 3.4), (3.1, 4.0, 0), 46), "rear": ((-11.8, 1.8, 4.6), (-6.0, 1.7, 0), 44), "left": ((-1.0, 1.7, -10.0), (0, 1.75, 0), 60),
    "third": ((-24, 5.2, 7), (-4, 2.0, 0), 45), "over": ((-7.5, 62, 0.01), (-7.5, 0, 0), 32), "half": ((5.0, 24, 16), (-3, 1.5, 0), 38), "roof1": ((3.6, 5.4, 3.4), (1.2, 3.1, 0), 50)}
a = argparse.ArgumentParser()
a.add_argument("out"), a.add_argument("views", nargs="?", default="front")
a.add_argument("--kind", default="T3"), a.add_argument("--open", type=float, default=0), a.add_argument("--wet", type=float, default=0), a.add_argument("--snow", type=float, default=0)
for flag in ("old", "far", "night"):
    a.add_argument("--" + flag, action="store_true")
a.add_argument("--from", dest="eye"), a.add_argument("--at"), a.add_argument("--fov", type=float, default=45)
a.add_argument("--bank", default=str(root.parents[2] / ".codex-attachments/native-beta-1fc762a18d6a/tram-services-v2.bin"))
a.add_argument("--origin", default="-4150,0,-2500", help="where in the city, for the precision of its coordinates")
o = a.parse_args()
while any(json.loads(p.read_text()).get("kind") == "bench" and json.loads(p.read_text()).get("status") == "running" for p in (Path.home() / ".cache/streets-of-prague/running").glob("*.json")):
    time.sleep(1)  # a benchmark has the machine to itself

src, read = root / "rust/crates/sop-render/src", lambda p: p.read_text(encoding="utf8")
# The street's mirror is a Rust format string: fill it in as wgsl() does.
frame = read(src / "car_environment/frame.rs")
values = {k: v for k, v in re.findall(r"pub const (\w+): f32 = ([\d.]+);", frame)}
for name, pair in re.findall(r"pub const (\w+): \[f32; 2\] = \[([^\]]+)\];", frame):
    values |= {f"{name}{i}": v.strip() for i, v in enumerate(pair.split(","))}
mirror = re.search(r'format!\(\s*r#"\n(struct CarEnvironment.*?)"#', frame, re.S).group(1)
mirror = mirror.replace("{{", "\0").replace("}}", "\1").replace("{MIRROR}", read(root / "rust/shaders/street_mirror.wgsl"))
mirror = re.sub(r"\{kinds:\?\}", "7.", mirror)
mirror = re.sub(r"\{(\w+):\?\}", lambda m: values[m[1]] if "." in values[m[1]] else values[m[1]] + ".", mirror).replace("\0", "{").replace("\1", "}")
code = "\n".join(["""
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};@group(0) @binding(0) var<uniform> camera:Camera;
struct Light{sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,shadow:mat4x4<f32>};
@group(3) @binding(0) var<uniform> light:Light;@group(3) @binding(1) var clouds:texture_2d<f32>;@group(3) @binding(2) var cloud_sampler:sampler;
@group(3) @binding(3) var sun_map:texture_depth_2d;@group(3) @binding(4) var sun_sampler:sampler_comparison;
struct LampFrame{control:vec4<f32>};@group(3) @binding(5) var<uniform> lamp_frame:LampFrame;
fn source_apply_fog(c:vec4<f32>,depth:f32)->vec4<f32>{return c;}
struct VehicleLight{diffuse:vec3<f32>,lamps:vec3<f32>,direct:f32};
fn vehicle_light(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>,receiver:bool,lamp_lit:bool)->VehicleLight{
 let q=light.shadow*vec4(w-camera.eye.xyz+n*.02,1.);var direct=0.;
 for(var i=-1;i<2;i++){for(var j=-1;j<2;j++){direct+=textureSampleCompareLevel(sun_map,sun_sampler,q.xy*vec2(.5,-.5)+.5+vec2(f32(i),f32(j))/4096.,q.z-.0008)/9.;}}
 let away=vec3(%s,5.5,%s)-w;let d=length(away);
 let lamps=lamp_frame.control.y*vec3(1.,.72,.42)*(9.*max(dot(n,away/d),0.)/(1.+d*d)+.02);
 return VehicleLight(base_lambert(c,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),direct,1.)+c*lamps,lamps,direct);}
""" % tuple(str(float(v) + d) for v, d in zip(o.origin.split(",")[::2], (9.0, 5.0))),
    "var<private> car_pane:bool=false;var<private> car_soil:f32=0.;", read(root / "rust/shaders/material_closure.wgsl"),
    read(root / "rust/shaders/light_models.wgsl"), read(root / "rust/shaders/eye_relative.wgsl"), mirror, read(src / "tram_service.wgsl"),
    "@fragment fn fs_ground(i:TramOutput)->@location(0) vec4<f32>{let g=tram_noise(i.local.xz*9.)*.3+tram_noise(i.local.xz*1.1)*.4;return vec4(vehicle_light(vec3(.115,.112,.105)*(.65+g),vec3(0.,1.,0.),i.world,true,true).diffuse,1.);}"])

device = wgpu.gpu.request_adapter_sync(power_preference="high-performance").request_device_sync(required_limits={"max-inter-stage-shader-variables": 16})
module = device.create_shader_module(code=code)
bank = Path(o.bank).read_bytes()
n = struct.unpack_from("<I", bank, 12)[0]
meta, payload = json.loads(bank[64:64 + n]), bank[64 + n:]
rows = np.frombuffer(payload, "<f4", struct.unpack_from("<I", bank, 16)[0] * 15).reshape(-1, 15)
kind = next(k for k in meta["kinds"] if k["name"] == o.kind)
pieces, draws = [], []  # (car, surface, layer, transparent)


def add(part, car, surface, layer=0):
    draws.append((sum(map(len, pieces)), len(part), car, surface, layer)), pieces.append(part)


label = meta["labels"][8]
board = label["classic" if o.kind == "T3" else "modern"][1]
new = None
if o.kind == "T3" and not o.old:
    raw = gzip.decompress((root / "rust/assets/tram-t3-v1.bin.gz").read_bytes())
    counts, new, at = struct.unpack_from("<7I", raw, 8), {}, 0
    data = np.frombuffer(raw, "<f4", offset=64).reshape(-1, 15)
    for name, count in zip(("compact", "body", "glass", "front", "side", "numbers", "back"), counts):
        new[name], at = data[at:at + count], at + count
for k, s in enumerate(kind["sections"]):
    old = lambda i: rows[meta["draws"][i]["first"]:][:meta["draws"][i]["count"]]
    if o.far:
        add(new["compact"] if new else old(s["compact"]), k, 0)
        continue
    add(new["body"] if new else old(s["body"]), k, 1)
    boards = [new[b] for b in (("front", "side") if k == 0 else ("front", "back", "side"))] if new else [old(d) for d in s["displays"]]
    for part in boards:
        add(part, k, 3, board)
    if s["numbers"] is not None:
        add(new["numbers"] if new else old(s["numbers"]), k, 4, meta["fleet"])
    add(new["glass"] if new else old(s["glass"]), k, 2)
flat = np.zeros((6, 15), "<f4")
flat[:, [0, 2]] = [(-90, 90), (90, 90), (90, -90), (-90, 90), (90, -90), (-90, -90)]
flat[:, 4], flat[:, 1] = 1, -0.005
add(flat, 0, 0)
vertices = device.create_buffer_with_data(data=np.concatenate(pieces).tobytes(), usage="VERTEX")
base = np.array([float(v) for v in o.origin.split(",")])
poses = np.zeros((len(draws), 24), "<f4")
for row, (_, _, car, surface, layer) in zip(poses, draws):
    s = kind["sections"][car]
    first = kind["sections"][0]
    row[[0, 5, 10, 15]] = 1
    row[12:15] = base + (first["length"] / 2 - s["front"] - s["length"] / 2, 0, 0)
    row[16:19], row[20] = (o.open, surface, layer), 8561
W, H = 1600, 1000
if o.night:
    sun, radiance, sky, low, exposure, glow = (-0.308, 0.766, 0.564), (0.0496, 0.0689, 0.124), (0.071, 0.0843, 0.192), (0.0228, 0.0166, 0.0297), 1.032, 1.0
else:
    sun, radiance, sky, low, exposure, glow = (0.45, 0.72, 0.53), (3.9, 2.996, 2.056), (0.677, 0.815, 1.193), (0.311, 0.258, 0.162), 0.842, 0.0
buf = lambda d, usage: device.create_buffer_with_data(data=np.asarray(d).astype("<f4").tobytes(), usage=usage)


def look(eye, target, up=(0, 1, 0)):
    f = np.subtract(target, eye) / np.linalg.norm(np.subtract(target, eye))
    r = np.cross(f, up)
    r /= np.linalg.norm(r)
    u = np.cross(r, f)
    return np.array([[*r, -r @ eye], [*u, -u @ eye], [*-f, f @ eye], [0, 0, 0, 1]])


def picture(levels, fmt, layers=1):
    h, w = levels[0].shape[-3:-1]
    x = device.create_texture(size=(w, h, layers), format=fmt, mip_level_count=len(levels), usage="TEXTURE_BINDING|COPY_DST")
    for k, p in enumerate(levels):
        p = p.reshape(layers, *p.shape[-3:])
        device.queue.write_texture({"texture": x, "mip_level": k}, np.ascontiguousarray(p), {"bytes_per_row": p.shape[2] * 4, "rows_per_image": p.shape[1]}, (p.shape[2], p.shape[1], layers))
    return x


sheets = np.zeros((len(meta["textures"]), 72, 448, 4), "u1")
for k, t in enumerate(meta["textures"]):
    px = np.frombuffer(payload, "u1", t["bytes"], t["offset"]).reshape(t["height"], t["width"], 4)
    sheets[k] = np.pad(px, ((0, 72 - t["height"]), (0, 448 - t["width"]), (0, 0)), "edge")
labels = picture([sheets], "rgba8unorm-srgb", len(sheets)).create_view(dimension="2d-array")
strip = Image.open(root / "public/reflections.webp").convert("RGBA")
strips = [np.asarray(strip.resize((max(1, strip.width >> k), max(1, strip.height >> k)), Image.BOX)) for k in range(7)]
strips = picture(strips, "rgba8unorm-srgb").create_view()
none = picture([np.zeros((4, 4, 4), "u1")], "rgba8unorm").create_view()
wrap = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", address_mode_u="repeat", max_anisotropy=8)
clamp = device.create_sampler(mag_filter="linear", min_filter="linear")
compare = device.create_sampler(compare="less-equal", mag_filter="linear", min_filter="linear")
layout = [{"array_stride": 60, "attributes": [{"format": f"float32x{w}" if w > 1 else "float32", "offset": 4 * at, "shader_location": k} for k, (w, at) in enumerate(((3, 0), (3, 3), (3, 6), (3, 9), (1, 12), (2, 13)))]}]
V, F, B = wgpu.ShaderStage.VERTEX, wgpu.ShaderStage.FRAGMENT, wgpu.ShaderStage.VERTEX | wgpu.ShaderStage.FRAGMENT
tex = lambda b, **k: {"binding": b, "visibility": F, "texture": {"sample_type": "float", "view_dimension": "2d", **k}}
groups = [device.create_bind_group_layout(entries=e) for e in (
    [{"binding": 0, "visibility": B, "buffer": {"type": "uniform"}}],
    [{"binding": 0, "visibility": V, "buffer": {"type": "read-only-storage"}}, tex(1, view_dimension="2d-array"), {"binding": 2, "visibility": F, "sampler": {"type": "filtering"}}],
    [{"binding": 8, "visibility": F, "buffer": {"type": "uniform"}}, tex(9), {"binding": 10, "visibility": F, "sampler": {"type": "filtering"}}],
    [{"binding": 0, "visibility": F, "buffer": {"type": "uniform"}}, tex(1), {"binding": 2, "visibility": F, "sampler": {"type": "filtering"}}, tex(3, sample_type="depth"),
     {"binding": 4, "visibility": F, "sampler": {"type": "comparison"}}, {"binding": 5, "visibility": F, "buffer": {"type": "uniform"}}])]
plan = device.create_pipeline_layout(bind_group_layouts=groups)
short = device.create_pipeline_layout(bind_group_layouts=groups[:2])


def pipeline(entry, cull="back", glass=False, bias=0):
    blend = {"color": {"src_factor": "src-alpha", "dst_factor": "one-minus-src-alpha", "operation": "add"}, "alpha": {"src_factor": "one", "dst_factor": "one-minus-src-alpha", "operation": "add"}}
    return device.create_render_pipeline(layout=plan, multisample={"count": 4}, vertex={"module": module, "entry_point": "vs_tram", "buffers": layout}, primitive={"topology": "triangle-list", "cull_mode": cull},
        depth_stencil={"format": "depth32float", "depth_write_enabled": not glass, "depth_compare": "less-equal", "depth_bias_slope_scale": bias},
        fragment={"module": module, "entry_point": entry, "targets": [{"format": "rgba16float", **({"blend": blend} if glass else {})}]})


solid, pane, fleet, floor = pipeline("fs_tram"), pipeline("fs_tram", "none", True), pipeline("fs_tram", bias=-1), pipeline("fs_ground", "none")
caster = device.create_render_pipeline(layout=short, vertex={"module": module, "entry_point": "vs_tram", "buffers": layout}, primitive={"topology": "triangle-list", "cull_mode": "none"},
    depth_stencil={"format": "depth32float", "depth_write_enabled": True, "depth_compare": "less-equal"})
pose_buffer = device.create_buffer_with_data(data=poses.tobytes(), usage="STORAGE")
frames = []
for name in ["own"] if o.eye else o.views.split(","):
    eye, target, fov = (*(tuple(float(v) for v in q.split(",")) for q in (o.eye, o.at)), o.fov) if o.eye else VIEWS[name]
    E = base + eye
    t, near, far = 1 / math.tan(math.radians(fov) / 2), 0.1, 6000.0
    proj = np.array([[t * H / W, 0, 0, 0], [0, t, 0, 0], [0, 0, far / (near - far), near * far / (near - far)], [0, 0, -1, 0]])
    camera = np.concatenate([(proj @ look(E, base + target)).T.ravel(), [*E, 1]])
    centre, reach = np.array([-7.5, 2, 0]) - eye, 17.0  # round the tram, measured from the eye
    cast = np.diag([1 / reach, 1 / reach, -1 / 80, 1]) @ look(centre + np.array(sun) * 40, centre)
    onto = cast @ np.block([[np.eye(3), -E[:, None]], [np.zeros((1, 3)), np.ones((1, 1))]])
    light = np.concatenate([[*sun, 0], [*radiance, 0], [*sky, 0], [*low, 0], [*sky, 0], [*low, 0], [0, 0, 0, 0], cast.T.ravel()])
    size = lambda f, w, h, use, s=1: device.create_texture(size=(w, h, 1), format=f, sample_count=s, usage=use)
    sun_map = size("depth32float", 4096, 4096, "RENDER_ATTACHMENT|TEXTURE_BINDING")
    colour, flat_out, depth = size("rgba16float", W, H, "RENDER_ATTACHMENT", 4), size("rgba16float", W, H, "RENDER_ATTACHMENT|COPY_SRC"), size("depth32float", W, H, "RENDER_ATTACHMENT", 4)
    bind = lambda g, e: device.create_bind_group(layout=groups[g], entries=[{"binding": k, "resource": v} for k, v in e.items()])
    whole = lambda b: {"buffer": b}
    own = bind(1, {0: whole(pose_buffer), 1: labels, 2: clamp})
    env = bind(2, {8: whole(buf([1, float(name not in ("over", "half")), o.wet, o.snow], "UNIFORM")), 9: strips, 10: wrap})
    lit = bind(3, {0: whole(buf(light, "UNIFORM")), 1: none, 2: wrap, 3: sun_map.create_view(), 4: compare, 5: whole(buf([0, glow, 0, 0], "UNIFORM"))})
    encoder = device.create_command_encoder()
    p = encoder.begin_render_pass(color_attachments=[], depth_stencil_attachment={"view": sun_map.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"})
    p.set_pipeline(caster), p.set_bind_group(0, bind(0, {0: whole(buf(np.concatenate([onto.T.ravel(), [*E, 1]]), "UNIFORM"))})), p.set_bind_group(1, own), p.set_vertex_buffer(0, vertices)
    for i, (first, count, _, surface, _) in enumerate(draws[:-1]):
        if surface < 2:
            p.draw(count, 1, first, i)
    p.end()
    back = [0.02, 0.022, 0.035, 1] if o.night else [0.5, 0.47, 0.42, 1]
    p = encoder.begin_render_pass(color_attachments=[{"view": colour.create_view(), "resolve_target": flat_out.create_view(), "clear_value": back, "load_op": "clear", "store_op": "store"}],
        depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"})
    p.set_vertex_buffer(0, vertices)
    for g, b in enumerate((bind(0, {0: whole(buf(camera, "UNIFORM"))}), own, env, lit)):
        p.set_bind_group(g, b)
    p.set_pipeline(floor), p.draw(6, 1, draws[-1][0], len(draws) - 1)
    for glassy in (False, True):
        for i, (first, count, _, surface, _) in enumerate(draws[:-1]):
            if (surface == 2) == glassy:
                p.set_pipeline(pane if glassy else fleet if surface == 4 else solid), p.draw(count, 1, first, i)
    p.end()
    device.queue.submit([encoder.finish()])
    raw = np.frombuffer(device.queue.read_texture({"texture": flat_out}, {"bytes_per_row": W * 8}, (W, H, 1)), "<f2").reshape(H, W, 4)[..., :3].astype("f4")
    print(name, int((~np.isfinite(raw).all(-1)).sum()), "invalid pixels,", sum(d[1] for d in draws[:-1]) // 3, "triangles,", len(draws) - 1, "draws")
    x = np.nan_to_num(raw) * exposure
    x = np.clip((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0, 1)
    frames.append(Image.fromarray((255 * np.where(x <= 0.0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - 0.055)).astype("u1")))
if len(frames) > 1:  # one sheet, two across
    sheet = Image.new("RGB", (W, H // 2 * -(-len(frames) // 2)))
    for i, f in enumerate(frames):
        sheet.paste(f.resize((W // 2, H // 2), Image.LANCZOS), (i % 2 * W // 2, i // 2 * H // 2))
    frames = [sheet]
Path(o.out).parent.mkdir(parents=True, exist_ok=True)
frames[0].save(o.out, quality=92)
