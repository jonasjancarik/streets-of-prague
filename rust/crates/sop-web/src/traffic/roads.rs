//! Same-map Source street receipts over the existing shared drive/walk graphs.
//! No terrain, vehicle, ID allocation, movement or replacement graph is made here.
use anyhow::{Context, Result, ensure};
use sop_core::network::{
    DriveBatch, DriveEdge, DriveGraph, GraphBudget, GraphMemory, WalkBatch, WalkGraph,
};
use sop_world::{
    AssetSource, MapIndex,
    navigation::Input,
    streaming::{Coverage, NearbyTiles, TileId},
};
use std::{
    collections::BTreeMap,
    mem::size_of,
    sync::{Arc, Weak},
};
pub const COLD_BYTES: usize = 32 * 1024 * 1024;
pub struct Metadata {
    map: Weak<MapIndex>,
    pub tile: TileId,
    pub digest: [u8; 32],
    pub input: Input,
    pub built_up: Option<sop_world::built_up::Receipt>,
}
impl Metadata {
    pub async fn prepare(
        source: &impl AssetSource,
        index: &Arc<MapIndex>,
        tile: TileId,
        available: usize,
        cancel: &impl Fn() -> bool,
    ) -> Result<Self> {
        ensure!(
            (2 * 512 * 1024..=COLD_BYTES).contains(&available),
            "actual paid traffic metadata recipe"
        );
        ensure!(
            !cancel() && index.contains_tile(tile),
            "traffic metadata current source"
        );
        let raw = source
            .read(&format!("tiles/{}_{}.json", tile.0, tile.1))
            .await?;
        ensure!(
            raw.len() <= 512 * 1024 && !cancel(),
            "traffic metadata bounded original JSON"
        );
        let available = available
            .checked_sub(raw.capacity() + size_of::<Self>())
            .context("traffic metadata remaining cold credit")?;
        let input = Input::prepare_metadata_bounded(index, tile, &raw, cancel, available)?;
        let built_up = sop_world::built_up::Receipt::decode_metadata(
            index,
            tile,
            &raw,
            available
                .checked_sub(input.retained_bytes())
                .context("traffic scalar same cold phase")?,
        )?;
        ensure!(!cancel(), "traffic metadata cancelled");
        Ok(Self {
            map: Arc::downgrade(index),
            tile,
            digest: sop_world::asset_hash::sha256(&raw),
            input,
            built_up,
        })
    }
    pub fn belongs(&self, index: &Arc<MapIndex>) -> bool {
        self.map.ptr_eq(&Arc::downgrade(index)) && index.contains_tile(self.tile)
    }
    pub fn bytes(&self) -> usize {
        size_of::<Self>() + self.input.retained_bytes()
    }
}
struct Row {
    /// Existing immutable append order; not another revision/clock. Candidate
    /// constructors must see the same graph.edges order after metadata replay.
    ordinal:usize,
    digest: [u8; 32],
    drive: DriveBatch,
    walk: WalkBatch,
    built_up: Option<sop_world::built_up::Receipt>,
}
pub struct Edges {
    pub values: Vec<Arc<DriveEdge>>,
    _memory: GraphMemory,
}
pub(super) struct WalkEdges{pub values:Vec<Arc<sop_core::network::WalkEdge>>,_memory:GraphMemory}
pub struct Roads {
    pub drive: DriveGraph,
    pub walk: WalkGraph,
    map: Weak<MapIndex>,
    rows: BTreeMap<TileId, Row>,
    nearby: NearbyTiles,
    maximum: usize,
    _tables: GraphMemory,
}
impl Roads {
    /// Same accepted metadata occurrence order as the Source neighborhood.
    /// No new topology or geometric connector is invented by this selection.
    pub(super) fn walk_candidates(&self,coverage:&Coverage,at:[f64;2],radius:f64)->Result<WalkEdges>{
        let _nearby=self.walk.budget().reserve_memory(NearbyTiles::retained_bytes_bound(self.maximum)?)?;
        let mut nearby=NearbyTiles::new(self.maximum)?;coverage.around(at,radius,&mut nearby)?;
        let count=nearby.entries().iter().try_fold(0usize,|n,(_,tile)|n.checked_add(self.rows.get(tile).context("actual pedestrian graph receipt unavailable")?.walk.edges().len()).context("pedestrian candidate count"))?;
        ensure!(count<=self.walk.budget().limits().candidates,"Source pedestrian candidate ceiling");
        let memory=self.walk.budget().reserve_memory(size_of::<WalkEdges>()+count*size_of::<Arc<sop_core::network::WalkEdge>>())?;
        let mut values=Vec::new();values.try_reserve_exact(count)?;
        for (_,tile) in nearby.entries(){values.extend(self.rows[tile].walk.edges().iter().cloned());}
        Ok(WalkEdges{values,_memory:memory})
    }
    pub(super) fn source_region_ready(&self,coverage:&Coverage,world:&impl sop_core::play::Ground,b:[[f64;2];2])->bool{
        let Some(map)=self.map.upgrade()else{return false;};
        coverage.source_support(b).is_ok_and(|mut tiles|tiles.all(|tile|map.tile_bounds(tile).is_some_and(|b|world.ready((b[0]+b[2])/2.,(b[1]+b[3])/2.))))
    }
    /// Header/node capacity comes from this real already-bounded Source map;
    /// Worlds and actors are still loaded only for the actual required union.
    pub fn new(index: &Arc<MapIndex>, budget: &GraphBudget) -> Result<Self> {
        ensure!(
            index.area == "ujezd" && index.tiles.len() == 25,
            "current authenticated browser Source domain"
        );
        let maximum = index.tiles.len();
        let tables = budget.reserve_memory(
            size_of::<Self>()
                + maximum * (size_of::<Row>() + 160)
                + NearbyTiles::retained_bytes_bound(maximum)?,
        )?;
        Ok(Self {
            drive: DriveGraph::with_budget(budget.clone()),
            walk: WalkGraph::with_budget(budget.clone()),
            map: Arc::downgrade(index),
            rows: BTreeMap::new(),
            nearby: NearbyTiles::new(maximum)?,
            maximum,
            _tables: tables,
        })
    }
    pub fn install(&mut self, index: &Arc<MapIndex>, metadata: Metadata) -> Result<bool> {
        ensure!(
            self.map.ptr_eq(&Arc::downgrade(index)) && metadata.belongs(index),
            "traffic graph actual source owner"
        );
        if let Some(old) = self.rows.get(&metadata.tile) {
            ensure!(
                old.digest == metadata.digest,
                "traffic graph source changed within scene"
            );
            return Ok(false);
        }
        ensure!(
            self.rows.len() < self.maximum,
            "traffic graph admitted map rows"
        );
        let Metadata {
            tile,
            digest,
            input,
            built_up,
            ..
        } = metadata;
        let drive = self.drive.add_batch(input.drive)?;
        let walk = match self.walk.add_batch(input.walk) {
            Ok(w) => w,
            Err(error) => {
                self.drive.release(drive).expect("owning graph rollback");
                return Err(error.into());
            }
        };
        self.rows.insert(
            tile,
            Row {
                ordinal:self.rows.len(),
                digest,
                drive,
                walk,
                built_up,
            },
        );
        Ok(true)
    }
    pub fn missing(&mut self, coverage: &Coverage, at: [f64; 2]) -> Result<Option<TileId>> {
        self.missing_radius(coverage,at,330.)
    }
    pub(super) fn missing_radius(&mut self,coverage:&Coverage,at:[f64;2],radius:f64)->Result<Option<TileId>>{
        coverage.around(at, radius, &mut self.nearby)?;
        Ok(self
            .nearby
            .entries()
            .iter()
            .map(|(_, tile)| *tile)
            .find(|tile| !self.rows.contains_key(tile)))
    }
    /// Same Native traffic_edges order and duplicates, independent of graph
    /// insertion or asynchronous completion order. This scratch is paid first.
    pub fn candidates(&mut self, coverage: &Coverage, at: [f64; 2]) -> Result<Edges> {
        self.candidates_radius(coverage,at,330.)
    }
    pub(super) fn candidates_radius(&mut self,coverage:&Coverage,at:[f64;2],radius:f64)->Result<Edges>{
        coverage.around(at,radius,&mut self.nearby)?;
        let mut count = 0usize;
        for (_, tile) in self.nearby.entries() {
            count = count
                .checked_add(
                    self.rows
                        .get(tile)
                        .context("traffic graph receipt unavailable")?
                        .drive
                        .edges()
                        .len(),
                )
                .context("traffic candidates overflow")?;
        }
        ensure!(
            count <= self.drive.budget().limits().candidates,
            "Source traffic candidate references"
        );
        let memory = self
            .drive
            .budget()
            .reserve_memory(size_of::<Edges>() + count * size_of::<Arc<DriveEdge>>())?;
        let mut values = Vec::new();
        values.try_reserve_exact(count)?;
        for (_, tile) in self.nearby.entries() {
            values.extend(self.rows[tile].drive.edges().iter().cloned());
        }
        Ok(Edges {
            values,
            _memory: memory,
        })
    }
    pub fn seed_candidate(&self, index: &Arc<MapIndex>, target: &mut Roads) -> Result<()> {
        ensure!(
            self.map.ptr_eq(&Arc::downgrade(index)) && target.map.ptr_eq(&self.map),
            "candidate graph same authenticated map"
        );
        ensure!(target.rows.is_empty()&&target.drive.edges().is_empty()&&target.walk.edges().is_empty(),"Source metadata replay requires a fresh candidate graph");
        // The actual admitted domain has25 rows. This bounded scan allocates
        // no sorting/copy table and preserves original accepted duplicates.
        for ordinal in 0..self.rows.len(){
            let (&tile,row)=self.rows.iter().find(|(_,row)|row.ordinal==ordinal).context("Source accepted metadata ordinal absent")?;
            let cost = |e: &sop_core::network::RawStreetEdge| -> Result<usize> {
                let mut n = size_of::<sop_core::network::RawStreetEdge>();
                for x in [&e.id, &e.u, &e.v, &e.hw]
                    .into_iter()
                    .chain(e.name.iter())
                    .chain(e.surface.iter())
                {
                    n = n
                        .checked_add(x.len())
                        .context("candidate graph text overflow")?;
                }
                n = n
                    .checked_add(
                        e.pts.len() * size_of::<[f64; 2]>()
                            + e.levels
                                .as_ref()
                                .map_or(0, |v| v.len() * size_of::<(f64, i32)>())
                            + e.deck
                                .as_ref()
                                .map_or(0, |v| v.len() * size_of::<[f64; 4]>()),
                    )
                    .context("candidate graph payload overflow")?;
                Ok(n)
            };
            let bytes = row
                .drive
                .edges()
                .iter()
                .map(|e| cost(e.raw()))
                .chain(row.walk.edges().iter().map(|e| cost(e.raw())))
                .try_fold(size_of::<Input>(), |n, b| {
                    n.checked_add(b?).context("candidate graph input overflow")
                })?;
            let _copy = target.drive.budget().reserve_memory(bytes)?;
            let mut drive = Vec::new();
            drive.try_reserve_exact(row.drive.edges().len())?;
            for e in row.drive.edges() {
                drive.push(e.raw().clone());
            }
            let mut walk = Vec::new();
            walk.try_reserve_exact(row.walk.edges().len())?;
            for e in row.walk.edges() {
                walk.push(e.raw().clone());
            }
            target.install(
                index,
                Metadata {
                    map: self.map.clone(),
                    tile,
                    digest: row.digest,
                    input: Input { drive, walk },
                    built_up: row.built_up,
                },
            )?;
        }
        ensure!(
            self.drive.edges().len() == target.drive.edges().len()
                && self.walk.edges().len() == target.walk.edges().len()
                && self.drive.edges().iter().zip(target.drive.edges()).all(|(a,b)|a.raw().id==b.raw().id)
                && self.walk.edges().iter().zip(target.walk.edges()).all(|(a,b)|a.raw().id==b.raw().id),
            "Source candidate preserves accepted drive/walk occurrence order"
        );
        Ok(())
    }
    pub fn speed_limit(&mut self, coverage: &Coverage, at: [f64; 2]) -> Result<f64> {
        coverage.around(at, 40., &mut self.nearby)?;
        let mut best = None;
        let mut distance = 40.;
        let mut work = 0usize;
        for (_, tile) in self.nearby.entries() {
            for edge in self
                .rows
                .get(tile)
                .context("actual speed-limit street receipt")?
                .drive
                .edges()
            {
                work = work
                    .checked_add(edge.path().pts().len())
                    .context("actual speed-limit work overflow")?;
                ensure!(work <= 100_000, "actual speed-limit query work");
                let p =
                    sop_core::network::project(edge.path(), at[0], at[1], 0., edge.path().length());
                if p.d < distance {
                    distance = p.d;
                    best = Some(edge.raw());
                }
            }
        }
        Ok(sop_core::lane_assist::speed_limit(best))
    }
    pub fn ready_tiles(&self) -> usize {
        self.rows.len()
    }
    /// Police's actual bounded Ujezd domain. Ordinary Crowd/Traffic constructors
    /// finish their original 380/330m subsets before this extra readiness work.
    pub fn missing_police_domain(&self)->Result<Option<TileId>>{
        let map=self.map.upgrade().context("Police navigation actual map lifetime")?;
        ensure!(map.area=="ujezd"&&map.tiles.len()==25,"Police actual bounded navigation cohort");
        Ok(map.tile_ids().find(|tile|!self.rows.contains_key(tile)))
    }
}

mod police_navigation;
pub use police_navigation::KnownRoads;
