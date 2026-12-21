"""Rebuild the shared infrastructure catalogue and its tile-sized GLBs."""

import json
from pathlib import Path

from pyproj import Transformer

import nuselsky_most

ROOT = Path(__file__).resolve().parents[2]
BUILDERS = [nuselsky_most]


def write_json(path, data):
    encoded = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    if not path.exists() or path.read_text(encoding="utf-8") != encoded:
        path.write_text(encoded, encoding="utf-8")


def main():
    # Keep the frozen Source catalogue unchanged. Both engines consume this same grid.
    pinned = json.loads((ROOT / "rust/assets/landmark-sites-e0af0444.json").read_bytes())
    grid = {k: pinned[k] for k in ("bbox", "origin", "tile")}
    w, s, e, n = grid["bbox"]
    crs = f"+proj=tmerc +lat_0={(s+n)/2} +lon_0={(w+e)/2} +ellps=WGS84 +units=m"
    geo = Transformer.from_crs(crs, 4326, always_xy=True)
    catalog = dict(**grid, models=[], placed=[])
    identities = {}
    for builder in BUILDERS:
        for section in builder.sections(grid):
            if any(row["name"] == section.name for row in catalog["models"]):
                raise ValueError(f"duplicate {section.name}")
            file, identity = section.export(catalog, geo)
            identities[file] = identity
    write_json(Path(__file__).with_name("placements.json"), catalog)
    manifest = ROOT / "scripts/rust-windows-full-runtime-assets.json"
    package = json.loads(manifest.read_bytes())
    files = package["groups"]["world"]["files"]
    files[:] = [f for f in files if not f.startswith("infrastructure/")] + list(identities)
    assets = package["assetIdentity"]
    for file in list(assets):
        if file.startswith("infrastructure/"):
            del assets[file]
    assets.update(identities)
    write_json(manifest, package)


if __name__ == "__main__":
    main()
