"""Cuts generated people and things out of their magenta ground.

  uv run --with pillow --with numpy --with scipy python assets/facades/shop-cut.py IN_DIR OUT_DIR [name ...]
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

source, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
for path in sorted(source.glob("cut-*.png")):
    if len(sys.argv) > 3 and path.stem not in sys.argv[3:]:
        continue
    c = np.asarray(Image.open(path).convert("RGB")).astype("f4") / 255
    ground = np.median(np.concatenate([c[:8].reshape(-1, 3), c[-8:].reshape(-1, 3)]), 0)
    away = np.linalg.norm(c - ground, axis=2)
    alpha = np.clip((away - 0.16) / 0.30, 0, 1)
    # Only the largest thing in the picture; then what magenta has bled into its edge.
    label, n = ndimage.label(alpha > 0.5)
    if n > 1:
        big = np.bincount(label.ravel())[1:]
        alpha *= ndimage.binary_dilation(np.isin(label, 1 + np.flatnonzero(big > big.max() * 0.02)), iterations=2)
    spill = np.clip(np.minimum(c[..., 0], c[..., 2]) - c[..., 1] * 1.08, 0, 1) * (ndimage.binary_dilation(alpha < 0.98, iterations=5))
    c = c - spill[..., None] * np.array([1, 0, 1])
    ys, xs = np.nonzero(alpha > 0.4)
    box = xs.min(), ys.min(), xs.max() + 1, ys.max() + 1
    im = Image.fromarray((np.dstack([np.clip(c, 0, 1), alpha]) * 255 + 0.5).astype("u1")).crop(box)
    im.save(out / path.name)
    print(path.stem, im.size, round(im.width / im.height, 3))
