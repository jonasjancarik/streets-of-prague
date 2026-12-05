//! Same-map Source street receipts over the existing shared drive/walk graphs.
//! No terrain, vehicle, ID allocation, movement or replacement graph is made here.
use anyhow::{Context,Result,ensure};
use sop_core::network::{DriveBatch,DriveGraph,GraphBudget,GraphMemory,WalkBatch,WalkGraph,DriveEdge};
use sop_world::{AssetSource,MapIndex,navigation::Input,streaming::{Coverage,NearbyTiles,TileId}};
use std::{collections::BTreeMap,mem::size_of,sync::{Arc,Weak}};
pub const COLD_BYTES:usize=32*1024*1024;
pub struct Metadata{map:Weak<MapIndex>,pub tile:TileId,pub digest:[u8;32],pub input:Input,pub built_up:Option<sop_world::built_up::Receipt>}
impl Metadata{
    pub async fn prepare(source:&impl AssetSource,index:&Arc<MapIndex>,tile:TileId,available:usize,cancel:&impl Fn()->bool)->Result<Self>{
        ensure!(available<=COLD_BYTES&&available>=2*512*1024,"actual paid traffic metadata recipe");
        ensure!(!cancel()&&index.contains_tile(tile),"traffic metadata current source");
        let raw=source.read(&format!("tiles/{}_{}.json",tile.0,tile.1)).await?;
        ensure!(raw.len()<=512*1024&&!cancel(),"traffic metadata bounded original JSON");
        let available=available.checked_sub(raw.capacity()+size_of::<Self>()).context("traffic metadata remaining cold credit")?;
        let input=Input::prepare_metadata_bounded(index,tile,&raw,cancel,available)?;
        let built_up=sop_world::built_up::Receipt::decode_metadata(index,tile,&raw,available.checked_sub(input.retained_bytes()).context("traffic scalar same cold phase")?)?;
        ensure!(!cancel(),"traffic metadata cancelled");
        Ok(Self{map:Arc::downgrade(index),tile,digest:sop_world::asset_hash::sha256(&raw),input,built_up})
    }
    pub fn belongs(&self,index:&Arc<MapIndex>)->bool{self.map.ptr_eq(&Arc::downgrade(index))&&index.contains_tile(self.tile)}
    pub fn bytes(&self)->usize{size_of::<Self>()+self.input.retained_bytes()}
}
struct Row{digest:[u8;32],drive:DriveBatch,walk:WalkBatch,built_up:Option<sop_world::built_up::Receipt>}
pub struct Edges{pub values:Vec<Arc<DriveEdge>>,_memory:GraphMemory}
pub struct Roads{
    pub drive:DriveGraph,pub walk:WalkGraph,
    map:Weak<MapIndex>,rows:BTreeMap<TileId,Row>,nearby:NearbyTiles,
    maximum:usize,_tables:GraphMemory,
}
impl Roads{
    /// Header/node capacity comes from this real already-bounded Source map;
    /// Worlds and actors are still loaded only for the actual required union.
    pub fn new(index:&Arc<MapIndex>,budget:&GraphBudget)->Result<Self>{
        ensure!(index.area=="ujezd"&&index.tiles.len()==25,"current authenticated browser Source domain");
        let maximum=index.tiles.len();
        let tables=budget.reserve_memory(size_of::<Self>()+maximum*(size_of::<Row>()+160)+NearbyTiles::retained_bytes_bound(maximum)?)?;
        Ok(Self{drive:DriveGraph::with_budget(budget.clone()),walk:WalkGraph::with_budget(budget.clone()),map:Arc::downgrade(index),rows:BTreeMap::new(),nearby:NearbyTiles::new(maximum)?,maximum,_tables:tables})
    }
    pub fn has(&self,tile:TileId)->bool{self.rows.contains_key(&tile)}
    pub fn install(&mut self,index:&Arc<MapIndex>,metadata:Metadata)->Result<bool>{
        ensure!(self.map.ptr_eq(&Arc::downgrade(index))&&metadata.belongs(index),"traffic graph actual source owner");
        if let Some(old)=self.rows.get(&metadata.tile){ensure!(old.digest==metadata.digest,"traffic graph source changed within scene");return Ok(false);}
        ensure!(self.rows.len()<self.maximum,"traffic graph admitted map rows");
        let Metadata{tile,digest,input,built_up,..}=metadata;
        let drive=self.drive.add_batch(input.drive)?;
        let walk=match self.walk.add_batch(input.walk){Ok(w)=>w,Err(error)=>{self.drive.release(drive).expect("owning graph rollback");return Err(error.into());}};
        self.rows.insert(tile,Row{digest,drive,walk,built_up});Ok(true)
    }
    pub fn missing(&mut self,coverage:&Coverage,at:[f64;2])->Result<Option<TileId>>{
        coverage.around(at,330.,&mut self.nearby)?;
        Ok(self.nearby.entries().iter().map(|(_,tile)|*tile).find(|tile|!self.rows.contains_key(tile)))
    }
    /// Same Native traffic_edges order and duplicates, independent of graph
    /// insertion or asynchronous completion order. This scratch is paid first.
    pub fn candidates(&mut self,coverage:&Coverage,at:[f64;2])->Result<Edges>{
        coverage.around(at,330.,&mut self.nearby)?;
        let mut count=0usize;
        for(_,tile)in self.nearby.entries(){count=count.checked_add(self.rows.get(tile).context("traffic graph receipt unavailable")?.drive.edges().len()).context("traffic candidates overflow")?;}
        ensure!(count<=self.drive.budget().limits().candidates,"Source traffic candidate references");
        let memory=self.drive.budget().reserve_memory(size_of::<Edges>()+count*size_of::<Arc<DriveEdge>>())?;
        let mut values=Vec::new();values.try_reserve_exact(count)?;
        for(_,tile)in self.nearby.entries(){values.extend(self.rows[tile].drive.edges().iter().cloned());}
        Ok(Edges{values,_memory:memory})
    }
    pub fn ready_tiles(&self)->usize{self.rows.len()}
    pub fn built_up(&self,tile:TileId)->Option<sop_world::built_up::Receipt>{self.rows.get(&tile).and_then(|r|r.built_up)}
    pub fn walk_receipts(&self)->impl Iterator<Item=&WalkBatch>{self.rows.values().map(|r|&r.walk)}
}
