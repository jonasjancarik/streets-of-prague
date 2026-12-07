//! Genuine Source saved Bus/Minibus body. Immutable complete model/caption bank,
//! shared native picture/seat producer and same Scene/linear owner, no BusRun.
use super::Request;
use anyhow::{Context,Result,ensure};
use sop_core::{Camera,city_identity::CityActorId,driving::Car,presentation::Transform,vehicle::FourWheelClass};
use sop_render::{Renderer,bus_service::{self,Instance},near_city_cars::dents::Dents};
use sop_world::{AssetSource,models::{avatar::{AvatarDriverSeats,AvatarSeat},bus_service::PreparedBuses},streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::Arc};
pub(crate) struct Family{models:Arc<PreparedBuses>,_retained:TemporaryCpu}
pub(super) struct Picture{rows:[Option<Instance>;3],kind:usize,model:glam::DMat4,dents:Dents,cockpit:Option<CityActorId>}
impl Picture{pub(super) fn packed_lamps(&self)->Option<u32>{self.rows[0].map(|r|r.lamps)}}
impl Family{
    pub async fn prepare(cache:&Cache<PreparedTile>,source:&impl AssetSource,request:Request)->Result<Option<Self>>{
        if !matches!(request,Request::Bus|Request::Minibus){return Ok(None);}
        let cold=cache.reserve_temporary_cpu(sop_world::models::bus_service::PREPARATION_PEAK_BYTES).context("complete bus model/catalogue cold credit")?;
        let drivers=source.read("car-drivers.glb").await?;
        let models=Arc::new(PreparedBuses::from_portable(&drivers)?);
        // The compiled compressed bank is charged once by the common Assets
        // owner; only this selected family retains the expanded source/poses.
        let retained=cache.reserve_temporary_cpu(models.retained_bytes()+bus_service::PICTURE_CPU_BYTES+size_of::<Self>()+2*size_of::<usize>()).context("complete bus source/picture retained credit")?;
        drop(drivers);drop(cold);Ok(Some(Self{models,_retained:retained}))
    }
    pub(crate) fn retained_bytes(&self)->usize{self._retained.bytes()}
    pub(crate) fn shared_models(&self)->Arc<PreparedBuses>{self.models.clone()}
    pub(crate) fn owns_cache(&self,cache:&Cache<PreparedTile>)->bool{cache.owns_temporary_cpu(&self._retained)}
    pub(crate) fn owns_preparation(&self,stage:&sop_world::bus_service::Preparation)->bool{stage.same_cache_as(&self._retained)}
    pub fn gpu_bytes(&self)->usize{bus_service::source_gpu_bytes(&self.models)as usize}
    /// Resident bytes of this family that no browser Queue copy ever reaches:
    /// the caption arrays are created empty and the browser has no caption
    /// writer (`resident_caption_sets` stays 0; Source State checks it).
    pub fn queue_free_gpu_bytes(&self)->usize{bus_service::caption_gpu_bytes()as usize}
    pub async fn prepare_gpu(&self,cache:&Cache<PreparedTile>,r:&mut Renderer)->Result<()>{
        let _cold=cache.reserve_temporary_cpu(sop_world::models::bus_service::PREPARATION_PEAK_BYTES).context("bus geometry/Queue construction cold credit")?;
        let ready=r.prepare_buses(&self.models).await?;r.install_buses(ready,&self.models)?;r.wait_source_preparation().await?;
        ensure!(r.retained_bus_buffer_bytes()+r.retained_bus_texture_bytes()==self.gpu_bytes()as u64,"actual full bus GPU invoice");
        ensure!(r.retained_bus_texture_bytes()-r.retained_bus_pose_texture_bytes()==self.queue_free_gpu_bytes()as u64&&r.buses_status().is_some_and(|s|s.resident_caption_sets==0),"actual bus caption arrays: created empty, no Queue copy");
        ensure!(r.retained_bus_cpu_bytes()<=bus_service::PICTURE_CPU_BYTES,"actual full bus picture CPU invoice");
        ensure!(self.ready(r),"actual complete bus source owner not ready");Ok(())
    }
    pub fn ready(&self,r:&Renderer)->bool{r.buses_ready(&self.models)}
    /// The actual Source bus bank, for the native in-cab eye's VR_CAB check.
    pub fn models(&self)->&PreparedBuses{&self.models}
    fn kind(&self,class:FourWheelClass)->Result<usize>{
        ensure!(matches!(class,FourWheelClass::Bus|FourWheelClass::Minibus),"actual bus source class");
        let kind=usize::from(class==FourWheelClass::Minibus);ensure!(self.models.metadata.bodies[kind].kind==class.body_key(),"actual bus source body order");Ok(kind)
    }
    pub fn preflight_seat(&self,class:FourWheelClass,model:glam::DMat4,dents:Dents,seats:&AvatarDriverSeats)->Result<()>{self.seat_at(self.kind(class)?,model,dents,seats)?;Ok(())}
    fn seat_at(&self,kind:usize,model:glam::DMat4,dents:Dents,seats:&AvatarDriverSeats)->Result<AvatarSeat>{
        let at=self.models.metadata.bodies[kind].pages[1].driver_seat.context("actual bus SELF anchor")?;
        Ok(AvatarSeat{seat:seats.put_at(at,0,false,model,Some(dents.seat(at[0],at[1],at[2],at[3])?))?,door:[0.;2],elapsed:0.,duration:0.62})
    }
    pub(super) fn seat(&self,p:&Picture,seats:&AvatarDriverSeats)->Result<Option<AvatarSeat>>{Ok(Some(self.seat_at(p.kind,p.model,p.dents,seats)?))}
    /// `cockpit`: the host's in-cab eye is this frame's camera for this body
    /// (shared restored picture then omits its own glass; no donor is drawn).
    #[allow(clippy::too_many_arguments,reason="Actual saved source body/full-ID/role and existing camera/detail sample")]
    pub(super) fn picture(&self,id:CityActorId,car:&Car,pose:Transform,controlled:bool,camera:Camera,street:bool,night:bool,cockpit:Option<CityActorId>,area:&mut impl FnMut(u64,[f64;2],u32)->Result<u32>)->Result<Picture>{
        let class=car.four_wheel().context("actual bus chassis")?.class;
        ensure!(cockpit.is_none_or(|c|c==id&&controlled),"bus cockpit requires the controlled same body");
        let mut rows=bus_service::restored_picture(bus_service::RestoredInput{id,car,pose,controlled,driver:false,camera,detail:street,reach:30.,night,cockpit})?;
        let body=rows[0].context("actual bus Source area body")?;
        let lamps=area(id.encoded(),[car.x,car.y],body.lamps)?;
        for row in rows.iter_mut().flatten(){row.lamps=lamps;}
        Ok(Picture{rows,kind:self.kind(class)?,model:pose.render_matrix_f64(),dents:Dents::from_car(car),cockpit})
    }
    pub(super) fn publish(&self,r:&mut Renderer,p:&Picture)->Result<()>{
        ensure!(self.ready(r),"actual current bus GPU model absent");
        let base=p.rows[0].context("actual saved bus body picture absent")?;let mut rows=[base;3];let mut len=0;
        for row in p.rows.iter().flatten(){rows[len] = *row;len+=1;}
        r.update_buses_cockpit(&self.models,&rows[..len],p.cockpit.map(CityActorId::encoded))
    }
    pub fn status(&self)->serde_json::Value{serde_json::json!({"retained_cpu":self._retained.bytes(),"gpu":self.gpu_bytes(),"source_models":2,"caption_records":self.models.metadata.captions.records.len(),"caption_routes":self.models.metadata.captions.routes.len(),"restored_line":null,"restored_passengers":0,"invented_driver":false,"moving_wheel_shader":false})}
}
