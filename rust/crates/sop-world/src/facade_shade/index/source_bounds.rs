//! Inclusive, conservative query acceleration for authenticated tram requests.
//! This indexes original Source-face AABBs; no triangle or attribute is changed.
use super::{GroundIndex, Meter, Node, Result, Tri, bounds, overlaps};
pub(super) struct SourceBounds {
    triangles: Vec<Tri>,
    nodes: Vec<Node>,
    grid: Option<Grid>,
}
// For large local banks, bin the actual expanded face bounds once.
// The inclusive, monotone projection only selects potential matches.
// Even in the same bin an actual AABB overlap is still mandatory.
const N: usize = 64;
struct Grid {
    lo: [f64; 2],
    scale: [f64; 2],
    heads: Vec<u32>,
    links: Vec<[u32; 2]>,
}
impl Grid {
    fn span(&self, b: [f32; 4]) -> [usize; 4] {
        std::array::from_fn(|i| {
            let k = i % 2;
            (((f64::from(b[i]) - self.lo[k]) * self.scale[k]) as usize).min(N - 1)
        })
    }
    fn new(rows: &[Tri], meter: &mut Meter<'_>) -> Result<Option<Self>> {
        if rows.len() < 2048 {
            return Ok(None);
        }
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for t in rows {
            meter.tick(2)?;
            for k in 0..2 {
                lo[k] = lo[k].min(f64::from(t.bounds[k]));
                hi[k] = hi[k].max(f64::from(t.bounds[k + 2]));
            }
        }
        let scale = std::array::from_fn(|k| N as f64 / (hi[k] - lo[k]));
        if scale.iter().any(|s| !s.is_finite() || *s <= 0.) {
            return Ok(None);
        }
        let mut grid = Self {
            lo,
            scale,
            heads: Vec::new(),
            links: Vec::new(),
        };
        let mut entries = 0;
        for t in rows {
            meter.tick(4)?;
            let [x, y, r, s] = grid.span(t.bounds);
            entries += (r - x + 1) * (s - y + 1);
            // Long cross-map spans keep the complete BVH path.
            if entries > rows.len() * 24 {
                return Ok(None);
            }
        }
        let bytes = N * N * 4 + entries * 8;
        if bytes > meter.limits.bytes.saturating_sub(meter.bytes) / 4 {
            return Ok(None);
        }
        meter.reserve(&mut grid.heads, N * N)?;
        meter.reserve(&mut grid.links, entries)?;
        meter.tick((N * N) as u64)?;
        grid.heads.resize(N * N, 0);
        for (i, t) in rows.iter().enumerate() {
            meter.tick(4)?;
            let [x, y, r, s] = grid.span(t.bounds);
            for z in y..=s {
                for col in x..=r {
                    meter.tick(2)?;
                    let head = &mut grid.heads[z * N + col];
                    grid.links.push([i as u32, *head]);
                    *head = grid.links.len() as u32;
                }
            }
        }
        Ok(Some(grid))
    }
    fn overlaps(&self, rows: &[Tri], b: [f32; 4], meter: &mut Meter<'_>) -> Result<bool> {
        meter.tick(4)?;
        let [x, y, r, s] = self.span(b);
        for z in y..=s {
            for col in x..=r {
                meter.tick(1)?;
                let mut next = self.heads[z * N + col];
                while next != 0 {
                    meter.tick(1)?;
                    let [row, link] = self.links[next as usize - 1];
                    if overlaps(rows[row as usize].bounds, b) {
                        return Ok(true);
                    }
                    next = link;
                }
            }
        }
        Ok(false)
    }
}
impl SourceBounds {
    pub(super) fn prepare(source: &[[[f32; 4]; 3]], meter: &mut Meter<'_>) -> Result<Self> {
        if source.is_empty() || source.len() > meter.limits.source_triangles {
            return Err(super::Error::Limit);
        }
        let mut triangles = Vec::new();
        meter.reserve(&mut triangles, source.len())?;
        for (i, t) in source.iter().enumerate() {
            meter.tick(5)?;
            let b = bounds(t.map(|p| [p[0], p[1], p[2]]));
            triangles.push(Tri {
                owner_source: 0,
                chunk: 0,
                first: i as u32,
                order: i as u32,
                // Include actual Source edges displaced by the final cast.
                // Query admission never certifies coverage on its own.
                bounds: [
                    b[0].next_down(),
                    b[1].next_down(),
                    b[2].next_up(),
                    b[3].next_up(),
                ],
            });
        }
        let mut nodes = Vec::new();
        if let Some(grid) = Grid::new(&triangles, meter)? {
            return Ok(Self {
                triangles,
                nodes,
                grid: Some(grid),
            });
        }
        let capacity = GroundIndex::node_capacity(source.len(), meter)?;
        meter.reserve(&mut nodes, capacity)?;
        GroundIndex::build(&mut triangles, &mut nodes, 0, source.len(), meter)?;
        Ok(Self {
            triangles,
            nodes,
            grid: None,
        })
    }
    pub(super) fn bytes(&self) -> usize {
        self.triangles.capacity() * std::mem::size_of::<Tri>()
            + self.nodes.capacity() * std::mem::size_of::<Node>()
            + self
                .grid
                .as_ref()
                .map_or(0, |g| g.heads.capacity() * 4 + g.links.capacity() * 8)
    }
    pub(super) fn overlaps(&self, b: [f32; 4], meter: &mut Meter<'_>) -> Result<bool> {
        if let Some(g) = &self.grid {
            return g.overlaps(&self.triangles, b, meter);
        }
        self.visit(0, b, meter)
    }
    fn visit(&self, id: u32, b: [f32; 4], meter: &mut Meter<'_>) -> Result<bool> {
        meter.tick(1)?;
        let node = self.nodes[id as usize];
        if !overlaps(node.bounds, b) {
            return Ok(false);
        }
        if node.left != u32::MAX {
            return Ok(self.visit(node.left, b, meter)? || self.visit(node.right, b, meter)?);
        }
        for t in &self.triangles[node.start as usize..node.end as usize] {
            meter.tick(1)?;
            if overlaps(t.bounds, b) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_grid_matches_inclusive_scan_across_bins_and_outer_edges() {
        let face = |x: f32, z: f32| [[x, 0., z, 0.], [x + 0.5, 0., z, 0.], [x, 0., z + 0.5, 0.]];
        let source = (0..2048)
            .map(|i| face((i % 64) as f32, (i / 64) as f32))
            .collect::<Vec<_>>();
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let bank = SourceBounds::prepare(&source, &mut meter).unwrap();
        assert!(bank.grid.is_some());
        assert_eq!(meter.bytes, bank.bytes());
        for x in -2..68 {
            for z in [-1., 0.5, 1.75, 16., 31.5, 33.] {
                let x = x as f32;
                for b in [
                    [x, z, x, z],
                    [x - 3.1, z, x + 0.3, z + 1.25],
                    [x + 0.5, z, x + 0.5, z],
                ] {
                    let direct = bank.triangles.iter().any(|t| overlaps(t.bounds, b));
                    assert_eq!(bank.overlaps(b, &mut meter), Ok(direct));
                }
            }
        }
        meter.cancelled = &|| true;
        assert_eq!(
            bank.overlaps([0.; 4], &mut meter),
            Err(super::super::Error::Cancelled)
        );
    }
    #[test]
    fn inclusive_source_face_bounds_retain_all_touching_and_overlapping_receivers() {
        let source = [
            [[0., 0., 0., 1.], [1., 0., 0., 0.], [0., 0., 1., 0.]],
            [[10., 0., 10., 0.], [11., 0., 10., 1.], [10., 0., 11., 0.]],
        ];
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let index = SourceBounds::prepare(&source, &mut meter).unwrap();
        for x in -2..13 {
            for z in -2..13 {
                let b = [x as f32, z as f32, (x + 1) as f32, (z + 1) as f32];
                let linear = source
                    .iter()
                    .any(|t| overlaps(bounds(t.map(|p| [p[0], p[1], p[2]])), b));
                assert_eq!(index.overlaps(b, &mut meter).unwrap(), linear);
            }
        }
        assert!(index.overlaps([1., 1., 1., 1.], &mut meter).unwrap());
        // A final cast can put the neighboring receiver just beyond the
        // source box. Keep that one-word boundary for the exact seam proof.
        let edge = 1.0_f32.next_up();
        assert!(index.overlaps([edge, 0., edge, 0.], &mut meter).unwrap());
        let outside = edge.next_up();
        assert!(
            !index
                .overlaps([outside, 0., outside, 0.], &mut meter)
                .unwrap()
        );
        assert!(!index.overlaps([4., 4., 5., 5.], &mut meter).unwrap());
        let cancel = || true;
        meter.cancelled = &cancel;
        assert_eq!(
            index.overlaps([0., 0., 1., 1.], &mut meter),
            Err(super::super::Error::Cancelled)
        );
    }
}
