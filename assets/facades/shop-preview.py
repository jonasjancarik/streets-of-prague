"""Draws one shopfront with the game's own shaders and light, without the game.

  uv run --with wgpu --with numpy --with pillow python assets/facades/shop-preview.py OUT_DIR [view ...]
      [--state PICTURE.json ...] [--hour 21.5] [--room a|b|c] [--w 3.4] [--closed]

Views are those of shop-kit.py. --state is the record rust-look.mjs writes beside a picture; its
sun and sky are used. The wall and pavement only stand in for the real ones.
"""
import argparse, json, math, re, struct, sys, time, zlib
from pathlib import Path

import numpy as np
import wgpu
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shop_kit  # noqa: E402

root = Path(__file__).resolve().parents[2]
a = argparse.ArgumentParser()
a.add_argument("out"), a.add_argument("views", nargs="*"), a.add_argument("--state", action="append"), a.add_argument("--hour", type=float)
a.add_argument("--room", default="a"), a.add_argument("--shop", default="noodles", choices=("noodles", "books", "pharmacy")), a.add_argument("--w", type=float, default=3.4), a.add_argument("--closed", action="store_true"), a.add_argument("--gaps", action="store_true", help="show the background in magenta"), a.add_argument("--shade", action="store_true")
a.add_argument("--turn", type=float, default=0, help="degrees the street is turned against the sun")
o = a.parse_args()
VIEWS = {"near": ((1.05, 1.62, 1.75), (1.95, 1.42, -.1), 62), "mid": ((-1.4, 1.65, 4.8), (1.75, 1.95, 0), 56), "far": ((-7.5, 1.7, 13.0), (1.7, 2.9, 0), 40), "door": ((.95, 1.45, 1.15), (.62, 1.15, -.1), 52),
         "sign": ((.4, 2.2, 2.2), (1.9, 3.15, 0), 55), "foot": ((1.55, .75, .95), (1.9, .42, 0), 55), "right": ((6.2, 1.65, 3.6), (2.9, 1.6, 0), 55), "face": ((1.7, 1.6, 1.5), (1.7, 1.5, 0), 62),
         "third": ((-2.2, 3.1, 6.4), (1.75, 1.6, 0), 55), "along": ((-1.2, 1.62, .22), (3.4, 1.5, .02), 70), "top": ((1.7, 46, 30), (1.7, 0, 0), 30)}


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
lin = lambda h: [(c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4) for c in ((h >> s & 255) / 255 for s in (16, 8, 0))]
read = lambda n: (root / "rust/shaders" / f"{n}.wgsl").read_text(encoding="utf8")

# ---- The front, as building_close/geometry/shop_front.rs lays it out ----
size = shop_kit.P(W=o.w)
data = zlib.decompress((root / "rust/assets/shop-kit-v1.bin").read_bytes())
at = 8
def take(fmt):
    global at
    v = struct.unpack_from("<" + fmt, data, at)
    at += struct.calcsize("<" + fmt)
    return v
def name():
    global at
    n = take("B")[0]
    at += n
    return data[at - n:at].decode()
mats = [(name(), *take("BiB")) for _ in range(take("B")[0])]
parts = {}
for _ in range(take("B")[0]):
    n, faces = name(), []
    for _ in range(take("I")[0]):
        m, c, flags = take("BBB")
        corners = []
        for _ in range(c):
            row = np.array(take("21f")).reshape(3, 7) @ np.array([1, size.W, size.T, size.S, size.F, size.H, size.R])
            corners.append((row, take("B")[0] / 255, take("2f") if flags & 1 else None, take("3f") if flags & 2 else None))
        faces.append((mats[m], corners))
    parts[n] = faces
until = 0 if o.closed else 23
art = {x["name"]: x["rect"] for x in json.loads((root / "rust/assets/shop-art-v1.json").read_text(encoding="utf8"))}
solid, clear, ware = [], [], []


def corner(out, p, n, colour, layer, ao, kind, inside=False):
    # pos3 normal3 color3 | facade4 detail4 sky1: the wall's own metres run from right to left.
    out.append([*p, *n, *colour, 40 - p[0], p[1], 60, 1.37, layer + until / 100, ao, kind, 20 if inside else 10, 1])


