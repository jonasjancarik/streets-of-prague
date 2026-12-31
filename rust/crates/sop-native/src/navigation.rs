// Graph receipts follow CPU tile generations, independently of surface resets.
// Installation is ordered by accepted worker completion, at most one tile/frame.
use sop_core::network::{DriveBatch, DriveGraph, GraphBudget, GraphLimits, WalkBatch, WalkGraph};
use sop_world::{
    streaming::{Cache, Coverage, NearbyTiles, Ticket, TileId},
    tile_job::PreparedTile,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
#[path = "navigation_metadata.rs"]
#[allow(
    dead_code,
    reason = "Metadata scheduler is installed by the application owner"
)]
mod metadata;
#[path="navigation_memory.rs"]
pub(crate) mod memory;
#[allow(
    unused_imports,
    reason = "Opaque worker/event ABI for application integration"
)]
pub use metadata::{MetadataCompletion, MetadataFinished, MetadataKey, MetadataWork};
impl TileReceipt {
    // Use real segment bounds. A long street may extend outside its owning tile.
    fn name_bounds(batches: &(DriveBatch, WalkBatch)) -> [f64; 4] {
        let mut bounds = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for edge in batches.0.edges().iter().map(|e| e.raw())
            .chain(batches.1.edges().iter().map(|e| e.raw()))
            .filter(|e| e.name.as_ref().is_some_and(|s| !s.is_empty()))
        {
            for &[x,y] in &edge.pts {
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x);
                bounds[3] = bounds[3].max(y);
            }
        }
        bounds
    }
}
struct TileReceipt {
    name_bounds: [f64; 4],
    built_up:Option<sop_world::built_up::Receipt>,
    batches: (DriveBatch, WalkBatch),
    fingerprint: [u8; 32],
    index: Arc<sop_world::MapIndex>,
    worlds: usize,
    metadata: bool,
}
const CITY_WORLD_RECEIPTS: usize = sop_world::streaming::NATIVE_CPU_WORLDS;
impl Navigation {
    pub(crate) fn metadata_limit(&self) -> usize {
        if self.budget.guaranteed_bytes() > memory::LEGACY_BYTES {metadata::CITY_TILES} else {metadata::MAX_TILES}
    }
    // Each planner and the service list have independent admission. Buy
    // space for their union lazily in reconcile_metadata. Historical
    // profiles keep their original aggregate bound.
    pub(crate) fn combined_metadata_limit(&self)->usize {
        if self.budget.guaranteed_bytes() > memory::LEGACY_BYTES {3*metadata::CITY_TILES}
        else {metadata::MAX_TILES}
    }
    pub(crate) fn built_up_capacity(&self) -> usize {
        self.combined_metadata_limit() + CITY_WORLD_RECEIPTS + 1 // One existing worker/completion.
    }
}
struct CityHold {
    stamp: Option<(u64,u64)>,
    retired: Vec<TileId>,
    finished: Option<MetadataFinished>,
    _memory: sop_core::network::GraphMemory,
}
pub struct Navigation {
    city_hold: CityHold,
    pub drive: DriveGraph,
    pub walk: WalkGraph,
    budget: GraphBudget,
    receipts: BTreeMap<Ticket, TileId>,
    tiles: BTreeMap<TileId, TileReceipt>,
    metadata: metadata::State,
    errors: BTreeMap<Ticket, String>,
    pending: VecDeque<Ticket>,
    queued: BTreeSet<Ticket>,
    nearby: NearbyTiles,
    revision: u64,
    retired_revision:u64,
}
/// A minimap intentionally shows only streets already learnt. Missing receipts
/// are counted, rather than asserted to contain no road or requested by the map.
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct KnownRoads {
    pub known_tiles: usize,
    pub missing_tiles: usize,
}
impl Default for Navigation {
    fn default()->Self {Self::with_byte_limit(memory::LEGACY_BYTES)}
}
impl Navigation {
    pub(crate) fn scripted_error(&self)->Option<(&'static str,&str)>{
        self.errors.values().next().map(|e|("navigation.errors",e.as_str()))
            .or_else(||self.metadata.scripted_first_error().map(|e|("navigation.metadata.errors",e)))
    }
    #[cfg(test)]
    pub(crate) fn full_city(index: &sop_world::MapIndex) -> anyhow::Result<Self> {
        Ok(Self::with_budget(GraphBudget::new(memory::full_city_limits(index)?)))
    }
    pub(crate) fn full_city_cached(index: &sop_world::MapIndex, cache: &Cache<PreparedTile>) -> anyhow::Result<Self> {
        Ok(Self::with_budget(cache.elastic_graph(memory::full_city_limits(index)?)))
    }
    pub(crate) fn idle_graph_credit(&self) -> usize {
        let used = self.budget.usage().bytes;
        let borrowed = used.saturating_sub(self.budget.guaranteed_bytes());
        self.budget.extra_bytes().saturating_sub(borrowed)
    }
    pub(crate) fn refresh_memory(&self, cache: &Cache<PreparedTile>, target: usize) -> bool {
        memory::refresh(&self.budget, cache, target)
    }
    fn with_byte_limit(bytes:usize)->Self{
        Self::with_budget(GraphBudget::new(GraphLimits{bytes,..Default::default()}))
    }
    fn with_budget(budget: GraphBudget) -> Self {
        let hold_memory=budget.reserve_memory(std::mem::size_of::<CityHold>()+CITY_WORLD_RECEIPTS*std::mem::size_of::<TileId>()).expect("fixed native city hold metadata");
        let city_hold=CityHold{stamp:None,retired:Vec::with_capacity(CITY_WORLD_RECEIPTS),finished:None,_memory:hold_memory};
        Self {
            city_hold,
            drive: DriveGraph::with_budget(budget.clone()),
            walk: WalkGraph::with_budget(budget.clone()),
            budget,
            receipts: BTreeMap::new(),
            tiles: BTreeMap::new(),
            metadata: metadata::State::default(),
            errors: BTreeMap::new(),
            pending: VecDeque::new(),
            queued: BTreeSet::new(),
            nearby: NearbyTiles::new(4096).expect("bounded native query storage"),
            revision: 0,
            retired_revision:0,
        }
    }
}
impl Navigation {
    /// Crowd.add's initial walk graph contains loaded Worlds, not distant
    /// routing-only metadata. Keep the actual graph insertion order, once/edge.
    pub(crate) fn built_up_receipts(&self)->impl Iterator<Item=(&Arc<sop_world::MapIndex>,&sop_world::built_up::Receipt)>{
        self.tiles.values().filter_map(|t|t.built_up.as_ref().map(|r|(&t.index,r)))
    }
    /// Keep graph insertion order, once per edge. A walk can have several
    /// homes, and a routing-only receipt can already own its graph entry.
    pub(crate) fn constructor_walk(&self, homes:&[TileId])
        -> anyhow::Result<(sop_core::network::GraphMemory,Vec<Arc<sop_core::network::WalkEdge>>)> {
        let batches=|| homes.iter().filter_map(|tile| self.tiles.get(tile))
            .filter(|r| r.worlds>0).map(|r|r.batches.1.edges());
        let count=batches().try_fold(0usize,|n,edges| n.checked_add(edges.len()))
            .ok_or_else(||anyhow::anyhow!("Source walk batch size"))?;
        let _scratch=self.walk.budget().reserve_memory(sop_world::streaming::checked_bytes([
            count.checked_mul(size_of::<u64>()).ok_or_else(||anyhow::anyhow!("Source walk serial capacity"))?,64])?)?;
        let mut ids=Vec::new();
        ids.try_reserve_exact(count)?;
        ids.extend(batches().flatten().map(|edge|edge.serial().0));
        ids.sort_unstable();
        ids.dedup();
        let credit=self.walk.budget().reserve_memory(ids.len()*size_of::<Arc<sop_core::network::WalkEdge>>()+64)?;
        let mut edges=Vec::new();
        edges.try_reserve_exact(ids.len())?;
        edges.extend(self.walk.edges().iter().filter(|e|ids.binary_search(&e.serial().0).is_ok()).cloned());
        anyhow::ensure!(edges.len()==ids.len(),"Source walk graph lost a current World edge");
        Ok((credit,edges))
    }
    pub(crate) fn city_is_held(&self)->bool {self.city_hold.stamp.is_some()}
    pub(crate) fn city_hold_ready(&self)->bool {self.receipts.len()<=CITY_WORLD_RECEIPTS}
    pub(crate) fn hold_city(&mut self,stamp:(u64,u64))->anyhow::Result<()> {
        anyhow::ensure!(stamp.0!=0&&stamp.1!=0&&self.city_hold_ready(),"actual city navigation prefix envelope");
        anyhow::ensure!(self.city_hold.stamp.is_none_or(|old|old==stamp),"foreign city navigation prefix");
        self.city_hold.stamp=Some(stamp);Ok(())
    }
    pub(crate) fn release_city(&mut self,stamp:(u64,u64))->anyhow::Result<()> {
        anyhow::ensure!(self.city_hold.stamp==Some(stamp),"stale city navigation prefix release");
        self.city_hold.stamp=None;
        self.finish_withdrawal();
        while let Some(tile)=self.city_hold.retired.pop(){self.release_unowned(tile);}
        if let Some(finished)=self.city_hold.finished.take(){let _=self.complete_metadata(finished)?;}
        Ok(())
    }
    pub(crate) fn cancel_city(&mut self){
        self.cancel_metadata();self.city_hold.stamp=None;
        if let Some(finished)=self.city_hold.finished.take(){let key=finished.key();drop(finished);self.metadata.acknowledge_discarded(key);}
        self.finish_withdrawal();
        self.city_hold.retired.clear();
        // Recompute actual ownership on THIS graph. Never apply saved old-epoch
        // retirement keys to a replacement graph or restore a retired World.
        loop{let tile=self.tiles.iter().find(|(_,r)|r.worlds==0&&!r.metadata).map(|(tile,_)|*tile);let Some(tile)=tile else{break;};self.release_unowned(tile);}
    }
    pub fn streets_ready(&self, coverage: &Coverage, point: [f64; 2], radius: f64, nearby: &mut NearbyTiles) -> anyhow::Result<bool> {
        coverage.around(point, radius, nearby)?;
        Ok(!nearby.entries().is_empty() && nearby.entries().iter().all(|&(_, tile)| self.receipt(tile).is_some()))
    }

