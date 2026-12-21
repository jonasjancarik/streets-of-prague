"""The modern family estate, cut from the skins in estate_form.py.
blender -b --factory-startup --python-exit-code 1 -P assets/cars/estate.py [-- OUT.glb]
"""

import math
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from coachwork import Skin, finish, mirror, steps
from estate_form import ARCH, AXLES, BONNET_CORNER, COWL_CORNER, HINGE, HUB, LATCH, N, POST, skins
from panelwork import Shop, dense, flow, inset, inside, rounded, spline, trim

L, U, BONNET, ROOF = skins()
LA, LB = L.size
UA, UB = U.size
DOOR_FOOT = 0.318  # where the doors end over the sill
SILL = 0.294  # black below this, from wheel to wheel


def ring(axle, r, start, end, turn=6.0):
    """Points round a wheel, from `start` to `end` degrees above the horizontal, front first."""
    n = max(2, math.ceil(abs(end - start) / turn))
    t = np.radians(np.linspace(start, end, n + 1))
    return [("x", axle + r * math.cos(k), HUB + r * math.sin(k)) for k in t]


# The flared band pressed round each wheel is lofted in rings of its own.
FLARE = (0, .012, .0235, .030, .0365, .044, .056)
RIM = ARCH + FLARE[-1]


def arch_band(axle, start, end, ground=(None, None)):
    """Rings of (a, b) from one angle to another, straight down to `ground` below the hub."""
    angles = np.linspace(start, end, max(2, math.ceil(abs(end - start) / 6)) + 1)
    rows = []
    for d in FLARE:
        spots = []
        if ground[0] is not None:
            spots += [("x", axle + (ARCH + d) * (1 if start < 90 else -1), z) for z in np.linspace(ground[0], HUB, 4)[:-1]]
        spots += [("x", axle + (ARCH + d) * math.cos(k), HUB + (ARCH + d) * math.sin(k)) for k in np.radians(angles)]
        if ground[1] is not None:
            spots += [("x", axle + (ARCH + d) * (1 if end < 90 else -1), z) for z in np.linspace(HUB, ground[1], 4)[1:]]
        rows.append(L.find(spots))
    return rows


def leg(axle, k, down=True):
    """The straight end of an arch, from the hub's height to the sill's lower edge."""
    x = axle + k * ARCH
    p = [*L.find([("x", x, z) for z in (HUB, 0.27, 0.23)]), (L.along(0, x, 0.0)[0][0], 0.0)]
    return np.array(p if down else p[::-1])


def join(*lines):
    return np.concatenate([np.asarray(l, float).reshape(-1, 2) for l in lines])


def line(skin, spots, gap=0.05):
    return flow(skin.find(spots), None, gap)


# ---- the shut lines, each drawn once and shared by the panels on both sides of it
def lx(x):
    return L.along(0, x, LB)[0]


DOOR_FRONT = join(lx(HINGE), line(L, [("x", 1.0, 0.86), ("x", 0.999, 0.70), ("x", 0.992, 0.52), ("x", 0.975, 0.40), ("x", 0.958, DOOR_FOOT)]))
DOOR_POST = join(lx(POST), line(L, [("x", POST, 0.88), ("x", POST - 0.002, 0.60), ("x", POST - 0.006, DOOR_FOOT + 0.004)]))
CUT = ARCH + 0.068
DOOR_REAR = join(
    lx(LATCH),
    line(L, [("x", -1.177, 0.90), ("x", -1.168, 0.82), ("x", -1.150, 0.765), ("x", -1.118, 0.716), ("x", -1.078, 0.674), *ring(AXLES[1], CUT, 52, 0)]),
    line(L, [("x", AXLES[1] + CUT, 0.36), ("x", AXLES[1] + CUT + 0.004, DOOR_FOOT + 0.022)]),
)
SILL_FRONT = line(L, [("x", x, DOOR_FOOT + 0.004 * (0.958 - x) / 1.06) for x in np.linspace(0.958, POST - 0.006, 9)])
SILL_REAR = line(L, [("x", x, DOOR_FOOT + 0.004 + 0.018 * (POST - x) / 0.8) for x in np.linspace(POST - 0.006, AXLES[1] + CUT + 0.004, 8)])

# Tail lamp: along the tailgate, round the corner and into the wing.
TAIL = L.find([
    ("y", .345, .846, -1), ("y", .500, .812, -1), ("y", .650, .796, -1), ("y", .745, .792, -1), ("x", -2.165, .797),
    ("x", -2.080, .812), ("x", -1.985, .840), ("x", -1.900, .868), ("x", -2.000, .879), ("x", -2.120, .885),
    ("y", .745, .888, -1), ("y", .650, .889, -1), ("y", .500, .888, -1), ("y", .345, .884, -1),
])
TAIL = join(flow(TAIL[:8], 2)[:-1], flow(TAIL[7:], 2))
TAIL_LOW, TAIL_OUT, TAIL_TOP = 4, 10, 22  # where the tailgate and bumper meet it
# Headlamp: narrow, its top on the shoulder line, swept back into the wing.
HEAD = L.find([
    ("y", .512, .626, 1), ("y", .600, .617, 1), ("y", .685, .618, 1), ("x", 2.160, .628), ("x", 2.080, .650),
    ("x", 1.990, .682), ("x", 1.905, .718), ("x", 1.830, .757), ("x", 1.920, .749), ("x", 2.010, .736), ("x", 2.095, .722),
    ("y", .685, .706, 1), ("y", .600, .696, 1), ("y", .520, .690, 1),
])
HEAD = join(flow(HEAD[:8], 2)[:-1], flow(HEAD[7:], 2))
HEAD_OUT, HEAD_TOP = 10, 22

