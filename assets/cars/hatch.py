"""The modern five-door hatchback, cut from the skins in hatch_form.py.
blender -b --factory-startup --python-exit-code 1 -P assets/cars/hatch.py [-- OUT.glb]
"""

import math
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from coachwork import Skin, finish, steps
from hatch_form import ARCH, AXLES, BONNET_CORNER, COWL_CORNER, HINGE, HUB, LATCH, POST, shell
from panelwork import Shop, dense, flow, inset, inside, rounded, trim
from shellwork import join, lamp_map, superellipse

S = shell()
L, U, BONNET, ROOF = S.L, S.U, S.BONNET, S.ROOF
LA, LB, UA, UB = S.LA, S.LB, S.UA, S.UB
line, ring = S.line, S.ring
DOOR_FOOT, SILL = 0.300, 0.290  # where the doors end, and the black below them
CLAD = lambda x: .334 - .013 * np.asarray(x)  # the top of the cladding, from arch to arch
LINING = 0.747

# ---- the shut lines, each drawn once and shared by the panels on both sides of it
CUT = ARCH + 0.066
DOOR_FRONT = join(S.lx(HINGE), line([("x", HINGE, .885), ("x", .668, .72), ("x", .660, .54), ("x", .640, .40), ("x", .622, DOOR_FOOT)]))
DOOR_POST = join(S.lx(POST), line([("x", POST, .915), ("x", POST - .002, .62), ("x", POST - .006, DOOR_FOOT + .008)]))
DOOR_REAR = join(
    S.lx(LATCH),
    line([("x", -1.213, .945), ("x", -1.193, .880), ("x", -1.158, .815), ("x", -1.106, .746), ("x", -1.048, .676), *ring(AXLES[1], CUT, 46, 0, 11),
          ("x", AXLES[1] + CUT + .002, DOOR_FOOT + .030)], .022),
)
SILL_FRONT = line([("x", x, DOOR_FOOT + .008 * (.622 - x) / 1.06) for x in np.linspace(.622, POST - .006, 9)])
SILL_REAR = line([("x", x, DOOR_FOOT + .008 + .022 * (POST - x) / .43) for x in np.linspace(POST - .006, AXLES[1] + CUT + .004, 6)])

# Tail lamp: a tall block on the corner that runs in over the tailgate as a narrower arm.
TAIL = L.find([
    ("y", .385, .866, -1), ("y", .490, .852, -1), ("y", .575, .806, -1), ("y", .645, .744, -1), ("y", .725, .728, -1),
    ("x", -1.700, .738), ("x", -1.605, .780), ("x", -1.520, .856),
    ("x", -1.580, .912), ("x", -1.650, .939), ("y", .715, .950, -1), ("y", .650, .954, -1), ("y", .575, .953, -1), ("y", .490, .948, -1), ("y", .388, .940, -1),
])
TAIL = join(flow(TAIL[:8], 2)[:-1], flow(TAIL[7:], 2))
TAIL_LOW, TAIL_OUT, TAIL_TOP = 6, 11, 22  # where the tailgate and bumper meet it
# Headlamp: tall and short, a slanted block that wraps over the corner of the wing.
HEAD = L.find([
    ("y", .455, .652, 1), ("y", .545, .632, 1), ("y", .640, .622, 1), ("x", 1.715, .628), ("x", 1.640, .650),
    ("x", 1.585, .687), ("x", 1.542, .730), ("x", 1.500, .778),
    ("x", 1.580, .787), ("x", 1.650, .784), ("x", 1.710, .777), ("y", .630, .767, 1), ("y", .575, .757, 1), ("y", .520, .748, 1), ("y", .462, .738, 1),
])
HEAD = join(flow(HEAD[:8], 2)[:-1], flow(HEAD[7:], 2))
HEAD_OUT, HEAD_TOP = 9, 22

