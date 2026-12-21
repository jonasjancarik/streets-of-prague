"""The invented campaigns, as two HTML sheets that Chrome paints for build.py.

Sheet A: 13 portrait posters and 2 faded wall paintings (408 x 603 in 409 x 604 cells, five
to a row) and a strip of 12 small notices (160 x 226). Sheet B: 8 landscape billboards
(1022 x 481, two to a row) and a strip of stickers. Most large ones are generated pictures
(prompts.py); this file sets the rest in type. Every firm, event and place on them is made up.
"""

CSS = """
@font-face{font-family:Bebas;src:url(FONTS/BebasNeue-Regular.ttf)}
@font-face{font-family:Cormo;src:url(FONTS/CormorantGaramond-Italic.ttf)}
*{box-sizing:border-box;margin:0;padding:0}
html,body{width:2048px;height:2048px;background:#8a8880;overflow:hidden;-webkit-font-smoothing:antialiased}
.c{position:absolute;overflow:hidden}
.c *{position:absolute;white-space:nowrap;line-height:1}
.c svg{left:0;top:0}
.a{background-image:url(ART/art.png);background-size:300% 200%}
.c b,.c span{position:static}
"""


def cell(x, y, w, h, bg, body):
    return f'<div class="c" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;background:{bg}">{body}</div>'


def t(x, y, size, font, colour, text, extra=""):
    side = f"right:{-x}px" if x < 0 else f"left:{x}px"
    return f'<div style="{side};top:{y}px;font:{size}px {font};color:{colour};{extra}">{text}</div>'


def mid(y, size, font, colour, text, extra=""):
    return f'<div style="left:0;right:0;text-align:center;top:{y}px;font:{size}px {font};color:{colour};{extra}">{text}</div>'


def art(i, x, y, s, extra="", h=None):
    return f'<div class="a" style="left:{x}px;top:{y}px;width:{s}px;height:{h or s}px;background-size:{3*s}px {2*s}px;background-position:{-(i%3)*s}px {-(i//3)*s}px;{extra}"></div>'


def svg(w, h, body):
    return f'<svg width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>'


BEBAS, SERIF, GILL, FRANK, ROCK = "Bebas", "'Bodoni MT'", "'Gill Sans MT'", "Bebas", "Rockwell"
COOP, BAHN, CORMO, TW, HEAVY = "'Cooper Black'", "Bahnschrift", "Cormo", "Impact", "'Franklin Gothic Heavy'"

W, H = 408, 603


def portraits():
    """The two set in type here; build.py lays the generated pictures over the rest."""
    kino = (("#191a1a", art(0, -52, -18, 470) + '<div style="left:0;bottom:0;width:408px;height:176px;background:#191a1a"></div>'
        + t(22, 436, 15, BAHN, "#ff5340", "FILMOVÝ KLUB PRŮVAN", "letter-spacing:3px") + t(20, 456, 78, BEBAS, "#fff2ce", "Kino za tmy")
        + '<div style="left:22px;top:540px;width:364px;height:2px;background:#fff2ce"></div>'
        + t(22, 554, 21, BAHN, "#fff2ce", "Žižkov") + t(-22, 554, 21, BAHN, "#fff2ce", "každé úterý od 20 h")))
    jazz = (("#092e80", art(1, -60, 96, 520) + '<div style="left:0;top:0;width:408px;height:210px;background:linear-gradient(#0a2f86 60%,#0a2f8600)"></div>'
        + t(22, 20, 118, BEBAS, "#ffcab0", "Jazz") + t(202, 34, 48, BEBAS, "#ff5638", "u řeky") + t(203, 86, 16, BAHN, "#ffcab0", "HUDBA NAŽIVO", "letter-spacing:3px")
        + '<div style="left:0;bottom:0;width:408px;height:74px;background:#ff4a2c"></div>' + t(22, 545, 40, BEBAS, "#0a2f86", "Karlín, u kotviště") + t(-22, 549, 34, BEBAS, "#fff1e2", "pá 19.30")))
    return [cell(409 * i + 1, 1, W - 1, H - 1, bg, body) for i, (bg, body) in ((1, kino), (4, jazz))]


