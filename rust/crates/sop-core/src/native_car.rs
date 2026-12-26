//! Shared current Native/MVP map motion for foreground and loose ordinary cars.
//! Not source LiveMotionWorld admission: posts/fences/rims/full land are separate.
use super::Ground;
use crate::{
    driving::{Car, Controls, VehicleKind, body_contact, cycle_velocity, motion, native_coast},
    support::Support,
    two_wheel,
    vehicle::RoadConditions,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unready,
    Invalid,
    Unsupported,
    Motion(body_contact::Error),
    Cycle(motion::MotionError),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub impact: f64,
    pub collisions: u64,
    pub distance: f64,
    pub fall: Option<two_wheel::Fall>,
    pub impacts: Impacts,
}
/// Source notification order has at most one real Physical landing and one
/// Car.move wall maximum. Fixed owned storage, no callback/heap/actor identity.
/// The host binds its genuine body key before an ownership transition.
#[derive(Clone, Copy, Debug, Default)]
pub struct Impacts {
    records: [Option<motion::Impact>; 2],
}
impl Impacts {
    /// Bounded host impact publication; no movement or gameplay mutation.
    pub fn from_records(records: [Option<motion::Impact>; 2]) -> Result<Self, Error> {
        if records.iter().flatten().any(|r| ![r.speed,r.x,r.y,r.mass].into_iter().all(f64::is_finite)||r.speed<0.||r.mass<=0.) {
            return Err(Error::Invalid);
        }
        Ok(Self { records })
    }
    pub fn iter(&self) -> impl Iterator<Item = &motion::Impact> {
        self.records.iter().flatten()
    }
    pub fn is_empty(&self) -> bool {
        self.records.iter().all(Option::is_none)
    }
    fn push(&mut self, impact: motion::Impact) {
        let slot = self
            .records
            .iter_mut()
            .find(|r| r.is_none())
            .expect("one landing plus one move notification");
        *slot = Some(impact);
    }
    fn landing(&mut self, landing: crate::physical::Landing, mass: f64) {
        if landing.speed > 0.8 {
            self.push(motion::Impact {
                speed: landing.speed * 2.2,
                kind: motion::ImpactKind::Car,
                x: landing.x,
                y: landing.y,
                mass,
            });
        }
    }
}
fn blocked(view: &impl Ground, world: &impl Ground, x: f64, y: f64) -> bool {
    !world.ready(x, y) || view.solid(x, y)
}
/// NativeWorld readiness is tile-local, so these bounded probes include every
/// loaded-tile seam in this <=32m square. This is not a generic source lease.
pub fn ready(car: &Car, world: &impl Ground, dt: f64) -> bool {
    readiness(car, world, dt).is_ok()
}
/// Distinguish genuinely missing world data from invalid bodies/resource bounds.
/// Callers holding one parked actor must not turn every invalid state into a
/// streaming hold. The compatibility ready() predicate remains unchanged.
fn readiness_radius(car: &Car, dt: f64) -> Result<f64, Error> {
    body_contact::validate(car).map_err(Error::Motion)?;
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(Error::Invalid);
    }
    let radius =
        (car.dimensions().length / 2. + car.dimensions().width / 2. + car.speed() * dt + 2.5)
            .max(8.);
    if radius > 16. {
        return Err(Error::Invalid);
    }
    Ok(radius)
}
/// The exact canonical footprint tested by readiness(), without querying or moving.
pub fn readiness_region(car: &Car, dt: f64) -> Result<[[f64; 2]; 2], Error> {
    let r = readiness_radius(car, dt)?;
    Ok([[car.x-r,car.y-r],[car.x+r,car.y+r]])
}
/// Cold Source worldSamples before admitting a starter. A permanently absent
/// cell is a wall. It can never become ready by retaining more tiles.
/// A retained body still requires exactly the live movement support envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Starter {
    Clear,
    Blocked,
    Pending([f64;2]),
}
pub fn starter(car:&Car, world:&impl Ground)->Result<Starter,Error> {
    let radius=readiness_radius(car,0.)?;
    for [x,y] in car.world_samples() {
        match world.placement_cell(x,y) {
            None => return Ok(Starter::Pending([x,y])),
            Some(0) if world.height(x,y).is_finite() => {}
            Some(0) => return Err(Error::Invalid),
            Some(_) => return Ok(Starter::Blocked),
        }
    }
    if world.outside_coverage(car.x,car.y) { return Ok(Starter::Blocked); }
    for dx in [-radius,0.,radius] {
        for dy in [-radius,0.,radius] {
            let (x,y)=(car.x+dx,car.y+dy);
            if !world.ready(x,y) {
                if world.outside_coverage(x,y) { return Err(Error::Unsupported); }
                return Ok(Starter::Pending([x,y]));
            }
        }
    }
    // Walkable stairs and verges are not necessarily stable parking.
    // Follow the same deck as the vehicle, including on bridges.
    let mut support = crate::support::Support::default();
    support.track(world, car.x, car.y);
    let surface = support.view(world);
    let center = surface.height(car.x, car.y);
    if !world.starter_furniture_clear(car, center) {
        return Ok(Starter::Blocked);
    }
    let (sin, cos) = car.h.sin_cos();
    for [x, y] in car.world_samples() {
        let along = ((x - car.x) * cos + (y - car.y) * sin).abs();
        let across = ((y - car.y) * cos - (x - car.x) * sin).abs();
        // Allow road grade and camber, but not a full riser across an axle.
        let rise = (surface.height(x, y) - center).abs();
        if !rise.is_finite() || rise > 0.025 + 0.12 * along + 0.07 * across {
            return Ok(Starter::Blocked);
        }
    }
    Ok(Starter::Clear)
}
pub fn readiness(car: &Car, world: &impl Ground, dt: f64) -> Result<(), Error> {
    let radius = readiness_radius(car, dt)?;
    if [-radius, 0., radius].into_iter().all(|dx| {
        [-radius, 0., radius]
            .into_iter()
            .all(|dy| world.ready(car.x + dx, car.y + dy))
    }) {
        Ok(())
    } else {
        Err(Error::Unready)
    }
}
/// None is source null-control, non-driven coast. Existing Physics persists
/// until planted, then clears; new AI loose cars never receive new Physics.
pub fn advance(
    car: &mut Car,
    support: &mut Support,
    ground: &impl Ground,
    controls: Option<Controls>,
    dt: f64,
) -> Result<Step, Error> {
    // Keep the earlier deliberately loose-only cycle API unchanged. A host
    // admitting controlled cycles explicitly selects advance_on instead.
    if car.two_wheel().is_some() && controls.is_some() {
        body_contact::validate(car).map_err(Error::Motion)?;
        return Err(Error::Unsupported);
    }
    advance_on(
        car,
        support,
        ground,
        controls,
        dt,
        RoadConditions::default(),
        two_wheel::Tuning::default(),
    )
}
/// Same NativeKnown position/collision owner with actual source controller
/// conditions. Two-wheel handling is intrinsic to the tagged chassis; Physical
/// remains the only selectable handling and still owns ordinary four wheels.
#[allow(clippy::too_many_arguments)]
pub fn advance_on(
    car: &mut Car,
    support: &mut Support,
    ground: &impl Ground,
    controls: Option<Controls>,
    dt: f64,
    conditions: RoadConditions,
    tuning: two_wheel::Tuning,
) -> Result<Step, Error> {
    if car.external_motion.is_some() {
        return Err(Error::Unsupported);
    }
    body_contact::validate(car).map_err(Error::Motion)?;
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(Error::Invalid);
    }
    if !ready(car, ground, dt) {
        return Err(Error::Unready);
    }
    let mut out = Step::default();
    let was_roll = car.rollover().is_some();
    if let Some(ctl) = controls.filter(|_| !was_roll) {
        if let VehicleKind::TwoWheel(kind) = car.kind() {
            if ![
                ctl.throttle,
                ctl.steer,
                conditions.wet,
                conditions.snow,
                conditions.street_snow,
            ]
            .into_iter()
            .all(f64::is_finite)
                || ctl.cap.is_some_and(|v| !v.is_finite())
                || !conditions.driven
            {
                return Err(Error::Invalid);
            }
            let view = support.view(ground);
            let length = car.dimensions().length;
            let (fx, fy) = (car.h.cos(), car.h.sin());
            // Source computes slope and cap before selecting TwoWheel.
            let slope = (view.height(car.x + fx * length / 2., car.y + fy * length / 2.)
                - view.height(car.x - fx * length / 2., car.y - fy * length / 2.))
                / length;
            if !slope.is_finite() {
                return Err(Error::Invalid);
            }
            let mut thrust = ctl.throttle;
            if let Some(cap) = ctl.cap.filter(|_| ctl.throttle > 0.) {
                thrust = thrust.min(((cap - car.forward()) / 2.).clamp(0., 1.));
            }
            let road = 1.
                - two_wheel::profile(kind).spec().weather
                    * (0.25 * conditions.wet)
                        .max(0.45 * conditions.snow * conditions.street_snow)
                        .max(0.25 * conditions.snow);
            let mut height = |_: &Car, x, y| {
                if !ground.ready(x, y) {
                    return Err(motion::MotionError::Unready);
                }
                let z = view.height(x, y);
                if z.is_finite() {
                    Ok(z)
                } else {
                    Err(motion::MotionError::Invalid)
                }
            };
            out.fall = cycle_velocity::advance(
                car,
                cycle_velocity::Input {
                    controls: ctl,
                    thrust,
                    road,
                    slope,
                    dt,
                    tuning,
                    limits: motion::Limits::default(),
                },
                Some(&mut height),
            )
            .map_err(Error::Cycle)?;
        } else {
            let landing = car
                .velocity_contact_on(ctl, &support.view(ground), dt, conditions)
                .map_err(|_| Error::Unsupported)?;
            if let Some(landing) = landing.filter(|l| l.speed > 0.8) {
                out.impact = landing.speed * 2.2;
                car.damage += landing.speed * 2. * car.impact_damage_scale();
                out.impacts.landing(landing, car.mass());
            }
        }
    } else {
        out.impact =
            native_coast::velocity(car, &support.view(ground), dt).map_err(Error::Motion)?;
    }
    let across = -car.vx * car.h.sin() + car.vy * car.h.cos();
    move_on(car, support, ground, dt, controls.is_some(), &mut out);

    if controls.is_none() && !was_roll && car.rollover().is_none() && car.physical.is_none() {
        native_coast::stopped(car, across).map_err(Error::Motion)?;
    }
    body_contact::validate(car).map_err(Error::Motion)?;
    Ok(out)
}

