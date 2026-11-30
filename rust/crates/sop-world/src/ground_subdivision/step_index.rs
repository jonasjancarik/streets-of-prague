//! Bounded source TerrainStepIndex, shared by a tile worker's ground layers.
use super::{Budget, Error, Limits};
use crate::{bounded::Polygon, source_math::hypot2};
use std::{
    convert::Infallible,
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
type Result<T> = std::result::Result<T, Error<Infallible>>;
const EPS: f64 = 1e-7;
#[derive(Clone, Copy)]
pub struct IndexLimits {
    pub shared: Limits,
    pub points: usize,
    pub segments: usize,
    pub entries: usize,
    pub query_cells: usize,
}
impl Default for IndexLimits {
    fn default() -> Self {
        Self {
            shared: Limits::default(),
            points: 262144,
            segments: 262144,
            entries: 4_000_000,
            query_cells: 4_000_000,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct StepSegment {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub normal: [f64; 2],
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct CellEntry {
    cell: [i64; 2],
    id: usize,
}
struct Data {
    segments: Vec<StepSegment>,
    entries: Vec<CellEntry>,
    bytes: usize,
}
/// Mutable query stamps remain worker-local. Near results retain immutable data
/// and their own accounted IDs after this index or its input tile is retired.
pub struct StepIndex {
    data: Arc<Data>,
    seen: Vec<u32>,
    stamp: u32,
    live: Arc<AtomicUsize>,
    work: u64,
    peak: usize,
    limits: IndexLimits,
}
pub struct NearSteps {
    data: Arc<Data>,
    ids: Vec<usize>,
    live: Arc<AtomicUsize>,
    charge: usize,
    pub work: u64,
    pub peak_bytes: usize,
}
impl NearSteps {
    pub(crate) fn retire_in(self, b: &mut Budget) {
        let charge = self.charge;
        drop(self);
        b.release(charge);
    }
    pub fn ids(&self) -> &[usize] {
        &self.ids
    }
    pub fn segments(&self) -> impl Iterator<Item = StepSegment> + '_ {
        self.ids.iter().map(|&i| self.data.segments[i])
    }
    /// Conservative when several results share data; the host may deduplicate
    /// only after proving their immutable owner identity.
    pub fn retained_bytes(&self) -> usize {
        self.charge + self.data.bytes + size_of::<AtomicUsize>() + 16
    }
}
impl Drop for NearSteps {
    fn drop(&mut self) {
        let old = self.live.fetch_sub(self.charge, Ordering::AcqRel);
        debug_assert!(old >= self.charge);
    }
}
fn valid_limits(l: IndexLimits) -> bool {
    let h = IndexLimits::default();
    l.points <= h.points
        && l.segments <= h.segments
        && l.entries <= h.entries
        && l.query_cells <= h.query_cells
        && l.shared.vertices <= h.shared.vertices
        && l.shared.indices <= h.shared.indices
        && l.shared.bytes <= h.shared.bytes
        && l.shared.work <= h.shared.work
}
fn round(x: f64) -> i64 {
    let lo = x.floor();
    (if x < lo + 0.5 { lo } else { lo + 1. }) as i64
}
fn point_key(p: [f64; 2]) -> [i64; 2] {
    p.map(|v| round(v / EPS))
}
type EdgeKey = [i64; 4];
const EMPTY: EdgeKey = [i64::MIN; 4];
struct Unique {
    keys: Vec<EdgeKey>,
    len: usize,
}
fn slot(keys: &[EdgeKey], key: EdgeKey, b: &mut Budget) -> Result<usize> {
    let mut hash = 0x9e3779b97f4a7c15u64;
    for v in key {
        hash = (hash ^ (v as u64)).wrapping_mul(0xbf58476d1ce4e5b9);
        hash ^= hash >> 27;
    }
    let mut at = hash as usize & (keys.len() - 1);
    loop {
        b.take(1)?;
        if keys[at] == EMPTY || keys[at] == key {
            return Ok(at);
        }
        at = (at + 1) & (keys.len() - 1);
    }
}
impl Unique {
    fn insert(&mut self, key: EdgeKey, max: usize, b: &mut Budget) -> Result<bool> {
        if !self.keys.is_empty() {
            let at = slot(&self.keys, key, b)?;
            if self.keys[at] == key {
                return Ok(false);
            }
        }
        if self.len >= max {
            return Err(Error::Limit);
        }
        if (self.len + 1) * 2 > self.keys.len() {
            let n = self.keys.len().max(8) * 2;
            b.add(n * size_of::<EdgeKey>())?;
            let mut fresh = Vec::new();
            fresh.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
            b.add((fresh.capacity() - n) * size_of::<EdgeKey>())?;
            b.take(n)?;
            fresh.resize(n, EMPTY);
            let old = std::mem::replace(&mut self.keys, fresh);
            b.take(old.len())?;
            for key in old.iter().filter(|&&k| k != EMPTY) {
                let at = slot(&self.keys, *key, b)?;
                self.keys[at] = *key;
            }
            let bytes = old.capacity() * size_of::<EdgeKey>();
            drop(old);
            b.release(bytes);
        }
        let at = slot(&self.keys, key, b)?;
        self.keys[at] = key;
        self.len += 1;
        Ok(true)
    }
}
fn push<T: Copy>(v: &mut Vec<T>, value: T, max: usize, b: &mut Budget) -> Result<()> {
    b.reserve(v, v.len() + 1, max)?;
    b.take(1)?;
    v.push(value);
    Ok(())
}
fn sift(v: &mut [CellEntry], mut root: usize, end: usize, b: &mut Budget) -> Result<()> {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            return Ok(());
        }
        b.take(1)?;
        let mut child = left;
        if left + 1 < end {
            b.take(1)?;
            if v[left] < v[left + 1] {
                child += 1;
            }
        }
        if v[root] >= v[child] {
            return Ok(());
        }
        v.swap(root, child);
        b.take(1)?;
        root = child;
    }
}
fn sort(v: &mut [CellEntry], b: &mut Budget) -> Result<()> {
    for root in (0..v.len() / 2).rev() {
        sift(v, root, v.len(), b)?;
    }
    for end in (1..v.len()).rev() {
        v.swap(0, end);
        b.take(1)?;
        sift(v, 0, end, b)?;
    }
    Ok(())
}
fn lower(v: &[CellEntry], cell: [i64; 2], upper: bool, b: &mut Budget) -> Result<usize> {
    let (mut lo, mut hi) = (0, v.len());
    while lo < hi {
        b.take(1)?;
        let mid = lo + (hi - lo) / 2;
        if v[mid].cell < cell || upper && v[mid].cell == cell {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}
impl StepIndex {
    #[cfg(test)]
    pub(crate) fn set_recorded_stamp(&mut self, stamp: u32) {
        self.stamp = stamp;
    }
    #[cfg(test)]
    pub(crate) fn recorded_stamp(&self) -> u32 {
        self.stamp
    }
    pub fn new(outlines: &[Polygon], limits: IndexLimits) -> Result<Self> {
        let mut b = Budget {
            cancel: None,
            limits: limits.shared,
            bytes: 0,
            peak: 0,
            work: 0,
        };
        Self::new_in(outlines, limits, &mut b)
    }
    /// Internal whole-job constructor. Input outlines are charged while read;
    /// only the completed index remains charged afterwards. Prior work/peak and
    /// every previously retained job buffer stay in the caller's budget.
    pub(crate) fn new_in(
        outlines: &[Polygon],
        mut limits: IndexLimits,
        b: &mut Budget,
    ) -> Result<Self> {
        limits.shared = b.limits;
        if !valid_limits(limits) || outlines.len() > 65536 {
            return Err(Error::Limit);
        }
        let baseline = b.bytes;
        let result = Self::build(outlines, limits, b);
        b.bytes = baseline + result.as_ref().map_or(0, Self::retained_bytes);
        result
    }
    fn build(outlines: &[Polygon], limits: IndexLimits, b: &mut Budget) -> Result<Self> {
        b.add(
            size_of::<Self>()
                + size_of::<Data>()
                + size_of::<Unique>()
                + size_of::<Budget>()
                + size_of::<AtomicUsize>()
                + 32
                + std::mem::size_of_val(outlines),
        )?;
        let (mut points, mut rings) = (0usize, 0usize);
        for polygon in outlines {
            b.take(1)?;
            rings = rings.checked_add(polygon.len()).ok_or(Error::Limit)?;
            if rings > 262144 {
                return Err(Error::Limit);
            }
            b.add(polygon.capacity() * size_of::<Vec<[f64; 2]>>())?;
            for ring in polygon {
                b.take(1)?;
                points = points.checked_add(ring.len()).ok_or(Error::Limit)?;
                if points > limits.points {
                    return Err(Error::Limit);
                }
                b.add(ring.capacity() * 16)?;
                for p in ring {
                    b.take(1)?;
                    if !p.iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
                        return Err(Error::Invalid);
                    }
                }
            }
        }
        let mut segments = Vec::new();
        let mut entries = Vec::new();
        let mut unique = Unique {
            keys: Vec::new(),
            len: 0,
        };
        for polygon in outlines {
            for ring in polygon {
                for i in 0..ring.len() {
                    b.take(1)?;
                    let a = ring[i];
                    let z = ring[(i + 1) % ring.len()];
                    let (dx, dy) = (z[0] - a[0], z[1] - a[1]);
                    let len = hypot2(dx, dy);
                    if len > 100000. {
                        return Err(Error::Invalid);
                    }
                    if len <= EPS {
                        continue;
                    }
                    let (ka, kz) = (point_key(a), point_key(z));
                    let key = if ka < kz {
                        [ka[0], ka[1], kz[0], kz[1]]
                    } else {
                        [kz[0], kz[1], ka[0], ka[1]]
                    };
                    if !unique.insert(key, limits.segments, b)? {
                        continue;
                    }
                    let id = segments.len();
                    push(
                        &mut segments,
                        StepSegment {
                            a,
                            b: z,
                            normal: [-dy / len, dx / len],
                        },
                        limits.segments,
                        b,
                    )?;
                    let lo = [
                        (a[0].min(z[0]) / 16.).floor() as i64,
                        (a[1].min(z[1]) / 16.).floor() as i64,
                    ];
                    let hi = [
                        (a[0].max(z[0]) / 16.).floor() as i64,
                        (a[1].max(z[1]) / 16.).floor() as i64,
                    ];
                    let n = ((hi[0] - lo[0] + 1) as usize)
                        .checked_mul((hi[1] - lo[1] + 1) as usize)
                        .ok_or(Error::Limit)?;
                    if n > limits.entries.saturating_sub(entries.len()) {
                        return Err(Error::Limit);
                    }
                    for x in lo[0]..=hi[0] {
                        for y in lo[1]..=hi[1] {
                            push(
                                &mut entries,
                                CellEntry { cell: [x, y], id },
                                limits.entries,
                                b,
                            )?;
                        }
                    }
                }
            }
        }
        sort(&mut entries, b)?;
        let mut seen = Vec::new();
        b.reserve(&mut seen, segments.len(), limits.segments)?;
        b.take(segments.len())?;
        seen.resize(segments.len(), 0);
        let bytes = size_of::<Data>()
            + 16
            + segments.capacity() * size_of::<StepSegment>()
            + entries.capacity() * size_of::<CellEntry>();
        let data = Arc::new(Data {
            segments,
            entries,
            bytes,
        });
        Ok(Self {
            data,
            seen,
            stamp: 0,
            live: Arc::new(AtomicUsize::new(0)),
            work: b.work,
            peak: b.peak,
            limits,
        })
    }
    pub fn segments(&self) -> &[StepSegment] {
        &self.data.segments
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn peak_bytes(&self) -> usize {
        self.peak
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.data.bytes
            + self.seen.capacity() * 4
            + size_of::<AtomicUsize>()
            + 16
    }
    pub fn outstanding_result_bytes(&self) -> usize {
        self.live.load(Ordering::Acquire)
    }
    pub fn owns(&self, result: &NearSteps) -> bool {
        Arc::ptr_eq(&self.data, &result.data)
    }
    /// A worker query may allocate a bounded result. This is not the allocation-
    /// free player/world query API. Outstanding results remain fully charged.
    pub fn near(&mut self, box_: [f64; 4]) -> Result<NearSteps> {
        if !box_.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
            || box_[0] > box_[2]
            || box_[1] > box_[3]
        {
            return Err(Error::Invalid);
        }
        let mut b = Budget {
            cancel: None,
            limits: self.limits.shared,
            bytes: 0,
            peak: self.peak,
            work: self.work,
        };
        b.add(self.retained_bytes() + self.live.load(Ordering::Acquire) + size_of::<Budget>())?;
        self.near_in(box_, &mut b)
    }
    /// Internal query under the same owner budget used by new_in. The caller
    /// keeps the index and outstanding results charged, and retires result
    /// capacity only after its actual final drop.
    pub(crate) fn near_in(&mut self, box_: [f64; 4], b: &mut Budget) -> Result<NearSteps> {
        if !box_.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
            || box_[0] > box_[2]
            || box_[1] > box_[3]
        {
            return Err(Error::Invalid);
        }
        if b.bytes < self.retained_bytes() + self.live.load(Ordering::Acquire)
            || b.work < self.work
            || b.peak < self.peak
            || b.limits.bytes > self.limits.shared.bytes
            || b.limits.work > self.limits.shared.work
        {
            return Err(Error::Limit);
        }
        let baseline = b.bytes;
        let result = (|| {
            let lo = [
                (box_[0] / 16.).floor() as i64,
                (box_[1] / 16.).floor() as i64,
            ];
            let hi = [
                (box_[2] / 16.).floor() as i64,
                (box_[3] / 16.).floor() as i64,
            ];
            let n = ((hi[0] - lo[0] + 1) as usize)
                .checked_mul((hi[1] - lo[1] + 1) as usize)
                .ok_or(Error::Limit)?;
            if n > self.limits.query_cells {
                return Err(Error::Limit);
            }
            self.stamp = self.stamp.wrapping_add(1);
            if self.stamp == 0 {
                b.take(self.seen.len())?;
                self.seen.fill(0);
                self.stamp = 1;
            }
            let mut ids = Vec::new();
            b.add(size_of::<NearSteps>())?;
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    b.take(1)?;
                    let cell = [x, y];
                    let first = lower(&self.data.entries, cell, false, b)?;
                    let last = lower(&self.data.entries, cell, true, b)?;
                    for entry in &self.data.entries[first..last] {
                        b.take(1)?;
                        let id = entry.id;
                        if self.seen[id] == self.stamp {
                            continue;
                        }
                        self.seen[id] = self.stamp;
                        let s = self.data.segments[id];
                        if s.a[0].max(s.b[0]) < box_[0]
                            || s.a[0].min(s.b[0]) > box_[2]
                            || s.a[1].max(s.b[1]) < box_[1]
                            || s.a[1].min(s.b[1]) > box_[3]
                        {
                            continue;
                        }
                        push(&mut ids, id, self.limits.segments, b)?;
                    }
                }
            }
            let charge = ids.capacity() * size_of::<usize>() + size_of::<NearSteps>();
            let old = self.live.fetch_add(charge, Ordering::AcqRel);
            debug_assert!(old + charge <= self.limits.shared.bytes);
            Ok(NearSteps {
                data: self.data.clone(),
                ids,
                live: self.live.clone(),
                charge,
                work: b.work,
                peak_bytes: b.peak,
            })
        })();
        b.bytes = baseline + result.as_ref().map_or(0, |v| v.charge);
        self.work = b.work;
        self.peak = b.peak;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_constructor_and_queries_keep_prior_charges_and_live_results() {
        fn run(limits: Limits) -> Result<(usize, u64)> {
            let outlines = vec![vec![vec![[0., 0.], [4., 0.], [4., 4.], [0., 4.]]]];
            let mut b = Budget {
                cancel: None,
                limits,
                bytes: 321,
                peak: 999,
                work: 123,
            };
            let mut index = StepIndex::new_in(&outlines, IndexLimits::default(), &mut b)?;
            assert_eq!(b.bytes, 321 + index.retained_bytes());
            assert_eq!(b.work, index.work());
            assert_eq!(b.peak, index.peak_bytes());
            let before = b.bytes;
            let first = index.near_in([-1., -1., 5., 5.], &mut b)?;
            let work = b.work;
            let charge = first.charge;
            assert_eq!(b.bytes, before + charge);
            let second = index.near_in([-1., -1., 5., 5.], &mut b)?;
            assert!(b.work > work);
            assert_eq!(b.bytes, before + charge + second.charge);
            assert_eq!(first.ids(), second.ids());
            assert_eq!(index.outstanding_result_bytes(), charge + second.charge);
            let mut lost_work = Budget {
                cancel: None,
                limits,
                bytes: b.bytes,
                peak: b.peak,
                work: 0,
            };
            let stamp = index.stamp;
            assert!(matches!(
                index.near_in([-1., -1., 5., 5.], &mut lost_work),
                Err(Error::Limit)
            ));
            assert_eq!(index.stamp, stamp);
            let mut lost_bytes = Budget {
                cancel: None,
                limits,
                bytes: index.retained_bytes() + charge,
                peak: b.peak,
                work: b.work,
            };
            assert!(matches!(
                index.near_in([-1., -1., 5., 5.], &mut lost_bytes),
                Err(Error::Limit)
            ));
            assert_eq!(index.stamp, stamp);
            drop(first);
            b.release(charge);
            assert_eq!(index.outstanding_result_bytes(), second.charge);
            let charge = second.charge;
            drop(second);
            b.release(charge);
            assert_eq!(b.bytes, before);
            assert_eq!(index.outstanding_result_bytes(), 0);
            let charge = index.retained_bytes();
            drop(index);
            b.release(charge);
            assert_eq!(b.bytes, 321);
            Ok((b.peak, b.work))
        }
        let (peak, work) = run(Limits::default()).unwrap();
        assert_eq!(
            run(Limits {
                bytes: peak,
                work,
                ..Limits::default()
            })
            .unwrap(),
            (peak, work)
        );
        assert!(matches!(
            run(Limits {
                bytes: peak - 1,
                ..Limits::default()
            }),
            Err(Error::Limit)
        ));
        assert!(matches!(
            run(Limits {
                work: work - 1,
                ..Limits::default()
            }),
            Err(Error::Limit)
        ));
    }
    #[test]
    fn complete_source_cell_membership_matches_flat_storage() {
        use serde::Deserialize;
        #[derive(Deserialize)]
        struct Fixture {
            cases: Vec<Case>,
        }
        #[derive(Deserialize)]
        struct Case {
            outlines: Vec<Polygon>,
            index: Cells,
        }
        #[derive(Deserialize)]
        struct Cells {
            cells: Vec<(String, Vec<usize>)>,
        }
        let f: Fixture = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/ground-cut.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        for c in f.cases {
            let index = StepIndex::new(&c.outlines, IndexLimits::default()).unwrap();
            assert_eq!(
                index.data.entries.len(),
                c.index.cells.iter().map(|(_, v)| v.len()).sum::<usize>()
            );
            for (key, ids) in c.index.cells {
                let (x, y) = key.split_once(',').unwrap();
                let cell: [i64; 2] = [x.parse().unwrap(), y.parse().unwrap()];
                let actual = index
                    .data
                    .entries
                    .iter()
                    .filter(|e| e.cell == cell)
                    .map(|e| e.id)
                    .collect::<Vec<_>>();
                assert_eq!(actual, ids);
            }
        }
    }
    #[test]
    fn actual_source_stamp_wrap_clears_seen_before_reusing_one() {
        let outlines = vec![vec![vec![[0., 0.], [4., 0.], [4., 4.], [0., 4.]]]];
        let mut index = StepIndex::new(&outlines, IndexLimits::default()).unwrap();
        let first = index.near([-1., -1., 5., 5.]).unwrap();
        assert_eq!(index.stamp, 1);
        let expected = first.ids().to_vec();
        drop(first);
        index.stamp = u32::MAX - 1;
        let last = index.near([-1., -1., 5., 5.]).unwrap();
        assert_eq!(last.ids(), expected);
        assert_eq!(index.stamp, u32::MAX);
        drop(last);
        let wrapped = index.near([-1., -1., 5., 5.]).unwrap();
        assert_eq!(wrapped.ids(), expected);
        assert_eq!(index.stamp, 1);
    }
}
