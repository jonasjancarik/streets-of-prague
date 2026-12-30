"""A second, deliberately weak, witness to a road's surfacing.

Read only the road axes from the same local IPR Praha DI archives as di_tracks.
PrevazujiciPovrch is a *predominant* material. Code 1 can also mean an
unidentified hard surface. Neither code supersedes an explicit OSM surface.
"""

import re
import zipfile

import numpy as np
import shapely
from pyproj import Transformer

import di_tracks


def records(text):
    """Ground-level road sections only. Never pair an attribute with the next feature."""
    for record in re.findall(r"<osapok:ZaznamObjektu>(.*?)</osapok:ZaznamObjektu>", text, re.S):
        if ("<atr:TypUsekuPozemniKomunikace>1<" not in record
                or "<atr:UrovenUmisteniObjektuDI>0<" not in record):
            continue
        surface = re.search(r"<atr:PrevazujiciPovrch>([13])<", record)
        pos = re.search(r"<gml:posList>([^<]+)<", record)
        if surface and pos:
            xyz = np.fromstring(pos[1], sep=" ")
            if len(xyz) >= 6 and len(xyz) % 3 == 0:
                yield xyz.reshape(-1, 3)[:, :2], "sett" if surface[1] == "3" else "road"


def read(crs, bbox):
    """Project just the local axes. Old or offline builds can have no DI at all."""
    paths = di_tracks.local()
    if not paths:
        return []
    x0, y0, x1, y1 = di_tracks.TO_JTSK.transform_bounds(*bbox)
    project = Transformer.from_crs(4326, crs, always_xy=True)
    axes, surfaces = [], []
    for path in paths:
        with zipfile.ZipFile(path) as z:
            text = z.read(next(n for n in z.namelist() if n.endswith(".xml"))).decode("utf-8")
        for points, surface in records(text):
            if (points[:, 0].max() < x0 - 20 or points[:, 0].min() > x1 + 20
                    or points[:, 1].max() < y0 - 20 or points[:, 1].min() > y1 + 20):
                continue
            axes.append(points)
            surfaces.append(surface)
    if not axes:
        return []
    lengths = [len(axis) for axis in axes]
    lon, lat = di_tracks.TO_WGS.transform(*np.concatenate(axes).T)
    xy = np.column_stack(project.transform(lon, lat))
    lines = shapely.linestrings(xy, indices=np.repeat(np.arange(len(axes)), lengths))
    return list(zip(lines, surfaces))


def match(ways, axes):
    """Agree at four of five stations, including direction and proximity.

    A crossing, a parallel side street or the continuation beyond the end of
    a short survey segment mustn't supply the material for a whole OSM way.
    """
    if not ways or not axes:
        return [None] * len(ways)
    lines, materials = zip(*axes)
    tree = shapely.STRtree(lines)
    roads = np.repeat(np.asarray(ways), 5)
    at = np.tile([.1, .3, .5, .7, .9], len(ways)) * shapely.length(roads)
    stations = shapely.line_interpolate_point(roads, at)
    i, j = tree.query(stations, predicate="dwithin", distance=2.)

    def tangent(paths, s):
        def coords(d):
            return shapely.get_coordinates(shapely.line_interpolate_point(paths, d))
        return coords(s + 1.) - coords(np.maximum(0., s - 1.))

    surveyed = tree.geometries[j]
    a = tangent(roads[i], at[i])
    b = tangent(surveyed, shapely.line_locate_point(surveyed, stations[i]))
    parallel = np.abs((a * b).sum(axis=1)) > .94 * np.linalg.norm(a, axis=1) * np.linalg.norm(b, axis=1)
    # Conflicting surveys at the same station are an abstention.
    votes = np.zeros(len(stations), np.uint8)
    np.bitwise_or.at(votes, i[parallel], np.where(np.asarray(materials)[j[parallel]] == "sett", 1, 2).astype(np.uint8))
    votes = votes.reshape(-1, 5)
    return ["sett" if stone else "road" if hard else None
            for stone, hard in zip((votes == 1).sum(axis=1) >= 4, (votes == 2).sum(axis=1) >= 4)]
