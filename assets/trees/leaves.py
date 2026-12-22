"""Draw the native game's leaf atlas from leaf shapes, and pack the bark scan.

usage: uv run --with numpy --with pillow --with scipy python assets/trees/leaves.py [BARK_FOLDER]

rust/assets/tree-leaves.webp, 2048 × 1024, eight 512 px pictures, each with its stem at the
middle of the lower edge:
  lower row  0 lime spray, 1 maple and plane spray, 2 horse chestnut spray, 3 small oval leaves
  upper row  4 a two-metre branch of oval leaves, 5 one of lobed leaves, 6 bare twigs, 7 spruce
Red is light and dark, green and blue the surface's tilt across and along the picture, all
stored so that sRGB sampling gives them back linear; alpha is the leaf. The game gives
the colour. Nothing here is a photograph: every leaf is drawn from its outline and veins.
Twigs and spruce reuse twig.webp and needle.webp.

rust/assets/tree-bark.webp, 512 × 512: furrowed bark in the same packing, and a plane tree's
smooth flaking bark (light only) in alpha. Written if a folder with the two CC0 scans named
in assets/SOURCES.md (tree_bark_03 and bark_platanus, 1k diff and nor_gl) is passed.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = Path(__file__).parent
OUT = HERE.parent.parent / "rust/assets"
N = 1024  # drawn at twice the size kept


def spike(phi, at, length, half):
    """Distance to the edge of a straight-sided pointed lobe, as seen from the leaf's base."""
    d = np.abs(phi - at)
    return np.where(d < 1.5, length * np.sin(half) / np.sin(np.minimum(half + d, np.pi * .94)), 0)


def leaf(kind, s, t):
    """(inside > 0, vein 0..1) at s along the midrib (0 base, 1 tip) and t across."""
    a = np.abs(t)
    if kind == "lobed":
        phi, r = np.arctan2(t, s), np.hypot(s, t)
        reach = np.maximum.reduce([spike(phi, 0, 1, .46), spike(phi, .84, .86, .42), spike(phi, -.84, .86, .42),
                                   spike(phi, 1.78, .52, .42), spike(phi, -1.78, .52, .42),
                                   spike(phi, .30, .78, .22), spike(phi, -.30, .78, .22)])
        inside = np.maximum(reach, .43 * (np.abs(phi) < 1.9)) - r
        vein = np.maximum.reduce([np.exp(-(r * np.sin(np.clip(phi - v, -1.5, 1.5)) / .012) ** 2) * (np.abs(phi - v) < .8) for v in (0, .84, -.84, 1.78, -1.78)])
        return inside, vein
    if kind == "heart":
        w = .47 * np.sin(np.pi * np.clip((s + .10) / 1.1, 0, 1) ** .60) ** .85 * (1 - .25 * np.clip(s, 0, 1) ** 3)
        w = w + .012 * np.abs((s * 17) % 1 - .5)
        inside = np.minimum(w - a, (s + .11 * np.sin(np.pi * np.clip(a / .30, 0, 1))))
        inside = np.where(s > 1, -1, inside)
    elif kind == "leaflet":
        inside = .19 * np.sin(np.pi * np.clip(s, 0, 1) ** 1.7) ** .8 - a + .006 * np.abs((s * 22) % 1 - .5)
        inside = np.where((s < 0) | (s > 1), -1, inside)
    else:
        inside = .30 * np.sin(np.pi * np.clip(s, 0, 1) ** .78) ** .9 - a + .010 * np.abs((s * 15) % 1 - .5)
        inside = np.where((s < 0) | (s > 1), -1, inside)
    side = (s * 7 - a * 5.2) % 1
    vein = np.maximum(np.exp(-(t / .013) ** 2), .55 * np.exp(-((side - .5) / .085) ** 2) * (a > .02))
    return inside, vein


