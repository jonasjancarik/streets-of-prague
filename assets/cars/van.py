"""The high-roof delivery van. Metres, X forward, Y left, Z up.

blender -b --factory-startup --python-exit-code 1 -P assets/cars/van.py -- [out.glb]
"""

import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from coachwork import Skin, finish
from panelwork import Shop, dense, flow, inset, rounded, trim
from shellwork import join, lamp_map, superellipse, unit
from van_form import ARCH, AXLES, COWL_CORNER, HINGE, HUB, POST, SLIDE, shell

S = shell()
L, U, BONNET, ROOF = S.L, S.U, S.BONNET, S.ROOF
LA, LB, UA, UB = S.LA, S.LB, S.UA, S.UB
line, ring, RIM = S.line, S.ring, S.rim
DOOR_FOOT, SILL, LINING = 0.330, 0.316, 0.872
NOSE_BLACK, TAIL_BLACK = 42.0, 143.5  # where the black bumpers end on the arches
DOOR_TOP, SLIDE_TOP, GATE_TOP, GATE = 0.745, 0.900, 0.945, 0.845


def on_ring(axle, k):
    return ring(axle, RIM, k, k + 1)[0]


def arc(axle, start, end):
    """The outer edge of an arch band between two angles."""
    return line(ring(axle, RIM, start, end), .04)


def level(x0, x1, z):
    return L.find([("x", x, z) for x in np.linspace(x0, x1, max(2, int(abs(x1 - x0) / .12) + 1))])


# ---- the shut lines
DOOR_FRONT = join(S.lx(HINGE), line([("x", 1.180, 1.18), ("x", 1.180, 1.00), ("x", 1.178, .74), ("x", 1.166, .58), ("x", 1.142, .46), ("x", 1.132, DOOR_FOOT)], .04))
DOOR_POST = join(S.lx(POST), line([("x", POST, 1.18), ("x", POST, .80), ("x", POST, DOOR_FOOT)]))
SLIDE_BACK = join(S.lx(SLIDE), line([("x", SLIDE, 1.18), ("x", SLIDE, .80), ("x", SLIDE, DOOR_FOOT)]))
SILL_FRONT = line([("x", x, DOOR_FOOT) for x in np.linspace(1.132, POST, 9)])
SILL_BACK = line([("x", x, DOOR_FOOT) for x in np.linspace(POST, SLIDE, 9)])
SKIRT = line([("x", x, SILL) for x in np.linspace(AXLES[0] - ARCH, AXLES[1] + ARCH, 14)])

# Tail lamp: a tall, narrow block on the corner of the box.
TAIL = L.find([
    ("y", .872, .720, -1), ("y", .888, .717, -1), ("x", -2.477, .715), ("x", -2.463, .715),
    ("x", -2.448, .716), ("x", -2.431, .719), ("x", -2.416, .732), ("x", -2.410, .780),
    ("x", -2.410, 1.000), ("x", -2.416, 1.049), ("x", -2.431, 1.062), ("x", -2.448, 1.065), ("x", -2.463, 1.066), ("x", -2.477, 1.066), ("y", .872, 1.062, -1),
])
TAIL = join(flow(TAIL[:8], 2)[:-1], flow(TAIL[7:], 2))
# Headlamp: a large, upright lamp that sweeps back into the wing.
HEAD = L.find([
    ("y", .572, .722, 1), ("y", .650, .716, 1), ("y", .730, .714, 1), ("y", .800, .718, 1),
    ("x", 2.288, .729), ("x", 2.226, .746), ("x", 2.166, .776), ("x", 2.112, .836),
    ("x", 2.130, .930), ("x", 2.180, .963), ("x", 2.234, .969), ("x", 2.292, .966), ("y", .780, .958, 1), ("y", .690, .949, 1), ("y", .590, .936, 1),
])
HEAD = join(flow(HEAD[:8], 2)[:-1], flow(HEAD[7:], 2))

FRONT_BAND = S.arch_band(AXLES[0], 0, NOSE_BLACK - .2, (.312, None))
WING_BAND = S.arch_band(AXLES[0], NOSE_BLACK + .2, 180, (None, .280))
QUARTER_BAND = S.arch_band(AXLES[1], 0, TAIL_BLACK - .2, (.280, None))
REAR_BAND = S.arch_band(AXLES[1], TAIL_BLACK + .2, 180, (None, .310))