NOSE_CUT, TAIL_CUT = 36, 146  # degrees round the arch where the bumpers join
RIM = S.rim
BUMPER_FRONT = flow(join(HEAD[HEAD_OUT], L.find([("x", 1.552, .604), ring(AXLES[0], RIM, NOSE_CUT, NOSE_CUT + 1)[0]])), None, .02)
TUCK = .008  # how far the paint runs on behind the cladding
BAND_WING = S.arch_band(AXLES[0], NOSE_CUT + .3, 180, (None, CLAD(AXLES[0] - RIM) - TUCK), (.345, .395))
BAND_BUMPER = S.arch_band(AXLES[0], 0, NOSE_CUT - .3, (.228, None))
BUMPER_REAR = flow(join(TAIL[TAIL_OUT], L.find([("x", -1.640, .690), ("x", -1.624, .608), ring(AXLES[1], RIM, TAIL_CUT, TAIL_CUT + 1)[0]])), None, .02)
BAND_QUARTER = S.arch_band(AXLES[1], 0, TAIL_CUT - .3, (CLAD(AXLES[1] + RIM) - TUCK, None), (.422, .470))
SKID = 163  # degrees round the rear arch where the black lower bumper begins
BAND_RUMP = S.arch_band(AXLES[1], TAIL_CUT + .3, SKID)
BAND_SKID = S.arch_band(AXLES[1], SKID, 180, (None, .243))
GATE_LOW = line([("y", .640, .735, -1), ("y", .612, .690, -1), ("y", .560, .660, -1), ("y", .480, .648, -1), ("y", .240, .646, -1), ("y", 0, .646, -1)])
GATE_LOW = join(TAIL[TAIL_LOW], GATE_LOW)
GATE_LOW[-1, 0] = 0
GATE_HIGH = join(line([("y", .672, .965, -1), ("y", .684, 1.005, -1)]), (L.along(1, .690, LB, -1)[0]))
CORNER = np.array([np.interp(BONNET_CORNER / (S.n - 1), L.s, L.a), LB])
# The black lower bumper: high in the corners, where it holds the reflectors, lower in the middle.
VALANCE = join(
    line([("y", 0, .452, -1), ("y", .300, .452, -1), ("y", .400, .456, -1)], .04)[:-1],
    line([("y", .400, .456, -1), ("y", .450, .478, -1), ("y", .500, .516, -1), ("y", .550, .538, -1), ("y", .640, .542, -1), ("y", .730, .536, -1), ("x", -1.755, .520), ("x", -1.700, .480),
          ring(AXLES[1], RIM, SKID, SKID + 1)[0]], .025),
)
VALANCE[0, 0] = 0
# The bumper's own joint, just under the crease that runs round the tail.
MEET = int(np.argmin(np.abs(L.surface(BUMPER_REAR)[:, 2] - .592)))
JOINT = join(line([("y", 0, .618, -1), ("y", .350, .618, -1), ("y", .600, .616, -1), ("y", .720, .612, -1), ("x", -1.735, .606), ("x", -1.670, .597)], .035), BUMPER_REAR[MEET])
JOINT[0, 0] = 0
CHIN = line([("x", AXLES[0] + ARCH, .224), ("x", 1.62, .230), ("x", 1.76, .238), ("y", .580, .246, 1), ("y", .300, .250, 1), ("y", 0, .250, 1)])
CHIN[-1, 0] = LA
SKIRT = line([("x", x, SILL) for x in np.linspace(AXLES[0] - ARCH, AXLES[1] + ARCH, 14)])
FRONT_CUT, FRONT_LOW = S.cut_at(DOOR_FRONT, CLAD)
POST_CUT, POST_LOW = S.cut_at(DOOR_POST, CLAD)
REAR_CUT, REAR_LOW = S.cut_at(DOOR_REAR, CLAD)


def level(x0, x1, high):
    """A run of points along the flank at the height `high(x)`."""
    return L.find([("x", x, high(x)) for x in np.linspace(x0, x1, max(2, int(abs(x1 - x0) / .06) + 1))])


TUCKED = lambda x: CLAD(x) - TUCK

