//! Source river boats: one seeded owner, actual water/bank queries, no car lease.
use crate::{
    network::{GraphBudget, GraphMemory, NetworkError},
    river::{Data, Reach},
};
use serde::Serialize;
use std::{mem::size_of, sync::Arc};
type Point = [f64; 2];
const NEAR: f64 = 60.;
const SPAWN: f64 = 420.;
const FAR: f64 = 700.;
const ISLANDS: f64 = 520.;
const NARROW: f64 = 14.;
const HOLD: f64 = 70.;
const CLAIM: f64 = 200.;
const BOARD_REACH: f64 = 4.5;
const BOARD_STEP: f64 = 0.8;
pub trait Waters {
    fn water_at(&self, x: f64, y: f64) -> Option<bool>;
    fn terrain_at(&self, x: f64, y: f64, on_water: bool) -> f64;
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8;
    fn fences_block(&self, x: f64, y: f64, r: f64, up: f64) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Cruise,
    Pedal,
    Swan,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct Spec {
    pub len: f64,
    pub beam: f64,
    pub speed: f64,
    pub turn: f64,
    pub look: f64,
    pub bob: f64,
    pub top: f64,
}
impl Kind {
    pub fn spec(self) -> Spec {
        match self {
            Self::Cruise => Spec {
                len: 34.,
                beam: 6.4,
                speed: 2.6,
                turn: 0.1,
                look: 45.,
                bob: 0.05,
                top: 3.75,
            },
            Self::Pedal => Spec {
                len: 3.2,
                beam: 1.8,
                speed: 0.8,
                turn: 0.45,
                look: 7.,
                bob: 0.07,
                top: 2.1,
            },
            Self::Swan => Spec {
                len: 3.4,
                beam: 1.9,
                speed: 0.7,
                turn: 0.4,
                look: 7.,
                bob: 0.07,
                top: 2.4,
            },
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Id(pub usize);
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Boat {
    pub kind: Kind,
    pub live: bool,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub v: f64,
    pub w: f64,
    pub phase: f64,
    pub wander: f64,
    pub side: f64,
    pub next: f64,
    pub turn: f64,
    pub ahead: f64,
    pub moored: bool,
    pub course: Option<usize>,
    pub along: f64,
    pub dir: f64,
    pub about: f64,
    pub z: Option<f64>,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Controls {
    pub move_by: f64,
    pub turn: f64,
}
#[derive(Clone, Copy, Debug)]
struct At {
    x: f64,
    y: f64,
    ang: f64,
    width: f64,
}
struct Fairway {
    cum: Vec<f64>,
    length: f64,
    cuts: Vec<[f64; 2]>,
    boxes: Vec<[f64; 4]>,
}
impl Fairway {
    fn new(reach: &Reach) -> Self {
        let p = &reach.pts;
        let mut cum = Vec::with_capacity(p.len());
        cum.push(0.);
        for pair in p.windows(2) {
            cum.push(
                cum.last().unwrap() + (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]),
            );
        }
        let length = *cum.last().unwrap();
        let mut cuts: Vec<[f64; 2]> = Vec::with_capacity(p.len());
        for (i, q) in p.iter().enumerate() {
            if q[2] >= NARROW {
                continue;
            }
            if let Some(last) = cuts.last_mut().filter(|v| cum[i] - v[1] < 120.) {
                last[1] = cum[i];
            } else {
                cuts.push([cum[i], cum[i]]);
            }
        }
        let mut boxes = Vec::with_capacity((p.len() - 1).div_ceil(32));
        for i in (0..p.len() - 1).step_by(32) {
            let mut b = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for q in &p[i..=(i + 32).min(p.len() - 1)] {
                b[0] = b[0].min(q[0]);
                b[1] = b[1].min(q[1]);
                b[2] = b[2].max(q[0]);
                b[3] = b[3].max(q[1]);
            }
            boxes.push(b);
        }
        Self {
            cum,
            length,
            cuts,
            boxes,
        }
    }
    fn at(&self, r: &Reach, s: f64) -> At {
        let s = s.clamp(0., self.length);
        let (mut lo, mut hi) = (1, self.cum.len() - 1);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.cum[mid] < s {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let (a, b) = (r.pts[lo - 1], r.pts[lo]);
        let den = self.cum[lo] - self.cum[lo - 1];
        let k = (s - self.cum[lo - 1]) / if den == 0. { 1. } else { den };
        At {
            x: a[0] + (b[0] - a[0]) * k,
            y: a[1] + (b[1] - a[1]) * k,
            ang: (b[1] - a[1]).atan2(b[0] - a[0]),
            width: a[2] + (b[2] - a[2]) * k,
        }
    }
    fn project(&self, r: &Reach, p: Point, near: Option<f64>, within: f64) -> (f64, f64) {
        let (mut best, mut s) = (f64::INFINITY, 0.);
        let mut i = 1;
        while i < r.pts.len() {
            if within.is_finite() && (i - 1).is_multiple_of(32) {
                let b = self.boxes[(i - 1) / 32];
                let far = (b[0] - p[0])
                    .max(0.)
                    .max(p[0] - b[2])
                    .hypot((b[1] - p[1]).max(0.).max(p[1] - b[3]))
                    - 1e-6;
                if far > within || far >= best {
                    i += 32;
                    continue;
                }
            }
            if near.is_some_and(|n| self.cum[i] < n - 60. || self.cum[i - 1] > n + 60.) {
                i += 1;
                continue;
            }
            let (a, b) = (r.pts[i - 1], r.pts[i]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let den = dx * dx + dy * dy;
            let k = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / if den == 0. { 1. } else { den })
                .clamp(0., 1.);
            let d = (p[0] - a[0] - dx * k).hypot(p[1] - a[1] - dy * k);
            if d < best {
                best = d;
                s = self.cum[i - 1] + (self.cum[i] - self.cum[i - 1]) * k;
            }
            i += 1;
        }
        (s, best)
    }
    fn narrowest(&self, r: &Reach, from: f64, to: f64) -> f64 {
        let (a, b) = (from.min(to), from.max(to));
        let mut w = self.at(r, a).width.min(self.at(r, b).width);
        for (i, p) in r.pts.iter().enumerate() {
            if self.cum[i] > a && self.cum[i] < b {
                w = w.min(p[2]);
            }
        }
        w
    }
}
#[derive(Debug)]
pub enum Error {
    Budget(NetworkError),
    Invalid,
    Identity,
}
pub struct State {
    pub data: Arc<Data>,
    pub islands: Option<Point>,
    pub list: Vec<Boat>,
    pub me: Option<Id>,
    courses: Vec<Fairway>,
    rng: u64,
    place_next: usize,
    _allocation: GraphMemory,
    bytes: usize,
}
impl State {
    pub fn new(
        data: Arc<Data>,
        islands: Option<Point>,
        budget: &GraphBudget,
    ) -> Result<Self, Error> {
        if !data.owned_by(budget) || islands.is_some_and(|p| !p.into_iter().all(f64::is_finite)) {
            return Err(Error::Invalid);
        }
        let count = if islands.is_some() { 13 } else { 4 };
        let bytes = size_of::<Self>()
            + count * size_of::<Boat>()
            + data.fairway().len() * size_of::<Fairway>()
            + data
                .fairway()
                .iter()
                .map(|r| r.pts.len() * 24 + (r.pts.len() - 1).div_ceil(32) * 32)
                .sum::<usize>();
        let allocation = budget.reserve_memory(bytes).map_err(Error::Budget)?;
        let courses = data.fairway().iter().map(Fairway::new).collect();
        let mut state = Self {
            data,
            islands,
            list: Vec::with_capacity(count),
            me: None,
            courses,
            rng: 7,
            place_next: 0,
            _allocation: allocation,
            bytes,
        };
        for i in 0..count {
            let kind = if i < 4 {
                Kind::Cruise
            } else if (i - 4) % 3 == 2 {
                Kind::Swan
            } else {
                Kind::Pedal
            };
            let phase = state.draw() * 10.;
            state.list.push(Boat {
                kind,
                live: false,
                x: 0.,
                y: 0.,
                h: 0.,
                v: 0.,
                w: 0.,
                phase,
                wander: 0.,
                side: 1.,
                next: 0.,
                turn: 0.,
                ahead: 1.,
                moored: (4..7).contains(&i),
                course: None,
                along: 0.,
                dir: 1.,
                about: 0.,
                z: None,
            });
        }
        Ok(state)
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    fn draw(&mut self) -> f64 {
        self.rng = self.rng * 16807 % 2147483647;
        self.rng as f64 / 2147483647.
    }
    pub fn rng_state(&self) -> u64 {
        self.rng
    }
    fn wet(&self, b: Boat, p: Point, w: &impl Waters) -> bool {
        !(b.kind != Kind::Cruise
            && self
                .islands
                .is_some_and(|is| (p[0] - is[0]).hypot(p[1] - is[1]) > ISLANDS))
            && w.water_at(p[0], p[1]) == Some(true)
    }
    fn fits(&self, b: Boat, p: Point, h: f64, w: &impl Waters) -> bool {
        let s = b.kind.spec();
        let (c, si, l, r) = (h.cos(), h.sin(), s.len / 2. + 1., s.beam / 2. + 0.5);
        [
            [l, 0.],
            [-l, r],
            [-l, -r],
            [0., r],
            [0., -r],
            [l * 0.6, r * 0.6],
            [l * 0.6, -r * 0.6],
        ]
        .into_iter()
        .all(|[f, r]| self.wet(b, [p[0] + c * f + si * r, p[1] + si * f - c * r], w))
    }
    fn run(&self, b: Boat, p: Point, a: f64, max: f64, w: &impl Waters) -> f64 {
        let (c, s, step) = (a.cos(), a.sin(), max / 6.);
        let mut d = step;
        while d <= max {
            if !self.wet(b, [p[0] + c * d, p[1] + s * d], w) {
                return d - step;
            }
            d += step;
        }
        max
    }
    pub fn water_height(b: Boat, p: Point, h: f64, w: &impl Waters) -> f64 {
        let (c, s) = (
            h.cos() * b.kind.spec().len * 0.4,
            h.sin() * b.kind.spec().len * 0.4,
        );
        let heights = [
            w.terrain_at(p[0], p[1], true),
            w.terrain_at(p[0] + c, p[1] + s, true),
            w.terrain_at(p[0] - c, p[1] - s, true),
        ];
        if heights.into_iter().all(f64::is_finite) {
            heights.into_iter().fold(f64::INFINITY, f64::min)
        } else {
            f64::NAN
        }
    }
    fn bank_fits(p: Point, deck: f64, shore: bool, w: &impl Waters) -> bool {
        [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
            .into_iter()
            .all(|[dx, dy]| {
                let (x, y) = (p[0] + dx, p[1] + dy);
                let wet = w.water_at(x, y);
                if wet == Some(true) && shore {
                    return true;
                }
                let ground = w.terrain_at(x, y, false);
                wet == Some(false)
                    && w.cell_at(x, y, 0, ground) == 0
                    && (ground - deck).abs() <= BOARD_STEP
            })
    }
    fn reachable(b: Boat, p: Point, z: f64, at: Point, h: f64, w: &impl Waters) -> bool {
        let d = (p[0] - at[0]).hypot(p[1] - at[1]);
        if d > BOARD_REACH || w.water_at(p[0], p[1]) != Some(false) {
            return false;
        }
        let deck = Self::water_height(b, at, h, w) + 0.4;
        if !deck.is_finite() || (z - deck).abs() > BOARD_STEP || !Self::bank_fits(p, deck, false, w)
        {
            return false;
        }
        let (mut land, mut first) = (false, [0., 0.]);
        let n = (d / 0.25).ceil().max(1.) as usize;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let q = [at[0] + (p[0] - at[0]) * t, at[1] + (p[1] - at[1]) * t];
            let wet = w.water_at(q[0], q[1]);
            if wet.is_none() || w.fences_block(q[0], q[1], 0.3, 0.) {
                return false;
            }
            if wet == Some(true) {
                if land {
                    return false;
                }
                continue;
            }
            if !land {
                land = true;
                first = q;
            }
            if !Self::bank_fits(q, deck, (q[0] - first[0]).hypot(q[1] - first[1]) <= 0.3, w) {
                return false;
            }
        }
        true
    }
    fn landing_at(b: Boat, at: Point, h: f64, w: &impl Waters) -> Option<Point> {
        let mut r = b.kind.spec().beam / 2. + 0.5;
        while r <= BOARD_REACH {
            for i in 0..32 {
                let a = i as f64 * std::f64::consts::PI / 16.;
                let p = [at[0] + a.cos() * r, at[1] + a.sin() * r];
                if !Self::reachable(b, p, w.terrain_at(p[0], p[1], false), at, h, w) {
                    continue;
                }
                if [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]]
                    .into_iter()
                    .all(|[dx, dy]| {
                        let (x, y) = (p[0] + dx, p[1] + dy);
                        w.water_at(x, y) == Some(false)
                            && w.cell_at(x, y, 0, w.terrain_at(x, y, false)) == 0
                    })
                {
                    return Some(p);
                }
            }
            r += 0.5;
        }
        None
    }
    pub fn landing(&self, id: Id, w: &impl Waters) -> Option<Point> {
        let b = *self.list.get(id.0)?;
        Self::landing_at(b, [b.x, b.y], b.h, w)
    }
    pub fn near(&self, p: Point, z: f64, w: &impl Waters) -> Option<Id> {
        let (mut best, mut distance) = (None, f64::INFINITY);
        for (i, b) in self.list.iter().copied().enumerate() {
            if !b.live || b.kind == Kind::Cruise {
                continue;
            }
            let d = (b.x - p[0]).hypot(b.y - p[1]);
            if d < distance && Self::reachable(b, p, z, [b.x, b.y], b.h, w) {
                best = Some(Id(i));
                distance = d;
            }
        }
        best
    }
    pub fn board(&mut self, id: Id, p: Point, z: f64, w: &impl Waters) -> Result<(), Error> {
        if self.me.is_some() || self.near(p, z, w) != Some(id) {
            return Err(Error::Identity);
        }
        self.me = Some(id);
        Ok(())
    }
    pub fn leave(&mut self) {
        self.me = None;
    }
    fn keep_right(b: Boat, width: f64) -> f64 {
        (width - b.kind.spec().beam / 2. - 4.).clamp(0., 14.)
    }
    fn launch(&mut self, i: usize, player: Point, w: &impl Waters) {
        let mut b = self.list[i];
        for ci in 0..self.courses.len() {
            let near = self.courses[ci].project(&self.data.fairway()[ci], player, None, SPAWN);
            if near.1 > SPAWN {
                continue;
            }
            for _ in 0..4 {
                let s = near.0 + (self.draw() * 2. - 1.) * SPAWN;
                let c = &self.courses[ci];
                let p = c.at(&self.data.fairway()[ci], s);
                let d = (p.x - player[0]).hypot(p.y - player[1]);
                if s < 0.
                    || s > c.length
                    || !(NEAR..=SPAWN).contains(&d)
                    || p.width < NARROW
                    || w.water_at(p.x, p.y) != Some(true)
                {
                    continue;
                }
                if c.cuts
                    .iter()
                    .any(|v| s > v[0] - HOLD - 20. && s < v[1] + HOLD + 20.)
                {
                    continue;
                }
                if self
                    .list
                    .iter()
                    .enumerate()
                    .any(|(j, o)| j != i && o.live && (o.x - p.x).hypot(o.y - p.y) < 80.)
                {
                    continue;
                }
                let dir = if self.draw() < 0.5 { -1. } else { 1. };
                let off = Self::keep_right(b, p.width) * dir;
                b.x = p.x + p.ang.sin() * off;
                b.y = p.y - p.ang.cos() * off;
                b.h = if dir > 0. {
                    p.ang
                } else {
                    p.ang + std::f64::consts::PI
                };
                b.v = b.kind.spec().speed * 0.5;
                b.w = 0.;
                b.course = Some(ci);
                b.along = s;
                b.dir = dir;
                b.about = 0.;
                b.live = true;
                b.z = None;
                self.list[i] = b;
                return;
            }
        }
    }
    fn place(&mut self, i: usize, player: Point, w: &impl Waters) {
        let mut b = self.list[i];
        if b.kind == Kind::Cruise && !self.courses.is_empty() {
            self.launch(i, player, w);
            return;
        }
        for _ in 0..4 {
            let a = self.draw() * std::f64::consts::TAU;
            let d = if b.kind == Kind::Cruise {
                NEAR + self.draw() * (SPAWN - NEAR)
            } else {
                self.draw() * ISLANDS
            };
            let centre = if b.kind == Kind::Cruise {
                player
            } else {
                self.islands.unwrap()
            };
            let mut p = [centre[0] + a.cos() * d, centre[1] + a.sin() * d];
            if b.kind != Kind::Cruise && (p[0] - player[0]).hypot(p[1] - player[1]) > SPAWN {
                continue;
            }
            if !self.wet(b, p, w) {
                continue;
            }
            let mut h = 0.;
            if b.moored {
                let (mut bank, mut angle) = (f64::INFINITY, 0.);
                for k in 0..16 {
                    let a = k as f64 / 16. * std::f64::consts::TAU;
                    let r = self.run(b, p, a, 12., w);
                    if r < bank {
                        bank = r;
                        angle = a;
                    }
                }
                if bank >= 12. {
                    continue;
                }
                let pull = bank - (b.kind.spec().beam / 2. + 0.6);
                p[0] += angle.cos() * pull;
                p[1] += angle.sin() * pull;
                h = angle + std::f64::consts::FRAC_PI_2;
                if !self.fits(b, p, h, w)
                    || Self::landing_at(b, p, h, w).is_none()
                    || self
                        .list
                        .iter()
                        .enumerate()
                        .any(|(j, o)| j != i && o.live && (o.x - p[0]).hypot(o.y - p[1]) < 6.)
                {
                    continue;
                }
                b.x = p[0];
                b.y = p[1];
                b.h = h;
                b.v = 0.;
                b.w = 0.;
                b.live = true;
                b.z = None;
                self.list[i] = b;
                return;
            }
            let mut best = -1.;
            for k in 0..12 {
                let a = k as f64 / 12. * std::f64::consts::TAU;
                let r = self.run(b, p, a, b.kind.spec().look * 2., w)
                    + self.run(b, p, a + std::f64::consts::PI, b.kind.spec().look * 2., w) * 0.5;
                if r > best {
                    best = r;
                    h = a;
                }
            }
            if b.kind == Kind::Cruise
                && self.run(b, p, h + std::f64::consts::FRAC_PI_2, 60., w)
                    + self.run(b, p, h - std::f64::consts::FRAC_PI_2, 60., w)
                    < 70.
            {
                continue;
            }
            if !self.fits(b, p, h, w)
                || self.list.iter().enumerate().any(|(j, o)| {
                    j != i
                        && o.live
                        && (o.x - p[0]).hypot(o.y - p[1])
                            < (o.kind.spec().len + b.kind.spec().len) / 2. + 8.
                })
            {
                continue;
            }
            b.x = p[0];
            b.y = p[1];
            b.h = h;
            b.v = 0.;
            b.w = 0.;
            b.next = 0.;
            b.live = true;
            b.z = None;
            b.wander = self.draw() * 2. - 1.;
            b.side = if self.draw() < 0.5 { -1. } else { 1. };
            self.list[i] = b;
            return;
        }
    }
    fn follow(&self, i: usize, b: &mut Boat, dt: f64, w: &impl Waters) {
        let ci = b.course.unwrap();
        let (c, r) = (&self.courses[ci], &self.data.fairway()[ci]);
        b.along = c.project(r, [b.x, b.y], Some(b.along), f64::INFINITY).0;
        let here = c.at(r, b.along);
        if b.about > 0. {
            let step = b.about.min(0.12 * dt);
            b.about -= step;
            b.h += step;
            b.v = 0.;
            return;
        }
        let look = (here.width * 1.5).clamp(12., 40.);
        let ahead = c.at(r, b.along + b.dir * look);
        if w.water_at(ahead.x, ahead.y).is_none() {
            b.live = false;
            return;
        }
        let left = if b.dir > 0. {
            c.length - b.along
        } else {
            b.along
        };
        let mut want = b.kind.spec().speed;
        if left < 5.
            || (left < 150.
                && here.width >= 22.
                && (left < 30. || c.narrowest(r, b.along, b.along + b.dir * left.min(60.)) < 22.))
        {
            if b.v > 0.25 {
                want = 0.;
            } else {
                b.dir = -b.dir;
                b.about = std::f64::consts::PI;
                return;
            }
        }
        let a = if b.dir > 0. {
            ahead.ang
        } else {
            ahead.ang + std::f64::consts::PI
        };
        let off = Self::keep_right(*b, here.width.min(ahead.width));
        let (tx, ty) = (ahead.x + a.sin() * off, ahead.y - a.cos() * off);
        let dh = (ty - b.y).atan2(tx - b.x) - b.h;
        let dh = dh.sin().atan2(dh.cos());
        if here.width < NARROW {
            want *= 0.7;
        }
        if dh.abs() > 0.5 {
            want *= 0.4;
        }
        for (j, o) in self.list.iter().enumerate() {
            if j == i || !o.live || o.course != b.course {
                continue;
            }
            let gap = (o.along - b.along) * b.dir;
            if gap <= 0. {
                continue;
            }
            if (o.dir == b.dir || o.about > 0.) && gap < 90. {
                want = want.min(b.kind.spec().speed * ((gap - 50.) / 40.).clamp(0., 1.));
            }
        }
        if let Some(cut) = c.cuts.iter().find(|v| {
            if b.dir > 0. {
                b.along <= v[0] && v[0] - b.along < HOLD
            } else {
                b.along >= v[1] && b.along - v[1] < HOLD
            }
        }) {
            for (j, o) in self.list.iter().enumerate() {
                if j == i || !o.live || o.course != b.course || o.dir == b.dir {
                    continue;
                }
                let inside = o.along > cut[0] && o.along < cut[1];
                let claims = b.dir < 0. && o.along <= cut[0] && cut[0] - o.along < CLAIM;
                if inside || claims {
                    want = 0.;
                }
            }
        }
        b.w = (dh * 0.8).clamp(-b.kind.spec().turn * 2., b.kind.spec().turn * 2.);
        b.v += (want - b.v).clamp(-0.5 * dt, 0.3 * dt);
        b.h += b.w * dt;
        b.x += b.h.cos() * b.v * dt;
        b.y += b.h.sin() * b.v * dt;
    }
    fn steer(&mut self, b: &mut Boat, dt: f64, w: &impl Waters) {
        if b.moored {
            return;
        }
        let spec = b.kind.spec();
        let look = spec.look + spec.len / 2.;
        b.next -= dt;
        if b.next <= 0. {
            b.next = 0.3;
            let ahead = self.run(*b, [b.x, b.y], b.h, look, w);
            let left = self.run(*b, [b.x, b.y], b.h + 0.45, look, w);
            let right = self.run(*b, [b.x, b.y], b.h - 0.45, look, w);
            b.wander = (b.wander + (self.draw() - 0.5) * 0.3).clamp(-1., 1.);
            b.turn = if ahead >= look && left >= look * 0.8 && right >= look * 0.8 {
                b.wander * if b.kind == Kind::Cruise { 0.1 } else { 0.6 }
            } else if (left - right).abs() > spec.len * 0.05 {
                if left > right { 1. } else { -1. }
            } else {
                b.side
            };
            if ahead < look * 0.5 {
                b.side = if left >= right { 1. } else { -1. };
            }
            b.ahead = ahead / look;
        }
        b.w += (b.turn * spec.turn - b.w) * (dt * 1.5).min(1.);
        let want = spec.speed * b.ahead.clamp(0.15, 1.);
        b.v += (want - b.v).clamp(-0.5 * dt, 0.3 * dt);
        let h = b.h + b.w * dt;
        let p = [b.x + h.cos() * b.v * dt, b.y + h.sin() * b.v * dt];
        if self.fits(*b, p, h, w) {
            b.x = p[0];
            b.y = p[1];
            b.h = h;
        } else if self.fits(*b, [b.x, b.y], h, w) {
            b.h = h;
            b.v *= 0.5;
        } else {
            b.v = 0.;
        }
    }
    fn pedal(&self, b: &mut Boat, dt: f64, ctl: Controls, w: &impl Waters) {
        b.moored = false;
        let want = ctl.move_by * if ctl.move_by > 0. { 1.8 } else { 0.9 };
        b.v += (want - b.v).clamp(-1.2 * dt, 0.8 * dt);
        b.w += (ctl.turn * 0.7 - b.w) * (dt * 3.).min(1.);
        let h = b.h + b.w * dt;
        let p = [b.x + h.cos() * b.v * dt, b.y + h.sin() * b.v * dt];
        if self.fits(*b, p, h, w) {
            b.x = p[0];
            b.y = p[1];
            b.h = h;
        } else if self.fits(*b, [b.x, b.y], h, w) {
            b.h = h;
            b.v = 0.;
        } else {
            b.v = 0.;
        }
    }
    pub fn update(
        &mut self,
        dt: f64,
        player: Point,
        controls: Option<Controls>,
        w: &impl Waters,
    ) -> Result<(), Error> {
        if !dt.is_finite()
            || dt < 0.
            || !player.into_iter().all(f64::is_finite)
            || controls.is_some_and(|c| {
                ![c.move_by, c.turn]
                    .into_iter()
                    .all(|v| v.is_finite() && (-1. ..=1.).contains(&v))
            })
        {
            return Err(Error::Invalid);
        }
        for i in 0..self.list.len() {
            let mut b = self.list[i];
            if self.me == Some(Id(i)) {
                if let Some(ctl) = controls {
                    self.pedal(&mut b, dt, ctl, w);
                }
                self.list[i] = b;
                continue;
            }
            if b.live && (b.x - player[0]).hypot(b.y - player[1]) > FAR {
                b.live = false;
            }
            if b.live {
                if b.course.is_some() {
                    self.follow(i, &mut b, dt, w);
                } else {
                    self.steer(&mut b, dt, w);
                }
            }
            self.list[i] = b;
        }
        for j in 0..self.list.len() {
            let i = (self.place_next + j) % self.list.len();
            if self.list[i].live || self.me == Some(Id(i)) {
                continue;
            }
            self.place_next = (i + 1) % self.list.len();
            self.place(i, player, w);
            break;
        }
        for i in 0..self.list.len() {
            if !self.list[i].live {
                continue;
            }
            for j in i + 1..self.list.len() {
                let (mut a, mut b) = (self.list[i], self.list[j]);
                if !b.live || (a.course.is_some() && b.course.is_some()) {
                    continue;
                }
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let distance = dx.hypot(dy);
                let d = if distance == 0. { 1. } else { distance };
                let r = a.kind.spec().len * if a.kind == Kind::Cruise { 0.4 } else { 0.5 }
                    + b.kind.spec().len * if b.kind == Kind::Cruise { 0.4 } else { 0.5 };
                if d >= r {
                    continue;
                }
                let push = (r - d).min(1.) * dt * 2.;
                let (ma, mb) = (a.kind.spec().len, b.kind.spec().len);
                let wa = if a.moored {
                    0.
                } else if b.moored {
                    1.
                } else {
                    mb / (ma + mb)
                };
                let wb = if b.moored {
                    0.
                } else if a.moored {
                    1.
                } else {
                    ma / (ma + mb)
                };
                let ap = [a.x - dx / d * push * wa, a.y - dy / d * push * wa];
                let bp = [b.x + dx / d * push * wb, b.y + dy / d * push * wb];
                if a.course.is_none() && self.fits(a, ap, a.h, w) {
                    a.x = ap[0];
                    a.y = ap[1];
                }
                if b.course.is_none() && self.fits(b, bp, b.h, w) {
                    b.x = bp[0];
                    b.y = bp[1];
                }
                self.list[i] = a;
                self.list[j] = b;
            }
        }
        for b in &mut self.list {
            if !b.live {
                continue;
            }
            b.phase += dt;
            let level = Self::water_height(*b, [b.x, b.y], b.h, w);
            b.z = if !level.is_finite() {
                None
            } else {
                Some(match b.z {
                    Some(old) if dt > 0. => old + (level - old).clamp(-0.3 * dt, 0.3 * dt),
                    _ => level,
                })
            };
        }
        Ok(())
    }
}
