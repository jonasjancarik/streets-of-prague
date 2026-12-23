"""Shapely's overlays, made again more carefully where GEOS gives up.

Now and then GEOS stops at "TopologyException: found non-noded intersection" on edges
that nearly coincide. Which shapes do it depends on the last bits of their coordinates, so
a map that builds on an ARM Mac can stop on a Windows PC, an hour into a step. Importing
this module (build_cache.py does, which the steps all import) wraps the overlays: one that
works is exactly as before; one that fails is made again from repaired shapes, then on finer
to coarser grids, up to a millimetre, and said on stderr."""

import sys

import numpy as np
import shapely

GRIDS = (None, 1e-6, 1e-4, 1e-3)  # m
PAIRS = ("difference", "intersection", "symmetric_difference", "union")


def _again(name, make, first):
    for grid in GRIDS:
        try:
            got = make({} if grid is None else {"grid_size": grid})
        except shapely.errors.GEOSException:
            continue
        where = [round(float(v), 1) for v in shapely.total_bounds(got)]
        print(f"  geometry: {name} made again{'' if grid is None else f' on a {grid:g} m grid'} within {where} ({str(first)[:90]})",
              file=sys.stderr, flush=True)
        return got
    raise first


def _pair(name, plain):
    def overlay(a, b, grid_size=None, **kwargs):
        try:
            return plain(a, b, grid_size=grid_size, **kwargs)
        except shapely.errors.GEOSException as e:
            first = e
        if grid_size is not None or kwargs:
            raise first
        if np.ndim(a) or np.ndim(b):  # one by one, so only what fails is made another way
            a, b = np.broadcast_arrays(np.asarray(a, dtype=object), np.asarray(b, dtype=object))
            out = np.empty(a.shape, dtype=object)
            for k in np.ndindex(a.shape):
                out[k] = overlay(a[k], b[k])
            return out
        a, b = shapely.make_valid(a), shapely.make_valid(b)
        return _again(name, lambda more: plain(a, b, **more), first)
    overlay.plain = plain
    return overlay


def _all(plain):
    def union_all(geometries, grid_size=None, axis=None, **kwargs):
        try:
            return plain(geometries, grid_size=grid_size, axis=axis, **kwargs)
        except shapely.errors.GEOSException as e:
            first = e
        if grid_size is not None or kwargs or (axis is not None and np.ndim(geometries) > 1):
            raise first
        parts = shapely.make_valid(np.asarray(geometries, dtype=object).ravel())
        return _again("union_all", lambda more: plain(parts, **more), first)
    union_all.plain = plain
    return union_all


def install():
    for name in PAIRS:
        if not hasattr(getattr(shapely, name), "plain"):
            setattr(shapely, name, _pair(name, getattr(shapely, name)))
    if not hasattr(shapely.union_all, "plain"):
        shapely.union_all = _all(shapely.union_all)


install()
