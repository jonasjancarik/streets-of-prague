"""The lettering and the flowers of the graves: the lowest quarter of the landscape sheet.

  uv run --with pillow --with numpy --with scipy python assets/street-ads/graves.py --pictures DIR [--preview FILE]

Cells of 512 px from y = 6144 of rust/assets/street-ads-b.webp. The first four hold sixteen
inscriptions, four to a cell and drawn 1.25 to 1: alpha is the distance to the letter's edge,
half being the edge, so that the shader cuts them sharp however near one stands. All names are
invented. The next four are the pictures of graves-prompts.json, drawn on flat blue and keyed
out as in plants.py. Then come the rule boards of boards.py; six cells are free. Run assets/street-props/compress.py afterwards.
"""
import argparse, json
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt
import boards

here = Path(__file__).resolve().parent
p = argparse.ArgumentParser()
p.add_argument("--pictures", required=True)
p.add_argument("--preview")
o = p.parse_args()
CELL, Q, K = 512, 254, 8
SERIF, BOLD, SANS, SLIM = "pala.ttf", "palab.ttf", "bahnschrift.ttf", "times.ttf"
CROSS = "+"
# Lines of (words, height as a share of the plate, font); "+" is a cross, "-" a rule.
STONES = [
    [("RODINA", .15, SERIF), ("NOVÁKOVA", .20, SERIF)],
    [(CROSS, .20, 0), ("RODINA", .12, SERIF), ("SVOBODOVA", .18, SERIF)],
    [("JOSEF DVOŘÁK", .13, BOLD), ("* 12. 3. 1908   † 4. 11. 1979", .075, SERIF), ("", .05, SERIF), ("MARIE DVOŘÁKOVÁ", .13, BOLD), ("* 7. 9. 1912   † 21. 1. 1994", .075, SERIF)],
    [("RODINA", .12, SANS), ("PROCHÁZKOVA", .17, SANS), ("-", .05, 0), ("Vzpomínáme", .11, SERIF)],
    [("Ing. KAREL KUČERA", .11, SANS), ("1931 – 2004", .10, SANS), ("", .06, SANS), ("ANNA KUČEROVÁ", .11, SANS), ("1935 – 2017", .10, SANS)],
    [("RODINA", .14, BOLD), ("HORÁKOVA", .21, BOLD), ("-", .05, 0)],
    [("FRANTIŠEK POKORNÝ", .10, SERIF), ("1899 – 1961", .085, SERIF), ("JARMILA POKORNÁ", .10, SERIF), ("1904 – 1988", .085, SERIF), ("JIŘÍ POKORNÝ", .10, SERIF), ("1929 – 2011", .085, SERIF)],
    [("RODINA", .12, SLIM), ("MARKOVA", .22, SLIM)],
    [(CROSS, .15, 0), ("ZDE ODPOČÍVÁ", .075, SERIF), ("VÁCLAV BENDA", .12, BOLD), ("obchodník", .075, SERIF), ("1851 – 1923", .085, SERIF), ("a choť ANTONIE", .085, SERIF), ("1859 – 1931", .085, SERIF)],
    [("JAN HÁJEK", .11, BOLD), ("řídící učitel v. v.", .075, SERIF), ("† 1909", .085, SERIF), ("-", .04, 0), ("KATEŘINA HÁJKOVÁ", .10, BOLD), ("† 1917", .085, SERIF), ("Odpočívejte v pokoji", .085, SERIF)],
    [("RODINA KRÁLOVA", .12, SERIF), ("-", .04, 0), ("BOHUMIL 1888 – 1952", .085, SERIF), ("EMILIE 1893 – 1969", .085, SERIF), ("ZDENĚK 1920 – 1945", .085, SERIF), ("VĚRA 1924 – 2008", .085, SERIF)],
    [("MUDr. OTAKAR ŘÍHA", .11, SERIF), ("1889 – 1958", .09, SERIF), ("LUDMILA ŘÍHOVÁ", .11, SERIF), ("1896 – 1974", .09, SERIF), ("", .04, SERIF), ("S láskou v srdci", .10, SERIF)],
    # Here lies / a man honest and upright / Jacob son of Isaac / died with a good name / the year
    # 5652 / may his soul be bound up in the bond of life.
    [("פ״נ", .15, SLIM), ("איש תם וישר", .11, SLIM), ("יעקב בן יצחק", .13, SLIM), ("נפטר בשם טוב", .11, SLIM), ("תרנ״ב", .11, SLIM), ("ת נ צ ב ה", .12, SLIM)],
    [("פ״נ", .15, SLIM), ("שרה בת אברהם", .13, SLIM), ("נפטרה בשם טוב", .11, SLIM), ("תר״מ", .11, SLIM), ("ת נ צ ב ה", .12, SLIM)],
    [("פ״נ", .13, SLIM), ("EMIL STEIN", .13, SERIF), ("1868 – 1931", .085, SERIF), ("HERMINA STEINOVÁ", .11, SERIF), ("1874 – 1937", .085, SERIF), ("ת נ צ ב ה", .11, SLIM)],
    [("פ״נ", .13, SLIM), ("RODINA", .10, SERIF), ("LÖWYOVA", .17, SERIF), ("-", .04, 0), ("ת נ צ ב ה", .11, SLIM)],
]