def small():
    S = [
        ("#f4ead2", mid(10, 34, TW, "#a01f3d", "TANEČNÍ") + mid(50, 14, GILL, "#a01f3d", "pro pokročilé kolena") + svg(160, 226, '<g transform="translate(80 128)" fill="#20222c"><circle cx="-14" cy="-46" r="9"/><circle cx="12" cy="-42" r="8"/><path d="M-24 -34h22l22 6 12 62h-30l-6 24h-10l-2-26-8 26h-8l4-50z"/><path d="M8 -30l26 40 8 26-40 2z" fill="#a01f3d"/></g>') + mid(192, 14, GILL, "#20222c", "Sokolovna Na Baště") + mid(208, 12, GILL, "#a01f3d", "od 2. října, středa 19 h")),
        ("#f6c22e", mid(8, 30, COOP, "#1f3f8a", "Kašpárek") + mid(40, 14, GILL, "#b3201c", "a ztracený dračí zub", "font-weight:700") + svg(160, 226, '<g transform="translate(80 128)"><path d="M-36 -20Q-50 -74 -14 -62Q0 -86 14 -62Q50 -74 36 -20z" fill="#b3201c"/><circle cx="-40" cy="-34" r="7" fill="#fff"/><circle cx="40" cy="-34" r="7" fill="#fff"/><circle cy="-6" r="33" fill="#f7d7ae"/><circle cx="-11" cy="-10" r="4" fill="#111"/><circle cx="11" cy="-10" r="4" fill="#111"/><circle cy="2" r="7" fill="#d8482f"/><path d="M-16 10q16 14 32 0" stroke="#111" stroke-width="3" fill="none"/><path d="M-42 58q6-34 42-32 36-2 42 32z" fill="#1f3f8a"/></g>') + mid(196, 13, GILL, "#1f3f8a", "Loutková scéna Drak a pytel") + mid(211, 12, GILL, "#b3201c", "neděle 10 a 14 h")),
        ("#111", mid(6, 66, "Impact", "#f2ff2e", "HLUK!") + svg(160, 226, '<path d="M20 100L74 78 60 112 142 92 88 134 116 138 34 180 62 138 28 142z" fill="#ff2f6d"/>') + mid(184, 13, "Impact", "#fff", "TRHLÁ VANA + KRTEK A LIDI") + mid(204, 14, BAHN, "#f2ff2e", "Klub Sklep pá 21 h")),
        ("#e9e2cf", mid(12, 26, "'Courier New'", "#222", "<b>BURZA</b>") + mid(38, 30, "'Courier New'", "#222", "<b>DESEK</b>") + svg(160, 226, '<circle cx="80" cy="128" r="50" fill="#1b1b1b"/><g stroke="#3a3a3a" fill="none"><circle cx="80" cy="128" r="42"/><circle cx="80" cy="128" r="35"/><circle cx="80" cy="128" r="28"/></g><circle cx="80" cy="128" r="18" fill="#d9542b"/><circle cx="80" cy="128" r="3" fill="#e9e2cf"/>') + mid(188, 11, "'Courier New'", "#222", "sobota 9–13, Vršovice") + mid(205, 12, "'Courier New'", "#222", "vstup 30 Kč")),
        ("#c9211e", mid(8, 26, BEBAS, "#ffe9a8", "ŽIŽKOVSKÁ POUŤ") + mid(32, 34, ROCK, "#ffe9a8", "CIRKUS", "font-weight:700") + mid(64, 30, ROCK, "#fff", "Paleček", "font-weight:700") + svg(160, 226, '<path d="M80 98L18 150h124z" fill="#ffe9a8"/><path d="M80 98L52 150h20zM80 98L108 150H88z" fill="#c9211e"/><path d="M22 150h116v36H22z" fill="#fff"/><path d="M36 150h14v36H36zM66 150h28v36H66zM110 150h14v36h-14z" fill="#1c3f86"/><path d="M80 99v-9l9 4z" fill="#fff" stroke="#fff"/>') + mid(192, 13, GILL, "#ffe9a8", "Parukářka, denně 17 h") + mid(208, 12, GILL, "#fff", "pondělí volno")),
        ("#0d1b33", svg(160, 226, '<circle cx="82" cy="112" r="34" fill="#e2a35b"/><ellipse cx="82" cy="112" rx="66" ry="14" fill="none" stroke="#f3dcb4" stroke-width="5" transform="rotate(-18 82 112)"/><path d="M48 106a34 34 0 0 1 68 0" fill="#e2a35b"/><g fill="#fff"><circle cx="22" cy="70" r="1.6"/><circle cx="138" cy="62" r="2"/><circle cx="30" cy="160" r="1.6"/><circle cx="128" cy="164" r="1.4"/><circle cx="58" cy="56" r="1.3"/></g>') + mid(12, 28, BAHN, "#f3dcb4", "Planety") + mid(42, 13, BAHN, "#9cb6de", "přednáška s pozorováním") + mid(186, 14, BAHN, "#f3dcb4", "Hvězdárna Na Kopci") + mid(206, 13, BAHN, "#9cb6de", "čtvrtek 20 h, za jasna")),
        ("#6d1f3a", svg(160, 226, "".join(f'<circle cx="{60+22*(i%3)+11*(i//3%2)}" cy="{96+19*(i//3)}" r="12" fill="{["#a33b63","#8c2f55","#b8517a"][i%3]}"/>' for i in range(11)) + '<path d="M84 88q-4-18 12-26" stroke="#8a9a3a" stroke-width="5" fill="none"/><path d="M92 74q30-18 42 8-26 14-42-8z" fill="#8a9a3a"/>') + mid(10, 38, CORMO, "#f2e2b6", "Vinobraní") + mid(180, 14, GILL, "#f2e2b6", "Vinice Na Svahu, 19. září") + mid(200, 13, GILL, "#d8b56a", "burčák, cimbál, průvod")),
        ("#dfe7df", mid(14, 21, GILL, "#254a3c", "SMÍŠENÝ SBOR") + mid(38, 34, CORMO, "#254a3c", "Vrabčáci") + svg(160, 226, '<g stroke="#254a3c" stroke-width="1.6">' + "".join(f'<path d="M14 {102+9*i}H146"/>' for i in range(5)) + '</g><g fill="#254a3c"><ellipse cx="42" cy="129" rx="7" ry="5"/><path d="M48 128V92h2v36z"/><ellipse cx="74" cy="120" rx="7" ry="5"/><path d="M80 119V84h2v35z"/><ellipse cx="110" cy="111" rx="7" ry="5"/><path d="M116 110V76h2v34z"/></g>') + mid(160, 15, GILL, "#254a3c", "Janáček, Martinů, Eben") + mid(186, 13, GILL, "#254a3c", "kostel sv. Ludmily") + mid(204, 12, GILL, "#a0522d", "neděle 17 h")),
        ("#ff7a59", mid(16, 44, BEBAS, "#fff", "Bleší trh") + svg(160, 226, '<g transform="translate(80 126)" fill="#40203b"><ellipse rx="36" ry="24"/><circle cx="34" cy="-8" r="14"/><path d="M-24 18l-16 26M-8 22l-6 30M12 22l4 30M26 14l22 22" stroke="#40203b" stroke-width="5"/><circle cx="39" cy="-11" r="3" fill="#fff"/><path d="M44 -18l16-14M38 -21l8-18" stroke="#40203b" stroke-width="3"/></g>') + mid(188, 14, GILL, "#40203b", "Staré věci, noví páni.", "font-weight:700") + mid(207, 13, GILL, "#fff", "každou neděli 7–13")),
        ("#fff", '<div style="left:0;top:0;width:160px;height:44px;background:#1d7a4d"></div>' + mid(12, 22, FRANK, "#fff", "VÝKUP PAPÍRU") + mid(60, 58, HEAVY, "#1d7a4d", "3 Kč") + mid(118, 18, GILL, "#222", "za kilogram") + mid(150, 15, GILL, "#222", "Sběrna Pod Tratí") + mid(172, 14, GILL, "#222", "po–pá 8–17") + '<div style="left:10px;top:198px;width:140px;height:3px;background:#1d7a4d"></div>'),
        ("#f0d9e6", mid(14, 32, CORMO, "#5b2a6e", "Jóga na střeše") + svg(160, 226, '<g transform="translate(80 126)" fill="#5b2a6e"><circle cy="-46" r="11"/><path d="M-12 -32h24l6 40h-36z"/><path d="M-56 26q24-26 56-16 32-10 56 16-28 12-56 4-28 8-56-4z"/><path d="M-12 -30L-42 8l6 6 28-30zM12 -30L42 8l-6 6L8 -16z"/></g>') + mid(180, 13, GILL, "#5b2a6e", "Venku, i když prší.") + mid(202, 13, GILL, "#8a4a9e", "Vinohrady, út a čt 7.30")),
        ("#fdfdf8", mid(14, 21, "Arial Black", "#111", "ZTRATIL SE") + mid(44, 26, "Arial Black", "#c00", "KOCOUR") + svg(160, 226, '<rect x="24" y="78" width="112" height="82" fill="#cfcabb"/><g transform="translate(80 126)" fill="#3a3430"><path d="M-26 -30l4 -14 14 8h16l14-8 4 14q8 26-6 38h-40q-14-12-6-38z"/><circle cx="-10" cy="-14" r="4" fill="#d7e25a"/><circle cx="10" cy="-14" r="4" fill="#d7e25a"/></g>') + mid(168, 13, "Arial", "#111", "Slyší na Mikeš, když chce.") + mid(186, 13, "Arial", "#111", "Naposledy na dvoře č. 14") + mid(206, 13, "Arial", "#111", "<b>Odměna: koláč</b>")),
    ]
    return [cell(4 + 170 * i, 1815, 160, 226, bg, body) for i, (bg, body) in enumerate(S)]


