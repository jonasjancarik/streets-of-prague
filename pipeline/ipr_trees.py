"""Trees from IPR Praha's open data (Hosted/OPK_CUR_OPK_SMZ_VP_B, kod_vp 71): about
192,000 trees on city-managed land, surveyed as points. OSM has a tenth as many.

    uv run ipr_trees.py --refresh   # replaces the cached citywide inventory on success
    uv run ipr_trees.py --tiles ../public/data/praha_now --out DIR   # tiles already built

The service lists many trees more than once: in November 2026 its 279,395 points stood in
194,771 places, 17,056 of them listed five times (the monthly updates stay beside each other), and some
3,000 more were the same tree surveyed again up to half a metre away. The download is kept as it came; what is read
from it (distinct below) has one tree in each place. --tiles takes the copies out of tiles
built before that, and writes the tiles that change, with nothing but their trees changed,
into --out/tiles. (A tile's *.passages.json.gz is bound to the tile's bytes: prepare those
again afterwards, scripts/rust-prepare-passages.mjs.)

build_tiles.py merges them with OSM's trees (merge below): where both have a tree
within DUPLICATE metres, IPR's stands (its position is surveyed), and OSM's is left
out. OSM's trees elsewhere (private gardens, which IPR doesn't cover) stay.

A tree is [x, y] in local metres, or [x, y, kind] when the kind is known:
1 = conifer, 2 = fruit tree. Everything else is a broadleaf tree with no third number.
"""

import argparse
from collections import Counter
import json
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
import requests
import shapely

import build_cache
import ipr_open

URL = "https://mp.iprpraha.cz/arcgis/rest/services/Hosted/OPK_CUR_OPK_SMZ_VP_B/FeatureServer/0/query"
CACHE = Path(__file__).parent / ".cache" / "trees" / "trees.json"
DUPLICATE = 2.5
# Two surveyed trunks this near (m) are one tree: no two whole trees grow so close. Copies
# within 0.3 m are mostly one office's; a district and the road authority can both list a
# tree up to 0.5 m apart, as on Nádražní, where one calls it a broadleaf and one a conifer.
SAME = 0.6
# kod_drevin → kind (1 jehličnatý = conifer, 3 ovocný = fruit; listnatý, smíšený and vřesovištní are plain).
KINDS = {1: 1, 3: 2}


def download(*, refresh=False):
    """[[lon, lat, kind]] for every tree, cached."""
    if CACHE.exists() and not refresh:
        return json.loads(CACHE.read_text(encoding="utf-8"))
    CACHE.parent.mkdir(parents=True, exist_ok=True)
    out, offset = [], 0
    while True:
        params = {"where": "kod_vp=71", "outFields": "kod_drevin", "outSR": 4326, "f": "json", "orderByFields": "objectid",
                  "resultOffset": offset, "resultRecordCount": 2000}
        for attempt in range(5):
            try:
                r = requests.get(URL, params=params, timeout=60)
                r.raise_for_status()
                page = r.json()
                feats = ipr_open.page_features(page, URL, offset)
                break
            except (requests.RequestException, ValueError):
                if attempt == 4:
                    raise
                time.sleep(2 ** attempt)
        out += [[round(x, 7), round(y, 7), KINDS.get(f["attributes"].get("kod_drevin"), 0)]
                for f in feats if f.get("geometry") for x, y in f["geometry"]["points"]]
        offset += len(feats)
        print(f"\r{offset} trees", end="", flush=True)
        if not feats or not page.get("exceededTransferLimit"):
            break
    print()
    build_cache.atomic(CACHE, json.dumps(out, separators=(",", ":")).encode())
    return out


def stands_for(xy):
    """For each point (metres), the index of the point that stands for it: the first one
    listed within SAME that is kept itself, or its own."""
    first = np.arange(len(xy))
    if len(xy) < 2:
        return first
    points = shapely.points(xy)
    later, earlier = shapely.STRtree(points).query(points, predicate="dwithin", distance=SAME + 1e-6)
    before = earlier < later
    later, earlier = later[before], earlier[before]
    for k in np.lexsort((earlier, later)).tolist():
        i, j = later[k], earlier[k]
        if first[i] == i and first[j] == j:
            first[i] = j
    return first


def distinct(rows):
    """The survey's rows (lon, lat, kind) with one for each tree. A tree keeps the first known
    kind among its copies."""
    middle = np.radians(rows[:, 1].mean()) if len(rows) else 0
    first = stands_for(rows[:, :2] * [111320 * np.cos(middle), 111200])
    rows = rows.copy()
    copies = np.flatnonzero(first != np.arange(len(rows)))
    for i in copies.tolist():
        if rows[first[i], 2] == 0:
            rows[first[i], 2] = rows[i, 2]
    return np.delete(rows, copies, axis=0)


