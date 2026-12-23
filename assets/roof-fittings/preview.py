"""Picture the roof fittings on a tiled roof with the game's own shaders, without the game.

  uv run --with wgpu --with numpy --with pillow python assets/roof-fittings/preview.py OUT.png \
      [--view close|roof|over|window|dormer|top] [--night] [--snow 0.8] [--far] [--sheet]

--sheet puts all views in one picture. There are no cast shadows, lamps or neighbours.
"""
import argparse, math, re
from pathlib import Path
import numpy as np
import wgpu
from PIL import Image

root = Path(__file__).resolve().parents[2]
a = argparse.ArgumentParser()
a.add_argument("out"), a.add_argument("--view", default="roof"), a.add_argument("--night", action="store_true"), a.add_argument("--far", action="store_true")
a.add_argument("--snow", type=float, default=0), a.add_argument("--sheet", action="store_true"), a.add_argument("--size", default="1200x750")
o = a.parse_args()
S = root / "rust/shaders"
read = lambda n: (S / n).read_text(encoding="utf8")
src = read("native_windows.wgsl")
lamp = src.index("struct LampFrame"), src.index("\n\n", src.index("struct LampFrame"))
src = src[:lamp[0]] + "fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{return vec3(0.);}\nfn source_sun_visibility(w:vec3<f32>,n:vec3<f32>)->f32{return 1.;}\n" + src[lamp[1]:]
head = src.splitlines()[0]
code = "\n".join([src, read("street_mirror.wgsl"), read("pane_mirror.wgsl"), read("household.wgsl"), read("roof_tiles.wgsl"),
    "@group(1) @binding(14) var wall_scans:texture_2d_array<f32>;\n@group(1) @binding(15) var wall_scan_sampler:sampler;",
    read("wall_materials.wgsl"), read("roof_skin.wgsl"), read("native_roof_clutter.wgsl").split("// Native no-cache Source wall shell.")[0], read("native_roof_fittings.wgsl"), """
@vertex fn vs_tiles(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec4<f32>)->Output{
 var out:Output;out.world=p;out.geometry_normal=n;out.facade=vec4(0.,0.,0.,c.w);out.color=vec4(c.rgb,1.);out.sky=1.;out.detail=vec4(0.);
 out.view_position=(transforms.view*vec4(p,1.)).xyz;out.clip=transforms.projection*vec4(out.view_position,1.);return out;}
@fragment fn fs_tiles(input:Output)->@location(0) vec4<f32>{
 let n0=normalize(input.geometry_normal);var d=roof_clutter_colour(rk_base(input.color.rgb,input.facade.w),input.world,n0,input.facade);
 let k=rk_skin(input.facade.w,input.color.rgb,vec2(input.world.x,-input.world.z),n0,vec3(0.));d=mix(d*k.tint,k.bare.rgb,k.bare.a);
 let across=rk_across(n0);let n=normalize(n0+across*k.tilt.x+cross(across,n0)*k.tilt.y);let s=rk_shine(input.world,n,k,1.);
 return vec4((max(dot(n,light.sun.xyz),0.)*light.radiance.rgb+mix(light.ground.rgb,light.sky.rgb,n.y*.5+.5))*d*.31831*s.w+s.xyz,1.);}
"""])
print(3 * len(code), "bytes assembled, thrice (without lamps and shadows)")
device = wgpu.gpu.request_adapter_sync(power_preference="high-performance").request_device_sync(required_features=["texture-compression-bc"])
module = device.create_shader_module(code=code)
base = np.array([-4150.0, 0.0, -2500.0])
buf = lambda d, usage: device.create_buffer_with_data(data=d.tobytes(), usage=usage)
ranges = [[[int(v) for v in re.findall(r"\d+", p)] for p in re.findall(r"\[\d+, \d+\]", line)] for line in
          re.findall(r"^    \[\[.*$", (root / "rust/crates/sop-render/src/roof_fittings/table.rs").read_text(), re.M)]
nv = int(re.search(r"VERTICES: usize = (\d+)", (root / "rust/crates/sop-render/src/roof_fittings/table.rs").read_text())[1])
bank = (root / "rust/assets/roof-fittings.bin").read_bytes()

