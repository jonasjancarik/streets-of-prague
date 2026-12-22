"""Materials and small parts that several shop-goods families share."""
import math
import random

import bpy
import numpy as np

from kit import ART, Mat, Shape

TURN = {"x": (0, 0, 0), "y": (0, 0, -90), "z": (0, 90, 0)}


def wood(name, picture="tex-wood-oak.webp", span=0.45, grain="x", shift=(0, 0, 0), sat=1.0, val=1.0,
         rough=(0.38, 0.62), wear=0.25, bevel=0.0015, weight=1.0, grime=0.5, hue=0.5, splash=0.0):
    m = Mat(name)
    turned = m.coord(turn=TURN[grain], at=shift)
    c = m.node("Mapping", {"Vector": turned, "Scale": (1 / span, 1.5 / span, 1.5 / span)}).outputs[0]
    p = m.picture(picture, c, box=True)
    grey = m.grey(p)
    p = m.tone(p, hue, sat, val)
    # Handled edges go paler, corners and undersides gather dirt.
    p = m.mix(m.math("MULTIPLY", m.edge(bevel * 1.6, 5), wear), p, m.tone(p, sat=0.8, val=1.7))
    p = m.mix(m.math("MULTIPLY", m.cavity(0.012), grime), p, m.tone(p, val=0.35))
    blot = m.noise(9, 3)
    p = m.mix(0.25, p, m.ramp(blot, (0.3, 0.55), (0.7, 1.0)), "MULTIPLY")
    if splash:
        p = m.splash(p, splash)
    r = m.ramp(m.math("ADD", m.math("MULTIPLY", grey, 0.5), m.math("MULTIPLY", blot, 0.5)), (0.2, rough[1]), (0.7, rough[0]))
    return m.finish(p, r, normal=m.bump(grey, 0.0007, 0.6, bevel=bevel), weight=weight)


def mean(image):
    """Average colour of a picture, linear."""
    if "mean" not in image:
        px = np.empty(len(image.pixels), np.float32)
        image.pixels.foreach_get(px)
        px = px.reshape(-1, 4)[::7, :3]
        image["mean"] = np.where(px <= 0.04045, px / 12.92, ((px + 0.055) / 1.055) ** 2.4).mean(0).tolist()
    return list(image["mean"])


