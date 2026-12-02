//! Actual Source cable clock and passenger state. No road-car lease or solver.
use crate::play::Ground;
use serde::{Deserialize, Serialize};
#[path="funicular_contact.rs"]
pub mod contact;
pub const CARS: usize = 3;
pub const FAST: f64 = 6.;
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Spec {
    pub name: String,
    pub hours: Vec<[f64; 2]>,
    pub speed: f64,
    pub acc: f64,
    #[serde(rename = "endWait")]
    pub end_wait: f64,
    #[serde(rename = "midWait")]
    pub mid_wait: f64,
    #[serde(rename = "len")]
    pub length: f64,
    #[serde(rename = "w")]
    pub width: f64,
    pub ticket: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Stop {
    pub at: f64,
    pub name: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Line {
    pub spec: Spec,
    pub length: f64,
    pub mid: Option<f64>,
    pub stops: Vec<Stop>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Path {
    pub pts: Vec<[f64; 2]>,
    pub cum: Vec<f64>,
    pub length: f64,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Car {
    pub id: usize,
    pub line: usize,
    pub flip: bool,
    pub path: Path,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Pose {
    pub point: [f64; 2],
    pub heading: f64,
    pub velocity: [f64; 2],
    pub height: f64,
    pub slope: f64,
    pub along: f64,
    pub up: bool,
    pub stop: Option<usize>,
    pub open: bool,
    pub visible: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct At {
    pub point: [f64; 2],
    pub heading: f64,
}
impl Path {
    pub fn at(&self, s: f64) -> At {
        let s = s.clamp(0., self.length);
        let mut i = 1;
        while i < self.cum.len() - 1 && self.cum[i] < s {
            i += 1;
        }
        let a = self.pts[i - 1];
        let b = self.pts[i];
        let d = self.cum[i] - self.cum[i - 1];
        let t = (s - self.cum[i - 1]) / if d == 0. { 1. } else { d };
        At {
            point: [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            heading: (b[1] - a[1]).atan2(b[0] - a[0]),
        }
    }
}
pub fn validate(lines: &[Line], cars: &[Car]) -> bool {
    if lines.len() != 2 || cars.len() != CARS {
        return false;
    }
    for l in lines {
        let s = &l.spec;
        if ![
            l.length, s.speed, s.acc, s.length, s.width, s.end_wait, s.mid_wait,
        ]
        .into_iter()
        .all(|n| n.is_finite() && n > 0. || n == 0.)
            || l.length <= 0.
            || s.speed <= 0.
            || s.acc <= 0.
            || s.length <= 0.
            || s.width <= 0.
            || l.stops.len() < 2
            || l.stops.len() > 3
            || s.hours.is_empty()
            || s.hours.len() > 3
        {
            return false;
        }
        if !s.hours.iter().all(|h| {
            h[0].is_finite() && h[1].is_finite() && h[0] >= 0. && h[0] < h[1] && h[1] <= 24.
        }) || !l
            .stops
            .iter()
            .all(|p| p.at.is_finite() && p.at >= 0. && p.at <= l.length && p.name.len() <= 128)
            || l.stops[0].at != 0.
            || l.stops.last().unwrap().at != l.length
        {
            return false;
        }
    }
    for (i, c) in cars.iter().enumerate() {
        let p = &c.path;
        if c.id != i
            || c.line >= lines.len()
            || p.pts.len() < 2
            || p.pts.len() > 256
            || p.pts.len() != p.cum.len()
            || p.cum[0] != 0.
            || !p.length.is_finite()
            || p.length <= 0.
            || p.length > 2000.
            || p.cum.last() != Some(&p.length)
            || p.pts
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 600000.)
            || p.cum.windows(2).any(|s| !s[1].is_finite() || s[1] < s[0])
        {
            return false;
        }
    }
    true
}
pub fn run_time(d: f64, v: f64, a: f64) -> f64 {
    if d > v * v / a {
        d / v + v / a
    } else {
        2. * (d / a).sqrt()
    }
}
fn run_at(t: f64, d: f64, v: f64, a: f64) -> (f64, f64) {
    let time = run_time(d, v, a);
    let top = v.min(a * time / 2.);
    let acc = top / a;
    if t <= 0. {
        (0., 0.)
    } else if t >= time {
        (d, 0.)
    } else if t < acc {
        (0.5 * a * t * t, a * t)
    } else if t > time - acc {
        let r = time - t;
        (d - 0.5 * a * r * r, a * r)
    } else {
        (0.5 * a * acc * acc + top * (t - acc), top)
    }
}
impl Line {
    pub fn cable(&self, sec: f64) -> (f64, f64, bool) {
        let s = &self.spec;
        let first = self.mid.map_or(0., |m| run_time(m, s.speed, s.acc));
        let trip = self.mid.map_or_else(
            || run_time(self.length, s.speed, s.acc),
            |m| first + s.mid_wait + run_time(self.length - m, s.speed, s.acc),
        );
        let half = s.end_wait + trip;
        for h in &s.hours {
            let p = sec - h[0] * 3600.;
            if p < 0. || p >= (((h[1] - h[0]) * 3600.) / (2. * half)).floor() * 2. * half {
                continue;
            }
            let up = p % (2. * half) < half;
            let t = p % half - s.end_wait;
            let (d, v) = if let Some(m) = self.mid {
                if t < first {
                    run_at(t, m, s.speed, s.acc)
                } else if t < first + s.mid_wait {
                    (m, 0.)
                } else {
                    let (d, v) = run_at(t - first - s.mid_wait, self.length - m, s.speed, s.acc);
                    (m + d, v)
                }
            } else {
                run_at(t, self.length, s.speed, s.acc)
            };
            return if up {
                (d, v, true)
            } else {
                (self.length - d, -v, true)
            };
        }
        (0., 0., false)
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct State {
    pub poses: [Pose; CARS],
    pub rider: Option<usize>,
    pub scale: f64,
    pub boardings: u64,
    pub alightings: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            poses: [Pose {
                up: true,
                ..Pose::default()
            }; CARS],
            rider: None,
            scale: 1.,
            boardings: 0,
            alightings: 0,
        }
    }
}
impl State {
    pub fn update(&mut self, lines: &[Line], cars: &[Car], clock: f64, world: &impl Ground) {
        for c in cars {
            let line = &lines[c.line];
            let (d, v, open) = line.cable(clock % 86400.);
            let along = if c.flip { line.length - d } else { d };
            let speed = if c.flip { -v } else { v };
            let station = along / line.length * c.path.length;
            let at = c.path.at(station);
            let p = &mut self.poses[c.id];
            p.point = at.point;
            p.heading = at.heading;
            p.along = station;
            p.open = open;
            p.velocity = [at.heading.cos() * speed, at.heading.sin() * speed];
            if v != 0. {
                p.up = speed > 0.;
            } else if along < 0.5 {
                p.up = true;
            } else if along > line.length - 0.5 {
                p.up = false;
            }
            p.stop = if v == 0. {
                line.stops.iter().position(|s| (s.at - along).abs() < 0.5)
            } else {
                None
            };
            let back = c.path.at(station - line.spec.length / 2.).point;
            let front = c.path.at(station + line.spec.length / 2.).point;
            p.visible = world.ready(back[0], back[1]) && world.ready(front[0], front[1]);
            if p.visible {
                let hb = world.terrain_height(back[0], back[1]);
                let hf = world.terrain_height(front[0], front[1]);
                p.visible = hb.is_finite() && hf.is_finite();
                if p.visible {
                    let d = (front[0] - back[0]).hypot(front[1] - back[1]);
                    p.slope = (hf - hb) / if d == 0. { line.spec.length } else { d };
                    p.height = (hb + hf) / 2.;
                }
            }
        }
    }
    pub fn near(&self, lines: &[Line], cars: &[Car], point: [f64; 2], any: bool) -> Option<usize> {
        if self.rider.is_some() {
            return None;
        }
        cars.iter().find_map(|c| {
            let p = &self.poses[c.id];
            if p.stop.is_none() || !p.visible || !p.open && !any {
                return None;
            }
            let s = &lines[c.line].spec;
            let dx = point[0] - p.point[0];
            let dy = point[1] - p.point[1];
            ((dx * p.heading.cos() + dy * p.heading.sin()).abs() < s.length / 2. + 1.
                && (dx * p.heading.sin() - dy * p.heading.cos()).abs() < s.width / 2. + 2.5)
                .then_some(c.id)
        })
    }
    pub fn speed_up(&mut self, dt: f64, hold: bool) -> f64 {
        let target = if hold { FAST } else { 1. };
        self.scale +=
            (target - self.scale) * (dt * if target > self.scale { 1.5 } else { 4. }).min(1.);
        if (self.scale - target).abs() < 0.02 {
            self.scale = target;
        }
        self.scale
    }
    pub fn board(&mut self, id: usize) -> bool {
        if id >= CARS
            || self.rider.is_some()
            || self.poses[id].stop.is_none()
            || !self.poses[id].open
            || !self.poses[id].visible
            || self.boardings == u64::MAX
        {
            return false;
        }
        self.rider = Some(id);
        self.scale = 1.;
        self.boardings += 1;
        true
    }
    pub fn leave(&mut self) -> bool {
        if self.rider.is_none() || self.alightings == u64::MAX {
            return false;
        }
        self.rider = None;
        self.scale = 1.;
        self.alightings += 1;
        true
    }
    pub fn can_leave(&self) -> bool {
        self.rider.is_some_and(|id| self.poses[id].stop.is_some())
    }
    pub fn seat(&self) -> Option<(Pose, [f64; 2])> {
        let p = self.poses[self.rider?];
        Some((p, [p.velocity[0] * self.scale, p.velocity[1] * self.scale]))
    }
}
