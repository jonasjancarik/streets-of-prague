"""Packs the graffiti sheet and the scanned wall substances into one BC7 texture array.

    uv run --with numpy --with pillow --with scipy --with etcpak --with texture2ddecoder \\
        python assets/wall-materials/pack.py SCANS [--sheet OUT.png]

SCANS holds NAME_col.jpg, NAME_nor.jpg, NAME_rough.jpg and NAME_disp.jpg at 1K, from Poly
Haven and ambientCG (CC0, listed in assets/SOURCES.md). The array is 1024 square. Every layer
holds two separate pictures, one in red, green and blue alike and one in alpha: BC7 can give
each its own steps then. Three or four unlike pictures in one layer lose half the relief.

    0, 1    public/street-tags.webp, a row of the sheet per picture, its left half above its right
    2 to 9  the substances: brightness against the mean (0.5 is the mean), and roughness, or
            what is left of the paint on wood, or the rust on metal
    10 to 13  relief: slope to the right and slope upwards (0.5 is level)

The order and the scales in metres are repeated in rust/shaders/wall_materials.wgsl.
"""
import argparse
from pathlib import Path

import etcpak
import numpy as np
import texture2ddecoder
from PIL import Image
from scipy.ndimage import gaussian_filter

N = 1024
ROOT = Path(__file__).resolve().parents[2]