NOSE_CUT, TAIL_CUT = 34, 146  # degrees round the arch where the bumpers join
BUMPER_FRONT = flow(join(HEAD[HEAD_OUT], L.find([("x", 1.930, .625), ("x", 1.850, .563), ring(AXLES[0], RIM, NOSE_CUT, NOSE_CUT + 1)[0]])), None, .035)
BAND_WING = arch_band(AXLES[0], NOSE_CUT + .3, 180, (None, SILL + .002))
BAND_BUMPER = arch_band(AXLES[0], 0, NOSE_CUT - .3, (.236, None))
BUMPER_REAR = flow(join(TAIL[TAIL_OUT], L.find([("x", -2.010, .770), ("x", -1.890, .712), ("x", -1.750, .636), ring(AXLES[1], RIM, TAIL_CUT, TAIL_CUT + 1)[0]])), None, .035)
BAND_QUARTER = arch_band(AXLES[1], 0, TAIL_CUT - .3, (SILL + .002, None))
BAND_RUMP = arch_band(AXLES[1], TAIL_CUT + .3, 180, (None, .243))
GATE_LOW = line(L, [("y", .648, .745, -1), ("y", .636, .690, -1), ("y", .606, .648, -1), ("y", .545, .634, -1), ("y", .270, .632, -1), ("y", 0, .632, -1)])
GATE_LOW[-1, 0] = 0
GATE_HIGH = join(line(L, [("y", .656, .925, -1), ("y", .662, .970, -1)]), (L.along(1, .664, LB, -1)[0]))
CORNER = np.array([np.interp(BONNET_CORNER / (N - 1), L.s, L.a), LB])
VALANCE = line(L, [("y", 0, .412, -1), ("y", .300, .412, -1), ("y", .600, .408, -1), ("y", .720, .392, -1), ("y", .775, .340, -1), ("x", -2.170, .288), ("x", -2.080, .262), ("x", -1.900, .250), ("x", AXLES[1] - ARCH, .243)], .03)
VALANCE[0, 0] = 0
CHIN = line(L, [("x", AXLES[0] + ARCH, .232), ("x", 2.00, .238), ("x", 2.18, .246), ("y", .600, .252, 1), ("y", .300, .254, 1), ("y", 0, .254, 1)])
CHIN[-1, 0] = LA


SKIRT = line(L, [("x", x, SILL) for x in np.linspace(AXLES[0] - ARCH, AXLES[1] + ARCH, 14)])


def nose(z):
    return np.array([LA, L.find([("y", 0, z, 1)])[0][1]])


def tail(z):
    return np.array([0, L.find([("y", 0, z, -1)])[0][1]])


def half(spots, radius, end):
    """An opening across the car's middle: its outline from the centre plane out and back."""
    p = L.find(spots)
    p[0, 0] = p[-1, 0] = LA if end > 0 else 0
    return dense(rounded(p, [0, *np.broadcast_to(radius, len(p) - 2), 0], 4), 0.085, False)


GRILLE = half([("y", 0, .588, 1), ("y", .425, .593, 1), ("y", .492, .624, 1), ("y", .502, .676, 1), ("y", 0, .686, 1)], (.04, .03, .015), 1)
# One wide intake that turns up into a duct at each corner.
MOUTH = half(
    [("y", 0, .268, 1), ("y", .660, .272, 1), ("y", .775, .292, 1), ("y", .818, .335, 1), ("y", .826, .452, 1), ("y", .780, .456, 1),
     ("y", .700, .412, 1), ("y", .560, .396, 1), ("y", 0, .394, 1)],
    (.03, .02, .02, .012, .012, .03, .05), 1,
)
PLATE_BOX = half([("y", 0, .672, -1), ("y", .286, .672, -1), ("y", .286, .812, -1), ("y", 0, .812, -1)], (.022, .022), -1)


def recess(shop, skin, loop, depth, wall="LampHousing", floor="LampHousing", lean=-0.006, closed=True):
    """A pocket with walls and a floor. Its floor may close along the car's middle."""
    shop.edge(wall, skin, loop, depth, closed, lean)
    shop.panel(floor, skin, trim(skin, loop, 0.004), lift=-depth, every=2)


def lamp_map(loop, low, high):
    """(p, r) across a lamp: p inner to outer, r bottom to top, along its own two edges."""

    def edge(points):
        d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))]
        return lambda p: np.c_[np.interp(p, d / d[-1], points[:, 0]), np.interp(p, d / d[-1], points[:, 1])]

    a, b = edge(loop[low]), edge(loop[high])
    return lambda p, r: a(np.atleast_1d(p)) * (1 - np.atleast_1d(r)[:, None]) + b(np.atleast_1d(p)) * np.atleast_1d(r)[:, None]


def ribbon(shop, mat, skin, at, p, r, lift, width, height=0.003, flat=True):
    """A flat light guide or bright bar along a smooth path across a lamp."""
    p, r = np.array(p, float), np.array(r, float)
    if len(p) > 2:
        way = np.r_[0, np.cumsum(np.hypot(np.diff(p), np.diff(r) * 0.25))]
        t = np.linspace(0, way[-1], 3 * len(p) - 2)
        p, r = spline(list(zip(way, p)), t), spline(list(zip(way, r)), t)
    path = np.concatenate([at(a, b) for a, b in zip(p, r)])
    shop.moulding(mat, skin, path if len(p) > 2 else dense(path, 0.03, False), width, height, lift, False, flat)


