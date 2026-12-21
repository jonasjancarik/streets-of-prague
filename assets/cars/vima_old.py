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
from coachwork import export, rear_optic, side_lamps, steps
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
    w -= 0.046 * (1 - smooth(h / 0.20)) + 0.040 * smooth((h - 0.845) / 0.155) ** 1.2
    w += 0.009 * smooth((h - 0.70) / 0.035) * (1 - smooth((h - 0.80) / 0.05))
    gap = min(math.hypot(x - a, z - 0.31) for a in vima.AXLES)
    return w + 0.019 * math.exp(-(((gap - vima.ARCH - 0.012) / 0.052) ** 2))


def crown(k, q):
    return belt(FRONT if k > 0 else BACK) + (-0.014 if k > 0 else 0.006) * (1 - q * q)


NOSE = [
    (0.173, 0.300),
    (0.219, 0.338),
    (0.30, 0.352),
    (0.44, 0.360),
    (0.515, 0.352),
    (BUMPER, 0.330),
    (0.565, 0.292),
    (0.66, 0.280),
    (0.75, 0.255),
    (0.80, 0.205),
]
TAIL = [
    (0.186, 0.150),
    (0.25, 0.212),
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
    turn = max(0, 1 - b**6.5) ** 0.5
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


def ends(body, m, cap, crown):
    qs = [math.sin((t - 0.5) * math.pi) for t in steps(44)]
    for k in (1, -1):
        nose = k > 0

        def at(q, z, d=0):
            return cap(k, q, z, d)

        def band(mat, left, right, base, high, depth, cols=12, rows=1):
            m.patch(
                mat, cols, rows, lambda u, v: at(lerp(left, right, u), lerp(base, high, v), depth), (k, 0, 0)
            )

        def line(mat, path, r=0.004, d=0.004):
            m.tube(mat, [at(q, z, d) for q, z in path], r, 5)

        def disc(mat, q, z, rq, rz, r0, r1, d):
            def point(u, v):
                r, a = lerp(r0, r1, v), math.tau * u
                return at(q + rq * r * math.cos(a), z + rz * r * math.sin(a), d)

            m.patch(mat, 16, 1, point, (k, 0, 0))

        # Unpainted bumper below, metal above, with a step between them.
        plastic = [0.216, 0.25, 0.30, 0.37, 0.44, 0.49, 0.52, 0.535, BUMPER, 0.556, 0.565]
        metal = [0.565, 0.585, 0.60, 0.63, 0.66, 0.70, 0.735, 0.76, 0.785]
        if not nose:
            metal += [0.82, 0.86, 0.90, 0.93]
        body.grid("RubStrip", qs, plastic, lambda q, z: at(q, z), (k, 0, 0))
        body.grid("Paint", qs, metal + [None], lambda q, z: at(q, crown(k, q) if z is None else z), (k, 0, 0))

        def lip(q, v):
            return at(q, 0.216) + Vector((-k * 0.046 * v, -0.014 * q * v, -0.032 * v))

        body.grid("Trim", qs, [0, 1], lip, (k, 0, -1))
        body.grid(
            "Trim",
            qs,
            [0, 1],
            lambda q, v: lip(q, 1).lerp(Vector((k * 1.415, q * 0.651, 0.258)), v),
            (0, 0, -1),
        )
        for s in (-1, 1):
            m.patch(
                "Trim",
                2,
                1,
                lambda u, v: (
                    lip(s, v)
                    + Vector(
                        (-k * (0.06 if nose else 0.067) * u * (1 - 0.64 * v), -0.012 * s * u, 0.012 * u * v)
                    )
                ),
                (0, s, 0),
            )
        # A moulded groove runs round the bumper under its upper edge.
        line("Trim", [(q, 0.478) for q in qs if abs(q) < 0.995], 0.007, 0.001)
        if nose:

            def mouth(u, v, d):
                half = lerp(0.300, 0.335, v)
                return at(half * u, lerp(0.592, 0.752 + 0.006 * (1 - u * u), v), d)

            m.patch("Trim", 20, 5, lambda u, v: mouth(2 * u - 1, v, 0.004), (1, 0, 0))
            ring = [mouth(t * 2 - 1, 0, 0.010) for t in steps(10)]
            ring += [mouth(1, t, 0.010) for t in steps(5)[1:]]
            ring += [mouth(1 - 2 * t, 1, 0.010) for t in steps(10)[1:]]
            ring += [mouth(-1, 1 - t, 0.010) for t in steps(5)[1:]]
            m.tube("Chrome", ring, 0.0085, 6)
            for i in range(-9, 10):
                m.patch(
                    "RubStrip",
                    2,
                    4,
                    lambda u, v: mouth(
                        i * 0.1 + (u - 0.5) * 0.045,
                        lerp(0.05, 0.95, v),
                        0.006 + 0.010 * (1 - abs(2 * u - 1)),
                    ),
                    (1, 0, 0),
                )
            # Lower intake and round fog lamps in the plastic.
            band("Trim", -0.40, 0.40, 0.262, 0.345, 0.004, 22, 3)
            for z in (0.285, 0.315):
                band("RubStrip", -0.40, 0.40, z, z + 0.010, 0.012, 20)
            for s in (-1, 1):
                for mat, r0, r1, d in [
                    ("Trim", 1.25, 0.95, 0.005),
                    ("Chrome", 0.95, 0.80, 0.009),
                    ("ProjectorGlass", 0.80, 0.0, 0.007),
                ]:
                    disc(mat, s * 0.60, 0.305, 0.052, 0.043, r0, r1, d)
                # Tall lamps with rounded inner ends, two bowls and an amber corner.
                head = side_lamps(
                    m,
                    at,
                    s,
                    [
                        (0.375, 0.640, 0.718),
                        (0.402, 0.602, 0.751),
                        (0.47, 0.581, 0.765),
                        (0.62, 0.580, 0.771),
                        (0.80, 0.590, 0.772),
                        (0.93, 0.615, 0.768),
                        (0.982, 0.655, 0.762),
                    ],
                    [
                        ("LampHousing", 0, 1, 0, 1, 0.005),
                        ("LensBed", 0.02, 0.98, 0.05, 0.95, 0.010),
                        ("Indicator", 0.77, 0.965, 0.10, 0.90, 0.014),
                    ],
                    True,
                )

                def bowl(c, w, h, mat, inner, outer, z0, z1):
                    m.grid(
                        mat,
                        [t * math.tau for t in steps(18)],
                        [0, 1],
                        lambda t, v: head(
                            c + w * lerp(inner, outer, v) * math.cos(t),
                            0.5 + h * lerp(inner, outer, v) * math.sin(t),
                            lerp(z0, z1, v),
                        ),
                        (1, s * 0.31, 0),
                    )

                for c, w, h in [(0.545, 0.195, 0.40), (0.215, 0.125, 0.33)]:
                    bowl(c, w, h, "DarkChrome", 0.90, 1.0, 0.026, 0.020)
                    bowl(c, w, h, "Chrome", 0.42, 0.90, 0.010, 0.025)
                    bowl(c, w, h, "Lamp", 0.003, 0.42, 0.022, 0.018)
                m.patch(
                    "LensCover",
                    15,
                    4,
                    lambda u, v: head(u, v, 0.030 + 0.008 * math.sin(v * math.pi)),
                    (1, s * 0.45, 0),
                )
                line("DoorSeam", [(s * 0.955, 0.796), (s * 0.985, 0.70), (s * 0.995, 0.62), (s, 0.565)], 0.003)
                if s > 0:
                    mount = list(head(0.545, 0.5, 0.034))
        else:
            for s in (-1, 1):
                # Upright corner lamps, red over amber and clear, beside the tailgate.
                tail = side_lamps(
                    m,
                    at,
                    s,
                    [
                        (0.735, 0.592, 0.905),
                        (0.765, 0.583, 0.925),
                        (0.86, 0.583, 0.930),
                        (0.94, 0.590, 0.926),
                        (0.982, 0.603, 0.915),
                        (0.998, 0.625, 0.895),
                    ],
                    [
                        ("Trim", 0, 1, 0, 1, 0.005),
                        ("RedLens", 0.03, 0.97, 0.03, 0.97, 0.010),
                        ("Tail", 0.12, 0.88, 0.70, 0.93, 0.014),
                    ],
                    False,
                )
                rear_optic(
                    m,
                    tail,
                    s,
                    [(0.48, 0.53, 0.36, 0.115, "Indicator"), (0.48, 0.24, 0.36, 0.115, "Optic")],
                    12,
                )
                # Tailgate shut line up the inner edge of the lamp.
                seam = [(0.700, 0.952), (0.705, 0.86), (0.705, 0.70), (0.695, 0.61), (0.66, 0.578), (0.4, 0.574), (0, 0.574)]
                line("DoorSeam", [(s * q, z) for q, z in seam], 0.0035, 0.003)
                line("Trim", [(s * q, 0.40) for q in (0.55, 0.66, 0.78)], 0.017, 0.003)
                line("RedLens", [(s * q, 0.40) for q in (0.565, 0.66, 0.765)], 0.011, 0.012)
            band("Trim", -0.30, 0.30, 0.765, 0.792, 0.012, 20, 2)
            m.tube("DarkChrome", [at(0.42, 0.235, -0.03) - Vector((0.10 * t, 0, 0)) for t in steps(3)], 0.024, 10)
        z = 0.425 if nose else 0.685
        x = max(k * at(q, z + dz).x for q in (0, 0.16, 0.339) for dz in (-0.058, 0, 0.058)) + 0.011
        m.box("Trim", (k * (x - 0.025), 0, z), (0.038, 0.534, 0.127))
        m.patch(
            "Plate", 1, 1, lambda u, v: (k * x, (u - 0.5) * 0.514, z + 0.108 * (v - 0.5)), (k, 0, 0)
        )
        m.patch(
            "EUBlue",
            1,
            1,
            lambda u, v: (k * (x + 0.002), -k * (0.219 + 0.036 * u), z + 0.104 * (v - 0.5)),
            (k, 0, 0),
        )
        badge = 0.777 if nose else 0.845
        disc("Chrome", 0, badge, 0.040, 0.026, 0, 1, 0.012)
        disc("Trim", 0, badge, 0.030, 0.020, 0, 1, 0.016)
    return mount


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
                x = lerp(near, end + k * 0.004, u)
                return (x, s * (width(x, max(z, 0.23)) + 0.007 + 0.006 * math.sin(math.pi * v) ** 0.5), z)

            m.patch("RubStrip", 5, 8, wing, (0, s, 0))
            m.patch("RubStrip", 1, 8, lambda u, v: Vector(wing(0, v)) - Vector((0, s * 0.05 * u, 0)), (-k, 0, 0))
            m.patch("RubStrip", 5, 1, lambda u, v: Vector(wing(u, 1)) - Vector((0, s * 0.02 * v, 0)), (0, 0, 1))
    return ends(body, m, cap, crown)


# The later car's assembly looks these up when it runs.
vima.belt, vima.width, vima.crown, vima.cap, vima.roof, vima.bonnet = belt, width, crown, cap, roof, bonnet
vima.side, vima.ends = side, dressed
vima.finish = partial(vima.finish, broad=("Paint", "RubStrip"))

if __name__ == "__main__":
    export("hatch_old", vima.make)
