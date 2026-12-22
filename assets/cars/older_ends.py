"""Noses and tails of the older street cars (vima_old.py, avanta_old.py): a moulded bumper
under a chromed grille, lamps with an amber corner, and upright tail lamps."""

import math

from mathutils import Vector

from coachwork import rear_optic, side_lamps, steps
from sedan_surfaces import lerp


def ends(body, m, cap, crown, look):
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
        top = look["bumper"]
        low = [0.216, 0.25, 0.30, 0.37, 0.44, 0.49, 0.52, 0.535, 0.545, 0.556, 0.565]
        metal = [0.565, 0.585, 0.60, 0.63, 0.66, 0.70, 0.735, 0.76, 0.785]
        if not nose:
            metal += [0.82, 0.86, 0.90, 0.93]
        body.grid(top, qs, low, lambda q, z: at(q, z), (k, 0, 0))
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
        if top == "RubStrip":
            # A moulded groove runs round the bumper under its upper edge.
            line("Trim", [(q, 0.478) for q in qs if abs(q) < 0.995], 0.007, 0.001)
        else:
            # A black insert takes the knocks for the paint.
            for a, b in [(-0.97, -0.375), (0.375, 0.97)] if nose else [(-0.97, 0.97)]:
                band("RubStrip", a, b, 0.445, 0.492, 0.010, 20, 2)
        if nose:

            def mouth(u, v, d):
                base, high, narrow, wide = look["grille"]
                return at(lerp(narrow, wide, v) * u, lerp(base, high + 0.006 * (1 - u * u), v), d)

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
                    look["lamp"],
                    [
                        ("LampHousing", 0, 1, 0, 1, 0.005),
                        ("LensBed", 0.02, 0.98, 0.05, 0.95, 0.010),
                        ("Indicator", *look["amber"], 0.10, 0.90, 0.014),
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

                for c, w, h in look["bowls"]:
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
                line("DoorSeam", [(s * q, z) for q, z in look["corner"]], 0.003)
                if s > 0:
                    mount = list(head(look["bowls"][0][0], 0.5, 0.034))
        else:
            for s in (-1, 1):
                # Upright corner lamps, red over amber and clear, beside the tailgate.
                tail = side_lamps(
                    m,
                    at,
                    s,
                    look["tail"],
                    [
                        ("Trim", 0, 1, 0, 1, 0.005),
                        ("RedLens", 0.03, 0.97, 0.03, 0.97, 0.010),
                        ("Tail", 0.12, 0.88, 0.70, 0.93, 0.014),
                    ],
                    False,
                )
                rear_optic(m, tail, s, look["cells"], 12)
                # Tailgate shut line up the inner edge of the lamp.
                seam = look["seam"]
                line("DoorSeam", [(s * q, z) for q, z in seam], 0.0035, 0.003)
                line("Trim", [(s * q, 0.40) for q in (0.55, 0.66, 0.78)], 0.017, 0.003)
                line("RedLens", [(s * q, 0.40) for q in (0.565, 0.66, 0.765)], 0.011, 0.012)
            band("Trim", -0.30, 0.30, *look["handle"], 0.012, 20, 2)
            m.tube("DarkChrome", [at(0.42, 0.235, -0.03) - Vector((0.10 * t, 0, 0)) for t in steps(3)], 0.024, 10)
        z = look["plate"][0 if nose else 1]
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
        badge = look["badge"][0 if nose else 1]
        disc("Chrome", 0, badge, 0.040, 0.026, 0, 1, 0.012)
        disc("Trim", 0, badge, 0.030, 0.020, 0, 1, 0.016)
    return mount