def body_side(body, ends, doors, s):
    b, m = Shop(body, s), Shop(ends, s)
    front, rear = Shop(doors[1 if s > 0 else 2], s), Shop(doors[3 if s > 0 else 4], s)

    # ---- lower panels
    foot_front, foot_rear = np.array([DOOR_FRONT[-1]]), np.array([SILL_REAR[-1]])
    door1 = join(DOOR_FRONT, SILL_FRONT, DOOR_POST[::-1])
    door2 = join(DOOR_POST, SILL_REAR, DOOR_REAR[::-1])
    sill_end = L.find([("x", 0.958, SILL)])
    front_low, rear_low = (
        SKIRT[(SKIRT[:, 0] > sill_end[0, 0]) & (SKIRT[:, 0] < BAND_WING[-1][-1, 0])],
        SKIRT[(SKIRT[:, 0] < sill_end[0, 0]) & (SKIRT[:, 0] > BAND_QUARTER[-1][0, 0])],
    )
    quarter = join(
        lx(LATCH), DOOR_REAR, SILL_REAR[::-1], SILL_FRONT[::-1], foot_front, sill_end, rear_low,
        BAND_QUARTER[-1], BUMPER_REAR[::-1], TAIL[TAIL_OUT : TAIL_TOP + 1], GATE_HIGH,
    )
    wing = join(
        DOOR_FRONT[::-1], CORNER, HEAD[HEAD_TOP : HEAD_OUT - 1 : -1], BUMPER_FRONT, BAND_WING[-1], front_low, sill_end,
    )
    bumper = join(
        nose(.254), CHIN[CHIN[:, 0] > BAND_BUMPER[-1][0, 0]][::-1], BAND_BUMPER[-1], BUMPER_FRONT[::-1],
        HEAD[HEAD_OUT::-1], HEAD[: HEAD_TOP - 1 : -1], CORNER, (LA, LB), GRILLE[::-1], MOUTH[::-1],
    )
    rump = join(
        VALANCE[VALANCE[:, 0] < BAND_RUMP[-1][-1, 0]], BAND_RUMP[-1][::-1], BUMPER_REAR[::-1],
        TAIL[TAIL_OUT : TAIL_LOW - 1 if TAIL_LOW else None : -1], GATE_LOW,
    )
    gate = join(
        GATE_LOW[::-1], TAIL[TAIL_LOW::-1], TAIL[: TAIL_TOP - 1 : -1], GATE_HIGH, (0, LB), PLATE_BOX[::-1],
    )
    pulls = {}
    for shop, x in ((front, 0.055), (rear, -0.965)):
        c = L.find([("x", x, 0.782)])[0]
        t = np.linspace(0, math.tau, 26, endpoint=False)
        shape = lambda k, e: np.sign(k) * np.abs(k) ** e
        pulls[shop] = c + np.c_[0.092 * shape(np.cos(t), 0.8), 0.026 * shape(np.sin(t), 0.9)]
    gaps = lambda loop: trim(L, loop)
    # The skin bends round a finger cup as well, so give it a ring of its own points.
    L.extra = np.concatenate([*(c.mean(0) + (c - c.mean(0)) * k for c in pulls.values() for k in (1.10, 1.32))])
    b.panel("Paint", L, trim(L, wing, soft=BAND_WING[-1]))
    for shop, rows in ((b, BAND_WING), (m, BAND_BUMPER), (b, BAND_QUARTER), (m, BAND_RUMP)):
        shop.band("Paint", [L.point(q) for q in rows], [L.normal(q) for q in rows], False)
    front.panel("Paint", L, gaps(door1), [pulls[front]])
    rear.panel("Paint", L, gaps(door2), [pulls[rear]])
    flap = None
    if s < 0:
        c = L.find([("x", -1.725, 0.752)])[0]
        t = np.linspace(0, math.tau, 40, endpoint=False)
        flap = c + 0.072 * np.c_[np.sign(np.cos(t)) * np.abs(np.cos(t)) ** 0.62, np.sign(np.sin(t)) * np.abs(np.sin(t)) ** 0.62]
    b.panel("Paint", L, trim(L, quarter, soft=BAND_QUARTER[-1]), [flap] if flap is not None else [])
    if flap is not None:
        b.panel("Paint", L, inset(flap, 0.003))
        b.seam(L, inset(flap, 0.0015), 0.012, closed=True)
    m.panel("Paint", L, trim(L, bumper, soft=BAND_BUMPER[-1]))
    m.panel("Paint", L, trim(L, rump, soft=BAND_RUMP[-1]))
    b.panel("Paint", L, gaps(gate))
    low = lambda x: L.along(0, x, 0.0)
    m.strip("Trim", L, join(low(AXLES[0] + ARCH), (LA, 0)), CHIN - (0, .002), 7, 34)
    m.strip("Trim", L, join((0, 0), low(AXLES[1] - ARCH)), VALANCE - (0, .002), 9, 36)
    b.strip("Trim", L, join(low(AXLES[0] - ARCH), low(AXLES[1] + ARCH)), SKIRT - (0, .002), 6, 16)
    for axle, cut in ((AXLES[0], NOSE_CUT), (AXLES[1], TAIL_CUT)):
        b.seam(L, L.find([ring(axle, ARCH + d, cut, cut + 1)[0] for d in (.004, .03, .058)]))
    for cut in (SKIRT, DOOR_FRONT, DOOR_POST, DOOR_REAR, SILL_FRONT, SILL_REAR, BUMPER_FRONT, BUMPER_REAR, GATE_LOW, GATE_HIGH,
                CHIN, VALANCE, join(HEAD[HEAD_TOP], CORNER), join(DOOR_FRONT[-1], sill_end)):
        b.seam(L, cut)

    # Rolled arch lips, their liners and the closed ends of the wheel wells.
    for axle, lap in zip(AXLES, (0.46, 0.60)):
        k = 1 if axle > 0 else 1
        path = join(leg(axle, 1, False), line(L, ring(axle, ARCH, 0, 180)), leg(axle, -1))
        # Painted down to where the bumper or the sill turns black.
        z, ahead = L.point(path)[:, 2], L.point(path)[:, 0] > axle
        low_front, low_rear = (.234, SILL) if axle > 0 else (SILL, .241)
        high = z > np.where(ahead, low_front, low_rear) + .0015
        first, last = np.flatnonzero(high)[[0, -1]]
        body_edge(b, path[first : last + 1])
        body_edge(b, path[: first + 1], "Trim")
        body_edge(b, path[last:], "Trim")
        p = L.point(path, -0.014)
        out = np.c_[p[:, 0] - axle, np.zeros(len(p)), np.maximum(p[:, 2] - HUB, 0)]
        out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
        wall = p + out * 0.010
        inner = wall * (1, 0, 1) + (0, lap, 0)
        b.band("Trim", [wall, wall * 0.5 + inner * 0.5, inner], [-out] * 3, False)
        disc = inner[:, [0, 2]]
        b.sheet("Trim", disc, lambda q: np.c_[q[:, 0], np.full(len(q), lap), q[:, 1]], (0, 1, 0))

    # A dark rubbing strip sits on the doors' lower line.
    foot_line = lambda x: .352 + (.958 - x) * .022
    for shop, x0, x1 in ((front, .955, POST + .004), (rear, POST - .006, -.815)):
        strip = L.find([("x", x, foot_line(x)) for x in np.linspace(x0, x1, 7)])
        shop.moulding("Trim", L, strip, 0.040, 0.006)

    # Door pulls: a dished cup with a body-coloured bar across it.
    for shop, cup in pulls.items():
        n = L.normal(cup)
        c = cup.mean(0)
        rims = [cup, c + (cup - c) * 0.93, c + (cup - c) * 0.72, c + (cup - c) * 0.3]
        rows = [L.point(r, -d) for r, d in zip(rims, (0, 0.006, 0.017, 0.021))]
        shop.band("Paint", rows, [n, n, n, n])
        shop.panel("Paint", L, rims[-1], lift=-0.021)
        shop.edge("DoorSeam", L, cup, 0.003, lean=0.0)
        bar = c + np.c_[np.linspace(-0.108, 0.108, 13), np.full(13, 0.004)]
        lift = 0.021 * np.sin(np.pi * np.linspace(0.03, 0.97, 13)) ** 0.42
        p, n = L.point(bar), L.normal(bar)
        up = np.array([0, 0, 1.0])
        rows, sides = [], []
        for t in np.linspace(0, math.tau, 9):
            w = np.maximum(0.25, np.sin(np.pi * np.linspace(0.02, 0.98, 13)) ** 0.3)[:, None]
            rows.append(p + n * lift[:, None] + (n * 0.0055 * math.cos(t) + up * 0.0125 * math.sin(t)) * w)
            sides.append((lambda q: q / np.linalg.norm(q, axis=1, keepdims=True))(n * math.cos(t) * 1.4 + up * math.sin(t)))
        shop.band("Paint", rows, sides, False)

    # Inner faces of the doors, seen when they open and through the glass.
    for shop, loop in ((front, door1), (rear, door2)):
        rim = trim(L, loop)
        p = L.point(rim, -0.002)
        card = p * (0.985, 0, 1) + (0.015 * p[:, 0].mean(), 0.772, 0)
        away = p - p.mean(0)
        away[:, 1] = 0
        away /= np.linalg.norm(away, axis=1, keepdims=True)
        shop.band("DoorTrim", [p, card], [away, away])
        shop.sheet("Seat", card[:, [0, 2]], lambda q: np.c_[q[:, 0], np.full(len(q), 0.772), q[:, 1]], (0, -1, 0))
        x0, x1 = card[:, 0].min(), card[:, 0].max()
        shop.ball("DoorTrim", ((x0 + x1) / 2 + 0.05, 0.752, 0.60), (0.27, 0.050, 0.040), 10, 5)
        shop.ball("DoorBright", (x1 - 0.22, 0.762, 0.80), (0.060, 0.014, 0.013), 6, 3)

    return front, rear, b, m


