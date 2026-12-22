"""Packs the baked rooms of shop-kit.py for the art sheet: light in RGB, distance in alpha.

  uv run --with OpenEXR --with numpy --with pillow python assets/facades/shop-room-pack.py IN_DIR OUT_DIR

Alpha 1 lies in the plane where the window display ends (0.80 m in), 0 lies DEEP metres behind it.
"""
import sys
from pathlib import Path

import numpy as np
import OpenEXR
from PIL import Image

NEAR, DEEP, WHITE = 8.0, 4.4, 1.6
for path in sorted(Path(sys.argv[1]).glob("room-*.exr")):
    with OpenEXR.File(str(path)) as f:
        channels = {}
        for part in f.parts:
            channels |= {k: v.pixels for k, v in part.channels.items()}
    rgb = next(v for k, v in channels.items() if k.endswith("Combined"))[..., :3]
    z = next(v for k, v in channels.items() if "Depth" in k)
    print(path.stem, "median", np.median(rgb, (0, 1)).round(3), "99%", np.percentile(rgb, 99, (0, 1)).round(2), "depth", z.min(), np.percentile(z, 99))
    x = np.clip(rgb / WHITE, 0, 1)
    x = np.where(x <= 0.0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - 0.055)
    far = np.clip(1 - (z - NEAR) / DEEP, 0, 1)
    Image.fromarray((np.dstack([x, far]) * 255 + 0.5).astype("u1")).save(Path(sys.argv[2]) / f"{path.stem}.png")
