//! Independent visibility cuts can leave a draped edge facing several shorter
//! edges. Split at their existing vertices before narrowing to GPU coordinates.
//! No new samples, no welding across terrace labels, no physical mesh edits.
use super::{Result, g};
use anyhow::{Context, ensure};

struct Budget<'a> {
    left: u64,
    cancel: Option<&'a dyn Fn() -> bool>,
    bytes: usize,
}
impl Budget<'_> {
    fn spend(&mut self, n: usize) -> Result<()> {
        ensure!(!self.cancel.is_some_and(|f| f()), "ground seam cancelled");
        self.left = self
            .left
            .checked_sub(n as u64)
            .context("ground seam work limit")?;
        Ok(())
    }
    fn reserve(&mut self, v: &mut Vec<u32>, n: usize) -> Result<()> {
        if n <= v.capacity() {
            return Ok(());
        }
        // Both buffers can be live during growth.
        ensure!(n <= self.bytes / 4, "ground seam scratch limit");
        let old = v.capacity();
        v.try_reserve_exact(n - v.len())?;
        self.bytes = self
            .bytes
            .checked_sub(v.capacity() * 4)
            .context("ground seam allocation")?
            + old * 4;
        Ok(())
    }
}

fn edge(g: &g::Geometry, e: u32) -> [usize; 2] {
    let i = e as usize;
    [g.indices[i], g.indices[i / 3 * 3 + (i + 1) % 3]]
}

// Only count opposite, collinear half-edges on the same surface. The tolerance
// covers f64 clipping roundoff in metres, far below the GPU position precision.
fn interior(
    g: &g::Geometry,
    sides: Option<&[u8]>,
    [a, b]: [usize; 2],
    [p, q]: [usize; 2],
    end: usize,
) -> bool {
    const EPS: f64 = 1e-8;
    if end == a || end == b || sides.is_some_and(|s| s[a] != s[b] || s[p] != s[a] || s[q] != s[a]) {
        return false;
    }
    let [a, b, p, q, end] = [a, b, p, q, end].map(|i| g.positions[i]);
    let (x, z) = (b[0] - a[0], b[2] - a[2]);
    let l2 = x * x + z * z;
    let along = (end[0] - a[0]) * x + (end[2] - a[2]) * z;
    if along <= 0. || along >= l2 || x * (q[0] - p[0]) + z * (q[2] - p[2]) >= 0. {
        return false;
    }
    let between = |v: [f64; 3]| (x * (v[2] - a[2]) - z * (v[0] - a[0])).powi(2) <= EPS * EPS * l2;
    let key = |v: [f64; 3]| [v[0] as f32, v[2] as f32];
    between(p) && between(q) && key(end) != key(a) && key(end) != key(b)
}

fn packed_open_edges(g: &g::Geometry, open: &mut Vec<u32>, available: usize) -> bool {
    const BITS: usize = 21;
    const COUNT: usize = 1 << BITS;
    let n = g.indices.len();
    // open is already paid. Drop keys before any other scratch is needed.
    if n < 128
        || n > COUNT
        || g.positions.len() > COUNT
        || n * size_of::<u64>() + size_of::<Vec<u64>>() > available
    {
        return false;
    }
    let mut keys = Vec::<u64>::new();
    if keys.try_reserve_exact(n).is_err() || keys.capacity() != n {
        return false;
    }
    for e in 0..n as u32 {
        let [a, b] = edge(g, e);
        let pair = ((a.min(b) as u64) << BITS) | a.max(b) as u64;
        keys.push((pair << BITS) | u64::from(e));
    }
    keys.sort_unstable();
    for (i, &v) in keys.iter().enumerate() {
        let pair = v >> BITS;
        if (i == 0 || keys[i - 1] >> BITS != pair) && (i + 1 == n || keys[i + 1] >> BITS != pair) {
            open.push((v & (COUNT as u64 - 1)) as u32);
        }
    }
    true
}

