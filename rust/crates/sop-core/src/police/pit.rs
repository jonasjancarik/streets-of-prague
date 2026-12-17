//! Source police.ts pitting: ordinary aim/pedals policy only. The existing body
//! contact owner supplies every real response; this state never moves a car.
use super::{Aim, sample};
use crate::{
    driving::{Car, VehicleKind},
    network::{NetworkError, Point},
    vehicle::FourWheelClass,
};
use serde::Serialize;
pub const TWO_STAR_HEAT_LIMIT: f64 = 9.;
/// Fourth-star Source threshold; tier three includes armed foot officers, air and roadblocks.
pub const THREE_STAR_HEAT_LIMIT: f64 = 16.;
#[derive(Clone, Copy, Debug)]
pub struct Response {
    pub chasers: usize,
    pub send: f64,
    pub ram: f64,
}
pub fn response(stars: u8) -> Result<Response, NetworkError> {
    let i = usize::from(stars);
    if i > 5 {
        return Err(NetworkError::Invalid("police star tier"));
    }
    Ok(Response {
        chasers: [0, 1, 1, 2, 4, 6][i],
        send: [0., 10., 8., 5., 3., 2.][i],
        ram: [0.15, 0.2, 0.35, 0.5, 0.7, 0.85][i],
    })
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PitPhase {
    Line,
    Hit,
    Off,
}
#[derive(Clone, Copy, Debug, Serialize)]
struct Attempt {
    phase: PitPhase,
    t: f64,
    side: f64,
    ok: f64,
    cramped: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct PitPolicy {
    trick: Option<f64>,
    attempt: Option<Attempt>,
    attempts: u64,
    hit_phases: u64,
    ends: u64,
}
impl PitPolicy {
    pub fn active(&self) -> bool {
        self.attempt.is_some()
    }
    pub fn clear(&mut self) {
        self.attempt = None;
    }
    fn end(
        &mut self,
        stars: u8,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Option<Aim>, NetworkError> {
        let delay = [0., 0., 10., 8., 6., 4.][usize::from(stars)] + sample(random)? * 4.;
        self.attempt = None;
        self.trick = Some(delay);
        self.ends = self
            .ends
            .checked_add(1)
            .ok_or(NetworkError::Limit("police PIT ends"))?;
        Ok(None)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source body/target, existing policy phase and room/RNG providers remain explicit"
    )]
    pub fn update(
        &mut self,
        stars: u8,
        car: &Car,
        target: &Car,
        speed: f64,
        other_active: bool,
        dt: f64,
        blocked: &mut impl FnMut(Point) -> Result<bool, NetworkError>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Option<Aim>, NetworkError> {
        response(stars)?;
        let dims = car.dimensions();
        let md = target.dimensions();
        if !car.x.is_finite()
            || !car.y.is_finite()
            || !car.h.is_finite()
            || !target.x.is_finite()
            || !target.y.is_finite()
            || !target.h.is_finite()
            || !speed.is_finite()
            || speed < 0.
            || !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
        {
            return Err(NetworkError::Invalid("police PIT actual input"));
        }
        let (fx, fy) = (target.h.cos(), target.h.sin());
        let (lx, ly) = (-fy, fx);
        let (rx, ry) = (car.x - target.x, car.y - target.y);
        let along = rx * fx + ry * fy;
        let across = rx * lx + ry * ly;
        let wide = (md.width + dims.width) / 2.;
        let place = -md.length / 2. + 0.9 - dims.length / 2. + 0.7;
        let side_point = |side: f64| {
            [
                target.x + fx * place + lx * side * (wide + 0.6),
                target.y + fy * place + ly * side * (wide + 0.6),
            ]
        };
        // Gather the actual Source room query before timers or RNG change. An
        // unavailable tile therefore holds this policy phase without replaying
        // a random attempt. With no existing timer the initial >=2s delay cannot
        // start a line this step; only an eligible expired timer needs room.
        let line_side = match self.attempt {
            Some(p) if matches!(p.phase, PitPhase::Line) => Some(p.side),
            None if self.trick.is_some_and(|t| t <= dt)
                && stars >= 2
                && speed >= 8.
                && pit_target(target)
                && (-30. ..=1.).contains(&along)
                && (car.h - target.h).cos() >= 0.7
                && !other_active =>
            {
                Some(if across == 0. { 0. } else { across.signum() })
            }
            _ => None,
        };
        let mut room = [None; 2];
        if speed >= 6.
            && rx.hypot(ry) <= 30.
            && let Some(side) = line_side
        {
            if side <= 0. {
                room[0] = Some(blocked(side_point(-1.))?);
            }
            if side >= 0. {
                room[1] = Some(blocked(side_point(1.))?);
            }
        }
        self.trick = Some(
            match self.trick {
                Some(t) => t,
                None => 2. + sample(random)? * 3.,
            } - dt,
        );
        if self.attempt.is_none() {
            if self.trick.unwrap() > 0. || stars < 2 || speed < 8. || !pit_target(target) {
                return Ok(None);
            }
            self.trick = Some(1. + sample(random)?);
            if !(-30. ..=1.).contains(&along) || (car.h - target.h).cos() < 0.7 || other_active {
                return Ok(None);
            }
            if sample(random)? >= [0., 0., 0.25, 0.4, 0.55, 0.7][usize::from(stars)] {
                return Ok(None);
            }
            let side = if across != 0. {
                across.signum()
            } else if sample(random)? < 0.5 {
                -1.
            } else {
                1.
            };
            self.attempt = Some(Attempt {
                phase: PitPhase::Line,
                t: 0.,
                side,
                ok: 0.,
                cramped: 0.,
            });
            self.attempts = self
                .attempts
                .checked_add(1)
                .ok_or(NetworkError::Limit("police PIT attempts"))?;
        }
        if speed < 6. || rx.hypot(ry) > 30. {
            return self.end(stars, random);
        }
        let p = self.attempt.as_mut().unwrap();
        p.t += dt;
        let aim = match p.phase {
            PitPhase::Line => {
                let side = side_point(p.side);
                let cramped = room[usize::from(p.side > 0.)]
                    .ok_or(NetworkError::Invalid("police PIT room phase"))?;
                p.cramped = if cramped { p.cramped + dt } else { 0. };
                if p.cramped > 0.6 {
                    return self.end(stars, random);
                }
                let lead = 6. + speed * 0.4;
                let aim = Aim {
                    point: [side[0] + fx * lead, side[1] + fy * lead],
                    speed: speed + ((place - along) * 1.2).clamp(-6., 7.),
                };
                let there = (along - place).abs() < 1.3
                    && (across - p.side * (wide + 0.6)).abs() < 1.
                    && (car.h - target.h).cos() > 0.96;
                p.ok = if there { p.ok + dt } else { 0. };
                if p.ok > 0.35 {
                    p.phase = PitPhase::Hit;
                    p.t = 0.;
                    self.hit_phases = self
                        .hit_phases
                        .checked_add(1)
                        .ok_or(NetworkError::Limit("police PIT hit phases"))?;
                } else if p.t > 8. {
                    return self.end(stars, random);
                }
                aim
            }
            PitPhase::Hit => {
                let back = -md.length / 2. + 0.6;
                let aim = Aim {
                    point: [target.x + fx * (back + 4.), target.y + fy * (back + 4.)],
                    speed: speed + 2.,
                };
                if across.abs() < wide + 0.15 || p.t > 1.3 {
                    p.phase = PitPhase::Off;
                    p.t = 0.;
                }
                aim
            }
            PitPhase::Off => {
                let aim = Aim {
                    point: [car.x + car.h.cos() * 10., car.y + car.h.sin() * 10.],
                    speed: (speed - 5.).max(0.),
                };
                if p.t > 1.5 {
                    return self.end(stars, random);
                }
                aim
            }
        };
        Ok(Some(aim))
    }
}
/// Exact currently admitted Source heavy flags; no mass-based approximation.
fn pit_target(car: &Car) -> bool {
    match car.kind() {
        VehicleKind::TwoWheel(_) => false,
        VehicleKind::FourWheel(class) => match class {
            FourWheelClass::Bus | FourWheelClass::Minibus | FourWheelClass::Fire | FourWheelClass::Truck | FourWheelClass::Artic | FourWheelClass::Garbage => false,
            FourWheelClass::Hatch
            | FourWheelClass::Sedan
            | FourWheelClass::Suv
            | FourWheelClass::Van
            | FourWheelClass::Coupe
            | FourWheelClass::Estate
                | FourWheelClass::Mini | FourWheelClass::Mpv | FourWheelClass::Smallvan | FourWheelClass::Classic
            | FourWheelClass::Taxi
            | FourWheelClass::Pickup
            | FourWheelClass::Police
            | FourWheelClass::Ambulance => true,
        },
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cop() -> Car {
        Car::from_profile(
            crate::vehicle::profile(FourWheelClass::Police, None).unwrap(),
            -7.,
            -3.,
            0.,
        )
        .unwrap()
    }
    #[test]
    fn actual_two_star_policy_lines_hits_releases_and_keeps_source_exclusions() {
        println!(
            "production PitPolicy retained bytes={}",
            std::mem::size_of::<PitPolicy>()
        );
        let target = Car::new(0., 0., 0.);
        let mut cop = cop();
        let mut p = PitPolicy::default();
        assert_eq!(
            (
                response(2).unwrap().chasers,
                response(2).unwrap().send,
                response(2).unwrap().ram
            ),
            (1, 8., 0.35)
        );
        for _ in 0..122 {
            p.update(
                2,
                &cop,
                &target,
                10.,
                false,
                1. / 60.,
                &mut |_| Ok(false),
                &mut || 0.,
            )
            .unwrap();
            if p.active() {
                break;
            }
        }
        assert!(p.active());
        assert_eq!(p.attempts, 1);
        cop.x = -target.dimensions().length / 2. + 0.9 - cop.dimensions().length / 2. + 0.7;
        cop.y = -(target.dimensions().width + cop.dimensions().width) / 2. - 0.6;
        for _ in 0..22 {
            p.update(
                2,
                &cop,
                &target,
                10.,
                false,
                1. / 60.,
                &mut |_| Ok(false),
                &mut || 0.,
            )
            .unwrap();
        }
        assert!(matches!(p.attempt.unwrap().phase, PitPhase::Hit));
        assert_eq!(p.hit_phases, 1);
        cop.y = 0.;
        let aim = p
            .update(
                2,
                &cop,
                &target,
                10.,
                false,
                1. / 60.,
                &mut |_| Ok(false),
                &mut || 0.,
            )
            .unwrap()
            .unwrap();
        assert_eq!(aim.speed, 12.);
        assert!(matches!(p.attempt.unwrap().phase, PitPhase::Off));
        for _ in 0..91 {
            p.update(
                2,
                &cop,
                &target,
                10.,
                false,
                1. / 60.,
                &mut |_| Ok(false),
                &mut || 0.,
            )
            .unwrap();
        }
        assert!(!p.active());
        assert_eq!(p.ends, 1);
        assert!(p.trick.unwrap() > 9.9);
        for class in [FourWheelClass::Bus, FourWheelClass::Minibus] {
            let heavy =
                Car::from_profile(crate::vehicle::profile(class, None).unwrap(), 0., 0., 0.)
                    .unwrap();
            assert!(!pit_target(&heavy));
        }
        assert!(!pit_target(
            &Car::from_two_wheel(crate::two_wheel::Kind::Moto, 0., 0., 0.).unwrap()
        ));
        let old = p;
        let mut bad = target;
        bad.h = f64::NAN;
        assert!(
            p.update(
                2,
                &cop,
                &bad,
                10.,
                false,
                1. / 60.,
                &mut |_| Ok(false),
                &mut || panic!("invalid before RNG")
            )
            .is_err()
        );
        assert_eq!(
            serde_json::to_value(p).unwrap(),
            serde_json::to_value(old).unwrap()
        );
    }
    #[test]
    fn room_hold_preserves_attempt_rng_and_real_obstruction_cancels() {
        let target = Car::new(0., 0., 0.);
        let cop = cop();
        let mut p = PitPolicy {
            trick: Some(0.),
            ..Default::default()
        };
        let before = serde_json::to_value(p).unwrap();
        assert!(
            p.update(
                2,
                &cop,
                &target,
                10.,
                false,
                1. / 60.,
                &mut |_| Err(NetworkError::Invalid("PIT collision support unavailable")),
                &mut || panic!("hold must precede Source RNG")
            )
            .is_err()
        );
        assert_eq!(serde_json::to_value(p).unwrap(), before);
        for _ in 0..37 {
            p.update(
                2,
                &cop,
                &target,
                10.,
                false,
                1. / 60.,
                &mut |_| Ok(true),
                &mut || 0.,
            )
            .unwrap();
        }
        assert_eq!(p.attempts, 1);
        assert_eq!(p.ends, 1);
        assert!(!p.active());
        let mut p = PitPolicy {
            trick: Some(0.),
            ..Default::default()
        };
        let mut samples = 0;
        assert!(
            p.update(
                2,
                &cop,
                &target,
                10.,
                true,
                1. / 60.,
                &mut |_| panic!("another actual PIT prevents this attempt"),
                &mut || {
                    samples += 1;
                    0.
                }
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(samples, 1); // Source retry delay only, no probability/side roll.
        assert!(!p.active());
    }
}
