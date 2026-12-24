"""Draw a mown lawn seen from straight above, blade by blade.

usage: uv run --with numpy --with pillow python assets/ground/lawn.py

Three grey pictures in rust/assets, 1024 x 1024, 1.28 m a side, repeating both ways. The game
keeps them in spare channels of two sheets it has anyway.
  lawn-turf.webp    the turf: 0 thatch and soil in the shade, .5 a green blade, 1 a dry one
  lawn-plants.webp  the light and dark of the low plants among it
  lawn-cover.webp   where those plants are, each at a height of its own, so that a rising threshold
         leaves fewer and fewer of them: clover, plantain, dandelion and daisy rosettes
The shader gives the colours. Nothing here is a photograph.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SIZE, OVER, METRES = 1024, 4, 1.28
N = SIZE * OVER
PX = N / METRES
OUT = Path(__file__).resolve().parents[2] / "rust/assets"
rng = np.random.default_rng(20261224)


class Sheet:
    def __init__(self, start=0):
        self.image = Image.new("L", (N, N), start)
        self.draw = ImageDraw.Draw(self.image)

    def shape(self, points, value):
        """A polygon in metres, repeated over the borders it crosses."""
        p = np.asarray(points) * PX
        low, high = p.min(0), p.max(0)
        for i in (-1, 0, 1):
            for j in (-1, 0, 1):
                q = np.array([i, j]) * N
                if (high + q > 0).all() and (low + q < N).all():
                    self.draw.polygon([tuple(v) for v in p + q], fill=int(np.clip(value, 0, 1) * 255))

    def small(self, blur=0.):
        im = self.image
        if blur:
            wide = Image.new("L", (N + 128, N + 128))
            for i in (-1, 0, 1):
                for j in (-1, 0, 1):
                    wide.paste(im, (64 + i * N, 64 + j * N))
            im = wide.filter(ImageFilter.GaussianBlur(blur)).crop((64, 64, 64 + N, 64 + N))
        return np.asarray(im.resize((SIZE, SIZE), Image.BOX), "f4") / 255


def noise(cells, salt):
    """Smooth repeating noise as a function of metres."""
    grid = np.random.default_rng(salt).random((cells, cells))

    def at(p):
        q = np.asarray(p) / METRES * cells
        i = np.floor(q).astype(int)
        f = q - i
        f = f * f * (3 - 2 * f)
        g = lambda a, b: grid[(i[..., 1] + b) % cells, (i[..., 0] + a) % cells]
        return (g(0, 0) * (1 - f[..., 0]) + g(1, 0) * f[..., 0]) * (1 - f[..., 1]) + (g(0, 1) * (1 - f[..., 0]) + g(1, 1) * f[..., 0]) * f[..., 1]
    return at


def blade(sheet, root, way, long, wide, bend, value, shadow=.0):
    """A curved, tapering, folded blade; the half towards the light is lighter."""
    t = np.linspace(0, 1, 6)
    a = way + bend * t
    step = np.stack([np.cos(a), np.sin(a)], 1) * long / 5
    mid = root + np.concatenate([[[0, 0]], np.cumsum(step[:-1], 0)])
    side = np.stack([-np.sin(a), np.cos(a)], 1)
    half = wide / 2 * np.minimum(1, 3.2 * (1 - t) ** .8) * np.minimum(1, .55 + 2 * t)
    left, right = mid + side * half[:, None], mid - side * half[:, None]
    if shadow:
        off = np.array([.0009, .0016])
        sheet.shape(np.concatenate([left + side * .0009, (right - side * .0009)[::-1]]) + off, shadow)
    lit = .06 * np.sin(way + .6)
    for k in range(5):
        v = value * (.62 + .38 * min(1, (k + .7) / 3.2))
        sheet.shape([mid[k], mid[k + 1], left[k + 1], left[k]], v + lit)
        sheet.shape([mid[k], mid[k + 1], right[k + 1], right[k]], v - lit)


def turf():
    s = Sheet(34)
    # Thatch: old blades lying every way, half buried.
    for _ in range(15000):
        blade(s, rng.random(2) * METRES, rng.random() * 6.283, rng.uniform(.015, .05), rng.uniform(.0008, .002), rng.normal(0, .5), rng.uniform(.13, .34))
    # Tufts: each has its own way of leaning, and the next one another.
    tufts = rng.random((3600, 2)) * METRES
    thick, dry = noise(9, 1), noise(7, 2)
    rows = []
    for p in tufts:
        lush = thick(p)
        lean, own, size = rng.random() * 6.283, rng.normal(0, .085), rng.uniform(.008, .024)
        for _ in range(int(rng.uniform(9, 24) * (.45 + .9 * lush))):
            root = p + rng.normal(0, size, 2)
            out = np.arctan2(*(root - p)[::-1])
            # Blades lean out of the tuft, and all of them a little the tuft's way.
            way = np.arctan2(np.sin(out) + 1.1 * np.sin(lean) + rng.normal(0, .5), np.cos(out) + 1.1 * np.cos(lean) + rng.normal(0, .5))
            straw = rng.random() < .006 + .035 * max(0, dry(p) - .45) * 2
            value = rng.uniform(.82, 1.) if straw else np.clip(.50 + own + rng.normal(0, .07), .24, .72)
            rows.append((rng.random() * .4 + own * 2.2 + value * .7, root, way, rng.uniform(.018, .050), rng.uniform(.0012, .0027), rng.normal(0, .36), value))
    rows.sort(key=lambda r: r[0])
    for _, *b in rows:
        blade(s, *b, shadow=.24)
    print(len(rows), "blades")
    return s.small()


def leaf(light, cover, root, way, long, width, height, value, veins=0, ribs=.10, lobes=None):
    """A flat leaf from its outline: `width` along the midrib from 0 to 1."""
    t = np.linspace(0, 1, 26)
    a = way + rng.normal(0, .35) * t
    mid = root + np.concatenate([[[0, 0]], np.cumsum(np.stack([np.cos(a), np.sin(a)], 1)[:-1] * long / 25, 0)])
    side = np.stack([-np.sin(a), np.cos(a)], 1)
    half = width(t) * long
    left, right = (half, half) if lobes is None else (half * lobes(t, 0.), half * lobes(t, .35))
    l, r = mid + side * left[:, None], mid - side * right[:, None]
    ring = np.concatenate([l, r[::-1]])
    light.shape(ring + [.0012, .002], .12)
    for k in range(25):
        bright = value * (.70 + .30 * min(1, t[k] * 2.4)) * (1 + .05 * np.sin(k * 1.9))
        light.shape([mid[k], mid[k + 1], l[k + 1], l[k]], bright + .05 * np.sin(way + .6))
        light.shape([mid[k], mid[k + 1], r[k + 1], r[k]], bright - .05 * np.sin(way + .6))
    cover.shape(ring, height)
    for v in np.linspace(-.6, .6, veins) if veins else []:
        q = mid + side * (v * (left if v > 0 else right))[:, None]
        light.shape(np.concatenate([q - side * .0003, (q + side * .0003)[::-1]])[4:-4], value * .72)
    light.shape(np.concatenate([mid - side * .0006 * (1 - t)[:, None], (mid + side * .0006 * (1 - t)[:, None])[::-1]]), value + ribs)


def plants():
    light, cover = Sheet(90), Sheet(0)
    where = noise(5, 11)
    # Clover, in colonies; the middle of a colony stands longest.
    spots = rng.random((9000, 2)) * METRES
    for p in spots[np.argsort(rng.random(len(spots)))]:
        thick = where(p)
        if rng.random() > np.clip((thick - .50) * 6, 0, 1):
            continue
        height = np.clip(.30 + (thick - .5) * 1.5 + rng.normal(0, .04), .22, .95)
        turn, size, value = rng.random() * 6.283, rng.uniform(.0060, .0115), rng.uniform(.42, .66)
        for k in range(3):
            a = turn + k * 2.094 + rng.normal(0, .1)
            t = np.linspace(-2.6, 2.6, 13)
            c = p + size * .56 * np.array([np.cos(a), np.sin(a)])
            ring = c + size * .52 * np.stack([np.cos(a + t), np.sin(a + t)], 1) * (1 - .12 * (np.abs(t) < .25))[:, None]
            ring = np.concatenate([[p], ring])
            light.shape(ring + [.0010, .0017], .12)
            light.shape(ring, value + .05 * np.sin(a + .6))
            # The pale mark across each leaflet.
            u = np.linspace(-1.1, 1.1, 7)
            arc = lambda r: c + size * r * np.stack([np.cos(a + u), np.sin(a + u)], 1)
            light.shape(np.concatenate([arc(.27), arc(.16)[::-1]]), value + .13)
            cover.shape(ring, height)
    room = []

    def place(r):
        for _ in range(400):
            p = rng.random(2) * METRES
            d = [np.hypot(*((p - q + METRES / 2) % METRES - METRES / 2)) - r - s for q, s in room]
            if where(p) < .47 and all(v > .02 for v in d):
                room.append((p, r))
                return p
        return None
    kinds = ["dandelion"] * 6 + ["plantain"] * 6 + ["daisy"] * 16
    for kind in kinds:
        r = {"dandelion": rng.uniform(.065, .115), "plantain": rng.uniform(.05, .085), "daisy": rng.uniform(.022, .036)}[kind]
        p = place(r)
        if p is None:
            continue
        height, count = rng.uniform(.35, .95), {"dandelion": 13, "plantain": 8, "daisy": 11}[kind]
        turn = rng.random() * 6.283
        for k in range(count):
            way = turn + k * 2.39996 + rng.normal(0, .12)
            long = r * rng.uniform(.62, 1.05)
            value = rng.uniform(.42, .60)
            if kind == "dandelion":
                teeth = lambda t, o: .42 + .58 * ((t * 5.2 + o) % 1) ** 1.2 * (t < .8) + (t >= .8) * .5
                leaf(light, cover, p, way, long, lambda t: .15 * np.minimum(1, t * 1.8 + .12) * np.minimum(1, (1 - t) * 5), height, value, ribs=.20, lobes=teeth)
            elif kind == "plantain":
                leaf(light, cover, p, way, long, lambda t: .05 + .25 * np.clip(np.sin(np.pi * np.clip((t - .18) / .82, 0, 1)), 0, 1) ** .7, height, value + .03, veins=5, ribs=.06)
            else:
                leaf(light, cover, p, way, long, lambda t: .05 + .20 * np.clip(np.sin(np.pi * np.clip((t - .4) / .6, 0, 1)), 0, 1) ** .6, height, value, ribs=.05)
    return light.small(), cover.small()


if __name__ == "__main__":
    red = turf()
    green, blue = plants()
    print("mean", red.mean().round(3), green[blue > .3].mean().round(3), "covered", (blue > .3).mean().round(3), (blue > .6).mean().round(3))
    for name, sheet in (("turf", red), ("plants", green), ("cover", blue)):
        file = OUT / f"lawn-{name}.webp"
        Image.fromarray((sheet * 255 + .5).astype("u1")).save(file, quality=86, method=6)
        print(file.name, file.stat().st_size, "bytes")
