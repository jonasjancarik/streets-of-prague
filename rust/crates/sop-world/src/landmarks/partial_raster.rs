//! A solid survey block can contain several smaller authored buildings.
//! Rasterize only their overlapping spans. A set bit leaves that cell to
//! the authored surface, without clearing any previously drawn obstacle.

use super::{Outcome, Polygon, TileId};
use anyhow::{Result, ensure};

const WORK_LIMIT: usize = 16_777_216;

#[derive(Default)]
pub(crate) struct PartialRaster {
    work: usize,
}

impl PartialRaster {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.work = self.work.saturating_add(n);
        ensure!(
            self.work <= WORK_LIMIT,
            "landmark partial raster work bound"
        );
        Ok(())
    }

    pub(crate) fn paint(
        &mut self,
        sites: &Outcome,
        (tile, solid): (TileId, u32),
        west: f64,
        y: f64,
        first: usize,
        cells: &mut [u8],
    ) -> Result<()> {
        let polygons = sites
            .sites()
            .filter(|s| s.tile == tile && s.partial_solids.binary_search(&solid).is_ok())
            .flat_map(|s| &s.footprints);
        self.spans(polygons, west, y, first, cells)
    }

    fn spans<'a>(
        &mut self,
        polygons: impl Iterator<Item = &'a Polygon> + Clone,
        west: f64,
        y: f64,
        first: usize,
        cells: &mut [u8],
    ) -> Result<()> {
        // Keep only one machine word of scratch, irrespective of tile size.
        for (i, chunk) in cells.chunks_mut(64).enumerate() {
            self.charge(chunk.len())?;
            let x = |k: usize| west + ((first + i * 64 + k) as f64 + 0.5) / 2.;
            let mut hidden = 0u64;
            for polygon in polygons.clone() {
                let Some((outer, holes)) = polygon.split_first() else {
                    continue;
                };
                let mut mask = self.ring(outer, y, chunk.len(), x)?;
                for hole in holes {
                    if mask == 0 {
                        break;
                    }
                    mask &= !self.ring(hole, y, chunk.len(), x)?;
                }
                hidden |= mask;
            }
            for (k, cell) in chunk.iter_mut().enumerate() {
                #[cfg(test)]
                assert_eq!(
                    hidden & (1 << k) != 0,
                    polygons
                        .clone()
                        .any(|p| crate::bounded::in_polygon(p, x(k), y)),
                    "partial raster mismatch at {}, {y}",
                    x(k)
                );
                if hidden & (1 << k) == 0 {
                    *cell = 1;
                }
            }
        }
        Ok(())
    }

    fn ring(
        &mut self,
        ring: &[[f64; 2]],
        y: f64,
        len: usize,
        x: impl Fn(usize) -> f64,
    ) -> Result<u64> {
        self.charge(ring.len())?;
        if ring.len() < 3 {
            return Ok(0);
        }
        let mut mask = 0;
        let [mut c, mut d] = ring[ring.len() - 1];
        for &[a, b] in ring {
            if (b > y) != (d > y) {
                // Use the exact operand order and strict boundary of in_ring.
                // Toggle the prefix left of this crossing in a single XOR.
                let crossing = (c - a) * (y - b) / (d - b) + a;
                let (mut lo, mut hi) = (0, len);
                while lo < hi {
                    self.charge(1)?;
                    let mid = (lo + hi) / 2;
                    if x(mid) < crossing {
                        lo = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
                mask ^= if lo == 64 { u64::MAX } else { (1 << lo) - 1 };
            }
            (c, d) = (a, b);
        }
        Ok(mask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_footprints_preserve_holes_edges_and_existing_obstacles() {
        let courtyard = vec![
            vec![[0.25, 0.], [84.25, 0.], [84.25, 4.], [0.25, 4.]],
            vec![[12.25, 1.], [12.25, 3.], [62.25, 3.], [62.25, 1.]],
        ];
        let gate = vec![vec![[18., 0.], [39.75, 4.], [42.25, 0.]]];
        let polygons = [courtyard, gate];
        for y in [0., 0.5, 1., 1.75, 2., 3., 4.] {
            for len in [1, 63, 64, 65, 128, 207] {
                let mut cells = vec![7; len];
                PartialRaster::default()
                    .spans(polygons.iter(), -2., y, 4, &mut cells)
                    .unwrap();
                for (i, cell) in cells.iter().enumerate() {
                    let inside = polygons
                        .iter()
                        .any(|p| crate::bounded::in_polygon(p, i as f64 / 2. + 0.25, y));
                    assert_eq!(*cell, if inside { 7 } else { 1 });
                }
            }
        }
    }

    #[test]
    fn work_limit_includes_crossing_searches() {
        let polygon = vec![vec![[0., 0.], [32., 0.], [32., 2.], [0., 2.]]];
        let mut raster = PartialRaster {
            work: WORK_LIMIT - 64 - 4,
        };
        assert!(
            raster
                .spans(std::iter::once(&polygon), 0., 1., 0, &mut [0; 64])
                .is_err()
        );
    }
}
