"""Parts of a Prague shopfront, built in wall metres: x to the right, y up from the pavement,
z out towards the street (0 is the face of the wall). No Blender in here, so shop-kit.py can
both draw it and write it out for the game.

Sections, handles, screws and tiles keep their true size; only the plain runs between them
follow the parameters, always in straight proportion, so the same faces fit any width.
"""
import math
from dataclasses import dataclass, field


@dataclass(frozen=True)
class P:
    W: float = 3.40   # clear width of the opening
    T: float = 2.96   # its height above the pavement
    S: float = 0.62   # window sill
    F: float = 0.15   # floor behind the door
    H: float = 0.44   # sign
    R: float = 1.10   # reach of the awning


DOOR = 1.02           # door zone, frame to frame
Z_FRAME, Z_GLASS = -0.165, -0.212
Z_ROOM = -0.80        # where the display zone ends and the painted room begins


@dataclass
class Kit:
    faces: list = field(default_factory=list)   # (points, material, uv or None, normals or None)
    arrays: list = field(default_factory=list)

    def poly(self, pts, mat, uv=None, normals=None):
        self.faces.append(([tuple(map(float, p)) for p in pts], mat, uv, normals))

    # ---- flat pieces; corners run anticlockwise as seen from outside ----
    def front(self, l, b, r, t, z, mat, uv=None):
        self.poly([(l, b, z), (r, b, z), (r, t, z), (l, t, z)], mat, uv)

    def top(self, l, r, y, z0, z1, mat):
        self.poly([(l, y, z1), (r, y, z1), (r, y, z0), (l, y, z0)], mat)

    def under(self, l, r, y, z0, z1, mat):
        self.poly([(l, y, z0), (r, y, z0), (r, y, z1), (l, y, z1)], mat)

    def right(self, x, b, t, z0, z1, mat):
        self.poly([(x, b, z1), (x, b, z0), (x, t, z0), (x, t, z1)], mat)

    def left(self, x, b, t, z0, z1, mat):
        self.poly([(x, b, z0), (x, b, z1), (x, t, z1), (x, t, z0)], mat)

    def box(self, l, b, r, t, z0, z1, mat, c=0.003, back=False):
        """Six sides with the edges round the front taken off."""
        zc = z1 - c
        self.front(l + c, b + c, r - c, t - c, z1, mat)
        self.right(r, b + c, t - c, z0, zc, mat)
        self.left(l, b + c, t - c, z0, zc, mat)
        self.top(l + c, r - c, t, z0, zc, mat)
        self.under(l + c, r - c, b, z0, zc, mat)
        if c:
            self.poly([(r - c, b + c, z1), (r, b + c, zc), (r, t - c, zc), (r - c, t - c, z1)], mat)
            self.poly([(l, b + c, zc), (l + c, b + c, z1), (l + c, t - c, z1), (l, t - c, zc)], mat)
            self.poly([(l + c, t - c, z1), (r - c, t - c, z1), (r - c, t, zc), (l + c, t, zc)], mat)
            self.poly([(l + c, b, zc), (r - c, b, zc), (r - c, b + c, z1), (l + c, b + c, z1)], mat)
            for x, s in ((l, 1), (r, -1)):
                for y, u in ((b, 1), (t, -1)):
                    tri = [(x + s * c, y, zc), (x + s * c, y + u * c, z1), (x, y + u * c, zc)]
                    self.poly(tri if s * u < 0 else tri[::-1], mat)
                    q = [(x, y + u * c, z0), (x, y + u * c, zc), (x + s * c, y, zc), (x + s * c, y, z0)]
                    self.poly(q if s * u > 0 else q[::-1], mat)
        if back:
            self.poly([(r, b, z0), (l, b, z0), (l, t, z0), (r, t, z0)], mat)

    # ---- sections swept along a run ----
    def ring(self, l, b, r, t, profile, mat):
        """A moulding all round the inside of an opening, mitred: profile of (inset, z)."""
        for (i, z), (j, w) in zip(profile, profile[1:]):
            self.poly([(l + i, b + i, z), (l + j, b + j, w), (l + j, t - j, w), (l + i, t - i, z)], mat)
            self.poly([(r - j, b + j, w), (r - i, b + i, z), (r - i, t - i, z), (r - j, t - j, w)], mat)
            self.poly([(l + j, t - j, w), (r - j, t - j, w), (r - i, t - i, z), (l + i, t - i, z)], mat)
            self.poly([(l + i, b + i, z), (r - i, b + i, z), (r - j, b + j, w), (l + j, b + j, w)], mat)

    def arch(self, l, r, t, profile, mat, foot=0.0):
        """A moulding up both sides and over the top of an opening: (outset, z)."""
        for (i, z), (j, w) in zip(profile, profile[1:]):
            self.poly([(l - j, foot, w), (l - i, foot, z), (l - i, t + i, z), (l - j, t + j, w)], mat)
            self.poly([(r + i, foot, z), (r + j, foot, w), (r + j, t + j, w), (r + i, t + i, z)], mat)
            self.poly([(l - i, t + i, z), (r + i, t + i, z), (r + j, t + j, w), (l - j, t + j, w)], mat)

    def run(self, l, r, profile, mat, ends=True):
        """A moulding along the front, its section (y, z) going up or round the outside."""
        for (y, z), (h, w) in zip(profile, profile[1:]):
            self.poly([(l, y, z), (r, y, z), (r, h, w), (l, h, w)], mat)
        if ends:
            self.poly([(r, y, z) for y, z in profile][::-1], mat)
            self.poly([(l, y, z) for y, z in profile], mat)

    def tube(self, path, radius, mat, n=10, caps=True):
        rings, last = [], None
        for i, p in enumerate(path):
            a, b = path[max(0, i - 1)], path[min(len(path) - 1, i + 1)]
            d = norm(sub(b, a))
            if last is None:
                e = norm(cross(d, (0, 1, 0) if abs(d[1]) < 0.9 else (1, 0, 0)))
            else:
                e = norm(sub(last, scale(d, dot(last, d))))
            last, g = e, cross(d, e)
            rings.append([(add(p, add(scale(e, radius * math.cos(k * math.tau / n)), scale(g, radius * math.sin(k * math.tau / n)))),
                           add(scale(e, math.cos(k * math.tau / n)), scale(g, math.sin(k * math.tau / n)))) for k in range(n)])
        for a, b in zip(rings, rings[1:]):
            for k in range(n):
                q = [a[k], b[k], b[(k + 1) % n], a[(k + 1) % n]][::-1]
                self.poly([v[0] for v in q], mat, None, [v[1] for v in q])
        if caps:
            self.poly([v[0] for v in rings[0]][::-1][::-1], mat)
            self.poly([v[0] for v in rings[-1]][::-1], mat)

    def disc(self, x, y, z, radius, high, mat, n=10):
        """A screw head or lock cylinder standing off the front."""
        at = lambda k, r, w: (x + r * math.cos(k * math.tau / n), y + r * math.sin(k * math.tau / n), w)
        self.poly([at(k, radius * 0.8, z + high) for k in range(n)], mat)
        for k in range(n):
            self.poly([at(k, radius, z), at(k + 1, radius, z), at(k + 1, radius * 0.8, z + high), at(k, radius * 0.8, z + high)], mat)


