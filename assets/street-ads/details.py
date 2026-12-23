"""The small print of the street: timetables, plates, displays, graffiti, tape and leaves.

  uv run --with pillow --with numpy python assets/street-ads/details.py --pictures DIR [--preview FILE]

Sixteen cells of 512 px with transparency, the middle third of rust/assets/street-ads-b.webp
(slots 72 to 87 of the street props). DIR holds the pictures drawn from details-prompts.json
on flat green or blue, which is keyed out here; Chrome sets the rest in type. Everything on
them is made up. Run assets/street-props/compress.py afterwards.
"""
import argparse, math, random, subprocess, tempfile
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parents[2]
p = argparse.ArgumentParser()
p.add_argument("--pictures", required=True)
p.add_argument("--preview")
p.add_argument("--chrome", default="C:/Program Files/Google/Chrome/Application/chrome.exe")
o = p.parse_args()
CELL = 512
r = random.Random(5)

CSS = """*{box-sizing:border-box;margin:0;padding:0}
html,body{width:2048px;height:2048px;background:transparent;overflow:hidden;font-family:Bahnschrift,'Segoe UI';color:#17191c;-webkit-font-smoothing:antialiased}
.k{position:absolute;overflow:hidden}.k div,.k span,.k table,.k svg{position:absolute;line-height:1;white-space:nowrap}
table{border-collapse:collapse;font:500 12.5px Bahnschrift}td{height:15.4px;line-height:15px;padding:0 0 0 5px;border-bottom:1px solid #c9ccd0}
td.h{background:#e4e7ea;font-weight:700;width:22px;text-align:center;padding:0}"""


def at(i, x, y, w, h, style, body=""):
    return f'<div class="k" style="left:{i % 4 * CELL + x}px;top:{i // 4 * CELL + y}px;width:{w}px;height:{h}px;{style}">{body}</div>'


def t(x, y, size, text, style=""):
    return f'<div style="left:{x}px;top:{y}px;font-size:{size}px;{style}">{text}</div>'