fn move_on(
    car: &mut Car,
    support: &mut Support,
    ground: &impl Ground,
    dt: f64,
    occupied: bool,
    out: &mut Step,
) {
    let before = [car.x, car.y];
    let mut wall_impact = 0_f64;
    let steps = (car.speed() * dt / 0.25).ceil().max(1.) as usize;
    for _ in 0..steps {
        car.x += car.vx * dt / steps as f64;
        car.y += car.vy * dt / steps as f64;
        if ground.ready(car.x, car.y) {
            support.track(ground, car.x, car.y);
        }
        let car_ground = support.view(ground);
        let mut normal = [0., 0.];
        let mut count = 0.;
        let mut centre = [0., 0.];
        for [x, y] in car.outline() {
            if blocked(&car_ground, ground, x, y) {
                normal[0] += (blocked(&car_ground, ground, x - 0.7, y) as u8 as f64)
                    - (blocked(&car_ground, ground, x + 0.7, y) as u8 as f64);
                normal[1] += (blocked(&car_ground, ground, x, y - 0.7) as u8 as f64)
                    - (blocked(&car_ground, ground, x, y + 0.7) as u8 as f64);
                centre[0] += x;
                centre[1] += y;
                count += 1.;
            }
        }
        if count == 0. {
            continue;
        }
        let mut length = normal[0].hypot(normal[1]);
        if length < 1e-6 {
            normal = [-car.vx, -car.vy];
            length = normal[0].hypot(normal[1]).max(1.);
        }
        normal[0] /= length;
        normal[1] /= length;
        for _ in 0..30 {
            car.x += normal[0] * 0.06;
            car.y += normal[1] * 0.06;
            if !car
                .outline()
                .any(|[x, y]| blocked(&car_ground, ground, x, y))
            {
                break;
            }
        }
        let vn = car.vx * normal[0] + car.vy * normal[1];
        if vn < 0. {
            car.vx = (car.vx - 1.3 * vn * normal[0]) * 0.92;
            car.vy = (car.vy - 1.3 * vn * normal[1]) * 0.92;
            car.w += ((centre[0] / count - car.x) * normal[1]
                - (centre[1] / count - car.y) * normal[0])
                * vn
                * 0.09;
            let (tough, scale) = if car.two_wheel().is_some() {
                (1.5, 1.)
            } else {
                (3., car.impact_damage_scale())
            };
            car.damage += (-vn - tough).max(0.) * scale;
            out.impact = out.impact.max(-vn);
            wall_impact = wall_impact.max(-vn);
            out.collisions += 1;
        }
    }
    out.distance += (car.x - before[0]).hypot(car.y - before[1]);
    if ground.ready(car.x, car.y) {
        support.track(ground, car.x, car.y);
    }

    // Source Car.move calls crash once at final body position, after its whole
    // substep loop. This is the actual wall maximum, never Step.impact (which
    // may contain an earlier Physical landing). Grid occupancy is source Wall.
    if occupied && wall_impact >= 1.2 {
        out.impacts.push(motion::Impact {
            speed: wall_impact,
            kind: motion::ImpactKind::Wall,
            x: car.x,
            y: car.y,
            mass: car.mass(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    fn fixture(bytes: &[u8]) -> serde_json::Value {
        let mut data = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut data)
            .unwrap();
        assert!(data.len() <= 64 * 1024 * 1024);
        serde_json::from_slice(&data).unwrap()
    }
    struct Wall;
    impl Ground for Wall {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            x > 6.
        }
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-7, "{a}!={b}");
    }
    fn compare(actual: &motion::Impact, expected: &serde_json::Value) {
        assert_eq!(actual.kind, motion::ImpactKind::Wall);
        close(actual.speed, expected["speed"].as_f64().unwrap());
        close(actual.x, expected["x"].as_f64().unwrap());
        close(actual.y, expected["y"].as_f64().unwrap());
        close(actual.mass, expected["mass"].as_f64().unwrap());
    }
    #[test]
    fn wall_without_landing_is_a_nonempty_r2_notification() {
        let wall = motion::Impact {
            speed: 4.6,
            kind: motion::ImpactKind::Wall,
            x: -4824.,
            y: 1239.,
            mass: 1000.,
        };
        let hits = Impacts::from_records([None, Some(wall)]).unwrap();
        assert!(!hits.is_empty());
        assert_eq!(hits.iter().count(), 1);
        assert!(Impacts::from_records([None, None]).unwrap().is_empty());
    }

    #[test]
    fn actual_source_move_wall_notifications_use_final_position_mass_and_threshold() {
        let source = fixture(include_bytes!("../../../tests/fixtures/car-motion.json.gz"));
        let mut tested = 0;
        for case in source["cases"].as_array().unwrap().iter().filter(|c| {
            c["definition"]["move"] == true
                && c["definition"]["scene"] == "wall"
                && matches!(
                    c["definition"]["kind"].as_str(),
                    Some("hatch" | "bike" | "moto")
                )
        }) {
            let p = &case["initial"]["body"];
            let mut car = match case["definition"]["kind"].as_str().unwrap() {
                "hatch" => Car::new(
                    p[0].as_f64().unwrap(),
                    p[1].as_f64().unwrap(),
                    p[2].as_f64().unwrap(),
                ),
                kind => Car::from_two_wheel(
                    if kind == "bike" {
                        two_wheel::Kind::Bike
                    } else {
                        two_wheel::Kind::Moto
                    },
                    p[0].as_f64().unwrap(),
                    p[1].as_f64().unwrap(),
                    p[2].as_f64().unwrap(),
                )
                .unwrap(),
            };
            car.vx = p[3].as_f64().unwrap();
            car.vy = p[4].as_f64().unwrap();
            car.w = p[5].as_f64().unwrap();
            let mut support = Support::default();
            support.track(&Wall, car.x, car.y);
            let f = &case["frames"][0];
            let mut step = Step::default();
            // Same production native map loop, without a second velocity phase:
            // these actual TS records explicitly invoke Car.move directly.
            move_on(
                &mut car,
                &mut support,
                &Wall,
                f["dt"].as_f64().unwrap(),
                true,
                &mut step,
            );
            let impacts: Vec<_> = step.impacts.iter().collect();
            assert_eq!(impacts.len(), 1);
            compare(impacts[0], &f["crashes"][0]);
            assert_eq!(impacts[0].x, car.x);
            assert_eq!(impacts[0].y, car.y);
            close(step.impact, f["impact"].as_f64().unwrap());
            tested += 1;
        }
        assert_eq!(tested, 3);
        // A preexisting aggregate must not manufacture a wall notification.
        let mut car = Car::new(0., 0., 0.);
        let mut support = Support::default();
        support.track(&Wall, 0., 0.);
        let mut step = Step {
            impact: 100.,
            ..Default::default()
        };
        move_on(&mut car, &mut support, &Wall, 0., true, &mut step);
        assert!(step.impacts.is_empty());
        for speed in [1.199999999, 1.2] {
            let mut car = Car::from_two_wheel(two_wheel::Kind::Bike, 5.5, 0., 0.).unwrap();
            car.vx = speed;
            let mut step = Step::default();
            move_on(&mut car, &mut support, &Wall, 0., true, &mut step);
            assert_eq!(step.impacts.iter().count(), usize::from(speed >= 1.2));
        }
    }
    #[test]
    fn genuine_physical_contact_precedes_map_wall_and_never_uses_aggregate_for_point() {
        let source = fixture(include_bytes!(
            "../../../tests/fixtures/physical-contacts.json.gz"
        ));
        let c = source["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| {
                c["definition"]["kind"] == "hatch"
                    && c["definition"]["drop"] == 12
                    && c["definition"]["dt"]
                        .as_f64()
                        .is_some_and(|dt| (dt - 1. / 120.).abs() < 1e-12)
                    && c["frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|f| f["landing"]["speed"].as_f64().is_some_and(|s| s > 0.8))
            })
            .unwrap();
        struct Plane<'a> {
            d: &'a serde_json::Value,
            frame: usize,
            wall: Option<[f64; 2]>,
        }
        impl Ground for Plane<'_> {
            fn height(&self, x: f64, y: f64) -> f64 {
                self.d["base"].as_f64().unwrap()
                    + self.d["grade"].as_f64().unwrap() * x
                    + self.d["cross"].as_f64().unwrap() * y
                    - if self.frame >= self.d["change_frame"].as_u64().unwrap() as usize {
                        self.d["drop"].as_f64().unwrap()
                    } else {
                        0.
                    }
            }
            fn solid(&self, x: f64, y: f64) -> bool {
                self.wall.is_some_and(|wall| x < wall[0] || y < wall[1])
            }
        }
        let mut car = Car::new(12.5, -18.25, 0.37);
        let mut support = Support::default();
        let mut found = false;
        for (frame, f) in c["frames"].as_array().unwrap().iter().enumerate() {
            let expected = &f["landing"];
            let hard = expected["speed"].as_f64().is_some_and(|s| s > 0.8);
            let plane = Plane {
                d: &c["definition"],
                frame,
                wall: hard.then_some([car.x - 0.1, car.y - 0.1]),
            };
            let step = advance_on(
                &mut car,
                &mut support,
                &plane,
                Some(serde_json::from_value(f["controls"].clone()).unwrap()),
                f["dt"].as_f64().unwrap(),
                Default::default(),
                Default::default(),
            )
            .unwrap();
            if hard {
                let events: Vec<_> = step.impacts.iter().collect();
                assert_eq!(events.len(), 2);
                assert_eq!(events[0].kind, motion::ImpactKind::Car);
                close(events[0].speed, expected["speed"].as_f64().unwrap() * 2.2);
                close(events[0].x, expected["x"].as_f64().unwrap());
                close(events[0].y, expected["y"].as_f64().unwrap());
                close(events[0].mass, car.mass());
                assert_eq!(events[1].kind, motion::ImpactKind::Wall);
                assert_eq!([events[1].x, events[1].y], [car.x, car.y]);
                found = true;
                break;
            }
            assert!(step.impacts.is_empty());
        }
        assert!(found);
    }
    #[test]
    fn game_owned_batch_is_consumed_once_and_pause_or_missing_support_cancels_replay() {
        struct Missing;
        impl Ground for Missing {
            fn ready(&self, _: f64, _: f64) -> bool {
                false
            }
            fn height(&self, _: f64, _: f64) -> f64 {
                panic!("unready ground sampled")
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                panic!("unready grid sampled")
            }
        }
        for kind in [
            None,
            Some(two_wheel::Kind::Bike),
            Some(two_wheel::Kind::Moto),
        ] {
            let mut car = kind.map_or_else(
                || Car::new(5.5, 0., 0.),
                |k| Car::from_two_wheel(k, 5.5, 0., 0.).unwrap(),
            );
            car.vx = 8.;
            let mut game = crate::play::Game {
                car,
                driving: true,
                ..Default::default()
            };
            game.tick(&Wall, Controls::default(), 1. / 60.);
            assert_eq!(game.take_native_impacts().iter().count(), 1);
            assert!(game.take_native_impacts().is_empty());
            game.car.x = 5.5;
            game.car.vx = 8.;
            game.tick(&Wall, Controls::default(), 1. / 60.);
            assert!(!game.native_impacts.is_empty());
            game.paused = true;
            game.tick(&Wall, Controls::default(), 1. / 60.);
            assert!(game.take_native_impacts().is_empty());
            game.paused = false;
            game.car.x = 5.5;
            game.car.vx = 8.;
            game.tick(&Wall, Controls::default(), 1. / 60.);
            assert!(!game.native_impacts.is_empty());
            game.tick(&Missing, Controls::default(), 1. / 60.);
            assert!(game.take_native_impacts().is_empty());
            game.car.x = 5.5;
            game.car.vx = 8.;
            game.tick(&Wall, Controls::default(), 1. / 60.);
            let encoded = serde_json::to_value(&game).unwrap();
            assert!(encoded.get("native_impacts").is_none());
            let mut restored: crate::play::Game = serde_json::from_value(encoded).unwrap();
            assert!(restored.take_native_impacts().is_empty());
        }
    }
}

