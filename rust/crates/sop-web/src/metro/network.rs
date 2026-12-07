//! Browser adapters for the SAME shared Metro State and World network decoder.
//! Immutable source/geometry is distinct from the current City's density view.
use anyhow::{Context,Result,ensure};
use sop_core::{metro_trip::Network,network::{GraphBudget,GraphMemory,WalkGraph}};
use sop_world::{MapIndex,asset_hash::sha256,metro_markers::Catalogue,models::metro_ride::PreparedMetroRide,streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::Arc};
use crate::native_onfoot_arrival::Density as _;

// Existing per-family decode ceilings plus the bounded encoded read/headers.
// This is one child of the SAME SourceJob/Cache, not another worker allowance.
pub(crate) const ASSET_COLD:usize=sop_world::metro_markers::PREPARATION_BYTES
    +sop_world::models::metro_markers::MAX_CPU_BYTES
    +2*sop_world::metro_network::JSON_LIMIT+4096;
pub(crate) const RIDE_COLD:usize=sop_world::metro_network::STAGING_BYTES;

pub(crate) struct Assets{
    pub source:Arc<crate::native_metro::Prepared>,
    raw:Vec<u8>,
    credit:TemporaryCpu,
}
pub(crate) struct AssetPayload{source:crate::native_metro::Prepared,raw:Vec<u8>}
impl AssetPayload{
    pub async fn prepare(data:&crate::browser::FetchAssets,signal:Option<&wasm_bindgen::JsValue>,index:&Arc<MapIndex>,available:usize,cancel:&impl Fn()->bool)->Result<Self>{
        ensure!(available>=ASSET_COLD,"Metro actual paid catalogue/model cold recipe");
        ensure!(!cancel(),"Metro source preparation cancelled");
        let raw=data.read_limited("metro.json",signal,sop_world::metro_network::JSON_LIMIT,false).await?.context("actual selected-map Metro data")?;
        ensure!(raw.capacity()<=2*sop_world::metro_network::JSON_LIMIT+1024&&!cancel(),"Metro bounded source read");
        let source=crate::native_metro::Prepared::decode(index.clone(),&raw)?;
        ensure!(!cancel()&&source.catalogue.source_hash()==sha256(&raw),"Metro source identity/cancellation");
        Ok(Self{source,raw})
    }
    pub fn publish(self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,mut credit:TemporaryCpu)->Result<Arc<Assets>>{
        ensure!(cache.owns_temporary_cpu(&credit)&&Arc::ptr_eq(self.source.catalogue.index(),index),"Metro assets same Cache/map");
        let bytes=size_of::<Assets>()+size_of::<crate::native_metro::Prepared>()+6*size_of::<usize>()+self.raw.capacity()+self.source.cpu_bytes();
        ensure!(bytes<=credit.bytes(),"Metro actual retained source invoice");credit.shrink_to(bytes)?;
        Ok(Arc::new(Assets{source:Arc::new(self.source),raw:self.raw,credit}))
    }
}
impl Assets{
    pub fn owns(&self,index:&Arc<MapIndex>)->bool{Arc::ptr_eq(self.source.catalogue.index(),index)}
    pub fn bytes(&self)->usize{self.credit.bytes()}
}

impl AssetPayload{
    pub(super) fn source(&self)->&crate::native_metro::Prepared{&self.source}
}

/// Shared pixels are already Cache-paid. This owns only the authenticated
/// arrival view/hash receipt for the current actual WalkGraph.
pub(crate) struct Field{pub density:crate::source::footfall::ArrivalDensity,hashes:([u8;32],[u8;32]),bytes:usize}
impl Field{
    pub fn new(source:&crate::source::footfall::Prepared,index:&Arc<MapIndex>,graph:&WalkGraph)->Result<Self>{
        Ok(Self{density:source.arrival(index,graph)?,hashes:source.hashes(),bytes:source.bytes()})
    }
    pub fn hashes(&self)->([u8;32],[u8;32]){self.hashes}
    pub fn owns(&self,index:&Arc<MapIndex>,graph:&WalkGraph)->bool{self.density.owns(index,graph)}
}
impl crate::native_onfoot_arrival::Density for Field{
    fn owns(&self,index:&Arc<MapIndex>,graph:&WalkGraph)->bool{Field::owns(self,index,graph)}
    fn pull(&self,index:&Arc<MapIndex>,graph:&WalkGraph,edge:&sop_core::network::WalkEdge)->Result<f64,sop_core::network::NetworkError>{self.density.pull(index,graph,edge)}
}