def times(day):
    rows = []
    for h in [*range(4, 24), 0]:
        n = {4: 2, 5: 5, 23: 4, 0: 2}.get(h, 6 if day else 4)
        if h in (7, 8, 15, 16, 17) and day:
            n = 10
        start = r.randrange(0, 60 // n)
        rows.append(f'<tr><td class="h">{h}</td><td>{" ".join(f"{(start + round(60 * k / n)) % 60:02}" for k in range(n))}</td></tr>')
    return "".join(rows)


def timetable(i, x, colour, kind):
    body = f'<div style="left:0;top:0;width:350px;height:64px;background:{colour}"></div>' + t(14, 11, 27, "JÍZDNÍ ŘÁD", "color:#fff;font-weight:700") + t(14, 42, 13, kind, "color:#fff") + t(262, 14, 13, "platí<br>do odvolání", "color:#fff;line-height:1.25")
    for col, (name, day) in enumerate((("Pracovní den", True), ("Sobota, neděle", False))):
        body += t(12 + 200 * col, 74, 14, name, "font-weight:700") + f'<table style="left:{10 + 200 * col}px;top:94px;width:{190 if day else 134}px">{times(day)}</table>'
    body += t(12, 436, 10.5, "Odjezdy v době od 9 do 14 hodin se mohou opozdit kvůli holubům.") + t(12, 451, 10.5, "Cestujte s platnou jízdenkou a s nadhledem.")
    body += '<div style="left:12px;top:470px;width:326px;height:1px;background:#8a8f94"></div>' + t(12, 478, 10, "Informace podá řidič, pokud zrovna neřídí.", "color:#555b61")
    return at(i, x, 4, 350, 504, "background:#fbfbf8", body)


def bars(x, y, w, h, seed):
    q, k, out = random.Random(seed), 0.0, ""
    while k < w:
        b = q.choice([1.5, 1.5, 3, 4.5])
        out += f'<div style="left:{x + k}px;top:{y}px;width:{b}px;height:{h}px;background:#16181a"></div>'
        k += b + q.choice([1.5, 3])
    return out


BOLT = '<svg width="{0}" height="{0}" viewBox="0 0 100 100" style="left:{1}px;top:{2}px"><path d="M50 6 96 90H4Z" fill="#f6c800" stroke="#111" stroke-width="6" stroke-linejoin="round"/><path d="M55 27 36 60h13l-7 23 24-33H53l9-23Z" fill="#111"/></svg>'
html = [
    timetable(0, 2, "#7d1f2b", "Tramvaje · denní provoz"),
    # beside the timetable: how to behave, and a diversion that has long ended
    at(0, 356, 4, 152, 246, "background:#f4d13c", t(10, 12, 25, "VÝLUKA", "font-weight:700") + t(10, 46, 12.5, "Od pondělí<br>do odvolání<br>jezdí spoje<br>jinudy.<br><br>Náhradní<br>zastávka je<br>přemístěna<br>o 80 m za roh.", "line-height:1.42") + t(10, 220, 10, "Děkujeme za trpělivost")),
    at(0, 356, 256, 152, 252, "background:#fbfbf8", '<div style="left:0;top:0;width:152px;height:34px;background:#24405f"></div>' + t(10, 9, 16, "JÍZDENKY", "color:#fff;font-weight:700") + "".join(t(10, 46 + 34 * k, 13, a) + t(10, 61 + 34 * k, 10.5, b, "color:#666c72") for k, (a, b) in enumerate((("30 minut", "stačí přes most"), ("90 minut", "stačí i zpátky"), ("24 hodin", "pro nerozhodné"), ("72 hodin", "včetně bloudění"), ("Pes v tašce", "zdarma"), ("Pes bez tašky", "se zeptá řidiče"))))),
    at(1, 346, 4, 162, 504, "background:#fbfbf8", '<div style="left:0;top:0;width:162px;height:44px;background:#24405f"></div>' + t(10, 14, 17, "VYSVĚTLIVKY", "color:#fff;font-weight:700")
        + "".join(f'<div style="left:10px;top:{62 + 27 * k}px;width:34px;height:15px;border-radius:8px;background:{c}"></div>' + t(52, 63 + 27 * k, 12, n) for k, (c, n) in enumerate((("#c8202f", "přes řeku"), ("#1f58a8", "podél řeky"), ("#ef7d1a", "do kopce"), ("#6d3b8f", "z kopce"), ("#7a4a25", "okolo pivovaru"), ("#16918c", "ke hřišti"), ("#8b9298", "do vozovny"), ("#e46fa0", "jen v létě"), ("#edc21c", "jen v noci")))) + t(10, 330, 11, "Bílý puntík: tady zastaví.<br>Bez puntíku: jede dál.<br><br>Mapa je zjednodušená.<br>Město ne.", "line-height:1.5") + bars(10, 452, 110, 30, 3)),
    # plates and labels
    at(2, 4, 4, 124, 124, "", BOLT.format(124, 0, 0)),
    at(2, 132, 4, 252, 124, "background:#f6c800;border:4px solid #111;border-radius:8px", BOLT.format(78, 10, 18) + t(100, 22, 22, "POZOR", "font-weight:700") + t(100, 50, 15, "elektrické<br>zařízení", "line-height:1.2")),
    at(2, 388, 4, 120, 124, "background:#fff;border:3px solid #c3202b;border-radius:6px", '<svg width="70" height="70" viewBox="0 0 100 100" style="left:22px;top:6px"><rect x="18" y="46" width="50" height="10" fill="#222"/><rect x="70" y="46" width="8" height="10" fill="#d26a1c"/><path d="M74 40c0-10-10-6-10-16" stroke="#222" stroke-width="5" fill="none"/><circle cx="50" cy="50" r="43" fill="none" stroke="#c3202b" stroke-width="10"/><path d="m20 20 60 60" stroke="#c3202b" stroke-width="10"/></svg>' + t(8, 82, 14, "ZÁKAZ KOUŘENÍ", "font-weight:700;font-size:12.6px") + t(14, 99, 11, "i pod stříškou")),
    at(2, 4, 134, 252, 90, "background:#c3202b;border-radius:6px", t(14, 14, 19, "NEHAS VODOU", "color:#fff;font-weight:700") + t(14, 40, 14, "ani pěnovými přístroji", "color:#fff") + t(14, 64, 11, "Hrozí úraz a zbytečná práce.", "color:#fff")),
    at(2, 262, 134, 246, 90, "background:#e9ebea;border:2px solid #6d7376;border-radius:4px", t(12, 10, 13, "ROZVADĚČ") + t(12, 27, 30, "RS 4127", "font-weight:700") + bars(134, 12, 98, 34, 8) + t(12, 66, 11, "Klíč má ten druhý technik.")),
    at(2, 4, 230, 124, 124, "background:#1d57a5;border-radius:8px", t(36, 8, 96, "P", "color:#fff;font-weight:700")),
    at(2, 132, 230, 188, 124, "background:#fff;border:3px solid #1d57a5;border-radius:6px", t(12, 10, 17, "PLACENÉ STÁNÍ", "font-weight:700;color:#1d57a5") + t(12, 36, 13, "po – pá  8 – 20 h<br>so  jak kdy<br>ne  zdarma", "line-height:1.5") + t(12, 98, 11, "Lístek dejte za sklo.")),
    at(2, 326, 230, 182, 124, "background:#23282b;border-radius:4px", t(12, 12, 15, "PROSTOR JE", "color:#fff") + t(12, 32, 21, "SLEDOVÁN", "color:#fff;font-weight:700") + t(12, 62, 12, "kamerou, sousedkou<br>i kocourem", "color:#cfd3d5;line-height:1.4")),
    at(2, 4, 360, 246, 148, "background:#eef0ee;border-radius:4px", t(12, 10, 14, "REVIZE", "font-weight:700") + "".join(f'<div style="left:{12 + 38 * k}px;top:36px;width:34px;height:34px;border-radius:17px;border:2px solid #444;background:{c}"></div>' + t(20 + 38 * k, 47, 11, y) for k, (y, c) in enumerate((("22", "#f4d13c"), ("23", "#8bc06a"), ("24", "#e78a3a"), ("25", "#79a9d6"), ("26", "#eef0ee")))) + bars(12, 88, 150, 34, 21) + t(12, 128, 11, "0041 7730 12  M")),
    at(2, 256, 360, 252, 148, "background:#24693f;border-radius:6px", t(14, 14, 21, "OPTICKÁ SÍŤ", "color:#fff;font-weight:700") + t(14, 44, 13, "Pod touto deskou bydlí internet.<br>Před kopáním zavolejte.", "color:#fff;line-height:1.5") + bars(14, 100, 120, 30, 13)),
    # the front of a parking machine
    at(3, 4, 4, 330, 504, "background:#1b4f94", t(16, 12, 74, "P", "color:#fff;font-weight:700") + t(74, 20, 23, "PARKOVACÍ<br>AUTOMAT", "color:#fff;font-weight:700;line-height:1.15") + '<div style="left:14px;top:92px;width:302px;height:398px;background:#f3f5f6;border-radius:6px"></div>'
        + "".join(f'<div style="left:28px;top:{108 + 62 * k}px;width:38px;height:38px;border-radius:19px;background:#1b4f94"></div>' + t(41, 116 + 62 * k, 23, str(k + 1), "color:#fff;font-weight:700") + t(80, 110 + 62 * k, 16, a, "font-weight:700") + t(80, 131 + 62 * k, 12.5, b, "color:#4a5056") for k, (a, b) in enumerate((("Zadejte značku", "bez mezer a bez sprostých slov"), ("Vyberte dobu", "tlačítka plus a minus"), ("Zaplaťte", "kartou nebo mincemi"), ("Počkejte", "stroj přemýšlí"))))
        + '<div style="left:28px;top:360px;width:274px;height:1px;background:#8a9096"></div>' + t(28, 370, 14, "Fialová zóna: návštěvníci", "color:#6d3b8f;font-weight:700") + t(28, 392, 14, "Modrá zóna: místní", "color:#1b4f94;font-weight:700") + t(28, 414, 14, "Oranžová zóna: krátce", "color:#d06a12;font-weight:700") + t(28, 444, 11.5, "Automat nevrací mince ani ztracený čas.", "color:#4a5056") + bars(28, 464, 130, 18, 30)),
    at(3, 340, 4, 168, 168, "background:#1b4f94;border-radius:10px", t(42, 6, 138, "P", "color:#fff;font-weight:700")),
    at(3, 340, 178, 168, 110, "background:#9fb39a", t(12, 14, 17, "DOBRÝ DEN", "font-family:Consolas;color:#1b2419") + t(12, 42, 15, "ZADEJTE", "font-family:Consolas;color:#1b2419") + t(12, 62, 15, "ZNAČKU _", "font-family:Consolas;color:#1b2419") + t(12, 86, 13, "&gt; stiskni zelené", "font-family:Consolas;color:#1b2419")),
    at(3, 340, 294, 168, 214, "background:#dfe3e4", "".join(f'<div style="left:{10 + 38 * (k % 4)}px;top:{10 + 38 * (k // 4)}px;width:34px;height:34px;border-radius:5px;background:{"#2f9a49" if k == 19 else "#c3202b" if k == 16 else "#33383b"}"></div>' + t(21 + 38 * (k % 4), 18 + 38 * (k // 4), 17, "ABCDEFGHJK123456×78✓"[k], "color:#fff;font-weight:700") for k in range(20))),
    # post boxes
    at(12, 4, 4, 504, 150, "background:#1d3f7c", '<svg width="150" height="118" viewBox="0 0 150 118" style="left:14px;top:16px"><g fill="none" stroke="#f3c11f" stroke-width="9"><circle cx="70" cy="58" r="33"/><path d="M103 58c0 26 14 34 38 38M70 91H22"/></g><path d="M22 78v26L6 112V70ZM136 84l12-6v32l-12-6Z" fill="#f3c11f"/></svg>' + t(182, 28, 58, "DOPISY", "color:#fff;font-weight:700;letter-spacing:3px") + t(184, 96, 22, "a pohlednice od moře", "color:#f3c11f")),
    at(12, 4, 160, 250, 348, "background:#fbfbf6;border:3px solid #1d3f7c;border-radius:6px", t(16, 16, 23, "Schránka se<br>vybírá", "font-weight:700;line-height:1.15;color:#1d3f7c") + "".join(t(16, 86 + 34 * k, 18, a) + t(140, 86 + 34 * k, 18, b, "font-weight:700") for k, (a, b) in enumerate((("pondělí", "15.30"), ("úterý", "15.30"), ("středa", "15.30"), ("čtvrtek", "15.30"), ("pátek", "14.00"), ("sobota", "–"), ("neděle", "–")))) + t(16, 322, 11, "Psaníčka přes ulici nenosíme.")),
    at(12, 260, 160, 248, 120, "background:#e9ebea;border:2px solid #777;border-radius:4px", t(14, 14, 17, "Schránka č.") + t(14, 38, 44, "1138", "font-weight:700") + bars(134, 20, 96, 56, 40) + t(14, 92, 12, "Poslední dopis: včera")),
    at(12, 260, 286, 248, 222, "background:#f3c11f", t(16, 20, 27, "Nevhazujte", "font-weight:700") + t(16, 62, 18, "· plechovky<br>· žvýkačky<br>· petardy<br>· výpovědi", "line-height:1.65")),
]
# four departure boards of lit dots
for k, (a, b) in enumerate((("Spoj je na cestě", "Děkujeme za trpělivost"), ("Pozor na schod", "a na holuby"), ("Příjemnou cestu", "a hezký zbytek dne"), ("Další spoj", "za chvilku"))):
    html.append(at(11, 0, 128 * k, 512, 128, "background:#050505", t(20, 14, 46, a, "color:#ffab1f;font-family:Bahnschrift;font-weight:600") + t(20, 70, 40, b, "color:#ffab1f;font-family:Bahnschrift;font-weight:600")))


def cell(sheet, i, im, box=(2, 2, 508, 508)):
    x, y, w, h = box
    sheet.paste(im.resize((w, h), Image.LANCZOS), (i % 4 * CELL + x, i // 4 * CELL + y))


def keyed(name, blue=False):
    """Take the flat colour out, and what it threw onto the edges."""
    a = np.asarray(Image.open(Path(o.pictures) / f"{name}.png").convert("RGB")).astype("f4") / 255
    k, others = (2, (0, 1)) if blue else (1, (0, 2))
    spill = a[..., k] - np.maximum(a[..., others[0]], a[..., others[1]])
    full = np.percentile(spill, 90)
    alpha = np.clip((1 - spill / full - 0.10) / 0.75, 0, 1)
    clean = a.copy()
    clean[..., k] = np.minimum(a[..., k], np.maximum(a[..., others[0]], a[..., others[1]]))
    # Undo the mix with the ground where the paint is thin.
    clean = np.clip(clean / np.maximum(alpha, 0.35)[..., None] * np.where(alpha < 0.35, 0.5, 1)[..., None], 0, 1) if not blue else clean
    return Image.fromarray((np.dstack([clean, alpha]) * 255).astype("u1"), "RGBA")


def scratches():
    """What keys and stones leave on glass: pale letters of many thin strokes, and long scores."""
    s = 2
    im = Image.new("L", (508 * s, 508 * s))
    d, q = ImageDraw.Draw(im), random.Random(11)
    for k in range(7):
        x, y, size = q.uniform(40, 330), 30 + 66 * k + q.uniform(-10, 10), q.uniform(34, 70)
        for letter in range(q.randrange(2, 5)):
            pts = [(x + size * (letter * 0.7 + q.uniform(0, 0.55)), y + size * q.uniform(0, 1)) for _ in range(q.randrange(3, 5))]
            for _ in range(5):
                off = [(px + q.gauss(0, 1.1), py + q.gauss(0, 1.1)) for px, py in pts]
                d.line([(px * s, py * s) for px, py in off], fill=q.randrange(110, 235), width=q.choice([1, 2, 2]), joint="curve")
    for _ in range(60):
        x, y, a, long = q.uniform(0, 508), q.uniform(0, 508), q.gauss(0.5, 0.5), q.uniform(15, 130)
        d.line([(x * s, y * s), ((x + long * math.cos(a)) * s, (y + long * math.sin(a)) * s)], fill=q.randrange(40, 130), width=1)
    a = im.resize((508, 508), Image.LANCZOS)
    return Image.merge("RGBA", [Image.new("L", a.size, v) for v in (214, 222, 218)] + [a])


def runs():
    """Dried runs in the upper 300 rows; droppings in the rest."""
    q = np.random.default_rng(4)
    y, x = np.mgrid[0:508, 0:508] / 508
    a = np.zeros((508, 508))
    for _ in range(90):
        cx, top, long, w = q.uniform(0, 1), q.uniform(-0.1, 0.35), q.uniform(0.10, 0.45), q.uniform(0.002, 0.008)
        wob = 0.006 * np.sin(y * q.uniform(8, 20) + q.uniform(0, 6))
        a = np.maximum(a, 0.42 * q.uniform(0.3, 1) * np.exp(-(((x - cx + wob) / w) ** 2)) * (y > top) * np.clip(1 - (y - top) / long, 0, 1))
    a *= np.clip((0.585 - y) / 0.05, 0, 1)
    rgb = np.dstack([np.full_like(a, v) for v in (0.42, 0.39, 0.33)])
    for _ in range(9):
        cx, cy, s = q.uniform(0.08, 0.92), q.uniform(0.63, 0.82), q.uniform(0.008, 0.022)
        ang = np.arctan2(y - cy, x - cx)
        d = np.hypot(x - cx, (y - cy)) / s / (1 + 0.16 * np.sin(2 * ang + cx * 40) + 0.12 * np.sin(3 * ang + cy * 90) + 0.07 * np.sin(7 * ang + cx * 9))
        blob = np.clip((1.15 - d) / 0.3, 0, 1)
        run = np.exp(-(((x - cx) / (s * 0.35)) ** 2)) * (y > cy) * np.clip(1 - (y - cy) / (s * q.uniform(4, 12)), 0, 1)
        m = np.maximum(blob, 0.8 * run)
        rgb = rgb * (1 - m[..., None]) + np.array([0.80, 0.79, 0.72]) * m[..., None] * (1 - 0.55 * np.clip(0.5 - d, 0, 1))[..., None]
        a = np.maximum(a, 0.92 * m)
    return Image.fromarray((np.dstack([rgb, a]).clip(0, 1) * 255).astype("u1"), "RGBA")


with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
    tmp = Path(tmp)
    (tmp / "d.html").write_text(f'<!doctype html><meta charset="utf-8"><style>{CSS}</style>{"".join(html)}', encoding="utf-8")
    subprocess.run([o.chrome, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--default-background-color=00000000", f"--user-data-dir={tmp / 'chrome'}",
        "--window-size=2048,2048", "--virtual-time-budget=2000", f"--screenshot={tmp / 'd.png'}", (tmp / "d.html").as_uri()], check=True, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
    sheet = Image.open(tmp / "d.png").convert("RGBA")
assert sheet.size == (2048, 2048), sheet.size
# The boards are dots: light between them is dark.
y, x = np.mgrid[0:512, 0:512]
dots = np.where((x % 3 == 2) | (y % 3 == 2), 0.45, 1.0)
board = np.asarray(sheet.crop((3 * 512, 2 * 512, 4 * 512, 3 * 512))).astype("f4")
lit = np.asarray(Image.fromarray(board.astype("u1")).resize((171, 171), Image.BOX).resize((513, 513), Image.NEAREST).crop((0, 0, 512, 512))).astype("f4")
lit[..., :3] = np.where(lit[..., :1] > 105, (255, 176, 40), (9, 8, 7))  # a dot is on or off
board[..., :3] = lit[..., :3] * dots[..., None]
sheet.paste(Image.fromarray(board.clip(0, 255).astype("u1"), "RGBA"), (3 * 512, 2 * 512))
chart = Image.open(Path(o.pictures) / "tram-map.png").convert("RGBA")
cell(sheet, 1, chart, (4, 4, 338, 504))
head = ImageFont.truetype("C:/Windows/Fonts/bahnschrift.ttf", 21)
ImageDraw.Draw(sheet).text((512 + 18, 15), "KUDY JEZDÍ TRAMVAJE", (255, 255, 255, 255), head)
for i, name, blue in ((4, "throw-chrome", False), (5, "throw-blue", False), (6, "tags-black", False), (7, "tags-white", False), (8, "remnants", False), (9, "stickers-old", False), (10, "leaves", True)):
    cell(sheet, i, keyed(name, blue))
cell(sheet, 13, scratches())
cell(sheet, 14, runs())
# Cloth: a quarter of a rug, mirrored by its uv, bed linen, and garments hung to dry.
cloth = Image.new("RGBA", (512, 512))
rug = Image.open(Path(o.pictures) / "rug.png").convert("RGBA")
rug = rug.crop((0, 0, rug.width // 2, rug.height // 2))
cloth.paste(rug.resize((168, 252), Image.LANCZOS), (2, 2))
linen = Image.open(Path(o.pictures) / "linen.png").convert("RGBA")
cloth.paste(linen.crop((0, 0, linen.width * 2 // 3, linen.height)).resize((168, 252), Image.LANCZOS), (2, 258))
for name, box in (("tee", (176, 2, 332, 252)), ("jeans", (176, 258, 150, 252)), ("shirt", (332, 258, 178, 252))):
    k = keyed(name, False)
    k = k.crop(k.getchannel("A").point(lambda v: 255 * (v > 40)).getbbox())
    cloth.paste(k.resize(box[2:], Image.LANCZOS), box[:2])
sheet.paste(cloth, (3 * CELL, 3 * CELL))
# Colour runs out under the clear parts, or the small levels would mix in black.
a = np.asarray(sheet).astype("f4") / 255
for i in range(16):
    x, y = i % 4 * CELL, i // 4 * CELL
    c = a[y:y + CELL, x:x + CELL]
    rgb, w = c[..., :3] * c[..., 3:], c[..., 3:]
    fill, seen = rgb.copy(), w.copy()
    for sigma in (2, 6, 20, 60):
        g = np.exp(-2 * (np.pi * sigma) ** 2 * (np.fft.fftfreq(CELL)[:, None] ** 2 + np.fft.rfftfreq(CELL)[None] ** 2))[..., None]
        blur = lambda v: np.maximum(np.fft.irfft2(np.fft.rfft2(v, axes=(0, 1)) * g, axes=(0, 1)), 0).astype("f4")
        k = np.clip(1 - seen, 0, 1)
        fill, seen = fill + k * blur(rgb), seen + k * blur(w)
    c[..., :3] = np.where(w > 0.98, c[..., :3], fill / np.maximum(seen, 1e-4))
low = Image.fromarray((a.clip(0, 1) * 255).round().astype("u1"), "RGBA")
path = root / "rust/assets/street-ads-b.webp"
whole = Image.open(path).convert("RGBA").crop((0, 0, 2048, 8192))  # plants.py's and graves.py's are the last
top = whole.crop((0, 0, 2048, 2048))
top.putalpha(255)
whole.paste(top, (0, 0))
whole.paste(low, (0, 2048))
new = path.with_suffix(".new")
whole.save(new, "WEBP", quality=90, alpha_quality=95, method=6, exact=True)
new.replace(path)
if o.preview:
    back = Image.new("RGBA", low.size, (120, 124, 128, 255))
    back.alpha_composite(low)
    back.convert("RGB").save(o.preview, quality=88)
print(path.stat().st_size, "bytes")
