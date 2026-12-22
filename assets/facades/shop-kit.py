"""Draws the shopfront of shop_kit.py in a piece of Prague street, without the game.

  blender -b -P assets/facades/shop-kit.py -- OUT_DIR [day|night|both] [view ...] [samples=96]
  blender -b -P assets/facades/shop-kit.py -- OUT_DIR bake     the room as pictures with depth, for shop-room-pack.py

Views: near (1.5 m), mid (5 m), far (15 m), door, sign, foot. The materials here stand in for the
game's shaders; pictures behind the glass are the generated ones in docs/evidence/night/art/shops.
"""
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shop_kit  # noqa: E402
import shop_life  # noqa: E402

args = sys.argv[sys.argv.index("--") + 1:]
out = Path(args[0]).resolve()
out.mkdir(parents=True, exist_ok=True)
samples = next((int(a[8:]) for a in args if a.startswith("samples=")), 96)
BAKE = "bake" in args
hours = ["night"] if BAKE else [a for a in args if a in ("day", "night")] or ["day", "night"]
root = Path(__file__).resolve().parents[2]
main = root if (root / "docs/evidence/night/art/shops").exists() else Path("C:/Users/janca/projects/streets-of-prague")
ART = main / "docs/evidence/night/art/shops"
ROOM = main / "docs/evidence/night/art/room"
CUT, GOODS = out.parent / "cut", out.parent / "goods"   # cut-outs and the goods agent's models

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
p = shop_kit.P()
kit = shop_kit.bistro(p)
XL, XR, YB, TOP = -0.35, 5.60, 5.0, 3.05      # the room: sides, back wall and ceiling
SEATS = ((1.90, 1.72), (3.32, 1.76), (4.72, 1.80))
if BAKE:
    kit = shop_kit.Kit()
for part in () if BAKE else (shop_life.neon, shop_life.beads, shop_life.shutter, shop_life.wires, shop_life.litter, shop_life.house):
    part(kit, p)
if not (GOODS / "bistro-room.glb").exists():
    for x, y in SEATS:
        shop_life.pendant(kit, x, -y, TOP, 1.18)
if not BAKE:
    shop_life.planter(kit, 3.06, 0.27, w=0.62)
    shop_life.bicycle(kit, 4.05, 0.40)


class Mat:
    """A small helper for node materials in object space (metres)."""
    def __init__(self, name, colour=(0.5, 0.5, 0.5), rough=0.5, metal=0.0, **more):
        self.m = bpy.data.materials.new(name)
        self.m.use_nodes = True
        self.n, self.link = self.m.node_tree.nodes, self.m.node_tree.links.new
        self.b = self.n["Principled BSDF"]
        self.set("Base Color", (*colour, 1)); self.set("Roughness", rough); self.set("Metallic", metal)
        for key, v in more.items():
            self.set(key.replace("_", " ").title().replace("Ior", "IOR"), v)
        self.colour, self.rough = None, None

    def set(self, key, v):
        self.b.inputs[key].default_value = v
        return self

    def node(self, kind, **props):
        n = self.n.new("ShaderNode" + kind)
        for k, v in props.items():
            if hasattr(n, k):
                setattr(n, k, v)
            else:
                n.inputs[k.replace("_", " ").title()].default_value = v
        return n

    def where(self):
        return self.node("TexCoord").outputs["Object"]

    def noise(self, scale, detail=4, stretch=(1, 1, 1)):
        m, t = self.node("Mapping"), self.node("TexNoise", scale=scale, detail=detail)
        m.inputs["Scale"].default_value = stretch
        self.link(self.where(), m.inputs[0]); self.link(m.outputs[0], t.inputs["Vector"])
        return t.outputs[0]

    def ramp(self, value, *stops):
        r = self.node("ValToRGB")
        e = r.color_ramp.elements
        while len(e) < len(stops):
            e.new(0.5)
        for s, (at, c) in zip(e, stops):
            s.position, s.color = at, (*c, 1) if isinstance(c, tuple) else (c, c, c, 1)
        self.link(value, r.inputs[0])
        return r.outputs[0]

    def mix(self, a, b, f, how="MIX"):
        m = self.node("Mix")
        m.data_type, m.blend_type = "RGBA", how
        for s, v in ((m.inputs[6], a), (m.inputs[7], b), (m.inputs[0], f)):
            if hasattr(v, "links"):
                self.link(v, s)
            else:
                s.default_value = (*v, 1) if isinstance(v, tuple) else v
        return m.outputs[2]

    def to(self, key, v):
        self.link(v, self.b.inputs[key])
        return self

    def bump(self, value, strength, distance=0.002):
        n = self.node("Bump")
        n.inputs["Strength"].default_value, n.inputs["Distance"].default_value = strength, distance
        self.link(value, n.inputs["Height"])
        last = self.b.inputs["Normal"].links
        if last:
            self.link(last[0].from_socket, n.inputs["Normal"])
        self.link(n.outputs[0], self.b.inputs["Normal"])
        return self

    def height(self):
        s = self.node("SeparateXYZ")
        self.link(self.where(), s.inputs[0])
        return s.outputs[2]

    def grime(self, colour, dirt=(0.05, 0.043, 0.035), top=0.9, much=0.55):
        """Splashes and dust, thick by the pavement and gone at `top`, and dirt in the corners."""
        r = self.node("MapRange")
        r.inputs["From Max"].default_value = top
        r.inputs["To Min"].default_value, r.inputs["To Max"].default_value = much, 0
        self.link(self.height(), r.inputs[0])
        patch = self.ramp(self.noise(9, 6), (0.3, 0.0), (0.75, 1.0))
        c = self.mix(colour, dirt, self.product(r.outputs[0], patch))
        ao = self.node("AmbientOcclusion")
        ao.inputs["Distance"].default_value, ao.samples, ao.only_local = 0.05, 8, self.m.name in ("plaster", "plinth", "cabinet")   # tags and stains lie just in front of these
        corner = self.ramp(ao.outputs["AO"], (0.35, 0.75), (0.85, 0.0))
        c = self.mix(c, dirt, self.product(corner, self.ramp(self.noise(14, 4), (0.25, 0.35), (0.7, 1.0))))
        return c

    def band(self, *stops):
        """A value by height above the pavement: (metres, value) ..."""
        r = self.node("MapRange")
        r.inputs["From Max"].default_value = 5
        self.link(self.height(), r.inputs[0])
        return self.ramp(r.outputs[0], *[(h / 5, v) for h, v in stops])

    def bricks(self, u, v, w, h, joint, a, b, mortar, offset=0.0):
        """Tiles laid along two axes of the scene."""
        s, c = self.node("SeparateXYZ"), self.node("CombineXYZ")
        self.link(self.where(), s.inputs[0]); self.link(s.outputs[u], c.inputs[0]); self.link(s.outputs[v], c.inputs[1])
        t = self.node("TexBrick", offset=offset)
        for k, x in (("Scale", 1), ("Brick Width", w), ("Row Height", h), ("Mortar Size", joint), ("Mortar Smooth", 0.3)):
            t.inputs[k].default_value = x
        for k, x in (("Color1", a), ("Color2", b), ("Mortar", mortar)):
            t.inputs[k].default_value = (*srgb(x), 1)
        self.link(c.outputs[0], t.inputs["Vector"])
        return t.outputs[0], t.outputs[1]

    def product(self, a, b):
        m = self.node("Math", operation="MULTIPLY")
        for s, v in zip(m.inputs, (a, b)):
            if hasattr(v, "links"):
                self.link(v, s)
            else:
                s.default_value = v
        return m.outputs[0]