class Card:
    def __init__(self, seed):
        self.r = np.random.default_rng(seed)
        self.light = np.full((N, N), .2, "f4")
        self.tilt = np.zeros((N, N, 2), "f4")
        self.alpha = np.zeros((N, N), "f4")

    def box(self, x, y, reach):
        """Pixels within reach of a point; x runs -0.5..0.5, y 0 at the stem to 1."""
        i0, i1 = [int(np.clip((x + .5 + k * reach) * N, 0, N)) for k in (-1, 1)]
        j0, j1 = [int(np.clip((1 - y + k * reach) * N, 0, N)) for k in (-1, 1)]
        yy, xx = np.mgrid[j0:j1, i0:i1]
        return (slice(j0, j1), slice(i0, i1)), (xx + .5) / N - .5 - x, 1 - (yy + .5) / N - y

    def twig(self, a, b, wa, wb):
        a, b = np.array(a), np.array(b)
        mid, d = (a + b) / 2, b - a
        L = np.hypot(*d)
        if L < 1e-4: return
        at, dx, dy = self.box(*mid, L / 2 + wa)
        e = d / L
        s = np.clip((dx * e[0] + dy * e[1]) / L + .5, 0, 1)
        q = dx * -e[1] + dy * e[0]
        w = np.maximum(wa + (wb - wa) * s, .0011)
        on = (np.abs(q) < w) & (np.abs(dx * e[0] + dy * e[1]) < L / 2 + w)
        self.light[at] = np.where(on, .30, self.light[at])
        k = np.clip(q / w, -1, 1) * .7
        for c, v in ((0, -e[1]), (1, e[0])):
            self.tilt[at + (c,)] = np.where(on, k * v, self.tilt[at + (c,)])
        self.alpha[at] = np.where(on, 1, self.alpha[at])

    def leaf(self, kind, x, y, turn, size, bright, lean=(0, 0)):
        r = self.r
        at, dx, dy = self.box(x, y, size * 1.25)
        if not dx.size: return
        roll, pitch = r.uniform(-.85, .85), r.uniform(-.75, .75)
        ca, sa = np.cos(turn), np.sin(turn)
        s = (dx * ca + dy * sa) / (size * np.cos(pitch))
        t = (-dx * sa + dy * ca) / (size * np.cos(roll))
        t = t + .10 * np.sin(s * 2.6 + r.uniform(0, 6)) * r.uniform(-1, 1)  # the blade bends
        inside, vein = leaf(kind, s, t)
        on = inside > 0
        # The shade it throws on what lies below it.
        gone = np.clip(1 + (inside - .02) / .16, 0, 1) * (1 - on)
        self.light[at] *= 1 - .42 * gone
        fold = .42 * np.tanh(t * 9) + .5 * t
        nx, ny = pitch * .75 - .35 * (s - .5), roll * .8 + fold  # along the blade, across it
        shade = bright * (.80 + .20 * np.clip(inside / .10, 0, 1)) * (1 + .22 * vein) * (1 - .10 * np.clip(-fold * np.sign(sa + .3), -1, 1)) * (1 + .10 * (s - .5))
        self.light[at] = np.where(on, shade, self.light[at])
        for c, v in ((0, nx * ca - ny * sa + lean[0]), (1, nx * sa + ny * ca + lean[1])):
            self.tilt[at + (c,)] = np.where(on, v, self.tilt[at + (c,)])
        self.alpha[at] = np.where(on, 1, self.alpha[at])

    def compound(self, x, y, turn, size, bright):
        for v, k in ((1.95, .50), (-1.95, .50), (1.25, .78), (-1.25, .78), (.62, .95), (-.62, .95), (0, 1)):
            v += self.r.uniform(-.09, .09)
            self.leaf("leaflet", x, y, turn + v, size * k, bright * self.r.uniform(.88, 1.12))

    def pack(self):
        k = lambda v: v.reshape(N // 2, 2, N // 2, 2, *v.shape[2:]).mean((1, 3))
        a = k(self.alpha)
        w = np.maximum(a, 1e-3)
        light = k(self.light * self.alpha) / w
        tilt = k(self.tilt * self.alpha[..., None]) / w[..., None]
        light *= .62 / light[a > .5].mean()
        return finish(light, tilt, a)


def finish(light, tilt, a):
    _, (iy, ix) = ndimage.distance_transform_edt(a < .5, return_indices=True)
    light, tilt = light[iy, ix], tilt[iy, ix]
    tilt = tilt / np.sqrt(1 + (tilt ** 2).sum(-1, keepdims=True))
    rgb = np.clip(np.dstack([light, tilt * .5 + .5]), 0, 1)
    rgb = np.where(rgb <= .0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - .055) * 255
    rgb = np.round(rgb / [2, 4, 4]) * [2, 4, 4]  # finer steps cost megabytes and don't show
    return np.dstack([np.clip(rgb, 0, 255), a * 255]).astype("u1")


def spray(seed, kind, size, shoots, gap):
    """A branch end about a metre long, its leaves single and whole."""
    c = Card(seed)
    r = c.r
    todo = []

    def shoot(x, y, turn, length, width, depth):
        steps = max(3, int(length / .05))
        for i in range(steps):
            turn += r.uniform(-.10, .10) + (np.pi / 2 - turn) * .03
            nx, ny = x + np.cos(turn) * length / steps, y + np.sin(turn) * length / steps
            k = i / steps
            c.twig((x, y), (nx, ny), width * (1 - .7 * k), width * (1 - .7 * (i + 1) / steps))
            x, y = nx, ny
            if depth and i in shoots:
                for sign in ((-1, 1) if r.random() < .75 else (r.choice((-1, 1)),)):
                    shoot(x, y, turn + sign * r.uniform(.55, .95), length * r.uniform(.42, .62) * (1 - .35 * k), width * .55, depth - 1)
            if (depth == 0 or k > .35) and i % gap == 0:
                sign = 1 if i // gap % 2 else -1
                todo.append((x, y, turn + sign * r.uniform(.45, 1.25), r.uniform(.7, 1.1)))
        todo.append((x, y, turn + r.uniform(-.3, .3), 1.05))
    shoot(0, .0, np.pi / 2, .80, .0085, 2)
    order = r.permutation(len(todo))
    for j in order:
        x, y, turn, k = todo[j]
        stalk = size * .30
        px, py = x + np.cos(turn) * stalk, y + np.sin(turn) * stalk
        reach = size * k
        if abs(px + np.cos(turn) * reach) > .485 or py + np.sin(turn) * reach > .985 or py + np.sin(turn) * reach < .015: continue
        c.twig((x, y), (px, py), .002, .0015)
        bright = r.uniform(.62, 1.30) * (.78 + .30 * py)
        if kind == "compound": c.compound(px, py, turn, reach, bright)
        else: c.leaf(kind, px, py, turn, reach, bright)
    return c.pack()


def branch(seed, kind, size, count):
    """Two metres of branch: a dozen tufts of small leaves with holes between them."""
    c = Card(seed)
    r = c.r
    tufts = []
    for i in range(400):
        if len(tufts) == 17: break
        y = r.uniform(.10, .92)
        half = .43 * np.sin(np.pi * np.clip(y * .86 + .10, 0, 1)) ** .7
        x = r.uniform(-half, half)
        k = r.uniform(.085, .15)
        if all(np.hypot(x - a, y - b) > .80 * (k + q) for a, b, q in tufts) and abs(x) + k < .48 and y + k < .98: tufts.append((x, y, k))
    c.twig((0, 0), (.01, .35), .013, .010); c.twig((.01, .35), (-.01, .75), .010, .004)
    for x, y, k in tufts:
        base = max(.03, y - .22 - .5 * abs(x))
        bend = (x * .45, base + (y - base) * .55)
        c.twig((0, base), bend, .006, .004); c.twig(bend, (x, y), .004, .002)
    todo = []
    total = sum(k * k for *_, k in tufts)
    for x, y, k in tufts:
        for _ in range(int(count * k * k / total)):
            v, d = r.uniform(0, 2 * np.pi), np.sqrt(r.random()) * r.uniform(.7, 1.12)
            todo.append((d + r.uniform(-.25, .25), x, y, k, v, d))
    for _ in range(count // 9):  # stray leaves between the tufts
        x, y, k = tufts[r.integers(len(tufts))]
        todo.append((2, x, y, k, r.uniform(0, 2 * np.pi), r.uniform(1.1, 1.45)))
    for _, x, y, k, v, d in sorted(todo, reverse=True):  # the middle of a tuft lies on top
        px, py = x + np.cos(v) * d * k, y + np.sin(v) * d * k
        turn = v + r.normal(0, .6)
        s = size * r.uniform(.7, 1.15)
        if abs(px + np.cos(turn) * s) > .495 or not .01 < py + np.sin(turn) * s < .99: continue
        c.leaf(kind, px, py, turn, s, (1.16 - .42 * d * d + .10 * np.sin(v)) * r.uniform(.76, 1.22), (np.cos(v) * d * .45, np.sin(v) * d * .45))
    return c.pack()


def picture(name, thicken):
    """The older twig and spruce pictures, squared up on their stems as build.py does."""
    im = Image.open(HERE / f"{name}.webp").convert("RGBA")
    mask = np.asarray(im.getchannel("A")) > 24
    ys, xs = np.nonzero(mask)
    left, right, top, foot = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    cx = round(float(np.nonzero(mask[max(top, foot - 8):foot])[1].mean()))
    side = int(max(2 * max(cx - left, right - cx), foot - top) + 24)
    square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    square.alpha_composite(im, (side // 2 - cx, int(side - 12 - foot)))
    p = np.asarray(square.resize((512, 512), Image.LANCZOS)).astype("f4") / 255
    a = p[..., 3]
    if thicken: a = np.clip(ndimage.maximum_filter(a, size=3) * thicken, 0, 1)
    light = np.where(p[..., :3] <= .04045, p[..., :3] / 12.92, ((p[..., :3] + .055) / 1.055) ** 2.4) @ [.3, .59, .11]
    light = light * (.5 / light[a > .5].mean())
    soft = ndimage.gaussian_filter(light, 1.2)
    return finish(light, np.dstack([-np.gradient(soft, axis=1), np.gradient(soft, axis=0)]) * 5, a)


def main():
    cells = [spray(3, "heart", .125, (1, 3, 5, 7, 9, 12), 2), spray(5, "lobed", .150, (1, 3, 6, 9), 3), spray(8, "compound", .170, (1, 4, 7, 10), 5), spray(12, "oval", .085, (1, 3, 4, 6, 7, 9, 11, 13), 2),
             branch(21, "heart", .052, 900), branch(24, "lobed", .064, 700), picture("twig", 1.6), picture("needle", 0)]
    atlas = np.vstack([np.hstack(cells[4:]), np.hstack(cells[:4])])
    Image.fromarray(atlas, "RGBA").save(OUT / "tree-leaves.webp", lossless=True, quality=100, method=6, exact=True)
    print("cover", [round(float((c[..., 3] > 128).mean()), 2) for c in cells], (OUT / "tree-leaves.webp").stat().st_size, "bytes")
    if len(sys.argv) > 1:
        def load(name, key, box):
            im = Image.open(next(Path(sys.argv[1]).glob(f"{name}_{key}*"))).convert("RGB")
            w, h = im.size
            return np.asarray(im.crop([int(v * k) for v, k in zip(box, (w, h, w, h))]).resize((512, 512), Image.LANCZOS)).astype("f4") / 255

        def even(colour):
            """Light and dark without the scan's broad patches of moss and shade."""
            light = np.where(colour <= .04045, colour / 12.92, ((colour + .055) / 1.055) ** 2.4) @ [.3, .59, .11]
            broad = ndimage.gaussian_filter(light, 60, mode="reflect")
            return np.clip(light / broad * .42, 0, 1)

        clean = (.27, .0, .92, .65)  # the furrowed part, clear of moss (the game mirrors it)
        furrow, plane = even(load("tree_bark_03", "diff", clean)), even(load("bark_platanus", "diff", (.0, .0, .7, .7)))
        normal = load("tree_bark_03", "nor_gl", clean)
        rgb = np.dstack([furrow, normal[..., 0], normal[..., 1]])
        rgb = np.where(rgb <= .0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - .055)
        Image.fromarray((np.dstack([rgb, plane]) * 255 + .5).astype("u1"), "RGBA").save(OUT / "tree-bark.webp", lossless=True, quality=100, method=6, exact=True)
        print("bark", (OUT / "tree-bark.webp").stat().st_size, "bytes")


if __name__ == "__main__":
    main()
