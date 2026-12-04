//! Actual Source ferry schedule/passenger state; Main owns the single Clock.
use crate::{
    network::{GraphBudget, GraphMemory, NetworkError},
    river::{self, Course, Data, Landing},
};
use serde::Serialize;
use std::sync::Arc;
pub const DWELL: f64 = 75.;
pub const ACC: f64 = 0.25;
pub const SPEED: f64 = 2.4;
pub const FAST: f64 = 6.;
pub const REACH: f64 = 16.;
pub const DECK: f64 = 1.1;
pub const LENGTH: f64 = 11.;
pub const BEAM: f64 = 3.8;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Id(pub usize);
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub vx: f64,
    pub vy: f64,
    pub z: Option<f64>,
    pub stop: Option<usize>,
    pub to: usize,
    pub open: bool,
}
struct Step {
    stop: Option<usize>,
    leg: usize,
    back: bool,
    from: f64,
    duration: f64,
}
struct Ferry {
    legs: Vec<Course>,
    steps: Vec<Step>,
    period: f64,
    pose: Pose,
}
pub struct State {
    pub data: Arc<Data>,
    list: Vec<Ferry>,
    pub me: Option<Id>,
    pub scale: f64,
    bytes: usize,
    _allocation: GraphMemory,
}
#[derive(Debug)]
pub enum Error {
    Data(river::Error),
    Budget(NetworkError),
    Invalid,
    Identity,
}
pub fn run_time(d: f64) -> f64 {
    if d > SPEED * SPEED / ACC {
        d / SPEED + SPEED / ACC
    } else {
        2. * (d / ACC).sqrt()
    }
}
fn run_at(t: f64, d: f64) -> (f64, f64) {
    let total = run_time(d);
    let top = SPEED.min(ACC * total / 2.);
    let ta = top / ACC;
    if t <= 0. {
        return (0., 0.);
    }
    if t >= total {
        return (d, 0.);
    }
    if t < ta {
        return (0.5 * ACC * t * t, ACC * t);
    }
    if t > total - ta {
        let r = total - t;
        return (d - 0.5 * ACC * r * r, ACC * r);
    }
    (0.5 * ACC * ta * ta + top * (t - ta), top)
}
impl State {
    pub fn new(data: Arc<Data>, budget: &GraphBudget) -> Result<Self, Error> {
        if !data.owned_by(budget) {
            return Err(Error::Identity);
        }
        data.validate().map_err(Error::Data)?;
        let bytes = std::mem::size_of::<Self>()
            + data.ferries().len() * std::mem::size_of::<Ferry>()
            + data
                .ferries()
                .iter()
                .map(|f| {
                    f.legs.len() * std::mem::size_of::<Course>()
                        + f.legs.iter().map(|p| p.len() * 8).sum::<usize>()
                        + f.legs.len() * 4 * std::mem::size_of::<Step>()
                })
                .sum::<usize>();
        let allocation = budget.reserve_memory(bytes).map_err(Error::Budget)?;
        let mut list = Vec::with_capacity(data.ferries().len());
        for line in data.ferries() {
            let mut legs = Vec::with_capacity(line.legs.len());
            for points in &line.legs {
                legs.push(Course::new(points).map_err(Error::Data)?);
            }
            let mut steps = Vec::with_capacity(legs.len() * 4);
            let mut at = 0.;
            let mut add = |stop, leg, back, duration| {
                steps.push(Step {
                    stop,
                    leg,
                    back,
                    from: at,
                    duration,
                });
                at += duration;
            };
            for (k, c) in legs.iter().enumerate() {
                add(Some(k), k, false, DWELL);
                add(None, k, false, run_time(c.length));
            }
            for (k, c) in legs.iter().enumerate().rev() {
                add(Some(k + 1), k, true, DWELL);
                add(None, k, true, run_time(c.length));
            }
            let p = legs[0].at(&line.legs[0], 0.);
            list.push(Ferry {
                legs,
                steps,
                period: at,
                pose: Pose {
                    x: p.x,
                    y: p.y,
                    h: p.ang,
                    vx: 0.,
                    vy: 0.,
                    z: None,
                    stop: Some(0),
                    to: 1,
                    open: false,
                },
            });
        }
        Ok(Self {
            data,
            list,
            me: None,
            scale: 1.,
            bytes,
            _allocation: allocation,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn poses(&self) -> impl Iterator<Item = (Id, &Pose)> {
        self.list.iter().enumerate().map(|(i, f)| (Id(i), &f.pose))
    }
    pub fn pose(&self, id: Id) -> Option<&Pose> {
        self.list.get(id.0).map(|f| &f.pose)
    }
    fn place(&self, id: Id, sec: f64, day: f64) -> (river::Point, f64, Option<usize>, usize, bool) {
        let f = &self.list[id.0];
        let line = &self.data.ferries()[id.0];
        let h = sec / 3600.;
        let elapsed = sec - line.hours[0] * 3600.;
        let open = (line.all_year || (91. ..=304.).contains(&day))
            && h >= line.hours[0]
            && h < line.hours[1]
            && elapsed < (((line.hours[1] - line.hours[0]) * 3600.) / f.period).floor() * f.period;
        if !open {
            return (f.legs[0].at(&line.legs[0], 0.), 0., Some(0), 1, false);
        }
        let tau = elapsed % f.period;
        let step = f
            .steps
            .iter()
            .find(|s| tau < s.from + s.duration)
            .unwrap_or_else(|| f.steps.last().unwrap());
        let c = &f.legs[step.leg];
        let points = &line.legs[step.leg];
        let to = if step.back { step.leg } else { step.leg + 1 };
        if step.stop.is_some() {
            let mut p = c.at(points, if step.back { c.length } else { 0. });
            if step.back {
                p.ang += std::f64::consts::PI;
            }
            return (p, 0., step.stop, to, true);
        }
        let (d, v) = run_at(tau - step.from, c.length);
        let mut p = c.at(points, if step.back { c.length - d } else { d });
        if step.back {
            p.ang += std::f64::consts::PI;
        }
        (p, v, None, to, true)
    }
    pub fn update(
        &mut self,
        clock: f64,
        day: f64,
        dt: f64,
        mut water: impl FnMut(f64, f64) -> Option<f64>,
    ) -> Result<(), Error> {
        if !clock.is_finite()
            || !day.is_finite()
            || !(1. ..=365.).contains(&day)
            || !dt.is_finite()
            || dt < 0.
        {
            return Err(Error::Invalid);
        }
        for i in 0..self.list.len() {
            self.list[i].pose = self.preview(Id(i), clock, day, dt, &mut water)?;
        }
        Ok(())
    }
    /// Read-only next state for the same held WorldSteps prefix. Main commits
    /// exactly once at the original Source ferry phase after support is ready.
    pub fn preview(
        &self,
        id: Id,
        clock: f64,
        day: f64,
        dt: f64,
        mut water: impl FnMut(f64, f64) -> Option<f64>,
    ) -> Result<Pose, Error> {
        if id.0 >= self.list.len() {
            return Err(Error::Identity);
        }
        if !clock.is_finite()
            || !day.is_finite()
            || !(1. ..=365.).contains(&day)
            || !dt.is_finite()
            || dt < 0.
        {
            return Err(Error::Invalid);
        }
        let sec = clock.rem_euclid(86400.);
        let (p, v, stop, to, open) = self.place(id, sec, day);
        let f = &self.list[id.0];
        let dh = (p.ang - f.pose.h).sin().atan2((p.ang - f.pose.h).cos());
        let h = if v > 0.5 || dt <= 0. {
            p.ang
        } else {
            f.pose.h + dh.clamp(-0.5 * dt, 0.5 * dt)
        };
        let z = water(p.x, p.y);
        if z.is_some_and(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }

        Ok(Pose {
            x: p.x,
            y: p.y,
            h,
            vx: p.ang.cos() * v,
            vy: p.ang.sin() * v,
            z,
            stop,
            to,
            open,
        })
    }
    pub fn near(&self, point: [f64; 2], any: bool) -> Option<Id> {
        if self.me.is_some() {
            return None;
        }
        self.poses().find_map(|(id, p)| {
            let stop = p.stop?;
            if p.z.is_none() || (!p.open && !any) {
                return None;
            }
            let gate = self.data.ferries()[id.0].stops[stop].gate;
            ((point[0] - p.x).hypot(point[1] - p.y) < REACH
                || (point[0] - gate[0]).hypot(point[1] - gate[1]) < REACH / 2.)
                .then_some(id)
        })
    }
    pub fn landing(&self, id: Id) -> Option<&Landing> {
        self.pose(id)?
            .stop
            .and_then(|s| self.data.ferries()[id.0].stops.get(s))
    }
    pub fn ashore(landing: &Landing) -> [f64; 2] {
        let d = [
            landing.gate[0] - landing.berth[0],
            landing.gate[1] - landing.berth[1],
        ];
        let n = d[0].hypot(d[1]);
        let n = if n == 0. { 1. } else { n };
        [
            landing.gate[0] + d[0] / n * 2.5,
            landing.gate[1] + d[1] / n * 2.5,
        ]
    }
    pub fn board(&mut self, id: Id) -> Result<(), Error> {
        if self.me.is_some()
            || self
                .pose(id)
                .is_none_or(|p| !p.open || p.stop.is_none() || p.z.is_none())
        {
            return Err(Error::Identity);
        }
        self.me = Some(id);
        self.scale = 1.;
        Ok(())
    }
    pub fn leave(&mut self) {
        self.me = None;
        self.scale = 1.;
    }
    pub fn speed_up(&mut self, dt: f64, hold: bool) -> Result<f64, Error> {
        if !dt.is_finite() || dt < 0. {
            return Err(Error::Invalid);
        }
        let target = if hold { FAST } else { 1. };
        self.scale +=
            (target - self.scale) * (dt * if target > self.scale { 1.5 } else { 4. }).min(1.);
        if (self.scale - target).abs() < 0.02 {
            self.scale = target;
        }
        Ok(self.scale)
    }
}