def body_edge(shop, path, mat="Paint"):
    """The arch lip: folded over and turned in, as the wheel arch of a pressed wing is."""
    n, p = L.normal(path), L.point(path)
    middle = np.array([min(AXLES, key=lambda x: abs(x - p[:, 0].mean())), 0, HUB])
    towards = middle - p
    towards[:, 1] = 0
    towards[:, 2] = np.minimum(towards[:, 2], 0)
    towards /= np.maximum(np.linalg.norm(towards, axis=1, keepdims=True), 1e-9)
    side = lambda a, c: (lambda q: q / np.linalg.norm(q, axis=1, keepdims=True))(n * a + towards * c)
    rows = [p, p + towards * 0.002 - n * 0.0008, p + towards * 0.0032 - n * 0.004, p + towards * 0.0032 - n * 0.020]
    shop.band(mat, rows, [n, side(0.7, 0.7), side(0.1, 1), side(0, 1)], False)


def headlamp(m):
    loop = dense(rounded(HEAD, 0.006, 2), 0.035)
    recess(m, L, loop, 0.060)
    at = lamp_map(HEAD, slice(0, 15), list(range(26, 13, -1)))
    # A satin mask stands in front of the dark floor, with the modules let into it.
    ribbon(m, "Trim", L, at, [.02, .35, .70, .97], [.93, .93, .92, .84], -0.012, 0.011, 0.003)
    ribbon(m, "DarkChrome", L, at, [.09, .35, .70], [.80, .80, .78], -0.030, 0.012, 0.004)
    # Day-running light: one flat guide along the foot of the lamp, turned up at the grille.
    ribbon(m, "Lamp", L, at, [.045, .047, .075, .20, .45, .70, .93], [.90, .42, .20, .13, .13, .17, .34], -0.013, 0.0085)
    for p, size in ((.215, .0285), (.415, .0275), (.60, .0225)):
        c = at(p, .52)[0]
        q = L.point(c[None], -0.052)[0]
        n = L.normal(c[None])[0]
        face = n * (1, 0.35, 0.4)
        face /= np.linalg.norm(face)
        x = np.cross((0, 0, 1.0), face)
        x /= np.linalg.norm(x)
        y = np.cross(face, x)
        turn = 20
        t = np.linspace(0, math.tau, turn, endpoint=False)
        square = lambda k: np.sign(k) * np.abs(k) ** 0.62
        flat = np.broadcast_to(face, (turn, 3))

        def outline(size, d, soft):
            a, b = (square(np.cos(t)), square(np.sin(t))) if soft else (np.cos(t), np.sin(t))
            return q + face * d + np.outer(a, x) * size * 1.12 + np.outer(b, y) * size

        spread = np.outer(np.cos(t), x) + np.outer(np.sin(t), y)
        # A rounded-square bezel falls away to a round glass with its lit slot behind it.
        m.band("DarkChrome", [outline(size * 1.12, .020, True), outline(size * 1.06, .0225, True), outline(size * .99, .021, True)], [spread, flat, flat * .8 - spread * .6])
        m.band("LampHousing", [outline(size * .99, .021, True), outline(size * .84, .004, False)], [-spread * .8 + flat * .6] * 2)
        rows, sides = [], []
        for a in np.linspace(0, math.pi / 2 - 0.02, 4):
            rows.append(outline(size * .84 * math.cos(a), 0.004 + size * 0.42 * math.sin(a), False))
            sides.append(spread * math.cos(a) + flat * math.sin(a))
        m.band("ProjectorGlass", rows, sides)
        top = 0.0050 + size * .50
        slot = lambda k: q + face * top + np.outer(np.cos(t), x) * size * .52 * k + np.outer(np.sin(t), y) * size * .15 * k + y * size * .10
        m.band("Lamp", [slot(1), slot(.02)], [flat, flat])
    for p in np.linspace(.74, .885, 5):
        ribbon(m, "Optic", L, at, [p, p + .012], [.36, .72], -0.040, 0.0035, 0.014)
    ribbon(m, "Indicator", L, at, [.72, .90], [.84, .70], -0.022, 0.006)
    m.panel("LensCover", L, trim(L, loop, 0.0015), lift=-0.001)
    m.seam(L, loop, 0.006, 0.004, "GlassSeal", True)
    return L.point(at(.42, .5), 0.004)[0]


