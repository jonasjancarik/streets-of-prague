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
    (-1.45, 0.921), (-1.05, 0.916), (-0.60, 0.905), (-0.15, 0.900), (0.30, 0.900), (0.75, 0.906),
    (1.15, 0.915), (1.50, 0.917), (1.80, 0.901), (2.03, 0.852), (2.20, 0.742), (2.302, 0.560),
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
    ([(0, .345), (4, .310), (6, .268), (13, .258), (15, .278), (19, .290)], [(0, .008), (4, .003), (6, .013), (13, .013), (16, .002), (19, .006)]),
    ([(0, .440), (4, .405), (6, .385), (9, .358), (13, .322), (15, .345), (19, .370)], [(0, .000), (4, .000), (6, .001), (13, .001), (16, .000), (19, .000)]),
    ([(0, .458), (4, .422), (6, .402), (9, .375), (13, .339), (15, .365), (19, .392)], [(0, .001), (4, .001), (6, .017), (13, .017), (16, .003), (19, .001)]),
    # The door hollows, then swells back out to meet the shoulder.
    ([(0, .540), (4, .515), (6, .495), (9, .478), (13, .462), (15, .470), (19, .480)], [(0, .002), (4, .002), (6, .029), (9, .034), (13, .028), (16, .006), (19, .005)]),
    ([(0, .610), (4, .610), (6, .640), (9, .620), (13, .595), (15, .575), (19, .560)], [(0, .004), (3, .005), (6, .017), (9, .023), (13, .017), (16, .012), (19, .015)]),
    # A shelf over the rear bumper; at the side the hollow under the shoulder.
    ([(0, .642), (3, .648), (4, .700), (6, .760), (9, .742), (13, .705), (15, .650), (19, .615)], [(0, .034), (3, .026), (4, .020), (6, .015), (9, .019), (13, .015), (16, .020), (19, .024)]),
    ([(0, .765), (3, .765), (4, .795), (6, .812), (9, .786), (13, .748), (15, .695), (19, .655)], [(0, .040), (3, .030), (4, .016), (6, .009), (9, .013), (13, .010), (16, .024), (19, .030)]),
    # The shoulder: three close rows make one sharp line from the tail lamp to the headlamp,
    # and carry it across the tailgate as a small ledge.
    ([(0, .886), (3, .880), (4, .869), (6, .846), (9, .812), (13, .774), (15, .727), (19, .686)], [(0, .036), (3, .024), (6, -.008), (9, -.007), (13, -.007), (16, .029), (19, .037)]),
    ([(0, .894), (3, .888), (4, .877), (6, .854), (9, .820), (13, .782), (15, .735), (19, .694)], [(0, .040), (3, .028), (6, -.001), (9, .000), (13, .000), (16, .033), (19, .041)]),
    ([(0, .906), (3, .900), (4, .889), (6, .867), (9, .832), (13, .794), (15, .746), (19, .705)], [(0, .060), (3, .049), (6, .032), (9, .035), (13, .031), (16, .044), (19, .049)]),
    # Up to the window line at the side, the bonnet's shut line in front, the glass behind.
    ([(0, .950), (4, .938), (6, .918), (9, .880), (13, .847), (15, .775), (19, .722)], [(0, .082), (3, .074), (6, .055), (9, .058), (12, .062), (14, .078), (16, .062), (19, .062)]),
    ([(0, 1.006), (4, .994), (6, .968), (9, .926), (12, .906), (13, .890), (14, .858), (15, .806), (17, .752), (19, .738)], [(0, .110), (3, .100), (6, .074), (9, .076), (11, .080), (12, .098), (13, .120), (14, .130), (15, .112), (17, .088), (19, .084)]),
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
        out += 0.005 * (1 - step(d, ARCH + 0.024, ARCH + 0.040)) * step(np.abs(q[:, 1]), 0.70, 0.80)
    return out


# The glasshouse, from the foot of the glass to the edge of the roof.
FOOT = np.array([
    (-2.236, 0, 1.006), (-2.226, .33, 1.005), (-2.188, .585, 1.001), (-2.085, .755, .993), (-1.86, .826, .982),
    (-1.40, .838, .963), (-.95, .834, .945), (-.45, .828, .929), (.05, .827, .917), (.50, .826, .909),
    (.88, .812, .904), (1.115, .755, .906), (1.245, .605, .916), (1.318, .340, .928), (1.343, 0, .933),
])
HEAD = np.array([
    (-1.770, 0, 1.362), (-1.762, .29, 1.359), (-1.725, .470, 1.350), (-1.625, .570, 1.342), (-1.37, .612, 1.357),
    (-1.03, .642, 1.382), (-.71, .658, 1.399), (-.36, .663, 1.403), (-.02, .659, 1.396), (.18, .647, 1.382),
    (.300, .618, 1.364), (.385, .552, 1.351), (.432, .430, 1.352), (.460, .236, 1.357), (.470, 0, 1.359),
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
        return np.c_[corner[0] + 0.205 * (1 - a**2.3), corner[1] * q, corner[2] + 0.030 * (1 - a**2.2)]

    side = lambda s: top(COWL_CORNER + (BONNET_CORNER - COWL_CORNER) * np.asarray(s))

    def crown(s, q):
        a = np.abs(q)
        hump = np.sin(np.pi * np.clip(s, 0, 1) ** 0.86)
        fold = step(a, 0.80 - 0.16 * s, 0.735 - 0.16 * s)  # two creases run in towards the grille
        return hump * (0.030 * (1 - a**2.6) + 0.019 * fold)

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
    crown = lambda s, q: 0.026 * (1 - np.abs(q) ** 2.4) * np.sin(np.pi * np.clip(s, 0, 1)) ** 0.7
    return coons(end(last, m - 1), end(first, 0), side, crown)


def skins():
    away = lambda p: (p[0] * 0.3, p[1], 0.05)
    lower = Skin3(_low, away, flare)
    upper = Skin3(_up, away)
    bonnet = Skin3(_bonnet(), (0, 0, 1))
    roof = Skin3(_roof(), (0, 0, 1))
    return lower, upper, bonnet, roof