def srgb(hex_):
    return tuple((c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4) for c in ((hex_ >> s & 255) / 255 for s in (16, 8, 0)))


def picture(m, path, **props):
    t = m.node("TexImage", **props)
    t.image = bpy.data.images.load(str(path), check_existing=True)
    return t


def materials(night):
    M = {}
    def make(name, *a, **k):
        M[name] = Mat(name, *a, **k)
        return M[name]
    # Lime render, repainted ochre a generation ago: scoured, patchy, rain-run, sooty in the joints.
    m = make("plaster", rough=0.95)
    base = m.mix(srgb(0xc4ab7c), srgb(0xab9268), m.ramp(m.noise(0.9, 6), (0.32, 0.0), (0.70, 1.0)))
    base = m.mix(base, srgb(0xb9a988), m.ramp(m.noise(1.1, 5), (0.60, 0.0), (0.612, 0.55)))          # a patched area
    base = m.mix(base, srgb(0x5d4b33), m.product(m.ramp(m.noise(6, 5, (1, 1, 0.08)), (0.52, 0.0), (0.74, 0.45)), m.ramp(m.noise(0.7, 2), (0.35, 0.2), (0.65, 1.0))))
    m.to("Base Color", m.grime(base, srgb(0x3d3226), 1.3, 0.7))
    m.bump(m.noise(420, 3), 0.35, 0.0012).bump(m.noise(18, 4), 0.30, 0.004)
    # The coarser foot of the wall, painted brown to hide the splashes.
    m = make("plinth", rough=0.96)
    c = m.mix(srgb(0x7d6249), srgb(0x5f4a38), m.ramp(m.noise(2.2, 6), (0.35, 0.0), (0.7, 1.0)))
    c = m.mix(c, srgb(0x9c8a74), m.ramp(m.noise(5.5, 6), (0.63, 0.0), (0.68, 0.8)))                # salts and lost paint
    m.to("Base Color", m.grime(c, srgb(0x231c16), 0.45, 0.95)).bump(m.noise(150, 3), 0.9, 0.0035)
    # Grey Bohemian granite: fine, close-toned grain.
    m = make("stone", rough=0.62)
    speck = m.ramp(m.noise(520, 2), (0.30, srgb(0x6f6f6d)), (0.50, srgb(0x8b8984)), (0.72, srgb(0xa3a099)))
    speck = m.mix(speck, srgb(0x77746c), m.ramp(m.noise(6, 5), (0.35, 0.0), (0.75, 0.7)))
    m.to("Base Color", m.grime(speck, srgb(0x2c2721), 0.5, 0.7)).bump(m.noise(420, 3), 0.25, 0.0008)
    # Brush-painted timber, a few coats old; the cream of an earlier shop shows where it is knocked.
    m = make("paint", rough=0.34, coat_weight=0.25, coat_roughness=0.25)
    c = m.mix(srgb(0x1d3a2c), srgb(0x2f5240), m.ramp(m.noise(4, 5), (0.35, 0.0), (0.7, 1.0)))
    c = m.mix(c, srgb(0x53695a), m.product(m.band((0, 0.1), (1.6, 0.15), (2.6, 0.45)), m.ramp(m.noise(9, 5), (0.4, 0.0), (0.7, 1.0))))
    low = m.band((0, 1.0), (0.46, 0.75), (0.56, 0.55), (0.60, 1.0), (0.64, 1.0), (0.70, 0.35), (1.6, 0.15), (3.0, 0.1))
    chip = m.ramp(m.product(m.noise(31, 7), low), (0.540, 0.0), (0.552, 0.75))
    bare = m.ramp(m.product(m.noise(31, 7), low), (0.575, 0.0), (0.585, 1.0))
    c = m.mix(m.mix(c, srgb(0xa89a76), chip), srgb(0x6d5d4a), bare)
    m.to("Base Color", m.grime(c, srgb(0x3a352c), 1.0, 0.55))
    m.bump(m.noise(36, 3, (14, 14, 1)), 0.10, 0.0010).bump(chip, -0.7, 0.0007)
    m.to("Roughness", m.ramp(m.noise(18, 4), (0.3, 0.26), (0.75, 0.55)))
    # Four firings of one bottle-green glaze, and three tiles from another shop altogether.
    for name, h in (("tile0", 0x123f33), ("tile1", 0x174a3a), ("tile2", 0x0f3a30), ("tile3", 0x1c5241), ("tile-odd", 0x34644a)):
        m = make(name, rough=0.09, coat_weight=0.6, coat_roughness=0.03)
        c = m.mix(srgb(h), srgb(0x0b2a22 if name != "tile-odd" else 0x2b5740), m.ramp(m.noise(30, 4), (0.4, 0.0), (0.75, 0.6)))
        m.to("Base Color", m.grime(c, srgb(0x4b4538), 0.42, 0.75)).bump(m.noise(60, 2), 0.06, 0.0015)
        m.to("Roughness", m.ramp(m.noise(26, 6), (0.35, 0.05), (0.8, 0.5)))
    m = make("grout", srgb(0x8b877b), 0.95)
    m.to("Base Color", m.grime(srgb(0x8b877b), srgb(0x1f1a14), 0.75, 1.0)).bump(m.noise(600, 2), 0.4, 0.0006)
    # Brushed steel where hands and shoes have been.
    m = make("steel", srgb(0xb9bab8), 0.28, 1.0, anisotropic=0.6)
    scuff = m.product(m.ramp(m.noise(34, 6, (0.35, 1, 1.6)), (0.50, 0.0), (0.60, 1.0)), m.band((0.0, 1.0), (0.44, 0.7), (0.52, 0.0)))
    m.to("Roughness", m.mix(m.ramp(m.noise(260, 3, (0.04, 1, 1)), (0.3, 0.36), (0.75, 0.50)), (0.8, 0.8, 0.8), scuff))
    m.to("Base Color", m.grime(m.mix(srgb(0xb9bab8), srgb(0x4d4842), m.product(scuff, 0.75)), srgb(0x4a4338), 0.55, 0.85))
    m = make("alu", srgb(0xa7a9a8), 0.42, 1.0)
    m.to("Roughness", m.ramp(m.noise(60, 5), (0.3, 0.34), (0.75, 0.6)))
    make("brass", srgb(0xb08a45), 0.3, 1.0)
    m = make("zinc", srgb(0x8d9294), 0.55, 0.9)
    m.to("Base Color", m.ramp(m.noise(12, 5), (0.3, srgb(0x5d6264)), (0.7, srgb(0x9fa3a3))))
    m = make("iron", srgb(0x3f3a35), 0.6, 0.6)
    m.to("Base Color", m.mix(srgb(0x4a4038), srgb(0x7a4a2c), m.ramp(m.noise(9, 6), (0.5, 0.0), (0.7, 0.9))))
    m = make("case", srgb(0x4a4642), 0.42, 0.1)
    m.to("Base Color", m.mix(srgb(0x4a4642), srgb(0x857d70), m.ramp(m.noise(8, 6), (0.45, 0.0), (0.8, 0.45))))
    make("sign-case", srgb(0x33363a), 0.4, 0.2)
    m = make("cabinet", srgb(0x8f969a), 0.5)
    m.to("Base Color", m.grime(m.mix(srgb(0x8f969a), srgb(0x767c7e), m.ramp(m.noise(6, 5), (0.4, 0.0), (0.7, 1.0))), srgb(0x3a352e), 0.9, 0.6))
    for name, c, r in (("rubber", 0x141414, 0.7), ("seal", 0x57544d, 0.85), ("black", 0x18181a, 0.45), ("plastic", 0xc9c5ba, 0.5), ("white-cable", 0xc4beb0, 0.6), ("label", 0xdedbd0, 0.4),
                       ("enamel", 0x1f4035, 0.25), ("enamel-in", 0xe6e0d0, 0.4), ("tyre", 0x1b1b1b, 0.85), ("saddle", 0x4b2f20, 0.5), ("bike", 0x274b63, 0.3), ("filter", 0xc58b4a, 0.9), ("paper", 0xe4dfd2, 0.9),
                       ("soil", 0x2a2119, 1.0), ("leaf", 0x33512a, 0.5), ("leaf-dry", 0x8a7a3f, 0.7), ("window-paint", 0xcfc6b2, 0.5), ("home-dark", 0x0c0d10, 0.8), ("curtain", 0x8e8a80, 0.95), ("mat", 0x24211f, 0.98)):
        make(name, srgb(c), r)
    m = make("tape", srgb(0xb9a878), 0.35); see_through(m, 0.55)
    make("dark", (0.004, 0.004, 0.004), 0.9)
    m = make("wood", rough=0.35)
    m.to("Base Color", m.ramp(m.noise(7, 5, (1, 9, 1)), (0.3, srgb(0x5b3a22)), (0.7, srgb(0x8a5d38)))).to("Roughness", m.ramp(m.noise(14, 5), (0.35, 0.25), (0.7, 0.55)))
    glow = 1.0 if night else 0.45
    make("bulb", (0, 0, 0), 0.5, emission_color=(1, 0.78, 0.52, 1), emission_strength=40 * glow)
    make("bulb-warm", (0, 0, 0), 0.5, emission_color=(1, 0.62, 0.32, 1), emission_strength=16 * glow)
    make("neon", (0, 0, 0), 0.3, emission_color=(1, 0.045, 0.10, 1), emission_strength=5 if night else 4)
    make("bead", (0, 0, 0), 0.4, emission_color=(1, 0.50, 0.16, 1), emission_strength=6 if night else 4)
    make("home-lit", (0, 0, 0), 0.5, emission_color=(1, 0.62, 0.32, 1), emission_strength=0.28 if night else 0.02)
    make("curtain-lit", srgb(0xd2b98c), 0.95, emission_color=(1, 0.60, 0.30, 1), emission_strength=0.10 if night else 0.0)
    # Woven acrylic: bleached on top, brown tide marks where water stood, green with algae at the hem.
    for name, h in (("cloth", 0x2a5a3f), ("cloth2", 0xd9d0b4), ("hem", 0x24503a)):
        for under in ("", "-under")[:1 if name == "hem" else 2]:
            m = make(name + under, rough=0.92, sheen_weight=0.3)
            c = m.mix(srgb(h), srgb(0x9a9a84), m.ramp(m.noise(4, 6, (1, 0.35, 1)), (0.35, 0.12 if under else 0.30), (0.8, 0.35 if under else 0.65)))
            tide = m.product(m.ramp(m.noise(1.7, 2), (0.560, 0.0), (0.600, 0.55), (0.615, 0.22), (0.80, 0.15)), m.ramp(m.noise(13, 5), (0.3, 0.4), (0.6, 1.0)))
            c = m.mix(c, srgb(0x4d4027), tide)
            c = m.mix(c, srgb(0x27301c), m.product(m.band((2.28, 0.85), (2.42, 0.35), (2.60, 0.0)), m.ramp(m.noise(17, 6), (0.35, 0.1), (0.65, 1.0))))
            m.to("Base Color", c).bump(m.noise(900, 1), 0.25, 0.0006).bump(m.noise(9, 3), 0.15, 0.004)
            tr = m.node("BsdfTranslucent"); m.link(c, tr.inputs[0])
            mix = m.node("MixShader"); mix.inputs[0].default_value = 0.25
            m.link(m.b.outputs[0], mix.inputs[1]); m.link(tr.outputs[0], mix.inputs[2])
            m.link(mix.outputs[0], m.n["Material Output"].inputs[0])
    make("board", srgb(0x9c7850), 0.45)
    make("lining", srgb(0xb9b09c), 0.8)
    m = make("ceiling", srgb(0x8f897a), 0.9)
    m.to("Base Color", m.mix(srgb(0x8f897a), srgb(0x54462f), m.ramp(m.noise(1.1, 5), (0.5, 0.0), (0.75, 0.7))))
    make("floor", srgb(0x8d877c), 0.35)
    M["mat"].bump(M["mat"].noise(500, 1), 0.8, 0.003)
    glass(make)
    # Lettered acrylic over rows of light modules, one of them failing.
    face, lamps = sign_picture()
    m = make("sign", rough=0.22, coat_weight=0.3)
    t = picture(m, face)
    m.to("Base Color", t.outputs[0])
    if night:
        m.to("Emission Color", m.mix(t.outputs[0], picture(m, lamps).outputs[0], 1.0, "MULTIPLY")).set("Emission Strength", 1.5)
    prints = {"hours": hours_picture(), "poster": ART / "poster-pho.png", "job": job_picture(), "blue": plate_picture("blue", "14", "#1c3f8f"), "red": plate_picture("red", "1187", "#a3231f")}
    prints |= {n: CUT / f"{n}.png" for n in ("stickers-cards", "wifi", "dog", "no-icecream", "pull")}
    for name, path in prints.items():
        m = make(f"print:{name}", rough=0.5)
        t = picture(m, path)
        m.to("Base Color", t.outputs[0])
        if name in ("hours", "poster", "job"):       # paper lets the room's light through
            tr = m.node("BsdfTranslucent"); m.link(t.outputs[0], tr.inputs[0])
            mix = m.node("MixShader"); mix.inputs[0].default_value = 0.45
            m.link(m.b.outputs[0], mix.inputs[1]); m.link(tr.outputs[0], mix.inputs[2]); m.link(mix.outputs[0], m.n["Material Output"].inputs[0])
        elif name not in ("blue", "red"):
            see_through(m, t.outputs[1])
    return M


