"""The first Vima: the small upright hatch of about 2000 that still lines Prague's kerbs.

blender -b --factory-startup --python-exit-code 1 -P assets/cars/vima_old.py

It stands on the later car's floor, doors and cabin (vima.py), with its own flatter sides,
taller tail, black bumpers and rubbing strips.
"""

import math
import sys
from functools import partial
from pathlib import Path

from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vima
from coachwork import export, steps
from older_ends import ends
from sedan_surfaces import curve, lerp, smooth

FRONT, BACK = vima.FRONT, vima.BACK
BUMPER = 0.545  # top of the plastic at the nose and the tail


def belt(x):
    return curve(
        [
            (BACK, 0.957),
            (-1.2, 0.952),
            (vima.POST, 0.943),
            (0.36, 0.931),
            (vima.COWL, 0.922),
            (1.24, 0.888),
            (1.45, 0.843),
            (FRONT, 0.803),
        ],
        x,
    )


def width(x, z):
    # Slab sides under one hard shoulder; only the arches are pressed out a little.
    w = curve(
        [
            (BACK, 0.792),
            (-1.45, 0.822),
            (-1.1, 0.836),
            (0.45, 0.838),
            (1.1, 0.83),
            (1.38, 0.815),
            (FRONT, 0.785),
        ],
        x,
    )
    h = (z - vima.foot(x)) / (belt(x) - vima.foot(x))
    # The sills tuck under; the bumpers stay full, to cover the beam the game puts there.
    tuck = 1 - 0.8 * smooth((abs(x + 0.06) - 1.46) / 0.12)
    w -= 0.046 * tuck * (1 - smooth(h / 0.20)) + 0.040 * smooth((h - 0.845) / 0.155) ** 1.2
    w += 0.009 * smooth((h - 0.70) / 0.035) * (1 - smooth((h - 0.80) / 0.05))
    gap = min(math.hypot(x - a, z - 0.31) for a in vima.AXLES)
    return w + 0.019 * math.exp(-(((gap - vima.ARCH - 0.012) / 0.052) ** 2))


def crown(k, q):
    return belt(FRONT if k > 0 else BACK) + (-0.014 if k > 0 else 0.006) * (1 - q * q)


NOSE = [
    (0.173, 0.300),
    (0.216, 0.364),
    (0.30, 0.372),
    (0.44, 0.366),
    (0.515, 0.352),
    (BUMPER, 0.330),
    (0.565, 0.292),
    (0.66, 0.280),
    (0.75, 0.255),
    (0.80, 0.205),
]
TAIL = [
    (0.186, 0.150),
    (0.216, 0.226),
    (0.33, 0.232),
    (0.49, 0.236),
    (0.53, 0.222),
    (BUMPER, 0.182),
    (0.565, 0.160),
    (0.70, 0.158),
    (0.86, 0.150),
    (0.93, 0.138),
    (0.97, 0.118),
]


def cap(k, q, z, d=0):
    x = FRONT if k > 0 else BACK
    b = abs(q)
    l = curve(NOSE if k > 0 else TAIL, z)
    if k > 0:
        # The grille stands a little proud of the lamps either side.
        l += 0.016 * (1 - smooth((b - 0.36) / 0.05)) * smooth((z - 0.56) / 0.02)
    else:
        recess = smooth((z - 0.60) / 0.03) * (1 - smooth((z - 0.755) / 0.03))
        l -= 0.024 * recess * (1 - smooth((b - 0.36) / 0.05))
    turn = max(0, 1 - b**10) ** 0.5
    tangent = (width(x, z) - width(x - k * 0.003, z)) / 0.003
    extend = (0.27 if k > 0 else 0.19) * max(-0.16, min(0.03, tangent)) * turn * b**9
    return Vector((x + k * (l * turn + d * (0.22 + 0.78 * turn)), q * (width(x, z) + extend + d * b * b), z))


def roof(t, q):
    x = lerp(0.03, -1.52, t)
    w = curve([(0, 0.600), (0.2, 0.638), (0.55, 0.655), (0.85, 0.645), (1, 0.625)], t)
    z = curve([(0, 1.335), (0.14, 1.383), (0.35, 1.412), (0.62, 1.414), (0.85, 1.402), (1, 1.380)], t)
    return Vector(
        (
            x + (0.115 * (1 - t) ** 4 - 0.030 * t**4) * (1 - q * q),
            q * w,
            z + 0.026 * (1 - q**10) + 0.013 * (1 - q * q),
        )
    )


