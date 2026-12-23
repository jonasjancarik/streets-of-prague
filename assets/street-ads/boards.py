"""The rule boards of playgrounds and outdoor gyms, for graves.py's quarter of the sheet.

Each is drawn 652 by 872 mm at 2 px a millimetre and squeezed into a cell of 508 px. The words
are written for the game; no operator is named.
"""
from PIL import Image, ImageDraw, ImageFont

W, H = 1304, 1744
font = lambda size, bold=False: ImageFont.truetype("C:/Windows/Fonts/" + ("arialbd.ttf" if bold else "arial.ttf"), size)
PAPER, INK, GREEN, BLUE, RED = (236, 236, 228), (34, 38, 40), (34, 104, 72), (30, 78, 128), (178, 36, 30)


def wrapped(d, words, x, y, wide, f, fill=INK, step=1.18):
    line = ""
    for w in [*words.split(), None]:
        if w is None or d.textlength(f"{line} {w}".strip(), font=f) > wide:
            d.text((x, y), line, font=f, fill=fill)
            y, line = y + round(f.size * step), w or ""
        else:
            line = f"{line} {w}".strip()
    return y


def sign(d, x, y, r, draw, barred):
    d.ellipse((x - r, y - r, x + r, y + r), fill=(250, 250, 246), outline=RED if barred else BLUE, width=14)
    draw(x, y, r / 100)
    if barred:
        k = r * 0.68
        d.line((x - k, y - k, x + k, y + k), fill=RED, width=13)


def head(d, title, under, colour):
    d.rectangle((0, 0, W, 250), fill=colour)
    size = 118
    while d.textlength(title, font=font(size, True)) > W - 110:
        size -= 2
    d.text((W / 2, 98), title, font=font(size, True), fill=PAPER, anchor="mm")
    d.text((W / 2, 196), under, font=font(60), fill=PAPER, anchor="mm")


def foot(d, colour):
    d.rectangle((0, H - 170, W, H), fill=colour)
    for k, (n, who) in enumerate((("112", "tísňové volání"), ("155", "záchranná služba"), ("150", "hasiči"), ("158", "policie"))):
        x = W * (k + 0.5) / 4
        d.text((x, H - 112), n, font=font(74, True), fill=PAPER, anchor="mm")
        d.text((x, H - 46), who, font=font(33), fill=PAPER, anchor="mm")


def playground():
    im = Image.new("RGB", (W, H), PAPER)
    d = ImageDraw.Draw(im)
    head(d, "DĚTSKÉ HŘIŠTĚ", "Návštěvní řád", GREEN)
    y = 300
    for k, words in enumerate((
        "Hřiště je určeno dětem od 3 do 14 let. Děti do 6 let sem smějí jen v doprovodu dospělého.",
        "Otevřeno denně od 8 do 20 hodin, v zimě do setmění.",
        "Prvky používejte jen k tomu, k čemu jsou určeny. Za mokra a námrazy kloužou.",
        "Před hrou si odložte šály, klíče a cyklistickou přilbu.",
        "Neodhazujte odpadky a po hře přikryjte pískoviště.",
        "Závadu nebo poškození prosím ohlaste úřadu městské části.",
    )):
        d.text((70, y), f"{k + 1}.", font=font(56, True), fill=GREEN)
        y = wrapped(d, words, 150, y, W - 210, font(54)) + 26

    def dog(x, y, k):
        d.rounded_rectangle((x - 48 * k, y - 18 * k, x + 28 * k, y + 14 * k), 12 * k, fill=INK)
        for q in (-42, -26, 8, 22):
            d.rectangle((x + q * k - 5 * k, y + 5 * k, x + q * k + 5 * k, y + 48 * k), fill=INK)
        d.polygon([(x + v * k, y + w * k) for v, w in ((12, -14), (26, -48), (44, -44), (62, -28), (58, -18), (36, -14), (30, 4))], fill=INK)
        d.line((x - 46 * k, y - 12 * k, x - 64 * k, y - 38 * k), fill=INK, width=round(9 * k))

    def smoke(x, y, k):
        d.rectangle((x - 55 * k, y + 5 * k, x + 28 * k, y + 21 * k), fill=INK)
        d.rectangle((x + 34 * k, y + 5 * k, x + 50 * k, y + 21 * k), fill=(200, 110, 40))
        d.arc((x + 18 * k, y - 45 * k, x + 58 * k, y - 3 * k), 40, 250, fill=INK, width=round(8 * k))

    def bike(x, y, k):
        for q in (-34, 34):
            d.ellipse((x + (q - 24) * k, y - 4 * k, x + (q + 24) * k, y + 44 * k), outline=INK, width=round(7 * k))
        d.line([(x + v * k, y + w * k) for v, w in ((-34, 20), (-14, -20), (22, -20), (0, 20), (-34, 20))], fill=INK, width=round(7 * k))
        d.line([(x + v * k, y + w * k) for v, w in ((0, 20), (-18, -34))] , fill=INK, width=round(7 * k))
        d.line([(x + v * k, y + w * k) for v, w in ((34, 20), (18, -40), (36, -42))], fill=INK, width=round(7 * k))

    def drink(x, y, k):
        d.rounded_rectangle((x - 17 * k, y - 18 * k, x + 17 * k, y + 52 * k), 6 * k, fill=INK)
        d.rectangle((x - 7 * k, y - 56 * k, x + 7 * k, y - 14 * k), fill=INK)

    for k, draw in enumerate((dog, smoke, drink, bike)):
        sign(d, W * (k + 0.5) / 4, H - 320, 118, draw, True)
    foot(d, GREEN)
    return im


