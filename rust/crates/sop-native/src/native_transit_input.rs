//! Source uses held Space to wait, independently of vehicle brakes and jump edges.
use winit::keyboard::KeyCode;

pub fn wait_held(brake: bool, space: bool, flight: bool) -> bool {
    brake || (space && !flight)
}

pub use crate::native_bus_passenger::wait_frame;

pub fn stop_step(key: KeyCode) -> Option<i32> {
    match key {
        KeyCode::KeyW | KeyCode::ArrowUp => Some(-1),
        KeyCode::KeyS | KeyCode::ArrowDown => Some(1),
        _ => None,
    }
}

pub fn junction(metres:f64,choices:usize)->bool{
    metres<400. && choices>1
}
pub fn distance(metres:f64)->f64{
    (sop_core::money::js_round(metres/10.)*10.).max(0.)
}

use sop_core::{city_identity::CityActorId,trams::TramId};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Choices {
    Bus(CityActorId,usize,usize),
    Tram(TramId,[usize;6],usize),
    Turn(TramId,[Option<usize>;3]),
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Choice { Bus(usize), Tram(usize), Turn(i8) }
impl Choices {
    pub fn bus(owner:&crate::native_buses::State,traffic:&crate::native_traffic::NativeTraffic)->Option<Self>{
        let range=owner.ride.upcoming(traffic.core_traffic()).ok()?;
        Some(Self::Bus(owner.ride.vehicle?,range.start,range.end))
    }
    pub fn tram(state:&crate::native_tram_main::State)->Option<Self>{
        if state.takeover.is_some() || state.takeover_requested.is_some(){return None;}
        let owner=state.owner.as_ref()?;
        let vehicle=owner.ride.vehicle?;
        let actor=owner.ride.actual(&owner.service).ok()?;
        if let Some(d)=&actor.manual {
            if !junction(d.junction,d.options.len()){return None;}
            return Some(Self::Turn(vehicle,[1,0,-1].map(|turn|d.options.iter().find(|o|o.turn==turn).map(|o|o.node))));
        }
        let (stops,count)=owner.ride.upcoming(&owner.service).ok()?;
        Some(Self::Tram(vehicle,stops,count))
    }
    fn pick(self,row:usize)->Option<Choice>{
        match self {
            Self::Bus(_,first,end)=>{
                let stop=first.checked_add(row.checked_sub(3)?)?;
                (stop<end).then_some(Choice::Bus(stop))
            }
            Self::Tram(_,stops,n)=>{
                let index=row.checked_sub(3)?;
                stops.get(..n)?.get(index).copied().map(Choice::Tram)
            }
            Self::Turn(_,options)=>{
                let i=row.checked_sub(4)?;
                options.get(i)?.map(|_|Choice::Turn([1,0,-1][i]))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Card {
    revision:u64,
    offset:usize,
    choices:Choices,
}
impl Card {
    pub fn published(renderer:&sop_render::Renderer,rows:&[String],choices:Option<Choices>)->Option<Self>{
        let choices=choices?;
        let visible=renderer.hud_lines()?;
        if !visible.ends_with(rows){return None;}
        Some(Self {revision:renderer.hud_layout()?.revision,offset:visible.len()-rows.len(),choices})
    }
}
impl crate::App {
    pub(super) fn transit_pick(&self,x:f64,y:f64)->Option<Choice>{
        let card=self.transit_card?;
        let gpu=self.gpu.as_ref()?;
        let layout=gpu.renderer.hud_layout()?;
        let size=self.window.as_ref()?.inner_size();
        if card.revision!=layout.revision || (size.width,size.height)!=(layout.width,layout.height)
            || (gpu.config.width,gpu.config.height)!=(layout.width,layout.height){return None;}
        let (row,_)=layout.cell_at(x,y)?;
        let choice=card.choices.pick(row.checked_sub(card.offset)?)?;
        let live=match choice {
            Choice::Bus(_)=>Choices::bus(self.bus_service.owner.as_ref()?,self.city_traffic.as_ref()?),
            _=>Choices::tram(&self.tram_service),
        };
        (live==Some(card.choices)).then_some(choice)
    }
    // Both Source strips act on pointerdown. A release must never replay it.
    pub(super) fn transit_press(&mut self,choice:Choice)->anyhow::Result<()>{
        use anyhow::Context;
        match choice {
            Choice::Bus(stop)=>{
                let traffic=self.city_traffic.as_ref().context("missing bus population")?;
                self.bus_service.owner.as_mut().context("missing bus seat")?.ride.select(traffic.core_traffic(),stop)?;
            }
            Choice::Tram(stop)=>{
                let owner=self.tram_service.owner.as_mut().context("missing tram seat")?;
                let (stops,n)=owner.ride.upcoming(&owner.service)?;
                anyhow::ensure!(stops[..n].contains(&stop),"tram stop no longer ahead");
                owner.ride.destination=(owner.ride.destination!=Some(stop)).then_some(stop);
            }
            Choice::Turn(turn)=>{
                let owner=self.tram_service.owner.as_mut().context("missing manual tram")?;
                let id=owner.ride.vehicle.context("missing tram identity")?;
                owner.service.actor_mut(id).and_then(|a|a.manual.as_mut()).context("missing tram driver")?.choose(turn);
            }
        }
        self.transit_card=None;
        if let Some(w)=&self.window{w.request_redraw();}
        Ok(())
    }
}

#[cfg(test)]
mod strip_tests{
    use super::*;
    #[test]
    fn looped_stops_and_signed_turns_never_select_a_blank_or_fare_row(){
        let id=TramId(7);
        let stops=Choices::Tram(id,[8,9,0,1,0,0],4);
        for (row,want) in [(2,None),(3,Some(8)),(4,Some(9)),(5,Some(0)),(6,Some(1)),(7,None),(9,None)]{
            assert_eq!(stops.pick(row),want.map(Choice::Tram));
        }
        let turns=Choices::Turn(id,[Some(50),None,Some(4)]);
        assert_eq!(turns.pick(4),Some(Choice::Turn(1)));
        assert_eq!(turns.pick(5),None);
        assert_eq!(turns.pick(6),Some(Choice::Turn(-1)));
        assert!(!junction(400.,2)&&!junction(30.,1)&&junction(399.9,2));
        assert_eq!((distance(125.),distance(-17.)),(130.,0.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_gamepad::{Context,Raw,State};

    fn wait_scale(previous: f64, dt: f64, eta: Option<f64>, coming: bool, held: bool, movement: f64) -> f64 {
        wait_frame(previous, dt, eta, coming, held, movement).0
    }

    #[test]
    fn wait_intent_is_immediate_even_while_the_clock_is_easing() {
        let (scale, waiting) = wait_frame(1., 1./60., Some(8.), true, true, 0.);
        assert!(waiting && scale > 1.);
        let (next, waiting) = wait_frame(scale, 1./60., Some(8.), false, true, 0.);
        assert!(!waiting && next > 1.);
    }

    #[test]
    fn platform_and_cab_share_one_ramp_and_release_without_a_board() {
        let dt = 1. / 60.;
        let first = wait_scale(1., dt, Some(9.), false, true, 0.);
        assert_eq!(first, 1.275);
        let cab = wait_scale(first, dt, Some(8.), true, true, 0.);
        let bus = wait_scale(first, dt, Some(f64::INFINITY), false, true, 0.);
        assert_eq!(cab, bus);
        assert!(cab > first);
        assert_eq!(wait_scale(cab, 0., None, false, false, 0.), cab);
        let released = wait_scale(cab, dt, None, false, true, 0.);
        assert!(released < cab && released > 1.);
        assert_eq!(released, wait_scale(cab, dt, Some(8.), false, true, 0.));
        assert_eq!(released, wait_scale(cab, dt, Some(20.), true, true, -1.));
        assert_eq!(released, wait_scale(cab, dt, None, true, false, 0.));
        assert_eq!(wait_scale(1.01, dt, None, false, false, 0.), 1.);
    }

    #[cfg(feature="rapier-physics")]
    #[test]
    fn alternating_departures_preserve_all_rapier_ticks_across_a_ride() {
        let mut clock = crate::native_physics_main::clock::TransitClock::default();
        let dt = 1. / 60.;
        let mut scale = 1.;
        let mut total = 0.;
        let mut ticks = 0;
        for i in 0..540 {
            let riding = (270..375).contains(&i);
            let board = (i < 90 || (180..270).contains(&i)).then_some(18.);
            let coming = (90..180).contains(&i);
            scale = wait_scale(scale, dt, board, coming, true, 0.);
            let chosen = if riding { 6. } else { scale };
            let source = sop_core::trams::WorldSteps::new(dt, chosen, false).unwrap();
            let step = clock.steps(source, 1.0).unwrap();
            assert_eq!(step.real_dt, dt);
            assert_eq!(step.dt, dt);
            ticks += step.count;
            total += chosen * dt;
            assert!((ticks as f64 * dt + clock.remainder() - total).abs() < 1e-9);
        }
        assert_eq!(scale, 1.);
    }

    #[test]
    fn standard_pad_uses_the_same_stop_steps_and_wait_release() {
        let mut pad=State::default();
        for (button,key) in [(12,KeyCode::ArrowUp),(13,KeyCode::ArrowDown),(0,KeyCode::Space),
            (2,KeyCode::KeyE),(5,KeyCode::KeyF),(3,KeyCode::KeyQ),(11,KeyCode::KeyX),
            (4,KeyCode::ShiftLeft),(15,KeyCode::KeyJ),(1,KeyCode::KeyB)] {
            let frame=pad.poll(Some(Raw{buttons:1<<button,..Default::default()}),true,Context::Gameplay,true,1./60.);
            let down=frame.changes().find(|c|c.down).unwrap().key;
            assert_eq!(down,key);
            assert_eq!(stop_step(down),match button {12=>Some(-1),13=>Some(1),_=>None});
            if button==0 {
                assert!(wait_held(false,down==KeyCode::Space,false));
                assert!(!wait_held(false,true,true));
                let lost=pad.poll(None,false,Context::Gameplay,true,1./60.);
                assert!(lost.changes().any(|c|!c.down && c.key==KeyCode::Space));
            }
            pad.poll(Some(Raw::default()),true,Context::Gameplay,true,1./60.);
        }
        assert_eq!(stop_step(KeyCode::KeyW),Some(-1));
        assert_eq!(stop_step(KeyCode::KeyS),Some(1));
        assert!(wait_held(true,false,false));
        assert!(!wait_held(false,false,false));
    }
}