def load(scans, name, part, turn=False):
    image = Image.open(scans / f"{name}_{part}.jpg").convert("RGB")
    if image.size != (N, N):  # a 2:1 scan is laid twice, one above the other
        image = image.resize((N, N * image.height // image.width), Image.LANCZOS)
        wide = Image.new("RGB", (N, N))
        for y in range(0, N, image.height):
            wide.paste(image, (0, y))
        image = wide
    a = np.asarray(image, np.float64) / 255
    return np.rot90(a, 1).copy() if turn else a


def tone(a, keep=0.35, strength=1.0):
    """Linear brightness against the mean; clouds as wide as the tile are held back, as they
    are what shows that it repeats. The shader adds its own."""
    linear = np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
    light = linear @ np.array([0.2126, 0.7152, 0.0722])
    broad = gaussian_filter(light, N / 9, mode="wrap")
    light = light / broad ** (1 - keep)
    return 1 + (light / light.mean() - 1) * strength


def slopes(a, strength=1.0, turn=False):
    n = a * 2 - 1
    x, y = n[..., 0], n[..., 1]
    if turn:  # the picture was turned a quarter to the left, and its directions with it
        x, y = -y, x
    z = np.sqrt(np.clip(1 - x * x - y * y, 0.05, 1))
    x, y = x / z * strength, y / z * strength
    return x - x.mean(), y - y.mean()


def fall(height, strength):
    return (
        (np.roll(height, 1, 1) - np.roll(height, -1, 1)) * strength,
        (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * strength,
    )


def ramp(v, low, high):
    t = np.clip((v - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def even(shape, *sizes):
    """Noise that repeats with the tile, between -1 and 1."""
    rng = np.random.default_rng(7)
    v = gaussian_filter(rng.standard_normal(shape), sizes, mode="wrap")
    return v / np.abs(v).max()


def lime(s):
    x, y = slopes(load(s, "Plaster005", "nor"), 0.9)
    return tone(load(s, "Plaster005", "col"), strength=1.25), x, y, 0.62 + (load(s, "Plaster005", "rough")[..., 0] - 0.7) * 1.5


def render(s):
    x, y = slopes(load(s, "white_stucco_02", "nor"), 1.1)
    pits = load(s, "white_stucco_02", "disp")[..., 0]
    shade = 1 + (pits - gaussian_filter(pits, 12, mode="wrap")) * 1.6
    return tone(load(s, "white_stucco_02", "col")) * shade, x, y, load(s, "white_stucco_02", "rough")[..., 0]


def stucco(s):
    x, y = slopes(load(s, "painted_plaster_wall", "nor"), 1.3)
    return tone(load(s, "painted_plaster_wall", "col"), strength=1.2), x, y, load(s, "painted_plaster_wall", "rough")[..., 0] - 0.12


def sandstone(s):
    """The grain of a scanned sandstone under strokes of a mason's chisel, 8 mm apart."""
    x, y = slopes(load(s, "sandstone_cracks", "nor"), 0.42)
    rows, cols = np.mgrid[0:N, 0:N] / N
    wander = even((N, N), 60, 60) * 0.022
    depth = ramp(even((N, N), 22, 5) * 2.4 + 0.35, -0.2, 0.9)
    stroke = np.abs(np.modf((cols * 24 + rows * 104 + wander * 104) % 104)[0] - 0.5) * 2
    chisel = gaussian_filter(stroke * depth, 1.1, mode="wrap")
    a, b = fall(chisel, 1.0)
    grain = tone(load(s, "sandstone_cracks", "col"), strength=0.8)
    return grain * (0.90 + 0.17 * chisel), x + a, y + b, 0.80 + 0.12 * (1 - chisel)


def granite(s):
    colour = load(s, "Granite002A", "col")
    speckle = tone(colour, strength=1.15)
    x, y = slopes(load(s, "Plaster003", "nor"), 0.7)
    a, b = fall(gaussian_filter(speckle, 1.5, mode="wrap"), 0.30)
    # Mica and quartz keep a little of their gloss on a trodden step.
    return speckle, x + a, y + b, np.clip(0.78 - (speckle - 1) * 0.22, 0.4, 0.95)


def painted_wood(s):
    """Grain runs upwards. Alpha is the paint: 1 where it holds, 0 where it is gone."""
    colour = load(s, "wood_peeling_paint_weathered", "col", True)
    x, y = slopes(load(s, "wood_peeling_paint_weathered", "nor", True), 1.6, True)
    bare = colour[..., 0] - colour[..., 2]
    paint = 1 - ramp(gaussian_filter(bare, 0.8, mode="wrap"), 0.03, 0.26)
    a, b = fall(gaussian_filter(paint, 0.9, mode="wrap"), 0.30)
    return tone(colour, 0.2, 0.55), x + a, y + b, paint


def oak(s):
    colour = load(s, "oak_veneer_01", "col")
    pores = load(s, "oak_veneer_01", "rough")[..., 0]
    x, y = slopes(load(s, "oak_veneer_01", "nor"), 2.0)
    a, b = fall(gaussian_filter(-pores, 0.7, mode="wrap"), 0.12)
    return tone(colour, strength=1.7), x + a, y + b, 0.30 + pores * 0.55


def metal(s):
    """Dull sheet with its patina. Alpha is the rust: 0 clean, 1 eaten."""
    colour = load(s, "PaintedMetal009", "col")
    eaten = ramp(gaussian_filter(colour[..., 0] - colour[..., 1], 1.2, mode="wrap"), 0.02, 0.24)
    x, y = slopes(load(s, "Metal038", "nor"), 1.5)
    u, v = slopes(load(s, "PaintedMetal009", "nor"), 0.8)
    a, b = fall(gaussian_filter(eaten, 1.0, mode="wrap"), -0.22)
    return tone(load(s, "Metal038", "col"), strength=1.5), x + u * 0.5 + a, y + v * 0.5 + b, eaten


SUBSTANCES = [lime, render, stucco, sandstone, granite, painted_wood, oak, metal]
RELIEF = [lime, render, sandstone, painted_wood]


def pair(grey, alpha):
    return np.stack([np.clip(v, 0, 1) for v in (grey, grey, grey, alpha)], -1)


def graffiti():
    sheet = np.asarray(Image.open(ROOT / "public/street-tags.webp").convert("RGBA"), np.float64)[..., 0] / 255
    assert sheet.shape == (1536, 2048)
    rows = [np.concatenate([r[:, :1024], r[:, 1024:]]) for r in np.split(sheet, 3)]
    return [pair(rows[0], rows[1]), pair(rows[2], np.zeros((N, N)))]


def smaller(a):
    return (a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2]) / 4


def encoder():
    p = etcpak.BC7CompressBlockParams()
    p.init_linear_weights()
    p.m_perceptual = False
    p.m_uber_level = 4
    p.m_max_partitions = 64
    p.m_try_least_squares = True
    p.m_weights = [1, 1, 1, 3]  # alpha counts as much as the three alike together
    return p


def bc7(a, params):
    """The blocks of a layer, and its noise as a share of what the picture varies."""
    side = a.shape[0]
    pad = -side % 4
    b = np.round(np.pad(a, ((0, pad), (0, pad), (0, 0)), "edge") * 255).astype(np.uint8)
    # Red and blue are alike, so their order does not matter.
    data = etcpak.compress_bc7(b.tobytes(), side + pad, side + pad, params)
    shown = np.frombuffer(texture2ddecoder.decode_bc7(data, side + pad, side + pad), np.uint8).reshape(b.shape)
    error = ((shown.astype(float) - b) ** 2).mean((0, 1))
    return data, np.sqrt(error / np.maximum(b.astype(float).var((0, 1)), 1))[[1, 3]]


def main():
    args = argparse.ArgumentParser()
    args.add_argument("scans", type=Path)
    args.add_argument("--sheet", type=Path)
    o = args.parse_args()
    made = {f: f(o.scans) for f in SUBSTANCES}
    layers = graffiti()
    layers += [pair(made[f][0] * 0.5, made[f][3]) for f in SUBSTANCES]
    layers += [pair(made[f][1] * 0.5 + 0.5, made[f][2] * 0.5 + 0.5) for f in RELIEF]
    names = ["tags", "throw-ups"] + [f.__name__ for f in SUBSTANCES] + [f"{f.__name__} relief" for f in RELIEF]
    data, params = bytearray(), encoder()
    for name, a in zip(names, layers):
        level = a
        while True:
            blocks, noise = bc7(level, params)
            if level is a:
                print(f"{name:20} mean {a.mean((0, 1))[[1, 3]].round(3)} spread {a.std((0, 1))[[1, 3]].round(3)} noise {noise.round(2)}")
            data += blocks
            if level.shape[0] == 1:
                break
            level = smaller(level)
    path = ROOT / "rust/assets/wall-materials.bc7"
    path.write_bytes(data)
    print(path, len(data), "bytes,", len(layers), "layers")
    # Cards without block compression, and the web build, read the same layers at half size.
    small = [np.round(smaller(a) * 255).astype(np.uint8) for a in layers]
    Image.fromarray(np.concatenate(small)).save(ROOT / "rust/assets/wall-materials.webp", quality=88, method=6, exact=True)
    print((ROOT / "rust/assets/wall-materials.webp").stat().st_size, "bytes at half size")
    if o.sheet:
        rows = [np.concatenate([a[:400, :400, 1], a[:400, :400, 3]], 1) for a in layers[2:]]
        Image.fromarray((np.concatenate(rows) * 255).astype(np.uint8)).save(o.sheet)


main()
