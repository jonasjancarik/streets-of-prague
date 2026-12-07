//! Pure host ports for the accepted Source bus waiting/fare/check policy.
use crate::{native_buses::State,native_traffic::NativeTraffic};
use anyhow::{Context,Result};
use sop_app::progress::Progress;
use sop_core::{Camera,network::{DriveGraph,DriveEdge},play::Ground,money::PidRide};
use sop_world::streaming::Coverage;
use std::sync::Arc;
/// The actual accepted Run seat follows Traffic readback once, before contacts.
pub fn follow_seat(owner:&State,traffic:&NativeTraffic,game:&mut sop_core::play::Game,world:&impl Ground)->Result<()>{
 if owner.active()&&!owner.ride.lost(traffic.core_traffic())?{
  let seat=owner.ride.seat(traffic.core_traffic())?;
  [game.walker.x,game.walker.y]=seat.position;game.walker.h=seat.heading;
  [game.walker.vx,game.walker.vy]=seat.velocity;game.walker_support.track(world,seat.position[0],seat.position[1]);
 }Ok(())
}
#[allow(clippy::too_many_arguments,reason="Exact Source real-frame ports; no separate clock or controller")]
pub fn scale(owner:&mut State,traffic:&NativeTraffic,coverage:&Coverage,world:&impl Ground,dt:f64,tram_priority:bool,handbrake:bool,throttle:f64,run:bool,wait_scale:&mut f64,pid:&mut PidRide)->Result<f64>{
        pid.update(dt);
        let wait = !tram_priority
            && owner.board.selected.is_some()
            && owner
                .board
                .due
                .iter()
                .filter(|d| d.mine)
                .map(|d| d.eta)
                .fold(f64::INFINITY, f64::min)
                > 8.
            && handbrake
            && throttle == 0.;
        let target = if wait { 12. } else { 1. };
        *wait_scale +=
            (target - *wait_scale) * (dt * if wait { 1.5 } else { 4. }).min(1.);
        if (*wait_scale - target).abs() < 0.02 {
            *wait_scale = target;
        }
        let scale = if owner.active() {
            owner.ride.speed_up(
                traffic.core_traffic(),
                dt,
                run,
                &mut |x, y| coverage.at([x, y]).is_some() && world.ready(x, y),
            )?
        } else {
            *wait_scale
        };

 Ok(scale)
}
#[allow(clippy::too_many_arguments,reason="Source four waiting attempts use the actual accepted candidates/offscreen/RNG")]
pub fn waiting_start(owner:&mut State,traffic:&NativeTraffic,graph:&DriveGraph,edges:&[Arc<DriveEdge>],world:&impl Ground,camera:Camera,radius:f64,random:&mut dyn FnMut()->f64)->Result<()>{
 for _ in 0..4{
  if owner.board.ways.is_empty(){break;}
  let call=owner.board.ways[(random()*owner.board.ways.len()as f64).floor()as usize];
  let back=220.+random()*180.;let along=owner.assets.service.lines[call.line].stops[call.halt].along;
  let mut avoid=|x:f64,y:f64|(x-camera.eye[0]).hypot(y+camera.eye[2])>radius&&(!world.ready(x,y)||world.base_cell(x,y)!=255);
  if owner.select_at(traffic.core_traffic(),graph,call.line,(along-back).max(0.),edges,&mut avoid)?{break;}
 }Ok(())
}
pub fn board_ticket(pid:&mut PidRide,progress:&mut Progress){
 let held=progress.wallet.held().is_some();pid.board(&mut progress.wallet,progress.clock.t);
 if held&&progress.wallet.held().is_none(){progress.ticket_capture=sop_app::persistence::live::TicketCapture::Expired;}
}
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