def inscription(lines):
    """Alpha of one plate: .5 on the edge of a letter, a full step 5 px to either side."""
    w, h = round(Q * K * 1.25), Q * K
    im = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(im)
    gap = 0.045
    y = (1 - sum(size + gap for _, size, _ in lines) + gap) / 2
    assert y > 0.02, (lines, y)
    for words, size, font in lines:
        mid, tall = w / 2, size * h
        if words == CROSS:
            t = tall * 0.075
            d.rectangle((mid - t, y * h, mid + t, y * h + tall), fill=255)
            d.rectangle((mid - tall * 0.30, y * h + tall * 0.24, mid + tall * 0.30, y * h + tall * 0.24 + 2 * t), fill=255)
        elif words == "-":
            d.polygon([(mid - w * .2, y * h + tall / 2), (mid, y * h + tall * .28), (mid + w * .2, y * h + tall / 2), (mid, y * h + tall * .72)], fill=255)
        elif words:
            if any("א" <= c <= "ת" for c in words):
                words = words[::-1]  # drawn from the left here
            f = ImageFont.truetype(font, round(tall * 1.32))
            if d.textlength(words, f) > w * 0.94:
                f = ImageFont.truetype(font, int(tall * 1.32 * w * 0.94 / d.textlength(words, f)))
            d.text((mid, y * h + tall), words, 255, f, anchor="ms")
        y += size + gap
    a = np.asarray(im.resize((Q * K, Q * K), Image.LANCZOS)) > 127
    away = distance_transform_edt(a) - distance_transform_edt(~a)
    s = np.clip(0.5 + away / K / 10, 0, 1)
    return s.reshape(Q, K, Q, K).mean((1, 3))


def cut(name):
    a = np.asarray(Image.open(Path(o.pictures) / f"{name}.png").convert("RGB")).astype("f4") / 255
    others = np.maximum(a[..., 0], a[..., 1])
    spill = a[..., 2] - others
    alpha = np.clip((1 - spill / np.percentile(spill, 95) - 0.12) / 0.70, 0, 1)
    a[..., 2] = np.minimum(a[..., 2], others)
    a = np.clip(a / np.maximum(alpha, 0.4)[..., None], 0, 1) * np.where(alpha > 0.4, 1, 0.8)[..., None]
    im = Image.fromarray((np.dstack([a, alpha]) * 255).astype("u1"), "RGBA")
    return im.crop(im.getchannel("A").point(lambda v: 255 * (v > 60)).getbbox())


low = np.zeros((4 * CELL, 4 * CELL, 4), "f4")
for i, lines in enumerate(STONES):
    x, y = i // 4 * CELL + 2 + i % 2 * Q, i % 4 // 2 * Q + 2
    low[y:y + Q, x:x + Q] = np.dstack([np.ones((Q, Q, 3), "f4"), inscription(lines)])
f = np.fft.fftfreq(CELL)[:, None] ** 2 + np.fft.rfftfreq(CELL)[None] ** 2
for i, name in enumerate(json.loads((here / "graves-prompts.json").read_text(encoding="utf8"))):
    im = np.asarray(cut(name)).astype("f4") / 255
    im[..., :3] *= im[..., 3:]
    im = np.dstack([np.asarray(Image.fromarray(im[..., c]).resize((508, 508), Image.LANCZOS)) for c in range(4)]).clip(0, 1)
    im[..., :3] /= np.maximum(im[..., 3:], 0.02)
    c = np.pad(im, ((2, 2), (2, 2), (0, 0))).clip(0, 1)
    # Colour runs out under the clear parts, or the small levels would mix in black.
    rgb, w = c[..., :3] * c[..., 3:], c[..., 3:]
    fill, seen = rgb.copy(), w.copy()
    for sigma in (2, 6, 20, 60):
        g = np.exp(-2 * (np.pi * sigma) ** 2 * f)[..., None]
        blur = lambda v: np.maximum(np.fft.irfft2(np.fft.rfft2(v, axes=(0, 1)) * g, axes=(0, 1)), 0).astype("f4")
        k = np.clip(1 - seen, 0, 1)
        fill, seen = fill + k * blur(rgb), seen + k * blur(w)
    c[..., :3] = np.where(w > 0.98, c[..., :3], fill / np.maximum(seen, 1e-4))
    low[CELL:2 * CELL, i * CELL:(i + 1) * CELL] = c
for i, draw in enumerate(boards.BOARDS):
    c = np.asarray(draw().resize((508, 508), Image.LANCZOS), "f4") / 255
    low[2 * CELL:3 * CELL, i * CELL:(i + 1) * CELL, :3] = np.pad(c, ((2, 2), (2, 2), (0, 0)), "edge")
    low[2 * CELL:3 * CELL, i * CELL:(i + 1) * CELL, 3] = 1
low = Image.fromarray((low.clip(0, 1) * 255).round().astype("u1"), "RGBA")
path = here.parents[1] / "rust/assets/street-ads-b.webp"
whole = Image.new("RGBA", (2048, 8192))
whole.paste(Image.open(path).convert("RGBA").crop((0, 0, 2048, 6144)), (0, 0))
whole.paste(low, (0, 6144))
new = path.with_suffix(".new")
whole.save(new, "WEBP", quality=90, alpha_quality=95, method=6, exact=True)
new.replace(path)
if o.preview:
    back = Image.new("RGBA", low.size, (70, 74, 78, 255))
    back.alpha_composite(low)
    back.convert("RGB").crop((0, 0, 2048, 1536)).save(o.preview, quality=88)
print(path.stat().st_size, "bytes")
