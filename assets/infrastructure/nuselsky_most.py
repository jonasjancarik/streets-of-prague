"""Nuselský most. Station is northing on the Praha grid, increasing towards Karlov."""

import numpy as np
from PIL import Image
from structure import Deck, Section

# IPR bridge faces 10511–10570 locate the abutments and pier axes. The road
# includes both approaches. Fit the box to the game's level 2 deck between
# abutments, including the eased grades and the exact tile seam.
SEAM = 680.67
HEIGHTS = [
    (446, 239.26), (450, 239.40), (460, 239.64), (470, 239.72), (480, 239.72),
    (500, 239.62), (530, 239.45), (560, 239.26), (600, 238.99), (630, 238.80),
    (660, 238.57), (SEAM, 238.405), (700, 238.25), (740, 237.92), (760, 237.73),
    (780, 237.52), (810, 237.18), (830, 236.95), (850, 236.76), (860, 236.69),
    (870, 236.64), (880, 236.62), (910, 236.61), (930, 236.56),
]
PIERS = [(515.85, 199.6), (631.38, 195.9), (746.48, 194.4), (861.65, 196.3)]


class Atlas:
    """Concrete formwork with washed edges, joint shadow and galvanised steel."""

    def __init__(self):
        rng = np.random.default_rng(1973)
        self.image = Image.new("RGB", (256, 256), (152, 151, 145))
        self.tiles = {}
        colours = {
            "face-concrete": (180, 177, 166), "pier-concrete": (173, 171, 162),
            "base-concrete": (133, 132, 124), "shade-concrete": (156, 154, 145),
            "rim-concrete": (199, 197, 187), "joint-metal": (69, 73, 72),
            "screen-metal": (96, 111, 114), "cap-steel": (166, 176, 176),
        }
        for i, (name, base) in enumerate(colours.items()):
            x, y = 8 + 64 * (i % 4), 8 + 64 * (i // 4)
            shade = rng.normal(0, 3, (48, 48))
            if name.endswith("concrete"):
                shade += rng.normal(0, 4, (1, 48))
                shade[:, ::12] -= 9
                shade[:2] -= 12
                shade[-1] -= 14
            rgb = np.clip(base + shade[:, :, None], 0, 255).astype("uint8")
            self.image.paste(Image.fromarray(np.pad(rgb, ((8, 8), (8, 8), (0, 0)), "edge")), (x-8, y-8))
            self.tiles[name] = (x, y, 47, 47)

    def uv(self, name, uv):
        x, y, w, h = self.tiles[name]
        return (x + w * uv[0]) / self.image.width, (y + h * uv[1]) / self.image.height


def cross_section(y, h):
    left = np.interp(y, [430.67, SEAM, 930.67], [-2526.20, -2532.58, -2539.20])
    right = np.interp(y, [430.67, SEAM, 930.67], [-2499.50, -2506.04, -2512.16])
    return y, left, y, right, y, h


def pier(m, deck, station, foot):
    # Four separate splayed leaves, each 1.2 m thick. The heads are narrower
    # than the feet. Leave the two slots open right down to the foundations.
    for side in (-1, 1):
        for end in (-1, 1):
            def ring(t):
                centre = deck.point(station)
                x = centre[0] + side * (3.15 + 1.05*t)
                y = station + end * (1.13 + 1.27*t)
                z = foot - 2 + t * (centre[2] - 4.1 - foot + 2)
                w = 2.45 - .45*t
                return np.array([[x-w, y-.6, z], [x+w, y-.6, z], [x+w, y+.6, z], [x-w, y+.6, z]])

            m.support(ring(.085))
            for i in range(12):
                a, b = ring(i/12), ring((i+1)/12)
                mat = "base-concrete" if i == 0 else "pier-concrete"
                for j, normal in enumerate([(0,-1,0), (1,0,0), (0,1,0), (-1,0,0)]):
                    k = (j+1) % 4
                    m.face([a[j], a[k], b[k], b[j]], mat, normal)


def abutment(m, deck, y, sign):
    # Keep these behind the two transverse walks (y 450.7 and 922.1).
    # The surveyed terrain rises at different rates on the two hillsides.
    foot = 222 if sign < 0 else 218
    front = y - sign * 1.8
    centre = deck.point(y)

    def band(width, depth, bottom, top, material):
        x = centre[0]
        a = np.array([[x-width, y, bottom], [x+width, y, bottom],
                      [x+width, front-sign*depth, bottom], [x-width, front-sign*depth, bottom]])
        b = a + [0, 0, top-bottom]
        for j, normal in enumerate([(0,sign,0), (1,0,0), (0,-sign,0), (-1,0,0)]):
            k = (j+1) % 4
            m.face([a[j], a[k], b[k], b[j]], material, normal)
        m.face(b, material, (0,0,1))
        m.face(a, material, (0,0,-1))
        return a

    z = centre[2]
    m.support(band(7.5, 0, foot, z-7.45, "pier-concrete"))
    band(7.45, -.05, z-7.45, z-7.32, "joint-metal")
    band(7.9, .18, z-7.32, z-6.64, "rim-concrete")
    band(5.8, -.12, z-6.64, z-6.38, "base-concrete")
    m.face([deck.point(y, u, h) for u,h in [(-7.1,-.65), (7.1,-.65), (5.9,-6.42), (-5.9,-6.42)]],
           "face-concrete", (0,sign,0))


def span(m, deck, a, b):
    def strip(p, q, mat, normal):
        m.face([deck.point(a, *p), deck.point(b, *p), deck.point(b, *q), deck.point(a, *q)], mat, normal)

    down = (0, 0, -1)
    strip((-5.9, -6.42), (5.9, -6.42), "shade-concrete", down)
    for s in (-1, 1):
        outside = (s, 0, 0)
        strip((s*5.9, -6.42), (s*7.1, -.65), "face-concrete", outside)
        strip((s*7.1, -.65), (-s*.04, -1.18, s), "shade-concrete", down)
        strip((-s*.04, -1.18, s), (s*.08, -1.26, s), "joint-metal", down)
        strip((s*.08, -1.26, s), (s*.08, -.34, s), "rim-concrete", outside)
        strip((s*.08, -.34, s), (-s*.08, -.28, s), "face-concrete", (0,0,1))
        # Folded metal hood above the open screen. Keep the map's low kerb
        # and both lower steel rails, which continue beyond the abutments.
        lip = [(.15, 2.16), (.18, 2.38), (.29, 2.58), (.47, 2.72)]
        for (u,z), (v,h) in zip(lip, lip[1:]):
            for sign in (-1, 1):
                strip((-s*u,z,s), (-s*v,h,s), "cap-steel", (s*sign,0,0))
        for z in (1.56, 2.14):
            for sign in (-1, 1):
                strip((-s*.16,z,s), (-s*.16,z+.044,s), "screen-metal", (s*sign,0,0))


def bracket(m, deck, y):
    for s in (-1, 1):
        def profile(t):
            return [deck.point(t, s*6.6, -.64), deck.point(t, -s*.16, -1.13, s),
                    deck.point(t, -s*.16, -1.43, s), deck.point(t, s*6.6, -2.72)]
        a, b = profile(y-.17), profile(y+.17)
        m.face(a, "pier-concrete", (0,-1,0))
        m.face(b, "pier-concrete", (0,1,0))
        m.face([a[2], b[2], b[3], a[3]], "shade-concrete", (0,0,-1))
        m.face([a[1], b[1], b[2], a[2]], "rim-concrete", (s,0,0))


def screens(m, deck, start, stop):
    for s in (-1, 1):
        # Thin vertical blades, with a returned edge on the structural posts.
        count = round((stop-start)/2.5) * 10
        for i, y in enumerate(np.linspace(start+.05, stop-.05, count+1)):
            post = i % 10 == 0
            w, low = (.038, .13) if post else (.011, 1.)
            p = deck.point(y, -s*.15, 0, s)
            face = [p + [0, dy, z] for dy,z in [(-w,low), (w,low), (w,2.2), (-w,2.2)]]
            m.face(face, "screen-metal", (1,0,0))
            m.face(face, "screen-metal", (-1,0,0))
            if post:
                for j, sign in [(0,-1), (1,1)]:
                    u, v = face[j], face[3-j]
                    m.face([u, v, v+[-s*.075,0,0], u+[-s*.075,0,0]], "screen-metal", (0,sign,0))


def sections(grid):
    for suffix, j, start, stop in [("south", 54, 446, SEAM), ("north", 55, SEAM, 930)]:
        deck = Deck(2, [cross_section(y, h) for y, h in HEIGHTS if start <= y <= stop])
        m = Section("nuselsky-most-" + suffix, (59, j), 220, Atlas(), grid, deck)
        cuts = sorted({start, stop, *(y for y,h in HEIGHTS if start < y < stop),
                       *np.arange(start+5, stop-1, 5)})
        for a,b in zip(cuts, cuts[1:]):
            span(m, deck, a, b)
        for y in np.arange(448, 930, 5):
            if start < y < stop:
                bracket(m, deck, y)
        for y,foot in PIERS:
            if start < y < stop:
                pier(m, deck, y, foot)
        screens(m, deck, start, stop)
        if start < SEAM:
            abutment(m, deck, start, -1)
        else:
            abutment(m, deck, stop, 1)
        yield m
