"""The modern SUV. Metres, X forward, Y left, Z up.

blender -b --factory-startup --python-exit-code 1 -P assets/cars/suv.py -- [out.glb]
"""

import math
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from coachwork import Skin, finish, steps
from panelwork import Shop, dense, flow, inset, rounded, trim
from shellwork import UP, join, lamp_map, superellipse
from suv_form import ARCH, AXLES, BONNET_CORNER, COWL_CORNER, HINGE, HUB, LATCH, POST, shell

S = shell()
L, U, BONNET, ROOF = S.L, S.U, S.BONNET, S.ROOF
LA, LB, UA, UB = S.LA, S.LB, S.UA, S.UB
line, ring = S.line, S.ring
DOOR_FOOT, SILL = 0.378, 0.362
LINING = 0.808
CLAD = lambda x: .455 + 0 * np.asarray(x)
RIM, CUT = S.rim, S.rim + .011
# Above this angle, front and rear, the bumpers meet the wings at the arch; below the second the plastic begins.
NOSE_CUT, TAIL_CUT, NOSE_BLACK, TAIL_BLACK = 33, 149, 18.5, 158


def on_ring(axle, k):
    return ring(axle, RIM, k, k + 1)[0]


# ---- the shut lines
DOOR_FRONT = join(S.lx(HINGE), line([("x", .975, .985), ("x", .971, .86), ("x", .957, .72), ("x", .930, .59), ("x", .902, .47), ("x", .894, DOOR_FOOT)], .03))
DOOR_POST = join(S.lx(POST), line([("x", POST, 1.00), ("x", POST - .002, .70), ("x", POST - .006, DOOR_FOOT + .004)]))
DOOR_REAR = join(
    S.lx(LATCH),
    line([("x", -1.200, 1.035), ("x", -1.184, .955), ("x", -1.150, .880), ("x", -1.100, .800), *ring(AXLES[1], CUT, 47, 0, 11), ("x", AXLES[1] + CUT + .002, DOOR_FOOT + .016)], .024),
)
SILL_FRONT = line([("x", x, DOOR_FOOT + .004 * (.894 - x)) for x in np.linspace(.894, POST - .006, 9)])
SILL_REAR = line([("x", x, DOOR_FOOT + .004 + .012 * (POST - x) / .78) for x in np.linspace(POST - .006, AXLES[1] + CUT + .002, 8)])
FRONT_CUT, FRONT_LOW = S.cut_at(DOOR_FRONT, CLAD)
POST_CUT, POST_LOW = S.cut_at(DOOR_POST, CLAD)
REAR_CUT, REAR_LOW = S.cut_at(DOOR_REAR, CLAD)

# Tail lamp: a tall block that stands on the corner beside the tailgate.
TAIL = L.find([
    ("y", .650, .707, -1), ("y", .695, .702, -1), ("y", .738, .700, -1), ("y", .775, .702, -1),
    ("x", -2.150, .708), ("x", -2.112, .723), ("x", -2.085, .752), ("x", -2.068, .795),
    ("x", -2.060, .848), ("x", -2.062, .897), ("x", -2.080, .934), ("x", -2.130, .950), ("y", .765, .958, -1), ("y", .705, .963, -1), ("y", .655, .965, -1),
])
TAIL = join(flow(TAIL[:8], 2)[:-1], flow(TAIL[7:], 2))
# Headlamp: slim and level, high under the bonnet edge, drawn back into the wing.
HEAD = L.find([
    ("y", .505, .782, 1), ("y", .580, .777, 1), ("y", .660, .775, 1), ("y", .735, .776, 1),
    ("x", 2.130, .780), ("x", 2.080, .792), ("x", 2.025, .815), ("x", 1.965, .852),
    ("x", 2.030, .873), ("x", 2.090, .879), ("x", 2.150, .881), ("y", .705, .881, 1), ("y", .635, .880, 1), ("y", .570, .879, 1), ("y", .512, .877, 1),
])
HEAD = join(flow(HEAD[:8], 2)[:-1], flow(HEAD[7:], 2))
TIP, HEAD_TOP = 14, 18

