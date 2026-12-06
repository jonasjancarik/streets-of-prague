//! Actual Police.take/crew release/once-only crime and ordinary Core GetIn.
//! The borrowed Scene body and non-Clone lease keep their existing full key.
use super::*;
use sop_core::{city_identity::CityActorId,play::{Game,Ground},random::SessionRandom};
pub(crate) struct Pending{pub epoch:u64,pub id:CityActorId,pub car:[f64;3],pub walker:[f64;3]}
impl Pending{pub(crate) fn new(epoch:u64,vehicle:&sop_core::traffic::CityVehicle,game:&Game)->Self{Self{epoch,id:vehicle.id(),car:[vehicle.car.x,vehicle.car.y,vehicle.car.h],walker:[game.walker.x,game.walker.y,game.walker.h]}}}
impl Police{
    pub fn cancel_take(&mut self)->bool{let was=self.pending_take.take().is_some();self.take_support=None;if was{self.owner.shot_readiness(None);}was}

    #[allow(clippy::too_many_arguments,reason="Actual E proof, existing linear transfer and shared policy/body owners")]
    pub(crate) fn take(&mut self,id:CityActorId,owner:&mut crate::van::Owner,scene:&sop_physics::Scene,game:&mut Game,traffic:&mut crate::native_traffic::NativeTraffic,crowd:&crate::native_crowd::NativeCrowd,nav:&crate::navigation::Navigation,coverage:&sop_world::streaming::Coverage,index:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,world:&impl Ground,renderer:&sop_render::Renderer,random:&mut SessionRandom)->Result<()>{
        let scope=self.scope.context("Police E actual accepted Source visibility frame")?;
        ensure!(owner.epoch==scope.epoch&&scene.owns_index(index)&&scene.r2_acknowledged(scope.epoch).map_err(|e|anyhow::anyhow!("Police E Scene phase: {e:?}"))?,"Police E actual same acknowledged Scene");
        ensure!(!self.arrest.active()&&self.recovery.state.frozen<=0.&&ids.is_live(id)&&renderer.police_cars_ready(&self.assets.models.bodies),"Police E actual player/picture/full-ID readiness");
        ensure!(scene.r2_ridden_ids().any(|key|key==id),"chosen Police awaits actual finite admission");
        if owner.player.original_present()&&owner.player.retained_transform(crate::native_motion::Key::Foreground).is_none(){owner.player.prepare_original(game,world).map_err(|e|anyhow::anyhow!("same Police Original body: {e:?}"))?;}
        let next=scene.r2_next_sequence().map_err(|e|anyhow::anyhow!("same Police finite sequence: {e:?}"))?;
        let vehicle=self.owner.vehicle(id).or_else(||traffic.vehicle(id)).or_else(||owner.motion.vehicle(id)).context("same selected Police car owner")?;
        ensure!(vehicle.has_city_owner(ids)&&vehicle.police_body_key().is_some()&&vehicle.car.physical.is_none()&&vehicle.car.external_motion.is_some_and(|m|m.owner==scope.epoch&&m.sequence.checked_add(1)==Some(next)&&m.wheel_count==4&&m.valid_wheels()),"same actual Police finite body/readback");
        let world_appearance=sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car);world_appearance.validate()?;
        owner.player.preflight_police_entry(game,vehicle,world,sop_core::crowd::Look::SOURCE_SELF).map_err(|e|anyhow::anyhow!("Police genuine ordinary door: {e:?}"))?;
        let environment=Environment{world,index,coverage,ids,scene:None,scope:None,signals:&self.signals,tracks:&self.assets.tracks,camera:scope.camera,radius:scope.radius,clock:scope.clock};
        self.owner.preflight_player_take(vehicle,&environment)?;
        let mut transfer=if owner.motion.vehicle(id).is_some(){owner.motion.take_for_control(id).map_err(|e|anyhow::anyhow!("Police same loose transfer: {e:?}"))?}else{
            let reservation=owner.motion.reserve_city_control_slot(id).map_err(|e|anyhow::anyhow!("Police actual return destination: {e:?}"))?;
            let vehicle=if let Some(v)=self.owner.take_player_chase(id,traffic,&environment)?{v}else{traffic.take_for_shunt(id).context("Police actual Traffic transfer")?};
            reservation.attach(vehicle)
        };
        let first=match self.owner.finish_player_take(transfer.vehicle_mut(),traffic,&environment){
            Ok(first)=>first,
            Err(error)=>{owner.player.retain_bus_refusal(crate::native_player_vehicle::RejectedControl{error:crate::native_player_vehicle::Error::Unready,transfer});return Err(error.into());},
        };
        if first&&let Err(error)=self.owner.crime(sop_core::police::Crime::StealCop,[transfer.vehicle().car.x,transfer.vehicle().car.y],None,&environment,traffic,&mut owner.motion,crowd,nav,coverage,scope.dim,&mut||random.draw()){
            owner.player.retain_bus_refusal(crate::native_player_vehicle::RejectedControl{error:crate::native_player_vehicle::Error::Unready,transfer});return Err(error.into());
        }
        if let Err(rejected)=owner.player.enter_police(game,transfer,&owner.motion,world,sop_core::crowd::Look::SOURCE_SELF){let error=owner.player.retain_bus_refusal(rejected);anyhow::bail!("Police admitted ordinary entry changed; same owner retained: {error:?}");}
        owner.adopt_police_picture(game)?;Ok(())
    }
}
