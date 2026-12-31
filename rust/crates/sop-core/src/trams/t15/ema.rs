//! Approximation of Prague's electronic route map on the scheduled line.
//! DP kontakt 1/2018, pp. 12–14, linked in docs/tram-15t-references.md.
//! The game has a known route coordinate and a speed profile, not surveyed
//! RFID positions or the real controller's braking curves.
use super::{Controller, Supply};
use crate::trams::{HALF, Line};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Intervention {
    #[default]
    Ready,
    LimitPower,
    Dynamic,
    Holding,
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Ema {
    /// Most restrictive speed beneath the entire tram, in m/s.
    pub limit: f32,
    /// Controlling restriction, distance to its start and approach speed.
    pub target: f32,
    pub distance_m: f32,
    pub ceiling: f32,
    pub intervention: Intervention,
}

impl Line {
    /// A step up in the profile takes effect only at the rear of the car.
    /// This also covers a short restriction entirely between the two ends.
    pub fn consist_limit(&self, front: f64) -> f64 {
        occupied(&self.limits, self.length, front).0
    }
}

// Return the first upcoming breakpoint too. Only walk the changes under
// the body and in the approach window, including through the route seam.
fn occupied(limits: &[(f64, f64)], length: f64, front: f64) -> (f64, usize) {
    let front = front.rem_euclid(length);
    let next = limits.partition_point(|(s, _)| *s <= front);
    let mut limit = f64::INFINITY;
    for k in 1..=limits.len() {
        let j = (next + limits.len() - k) % limits.len();
        let (at, v) = limits[j];
        limit = limit.min(v);
        if (front - at).rem_euclid(length) >= 2. * HALF - 1e-8 {
            break;
        }
    }
    (limit, next)
}

const MARGIN: f64 = 4.;
const SERVICE_BRAKE: f64 = 68_000.;
const SUPPORT_BRAKE: f64 = 32_000.;
const THRESHOLD: f64 = 5. / 3.6;

impl Ema {
    fn profile(limits: &[(f64, f64)], length: f64, front: f64, decel: f64) -> Self {
        let (limit, next) = occupied(limits, length, front);
        let mut squared = limit * limit;
        let mut target = limit;
        let mut distance = 0.;
        let horizon = MARGIN + (squared / (2. * decel)).min(320.);
        for k in 0..limits.len() {
            let (at, vmax) = limits[(next + k) % limits.len()];
            let ahead = (at - front).rem_euclid(length);
            if ahead > horizon {
                break;
            }
            let permitted = vmax * vmax + 2. * decel * (ahead - MARGIN).max(0.);
            // Check every further decrease. A shallow first step can be
            // followed by a much tighter bend only four metres later.
            if permitted < squared {
                target = vmax;
                distance = ahead;
                squared = permitted;
            }
        }
        Self {
            limit: limit as f32,
            target: target as f32,
            distance_m: distance as f32,
            ceiling: squared.sqrt() as f32,
            intervention: Intervention::Ready,
        }
    }
}

impl Controller {
    pub fn map_online(&self) -> bool {
        self.ema.is_some()
            && self.panel.equipment.reboot <= 0.
            && matches!(self.panel.supply, Supply::Traction | Supply::Standby)
    }

    pub(in crate::trams) fn locate(&mut self, line: &Line, front: f64, wet: f64) {
        self.ema = Some(Ema::profile(
            &line.limits,
            line.length,
            front,
            self.map_decel(wet),
        ));
    }

    fn map_decel(&self, wet: f64) -> f64 {
        // Estimated comfortable deceleration, reduced on wet rail, in
        // reduced drive and on a descent. Recompute at the physics tick.
        let grip = 9.81 * (0.20 - 0.10 * wet.clamp(0., 1.));
        let d = self.panel.drives;
        let ed = (SERVICE_BRAKE / self.mass() * d.available_share()).min(grip * d.powered_share());
        (ed * 0.72 + self.grade.min(0.) * 9.81).clamp(0.24, 0.80)
    }

    /// Return the allowed traction or brake command and any additional
    /// mechanical request. The driver's hand stays where the player put it.
    pub(super) fn governed_effort(&mut self, speed: f64, adhesion: f64) -> (f64, f64) {
        let hand = self.handle;
        let mass = self.mass();
        let drag = self.resistance(speed) / mass + 9.81 * self.grade;
        let available = self.available(speed);
        let online = self.map_online() && self.rail_stage() == 0;
        let Some(map) = self.ema.as_mut() else {
            return (hand, 0.);
        };
        map.intervention = Intervention::Ready;
        if !online
            || self.panel.supply != Supply::Traction
            || self.emergency
            || self.panel.vigilance.tripped
        {
            return (hand, 0.);
        }
        let target = f64::from(map.target);
        let ceiling = f64::from(map.ceiling);
        let distance = f64::from(map.distance_m);
        // Follow the slope of v² = v_end² + 2 a s while approaching.
        let decel = if distance > MARGIN && ceiling > target {
            let slope = (ceiling * ceiling - target * target) / (2. * (distance - MARGIN));
            slope * speed / ceiling.max(0.1)
        } else {
            0.
        };
        let effort_n = ((ceiling - speed) * 1.65 - decel + drag) * mass;
        let demand = effort_n
            / if effort_n < 0. {
                SERVICE_BRAKE
            } else {
                available.max(1.)
            };
        let command = demand.clamp(-1., 1.).min(hand);
        if command < hand {
            map.intervention = if command >= 0. {
                Intervention::LimitPower
            } else {
                Intervention::Dynamic
            };
        }

        // If full ED alone would still leave more than 5 km/h excess at
        // the restriction, request holding brake for the shortfall. No
        // magnetic track brake and no instantaneous change to speed.
        let (electric, _) = self
            .panel
            .drives
            .brake(SERVICE_BRAKE, adhesion, speed, false);
        let predicted = speed * speed - 2. * (electric / mass + drag) * distance;
        if speed > target && predicted > (target + THRESHOLD).powi(2) {
            let required =
                ((speed * speed - target * target) / (2. * distance.max(1.)) - drag) * mass;
            let support = (required - electric).clamp(0., SUPPORT_BRAKE);
            if support > 0. {
                map.intervention = Intervention::Holding;
                return (-1., support);
            }
        }
        (command, 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FAST: f64 = 50. / 3.6;
    const SLOW: f64 = 15. / 3.6;

    #[test]
    fn short_sections_and_the_last_axle_survive_the_route_seam() {
        let map = [(0., FAST), (193., SLOW), (197., FAST)];
        for pos in [
            193.,
            194.,
            198.,
            201.,
            197. + 2. * HALF - 0.01,
            -1.,
            3.,
            15.,
        ] {
            assert_eq!(occupied(&map, 200., pos).0, SLOW, "at {pos}");
        }
        for pos in [192.9, 197. + 2. * HALF, 197. + 2. * HALF + 0.01, 30.] {
            assert_eq!(occupied(&map, 200., pos).0, FAST, "at {pos}");
        }
        let m = Ema::profile(&[(0., SLOW), (10., FAST)], 200., 180., 0.8);
        assert_eq!(m.distance_m, 20.);
        assert_eq!(m.target, SLOW as f32);
        assert_eq!(occupied(&[(5., SLOW)], 70., 1.).0, SLOW);
    }

    #[test]
    fn ujezd_second_drop_wins_and_the_tail_limits_departure() {
        let limits = [
            (0., FAST),
            (8828., 30. / 3.6),
            (8832., SLOW),
            (8880., 20. / 3.6),
            (8884., 30. / 3.6),
            (8888., FAST),
        ];
        let m = Ema::profile(&limits, 12000., 8789., 0.8);
        assert_eq!(m.limit, FAST as f32);
        assert_eq!(m.target, SLOW as f32);
        assert_eq!(m.distance_m, 43.);
        assert_eq!(occupied(&limits, 12000., 8902.).0, SLOW);
        assert_eq!(occupied(&limits, 12000., 8912.).0, 20. / 3.6);
        assert_eq!(occupied(&limits, 12000., 8920.).0, FAST);
    }

    #[test]
    fn full_handle_before_a_bend_obeys_the_map_on_wet_and_dry_rail() {
        let limits = [(0., FAST), (280., SLOW), (310., FAST)];
        for (wet, grade) in [(0., 0.), (0., -0.04), (1., 0.), (1., -0.04)] {
            let mut c = Controller {
                wet,
                grade,
                handle: 1.,
                ..Controller::default()
            };
            let (mut front, mut speed) = (0., FAST);
            let mut braking = false;
            for _ in 0..3600 {
                c.ema = Some(Ema::profile(&limits, 800., front, c.map_decel(wet)));
                speed = c.step(speed, 1. / 60., 1., false);
                let m = c.ema.unwrap();
                if front < 280. && m.intervention == Intervention::Dynamic {
                    braking = true;
                    assert!(c.electric_n > 0. && c.effort < 0.);
                }
                assert_eq!(c.handle, 1., "map must leave the grip alone");
                assert_eq!(c.rail_n, 0.);
                front += speed / 60.;
                let bound = occupied(&limits, 800., front).0;
                assert!(
                    speed <= bound + 0.11,
                    "wet {wet} grade {grade} @ {front} speed {speed} limit {bound} {m:?}"
                );
                if front > 380. {
                    break;
                }
            }
            assert!(
                braking && front > 380. && speed > SLOW + 2.,
                "wet {wet}, grade {grade}"
            );
        }
    }

    #[test]
    fn support_uses_spare_adhesion_only_for_an_unrecoverable_overshoot() {
        let mut c = Controller::default();
        for (excess, expected) in [(4., Intervention::Dynamic), (6., Intervention::Holding)] {
            c.ema = Some(Ema::profile(&[(0., SLOW)], 800., 0., 0.8));
            let speed = SLOW + excess / 3.6;
            let next = c.step(speed, 1. / 60., 0., false);
            assert!(next < speed && next > SLOW);
            assert_eq!(c.ema.unwrap().intervention, expected);
            assert_eq!(c.mechanical_n > 0., expected == Intervention::Holding);
            assert!(c.electric_n + c.mechanical_n <= c.mass() * 9.81 * 0.2 + 1e-6);
            assert!(!c.emergency && c.rail_n == 0.);
        }
    }

    #[test]
    fn neither_rising_limit_nor_restart_overrides_the_driver() {
        let mut c = Controller {
            ema: Some(Ema::profile(&[(0., FAST)], 800., 0., 0.8)),
            ..Controller::default()
        };
        assert!(c.step(4., 0.1, 0., false) < 4.);
        assert_eq!(c.effort, 0.);
        c.handle = -1.;
        c.step(4., 0.1, -1., false);
        assert_eq!(c.effort, -1.);
        c.park();
        assert!(c.map_online());
        c.panel.equipment.reboot = 1.;
        assert!(!c.map_online());
        c.panel.equipment.reboot = 0.;
        c.panel.power(Supply::Off, 0.);
        assert!(!c.map_online());
        assert!(!Controller::default().map_online());
    }
}