def surface(name, picture, colour, span, rough=(0.35, 0.6), metal=0.0, relief=0.0004, grain="x", shift=(0, 0, 0), contrast=1.0,
            bevel=0.0015, weight=1.0, worn=None, wear=0.6, rub=0.0, dirt=0.6, splash=0.0, dust=0.0, boards=None, chips=0.0, more=None):
    """A real substance: a flat picture of it at true size (span metres wide), brought to `colour`.

    Relief and roughness come from the same picture, so scratches, pores and chips answer the light.
    worn: what shows where edges are knocked; rub: how much hands and shoes polish the open faces.
    boards: (axis, pitch, offset), each board then has its own piece of the picture and its own tone.
    chips: for painted things, how much of the bare wood or primer in the picture to keep in its own colour.
    more(m, base, rough): anything particular to this object, before edges and dirt.
    """
    m = Mat(name)
    turned = m.coord(turn=TURN[grain], at=shift)
    tone = 1.0
    if boards:
        axis, pitch, offset = boards
        i = m.math("FLOOR", m.math("DIVIDE", m.math("ADD", m.xyz()["XYZ".index(axis)], offset), pitch))
        jump = m.node("TexWhiteNoise", {"W": i}, noise_dimensions="1D")
        turned = m.node("VectorMath", {0: turned, 1: jump.outputs["Color"]}, operation="ADD").outputs[0]
        tone = m.math("ADD", 0.80, m.math("MULTIPLY", jump.outputs["Value"], 0.38))
    image = bpy.data.images.load(str(ART / picture), check_existing=True)
    aspect = image.size[0] / image.size[1]
    c = m.node("Mapping", {"Vector": turned, "Scale": (1 / span, aspect / span, aspect / span)}).outputs[0]
    p = m.picture(picture, c, box=True)
    average = mean(image)
    gain = [v / max(a, 0.004) for v, a in zip(colour, average)]
    luma = 0.2126 * average[0] + 0.7152 * average[1] + 0.0722 * average[2]
    detail = m.math("DIVIDE", m.grey(p), 2 * luma, clamp=True)  # 0.5 is the ordinary surface
    base = m.node("VectorMath", {0: p, 1: gain}, operation="MULTIPLY").outputs[0]
    if chips:  # the paint takes the wanted colour, what lies bare under it keeps its own
        red, green, blue = m.node("SeparateColor", {"Color": p}).outputs[:3]
        bare = m.math("MULTIPLY", m.math("SUBTRACT", red, m.math("MULTIPLY", green, 0.75)), 14, clamp=True)
        some = m.ramp(m.noise(7, 3, 0.6), (0.44, 0.0), (0.58, 1.0))
        paint = m.mix(1.0, colour, m.ramp(detail, (0.0, 0.0), (0.5, 0.5), (1.0, 1.0)), "MULTIPLY")
        paint = m.node("VectorMath", {0: paint, "Scale": 2.0}, operation="SCALE").outputs[0]
        base = m.mix(m.math("MULTIPLY", m.math("MULTIPLY", bare, some), chips), paint, p)
    base = m.mix(1 - contrast, base, colour) if contrast < 1 else base
    # Slow change over the whole thing, as age and sun leave it.
    slow = m.noise(5, 4, 0.6)
    base = m.mix(1.0, base, m.math("MULTIPLY", tone, m.ramp(slow, (0.3, 0.80), (0.7, 1.0))), "MULTIPLY")
    r = m.math("ADD", m.ramp(slow, (0.3, rough[0]), (0.7, rough[1])),
               m.math("MULTIPLY", m.math("ABSOLUTE", m.math("SUBTRACT", detail, 0.5)), 0.7), clamp=True)
    if rub:
        polish = m.math("MULTIPLY", m.ramp(m.noise(8, 3), (0.48, 0.0), (0.66, 1.0)), rub)
        base = m.mix(polish, base, worn or tuple(min(1, v * 1.5) for v in colour))
        r = m.math("SUBTRACT", r, m.math("MULTIPLY", polish, 0.12))
    if more:
        base, r = more(m, base, r)
    if worn:
        knocked = m.math("MULTIPLY", m.edge(bevel * 1.7, 6), m.ramp(m.noise(70, 4, 0.65), (0.40, 0.0), (0.56, 1.0)))
        base = m.mix(m.math("MULTIPLY", knocked, wear), base, worn)
        r = m.math("ADD", r, m.math("MULTIPLY", knocked, 0.2), clamp=True)
    base = m.mix(m.math("MULTIPLY", m.cavity(0.012), dirt), base, tuple(v * 0.25 for v in colour))
    if dust:
        base = m.dusty(base, dust)
    if splash:
        base = m.splash(base, splash)
    return m.finish(base, r, metal, normal=m.bump(detail, relief * 2, 0.8, bevel=bevel), weight=weight)


def drink(name, colour, deep, rough=0.06, bubbles=0.0, weight=0.8):
    """A drink seen through its glass: darker where it is deep, paler at the skin, with bubbles."""
    m = Mat(name)
    v = m.xyz(m.coord(kind="UV"))[1]
    base = m.mix(m.ramp(v, (0.0, 0.0), (0.85, 0.75), (1.0, 1.0)), deep, colour)
    base = m.mix(0.35, base, m.ramp(m.noise(28, 4, 0.6), (0.3, 0.55), (0.7, 1.0)), "MULTIPLY")
    if bubbles:
        dots = m.ramp(m.cells(420), (0.10, 1.0), (0.24, 0.0))
        lanes = m.ramp(m.noise(1, 2, coord=m.coord(scale=(110, 110, 6))), (0.48, 0.0), (0.62, 1.0))
        base = m.mix(m.math("MULTIPLY", m.math("MULTIPLY", dots, lanes), bubbles), base, tuple(min(1, c * 1.5 + 0.18) for c in colour))
    return m.finish(base, rough, weight=weight, occlusion=0.01)


