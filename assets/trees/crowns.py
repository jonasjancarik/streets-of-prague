"""Build the native game's broadleaf crowns: boughs with gaps between them, dressed with
the leaf pictures of leaves.py. Needs numpy only.

usage: uv run --with numpy python assets/trees/crowns.py

It reads the older banks (rust/assets/standing-trees-v2, standing-tree-wood-v2), keeps their
trunks, branches and the shrubs seen from afar as they are (the wood is what cars hit), and
writes standing-trees-v3 and standing-tree-wood-v3 with new leaves. Conifers and the bushes
near by come from evergreens.py. All in the crown's own frame:
its middle at the origin, its radius 1, y up.

A leaf card is four vertices, 27 numbers each, as `Vertex` in
rust/crates/sop-world/src/models/standing_trees.rs. On cards
  part   x 0 leaves, 1 wood; y -4 a crown of boughs (kinds 0, 1, 6, 7), -1 the street tree's
         leaves (4, 5); z the card's own random number; w how much light reaches it
  (part.y -5 marks a young tree's stakes, in metres: z 0 wood, 1 strap)
  tuft   x the bough's number (or -1), y the picture: 0 single leaves near by, 1 a whole
         branch; z -2, which older shader code takes as "not a tuft"
  anchor the bough's middle, or the twig a street tree's card hangs from
The shader turns, lifts, grows or drops each bough by the tree's own seed.
"""
import gzip, hashlib, json, struct
from pathlib import Path

import numpy as np

import evergreens

HERE = Path(__file__).resolve().parent
BANK = HERE.parent.parent / "rust/assets"
UP = np.array([0., 1, 0])
unit = lambda v: v / max(np.linalg.norm(v), 1e-9)
# How far the shader may move a bough or lean the crown: bounds are widened by it.
ROOM = 1.30, .16
# A street tree's leaves: part.w is .10 where a point sees no sky, and this on average, so that
# a tree with fewer sprays is as bright as one with more.
LIGHT = .66


def load(name):
    raw = gzip.decompress((BANK / name).read_bytes())
    n = lambda at: struct.unpack_from("<I", raw, at)[0]
    head = 64 + n(12)
    meta = json.loads(raw[64:head])
    v = np.frombuffer(raw, "<f4", meta["vertices"] * 27, head).reshape(-1, 27)
    i = np.frombuffer(raw, "<u4", meta["indices"], head + meta["vertices"] * 108)
    parts = []
    for p in meta["parts"]:
        take = lambda r: i[r[0]:r[0] + r[1]].reshape(-1, 3)
        parts.append((p, take((p["first"], p["count"]))))
    return raw[:8], meta, v, parts


class Mesh:
    def __init__(self):
        self.v, self.i = [], []

    def add(self, rows, tris):
        n = len(self.v)
        self.v += [np.asarray(r, "f8") for r in rows]
        self.i += [[a + n for a in t] for t in tris]

    def keep(self, v, tris):
        """Triangles of an older mesh, unchanged."""
        used, back = np.unique(tris, return_inverse=True)
        self.add(v[used], back.reshape(-1, 3))

    def card(self, root, grown, across, size, width, picture, light, normal, own, bough=-1, anchor=None, layer=-4, tone=1., foot=0., flip=False, bend=0.):
        """light and normal are functions of a corner's place."""
        face = unit(np.cross(across, grown))
        if face @ normal(root + grown * size * .5) < 0: across, face = -across, -face
        rows = []
        for cx, cy in ((-1, 0), (1, 0), (1, 1), (-1, 1)):
            p = root + grown * (cy - foot) * size + across * cx * width / 2 + face * bend * size * cx * (cy - .5)
            u = (cx > 0) != flip
            rows.append([*p, *unit(normal(p)), tone, tone, tone, bough, picture, -2, *(across * (-1 if flip else 1)), *grown, float(u), cy, 0, layer, own, light(p), *(root if anchor is None else anchor)])
        self.add(rows, ((0, 1, 2), (0, 2, 3)))


def width(rows):
    """How far the leaves reach on average round the trunk."""
    p = np.asarray(rows)[:, [0, 2]]
    a, d = np.arctan2(p[:, 1], p[:, 0]), np.hypot(*p.T)
    return np.mean([d[np.abs((a - t + np.pi) % (2 * np.pi) - np.pi) < .26].max() for t in np.arange(24) * np.pi / 12])


