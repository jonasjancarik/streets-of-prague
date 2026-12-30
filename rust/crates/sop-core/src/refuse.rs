//! Source refuse.ts policy and authored placement. The existing Traffic and
//! shared person owners retain bodies, leases, World and the one simulation clock.
use crate::{
    city_identity::CityActorId,
    driving::Car,
    network::{NetworkError, Point},
    player::{AnimationState, Clip},
    police,
};
mod round;
pub use round::{Advance, Round, RoundFrame};
pub const CREW: usize = 2;
pub const FIGURES: usize = 16;
pub const BIN_DRAWS: usize = 32;
pub const CRAWL: f64 = 5.5;
pub const CENTRE: Point = [-3205., 3097.];
pub const ROUNDS: f64 = 6000.;
pub const STEP: f64 = 0.45;
const HANDLE: f64 = 0.8;
const WALK: f64 = 1.7;
const PUSH: f64 = 1.25;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Drive,
    Brake,
    Work,
    Taken,
    Gone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Ride,
    Fetch,
    In,
    Wheel,
    Tip,
    Return,
    Out,
    Back,
    Leave,
}
#[derive(Clone, Copy, Debug)]
pub struct Cart {
    pub id: CityActorId,
    pub point: Point,
    pub heading: f64,
    pub velocity: Point,
    pub length: f64,
    pub width: f64,
    pub burnt: bool,
}
impl Cart {
    pub fn from_car(id: CityActorId, car: &Car) -> Result<Self, NetworkError> {
        if !car
            .four_wheel()
            .is_some_and(|c| c.class == crate::vehicle::FourWheelClass::Garbage)
            || !crate::vehicle::matches_car(car)
        {
            return Err(NetworkError::Invalid("actual Refuse Garbage profile"));
        }
        let d = car.dimensions();
        let c = Self {
            id,
            point: [car.x, car.y],
            heading: car.h,
            velocity: [car.vx, car.vy],
            length: d.length,
            width: d.width,
            burnt: car.burnt == Some(true),
        };
        valid(c.point)?;
        valid(c.velocity)?;
        if !c.heading.is_finite() {
            return Err(NetworkError::Invalid("Refuse heading"));
        }
        Ok(c)
    }
    pub fn speed(self) -> f64 {
        self.velocity[0].hypot(self.velocity[1])
    }
    pub fn step(self, side: f64) -> Point {
        let back = self.length / 2. - 0.22;
        let across = side * (self.width / 2. - 0.32);
        [
            self.point[0] - self.heading.cos() * back - self.heading.sin() * across,
            self.point[1] - self.heading.sin() * back + self.heading.cos() * across,
        ]
    }
    pub fn slot(self, side: f64) -> Point {
        let back = self.length / 2. + 0.45;
        [
            self.point[0] - self.heading.cos() * back - self.heading.sin() * side * 0.55,
            self.point[1] - self.heading.sin() * back + self.heading.cos() * side * 0.55,
        ]
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Door {
    pub point: Point,
    pub normal: Point,
    pub again: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Bin {
    pub id: u64,
    pub point: Point,
    pub heading: f64,
    pub tilt: f64,
    pub lift: f64,
    pub colour: u32,
    pub left: bool,
}
pub trait Environment {
    fn cell(&mut self, point: Point) -> Result<bool, NetworkError>;
    fn body_at(
        &mut self,
        point: Point,
        radius: f64,
        skip: Option<CityActorId>,
    ) -> Result<bool, NetworkError>;
    fn offscreen(&self, point: Point) -> bool;
}
fn blocked(world: &mut impl Environment, p: Point) -> Result<bool, NetworkError> {
    for [x, y] in [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]] {
        if world.cell([p[0] + x, p[1] + y])? {
            return Ok(true);
        }
    }
    Ok(false)
}
pub fn street(hw: &str, bridge: bool, tunnel: bool) -> bool {
    !bridge
        && !tunnel
        && !matches!(
            hw,
            "busway" | "motorway" | "motorway_link" | "trunk" | "trunk_link" | "primary" | "primary_link"
        )
}
pub fn wanted(hour: f64, point: Point, quiet: bool) -> usize {
    if quiet || distance(point, CENTRE) >= ROUNDS || !(5. ..23.).contains(&hour) {
        0
    } else if (6. ..12.).contains(&hour) {
        3
    } else {
        2
    }
}
/// The exact Source facade scan. At most two actual candidate doors; no RNG,
/// synthetic opening, graph connector or movement is produced here.
pub fn doors(
    path: &crate::network::Polyline,
    station: f64,
    oneway: bool,
    width: f64,
    world: &mut impl Environment,
) -> Result<Vec<Door>, NetworkError> {
    let mut out: Vec<Door> = Vec::with_capacity(4);
    for at in [station - 1., station + 6.] {
        let q = path.at(at);
        let (tx, ty) = (q.ang.cos(), q.ang.sin());
        for side in if oneway || width < 8. {
            &[1., -1.][..]
        } else {
            &[1.][..]
        } {
            let nx = q.ang.sin() * side;
            let ny = -q.ang.cos() * side;
            for i in 0..46 {
                let d = 1.5 + f64::from(i) * 0.25;
                if d >= 13. {
                    break;
                }
                let point = [q.x + nx * d, q.y + ny * d];
                if !world.cell(point)? {
                    continue;
                }
                let mut solid = true;
                for (k, a) in [(1.2, 0.), (2.5, 0.), (0.5, 1.5), (0.5, -1.5)] {
                    if !world.cell([q.x + nx * (d + k) + tx * a, q.y + ny * (d + k) + ty * a])? {
                        solid = false;
                        break;
                    }
                }
                if solid {
                    let door = Door {
                        point: [q.x + nx * (d - 0.45), q.y + ny * (d - 0.45)],
                        normal: [-nx, -ny],
                        again: false,
                    };
                    out.push(door);
                }
                break;
            }
        }
    }
    let mut unique = Vec::with_capacity(CREW);
    for (i, d) in out.iter().enumerate() {
        if !out[..i].iter().any(|b| distance(d.point, b.point) < 3.) {
            unique.push(*d);
            if unique.len() == CREW {
                break;
            }
        }
    }
    Ok(unique)
}
pub struct DustmanFrame {
    pub cart: Cart,
    pub phase: Phase,
    pub bin: Option<Bin>,
    pub next_bin: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Dustman {
    pub logical_id: u64,
    pub point: Point,
    pub heading: f64,
    pub velocity: Point,
    pub animation: AnimationState,
    pub side: f64,
    pub job: Job,
    pub time: f64,
    pub door: Option<Door>,
    pub bin: Option<u64>,
    pub down: f64,
    pub detour: f64,
    pub best: f64,
    pub stuck: f64,
    pub gone: bool,
}
impl Dustman {
    pub fn new(
        logical_id: u64,
        cart: Cart,
        member: usize,
        phase: f64,
    ) -> Result<Self, NetworkError> {
        if member >= CREW || !phase.is_finite() || !(0. ..1.).contains(&phase) {
            return Err(NetworkError::Invalid("actual Source dustman constructor"));
        }
        let mut m = Self {
            logical_id,
            point: cart.point,
            heading: cart.heading,
            velocity: [0.; 2],
            animation: AnimationState {
                name: Clip::Hold,
                t: phase * Clip::Hold.duration(),
                ..Default::default()
            },
            side: if member == 0 { 1. } else { -1. },
            job: Job::Ride,
            time: 0.,
            door: None,
            bin: None,
            down: 0.,
            detour: 0.,
            best: f64::INFINITY,
            stuck: 0.,
            gone: false,
        };
        m.ride(cart);
        Ok(m)
    }
    pub fn walking(&self) -> bool {
        !matches!(self.job, Job::Ride | Job::In | Job::Out)
    }
    pub fn ride(&mut self, cart: Cart) {
        self.point = cart.step(self.side);
        self.heading = cart.heading;
        self.velocity = cart.velocity;
        self.job = Job::Ride;
        self.animation.play(Clip::Hold, false, 0.2);
    }
    pub fn go(&mut self, job: Job) {
        self.job = job;
        self.time = 0.;
        self.best = f64::INFINITY;
        self.stuck = 0.;
    }
    pub fn knock(&mut self, velocity: Point, bin: Option<&mut Bin>) -> Result<(), NetworkError> {
        valid(velocity)?;
        if matches!(self.job, Job::In | Job::Out) {
            return Ok(());
        }
        if let Some(b) = bin {
            b.left = true;
            b.tilt = 0.;
            b.lift = 0.;
        }
        self.bin = None;
        self.down = 3.;
        self.velocity = velocity;
        self.heading = velocity[1].atan2(velocity[0]) + std::f64::consts::PI;
        self.animation.play(Clip::Fall, true, 0.08);
        if self.job != Job::Leave {
            self.job = Job::Back;
        }
        Ok(())
    }
    pub fn start_fetch(&mut self, cart: Cart, door: Door, duplicate_door: bool) {
        let mut d = door;
        if duplicate_door {
            d.point[0] += -d.normal[1] * 1.1;
            d.point[1] += d.normal[0] * 1.1;
        }
        self.door = Some(d);
        let s = cart.step(self.side);
        self.point = [
            s[0] - cart.heading.sin() * self.side * 0.5,
            s[1] + cart.heading.cos() * self.side * 0.5,
        ];
        self.job = Job::Fetch;
        self.best = f64::INFINITY;
        self.stuck = 0.;
        self.time = 0.;
    }
    pub fn abandon(
        &mut self,
        cart: Cart,
        taken: bool,
        bin: Option<&mut Bin>,
        world: &impl Environment,
    ) {
        if taken && self.job == Job::Ride && self.down <= 0. {
            return;
        }
        if let Some(b) = bin {
            b.left = true;
            b.lift = 0.;
            b.tilt = 0.;
        }
        self.bin = None;
        if self.job == Job::Ride {
            self.point[0] += -cart.heading.sin() * self.side * 0.8;
            self.point[1] += cart.heading.cos() * self.side * 0.8;
        }
        self.job = Job::Leave;
        self.time = 0.;
        if world.offscreen(self.point) {
            self.gone = true;
        }
    }
    pub fn hold_on(
        &mut self,
        cart: Cart,
        pull: f64,
        dt: f64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if self.job != Job::Ride || self.down > 0. {
            return Ok(());
        }
        self.ride(cart);
        let risk = (cart.speed() - 11.).max(0.) * 0.1 + (pull - 7.).max(0.) * 0.12;
        // Source draws even at zero risk; the existing session cursor owns it.
        if sample(random)? < risk * dt {
            let side = [
                -cart.heading.sin() * self.side,
                cart.heading.cos() * self.side,
            ];
            self.point[0] += side[0] * 0.5;
            self.point[1] += side[1] * 0.5;
            self.knock(
                [
                    cart.velocity[0] * 0.6 + side[0] * 2.5,
                    cart.velocity[1] * 0.6 + side[1] * 2.5,
                ],
                None,
            )?;
            self.down = 3. + (cart.speed() / 10.).min(2.);
        }
        Ok(())
    }
    fn stalled(&mut self, d: f64, dt: f64) -> bool {
        if d < self.best - 0.25 {
            self.best = d;
            self.stuck = 0.;
        } else {
            self.stuck += dt;
        }
        self.stuck > 14.
    }
    fn to(
        &mut self,
        p: Point,
        speed: f64,
        cart: Cart,
        world: &mut impl Environment,
        random: &mut impl FnMut() -> f64,
    ) -> Result<f64, NetworkError> {
        let d = distance(p, self.point);
        if d > 0.15 {
            let skip = (d < 2.5).then_some(cart.id);
            let steering = police::steer(
                self.point,
                p,
                speed.min(d * 3.),
                self.detour,
                &mut |q| Ok(!blocked(world, q)? && !world.body_at(q, 0.4, skip)?),
                random,
            )?;
            self.heading = steering.heading;
            self.velocity = steering.velocity;
            self.detour = steering.detour;
        } else {
            self.velocity = [0.; 2];
        }
        Ok(d)
    }
    /// The owner computes on a copy/private session cursor and publishes this
    /// result only after its actual chosen support is ready. `next_bin` is a
    /// reserved identity, never an allocation or mutation of the global bin table.
    pub fn step(
        &mut self,
        frame: DustmanFrame,
        dt: f64,
        world: &mut impl Environment,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Option<Bin>, NetworkError> {
        let DustmanFrame {
            cart,
            phase,
            mut bin,
            next_bin,
        } = frame;
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("Refuse step"));
        }
        self.time += dt;
        if self.down > 0. {
            self.down -= dt;
            let k = (-4. * dt).exp();
            self.velocity = self.velocity.map(|v| v * k);
        } else {
            match self.job {
                Job::Ride => {
                    self.animation.step(dt, 1.);
                    return Ok(bin);
                }
                Job::Fetch => {
                    let p = self
                        .door
                        .ok_or(NetworkError::Invalid("Refuse fetch door"))?
                        .point;
                    let d = self.to(p, WALK, cart, world, random)?;
                    if d < 0.5 {
                        self.go(Job::In);
                        self.velocity = [0.; 2];
                        self.time = -(1.5 + sample(random)? * 2.5);
                    } else if self.stalled(d, dt) {
                        self.go(Job::Back);
                    }
                }
                Job::In => {
                    if self.time >= 0. {
                        let d = self
                            .door
                            .ok_or(NetworkError::Invalid("Refuse indoor door"))?;
                        self.heading = d.normal[1].atan2(d.normal[0]);
                        let choose = sample(random)?;
                        let count = if sample(random)? < 0.1 { 5 } else { 4 };
                        let colours = [0x60676a, 0x3b3e41, 0x3a5b45, 0x50575b, 0x6e5236];
                        bin = Some(Bin {
                            id: next_bin,
                            point: [
                                d.point[0] + d.normal[0] * HANDLE,
                                d.point[1] + d.normal[1] * HANDLE,
                            ],
                            heading: self.heading,
                            tilt: 0.,
                            lift: 0.,
                            colour: colours[(choose * f64::from(count)).floor() as usize],
                            left: false,
                        });
                        self.bin = Some(next_bin);
                        self.go(Job::Wheel);
                    }
                }
                Job::Wheel => {
                    let d = self.to(cart.slot(self.side), PUSH, cart, world, random)?;
                    if d < HANDLE + 0.15 {
                        self.go(Job::Tip);
                        self.velocity = [0.; 2];
                    } else if self.stalled(d, dt) {
                        self.go(Job::Return);
                    }
                }
                Job::Tip => {
                    let b = bin
                        .as_mut()
                        .ok_or(NetworkError::Invalid("Refuse actual lift bin"))?;
                    let s = cart.slot(self.side);
                    let u = self.time / 5.;
                    b.point = s;
                    b.heading = cart.heading;
                    b.tilt = 0.;
                    b.lift = if u < 0.3 {
                        u / 0.3
                    } else if u < 0.7 {
                        1.
                    } else {
                        ((1. - u) / 0.3).max(0.)
                    };
                    self.heading = cart.heading;
                    let target = [
                        s[0] - cart.heading.cos() * (HANDLE + 0.25),
                        s[1] - cart.heading.sin() * (HANDLE + 0.25),
                    ];
                    self.point = [
                        self.point[0] + (target[0] - self.point[0]) * (dt * 4.).min(1.),
                        self.point[1] + (target[1] - self.point[1]) * (dt * 4.).min(1.),
                    ];
                    self.velocity = [0.; 2];
                    if u >= 1. {
                        b.lift = 0.;
                        self.go(Job::Return);
                    }
                }
                Job::Return => {
                    let p = self
                        .door
                        .ok_or(NetworkError::Invalid("Refuse return door"))?
                        .point;
                    let d = self.to(p, PUSH, cart, world, random)?;
                    if d < HANDLE + 0.2 {
                        bin = None;
                        self.bin = None;
                        self.go(Job::Out);
                        self.velocity = [0.; 2];
                        self.time = -if sample(random)? < 0.3 {
                            2. + sample(random)? * 2.
                        } else {
                            0.8 + sample(random)?
                        };
                        if let Some(d) = &mut self.door {
                            d.again = self.time < -2.;
                        }
                    } else if self.stalled(d, dt) {
                        if let Some(b) = &mut bin {
                            b.left = true;
                            b.tilt = 0.;
                            b.lift = 0.;
                        }
                        self.bin = None;
                        self.go(Job::Back);
                    }
                }
                Job::Out => {
                    if self.time >= 0. {
                        let again = self.door.as_ref().is_some_and(|d| d.again);
                        if again {
                            self.time = 0.;
                            self.door.as_mut().unwrap().again = false;
                            self.go(Job::In);
                        } else {
                            self.go(Job::Back);
                        }
                    }
                }
                Job::Back => {
                    if phase == Phase::Gone {
                        self.go(Job::Leave);
                        return Ok(bin);
                    }
                    let s = cart.step(self.side);
                    let taken = phase == Phase::Taken;
                    let d =
                        self.to(s, if taken { 3.6 } else { WALK * 1.2 }, cart, world, random)?;
                    if taken {
                        if d < 1.3 && cart.speed() < 2. {
                            self.ride(cart);
                        } else if d > 45. || self.stalled(d, dt) {
                            self.go(Job::Leave);
                        }
                    } else if d < 1.3 || self.stalled(d, dt) {
                        self.ride(cart);
                    }
                }
                Job::Leave => {
                    let target = [
                        2. * self.point[0] - cart.point[0],
                        2. * self.point[1] - cart.point[1],
                    ];
                    let steering = police::steer(
                        self.point,
                        target,
                        WALK,
                        self.detour,
                        &mut |q| Ok(!blocked(world, q)? && !world.body_at(q, 0.4, None)?),
                        random,
                    )?;
                    self.heading = steering.heading;
                    self.velocity = steering.velocity;
                    self.detour = steering.detour;
                    if world.offscreen(self.point) || self.time > 90. {
                        self.gone = true;
                    }
                }
            }
        }
        if matches!(self.job, Job::In | Job::Out) {
            return Ok(bin);
        }
        let p = [
            self.point[0] + self.velocity[0] * dt,
            self.point[1] + self.velocity[1] * dt,
        ];
        if !blocked(world, [p[0], self.point[1]])? {
            self.point[0] = p[0];
        }
        if !blocked(world, [self.point[0], p[1]])? {
            self.point[1] = p[1];
        }
        if self.bin.is_some() && self.job != Job::Tip {
            let b = bin
                .as_mut()
                .ok_or(NetworkError::Invalid("Refuse wheeled bin"))?;
            let sp = self.velocity[0].hypot(self.velocity[1]);
            b.heading = self.heading;
            b.tilt += ((if sp > 0.2 { 0.4 } else { 0.15 }) - b.tilt) * (dt * 5.).min(1.);
            let grip = -0.3 + (-0.38 + 0.3) * b.tilt.cos() - (1.025 - 0.1) * b.tilt.sin();
            let ahead = 0.36 - grip;
            b.point = [
                self.point[0] + self.heading.cos() * ahead,
                self.point[1] + self.heading.sin() * ahead,
            ];
        }
        if self.down > 0. {
            if self.down < 1.25 {
                self.animation.play(Clip::Getup, false, 0.1);
            }
            self.animation.step(dt, 1.);
        } else if self.bin.is_some() && self.job != Job::Tip {
            self.animation.play(Clip::Push, false, 0.2);
            self.animation.step(
                dt,
                self.velocity[0].hypot(self.velocity[1]) / 1.6 * Clip::Push.duration(),
            );
        } else {
            self.animation
                .locomote(dt, self.velocity[0].hypot(self.velocity[1]), 1.35);
        }
        Ok(bin)
    }
}
fn valid(p: Point) -> Result<(), NetworkError> {
    if p.into_iter().all(f64::is_finite) {
        Ok(())
    } else {
        Err(NetworkError::Invalid("Refuse finite point"))
    }
}
fn sample(random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let r = random();
    if r.is_finite() && (0. ..1.).contains(&r) {
        Ok(r)
    } else {
        Err(NetworkError::Invalid("Refuse random"))
    }
}
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