def add(a, b): return tuple(x + y for x, y in zip(a, b))
def sub(a, b): return tuple(x - y for x, y in zip(a, b))
def scale(a, k): return tuple(x * k for x in a)
def dot(a, b): return sum(x * y for x, y in zip(a, b))
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def norm(a):
    n = math.sqrt(dot(a, a)) or 1.0
    return tuple(x / n for x in a)


# ---- The parts ----
GF, GG = Z_FRAME, Z_GLASS
# Timber member as it steps back to the glass: flat, quirk, ovolo, glazing bead, rubber.
MEMBER = [(0.0, GF), (0.028, GF), (0.030, GF - 0.004), (0.033, GF - 0.004), (0.036, GF - 0.007),
          (0.041, GF - 0.017), (0.043, GF - 0.028), (0.050, GF - 0.030), (0.054, GG + 0.004)]
GASKET = [(0.054, GG + 0.004), (0.058, GG + 0.001)]


def light(k, l, b, r, t, frame="paint"):
    """One pane in its moulded frame; the rectangle runs along the middles of the members."""
    k.ring(l, b, r, t, MEMBER, frame)
    k.ring(l, b, r, t, GASKET, "rubber")
    k.front(l + 0.057, b + 0.057, r - 0.057, t - 0.057, GG, "glass")