def gym():
    im = Image.new("RGB", (W, H), PAPER)
    d = ImageDraw.Draw(im)
    head(d, "VENKOVNÍ POSILOVNA", "Cvičíte na vlastní nebezpečí", BLUE)

    def figure(x, y, joints, extra):
        for a, b in extra:
            d.line([(x + a[0], y + a[1]), (x + b[0], y + b[1])], fill=(120, 126, 128), width=16)
        for path in joints["limbs"]:
            d.line([(x + a, y + b) for a, b in path], fill=BLUE, width=26, joint="curve")
            for a, b in path:
                d.ellipse((x + a - 13, y + b - 13, x + a + 13, y + b + 13), fill=BLUE)
        a, b = joints["head"]
        d.ellipse((x + a - 32, y + b - 32, x + a + 32, y + b + 32), fill=BLUE)
    y = 300
    for title, words, joints, extra in (
        ("Shyby a visy", "Uchopte hrazdu na šířku ramen. Zvedejte se plynule, bez houpání.",
         {"head": (0, -78), "limbs": [[(-60, -140), (-52, -60), (0, -30), (52, -60), (60, -140)], [(0, -30), (0, 60), (-20, 130)], [(0, 60), (22, 130)]]}, [((-120, -146), (120, -146)), ((-120, -146), (-120, 150)), ((120, -146), (120, 150))]),
        ("Chůze", "Držte se madla oběma rukama. Vystupte, až se lyže zastaví.",
         {"head": (6, -120), "limbs": [[(0, -80), (0, 20), (-50, 84), (-66, 140)], [(0, 20), (44, 80), (70, 134)], [(0, -66), (62, -40)]]}, [((66, -52), (66, 150)), ((-96, 148), (-36, 148)), ((40, 142), (104, 142))]),
        ("Posilování nohou", "Opřete záda i chodidla a pomalu propněte nohy. Kolena nedopínejte.",
         {"head": (-62, -110), "limbs": [[(-60, -70), (-56, 34), (26, 10), (92, 52)], [(-60, -56), (-10, -10), (-20, 30)]]}, [((-92, -80), (-88, 52)), ((-88, 52), (0, 52)), ((112, 0), (112, 100)), ((-88, 52), (-88, 150))]),
    ):
        figure(200, y + 160, joints, extra)
        d.text((390, y + 28), title, font=font(62, True), fill=BLUE)
        wrapped(d, words, 390, y + 116, W - 460, font(48))
        y += 358
        d.line((70, y - 18, W - 70, y - 18), fill=(190, 192, 186), width=4)
    wrapped(d, "Před cvičením se rozehřejte. Určeno osobám nad 140 cm. Děti jen pod dohledem.", 70, y + 6, W - 140, font(46, True), step=1.25)
    foot(d, BLUE)
    return im


BOARDS = [playground, gym]
