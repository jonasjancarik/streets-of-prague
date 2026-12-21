"""Things on tables and shelves of a bistro: each function adds its props to a family."""
import math
import random

from kit import Mat, Shape, glass
from stuff import bottle, glaze, leaf, paper, plain, soil


def steamers(F):
    """Bamboo steamers."""
    def bamboo(name, colour, weight=1.0, stitched=False):
        m = Mat(name)
        c = m.coord()
        flat = m.xyz(m.coord(kind="UV"))
        # Fibres run round the hoop.
        round_ = m.node("CombineXYZ", {0: m.math("MULTIPLY", flat[0], 0.7 if not stitched else 0.05), 1: m.xyz(c)[2], 2: 0.0}).outputs[0]
        fibre = m.noise(1, 5, 0.65, coord=m.node("Mapping", {"Vector": round_, "Scale": (14, 900, 1)}).outputs[0])
        broad = m.noise(1, 3, coord=m.node("Mapping", {"Vector": round_, "Scale": (9, 60, 1)}).outputs[0])
        base = m.mix(m.math("ADD", m.math("MULTIPLY", fibre, 0.55), m.math("MULTIPLY", broad, 0.45)),
                     tuple(v * 0.45 for v in colour), tuple(min(1, v * 1.25) for v in colour))
        steam = m.ramp(m.math("ADD", m.xyz(c)[2], m.math("MULTIPLY", m.noise(24, 3, coord=c), 0.02)), (0.010, 0.0), (0.030, 1.0))
        base = m.mix(m.math("MULTIPLY", m.math("SUBTRACT", 1.0, steam), 0.5), base, tuple(v * 0.35 for v in colour))
        height = fibre
        if stitched:
            # Three pairs of cane stitches through the overlap.
            ties = m.math("GREATER_THAN", m.math("PINGPONG", m.math("SUBTRACT", m.math("PINGPONG", m.math("MULTIPLY", flat[0], 3), 0.5), 0.28), 0.12), 0.055)
            hole = m.math("GREATER_THAN", m.math("ABSOLUTE", m.math("SUBTRACT", flat[1], 0.5)), 0.40)
            tie = m.math("MULTIPLY", ties, m.math("SUBTRACT", 1.0, hole))
            base = m.mix(tie, base, (0.43, 0.26, 0.10))
            base = m.mix(m.math("MULTIPLY", m.math("MULTIPLY", ties, hole), 0.5), base, (0.05, 0.03, 0.012))
            height = m.math("ADD", fibre, m.math("MULTIPLY", tie, 6.0))
        base = m.mix(m.math("MULTIPLY", m.cavity(0.010), 0.45), base, tuple(v * 0.15 for v in colour))
        return m.finish(base, m.ramp(fibre, (0.3, 0.62), (0.7, 0.42)), normal=m.bump(height, 0.0003, 0.8, bevel=0.0012), weight=weight)


    STRAW = (0.60, 0.38, 0.165)
    hoop, tie = bamboo("bamboo", STRAW), bamboo("bamboo-tie", STRAW, 1.2, True)
    hoop_old = bamboo("bamboo-old", (0.47, 0.265, 0.10))


    def woven():
        m = Mat("bamboo-lid")
        p = m.picture("tex-bamboo-lid.webp")
        grey = m.grey(p)
        c = m.coord()
        p = m.tone(p, sat=0.86, val=0.80)
        p = m.mix(m.ramp(m.noise(22, 4, coord=c), (0.42, 0.0), (0.72, 0.55)), p, m.tone(p, val=0.5))
        p = m.mix(m.math("MULTIPLY", m.cavity(0.02), 0.7), p, m.tone(p, val=0.25))
        p = m.dusty(p, 0.42)
        return m.finish(p, m.ramp(grey, (0.2, 0.7), (0.7, 0.45)), normal=m.bump(grey, 0.0016, 0.9), weight=1.1)


    lid = woven()
    R, H = 0.108, 0.056


    def tier(mat, turn):
        s = Shape()
        n = 24
        r = R + 0.0035  # the two bands stand out from the wall
        s.lathe([(r, 0.0), (r, 0.014), (R, 0.0145)], n, mat, disc=False)
        with s.density(0.9):
            s.lathe([(R, 0.0145), (R, 0.0355)], n, mat)
        s.lathe([(R, 0.0355), (r, 0.036), (r, H), (R - 0.004, H)], n, mat, disc=False)
        for low, high, a in ((0.0008, 0.0132, turn), (0.0368, H - 0.0008, turn + 9)):
            s.label(R + 0.0035, low, high, 26, tie, 3, a, 0.0014)
        return s


    F.prop("tier-a", tier(hoop, -70), 35, 30)
    F.prop("tier-b", tier(hoop_old, -112), 35, 30)

    s = Shape()
    n = 24
    s.lathe([(R + 0.005, 0.0), (R + 0.005, 0.0245), (R + 0.003, 0.0262), (R - 0.004, 0.0262), (R - 0.005, 0.0235)], n, hoop, disc=False)
    s.lathe([(R - 0.005, 0.0235), (R * 0.72, 0.0278), (R * 0.36, 0.0312), (0, 0.0322)], n, lid, disc=True)
    s.label(R + 0.005, 0.001, 0.024, 26, tie, 3, -58, 0.0014)
    for a in (0, 1):  # a split-cane loop to lift it by
        with s.at(0, 0, 0.0305, rot=(0, 0, 38 + a * 9)):
            s.tube([(0.030 * math.cos(t), (a - 0.5) * 0.006, 0.015 * math.sin(t)) for t in (math.pi * k / 5 for k in range(6))], 0.0021, 4, hoop_old, caps=False)
    F.prop("steamer-lid", s, 35, 40)