    /// Read-only loaded subset in the source TileWorld.around/receipt order.
    /// Borrowed edges only: no retained Arc, graph mutation, I/O or allocation.
    #[allow(dead_code, reason = "Native minimap host wiring lands separately")]
    pub fn minimap_edges(
        &self,
        coverage: &Coverage,
        centre: [f64; 2],
        radius: f64,
        nearby: &mut NearbyTiles,
        mut add: impl FnMut(&sop_core::network::DriveEdge) -> anyhow::Result<()>,
    ) -> anyhow::Result<KnownRoads> {
        coverage.around(centre, radius, nearby)?;
        let mut result = KnownRoads::default();
        for &(_, tile) in nearby.entries() {
            if let Some((drive, _)) = self.receipt(tile) {
                result.known_tiles += 1;
                for edge in drive.edges() {
                    add(edge)?;
                }
            } else {
                result.missing_tiles += 1;
            }
        }
        Ok(result)
    }
    /// Offline overview spans more cells than a gameplay neighbourhood.
    /// Order only learned receipts, retaining the same source distance and
    /// i/j ties. Count missing indexed tiles without materializing the grid.
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn overview_tiles(
        &self, index: &sop_world::MapIndex, centre: [f64;2], half: [f64;2],
        scratch: &mut Vec<TileId>,
    ) -> anyhow::Result<KnownRoads> {
        anyhow::ensure!(centre.into_iter().all(f64::is_finite)
            && half.into_iter().all(|n| n.is_finite() && n>0.)
            && index.tiles.len() <= 65536 && self.tiles.len() <= scratch.capacity(),
            "bounded learned map overview");
        let inside = |tile:TileId| {
            let at = [tile.0,tile.1];
            (0..2).all(|i| ((f64::from(at[i])+0.5)*index.tile-index.origin[i]-centre[i]).abs()
                <= half[i]+index.tile*0.5)
        };
        scratch.clear();
        scratch.extend(self.tiles.keys().copied().filter(|&t|inside(t)));
        scratch.sort_unstable_by(|&a,&b|index.source_tile_order(centre,a,b));
        let mut missing_tiles=0;
        for row in &index.tiles {
            let t=TileId(row[0] as i32,row[1] as i32);
            if inside(t) && !self.tiles.contains_key(&t) {missing_tiles+=1;}
        }
        Ok(KnownRoads{known_tiles:scratch.len(),missing_tiles})
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn overview_batch(&self, tile: TileId) -> anyhow::Result<&[Arc<sop_core::network::DriveEdge>]> {
        self.receipt(tile).map(|pair|pair.0.edges()).ok_or_else(||anyhow::anyhow!("map receipt retired"))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn local_map_tiles(&self, coverage: &Coverage, centre: [f64;2], radius:f64,
        nearby: &mut NearbyTiles, scratch:&mut Vec<TileId>) -> anyhow::Result<KnownRoads> {
        coverage.around(centre,radius,nearby)?;
        scratch.clear();
        for &(_,tile) in nearby.entries() {
            if self.receipt(tile).is_some(){
                anyhow::ensure!(scratch.len()<scratch.capacity(),"local map receipts");
                scratch.push(tile);
            }
        }
        Ok(KnownRoads { known_tiles:scratch.len(),missing_tiles:nearby.entries().len()-scratch.len() })
    }
    /// Sync-only actual learned receipts, in Coverage/Source tile and edge order.
    /// No missing tile becomes empty and no Arc or graph owner is fabricated.
    pub fn learned_drive_shared(
        &self, coverage: &Coverage, centre: [f64; 2], radius: f64,
        nearby: &mut NearbyTiles, visit: &mut dyn FnMut(&Arc<sop_core::network::DriveEdge>),
    ) -> Result<KnownRoads, sop_core::network::NetworkError> {
        coverage.around(centre, radius, nearby)
            .map_err(|_| sop_core::network::NetworkError::Limit("police learned coverage"))?;
        let mut result = KnownRoads::default();
        for &(_, tile) in nearby.entries() {
            if let Some((drive, _)) = self.receipt(tile) {
                result.known_tiles += 1;
                for edge in drive.edges() { visit(edge); }
            } else { result.missing_tiles += 1; }
        }
        Ok(result)
    }
    /// Source tile order and duplicates, queried only when population needs a
    /// fresh sampler. Validate every receipt before cloning any edge references.
    pub fn traffic_edges(
        &self,
        coverage: &Coverage,
        at: [f64; 2],
        nearby: &mut NearbyTiles,
    ) -> Result<Vec<std::sync::Arc<sop_core::network::DriveEdge>>, sop_core::network::NetworkError>
    {
        self.traffic_edges_within(coverage, at, 330., nearby)
    }
    pub fn traffic_edges_within(
        &self,
        coverage: &Coverage,
        at: [f64; 2],
        radius: f64,
        nearby: &mut NearbyTiles,
    ) -> Result<Vec<std::sync::Arc<sop_core::network::DriveEdge>>, sop_core::network::NetworkError> {
        use sop_core::network::NetworkError;
        let count = self.preflight_traffic_edges(coverage, at, radius, nearby)?;
        let mut edges = Vec::new();
        edges
            .try_reserve_exact(count)
            .map_err(|_| NetworkError::Limit("traffic candidate allocation"))?;
        for &(_, tile) in nearby.entries() {
            edges.extend(self.receipt(tile).unwrap().0.edges().iter().cloned());
        }
        Ok(edges)
    }
    /// Keep the receipt and allocation limits before any population callback,
    /// without copying every road when no sampler is due.
    pub fn preflight_traffic_edges(
        &self, coverage: &Coverage, at: [f64; 2], radius: f64, nearby: &mut NearbyTiles,
    ) -> Result<usize, sop_core::network::NetworkError> {
        use sop_core::network::NetworkError;
        coverage
            .around(at, radius, nearby)
            .map_err(|_| NetworkError::Limit("traffic nearby tiles"))?;
        self.near(nearby)
            .map_err(|_| NetworkError::Invalid("traffic graph receipts unavailable"))?;
        let mut count = 0usize;
        for &(_, tile) in nearby.entries() {
            count = count
                .checked_add(self.receipt(tile).unwrap().0.edges().len())
                .filter(|&n| n <= self.drive.budget().limits().candidates)
                .ok_or(NetworkError::Limit("traffic candidate references"))?;
        }
        Ok(count)
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    fn changed(&mut self) {
        self.revision = self
            .revision
            .checked_add(1)
            .expect("navigation revision exhausted");
    }
    pub(crate) fn street_at(&self, point: [f64; 2]) -> Result<Option<&str>, sop_core::network::NetworkError> {
        const RADIUS: f64 = 14.;
        let [x,y] = point;
        let mut query = sop_core::street_names::StreetQuery::new(point, RADIUS)?;
        for receipt in self.tiles.values() {
            let [west,south,east,north] = receipt.name_bounds;
            if x < west - RADIUS || y < south - RADIUS || x > east + RADIUS || y > north + RADIUS {
                continue;
            }
            for edge in receipt.batches.0.edges() {
                query.visit(edge.raw(), false, edge.serial().0)?;
            }
            for edge in receipt.batches.1.edges() {
                query.visit(edge.raw(), true, edge.serial().0)?;
            }
        }
        Ok(query.name())
    }
    fn receipt(&self, tile: TileId) -> Option<&(DriveBatch, WalkBatch)> {
        self.tiles.get(&tile).map(|t| &t.batches)
    }
    /// Validate the entire candidate set before exposing an iterator. An absent
    /// graph receipt is not an empty street. Flattening retains duplicates and
    /// each tile's source receipt order, independently of worker completion.
    pub fn near<'a>(&'a self, tiles: &'a NearbyTiles) -> Result<Near<'a>, TileId> {
        for &(_, tile) in tiles.entries() {
            if self.receipt(tile).is_none() {
                return Err(tile);
            }
        }
        Ok(Near {
            navigation: self,
            tiles,
        })
    }
    pub fn tyre_surface(
        &mut self,
        coverage: &Coverage,
        x: f64,
        y: f64,
    ) -> Result<sop_world::sound_surface::TyreSurface, sop_world::sound_surface::Error> {
        use sop_world::sound_surface::{self, Error, Missing};
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Invalid);
        }
        if coverage.at([x, y]).is_none() {
            return Err(Error::Missing(Missing::GraphCoverage));
        }
        coverage
            .around([x, y], 20., &mut self.nearby)
            .map_err(|_| Error::Limit)?;
        let near = self
            .near(&self.nearby)
            .map_err(|_| Error::Missing(Missing::GraphCoverage))?;
        sound_surface::tyre_surface(x, y, true, near.drive())
    }
    pub(crate) fn owns_world(&self, ticket:Ticket)->bool {
        self.receipts.get(&ticket)==Some(&ticket.tile)
    }
    pub fn next_ticket(&self) -> Option<Ticket> {
        self.pending.front().copied()
    }
    pub fn retained_graph_bytes(&self) -> usize {
        self.budget.usage().bytes + self.nearby.retained_bytes()
    }
    pub fn queue(&mut self, ticket: Ticket) {
        if !self.receipts.contains_key(&ticket)
            && !self.errors.contains_key(&ticket)
            && self.queued.insert(ticket)
        {
            self.pending.push_back(ticket);
        }
    }
    // An R1 upgrade changes the World ticket even when the street input
    // is identical. Preserve the existing graph positions and edge identities
    // only after the new World is published and authenticated.
    pub(crate) fn replace_world(&mut self, old: Ticket, next: Ticket, cache: &Cache<PreparedTile>) {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *ENABLED.get_or_init(|| std::env::var_os("SOP_KEEP_NAVIGATION").as_deref()
            == Some(std::ffi::OsStr::new("1")))
            && self.transfer_world(old, next, cache)
        {
            tracing::debug!(target:"sop_native::scatter", ?old, ?next, "navigation retained");
            return;
        }
        self.retire(old);
        self.queue(next);
    }
    fn transfer_world(&mut self, old: Ticket, next: Ticket, cache: &Cache<PreparedTile>) -> bool {
        if old.tile != next.tile || next.generation <= old.generation
            || self.city_hold.stamp.is_some() || !self.owns_world(old)
            || self.receipts.contains_key(&next) || self.queued.contains(&next)
            || self.errors.contains_key(&next)
        {
            return false;
        }
        let Some(p) = cache.resident(next.tile).filter(|r| r.ticket == next)
            .and_then(|r| r.payload.as_ref()) else { return false };
        let Some(receipt) = self.tiles.get(&old.tile) else { return false };
        if !Arc::ptr_eq(&receipt.index, &p.world.index)
            || receipt.built_up != p.world.built_up.iter().find(|r| r.tile() == next.tile).copied()
        {
            return false;
        }
        let Ok(input) = &p.navigation else { return false };
        let Ok(_staging) = self.budget.reserve_memory(metadata::FINGERPRINT_STAGING) else {
            return false;
        };
        if metadata::fingerprint(input).ok() != Some(receipt.fingerprint) {
            return false;
        }
        self.receipts.remove(&old);
        self.receipts.insert(next, next.tile);
        // Keep invalidating measurements of the replaced World and its
        // mutable blockers. Only the graph batches survive publication.
        self.changed();
        true
    }
    pub fn retire(&mut self, ticket: Ticket) {
        self.errors.remove(&ticket);
        if self.queued.remove(&ticket) {
            self.pending.retain(|t| *t != ticket);
        }
        if let Some(tile) = self.receipts.remove(&ticket) {
            let r = self
                .tiles
                .get_mut(&tile)
                .expect("registered World navigation owner");
            r.worlds = r
                .worlds
                .checked_sub(1)
                .expect("World navigation owner count");
            self.release_unowned(tile);
        }
    }
    fn release_unowned(&mut self, tile: TileId) {
        if self.city_hold.stamp.is_some(){
            if self.tiles.get(&tile).is_some_and(|r|r.worlds==0&&!r.metadata)&&!self.city_hold.retired.contains(&tile){
                assert!(self.city_hold.retired.len()<CITY_WORLD_RECEIPTS,"only pre-hold World receipts can retire");
                self.city_hold.retired.push(tile);
            }
            return;
        }
        if self
            .tiles
            .get(&tile)
            .is_some_and(|r| r.worlds == 0 && !r.metadata)
        {
            let r = self.tiles.remove(&tile).expect("unowned tile");
            self.drive
                .release(r.batches.0)
                .expect("owning drive graph receipt");
            self.walk
                .release(r.batches.1)
                .expect("owning walk graph receipt");
            self.changed();
            self.retired_revision=self.revision;
        }
    }
    // Emit only newly assigned serials. Shared edges and later releases
    // retain their original identities. No history is kept by the game.
    fn add_tile_input(
        &mut self,
        home: TileId,
        input: sop_world::navigation::Input,
    ) -> anyhow::Result<(DriveBatch, WalkBatch)> {
        let start = self.walk.edges().len();
        let batches = self.add_input(input)?;
        if tracing::enabled!(target: "sop_native::walk_domain", tracing::Level::TRACE) {
            for group in self.walk.edges()[start..].chunks(64) {
                let first = group[0].serial().0;
                let rows = group.iter().map(|edge| {
                    (edge.serial().0, &edge.raw().id, edge.path().length())
                }).collect::<Vec<_>>();
                if let Ok(data) = serde_json::to_string(&rows) {
                    tracing::trace!(target: "sop_native::walk_domain",
                        i=home.0, j=home.1, first, %data, "walk additions");
                }
            }
        }
        Ok(batches)
    }
    fn add_input(
        &mut self,
        input: sop_world::navigation::Input,
    ) -> anyhow::Result<(DriveBatch, WalkBatch)> {
        let drive = self.drive.add_batch(input.drive)?;
        match self.walk.add_batch(input.walk) {
            Ok(walk) => Ok((drive, walk)),
            Err(error) => {
                self.drive.release(drive).expect("owning rollback receipt");
                Err(error.into())
            }
        }
    }
    pub fn install_next(&mut self, cache: &Cache<PreparedTile>) {
        self.install_with_support(cache,None);
    }
    pub fn install_with_support(&mut self,cache:&Cache<PreparedTile>,support:Option<(Ticket,&Result<sop_world::navigation::Input,String>,&sop_world::bounded::World)>) {
        if self.city_hold.stamp.is_some(){return;}
        let Some(ticket) = self.pending.pop_front() else {
            return;
        };
        self.queued.remove(&ticket);
        let Some((navigation,world)) = cache.resident(ticket.tile)
            .filter(|r| r.ticket == ticket).and_then(|r| r.payload.as_ref())
            .map(|t|(&t.navigation,t.world.as_ref()))
            .or_else(||support.filter(|s|s.0==ticket).map(|(_,n,w)|(n,w))) else {
            return;
        };
        // A metadata worker can temporarily reserve the same graph memory.
        // Preserve the queued World request rather than parking a false data
        // error solely because this cold fingerprint staging is busy.
        let staging = navigation
            .as_ref()
            .ok()
            .map_or(Some(metadata::FINGERPRINT_STAGING), |i| {
                metadata::FINGERPRINT_STAGING.checked_add(i.retained_bytes())
            });
        let Some(staging) = staging else {
            self.errors
                .insert(ticket, "navigation staging overflow".into());
            return;
        };
        let Ok(_staging) = self.budget.reserve_memory(staging) else {
            self.pending.push_front(ticket);
            self.queued.insert(ticket);
            return;
        };
        let result = (|| -> anyhow::Result<()> {
            let input = navigation
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            let fingerprint = metadata::fingerprint(input)?;
            if let Some(r) = self.tiles.get_mut(&ticket.tile) {
                anyhow::ensure!(
                    r.fingerprint == fingerprint,
                    "World/metadata navigation source mismatch"
                );
                if r.metadata {
                    anyhow::ensure!(
                        Arc::ptr_eq(&r.index, &world.index),
                        "foreign metadata map owner"
                    );
                }
                anyhow::ensure!(r.built_up==world.built_up.iter().find(|r|r.tile()==ticket.tile).copied(),"World/metadata built-up source mismatch");
                r.worlds = r
                    .worlds
                    .checked_add(1)
                    .ok_or_else(|| anyhow::anyhow!("World navigation ownership overflow"))?;
                r.metadata |= self.metadata.wants(ticket.tile);
            } else {
                let batches = self.add_tile_input(ticket.tile, sop_world::navigation::Input {
                    drive: input.drive.clone(),
                    walk: input.walk.clone(),
                })?;
                self.tiles.insert(
                    ticket.tile,
                    TileReceipt {
                        name_bounds: TileReceipt::name_bounds(&batches),
                        built_up:world.built_up.iter().find(|r|r.tile()==ticket.tile).copied(),
                        batches,
                        fingerprint,
                        index: world.index.clone(),
                        worlds: 1,
                        metadata: self.metadata.wants(ticket.tile),
                    },
                );
                self.changed();
            }
            Ok(())
        })();
        match result {
            Ok(()) => {
                if let Some(tile) = self.tiles.get(&ticket.tile) {
                    tile.batches.0.record_shared_lanes(world);
                }
                self.receipts.insert(ticket, ticket.tile);
                self.metadata.clear_error(ticket.tile);
            }
            Err(error) => {
                let message = format!("{error:#}");
                self.metadata.world_failed(ticket.tile, &message);
                if let Some(t) = self.tiles.get_mut(&ticket.tile) {
                    t.metadata = false;
                }
                self.release_unowned(ticket.tile);
                self.errors.insert(ticket, message);
            }
        }
    }
    pub fn retry(&mut self) {
        let tickets: Vec<_> = self.errors.keys().copied().collect();
        self.errors.clear();
        for ticket in tickets {
            self.queue(ticket);
        }
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"revision":self.revision,"retired_revision":self.retired_revision,"ready_tiles":self.tiles.len(),"world_tiles":self.receipts.len(),"tiles":self.receipts.keys().copied().collect::<Vec<_>>(),"metadata":self.metadata_status(),"city_hold":self.city_hold.stamp,"city_deferred_world_releases":self.city_hold.retired.len(),"city_deferred_metadata":self.city_hold.finished.is_some(),"pending_tiles":self.pending.len(),"failed_tiles":self.errors.len(),"drive_edges":self.drive.edges().len(),"walk_edges":self.walk.edges().len(),"budget":self.budget.usage(),"byte_limit":self.budget.limits().bytes,"cache_credit_bytes":self.budget.extra_bytes(),"memory_profile":if self.budget.guaranteed_bytes()==memory::LEGACY_BYTES{"native_legacy_graph128"}else{"native_full_city_graph192_rigid_pairs_map"},"query_storage_bytes":self.nearby.retained_bytes(),"errors":self.errors.iter().map(|(ticket,error)|serde_json::json!({"ticket":ticket,"error":error})).collect::<Vec<_>>()})
    }
}