def put(pts, ids, inside, colour, aos, uvs=None, nors=None, out=None, kind=13):
    pts = [np.asarray(p, float) for p in pts]
    for i in range(1, len(pts) - 1):
        t = (0, i, i + 1)
        n = np.cross(pts[i] - pts[0], pts[i + 1] - pts[0])
        if (n @ n) < 1e-16:
            continue
        n /= np.linalg.norm(n)
        for j in t:
            corner(solid if out is None else out, pts[j], nors[j] if nors else n, (*uvs[j], aos[j] if ids in (2019, 2021, 2022) else -1) if uvs else colour[j] if out is ware else colour, ids, 1 if ids in (2019, 2021, 2022) else aos[j], kind, inside)


ROOMS = {"a": 12, "b": 13, "c": 14, "books": 19, "pharmacy": 23}
PAINT = {"noodles": 0x1d3a2c, "books": 0x4a1a1c, "pharmacy": 0x7f8f7e}[o.shop]
SIGN = {"noodles": "ASIJSKÉ BISTRO NEFRIT", "books": "Knihy U Kalamáře", "pharmacy": "LÉKÁRNA NA KOPCI"}[o.shop]
NOTES = {"hours": "hours-pub", "job": "Nabídka práce"} if o.shop == "noodles" else {"hours": "hours-shop", "poster": {"books": "poster-divadlo", "pharmacy": "poster-lekarna"}[o.shop]}
def part(name_):
    for (m, id_, colour, inside), c in parts[name_]:
        pts, aos, uvs, nors = [q[0] for q in c], [q[1] for q in c], [q[2] for q in c], [q[3] for q in c]
        if m == "glass":
            put(pts, 2030, False, None, aos, [(p[0], p[1]) for p in pts], None, clear)
            continue
        id_ = {31: 9, 0: 3}.get(id_, id_)
        if id_ == 1:
            span = np.ptp([p[1] for p in pts]), max(np.ptp([p[0] for p in pts]), np.ptp([p[2] for p in pts]))
            id_ = 20 if span[0] > span[1] else 1
        if id_ in (19, 21, 22):
            put(pts, 2000 + id_, True, None, aos, uvs, nors)
        elif uvs[0]:
            r = art[SIGN if m == "sign" else NOTES.get(name_[6:], name_[6:])]
            put(pts, 2000 + id_, bool(inside), None, aos, [((r[0] + 1 + u * (r[2] - 2)) / 2048, (r[1] + 1 + (1 - v) * (r[3] - 2)) / 5568) for u, v in uvs])
        else:
            put(pts, 2000 + id_, bool(inside), lin({"plaster": 0xc4ab7c, "stone": 0x8b8984}.get(m, colour if colour >= 0 else 0x808080)), aos, None, nors if nors[0] else None)


if o.shop != "noodles":
    for i, m in enumerate(mats):
        cloth = {"cloth": 0x5a2022, "cloth2": 0x5a2022, "hem": 0x5a2022, "cloth-under": 0x5a2022, "cloth2-under": 0x5a2022, "paint": PAINT}
        if m[0] in cloth:
            mats[i] = (*m[:2], cloth[m[0]], m[3])
    parts = {n: [((c[0], c[1], next(x[2] for x in mats if x[0] == c[0]), c[3]), f) for c, f in v] for n, v in parts.items()}
for n in ("opening", "joinery2" if o.w > 4 else "joinery", "door", "step", "display", "awning-wide" if o.w > 4 else "awning-narrow" if o.w < 2.8 else "awning", "sign", "neon", "beads", "shutter", *(k for k in parts if k.startswith("print:"))):
    if n[:6] == "print:" and (n[6:] == "poster") == (o.shop == "noodles") or o.shop != "noodles" and n in ("neon", "beads", "print:wifi", "print:job") or o.shop == "pharmacy" and n.startswith("awning"):
        continue
    part(n)