def opening(k, p):
    """Rendered reveal, the raised surround with its fillet, and the granite feet it stands on."""
    foot, low = 0.46, 0.445      # the plaster runs down behind the bevel of the stone
    k.right(0, low, p.T, GF - 0.08, -0.012, "plaster")
    k.left(p.W, low, p.T, GF - 0.08, -0.012, "plaster")
    k.under(0, p.W, p.T, GF - 0.08, -0.012, "plaster")
    k.arch(0, p.W, p.T, [(0, -0.012), (0.012, 0.020), (0.026, 0.028), (0.112, 0.028), (0.118, 0.034),
                         (0.128, 0.042), (0.142, 0.042), (0.150, 0.034), (0.153, 0.0)], "plaster", low)
    for s in (0, 1):
        l, r = ((-0.172, 0.006), (p.W - 0.006, p.W + 0.172))[s]
        k.box(l, 0, r, foot, GF - 0.08, 0.055, "stone", 0.008)
    # Sealant between render and frame.
    k.ring(0, 0, p.W, p.T, [(0, GF - 0.004), (0.007, GF - 0.009), (0.010, GF - 0.02)], "seal")
    # A zinc flashing keeps water off the head of the surround.
    k.run(-0.155, p.W + 0.155, [(p.T + 0.150, 0.0), (p.T + 0.150, 0.056), (p.T + 0.154, 0.056), (p.T + 0.166, 0.0)], "zinc")


def joinery(k, p, lights=1):
    head = p.F + 2.14
    a, w = 0.008, p.W - 0.008
    # Outer frame's returns into the reveal.
    k.right(w, p.S, p.T - 0.008, GF - 0.07, GF, "paint")
    k.left(a, p.F, p.T - 0.008, GF - 0.07, GF, "paint")
    mid = (DOOR + w) / 2
    light(k, a, head, DOOR, p.T - 0.008)
    light(k, DOOR, head, mid, p.T - 0.008)
    light(k, mid, head, w, p.T - 0.008)
    if lights == 1:
        light(k, DOOR, p.S, w, head)
    else:
        light(k, DOOR, p.S, mid, head)
        light(k, mid, p.S, w, head)
    # A thin moulding along the transom throws the rain off.
    k.run(a, w, [(head - 0.016, GF), (head - 0.013, GF + 0.010), (head - 0.004, GF + 0.016), (head + 0.008, GF + 0.016),
                 (head + 0.020, GF + 0.006), (head + 0.024, GF)], "paint")
    # Sill: sloped, nosed, with a drip underneath, on the stallriser.
    k.run(DOOR - 0.012, w, [(p.S - 0.050, GF - 0.02), (p.S - 0.050, GF + 0.052), (p.S - 0.044, GF + 0.052), (p.S - 0.044, GF + 0.060),
                            (p.S - 0.050, GF + 0.060), (p.S - 0.050, GF + 0.074), (p.S - 0.044, GF + 0.081), (p.S - 0.030, GF + 0.083),
                            (p.S - 0.019, GF + 0.078), (p.S - 0.014, GF + 0.068), (p.S + 0.006, GF)], "paint")


