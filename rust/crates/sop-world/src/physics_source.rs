//! R1 authoritative geometry capture. No render-Mesh cooking or physics engine.
//! Producers emit unlifted f64 [east,north,height-relative-to-map-reference].
use crate::{IprCounts, MapIndex, bounded::World, streaming::TileId};
use std::{mem::size_of, sync::Arc};
#[cfg(test)]
mod build_tests;
pub mod kerbs;
mod fixed_furniture;
pub(crate) mod vertex_index;
pub(crate) mod render_ground;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(usize)]
pub enum Kind {
    Terrain,
    Road,
    Kerb,
    StepWall,
    SurveyedStair,
    Building,
    Barrier,
    BridgeDeck,
    BridgeWall,
    TunnelFloor,
    TunnelWall,
    TunnelRoof,
    Shed,
}
impl Kind {
    pub const ALL: [Self; 13] = [
        Self::Terrain,
        Self::Road,
        Self::Kerb,
        Self::StepWall,
        Self::SurveyedStair,
        Self::Building,
        Self::Barrier,
        Self::BridgeDeck,
        Self::BridgeWall,
        Self::TunnelFloor,
        Self::TunnelWall,
        Self::TunnelRoof,
        Self::Shed,
    ];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    TerrainTin,
    TerrainLattice,
    RoadDrape,
    Kerb,
    StepWall,
    /// Original ground-parapet faces wholly within an actual positive bridge mask.
    /// They remain Solid; the sole Scene applies Source height-specific openings.
    BridgeGroundParapet,
    SurveyedStair,
    PristineIpr,
    PassageLining,
    Landmark,
    Barrier,
    BridgeDeck,
    BridgeWall,
    TunnelFloor,
    TunnelWall,
    TunnelRoof,
    Shed,
    OsmBuilding,
    StationGlass,
    FixedFurniture,
    MappedFence,
}
impl Provenance {
    fn kind(self) -> Kind {
        match self {
            Self::TerrainTin | Self::TerrainLattice => Kind::Terrain,
            Self::RoadDrape => Kind::Road,
            Self::Kerb => Kind::Kerb,
            Self::StepWall | Self::BridgeGroundParapet => Kind::StepWall,
            Self::SurveyedStair => Kind::SurveyedStair,
            Self::PristineIpr | Self::PassageLining | Self::Landmark | Self::OsmBuilding | Self::StationGlass => Kind::Building,
            Self::Barrier | Self::FixedFurniture | Self::MappedFence => Kind::Barrier,
            Self::BridgeDeck => Kind::BridgeDeck,
            Self::BridgeWall => Kind::BridgeWall,
            Self::TunnelFloor => Kind::TunnelFloor,
            Self::TunnelWall => Kind::TunnelWall,
            Self::TunnelRoof => Kind::TunnelRoof,
            Self::Shed => Kind::Shed,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Solid,
    /// NON-SOLID overlap only when the producer proves authoritative terrain/
    /// support coverage. Structural road/support faces must remain Solid.
    RoadOverlayTerrain,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    Missing,
    Complete,
    SourceAbsent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid(&'static str),
    Limit(&'static str),
    Missing(Kind),
    Cancelled,
    Identity,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub layers: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub bytes: usize,
    pub work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            layers: 128,
            vertices: 2_000_000,
            triangles: 1_000_000,
            bytes: 128 * 1024 * 1024,
            work: 32_000_000,
        }
    }
}
/// Complete per-tile Collector construction peak, including old/new Vec and
/// exact vertex-index overlap, enforced before every allocation.
pub const TILE_CAPTURE_BYTES:usize=32*1024*1024;
impl Limits {
    /// Per-tile capture remains inside the same32MiB IR/growth category. Only
    /// the authenticated NativeCache49 producer may use the existing Collector
    /// hard triangle domain; Shared/browser/historical Native retain262144.
    pub fn tile_capture(profile: crate::ground_work::Profile) -> Self {
        let limits=Self {bytes:TILE_CAPTURE_BYTES,vertices:262_144,triangles:262_144,..Self::default()};
        #[cfg(not(target_arch="wasm32"))]
        let limits=if profile==crate::ground_work::Profile::NativeFullCityCache49 {
            Self {triangles:Self::default().triangles.min(limits.bytes/std::mem::size_of::<[u32;3]>()),..limits}
        }else{limits};
        #[cfg(target_arch="wasm32")]
        let _=profile;
        limits
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Stats {
    /// True only for exact-bit per-layer indexing. Vertex cap then counts
    /// unique stored positions; triangle and processed-corner bounds remain.
    pub indexed_vertices: bool,
    pub processed_corners: usize,
    pub layers: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub degenerate_triangles: usize,
    pub overlap_triangles: usize,
    pub retained_bytes: usize,
    pub peak_bytes: usize,
    pub work: usize,
}
pub struct Layer {
    kind: Kind,
    provenance: Provenance,
    level: i32,
    role: Role,
    origin: [f64; 3],
    positions: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    bounds: [[f64; 3]; 2],
    degenerate: usize,
}
impl Layer {
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn provenance(&self) -> Provenance {
        self.provenance
    }
    pub fn level(&self) -> i32 {
        self.level
    }
    pub fn role(&self) -> Role {
        self.role
    }
    pub fn origin(&self) -> [f64; 3] {
        self.origin
    }
    pub fn positions(&self) -> &[[f64; 3]] {
        &self.positions
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }
    /// Local [east,north,height-relative] basis, not render or Rapier axes.
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        self.bounds
    }
    pub fn degenerate_triangles(&self) -> usize {
        self.degenerate
    }
    /// Heap only; inline Layer is counted once by the owning layer vector.
    pub fn retained_bytes(&self) -> usize {
        self.positions.capacity() * size_of::<[f64; 3]>()
            + self.triangles.capacity() * size_of::<[u32; 3]>()
    }
}
pub struct Prepared {
    capture_profile: crate::ground_work::Profile,
    index: Arc<MapIndex>,
    world: Arc<World>,
    tile: TileId,
    source_digest: [u8; 32],
    bounds: [f64; 4],
    layers: Vec<Layer>,
    coverage: [Coverage; Kind::ALL.len()],
    stats: Stats,
}
impl Prepared {
    pub fn capture_profile(&self)->crate::ground_work::Profile {self.capture_profile}
    pub fn index(&self) -> &Arc<MapIndex> {
        &self.index
    }
    pub fn world(&self) -> &Arc<World> {
        &self.world
    }
    pub fn tile(&self) -> TileId {
        self.tile
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.source_digest
    }
    /// A render-quality request may replace its prepared World, never its
    /// authoritative Source recipe. Compare exact ordered f64 bits/indices,
    /// including signed zeros and all physical families, without another copy.
    pub fn same_geometry(&self, other: &Self) -> bool {
        self.geometry_difference(other).is_none()
    }

    /// Whether both were built from the same landmarks and passages. A page can
    /// gain them after its first load, and then its collisions change for real.
    pub fn same_content(&self, other: &Self) -> bool {
        let (a, b) = (self.world(), other.world());
        a.landmarks.attempted == b.landmarks.attempted
            && a.landmarks.sites().map(|p| p.digest).eq(b.landmarks.sites().map(|p| p.digest))
            && a.passages.prepared.is_some() == b.passages.prepared.is_some()
    }

    /// Identify the first failed invariant without logging or copying entire tiles.
    pub fn geometry_difference(&self, other: &Self) -> Option<(&'static str, Option<Kind>)> {
        let bits = |a: &[f64], b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a,b)| a.to_bits() == b.to_bits())
        };
        if !Arc::ptr_eq(&self.index, &other.index) || self.tile != other.tile
            || self.source_digest != other.source_digest || !bits(&self.bounds, &other.bounds)
        {
            return Some(("owner, inputs or bounds", None));
        }
        for kind in Kind::ALL {
            if self.coverage(kind) != other.coverage(kind) {
                return Some(("coverage", Some(kind)));
            }
        }
        for (a,b) in self.layers.iter().zip(&other.layers) {
            let kind = Some(a.kind);
            if a.kind != b.kind || a.provenance != b.provenance || a.level != b.level
                || a.role != b.role || a.degenerate != b.degenerate
            {
                return Some(("layer identity or degeneracy", kind));
            }
            if !a.bounds.iter().zip(&b.bounds).all(|(a,b)| bits(a,b)) || !bits(&a.origin,&b.origin) {
                return Some(("layer bounds or origin", kind));
            }
            if a.positions.len() != b.positions.len()
                || !a.positions.iter().zip(&b.positions).all(|(a,b)| bits(a,b))
            {
                return Some(("vertices", kind));
            }
            if a.triangles != b.triangles {
                return Some(("triangles", kind));
            }
        }
        let shared = self.layers.len().min(other.layers.len());
        self.layers.get(shared).or_else(|| other.layers.get(shared))
            .map(|layer| ("layer count", Some(layer.kind)))
    }