def glaze(name, colour, rim=None, speck=None, rough=0.16, clay=(0.42, 0.30, 0.20), foot=0.0, streak=0.0, crackle=False, weight=1.0,
          band=None):
    """Glazed stoneware. rim: colour where glaze runs thin on edges. foot: height left as bare clay."""
    m = Mat(name)
    c = m.coord()
    tone = m.noise(14, 4, coord=c)
    base = m.mix(m.ramp(tone, (0.3, 0.0), (0.75, 1.0)), tuple(v * 0.82 for v in colour), tuple(min(1, v * 1.12) for v in colour))
    if streak:
        fur = m.noise(1, 5, 0.7, coord=m.coord(scale=(260, 260, 14)))
        base = m.mix(m.math("MULTIPLY", m.ramp(fur, (0.45, 0.0), (0.7, 1.0)), streak), base, rim or colour)
    if speck:
        dots = m.ramp(m.cells(190, c), (0.10, 1.0), (0.22, 0.0))
        some = m.ramp(m.noise(160, 1, coord=c), (0.55, 0.0), (0.62, 1.0))
        base = m.mix(m.math("MULTIPLY", dots, some), base, speck)
    if band:
        uv = m.coord(kind="UV", scale=(3, 2.1, 1), at=(0, -1.04, 0))
        v = m.xyz(m.coord(kind="UV"))[1]
        mask = m.math("MULTIPLY", m.math("GREATER_THAN", v, 0.505), m.math("LESS_THAN", v, 0.955))
        base = m.mix(mask, base, m.mix(1.0, m.picture(band, uv), (0.95, 0.94, 0.90), "MULTIPLY"))
    if rim:
        base = m.mix(m.edge(0.0022, 5), base, rim)
    if crackle:
        lines = m.ramp(m.cells(120, c, "DISTANCE_TO_EDGE"), (0.0, 1.0), (0.035, 0.0))
        base = m.mix(m.math("MULTIPLY", lines, 0.35), base, tuple(v * 0.45 for v in colour))
    base = m.mix(m.math("MULTIPLY", m.cavity(0.015), 0.5), base, tuple(v * 0.35 for v in colour))
    r = m.ramp(m.noise(40, 3, coord=c), (0.3, rough * 0.8), (0.8, rough * 1.5))
    height = m.math("ADD", m.math("MULTIPLY", m.noise(38, 2, coord=c), 0.6), m.math("MULTIPLY", m.noise(300, 2, coord=c), 0.05))
    if foot:
        bare = m.math("LESS_THAN", m.math("ADD", m.xyz(c)[2], m.math("MULTIPLY", m.noise(60, 2, coord=c), 0.003)), foot)
        base = m.mix(bare, base, m.mix(m.noise(220, 3, coord=c), tuple(v * 0.7 for v in clay), clay))
        r = m.math("MAXIMUM", r, m.math("MULTIPLY", bare, 0.85))
    return m.finish(base, r, normal=m.bump(height, 0.0009, 0.5, bevel=0.0008), weight=weight, occlusion=0.07)


def paper(name, picture, rough=0.55, weight=2.0, tone=(1, 0.93), relief=0.00015):
    m = Mat(name)
    c = m.coord()
    p = m.tone(m.picture(picture), sat=tone[0], val=tone[1])
    p = m.mix(m.math("MULTIPLY", m.edge(0.0006, 3), 0.25), p, (0.85, 0.82, 0.74))
    fibre = m.noise(700, 3, coord=c)
    p = m.mix(0.12, p, m.ramp(fibre, (0.2, 0.6), (0.8, 1.0)), "MULTIPLY")
    return m.finish(p, m.ramp(m.noise(60, 2, coord=c), (0.3, rough - 0.08), (0.7, rough + 0.08)),
                    normal=m.bump(m.math("ADD", m.math("MULTIPLY", fibre, 0.3), m.noise(45, 2, coord=c)), relief, 0.5), weight=weight)