def stallriser(k, p):
    """Bevelled glazed tiles in real joints over a granite skirting."""
    l, r, b, t = DOOR + 0.030, p.W, 0.115, p.S - 0.050
    z = GF + 0.022
    k.front(l, b, r, t, z - 0.0075, "grout")
    k.box(l - 0.014, 0, l + 0.002, t, GF - 0.07, z + 0.004, "paint", 0.003)
    k.box(DOOR + 0.030, 0, p.W, 0.115, GF - 0.03, GF + 0.040, "stone", 0.006)
    # A low sill covers the ground between it and the face of the wall.
    k.box(DOOR + 0.030, 0, p.W, 0.020, GF + 0.030, 0.030, "stone", 0.004)
    tile, joint = (0.150, 0.075), 0.003
    rows = max(1, round((t - b) / (tile[1] + joint)))
    high = (t - b) / rows
    for row in range(rows):
        y0, y1 = b + row * high + joint / 2, b + (row + 1) * high - joint / 2
        x = l - (0.0765 if row % 2 else 0)
        n = 0
        while x < r - 0.004:
            x0, x1 = max(l + 0.001, x), min(r - 0.001, x + tile[0])
            if x1 - x0 > 0.012:
                e = 0.011 if x1 - x0 > 0.05 else 0.004
                # No tiler sets two alike.
                h = hash((row * 7 + 3) * 1009 + n * 31) % 1000 / 1000 - 0.5
                g = hash((row * 13 + 5) * 907 + n * 57) % 1000 / 1000 - 0.5
                f = z + h * 0.0012
                m = f"tile{(row * 5 + n * 3) % 4}"
                if (row, n) in ((3, 4), (3, 5), (1, 11)):
                    m = "tile-odd"          # what the hardware shop had when these came off
                elif (row, n) == (0, 8):    # and one that is still missing
                    x, n = x + tile[0] + joint, n + 1
                    continue
                i = [(x0 + e, y0 + e, f - g * 0.0008), (x1 - e, y0 + e, f + g * 0.0008), (x1 - e, y1 - e, f + g * 0.0008), (x0 + e, y1 - e, f - g * 0.0008)]
                o = [(x0, y0, z - 0.0035), (x1, y0, z - 0.0035), (x1, y1, z - 0.0035), (x0, y1, z - 0.0035)]
                k.poly(i, m)
                for s in range(4):
                    k.poly([o[s], o[(s + 1) % 4], i[(s + 1) % 4], i[s]], m)
            x += tile[0] + joint
            n += 1


