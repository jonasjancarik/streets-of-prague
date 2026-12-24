"""Spruces, pines and garden bushes for crowns.py. All in the plant's own frame: its trunk at
the origin, its radius 1, y up. A conifer's foot is at y -2 and its top at 1.4, which the
shader fits to the real tree; a bush stands on y -.37 and is up to .75 high.

part   x 0 leaves, .2 dead twigs, 1 wood; y -6 marks these models; z on leaves the card's own
       random number, on wood how far up it is (2 a cone); w how much light reaches it
tuft   x the branch's own random number: the same branches are missing near by and far away
anchor where a card is fixed. Cards keep their true size on small and large trees.
The far tree is built from the same branches as the near one, with one card for each.
"""
import numpy as np

UP = np.array([0., 1, 0])
FOOT, TOP, SOIL = -2., 1.4, -.37
unit = lambda v: v / max(np.linalg.norm(v), 1e-9)
flat = lambda a: np.array([np.cos(a), 0, np.sin(a)])


def vertex(p, n, across, along, u, v, x, own, light, branch, at):
    return [*p, *unit(n), 1, 1, 1, branch, 0, -2, *across, *along, u, v, x, -6, own, light, *at]


def card(mesh, root, grown, across, size, width, normal, light, own, branch, fold=0., flip=False, dead=False):
    """A picture with its stem at the root. With a fold its two halves hang down like a roof,
    as spruce twigs do, so it is no thin line from any side."""
    grown = unit(grown)
    across = unit(across - grown * (across @ grown))
    face = np.cross(across, grown)
    if face @ normal(root + grown * size * .5) < 0: across, face = -across, -face
    rows, x = [], .2 if dead else 0.
    sides = (-1, 0, 1) if fold else (-1, 1)
    for v in (0, 1):
        for s in sides:
            way = across * np.cos(fold) * s - face * np.sin(fold) * abs(s)
            p = root + grown * size * v + way * width / 2
            u = .5 + .5 * (-s if flip else s)
            lean = across * s * np.sin(fold) + face * (np.cos(fold) if s else 1)
            rows.append(vertex(p, normal(p) * .8 + lean * .35, across * (-1 if flip else 1), grown, u, v, x, own, light(p), branch, root))
    n = len(sides)
    mesh.add(rows, [t for k in range(n - 1) for t in ((k, k + 1, n + k + 1), (k, n + k + 1, n + k))])


def tube(mesh, line, radii, sides, own, light, cone=False, cap=False):
    """Wood along a line of points. own gives how far up the tree a point is."""
    line = [np.asarray(p, "f8") for p in line]
    rows, tris = [], []
    for k, (p, r) in enumerate(zip(line, radii)):
        d = unit(line[min(k + 1, len(line) - 1)] - line[max(k - 1, 0)])
        e = unit(np.cross(d, [.3, .02, 1.]))
        f = np.cross(d, e)
        for j in range(sides + 1):
            a = j / sides * 2 * np.pi
            n = e * np.cos(a) + f * np.sin(a)
            rows.append(vertex(p + n * r, n, e, d, j / sides, -1, 1, 2. if cone else own(p), light, 0, p))
    for k in range(len(line) - 1):
        for j in range(sides):
            a, b = k * (sides + 1) + j, (k + 1) * (sides + 1) + j
            if radii[k] > 0: tris.append((a, a + 1, b + 1))
            if radii[k + 1] > 0: tris.append((a, b + 1, b))
    mesh.add(rows, tris)


def ribbon(mesh, line, wide, light, branch):
    """A bush's stem: a strip that turns on its way, so it is never edge-on all along."""
    rows = []
    for k, p in enumerate(line):
        d = unit(line[min(k + 1, len(line) - 1)] - line[max(k - 1, 0)])
        e = unit(np.cross(d, flat(k * 1.1 + branch * 7)))
        w = wide * (1 - .6 * k / (len(line) - 1))
        for s in (-1, 1): rows.append(vertex(p + e * w * s, np.cross(d, e) + e * s, e, d, .5 + .2 * s, -1, 1, .2, light(p), branch, line[0]))
    mesh.add(rows, [t for k in range(len(line) - 1) for t in ((2 * k, 2 * k + 1, 2 * k + 3), (2 * k, 2 * k + 3, 2 * k + 2))])


height = lambda p: float(np.clip((p[1] - FOOT) / (TOP - FOOT), 0, 1))


def spruce_width(y):
    t = np.clip((TOP - y) / 3.1, 0, 1)
    return (.05 + .95 * t ** .82) * (1 - .22 * np.clip((t - .84) / .16, 0, 1))