def see_through(m, alpha):
    clear, mix = m.node("BsdfTransparent"), m.node("MixShader")
    if hasattr(alpha, "links"):
        m.link(alpha, mix.inputs[0])
    else:
        mix.inputs[0].default_value = alpha
    m.link(clear.outputs[0], mix.inputs[1]); m.link(m.b.outputs[0], mix.inputs[2]); m.link(mix.outputs[0], m.n["Material Output"].inputs[0])


def glass(make):
    """A clear sheet that mirrors the street; dust in its corners, breath and hands on it."""
    m = make("glass", (1, 1, 1), 0.0, ior=1.52)
    clear, mirror, mix = m.node("BsdfTransparent"), m.node("BsdfGlossy"), m.node("MixShader")
    mirror.inputs["Roughness"].default_value = 0.004
    clear.inputs[0].default_value = (0.86, 0.91, 0.89, 1)
    f = m.node("Fresnel"); f.inputs[0].default_value = 1.95      # both faces of the pane together
    m.link(f.outputs[0], mix.inputs[0]); m.link(clear.outputs[0], mix.inputs[1]); m.link(mirror.outputs[0], mix.inputs[2])
    ao = m.node("AmbientOcclusion"); ao.inputs["Distance"].default_value = 0.09; ao.samples = 8
    film = m.product(m.ramp(ao.outputs["AO"], (0.5, 0.34), (0.98, 0.014)), m.ramp(m.noise(11, 6), (0.25, 0.3), (0.7, 1.0)))
    # Condensation creeping up from the sill, with runs through it.
    breath = m.product(m.band((0.60, 0.55), (0.80, 0.42), (1.02, 0.10), (1.22, 0.0)), m.ramp(m.noise(5, 6), (0.30, 0.15), (0.62, 1.0)))
    breath = m.product(breath, m.ramp(m.noise(42, 3, (1, 1, 0.05)), (0.40, 0.25), (0.52, 1.0)))
    # Hands beside the handle.
    d = m.node("VectorMath", operation="DISTANCE"); d.inputs[1].default_value = (0.80, 0.21, 1.22); m.link(m.where(), d.inputs[0])
    hand = m.product(m.ramp(d.outputs["Value"], (0.05, 0.30), (0.26, 0.0)), m.ramp(m.noise(31, 5), (0.45, 0.0), (0.62, 1.0)))
    total = m.node("Math", operation="ADD"); more = m.node("Math", operation="ADD")
    m.link(film, total.inputs[0]); m.link(breath, total.inputs[1]); m.link(total.outputs[0], more.inputs[0]); m.link(hand, more.inputs[1])
    dust, through, both, veil = m.node("BsdfDiffuse"), m.node("BsdfTranslucent"), m.node("MixShader"), m.node("MixShader")
    dust.inputs[0].default_value = through.inputs[0].default_value = (*srgb(0xb4b0a6), 1)
    m.link(dust.outputs[0], both.inputs[1]); m.link(through.outputs[0], both.inputs[2])
    m.link(more.outputs[0], veil.inputs[0]); m.link(mix.outputs[0], veil.inputs[1]); m.link(both.outputs[0], veil.inputs[2])
    m.link(veil.outputs[0], m.n["Material Output"].inputs[0])
    b = m.node("Bump"); b.inputs["Strength"].default_value, b.inputs["Distance"].default_value = 0.02, 0.01
    m.link(m.noise(1.6, 1), b.inputs["Height"]); m.link(b.outputs[0], mirror.inputs["Normal"])