pub struct Near<'a> {
    navigation: &'a Navigation,
    tiles: &'a NearbyTiles,
}
impl Near<'_> {
    /// Validated source receipt order, retaining the actual shared edge owner.
    pub fn drive_shared(
        &self,
    ) -> impl Iterator<Item = &std::sync::Arc<sop_core::network::DriveEdge>> + Clone {
        self.tiles.entries().iter().flat_map(|(_, tile)| {
            self.navigation
                .receipt(*tile)
                .expect("validated immutable receipt")
                .0
                .edges()
                .iter()
        })
    }
    pub fn drive(&self) -> impl Iterator<Item = &sop_core::network::DriveEdge> {
        self.tiles.entries().iter().flat_map(|(_, tile)| {
            self.navigation
                .receipt(*tile)
                .expect("validated immutable receipt")
                .0
                .edges()
                .iter()
                .map(AsRef::as_ref)
        })
    }
    pub fn walk(&self) -> impl Iterator<Item = &sop_core::network::WalkEdge> {
        self.tiles.entries().iter().flat_map(|(_, tile)| {
            self.navigation
                .receipt(*tile)
                .expect("validated immutable receipt")
                .1
                .edges()
                .iter()
                .map(AsRef::as_ref)
        })
    }
    /// Same validated source receipt order/duplicates, with genuine graph
    /// ownership retained only by the caller's bounded routing operation.
    #[allow(
        dead_code,
        reason = "Walking command module is installed by the application owner"
    )]
    pub fn walk_shared(&self) -> impl Iterator<Item = &Arc<sop_core::network::WalkEdge>> {
        self.tiles.entries().iter().flat_map(|(_, tile)| {
            self.navigation
                .receipt(*tile)
                .expect("validated immutable receipt")
                .1
                .edges()
                .iter()
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[allow(dead_code, reason = "Used by the responder route integration tests")]
    pub(crate) fn load_fire_metadata(nav: &mut Navigation, root: &std::path::Path, index: &Arc<MapIndex>, tile: TileId) {
        let raw=std::fs::read(root.join(format!("tiles/{}_{}.json",tile.0,tile.1))).unwrap();
        let input=Input::prepare_metadata_bounded(index,tile,&raw,&||false,metadata::WORKER_BYTES).unwrap();
        let fingerprint=metadata::fingerprint(&input).unwrap();
        let batches=nav.add_input(input).unwrap();
        nav.tiles.insert(tile,TileReceipt{built_up:None,name_bounds:TileReceipt::name_bounds(&batches),batches,fingerprint,index:index.clone(),worlds:0,metadata:true});
        nav.changed();
    }
    #[test]
    fn scripted_error_borrows_both_actual_fault_rosters_before_recovery(){
        let mut nav=Navigation::default();
        let tile=TileId(0,0);let ticket=Ticket{tile,generation:1};
        assert!(nav.scripted_error().is_none());
        nav.errors.insert(ticket,"injected current World fault".into());
        assert_eq!(nav.scripted_error(),Some(("navigation.errors","injected current World fault")));
        nav.errors.clear();assert!(nav.scripted_error().is_none());
        let index=payload(tile,false).world.index.clone();
        nav.reconcile_metadata(index,1,&[tile]).unwrap();
        nav.metadata.world_failed(tile,"injected current metadata fault");
        assert_eq!(nav.scripted_error(),Some(("navigation.metadata.errors","injected current metadata fault")));
        nav.metadata.clear_error(tile);assert!(nav.scripted_error().is_none());
    }
    use sop_world::{
        HeightGrid, MapIndex, Mesh, TileMetadata,
        bounded::{Tile, World},
        navigation::Input,
        streaming::{Budget, Demand, TileId},
    };
    use std::sync::Arc;
    pub(crate) fn payload(id: TileId, bad_walk: bool) -> PreparedTile {
        let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[20,10],"origin":[0,0],"tile":10,"cols":2,"rows":1,"tiles":[[0,0,0],[1,0,0]],"terrain":{"n":2,"step":10}}"#).unwrap());
        let x = id.0 as f64 * 10.;
        let metadata_bytes = serde_json::json!({"i":id.0,"j":id.1,"box":[x,0.,x+10.,10.]})
            .to_string();
        let metadata = TileMetadata::decode(metadata_bytes.as_bytes(), &index, id.0, id.1).unwrap();
        let world = World::streamed_tile(
            index,
            Tile {
                metadata,
                grid: HeightGrid {
                    n: 2,
                    step: 10.,
                    heights: vec![0.; 4],
                    labels: None,
                },
            },
            Mesh::default(),
            0,
            0,
        )
        .unwrap();
        let edge: sop_core::network::RawStreetEdge=serde_json::from_value(serde_json::json!({"id":"shared","u":"a","v":"b","hw":"residential","pts":[[0,0],[9,0]],"width":4})).unwrap();
        let mut walk = edge.clone();
        if bad_walk {
            walk.pts.clear();
        }
        let world_pin = sop_world::tile_job::WorldPin::prepare(&world, metadata_bytes.len()).unwrap();
        PreparedTile {
            close:Arc::new(Vec::new()),
            shell: Ok(None),
            shell_requested: false,ground_relief: Ok(None),
            deferred_land:None,land_use:Ok(None),mapped_fences:Ok(None),static_tram:Ok(None),lamp_rails:Ok(None),chimney_smoke:None,
            world_pin,
            bins: Ok(None),
            benches:Ok(None),
            physics: Ok(None),
            bin_catalogue: None,
            world: Arc::new(world),
            source_digest: [0; 32],
            chunks: Arc::new(Vec::new()),
            facades: None,
            facade_chunks: Vec::new(),
            facade_error: None,
            navigation: Ok(Input {
                drive: vec![edge],
                walk: vec![walk],
            }),
            parking: Err("parking inputs absent from navigation fixture".into()),
            sound: Err("fixture has no effective source context".into()),
            wires: Err(sop_world::native_wires::Error::UnreadySolids),
            source_context: None,
            cpu_budget_bytes: 1,
            encoded_bytes: 1,
        }
    }
    fn metadata_bytes(id: TileId) -> Vec<u8> {
        let p = payload(id, false);
        let input = p.navigation.as_ref().unwrap();
        serde_json::to_vec(&serde_json::json!({"i":id.0,"j":id.1,"box":p.world.tiles[0].metadata.r#box,"drive":input.drive,"walk":input.walk})).unwrap()
    }
    #[test]
    fn sealed_population_holds_topology_but_not_world_retirement_and_acknowledges_owned_metadata(){
        eprintln!("actual city topology hold fixed bytes={}",std::mem::size_of::<CityHold>()+CITY_WORLD_RECEIPTS*std::mem::size_of::<TileId>());
        let mut c=cache();c.reconcile([demand(0)]).unwrap();let t=c.requests()[0];let p=payload(t.tile,false);let index=p.world.index.clone();let weak=Arc::downgrade(&p.world);c.finish(t,Ok((p,1)));
        let mut nav=Navigation::default();nav.queue(t);nav.install_next(&c);nav.reconcile_metadata(index.clone(),5,&[TileId(1,0)]).unwrap();let work=nav.next_metadata_work().unwrap().unwrap();
        let graph=nav.drive.edges().len();let revision=nav.revision();nav.hold_city((5,7)).unwrap();
        for old in c.reconcile([]).unwrap(){nav.retire(old);}
        assert!(weak.upgrade().is_none(),"held topology cannot retain rendered World");assert_eq!(nav.drive.edges().len(),graph);assert_eq!(nav.revision(),revision);
        assert_eq!(nav.complete_metadata(work.prepare(metadata_bytes(TileId(1,0)))).unwrap(),MetadataCompletion::Deferred);assert_eq!(nav.pending_metadata_jobs(),1);assert!(nav.next_metadata_work().unwrap().is_none());
        assert!(nav.release_city((6,7)).is_err());assert_eq!(nav.drive.edges().len(),graph);
        nav.release_city((5,7)).unwrap();assert_eq!(nav.pending_metadata_jobs(),0);assert!(!nav.tiles.contains_key(&TileId(0,0)));assert!(nav.metadata_ready());assert!(nav.revision()>revision);
        // A cancelled owned completion drops data/work before acknowledging its
        // slot; it never installs an old epoch's result into another prefix.
        nav.reconcile_metadata(index,6,&[TileId(0,0)]).unwrap();let work=nav.next_metadata_work().unwrap().unwrap();nav.hold_city((6,8)).unwrap();assert_eq!(nav.complete_metadata(work.prepare(metadata_bytes(TileId(0,0)))).unwrap(),MetadataCompletion::Deferred);
        nav.cancel_city();assert_eq!(nav.pending_metadata_jobs(),0);assert!(nav.city_hold.finished.is_none());assert!(!nav.tiles.contains_key(&TileId(0,0)));assert!(nav.release_city((6,8)).is_err());
    }
    #[test]
    fn load_now_excludes_optional_walk_edges_in_both_completion_orders() {
        for reverse in [false,true] {
            let mut cache=cache();
            cache.reconcile([demand(0),demand(1)]).unwrap();
            let mut tickets=cache.requests();
            if reverse {tickets.reverse();}
            let mut nav=Navigation::default();
            let homes=[TileId(0,0)];
            let mut installed=false;
            for ticket in tickets {
                let mut p=payload(ticket.tile,false);
                if ticket.tile.0==1 {
                    p.navigation.as_mut().unwrap().walk[0].id="optional".into();
                }
                cache.finish(ticket,Ok((p,1)));
                nav.queue(ticket);
                assert!(!nav.owns_world(ticket));
                nav.install_next(&cache);
                assert!(nav.owns_world(ticket));
                installed |= ticket.tile==homes[0];
                assert_eq!(nav.constructor_walk(&homes).unwrap().1.len(),usize::from(installed));
            }
            assert_eq!(nav.walk.edges().len(),2);
            let (_credit,edges)=nav.constructor_walk(&homes).unwrap();
            let edge=&edges[0];
            assert_eq!(edge.raw().id,"shared");
            assert_eq!(nav.constructor_walk(&[TileId(0,0),TileId(1,0)]).unwrap().1.len(),2);
        }
    }
    #[test]
    fn metadata_and_world_share_one_receipt_through_real_cache_generations_and_retirement() {
        let mut cache = cache();
        cache.reconcile([demand(0)]).unwrap();
        let ticket = cache.requests()[0];
        let p = payload(ticket.tile, false);
        let index = p.world.index.clone();
        let world = Arc::downgrade(&p.world);
        cache.finish(ticket, Ok((p, 1)));
        let mut nav = Navigation::default();
        nav.queue(ticket);
        nav.install_next(&cache);
        let held = nav.drive.edges()[0].clone();
        assert_eq!(held.refs(), 1);
        nav.reconcile_metadata(index.clone(), 1, &[ticket.tile])
            .unwrap();
        assert!(nav.metadata_ready());
        assert!(nav.next_metadata_work().unwrap().is_none());
        for t in cache.reconcile([]).unwrap() {
            nav.retire(t);
        }
        assert!(
            world.upgrade().is_none(),
            "metadata retained a rendered World"
        );
        assert!(Arc::ptr_eq(&held, &nav.drive.edges()[0]));
        assert_eq!(nav.retired_revision,0,"retained metadata receipt cannot revoke a Way");
        assert_eq!(held.refs(), 1);
        cache.reconcile([demand(0)]).unwrap();
        let fresh = cache.requests()[0];
        let mut p = payload(fresh.tile, false);
        Arc::get_mut(&mut p.world).unwrap().index = index.clone();
        cache.finish(fresh, Ok((p, 1)));
        nav.queue(fresh);
        nav.install_next(&cache);
        assert_eq!(nav.receipts.len(), 1);
        assert!(nav.receipts.contains_key(&fresh));
        assert!(Arc::ptr_eq(&held, &nav.drive.edges()[0]));
        assert_eq!(held.refs(), 1, "same source tile registered twice");
        nav.reconcile_metadata(index, 1, &[]).unwrap();
        assert_eq!(held.refs(), 1);
        for t in cache.reconcile([]).unwrap() {
            nav.retire(t);
        }
        assert!(nav.drive.edges().is_empty());
        assert_eq!(nav.retired_revision,nav.revision);
        assert!(nav.retired_revision>0);
        let before = nav.budget.usage().bytes;
        drop(held);
        assert!(
            nav.budget.usage().bytes < before,
            "retired edge escaped shared accounting"
        );
    }
    #[allow(dead_code,reason="Actual directions carrier invokes this owned metadata fixture")]
    pub(crate) fn police_metadata_worker_directions_check(
        mut query:impl FnMut(&Navigation,&Coverage,sop_core::routing::Driver,sop_core::network::Point)->bool,
    ){
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index=Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let id=TileId(53,58);let raw=std::fs::read(root.join("tiles/53_58.json")).unwrap();
        let input=Input::prepare_metadata_bounded(&index,id,&raw,&||false,metadata::WORKER_BYTES).unwrap();
        let expected=metadata::fingerprint(&input).unwrap();
        assert!(Input::prepare_metadata_bounded(&index,id,&raw,&||false,1).is_err());
        let mut nav=Navigation::default();let batches=nav.add_input(input).unwrap();
        nav.tiles.insert(id,TileReceipt{built_up:None,name_bounds:TileReceipt::name_bounds(&batches),batches,fingerprint:expected,index:index.clone(),worlds:0,metadata:true});
        let raw_edge=nav.drive.edges().iter().find(|e|e.path().length()>10.).unwrap();
        let a=raw_edge.path().at(2.);let b=raw_edge.path().at(8.);let from=sop_core::routing::Driver{x:a.x,y:a.y,h:a.ang};let goal=[b.x,b.y];
        let coverage=Coverage::new(&index);
        let mut around=NearbyTiles::new(16).unwrap();coverage.around([from.x,from.y],200.,&mut around).unwrap();
        for &(_,tile) in around.entries(){if nav.tiles.contains_key(&tile){continue}let bytes=std::fs::read(root.join(format!("tiles/{}_{}.json",tile.0,tile.1))).unwrap();let input=Input::prepare_metadata_bounded(&index,tile,&bytes,&||false,metadata::WORKER_BYTES).unwrap();let fingerprint=metadata::fingerprint(&input).unwrap();let batches=nav.add_input(input).unwrap();nav.tiles.insert(tile,TileReceipt{built_up:None,name_bounds:TileReceipt::name_bounds(&batches),batches,fingerprint,index:index.clone(),worlds:0,metadata:true});}
        // Existing real retained consumers plus ONE actual metadata worker.
        let other=index.tiles.iter().map(|t|TileId(i32::try_from(t[0]).unwrap(),i32::try_from(t[1]).unwrap())).find(|t|!nav.tiles.contains_key(t)).unwrap();nav.reconcile_metadata(index,1,&[id,other]).unwrap();
        let work=nav.next_metadata_work().unwrap().unwrap();
        let existing=nav.budget.reserve_memory(nav.budget.limits().bytes-nav.budget.usage().bytes-34*1024*1024).unwrap();
        let extra=nav.budget.reserve_memory(32*1024*1024).unwrap();
        assert!(query(&nav,&coverage,from,goal),"actual route obligations fit the remaining2MiB");
        let before=nav.budget.usage();let revision=nav.revision;
        let exhausted=nav.budget.reserve_memory(nav.budget.limits().bytes-before.bytes).unwrap();
        assert!(!query(&nav,&coverage,from,goal));
        assert_eq!(nav.budget.usage().bytes,nav.budget.limits().bytes);
        assert_eq!((nav.budget.usage().edges,nav.budget.usage().points,nav.budget.usage().references,nav.revision),(before.edges,before.points,before.references,revision));
        drop(exhausted);assert_eq!(nav.budget.usage().bytes,before.bytes);
        assert!(query(&nav,&coverage,from,goal));
        drop(extra);
        assert!(query(&nav,&coverage,from,goal));
        assert!(nav.budget.usage().bytes<=128*1024*1024);
        nav.cancel_metadata();assert_eq!(nav.complete_metadata(work.fetch_failed("actual cancelled fetch")).unwrap(),MetadataCompletion::Cancelled);
        drop(existing);
        println!("actual53_58 decoded input/fingerprint verified; bounded worker {}B",metadata::WORKER_BYTES);
    }
    #[test]
    fn metadata_work_world_race_cancel_failure_and_budget_are_owned_and_bounded() {
        let index = payload(TileId(0, 0), false).world.index.clone();
        let mut nav = Navigation::default();
        nav.reconcile_metadata(index.clone(), 1, &[TileId(0, 0)])
            .unwrap();
        let block = nav.budget.reserve_memory(nav.budget.limits().bytes-nav.budget.usage().bytes-metadata::WORKER_BYTES/2).unwrap();
        assert!(nav.next_metadata_work().unwrap().is_none());
        assert!(!nav.metadata_ready());
        drop(block);
        let work = nav.next_metadata_work().unwrap().unwrap();
        assert_eq!(work.path(), "tiles/0_0.json");
        assert_eq!(work.read_limit(), sop_world::navigation::METADATA_BYTES);
        let key = work.key();
        let cancel = work.cancel_flag();
        nav.reconcile_metadata(index.clone(), 2, &[TileId(1, 0)])
            .unwrap();
        assert!(cancel.load(std::sync::atomic::Ordering::Acquire));
        assert_eq!(nav.pending_metadata_jobs(), 1);
        assert!(nav.next_metadata_work().unwrap().is_none());
        assert_eq!(
            nav.complete_metadata(work.prepare(metadata_bytes(TileId(0, 0))))
                .unwrap(),
            MetadataCompletion::Cancelled
        );
        assert!(nav.drive.edges().is_empty());
        let work = nav.next_metadata_work().unwrap().unwrap();
        let newkey = work.key();
        assert_eq!(
            nav.metadata_worker_failed(key, "late old panic").unwrap(),
            MetadataCompletion::Stale
        );
        assert_eq!(nav.pending_metadata_jobs(), 1);
        drop(work);
        assert_eq!(
            nav.metadata_worker_failed(newkey, "actual joined panic")
                .unwrap(),
            MetadataCompletion::Failed
        );
        assert!(!nav.metadata_ready());
        assert!(nav.next_metadata_work().unwrap().is_none());
        nav.reconcile_metadata(index.clone(), 3, &[TileId(1, 0)])
            .unwrap();
        let work = nav.next_metadata_work().unwrap().unwrap();
        assert_eq!(
            nav.complete_metadata(work.prepare(metadata_bytes(TileId(1, 0))))
                .unwrap(),
            MetadataCompletion::Installed
        );
        assert!(nav.metadata_ready());
        assert_eq!(nav.drive.edges().len(), 1);
        // A subsequent World completion adopts the already-ready tile batch.
        let mut c = cache();
        c.reconcile([demand(1)]).unwrap();
        let t = c.requests()[0];
        let mut p = payload(t.tile, false);
        Arc::get_mut(&mut p.world).unwrap().index = index.clone();
        c.finish(t, Ok((p, 1)));
        nav.queue(t);
        nav.install_next(&c);
        assert!(nav.errors.is_empty());
        assert_eq!(nav.drive.edges()[0].refs(), 1);
        assert_eq!(nav.tiles.len(), 1);
        assert_eq!(nav.pending_metadata_jobs(), 0);
        nav.reconcile_metadata(index, 4, &[t.tile, TileId(0, 0)]).unwrap();
        let pending = nav.next_metadata_work().unwrap().unwrap();
        nav.hold_city((1, 1)).unwrap();
        nav.withdraw_metadata();
        assert!(pending.cancel_flag().load(std::sync::atomic::Ordering::Acquire));
        assert!(nav.tiles[&t.tile].metadata);
        nav.release_city((1, 1)).unwrap();
        assert!(!nav.tiles[&t.tile].metadata);
        assert_eq!(nav.drive.edges().len(), 1);
        assert!(nav.metadata_ready());
        assert_eq!(nav.complete_metadata(pending.prepare(metadata_bytes(TileId(0, 0)))).unwrap(), MetadataCompletion::Cancelled);
        assert_eq!(nav.pending_metadata_jobs(), 0);
    }
    #[test]
    fn pending_metadata_world_race_preserves_source_owner_and_rejects_mismatches() {
        let mut c = cache();
        c.reconcile([demand(0)]).unwrap();
        let ticket = c.requests()[0];
        let p = payload(ticket.tile, false);
        let index = p.world.index.clone();
        let foreign = payload(ticket.tile, false).world.index.clone();
        let mut nav = Navigation::default();
        nav.reconcile_metadata(index.clone(), 1, &[ticket.tile])
            .unwrap();
        let work = nav.next_metadata_work().unwrap().unwrap();
        assert!(nav.reconcile_metadata(foreign, 1, &[ticket.tile]).is_err());
        assert!(
            nav.reconcile_metadata(index.clone(), 1, &[TileId(9, 9)])
                .is_err()
        );
        assert_eq!(nav.pending_metadata_jobs(), 1);
        assert!(
            !work
                .cancel_flag()
                .load(std::sync::atomic::Ordering::Acquire)
        );
        c.finish(ticket, Ok((p, 1)));
        nav.queue(ticket);
        nav.install_next(&c);
        let edge = nav.drive.edges()[0].clone();
        assert!(nav.metadata_ready());
        for ticket in c.reconcile([]).unwrap() {
            nav.retire(ticket);
        }
        assert_eq!(
            edge.refs(),
            1,
            "pending demand lost the authoritative World batch"
        );
        assert_eq!(
            nav.complete_metadata(work.prepare(metadata_bytes(TileId(0, 0))))
                .unwrap(),
            MetadataCompletion::Installed
        );
        assert!(Arc::ptr_eq(&edge, &nav.drive.edges()[0]));
        assert_eq!(edge.refs(), 1);

        // A later actual World cannot silently join a different source input.
        c.reconcile([demand(0)]).unwrap();
        let t = c.requests()[0];
        let mut changed = payload(t.tile, false);
        Arc::get_mut(&mut changed.world).unwrap().index = index.clone();
        changed.navigation.as_mut().unwrap().drive[0].width = 6.;
        c.finish(t, Ok((changed, 1)));
        nav.queue(t);
        nav.install_next(&c);
        assert!(!nav.metadata_ready());
        assert!(nav.errors.contains_key(&t));
        assert!(nav.receipt(t.tile).is_none());
        assert_eq!(edge.refs(), 0);
        assert!(
            nav.next_metadata_work().unwrap().is_none(),
            "source failure retried without an explicit new demand epoch"
        );
        nav.reconcile_metadata(index, 2, &[]).unwrap();
        assert!(nav.metadata_ready(), "empty demand is complete");
    }
    #[test]
    fn redundant_metadata_io_failure_does_not_hide_authoritative_world() {
        for panic in [false, true] {
            let mut c = cache();
            c.reconcile([demand(0)]).unwrap();
            let t = c.requests()[0];
            let p = payload(t.tile, false);
            let mut nav = Navigation::default();
            nav.reconcile_metadata(p.world.index.clone(), 1, &[t.tile])
                .unwrap();
            let work = nav.next_metadata_work().unwrap().unwrap();
            let key = work.key();
            c.finish(t, Ok((p, 1)));
            nav.queue(t);
            nav.install_next(&c);
            let result = if panic {
                drop(work);
                nav.metadata_worker_failed(key, "redundant joined IO panic")
                    .unwrap()
            } else {
                nav.complete_metadata(work.fetch_failed("redundant IO failure"))
                    .unwrap()
            };
            assert_eq!(result, MetadataCompletion::Installed);
            assert_eq!(nav.pending_metadata_jobs(), 0);
            assert!(nav.metadata_ready());
            assert_eq!(nav.drive.edges()[0].refs(), 1);
        }
        let mut c = cache();
        c.reconcile([demand(0)]).unwrap();
        let t = c.requests()[0];
        let p = payload(t.tile, true);
        let mut nav = Navigation::default();
        nav.reconcile_metadata(p.world.index.clone(), 1, &[t.tile])
            .unwrap();
        let work = nav.next_metadata_work().unwrap().unwrap();
        c.finish(t, Ok((p, 1)));
        nav.queue(t);
        nav.install_next(&c);
        assert_eq!(
            nav.complete_metadata(work.prepare(metadata_bytes(t.tile)))
                .unwrap(),
            MetadataCompletion::Failed
        );
        assert!(!nav.metadata_ready());
        assert!(
            nav.drive.edges().is_empty(),
            "late metadata replaced a refused authoritative source input"
        );
    }
    fn cache() -> Cache<PreparedTile> {
        Cache::new(Budget {
            tiles: 2,
            jobs: 2,
            cpu_bytes: 1024,
            gpu_bytes: 1024,
        })
        .unwrap()
    }
    fn demand(i: u32) -> Demand {
        Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(i32::try_from(i).unwrap(), 0),
            priority: i as u64,
            required: true,
        }
    }
    #[test]
    fn replacement_preserves_exact_navigation_only() {
        for mode in ["same", "changed", "foreign", "held"] {
            let mut cache = cache();
            cache.reconcile([demand(0)]).unwrap();
            let old = cache.requests()[0];
            assert!(cache.finish(old, Ok((payload(old.tile, false), 1))));
            let mut nav = Navigation::default();
            nav.queue(old);
            nav.install_next(&cache);
            let edge = nav.walk.edges()[0].clone();
            let revision = nav.revision();
            let mut saved = None;
            let retired = cache.reconcile_fenced_with_retirement([], &[], 8, |_, row| {
                saved = row.payload;
            }).unwrap();
            drop(retired);
            cache.reconcile([demand(0)]).unwrap();
            let next = cache.requests()[0];
            let mut p = saved.unwrap();
            if mode == "changed" { p.navigation.as_mut().unwrap().walk[0].id = "changed".into(); }
            if mode == "foreign" { p = payload(next.tile, false); }
            if mode == "held" { nav.hold_city((1, 2)).unwrap(); }
            assert!(!nav.transfer_world(old, next, &cache));
            assert!(cache.finish(next, Ok((p, 1))));
            let same = mode == "same";
            assert_eq!(nav.transfer_world(old, next, &cache), same);
            assert_eq!(nav.owns_world(next), same);
            assert_eq!(nav.owns_world(old), !same);
            assert_eq!(nav.revision(), revision + u64::from(same));
            assert!(Arc::ptr_eq(&edge, &nav.walk.edges()[0]));
            assert!(!nav.transfer_world(old, next, &cache));
            if mode == "held" { nav.cancel_city(); }
            nav.retire(old);
            assert_eq!(nav.walk.edges().len(), usize::from(same));
            nav.retire(next);
            assert!(nav.walk.edges().is_empty());
        }
    }

    #[test]
    fn cpu_tile_generations_keep_receipts_across_device_reset_and_charge_retired_edges() {
        let mut cache = cache();
        cache.reconcile([demand(0), demand(1)]).unwrap();
        let tickets = cache.requests();
        let mut nav = Navigation::default();
        // Deliberately reverse completion order, then install once per call.
        for &t in tickets.iter().rev() {
            assert!(cache.finish(t, Ok((payload(t.tile, false), 1))));
            nav.queue(t);
        }
        nav.install_next(&cache);
        assert_eq!(nav.receipts.len(), 1);
        assert_eq!(nav.receipts.keys().next(), tickets.last());
        nav.install_next(&cache);
        assert_eq!(nav.receipts.len(), 2);
        let held = nav.drive.edges()[0].clone();
        assert_eq!(held.refs(), 2);
        cache.reset_render();
        nav.queue(tickets[0]);
        nav.install_next(&cache);
        assert_eq!(
            held.refs(),
            2,
            "surface reset duplicated graph registration"
        );
        for t in cache.reconcile([demand(0)]).unwrap() {
            nav.retire(t);
        }
        assert_eq!(held.refs(), 1);
        assert_eq!(nav.receipts.len(), 1);
        for t in cache.reconcile([]).unwrap() {
            nav.retire(t);
        }
        assert!(nav.drive.edges().is_empty() && nav.walk.edges().is_empty());
        assert!(
            nav.budget.usage().edges > 0,
            "retired actor edge escaped accounting"
        );
        drop(held);
        assert_eq!(nav.budget.usage().bytes,std::mem::size_of::<CityHold>()+CITY_WORLD_RECEIPTS*std::mem::size_of::<TileId>(),"only the actual preallocated city hold owner remains");
        cache.reconcile([demand(0)]).unwrap();
        let fresh = cache.requests()[0];
        assert_ne!(fresh, tickets[0]);
        assert!(cache.finish(fresh, Ok((payload(fresh.tile, false), 1))));
        nav.queue(tickets[0]);
        nav.queue(fresh);
        nav.install_next(&cache);
        assert!(nav.receipts.is_empty());
        nav.install_next(&cache);
        assert_eq!(nav.receipts.len(), 1);
    }
    #[test]
    fn bus_preflight_validates_the_same_roads_without_retaining_edges() {
        let index = payload(TileId(0,0),false).world.index.clone();
        let coverage = Coverage::new(&index);
        let mut nearby = NearbyTiles::new(128).unwrap();
        let mut cache = cache();
        cache.reconcile([demand(0),demand(1)]).unwrap();
        let mut nav = Navigation::default();
        for ticket in cache.requests() {
            cache.finish(ticket,Ok((payload(ticket.tile,false),1)));
            nav.queue(ticket);
            nav.install_next(&cache);
        }
        let at = [5.,5.];
        let first = &nav.drive.edges()[0];
        let refs = Arc::strong_count(first);
        // This two-tile fixture uses 10 m tiles. Preserve the 128-entry
        // coverage guard before testing both streets at its own scale.
        assert!(nav.preflight_traffic_edges(&coverage,at,330.,&mut nearby).is_err());
        let count = nav.preflight_traffic_edges(&coverage,at,10.,&mut nearby).unwrap();
        assert_eq!(Arc::strong_count(first),refs);
        let edges = nav.traffic_edges_within(&coverage,at,10.,&mut nearby).unwrap();
        assert_eq!(edges.len(),count);
        assert!(count>=2);
        assert!(Arc::strong_count(first)>refs);
        drop(edges);
        assert_eq!(Arc::strong_count(first),refs);
        for ticket in cache.reconcile([]).unwrap() { nav.retire(ticket); }
        assert!(nav.preflight_traffic_edges(&coverage,at,10.,&mut nearby).is_err());
    }
    #[test]
    fn minimap_reads_only_known_receipts_without_retaining_edges() {
        let index = payload(TileId(0, 0), false).world.index.clone();
        let coverage = Coverage::new(&index);
        let mut nearby = NearbyTiles::new(4096).unwrap();
        let mut cache = cache();
        cache.reconcile([demand(0)]).unwrap();
        let ticket = cache.requests()[0];
        cache.finish(ticket, Ok((payload(ticket.tile, false), 1)));
        let mut nav = Navigation::default();
        nav.queue(ticket);
        nav.install_next(&cache);
        let refs = std::sync::Arc::strong_count(&nav.drive.edges()[0]);
        let mut received = Vec::new();
        let result = nav
            .minimap_edges(&coverage, [5., 5.], 100., &mut nearby, |edge| {
                received.push(edge.serial());
                Ok(())
            })
            .unwrap();
        assert_eq!((result.known_tiles, result.missing_tiles), (1, 1));
        assert_eq!(
            received,
            nav.drive
                .edges()
                .iter()
                .map(|e| e.serial())
                .collect::<Vec<_>>()
        );
        assert_eq!(std::sync::Arc::strong_count(&nav.drive.edges()[0]), refs);
        nav.retire(ticket);
        let result = nav
            .minimap_edges(&coverage, [5., 5.], 100., &mut nearby, |_| {
                panic!("retired receipt exposed")
            })
            .unwrap();
        assert_eq!((result.known_tiles, result.missing_tiles), (0, 2));
    }
    #[test]
    fn bad_walk_rolls_back_drive_without_hiding_ready_collision() {
        let mut cache = cache();
        cache.reconcile([demand(0)]).unwrap();
        let t = cache.requests()[0];
        assert!(cache.finish(t, Ok((payload(t.tile, true), 1))));
        let world = cache.resident(t.tile).unwrap().payload.as_ref().unwrap().world.clone();
        let collision = || {
            let r = cache.resident(t.tile).unwrap();
            assert_eq!(r.ticket, t);
            assert_eq!(r.readiness, sop_world::streaming::Readiness::Collision);
            assert_eq!((r.cpu_bytes, r.gpu_bytes), (1, 0));
            assert!(r.error.is_none());
            assert!(Arc::ptr_eq(&r.payload.as_ref().unwrap().world, &world));
            let counts = cache.counts();
            assert_eq!((counts.collision_ready, counts.failed, counts.pending_jobs), (1, 0, 0));
        };
        let mut nav = Navigation::default();
        // The ledger observer retains no reservation. Navigation's prepaid
        // hold table stays alive until Navigation itself is dropped.
        let ledger = nav.budget.clone();
        let usage = |budget: &GraphBudget| {
            let u = budget.usage();
            (u.edges, u.points, u.bytes, u.references)
        };
        let baseline = usage(&ledger);
        assert!(nav.city_hold.stamp.is_none() && nav.city_hold.retired.is_empty()
            && nav.city_hold.finished.is_none());
        let hold_bytes = std::mem::size_of::<CityHold>()
            + nav.city_hold.retired.capacity() * std::mem::size_of::<TileId>();
        assert_eq!(nav.city_hold._memory.bytes(), hold_bytes,
            "the actual preallocated hold table remains fully funded");
        assert_eq!(baseline, (0, 0, hold_bytes, 0));
        collision();
        nav.queue(t);
        for attempt in 0..2 {
            nav.install_next(&cache);
            assert!(nav.errors.contains_key(&t));
            assert!(nav.drive.edges().is_empty() && nav.walk.edges().is_empty());
            assert!(nav.receipts.is_empty() && nav.tiles.is_empty());
            assert!(nav.pending.is_empty() && nav.queued.is_empty());
            assert_eq!(usage(&ledger), baseline,
                "failed Walk returns Drive and staging credit on every attempt");
            collision();
            if attempt == 0 {
                nav.retry();
                assert!(nav.errors.is_empty());
                assert_eq!(nav.pending.front(), Some(&t));
                assert!(nav.queued.contains(&t));
                assert_eq!(usage(&ledger), baseline);
            }
        }
        nav.retire(t);
        assert!(nav.errors.is_empty());
        assert!(nav.receipts.is_empty() && nav.tiles.is_empty());
        assert_eq!(usage(&ledger), baseline);
        collision();
        drop(nav);
        assert_eq!(usage(&ledger), (0, 0, 0, 0),
            "last Navigation owner returns the prepaid hold and every rollback lease");
        collision();
        eprintln!("bad-Walk rollback retained only idle hold {baseline:?} through both attempts; final ledger zero and collision owner unchanged");
    }
}
