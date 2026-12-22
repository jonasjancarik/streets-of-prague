"""Bodies of the modern hatchback, SUV and van, cut from skins as the estate is.

A class file gives its design points and its lines; `Shell` holds the skins and does the
work every body shares: arches, sills, doors, pillars, glass, lamps, floor and mirrors.
The estate has the same work in estate.py, bound to its own lines.

Metres, X forward, Y left, Z up; (a, b) are metres along and up a skin, as in panelwork.py.
"""

import math

import numpy as np

from panelwork import Shop, Skin3, clamped, dense, flow, inset, loop_net, mesh2, round_curve, rounded, spline, step, trim

UP = np.array([0, 0, 1.0])


def join(*lines):
    return np.concatenate([np.asarray(l, float).reshape(-1, 2) for l in lines])


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def outward(ring):
    """Directions away from the car round a half ring of plan points."""
    n = len(ring)
    net, u = loop_net(np.c_[ring[:, :2], np.zeros(n)]), np.arange(n, dtype=float)
    way = unit(round_curve(net, np.clip(u + 1e-3, 0, n - 1)) - round_curve(net, np.clip(u - 1e-3, 0, n - 1)))
    return np.c_[-way[:, 1], way[:, 0]]


def loop_surface(net):
    n = net.shape[1] - 2

    def f(s, t):
        return np.einsum("mr,rmc->mc", clamped(len(net), np.asarray(t)), round_curve(net, np.asarray(s) * (n - 1)))

    return f


def across_middle(keys, n, columns):
    """A row's keys along the half ring, carried over the centre plane so nothing creases there."""
    keys = sorted(keys)
    ends = [(-k, v) for k, v in keys[1:2]] + keys + [(2 * (n - 1) - k, v) for k, v in keys[-2:-1]]
    return spline(ends, columns)


def lower_skin(plan, rows):
    """From the turned-in underside to the foot of the glass. A row: height keys, inset keys."""
    n, columns, out = len(plan), np.arange(len(plan)), outward(plan)
    net = np.stack([np.c_[plan - out * across_middle(gap, n, columns)[:, None], across_middle(high, n, columns)] for high, gap in rows])
    net[:, 0, 1] = net[:, -1, 1] = 0
    return loop_surface(loop_net(net))


def seated(foot, low, root):
    """Set the glasshouse on the body's top edge and give the way the body runs up to it.

    `root`: (column, weight) keys, how far each column takes up the body's slope; columns past
    the last key stand on the scuttle and are left alone.
    """
    foot, way, weight = foot.copy(), np.zeros((len(foot), 3)), np.zeros(len(foot))
    s = np.linspace(0, 1, 4001)
    edge, below = low(s, np.ones(4001)), low(s, np.full(4001, 0.994))
    last = int(root[-1][0])
    for i in range(last + 1):
        k = 0 if i == 0 else np.argmin(((edge - foot[i]) ** 2).sum(1))
        foot[i] = edge[k]
        way[i] = unit(edge[k] - below[k])
    weight[: last + 1] = np.interp(np.arange(last + 1), *zip(*root))
    return foot, way, weight


def upper_skin(foot, head, bows=((0, 0), (0.16, 0.010), (0.36, 0.019), (0.58, 0.021), (0.78, 0.015), (0.92, 0.004), (0.985, -0.004)), rail=(0.014, 0.012, 0.040, 0.0225), way=None, weight=None):
    """The glasshouse, turned over the cant rail into the roof."""
    out = np.c_[outward(foot), np.zeros(len(foot))]
    rows = [foot + (head - foot) * t + out * bow for t, bow in bows]
    if way is not None:
        # Where a painted pillar grows out of the body, the first rows leave along the body's slope.
        tall = np.linalg.norm(head - foot, axis=1)
        starts = []
        for t, share in ((0.05, 1.0), (0.11, 0.72)):
            plain = foot + (head - foot) * t + out * 0.010 * t / 0.16
            starts.append(plain + (foot + way * (tall * t)[:, None] - plain) * weight[:, None] * share)
        rows[1:1] = starts
    rows += [head - out * rail[0] + (0, 0, rail[1]), head - out * rail[2] + (0, 0, rail[3])]
    net = np.stack(rows)
    net[:, 0, 1] = net[:, -1, 1] = 0
    return loop_surface(loop_net(net))