RIDGE, SLOPE, DEEP = 14.0, 0.84, 7.0
n = np.array([0, 1, SLOPE]) / math.hypot(1, SLOPE)
srgb = lambda h: [((int(h[i:i + 2], 16) / 255 + 0.055) / 1.055) ** 2.4 for i in (0, 2, 4)]
tile, slate = srgb("a0553a"), srgb("5b5d62")
tris = []
for s in (-1, 1):
    q = [(-14, RIDGE, 0), (14, RIDGE, 0), (14, RIDGE - SLOPE * DEEP, s * DEEP), (-14, RIDGE - SLOPE * DEEP, s * DEEP)]
    tris += [(base + q[k], (0, n[1], s * n[2]), (*tile, 1)) for k in ((0, 2, 1, 0, 3, 2) if s > 0 else (0, 1, 2, 0, 2, 3))]
for s in (-1, 1):
    q = [(-14, 0, s * (DEEP - .5)), (14, 0, s * (DEEP - .5)), (14, RIDGE - SLOPE * (DEEP - .5), s * (DEEP - .5)), (-14, RIDGE - SLOPE * (DEEP - .5), s * (DEEP - .5))]
    tris += [(base + q[k], (0, 0, s), (0.5, 0.47, 0.4, 5)) for k in ((0, 1, 2, 0, 2, 3) if s > 0 else (0, 2, 1, 0, 3, 2))]
g = [(-60, 0, -60), (60, 0, -60), (60, 0, 60), (-60, 0, 60)]
tris += [(base + g[k], (0, 1, 0), (0.12, 0.115, 0.11, 0)) for k in (0, 2, 1, 0, 3, 2)]
if o.view == "colours":  # roofs as the photographs colour them, side by side
    tris = []
    for k, (c, kind) in enumerate((("d9a85c", 1), ("cf8a3e", 1), ("d0702f", 1), ("c4583c", 1), ("b2644b", 1), ("a98f55", 1), ("c9a27a", 1), ("8fd0aa", 4), ("7fb79a", 4), ("9ab8a4", 4))):
        for s in (-1, 1):
            q = [(-15 + 3 * k, RIDGE, 0), (-12.1 + 3 * k, RIDGE, 0), (-12.1 + 3 * k, RIDGE - SLOPE * DEEP, s * DEEP), (-15 + 3 * k, RIDGE - SLOPE * DEEP, s * DEEP)]
            tris += [(base + q[j], (0, n[1], s * n[2]), (*srgb(c), kind)) for j in ((0, 2, 1, 0, 3, 2) if s > 0 else (0, 1, 2, 0, 2, 3))]
FLAT = o.view.startswith("flat")
if FLAT:  # a flat roof of 26 by 16 m under gravel and felt, 14 m up
    tris = []
    top = [(-13, RIDGE, -8), (13, RIDGE, -8), (13, RIDGE, 8), (-13, RIDGE, 8)]
    tris += [(base + top[k], (0, 1, 0), (0.17, 0.165, 0.155, 0)) for k in (0, 2, 1, 0, 3, 2)]
    for (x0, z0), (x1, z1), m in (((-13, 8), (13, 8), (0, 0, 1)), ((13, 8), (13, -8), (1, 0, 0)), ((13, -8), (-13, -8), (0, 0, -1)), ((-13, -8), (-13, 8), (-1, 0, 0))):
        q = [(x0, 0, z0), (x1, 0, z1), (x1, RIDGE, z1), (x0, RIDGE, z0)]
        tris += [(base + q[k], m, (0.5, 0.47, 0.4, 5)) for k in (0, 1, 2, 0, 2, 3)]
    g = [(-60, 0, -60), (60, 0, -60), (60, 0, 60), (-60, 0, 60)]
    tris += [(base + g[k], (0, 1, 0), (0.12, 0.115, 0.11, 0)) for k in (0, 2, 1, 0, 3, 2)]
tiles = np.array([[*p, *m, *c] for p, m, c in tris], "<f4")

# origin, axis, tint, size, roof, spec, sky
sites = [[] for _ in ranges]
BRICK, OCHRE, GREY = srgb("8b4a36"), srgb("d2ccbe"), srgb("bab8b3")
def stack(x, z, half, top, tint, seed, parts, wear=0.35):
    at = base + (x, RIDGE + top, z)
    sites[0].append([*at, 1, 0, 0, *tint, *half, -top, -z, SLOPE, SLOPE, seed, sum(1 << p for p in parts), 0, wear, 1])