GATE_FOOT = L.find([("y", GATE, .608, -1)])[0]
BLACK_IN = line([("y", 0, .598, -1), ("y", .42, .599, -1), ("y", GATE, .608, -1)], .10)
BLACK_IN[0, 0] = 0
BLACK_OUT = join(BLACK_IN[-1], line([("y", .885, .609, -1), ("x", -2.46, .610), ("x", -2.36, .609), on_ring(AXLES[1], TAIL_BLACK)], .05))
BLACK_REAR = join(BLACK_IN[:-1], BLACK_OUT)
BLACK_FRONT = line([on_ring(AXLES[0], NOSE_BLACK), ("x", 2.05, .640), ("x", 2.20, .650), ("x", 2.32, .654), ("y", .72, .656, 1), ("y", .50, .657, 1), ("y", .25, .659, 1), ("y", 0, .660, 1)], .06)
BLACK_FRONT[-1, 0] = LA
GATE_SIDE = join(BLACK_IN[-1], line([("y", GATE, z, -1) for z in (.70, .86, 1.03, 1.12, 1.20)], .10), L.along(1, GATE, LB, -1)[0])
GATE_UP = U.find([("y", y, z, -1) for y, z in ((.842, 1.30), (.826, 1.50), (.806, 1.72), (.782, 1.94), (.757, 2.10))])
GATE_UP = join((U.along(1, GATE, 0.0, -1)[0][0], 0), GATE_UP, (GATE_UP[-1, 0], GATE_TOP * UB))

GRILLE = S.half([("y", 0, .710, 1), ("y", .465, .714, 1), ("y", .530, .775, 1), ("y", .538, .905, 1), ("y", 0, .915, 1)], (.030, .020, .020), 1)
MOUTH = S.half([("y", 0, .392, 1), ("y", .480, .394, 1), ("y", .560, .430, 1), ("y", .560, .492, 1), ("y", 0, .498, 1)], (.014, .018, .014), 1)
FOG = dense(rounded(L.find([("y", .680, .430, 1), ("y", .800, .436, 1), ("y", .800, .540, 1), ("y", .680, .535, 1)]), .018), .06)


def pressed(shop, skin, loop, depth=.015):
    """A shallow panel pressed into sheet metal; returns the hole to leave in the sheet round it."""
    floor = inset(loop, .017)
    p = [skin.point(loop), skin.point((loop + floor) / 2, -depth * .5), skin.point(floor, -depth)]
    n, inward = skin.normal(loop), unit(skin.point(floor) - skin.point(loop))
    shop.band("Paint", p, [unit(n + inward * .25), unit(n + inward * .95), unit(n + inward * .25)])
    shop.panel("Paint", skin, floor, lift=-depth)
    return loop