pub(super) fn emit(
    g: &g::Geometry,
    sides: Option<&[u8]>,
    available: usize,
    limit: u64,
    cancel: Option<&dyn Fn() -> bool>,
    mut out: impl FnMut(usize, [usize; 3], usize) -> Result<()>,
) -> Result<u64> {
    let mut budget = Budget {
        left: limit,
        cancel,
        bytes: available,
    };
    let n = g.indices.len();
    let sort_cost = |n: usize| n * (2 + n.max(1).ilog2() as usize);
    budget.spend(sort_cost(n))?;
    let mut open = Vec::new();
    budget.reserve(&mut open, n)?;
    // Each undirected edge is identified by its two endpoint indices.
    // Sort compact keys when both the key and temporary array fit. Equal
    // endpoints are discarded as a group. Open edges are always restored
    // to input order below, independent of ties in either sorting path.
    if !packed_open_edges(g, &mut open, budget.bytes) {
        open.extend(0..u32::try_from(n)?);
        let key = |e: u32| {
            let [a, b] = edge(g, e);
            [a.min(b), a.max(b)]
        };
        open.sort_unstable_by_key(|&e| key(e));
        let mut len = 0;
        for i in 0..n {
            let k = key(open[i]);
            if (i == 0 || key(open[i - 1]) != k) && (i + 1 == n || key(open[i + 1]) != k) {
                open[len] = open[i];
                len += 1;
            }
        }
        open.truncate(len);
    }
    let len = open.len();
    budget.spend(sort_cost(len) + sort_cost(2 * len))?;
    open.sort_unstable();
    let mut ends = Vec::new();
    budget.reserve(&mut ends, 2 * len)?;
    for &e in &open {
        ends.extend([2 * e, 2 * e + 1]);
    }
    let vertex = |v: u32| edge(g, v / 2)[(v % 2) as usize];
    let x = |v: u32| g.positions[vertex(v)][0];
    ends.sort_unstable_by(|&a, &b| x(a).total_cmp(&x(b)));
    let mut cuts: [Vec<u32>; 3] = Default::default();
    let mut cursor = open.iter().peekable();
    for (i, t) in g.indices.as_chunks::<3>().0.iter().enumerate() {
        budget.spend(3)?;
        for (j, cut) in cuts.iter_mut().enumerate() {
            cut.clear();
            let e = (3 * i + j) as u32;
            if cursor.next_if_eq(&&e).is_none() {
                continue;
            }
            let ab = edge(g, e);
            let [a, b] = ab.map(|k| g.positions[k]);
            let lo = ends.partition_point(|&v| x(v) < a[0].min(b[0]) - 1e-8);
            let hi = ends.partition_point(|&v| x(v) <= a[0].max(b[0]) + 1e-8);
            budget.spend(2 * (1 + ends.len().max(1).ilog2() as usize) + hi - lo)?;
            // The projected point must be inside ab and within 1e-8 m
            // of the line. Leave extra room for world-coordinate roundoff.
            // Charge the complete x interval above, even for distant ends.
            let z_min = a[2].min(b[2]) - 1e-6;
            let z_max = a[2].max(b[2]) + 1e-6;
            for &v in &ends[lo..hi] {
                let p = vertex(v);
                let z = g.positions[p][2];
                if z < z_min || z > z_max {
                    continue;
                }
                if interior(g, sides, ab, edge(g, v / 2), p) {
                    if cut.len() == cut.capacity() {
                        budget.reserve(cut, cut.len().max(2) * 2)?;
                    }
                    cut.push(p as u32);
                }
            }
            if cut.is_empty() {
                continue;
            }
            budget.spend(sort_cost(cut.len()))?;
            let along = |k: u32| {
                let p = g.positions[k as usize];
                (p[0] - a[0]) * (b[0] - a[0]) + (p[2] - a[2]) * (b[2] - a[2])
            };
            cut.sort_unstable_by(|&p, &q| along(p).total_cmp(&along(q)).then(p.cmp(&q)));
            cut.dedup_by_key(|&mut k| {
                let p = g.positions[k as usize];
                [p[0] as f32, p[2] as f32]
            });
        }
        let held = available - budget.bytes;
        let Some(j) = cuts.iter().position(|v| !v.is_empty()) else {
            out(i, *t, held)?;
            continue;
        };
        // Fan the split edge from C. The first and last triangles can
        // themselves have splits along CA and BC respectively.
        let [a, b, c] = [t[j], t[(j + 1) % 3], t[(j + 2) % 3]];
        let points = &cuts[j];
        let mut fan = |mut start: usize, end, apex, other: &[u32]| -> Result<()> {
            for next in other.iter().map(|&v| v as usize).chain([end]) {
                budget.spend(3)?;
                out(i, [start, next, apex], held)?;
                start = next;
            }
            Ok(())
        };
        fan(c, a, points[0] as usize, &cuts[(j + 2) % 3])?;
        for pair in points.windows(2) {
            fan(pair[0] as usize, pair[1] as usize, c, &[])?;
        }
        fan(b, c, points[points.len() - 1] as usize, &cuts[(j + 1) % 3])?;
    }
    Ok(limit - budget.left)
}