# A thin slot joins the lamps; under it one deep mouth, narrower at the top, holds the plate.
SLOT = S.half([("y", 0, .672, 1), ("y", .390, .676, 1), ("y", .415, .694, 1), ("y", .412, .716, 1), ("y", 0, .714, 1)], (.014, .010, .012), 1)
MOUTH = S.half(
    [("y", 0, .270, 1), ("y", .500, .272, 1), ("y", .588, .300, 1), ("y", .596, .350, 1), ("y", .470, .575, 1), ("y", .430, .592, 1), ("y", 0, .592, 1)],
    (.02, .03, .03, .03, .02), 1,
)
# An upright duct at each corner of the bumper, with the fog lamp in its foot.
DUCT = dense(rounded(L.find([("y", .668, .300, 1), ("y", .775, .312, 1), ("y", .800, .350, 1), ("y", .790, .500, 1), ("y", .770, .520, 1), ("y", .742, .400, 1), ("y", .672, .345, 1)]), [.01, .015, .02, .01, .01, .04, .012]), .05)
# A gloss strip across the tailgate ties the lamps together.
STRIP = S.half([("y", 0, .874, -1), ("y", .366, .876, -1), ("y", .368, .934, -1), ("y", 0, .928, -1)], (.006, .006), -1)
PLATE_BOX = S.half([("y", 0, .674, -1), ("y", .290, .674, -1), ("y", .318, .808, -1), ("y", 0, .808, -1)], (.024, .024), -1)


def body_side(body, ends, doors, s):
    b, m = Shop(body, s), Shop(ends, s)
    front, rear = Shop(doors[1 if s > 0 else 2], s), Shop(doors[3 if s > 0 else 4], s)
    whole1 = join(DOOR_FRONT, SILL_FRONT, DOOR_POST[::-1])
    whole2 = join(DOOR_POST, SILL_REAR, DOOR_REAR[::-1])
    x_front, x_post, x_rear = (L.surface(cut[-1:])[0, 0] for cut in (FRONT_CUT, POST_CUT, REAR_CUT))
    door1 = join(FRONT_CUT, level(x_front - .001, x_post, TUCKED), POST_CUT[::-1])
    door2 = join(POST_CUT, level(x_post, x_rear, TUCKED), REAR_CUT[::-1])
    quarter = join(REAR_CUT, BAND_QUARTER[-1], BUMPER_REAR[::-1], TAIL[TAIL_OUT : TAIL_TOP + 1], GATE_HIGH)
    wing = join(FRONT_CUT[::-1], CORNER, HEAD[HEAD_TOP : HEAD_OUT - 1 : -1], BUMPER_FRONT, BAND_WING[-1])
    bumper = join(
        S.middle(.250, 1), CHIN[CHIN[:, 0] > BAND_BUMPER[-1][0, 0]][::-1], BAND_BUMPER[-1], BUMPER_FRONT[::-1],
        HEAD[HEAD_OUT::-1], HEAD[: HEAD_TOP - 1 : -1], CORNER, (LA, LB), SLOT[::-1], MOUTH[::-1],
    )
    rump = join(JOINT, BUMPER_REAR[MEET - 1 :: -1], TAIL[TAIL_OUT : TAIL_LOW - 1 : -1], GATE_LOW)
    bumper_low = join(VALANCE, BAND_RUMP[-1][::-1], BUMPER_REAR[: MEET - 1 : -1], JOINT[::-1])
    gate = join(GATE_LOW[::-1], TAIL[TAIL_LOW::-1], TAIL[: TAIL_TOP - 1 : -1], GATE_HIGH, (0, LB), STRIP[::-1], PLATE_BOX[::-1])

    pulls = {front: S.cup(-.275, .788), rear: S.cup(-1.020, .812)}
    # The skin bends round a finger cup as well, so give it a ring of its own points.
    L.extra = np.concatenate([*(c.mean(0) + (c - c.mean(0)) * k for c in pulls.values() for k in (1.08, 1.22))])
    S.panel(b, "Paint", wing, soft=BAND_WING[-1])
    for shop, rows in ((b, BAND_WING), (m, BAND_BUMPER), (b, BAND_QUARTER), (m, BAND_RUMP)):
        S.bands(shop, rows)
    S.panel(front, "Paint", door1, [pulls[front]])
    S.panel(rear, "Paint", door2, [pulls[rear]])
    flap = []
    if s < 0:
        flap = [L.find([("x", -1.455, .790)])[0] + .066 * superellipse(36, .80)]
        S.panel(b, "Paint", flap[0])
        b.seam(L, flap[0], .012, closed=True)
    S.panel(b, "Paint", quarter, flap, BAND_QUARTER[-1])
    S.panel(m, "Paint", bumper, [DUCT], BAND_BUMPER[-1])
    S.panel(m, "Paint", rump)
    S.panel(m, "Paint", bumper_low, soft=BAND_RUMP[-1])
    S.panel(b, "Paint", gate)
    low = lambda x: L.along(0, x, 0.0)
    m.strip("Trim", L, join(low(AXLES[0] + ARCH), (LA, 0)), CHIN - (0, .002), 3, 24)
    skid = join(VALANCE, BAND_SKID[-1], low(AXLES[1] - RIM), (0, 0))
    S.panel(m, "Trim", skid, soft=BAND_SKID[-1])
    S.bands(m, BAND_SKID, "Trim")
    m.seam(L, JOINT)
    b.strip("Trim", L, join(low(AXLES[0] - ARCH), low(AXLES[1] + ARCH)), SKIRT - (0, .002), 4, 14)
    for axle, cut in ((AXLES[0], NOSE_CUT), (AXLES[1], TAIL_CUT)):
        b.seam(L, L.find([ring(axle, ARCH + d, cut, cut + 1)[0] for d in (.004, .03, .058)]))
    for cut in (SKIRT, DOOR_FRONT, DOOR_POST, DOOR_REAR, SILL_FRONT, SILL_REAR, BUMPER_FRONT, BUMPER_REAR, GATE_LOW, GATE_HIGH,
                CHIN, VALANCE, join(HEAD[HEAD_TOP], CORNER)):
        b.seam(L, cut)
    S.tread(b, join(SILL_FRONT, SILL_REAR[1:]), .715, .366)
    skid_z = float(L.surface(VALANCE[-1:])[0, 2])
    S.lips(b, ((.226, CLAD(AXLES[0] - ARCH)), (CLAD(AXLES[1] + ARCH), skid_z)))
    for shop, cup in pulls.items():
        S.pull(shop, cup, .002)
    # Cladding of grained plastic from arch to arch, cut where the doors open.
    legs = AXLES[0] - ARCH - .001, AXLES[1] + ARCH + .001
    bottom = lambda x: SILL + .001 + 0 * x
    S.clad(front, join(FRONT_LOW, SILL_FRONT, POST_LOW[::-1], level(x_post, x_front, CLAD)[1:-1]))
    S.clad(rear, join(POST_LOW, SILL_REAR, REAR_LOW[::-1], level(x_rear, x_post, CLAD)[1:-1]))
    x_foot, x_heel = L.surface(DOOR_FRONT[-1:])[0, 0], L.surface(DOOR_REAR[-1:])[0, 0]
    S.clad(b, join(level(legs[0], x_front, CLAD), FRONT_LOW, level(x_foot, legs[0], bottom)))
    S.clad(b, join(REAR_LOW[::-1], level(x_rear, legs[1], CLAD), level(legs[1], x_heel, bottom)))
    S.card(front, whole1, LINING)
    S.card(rear, whole2, LINING)