def body_side(body, ends, doors, s):
    b, m, door = Shop(body, s), Shop(ends, s), Shop(doors[1 if s > 0 else 2], s)
    whole = join(DOOR_FRONT, SILL_FRONT, DOOR_POST[::-1])
    slide = join(DOOR_POST, SILL_BACK, SLIDE_BACK[::-1])
    wing = join(DOOR_FRONT[::-1], (LA, LB), GRILLE[::-1], BLACK_FRONT[::-1], WING_BAND[-1])
    quarter = join(SLIDE_BACK, QUARTER_BAND[-1], BLACK_OUT[::-1], GATE_SIDE[1:])
    gate = join(BLACK_IN, GATE_SIDE[1:], (0, LB))
    pulls = [(door, S.cup(.250, 1.035, (.088, .028)))]
    if s < 0:
        pulls.append((b, S.cup(-.040, 1.035, (.088, .028))))
    L.extra = np.concatenate([c.mean(0) + (c - c.mean(0)) * k for _, c in pulls for k in (1.08, 1.22)])
    S.panel(b, "Paint", wing, [HEAD])
    for shop, rows in ((b, WING_BAND), (m, FRONT_BAND), (b, QUARTER_BAND), (m, REAR_BAND)):
        S.bands(shop, rows, "Trim")
    S.panel(door, "Paint", whole, [pulls[0][1]])
    holes = [pulls[1][1]] if s < 0 else []
    if s > 0:
        holes = [L.find([("x", -.130, .860)])[0] + .078 * superellipse(32, .5)]
        S.panel(b, "Paint", holes[0])
        b.seam(L, holes[0], .012, closed=True)
    S.panel(b, "Paint", slide, holes)
    S.panel(b, "Paint", quarter, [TAIL])
    recess = dense(rounded(L.find([("y", .10, .72, -1), ("y", .745, .72, -1), ("y", .745, 1.165, -1), ("y", .10, 1.165, -1)]), .035), .12)
    S.panel(b, "Paint", gate, [pressed(b, L, recess)])

    low = lambda x: L.along(0, x, 0.0)
    below = lambda x, z: L.find([("x", x, v) for v in np.linspace(z, HUB, 4)[:-1]])
    chin = join(low(AXLES[0] + RIM), below(AXLES[0] + RIM, .312), arc(AXLES[0], 0, NOSE_BLACK)[:-1], BLACK_FRONT, MOUTH[::-1], (LA, 0))
    S.panel(m, "Trim", chin, [FOG])
    skid = join(BLACK_REAR, arc(AXLES[1], TAIL_BLACK, 180), below(AXLES[1] - RIM, .310)[::-1], low(AXLES[1] - RIM), (0, 0))
    S.panel(m, "Trim", skid)
    b.strip("Trim", L, join(low(AXLES[0] - ARCH), low(AXLES[1] + ARCH)), SKIRT - (0, .002), 4, 14)
    for cut in (SKIRT, DOOR_FRONT, DOOR_POST, SLIDE_BACK, SILL_FRONT, SILL_BACK, BLACK_FRONT, BLACK_REAR, GATE_SIDE):
        b.seam(L, cut)
    S.tread(b, SILL_FRONT, .850, .470)
    S.lips(b, ((9, 9), (9, 9)))
    for shop, cup in pulls:
        S.pull(shop, cup, .0, "Trim", stations=11, round_=6)
    # A plastic rubbing strip at the height of other cars' doors.
    for shop, x0, x1 in ((door, 1.140, POST + .003), (b, POST - .003, SLIDE + .003), (b, SLIDE - .003, AXLES[1] + RIM + .030)):
        S.clad(shop, join(level(x0, x1, .610), level(x1, x0, .478)), .013)
    S.card(door, whole, LINING)
    if s < 0:  # the sliding door's track
        track = np.concatenate([U.along(0, x, .034 * UB) for x in np.linspace(SLIDE - .012, -2.300, 8)])
        b.moulding("Trim", U, track, .052, .013, 0, False, True)
        b.moulding("DarkChrome", U, track, .012, .004, .0125)
    # Outside hinges, three to a leaf, and the handle on the right one.
    for skin, z in ((L, .800), (U, 1.420), (U, 2.010)):
        y = GATE - max(0, z - 1.24) * .085
        strap = skin.find([("y", y - .075, z, -1), ("y", y + .010, z, -1)])
        b.moulding("Trim", skin, strap, .046, .016, 0, False, True)
        pin = skin.point(skin.find([("y", y + .012, z, -1)]), .014)[0]
        b.tube("Trim", [pin - (0, 0, .040), pin + (0, 0, .040)], .0125, 6)
    if s < 0:
        plate = dense(rounded(L.find([("y", .030, .935, -1), ("y", .085, .935, -1), ("y", .085, 1.095, -1), ("y", .030, 1.095, -1)]), .010, 2), .10)
        S.clad(b, plate, .010)
        grip = L.point(L.find([("y", .058, .955, -1), ("y", .058, .985, -1), ("y", .058, 1.045, -1), ("y", .058, 1.075, -1)]), .012)
        b.tube("DarkChrome", grip - np.array([(0, 0, 0), (.020, 0, 0), (.020, 0, 0), (0, 0, 0)]), .0085, 6)


