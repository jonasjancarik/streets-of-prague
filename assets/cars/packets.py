"""Read the packed close street bodies in rust/assets, as the native game does.

Thirteen floats a vertex: position, normal, linear colour, hinge (x, z, tag) and the paint
word. preview_street.py and kit.py share this.
"""

import gzip
import json
import struct
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
CLASSES = "hatch sedan suv van coupe estate taxi pickup mini mpv smallvan classic".split()
OLD = ["hatch_old", "estate_old"]  # the second bodies in street-old-v1, in its order


def packets(old=False):
    """(description, bytes, offset of the geometry) for every class, or for the older hatch."""
    for name in ("street-old-v1",) if old else ("street-road-v1", "street-extra-v1"):
        raw = gzip.open(ROOT / f"rust/assets/{name}.bin.gz").read()
        size = struct.unpack_from("<I", raw, 12)[0]
        meta = json.loads(raw[64 : 64 + size])
        for body in meta["bodies"]:
            yield body, raw, 64 + size
    if old:
        return
    for kind in ("sedan", "coupe"):
        raw = gzip.open(ROOT / f"rust/assets/formed-{kind}-v1.bin.gz").read()
        size, n, m = struct.unpack_from("<3I", raw, 12)
        body = json.loads(raw[64 : 64 + size])
        body.update({"class": kind, "vertex_count": n, "index_count": m, "vertex_offset": 0, "index_offset": n * 52})
        yield body, raw, 64 + size


def geometry(body, raw, base):
    """Vertices (n, 13), triangles (m, 3) and how many of the triangles are opaque."""
    n, m = body["vertex_count"], body["index_count"]
    v = np.frombuffer(raw, "<f4", n * 13, base + body["vertex_offset"]).reshape(n, 13)
    index = np.frombuffer(raw, "<u4", m, base + body["index_offset"]).reshape(-1, 3)
    return v, index, body["groups"][0]["count"] // 3
