//! Keep the first sweep when it fits. A compact rectangular grid replaces
//! the stable sort for local streets. Distant outliers and tight budgets
//! fall back to the exact two-pass sparse index.
use super::{Segment, cell_span};
use std::mem::size_of;

#[derive(Default)]
pub(super) struct Staging {
    rows: Vec<Segment>,
    lo: [i64; 2],
    hi: [i64; 2],
}
pub(super) struct Grid {
    lo: [i64; 2],
    shape: [usize; 2],
    // Cell starts, sentinel, then segment ordinals in Source order.
    words: Vec<u32>,
}
impl Staging {
    pub(super) fn push(&mut self, s: Segment, lo: [i64; 2], hi: [i64; 2], budget: usize) -> bool {
        if self.rows.is_empty() {
            self.lo = lo;
            self.hi = hi;
        }
        for axis in 0..2 {
            self.lo[axis] = self.lo[axis].min(lo[axis]);
            self.hi[axis] = self.hi[axis].max(hi[axis]);
            if self.hi[axis].abs_diff(self.lo[axis]) >= 256 {
                return false;
            }
        }
        if self.rows.len() == self.rows.capacity() {
            let old = self.rows.capacity();
            let extra = if old >= 8192 { old / 2 } else { old.max(128) };
            // Old allocation and complete replacement can overlap.
            if old * 2 + extra > budget / size_of::<Segment>()
                || self.rows.try_reserve_exact(extra).is_err()
                || self.rows.capacity() != old + extra
            {
                return false;
            }
        }
        self.rows.push(s);
        true
    }
    pub(super) fn finish(self, cells: usize, budget: usize) -> Option<(Vec<Segment>, Grid)> {
        let shape = std::array::from_fn::<_, 2, _>(|i| (self.hi[i] - self.lo[i] + 1) as usize);
        let header = shape[0] * shape[1] + 1;
        let len = header.checked_add(cells)?;
        u32::try_from(len).ok()?;
        let bytes =
            (self.rows.capacity() * size_of::<Segment>()).checked_add(len.checked_mul(4)?)?;
        // Don't take credit away from the subsequent car constructor.
        if bytes > budget
            || bytes
                > (self.rows.len() * size_of::<Segment>())
                    .saturating_add(cells.saturating_mul(size_of::<super::Cell>()))
        {
            return None;
        }
        let mut words = Vec::<u32>::new();
        words.try_reserve_exact(len).ok()?;
        if words.capacity() != len {
            return None;
        }
        words.resize(len, 0);
        let indices = |s| {
            let [lo, hi] = cell_span(s);
            (lo[0]..=hi[0]).flat_map(move |x| {
                let base = (x - self.lo[0]) as usize * shape[1];
                (lo[1]..=hi[1]).map(move |y| base + (y - self.lo[1]) as usize)
            })
        };
        for &s in &self.rows {
            for i in indices(s) {
                words[i] += 1;
            }
        }
        let mut end = header as u32;
        for count in &mut words[..header] {
            end += *count;
            *count = end;
        }
        // Fill backwards so the end offsets become starts in place.
        for (id, &s) in self.rows.iter().enumerate().rev() {
            for i in indices(s) {
                words[i] -= 1;
                let dst = words[i] as usize;
                words[dst] = id as u32;
            }
        }
        Some((
            self.rows,
            Grid {
                lo: self.lo,
                shape,
                words,
            },
        ))
    }
}
impl Grid {
    pub(super) fn bytes(&self) -> usize {
        self.words.capacity() * size_of::<u32>()
    }
    pub(super) fn at(&self, key: [i64; 2]) -> &[u32] {
        let mut i = 0;
        for (axis, k) in key.into_iter().enumerate() {
            if k < self.lo[axis] || k.abs_diff(self.lo[axis]) >= self.shape[axis] as u64 {
                return &[];
            }
            i = i * self.shape[axis] + (k - self.lo[axis]) as usize;
        }
        &self.words[self.words[i] as usize..self.words[i + 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sparse_outliers_and_tight_loans_decline_staging() {
        let s = super::Segment {
            a: [-4., 1.],
            b: [4., 1.],
            clearance: 1.25,
        };
        let [lo, hi] = super::cell_span(s);
        let mut rows = super::Staging::default();
        assert!(!rows.push(s, lo, hi, 16));
        assert_eq!(rows.rows.capacity(), 0);
        assert!(rows.push(s, lo, hi, 65536));
        assert!(!rows.push(s, lo, [i64::MAX, hi[1]], 65536));
    }

    use super::super::Clearance;
    use crate::{
        MapIndex,
        parking_inputs::neighbors::{Metadata, Neighbor, Neighborhood},
        streaming::TileId,
    };
    use sop_core::network::{DriveGraph, GraphBudget, GraphLimits};
    use std::{sync::Arc, time::Instant};

    #[test]
    fn production_sweeps_match_every_sparse_cell_in_order() {
        let path = std::env::var_os("SOP_NATIVE_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public/data/praha_now")
            });
        let index =
            Arc::new(MapIndex::decode(&std::fs::read(path.join("index.json")).unwrap()).unwrap());
        let credit = 192 * 1024 * 1024;
        for TileId(x, y) in [TileId(50, 58), TileId(55, 54), TileId(55, 58)] {
            let mut rows = Vec::new();
            for i in x - 1..=x + 1 {
                for j in y - 1..=y + 1 {
                    let tile = TileId(i, j);
                    if !index.contains_tile(tile) {
                        continue;
                    }
                    let bytes = std::fs::read(path.join(format!("tiles/{i}_{j}.json"))).unwrap();
                    rows.push(Metadata::prepare(&index, tile, &bytes, credit).unwrap());
                }
            }
            let mut neighbors = Neighborhood::new(TileId(x, y));
            for row in &rows {
                neighbors.insert(Neighbor::metadata(row)).unwrap();
            }
            let bounds = rows
                .iter()
                .find(|r| r.receipt.tile() == TileId(x, y))
                .unwrap()
                .receipt
                .bounds();
            let mut graph = DriveGraph::with_budget(GraphBudget::new(GraphLimits::default()));
            let _batch = neighbors.add_drive(&index, &mut graph, credit).unwrap();
            let start = Instant::now();
            let old = Clearance::build(&graph, bounds, credit, false).unwrap();
            let baseline = start.elapsed();
            let start = Instant::now();
            let new = Clearance::prepare(&graph, bounds, credit).unwrap();
            eprintln!(
                "{x}_{y}: {} sweeps {} entries {:?} -> {:?}, {} -> {} bytes",
                old.segments.len(),
                old.cells.len(),
                baseline,
                start.elapsed(),
                old.retained_bytes(),
                new.retained_bytes()
            );
            assert_eq!(old.work, new.work);
            assert!(new.retained_bytes() <= old.retained_bytes());
            assert_eq!(old.segments.len(), new.segments.len());
            for (a, b) in old.segments.iter().zip(&new.segments) {
                assert_eq!((a.a, a.b, a.clearance), (b.a, b.b, b.clearance));
            }
            let grid = new.packed.as_ref().unwrap();
            let mut count = 0;
            for bucket in old.cells.chunk_by(|a, b| a.at == b.at) {
                let key = bucket[0].at;
                let ids = grid.at(key);
                assert!(ids.iter().copied().eq(bucket.iter().map(|c| c.segment)));
                count += ids.len();
                let p = key.map(|n| n as f64 * 10.);
                assert_eq!(new.clear(p, 1.1).unwrap(), old.clear(p, 1.1).unwrap());
            }
            assert_eq!(count + grid.shape[0] * grid.shape[1] + 1, grid.words.len());
            assert!(grid.at([i64::MAX, i64::MIN]).is_empty());
        }
    }
}