def headlamp(m):
    loop = dense(rounded(HEAD, .010, 2), .045)
    S.recess(m, loop, .062)
    at = lamp_map(HEAD, slice(0, 15), list(range(28, 13, -1)))
    # Two round lamps over a light bar along the foot.
    S.ribbon(m, "Lamp", at, [.05, .28, .55, .80], [.13, .12, .13, .24], -.012, .011)
    S.ribbon(m, "BlackGloss", at, [.08, .40, .78], [.30, .30, .36], -.026, .007, .012)
    for p, size in ((.19, .056), (.49, .050)):
        S.projector(m, at(p, .60)[0], size, .050, 16, soft=.9)
    S.ribbon(m, "Indicator", at, [.68, .76, .86], [.60, .60, .60], -.020, .062)
    S.cover(m, loop)
    return L.point(at(.33, .55), .004)[0]


def taillamp(m):
    loop = dense(rounded(TAIL, .003, 1), .05)
    S.recess(m, loop, .040, "RedLens", "RedLens")
    # Stop and tail over the indicator, the reversing lamp at the foot.
    for mat, z0, z1 in (("Tail", .905, 1.035), ("Indicator", .835, .885), ("Optic", .770, .815)):
        spots = L.find([("y", .893, (z0 + z1) / 2, -1), ("x", -2.458, (z0 + z1) / 2), ("x", -2.432, (z0 + z1) / 2)])
        m.moulding(mat, L, spots, (z1 - z0) * .86, .006, -.018, False, True)
    for z in (.825, .895):
        m.moulding("RedLens", L, L.find([("y", .880, z, -1), ("x", -2.460, z), ("x", -2.420, z)]), .006, .004, -.008)
    S.cover(m, loop)


def face(m):
    m.edge("Trim", L, GRILLE, .055, False, -.006)
    m.panel("LampHousing", L, trim(L, GRILLE, .004), lift=-.055)
    m.moulding("Trim", L, GRILLE, .020, .009, 0, False, True)
    for z, y in ((.756, .500), (.812, .520), (.868, .524)):
        bar = L.find([("y", v, z, 1) for v in np.linspace(0, y, 6)])
        bar[0, 0] = LA
        m.moulding("Trim", L, bar, .026, .022, -.036, False, True)
    bar = L.find([("y", v, .8135, 1) for v in np.linspace(0, .518, 6)])
    bar[0, 0] = LA
    m.moulding("DarkChrome", L, bar, .007, .003, -.013)
    m.edge("Trim", L, MOUTH, .050, False, -.006)
    m.panel("LampHousing", L, trim(L, MOUTH, .004), lift=-.050)
    for z in (.428, .463):
        bar = L.find([("y", v, z, 1) for v in np.linspace(0, .535, 6)])
        bar[0, 0] = LA
        m.moulding("Trim", L, bar, .012, .014, -.030, False, True)
    S.recess(m, FOG, .034, "Trim", "LampHousing")
    S.projector(m, L.find([("y", .738, .487, 1)])[0], .034, .030, 14, soft=1.0)


