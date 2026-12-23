"""The planting of front gardens: sixteen cut-out photographs of leaves and flowers.

  uv run --with pillow --with numpy python assets/street-ads/plants.py --pictures DIR [--preview FILE]

Cells of 512 px with transparency, the lowest third of rust/assets/street-ads-b.webp (slots
104 to 119 of the street props), in the order of plants-prompts.json. DIR holds the pictures
drawn from it on flat blue, or red for the violet one, which is keyed out here. Run
assets/street-props/compress.py afterwards.
"""
import argparse, json
from pathlib import Path
import numpy as np
from PIL import Image

here = Path(__file__).resolve().parent
p = argparse.ArgumentParser()
p.add_argument("--pictures", required=True)
p.add_argument("--preview")
o = p.parse_args()
CELL = 512
NAMES = list(json.loads((here / "plants-prompts.json").read_text(encoding="utf8")))
assert len(NAMES) == 16


def cut(name):
    """Take the flat colour out, and what it threw onto the edges."""
    a = np.asarray(Image.open(Path(o.pictures) / f"{name}.png").convert("RGB")).astype("f4") / 255
    k = 0 if name == "lavender" else 2
    others = np.maximum(a[..., (k + 1) % 3], a[..., (k + 2) % 3])
    spill = a[..., k] - others
    alpha = np.clip((1 - spill / np.percentile(spill, 95) - 0.12) / 0.70, 0, 1)
    a[..., k] = np.minimum(a[..., k], others)
    a = np.clip(a / np.maximum(alpha, 0.4)[..., None], 0, 1) * np.where(alpha > 0.4, 1, 0.8)[..., None]
    if name == "thuja":  # of the darker sort
        a *= (0.76, 0.80, 0.95)
    im = Image.fromarray((np.dstack([a, alpha]) * 255).astype("u1"), "RGBA")
    # What grows from the ground keeps its foot in the middle of the lower edge.
    x0, y0, x1, y1 = im.getchannel("A").point(lambda v: 255 * (v > 60)).getbbox()
    if name not in ("hosta", "fern"):
        im = im.crop((x0, y0, x1, y1))
    return im


low = Image.new("RGBA", (4 * CELL, 4 * CELL))
for i, name in enumerate(NAMES):
    # Colour under half-clear pixels is weighed by their cover, or edges would go dark.
    im = np.asarray(cut(name)).astype("f4") / 255
    im[..., :3] *= im[..., 3:]
    im = np.dstack([np.asarray(Image.fromarray(im[..., c]).resize((508, 508), Image.LANCZOS)) for c in range(4)])
    im[..., :3] /= np.maximum(im[..., 3:], 0.02)
    low.paste(Image.fromarray((im.clip(0, 1) * 255).round().astype("u1"), "RGBA"), (i % 4 * CELL + 2, i // 4 * CELL + 2))
# Colour runs out under the clear parts, or the small levels would mix in black.
a = np.asarray(low).astype("f4") / 255
f = np.fft.fftfreq(CELL)[:, None] ** 2 + np.fft.rfftfreq(CELL)[None] ** 2
for i in range(16):
    x, y = i % 4 * CELL, i // 4 * CELL
    c = a[y:y + CELL, x:x + CELL]
    rgb, w = c[..., :3] * c[..., 3:], c[..., 3:]
    fill, seen = rgb.copy(), w.copy()
    for sigma in (2, 6, 20, 60):
        g = np.exp(-2 * (np.pi * sigma) ** 2 * f)[..., None]
        blur = lambda v: np.maximum(np.fft.irfft2(np.fft.rfft2(v, axes=(0, 1)) * g, axes=(0, 1)), 0).astype("f4")
        k = np.clip(1 - seen, 0, 1)
        fill, seen = fill + k * blur(rgb), seen + k * blur(w)
    c[..., :3] = np.where(w > 0.98, c[..., :3], fill / np.maximum(seen, 1e-4))
low = Image.fromarray((a.clip(0, 1) * 255).round().astype("u1"), "RGBA")
path = here.parents[1] / "rust/assets/street-ads-b.webp"
whole = Image.new("RGBA", (2048, 6144))
whole.paste(Image.open(path).convert("RGBA").crop((0, 0, 2048, 4096)), (0, 0))
whole.paste(low, (0, 4096))
new = path.with_suffix(".new")
whole.save(new, "WEBP", quality=90, alpha_quality=95, method=6, exact=True)
new.replace(path)
if o.preview:
    back = Image.new("RGBA", low.size, (120, 124, 128, 255))
    back.alpha_composite(low)
    back.convert("RGB").save(o.preview, quality=88)
print(path.stat().st_size, "bytes")