BUMPER_FRONT = flow(join(HEAD[TIP], L.find([("x", 1.905, .735), on_ring(AXLES[0], NOSE_CUT)])), None, .025)
BUMPER_REAR = flow(join(TAIL[TIP], L.find([("x", -2.030, .735), ("x", -1.950, .660), on_ring(AXLES[1], TAIL_CUT)])), None, .025)
FRONT_BAND = S.arch_band(AXLES[0], 0, NOSE_CUT - .2, (.280, None))
WING_BAND = S.arch_band(AXLES[0], NOSE_CUT + .2, 180, (None, .264))
QUARTER_BAND = S.arch_band(AXLES[1], 0, TAIL_CUT - .2, (.264, None))
REAR_BAND = S.arch_band(AXLES[1], TAIL_CUT + .2, 180, (None, .292))


def arc(axle, start, end):
    """The outer edge of an arch band between two angles."""
    return line(ring(axle, RIM, start, end), .04)


# The tailgate: inboard of the lamps, down to the bumper.
GATE_LOW = join(TAIL[0], line([("y", .640, .684, -1), ("y", .610, .669, -1), ("y", .57, .664, -1), ("y", .50, .662, -1), ("y", .26, .662, -1), ("y", 0, .662, -1)], .04))
GATE_LOW[-1, 0] = 0
GATE_HIGH = join(line([("y", .668, 1.105, -1), ("y", .680, 1.128, -1)]), L.along(1, .690, LB, -1)[0])
CORNER = np.array([np.interp(BONNET_CORNER / (S.n - 1), L.s, L.a), LB])
# Everything under these two lines is black, grained plastic.
BLACK_REAR = line([("y", 0, .520, -1), ("y", .36, .520, -1), ("y", .50, .532, -1), ("y", .62, .558, -1), ("y", .76, .562, -1), ("x", -2.09, .556), ("x", -1.96, .548), on_ring(AXLES[1], TAIL_BLACK)], .035)
BLACK_REAR[0, 0] = 0
BLACK_FRONT = line([on_ring(AXLES[0], NOSE_BLACK), ("x", 1.955, .540), ("x", 2.07, .572), ("y", .775, .588, 1), ("y", .665, .586, 1), ("y", .580, .520, 1), ("y", .50, .486, 1), ("y", .36, .480, 1), ("y", 0, .478, 1)], .035)
BLACK_FRONT[-1, 0] = LA
SKIRT = line([("x", x, SILL) for x in np.linspace(AXLES[0] - ARCH, AXLES[1] + ARCH, 14)])

# A square-shouldered grille between the lamps, and a wide intake in the black below.
GRILLE = S.half([("y", 0, .652, 1), ("y", .360, .656, 1), ("y", .445, .722, 1), ("y", .494, .800, 1), ("y", .488, .870, 1), ("y", 0, .868, 1)], (.024, .035, .02, .014), 1)
MOUTH = S.half([("y", 0, .352, 1), ("y", .470, .356, 1), ("y", .540, .384, 1), ("y", .500, .446, 1), ("y", 0, .446, 1)], (.014, .018, .016), 1)
FOG = dense(rounded(L.find([("y", .640, .394, 1), ("y", .765, .400, 1), ("y", .806, .455, 1), ("y", .792, .552, 1), ("y", .688, .552, 1), ("y", .632, .468, 1)]), .014), .06)
PLATE_BOX = S.half([("y", 0, .732, -1), ("y", .300, .732, -1), ("y", .330, .886, -1), ("y", 0, .886, -1)], (.022, .022), -1)


def level(x0, x1, high):
    return L.find([("x", x, high(x)) for x in np.linspace(x0, x1, max(2, int(abs(x1 - x0) / .06) + 1))])


TUCKED = lambda x: CLAD(x) - .008


