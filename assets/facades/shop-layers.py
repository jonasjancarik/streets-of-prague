"""Packs what the shopfronts are made of into rust/assets/shop-layers-v1.webp: a grid of
1024 px squares that the game loads as one texture array.

  uv run --with pillow --with numpy python assets/facades/shop-layers.py SCANS ROOMS GOODS

SCANS holds the unpacked ambientCG sets (CC0, see assets/SOURCES.md), ROOMS the baked rooms from
shop-room-pack.py, GOODS the shop goods' pictures (public/shop-goods).
Even layers: colour divided by its own mean and halved, with roughness in alpha. Odd layers:
slope across in alpha and up in green, wear (bare wood, chips) in red and blue.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

S, SIDE = 1024, 1024
scans, rooms, goods = map(Path, sys.argv[1:4])
root = Path(__file__).resolve().parents[2]


def scan(name, part, mode="RGB"):
    return np.asarray(Image.open(scans / name / f"{name}_1K-JPG_{part}.jpg").convert(mode).resize((S, S), Image.LANCZOS)).astype("f4") / 255


def linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def surface(colour, rough):
    """How the colour varies about its mean, so the shop can choose the paint."""
    c = linear(colour)
    rel = c / c.reshape(-1, 3).mean(0) * 0.5
    grey = rel.mean(-1, keepdims=True)
    return np.dstack([srgb(grey + (rel - grey) * 0.6), rough])


def slope(normal, wear):
    # Colour layers are stored sRGB; undo that for the numbers in this one.
    return np.dstack([srgb(wear), srgb(normal[..., 1]), srgb(wear), normal[..., 0]])


def smooth(a, lo, hi):
    t = np.clip((a - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


L = []
whole, worn = scan("PaintedWood009A", "Color"), scan("PaintedWood009B", "Color")
bare = smooth(np.abs(whole - worn).max(-1), 0.10, 0.28)
L += [surface(whole, scan("PaintedWood009A", "Roughness", "L")), slope(scan("PaintedWood009A", "NormalGL"), bare)]
L += [surface(scan("Metal009", "Color"), scan("Metal009", "Roughness", "L")), slope(scan("Metal009", "NormalGL"), scan("SurfaceImperfections013", "Opacity", "L"))]
L += [surface(scan("Fabric066", "Color"), scan("Fabric066", "AmbientOcclusion", "L")), slope(scan("Fabric066", "NormalGL"), scan("Fabric066", "Displacement", "L"))]
c = scan("PaintedMetal012", "Color")
chips = scan("PaintedMetal012", "Metalness", "L")
chips = np.maximum(smooth(0.62 - c.mean(-1), 0.0, 0.2), chips)
L += [surface(c, scan("PaintedMetal012", "Roughness", "L")), slope(scan("PaintedMetal012", "NormalGL"), chips)]


def crackle(cells=34, seed=5):
    """Craquelure of old glaze: the borders of random cells, seamless."""
    rng = np.random.default_rng(seed)
    pts = (np.stack(np.meshgrid(np.arange(cells), np.arange(cells)), -1) + rng.random((cells, cells, 2))) / cells
    y, x = np.mgrid[0:S, 0:S] / S
    bend = 0.004 * np.sin(x * 61 + 9 * np.sin(y * 12.566)) + 0.004 * np.sin(y * 43.98)
    x, y = x + bend, y + bend[::-1]
    i, j = np.floor(x * cells).astype(int), np.floor(y * cells).astype(int)
    d = np.full((2, S, S), 9.0)
    for a in range(-2, 3):
        for b in range(-2, 3):
            q = pts[(j + b) % cells, (i + a) % cells]
            r = np.hypot(q[..., 0] + (i + a) // cells - x, q[..., 1] + (j + b) // cells - y)
            d[1] = np.where(r < d[0], d[0], np.minimum(d[1], r))
            d[0] = np.minimum(d[0], r)
    line = 1 - smooth((d[1] - d[0]) * cells, 0.01, 0.05)
    return line


mark = lambda n: scan(n, "Opacity", "L")
grey3 = lambda a: np.dstack([srgb(a)] * 3)
L += [np.dstack([grey3(mark("Fingerprints007")), mark("SurfaceImperfections011")]), np.dstack([grey3(crackle()), mark("SurfaceImperfections014")])]


def ware(family):
    base, orm, nor = (np.asarray(Image.open(goods / f"{family}{q}.webp").convert("RGB").resize((S, S), Image.LANCZOS)).astype("f4") / 255 for q in ("", "-orm", "-normal"))
    return [np.dstack([base, orm[..., 1]]), slope(nor, orm[..., 2])]


L += ware("bistro")
for who in ("a", "b", "c", "empty", "shell"):
    L.append(np.asarray(Image.open(rooms / f"room-{who}.png").convert("RGBA")).astype("f4") / 255)
# Then four for each other trade: its goods, its room, and that room with nobody in it.
for family in ("books", "pharmacy"):
    L += ware(family)
    for q in ("", "-shell"):
        L.append(np.asarray(Image.open(root / f"assets/shop-goods/rooms/room-{family}{q}.webp").convert("RGBA")).astype("f4") / 255)
assert all(a.shape == (S, S, 4) for a in L)
grid = np.zeros((SIDE * -(-len(L) // 4), SIDE * 4, 4), "u1")
for i, a in enumerate(L):
    grid[i // 4 * S:i // 4 * S + S, i % 4 * S:i % 4 * S + S] = (np.clip(a, 0, 1) * 255 + 0.5).astype("u1")
print(len(L), "layers")
path = root / "rust/assets/shop-layers-v1.webp"
Image.fromarray(grid).save(path, quality=84, exact=True, method=4, alpha_quality=92)
print(path, path.stat().st_size)
Image.fromarray(grid[..., :3]).resize((1024, 1024)).save(scans.parent / "layers.jpg")
Image.fromarray(grid[..., 3]).resize((1024, 1024)).save(scans.parent / "layers-a.jpg")