def door(k, p):
    head, b = p.F + 2.14, p.F + 0.022
    l, r, t = 0.008, DOOR, head
    z = GF - 0.012                      # face of the leaf
    # Jambs with a rebate, then the shadow gap round the leaf.
    for x0, x1 in ((l, l + 0.050), (r - 0.034, r + 0.034)):
        k.box(x0, p.F, x1, t - 0.02, GF - 0.07, GF, "paint", 0.004)
    k.box(l + 0.050, t - 0.030, r - 0.034, t + 0.004, GF - 0.07, GF, "paint", 0.003)
    a, c, d = l + 0.054, r - 0.038, t - 0.034
    # What shows in the gap is the dark rebate behind it.
    k.ring(l + 0.045, p.F, r - 0.030, t - 0.015, [(0, GF - 0.056), (0.022, GF - 0.056)], "dark")
    stile, kick = 0.098, 0.30
    # Leaf: rails and stiles round one tall pane, a kick panel below.
    k.ring(a, b, c, d, [(0, z - 0.045), (0, z - 0.003), (0.003, z), (0.06, z)], "paint")
    leaf = [(0.06, z), (stile - 0.012, z), (stile - 0.010, z - 0.004), (stile - 0.006, z - 0.006), (stile - 0.001, z - 0.014),
            (stile + 0.002, z - 0.024), (stile + 0.008, z - 0.026), (stile + 0.012, GG + 0.004)]
    k.ring(a, b + kick - 0.02, c, d, leaf, "paint")
    k.front(a + 0.06, b + 0.06, c - 0.06, b + kick + 0.04, z, "paint")
    k.front(a + stile + 0.012, b + kick - 0.02 + stile + 0.012, c - stile - 0.012, d - stile - 0.012, GG, "glass")
    # Stainless kick plate with its screws.
    k.box(a + 0.030, b + 0.028, c - 0.030, b + kick, z, z + 0.0015, "steel", 0.0007)
    for x in (a + 0.045, (a + c) / 2, c - 0.045):
        for y in (b + 0.043, b + kick - 0.015):
            k.disc(x, y, z + 0.0015, 0.0045, 0.0012, "steel", 6)
    # Weatherboard at the foot of the leaf.
    k.run(a + 0.01, c - 0.01, [(b + 0.003, z), (b + 0.003, z + 0.020), (b + 0.006, z + 0.024), (b + 0.012, z + 0.022), (b + 0.028, z + 0.002)], "alu")
    # Pull handle: a stainless bar on two posts with roses.
    x, y0, y1 = c - 0.052, p.F + 0.86, p.F + 1.36
    k.tube([(x, y0 - 0.05, z + 0.062), (x, y1 + 0.05, z + 0.062)], 0.0135, "steel", 14)
    for y in (y0, y1):
        k.tube([(x, y, z), (x, y, z + 0.056)], 0.009, "steel", 10, False)
        k.disc(x, y, z, 0.019, 0.004, "steel", 14)
    # Lock below it: oval plate and cylinder with its key slot.
    k.box(x - 0.016, p.F + 0.70, x + 0.016, p.F + 0.78, z, z + 0.006, "steel", 0.003)
    k.disc(x, p.F + 0.74, z + 0.006, 0.0085, 0.004, "brass", 12)
    k.front(x - 0.001, p.F + 0.735, x + 0.001, p.F + 0.745, z + 0.0102, "dark")
    # Three lift-off hinges, half in the jamb.
    for y in (b + 0.20, (b + d) / 2, d - 0.20):
        for e, m in ((0, "steel"), (0.047, "steel")):
            k.tube([(a - 0.003, y - 0.045 + e, z + 0.007), (a - 0.003, y - 0.002 + e, z + 0.007)], 0.0075, m, 8)
    # Closer on the leaf with its arm to the frame.
    y = d - 0.055
    k.box(a + 0.10, y - 0.028, a + 0.335, y + 0.028, z, z + 0.046, "alu", 0.006)
    k.tube([(a + 0.17, y + 0.026, z + 0.024), (a + 0.17, y + 0.040, z + 0.024)], 0.010, "steel", 10)
    k.tube([(a + 0.17, y + 0.040, z + 0.024), (a + 0.36, y + 0.052, z + 0.075), (a + 0.46, y + 0.064, z + 0.022)], 0.006, "alu", 8)
    # Aluminium threshold with grip ridges.
    prof = [(p.F, GF - 0.07)]
    prof = [(p.F, GF + 0.028), (p.F + 0.004, GF + 0.026)]
    for i in range(7):
        q = GF + 0.018 - i * 0.010
        prof += [(p.F + 0.010, q), (p.F + 0.010, q - 0.004), (p.F + 0.0075, q - 0.005), (p.F + 0.0075, q - 0.009)]
    prof += [(p.F + 0.010, GF - 0.06)]
    k.run(l + 0.05, r - 0.034, prof, "alu", False)


def step(k, p):
    """One granite slab from the pavement to the floor, worn round at its nosing."""
    y = p.F
    k.run(-0.0, DOOR + 0.036, [(0.0, 0.040), (y - 0.045, 0.040), (y - 0.040, 0.046), (y - 0.034, 0.062), (y - 0.020, 0.068), (y - 0.009, 0.064),
                               (y - 0.002, 0.052), (y, 0.034), (y, GF - 0.01)], "stone", False)
    nose = [(y - 0.045, GF - 0.01), (y - 0.045, 0.040), (y - 0.040, 0.046), (y - 0.034, 0.062), (y - 0.020, 0.068), (y - 0.009, 0.064), (y - 0.002, 0.052), (y, 0.034), (y, GF - 0.01)]
    for x, f, way in ((-0.0, k.left, 1), (DOOR + 0.036, k.right, -1)):
        f(x, 0, y - 0.045, GF - 0.01, 0.040, "stone")
        k.poly([(x, a, z) for a, z in nose][::way], "stone")


