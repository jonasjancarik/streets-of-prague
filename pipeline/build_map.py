"""Build one area's map, from nothing or on top of an earlier build, into
public/data/<area>_now. Every step in order; see "Building the map" in
docs/handbook.md for what each does. Runs the same on macOS, Linux and Windows.

    uv run pipeline/build_map.py ujezd            # a few streets under Petřín: start here
    uv run pipeline/build_map.py centrum          # the historic centre
    uv run pipeline/build_map.py praha            # the whole city (hours, tens of GB)
    uv run pipeline/build_map.py ujezd --quick    # without the photo mesh's colours and the landmarks

--quick leaves out the two steps that read IPR's photorealistic mesh: the roof and
wall colours (mesh_colours.py; for praha a night's run and many GB) and the
landmarks (landmarks.py; needs Blender). The map then differs from the public one
in those colours and has no landmarks.
"""
import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
AREAS = ("ujezd", "centrum", "praha")


def steps(area, quick):
    """The commands, in order, each a list of arguments after `uv run`."""
    out = [["fetch_sources.py"], ["build_parking.py", area],
           # The layers, kept in .cache/layers/<area>/; --resume skips what is already up to date.
           ["build_tiles.py", area, "--resume", "--no-assemble"],
           ["ipr_buildings.py", area, "--resume", "--no-assemble"]]
    if not quick:
        # The colours go into the IPR buildings, so those are made again after them.
        out += [["mesh_colours.py", area, "--resume"],
                ["ipr_buildings.py", area, "--resume", "--no-assemble"]]
    out += [["ipr_terrain.py", area, "--resume", "--no-assemble"],
            ["--group", "cover", "ground_cover.py", "build", area, "--no-assemble"],
            ["ipr_greenery.py", "build", area, "--no-assemble"],
            ["ipr_utility.py", "build", area, "--no-assemble"],
            ["--group", "cover", "tram_beds.py", "build", area, "--no-assemble"]]
    if area == "praha":
        # The tree sizes are measured on assembled tiles.
        out += [["--group", "cover", "young_woods.py", "build", area, "--no-assemble"],
                ["layers.py", area],
                ["--group", "cover", "tree_sizes.py", "build", area, "--no-assemble"]]
    out.append(["layers.py", area, "--strict"])
    # Those marked read the OSM extract with pyosmium where the osmium command isn't installed.
    for step, osmium in (("build_river", 0), ("build_lines", 0), ("build_metro", 0),
                         ("build_trains", 1), ("build_buses", 0), ("build_footfall", 0), ("build_lamps", 0),
                         ("build_bikes", 0), ("build_terraces", 0), ("build_shops", 1), ("build_addresses", 1),
                         ("build_street_furniture", 1), ("build_districts", 0), ("build_traffic_signs", 1), ("build_signals", 0)):
        # The box depths depend on the OSM sign survey. Only draw final
        # paint once those depths and the moved stop lines are both available.
        extra = ["--defer-survey"] if step == "build_traffic_signs" else []
        out.append([*(["--with", "osmium"] if osmium else []), f"{step}.py", area, *extra])
    if (HERE / ".cache" / "osm" / f"{area}.osm.pbf").exists():
        out.append(["build_power.py", area])
    if not quick:
        out.append(["landmarks.py", area])
    return out


def prepare_passages(out):
    """Bind the final Prague tile and index bytes to the surveyed entrances."""
    script = HERE.parent / "scripts" / "rust-prepare-passages.mjs"
    subprocess.run(["node", str(script), "--data", str(out), "--out", str(out), "--all"], check=True)


def refresh_passages(out):
    # Standalone layer changes invalidate bank hashes even when the passage
    # geometry is unchanged. The full pipeline finalizes once after landmarks.
    if (out.name == "praha_now" and not os.environ.get("SOP_ASSEMBLING_PRAGUE")
            and any((out / "tiles").glob("*.passages.json.gz"))):
        prepare_passages(out)


def missing_tools(quick):
    """What a build needs on the PATH and doesn't find, as lines to print."""
    out = []
    if not shutil.which("osmium"):
        out.append("osmium isn't on the PATH (brew install osmium-tool, apt install osmium-tool, "
                   "or on Windows conda install -c conda-forge osmium-tool)")
    mac_blender = Path("/Applications/Blender.app/Contents/MacOS/Blender")  # where landmarks.py also looks
    if not quick and not (os.environ.get("BLENDER") or shutil.which("blender") or mac_blender.exists()):
        out.append("Blender isn't on the PATH and $BLENDER isn't set (needed for the landmarks; "
                   "--quick leaves them out)")
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("area", choices=AREAS)
    ap.add_argument("--quick", action="store_true", help="leave out the photo mesh's colours and the landmarks")
    args = ap.parse_args()

    problems = missing_tools(args.quick)
    if problems:
        print("Can't build yet:", *problems, sep="\n  ", file=sys.stderr)
        sys.exit(2)
    uv = shutil.which("uv") or "uv"
    started = time.monotonic()
    env = os.environ.copy()
    if args.area == "praha" and not args.quick:
        env["SOP_ASSEMBLING_PRAGUE"] = "1"
    for step in steps(args.area, args.quick):
        print(f"\n==> uv run {' '.join(step)}", flush=True)
        t = time.monotonic()
        code = subprocess.run([uv, "run", *step], cwd=HERE, env=env).returncode
        if code:
            print(f"\nStopped: uv run {' '.join(step)} failed (exit code {code}). Fix it and run this "
                  "again; the steps already done are kept.", file=sys.stderr)
            sys.exit(code)
        print(f"    done in {time.monotonic() - t:.0f} s", flush=True)
    data = Path("public") / "data" / f"{args.area}_now"
    if args.area == "praha" and not args.quick:
        prepare_passages(HERE.parent / data)
    print(f"\nBuilt {args.area} in {(time.monotonic() - started) / 60:.0f} min: {data}")
    print("Check it:  node scripts/check-data-format.mjs public/data")
    print(f"Play it:   npm run dev, then http://localhost:5191/?area={args.area}")


if __name__ == "__main__":
    main()
