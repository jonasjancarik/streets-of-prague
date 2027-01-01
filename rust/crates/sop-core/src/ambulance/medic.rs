//! Source ambulance.ts Medic walking, treatment and theft chase. No actor is
//! allocated here. Native owns the one global City lease and real Ground/body
//! snapshots; cold path storage is charged to that SAME navigation GraphBudget.
use super::{PatientTarget, Phase, check_dt, distance};
use crate::{
    city_identity::CityActorId,
    driving::Car,
    network::{GraphBudget, NetworkError, OwnedAllocation, Point},
    player::{AnimationState, Clip},
    police,
};
const WALK: f64 = 1.9;
const RUN: f64 = 4.6;
const POPS: usize = 1600;
const HEAP: usize = POPS * 8 + 1;
const MAX_CELLS: usize = 46 * 46; // d<=25m, Source1m cells and10m margin, inclusive
pub trait FootEnvironment {
    /// Source grid.at at this exact point (the cab-exit side test).
    fn cell_blocked(&mut self, point: Point) -> Result<bool, NetworkError>;
    /// Actual Source radius.3 five-point predicate; unavailable data is an error.
    fn blocked(&mut self, point: Point) -> Result<bool, NetworkError>;
    fn body_at(
        &mut self,
        point: Point,
        radius: f64,
        skip: Option<CityActorId>,
    ) -> Result<bool, NetworkError>;
    fn offscreen(&self, point: Point) -> bool;
}
#[derive(Clone, Copy, Debug)]
pub struct CrewPlacement {
    pub point: Point,
    pub spot: Point,
}
/// Pure two-member Source getOut/spot selection. All queries complete before
/// Native publishes either actual person or consumes the crew-aboard flag.
pub fn crew_placements(
    car: MedicalCar,
    patient: PatientTarget,
    world: &mut impl FootEnvironment,
) -> Result<[CrewPlacement; 2], NetworkError> {
    valid(car.point)?;
    valid(patient.point)?;
    let mut out = [CrewPlacement {
        point: [0.; 2],
        spot: [0.; 2],
    }; 2];
    let (c, s) = (car.heading.cos(), car.heading.sin());
    let side = car.half_width + 0.7;
    for (i, p) in out.iter_mut().enumerate() {
        let sign = if i == 0 { 1. } else { -1. };
        let along = 1.2 - i as f64 * 1.2;
        let mut point = [
            car.point[0] - s * sign * side + c * along,
            car.point[1] + c * sign * side + s * along,
        ];
        if world.cell_blocked(point)? {
            point = [
                car.point[0] + s * sign * side,
                car.point[1] - c * sign * side,
            ];
        }
        let (fx, fy) = (patient.heading.cos(), patient.heading.sin());
        let along = if i == 0 { -0.60 } else { -0.22 };
        let first = [
            patient.point[0] + fx * along - fy * 0.56 * sign,
            patient.point[1] + fy * along + fx * 0.56 * sign,
        ];
        let spot = if !world.blocked(first)? && !world.body_at(first, 0.30, Some(car.id))? {
            first
        } else {
            let a = (car.point[1] - patient.point[1]).atan2(car.point[0] - patient.point[0])
                + if i == 0 { -0.9 } else { 0.9 };
            let mut stand = 1.1;
            while stand > 0.5
                && world.blocked([
                    patient.point[0] + a.cos() * stand,
                    patient.point[1] + a.sin() * stand,
                ])?
            {
                stand -= 0.2;
            }
            [
                patient.point[0] + a.cos() * stand,
                patient.point[1] + a.sin() * stand,
            ]
        };
        *p = CrewPlacement { point, spot };
    }
    Ok(out)
}
#[derive(Clone, Copy, Debug)]
pub struct MedicalCar {
    pub id: CityActorId,
    pub point: Point,
    pub heading: f64,
    pub half_length: f64,
    pub half_width: f64,
}
impl MedicalCar {
    /// Position of a rig already in service. The crew may need the
    /// location of their own wreck after a fire, even at retirement.
    /// This grants no authority to adopt a vehicle or board it.
    pub fn from_car(id: CityActorId, car: &Car) -> Result<Self, NetworkError> {
        if !crate::traffic::CityVehicle::retained_ambulance_body(id, car) {
            return Err(NetworkError::Invalid("actual medical car"));
        }
        Ok(Self {
            id,
            point: [car.x, car.y],
            heading: car.h,
            half_length: car.dimensions().length / 2.,
            half_width: car.dimensions().width / 2.,
        })
    }
    pub fn rear(self) -> Point {
        let d = self.half_length + 1.;
        [
            self.point[0] - self.heading.cos() * d,
            self.point[1] - self.heading.sin() * d,
        ]
    }
}
pub struct MedicFrame {
    pub patient: PatientTarget,
    pub car: MedicalCar,
    pub rig_live: bool,
    pub wrecked: bool,
    pub phase: Phase,
    pub treated: f64,
    pub load: f64,
    pub me: Point,
}
pub struct Medic {
    pub member: u8,
    pub point: Point,
    pub heading: f64,
    pub velocity: Point,
    pub animation: AnimationState,
    pub down: f64,
    pub spot: Point,
    pub back: bool,
    pub gone: bool,
    pub detour: f64,
    pub best: f64,
    pub stuck: f64,
    pub chase: Option<f64>,
    foot_goal: Option<Point>,
    foot_path: Option<FootPath>,
    foot_retry: f64,
}
struct FootPath {
    points: Vec<Point>,
    _memory: OwnedAllocation,
}
impl Medic {
    pub fn new(member: u8, point: Point, heading: f64, spot: Point) -> Result<Self, NetworkError> {
        valid(point)?;
        valid(spot)?;
        if member >= 2 || !heading.is_finite() {
            return Err(NetworkError::Invalid("Source Medic member/pose"));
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
            gone: false,
            detour: 0.,
            best: f64::INFINITY,
            stuck: 0.,
            chase: None,
            foot_goal: None,
            foot_path: None,
            foot_retry: 0.,
        })
    }
    pub fn knock(&mut self, velocity: Point) -> Result<(), NetworkError> {
        valid(velocity)?;
        self.foot_path = None;
        self.down = 3.;
        self.velocity = velocity;
        self.heading = velocity[1].atan2(velocity[0]) + std::f64::consts::PI;
        self.animation.play(Clip::Fall, true, 0.08);
        Ok(())
    }
    pub fn taken(&mut self) {
        self.back = true;
        self.chase = Some(25.);
    }
    pub fn treating(&self, patient: PatientTarget) -> bool {
        !self.back
            && !self.gone
            && self.down <= 0.
            && (distance(self.point, self.spot) < 0.8
                || (self.stuck > 2.5 && distance(self.point, patient.point) < 7.)
                || (self.stuck > 12. && distance(self.point, patient.point) < 30.))
    }
    pub fn walk(
        &mut self,
        frame: MedicFrame,
        dt: f64,
        budget: &GraphBudget,
        world: &mut impl FootEnvironment,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        check_dt(dt)?;
        valid(frame.patient.point)?;
        valid(frame.me)?;
        let mut treating = false;
        if let Some(chase) = self.chase.as_mut().filter(|_| self.down <= 0.) {
            *chase -= dt;
            if *chase <= 0. || distance(frame.me, self.point) > 70. {
                self.chase = None;
            } else {
                self.steer(frame.me, RUN, None, false, world, random)?;
            }
        } else if self.down > 0. {
            self.down -= dt;
            let k = (-4. * dt).exp();
            self.velocity = self.velocity.map(|v| v * k);
        } else {
            let ride = frame.rig_live && !frame.wrecked;
            let attending = frame.phase == Phase::Work
                && !self.back
                && frame.patient.hurt
                && frame.treated < 9.;
            if frame.load != 0. && !self.back {
                self.walk_to(
                    frame.car.rear(),
                    WALK,
                    dt,
                    0.5,
                    frame.car.id,
                    budget,
                    world,
                    random,
                )?;
            } else if attending {
                let d = distance(self.spot, self.point);
                if d > 0.23 {
                    self.walk_to(
                        self.spot,
                        if d > 10. { RUN } else { WALK * 1.6 },
                        dt,
                        0.5,
                        frame.car.id,
                        budget,
                        world,
                        random,
                    )?;
                } else {
                    self.velocity = [0.; 2];
                    let along = if self.member != 0 { -0.22 } else { -0.60 };
                    self.heading = (frame.patient.point[1] + along * frame.patient.heading.sin()
                        - self.point[1])
                        .atan2(
                            frame.patient.point[0] + along * frame.patient.heading.cos()
                                - self.point[0],
                        );
                    treating = true;
                }
            } else {
                self.back = true;
                let goal = if ride {
                    frame.car.point
                } else {
                    [
                        2. * self.point[0] - frame.patient.point[0],
                        2. * self.point[1] - frame.patient.point[1],
                    ]
                };
                self.walk_to(
                    goal,
                    if ride { WALK * 1.6 } else { WALK },
                    dt,
                    if ride { 2.5 } else { 0.5 },
                    frame.car.id,
                    budget,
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
                self.animation.play(Clip::Getup, false, 0.1);
            }
            self.animation.step(dt, 1.);
        } else if treating {
            self.animation.play(Clip::Attend, false, 0.3);
            self.animation.step(dt, 1.);
        } else {
            self.animation
                .locomote(dt, self.velocity[0].hypot(self.velocity[1]), 1.35);
        }
        if self.back && !frame.rig_live && world.offscreen(self.point) {
            self.gone = true;
        }
        Ok(())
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
        let steered = police::steer(
            self.point,
            goal,
            speed,
            self.detour,
            &mut |p| Ok(!(grid && world.blocked(p)? || world.body_at(p, 0.4, skip)?)),
            random,
        )?;
        self.heading = steered.heading;
        self.velocity = steered.velocity;
        self.detour = steered.detour;
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source actual Medic goal, navigation/World and shared random remain independent"
    )]
    fn walk_to(
        &mut self,
        goal: Point,
        speed: f64,
        dt: f64,
        reach: f64,
        car: CityActorId,
        budget: &GraphBudget,
        world: &mut impl FootEnvironment,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if self.foot_goal.is_none_or(|old| distance(old, goal) > 0.5) {
            self.foot_goal = Some(goal);
            self.foot_path = None;
            self.foot_retry = 0.;
            self.best = f64::INFINITY;
            self.stuck = 0.;
        }
        let d = distance(goal, self.point);
        if d < self.best - 0.3 {
            self.best = d;
            self.stuck = 0.;
        } else if d > 0.5 {
            self.stuck += dt;
        }
        self.foot_retry = (self.foot_retry - dt).max(0.);
        if let Some(path) = &mut self.foot_path {
            let n = path
                .points
                .iter()
                .take_while(|p| distance(**p, self.point) < 0.15)
                .count();
            path.points.drain(..n);
            if let Some(next) = path.points.first().copied()
                && !foot_clear(self.point, next, world)?
            {
                self.foot_path = None;
            }
        }
        if self.foot_path.as_ref().is_none_or(|p| p.points.is_empty())
            && self.stuck > 2.5
            && d <= 25.
            && self.foot_retry == 0.
        {
            self.foot_path = foot_route(budget, self.point, goal, reach, world)?;
            self.foot_retry = 2.;
        }
        if let Some(next) = self
            .foot_path
            .as_ref()
            .and_then(|p| p.points.first())
            .copied()
        {
            let dx = next[0] - self.point[0];
            let dy = next[1] - self.point[1];
            let gap = dx.hypot(dy);
            let v = if dt > 0. { speed.min(gap / dt) } else { 0. };
            self.heading = dy.atan2(dx);
            self.velocity = [self.heading.cos() * v, self.heading.sin() * v];
        } else {
            self.steer(goal, speed, Some(car), true, world, random)?;
        }
        Ok(())
    }
    pub fn retained_path_bytes(&self) -> usize {
        self.foot_path.as_ref().map_or(0, |p| {
            p.points.capacity() * std::mem::size_of::<Point>() + std::mem::size_of::<FootPath>()
        })
    }
}
fn valid(p: Point) -> Result<(), NetworkError> {
    if p.into_iter().any(|v| !v.is_finite() || v.abs() > 1e7) {
        Err(NetworkError::Invalid("Medic actual point"))
    } else {
        Ok(())
    }
}
fn foot_clear(a: Point, b: Point, world: &mut impl FootEnvironment) -> Result<bool, NetworkError> {
    let n = (distance(a, b) / 0.25).ceil().max(1.) as usize;
    if n > 256 {
        return Err(NetworkError::Limit("Medic segment work"));
    }
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        if world.blocked(p)? || world.body_at(p, 0.4, None)? {
            return Ok(false);
        }
    }
    Ok(true)
}
fn foot_route(
    budget: &GraphBudget,
    from: Point,
    goal: Point,
    reach: f64,
    world: &mut impl FootEnvironment,
) -> Result<Option<FootPath>, NetworkError> {
    valid(from)?;
    valid(goal)?;
    if distance(from, goal) > 25. || !reach.is_finite() || reach <= 0. {
        return Err(NetworkError::Invalid("Medic local route scope"));
    }
    let g = [goal[0] - from[0], goal[1] - from[1]];
    let min = [
        g[0].min(0.).floor() as i32 - 10,
        g[1].min(0.).floor() as i32 - 10,
    ];
    let max = [
        g[0].max(0.).ceil() as i32 + 10,
        g[1].max(0.).ceil() as i32 + 10,
    ];
    let width = (max[0] - min[0] + 1) as usize;
    let height = (max[1] - min[1] + 1) as usize;
    let cells = width
        .checked_mul(height)
        .filter(|c| *c <= MAX_CELLS)
        .ok_or(NetworkError::Limit("Medic local cells"))?;
    let bytes = cells * 13 + HEAP * 16 + (POPS + 2) * std::mem::size_of::<Point>() + 4096;
    let mut memory = budget.reserve_owned(0, bytes)?;
    let mut costs = vec![f64::INFINITY; cells];
    let mut previous = vec![-1i32; cells];
    let mut visited = vec![false; cells];
    let index = |x: i32, y: i32| (y - min[1]) as usize * width + (x - min[0]) as usize;
    let point = |i: usize| {
        [
            from[0] + (i % width) as f64 + f64::from(min[0]),
            from[1] + (i / width) as f64 + f64::from(min[1]),
        ]
    };
    let start = index(0, 0);
    costs[start] = 0.;
    let mut heap = Vec::with_capacity(HEAP);
    push(&mut heap, start, g[0].hypot(g[1]))?;
    let mut end = None;
    for _ in 0..POPS {
        let Some(top) = pop(&mut heap) else {
            break;
        };
        if visited[top] {
            continue;
        }
        visited[top] = true;
        let at = point(top);
        let gap = distance(at, goal);
        if gap < reach || gap <= 1.5 && foot_clear(at, goal, world)? {
            end = Some((top, gap < reach));
            break;
        }
        let x = (top % width) as i32 + min[0];
        let y = (top / width) as i32 + min[1];
        for dx in -1..=1 {
            for dy in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = (x + dx, y + dy);
                if nx < min[0] || nx > max[0] || ny < min[1] || ny > max[1] {
                    continue;
                }
                let next = index(nx, ny);
                if visited[next] {
                    continue;
                }
                let cost = costs[top] + f64::from(dx).hypot(f64::from(dy));
                if cost >= costs[next] || !foot_clear(at, point(next), world)? {
                    continue;
                }
                costs[next] = cost;
                previous[next] = top as i32;
                push(
                    &mut heap,
                    next,
                    cost + (f64::from(nx) - g[0]).hypot(f64::from(ny) - g[1]),
                )?;
            }
        }
    }
    let Some((mut i, close)) = end else {
        return Ok(None);
    };
    let mut points = Vec::with_capacity(POPS + 2);
    if !close {
        points.push(goal);
    }
    while i != start {
        if points.len() > POPS {
            return Err(NetworkError::Limit("Medic route backtrace"));
        }
        points.push(point(i));
        i = usize::try_from(previous[i])
            .map_err(|_| NetworkError::Invalid("Medic route parent"))?;
    }
    points.reverse();
    drop(heap);
    drop(previous);
    drop(costs);
    drop(visited);
    memory.retain_owned(
        0,
        points.capacity() * std::mem::size_of::<Point>() + std::mem::size_of::<FootPath>(),
    )?;
    Ok(Some(FootPath {
        points,
        _memory: memory,
    }))
}
fn push(heap: &mut Vec<(usize, f64)>, point: usize, cost: f64) -> Result<(), NetworkError> {
    if heap.len() == HEAP {
        return Err(NetworkError::Limit("Medic Source heap"));
    }
    heap.push((point, cost));
    let mut at = heap.len() - 1;
    while at > 0 {
        let parent = (at - 1) >> 1;
        if heap[parent].1 <= heap[at].1 {
            break;
        }
        heap.swap(at, parent);
        at = parent;
    }
    Ok(())
}
fn pop(heap: &mut Vec<(usize, f64)>) -> Option<usize> {
    let top = heap.first()?.0;
    let last = heap.pop().unwrap();
    if !heap.is_empty() {
        heap[0] = last;
        let mut at = 0;
        loop {
            let left = 2 * at + 1;
            let right = left + 1;
            let mut next = at;
            if left < heap.len() && heap[left].1 < heap[next].1 {
                next = left;
            }
            if right < heap.len() && heap[right].1 < heap[next].1 {
                next = right;
            }
            if next == at {
                break;
            }
            heap.swap(at, next);
            at = next;
        }
    }
    Some(top)
}
