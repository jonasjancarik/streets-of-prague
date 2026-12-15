//! Pure host ports for the accepted Source bus waiting/fare/check policy.
use crate::{native_buses::State,native_traffic::NativeTraffic};
use anyhow::{Context,Result};
use sop_app::progress::Progress;
use sop_core::{play::Ground,money::PidRide};
#[cfg(target_arch="wasm32")]
use sop_core::network::{DriveGraph,DriveEdge};
#[cfg(target_arch="wasm32")]
use std::sync::Arc;
pub(crate) enum RecoveryLanding{Inactive,Preparing([f64;2]),Ready(PreparedRecoveryLanding)}
pub(crate) struct PreparedRecoveryLanding{epoch:u32,landing:crate::native_buses::Landing,heading:f64}
impl PreparedRecoveryLanding{pub(crate) fn point(&self)->[f64;2]{self.landing.point}}
/// Same Source leaveBus query used by ordinary/fatal exits in both hosts.
pub(crate) fn recovery_landing(owner:Option<&State>,traffic:&NativeTraffic,motion:&crate::native_motion::NativeMotion,world:&impl Ground,run:bool)->Result<RecoveryLanding>{
 let Some(owner)=owner.filter(|o|o.active())else{return Ok(RecoveryLanding::Inactive);};
 let id=owner.ride.vehicle.context("wasted bus actual lease")?;
 let vehicle=traffic.vehicle(id).or_else(||motion.vehicle(id)).context("wasted bus actual body")?;
 let exit=owner.ride.exit_at(vehicle)?;
 let mut missing=None;
 let point=sop_world::placement::nearest_walkable(|x,y|{
    let cell = sop_core::support::untracked_cell(world, x, y);
    if cell.is_none() { missing = Some([x, y]); }
    cell.context("wasted bus actual landing preparing")
 },exit.position[0],exit.position[1],60.);
 if let Some(point)=missing{return Ok(RecoveryLanding::Preparing(point));}
 let point=point?;
 if run{for side in [0.,1.,-1.]{let h=exit.heading+side*std::f64::consts::FRAC_PI_2;let d=if side==0.{0.}else{1.5};let p=[point[0]+h.cos()*d,point[1]+h.sin()*d];if !world.ready(p[0],p[1]){return Ok(RecoveryLanding::Preparing(p));}}}
 let route=owner.route_of(id).context("wasted bus actual route")?;
 let halt=traffic.core_traffic().bus_agent(id).and_then(|a|a.bus()).map_or_else(||owner.last_halt(id).unwrap_or(0),|r|r.stop);
 Ok(RecoveryLanding::Ready(PreparedRecoveryLanding{epoch:owner.epoch,landing:crate::native_buses::Landing{id,route,halt,exit:exit.position,point},heading:exit.heading}))
}
pub(crate) fn publish_recovery_landing(owner:&mut State,prepared:PreparedRecoveryLanding,traffic:&mut NativeTraffic,game:&mut sop_core::play::Game,world:&impl Ground)->Result<()>{
 anyhow::ensure!(owner.epoch==prepared.epoch&&owner.ride.vehicle==Some(prepared.landing.id),"wasted bus full identity changed");
 let point=prepared.landing.point;
 anyhow::ensure!(world.ready(point[0],point[1]),"wasted bus ready landing changed");
 owner.leave(traffic,Some(prepared.landing))?;
 [game.walker.x,game.walker.y]=point;game.walker.h=prepared.heading;game.walker.vx=0.;game.walker.vy=0.;game.walker_support.track(world,point[0],point[1]);Ok(())
}
/// The actual accepted Run seat follows Traffic readback once, before contacts.
pub fn follow_seat(owner:&State,traffic:&NativeTraffic,game:&mut sop_core::play::Game,world:&impl Ground)->Result<()>{
 if owner.active()&&!owner.ride.lost(traffic.core_traffic())?{
  let seat=owner.ride.seat(traffic.core_traffic())?;
  [game.walker.x,game.walker.y]=seat.position;game.walker.h=seat.heading;
  [game.walker.vx,game.walker.vy]=seat.velocity;game.walker_support.track(world,seat.position[0],seat.position[1]);
 }Ok(())
}
/// Source main.ts has one waiting ramp for the departure board and an
/// approaching taxi. A ride temporarily owns the scale used for world steps.
pub fn wait_frame(previous: f64, dt: f64, eta: Option<f64>, coming: bool, held: bool, movement: f64) -> (f64, bool) {
    let waiting = (coming || eta.is_some_and(|s| s > 8.)) && held && movement == 0.;
    let target = if waiting { 12. } else { 1. };
    let next = previous + (target - previous) * (dt * if waiting { 1.5 } else { 4. }).min(1.);
    let scale = if (next - target).abs() < 0.02 { target } else { next };
    (scale, waiting)
}

