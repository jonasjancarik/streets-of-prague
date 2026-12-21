"""Geometry and export shared by the infrastructure builders."""

import hashlib
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "pipeline"))
from landmark_geometry import Building  # noqa: E402


class Deck:
    """Cross sections in map metres. Station, left XY, right XY, deck elevation (Bpv)."""

    def __init__(self, level, rows):
        self.level = level
        self.rows = np.asarray(rows, dtype=float)
        if (self.rows.ndim != 2 or len(rows) < 2 or self.rows.shape[1] != 6 or not np.isfinite(self.rows).all()
                or np.any(np.diff(self.rows[:, 0]) <= 0)
                or np.any(np.linalg.norm(self.rows[:, 3:5] - self.rows[:, 1:3], axis=1) < 1)):
            raise ValueError("invalid deck sections")

    def point(self, station, across=0, up=0, edge=0):
        """Signed metres right of the axis, or right of the specified edge (-1/+1)."""
        if not self.rows[0, 0] <= station <= self.rows[-1, 0]:
            raise ValueError("outside surveyed deck")
        x, y, xx, yy, z = (np.interp(station, self.rows[:, 0], col) for col in self.rows.T[1:])
        width = np.hypot(xx - x, yy - y)
        if width < 1:
            raise ValueError(f"collapsed deck at station {station}")
        f = (1 + edge) / 2 + across / width
        return np.array([x + f * (xx - x), y + f * (yy - y), z + up])


class Section:
    """One streaming owner. Draw in survey coordinates, quantize about the tile centre."""

    def __init__(self, name, tile, elevation, atlas, grid, deck):
        self.name = name
        self.home = "_".join(map(str, tile))
        self.size = grid["tile"]
        self.centre = (np.array(tile) + .5) * self.size - grid["origin"]
        self.origin = np.array([*self.centre, elevation])
        self.mesh = Building(atlas)
        self.supports = []
        self.deck = deck

    def face(self, points, material, outward):
        p = np.asarray(points) - self.origin
        if np.cross(p[1] - p[0], p[2] - p[0]) @ outward < 0:
            p = p[::-1]
        self.mesh.face(p, material)

    def support(self, ring):
        """Ground collision alone. Never remove buildings or pave the space under a deck."""
        xy = np.round(np.asarray(ring)[:, :2], 3)
        if (len(xy) < 3 or not np.isfinite(xy).all()
                or np.abs(xy - self.centre).max() > self.size / 2 + 1e-6):
            raise ValueError(f"{self.name} needs a ground polygon within its tile")
        self.supports.append([xy.tolist()])

    def export(self, catalog, geo):
        if not all(256 <= n <= 4096 for n in self.mesh.atlas.image.size):
            raise ValueError(f"{self.name} atlas dimensions outside the native landmark range")
        file = f"infrastructure/{self.name}.glb"
        out = ROOT / "public" / file
        out.parent.mkdir(exist_ok=True)
        # A quantization step back from the tile edge keeps decoded vertices inside
        # their owner even after the geographic round trip in both runtimes.
        half = self.size / 2
        if np.abs(np.asarray(self.mesh.vertices)[:, :3]).max() > half + 1e-6:
            raise ValueError(f"{self.name} crosses its tile or vertical extent")
        extent = half * 32767 / 32766 - .001
        # Preserve the input profile alongside the mesh for offline checks
        # against future map builds. No second source of runtime road heights.
        extras = {"deckProfile": {"level": self.deck.level, "rows": self.deck.rows.tolist()}}
        self.mesh.save(out, self.name, "Streets of Prague / IPR Praha 3D bridges (CC BY 4.0)",
                       extent=extent, extras=extras)
        x, y, elevation = self.origin
        catalog["models"].append(dict(name=self.name, file=file, elevation=elevation, floor=False,
                                      origin=geo.transform(x, y), axis=geo.transform(x + 100, y)))
        catalog["placed"].append(dict(name=self.name, home=self.home, tiles=[self.home],
                                      polygons=[], supports=self.supports))
        return file, dict(bytes=out.stat().st_size, sha256=hashlib.sha256(out.read_bytes()).hexdigest())
