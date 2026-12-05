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
}
const _: () = assert!(std::mem::size_of::<State>() == 48);

impl State {
    /// One admitted keyboard/controller/touch edge; repeat filtering belongs
    /// to that input adapter. Every Source press resets the timer and ticks.
    pub fn input(&mut self, epoch: u64, on: bool, active: bool) -> bool {
        if self.epoch != epoch { *self = Self { epoch, ..Default::default() }; }
        if !on || !active { self.release(); false }
        else {
            self.held = true; self.remaining = 0.;
            self.presses = self.presses.saturating_add(1);
            true
        }
    }
    pub fn release(&mut self) { self.held = false; self.remaining = 0.; }
    /// The actual late Source tail, never a render/readiness retry. Like
    /// Source, a due pulse resets to .5 rather than catching up missed pulses.
    /// There is deliberately no level filter: Crowd.scare is planar in Source.
    pub fn advance(&mut self, epoch: u64, dt: f64, game: &Game) -> Option<Scare> {
        if self.epoch != epoch { *self = Self { epoch, ..Default::default() }; }
        if !game.driving { self.release(); }
        if !self.held || game.paused || !dt.is_finite() || dt <= 0. { return None; }
        self.remaining -= dt;
        if self.remaining >= 0. { return None; }
        self.remaining = 0.5;
        self.pulses = self.pulses.saturating_add(1);
        let c = &game.car;
        Some(Scare { point: [c.x + c.h.cos() * 8., c.y + c.h.sin() * 8.], radius: 8. })
    }
    pub fn affected(&mut self, count: usize) { self.people = self.people.saturating_add(count as u64); }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"held":self.held,"remaining":self.remaining,
            "presses":self.presses,"pulses":self.pulses,"people":self.people,
            "bytes":std::mem::size_of::<Self>(),"source":"main.ts honk/scareAhead; people.ts Crowd.scare"})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