def bowls(F):
    """Bowls and cups."""
    OUTSIDE = [(0.0348, 0.0), (0.0350, 0.0075), (0.0520, 0.0150), (0.0735, 0.0330), (0.0865, 0.0540), (0.0925, 0.0755)]
    INSIDE = [(0.0893, 0.0772), (0.0835, 0.0545), (0.0705, 0.0350), (0.0480, 0.0195), (0, 0.0150)]
    # In a stack only the bottom one shows its foot, only the top one its inside, and the
    # ones between just the band under the rim: the sides go to the rims instead.
    SHOWN = {"one": OUTSIDE, "top": OUTSIDE[3:], "mid": [(0.0820, 0.0460), OUTSIDE[-1]], "bottom": OUTSIDE[:4] + OUTSIDE[-1:]}

    def bowl(mat, k=1.0, tall=1.0, n=32, part="top", inside=None):
        def fit(points):
            return [(r * k, z * k * tall) for r, z in points]
        out, inner, whole = fit(SHOWN[part]), fit(INSIDE), fit(OUTSIDE)
        total = sum(math.dist(a, b) for a, b in zip(whole, whole[1:]))
        seen = sum(math.dist(a, b) for a, b in zip(out, out[1:]))
        s = Shape()
        s.lathe(out, n, mat, disc=False)
        # The same picture falls on it whether or not the foot is there.
        s.art = [[(u, 1 - (1 - v) * seen / total) for u, v in f] for f in s.art]
        (r, z), (ri, zi) = out[-1], inner[0]
        lip = [(r, z), (r - 0.0008, z + 0.0018), (ri, zi), inner[1]] if part in ("top", "one") else [(r, z), (ri, zi), inner[2]]
        s.lathe(lip, n, inside or mat, disc=False)
        if part in ("top", "one"):
            s.lathe(inner[1:], n, inside or mat, disc=True)
        return s

    # A slight wobble from the wheel is in the glaze relief; each copy is turned and tinted.
    wave = glaze("glaze-wave", (0.71, 0.72, 0.70), rim=(0.56, 0.55, 0.50), rough=0.11, clay=(0.62, 0.55, 0.46), foot=0.002, band="tex-seigaiha.webp", weight=1.5)
    white = glaze("glaze-white", (0.71, 0.72, 0.70), rim=(0.56, 0.55, 0.50), rough=0.11, crackle=True)
    tenmoku = glaze("glaze-tenmoku", (0.022, 0.012, 0.008), rim=(0.30, 0.115, 0.03), streak=0.4, rough=0.13, clay=(0.33, 0.20, 0.12), foot=0.010, weight=1.2)
    celadon = glaze("glaze-celadon", (0.33, 0.43, 0.34), rim=(0.52, 0.52, 0.42), rough=0.12, clay=(0.40, 0.25, 0.16), foot=0.003, crackle=True, speck=(0.12, 0.09, 0.05), weight=1.2)
    for part, far in (("bottom", 24), ("mid", 12), ("top", 30), ("one", 40)):
        F.prop(f"bowl-wave-{part}", bowl(wave, part=part, inside=white), 50, far)
        F.prop(f"bowl-tenmoku-{part}", bowl(tenmoku, part=part), 50, far)
        F.prop(f"bowl-celadon-{part}", bowl(celadon, 0.66, 1.05, 22, part), 50, far * 0.6)

    stone = glaze("glaze-stone", (0.50, 0.45, 0.37), rim=(0.32, 0.19, 0.10), speck=(0.10, 0.06, 0.035), rough=0.42, foot=0.008)
    s = Shape()
    s.lathe([(0.029, 0), (0.0335, 0.012), (0.0350, 0.045), (0.0342, 0.088)], 16, stone)
    s.lathe([(0.0342, 0.088), (0.0332, 0.0895), (0.0312, 0.0885), (0.0300, 0.008), (0, 0.007)], 16, stone, disc=False)
    F.prop("cup", s, 50, 20)

    chop = {}
    for key, colour, tip in (("dark", (0.045, 0.016, 0.010), (0.30, 0.02, 0.012)), ("pale", (0.55, 0.36, 0.17), (0.40, 0.24, 0.10))):
        m = Mat(f"chopstick-{key}")
        v = m.xyz()[2]
        band = m.math("GREATER_THAN", v, 0.172)
        grain = m.noise(1, 4, coord=m.coord(scale=(500, 500, 12)))
        base = m.mix(band, m.mix(grain, tuple(c * 0.6 for c in colour), colour), tip)
        chop[key] = m.finish(base, 0.32 if key == "dark" else 0.55, normal=m.bump(grain, 0.0002, 0.5, bevel=0.0008), weight=0.8)
        s = Shape()
        s.tube([(0, 0, 0), (0, 0, 0.225)], [0.0019, 0.0041], 4, chop[key])
        F.prop(f"chopstick-{key}", s, 30, 0)

