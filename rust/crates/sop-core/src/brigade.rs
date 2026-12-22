//! Source brigade.ts policy. Native retains each real fire target/car/crew,
//! performs readiness and sealed callbacks, and supplies only next Controls to
//! the SAME finite Scene authority. No car movement occurs in this module.
use crate::{
    city_identity::CityActorId,
    driving::{Car, Controls},
    fire,
    network::{NetworkError, Point, clamp},
    police::{self, Aim, Driver, Follower, Way},
};
pub const ACTIVE_ENGINES: usize = 2;
pub const RETAINED_ENGINES: usize = ACTIVE_ENGINES + 2;
pub const CREW_PER_ENGINE: usize = 3;
pub const NEXT: f64 = 60.;
pub const GIVE_UP: f64 = 60.;
pub const WRECKED: f64 = 90.;
pub const LEVEL_APART: f64 = 3.;
pub const CANNON_RANGE: f64 = crate::cannon::REACH - 1.;
const DIRECT_APPROACH: f64 = 10.;
pub const HOSE: f64 = 1.3;
pub const SPRAY: f64 = 7.;
pub const LONG_SPRAY: f64 = 26.;
pub const ON_FOOT: f64 = 70.;
mod fighter;
pub use fighter::{
    CrewPlacement, EngineCar, Fighter, FighterFrame, FootEnvironment, crew_placements,spot as crew_spot,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Go,
    Work,
    Leave,
}
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub target: fire::Key,
    pub waited: f64,
    pub roads: bool,
}
/// Same Source target identity; this memo is not a second car/lease or mover.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub key: fire::Key,
    pub point: Point,
    pub ground: f64,
    pub level: i32,
    pub length: f64,
    pub height: f64,
    pub on_fire: bool,
    pub smouldering: bool,
}
impl Target {
    pub fn validate(self) -> Result<(), NetworkError> {
        if !self
            .point
            .into_iter()
            .chain([self.ground, self.length, self.height])
            .all(f64::is_finite)
            || self.length <= 0.
            || self.height <= 0.
        {
            return Err(NetworkError::Invalid("actual brigade target"));
        }
        Ok(())
    }
}
pub enum Replan {
    NoRoadside,
    Path(Option<Way>),
}
pub trait Roads {
    /// Actual selected support/level and Source .8m wall samples.
    fn sees(&mut self, car: &Car, target: Target) -> Result<bool, NetworkError>;
    fn to_target(&mut self, car: &Car, target: Target, roads: bool)
    -> Result<Replan, NetworkError>;
    fn way_out(&mut self, car: &Car) -> Result<Option<Way>, NetworkError>;
    fn red_against(&self, point: Point, heading: f64, far: f64) -> Result<bool, NetworkError>;
    /// Nearest genuine unreserved burning body from the same Source blaze
    /// insertion order, <60m from the old target. Native seals/pins that result.
    fn next(&mut self, old: Target) -> Result<Option<Target>, NetworkError>;
}
pub struct Engine {
    pub vehicle: CityActorId,
    pub target: fire::Key,
    pub phase: Phase,
    pub follower: Follower,
    pub path: Option<Way>,
    pub roads: bool,
    pub time: f64,
    pub wrecked: bool,
    pub crew_aboard: bool,
    pub goal: Point,
    pub mark: Point,
    pub astray: bool,
    pub direct: bool,
    pub spraying: bool,
}
pub struct Step {
    pub controls: Controls,
    pub get_out: bool,
    pub next_target: Option<Target>,
}
/// The local footprint already covers cannon range. Beyond it only the
/// direct approach at the very end of a route can query a line of sight.
fn distant_sight(
    path: &crate::network::Polyline, follower: Follower, point: Point, target: Point,
) -> bool {
    distance(point, target) >= CANNON_RANGE
        && path.length() - follower.projection(path, point).s < DIRECT_APPROACH
}
impl Engine {
    pub fn needs_distant_sight(&self, point: Point, target: Point) -> bool {
        self.phase == Phase::Go && !self.wrecked && self.path.as_ref()
            .is_some_and(|path| distant_sight(path.line(), self.follower, point, target))
    }
    pub fn new(
        vehicle: CityActorId,
        target: Target,
        car: &Car,
        path: Way,
        roads: bool,
    ) -> Result<Self, NetworkError> {
        target.validate()?;
        if !crate::traffic::CityVehicle::supported_fire_body(car) {
            return Err(NetworkError::Invalid("actual fire engine"));
        }
        Ok(Self {
            vehicle,
            target: target.key,
            phase: Phase::Go,
            follower: Follower {
                replan: 2.,
                ..Default::default()
            },
            path: Some(path),
            roads,
            time: 0.,
            wrecked: false,
            crew_aboard: true,
            goal: target.point,
            mark: [car.x, car.y],
            astray: false,
            direct: false,
            spraying: false,
        })
    }
    pub fn leave(&mut self, car: &Car, roads: &mut impl Roads) -> Result<(), NetworkError> {
        self.phase = Phase::Leave;
        self.time = 0.;
        self.path = roads.way_out(car)?;
        self.follower.station = 0.;
        Ok(())
    }
    pub fn crew_left(&mut self) {
        self.crew_aboard = false;
    }
    /// Call after this frame's cannon callback has refreshed the real target's
    /// onFire/smouldering state. This preserves Source cannon->next/crew order.
    pub fn drive(
        &mut self,
        car: &Car,
        target: Target,
        outside: bool,
        dt: f64,
        roads: &mut impl Roads,
    ) -> Result<Step, NetworkError> {
        check_dt(dt)?;
        target.validate()?;
        if target.key != self.target
            || !crate::vehicle::matches_car(car)
            || car
                .four_wheel()
                .is_none_or(|c| c.class != crate::vehicle::FourWheelClass::Fire)
            || crate::driving::body_contact::validate(car).is_err()
        {
            return Err(NetworkError::Invalid("actual brigade policy owners"));
        }
        self.follower.replan -= dt;
        let body = Driver {
            point: [car.x, car.y],
            heading: car.h,
            forward_speed: car.forward(),
        };
        let mut get_out = false;
        let mut next_target = None;
        let mut aim;
        match self.phase {
            Phase::Go => {
                let was = self.follower.replan;
                aim = if let Some(path) = &self.path {
                    police::along(body, &mut self.follower, path.line(), path.foot(), 25., 14.)?
                } else {
                    Aim {
                        point: target.point,
                        speed: 8.,
                    }
                };
                if self.follower.replan < was {
                    self.astray = true;
                }
                let gap = distance(body.point, target.point);
                if self
                    .path
                    .as_ref()
                    .is_some_and(|p| p.line().length() - self.follower.station < DIRECT_APPROACH)
                    && gap >= CANNON_RANGE
                    && roads.sees(car, target)?
                {
                    self.path = None;
                    self.direct = true;
                }
                if let Some(path) = &self.path {
                    aim.speed = aim.speed.min(clamp(
                        (path.line().length() - self.follower.station - 4.) * 0.9,
                        0.,
                        25.,
                    ));
                }
                if gap < 14. {
                    aim.speed = 0.;
                }
                if distance(body.point, self.mark) > 4. {
                    self.mark = body.point;
                    self.time = 0.;
                } else {
                    self.time += dt;
                }
                if self.time > 5.
                    && !self.roads
                    && self.path.as_ref().is_some_and(|p| !p.foot().is_empty())
                {
                    self.roads = true;
                    self.astray = true;
                    self.follower.replan = -1.;
                }
                if self.follower.replan < 0. {
                    if (self.path.is_none() && !self.direct
                        || self.astray
                        || distance(target.point, self.goal) > 10.)
                        && let Replan::Path(path) = roads.to_target(car, target, self.roads)?
                    {
                        self.path = path;
                        self.follower.station = 0.;
                        self.goal = target.point;
                        self.direct = false;
                    }
                    self.astray = false;
                    self.follower.replan = 3.;
                }
                if !target.on_fire && !target.smouldering {
                    if let Some(next) = roads.next(target)? {
                        self.accept_next(next);
                        next_target = Some(next);
                    } else {
                        self.leave(car, roads)?;
                    }
                } else if car.forward().abs() < 2.5
                    && (gap < 14.
                        || self
                            .path
                            .as_ref()
                            .is_some_and(|p| p.line().length() - self.follower.station < 8.)
                        || gap < 22. && self.time > 2.5
                        || gap < ON_FOOT && self.time > 6.)
                {
                    self.phase = Phase::Work;
                    self.time = 0.;
                    get_out = true;
                }
            }
            Phase::Work => {
                aim = Aim {
                    point: [car.x + car.h.cos(), car.y + car.h.sin()],
                    speed: 0.,
                };
                self.time += dt;
                if !target.on_fire
                    && !target.smouldering
                    && self.time < 60.
                    && let Some(next) = roads.next(target)?
                {
                    self.accept_next(next);
                    next_target = Some(next);
                }
                if !outside && !self.crew_aboard {
                    self.crew_aboard = true;
                    self.leave(car, roads)?;
                }
            }
            Phase::Leave => {
                aim = if let Some(path) = &self.path {
                    police::along(body, &mut self.follower, path.line(), path.foot(), 25., 14.)?
                } else {
                    Aim {
                        point: [car.x + car.h.cos() * 20., car.y + car.h.sin() * 20.],
                        speed: 10.,
                    }
                };
                if let Some(path) = &self.path {
                    aim.speed = aim.speed.min(clamp(
                        (path.line().length() - self.follower.station - 4.) * 0.9,
                        4.,
                        25.,
                    ));
                }
                self.time += dt;
            }
        }
        // Source sets crew=false inside getOut before its final want check.
        if !self.crew_aboard || get_out {
            aim.speed = 0.;
        }
        if self.phase == Phase::Go && roads.red_against(body.point, car.h, 22.)? {
            aim.speed = aim.speed.min(5.);
        }
        let mut controls = police::pedals(body, &mut self.follower, aim, dt)?;
        controls.handbrake = aim.speed == 0. && car.forward().abs() < 3.;
        Ok(Step {
            controls,
            get_out,
            next_target,
        })
    }
    fn accept_next(&mut self, next: Target) {
        self.target = next.key;
        self.goal = [f64::NAN; 2];
        if self.phase == Phase::Work {
            self.time = 0.;
        }
    }
    /// Separate retained prefix before drive: actual roof douse can change the
    /// Source target's fire state in this same step. It never advances a car.
    pub fn cannon(
        &mut self,
        car: &Car,
        target: Target,
        dt: f64,
        roads: &mut impl Roads,
    ) -> Result<Option<(fire::Key, f64)>, NetworkError> {
        check_dt(dt)?;
        target.validate()?;
        self.spraying = false;
        if self.phase != Phase::Leave
            && target.on_fire
            && distance([car.x, car.y], target.point) < CANNON_RANGE
            && roads.sees(car, target)?
        {
            self.spraying = true;
            return Ok(Some((target.key, dt * crate::cannon::HOSE)));
        }
        Ok(None)
    }
}
#[test]
fn distant_fire_sight_follows_the_real_route_projection() {
    // The full 100m segment touches the search window even at station zero.
    let path = crate::network::Polyline::new(vec![[0.,0.], [100.,0.]]).unwrap();
    let follower = Follower::default();
    for (x, gap, needs) in [(0., 200., false), (90., 40., false),
        (91., CANNON_RANGE - 0.1, false), (91., CANNON_RANGE, true), (99., 40., true)] {
        let c = Driver { point: [x, 0.], heading: 0., forward_speed: 4. };
        assert_eq!(distant_sight(&path, follower, c.point, [x + gap, 0.]), needs);
        let mut live = follower;
        police::along(c, &mut live, &path, &[], 25., 14.).unwrap();
        assert_eq!(needs, path.length() - live.station < DIRECT_APPROACH && gap >= CANNON_RANGE);
    }
}
pub(crate) fn check_dt(dt: f64) -> Result<(), NetworkError> {
    if dt.is_finite() && (0. ..=0.05).contains(&dt) {
        Ok(())
    } else {
        Err(NetworkError::Invalid("actual brigade Source dt"))
    }
}
pub(crate) fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