def headlamp(m):
    loop = dense(rounded(HEAD, .010, 2), .035)
    S.recess(m, loop, .058)
    at = lamp_map(HEAD, slice(0, 15), list(range(28, 13, -1)))
    # A satin blade divides the lamp; the running light follows the outer end like a hook.
    S.ribbon(m, "Trim", at, [.02, .35, .70, .95], [.93, .93, .92, .86], -.012, .012)
    S.ribbon(m, "Lamp", at, [.05, .25, .50, .70, .795, .80], [.115, .115, .125, .17, .36, .80], -.012, .0095)
    S.ribbon(m, "DarkChrome", at, [.07, .30, .55, .70], [.24, .24, .26, .30], -.026, .010, .005)
    # A thin crystal bar under a shelf, and a bright brow over the lamps, further in.
    S.ribbon(m, "BlackGloss", at, [.03, .30, .58], [.36, .36, .38], -.040, .005, .014)
    S.ribbon(m, "Optic", at, [.05, .28, .56], [.300, .300, .312], -.036, .0045, .005)
    S.ribbon(m, "DarkChrome", at, [.03, .30, .58], [.875, .875, .865], -.034, .006, .006)
    for p, size in ((.185, .034), (.445, .034)):
        S.projector(m, at(p, .60)[0], size, .050, 18, soft=.45)
    # Behind the hook, amber cells and a ribbed bezel fill the point that runs back in the wing.
    S.ribbon(m, "Indicator", at, [.845, .885, .94], [.60, .62, .66], -.020, .012)
    for p in np.linspace(.60, .74, 6):
        S.ribbon(m, "DarkChrome", at, [p, p + .012], [.34, .80], -.036, .004, .014)
    S.cover(m, loop)
    return L.point(at(.445, .6), .004)[0]