def bough_crown(seed, layout, spread=1.):
    """The crown seen from above and from afar. Returns its meshes: wood, the leaves
    that are enough for a shadow, more, those left out in the distance, and the single-leaf sprays that dress it from above."""
    r = np.random.default_rng(seed)
    boughs = []
    for count, out, high, size in layout:
        turn = r.uniform(0, 7)
        for k in range(count):
            a = turn + (k + r.uniform(-.28, .28)) / count * 2 * np.pi
            d = out * r.uniform(.84, 1.14) * spread
            boughs.append((np.array([np.cos(a) * d, high + r.uniform(-.08, .08), np.sin(a) * d]), size * r.uniform(.82, 1.18) * spread))
    wood, dense, first, more, fine = Mesh(), Mesh(), Mesh(), Mesh(), Mesh()
    for b, (at, size) in enumerate(boughs):
        out = np.array([at[0], 0, at[2]])
        axis = unit(UP + 1.1 * out + r.normal(0, .12, 3))  # the way this bough faces
        e = unit(np.cross(axis, [.3, .1, 1.]))
        f = np.cross(axis, e)
        swell = np.array([1, .74, 1])
        # No bough is a ball: it is longer one way, and its surface goes in and out.
        long, wave = r.uniform(0, 7), r.uniform(0, 7, 2)
        lump = lambda th, ph: 1 + .20 * np.cos(2 * (ph - long)) * np.sin(th) + .15 * np.sin(3 * ph + wave[0]) * np.sin(th) + .10 * np.sin(2.5 * th + wave[1])
        on = lambda th, ph, k=1.: at + swell * size * k * lump(th, ph) * (axis * np.cos(th) + (e * np.cos(ph) + f * np.sin(ph)) * np.sin(th))
        deep = np.clip(.45 + .55 * (np.hypot(at[0], at[2]) + max(at[1], 0) * 1.5), 0, 1)

        def light(p):
            """Bright on the bough's crest, dark where it meets its neighbours."""
            crest = (p - at) @ axis / size
            buried = min([1.] + [np.linalg.norm((p - q) / swell) / s for j, (q, s) in enumerate(boughs) if j != b and q[1] > at[1] - .1])
            return float(np.clip((.52 + .50 * crest) * deep * (.45 + .55 * np.clip(buried, .2, 1)) + .10, .12, 1.05))

        normal = lambda p: .72 * unit((p - at) / swell) + .38 * unit(p + [0, .45, 0]) + .10 * UP
        tone = r.uniform(.88, 1.12)

        def lay(mesh, a, c, facing, roll):
            """One branch from a to c, facing roughly one way, turned about itself."""
            grown, length = unit(c - a), np.linalg.norm(c - a)
            across = unit(np.cross(facing, grown))
            q = r.uniform(-roll, roll)
            across = unit(across * np.cos(q) + np.cross(grown, across) * np.sin(q))
            mesh.card(a, grown, across, length, length * r.uniform(.86, 1.10), 1, light, normal, r.random(), b, at, tone=tone * r.uniform(.90, 1.10), flip=r.random() < .5, bend=r.uniform(-.16, .16))

        # A few branches lie over the bough like shingles, their tips lifted off it.
        for th, n in ((.28, 2), (.98, 3)):
            t0 = r.uniform(0, 7)
            for k in range(n):
                ph = t0 + (k + r.uniform(-.25, .25)) / n * 2 * np.pi
                th_, half = th + r.uniform(-.16, .16), r.uniform(.36, .52)
                a, c = on(th_ - half, ph, .74), on(th_ + half, ph + r.uniform(-.5, .5), r.uniform(1.06, 1.26))
                lay(dense, a, c, unit(on(th_, ph) - at), .45)
        # The others grow out of its middle every way, so that from the side their leafy ends
        # make the outline and the sky shows between them. All but the last three are also
        # there in the distance.
        for k in range(10):
            th_, ph = np.arccos(np.clip(.86 - 1.42 * (k * 3 % 10 + r.uniform(.2, .8)) / 10, -1, 1)), k * 2.4 + r.uniform(-.4, .4)
            c = on(th_, ph, r.uniform(.98, 1.24))
            a = at + (c - at) * r.uniform(.10, .28) + r.normal(0, .10, 3) * size
            lay(dense if k < 2 else first if k < 7 else more, a, c, unit(UP + .5 * unit(c - at) + r.normal(0, .25, 3)), .85)
        # Single-leaf sprays that break the outline and catch the light, for the overhead view.
        for k in range(5):
            th_, ph = r.uniform(.5, 1.5), r.uniform(0, 7)
            root = on(th_, ph, .92)
            grown = unit(root - at + .5 * unit(out + 1e-6) + r.normal(0, .3, 3) + [0, .05, 0])
            across = unit(np.cross(UP + r.normal(0, .3, 3), grown))
            s = r.uniform(.17, .29)
            fine.card(root, grown, across, s, s, 0, lambda p: light(p) * 1.06, normal, r.random(), b, at, tone=tone, flip=r.random() < .5)
        # A limb from the leader to the bough, seen through the gaps and in winter.
        base = np.array([0, np.clip(at[1] - .38, -.50, .0), 0])
        side = unit(np.cross(at - base, UP + [.01, 0, .02]))
        rim = [np.cos(q) * side + np.sin(q) * unit(np.cross(at - base, side)) for q in (0, 2.09, 4.19)]
        rows = []
        for end, w, z in ((base, .015, 0), (at + (base - at) * .22, .005, 1)):
            for j, n in enumerate(rim): rows.append([*(end + n * w), *n, 1, 1, 1, b, 0, -2, *side, *unit(at - base), j / 3, z * 2., 1, -4, z, .4, *at])
        wood.add(rows, [t for j in range(3) for t in ((j, (j + 1) % 3, j + 3), ((j + 1) % 3, (j + 1) % 3 + 3, j + 3))])
    return wood, dense, first, more, fine


