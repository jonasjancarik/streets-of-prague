//! Render-only lineage from the real pre-cast producer. This owns geometry,
//! never a World, MapIndex, physical Prepared or cooking/coverage authority.
use super::{Collector, Kind, Layer, Provenance, Role, vertex_index::Index};
use anyhow::{Context, Result, ensure};
use std::mem::size_of;

pub(crate) struct Witness {
    layers: Vec<Layer>,
    // Render-only authored identity. Physical Layer/Collector/cooking remains
    // unchanged. Zero means no discrete producer proof survived refinement.
    kerb_features: Vec<u32>,
    #[cfg(test)]
    work: u64,
}
impl Witness {
    pub(crate) fn feature(&self, layer:usize, triangle:usize)->Option<u32>{
        (self.layers.get(layer)?.kind()==Kind::Kerb)
            .then(||self.kerb_features.get(triangle).copied()).flatten().filter(|v|*v!=0)
    }
    #[cfg(test)]
    pub(crate) fn work(&self) -> u64 {
        self.work
    }
    pub(crate) fn layers(&self) -> &[Layer] {
        &self.layers
    }
    pub(crate) fn heap_bytes(&self) -> usize {
        self.layers.capacity() * size_of::<Layer>()
            + self.kerb_features.capacity()*size_of::<u32>()
            + self.layers.iter().map(Layer::retained_bytes).sum::<usize>()
    }
}
#[cfg(test)]
thread_local! { static REQUESTED:std::cell::Cell<bool>=const{std::cell::Cell::new(true)}; }
pub(crate) fn requested() -> bool {
    #[cfg(test)]
    {
        REQUESTED.get()
    }
    #[cfg(not(test))]
    {
        true
    }
}
#[cfg(test)]
fn without_witness<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            REQUESTED.set(self.0);
        }
    }
    let restore = Restore(REQUESTED.replace(false));
    let out = f();
    drop(restore);
    out
}
pub(crate) struct Builder {
    witness: Witness,
    index: Option<Index>,
    indexed_capacity: usize,
    vertices: usize,
    owned: usize,
    peak: usize,
    work: u64,
    work_limit: u64,
    terrain: Provenance,
    enabled: bool,
    feature:u32,
}
impl Builder {
    pub(crate) fn new(work_limit: u64, terrain: Provenance, enabled: bool) -> Self {
        Self {
            witness: Witness {
                layers: Vec::new(),
                kerb_features:Vec::new(),
                #[cfg(test)]
                work: 0,
            },
            index: None,
            indexed_capacity: 0,
            vertices: 0,
            owned: size_of::<Self>(),
            peak: size_of::<Self>(),
            work: 0,
            work_limit,
            terrain,
            enabled,
            feature:0,
        }
    }
    pub(crate) fn bytes(&self) -> usize {
        if self.enabled { self.owned } else { 0 }
    }
    pub(crate) fn set_feature(&mut self,feature:u32){self.feature=feature;}
    pub(crate) fn feature_input_work(&mut self,work:u64,cancel:Option<&dyn Fn()->bool>)->Result<()>{if self.enabled{self.tick(work,cancel)?;}Ok(())}
    pub(crate) fn work(&self) -> u64 {
        self.work
    }
    fn tick(&mut self, n: u64, cancel: Option<&dyn Fn() -> bool>) -> Result<()> {
        ensure!(
            !cancel.is_some_and(|f| f()),
            "render ground witness cancelled"
        );
        self.work = self
            .work
            .checked_add(n)
            .context("render ground witness work overflow")?;
        ensure!(
            self.work <= self.work_limit,
            "render ground witness work limit"
        );
        Ok(())
    }
    fn index(&mut self, limit: usize, cancel: Option<&dyn Fn() -> bool>) -> Result<()> {
        if self.vertices < self.indexed_capacity {
            return Ok(());
        }
        let capacity = self
            .vertices
            .checked_add(1)
            .and_then(usize::checked_next_power_of_two)
            .context("render ground witness index capacity")?
            .max(64);
        let bytes = Index::bytes(capacity)?;
        let overlap = self
            .owned
            .checked_add(bytes)
            .context("render ground witness index overlap")?;
        ensure!(overlap <= limit, "render ground witness index phase");
        self.peak = self.peak.max(overlap);
        self.tick((bytes / 8) as u64, cancel)?;
        let mut next = Index::new(capacity)?;
        for layer in 0..self.witness.layers.len() {
            for vertex in 0..self.witness.layers[layer].positions.len() {
                self.tick(1, cancel)?;
                let bits = self.witness.layers[layer].positions[vertex].map(f64::to_bits);
                let (at, old, probes) = next.find(
                    layer,
                    bits,
                    &self.witness.layers,
                    usize::try_from(self.work_limit - self.work)?,
                )?;
                self.tick(probes as u64, cancel)?;
                ensure!(
                    old.is_none(),
                    "render ground witness duplicate indexed position"
                );
                next.insert(at, layer, u32::try_from(vertex)?);
            }
        }
        let old = self.index.as_ref().map_or(0, Index::retained_bytes);
        self.owned = self
            .owned
            .checked_sub(old)
            .and_then(|n| n.checked_add(next.retained_bytes()))
            .context("render ground witness index invoice")?;
        self.index = Some(next);
        self.indexed_capacity = capacity;
        Ok(())
    }
    pub(crate) fn triangle(
        &mut self,
        kind: Kind,
        points: [[f64; 3]; 3],
        limit: usize,
        cancel: Option<&dyn Fn() -> bool>,
    ) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }
        self.tick(4+u64::from(kind==Kind::Kerb), cancel)?;
        let provenance = match kind {
            Kind::Terrain => self.terrain,
            Kind::Road => Provenance::RoadDrape,
            Kind::Kerb => Provenance::Kerb,
            _ => anyhow::bail!("render ground witness family"),
        };
        ensure!(
            points.iter().flatten().all(|v| v.is_finite()),
            "render ground witness nonfinite point"
        );
        let layer = if let Some(i) = self.witness.layers.iter().position(|l| l.kind == kind) {
            i
        } else {
            let n = self.witness.layers.len();
            Collector::grow(
                &mut self.witness.layers,
                n + 1,
                &mut self.owned,
                &mut self.peak,
                limit,
                3,
            )?;
            // Negative zero is an identity origin even for signed-zero words.
            // No subtraction/restoration round trip can alter the render cast.
            self.witness.layers.push(Layer {
                kind,
                provenance,
                level: 0,
                role: Role::Solid,
                origin: [-0.; 3],
                positions: Vec::new(),
                triangles: Vec::new(),
                bounds: [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]],
                degenerate: 0,
            });
            n
        };
        let mut ids = [0; 3];
        for (corner, p) in points.into_iter().enumerate() {
            self.index(limit, cancel)?;
            let (at, old, probes) = self
                .index
                .as_ref()
                .context("render ground witness index absent")?
                .find(
                    layer,
                    p.map(f64::to_bits),
                    &self.witness.layers,
                    usize::try_from(self.work_limit - self.work)?,
                )?;
            self.tick(probes as u64 + 1, cancel)?;
            let id = if let Some(id) = old {
                id
            } else {
                let l = &mut self.witness.layers[layer];
                let n = l.positions.len();
                Collector::grow(
                    &mut l.positions,
                    n + 1,
                    &mut self.owned,
                    &mut self.peak,
                    limit,
                    u32::MAX as usize,
                )?;
                let id = u32::try_from(n)?;
                l.positions.push(p);
                self.vertices += 1;
                self.index.as_mut().unwrap().insert(at, layer, id);
                id
            };
            ids[corner] = id;
            for (k, v) in p.into_iter().enumerate() {
                let l = &mut self.witness.layers[layer];
                l.bounds[0][k] = l.bounds[0][k].min(v);
                l.bounds[1][k] = l.bounds[1][k].max(v);
            }
        }
        let l = &mut self.witness.layers[layer];
        let n = l.triangles.len();
        if kind==Kind::Kerb {
            Collector::grow(&mut self.witness.kerb_features,n+1,&mut self.owned,&mut self.peak,limit,u32::MAX as usize)?;
            self.witness.kerb_features.push(self.feature);
        }
        Collector::grow(
            &mut l.triangles,
            n + 1,
            &mut self.owned,
            &mut self.peak,
            limit,
            u32::MAX as usize,
        )?;
        let a = glam::DVec3::from_array(points[1]) - glam::DVec3::from_array(points[0]);
        let b = glam::DVec3::from_array(points[2]) - glam::DVec3::from_array(points[0]);
        if a.cross(b).length_squared() == 0. {
            l.degenerate += 1;
        }
        l.triangles.push(ids);
        Ok(())
    }
    pub(crate) fn finish(
        mut self,
        limit: usize,
        cancel: Option<&dyn Fn() -> bool>,
    ) -> Result<(Witness, u64)> {
        self.tick(1, cancel)?;
        let index = self.index.take();
        let old = index.as_ref().map_or(0, Index::retained_bytes);
        drop(index);
        self.owned -= old;
        let old=self.witness.kerb_features.capacity()*size_of::<u32>();
        let new=self.witness.kerb_features.len()*size_of::<u32>();
        ensure!(self.owned.checked_add(new).is_some_and(|n|n<=limit),"render kerb feature trim overlap");
        self.peak=self.peak.max(self.owned+new);
        self.tick(self.witness.kerb_features.len() as u64,cancel)?;
        self.witness.kerb_features=std::mem::take(&mut self.witness.kerb_features).into_boxed_slice().into_vec();
        self.owned=self.owned-old+new;
        for i in 0..self.witness.layers.len() {
            for positions in [true, false] {
                self.tick(1, cancel)?;
                let l = &mut self.witness.layers[i];
                let (old, new) = if positions {
                    (l.positions.capacity() * 24, l.positions.len() * 24)
                } else {
                    (l.triangles.capacity() * 12, l.triangles.len() * 12)
                };
                ensure!(
                    self.owned.checked_add(new).is_some_and(|n| n <= limit),
                    "render ground witness trim overlap"
                );
                self.peak=self.peak.max(self.owned+new);
                if positions {
                    l.positions = std::mem::take(&mut l.positions)
                        .into_boxed_slice()
                        .into_vec();
                } else {
                    l.triangles = std::mem::take(&mut l.triangles)
                        .into_boxed_slice()
                        .into_vec();
                }
                self.owned = self.owned - old + new;
            }
        }
        #[cfg(test)]
        {
            self.witness.work = self.work;
        }
        Ok((self.witness, self.work))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_witness_keeps_every_f64_word_triangle_and_signed_zero() -> Result<()> {
        let t = [[4096.00005, -0., 3.], [4097., 0., 3.], [4096., 1., 3.]];
        let mut b = Builder::new(1_000_000, Provenance::TerrainLattice, true);
        for _ in 0..80 {
            b.triangle(Kind::Road, t, 1024 * 1024, None)?;
        }
        let (w, _) = b.finish(1024 * 1024, None)?;
        let l = &w.layers()[0];
        assert_eq!(l.positions().len(), 3);
        assert_eq!(l.triangles().len(), 80);
        for ids in l.triangles() {
            assert_eq!(
                ids.map(|i| l.positions()[i as usize].map(f64::to_bits)),
                t.map(|p| p.map(f64::to_bits))
            );
        }
        for (p, expected) in l.positions().iter().zip(t) {
            assert_eq!(
                [
                    l.origin()[0] + p[0],
                    l.origin()[1] + p[1],
                    l.origin()[2] + p[2]
                ]
                .map(f64::to_bits),
                expected.map(f64::to_bits)
            );
        }
        let cancel = || true;
        assert!(
            Builder::new(1_000_000, Provenance::TerrainLattice, true)
                .triangle(Kind::Road, t, 1024 * 1024, Some(&cancel))
                .is_err()
        );
        assert!(
            Builder::new(1_000_000, Provenance::TerrainLattice, true)
                .triangle(Kind::Road, t, 1, None)
                .is_err()
        );
        assert!(
            Builder::new(1, Provenance::TerrainLattice, true)
                .triangle(Kind::Road, t, 1024 * 1024, None)
                .is_err()
        );
        Ok(())
    }
    #[test]
    fn growing_render_lookup_preserves_first_appearance_and_all_faces() -> Result<()> {
        let mut b = Builder::new(1_000_000, Provenance::TerrainTin, true);
        let mut faces = Vec::new();
        for i in 0..96 {
            let x = i as f64 * 2.;
            let t = [[x, 1., 2.], [x + 1., 1., 2.], [x, 2., 2.]];
            b.triangle(Kind::Terrain, t, 1024 * 1024, None)?;
            faces.push(t);
        }
        let (w, work) = b.finish(1024 * 1024, None)?;
        let l = &w.layers()[0];
        assert_eq!(l.provenance(), Provenance::TerrainTin);
        assert!(work > 96 * 4);
        for (ids, expected) in l.triangles().iter().zip(faces) {
            assert_eq!(
                ids.map(|i| l.positions()[i as usize].map(f64::to_bits)),
                expected.map(|p| p.map(f64::to_bits))
            );
        }
        assert_eq!(l.positions.capacity(), l.positions.len());
        assert_eq!(l.triangles.capacity(), l.triangles.len());
        Ok(())
    }
    #[test]
    #[ignore = "actual ordinary and explicit8/2 render provenance versus R1 physics; no game/GPU"]
    fn actual_praha_ordinary_and_quality_render_ground_witness() -> Result<()> {
        use crate::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
        use std::{
            collections::BTreeSet,
            future::Future,
            path::PathBuf,
            sync::Arc,
            task::{Context as TaskContext, Poll, Waker},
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
            match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate actual input"),
            }
        }
        fn key(mut p: [[u32; 3]; 3]) -> [[u32; 3]; 3] {
            p.sort_unstable();
            p
        }
        let files = Files(PathBuf::from(
            std::env::var_os("SOP_ACTUAL_PRAHA").context("actual Prague absolute path")?,
        ));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        for id in [TileId(53, 61), TileId(54, 61)] {
            let mut physical: Option<Arc<super::super::Prepared>> = None;
            let mut render_profiles = Vec::new();
            for quality in [false, true] {
                for captured in [false, true] {
                    let build = || -> Result<crate::tile_job::PreparedTile> {
                        let mut input = ready(TileBytes::fetch(&files, &index, id))?
                            .with_source_ground()
                            .with_static_tram_request(crate::static_tram::Request::Requested)
                            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49);
                        if quality {
                            input = input.with_ground_spacing(crate::ground_quality::Spacing {
                                fine: 2.,
                                flat: 8.,
                            })?;
                        }
                        if captured {
                            input.build_r1(index.clone(), Some(sources.clone()), None, || false)
                        } else {
                            input.build_with_sources_and_coverage_and_bins(
                                index.clone(),
                                Some(sources.clone()),
                                &[],
                                None,
                                || false,
                            )
                        }
                    };
                    let reference = without_witness(&build)?;
                    let p = build()?;
                    assert!(reference.world.render_ground_layers().is_none());
                    assert_eq!(p.chunks.len(), reference.chunks.len());
                    for (a, b) in p.chunks.iter().zip(reference.chunks.iter()) {
                        assert_eq!(a.indices, b.indices, "same complete render triangle order");
                        assert_eq!(
                            bytemuck::cast_slice::<crate::Vertex, u8>(&a.vertices),
                            bytemuck::cast_slice::<crate::Vertex, u8>(&b.vertices),
                            "every render vertex attribute bit survives witness metadata"
                        );
                        assert_eq!(
                            (a.role, a.material, a.visibility, a.double_sided),
                            (b.role, b.material, b.visibility, b.double_sided)
                        );
                    }
                    let paved = p.world.paved.context("Source paved receipt")?;
                    let old_paved = reference.world.paved.context("reference paved receipt")?;
                    assert_eq!(
                        paved.stats.parent_clip_work, old_paved.stats.parent_clip_work,
                        "witness metadata is not Source clipping/refinement work"
                    );
                    assert_eq!(
                        paved.stats.work_cap, old_paved.stats.work_cap,
                        "unchanged legacy clipping work cap"
                    );
                    assert_eq!(paved.stats.work, old_paved.stats.work);
                    assert_eq!(
                        format!("{:?}", paved.error),
                        format!("{:?}", old_paved.error)
                    );
                    let metadata_work = p.world.render_ground_metadata_work();
                    let legacy_work = paved
                        .stats
                        .parent_clip_work
                        .context("legacy ground clip work")?;
                    assert!(
                        metadata_work > 0
                            && legacy_work + metadata_work
                                <= crate::ground_work::Profile::NativeFullCityCache49.limit()
                    );
                    let bounds = p.world.bounds;
                    for q in [
                        [bounds[0], bounds[1]],
                        [bounds[2], bounds[3]],
                        [(bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5],
                    ] {
                        assert_eq!(
                            p.world.ground(q[0], q[1]).to_bits(),
                            reference.world.ground(q[0], q[1]).to_bits()
                        );
                    }
                    let layers = p
                        .world
                        .render_ground_layers()
                        .context("ordinary render witness absent")?;
                    if captured {
                        let ir = p
                            .physics
                            .as_ref()
                            .map_err(|e| anyhow::anyhow!("{e}"))?
                            .as_ref()
                            .context("actual R1 IR")?;
                        if let Some(old) = &physical {
                            assert!(
                                ir.same_geometry(old),
                                "render spacing must not alter physical recipe"
                            );
                        } else {
                            physical = Some(ir.clone());
                        }
                    } else {
                        assert!(
                            p.physics.as_ref().is_ok_and(Option::is_none),
                            "ordinary render witness must not allocate physical IR"
                        );
                    }
                    let mut keys = BTreeSet::new();
                    let mut triangles = 0;
                    let mut nonf32 = 0;
                    for l in layers {
                        assert_eq!(l.level(), 0);
                        assert!(matches!(l.kind(), Kind::Terrain | Kind::Road | Kind::Kerb));
                        for ids in l.triangles() {
                            let t = ids.map(|i| l.positions()[i as usize]);
                            triangles += 1;
                            nonf32 += usize::from(
                                t.iter()
                                    .flatten()
                                    .any(|&v| f64::from(v as f32).to_bits() != v.to_bits()),
                            );
                            keys.insert(key(t.map(|p| {
                                sop_core::render_position(p[0], p[1], p[2]).map(f32::to_bits)
                            })));
                        }
                    }
                    assert!(
                        triangles > 0 && nonf32 > 0,
                        "witness must retain genuine pre-cast precision"
                    );
                    let mut matched = [0; 3];
                    let mut unmatched = [0; 3];
                    for c in p.chunks.iter() {
                        let family = match c.role {
                            crate::render_roles::Role::GroundBase => 0,
                            crate::render_roles::Role::GroundOverlay => 1,
                            crate::render_roles::Role::GroundKerb => 2,
                            _ => continue,
                        };
                        for ids in c.indices.as_chunks::<3>().0 {
                            let t = ids.map(|i| c.vertices[i as usize].position.map(f32::to_bits));
                            if keys.contains(&key(t)) {
                                matched[family] += 1;
                            } else {
                                unmatched[family] += 1;
                            }
                        }
                    }
                    assert!(
                        matched.iter().all(|&n| n > 0),
                        "actual Terrain/Road/Kerb render matches"
                    );
                    assert!(p.ground_world_pin_bytes() >= p.world.retained_bytes()?);
                    let heap = layers
                        .iter()
                        .map(|l| std::mem::size_of::<Layer>() + l.retained_bytes() + if l.kind()==Kind::Kerb {l.triangles().len()*4}else{0})
                        .sum::<usize>();
                    assert_eq!(
                        p.world.retained_bytes()? - reference.world.retained_bytes()?,
                        heap
                    );
                    assert_eq!(
                        p.ground_world_pin_bytes() - reference.ground_world_pin_bytes(),
                        heap
                    );
                    assert_eq!(p.cpu_budget_bytes - reference.cpu_budget_bytes, heap);
                    eprintln!(
                        "RENDER_GROUND_BUDGET tile={id:?} quality={quality} captured={captured} legacy_clip={legacy_work} witness_metadata={metadata_work} all_ground={} legacy_work_cap={} paved={paved:?}",
                        legacy_work + metadata_work,
                        paved.stats.work_cap
                    );
                    eprintln!(
                        "RENDER_GROUND tile={id:?} quality={quality} captured={captured} faces={triangles} precise={nonf32} heap={} matched={matched:?} other_receiver_faces={unmatched:?} world={} pin={} packet={}",
                        layers
                            .iter()
                            .map(|l| std::mem::size_of::<Layer>() + l.retained_bytes() + if l.kind()==Kind::Kerb {l.triangles().len()*4}else{0})
                            .sum::<usize>(),
                        p.world.retained_bytes()?,
                        p.ground_world_pin_bytes(),
                        p.cpu_budget_bytes
                    );
                    if !captured {
                        render_profiles.push(keys);
                    }
                }
            }
            assert_ne!(
                render_profiles[0], render_profiles[1],
                "actual explicit render output needs its own witness"
            );
        }
        Ok(())
    }
    #[test]
    #[ignore = "actual unrequested Source ground retains no witness or metadata invoice; no game/GPU"]
    fn actual_unrequested_source_ground_has_no_witness_overhead() -> Result<()> {
        use crate::{
            AssetSource, MapIndex, static_tram::Request, streaming::TileId, tile_job::TileBytes,
        };
        use std::{
            future::Future,
            path::PathBuf,
            sync::Arc,
            task::{Context as TaskContext, Poll, Waker},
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
            match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate actual input"),
            }
        }
        let files = Files(PathBuf::from(
            std::env::var_os("SOP_ACTUAL_PRAHA").context("actual Prague absolute path")?,
        ));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        assert!(!crate::bounded::TileSurfaces::default().render_ground_witness);
        for quality in [false, true] {
            let build = |request| -> Result<crate::tile_job::PreparedTile> {
                // The historical Shared work profile is intentional here.
                let mut input = ready(TileBytes::fetch(&files, &index, TileId(53, 61)))?
                    .with_source_ground()
                    .with_static_tram_request(request);
                if quality {
                    input = input.with_ground_spacing(crate::ground_quality::Spacing {
                        fine: 2.,
                        flat: 8.,
                    })?;
                }
                input.build_with_sources_and_coverage_and_bins(
                    index.clone(),
                    Some(sources.clone()),
                    &[],
                    None,
                    || false,
                )
            };
            let reference = without_witness(|| build(Request::Requested))?;
            let quiet = build(Request::Unrequested)?;
            let wanted = build(Request::Requested)?;
            assert!(quiet.physics.as_ref().is_ok_and(Option::is_none));
            assert!(quiet.static_tram.as_ref().is_ok_and(Option::is_none));
            assert!(quiet.world.render_ground_layers().is_none());
            assert_eq!(quiet.world.render_ground_metadata_work(), 0);
            assert_eq!(
                quiet.world.retained_bytes()?,
                reference.world.retained_bytes()?
            );
            assert_eq!(
                quiet.ground_world_pin_bytes(),
                reference.ground_world_pin_bytes()
            );
            let bank = reference
                .static_tram
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .as_ref()
                .context("requested tram bank")?;
            assert_eq!(
                quiet.cpu_budget_bytes,
                reference.cpu_budget_bytes - bank.retained_bytes(),
                "unrequested packet has neither tram bank nor witness metadata charge"
            );
            for other in [&reference, &wanted] {
                assert_eq!(quiet.chunks.len(), other.chunks.len());
                for (a, b) in quiet.chunks.iter().zip(other.chunks.iter()) {
                    assert_eq!(a.indices, b.indices);
                    assert_eq!(
                        bytemuck::cast_slice::<crate::Vertex, u8>(&a.vertices),
                        bytemuck::cast_slice::<crate::Vertex, u8>(&b.vertices)
                    );
                    assert_eq!(
                        (a.role, a.material, a.visibility, a.double_sided),
                        (b.role, b.material, b.visibility, b.double_sided)
                    );
                }
                let a = quiet.world.paved.context("Source paved receipt")?;
                let b = other
                    .world
                    .paved
                    .context("requested Source paved receipt")?;
                assert_eq!(
                    (a.stats.parent_clip_work, a.stats.work, a.stats.work_cap),
                    (b.stats.parent_clip_work, b.stats.work, b.stats.work_cap)
                );
                assert_eq!(format!("{:?}", a.error), format!("{:?}", b.error));
            }
            let layers = wanted
                .world
                .render_ground_layers()
                .context("requested render witness")?;
            let heap = layers
                .iter()
                .map(|l| std::mem::size_of::<Layer>() + l.retained_bytes() + if l.kind()==Kind::Kerb {l.triangles().len()*4}else{0})
                .sum::<usize>();
            assert_eq!(
                wanted.world.retained_bytes()? - quiet.world.retained_bytes()?,
                heap
            );
            assert_eq!(
                wanted.ground_world_pin_bytes() - quiet.ground_world_pin_bytes(),
                heap
            );
            assert_eq!(wanted.cpu_budget_bytes - reference.cpu_budget_bytes, heap);
            assert!(wanted.world.render_ground_metadata_work() > 0);
            eprintln!(
                "RENDER_GROUND_GATE quality={quality} profile=Shared unrequested_world={} unrequested_pin={} unrequested_packet={} requested_witness_heap={heap} unrequested_metadata_work=0 requested_metadata_work={}",
                quiet.world.retained_bytes()?,
                quiet.ground_world_pin_bytes(),
                quiet.cpu_budget_bytes,
                wanted.world.render_ground_metadata_work()
            );
        }
        Ok(())
    }
}
