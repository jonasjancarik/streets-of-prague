"""Repeating patterns for the shared historic clay finish."""

import numpy as np
from PIL import Image


def rounded_tiles():
    # Sixteen staggered courses of beaver-tail tiles. The atlas supplies the
    # scalloped laps and firing variation, the shared clay finish adds wear.
    y, x = np.indices((192, 192))
    row = y // 12
    u = (x + 6 * (row % 2)) % 192
    lap = y % 12 + 3 * ((u % 12 - 6) / 6) ** 2
    fired = np.random.default_rng(75255).normal(0, 10, (16, 16))[row, u // 12]
    tone = fired - 48 * (lap >= 12) - 25 * (u % 12 == 0) + 10 * (lap < 3)
    return Image.fromarray(np.uint8(np.clip((157, 76, 52) + tone[:, :, None], 0, 255)))
