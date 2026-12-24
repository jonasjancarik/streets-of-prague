//! Cold render-only contact decals. Actual final ground owners are authoritative;
//! Source XY/alpha and collision/support data are never moved by this adapter.
use crate::{MapIndex, facade_route, streaming::TileId};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
mod geometry;
mod index;
mod retained;
mod raster;
mod slices;
pub use slices::{SLICE_WORK, MAX_SLICES};
pub use geometry::{prepare_shade_sliced,prepare_tram_sliced};
/// Maximum scratch, source, index and retained output overlap of one
/// projection. The native worker borrows this before copying any inputs.
pub const PROJECTION_BYTES:usize = 8 * 1024 * 1024;
pub use geometry::{Prepared, Vertex, prepare, prepare_raster};
pub use raster::{Piece as RasterPiece, RasterProjection, Receiver as RasterReceiver};
pub use index::{Ground, GroundIndex, GroundTriangle};
pub use retained::{ProjectionMetrics, Retained};
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub source_triangles: usize,
    pub local_candidates: usize,
    pub output_vertices: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            // The densest tram square has 17,048 rail faces.
            source_triangles: 24576,
            local_candidates: 32,
            output_vertices: 131072,
            bytes: PROJECTION_BYTES,
            work: 10_000_000,
        }
    }
}
impl Limits {
    fn validate(self) -> Result<()> {
        let cap = Self::default();
        if self.source_triangles > cap.source_triangles
            || self.local_candidates == 0
            || self.local_candidates > cap.local_candidates
            || self.output_vertices > cap.output_vertices
            || self.bytes > cap.bytes
            || self.work > cap.work
        {
            return Err(Error::Limit);
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
    Cancelled,
    MissingGround,
    Uncovered {
        point: [f64; 2],
        area: f64,
        render_area: f64,
        span: [f64; 2],
    },
    LocalCandidates,
    Ambiguous,
    /// Same strict refusal, with bounded provenance for a real failed projection.
    AmbiguousDetail {
        stage: &'static str,
        face: usize,
        orders: [u32;2],
        range: [f64;2],
    },
    Foreign,
    ProjectionLimit {
        stage: &'static str,
        work: u64,
        bytes: usize,
        face: usize,
    },
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "contact shade preparation: {self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) struct Meter<'a> {
    pub limits: Limits,
    pub work: u64,
    pub bytes: usize,
    pub cancelled: &'a dyn slices::Control,
}
impl Meter<'_> {
    pub fn tick(&mut self, n: u64) -> Result<()> {
        self.debit(n,n)
    }
    // Merge work already charged to the same worker by the ground index.
    pub fn merge(&mut self, n:u64)->Result<()> { self.debit(n,0) }
    fn debit(&mut self,n:u64,fresh:u64)->Result<()> {
        let next=self.work.checked_add(n).ok_or(Error::Limit)?;
        let result=self.cancelled.charge(fresh,next,self.limits.work);
        if result!=Err(Error::Cancelled){self.work=next;}
        result
    }
    pub fn reserve<T>(&mut self, v: &mut Vec<T>, n: usize) -> Result<()> {
        let b = n.checked_mul(size_of::<T>()).ok_or(Error::Limit)?;
        let total = self.bytes.checked_add(b).ok_or(Error::Limit)?;
        if total > self.limits.bytes {
            return Err(Error::Limit);
        }
        v.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        self.bytes = self
            .bytes
            .checked_add(
                v.capacity()
                    .checked_mul(size_of::<T>())
                    .ok_or(Error::Limit)?,
            )
            .ok_or(Error::Limit)?;
        if self.bytes > self.limits.bytes {
            return Err(Error::Limit);
        }
        Ok(())
    }
}
pub fn source_triangles(f: &facade_route::PreparedTile) -> impl Iterator<Item = &[[f32; 4]; 3]> {
    f.groups()
        .iter()
        .flat_map(|g| g.facade.complete().foot_shades())
}
pub fn tile_triangles(p: &crate::tile_job::PreparedTile) -> impl Iterator<Item = &[[f32; 4]; 3]> {
    selected_triangles(p, None)
}
fn selected_triangles<'a>(
    p: &'a crate::tile_job::PreparedTile,
    keys: Option<&'a [crate::building_close::Key]>,
) -> impl Iterator<Item = &'a [[f32; 4]; 3]> {
    p.facades.iter().flat_map(|f| source_triangles(f)).chain(
        p.close
            .iter()
            .filter(move |f| keys.is_none_or(|keys| keys.contains(&f.primary.key)))
            .flat_map(|f| f.primary.facade.complete().foot_shades()),
    )
}
pub fn needed_payload(p: &crate::tile_job::PreparedTile, limits: Limits) -> Result<Vec<TileId>> {
    needed_payload_selected(p, limits, None)
}
pub fn needed_payload_selected(
    p: &crate::tile_job::PreparedTile,
    limits: Limits,
    keys: Option<&[crate::building_close::Key]>,
) -> Result<Vec<TileId>> {
    needed_geometry_work(&p.world.index, selected_triangles(p, keys).copied(), limits).map(|p| p.0)
}
/// A bounded copy of only the original auxiliary shade stream. No primary
/// facade geometry or entire facade bank remains pinned by this worker input.
pub struct Source {
    triangles: Vec<[[f32; 4]; 3]>,
    needed: Vec<TileId>,
    index: Weak<MapIndex>,
    facade: Weak<facade_route::PreparedTile>,
    close: Option<Weak<Vec<Arc<crate::building_close::Complete>>>>,
    tram: Option<crate::static_tram::Kind>,
    world: Weak<crate::bounded::World>,
    pub ticket: crate::streaming::Ticket,
    pub source_digest: [u8; 32],
    work: u64,
}
impl Source {
    /// Call after the host reserves the worker input/scratch allowance.
    pub fn from_tile(
        ticket: crate::streaming::Ticket,
        p: &crate::tile_job::PreparedTile,
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self> {
        Self::from_tile_selected(ticket, p, limits, cancelled, None)
    }
    /// The host's exact whole-cluster admission set; raw cached source owners
    /// remain authoritative and the worker only copies their selected shade.
    pub fn from_tile_selected(
        ticket: crate::streaming::Ticket,
        p: &crate::tile_job::PreparedTile,
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
        keys: Option<&[crate::building_close::Key]>,
    ) -> Result<Self> {
        limits.validate()?;
        let facade = p.facades.as_ref();
        if facade.is_none() && p.close.is_empty() {
            return Err(Error::MissingGround);
        }
        let tile = p.world.tiles.first().ok_or(Error::Foreign)?;
        if p.world.tiles.len() != 1
            || (tile.metadata.i, tile.metadata.j) != (ticket.tile.0, ticket.tile.1)
            || facade.is_some_and(|f| f.provenance().tile != [ticket.tile.0, ticket.tile.1])
        {
            return Err(Error::Foreign);
        }
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: size_of::<Self>(),
            cancelled:&cancelled,
        };
        if meter.bytes > limits.bytes {
            return Err(Error::Limit);
        }
        let (needed, cohort_work) =
            needed_geometry_work(&p.world.index, selected_triangles(p, keys).copied(), limits)?;
        meter.tick(cohort_work)?;
        meter.bytes += needed.capacity() * size_of::<TileId>();
        let mut count = 0;
        for t in selected_triangles(p, keys) {
            meter.tick(1)?;
            count += 1;
            if count > limits.source_triangles {
                return Err(Error::Limit);
            }
            if t.iter().flatten().any(|v| !v.is_finite())
                || t.iter().any(|v| !(0. ..=1.).contains(&v[3]))
            {
                return Err(Error::Invalid);
            }
        }
        let mut triangles = Vec::new();
        meter.reserve(&mut triangles, count)?;
        for &t in selected_triangles(p, keys) {
            meter.tick(1)?;
            triangles.push(t)
        }
        Ok(Self {
            triangles,
            needed,
            index: Arc::downgrade(&p.world.index),
            facade: facade.map_or_else(Weak::new, Arc::downgrade),
            close: Some(Arc::downgrade(&p.close)),
            tram: None,
            world: Arc::downgrade(&p.world),
            ticket,
            source_digest: p.source_digest,
            work: meter.work,
        })
    }
    /// Genuine static tram input, kept separate from facade provenance.
    pub fn from_tram(
        ticket: crate::streaming::Ticket,
        p: &crate::tile_job::PreparedTile,
        kind: crate::static_tram::Kind,
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self> {
        limits.validate()?;
        let bank = p
            .static_tram
            .as_ref()
            .map_err(|_| Error::MissingGround)?
            .as_deref()
            .ok_or(Error::MissingGround)?;
        bank.check(&p.world, p.source_digest)
            .map_err(|_| Error::Foreign)?;
        if ticket.tile != bank.tile
            || !matches!(
                kind,
                crate::static_tram::Kind::Rail | crate::static_tram::Kind::Trambed
            )
        {
            return Err(Error::Foreign);
        }
        let (needed, work) =
            needed_tram_work(&p.world.index, bank, kind, limits)?;
        let n = tram_triangles(bank, kind).count();
        if n > limits.source_triangles {
            return Err(Error::Limit);
        }
        let mut meter = Meter {
            limits,
            work,
            bytes: std::mem::size_of::<Self>() + needed.capacity() * std::mem::size_of::<TileId>(),
            cancelled:&cancelled,
        };
        let mut triangles = Vec::new();
        meter.reserve(&mut triangles, n)?;
        for t in tram_triangles(bank, kind) {
            meter.tick(1)?;
            triangles.push(t);
        }
        Ok(Self {
            triangles,
            needed,
            index: Arc::downgrade(&p.world.index),
            facade: Weak::new(),
            close: None,
            tram: Some(kind),
            world: Arc::downgrade(&p.world),
            ticket,
            source_digest: p.source_digest,
            work: meter.work,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.triangles.capacity() * size_of::<[[f32; 4]; 3]>()
            + self.needed.capacity()*size_of::<TileId>()
            // Weak targets can retain these inline allocations after retirement.
            + size_of::<facade_route::PreparedTile>() + size_of::<crate::bounded::World>()
            + size_of::<MapIndex>() + 6*size_of::<usize>()
            + self.close.as_ref().map_or(0,|_|size_of::<Vec<Arc<crate::building_close::Complete>>>()+2*size_of::<usize>())
    }
    pub fn needed_tiles(&self) -> &[TileId] {
        &self.needed
    }
    pub fn matches(&self, p: &crate::tile_job::PreparedTile) -> bool {
        self.source_digest == p.source_digest
            && self.world.ptr_eq(&Arc::downgrade(&p.world))
            && if let Some(kind) = self.tram {
                p.static_tram.as_ref().is_ok_and(|b| {
                    b.as_ref()
                        .is_some_and(|b| b.parts.iter().any(|c| c.level == 0 && c.kind == kind))
                })
            } else {
                self.close
                    .as_ref()
                    .is_some_and(|c| c.ptr_eq(&Arc::downgrade(&p.close)))
                    && p.facades
                        .as_ref()
                        .map_or(self.facade.strong_count() == 0, |f| {
                            self.facade.ptr_eq(&Arc::downgrade(f))
                        })
            }
    }
}
/// Exact positive-area footprint/metadata intersection, at most the approved
/// neighboring 3x3 cohort. Boundary-only contact requires no neighboring owner.
pub fn needed_tiles(
    index: &MapIndex,
    f: &facade_route::PreparedTile,
    limits: Limits,
) -> Result<Vec<TileId>> {
    needed_tiles_work(index, f, limits).map(|(ids, _)| ids)
}
fn needed_tiles_work(
    index: &MapIndex,
    f: &facade_route::PreparedTile,
    limits: Limits,
) -> Result<(Vec<TileId>, u64)> {
    needed_geometry_work(index, source_triangles(f).copied(), limits)
}
fn needed_tram_work(
    index: &MapIndex,
    bank: &crate::static_tram::Prepared,
    kind: crate::static_tram::Kind,
    limits: Limits,
) -> Result<(Vec<TileId>, u64)> {
    let edge = kind == crate::static_tram::Kind::Rail && index.countryside.is_none();
    footprint(index, tram_triangles(bank, kind), limits, edge)
}

fn needed_geometry_work(
    index: &MapIndex,
    triangles: impl IntoIterator<Item = [[f32; 4]; 3]>,
    limits: Limits,
) -> Result<(Vec<TileId>, u64)> {
    footprint(index, triangles, limits, false)
}

fn footprint(
    index: &MapIndex,
    triangles: impl IntoIterator<Item = [[f32; 4]; 3]>,
    limits: Limits,
    finite_rail: bool,
) -> Result<(Vec<TileId>, u64)> {
    limits.validate()?;
    if limits.bytes < size_of::<Vec<TileId>>() + 9 * size_of::<TileId>() {
        return Err(Error::Limit);
    }
    let mut ids = Vec::new();
    ids.try_reserve_exact(9).map_err(|_| Error::Allocation)?;
    let mut count = 0;
    let mut meter = Meter {
        limits,
        work: 0,
        bytes: 0,
        cancelled: &|| false,
    };
    for t in triangles {
        meter.tick(1)?;
        count += 1;
        if count > limits.source_triangles {
            return Err(Error::Limit);
        }
        if t.iter().flatten().any(|v| !v.is_finite())
            || t.iter().any(|v| !(0. ..=1.).contains(&v[3]))
        {
            return Err(Error::Invalid);
        }
        let p = t.map(|v| [f64::from(v[0]), -f64::from(v[2])]);
        if area(&p).abs() < 1e-14 {
            continue;
        }
        let bounds = [
            p.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
            p.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
            p.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
        ];
        let map_bounds=index.countryside.as_ref().map_or([-index.origin[0],-index.origin[1],index.size[0]-index.origin[0],index.size[1]-index.origin[1]],|c|c.bounds());
        if bounds[0] < map_bounds[0]
            || bounds[1] < map_bounds[1]
            || bounds[2] > map_bounds[2]
            || bounds[3] > map_bounds[3]
        {
            // The authored rail ribbon extends 0.792 m on either side of a
            // line ending on the map border. This is not a gap tolerance.
            // Only the exterior has no ground owner. The projection preserves
            // that portion on its original Source plane.
            const OUTER_RAIL: f64 = 0.792;
            if !finite_rail
                || bounds[0] < map_bounds[0] - OUTER_RAIL
                || bounds[1] < map_bounds[1] - OUTER_RAIL
                || bounds[2] > map_bounds[2] + OUTER_RAIL
                || bounds[3] > map_bounds[3] + OUTER_RAIL
            {
                return Err(Error::MissingGround);
            }
        }
        let x0 = ((bounds[0] + index.origin[0]) / index.tile).floor() as i32;
        let y0 = ((bounds[1] + index.origin[1]) / index.tile).floor() as i32;
        let x1 = ((bounds[2] + index.origin[0]) / index.tile).floor() as i32;
        let y1 = ((bounds[3] + index.origin[1]) / index.tile).floor() as i32;
        if x1 - x0 > 2 || y1 - y0 > 2 {
            return Err(Error::Limit);
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let id = TileId(x, y);
                // This is the union of required owners, not a coverage proof
                // for this face. A prior positive intersection has already
                // included this immutable tile. Every face's validity, map
                // bounds and span were still checked above; actual projection
                // independently proves its complete support later.
                let mut known = false;
                for &included in &ids {
                    meter.tick(1)?;
                    if included == id { known = true; break; }
                }
                if known { continue; }
                meter.tick(32)?;
                let min = [
                    f64::from(x) * index.tile - index.origin[0],
                    f64::from(y) * index.tile - index.origin[1],
                ];
                let mut rect = [min[0], min[1], min[0] + index.tile, min[1] + index.tile];
                if finite_rail {
                    for axis in 0..2 {
                        rect[axis] = rect[axis].max(map_bounds[axis]);
                        rect[axis + 2] = rect[axis + 2].min(map_bounds[axis + 2]);
                    }
                    if rect[0] >= rect[2] || rect[1] >= rect[3] { continue; }
                }
                if !intersects_rect(p, rect) {
                    continue;
                }
                if ids.len() == 9 {
                    return Err(Error::Limit);
                }
                ids.push(id)
            }
        }
    }
    if finite_rail && count != 0 && ids.is_empty() {
        return Err(Error::MissingGround);
    }
    for id in &ids {
        let mut found = index.countryside.as_ref().is_some_and(|c|c.contains_tile(*id));
        for v in index.tile_ids() {
            if found{break;}
            meter.tick(1)?;
            if v == *id {
                found = true;
                break;
            }
        }
        if !found {
            return Err(Error::MissingGround);
        }
    }
    if !ids.is_empty() {
        let min_x = ids.iter().map(|t| t.0).min().ok_or(Error::Invalid)?;
        let max_x = ids.iter().map(|t| t.0).max().ok_or(Error::Invalid)?;
        let min_y = ids.iter().map(|t| t.1).min().ok_or(Error::Invalid)?;
        let max_y = ids.iter().map(|t| t.1).max().ok_or(Error::Invalid)?;
        if max_x - min_x > 2 || max_y - min_y > 2 {
            return Err(Error::Limit);
        }
    }
    ids.sort_unstable();
    Ok((ids, meter.work))
}

#[cfg(test)]
mod needed_union_tests {
    use super::*;
    #[test]
    fn known_needed_owner_never_elides_later_face_or_missing_map_validation() {
        let index = MapIndex {
            power: false, transmission: None, road_trial: None,
            bridge_preview: None,
            countryside: None, format: 2, area: "needed union".into(), built: String::new(),
            size: [20., 10.], origin: [0.; 2], bbox_wgs84: None, tile: 10., cols: 2, rows: 1,
            tiles: vec![vec![0, 0], vec![1, 0]],
            terrain: crate::TerrainMetadata { n: 2, step: 10., unit: 1., bare: None, structures: None },
            ipr_ref: None, gzip: false, tin: None,
        };
        let a = [[1., 0., -1., 0.4], [9., 0., -1., 0.4], [1., 0., -9., 0.]];
        let mut faces = vec![a; 100];
        let (needed, work) = needed_geometry_work(&index, faces.iter().copied(), Limits::default()).unwrap();
        assert_eq!(needed, [TileId(0, 0)]);
        assert!(work < 500, "already included owner needs no repeated rectangle clip");
        let b = a.map(|p| [p[0] + 10., p[1], p[2], p[3]]);
        faces.push(b);
        assert_eq!(needed_geometry_work(&index, faces.iter().copied(), Limits::default()).unwrap().0, [TileId(0, 0), TileId(1, 0)]);
        let mut missing = index.clone(); missing.tiles.pop();
        assert!(matches!(needed_geometry_work(&missing, faces.iter().copied(), Limits::default()), Err(Error::MissingGround)));
        let mut invalid = a; invalid[0][3] = f32::NAN; faces.push(invalid);
        assert!(matches!(needed_geometry_work(&index, faces.iter().copied(), Limits::default()), Err(Error::Invalid)));
        faces.pop(); let mut outside = a; outside[0][0] = -1.; faces.push(outside);
        assert!(matches!(needed_geometry_work(&index, faces.iter().copied(), Limits::default()), Err(Error::MissingGround)));
        let rail = |map: &MapIndex, t| footprint(map, [t], Limits::default(), true);
        assert!(matches!(rail(&index, outside), Err(Error::MissingGround)));
        outside[0][0] = -0.5;
        assert_eq!(rail(&index, outside).unwrap().0, [TileId(0, 0)]);
        assert!(matches!(rail(&missing, b), Err(Error::MissingGround)));
        assert!(matches!(
            needed_geometry_work(&index, [outside], Limits::default()),
            Err(Error::MissingGround)
        ));
        outside[1][0] = -0.1;
        outside[2][0] = -0.4;
        assert!(matches!(rail(&index, outside), Err(Error::MissingGround)));
    }
}
pub(crate) fn area(p: &[[f64; 2]]) -> f64 {
    if p.len() < 3 {
        return 0.;
    }
    let a = p[0];
    (1..p.len() - 1)
        .map(|i| (p[i][0] - a[0]) * (p[i + 1][1] - a[1]) - (p[i][1] - a[1]) * (p[i + 1][0] - a[0]))
        .sum::<f64>()
        * 0.5
}
fn intersects_rect(p: [[f64; 2]; 3], b: [f64; 4]) -> bool {
    let mut a = [[0.; 2]; 8];
    a[..3].copy_from_slice(&p);
    let mut n = 3;
    for (axis, edge, sign) in [(0, b[0], 1.), (1, b[1], 1.), (0, b[2], -1.), (1, b[3], -1.)] {
        if n < 3 {
            return false;
        }
        let old = a;
        let old_n = n;
        n = 0;
        for i in 0..old_n {
            let p = old[i];
            let q = old[(i + 1) % old_n];
            let dp = (p[axis] - edge) * sign;
            let dq = (q[axis] - edge) * sign;
            if dp >= 0. {
                a[n] = p;
                n += 1
            }
            if (dp < 0. && dq > 0.) || (dp > 0. && dq < 0.) {
                let t = dp / (dp - dq);
                a[n] = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
                n += 1
            }
        }
    }
    n >= 3 && area(&a[..n]).abs() > 1e-14
}

fn tram_triangles(
    bank: &crate::static_tram::Prepared,
    kind: crate::static_tram::Kind,
) -> impl Iterator<Item = [[f32; 4]; 3]> + '_ {
    bank.parts
        .iter()
        .filter(move |p| p.level == 0 && p.kind == kind)
        .flat_map(|p| {
            p.indices.as_chunks::<3>().0.iter().map(|t| {
                t.map(|i| {
                    let v = p.vertices[i as usize];
                    [v.position[0], v.position[1], v.position[2], v.coordinate]
                })
            })
        })
}
pub fn needed_tram_tiles(
    p: &crate::tile_job::PreparedTile,
    kind: crate::static_tram::Kind,
    limits: Limits,
) -> Result<Vec<TileId>> {
    let bank = p
        .static_tram
        .as_ref()
        .map_err(|_| Error::MissingGround)?
        .as_deref()
        .ok_or(Error::MissingGround)?;
    bank.check(&p.world, p.source_digest)
        .map_err(|_| Error::Foreign)?;
    needed_tram_work(&p.world.index, bank, kind, limits).map(|p| p.0)
}