def taillamp(m):
    loop = dense(rounded(TAIL, .009, 2), .035)
    S.recess(m, loop, .040, "RedLens", "RedLens")
    at = lamp_map(TAIL, slice(0, 15), list(range(28, 13, -1)))
    # The lit guide starts in the arm on the tailgate and drops round the block on the corner.
    S.ribbon(m, "Tail", at, [.05, .28, .50, .68, .80], [.80, .80, .81, .82, .83], -.010, .011)
    S.ribbon(m, "Tail", at, [.80, .805, .74, .58, .42], [.83, .40, .17, .14, .15], -.010, .011)
    for p in np.linspace(.08, .74, 13):
        S.ribbon(m, "RedLens", at, [p, p + .006], [.24, .70], -.028, .005, .014)
    S.ribbon(m, "Optic", at, [.40, .555], [.40, .40], -.019, .024)
    S.ribbon(m, "Indicator", at, [.585, .74], [.42, .44], -.019, .024)
    S.ribbon(m, "LampHousing", at, [.57, .57], [.22, .70], -.022, .005, .010)
    S.cover(m, loop)
    # The lens is split where the tailgate opens.
    m.moulding("LampHousing", L, dense(TAIL[[TAIL_LOW, TAIL_TOP]], .03, False), .005, .0008, -.0008)


