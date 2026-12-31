//! Owned, independently schedulable Stage 4 tile jobs. The native host runs build
//! on workers; the browser can schedule the same builder cooperatively/in a worker.
//! No live world or renderer is mutated by fetch/decode/build.
use crate::{
    AssetSource, HeightGrid, MapIndex, Mesh, TileMetadata,
    bounded::{Tile, World},
    streaming::{TileId, checked_bytes},
    unpack,
};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
pub mod physics_budget;

/// A measured preparation phase can outgrow a deliberately reduced native
/// worker. Preserve its exact lower bound across the loader, independently
/// of errors in the map data or in the cooked result.
#[derive(Debug)]
pub struct WorkerShortfall {
    pub required: usize,
    phase: &'static str,
}

impl std::fmt::Display for WorkerShortfall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} phase exceeds admitted worker ({} bytes required)", self.phase, self.required)
    }
}
impl std::error::Error for WorkerShortfall {}

fn check_worker_phase(phase: &'static str, required: usize, available: usize) -> Result<()> {
    ensure!(required <= available, WorkerShortfall { phase, required });
    Ok(())
}

mod r1_facades;
mod courtyard;

/// Five-file recheck of an existing wire home. This cannot be built as
/// a fresh tile because it borrows the passage identity from the pinned World.
pub struct WireInputs(TileBytes);
impl WireInputs {
    pub async fn fetch(source: &impl AssetSource, home: &crate::native_wires::Coverage) -> Result<Self> {
        let world = home.world();
        let id = home.provenance().ticket.tile;
        Ok(Self(TileBytes::fetch_parts(source, &world.index, id, None, Some(home)).await?))
    }
    pub fn prepare(
        &self, index: Arc<MapIndex>, sources: Option<Arc<crate::tile_sources::TileSources>>,
        home: &crate::native_wires::Coverage, coverage: &[crate::native_wires::Coverage],
        cancelled: impl Fn() -> bool, limit: usize,
    ) -> std::result::Result<Arc<crate::native_wires::Receipt>, crate::native_wires::Error> {
        self.0.prepare_wires_for_existing_world_with_limit(index, sources, home, coverage, cancelled, limit)
    }
}
impl From<TileBytes> for WireInputs {
    fn from(bytes: TileBytes) -> Self { Self(bytes) }
}

/// One optional height input for a street whose poles already needed
/// a neighboring ground. Terrain and Rapier source capture use only
/// their independently validated inputs.
pub struct WireGround {
    source: crate::native_wires::DeferredGround,
    missing: [f64; 2],
    _credit: crate::streaming::TemporaryCpu,
}
impl WireGround {
    pub fn borrow(
        cache: &crate::streaming::Cache<PreparedTile>,
        id: TileId,
        missing: [f64; 2],
        available: usize,
    ) -> Option<Box<Self>> {
        let row = cache.resident(id)?;
        let tile = row.payload.as_ref().filter(|p| p.world.source_ground)?;
        // Until pole construction only the descriptor and a Weak are
        // live. Account for the Arc allocation even if its owner retires.
        let bytes = size_of::<Self>() + size_of::<World>() + 2 * size_of::<usize>();
        if bytes > available { return None; }
        let credit = cache.reserve_temporary_cpu(bytes)?;
        let source = crate::native_wires::Coverage::from_prepared_ground(row.ticket, tile)
            .ok()?.defer();
        Some(Box::new(Self { source, missing, _credit: credit }))
    }
}

