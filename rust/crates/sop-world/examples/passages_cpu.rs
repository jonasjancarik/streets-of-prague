//! Actual source tile's coherent passage raster/visual/f64 physics consumer.
use sop_core::play::Ground;
use sop_world::{AssetSource,MapIndex,streaming::TileId,tile_job::TileBytes};
use std::{future::Future,path::PathBuf,sync::Arc,task::{Context,Poll,Waker}};
struct Disk{data:PathBuf,bank:PathBuf}
impl AssetSource for Disk{
    async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.data.join(p))?)}
    async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{let path=if p.ends_with(".passages.json.gz"){self.bank.join(p)}else{self.data.join(p)};match std::fs::read(path){Ok(b)=>Ok(Some(b)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
}
fn block<T>(f:impl Future<Output=T>)->T{let mut cx=Context::from_waker(Waker::noop());let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut cx){Poll::Ready(v)=>v,Poll::Pending=>panic!("disk future unexpectedly pending")}}
fn interval(t:[[f64;3];3],x:f64,y:f64)->Option<[f64;2]>{let mut a=t.to_vec();for(axis,limit,sign)in[(0,x-0.3,1.),(0,x+0.3,-1.),(1,y-0.3,1.),(1,y+0.3,-1.)]{let mut b=Vec::new();for i in 0..a.len(){let p=a[i];let q=a[(i+1)%a.len()];let dp=(p[axis]-limit)*sign;let dq=(q[axis]-limit)*sign;if dp>=0.{b.push(p);}
if dp>0.&&dq<0.||dp<0.&&dq>0.{let at=dp/(dp-dq);b.push(std::array::from_fn(|k|p[k]+at*(q[k]-p[k])));}}if b.is_empty(){return None;}a=b;}Some(a.iter().fold([f64::INFINITY,f64::NEG_INFINITY],|[lo,hi],p|[lo.min(p[2]),hi.max(p[2])]))}
fn main()->anyhow::Result<()>{
    let args:Vec<_>=std::env::args().skip(1).collect();anyhow::ensure!(args.len()==2,"DATA PASSAGE_BANK_DIRECTORY");
    let source=Disk{data:PathBuf::from(&args[0]),bank:PathBuf::from(&args[1])};let index=Arc::new(MapIndex::decode(&block(source.read("index.json"))?)?);
    let tile=block(TileBytes::fetch(&source,&index,TileId(49,62)))?.build_r1(Arc::clone(&index),None,None,||false)?;
    let regular=block(TileBytes::fetch(&source,&index,TileId(49,62)))?.build(index)?;
    anyhow::ensure!(regular.world.source_ground&&regular.world.passages.prepared.is_some()&&matches!(regular.physics,Ok(None)),"ordinary consumer must share actual Source ground without IR Collector");
    anyhow::ensure!(regular.source_digest==tile.source_digest,"one actual passage/ground input identity");
    for [x,y,_] in &tile.world.passages.prepared.as_ref().unwrap().ground_samples{
        anyhow::ensure!((tile.world.height(*x,*y)-regular.world.height(*x,*y)).abs()<1e-10&&tile.world.base_cell(*x,*y)==regular.world.base_cell(*x,*y),"same effective Source support and walking raster with optional IR");
    }
    println!("{}",serde_json::json!({"regular_source_ground":regular.world.source_ground,"regular_world_bytes":regular.cpu_budget_bytes,"regular_ir":false,"same_support_samples":900}));
    println!("{}",tile.world.passages.status());anyhow::ensure!(tile.world.passages.prepared.is_some(),"actual passage producer refused");
    let physics=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().expect("actual R1 source geometry");
    physics.check_world(&tile.world.index,&tile.world,TileId(49,62),tile.source_digest)?;
    let p=[-4924.72,2484.92];let h:f64=-2.987147365848146;
    let mut exits=Vec::new();for side in[1.,-1.]{let x=p[0]-h.sin()*side*2.8;let y=p[1]+h.cos()*side*2.8;exits.push(serde_json::json!({"point":[x,y],"cell":tile.world.base_cell(x,y),"height":tile.world.height(x,y)}));}
    let mut walk=Vec::new();for j in 0..=12{let f=f64::from(j)/12.;let x=-4924.1+0.88*f;let y=2483.11-4.93*f;let ground=tile.world.height(x,y);let mut walls=0;for layer in physics.layers().iter().filter(|l|l.kind()==sop_world::physics_source::Kind::Building){let origin=layer.origin();for ids in layer.triangles(){let triangle=ids.map(|id|{let v=layer.positions()[id as usize];std::array::from_fn(|k|v[k]+origin[k])});if let Some([lo,hi])=interval(triangle,x,y)&&hi>ground+0.1&&lo<ground+1.75{walls+=1;}}}anyhow::ensure!(tile.world.base_cell(x,y)==0&&walls==0,"ordinary actual platform passage must be clear in SAME World/IR");walk.push(serde_json::json!({"point":[x,y],"height":ground,"cell":tile.world.base_cell(x,y),"wall_contacts":walls}));}
    println!("{}",serde_json::json!({"exits":exits,"walk":walk,"world_bytes":tile.cpu_budget_bytes,"ir":physics.stats(),"lining_chunks":tile.chunks.iter().filter(|c|matches!(c.material,sop_world::MaterialFamily::Passage(_))).count()}));
    Ok(())
}