    /// Covered map [min_east,min_north,max_east,max_north], not a claim that
    /// individual source faces are clipped to that box.
    pub fn bounds(&self) -> [f64; 4] {
        self.bounds
    }
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }
    pub fn coverage(&self, kind: Kind) -> Coverage {
        self.coverage[kind as usize]
    }
    pub fn stats(&self) -> Stats {
        self.stats
    }
    /// Owned IR only. Existing shared MapIndex/World allocations count separately.
    pub fn retained_bytes(&self) -> usize {
        self.stats.retained_bytes
    }
    pub fn check_world(
        &self,
        index: &Arc<MapIndex>,
        world: &Arc<World>,
        tile: TileId,
        source_digest: [u8; 32],
    ) -> Result<()> {
        if !Arc::ptr_eq(index, &self.index)
            || !Arc::ptr_eq(world, &self.world)
            || tile != self.tile
            || source_digest != self.source_digest
        {
            return Err(Error::Identity);
        }
        Ok(())
    }
}
/// Worker-local collector. The optional borrowed callback never escapes into
/// Prepared. Native holds Arc<Prepared> BESIDE World, never inside World.
pub struct Collector<'a> {
    capture_profile: crate::ground_work::Profile,
    index: Arc<MapIndex>,
    tile: TileId,
    source_digest: [u8; 32],
    bounds: [f64; 4],
    layers: Vec<Layer>,
    coverage: [Coverage; Kind::ALL.len()],
    limits: Limits,
    vertices: usize,
    triangles: usize,
    owned: usize,
    peak: usize,
    work: usize,
    error: Option<Error>,
    cancelled: Option<&'a dyn Fn() -> bool>,
    terrain_provenance: Provenance,
    ipr_counts: Option<(u32, u32)>,
    osm_digest:Option<[u8;32]>,
    vertex_index: Option<vertex_index::Index>,
    #[cfg(test)]
    reference_faces: Vec<(usize, [[u64; 3]; 3])>,
}
fn vector<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| Error::Limit("allocation"))?;
    if v.capacity() != n {
        return Err(Error::Limit("allocation capacity"));
    }
    Ok(v)
}
impl<'a> Collector<'a> {
    pub fn new(
        index: Arc<MapIndex>,
        tile: TileId,
        source_digest: [u8; 32],
        bounds: [f64; 4],
        limits: Limits,
    ) -> Result<Self> {
        let hard = Limits::default();
        if limits.layers == 0
            || limits.layers > hard.layers
            || limits.vertices > hard.vertices
            || limits.triangles > hard.triangles
            || limits.bytes > hard.bytes
            || limits.work > hard.work
        {
            return Err(Error::Limit("limits"));
        }
        if bounds.iter().any(|v| !v.is_finite() || v.abs() > 1e7)
            || bounds[2] <= bounds[0]
            || bounds[3] <= bounds[1]
            || !index.contains_tile(tile)
        {
            return Err(Error::Invalid("tile bounds"));
        }
        let expected=index.tile_bounds(tile).ok_or(Error::Invalid("authenticated tile bounds"))?;
        if !index.tile.is_finite()
            || index.tile <= 0.
            || index.origin.iter().any(|v| !v.is_finite())
            || !index.reference().is_finite()
            || (expected[0] - bounds[0]).abs() > 1e-4
            || (expected[1] - bounds[1]).abs() > 1e-4
            || (bounds[2] - expected[2]).abs()
                > 1e-4
            || (bounds[3] - expected[3]).abs()
                > 1e-4
        {
            return Err(Error::Invalid("map/tile bounds"));
        }
        let owned = size_of::<Prepared>() + limits.layers * size_of::<Layer>();
        if owned > limits.bytes {
            return Err(Error::Limit("bytes"));
        }
        let terrain_provenance = if index
            .tin
            .as_ref()
            .is_some_and(|t| t.tiles.contains(&format!("{}_{}", tile.0, tile.1)))
        {
            Provenance::TerrainTin
        } else {
            Provenance::TerrainLattice
        };
        Ok(Self {
            capture_profile:Default::default(),
            index,
            tile,
            source_digest,
            bounds,
            layers: vector(limits.layers)?,
            coverage: [Coverage::Missing; Kind::ALL.len()],
            limits,
            vertices: 0,
            triangles: 0,
            owned,
            peak: owned,
            work: 0,
            error: None,
            cancelled: None,
            terrain_provenance,
            ipr_counts: None,
            osm_digest:None,
            vertex_index: None,
            #[cfg(test)]
            reference_faces: Vec::new(),
        })
    }
    pub(crate) fn with_capture_profile(mut self,profile:crate::ground_work::Profile)->Result<Self>{
        if self.triangles!=0 || self.vertex_index.is_some() || self.limits.triangles>Limits::tile_capture(profile).triangles {return Err(Error::Invalid("capture profile must precede source faces"));}
        self.capture_profile=profile;Ok(self)
    }
    pub fn with_cancellation(mut self, cancelled: &'a dyn Fn() -> bool) -> Self {
        self.cancelled = Some(cancelled);
        self
    }
    /// Opt-in storage change before the first source face. The same geometry
    /// limits apply to unique positions/triangles; all raw corners still pass
    /// the work budget. Temporary lookup storage is charged and dropped at seal.
    pub fn with_indexed_vertices(mut self) -> Result<Self> {
        if self.triangles != 0 || self.vertex_index.is_some() {
            return Err(Error::Invalid("vertex indexing must precede source faces"));
        }
        let bytes = vertex_index::Index::bytes(self.limits.vertices)?;
        if self
            .owned
            .checked_add(bytes)
            .is_none_or(|n| n > self.limits.bytes)
        {
            return Err(Error::Limit("vertex index bytes"));
        }
        self.take(bytes / 8)?;
        let index = vertex_index::Index::new(self.limits.vertices)?;
        self.owned += index.retained_bytes();
        self.peak = self.peak.max(self.owned);
        self.vertex_index = Some(index);
        Ok(self)
    }
    pub(crate) fn cancellation(&self) -> Option<&'a dyn Fn() -> bool> {
        self.cancelled
    }
    fn check(&self) -> Result<()> {
        if let Some(e) = self.error {
            return Err(e);
        }
        if self.cancelled.is_some_and(|f| f()) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
    fn take(&mut self, n: usize) -> Result<()> {
        self.check()?;
        if n > self.limits.work.saturating_sub(self.work) {
            return Err(Error::Limit("work"));
        }
        self.work += n;
        Ok(())
    }
    fn reject<T>(&mut self, result: Result<T>) -> Result<T> {
        if let Err(e) = result {
            self.error = Some(e);
        }
        result
    }
    fn grow<T>(
        v: &mut Vec<T>,
        needed: usize,
        owned: &mut usize,
        peak: &mut usize,
        limit: usize,
        cap: usize,
    ) -> Result<()> {
        if needed <= v.capacity() {
            return Ok(());
        }
        let new = needed.max(v.capacity().saturating_mul(2)).min(cap);
        if new < needed {
            return Err(Error::Limit("geometry capacity"));
        }
        let bytes = new
            .checked_mul(size_of::<T>())
            .ok_or(Error::Limit("bytes"))?;
        let overlap = owned.checked_add(bytes).ok_or(Error::Limit("bytes"))?;
        if overlap > limit {
            return Err(Error::Limit("bytes"));
        }
        *peak = (*peak).max(overlap);
        let old = v.capacity() * size_of::<T>();
        v.try_reserve_exact(new - v.len())
            .map_err(|_| Error::Limit("allocation"))?;
        if v.capacity() != new {
            return Err(Error::Limit("allocation capacity"));
        }
        *owned = *owned - old + bytes;
        Ok(())
    }
    pub(crate) fn cold_source_work(&mut self, work: usize) -> Result<()> {
        let result=self.take(work); self.reject(result)
    }
    pub fn triangle(
        &mut self,
        kind: Kind,
        provenance: Provenance,
        level: i32,
        role: Role,
        points: [[f64; 3]; 3],
    ) -> Result<()> {
        if kind == Kind::Building {
            return self.reject(Err(Error::Invalid("use pristine IPR decoder")));
        }
        let result = self.triangle_inner(kind, provenance, level, role, points);
        self.reject(result)
    }
    fn triangle_inner(
        &mut self,
        kind: Kind,
        provenance: Provenance,
        level: i32,
        role: Role,
        points: [[f64; 3]; 3],
    ) -> Result<()> {
        self.take(4 + self.layers.len())?;
        if self.coverage[kind as usize] != Coverage::Missing
            || provenance.kind() != kind
            || role == Role::RoadOverlayTerrain && (kind != Kind::Road || level != 0)
        {
            return Err(Error::Invalid("layer provenance/state"));
        }
        if kind == Kind::Terrain && self.terrain_provenance != provenance {
            return Err(Error::Invalid("declared terrain source"));
        }
        if kind == Kind::Terrain && level != 0 {
            return Err(Error::Invalid("terrain level"));
        }
        if points.iter().any(|p| {
            p.iter().any(|v| !v.is_finite())
                || p[0].abs() > 1e7
                || p[1].abs() > 1e7
                || p[2].abs() > 1e6
        }) {
            return Err(Error::Invalid("source point"));
        }
        if (self.vertex_index.is_none() && self.vertices.saturating_add(3) > self.limits.vertices)
            || self.triangles == self.limits.triangles
        {
            return Err(Error::Limit("geometry"));
        }
        let slot = if let Some(i) = self.layers.iter().position(|l| {
            l.kind == kind && l.provenance == provenance && l.level == level && l.role == role
        }) {
            i
        } else {
            if self.layers.len() == self.limits.layers {
                return Err(Error::Limit("layers"));
            }
            let origin = [self.bounds[0], self.bounds[1], 0.];
            self.layers.push(Layer {
                kind,
                provenance,
                level,
                role,
                origin,
                positions: Vec::new(),
                triangles: Vec::new(),
                bounds: [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]],
                degenerate: 0,
            });
            self.layers.len() - 1
        };
        let layer = &mut self.layers[slot];
        let triangles = layer.triangles.len() + 1;
        if self.vertex_index.is_none() {
            let n = layer.positions.len() + 3;
            Self::grow(
                &mut layer.positions,
                n,
                &mut self.owned,
                &mut self.peak,
                self.limits.bytes,
                self.limits.vertices,
            )?;
        }
        Self::grow(
            &mut layer.triangles,
            triangles,
            &mut self.owned,
            &mut self.peak,
            self.limits.bytes,
            self.limits.triangles,
        )?;
        let local = points.map(|p| [p[0] - layer.origin[0], p[1] - layer.origin[1], p[2]]);
        // Test-only bounded observer records the actual input, before lookup.
        // It is not retained/counted as a production Prepared allocation.
        #[cfg(test)]
        if self.vertex_index.is_some() {
            assert!(self.reference_faces.len() < self.limits.triangles);
            self.reference_faces
                .push((slot, local.map(|p| p.map(f64::to_bits))));
        }
        let a = glam::DVec3::from_array(local[1]) - glam::DVec3::from_array(local[0]);
        let b = glam::DVec3::from_array(local[2]) - glam::DVec3::from_array(local[0]);
        if a.cross(b).length_squared() == 0. {
            layer.degenerate += 1;
        }
        for p in local {
            for (axis, v) in p.into_iter().enumerate() {
                layer.bounds[0][axis] = layer.bounds[0][axis].min(v);
                layer.bounds[1][axis] = layer.bounds[1][axis].max(v);
            }
        }
        let mut ids = [0; 3];
        for (corner, p) in local.into_iter().enumerate() {
            let found = self
                .vertex_index
                .as_ref()
                .map(|index| {
                    index.find(
                        slot,
                        p.map(f64::to_bits),
                        &self.layers,
                        self.limits.work - self.work,
                    )
                })
                .transpose()?;
            if let Some((_, Some(id), probes)) = found {
                self.take(probes)?;
                ids[corner] = id;
                continue;
            }
            if let Some((_, _, probes)) = found {
                self.take(probes)?;
            }
            if self.vertices == self.limits.vertices {
                return Err(Error::Limit("geometry"));
            }
            let layer = &mut self.layers[slot];
            let n = layer.positions.len();
            Self::grow(
                &mut layer.positions,
                n + 1,
                &mut self.owned,
                &mut self.peak,
                self.limits.bytes,
                self.limits.vertices,
            )?;
            let id = u32::try_from(n).map_err(|_| Error::Limit("indices"))?;
            layer.positions.push(p);
            self.vertices += 1;
            if let Some((at, _, _)) = found {
                self.vertex_index.as_mut().unwrap().insert(at, slot, id);
            }
            ids[corner] = id;
        }
        self.layers[slot].triangles.push(ids);
        self.triangles += 1;
        Ok(())
    }
    /// Called only after the actual complete producer has finished this kind,
    /// including genuine zero geometry. Terrain must have real support faces.
    pub fn complete(&mut self, kind: Kind) -> Result<()> {
        let result = (|| {
            self.take(1)?;
            if self.coverage[kind as usize] != Coverage::Missing {
                return Err(Error::Invalid("coverage state"));
            }
            if kind == Kind::Terrain
                && !self
                    .layers
                    .iter()
                    .any(|l| l.kind == kind && l.triangles.len() > l.degenerate)
            {
                return Err(Error::Missing(kind));
            }
            self.coverage[kind as usize] = Coverage::Complete;
            Ok(())
        })();
        self.reject(result)
    }
    /// Positively source-absent, never an unavailable/unprepared producer.
    pub fn absent(&mut self, kind: Kind) -> Result<()> {
        let result = (|| {
            self.take(1)?;
            if kind == Kind::Terrain
                || self.coverage[kind as usize] != Coverage::Missing
                || self.layers.iter().any(|l| l.kind == kind)
            {
                return Err(Error::Invalid("source absence"));
            }
            self.coverage[kind as usize] = Coverage::SourceAbsent;
            Ok(())
        })();
        self.reject(result)
    }
    /// Actual uncompressed IPR bytes BEFORE facade.apply_families. Header,
    /// lengths and metadata counts are checked; original winding is retained.
    pub fn pristine_ipr(&mut self, bytes: &[u8], counts: &IprCounts) -> Result<()> {self.pristine_ipr_with_passages(bytes,counts,None)}
    pub fn pristine_ipr_with_passages(&mut self,bytes:&[u8],counts:&IprCounts,passages:Option<&crate::passages::Prepared>)->Result<()> {
        self.pristine_ipr_with_landmarks(bytes,counts,passages,None)
    }
    pub fn pristine_ipr_with_landmarks(&mut self,bytes:&[u8],counts:&IprCounts,passages:Option<&crate::passages::Prepared>,landmarks:Option<&crate::landmarks::Outcome>)->Result<()> {
        self.pristine_ipr_inner(bytes,counts,passages,landmarks,true)
    }
    fn pristine_ipr_inner(&mut self,bytes:&[u8],counts:&IprCounts,passages:Option<&crate::passages::Prepared>,landmarks:Option<&crate::landmarks::Outcome>,finalize:bool)->Result<()> {
        let result = (|| {
            self.take(1)?;
            if bytes.len() < 8 || bytes.len() > crate::MAX_ASSET_BYTES {
                return Err(Error::Invalid("IPR length"));
            }
            let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
            let buildings = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
            let colors = 8usize
                .checked_add(n.checked_mul(18).ok_or(Error::Limit("IPR count"))?)
                .and_then(|v| v.checked_add(3))
                .ok_or(Error::Limit("IPR bytes"))?
                & !3;
            let legacy = colors
                .checked_add(n.checked_mul(3).ok_or(Error::Limit("IPR colors"))?)
                .ok_or(Error::Limit("IPR bytes"))?;
            let extended = legacy.checked_add(n).ok_or(Error::Limit("IPR bytes"))?;
            if n != counts.triangles as usize
                || buildings != counts.buildings
                || (bytes.len() != legacy && bytes.len() != extended)
                || n == 0 && bytes.len() != 8
            {
                return Err(Error::Invalid("IPR header/payload"));
            }
            self.ipr_counts = Some((counts.triangles, counts.buildings));
            if n == 0 && landmarks.is_none_or(|p|p.replacements.is_empty()) {
                return if finalize{self.absent(Kind::Building)}else{Ok(())};
            }
            for t in 0..n {
                if landmarks.is_some_and(|p|p.excludes(t as u32)){continue;}
                let points = std::array::from_fn(|v| {
                    let at = 8 + t * 18 + v * 6;
                    let word = |o| {
                        f64::from(i16::from_le_bytes([bytes[at + o], bytes[at + o + 1]])) / 100.
                    };
                    [self.bounds[0] + word(0), self.bounds[1] + word(4), word(2)]
                });
                if let Some(p)=passages{p.cut(t as u32,points,|points|self.triangle_inner(Kind::Building,Provenance::PristineIpr,0,Role::Solid,points).map_err(Into::into)).map_err(|e|e.downcast_ref::<Error>().copied().unwrap_or(Error::Invalid("passage f64 source cut")))?;}else{
                    self.triangle_inner(Kind::Building,Provenance::PristineIpr,0,Role::Solid,points)?;
                }
            }
            self.passage_lining(passages)?;
            if let Some(landmarks)=landmarks{for source in &landmarks.replacements{let model=&source.model;for tri in &model.triangles{
                let points=tri.map(|i|{let p=model.positions[i as usize];[p[0],-p[2],p[1]]});
                self.triangle_inner(Kind::Building,Provenance::Landmark,0,Role::Solid,points)?;
            }}}
            if finalize{self.complete(Kind::Building)}else{Ok(())}
        })();
        self.reject(result)
    }
    fn passage_lining(&mut self,passages:Option<&crate::passages::Prepared>)->Result<()> {
        if let Some(p)=passages {
            p.visit_lining(|face|{
                // The raised visual floor is already supported by terrain.
                if face.finish!=2 {
                    let t=face.position;
                    self.triangle_inner(Kind::Building,Provenance::PassageLining,0,Role::Solid,std::array::from_fn(|v|[t[v*3],-t[v*3+2],t[v*3+1]]))?;
                }
                Ok(())
            }).map_err(|e|e.downcast_ref::<Error>().copied().unwrap_or(Error::Invalid("passage lining stream")))?;
        }
        Ok(())
    }
    pub(crate) fn source_buildings(&mut self,world:&World,raw:Option<&[u8]>,counts:Option<&IprCounts>,available:usize)->Result<()> {
        let prior_limit=self.limits.bytes;
        self.limits.bytes=self.limits.bytes.min(self.owned.checked_add(available).ok_or(Error::Limit("OSM worker scope overflow"))?);
        let result=(||{
            let osm=world.osm_buildings.as_ref().ok_or(Error::Missing(Kind::Building))?;
            if !Arc::ptr_eq(&self.index,&world.index)||self.tile!=osm.tile()||!osm.belongs(world){return Err(Error::Identity);}
            match (raw,counts){
                (Some(raw),Some(counts))=>self.pristine_ipr_inner(raw,counts,world.passages.prepared.as_deref(),Some(&world.landmarks),false)?,
                (None,None)=>{self.passage_lining(world.passages.prepared.as_deref())?;for source in &world.landmarks.replacements{let model=&source.model;for tri in &model.triangles{self.triangle_inner(Kind::Building,Provenance::Landmark,0,Role::Solid,tri.map(|i|{let p=model.positions[i as usize];[p[0],-p[2],p[1]]}))?;}}},
                _=>return Err(Error::Identity),
            }
            for tri in osm.physical(){self.triangle_inner(Kind::Building,Provenance::OsmBuilding,0,Role::Solid,*tri)?;}
            for pane in world.mesh.render_roles.iter().filter(|r|r.role==crate::render_roles::Role::StationGlass){
                for tri in world.mesh.vertices[pane.vertices.clone()].as_chunks::<3>().0{
                    self.triangle_inner(Kind::Building,Provenance::StationGlass,0,Role::Solid,tri.each_ref().map(|v|{
                        let [x,h,z]=v.position.map(f64::from);
                        [x,-z,h]
                    }))?;
                }
            }
            self.osm_digest=Some(osm.metadata_digest());
            if self.layers.iter().any(|l|l.kind==Kind::Building){self.complete(Kind::Building)}else{self.absent(Kind::Building)}
        })();
        self.limits.bytes=prior_limit;
        self.reject(result)
    }
    /// Existing prepaid physical construction ceiling, including Vec growth.
    pub(crate) fn construction_limit_bytes(&self)->usize { self.limits.bytes }
    /// Cold diagnostic only. This does not certify coverage or produce an
    /// installable receipt; `finish` still validates every required producer.
    pub fn observed_stats(&self) -> Stats {
        Stats {
            indexed_vertices: self.vertex_index.is_some(),
            processed_corners: self.triangles * 3,
            layers: self.layers.len(),
            vertices: self.vertices,
            triangles: self.triangles,
            degenerate_triangles: self.layers.iter().map(|l| l.degenerate).sum(),
            overlap_triangles: self
                .layers
                .iter()
                .filter(|l| l.role == Role::RoadOverlayTerrain)
                .map(|l| l.triangles.len())
                .sum(),
            retained_bytes: self.owned,
            peak_bytes: self.peak,
            work: self.work,
        }
    }
    pub fn finish(mut self, world: Arc<World>) -> Result<Prepared> {
        self.take(Kind::ALL.len() + self.layers.len())?;
        if !Arc::ptr_eq(&self.index, &world.index)
            || world.tiles.len() != 1
            || TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j) != self.tile
            || world.bounds != self.bounds
            || world.tiles[0].metadata.r#box != self.bounds
        {
            return Err(Error::Identity);
        }
        for kind in Kind::ALL {
            if self.coverage[kind as usize] == Coverage::Missing {
                return Err(Error::Missing(kind));
            }
        }
        let meta = &world.tiles[0].metadata;
        self.take(meta.structures.len() + meta.roads.len())?;
        for (i, s) in meta.structures.iter().enumerate() {
            if world.declared_level(i).is_none() {
                return Err(Error::Missing(if s.kind == crate::levels::Kind::Tunnel {
                    Kind::TunnelFloor
                } else {
                    Kind::BridgeDeck
                }));
            }
        }
        match (&meta.ipr, self.ipr_counts) {
            (Some(counts), Some((triangles, buildings)))
                if counts.triangles == triangles && counts.buildings == buildings => {}
            (None, None) if self.coverage[Kind::Building as usize] == Coverage::SourceAbsent || world.osm_buildings.as_ref().is_some_and(|p|p.belongs(&world)&&self.osm_digest==Some(p.metadata_digest())) => {}
            _ => return Err(Error::Identity),
        }
        if world.osm_buildings.as_ref().is_some_and(|p|p.stats.triangles>0&&(!p.belongs(&world)||self.osm_digest!=Some(p.metadata_digest()))){return Err(Error::Missing(Kind::Building));}
        let road = meta.roads.values().any(|ps| !ps.is_empty());
        let bridge = meta
            .structures
            .iter()
            .any(|s| s.kind == crate::levels::Kind::Bridge);
        let tunnel = meta
            .structures
            .iter()
            .any(|s| s.kind == crate::levels::Kind::Tunnel);
        for (kind, required) in [
            (Kind::Road, road),
            (Kind::Kerb, road),
            (Kind::SurveyedStair, !meta.flights.is_empty()),
            (
                Kind::StepWall,
                meta.terraces.as_ref().is_some_and(|v| !v.is_empty())
                    || meta.areas.get("water").is_some_and(|v| !v.is_empty()),
            ),
            (
                Kind::Barrier,
                !meta.walls.is_empty() || !meta.fences.is_empty(),
            ),
            (Kind::BridgeDeck, bridge),
            (Kind::BridgeWall, bridge),
            (Kind::TunnelFloor, tunnel),
            (Kind::TunnelWall, tunnel),
            (Kind::TunnelRoof, tunnel),
            (Kind::Shed,!meta.sheds.is_empty()),
        ] {
            if required && self.coverage[kind as usize] != Coverage::Complete {
                return Err(Error::Missing(kind));
            }
        }
        if self
            .layers
            .iter()
            .any(|l| l.role == Role::RoadOverlayTerrain)
            && self.coverage[Kind::Terrain as usize] != Coverage::Complete
        {
            return Err(Error::Missing(Kind::Terrain));
        }
        let mut stats = self.observed_stats();
        #[cfg(test)]
        if self.vertex_index.is_some() {
            for (slot, layer) in self.layers.iter().enumerate() {
                let expected = self
                    .reference_faces
                    .iter()
                    .filter(|(s, _)| *s == slot)
                    .map(|(_, t)| *t);
                let actual = layer
                    .triangles
                    .iter()
                    .map(|t| t.map(|i| layer.positions[i as usize].map(f64::to_bits)));
                assert!(
                    expected.eq(actual),
                    "expanded actual source faces/sequence changed in {:?}",
                    layer.kind
                );
            }
        }
        if let Some(index) = self.vertex_index.take() {
            self.owned -= index.retained_bytes();
            drop(index);
            stats.retained_bytes = self.owned;
        }
        Ok(Prepared {
            capture_profile:self.capture_profile,
            index: self.index,
            world,
            tile: self.tile,
            source_digest: self.source_digest,
            bounds: self.bounds,
            layers: self.layers,
            coverage: self.coverage,
            stats,
        })
    }
}

#[cfg(test)]
#[path = "physics_source/tests.rs"]
mod tests;