def painted(name, w, h, draw):
    """Flat art for the preview, set with Windows' own fonts."""
    import subprocess
    path, script = out / f"{name}.png", out / f"{name}.py"
    text = ("from PIL import Image,ImageDraw,ImageFont,ImageFilter\n"
            f"im=Image.new('RGB',({w},{h}));d=ImageDraw.Draw(im)\nF=lambda n,s:ImageFont.truetype('C:/Windows/Fonts/'+n,s)\n{draw}\nim.save(r'{path}')\n")
    if not path.exists() or not script.exists() or script.read_text(encoding="utf8") != text:
        script.write_text(text, encoding="utf8")
        subprocess.run(["uv", "run", "--with", "pillow", "python", str(script)], check=True, capture_output=True)
    return path


def sign_picture():
    face = painted("art-sign", 2016, 256, "d.rectangle((0,0,2016,256),fill='#7c1614')\n"
                   "d.text((1008,104),'BISTRO NEFRIT',font=F('trebucbd.ttf',150),fill='#f6e7b8',anchor='mm')\n"
                   "d.text((1008,216),'vietnamská kuchyně · polední menu · s sebou',font=F('trebuc.ttf',42),fill='#f6e7b8',anchor='mm')")
    # Two rows of modules shine through as soft spots; the fourth from the right has nearly gone.
    lamps = painted("art-sign-light", 504, 64, "d.rectangle((0,0,504,64),fill='#4a4644')\n"
                    "for i in range(14):\n for y in (18,46):\n  c=(70,58,50) if i==10 else ((205,190,170) if i%5 else (178,168,158))\n  d.ellipse((18+i*36-15,y-13,18+i*36+15,y+13),fill=c)\n"
                    "im=im.filter(ImageFilter.GaussianBlur(9))")
    return face, lamps


def hours_picture():
    return painted("art-hours", 420, 594, "d.rectangle((0,0,420,594),fill='#f4f1e8')\n"
                   "d.text((210,70),'OTEVÍRACÍ DOBA',font=F('arialbd.ttf',40),fill='#1c1c1c',anchor='mm')\nd.line((40,110,380,110),fill='#8f1d1c',width=5)\n"
                   "for i,(a,b) in enumerate([('Po – Čt','10.30 – 21.30'),('Pátek','10.30 – 22.30'),('Sobota','11.30 – 22.30'),('Neděle','zavřeno')]):\n"
                   " d.text((40,170+i*70),a,font=F('arial.ttf',36),fill='#222',anchor='lm');d.text((380,170+i*70),b,font=F('arial.ttf',36),fill='#222',anchor='rm')\n"
                   "d.text((210,520),'Děkujeme za návštěvu',font=F('ariali.ttf',32),fill='#555',anchor='mm')")


def job_picture():
    return painted("art-job", 420, 594, "d.rectangle((0,0,420,594),fill='#f7f3df')\n"
                   "for y,t,s in ((110,'PŘIJMEME',60),(190,'pomocnou sílu',44),(250,'do kuchyně',44),(350,'i na zkrácený',36),(395,'úvazek',36),(500,'Ptejte se u pultu',38)):\n"
                   " d.text((210+(y*7%9)-4,y),t,font=F('segoepr.ttf',s),fill='#1d2f6b',anchor='mm')")


def plate_picture(name, number, colour):
    return painted(f"art-plate-{name}", 300, 240 if name == "blue" else 214, f"w,h=im.size\nd.rectangle((0,0,w,h),fill='{colour}')\nd.rectangle((9,9,w-10,h-10),outline='#efece2',width=5)\n"
                   f"d.text((w/2,h/2+{0 if name == 'blue' else 14}),'{number}',font=F('arialbd.ttf',{130 if name == 'blue' else 96}),fill='#efece2',anchor='mm')\n"
                   + ("" if name == "blue" else "d.text((w/2,38),'ŽIŽKOV',font=F('arialbd.ttf',28),fill='#efece2',anchor='mm')"))


def place(points):
    return [(x, -z, y) for x, y, z in points]


def build(M):
    groups = {}
    for pts, mat, uv, nor in kit.faces:
        groups.setdefault(mat, []).append((place(pts), uv, nor and place(nor)))
    total = 0
    for name, faces in groups.items():
        verts, polys, uvs, normals = [], [], [], []
        for pts, uv, nor in faces:
            i = len(verts)
            verts += pts
            polys.append(range(i, i + len(pts)))
            uvs += uv or [(0, 0)] * len(pts)
            flat = tuple((Vector(pts[1]) - Vector(pts[0])).cross(Vector(pts[2]) - Vector(pts[0])).normalized())
            normals += nor or [flat] * len(pts)
            total += len(pts) - 2
        me = bpy.data.meshes.new(name)
        me.from_pydata(verts, [], polys)
        layer = me.uv_layers.new()
        for i, uv in enumerate(uvs):
            layer.data[i].uv = uv
        me.polygons.foreach_set("use_smooth", [True] * len(polys))
        me.normals_split_custom_set(normals)
        o = bpy.data.objects.new(name, me)
        o.data.materials.append(M[name].m)
        scene.collection.objects.link(o)
    print("triangles", total)


def slab(name, low, high, mat, parent=None):
    """A box in Blender axes."""
    x0, y0, z0 = low
    x1, y1, z1 = high
    v = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    f = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    me = bpy.data.meshes.new(name)
    me.from_pydata(v, [], f)
    o = bpy.data.objects.new(name, me)
    me.materials.append(mat.m)
    scene.collection.objects.link(o)
    return o


