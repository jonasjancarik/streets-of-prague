//! Ordinary input ports for the SAME accepted Native Bus ride/Inspector rules.
use super::*;
use sop_core::{play::{Game,Ground},random::SessionRandom};
impl State{
 pub(crate) fn prepare_landing(&mut self,traffic:&crate::native_traffic::NativeTraffic,motion:&crate::native_motion::NativeMotion,world:&impl Ground,run:bool)->Result<Option<crate::native_bus_passenger::PreparedRecoveryLanding>>{
  match crate::native_bus_passenger::recovery_landing(Some(&self.owner),traffic,motion,world,run)?{
   crate::native_bus_passenger::RecoveryLanding::Inactive=>anyhow::bail!("Bus actual passenger changed before landing"),
   crate::native_bus_passenger::RecoveryLanding::Preparing(point)=>{self.landing_wait=Some(point);Ok(None)},
   crate::native_bus_passenger::RecoveryLanding::Ready(ready)=>Ok(Some(ready)),
  }
 }
 pub(crate) fn publish_landing(&mut self,prepared:crate::native_bus_passenger::PreparedRecoveryLanding,traffic:&mut crate::native_traffic::NativeTraffic,game:&mut Game,world:&impl Ground)->Result<()>{
  crate::native_bus_passenger::publish_recovery_landing(&mut self.owner,prepared,traffic,game,world)?;
  self.follow.reset().map_err(|e|anyhow::anyhow!("same Bus landing camera reset: {e:?}"))?;
  self.landing_wait=None;self.permit=None;self.ride_at=None;self.pid.leave();Ok(())
 }
}
impl crate::traffic::City{
 #[allow(clippy::too_many_arguments,reason="Actual E action borrows the same Scene, Source body/Inspector/assets/progress and private RNG")]
 pub(crate) fn bus_interact(&mut self,physics:&mut crate::rapier::State,mvp:&sop_app::mvp::Mvp,assets:&crate::traffic::assets::Assets,game:&mut Game,world:&impl Ground,r:&sop_render::Renderer,progress:&mut sop_app::progress::Progress,random:&mut SessionRandom,scope:crate::traffic::Scope)->Result<Option<bool>>{
  if self.buses.is_none(){return Ok(None);}
  if self.held||game.paused||game.driving||game.boarding.active()||self.wanted.police().is_some_and(|p|p.arrest.active()){return Ok(None);}
  ensure!(physics.credit_ready()&&!physics.scene.r2_pending_contacts()&&physics.epoch==self.epoch,"Bus E actual same Scene boundary");
  if self.buses.as_ref().unwrap().active(){
   if self.buses.as_ref().unwrap().owner.ride.can_leave(self.runtime.traffic.core_traffic())?{
    self.bus_alight(physics,mvp,assets,game,world,progress,random,scope)?;
   }else{self.buses.as_mut().unwrap().owner.ride.off=true;}
   return Ok(Some(true));
  }
  if game.walker.flight.is_some()||game.walker_support.level!=Some(0){return Ok(None);}
  let Some(id)=self.buses.as_ref().unwrap().owner.boardable(game,&self.runtime.traffic,r)?else{return Ok(None);};
  let actual=physics.owner.as_ref().context("Bus actual foreground owner")?;
  let police=self.wanted.police_mut().context("Bus sole Inspector owner")?;
  let Some(permit)=police.reserve_inspector(self.epoch,&self.ids,&self.roads,&self.runtime.traffic,&self.crowd,&actual.motion,mvp,assets,r)?else{
   self.buses.as_mut().unwrap().owner.hold=Some("inspector_preparing");return Ok(Some(true));
  };
  let bus=self.buses.as_mut().unwrap();
  if let Err(error)=bus.owner.board(game,&mut self.runtime.traffic,r,id){if let Some(i)=police.inspector.as_deref_mut(){i.cancel_trip();}return Err(error);}
  bus.follow.reset().map_err(|e|anyhow::anyhow!("same Bus boarding camera reset: {e:?}"))?;
  crate::native_bus_passenger::board_ticket(&mut bus.pid,progress);
  bus.ticket_was=progress.wallet.has_ticket(progress.clock.t);bus.permit=Some(permit);bus.ride_at=None;
  game.walker.vx=0.;game.walker.vy=0.;self.runtime.traffic.set_bus_passenger(Some(&bus.owner.ride))?;self.people.set_bus_passenger(Some(id));
  Ok(Some(true))
 }
 #[allow(clippy::too_many_arguments,reason="Actual Source alight point, same leased vehicle and shared Inspector transition")]
 pub(crate) fn bus_alight(&mut self,physics:&mut crate::rapier::State,mvp:&sop_app::mvp::Mvp,assets:&crate::traffic::assets::Assets,game:&mut Game,world:&impl Ground,progress:&mut sop_app::progress::Progress,random:&mut SessionRandom,scope:crate::traffic::Scope)->Result<bool>{
  let run=self.wanted.police().and_then(|p|p.inspector.as_deref()).is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide);
  let actual=physics.owner.as_ref().context("Bus same foreground owner")?;
  let bus=self.buses.as_mut().context("actual Bus passenger")?;
  let Some(prepared)=bus.prepare_landing(&self.runtime.traffic,&actual.motion,world,run)?else{return Ok(false);};
  let point=prepared.point();bus.publish_landing(prepared,&mut self.runtime.traffic,game,world)?;self.at=point;
  self.runtime.traffic.set_bus_passenger(None)?;self.people.set_bus_passenger(None);
  if let Some(police)=self.wanted.police_mut(){
   if run{police.inspector_step(physics.owner.as_mut().unwrap(),game,&self.runtime.traffic,&self.crowd,&self.roads,&self.coverage,&mvp.world.index,&self.ids,&assets.police.tracks,&mvp.avatar,&assets.cycles.figures,world,scope,progress,random,0.,false,false,true)?;}
   if let Some(i)=police.inspector.as_deref_mut(){i.cancel_trip();}
  }
  Ok(true)
 }
}
