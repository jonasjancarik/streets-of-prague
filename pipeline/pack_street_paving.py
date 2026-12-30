"""Compatibility data for the already published maps, without rebuilding terrain.

Newly assembled tiles include the partition and laying data directly. For older
maps index each independent patch by the original road geometry. Most points in
the new rings are consecutive points of the old survey, so store these as runs.
Only the selected tile is inflated by sop-world/src/street_paving.rs.

    uv run pack_street_paving.py ../.codex-attachments/native-beta-1fc762a18d6a/praha_now \
        ../public/data/praha_now ../public/data/centrum_now ../public/data/ujezd_now
"""

import argparse
import hashlib
import json
import struct
import zlib
from pathlib import Path

from street_paving import Paving


OUT = Path(__file__).resolve().parents[1] / "rust/assets/street-paving-v1.bin"


def original(tile):
    """Canonical geometry with ring boundaries, in 10 µm units."""
    data = bytearray(struct.pack("<ii", tile["i"], tile["j"]))
    points = []
    for kind in ("road", "sett"):
        polys = tile["roads"].get(kind, [])
        data.extend(struct.pack("<I", len(polys)))
        for poly in polys:
            data.extend(struct.pack("<I", len(poly)))
            for ring in poly:
                data.extend(struct.pack("<I", len(ring)))
                for x, y in ring:
                    data.extend(struct.pack("<ii", round(x * 100000), round(y * 100000)))
                    points.append((x, y))
    return hashlib.sha256(data).digest()[:16], points


def patch(tile, result):
    key, points = original(tile)
    old = len(points)
    indices = {p: i for i, p in enumerate(points)}

    def runs(ring):
        out = []
        for pt in ring:
            p = tuple(pt)
            i = indices.setdefault(p, len(points))
            if i == len(points):
                points.append(p)
            if out and i == out[-1][0] + out[-1][1]:
                out[-1][1] += 1 if out[-1][1] > 0 else -1
            elif out and i == out[-1][0] - 1 and out[-1][1] == 1:
                out[-1][1] = -2
            else:
                out.append([i, 1])
        return out

    entry = {"paving": result.get("streetPaving", {"lay": [], "joints": []})}
    if "roads" in result:
        entry["roads"] = {name: [[runs(r) for r in p] for p in polys] for name, polys in result["roads"].items()}
        entry["added"] = points[old:]
    encoded = json.dumps(entry, separators=(",", ":"), allow_nan=False).encode()
    if len(encoded) > 256 * 1024:
        raise ValueError(f"oversized paving patch at {tile['i']}_{tile['j']}")
    return key, zlib.compress(encoded, 9)


def pack(entries):
    offset = 8 + len(entries) * 24
    table, body = bytearray(struct.pack("<4sI", b"STP1", len(entries))), bytearray()
    for key, blob in sorted(entries.items()):
        table.extend(struct.pack("<16sII", key, offset + len(body), len(blob)))
        body.extend(blob)
    return table + body


def collect(directory, entries):
    index = json.loads((directory / "index.json").read_bytes())
    west, south, east, north = index["bbox_wgs84"]
    index["crs"] = f"+proj=tmerc +lat_0={(south+north)/2} +lon_0={(west+east)/2} +k=1 +ellps=WGS84 +units=m"
    plan = Paving()
    inputs = {}
    for i, j, *_ in index["tiles"]:
        raw = (directory / "tiles" / f"{i}_{j}.json").read_bytes()
        if not any(k in raw for k in (b'"sett":', b'"road":', b'"hw":', b'"kind":"tram"')):
            continue
        tile = json.loads(raw)
        if "streetPaving" in tile:
            raise ValueError(f"{directory} already has fitted joins")
        plan.collect((i, j), tile, tile, tile.get("sections", []))
        inputs[i, j] = {"i": i, "j": j, "roads": {k: v for k, v in tile["roads"].items() if k in ("road", "sett")}}
    plan.prepare(index)
    for k, result in plan.results.items():
        key, blob = patch(inputs[k], result)
        # Native and web editions share most of their road survey. Prefer the
        # first edition when only the neighbouring tiles have changed.
        entries.setdefault(key, blob)
    print(f"{directory}  {len(plan.results)} paving tiles, {len(entries)} distinct")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("maps", type=Path, nargs="+")
    parser.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args()
    entries = {}
    for directory in args.maps:
        collect(directory, entries)
    args.out.write_bytes(pack(entries))


if __name__ == "__main__":
    main()
