"""Picture finished goods with the game's own light, without starting the game.

  uv run --with wgpu --with numpy --with pillow python assets/shop-goods/game_preview.py OUT.png \
      bakery:bakery-bread[@x] [more] [--where window|street] [--night] [--plain] [--level near|mid|far]
      [--from=0.2,0.75,0.9] [--at=0,0.12,-0.25] [--fov 45] [--turn 20] [--show all|base|normal|rough|metal]

Things stand at x metres along the front, on the sill or the pavement at y = 0. The street
light is that of furniture and street props (June, 13 h and 22 h, with no cast shadows). In a
window the game's own rust/shaders/shop_goods.wgsl is used on what the shopfront kit gives it:
pictures at half size and one brightness a corner, so tints are lost. --plain leaves out the
relief, and on the pavement the mirroring too. Tone curve as in the game's day.
"""
import argparse
import json
import math
import time
from pathlib import Path

import numpy as np
import wgpu
from PIL import Image

root = Path(__file__).resolve().parents[2]
a = argparse.ArgumentParser()
a.add_argument("out"), a.add_argument("groups", nargs="+", help="family:group[@x]")
a.add_argument("--where", default="window", choices=("window", "street")), a.add_argument("--night", action="store_true")
a.add_argument("--plain", action="store_true"), a.add_argument("--level", default="near", choices=("near", "mid", "far"))
a.add_argument("--from", dest="eye", default="0.25,0.90,0.62"), a.add_argument("--at", default="0,0.12,0.22")
a.add_argument("--fov", type=float, default=50), a.add_argument("--turn", type=float, default=0)
a.add_argument("--show", default="all", choices=("all", "base", "normal", "rough", "metal"))
a.add_argument("--shaders", type=Path, default=root / "rust/shaders", help="where shop_light.wgsl is, if not here yet")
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

KIND = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def load(family, name):
    """[(vertices x 16 floats, blended)] of one node: place, normal, tangent, uv, colour."""
    raw = (root / f"public/shop-goods/{family}.glb").read_bytes()
    size = int.from_bytes(raw[12:16], "little")
    doc, data = json.loads(raw[20:20 + size]), raw[28 + size:]

    def read(i):
        c = doc["accessors"][i]
        v = doc["bufferViews"][c["bufferView"]]
        t, n = np.dtype(KIND[c["componentType"]]), WIDE[c["type"]]
        start, step = v.get("byteOffset", 0) + c.get("byteOffset", 0), v.get("byteStride", t.itemsize * n)
        out = np.stack([np.frombuffer(data, t, c["count"], start + k * t.itemsize) if step == t.itemsize * n == t.itemsize else
                        np.ndarray((c["count"],), t, data, start + k * t.itemsize, (step,)) for k in range(n)], 1)
        return out / np.iinfo(t).max if c.get("normalized") else out
    names = [n.get("name") for n in doc["nodes"]]
    if name not in names:
        raise SystemExit(f"{family}.glb has {', '.join(n for n in names if '.' not in n)}")
    parts = []
    for p in doc["meshes"][doc["nodes"][names.index(name)]["mesh"]]["primitives"]:
        at = p["attributes"]
        n = doc["accessors"][at["POSITION"]]["count"]
        blank = lambda k, v: np.tile(np.array(v, "<f4"), (n, 1))[:, :k]
        cols = [read(at["POSITION"]), read(at["NORMAL"]) if "NORMAL" in at else blank(3, (0, 1, 0)), read(at["TANGENT"]) if "TANGENT" in at else blank(4, (1, 0, 0, 1)),
                read(at["TEXCOORD_0"]) if "TEXCOORD_0" in at else blank(2, (0, 0)), read(at["COLOR_0"]) if "COLOR_0" in at else blank(4, (1, 1, 1, 1))]
        if cols[4].shape[1] == 3:
            cols[4] = np.hstack([cols[4], np.ones((n, 1))])
        v = np.hstack(cols).astype("<f4")
        idx = read(p["indices"]).ravel().astype(int) if "indices" in p else np.arange(n)
        material = doc["materials"][p["material"]] if "material" in p else {}
        parts.append((v[idx], material.get("alphaMode") == "BLEND"))
    return parts


def quad(p, n, colour):
    t = (1, 0, 0, 1)
    return np.array([[*p[k], *n, *t, 0, 0, *colour, 1] for k in (0, 1, 2, 0, 2, 3)], "<f4")


draws = []  # vertices, texture set, blended, flat
for entry in o.groups:
    what, _, x = entry.partition("@")
    family, name = what.split(":")
    c, s = math.cos(math.radians(o.turn)), math.sin(math.radians(o.turn))
    m = np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]])
    for v, blend in load(family, name + {"near": "", "mid": ".mid", "far": ".far"}[o.level]):
        v = v.copy()
        for k in (0, 3, 6):
            v[:, k:k + 3] = v[:, k:k + 3] @ m
        v[:, 0] += float(x or 0)
        draws.append((v, family, blend, False))