k = shop_kit.Kit()
shop_kit.stallriser(k, size)
for pts, m, _, _ in k.faces:
    if o.shop != "noodles" and m not in ("paint", "stone"):
        continue
    c = {"tile0": 0x123f33, "tile1": 0x174a3a, "tile2": 0x0f3a30, "tile3": 0x1c5241, "tile-odd": 0x34644a, "grout": 0x8b877b, "paint": PAINT, "stone": 0x8b8984}[m]
    put(pts, 2000 + (2 if m.startswith("tile") else {"grout": 3, "paint": 20, "stone": 3}[m]), False, lin(c), [1 if m != "grout" else .5] * len(pts))
def panels(l, b, r, t, z):
    """The timber base, as shop_front.rs has it."""
    quad = lambda x0, y0, x1, y1, z: [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
    tile = lambda q, id_, ao: put(q, 2000 + id_, False, lin(PAINT), [ao] * 4)
    foot, head, stile = b + .075, t - .055, .060
    tile(quad(l, b, r, foot, z), 1, .9), tile(quad(l, head, r, t, z), 1, .8)
    count = max(1, round((r - l) / .62)); step = (r - l - stile) / count
    for i in range(count + 1):
        tile(quad(l + i * step, foot, l + i * step + stile, head, z), 20, .9)
    for i in range(count):
        x = l + i * step + stile
        rings = [quad(x + d, foot + d, x + step - stile - d, head - d, z + e) for d, e in ((0, 0), (.012, -.016), (.030, -.016), (.055, -.004))]
        for k in range(3):
            for s_ in range(4):
                e = (s_ + 1) % 4
                tile([rings[k][s_], rings[k][e], rings[k + 1][e], rings[k + 1][s_]], 20 if s_ % 2 else 1, (.6, .65, .85)[k])
        tile(rings[3], 1, .95)


if o.shop != "noodles":
    panels(1.05, .115, size.W, size.S - .050, -.143)
WARE = {"noodles": "noodles", "books": "books-wide" if o.w > 3.1 else "books-new", "pharmacy": "pharmacy-remedies"}[o.shop]
part("goods:" + WARE)
for (m, *_), c in parts["goods-glass:" + WARE]:
    put([q[0] for q in c], 2040, True, [q[3] for q in c], [q[1] for q in c], None, None, ware, 9)
room = [(0.02, size.F - .05, shop_kit.Z_ROOM), (size.W - .02, size.F - .05, shop_kit.Z_ROOM), (size.W - .02, size.T - .04, shop_kit.Z_ROOM), (.02, size.T - .04, shop_kit.Z_ROOM)]
back = []
put(room, 1000 + ROOMS[o.room if o.shop == "noodles" else o.shop] + 2000, False, None, [1] * 4, [(p[0] + 2.625 - 2.325, p[1]) for p in room], None, back, 9)
clear = back + ware + clear
W, T = size.W, size.T
E = .172      # the plinth stops at the granite feet of the surround, as round_wall has it
for q in ([(-9, .4, 0), (0, .4, 0), (0, 9, 0), (-9, 9, 0)], [(W, .4, 0), (W + 9, .4, 0), (W + 9, 9, 0), (W, 9, 0)], [(0, T, 0), (W, T, 0), (W, 9, 0), (0, 9, 0)],
          *([(l_, 0, .05), (r_, 0, .05), (r_, .5, .05), (l_, .5, .05)] for l_, r_ in ((-9, -E), (W + E, W + 9))),
          *([(l_, .5, .05), (r_, .5, .05), (r_, .5, 0), (l_, .5, 0)] for l_, r_ in ((-9, -E), (W + E, W + 9))),
          [(-E, 0, .05), (-E, 0, 0), (-E, .5, 0), (-E, .5, .05)], [(W + E, 0, 0), (W + E, 0, .05), (W + E, .5, .05), (W + E, .5, 0)]):
    put(q, 2009, False, lin(0xc4ab7c), [1] * 4)
put([(-30, 0, 30), (30, 0, 30), (30, 0, 0), (-30, 0, 0)], 2009, False, lin(0x8a8378), [1] * 4)
print(len(solid) // 3, "solid triangles,", len(clear) // 3, "clear")

# ---- Shaders, put together as native_shop_signs.rs and native_display.rs do ----
SUN = "\nfn source_sun_visibility(w:vec3<f32>,n:vec3<f32>)->f32{return %s;}\n" % ("0.02" if o.shade else "select(1.,shade_of(w),frame.parameters.x>-1.)")
SHADE = """
fn shade_of(w:vec3<f32>)->f32{ // the awning's shadow, cloth and valance, and the reveal's
 let d=normalize(transforms.sun_position.xyz-transforms.sun_target.xyz);if(d.z<=.02){return 0.;}
 let a=vec2(TOP,.14);let c=vec2(TOP-.62,REACH)-a;let k=d.y*c.y-d.z*c.x;
 let s=(d.y*(w.z-a.y)-d.z*(w.y-a.x))/k;let t=((w.z-a.y)*c.x-(w.y-a.x)*c.y)/k;let x=w.x+d.x*t;
 let wide=smoothstep(-.12,-.08,x)*(1.-smoothstep(WIDE+.08,WIDE+.12,x));
 let cloth=select(0.,wide*smoothstep(0.,.03,s)*(1.-smoothstep(.98,1.,s)),t>.15);
 let q=w+d*((REACH-w.z)/d.z);let hem=select(0.,smoothstep(-.12,-.08,q.x)*(1.-smoothstep(WIDE+.08,WIDE+.12,q.x))*smoothstep(-.23,-.20,q.y-TOP+.62)*(1.-smoothstep(-.02,.01,q.y-TOP+.62)),w.z<REACH-.02);
 let e=w+d*max(-w.z/d.z,0.);let shut=select(0.,1.,w.z<-.01&&(e.x<0.||e.x>WIDE||e.y>HEAD));
 return 1.-max(max(cloth,hem),shut);
}""".replace("TOP", f"{T + .223:f}").replace("REACH", f"{size.R:f}").replace("WIDE", f"{W:f}").replace("HEAD", f"{T:f}")
LAMP = "fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{return light.control.z*vec3(.30,.20,.11)*(.55+.45*clamp(dot(n,normalize(vec3(-.55,.62,.55))),-1.,1.));}\n"
def arrayed(s):
    assert "var shops:texture_2d<f32>" in s
    return s.replace("var shops:texture_2d<f32>", "var shops:texture_2d_array<f32>").replace("textureSampleLevel(shops,shop_sampler,uv,lod)", "textureSampleLevel(shops,shop_sampler,uv,0,lod)").replace("+section)/vec2(2.,10.),lod)", "+section)/vec2(2.,10.),0,lod)")
def lamped(s):
    i, j = s.index("fn source_lamp_from"), s.index("\n\n", s.index("fn source_lamp_light"))
    return s[:i] + LAMP + s[j:]
win = lamped(read("native_windows")) + read("street_mirror") + read("pane_mirror") + read("household")
signs = arrayed(win.split("@fragment fn fs_windows")[0]) + read("facade_gloss") + read("shop_light") + read("shop_goods") + read("shop_kit") + read("native_shop_signs") + read("shop_prints") + SHADE + SUN
glass = arrayed(lamped(read("native_display"))) + read("shop_prints") + read("street_mirror") + read("pane_mirror") + read("shop_light") + read("shop_goods") + read("shop_glass") + SHADE + SUN + "fn wall_tags(c:vec3<f32>,f:vec4<f32>,w:vec3<f32>,dx:vec2<f32>,dy:vec2<f32>,k:f32)->vec3<f32>{return c;}"
if "wall_tags(" in win:
    signs += "fn wall_tags(c:vec3<f32>,f:vec4<f32>,w:vec3<f32>,dx:vec2<f32>,dy:vec2<f32>,k:f32)->vec3<f32>{return c;}"

# The game draws through Direct3D 12, whose compiler refuses loops that Vulkan takes.
adapter = next((a for a in wgpu.gpu.enumerate_adapters_sync() if a.info["backend_type"] == "D3D12" and "Basic" not in a.info["device"]), None)
adapter = adapter or wgpu.gpu.request_adapter_sync(power_preference="high-performance")
print("drawn by", adapter.info["backend_type"], adapter.info["device"])
device = adapter.request_device_sync(required_features=["float32-filterable"])


def texture(layers, fmt="rgba8unorm-srgb", mips=True):
    n = len(layers); h, w = layers[0].shape[:2]
    count = int(math.log2(min(h, w))) + 1 if mips else 1
    x = device.create_texture(size=(w, h, n), format=fmt, mip_level_count=count, usage="TEXTURE_BINDING|COPY_DST")
    for i, p in enumerate(layers):
        for k in range(count):
            device.queue.write_texture({"texture": x, "mip_level": k, "origin": (0, 0, i)}, np.ascontiguousarray(p), {"bytes_per_row": p.shape[1] * p.shape[2]}, (p.shape[1], p.shape[0], 1))
            if k + 1 < count:
                q = p[:p.shape[0] // 2 * 2, :p.shape[1] // 2 * 2].astype("f4") / 255
                rgb = np.where(q <= .04045, q / 12.92, ((q + .055) / 1.055) ** 2.4) if fmt.endswith("srgb") else q.copy()
                rgb[..., 3:] = q[..., 3:]
                m = (rgb[::2, ::2] + rgb[1::2, ::2] + rgb[::2, 1::2] + rgb[1::2, 1::2]) / 4
                e = np.where(m <= .0031308, m * 12.92, 1.055 * m ** (1 / 2.4) - .055) if fmt.endswith("srgb") else m.copy()
                e[..., 3:] = m[..., 3:]
                p = (np.clip(e, 0, 1) * 255 + .5).astype("u1")
    return x


grid = np.asarray(Image.open(root / "rust/assets/shop-layers-v1.webp").convert("RGBA"))
grid = [grid[i // 4 * 1024:i // 4 * 1024 + 1024, i % 4 * 1024:i % 4 * 1024 + 1024] for i in range(len(grid) // 256)]
sheet = np.zeros((5568, 2048, 4), "u1")
sheet[:4608] = np.asarray(Image.open(root / "rust/assets/shop-art-v1.webp").convert("RGBA"))
pic = lambda p: np.asarray(Image.open(p).convert("RGBA"))
noise = np.frombuffer((root / "rust/crates/sop-render/assets/noise-r8.bin").read_bytes(), "u1").reshape(256, 256, 1).repeat(4, 2)
cloud = np.frombuffer((root / "rust/crates/sop-render/assets/cloud-r8.bin").read_bytes(), "u1").reshape(256, 256, 1).repeat(4, 2)
TEX = {"shops": texture(grid).create_view(dimension="2d-array"), "shop_art": texture([sheet]).create_view(), "strips": texture([pic(root / "public/reflections.webp")[::-1]]).create_view(), "plaster": texture([pic(root / "public/street-plaster.webp")[::-1]], "rgba8unorm").create_view(),
       "source_noise": texture([noise], "rgba8unorm", False).create_view(), "clouds": texture([cloud], "rgba8unorm").create_view()}
# How much a rough surface mirrors, by roughness across and facing down: Lazarov's fit.
rough, facing = np.meshgrid((np.arange(64) + .5) / 64, (np.arange(64) + .5) / 64)
q = [rough * m + c for m, c in ((-1, 1), (-.0275, .0425), (-.572, 1.04), (.022, -.04))]
a004 = np.minimum(q[0] ** 2, 2 ** (-9.28 * facing)) * q[0] + q[1]
TEX["dfg"] = texture([(np.clip(np.dstack([-1.04 * a004 + q[2], 1.04 * a004 + q[3], rough * 0, rough * 0 + 1]), 0, 1) * 255 + .5).astype("u1")], "rgba8unorm", False).create_view()
blank = texture([np.zeros((4, 4, 4), "u1") + 128], "rgba8unorm", False)
smooth = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", address_mode_u="repeat", address_mode_v="repeat", max_anisotropy=4)
clamp = device.create_sampler(mag_filter="linear", min_filter="linear", mipmap_filter="linear", max_anisotropy=4)


def pipeline(code, entry, blended):
    module = device.create_shader_module(code=code)
    groups = {}
    for g, b, kind, n, t in re.findall(r"@group\((\d)\)\s*@binding\((\d+)\)\s*var(<uniform>)?\s*(\w+)\s*:\s*([^;]+);", code):
        groups.setdefault(int(g), {})[int(b)] = (n, "uniform" if kind else t)
    layouts, binds = [], []
    for g in range(4):
        e, r = [], []
        for b, (n, t) in sorted(groups.get(g, {}).items()):
            v = {"binding": b, "visibility": "VERTEX|FRAGMENT"}
            if t == "uniform":
                v["buffer"] = {"type": "uniform"}; res = {"buffer": UNI[n]}
            elif t == "sampler":
                v["sampler"] = {"type": "filtering"}; res = clamp if n in ("shop_sampler",) else smooth
            else:
                v["texture"] = {"sample_type": "float", "view_dimension": "2d-array" if "array" in t else "2d"}
                res = TEX.get(n) or blank.create_view(dimension="2d-array" if "array" in t else "2d")
            e.append(v); r.append({"binding": b, "resource": res})
        layouts.append(device.create_bind_group_layout(entries=e))
        binds.append(device.create_bind_group(layout=layouts[-1], entries=r))
    target = {"format": "rgba16float"}
    if blended:
        target["blend"] = {k: {"src_factor": "one", "dst_factor": "one-minus-src-alpha", "operation": "add"} for k in ("color", "alpha")}
    return binds, device.create_render_pipeline(layout=device.create_pipeline_layout(bind_group_layouts=layouts), multisample={"count": 4},
        vertex={"module": module, "entry_point": "vs_main", "buffers": [{"array_stride": 72, "attributes": [{"format": f, "offset": q, "shader_location": l} for f, q, l in
            (("float32x3", 0, 0), ("float32x3", 12, 4), ("float32x3", 24, 3), ("float32x4", 36, 1), ("float32x4", 52, 2), ("float32", 68, 5))]}]},
        primitive={"topology": "triangle-list", "cull_mode": "back"}, depth_stencil={"format": "depth32float", "depth_write_enabled": not blended, "depth_compare": "less-equal"},
        fragment={"module": module, "entry_point": entry, "targets": [target]})


buf = lambda d: device.create_buffer_with_data(data=np.asarray(d, "<f4").tobytes(), usage="UNIFORM")
v4 = lambda v, w=0.0: [*v[:3], w]
H_, W_ = 1000, 1600
out = Path(o.out); out.mkdir(parents=True, exist_ok=True)
worst = 0
for state in o.state or [str(root / "docs/evidence/night/shops/a2/milady-13h-eye.json"), str(root / "docs/evidence/night/shops/a2/milady-21h-eye.json")]:
    d = json.loads(Path(state).read_text(encoding="utf8"))["shared_lighting"]
    s, dome = d["source"], d["atmosphere"]["state"]["dome"]
    hour = o.hour or float(re.search(r"(\d+)h", state).group(1))
    c, z = math.cos(math.radians(o.turn)), math.sin(math.radians(o.turn))
    q = s["sun_direction"]; sun = [q[0] * c + q[2] * z, q[1], -q[0] * z + q[2] * c]
    if hour < 18 and sun[2] < 0:
        sun[2] *= -1
    if o.shade and sun[2] > 0:       # the houses over the way have the sun
        sun[2] *= -1
    dark = 0. if hour < 18 else 1.
    if hour > 21.4:
        s |= {"sun_radiance": [.0496, .0689, .124], "hemi_sky": [.071, .0843, .192], "hemi_ground": [.0228, .0166, .0297]}
        dome |= {"zenith": [.004, .008, .02], "horizon": [.03, .03, .045]}
    light = [*v4(sun), *v4(s["sun_radiance"]), *v4(s["hemi_sky"]), *v4(s["hemi_ground"]), .05, .05, .05, hour, *v4([.05] * 3), .2, .3, .3 if hour < 18 else .1, 2400, s["exposure"], dark, dark, dark * .5]
    atmosphere = [*v4(dome["zenith"]), *v4(dome["horizon"]), *[0] * 32, *[0] * 4, 0, 0, 0, 0, *np.eye(4).ravel(), *[0] * 12]
    for view in o.views or ["near", "mid"]:
        eye, to, fov = VIEWS[view]
        eye, to = np.array(eye, float), np.array(to, float)
        f = (to - eye) / np.linalg.norm(to - eye); r = np.cross(f, (0, 1, 0)); r /= np.linalg.norm(r); u = np.cross(r, f)
        V = np.array([[*r, -r @ eye], [*u, -u @ eye], [*-f, f @ eye], [0, 0, 0, 1]])
        n, far, t = .1, 500., 1 / math.tan(math.radians(fov) / 2)          # Blender's angle is across
        P = np.array([[t, 0, 0, 0], [0, t * W_ / H_, 0, 0], [0, 0, far / (n - far), n * far / (n - far)], [0, 0, -1, 0]])
        m3 = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]
        UNI = {"camera": buf([*(P @ V).T.ravel(), *eye, 1]), "frame": buf([0, 1e4, 0, 0, 0, 1, 0, 0]), "light": buf(light), "atmosphere": buf(atmosphere), "lamp_frame": buf([0] * 8), "tables": buf([2.0] * 544),
               "transforms": buf([*P.T.ravel(), *V.T.ravel(), *[x * 100 for x in sun], 1, 0, 0, 0, 1, *np.eye(4).ravel(), *m3, *m3])}
        colour = device.create_texture(size=(W_, H_, 1), format="rgba16float", sample_count=4, usage="RENDER_ATTACHMENT")
        flat = device.create_texture(size=(W_, H_, 1), format="rgba16float", usage="RENDER_ATTACHMENT|COPY_SRC")
        depth = device.create_texture(size=(W_, H_, 1), format="depth32float", sample_count=4, usage="RENDER_ATTACHMENT")
        e = device.create_command_encoder()
        p = e.begin_render_pass(color_attachments=[{"view": colour.create_view(), "resolve_target": flat.create_view(), "clear_value": [9, 0, 9, 1] if o.gaps else [*dome["horizon"], 1], "load_op": "clear", "store_op": "store"}],
            depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1, "depth_load_op": "clear", "depth_store_op": "store"})
        for code, entry, verts, blended in ((signs, "fs_shop_signs", solid, False), (glass, "fs_shop_glass", clear, True)):
            binds, pipe = pipeline(code, entry, blended)
            p.set_pipeline(pipe)
            for g, b in enumerate(binds):
                p.set_bind_group(g, b)
            p.set_vertex_buffer(0, device.create_buffer_with_data(data=np.array(verts, "<f4").tobytes(), usage="VERTEX"))
            p.draw(len(verts))
        p.end()
        device.queue.submit([e.finish()])
        raw = np.frombuffer(device.queue.read_texture({"texture": flat}, {"bytes_per_row": W_ * 8}, (W_, H_, 1)), "<f2").reshape(H_, W_, 4)[..., :3].astype("f4")
        x = np.nan_to_num(raw) * s["exposure"]
        x = np.clip((x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14), 0, 1)
        path = out / f"{"game" if o.shop == "noodles" else o.shop}-{view}-{hour:g}h{'-closed' if o.closed else ''}{'-shade' if o.shade else ''}{'-gaps' if o.gaps else ''}.png"
        Image.fromarray((255 * np.where(x <= .0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - .055)).astype("u1")).save(path)
        # One such pixel is enough: the glow spreads it over the whole frame.
        bad = ~np.isfinite(raw) | (np.abs(raw) > 1000)
        worst += int(bad.sum())
        print(path, int(bad.sum()), "invalid, brightest", round(float(raw[np.isfinite(raw)].max()), 2), "darkest", round(float(raw[np.isfinite(raw)].min()), 4), *([f"first at {np.argwhere(bad)[0].tolist()}"] if bad.any() else []))
if worst:
    raise SystemExit(f"{worst} values that aren't finite or are above 1000")