def spruce(make, seed, near, spread):
    """Whorls of branches: the top ones rise, the low ones hang and turn up again at their tips."""
    r = np.random.default_rng(seed)
    mesh = make()

    def light(p):
        out = np.hypot(p[0], p[2]) / max(spruce_width(p[1]) * spread, .06)
        return float(np.clip(.20 + .82 * np.clip(out, 0, 1.05) ** 1.15 * (.76 + .24 * height(p)), .10, 1.))

    normal = lambda p: unit(np.array([p[0], 0, p[2]])) * .85 + UP * .62
    branches, y, turn = [], -1.72, r.uniform(0, 7)
    while y < 1.22:
        t = (TOP - y) / 3.1
        count = 5 if y < .5 else 4
        turn += .63 + r.uniform(-.1, .1)
        for k in range(count):
            branches.append((y + r.uniform(-.075, .075), turn + (k + r.uniform(-.22, .22)) / count * 2 * np.pi, r.uniform(.76, 1.12)))
        # Weaker branches between the whorls.
        for k in range(2): branches.append((y + .5 * (.085 + .105 * t), r.uniform(0, 7), r.uniform(.45, .72)))
        y += .088 + .108 * t
    tube(mesh, [(0, -2.10, 0), (0, -1.72, 0), (.012, -.2, .01), (0, 1.22, 0)], (.070, .050, .034, .006), 7 if near else 4, height, .55)
    for y0, a, k in branches:
        # The same draws for the near and the far tree.
        q = np.random.default_rng(int(r.integers(1 << 31)))
        t = np.clip((TOP - y0) / 3.1, 0, 1)
        L = spruce_width(y0) * k * spread
        out, beside, own = flat(a), flat(a + np.pi / 2), q.random()
        rise, hook = .62 - 1.02 * t + q.uniform(-.10, .10), .34 * t
        bend = q.uniform(-.18, .18)
        line = lambda f: UP * (y0 + L * (rise * f + hook * f * f)) + out * L * f + beside * L * bend * f * f
        way = lambda f: unit(line(min(f + .04, 1.04)) - line(f - .04))
        fold = .66 + .40 * t
        if not near:
            if L < .44 and k < .74: continue
            f0 = .06
            a0, a1 = line(f0), line(1.)
            card(mesh, a0, a1 - a0, beside, np.linalg.norm(a1 - a0) * 1.02, max(.72 * L, .19), normal, light, q.random(), own, fold)
            continue
        size = .37
        steps = max(1, int(round((L - .12) / .235)))
        for j in range(steps):
            # From the tip inwards.
            end = 1.02 - j * .235 / L
            f = max(end - size * q.uniform(.92, 1.08) / L, .02)
            s = min(size, max((end - f) * L * 1.04, .16))
            wide = s * (.80 if j == 0 else 1.05) * q.uniform(.9, 1.12)
            inner = j > 1
            card(mesh, line(f), way(min(f + .5 * s / L, 1)) + q.normal(0, .05, 3), beside + q.normal(0, .12, 3), s, wide, normal, light, q.random(), own, 0. if inner else fold * q.uniform(.75, 1.25), q.random() < .5)
        if L > .50:
            # Side branches fill the fan between one branch and the next.
            for side in (q.choice((-1, 1)),):
                f = q.uniform(.44, .60)
                g = unit(way(f) + beside * side * q.uniform(.75, 1.05) - UP * .10)
                s = size * q.uniform(.78, .98) * min(1, L / .8 + .1)
                card(mesh, line(f), g, np.cross(UP, g) + q.normal(0, .15, 3), s, s * .85, normal, light, q.random(), own, fold, q.random() < .5)
    # The leader, and dead twigs round the trunk.
    for k in range(2):
        card(mesh, UP * 1.06, UP + flat(k) * .03, flat(k * 1.57 + .4), .36, .15, normal, lambda p: .95, r.random(), 0., 0.)
    if near:
        for k in range(9):
            a = k * 2.4
            root = UP * (-1.55 + k * .19)
            card(mesh, root, flat(a) - UP * .25, np.cross(flat(a), UP) * .5 + UP, .42 - k * .012, .34, normal, lambda p: .5, (.95 + k) / 7.13 % 1, .5, dead=True)
        for k in range(9):
            y0 = r.uniform(.25, .95)
            p = flat(r.uniform(0, 7)) * spruce_width(y0) * spread * r.uniform(.62, .84) + UP * y0
            tube(mesh, (p, p - UP * .024, p - UP * .052), (0, .0095, 0), 3, height, .8, True)
    return mesh