if o.where == "window":
    room = [quad([(-1.2, 0, 0.52), (1.2, 0, 0.52), (1.2, 0, -0.02), (-1.2, 0, -0.02)], (0, 1, 0), (0.52, 0.50, 0.46)),
            quad([(-3, -0.6, -1.6), (3, -0.6, -1.6), (3, 2.2, -1.6), (-3, 2.2, -1.6)], (0, 0, 1), (0.30, 0.27, 0.23)),
            quad([(-1.2, -0.3, 0.52), (1.2, -0.3, 0.52), (1.2, 0, 0.52), (-1.2, 0, 0.52)], (0, 0, 1), (0.03, 0.07, 0.06))]
else:
    room = [quad([(-6, 0, 6), (6, 0, 6), (6, 0, -2.5), (-6, 0, -2.5)], (0, 1, 0), (0.24, 0.225, 0.20)),
            quad([(-6, 0, -1.2), (6, 0, -1.2), (6, 5, -1.2), (-6, 5, -1.2)], (0, 0, 1), (0.42, 0.37, 0.28))]
first = draws[0][1]
draws = [(np.concatenate(room), first, False, True)] + sorted(draws, key=lambda d: d[2])

shaders, inside = root / "rust/shaders", o.where == "window"
game = (shaders / "native_display.wgsl").read_text(encoding="utf8")
LIGHT, CAMERA = (game[game.index(f"struct {k} {{"):].split("};")[0] + "};" for k in ("Light", "Camera"))
parts = [shaders / "material_closure.wgsl", shaders / "light_models.wgsl", Path(__file__).parent / "goods.wgsl"]
parts += [o.shaders / "shop_light.wgsl", shaders / "shop_goods.wgsl"] if inside else []
code = "\n".join(["diagnostic(off, derivative_uniformity);", LIGHT, CAMERA, *(p.read_text(encoding="utf8") for p in parts), """
@group(0) @binding(0) var<uniform> camera:Camera;
@group(0) @binding(1) var<uniform> light:Light;
@group(0) @binding(2) var dfg:texture_2d<f32>;
@group(0) @binding(3) var smooth_sampler:sampler;
@group(0) @binding(4) var<uniform> how:vec4<f32>;
@group(0) @binding(5) var dfg_sampler:sampler;
@group(1) @binding(0) var base_map:texture_2d<f32>;
@group(1) @binding(1) var orm_map:texture_2d<f32>;
@group(1) @binding(2) var normal_map:texture_2d<f32>;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) n:vec3<f32>,@location(2) t:vec4<f32>,@location(3) uv:vec2<f32>,@location(4) c:vec4<f32>,@location(5) @interpolate(flat) flat_:u32};
@vertex fn vs(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) t:vec4<f32>,@location(3) uv:vec2<f32>,@location(4) c:vec4<f32>,@builtin(instance_index) i:u32)->Out{
 return Out(camera.view_projection*vec4(p,1.),p,n,t,uv,c,i);
}
fn surface_of(i:Out)->Goods{
 var g:Goods;let base=textureSample(base_map,smooth_sampler,i.uv).rgb;let orm=textureSample(orm_map,smooth_sampler,i.uv).rgb;let bump=textureSample(normal_map,smooth_sampler,i.uv).xyz*2.-1.;
 let n=normalize(i.n);g.n=n;g.gn=n;g.v=normalize(camera.eye.xyz-i.world);
 g.base=base*i.c.rgb;g.ao=orm.r;if(INSIDE){g.base=base;g.ao=dot(i.c.rgb,vec3(1./3.));}
 g.rough=orm.g;g.metal=orm.b;
 if(i.flat_==1u){g.base=i.c.rgb;g.ao=1.;g.rough=.75;g.metal=0.;return g;}
 if(how.y<.5){g.n=goods_normal(n,i.t,bump);}
if(INSIDE){return g;}
 let d=max(fwidth(n.x),max(fwidth(n.y),fwidth(n.z)));g.rough=min(g.rough+d*.5,1.);
 return g;
}
@fragment fn fs(i:Out)->@location(0) vec4<f32>{
 let g=surface_of(i);let nv=clamp(dot(g.n,g.v),0.,1.);let fab=textureSampleLevel(dfg,smooth_sampler,vec2(g.rough,nv),0.).rg;
 if(how.z==1.){return vec4(g.base,1.);}if(how.z==2.){return vec4(g.n*.5+.5,1.);}if(how.z==3.){return vec4(vec3(g.rough),1.);}if(how.z==4.){return vec4(vec3(g.metal),1.);}
 return vec4(OPAQUE,1.);
}
@fragment fn fs_glass(i:Out)->@location(0) vec4<f32>{
 if(how.z>0.){discard;}
 return CLEAR;
}""".replace("INSIDE", str(inside).lower())
    .replace("OPAQUE", "goods_lit(g.base,g.rough,g.metal,g.ao,g.n,GoodsAt(i.world,g.gn,vec3(0.,0.,1.),i.world.x,1.))" if inside else "pavement_lit(g,fab,how.y>.5)")
    .replace("CLEAR", "goods_clear(i.c,GoodsAt(i.world,normalize(i.n),vec3(0.,0.,1.),i.world.x,1.))" if inside else "pavement_clear(i.c,normalize(i.n),normalize(camera.eye.xyz-i.world),how.y>.5)")])