def card(name, path, at, size, face="y", light=0.0, uv=(0, 0, 1, 1), rough=0.8, ink=None, fade=None):
    """A picture standing up: `at` its foot and left edge, seen from the street or, with face x, from the left."""
    m = Mat(name, rough=rough)
    t = picture(m, path, extension="EXTEND")
    if ink is None:
        m.to("Base Color", t.outputs[0])
        if light:
            m.to("Emission Color", t.outputs[0]).set("Emission Strength", light)
        if t.image.channels == 4 and t.image.depth == 32:
            see_through(m, t.outputs[1])
    else:
        m.set("Base Color", (*srgb(ink), 1))
        see_through(m, m.product(t.outputs[0], fade if fade is not None else m.ramp(m.noise(16, 6), (0.3, 0.55), (0.6, 0.95))))
    (x, y, z), (w, h), (a, b, c, d) = at, size, uv
    me = bpy.data.meshes.new(name)
    me.from_pydata([(x, y, z), (x + w, y, z), (x + w, y, z + h), (x, y, z + h)] if face == "y" else [(x, y, z), (x, y - w, z), (x, y - w, z + h), (x, y, z + h)], [], [(0, 1, 2, 3)])
    layer = me.uv_layers.new()
    for i, q in enumerate(((a, b), (c, b), (c, d), (a, d))):
        layer.data[i].uv = q
    me.materials.append(m.m)
    o = bpy.data.objects.new(name, me); scene.collection.objects.link(o)
    return o


def stain(x0, x1, z0, z1, y, colour, much=0.6, up=False):
    """Water has run down the wall here."""
    m = Mat("stain", srgb(colour), 0.95)
    s = m.node("SeparateXYZ"); t = m.node("TexCoord"); m.link(t.outputs["Generated"], s.inputs[0])
    edge = m.ramp(s.outputs[0], (0.0, 0.0), (0.42, 1.0), (0.58, 1.0), (1.0, 0.0))
    fall = m.ramp(s.outputs[2], *(((0.0, 0.9), (1.0, 0.0)) if up else ((0.0, 0.0), (0.85, 0.8), (1.0, 1.0))))
    see_through(m, m.product(m.product(edge, fall), m.product(m.ramp(m.noise(19, 5, (1, 1, 0.035)), (0.44, 0.0), (0.70, 1.0)), much)))
    me = bpy.data.meshes.new("stain"); me.from_pydata([(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)], [], [(0, 1, 2, 3)]); me.materials.append(m.m)
    scene.collection.objects.link(bpy.data.objects.new("stain", me))


def lamp(kind, at, energy, colour, size=0.03, size_y=None, aim=None, angle=None):
    d = bpy.data.lights.new("lamp", kind)
    d.energy, d.color = energy, colour
    if kind == "AREA":
        d.shape, d.size, d.size_y = "RECTANGLE", size, size_y
    else:
        d.shadow_soft_size = size
    if angle:
        d.spot_size, d.spot_blend = math.radians(angle), 0.6
    o = bpy.data.objects.new("lamp", d); o.location = at
    o.visible_camera = False
    if aim:
        o.rotation_euler = Vector(aim).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(o)


# Who is in: (picture, left edge, distance from the street, height). None of them twice in a row of shops.
PEOPLE = {
    "a": (("cut-cook", 2.35, 4.45, 1.73), ("cut-diner-back", 1.57, 1.17, 1.28), ("cut-diner-side", 2.20, 1.78, 1.29)),
    "b": (("cut-cook-2", 2.70, 4.40, 1.66), ("cut-diner-6", 2.98, 1.20, 1.33), ("cut-diner-5", 5.02 - 0.1, 1.86, 1.27)),
    "c": (("cut-cook-3", 3.05, 4.40, 1.80), ("cut-diner-7", 1.02, 1.80, 1.17), ("cut-diner-4", 2.62, 1.88, 1.25)),
    "empty": (),
    "shell": (),        # what shows past the furniture: walls, counter and fridge alone
}
CHAIRS = {"a": ((2.42, 2.05, 160), (3.42, 2.44, 194), (4.52, 1.16, 21), (4.98, 2.40, 168)), "b": ((1.88, 1.10, 8), (2.05, 2.42, 172), (3.42, 2.44, 194), (4.52, 1.16, 21)),
          "c": ((2.42, 2.05, 160), (3.42, 2.44, 194), (4.52, 1.16, 21), (4.98, 2.40, 168)), "empty": ((1.92, 1.16, 4), (1.98, 2.36, 183), (3.42, 2.40, 178), (4.62, 1.18, 8), (4.80, 2.40, 175)), "shell": ()}


