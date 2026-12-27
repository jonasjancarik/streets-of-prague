"""Walkable metro stations: rust/crates/sop-metro/data/stations.json for all of Prague.

    uv run --with osmium build_metro_stations.py --map <praha_now folder>

One description per station complex, keyed by PID's node id (U476). Everything the
game derives from a station (walls, collision, signs, train stops) comes from it.
  PID GTFS   levels, exits, nodes, pathways with stair counts, times and signs
  OSM        the running tracks in plan, and the length of the platforms
  DTM DI     rail heights ("osa koleje speciální dráhy", metres above sea level)
  game map   ground at the street entrances
Heights are solved by least squares, then stairs and escalators get the run their
slope needs. metro_overrides.json holds corrections by id and is applied last.
Where sources disagree the report (--report) names the station and the pathway.
See docs/metro/reconstruction.md.
"""

import argparse
import gzip
import json
import math
import re
import sys
import zipfile
from collections import defaultdict
from pathlib import Path

import numpy as np
from pyproj import Transformer
from pyproj.aoi import AreaOfInterest

HERE = Path(__file__).parent
OUT = HERE.parent / "rust" / "crates" / "sop-metro" / "data" / "stations.json"
VERSION = 1
PRAHA = (14.2244, 49.9419, 14.7068, 50.1774)
LOCAL = (f"+proj=tmerc +lat_0={(PRAHA[1] + PRAHA[3]) / 2} +lon_0={(PRAHA[0] + PRAHA[2]) / 2} "
         "+k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m")
AOI = AreaOfInterest(14.2, 49.9, 14.8, 50.2)
FLOOR = 1.1        # m, platform floor above the rail head
STEP = 0.155       # m, one stair
ISLAND = 9.0       # m between track axes from which a platform fits in between
WALK, STAIRS, MOVING, ESCALATOR, LIFT, GATE, OUT_GATE = 1, 2, 3, 4, 5, 6, 7

to_local = Transformer.from_crs("EPSG:4326", LOCAL, always_xy=True)
# Straight from S-JTSK to the local projection pyproj skips the datum shift (dmr5g.py).
to_wgs = Transformer.from_crs("EPSG:5514", "EPSG:4326", always_xy=True, area_of_interest=AOI)


def table(archive, name):
    import csv
    import io
    with archive.open(name + ".txt") as raw:
        return list(csv.DictReader(io.TextIOWrapper(raw, encoding="utf-8-sig")))


def osm_tracks(path):
    """Subway tracks and platforms: ({way: [(node, x, y)]}, [platform outlines])."""
    import osmium

    class Reader(osmium.SimpleHandler):
        def __init__(self):
            super().__init__()
            self.tracks, self.platforms = {}, []

        def way(self, w):
            t = w.tags
            track = t.get("railway") == "subway"
            level = t.get("level") or t.get("layer") or "0"
            platform = "platform" in (t.get("railway"), t.get("public_transport")) and (
                t.get("subway") == "yes" or level.startswith("-") or t.get("railway") == "platform")
            if not (track or platform) or len(w.nodes) < 2:
                return
            pts = [(n.ref, *to_local.transform(n.lon, n.lat)) for n in w.nodes if n.location.valid()]
            if track:
                self.tracks[w.id] = pts
            else:
                self.platforms.append(np.array([p[1:] for p in pts]))

    r = Reader()
    r.apply_file(str(path), locations=True)
    return r.tracks, r.platforms


def rail_heights(folder):
    """Segments [x, y, z, x, y, z] of the surveyed metro track axes."""
    seen, out = set(), []
    tag = "OsaKolejeSpecialniDrahy"
    for path in sorted(folder.glob("VS_CZ010_MOMC_*_DI.jvf.zip")):
        with zipfile.ZipFile(path) as z:
            text = z.read(next(n for n in z.namelist() if n.endswith(".xml"))).decode("utf-8")
        a, b = text.find(f"<objtyp:{tag}>"), text.find(f"</objtyp:{tag}>")
        if a < 0:
            continue
        for pos in re.findall(r"<gml:posList>([^<]+)<", text[a:b]):
            p = np.array(pos.split(), float).reshape(-1, 3)
            key = (len(p), *np.round(p[0], 1), *np.round(p[-1], 1))
            if len(p) < 2 or key in seen:  # (neighbouring districts repeat a track)
                continue
            seen.add(key)
            x, y = to_local.transform(*to_wgs.transform(p[:, 0], p[:, 1]))
            q = np.c_[x, y, p[:, 2]]
            out.append(np.hstack([q[:-1], q[1:]]))
    return np.vstack(out)


