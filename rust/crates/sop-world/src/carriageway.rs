//! Source carriageway.ts: immutable bottom-up, 2 cells/m even-odd mask.
//! The caller owns effective road/sett/dirt/parking/trambed readiness. A missing
//! source provider is None at the owner; it must never become an empty Mask.
use crate::bounded::Polygon;
pub const MAX_CELLS: usize = 16 * 1024 * 1024;
// A tile streams one polygon at a time. Keep the former 1 MiB scratch
// envelope for actual intersections independently of aggregate input size.
const BAND_ROWS: usize = 32;
const MAX_XS: usize = 131072;
const MAX_POLYGONS: usize = 65536;
const MAX_RINGS: usize = 131072;
const MAX_VERTICES: usize = 1 << 20;
const SLICE: usize = 1_000_000;
const MAX_WORK: usize = 100_000_000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
    Cancelled,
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
        Self::prepare_cancellable(bounds, polygons, &|| false)
    }
    pub(crate) fn prepare_cancellable<'a>(
        bounds: [f64; 4],
        polygons: impl IntoIterator<Item = &'a Polygon>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self, Error> {
        if cancelled() {
            return Err(Error::Cancelled);
        }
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
        let mut cells = Vec::new();
        cells
            .try_reserve_exact(width * height)
            .map_err(|_| Error::Allocation)?;
        cells.resize(width * height, 0);
        let mut xs = Vec::<f64>::new();
        let mut work = width * height;
        let mut next = work + SLICE;
        let mut charge = |n: usize| {
            work = work
                .checked_add(n)
                .filter(|v| *v <= MAX_WORK)
                .ok_or(Error::Limit)?;
            if work >= next {
                if cancelled() {
                    return Err(Error::Cancelled);
                }
                #[cfg(not(target_arch = "wasm32"))]
                std::thread::yield_now();
                next = work + SLICE;
            }
            Ok::<_, Error>(())
        };
        let mut vertices = 0usize;
        let mut rings = 0usize;
        for (index, polygon) in polygons.into_iter().enumerate() {
            if index >= MAX_POLYGONS {
                return Err(Error::Limit);
            }
            if cancelled() {
                return Err(Error::Cancelled);
            }
            rings = rings
                .checked_add(polygon.len())
                .filter(|v| *v <= MAX_RINGS)
                .ok_or(Error::Limit)?;
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            let start = vertices;
            for ring in polygon {
                vertices = vertices
                    .checked_add(ring.len())
                    .filter(|v| *v <= MAX_VERTICES)
                    .ok_or(Error::Limit)?;
                if vertices - start > MAX_XS {
                    return Err(Error::Limit);
                }
                for &[x, y] in ring {
                    if !x.is_finite() || !y.is_finite() || x.abs() > 1e6 || y.abs() > 1e6 {
                        return Err(Error::Invalid);
                    }
                    lo = lo.min(y);
                    hi = hi.max(y);
                }
            }
            let stride = vertices - start;
            charge(stride + polygon.len())?;
            let j0 = ((lo - bounds[1]) * 2.).floor().max(0.);
            let j1 = ((hi - bounds[1]) * 2.).ceil().min(height as f64 - 1.);
            if stride == 0 || j0 > j1 {
                continue;
            }
            let rows = BAND_ROWS
                .min(MAX_XS / stride)
                .min(j1 as usize + 1 - j0 as usize);
            let needed = rows * stride;
            if needed > xs.len() {
                let target = needed.next_power_of_two();
                // No intersections escape a band. Drop old storage before
                // growing so even the transient peak stays within MAX_XS.
                xs = Vec::new();
                xs.try_reserve_exact(target)
                    .map_err(|_| Error::Allocation)?;
                xs.resize(target, 0.);
            }
            for first in (j0 as usize..=j1 as usize).step_by(rows) {
                let n = rows.min(j1 as usize + 1 - first);
                let mut counts = [0usize; BAND_ROWS];
                let mut ys = [0.; BAND_ROWS];
                for (offset, y) in ys[..n].iter_mut().enumerate() {
                    *y = bounds[1] + ((first + offset) as f64 + 0.5) / 2.;
                }
                let ys = &ys[..n];
                charge(stride + polygon.len())?;
                for ring in polygon {
                    let Some(&last) = ring.last() else { continue };
                    let mut a = last;
                    for &b in ring {
                        // Source (a.y > y) != (b.y > y), including exact
                        // half-cell ties. Preserve original edge direction
                        // and arithmetic order in the intersection itself.
                        let low = a[1].min(b[1]);
                        let high = a[1].max(b[1]);
                        if high > ys[0] && low <= ys[n - 1] && high > low {
                            let begin = ys.partition_point(|&y| y < low);
                            let end = ys.partition_point(|&y| y < high);
                            for row in begin..end {
                                let x = a[0] + ((ys[row] - a[1]) / (b[1] - a[1])) * (b[0] - a[0]);
                                if !x.is_finite() {
                                    return Err(Error::Invalid);
                                }
                                xs[row * stride + counts[row]] = x;
                                counts[row] += 1;
                            }
                        }
                        a = b;
                    }
                }
                for (row, &count) in counts[..n].iter().enumerate() {
                    let intersections = &mut xs[row * stride..row * stride + count];
                    charge(
                        count
                            * (usize::BITS as usize - count.max(1).leading_zeros() as usize + 1)
                            * 16,
                    )?;
                    intersections.sort_unstable_by(f64::total_cmp);
                    let base = (first + row) * width;
                    for pair in intersections.as_chunks::<2>().0 {
                        let i0 = ((pair[0] - bounds[0]) * 2. - 0.5).ceil().max(0.);
                        let i1 = ((pair[1] - bounds[0]) * 2. - 0.5)
                            .floor()
                            .min(width as f64 - 1.);
                        if i0 <= i1 {
                            charge(i1 as usize - i0 as usize + 1)?;
                            cells[base + i0 as usize..=base + i1 as usize].fill(1);
                        }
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
    fn bands_match_source_rows_at_holes_slopes_and_exact_sample_ties() {
        let p = vec![
            vec![[-4., -1.], [8.25, 16.25], [5., 35.25], [-2., 32.25]],
            vec![[1.25, 14.25], [4.75, 15.75], [2.25, 21.25]],
        ];
        let mask = Mask::prepare([-3., 0., 10., 36.], [&p]).unwrap();
        for j in 0..72 {
            let y = (j as f64 + 0.5) / 2.;
            let mut xs = Vec::new();
            for ring in &p {
                for i in 0..ring.len() {
                    let a = ring[(i + ring.len() - 1) % ring.len()];
                    let b = ring[i];
                    if (a[1] > y) != (b[1] > y) {
                        xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
            }
            xs.sort_unstable_by(f64::total_cmp);
            for i in 0..26 {
                let x = -3. + (i as f64 + 0.5) / 2.;
                let expected = xs.chunks_exact(2).any(|p| p[0] <= x && x <= p[1]);
                assert_eq!(mask.at(x, y), expected, "{x} {y}");
            }
        }
    }

    #[test]
    fn dense_union_shares_scratch_and_cancel_never_publishes_a_prefix() {
        let a = vec![vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]];
        let b = vec![vec![[2., 0.], [3., 0.], [3., 1.], [2., 1.]]];
        let inputs = || std::iter::repeat_n(&a, 5000).chain([&b]);
        let bounds = [0., 0., 3., 1.];
        let m = Mask::prepare(bounds, inputs()).unwrap();
        assert_eq!(&m.cells()[..6], &[1, 1, 0, 0, 1, 1]);
        let polls = std::cell::Cell::new(0);
        let result = Mask::prepare_cancellable(bounds, inputs(), &|| {
            polls.set(polls.get() + 1);
            polls.get() > 5
        });
        assert!(matches!(result, Err(Error::Cancelled)));
    }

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
