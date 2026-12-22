"""The first Avanta estate: the plain long-roofed family car of about 2000.

blender -b --factory-startup --python-exit-code 1 -P assets/cars/avanta_old.py

It stands on the later estate's floor, doors and cabin (avanta.py). The bumpers are painted
with a black insert, the lamps are plain glass blocks and the tail is nearly upright.
"""

import math
import sys
from functools import partial
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import avanta
import avanta_ends
from coachwork import export, lid_point, steps
from older_ends import ends
from sedan_surfaces import curve, lerp, smooth

AXLES, ARCH, FRONT, BACK = avanta.AXLES, avanta.R, avanta.FRONT, avanta.BACK
COWL, HINGE, POST = avanta.COWL, avanta.HINGE, avanta.POST


def belt(x):
    return curve(
        [
            (BACK, 0.950),
            (-1.6, 0.950),
            (-0.4, 0.940),
            (0.58, 0.925),
            (COWL, 0.915),
            (1.54, 0.882),
            (1.82, 0.843),
            (FRONT, 0.812),
        ],
        x,
    )


def width(x, z):
    # Flat doors under a single soft shoulder, and round lips pressed out of the wings.
    w = curve(
        [
            (BACK, 0.832),
            (-1.85, 0.858),
            (-1.38, 0.874),
            (-0.6, 0.876),
            (0.6, 0.876),
            (1.4, 0.870),
            (1.72, 0.858),
            (FRONT, 0.828),
        ],
        x,
    )
    h = (z - avanta.foot(x)) / (belt(x) - avanta.foot(x))
    # The sills tuck under; the bumpers stay full, to cover the beam the game puts there.
    tuck = 1 - 0.8 * smooth((abs(x - 0.08) - 1.72) / 0.15)
    w -= 0.050 * tuck * (1 - smooth(h / 0.20)) + 0.050 * smooth((h - 0.80) / 0.20) ** 1.3
    w += 0.008 * math.exp(-(((h - 0.79) / 0.05) ** 2))
    gap = min(math.hypot(x - a, z - 0.31) for a in AXLES)
    return w + 0.022 * math.exp(-(((gap - ARCH - 0.012) / 0.050) ** 2))


def crown(k, q):
    return belt(FRONT if k > 0 else BACK) + (-0.016 if k > 0 else 0.004) * (1 - q * q)


NOSE = [
    (0.173, 0.300),
    (0.216, 0.372),
    (0.30, 0.386),
    (0.44, 0.386),
    (0.515, 0.368),
    (0.545, 0.338),
    (0.565, 0.302),
    (0.66, 0.286),
    (0.75, 0.255),
    (0.812, 0.195),
]
TAIL = [
    (0.186, 0.190),
    (0.216, 0.262),
    (0.33, 0.276),
    (0.49, 0.276),
    (0.53, 0.262),
    (0.545, 0.226),
    (0.565, 0.202),
    (0.70, 0.198),
    (0.86, 0.186),
    (0.96, 0.160),
]


def cap(k, q, z, d=0):
    x = FRONT if k > 0 else BACK
    b = abs(q)
    l = curve(NOSE if k > 0 else TAIL, z)
    if k > 0:
        l += 0.018 * (1 - smooth((b - 0.35) / 0.05)) * smooth((z - 0.56) / 0.02)
    else:
        recess = smooth((z - 0.60) / 0.03) * (1 - smooth((z - 0.765) / 0.03))
        l -= 0.022 * recess * (1 - smooth((b - 0.36) / 0.05))
    turn = max(0, 1 - b**9) ** 0.5
    tangent = (width(x, z) - width(x - k * 0.003, z)) / 0.003
    extend = (0.29 if k > 0 else 0.22) * max(-0.16, min(0.03, tangent)) * turn * b**8
    return Vector((x + k * (l * turn + d * (0.22 + 0.78 * turn)), q * (width(x, z) + extend + d * b * b), z))


def bonnet(t, q):
    x = lerp(COWL, FRONT, t)
    outer = cap(1, q, crown(1, q))
    mid = 1 - q * q
    # Two folds run from the corners of the grille to the windscreen.
    fold = math.exp(-(((abs(q) - lerp(0.74, 0.40, t)) / 0.07) ** 2))
    h = belt(x) + mid * lerp(0.032, -0.016, t**1.7) + math.sin(math.pi * t) * 0.014 * fold
    return lid_point(t, q, x, h, 0.11, FRONT, outer, belt, width)


def rail(t):
    x = lerp(0.235, -1.93, t)
    w = curve([(0, 0.612), (0.17, 0.655), (0.48, 0.668), (0.80, 0.655), (1, 0.632)], t)
    z = curve([(0, 1.318), (0.13, 1.372), (0.33, 1.402), (0.68, 1.404), (0.88, 1.392), (1, 1.372)], t)
    return x, w, z


