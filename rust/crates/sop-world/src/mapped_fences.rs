//! Source map/fences.ts height authority for the five static presentation kinds.
//! This does not create loose/breakable ownership or a different contact solver.

/// Source guard rails and chain bollards have fixed authored model heights;
/// ordinary panels/hedges/railings retain their actual optional tag override.
/// Unknown Source fence strings follow the Source ordinary-panel branch.
pub fn source_height(kind: &str, authored: Option<f64>) -> f64 {
    match kind {
        "guard_rail" => 0.75,
        "chain" => 0.76,
        "railing" => authored.unwrap_or(1.),
        "hedge" => authored.unwrap_or(1.5),
        _ => authored.unwrap_or(1.2),
    }
}

#[path = "mapped_fences/close.rs"]
mod close;
#[path = "mapped_fences/geometry.rs"]
mod geometry;
use crate::{bounded::World, streaming::TileId};
use anyhow::{Context, Result, ensure};
pub use close::{Leaf, Patch, Skin, QUAD_INDICES as HEDGE_QUAD_INDICES};
pub use geometry::{KINDS, Kind, Section, Vertex};
mod contact;
pub(crate) mod places;
pub use contact::HEDGE_FACES;
/// Preserve section order and exact terrain heights at the panel boundaries.
mod profile;
pub(crate) use profile::Profile;
pub(crate) fn capture_span(
    collector: &mut crate::physics_source::Collector<'_>, a:[f64;2], b:[f64;2],
    height:f64, kind:Kind, [z,k]:[f64;2],
)->Result<()> {
    use crate::physics_source::{Kind as Layer,Provenance,Role};
    let source=[[a[0],a[1],z],[b[0],b[1],k],
            [b[0],b[1],k+height],[a[0],a[1],z+height]];
        let mut emit=|points| -> Result<()> {
            collector.triangle(Layer::Barrier,Provenance::MappedFence,0,Role::Solid,points)?;
            Ok(())
        };
        if kind==Kind::Hedge {
            contact::hedge(source[0],source[1],height,emit)?;
        } else {
            for ids in [[0,1,2],[0,2,3],[2,1,0],[3,2,0]] {
                emit(ids.map(|i|source[i]))?;
            }
        }

    Ok(())
}
mod fallen;
mod standing;
pub use standing::Standing;
pub use fallen::{Fall, Material};
pub use close::Sprays;
impl Prepared {
    pub fn sprays(&self, section: usize) -> Option<Sprays> {
        self.close.sprays.iter().find(|r| r.section as usize == section).copied()
    }
}
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    #[default]
    Unrequested,
    Requested,
}
pub const PREPARATION_BYTES: usize = 32 * 1024 * 1024;
// A dense chain can need 432 vertices per section. The worker loan
// limits actual retained storage and overlap. GPU pages split only
// between complete sections so fallen writes never straddle buffers.
pub const MAX_VERTICES: usize = PREPARATION_BYTES / size_of::<Vertex>();
const PART_BYTES: usize = 4 * 1024 * 1024;
impl Kind {
    pub fn chunk_vertices(self) -> usize {
        let n = self.vertices();
        (PART_BYTES / size_of::<Vertex>() / n) * n
    }
}
pub(crate) fn boundary(a:[f64;2], b:[f64;2], i:usize, count:usize)->[f64;2] {
    std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * i as f64 / count as f64)
}

