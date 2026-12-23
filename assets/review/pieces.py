"""Texts and pictures of the review catalogue.

  uv run --with pillow python assets/review/pieces.py OUT PICTURES

Copies index.html to OUT and writes OUT/pieces.json with a small copy of every picture that
exists in PICTURES. Run export.py on the same OUT first: it counts the triangles.
"""
import json, shutil, sys
from pathlib import Path
from PIL import Image

here, out, pictures = Path(__file__).resolve().parent, Path(sys.argv[1]), Path(sys.argv[2])
levels = {m["id"]: m["levels"] for m in json.loads((out / "models.json").read_text())}
OWN = "Own model. Lettering and pictures drawn for this game; no real brands."
STREET, ROOF, YARD = ("street", "Street"), ("roof", "Roofs"), ("yard", "Yards and lawns")
SHEET = "Shares the street props' picture sheets. The new half of that sheet adds 5.6 MB of video memory for all street and yard pieces together."
ROOFTEX = "None of its own: it uses the wall and roof scans already loaded."
SHADER = "Drawn with the game's own shader, outside the game."
TESTING = "Not photographed in the game yet."

P = lambda *a, **k: dict(zip(("id", "kind", "name", "text", "facts"), a), **k)
PIECES = [
    P("shelter", STREET, "Glazed stop shelter",
      ["A frame of bronze anodised aluminium with real glass, built in bays of 1.5 m so that every shelter keeps its surveyed length. It has a timetable and tram map, a perforated steel bench with a forgotten coffee, a departure board and a lit poster at the end.",
       "The glass carries dried rain, key scratches, tags and torn notices. Leaves lie on the roof where trees stand near. The strip under the eaves lights up at night, and the glass still breaks when a car hits it."],
      [("Replaces", "The plain grey shelter with two posters"), ("Where", "All 202 mapped shelters, such as Anděl and Klárov"), ("Textures", SHEET), ("Source", OWN)], eye=[-.9, .3, 1.7]),
    P("cabinets", STREET, "Switch cabinets",
      ["Four makes: two of ribbed grey plastic, a green steel one with louvres for the phone network, and a beige one. Each has hinges, swing handles, warning plates, an inventory number and its own history of throw-ups, tags, half-scraped stickers and tape.",
       "Weeds grow along the foot. Someone has left a bottle on one and a cup on another."],
      [("Replaces", "One grey box"), ("Where", "1,050 mapped cabinets across the city"), ("Textures", SHEET), ("Source", OWN)], eye=[-.5, .35, 1.7]),
    P("parking", STREET, "Parking machine",
      ["A steel column with a solar panel, a screen, a keypad with real keys, a card reader, a coin slot and a ticket tray, on a bolted base. The instructions and the zone colours are readable from half a metre."],
      [("Replaces", "A simple column"), ("Where", "1,195 mapped machines in the paid zones"), ("Textures", SHEET), ("Source", OWN)], eye=[.7, .4, -1.9]),
    P("post", STREET, "Post boxes",
      ["The orange box on its post and its sister on a wall: folded lid, sprung flap with a worn lip, lock, collection times and a box number. The horn plate is invented."],
      [("Replaces", "A plain orange box"), ("Where", "833 mapped boxes; those next to a wall hang on it"), ("Textures", SHEET), ("Source", OWN)], eye=[.5, .3, 2]),
    P("lift", ROOF, "Lift houses and masts",
      ["The small house over a lift shaft, with peeling render, a rusty door, a ladder and a felt roof. Some carry a television aerial on guy wires, taller ones a phone mast."],
      [("Replaces", "A bare box"), ("Where", "Flat roofs, wherever the game already put a lift house"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[.6, .3, 1.9]),
    P("machines", ROOF, "Cooling and ventilation",
      ["Cooling units with fans behind wire guards, finned coils and rubber feet; larger air handlers with louvres, doors and round ducts; long square ducts on blocks."],
      [("Replaces", "Plain grey boxes"), ("Where", "Flat roofs of offices, shops and larger houses"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[-.4, .7, 1.9]),
    P("openings", ROOF, "Skylights, hatches and vents",
      ["Vaulted plastic skylights yellowed by the sun, a roof hatch with a railing, louvred shafts and four kinds of vent pipe, one of them a wind turbine."],
      [("Replaces", "Plain boxes and stubs"), ("Where", "Flat roofs across the city"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[-.4, .8, 1.9]),
    P("solar", ROOF, "Solar panels",
      ["Tilted modules with cells, busbars and frames on concrete blocks, with dust along the lower edge and the odd bird dropping."],
      [("Replaces", "Dark tilted sheets"), ("Where", "Flat roofs that already had panels"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[-.5, .8, 1.7]),
    P("carpet", YARD, "Carpet-beating frame",
      ["The bent steel frame that stands behind nearly every Prague block. Paint has gone where carpets rub and rust sits at the foot. Two in five have a woven rug over the bar."],
      [("Replaces", "New; nothing stood there"), ("Where", "Lawns and yards beside blocks of flats and older houses"), ("Textures", SHEET), ("Source", OWN)], eye=[.6, .3, 1.9]),
    P("washing", YARD, "Washing lines",
      ["Two T-shaped posts with four cords, forgotten pegs, and on half of them a wash: bed linen, towels, jeans, shirts hung by the hem, T-shirts and socks."],
      [("Replaces", "New"), ("Where", "Lawns and yards beside houses, off the paths"), ("Textures", SHEET), ("Source", OWN)], eye=[.3, .2, 1.7]),
    P("table", YARD, "Concrete table-tennis table",
      ["A terrazzo slab with a worn green coat, chipped corners and tags, a punched steel net, and a bat and ball left behind."],
      [("Replaces", "New"), ("Where", "Lawns between blocks of six floors and more"), ("Textures", SHEET), ("Source", OWN)], eye=[.9, .7, 1.5]),
    P("play", YARD, "Sandpit and climbing dome",
      ["A concrete sandpit with timber seats, dug-over sand and forgotten toys, and a climbing dome of faded tubes whose rungs are worn bright."],
      [("Replaces", "New"), ("Where", "Lawns between blocks of six floors and more"), ("Textures", SHEET), ("Source", OWN)], eye=[.3, .5, 1.9]),
    P("print", STREET, "Small print, tags and cloth",
      ["One sheet of pictures behind all of the above: timetables, a made-up tram map, warning plates, throw-ups and tags, torn notices, old stickers, leaves, departure boards, a rug and the washing."],
      [("Where", "On the shelters, cabinets, machines, post boxes and washing"), ("Cost", "5.6 MB of video memory, half of one sheet"), ("Source", "Drawn with an image generator for this game; type set by script. All names, numbers and texts are invented.")]),
]
# file in PICTURES (without its ending), name of the button, caption
SHOTS = {p["id"]: [] for p in PIECES}
for line in (here / "pictures.txt").read_text(encoding="utf-8").splitlines():
    if line.strip() and not line.startswith("#"):
        piece, file, name, caption = (v.strip() for v in line.split("|"))
        SHOTS[piece].append((file, name, caption))
(out / "pictures").mkdir(parents=True, exist_ok=True)
hero = None
for p in PIECES:
    p["kind"], p["kindName"] = p["kind"]
    p["pics"] = []
    for file, name, caption in SHOTS[p["id"]]:
        src = next((f for e in (".png", ".jpg") if (f := pictures / (file + e)).exists()), None)
        if not src:
            print("no picture", file)
            continue
        to = out / "pictures" / (file.replace("/", "-") + ".webp")
        if not to.exists() or to.stat().st_mtime < src.stat().st_mtime:
            im = Image.open(src).convert("RGB")
            im.thumbnail((1920, 1920), Image.LANCZOS)
            im.save(to, quality=82, method=6)
        p["pics"].append({"name": name, "src": f"pictures/{to.name}", "cap": caption})
        hero = hero or p["pics"][-1]
    if p["id"] in levels:
        p["levels"] = levels[p["id"]]
        p["facts"].insert(2, ["Triangles", ", ".join(f"{n:,} {k.lower()}" for k, n in p["levels"]) + " as shown here"])
    if not any(c in q["name"] for q in p["pics"] for c in ("Eye", "In the")) and p["id"] != "print":
        p["facts"].append(["Unchecked", TESTING])
text = (here / "lead.txt").read_text(encoding="utf-8").strip()
(out / "pieces.json").write_text(json.dumps({"lead": text, "hero": {"src": hero["src"], "alt": hero["cap"]}, "pieces": PIECES}, ensure_ascii=False, indent=1), encoding="utf-8")
shutil.copyfile(here / "index.html", out / "index.html")
print(len(PIECES), "pieces", sum(len(p["pics"]) for p in PIECES), "pictures", sum(f.stat().st_size for f in out.rglob("*") if f.is_file()) // 1024, "KB")
