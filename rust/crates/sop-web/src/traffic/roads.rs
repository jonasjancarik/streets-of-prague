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
    _memory:GraphMemory,
}
struct Interest{order:usize,_memory:GraphMemory}
pub struct Edges {
    pub values: Vec<Arc<DriveEdge>>,
    _memory: GraphMemory,
}
pub(super) struct WalkEdges{pub values:Vec<Arc<sop_core::network::WalkEdge>>,_memory:GraphMemory}
pub struct Roads {
    pub drive: DriveGraph,
    pub walk: WalkGraph,
    map: Weak<MapIndex>,
    rows: BTreeMap<TileId, Arc<Row>>,
    nearby: NearbyTiles,
    maximum: usize,
    appended:usize,
    revision:u64,
    interest:BTreeMap<TileId,Arc<Interest>>,
    pub(super) retirement_pending:bool,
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
            matches!(index.area.as_str(),"ujezd"|"praha"),
            "current authenticated browser Source domain"
        );
        // Native Coverage query room, not a global metadata or population cap.
        let maximum = index.tiles.len().min(128);
        let tables = budget.reserve_memory(
            size_of::<Self>()
                + NearbyTiles::retained_bytes_bound(maximum)?,
        )?;
        Ok(Self {
            drive: DriveGraph::with_budget(budget.clone()),
            walk: WalkGraph::with_budget(budget.clone()),
            map: Arc::downgrade(index),
            rows: BTreeMap::new(),
            nearby: NearbyTiles::new(maximum)?,
            maximum,
            appended:0,revision:0,interest:BTreeMap::new(),retirement_pending:false,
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
        let memory=self.drive.budget().reserve_memory(size_of::<Row>()+2*size_of::<usize>()+table_key_bytes::<Arc<Row>>())?;
        let appended=self.appended.checked_add(1).context("Source accepted metadata ordinal overflow")?;
        let revision=self.revision.checked_add(1).context("Source topology revision overflow")?;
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
            Arc::new(Row {
                ordinal:self.appended,
                digest,
                drive,
                walk,
                built_up,
                _memory:memory,
            }),
        );
        self.appended=appended;self.revision=revision;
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
        // Preserve the actual surviving global insertion order even when
        // the first tile which introduced a shared edge has since retired.
        // Temporary original-order receipts seed the same graph; row replay
        // adds only genuine occurrences, then these seed receipts are released.
        let ordered_seed=if self.appended!=self.rows.len(){
        let count=self.drive.edges().len().checked_add(self.walk.edges().len()).context("Source candidate edge count")?;
        let raw_bytes=self.drive.edges().iter().map(|e|metadata_edge_bytes(e.raw()))
            .chain(self.walk.edges().iter().map(|e|metadata_edge_bytes(e.raw())))
            .try_fold(128usize,|sum,n|sum.checked_add(n?).context("Source candidate ordered seed bytes"))?;
        let _seed_copy=target.drive.budget().reserve_memory(raw_bytes.checked_add(count.checked_mul(96).context("Source seed release staging")?).context("Source candidate seed construction")?)?;
        let mut drive=Vec::new();drive.try_reserve_exact(self.drive.edges().len())?;drive.extend(self.drive.edges().iter().map(|e|e.raw().clone()));
        let mut walk=Vec::new();walk.try_reserve_exact(self.walk.edges().len())?;walk.extend(self.walk.edges().iter().map(|e|e.raw().clone()));
        let drive_seed=target.drive.add_batch(drive)?;
        let walk_seed=target.walk.add_batch(walk)?;
        Some((drive_seed,walk_seed,_seed_copy))
        }else{None};
        // Released receipt ordinals may have holes. Select the next actual
        // retained ordinal without sorting by tile or allocating a copy table.
        let mut previous=None;
        for _ in 0..self.rows.len(){
            let (&tile,row)=self.rows.iter().filter(|(_,r)|previous.is_none_or(|p|r.ordinal>p)).min_by_key(|(_,r)|r.ordinal).context("Source accepted metadata ordinal absent")?;
            previous=Some(row.ordinal);
            let bytes = row
                .drive
                .edges()
                .iter()
                .map(|e| metadata_edge_bytes(e.raw()))
                .chain(row.walk.edges().iter().map(|e| metadata_edge_bytes(e.raw())))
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
        if let Some((drive_seed,walk_seed,_seed_copy))=ordered_seed{
            drop(target.drive.release(drive_seed).map_err(|_|anyhow::anyhow!("Source ordered drive seed receipt"))?);
            drop(target.walk.release(walk_seed).map_err(|_|anyhow::anyhow!("Source ordered walk seed receipt"))?);
        }
        target.set_domain((0..self.interest.len()).map(|order|*self.interest.iter().find(|(_,i)|i.order==order).expect("owned interest order").0))?;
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
    pub(super) fn index(&self)->Result<Arc<MapIndex>>{self.map.upgrade().context("actual Source topology map lifetime")}
    pub(crate) fn tile_ready(&self,tile:TileId)->bool{self.rows.contains_key(&tile)}
    pub fn ready_tiles(&self) -> usize {
        self.rows.len()
    }
    /// Same accepted Source cohort, not all tiles in the selected large map.
    pub fn missing_police_domain(&self)->Result<Option<TileId>>{
        let map=self.map.upgrade().context("Police navigation actual map lifetime")?;
        if map.area=="ujezd" { return Ok(map.tile_ids().find(|tile|!self.rows.contains_key(tile))); }
        ensure!(!self.interest.is_empty(),"Police actual local topology interest absent");
        Ok(self.interest.iter().filter(|(tile,_)|!self.rows.contains_key(*tile)).min_by_key(|(_,i)|i.order).map(|(tile,_)|*tile))
    }
    pub fn startup_scope_ready(&self,index:&Arc<MapIndex>,tiles:&[TileId])->Result<bool>{
        ensure!(self.map.ptr_eq(&Arc::downgrade(index)),"foreign Source topology readiness");
        Ok(tiles.iter().all(|tile|self.rows.contains_key(tile)))
    }
    pub fn cold_domain(&mut self,coverage:&Coverage,at:[f64;2])->Result<()> {
        let map=self.map.upgrade().context("Source topology map lifetime")?;
        if map.area=="ujezd" { return self.set_domain(map.tile_ids()); }
        // The same Native local radius; initial380/330 constructors still run
        // first and preserve their own Source occurrence order.
        let _memory=self.drive.budget().reserve_memory(NearbyTiles::retained_bytes_bound(self.maximum)?)?;
        let mut nearby=NearbyTiles::new(self.maximum)?;coverage.around(at,500.,&mut nearby)?;
        self.set_domain(nearby.entries().iter().map(|(_,tile)|*tile))
    }
    pub fn set_domain(&mut self,tiles:impl Clone+Iterator<Item=TileId>)->Result<()> {
        let map=self.map.upgrade().context("Source topology map lifetime")?;
        // The shared Local returns distinct first occurrences. Preserve that
        // order; this shortcut never allocates or changes an accepted receipt.
        if tiles.clone().enumerate().all(|(order,tile)|self.interest.get(&tile).is_some_and(|i|i.order==order))&&tiles.clone().count()==self.interest.len(){return Ok(());}
        let mut next=BTreeMap::new();
        for tile in tiles {
            ensure!(map.contains_tile(tile),"Source topology interest outside actual map");
            if next.contains_key(&tile){continue;}
            let bytes=size_of::<Interest>()+2*size_of::<usize>()+table_key_bytes::<Arc<Interest>>();
            let memory=self.drive.budget().reserve_memory(bytes).with_context(||format!("Source topology interest {tile:?} old={} prepared={} next_row_bytes={bytes} graph_used={}",self.interest.len(),next.len(),self.drive.budget().usage().bytes))?;
            next.insert(tile,Arc::new(Interest{order:next.len(),_memory:memory}));
        }
        self.interest=next;self.retirement_pending=true;Ok(())
    }
    /// Call only outside a sealed Source prefix. Real actor/Way/learned-snapshot
    /// Arcs pin the entire original row, including duplicate occurrences.
    pub fn retire_unborrowed(&mut self)->Result<()> {
        loop {
            let tile=self.rows.iter().find(|(tile,row)|!self.interest.contains_key(*tile)
                &&Arc::strong_count(row)==1
                &&self.drive.batch_unborrowed(&row.drive)
                &&self.walk.batch_unborrowed(&row.walk,self.rows.values().map(|r|&r.walk))).map(|(tile,_)|*tile);
            let Some(tile)=tile else{self.retirement_pending=false;return Ok(());};
            let row=&self.rows[&tile];
            let count=row.drive.edges().len().checked_add(row.walk.edges().len()).context("Source topology release references")?;
            // Existing release produces a Vec of removed Arcs and a serial
            // HashSet while all original rows/edges remain paid.
            let bytes=128+count.checked_mul(96).context("Source topology release staging")?;
            let _release=self.drive.budget().reserve_memory(bytes).with_context(||format!("Source topology retirement {tile:?} references={count} scratch={bytes} graph_used={}",self.drive.budget().usage().bytes))?;
            let revision=self.revision.checked_add(1).context("Source topology revision overflow")?;
            let row=Arc::try_unwrap(self.rows.remove(&tile).expect("actual owned row")).map_err(|_|anyhow::anyhow!("Source metadata receipt still borrowed"))?;
            drop(self.drive.release(row.drive).map_err(|_|anyhow::anyhow!("Source drive receipt release"))?);
            drop(self.walk.release(row.walk).map_err(|_|anyhow::anyhow!("Source walk receipt release"))?);
            self.revision=revision;
        }
    }

}

#[path="roads/police_navigation.rs"]
mod police_navigation;
pub use police_navigation::KnownRoads;

fn metadata_edge_bytes(e:&sop_core::network::RawStreetEdge)->Result<usize>{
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
}

#[cfg(test)]
mod local_tests {
    use super::*;
    fn map()->Arc<MapIndex>{let root=std::env::var_os("SOP_NATIVE_DATA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap())}
    fn edge(id:&str)->sop_core::network::RawStreetEdge{serde_json::from_value(serde_json::json!({"id":id,"u":"u","v":"v","hw":"residential","pts":[[0,0],[12,0]],"width":6})).unwrap()}
    fn metadata(map:&Arc<MapIndex>,tile:TileId,ids:&[&str])->Metadata{Metadata{map:Arc::downgrade(map),tile,digest:[tile.0 as u8;32],input:Input{drive:ids.iter().map(|id|edge(id)).collect(),walk:ids.iter().map(|id|edge(id)).collect()},built_up:None}}
    #[test]
    fn praha_local_receipts_pin_real_leases_and_replay_surviving_global_order(){
        let map=map();let graph=GraphBudget::new(sop_core::network::GraphLimits{bytes:32*1024*1024,..Default::default()});let mut roads=Roads::new(&map,&graph).unwrap();
        let tiles:Vec<_>=map.tile_ids().take(3).collect();
        roads.set_domain(tiles.iter().copied()).unwrap();
        roads.install(&map,metadata(&map,tiles[0],&["shared","gone"])).unwrap();
        roads.install(&map,metadata(&map,tiles[1],&["later","shared"])).unwrap();
        let held=roads.drive.get("gone").unwrap().clone();
        roads.set_domain([tiles[1]].into_iter()).unwrap();roads.retire_unborrowed().unwrap();assert_eq!(roads.ready_tiles(),2);
        drop(held);roads.retire_unborrowed().unwrap();assert_eq!(roads.ready_tiles(),1);
        assert_eq!(roads.drive.edges().iter().map(|e|e.raw().id.as_str()).collect::<Vec<_>>(),["shared","later"]);
        let candidate_graph=GraphBudget::new(sop_core::network::GraphLimits{bytes:32*1024*1024,..Default::default()});let mut candidate=Roads::new(&map,&candidate_graph).unwrap();roads.seed_candidate(&map,&mut candidate).unwrap();
        assert_eq!(candidate.drive.edges().iter().map(|e|e.raw().id.as_str()).collect::<Vec<_>>(),["shared","later"]);
        let foreign=map.clone();assert!(candidate.startup_scope_ready(&foreign,&[tiles[1]]).unwrap());
        let foreign=Arc::new((*map).clone());assert!(candidate.startup_scope_ready(&foreign,&[tiles[1]]).is_err());
        let before=roads.revision();roads.install(&map,metadata(&map,tiles[2],&["third"])).unwrap();assert!(roads.revision()>before);
        assert!(!roads.drive.budget().same_owner(candidate.drive.budget()));
    }
}

/// One largest current std BTree node per actual live key is conservative even
/// for the first under-filled root and insertion splits (not an amortized
/// per-entry claim). Eleven key/value slots, twelve child pointers and128B
/// cover node header/alignment. This pays old+new interest trees before insert.
fn table_key_bytes<T>()->usize{128+11*(size_of::<TileId>()+size_of::<T>())+12*size_of::<usize>()}
