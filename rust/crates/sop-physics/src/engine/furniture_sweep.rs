//! Conservative broad phase for one immutable furniture query batch.
//! Each axis wraps every 512 m. Aliases only add candidates. The original
//! 3D test still decides in body order, including at the cell boundaries.
const CELLS: usize = 32;
const CELL: f64 = 16.;

#[derive(Clone, Copy)]
pub(super) struct Sweep<const WORDS: usize> {
    axes: [[[u64; WORDS]; CELLS]; 2],
}

fn cell(x: f64) -> i32 {
    (x / CELL).floor() as i32
}

impl<const WORDS: usize> Sweep<WORDS> {
    pub(super) fn new() -> Self {
        Self {
            axes: [[[0; WORDS]; CELLS]; 2],
        }
    }

    pub(super) fn add(&mut self, i: usize, bounds: [f64; 4]) {
        let mask = 1u64 << (i % 64);
        for (axis, bins) in self.axes.iter_mut().enumerate() {
            let (lo, hi) = (bounds[axis], bounds[axis + 2]);
            let (first, last) = (cell(lo), cell(hi));
            if !lo.is_finite() || !hi.is_finite() || last.saturating_sub(first) >= CELLS as i32 {
                for bin in bins {
                    bin[i / 64] |= mask;
                }
            } else {
                for n in first..=last {
                    bins[n as usize % CELLS][i / 64] |= mask;
                }
            }
        }
    }

    pub(super) fn any<T>(
        &self,
        x: f64,
        z: f64,
        rows: &[T],
        mut test: impl FnMut(&T) -> bool,
    ) -> bool {
        if rows.len() <= 8 || !x.is_finite() || !z.is_finite() {
            return rows.iter().any(test);
        }
        let a = &self.axes[0][cell(x) as usize % CELLS];
        let b = &self.axes[1][cell(z) as usize % CELLS];
        for i in 0..rows.len().div_ceil(64) {
            let mut bits = a[i] & b[i];
            while bits != 0 {
                let j = 64 * i + bits.trailing_zeros() as usize;
                if j >= rows.len() {
                    break;
                }
                if test(&rows[j]) {
                    return true;
                }
                bits &= bits - 1;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_edges_aliases_and_large_sweeps_retain_order() {
        let mut sweep = Sweep::<6>::new();
        let rows: Vec<_> = (0..384)
            .map(|i| {
                let x = 16. * (i as f64 - 193.);
                let d = [0., 4., 16., 40., 513., 1e9][i % 6];
                let bounds = [x - d, -x - d, x + d, -x + d];
                sweep.add(i, bounds);
                (i, bounds)
            })
            .collect();
        for n in [0, 1, 8, 9, 63, 64, 65, 256, 384] {
            for x in [
                -1e9, -3104., -512., -16.001, -16., -0.001, 0., 16., 512., 3040., 1e9,
            ] {
                for z in [0., -x, x, x + 0.0001] {
                    let inside = |[a, b, c, d]: [f64; 4]| a <= x && x <= c && b <= z && z <= d;
                    let mut hits = Vec::new();
                    assert!(!sweep.any(x, z, &rows[..n], |&(i, r)| {
                        if inside(r) {
                            hits.push(i);
                        }
                        false
                    }));
                    assert!(
                        hits.into_iter()
                            .eq(rows[..n].iter().filter(|(_, r)| inside(*r)).map(|r| r.0))
                    );
                }
            }
        }
    }
}