def stakes(mesh):
    """Three peeled stakes round a young tree, rails between their heads and a strap from
    each to the trunk, as Prague's gardeners leave them for the first years. In metres from
    the foot of the trunk; the shader folds them away on older trees. part.x stays under a
    half, so that a car hits the trunk only."""
    r = np.random.default_rng(5)

    def pole(a, b, wa, wb, sides, kind, cap=False):
        a, b = np.asarray(a, "f8"), np.asarray(b, "f8")
        d = unit(b - a)
        e = unit(np.cross(d, [.2, .1, 1.]))
        f = np.cross(d, e)
        shift, rows, tris = r.random(), [], []
        row = lambda p, n, u, v: [*p, *n, 1, 1, 1, -1, 0, -2, *e, *d, u, v, .4, -5, kind, 1, 0, 0, 0]
        for end, w, v in ((a, wa, 0), (b, wb, np.linalg.norm(b - a))):
            for j in range(sides + 1):
                q = j / sides * 2 * np.pi
                n = e * np.cos(q) + f * np.sin(q)
                rows.append(row(end + n * w, n, shift + j / sides * .22, v * .55))
        for j in range(sides): tris += [(j, j + 1, j + sides + 2), (j, j + sides + 2, j + sides + 1)]
        if cap:
            m = len(rows)
            rows += [row(b + (e * np.cos(j / sides * 2 * np.pi) + f * np.sin(j / sides * 2 * np.pi)) * wb, d, .5, .5) for j in range(sides)]
            tris += [(m, m + j, m + j + 1) for j in range(1, sides - 1)]
        mesh.add(rows, tris)

    heads = []
    for k in range(3):
        q = .4 + k * 2 * np.pi / 3
        out = np.array([np.cos(q), 0, np.sin(q)])
        head = out * r.uniform(.36, .39) + UP * r.uniform(1.86, 1.98)
        pole(out * .42 - UP * .10, head, .036, .033, 7, 0, True)
        heads.append((out, head - UP * r.uniform(.09, .14)))
    for k in range(3):
        (o1, a), (o2, b) = heads[k], heads[(k + 1) % 3]
        way = unit(b - a)
        pole(a + (o1 + o2) * .03 - way * .07, b + (o1 + o2) * .03 + way * .07, .022, .022, 5, 0)
    for out, head in heads:
        # A webbing strap round the stake and the trunk, slack in the middle.
        a, b = head - UP * .16 + out * .035, UP * (head[1] - .20) - out * .055
        side = np.array([-out[2], 0, out[0]])
        for s_ in (-1, 1):
            rows = []
            for t in (0, .5, 1):
                p = a + (b - a) * t + side * s_ * .040 - UP * .02 * (t == .5)
                rows += [[*(p + UP * y), *(side * s_), 1, 1, 1, -1, 0, -2, *out, *UP, t, y, .4, -5, 1, 1, 0, 0, 0] for y in (-.022, .022)]
            mesh.add(rows, ((0, 1, 2), (1, 3, 2), (2, 3, 4), (3, 5, 4)))


