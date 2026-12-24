"""Make the native game's bark sheet from the packed scan: it tiles, and its furrows are dark.

  uv run --with numpy --with pillow --with scipy python assets/trees/bark.py

assets/trees/bark-scan.webp is what leaves.py packs from two CC0 scans (assets/SOURCES.md):
light and tilt of a furrowed bark, light of a plane tree's in alpha. The tilt gives the height
of the ridges back. Each side then runs over into its opposite along the cheapest cut, so the
sheet can go round a trunk without the mirror line that a repeat of the scan had, and what lies
deep gets less light than what stands out: in the shade that is all one sees of a bark's relief.
rust/assets/tree-bark.webp, 512 x 512: red light, green and blue tilt, alpha the plane's light.
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "rust/assets/tree-bark.webp"
SIZE, BAND = 512, 104
to_linear = lambda c: np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)
to_srgb = lambda c: np.where(c <= .0031308, c * 12.92, 1.055 * np.maximum(c, 0) ** (1 / 2.4) - .055)


def heights(x, y):
    """The surface whose tilt this is, without its broad swells."""
    z = np.sqrt(np.clip(1 - x * x - y * y, .05, 1))
    across, down = -x / z, y / z
    across, down = across - across.mean(), down - down.mean()
    # Mirrored on both sides, so that the transform sees no jump at the edges.
    a = np.block([[across, -across[:, ::-1]], [across[::-1], -across[::-1, ::-1]]])
    d = np.block([[down, down[:, ::-1]], [-down[::-1], -down[::-1, ::-1]]])
    n = a.shape[0]
    v, u = np.meshgrid(np.fft.fftfreq(n) * 2 * np.pi, np.fft.fftfreq(n) * 2 * np.pi, indexing="ij")
    k = u * u + v * v
    k[0, 0] = 1
    h = np.fft.ifft2((-1j * u * np.fft.fft2(a) - 1j * v * np.fft.fft2(d)) / k).real[:SIZE, :SIZE]
    return h - ndimage.gaussian_filter(h, 26, mode="reflect")


def cut(cost):
    """The cheapest way from top to bottom, a column for each row."""
    best = cost.copy()
    for k in range(1, len(best)): best[k] += ndimage.minimum_filter1d(best[k - 1], 3, mode="nearest")
    at = [int(best[-1].argmin())]
    for row in best[-2::-1]:
        low = max(at[-1] - 1, 0)
        at.append(low + int(row[low:at[-1] + 2].argmin()))
    return np.array(at[::-1])


def tile(layers):
    """The left edge continues what the right one ends with."""
    for _ in range(2):
        stack = np.dstack(layers)
        width = stack.shape[1] - BAND
        head, tail = stack[:, :BAND], stack[:, width:]
        spread = stack.std((0, 1)) + 1e-6
        seam = cut((((head - tail) / spread) ** 2).sum(2) + .02)
        new = ndimage.gaussian_filter((np.arange(BAND)[None] > seam[:, None]).astype("f8"), (.6, 1.6))[..., None]
        stack = np.concatenate([tail * (1 - new) + head * new, stack[:, BAND:width]], 1)
        layers = [stack[..., k].T for k in range(stack.shape[2])]
    out = []
    for q in layers:
        wide = Image.fromarray(np.tile(q, (3, 3)).astype("f4")).resize((SIZE * 3, SIZE * 3), Image.BICUBIC)
        out.append(np.asarray(wide)[SIZE:2 * SIZE, SIZE:2 * SIZE].astype("f8"))
    return out


def spread(q, low, high):
    a, b = np.percentile(q, (4, 96))
    return low + (q - a) / (b - a) * (high - low)


def main():
    scan = np.asarray(Image.open(HERE / "bark-scan.webp").convert("RGBA")).astype("f8") / 255
    light, x, y = to_linear(scan[..., 0]), to_linear(scan[..., 1]) * 2 - 1, to_linear(scan[..., 2]) * 2 - 1
    light, height = tile([light, heights(x, y)])
    (plane,) = tile([scan[..., 3]])
    soft = lambda q, s: ndimage.gaussian_filter(q, s, mode="wrap")
    # Deep places are dark: narrow cracks by their nearest sides, furrows by the wider ones.
    deep = sum(w * (height - soft(height, s)) / (height - soft(height, s)).std() for s, w in ((3, .35), (8, .65), (16, .45)))
    open_ = 1 / (1 + np.exp(-1.5 * (deep + .35)))
    grain = light / soft(light, 6)
    red = np.clip(spread(open_, .06, .66) * np.clip(grain, .35, 1.5), 0, 1)
    slope = 1.35
    h = soft(height, .5)
    nx = -(np.roll(h, -1, 1) - np.roll(h, 1, 1)) / 2 * slope
    ny = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / 2 * slope
    k = 1 / np.sqrt(1 + nx * nx + ny * ny)
    rgb = to_srgb(np.dstack([red, nx * k * .5 + .5, ny * k * .5 + .5]))
    file = OUT.with_suffix(".new.webp")
    Image.fromarray((np.clip(np.dstack([rgb, plane]), 0, 1) * 255 + .5).astype("u1"), "RGBA").save(file, lossless=True, quality=100, method=6, exact=True)
    file.replace(OUT)
    print("light %.2f, was %.2f; tilt %.2f, was %.2f;" % (red.mean(), to_linear(scan[..., 0]).mean(), np.abs(nx * k).mean(), np.abs(x).mean()), OUT.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