def taillamp(m):
    loop = dense(rounded(TAIL, 0.006, 2), 0.035)
    recess(m, L, loop, 0.042, "RedLens", "RedLens")
    at = lamp_map(TAIL, slice(0, 15), list(range(26, 13, -1)))
    # A lit guide drawn round the lamp like a bracket, over ribbed red cells.
    ribbon(m, "Tail", L, at, [.055, .25, .50, .75, .88, .925], [.17, .17, .17, .20, .34, .62], -0.010, 0.0105)
    ribbon(m, "Tail", L, at, [.055, .30, .60], [.84, .84, .84], -0.010, 0.0085)
    ribbon(m, "Tail", L, at, [.045, .045], [.13, .88], -0.010, 0.0095)
    for p in np.linspace(.10, .60, 12):
        ribbon(m, "RedLens", L, at, [p, p + .008], [.31, .70], -0.030, 0.005, 0.014)
    ribbon(m, "Optic", L, at, [.08, .30], [.505, .505], -0.020, 0.020)
    ribbon(m, "Indicator", L, at, [.655, .735, .82], [.50, .53, .60], -0.020, 0.021)
    ribbon(m, "LampHousing", L, at, [.625, .625], [.24, .77], -0.024, 0.004, 0.010)
    # The outer moulding is split where the tailgate opens.
    m.panel("LensCover", L, trim(L, loop, 0.0015), lift=-0.001)
    m.seam(L, loop, 0.006, 0.004, "GlassSeal", True)
    m.moulding("LampHousing", L, dense(TAIL[[TAIL_LOW, TAIL_TOP]], 0.03, False), 0.004, 0.0006, -0.0008)


def grille(m):
    depth = 0.075
    m.edge("LampHousing", L, GRILLE, depth, False, -0.01)
    m.panel("LampHousing", L, trim(L, GRILLE, 0.004), lift=-depth, every=2)
    m.moulding("BlackGloss", L, GRILLE, 0.014, 0.007, 0.0)
    inner = trim(L, GRILLE, 0.004)
    for z in (.612, .637, .662):
        a = L.find([("y", y, z + .004 * (1 - (y / .5) ** 2), 1) for y in np.linspace(0, .5, 41)])
        a[0, 0] = LA
        a = a[inside(inner, a) | (np.arange(41) == 0)][::4]
        # Each blade is a slim wing: a bright leading edge over a dark, sloping face.
        p, n = L.point(a), L.normal(a)
        up = np.array([0, 0, 1.0])
        rows = [p - n * .050 - up * .003, p - n * .012 - up * .0075, p - n * .007 - up * .0045, p - n * .008 + up * .0015, p - n * .050 + up * .008]
        flat = np.broadcast_to(up, p.shape)
        m.band("Trim", rows[:2], [-flat, -flat], False)
        m.band("DarkChrome", rows[1:4], [n * .7 - up * .7, n, n * .7 + up * .7], False)
        m.band("Trim", rows[3:], [flat, flat], False)
    for y in (.17, .34):
        m.moulding("Trim", L, L.find([("y", y, z, 1) for z in (.595, .682)]), 0.008, 0.012, -0.050, False, True)
    # The lower intake: a dark mesh of bars, and a fog lamp in the duct at each corner.
    m.edge("Trim", L, MOUTH, 0.045, False, -0.006)
    m.panel("LampHousing", L, trim(L, MOUTH, 0.004), lift=-0.045, every=2)
    m.moulding("Trim", L, MOUTH, 0.014, 0.006, 0.0)
    for z in (.292, .318, .344, .370):
        row = L.find([("y", y, z, 1) for y in np.linspace(0, .640, 11)])
        row[0, 0] = LA
        m.moulding("Trim", L, row[::3], 0.007, 0.018, -0.032, False, True)
    for y in np.linspace(.05, .60, 9):
        m.moulding("Trim", L, L.find([("y", y, z, 1) for z in (.272, .388)]), 0.006, 0.012, -0.034, False, True)
    fog = [[("y", y, z, 1) for y in (.690, .740, .785)] for z in (.330, .352)]
    for spots in fog:
        m.moulding("Optic", L, L.find(spots), 0.013, 0.006, -0.026, False, True)
    m.moulding("DarkChrome", L, L.find([("y", .660, .304, 1), ("y", .765, .314, 1), ("y", .800, .345, 1), ("y", .806, .430, 1)]), 0.007, 0.006, -0.012)