def tubes(v, tris):
    """The limbs of an old tree, thickest part first: each a list of rings (middle, radius)."""
    ids, back = np.unique(tris, return_inverse=True)
    group = np.arange(len(ids))
    back = back.reshape(-1, 3)
    while True:
        low = group[back].min(1)
        new = group.copy()
        for k in range(3): np.minimum.at(new, back[:, k], low)
        if (new == group).all(): break
        group = new
    out = []
    for g in np.unique(group):
        q = v[ids[group == g]].astype("f8")
        if (q[:, 21] != -1).any(): continue
        turns = [q[q[:, 19] == t, :3] for t in np.unique(q[:, 19])]
        rings = [(t.mean(0) if len(t) < 3 else t[:-1].mean(0), np.linalg.norm(t - t[:-1].mean(0), axis=1).mean()) for t in turns if len(t) > 3]
        if len(rings) > 1: out.append(rings)
    return out


def collars(mesh, v, tris):
    """Where a main limb leaves the trunk the wood swells into it. part.x is .48: bark to the
    shader, but not wood that a car can hit."""
    limbs = tubes(v, tris)
    trunk = v[np.unique(tris[(v[tris, 21] == -1).all(1) & (np.hypot(v[tris[:, 0], 0], v[tris[:, 0], 2]) < .2)])]
    for rings in limbs:
        (a, r0), (b, r1) = rings[:2]
        if r0 < .019: continue
        d = unit(b - a)
        # How thick the trunk is there says where the limb comes out of it.
        near = trunk[np.abs(trunk[:, 1] - a[1]) < .12, :3]
        middle = np.array([near[:, 0].mean(), a[1], near[:, 2].mean()]) if len(near) > 5 else a
        wide = np.median(np.hypot(near[:, 0] - middle[0], near[:, 2] - middle[2])) if len(near) > 5 else r0
        wide = min(max(wide, r0), r0 * 2.6)
        slant = max(np.hypot(d[0], d[2]), .45)
        out = wide / slant
        e = unit(np.cross(d, UP + [.01, 0, .02])); f = np.cross(e, d)  # f is the limb's upper side
        length = np.linalg.norm(b - a)
        rows, n = [], 7
        for s, k in ((-4.5 * r0, .22), (-.4 * r0, 1.10), (max(out, r0) + r0 * .3, 1.30), (min(max(out, r0) + r0 * 3.6, length * .95), .97)):
            radius = (r0 + (r1 - r0) * np.clip(s / length, 0, 1)) * k
            # It starts as a rib that rises out of the trunk, so the limb's own cut end is covered.
            at = a + d * s if s > -r0 else a + unit(d + 1.6 * UP) * s
            for j in range(n + 1):
                t = j / n * 2 * np.pi
                m = e * np.cos(t) + f * np.sin(t)
                rows.append([*(at + m * radius), *unit(m + d * .2 * (s > 0) - d * .3 * (s < 0)), 1, 1, 1, 0, 0, 0, *e, *d, j / n, 2 + s * 8, .48, -1, 0, .7, 0, 0, 0])
        mesh.add(rows, [t for i in range(3) for j in range(n) for t in ((i * 8 + j, i * 8 + j + 1, i * 8 + j + 9), (i * 8 + j, i * 8 + j + 9, i * 8 + j + 8))])


