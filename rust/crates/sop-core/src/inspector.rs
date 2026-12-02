//! `src/inspector.ts`: one real host-owned plain-clothes person, no new mover.
use crate::{
    money::{DECIDE, FINE, FINE_LATE, Wallet},
    network::NetworkError,
    player::{AnimationState, Clip},
    police,
};
pub type Point = [f64; 2];
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Off,
    Decide,
    Chase,
    Leaving,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Where {
    Street,
    Tram,
    Funicular,
    Ferry,
}
pub struct Person {
    pub point: Point,
    pub heading: f64,
    pub velocity: Point,
    pub down: f64,
    pub detour: f64,
    pub animation: AnimationState,
}
pub trait Host {
    /// Certify capacity, source Look assets and BOTH side queries before RNG.
    fn preflight_person(&self, point: Point, heading: f64) -> Result<(), NetworkError>;
    /// Only actual run(): consumes the retained capacity and source Look draws.
    fn admit_person(&mut self, point: Point, heading: f64) -> Result<(), NetworkError>;
    fn blocked(&self, point: Point) -> Result<bool, NetworkError>;
    fn body_clear(&self, point: Point) -> Result<bool, NetworkError>;
    fn offscreen(&self, point: Point) -> bool;
    fn random(&self) -> f64;
    fn crime(&mut self, point: Point) -> Result<(), NetworkError>;
    fn fined(&mut self, amount: f64) -> Result<(), NetworkError>;
}