def body_side(body, ends, doors, s):
    b, m = Shop(body, s), Shop(ends, s)
    front, rear = Shop(doors[1 if s > 0 else 2], s), Shop(doors[3 if s > 0 else 4], s)
    whole1 = join(DOOR_FRONT, SILL_FRONT, DOOR_POST[::-1])
    whole2 = join(DOOR_POST, SILL_REAR, DOOR_REAR[::-1])
    x_front, x_post, x_rear = (L.surface(cut[-1:])[0, 0] for cut in (FRONT_CUT, POST_CUT, REAR_CUT))
    door1 = join(FRONT_CUT, level(x_front - .001, x_post, TUCKED), POST_CUT[::-1])
    door2 = join(POST_CUT, level(x_post, x_rear, TUCKED), REAR_CUT[::-1])
    heel = lambda x: L.find([("x", x, TUCKED(x))])
    high = lambda rows: rows[-1][L.surface(rows[-1])[:, 2] > TUCKED(0)]
    quarter = join(REAR_CUT, heel(AXLES[1] + RIM), high(QUARTER_BAND), BUMPER_REAR[::-1], TAIL[TIP:], GATE_HIGH)
    wing = join(FRONT_CUT[::-1], CORNER, HEAD[HEAD_TOP : TIP - 1 : -1], BUMPER_FRONT, high(WING_BAND), heel(AXLES[0] - RIM))
    bumper = join(BLACK_FRONT[::-1], arc(AXLES[0], NOSE_BLACK, NOSE_CUT - .2), BUMPER_FRONT[::-1], HEAD[TIP::-1], HEAD[: HEAD_TOP - 1 : -1], CORNER, (LA, LB), GRILLE[::-1])
    rump = join(BLACK_REAR, arc(AXLES[1], TAIL_CUT + .2, TAIL_BLACK)[::-1], BUMPER_REAR[::-1], TAIL[TIP::-1], GATE_LOW)
    gate = join(GATE_LOW[::-1], TAIL[:-2:-1], GATE_HIGH, (0, LB), PLATE_BOX[::-1])

    pulls = {front: S.cup(.035, .906), rear: S.cup(-.985, .917)}
    L.extra = np.concatenate([*(c.mean(0) + (c - c.mean(0)) * k for c in pulls.values() for k in (1.08, 1.22))])
    S.panel(b, "Paint", wing)
    for shop, rows in ((b, WING_BAND), (m, FRONT_BAND), (b, QUARTER_BAND), (m, REAR_BAND)):
        S.bands(shop, rows, "Trim")
    S.panel(front, "Paint", door1, [pulls[front]])
    S.panel(rear, "Paint", door2, [pulls[rear]])
    flap = []
    if s < 0:
        flap = [L.find([("x", -1.690, .905)])[0] + .070 * superellipse(36, .55)]
        S.panel(b, "Paint", flap[0])
        b.seam(L, flap[0], .012, closed=True)
    S.panel(b, "Paint", quarter, flap)
    S.panel(m, "Paint", bumper)
    S.panel(m, "Paint", rump)
    S.panel(b, "Paint", gate)
    low = lambda x: L.along(0, x, 0.0)
    # The black lower halves of the bumpers.
    below = lambda x, z: L.find([("x", x, v) for v in np.linspace(z, HUB, 4)[:-1]])  # the same heights as the arch band's
    chin = join(low(AXLES[0] + RIM), below(AXLES[0] + RIM, .280), arc(AXLES[0], 0, NOSE_BLACK)[:-1], BLACK_FRONT, MOUTH[::-1], (LA, 0))
    S.panel(m, "Trim", chin, [FOG])
    skid = join(BLACK_REAR, arc(AXLES[1], TAIL_BLACK, 180), below(AXLES[1] - RIM, .292)[::-1], low(AXLES[1] - RIM), (0, 0))
    S.panel(m, "Trim", skid)
    b.strip("Trim", L, join(low(AXLES[0] - ARCH), low(AXLES[1] + ARCH)), SKIRT - (0, .002), 4, 14)
    for cut in (SKIRT, DOOR_FRONT, DOOR_POST, DOOR_REAR, SILL_FRONT, SILL_REAR, BUMPER_FRONT, BUMPER_REAR, GATE_LOW, GATE_HIGH,
                BLACK_FRONT, BLACK_REAR, dense(TAIL[[0, -1]], .03, False), join(HEAD[HEAD_TOP], CORNER)):
        b.seam(L, cut)
    S.tread(b, join(SILL_FRONT, SILL_REAR[1:]), .780, .438)
    S.lips(b, ((9, 9), (9, 9)))
    for shop, cup in pulls.items():
        S.pull(shop, cup, .001, stations=11, round_=6)
    # Cladding of grained plastic along the foot of the doors, running into the arches.
    bottom = lambda x: SILL + .001 + 0 * x
    S.clad(front, join(FRONT_LOW, SILL_FRONT, POST_LOW[::-1], level(x_post, x_front, CLAD)[1:-1]), .009)
    S.clad(rear, join(POST_LOW, SILL_REAR, REAR_LOW[::-1], level(x_rear, x_post, CLAD)[1:-1]), .009)
    x_foot, x_heel = L.surface(DOOR_FRONT[-1:])[0, 0], L.surface(DOOR_REAR[-1:])[0, 0]
    S.clad(b, join(level(AXLES[0] - RIM + .012, x_front, CLAD), FRONT_LOW, level(x_foot, AXLES[0] - RIM + .012, bottom)), .009)
    S.clad(b, join(REAR_LOW[::-1], level(x_rear, AXLES[1] + RIM - .012, CLAD), level(AXLES[1] + RIM - .012, x_heel, bottom)), .009)
    S.card(front, whole1, LINING)
    S.card(rear, whole2, LINING)