def lattice(m, loop, depth, pitch, slope, mat="Trim"):
    """A mesh of crossing ribs inside a mouth, clipped by its outline."""
    inner = trim(L, loop, .001)
    whole = np.concatenate([inner, (inner * (-1, 1) + (2 * LA, 0))[::-1]])
    q = L.point(inner)
    y1, z0, z1 = q[:, 1].max(), q[:, 2].min(), q[:, 2].max()
    zs = np.linspace(z0, z1, 49)  # fine steps, so that every rib runs right to the rim
    lines, spots = [], []
    for way in (1, -1):
        for start in np.arange(-y1 * 2, y1 * 2, pitch):
            ys = start + way * (zs - z0) * slope
            if ys.max() < 0 or ys.min() > y1:
                continue
            lines.append(ys)
    for ys in lines:
        keep = (ys > -.004) & (ys < y1 + .01)
        if keep.sum() < 2:
            continue
        p = L.find([("y", max(0, y), z, 1) for y, z in zip(ys[keep], zs[keep])])
        ok = inside(whole, p + (1e-5, 0)) | (np.abs(p[:, 0] - LA) < 1e-4)
        run = np.flatnonzero(ok)
        if len(run) > 3:
            picks = np.linspace(run[0], run[-1], 2 + len(run) // 24).round().astype(int)
            m.moulding(mat, L, p[picks], .006, .012, -depth, False, True)


def face(m):
    # The slot between the lamps: gloss surround, one satin blade.
    m.edge("LampHousing", L, SLOT, .040, False, -.004)
    m.panel("LampHousing", L, trim(L, SLOT, .003), lift=-.040, every=3)
    m.moulding("BlackGloss", L, SLOT, .010, .004, 0, False, True)
    blade = L.find([("y", y, .694 + .003 * (y / .4) ** 2, 1) for y in np.linspace(0, .385, 9)])
    blade[0, 0] = LA
    m.moulding("DarkChrome", L, blade, .009, .012, -.018)
    # The mouth: a mesh of lozenges behind a plain, body-coloured rim.
    m.edge("Trim", L, MOUTH, .052, False, -.008)
    m.panel("LampHousing", L, trim(L, MOUTH, .004), lift=-.052, every=3)
    m.moulding("BlackGloss", L, MOUTH, .012, .005, 0, False, True)
    lattice(m, MOUTH, .030, .058, .62)
    bar = L.find([("y", y, .388, 1) for y in np.linspace(0, .555, 7)])
    bar[0, 0] = LA
    m.moulding("Trim", L, bar, .026, .022, -.024, False, True)
    # Corner ducts with an upright lamp.
    S.recess(m, DUCT, .036, "Trim", "LampHousing")
    m.moulding("Trim", L, DUCT, .010, .004, 0, True, True)
    S.projector(m, L.find([("y", .742, .338, 1)])[0], .022, .032, 14, soft=.8)
    fin = L.find([("y", y, z, 1) for y, z in ((.756, .372), (.766, .43), (.772, .485))])
    m.moulding("BlackGloss", L, fin, .014, .016, -.026, False, True)


def glasshouse(body, doors, s):
    b = Shop(body, s)
    front, rear = Shop(doors[1 if s > 0 else 2], s), Shop(doors[3 if s > 0 else 4], s)
    at, across, column = S.at, S.across, S.column
    top, high, low = .930, .872, .050
    lead = at(HINGE, 0)[0]  # the pillar runs along a straight line of the skin
    screen, back = S.foot(10.98), S.foot(2.75)
    post = S.lean(POST, 0, top)
    latch = S.lean(LATCH, .215, top, .06)
    frame1 = join(column(lead, 0, top), across(lead, post[-1, 0], top)[1:], post[::-1])

    # The window band kicks up behind the rear seats, inside a painted door frame.
    band2 = rounded(join(at(POST - .001, .012), at(POST - .001, top - .022), at(-.955, top - .022), at(-1.075, .62), at(-1.150, .300), at(-1.060, .012)), [0, 0, .035, .10, .045, .10])
    band1 = trim(U, frame1, .0)
    round1 = rounded(np.array([at(.455, low), at(.455, .13), (lead - .034, .50 * UB), (lead - .034, high * UB), at(POST + .040, high), at(POST + .034, low)]), [.012, .03, .2, .045, .02, .02])
    split = lambda h: -.905 + .055 * h
    round2 = rounded(np.array([at(POST - .034, low), at(POST - .040, high), at(split(.9) + .010, high), at(split(0) + .010, low)]), [.02, .02, .012, .012])
    round3 = rounded(np.array([at(split(0) - .018, low), at(split(.9) - .018, high), at(-.940, high), at(-1.052, .60), at(-1.118, .305), at(-1.050, low)]), [.012, .012, .03, .09, .035, .08])
    panes = [dense(r, .085) for r in (round1, round2, round3)]

    paint = join(
        (back, 0), at(LATCH, 0), latch[1:], across(latch[-1, 0], lead, top)[1:], column(lead, 0, top)[::-1], (screen, 0),
        column(screen, 0, .885), across(screen, UA, .885), (UA, UB), across(0, UA, 1.0)[::-1], (0, .875 * UB),
        across(0, back, .875), column(back, 0, .875)[::-1],
    )
    b.panel("Paint", U, trim(U, paint))
    front.panel("BlackGloss", U, trim(U, band1), [panes[0]], lift=-.0015)
    around = join(at(POST, top), across(post[-1, 0], latch[-1, 0], top)[1:], latch[::-1], at(POST, 0), band2[:1], band2[:1:-1], band2[1:2])
    rear.panel("Paint", U, trim(U, around))
    rear.panel("BlackGloss", U, trim(U, band2, .0015), panes[1:], lift=-.0015)
    rear.seam(U, dense(band2[1:], .06, False), .006, .003, "GlassSeal")
    b.seam(U, latch)
    b.seam(U, join(across(latch[-1, 0], lead, top), column(lead, 0, top)[::-1]))
    b.seam(U, post)
    for shop, pane, name in ((front, panes[0], "Window"), (rear, panes[1], "RearWindow"), (rear, panes[2], "RearWindow")):
        S.pane(shop, pane, name)
    # A satin black strip under the glass, cut at each door.
    for shop, x0, x1 in ((front, .655, POST + .003), (rear, POST - .003, -1.012)):
        foot_line = np.concatenate([U.along(0, x, .010 * UB) for x in np.linspace(x0, x1, 9)])
        shop.moulding("Trim", U, foot_line, .015, .0045, .001)
    S.screen(b, screen, UA, .040, .885, "Window", .036)
    # Gloss blades stand beside the tailgate glass and carry the roof spoiler's ends.
    S.screen(b, back - .075, 0, .036, .860, "RearWindow", .040, .07)
    blade = join((back, 0), column(back, 0, .875), across(back, 0, .875)[1:], (0, .860 * UB), across(0, back - .075, .860), column(back - .075, 0, .860)[::-1])
    b.panel("BlackGloss", U, trim(U, blade, .0015), lift=-.001)
    b.seam(U, column(back, 0, .875))
    S.cowl(b, HINGE, COWL_CORNER)
    for shop, x0, x1 in ((b, -1.60, LATCH), (rear, LATCH + .003, POST - .003), (front, POST + .003, HINGE - .003)):
        S.waist(shop, x0, x1)
    for path in (post, column(lead, 0, top), latch):
        b.tube("Trim", U.point(path, -.045)[::2], .030, 5)


def roof(body):
    b = Shop(body)
    whole = np.array([(0, 0), (ROOF.size[0], 0), ROOF.size, (0, ROOF.size[1])])
    edge = dense(whole, .06)
    b.panel("Paint", ROOF, edge)
    b.panel("Seat", ROOF, trim(ROOF, inset(edge, .02), 0), lift=-.035, back=True, every=2)
    for k in (.034, .966):  # the brazed joints between roof and sides, under a rubber strip
        b.moulding("Trim", ROOF, np.c_[np.linspace(.02, ROOF.size[0] - .02, 24), np.full(24, ROOF.size[1] * k)], .011, .0018)
    # A whip aerial on a small foot.
    c = ROOF.point(np.array([[.17, ROOF.size[1] / 2]]))[0]
    body.ellipsoid("Trim", (c[0], c[1], c[2] + .002), (.042, .021, .020), 12, 5)
    b.tube("Trim", [c + (-.006, 0, .012), c + (-.075, 0, .105), c + (-.128, 0, .176)], .0042, 6)
    # The roof runs out over the tailgate glass in a full-width spoiler.
    q = np.linspace(-1, 1, 27)
    start = ROOF.point(np.c_[np.zeros(27), (q * .975 + 1) / 2 * ROOF.size[1]])
    reach = .165 * (1 - .30 * np.abs(q) ** 6)
    end = start + np.c_[-reach, .012 * q, -.034 - .008 * q**2]
    lift = lambda v: np.array([0, 0, .011 * math.sin(math.pi * v)])
    body.grid("Paint", list(range(27)), steps(5), lambda i, v: tuple(start[i] * (1 - v) + end[i] * v + lift(v)), (0, 0, 1))
    body.grid("Paint", list(range(27)), [0, .5, 1], lambda i, v: tuple(end[i] + (.006 * v, 0, -.022 * v)), (-1, 0, 0))
    under = start + (.0, 0, -.060)
    body.grid("Trim", list(range(27)), [0, 1], lambda i, v: tuple((end[i] + (.006, 0, -.022)) * (1 - v) + under[i] * v), (0, 0, -1))
    for i in (0, 26):
        cap = [start[i], (start[i] + end[i]) / 2 + lift(.5), end[i], end[i] + (.006, 0, -.022), under[i]]
        body.patch("Paint", 4, 1, lambda u, v: tuple(cap[round(u * 4)] * (1 - v) + (end[i] + (.02, 0, -.02)) * v), (0, 1 if i else -1, 0))
    body.grid("RedLens", list(range(10, 17)), [0, 1], lambda i, v: tuple(end[i] + (-.0015 + .003 * v, 0, -.005 - .011 * v)), (-1, 0, 0))


def fittings(body, ends):
    b = Shop(body)
    S.plate(ends, 1, .450)
    S.plate(ends, -1, .741)
    for s in (1, -1):
        shop = Shop(ends, s)
        shop.edge("Paint", L, PLATE_BOX, .026, False, -.004)
        shop.panel("Paint", L, trim(L, PLATE_BOX, .003), lift=-.026)
        bar = L.find([("y", y, .822, -1) for y in np.linspace(0, .300, 6)])
        bar[0, 0] = 0
        shop.moulding("Trim", L, bar, .018, .010)
        # Upright reflectors at the corners of the rear bumper.
        flat = dense(rounded(L.find([("y", y, z, -1) for y, z in ((.545, .466), (.728, .470), (.738, .500), (.560, .500))]), .006, 2), .04)
        shop.panel("BlackGloss", L, inset(flat, -.009), lift=.0008, every=2)
        shop.panel("RedLens", L, flat, lift=.0030, every=2)
        shop.panel("BlackGloss", L, trim(L, STRIP, .0016), lift=-.0006)
        shop.seam(L, STRIP, .006, .004, "GlassSeal")
        S.sensor(shop, [("y", .270, .535, -1), ("y", .600, .580, -1), ("y", .640, .555, 1)])
        # A pressed skid in the middle of the diffuser.
        fin = L.find([("y", .190, z, -1) for z in (.285, .350, .425)])
        shop.moulding("Trim", L, fin, .012, .014, 0, False, True)
        for u0, u1 in ([(13.6, 12.05)] if s > 0 else [(12.9, 11.6)]):  # wipers lie along the foot of the screen
            a = np.interp(np.array([u0, u1]) / (S.m - 1), U.s, U.a)
            blade = U.point(np.c_[np.linspace(a[0], a[1], 9), np.linspace(.085, .115, 9) * UB], .007)
            Shop(body, s).tube("Trim", blade, .0062, 6)
            arm = U.point(np.c_[np.linspace(a[0], (a[0] + a[1]) / 2, 5), np.linspace(.015, .100, 5) * UB], .015)
            Shop(body, s).tube("Trim", arm, .0062, 6)
        for k, z in ((1, .742), (-1, .900)):  # a blank satin disc-ended bar in place of a badge
            bar = L.find([("y", y, z, k) for y in (0, .016, .030)])
            bar[0, 0] = LA if k > 0 else 0
            shop.moulding("DarkChrome", L, bar, .020, .0055, .002 if k < 0 else 0)
    wiper = U.point(np.c_[np.linspace(0, .34, 7), np.linspace(.135, .175, 7) * UB], .007) * (1, -1, 1)
    b.tube("Trim", wiper, .0065, 6)
    b.tube("Trim", U.point(np.c_[np.linspace(0, .18, 3), np.linspace(.075, .155, 3) * UB], .016) * (1, -1, 1), .008, 6)
    b.tube("Metal", [(.72, .10, .180), (-.55, .12, .172), (-.98, .28, .190), (-1.34, .30, .235), (-1.60, .44, .220), (-1.80, .47, .222)], .023, 7)
    body.ellipsoid("Metal", (-1.64, -.02, .225), (.12, .30, .055), 12, 6)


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
        S.mirror(doors[1 if s > 0 else 2], s, (.490, .930, 1.022))
        body.box("DoorTrim", (POST, s * .727, .610), (.088, .066, .760))
    whole = np.array([(0, 0), (BONNET.size[0], 0), BONNET.size, (0, BONNET.size[1])])
    Shop(body).panel("Paint", BONNET, trim(BONNET, dense(whole, .05) * .9998 + .0001, .002))
    roof(body)
    S.underside(body, [(-1.9, .262), (-1.62, .215), (-.90, .176), (.80, .176), (1.5, .196), (1.9, .204)], dip=.003)
    fittings(body, ends)
    body.box("Seat", (-.157, 0, .352), (1.516, 1.44, .042))
    body.box("Seat", (-1.202, 0, .352), (.574, 1.12, .042))  # narrower between the rear wheels
    body.box("DoorTrim", (-1.40, 0, .860), (.48, 1.36, .030))
    for x in (.655, -1.625):
        body.box("Seat", (x, 0, .600), (.043, 1.40, .50))
    root = finish("hatch", body, ends, doors, [float(v) for v in mount], [(HINGE, .87311953), (POST, .87107545)])
    root["undertray"] = True  # it has a floor of its own, so the packer adds none
    return root


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    make()
    given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    out = Path(given[0]) if given else Path(__file__).resolve().parents[2] / "public" / "hatch-street.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format="GLB", export_texcoords=False, export_normals=True,
        export_meshopt_compression_enable=True, export_meshopt_extension="EXT_meshopt_compression",
        export_attributes=True, export_extras=True, export_yup=True, export_animations=False,
        export_cameras=False, export_lights=False,
    )
    print(out, out.stat().st_size)
