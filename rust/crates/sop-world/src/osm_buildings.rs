//! Authentic Source OSM building geometry over the existing immutable World.
//! Local roof decisions use Source's id hashes; no gameplay/session RNG is read.
#[cfg(not(target_arch = "wasm32"))]
pub mod offline;
mod details;
pub(crate) use details::{Piece, Use};
mod geometry;
pub(crate) mod passages;
pub(crate) mod reopen;
mod rules;
mod skeleton;
use crate::{MapIndex, Vertex, bounded::World, streaming::TileId};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    ops::Range,
    sync::{Arc, Weak},
};
/// This is a view of the caller's already-paid worker envelope, not a second
/// reservation or persistent allocator. Output remains charged by TileJob.
struct Work<'a> {
    sections: &'a [passages::Section],
    available: usize,
    held: usize,
    peak: usize,
    work: u64,
    max_work:u64,
    cancel: &'a dyn Fn() -> bool,
}
impl Work<'_> {
    fn take(&mut self, n: u64) -> Result<()> {
        self.work = self
            .work
            .checked_add(n)
            .context("OSM Source work overflow")?;
        ensure!(
            self.work <= self.max_work && !((self.cancel)()),
            "OSM Source work/cancellation"
        );
        Ok(())
    }
    fn phase(&mut self, bytes: usize) -> Result<()> {
        let all = self
            .held
            .checked_add(bytes)
            .context("OSM Source phase overflow")?;
        ensure!(
            all <= self.available,
            "OSM actual paid preparation envelope"
        );
        self.peak = self.peak.max(all);
        Ok(())
    }
}

/// A render-only IPR site borrows its exact Source grid. OSM continues to use
/// its unchanged polygon Site and the same planner/emitter entry point.
pub(crate) struct FlatDetailSite<'a>{
    pub id:&'a str,pub z:f64,pub height:f64,pub area:f64,pub bounds:[f64;4],pub axis:f64,
    pub contains:&'a dyn Fn(f64,f64)->bool,
}
pub(crate) struct FlatDetailParts{
    pub vertices:Vec<Vertex>,pub attrs:Vec<[f32;4]>,pub count:usize,pub work:u64,pub peak:usize,
}
pub(crate) fn flat_details(site:FlatDetailSite<'_>,ground:&dyn Fn(f64,f64)->f64,size:[f64;2],origin:[f64;2],available:usize,max_work:u64,cancel:&dyn Fn()->bool,piece:&mut dyn FnMut(Piece))->Result<FlatDetailParts>{
    let rings=Vec::new();
    let inner=geometry::Site{id:site.id,kind:"",rings:&rings,z:site.z,height:site.height,area:site.area,bounds:site.bounds,axis:site.axis};
    let mut work=Work{sections:&[],available,held:0,peak:0,work:0,max_work,cancel};
    let mut out=geometry::Output::new(0,&mut work)?;
    let headers=size_of::<FlatDetailSite<'_>>()+size_of::<FlatDetailParts>()+size_of::<Work<'_>>();
    work.phase(headers)?;work.held+=headers;
    let count=details::build_with_contains(&mut out,&inner,size,origin,ground,Some(site.contains),piece,&mut work)?;
    // This emitter's private f64 construction stream never becomes an IPR
    // physics receipt. Only the original canonical IPR owns that authority.
    drop(out.physical);
    Ok(FlatDetailParts{vertices:out.vertices,attrs:out.attrs,count,work:work.work,peak:work.peak})
}