def room(M, night, who="a"):
    F, on = p.F, 1.0 if night else 0.55
    # Shoulder-high white tiles under sage paint, like the back wall's picture.
    def wall(u, name):
        m = Mat(name, rough=0.3)
        tiles, joint = m.bricks(u, 2, 0.2, 0.2, 0.003, 0xcfc9ba, 0xc3bdac, 0x8c8474)
        paint = m.mix(srgb(0x8d9c70), srgb(0x77865c), m.ramp(m.noise(1.6, 6), (0.35, 0.0), (0.7, 1.0)))
        paint = m.mix(paint, srgb(0x5d5138), m.ramp(m.noise(7, 6, (1, 1, 0.2)), (0.58, 0.0), (0.8, 0.6)))
        above = m.band((1.555, 0.0), (1.56, 1.0))
        m.to("Base Color", m.grime(m.mix(tiles, paint, above), srgb(0x4a4030), 0.9, 0.5)).to("Roughness", m.mix((0.18, 0.18, 0.18), (0.85, 0.85, 0.85), above))
        m.bump(joint, -0.5, 0.002)
        return m
    side, back = wall(1, "room-side"), wall(0, "room-left-back")
    floor = Mat("room-floor", rough=0.3)
    tiles, joint = floor.bricks(0, 1, 0.3, 0.3, 0.004, 0x7d6f5e, 0x6c5f50, 0x3a332a)
    floor.to("Base Color", floor.mix(tiles, srgb(0x3a3128), floor.ramp(floor.noise(2.1, 6), (0.4, 0.0), (0.75, 0.6)))).bump(joint, -0.4, 0.002)
    floor.to("Roughness", floor.ramp(floor.noise(3, 6), (0.35, 0.18), (0.7, 0.5)))
    slab("r-floor", (XL, 0.42, F - 0.1), (XR, YB, F), floor)
    slab("r-left", (XL - 0.1, 0.80, F), (XL, YB, TOP), side); slab("r-right", (XR, 0.4, F), (XR + 0.1, YB, TOP), side)
    if not BAKE:
        slab("r-front-l", (XL, 0.40, F), (0.05, 0.80, TOP), side)
        slab("r-front-r", (p.W, 0.40, F), (XR, 0.46, TOP), side)
    slab("r-ceiling", (XL - 0.1, 0.4, TOP), (XR + 0.1, YB, TOP + 0.1), M["ceiling"])
    slab("rail", (XR - 0.02, 0.5, 1.545), (XR, YB, 1.575), M["wood"])
    card("back", ART / "wide-pho.png", (0.95, YB - 0.01, F), (XR - 0.95, TOP - F), uv=(0.0, -0.05, (XR - 0.95) / 5.0, (TOP - F) / 2.5 - 0.05), rough=0.6)
    slab("r-back-l", (XL, YB - 0.01, F), (0.95, YB + 0.1, TOP), back)
    # The way through to the kitchen.
    card("kitchen", ROOM / "kitchen-door.png", (0.02, YB - 0.04, F), (0.80, 1.95), light=1.1 * on, uv=(0.05, 0, 0.95, 1))
    for low, high in (((-0.06, YB - 0.09, F), (0.02, YB, F + 2.03)), ((0.82, YB - 0.09, F), (0.90, YB, F + 2.03)), ((-0.06, YB - 0.09, F + 1.95), (0.90, YB, F + 2.03))):
        slab("architrave", low, high, M["window-paint"])
    lamp("AREA", (0.42, YB - 0.12, 1.4), 9 * on, (0.80, 0.95, 1.0), 0.7, 1.7, (0, -1, -0.15))
    # Counter in split bamboo, with the lit menu over it.
    slab("counter", (1.35, 3.45, F), (4.90, 3.95, F + 1.02), M["black"])
    card("bamboo", ART / "wide-pho.png", (1.35, 3.445, F), (3.55, 1.02), uv=(0.02, 0.0, 0.73, 0.205), rough=0.45)
    top = slab("counter-top", (1.30, 3.38, F + 1.02), (4.95, 3.99, F + 1.055), M["stone"]); top.modifiers.new("b", "BEVEL").width = 0.006
    slab("menu-case", (1.95, 3.42, 2.10), (4.40, 3.52, 2.90), M["black"])
    card("menu", ROOM / "menu-board.png", (1.975, 3.415, 2.12), (2.40, 0.76), light=0.42 * on, rough=0.3)
    for x in (2.2, 4.15):
        slab("rod", (x - 0.004, 3.465, 2.9), (x + 0.004, 3.473, TOP), M["steel"])
    lamp("AREA", (3.17, 3.40, 2.5), 7 * on, (1.0, 0.93, 0.80), 2.4, 0.75, (0, -1, -0.1))
    # Tubes over the kitchen: one good, one pink and flickering, one dead.
    for i, (c, e, w) in enumerate((((0.86, 1.0, 0.93), 5, 10), ((1.0, 0.55, 0.50), 1.2, 3), ((0.5, 0.5, 0.5), 0.03, 0))):
        x = 1.6 + i * 1.45
        t = Mat(f"tube{i}", (0.6, 0.6, 0.6), 0.4, emission_color=(*c, 1), emission_strength=e * on)
        slab("tube", (x - 0.58, 4.28, 2.86), (x + 0.58, 4.31, 2.89), t); slab("batten", (x - 0.61, 4.26, 2.89), (x + 0.61, 4.33, 2.94), M["plastic"])
        if w:
            lamp("AREA", (x, 4.295, 2.85), w * on, c, 1.15, 0.05, (0, 0, -1))
    # Fridge.
    white = Mat("fridge", srgb(0xb9b9b4), 0.35)
    slab("fridge", (4.98, 2.92, F), (5.58, 3.5, F + 1.98), white); slab("fridge-head", (4.98, 2.90, F + 1.80), (5.58, 2.92, F + 1.98), M["tile-odd"]); slab("fridge-foot", (4.98, 2.91, F), (5.58, 2.92, F + 0.14), M["black"])
    card("bottles", ROOM / "cut-fridge-calm.png", (5.02, 2.912, F + 0.16), (0.52, 1.62), light=0.28, rough=0.15)
    lamp("AREA", (5.28, 2.88, F + 1.0), 3.5, (0.82, 0.92, 1.0), 0.5, 1.5, (0, -1, 0))
    # Paper on the side wall.
    card("calendar", ROOM / "calendar.png", (XR - 0.006, 2.62, 1.62), (0.27, 0.54), face="x")
    card("menu-old", ART / "poster-pho.png", (XR - 0.006, 1.95, 1.70), (0.42, 0.63), face="x")
    # People: cut-out photographs drawn for this, at their true height.
    for name, x, y, high in PEOPLE[who]:
        w, h = bpy.data.images.load(str(CUT / f"{name}.png"), check_existing=True).size
        card(name, CUT / f"{name}.png", (x, y, F), (high * w / h, high))
    if not node("bistro-table-laid", (0, 0, -9)):
        k = shop_kit.Kit()
        for x, y in SEATS:
            shop_life.table(k, x, -y, F)
        kit.faces.extend(k.faces)
    for i, (x, y) in enumerate(SEATS):
        if who != "shell":
            node("bistro-table-laid", (x, y, F), (4, -7, 2)[i])
        lamp("SPOT", (x, y, TOP - 1.30), 95 * on, (1.0, 0.68, 0.40), 0.05, None, (0, 0, -1), 165)
        if who != "shell" and node("bistro-lamp", (x, y, TOP - 0.40)):
            slab("cable", (x - 0.003, y - 0.003, TOP - 0.41), (x + 0.003, y + 0.003, TOP), M["black"])
    for x, y, turn in CHAIRS[who]:
        node("bistro-chair-wood", (x, y, F), turn)
    for name, x, y, turn in (("bistro-counter-till", 4.55, 3.70, 0), ("bistro-coat-stand", 5.28, 2.35, 30), ("bistro-plant-tall", 3.72, 0.92, 0), ("bistro-crates", 1.05, 3.72, 12)):
        node(name, (x, y, F + (1.055 if "till" in name else 0)), turn)
    node("bistro-shelf-bottles", (XR, 3.9, 1.65), 90)
    # Red light from the sign in the window, on whatever is near it.
    lamp("AREA", (2.74, -shop_kit.GG + 0.05, p.F + 1.86), 2.2 * on, (1, 0.10, 0.14), 0.95, 0.12, (0, -1, 0))
    if BAKE:
        # What the window's own lamps throw back into the room, and two spots on the ceiling.
        lamp("AREA", (1.8, 0.86, 2.5), 34, (1, 0.80, 0.56), 3.0, 0.5, (0, 1, -0.55))
        for x in (0.6, 2.6, 4.6):
            lamp("SPOT", (x, 2.9, TOP - 0.05), 60, (1, 0.80, 0.56), 0.05, None, (0, 0.15, -1), 110)
        return
    # The window.
    node("bistro-noodles", (1.86, 0.765, p.S + 0.057), 0)
    for i in range(3):
        x = 1.35 + (p.W - 1.7) * i / 2
        lamp("SPOT", (x, 0.40, p.T - 0.2), 16 * on, (1, 0.8, 0.56), 0.02, None, (0, -0.24, -1), 75)


MODELS = {}


def node(name, at, turn=0):
    """One of the goods agent's models, if it is there yet."""
    if not MODELS and (GOODS / "bistro.glb").exists():
        have = set(bpy.data.objects)
        for file in ("bistro", "bistro-room"):
            bpy.ops.import_scene.gltf(filepath=str(GOODS / f"{file}.glb"))
        for o in set(bpy.data.objects) - have:
            MODELS[o.name] = o
            o.location.z -= 50
            for s in o.material_slots:
                tint(s.material)
    o = MODELS.get(name)
    if not o:
        return False
    c = o.copy(); c.location = at; c.rotation_mode = "XYZ"; c.rotation_euler = (0, 0, math.radians(turn))
    scene.collection.objects.link(c)
    return True