class Ground:
    def __init__(self, folder):
        self.dir = folder
        self.meta = json.loads((folder / "index.json").read_text(encoding="utf-8"))
        self.tiles = {}
        self.houses = {}

    def __call__(self, x, y):
        m, t = self.meta, self.meta["terrain"]
        ox, oy = m["origin"]
        size, n, step = m["tile"], t["n"], t["step"]
        i, j = int((x + ox) // size), int((y + oy) // size)
        if (i, j) not in self.tiles:
            raw = gzip.decompress((self.dir / "tiles" / f"{i}_{j}.height.bin.gz").read_bytes())
            self.tiles[i, j] = np.frombuffer(raw, "<u2", n * n).reshape(n, n) * 0.1 + 100
        h = self.tiles[i, j]
        u, v = (x + ox - i * size) / step, (y + oy - j * size) / step
        a, b = min(int(u), n - 2), min(int(v), n - 2)
        u, v = u - a, v - b
        return float((h[b, a] * (1 - u) + h[b, a + 1] * u) * (1 - v) + (h[b + 1, a] * (1 - u) + h[b + 1, a + 1] * u) * v)

    def indoors(self, x, y, low=False):
        """Whether the point lies in a house, which is more than a roof or a small pavilion over stairs.
        With low, those count too."""
        ox, oy = self.meta["origin"]
        size = self.meta["tile"]
        i, j = int((x + ox) // size), int((y + oy) // size)
        for a in range(i - 1, i + 2):
            for b in range(j - 1, j + 2):
                if (a, b) not in self.houses:
                    raw = (self.dir / "tiles" / f"{a}_{b}.json").read_bytes()
                    tile = json.loads(gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw)
                    self.houses[a, b] = [(h["rings"], h["h"] > 5.5 and h["kind"] not in ("roof", "tent")) for h in tile["buildings"] if h["minh"] < 2.5]
                if any(sum(within(ring, x, y) for ring in rings) % 2 for rings, house in self.houses[a, b] if house or low):
                    return True
        return False

    def pavement(self, x, y, far=80.0, low=False):
        """The nearest place in the open, a step away from every house."""
        ring = [(math.cos(i * math.pi / 8), math.sin(i * math.pi / 8)) for i in range(16)]
        for r in np.arange(1.0, far, 0.5):
            for c, s in ring:
                p, q = x + c * r, y + s * r
                if not self.indoors(p, q, low) and not any(self.indoors(p + a * 1.4, q + b * 1.4, low) for a, b in ring[::2]):
                    return np.array([p, q])
        return None


def within(ring, x, y):
    odd = False
    for (a, b), (c, d) in zip(ring, ring[1:] + ring[:1]):
        if (b > y) != (d > y) and x < (c - a) * (y - b) / (d - b) + a:
            odd = not odd
    return odd


def closed(st, z):
    """Exits that only lead into a shop or a station hall: PID gives them no number, only a name in brackets."""
    return {n for n, v in st["nodes"].items() if v["kind"] == "exit" and v["name"].startswith("(") and (
        re.search(r"Obchodní centrum|Odbavovací hala|Lidl|P\+R", v["name"]) or z[n] < v["ground"] - 2.5 and not re.search(r"\bul\.|Park", v["name"]))}


def feet(p, segs):
    """Distance from p to each [x0, y0, x1, y1] and the share of the way along it."""
    a, d = segs[:, :2], segs[:, 2:4] - segs[:, :2]
    t = np.clip(((p - a) * d).sum(1) / np.maximum((d ** 2).sum(1), 1e-9), 0, 1)
    return np.hypot(*(a + d * t[:, None] - p).T), t


class Tracks:
    def __init__(self, ways, heights):
        self.ways, self.heights = ways, heights
        self.at = defaultdict(list)
        segs, self.owner = [], []
        for w, pts in ways.items():
            for i, (a, b) in enumerate(zip(pts, pts[1:])):
                segs.append((*a[1:], *b[1:]))
                self.owner.append((w, i))
                self.at[a[0]].append((b[0], b[1:], a[1:]))
                self.at[b[0]].append((a[0], a[1:], b[1:]))
        self.segs = np.array(segs)

    def pair(self, p, q):
        """Two different tracks for the two platforms of a line, nearest in total."""
        a, b = self.nearest(p), self.nearest(q)
        best = None
        for off, k in a:
            one = self.along(p, k, *feet(p, self.segs))
            for off2, k2 in b:
                if best and off + off2 >= best[0]:
                    continue
                two = self.along(q, k2, *feet(q, self.segs))
                l = Line(one[1])
                if min(l.project(two[1][len(two[1]) // 2])[0], l.project(q + (Line(two[1]).at(Line(two[1]).project(q)[1]) - q))[0]) > 2.5:
                    best = off + off2, one, two
        return best[1:]

    def nearest(self, p):
        dist, _ = feet(p, self.segs)
        out, seen = [], set()
        for k in np.argsort(dist)[:40]:
            if self.owner[k][0] not in seen and dist[k] < 25:
                seen.add(self.owner[k][0])
                out.append((float(dist[k]), int(k)))
        return out[:4]

    def along(self, p, k, dist, t, reach=170.0):
        w, i = self.owner[k]
        a, b = self.ways[w][i], self.ways[w][i + 1]
        foot = np.array(a[1:]) + (np.array(b[1:]) - np.array(a[1:])) * t[k]

        def walk(prev, node):
            here, out, left = foot, [], reach
            while left > 0:
                q = np.array(node[1:])
                out.append(q)
                left -= math.dist(here, q)
                d = q - np.array(prev[1:])
                best = None
                for ref, r, _ in self.at[node[0]]:
                    e = np.array(r) - q
                    if ref == prev[0] or np.hypot(*e) < 1e-6:
                        continue
                    c = float(d @ e / np.hypot(*d) / np.hypot(*e))
                    if c > 0.8 and (best is None or c > best[0]):
                        best = (c, (ref, *r))
                if best is None:
                    break
                here, prev, node = q, node, best[1]
            return out

        return float(dist[k]), np.array(walk(b, a)[::-1] + [foot] + walk(a, b))

    def level(self, line, s):
        """Rail height at chainage s, from surveyed axes that run the same way."""
        got = []
        for c in np.arange(0, line.total, 8.0):
            p, d = line.at(c), line.dir(c)
            near, t = feet(p, self.heights[:, [0, 1, 3, 4]])
            for k in np.argsort(near)[:6]:
                h = self.heights[k]
                e = h[3:5] - h[:2]
                if near[k] < 5 and np.hypot(*e) > 1e-3 and abs(d @ e) / np.hypot(*e) > 0.9:
                    got.append((c, h[2] + t[k] * (h[5] - h[2])))
                    break
        if not got:
            return None, None
        c, z = np.array(got).T
        gap = float(np.min(np.abs(c - s)))
        return float(np.interp(s, c, z)), gap


class Line:
    def __init__(self, pts):
        keep = [0] + [i for i in range(1, len(pts)) if math.dist(pts[i], pts[i - 1]) > 0.05]
        self.p = pts[keep]
        self.s = np.r_[0, np.cumsum(np.hypot(*np.diff(self.p, axis=0).T))]
        self.total = float(self.s[-1])

    def at(self, s):
        return np.array([np.interp(s, self.s, self.p[:, 0]), np.interp(s, self.s, self.p[:, 1])])

    def dir(self, s):
        d = self.at(min(s + 2, self.total)) - self.at(max(s - 2, 0))
        return d / np.hypot(*d)

    def project(self, q):
        dist, t = feet(np.asarray(q, float), np.hstack([self.p[:-1], self.p[1:]]))
        k = int(np.argmin(dist))
        return float(dist[k]), float(self.s[k] + t[k] * (self.s[k + 1] - self.s[k]))


def signs(links):
    """Street names per exit, from PID's sign texts ("E3 ulice Francouzská")."""
    out = {}
    for link in links:
        for text in (link.get("signposted_as"), link.get("reversed_signposted_as")):
            for exit_, street in re.findall(r"\b(E\d+)\b(?!\s*[-–,])\s*([^E]*(?:E(?!\d)[^E]*)*)", text or ""):
                street = re.sub(r"\b(Výtah/Lift|Výtah|Lift)\b,?", "", street).strip(" ,-–")
                if len(street) > 2 and len(street) > len(out.get(exit_, "")) and not re.search(r"[Ll]inka|Line", street):
                    out[exit_] = street
    return out


def solve_heights(st, report, shut):
    """One height per connected flat floor. Returns {node: z a.s.l.}. The exits in `shut` need not meet the street."""
    parent = {n: n for n in st["nodes"]}

    def root(n):
        while parent[n] != n:
            n = parent[n]
        return n

    nodes = st["nodes"]
    for l in st["links"]:
        a, b = nodes[l["a"]], nodes[l["b"]]
        if l["mode"] in (WALK, GATE, OUT_GATE) and "exit" not in (a["kind"], b["kind"]) and (
                a["level"] == b["level"] or "edge" in (a["kind"], b["kind"])):
            parent[root(l["a"])] = root(l["b"])
    edge = {}
    for n, v in nodes.items():
        if v["kind"] == "edge":
            edge.setdefault((v["hall"], v["level"]), n)
            parent[root(n)] = root(edge[v["hall"], v["level"]])
    roots = sorted({root(n) for n in nodes})
    at = {r: i for i, r in enumerate(roots)}
    rows, rhs, what = [], [], []

    def add(terms, value, sigma, name):
        row = np.zeros(len(roots))
        for n, c in terms:
            row[at[root(n)]] += c / sigma
        rows.append(row)
        rhs.append(value / sigma)
        what.append((name, sigma))

    # Steps from the platform, for pathways whose two ends PID gives the same level.
    away = {n: 0 for n, v in nodes.items() if v["kind"] == "edge"}
    turn = list(away)
    while turn:
        n = turn.pop(0)
        for l in st["links"]:
            for a, b in ((l["a"], l["b"]), (l["b"], l["a"])):
                if a == n and b not in away:
                    away[b] = away[n] + 1
                    turn.append(b)

    base = np.mean([v["ground"] for v in nodes.values() if v["kind"] == "exit"])
    for n, v in sorted(nodes.items()):
        add([(n, 1)], base + 5.0 * v["index"], 30, None)
        if v["kind"] == "exit" and n not in shut:
            add([(n, 1)], v["ground"], 0.03, f"{n} ground")
    for name, h in st["halls"].items():
        for t in h["tracks"]:
            if t["rail"] is not None:
                add([(t["node"], 1)], t["rail"] + FLOOR, 0.1, f"{t['node']} rail")
    for l in st["links"]:
        a, b = l["a"], l["b"]
        down = np.sign(nodes[b]["index"] - nodes[a]["index"]) or np.sign(away.get(a, 9) - away.get(b, 9)) * -1
        if l["mode"] == STAIRS:
            n = abs(l["steps"]) * down if down else l["steps"]
            if n * l["steps"] < 0:
                report.append(f"{st['id']} {l['id']}: stairs go the other way than the levels")
            dz = n * STEP if n else down * 4
            add([(b, 1), (a, -1)], dz, 0.4 + 0.04 * abs(n) if n else 3, l["id"])
        elif l["mode"] == ESCALATOR:
            dz = 0.29 * (l["time"] or 25)
            add([(b, 1), (a, -1)], down * dz, 1 + 0.3 * dz, l["id"])
        elif l["mode"] in (WALK, MOVING, GATE, OUT_GATE) and root(a) != root(b):
            add([(b, 1), (a, -1)], 0, 1.5, l["id"])
    z, *_ = np.linalg.lstsq(np.array(rows), np.array(rhs), rcond=None)
    for r, v, (name, sigma) in zip(rows, rhs, what):
        miss = (r @ z - v)
        if name and abs(miss) > 2.5:
            report.append(f"{st['id']} {name}: height off by {miss * sigma:+.1f} m")
    return {n: float(z[at[root(n)]]) for n in nodes}


def solve_plan(st, report):
    """Moves inner nodes so every stair and escalator gets the run its height needs."""
    nodes = st["nodes"]
    pos = {n: np.array(v["at"], float) for n, v in nodes.items()}
    anchor = {n: p.copy() for n, p in pos.items()}
    ease = {n: 0.0 if v.get("pin") else {"exit": 0.0, "edge": 0.0}.get(v["kind"], 1.0) for n, v in nodes.items()}
    hall_of = {}
    for l in st["links"]:
        for a, b in ((l["a"], l["b"]), (l["b"], l["a"])):
            if nodes[a]["kind"] == "edge" and nodes[b]["kind"] == "node" and l["mode"] == WALK:
                hall_of[b] = nodes[a]["hall"], nodes[a]["side"]
    middle = np.mean(list(anchor.values()), axis=0)
    # A walk between two heights that is too steep for a ramp has steps, whatever PID calls it.
    for l in st["links"]:
        a, b = nodes[l["a"]], nodes[l["b"]]
        rise = b["z"] - a["z"]
        run = max(float(np.hypot(*(pos[l["b"]] - pos[l["a"]]))) - 4.0, 0.5)
        if l["mode"] == WALK and "edge" not in (a["kind"], b["kind"]) and abs(rise) > max(0.3, 0.1 * run):
            l["mode"], l["steps"], l["both"] = STAIRS, round(rise / STEP), True
    ends = defaultdict(set)
    for l in st["links"]:
        ends[l["a"]].add(l["b"])
        ends[l["b"]].add(l["a"])

    def landing(n):
        return {"exit": 0.0, "edge": 0.6}.get(nodes[n]["kind"], 2.6 if len(ends[n]) > 1 else 0.6)

    inclines = []
    for l in st["links"]:
        if l["mode"] in (STAIRS, ESCALATOR):
            rise = abs(nodes[l["a"]]["z"] - nodes[l["b"]]["z"])
            inclines.append((l, rise * (1.94 if l["mode"] == STAIRS else 1.732) + landing(l["a"]) + landing(l["b"])))
        elif l["mode"] in (GATE, OUT_GATE):
            inclines.append((l, 4.4))  # room for the validators
    for turn in range(600):
        for l, need in inclines:
            a, b = l["a"], l["b"]
            d = pos[b] - pos[a]
            run = float(np.hypot(*d))
            weight = ease[a] + ease[b]
            if run >= need or not weight:
                continue
            if run < 0.5:
                d = middle - pos[a] if turn % 2 else np.array([1.0, 0.3])
                run = float(np.hypot(*d))
            push = d / max(run, 0.5) * (need - np.hypot(*(pos[b] - pos[a]))) * 0.5
            pos[a] -= push * ease[a] / weight
            pos[b] += push * ease[b] / weight
        pull = 0.03 if turn < 450 else 0.0
        for n in pos:
            pos[n] += (anchor[n] - pos[n]) * pull * ease[n]
            if n in hall_of and ease[n]:
                h = st["halls"][hall_of[n][0]]
                pos[n] = onto(h, hall_of[n][1], pos[n], turn)
    for n, p in pos.items():
        moved = float(np.hypot(*(p - anchor[n])))
        if moved > 12:
            report.append(f"{st['id']} {n}: moved {moved:.0f} m so its stairs fit")
        nodes[n]["at"] = p
        if "shift" in nodes[n]:  # metres along the first hall and across it to the left, as in the drawn plan
            d = np.array(next(iter(st["halls"].values()))["dir"])
            along, across = nodes[n]["shift"]
            nodes[n]["at"] = p + d * along + np.array([-d[1], d[0]]) * across
    pos = {n: v["at"] for n, v in nodes.items()}
    for l, need in inclines:
        run = float(np.hypot(*(pos[l["b"]] - pos[l["a"]])))
        if run < need - 0.6 and l["mode"] in (STAIRS, ESCALATOR):
            report.append(f"{st['id']} {l['id']}: run {run:.1f} m, its rise needs {need:.1f} m")


def onto(hall, side, p, turn):
    """A node reached from the platform stays near the platform's own middle line."""
    c, d = np.array(hall["at"]), np.array(hall["dir"])
    n = np.array([-d[1], d[0]])
    u, v = (p - c) @ d, (p - c) @ n
    lane = 0.0 if hall["island"] else side * (hall["gap"] / 2 + 3.4)
    free = max(0.0, abs(u) - hall["length"] / 2)  # (beyond the platform's end it may wander)
    v = lane + (v - lane) * min(1.0, free / 25) * (0.9 if turn < 450 else 1)
    return c + d * u + n * v


def build(gtfs, tracks, platforms, ground, lines, overrides, report):
    stops = {r["stop_id"]: r for r in table(gtfs, "stops")}
    levels = {r["level_id"]: r for r in table(gtfs, "levels")}
    group = lambda s: s["level_id"].split("L")[0]  # noqa: E731
    members = defaultdict(list)
    for s in stops.values():
        if s["level_id"] in levels:
            members[group(s)].append(s)
    ways = defaultdict(list)
    for p in table(gtfs, "pathways"):
        a, b = stops[p["from_stop_id"]], stops[p["to_stop_id"]]
        if group(a) != group(b):
            report.append(f"{group(a)} {p['pathway_id']}: leaves the station")
            continue
        ways[group(a)].append(p)
    out = []
    for uid in sorted(members, key=lambda u: int(u[1:])):
        out.append(station(uid, members[uid], ways[uid], levels, tracks, platforms, ground, lines, overrides.get(uid, {}), report))
    return out


def station(uid, members, ways, levels, tracks, platforms, ground, lines, fix, report):
    xy = lambda s: np.array(to_local.transform(float(s["stop_lon"]), float(s["stop_lat"])))  # noqa: E731
    boards = sorted((s for s in members if s["location_type"] == "0"), key=lambda s: s["stop_id"])
    name = boards[0]["stop_name"]
    served = [ref for ref, l in lines.items() if any(s["name"] == name for s in l["stations"])]
    if not served:  # (closed in this timetable: the line that runs through it)
        served = [min(lines, key=lambda ref: Line(np.array(lines[ref]["path"], float)).project(xy(boards[0]))[0])]
        report.append(f"{uid} {name}: not in the map's timetable, placed on line {served[0]}")
    st = {"id": uid, "name": name, "nodes": {}, "links": [], "halls": {}}

    by_hall = defaultdict(list)
    for s in boards:
        label = levels[s["level_id"]]["level_name"].split()[-1]
        ref = label if label in lines else served[0]
        by_hall[ref].append(s)
    for ref, pair in sorted(by_hall.items()):
        st["halls"][ref] = hall(uid, ref, pair, members, xy, tracks, platforms, lines, name, fix.get("halls", {}).get(ref, {}), report)

    parent = {}
    for s in members:
        kind = {"2": "exit", "3": "node", "4": "edge"}.get(s["location_type"])
        if not kind:
            continue
        v = {"kind": kind, "at": xy(s), "level": s["level_id"], "index": float(levels[s["level_id"]]["level_index"])}
        if kind == "exit":
            v["name"] = s["stop_name"]
            v["ground"] = ground(*v["at"])
        if kind == "edge":
            parent[s["stop_id"]] = s["parent_station"]
            for ref, h in st["halls"].items():
                for t in h["tracks"]:
                    if t["stop"] == s["parent_station"]:
                        v["hall"], v["side"] = ref, t["side"]
                        t.setdefault("node", s["stop_id"])
        st["nodes"][s["stop_id"]] = v
    for p in sorted(ways, key=lambda p: p["pathway_id"]):
        a, b = p["from_stop_id"], p["to_stop_id"]
        if a not in st["nodes"] or b not in st["nodes"]:
            continue
        if st["nodes"][a]["kind"] == st["nodes"][b]["kind"] == "edge" and p["pathway_mode"] == "1":
            continue  # (along or across one platform)
        if st["nodes"][a]["kind"] == st["nodes"][b]["kind"] == "exit" and p["pathway_mode"] == "1":
            continue  # (along the street)
        st["links"].append({
            "id": p["pathway_id"], "a": a, "b": b, "mode": int(p["pathway_mode"]),
            "both": p["is_bidirectional"] == "1", "steps": int(p.get("stair_count") or 0),
            "time": float(p.get("traversal_time") or 0),
            "sign": p.get("signposted_as") or "", "back": p.get("reversed_signposted_as") or ""})
    for part in ("nodes",):
        for n, change in fix.get(part, {}).items():
            if "lonlat" in change:
                change = {**change, "at": to_local.transform(*change["lonlat"])}
            st["nodes"][n].update({k: np.array(v) if k == "at" else v for k, v in change.items() if k not in ("why", "source")})
    for l in st["links"]:
        l.update({k: v for k, v in fix.get("links", {}).get(l["id"], {}).items() if k not in ("why", "source")})
    street = signs(ways)
    # First with every unnumbered exit free, to see which of them end far below the street.
    shut = closed(st, solve_heights(st, [], {n for n, v in st["nodes"].items() if v.get("name", "").startswith("(")}))
    for n, v in st["nodes"].items():
        if v["kind"] == "exit":
            v["leads"] = "shop" if n in shut else "door" if ground.indoors(*v["at"]) else "street"
            # Stairs that end in a low hall drawn with walls let people out beside it.
            if beside := fix.get("nodes", {}).get(n, {}).get("beside"):
                v["out"] = ground.pavement(*v["at"], low=True) if beside is True else np.add(v["at"], beside)
            elif v["leads"] == "door":
                v["out"] = ground.pavement(*v["at"])
    for n, z in solve_heights(st, report, shut).items():
        st["nodes"][n]["z"] = fix.get("nodes", {}).get(n, {}).get("z", z)
    for ref, h in st["halls"].items():
        for t in h["tracks"]:
            t["z"] = st["nodes"][t["node"]]["z"]
    solve_plan(st, report)
    return pack(st, street)


def hall(uid, ref, pair, members, xy, tracks, platforms, lines, name, fix, report):
    """The two tracks of one line in a station, and the straight platform they share."""
    got = []
    if len(pair) != 2:
        raise SystemExit(f"{uid} {ref}: {len(pair)} platforms")
    for s, (off, pts) in zip(pair, tracks.pair(*map(xy, pair))):
        got.append([s, off, Line(pts), xy(s)])
    axis = got[0][2]
    _, mid = axis.project((got[0][3] + got[1][3]) / 2)
    d0 = axis.dir(mid)
    # How far the platform reaches along the track.
    spans = []
    for outline in platforms:
        centre = (outline.min(0) + outline.max(0)) / 2
        if axis.project(centre)[0] > 16 or math.dist(centre, axis.at(mid)) > 70:
            continue
        u = (outline - axis.at(mid)) @ d0
        v = (outline - axis.at(mid)) @ np.array([-d0[1], d0[0]])
        if 80 < np.ptp(u) < 145 and np.ptp(v) < 30:
            spans.append((float(u.min()), float(u.max())))
    if spans:
        lo, hi = np.median([s[0] for s in spans]), np.median([s[1] for s in spans])
        length = float(np.clip(hi - lo, 100, 118))
        mid += (lo + hi) / 2
        source = "osm"
    else:
        ends = [axis.project(xy(m))[1] for m in members if m["location_type"] == "4" and m["parent_station"] in [s["stop_id"] for s in pair]]
        if len(ends) >= 6:
            mid = (min(ends) + max(ends)) / 2
        length, source = 102.0, "pid"
    c0, d = axis.at(mid), axis.dir(mid)
    # Straight fit of both tracks over the platform.
    chord = axis.at(mid + length / 2) - axis.at(mid - length / 2)
    bend = max(abs(np.cross(np.r_[chord / np.hypot(*chord), 0], np.r_[axis.at(mid + u) - axis.at(mid - length / 2), 0])[2])
               for u in np.linspace(-length / 2, length / 2, 9))
    if bend > 1.5:
        report.append(f"{uid} {ref}: platform bends {bend:.1f} m, drawn straight")
    d = chord / np.hypot(*chord)
    n = np.array([-d[1], d[0]])
    side = [float((l.at(l.project(c0)[1]) - c0) @ n) for _, _, l, _ in got]
    gap = abs(side[1] - side[0])
    at = c0 + n * (side[0] + side[1]) / 2
    island = fix.get("island", gap >= ISLAND)
    if island and gap < 12:
        report.append(f"{uid} {ref}: tracks {gap:.1f} m apart in OSM, set to 12 m")
        gap = 12.0
    # Direction 0 of the line, and which way each track runs (trains keep right).
    line = Line(np.array(lines[ref]["path"], float))
    onward = line.dir(min(max(line.project(at)[1], 3), line.total - 3))
    ends = lines[ref]["stations"][0]["name"], lines[ref]["stations"][-1]["name"]
    out = []
    for (s, off, l, _), v in zip(got, side):
        v -= (side[0] + side[1]) / 2
        rail, reach = tracks.level(l, l.project(at)[1])
        if rail is None:
            report.append(f"{uid} {ref} {s['stop_id']}: no surveyed rail height")
        elif reach > 60:
            report.append(f"{uid} {ref} {s['stop_id']}: rail height interpolated over {reach:.0f} m")
        if off > 6:
            report.append(f"{uid} {ref} {s['stop_id']}: {off:.1f} m from its OSM track")
        ahead = -1.0 if v > 0 else 1.0           # the other track lies on the left
        forward = ahead * (d @ onward) > 0
        out.append({"stop": s["stop_id"], "side": 1 if v > 0 else -1, "ahead": ahead, "rail": rail,
                    "forward": bool(forward), "to": ends[1] if forward else ends[0]})
    if out[0]["side"] == out[1]["side"]:
        raise SystemExit(f"{uid} {ref}: both tracks on one side")
    return {"at": at, "dir": d, "length": length, "gap": gap, "island": island, "tracks": out, "extent": source}


def r(v, n=2):
    return round(float(v), n) + 0.0


def pack(st, street):
    halls = st["halls"]
    origin = np.round(np.mean([h["at"] for h in halls.values()], axis=0), 1)
    asl = round(float(np.mean([v["z"] for v in st["nodes"].values() if v["kind"] == "exit"])), 1)
    at = lambda p: [r(p[0] - origin[0]), r(p[1] - origin[1])]  # noqa: E731
    nodes = []
    for n, v in sorted(st["nodes"].items()):
        o = {"id": n, "kind": v["kind"], "at": at(v["at"]), "z": r(v["z"] - asl)}
        if v["kind"] == "exit":
            o["name"] = v["name"]
            o["street"] = street.get(v["name"], "")
            o["leads"] = v["leads"]
            if v.get("entrance"):
                o["entrance"] = v["entrance"]
            if v.get("out") is not None:
                o["out"] = at(v["out"])
        if v["kind"] == "edge":
            o["hall"], o["side"] = v["hall"], v["side"]
        nodes.append(o)
    keep = ("id", "a", "b", "mode", "both", "steps", "time", "sign", "back")
    return {
        "id": st["id"], "name": st["name"], "origin": [float(origin[0]), float(origin[1])], "asl": asl, "nodes": nodes,
        "links": [{k: l[k] for k in keep if l[k] or k in ("mode", "both")} for l in st["links"]],
        "halls": [{
            "line": ref, "at": at(h["at"]), "dir": [r(h["dir"][0], 5), r(h["dir"][1], 5)], "length": r(h["length"], 1),
            "gap": r(h["gap"]), "island": bool(h["island"]), "extent": h["extent"],
            "tracks": [{"id": t["stop"], "side": t["side"], "ahead": int(t["ahead"]), "forward": t["forward"], "to": t["to"],
                        "z": r(t["z"] - asl), "surveyed": t["rail"] is not None} for t in h["tracks"]],
        } for ref, h in halls.items()]}


def main():
    main_cache = HERE / ".cache"
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--map", type=Path, required=True, help="a built praha_now folder (index.json, metro.json, tiles)")
    ap.add_argument("--cache", type=Path, default=main_cache, help="pipeline cache with pid/, osm/ and dtm/DI/")
    ap.add_argument("--out", type=Path, default=OUT)
    ap.add_argument("--report", type=Path, help="write the disagreements here as well")
    args = ap.parse_args()
    lines = {l["ref"]: l for l in json.loads((args.map / "metro.json").read_text(encoding="utf-8"))["lines"]}
    ways, platforms = osm_tracks(args.cache / "osm" / "praha.osm.pbf")
    tracks = Tracks(ways, rail_heights(args.cache / "dtm" / "DI"))
    overrides = json.loads((HERE / "metro_overrides.json").read_text(encoding="utf-8"))
    report = []
    with zipfile.ZipFile(args.cache / "pid" / "PID_GTFS.zip") as gtfs:
        feed = table(gtfs, "feed_info")[0]
        found = build(gtfs, tracks, platforms, Ground(args.map), lines, overrides, report)
    unknown = sorted(set(overrides) - {s["id"] for s in found})
    if unknown:
        raise SystemExit(f"overrides for unknown stations: {unknown}")
    styles = json.loads((HERE / "metro_styles.json").read_text(encoding="utf-8")) if (HERE / "metro_styles.json").exists() else {}
    for s in found:
        for h in s["halls"]:
            h["style"] = {k: v for k, v in styles.get(s["id"], {}).get("halls", {}).get(h["line"], {}).items() if k not in ("source",)}
    data = {"version": VERSION, "feed": [feed["feed_start_date"], feed["feed_end_date"]], "stations": found}
    text = json.dumps(data, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(text.replace('{"asl"', '\n{"asl"') + "\n", encoding="utf-8", newline="\n")
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text("\n".join(report) + "\n", encoding="utf-8", newline="\n")
    print("\n".join(report))
    print(f"{len(found)} stations, {len(report)} notes, {len(text) / 1e3:.0f} kB")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
