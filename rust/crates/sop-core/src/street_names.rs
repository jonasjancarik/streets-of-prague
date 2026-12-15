//! Bounded Source network.ts StreetNames snapshot. Build only at plan creation
//! from complete ordered drive.raw then walk.raw inputs, pinned until dropped.
use crate::{
    interaction::distance,
    network::{GraphBudget, GraphMemory, NetworkError, Point, RawStreetEdge},
};
use std::mem::size_of;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub edges: usize,
    pub segments: usize,
    pub cell_entries: usize,
    pub build_work: usize,
    pub query_work: usize,
    pub bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            edges: 250_000,
            segments: 1_000_000,
            cell_entries: 2_000_000,
            build_work: 256_000_000,
            query_work: 2_000_256,
            bytes: 96 * 1024 * 1024,
        }
    }
}
impl Limits {
    fn check(self) -> Result<(), NetworkError> {
        let max = Self::default();
        if self.edges == 0
            || self.edges > max.edges
            || self.segments == 0
            || self.segments > max.segments
            || self.cell_entries == 0
            || self.cell_entries > max.cell_entries
            || self.build_work == 0
            || self.build_work > max.build_work
            || self.query_work == 0
            || self.query_work > max.query_work
            || self.bytes == 0
            || self.bytes > max.bytes
        {
            return Err(NetworkError::Limit("street names limits"));
        }
        Ok(())
    }
}
#[derive(Clone, Copy)]
struct Input<'a> {
    order: usize,
    edge: &'a RawStreetEdge,
}
struct Segment<'a> {
    a: &'a Point,
    b: &'a Point,
    name: &'a str,
    rank: f64,
}
#[derive(Clone, Copy)]
struct Entry {
    cell: [i32; 2],
    segment: usize,
}
struct Work {
    left: usize,
    used: usize,
}
impl Work {
    fn new(left: usize) -> Self {
        Self { left, used: 0 }
    }
    fn charge(&mut self, n: usize) -> Result<(), NetworkError> {
        self.left = self
            .left
            .checked_sub(n)
            .ok_or(NetworkError::Limit("street names work"))?;
        self.used += n;
        Ok(())
    }
}
/// Input, dedup and index sizes are diagnostics, not readiness for missing edges.
#[derive(Clone, Copy, Debug)]
pub struct Stats {
    pub input_edges: usize,
    pub unique_edges: usize,
    pub segments: usize,
    pub cell_entries: usize,
    pub build_work: usize,
    pub retained_bytes: usize,
}
pub struct StreetNames<'a> {
    segments: Vec<Segment<'a>>,
    entries: Vec<Entry>,
    query_work: usize,
    stats: Stats,
    _memory: GraphMemory,
}
fn bytes<T>(n: usize) -> Result<usize, NetworkError> {
    n.checked_mul(size_of::<T>())
        .ok_or(NetworkError::Limit("street names bytes"))
}
fn buffer<T>(n: usize) -> Result<Vec<T>, NetworkError> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| NetworkError::Limit("street names allocation"))?;
    // Keep the reservation exact rather than accepting an uncharged capacity.
    if v.capacity() != n {
        return Err(NetworkError::Limit("street names capacity"));
    }
    Ok(v)
}
fn coordinate(p: Point) -> Result<(), NetworkError> {
    if p.into_iter().any(|v| !v.is_finite() || v.abs() > 1e7) {
        Err(NetworkError::Invalid("street names coordinates"))
    } else {
        Ok(())
    }
}
fn cell(p: Point) -> [i32; 2] {
    [(p[0] / 20.).floor() as i32, (p[1] / 20.).floor() as i32]
}
/// Source's finite straight interpolation is monotone in each coordinate, so a
/// sampled cell can repeat only consecutively. This is exactly its ordered Set,
/// without allocating a Set for every segment. Arithmetic order matches Source.
fn cells(
    a: Point,
    b: Point,
    work: &mut Work,
    mut emit: impl FnMut([i32; 2]) -> Result<(), NetworkError>,
) -> Result<(), NetworkError> {
    coordinate(a)?;
    coordinate(b)?;
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let n = (distance(dx, dy) / 20.).ceil() as usize + 1;
    let mut previous = None;
    for k in 0..=n {
        work.charge(1)?;
        let key = cell([
            a[0] + (dx * k as f64) / n as f64,
            a[1] + (dy * k as f64) / n as f64,
        ]);
        if previous != Some(key) {
            emit(key)?;
            previous = Some(key);
        }
    }
    Ok(())
}
/// First cell in streetCorner's 3×3 walk containing any sampled segment
/// of this edge. The caller retains edge order within that cell.
pub fn first_neighbour_cell(
    point: Point,
    path: &[Point],
    limit: usize,
) -> Result<(Option<[i32; 2]>, usize), NetworkError> {
    coordinate(point)?;
    let center = cell(point);
    let mut work = Work::new(limit);
    let mut first = None;
    for pair in path.windows(2) {
        work.charge(1)?;
        cells(pair[0], pair[1], &mut work, |key| {
            if key[0].abs_diff(center[0]) <= 1
                && key[1].abs_diff(center[1]) <= 1
                && first.is_none_or(|old| key < old)
            {
                first = Some(key);
            }
            Ok(())
        })?;
    }
    Ok((first, work.used))
}
/// In-place bounded heapsort: every key comparison/swap is charged before work.
/// Original input/segment serials form the tie key, preserving Source order.
fn sort<T, K: Ord>(
    v: &mut [T],
    key: impl Fn(&T) -> K,
    work: &mut Work,
) -> Result<(), NetworkError> {
    fn sift<T, K: Ord>(
        v: &mut [T],
        mut root: usize,
        end: usize,
        key: &impl Fn(&T) -> K,
        work: &mut Work,
    ) -> Result<(), NetworkError> {
        loop {
            let mut child = root * 2 + 1;
            if child >= end {
                return Ok(());
            }
            if child + 1 < end {
                work.charge(1)?;
                if key(&v[child]) < key(&v[child + 1]) {
                    child += 1;
                }
            }
            work.charge(1)?;
            if key(&v[root]) >= key(&v[child]) {
                return Ok(());
            }
            work.charge(1)?;
            v.swap(root, child);
            root = child;
        }
    }
    for start in (0..v.len() / 2).rev() {
        sift(v, start, v.len(), &key, work)?;
    }
    for end in (1..v.len()).rev() {
        work.charge(1)?;
        v.swap(0, end);
        sift(v, 0, end, &key, work)?;
    }
    Ok(())
}
impl<'a> StreetNames<'a> {
    /// The caller supplies COMPLETE actual graph-edge raw records in Source
    /// insertion order. Equal ids are not identity. This snapshot cannot add or
    /// remove edges; no partial output is published on any resource refusal.
    pub fn prepare(
        budget: &GraphBudget,
        ordered: impl IntoIterator<Item = &'a RawStreetEdge>,
        limits: Limits,
    ) -> Result<Self, NetworkError> {
        limits.check()?;
        let scratch_bytes = bytes::<Input<'_>>(limits.edges)?;
        if scratch_bytes > limits.bytes {
            return Err(NetworkError::Limit("street names bytes"));
        }
        let scratch = budget.reserve_memory(scratch_bytes)?;
        let mut input = buffer::<Input<'_>>(limits.edges)?;
        let mut work = Work::new(limits.build_work);
        for edge in ordered {
            work.charge(1)?;
            if input.len() == limits.edges {
                return Err(NetworkError::Limit("street names edges"));
            }
            input.push(Input {
                order: input.len(),
                edge,
            });
        }
        let input_edges = input.len();
        sort(
            &mut input,
            |r| (std::ptr::from_ref(r.edge) as usize, r.order),
            &mut work,
        )?;
        work.charge(input.len())?;
        input.dedup_by(|a, b| std::ptr::eq(a.edge, b.edge));
        sort(&mut input, |r| r.order, &mut work)?;
        let unique_edges = input.len();
        let mut segments = 0usize;
        let mut entries = 0usize;
        for r in &input {
            work.charge(1)?;
            if r.edge.name.as_deref().is_none_or(str::is_empty) {
                continue;
            }
            for pair in r.edge.pts.windows(2) {
                work.charge(1)?;
                segments += 1;
                if segments > limits.segments {
                    return Err(NetworkError::Limit("street names segments"));
                }
                cells(pair[0], pair[1], &mut work, |_| {
                    entries += 1;
                    if entries > limits.cell_entries {
                        Err(NetworkError::Limit("street names cell entries"))
                    } else {
                        Ok(())
                    }
                })?;
            }
        }
        let retained_bytes = bytes::<Segment<'_>>(segments)?
            .checked_add(bytes::<Entry>(entries)?)
            .ok_or(NetworkError::Limit("street names bytes"))?;
        if retained_bytes
            .checked_add(scratch_bytes)
            .is_none_or(|n| n > limits.bytes)
        {
            return Err(NetworkError::Limit("street names bytes"));
        }
        let memory = budget.reserve_memory(retained_bytes)?;
        let mut out_segments = buffer(segments)?;
        let mut out_entries = buffer(entries)?;
        for r in &input {
            work.charge(1)?;
            let Some(name) = r.edge.name.as_deref().filter(|s| !s.is_empty()) else {
                continue;
            };
            for pair in r.edge.pts.windows(2) {
                work.charge(1)?;
                let segment = out_segments.len();
                out_segments.push(Segment {
                    a: &pair[0],
                    b: &pair[1],
                    name,
                    rank: if matches!(r.edge.hw.as_str(), "footway" | "steps") {
                        1.
                    } else {
                        0.
                    },
                });
                cells(pair[0], pair[1], &mut work, |cell| {
                    out_entries.push(Entry { cell, segment });
                    Ok(())
                })?;
            }
        }
        sort(&mut out_entries, |e| (e.cell, e.segment), &mut work)?;
        // Heap buffers retire before their shared-budget reservation.
        drop(input);
        drop(scratch);
        let stats = Stats {
            input_edges,
            unique_edges,
            segments,
            cell_entries: entries,
            build_work: work.used,
            retained_bytes,
        };
        Ok(Self {
            segments: out_segments,
            entries: out_entries,
            query_work: limits.query_work,
            stats,
            _memory: memory,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        self.stats.retained_bytes
    }
    pub fn stats(&self) -> Stats {
        self.stats
    }
    pub fn at(&self, x: f64, y: f64, max_d: f64) -> Result<Option<&'a str>, NetworkError> {
        coordinate([x, y])?;
        if !max_d.is_finite() || max_d < 0. {
            return Err(NetworkError::Invalid("street names distance"));
        }
        let center = cell([x, y]);
        let mut best = None;
        let mut best_d = max_d;
        let mut work = Work::new(self.query_work);
        for i in -1..=1 {
            for j in -1..=1 {
                work.charge(1)?;
                let key = [center[0] + i, center[1] + j];
                let mut lo = 0;
                let mut hi = self.entries.len();
                while lo < hi {
                    work.charge(1)?;
                    let mid = lo + (hi - lo) / 2;
                    if self.entries[mid].cell < key {
                        lo = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
                for entry in &self.entries[lo..] {
                    work.charge(1)?;
                    if entry.cell != key {
                        break;
                    }
                    let s = &self.segments[entry.segment];
                    let d = ranked_distance(x, y, *s.a, *s.b, s.rank);
                    if d < best_d {
                        best_d = d;
                        best = Some(s.name);
                    }
                }
            }
        }
        Ok(best)
    }
}

type StreetHit<'a> = ([i32; 2], bool, u64, usize, &'a str);

/// One streaming HUD lookup over borrowed graph batches. Tile iteration is
/// unordered, so break equal-distance ties by Source cell then graph order.
/// Repeated references to the same edge have identical keys and cannot win twice.
pub struct StreetQuery<'a> {
    point: Point,
    center: [i32; 2],
    best: Option<StreetHit<'a>>,
    radius: f64,
    reach: f64,
    work: Work,
}

impl<'a> StreetQuery<'a> {
    pub fn new(point: Point, radius: f64) -> Result<Self, NetworkError> {
        coordinate(point)?;
        if !radius.is_finite() || radius < 0. {
            return Err(NetworkError::Invalid("street names distance"));
        }
        Ok(Self {
            point,
            center: cell(point),
            best: None,
            radius,
            reach: radius,
            work: Work::new(Limits::default().query_work),
        })
    }