// Keep independent Source cuts and drapes. Only the final topology pass
// needs both street materials to see one another's edge vertices.
#[derive(Default)]
pub(in super::super) struct Street {
    geometry: g::Geometry,
    sides: Vec<u8>,
    sett_end: usize,
    pub(in super::super) lay: Option<i16>,
    pieces: Vec<(usize, Option<i16>)>,
}

fn grow<T>(v: &mut Vec<T>, count: usize, free: &mut usize) -> Result<()> {
    let n = v.len().checked_add(count).context("street batch count")?;
    if n <= v.capacity() {
        return Ok(());
    }
    let old = v.capacity();
    let max = *free / size_of::<T>();
    ensure!(n <= max, "street batch growth overlap");
    let target = n.max(old.saturating_mul(2).min(max));
    v.try_reserve_exact(target - v.len())?;
    ensure!(v.capacity() <= max, "street batch capacity");
    *free -= (v.capacity() - old) * size_of::<T>();
    Ok(())
}

impl Street {
    pub(in super::super) fn bytes(&self) -> usize {
        self.geometry.retained_bytes() + self.sides.capacity()
            + self.pieces.capacity() * size_of::<(usize, Option<i16>)>()
    }
    pub(super) fn append(
        &mut self,
        sett: bool,
        g: &g::Geometry,
        sides: Option<&[u8]>,
        mut free: usize,
    ) -> Result<()> {
        let base = self.geometry.positions.len();
        grow(&mut self.geometry.positions, g.positions.len(), &mut free)?;
        grow(&mut self.sides, g.positions.len(), &mut free)?;
        grow(&mut self.geometry.indices, g.indices.len(), &mut free)?;
        // Retain the source polygon's frame through conforming and seam
        // splitting. emit() gives every child its original triangle number.
        if sett && !g.indices.is_empty() && self.pieces.last().and_then(|p| p.1) != self.lay {
            grow(&mut self.pieces, 1, &mut free)?;
            self.pieces.push((self.geometry.indices.len() / 3, self.lay));
        }
        self.geometry.positions.extend_from_slice(&g.positions);
        self.geometry
            .indices
            .extend(g.indices.iter().map(|&i| base + i));
        if let Some(s) = sides {
            self.sides.extend_from_slice(s)
        } else {
            self.sides.resize(self.geometry.positions.len(), 0)
        }
        if sett {
            self.sett_end = self.geometry.indices.len();
        }
        Ok(())
    }
    pub(in super::super) fn finish(
        &self,
        available: usize,
        limit: u64,
        work: &mut u64,
        cancel: Option<&dyn Fn() -> bool>,
        mut out: impl FnMut(bool, Option<i16>, [[f64; 3]; 3], usize) -> Result<()>,
    ) -> Result<()> {
        let limit = limit
            .checked_sub(*work)
            .context("street batch work")?;
        let mut pieces = self.pieces.iter().peekable();
        let mut frame = None;
        *work += emit(
            &self.geometry,
            Some(&self.sides),
            available,
            limit,
            cancel,
            |i, t, bytes| {
                while let Some(&(_, lay)) = pieces.next_if(|p| p.0 <= i) {
                    frame = lay;
                }
                let sett = i * 3 < self.sett_end;
                out(
                    sett,
                    if sett { frame } else { None },
                    t.map(|v| {
                        let [x, h, z] = self.geometry.positions[v];
                        [x, -z, h]
                    }),
                    bytes,
                )
            },
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mesh(positions: Vec<[f64; 3]>, indices: Vec<usize>) -> g::Geometry {
        g::Geometry {
            positions,
            indices,
            extra: None,
        }
    }

    #[test]
    fn packed_keys_match_scalar_boundary_with_duplicate_and_reversed_edges() {
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        for i in 0..64 {
            let at = positions.len();
            let x = i as f64;
            positions.extend([[x, 0., 0.], [x, 0., 1.], [x + 1., 0., 0.]]);
            indices.extend([at, at + 1, at + 2]);
            if i % 2 == 0 {
                indices.extend([at + 2, at + 1, at]);
            }
            if i % 3 == 0 {
                indices.extend([at, at + 1, at + 2]);
            }
        }
        let g = mesh(positions, indices);
        let mut open = Vec::with_capacity(g.indices.len());
        let bytes = g.indices.len() * size_of::<u64>() + size_of::<Vec<u64>>();
        assert!(!packed_open_edges(&g, &mut open, bytes - 1));
        assert!(open.is_empty());
        assert!(packed_open_edges(&g, &mut open, bytes));
        open.sort_unstable();
        let key = |e| {
            let [a, b] = edge(&g, e);
            (a.min(b), a.max(b))
        };
        let all = 0..g.indices.len() as u32;
        let expected = all.clone().filter(|&e| {
            all.clone().filter(|&other| key(e) == key(other)).count() == 1
        }).collect::<Vec<_>>();
        assert!(!expected.is_empty());
        assert_eq!(open, expected);
    }

    #[test]
    fn production_sett_clipping_and_street_material_boundary() -> Result<()> {
        let a = [-4131.069898501615, 13.162088780299712, -2377.84746498032];
        let b = [-4128.83, 13.286685025893462, -2383.85];
        let c = [-4130.830086464915, 13.17614618975847, -2378.4901191663866];
        let mut street = Street { lay: Some(32), ..Street::default() };
        street.append(
            true,
            &mesh(vec![a, b, [-4132., 13., -2382.]], vec![0, 1, 2]),
            None,
            4096,
        )?;
        street.append(
            false,
            &mesh(vec![b, c, [-4127., 13., -2378.]], vec![0, 1, 2]),
            None,
            4096,
        )?;
        let mut out = Vec::new();
        street.finish(4096, super::super::SOURCE_GROUND_WORK, &mut 0, None, |sett, lay, t, held| {
            assert!(held > 0);
            assert_eq!(lay, sett.then_some(32));
            out.push((sett, t));
            Ok(())
        })?;
        assert_eq!(out.len(), 3);
        assert!(out[0].0 && out[1].0 && !out[2].0);
        for (_, t) in out {
            assert!(t.contains(&[c[0], -c[2], c[1]]));
        }
        Ok(())
    }

    #[test]
    fn horizontal_seam_keeps_sub_tolerance_offsets_with_distant_endpoints() -> Result<()> {
        let g = mesh(
            vec![
                [0., 0., 0.],
                [6., 0., 0.],
                [0., 0., 6.],
                [2., 0., -5e-9],
                [4., 0., -5e-9],
                [3., 0., -1.],
                [1., 0., -100.],
                [5., 0., -100.],
                [3., 0., -101.],
            ],
            vec![0, 1, 2, 4, 3, 5, 7, 6, 8],
        );
        let mut first = Vec::new();
        emit(&g, None, 4096, 4096, None, |i, t, _| {
            if i == 0 {
                first.push(t);
            }
            Ok(())
        })?;
        assert_eq!(first.len(), 3);
        assert!(first.iter().flatten().all(|&id| id <= 4));
        for id in [3, 4] {
            assert!(first.iter().flatten().any(|&v| v == id));
        }
        Ok(())
    }

    #[test]
    fn three_split_edges_preserve_area_winding_and_terraces() -> Result<()> {
        let g = mesh(
            vec![
                [0., 0., 0.],
                [6., 0., 0.],
                [0., 0., 6.],
                [2., 0., 0.],
                [4., 0., 0.],
                [3., 0., 3.],
                [0., 0., 3.],
                [3., 0., -1.],
                [5., 0., 5.],
                [-1., 0., 3.],
            ],
            vec![0, 1, 2, 4, 3, 7, 5, 1, 8, 6, 2, 9],
        );
        let mut area = 0.;
        let mut count = 0;
        emit(&g, None, 4096, 4096, None, |i, t, _| {
            if i == 0 {
                let [a, b, c] = t.map(|v| g.positions[v]);
                let cross = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
                assert!(cross > 0.);
                area += cross;
                count += 1;
            }
            Ok(())
        })?;
        assert_eq!((area, count), (36., 5));
        emit(
            &g,
            Some(&[0, 0, 0, 1, 1, 1, 1, 1, 1, 1]),
            4096,
            4096,
            None,
            |i, t, _| {
                assert_eq!(t, g.indices[3 * i..3 * i + 3]);
                Ok(())
            },
        )?;
        Ok(())
    }
    #[test]
    fn intact_diagonal_stays_intact_and_limits_fail_closed() -> Result<()> {
        let g = mesh(
            vec![[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
            vec![0, 1, 2, 2, 3, 0],
        );
        emit(&g, None, 1024, 1024, None, |i, t, _| {
            assert_eq!(t, g.indices[3 * i..3 * i + 3]);
            Ok(())
        })?;
        for (bytes, work, cancel) in [(0, 1024, false), (1024, 0, false), (1024, 1024, true)] {
            assert!(emit(&g, None, bytes, work, Some(&|| cancel), |_, _, _| panic!()).is_err());
        }
        Ok(())
    }
}