def headlamp(m):
    loop = dense(rounded(HEAD, .008, 2), .035)
    S.recess(m, loop, .060)
    at = lamp_map(HEAD, slice(0, 15), list(range(28, 13, -1)))
    # The running light is an eyebrow along the top that turns down beside the grille.
    S.ribbon(m, "Lamp", at, [.055, .05, .22, .45, .66, .84], [.20, .84, .87, .87, .85, .74], -.010, .0095)
    S.ribbon(m, "BlackGloss", at, [.09, .40, .78], [.68, .68, .62], -.020, .006, .014)
    for p in (.17, .335, .50):
        S.projector(m, at(p, .37)[0], .026, .046, 14, soft=.30)
    S.ribbon(m, "Optic", at, [.09, .35, .60], [.115, .115, .13], -.030, .005, .005)
    for p in np.linspace(.60, .72, 5):
        S.ribbon(m, "DarkChrome", at, [p, p + .008], [.20, .58], -.034, .004, .014)
    S.ribbon(m, "Indicator", at, [.755, .81, .88], [.40, .46, .60], -.018, .013)
    S.cover(m, loop)
    return L.point(at(.335, .4), .004)[0]


def taillamp(m):
    loop = dense(rounded(TAIL, .010, 2), .035)
    S.recess(m, loop, .042, "RedLens", "RedLens")
    at = lamp_map(TAIL, slice(0, 15), list(range(28, 13, -1)))
    # Three blades of light, one over the other, off an upright spine.
    S.ribbon(m, "Tail", at, [.10, .10], [.10, .90], -.010, .011)
    for r, end in ((.90, .66), (.52, .74), (.12, .58)):
        S.ribbon(m, "Tail", at, [.10, .36, end], [r, r, r + (.5 - r) * .10], -.010, .011)
    S.ribbon(m, "Indicator", at, [.20, .60], [.71, .70], -.020, .030)
    S.ribbon(m, "Optic", at, [.20, .60], [.32, .33], -.020, .026)
    for p in np.linspace(.18, .66, 5):
        S.ribbon(m, "RedLens", at, [p, p + .004], [.16, .86], -.030, .004, .008)
    S.cover(m, loop)


def face(m):
    # The grille: four deep blades in a satin frame.
    m.edge("Trim", L, GRILLE, .060, False, -.008)
    m.panel("LampHousing", L, trim(L, GRILLE, .004), lift=-.060)
    m.moulding("DarkChrome", L, GRILLE, .013, .007, 0, False, True)
    for z, y in ((.700, .402), (.760, .452), (.820, .480)):
        blade = L.find([("y", v, z, 1) for v in np.linspace(0, y, 7)])
        blade[0, 0] = LA
        m.moulding("BlackGloss", L, blade, .017, .020, -.042, False, True)
    # Short upright fins in four rows, each set half a step from the one above.
    for row, (low, high, y) in enumerate(((.658, .690, .350), (.710, .750, .400), (.770, .810, .440), (.830, .862, .466))):
        for v in np.arange(.040 + .040 * (row % 2), y, .080):
            m.moulding("DarkChrome", L, L.find([("y", v, z, 1) for z in (low, high)]), .011, .008, -.032, False, True)
    # The intake below, and a satin skid plate under it.
    m.edge("Trim", L, MOUTH, .050, False, -.006)
    m.panel("LampHousing", L, trim(L, MOUTH, .004), lift=-.050, every=3)
    for z, y in ((.381, .49), (.416, .50)):
        bar = L.find([("y", v, z, 1) for v in np.linspace(0, y, 7)])
        bar[0, 0] = LA
        m.moulding("Trim", L, bar, .012, .014, -.030, False, True)
    S.recess(m, FOG, .034, "Trim", "LampHousing")
    for y, z in ((.712, .440), (.742, .510)):
        S.projector(m, L.find([("y", y, z, 1)])[0], .024, .030, 10, soft=.8)
    for k, end, low, high in ((1, LA, .296, .340), (-1, 0, .352, .420)):
        plate = S.half([("y", 0, low, k), ("y", .360, low, k), ("y", .400, high, k), ("y", 0, high, k)], (.012, .016), k)
        m.panel("DarkChrome", L, trim(L, plate, .001), lift=.007)
        m.edge("DarkChrome", L, plate, .009, False, start=.007)