    pub fn visit(
        &mut self,
        edge: &'a RawStreetEdge,
        walk: bool,
        serial: u64,
    ) -> Result<(), NetworkError> {
        self.work.charge(1)?;
        let Some(name) = edge.name.as_deref().filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        let rank = if matches!(edge.hw.as_str(), "footway" | "steps") {
            1.
        } else {
            0.
        };
        let [x, y] = self.point;
        for (index, pair) in edge.pts.windows(2).enumerate() {
            self.work.charge(1)?;
            let (a, b) = (pair[0], pair[1]);
            coordinate(a)?;
            coordinate(b)?;
            let reach = self.reach;
            if x < a[0].min(b[0]) - reach
                || x > a[0].max(b[0]) + reach
                || y < a[1].min(b[1]) - reach
                || y > a[1].max(b[1]) + reach
            {
                continue;
            }
            let d = ranked_distance(x, y, a, b, rank);
            if d > self.radius || (d == self.radius && self.best.is_none()) {
                continue;
            }
            let mut first: Option<[i32; 2]> = None;
            cells(a, b, &mut self.work, |key| {
                if key[0].abs_diff(self.center[0]) <= 1
                    && key[1].abs_diff(self.center[1]) <= 1
                    && first.is_none_or(|old| key < old)
                {
                    first = Some(key);
                }
                Ok(())
            })?;
            let Some(key) = first else { continue };
            if d < self.radius
                || self
                    .best
                    .is_some_and(|(k, w, s, i, _)| (key, walk, serial, index) < (k, w, s, i))
            {
                self.best = Some((key, walk, serial, index, name));
                self.radius = d;
            }
        }
        Ok(())
    }

    pub fn name(self) -> Option<&'a str> {
        self.best.map(|(_, _, _, _, name)| name)
    }
}

fn ranked_distance(x: f64, y: f64, a: Point, b: Point, rank: f64) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let denominator = dx * dx + dy * dy;
    let t = (((x - a[0]) * dx + (y - a[1]) * dy)
        / if denominator == 0. { 1. } else { denominator })
    .clamp(0., 1.);
    distance(x - a[0] - dx * t, y - a[1] - dy * t) + rank * 4.
}

#[cfg(test)]
#[path = "street_names/tests.rs"]
mod tests;