def tint(m):
    """COLOR_0 multiplies the base colour; for the glass it is the whole of it."""
    if m.get("tinted"):
        return
    m["tinted"] = 1
    n, link = m.node_tree.nodes, m.node_tree.links.new
    b = next((x for x in n if x.type == "BSDF_PRINCIPLED"), None)
    if not b or any(x.type in ("VERTEX_COLOR", "ATTRIBUTE") for x in n):
        return
    v = n.new("ShaderNodeVertexColor")
    if b.inputs["Base Color"].links and "glass" not in m.name:
        mix = n.new("ShaderNodeMix"); mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"; mix.inputs[0].default_value = 1
        link(b.inputs["Base Color"].links[0].from_socket, mix.inputs[6]); link(v.outputs[0], mix.inputs[7]); link(mix.outputs[2], b.inputs["Base Color"])
    else:
        link(v.outputs[0], b.inputs["Base Color"]); link(v.outputs[1], b.inputs["Alpha"])


def street(M, night):
    W, T = p.W, p.T
    slab("wall", (-6.6, 0.62, TOP + 0.12), (W + 8.6, 0.7, 14), M["dark"])
    # Mosaic from the game's own scan: pattern in red, relief beside it.
    m = Mat("mosaic", rough=0.75)
    at = m.node("Mapping"); at.inputs["Scale"].default_value = (1 / 1.92,) * 3; m.link(m.where(), at.inputs[0])
    tone, relief = (picture(m, root / "public" / n) for n in ("street-mosaic.webp", "street-mosaic-relief.webp"))
    for t in (tone, relief):
        t.image.colorspace_settings.name = "Non-Color"; m.link(at.outputs[0], t.inputs["Vector"])
    rgb = m.node("SeparateColor"); m.link(tone.outputs[0], rgb.inputs[0])
    c = m.mix(m.ramp(rgb.outputs[0], (0.15, srgb(0x3a3835)), (0.45, srgb(0x6b665e)), (0.75, srgb(0xa89d8a))), srgb(0x9b7a5c), 0.12)
    c = m.mix(c, srgb(0x2a251f), m.ramp(m.noise(1.7, 6), (0.45, 0.0), (0.75, 0.6)))
    c = m.mix(c, srgb(0x16130f), m.ramp(m.noise(38, 1), (0.74, 0.0), (0.76, 0.85)))                   # trodden gum
    d = m.node("VectorMath", operation="DISTANCE"); d.inputs[1].default_value = (0.35, -0.62, 0); m.link(m.where(), d.inputs[0])
    ragged = m.node("Math", operation="ADD"); m.link(d.outputs["Value"], ragged.inputs[0]); m.link(m.product(m.noise(4.5, 5), 0.9), ragged.inputs[1])
    wet = m.ramp(ragged.outputs[0], (0.92, 1.0), (1.02, 0.0))
    m.to("Base Color", m.mix(c, m.mix(c, (0.35, 0.33, 0.30), 1.0, "MULTIPLY"), wet))
    m.to("Roughness", m.mix(m.ramp(m.noise(9, 4), (0.3, 0.55), (0.7, 0.85)), (0.07, 0.07, 0.07), wet))
    nm = m.node("NormalMap"); nm.inputs["Strength"].default_value = 1.6; m.link(relief.outputs[0], nm.inputs["Color"])
    # Its blue holds colour, not height, so the flat normal is put back first.
    split, whole = m.node("SeparateColor"), m.node("CombineColor"); m.link(relief.outputs[0], split.inputs[0])
    m.link(split.outputs[0], whole.inputs[0]); m.link(split.outputs[1], whole.inputs[1]); whole.inputs[2].default_value = 1.0
    m.link(whole.outputs[0], nm.inputs["Color"]); m.link(nm.outputs[0], m.b.inputs["Normal"])
    slab("pavement", (-14, -3.2, -0.3), (W + 14, 0.35, 0), m)
    slab("kerb", (-14, -3.5, -0.3), (W + 14, -3.2, 0.0), M["stone"])
    road = Mat("setts", rough=0.6)
    tiles, joint = road.bricks(0, 1, 0.17, 0.12, 0.012, 0x5c5a57, 0x4a4846, 0x1f1c19, 0.5)
    road.to("Base Color", road.mix(tiles, srgb(0x2f2b27), road.ramp(road.noise(1.2, 6), (0.4, 0.0), (0.7, 0.6)))).bump(joint, -0.9, 0.012).bump(road.noise(40, 3), 0.3, 0.004)
    road.to("Roughness", road.ramp(road.noise(14, 4), (0.35, 0.35), (0.7, 0.7)))
    slab("road", (-40, -12, -0.4), (W + 40, -3.5, -0.12), road)
    # Dirt gathers where wall and pavement meet.
    stain(-6.5, W + 8.6, 0.0, 0.34, -0.047, 0x1e1913, 0.9, True)
    # Houses over the road, for the glass to mirror.
    for i, h in enumerate((0xc9b48a, 0xa8a59b, 0xc99b7c, 0xb7bfae, 0xd8cda8, 0x9d8f86)):
        m = Mat(f"house{i}", rough=0.95)
        panes, frame = m.bricks(0, 2, 2.6, 3.4, 0.82, 0x20262b if not night else 0x0c0e10, 0x4b5964 if not night else 0xffb765, h)
        m.to("Base Color", panes)
        if night:
            glowing = m.ramp(m.noise(0.31, 0), (0.50, 0.0), (0.52, 1.0))
            lit = m.mix((0.0, 0.0, 0.0), m.mix((1.0, 0.55, 0.22), (0.0, 0.0, 0.0), frame), glowing)
            m.to("Emission Color", lit).set("Emission Strength", 1.8)
        slab("house", (-26 + i * 9.5, -25, -0.4), (-26 + i * 9.5 + 9.5, -15, 15 + (i * 37 % 5)), m).visible_diffuse = not night      # its lit windows are for the glass
    # Tags on the foot of the wall, and where one was painted over in the wrong ochre.
    slab("overpaint", (W + 0.62, -0.0235, 1.40), (W + 1.45, -0.020, 1.86), Mat("overpaint", srgb(0xb58a4a), 0.95))
    for n, x, z, w, h, y, c in (("throw", -2.95, 0.06, 1.45, 0.72, -0.047, 0x8f2a26), ("tag0", -1.35, 0.28, 0.80, 0.42, -0.047, 0x17171a), ("tag2", W + 0.75, 0.22, 0.86, 0.44, -0.047, 0xd8d6d0),
                                ("tag1", W + 2.6, 0.30, 0.80, 0.42, -0.047, 0x2769a8), ("tag4", W + 1.78, 0.86, 0.62, 0.31, -0.0635, 0x17171a), ("tag3", W + 0.70, 1.50, 0.44, 0.22, -0.0245, 0x202024),
                                ("tag6", -1.15, 1.22, 0.46, 0.23, -0.0245, 0x2a2a2c), ("tag5", 0.13, 0.42, 0.28, 0.14, -shop_kit.GF * 0 + 0.1748, 0xc9c6bd)):
        card("tag", CUT / f"{n}.png", (x, y, z), (w, h), ink=c, rough=0.6)
    # What is left of flyers, stuck beside the door.
    for x, z, w, h, seed in ((-1.72, 1.36, 0.21, 0.29, 3), (-1.47, 1.44, 0.15, 0.21, 9), (W + 1.90, 1.08, 0.21, 0.29, 5)):
        m = Mat("flyer", srgb((0xd9d4c4, 0xc9b65a, 0xcfcabb)[seed % 3]), 0.95)
        see_through(m, m.ramp(m.noise(13 + seed, 5), (0.47, 0.0), (0.49, 1.0)))
        slab("flyer", (x, -0.0645 if x > 0 else -0.0245, z), (x + w, -0.064 if x > 0 else -0.024, z + h), m)
    # Rain off the sign, the vent, the string course and the awning's ends.
    for x0, x1, z0, z1, c, q in ((W + 0.70, W + 1.10, 1.30, 2.44, 0x2a2118, 0.85), (-0.12, 0.10, 2.9, 3.36, 0x33291d, 0.8), (W - 0.12, W + 0.14, 2.6, 3.36, 0x33291d, 0.8), (-3.0, -2.2, 2.2, 4.0, 0x4a3b28, 0.45),
                                 (W + 1.6, W + 2.9, 2.6, 4.0, 0x4a3b28, 0.4), (-0.42, -0.30, 0.9, 1.36, 0x33291d, 0.4)):
        stain(x0, x1, z0, z1, -0.0238, c, q)
    if night:       # the case leaks a little on to the wall behind it
        lamp("AREA", (W / 2, -0.028, T + 0.375 + p.H / 2), 7, (1, 0.35, 0.25), W - 0.1, p.H - 0.04, (0, 1, 0))
    aboard(M)
    k = shop_kit.Kit()
    node("bistro-pavement-table", (2.30, -1.02, 0), 12)
    node("bistro-chair-metal", (1.78, -1.00, 0), 98); node("bistro-chair-metal", (2.86, -1.16, 0), -70)
    kit.faces.extend(k.faces)


