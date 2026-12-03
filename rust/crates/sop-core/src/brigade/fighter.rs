//! Actual Source brigade.ts three-person placement/walking/hose policy.
//! Native retains global leases and selected support; this owns no second body.
use super::{HOSE, LONG_SPRAY, Phase, SPRAY, Target, check_dt, distance};
use crate::{
    city_identity::CityActorId,
    network::{NetworkError, Point},
    player::{AnimationState, Clip},
    police,
};
const WALK: f64 = 1.9;
const RUN: f64 = 4.6;
#[derive(Clone, Copy, Debug)]
pub struct EngineCar {
    pub id: CityActorId,
    pub point: Point,
    pub heading: f64,
    pub half_width: f64,
}
pub trait FootEnvironment {
    fn cell_blocked(&mut self, point: Point) -> Result<bool, NetworkError>;
    fn blocked(&mut self, point: Point) -> Result<bool, NetworkError>;
    fn body_at(
        &mut self,
        point: Point,
        radius: f64,
        skip: Option<CityActorId>,
    ) -> Result<bool, NetworkError>;
    fn same_level(&self, point: Point, target: Target) -> Result<bool, NetworkError>;
    fn sees(&mut self, point: Point, target: Target) -> Result<bool, NetworkError>;
    fn offscreen(&self, point: Point) -> bool;
}
#[derive(Clone, Copy, Debug)]
pub struct CrewPlacement {
    pub point: Point,
    pub spot: Point,
}
pub fn crew_placements(
    car: EngineCar,
    target: Target,
    world: &mut impl FootEnvironment,
) -> Result<[CrewPlacement; 3], NetworkError> {
    valid(car.point)?;
    target.validate()?;
    if !car.heading.is_finite() || !car.half_width.is_finite() || car.half_width <= 0. {
        return Err(NetworkError::Invalid("actual fire exit geometry"));
    }
    let c = car.heading.cos();
    let s = car.heading.sin();
    let side = car.half_width + 0.7;
    let mut out = [CrewPlacement {
        point: [0.; 2],
        spot: [0.; 2],
    }; 3];
    for (member, p) in out.iter_mut().enumerate() {
        let sign = if member % 2 == 0 { 1. } else { -1. };
        p.point = [
            car.point[0] - s * sign * side - c * member as f64 * 0.9,
            car.point[1] + c * sign * side - s * member as f64 * 0.9,
        ];
        if world.cell_blocked(p.point)? {
            p.point = [
                car.point[0] + s * sign * side,
                car.point[1] - c * sign * side,
            ];
        }
        p.spot = spot(car, target, member as u8, world)?;
    }
    Ok(out)
}
pub fn spot(
    car: EngineCar,
    target: Target,
    member: u8,
    world: &mut impl FootEnvironment,
) -> Result<Point, NetworkError> {
    target.validate()?;
    if member >= 3 {
        return Err(NetworkError::Invalid("actual fire member"));
    }
    let a = (car.point[1] - target.point[1]).atan2(car.point[0] - target.point[0])
        + (f64::from(member) - 1.) * 0.9;
    let mut stand = 5.;
    while stand > 2.5
        && world.blocked([
            target.point[0] + a.cos() * stand,
            target.point[1] + a.sin() * stand,
        ])?
    {
        stand -= 0.5;
    }
    Ok([
        target.point[0] + a.cos() * stand,
        target.point[1] + a.sin() * stand,
    ])
}
pub struct FighterFrame {
    pub target: Target,
    pub car: EngineCar,
    pub engine_live: bool,
    pub wrecked: bool,
    pub phase: Phase,
    pub time: f64,
    pub me: Point,
}
pub struct Fighter {
    pub member: u8,
    pub point: Point,
    pub heading: f64,
    pub velocity: Point,
    pub animation: AnimationState,
    pub down: f64,
    pub spot: Point,
    pub back: bool,
    pub spraying: bool,
    pub gone: bool,
    pub detour: f64,
    pub chase: Option<f64>,
    pub best: f64,
    pub stuck: f64,
}
impl Fighter {
    pub fn new(member: u8, point: Point, heading: f64, spot: Point) -> Result<Self, NetworkError> {
        valid(point)?;
        valid(spot)?;
        if member >= 3 || !heading.is_finite() {
            return Err(NetworkError::Invalid("actual Source Fighter pose/member"));
        }
        Ok(Self {
            member,
            point,
            heading,
            velocity: [0.; 2],
            animation: Default::default(),
            down: 0.,
            spot,
            back: false,
            spraying: false,
            gone: false,
            detour: 0.,
            chase: None,
            best: f64::INFINITY,
            stuck: 0.,
        })
    }
    pub fn knock(&mut self, velocity: Point) -> Result<(), NetworkError> {
        valid(velocity)?;
        self.down = 3.;
        self.velocity = velocity;
        self.heading = velocity[1].atan2(velocity[0]) + std::f64::consts::PI;
        self.spraying = false;
        self.animation.play(Clip::Fall, true, 0.08);
        Ok(())
    }
    pub fn taken(&mut self) {
        self.back = true;
        self.chase = Some(25.);
    }
    /// Returns only same-target water. The Native Source cursor applies it
    /// before the next crew member; movement/animation commit exactly once.
    pub fn walk(
        &mut self,
        f: FighterFrame,
        dt: f64,
        world: &mut impl FootEnvironment,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Option<(crate::fire::Key, f64)>, NetworkError> {
        check_dt(dt)?;
        f.target.validate()?;
        valid(f.me)?;
        self.spraying = false;
        let mut douse = None;
        if let Some(chase) = self.chase.filter(|_| self.down <= 0.) {
            let left = chase - dt;
            self.chase = Some(left);
            if left <= 0. || distance(f.me, self.point) > 70. {
                self.chase = None;
            } else {
                self.steer(f.me, RUN, None, false, world, random)?;
            }
        } else if self.down > 0. {
            self.down -= dt;
            let k = (-4. * dt).exp();
            self.velocity = self.velocity.map(|v| v * k);
        } else {
            let ride = f.engine_live && !f.wrecked;
            let fighting = f.phase == Phase::Work && !self.back && f.time < 60.;
            if fighting && (f.target.on_fire || f.target.smouldering) {
                let gap = distance(self.spot, self.point);
                if gap > 0.7 {
                    self.steer(
                        self.spot,
                        if gap > 10. { RUN } else { WALK * 1.6 },
                        Some(f.car.id),
                        true,
                        world,
                        random,
                    )?;
                } else {
                    self.velocity = [0.; 2];
                }
                if gap < self.best - 0.3 {
                    self.best = gap;
                    self.stuck = 0.;
                } else if gap > 0.7 {
                    self.stuck += dt;
                }
                let far = distance(f.target.point, self.point);
                if far < SPRAY + f.target.length / 2. && world.same_level(self.point, f.target)?
                    || self.stuck > 2. && far < LONG_SPRAY && world.sees(self.point, f.target)?
                {
                    self.heading = (f.target.point[1] - self.point[1])
                        .atan2(f.target.point[0] - self.point[0]);
                    self.spraying = true;
                    douse = Some((f.target.key, dt * HOSE));
                }
            } else {
                self.back = true;
                let goal = if ride {
                    f.car.point
                } else {
                    [
                        2. * self.point[0] - f.target.point[0],
                        2. * self.point[1] - f.target.point[1],
                    ]
                };
                self.steer(
                    goal,
                    if ride { WALK * 1.6 } else { WALK },
                    Some(f.car.id),
                    true,
                    world,
                    random,
                )?;
                if ride && distance(goal, self.point) < 2.8 {
                    self.gone = true;
                }
            }
        }
        let next = [
            self.point[0] + self.velocity[0] * dt,
            self.point[1] + self.velocity[1] * dt,
        ];
        if !world.blocked([next[0], self.point[1]])? {
            self.point[0] = next[0];
        }
        if !world.blocked([self.point[0], next[1]])? {
            self.point[1] = next[1];
        }
        if self.down > 0. {
            if self.down < 1.25 {
                // Source people.ts GETUP
                self.animation.play(Clip::Getup, false, 0.1);
            }
            self.animation.step(dt, 1.);
        } else {
            let speed = self.velocity[0].hypot(self.velocity[1]);
            if self.spraying {
                let pose = if speed < 0.2 {
                    Clip::Hose
                } else {
                    Clip::HoseWalk
                };
                self.animation.play(pose, false, 0.22);
                self.animation.step(
                    dt,
                    if pose == Clip::Hose {
                        1.
                    } else {
                        speed / 1.6 * pose.duration()
                    },
                );
            } else {
                self.animation.locomote(dt, speed, 1.35);
            }
        }
        if self.back && !f.engine_live && world.offscreen(self.point) {
            self.gone = true;
        }
        Ok(douse)
    }
    fn steer(
        &mut self,
        goal: Point,
        speed: f64,
        skip: Option<CityActorId>,
        grid: bool,
        world: &mut impl FootEnvironment,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let result = police::steer(
            self.point,
            goal,
            speed,
            self.detour,
            &mut |p| Ok(!(grid && world.blocked(p)? || world.body_at(p, 0.4, skip)?)),
            random,
        )?;
        self.heading = result.heading;
        self.velocity = result.velocity;
        self.detour = result.detour;
        Ok(())
    }
}
fn valid(p: Point) -> Result<(), NetworkError> {
    if p.into_iter().all(|v| v.is_finite() && v.abs() < 1e7) {
        Ok(())
    } else {
        Err(NetworkError::Invalid("actual Fighter point"))
    }
}