pub struct State {
    pub phase: Phase,
    pub place: Where,
    pub left: f64,
    pub called: bool,
    pub owed: f64,
    pub person: Option<Person>,
    pub elapsed: f64,
    pub delay: f64,
    pub at: Point,
    fault: Option<NetworkError>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            phase: Phase::Off,
            place: Where::Street,
            left: 0.,
            called: false,
            owed: 0.,
            person: None,
            elapsed: 0.,
            delay: 0.,
            at: [0.; 2],
            fault: None,
        }
    }
}
impl State {
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    /// Source reset deliberately keeps owed; the actual busted callback collects it.
    pub fn reset(&mut self) {
        self.phase = Phase::Off;
        self.person = None;
        self.called = false;
        self.delay = 0.;
    }
    pub fn start(&mut self, place: Where, at: Point) -> Result<(), NetworkError> {
        if self.fault.is_some() || !at.into_iter().all(f64::is_finite) {
            return Err(NetworkError::Invalid("inspector check"));
        }
        self.reset();
        self.phase = Phase::Decide;
        self.place = place;
        self.left = DECIDE;
        self.at = at;
        Ok(())
    }
    pub fn pay(&mut self, wallet: &mut Wallet, host: &mut impl Host) -> Result<(), NetworkError> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        if self.phase == Phase::Off {
            return Ok(());
        }
        let paid = wallet.take(FINE, "fine");
        if let Err(error) = host.fined(paid) {
            self.fault = Some(error);
            return Err(error);
        }
        self.owed = 0.;
        if self.phase == Phase::Decide {
            self.reset()
        } else {
            self.phase = Phase::Leaving
        }
        Ok(())
    }
    pub fn run(
        &mut self,
        point: Point,
        heading: f64,
        host: &mut impl Host,
    ) -> Result<(), NetworkError> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        if self.phase != Phase::Decide {
            return Ok(());
        }
        if !point.into_iter().chain([heading]).all(f64::is_finite) {
            return Err(NetworkError::Invalid("inspector run"));
        }
        host.preflight_person(point, heading)?;
        let mut at = point;
        for side in [1., -1.] {
            let angle = heading + side * std::f64::consts::FRAC_PI_2;
            let next = [point[0] + angle.cos() * 1.5, point[1] + angle.sin() * 1.5];
            if !host.blocked(next)? {
                at = next;
                break;
            }
        }
        if let Err(error) = host.admit_person(at, heading) {
            self.fault = Some(error);
            return Err(error);
        }
        self.phase = Phase::Chase;
        self.elapsed = 0.;
        self.called = false;
        self.delay = if self.place == Where::Tram { 0.5 } else { 0. };
        self.person = Some(Person {
            point: at,
            heading,
            velocity: [0.; 2],
            down: 0.,
            detour: 0.,
            animation: Default::default(),
        });
        Ok(())
    }
    pub fn knock(&mut self, velocity: Point) -> Result<(), NetworkError> {
        if !velocity.into_iter().all(f64::is_finite) {
            return Err(NetworkError::Invalid("inspector knock"));
        }
        if let Some(p) = &mut self.person {
            p.down = 3.;
            p.velocity = velocity;
            p.heading = velocity[1].atan2(velocity[0]) + std::f64::consts::PI;
            p.animation.play(Clip::Fall, true, 0.08);
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        point: Point,
        heading: f64,
        on_foot: bool,
        in_vehicle: bool,
        wallet: &mut Wallet,
        host: &mut impl Host,
    ) -> Result<(), NetworkError> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        if !point.into_iter().chain([heading, dt]).all(f64::is_finite)
            || !(0. ..=0.05).contains(&dt)
        {
            return Err(NetworkError::Invalid("inspector frame"));
        }
        let result = self.step(dt, point, heading, on_foot, in_vehicle, wallet, host);
        if let Err(error) = result {
            self.fault = Some(error)
        }
        result
    }
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        dt: f64,
        point: Point,
        heading: f64,
        on_foot: bool,
        in_vehicle: bool,
        wallet: &mut Wallet,
        host: &mut impl Host,
    ) -> Result<(), NetworkError> {
        if self.phase == Phase::Off {
            return Ok(());
        }
        if self.phase == Phase::Decide {
            self.left -= dt;
            if self.place == Where::Street
                && (point[0] - self.at[0]).hypot(point[1] - self.at[1]) > 3.
            {
                self.run(point, heading, host)?;
            } else if self.left <= 0. {
                self.pay(wallet, host)?;
            }
            return Ok(());
        }
        let Some(p) = &self.person else {
            self.phase = Phase::Off;
            return Ok(());
        };
        if self.delay > 0. {
            self.delay -= dt;
            return Ok(());
        }
        let at = p.point;
        let down = p.down;
        self.elapsed += dt;
        let distance = (point[0] - at[0]).hypot(point[1] - at[1]);
        if self.phase == Phase::Chase {
            if !self.called && (self.elapsed > 10. || in_vehicle) {
                self.called = true;
                self.owed = FINE_LATE;
                host.crime(at)?;
            }
            if self.elapsed > 30. || distance > 60. || self.called && in_vehicle {
                self.phase = Phase::Leaving
            } else if on_foot && down <= 0. && distance < 1.1 {
                self.pay(wallet, host)?;
                return Ok(());
            }
        }
        let p = self
            .person
            .as_mut()
            .expect("actual inspector retained until reset");
        if p.down > 0. {
            p.down -= dt;
            let k = (-4. * dt).exp();
            p.velocity[0] *= k;
            p.velocity[1] *= k;
        } else {
            let target = if self.phase == Phase::Chase {
                point
            } else {
                [2. * p.point[0] - point[0], 2. * p.point[1] - point[1]]
            };
            let steering = police::steer(
                p.point,
                target,
                if self.phase == Phase::Chase { 6. } else { 1.4 },
                p.detour,
                &mut |p| host.body_clear(p),
                &mut || host.random(),
            )?;
            p.velocity = steering.velocity;
            p.heading = steering.heading;
            p.detour = steering.detour;
        }
        let next = [
            p.point[0] + p.velocity[0] * dt,
            p.point[1] + p.velocity[1] * dt,
        ];
        let blocked = |point: Point, host: &dyn Host| -> Result<bool, NetworkError> {
            for q in [
                point,
                [point[0] + 0.3, point[1]],
                [point[0] - 0.3, point[1]],
                [point[0], point[1] + 0.3],
                [point[0], point[1] - 0.3],
            ] {
                if host.blocked(q)? {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        if !blocked([next[0], p.point[1]], host)? {
            p.point[0] = next[0]
        }
        if !blocked([p.point[0], next[1]], host)? {
            p.point[1] = next[1]
        }
        if p.down > 0. {
            if p.down < 1.25 {
                p.animation.play(Clip::Getup, false, 0.1);
            }
            p.animation.step(dt, 1.);
        } else {
            p.animation
                .locomote(dt, p.velocity[0].hypot(p.velocity[1]), 1.35);
        }
        if self.phase == Phase::Leaving && host.offscreen(p.point) {
            self.reset()
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct World {
        ready: bool,
        draws: Cell<usize>,
        admitted: usize,
        calls: usize,
        paid: Vec<f64>,
        fail_fine: bool,
    }
    impl Default for World {
        fn default() -> Self {
            Self {
                ready: true,
                draws: Cell::new(0),
                admitted: 0,
                calls: 0,
                paid: Vec::new(),
                fail_fine: false,
            }
        }
    }
    impl Host for World {
        fn preflight_person(&self, _: Point, _: f64) -> Result<(), NetworkError> {
            if self.ready {
                Ok(())
            } else {
                Err(NetworkError::Invalid("fixture missing actual support"))
            }
        }
        fn admit_person(&mut self, _: Point, _: f64) -> Result<(), NetworkError> {
            for _ in 0..5 {
                self.random();
            }
            self.admitted += 1;
            Ok(())
        }
        fn blocked(&self, _: Point) -> Result<bool, NetworkError> {
            Ok(false)
        }
        fn body_clear(&self, _: Point) -> Result<bool, NetworkError> {
            Ok(true)
        }
        fn offscreen(&self, _: Point) -> bool {
            false
        }
        fn random(&self) -> f64 {
            self.draws.set(self.draws.get() + 1);
            0.5
        }
        fn crime(&mut self, _: Point) -> Result<(), NetworkError> {
            self.calls += 1;
            Ok(())
        }
        fn fined(&mut self, paid: f64) -> Result<(), NetworkError> {
            self.paid.push(paid);
            if self.fail_fine {
                Err(NetworkError::Invalid("fixture late callback"))
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn real_run_boundary_needs_readiness_before_look_and_calls_once_without_forced_heat() {
        let mut s = State::default();
        let mut h = World {
            ready: false,
            ..Default::default()
        };
        s.start(Where::Street, [0.; 2]).unwrap();
        assert!(s.run([4., 0.], 0., &mut h).is_err());
        assert_eq!(s.phase, Phase::Decide);
        assert_eq!(h.draws.get(), 0);
        assert_eq!(h.admitted, 0);
        h.ready = true;
        s.run([4., 0.], 0., &mut h).unwrap();
        assert_eq!(h.draws.get(), 5);
        assert_eq!(h.admitted, 1);
        assert_eq!(s.person.as_ref().unwrap().point, [4., 1.5]);
        let mut wallet = Wallet::default();
        s.update(1. / 60., [4., 0.], 0., false, true, &mut wallet, &mut h)
            .unwrap();
        assert!(s.called);
        assert_eq!(s.phase, Phase::Leaving);
        assert_eq!(s.owed, FINE_LATE);
        assert_eq!(h.calls, 1);
        assert_eq!(wallet.balance, 10000.);
        s.update(1. / 60., [4., 0.], 0., false, true, &mut wallet, &mut h)
            .unwrap();
        assert_eq!(h.calls, 1);
        s.reset();
        assert_eq!(s.owed, FINE_LATE);
        assert!(s.person.is_none());
    }
    #[test]
    fn source_decision_timeout_short_wallet_pause_and_partial_effect_do_not_replay() {
        let mut s = State::default();
        let mut h = World::default();
        let mut wallet = Wallet::new(Some(50.));
        s.start(Where::Street, [0.; 2]).unwrap();
        for _ in 0..120 {
            s.update(0., [0.; 2], 0., true, false, &mut wallet, &mut h)
                .unwrap();
        }
        assert_eq!(s.left, DECIDE);
        for _ in 0..301 {
            s.update(1. / 60., [0.; 2], 0., false, true, &mut wallet, &mut h)
                .unwrap();
        }
        assert_eq!(s.phase, Phase::Off);
        assert_eq!(wallet.balance, 0.);
        assert_eq!(h.paid, vec![50.]);
        assert_eq!(h.draws.get(), 0);
        assert_eq!(
            h.admitted, 0,
            "sitting inside a stationary car does not invent the street run boundary"
        );
        let mut s = State::default();
        let mut h = World {
            fail_fine: true,
            ..Default::default()
        };
        let mut wallet = Wallet::default();
        s.start(Where::Street, [0.; 2]).unwrap();
        assert!(s.pay(&mut wallet, &mut h).is_err());
        assert_eq!(wallet.balance, 8800.);
        assert!(s.pay(&mut wallet, &mut h).is_err());
        assert_eq!(wallet.balance, 8800.);
        assert_eq!(h.paid, vec![FINE]);
    }
}