def coons(front, back, side, crown):
    """Fill between two cross curves q -> P and the rail joining their ends, then add a crown."""

    def f(s, t):
        s, t = np.asarray(s, float), np.asarray(t, float)  # s rear to front, t right to left
        q = 2 * t - 1
        a, b, r = back(q), front(q), side(s)
        l, ends = r * (1, -1, 1), np.ones_like(s)
        ba, bb, fa, fb = back(-ends), back(ends), front(-ends), front(ends)
        k, w = s[:, None], t[:, None]
        p = a * (1 - k) + b * k + l * (1 - w) + r * w
        p -= (ba * (1 - w) + bb * w) * (1 - k) + (fa * (1 - w) + fb * w) * k
        p[:, 2] += crown(s, q)
        return p

    return f


def bonnet_skin(low, n, corner, cowl, reach, lift, crown):
    """Between the wings: `corner` and `cowl` are columns of the lower ring on its top row."""
    top = lambda u: low(np.asarray(u, float) / (n - 1), np.ones(len(u)))

    def front(q):
        p = top(n - 1 - (n - 1 - corner) * np.abs(q))
        p[:, 1] *= np.sign(q)
        return p

    c = top(np.array([cowl]))[0]
    back = lambda q: np.c_[c[0] + reach * (1 - np.abs(q) ** 2.3), c[1] * q, c[2] + lift * (1 - np.abs(q) ** 2.2)]
    side = lambda s: top(cowl + (corner - cowl) * np.asarray(s))
    return coons(front, back, side, crown)


def roof_skin(up, m, first, last, crown):
    top = lambda u: up(np.asarray(u, float) / (m - 1), np.ones(len(u)))

    def end(corner, centre):
        def curve(q):
            p = top(centre + (corner - centre) * np.abs(q))
            p[:, 1] *= np.sign(q)
            return p

        return curve

    return coons(end(last, m - 1), end(first, 0), lambda s: top(first + (last - first) * np.asarray(s)), crown)


def lamp_map(loop, low, high):
    """(p, r) across a lamp: p inner to outer, r bottom to top, along its own two edges."""

    def edge(points):
        d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))]
        return lambda p: np.c_[np.interp(p, d / d[-1], points[:, 0]), np.interp(p, d / d[-1], points[:, 1])]

    a, b = edge(loop[low]), edge(loop[high])
    return lambda p, r: a(np.atleast_1d(p)) * (1 - np.atleast_1d(r)[:, None]) + b(np.atleast_1d(p)) * np.atleast_1d(r)[:, None]


def superellipse(n, power=0.62):
    t = np.linspace(0, math.tau, n, endpoint=False)
    soft = lambda k: np.sign(k) * np.abs(k) ** power
    return np.c_[soft(np.cos(t)), soft(np.sin(t))]