device = wgpu.gpu.request_adapter_sync(power_preference="high-performance").request_device_sync()
module = device.create_shader_module(code=code)
buf = lambda d, usage: device.create_buffer_with_data(data=d.tobytes(), usage=usage)
W, H = 1500, 1000
eye, at = (np.array([float(v) for v in t.split(",")]) for t in (o.eye, o.at))
f = (at - eye) / np.linalg.norm(at - eye)
r = np.cross(f, (0, 1, 0))
r /= np.linalg.norm(r)
u = np.cross(r, f)
view = np.array([[*r, -r @ eye], [*u, -u @ eye], [*-f, f @ eye], [0, 0, 0, 1]])
near, far, t = 0.05, 100.0, 1 / math.tan(math.radians(o.fov) / 2)
proj = np.array([[t * H / W, 0, 0, 0], [0, t, 0, 0], [0, 0, far / (near - far), near * far / (near - far)], [0, 0, -1, 0]])
how = [float(o.where == "window"), float(o.plain), ("all", "base", "normal", "rough", "metal").index(o.show), 0]
look = np.concatenate([(proj @ view).T.ravel(), eye, [1]]).astype("<f4")
how = np.array(how, "<f4")
if o.night:
    sun, radiance, sky, low, exposure = (-0.308, 0.766, 0.564), (0.0496, 0.0689, 0.124), (0.071, 0.0843, 0.192), (0.0228, 0.0166, 0.0297), 1.032
else:
    sun, radiance, sky, low, exposure = (0.45, 0.72, 0.53), (3.9, 2.996, 2.056), (0.677, 0.815, 1.193), (0.311, 0.258, 0.162), 0.842
light = np.array([*sun, 0, *radiance, 0, *sky, 0, *low, 0, *[0] * 12, 0, 0, float(o.night), 0], "<f4")  # as Light in native_display.wgsl


def texture(pixels, fmt, mips=True):
    """Averages in linear light, through tables, as this machine is often short of memory."""
    levels = [pixels]
    k = np.arange(256) / 255
    k = np.where(k <= 0.04045, k / 12.92, ((k + 0.055) / 1.055) ** 2.4) if fmt.endswith("srgb") else k
    up, down = (k * 16383).round().astype("<u2"), np.searchsorted((k[1:] + k[:-1]) / 2, np.arange(16384) / 16383).astype("u1")
    while mips and min(levels[-1].shape[:2]) > 1:
        p = up[levels[-1]]
        levels.append(down[(p[::2, ::2] + p[1::2, ::2] + p[::2, 1::2] + p[1::2, 1::2]) >> 2])
    h, w = pixels.shape[:2]
    x = device.create_texture(size=(w, h, 1), format=fmt, mip_level_count=len(levels), usage="TEXTURE_BINDING|COPY_DST")
    for k, p in enumerate(levels):
        device.queue.write_texture({"texture": x, "mip_level": k}, np.ascontiguousarray(p), {"bytes_per_row": p.shape[1] * 4}, (p.shape[1], p.shape[0], 1))
    return x.create_view()


rough, nv = np.meshgrid((np.arange(64) + 0.5) / 64, (np.arange(64) + 0.5) / 64)  # Karis' fit of the split-sum table
q = [rough * a_ + b for a_, b in ((-1, 1), (-0.0275, 0.0425), (-0.572, 1.04), (0.022, -0.04))]
a004 = np.minimum(q[0] ** 2, 2 ** (-9.28 * nv)) * q[0] + q[1]
dfg = np.stack([-1.04 * a004 + q[2], 1.04 * a004 + q[3], 0 * nv, 0 * nv + 1], -1)
dfg = texture((np.clip(dfg, 0, 1) * 255).astype("u1"), "rgba8unorm", False)
smooth = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", address_mode_u="repeat", address_mode_v="repeat", max_anisotropy=8)
clamped = device.create_sampler(mag_filter="linear", min_filter="linear")
stage = wgpu.ShaderStage.VERTEX | wgpu.ShaderStage.FRAGMENT
own = device.create_bind_group_layout(entries=[
    {"binding": 0, "visibility": stage, "buffer": {"type": "uniform"}}, {"binding": 1, "visibility": stage, "buffer": {"type": "uniform"}},
    {"binding": 2, "visibility": stage, "texture": {}}, {"binding": 3, "visibility": stage, "sampler": {}},
    {"binding": 4, "visibility": stage, "buffer": {"type": "uniform"}}, {"binding": 5, "visibility": stage, "sampler": {}}])
