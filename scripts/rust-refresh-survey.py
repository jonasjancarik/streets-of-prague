"""Refresh an isolated rust-survey-lanes --stage map from real survey layers.

Supply --utility with the IPR layer, --parking with build_parking.py output
and --beds with the tram_beds.py layer. Keep the original lattice, terrain,
road fit and mesh companions. Never edit the delivered city.
"""
import argparse
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "pipeline"))
import layers
from shapely.geometry import box


def guard(path):
    if shutil.disk_usage(path).free < 26 * 2**30:
        raise RuntimeError("survey disk reserve")


def read(path):
    return json.loads(path.read_bytes())


def load_layer(path, processing, tile):
    if not path:
        return None
    data = read(path)
    if data["tile"] != tile or data["processing"] != processing():
        raise ValueError(f"{path}: survey grid or processing revision differs")
    return data["tiles"]


def parking_sections(path, area):
    if not path:
        return None
    data = read(path)
    if data["area"] != area:
        raise ValueError("parking area mismatch")
    if path.name != f"{area}_parking.json" or not data.get("months"):
        raise ValueError("expected monthly parking layer")
    from build_tiles import load_sections, parking_index, parking_tile
    sections = load_sections(area, path.parent)
    if not any("bays" in row for row, _, _ in sections):
        raise ValueError("no technical parking strips")
    index = parking_index(sections)
    return lambda tile: parking_tile(index, box(*tile["box"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("--utility", type=Path)
    parser.add_argument("--parking", type=Path)
    parser.add_argument("--beds", type=Path)
    args = parser.parse_args()
    out = args.stage.resolve()
    if not any((args.parking, args.utility, args.beds)):
        parser.error("supply at least one layer")
    marker = read(out.with_name(out.name + ".native-survey-input"))
    original = Path(marker["root"]).resolve()
    if out.is_relative_to((ROOT / "public").resolve()) or out.is_relative_to(original) or original.is_relative_to(out):
        raise ValueError("expected separate native stage")
    for path in (original, out):
        if sha256((path / "index.json").read_bytes()).hexdigest() != marker["index"]:
            raise ValueError("map identity changed")
    index = read(out / "index.json")
    utility = load_layer(args.utility, layers.utility_processing, index["tile"])
    beds = load_layer(args.beds, layers.beds_processing, index["tile"])
    parking = parking_sections(args.parking, index["area"])
    keys = {f"{i}_{j}" for i, j, *_ in index["tiles"]}
    if not keys.issuperset(utility or {}) or not keys.issuperset(beds or {}):
        raise ValueError("layer outside map")
    passages, changed = set(), set()
    marks = bays = lots = tracks = 0
    with ExitStack() as stack:
        project = layers.technical_parking(stack)
        for key in sorted(keys):
            guard(out)
            path = out / "tiles" / (key + ".json")
            tile = read(path)
            if tile.get("passages"):
                passages.add(key)
            update_beds = beds is not None and (key in beds or tile["roads"].get("trambed"))
            sections = parking(tile) if parking else None
            update_bays = parking and (sections or "sections" in tile)
            if not ((utility and key in utility) or update_bays or update_beds):
                continue
            raw = (original / "tiles" / path.name).read_bytes()
            if tile["nativeSurveyInput"] != sha256(raw).hexdigest():
                raise ValueError("original tile changed " + key)
            if utility and key in utility:
                tile["utility"] = utility[key]
                marks += len(utility[key])
            if update_bays:
                tile["sections"] = sections
                project(tile)
                bays += sum(len(s.get("bays", [])) for s in tile["sections"])
                lots += len(tile.get("technicalLots", []))
            if update_beds:
                tile["roads"] = json.loads(raw)["roads"]
                layers.merge_beds(tile, beds.get(key))
                tracks += 1
            if update_bays or update_beds:
                changed.update(f"{tile['i']+di}_{tile['j']+dj}" for di in (-1,0,1) for dj in (-1,0,1))
            layers.write(path, layers.dumps(tile))
    print(dict(marks=marks, bays=bays, lots=lots, tracks=tracks), flush=True)
    # Survey after all neighbor inputs are final. Repeating an interrupted
    # refresh replays the halo even if its raw inputs were already written.
    pending = sorted(keys & changed)
    for start in range(0, len(pending), 500):
        guard(out)
        layers.survey_lanes(out, pending[start:start+500])
        print("Lane survey", min(start+500, len(pending)), "of", len(pending), flush=True)
    if passages:
        guard(out)
        subprocess.run(["node", str(ROOT / "scripts/rust-prepare-passages.mjs"),
                        "--data", str(out), "--out", str(out), "--all"], check=True)


if __name__ == "__main__":
    main()