def daylight(cards, points):
    """How much of the sky a point sees through the leaves: 0 deep inside the crown, 1 outside.
    cards are (middle, leaf area)."""
    n, wide = 44, 1.5
    grid = np.zeros((n, n, n))
    at, area = np.array([c for c, _ in cards]), np.array([a for _, a in cards])
    cell = np.clip(((at + wide) / (2 * wide) * n).astype(int), 0, n - 1)
    np.add.at(grid, tuple(cell.T), area / (2 * wide / n) ** 3)
    for axis in range(3): grid = (np.roll(grid, 1, axis) + 2 * grid + np.roll(grid, -1, axis)) / 4
    seen = total = 0
    for up, count, weight in ((1., 1, 1.), (.75, 5, 1.), (.30, 7, .8), (-.15, 5, .35)):
        for k in range(count):
            q = (k + up) / count * 2 * np.pi
            way = np.array([np.cos(q) * np.sqrt(1 - up * up), up, np.sin(q) * np.sqrt(1 - up * up)])
            depth = 0
            for step in range(1, 22):
                p = ((points + way * step * .065 + wide) / (2 * wide) * n).astype(int)
                depth = depth + np.where(((p >= 0) & (p < n)).all(1), grid[tuple(np.clip(p, 0, n - 1).T)], 0) * .065 * .5
            seen, total = seen + weight * np.exp(-depth), total + weight
    return seen / total


def broad_leaves(mesh, v, tris, seed):
    """One large spray for each old one: what a street tree's shadow is cast by."""
    r = np.random.default_rng(seed)
    for c in tris[v[tris[:, 0], 20] < .5].reshape(-1, 6):
        q = v[[c[0], c[1], c[2], c[5]]].astype("f8")
        root, deep = q[0, 24:27], q[0, 23]
        low, high = q[:2, :3].mean(0), q[2:, :3].mean(0)
        grown, size = unit(high - low), np.linalg.norm(high - low)
        across = unit(q[1, :3] - q[0, :3])
        normal = lambda p: unit(np.array([p[0], (p[1] + .35) * .55, p[2]])) * .9 + .35 * unit(p - root) + .15 * UP
        mesh.card(root, grown, across, size * 1.06, size * 1.06 * r.uniform(.95, 1.15), 1, lambda p: deep, normal, q[0, 22], -1, root, -1, 1., .04, r.random() < .5, r.uniform(-.25, .25))
        rows = mesh.v[-4:]
        over = max(np.hypot(w[0], w[2]) for w in rows) - np.hypot(q[:, 0], q[:, 2]).max() * .90
        if over > 0:
            in_ = np.mean([[w[0], w[2]] for w in rows], 0)
            in_ = in_ / max(np.hypot(*in_), 1e-6) * over
            for w in rows: w[0] -= in_[0]; w[2] -= in_[1]


