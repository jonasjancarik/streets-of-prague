//! Actual source six-corner ordinary-car rollover. No selectable handling mode.
use crate::{
    interaction::distance,
    vehicle::{Dimensions, Profile},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    Wheels,
    Side,
    Roof,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub angle: f64,
    pub rate: f64,
    pub lift: f64,
    pub moving: bool,
    pub pivot: i8,
    pub pivot_x: f64,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            angle: 0.,
            rate: 0.,
            lift: 0.,
            moving: true,
            pivot: -1,
            pivot_x: 0.,
        }
    }
}
impl Snapshot {
    fn valid(self) -> bool {
        [self.angle, self.rate, self.lift, self.pivot_x]
            .into_iter()
            .all(f64::is_finite)
            && (-1..=5).contains(&self.pivot)
    }
}
#[derive(Clone, Copy, Debug)]
struct Shape {
    pts: [[f64; 2]; 6],
    h: f64,
    k2: f64,
    w: f64,
}
impl Shape {
    fn ordinary(d: Dimensions) -> Result<Self, Error> {
        if ![d.width, d.height]
            .into_iter()
            .all(|v| v.is_finite() && v > 0.)
        {
            return Err(Error::Invalid);
        }
        let (w, h) = (d.width / 2., d.height);
        let boxy = h > 1.9;
        let top = w * if boxy { 0.96 } else { 0.86 };
        let shoulder = h * if boxy { 0.85 } else { 0.6 };
        let k2 = (d.width * d.width + h * h) / 12.;
        if !k2.is_finite() {
            return Err(Error::Invalid);
        }
        Ok(Self {
            pts: [
                [w, 0.],
                [w, shoulder],
                [top, h],
                [-top, h],
                [-w, shoulder],
                [-w, 0.],
            ],
            h: h * if boxy { 0.42 } else { 0.38 },
            k2,
            w,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Rollover {
    shape: Shape,
    state: Snapshot,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub across: f64,
    pub landing: f64,
    pub corner: Option<[f64; 3]>,
}
impl Rollover {
    pub fn new(profile: &Profile, side: i8, speed: f64) -> Result<Self, Error> {
        if !profile.valid() {
            return Err(Error::Invalid);
        }
        Self::ordinary(profile.dimensions(), side, speed)
    }
    pub(crate) fn ordinary(d: Dimensions, side: i8, speed: f64) -> Result<Self, Error> {
        let shape = Shape::ordinary(d)?;
        let mut out = Self {
            shape,
            state: Snapshot::default(),
        };
        if ![-1, 1].contains(&side) || !speed.is_finite() || speed < 0. {
            return Err(Error::Invalid);
        }
        out.state.rate =
            -(side as f64) * speed * shape.h / (shape.k2 + shape.w * shape.w + shape.h * shape.h);
        if !out.state.rate.is_finite() {
            return Err(Error::Invalid);
        }
        Ok(out)
    }
    pub fn lying(profile: &Profile, angle: f64) -> Result<Self, Error> {
        if !profile.valid() {
            return Err(Error::Invalid);
        }
        Self::lying_ordinary(profile.dimensions(), angle)
    }
    pub(crate) fn lying_ordinary(d: Dimensions, angle: f64) -> Result<Self, Error> {
        let mut r = Self::ordinary(d, 1, 0.)?;
        if !angle.is_finite() {
            return Err(Error::Invalid);
        }
        r.state.angle = angle;
        r.state.rate = 0.;
        r.state.moving = false;
        let (c, s) = (angle.cos(), angle.sin());
        r.state.lift = -r
            .shape
            .pts
            .iter()
            .map(|[x, y]| x * s + y * c)
            .fold(f64::INFINITY, f64::min);
        Ok(r)
    }
    pub fn restore(profile: &Profile, state: Snapshot) -> Result<Self, Error> {
        if !profile.valid() {
            return Err(Error::Invalid);
        }
        Self::restore_ordinary(profile.dimensions(), state)
    }
    pub(crate) fn restore_ordinary(d: Dimensions, state: Snapshot) -> Result<Self, Error> {
        if !state.valid() {
            return Err(Error::Invalid);
        }
        Ok(Self {
            shape: Shape::ordinary(d)?,
            state,
        })
    }
    pub fn snapshot(self) -> Snapshot {
        self.state
    }
    pub fn face(self) -> Face {
        let a = self.state.angle.sin().atan2(self.state.angle.cos()).abs();
        if a < 0.6 {
            Face::Wheels
        } else if a > 2.4 {
            Face::Roof
        } else {
            Face::Side
        }
    }
    pub fn push(&mut self, side: i8, speed: f64) -> Result<(), Error> {
        if ![-1, 1].contains(&side) || !speed.is_finite() || speed < 0. {
            return Err(Error::Invalid);
        }
        let s = self.shape;
        let rate = self.state.rate - (side as f64) * speed * s.h / (s.k2 + s.w * s.w + s.h * s.h);
        if !rate.is_finite() {
            return Err(Error::Invalid);
        }
        self.state.rate = rate;
        self.state.moving = true;
        Ok(())
    }
    pub(crate) fn substeps(&self, dt: f64, max_substeps: usize) -> Result<usize, Error> {
        if !dt.is_finite() || dt < 0. {
            return Err(Error::Invalid);
        }
        if !self.state.moving {
            return Ok(0);
        }
        let n = (dt / 0.004).ceil().max(1.);
        if !n.is_finite() || n > max_substeps as f64 || max_substeps == 0 {
            return Err(Error::Limit);
        }
        Ok(n as usize)
    }
    pub fn step(&mut self, dt: f64, max_substeps: usize) -> Result<Step, Error> {
        let n = self.substeps(dt, max_substeps)?;
        if n == 0 {
            return Ok(Step::default());
        }
        let mut candidate = *self;
        let out = candidate.advance(dt, n);
        if !candidate.state.valid() || ![out.across, out.landing].into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        *self = candidate;
        Ok(out)
    }
    fn advance(&mut self, dt: f64, n: usize) -> Step {
        let mut out = Step::default();
        let sh = self.shape;
        for _ in 0..n {
            let (c, s) = (self.state.angle.cos(), self.state.angle.sin());
            let (mut q, mut low, mut qx) = (0, f64::INFINITY, 0.);
            for (j, [x, y]) in sh.pts.into_iter().enumerate() {
                let (rx, ry) = (x * c - y * s, x * s + y * c);
                let lower = ry < low - 1e-4
                    || (ry < low + 1e-4
                        && if self.state.rate > 0. {
                            rx < qx
                        } else {
                            rx > qx
                        });
                if lower {
                    q = j;
                    low = ry;
                    qx = rx;
                }
            }
            let origin = if self.state.pivot < 0 {
                0.
            } else {
                self.state.pivot_x - self.rot_x(self.state.pivot as usize, c, s)
            };
            if q != self.state.pivot as usize {
                if self.state.pivot >= 0 {
                    let [x, y] = sh.pts[q];
                    let hit = self.state.rate.abs() * distance(x, y - sh.h);
                    if hit > out.landing {
                        out.landing = hit;
                        out.corner = Some([x, y, self.state.angle]);
                    }
                    self.state.rate *= 0.42;
                    if self.state.rate.abs() < 0.3 {
                        self.state.rate = 0.;
                        self.state.moving = false;
                    }
                }
                self.state.pivot = q as i8;
                self.state.pivot_x = origin + qx;
                if !self.state.moving {
                    break;
                }
            }
            let [px, py] = sh.pts[q];
            let (cgx, cgy) = (-sh.h * s, sh.h * c);
            let (dx, dy) = (cgx - (px * c - py * s), cgy - (px * s + py * c));
            self.state.rate += (-9.81 * dx / (sh.k2 + dx * dx + dy * dy)) * (dt / n as f64);
            self.state.angle += self.state.rate * (dt / n as f64);
            let (c2, s2) = (self.state.angle.cos(), self.state.angle.sin());
            let new_x = self.state.pivot_x - self.rot_x(q, c2, s2);
            out.across += new_x - origin;
            self.state.lift = -(px * s2 + py * c2);
        }
        out
    }
    fn rot_x(&self, j: usize, c: f64, s: f64) -> f64 {
        let [x, y] = self.shape.pts[j];
        x * c - y * s
    }
    pub fn trip_speed(profile: &Profile) -> Result<f64, Error> {
        if !profile.valid() {
            return Err(Error::Invalid);
        }
        Self::trip_speed_ordinary(profile.dimensions())
    }
    pub(crate) fn trip_speed_ordinary(d: Dimensions) -> Result<f64, Error> {
        let sh = Shape::ordinary(d)?;
        let w = d.width * 0.43;
        let r = distance(w, sh.h);
        Ok((2. * 9.81 * (r - sh.h) * (sh.k2 + r * r)).sqrt() / sh.h)
    }
}
