//! Source main.ts honk/scareAhead: gameplay is independent of the sound device.
//! Hosts offer only completed Source updates, after contacts and Population.
use sop_core::play::Game;

#[derive(Clone, Copy, Debug)]
pub struct Scare { pub point: [f64; 2], pub radius: f64 }

/// Inline input/cadence state, not an actor or a second event queue.
#[derive(Default)]
pub struct State {
    epoch: u64,
    remaining: f64,
    presses: u64,
    pulses: u64,
    people: u64,
    held: bool,
    tram: bool,
}
const _: () = assert!(std::mem::size_of::<State>() == 48);

impl State {
    /// One admitted keyboard/controller/touch edge; repeat filtering belongs
    /// to that input adapter. Every Source press resets the timer and ticks.
    pub fn input(&mut self, epoch: u64, on: bool, active: bool) -> bool {
        if self.epoch != epoch { *self = Self { epoch, ..Default::default() }; }
        if !on || !active { self.release(); false }
        else {
            self.tram = false;
            self.held = true; self.remaining = 0.;
            self.presses = self.presses.saturating_add(1);
            true
        }
    }
    pub fn bell(&mut self, epoch:u64) {
        self.input(epoch,true,true);
        self.tram=true;
    }
    pub fn held(&self)->bool { self.held }
    pub fn release(&mut self) { self.held = false; self.tram=false; self.remaining = 0.; }
    /// The actual late Source tail, never a render/readiness retry. Like
    /// Source, a due pulse resets to .5 rather than catching up missed pulses.
    /// There is deliberately no level filter: Crowd.scare is planar in Source.
    pub fn advance(&mut self, epoch: u64, dt: f64, game: &Game) -> Option<Scare> {
        self.advance_frame(epoch,dt,game,None)
    }
    pub fn advance_frame(&mut self, epoch:u64, dt:f64, game:&Game, front:Option<sop_core::trams::Part>)->Option<Scare>{
        if self.epoch != epoch { *self = Self { epoch, ..Default::default() }; }
        if self.tram != front.is_some() || front.is_none() && !game.driving { self.release(); }
        if !self.held || game.paused || !dt.is_finite() || dt <= 0. { return None; }
        self.remaining -= dt;
        if self.remaining >= 0. { return None; }
        self.remaining = 0.5;
        self.pulses = self.pulses.saturating_add(1);
        let (x,y,h,reach,radius)=if let Some(p)=front {
            (p.x,p.y,p.angle,14.,10.)
        } else {
            let c=&game.car;
            (c.x,c.y,c.h,8.,8.)
        };
        Some(Scare { point: [x+h.cos()*reach,y+h.sin()*reach], radius })
    }
    pub fn affected(&mut self, count: usize) { self.people = self.people.saturating_add(count as u64); }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"held":self.held,"tram":self.tram,"remaining":self.remaining,
            "presses":self.presses,"pulses":self.pulses,"people":self.people,
            "bytes":std::mem::size_of::<Self>(),"source":"main.ts honk/scareAhead; people.ts Crowd.scare"})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bell_tracks_the_current_front_only_after_a_driver_press() {
        let mut game=Game::default();
        game.driving=false;
        let mut state=State::default();
        let mut p=sop_core::trams::Part{x:1.,y:2.,angle:0.};
        assert!(!state.input(1,true,false));
        assert!(state.advance_frame(1,0.01,&game,Some(p)).is_none());
        state.bell(1);
        assert!(state.held());
        let first=state.advance_frame(1,0.01,&game,Some(p)).unwrap();
        assert_eq!((first.point,first.radius),([15.,2.],10.));
        p.angle=std::f64::consts::FRAC_PI_2;
        p.y=5.;
        for _ in 0..8 {
            assert!(state.advance_frame(1,0.0625,&game,Some(p)).is_none());
        }
        let next=state.advance_frame(1,0.01,&game,Some(p)).unwrap();
        assert_eq!(next.point[1],19.);
        assert!((next.point[0]-1.).abs()<1e-10);
        game.driving=true;
        assert!(state.advance(1,1.,&game).is_none());
        assert!(!state.held());
        assert!(state.advance_frame(1,1.,&game,Some(p)).is_none());
        state.input(1,true,true);
        assert!(state.advance_frame(1,1.,&game,Some(p)).is_none());
        state.bell(1);
        state.release();
        assert!(state.advance_frame(1,1.,&game,Some(p)).is_none());
        state.bell(1);
        assert!(state.advance_frame(2,1.,&game,Some(p)).is_none());
    }
    #[test]
    fn accepted_source_cadence_releases_and_epoch_change_never_replay() {
        let mut game = Game::default(); game.driving = true;
        game.car.x = 2.; game.car.y = -4.; game.car.h = std::f64::consts::FRAC_PI_2;
        let mut horn = State::default(); assert!(horn.input(7, true, true));
        assert!(horn.input(7, true, true));
        assert!(horn.advance(7, 0., &game).is_none());
        let pulse = horn.advance(7, 1./60., &game).unwrap();
        assert!((pulse.point[0]-2.).abs()<1e-12); assert_eq!(pulse.point[1],4.); assert_eq!(pulse.radius,8.);
        game.paused = true; assert!(horn.advance(7, 2., &game).is_none());
        game.paused = false; assert!(horn.advance(7, 0.5, &game).is_none());
        assert!(horn.advance(7, 1./60., &game).is_some());
        horn.release(); assert!(horn.advance(7, 1., &game).is_none());
        horn.input(7, true, true); assert!(horn.advance(8, 1., &game).is_none());
        assert!(!horn.input(8, true, false));
        horn.input(8, true, true); game.driving=false;
        assert!(horn.advance(8, 1., &game).is_none());
    }
}
