//! On-demand immutable catalogue PREPARATION only. No Tram, Board, ride,
//! clock, renderer, model-ready flag or gameplay constructor is created here.
use super::*;
use std::mem::size_of;
use sop_world::tram_service::{Preparation,PreparedService};
const SHA:[u8;32]=[0x7a,0x03,0xcd,0x48,0x2a,0x0f,0x20,0xf4,0x37,0x3d,0xb2,0x04,0xcb,0x29,0x71,0x4c,0xb0,0x92,0xd7,0x4a,0x4d,0x1f,0x1d,0x34,0xfa,0xb5,0x48,0xb4,0xe8,0x72,0x27,0xf4];
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]pub(super) struct CatalogueKey{pub epoch:u64,serial:u64}
#[derive(Default)]pub(super) struct Catalogue{requested:bool,pending:Option<CatalogueKey>,serial:u64,prepared:Option<Arc<PreparedService>>,error:Option<String>}
pub(super) struct CatalogueWork{staging:Preparation}
pub(super) struct CatalogueReady{prepared:Arc<PreparedService>,_unused:Preparation}
impl CatalogueWork{
    pub(super) async fn run(mut self,data:&Data,index:&Arc<MapIndex>,cancel:&impl Fn()->bool)->Result<CatalogueReady>{
        ensure!(!cancel(),"tram catalogue preparation cancelled");
        let bytes=data.base.read_limited("lines.json",data.signal.as_ref(),sop_world::tram_service::READ_LIMIT,false).await?.context("actual tram Source catalogue absent")?;
        let prepared=PreparedService::prepare_all_source(index.clone(),&bytes,SHA,&mut self.staging,cancel)?;
        drop(bytes);Ok(CatalogueReady{prepared,_unused:self.staging})
    }
}
impl State{
    pub(crate) fn request_tram_catalogue(&mut self)->Result<bool>{
        ensure!(self.index.area=="praha","scheduled Tram catalogue requires genuine Praha");
        if self.arrival.is_some()||self.arrival_request.is_some(){return Ok(false);}
        self.tram_catalogue.requested=true;Ok(true)
    }
    pub(super) fn tram_catalogue_job(&mut self)->Result<Option<(CatalogueKey,TemporaryCpu,CatalogueWork)>>{
        let state=&mut self.tram_catalogue;
        if !state.requested||state.pending.is_some()||state.prepared.is_some()||state.error.is_some()||self.arrival.is_some()||self.arrival_request.is_some(){return Ok(None);}
        let epoch=self.physics.as_ref().map_or(0,|p|p.epoch);
        // Same 4 MiB input/32x DOM bound plus a separate bounded construction
        // side, map and typed route/Arc headers. World checks the ACTUAL joint
        // DOM+all-route invoice before any escaping owned route is allocated.
        let cold=PreparedService::source_worker_bound(&self.index)?;
        let headers=size_of::<CatalogueWork>()+size_of::<CatalogueReady>()+size_of::<SourceJob>()+size_of::<SourceResult>();
        let Some(permit)=self.cache.reserve_temporary_cpu(headers)else{self.cold_wait=true;return Ok(None)};
        let Some(cpu)=self.cache.reserve_temporary_cpu(cold)else{self.cold_wait=true;return Ok(None)};
        state.serial=state.serial.checked_add(1).context("tram catalogue serial")?;
        let key=CatalogueKey{epoch,serial:state.serial};state.pending=Some(key);
        Ok(Some((key,permit,CatalogueWork{staging:Preparation::new(&self.cache,cpu)?})))
    }
    pub(super) fn finish_tram_catalogue(&mut self,key:CatalogueKey,result:Result<CatalogueReady>,cancelled:bool)->Result<()>{
        if self.tram_catalogue.pending!=Some(key){return Ok(());}
        self.tram_catalogue.pending=None;
        if cancelled{return Ok(());}
        match result{
            Ok(ready)=>{
                ensure!(ready.prepared.owns_map(&self.index)&&ready.prepared.source_sha256==SHA&&ready.prepared.cache_owned_by(&self.cache),"tram prepared actual map/feed/Cache owner");
                self.tram_catalogue.prepared=Some(ready.prepared);
            },
            Err(error)=>self.tram_catalogue.error=Some(format!("{error:#}")),
        }
        Ok(())
    }
    pub(super) fn tram_catalogue_bytes(&self)->usize{self.tram_catalogue.prepared.as_ref().map_or(0,|p|p.cache_owned_bytes())}
    pub(super) fn tram_catalogue_status(&self)->serde_json::Value{
        let p=self.tram_catalogue.prepared.as_ref();serde_json::json!({"purpose":"immutable_catalogue_preparation_only","requested":self.tram_catalogue.requested,"pending":self.tram_catalogue.pending,"error":self.tram_catalogue.error,"catalogue_prepared":p.is_some(),"routes":p.map(|p|p.lines.len()),"population_capacity":p.map(|p|p.population_capacity),"cpu_bytes":self.tram_catalogue_bytes(),"header_cpu_bytes":size_of::<Catalogue>(),"runtime_enabled":false})
    }
}