def awning(k, p, n=29, rows=10):
    """A cassette awning, let down: slightly slack cloth, folding arms, a straight valance."""
    l, r = -0.10, p.W + 0.10
    y = p.T + 0.205
    # Cassette: an extruded aluminium section with a hood, and its cast end caps.
    c = [(y - 0.012, 0.012), (y - 0.022, 0.050), (y - 0.022, 0.100), (y - 0.010, 0.128), (y + 0.020, 0.146), (y + 0.060, 0.146),
         (y + 0.090, 0.132), (y + 0.108, 0.104), (y + 0.114, 0.070), (y + 0.114, 0.012)]
    k.run(l, r, c, "case")
    for x0, x1 in ((l - 0.012, l + 0.004), (r - 0.004, r + 0.012)):
        k.run(x0, x1, [(a + (0.003 if a > y + 0.04 else -0.003), z + 0.003) for a, z in c], "case")
    for x in (l + 0.35, r - 0.35):
        k.box(x - 0.035, y - 0.03, x + 0.035, y + 0.13, 0, 0.014, "alu", 0.002)
    # Cloth.
    y0, z0 = y + 0.018, 0.140
    y1, z1 = y0 - 0.62, p.R
    def at(u, v):
        x = l + 0.03 + (r - l - 0.06) * u
        slack = 0.042 * math.sin(math.pi * v) * (0.55 + 0.45 * math.sin(math.pi * u))
        wave = 0.0045 * math.sin(u * 47 + v * 2.0) * v * (1 - 0.35 * v) + 0.006 * math.sin(u * 13 + 1.0) * math.sin(math.pi * v)
        return (x, y0 + (y1 - y0) * v - slack + wave, z0 + (z1 - z0) * v - slack * 0.2)
    def bend(u, v):
        e = 1e-3
        a = sub(at(u + e, v), at(u - e, v)); b = sub(at(u, v - e), at(u, v + e))
        return norm(cross(a, b))
    for i in range(n):
        m = "cloth" if i % 2 == 0 else "cloth2"
        for j in range(rows):
            uv = [(i / n, (j + 1) / rows), ((i + 1) / n, (j + 1) / rows), ((i + 1) / n, j / rows), (i / n, j / rows)]
            pts, nor = [at(*q) for q in uv], [bend(*q) for q in uv]
            k.poly(pts, m, None, nor)
        # The underside needs fewer folds: it is only seen in shade.
        for j in range(4):
            uv = [(i / n, (j + 1) / 4), ((i + 1) / n, (j + 1) / 4), ((i + 1) / n, j / 4), (i / n, j / 4)]
            k.poly([add(at(*q), scale(bend(*q), -0.006)) for q in uv][::-1], m + "-under", None, [scale(bend(*q), -1) for q in uv][::-1])
    # Front bar and the valance hanging from its groove.
    k.run(l + 0.01, r - 0.01, [(y1 - 0.024, z1 - 0.008), (y1 - 0.024, z1 + 0.012), (y1 - 0.016, z1 + 0.020), (y1 + 0.004, z1 + 0.021), (y1 + 0.012, z1 + 0.014),
                               (y1 + 0.012, z1 - 0.004), (y1 + 0.004, z1 - 0.010), (y1 - 0.024, z1 - 0.008)], "case")
    def hang(u, v):
        x = l + 0.03 + (r - l - 0.06) * u
        return (x, y1 - 0.022 - 0.185 * v - 0.030 * v * math.exp(-((u - 0.68) / 0.11) ** 2), z1 + 0.004 + v * (0.012 * math.sin(u * 41) + 0.007 * math.sin(u * 17 + 2)))
    steps = 3
    for i in range(n * 2):
        m = "cloth" if i // 2 % 2 == 0 else "cloth2"
        for j in range(steps):
            uv = [(i / n / 2, (j + 1) / steps), ((i + 1) / n / 2, (j + 1) / steps), ((i + 1) / n / 2, j / steps), (i / n / 2, j / steps)]
            pts = [hang(*q) for q in uv]
            nor = [norm(cross(sub(hang(u + 1e-3, v), hang(u - 1e-3, v)), (0, 1, 0))) for u, v in uv]
            k.poly(pts, m, None, nor)
            k.poly([add(q, (0, 0, -0.0025)) for q in pts][::-1], m + "-under", None, [scale(o, -1) for o in nor][::-1])
        # Its bound hem.
        a, b = hang(i / n / 2, 1), hang((i + 1) / n / 2, 1)
        k.poly([add(a, (0, -0.004, 0.002)), add(b, (0, -0.004, 0.002)), add(b, (0, 0.010, 0.002)), add(a, (0, 0.010, 0.002))], "hem")
    # Folding arms: shoulder under the cassette, elbow outwards, hand on the bar.
    for s in (0, 1):
        x = (l + 0.42, r - 0.42)[s]
        way = (1, -1)[s]
        sh, el, ha = (x, y - 0.018, 0.085), (x + way * 0.30, (y + y1) / 2 - 0.105, p.R * 0.53), (x + way * 0.06, y1 - 0.034, p.R - 0.022)
        k.box(x - 0.045, y - 0.050, x + 0.045, y - 0.012, 0.03, 0.115, "case", 0.006, True)
        k.tube([sh, el], 0.019, "case", 8)
        k.tube([el, ha], 0.015, "case", 8)
        k.tube([add(el, (0, -0.028, 0)), add(el, (0, 0.028, 0))], 0.026, "case", 12)
        k.tube([add(ha, (0, -0.02, 0)), add(ha, (0, 0.02, 0))], 0.020, "case", 10)