def glasshouse(body, doors, s):
    b = Shop(body, s)
    front, rear = Shop(doors[1 if s > 0 else 2], s), Shop(doors[3 if s > 0 else 4], s)
    at = lambda x, h: U.along(0, x, h * UB)[0]
    foot = lambda u: np.interp(u / (U_COLUMNS - 1), U.s, U.a)
    top, glass_top, glass_low = 0.930, 0.872, 0.055
    lead = at(HINGE, 0)[0]  # the pillar runs along a straight line of the skin
    screen, back = foot(10.98), foot(2.62)
    column = lambda a, lo, hi, n=8: np.c_[np.full(n, a), np.linspace(lo, hi, n) * UB]
    across = lambda a0, a1, h: dense(np.array([(a0, h * UB), (a1, h * UB)]), 0.09, False)
    post = np.concatenate([U.along(0, POST, np.linspace(0, top, 9) * UB)])
    latch = np.array([U.along(0, LATCH + 0.115 * k, k * top * UB)[0] for k in np.linspace(0, 1, 9)])
    # The windows are one dark band that sweeps down to a point behind the quarter light.
    sweep = flow(np.array([at(-1.985, 0), at(-1.965, .045), at(-1.840, .240), at(-1.690, .500), at(-1.545, .745), at(-1.400, .880), latch[-1]]), None, 0.07)
    frame1 = join(column(lead, 0, top), across(lead, post[-1, 0], top)[1:], post[::-1])
    frame2 = join(post, across(post[-1, 0], latch[-1, 0], top)[1:], latch[::-1])
    frame3 = join(latch, sweep[::-1])
    round1 = rounded(np.array([(at(0.800, glass_low)), (at(0.800, 0.13)), (lead - 0.036, .52 * UB), (lead - 0.036, glass_top * UB), at(POST + .040, glass_top), at(POST + .034, glass_low)]), [.012, .03, .2, .045, .02, .02])
    round2 = rounded(np.array([at(POST - .034, glass_low), at(POST - .040, glass_top), at(LATCH + .160, glass_top), at(LATCH + .045, glass_low)]), [.02, .02, .03, .02])
    round3 = rounded(np.array([at(LATCH - .032, glass_low), at(LATCH + .070, glass_top - .01), at(-1.375, .815), at(-1.505, .690), at(-1.645, .455), at(-1.780, .220), at(-1.880, glass_low)]), [.02, .03, .10, .12, .12, .12, .02])
    panes = [dense(r, 0.085) for r in (round1, round2, round3)]

    paint = join(
        (back, 0), sweep, across(latch[-1, 0], lead, top), column(lead, 0, top)[::-1], (screen, 0),
        column(screen, 0, 0.885), across(screen, UA, 0.885), (UA, UB), across(0, UA, 1.0)[::-1], (0, 0.875 * UB),
        across(0, back, 0.875), column(back, 0, 0.875)[::-1],
    )
    b.panel("Paint", U, trim(U, paint))
    b.panel("BlackGloss", U, trim(U, frame3), [panes[2]], lift=-0.0015)
    # A slim bright strip frames the band, a little inside the paint.
    crown = join(sweep[1:], across(latch[-1, 0], lead, top)[1:])
    b.moulding("Chrome", U, crown + (0, -0.004), 0.009, 0.0035, -0.0005, False, True)
    front.panel("BlackGloss", U, trim(U, frame1), [panes[0]], lift=-0.0015)
    rear.panel("BlackGloss", U, trim(U, frame2), [panes[1]], lift=-0.0015)
    b.seam(U, latch)
    b.seam(U, join(across(latch[-1, 0], lead, top), column(lead, 0, top)[::-1]))
    b.seam(U, post)
    for shop, pane, name in ((front, panes[0], "Window"), (rear, panes[1], "RearWindow"), (b, panes[2], "RearWindow")):
        shop.edge("GlassSeal", U, pane, 0.010, lean=-0.002)
        shop.panel("GlassSeal", U, trim(U, pane, 0.0), [inset(pane, 0.011)], lift=-0.0045)
        shop.panel(name, U, inset(pane, 0.010), lift=-0.006)
    # Bright strip under the side glass, cut at each door, and a black one over it.
    for shop, x0, x1 in ((front, 0.965, POST + .003), (rear, POST - .003, LATCH + .004), (b, LATCH - .003, -1.965)):
        foot_line = np.concatenate([U.along(0, x, 0.011 * UB) for x in np.linspace(x0, x1, 10)])
        shop.moulding("Chrome", U, foot_line, 0.013, 0.0045, 0.001)

    # Windscreen, tailgate glass and their printed black borders.
    for edge, end, low, high, name, frit in ((screen, UA, .040, .885, "Window", .036), (back, 0, .055, .875, "RearWindow", .052)):
        corner = np.array([(end, low * UB), (edge, low * UB), (edge, high * UB), (end, high * UB)])
        pane = dense(rounded(corner, [0, .05, .05, 0]), 0.05)
        pane = trim(U, pane, 0.003)
        hole = trim(U, pane, frit)
        hole[:, 0] = np.where(np.abs(pane[:, 0] - end) < 1e-6, end, hole[:, 0])
        on = np.abs(pane[:, 0] - end) < 1e-6
        rim = pane[~on]
        # The border is a strip, since the pane runs on across the middle of the car.
        inner = hole[~on]
        b.band("GlassSeal", [U.point(rim, -0.002), U.point(inner, -0.002)], [U.normal(rim), U.normal(inner)], False)
        b.panel(name, U, pane, lift=-0.0035)
        b.panel("GlassSeal", U, trim(U, join((end, 0), (edge, 0), (edge, low * UB), (end, low * UB)), 0.0), lift=-0.004)
        b.seam(U, rim, 0.012, 0.006, "GlassSeal")

    # The plastic cowl between bonnet, wings and screen.
    n = 18
    x = np.linspace(HINGE, 1.0, 2)
    top_u = np.r_[np.linspace(np.interp(lx(HINGE)[0], L.a, L.s) * (N - 1), COWL_CORNER, 5)]
    wing = L.f(top_u / (N - 1), np.ones(5))
    q = np.linspace(1, 0, n - 4)
    bonnet = BONNET.f(np.zeros(n - 4), (q + 1) / 2)
    lip = np.concatenate([wing, bonnet[1:]])
    u = np.linspace(lead, UA, len(lip))
    glass = U.point(np.c_[u, np.full(len(u), 0.03 * UB)], -0.004)
    sunk = [lip - (0, 0, 0.006), lip * 0.55 + glass * 0.45 - (0, 0, 0.022), glass - (0, 0, 0.004)]
    b.band("Trim", sunk, [np.broadcast_to((0, 0, 1.0), lip.shape)] * 3, False)
    # Under the window line the two skins meet behind a seal.
    side = np.linspace(at(-2.05, 0)[0], lead, 26)
    p = U.surface(np.c_[side, np.zeros(26)])
    a = L.along(0, p[:, 0], np.full(26, LB))
    b.band("GlassSeal", [L.point(a, -0.004), p - (0, 0.004, 0)], [np.broadcast_to((0, .6, .8), p.shape)] * 2, False)
    # Trim over the pillars inside.
    for path in (post, column(lead, 0, top), latch):
        q = U.point(path, -0.045)
        b.tube("Trim", q[::2], 0.030, 5)
    return at


