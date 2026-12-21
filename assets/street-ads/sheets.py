"""The invented campaigns, as two HTML sheets that Chrome paints for build.py.

Sheet A: 15 portrait citylight posters (408 x 603 in 409 x 604 cells, five to a row) and
a strip of 12 small notices (160 x 226). Sheet B: 8 landscape billboards (1022 x 481,
two to a row) and a strip of stickers. Every firm, event and place on them is made up.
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
.w{white-space:normal!important}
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


def pic(name, x, y, s, extra=""):
    return f'<img src="ART/{name}.png" style="left:{x}px;top:{y}px;width:{s}px;height:{s}px;{extra}">'


def svg(w, h, body):
    return f'<svg width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>'


BEBAS, SERIF, GILL, FRANK, ROCK = "Bebas", "'Bodoni MT'", "'Gill Sans MT'", "'Franklin Gothic Demi Cond'", "Rockwell"
COOP, BAHN, CORMO, TW, HEAVY = "'Cooper Black'", "Bahnschrift", "Cormo", "'Tw Cen MT Condensed Extra Bold'", "'Franklin Gothic Heavy'"

W, H = 408, 603


def bird(cx, cy, s, body, wing, bill="#f1e4c2"):
    """A kingfisher on a reed, for the beer label."""
    p = lambda *v: " ".join(f"{cx + a * s:.1f},{cy + b * s:.1f}" for a, b in v)
    return (
        f'<path d="M{p((-.1,-.5))} C{p((.35,-.62),(.55,-.2),(.42,.18))} C{p((.36,.42),(.1,.62),(-.12,.78))} L{p((-.02,.42))} C{p((-.42,.3),(-.44,-.3),(-.1,-.5))}Z" fill="{body}"/>'
        f'<path d="M{p((.28,-.18))} C{p((.2,.2),(0,.42),(-.12,.78))} L{p((-.02,.42))} C{p((-.2,.2),(0,-.2),(.28,-.18))}Z" fill="{wing}"/>'
        f'<path d="M{p((-.22,-.4))} L{p((-.95,-.22))} L{p((-.26,-.18))}Z" fill="{bill}"/>'
        f'<circle cx="{cx-.06*s:.1f}" cy="{cy-.32*s:.1f}" r="{.045*s:.1f}" fill="#fff"/>'
    )


def portraits():
    out = []
    # 0 beer
    out.append(("#0c2a22", pic("mug", -96, 60, 600) + '<div style="left:0;top:0;width:408px;height:250px;background:linear-gradient(#0b2c22 38%,#0b2c2200)"></div>'
        + mid(26, 25, GILL, "#e2bb62", "PIVOVAR LEDŇÁK", "letter-spacing:7px")
        + mid(58, 98, ROCK, "#fff3d6", "Jedna", "font-weight:700") + mid(142, 34, ROCK, "#e2bb62", "a jdeme. Možná.")
        + '<div style="left:0;bottom:0;width:408px;height:88px;background:#c8342a"></div>'
        + t(22, 533, 46, FRANK, "#fff3d6", "JEDENÁCTKA") + t(24, 577, 13, GILL, "#ffe0b0", "NEFILTROVANÝ LEŽÁK Z POSÁZAVÍ", "letter-spacing:1.6px")
        + svg(W, H, bird(352, 552, 32, "#1f8f96", "#0c4f63", "#ffe9b8") + '<path d="M322 582h62" stroke="#ffe9b8" stroke-width="2"/>')))
    # 1 film club
    out.append(("#191a1a", art(0, -52, -18, 470) + '<div style="left:0;bottom:0;width:408px;height:176px;background:#191a1a"></div>'
        + t(22, 436, 15, BAHN, "#ff5340", "FILMOVÝ KLUB PRŮVAN", "letter-spacing:3px") + t(20, 456, 78, BEBAS, "#fff2ce", "Kino za tmy")
        + '<div style="left:22px;top:540px;width:364px;height:2px;background:#fff2ce"></div>'
        + t(22, 554, 21, BAHN, "#fff2ce", "Žižkov") + t(-22, 554, 21, BAHN, "#fff2ce", "každé úterý od 20 h")))
    # 2 mobile operator
    bubbles = '<path d="M-40 150a190 150 0 1 1 300 118l-26 62-54-38a190 150 0 0 1-220-142z" fill="#ff5a36"/><path d="M448 292a128 104 0 1 0-196 88l12 50 44-31a128 104 0 0 0 140-107z" fill="#ffd23f"/>'
    out.append(("#2b1b6b", svg(W, H, bubbles) + t(26, 84, 92, COOP, "#fff", "Haló?") + t(262, 268, 40, COOP, "#2b1b6b", "Slyším!")
        + t(24, 424, 27, GILL, "#fff", "Volání, zprávy i data", "font-weight:700") + t(24, 454, 27, GILL, "#fff", "bez počítání.", "font-weight:700")
        + t(24, 506, 72, BEBAS, "#ffd23f", "399 Kč") + t(178, 526, 17, GILL, "#cfc5ff", "měsíčně") + t(178, 545, 17, GILL, "#cfc5ff", "a tečka")
        + t(-24, 510, 62, COOP, "#fff", "tón") + '<div style="left:379px;top:510px;width:13px;height:13px;border-radius:9px;background:#ff5a36"></div>'))
    # 3 lemonade
    out.append(("#c6d83f", pic("bottle", -126, 34, 660) + '<div style="left:0;top:0;width:408px;height:190px;background:linear-gradient(#d2e15a 45%,#d2e15a00)"></div>'
        + mid(22, 84, COOP, "#17552b", "Bezinka") + mid(106, 24, GILL, "#17552b", "limonáda bez chyby", "font-weight:700")
        + mid(336, 20, COOP, "#fff7e0", "Bezinka") 
        + '<div style="left:0;bottom:0;width:408px;height:52px;background:#17552b"></div>' + mid(566, 17, GILL, "#eef7b8", "KVĚT, VODA, CITRON. NIC VÍC.", "letter-spacing:2.5px;font-weight:700")))
    # 4 jazz
    out.append(("#092e80", art(1, -60, 96, 520) + '<div style="left:0;top:0;width:408px;height:210px;background:linear-gradient(#0a2f86 60%,#0a2f8600)"></div>'
        + t(22, 20, 118, BEBAS, "#ffcab0", "Jazz") + t(202, 34, 48, BEBAS, "#ff5638", "u řeky") + t(203, 86, 16, BAHN, "#ffcab0", "HUDBA NAŽIVO", "letter-spacing:3px")
        + '<div style="left:0;bottom:0;width:408px;height:74px;background:#ff4a2c"></div>' + t(22, 545, 40, BEBAS, "#0a2f86", "Karlín, u kotviště") + t(-22, 549, 34, BEBAS, "#fff1e2", "pá 19.30")))
    # 5 furniture
    out.append(("#d98a5f", pic("sofa", -160, 118, 740) + '<div style="left:0;top:0;width:408px;height:240px;background:linear-gradient(#e3996d 55%,#e3996d00)"></div>'
        + t(24, 24, 60, GILL, "#fff6e8", "Lehněte si", "font-weight:700") + t(24, 84, 60, GILL, "#143f3c", "na to.", "font-weight:700")
        + '<div style="left:264px;top:142px;width:122px;height:122px;border-radius:61px;background:#c5281f;transform:rotate(-10deg)"></div>'
        + t(278, 170, 58, HEAVY, "#fff", "−40", "transform:rotate(-10deg)") + t(338, 226, 24, HEAVY, "#fff", "%", "transform:rotate(-10deg)")
        + '<div style="left:0;bottom:0;width:408px;height:86px;background:#143f3c"></div>' + t(24, 530, 47, ROCK, "#fff6e8", "Dubek", "font-weight:700") + t(25, 577, 14, GILL, "#f0b48c", "NÁBYTEK, KTERÝ VYDRŽÍ I DĚTI", "letter-spacing:1px")
        + t(-24, 542, 16, GILL, "#fff6e8", "Výprodej pohovek") + t(-24, 562, 16, GILL, "#fff6e8", "do konce měsíce")))
    # 6 theatre
    gull = '<circle cx="292" cy="196" r="96" fill="#e8422f"/><path d="M40 238 L186 176 L232 236 L300 150 L396 120 L300 262 L250 330 L214 318 L120 372 L176 290 Z" fill="#f7f3e8"/><path d="M186 176 L232 236 L176 290 L120 372 L214 318 L250 330 L232 236Z" fill="#c9cfd2"/><path d="M232 236 L300 150 L300 262 L250 330Z" fill="#e4e3da"/><path d="M40 238 L186 176 L176 290Z" fill="#fffdf5"/><path d="M40 238l-22 10 36 8z" fill="#f2b632"/>'
    out.append(("#8fb3c0", svg(W, H, gull + '<path d="M0 404 Q102 388 204 404 T408 404 V603 H0Z" fill="#1d3a48"/><path d="M0 424 Q102 408 204 424 T408 424" stroke="#8fb3c0" stroke-width="2" fill="none"/>')
        + t(24, 24, 17, GILL, "#1d3a48", "DIVADLO U PLYNÁRNY", "letter-spacing:4px;font-weight:700") + t(18, 428, 116, SERIF, "#f7f3e8", "Racek")
        + t(26, 536, 23, CORMO, "#f7f3e8", "Anton Pavlovič Čechov") + t(26, 568, 15, GILL, "#f2b632", "PREMIÉRA 14. BŘEZNA", "letter-spacing:2px") + t(-24, 568, 15, GILL, "#f7f3e8", "Holešovice")))
    # 7 museum night
    win = "".join(f'<rect x="{x}" y="{y}" width="24" height="{h}" rx="{r}" fill="{c}"/>' for x, y, h, r, c in
        [(56 + 45 * i, 392, 58, 12, ["#ffd76a", "#ffb03a", "#ffd76a", "#fff0b0", "#ff8c42", "#ffd76a", "#ffb03a"][i]) for i in range(7)] + [(56 + 45 * i, 326, 40, 3, ["#ffb03a", "#28306b", "#fff0b0", "#ffd76a", "#28306b", "#ffb03a", "#ffd76a"][i]) for i in range(7)])
    owl = '<g transform="translate(204 188)"><path d="M-74 -78 L-44 -52 Q0 -66 44 -52 L74 -78 Q92 -20 74 34 Q50 92 0 96 Q-50 92 -74 34 Q-92 -20 -74 -78Z" fill="#f3e6c8"/><circle cx="-32" cy="-12" r="31" fill="#141a48"/><circle cx="32" cy="-12" r="31" fill="#141a48"/><circle cx="-32" cy="-12" r="19" fill="#ffd76a"/><circle cx="32" cy="-12" r="19" fill="#ffd76a"/><circle cx="-28" cy="-12" r="9" fill="#141a48"/><circle cx="28" cy="-12" r="9" fill="#141a48"/><path d="M-10 12h20l-10 20z" fill="#ff8c42"/>' + "".join(f'<path d="M{x} {y}q9 12 18 0" stroke="#b79a63" stroke-width="3" fill="none"/>' for y in (44, 60, 76) for x in range(-38 + (y - 44) // 3, 24 - (y - 44) // 3, 20)) + '</g>'
    out.append(("#141a48", svg(W, H, '<circle cx="204" cy="190" r="150" fill="#28306b"/>' + owl + '<path d="M28 312 L204 268 L380 312Z" fill="#0b0f30"/><rect x="34" y="312" width="340" height="150" fill="#0b0f30"/>' + win + '<rect y="462" width="408" height="141" fill="#ff8c42"/>')
        + mid(22, 17, GILL, "#ffd76a", "JEDNA NOC, TŘICET DOMŮ", "letter-spacing:4px") + mid(474, 63, BEBAS, "#141a48", "Noc otevřených muzeí") + mid(538, 25, GILL, "#141a48", "13. června, od setmění do jedné", "font-weight:700") + mid(570, 17, GILL, "#fff0d0", "vstup volný", "letter-spacing:2px;font-weight:700")))
    # 8 bakery
    out.append(("#bc2b15", art(3, -46, 116, 500) + '<div style="left:0;top:0;width:408px;height:170px;background:linear-gradient(#c02a14 70%,#c02a1400)"></div>' + t(22, 22, 86, CORMO, "#fff2c8", "Ještě teplé") + t(26, 114, 17, GILL, "#ffd79a", "PEKÁRNA ZA ROHEM", "letter-spacing:4px")
        + '<div style="left:0;bottom:0;width:408px;height:58px;background:#fff2c8"></div>' + t(24, 559, 26, GILL, "#a3230f", "Rohlíky od šesti ráno", "font-weight:700") + t(-22, 556, 32, BEBAS, "#a3230f", "4,50 Kč")))
    # 9 glass
    out.append(("#7fd0d2", art(4, -56, 34, 520) + '<div style="left:0;bottom:0;width:408px;height:128px;background:#0e2f63"></div>' + t(24, 24, 15, GILL, "#0e2f63", "DŮM U ZLATÉ VRÁNY", "letter-spacing:4px;font-weight:700")
        + t(22, 482, 62, SERIF, "#e9fbfa", "České sklo") + t(24, 552, 19, GILL, "#8fdadb", "Sto let broušení, foukání a střepů") + t(24, 577, 15, GILL, "#e9fbfa", "do 30. září, zavřeno v pondělí")))
    # 10 insurance
    rain = "".join(f'<path d="M{(i * 53) % 420} {(i * 97) % 300}l-9 30" stroke="#cfe3ee" stroke-width="3" stroke-linecap="round"/>' for i in range(44))
    house = '<path d="M58 300 Q62 128 204 118 Q346 128 350 300 Q324 268 296 300 Q266 268 238 300 Q204 268 170 300 Q142 268 112 300 Q84 268 58 300Z" fill="#f7c531"/><path d="M204 118V96M204 292V452q0 26 -24 26t-24 -26" stroke="#173a5a" stroke-width="9" fill="none" stroke-linecap="round"/><path d="M204 118Q150 180 170 300M204 118Q258 180 238 300M204 118Q92 170 112 300M204 118Q316 170 296 300" stroke="#d79f12" stroke-width="3" fill="none"/><rect x="236" y="354" width="112" height="100" fill="#fff"/><path d="M226 358l66-56 66 56z" fill="#c8402e"/><rect x="278" y="402" width="28" height="52" fill="#173a5a"/><rect x="250" y="374" width="22" height="22" fill="#f7c531"/><rect x="314" y="374" width="22" height="22" fill="#f7c531"/><rect x="60" y="408" width="78" height="30" rx="9" fill="#2e7fb0"/><path d="M72 410l10 -20h34l12 20z" fill="#9fd0ea"/><circle cx="78" cy="440" r="11" fill="#173a5a"/><circle cx="122" cy="440" r="11" fill="#173a5a"/>'
    out.append(("#5f9dbd", svg(W, H, rain + house + '<rect y="454" width="408" height="149" fill="#173a5a"/>' ) + t(24, 470, 54, FRANK, "#fff", "Klid. Je to pod střechou.", "transform-origin:0 0;transform:scaleX(.74)") + t(24, 548, 32, ROCK, "#f7c531", "Stříška", "font-weight:700") + t(-24, 556, 18, GILL, "#cfe3ee", "domácnost, auto, cesty")))
    # 11 run
    arches = "".join(f'<path d="M{-50 + 116 * i} 470 v-60 a48 48 0 0 1 96 0 v60z" fill="#0d6e74"/>' for i in range(5))
    runner = lambda x, y, s, c: f'<g transform="translate({x} {y}) scale({s})" stroke="{c}" stroke-width="13" stroke-linecap="round" stroke-linejoin="round" fill="none"><circle cx="16" cy="-92" r="11" fill="{c}" stroke="none"/><path d="M10 -70 L-4 -28 L24 -8 L10 28M-4 -28 L-20 4 L-52 2M8 -62 L36 -46 L54 -62M6 -62 L-22 -56 L-32 -30"/></g>'
    out.append(("#ffe9c9", svg(W, H, '<circle cx="318" cy="150" r="66" fill="#ff6f3c"/><path d="M0 322H408V603H0Z" fill="#109199"/>' + arches + '<rect y="470" width="408" height="133" fill="#ff6f3c"/>' + runner(82, 292, 1.0, "#c22f4f") + runner(204, 292, 1.12, "#0b3d53") + runner(330, 292, .95, "#c22f4f") + '<path d="M0 316H408" stroke="#0b3d53" stroke-width="13"/>')
        + t(22, 20, 92, BEBAS, "#0b3d53", "Běh") + t(22, 106, 50, BEBAS, "#c22f4f", "přes mosty") + t(22, 482, 104, BEBAS, "#ffe9c9", "10 km") + t(-22, 492, 25, GILL, "#0b3d53", "9. května v 9 hodin", "font-weight:700") + t(-22, 526, 19, GILL, "#ffe9c9", "start na Smíchově") + t(-22, 552, 19, GILL, "#ffe9c9", "cíl, kam doběhnete")))
    # 12 market
    out.append(("#eee4b7", art(2, -36, -22, 480) + '<div style="left:0;bottom:0;width:408px;height:158px;background:#24482b"></div>' + t(22, 458, 70, SERIF, "#f6edc6", "Trhy") + t(178, 484, 42, SERIF, "#f3c64a", "na náplavce")
        + t(24, 542, 19, GILL, "#f6edc6", "Hrušky, sýry, ryby, květiny, koláče") + t(24, 570, 15, GILL, "#f3c64a", "KAŽDOU SOBOTU 8–14 HODIN", "letter-spacing:2.4px;font-weight:700")))
    # 13 linocuts
    out.append(("#efbd4d", art(5, -70, 84, 520) + '<div style="left:0;top:0;width:408px;height:106px;background:#173c60"></div><div style="left:0;bottom:0;width:408px;height:62px;background:#b92a1c"></div>'
        + t(20, 10, 60, BEBAS, "#ffd97a", "Město na kolejích") + t(22, 72, 17, GILL, "#fff1cd", "Praha v linorytu, sto grafických listů") + t(22, 560, 28, BEBAS, "#fff1cd", "Galerie Vozovna, Střešovice") + t(-20, 564, 18, GILL, "#ffd97a", "st–ne 10–18")))
    # 14 detective novel
    fog = '<defs><radialGradient id="l"><stop offset="0" stop-color="#fffbe0"/><stop offset=".12" stop-color="#ffe88a"/><stop offset=".45" stop-color="#d8a02a" stop-opacity=".45"/><stop offset="1" stop-color="#d8a02a" stop-opacity="0"/></radialGradient><linearGradient id="n" x2="0" y2="1"><stop offset="0" stop-color="#0a1016"/><stop offset="1" stop-color="#28404a"/></linearGradient></defs><rect width="408" height="603" fill="url(#n)"/><path d="M120 200h168l16 210H104z" fill="#0c151b"/><rect x="134" y="222" width="140" height="84" rx="6" fill="#40565b"/><path d="M204 222v84" stroke="#0c151b" stroke-width="6"/><circle cx="204" cy="362" r="150" fill="url(#l)"/><circle cx="204" cy="362" r="19" fill="#fffdf0"/><path d="M150 603L186 410M258 603L222 410" stroke="#d9c98a" stroke-width="5" opacity=".7"/><g fill="#05080b"><path d="M196 603l6-116q-22-10-20-62 2-34 22-38-8-12 0-24-18-2-2-6l6-16h22l6 16q14 4-2 6 8 12 0 24 22 4 24 40 2 50-20 60l8 116h-16l-10-96-8 96z" transform="translate(96 0)"/></g>'
    out.append(("#0a1016", svg(W, H, fog) + t(24, 22, 24, CORMO, "#e9dfb4", "Hedvika Šírová") + t(22, 54, 66, BEBAS, "#ffd75e", "Muž z poslední") + t(22, 116, 66, BEBAS, "#ffd75e", "tramvaje") + t(24, 566, 16, GILL, "#e9dfb4", "NOVÁ DETEKTIVKA") + t(24, 546, 14, GILL, "#9fb0a8", "Nakladatelství Kocour")))
    return [cell(409 * (i % 5) + 1, 604 * (i // 5) + 1, W - 1, H - 1, bg, body) for i, (bg, body) in enumerate(out)]


def small():
    S = [
        ("#f4ead2", mid(12, 34, TW, "#a01f3d", "TANEČNÍ") + mid(50, 14, GILL, "#a01f3d", "pro pokročilé kolena") + svg(160, 226, '<g transform="translate(80 128)" fill="#20222c"><circle cx="-14" cy="-46" r="9"/><circle cx="12" cy="-42" r="8"/><path d="M-24 -34h22l22 6 12 62h-30l-6 24h-10l-2-26-8 26h-8l4-50z"/><path d="M8 -30l26 40 8 26-40 2z" fill="#a01f3d"/></g>') + mid(192, 14, GILL, "#20222c", "Sokolovna Na Baště") + mid(208, 12, GILL, "#a01f3d", "od 2. října, středa 19 h")),
        ("#f6c22e", mid(8, 30, COOP, "#1f3f8a", "Kašpárek") + mid(40, 14, GILL, "#b3201c", "a ztracený dračí zub", "font-weight:700") + svg(160, 226, '<g transform="translate(80 128)"><path d="M-36 -20Q-50 -74 -14 -62Q0 -86 14 -62Q50 -74 36 -20z" fill="#b3201c"/><circle cx="-40" cy="-34" r="7" fill="#fff"/><circle cx="40" cy="-34" r="7" fill="#fff"/><circle cy="-6" r="33" fill="#f7d7ae"/><circle cx="-11" cy="-10" r="4" fill="#111"/><circle cx="11" cy="-10" r="4" fill="#111"/><circle cy="2" r="7" fill="#d8482f"/><path d="M-16 10q16 14 32 0" stroke="#111" stroke-width="3" fill="none"/><path d="M-42 58q6-34 42-32 36-2 42 32z" fill="#1f3f8a"/></g>') + mid(196, 13, GILL, "#1f3f8a", "Loutková scéna Drak a pytel") + mid(211, 12, GILL, "#b3201c", "ne 10.00 a 14.00")),
        ("#111", mid(6, 66, "Impact", "#f2ff2e", "HLUK!") + svg(160, 226, '<path d="M20 100L74 78 60 112 142 92 88 134 116 138 34 180 62 138 28 142z" fill="#ff2f6d"/>') + mid(182, 15, "Impact", "#fff", "TRHLÁ VANA + KRTEK A LIDI") + mid(204, 14, BAHN, "#f2ff2e", "Klub Sklep pá 21 h")),
        ("#e9e2cf", mid(12, 26, "'Courier New'", "#222", "<b>BURZA</b>") + mid(38, 30, "'Courier New'", "#222", "<b>DESEK</b>") + svg(160, 226, '<circle cx="80" cy="128" r="50" fill="#1b1b1b"/><g stroke="#3a3a3a" fill="none"><circle cx="80" cy="128" r="42"/><circle cx="80" cy="128" r="35"/><circle cx="80" cy="128" r="28"/></g><circle cx="80" cy="128" r="18" fill="#d9542b"/><circle cx="80" cy="128" r="3" fill="#e9e2cf"/>') + mid(188, 13, "'Courier New'", "#222", "sobota 9–13, Vršovice") + mid(205, 12, "'Courier New'", "#222", "vstup 30 Kč")),
        ("#c9211e", mid(10, 24, "Playbill", "#ffe9a8", "ŽIŽKOVSKÁ POUŤ") + mid(32, 34, ROCK, "#ffe9a8", "CIRKUS", "font-weight:700") + mid(64, 30, ROCK, "#fff", "Paleček", "font-weight:700") + svg(160, 226, '<path d="M80 98L18 150h124z" fill="#ffe9a8"/><path d="M80 98L52 150h20zM80 98L108 150H88z" fill="#c9211e"/><path d="M22 150h116v36H22z" fill="#fff"/><path d="M36 150h14v36H36zM66 150h28v36H66zM110 150h14v36h-14z" fill="#1c3f86"/><path d="M80 98v-14l14 6z" fill="#fff" stroke="#fff"/>') + mid(196, 14, GILL, "#ffe9a8", "Letná, denně 17 h mimo pondělí")),
        ("#0d1b33", svg(160, 226, '<circle cx="82" cy="112" r="34" fill="#e2a35b"/><ellipse cx="82" cy="112" rx="66" ry="14" fill="none" stroke="#f3dcb4" stroke-width="5" transform="rotate(-18 82 112)"/><path d="M48 106a34 34 0 0 1 68 0" fill="#e2a35b"/><g fill="#fff"><circle cx="22" cy="70" r="1.6"/><circle cx="138" cy="62" r="2"/><circle cx="30" cy="160" r="1.6"/><circle cx="128" cy="164" r="1.4"/><circle cx="58" cy="56" r="1.3"/></g>') + mid(12, 28, BAHN, "#f3dcb4", "Planety") + mid(42, 13, BAHN, "#9cb6de", "přednáška s pozorováním") + mid(186, 14, BAHN, "#f3dcb4", "Hvězdárna Na Kopci") + mid(206, 13, BAHN, "#9cb6de", "čtvrtek 20 h, za jasna")),
        ("#6d1f3a", svg(160, 226, "".join(f'<circle cx="{60+22*(i%3)+11*(i//3%2)}" cy="{96+19*(i//3)}" r="12" fill="{["#a33b63","#8c2f55","#b8517a"][i%3]}"/>' for i in range(11)) + '<path d="M84 88q-4-18 12-26" stroke="#8a9a3a" stroke-width="5" fill="none"/><path d="M92 74q30-18 42 8-26 14-42-8z" fill="#8a9a3a"/>') + mid(10, 38, CORMO, "#f2e2b6", "Vinobraní") + mid(180, 14, GILL, "#f2e2b6", "Vinice Na Svahu, 19. září") + mid(200, 13, GILL, "#d8b56a", "burčák, cimbál, průvod")),
        ("#dfe7df", mid(14, 21, GILL, "#254a3c", "SMÍŠENÝ SBOR") + mid(38, 34, CORMO, "#254a3c", "Vrabčáci") + svg(160, 226, '<g stroke="#254a3c" stroke-width="1.6">' + "".join(f'<path d="M14 {102+9*i}H146"/>' for i in range(5)) + '</g><g fill="#254a3c"><ellipse cx="42" cy="129" rx="7" ry="5"/><path d="M48 128V92h2v36z"/><ellipse cx="74" cy="120" rx="7" ry="5"/><path d="M80 119V84h2v35z"/><ellipse cx="110" cy="111" rx="7" ry="5"/><path d="M116 110V76h2v34z"/></g>') + mid(160, 15, GILL, "#254a3c", "Janáček, Martinů, Eben") + mid(186, 13, GILL, "#254a3c", "kostel sv. Ludmily") + mid(204, 13, GILL, "#a0522d", "neděle 17 h, vstupné dobrovolné")),
        ("#ff7a59", mid(16, 44, BEBAS, "#fff", "Bleší trh") + svg(160, 226, '<g transform="translate(80 126)" fill="#40203b"><ellipse rx="36" ry="24"/><circle cx="34" cy="-8" r="14"/><path d="M-24 18l-16 26M-8 22l-6 30M12 22l4 30M26 14l22 22" stroke="#40203b" stroke-width="5"/><circle cx="39" cy="-11" r="3" fill="#fff"/><path d="M44 -18l16-14M38 -21l8-18" stroke="#40203b" stroke-width="3"/></g>') + mid(188, 14, GILL, "#40203b", "Staré věci, noví páni.", "font-weight:700") + mid(207, 13, GILL, "#fff", "každou neděli 7–13")),
        ("#fff", '<div style="left:0;top:0;width:160px;height:44px;background:#1d7a4d"></div>' + mid(12, 22, FRANK, "#fff", "VÝKUP PAPÍRU") + mid(60, 58, HEAVY, "#1d7a4d", "3 Kč") + mid(118, 18, GILL, "#222", "za kilogram") + mid(150, 15, GILL, "#222", "Sběrna Pod Tratí") + mid(172, 14, GILL, "#222", "po–pá 8–17") + '<div style="left:10px;top:198px;width:140px;height:3px;background:#1d7a4d"></div>'),
        ("#f0d9e6", mid(14, 32, CORMO, "#5b2a6e", "Jóga na střeše") + svg(160, 226, '<g transform="translate(80 126)" fill="#5b2a6e"><circle cy="-46" r="11"/><path d="M-12 -32h24l6 40h-36z"/><path d="M-56 26q24-26 56-16 32-10 56 16-28 12-56 4-28 8-56-4z"/><path d="M-12 -30L-42 8l6 6 28-30zM12 -30L42 8l-6 6L8 -16z"/></g>') + mid(178, 15, GILL, "#5b2a6e", "Když neprší. A i když prší.") + mid(202, 13, GILL, "#8a4a9e", "Vinohrady, út a čt 7.30")),
        ("#fdfdf8", mid(14, 26, "Arial Black", "#111", "ZTRATIL SE") + mid(44, 26, "Arial Black", "#c00", "KOCOUR") + svg(160, 226, '<rect x="24" y="78" width="112" height="82" fill="#cfcabb"/><g transform="translate(80 126)" fill="#3a3430"><path d="M-26 -30l4 -14 14 8h16l14-8 4 14q8 26-6 38h-40q-14-12-6-38z"/><circle cx="-10" cy="-14" r="4" fill="#d7e25a"/><circle cx="10" cy="-14" r="4" fill="#d7e25a"/></g>') + mid(168, 13, "Arial", "#111", "Slyší na Mikeš, když chce.") + mid(186, 13, "Arial", "#111", "Naposledy na dvoře č. 14") + mid(206, 13, "Arial", "#111", "<b>Odměna: koláč</b>")),
    ]
    return [cell(4 + 170 * i, 1815, 160, 226, bg, body) for i, (bg, body) in enumerate(S)]


def landscapes():
    w, h = 1022, 481
    L = [
        ("#0c2a22", pic("mug", 470, -150, 780) + '<div style="left:430px;top:0;width:200px;height:481px;background:linear-gradient(90deg,#0c2a22,#0c2a2200)"></div>' + t(48, 40, 27, GILL, "#e2bb62", "PIVOVAR LEDŇÁK", "letter-spacing:9px") + t(44, 84, 150, ROCK, "#fff3d6", "Jedna", "font-weight:700") + t(48, 238, 66, ROCK, "#e2bb62", "a jdeme. Možná.")
            + '<div style="left:0;bottom:0;width:1022px;height:112px;background:#c8342a"></div>' + pic("mug", 470, -150, 780, "clip-path:inset(0 24% 0 24%);opacity:1") + t(48, 386, 72, FRANK, "#fff3d6", "JEDENÁCTKA") + t(398, 402, 23, GILL, "#ffe0b0", "nefiltrovaný ležák") + t(398, 430, 23, GILL, "#ffe0b0", "z Posázaví")),
        ("#d98a5f", pic("sofa", 300, -110, 800) + '<div style="left:300px;top:0;width:260px;height:481px;background:linear-gradient(90deg,#e09469,#e0946900)"></div><div style="left:0;top:0;width:300px;height:481px;background:#e09469"></div>' + t(46, 42, 112, GILL, "#fff6e8", "Lehněte si", "font-weight:700") + t(46, 154, 112, GILL, "#143f3c", "na to.", "font-weight:700")
            + '<div style="left:806px;top:24px;width:190px;height:190px;border-radius:95px;background:#c5281f;transform:rotate(-9deg)"></div>' + t(826, 72, 94, HEAVY, "#fff", "−40<span style='position:static;font-size:42px'>%</span>", "transform:rotate(-9deg)") + '<div style="left:0;bottom:0;width:1022px;height:96px;background:#143f3c"></div>' + t(46, 394, 76, ROCK, "#fff6e8", "Dubek", "font-weight:700") + t(320, 402, 27, GILL, "#f0b48c", "Výprodej pohovek do konce měsíce") + t(320, 436, 23, GILL, "#fff6e8", "Štěrboholy, sjezd 2")),
        ("#2b1b6b", svg(w, h, '<path d="M-60 190a330 230 0 1 1 540 180l-20 96-110-62a330 230 0 0 1-410-214z" fill="#ff5a36"/><path d="M1090 160a250 180 0 1 0-420 132l-14 88 96-46a250 180 0 0 0 338-174z" fill="#ffd23f"/>') + t(64, 96, 188, COOP, "#fff", "Haló?") + t(672, 84, 92, COOP, "#2b1b6b", "Slyším!") + t(536, 360, 108, BEBAS, "#ffd23f", "399 Kč") + t(778, 382, 26, GILL, "#fff", "za všechno") + t(778, 412, 26, GILL, "#fff", "měsíčně") + t(-34, 374, 88, COOP, "#fff", "tón.")),
        ("#bfe0ea", svg(w, h, '<rect y="330" width="1022" height="151" fill="#2f7f9c"/><g fill="#f5efe2"><path d="M470 120h150v230H470zM640 70h170v280H640zM830 150h192v200H830z"/></g><g fill="#c4553a"><path d="M470 120h150v14H470zM640 70h170v14H640zM830 150h192v14H830z"/></g><g fill="#335866">' + "".join(f'<rect x="{x}" y="{y}" width="26" height="34"/>' for bx, by, nx, ny in ((488, 152, 3, 4), (658, 102, 4, 5), (852, 182, 4, 3)) for x in range(bx, bx + 40 * nx, 40) for y in range(by, by + 48 * ny, 48)) + '</g><g fill="#3f8a4d"><circle cx="634" cy="322" r="34"/><circle cx="824" cy="318" r="40"/><circle cx="450" cy="326" r="30"/></g><path d="M430 372q70-16 140 0t140 0 140 0 140 0 140 0" stroke="#8fd0e0" stroke-width="6" fill="none"/><path d="M470 410q70-16 140 0t140 0 140 0 140 0 140 0" stroke="#8fd0e0" stroke-width="5" fill="none" opacity=".6"/>') + t(44, 44, 40, GILL, "#c4553a", "Nové byty Rokytka", "font-weight:700") + t(42, 92, 94, SERIF, "#17394a", "Bydlete") + t(42, 184, 94, SERIF, "#17394a", "u vody.") + t(46, 372, 32, GILL, "#fff", "Od garsonky po rodinný byt", "font-weight:700") + t(46, 412, 27, GILL, "#dff3f7", "Vysočany, 6 minut na metro")),
        ("#c6d83f", pic("bottle", 380, -160, 820) + '<div style="left:380px;top:0;width:220px;height:481px;background:linear-gradient(90deg,#c9da45,#c9da4500)"></div><div style="left:0;top:0;width:380px;height:481px;background:#c9da45"></div>' + t(44, 70, 156, COOP, "#17552b", "Bezinka") + t(52, 238, 52, GILL, "#17552b", "limonáda bez chyby", "font-weight:700") + t(52, 390, 25, GILL, "#17552b", "KVĚT, VODA, CITRON. NIC VÍC.", "letter-spacing:4px;font-weight:700")),
        ("#ffcf1a", svg(w, h, '<path d="M0 0h1022v481H0z" fill="#ffcf1a"/><path d="M700 481L880 0h142v481z" fill="#1c1c1c"/><g transform="translate(832 236) rotate(28)"><rect x="-17" y="-60" width="34" height="290" rx="12" fill="#b9793c"/><path d="M-96 -132h150q44 6 60 40l-26 4q-14-14-34-14v44H-96z" fill="#c9ced2"/><path d="M-96 -132h26v74h-26z" fill="#8f979c"/></g>') + t(40, 34, 146, HEAVY, "#1c1c1c", "Kladivo") + t(44, 186, 62, FRANK, "#c5281f", "STAVEBNINY, KTERÉ MAJÍ") + t(44, 262, 38, GILL, "#1c1c1c", "cement, prkna, barvy i ten jeden šroub", "font-weight:700;transform-origin:0 0;transform:scaleX(.93)") + '<div style="left:0;bottom:0;width:690px;height:96px;background:#c5281f"></div>' + t(44, 402, 52, FRANK, "#fff", "MALEŠICE  po–so 6–18 h")),
        ("#151515", svg(w, h, "".join(f'<rect x="{18+i*20}" y="{240-v}" width="12" height="{2*v}" rx="6" fill="{["#ff3d57","#ff8a3d","#ffd23f","#3ddc97","#3da5ff"][i//10%5]}"/>' for i, v in enumerate([14+int(110*abs(__import__("math").sin(i*.37)*__import__("math").cos(i*.11+.6))) for i in range(50)]))) + '<div style="left:0;top:148px;width:1022px;height:186px;background:#151515d8"></div>' + t(44, 160, 150, BEBAS, "#fff", "Rádio Kostka") + t(-44, 172, 124, BEBAS, "#ffd23f", "107,3") + t(48, 34, 38, GILL, "#fff", "Vstávejte s někým, kdo už je vzhůru.", "font-weight:700") + t(48, 402, 33, GILL, "#bbb", "Ranní směna, všední dny 5.30–9.00")),
        ("#efbd4d", art(5, 520, -20, 502) + '<div style="left:0;top:0;width:520px;height:481px;background:#173c60"></div>' + t(42, 52, 118, BEBAS, "#ffd97a", "Město") + t(42, 158, 118, BEBAS, "#ffd97a", "na kolejích") + t(46, 296, 34, GILL, "#fff1cd", "Praha v linorytu,") + t(46, 334, 34, GILL, "#fff1cd", "sto grafických listů") + t(46, 410, 26, GILL, "#ffd97a", "Galerie Vozovna, Střešovice, st–ne 10–18")),
    ]
    out = [cell(1024 * (i % 2) + 1, 483 * (i // 2) + 1, w, h, bg, body) for i, (bg, body) in enumerate(L)]
    return out


def stickers():
    """Twelve 160 x 104 stickers and slips in a strip under the billboards."""
    S = [
        ("#fff", mid(10, 22, "Arial Black", "#111", "KOUPÍM BYT") + mid(38, 13, "Arial", "#111", "v této ulici, i ke zlobení") + "".join(f'<div style="left:{4+19*i}px;top:60px;width:18px;height:44px;border:1px dashed #999;background:#fff"></div>' for i in range(8))),
        ("#111", mid(18, 46, "Impact", "#fff", "ŽIŽKOV") + mid(72, 18, "Impact", "#e11", "VÍTÁ I VRACÍ")),
        ("#f2e205", mid(14, 32, COOP, "#111", "Včely") + mid(50, 32, COOP, "#111", "taky lidi")),
        ("#1b7f4b", mid(16, 26, BEBAS, "#fff", "Kolo není auto") + svg(160, 104, '<g fill="none" stroke="#fff" stroke-width="4"><circle cx="54" cy="72" r="17"/><circle cx="106" cy="72" r="17"/><path d="M54 72l16-26h26l10 26M70 46l12 26h-28M82 72l14-26"/></g>')),
        ("#e33", mid(20, 30, "Impact", "#fff", "KRTEK A LIDI") + mid(60, 18, "Courier New", "#fff", "nové album „Dírou“")),
        ("#fff", '<div style="left:0;top:0;width:160px;height:26px;background:#0b57a4"></div>' + mid(6, 15, "Arial", "#fff", "<b>INSTALATÉR NONSTOP</b>") + mid(38, 20, "Arial Black", "#0b57a4", "TEČE? JEDU.") + mid(70, 15, "Arial", "#222", "zvoňte u č. 8")),
        ("#7d3cc9", mid(12, 58, "Impact", "#fff", "FAJN") + mid(74, 17, GILL, "#fff", "den, co?")),
        ("#fafafa", svg(160, 104, '<path d="M80 88C20 52 34 14 60 18c12 2 20 14 20 14s8-12 20-14c26-4 40 34-20 70z" fill="#e2264d"/>') ),
        ("#0a0a0a", mid(8, 80, "'Cooper Black'", "#ff7f11", "Bú")),
        ("#ffd9e6", mid(16, 24, "Segoe Print", "#8a1d4a", "Doučím") + mid(48, 24, "Segoe Print", "#8a1d4a", "matematiku") + mid(82, 13, "Arial", "#8a1d4a", "trpělivě")),
        ("#fff", mid(10, 24, FRANK, "#c00", "STĚHOVÁNÍ") + mid(38, 34, FRANK, "#111", "Klavír?") + mid(76, 17, GILL, "#111", "Bratři Tlustí to vynesou")),
        ("#16324f", mid(20, 26, BAHN, "#fff", "slepý mapa") + mid(50, 40, BAHN, "#6fe0ff", "7:42")),
    ]
    S[-1] = ("#16324f", mid(16, 40, BAHN, "#6fe0ff", "7:42") + mid(62, 16, BAHN, "#fff", "už zase nejede"))
    return [cell(4 + 170 * i, 1938, 160, 104, bg, body) for i, (bg, body) in enumerate(S)]


def page(cells, art_dir, fonts):
    css = CSS.replace("ART", art_dir).replace("FONTS", fonts)
    body = "".join(cells).replace("ART/", art_dir + "/")
    return f'<!doctype html><meta charset="utf-8"><style>{css}</style><body>{body}'
