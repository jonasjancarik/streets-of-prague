//! Receipt/input retention for the existing host accumulator. No Game/Scene
//! clock lives here: only `WebGame.steps` acknowledges actual world ticks.
use anyhow::{Result,ensure};
use sop_core::driving::Controls;
pub(crate) const DT:f64=1./60.;
/// Existing real-frame FX consumer admits <=.05s. Preserve every elapsed
/// nominal slice, including a bounded variable RAF frame, without a new clock.
pub(crate) fn nominal_deltas(real:f64)->impl Iterator<Item=f64>{
    let count=(real/DT).ceil().max(1.)as usize;
    std::iter::repeat_n(real/count as f64,count)
}
#[derive(Clone,Copy)]
struct Pending{input:Controls,real_dt:f64,scale:f64,before:u64,due:u64,serial:u64,planned:bool,bus:Controls,stage:u8}
#[derive(Clone,Copy,Default,serde::Serialize)]
pub(crate) struct Receipt{
    pub serial:u64,pub completed:u64,pub complete:bool,pub mode:&'static str,
    pub real_dt:f64,pub scale:f64,pub world_before:u64,pub world_due:u64,
    pub world_accepted:u64,pub world_remaining:u64,pub world_discarded:u64,pub remainder:f64,
}
/// Accepted world animation and unscaled frame/view time remain distinct.
#[derive(Clone,Copy,Default)]
pub(crate) struct Presentation{pub world:f64,pub controlled:f64,pub view:ViewTime}
#[derive(Clone,Copy,Default,PartialEq,Eq)]
pub(crate) struct BodyOwner{pub epoch:u64,pub id:Option<u64>,pub role:u8,pub original:bool}
#[derive(Clone,Copy,Default)]
pub(crate) struct ViewTime{pub seconds:f64}
impl ViewTime{
    /// Drain genuine deferred real time in the existing <=8 nominal-frame
    /// window. No time is clamped/discarded and no extra picture is submitted.
    pub fn steps(self)->impl Iterator<Item=f64>{
        let count=(self.seconds/(8.*DT)).ceil().max(1.)as usize;
        std::iter::repeat_n(self.seconds/count as f64,count)
    }
}
#[derive(Default)]
pub(crate) struct State{pending:Option<Pending>,serial:u64,completed:u64,last:Receipt,presentation:Presentation,body_owner:Option<BodyOwner>}
pub(crate) const CPU_BYTES:usize=std::mem::size_of::<State>();
impl State{
    pub fn accept_world(&mut self,owner:BodyOwner,dt:f64){
        if self.body_owner!=Some(owner){self.presentation.controlled=0.;self.body_owner=Some(owner);}
        self.presentation.world+=dt;self.presentation.controlled+=dt;
    }
    pub fn defer_view(&mut self,real:f64){self.presentation.view.seconds+=real;}
    pub fn take_presentation(&mut self,owner:BodyOwner)->Presentation{
        if self.body_owner!=Some(owner){self.presentation.controlled=0.;}
        std::mem::take(&mut self.presentation)
    }
    #[cfg(test)]
    pub fn defer_presentation(&mut self,world:f64,real:f64){self.accept_world(BodyOwner::default(),world);self.defer_view(real);}
    /// A cancelled pending frame owes only its already accepted portion. The
    /// exact world counter stays authoritative; unaccepted debt is discarded.
    pub fn interrupted(&self,world:u64)->Presentation{
        let Some(p)=self.pending.filter(|p|p.planned&&p.due>0)else{return Presentation::default()};
        let accepted=world.checked_sub(p.before).expect("accepted world interruption");
        Presentation{world:accepted as f64*DT,controlled:0.,view:ViewTime{seconds:p.real_dt*accepted as f64/p.due as f64}}
    }
    pub fn reset(&mut self){self.discard();self.presentation=Presentation::default();self.body_owner=None;}
    pub fn pending(&self)->bool{self.pending.is_some()}
    pub fn completed(&self)->u64{self.completed}
    pub fn receipt(&self)->Receipt{self.last}
    pub fn begin_call(&mut self,world:u64,remainder:f64){
        self.last=Receipt{serial:self.serial,completed:self.completed,mode:"preparing",world_before:world,remainder,..Default::default()};
        self.end_call(world,remainder);
    }
    pub fn end_call(&mut self,world:u64,remainder:f64){
        if self.pending.is_none()&&!self.last.complete{self.last.world_before=world;self.last.remainder=remainder;}
        if let Some(p)=self.pending{
            let accepted=world.checked_sub(p.before).expect("monotonic accepted world counter");
            self.last=Receipt{serial:p.serial,completed:self.completed,complete:false,mode:if p.planned{"world"}else{"preparing"},real_dt:p.real_dt,scale:p.scale,
                world_before:p.before,world_due:p.due,world_accepted:accepted,world_remaining:p.due.checked_sub(accepted).expect("accepted world ticks exceed retained frame"),world_discarded:0,remainder};
        }
    }
    pub fn planned(&self)->bool{self.pending.is_some_and(|p|p.planned)}
    pub fn real_dt(&self)->Result<f64>{Ok(self.pending.ok_or_else(||anyhow::anyhow!("host retained frame absent"))?.real_dt)}
    pub fn bus_controls(&self)->Result<Controls>{Ok(self.pending.ok_or_else(||anyhow::anyhow!("host retained bus input absent"))?.bus)}
    pub fn bus_stage(&self)->u8{self.pending.map_or(0,|p|p.stage)}
    pub fn bus_stage_done(&mut self,stage:u8){if let Some(p)=self.pending.as_mut(){p.stage=stage;}}
    pub fn prepare(&mut self,input:Controls,bus:Controls,real_dt:f64,world:u64)->Result<()>{
        ensure!(self.pending.is_none()&&real_dt.is_finite()&&(0. ..=8.*DT).contains(&real_dt),"host retained frame admission");
        let serial=self.serial.checked_add(1).ok_or_else(||anyhow::anyhow!("host frame receipt overflow"))?;
        self.serial=serial;self.pending=Some(Pending{input,bus,real_dt,scale:1.,before:world,due:0,serial,planned:false,stage:0});
        self.end_call(world,0.);Ok(())
    }
    pub fn plan(&mut self,scale:f64,accumulator:f64)->Result<()>{
        ensure!(scale.is_finite()&&(1. ..=12.).contains(&scale)&&accumulator.is_finite()&&accumulator>=0.,"host Source frame scale/accumulator");
        let due=((accumulator+1e-12)/DT).floor()as u64;
        ensure!(due<=96,"host Source scaled frame allowance");
        let p=self.pending.as_mut().ok_or_else(||anyhow::anyhow!("host planning absent frame"))?;
        ensure!(!p.planned,"host frame already planned");p.scale=scale;p.due=due;p.planned=true;
        let world=p.before;self.end_call(world,accumulator);Ok(())
    }
    #[cfg(test)]
    pub fn begin(&mut self,input:Controls,real_dt:f64,scale:f64,world:u64,accumulator:f64)->Result<()>{
        self.prepare(input,input,real_dt,world)?;self.plan(scale,accumulator)
    }
    pub fn controls(&self,world:u64)->Result<Controls>{
        let p=self.pending.ok_or_else(||anyhow::anyhow!("host actual retained input absent"))?;
        let mut input=p.input;
        // The edge is offered to the retained Source step until that step
        // acknowledges it, then never to later scaled world ticks.
        if world>p.before{input.jump=false;}
        Ok(input)
    }
    pub fn finish(&mut self,world:u64,remainder:f64)->Result<()>{
        let p=self.pending.ok_or_else(||anyhow::anyhow!("host finishing absent frame"))?;
        ensure!(p.planned&&world.checked_sub(p.before)==Some(p.due)&&remainder.is_finite()&&(0. ..DT).contains(&remainder),"host frame completion/accepted-world receipt");
        let completed=self.completed.checked_add(1).ok_or_else(||anyhow::anyhow!("host completed frame overflow"))?;
        self.end_call(world,remainder);self.pending=None;self.completed=completed;
        self.last.completed=completed;self.last.complete=true;Ok(())
    }
    pub fn idle(&mut self,mode:&'static str,real_dt:f64,world:u64,remainder:f64)->Result<()>{
        ensure!(self.pending.is_none(),"modal frame cannot replace retained world input");
        self.serial=self.serial.checked_add(1).ok_or_else(||anyhow::anyhow!("host frame receipt overflow"))?;
        self.completed=self.completed.checked_add(1).ok_or_else(||anyhow::anyhow!("host completed frame overflow"))?;
        self.last=Receipt{serial:self.serial,completed:self.completed,complete:true,mode,real_dt,scale:1.,world_before:world,remainder,..Default::default()};Ok(())
    }
    /// Existing explicit pause/load/transition/recovery boundaries discard only
    /// unaccepted scheduling debt. A Source owner's own continuation survives
    /// under its existing epoch/event rules; no old time catches up on resume.
    pub fn discard(&mut self){if self.pending.is_some(){self.last.world_discarded=self.last.world_remaining;}self.pending=None;self.last.complete=false;self.last.mode="discarded";self.last.world_remaining=0;self.last.remainder=0.;}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn nominal_frames_scaled_world_and_held_input_have_exact_distinct_receipts()->Result<()>{
        let mut s=State::default();let mut accumulator=DT*0.37;let mut world=0;let mut expected=accumulator;let mut begins=0;
        for count in [1,5,6,8]{for _ in 0..count{
            let scale=if begins%2==0{1.275}else{12.};let input=Controls{throttle:0.65,handbrake:true,jump:true,..Default::default()};
            s.begin_call(world,accumulator);accumulator+=DT*scale;expected+=DT*scale;s.begin(input,DT,scale,world,accumulator)?;begins+=1;
            let due=s.receipt().world_due;let split=due.min(1);let before=world;
            for _ in 0..split{assert!(s.controls(world)?.jump);world+=1;accumulator=(accumulator-DT).max(0.);}
            s.end_call(world,accumulator);let serial=s.receipt().serial;
            if split<due{
                assert!(!s.receipt().complete);assert_eq!(s.completed(),begins-1);
                // Queue/readiness polls do not begin another frame/PID/Board,
                // consume real dt, overwrite controls or acknowledge completion.
                for _ in 0..4{s.begin_call(world,accumulator);assert_eq!(s.receipt().serial,serial);assert_eq!(s.controls(world)?.throttle,0.65);assert!(!s.controls(world)?.jump);}
            }
            while accumulator+1e-12>=DT{world+=1;accumulator=(accumulator-DT).max(0.);}
            s.finish(world,accumulator)?;assert_eq!(world-before,due);assert_eq!(s.completed(),begins);assert!(s.receipt().complete);
            assert!((world as f64*DT+accumulator-expected).abs()<1e-10);
        }}
        assert_eq!(begins,20);assert_eq!(s.completed(),20);assert!(world>20);Ok(())
    }
    #[test]
    fn bus_prelude_hold_keeps_once_only_board_watch_and_original_input()->Result<()>{
        let mut s=State::default();let input=Controls{throttle:0.65,handbrake:true,..Default::default()};
        s.prepare(input,input,DT,24)?;let serial=s.receipt().serial;let mut watch=0;let mut board=0;
        for poll in 0..5{
            s.begin_call(24,DT*0.37);assert!(s.pending());assert!(!s.planned());
            if s.bus_stage()==0{watch+=1;s.bus_stage_done(1);}
            // Actual alight can hold before Board; selection can hold after it.
            if poll==0{continue;}
            if s.bus_stage()==1{s.bus_stage_done(2);}
            if s.bus_stage()==2{board+=1;s.bus_stage_done(3);}
            assert_eq!(s.receipt().serial,serial);assert_eq!(s.controls(24)?.throttle,0.65);assert_eq!(s.real_dt()?,DT);
            assert_eq!(s.completed(),0);assert_eq!(s.receipt().world_accepted,0);
        }
        // Completed nominal frames can share one paid picture/Flight window.
        // If a later frame holds, their visual time is retained until publication.
        s.defer_presentation(DT*6.,DT);s.defer_presentation(DT*12.,DT);
        assert_eq!((watch,board),(1,1));let mut accumulator=DT*12.37;s.plan(12.,accumulator)?;
        assert!(s.planned());let mut world=24;while accumulator+1e-12>=DT{world+=1;accumulator=(accumulator-DT).max(0.);}
        s.finish(world,accumulator)?;assert_eq!(s.completed(),1);assert_eq!(s.receipt().world_accepted,12);
        s.defer_presentation(DT*12.,DT);let shown=s.take_presentation(BodyOwner::default());assert!((shown.world-DT*30.).abs()<1e-12);assert!((shown.view.steps().sum::<f64>()-DT*3.).abs()<1e-12);assert_eq!(s.take_presentation(BodyOwner::default()).world,0.);
        s.defer_presentation(DT,DT);s.reset();assert_eq!(s.take_presentation(BodyOwner::default()).world,0.);Ok(())
    }
    #[test]
    fn actual_r185_partial_wait_and_pause_load_cancel_do_not_replay_or_ack_debt()->Result<()>{
        // R185 recorded seven accepted ticks for six requested frames. The old
        // API exposed neither scale nor residual;2.65 models a bounded scaled
        // frame with eight further owed ticks, not invented failure telemetry.
        let mut s=State::default();let mut world=24;let mut accumulator=0.1*2.65;
        s.begin(Controls{handbrake:true,..Default::default()},0.1,2.65,world,accumulator)?;
        assert_eq!(s.receipt().world_due,15);
        for _ in 0..7{world+=1;accumulator-=DT;}
        s.end_call(world,accumulator);assert_eq!(s.receipt().world_accepted,7);assert_eq!(s.receipt().world_remaining,8);assert_eq!(s.completed(),0);
        assert!(s.finish(world,accumulator).is_err());
        while accumulator+1e-12>=DT{world+=1;accumulator=(accumulator-DT).max(0.);}
        s.finish(world,accumulator)?;assert_eq!(s.completed(),1);assert_eq!(s.receipt().world_accepted,15);
        for _ in ["pause","load","cancel","recovery"]{
            accumulator+=DT*12.;s.begin(Controls{throttle:1.,..Default::default()},DT,12.,world,accumulator)?;
            world+=1;accumulator-=DT;s.end_call(world,accumulator);
            let completed=s.completed();s.discard();accumulator=0.;assert!(!s.pending());assert_eq!(s.completed(),completed);
            s.idle("paused",0.,world,accumulator)?;assert_eq!(s.receipt().world_accepted,0);
            accumulator+=DT;s.begin(Controls::default(),DT,1.,world,accumulator)?;world+=1;accumulator=(accumulator-DT).max(0.);s.finish(world,accumulator)?;
            assert_eq!(s.receipt().world_accepted,1,"no paused/cancelled time catches up");
        }Ok(())
    }
}
