"""The cast-iron grate round a street tree, for the native game's near view.

  uv run --with numpy python assets/furniture/grate.py

Rings of slots round a small opening, square outside, in two halves, as along Nádražní at
Anděl. Written into rust/assets/furniture-paving-v2.bin with the rest of v1 (the paving
stones, and the overhead view's plain square); the counts are in
rust/crates/sop-render/src/furniture_bins/paving.rs. A vertex is 11 floats: place, normal,
linear colour, place in the furniture atlas. The origin is 4 cm under the paving.
"""
import hashlib, json, math
from pathlib import Path
import numpy as np

ASSETS = Path(__file__).resolve().parents[2] / "rust/assets"
HALF, FRAME, HOLE = .6, .565, .215
TOP, SLOT = .050, .0415
IRON = (.9189, .1299)  # the atlas's plain spot
linear = lambda h: np.array([((c / 255 + .055) / 1.055) ** 2.4 for c in bytes.fromhex(h)])
CAST, WORN, RUST, DARK, SOIL = map(linear, ("44423d", "65635c", "5a4636", "131211", "4d3f31"))
noise = np.random.default_rng(1869)
out = []


def face(points, colour, uv=None, up=(0, 1, 0)):
    """A quad or triangle, seen from above."""
    p = [np.array(q, float) for q in points]
    n = np.cross(p[1] - p[0], p[2] - p[0])
    if n @ np.array(up) < 0:
        p, uv, n = p[::-1], uv and uv[::-1], -n
    n /= np.linalg.norm(n)
    for t in ((0, 1, 2), (0, 2, 3))[:len(p) - 2]:
        out.extend([*p[k], *n, *colour, *(uv[k] if uv else IRON)] for k in t)


at = lambda a, r, y: (r * math.cos(a), y, r * math.sin(a))
def tone(r):
    """Worn bright where feet pass, rusty at the trunk."""
    c = CAST + (WORN - CAST) * min(1, max(0, (r - .25) / .4)) * noise.uniform(.2, 1)
    return c + (RUST - c) * noise.uniform(0, .5) * max(0, 1 - (r - HOLE) / .35)


# What lies under the slots, and the soil in the opening.
face([(-HALF, SLOT - .0005, -HALF), (HALF, SLOT - .0005, -HALF), (HALF, SLOT - .0005, HALF), (-HALF, SLOT - .0005, HALF)], DARK)
ring = [2 * math.pi * k / 24 for k in range(25)]
ground = lambda a, r: (.499 + r / .22 * .489 * math.cos(a), .6299 + r / .22 * .106 * math.sin(a))
for a, b in zip(ring, ring[1:]):
    face([(0, SLOT + .001, 0), at(a, .213, SLOT + .001), at(b, .213, SLOT + .001)], SOIL, [ground(0, 0), ground(a, .22), ground(b, .22)])


def bar(a, b, r, w, colour):
    """A piece of a ring, its edge towards the trunk bevelled so that it catches the light."""
    face([at(a, r, TOP), at(b, r, TOP), at(b, r + w, TOP), at(a, r + w, TOP)], colour)
    face([at(a, r - .004, SLOT), at(b, r - .004, SLOT), at(b, r, TOP), at(a, r, TOP)], colour * .55)


# The rings, four quarters between the ribs, cut off by the frame in the corners.
PITCH, WIDE = .042, .026
r = HOLE
while r < FRAME * math.sqrt(2) - .05:
    cut = math.acos(min(1, FRAME / r))
    steps = max(2, round((math.pi / 2 - 2 * cut) * (5 if r < FRAME else 6)))
    for quarter in range(4):
        edge = [quarter * math.pi / 2 + cut + (math.pi / 2 - 2 * cut) * k / steps for k in range(steps + 1)]
        colour = tone(r)
        for a, b in zip(edge, edge[1:]):
            bar(a, b, r, WIDE, colour)
    r += PITCH
# Eight ribs hold them; the frame; the joint between the halves.
for k in range(8):
    a = k * math.pi / 4
    c, s, far = math.cos(a), math.sin(a), FRAME / max(abs(math.cos(a)), abs(math.sin(a)))
    side = lambda q, d: (q * c - d * s, TOP + .0004, q * s + d * c)
    face([side(HOLE, -.013), side(far, -.013), side(far, .013), side(HOLE, .013)], tone(.45))
for k in range(4):
    turn = lambda x, y, z: ((x, y, z), (-z, y, x), (-x, y, -z), (z, y, -x))[k]
    colour = tone(.5)
    face([turn(-HALF + .006, TOP + .001, -HALF + .006), turn(HALF - .006, TOP + .001, -HALF + .006), turn(FRAME, TOP + .001, -FRAME), turn(-FRAME, TOP + .001, -FRAME)], colour)
    face([turn(-HALF, .042, -HALF), turn(HALF, .042, -HALF), turn(HALF - .006, TOP + .001, -HALF + .006), turn(-HALF + .006, TOP + .001, -HALF + .006)], colour * 1.25)
for side in (-1, 1):
    x = sorted((side * HOLE, side * HALF))
    face([(x[0], TOP + .0015, -.002), (x[1], TOP + .0015, -.002), (x[1], TOP + .0015, .002), (x[0], TOP + .0015, .002)], DARK)

old = (ASSETS / "furniture-paving-v1.bin").read_bytes()
meta = json.loads((ASSETS / "furniture-paving-v1.json").read_text())
stones, was = (meta["meshes"][k]["count"] * 44 for k in (0, 1))
new = np.array(out, "<f4")
data = old[:stones] + new.tobytes() + old[stones + was:]
meta["meshes"][1].update(count=len(new), bounds=[new[:, :3].min(0).tolist(), new[:, :3].max(0).tolist()])
meta.update(bytes=len(data), sha256=hashlib.sha256(data).hexdigest(), source_hashes={"assets/furniture/grate.py": hashlib.sha256(Path(__file__).read_text(encoding="utf8").encode()).hexdigest(), "furniture-paving-v1.bin": meta["sha256"]})
(ASSETS / "furniture-paving-v2.bin").write_bytes(data)
(ASSETS / "furniture-paving-v2.json").write_text(json.dumps(meta, indent=2) + "\n", newline="\n")
print(len(new), "vertices of the grate;", len(data), "bytes")