def glasshouse(body, doors, s):
    b, door = Shop(body, s), Shop(doors[1 if s > 0 else 2], s)
    at, across, column = S.at, S.across, S.column
    lead, screen = at(HINGE, 0)[0], S.foot(11.42)
    glass = .735
    post = S.lean(POST, 0, DOOR_TOP)
    tall = S.lean(POST, 0, SLIDE_TOP, n=11)
    back = S.lean(SLIDE, 0, SLIDE_TOP, n=11)
    opening = join(column(lead, 0, DOOR_TOP), across(lead, post[-1, 0], DOOR_TOP)[1:], post[::-1])
    pane = dense(rounded(np.array([at(1.060, .035), at(1.060, .10), (lead - .050, .40 * UB), (lead - .050, .680 * UB), at(POST + .060, .680), at(POST + .060, .035)]), [.014, .06, .16, .05, .03, .02]), .085)
    door.panel("Paint", U, trim(U, opening), [pane])
    S.pane(door, pane, "Window")
    slide = join(tall, across(tall[-1, 0], back[-1, 0], SLIDE_TOP)[1:], back[::-1])
    bay = lambda x0, x1, h0, h1: dense(rounded(np.array([at(x0, h0), at(x0, h1), at(x1, h1), at(x1, h0)]), .045), .14)
    b.panel("Paint", U, trim(U, slide), [pressed(b, U, bay(POST - .085, SLIDE + .085, .085, .835))])
    over = join(tall[-1], tall[np.searchsorted(tall[:, 1], DOOR_TOP * UB) :][::-1], across(post[-1, 0], lead, DOOR_TOP))
    paint = join(
        GATE_UP[0], back, across(back[-1, 0], tall[-1, 0], SLIDE_TOP)[1:], over[1:],
        column(lead, 0, DOOR_TOP)[::-1][1:], (screen, 0), column(screen, 0, glass)[1:], across(screen, UA, glass)[1:], (UA, UB),
        across(0, UA, 1.0)[::-1][1:], (0, GATE_TOP * UB), across(0, GATE_UP[-1, 0], GATE_TOP)[1:], GATE_UP[::-1][1:-1],
    )
    b.panel("Paint", U, trim(U, paint), [pressed(b, U, bay(SLIDE - .110, -2.330, .115, .860))])
    leaf = join((0, 0), GATE_UP, across(GATE_UP[-1, 0], 0, GATE_TOP)[1:])
    hollow = dense(rounded(U.find([("y", .10, 1.315, -1), ("y", .740, 1.315, -1), ("y", .690, 2.050, -1), ("y", .10, 2.050, -1)]), .040), .14)
    b.panel("Paint", U, trim(U, leaf), [pressed(b, U, hollow)])
    for cut in (tall, back, across(tall[-1, 0], back[-1, 0], SLIDE_TOP), across(post[-1, 0], lead, DOOR_TOP), column(lead, 0, DOOR_TOP), GATE_UP, across(0, GATE_UP[-1, 0], GATE_TOP)):
        b.seam(U, cut)
    # A pressed rib covers the joint at the waist, all along the box and across the doors.
    for x0, x1 in ((POST - .004, SLIDE + .004), (SLIDE - .004, -2.36)):
        rib = np.concatenate([U.along(0, x, .004 * UB) for x in np.linspace(x0, x1, 9)])
        b.moulding("Paint", U, rib, .024, .0055)
    b.moulding("Paint", U, np.c_[np.linspace(.004, GATE_UP[0, 0] - .004, 7), np.full(7, .004 * UB)], .024, .0055)
    door.moulding("Trim", U, np.concatenate([U.along(0, x, .012 * UB) for x in np.linspace(1.150, POST + .004, 9)]), .020, .006, .001)
    S.screen(b, screen, UA, .036, glass, "Window", .046, .06)
    S.cowl(b, HINGE, COWL_CORNER)
    S.waist(door, POST + .003, HINGE - .003)
    S.waist(b, SLIDE, POST - .003)
    S.waist(b, -2.36, SLIDE)
    b.tube("Trim", U.point(post, -.045)[::2], .034, 5)
    b.tube("Trim", U.point(column(lead, 0, DOOR_TOP), -.045)[::2], .030, 5)


def roof(body):
    b = Shop(body)
    edge = dense(np.array([(0, 0), (ROOF.size[0], 0), ROOF.size, (0, ROOF.size[1])]), .08)
    b.panel("Paint", ROOF, edge)
    # Stiffening ribs pressed along the roof.
    for k in np.linspace(.14, .86, 5):
        a = np.linspace(.12, ROOF.size[0] - .50, 7)
        b.moulding("Paint", ROOF, np.c_[a, np.full(7, k * ROOF.size[1])], .075, .011)
    c = ROOF.point(np.array([[ROOF.size[0] - .22, ROOF.size[1] / 2]]))[0]
    body.box("Trim", (c[0], c[1], c[2] + .006), (.060, .036, .022))
    b.tube("Trim", [c + (-.004, 0, .010), c + (-.130, 0, .200)], .0042, 5)