def pine(make, seed, near, spread):
    """A bare trunk to half its height, then crooked limbs that end in flat clouds of needles."""
    r = np.random.default_rng(seed)
    mesh = make()
    bend = lambda y: np.array([.055 * np.sin((y + 2) * 1.5), 0, .045 * np.sin((y + 2) * 1.1 + .4)])
    stem = lambda y: UP * y + bend(y)
    ys = (-2.10, -1.80, -1.1, -.35, .35, .95) if near else (-2.1, -.6, .95)
    tube(mesh, [stem(y) for y in ys], [np.interp(y, (-2.1, -1.8, -.35, .95), (.080, .058, .042, .014)) for y in ys], 8 if near else 4, height, .9)
    clouds = [(stem(1.10), .27, 0.), (stem(.92) + flat(1.) * .24, .25, .1), (stem(.90) + flat(4.) * .26, .25, .15)]
    turn = r.uniform(0, 7)
    for k in range(11):
        y0 = -.62 + k * .128 + r.uniform(-.03, .03)
        turn += 2.4 + r.uniform(-.3, .3)
        L = spread * r.uniform(.82, 1.08) * np.interp(y0, (-.6, -.2, .25, .8), (.62, .86, .82, .46))
        out, beside, own = flat(turn), flat(turn + 1.57), .1 + .8 * r.random()
        a, c = stem(y0), stem(y0) + out * L * .84 + UP * (.10 + .34 * L)
        b = a + (c - a) * .5 + UP * r.uniform(-.09, .02) + beside * r.uniform(-.09, .09)
        if near:
            tube(mesh, (a, b, c), (.024 * L + .008, .015, .006), 5, height, .8)
        else: tube(mesh, (a, c), (.026 * L + .008, .006), 3, height, .8)
        clouds.append((c + UP * .03, r.uniform(.22, .28), own))
        side = r.choice((-1, 1))
        if L > .5:
            e = b + (c - b) * .35 + beside * side * L * r.uniform(.30, .40) + UP * .09
            clouds.append((e, r.uniform(.19, .25), own))
            if near: tube(mesh, (b, e), (.012, .005), 3, height, .8)
    for at, size, own in clouds:
        q = np.random.default_rng(int(r.integers(1 << 31)))
        out = unit(np.array([at[0], .25, at[2]]) + 1e-6)
        normal = lambda p: unit((p - at) * [1, 1.6, 1] + 1e-6) * .7 + UP * .55 + out * .2

        def light(p):
            up = (p[1] - at[1]) / size
            return float(np.clip(.50 + .42 * up + .30 * np.hypot(*(p - at)[[0, 2]]) / size, .16, 1.))

        count = 13 if near else 5
        for k in range(count):
            a = k * 2.4 + q.uniform(-.3, .3)
            up = 1 - 1.25 * (k + .5) / count
            d = unit(flat(a) * np.sqrt(max(1 - up * up, 0)) + UP * up * .75 + q.normal(0, .12, 3))
            s = (.235 if near else .37) * q.uniform(.9, 1.14)
            root = at + d * [1, .55, 1] * size * (.42 if near else .12)
            grown = unit(d + UP * .28)
            card(mesh, root, grown, np.cross(grown, unit(UP + q.normal(0, .55, 3))), s, s * 1.04, normal, light, q.random(), own, 0., q.random() < .5)
    if near:
        for k in range(3):
            a = 1. + k * 2.2
            root = stem(-1.0 + k * .2)
            card(mesh, root, flat(a) - UP * .1, UP, .22, .20, lambda p: UP, lambda p: .6, (.95 + k) / 7.13 % 1, .5, dead=True)
    return mesh


def arching(make, seed, spread):
    """Forsythia or spiraea: many stems from one foot, that rise, lean out and hang over. The
    outer ones are low and touch the ground; some long shoots stand above the rest."""
    r = np.random.default_rng(seed)
    mesh = make()
    normal = lambda p: unit(p * [1, .8, 1] + UP * .25)
    light = lambda p: float(np.clip(.14 + .78 * np.linalg.norm((p - UP * -.05) * [1, 1.2, 1]) ** 1.4, .12, 1.))
    for k in range(42):
        a, own = k * 2.4 + r.uniform(-.35, .35), r.random()
        ring = (k + .5) / 42
        base = flat(a + r.uniform(-.8, .8)) * (.06 + .20 * r.random() * ring ** .5) + UP * (SOIL - .03)
        wild = k % 9 == 4
        reach = spread * (.16 + .82 * ring ** .7) * r.uniform(.80, 1.14)
        tall = (1.12 - .72 * ring ** 1.5) * r.uniform(.72, 1.) * (1.16 if wild else 1)
        side, curl = flat(a + np.pi / 2), r.uniform(-.14, .14)

        def line(f):
            up = np.sin(np.pi / 2 * min(f / .60, 1)) - max(f - .60, 0) ** 2 * (1.2 + 4.2 * ring) * (.3 if wild else 1)
            p = base + flat(a) * reach * f ** 1.2 + side * curl * f * f + UP * tall * up * .92
            return p * [1, 0, 1] + UP * max(p[1], SOIL - .03 + .10 * f)

        ribbon(mesh, [line(f) for f in (0, .28, .60, 1.)], .0085, lambda p: .45, own)
        n = 9
        for j in range(n):
            f = .20 + .80 * (j + .5) / n
            t = unit(line(f + .03) - line(f - .03))
            s = r.uniform(.21, .30) * (1.1 - .25 * f)
            beside = np.cross(t, unit(normal(line(f)) + r.normal(0, .25, 3))) * (1 if j % 2 else -1)
            grown = unit(t * .8 + beside * (.75 if j < n - 1 else 0) + r.normal(0, .12, 3))
            card(mesh, line(f), grown, np.cross(grown, unit(normal(line(f)) + r.normal(0, .35, 3))), s, s * r.uniform(.8, 1.), normal, light, r.random(), own, 0., r.random() < .5)
    return mesh