pub(crate) struct Prepared{
    pub catalogue:Arc<Catalogue>,
    pub footfall:Field,
    pub network:Arc<Network>,
    pub geometry:Arc<PreparedMetroRide>,
    pub assets:Arc<Assets>,
    // The true32MiB Cache credit remains alive for every escaping Graph owner.
    header:GraphMemory,
    graph_credit:Arc<TemporaryCpu>,
}
impl Prepared{
    #[allow(clippy::too_many_arguments,reason="Actual Cache/source/density/map/Graph/credit and cold cancellation receipts")]
    pub fn prepare(assets:Arc<Assets>,footfall:Field,index:&Arc<MapIndex>,budget:&GraphBudget,graph_credit:Arc<TemporaryCpu>,available:usize,cancel:&impl Fn()->bool)->Result<Arc<Self>>{
        ensure!(available>=RIDE_COLD,"Metro actual paid cold recipe");
        ensure!(assets.owns(index),"Metro same source/map");
        // Field and Graph credit are minted together by the actual current
        // City borrow before export. Publication rechecks that exact WalkGraph.
        let header=budget.reserve_memory(size_of::<Self>()+2*size_of::<usize>())?;
        let (network,geometry)=sop_world::metro_network::decode(&assets.source.catalogue,&assets.raw,budget,cancel)?;
        ensure!(!cancel(),"Metro cancelled before prepared ownership");
        Ok(Arc::new(Self{catalogue:assets.source.catalogue.clone(),footfall,network,geometry,assets,graph_credit,header}))
    }
    pub fn owns(&self,index:&Arc<MapIndex>,graph:&WalkGraph,catalogue:&Arc<Catalogue>)->bool{
        Arc::ptr_eq(catalogue,&self.catalogue)&&self.assets.owns(index)&&self.footfall.owns(index,graph)
            &&self.network.budget().same_owner(graph.budget())&&Arc::ptr_eq(self.geometry.network(),&self.network)
    }
    /// Only immutable map-authenticated definitions/geometry are shared. The
    /// new real WalkGraph gets its own density scope and Metro State/Trip clock.
    pub fn candidate(&self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,graph:&WalkGraph,footfall:Field,graph_credit:Arc<TemporaryCpu>)->Result<Arc<Self>>{
        ensure!(self.same_cache(cache)&&cache.owns_temporary_cpu(&graph_credit)&&self.assets.owns(index)&&footfall.owns(index,graph)&&self.network.budget().same_owner(graph.budget()),"Metro candidate same source/Cache/budget and fresh density scope");
        let header=graph.budget().reserve_memory(size_of::<Self>()+2*size_of::<usize>())?;
        Ok(Arc::new(Self{catalogue:self.catalogue.clone(),footfall,network:self.network.clone(),geometry:self.geometry.clone(),assets:self.assets.clone(),header,graph_credit}))
    }
    pub(super) fn extra_graph_bytes(&self,current:Option<&GraphBudget>)->usize{if current.is_some_and(|b|self.network.budget().same_owner(b)){0}else{self.graph_credit.bytes()}}
    pub(super) fn shares_graph_credit(&self,other:&Self)->bool{Arc::ptr_eq(&self.graph_credit,&other.graph_credit)}
    pub fn same_cache(&self,cache:&Cache<PreparedTile>)->bool{cache.owns_temporary_cpu(&self.graph_credit)}
    pub fn retained_bytes(&self)->usize{self.header.bytes()+self.assets.bytes()+self.footfall.bytes+self.network.retained_bytes()+self.geometry.retained_bytes()}
}
