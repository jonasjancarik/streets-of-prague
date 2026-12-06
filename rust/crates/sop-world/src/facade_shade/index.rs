use super::{Error, Limits, Meter, Result};
use crate::{bounded::World, chunks::Chunk, streaming::Ticket, tile_job::PreparedTile};
use std::sync::Arc;
/// Strong immutable owners for an admitted worker. Reserve pin_bytes before
/// moving these owners off-thread; a published result uses weak proof instead.
pub struct Ground {
    pub(crate) world: Arc<World>,
    pub(crate) chunks: Arc<Vec<Chunk>>,
    pub ticket: Ticket,
    pub source_digest: [u8; 32],
    pin_bytes: usize,
}
impl Ground {
    pub fn from_tile(ticket: Ticket, p: &PreparedTile) -> Result<Self> {
        let t = p.world.tiles.first().ok_or(Error::Foreign)?;
        if p.world.tiles.len() != 1
            || (t.metadata.i, t.metadata.j) != (ticket.tile.0, ticket.tile.1)
        {
            return Err(Error::Foreign);
        }
        Ok(Self {
            world: p.world.clone(),
            chunks: p.chunks.clone(),
            ticket,
            source_digest: p.source_digest,
            pin_bytes: p
                .ground_world_pin_bytes()
                .checked_add(p.ground_chunks_pin_bytes())
                .ok_or(Error::Limit)?,
        })
    }
    pub fn pin_bytes(&self) -> usize {
        self.pin_bytes
    }
    pub fn matches(&self, p: &PreparedTile) -> bool {
        self.source_digest == p.source_digest
            && Arc::ptr_eq(&self.world, &p.world)
            && Arc::ptr_eq(&self.chunks, &p.chunks)
    }
}
const LEAF_TRIANGLES: usize = 8;
#[derive(Clone, Copy)]
struct Tri {
    owner: u32,
    chunk: u32,
    first: u32,
    order: u32,
    bounds: [f32; 4],
}
#[derive(Clone, Copy)]
struct Node {
    bounds: [f32; 4],
    start: u32,
    end: u32,
    left: u32,
    right: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct GroundTriangle {
    pub points: [[f64; 3]; 3],
    pub order: u32,
}
pub struct GroundIndex<'a> {
    owners: &'a [Ground],
    triangles: Vec<Tri>,
    nodes: Vec<Node>,
    work: u64,
    bytes: usize,
    limits: Limits,
}
fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}
fn bounds(p: [[f32; 3]; 3]) -> [f32; 4] {
    [
        p.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min),
        p.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min),
        p.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max),
        p.iter().map(|p| p[2]).fold(f32::NEG_INFINITY, f32::max),
    ]
}
fn nonvertical(p: [[f32; 3]; 3]) -> bool {
    let [a, b, c] = p.map(|p| p.map(f64::from));
    ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() > 1e-14
}
impl<'a> GroundIndex<'a> {
    pub fn prepare(
        owners: &'a [Ground],
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self> {
        Self::prepare_in_bounds(owners, limits, cancelled, None)
    }
    /// Optional conservative source XY extent. All ground faces are still
    /// scanned/charged; only faces that cannot intersect any source face are
    /// omitted from the worker-local index. Query/overlap ordering is unchanged.
    pub(crate) fn prepare_in_bounds(
        owners: &'a [Ground],
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
        source_bounds: Option<[f32; 4]>,
    ) -> Result<Self> {
        limits.validate()?;
        if owners.is_empty() || owners.len() > 9 {
            return Err(Error::MissingGround);
        }
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: std::mem::size_of::<Self>(),
            cancelled,
        };
        let mut count = 0usize;
        for (oi, o) in owners.iter().enumerate() {
            if !Arc::ptr_eq(&owners[0].world.index, &o.world.index)
                || owners[..oi].iter().any(|a| a.ticket.tile == o.ticket.tile)
            {
                return Err(Error::Foreign);
            }
            for c in o
                .chunks
                .iter()
                .filter(|c| c.role.ground_level() == Some(0) && c.visibility.visible(true, false))
            {
                for t in c.indices.as_chunks::<3>().0 {
                    meter.tick(1)?;
                    let p = t.map(|i| c.vertices[i as usize].position);
                    if p.iter().flatten().any(|v| !v.is_finite()) {
                        return Err(Error::Invalid);
                    }
                    if nonvertical(p) && source_bounds.is_none_or(|b| overlaps(bounds(p), b)) {
                        count = count.checked_add(1).ok_or(Error::Limit)?;
                    }
                }
            }
        }
        let mut triangles = Vec::new();
        meter.reserve(&mut triangles, count)?;
        let mut order = 0u32;
        for (oi, o) in owners.iter().enumerate() {
            for (ci, c) in o.chunks.iter().enumerate().filter(|(_, c)| {
                c.role.ground_level() == Some(0) && c.visibility.visible(true, false)
            }) {
                for (ti, t) in c.indices.as_chunks::<3>().0.iter().enumerate() {
                    meter.tick(1)?;
                    let p = t.map(|i| c.vertices[i as usize].position);
                    if !nonvertical(p) || source_bounds.is_some_and(|b| !overlaps(bounds(p), b)) {
                        continue;
                    }
                    triangles.push(Tri {
                        owner: oi.try_into().map_err(|_| Error::Limit)?,
                        chunk: ci.try_into().map_err(|_| Error::Limit)?,
                        first: ti.try_into().map_err(|_| Error::Limit)?,
                        order,
                        bounds: bounds(p),
                    });
                    order = order.checked_add(1).ok_or(Error::Limit)?;
                }
            }
        }
        if count == 0 {
            return Err(Error::MissingGround);
        }
        let node_cap = Self::node_capacity(count, &mut meter)?;
        let mut nodes = Vec::new();
        meter.reserve(&mut nodes, node_cap)?;
        Self::build(&mut triangles, &mut nodes, 0, count, &mut meter)?;
        if nodes.len() != node_cap {
            return Err(Error::Invalid);
        }
        Ok(Self {
            owners,
            triangles,
            nodes,
            work: meter.work,
            bytes: meter.bytes,
            limits,
        })
    }
    /// Count the SAME balanced median tree before allocating it. At the first
    /// level whose floor-sized spans fit a leaf, spans have size q or q+1.
    /// All earlier levels split completely; only q==8 can leave nine-face
    /// spans, each producing exactly two additional leaf nodes.
    fn node_capacity(count: usize, meter: &mut Meter<'_>) -> Result<usize> {
        if count == 0 {
            return Err(Error::MissingGround);
        }
        let mut spans = 1usize;
        loop {
            meter.tick(1)?;
            if count / spans <= LEAF_TRIANGLES {
                break;
            }
            spans = spans.checked_mul(2).ok_or(Error::Limit)?;
        }
        meter.tick(6)?;
        let split = if count / spans == LEAF_TRIANGLES {
            count % spans
        } else {
            0
        };
        spans
            .checked_mul(2)
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| split.checked_mul(2).and_then(|s| n.checked_add(s)))
            .ok_or(Error::Limit)
    }
    fn build(
        t: &mut [Tri],
        nodes: &mut Vec<Node>,
        start: usize,
        end: usize,
        meter: &mut Meter<'_>,
    ) -> Result<u32> {
        meter.tick((end - start) as u64)?;
        let mut b = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for r in &t[start..end] {
            for k in 0..2 {
                b[k] = b[k].min(r.bounds[k]);
                b[k + 2] = b[k + 2].max(r.bounds[k + 2]);
            }
        }
        let id = nodes.len().try_into().map_err(|_| Error::Limit)?;
        if nodes.len() == nodes.capacity() {
            return Err(Error::Limit);
        }
        nodes.push(Node {
            bounds: b,
            start: start as u32,
            end: end as u32,
            left: u32::MAX,
            right: u32::MAX,
        });
        if end - start > LEAF_TRIANGLES {
            let axis = usize::from(b[3] - b[1] > b[2] - b[0]);
            let n = end - start;
            let mid = start + n / 2;
            Self::select(t, start, end, mid, axis, meter)?;
            let left = Self::build(t, nodes, start, mid, meter)?;
            let right = Self::build(t, nodes, mid, end, meter)?;
            nodes[id as usize].left = left;
            nodes[id as usize].right = right;
        }
        Ok(id)
    }
    fn select(
        t: &mut [Tri],
        mut lo: usize,
        mut hi: usize,
        nth: usize,
        axis: usize,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        let cmp = |a: Tri, b: Tri| {
            (f64::from(a.bounds[axis]) + f64::from(a.bounds[axis + 2]))
                .total_cmp(&(f64::from(b.bounds[axis]) + f64::from(b.bounds[axis + 2])))
                .then(a.order.cmp(&b.order))
        };
        while hi - lo > 1 {
            let pivot = t[lo + (hi - lo) / 2];
            t.swap(lo + (hi - lo) / 2, hi - 1);
            let mut cut = lo;
            for i in lo..hi - 1 {
                meter.tick(1)?;
                if cmp(t[i], pivot).is_lt() {
                    t.swap(i, cut);
                    cut += 1
                }
            }
            t.swap(cut, hi - 1);
            if cut == nth {
                break;
            } else if nth < cut {
                hi = cut
            } else {
                lo = cut + 1
            }
        }
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    /// Actual nodes and paid capacity, for the existing resource receipt.
    pub fn tree_nodes(&self) -> (usize, usize) {
        (self.nodes.len(), self.nodes.capacity())
    }
    pub fn triangles(&self) -> usize {
        self.triangles.len()
    }
    /// A bounded query returns complete candidates in original owner/chunk/face
    /// order, never a nearest/truncated subset.
    pub fn query(
        &self,
        source: [[f64; 4]; 3],
        out: &mut Vec<GroundTriangle>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<u64> {
        let mut meter = Meter {
            limits: self.limits,
            work: 0,
            bytes: 0,
            cancelled,
        };
        self.query_meter(source, out, &mut meter)?;
        Ok(meter.work)
    }
    pub(crate) fn query_meter(
        &self,
        source: [[f64; 4]; 3],
        out: &mut Vec<GroundTriangle>,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        if out.capacity() < self.limits.local_candidates {
            return Err(Error::Limit);
        }
        if source.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        out.clear();
        let lo = [
            source.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            source.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min),
        ];
        let hi = [
            source
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max),
            source
                .iter()
                .map(|p| p[2])
                .fold(f64::NEG_INFINITY, f64::max),
        ];
        let b = [
            (lo[0] as f32).next_down(),
            (lo[1] as f32).next_down(),
            (hi[0] as f32).next_up(),
            (hi[1] as f32).next_up(),
        ];
        self.visit(0, b, source.map(|p| [p[0], p[2]]), out, meter)?;
        meter.tick(out.len() as u64 * 8)?;
        out.sort_unstable_by_key(|t| t.order);
        Ok(())
    }
    /// A complete ordered page, not a nearest/truncated candidate subset. The
    /// next page starts strictly after the previous original triangle order.
    pub fn query_page(
        &self,
        source: [[f64; 4]; 3],
        after: Option<u32>,
        out: &mut Vec<GroundTriangle>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(u64, bool)> {
        let mut meter = Meter {
            limits: self.limits,
            work: 0,
            bytes: 0,
            cancelled,
        };
        let more = self.query_page_meter(source, after, out, &mut meter)?;
        Ok((meter.work, more))
    }
    pub(crate) fn query_page_meter(
        &self,
        source: [[f64; 4]; 3],
        after: Option<u32>,
        out: &mut Vec<GroundTriangle>,
        meter: &mut Meter<'_>,
    ) -> Result<bool> {
        if out.capacity() < self.limits.local_candidates {
            return Err(Error::Limit);
        }
        if source.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        out.clear();
        let lo = [
            source.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            source.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min),
        ];
        let hi = [
            source
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max),
            source
                .iter()
                .map(|p| p[2])
                .fold(f64::NEG_INFINITY, f64::max),
        ];
        let b = [
            (lo[0] as f32).next_down(),
            (lo[1] as f32).next_down(),
            (hi[0] as f32).next_up(),
            (hi[1] as f32).next_up(),
        ];
        let mut more = false;
        self.visit_page(
            0,
            b,
            source.map(|p| [p[0], p[2]]),
            after,
            out,
            &mut more,
            meter,
        )?;
        meter.tick(out.len() as u64 * 8)?;
        out.sort_unstable_by_key(|t| t.order);
        Ok(more)
    }
    #[allow(clippy::too_many_arguments)]
    fn visit_page(
        &self,
        id: u32,
        b: [f32; 4],
        source: [[f64; 2]; 3],
        after: Option<u32>,
        out: &mut Vec<GroundTriangle>,
        more: &mut bool,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        meter.tick(1)?;
        let node = self.nodes[id as usize];
        if !overlaps(node.bounds, b) {
            return Ok(());
        }
        if node.left != u32::MAX {
            self.visit_page(node.left, b, source, after, out, more, meter)?;
            return self.visit_page(node.right, b, source, after, out, more, meter);
        }
        for t in &self.triangles[node.start as usize..node.end as usize] {
            meter.tick(2)?;
            if after.is_some_and(|order| t.order <= order) || !overlaps(t.bounds, b) {
                continue;
            }
            let c = &self.owners[t.owner as usize].chunks[t.chunk as usize];
            let points = c.indices[t.first as usize * 3..t.first as usize * 3 + 3]
                .try_into()
                .map(|v: [u32; 3]| v.map(|i| c.vertices[i as usize].position.map(f64::from)))
                .map_err(|_| Error::Invalid)?;
            meter.tick(32)?;
            if !super::intersects_triangle(source, points.map(|v| [v[0], v[2]])) {
                continue;
            }
            let candidate = GroundTriangle {
                points,
                order: t.order,
            };
            if out.len() < self.limits.local_candidates {
                out.push(candidate);
            } else {
                *more = true;
                // Keep precisely the smallest original orders in this page.
                let mut largest = 0;
                for i in 1..out.len() {
                    meter.tick(1)?;
                    if out[i].order > out[largest].order {
                        largest = i;
                    }
                }
                meter.tick(1)?;
                if candidate.order < out[largest].order {
                    out[largest] = candidate;
                }
            }
        }
        Ok(())
    }
    fn visit(
        &self,
        id: u32,
        b: [f32; 4],
        source: [[f64; 2]; 3],
        out: &mut Vec<GroundTriangle>,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        meter.tick(1)?;
        let node = self.nodes[id as usize];
        if !overlaps(node.bounds, b) {
            return Ok(());
        }
        if node.left != u32::MAX {
            self.visit(node.left, b, source, out, meter)?;
            return self.visit(node.right, b, source, out, meter);
        }
        for t in &self.triangles[node.start as usize..node.end as usize] {
            meter.tick(1)?;
            if !overlaps(t.bounds, b) {
                continue;
            }
            let c = &self.owners[t.owner as usize].chunks[t.chunk as usize];
            let points = c.indices[t.first as usize * 3..t.first as usize * 3 + 3]
                .try_into()
                .map(|v: [u32; 3]| v.map(|i| c.vertices[i as usize].position.map(f64::from)))
                .map_err(|_| Error::Invalid)?;
            meter.tick(32)?;
            if !super::intersects_triangle(source, points.map(|v| [v[0], v[2]])) {
                continue;
            }
            if out.len() == self.limits.local_candidates {
                return Err(Error::LocalCandidates);
            }
            out.push(GroundTriangle {
                points,
                order: t.order,
            });
        }
        Ok(())
    }
}
