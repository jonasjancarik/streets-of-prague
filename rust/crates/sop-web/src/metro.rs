//! Browser host ports for the SAME Native/Core Metro and Inspector rules.
//! Immutable catalogue/assets, modal/trip clock and street Scene are distinct.
pub(crate) mod network;
use anyhow::{Context,Result,ensure};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu,TemporaryGpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::Arc};

#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(crate) enum Purpose{Assets,Print,Network,Markers,Ride}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub(crate) struct Key{pub epoch:u64,pub serial:u64,pub purpose:Purpose}
pub(crate) struct PictureCredit{
    pub cpu:TemporaryCpu,
    pub gpu:TemporaryGpu,
}
pub(crate) enum Work{
    Assets,
    Print(crate::native_metro::DecodeRequest),
    Network{key:crate::native_metro_trip::JobKey,assets:Arc<network::Assets>,field:network::Field,budget:sop_core::network::GraphBudget,credit:Arc<TemporaryCpu>},
    Markers{request:sop_render::metro_markers::MetroMarkersRequest,upload:crate::source::ActorUpload,retained:PictureCredit},
    Ride{request:sop_render::metro_ride::MetroRideRequest,upload:crate::source::ActorUpload,retained:PictureCredit},
}
pub(crate) enum Finished{
    Assets(network::AssetPayload),
    Print(crate::native_metro::Completion),
    Network{key:crate::native_metro_trip::JobKey,prepared:Result<Arc<network::Prepared>>},
    Markers{ready:Box<sop_render::metro_markers::ReadyMetroMarkers>,upload:crate::source::ActorUpload,retained:PictureCredit},
    Ride{ready:Box<sop_render::metro_ride::ReadyMetroRide>,upload:crate::source::ActorUpload,retained:PictureCredit},
}
impl Work{
    pub async fn run(self,data:&crate::browser::FetchAssets,signal:Option<&wasm_bindgen::JsValue>,index:&Arc<MapIndex>,available:usize,cancel:&impl Fn()->bool)->Result<Finished>{
        // A print completion itself authenticates its context/serial. Deliver
        // it even after cancellation so the single retained request can clear.
        if let Self::Print(request)=self{return Ok(Finished::Print(request.run()));}
        ensure!(!cancel(),"Metro Source work cancelled");
        match self{
            Self::Assets=>Ok(Finished::Assets(network::AssetPayload::prepare(data,signal,index,available,cancel).await?)),
            Self::Print(_)=>unreachable!(),
            Self::Network{key,assets,field,budget,credit}=>Ok(Finished::Network{key,prepared:network::Prepared::prepare(assets,field,index,&budget,credit,available,cancel)}),
            Self::Markers{request,upload,retained}=>{
                let ready=request.run().await?;let upload=upload.retained_metro_markers(&ready)?;
                Ok(Finished::Markers{ready:Box::new(ready),upload,retained})
            }
            Self::Ride{request,upload,retained}=>{
                let ready=request.run().await?;let upload=upload.retained_metro_ride(&ready)?;
                Ok(Finished::Ride{ready:Box::new(ready),upload,retained})
            }
        }
    }
}
pub(crate) struct State{
    pub markers:crate::native_metro::State,
    pub trip:crate::native_metro_trip::State,
    pub assets:Arc<network::Assets>,
    pub reusable:Option<Arc<network::Prepared>>,
    pub pending:Option<Key>,
    pub network:Option<crate::native_metro_trip::JobKey>,
    pub opening:Option<usize>,
    pub error:Option<String>,
    pub epoch:u64,
    pub interest:Option<([f64;2],f64)>,
    serial:u64,
    pub marker_credit:Option<PictureCredit>,
    pub ride_credit:Option<PictureCredit>,
    // Every payload/header above drops before its actual same-Cache loan.
    credit:TemporaryCpu,
}
impl State{
    /// Actual current World placements, preserving Source entrance insertion
    /// ties. This read-only view creates no route, position or actor.
    pub fn nearest_entry(&self,point:[f64;2])->Option<(usize,[f64;2],f64)>{
        let mut nearest=None;let mut gap=f64::INFINITY;
        for (i,row) in self.markers.placements().rows().iter().enumerate(){
            if row.gone||!row.placed||row.height.is_none(){continue;}
            let d=(row.point[0]-point[0]).hypot(row.point[1]-point[1]);
            if d<gap{gap=d;nearest=Some((self.assets.source.catalogue.entrances()[i].station,row.point,d));}
        }nearest
    }
    pub fn publish(payload:network::AssetPayload,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,epoch:u64,mut cold:TemporaryCpu)->Result<Box<Self>>{
        ensure!(cache.owns_temporary_cpu(&cold),"Metro same Cache source publication");
        let bytes=size_of::<Self>()
            +crate::native_metro::State::preparation_bytes(payload.source())-size_of::<crate::native_metro::State>()
            +crate::native_metro_trip::State::preparation_bytes()-size_of::<crate::native_metro_trip::State>()
            // Actual32x128-character modal contract: retained strings plus
            // worst-case JSON escaping/current-next serialization and headers.
            +2*32*(128*6+size_of::<String>())+4096;
        // Transfer existing cold credit BEFORE either tables or modal allocate.
        let mut credit=cache.reserve_temporary_cpu(0).context("Metro table loan identity")?;
        cold.move_bytes_to(&mut credit,bytes)?;
        let assets=payload.publish(cache,index,cold)?;
        let mut trip=crate::native_metro_trip::State::default();
        trip.rebind(u32::try_from(epoch).context("Metro actual scene epoch range")?);
        Ok(Box::new(Self{markers:crate::native_metro::State::new(assets.source.clone()),trip,assets,reusable:None,pending:None,network:None,opening:None,error:None,epoch,interest:None,serial:0,marker_credit:None,ride_credit:None,credit}))
    }
    pub fn next_key(&mut self,purpose:Purpose)->Result<Key>{
        ensure!(self.pending.is_none(),"Metro one actual Source work owner");
        self.serial=self.serial.checked_add(1).context("Metro Source work serial")?;
        let key=Key{epoch:self.epoch,serial:self.serial,purpose};self.pending=Some(key);Ok(key)
    }
    pub fn current(&self,key:Key)->bool{self.epoch==key.epoch&&self.pending==Some(key)}
    pub fn active(&self)->bool{self.trip.active()}
    /// Called only AFTER the actual whole-scene candidate commits. The same
    /// map's immutable marker/print bank is retained; no new scene is minted.
    pub fn preflight_scene_reset(&self,epoch:u64)->Result<()>{
        u32::try_from(epoch).context("Metro actual scene epoch range")?;
        self.markers.preflight_reset_scene()
    }
    pub fn reset_scene(&mut self,epoch:u64)->Result<()>{
        self.preflight_scene_reset(epoch)?;
        self.reusable=self.trip.prepared.take().or(self.reusable.take());
        self.trip.reset_scene(u32::try_from(epoch).context("Metro actual scene epoch range")?);
        self.markers.reset_scene()?;self.epoch=epoch;self.opening=None;self.error=None;
        // A superseded SourceJob still owns its actual payload/loans until its
        // cancellation/ACK completes; only this old publication key is revoked.
        self.pending=None;self.network=None;self.interest=None;Ok(())
    }
    pub fn regions(&self)->Result<impl Iterator<Item=Result<[[f64;2];2]>>+'_>{
        let mut rows=[None;6];let mut n=0;
        {let mut point=|p:[f64;2]|->Result<()>{ensure!(n<rows.len(),"Metro actual Source lookahead query bound");rows[n]=Some([p,p]);n+=1;Ok(())};
        if let Some(p)=self.trip.selected_track_start()?{point(p)?;}
        if let Some(trip)=&self.trip.trip{for p in trip.support_points()?{point(p?)?;}}
        }
        if let Some(arrival)=&self.trip.arrival{ensure!(n<rows.len(),"Metro complete lookahead/arrival union");let p=arrival.target;rows[n]=Some([[p[0]-380.,p[1]-380.],[p[0]+380.,p[1]+380.]]);}
        let markers=self.markers.placements().rows().iter().filter(|row|!row.gone&&self.interest.is_some_and(|(eye,radius)|(row.point[0]-eye[0]).abs()<radius&&(row.point[1]-eye[1]).abs()<radius));
        Ok(rows.into_iter().flatten().map(Ok).chain(markers.map(|row|{let p=row.point;Ok([[p[0]-32.,p[1]-32.],[p[0]+32.,p[1]+32.]])})))
    }
    /// Existing host calls this only after the actual renderer was dropped.
    /// CPU trip/book/Inspector state survives recovery.
    pub fn renderer_dropped(&mut self){
        self.marker_credit=None;self.ride_credit=None;self.markers.gpu_reset();self.trip.gpu_owner=None;self.trip.gpu_error=None;
    }
    /// A reusable book from a retired City retains its genuine old Graph loan.
    /// Count that loan separately until the new-budget book actually installs.
    pub fn extra_graph_bytes(&self,current:Option<&sop_core::network::GraphBudget>)->usize{
        let prepared=self.trip.prepared.as_ref();
        prepared.map_or(0,|p|p.extra_graph_bytes(current))
            +self.reusable.as_ref().filter(|r|prepared.is_none_or(|p|!p.shares_graph_credit(r))).map_or(0,|p|p.extra_graph_bytes(current))
    }
    pub fn bytes(&self)->usize{self.credit.bytes()+self.assets.bytes()+self.marker_credit.as_ref().map_or(0,|p|p.cpu.bytes())+self.ride_credit.as_ref().map_or(0,|p|p.cpu.bytes())}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"epoch":self.epoch,"markers":self.markers.status(),"trip":self.trip.status(),"pending":self.pending,"opening":self.opening,"cpu_bytes":self.bytes(),"marker_gpu":self.marker_credit.as_ref().map(|c|c.gpu.bytes()),"ride_gpu":self.ride_credit.as_ref().map(|c|c.gpu.bytes()),"error":self.error})}
}