/// Preserve the existing shared bus-only caller. Native combines all
/// waiting and ride choices in the host before taking any world steps.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments, reason = "Existing shared bus frame inputs")]
pub fn scale(
    owner: &mut State, traffic: &NativeTraffic, coverage: &sop_world::streaming::Coverage,
    world: &impl Ground, dt: f64, tram_priority: bool, handbrake: bool, throttle: f64,
    run: bool, wait_scale: &mut f64, pid: &mut PidRide,
) -> Result<f64> {
    pid.update(dt);
    let eta = if tram_priority { None } else { board_eta(owner) };
    *wait_scale = wait_frame(*wait_scale, dt, eta, false, handbrake, throttle).0;
    Ok(if owner.active() {
        owner.ride.speed_up(traffic.core_traffic(), dt, run,
            &mut |x, y| coverage.at([x, y]).is_some() && world.ready(x, y))?
    } else {
        *wait_scale
    })
}

pub fn board_eta(owner: &State) -> Option<f64> {
    owner.board.selected.as_ref()?;
    Some(owner.board.due.iter().filter(|d| d.mine).map(|d| d.eta)
        .fold(f64::INFINITY, f64::min))
}
#[cfg(target_arch="wasm32")]
#[allow(clippy::too_many_arguments,reason="Source four waiting attempts use the actual accepted candidates/offscreen/RNG")]
pub fn waiting_start(owner:&mut State,traffic:&NativeTraffic,graph:&DriveGraph,edges:&[Arc<DriveEdge>],world:&impl Ground,centre:[f64;2],radius:f64,random:&mut dyn FnMut()->f64)->Result<()>{
 for _ in 0..4{
  if owner.board.ways.is_empty(){break;}
  let call=owner.board.ways[(random()*owner.board.ways.len()as f64).floor()as usize];
  let back=220.+random()*180.;let along=owner.assets.service.lines[call.line].stops[call.halt].along;
  let mut avoid=|x:f64,y:f64|(x-centre[0]).hypot(y-centre[1])>radius&&(!world.ready(x,y)||world.base_cell(x,y)!=255);
  if owner.select_at(traffic.core_traffic(),graph,call.line,(along-back).max(0.),edges,&mut avoid)?{break;}
 }Ok(())
}
pub fn board_ticket(pid:&mut PidRide,progress:&mut Progress){
 let held=progress.wallet.held().is_some();pid.board(&mut progress.wallet,progress.clock.t);
 if held&&progress.wallet.held().is_none(){progress.ticket_capture=sop_app::persistence::live::TicketCapture::Expired;}
}
// The Wasm bus host includes this module directly. Native presents the
// purchase through TicketNotice, using the same PidRide and wallet.
#[cfg(target_arch = "wasm32")]
pub fn buy_ticket(pid:&mut PidRide,progress:&mut Progress,index:usize)->Result<bool>{
 let ticket=*sop_core::money::TICKETS.get(index).context("actual PID ticket index")?;
 let bought=pid.buy(&mut progress.wallet,progress.clock.t,ticket);
 if bought{progress.ticket_capture=sop_app::persistence::live::TicketCapture::Purchased;}Ok(bought)
}
#[allow(clippy::too_many_arguments,reason="Same exact Inspector/PID/Traffic owner and once real-frame stop transition")]
pub fn finish(owner:&mut State,traffic:&mut NativeTraffic,pid:&mut PidRide,permit:Option<&crate::native_police::inspector::NoTicketPermit>,mut inspector:Option<&mut crate::native_police::inspector::Inspector>,ticket_was:&mut bool,ride_at:&mut Option<bool>,progress:&mut Progress,epoch:u64,point:[f64;2],draw:&mut dyn FnMut()->f64)->Result<()>{
 let ticket=progress.wallet.has_ticket(progress.clock.t);
 if *ticket_was&&!ticket{pid.board(&mut progress.wallet,progress.clock.t);progress.ticket_capture=sop_app::persistence::live::TicketCapture::Expired;}
 *ticket_was=ticket;
 if !owner.ride.lost(traffic.core_traffic())?{
  let at=owner.ride.at_stop(traffic.core_traffic())?;
  if *ride_at==Some(false)&&at{
   let roll=draw();if pid.check(sop_core::money::CHECK_STOP,roll){inspector.as_deref_mut().context("bus actual Inspector")?.start_tram(permit.context("bus actual Inspector permit")?,epoch,point,roll)?;}
  }
  *ride_at=Some(at);
  if inspector.is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide&&i.core.place==sop_core::inspector::Where::Tram){traffic.hold_bus(owner.ride.vehicle.unwrap())?;}
 }Ok(())
}
