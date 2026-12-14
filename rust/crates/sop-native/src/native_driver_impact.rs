//! Source physicalHandling.still and main.ts landing consequences. The
//! readback belongs to the occupied chassis. No pose or collider is changed.
use sop_core::play::Game;

#[derive(Default)]
pub(super) struct DriverImpact {
    owner: Option<u64>,
    still: f64,
    pub tumbling: bool,
    pub pending: Option<f64>,
    after_roll: Option<f64>,
    pub credit: Option<(f64, u64, crate::native_motion::SourceFrame)>,
}

impl DriverImpact {
    pub fn step(&mut self, key: u64, game: &Game, dt: f64) {
        let c = &game.car;
        if !game.driving || c.two_wheel().is_some() {
            *self = Self::default();
            return;
        }
        let tipped = c.overturned();
        let resting = c.external_motion.is_some_and(|m| {
            let slow = |[x, y, z]: [f64; 3]| x.hypot(y).hypot(z) < 0.35;
            slow(m.linear_velocity) && slow(m.angular_velocity)
        });
        self.observe(key, tipped, resting, game.last_impact, dt);
    }

    pub fn queue_drop(&mut self, drop:f64) {
        let hard=((drop-8.)/27.).min(1.);
        if hard>0. {
            if self.pending.is_some(){self.after_roll=Some(100.*hard);}
            else{self.pending=Some(100.*hard);}
        }
    }
    pub fn applied(&mut self){ self.pending=self.after_roll.take(); }

    fn observe(&mut self, key: u64, tipped: bool, resting: bool, hit: f64, dt: f64) {
        if self.owner != Some(key) {
            self.owner = Some(key);
            self.still = 0.;
        }
        self.still = if tipped && resting {
            self.still + dt
        } else {
            0.
        };
        self.tumbling = tipped && self.still < 0.2;
        self.after_roll=None;
        self.pending = (self.tumbling && hit > 4.).then_some(hit * 0.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_injury_follows_the_corner_and_cannot_replay_after_a_hold(){
        let mut d=DriverImpact::default();
        d.queue_drop(8.);
        assert!(d.pending.is_none());
        d.observe(7,true,false,10.,1./60.);
        d.queue_drop(21.5);
        assert_eq!(d.pending,Some(6.));
        d.applied();
        assert_eq!(d.pending,Some(50.));
        d.applied();
        assert!(d.pending.is_none());
        d.queue_drop(36.);
        assert_eq!(d.pending,Some(100.));
    }
    #[test]
    fn corner_impacts_require_a_tip_and_motion_and_never_reuse_an_old_owner() {
        let mut state = DriverImpact::default();
        let dt = 1. / 60.;
        state.observe(1, false, false, 20., dt);
        assert!(state.pending.is_none());
        state.observe(1, true, false, 4., dt);
        assert!(state.pending.is_none());
        state.observe(1, true, false, 10., dt);
        assert_eq!(state.pending.take(), Some(6.));
        assert!(state.pending.is_none());
        for _ in 0..14 {
            state.observe(1, true, true, 0., dt);
        }
        state.observe(1, true, true, 8., dt);
        assert!(!state.tumbling && state.pending.is_none());
        state.observe(2, true, true, 8., dt);
        assert_eq!(state.pending, Some(4.8));
        state.step(2, &Game::default(), dt);
        assert!(!state.tumbling && state.pending.is_none());
    }
}