def glasshouse(body, doors, s):
    b = Shop(body, s)
    front, rear = Shop(doors[1 if s > 0 else 2], s), Shop(doors[3 if s > 0 else 4], s)
    at, across, column = S.at, S.across, S.column
    top, high, low = .930, .872, .050
    lead = at(HINGE, 0)[0]
    screen, back = S.foot(10.98), S.foot(2.75)
    post = S.lean(POST, 0, top)
    latch = S.lean(LATCH, .090, top, .03)
    band1 = join(column(lead, 0, top), across(lead, post[-1, 0], top)[1:], post[::-1])
    band2 = join(post, across(post[-1, 0], latch[-1, 0], top)[1:], latch[::-1])
    # A third window behind the doors; the thick pillar after it leans forward.
    band3 = rounded(np.array([at(LATCH - .003, .012), at(LATCH + .088, top - .004), at(-1.585, top - .004), at(-1.775, .330), at(-1.700, .165), at(LATCH - .10, .012)]), [.004, .004, .05, .05, .06, .06])
    round1 = rounded(np.array([at(.750, low), at(.750, .13), (lead - .036, .50 * UB), (lead - .036, high * UB), at(POST + .040, high), at(POST + .034, low)]), [.012, .03, .2, .045, .02, .02])
    round2 = rounded(np.array([at(POST - .034, low), at(POST - .040, high), at(LATCH + .128, high), at(LATCH + .046, low)]), [.02, .02, .03, .02])
    round3 = rounded(np.array([at(LATCH - .044, low), at(LATCH + .040, high), at(-1.565, high), at(-1.725, .345), at(-1.672, .222), at(LATCH - .115, low)]), [.015, .03, .04, .04, .05, .05])
    panes = [dense(r, .085) for r in (round1, round2, round3)]

    paint = join(
        (back, 0), at(LATCH, 0), latch[1:], across(latch[-1, 0], lead, top)[1:], column(lead, 0, top)[::-1], (screen, 0),
        column(screen, 0, .885), across(screen, UA, .885), (UA, UB), across(0, UA, 1.0)[::-1], (0, .875 * UB),
        across(0, back, .875), column(back, 0, .875)[::-1],
    )
    b.panel("Paint", U, trim(U, paint), [dense(band3, .06)])
    b.panel("BlackGloss", U, trim(U, band3, .0012), [panes[2]], lift=-.0015)
    front.panel("BlackGloss", U, trim(U, band1), [panes[0]], lift=-.0015)
    rear.panel("BlackGloss", U, trim(U, band2), [panes[1]], lift=-.0015)
    for cut in (latch, post, join(across(latch[-1, 0], lead, top), column(lead, 0, top)[::-1])):
        b.seam(U, cut)
    for shop, pane, name in ((front, panes[0], "Window"), (rear, panes[1], "RearWindow"), (b, panes[2], "RearWindow")):
        S.pane(shop, pane, name)
    # A satin strip runs the whole length under the glass, cut at each door.
    for shop, x0, x1 in ((front, .955, POST + .003), (rear, POST - .003, LATCH + .004), (b, LATCH - .004, -1.290)):
        foot_line = np.concatenate([U.along(0, x, .010 * UB) for x in np.linspace(x0, x1, 9)])
        shop.moulding("DarkChrome", U, foot_line, .014, .0045, .001)
    S.screen(b, screen, UA, .040, .885, "Window", .036)
    S.screen(b, back - .080, 0, .036, .860, "RearWindow", .040, .06)
    blade = join((back, 0), column(back, 0, .875), across(back, 0, .875)[1:], (0, .860 * UB), across(0, back - .080, .860), column(back - .080, 0, .860)[::-1])
    b.panel("BlackGloss", U, trim(U, blade, .0015), lift=-.001)
    b.seam(U, column(back, 0, .875))
    S.cowl(b, HINGE, COWL_CORNER)
    for shop, x0, x1 in ((b, -1.95, LATCH), (rear, LATCH + .003, POST - .003), (front, POST + .003, HINGE - .003)):
        S.waist(shop, x0, x1)
    for path in (post, column(lead, 0, top), latch):
        b.tube("Trim", U.point(path, -.045)[::2], .030, 5)