stack(-5.2, 0.1, (0.62, 0.38), 1.35, BRICK, .31, (1, 4, 7, 9, 16, 18))
stack(-1.6, -0.2, (0.42, 0.33), 1.15, OCHRE, .62, (2, 3, 10, 16), .55)
stack(11.2, 0.0, (0.5, 0.33), 1.3, OCHRE, .22, (2, 3, 18, 19), .1)
stack(1.7, 0.25, (0.60, 0.40), 1.5, OCHRE, .13, (1, 4, 17), .95)
stack(5.0, 0.0, (0.35, 0.30), 1.0, GREY, .87, (2, 3, 15), .2)
stack(8.2, 1.7, (0.33, 0.3), 1.0, BRICK, .47, (1, 3, 5, 6), .2)
def on(x, v):  # v metres down the slope from the ridge
    return base + (x, RIDGE - v * n[2], v * n[1])
for x, v, w, h, seed, parts in ((-3.6, 3.2, .39, .59, .2, ()), (-2.2, 3.2, .39, .59, .55, (1,)), (0.2, 2.6, .30, .42, .8, (2,)), (3.2, 3.0, .57, .7, .37, (3,))):
    sites[1].append([*on(x, v), 1, 0, 0, *(srgb("4b4844") if seed < .7 else srgb("6d6f70")), w, h, *n, 0, seed, sum(1 << p for p in parts), 1, 0, 1])
for x, seed in ((-7.2, .2), (6.0, .6), (9.4, .93)):
    sites[2].append([*on(x, 5.6), 1, 0, 0, *srgb("d6cfbf"), .625, .5, 0, 0, SLOPE, SLOPE, seed, 0, 2, .2, 1])
sites[3].append([*(base + (2.9, RIDGE + .2, 0.15)), .8, 0, -.6, .5, .5, .48, .3, .3, 0, 0, 0, 0, .3, 0, 3, 0, 1])
sites[4].append([*(base + (-3.2, RIDGE, 0)), 1, 0, 0, .2, .2, .2, 1.1, .17, 0, 0, SLOPE, SLOPE, .4, 0, 4, 0, 1])
for x in (-7, 0, 7):
    sites[5].append([*on(x, 8.6), 1, 0, 0, .1, .1, .1, 3.4, .1, 0, 0, SLOPE, SLOPE, .4, 0, 5, 0, 1])

for x in (-9.3, -3.1, 3.1, 9.3):
    sites[6].append([*(base + (x, RIDGE - SLOPE * DEEP, DEEP)), 1, 0, 0, .1, .1, .1, 3.1, .1, 0, 0, SLOPE, SLOPE, .4, 2 * (x < -9) + 4 * (x > 9), 6, 0, 1])
sites[7].append([*(base + (2.4, RIDGE + 1.2, -.1)), .8, 0, -.6, .5, .5, .5, .55, .1, 0, 0, 0, 0, .3, 2, 7, 0, 1])
sites[7].append([*(base + (-4.45, RIDGE + 1.1, .1)), .9, 0, .436, .5, .5, .5, .62, .1, 0, 0, 0, 0, .7, 6, 7, 0, 1])

