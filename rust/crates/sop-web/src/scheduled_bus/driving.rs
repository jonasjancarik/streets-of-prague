//! Source F leaves the actual ride before entering that SAME linear City car.
//! Driver publication uses the existing sole-step GetIn hook and shared Crowd.
use super::*;
use sop_core::{play::{Game,Ground},random::SessionRandom};
impl crate::traffic::City{
 #[allow(clippy::too_many_arguments,reason="Actual F borrows the same passenger/Scene/player/assets/progress owners")]
 pub(crate) fn bus_takeover(&mut self,physics:&mut crate::rapier::State,mvp:&sop_app::mvp::Mvp,assets:&crate::traffic::assets::Assets,roads:&crate::van::Assets,game:&mut Game,world:&impl Ground,r:&sop_render::Renderer,progress:&mut sop_app::progress::Progress,random:&mut SessionRandom,scope:crate::traffic::Scope)->Result<bool>{
  if !self.buses.as_ref().is_some_and(|b|b.active()){return Ok(false);}
  if self.wanted.police().and_then(|p|p.inspector.as_deref()).is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide){return Ok(true);}
  ensure!(!self.held&&physics.credit_ready()&&physics.epoch==self.epoch&&!physics.scene.r2_pending_contacts()&&!self.take.active(),"F actual stopped Source/R2 boundary");
  let bus=self.buses.as_ref().unwrap();
  ensure!(bus.owner.pictures_ready(r),"F actual bus captions/body");
  let permit=bus.owner.ride.takeover_permit(self.runtime.traffic.core_traffic())?;
  let id=permit.id();
  let actual=physics.owner.as_ref().context("F same player owner")?;
  ensure!(actual.player.city_id().is_none(),"F actual controlled owner occupied");
  let reservation=actual.motion.reserve_city_control_slot(id).map_err(|e|anyhow::anyhow!("same Bus return slot: {e:?}"))?;
  // The actual enum/Pending/box quote is charged before the linear driver or
  // body can escape; failure leaves the passenger, money and Source RNG alone.
  let memory=crate::native_traffic_take::State::reserve(&self.graph)?;
  if !self.bus_alight(physics,mvp,assets,game,world,progress,random,scope)?{return Ok(true);}
  let vehicle=self.runtime.traffic.vehicle(id).context("F same Bus after Source leave")?;
  if game.interaction_plan_for_car(&vehicle.car,&vehicle.support,world).is_none(){return Ok(true);}
  ensure!(physics.scene.r2_ridden_ids().any(|key|key==id)&&vehicle.car.physical.is_none()&&vehicle.car.external_motion.is_some_and(|m|m.owner==self.epoch&&m.wheel_count==4&&m.valid_wheels()&&physics.scene.r2_next_sequence().is_ok_and(|s|m.sequence.checked_add(1)==Some(s))),"F same current sole-step Bus readback");
  let model=roads.bus_family().context("F actual complete Bus model bank")?;
  ensure!(model.ready(r),"F actual Bus bank ready");
  let class=vehicle.car.four_wheel().context("F actual road class")?.class;
  let pose=sop_core::presentation::car_transform(&vehicle.car,&vehicle.support,world).map_err(|e|anyhow::anyhow!("F same supported Bus: {e:?}"))?.render_matrix_f64();
  model.preflight_seat(class,pose,sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car),mvp.driver_seats.as_ref().context("F actual SELF seat")?)?;
  let owner=physics.owner.as_mut().unwrap();
  if owner.player.original_present()&&owner.player.retained_transform(sop_app::road_motion::Key::Foreground).is_none(){owner.player.prepare_original(game,world).map_err(|e|anyhow::anyhow!("F retained Original: {e:?}"))?;}
  let mounted=self.runtime.traffic.mounted_riders()+owner.motion.mounted_riders();
  let driver=self.crowd.reserve_bus_driver(&self.roads.walk,mounted,true)?;
  let (vehicle,authority)=match self.runtime.traffic.take_passenger_bus(permit){Ok(v)=>v,Err(error)=>{self.crowd.cancel_bus_driver_reservation(driver);return Err(error.into());}};
  self.take.pending=Some(Box::new(crate::native_traffic_take::Pending{epoch:self.epoch.try_into()?,id,authority:Some(crate::native_traffic_take::Authority::Bus(authority)),driver,cursor:None,region:None,exit:None,anchor:None,cancel:false,_memory:memory}));
  if let Err(refused)=owner.player.enter_scheduled_bus(game,reservation.attach(vehicle),&owner.motion,world,sop_core::crowd::Look::SOURCE_SELF){let error=owner.player.retain_bus_refusal(refused);anyhow::bail!("preflighted F changed; same Bus owner retained: {error:?}");}
  owner.adopt_bus_picture(game)?;self.take.last_car=Some(id);self.take.takeovers+=1;Ok(true)
 }
}
