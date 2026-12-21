"""The skins of the modern estate: every line the eye follows is a row of design points.

Proportions sit among the family estates that line Prague streets: 4.70 m long, 1.83 wide,
1.48 high on a 2.75 m wheelbase, wheels 0.62 m, glass a little under a third of the height.
The wheels, door hinges and cabin are the game's, so nothing it relies on moves.
"""

import numpy as np

from panelwork import Skin3, clamped, loop_net, round_curve, spline, step

AXLES, HUB, ARCH = (1.46, -1.29), 0.31, 0.343
HINGE, POST, LATCH = 1.0, -0.10, -1.18

# Seen from above, at its widest: half the ring from the middle of the tail to the nose.
PLAN = np.array([
    (-2.352, 0), (-2.347, 0.30), (-2.318, 0.575), (-2.238, 0.772), (-2.07, 0.880), (-1.80, 0.912),
    (-1.45, 0.919), (-1.05, 0.917), (-0.60, 0.914), (-0.15, 0.913), (0.30, 0.913), (0.75, 0.914),
    (1.15, 0.916), (1.50, 0.915), (1.80, 0.901), (2.03, 0.852), (2.20, 0.742), (2.302, 0.560),
    (2.350, 0.300), (2.362, 0),
])
N = len(PLAN)
_ring = loop_net(np.c_[PLAN, np.zeros(N)])
_u = np.arange(N, dtype=float)
_way = round_curve(_ring, np.clip(_u + 1e-3, 0, N - 1)) - round_curve(_ring, np.clip(_u - 1e-3, 0, N - 1))
_way /= np.linalg.norm(_way, axis=1, keepdims=True)
OUT = np.c_[-_way[:, 1], _way[:, 0]]  # away from the car

# Columns by name, for the keys below: tail 0-3, corner 4, side 5-14, corner 15-16, nose 17-19.
# Each row: height and how far inside the widest outline, along the ring.
ROWS = [
    # The underside turns in, then the sill rolls up to a crisp lower edge.
    ([(0, .262), (4, .232), (6, .176), (13, .176), (15, .200), (19, .206)], [(0, .100), (4, .090), (6, .105), (13, .105), (16, .10), (19, .105)]),
    ([(0, .268), (4, .236), (6, .178), (13, .178), (15, .203), (19, .210)], [(0, .044), (4, .036), (6, .048), (13, .048), (16, .040), (19, .044)]),
    ([(0, .284), (4, .250), (6, .194), (13, .194), (15, .217), (19, .224)], [(0, .022), (4, .014), (6, .034), (13, .034), (16, .016), (19, .020)]),
    # Rocker, and the lower crease that lifts towards the rear wheel.
    ([(0, .345), (4, .310), (6, .268), (13, .262), (15, .278), (19, .290)], [(0, .006), (4, .002), (6, .017), (13, .017), (16, .002), (19, .004)]),
    ([(0, .440), (4, .405), (6, .372), (9, .346), (13, .322), (15, .345), (19, .370)], [(0, .000), (4, .000), (6, .011), (13, .011), (16, .000), (19, .000)]),
    ([(0, .458), (4, .422), (6, .392), (9, .366), (13, .342), (15, .365), (19, .392)], [(0, .001), (4, .001), (6, .026), (13, .026), (16, .003), (19, .001)]),
    # The door hollows, then swells back out to meet the shoulder.
    ([(0, .560), (4, .530), (6, .500), (9, .480), (13, .462), (15, .470), (19, .490)], [(0, .004), (4, .004), (6, .034), (9, .037), (13, .033), (16, .008), (19, .006)]),
    ([(0, .640), (4, .640), (6, .645), (9, .625), (13, .600), (15, .585), (19, .580)], [(0, .008), (3, .010), (6, .021), (9, .025), (13, .021), (16, .014), (19, .020)]),
    ([(0, .695), (4, .742), (6, .775), (9, .750), (13, .712), (15, .672), (19, .645)], [(0, .050), (3, .038), (6, .017), (9, .019), (13, .016), (16, .026), (19, .036)]),
    # The shoulder: three close rows make one sharp line from the tail lamp to the headlamp,
    # and carry it across the tailgate as a small ledge.
    ([(0, .888), (3, .882), (4, .872), (6, .851), (9, .816), (13, .776), (15, .729), (19, .698)], [(0, .050), (3, .036), (6, -.006), (9, -.006), (13, -.006), (16, .036), (19, .047)]),
    ([(0, .897), (3, .891), (4, .881), (6, .860), (9, .825), (13, .785), (15, .738), (19, .706)], [(0, .053), (3, .039), (6, .001), (9, .001), (13, .001), (16, .040), (19, .051)]),
    ([(0, .910), (3, .904), (4, .894), (6, .873), (9, .837), (13, .797), (15, .749), (19, .717)], [(0, .068), (3, .055), (6, .032), (9, .034), (13, .030), (16, .053), (19, .062)]),
    # Up to the window line at the side, the bonnet's shut line in front, the glass behind.
    ([(0, .955), (4, .946), (6, .928), (9, .888), (13, .852), (15, .793), (19, .748)], [(0, .086), (3, .076), (6, .053), (9, .056), (12, .062), (14, .078), (16, .084), (19, .088)]),
    ([(0, 1.012), (4, 1.002), (6, .977), (9, .933), (12, .912), (13, .896), (14, .868), (15, .826), (17, .782), (19, .768)], [(0, .110), (3, .100), (6, .074), (9, .076), (11, .080), (12, .098), (13, .122), (14, .140), (15, .140), (17, .126), (19, .118)]),
]