U_COLUMNS = 15


def roof(body):
    b = Shop(body)
    whole = np.array([(0, 0), (ROOF.size[0], 0), ROOF.size, (0, ROOF.size[1])])
    edge = dense(whole, 0.06)
    b.panel("Paint", ROOF, edge)
    b.panel("Seat", ROOF, trim(ROOF, inset(edge, 0.02), 0), lift=-0.035, back=True, every=2)
    for s in (0.0, 1.0):
        # Raised rails on three feet, over a black joint in the roof.
        k = ROOF.size[1] * (0.062 if s == 0 else 0.938)
        path = np.c_[np.linspace(0.16, ROOF.size[0] - 0.20, 13), np.full(13, k)]
        b.moulding("Trim", ROOF, np.c_[np.linspace(0.02, ROOF.size[0] - 0.02, 24), np.full(24, ROOF.size[1] * (0.030 if s == 0 else 0.970))], 0.010, 0.0015)
        t = np.linspace(0, 1, 13)
        lift = 0.020 * (np.clip(t / 0.06, 0, 1) * np.clip((1 - t) / 0.06, 0, 1)) ** 0.5 + 0.004
        p, n = ROOF.point(path, lift), ROOF.normal(path)
        across = np.array([0, 1.0, 0])
        rows, sides = [], []
        for a in np.linspace(0, math.tau, 7):
            rows.append(p + n * 0.0085 * math.sin(a) + across * 0.0125 * math.cos(a))
            sides.append(n * math.sin(a) + across * math.cos(a))
        b.band("DarkChrome", rows, sides, False)
        for f in (0.03, 0.5, 0.97):
            c = np.array([[0.16 + (ROOF.size[0] - 0.36) * f, k]])
            foot = np.concatenate([c + (dx, 0) for dx in np.linspace(-0.045, 0.045, 5)])
            b.moulding("Trim", ROOF, foot, 0.022, 0.017)
    # Shark-fin aerial.
    c = ROOF.point(np.array([[0.30, ROOF.size[1] / 2]]))[0]
    body.grid("Trim", steps(6), steps(4), lambda u, v: (c[0] + 0.075 - 0.15 * u + 0.02 * v * 0 - 0.050 * v * (1 - u), c[1] + (0.021 * math.sin(math.pi * u) ** 0.6 * (1 - v) ** 0.55), c[2] - 0.004 + 0.052 * v * u ** 0.55), (0, 1, 0.2))
    body.grid("Trim", steps(6), steps(4), lambda u, v: (c[0] + 0.075 - 0.15 * u - 0.050 * v * (1 - u), c[1] - (0.021 * math.sin(math.pi * u) ** 0.6 * (1 - v) ** 0.55), c[2] - 0.004 + 0.052 * v * u ** 0.55), (0, -1, 0.2))
    # The roof runs out over the tailgate glass.
    lipped = np.linspace(-1, 1, 25)
    start = ROOF.point(np.c_[np.zeros(25), (lipped * 0.955 + 1) / 2 * ROOF.size[1]])
    reach = 0.185 * (1 - 0.45 * np.abs(lipped) ** 5)
    end = start + np.c_[-reach, 0 * reach, -0.030 - 0.006 * lipped**2]
    top = lambda i, v: tuple(start[i] * (1 - v) + end[i] * v + np.array([0, 0, 0.012 * math.sin(math.pi * v)]))
    body.grid("Paint", list(range(25)), steps(5), top, (0, 0, 1))
    body.grid("Paint", list(range(25)), [0, 0.5, 1], lambda i, v: tuple(end[i] + np.array([0.004 * v, 0, -0.020 * v])), (-1, 0, 0))
    body.grid("Trim", list(range(25)), [0, 1], lambda i, v: tuple((end[i] + np.array([0.004, 0, -0.020])) * (1 - v) + (start[i] + np.array([0.0, 0, -0.050])) * v), (0, 0, -1))
    body.grid("RedLens", list(range(9, 16)), [0, 1], lambda i, v: tuple(end[i] + np.array([-0.0015, 0, -0.005 - 0.010 * v])), (-1, 0, 0))


def underside(body):
    """A flat floor drawn in from the sills, open round the wheels, with the exhaust below it."""
    path = np.c_[np.linspace(0, LA, 60), np.zeros(60)]
    edge = L.point(path)[:, :2]
    out = []
    boxes = [(axle, lap) for axle, lap in zip(AXLES, (0.46, 0.60))]
    for x, y in edge:
        out.append((x, max(0, y)))
    for axle, lap in boxes:
        x0, x1 = axle - ARCH - 0.011, axle + ARCH + 0.011
        before = [q for q in out if q[0] < x0]
        after = [q for q in out if q[0] > x1]
        y0 = before[-1][1]
        out = before + [(x0, y0), (x0, lap), (x1, lap), (x1, y0)] + after
    loop = np.array(out)
    loop = dense(np.concatenate([loop, loop[1:-1][::-1] * (1, -1)]), 0.2)
    height = lambda x: np.interp(x, [-2.3, -1.7, -0.9, 0.9, 1.9, 2.3], [.262, .215, .184, .184, .205, .212])
    b = Shop(body)
    b.sheet("Trim", loop, lambda q: np.c_[q, height(q[:, 0])], (0, 0, -1), step=0.4)
    b.tube("Metal", [(1.0, .10, .178), (-.55, .12, .170), (-.95, .30, .185), (-1.45, .30, .235), (-1.75, .42, .205), (-2.16, .46, .215)], 0.026, 7)
    body.ellipsoid("Metal", (-1.93, 0.05, 0.215), (0.13, 0.33, 0.062), 12, 6)


