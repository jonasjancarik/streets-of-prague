"""The models of the review catalogue: what the game's own mesh banks hold, for a browser.

  uv run --with numpy --with pillow python assets/review/export.py OUT [SAMPLES]

Reads rust/assets/street-props.bin and roof-fittings.bin with their tables, and writes one
OUT/models/<piece>.json per entry of PIECES (meshes in base64 and where each stands), the
prints as OUT/prints.webp and the scanned surfaces as OUT/scans.webp. index.html draws them.
SAMPLES is the folder that the test `write_samples` of sop-world filled with whole fronts; without
it their models stay as they are.
"""
import base64, json, math, re, sys
from pathlib import Path
import numpy as np
from PIL import Image

root = Path(__file__).resolve().parents[2]
out = Path(sys.argv[1])
(out / "models").mkdir(parents=True, exist_ok=True)
read = lambda p: (root / p).read_text(encoding="utf-8")

# --- prints: both poster sheets at half size side by side, the detail cells below at full size.
a, b = (Image.open(root / f"rust/assets/street-ads-{k}.webp").convert("RGBA") for k in "ab")
# The shops' own sheet lies at half size under them.
TALL, SHOPS = 5120 + 2560, 4608
sheet = Image.new("RGBA", (2048, TALL))
shops = Image.open(root / "rust/assets/shop-art-v1.webp").convert("RGBA")
sheet.paste(shops.resize((1024, SHOPS // 2), Image.LANCZOS), (0, 5120))
sheet.paste(a.resize((1024, 1024), Image.LANCZOS), (0, 0))
sheet.paste(b.crop((0, 0, 2048, 2048)).resize((1024, 1024), Image.LANCZOS), (1024, 0))
sheet.paste(b.crop((0, 2048, 2048, 6144)), (0, 1024))
# The graves' lettering and flowers fill the corner beside the shops.
for i in range(8):
    sheet.paste(b.crop((512 * (i % 4), 6144 + 512 * (i // 4), 512 * (i % 4) + 512, 6656 + 512 * (i // 4))), (1024 + 512 * (i % 2), 5120 + 512 * (i // 2)))
# Under them the two rule boards.
sheet.paste(b.crop((0, 7168, 1024, 7680)), (1024, 7168))
sheet.save(out / "prints.webp", quality=84, alpha_quality=90, method=6, exact=True)
scans = Image.open(root / "rust/assets/street-materials-a.webp").convert("RGBA")
scans.convert("RGB").resize((1024, 1024), Image.LANCZOS).save(out / "scans.webp", quality=88, method=6)


def cell(slot, design):
    """print_cell of props.wgsl, on the sheet above."""
    if slot >= 120:
        i = slot - 120
        return 1026 + 512 * (i % 2), 5122 + 512 * (i // 2), 508, 508
    if slot >= 72:
        i = (slot - 72) % 16 + 16 * (slot >= 104)
        return 512 * (i % 4) + 2, 1024 + 512 * (i // 4) + 2, 508, 508
    if slot < 10 or slot >= 50:
        i = 13 + design % 2 if slot == 70 else (design + 5 * (slot % 10)) % 13
        x, y, w, h = 409 * (i % 5) + 2, 604 * (i // 5) + 2, 405, 600
    elif slot < 20:
        i = (design + slot) % 8
        x, y, w, h = 1024 * (i % 2) + 2, 483 * (i // 2) + 2, 1020, 479
    else:
        i = (design + slot) % 12
        x, y, w, h = 4 + 170 * i, (1815 if slot < 40 else 1938), 160, (226 if slot < 40 else 104)
    right = 1024 if 10 <= slot < 20 or 40 <= slot < 50 else 0
    return x / 2 + right, y / 2, w / 2, h / 2


# --- street props
rs = read("rust/crates/sop-world/src/native_bins/street_props/models.rs")
names = re.search(r"ALL: \[Self; \d+\] = \[(.*?)\]", rs).group(1).replace("Self::", "").split(", ")
ranges = [[[int(v) for v in m[k:k + 2]] for k in (0, 2, 4)] for m in re.findall(r"ranges: \[\[(\d+), (\d+)\], \[(\d+), (\d+)\], \[(\d+), (\d+)\]\]", rs)]
bank = (root / "rust/assets/street-props.bin").read_bytes()
split = 20 * int(re.search(r"VERTICES: usize = (\d+)", rs).group(1))
corner = np.dtype([("at", "<i2", 4), ("up", "i1", 4), ("paint", "u1", 4), ("t", "<i2", 2)])
corners, order = np.frombuffer(bank[:split], corner), np.frombuffer(bank[split:], "<u4")
b64 = lambda v: base64.b64encode(np.ascontiguousarray(v).tobytes()).decode()


def packed(p, n, colour, uv, kind, mat, index):
    """kind 0 a material (uv.y its number), 1 a pasted print, 2 one over a whole face, 3 cloth
    cut along its seams, 4 a print, 5 one that is lit, 6 clear glass, 7 whole cloth, 8 leaves,
    9 an inscription (uv.y gilt, white, dark or cut in)"""
    r = float(np.abs(p).max()) or 1
    return {"r": r, "p": b64(np.round(p / r * 32767).astype("<i2")), "n": b64(np.round(n * 127).clip(-127, 127).astype("i1")),
            "c": b64(np.round(np.sqrt(np.clip(colour, 0, 1)) * 255).astype("u1")), "t": b64(np.round(np.clip(uv, 0, 1) * 65535).astype("<u2")),
            "k": b64(np.stack([kind, mat], 1).astype("u1")), "i": b64(index.astype("<u4")), "tris": len(index) // 3}


# The paints of fences, as in props.wgsl.
PAINTS = np.array([(.70, .69, .63), (.030, .105, .058), (.115, .050, .024), (.030, .021, .016), (.56, .48, .32), (.20, .27, .24)])


# And of steel, wherever its wear is below zero.
FIRMS = np.array([(.60, .17, .015), (.62, .36, .02), (.035, .13, .30), (.05, .19, .09), (.30, .31, .30)])

# And of garage doors: old oil paint, and the finish of new ones.
DOORS = np.array([(.27, .25, .20), (.085, .040, .024), (.050, .105, .065), (.20, .22, .22), (.17, .042, .026), (.085, .13, .17), (.42, .37, .25)])
FRESH = np.array([(.66, .66, .63), (.040, .044, .049), (.075, .040, .024), (.36, .37, .37), (.20, .105, .045)])


# And of petrol stations: main colour, pale, accent, ceiling (livery and segment of props.wgsl).
LIVERY = np.array([[(.50, .012, .016), (.80, .80, .77), (.98, .60, .02), (.76, .77, .76)], [(.010, .066, .300), (.80, .80, .77), (.055, .46, .80), (.76, .77, .76)],
                   [(.012, .165, .060), (.80, .80, .77), (.52, .66, .06), (.76, .77, .76)], [(.020, .021, .024), (.80, .80, .77), (.92, .27, .012), (.76, .77, .76)]])


def segment(code, edition):
    place, level = code // 7, edition // 4 % 7 * 20
    prices = (3490 + level, 3410 + level, 3870 + level, 1690 + level // 2)
    litres = 3285
    v, at = prices[min(place // 4, 3)], 3 - place % 4
    if place >= 30:
        v, at = edition // 28 * 2 + (place - 30) // 2 + 1, 1 - (place - 30) % 2
        if at == 1 and v < 10:
            return False
    elif place >= 26:
        v, at = prices[0], 29 - place
    elif place >= 22:
        v, at = litres, 25 - place
    elif place >= 16:
        v, at = (litres * (prices[0] // 10) + 5) // 10, 21 - place
    if at > 2 and v < 10 ** at:
        return False
    return (63, 6, 91, 79, 102, 109, 125, 7, 127, 111)[v // 10 ** at % 10] >> code % 7 & 1 == 1


def wall(w, h, d):
    """A stretch of plain wall for doors to hang on."""
    corners = [((-w, 0, 0), (w, 0, 0), (w, h, 0), (-w, h, 0)), ((-w, h, 0), (w, h, 0), (w, h, -d), (-w, h, -d)), ((w, 0, 0), (w, 0, -d), (w, h, -d), (w, h, 0)), ((-w, 0, -d), (-w, 0, 0), (-w, h, 0), (-w, h, -d)), ((w, 0, -d), (-w, 0, -d), (-w, h, -d), (w, h, -d))]
    p = np.array(corners, float).reshape(-1, 3)
    n = np.repeat([(0, 0, 1), (0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, -1)], 4, 0).astype(float)
    index = np.concatenate([np.array([0, 1, 2, 0, 2, 3]) + 4 * k for k in range(5)])
    k = len(p)
    return packed(p, n, np.tile([.52, .46, .34], (k, 1)), np.tile([0, .92], (k, 1)), np.zeros(k, int), np.full(k, 15), index)


def prop(name, level, design=3):
    start, count = ranges[names.index(name)][level]
    if not count:
        return None
    ids, index = np.unique(order[start:start + count], return_inverse=True)
    v = corners[ids]
    p = v["at"][:, :3] / 32767 * (v["at"][:, 3:] / 32767) * 32
    ident = v["paint"][:, 3].astype(int)
    t = v["t"] / 32767
    kind, mat = np.zeros(len(v), int), np.where(ident > 127, ident - 128, 0)
    colour = (v["paint"][:, :3] / 255) ** 2
    colour[mat == 22] *= PAINTS[int(design) % 6]
    colour[(mat == 12) & (t[:, 1] < 0)] *= FIRMS[int(design) % 5]
    old, fresh = (mat == 25) & (t[:, 1] >= 0), (mat == 25) & (t[:, 1] < 0)
    colour[old] *= DOORS[int(design) % 7]
    colour[fresh] *= FRESH[int(design) % 5]
    mat[old], mat[fresh] = 12, 1
    paint, bars = mat == 28, mat == 29
    colour[paint] *= LIVERY[int(design) % 4][(np.abs(t[paint, 1]) * 4).astype(int).clip(0, 3)]
    if bars.any():
        on = np.array([not b or segment(int(np.floor(abs(y) * 256)), int(design)) for b, y in zip(bars, t[:, 1])])
        index = index.ravel().reshape(-1, 3)
        index = index[on[index].all(1)]
    rough = np.where(paint, .42, np.abs(t[:, 1]))
    mat[mat == 30] = 4
    mat[paint | bars] = 1
    uv = np.column_stack([np.zeros(len(v)), rough])
    for slot in np.unique(ident[ident < 128]):
        s = ident == slot
        x, y, w, h = cell(int(slot), design)
        at = t[s]
        board = slot >= 124 and at[:, 1].min() < 0
        if board:
            x, y, at = 1026 + 512 * (int(slot) - 124), 7170, at + [0, 1]
        if 120 <= slot < 124:  # as fs_prop picks the plate
            down = at[:, 1] % 1
            part = (at[:, 0] > .5) + 2 * (down > .5)
            plate = np.where(slot == 123, 12 + part, (part * 5 + design + slot) % 12)
            plate = np.where((slot < 122) & (at[:, 1] >= 0) & ((plate == 8) | (plate == 9)), plate - 6, plate)
            x, y = 1024 + 512 * (plate // 4 % 2) + 2 + 254 * (plate % 2), 5120 + 512 * (plate // 8) + 2 + 254 * (plate % 4 // 2)
            at, w, h = np.column_stack([at[:, 0] * 2 % 1, down * 2 % 1]), 254, 254
            way = np.where(slot == 123, np.where(part < 2, 3, 0), slot - 120)
            mat[s] = np.where(slot == 122, 3, np.where((way == 1) & (colour[s] @ [.3, .55, .15] > .13), 2, way))
        uv[s] = np.column_stack([(x + np.clip(at[:, 0], 0, 1) * w) / 2048, (y + np.clip(at[:, 1], 0, 1) * h) / TALL])
        kind[s] = 9 if 120 <= slot < 124 else 1 if board else 8 if slot >= 104 else 3 if slot == 87 else 7 if slot == 103 else 5 if slot == 83 or slot < 10 or 50 <= slot < 60 else 2 if slot >= 88 else 1 if slot >= 72 else 4
    if name in ("ShelterGlass", "ShelterGlassTagged", "ShelterGlassMarked", "ShelterGlassPapered", "ShelterRoofGlass", "ShelterRoofLeaves", "GreenhouseGlass", "PoolWater"):
        kind[(mat == 21)] = 6
    m = packed(p, v["up"][:, :3] / 127, colour, uv, kind, mat, index.ravel())
    if "Glass" in name or name in ("ShelterRoofLeaves", "PoolWater"):
        m["glass"] = 1
    elif names.index("BedRoses") <= names.index(name) < names.index("GarageBoards"):
        m["glass"] = 2
    return m


# --- roof fittings
tb = read("rust/crates/sop-render/src/roof_fittings/table.rs")
nv = int(re.search(r"VERTICES: usize = (\d+)", tb).group(1))
kinds = {m[4]: [[int(m[0]), int(m[1])], [int(m[2]), int(m[3])]] for m in re.findall(r"\[\[(\d+), (\d+)\], \[(\d+), (\d+)\]\], // (\w+)", tb)}
raw = (root / "rust/assets/roof-fittings.bin").read_bytes()
fit = np.dtype([("anchor", "<f2", 4), ("offset", "<f2", 4), ("n", "i1", 4), ("mat", "u1", 4)])
fv, fi = np.frombuffer(raw[:nv * 24], fit), np.frombuffer(raw[nv * 24:], "<u2")
lin = lambda h: tuple(((v / 255 + 0.055) / 1.055) ** 2.4 if v > 10 else v / 255 / 12.92 for v in (h >> 16, h >> 8 & 255, h & 255))
# Of each roof material: the nearest one of the props with its number, and a colour (None: the tint's).
LIKE = {0: (15, .9, None), 1: (4, .9, 0x8C877C), 2: (15, .8, 0x9A5A40), 3: (2, .45, 0x9A9D9C), 4: (4, .9, 0x1C1A18), 5: (2, .5, 0x8A8D8E), 6: (7, .8, 0x7C6A52), 7: (12, .8, 0x6A4A38), 8: (3, .1, 0x1C2428), 9: (1, .5, None),
        10: (1, .5, None), 11: (19, .9, 0x26262A), 12: (1, .55, None), 13: (4, .9, None), 14: (5, .35, 0xC9C6B8), 15: (3, .1, 0x141D33), 16: (5, .5, 0x2A2C2C), 17: (1, .5, None), 18: (2, .5, 0x6E7273), 19: (5, .5, 0xBAB7A8), 20: (4, .5, 0xD9B32A)}


def fitting(kind, level, size, tint, parts):
    start, count = kinds[kind][level]
    ids, index = np.unique(fi[start:start + count], return_inverse=True)
    v = fv[ids]
    anchor, offset, h = v["anchor"].astype(float), v["offset"].astype(float), size[2]
    p = np.column_stack([anchor[:, 0] * size[0] / 2 + offset[:, 0], offset[:, 1] + np.where((anchor[:, 1] > .5) & (anchor[:, 1] < 1.5), h, 0), anchor[:, 2] * size[1] / 2 + offset[:, 2]])
    part = np.round(anchor[:, 3]).astype(int)
    keep = np.isin(part, [0, *parts])
    tri = index.reshape(-1, 3)
    tri = tri[keep[tri].all(1)]
    m = v["mat"][:, 0].astype(int)
    colour = np.array([lin(LIKE[k][2] if LIKE[k][2] is not None else tint) for k in m]) * (0.55 + 0.45 * np.clip(offset[:, 3:], 0, 1))
    uv = np.column_stack([np.zeros(len(v)), [LIKE[k][1] for k in m]])
    return packed(p, v["n"][:, :3] / 127, colour, uv, np.zeros(len(v), int), np.array([LIKE[k][0] for k in m]), tri.ravel())


shelter = [(n, x, 0, 0, 0) for x, frame, glass, roof in ((-2.25, "ShelterBay", "ShelterGlass", "ShelterRoofGlass"), (-.75, "ShelterBayWorn", "ShelterGlassTagged", "ShelterRoofLeaves"), (.75, "ShelterBay", "ShelterGlass", "ShelterRoofGlass"), (2.25, "ShelterBayWorn", "ShelterGlass", "ShelterRoofLeaves")) for n in (frame, glass, roof)]
shelter += [("ShelterEnd", 3, 0, 0, 0), ("ShelterBench", .4, 0, -.4, 0), ("ShelterTimes", -2.25, 0, 0, 0), ("ShelterBoard", -1.4, 0, .45, 90), ("ShelterCase", 2.85, 0, .1, 90)]


def front(bay, post, gate, paint):
    """A bay, a wicket, a bay, the gate for the car and one more bay."""
    at = [("Fence" + bay, -5.475), ("Post" + post, -2.875), ("Wicket" + gate, -2.2), ("Fence" + bay, -1.525), ("Post" + post, 1.075), ("Gate" + gate, 2.675), ("Fence" + bay, 4.275), ("Post" + post, 6.875)]
    return [(n, x - .7, 0, 0, 0, paint) for n, x in at]


W, G, L, N = 0xC9CBC8, 0x9B9FA1, 0xCDC6B8, 0x22304A
PIECES = {
    "shelter": shelter,
    "cabinets": [("Cabinet", -1.65, 0, 0, 0), ("CabinetSilver", -.55, 0, 0, 0), ("CabinetTelecom", .55, 0, 0, 0), ("CabinetBlue", 1.65, 0, 0, 0)],
    "parking": [("ParkingMachine", 0, 0, 0, 180)],
    "post": [("PostBox", -.45, 0, 0, 180), ("WallPostBox", .45, 0, 0, 0)],
    "lift": [(("LIFT", (3.8, 4.2, 2.7), L, (1, 3)), -2.6, 0, 0, 0), (("LIFT", (3.2, 3.6, 2.5), 0xB3AFA6, (2, 5)), 2.6, 0, 0, 0)],
    "machines": [(("UNIT", (2.1, 1.05, 1.25), W, (2,)), -2.6, 0, .9, 0), (("UNIT", (1.1, 1.05, 1.15), W, (1,)), -.8, 0, .9, 0), (("HANDLER", (3.2, 2.1, 1.6), G, (1, 2)), 1.8, 0, .2, 0), (("DUCT", (4, .5, .5), G, ()), -1.5, 0, -1.2, 0)],
    "openings": [(("SKYLIGHT", (4.5, 1.2, .32), 0x8D9091, ()), 0, 0, 1.3, 0), (("HATCH", (1.1, 1.2, .55), G, (1,)), -1.6, 0, -.7, 0), (("KERB", (.9, 1.2, .8), G, ()), .2, 0, -.7, 0)]
    + [(("VENT", (.3, .3, .5), 0x6E7174, (k,)), 1.0 + .5 * k, 0, -.7, 0) for k in (1, 2, 3, 4)],
    "solar": [(("SOLAR", (1, 1.6, .52), N, ()), k - 2.5, 0, z, 0) for z in (1.2, -1.2) for k in range(6)],
    "carpet": [("CarpetFrameRug", 0, 0, 0, 0), ("CarpetFrame", 0, 0, -2, 0)],
    "washing": [("Laundry", 0, 0, 0, 0), ("WashingLines", 0, 0, -3, 0)],
    "table": [("ConcreteTable", 0, 0, 0, 0)],
    "play": [("Sandpit", -2.1, 0, 0, 0), ("ClimbingDome", 2.1, 0, 0, 0)],
    "fence-brick": front("Brick", "Brick", "Laths", 0),
    "fence-clinker": front("Clinker", "Clinker", "Laths", 1),
    "fence-slim": front("Slim", "Slim", "Laths", 3),
    "fence-bars": front("Bars", "Bars", "Iron", 0),
    "fence-iron": front("Iron", "Plaster", "Iron", 0),
    "fence-stone": front("Stone", "Stone", "Laths", 0),
    "fence-mesh": front("Mesh", "Tube", "Iron", 0),
    "fence-frame": front("Frame", "Frame", "Frame", 3),
    "fence-block": front("Block", "Block", "Planks", 2),
    "borders": [("BedRoses", -4.05, 0, 0, 180), ("BedSummer", -1.35, 0, 0, 180), ("BedShade", 1.35, 0, 0, 180), ("BedEvergreen", 4.05, 0, 0, 180)],
    "climbers": [(n, x - 2.6, 0, 0, 0, 3) for n, x in (("PostSlim", 0), ("FenceSlim", 0), ("Ivy", 0), ("PostSlim", 2.6), ("FenceSlim", 2.6), ("ClimbingRose", 2.6), ("PostSlim", 5.2))],
    "conifers": [("Thuja", x, 0, 0, a) for x, a in ((-1.9, 0), (-.95, 70), (0, 200), (.95, 140), (1.9, 290))],
    "rockery": [("Rockery", 0, 0, 0, 0)],
    "rhododendron": [("Rhododendron", 0, 0, 0, 0)],
    "letterbox": [("PostSlim", -1.3, 0, 0, 0), ("FenceSlim", -1.3, 0, 0, 0, 3), ("LetterBox", -1.3, 0, 0, 0), ("PostSlim", 1.3, 0, 0, 0)],
    "sheds": [("Shed", -4, 0, 0, 0), ("ShedGreen", 0, 0, 0, 0), ("ShedGrey", 4, 0, 0, 0)],
    "greenhouse": [("Greenhouse", 0, 0, 0, 0), ("GreenhouseGlass", 0, 0, 0, 0)],
    "trampoline": [("Trampoline", 0, 0, 0, 0)],
    "pool": [("Pool", 0, 0, 0, 0), ("PoolWater", 0, 0, 0, 0)],
    "garages": [(("WALL", (5.9, 2.5, .6)), 0, 0, 0, 0)] + [(n, 2.95 * k - 4.42, 0, .01, 0, d) for k, (n, d) in enumerate((("GarageBoards", 1), ("GarageSheet", 2), ("GarageZinc", 3), ("GarageBoards", 6)))]
    + [("GarageEaves", 2.95 * k - 4.42, 2.5, .01, 0, 1) for k in range(4)] + [("GarageSpout", x, 0, .01, 0, 1) for x in (-5.85, .03)],
    "garage-tags": [(("WALL", (4.4, 2.5, .6)), 0, 0, 0, 0)] + [(n, 2.95 * k - 2.95, 0, .01, 0, 3) for k, n in enumerate(("GarageZincFirst", "GarageZincTags", "GarageZincSecond"))] + [("GarageEaves", 2.95 * k - 2.95, 2.5, .01, 0, 4) for k in range(3)],
    "garage-new": [(("WALL", (4.4, 2.6, .6)), 0, 0, 0, 0), ("GarageSections", -2.9, 0, .01, 0, 0), ("GarageSections", 0, 0, .01, 0, 4), ("GarageRibbed", 2.9, 0, .01, 0, 2)],
    "yard-doors": [(("WALL", (3.6, 2.7, .6)), 0, 0, 0, 0), ("YardDoor", -2.7, 0, .01, 0, 2), ("YardWindow", -1.3, 1.12, .01, 0, 2), ("PowerDoor", 1.6, 0, .01, 0, 5)],
    "goal": [("GoalFull", 0, 0, 0, 0)],
    "catch": [("CatchNetLamp", -8, 0, 0, 0), ("CatchNet", 0, 0, 0, 0), ("CatchNet", 8, 0, 0, 0), ("CatchPost", 12, 0, 0, 0), ("GoalFull", 0, 0, 4.5, 0)],
    "goals": [("GoalBanded", -4, 0, 0, 0), ("GoalTorn", 0, 0, 0, 0), ("GoalBare", 4, 0, 0, 0)],
    "hoops": [("GoalHoop", -3.2, 0, 0, 0), ("HoopPost", .4, 0, 0, 0), ("HoopChain", 3.2, 0, 0, 0)],
    "tennis": [("TennisNet", 0, 0, 0, 0), ("UmpireChair", 7.3, 0, 0, -90)] + [("CourtFenceSheet" if abs(k) > 0 else "CourtFence", 3 * k, 0, -3.5, 0) for k in (-2, -1, 0, 1, 2)] + [("CourtPost", 7.5, 0, -3.5, 0)],
    "volley": [("VolleyNet", 0, 0, 0, 0)],
    "dugout": [("Dugout", 0, 0, 0, 0)],
    "graves-new": [("GravesModern", -2.9, 0, 0, 0), ("GravesModernSecond", 2.9, 0, 0, 0, 7)],
    "graves-old": [("GravesMixed", -2.9, 0, 0, 0), ("GravesOld", 2.9, 0, 0, 0, 5)],
    "graves-jewish": [("GravesJewish", -2.9, 0, 0, 0), ("GravesOldJewish", 3.1, 0, 0, 0, 6)],
    "tombs": [("TombPortal", -4.3, 0, 0, 0), ("TombChapel", 0, 0, 0, 0), ("TombWall", 4.4, 0, 0, 0)],
    "water-point": [("WaterPoint", -1.4, 0, 0, 0), ("GraveWaste", 2.1, 0, 0, 0)],
    "play-tower": [("PlayTower", -.5, 0, -1, 0)],
    "play-house": [("PlayHouse", 0, 0, -.6, 0)],
    "play-swings": [("PlaySwing", -2.3, 0, 0, 0, 1), ("PlayNest", 2.3, 0, 0, 0, 3)],
    "play-riders": [("PlayHorse", -.65, 0, 0, 20, 1), ("PlayCar", .7, 0, 0, -15, 2)],
    "play-round": [("PlaySeesaw", 0, 0, -2.4, 0, 1), ("PlayRoundabout", -1.7, 0, .8, 0, 0), ("PlaySpinner", 1.8, 0, .4, 0, 1)],
    "play-climb": [("PlayLogs", -3.6, 0, 0, 0, 1), ("PlayPyramid", 3.3, 0, 0, 20, 1)],
    "play-fence": [("PlayFence", x, 0, 0, 0, 1) for x in (-2.6, 1.6, 3.6)] + [("PlayGate", -.5 - .5, 0, 0, 0, 1), ("PlayPost", 4.6, 0, 0, 0, 1), ("PlayRules", 1.5, 0, -.5, 0, 1)],
    "gym": [("GymBars", -1.6, 0, 0, 0, 0), ("GymWalker", 3.2, 0, .9, 20, 0), ("GymPress", 3.4, 0, -1.5, 50, 0), ("GymRules", 2.6, 0, 2.6, 0, 0)],
    "fuel-pump": [("FuelIsland", 0, 0, 0, 0, 0), ("FuelColumn", 0, 0, 0, 0, 0), ("FuelPump", -1.75, 0, 0, 0, 0), ("FuelPump", 1.75, 0, 0, 0, 28), ("FuelBin", .74, 0, 0, 0, 0),
                  ("FuelGuard", -2.93, .15, 0, 0, 0), ("FuelGuard", 2.93, .15, 0, 0, 0)] + [("FuelSlab", 4 * i, -.01, 4 * j, 0, 3 + i + 2 * j) for i in (-.5, .5) for j in (-.5, .5)],
    "fuel-roof": [("FuelTotem", 4.6, 0, 1.2, 0, 1), ("FuelVents", -4.4, 0, -1.6, 0, 1), ("FuelAir", -4.2, 0, 1.2, 0, 1), ("FuelFillers", 5.2, 0, -1.8, 0, 1), ("FuelColumn", 0, 0, 0, 0, 1), ("FuelShaft", 0, 3, 0, 0, 1), ("FuelSignSever", .8, 4.45, 2.5, 0, 1)]
    + [("FuelSoffit", .96 * i, 4, .96 * j, 0, 1) for i in range(-2, 3) for j in range(-2, 3)] + [("FuelLamp", 1.3 * i, 4, 1.3 * j, 0, 1) for i in (-1, 1) for j in (-1, 1)]
    + [("FuelFascia", x + 1.2 * k * c, 4.9, z + 1.2 * k * d, turn, 1) for x, z, c, d, turn in ((0, 2.4, 1, 0, 0), (2.4, 0, 0, 1, 90), (0, -2.4, 1, 0, 180), (-2.4, 0, 0, 1, -90)) for k in (-1, 1)],
    "growing": [("GardenBeds", -1.6, 0, 0, 0), ("Woodpile", 1.9, 0, 0, 0)],
}
# Of each surface of a façade: the nearest material of the props, its roughness and a fixed colour.
WALL = {0: (15, .92, None), 1: (15, .92, None), 2: (15, .9, None), 10: (15, .92, None), 3: (4, .85, (.50, .46, .38)), 4: (4, .85, (.30, .29, .28)), 11: (1, .45, None), 12: (1, .9, None), 13: (1, .5, None),
        5: (1, .5, (.16, .08, .05)), 6: (2, .3, (.55, .38, .12)), 8: (5, .5, (.03, .03, .032)), 15: (2, .45, (.42, .43, .44))}


def whole(v):
    """A whole front as the game builds it."""
    t = v[:, :3].reshape(-1, 3, 3)
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    n = np.repeat(n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9), 3, 0)
    surface = np.rint(v[:, 8]).astype(int)
    paper = (surface == 13) & (v[:, 9] < 0)
    mat, rough, colour = np.full(len(v), 3), np.full(len(v), .08), np.full((len(v), 3), .02)
    for k, (m, r, c) in WALL.items():
        s = surface == k
        mat[s], rough[s], colour[s] = m, r, v[s, 3:6] if c is None else c
    colour *= np.clip(v[:, 7:8], .35, 1)
    uv = np.column_stack([np.zeros(len(v)), rough])
    uv[paper] = np.column_stack([v[paper, 3] / 2, (5120 + v[paper, 4] * (SHOPS + 960) / 2) / TALL])
    colour[paper] = .02
    p = v[:, :3] - [(t[..., 0].min() + t[..., 0].max()) / 2, 0, 0]
    rows, index = np.unique(np.round(np.column_stack([p, n, colour, uv, paper, mat]), 4), axis=0, return_inverse=True)
    m = packed(*(rows[:, a:b] for a, b in ((0, 3), (3, 6), (6, 9), (9, 11))), rows[:, 11].astype(int), rows[:, 12].astype(int), index.ravel())
    return {"meshes": [m], "at": [[0, 0, 0, 0, 0]], "tris": m["tris"]}


def samples(piece, path):
    v = np.fromfile(path, "<f4").reshape(-1, 12).astype(float)
    if piece == "slope":
        return {"levels": [{"name": "Close", **whole(v)}]}
    # Shops of one to five windows, each with its own place in the row and drawn from behind.
    v = v.reshape(-1, 3, 12)[:, ::-1]
    row = -v[:, 0, 0] - v[:, 0, 10]
    start = np.sort(row)
    row = np.searchsorted(start[1:][np.diff(start) > 1], row, "right")
    return {"levels": [{"name": n, **whole(v[row == k].reshape(-1, 12))} for n, k in zip(("One window", "Two", "Three", "Four", "Five"), np.unique(row))]}


info = {}
for piece, placed in PIECES.items():
    levels = []
    for level in range(3):
        meshes, seen, where = [], {}, []
        for i, (what, x, y, z, turn, *paint) in enumerate(placed):
            design = paint[0] if paint else 3 + 5 * i if what != "ShelterCase" else 3
            key = (what, design if paint or isinstance(what, str) and what in ("ShelterCase", "Cabinet", "CabinetSilver") else 0)
            if key not in seen:
                m = prop(what, level, design) if isinstance(what, str) else wall(*what[1]) if what[0] == "WALL" else (fitting(what[0], min(level, 1), what[1], what[2], what[3]) if level != 1 else None)
                if m is None:
                    # No middle one: the full model serves there.
                    m = prop(what, 0, design) if isinstance(what, str) else None
                seen[key] = None if m is None else len(meshes)
                if m is not None:
                    meshes.append(m)
            if seen[key] is not None:
                where.append([seen[key], x, y, z, turn])
        if meshes:
            levels.append({"name": ("Close", "Middle", "Far")[level], "meshes": meshes, "at": where, "tris": sum(meshes[k]["tris"] for k, *_ in where)})
    if len(levels) == 3 and levels[1]["tris"] == levels[0]["tris"]:
        levels.pop(1)
    text = json.dumps({"levels": levels}, separators=(",", ":"))
    (out / "models" / f"{piece}.json").write_text(text)
    info[piece] = {"levels": [[l["name"], l["tris"]] for l in levels], "kb": len(text) // 1024}
    print(piece, info[piece])
for piece, name in (("shops", "shops"), ("slope", "slope")):
    file = out / "models" / f"{piece}.json"
    if len(sys.argv) > 2:
        file.write_text(json.dumps(samples(piece, Path(sys.argv[2]) / f"{name}.bin"), separators=(",", ":")))
    if file.exists():
        info[piece] = {"levels": [[l["name"], l["tris"]] for l in json.loads(file.read_text())["levels"]], "kb": file.stat().st_size // 1024}
        print(piece, info[piece])
(out / "models.json").write_text(json.dumps([{"id": k, **v} for k, v in info.items()]))
