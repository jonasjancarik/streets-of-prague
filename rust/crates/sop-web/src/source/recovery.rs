//! Foreground fatal effects and the existing hospital placement prefix.
use super::*;
use sop_core::{driving::Controls,random::SessionRandom};
impl State{
 pub(crate) fn reset_recovery_after_scene(&mut self){self.recovery=Default::default();self.recovery_prefix=None;self.recovery_arrival=None;if self.traffic.is_none(){self.grounds=None;}}
 pub(crate) fn hurt_foot(&mut self,game:&mut Game,progress:&mut sop_app::progress::Progress,points:f64,random:&mut SessionRandom)->Result<()> {
  if let Some(city)=self.traffic.as_mut(){crate::recovery::hurt_city(&mut self.recovery,game,progress,points,&mut city.wanted,&mut||random.draw())?;}
  else{crate::recovery::hurt_foot(&mut self.recovery,game,progress,points,None,None,&mut||random.draw())?;}
  Ok(())
 }
 /// Police inserts arrest between these exact two shared Recovery phases.
 /// Without Police there is no arrest actor/roster to manufacture. The receipt
 /// retains completion while real hospital support prepares in SourceJob.
 pub(crate) fn foreground_prefix(&mut self,game:&mut Game,progress:&mut sop_app::progress::Progress,random:&mut SessionRandom,step:u64,mut controls:Controls)->Result<Option<Controls>>{
  if self.traffic.is_some(){return Ok(Some(controls));}
  use crate::recovery::{Prefix,Sequence};
  let sequence=if let Some(p)=self.physics.as_ref(){
   if !p.credit_ready(){return Ok(None);}
   Sequence::Scene{epoch:p.epoch,sequence:p.scene.r2_next_sequence().map_err(|e|anyhow::anyhow!("Source recovery actual next solve: {e:?}"))?}
  }else{Sequence::Foreground{step}};
  if self.recovery_prefix.is_some_and(|p|p.sequence!=sequence){
   ensure!(self.recovery_arrival.is_none(),"Source recovery arrival cannot cross a solve");
   self.recovery_prefix=None;
  }
  if self.recovery_prefix.is_none(){
   // Session advances its ordinary clock only after this step accepts.
   let mut clock=progress.clock;let frozen=self.recovery.state.before_arrest(&mut clock,1./60.);
   self.recovery.after_arrest(game,progress,random,&self.index,Default::default(),1./60.)?;
   if let Some(hospital)=self.recovery.pending{self.recovery_arrival=Some(crate::native_onfoot_arrival::Arrival::new(hospital.local));}
   self.recovery_prefix=Some(Prefix{sequence,frozen});
  }
  if let Some(arrival)=self.recovery_arrival.as_mut(){
   let ground=SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&self.cache,index:&self.index,coverage:&self.coverage},roofs:&self.roofs,sources:&self.sources,grounds:self.grounds.as_ref()};
   let mut hold=None;
   if !crate::native_onfoot_arrival::place(arrival,&mut hold,game,&ground)?{
    if let Some(p)=self.physics.as_mut(){p.wait=Some("actual_recovery_hospital_support");}
    return Ok(None);
   }
   self.recovery_arrival=None;self.recovery.pending=None;game.camera.fresh=true;
  }
  if self.recovery_prefix.as_ref().is_some_and(|p|p.frozen){controls.throttle=0.;controls.steer=0.;controls.aim=None;controls.run=false;controls.handbrake=true;}
  Ok(Some(controls))
 }
}