_table = None


def _all():
    global _table
    if _table is None:
        _table = distinct(np.array(download(), dtype=float).reshape(-1, 3))
    return _table


def displaced_road_row(osm_xy, ipr_xy, ipr, road, survey, parking):
    """OSM indices duplicated by a nearby surveyed row displaced as a group."""
    if len(osm_xy) < 3 or road.is_empty or survey.is_empty:
        return set()
    osm = shapely.points(osm_xy)
    # Road edges and parking are ambiguous. Require the OSM point inside both
    # the rendered carriageway and the survey, with its replacement off the lane.
    inside = shapely.contains(road, osm) & shapely.contains(survey, osm) & ~shapely.covers(parking, osm)
    candidates = np.flatnonzero(inside)
    if len(candidates) < 3:
        return set()
    pairs, distance = ipr.query_nearest(osm, max_distance=7, return_distance=True)
    uses = Counter(pairs[1])
    options = Counter(pairs[0])
    replacements = {o: (p, d) for (o, p), d in zip(pairs.T, distance) if options[o] == 1 and uses[p] == 1}
    road_edge = road.boundary
    pairs = [(i, p) for i in candidates if i in replacements for p, d in [replacements[i]]
             if DUPLICATE < d and road_edge.distance(osm[i]) >= 0.7
             and (not road.covers(shapely.Point(ipr_xy[p])) or parking.covers(shapely.Point(ipr_xy[p])))]
    if len(pairs) < 3:
        return set()

    indices, matches = np.asarray(pairs).T
    positions = osm_xy[indices]
    shifts = ipr_xy[matches] - positions
    near = shapely.STRtree(shapely.points(positions))
    left, right = near.query(shapely.points(positions), predicate="dwithin", distance=24)
    delta = positions[right] - positions[left]
    lengths = np.linalg.norm(delta, axis=1)
    # Three distinct trunks with a similar sideways shift make a row. An
    # isolated point, or a shift along the row to the next tree, stays as mapped.
    sideways = np.abs(np.sum(delta * shifts[left], axis=1)) <= 0.65 * lengths * np.linalg.norm(shifts[left], axis=1)
    agrees = (lengths >= 3) & sideways & (np.linalg.norm(shifts[left] - shifts[right], axis=1) <= 1.25)
    support = np.bincount(left[agrees], minlength=len(indices))
    return set(indices[support >= 2].tolist())


def merge(osm, bbox, tf, *, road=None, survey=None, parking=None, stats=None):
    """OSM's trees (local metres, [x, y] or [x, y, kind]) and IPR's inside `bbox`
    (WGS84 w, s, e, n; `tf` takes lon, lat to local metres), as one list."""
    w, s, e, n = bbox
    t = _all()
    t = t[(t[:, 0] >= w) & (t[:, 0] <= e) & (t[:, 1] >= s) & (t[:, 1] <= n)]
    if not len(t):
        return osm
    xs, ys = tf.transform(t[:, 0], t[:, 1])
    xs, ys = np.asarray(xs, dtype=float).tolist(), np.asarray(ys, dtype=float).tolist()
    kinds = t[:, 2].astype(int)
    if not osm:
        return [[round(x, 1), round(y, 1), int(k)] if k else [round(x, 1), round(y, 1)] for x, y, k in zip(xs, ys, kinds)]
    ipr_xy = np.column_stack([xs, ys])
    osm_xy = np.asarray([o[:2] for o in osm])
    ipr = shapely.STRtree(shapely.points(ipr_xy))
    near_ipr, near_osm = ipr.query(shapely.points(osm_xy), predicate="dwithin", distance=DUPLICATE)[::-1]
    # (query gives pairs of (osm index, ipr index); an IPR tree of no known kind takes OSM's.)
    kinds = kinds.copy()
    for a, b in zip(near_ipr, near_osm):
        if kinds[a] == 0 and len(osm[b]) > 2:
            kinds[a] = osm[b][2]
    dropped = set(near_osm.tolist())
    if road is not None and survey is not None and parking is not None:
        rows = displaced_road_row(osm_xy, ipr_xy, ipr, road, survey, parking)
        dropped.update(rows)
        if stats is not None:
            stats["osm_trees_in_displaced_rows"] = len(rows)
    kept = [o for i, o in enumerate(osm) if i not in dropped]
    return kept + [[round(x, 1), round(y, 1), int(k)] if k else [round(x, 1), round(y, 1)] for x, y, k in zip(xs, ys, kinds)]


TERRAIN = ',"nativeTerrain":'