def bonnet(t, q):
    x = lerp(vima.COWL, FRONT, t)
    outer = cap(1, q, crown(1, q))
    mid = 1 - q * q
    fold = smooth((0.62 - abs(q)) / 0.05)  # one raised centre panel
    h = belt(x) + mid * lerp(0.030, -0.014, t**1.7) + math.sin(math.pi * t) * 0.012 * fold
    return vima.lid_point(t, q, x, h, 0.095, FRONT, outer, belt, width)


LOOK = {
    "bumper": "RubStrip",  # bare plastic
    "grille": (0.592, 0.752, 0.300, 0.335),
    "lamp": [
        (0.375, 0.640, 0.718),
        (0.402, 0.602, 0.751),
        (0.47, 0.581, 0.765),
        (0.62, 0.580, 0.771),
        (0.80, 0.590, 0.772),
        (0.93, 0.615, 0.768),
        (0.982, 0.655, 0.762),
    ],
    "amber": (0.77, 0.965),
    "bowls": [(0.545, 0.195, 0.40), (0.215, 0.125, 0.33)],
    "corner": [(0.955, 0.796), (0.985, 0.70), (0.995, 0.62), (1, 0.565)],
    "tail": [
        (0.735, 0.592, 0.905),
        (0.765, 0.583, 0.925),
        (0.86, 0.583, 0.930),
        (0.94, 0.590, 0.926),
        (0.982, 0.603, 0.915),
        (0.998, 0.625, 0.895),
    ],
    "cells": [(0.48, 0.53, 0.36, 0.115, "Indicator"), (0.48, 0.24, 0.36, 0.115, "Optic")],
    "seam": [(0.700, 0.952), (0.705, 0.86), (0.705, 0.70), (0.695, 0.61), (0.66, 0.578), (0.4, 0.574), (0, 0.574)],
    "handle": (0.765, 0.792),
    "plate": (0.425, 0.685),
    "badge": (0.777, 0.845),
}


DOORS = {}
plain_side = vima.side


def side(mesh, s, a, b, door, **options):
    if door:
        DOORS[(1 if a > -0.5 else 3) + (s < 0)] = mesh
    return plain_side(mesh, s, a, b, door, **options)


def dressed(body, m, cap, crown):
    """The ends, and the strips along both sides that take the knocks of parked doors."""
    for s in (-1, 1):
        for a, b, mesh in [
            (vima.AXLES[0] - vima.ARCH - 0.045, vima.HINGE + 0.012, m),
            (vima.HINGE - 0.012, vima.POST + 0.012, DOORS[1 + (s < 0)]),
            (vima.POST - 0.012, vima.AXLES[1] + vima.ARCH + 0.045, DOORS[3 + (s < 0)]),
        ]:

            def strip(x, v):
                z = 0.545 + 0.052 * v
                return (x, s * (width(x, z) + 0.003 + 0.011 * math.sin(math.pi * v) ** 0.4), z)

            mesh.grid("RubStrip", [lerp(a, b, t) for t in steps(8)], [0, 0.25, 0.75, 1], strip, (0, s, 0.1))
        # The bumpers run back along the wings to the wheel openings.
        for k, axle in ((1, vima.AXLES[0]), (-1, vima.AXLES[1])):
            end = FRONT if k > 0 else BACK

            def wing(u, v):
                z = lerp(0.206, BUMPER, v)
                reach = vima.ARCH + 0.034
                near = axle + k * math.sqrt(max(0, reach**2 - max(z - 0.31, 0) ** 2))
                x = lerp(near, end + k * 0.018, u)
                return (x, s * (width(x, max(z, 0.23)) + 0.007 + 0.006 * math.sin(math.pi * v) ** 0.5), z)

            m.patch("RubStrip", 5, 8, wing, (0, s, 0))
            m.patch("RubStrip", 1, 8, lambda u, v: Vector(wing(0, v)) - Vector((0, s * 0.05 * u, 0)), (-k, 0, 0))
            m.patch("RubStrip", 5, 1, lambda u, v: Vector(wing(u, 1)) - Vector((0, s * 0.02 * v, 0)), (0, 0, 1))
    return ends(body, m, cap, crown, LOOK)


# The later car's assembly looks these up when it runs.
vima.belt, vima.width, vima.crown, vima.cap, vima.roof, vima.bonnet = belt, width, crown, cap, roof, bonnet
vima.side, vima.ends = side, dressed
vima.finish = partial(vima.finish, broad=("Paint", "RubStrip"))

if __name__ == "__main__":
    export("hatch_old", vima.make)