def fittings(body, ends):
    b = Shop(body)
    S.plate(ends, 1, .5635)
    S.plate(ends, -1, .5000, .006)
    # A rubber strip seals the joint between the two rear doors.
    middle = L.find([("y", 0, z, -1) for z in (.606, .72, .86, 1.03, 1.11, 1.17, 1.236)])
    middle[:, 0] = 0
    b.moulding("GlassSeal", L, middle, .020, .004)
    b.moulding("GlassSeal", U, np.c_[np.zeros(9), np.linspace(0, GATE_TOP, 9) * UB], .020, .004)
    for s in (1, -1):
        shop = Shop(ends, s)
        flat = dense(rounded(L.find([("y", y, z, -1) for y, z in ((.700, .485), (.850, .487), (.852, .530), (.700, .528))]), .006, 2), .06)
        shop.panel("RedLens", L, flat, lift=.0030, every=2)
        shop.edge("RedLens", L, flat, .004, start=.0030)
        S.sensor(shop, [("y", .300, .545, -1), ("y", .620, .550, -1)])
        # A ribbed step in the top of the rear bumper.
        for x in (-2.578, -2.566, -2.554):
            shop.mesh.box("Trim", (x, s * .30, .6015), (.0055, .50, .006))
        stop = np.c_[np.linspace(0, .16, 3), np.full(3, .972 * UB)]
        shop.panel("RedLens", U, join(stop + (0, .010), stop[::-1] - (0, .010)), lift=.004)
        for u0, u1 in ([(13.7, 12.2)] if s > 0 else [(12.9, 11.8)]):
            a = np.interp(np.array([u0, u1]) / (S.m - 1), U.s, U.a)
            Shop(body, s).tube("Trim", U.point(np.c_[np.linspace(a[0], a[1], 9), np.linspace(.080, .110, 9) * UB], .008), .0075, 6)
            Shop(body, s).tube("Trim", U.point(np.c_[np.linspace(a[0], (a[0] + a[1]) / 2, 5), np.linspace(.010, .095, 5) * UB], .016), .0075, 6)
    b.tube("Metal", [(1.0, .10, .250), (-.80, .12, .245), (-1.20, .34, .262), (-1.70, .36, .285), (-2.20, .50, .300), (-2.50, .52, .310)], .028, 6)


def make():
    body, ends = Skin(), Skin()
    doors = {1: Skin(), 2: Skin()}
    mount = None
    for s in (1, -1):
        body_side(body, ends, doors, s)
        lamp = headlamp(Shop(ends, s))
        mount = lamp if mount is None else mount
        taillamp(Shop(ends, s))
        face(Shop(ends, s))
        glasshouse(body, doors, s)
        # Tall mirrors, black throughout, on two arms.
        S.mirror(doors[1 if s > 0 else 2], s, (1.060, 1.106, 1.455), (.072, .092, .150), (.040, -.150, -.130), sweep=.10, power=.55, mat="Trim")
        body.box("DoorTrim", (POST - .060, s * .900, .900), (.060, .070, 1.000))
    whole = np.array([(0, 0), (BONNET.size[0], 0), BONNET.size, (0, BONNET.size[1])])
    Shop(body).panel("Paint", BONNET, trim(BONNET, dense(whole, .06) * .9998 + .0001, .002))
    roof(body)
    S.underside(body, [(-2.58, .350), (-2.10, .300), (-1.10, .262), (1.10, .262), (2.10, .290), (2.58, .305)], dip=.003)
    fittings(body, ends)
    # The cab: floor, bulkhead behind the seats, headlining and the panel ahead of the pedals.
    body.box("Seat", (.640, 0, .455), (1.000, 1.700, .049))
    body.box("DoorTrim", (.190, 0, 1.210), (.030, 1.740, 1.500))
    body.box("Seat", (.540, 0, 1.975), (.760, 1.560, .020))
    body.box("Seat", (1.500, 0, .820), (.044, 1.240, .72))
    root = finish("van", body, ends, doors, [float(v) for v in mount], [(HINGE, .9949216)])
    root["cabHeader"] = [0.88, 2.015]  # visors and mirror hang from the headlining, not the load box roof
    root["undertray"] = True  # it has a floor of its own, so the packer adds none
    return root


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    make()
    given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    out = Path(given[0]) if given else Path(__file__).resolve().parents[2] / "public" / "van-street.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format="GLB", export_texcoords=False, export_normals=True,
        export_meshopt_compression_enable=True, export_meshopt_extension="EXT_meshopt_compression",
        export_attributes=True, export_extras=True, export_yup=True, export_animations=False,
        export_cameras=False, export_lights=False,
    )
    print(out, out.stat().st_size)