def tree_list(text):
    """Where a tile's list of trees starts and ends in its JSON text, and the trees."""
    own = text.split(TERRAIN)[0]  # (the native game's survey keeps a list of that name too)
    if own.count('"trees":[') != 1:
        raise ValueError("not one list of trees in the tile")
    start = own.index('"trees":[') + len('"trees":')
    trees, end = json.JSONDecoder().raw_decode(text, start)
    return start, end, trees


def moved_list(text):
    """The same for the trees the native game's survey moved out of the way, [number of the
    tree in the tile, x, y] (rust-survey-lanes.mjs); None in a tile without that survey."""
    if TERRAIN not in text:
        return None
    if text.count(TERRAIN) != 1:
        raise ValueError("not one native terrain in the tile")
    at = text.index(TERRAIN)
    terrain, stop = json.JSONDecoder().raw_decode(text, at + len(TERRAIN))
    if text.count('"trees":[', at, stop) != 1:
        raise ValueError("not one list of moved trees in the tile")
    start = text.index('"trees":[', at) + len('"trees":')
    moved, end = json.JSONDecoder().raw_decode(text, start)
    if moved != terrain["trees"]:
        raise ValueError("the list of moved trees isn't the native terrain's own")
    return start, end, moved


def read_trees(path):
    try:
        return path.name, tree_list(path.read_text(encoding="utf-8"))[2]
    except ValueError as e:
        raise ValueError(f"{path}: {e}") from e


def thin(text, gone, kinds):
    """The tile's text without the trees numbered in `gone`, and with `kinds` ({number: kind})
    on trees that had none. The moved trees get their new numbers; every other byte stays."""
    start, end, trees = tree_list(text)
    kept, numbers = [], {}
    for i, tree in enumerate(trees):
        if i in gone:
            continue
        if i in kinds:
            tree = [*tree[:2], kinds[i], *tree[3:]]
        numbers[i] = len(kept)
        kept.append(tree)
    if moved := moved_list(text):
        first, last, rows = moved
        if first < end:
            raise ValueError("the native terrain comes before the trees in the tile")
        rows = [[numbers[i], *to] for i, *to in rows if i in numbers]
        text = text[:first] + json.dumps(rows, separators=(",", ":")) + text[last:]
    return text[:start] + json.dumps(kept, separators=(",", ":")) + text[end:]


def thin_tiles(source, out, jobs=4):
    """Write the tiles of `source` that hold copies of a tree into out/tiles, without them."""
    paths = sorted((source / "tiles").glob("*_*.json"))
    with ProcessPoolExecutor(jobs) as pool:
        tiles = list(pool.map(read_trees, paths, chunksize=100))
    # All tiles at once: the two surveys of a tree can lie on either side of a tile's edge.
    rows = [(name, i, tree) for name, trees in tiles for i, tree in enumerate(trees)]
    first = stands_for(np.array([tree[:2] for _, _, tree in rows], dtype=float).reshape(-1, 2))
    gone, kinds = {}, {}
    for k in np.flatnonzero(first != np.arange(len(rows))).tolist():
        name, i, tree = rows[k]
        gone.setdefault(name, set()).add(i)
        name, i, kept = rows[first[k]]
        kind = tree[2] if len(tree) > 2 else 0
        if kind and not (kept[2] if len(kept) > 2 else 0):
            kinds.setdefault(name, {}).setdefault(i, kind)
    changed = sorted(gone.keys() | kinds.keys())
    for name in changed:
        text = (source / "tiles" / name).read_text(encoding="utf-8")
        build_cache.atomic(out / "tiles" / name, thin(text, gone.get(name, set()), kinds.get(name, {})).encode())
    return {"tiles": len(paths), "trees": len(rows), "copies": sum(map(len, gone.values())),
            "kinds": sum(map(len, kinds.values())), "changed": changed}


def main():
    parser = argparse.ArgumentParser(description="Cache the IPR tree inventory, or take repeated trees out of built tiles.")
    parser.add_argument("--refresh", action="store_true", help="fetch a fresh inventory even if cached")
    parser.add_argument("--tiles", type=Path, metavar="MAP", help="a built map (…/praha_now) to take repeated trees out of")
    parser.add_argument("--out", type=Path, help="with --tiles: where the changed tiles go")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    if args.tiles:
        if not args.out or args.out.resolve() == args.tiles.resolve():
            parser.error("--tiles needs --out, a folder other than the map's")
        done = thin_tiles(args.tiles, args.out, args.jobs)
        print(f"{done['copies']} of {done['trees']} trees were copies; {len(done['changed'])} of {done['tiles']} tiles "
              f"written to {args.out / 'tiles'}, {done['kinds']} trees took their copy's kind")
        return
    rows = download(refresh=args.refresh)
    print(len(rows), "rows,", len(distinct(np.array(rows, dtype=float).reshape(-1, 3))), "trees")


if __name__ == "__main__":
    main()
