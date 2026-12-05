//! Actual cross-tile passage: genuine cache tickets and ground-ready worlds.
use sop_core::play::Ground;
use sop_world::{AssetSource,MapIndex,native_wires::Coverage,streaming::{Budget,Cache,Demand,TileId},tile_job::TileBytes};
use std::{future::Future,path::PathBuf,sync::Arc,task::{Context,Poll,Waker}};
struct Disk{data:PathBuf,bank:PathBuf}
impl AssetSource for Disk{
    async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.data.join(p))?)}
    async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{let path=if p.ends_with(".passages.json.gz"){self.bank.join(p)}else{self.data.join(p)};match std::fs::read(path){Ok(b)=>Ok(Some(b)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
}
fn block<T>(f:impl Future<Output=T>)->T{let mut cx=Context::from_waker(Waker::noop());let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut cx){Poll::Ready(v)=>v,Poll::Pending=>panic!("actual immediate disk input")}}
fn main()->anyhow::Result<()>{
    let args:Vec<_>=std::env::args().skip(1).collect();anyhow::ensure!(args.len()==2,"DATA PASSAGE_BANK_DIRECTORY");
    let source=Disk{data:PathBuf::from(&args[0]),bank:PathBuf::from(&args[1])};let index=Arc::new(MapIndex::decode(&block(source.read("index.json"))?)?);
    let ids=[TileId(64,51),TileId(64,52)];let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:768*1024*1024,gpu_bytes:512*1024*1024})?;
    cache.reconcile(ids.map(|tile|Demand{ cpu_required: false, gpu_requested: true,tile,priority:0,required:true}))?;let tickets=cache.requests();
    for ticket in &tickets{
        let tile=block(TileBytes::fetch(&source,&index,ticket.tile))?.build_r1(Arc::clone(&index),None,None,||false)?;
        anyhow::ensure!(tile.world.source_ground&&tile.world.passages.prepared.is_none()&&!tile.world.passages.pending_ground_neighbors().is_empty(),"ground-ready coarse world must retain blocked passage and actual neighbor request");
        let bytes=tile.cpu_budget_bytes;anyhow::ensure!(cache.finish(*ticket,Ok((tile,bytes))),"actual cache ticket commit");
    }
    for home in ids{
        let other=ids.into_iter().find(|id|*id!=home).unwrap();let row=cache.resident(other).unwrap();
        let coverage=[Coverage::from_prepared_ground(row.ticket,row.payload.as_ref().unwrap())?];
        let next=block(TileBytes::fetch(&source,&index,home))?.build_r1_with_coverage(Arc::clone(&index),None,None,&coverage,||false)?;
        anyhow::ensure!(next.world.passages.prepared.is_some()&&next.world.passages.pending_ground_neighbors().is_empty(),"actual cross-tile passage must become coherent");
        let old=cache.resident(home).unwrap().payload.as_ref().unwrap();anyhow::ensure!(old.source_digest==next.source_digest,"opening same prepared bank cannot change actual source identity");
        let ir=next.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().unwrap();ir.check_world(&index,&next.world,home,next.source_digest)?;
        let samples=next.world.passages.prepared.as_ref().unwrap().ground_samples.len();
        println!("{}",serde_json::json!({"tile":[home.0,home.1],"source":next.world.passages.status(),"same_ground_samples":samples,"neighbor_ticket":row.ticket,"world_bytes":next.cpu_budget_bytes,"ir_triangles":ir.stats().triangles,"boundary_cell":next.world.base_cell(-1118.13,if home.1==51{-69.4}else{-69.2})}));
    }
    Ok(())
}
