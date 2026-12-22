"""Pack the scanned surfaces of the street props into two sheets of 4 by 4 tiles.

  uv run --with numpy --with pillow python -I assets/street-props/materials.py SCANS OUT

SCANS holds one folder per scan (assets/SOURCES.md names them), OUT gets
street-materials-a.webp: colour as a ratio to the scan's own mean, half being 1, darker in
the joints and pores, with roughness in alpha, and street-materials-b.webp: the normal's x
and y. compress.py makes the game's copy of both. Each tile is 448 px with 32 px of its own repeat around it,
so that mip levels don't bleed. TILES is the order that `scan` in props.wgsl counts. The
last two places hold the chalked menus of the pavement boards, squared up, as the root of
their colour (`menu` in props.wgsl).
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image

# name: folder, where the relief comes from if elsewhere, how strong the colour, the relief,
# and the roughness to centre on (None keeps the scan's)
TILES = [
    ("coat", "painted-steel", None, 1.0, 0.5, 0.45),
    ("zinc", "Metal038", None, 1.5, 0.8, 0.46),
    ("plastic", "Plastic018B", None, 0.9, 0.9, 0.50),
    ("rubber", "Rubber001", None, 0.35, 1.0, 0.88),
    ("timber", "ph_plywood", None, 1.0, 1.0, 0.82),
    ("rust", "ph_rust_coarse_01", None, 0.75, 1.0, 0.92),
    ("sand", "ph_dense_sand", None, 1.0, 1.0, 0.95),
    ("granite", "Granite002A", "ph_brushed_concrete", 0.8, 0.9, 0.80),
    ("concrete", "ph_brushed_concrete", None, 1.0, 1.0, 0.90),
    ("cloth", "Fabric030", None, 1.0, 1.0, 0.92),
    ("card", "Cardboard002", None, 1.0, 1.0, 0.85),
    ("chips", "Chipboard007", None, 1.0, 1.0, 0.85),
    ("steel", "Metal009", None, 1.6, 1.0, 0.45),
    ("scratches", "Metal007", None, 0.35, 1.0, 0.45),
]
S, PAD = 448, 32
srgb = lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def read(folder, kind, mode="RGB"):
    if folder == "painted-steel":  # already in the game, as detail round a half grey
        own = Path(__file__).resolve().parents[2] / "public/painted-steel.webp"
        c = np.asarray(Image.open(own).convert("RGB").resize((S, S), Image.LANCZOS), "f4") / 255
        h = c.mean(2)
        if kind == "NormalGL":
            dx, dy = np.roll(h, -1, 1) - np.roll(h, 1, 1), np.roll(h, 1, 0) - np.roll(h, -1, 0)
            return np.dstack([0.5 - dx, 0.5 - dy, np.ones_like(h)])
        return None if kind == "AmbientOcclusion" else 1 - h if kind == "Roughness" else c
    found = sorted(Path(sys.argv[1], folder).glob(f"*_{kind}.jpg"))
    return None if not found else np.asarray(Image.open(found[0]).convert(mode).resize((S, S), Image.LANCZOS), "f4") / 255


def lowpass(a, sigma):
    """A wrapped blur, by way of the spectrum."""
    k = np.exp(-2 * (np.pi * sigma) ** 2 * (np.fft.fftfreq(S)[:, None] ** 2 + np.fft.fftfreq(S)[None] ** 2))
    return np.stack([np.fft.ifft2(np.fft.fft2(a[..., i]) * k).real for i in range(a.shape[2])], 2)


sheets = [np.full((2048, 2048, 4), 0.5, "f4") for _ in range(2)]
for at, (name, folder, relief, colour, bump, middle) in enumerate(TILES):
    c = srgb(read(folder, "Color"))
    # Broad stains would show the repeat, so most of them go.
    light = c.mean(2, keepdims=True)
    hue = c / np.maximum(light, 1e-3)
    level = light / (0.30 * light.mean() + 0.70 * np.maximum(lowpass(light, 45), 1e-3))
    c = level / level.mean() * (1 + 0.45 * (hue / hue.mean((0, 1)) - 1))
    c = 1 + colour * (c - 1)
    r = read(folder, "Roughness", "L")
    r = middle + (r - r.mean()) * min(1, 0.11 / max(1e-3, r.std()))
    n = read(relief or folder, "NormalGL") * 2 - 1
    n[..., :2] = (n[..., :2] - n[..., :2].mean((0, 1))) * bump
    o = read(relief or folder, "AmbientOcclusion", "L")
    o = np.ones((S, S), "f4") if o is None else o
    c = c * (0.2 + 0.8 * o[..., None])
    a = np.dstack([np.clip(c / 2, 0, 1), np.clip(r, 0, 1)])
    b = np.dstack([np.clip(n[..., 0] / 2 + 0.5, 0, 1), np.clip(n[..., 1] / 2 + 0.5, 0, 1), np.full((S, S), 0.5), np.ones((S, S))])
    y, x = at // 4 * 512, at % 4 * 512
    for sheet, tile in zip(sheets, (a, b)):
        sheet[y:y + 512, x:x + 512] = np.pad(tile, ((PAD, PAD), (PAD, PAD), (0, 0)), "wrap")
    print(f"{at:2} {name:9} colour spread {c.std():.3f}, roughness {r.min():.2f} to {r.max():.2f}, relief {np.abs(n[..., :2]).mean():.3f}")
for at, name in enumerate(("menu-pub", "menu-cafe")):
    art = Image.open(Path(__file__).parent / "art" / f"{name}.webp").convert("RGB").resize((S + 48, S + 48), Image.LANCZOS)
    c = np.sqrt(srgb(np.asarray(art, "f4") / 255))
    x = 1024 + 512 * at
    sheets[0][1536:, x:x + 512] = np.pad(np.dstack([c, np.full(c.shape[:2], 0.9, "f4")]), ((8, 8), (8, 8), (0, 0)), "edge")
for sheet, name in zip(sheets, "ab"):
    out = Path(sys.argv[2], f"street-materials-{name}.webp")
    Image.fromarray((sheet * 255 + 0.5).astype("u1"), "RGBA").save(out, quality=88, alpha_quality=88, exact=True, method=6)
    print(out.name, out.stat().st_size, "bytes")
