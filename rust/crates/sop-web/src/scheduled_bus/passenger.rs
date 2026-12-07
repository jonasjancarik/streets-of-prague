//! Ordinary input ports for the SAME accepted Native Bus ride/Inspector rules.
use super::*;
use sop_core::{play::{Game,Ground},random::SessionRandom};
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
  crate::native_bus_passenger::board_ticket(&mut bus.pid,progress);
  bus.ticket_was=progress.wallet.has_ticket(progress.clock.t);bus.permit=Some(permit);bus.ride_at=None;
  game.walker.vx=0.;game.walker.vy=0.;self.runtime.traffic.set_bus_passenger(Some(&bus.owner.ride))?;
  Ok(Some(true))
 }
 #[allow(clippy::too_many_arguments,reason="Actual Source alight point, same leased vehicle and shared Inspector transition")]
 pub(crate) fn bus_alight(&mut self,physics:&mut crate::rapier::State,mvp:&sop_app::mvp::Mvp,assets:&crate::traffic::assets::Assets,game:&mut Game,world:&impl Ground,progress:&mut sop_app::progress::Progress,random:&mut SessionRandom,scope:crate::traffic::Scope)->Result<bool>{
  let bus=self.buses.as_ref().context("actual Bus passenger")?;
  let id=bus.owner.ride.vehicle.context("Bus actual passenger lease")?;
  let actual=physics.owner.as_ref().context("Bus same foreground owner")?;
  let vehicle=self.runtime.traffic.vehicle(id).or_else(||actual.motion.vehicle(id)).context("Bus passenger lost actual leased body")?;
  let exit=bus.owner.ride.exit_at(vehicle)?;
  let mut missing=None;
  let point=sop_world::placement::nearest_walkable(|x,y|{if !world.ready(x,y){missing=Some([x,y]);anyhow::bail!("Bus landing preparing");}Ok(world.base_cell(x,y))},exit.position[0],exit.position[1],60.);
  if missing.is_some(){self.buses.as_mut().unwrap().landing_wait=Some(exit.position);return Ok(false);}
  let point=point?;
  let run=self.wanted.police().and_then(|p|p.inspector.as_deref()).is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide);
  if run{for side in [0.,1.,-1.]{let angle=exit.heading+side*std::f64::consts::FRAC_PI_2;let d=if side==0.{0.}else{1.5};if !world.ready(point[0]+angle.cos()*d,point[1]+angle.sin()*d){self.buses.as_mut().unwrap().landing_wait=Some(exit.position);return Ok(false);}}}
  let route=bus.owner.route_of(id).context("Bus actual landing line")?;
  let halt=self.runtime.traffic.core_traffic().bus_agent(id).and_then(|a|a.bus()).map_or_else(||bus.owner.last_halt(id).unwrap_or(0),|b|b.stop);
  let bus=self.buses.as_mut().unwrap();
  bus.owner.leave(&mut self.runtime.traffic,Some(crate::native_buses::Landing{id,route,halt,exit:exit.position,point}))?;
  [game.walker.x,game.walker.y]=point;game.walker.h=exit.heading;game.walker.vx=0.;game.walker.vy=0.;game.walker_support.track(world,point[0],point[1]);
  bus.landing_wait=None;bus.permit=None;bus.ride_at=None;bus.pid.leave();self.at=point;
  self.runtime.traffic.set_bus_passenger(None)?;
  if let Some(police)=self.wanted.police_mut(){
   if run{police.inspector_step(physics.owner.as_mut().unwrap(),game,&self.runtime.traffic,&self.crowd,&self.roads,&self.coverage,&mvp.world.index,&self.ids,&assets.police.tracks,&mvp.avatar,&assets.cycles.figures,world,scope,progress,random,0.,false,false,true)?;}
   if let Some(i)=police.inspector.as_deref_mut(){i.cancel_trip();}
  }
  Ok(true)
 }
}
