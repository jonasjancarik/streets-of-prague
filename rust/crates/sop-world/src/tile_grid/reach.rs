//! Street-connected open cells, independent of physical occupancy. The grid
//! uses Canvas row order. Only the initial read visits the south-up base.
use super::{Geo, MAX_CELLS, MAX_SEEDS, Result, ensure};
use crate::roads::clip_segment;
use sop_core::interaction::distance;

#[derive(Default, Debug)]
pub(crate) struct Islands {
    geo: Option<Geo>,
    bits: Vec<u64>,
}
impl Islands {
    pub fn bytes(&self) -> usize {
        self.bits.capacity() * 8
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        let Some(geo) = self.geo else { return false };
        let [w, h] = geo.dimensions();
        geo.index(w, h, x, y)
            .is_some_and(|i| self.bits[i / 64] & (1 << (i % 64)) != 0)
    }
}

// One stack slot per nonempty pending word. Every free cell is removed
// from unseen on enqueue, so even a comb-shaped frontier fits this loan.
struct Flood {
    unseen: Vec<u64>,
    pending: Vec<u64>,
    active: Vec<u32>,
}
impl Flood {
    fn visit(&mut self, i: usize) {
        let word = i / 64;
        let bit = 1u64 << (i % 64);
        if self.unseen[word] & bit == 0 {
            return;
        }
        self.unseen[word] &= !bit;
        if self.pending[word] == 0 {
            self.active.push(word as u32);
        }
        self.pending[word] |= bit;
    }
    fn pop(&mut self) -> Option<usize> {
        let word = *self.active.last()? as usize;
        let bits = &mut self.pending[word];
        let i = word * 64 + bits.trailing_zeros() as usize;
        *bits &= *bits - 1;
        if *bits == 0 {
            self.active.pop();
        }
        Some(i)
    }
}

pub(crate) fn prepare<'a>(
    bounds: [f64; 4],
    garden:Option<[f64;2]>,
    streets: impl Iterator<Item = &'a [[f64; 2]]>,
    open: impl Fn(usize) -> bool,
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<Islands> {
    let [x, y, right, top] = bounds;
    let geo = Geo {
        size: [right - x, top - y],
        origin: [-x, -y],
    };
    ensure!(geo.valid(), "invalid street flood bounds");
    let [w, h] = geo.dimensions();
    let cells = w * h;
    let words = cells.div_ceil(64);
    ensure!(
        cells <= MAX_CELLS && words * 20 <= available,
        "street flood credit"
    );
    ensure!(!cancel(), "street flood cancelled");
    let mut f = Flood {
        unseen: Vec::new(),
        pending: Vec::new(),
        active: Vec::new(),
    };
    f.unseen.try_reserve_exact(words)?;
    f.pending.try_reserve_exact(words)?;
    f.active.try_reserve_exact(words)?;
    ensure!(
        (f.unseen.capacity() + f.pending.capacity()) * 8 + f.active.capacity() * 4 <= available,
        "street flood actual credit"
    );
    f.unseen.resize(words, 0);
    f.pending.resize(words, 0);
    for row in 0..h {
        if row % 8 == 0 {
            ensure!(!cancel(), "street flood cancelled");
        }
        let base = (h - 1 - row) * w;
        for col in 0..w {
            if open(base + col) {
                let i = row * w + col;
                f.unseen[i / 64] |= 1 << (i % 64);
            }
        }
    }

    // tiles.ts samples clipLine output including both endpoints. Reuse
    // the last emitted point across joins, including its rounding.
    if let Some([x,y])=garden && let Some(i)=geo.index(w,h,x,y){f.visit(i);}
    let mut seeds = usize::from(garden.is_some());
    let mut work = 0;
    for line in streets {
        super::charge(&mut work, line.len() + 1)?;
        let mut previous = None;
        for (index, pair) in line.windows(2).enumerate() {
            if index % 1024 == 0 {
                ensure!(!cancel(), "street seeds cancelled");
            }
            let Some((a, b, ends)) = clip_segment(pair[0], pair[1], bounds) else {
                previous = None;
                continue;
            };
            let [ax, ay] = previous.unwrap_or(a);
            previous = (!ends).then_some(b);
            let dx = b[0] - ax;
            let dy = b[1] - ay;
            let n = (distance(dx, dy) / 3.).ceil();
            ensure!(
                n.is_finite() && n <= MAX_SEEDS as f64,
                "invalid street segment"
            );
            if n == 0. {
                continue;
            } // Source's 0/0 reaches no cell.
            let n = n as usize;
            seeds += n + 1;
            ensure!(seeds <= MAX_SEEDS, "street seed budget");
            for s in 0..=n {
                if let Some(i) = geo.index(
                    w,
                    h,
                    ax + dx * s as f64 / n as f64,
                    ay + dy * s as f64 / n as f64,
                ) {
                    f.visit(i);
                }
            }
        }
    }
    let mut visited = 0;
    while let Some(i) = f.pop() {
        if visited % 8192 == 0 {
            ensure!(!cancel(), "street flood cancelled");
        }
        visited += 1;
        let col = i % w;
        if col > 0 {
            f.visit(i - 1);
        }
        if col + 1 < w {
            f.visit(i + 1);
        }
        if i >= w {
            f.visit(i - w);
        }
        if i + w < cells {
            f.visit(i + w);
        }
    }
    Ok(Islands {
        geo: Some(geo),
        bits: f.unseen,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_street_stays_south_of_wall_across_multiple_words() {
        let street = [[-1., 0.25], [5., 0.25], [22., 0.25]];
        let point = [[1., 1.75]; 2];
        let mask = prepare(
            [0., 0., 20., 2.],
            None,
            [&street[..], &point[..]].into_iter(),
            |i| i / 40 != 1,
            60,
            &|| false,
        )
        .unwrap();
        assert!(!mask.contains(19.75, 0.25));
        assert!(!mask.contains(0.25, 0.75)); // wall, never a 254
        assert!(mask.contains(0.25, 1.25));
        assert!(mask.contains(19.75, 1.75));
        assert_eq!(mask.bytes(), 24);
    }
    #[test]
    fn no_diagonal_leak_or_unpaid_flood() {
        let street = [[0.1, 0.25], [0.2, 0.25]];
        let run = |credit, stop| {
            prepare(
                [0., 0., 1., 1.],
                None,
                std::iter::once(&street[..]),
                |i| i == 0 || i == 3,
                credit,
                &|| stop,
            )
        };
        assert!(run(19, false).is_err());
        assert!(run(20, true).is_err());
        let mask = run(20, false).unwrap();
        assert!(!mask.contains(0.25, 0.25));
        assert!(mask.contains(0.75, 0.75));
    }
}