def roof(body):
    b = Shop(body)
    whole = np.array([(0, 0), (ROOF.size[0], 0), ROOF.size, (0, ROOF.size[1])])
    edge = dense(whole, .06)
    b.panel("Paint", ROOF, edge)
    b.panel("Seat", ROOF, trim(ROOF, inset(edge, .02), 0), lift=-.035, back=True, every=2)
    # Rails on three feet each side, over the joint between roof and sides.
    for k in (.050, .950):
        a = np.linspace(.20, ROOF.size[0] - .22, 13)
        foot = ROOF.point(np.c_[a, np.full(13, ROOF.size[1] * k)])
        rise = .036 * np.minimum(1, np.sin(np.linspace(0, math.pi, 13)) * 3.2)
        b.tube("DarkChrome", foot + np.c_[np.zeros(13), np.zeros(13), rise - .002], .0125, 6)
        for i in (1, 6, 11):
            body.box("Trim", tuple(foot[i] + (0, 0, .014)), (.105, .022, .032))
    c = ROOF.point(np.array([[.14, ROOF.size[1] / 2]]))[0]
    body.ellipsoid("BlackGloss", (c[0], c[1], c[2] + .006), (.085, .026, .040), 10, 4)  # a fin aerial
    # The roof runs out over the tailgate glass.
    q = np.linspace(-1, 1, 23)
    start = ROOF.point(np.c_[np.zeros(23), (q * .975 + 1) / 2 * ROOF.size[1]])
    end = start + np.c_[-.185 * (1 - .22 * np.abs(q) ** 6), .010 * q, -.026 - .008 * q**2]
    lift = lambda v: np.array([0, 0, .010 * math.sin(math.pi * v)])
    body.grid("Paint", list(range(23)), steps(4), lambda i, v: tuple(start[i] * (1 - v) + end[i] * v + lift(v)), (0, 0, 1))
    body.grid("Paint", list(range(23)), [0, .5, 1], lambda i, v: tuple(end[i] + (.008 * v, 0, -.026 * v)), (-1, 0, 0))
    under = start + (.0, 0, -.064)
    body.grid("Trim", list(range(23)), [0, 1], lambda i, v: tuple((end[i] + (.008, 0, -.026)) * (1 - v) + under[i] * v), (0, 0, -1))
    for i in (0, 22):
        cap = [start[i], (start[i] + end[i]) / 2 + lift(.5), end[i], end[i] + (.008, 0, -.026), under[i]]
        body.patch("Paint", 4, 1, lambda u, v: tuple(cap[round(u * 4)] * (1 - v) + (end[i] + (.02, 0, -.02)) * v), (0, 1 if i else -1, 0))
    body.grid("RedLens", list(range(8, 15)), [0, 1], lambda i, v: tuple(end[i] + (-.0015 + .004 * v, 0, -.006 - .013 * v)), (-1, 0, 0))