#[test]
fn starters_reject_walkable_steps_and_steep_banks_but_allow_road_camber() {
    struct Surface(fn(f64, f64) -> f64);
    impl Ground for Surface {
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn height(&self, x: f64, y: f64) -> f64 { self.0(x, y) }
    }
    let hatch = Car::new(0., 0., 0.);
    let bike = Car::from_two_wheel(crate::two_wheel::Kind::Bike, 0., 0., 0.).unwrap();
    for car in [&hatch, &bike] {
        assert_eq!(starter(car, &Surface(|_, y| if y > 0.1 { 0.16 } else { 0. })), Ok(Starter::Blocked));
        assert_eq!(starter(car, &Surface(|x, _| 0.25 * x)), Ok(Starter::Blocked));
        assert_eq!(starter(car, &Surface(|x, y| 0.08 * x + 0.03 * y)), Ok(Starter::Clear));
    }
}

#[test]
fn starter_distinguishes_survey_edge_from_unloaded_collision() {
    struct Boundary(bool);
    impl Ground for Boundary {
        fn outside_coverage(&self, x:f64, _:f64)->bool { self.0 && x < 0. }
        fn ready(&self, x:f64, _:f64)->bool { x >= 0. }
        fn solid(&self, x:f64, _:f64)->bool { x < 0. }
        fn height(&self, _:f64, _:f64)->f64 { 0. }
        fn placement_cell(&self, x:f64, y:f64)->Option<u8> {
            if self.outside_coverage(x,y) { Some(255) } else { self.ready(x,y).then_some(0) }
        }
    }
    let car = Car::new(4.,0.,0.);
    assert_eq!(starter(&car,&Boundary(true)), Err(Error::Unsupported));
    assert_eq!(starter(&Car::new(9.,0.,0.),&Boundary(true)),Ok(Starter::Clear));
    assert!(matches!(starter(&car,&Boundary(false)),Ok(Starter::Pending(_))));
    assert_eq!(readiness(&car,&Boundary(true),0.),Err(Error::Unready));
    let crossing = Car::new(0.5,0.,0.);
    assert_eq!(starter(&crossing,&Boundary(true)),Ok(Starter::Blocked));
    assert!(matches!(starter(&crossing,&Boundary(false)),Ok(Starter::Pending(_))));
}