def plain(name, colour, rough=0.4, metal=0.0, vary=0.12, bevel=0.0008, weight=0.7, grain=0.0002, scale=120, dirt=0.4, worn=None, splash=0.0):
    """Plastic, paint, enamel or metal: one colour with a little life in it."""
    m = Mat(name)
    c = m.coord()
    n = m.noise(scale * 0.25, 4, coord=c)
    base = m.mix(m.ramp(n, (0.3, 0.0), (0.7, 1.0)), tuple(v * (1 - vary) for v in colour), tuple(min(1, v * (1 + vary)) for v in colour))
    if worn:
        base = m.mix(m.math("MULTIPLY", m.edge(bevel * 1.5, 6), m.ramp(m.noise(90, 3, coord=c), (0.35, 0.0), (0.6, 1.0))), base, worn)
    base = m.mix(m.math("MULTIPLY", m.cavity(0.01), dirt), base, tuple(v * 0.3 for v in colour))
    if splash:
        base = m.splash(base, splash)
    r = m.ramp(m.noise(scale * 0.4, 4, coord=c), (0.3, rough * 0.82), (0.75, min(1, rough * 1.2)))
    return m.finish(base, r, metal, normal=m.bump(m.noise(scale * 3, 3, coord=c), grain, 0.5, bevel=bevel), weight=weight)


def cloth(name, colour, dark=None, threads=900, rough=0.92, weight=1.0, crease=0.0012, stripe=None):
    m = Mat(name)
    c = m.coord(kind="Object")
    x, y = m.wave(threads / 6.283, m.coord(), 0.6, "X"), m.wave(threads / 6.283, m.coord(), 0.6, "Y")
    weave = m.math("MULTIPLY", m.math("ADD", x, y), 0.5)
    slub = m.noise(1, 3, coord=m.coord(scale=(40, 700, 40)))
    base = m.mix(m.math("ADD", m.math("MULTIPLY", weave, 0.5), m.math("MULTIPLY", slub, 0.5), clamp=True),
                 dark or tuple(v * 0.6 for v in colour), colour)
    if stripe:
        base = m.mix(stripe[0](m), base, m.mix(weave, tuple(v * 0.7 for v in stripe[1]), stripe[1]))
    base = m.mix(m.math("MULTIPLY", m.cavity(0.02), 0.4), base, tuple(v * 0.3 for v in colour))
    folds = m.noise(14, 4, 0.55, coord=c)
    under = m.bump(folds, crease * 6, 0.35)
    return m.finish(base, rough, normal=m.bump(weave, 0.00025, 0.6, under=under), weight=weight)


def soil():
    m = Mat("soil")
    c = m.coord()
    lumps = m.math("ADD", m.cells(130, c), m.math("MULTIPLY", m.noise(260, 5, 0.7, coord=c), 0.8))
    base = m.ramp(lumps, (0.25, (0.012, 0.008, 0.005)), (0.7, (0.05, 0.033, 0.022)), (1.15, (0.11, 0.085, 0.06)))
    return m.finish(base, 0.95, normal=m.bump(lumps, 0.005, 1.0), weight=0.6)


def leaf(s, length, width, mat, bend=0.12, twist=0.4, wave=0.006, cup=0.16, steps=7, seed=0, base=0.62, point=2.6):
    """A thick strap leaf standing on the origin, with a front and a back."""
    r = random.Random(seed)
    phase, side = r.random() * 6.3, r.choice((-1, 1))

    def at(back):
        def fn(u, v):
            t = v ** 0.9
            w = width * (base + (1 - base) * math.sin(min(1, t * 1.6) * math.pi / 2)) * (1 - t ** point * 0.985)
            x = (u - 0.5) * w
            y = -cup * width * (1 - (2 * u - 1) ** 2) * (1 - t * 0.5) * side
            thick = 0.0032 * (1 - (2 * u - 1) ** 2) * (1 - 0.8 * t)
            y += thick if back else -thick
            a = twist * t * side
            x, y = x * math.cos(a) - y * math.sin(a), x * math.sin(a) + y * math.cos(a)
            y += bend * length * t * t + wave * math.sin(t * 9 + phase + u * 2)
            return x + wave * math.sin(t * 7 + phase), y, length * t
        return fn
    s.grid(at(False), 2, steps, mat, (width, length))
    with s.density(0.6):
        s.grid(at(True), 2, steps, mat, (width, length), flip=True)
    return s


def bottle(s, profile, segs, mat, cap=None, capmat=None):
    """profile from the foot up to the lip; cap: (radius, low, high)."""
    s.lathe(profile, segs, mat)
    if cap:
        r, low, high = cap
        n = max(8, segs - 3)
        s.lathe([(r, low), (r, high - 0.0012), (r - 0.0012, high)], n, capmat, disc=False)
        with s.density(0.8):
            s.lathe([(r - 0.0012, high), (0, high + 0.0003)], n, capmat)
    return s