maps = device.create_bind_group_layout(entries=[{"binding": k, "visibility": stage, "texture": {}} for k in range(3)])
layout = device.create_pipeline_layout(bind_group_layouts=[own, maps])
shared = device.create_bind_group(layout=own, entries=[{"binding": 0, "resource": {"buffer": buf(look, "UNIFORM")}}, {"binding": 1, "resource": {"buffer": buf(light, "UNIFORM")}},
                                                       {"binding": 2, "resource": dfg}, {"binding": 3, "resource": smooth},
                                                       {"binding": 4, "resource": {"buffer": buf(how, "UNIFORM")}}, {"binding": 5, "resource": clamped}])
sets = {}
for family in {d[1] for d in draws}:
    pics = [texture(np.asarray(Image.open(root / f"public/shop-goods/{family}{end}.webp").convert("RGBA").resize((1024, 1024) if inside else (2048, 2048), Image.LANCZOS)), fmt)
            for end, fmt in (("", "rgba8unorm-srgb"), ("-orm", "rgba8unorm"), ("-normal", "rgba8unorm"))]
    sets[family] = device.create_bind_group(layout=maps, entries=[{"binding": k, "resource": v} for k, v in enumerate(pics)])
blend = {"color": {"src_factor": "one", "dst_factor": "one-minus-src-alpha", "operation": "add"}, "alpha": {"src_factor": "one", "dst_factor": "one-minus-src-alpha", "operation": "add"}}
attributes = [{"format": fmt, "offset": 4 * at_, "shader_location": k} for k, (fmt, at_) in enumerate((("float32x3", 0), ("float32x3", 3), ("float32x4", 6), ("float32x2", 10), ("float32x4", 12)))]
pipes = [device.create_render_pipeline(layout=layout, multisample={"count": 4},
    vertex={"module": module, "entry_point": "vs", "buffers": [{"array_stride": 64, "attributes": attributes}]},
    primitive={"topology": "triangle-list", "cull_mode": "back"},
    depth_stencil={"format": "depth32float", "depth_write_enabled": not see, "depth_compare": "less-equal"},
    fragment={"module": module, "entry_point": "fs_glass" if see else "fs", "targets": [{"format": "rgba16float", **({"blend": blend} if see else {})}]}) for see in (False, True)]
colour = device.create_texture(size=(W, H, 1), format="rgba16float", sample_count=4, usage="RENDER_ATTACHMENT")
resolved = device.create_texture(size=(W, H, 1), format="rgba16float", usage="RENDER_ATTACHMENT|COPY_SRC")
depth = device.create_texture(size=(W, H, 1), format="depth32float", sample_count=4, usage="RENDER_ATTACHMENT")
encoder = device.create_command_encoder()
p = encoder.begin_render_pass(color_attachments=[{"view": colour.create_view(), "resolve_target": resolved.create_view(), "clear_value": [0.02, 0.022, 0.035, 1] if o.night else [0.55, 0.53, 0.48, 1], "load_op": "clear", "store_op": "store"}],
    depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"})
p.set_bind_group(0, shared)
for v, family, see, plain in draws:
    p.set_pipeline(pipes[see])
    p.set_bind_group(1, sets[family])
    p.set_vertex_buffer(0, buf(v, "VERTEX"))
    p.draw(len(v), 1, 0, int(plain))
p.end()
device.queue.submit([encoder.finish()])
raw = np.frombuffer(device.queue.read_texture({"texture": resolved}, {"bytes_per_row": W * 8}, (W, H, 1)), "<f2").reshape(H, W, 4)[..., :3].astype("f4")
print(f"{int((~np.isfinite(raw)).any(-1).sum())} invalid pixels, {sum(len(d[0]) for d in draws[1:]) // 3} triangles")
x = np.nan_to_num(raw)
if o.show == "all":
    x *= exposure
    x = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)
x = np.clip(x, 0, 1)
x = x if o.show in ("normal", "rough", "metal") else np.where(x <= 0.0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - 0.055)
Image.fromarray((255 * x).astype("u1")).save(o.out)