def _lower():
    columns = np.arange(N)
    net = np.stack([
        np.c_[PLAN - OUT * spline(gap, columns)[:, None], spline(high, columns)] for high, gap in ROWS
    ])
    net[:, 0, 1] = net[:, -1, 1] = 0
    return loop_net(net)


LOWER = _lower()


def loop_surface(net):
    n = net.shape[1] - 2

    def f(s, t):
        return np.einsum("mr,rmc->mc", clamped(len(net), np.asarray(t)), round_curve(net, np.asarray(s) * (n - 1)))

    return f


def flare(q):
    """A flat band pressed out round each wheel, as wide as two fingers."""
    out = np.zeros(len(q))
    for axle in AXLES:
        d = np.hypot(q[:, 0] - axle, np.maximum(q[:, 2] - HUB, 0) + np.minimum(q[:, 2] - HUB, 0) * 0.35)
        out += 0.0075 * (1 - step(d, ARCH + 0.024, ARCH + 0.040)) * step(np.abs(q[:, 1]), 0.70, 0.80)
    return out


# The glasshouse, from the foot of the glass to the edge of the roof.
FOOT = np.array([
    (-2.236, 0, 1.012), (-2.226, .33, 1.011), (-2.188, .585, 1.007), (-2.085, .755, 1.000), (-1.86, .826, .990),
    (-1.40, .840, .972), (-.95, .842, .953), (-.45, .842, .936), (.05, .842, .924), (.50, .838, .915),
    (.84, .822, .910), (1.06, .762, .914), (1.185, .610, .925), (1.255, .340, .938), (1.280, 0, .943),
])
HEAD = np.array([
    (-1.800, 0, 1.374), (-1.792, .29, 1.371), (-1.755, .478, 1.362), (-1.655, .582, 1.353), (-1.40, .626, 1.366),
    (-1.05, .655, 1.390), (-.72, .670, 1.406), (-.36, .674, 1.409), (-.01, .670, 1.401), (.20, .657, 1.387),
    (.335, .627, 1.369), (.425, .560, 1.356), (.475, .436, 1.357), (.505, .240, 1.362), (.515, 0, 1.364),
])