def landscapes():
    w, h = 1022, 481
    bg, body = ("#efbd4d", art(5, 520, -20, 502) + '<div style="left:0;top:0;width:520px;height:481px;background:#173c60"></div>' + t(42, 52, 118, BEBAS, "#ffd97a", "Město") + t(42, 158, 118, BEBAS, "#ffd97a", "na kolejích") + t(46, 296, 34, GILL, "#fff1cd", "Praha v linorytu,") + t(46, 334, 34, GILL, "#fff1cd", "sto grafických listů") + t(46, 410, 26, GILL, "#ffd97a", "Galerie Vozovna, Střešovice, st–ne 10–18"))
    return [cell(1025, 1450, w, h, bg, body)]


def stickers():
    """Twelve 160 x 104 stickers and slips in a strip under the billboards."""
    S = [
        ("#fff", mid(10, 18, "Arial Black", "#111", "KOUPÍM BYT") + mid(38, 13, "Arial", "#111", "v této ulici, i ke zlobení") + "".join(f'<div style="left:{4+19*i}px;top:60px;width:18px;height:44px;border:1px dashed #999;background:#fff"></div>' for i in range(8))),
        ("#111", mid(18, 46, "Impact", "#fff", "ŽIŽKOV") + mid(72, 18, "Impact", "#e11", "VÍTÁ I VRACÍ")),
        ("#f2e205", mid(12, 32, ROCK, "#111", "Včely", "font-weight:700") + mid(50, 30, ROCK, "#111", "taky lidi", "font-weight:700")),
        ("#1b7f4b", mid(16, 26, BEBAS, "#fff", "Kolo není auto") + svg(160, 104, '<g fill="none" stroke="#fff" stroke-width="4"><circle cx="54" cy="72" r="17"/><circle cx="106" cy="72" r="17"/><path d="M54 72l16-26h26l10 26M70 46l12 26h-28M82 72l14-26"/></g>')),
        ("#e33", mid(20, 30, "Impact", "#fff", "KRTEK A LIDI") + mid(62, 13, "Arial", "#fff", "nové album Dírou")),
        ("#fff", '<div style="left:0;top:0;width:160px;height:26px;background:#0b57a4"></div>' + mid(6, 13, "Arial", "#fff", "<b>INSTALATÉR NONSTOP</b>") + mid(38, 20, "Arial Black", "#0b57a4", "TEČE? JEDU.") + mid(70, 15, "Arial", "#222", "zvoňte u č. 8")),
        ("#7d3cc9", mid(12, 58, "Impact", "#fff", "FAJN") + mid(74, 17, GILL, "#fff", "den, co?")),
        ("#fafafa", svg(160, 104, '<path d="M80 88C20 52 34 14 60 18c12 2 20 14 20 14s8-12 20-14c26-4 40 34-20 70z" fill="#e2264d"/>') ),
        ("#0a0a0a", mid(8, 80, "'Cooper Black'", "#ff7f11", "Bú")),
        ("#ffd9e6", mid(16, 24, "Segoe Print", "#8a1d4a", "Doučím") + mid(48, 24, "Segoe Print", "#8a1d4a", "matematiku") + mid(82, 13, "Arial", "#8a1d4a", "trpělivě")),
        ("#fff", mid(10, 24, FRANK, "#c00", "STĚHOVÁNÍ") + mid(38, 34, FRANK, "#111", "Klavír?") + mid(80, 13, GILL, "#111", "Bratři Tlustí to vynesou")),
        ("#16324f", mid(20, 26, BAHN, "#fff", "slepý mapa") + mid(50, 40, BAHN, "#6fe0ff", "7:42")),
    ]
    S[-1] = ("#16324f", mid(16, 40, BAHN, "#6fe0ff", "7:42") + mid(62, 16, BAHN, "#fff", "už zase nejede"))
    return [cell(4 + 170 * i, 1938, 160, 104, bg, body) for i, (bg, body) in enumerate(S)]


def page(cells, art_dir, fonts):
    css = CSS.replace("ART", art_dir).replace("FONTS", fonts)
    body = "".join(cells).replace("ART/", art_dir + "/")
    return f'<!doctype html><meta charset="utf-8"><style>{css}</style><body>{body}'