def fittings(body, ends):
    b = Shop(body)
    S.plate(ends, 1, .5615)
    S.plate(ends, -1, .8076)
    for s in (1, -1):
        shop = Shop(ends, s)
        shop.edge("Paint", L, PLATE_BOX, .026, False, -.004)
        shop.panel("Paint", L, trim(L, PLATE_BOX, .003), lift=-.026)
        bar = L.find([("y", y, .904, -1) for y in np.linspace(0, .330, 6)])
        bar[0, 0] = 0
        shop.moulding("DarkChrome", L, bar, .022, .012)
        # A gloss band joins the lamps across the tailgate, with a thin light in it.
        band = S.half([("y", 0, .922, -1), ("y", .640, .920, -1), ("y", .640, .958, -1), ("y", 0, .960, -1)], (.004, .004), -1)
        shop.panel("BlackGloss", L, trim(L, band, .001), lift=.0045)
        shop.edge("BlackGloss", L, band, .006, False, start=.0045)
        light = L.find([("y", y, .941 - .002 * y, -1) for y in np.linspace(0, .634, 8)])
        light[0, 0] = 0
        shop.moulding("Tail", L, light, .008, .004, .0045)
        flat = dense(rounded(L.find([("y", y, z, -1) for y, z in ((.560, .462), (.740, .466), (.748, .494), (.566, .490))]), .006, 2), .04)
        shop.panel("BlackGloss", L, inset(flat, -.008), lift=.0008, every=2)
        shop.panel("RedLens", L, flat, lift=.0030, every=2)
        S.sensor(shop, [("y", .270, .590, -1), ("y", .620, .605, -1), ("y", .660, .640, 1)])
        for u0, u1 in ([(13.6, 12.05)] if s > 0 else [(12.9, 11.6)]):
            a = np.interp(np.array([u0, u1]) / (S.m - 1), U.s, U.a)
            blade = U.point(np.c_[np.linspace(a[0], a[1], 9), np.linspace(.085, .115, 9) * UB], .007)
            Shop(body, s).tube("Trim", blade, .0066, 6)
            arm = U.point(np.c_[np.linspace(a[0], (a[0] + a[1]) / 2, 5), np.linspace(.015, .100, 5) * UB], .015)
            Shop(body, s).tube("Trim", arm, .0066, 6)
        bar = L.find([("y", y, .900, 1) for y in (0, .020, .038)])  # a blank satin bar in place of a badge
        bar[0, 0] = LA
        shop.moulding("DarkChrome", L, bar, .018, .0055)
    b.tube("Trim", U.point(np.c_[np.linspace(0, .34, 7), np.linspace(.135, .175, 7) * UB], .007) * (1, -1, 1), .0068, 6)
    b.tube("Trim", U.point(np.c_[np.linspace(0, .18, 3), np.linspace(.075, .155, 3) * UB], .016) * (1, -1, 1), .0085, 6)
    b.tube("Metal", [(1.0, .10, .238), (-.70, .12, .230), (-1.12, .28, .250), (-1.60, .30, .285), (-1.90, .50, .290), (-2.16, .52, .300)], .026, 6)
    body.ellipsoid("Metal", (-1.98, -.02, .290), (.13, .34, .055), 10, 4)


def make():
    body, ends = Skin(), Skin()
    doors = {i: Skin() for i in range(1, 5)}
    mount = None
    for s in (1, -1):
        body_side(body, ends, doors, s)
        lamp = headlamp(Shop(ends, s))
        mount = lamp if mount is None else mount
        taillamp(Shop(ends, s))
        face(Shop(ends, s))
        glasshouse(body, doors, s)
        S.mirror(doors[1 if s > 0 else 2], s, (.795, .985, 1.142), (.094, .118, .078), power=.62)
        body.box("DoorTrim", (POST, s * .790, .735), (.094, .066, .760))
    whole = np.array([(0, 0), (BONNET.size[0], 0), BONNET.size, (0, BONNET.size[1])])
    Shop(body).panel("Paint", BONNET, trim(BONNET, dense(whole, .05) * .9998 + .0001, .002))
    roof(body)
    S.underside(body, [(-2.28, .330), (-1.90, .272), (-1.00, .248), (1.00, .248), (1.85, .262), (2.30, .272)], dip=.003)
    fittings(body, ends)
    body.box("Seat", (-.030, 0, .424), (1.900, 1.560, .049))
    body.box("Seat", (-1.440, 0, .424), (.920, 1.220, .049))
    body.box("DoorTrim", (-1.640, 0, .940), (.72, 1.44, .041))
    for x in (.945, -1.960):
        body.box("Seat", (x, 0, .720), (.044, 1.500, .56))
    root = finish("suv", body, ends, doors, [float(v) for v in mount], [(HINGE, .93699318), (POST, .935256)])
    root["undertray"] = True  # it has a floor of its own, so the packer adds none
    return root


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    make()
    given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    out = Path(given[0]) if given else Path(__file__).resolve().parents[2] / "public" / "suv-street.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format="GLB", export_texcoords=False, export_normals=True,
        export_meshopt_compression_enable=True, export_meshopt_extension="EXT_meshopt_compression",
        export_attributes=True, export_extras=True, export_yup=True, export_animations=False,
        export_cameras=False, export_lights=False,
    )
    print(out, out.stat().st_size)