pub struct TileBytes {
    wire_ground: Option<Box<WireGround>>,
    trial_digest: Option<[u8;32]>,
    preview_digest: Option<[u8;32]>,
    signs:Option<Result<crate::traffic_signs::inputs::Inputs,String>>,
    signs_flags:crate::sign_placement::parking::Flags,
    landmarks:Option<crate::landmarks::Inputs>,
    source_ground_requested:bool,
    support_world_only:bool,
    placement_queries:bool,
    optional_overlay:bool,
    defer_land:bool,
    #[cfg(not(target_arch="wasm32"))]
    land_trial:bool,
    ground_spacing:Option<crate::ground_quality::Spacing>,
    roof_clutter:bool,
    overhead_windows:bool,
    worker_budget:physics_budget::WorkerBudget,
    ground_work:crate::ground_work::Profile,
    passages:crate::passages::State,
    shell:Result<Option<crate::building_shell::Inputs>,String>,
    shell_requested:bool,
    ground_relief_request:crate::ground_relief::Request,
    /// Shadowers fetched for the ground's sky view when no shell input exists.
    relief_inputs:Option<Result<crate::ground_relief::Inputs,String>>,
    pub id: TileId,
    standing_request:crate::standing_trees::Request,
    land_use_request:crate::land_use::Request,
    mapped_fences_request:crate::mapped_fences::Request,
    static_tram_request:crate::static_tram::Request,
    metadata: Vec<u8>,
    heights: Vec<u8>,
    ipr: Option<Vec<u8>>,
    tin: Option<Vec<u8>>,
    levels: Option<Vec<u8>>,
    facades: Result<Option<Vec<u8>>, String>,
    facade_index: Option<Vec<u8>>,
    facade_staging_bytes: usize,
    pub encoded_bytes: usize,
}
/// Bounded retained-World allowance computed from the actual produced World and
/// its decoded source metadata size. This is accounting, not ground readiness.
pub struct WorldPin(usize);
/// A CPU support completion, never render or Collision page readiness.
pub struct SupportWorld {
    pub world: Arc<World>,
    pub source_digest: [u8; 32],
    /// Candidate occupancy only. The host must authenticate the current
    /// publication ticket and apply detached rows at query time.
    pub furniture: Option<Arc<crate::native_benches::Receipt>>,
}
impl SupportWorld {
    /// The standing bank outlives the worker without a PreparedTile to
    /// charge its shared storage. Map and metadata pins remain host-owned.
    pub fn retained_bytes(&self) -> Result<usize> {
        checked_bytes([self.world.retained_bytes()?,
            self.world.fence_sections.get().map_or(0, |s| s.bytes()),
            self.furniture.as_ref().map_or(0, |receipt| receipt.retained_bytes())])
    }
}
impl WorldPin {
    pub fn prepare(world: &World, decoded_metadata_bytes: usize) -> Result<Self> {
        Ok(Self(checked_bytes([
            world.retained_bytes()?,
            // A worker can outlive Streaming's shared map scope. Its real
            // World→MapIndex pin remains conservatively charged until drop.
            world.index.retained_bytes()?,
            // Same map-owned shelter keys/bitset can escape with this World.
            // Regular residents charge it once through TileSources; this is
            // only the separately reserved asynchronous source-owner pin.
            world.shelters.as_ref().map_or(0,|s|s.shared_runtime_bytes()),
            2 * std::mem::size_of::<usize>(),
            decoded_metadata_bytes
                .checked_mul(16)
                .context("metadata pin overflow")?,
            std::mem::size_of::<World>(),
            2 * std::mem::size_of::<usize>(),
        ])?))
    }
}
pub struct PreparedTile {
    pub chimney_smoke:Option<Arc<crate::chimney_smoke::Prepared>>,
    /// Optional cold complete close clusters. The immutable bank is a source
    /// stamp for contact-shade jobs; visual/physics publication is host-owned.
    pub close:Arc<Vec<Arc<crate::building_close::Complete>>>,
    pub shell:Result<Option<Box<crate::building_shell::Receipt>>,String>,
    pub shell_requested:bool,
    /// Source ground relief (hill shade x broad) and sky view of this tile.
    /// Unrequested is Ok(None); a requested failure is an explicit error, never
    /// an invented flat map. The renderer uploads it once per page.
    pub ground_relief:Result<Option<Arc<crate::ground_relief::Prepared>>,String>,
    /// Cold actual Charles clipDecks rail-foot query; never retained across World replacement.
    pub lamp_rails:Result<Option<Box<crate::street_lamps::rails::Prepared>>,String>,
    pub world: Arc<World>,
    pub deferred_land: Option<crate::streaming::DeferredLand>,
    pub land_use:Result<Option<crate::land_use::Prepared>,String>,
    pub mapped_fences:Result<Option<Box<crate::mapped_fences::Prepared>>,String>,
    pub static_tram:Result<Option<Box<crate::static_tram::Prepared>>,String>,
    pub source_digest: [u8; 32],
    pub chunks: Arc<Vec<crate::chunks::Chunk>>,
    pub world_pin: WorldPin,
    /// Immutable CPU cache survives GPU loss; the host prepares GPU resources.
    pub facades: Option<Arc<crate::facade_route::PreparedTile>>,
    pub facade_chunks: Vec<crate::facade_route::FacadeChunk>,
    /// Optional presentation failure never certifies absent source geometry.
    pub facade_error: Option<String>,
    /// Missing legacy graph fields do not masquerade as an empty graph, and
    /// does not prevent a separately ready collision/render tile from loading.
    pub navigation: Result<crate::navigation::Input, String>,
    /// Actual cold fields only; missing land/posts/no-parking inputs still gate
    /// placement. A malformed receipt never changes collision/render decoding.
    pub parking: Result<crate::parking_inputs::Receipt, String>,
    pub sound: Result<crate::sound_surface::PreparedTile, String>,
    pub wires: Result<Arc<crate::native_wires::Receipt>, crate::native_wires::Error>,
    pub bins: Result<Option<Arc<crate::native_bins::Receipt>>, String>,
    pub benches:Result<Option<Arc<crate::native_benches::Receipt>>,String>,
    /// Opt-in source collision IR beside World. Unrequested is Ok(None); missing
    /// or unsupported producers are errors, never an empty physics scene.
    pub physics: Result<Option<Arc<crate::physics_source::Prepared>>, String>,
    /// Shared map-wide owner survives optional per-tile receipt failure.
    pub bin_catalogue: Option<Arc<crate::native_bins::Catalogue>>,
    /// Shared map-wide evidence is counted once by the owning host.
    pub source_context: Option<Arc<crate::tile_sources::TileSources>>,
    /// Conservative accounting includes a 16x metadata allowance for serde's
    /// pointer-rich arrays/maps. GPU copies and shared index are separate costs.
    pub cpu_budget_bytes: usize,
    pub encoded_bytes: usize,
}
impl PreparedTile {
    /// Genuine World/metadata plus its escaping MapIndex pin. This deliberately
    /// overlaps a live shared map charge while both owners exist.
    pub fn ground_world_pin_bytes(&self) -> usize {
        self.world_pin.0
    }
    /// This immutable chunk allocation is counted once in residency, and reserved
    /// separately while a worker can outlive that resident. No geometry clone.
    pub fn ground_chunks_pin_bytes(&self) -> usize {
        self.chunks
            .iter()
            .map(crate::chunks::Chunk::retained_bytes)
            .sum::<usize>()
            + self.chunks.capacity() * std::mem::size_of::<crate::chunks::Chunk>()
            + std::mem::size_of::<Vec<crate::chunks::Chunk>>()
            + 2 * std::mem::size_of::<usize>()
    }
    pub fn bin_catalogue(&self) -> Option<&Arc<crate::native_bins::Catalogue>> {
        self.bin_catalogue.as_ref()
    }
}
impl TileBytes {
    /// Identical semantic Ground/roof/Shell producer without unused render
    /// Chunks. The caller retains the exact SourceSupport worker loan.
    pub fn build_source_support_world(self,index:Arc<MapIndex>,sources:Arc<crate::tile_sources::TileSources>,cancelled:impl Fn()->bool)->Result<SupportWorld>{
        self.build_source_support_with_catalogue(index, sources, None, cancelled)
    }
    /// Run the full furniture site and placement producers when a catalogue
    /// is present. A failed receipt cannot become an empty pedestrian grid.
    pub fn build_source_support_with_catalogue(
        self, index: Arc<MapIndex>, sources: Arc<crate::tile_sources::TileSources>,
        catalogue: Option<Arc<crate::native_bins::Catalogue>>, cancelled: impl Fn() -> bool,
    ) -> Result<SupportWorld> {
        self.build_support_with_navigation(index,sources,catalogue,cancelled).map(|p|p.0)
    }
    /// Private pedestrian queries consume the samplers and blockers but
    /// never publish geometry. Rebuild normally before any other use.
    pub fn build_placement_with_navigation(
        mut self, index: Arc<MapIndex>, sources: Arc<crate::tile_sources::TileSources>,
        catalogue: Option<Arc<crate::native_bins::Catalogue>>, cancelled: impl Fn() -> bool,
    ) -> Result<(SupportWorld,Result<crate::navigation::Input,String>)> {
        self.placement_queries = true;
        self.build_support_with_navigation(index, sources, catalogue, cancelled)
    }
    /// Keep the already prepared street input when the host owns a graph receipt.
    pub fn build_support_with_navigation(
        mut self, index: Arc<MapIndex>, sources: Arc<crate::tile_sources::TileSources>,
        catalogue: Option<Arc<crate::native_bins::Catalogue>>, cancelled: impl Fn() -> bool,
    ) -> Result<(SupportWorld,Result<crate::navigation::Input,String>)> {
        ensure!(self.shell_requested,"support World requires actual Shell request");
        let id=self.id;
        self.source_ground_requested=true;self.support_world_only=true;
        self.worker_budget=physics_budget::WorkerBudget::SourceSupport;
        let needs_fences=self.mapped_fences_request==crate::mapped_fences::Request::Requested;
        let packet=self.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources),&[],catalogue.clone(),false,&cancelled)?;
        // Sign posts contribute to placement_raw. A failed requested
        // catalogue must not turn a blocked cell into walkable ground.
        if packet.world.traffic_signs_requested {
            ensure!(packet.world.traffic_signs.get().is_some(), "support sign blockers unavailable: {:?}",
                packet.world.traffic_signs_error.get());
        }
        let furniture = if let Some(owner) = catalogue {
            let receipt = packet.benches.as_ref().map_err(|e|anyhow::anyhow!("support furniture: {e}"))?
                .as_ref().context("support furniture receipt absent")?;
            ensure!(receipt.owns(&packet.world, &owner) && receipt.tile() == id
                && receipt.source_digest() == packet.source_digest, "support furniture ownership");
            Some(Arc::clone(receipt))
        } else { None };
        if needs_fences {
            ensure!(packet.mapped_fences.as_ref().map_err(|e|anyhow::anyhow!("support fences: {e}"))?.is_none()
                && packet.world.fence_sections.get().is_some(), "support fence owner missing or drawable");
        }
        ensure!(!cancelled()&&packet.chunks.is_empty()&&packet.physics.as_ref().is_ok_and(Option::is_none),"support World has render/Collision publication or cancellation");
        let shell=packet.shell.as_ref().map_err(|e|anyhow::anyhow!("Source support Shell: {e}"))?.as_ref().context("Source support Shell absent")?;
        ensure!(shell.owns(&index)&&packet.world.source_ground&&packet.world.source_roof_readiness().is_ready(),"Source support ground/roof/Shell incomplete: tile={id:?}, shell_owned={}, source_ground={}, roof={:?}",shell.owns(&index),packet.world.source_ground,packet.world.source_roof_readiness());
        let world=Arc::clone(&packet.world);let source_digest=packet.source_digest;
        let navigation=packet.navigation;
        Ok((SupportWorld{world,source_digest,furniture},navigation))
    }
    /// Called only after the host has borrowed the real Source worker credit.
    /// Initial coarse seeds stay unchanged until a complete replacement exists.
    pub async fn fetch_landmarks(&mut self,assets:&impl AssetSource,index:&Arc<MapIndex>,sources:&crate::tile_sources::TileSources,previous:&[Arc<crate::landmarks::Replacement>])->Result<()> {
        ensure!(self.landmarks.is_none(),"landmark asset job already requested");
        self.landmarks=Some(crate::landmarks::Inputs::fetch(assets,index,sources,self.id,previous).await?);self.source_ground_requested=true;Ok(())
    }
    pub async fn fetch_landmarks_with_neighbors(&mut self,assets:&impl AssetSource,data:&impl AssetSource,index:&Arc<MapIndex>,sources:&crate::tile_sources::TileSources,previous:&[Arc<crate::landmarks::Replacement>],donors:&[crate::native_wires::Coverage])->Result<()> {
        ensure!(self.landmarks.is_none(),"landmark asset job already requested");
        let mut input=crate::landmarks::Inputs::fetch_with_data(assets,data,index,sources,self.id,previous,donors).await?;
        input.fetch_neighbors(data,index,sources,self.id,donors).await?;
        self.landmarks=Some(input);self.source_ground_requested=true;Ok(())
    }
    pub(crate) fn with_landmark_alias(mut self,model:Arc<crate::models::landmarks::Prepared>)->Self {
        self.landmarks=Some(crate::landmarks::Inputs::alias(model));self.source_ground_requested=true;self
    }
    pub(crate) fn build_landmark_neighbor(self,index:Arc<MapIndex>,sources:Arc<crate::tile_sources::TileSources>,coverage:&[crate::native_wires::Coverage],available:usize)->Result<PreparedTile>{
        // This nested alias prepares ordinary Source ground without a second
        // IR collector or offline facade bank. Use the same live phase checks
        // as a streaming ground donor, within the parent's remaining loan.
        let bytes = available.min(physics_budget::WorkerBudget::SourceGround.bytes());
        let budget = physics_budget::WorkerBudget::source_ground_within(bytes)
            .with_context(|| format!("landmark neighbor Source ground loan {bytes}"))?;
        self.with_worker_budget(budget)
            .build_with_source_allowance(index,Some(sources),coverage,None,false,||false,bytes)
    }
    /// Actual owned input buffers at the host's cold landmark IO boundary.
    /// The caller still owns one Source-worker permit across this await.
    pub fn landmark_input_bytes(&self)->Result<usize>{checked_bytes([std::mem::size_of::<Self>(),self.metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),self.tin.as_ref().map_or(0,Vec::capacity),self.levels.as_ref().map_or(0,Vec::capacity),self.facades.as_ref().map_or_else(|e|e.capacity(),|v|v.as_ref().map_or(0,Vec::capacity)),self.facade_index.as_ref().map_or(0,Vec::capacity),self.passages.retained_bytes(),self.shell.as_ref().map_or_else(|e|e.capacity(),|v|v.as_ref().map_or(0,|p|p.bytes)),self.relief_input_bytes(),self.signs.as_ref().map_or(0,|s|s.as_ref().map_or_else(|e|e.capacity(),|s|s.retained_bytes())),self.landmarks.as_ref().map_or(0,crate::landmarks::Inputs::held_bytes)])}
    fn relief_input_bytes(&self)->usize{self.relief_inputs.as_ref().map_or(0,|r|r.as_ref().map_or_else(String::capacity,|i|i.bytes))}
    /// Request the Source ground relief/sky view. Unrequested keeps the old path.
    pub fn with_ground_relief_request(mut self,request:crate::ground_relief::Request)->Self{self.ground_relief_request=request;self}
    /// Call after fetch_shell: its neighbour shapes are reused; otherwise the
    /// same bounded neighbour JSONs are read. A failure stays an explicit receipt.
    pub async fn fetch_ground_relief(&mut self,source:&impl AssetSource,index:&Arc<MapIndex>){
        if self.ground_relief_request!=crate::ground_relief::Request::Requested||self.relief_inputs.as_ref().is_some_and(Result::is_ok){return;}
        let shapes=!self.shell.as_ref().is_ok_and(Option::is_some);
        self.relief_inputs=Some(crate::ground_relief::Inputs::fetch(source,index,self.id,shapes).await.map_err(|e|format!("{e:#}")));
    }
    /// Loan a resident neighbor exclusively to pole and wire sampling.
    pub fn with_wire_ground(mut self, donor: Option<Box<WireGround>>) -> Self {
        self.wire_ground = donor;
        self
    }
    /// Actual Source ground/render producer without an IR Collector. Required
    /// neighboring support uses the same producer; never a readiness flag alone.
    pub fn with_source_ground(mut self)->Self{self.source_ground_requested=true;self}
    pub fn with_ground_work(mut self,profile:crate::ground_work::Profile)->Self{self.ground_work=profile;self}
    /// Render-only Source subdivision; the physical default recipe stays fixed.
    pub fn with_roof_clutter(mut self, on:bool)->Self{self.roof_clutter=on;self}
    /// Show already requested, complete atlas walls in the overhead view.
    pub fn with_overhead_windows(mut self, on: bool) -> Self {
        self.overhead_windows = on;
        self
    }
    pub fn with_ground_spacing(mut self, spacing:crate::ground_quality::Spacing)->Result<Self>{self.ground_spacing=Some(spacing.validate()?);self.source_ground_requested=true;Ok(self)}
    /// Host must hold this SAME validated recipe through worker/completion.
    /// Every cold phase below uses its ceiling before allocating.
    /// A reduced worker may return the underlying complete road and ground
    /// when the all-or-nothing visual overlay pass refuses its own work.
    /// The error receipt stays on the World. Never relax IR or support checks.
    pub fn with_optional_overlay(mut self) -> Self {
        self.optional_overlay = true;
        self
    }
    pub fn with_worker_budget(mut self, budget: physics_budget::WorkerBudget) -> Self {
        self.worker_budget = budget;
        self
    }
    fn check_worker_profile(&self) -> Result<()> {
        ensure!(self.worker_budget!=physics_budget::WorkerBudget::SourceSupport||self.support_world_only,"support recipe cannot publish a render page");
        ensure!(
            self.worker_budget == physics_budget::WorkerBudget::Maximum
                || (self.facades.as_ref().is_ok_and(Option::is_none) || self.facades.is_err())
                    && self.facade_index.is_none(),
            "plain worker cannot prepare offline facade buffers"
        );
        Ok(())
    }
    /// Same paid Source worker and full original neighbour DTOs as parking.
    /// A requested failure remains explicit and cannot certify absent signs.
    pub async fn fetch_traffic_signs(&mut self,assets:&impl AssetSource,index:&Arc<MapIndex>,sources:&crate::tile_sources::TileSources,flags:crate::sign_placement::parking::Flags,cancel:&impl Fn()->bool)->Result<()> {
        ensure!(self.signs.is_none(),"sign inputs already requested");self.signs_flags=flags;
        ensure!(sources.traffic_signs_known(),"sign Source asset status is unknown");
        if sources.traffic_sign_source().is_none(){return Ok(());}
        self.source_ground_requested=true;
        let input=async {let raw=unpack(&self.metadata)?;let used=!flags.no_signs&&!flags.no_parking_signs&&crate::parking_inputs::Receipt::prepare_metadata(index.clone(),self.id,&raw)?.inputs().sections.as_ref().is_some_and(|s|!s.is_empty());crate::traffic_signs::inputs::Inputs::fetch(assets,index,self.id,&raw,used,crate::traffic_signs::inputs::FETCH_BYTES,cancel).await}.await;
        self.signs=Some(input.map_err(|e|format!("{e:#}")));Ok(())
    }
    pub async fn fetch_shell(&mut self,source:&impl AssetSource,index:&Arc<MapIndex>,request:crate::building_shell::Request){
        self.fetch_shell_reusing(source,index,request,None).await;
    }
    pub async fn fetch_shell_reusing(&mut self,source:&impl AssetSource,index:&Arc<MapIndex>,request:crate::building_shell::Request,reuse:Option<&crate::building_shell::Reuse>){
        self.shell_requested=request==crate::building_shell::Request::Requested;
        if self.shell_requested{self.source_ground_requested=true;}
        if self.shell_requested&&!self.shell.as_ref().is_ok_and(Option::is_some){self.shell=crate::building_shell::Inputs::fetch_reusing(source,index,self.id,reuse).await.map(Some).map_err(|e|format!("{e:#}"));}

    }
    /// A request is NOT a readiness proof. Native must require its picture bank
    /// before admitting the matching scene. Off-profile callers remain unchanged.
    pub fn with_standing_request(mut self,request:crate::standing_trees::Request)->Self{self.standing_request=request;self}

    pub fn defer_land_mesh(mut self)->Self{self.defer_land=true;self}
    #[cfg(not(target_arch="wasm32"))]
    pub fn with_land_trial(mut self) -> Self {
        self.land_trial = true;
        self
    }
    pub fn with_land_use_request(mut self,request:crate::land_use::Request)->Self{self.land_use_request=request;self}

    pub fn with_static_tram_request(mut self,request:crate::static_tram::Request)->Self{self.static_tram_request=request;self}

    pub fn with_mapped_fences_request(mut self,request:crate::mapped_fences::Request)->Self{self.mapped_fences_request=request;self}

    pub async fn fetch(source: &impl AssetSource, index: &MapIndex, id: TileId) -> Result<Self> {
        Self::fetch_parts(source,index,id,None,None).await
    }
    pub async fn fetch_generated(source:&impl AssetSource,index:&MapIndex,id:TileId,generated:crate::countryside::packet::GeneratedTile)->Result<Self>{
        Self::fetch_parts(source,index,id,Some(generated.take(index,id)?),None).await
    }
    async fn fetch_parts(source:&impl AssetSource,index:&MapIndex,id:TileId,generated:Option<(Vec<u8>,Option<Vec<u8>>)>,wire:Option<&crate::native_wires::Coverage>) -> Result<Self> {
        ensure!(
            index.contains_tile(id),
            "requested tile is not in map index"
        );
        let key = format!("tiles/{}_{}", id.0, id.1);
        let (metadata,generated_heights)=if let Some((metadata,heights))=generated{(metadata,heights)}else{(source.read(&format!("{key}.json")).await.with_context(||key.clone())?,None)};
        // Metadata controls optional file presence, never a failed optional read.
        let tile = TileMetadata::decode_original(&metadata, index, id.0, id.1)?;
        let suffix = if index.gzip { ".gz" } else { "" };
        let heights = if let Some(heights)=generated_heights{heights}else{source.read(&format!("{key}.height.bin{suffix}")).await?};
        let ipr = if tile.ipr.is_some() {
            Some(source.read(&format!("{key}.ipr.bin{suffix}")).await?)
        } else {
            None
        };
        let tin = if index
            .tin
            .as_ref()
            .is_some_and(|t| t.tiles.contains(&format!("{}_{}", id.0, id.1)))
        {
            Some(source.read(&format!("{key}.tin.bin.gz")).await?)
        } else {
            None
        };
        let levels = if index
            .terrain
            .structures
            .as_ref()
            .is_some_and(|keys| keys.contains(&format!("{}_{}", id.0, id.1)))
        {
            ensure!(
                !tile.structures.is_empty(),
                "declared levels tile has no structures"
            );
            Some(
                source
                    .read(&format!("{key}.levels.bin{suffix}"))
                    .await
                    .context("required level height payload")?,
            )
        } else {
            ensure!(
                index.terrain.structures.is_none() || tile.structures.is_empty(),
                "structure tile missing from levels manifest"
            );
            None
        };
        let encoded_bytes = checked_bytes([
            metadata.len(),
            heights.len(),
            ipr.as_ref().map_or(0, Vec::len),
            tin.as_ref().map_or(0, Vec::len),
            levels.as_ref().map_or(0, Vec::len),
        ])?;
        let declared_passages:serde_json::Value=serde_json::from_slice(&crate::unpack(&metadata)?)?;
        let declared=declared_passages.get("passages").and_then(serde_json::Value::as_array).map_or(0,Vec::len);
        let passages = if let Some(home) = wire {
            // The five-file reader cannot open a sixth file. The resident
            // bank already authenticated its dependencies. Its artifact hash
            // remains part of the full digest checked before preparing wires.
            let mut state = crate::passages::State::from_fetch(Ok(None), declared);
            state.fetched_artifact = home.world().passages.fetched_artifact;
            state
        } else {
            crate::passages::State::from_fetch(crate::passages::fetch(source,index,id,&metadata).await,declared)
        };
        Ok(Self {
            wire_ground: None,
            signs:None,signs_flags:Default::default(),
            ground_spacing:Default::default(),roof_clutter:true,overhead_windows:false,
            landmarks:None,
            source_ground_requested:index.countryside.as_ref().is_some_and(|c|c.tile_bounds(id).is_some()),
            trial_digest: index.road_trial.as_ref().map(|p|p.identity()),
            preview_digest: index.bridge_preview.as_ref().map(|p|p.identity()),
            support_world_only:false, placement_queries:false, optional_overlay:false, defer_land:false,
            #[cfg(not(target_arch="wasm32"))]
            land_trial:false,
            worker_budget:physics_budget::WorkerBudget::Maximum,
            ground_work:Default::default(),
            passages,
            shell:Ok(None),shell_requested:false,ground_relief_request:Default::default(),relief_inputs:None,
            standing_request:Default::default(),land_use_request:Default::default(),mapped_fences_request:Default::default(),static_tram_request:Default::default(),
            id,
            metadata,
            heights,
            ipr,
            tin,
            levels,
            facades: Ok(None),
            facade_index: None,
            facade_staging_bytes: 0,
            encoded_bytes,
        })
    }
    /// Optional source-generated presentation cache. Only its presence causes
    /// another index read. A failed cache leaves the required coarse tile path
    /// available; hosts must bound AssetSource reads before returning a Vec.
    pub async fn fetch_facades(
        &mut self,
        cache_source: &impl AssetSource,
        data_source: &impl AssetSource,
    ) {
        // Recompute from owned required inputs, including after cancellation of
        // a previous optional fetch. encoded_bytes is a public diagnostic field.
        self.encoded_bytes = self.metadata.len()
            + self.heights.len()
            + self.ipr.as_ref().map_or(0, Vec::len)
            + self.tin.as_ref().map_or(0, Vec::len)
            + self.levels.as_ref().map_or(0, Vec::len);
        self.facade_staging_bytes = 0;
        self.facade_index = None;
        self.facades = Ok(None);
        let key = format!("tiles/{}_{}.facades.bin", self.id.0, self.id.1);
        self.facades = async {
            let Some(cache) = cache_source.read_optional(&key).await? else {
                return Ok(None);
            };
            self.encoded_bytes += cache.len();
            self.facade_staging_bytes = cache.capacity();
            ensure!(
                cache.len() <= crate::facade_route::MAX_CACHE_BYTES,
                "facade cache encoded byte budget"
            );
            let index = data_source
                .read("index.json")
                .await
                .context("facade source index")?;
            self.encoded_bytes += index.len();
            self.facade_staging_bytes += index.capacity();
            ensure!(
                index.len() <= crate::MAX_ASSET_BYTES,
                "facade index encoded byte budget"
            );
            self.facade_index = Some(index);
            Ok(Some(cache))
        }
        .await
        .map_err(|e: anyhow::Error| format!("{e:#}"));
    }
    pub(crate) fn source_digest(&self) -> [u8; 32] {
        let mut identity = [0u8; 161];
        identity[0] = u8::from(self.ipr.is_some())
            | u8::from(self.tin.is_some()) << 1
            | u8::from(self.levels.is_some()) << 2;
        for (slot, bytes) in identity[1..].as_chunks_mut::<32>().0.iter_mut().zip([
            Some(self.metadata.as_slice()),
            Some(self.heights.as_slice()),
            self.ipr.as_deref(),
            self.tin.as_deref(),
            self.levels.as_deref(),
        ]) {
            if let Some(bytes) = bytes {
                slot.copy_from_slice(&crate::asset_hash::sha256(bytes));
            }
        }
        let base=crate::asset_hash::sha256(&identity);
        let base = if let Some(trial)=self.trial_digest {
            let mut effective=[0;65];
            effective[0]=3;
            effective[1..33].copy_from_slice(&base);
            effective[33..].copy_from_slice(&trial);
            crate::asset_hash::sha256(&effective)
        } else {base};
        let base = if let Some(preview) = self.preview_digest {
            let mut effective = [0;65];
            effective[0] = 2;
            effective[1..33].copy_from_slice(&base);
            effective[33..].copy_from_slice(&preview);
            crate::asset_hash::sha256(&effective)
        } else { base };
        if let Some(artifact)=self.passages.fetched_artifact{let mut full=[0u8;65];full[0]=1;full[1..33].copy_from_slice(&base);full[33..].copy_from_slice(&artifact);crate::asset_hash::sha256(&full)}else{base}
    }
    /// A bounded optional fine job over the EXISTING immutable native World.
    /// Home/neighbor snapshots pin only source owners, never copy coarse chunks.
    pub fn prepare_wires_for_existing_world(
        &self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        home: &crate::native_wires::Coverage,
        coverage: &[crate::native_wires::Coverage],
        cancelled: impl Fn() -> bool,
    ) -> std::result::Result<Arc<crate::native_wires::Receipt>, crate::native_wires::Error> {
        self.prepare_wires_for_existing_world_with_limit(index,sources,home,coverage,cancelled,usize::MAX)
    }
    /// Same complete recipe inside an actual host-owned worker loan. Every
    /// decode, pinned owner and construction phase is checked before work.
    pub fn prepare_wires_for_existing_world_with_limit(
        &self,index:Arc<MapIndex>,sources:Option<Arc<crate::tile_sources::TileSources>>,
        home:&crate::native_wires::Coverage,coverage:&[crate::native_wires::Coverage],
        cancelled:impl Fn()->bool,limit:usize,
    )->std::result::Result<Arc<crate::native_wires::Receipt>,crate::native_wires::Error>{
        use crate::native_wires::Error;
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let world = home.world();
        let meta = &world
            .tiles
            .first()
            .ok_or(Error::Invalid("home tile"))?
            .metadata;
        if !Arc::ptr_eq(&index, &world.index)
            || self.trial_digest != index.road_trial.as_ref().map(|p|p.identity())
            || self.preview_digest != index.bridge_preview.as_ref().map(|p|p.identity())
            || self.id != home.provenance().ticket.tile
            || self.id != TileId(meta.i, meta.j)
        {
            return Err(Error::Invalid("home tile/index identity"));
        }
        let encoded = checked_bytes([
            self.metadata.capacity(),
            self.heights.capacity(),
            self.ipr.as_ref().map_or(0, Vec::capacity),
            self.tin.as_ref().map_or(0, Vec::capacity),
            self.levels.as_ref().map_or(0, Vec::capacity),
            self.facade_staging_bytes,
            self.passages.retained_bytes(),
        ])
        .map_err(|_| Error::Limit)?;
        let decoded_bound = if self.metadata.starts_with(&[0x1f, 0x8b, 8]) {
            crate::MAX_ASSET_BYTES
        } else {
            self.metadata.len()
        };
        let pins=coverage.iter().try_fold(home.temporary_bytes(),|sum,n|sum.checked_add(n.temporary_bytes())).ok_or(Error::Limit)?;
        if checked_bytes([pins, encoded, decoded_bound]).map_err(|_| Error::Limit)?>limit{return Err(Error::Limit);}
        let digest = self.source_digest();
        if digest != home.provenance().source_digest {
            return Err(Error::Invalid("home source digest"));
        }
        let raw = unpack(&self.metadata).map_err(|_| Error::Invalid("home metadata encoding"))?;
        #[derive(serde::Deserialize)]
        struct Identity {
            i: i32,
            j: i32,
            r#box: [f64; 4],
        }
        let identity: Identity =
            serde_json::from_slice(&raw).map_err(|_| Error::Invalid("home metadata"))?;
        if TileId(identity.i, identity.j) != self.id || identity.r#box != meta.r#box {
            return Err(Error::Invalid("home metadata identity"));
        }
        let staging = checked_bytes([home.temporary_bytes(), encoded, raw.capacity()])
            .map_err(|_| Error::Limit)?;
        let receipt=if limit==usize::MAX{crate::native_wires::prepare(
            Arc::clone(world),&raw,sources.as_deref(),staging,coverage,digest,cancelled,
        )}else{crate::native_wires::prepare_with_limit(
            Arc::clone(world),
            &raw,
            sources.as_deref(),
            staging,
            coverage,
            digest,
            cancelled,
            limit,
        )};receipt.map(Arc::new)
    }
    pub fn build(self, index: Arc<MapIndex>) -> Result<PreparedTile> {
        self.build_with_sources(index, None)
    }
    pub fn build_with_sources(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
    ) -> Result<PreparedTile> {
        self.build_with_sources_cancellable(index, sources, || false)
    }
    pub fn build_with_sources_cancellable(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        cancelled: impl Fn() -> bool,
    ) -> Result<PreparedTile> {
        self.build_with_sources_and_coverage(index, sources, &[], cancelled)
    }
    pub fn build_with_sources_and_coverage(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        coverage: &[crate::native_wires::Coverage],
        cancelled: impl Fn() -> bool,
    ) -> Result<PreparedTile> {
        self.build_with_sources_and_coverage_and_bins(index, sources, coverage, None, cancelled)
    }
    pub fn build_with_sources_and_coverage_and_bins(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        coverage: &[crate::native_wires::Coverage],
        catalogue: Option<Arc<crate::native_bins::Catalogue>>,
        cancelled: impl Fn() -> bool,
    ) -> Result<PreparedTile> {
        self.build_with_sources_and_coverage_and_bins_and_physics(
            index, sources, coverage, catalogue, false, cancelled,
        )
    }
    pub fn build_with_sources_and_coverage_and_bins_and_physics(
        self,
        index: Arc<MapIndex>,
        sources: Option<Arc<crate::tile_sources::TileSources>>,
        coverage: &[crate::native_wires::Coverage],
        catalogue: Option<Arc<crate::native_bins::Catalogue>>,
        capture_physics: bool,
        cancelled: impl Fn() -> bool,
    ) -> Result<PreparedTile> {
        let allowance=self.worker_budget.bytes();
        self.build_with_source_allowance(index,sources,coverage,catalogue,capture_physics,cancelled,allowance)
    }
    #[allow(clippy::too_many_arguments,reason="same Source builder with an explicitly bounded remaining parent-worker loan")]
    fn build_with_source_allowance(
        mut self,index:Arc<MapIndex>,sources:Option<Arc<crate::tile_sources::TileSources>>,
        coverage:&[crate::native_wires::Coverage],catalogue:Option<Arc<crate::native_bins::Catalogue>>,
        capture_physics:bool,cancelled:impl Fn()->bool,allowance:usize,
    )->Result<PreparedTile>{
        ensure!(!cancelled(), "tile preparation cancelled");
        let (loan, coverage_bytes) = self.donor_loan(coverage, capture_physics)?;
        #[cfg(not(target_arch="wasm32"))]
        let land_trial = self.land_trial && coverage.is_empty()
            && !self.support_world_only && self.ground_spacing.is_none()
            && self.trial_digest.is_none() && self.preview_digest.is_none();
        self.worker_budget = loan;
        let worker_bytes=self.worker_budget.bytes().min(allowance);
        self.check_worker_profile()?;
        if let physics_budget::WorkerBudget::GeneratedWithin{bytes}=self.worker_budget{physics_budget::WorkerBudget::generated_within(bytes)?;}
        if let physics_budget::WorkerBudget::SourceGroundWithin{bytes}=self.worker_budget{physics_budget::WorkerBudget::source_ground_within(bytes)?;}
        ensure!(!matches!(self.worker_budget,physics_budget::WorkerBudget::SourceGround|physics_budget::WorkerBudget::SourceSupport|physics_budget::WorkerBudget::SourceGroundWithin{..})
            || self.source_ground_requested && !capture_physics && self.ground_spacing.is_none(),
            "support worker requires ordinary Source ground without an IR Collector");
        ensure!(self.trial_digest == index.road_trial.as_ref().map(|p|p.identity()), "road trial revision changed");
        ensure!(self.preview_digest == index.bridge_preview.as_ref().map(|p|p.identity()),
            "tile fetched for another bridge preview");
        let source_digest = self.source_digest();
        let decoded_metadata = unpack(&self.metadata)?;
        let mut metadata_budget = decoded_metadata
            .len()
            .checked_mul(16)
            .context("metadata budget overflow")?;
        let sign_neighbor_bytes=self.signs.as_ref().map_or(0,|s|s.as_ref().map_or_else(|e|e.capacity(),|s|s.retained_bytes()));
        let shell_input_bytes=self.shell.as_ref().map_or_else(|e|e.capacity(),|s|s.as_ref().map_or(0,|s|s.bytes));
        let relief_input_bytes=self.relief_input_bytes();
        // Bill immutable geometry separately from decoded metadata. Ownership
        // moves into World before ground, capture and presentation phases.
        let stream=self.passages.prepared.as_ref().map_or(0,|p|p.packed_bytes());
        metadata_budget=checked_bytes([metadata_budget,coverage_bytes,self.passages.retained_bytes()-stream,shell_input_bytes,relief_input_bytes,sign_neighbor_bytes])?;
        let mut tile = TileMetadata::decode_original(&decoded_metadata, &index, self.id.0, self.id.1)?;
        let fits = if let Some(p) = &index.bridge_preview {
            let mut left = physics_budget::INPUT_BYTES.checked_sub(metadata_budget)
                .context("bridge preview metadata allowance")?;
            let fits = p.apply_metered(&index, &mut tile, None, None, &mut left)?;
            metadata_budget = physics_budget::INPUT_BYTES - left;
            fits
        } else { None };
        let hides=sources.as_deref().map(|s|s.shelter_hides(self.id).map(|v|v.collect::<Vec<_>>())).transpose()?.unwrap_or_default();
        let shelter_inputs=crate::stop_shelters::Inputs::decode(&index,self.id,&decoded_metadata,&hides,sources.as_ref().is_some_and(|s|s.shelter_porch(self.id)),crate::stop_shelters::PREPARATION_BYTES)?.source_digest(source_digest);
        if shelter_inputs.has_glass(){ensure!(sources.as_ref().is_some_and(|s|s.known()),"Source shelter requires actual effective landmark context");}
        let shelter_rows=shelter_inputs.glass_rows().collect::<Vec<_>>();
        let mut osm_excluded_rows=shelter_inputs.osm_excluded_rows().collect::<Vec<_>>();
        let furniture_sites=catalogue.as_ref().filter(|_|sources.is_some()&&(capture_physics||self.source_ground_requested||self.passages.prepared.is_some()))
            .map(|c|crate::native_bins::sites::Sites::request(c,&tile,&decoded_metadata)).transpose()?.flatten();
        let site_bytes=furniture_sites.as_ref().map_or(0,|p|p.bytes());
        let shelter_input_bytes=checked_bytes([site_bytes,shelter_inputs.bytes,shelter_rows.capacity()*4,osm_excluded_rows.capacity()*4,hides.capacity()*std::mem::size_of::<&crate::bounded::Polygon>()])?;
        metadata_budget=checked_bytes([metadata_budget,shelter_input_bytes])?;
        drop(hides);
        let source_ground_inputs=(||->Result<()>{
            if !capture_physics&&!self.source_ground_requested&&self.passages.prepared.is_none(){return Ok(());}
            // These are mandatory effective kerb inputs. serde defaults must not
            // certify a missing road/area object as a positive empty producer.
            #[derive(serde::Deserialize)]
            struct Required {
                #[serde(rename = "roads")]
                _roads: serde::de::IgnoredAny,
                #[serde(rename = "areas")]
                _areas: serde::de::IgnoredAny,
            }
            let _: Required = serde_json::from_slice(&decoded_metadata)
                .context("physics requires actual roads and areas inputs")?;
            drop(physics_budget::tin(self.tin.as_deref(),&tile,&index,self.ground_work)?);
            // Validate actual structure kind and aggregate grids before either
            // decoder or mask construction. This is not a terrain substitute.
            drop(physics_budget::levels(
                self.levels.as_deref(),
                &tile,
                &index,
            )?);
            ensure!(
                // Check the authored upper coordinates directly. Subtracting
                // the real decimal 1_0 bounds rounds 250m upward by two span
                // ULPs; one directed coordinate ULP covers that arithmetic
                // without changing the 250m physical envelope or source box.
                tile.r#box[2] <= (tile.r#box[0] + 250.).next_up()
                    && tile.r#box[3] <= (tile.r#box[1] + 250.).next_up(),
                "R1 captured tile dimensions"
            );
            Ok(())
        })().map_err(|e|format!("{e:#}"));
        if let Err(e)=&source_ground_inputs{self.passages.prepared=None;self.passages.error=Some(format!("actual Source ground inputs: {e}"));}
        if self.source_ground_requested{source_ground_inputs.as_ref().map_err(|e|anyhow::anyhow!("requested actual Source ground: {e}"))?;}
        let mut capture_limits=crate::physics_source::Limits::tile_capture(self.ground_work);
        let ordinary_vertices=capture_limits.vertices;
        if capture_limits.triangles>ordinary_vertices
            && self.passages.prepared.as_ref().is_some_and(|p|p.solid_faces()>capture_limits.vertices) {
            // Dense vaults need more than the ordinary exact-position table.
            // Retain the native triangle and probe limits. The worker charges
            // the actual table and growth overlap on every admission.
            capture_limits.vertices=capture_limits.triangles;
            capture_limits.bytes=2*crate::physics_source::TILE_CAPTURE_BYTES;
        }
        let mut capture = (|| -> Result<_> {
            if !capture_physics{return Ok(None);}
            source_ground_inputs.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?;
            Ok(Some(
                crate::physics_source::Collector::new(
                    index.clone(),
                    self.id,
                    source_digest,
                    tile.r#box,
                    capture_limits,
                )?
                .with_capture_profile(self.ground_work)?
                .with_cancellation(&cancelled)
                .with_indexed_vertices()?,
            ))
        })()
        .map_err(|e| format!("{e:#}"));
        let parking = tile
            .prepare_parking_inputs(Arc::clone(&index), &decoded_metadata)
            .map_err(|e| format!("{e:#}"));
        let parking_bytes = parking.as_ref().map_or_else(
            |e| e.capacity(),
            crate::parking_inputs::Receipt::retained_bytes,
        );
        let fields = (|| -> Result<_> {
            let source = sources
                .as_ref()
                .context("effective source context is not ready")?;
            let mut sound_tile = crate::sound_surface::SoundTile::decode(&decoded_metadata)?;
            let available=physics_budget::INPUT_BYTES.checked_sub(metadata_budget).context("effective patches remaining input category")?;
            let patches=crate::sound_surface::effective_areas::Receipt::apply(&mut sound_tile,&mut tile,&index,&decoded_metadata,available,source)?;
            Ok((source, sound_tile, patches))
        })()
        .map_err(|e| format!("{e:#}"));
        if sources.as_ref().is_some_and(|s|s.requires_memorial(self.id)){
            fields.as_ref().map_err(|e|anyhow::anyhow!("required effective memorial source: {e}"))?;
        }
        let (mut sound, mut carriageway, effective_patches) = match fields {
            Ok((source, tile, patches)) => {
                // Source carriageways combine the three road surfaces,
                // parking and tram beds after effective area preparation.
                // Prepare independently of foot/passage success on the same
                // bounded worker input, without a second metadata parse.
                let groups = [
                    tile.roads.get("road"),
                    tile.roads.get("sett"),
                    tile.roads.get("dirt"),
                    tile.areas.get("parking"),
                    tile.roads.get("trambed"),
                ];
                let road = crate::carriageway::Mask::prepare_cancellable(
                    tile.r#box,
                    groups.into_iter().flatten().flat_map(|p| p.iter()),
                    &cancelled,
                )
                .map_err(|e| format!("{e}"));
                ensure!(!cancelled(), "carriageway preparation cancelled");
                (
                    source
                        .prepare_sound(self.id, tile)
                        .map_err(|e| format!("{e:#}")),
                    road,
                    Ok(patches),
                )
            }
            Err(error) => (Err(error.clone()), Err(error.clone()), Err(error)),
        };
        metadata_budget=checked_bytes([metadata_budget,effective_patches.as_ref().map_or_else(|e|e.capacity(),|p|p.added_bytes)])?;
        let mut sound_bytes = sound.as_ref().map_or_else(
            |e| e.capacity(),
            crate::sound_surface::PreparedTile::retained_bytes,
        );
        if let Some(p) = &index.bridge_preview {
            let extra = p.street_bytes(&index,&tile.drive,&tile.walk)?;
            ensure!(checked_bytes([metadata_budget,extra])? <= physics_budget::INPUT_BYTES,
                "bridge graph copy staging limit");
        }
        let navigation = crate::navigation::Input::prepare(&tile).map_err(|e| format!("{e:#}"));
        let navigation_bytes = navigation
            .as_ref()
            .map_or_else(|e| e.capacity(), crate::navigation::Input::retained_bytes);
        let grid = {
            let mut height = unpack(&self.heights)?;
            if let Some(p) = &index.bridge_preview {
                p.patch_grid(&index, &tile, Some(&mut height), None)?;
            }
            HeightGrid::decode(&height, &index.terrain, index.reference())?
        };
        let source_capture = matches!(&capture, Ok(Some(_)));
        let source_render=source_capture||self.source_ground_requested||self.passages.prepared.is_some();
        let captured_input = if source_render {
            checked_bytes([
                stream,metadata_budget,decoded_metadata.capacity(),navigation_bytes,parking_bytes,sound_bytes,
                index.retained_bytes()?,
                carriageway.as_ref().map_or_else(|e|e.capacity(),crate::carriageway::Mask::retained_bytes),
                self.metadata.capacity(),self.heights.capacity(),
                self.ipr.as_ref().map_or(0,Vec::capacity),self.tin.as_ref().map_or(0,Vec::capacity),
                self.levels.as_ref().map_or(0,Vec::capacity),
                grid.heights.capacity()*8,grid.labels.as_ref().map_or(0,Vec::capacity),
                capture.as_ref().ok().and_then(Option::as_ref).map_or(0,|c|c.observed_stats().retained_bytes),
                self.landmarks.as_ref().map_or(0,crate::landmarks::Inputs::held_bytes),
                64*1024,
            ])?
        }else{0};
        // Passage support and multi-tile landmarks can retain three or more
        // actual donor Worlds together. Keep those owners pinned. Release the
        // GLBs before TIN allocation, billing all model Arcs to the worker.
        let captured_input = if source_render && !coverage.is_empty()
            && self.passages.prepared.is_some() && tile.ipr.is_some()
            && let Some(inputs) = self.landmarks.as_mut()
        {
            let other = captured_input.checked_sub(inputs.held_bytes())
                .context("landmark predecode input ownership")?;
            let remaining = worker_bytes.checked_sub(checked_bytes([other, self.facade_staging_bytes])?)
                .context("landmark predecode worker credit")?;
            inputs.decode_before_terrain(&index, sources.as_deref().context("landmark source")?,
                self.id, remaining, &cancelled)?;
            checked_bytes([other, inputs.held_bytes()])?
        } else { captured_input };
        let mut tin = if source_render {
            physics_budget::tin(self.tin.as_deref(),&tile,&index,self.ground_work)?
                .map(|raw| {
                    let peak=checked_bytes([captured_input,raw.capacity(),physics_budget::TIN_BUILD_BYTES,self.facade_staging_bytes])?;
                    ensure!(peak<=worker_bytes,"R1 actual TIN build phase budget");
                    #[cfg(test)]
                    eprintln!("R1 TIN build phase={peak}/{} raw={} includes encoded facade={}",worker_bytes,raw.capacity(),self.facade_staging_bytes);
                    let file=crate::tin::File::decode(&raw,tile.r#box)?;
                    if self.ground_work==crate::ground_work::Profile::Shared{file.build_captured(&cancelled)}else{file.build_captured_with_profile(&cancelled,self.ground_work)}
                }).transpose()?
        } else {
            self.tin.as_ref().map(|bytes|crate::tin::File::decode(&unpack(bytes)?,tile.r#box)?.build()).transpose()?
        };
        let mut captured_levels = if source_render {
            physics_budget::levels(self.levels.as_deref(), &tile, &index)?
        } else {
            None
        };
        let mut ramp_bytes=0;
        let mut grids = self
            .levels
            .as_ref()
            .map(|bytes| {
                let mut ordinary = if source_render {
                    None
                } else {
                    Some(unpack(bytes)?)
                };
                let decoded = captured_levels
                    .as_deref_mut()
                    .or(ordinary.as_deref_mut())
                    .context("required level bytes missing")?;
                if let Some(p) = &index.bridge_preview {
                    p.patch_grid(&index, &tile, None, Some(decoded))?;
                }
                crate::levels::decode(
                    decoded,
                    &index.terrain,
                    tile.structures.len(),
                    index.reference(),
                    [tile.r#box[0], tile.r#box[1]],
                )
            })
            .transpose()?
            .unwrap_or_default();
        drop(captured_levels);
        if let Some(tin)=&mut tin && let Some(data)=crate::terrain_fit::Survey::decode(&decoded_metadata)?{
            ramp_bytes=data.apply(tin,&mut tile,&mut grids)?;
        }
        let walk=crate::bridge_walk::deck_for_tile(&tile).map_err(|e|anyhow::anyhow!("deck landing: {e:?}"))?;
        let levels=grids.into_iter()
                .zip(&mut tile.structures)
                .map(|(grid, s)| {
                    if let Some(ramp)=walk.as_ref().and_then(|fit|fit.deck_ramp(s.level,&grid,index.reference())).or_else(||crate::path_bridges::motol(&tile.path_bridges,s.level)){
                        let before=s.ramps.capacity();
                        s.ramps.try_reserve_exact(1)?;
                        ramp_bytes=checked_bytes([ramp_bytes,(s.ramps.capacity()-before)*std::mem::size_of::<crate::levels::Ramp>(),ramp.pts.capacity()*24])?;
                        s.ramps.push(ramp);
                    }
                    crate::levels::Level::new(grid, s, tile.r#box)
                })
                .collect::<Result<Vec<_>>>()?;
        let captured_input=checked_bytes([captured_input,ramp_bytes])?;
        if source_render {
            let model_pins=self.landmarks.as_ref().map_or(0,crate::landmarks::Inputs::retained_model_bytes);
            let input=checked_bytes([captured_input.checked_sub(model_pins).context("landmark decoded model input ownership")?,tin.as_ref().map_or(0,crate::tin::Tin::retained_bytes),
                levels.iter().map(crate::levels::Level::retained_bytes).sum()])?;
            let table_extra=if matches!(capture,Ok(Some(_))) {
                crate::physics_source::vertex_index::Index::bytes(capture_limits.vertices)?
                    -crate::physics_source::vertex_index::Index::bytes(ordinary_vertices)?
            }else{0};
            ensure!(input<=checked_bytes([physics_budget::INPUT_BYTES,stream,table_extra])?,
                "R1 retained terrain/level input category {:?}: {input}/{} (coverage {coverage_bytes}, passages {})",
                self.id,physics_budget::INPUT_BYTES,self.passages.retained_bytes());
            ensure!(input.checked_add(model_pins).is_some_and(|n|n<=worker_bytes),"R1 actual terrain/decoded model worker overlap");
            #[cfg(test)]
            eprintln!("R1 retained input category={input}/{} includes encoded facade={}",
                physics_budget::INPUT_BYTES,self.facade_staging_bytes);
        }
        // The world builder keeps survey buildings separate from earth cuts.
        // Terrain is built there from the retained TIN/lattice, before any bore.
        let mut mesh = Mesh::default();
        let terrain_triangles = 0;
        let mut building_triangles = 0;
        let mut roofs = crate::roof_surface::RoofSurface::default();
        let mut facades = None;
        let mut facade_chunks = Vec::new();
        let mut facade_error = self.facades.as_ref().err().cloned();
        let mut captured_ipr = None;
        let mut original_ipr_digest=None;
        let mut landmarks=crate::landmarks::Outcome::default();
        if let Some(counts) = &tile.ipr {
            let mut bytes = unpack(self.ipr.as_ref().context("missing required IPR bytes")?)?;
            if let Some(input)=self.landmarks.take(){
                let held=input.held_bytes();
                let live=checked_bytes([captured_input,tin.as_ref().map_or(0,crate::tin::Tin::retained_bytes),levels.iter().map(crate::levels::Level::retained_bytes).sum()])?.checked_sub(held).context("landmark input phase ownership")?;
                landmarks=input.prepare(&index,sources.as_ref().context("landmark actual manifest context")?,&tile,&bytes,&decoded_metadata,live,worker_bytes,coverage);
            }
            if !tile.canopies.is_empty() {
                let mut kept = landmarks.parents();
                kept.sort_unstable();
                let raised = crate::fuel_canopies::raise(&mut bytes, [tile.r#box[0], tile.r#box[1]], &tile.canopies, &kept);
                self.passages.leave_out(&raised, &tile.canopies);
            }
            self.passages.close_metro_doors(&bytes)?;
            original_ipr_digest=Some(crate::asset_hash::sha256(&bytes));
            let mut ipr = Mesh::ipr(&bytes, [tile.r#box[0], tile.r#box[1]], counts)?;
            roofs = crate::roof_surface::RoofSurface::ipr_filtered(&ipr, &bytes,&landmarks.parents())?;
            building_triangles = ipr.vertices.len() / 3;
            if capture_physics || self.shell_requested || self.signs.is_some() || self.passages.prepared.is_some() || landmarks.attempted {
                // Keep the genuine raw IPR and coarse render input until ALL
                // source capture/clip scratch is gone. No facade copies yet.
                captured_ipr = Some(Arc::new(bytes));
            } else if let Ok(Some(cache)) = &self.facades {
                let result = (|| -> Result<_> {
                    let mut prepared = crate::facade_route::prepare(cache, &index, &tile, &bytes)?;
                    prepared.exclude_landmark_parents(&landmarks);
                    prepared.check_input(
                        "index.json",
                        self.facade_index
                            .as_ref()
                            .context("facade source index missing")?,
                    )?;
                    let key = format!("tiles/{}_{}", self.id.0, self.id.1);
                    let suffix = if index.gzip { ".gz" } else { "" };
                    prepared.check_input(&format!("{key}.json"), &self.metadata)?;
                    prepared.check_input(&format!("{key}.height.bin{suffix}"), &self.heights)?;
                    prepared.check_input(
                        &format!("{key}.ipr.bin{suffix}"),
                        self.ipr.as_ref().context("facade IPR input missing")?,
                    )?;
                    if index.tin.as_ref().is_some_and(|tin| {
                        tin.tiles.contains(&format!("{}_{}", self.id.0, self.id.1))
                    }) {
                        prepared.check_input(
                            &format!("{key}.tin.bin.gz"),
                            self.tin.as_ref().context("facade TIN input missing")?,
                        )?;
                    }
                    // apply is transactional and accepts only this pristine IPR.
                    let chunks = prepared.apply_families(&mut ipr)?;
                    Ok((Arc::new(prepared), chunks))
                })();
                match result {
                    Ok((owner, chunks)) => {
                        facades = Some(owner);
                        facade_chunks = chunks;
                    }
                    Err(error) => facade_error = Some(format!("{error:#}")),
                }
            }
            mesh.append(ipr);
        } else if matches!(&self.facades, Ok(Some(_))) {
            facade_error = Some("facade cache supplied for a tile without IPR".into());
        }
        if tile.ipr.is_none() && !tile.canopies.is_empty() {
            self.passages.leave_out(&Default::default(), &tile.canopies);
        }
        if let Some(input)=self.landmarks.take(){
            let live=checked_bytes([captured_input,tin.as_ref().map_or(0,crate::tin::Tin::retained_bytes),levels.iter().map(crate::levels::Level::retained_bytes).sum()])?.checked_sub(input.held_bytes()).context("landmark site input ownership")?;
            landmarks=input.prepare(&index,sources.as_ref().context("landmark manifest")?,&tile,&[],&decoded_metadata,live,worker_bytes,coverage);
            building_triangles+=landmarks.replacements.iter().map(|r|r.model.triangles.len()).sum::<usize>();
        }
        // Replacement has authenticated every atlas. Support never uploads
        // images. Keep geometry, the original JPEGs and model identity, but
        // release decoded pixels before the terrain and shell allocations.
        // Never mutate or clone a donor's shared model. A later draw must
        // pass normal atlas readiness through a fresh full preparation.
        if self.support_world_only {
            for replacement in &mut landmarks.replacements {
                if let Some(owner) = Arc::get_mut(replacement)
                    && let Some(model) = Arc::get_mut(&mut owner.model)
                {
                    for texture in &mut model.textures {
                        texture.rgb8 = None;
                    }
                }
            }
        }
        // Only the nested alias needed the prior home as a height provider.
        // Validate that precise reciprocal pair before returning to the
        // adjacent-only inputs of the new home. Keep the full donor loan.
        let (coverage, reverse_pin_bytes) = match coverage.split_last() {
            Some((prior, adjacent)) if prior.provenance().ticket.tile == self.id => {
                let reverse = landmarks.replacements.iter().flat_map(|r| &r.neighbors).any(|grid| {
                    adjacent.iter().any(|pin| {
                        grid.ticket == pin.provenance().ticket
                            && grid.prepared_owner(pin.world())
                            && pin.world().passages.prepared.is_some()
                            && pin.world().passages.required_ground_neighbors().contains(&self.id)
                    })
                });
                ensure!(reverse && prior.provenance().source_digest == source_digest
                    && Arc::ptr_eq(&prior.world().index, &index) && prior.world().source_ground,
                    "unauthenticated reciprocal landmark home {:?} reverse={reverse} digest={} index={} source={} refusal={:?}",
                    self.id,prior.provenance().source_digest==source_digest,
                    Arc::ptr_eq(&prior.world().index,&index),prior.world().source_ground,landmarks.errors.first());
                (adjacent, prior.temporary_bytes())
            }
            _ => (coverage, 0),
        };
        let planting = landmarks.garden_plan(&index, sources.as_deref(), &tile)?;
        let gardens = planting.landscape(&mut tile)?;
        metadata_budget = checked_bytes([metadata_budget, gardens, planting.retained_bytes()])?;
        let court=courtyard::replace(&mut tile,&landmarks,&decoded_metadata,&mut osm_excluded_rows,&mut metadata_budget)?;
        if court || gardens>0 {
            let source=sources.as_ref().context("landmark garden map owner")?;
            drop(sound);
            sound=courtyard::foot(&tile,&decoded_metadata)
                .and_then(|input|source.prepare_sound(self.id,input))
                .map_err(|e|format!("{e:#}"));
            sound_bytes=sound.as_ref().map_or_else(|e|e.capacity(),crate::sound_surface::PreparedTile::retained_bytes);
        }
        if court {
            drop(carriageway);
            let groups=[tile.roads.get("road"),tile.roads.get("sett"),tile.roads.get("dirt"),
                tile.areas.get("parking"),tile.roads.get("trambed")];
            carriageway=crate::carriageway::Mask::prepare_cancellable(tile.r#box,
                groups.into_iter().flatten().flat_map(|p|p.iter()),&cancelled).map_err(|e|format!("{e}"));
            ensure!(!cancelled(),"courtyard carriageway preparation cancelled");
        }
        let tile = Tile {
            metadata: tile,
            grid,
        };
        let pavement_external=crate::pavement_laying::sum_bytes([
            landmarks.retained_bytes(),
            metadata_budget,navigation_bytes,parking_bytes,sound_bytes,
            self.metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),
            self.levels.as_ref().map_or(0,Vec::capacity),self.tin.as_ref().map_or(0,Vec::capacity),
            self.facade_staging_bytes,
            facades.as_ref().map_or(0,|f|f.retained_bytes()+std::mem::size_of_val(f)),
            facade_chunks.capacity()*std::mem::size_of::<crate::facade_route::FacadeChunk>(),
            facade_chunks.iter().map(|f|f.retained_bytes()).sum(),64*1024,
        ]);
        let pavement_budget=pavement_external.and_then(|external_bytes|{let phase_base=if source_render{crate::pavement_laying::sum_bytes([self.worker_budget.source_phase_bytes(),self.facade_staging_bytes,coverage_bytes])?}else{external_bytes};Ok(crate::pavement_laying::PreparationBudget{actual_phases:self.worker_budget.actual_phases(),external_bytes,phase_base,phase_limit:worker_bytes,ground_work:self.ground_work})});
        let has_passages=self.passages.prepared.is_some();
        let survey = if let Some(trial)=&index.road_trial {
            let left=physics_budget::INPUT_BYTES.checked_sub(metadata_budget).context("road survey input allowance")?;
            trial.append(&index,self.id,fits.as_ref(),left,&cancelled)?
        } else {fits.map(|p| {
            let left = physics_budget::INPUT_BYTES.checked_sub(metadata_budget)
                .context("bridge survey input allowance")?;
            p.to_tile_owned(left)
        }).transpose()?};
        let survey=crate::road_surfaces::Prepared::prefix(landmarks.site_grades(&index,sources.as_deref(),&tile.metadata)?,survey,index.reference(),physics_budget::INPUT_BYTES.saturating_sub(metadata_budget))?;
        let surfaces = crate::bounded::TileSurfaces {
            survey,
            source_metadata_digest:crate::asset_hash::sha256(&decoded_metadata),original_ipr_digest,source_shelters_expected:shelter_inputs.has_glass()||shelter_inputs.opaque_count()>0,
            ground_spacing:self.ground_spacing,
            placement_queries:self.placement_queries,
            section_fences:self.mapped_fences_request==crate::mapped_fences::Request::Requested,
            render_ground_witness:self.static_tram_request==crate::static_tram::Request::Requested,
            roof_clutter:Some(self.roof_clutter),
            marking_sources:sources.clone(),
            land_use_request:self.land_use_request,
            landmarks,
            shelter_rows,osm_excluded_rows,furniture_sites,
            pavement_budget:Some(pavement_budget),
            ipr_source:captured_ipr.clone(),
            passages:std::mem::take(&mut self.passages),
            tin,
            levels,
            roofs: Some(roofs),
        };
        let mut shell_start=None;
        let (mut world, ipr_span, render_parts) = if let Ok(Some(c)) = &mut capture {
            let (world, span, parts) = World::streamed_tile_with_capture(
                index,
                tile,
                mesh,
                building_triangles,
                surfaces,
                c,
                coverage,
            )
            .with_context(|| format!("R1 World source capture at {:?}", c.observed_stats()))?;
            (world, Some(span), Some(parts))
        } else if has_passages||self.source_ground_requested {
            let(w,start,parts)=World::streamed_tile_with_source_ground(index,tile,mesh,building_triangles,surfaces,&cancelled,coverage,self.support_world_only)?;
            shell_start=Some(start);(w,None,Some(parts))
        } else if self.shell_requested {
            let(w,start)=World::streamed_tile_with_shell_span(index,tile,mesh,building_triangles,surfaces)?;
            shell_start=Some(start);(w,None,None)
        } else {
            (
                World::streamed_tile_with_surfaces(
                    index,
                    tile,
                    mesh,
                    terrain_triangles,
                    building_triangles,
                    surfaces,
                )?,
                None,
                None,
            )
        };
        world.install_carriageway(carriageway);
        let landmark_start=if !world.landmarks.is_empty()&&world.tiles[0].metadata.ipr.is_some(){Some(if let Some(span)=ipr_span{span.shell_start(&world.mesh)?}else{shell_start.context("landmark original IPR append location")?})}else{None};
        let passage_start=if world.passages.prepared.is_some()&&world.tiles[0].metadata.ipr.is_none(){Some(0)}else if world.passages.prepared.is_some(){if let Some(span)=ipr_span{Some(span.shell_start(&world.mesh)?)}else{shell_start}}else{None};
        // Authenticate the ordinary append before any fine policy mutation.
        // R1 already supplies the same captured-source render span.
        let shell_span=if (self.shell_requested||has_passages)&&world.tiles[0].metadata.ipr.is_some(){
            if let Some(span)=ipr_span{Some(span)}else{Some(crate::bounded::IprSpan::shell_from(&world.mesh,shell_start.context("shell span absent")?,captured_ipr.as_deref().context("shell actual IPR absent")?,&world.tiles[0].metadata)?)}
        }else{None};
        if capture_physics || self.shell_requested || has_passages {
            if let (Ok(Some(_)), Some(ipr)) =
                (&self.facades, captured_ipr.as_deref())
            {
                let span=ipr_span.or(shell_span).context("facade authenticated span missing")?;
                let result = self.apply_captured_facades(
                    &mut world,
                    span,
                    ipr,
                    captured_ipr.as_ref().map_or(0, |b|b.capacity()),
                    metadata_budget
                        + navigation_bytes
                        + parking_bytes
                        + sound_bytes
                        + render_parts
                            .as_ref()
                            .map_or(0, |parts| parts.retained_bytes()),
                    &cancelled,
                );
                match result {
                    Ok((owner, chunks)) => {
                        facades = Some(owner);
                        facade_chunks = chunks;
                    }
                    Err(error) => facade_error = Some(format!("{error:#}")),
                }
            }
            // These allocations are REALLY gone before partition/receipts.
            // Default path accounting intentionally stays unchanged.
            self.facades = Ok(None);
            self.facade_index = None;
            self.facade_staging_bytes = 0;
        }
        if self.worker_budget.actual_phases(){
            use crate::bounded::paved::Error as OverlayError;
            let omitted = self.optional_overlay && !cancelled()
                && world.paved.as_ref().is_some_and(|p| matches!(p.error,
                    Some(OverlayError::Limit | OverlayError::Preparation)));
            ensure!(omitted || world.paved.as_ref().is_none_or(|p|
                p.error.is_none() && p.path_laying.is_none_or(|r| r.error.is_none())
                && p.road_laying.is_none_or(|r| r.error.is_none())
                && p.square_laying.is_none_or(|r| r.error.is_none())),
                "bounded Generated worker cannot publish incomplete paved content: {:?}", world.paved);
            ensure!(world.pavement.is_none_or(|p|p.error.is_none()),"bounded Generated worker cannot publish incomplete pavement content");
        }
        // Source ground relief + sky view, in this same paid worker, after the
        // World's TIN/lattice and before the shell, whose walls then reuse the
        // identical sky field (same World, same neighbour shapes).
        // These inputs remain live through shelter installation, passage
        // paint and sign-wall extraction. metadata_budget already pays
        // for the sign neighbours. The IPR shell bound pays raw.len().
        let backing = checked_bytes([
            navigation_bytes, parking_bytes, sound_bytes,
            render_parts.as_ref().map_or(0,|p|p.retained_bytes()),
            capture.as_ref().ok().and_then(Option::as_ref).map_or(0,|c|c.observed_stats().retained_bytes),
            self.metadata.capacity(), decoded_metadata.capacity(), self.heights.capacity(),
            self.ipr.as_ref().map_or(0,Vec::capacity), self.tin.as_ref().map_or(0,Vec::capacity),
            self.levels.as_ref().map_or(0,Vec::capacity),
            facades.as_ref().map_or(0,|f|f.retained_bytes()), 64*1024,
        ])?;
        let captured_bytes = captured_ipr.as_ref().map_or(0, |b|b.capacity()
            + std::mem::size_of::<Vec<u8>>() + 2*std::mem::size_of::<usize>());
        let phase_bytes = |world:&crate::bounded::World, metadata:usize,
                           chunks:&Vec<crate::facade_route::FacadeChunk>, extra:usize| {
            checked_bytes([backing,world.retained_bytes()?,metadata,captured_bytes,
                chunks.capacity()*std::mem::size_of::<crate::facade_route::FacadeChunk>(),
                chunks.iter().map(|c|c.retained_bytes()).sum(), extra])
        };
        let mut relief_field=None;
        let mut ground_relief=(||->Result<Option<Arc<crate::ground_relief::Prepared>>>{
            if self.ground_relief_request!=crate::ground_relief::Request::Requested{return Ok(None);}
            let inputs=match &self.relief_inputs {Some(Ok(i))=>i,Some(Err(e))=>anyhow::bail!("ground relief inputs: {e}"),None=>anyhow::bail!("ground relief requested without fetched inputs")};
            ensure!(inputs.tile()==self.id,"ground relief inputs belong to another tile");
            let shell_input=self.shell.as_ref().ok().and_then(Option::as_ref);
            let (shapes,shapes_digest,shared)=match (shell_input,&inputs.shapes) {
                (Some(input),_)=>(&input.shapes[..],input.shapes_digest,true),
                (None,Some((shapes,digest)))=>(&shapes[..],*digest,false),
                (None,None)=>anyhow::bail!("ground relief shadowers absent (shell input dropped after fetch)"),
            };
            // The tile's own lattice bytes (n² u16 + optional n² labels): their
            // whole decode capacity is charged here, before it is allocated.
            let n=world.tiles[0].grid.n;
            let heights_bound=n.checked_mul(n).and_then(|s|s.checked_mul(3)).context("ground relief lattice bound")?;
            let live=phase_bytes(&world,metadata_budget,&facade_chunks,heights_bound+1)?;
            let available=worker_bytes.checked_sub(live).context("ground relief same actual worker envelope")?;
            let mut heights=physics_budget::decoded(&self.heights,heights_bound).context("ground relief own lattice decode")?;
            if let Some(p) = &world.index.bridge_preview {
                p.patch_grid(&world.index, &world.tiles[0].metadata, Some(&mut heights), None)?;
            }
            ensure!(heights.capacity()<=heights_bound+1,"ground relief lattice decode exceeded its charge");
            // Source relief reads the pre-bridge grid only for local slopes.
            // Labels, neighbouring hm and all physical surfaces stay on the main grid.
            let slope_grid = inputs.bare.as_deref().unwrap_or(&heights);
            let (prepared,field)=crate::ground_relief::prepare(&world,slope_grid,&inputs.around,shapes,shapes_digest,source_digest,available,&cancelled)?;
            if shared{relief_field=Some(field);}
            Ok(Some(Arc::new(prepared)))
        })().map_err(|e|format!("{e:#}"));
        if self.ground_relief_request==crate::ground_relief::Request::Requested{ensure!(!cancelled(),"tile preparation cancelled");}
        // The retained receipt rides the metadata charge every later phase's
        // live sum and the final residency include; its inputs are gone below.
        let relief_bytes=ground_relief.as_ref().map_or_else(String::capacity,|p|p.as_ref().map_or(0,|p|p.retained_bytes()+2*std::mem::size_of::<usize>()));
        metadata_budget=checked_bytes([metadata_budget,relief_bytes])?;
        let sky_bytes=relief_field.as_ref().map_or(0,crate::sky_view::Field::retained_bytes);
        let shell=(||->Result<Option<Box<crate::building_shell::Receipt>>>{
            if !self.shell_requested{return Ok(None);}
            let Some(input)=self.shell.as_ref().map_err(|e|anyhow::anyhow!("{e}"))? else{anyhow::bail!("shell requested input unavailable")};
            let mut receipt:Option<crate::building_shell::Receipt>=None;
            if world.tiles[0].metadata.ipr.is_some(){
                let raw=captured_ipr.as_deref().context("shell actual IPR absent")?;
                let start=shell_span.context("shell authenticated span absent")?.shell_start(&world.mesh)?;
                let mut excluded=facades.as_ref().map_or_else(Vec::new,|f|f.replacement_parents().collect::<Vec<_>>());if let Some(p)=&world.passages.prepared{excluded.extend(p.edits.iter().map(|e|e.parent));}excluded.extend(world.landmarks.parents());excluded.sort_unstable();excluded.dedup();
                let live=phase_bytes(&world,metadata_budget,&facade_chunks,sky_bytes + excluded.capacity()*std::mem::size_of::<u32>())?.checked_sub(raw.len()).context("IPR shell source backing")?;
                // The IPR preparation bound includes both raw.len() and
                // input.bytes. The support worker already prepaid the latter
                // in metadata_budget. Other phases still retain the full pin.
                let live = if self.support_world_only {
                    live.checked_sub(input.bytes).context("support Shell input backing")?
                } else { live };
                let bound = crate::building_shell::preparation_bound(input,raw)?;
                ensure!(live.checked_add(bound).is_some_and(|n| n <= worker_bytes),
                    "shell same actual worker envelope: live {live}, preparation {bound}, limit {worker_bytes}, models {}, input {}", world.landmarks.retained_bytes(), input.bytes);
                let mut prepared=crate::building_shell::prepare_limited_with_sky_cancelled(&world,input,raw,&excluded,worker_bytes-live,relief_field.as_ref(),self.support_world_only,&cancelled)?;prepared.stats.worker_phase_bound=live+prepared.stats.preparation_bound;
                facade_chunks.try_reserve_exact(prepared.chunks.len()+prepared.roof_chunks.len()+prepared.surface_chunks.len())?;
                let (ready, mut chunks) = prepared.install(&mut world.mesh, start, self.overhead_windows)?;
                facade_chunks.append(&mut chunks);receipt=Some(ready);
            }
            let source=world.osm_buildings.as_ref().context("requested Source OSM producer absent")?.clone();
            if source.stats.triangles==0&&receipt.is_some(){return Ok(receipt.map(Box::new));}
            let start=source.render_start(&world)?;
            let chunk_offset=facade_chunks.iter().filter(|c|matches!(c.family,crate::facade_route::FacadeFamily::Shell|crate::facade_route::FacadeFamily::OsmBuilding)).count();
            let live=phase_bytes(&world,metadata_budget,&facade_chunks,checked_bytes([sky_bytes,receipt.as_ref().map_or(0,crate::building_shell::Receipt::retained_context_bytes)])?)?;
            let mut prepared=crate::building_shell::prepare_osm(&world,input,&source,worker_bytes.checked_sub(live).context("OSM Shell same remaining worker")?,relief_field.as_ref())?;
            prepared.stats.worker_phase_bound=live+prepared.stats.preparation_bound;
            facade_chunks.try_reserve_exact(prepared.chunks.len())?;
            let (other, mut chunks) = prepared.install(&mut world.mesh, start, self.overhead_windows)?;
            facade_chunks.append(&mut chunks);
            let live=phase_bytes(&world,metadata_budget,&facade_chunks,checked_bytes([sky_bytes,receipt.as_ref().map_or(0,crate::building_shell::Receipt::retained_context_bytes),other.retained_context_bytes()])?)?;
            let receipt=if let Some(first)=receipt{first.join(other,&world.index,world.tiles[0].metadata.ipr.as_ref().map_or(0,|p|p.triangles),chunk_offset,worker_bytes.checked_sub(live).context("OSM Shell join worker")?)?}else{other};
            Ok(Some(Box::new(receipt)))
        })().map_err(|e|format!("{e:#}"));
        let shell_context_bytes=shell.as_ref().map_or_else(|e|e.capacity(),|s|s.as_deref().map_or(0,crate::building_shell::Receipt::retained_context_bytes));
        if shelter_inputs.has_glass()||shelter_inputs.opaque_count()>0 {
            let live=phase_bytes(&world,metadata_budget,&facade_chunks,checked_bytes([sky_bytes,shell_context_bytes])?)?;
            let budget=worker_bytes.checked_sub(live).context("shelter same actual worker envelope")?.min(crate::stop_shelters::PREPARATION_BYTES);
            let sky=self.shell.as_ref().ok().and_then(Option::as_ref);
            let runtime=sources.as_ref().context("Source shelter map runtime context")?.shelter_runtime();
            let mut prepared=shelter_inputs.prepare_with_field(&world,(sky,relief_field.as_ref()),self.shell_requested,catalogue.is_some(),runtime,budget,&cancelled)?;
            facade_chunks.try_reserve_exact(prepared.chunks.len())?;
            facade_chunks.extend(std::mem::take(&mut prepared.chunks).into_iter().map(|geometry|crate::facade_route::FacadeChunk{family:crate::facade_route::FacadeFamily::Shelter,geometry}));
            world.shelters=Some(Box::new(prepared));
        }else{drop(shelter_inputs);}
        // The lean decode and pre-raster row list no longer exist. Retained
        // panes/cells/roof/query state is now charged by World, and picture
        // arrays by the ordinary typed chunks. Do not retain scratch credit.
        metadata_budget=metadata_budget.checked_sub(shelter_input_bytes).context("shelter decoded input charge")?;
        self.shell=Ok(None);
        // The temporary nine-tile footprints/map rays have actually dropped.
        // The retained close Source/walls are independently charged below.
        // Preserve the full input overlap during preparation, not residency.
        metadata_budget=metadata_budget.checked_sub(shell_input_bytes).context("dropped shell input accounting")?;
        drop(relief_field);self.relief_inputs=None;
        metadata_budget=metadata_budget.checked_sub(relief_input_bytes).context("dropped ground relief shadower accounting")?;
        if let Some(p)=world.passages.prepared.clone(){
            let live=phase_bytes(&world,metadata_budget,&facade_chunks,shell_context_bytes)?;
            ensure!(checked_bytes([live,p.render_preparation_bound(&world.mesh)?])?<=worker_bytes,"passage same actual worker envelope");
            p.apply_render(&mut world.mesh,passage_start.context("passage original IPR append location")?,shell.as_ref().ok().and_then(|s|s.as_deref())).context("Source passage coherent visual publication")?;
        }
        if let Some(p)=world.passages.prepared.as_mut().and_then(Arc::get_mut){p.release_stream();}
        let sign_walls=if self.signs.is_some(){
            let live=phase_bytes(&world,metadata_budget,&facade_chunks,shell_context_bytes)?;
            Some(crate::traffic_signs::walls::Input::prepare(&world,captured_ipr.as_ref().map(|b|b.as_slice()),worker_bytes.checked_sub(live).context("sign same paid wall phase")?,&cancelled).map_err(|e|format!("{e:#}")))
        }else{None};
        let sign_input_bytes=checked_bytes([self.signs.as_ref().map_or(0,|s|s.as_ref().map_or_else(|e|e.capacity(),|s|s.retained_bytes())),sign_walls.as_ref().map_or(0,|s|s.as_ref().map_or_else(|e|e.capacity(),|s|s.retained_bytes()))])?;
        metadata_budget=checked_bytes([metadata_budget,sign_input_bytes.checked_sub(sign_neighbor_bytes).context("sign wall-only additional ownership")?])?;
        drop(captured_ipr);
        if let Some(start)=landmark_start{
            let live=checked_bytes([world.retained_bytes()?,metadata_budget,shell_context_bytes,navigation_bytes,parking_bytes,sound_bytes,
                render_parts.as_ref().map_or(0,|p|p.retained_bytes()),capture.as_ref().ok().and_then(Option::as_ref).map_or(0,|c|c.observed_stats().retained_bytes),
                self.metadata.capacity(),decoded_metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),
                self.tin.as_ref().map_or(0,Vec::capacity),self.levels.as_ref().map_or(0,Vec::capacity),facade_chunks.iter().map(|p|p.retained_bytes()).sum(),64*1024])?;
            ensure!(live.checked_add(world.landmarks.render_preparation_bound(&world.mesh)?).is_some_and(|n|n<=worker_bytes),"landmark same actual render worker envelope");
            world.landmarks.apply_render(&mut world.mesh,start,world.tiles[0].metadata.ipr.as_ref().context("landmark original parent count")?.triangles as usize,world.passages.prepared.as_deref())?;
            world.building_triangles=world.building_triangles.checked_sub(world.landmarks.parents().len()).and_then(|n|n.checked_add(world.landmarks.replacements.iter().map(|p|p.model.triangles.len()).sum())).context("landmark complete building triangle accounting")?;
        }
        let chunks = if let Some(mut parts) = render_parts {
            world.render_bore=parts.take_bore_witness();
            // This SAME allocation is the final partition/drop input below.
            // Detach it before invoicing World: retained_bytes includes its
            // mesh capacities, while finish separately pays the complete raw
            // input (including its header). Counting both would charge it twice.
            let mesh=std::mem::take(&mut world.mesh);
            // Actual live owners stay charged through final normal partition.
            // No new blanket allowance: subtract them from the same384MiB.
            let live = checked_bytes([
                world.retained_bytes()?,
                metadata_budget,
                shell_context_bytes,
                navigation_bytes,
                parking_bytes,
                sound_bytes,
                capture
                    .as_ref()
                    .ok()
                    .and_then(Option::as_ref)
                    .map_or(0, |c| c.observed_stats().retained_bytes),
                self.metadata.capacity(),
                self.heights.capacity(),
                self.ipr.as_ref().map_or(0, Vec::capacity),
                self.levels.as_ref().map_or(0, Vec::capacity),
                self.tin.as_ref().map_or(0, Vec::capacity),
                facades
                    .as_ref()
                    .map_or(0, |f| f.retained_bytes() + std::mem::size_of_val(f)),
                facade_chunks.iter().map(|f| f.retained_bytes()).sum(),
                facade_chunks.capacity() * std::mem::size_of::<crate::facade_route::FacadeChunk>(),
                64 * 1024,
            ])?;
            let budget = worker_bytes
                .checked_sub(live)
                .context("R1 final partition persistent budget")?;
            #[cfg(not(target_arch="wasm32"))]
            if self.support_world_only&&std::env::var_os("SOP_SOURCE_GROUND_WORK").is_some(){eprintln!("Source support final tile={:?} raw={} raw_heap={} persistent={live} remaining={budget} worker={worker_bytes}",self.id,crate::pavement_laying::mesh_bytes(&mesh),crate::pavement_laying::mesh_bytes(&mesh)-std::mem::size_of::<Mesh>());}
            let joints = world.tiles[0].metadata.paving_joints();
            parts.finish(mesh, budget, facades.is_some(), self.ground_work, joints, Some(&cancelled))?
        } else {
            crate::chunks::partition(&world.mesh, 64.)?
        };
        world.mesh = Mesh::default();
        // Standing picture + NativeKnown occupancy publish together, before Arc.
        // This is a separate cold phase after actual geometry/IR preparation.
        world.land_use_request=self.land_use_request;world.mapped_fences_request=self.mapped_fences_request;world.static_tram_request=self.static_tram_request;
        world.standing_request=self.standing_request;
        if self.standing_request==crate::standing_trees::Request::Requested {
        let tree_live=checked_bytes([world.retained_bytes()?,metadata_budget,shell_context_bytes,navigation_bytes,parking_bytes,sound_bytes,
            chunks.iter().map(crate::chunks::Chunk::retained_bytes).sum(),chunks.capacity()*std::mem::size_of::<crate::chunks::Chunk>(),
            capture.as_ref().ok().and_then(Option::as_ref).map_or(0,|c|c.observed_stats().retained_bytes),
            self.metadata.capacity(),decoded_metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),
            self.tin.as_ref().map_or(0,Vec::capacity),self.levels.as_ref().map_or(0,Vec::capacity),self.facade_staging_bytes,
            facades.as_ref().map_or(0,|f|f.retained_bytes()),facade_chunks.iter().map(|f|f.retained_bytes()).sum(),64*1024])?;
        let tree_budget=worker_bytes.checked_sub(tree_live).map(|n|n.min(crate::standing_trees::PREPARATION_BYTES));
        match tree_budget.map_or_else(||Err(anyhow::anyhow!("standing actual worker phase unavailable")),|budget|crate::standing_trees::prepare_source(&world, &decoded_metadata, budget, effective_patches.as_ref().ok(), &planting)){
            Ok(prepared)=>world.standing=Some(prepared),Err(error)=>world.standing_error=Some(format!("{error:#}")),
        }
        }
        ensure!(!cancelled(),"tile preparation cancelled");
        let cpu_budget_bytes = checked_bytes([
            std::mem::size_of::<Vec<Arc<crate::building_close::Complete>>>()+2*std::mem::size_of::<usize>(),
            shell_context_bytes,
            world.retained_bytes()?,
            chunks
                .iter()
                .map(crate::chunks::Chunk::retained_bytes)
                .sum(),
            chunks.capacity() * std::mem::size_of::<crate::chunks::Chunk>(),
            std::mem::size_of::<PreparedTile>(),
            std::mem::size_of::<Vec<crate::chunks::Chunk>>() + 2 * std::mem::size_of::<usize>(),
            metadata_budget,
            std::mem::size_of::<World>(),
            navigation_bytes,
            parking_bytes,
            sound_bytes,
            self.facade_staging_bytes,
            facade_error.as_ref().map_or(0, String::capacity),
            facades.as_ref().map_or(0, |f| {
                f.retained_bytes()
                    + std::mem::size_of::<crate::facade_route::PreparedTile>()
                    + 2 * std::mem::size_of::<usize>() // Arc strong/weak counters
            }),
            facade_chunks
                .iter()
                .map(crate::facade_route::FacadeChunk::retained_bytes)
                .sum(),
            facade_chunks.capacity() * std::mem::size_of::<crate::facade_route::FacadeChunk>(),
        ])?;
        ensure!(!cancelled(), "tile preparation cancelled");
        // Permanent furniture contributes to the same static collision cook.
        // Prepare its only placement pass before sealing the indexed geometry.
        world.traffic_signs_requested=self.signs.is_some();
        let world = Arc::new(world);
        let gables=shell.as_ref().ok().and_then(|s|s.as_deref()).map_or([None;4],|s|s.stats.gables);
        let mut fronts=Vec::new();
        if let Some(Ok(s))=shell.as_ref().ok().and_then(|s|s.as_deref()).map(|s|s.close.as_ref()){
            fronts.try_reserve_exact(crate::native_bins::street_props::FRONTS)?;
            fronts.extend(s.walls.iter().flat_map(|w|w.frontages()).take(crate::native_bins::street_props::FRONTS));
        }
        let yards=shell.as_ref().ok().and_then(|s|s.as_deref()).map_or(&[][..],|s|&s.yards);
        // Catalogue-free support never enters native_bins::prepare.
        // Keep the entire input and retained allowance even in that case.
        let bin_scratch = if self.support_world_only && catalogue.is_none() {
            0
        } else {
            crate::native_bins::MAX_PREP
        };
        let bin_catalogue = catalogue.clone();
        check_worker_phase("bin", physics_budget::phase_sum([physics_budget::INPUT_BYTES,cpu_budget_bytes,
            capture.as_ref().ok().and_then(Option::as_ref).map_or(0, |c| c.observed_stats().retained_bytes),
            bin_scratch])?, worker_bytes)?;
        let (bins,benches) = match catalogue {
            Some(c) => crate::native_bins::prepare(
                Arc::clone(&world),
                &decoded_metadata,
                sources.as_deref(),
                c,
                source_digest,
                &gables,
                &fronts,
                yards,
                &cancelled,
            )
            .map(|(bins,seats)| (Ok(Some(Arc::new(bins))),Ok(Some(Arc::new(seats)))))
            .unwrap_or_else(|e| (Err(format!("{e:#}")),Err(format!("{e:#}")))),
            None => (Ok(None),Ok(None)),
        };
        ensure!(!cancelled(), "tile preparation cancelled");
        let cpu_budget_bytes = checked_bytes([
            cpu_budget_bytes,
            bins.as_ref().map_or_else(
                |e| e.capacity(),
                |r| {
                    r.as_ref().map_or(0, |r| {
                        r.retained_bytes() + 2 * std::mem::size_of::<usize>()
                    })
                },
            ),
        ])?;
        let cpu_budget_bytes=checked_bytes([cpu_budget_bytes,benches.as_ref().map_or_else(|e|e.capacity(),|r|r.as_ref().map_or(0,|r|r.retained_bytes()+2*std::mem::size_of::<usize>()))])?;
        if let Ok(Some(c)) = &mut capture {
            match &bins {
                Ok(Some(receipt)) => {
                    check_worker_phase("fixed furniture collision", physics_budget::phase_sum([physics_budget::INPUT_BYTES, cpu_budget_bytes,
                        c.construction_limit_bytes()])?, worker_bytes)?;
                    if let Err(error) = c.fixed_furniture(receipt) {
                        capture = Err(format!("fixed furniture collision: {error}"));
                    }
                }
                Ok(None) => {}
                Err(error) => capture = Err(format!("fixed furniture placement: {error}")),
            }
        }
        let physics = match capture {
            Ok(Some(c)) => c
                .finish(world.clone())
                .map(|p| Some(Arc::new(p)))
                .map_err(|e| format!("{e}")),
            Ok(None) => Ok(None),
            Err(e) => Err(e),
        };
        let cpu_budget_bytes = checked_bytes([
            cpu_budget_bytes,
            physics.as_ref().map_or_else(
                |e| e.capacity(),
                |p| {
                    p.as_ref()
                        .map_or(0, |p| p.retained_bytes() + 2 * std::mem::size_of::<usize>())
                },
            ),
        ])?;
        // The actual row recipe runs after clip/partition/standing scratch has
        // gone. Keep immutable rows charged through later wire/bin/land phases.
        let smoke_metadata=&world.tiles[0].metadata;
        // A placement worker never exports a render packet. Avoid a second
        // IPR decode solely for smoke emitters and the display-only tails.
        let chimney_smoke=if self.support_world_only {None} else if let Some(counts)=&smoke_metadata.ipr {
            // Earlier clip/partition raw scratch was deliberately released.
            // Decode again only for this small cold phase, with the overlap
            // below paid before constructing any retained puff rows.
            let triangles=counts.triangles as usize;
            let positions=triangles.checked_mul(18).and_then(|n|n.checked_add(11)).context("chimney authenticated input envelope")?&!3;
            let raw_limit=positions.checked_add(triangles.checked_mul(4).context("chimney material envelope")?).context("chimney decoded envelope")?;
            ensure!(raw_limit<=crate::MAX_ASSET_BYTES,"chimney authenticated decoded input limit");
            let parent_count=world.landmarks.sites().try_fold(0usize,|n,p|n.checked_add(p.parents.len()).context("chimney hidden parent envelope"))?;
            // Same48MiB input category covers decoder state. Pay conservative
            // Vec growth for the already-authenticated IPR length and hidden
            // parent copy BEFORE either allocation; actual capacities follow.
            let envelope=checked_bytes([physics_budget::INPUT_BYTES,cpu_budget_bytes,raw_limit.max(64).checked_mul(2).context("chimney decode growth")?,parent_count.max(4).checked_mul(8).context("chimney hidden growth")?])?;
            ensure!(envelope<=worker_bytes,"chimney cold decode exceeds actual remaining worker");
            let raw=crate::chimney_smoke::decode_ipr(self.ipr.as_ref().context("chimney actual IPR absent")?,raw_limit)?;
            let hidden=world.landmarks.parents();
            ensure!(raw.capacity()<=raw_limit.max(64)*2&&hidden.capacity()<=parent_count.max(4)*2,"chimney actual cold allocation envelope");
            let live=checked_bytes([physics_budget::INPUT_BYTES,cpu_budget_bytes,raw.capacity(),hidden.capacity()*std::mem::size_of::<u32>()])?;
            let available=worker_bytes.checked_sub(live).context("chimney remaining actual worker")?;
            Some(Arc::new(crate::chimney_smoke::Prepared::prepare(&raw,[smoke_metadata.r#box[0],smoke_metadata.r#box[1]],counts,&hidden,available)?))
        }else{None};
        let cpu_budget_bytes=checked_bytes([cpu_budget_bytes,chimney_smoke.as_ref().map_or(0,|p|p.retained_bytes())])?;
        ensure!(!cancelled(),"tile preparation cancelled");
        if let Some(input)=self.signs.take(){
            let result=(||->Result<_>{
                let input=input.map_err(|e|anyhow::anyhow!("{e}"))?;
                let walls=sign_walls.as_ref().context("sign original wall stage absent")?.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?;
                let available=worker_bytes.checked_sub(checked_bytes([cpu_budget_bytes,self.metadata.capacity(),decoded_metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),64*1024])?).context("sign actual same worker remaining geometry phase")?.min(crate::traffic_signs::PREPARATION_BYTES);
                let parking=parking.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?;
                let used=!self.signs_flags.no_signs&&!self.signs_flags.no_parking_signs&&parking.inputs().sections.as_ref().is_some_and(|s|!s.is_empty());
                let topology=input.topology(&world.index,available,used)?;
                let held=topology.graph.budget().usage().bytes+std::mem::size_of_val(&topology);
                let sources=sources.as_ref().context("sign actual Source context absent")?;
                let source=sources.traffic_sign_source().context("sign requested actual Source asset absent")?;
                source.prepare(crate::traffic_signs::TileInput{world:&world,graph:&topology.graph,batch:&topology.batch,parking,walls,flags:self.signs_flags,available:available.checked_sub(held).context("sign graph/wall overlap")?,cancel:&cancelled},sources)
            })();
            match result{Ok(p)=>{ensure!(world.traffic_signs.set(p).is_ok(),"sign World already published");},Err(e)=>{let _=world.traffic_signs_error.set(format!("{e:#}"));}}
        }
        drop(sign_walls);
        let cpu_budget_bytes=cpu_budget_bytes.checked_sub(sign_input_bytes).context("sign retired input accounting")?.checked_add(world.traffic_signs.get().map_or_else(||world.traffic_signs_error.get().map_or(0,String::capacity),|s|s.retained_bytes())).context("sign output accounting")?;
        let world_pin = WorldPin::prepare(&world, decoded_metadata.len())?;
        // Wires' checked_bytes owns a combined <=256MiB staging category.
        // Encoded/metadata inputs remain in the independently enforced48MiB
        // category. Bins follow it, with their own preallocation64MiB ceiling.
        let wire_limit=worker_bytes.checked_sub(physics_budget::INPUT_BYTES).context("wire phase remaining actual worker")?;
        let donor = self.wire_ground.take()
            .filter(|_| coverage.is_empty() && capture_physics && !self.support_world_only);
        let prepare_wires = |pins: &[crate::native_wires::Coverage], live| {
            crate::native_wires::prepare_with_limit(
                Arc::clone(&world), &decoded_metadata, sources.as_deref(), live,
                pins, source_digest, &cancelled, wire_limit,
            )
        };
        let wires = if self.support_world_only {
            // No empty success receipt. Only the World and its furniture
            // escape this path, and promotion fetches fresh wire coverage.
            Err(crate::native_wires::Error::Invalid("placement has no wire packet"))
        } else if let Some(d) = &donor {
            // Preserve the original retry until the other owners have been paid.
            Err(crate::native_wires::Error::UnreadyCoverage(d.missing))
        } else {
            prepare_wires(coverage, checked_bytes([cpu_budget_bytes, reverse_pin_bytes])?)
        };
        if matches!(wires, Err(crate::native_wires::Error::Cancelled)) {
            anyhow::bail!("tile preparation cancelled");
        }
        let wires = wires.map(Arc::new);
        // Producer-local decode/selection/geometry staging is gone on return.
        // Its numeric peak remains diagnostic, not another retained allocation.
        // Each producer above/below checks the SAME live worker before allocating;
        // later families inherit only actual receipt owners, through publication.
        let cpu_budget_bytes = checked_bytes([
            cpu_budget_bytes,
            wires
                .as_ref()
                .map_or(0, |w| w.retained_bytes()),
        ])?;
        ensure!(!cancelled(), "tile preparation cancelled");
        let mut deferred_land = None;
        let land_use = if !self.support_world_only && self.land_use_request==crate::land_use::Request::Requested {
            let live=checked_bytes([cpu_budget_bytes,self.metadata.capacity(),decoded_metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),self.tin.as_ref().map_or(0,Vec::capacity),self.levels.as_ref().map_or(0,Vec::capacity),world.index.retained_bytes()?,64*1024])?;
            let prior=world.paved.as_ref().map_or(0,|p|p.stats.parent_clip_work.unwrap_or(0)+p.stats.work+p.path_laying.as_ref().and_then(|r|r.stats.map(|s|s.work)).unwrap_or(0)+p.road_laying.as_ref().and_then(|r|r.stats.map(|s|s.work)).unwrap_or(0)+p.square_laying.as_ref().and_then(|r|r.stats.map(|s|s.work)).unwrap_or(0))+world.pavement.as_ref().and_then(|p|p.stats.map(|s|s.work)).unwrap_or(0);
            (||->Result<Option<crate::land_use::Prepared>>{
                let preparation_bytes=worker_bytes.checked_sub(live).context("land final phase budget")?.min(crate::land_use::PREPARATION_BYTES);
                let extra_peak=match effective_patches.as_ref(){
                    Ok(p)=>{p.check(&world,&decoded_metadata)?;p.preparation_peak},
                    // Preserve the existing raw/no-extra profile. A missing
                    // producer still refuses genuine nonempty plot/patch data.
                    Err(_)=>crate::land_use::validate_extra(&decoded_metadata,preparation_bytes)?,
                };
                // The worker loan covers both the retained page and the
                // current producer. Its preparation guard stays independent.
                let retained_bytes=if capture_physics {
                    physics_budget::retained_room(worker_bytes,cpu_budget_bytes)?
                }else{preparation_bytes};
                let budget=crate::land_use::Budget{preparation_bytes,retained_bytes,prior_work:prior};
                if self.defer_land && !capture_physics && !self.support_world_only {
                    deferred_land=Some(crate::streaming::DeferredLand{budget,extra_peak,owner:Arc::new(())});
                    return Ok(None);
                }
                #[cfg(not(target_arch="wasm32"))]
                let trial = if land_trial {
                    crate::land_use::trial::Trial::new(self.id, source_digest, &world, &chunks,
                        self.ground_work, budget, capture_physics, &cancelled)
                } else { None };
                #[cfg(not(target_arch="wasm32"))]
                if let Some(mut loaded) = trial.as_ref().and_then(|r| r.load(&world, source_digest, budget, &cancelled)) {
                    loaded.stats.preparation_peak = loaded.stats.preparation_peak.max(extra_peak);
                    return Ok(Some(loaded));
                }
                ensure!(!cancelled(), "land preparation cancelled");
                let mut prepared=crate::land_use::prepare(&world,&chunks,source_digest,budget,&cancelled)?;
                #[cfg(not(target_arch="wasm32"))]
                if let Some(t) = trial {
                    let _ = t.save(&prepared, budget, &cancelled);
                }
                prepared.stats.preparation_peak=prepared.stats.preparation_peak.max(extra_peak);Ok(Some(prepared))
            })().map_err(|e|format!("{e:#}"))
        }else{Ok(None)};
        let cpu_budget_bytes=checked_bytes([cpu_budget_bytes,if deferred_land.is_some(){2*std::mem::size_of::<usize>()}else{0},land_use.as_ref().map_or_else(|e|e.capacity(),|p|p.as_ref().map_or(0,crate::land_use::Prepared::heap_bytes))])?;
        let mapped_fences=if self.mapped_fences_request==crate::mapped_fences::Request::Requested {
            (||->Result<Option<Box<crate::mapped_fences::Prepared>>>{
                let live=checked_bytes([cpu_budget_bytes,self.metadata.capacity(),decoded_metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),self.tin.as_ref().map_or(0,Vec::capacity),self.levels.as_ref().map_or(0,Vec::capacity),world.index.retained_bytes()?,64*1024])?;
                let preparation_bytes=worker_bytes.checked_sub(live).context("mapped fences actual remaining phase")?.min(crate::mapped_fences::PREPARATION_BYTES);
                let retained_bytes=if capture_physics{physics_budget::retained_room(worker_bytes,cpu_budget_bytes)?}else{preparation_bytes};
                let budget=crate::mapped_fences::Budget{preparation_bytes,retained_bytes};
                if self.support_world_only {
                    let standing=crate::mapped_fences::prepare_standing(&world,budget,&cancelled)?;
                    ensure!(world.fence_sections.set(standing).is_ok(),"duplicate mapped fence owner");
                    return Ok(None);
                }
                let bank=crate::mapped_fences::prepare(&world,source_digest,budget,&cancelled)?;
                ensure!(world.fence_sections.set(bank.standing.clone()).is_ok(),"duplicate mapped fence owner");
                Ok(Some(Box::new(bank)))
            })().map_err(|e|format!("{e:#}"))
        }else{Ok(None)};
        let cpu_budget_bytes=checked_bytes([cpu_budget_bytes,
            if self.support_world_only {world.fence_sections.get().map_or(0,|s|s.bytes())}else{0},
            mapped_fences.as_ref().map_or_else(|e|e.capacity(),|p|p.as_ref().map_or(0,|p|p.retained_bytes()))])?;
        let static_tram=if !self.support_world_only && self.static_tram_request==crate::static_tram::Request::Requested {
            (||->Result<Option<Box<crate::static_tram::Prepared>>>{
                let live=checked_bytes([cpu_budget_bytes,self.metadata.capacity(),decoded_metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),self.tin.as_ref().map_or(0,Vec::capacity),self.levels.as_ref().map_or(0,Vec::capacity),world.index.retained_bytes()?,64*1024])?;
                let preparation_bytes=worker_bytes.checked_sub(live).context("static tram remaining worker phase")?.min(crate::static_tram::PREPARATION_BYTES);
                let retained_bytes=if capture_physics{physics_budget::retained_room(worker_bytes,cpu_budget_bytes)?}else{preparation_bytes};
                let budget=crate::static_tram::Budget{preparation_bytes,retained_bytes};
                let prepared=crate::static_tram::prepare_with_profile(&world,source_digest,budget,&cancelled,self.ground_work)?;
                #[cfg(not(target_arch="wasm32"))]
                let prepared={
                    let mut bank=prepared;
                    bank.drape_paint(&chunks,budget,&cancelled,self.ground_work)?;
                    bank
                };
                Ok(Some(Box::new(prepared)))
            })().map_err(|e|format!("{e:#}"))
        }else{Ok(None)};
        let cpu_budget_bytes=checked_bytes([cpu_budget_bytes,static_tram.as_ref().map_or_else(|e|e.capacity(),|p|p.as_ref().map_or(0,|p|p.retained_bytes()))])?;
        let lamp_rails=(||->Result<Option<Box<crate::street_lamps::rails::Prepared>>>{
            if self.support_world_only || !crate::street_lamps::rails::requested(&world){return Ok(None)}
            // Actual encoded inputs/final owners remain live during this preparation.
            let live=checked_bytes([cpu_budget_bytes,self.metadata.capacity(),decoded_metadata.capacity(),self.heights.capacity(),self.ipr.as_ref().map_or(0,Vec::capacity),self.tin.as_ref().map_or(0,Vec::capacity),self.levels.as_ref().map_or(0,Vec::capacity),world.index.retained_bytes()?,64*1024])?;
            let phase=worker_bytes.checked_sub(live).context("Charles remaining phase")?.min(crate::street_lamps::rails::PREPARATION_BYTES);
            let retained=if capture_physics {physics_budget::retained_room(worker_bytes,cpu_budget_bytes)?}else{crate::street_lamps::rails::RETAINED_BYTES};
            Ok(crate::street_lamps::rails::prepare(&world,source_digest,&decoded_metadata,retained,phase,&cancelled)?.map(Box::new))
        })().map_err(|e|format!("{e:#}"));
        let cpu_budget_bytes=checked_bytes([cpu_budget_bytes,lamp_rails.as_ref().map_or_else(|e|e.capacity(),|p|p.as_ref().map_or(0,|p|p.retained_bytes()))])?;
        ensure!(!cancelled(),"tile preparation cancelled");
        if capture_physics { physics_budget::retained_room(worker_bytes,cpu_budget_bytes)?; }
        if self.support_world_only {
            ensure!(physics_budget::phase_sum([physics_budget::INPUT_BYTES, cpu_budget_bytes])? <= worker_bytes,
                "support final inputs and packet exceed admitted worker");
        }
        // A borrowed pole source must never displace land, fences, tram
        // tracks or collision. Build once, in the space actually left.
        let (wires, cpu_budget_bytes) = if let Some(d) = donor {
            let live = checked_bytes([cpu_budget_bytes, reverse_pin_bytes])?;
            // The complete ground owner is charged only here, before
            // upgrading its Weak. prepare_with_limit includes that pin
            // alongside every allocation. Drop it before cooking the IR.
            let prepared = d.source.pin(wire_limit.saturating_sub(live))
                .ok_or(crate::native_wires::Error::UnreadyCoverage(d.missing))
                .and_then(|pin| prepare_wires(std::slice::from_ref(&pin), live));
            match prepared {
                Ok(w) if w.retained_bytes() <= wire_limit.saturating_sub(cpu_budget_bytes) => {
                    let bytes = cpu_budget_bytes + w.retained_bytes();
                    (Ok(Arc::new(w)), bytes)
                }
                Err(crate::native_wires::Error::Cancelled) => anyhow::bail!("tile preparation cancelled"),
                _ => (wires, cpu_budget_bytes),
            }
        } else { (wires, cpu_budget_bytes) };
        // Coverage Arcs belong to the still-charged outer worker, never this payload.
        // Keep their overlap in every phase above; drop only the false retained charge.
        let cpu_budget_bytes=cpu_budget_bytes.checked_sub(coverage_bytes).context("temporary donor retained accounting")?;
        #[cfg(test)]
        if capture_physics {eprintln!("R1 retained tile={:?} total={} World={} normal={} facadeOwner={} typed={} IR={} metadata={} meshCapacity={}",
            self.id,cpu_budget_bytes,world.retained_bytes()?,chunks.iter().map(crate::chunks::Chunk::retained_bytes).sum::<usize>(),
            facades.as_ref().map_or(0,|f|f.retained_bytes()),facade_chunks.iter().map(crate::facade_route::FacadeChunk::retained_bytes).sum::<usize>(),
            physics.as_ref().ok().and_then(Option::as_ref).map_or(0,|p|p.retained_bytes()),metadata_budget,world.mesh.vertices.capacity());}
        if let Ok(Some(p))=&mut ground_relief&&let Some(p)=Arc::get_mut(p) {
            p.gather(&world,bins.as_ref().ok().and_then(|b|b.as_deref()),&cancelled)?;
        }
        Ok(PreparedTile {
            chimney_smoke,
            close:Arc::new(Vec::new()),
            shell,shell_requested:self.shell_requested,ground_relief,
            world,land_use,deferred_land,mapped_fences,static_tram,lamp_rails,
            source_digest,
            chunks: Arc::new(chunks),
            world_pin,
            facades,
            facade_chunks,
            facade_error,
            navigation,
            parking,
            sound,
            wires,
            bins,benches,
            physics,
            bin_catalogue,
            source_context: sources,
            cpu_budget_bytes,
            encoded_bytes: self.encoded_bytes,
        })
    }
}