if FLAT:
    sites = [[] for _ in ranges]
    METAL, WHITE, LIFT, NAVY = srgb("9b9fa1"), srgb("c9cbc8"), srgb("cdc6b8"), srgb("22304a")
    def stand(kind, x, z, a, b, h, tint, seed, parts=(), turn=0.0):
        ax = (math.cos(turn), 0, -math.sin(turn))
        q = [(sx * a / 2, y, sz * b / 2) for y in (0, h) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        sites[kind].append([*(base + (x, RIDGE, z)), *ax, *tint, a / 2, b / 2, h, 0, 0, 0, seed, sum(1 << p for p in parts), kind, 0.3, 1])
    stand(16, -5.5, -3.2, 3.8, 4.2, 2.7, LIFT, .31, (1, 3))
    stand(16, 7.5, -4.2, 3.2, 3.6, 2.5, srgb("b3afa6"), .77, (2, 5))
    for k in range(3):
        stand(8, -0.6 + 2.35 * k, -4.6, 2.1, 1.05, 1.25, WHITE, .2 + .23 * k, (2,))
    for k in range(2):
        stand(8, -10.6 + 1.5 * k, 2.6, 1.1, 1.05, 1.15, WHITE, .4 + .33 * k, (1,))
    stand(9, 2.2, -1.2, 3.2, 2.1, 1.6, METAL, .55, (1, 2))
    stand(9, -1.8, 1.0, 2.4, 1.8, 1.3, srgb("a4a7a2"), .15, (3,))
    stand(15, 7.3, -0.6, 6.0, 0.5, 0.5, METAL, .6)
    for x, z, a, b, h, s in ((-8.6, 0.9, .9, 1.2, .8, .2), (4.8, 1.9, .7, .7, .6, .5), (11.6, 1.0, 1.1, 1.4, .95, .8)):
        stand(10, x, z, a, b, h, METAL, s)
    for k, (x, z, d, h) in enumerate(((-3.6, 3.6, .3, .45), (-2.4, 4.4, .25, .5), (-.9, 3.4, .28, .35), (.4, 4.2, .33, .6), (-11.6, -1.0, .3, .5), (11.4, 3.2, .3, .4))):
        stand(11, x, z, d, d, h, srgb("6e7174"), .13 + .17 * k, (1 + k % 4,))
    stand(12, -7.6, 4.6, 1.1, 1.2, .55, METAL, .4, (1,))
    stand(13, -4.6, 6.4, 4.5, 1.2, .32, srgb("8d9091"), .35)
    stand(13, 1.2, 6.4, 4.5, 1.2, .32, srgb("8d9091"), .9)
    for r, z in ((8, 3.0), (6, 6.0)):
        for k in range(r):
            stand(14, 5.0 + k, z, 1, 1.6, .52, NAVY, .1 + .11 * k)

W, H = map(int, o.size.split("x"))
bc = (root / "rust/assets/wall-materials.bc7").read_bytes()
scans = device.create_texture(size=(1024, 1024, 14), format="bc7-rgba-unorm", mip_level_count=11, usage="TEXTURE_BINDING|COPY_DST")
at = 0
for layer in range(14):
    for level in range(11):
        side = 1024 >> level
        k = max(1, (side + 3) // 4)
        device.queue.write_texture({"texture": scans, "mip_level": level, "origin": (0, 0, layer)}, bc[at:at + k * k * 16], {"bytes_per_row": k * 16, "rows_per_image": k}, (k * 4, k * 4, 1))
        at += k * k * 16
assert at == len(bc)
noise = device.create_texture(size=(256, 256, 1), format="r8unorm", usage="TEXTURE_BINDING|COPY_DST")
device.queue.write_texture({"texture": noise}, np.random.default_rng(3).integers(0, 256, (256, 256), "u1"), {"bytes_per_row": 256}, (256, 256, 1))
smooth = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", address_mode_u="repeat", address_mode_v="repeat", max_anisotropy=8)
if o.night:
    sun, radiance, sky, low, exposure = (-0.308, 0.766, 0.564), (0.0496, 0.0689, 0.124), (0.071, 0.0843, 0.192), (0.0228, 0.0166, 0.0297), 1.032
else:
    sun, radiance, sky, low, exposure = (0.45, 0.72, 0.53), (3.9, 2.996, 2.056), (0.677, 0.815, 1.193), (0.311, 0.258, 0.162), 0.842
light = np.array([*sun, 0, *radiance, 0, *sky, 0, *low, 0, *sky, 0, *low, 0, 0, 0, 0, 0, 0, 0, 0, float(o.night)], "<f4")


def picture(eye, at, fov, up=(0, 1, 0)):
    eye, at = np.array(eye, float), np.array(at, float)
    f = (at - eye) / np.linalg.norm(at - eye)
    r = np.cross(f, up)
    r /= np.linalg.norm(r)
    u = np.cross(r, f)
    E = base + eye
    view = np.array([[*r, -r @ E], [*u, -u @ E], [*-f, f @ E], [0, 0, 0, 1]])
    near, far, t = 0.2, 3000.0, 1 / math.tan(math.radians(fov) / 2)
    proj = np.array([[t * H / W, 0, 0, 0], [0, t, 0, 0], [0, 0, far / (near - far), near * far / (near - far)], [0, 0, -1, 0]])
    m3 = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]
    transforms = np.array([*proj.T.ravel(), *view.T.ravel(), *(np.array(sun) * 100), 1, 0, 0, 0, 1, *np.eye(4).ravel(), *m3, *m3], "<f4")
    camera = np.array([*(proj @ view).T.ravel(), *E, 1], "<f4")
    depth_format = {"format": "depth32float", "depth_write_enabled": True, "depth_compare": "less-equal"}
    make = lambda vs, fs, buffers: device.create_render_pipeline(layout="auto", multisample={"count": 4}, vertex={"module": module, "entry_point": vs, "buffers": buffers},
        primitive={"topology": "triangle-list", "cull_mode": "back"}, depth_stencil=depth_format, fragment={"module": module, "entry_point": fs, "targets": [{"format": "rgba16float"}]})
    F = lambda k, off, loc: {"format": "float32" + (f"x{k}" if k > 1 else ""), "offset": off, "shader_location": loc}
    fit = make("vs_fitting", "fs_roof_fitting", [
        {"array_stride": 80, "step_mode": "instance", "attributes": [F(3, 0, 0), F(3, 12, 4), F(3, 24, 3), F(2, 36, 6), F(4, 44, 1), F(4, 60, 2), F(1, 76, 5)]},
        {"array_stride": 24, "attributes": [{"format": "float16x4", "offset": 0, "shader_location": 7}, {"format": "float16x4", "offset": 8, "shader_location": 8}, {"format": "snorm8x4", "offset": 16, "shader_location": 9}, {"format": "uint8x4", "offset": 20, "shader_location": 10}]}])
    ground = make("vs_tiles", "fs_tiles", [{"array_stride": 40, "attributes": [F(3, 0, 0), F(3, 12, 1), F(4, 24, 2)]}])
    values = {(0, 0): {"buffer": buf(camera, "UNIFORM")}, (1, 0): {"buffer": buf(np.array([0, 1e6, 0, 0, float(o.night), 1, 0, 0], "<f4"), "UNIFORM")}, (1, 3): smooth, (1, 11): {"buffer": buf(np.array([o.snow, 0, 0, 0], "<f4"), "UNIFORM")},
        (1, 14): scans.create_view(dimension="2d-array"), (1, 15): smooth, (2, 0): {"buffer": buf(transforms, "UNIFORM")}, (3, 0): {"buffer": buf(light, "UNIFORM")},
        (3, 3): noise.create_view(), (3, 4): smooth, (3, 5): {"buffer": buf(np.zeros(64 + 12 + 60, "<f4"), "UNIFORM")}, (3, 7): noise.create_view()}
    colour = device.create_texture(size=(W, H, 1), format="rgba16float", sample_count=4, usage="RENDER_ATTACHMENT")
    flat = device.create_texture(size=(W, H, 1), format="rgba16float", usage="RENDER_ATTACHMENT|COPY_SRC")
    depth = device.create_texture(size=(W, H, 1), format="depth32float", sample_count=4, usage="RENDER_ATTACHMENT")
    enc = device.create_command_encoder()
    back = [0.02, 0.022, 0.035, 1] if o.night else [0.40, 0.50, 0.66, 1]
    p = enc.begin_render_pass(color_attachments=[{"view": colour.create_view(), "resolve_target": flat.create_view(), "clear_value": back, "load_op": "clear", "store_op": "store"}],
        depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"})
    for pipe, used in ((ground, GROUND), (fit, FIT)):
        p.set_pipeline(pipe)
        for group in range(4):
            p.set_bind_group(group, device.create_bind_group(layout=pipe.get_bind_group_layout(group), entries=[{"binding": b, "resource": values[g, b]} for g, b in used if g == group]))
        if pipe is ground:
            p.set_vertex_buffer(0, buf(tiles, "VERTEX"))
            p.draw(len(tiles))
    p.set_vertex_buffer(1, buf(np.frombuffer(bank[:nv * 24], "u1"), "VERTEX"))
    p.set_index_buffer(buf(np.frombuffer(bank[nv * 24:], "u1"), "INDEX"), "uint16")
    for k, rows in enumerate(sites):
        if rows and o.view != "colours":
            start, count = ranges[k][int(o.far)]
            p.set_vertex_buffer(0, buf(np.array(rows, "<f4"), "VERTEX"))
            p.draw_indexed(count, len(rows), start)
    p.end()
    device.queue.submit([enc.finish()])
    raw = np.frombuffer(device.queue.read_texture({"texture": flat}, {"bytes_per_row": W * 8}, (W, H, 1)), "<f2").reshape(H, W, 4)[..., :3].astype("f4")
    print(int((~np.isfinite(raw).all(-1)).sum()), "invalid pixels")
    x = np.nan_to_num(raw) * exposure
    x = np.clip((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0, 1)
    return Image.fromarray((255 * np.where(x <= 0.0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - 0.055)).astype("u1"))


FIT = [(0, 0), (1, 0), (1, 3), (1, 11), (1, 14), (1, 15), (2, 0), (3, 0), (3, 3), (3, 4), (3, 5), (3, 7)]
GROUND = [(0, 0), (1, 0), (1, 3), (1, 11), (1, 14), (1, 15), (2, 0), (3, 0), (3, 7)]
R = RIDGE
views = {
    "colours": ((0, 96, .01), (0, 6, 0), 13, (0, 0, -1)),
    "close": ((-4.0, R + 1.7, 2.4), (-5.0, R + 1.0, 0), 45), "roof": ((-1.5, R + 2.4, 9.5), (0.3, R - .6, 0), 50),
    "head": ((0.4, R + 2.8, 2.6), (1.7, R + 1.2, .2), 42), "window": ((-1.6, R - 1.2, 5.4), (-2.6, R - 2.2, 2.4), 45),
    "dormer": ((-5.4, R - 2.6, 9.4), (-7.1, R - 3.7, 4.4), 45), "street": ((1, 1.7, 30), (0, R - 2, 0), 30),
    "over": ((0, 96, .01), (0, 6, 0), 11, (0, 0, -1)), "game": ((0, 96, .01), (0, 6, 0), 38, (0, 0, -1)),
    "eaves": ((-1.2, R - SLOPE * DEEP + .7, DEEP + 1.9), (0.4, R - SLOPE * DEEP, DEEP), 45), "joint": ((-.5, R - SLOPE * DEEP + .45, DEEP + .7), (0.1, R - SLOPE * DEEP, DEEP), 45), "under": ((-1.5, R - SLOPE * DEEP - 3, DEEP + 3), (0.4, R - SLOPE * DEEP, DEEP), 30),
    "flat": ((-3, R + 4.6, 15.5), (0, R + .3, 0), 55), "flat-close": ((-9.0, R + 1.7, 6.4), (-3.4, R + .7, 0.6), 60), "flat-solar": ((4.2, R + 1.75, 8.6), (7.2, R + .5, 3.0), 60),
    "flat-units": ((-1.8, R + 1.9, -7.9), (1.6, R + .8, -3.4), 60), "flat-lift": ((-8.4, R + 1.7, 2.6), (-5.6, R + 2.2, -3.0), 65), "flat-over": ((0, 96, .01), (0, 6, 0), 13, (0, 0, -1)),
    "flat-mast": ((11.5, R + 2.0, 2.6), (7.4, R + 2.9, -4.2), 55), "flat-vents": ((-1.6, R + 1.2, 6.0), (-1.3, R + .5, 3.6), 60),
    "aerial": ((-2.2, R + 1.9, 4.2), (-4.4, R + 2.2, 0), 42),
    "end": ((9.5, R + 1.2, 4.6), (7.2, R - .3, 1.2), 45),
}
if o.sheet:
    W, H = 800, 520
    names = ["flat", "flat-close", "flat-units", "flat-solar", "flat-lift", "flat-mast", "flat-vents", "flat-over"] if FLAT else ["close", "head", "window", "dormer", "roof", "end", "over", "street"]
    sheet = Image.new("RGB", (1600, 520 * 4))
    for k, name in enumerate(names):
        sheet.paste(picture(*views[name]), (k % 2 * 800, k // 2 * 520))
    sheet.save(o.out)
else:
    picture(*views[o.view]).save(o.out)