def sign(k, p):
    """A lightbox: folded aluminium case, lipped frame, acrylic set back in it, on two rails."""
    b = p.T + 0.375
    t, l, r = b + p.H, 0.02, p.W - 0.02
    for y in (b + 0.10, t - 0.10):
        k.box(l + 0.06, y - 0.015, r - 0.06, y + 0.015, 0, 0.032, "alu", 0.002)
    k.box(l, b, r, t, 0.030, 0.150, "sign-case", 0.002, True)
    k.ring(l, b, r, t, [(0.0, 0.150), (0.0, 0.162), (0.002, 0.164), (0.020, 0.164), (0.022, 0.162), (0.022, 0.1515)], "sign-case")
    k.front(l + 0.021, b + 0.021, r - 0.021, t - 0.021, 0.1520, "sign", [(0, 0), (1, 0), (1, 1), (0, 1)])
    # Screws along the lip.
    n = 6
    for i in range(n):
        x = l + 0.05 + (r - l - 0.10) * i / (n - 1)
        for y in (b + 0.011, t - 0.011):
            k.disc(x, y, 0.164, 0.0042, 0.0016, "steel", 6)
    for y in (b + p.H / 2,):
        for x in (l + 0.011, r - 0.011):
            k.disc(x, y, 0.164, 0.0042, 0.0016, "steel", 8)
    # Cable: gland, loop and clips up the wall.
    x = r - 0.22
    k.tube([(x, t - 0.004, 0.07), (x, t + 0.018, 0.07)], 0.010, "rubber", 8)
    k.tube([(x, t + 0.012, 0.07), (x, t + 0.05, 0.066), (x + 0.01, t + 0.085, 0.035), (x + 0.014, t + 0.12, 0.008), (x + 0.014, t + 0.40, 0.006)], 0.0045, "rubber", 6)


