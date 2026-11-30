//! Source carriageway.ts: immutable bottom-up, 2 cells/m even-odd mask.
//! The caller owns effective road/sett/dirt/parking/trambed readiness. A missing
//! source provider is None at the owner; it must never become an empty Mask.
use crate::bounded::Polygon;
pub const MAX_CELLS: usize = 16 * 1024 * 1024;
const MAX_POLYGONS: usize = 4096;
const MAX_RINGS: usize = 16384;
const MAX_VERTICES: usize = 131072;
const MAX_WORK: usize = 100_000_000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "carriageway mask {self:?}")
    }
}
impl std::error::Error for Error {}
pub struct Mask {
    bounds: [f64; 4],
    width: usize,
    height: usize,
    cells: Vec<u8>,
    work: usize,
}
impl Mask {
    /// Dedicated worker. Groups must match source main.ts's complete effective
    /// road+sett+dirt+parking+trambed union, without kerb fading or Y reversal.
    pub fn prepare<'a>(
        bounds: [f64; 4],
        polygons: impl IntoIterator<Item = &'a Polygon>,
    ) -> Result<Self, Error> {
        if bounds.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
            || bounds[2] <= bounds[0]
            || bounds[3] <= bounds[1]
        {
            return Err(Error::Invalid);
        }
        let w = ((bounds[2] - bounds[0]) * 2.).ceil().max(1.);
        let h = ((bounds[3] - bounds[1]) * 2.).ceil().max(1.);
        if w > 4096. || h > 4096. || w * h > MAX_CELLS as f64 {
            return Err(Error::Limit);
        }
        let (width, height) = (w as usize, h as usize);
        let mut polys = Vec::new();
        let mut vertices = 0usize;
        let mut rings = 0usize;
        for p in polygons {
            if polys.len() == MAX_POLYGONS {
                return Err(Error::Limit);
            }
            rings = rings.checked_add(p.len()).ok_or(Error::Limit)?;
            for ring in p {
                vertices = vertices.checked_add(ring.len()).ok_or(Error::Limit)?;
                if rings > MAX_RINGS || vertices > MAX_VERTICES {
                    return Err(Error::Limit);
                }
                if ring
                    .iter()
                    .flatten()
                    .any(|v| !v.is_finite() || v.abs() > 1e6)
                {
                    return Err(Error::Invalid);
                }
            }
            polys.push(p);
        }
        let mut cells = Vec::new();
        cells
            .try_reserve_exact(width * height)
            .map_err(|_| Error::Allocation)?;
        cells.resize(width * height, 0);
        let mut xs = Vec::new();
        xs.try_reserve_exact(vertices)
            .map_err(|_| Error::Allocation)?;
        let mut work = width * height;
        let mut charge = |n: usize| {
            work = work
                .checked_add(n)
                .filter(|v| *v <= MAX_WORK)
                .ok_or(Error::Limit)?;
            Ok::<_, Error>(())
        };
        for p in polys {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for r in p {
                for v in r {
                    lo = lo.min(v[1]);
                    hi = hi.max(v[1]);
                }
            }
            let j0 = ((lo - bounds[1]) * 2.).floor().max(0.);
            let j1 = ((hi - bounds[1]) * 2.).ceil().min(height as f64 - 1.);
            if j0 > j1 {
                continue;
            }
            for j in j0 as usize..=j1 as usize {
                let y = bounds[1] + (j as f64 + 0.5) / 2.;
                xs.clear();
                for ring in p {
                    charge(ring.len())?;
                    for i in 0..ring.len() {
                        let a = ring[(i + ring.len() - 1) % ring.len()];
                        let b = ring[i];
                        if (a[1] > y) != (b[1] > y) {
                            let x = a[0] + ((y - a[1]) / (b[1] - a[1])) * (b[0] - a[0]);
                            if !x.is_finite() {
                                return Err(Error::Invalid);
                            }
                            xs.push(x);
                        }
                    }
                }
                charge(
                    xs.len()
                        * (usize::BITS as usize - xs.len().max(1).leading_zeros() as usize + 1)
                        * 16,
                )?;
                xs.sort_unstable_by(f64::total_cmp);
                for pair in xs.as_chunks::<2>().0 {
                    let i0 = ((pair[0] - bounds[0]) * 2. - 0.5).ceil().max(0.);
                    let i1 = ((pair[1] - bounds[0]) * 2. - 0.5)
                        .floor()
                        .min(width as f64 - 1.);
                    if i0 <= i1 {
                        charge(i1 as usize - i0 as usize + 1)?;
                        cells[j * width + i0 as usize..=j * width + i1 as usize].fill(1);
                    }
                }
            }
        }
        Ok(Self {
            bounds,
            width,
            height,
            cells,
            work,
        })
    }
    /// Constant work and no allocation. This is a query on a known prepared
    /// tile, not a loaded-world test; the host retains that separate readiness.
    pub fn at(&self, x: f64, y: f64) -> bool {
        let i = ((x - self.bounds[0]) * 2.).floor();
        let j = ((y - self.bounds[1]) * 2.).floor();
        i >= 0.
            && j >= 0.
            && i < self.width as f64
            && j < self.height as f64
            && self.cells[j as usize * self.width + i as usize] == 1
    }
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.heap_bytes()
    }
    pub fn heap_bytes(&self) -> usize {
        self.cells.capacity()
    }
    pub fn work(&self) -> usize {
        self.work
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bottom_up_even_odd_and_explicit_preparation_refusals() {
        let p = vec![
            vec![[0., 0.], [3., 0.], [3., 1.], [0., 1.]],
            vec![[1., 0.], [2., 0.], [2., 1.], [1., 1.]],
        ];
        let m = Mask::prepare([0., 0., 3., 2.], [&p]).unwrap();
        assert!(m.at(0.25, 0.25));
        assert!(!m.at(1.25, 0.25));
        assert!(!m.at(0.25, 1.25));
        assert_eq!(&m.cells()[..6], &[1, 1, 0, 0, 1, 1]);
        assert!(!m.at(f64::NAN, 0.));
        assert!(matches!(
            Mask::prepare([0., 0., 100000., 2.], [&p]),
            Err(Error::Limit)
        ));
        let bad = vec![vec![[f64::NAN, 0.]]];
        assert!(matches!(
            Mask::prepare([0., 0., 3., 2.], [&bad]),
            Err(Error::Invalid)
        ));
    }
}
