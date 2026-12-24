"""Letters for the enamel street and house number plates.

    uv run --with fonttools --with uharfbuzz --with skia-pathops python assets/plates/letters.py FONTS rust/assets/plate-letters-v1.json

FONTS holds three files from github.com/google/fonts, all under the SIL Open Font Licence 1.1:
SofiaSansExtraCondensed.ttf (the letters of the newer Prague plates), SairaExtraCondensed-Bold.ttf
(the squared, wide-set letters of the older ones) and ArchivoNarrow.ttf (their digits).
Only outlines of the characters a plate can carry are kept: 1000 units to a capital's height,
y up, curves cut into straight pieces no further than TOLERANCE from the curve.
"""
import json, sys, unicodedata
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.recordingPen import DecomposingRecordingPen
import uharfbuzz as hb, io

TOLERANCE = 5.
CAPS = "ABCDEFGHIJKLMNOPQRSTUVWXYZÁÄČĎÉĚËÍĹĽŇÓÔÖŘŠŤÚŮÜÝŽŔĆŃŚŹŁÀÈÇÂÊŐŰ"
OTHER = "0123456789 -.,'/&()+:"
SMALL = "abcdefghijklmnopqrstuvwxyzčě"
FACES = {
    "new": ("SofiaSansExtraCondensed.ttf", {"wght": 800}, CAPS + OTHER + SMALL),
    "old": ("SairaExtraCondensed-Bold.ttf", {}, CAPS + OTHER + SMALL),
    "digits": ("ArchivoNarrow.ttf", {"wght": 700}, "0123456789 /." + SMALL + CAPS[:26]),
}

def flat(pen, scale):
    def cut(points, make):
        # Halve until the middle of the curve is close to its chord.
        def go(a, b, pa, pb, depth):
            m = (a + b) / 2; pm = make(m)
            dx, dy = pb[0] - pa[0], pb[1] - pa[1]; n = (dx * dx + dy * dy) ** .5 or 1
            off = max(abs((p[0] - pa[0]) * dy - (p[1] - pa[1]) * dx) / n for p in (pm, make(a + (b - a) / 4), make(b - (b - a) / 4)))
            if depth and off > TOLERANCE: return go(a, m, pa, pm, depth - 1) + go(m, b, pm, pb, depth - 1)
            return [pb]
        return go(0., 1., make(0.), make(1.), 6)
    rings, ring = [], []
    s = lambda p: (p[0] * scale, p[1] * scale)
    for op, args in pen.value:
        if op == "moveTo": ring = [s(args[0])]
        elif op == "lineTo": ring.append(s(args[0]))
        elif op == "qCurveTo":
            pts = [s(p) for p in args]
            for i, c in enumerate(pts[:-1]):
                end = pts[-1] if i == len(pts) - 2 else ((c[0] + pts[i + 1][0]) / 2, (c[1] + pts[i + 1][1]) / 2)
                a = ring[-1]
                ring += cut(None, lambda t, a=a, c=c, e=end: tuple((1 - t) ** 2 * a[k] + 2 * t * (1 - t) * c[k] + t * t * e[k] for k in (0, 1)))
        elif op == "curveTo":
            a = ring[-1]; b, c, e = map(s, args)
            ring += cut(None, lambda t, a=a, b=b, c=c, e=e: tuple((1 - t) ** 3 * a[k] + 3 * t * (1 - t) ** 2 * b[k] + 3 * t * t * (1 - t) * c[k] + t ** 3 * e[k] for k in (0, 1)))
        elif op == "closePath":
            out = []
            for p in ring:
                q = [round(p[0]), round(p[1])]
                if not out or q != out[-1]: out.append(q)
            if len(out) > 1 and out[0] == out[-1]: out.pop()
            if len(out) >= 3: rings.append(out)
    return rings

def face(path, axes, chars):
    font = TTFont(path)
    if axes: font = instantiateVariableFont(font, {a.axisTag: axes.get(a.axisTag, a.defaultValue) for a in font["fvar"].axes}, overlap=3)
    raw = io.BytesIO(); font.save(raw)
    glyphs, names = font.getGlyphSet(), font.getBestCmap()
    from fontTools.pens.boundsPen import BoundsPen
    box = BoundsPen(glyphs); glyphs[names[ord("H")]].draw(box); scale = 1000. / box.bounds[3]
    chars = [c for c in dict.fromkeys(chars) if ord(c) in names]
    out = {}
    for c in chars:
        pen = DecomposingRecordingPen(glyphs); glyphs[names[ord(c)]].draw(pen)
        out[c] = {"w": round(glyphs[names[ord(c)]].width * scale), "c": flat(pen, scale)}
    shaped = hb.Font(hb.Face(raw.getvalue())); kern = {}
    def width(text):
        buf = hb.Buffer(); buf.add_str(text); buf.guess_segment_properties(); hb.shape(shaped, buf, {"liga": False, "calt": False})
        return sum(p.x_advance for p in buf.glyph_positions)
    one = {c: width(c) for c in chars}
    for a in chars:
        for b in chars:
            k = round((width(a + b) - one[a] - one[b]) * scale)
            if abs(k) >= 8: kern[a + b] = k
    return {"glyphs": out, "kern": kern}

folder, target = sys.argv[1:]
data = {name: face(f"{folder}/{file}", axes, chars) for name, (file, axes, chars) in FACES.items()}
with open(target, "w", encoding="utf8", newline="\n") as f: json.dump(data, f, ensure_ascii=False, separators=(",", ":"))
for name, d in data.items():
    n = [sum(len(r) for r in g["c"]) for g in d["glyphs"].values()]
    print(name, len(d["glyphs"]), "glyphs", sum(n), "points, most", max(n), len(d["kern"]), "pairs", "missing", [c for c in FACES[name][2] if c not in d["glyphs"]])