def display(k, p):
    """The lined box behind the window: goods stand on its floor (at the sill)."""
    w = p.W - 0.008
    y = p.S + 0.055
    k.top(DOOR + 0.05, w - 0.03, y, Z_ROOM, GG - 0.02, "board")
    k.front(DOOR + 0.05, y - 0.03, w - 0.03, y, GG - 0.02, "board")
    k.left(w - 0.03, y, p.T - 0.05, Z_ROOM, GG - 0.02, "lining")
    # A slim post and return where the display meets the door.
    k.right(DOOR + 0.012, p.F, p.T - 0.05, Z_ROOM, GG - 0.03, "lining")
    k.under(0.05, w - 0.03, p.T - 0.05, Z_ROOM, GG - 0.02, "ceiling")
    # Spot rail with its lamps, aimed at the goods.
    q = GG - 0.13
    k.box(DOOR + 0.12, p.T - 0.075, w - 0.10, p.T - 0.05, q - 0.012, q + 0.012, "black", 0.001, True)
    for i in range(3):
        x = DOOR + 0.35 + (w - DOOR - 0.65) * i / 2
        k.tube([(x, p.T - 0.075, q), (x, p.T - 0.105, q)], 0.006, "black", 6)
        k.tube([(x, p.T - 0.10, q + 0.02), (x, p.T - 0.19, q - 0.05)], 0.030, "black", 8, False)
        k.disc(x, p.T - 0.19, q - 0.052, 0.027, 0.001, "bulb", 8)
    # Entrance: matwell and side wall.
    k.top(0.05, DOOR, p.F, Z_ROOM, GF - 0.05, "floor")
    k.top(0.16, DOOR - 0.10, p.F + 0.006, Z_ROOM + 0.02, GF - 0.13, "mat")
    k.right(0.03, p.F, p.T - 0.05, Z_ROOM, GF - 0.045, "lining")     # right up to the frame


def prints(k, p):
    """What is stuck on the glass, at its true size."""
    z = GG + 0.0012
    q = [(0, 0), (1, 0), (1, 1), (0, 1)]
    a, c = 0.062 + 0.11, DOOR - 0.038 - 0.11
    m = (a + c) / 2
    k.front(m - 0.105, p.F + 1.42, m + 0.105, p.F + 1.42 + 0.297, z, "print:hours", q)
    for name, x, y, w, h in (("stickers-cards", c - 0.085, 0.66, 0.080, 0.120), ("wifi", c - 0.090, 0.80, 0.075, 0.112), ("dog", a + 0.004, 0.66, 0.080, 0.120),
                             ("no-icecream", a + 0.010, 0.80, 0.066, 0.099), ("pull", c - 0.062, 1.16, 0.050, 0.075)):
        k.front(x, p.F + y, x + w, p.F + y + h, z, "print:" + name, q)
    w = p.W - 0.008
    k.front(w - 0.45, p.S + 0.62, w - 0.11, p.S + 0.62 + 0.51, z, "print:poster", q)
    k.front(w - 0.42, p.S + 0.24, w - 0.21, p.S + 0.24 + 0.297, z, "print:job", q)
    # Tape, and what older notices left behind.
    for x, y in ((w - 0.45, p.S + 1.115), (w - 0.125, p.S + 1.118), (w - 0.425, p.S + 0.52), (w - 0.225, p.S + 0.523), (m - 0.108, p.F + 1.70), (m + 0.093, p.F + 1.702),
                 (m - 0.17, p.F + 1.27), (m + 0.09, p.F + 1.26), (w - 0.75, p.S + 1.02), (w - 0.74, p.S + 0.61)):
        k.front(x - 0.012, y - 0.004, x + 0.030, y + 0.015, z + 0.0006, "tape")


def joinery2(k, p):
    joinery(k, p, 2)


def awning_narrow(k, p):
    awning(k, p, 19)


def awning_wide(k, p):
    awning(k, p, 43)


def bistro(p=P()):
    k = Kit()
    for part in (opening, joinery, stallriser, door, step, display, prints, awning, sign):
        part(k, p)
    return k


# What goes to the game: each part with the shopfront it was judged in.
PARTS = {
    "opening": (opening, P()), "joinery": (joinery, P()), "joinery2": (joinery2, P(W=5.0)), "door": (door, P()), "step": (step, P()),
    "display": (display, P()), "awning-narrow": (awning_narrow, P(W=2.3)), "awning": (awning, P()), "awning-wide": (awning_wide, P(W=5.0)),
    "sign": (sign, P()),
}