#[derive(Default, Debug, Clone, Copy, serde::Serialize)]
pub struct Stats {
    pub declared: usize,
    pub offered: usize,
    pub built: usize,
    pub hidden: usize,
    pub shelters: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub roof_details: usize,
    pub roof_detail_triangles: usize,
    pub skeleton: usize,
    pub gabled: usize,
    pub flat: usize,
    pub fallback: usize,
    pub retained_bytes: usize,
    pub phase_bytes: usize,
    pub work: u64,
}
/// Only this original metadata/ground producer constructs its physical source.
/// Neither a rendered Mesh nor imported test arrays can become this receipt.
pub struct Prepared {
    owner: Weak<MapIndex>,
    tile: TileId,
    metadata: [u8; 32],
    pub(crate) vertices: Vec<Vertex>,
    physical: Vec<[[f64; 3]; 3]>,
    pub(crate) attrs: Vec<[f32; 4]>,
    pub(crate) flat: Vec<(Range<usize>, f64)>,
    pub(crate) modeled: Vec<Range<usize>>,
    pub(crate) body_vertices: usize,
    pub stats: Stats,
}
impl Prepared {
    pub fn belongs(&self, world: &World) -> bool {
        self.owner.ptr_eq(&Arc::downgrade(&world.index))
            && world.tiles.len() == 1
            && self.tile == TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j)
            && self.metadata == world.source_metadata_digest()
    }
    pub fn retained_bytes(&self) -> usize {
        self.stats.retained_bytes
    }
    pub fn positions(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.vertices.iter().map(|v| v.position)
    }
    pub(crate) fn physical(&self) -> &[[[f64; 3]; 3]] {
        &self.physical
    }
    pub(crate) fn render_start(&self, world: &World) -> Result<usize> {
        ensure!(self.belongs(world), "OSM actual render span owner");
        if self.vertices.is_empty() {
            return Ok(world.mesh.vertices.len());
        }
        let mut ranges = world
            .mesh
            .render_roles
            .iter()
            .filter(|r| r.role == crate::render_roles::Role::OsmBuilding);
        let range = ranges
            .next()
            .context("OSM exact authored render span absent")?;
        ensure!(
            ranges.next().is_none() && range.vertices.len() == self.vertices.len(),
            "OSM complete exact render span changed"
        );
        Ok(range.vertices.start)
    }
    pub fn tile(&self) -> TileId {
        self.tile
    }
    pub fn metadata_digest(&self) -> [u8; 32] {
        self.metadata
    }
}
fn street<'a>(world: &'a World, ring: &[[f64; 2]]) -> Option<&'a str> {
    let n = ring.len() as f64;
    let x = ring.iter().map(|p| p[0]).sum::<f64>() / n;
    let y = ring.iter().map(|p| p[1]).sum::<f64>() / n;
    let mut best = 60. * 60.;
    let mut name: Option<&str> = None;
    for edge in &world.tiles[0].metadata.drive {
        let Some(label) = edge.name.as_deref().filter(|n| !n.is_empty()) else {
            continue;
        };
        for pair in edge.pts.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let d = dx * dx + dy * dy;
            let t =
                (((x - a[0]) * dx + (y - a[1]) * dy) / if d == 0. { 1. } else { d }).clamp(0., 1.);
            let gap = (x - a[0] - dx * t).powi(2) + (y - a[1] - dy * t).powi(2);
            if gap < best - 1e-6
                || ((gap - best).abs() <= 1e-6
                    && name.is_some_and(|n| label.encode_utf16().cmp(n.encode_utf16()).is_lt()))
            {
                best = gap;
                name = Some(label);
            }
        }
    }
    name
}
/// Complete original owned/no-IPR cohort. `shelters` are the same actual rows
/// already claimed by the Source shelter producer; no second roof is appended.
pub(crate) fn prepare(
    world: &World,
    shelters: &[u32],
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    ensure!(
        world.source_ground && world.tiles.len() == 1,
        "OSM genuine Source ground/tile"
    );
    let tile = &world.tiles[0].metadata;
    let size = [tile.r#box[2] - tile.r#box[0], tile.r#box[3] - tile.r#box[1]];
    let origin = [-tile.r#box[0], -tile.r#box[1]];
    let mut work = Work {
        sections: world.passages.prepared.as_ref().map_or(&[], |p| p.sections.as_slice()),
        available,
        held: 0,
        peak: 0,
        work: 0,
        max_work:crate::facade_route::MAX_WORK as u64,
        cancel,
    };
    let count = tile.buildings.len();
    ensure!(count <= 8192, "OSM existing bounded metadata cohort");
    let mut out = geometry::Output::new(count, &mut work)?;
    let mut stats = Stats {
        declared: count,
        ..Default::default()
    };
    let mut sites = Vec::new();
    work.phase(count * size_of::<geometry::Site<'_>>() + 4096)?;
    sites.try_reserve_exact(count)?;
    work.held += sites.capacity() * size_of::<geometry::Site<'_>>();
    for (row, b) in tile.buildings.iter().enumerate() {
        work.take(1)?;
        if !b.own || tile.ipr.is_some() && !b.no_ipr {
            continue;
        }
        stats.offered += 1;
        if world.landmarks.excludes_house(row as u32) {
            stats.hidden += 1;
            continue;
        }
        if shelters.contains(&(row as u32)) {
            stats.shelters += 1;
            continue;
        }
        ensure!(
            !b.id.is_empty()
                && b.id.len() <= 256
                && b.kind.len() <= 128
                && b.name.as_ref().is_none_or(|s| s.len() <= 16384),
            "OSM actual Source building text domain"
        );
        let h = b.h.context("OSM Source building height missing")?;
        let ring = b.rings.first().context("OSM outer footprint absent")?;
        let base = if let Some([x,y])=b.canopy_base {
            work.take(1)?;
            world.capture_height(x,y)
        }else{
            let mut base = f64::INFINITY;
            for p in ring {
                work.take(1)?;
                base = base.min(world.capture_height(p[0], p[1]));
            }
            base
        };
        ensure!(base.is_finite(), "OSM real supported building ground");
        let spec = geometry::Spec {
            id: &b.id,
            kind: &b.kind,
            name: b.name.as_deref(),
            h,
            minh: b.minh,
            church: b.church,
            roof: b.roof.as_deref(),
            cover: b.cover.as_deref(),
            rings: &b.rings,
            base,
            street: street(world, ring),
        };
        if let Some(site) = geometry::build(
            &mut out,
            &spec,
            size,
            origin,
            tile.areas.get("water").map_or(&[], Vec::as_slice),
            &mut work,
        )? {
            sites.push(site);
        }
        stats.built += 1;
    }
    let body_vertices = out.vertices.len();
    for site in &sites {
        stats.roof_details += details::build(
            &mut out,
            site,
            size,
            origin,
            &|x, y| world.capture_height(x, y),
            &mut work,
        )?;
    }
    let site_bytes = sites.capacity() * size_of::<geometry::Site<'_>>();
    drop(sites);
    work.held -= site_bytes;
    stats.roof_detail_triangles = (out.vertices.len()-body_vertices)/3;
    stats.vertices = out.vertices.len();
    stats.triangles = stats.vertices / 3;
    stats.skeleton = out.skeleton;
    stats.gabled = out.gabled;
    stats.flat = out.flat_count;
    stats.fallback = out.failed;
    stats.work = work.work;
    stats.phase_bytes = work.peak;
    stats.retained_bytes = size_of::<Prepared>()
        + out.vertices.capacity() * size_of::<Vertex>()
        + out.physical.capacity() * 72
        + out.attrs.capacity() * 16
        + out.flat.capacity() * size_of::<(Range<usize>, f64)>()
        + out.modeled.capacity() * size_of::<Range<usize>>();
    ensure!(
        stats.retained_bytes <= available && !cancel(),
        "OSM complete current source ownership"
    );
    Ok(Prepared {
        owner: Arc::downgrade(&world.index),
        tile: TileId(tile.i, tile.j),
        metadata: world.source_metadata_digest(),
        vertices: out.vertices,
        physical: out.physical,
        attrs: out.attrs,
        flat: out.flat,
        modeled: out.modeled,
        body_vertices,
        stats,
    })
}
