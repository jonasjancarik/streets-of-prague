//! Source helicopter.ts police flight. This is the sole airborne mover;
//! the host owns identity, storage and genuine height-query readiness.
use super::sample;
use crate::network::{NetworkError, Point, turn_of};
use serde::Serialize;
use std::f64::consts::{PI, TAU};

pub const SIGHT: f64 = 160.;
pub const SPAWN_DISTANCE: f64 = 260.;
const ALTITUDE: f64 = 55.;
const TOP: f64 = 26.;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Target {
    pub point: Point,
    pub velocity: Point,
}
impl Target {
    pub fn validate(self) -> Result<(), NetworkError> {
        if self
            .point
            .into_iter()
            .any(|v| !v.is_finite() || v.abs() > 1e7)
            || self.velocity.into_iter().any(|v| !v.is_finite())
        {
            return Err(NetworkError::Invalid("police air target"));
        }
        Ok(())
    }
}

/// A chosen Source spawn angle survives IO. The orbit draw is deliberately
/// deferred until AFTER the actual chosen surface has become available.
#[derive(Debug)]
pub struct Spawn {
    point: Point,
    heading: f64,
}
impl Spawn {
    pub fn choose(target: Target, random: &mut impl FnMut() -> f64) -> Result<Self, NetworkError> {
        target.validate()?;
        let angle = sample(random)? * TAU;
        Ok(Self {
            point: [
                target.point[0] + angle.cos() * SPAWN_DISTANCE,
                target.point[1] + angle.sin() * SPAWN_DISTANCE,
            ],
            heading: angle + PI,
        })
    }
    pub fn point(&self) -> Point {
        self.point
    }
    pub fn finish(
        self,
        height: f64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Aircraft, NetworkError> {
        valid_height(height)?;
        Ok(Aircraft {
            state: Snapshot {
                point: self.point,
                z: height + ALTITUDE,
                velocity: [0.; 2],
                heading: self.heading,
                yaw_rate: 0.,
                orbit: sample(random)? * 6.,
                blades: 0.,
                fan: 0.,
                pitch: 0.,
                roll: 0.,
                leaving: false,
                gone: false,
            },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Snapshot {
    pub point: Point,
    pub z: f64,
    pub velocity: Point,
    pub heading: f64,
    pub yaw_rate: f64,
    pub orbit: f64,
    pub blades: f64,
    pub fan: f64,
    pub pitch: f64,
    pub roll: f64,
    pub leaving: bool,
    pub gone: bool,
}
/// No Clone: a draw/LOS snapshot never creates another flight authority.
#[derive(Debug)]
pub struct Aircraft {
    state: Snapshot,
}
fn valid_height(height: f64) -> Result<(), NetworkError> {
    if height.is_finite() {
        Ok(())
    } else {
        Err(NetworkError::Invalid("police air actual surface"))
    }
}
fn valid_step(dt: f64, target: Target) -> Result<(), NetworkError> {
    target.validate()?;
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(NetworkError::Invalid("police air fixed step"));
    }
    Ok(())
}
impl Aircraft {
    pub fn snapshot(&self) -> Snapshot {
        self.state
    }
    pub fn leave(&mut self) {
        self.state.leaving = true;
    }
    pub fn sees(&self, point: Point) -> bool {
        !self.state.leaving
            && (self.state.point[0] - point[0]).hypot(self.state.point[1] - point[1]) < SIGHT
    }
    fn predict(&self, dt: f64, target: Target) -> Result<Snapshot, NetworkError> {
        valid_step(dt, target)?;
        let mut h = self.state;
        h.orbit += dt * 0.35;
        h.blades = (h.blades + dt * 14.) % TAU;
        h.fan = (h.fan + dt * 40.) % TAU;
        let mut to = [
            target.point[0] + target.velocity[0] / 0.8 + h.orbit.cos() * 16.,
            target.point[1] + target.velocity[1] / 0.8 + h.orbit.sin() * 16.,
        ];
        if h.leaving {
            let d = [h.point[0] - target.point[0], h.point[1] - target.point[1]];
            let far = d[0].hypot(d[1]);
            let denominator = if far == 0. { 1. } else { far };
            to = [
                h.point[0] + d[0] / denominator * 500.,
                h.point[1] + d[1] / denominator * 500.,
            ];
            if far > 600. {
                h.gone = true;
            }
        }
        let mut desired = [(to[0] - h.point[0]) * 0.8, (to[1] - h.point[1]) * 0.8];
        let speed = desired[0].hypot(desired[1]);
        if speed > TOP {
            for v in &mut desired {
                *v *= TOP / speed;
            }
        }
        let acceleration = [desired[0] - h.velocity[0], desired[1] - h.velocity[1]];
        let magnitude = acceleration[0].hypot(acceleration[1]);
        let k = (7. * dt / if magnitude == 0. { 1. } else { magnitude }).min(1.);
        for i in 0..2 {
            h.velocity[i] += acceleration[i] * k;
            h.point[i] += h.velocity[i] * dt;
        }
        let speed = h.velocity[0].hypot(h.velocity[1]);
        let face = if speed > 4. {
            h.velocity[1].atan2(h.velocity[0])
        } else {
            (target.point[1] - h.point[1]).atan2(target.point[0] - h.point[0])
        };
        let turn = turn_of(h.heading, face).clamp(-1.2 * dt, 1.2 * dt);
        h.heading += turn;
        h.yaw_rate += (turn / dt.max(1e-4) - h.yaw_rate) * (dt * 3.).min(1.);
        h.pitch = -0.22
            * ((h.velocity[0] * h.heading.cos() + h.velocity[1] * h.heading.sin()) / TOP)
                .clamp(-1., 1.);
        h.roll = (-h.yaw_rate * speed * 0.04).clamp(-0.3, 0.3);
        if h.point
            .into_iter()
            .chain(h.velocity)
            .chain([h.heading, h.orbit])
            .any(|v| !v.is_finite())
        {
            return Err(NetworkError::Invalid("police air finite motion"));
        }
        Ok(h)
    }
    /// Read-only precredit demand. No rotor, timer, movement or random advance.
    pub fn next_surface(&self, dt: f64, target: Target) -> Result<Point, NetworkError> {
        Ok(self.predict(dt, target)?.point)
    }
    /// A failed actual height lookup leaves the WHOLE actor unchanged. Native
    /// retains its list cursor, so earlier aircraft do not advance twice.
    pub fn step(
        &mut self,
        dt: f64,
        target: Target,
        height: &mut impl FnMut(Point) -> Result<f64, NetworkError>,
    ) -> Result<(), NetworkError> {
        let mut next = self.predict(dt, target)?;
        let height = height(next.point)?;
        valid_height(height)?;
        next.z += (height + ALTITUDE - next.z) * (dt * 0.8).min(1.);
        self.state = next;
        Ok(())
    }
    /// Source render-time searchlight wobble; uses the already-owned world
    /// time and target, with no second simulation or animation clock.
    pub fn searchlight(&self, target: Target, time: f64) -> Result<Option<Point>, NetworkError> {
        target.validate()?;
        if !time.is_finite() {
            return Err(NetworkError::Invalid("police air render time"));
        }
        Ok(self.sees(target.point).then(|| {
            [
                target.point[0] + (time * 1.3 + self.state.orbit).sin() * 1.5,
                target.point[1] + (time * 1.7 + self.state.orbit).cos() * 1.5,
            ]
        }))
    }
}

pub fn watching_for_stars(stars: u8) -> Result<usize, NetworkError> {
    if stars > 5 {
        return Err(NetworkError::Invalid("police air heat tier"));
    }
    // Authentic HELIS table, including ONE at five despite the old comment.
    Ok(usize::from(stars >= 3))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chosen_height_hold_preserves_spawn_and_same_flight_then_retires_at_source_distance() {
        let target = Target {
            point: [-4200., 2200.],
            velocity: [0.; 2],
        };
        let mut draws = 0;
        let spawn = Spawn::choose(target, &mut || {
            draws += 1;
            0.25
        })
        .unwrap();
        let point = spawn.point();
        assert_eq!(draws, 1);
        // The host can keep this opaque choice across any number of IO polls.
        assert_eq!(spawn.point(), point);
        let mut air = spawn
            .finish(180., &mut || {
                draws += 1;
                0.5
            })
            .unwrap();
        assert_eq!(draws, 2);
        let initial = air.snapshot();
        let dt = 1. / 60.;
        let predicted = air.next_surface(dt, target).unwrap();
        assert!(
            air.step(dt, target, &mut |p| {
                assert_eq!(p, predicted);
                Err(NetworkError::Limit("actual surface IO"))
            })
            .is_err()
        );
        assert_eq!(air.snapshot(), initial);
        air.step(dt, target, &mut |p| {
            assert_eq!(p, predicted);
            Ok(200.)
        })
        .unwrap();
        let next = air.snapshot();
        assert_eq!(next.point, predicted);
        assert!((next.velocity[0].hypot(next.velocity[1]) - 7. * dt).abs() < 1e-12);
        assert_eq!(next.blades, dt * 14.);
        assert!(next.z > initial.z);
        air.leave();
        for _ in 0..1800 {
            air.step(dt, target, &mut |_| Ok(200.)).unwrap();
            if air.snapshot().gone {
                break;
            }
        }
        assert!(air.snapshot().gone);
        assert!(!air.sees(target.point));
        assert_eq!(
            draws, 2,
            "flight must not consume police or global random draws"
        );
        assert_eq!(
            (
                watching_for_stars(2).unwrap(),
                watching_for_stars(5).unwrap()
            ),
            (0, 1)
        );
    }
}