def sauces(F):
    """Bottles."""
    brown = plain("glass-soy", (0.020, 0.007, 0.004), 0.07, weight=0.7, grain=0.0003, scale=30)
    red_cap = plain("cap-red", (0.42, 0.018, 0.012), 0.34, weight=0.9)
    s = Shape()
    body = [(0.0300, 0.0), (0.0325, 0.004), (0.0325, 0.128), (0.0295, 0.147), (0.0190, 0.172), (0.0135, 0.188), (0.0132, 0.206)]
    bottle(s, body, 14, brown, (0.0158, 0.203, 0.226), red_cap)
    s.label(0.0325, 0.030, 0.092, 170, paper("paper-soy", "label-soy.webp"), body=14)
    F.prop("bottle-soy", s, 42, 20)

    chilli = plain("sauce-chilli", (0.40, 0.022, 0.008), 0.20, vary=0.35, scale=160, weight=0.7)
    green_cap = plain("cap-green", (0.035, 0.22, 0.055), 0.38, weight=0.9)
    s = Shape()
    bottle(s, [(0.0290, 0.0), (0.0315, 0.004), (0.0313, 0.122), (0.0280, 0.141), (0.0160, 0.152)], 14, chilli)
    s.lathe([(0.0195, 0.150), (0.0195, 0.167), (0.0085, 0.171), (0.0045, 0.199), (0, 0.2)], 10, green_cap, disc=False)
    s.label(0.0314, 0.028, 0.100, 190, paper("paper-chilli", "label-chilli.webp", 0.35), body=14)
    # A drip that ran down from the nozzle and dried.
    ran = plain("drip", (0.30, 0.012, 0.005), 0.16, weight=0.8)
    s.tube([(0.004, -0.0025, 0.197), (0.0072, -0.0045, 0.176), (0.0150, -0.0095, 0.1688), (0.0172, -0.0102, 0.158), (0.0155, -0.0095, 0.1515), (0.0235, -0.0150, 0.1440)],
           [0.0006, 0.0011, 0.0013, 0.0012, 0.0013, 0.0021], 4, ran, caps=False)
    F.prop("bottle-chilli", s, 42, 22)

    vinegar = plain("vinegar", (0.70, 0.36, 0.035), 0.08, vary=0.1, scale=20, weight=0.6)
    clear = glass("clear", (0.30, 0.36, 0.34), 0.10)
    black_cap = plain("cap-black", (0.018, 0.018, 0.020), 0.36, weight=0.9)
    tall = [(0.0262, 0.0), (0.0282, 0.004), (0.0282, 0.150), (0.0255, 0.172), (0.0145, 0.202), (0.0125, 0.240)]
    fish = plain("fish-sauce", (0.52, 0.17, 0.025), 0.08, vary=0.1, scale=20, weight=0.6)
    for name, liquid, level, picture, cap in (("vinegar", vinegar, 0.086, "label-vinegar.webp", black_cap), ("fish", fish, 0.133, "label-fish.webp", red_cap)):
        s = Shape()
        s.lathe([(0.0240, 0.003), (0.0260, 0.006), (0.0260, level), (0, level)], 12, liquid, disc=False)
        bottle(s, tall, 12, clear, (0.0148, 0.236, 0.258), cap)
        s.label(0.0282, 0.045, 0.105, 165, paper(f"paper-{name}", picture), body=12, proud=0.0005)
        F.prop(f"bottle-{name}", s, 42, 24)

