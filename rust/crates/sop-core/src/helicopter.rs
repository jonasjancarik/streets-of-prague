//! Source helicopter.ts Chopper policy. The host supplies real prepared surfaces
//! and Rapier sweeps; a requested step does not mutate the aircraft. Only the
//! same starting state may consume its completed motion once.
use crate::{network::Point, play::Ground};
use serde::Serialize;
use std::f64::consts::{PI, TAU};
#[path = "helicopter/pads.rs"]
pub mod pads;

/// Separate aircraft namespace; every bit of both Source words is preserved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Key {
    epoch: u32,
    serial: u32,
}
impl Key {
    pub fn new(epoch: u32, serial: u32) -> Option<Self> {
        (epoch > 0 && serial > 0).then_some(Self { epoch, serial })
    }
    pub fn epoch(self) -> u32 {
        self.epoch
    }
    pub fn serial(self) -> u32 {
        self.serial
    }
}

pub const ROOFTOP: i32 = 10_000;
pub const TOP: f64 = 250. / 3.6;
const TALL: f64 = 4.;

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub movement: f64,
    pub turn: f64,
    pub up: bool,
    pub down: bool,
}
/// Full authored body pose for the host's immutable convex-body cast. Keeping
/// attitude here prevents a stationary yaw or bank from crossing a real wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPose {
    pub point: [f64; 3], // map X/Y, elevation
    pub heading: f64,
    pub pitch: f64,
    pub roll: f64,
}
impl BodyPose {
    fn at(mut self, point: [f64; 3]) -> Self {
        self.point = point;
        self
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Snapshot {
    pub point: Point,
    pub z: f64,
    pub velocity: Point,
    pub vz: f64,
    pub heading: f64,
    pub yaw_rate: f64,
    pub spin: f64,
    pub blades: f64,
    pub fan: f64,
    pub pitch: f64,
    pub roll: f64,
    pub damage: f64,
    pub wrecked: bool,
    pub resting: bool,
    pub impact_cooldown: f64,
}
impl Snapshot {
    pub fn body_pose(self) -> BodyPose {
        BodyPose {
            point: [self.point[0], self.point[1], self.z],
            heading: self.heading,
            pitch: self.pitch,
            roll: self.roll,
        }
    }
    pub fn speed(self) -> f64 {
        self.velocity[0].hypot(self.velocity[1])
    }
    pub fn validate(self) -> bool {
        self.point
            .into_iter()
            .chain(self.velocity)
            .chain([
                self.z,
                self.vz,
                self.heading,
                self.yaw_rate,
                self.spin,
                self.blades,
                self.fan,
                self.pitch,
                self.roll,
                self.damage,
                self.impact_cooldown,
            ])
            .all(f64::is_finite)
            && (0. ..=100.).contains(&self.damage)
            && (0. ..=1.).contains(&self.spin)
            && self.impact_cooldown >= 0.
    }
    fn hit(&mut self, points: f64) {
        self.damage = (self.damage + points.max(0.)).min(100.);
        if self.damage >= 100. {
            self.resting = false;
        }
    }
    fn impact(&mut self, speed: f64) {
        if self.impact_cooldown <= 0. && speed > 5. {
            self.hit((speed - 5.) * 4.);
            self.impact_cooldown = 0.25;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Waiting(Point),
    Invalid,
    Stale,
}
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub level: i32,
    pub height: f64,
    pub roof: f64,
    pub water: bool,
}
/// Rapier's actual first static hit along one requested translation. The normal
/// points out of that static surface, in map east/north/height coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Sweep {
    pub fraction: f64,
    pub normal: [f64; 3],
}
impl Sweep {
    fn validate(self) -> Result<Self, Error> {
        if !self.fraction.is_finite()
            || !(0. ..=1.).contains(&self.fraction)
            || self.normal.into_iter().any(|v| !v.is_finite())
        {
            Err(Error::Invalid)
        } else {
            Ok(self)
        }
    }
}

/// TileWorld.landingAt + main.ts heliSurface, including the actual upper deck
/// ceiling and water terrain height. No missing sample is treated as open sky.
pub fn surface(world: &impl Ground, point: Point, z: f64) -> Result<Surface, Error> {
    let [x, y] = point;
    if !world.ready(x, y) {
        return Err(Error::Waiting(point));
    }
    let mut height = world.terrain_height(x, y);
    if !height.is_finite() {
        return Err(Error::Waiting(point));
    }
    let mut level = 0;
    let mut roof = f64::INFINITY;
    world.each_level(x, y, &mut |id, h| {
        if id > 0 && h.is_finite() {
            if h > z + 1.5 {
                roof = roof.min(h);
            } else if h > height {
                level = id;
                height = h;
            }
        }
    });
    let top = world.rooftop_at(x, y);
    if top.is_nan() {
        return Err(Error::Waiting(point));
    }
    if top > height && top <= z + 0.6 {
        level = ROOFTOP;
        height = top;
    }
    let water = if level == 0 {
        world.water_at(x, y).ok_or(Error::Waiting(point))?
    } else {
        false
    };
    Ok(Surface {
        level,
        height,
        roof,
        water,
    })
}
fn rooftop(world: &impl Ground, point: Point) -> Result<f64, Error> {
    if !world.ready(point[0], point[1]) {
        return Err(Error::Waiting(point));
    }
    let top = world.rooftop_at(point[0], point[1]);
    if top.is_nan() {
        Err(Error::Waiting(point))
    } else {
        Ok(top)
    }
}
fn floor(world: &impl Ground, state: Snapshot, point: Point) -> Result<f64, Error> {
    let top = rooftop(world, point)?;
    let under = surface(world, point, state.z)?;
    if top.is_finite() {
        return Ok(under.height.max(top));
    }
    let solid = under.level == 0 && !under.water && world.base_cell(point[0], point[1]) == 255;
    Ok(under.height + if solid { 30. } else { 0. })
}
fn roof_supports(world: &impl Ground, state: Snapshot) -> Result<bool, Error> {
    let top = rooftop(world, state.point)?;
    let (sn, cs) = state.heading.sin_cos();
    let grade = (8. * PI / 180.).tan();
    for along in [-2_f64, 0., 2.] {
        for side in [-1_f64, 0., 1.] {
            if along == 0. && side == 0. {
                continue;
            }
            let p = [
                state.point[0] + along * cs - side * sn,
                state.point[1] + along * sn + side * cs,
            ];
            if (rooftop(world, p)? - top).abs() > grade * along.hypot(side) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
pub fn landed(world: &impl Ground, state: Snapshot) -> Result<bool, Error> {
    if state.damage >= 100. || state.vz.abs() > 1.5 {
        return Ok(false);
    }
    let under = surface(world, state.point, state.z)?;
    if state.z - under.height >= 0.6 {
        return Ok(false);
    }
    if under.level == ROOFTOP {
        roof_supports(world, state)
    } else {
        Ok(under.level != 0 || world.base_cell(state.point[0], state.point[1]) != 255)
    }
}
pub fn clearance(world: &impl Ground, state: Snapshot) -> Result<f64, Error> {
    Ok(state.z - surface(world, state.point, state.z)?.height)
}

/// The immutable requested motion is resolved by the host's Scene queries. Its
/// identity/epoch/positive-frame witness is retained by that host, not invented
/// here. A completed step cannot be applied after another hit or motion.
pub struct Step {
    before: Snapshot,
    after: Snapshot,
    pub exploded: bool,
}
impl Step {
    pub fn before(&self) -> Snapshot {
        self.before
    }
    pub fn snapshot(&self) -> Snapshot {
        self.after
    }
}
pub struct Chopper {
    state: Snapshot,
}
impl Chopper {
    pub fn new(world: &impl Ground, point: Point, heading: f64, z: f64) -> Result<Self, Error> {
        if point.into_iter().any(|v| !v.is_finite()) || !heading.is_finite() || z.is_nan() {
            return Err(Error::Invalid);
        }
        let height = surface(world, point, z)?.height;
        Ok(Self {
            state: Snapshot {
                point,
                z: height,
                velocity: [0.; 2],
                vz: 0.,
                heading,
                yaw_rate: 0.,
                spin: 0.,
                blades: 0.,
                fan: 0.,
                pitch: 0.,
                roll: 0.,
                damage: 0.,
                wrecked: false,
                resting: true,
                impact_cooldown: 0.,
            },
        })
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state
    }
    pub fn accepts(&self, step: &Step) -> bool {
        self.state == step.before
    }
    pub fn hit(&mut self, points: f64) -> Result<(), Error> {
        if !points.is_finite() {
            return Err(Error::Invalid);
        }
        self.state.hit(points);
        Ok(())
    }
    pub fn impact(&mut self, speed: f64) -> Result<(), Error> {
        if !speed.is_finite() {
            return Err(Error::Invalid);
        }
        self.state.impact(speed);
        Ok(())
    }
    pub fn commit(&mut self, step: Step) -> Result<bool, Error> {
        if self.state != step.before {
            return Err(Error::Stale);
        }
        if !step.after.validate() {
            return Err(Error::Invalid);
        }
        self.state = step.after;
        Ok(step.exploded)
    }
    /// Earlier aircraft in the same insertion-ordered Source loop may explode
    /// before this aircraft updates. Keep that pure damage in the requested
    /// state while authenticating commit against the unchanged live snapshot.
    pub fn request_after_blasts(
        &self,
        points: f64,
        dt: f64,
        controls: Option<Controls>,
        world: &impl Ground,
        sweep: impl FnMut(BodyPose, BodyPose) -> Result<Option<Sweep>, Error>,
    ) -> Result<Step, Error> {
        if !points.is_finite() || points < 0. {
            return Err(Error::Invalid);
        }
        let mut requested = Self { state: self.state };
        requested.hit(points)?;
        let mut step = requested.request(dt, controls, world, sweep)?;
        step.before = self.state;
        Ok(step)
    }
    /// Rapier's actual static sweep resolves each requested axis. The callback
    /// is pure: readiness failure leaves all spin, damage and motion unchanged.
    /// Source deck/roof/grid policy remains an additional semantic restriction.
    pub fn request(
        &self,
        dt: f64,
        controls: Option<Controls>,
        world: &impl Ground,
        mut sweep: impl FnMut(BodyPose, BodyPose) -> Result<Option<Sweep>, Error>,
    ) -> Result<Step, Error> {
        if !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
            || controls.is_some_and(|c| {
                !c.movement.is_finite()
                    || !c.turn.is_finite()
                    || c.movement.abs() > 1.
                    || c.turn.abs() > 1.
            })
        {
            return Err(Error::Invalid);
        }
        let mut h = self.state;
        let mut exploded = false;
        if h.wrecked {
            return Ok(Step {
                before: self.state,
                after: h,
                exploded,
            });
        }
        let failed = h.damage >= 100.;
        h.impact_cooldown = (h.impact_cooldown - dt).max(0.);
        let flying = controls.is_some() && !failed;
        h.spin += (f64::from(flying) - h.spin) * (dt * if flying { 0.8 } else { 0.4 }).min(1.);
        let lift = flying && h.spin > 0.85;
        h.blades = (h.blades + dt * 14. * h.spin) % TAU;
        h.fan = (h.fan + dt * 40. * h.spin) % TAU;
        if !flying && h.resting {
            return Ok(Step {
                before: self.state,
                after: h,
                exploded,
            });
        }
        h.resting = false;
        let ctl = controls.unwrap_or_default();
        let low = landed(world, h)?;
        let (fy, fx) = h.heading.sin_cos();
        if lift && !low {
            h.velocity[0] += fx * ctl.movement * 20. * dt;
            h.velocity[1] += fy * ctl.movement * 20. * dt;
            h.yaw_rate += (ctl.turn * 1.7 - h.yaw_rate) * (dt * 4.).min(1.);
        } else {
            h.yaw_rate *= (-6. * dt).exp();
        }
        let drag = (-(if ctl.movement != 0. { 0.35 } else { 1.1 }) * dt).exp();
        for v in &mut h.velocity {
            *v *= drag;
        }
        let speed = h.speed();
        if speed > TOP {
            for v in &mut h.velocity {
                *v *= TOP / speed;
            }
        }
        if low {
            for v in &mut h.velocity {
                *v *= (-8. * dt).exp();
            }
        }
        h.heading += h.yaw_rate * dt;
        if h.heading != self.state.heading
            && sweep(self.state.body_pose(), h.body_pose())?
                .map(Sweep::validate)
                .transpose()?
                .is_some()
        {
            h.heading = self.state.heading;
            h.yaw_rate = 0.;
        }
        let wanted = if lift {
            if ctl.up {
                9.
            } else if ctl.down {
                -7.2
            } else {
                0.
            }
        } else {
            -4.
        };
        if failed || !flying && !low {
            h.vz -= 9.81 * dt;
        } else {
            h.vz += (wanted - h.vz) * (dt * 3.).min(1.);
        }
        let mut impact = 0_f64;
        for axis in 0..2 {
            let mut next = h.point;
            next[axis] += h.velocity[axis] * dt;
            if next[axis] == h.point[axis] {
                continue;
            }
            let from = [h.point[0], h.point[1], h.z];
            let to = [next[0], next[1], h.z];
            if source_hits(world, h, next)?
                || sweep(h.body_pose().at(from), h.body_pose().at(to))?
                    .map(Sweep::validate)
                    .transpose()?
                    .is_some()
            {
                impact = impact.max(h.velocity[axis].abs());
                h.velocity[axis] *= -0.2;
            } else {
                h.point = next;
            }
        }
        let from_z = h.z;
        let next_z = h.z + h.vz * dt;
        let vertical_hit = if next_z != from_z {
            sweep(
                h.body_pose().at([h.point[0], h.point[1], from_z]),
                h.body_pose().at([h.point[0], h.point[1], next_z]),
            )?
            .map(Sweep::validate)
            .transpose()?
        } else {
            None
        };
        if let Some(hit) = vertical_hit {
            h.z = from_z + (next_z - from_z) * hit.fraction;
            let supported = hit.normal[2] > 0.9
                && (surface(world, h.point, h.z)?.level != ROOFTOP || roof_supports(world, h)?);
            impact = impact.max(if h.vz < 0. {
                -h.vz - if supported { 3. } else { 0. }
            } else {
                h.vz
            });
            h.vz = 0.;
        } else {
            h.z = next_z;
        }
        let under = surface(world, h.point, h.z)?;
        let ground = floor(world, h, h.point)?.min(under.height.max(under.roof - TALL));
        let ceiling = under.roof - TALL;
        if h.z > ceiling {
            impact = impact.max(h.vz);
            h.z = ceiling;
            h.vz = h.vz.min(0.);
        }
        if h.z <= ground {
            let supported = under.level != ROOFTOP || roof_supports(world, h)?;
            impact = impact.max(-h.vz - if supported { 3. } else { 0. });
            h.z = ground;
            h.vz = h.vz.max(0.);
            if !supported && lift && h.damage < 100. {
                h.vz = 3.;
            }
        }
        h.impact(impact);
        if h.damage >= 100. && h.z <= ground + 0.01 {
            h.wrecked = true;
            h.velocity = [0.; 2];
            h.vz = 0.;
            h.spin = 0.;
            h.roll = 0.85;
            h.pitch = -0.18;
            exploded = true;
        } else {
            h.z = h.z.min(surface(world, h.point, h.z)?.height + 220.);
            if !flying && h.z == ground && h.speed() < 0.05 {
                h.resting = true;
            }
            let before_attitude = h.body_pose();
            h.pitch = -0.25
                * ((h.velocity[0] * fx + h.velocity[1] * fy) / TOP).clamp(-1., 1.)
                * if low { 0. } else { 1. };
            h.roll = (-h.yaw_rate * h.speed() * 0.02).clamp(-0.35, 0.35);
            if (h.pitch != before_attitude.pitch || h.roll != before_attitude.roll)
                && sweep(before_attitude, h.body_pose())?
                    .map(Sweep::validate)
                    .transpose()?
                    .is_some()
            {
                h.pitch = before_attitude.pitch;
                h.roll = before_attitude.roll;
            }
        }
        if !h.validate() {
            return Err(Error::Invalid);
        }
        Ok(Step {
            before: self.state,
            after: h,
            exploded,
        })
    }
}
fn source_hits(world: &impl Ground, h: Snapshot, point: Point) -> Result<bool, Error> {
    if surface(world, point, h.z)?.roof - TALL < h.z - 1. {
        return Ok(true);
    }
    for [dx, dy] in [[3., 0.], [-3., 0.], [0., 3.], [0., -3.], [0., 0.]] {
        if floor(world, h, [point[0] + dx, point[1] + dy])? > h.z + 0.6 {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Flat {
        ready: bool,
    }
    impl Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            self.ready
        }
        fn water_at(&self, _: f64, _: f64) -> Option<bool> {
            self.ready.then_some(false)
        }
    }
    #[test]
    fn source_spin_controls_hold_and_wreck_consume_one_aircraft_step() {
        let world = Flat { ready: true };
        let waiting = Flat { ready: false };
        let mut c = Chopper::new(&world, [0.; 2], 0., f64::INFINITY).unwrap();
        // A genuine parked aircraft does not fall when its roof leaves view.
        let step = c
            .request(1. / 60., None, &waiting, |_, _| unreachable!())
            .unwrap();
        assert!(!c.commit(step).unwrap());
        for _ in 0..240 {
            let step = c
                .request(
                    1. / 60.,
                    Some(Controls {
                        up: true,
                        ..Default::default()
                    }),
                    &world,
                    |_, _| Ok(None),
                )
                .unwrap();
            c.commit(step).unwrap();
        }
        assert!(c.snapshot().spin > 0.95 && clearance(&world, c.snapshot()).unwrap() > 2.);
        assert!(!landed(&world, c.snapshot()).unwrap());
        for _ in 0..120 {
            let step = c
                .request(
                    1. / 60.,
                    Some(Controls {
                        movement: 1.,
                        ..Default::default()
                    }),
                    &world,
                    |_, _| Ok(None),
                )
                .unwrap();
            c.commit(step).unwrap();
        }
        let before = c.snapshot();
        assert!(before.speed() > 20. && before.speed() <= TOP);
        assert!(matches!(
            c.request(1. / 60., Some(Default::default()), &waiting, |_, _| Ok(
                None
            )),
            Err(Error::Waiting(_))
        ));
        assert_eq!(c.snapshot(), before);
        let stale = c
            .request(1. / 60., Some(Default::default()), &world, |_, _| Ok(None))
            .unwrap();
        c.hit(1.).unwrap();
        assert_eq!(c.commit(stale), Err(Error::Stale));
        c.hit(100.).unwrap();
        let mut explosions = 0;
        for _ in 0..1200 {
            let step = c.request(1. / 60., None, &world, |_, _| Ok(None)).unwrap();
            explosions += usize::from(c.commit(step).unwrap());
        }
        assert_eq!(explosions, 1);
        assert!(c.snapshot().wrecked && c.snapshot().z == 0. && c.snapshot().spin == 0.);
    }
}
