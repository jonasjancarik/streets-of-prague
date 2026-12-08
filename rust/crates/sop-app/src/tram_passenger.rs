//! Borrowed Source passenger finish ports. Core owns the one Service/Ride/PID;
//! the host owns its real Inspector permit, player landing and frame cadence.
//! No allocator, movement, clock, body, save schema or service owner lives here.
use anyhow::{Context,Result};
use sop_core::{money::{CHECK_STOP,PidRide,Wallet},trams::{Ride,Service}};
use crate::persistence::live::TicketCapture;

pub struct Frame<'a>{
    pub service:&'a mut Service,
    pub ride:&'a Ride,
    pub pid:&'a mut PidRide,
    pub ticket_was:&'a mut bool,
    pub ride_at:&'a mut Option<bool>,
    pub ticket_capture:&'a mut TicketCapture,
}
impl Frame<'_>{
    /// Once at the existing completed real-frame boundary. `Some(roll)` asks
    /// the actual Inspector owner to validate/start its pre-reserved trip;
    /// `None` only observes its current Tram decision. No inspection/RNG is
    /// invented for an absent port. The returned flag requests the host's SAME
    /// supported alighting transaction; this function never moves the walker.
    pub fn finish(self,wallet:&mut Wallet,now:f64,random:&mut impl FnMut()->f64,inspector:Option<&mut dyn FnMut(Option<f64>)->Result<bool>>)->Result<bool>{
        let Some(id)=self.ride.vehicle else{*self.ride_at=None;return Ok(false);};
        if self.service.driven(id){self.pid.leave();*self.ticket_was=false;*self.ride_at=None;return Ok(false);}
        let held=wallet.held().is_some();let ticket=wallet.has_ticket(now);
        if held&&!ticket{*self.ticket_capture=TicketCapture::Expired;}
        if *self.ticket_was&&!ticket{self.pid.board(wallet,now);}
        *self.ticket_was=ticket;
        let at=self.ride.actual(self.service)?.dwell>0.;
        let check=if *self.ride_at==Some(false)&&at{
            let roll=random();self.pid.check(CHECK_STOP,roll).then_some(roll)
        }else{None};
        let decide=match inspector{
            Some(inspect)=>inspect(check)?,
            None=>{if check.is_some(){return Err(anyhow::anyhow!("actual tram Inspector port absent"));}false},
        };
        // Keep the original error/event order: the stop cursor commits only
        // after successful Inspector admission; hold precedes arrived/landing.
        *self.ride_at=Some(at);
        self.service.actor_mut(id).context("actual tram ride body")?.hold=decide;
        Ok(!decide&&self.ride.arrived(self.service)?)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use sop_core::{clock::Clock,money::{PidState,TICKETS},network::GraphBudget,trams::{Service,board::Board,manual::TrackNet}};
    use std::{cell::Cell,path::PathBuf,sync::Arc};
    #[test]
    #[ignore="requires actual37 Praha routes; SOP_NATIVE_DATA"]
    fn actual_line9_passenger_finish_preserves_stop_rng_ticket_expiry_inspector_hold_and_manual_doors()->Result<()>{
        let root=PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").context("actual Praha")?);
        let index=Arc::new(sop_world::MapIndex::decode(&std::fs::read(root.join("index.json"))?)?);
        let raw=std::fs::read(root.join("lines.json"))?;let document=sop_world::timetables::parse_trams(&raw,Default::default())?;
        let budget=GraphBudget::new(Default::default());let prepared=sop_world::tram_service::PreparedService::prepare_all(index,&document,&raw,&budget,&||false)?;
        assert_eq!((prepared.lines.len(),prepared.population_capacity),(37,442));let clock=Clock{t:43200.,linked_time:false};
        let mut service=Service::new_all(prepared.lines.clone(),&budget,&clock,&mut||0.5)?;
        let route=9;assert_eq!(prepared.lines[route].reference,"9");
        let halt=prepared.lines[route].halts.iter().position(|h|h.name=="Újezd"&&h.platform.as_deref()==Some("B")).context("actual line9 UjezdB")?;
        let p=prepared.lines[route].at(prepared.lines[route].halts[halt].station);
        let mut board=Board::new_all(prepared.lines.clone(),&budget)?;board.update(&service,0.25,[p.x,p.y],true)?;
        assert_eq!(board.selected().context("actual stop selection")?.1.name,"Újezd");
        let id=service.actors().iter().find(|v|v.line==route).context("actual scheduled line9")?.id;
        // Core-policy fixture starts already aboard its actual Source actor.
        // Native ordinary E/model/Scene admission remains the production port;
        // no boolean here claims a renderer or passenger device qualification.
        service.actor_mut(id).unwrap().rider=true;service.actor_mut(id).unwrap().dwell=0.;
        let mut ride=Ride{vehicle:Some(id),..Default::default()};let mut wallet=Wallet::default();let mut pid=PidRide::default();pid.board(&mut wallet,clock.t);
        let mut ticket_was=false;let mut ride_at=None;let mut capture=TicketCapture::Unchanged;let draws=Cell::new(0);
        let mut random=||{draws.set(draws.get()+1);0.};
        for _ in 0..3{assert!(!Frame{service:&mut service,ride:&ride,pid:&mut pid,ticket_was:&mut ticket_was,ride_at:&mut ride_at,ticket_capture:&mut capture}.finish(&mut wallet,clock.t,&mut random,None)?);}
        assert_eq!(draws.get(),0);assert_eq!(pid.left,sop_core::money::GRACE,"paused/unchanged finish does not advance PID or a clock");
        pid.update(10.);assert_eq!(pid.state,Some(PidState::Dodging));let arrived_halt=service.actor(id).unwrap().halt;
        ride.destination=Some(arrived_halt);service.actor_mut(id).unwrap().dwell=18.;
        let decide=Cell::new(true);let mut calls=Vec::new();
        let mut inspect=|roll:Option<f64>|{calls.push(roll);Ok(decide.get())};
        assert!(!Frame{service:&mut service,ride:&ride,pid:&mut pid,ticket_was:&mut ticket_was,ride_at:&mut ride_at,ticket_capture:&mut capture}.finish(&mut wallet,clock.t,&mut random,Some(&mut inspect))?);
        assert_eq!(draws.get(),1);assert!(service.actor(id).unwrap().hold);assert_eq!(pid.state,Some(PidState::Checked));
        decide.set(false);
        assert!(Frame{service:&mut service,ride:&ride,pid:&mut pid,ticket_was:&mut ticket_was,ride_at:&mut ride_at,ticket_capture:&mut capture}.finish(&mut wallet,clock.t,&mut random,Some(&mut inspect))?);
        assert_eq!(draws.get(),1);assert!(!service.actor(id).unwrap().hold);assert_eq!(calls,[Some(0.),None]);
        assert!(wallet.buy_ticket(clock.t,TICKETS[1]));assert_eq!(wallet.balance,9954.);ticket_was=true;ride_at=Some(false);service.actor_mut(id).unwrap().dwell=0.;
        let expired=clock.t+5401.;assert!(!Frame{service:&mut service,ride:&ride,pid:&mut pid,ticket_was:&mut ticket_was,ride_at:&mut ride_at,ticket_capture:&mut capture}.finish(&mut wallet,expired,&mut random,None)?);
        assert!(matches!(capture,TicketCapture::Expired));assert_eq!(pid.state,Some(PidState::Grace));assert_eq!(pid.left,10.);assert!(!ticket_was);assert_eq!(wallet.balance,9954.);
        pid.update(10.);service.actor_mut(id).unwrap().dwell=18.;
        assert!(Frame{service:&mut service,ride:&ride,pid:&mut pid,ticket_was:&mut ticket_was,ride_at:&mut ride_at,ticket_capture:&mut capture}.finish(&mut wallet,expired,&mut random,None).is_err(),"a due inspection cannot be accepted by an absent port");
        assert_eq!(draws.get(),2);assert_eq!(ride_at,Some(false),"failed actual Inspector admission does not commit the stop cursor");
        let net=TrackNet::new(&prepared.lines,&budget)?;service.reserve_takeover()?;
        let v=service.actor(id).unwrap();let (drive,start)=sop_core::trams::manual::Drive::lay(service.line_for(v),v.station,&net,&budget)?;service.takeover(id,drive,start)?;
        service.actor_mut(id).unwrap().manual.as_mut().unwrap().doors=true;let before=service.actor(id).unwrap().station;
        assert!(!Frame{service:&mut service,ride:&ride,pid:&mut pid,ticket_was:&mut ticket_was,ride_at:&mut ride_at,ticket_capture:&mut capture}.finish(&mut wallet,expired,&mut random,None)?);
        assert_eq!(draws.get(),2);assert!(service.actor(id).unwrap().manual.as_ref().unwrap().doors);assert_eq!(service.actor(id).unwrap().station,before);assert_eq!(ride_at,None);assert_eq!(pid.state,None);assert_eq!(clock.t,43200.);
        Ok(())
    }
}
