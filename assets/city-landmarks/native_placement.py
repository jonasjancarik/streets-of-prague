"""Place a single-tile historic landmark on the native Prague grid."""

import json
import math
from pathlib import Path

import numpy as np
from pyproj import Transformer
from shapely.geometry import Polygon

from landmark_glass import glass_rects

ROOT = Path(__file__).resolve().parents[2]


def place_native(name, atlas, centre, angle, elevation, perimeter, *, padding=.48):
    # Keep the frozen Source catalogue reproducible. The native loader
    # consumes this supplementary table with the same grid and home rules.
    pinned = json.loads((ROOT / "rust/assets/landmark-sites-e0af0444.json").read_bytes())
    if any(model["name"] == name for model in pinned["models"]):
        raise ValueError(f"{name} already has a pinned Source placement")
    grid = {key: pinned[key] for key in ("bbox", "origin", "tile")}
    w, s, e, n = grid["bbox"]
    crs = f"+proj=tmerc +lat_0={(s + n) / 2} +lon_0={(w + e) / 2} +ellps=WGS84 +units=m"
    geo = Transformer.from_crs(crs, 4326, always_xy=True)
    c, s = math.cos(angle), math.sin(angle)
    model = dict(name=name, file=f"city-landmarks/{name}.glb", elevation=elevation, floor=False,
                 origin=np.round(geo.transform(*centre), 9).tolist(),
                 axis=np.round(geo.transform(*(centre + np.array([c, s]) * 100)), 9).tolist(),
                 glass=dict(panes=glass_rects(name, atlas), street=0, strength=14))
    outline = Polygon(perimeter @ [[c, s], [-s, c]] + centre).buffer(padding, join_style="mitre")
    points = np.round(outline.exterior.coords[:-1], 3)
    tiles = np.unique(np.floor((points + grid["origin"]) / grid["tile"]).astype(int), axis=0)
    assert len(tiles) == 1
    home = "_".join(map(str, tiles[0]))
    site = dict(name=name, home=home, tiles=[home], polygons=[[points.tolist()]])
    path = ROOT / "rust/assets/landmark-sites-native.json"
    data = json.loads(path.read_bytes()) if path.exists() else dict(**grid, models=[], placed=[])
    if any(data[key] != value for key, value in grid.items()):
        raise ValueError("Native placements use a different map grid")
    for key, record in (("models", model), ("placed", site)):
        rows = {r["name"]: r for r in data[key]}
        rows[name] = record
        data[key] = list(rows.values())
    encoded = json.dumps(data, indent=2) + "\n"
    if not path.exists() or path.read_text(encoding="utf-8") != encoded:
        path.write_text(encoded, encoding="utf-8")