def fittings(body, ends):
    b, m = Shop(body), Shop(ends)
    for k, z in ((1, .496), (-1, .742)):
        # The plate stays flat for the registration's letters.
        q = L.point(L.find([("y", y, z + d, k) for y in (0, .15, .26) for d in (-.055, .055)]))
        x = np.abs(q[:, 0]).max() + 0.008 if k > 0 else np.abs(q[:, 0]).max() - 0.006
        ends.box("Trim", (k * (x - 0.013), 0, z), (0.018, 0.530, 0.120))
        ends.patch("Plate", 1, 1, lambda u, v: (k * x, (u - 0.5) * 0.514, z + 0.108 * (v - 0.5)), (k, 0, 0))
        ends.patch("EUBlue", 1, 1, lambda u, v: (k * (x + 0.001), -k * (0.219 + 0.036 * u), z + 0.104 * (v - 0.5)), (k, 0, 0))
    # Boot pull and its lamp over the plate.
    for s in (1, -1):
        shop = Shop(ends, s)
        depth = 0.026
        shop.edge("Paint", L, PLATE_BOX, depth, False, -0.004)
        shop.panel("Paint", L, trim(L, PLATE_BOX, 0.003), lift=-depth)
        bar = L.find([("y", y, .826, -1) for y in np.linspace(0, .275, 6)])
        bar[0, 0] = 0
        shop.moulding("DarkChrome", L, bar, 0.013, 0.010)
        # A pressed line across the tailgate ties the lamps together.

        flat = dense(rounded(L.find([("y", y, z, -1) for y, z in ((.500, .352), (.690, .350), (.712, .384), (.500, .388))]), .006, 2), .04)
        shop.panel("RedLens", L, flat, lift=0.0012, every=2)
        shop.seam(L, flat, 0.004, -0.0006, closed=True)
        for spots in ([("y", .290, .520, -1), ("y", .690, .515, -1)], [("y", .575, .500, 1), ("x", 2.20, .500)]):
            for c in L.find(spots):
                t = np.linspace(0, math.tau, 12, endpoint=False)
                shop.seam(L, c + 0.0115 * np.c_[np.cos(t), np.sin(t)], 0.0022, -0.0006, closed=True)
        # Wipers lie along the foot of the screen.
        for u0, u1 in ([(13.55, 12.05)] if s > 0 else [(12.9, 11.6)]):
            a = np.interp(np.array([u0, u1]) / (U_COLUMNS - 1), U.s, U.a)
            blade = U.point(np.c_[np.linspace(a[0], a[1], 9), np.linspace(.085, .115, 9) * UB], 0.007)
            Shop(body, s).tube("Trim", blade, 0.0065, 6)
            arm = U.point(np.c_[np.linspace(a[0], (a[0] + a[1]) / 2, 5), np.linspace(.015, .100, 5) * UB], 0.015)
            Shop(body, s).tube("Trim", arm, 0.0065, 6)
    wiper = U.point(np.c_[np.linspace(0, .40, 7), np.linspace(.14, .17, 7) * UB], 0.007)
    b.tube("Trim", wiper * (1, -1, 1), 0.007, 6)
    b.tube("Trim", U.point(np.c_[np.linspace(0, .2, 3), np.linspace(.07, .155, 3) * UB], 0.016) * (1, -1, 1), 0.008, 6)
    # An invented emblem that says nothing: a blank satin bar with rounded ends.
    for k, z in ((1, .716), (-1, .853)):
        for s in (1, -1):
            half_bar = L.find([("y", y, z, k) for y in (0, .018, .034)])
            half_bar[0, 0] = LA if k > 0 else 0
            Shop(ends, s).moulding("DarkChrome", L, half_bar, 0.017, 0.0055)


def make():
    body, ends = Skin(), Skin()
    doors = {i: Skin() for i in range(1, 5)}
    mount = None
    for s in (1, -1):
        front, rear, b, m = body_side(body, ends, doors, s)
        lamp = headlamp(m)
        mount = mount if mount is not None else lamp
        taillamp(m)
        grille(m)
        glasshouse(body, doors, s)
        mirror(doors[1 if s > 0 else 2], s, (0.800, 0.985, 1.012))
        body.box("DoorTrim", (POST, s * 0.757, 0.626), (0.094, 0.068, 0.758))
    whole = Shop(body)
    whole.panel("Paint", BONNET, trim(BONNET, dense(np.array([(0, 0), (BONNET.size[0], 0), BONNET.size, (0, BONNET.size[1])]), 0.05) * 0.9998 + 0.0001, 0.002))
    roof(body)
    underside(body)
    fittings(body, ends)
    body.box("Seat", (-0.48, 0, 0.359), (2.95, 1.50, 0.042))
    body.box("DoorTrim", (-1.60, 0, 0.900), (0.80, 1.40, 0.030))
    for x in (0.985, -2.02):
        body.box("Seat", (x, 0, 0.600), (0.049, 1.42, 0.50))
    root = finish("estate", body, ends, doors, [float(v) for v in mount], [(HINGE, 0.9070043), (POST, 0.905373)])
    root["undertray"] = True
    return root


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    make()
    given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    out = Path(given[0]) if given else Path(__file__).resolve().parents[2] / "public" / "estate-street.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format="GLB", export_texcoords=False, export_normals=True,
        export_meshopt_compression_enable=True, export_meshopt_extension="EXT_meshopt_compression",
        export_attributes=True, export_extras=True, export_yup=True, export_animations=False,
        export_cameras=False, export_lights=False,
    )
    print(out, out.stat().st_size)