def dense(make, seed, spread):
    """Privet: twiggy and full of leaves almost to the ground, its outline in lumps."""
    r = np.random.default_rng(seed)
    mesh = make()
    lumps = [unit(np.array([np.cos(a) * .9, h, np.sin(a) * .9])) for a, h in ((.3, .1), (1.3, .7), (2.6, .0), (3.5, .8), (4.8, .15), (5.6, 1.2))]
    middle = UP * .06

    def edge(d):
        lump = max(np.exp(-((1 - d @ q) / .13)) for q in lumps)
        return np.array([.90, .66, .90]) * (.72 + .34 * lump) * spread

    normal = lambda p: unit((p - middle) * [1, 1.4, 1]) + UP * .2
    light = lambda p: float(np.clip(.02 + .92 * np.linalg.norm((p - middle) / edge(unit(p - middle))) ** 2.2 * (.72 + .28 * np.clip((p[1] + .3) / .8, 0, 1)), .10, 1.))
    for k in range(15):
        a = k * 2.4
        base = flat(a) * r.uniform(.05, .26) + UP * (SOIL - .03)
        ribbon(mesh, [base, base + flat(a + .3) * .10 + UP * .24, base + flat(a) * r.uniform(.2, .45) + UP * r.uniform(.5, .7)], .010, lambda p: .32, r.random())
    n = 400
    for k in range(n):
        up = 1 - 1.52 * (k + .5) / n
        d = unit(flat(k * 2.39996) * np.sqrt(max(1 - up * up, 0)) + UP * up + r.normal(0, .05, 3))
        deep = r.choice((.66, .82, .90), p=(.22, .38, .40))
        root = middle + d * edge(d) * deep
        if root[1] < SOIL + .16: root[1] = SOIL + .16 + r.uniform(0, .10)
        grown = unit(d * [1, .9, 1] + UP * .55 + r.normal(0, .32, 3))
        s = r.uniform(.17, .25)
        card(mesh, root, grown, np.cross(grown, unit(d + r.normal(0, .5, 3))), s, s * r.uniform(.85, 1.1), normal, light, r.random(), r.random(), 0., r.random() < .5)
    return mesh


def juniper(make, seed, spread):
    """Creeping juniper: plumes one above the other, reaching out and up from the middle, the
    inner ones steeper."""
    r = np.random.default_rng(seed)
    mesh = make()
    normal = lambda p: unit(p * [.7, 0, .7] + UP * .9)
    light = lambda p: float(np.clip(.14 + .62 * np.hypot(p[0], p[2]) ** 1.1 + .52 * max(p[1] - SOIL, 0), .12, 1.))
    for k in range(64):
        ring = ((k + .5) / 64) ** .55
        a, own = k * 2.4 + r.uniform(-.3, .3), r.random()
        lift = 1.30 - 1.12 * ring + r.uniform(-.12, .12)
        reach = spread * r.uniform(.72, 1.10) * (.74 + .24 * ring)
        base = flat(a + r.uniform(-.6, .6)) * .10 + UP * (SOIL + .04)
        line = lambda f: base + (flat(a) * np.cos(lift) + UP * np.sin(lift) * 1.5) * reach * f + UP * .16 * f * f
        if k % 5 == 0: ribbon(mesh, [line(0), line(.35), line(.8)], .014, lambda p: .4, own)
        for f, s in ((.30, .40), (.60, .42)) if ring > .45 else ((.52, .42),):
            t = unit(line(f + .05) - line(f))
            card(mesh, line(f), t + r.normal(0, .08, 3), np.cross(t, UP) + r.normal(0, .22, 3), s * r.uniform(.85, 1.1), s * .92, normal, light, r.random(), own, .42, r.random() < .5)
    return mesh
