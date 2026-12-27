"""Packs the surfaces of the metro stations into one BC7 texture array.

    uv run --with numpy --with pillow --with scipy --with etcpak \\
        python assets/metro-materials/pack.py [--sheet OUT.png]

The pictures/ were drawn by an image generator, perpendicular and evenly lit:
scripts/generate-art.mjs with prompts.json draws others. Each is made to repeat, and turned into two layers of 1024 square:

    2k      colour against the mean (0.5 is the mean), and in alpha how dull it is (0.5 is usual)
    2k + 1  relief: slope along the columns in red, green and blue, along the rows in alpha
    22      dirt on walls (runs of water, soot), and in alpha smears on polished things
    23      marks on floors (chewing gum, soles), and in alpha soft clouds

The order and the sizes in metres are repeated in rust/crates/sop-metro/src/station.wgsl.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import etcpak
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

N = 1024
ROOT = Path(__file__).resolve().parents[2]


def blur(a, s):
    return gaussian_filter(a, (s, s, 0) if a.ndim == 3 else s, mode="wrap")


def load(folder, name):
    """In linear light, repeating: what lies beyond one border fades into the other."""
    a = np.asarray(Image.open(folder / f"{name}.webp").convert("RGB"), np.float64) / 255
    a = np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
    for _ in range(2):
        lap = a.shape[0] - N
        t = np.linspace(0, 1, lap)[:, None, None]
        t = t * t * (3 - 2 * t)
        mean = a.mean((0, 1))
        # Divided by the root of the squares, a blend keeps the contrast of its halves.
        edge = ((a[:lap] - mean) * t + (a[N:] - mean) * (1 - t)) / np.sqrt(t * t + (1 - t) ** 2) + mean
        a = np.concatenate([edge, a[lap:N]]).clip(0, 1).transpose(1, 0, 2)
    return a


def even(a, keep):
    """Holds back clouds as wide as the tile, which show that it repeats."""
    wide = blur(a, N / 10)
    return a / (wide / wide.mean((0, 1))) ** (1 - keep)


def light(a):
    return a @ np.array([0.2126, 0.7152, 0.0722])


def fall(h):
    """Slopes of a height: positive where the surface faces to greater columns and rows."""
    return (np.roll(h, 1, 1) - np.roll(h, -1, 1)) / 2, (np.roll(h, 1, 0) - np.roll(h, -1, 0)) / 2


def ramp(v, a, b):
    t = ((v - a) / (b - a)).clip(0, 1)
    return t * t * (3 - 2 * t)


# name: clouds kept, contrast, colourfulness, widths of the relief with their weights, and
# how brightness changes the dullness.
KINDS = [
    ("granite", 0.3, 1.0, 0.8, [(0.7, 1.0)], -0.10),
    ("marble", 0.6, 0.85, 1.0, [(1.0, 1.0)], -0.10),
    ("redstone", 0.4, 0.9, 0.8, [(1.0, 1.0)], 0.12),
    ("darkstone", 0.4, 0.6, 0.8, [(1.0, 1.0)], -0.10),
    ("concrete", 0.5, 1.15, 1.0, [(0.7, 1.0), (3.0, 2.0)], 0.2),
    ("plaster", 0.5, 1.4, 1.0, [(0.8, 1.0), (4.0, 3.0)], 0.1),
    ("trackbed", 0.4, 1.0, 1.0, [(0.8, 1.0), (3.0, 2.5)], 0.35),
    ("paint", 0.4, 1.25, 0.6, [(0.8, 1.0), (3.0, 1.5)], 0.5),
    ("rubber", 0.4, 1.1, 0.6, [(0.8, 1.0)], 0.35),
    ("steel", 0.5, 1.2, 0.4, [(0.7, 1.0)], 0.45),
    ("wood", 0.5, 1.0, 1.0, [(0.8, 1.0)], -0.25),
]


def material(folder, k):
    name, keep, contrast, chroma, relief, dull = k
    a = even(load(folder, name), keep)
    a /= a.mean((0, 1))
    y = light(a)
    grey = y[..., None]
    a = (grey + (a - grey) * chroma)
    a = (1 + (a - 1) * contrast).clip(0, 2)
    x = v = 0
    for s, w in relief:
        h = gaussian_filter(np.log(y.clip(0.02, None)), s, mode="wrap") - gaussian_filter(np.log(y.clip(0.02, None)), s * 8, mode="wrap")
        dx, dv = fall(h)
        scale = w / max(np.sqrt((dx * dx + dv * dv).mean()), 1e-6)
        x, v = x + dx * scale, v + dv * scale
    size = 0.22 / np.sqrt((x * x + v * v).mean())
    fine = (y - gaussian_filter(y, 24, mode="wrap")) / max((y - gaussian_filter(y, 24, mode="wrap")).std(), 1e-6)
    rough = 0.5 + (fine.clip(-3, 3) / 3) * dull
    return [np.dstack([a / 2, rough]), np.dstack([x * size / 2 + 0.5] * 3 + [v * size / 2 + 0.5])]


def dirt(folder):
    s = light(even(load(folder, "streaks"), 0.6))
    s = (1 - s / np.quantile(s, 0.8)).clip(0, 1)
    m = np.sqrt(light(load(folder, "smudges")))
    m = (m - np.quantile(m, 0.2)) / (np.quantile(m, 0.995) - np.quantile(m, 0.2))
    t = light(even(load(folder, "traffic"), 0.3))
    t = (1 - t / np.quantile(t, 0.6)).clip(0, 1)
    rng = np.random.default_rng(3)
    c = sum(gaussian_filter(rng.standard_normal((N, N)), w, mode="wrap") * w * g for w, g in [(90, 1), (40, 0.6), (14, 0.3)])
    c = (c - c.mean()) / c.std() / 5 + 0.5
    s, t = (s / np.quantile(s, 0.995)).clip(0, 1), (t / np.quantile(t, 0.996)).clip(0, 1)
    return [np.dstack([s] * 3 + [m]), np.dstack([t] * 3 + [c])]


def levels(a):
    out = []
    while True:
        out.append((a * 255 + 0.5).clip(0, 255).astype(np.uint8))
        if a.shape[0] == 1:
            return out
        a = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def blocks(p):
    n = p.shape[0]
    if n < 4:
        p = np.tile(p, (4 // n, 4 // n, 1))
        n = 4
    return etcpak.compress_bc7(np.ascontiguousarray(p).tobytes(), n, n, etcpak.BC7CompressBlockParams())


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--sheet", type=Path)
    o = args.parse_args()
    pictures = Path(__file__).parent / "pictures"
    with ThreadPoolExecutor(6) as pool:
        made = list(pool.map(lambda k: material(pictures, k), KINDS))
        layers = [layer for pair in made for layer in pair] + dirt(pictures)
        chains = [levels(layer.clip(0, 1)) for layer in layers]
        packed = list(pool.map(blocks, [p for c in chains for p in c]))
    (ROOT / "rust/assets/metro-materials.bc7").write_bytes(b"".join(packed))
    small = np.concatenate([c[1] for c in chains])
    Image.fromarray(small, "RGBA").save(ROOT / "rust/assets/metro-materials.webp", lossless=False, quality=88, alpha_quality=90, method=6, exact=True)
    if o.sheet:
        rows = [np.concatenate([np.concatenate([c[1][..., :3], c[1][..., 3:].repeat(3, 2)], 1) for c in chains[i : i + 4]], 1) for i in range(0, len(chains), 4)]
        Image.fromarray(np.concatenate(rows)).resize((2048, 1536)).save(o.sheet)


main()