pub const MAX_SECTIONS: usize = 4096;
pub const WORK: u64 = 10_000_000;
/// Cross-crate retained Page descriptor reservations. Renderer asserts its real
/// host types fit these slots; they share the SAME normal/R1 resident CPU charge.
pub const PAGE_PART_BYTES: usize = 256;
pub const PAGE_HEADER_BYTES: usize = 128;
#[derive(Clone, Copy)]
pub struct Budget {
    pub preparation_bytes: usize,
    pub retained_bytes: usize,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Stats {
    pub lines: usize,
    pub sections: usize,
    pub vertices: [usize; 5],
    pub height_queries: u64,
    pub work: u64,
    pub heap_bytes: usize,
    pub preparation_peak: usize,
    pub hedge_patches: usize,
    pub hedge_skin_vertices: usize,
    pub hedge_leaf_vertices: usize,
    pub hedge_indices: usize,
    /// Actual stored instances/topology; old counters above stay expanded.
    pub hedge_leaf_records: usize,
    pub hedge_stored_indices: usize,
}
pub struct Prepared {
    world: Weak<World>,
    pub tile: TileId,
    pub source_digest: [u8; 32],
    parts: [Vec<Vertex>; 5],
    pub standing: Arc<Standing>,
    close: close::Prepared,
    pub stats: Stats,
}
/// Non-owning immutable publication stamp; never extends a World lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    world: usize,
    digest: [u8; 32],
    tile: TileId,
}
pub enum Part<'a> {
    Base(Kind, &'a [Vertex]),
    Skin(Patch, &'a [Skin]),
    Leaves(Patch, &'a [Leaf]),
}
impl Part<'_> {
    pub fn bytes(&self) -> usize {
        match self {
            Self::Base(_, v) => v.len() * 32,
            Self::Skin(_, v) => v.len() * 36,
            Self::Leaves(_, v) => std::mem::size_of_val(*v),
        }
    }
}
impl Prepared {
    pub fn identity(&self) -> Identity {
        Identity {
            world: self.world.as_ptr() as usize,
            digest: self.source_digest,
            tile: self.tile,
        }
    }
    pub fn is_live(&self) -> bool {
        self.world.strong_count() > 0
    }

    pub fn upload_parts(&self) -> usize {
        KINDS.iter().map(|&kind| self.part(kind).len().div_ceil(kind.chunk_vertices()))
            .sum::<usize>() + self.close.patches.len() * 2
    }
    pub fn upload_part(&self, mut at: usize) -> Result<Part<'_>> {
        for kind in KINDS {
            let v = self.part(kind);
            let span = kind.chunk_vertices();
            let parts = v.len().div_ceil(span);
            if at < parts {
                let start = at * span;
                return Ok(Part::Base(kind, &v[start..(start + span).min(v.len())]));
            }
            at -= parts;
        }
        let patch = *self
            .close
            .patches
            .get(at / 2)
            .context("mapped fence upload part")?;
        if at.is_multiple_of(2) {
            let [first, count] = patch.skin;
            Ok(Part::Skin(
                patch,
                &self.close.skin[first as usize..(first + count) as usize],
            ))
        } else {
            let [first, count] = patch.leaves;
            let end = first.checked_add(count).context("hedge patch record domain")?;
            Ok(Part::Leaves(
                patch,
                self.close.leaves.get(first as usize..end as usize).context("hedge patch record range")?,
            ))
        }
    }
    pub fn check(&self, world: &Arc<World>, digest: [u8; 32]) -> Result<()> {
        ensure!(
            self.world.ptr_eq(&Arc::downgrade(world)) && digest == self.source_digest,
            "mapped fences actual World/source identity"
        );
        ensure!(self.world.strong_count() > 0, "mapped fences retired World");
        Ok(())
    }
    pub fn part(&self, kind: Kind) -> &[Vertex] {
        &self.parts[kind as usize]
    }
    pub fn sections(&self) -> &[Section] {
        self.standing.sections()
    }
    pub fn hedge_skin(&self) -> &[Skin] {
        &self.close.skin
    }
    pub fn hedge_leaves(&self) -> &[Leaf] {
        &self.close.leaves
    }
    /// Shared stored quad topology; expanded logical count is stats.hedge_indices.
    pub fn hedge_indices(&self) -> &[u32] {
        &close::QUAD_INDICES
    }
    pub fn hedge_patches(&self) -> &[Patch] {
        &self.close.patches
    }
    pub fn heap_bytes(&self) -> usize {
        size_of::<Self>()+size_of::<World>()
            + 2 * size_of::<usize>()
            + self.parts.iter().map(|p| p.capacity() * 32).sum::<usize>()
            + self.standing.bytes()
            + self.close.heap_bytes()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.parts.iter().map(|p| p.len() * 32).sum::<usize>() + self.close.gpu_bytes()
    }
    pub fn page_cpu_bytes(&self) -> usize {
        PAGE_HEADER_BYTES + self.upload_parts() * PAGE_PART_BYTES
    }
    pub fn retained_bytes(&self) -> usize {
        self.heap_bytes() + self.page_cpu_bytes()
    }
}
fn survey(
    world: &Arc<World>,
    budget: Budget,
    sections_only: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<(geometry::Geometry, usize)> {
    ensure!(!cancel(), "mapped fences cancelled");
    ensure!(world.tiles.len() == 1, "mapped fence source World owner");
    let phase = budget.preparation_bytes.min(PREPARATION_BYTES);
    let metadata = &world.tiles[0].metadata;
    let rows = &metadata.fences;
    ensure!(rows.len() <= 4096, "mapped fence line cap");
    // These are already owned by the exact completed World, not a second JSON
    // parse or an unverified look/height sidecar. The caller charges that World.
    let points = rows
        .iter()
        .try_fold(0usize, |n, r| n.checked_add(r.pts.len()))
        .context("mapped fence point overflow")?;
    ensure!(points <= 32768, "mapped fence point cap");
    let owner = size_of::<Prepared>()+size_of::<World>() + 2 * size_of::<usize>();
    let retained = budget
        .retained_bytes
        .checked_sub(owner)
        .context("mapped fence remaining packet")?;
    let bytes = phase.min(retained);
    let scratch=rows.iter().map(|r|match r.kind.as_str(){
        "hedge"=>r.pts.len()*16,
        "guard_rail"=>(MAX_SECTIONS+1)*24,
        _=>0,
    }).max().unwrap_or_default();
    let g = geometry::build(
        rows,
        world,
        geometry::Limits {
            bytes:bytes.checked_sub(scratch).context("fence survey scratch")?,
            vertices: MAX_VERTICES,
            sections: MAX_SECTIONS,
            work: WORK,
        },
        sections_only,
        cancel,
    )?;
    Ok((g, bytes))
}

/// A placement World never uploads a fence or hedge. Keep the same section
/// ordinals, cancellation, work and vertex checks as the drawing path.
pub(crate) fn prepare_standing(
    world: &Arc<World>,
    budget: Budget,
    cancel: &dyn Fn() -> bool,
) -> Result<Arc<Standing>> {
    let (g, bytes) = survey(world, budget, true, cancel)?;
    ensure!(g.parts.iter().all(Vec::is_empty), "support emitted fence vertices");
    ensure!(g.heap_bytes().checked_add(g.sections.len() * size_of::<u16>())
        .and_then(|n| n.checked_add(size_of::<Standing>() + 2 * size_of::<usize>()))
        .is_some_and(|n| n <= bytes), "standing fence admission");
    let standing = Arc::new(Standing::new(g.sections)?);
    ensure!(standing.bytes() <= bytes && g.stats.peak_bytes <= bytes, "standing fence budget");
    ensure!(!cancel(), "mapped fences cancelled");
    Ok(standing)
}

pub fn prepare(
    world: &Arc<World>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    let (g, bytes) = survey(world, budget, false, cancel)?;
    let phase = budget.preparation_bytes.min(PREPARATION_BYTES);
    let metadata = &world.tiles[0].metadata;
    let tile = TileId(metadata.i, metadata.j);
    let rows = &metadata.fences;
    let vertices = std::array::from_fn(|i| g.parts[i].len());
    let gs = g.stats;
    let base = g.heap_bytes() - g.sections.capacity()*size_of::<Section>();
    let standing=Arc::new(Standing::new(g.sections)?);
    let base=base+standing.bytes();
    let close = close::build(
        standing.sections(),
        bytes
            .checked_sub(base)
            .context("close hedge remaining phase")?,
        WORK.checked_sub(gs.work)
            .context("close hedge remaining work")?,
        cancel,
    )?;
    let close_stats = (
        close.patches.len(),
        close.skin.len(),
        close.leaves.len() * 4,
        close.leaves.len() * 6,
        close.work,
        close.peak,
    );
    let mut p = Prepared {
        world: Arc::downgrade(world),
        tile,
        source_digest: digest,
        parts: g.parts,
        standing,
        close,
        stats: Stats {
            lines: rows.len(),
            sections: gs.sections,
            vertices,
            height_queries: gs.height_queries,
            work: gs.work + close_stats.4,
            heap_bytes: 0,
            preparation_peak: gs.peak_bytes.max(base + close_stats.5),
            hedge_patches: close_stats.0,
            hedge_skin_vertices: close_stats.1,
            hedge_leaf_vertices: close_stats.2,
            hedge_indices: close_stats.3,
            hedge_leaf_records: close_stats.2 / 4,
            hedge_stored_indices: 0, // topology is shader constants, no index allocation
        },
    };
    p.stats.heap_bytes = p.heap_bytes();
    for at in 0..p.upload_parts() {
        ensure!(
            p.upload_part(at)?.bytes() <= PART_BYTES,
            "mapped fences part upload bound"
        );
    }
    ensure!(
        p.retained_bytes() <= budget.retained_bytes && p.stats.preparation_peak <= phase,
        "mapped fence final byte admission"
    );
    ensure!(!cancel(), "mapped fences cancelled");
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_defaults_and_fixed_model_heights() {
        assert_eq!(source_height("fence", None), 1.2);
        assert_eq!(source_height("slatted_gate", None), 1.2);
        assert_eq!(source_height("hedge", None), 1.5);
        assert_eq!(source_height("railing", None), 1.);
        for kind in ["fence", "hedge", "railing"] {
            assert_eq!(source_height(kind, Some(1.4)), 1.4);
        }
        // Both actual constructors ignore tag heights for their fixed models.
        assert_eq!(source_height("guard_rail", Some(1.5)), 0.75);
        assert_eq!(source_height("chain", Some(1.5)), 0.76);
    }
    #[test]
    #[ignore = "requires actual local Ujezd data; CPU source IR only"]
    fn actual_ujezd_guard_rail_source_height_matches_barrier_ir() {
        use crate::{
            AssetSource, MapIndex, physics_source::Kind, streaming::TileId, tile_job::TileBytes,
        };
        use std::{
            future::Future,
            path::PathBuf,
            sync::Arc,
            task::{Context, Poll, Waker},
        };
        struct Files(PathBuf);
        impl AssetSource for Files {
            async fn read(&self, name: &str) -> anyhow::Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(name))?)
            }
            async fn read_optional(&self, name: &str) -> anyhow::Result<Option<Vec<u8>>> {
                match std::fs::read(self.0.join(name)) {
                    Ok(v) => Ok(Some(v)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.into()),
                }
            }
        }
        fn ready<F: Future>(f: F) -> F::Output {
            let mut f = std::pin::pin!(f);
            match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate actual source"),
            }
        }
        let files =
            Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
        let tile = ready(TileBytes::fetch(&files, &index, TileId(2, 0)))
            .unwrap()
            .build_r1(index.clone(), Some(sources), None, || false)
            .unwrap();
        let row = &tile.world.tiles[0].metadata.fences[0];
        assert_eq!(row.kind, "guard_rail");
        assert_eq!(row.h, None);
        assert_eq!(row.pts[0], [101.87, -369.05]);
        let physics = tile.physics.as_ref().unwrap().as_ref().unwrap();
        physics
            .check_world(&index, &tile.world, TileId(2, 0), tile.source_digest)
            .unwrap();
        for p in &row.pts {
            let heights: Vec<_> = physics
                .layers()
                .iter()
                .filter(|l| l.kind() == Kind::Barrier)
                .flat_map(|l| {
                    l.positions().iter().map(move |v| {
                        let o = l.origin();
                        [v[0] + o[0], v[1] + o[1], v[2] + o[2]]
                    })
                })
                .filter(|v| (v[0] - p[0]).abs() < 1e-8 && (v[1] - p[1]).abs() < 1e-8)
                .map(|p| p[2])
                .collect();
            assert!(!heights.is_empty());
            let lo = heights.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            assert!(
                (hi - lo - 0.75).abs() < 1e-8,
                "actual guard rail IR height {lo}..{hi}"
            );
        }
    }
    #[test]
    #[ignore = "requires explicit local SOP_R1_FACADE_CACHE and actual Ujezd data; CPU only"]
    fn actual_static_fence_banks_preserve_source_counts_ground_and_headroom() {
        use crate::{AssetSource, MapIndex, tile_job::TileBytes};
        use std::{
            future::Future,
            path::PathBuf,
            task::{Context, Poll, Waker},
        };
        struct Files(PathBuf);
        impl AssetSource for Files {
            async fn read(&self, p: &str) -> Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(p))?)
            }
            async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
                match std::fs::read(self.0.join(p)) {
                    Ok(v) => Ok(Some(v)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.into()),
                }
            }
        }
        fn ready<F: Future>(f: F) -> F::Output {
            let mut f = std::pin::pin!(f);
            match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate actual source"),
            }
        }
        let data = Files(std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
        let cache = Files(
            std::env::var_os("SOP_R1_FACADE_CACHE")
                .expect("explicit genuine cache")
                .into(),
        );
        let index = Arc::new(MapIndex::decode(&ready(data.read("index.json")).unwrap()).unwrap());
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&data)).unwrap());
        let catalogue = Arc::new(
            crate::native_bins::Catalogue::decode(
                index.clone(),
                &ready(data.read("street-furniture.json")).unwrap(),
                &ready(data.read("lamps.bin.gz")).unwrap(),
            )
            .unwrap(),
        );
        let mut previous: Option<Box<Prepared>> = None;
        // Source streetRailings followed by fenceArrays on the same Ujezd JSON.
        for (id, capture, full_seed, sections, counts) in [
            (TileId(2, 1), true, true, 199, [2280, 0, 0, 1620, 0]),
            (TileId(2, 1), true, false, 199, [2280, 0, 0, 1620, 0]),
            (TileId(2, 2), true, false, 99, [1020, 0, 0, 2520, 0]),
            (TileId(1, 1), true, false, 254, [2424, 1152, 0, 7920, 0]),
            (TileId(2, 1), false, false, 199, [2280, 0, 0, 1620, 0]),
            (TileId(2, 2), false, false, 99, [1020, 0, 0, 2520, 0]),
        ] {
            let mut input = ready(TileBytes::fetch(&data, &index, id))
                .unwrap()
                .with_standing_request(crate::standing_trees::Request::Requested)
                .with_land_use_request(crate::land_use::Request::Requested)
                .with_mapped_fences_request(Request::Requested);
            if full_seed {
                // Exact Native cold seed: all mapped families coexist with
                // shell/relief/signs, facades, bins and captured collision IR.
                input=input.with_static_tram_request(crate::static_tram::Request::Requested);
                ready(input.fetch_traffic_signs(&data,&index,&sources,Default::default(),&||false)).unwrap();
                ready(input.fetch_shell(&data,&index,crate::building_shell::Request::Requested));
                input=input.with_ground_relief_request(crate::ground_relief::Request::Requested);
                ready(input.fetch_ground_relief(&data,&index));
            }
            if id != TileId(1, 1) {
                ready(input.fetch_facades(&cache, &data));
            }
            let mut tile = if capture {
                input.build_r1(
                    index.clone(),
                    Some(sources.clone()),
                    Some(catalogue.clone()),
                    || false,
                )
            } else {
                input.build_with_sources_and_coverage_and_bins(
                    index.clone(),
                    Some(sources.clone()),
                    &[],
                    Some(catalogue.clone()),
                    || false,
                )
            }
            .unwrap();
            assert!(tile.facade_error.is_none());
            assert!(tile.land_use.is_ok());
            if let Some(old) = previous.take() {
                assert_eq!(old.world.strong_count(), 0);
                assert!(old.check(&tile.world, tile.source_digest).is_err());
            }
            let p = std::mem::replace(&mut tile.mapped_fences, Ok(None))
                .unwrap()
                .unwrap();
            if full_seed {
                let dropped_staging=tile.wires.as_ref().unwrap().staging_bytes()
                    +tile.bins.as_ref().unwrap().as_ref().unwrap().staging_bytes()
                    +tile.benches.as_ref().unwrap().as_ref().unwrap().staging_bytes();
                assert!(dropped_staging>0);
                assert!(tile.cpu_budget_bytes<=crate::tile_job::physics_budget::RETAINED_BYTES);
                assert!(tile.cpu_budget_bytes+dropped_staging>crate::tile_job::physics_budget::RETAINED_BYTES,
                    "charging retired sequential scratch reproduces the cold-seed refusal");
                eprintln!("Native full seed actual retained={} retired_staging={} fence_retained={} fence_peak={}",
                    tile.cpu_budget_bytes,dropped_staging,p.retained_bytes(),p.stats.preparation_peak);
            }
            let budget = Budget {
                preparation_bytes: PREPARATION_BYTES,
                retained_bytes: if capture {
                    crate::tile_job::physics_budget::RETAINED_BYTES - tile.cpu_budget_bytes
                        + p.retained_bytes()
                } else {
                    PREPARATION_BYTES
                },
            };
            p.check(&tile.world, tile.source_digest).unwrap();
            let mut wrong = tile.source_digest;
            wrong[0] ^= 1;
            assert!(p.check(&tile.world, wrong).is_err());
            assert_eq!(p.sections().len(), sections);
            assert_eq!(p.stats.vertices, counts);
            if id==TileId(2,1){
                use sop_core::play::Ground;
                let world=&tile.world;
                assert!(p.sections().iter().any(|s|{
                    let [a,b,c,d]=s.endpoints.map(f64::from);
                    let (x,y)=((a+c)*0.5,(b+d)*0.5);
                    let z=world.ground(x,y);
                    world.cell_at(x,y,0,z)==255 && world.walker_cell_at(x,y,0,z)==0
                        && world.crowd_fence(x,y,0.15,0.,&|_,_|true)==Ok(true)
                        && world.crowd_fence(x,y,0.15,9.,&|_,_|true)==Ok(false)
                }),"real fence-only raster cell and jump-clear section");
            }
            if capture {
                let rock=tile.physics.as_ref().unwrap().as_ref().unwrap();
                let layer=rock.layers().iter().find(|l|l.provenance()==crate::physics_source::Provenance::MappedFence).unwrap();
                assert_eq!(p.sections().len(),sections);
                let mut offset=0;
                for s in p.sections(){
                    let faces=&layer.triangles()[offset..offset+s.collision_faces()];
                    offset+=faces.len();
                    let mut points=faces[0].map(|i|layer.positions()[i as usize]);
                    if s.kind==Kind::Hedge as u32 {
                        let other=faces[2].map(|i|layer.positions()[i as usize]);
                        for i in 0..2 {
                            let [a,b,c]=points[i];
                            let [d,e,f]=other[1-i];
                            assert!(((a-d).hypot(b-e)-0.8).abs()<1e-8);
                            assert_eq!(c,f);
                            points[i]=[(a+d)*0.5,(b+e)*0.5,c];
                        }
                    }
                    let [x,y,z]=layer.origin();
                    assert_eq!([points[0][0]+x,points[0][1]+y,points[1][0]+x,points[1][1]+y].map(|v|v as f32),s.endpoints);
                    assert_eq!(((points[0][2]+points[1][2])*0.5+z) as f32,s.ground);
                }
                assert_eq!(offset,layer.triangles().len());
            }
            assert!(p.parts.iter().flatten().all(|v| {
                v.position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.uv)
                    .all(f32::is_finite)
            }));
            assert!(
                !capture
                    || tile.cpu_budget_bytes <= crate::tile_job::physics_budget::RETAINED_BYTES
            );
            assert!(
                prepare(
                    &tile.world,
                    tile.source_digest,
                    Budget {
                        preparation_bytes: 1,
                        retained_bytes: 1
                    },
                    &|| false
                )
                .is_err()
            );
            assert!(prepare(&tile.world, tile.source_digest, budget, &|| true).is_err());
            if id == TileId(1, 1) {
                assert_eq!(p.stats.hedge_patches, 2);
                assert_eq!(
                    p.stats.hedge_skin_vertices + p.stats.hedge_leaf_vertices,
                    6156
                );
                assert_eq!(p.stats.hedge_indices, 8010);
                let first = p
                    .sections()
                    .iter()
                    .find(|s| s.kind == Kind::Hedge as u32)
                    .unwrap();
                assert_eq!([first.endpoints[0], first.endpoints[1]], [-187., -56.1]);
                assert!(first.ground > 10.);
                assert_eq!(tile.world.ground(-187., -56.1), 0.);
            }
            eprintln!(
                "Mapped fences actual{:?} capture={}: baseCPU={} extra={} total={} GPU={} stats={:?}",
                id,
                capture,
                tile.cpu_budget_bytes - p.retained_bytes(),
                p.heap_bytes(),
                tile.cpu_budget_bytes,
                p.gpu_bytes(),
                p.stats
            );
            previous = Some(p);
        }
    }
}

#[test]
fn base_upload_chunks_preserve_whole_sections() {
    for kind in KINDS {
        let span = kind.chunk_vertices();
        assert!(span.is_multiple_of(kind.vertices()));
        assert!(span * size_of::<Vertex>() <= PART_BYTES);
        assert!((span + kind.vertices()) * size_of::<Vertex>() > PART_BYTES);
        for section in 0..MAX_SECTIONS {
            let start = section * kind.vertices();
            assert_eq!(start / span, (start + kind.vertices() - 1) / span);
        }
    }
}