def _upper():
    m = len(FOOT)
    ring = loop_net(np.c_[FOOT[:, :2], np.zeros(m)])
    u = np.arange(m, dtype=float)
    way = round_curve(ring, np.clip(u + 1e-3, 0, m - 1)) - round_curve(ring, np.clip(u - 1e-3, 0, m - 1))
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    out = np.c_[-way[:, 1], way[:, 0], np.zeros(m)]
    rows = []
    for t, bow in ((0, 0), (.16, .010), (.36, .019), (.58, .021), (.78, .015), (.92, .004), (.985, -.004)):
        rows.append(FOOT + (HEAD - FOOT) * t + out * bow)
    # Turn over the cant rail into the roof.
    rows.append(HEAD - out * 0.014 + (0, 0, 0.012))
    rows.append(HEAD - out * 0.040 + (0, 0, 0.0225))
    net = np.stack(rows)
    net[:, 0, 1] = net[:, -1, 1] = 0
    return loop_net(net)


UPPER = _upper()
_low, _up = loop_surface(LOWER), loop_surface(UPPER)


def coons(front, back, side, crown):
    """Fill between two cross curves q -> P and the rail joining their ends, then add a crown."""

    def f(s, t):
        s, t = np.asarray(s, float), np.asarray(t, float)  # s rear to front, t right to left
        q = 2 * t - 1
        a, b = back(q), front(q)
        r = side(s)
        l = r * (1, -1, 1)
        ends = np.ones_like(s)
        ba, bb, fa, fb = back(-ends), back(ends), front(-ends), front(ends)
        k, w = s[:, None], t[:, None]
        p = a * (1 - k) + b * k + l * (1 - w) + r * w
        p -= (ba * (1 - w) + bb * w) * (1 - k) + (fa * (1 - w) + fb * w) * k
        p[:, 2] += crown(s, q)
        return p

    return f


BONNET_CORNER, COWL_CORNER = 15.35, 12.05  # columns of the lower ring, on its top row


def _bonnet():
    top = lambda u: _low(np.asarray(u) / (N - 1), np.ones(len(u)))

    def front(q):
        u = N - 1 - (N - 1 - BONNET_CORNER) * np.abs(q)
        p = top(u)
        p[:, 1] *= np.sign(q)
        return p

    corner = top(np.array([COWL_CORNER]))[0]

    def back(q):
        a = np.abs(q)
        return np.c_[corner[0] + 0.165 * (1 - a**2.3), corner[1] * q, corner[2] + 0.030 * (1 - a**2.2)]

    side = lambda s: top(COWL_CORNER + (BONNET_CORNER - COWL_CORNER) * np.asarray(s))

    def crown(s, q):
        a = np.abs(q)
        hump = np.sin(np.pi * np.clip(s, 0, 1) ** 0.86)
        fold = step(a, 0.80 - 0.16 * s, 0.735 - 0.16 * s)  # two creases run in towards the grille
        return hump * (0.034 * (1 - a**2.6) + 0.015 * fold)

    return coons(front, back, side, crown)


def _roof():
    m = UPPER.shape[1] - 2
    top = lambda u: _up(np.asarray(u, float) / (m - 1), np.ones(len(u)))
    first, last = 3.0, 10.9

    def end(corner, centre):
        def curve(q):
            p = top(centre + (corner - centre) * np.abs(q))
            p[:, 1] *= np.sign(q)
            return p

        return curve

    side = lambda s: top(first + (last - first) * np.asarray(s))
    crown = lambda s, q: 0.030 * (1 - np.abs(q) ** 2.4) * np.sin(np.pi * np.clip(s, 0, 1)) ** 0.7
    return coons(end(last, m - 1), end(first, 0), side, crown)


def skins():
    away = lambda p: (p[0] * 0.3, p[1], 0.05)
    lower = Skin3(_low, away, flare)
    upper = Skin3(_up, away)
    bonnet = Skin3(_bonnet(), (0, 0, 1))
    roof = Skin3(_roof(), (0, 0, 1))
    return lower, upper, bonnet, roof