def snake_plant(F):
    """Snake plant in a pot."""
    m = Mat("snake-leaf")
    p = m.picture("tex-snakeplant.webp", m.coord(kind="UV", scale=(1, 0.8, 1)))
    g = m.grey(p)
    v = m.xyz(m.coord(kind="UV"))[1]
    p = m.tone(p, sat=0.85, val=0.80)
    p = m.mix(m.ramp(v, (0.0, 0.85), (0.16, 0.0)), p, (0.10, 0.13, 0.045))
    p = m.mix(m.ramp(v, (0.955, 0.0), (0.99, 0.9)), p, (0.20, 0.12, 0.05))
    p = m.mix(m.math("MULTIPLY", m.ramp(m.noise(30, 5, 0.65), (0.35, 0.15), (0.7, 0.5)), m.ramp(v, (0.3, 0.2), (0.75, 1.0))), p, (0.30, 0.31, 0.27))  # dust
    ribs = m.noise(1, 3, coord=m.coord(kind="UV", scale=(55, 5, 1)))
    blade = m.finish(p, m.ramp(m.noise(18, 3), (0.3, 0.30), (0.7, 0.48)), normal=m.bump(m.math("ADD", ribs, m.math("MULTIPLY", g, 0.4)), 0.0006, 0.6), weight=1.0, occlusion=0.03)
    for i, (length, width, bend, twist) in enumerate(((0.56, 0.058, 0.10, 0.7), (0.46, 0.062, 0.18, -0.5), (0.31, 0.050, 0.26, 0.5))):
        F.prop(f"leaf-{i}", leaf(Shape(), length, width, blade, bend, twist, seed=i + 3, steps=7 - i), 60, 8)

    earth = soil()
    pot = glaze("glaze-pot", (0.055, 0.075, 0.085), rim=(0.20, 0.17, 0.13), speck=(0.24, 0.24, 0.22), rough=0.34, clay=(0.36, 0.22, 0.14), foot=0.013, streak=0.25)
    s = Shape()
    s.lathe([(0.0575, 0), (0.0720, 0.064), (0.0835, 0.136), (0.0862, 0.1378), (0.0872, 0.1515)], 22, pot)
    s.lathe([(0.0872, 0.1515), (0.0810, 0.1525), (0.0785, 0.132)], 22, pot, disc=False)
    s.lathe([(0.0787, 0.1345), (0.045, 0.1395), (0, 0.1395)], 14, earth, disc=True)
    s.lathe([(0.0890, 0.0), (0.0980, 0.0120), (0.0950, 0.0132), (0.0890, 0.0040), (0.057, 0.0035)], 22, pot, disc=False)
    F.prop("pot", s, 45, 40)


def crumpled_napkin(F):
    """A paper napkin that has been used."""
    tissue = plain("tissue", (0.78, 0.77, 0.74), 0.95, vary=0.05, grain=0.0022, scale=34, weight=0.6, dirt=0.7)
    crumple = random.Random(8)
    bumps = [[crumple.uniform(0.15, 1) for _ in range(9)] for _ in range(8)]

    def crumpled(u, v):
        i, j = round(u * 8), round(v * 7)
        rise = bumps[j][i] * math.sin(min(max(u, 0.05), 0.95) * math.pi) ** 0.6 * math.sin(min(max(v, 0.05), 0.95) * math.pi) ** 0.6
        pull = 1 - 0.32 * abs(v - 0.5) - 0.25 * bumps[j][(i + 4) % 9]
        return (u - 0.5) * 0.105 * pull + 0.007 * bumps[j][i], (v - 0.5) * 0.085 * pull + 0.012 * bumps[j][(i + 3) % 9], 0.002 + 0.036 * rise

    s = Shape()
    s.grid(crumpled, 8, 7, tissue, (0.12, 0.1))
    F.prop("crumpled-napkin", s, 50, 12)