def street_leaves(old, mesh, v, tris, seed, detail, triangles):
    """The tree you stand under. From each of its branch ends a few twigs fan out, and along
    a twig hang metre-long sprays with leaves of their true size, to the left, to the right
    and one at its tip, as the shoots of a real branch do. Sprays that no light reaches are
    left out until the tree has at most the given number of triangles."""
    r = np.random.default_rng(seed)
    wood = tris[v[tris[:, 0], 20] > .5]
    mesh.keep(v, wood)
    if old["kind"] == 4: stakes(mesh)
    if detail > .5: collars(mesh, v, wood)
    cards = tris[v[tris[:, 0], 20] < .5].reshape(-1, 6)
    # The old sprays, by the branch end they hang from.
    ends = {}
    for c in cards:
        q = v[[c[0], c[1], c[2], c[5]]].astype("f8")
        ends.setdefault(tuple(q[0, 24:27].round(4)), []).append(q)
    low = detail < .6
    span = ((.155, .225) if old["kind"] == 5 else (.19, .27)) if not low else ((.24, .33) if old["kind"] == 5 else (.29, .40))
    sprays, twigs = [], []
    limbs = [[p for p, _ in rings] for rings in tubes(v, wood)]

    def back(root, way):
        """A place that far down the limb whose end this is, so that twigs don't fork like a star."""
        best = min(((np.linalg.norm(p - root), l, k) for l, line in enumerate(limbs) for k, p in enumerate(line)), key=lambda q: q[0])
        line, k, p = limbs[best[1]], best[2], root
        while k > 0 and way > 0:
            step = np.linalg.norm(line[k - 1] - p)
            if step >= way: return p + (line[k - 1] - p) * way / max(step, 1e-6)
            way, p, k = way - step, line[k - 1], k - 1
        return p

    for root, olds in ends.items():
        end = root = np.array(root)
        far = max(np.hypot(q[:, 0], q[:, 2]).max() for q in olds) * .93
        way = unit(sum(unit(q[2:, :3].mean(0) - q[:2, :3].mean(0)) for q in olds))
        length = np.mean([np.linalg.norm(q[2:, :3].mean(0) - q[:2, :3].mean(0)) for q in olds])
        out = unit(np.array([root[0], (root[1] + .35) * .55, root[2]]))
        side = unit(np.cross(way, UP + [.01, 0, .02])); top = np.cross(side, way)
        turn = r.uniform(0, 7)
        for j in range(3 if low else 4):
            a = turn + (j + r.uniform(-.25, .25)) * 2 * np.pi / (3 if low else 4)
            t = unit(way + r.uniform(.55, 1.05) * (np.cos(a) * side + .8 * np.sin(a) * top) - .12 * UP)
            reach = length * r.uniform(.55, .95)
            root = back(end, j * r.uniform(.03, .06))
            tip = root + t * reach - UP * reach * .10
            sag = root + (tip - root) * .5 + (r.normal(0, .06, 3) + UP * .05) * reach
            along = lambda f: root * (1 - f) ** 2 + (2 * sag - (root + tip) / 2) * 2 * f * (1 - f) + tip * f * f
            twigs.append((low and j > 0, root, along(.45), along(.82), unit(np.cross(t, r.normal(0, 1, 3)))))
            count = 3 if low else 4
            for k in range(count):
                s = r.uniform(*span)
                f = (k + 1) / count
                base = along(f if k < count - 1 else .80)
                # Leaves face the light: up and out of the crown, each spray in its own way.
                face = unit(UP * r.uniform(.15, 1.) + out * r.uniform(.25, 1.1) + r.normal(0, .38, 3))
                beside = unit(np.cross(t, face)) * (1 if (k + j) % 2 else -1)
                grown = t if k == count - 1 else unit(t * r.uniform(.45, .85) + beside * .85)
                grown = unit(grown + r.normal(0, .16, 3) - UP * (.10 + .22 * max(0, -root[1])))
                wide = s * r.uniform(.92, 1.12)
                # The crown keeps its surveyed radius.
                for _ in range(3):
                    over, p = max((np.hypot(p[0], p[2]), k_, p) for k_, p in enumerate(base + grown * s * v_ + unit(np.cross(grown, face)) * wide * u_ for u_ in (-.45, .45) for v_ in (.35, 1.)))[::2]
                    if over > far: base = base - p * [1, 0, 1] * (1 - far / over)
                # Nobody has to stoop: the lowest leaves end where the old crown did.
                if (base + grown * s)[1] < -1.12: grown = unit(grown + UP * ((-1.12 - (base + grown * s)[1]) / s + .15))
                sprays.append([len(twigs) - 1, root, base, grown, unit(np.cross(grown, face)), s, wide, out, r.random(), r.uniform(.88, 1.12), r.random() < .5, r.uniform(-.22, .22)])
    middle = lambda q: q[2] + q[3] * q[5] * .55
    area = lambda q: q[5] * q[6] * .47
    triangles -= len(mesh.i)
    # A spray by itself above the crown would seem to float.
    mids = np.array([middle(q) for q in sprays])
    third = np.sort(np.linalg.norm(mids[:, None] - mids[None], axis=2), axis=1)[:, 3]
    lone = third > np.median(third) * 1.9
    sprays = [q for q, alone in zip(sprays, lone) if not alone]
    while True:
        light = daylight([(middle(q), area(q)) for q in sprays], np.array([middle(q) for q in sprays]))
        kept = {q[0] for q in sprays if not twigs[q[0]][0]}
        spare = len(sprays) - (triangles - 3 * len(kept)) // 2
        if spare <= 0: break
        gone = set(np.argsort(light)[:max(1, min(spare, len(sprays) // 12))])
        sprays = [q for k, q in enumerate(sprays) if k not in gone]
    ends_ = np.array([p for q in sprays for p in (q[2], q[2] + q[3] * q[5])])
    light = daylight([(middle(q), area(q)) for q in sprays], ends_).reshape(-1, 2)
    gain = 1.15
    for _ in range(20): gain *= (LIGHT - .10) / (np.clip(.10 + gain * light ** .6, .10, 1.05).mean() - .10)
    print(f"  {len(sprays)} sprays, {lone.sum()} lone, gain {gain:.2f}, leaf area {sum(map(area, sprays)) / np.pi:.1f} times the ground, light {np.percentile(light, [5, 25, 50, 75, 95]).round(2)}")
    thick = .0050 if old["kind"] == 4 else .0038
    for k in kept:
        _, a, b, c, e = twigs[k]
        t = unit(c - a)
        # The ribbon turns a quarter on its way, so it is never seen edge-on all along.
        g = np.cross(t, e)
        row = lambda p, side, u, w, e=e: [*p, *unit(np.cross(t, e) + side * e), 1, 1, 1, 0, 0, 0, *e, *t, u, w, .48, -1, 0, .30, 0, 0, 0]
        mesh.add([row(a - e * thick, -1, 0, 2), row(a + e * thick, 1, .2, 2), row(b - g * thick * .7, -1, 0, 3, g), row(b + g * thick * .7, 1, .2, 3, g), row(c, 0, .1, 4, g)], ((0, 1, 2), (1, 3, 2), (2, 3, 4)))
    for (_, root, base, grown, across, s, wide, out, own, tone, flip, bend), (a, b) in zip(sprays, light):
        face = unit(np.cross(across, grown))
        if face @ (out + .4 * UP) < 0: face = -face
        normal = lambda p: unit(np.array([p[0], (p[1] + .35) * .55, p[2]])) * .75 + .40 * unit(p - root) + .15 * UP + .35 * face
        shade = lambda p: float(np.clip((.10 + gain * (a + (b - a) * np.clip((p - base) @ grown / s, 0, 1)) ** .6), .10, 1.05))
        mesh.card(base, grown, across, s, wide, 0, shade, normal, own, -1, base, -1, tone, .01, flip, bend)


def write(name, magic, meta, meshes):
    vb, ib, parts, nv, ni = [], [], [], 0, 0
    for keys, mesh, simple, shadow in meshes:
        hidden = 0
        if isinstance(shadow, tuple): hidden, shadow = shadow
        v, i = np.asarray(mesh.v, "<f4"), np.asarray(mesh.i, "<u4").ravel()
        own = v[v[:, 21] != -5, :3]  # the stakes are in metres
        lo, hi = own.min(0), own.max(0)
        if keys["kind"] in (0, 1, 6, 7):
            lo, hi = lo * ROOM[0] - ROOM[1], hi * ROOM[0] + ROOM[1]
        elif v[0, 21] == -6:
            # Cards grow by up to a third on small plants.
            lo, hi = lo - .14, hi + .14
        parts.append(dict(**keys, first=ni + hidden * 3, count=len(i) - hidden * 3, vertices=len(v), simple=None if simple is None else [ni, simple * 3], shadow=None if shadow is None else [ni, shadow * 3], bounds=[lo.tolist(), hi.tolist()]))
        vb.append(v.tobytes()); ib.append((i + nv).astype("<u4").tobytes())
        nv += len(v); ni += len(i)
    # The far spruce and pine have the same branches and cast the near ones' shadows.
    for near, far in ((9, 3), (10, 11)):
        if len(parts) == 15: parts[near]["shadow"] = [parts[far]["first"], parts[far]["count"]]
    assert np.isfinite(np.frombuffer(b"".join(vb), "<f4")).all()
    meta = dict(format=meta["format"], three=meta["three"], sources=meta["sources"], generator="assets/trees/crowns.py", vertex_stride=108, vertices=nv, indices=ni, parts=parts)
    text = json.dumps(meta, separators=(",", ":")).encode()
    payload = b"".join(vb + ib)
    head = bytearray(64)
    head[:8] = magic
    struct.pack_into("<IIII", head, 8, 1, len(text), nv, ni)
    head[32:] = hashlib.sha256(text + payload).digest()
    raw = bytes(head) + text + payload
    out = bytearray(gzip.compress(raw, 9, mtime=0))
    # New files, then renamed: other checkouts may share the old ones by hard link.
    (BANK / f"{name}.bin.gz.new").write_bytes(out)
    (BANK / f"{name}.json.new").write_text(json.dumps(dict(meta, raw_bytes=len(raw), raw_sha256=hashlib.sha256(raw).hexdigest(), encoded_bytes=len(out)), indent=2) + "\n", newline="\n")
    for end in "bin.gz", "json": (BANK / f"{name}.{end}.new").replace(BANK / f"{name}.{end}")
    print(name, "raw", len(raw), "json", len(text), "encoded", len(out), "vertices", nv, "indices", ni, "gpu", len(payload), hashlib.sha256(raw).hexdigest())
    for p in parts: print("  kind", p["kind"], p.get("detail", ""), p["count"] // 3, "triangles", p["simple"] and p["simple"][1] // 3)


def main():
    magic, meta, v, parts = load("standing-trees-v2.bin.gz")
    # (boughs in the layer, distance from the trunk, height, size), from the top down
    small = [(1, .10, .26, .42), (4, .42, .10, .42), (6, .70, -.15, .36), (3, .46, -.36, .36)]
    large = [(2, .16, .30, .34), (5, .40, .17, .35), (8, .66, .0, .32), (7, .84, -.22, .27), (4, .52, -.38, .32)]
    crowns = []
    for kind, seed, layout in ((0, 71, small), (1, 72, large)):
        # As wide as the crowns they replace: the radius is surveyed.
        old = np.concatenate([v[np.unique(t)] for q, t in parts if q["kind"] in (kind, kind + 6)])
        old = width(old[(old[:, 11] > -1.5)])
        spread = 1.
        for _ in range(6):
            made = bough_crown(seed, layout, spread)
            new = width([row for m in made[1:] for row in m.v])
            spread *= old / new
        print(f"kind {kind}: reach {old:.3f} before, {new:.3f} now, spread {spread:.3f}")
        crowns.append(made)
    meshes = []
    # The old conifers' star-like arms reached 1.3 times the surveyed radius.
    def fit(plant, wanted):
        spread = 1.
        for _ in range(5): spread *= wanted / width([q for q in plant(spread).v if q[20] < .5])
        print(f"  {wanted:.3f} wide, spread {spread:.3f}")
        return plant(spread)

    green = evergreens
    spruces = [fit(lambda s: green.spruce(Mesh, 31, near, s), 1.12) for near in (False, True)]
    pines = [fit(lambda s: green.pine(Mesh, 8, near, s), 1.10) for near in (True, False)]
    plants = [*pines, *(fit(lambda s: f(Mesh, seed, s), .95) for f, seed in ((green.arching, 41), (green.dense, 42), (green.juniper, 43)))]
    for p, tris in parts + [(dict(kind=10 + k), None) for k in range(len(plants))]:
        kind, mesh, simple, shadow = p["kind"], Mesh(), None, None
        if kind in (3, 9): mesh = spruces[kind == 9]
        elif kind > 9: mesh = plants[kind - 10]
        elif kind < 2:
            trunk = tris[v[tris[:, 0], 11] < -1.5]
            wood, dense, first, more, _ = crowns[kind]
            mesh.keep(v, trunk)
            for m in (wood, dense): mesh.add(m.v, m.i)
            shadow = len(mesh.i)
            mesh.add(first.v, first.i)
            simple = len(mesh.i)
            mesh.add(more.v, more.i)
        elif kind in (4, 5): street_leaves(p, mesh, v, tris, 90 + kind, 1., (3986, 5108)[kind - 4])
        elif kind in (6, 7):
            fine = crowns[kind - 6][4]
            mesh.add(fine.v, fine.i)
        else:
            mesh.keep(v, tris)
            simple = p["simple"] and p["simple"][1] // 3
        meshes.append((dict(kind=kind), mesh, simple, shadow))
    write("standing-trees-v3", magic, meta, meshes)
    magic, meta, v, parts = load("standing-tree-wood-v2.bin.gz")
    meshes = []
    for p, tris in parts:
        mesh = Mesh()
        low, kind = p["detail"] < .6, p["kind"]
        cast = None
        if low:
            # What casts the shadow comes first: fewer, larger sprays, and the wood.
            broad_leaves(mesh, v, tris, 90 + kind)
            hidden = len(mesh.i)
        street_leaves(p, mesh, v, tris, 90 + kind, p["detail"], (1523, 1835)[kind - 4] + hidden if low else (3355, 4339)[kind - 4])
        if low: cast = hidden, hidden + int((v[tris[:, 0], 20] > .5).sum()) + (111 if kind == 4 else 0)
        meshes.append((dict(detail=p["detail"], kind=kind), mesh, None, cast))
    write("standing-tree-wood-v3", magic, meta, meshes)


if __name__ == "__main__":
    main()