class Shell:
    # The flared band pressed round each wheel is lofted in rings of its own.
    FLARE = (0, 0.012, 0.0235, 0.030, 0.0365, 0.044, 0.056)
    PRESS = (0.024, 0.040)  # the band stands proud up to the first, and is gone at the second
    LAPS = (0.44, 0.57)  # how far in the wheel wells reach, front and rear

    def __init__(self, plan, rows, foot, head, axles, hub, arch, bonnet, roof, lip=0.005, root=None):
        self.axles, self.hub, self.arch, self.lip = axles, hub, arch, lip
        self.rim = arch + self.FLARE[-1]
        self.n, self.m = len(plan), len(foot)
        self.low = lower_skin(plan, rows)
        foot, way, weight = seated(foot, self.low, root) if root else (foot, None, None)
        self.up = upper_skin(foot, head, way=way, weight=weight)
        away = lambda p: (p[0] * 0.3, p[1], 0.05)
        self.L, self.U = Skin3(self.low, away, self.flare), Skin3(self.up, away)
        self.BONNET = Skin3(bonnet_skin(self.low, self.n, *bonnet), (0, 0, 1))
        self.ROOF = Skin3(roof_skin(self.up, self.m, *roof), (0, 0, 1))
        self.LA, self.LB = self.L.size
        self.UA, self.UB = self.U.size

    def flare(self, q):
        """A flat band pressed out round each wheel, as wide as two fingers."""
        out = np.zeros(len(q))
        for axle in self.axles:
            d = np.hypot(q[:, 0] - axle, np.maximum(q[:, 2] - self.hub, 0) + np.minimum(q[:, 2] - self.hub, 0) * 0.35)
            out += self.lip * (1 - step(d, self.arch + self.PRESS[0], self.arch + self.PRESS[1])) * step(np.abs(q[:, 1]), 0.80 * self.width, 0.92 * self.width)
        return out

    width = 0.87  # half the body, over the arches

    # ---- lines on the lower skin
    def line(self, spots, gap=0.05, skin=None):
        return flow((skin or self.L).find(spots), None, gap)

    def lx(self, x):
        """The lower skin's top edge at x."""
        return self.L.along(0, x, self.LB)[0]

    def ring(self, axle, r, start, end, turn=6.0):
        n = max(2, math.ceil(abs(end - start) / turn))
        return [("x", axle + r * math.cos(k), self.hub + r * math.sin(k)) for k in np.radians(np.linspace(start, end, n + 1))]

    def arch_band(self, axle, start, end, ground=(None, None), ledge=()):
        """Rings of (a, b) from one angle to another, straight down to `ground` below the hub.

        `ledge`: the heights between which the side breaks. Each ring gets a point on the skin's
        rows there, or the band would cut across the break and tear its reflections.
        """
        plain = np.radians(np.linspace(start, end, max(2, math.ceil(abs(end - start) / 6)) + 1))
        rows, lines = [], []
        if ledge:
            foot = start if ground[0] is not None else end  # the end of the band that reaches down the side
            edge = self.L.find([("x", axle + self.rim * (1 if foot < 90 else -1), z) for z in ledge])[:, 1]
            lines = self.L.rows[(self.L.rows > edge[0]) & (self.L.rows < edge[1])]
            lines = lines[np.unique(np.linspace(0, len(lines) - 1, 3).round().astype(int))]
        for d in self.FLARE:
            r, spots, angles = self.arch + d, [], plain.copy()
            if len(lines):
                fine = np.linspace(plain[0], plain[-1], 90)
                b = self.L.find([("x", axle + r * math.cos(k), self.hub + r * math.sin(k)) for k in fine])[:, 1]
                side = slice(None, 45) if foot == start else slice(45, None)
                order = np.argsort(b[side])
                spot = np.sort(np.interp(lines, b[side][order], fine[side][order]))
                # The nearest run of points moves onto the break; the ends stay where they are.
                i = int(np.clip(np.abs(plain - spot.mean()).argmin() - len(spot) // 2, 1, len(plain) - 1 - len(spot)))
                angles[i : i + len(spot)] = spot
            if ground[0] is not None:
                spots += [("x", axle + r * (1 if start < 90 else -1), z) for z in np.linspace(ground[0], self.hub, 4)[:-1]]
            spots += [("x", axle + r * math.cos(k), self.hub + r * math.sin(k)) for k in angles]
            if ground[1] is not None:
                spots += [("x", axle + r * (1 if end < 90 else -1), z) for z in np.linspace(self.hub, ground[1], 4)[1:]]
            rows.append(self.L.find(spots))
        return rows

    def leg(self, axle, k, down=True):
        """The straight end of an arch, from the hub's height to the sill's lower edge."""
        x = axle + k * self.arch
        p = [*self.L.find([("x", x, z) for z in (self.hub, 0.87 * self.hub, 0.75 * self.hub)]), (self.L.along(0, x, 0.0)[0][0], 0.0)]
        return np.array(p if down else p[::-1])

    def middle(self, z, end):
        return np.array([self.LA if end > 0 else 0, self.L.find([("y", 0, z, end)])[0][1]])

    def half(self, spots, radius, end):
        """An opening across the car's middle: its outline from the centre plane out and back."""
        p = self.L.find(spots)
        p[0, 0] = p[-1, 0] = self.LA if end > 0 else 0
        return dense(rounded(p, [0, *np.broadcast_to(radius, len(p) - 2), 0], 4), 0.085, False)

    # ---- parts of the metal
    def panel(self, shop, mat, loop, holes=(), soft=None, skin=None, lift=0.0):
        skin = skin or self.L
        shop.panel(mat, skin, self.stitched(skin, trim(skin, loop, 0.0024, soft), soft), holes, lift)

    def stitched(self, skin, loop, soft=None, near=0.007):
        """Add a point wherever an outline crosses a row of the skin, so creases run on across a shut line.

        Not along `soft`, where the next piece has exactly these points and an extra one would open a crack.
        """
        on = np.zeros(len(loop), bool)
        if soft is not None and len(soft):
            on = ((loop[:, None] - np.asarray(soft)[None]) ** 2).sum(2).min(1) < 1e-10
        out = []
        for p, q, a, b in zip(loop, np.roll(loop, -1, 0), on, np.roll(on, -1)):
            out.append(p)
            if abs(q[1] - p[1]) < 1e-6 or (a and b):
                continue
            k = np.sort((skin.rows - p[1]) / (q[1] - p[1]))
            size = np.linalg.norm(q - p)
            for t in k[(k * size > near) & ((1 - k) * size > near)]:
                out.append(p + (q - p) * t)
        return np.array(out)

    def cut_at(self, line, level):
        """Split a shut line that runs downwards where it passes a height: (above, below)."""
        line = np.asarray(line, float)
        p = self.L.surface(line)
        drop = p[:, 2] - level(p[:, 0])
        k = int(np.flatnonzero(drop <= 0)[0])
        w = drop[k - 1] / (drop[k - 1] - drop[k])
        spot = line[k - 1] + (line[k] - line[k - 1]) * w
        return join(line[:k], spot), join(spot, line[k:])

    def clad(self, shop, loop, lift=0.0045):
        """A piece of plastic cladding that stands proud of the metal, with a wall all round."""
        loop = trim(self.L, loop, 0.003)
        shop.panel("Trim", self.L, loop, lift=lift)
        shop.edge("Trim", self.L, loop, lift + 0.004, start=lift)

    def bands(self, shop, rows, mat="Paint"):
        shop.band(mat, [self.L.point(q) for q in rows], [self.L.normal(q) for q in rows], False)

    def lips(self, shop, blacks):
        """Rolled arch lips, their liners and the closed ends of the wheel wells.

        `blacks`: for each axle, the heights ahead of and behind it where paint turns to plastic.
        """
        L = self.L
        for axle, lap, (ahead, behind) in zip(self.axles, self.LAPS, blacks):
            path = join(self.leg(axle, 1, False), self.line(self.ring(axle, self.arch, 0, 180)), self.leg(axle, -1))
            q = L.point(path)
            high = q[:, 2] > np.where(q[:, 0] > axle, ahead, behind) + 0.0015
            if high.any():
                first, last = np.flatnonzero(high)[[0, -1]]
                self.fold(shop, path[first : last + 1])
                self.fold(shop, path[: first + 1], "Trim")
                self.fold(shop, path[last:], "Trim")
            else:  # plastic all the way round
                self.fold(shop, path, "Trim")
            p = L.point(path, -0.014)
            out = unit(np.c_[p[:, 0] - axle, np.zeros(len(p)), np.maximum(p[:, 2] - self.hub, 0)])
            wall = p + out * 0.010
            inner = wall * (1, 0, 1) + (0, lap, 0)
            shop.band("Trim", [wall, inner], [-out] * 2, False)
            shop.sheet("Trim", inner[:, [0, 2]], lambda q: np.c_[q[:, 0], np.full(len(q), lap), q[:, 1]], (0, 1, 0))

    def fold(self, shop, path, mat="Paint"):
        """The arch lip: folded over and turned in, as the wheel arch of a pressed wing is."""
        n, p = self.L.normal(path), self.L.point(path)
        towards = np.array([min(self.axles, key=lambda x: abs(x - p[:, 0].mean())), 0, self.hub]) - p
        towards[:, 1] = 0
        towards[:, 2] = np.minimum(towards[:, 2], 0)
        towards = unit(towards)
        side = lambda a, c: unit(n * a + towards * c)
        rows = [p, p + towards * 0.002 - n * 0.0008, p + towards * 0.0032 - n * 0.004, p + towards * 0.0032 - n * 0.020]
        shop.band(mat, rows, [n, side(0.7, 0.7), side(0.1, 1), side(0, 1)], False)

    def cup(self, x, z, size=(0.092, 0.026)):
        """The outline of a finger cup behind a door pull."""
        c = self.L.find([("x", x, z)])[0]
        t = np.linspace(0, math.tau, 26, endpoint=False)
        shape = lambda k, e: np.sign(k) * np.abs(k) ** e
        return c + np.c_[size[0] * shape(np.cos(t), 0.8), size[1] * shape(np.sin(t), 0.9)]

    def pull(self, shop, cup, tilt=0.0, bar_mat="Paint", stations=17, round_=8):
        """A dished cup with a bar across it and a keyless button at its front."""
        L = self.L
        n, c = L.normal(cup), cup.mean(0)
        wide = np.ptp(cup[:, 0]) / 2
        rims = [cup, c + (cup - c) * 0.93, c + (cup - c) * 0.72, c + (cup - c) * 0.3]
        dish = [L.point(r, -d) for r, d in zip(rims, (0, 0.006, 0.019, 0.024))]
        shop.band("Paint", dish[:2], [n] * 2)
        shop.band("Trim", dish[1:], [n] * 3)  # dark plastic behind the pull, so it reads on any paint
        shop.panel("Trim", L, rims[-1], lift=-0.024)
        shop.edge("DoorSeam", L, cup, 0.003)
        t = np.sin(np.linspace(-1, 1, stations) * math.pi / 2)
        bar = c + np.c_[t * wide * 1.17, 0.004 + tilt * t]
        swell = np.maximum(np.cos(np.linspace(-1, 1, stations) * math.pi / 2), 1e-4)
        lift = 0.0165 * swell**0.5 - 0.003  # both ends sink into the door
        p, n = L.point(bar), L.normal(bar)
        w = np.maximum(0.25, swell**0.3)[:, None]
        rows, sides = [], []
        for a in np.linspace(0, math.tau, round_ + 1):
            rows.append(p + n * lift[:, None] + (n * 0.0055 * math.cos(a) + UP * 0.0125 * math.sin(a)) * w)
            sides.append(unit(n * math.cos(a) * 1.4 + UP * math.sin(a)))
        shop.band(bar_mat, rows, sides, False)

    def card(self, shop, loop, lining):
        """The inner face of a door, seen when it opens and through the glass."""
        rim = trim(self.L, loop)[::2]
        p = self.L.point(rim, -0.002)
        card = p * (0.985, 0, 1) + (0.015 * p[:, 0].mean(), lining, 0)
        away = p - p.mean(0)
        away[:, 1] = 0
        away = unit(away)
        shop.band("DoorTrim", [p, card], [away, away])
        shop.sheet("Seat", card[:, [0, 2]], lambda q: np.c_[q[:, 0], np.full(len(q), lining), q[:, 1]], (0, -1, 0))
        x0, x1 = card[:, 0].min(), card[:, 0].max()
        z = p[:, 2].min()
        shop.ball("DoorTrim", ((x0 + x1) / 2 + 0.05, lining - 0.020, z + 0.29), (0.25, 0.050, 0.040), 10, 5)
        shop.ball("DoorBright", (x1 - 0.20, lining - 0.010, z + 0.49), (0.060, 0.014, 0.013), 6, 3)

    # ---- openings and lamps
    def recess(self, shop, loop, depth, wall="LampHousing", floor="LampHousing", lean=-0.006, closed=True):
        shop.edge(wall, self.L, loop, depth, closed, lean)
        shop.panel(floor, self.L, trim(self.L, loop, 0.004), lift=-depth, every=5)

    def ribbon(self, shop, mat, at, p, r, lift, width, height=0.003, flat=True):
        """A flat light guide or bright bar along a smooth path across a lamp."""
        p, r = np.array(p, float), np.array(r, float)
        if len(p) > 2:
            way = np.r_[0, np.cumsum(np.hypot(np.diff(p), np.diff(r) * 0.25))]
            t = np.linspace(0, way[-1], 3 * len(p) - 2)
            p, r = spline(list(zip(way, p)), t), spline(list(zip(way, r)), t)
        path = np.concatenate([at(a, b) for a, b in zip(p, r)])
        shop.moulding(mat, self.L, path if len(p) > 2 else dense(path, 0.03, False), width, height, lift, False, flat)

    def projector(self, shop, spot, size, depth, turn=16, face=None, soft=0.62):
        """A lamp module: a rounded-square bezel falling away to a round glass, a lit slot behind it."""
        q, n = self.L.point(spot[None], -depth)[0], self.L.normal(spot[None])[0]
        face = unit(n * (1, 0.35, 0.4)) if face is None else unit(np.array(face, float))
        x = unit(np.cross(UP, face))
        y = np.cross(face, x)
        t = np.linspace(0, math.tau, turn, endpoint=False)
        square = lambda k: np.sign(k) * np.abs(k) ** soft
        flat = np.broadcast_to(face, (turn, 3))

        def outline(size, d, squared):
            a, b = (square(np.cos(t)), square(np.sin(t))) if squared else (np.cos(t), np.sin(t))
            return q + face * d + np.outer(a, x) * size * 1.12 + np.outer(b, y) * size

        spread = np.outer(np.cos(t), x) + np.outer(np.sin(t), y)
        shop.band("DarkChrome", [outline(size * 1.12, 0.020, True), outline(size * 1.06, 0.0225, True), outline(size * 0.99, 0.021, True)], [spread, flat, flat * 0.8 - spread * 0.6])
        shop.band("LampHousing", [outline(size * 0.99, 0.021, True), outline(size * 0.84, 0.004, False)], [-spread * 0.8 + flat * 0.6] * 2)
        rows, sides = [], []
        for a in np.linspace(0, math.pi / 2 - 0.02, 3):
            rows.append(outline(size * 0.84 * math.cos(a), 0.004 + size * 0.42 * math.sin(a), False))
            sides.append(spread * math.cos(a) + flat * math.sin(a))
        shop.band("ProjectorGlass", rows, sides)
        slot = lambda k: q + face * (0.005 + size * 0.5) + np.outer(np.cos(t), x) * size * 0.52 * k + np.outer(np.sin(t), y) * size * 0.15 * k + y * size * 0.10
        shop.band("Lamp", [slot(1), slot(0.02)], [flat, flat])

    def cover(self, shop, loop, mat="LensCover"):
        """A clear moulding that swells out of its opening, rounded over at the rim."""
        L, edge = self.L, trim(self.L, loop, 0.0015)
        at, tri = mesh2(edge, (), L.cols[::2], L.rows[::2], 0.35, inset(edge, 0.008)[::2])
        a, b = edge, np.roll(edge, -1, 0) - edge
        k = np.clip(((at[:, None] - a) * b).sum(2) / (b * b).sum(1), 0, 1)
        gap = at[:, None] - (a + b * k[:, :, None])
        far = np.linalg.norm(gap, axis=2)
        near = far.min(1)
        away = gap[np.arange(len(at)), far.argmin(1)] / np.maximum(near, 1e-6)[:, None]
        rise, slope = 0.0045 * (1 - np.exp(-near / 0.007)), (0.64 * np.exp(-near / 0.007))[:, None]
        e = 2e-3
        u = unit(L.point(at + (e, 0)) - L.point(at - (e, 0)))
        v = unit(L.point(at + (0, e)) - L.point(at - (0, e)))
        n = unit(L.normal(at) - (u * away[:, :1] + v * away[:, 1:]) * slope)
        shop.add(mat, L.point(at, rise - 0.001), n, tri)
        shop.seam(L, loop, 0.006, 0.004, "GlassSeal", True)

    def sensor(self, shop, spots):
        for c in self.L.find(spots):
            t = np.linspace(0, math.tau, 12, endpoint=False)
            shop.seam(self.L, c + 0.0115 * np.c_[np.cos(t), np.sin(t)], 0.0022, -0.0006, closed=True)

    def plate(self, ends, k, z, proud=None):
        """The plate stays flat for the registration's letters."""
        q = self.L.point(self.L.find([("y", y, z + d, k) for y in (0, 0.15, 0.26) for d in (-0.055, 0.055)]))
        x = np.abs(q[:, 0]).max() + ((0.008 if k > 0 else -0.006) if proud is None else proud)
        ends.box("Trim", (k * (x - 0.013), 0, z), (0.018, 0.530, 0.120))
        ends.patch("Plate", 1, 1, lambda u, v: (k * x, (u - 0.5) * 0.514, z + 0.108 * (v - 0.5)), (k, 0, 0))
        ends.patch("EUBlue", 1, 1, lambda u, v: (k * (x + 0.001), -k * (0.219 + 0.036 * u), z + 0.104 * (v - 0.5)), (k, 0, 0))

    # ---- the glasshouse
    def at(self, x, h):
        return self.U.along(0, x, h * self.UB)[0]

    def foot(self, u):
        return np.interp(u / (self.m - 1), self.U.s, self.U.a)

    def column(self, a, lo, hi, n=8):
        return np.c_[np.full(n, a), np.linspace(lo, hi, n) * self.UB]

    def across(self, a0, a1, h):
        return dense(np.array([(a0, h * self.UB), (a1, h * self.UB)]), 0.09, False)

    def lean(self, x, by, top, bend=0.0, n=9):
        """A shut line up the glasshouse from x at its foot, leaning `by` metres at the top."""
        return np.array([self.U.along(0, x + by * k + bend * k * (1 - k), k * top * self.UB)[0] for k in np.linspace(0, 1, n)])

    def pane(self, shop, loop, name, seal=0.010):
        """Side glass set a finger's width behind its frame, with a rubber run round it."""
        U = self.U
        shop.edge("GlassSeal", U, loop, 0.010, lean=-0.002)
        shop.panel("GlassSeal", U, trim(U, loop, 0.0), [inset(loop, seal + 0.001)], lift=-0.0045)
        shop.panel(name, U, inset(loop, seal), lift=-0.006)

    def screen(self, shop, edge, end, low, high, name, frit, radius=0.05):
        """Windscreen or tailgate glass with its printed black border, bonded flush."""
        U, UB = self.U, self.UB
        pane = dense(rounded(np.array([(end, low * UB), (edge, low * UB), (edge, high * UB), (end, high * UB)]), [0, radius, radius, 0]), 0.05)
        pane = trim(U, pane, 0.003)
        hole = trim(U, pane, frit)
        on = np.abs(pane[:, 0] - end) < 1e-6
        rim, inner = pane[~on], hole[~on]
        shop.band("GlassSeal", [U.point(rim, -0.002), U.point(inner, -0.002)], [U.normal(rim), U.normal(inner)], False)
        shop.panel(name, U, pane, lift=-0.0035)
        shop.panel("GlassSeal", U, trim(U, join((end, 0), (edge, 0), (edge, low * UB), (end, low * UB)), 0.0), lift=-0.004)
        shop.seam(U, rim, 0.012, 0.006, "GlassSeal")

    def cowl(self, shop, hinge, corner):
        """The plastic between bonnet, wings and screen."""
        n = 18
        top = np.linspace(np.interp(self.lx(hinge)[0], self.L.a, self.L.s) * (self.n - 1), corner, 5)
        wing = self.low(top / (self.n - 1), np.ones(5))
        lip = np.concatenate([wing, self.BONNET.f(np.zeros(n - 4), (np.linspace(1, 0, n - 4) + 1) / 2)[1:]])
        u = np.linspace(self.at(hinge, 0)[0], self.UA, len(lip))
        glass = self.U.point(np.c_[u, np.full(len(u), 0.03 * self.UB)], -0.004)
        rows = [lip - (0, 0, 0.006), lip * 0.55 + glass * 0.45 - (0, 0, 0.022), glass - (0, 0, 0.004)]
        shop.band("Trim", rows, [np.broadcast_to(UP, lip.shape)] * 3, False)

    def tread(self, shop, line, y, z, mat="DoorTrim"):
        """The top of the sill, stepped over on the way in: from the outer edge up to the floor."""
        p = self.L.point(line, -0.004)
        inner, lip = p.copy(), p.copy()
        inner[:, 1:] = y, z
        lip[:, 1:] = y + 0.030, z
        shop.band(mat, [p, lip, inner], [np.broadcast_to(unit(np.array([0, 0.5, 0.86])), p.shape), np.broadcast_to(unit(np.array([0, 0.25, 1.0])), p.shape), np.broadcast_to(UP, p.shape)], False)

    def waist(self, shop, x0, x1):
        """Under the window line the two skins meet behind a seal; one piece for each door."""
        n = max(3, int(abs(x1 - x0) / 0.09) + 2)
        side = np.linspace(self.at(x0, 0)[0], self.at(x1, 0)[0], n)
        p = self.U.surface(np.c_[side, np.zeros(n)])
        a = self.L.along(0, p[:, 0], np.full(n, self.LB))
        shop.band("GlassSeal", [self.L.point(a, -0.004), p - (0, 0.004, 0)], [np.broadcast_to((0, 0.6, 0.8), p.shape)] * 2, False)

    def underside(self, body, heights, dip=0.011):
        """A flat floor drawn in from the sills, open round the wheels."""
        edge = self.L.point(np.c_[np.linspace(0, self.LA, 60), np.zeros(60)])[:, :2]
        out = [(x, max(0, y)) for x, y in edge]
        for axle, lap in zip(self.axles, self.LAPS):
            x0, x1 = axle - self.arch - dip, axle + self.arch + dip
            before, after = [q for q in out if q[0] < x0], [q for q in out if q[0] > x1]
            out = before + [(x0, before[-1][1]), (x0, lap), (x1, lap), (x1, after[0][1])] + after
        loop = np.array(out)
        loop = dense(np.concatenate([loop, loop[1:-1][::-1] * (1, -1)]), 0.2)
        xs, zs = zip(*heights)
        Shop(body).sheet("Trim", loop, lambda q: np.c_[q, np.interp(q[:, 0], xs, zs)], (0, 0, -1), step=0.4)

    def mirror(self, door, s, at, size=(0.092, 0.118, 0.066), foot=(0.075, -0.115, -0.070), sweep=0.20, power=0.72, mat="Paint"):
        """A door mirror: painted shell over a black base, on a foot at the corner of the window.

        `at` is the middle of the shell, `size` its half depth, half width and half height,
        `foot` where the arm meets the door, from the middle.
        """
        c = np.array(at, float)
        deep, wide, high = size
        t = np.linspace(0, math.tau, 25)
        soft = lambda k: np.sign(k) * np.abs(k) ** power
        rows, sides = [], []
        # From the nose of the shell back to the rim round the glass.
        for x, k in ((1.0, 0.04), (0.93, 0.36), (0.74, 0.64), (0.42, 0.86), (0.02, 0.985), (-0.34, 1.0), (-0.52, 0.985)):
            y, z = soft(np.cos(t)) * k, soft(np.sin(t)) * k
            thin = 1 - 0.20 * (y + 1) / 2  # tapers towards its tip
            rows.append(c + np.c_[deep * x - sweep * wide * y, wide * y, high * z * thin + 0.05 * wide * y])
            ahead = max(0, x) ** 2 * 1.6 if mat == "Paint" else max(0, x) ** 8 * 24  # plastic shows the pole of the shell more than paint does
            sides.append(unit(np.c_[np.full(25, 0.15 + ahead), np.cos(t), np.sin(t)]))
        shop = Shop(door, s)
        cut = 13
        for coat, part in ((mat, slice(0, cut)), ("Trim", slice(cut - 1, 25))):
            shop.band(coat, [r[part] for r in rows], [n[part] for n in sides], False)
        rim = rows[-1]
        middle = rim.mean(0)
        inner = middle + (rim - middle) * 0.93 + (0.004, 0, 0)
        deepset = middle + (rim - middle) * 0.90 + (0.012, 0, 0)
        back = np.broadcast_to((-1.0, 0, 0), rim.shape)
        shop.band("Trim", [rim, inner, deepset], [back, back, back], False)
        shop.band("DoorMirror", [deepset, np.repeat(middle[None] + (0.012, 0, 0), 25, 0)], [back, back], False)
        # A slim repeater follows the leading edge.
        lamp = [rows[3][i] * 0.5 + rows[4][i] * 0.5 + unit(sides[4][i]) * 0.0012 for i in range(0, 9)]
        shop.tube("Optic", lamp[:7], 0.0042, 5)
        root, neck = c + foot, c + np.array([-0.1 * deep, -0.62 * wide, -0.72 * high])
        mid = (root + neck) / 2 + (0.004, 0.012, -0.012)
        shop.tube("Trim", [root, mid, neck], 0.023, 8)
        shop.ball("Trim", root, (0.052, 0.020, 0.028), 10, 5)
