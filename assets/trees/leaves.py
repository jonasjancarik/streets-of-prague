"""Draw the native game's leaf atlas from leaf shapes, and pack the bark scan.

usage: uv run --with numpy --with pillow --with scipy python assets/trees/leaves.py [BARK_FOLDER]

rust/assets/tree-leaves.webp, 2048 × 1024, eight 512 px pictures, each with its stem at the
middle of the lower edge:
  lower row  a metre of branch with its leaves life size: 0 lime, 1 maple and plane, 2 horse
             chestnut, 3 small oval leaves (birch, hornbeam, cherry; shrubs too)
  upper row  4 four 256 px pictures of a three-metre branch, for crowns seen from above and
             from afar: lower half lime and lobed leaves, upper half chestnut and small ones;
             5 a metre of false acacia, 6 bare twigs, 7 spruce
Red is light and dark, green and blue the surface's tilt across and along the picture, all
stored so that sRGB sampling gives them back linear; alpha is the leaf. Red under .14 is a
twig, which the shader paints brown. The game gives the colour. Nothing here is a photograph:
every leaf is drawn from its outline and veins. Twigs and spruce reuse twig.webp and needle.webp.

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
    def __init__(self, seed, kept=512):
        self.r = np.random.default_rng(seed)
        self.n = N = kept * 2
        self.wood = np.zeros((N, N), "f4")
        self.light = np.full((N, N), .2, "f4")
        self.tilt = np.zeros((N, N, 2), "f4")
        self.alpha = np.zeros((N, N), "f4")

    def box(self, x, y, reach):
        """Pixels within reach of a point; x runs -0.5..0.5, y 0 at the stem to 1."""
        N = self.n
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
        self.wood[at] = np.where(on, 1, self.wood[at])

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
        self.wood[at] = np.where(on, 0, self.wood[at])

    def pinnate(self, x, y, turn, size, bright):
        """A false acacia's leaf: pairs of oval leaflets along a thin stalk, and one at its end."""
        pairs, bend = self.r.integers(5, 8), self.r.uniform(-.5, .5)
        for k in range(pairs + 1):
            nx, ny = x + np.cos(turn) * size / pairs * .8, y + np.sin(turn) * size / pairs * .8
            if k == pairs: self.leaf("oval", x, y, turn, size * .24, bright); break
            if k:
                for side in (-1, 1): self.leaf("oval", x, y, turn + side * self.r.uniform(1.0, 1.35), size * self.r.uniform(.21, .26), bright * self.r.uniform(.84, 1.16))
            self.twig((x, y), (nx, ny), .0016, .0013)
            x, y, turn = nx, ny, turn + bend / pairs

    def compound(self, x, y, turn, size, bright):
        for v, k in ((1.95, .50), (-1.95, .50), (1.25, .78), (-1.25, .78), (.62, .95), (-.62, .95), (0, 1)):
            v += self.r.uniform(-.09, .09)
            self.leaf("leaflet", x, y, turn + v, size * k, bright * self.r.uniform(.88, 1.12))

    def pack(self, mean=.62):
        N = self.n
        k = lambda v: v.reshape(N // 2, 2, N // 2, 2, *v.shape[2:]).mean((1, 3))
        a = k(self.alpha)
        w = np.maximum(a, 1e-3)
        light = k(self.light * self.alpha) / w
        tilt = k(self.tilt * self.alpha[..., None]) / w[..., None]
        wood = k(self.wood) / w
        light *= mean / light[(a > .5) & (wood < .5)].mean()
        light = np.where(wood > .5, .07 + .06 * light, np.maximum(light, .25))
        return finish(light, tilt, a)


def finish(light, tilt, a):
    _, (iy, ix) = ndimage.distance_transform_edt(a < .5, return_indices=True)
    light, tilt = light[iy, ix], tilt[iy, ix]
    tilt = tilt / np.sqrt(1 + (tilt ** 2).sum(-1, keepdims=True))
    rgb = np.clip(np.dstack([light, tilt * .5 + .5]), 0, 1)
    rgb = np.where(rgb <= .0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - .055) * 255
    rgb = np.round(rgb / [2, 4, 4]) * [2, 4, 4]  # finer steps cost megabytes and don't show
    return np.dstack([np.clip(rgb, 0, 255), a * 255]).astype("u1")


def frond(seed, kind, size, gap, every, width, cover, droop=0., kept=512, order=1, stout=1.):
    """A branch as trees hold it out: side shoots to the left and right in one plane, shorter
    towards the tip, their leaves in two rows, and sky between one shoot and the next. size is
    a leaf's length, gap the distance between leaves on a shoot, every that between shoots;
    maples and chestnuts have them in pairs. Leaves are added in a random order until they cover the wanted part of the picture."""
    c = Card(seed, kept)
    r = c.r
    todo = []

    def shoot(x, y, turn, length, thick, depth):
        steps = max(2, int(round(length / (every if depth == 2 else gap))))
        side = r.choice((-1, 1))
        curl = r.uniform(-.5, .5) * (.3 if depth == 2 else 1)
        for i in range(steps):
            k = i / steps
            turn += curl / steps + r.uniform(-.10, .10) - droop * np.cos(turn) / steps
            nx, ny = x + np.cos(turn) * length / steps, y + np.sin(turn) * length / steps
            if abs(nx) > .47 or ny > .97: break
            c.twig((x, y), (nx, ny), thick * (1 - .75 * k), thick * (1 - .75 * (i + 1) / steps))
            x, y, side = nx, ny, -side
            if depth == 2 and k < .90:
                # Longest a third of the way up, and no two alike.
                for way in (side, -side)[:1 + (kind in ("lobed", "compound"))]:
                    reach = width * np.sin(np.pi * min(1, .22 + k * .80)) ** .7 * r.uniform(.45, 1.20)
                    if r.random() < .92: shoot(x, y, turn + way * (1.25 - .55 * k + r.uniform(-.2, .2)), reach, thick * .5, 1)
            elif depth == 1 and order > 1 and k < .8 and r.random() < .7:
                shoot(x, y, turn + side * r.uniform(.6, 1.0), length * (1 - k) * r.uniform(.35, .6), thick * .6, 0)
            if depth < 2 or k > .45: todo.append((x, y, turn + side * r.uniform(.45, 1.15), r.uniform(.72, 1.10)))
        todo.append((x, y, turn + r.uniform(-.25, .25), 1.))

    shoot(0, 0, np.pi / 2 + r.uniform(-.06, .06), .82, .0065 * stout, 2)
    for j in r.permutation(len(todo)):
        x, y, turn, k = todo[j]
        stalk = size * .28
        px, py = x + np.cos(turn) * stalk, y + np.sin(turn) * stalk
        reach = size * k
        tx, ty = px + np.cos(turn) * reach, py + np.sin(turn) * reach
        if abs(tx) > .488 or not .012 < ty < .988 or c.alpha.mean() > cover: continue
        c.twig((x, y), (px, py), .0018, .0014)
        bright = r.uniform(.60, 1.32) * (.86 + .20 * py)
        if kind == "compound": c.compound(px, py, turn, reach, bright)
        elif kind == "pinnate": c.pinnate(x, y, turn, reach, bright)
        else: c.leaf(kind, px, py, turn, reach, bright)
    return c.pack()


def bunches(seed, kind, size, wide=.036, shoots=9, kept=256):
    """Three metres of branch from far away: many narrow side shoots, no two alike, with sky
    between them, and along each a chain of bunches of leaves about a foot wide. Every bunch is
    a small dome, bright on top and dark at its foot. Broad lobes would make the whole branch
    look like one huge leaf."""
    c = Card(seed, kept)
    r = c.r
    domes = []

    def leaf(p, a, reach, bright, lean):
        way = np.array([np.cos(a), np.sin(a)])
        if abs(p[0] + way[0] * reach) > .49 or not .01 < p[1] + way[1] * reach < .99: return
        if kind == "compound":
            for v, q in ((1.3, .7), (-1.3, .7), (.62, .95), (-.62, .95), (0, 1)): c.leaf("leaflet", *p, a + v, reach * q, bright * r.uniform(.9, 1.1), lean)
        else: c.leaf(kind, *p, a, reach, bright, lean)

    def shoot(p, turn, length, thick, fork):
        steps = max(1, int(round(length / (wide * 1.45))))
        curl = r.uniform(-.5, .5)
        for k in range(steps):
            turn += curl / steps + r.uniform(-.16, .16)
            q = p + np.array([np.cos(turn), np.sin(turn)]) * length / steps
            if abs(q[0]) > .455 or q[1] > .955: break
            c.twig(p, q, thick, thick * .8)
            p, thick = q, thick * .8
            domes.append((p + r.normal(0, wide * .25, 2), wide * r.uniform(.70, 1.30) * (1 - .25 * k / steps), r.uniform(.48, 1.28)))
            if fork and k < steps - 1 and r.random() < .75: shoot(p, turn + r.choice((-1, 1)) * r.uniform(.6, 1.0), length * (1 - k / steps) * r.uniform(.25, .50), thick * .7, 0)

    p, turn = np.zeros(2), np.pi / 2
    for k in range(shoots):
        turn += r.uniform(-.14, .14) - (turn - np.pi / 2) * .4
        q = p + np.array([np.cos(turn), np.sin(turn)]) * .80 / shoots
        c.twig(p, q, .0055 * (1 - k / shoots * .7), .0055 * (1 - (k + 1) / shoots * .7))
        for side in (-1, 1):
            at = p + (q - p) * r.uniform(0, 1)
            reach = .52 * np.sin(np.pi * min(1, .20 + k / shoots * .82)) ** .6 * r.uniform(.45, 1.15)
            shoot(at, turn + side * (1.15 - .50 * k / shoots + r.uniform(-.18, .18)), reach, .0030, 1)
        p = q
    shoot(p, turn, .17, .0025, 0)
    for p, own, high in [domes[k] for k in r.permutation(len(domes))]:
        long, turn = r.uniform(1., 1.5), r.uniform(0, 7)
        count = int(round(1.9 * long * (own / size) ** 2)) + 4
        for k in range(count):
            # From the foot of the dome to its top.
            up = (k + .5) / count
            a = k * 2.4 + r.uniform(-.7, .7)
            out = own * np.sqrt(1 - up) * r.uniform(.45, 1.05)
            u, v = np.cos(a) * out * long, np.sin(a) * out
            at = p + np.array([u * np.cos(turn) - v * np.sin(turn), u * np.sin(turn) + v * np.cos(turn)])
            way = (at - p) / own
            leaf(at, np.arctan2(way[1], way[0]) + r.uniform(-.8, .8), size * r.uniform(.70, 1.10), high * (.36 + 1.0 * up) * r.uniform(.84, 1.16), way * .95)
    return c.pack(.66)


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
    far = [bunches(41, "heart", .029, .034), bunches(45, "lobed", .032, .031, 8), bunches(43, "compound", .033, .036, 8), bunches(44, "oval", .026, .032, 10)]
    cells = [frond(3, "heart", .098, .046, .042, .46, .52), frond(5, "lobed", .150, .070, .105, .42, .54), frond(8, "compound", .165, .12, .13, .40, .54),
             frond(12, "oval", .078, .028, .044, .47, .38), np.vstack([np.hstack(far[2:]), np.hstack(far[:2])]), frond(15, "pinnate", .22, .075, .052, .42, .42),
             picture("twig", 1.6), picture("needle", 0)]
    atlas = np.vstack([np.hstack(cells[4:]), np.hstack(cells[:4])])
    # A new file each time: the old one may be shared with other checkouts.
    Image.fromarray(atlas, "RGBA").save(OUT / "tree-leaves.new.webp", lossless=True, quality=100, method=6, exact=True)
    (OUT / "tree-leaves.new.webp").replace(OUT / "tree-leaves.webp")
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