def roof(t, q):
    x, w, z = rail(t)
    bow = 0.125 * (1 - t) ** 4 - 0.030 * t**4
    return Vector((x + bow * (1 - q * q), q * w, z + 0.024 * (1 - q**10) + 0.012 * (1 - q * q)))


LOOK = {
    "bumper": "Paint",
    "grille": (0.596, 0.758, 0.292, 0.318),
    "lamp": [
        (0.362, 0.606, 0.762),
        (0.375, 0.590, 0.777),
        (0.55, 0.586, 0.781),
        (0.72, 0.590, 0.780),
        (0.87, 0.600, 0.776),
        (0.955, 0.618, 0.770),
        (0.985, 0.650, 0.758),
    ],
    "amber": (0.80, 0.965),
    "bowls": [(0.50, 0.20, 0.40), (0.17, 0.115, 0.33)],
    "corner": [(0.955, 0.80), (0.985, 0.70), (0.995, 0.62), (1, 0.565)],
    "tail": [
        (0.700, 0.606, 0.868),
        (0.722, 0.592, 0.888),
        (0.84, 0.588, 0.898),
        (0.93, 0.592, 0.900),
        (0.980, 0.604, 0.896),
        (0.998, 0.622, 0.882),
    ],
    "cells": [(0.40, 0.40, 0.27, 0.10, "Indicator"), (0.40, 0.17, 0.27, 0.09, "Optic")],
    "seam": [(0.675, 0.945), (0.680, 0.86), (0.680, 0.70), (0.670, 0.61), (0.64, 0.578), (0.4, 0.574), (0, 0.574)],
    "handle": (0.778, 0.808),
    "plate": (0.405, 0.690),
    "badge": (0.786, 0.862),
}

DOORS = {}
plain_side = avanta.side


def side(mesh, s, a, b, door, **options):
    if door:
        DOORS[(1 if a > -0.5 else 3) + (s < 0)] = mesh
    return plain_side(mesh, s, a, b, door, **options)


def dressed(body, m, cap, crown, steps=steps):
    """The ends, and slim strips along the doors."""
    for s in (-1, 1):
        for a, b, mesh in [
            (AXLES[0] - ARCH - 0.045, HINGE + 0.012, m),
            (HINGE - 0.012, POST + 0.012, DOORS[1 + (s < 0)]),
            (POST - 0.012, AXLES[1] + ARCH + 0.050, DOORS[3 + (s < 0)]),
        ]:

            def strip(x, v):
                z = 0.548 + 0.040 * v
                return (x, s * (width(x, z) + 0.003 + 0.010 * math.sin(math.pi * v) ** 0.4), z)

            mesh.grid("RubStrip", [lerp(a, b, t) for t in steps(10)], [0, 0.25, 0.75, 1], strip, (0, s, 0.1))
        # The painted bumpers lap over the wings as far as the wheel openings.
        for k, axle in ((1, AXLES[0]), (-1, AXLES[1])):
            end = FRONT if k > 0 else BACK

            def wing(u, v):
                z = lerp(0.206, 0.545, v)
                near = axle + k * math.sqrt(max(0, (ARCH + 0.034) ** 2 - max(z - 0.31, 0) ** 2))
                x = lerp(near, end + k * 0.004, u)
                return (x, s * (width(x, max(z, 0.23)) + 0.007 + 0.006 * math.sin(math.pi * v) ** 0.5), z)

            m.patch("Paint", 6, 8, wing, (0, s, 0))
            m.patch("Paint", 1, 8, lambda u, v: Vector(wing(0, v)) - Vector((0, s * 0.05 * u, 0)), (-k, 0, 0))
            m.patch("Trim", 6, 1, lambda u, v: Vector(wing(u, 1)) - Vector((0, s * 0.02 * v, 0)), (0, 0, 1))
            m.tube("DoorSeam", [Vector(wing(u, 1)) + Vector((0, 0, 0.001)) for u in steps(6)], 0.003, 5)
    return ends(body, m, cap, crown, LOOK)


# The later car's assembly looks these up when it runs.
avanta.belt, avanta.width, avanta.cap, avanta.cap_top = belt, width, cap, crown
avanta.bonnet, avanta.rail, avanta.roof = bonnet, rail, roof
avanta.side, avanta_ends.finish_ends = side, dressed
avanta.spoiler = partial(avanta.spoiler, depth=0.055)
avanta.panels = partial(avanta.panels, section=width)
avanta.finish = partial(avanta.finish, broad=("Paint", "RubStrip"))

if __name__ == "__main__":
    export("estate_old", avanta.make)