def aboard(M):
    """The day's menu in chalk, on two hinged leaves."""
    if node("bistro-a-board", (-0.62, -0.95, 0), 24):
        return
    leaf = []
    for lean in (1, -1):
        o = slab("leaf", (-0.29, -0.012, 0.03), (0.29, 0.012, 1.02), M["wood"]); o.modifiers.new("b", "BEVEL").width = 0.004
        c = card("chalk", ROOM / "chalk-menu.png", (-0.25, -0.0135, 0.16), (0.50, 0.80), rough=0.85)
        for x in (o, c):
            x.rotation_mode = "XYZ"
        leaf.append((o, c, lean))
    base = bpy.data.objects.new("a-board", None); scene.collection.objects.link(base)
    base.location = (-0.62, -0.95, 0); base.rotation_euler = (0, 0, math.radians(24))
    for o, c, lean in leaf:
        for x in (o, c):
            x.parent = base; x.location = (0, -0.225 * lean, 0); x.rotation_euler = (math.radians(-12) * lean if lean > 0 else math.radians(12), 0, 0)
            if lean < 0:
                x.rotation_euler = (math.radians(12), 0, 0)


def light_street(night):
    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    n = world.node_tree.nodes
    back = n["Background"]
    if night:
        # The last blue of dusk, and sodium lamps on wall brackets.
        back.inputs[0].default_value, back.inputs[1].default_value = (0.030, 0.050, 0.100, 1), 1.0
        g = Mat("lantern", (0, 0, 0), emission_color=(1, 0.72, 0.42, 1), emission_strength=60)
        for x, y, z in ((-6.2, -3.3, 5.2), (9.6, -3.3, 5.2), (-1.0, -14.2, 5.0), (11.0, -14.2, 5.0)):
            lamp("POINT", (x, y, z), 150 if y > -5 else 90, (1, 0.74, 0.47), 0.12)
            slab("lantern", (x - 0.11, y - 0.11, z + 0.14), (x + 0.11, y + 0.11, z + 0.42), g)
    else:
        s = n.new("ShaderNodeTexSky")
        kinds = [e.identifier for e in s.bl_rna.properties["sky_type"].enum_items]
        s.sky_type = next(k for k in ("MULTIPLE_SCATTERING", "NISHITA", "PREETHAM") if k in kinds)
        s.sun_elevation, s.sun_rotation, s.sun_disc = math.radians(44), math.radians(205), False
        world.node_tree.links.new(s.outputs[0], back.inputs[0]); back.inputs[1].default_value = 0.22
        d = bpy.data.lights.new("sun", "SUN"); d.energy, d.angle, d.color = 4.6, 0.0093, (1, 0.94, 0.86)
        o = bpy.data.objects.new("sun", d); o.rotation_euler = (math.radians(46), 0, math.radians(-38)); scene.collection.objects.link(o)


VIEWS = {
    "near": ((1.05, -1.75, 1.62), (1.95, 0.1, 1.42), 62), "mid": ((-1.4, -4.8, 1.65), (1.75, 0, 1.95), 56),
    "far": ((-7.5, -13.0, 1.7), (1.7, 0, 2.9), 40), "door": ((0.95, -1.15, 1.45), (0.62, 0.1, 1.15), 52),
    "sign": ((0.4, -2.2, 2.2), (1.9, 0, 3.15), 55), "foot": ((1.55, -0.95, 0.75), (1.9, 0, 0.42), 55), "right": ((6.2, -3.6, 1.65), (2.9, 0, 1.6), 55),
}


def shoot(hour, names):
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"; prefs.get_devices()
    for d in prefs.devices:
        d.use = d.type == "OPTIX"
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "GPU", samples, True
    scene.cycles.denoiser = "OPTIX"
    scene.cycles.max_bounces, scene.cycles.transparent_max_bounces = 8, 12
    scene.render.resolution_x, scene.render.resolution_y = 1440, 960
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 1.35 if hour == "night" else 0.35
    cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(cam); scene.camera = cam
    cam.data.clip_start = 0.02
    for name in names:
        at, to, fov = VIEWS[name]
        cam.location = at
        cam.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
        cam.data.angle = math.radians(fov)
        scene.render.filepath = str(out / f"{name}-{hour}.png")
        bpy.ops.render.render(write_still=True)


def bake(who):
    """The room seen squarely from the street through the plane where the window display ends:
    light and distance, which native_display.wgsl looks into from any side."""
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"; prefs.get_devices()
    for d in prefs.devices:
        d.use = d.type == "OPTIX"
    r = scene.render
    r.engine = "CYCLES"
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.denoiser = "GPU", samples, True, "OPTIX"
    scene.cycles.max_bounces, scene.cycles.transparent_max_bounces, scene.cycles.sample_clamp_indirect = 10, 12, 8
    r.resolution_x, r.resolution_y, r.pixel_aspect_x, r.pixel_aspect_y = 1024, 1024, 2.0, 1.0      # twice as wide as high
    scene.view_layers[0].use_pass_z = True
    near = -shop_kit.Z_ROOM
    cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera")); scene.collection.objects.link(cam); scene.camera = cam
    wide = XR - XL
    cam.location = ((XL + XR) / 2, near - 8.0, 1.55); cam.rotation_euler = (math.radians(90), 0, 0)
    cam.data.sensor_width, cam.data.lens = wide, 8.0
    cam.data.shift_y = (F0 + wide / 4 - 1.55) / wide
    cam.data.clip_start = 8.0
    r.image_settings.media_type = "MULTI_LAYER_IMAGE" if hasattr(r.image_settings, "media_type") else "IMAGE"
    r.image_settings.file_format = "OPEN_EXR_MULTILAYER"
    r.image_settings.color_depth = "32"
    r.filepath = str(out / f"room-{who}.exr")
    bpy.ops.render.render(write_still=True)


F0 = 0.08       # the foot of the baked picture
for hour in PEOPLE if BAKE else hours:
    night = BAKE or hour == "night"
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    for m in list(bpy.data.materials):
        bpy.data.materials.remove(m)
    MODELS.clear()
    faces = list(kit.faces)
    mats = materials(night)
    room(mats, night, hour if BAKE else "a")
    if not BAKE:
        street(mats, night)
        light_street(night)
    build(mats)
    kit.faces[:] = faces
    if BAKE:
        bake(hour)
    else:
        shoot(hour, [a for a in args if a in VIEWS] or list(VIEWS))
