//! The life of the metro without the game around it: trains on their timetable, the
//! ride from platform to platform, lifts, and the people who travel along.
use crate::bake::Light;
use crate::draw::{Member, PEOPLE, Person, Thing};
use crate::layout::*;
use crate::mesh::{self, Mesh};
use crate::route::{Field, Nav};
use crate::text::Atlas;
use crate::things::{self, BODY as CAR_HALF, CAR, CARS, DOOR, SIDE, TRAIN, Type};
use crate::{bake, desc};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Everything about one station that takes time to prepare.
pub struct Place {
    pub s: Station,
    pub mesh: Mesh,
    pub light: Light,
    nav: Nav,
    /// Ways to each hall's two tracks, `[right, left]`, and to each exit.
    tracks: Vec<[Field; 2]>,
    exits: Vec<Field>,
}
impl Place {
    /// `ground` gives the pavement's height at an exit where the city has it.
    pub fn load(d: &desc::Desc, atlas: &Atlas, ground: &dyn Fn(&desc::Node) -> Option<f32>) -> Self {
        let s = Station::on_ground(d, ground);
        let built = mesh::build(&s, atlas);
        let nav = Nav::new(&s);
        let tracks = (0..s.halls.len()).map(|h| [nav.track(&s, h, -1, false), nav.track(&s, h, 1, false)]).collect();
        let exits = (0..s.exits.len()).map(|e| nav.exit(&s, e, false)).collect();
        Self { mesh: built.mesh, light: built.light, s, nav, tracks, exits }
    }
}
/// A line as the timetable knows it.
#[derive(Clone, Debug)]
pub struct Line {
    pub letter: String,
    /// Name and seconds from the first stop.
    pub stops: Vec<(String, f64)>,
    pub per_hour: f64,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Way {
    pub line: usize,
    pub forward: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Heard from the tunnel before anything is seen.
    Coming(usize),
    Arrived { name: String },
    DoorsOpen,
    Closing,
    DoorsShut,
    Next { name: String, change: bool, last: bool },
    Lift,
    LiftDoor,
    Station(String),
}
/// Where a train is along its stop: metres past it (negative: still coming).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Away(f32),
    Coming(f32),
    Standing(f32),
    Leaving(f32),
}
const CRUISE: f32 = 15.;
const BRAKE: f32 = 1.05;
const START: f32 = 0.95;
const DWELL: f32 = 24.;
const REACH: f32 = 300.;
/// Metres and speed `t` seconds from standing still.
fn run(t: f32, a: f32) -> (f32, f32) {
    let bend = CRUISE / a;
    if t < bend { (0.5 * a * t * t, a * t) } else { (0.5 * a * bend * bend + CRUISE * (t - bend), CRUISE) }
}
fn time_for(d: f32, a: f32) -> f32 {
    let bend = CRUISE / a;
    let near = 0.5 * a * bend * bend;
    if d < near { (2. * d / a).sqrt() } else { bend + (d - near) / CRUISE }
}
#[derive(Clone, Debug)]
pub struct Train {
    pub hall: usize,
    pub side: i8,
    pub way: Option<Way>,
    /// Seconds in its round, from the moment it comes into earshot.
    at: f64,
    pub phase: Phase,
    pub speed: f32,
    pub doors: f32,
    told: u8,
    shut: bool,
    guests: bool,
    pub id: u32,
}
impl Train {
    fn offset(&self) -> Option<f32> {
        match self.phase {
            Phase::Away(_) => None,
            Phase::Coming(d) => Some(-d),
            Phase::Standing(_) => Some(0.),
            Phase::Leaving(d) => Some(d),
        }
    }
}
/// A train's own frame: +x where it goes, +y to its left, height from the platform.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub at: Vec3,
    pub dir: Vec2,
}
impl Frame {
    pub fn out(&self, l: Vec3) -> Vec3 {
        self.at + (self.dir * l.x + self.dir.perp() * l.y).extend(l.z)
    }
    pub fn own(&self, p: Vec3) -> Vec3 {
        let d = p - self.at;
        vec3(d.truncate().dot(self.dir), d.truncate().dot(self.dir.perp()), d.z)
    }
    fn model(&self, x: f32) -> Mat4 {
        Mat4::from_translation(self.out(vec3(x, 0., 0.))) * Mat4::from_rotation_z(self.dir.y.atan2(self.dir.x))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ride {
    pub way: Way,
    pub from: usize,
    pub to: usize,
    /// Seconds ridden, of how many.
    pub t: f32,
    pub total: f32,
    /// Metres through the tunnel, for what passes the windows.
    #[serde(skip)]
    pub gone: f32,
}
#[derive(Clone, Copy, Debug, Default)]
struct Cabin {
    z: f32,
    to: usize,
    wait: f32,
    doors: [f32; 2],
    inside: f32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Aim {
    Track(usize, i8),
    Exit(usize),
}
/// Somebody as a picture needs them.
#[derive(Clone, Copy)]
pub struct Body {
    pub seed: u32,
    /// One of the street's people, counted round.
    pub member: usize,
    pub p: Vec3,
    pub yaw: f32,
    pub stride: f32,
    pub moving: f32,
    pub speed: f32,
    pub time: f32,
    pub light: Vec4,
}
#[derive(Clone, Debug)]
struct Guest {
    p: Vec3,
    path: Vec<Vec3>,
    next: usize,
    aim: Aim,
    yaw: f32,
    member: usize,
    speed: f32,
    stride: f32,
    moving: f32,
    aside: f32,
    /// At the platform: where to stand, and since when.
    stand: Option<(Vec3, f32)>,
    boarding: Option<Vec3>,
    seed: u32,
    gone: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Model {
    Car { kind: Type, cab: i8, way: Way },
    Cabin(bool),
    LiftDoor,
    Tube,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saved {
    pub station: String,
    pub p: [f32; 3],
    pub yaw: f32,
    #[serde(default)]
    pub ride: Option<Ride>,
    /// Place in the train while riding.
    #[serde(default)]
    pub seat: [f32; 2],
}
type Loader = std::thread::JoinHandle<Place>;
pub struct World {
    pub place: Arc<Place>,
    pub lines: Vec<Line>,
    pub trains: Vec<Train>,
    pub ride: Option<Ride>,
    pub p: Vec3,
    pub yaw: f32,
    pub walked: f32,
    /// Index into `trains` of the one under the player's feet.
    pub aboard: Option<usize>,
    pub events: Vec<Event>,
    pub time: f64,
    cabins: Vec<Cabin>,
    guests: Vec<Guest>,
    next: Option<Loader>,
    ready: Option<Arc<Place>>,
    atlas: Arc<Atlas>,
    random: u32,
    spawn: f32,
    pub carried: Vec2,
}
fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x45d9f3b);
    x ^= x >> 16;
    x = x.wrapping_mul(0x45d9f3b);
    x ^ (x >> 16)
}
fn part(x: u32) -> f32 {
    (hash(x) & 0xffff) as f32 / 65536.
}
impl World {
    pub fn new(place: Arc<Place>, lines: Vec<Line>, atlas: Arc<Atlas>, time: f64) -> Self {
        let mut w = Self {
            p: place.s.places[0], yaw: 0., walked: 0., aboard: None, events: vec![], time, cabins: vec![], guests: vec![], next: None, ready: None,
            random: time as u32 ^ 0x5bd1, spawn: 0., trains: vec![], ride: None, place, lines, atlas, carried: Vec2::ZERO,
        };
        w.settle();
        w.populate();
        w
    }
    fn roll(&mut self) -> f32 {
        self.random = self.random.wrapping_add(0x9e3779b9);
        part(self.random)
    }
    /// Trains, lifts and nobody else yet, for the current station.
    fn settle(&mut self) {
        let s = &self.place.s;
        self.trains.clear();
        for (h, hall) in s.halls.iter().enumerate() {
            for side in [-1i8, 1] {
                let t = &hall.desc.tracks[hall.track(side)];
                let way = self.lines.iter().position(|l| l.letter == hall.desc.line).map(|line| Way { line, forward: t.forward });
                let id = hash((h as u32) << 3 ^ (side as u32) ^ (s.desc.origin[0] as i32 as u32));
                self.trains.push(Train { hall: h, side, way, at: 0., phase: Phase::Away(0.), speed: 0., doors: 0., told: 0, shut: true, guests: false, id });
            }
        }
        for i in 0..self.trains.len() {
            let round = self.round(i);
            if round.is_finite() {
                let own = (self.trains[i].id & 0xffff) as f64 / 65536. * round;
                self.trains[i].at = (self.time + own).rem_euclid(round);
                // The first one is not already closing its doors.
                self.tick_train(i, 0.);
                self.trains[i].told = 0xff;
            }
        }
        self.cabins = self.place.s.lifts.iter().map(|l| Cabin { z: l.z[0], ..Default::default() }).collect();
        self.guests.clear();
    }
    /// Seconds from one train to the next.
    fn round(&self, i: usize) -> f64 {
        let Some(w) = self.trains[i].way else { return f64::INFINITY };
        let rate = self.lines[w.line].per_hour;
        // A train passes through its whole stop before another one comes.
        if rate > 0.05 { (3600. / rate).max((time_for(REACH, BRAKE) + DWELL + time_for(REACH, START)) as f64 + 8.) } else { f64::INFINITY }
    }
    pub fn frame(&self, i: usize) -> Option<Frame> {
        let t = &self.trains[i];
        let h = &self.place.s.halls[t.hall];
        let ahead = h.desc.tracks[h.track(t.side)].ahead as f32;
        let u = t.offset()? * ahead;
        Some(Frame { at: h.point(u, t.side as f32 * h.gap * 0.5, h.floor(t.side)), dir: h.dir * ahead })
    }
    /// Which side of a train the platform is on: +1 its left.
    fn platform(&self, i: usize) -> f32 {
        let t = &self.trains[i];
        let h = &self.place.s.halls[t.hall];
        let ahead = h.desc.tracks[h.track(t.side)].ahead as f32;
        -h.out(t.side) * ahead
    }
    /// Seconds until the doors of the next train open, for the boards.
    pub fn due(&self, i: usize) -> Option<f64> {
        let round = self.round(i);
        if !round.is_finite() {
            return None;
        }
        let stop = time_for(REACH, BRAKE) as f64;
        let t = self.trains[i].at;
        Some(if t < stop { stop - t } else if t < stop + DWELL as f64 { 0. } else { round - t + stop })
    }
    fn stops(&self, w: Way) -> &[(String, f64)] {
        &self.lines[w.line].stops
    }
    fn here(&self, w: Way) -> Option<usize> {
        self.stops(w).iter().position(|s| s.0 == self.place.s.desc.name)
    }
    fn after(&self, w: Way, from: usize) -> Option<usize> {
        if w.forward { (from + 1 < self.stops(w).len()).then_some(from + 1) } else { from.checked_sub(1) }
    }
    pub fn towards(&self, w: Way) -> &str {
        let s = self.stops(w);
        if w.forward { &s[s.len() - 1].0 } else { &s[0].0 }
    }
    fn tick_train(&mut self, i: usize, dt: f32) {
        let round = self.round(i);
        let own = self.aboard == Some(i);
        if !round.is_finite() && !own {
            self.trains[i].phase = Phase::Away(f32::INFINITY);
            return;
        }
        let (come, go) = (time_for(REACH, BRAKE), time_for(REACH, START));
        // Someone in the doorway keeps the doors open; a train at its last stop waits
        // until nobody is left in it.
        let last = own && self.trains[i].way.is_some_and(|w| self.here(w).is_none_or(|h| self.after(w, h).is_none()));
        let door = {
            let near = self.frame(i).is_some_and(|f| {
                let l = f.own(self.p);
                l.z.abs() < 0.6 && l.x.abs() < TRAIN * 0.5 && (l.y.abs() - SIDE).abs() < 0.32
            });
            self.trains[i].doors > 0.3 && near
        };
        let left = come + DWELL - self.trains[i].at as f32;
        let hold = (door && left < 3.) || (last && left < 9.);
        let t = &mut self.trains[i];
        if !hold {
            t.at += dt as f64;
        }
        if t.at >= round && !own {
            t.at = t.at.rem_euclid(round);
            (t.told, t.guests, t.id) = (0, false, hash(t.id));
        }
        let at = t.at as f32;
        (t.phase, t.speed) = if at < come {
            let (d, v) = run(come - at, BRAKE);
            (Phase::Coming(d), v)
        } else if at < come + DWELL {
            (Phase::Standing(come + DWELL - at), 0.)
        } else if at < come + DWELL + go {
            let (d, v) = run(at - come - DWELL, START);
            (Phase::Leaving(d), v)
        } else {
            (Phase::Away((round - at as f64) as f32), 0.)
        };
        let open = matches!(t.phase, Phase::Standing(left) if (3.2..DWELL - 1.).contains(&left)) || (hold && t.doors > 0.);
        t.doors = (t.doors + if open { dt / 1.3 } else { -dt / 1.5 }).clamp(0., 1.);
        let near = self.p.distance(self.place.s.halls[t.hall].at.extend(self.place.s.halls[t.hall].z[0])) < 130.;
        let mut say = |bit: u8, e: Event| {
            if t.told & bit == 0 {
                t.told |= bit;
                if near { self.events.push(e) }
            }
        };
        match t.phase {
            Phase::Coming(d) if d < 230. => say(1, Event::Coming(i)),
            Phase::Standing(left) => {
                if left < DWELL - 1. { say(2, Event::DoorsOpen) }
                if left < 7.4 { say(4, Event::Closing) }
                if left < 3.1 && t.doors < 0.6 { say(8, Event::DoorsShut) }
            }
            _ => {}
        }
        t.shut = t.doors < 0.55;
    }
    /// What one can walk on and into that is not part of the building.
    fn moving(&self) -> (Vec<Walk>, Vec<Barrier>) {
        let (mut floors, mut fences) = (vec![], vec![]);
        for i in 0..self.trains.len() {
            let Some(f) = self.frame(i) else { continue };
            let d = f.own(self.p);
            if d.x.abs() > TRAIN * 0.5 + 3. || d.y.abs() > 5. || d.z.abs() > 3. {
                continue;
            }
            self.shell(f, i, d, &mut floors, &mut fences);
        }
        for (l, c) in self.place.s.lifts.iter().zip(&self.cabins) {
            if l.at.distance(self.p.truncate()) > 5. {
                continue;
            }
            let u = l.face[0];
            let at = l.at.extend(c.z);
            floors.push(Walk::strip(at - (u * 0.92).extend(0.), at + (u * 0.92).extend(0.), 0.92));
            for k in 0..2 {
                let f = l.door(k);
                let mid = l.at + f * 1.08;
                let t = f.perp() * 0.64;
                let here = (c.z - l.z[k]).abs() < 0.03;
                if here && c.doors[k] > 0.6 {
                    let o = l.at.extend(l.z[k]);
                    floors.push(Walk::strip(o + (f * 0.6).extend(0.), o + (f * 1.75).extend(0.), 0.62));
                } else {
                    fences.push(Barrier { a: (mid - t).extend(l.z[k]), b: (mid + t).extend(l.z[k]) });
                }
            }
            // The cabin's own walls, but for the side whose doors stand open.
            for f in [u, u.perp(), -u, -u.perp()] {
                let open = (0..2).any(|k| (c.z - l.z[k]).abs() < 0.03 && c.doors[k] > 0.6 && l.door(k).dot(f) > 0.7);
                if !open {
                    let (mid, t) = (l.at + f * 1.08, f.perp() * 1.02);
                    fences.push(Barrier { a: (mid - t).extend(c.z), b: (mid + t).extend(c.z) });
                }
            }
        }
        (floors, fences)
    }
    fn shell(&self, f: Frame, i: usize, d: Vec3, floors: &mut Vec<Walk>, fences: &mut Vec<Barrier>) {
        let Some(way) = self.trains[i].way else { return };
        let kind = Type::of(&self.lines[way.line].letter);
        let doors = kind.doors();
        let open = self.trains[i].doors > 0.62;
        let side = self.platform(i);
        let mut wall = |a: Vec2, b: Vec2| fences.push(Barrier { a: f.out(a.extend(0.)), b: f.out(b.extend(0.)) });
        for c in 0..CARS {
            let x = (c as f32 - (CARS - 1) as f32 * 0.5) * CAR;
            if (x - d.x).abs() > CAR {
                continue;
            }
            floors.push(Walk::strip(f.out(vec3(x - CAR_HALF, 0., 0.)), f.out(vec3(x + CAR_HALF, 0., 0.)), SIDE + 0.02));
            // The driver's cabs take the ends of the train.
            let hi = x + if c == CARS - 1 { CAR_HALF - 1.75 } else { CAR_HALF - 0.05 };
            let lo = x - if c == 0 { CAR_HALF - 1.75 } else { CAR_HALF - 0.05 };
            wall(vec2(hi, -SIDE), vec2(hi, SIDE));
            wall(vec2(lo, -SIDE), vec2(lo, SIDE));
            for s in [-1f32, 1.] {
                let y = s * (SIDE - 0.04);
                let mut from = lo;
                for &k in doors {
                    let (a, b) = (x + k - DOOR, x + k + DOOR);
                    wall(vec2(from, y), vec2(a, y));
                    if open && s == side {
                        floors.push(Walk::strip(f.out(vec3(x + k, y - s * 0.3, 0.)), f.out(vec3(x + k, s * (EDGE + 0.5), 0.)), DOOR));
                        for e in [a, b] {
                            wall(vec2(e, y), vec2(e, s * (SIDE + 0.06)));
                        }
                    } else {
                        wall(vec2(a, y), vec2(b, y));
                    }
                    from = b;
                }
                wall(vec2(from, y), vec2(hi, y));
                for [a, b, near, far] in things::furniture(kind) {
                    let (a, b) = (x + a, x + b);
                    if b > hi || a < lo {
                        continue;
                    }
                    let (near, far) = (s * near, s * far);
                    wall(vec2(a, near), vec2(b, near));
                    wall(vec2(a, near), vec2(a, far));
                    wall(vec2(b, near), vec2(b, far));
                }
            }
        }
    }
    fn train_under(&self, p: Vec3) -> Option<usize> {
        (0..self.trains.len()).find(|&i| self.frame(i).is_some_and(|f| {
            let l = f.own(p);
            l.x.abs() < TRAIN * 0.5 && l.y.abs() < SIDE - 0.05 && l.z.abs() < 0.5
        }))
    }
    /// One step of everything. `motion` is the player's own speed over the ground.
    /// Returns how many seconds the timetable's clock runs ahead of real time.
    pub fn tick(&mut self, dt: f32, motion: Vec2) -> f64 {
        let dt = dt.clamp(0., 0.1);
        self.time += dt as f64;
        if self.ride.is_some() {
            return self.tick_ride(dt, motion);
        }
        let before = self.aboard.and_then(|i| self.frame(i));
        for i in 0..self.trains.len() {
            self.tick_train(i, dt);
        }
        // Whoever stands in a train goes along with it.
        if let (Some(i), Some(f)) = (self.aboard, before)
            && let Some(g) = self.frame(i)
        {
            self.p = g.out(f.own(self.p));
        }
        self.tick_lifts(dt);
        let old = self.p;
        self.carried = if self.aboard.is_some() { Vec2::ZERO } else { self.place.s.carry(self.p) };
        let (floors, fences) = self.moving();
        let d = (motion + self.carried) * dt;
        let place = self.place.clone();
        if d.length_squared() > 1e-10 {
            place.s.walk(&mut self.p, d, &floors, &fences);
        }
        self.walked += (self.p - old).truncate().length() - if motion == Vec2::ZERO { (self.p - old).truncate().length() } else { 0. };
        let under = self.train_under(self.p);
        if under != self.aboard {
            self.aboard = under;
            if let Some(i) = under {
                self.prepare(i);
            }
        }
        self.tick_guests(dt);
        // Once the whole train is in the tunnel the station can go.
        if let Some(i) = self.aboard
            && let Phase::Leaving(d) = self.trains[i].phase
            && d > self.place.s.halls[self.trains[i].hall].length * 0.5 + TRAIN * 0.5 + 24.
            && let Some(way) = self.trains[i].way
            && let Some(from) = self.here(way)
            && let Some(to) = self.after(way, from)
        {
            let f = self.frame(i).expect("a moving train");
            self.p = f.own(self.p);
            self.yaw -= f.dir.y.atan2(f.dir.x);
            let booked = self.booked(way, from, to);
            let total = (booked as f32 * 0.5).clamp(24., 70.);
            self.ride = Some(Ride { way, from, to, t: 0., total, gone: 0. });
            self.guests.clear();
            self.trains.clear();
            let name = self.stops(way)[to].0.clone();
            let change = desc::by_name(&name).is_some_and(|d| d.halls.iter().any(|h| h.line != self.lines[way.line].letter));
            self.events.push(Event::Next { name, change, last: self.after(way, to).is_none() });
        }
        0.
    }
    fn booked(&self, w: Way, a: usize, b: usize) -> f64 {
        (self.stops(w)[b].1 - self.stops(w)[a].1).abs()
    }
    /// Begins to load the station after this one.
    fn prepare(&mut self, i: usize) {
        let Some(w) = self.trains[i].way else { return };
        let Some(to) = self.here(w).and_then(|h| self.after(w, h)) else { return };
        self.fetch(w, to);
    }
    fn fetch(&mut self, w: Way, to: usize) {
        let name = self.stops(w)[to].0.clone();
        if self.ready.as_ref().is_some_and(|p| p.s.desc.name == name) {
            return;
        }
        let atlas = self.atlas.clone();
        self.ready = None;
        if let Some(d) = desc::by_name(&name) {
            self.next = Some(std::thread::spawn(move || Place::load(d, &atlas, &|_| None)));
        }
    }
    /// The station ahead, ready for the graphics card before it is needed.
    pub fn ahead(&mut self) -> Option<&Arc<Place>> {
        if self.next.as_ref().is_some_and(|h| h.is_finished()) {
            match self.next.take().expect("a loader").join() {
                Ok(p) => self.ready = Some(Arc::new(p)),
                Err(_) => self.ready = None,
            }
        }
        self.ready.as_ref()
    }
    /// The train's frame during a ride: the world stands still around the car.
    pub fn riding() -> Frame {
        Frame { at: Vec3::ZERO, dir: Vec2::X }
    }
    fn tick_ride(&mut self, dt: f32, motion: Vec2) -> f64 {
        let ride = self.ride.clone().expect("a ride");
        let old = self.p;
        let kind = Type::of(&self.lines[ride.way.line].letter);
        walk_car(&mut self.p, motion * dt, kind);
        if motion != Vec2::ZERO { self.walked += (self.p - old).truncate().length() }
        self.ahead();
        let arrived = ride.t + dt >= ride.total;
        let there = self.ready.as_ref().is_some_and(|p| p.s.desc.name == self.stops(ride.way)[ride.to].0);
        if !there && self.next.is_none() {
            self.fetch(ride.way, ride.to);
        }
        let r = self.ride.as_mut().expect("a ride");
        r.gone += CRUISE * dt;
        // A slow computer rides a little longer; it never looks into nothing.
        let step = if arrived && !there { 0. } else { dt };
        r.t += step;
        if arrived && there {
            self.arrive();
        }
        let booked = self.booked(ride.way, ride.from, ride.to);
        // The approach and the departure run in real time; the rest makes up for them.
        let real = ride.total + time_for(REACH, BRAKE) + time_for(TRAIN + 24., START);
        step as f64 * (booked - real as f64).max(0.) / ride.total as f64
    }
    /// Cuts the rest of a ride short. Returns the seconds the timetable still counts.
    pub fn skip(&mut self) -> f64 {
        let Some(r) = self.ride.as_mut() else { return 0. };
        let (left, total) = ((r.total - r.t).max(0.), r.total);
        r.t = r.total;
        let r = r.clone();
        let real = total + time_for(REACH, BRAKE) + time_for(TRAIN + 24., START);
        let extra = (self.booked(r.way, r.from, r.to) - real as f64).max(0.);
        left as f64 * (1. + extra / total as f64)
    }
    fn arrive(&mut self) {
        let ride = self.ride.take().expect("a ride");
        self.place = self.ready.take().expect("a station");
        self.settle();
        let i = self.trains.iter().position(|t| t.way == Some(ride.way)).unwrap_or(0);
        self.trains[i].at = 0.;
        (self.trains[i].told, self.trains[i].id) = (1, hash(ride.to as u32 ^ 77));
        self.aboard = Some(i);
        self.tick_train(i, 0.);
        let f = self.frame(i).expect("a coming train");
        self.p = f.out(self.p);
        self.yaw += f.dir.y.atan2(f.dir.x);
        self.populate();
        self.events.push(Event::Station(self.place.s.desc.name.clone()));
        self.events.push(Event::Arrived { name: self.place.s.desc.name.clone() });
        if self.after(ride.way, ride.to).is_some() {
            self.prepare(i);
        }
    }
    fn tick_lifts(&mut self, dt: f32) {
        for (k, l) in self.place.s.lifts.iter().enumerate() {
            let c = &mut self.cabins[k];
            let q = self.p.truncate() - l.at;
            let inside = q.length() < 1.0 && (self.p.z - c.z).abs() < 0.4;
            let before = c.z;
            // Someone in front of a door calls the cabin.
            for e in 0..2 {
                let ahead = q.dot(l.door(e));
                if (self.p.z - l.z[e]).abs() < 0.5 && (1.0..2.3).contains(&ahead) && q.dot(l.door(e).perp()).abs() < 0.9 && c.to != e && !inside {
                    c.to = e;
                    self.events.push(Event::Lift);
                }
            }
            c.inside = if inside { c.inside + dt } else { 0. };
            let at = (c.z - l.z[c.to]).abs() < 0.005;
            if inside && at && c.inside > 1.8 && c.wait > 1.5 {
                c.to = 1 - c.to;
                c.inside = -1e6;
                c.wait = 0.;
            }
            let doorway = (0.7..1.5).contains(&q.dot(l.door(c.to))) && q.dot(l.door(c.to).perp()).abs() < 0.8 && (self.p.z - l.z[c.to]).abs() < 0.4;
            for e in 0..2 {
                let open = (c.z - l.z[e]).abs() < 0.005 && c.to == e && (c.wait < 7. || doorway || inside);
                let was = c.doors[e];
                c.doors[e] = (c.doors[e] + if open { dt / 1.2 } else { -dt / 1.2 }).clamp(0., 1.);
                if was == 0. && c.doors[e] > 0. { self.events.push(Event::LiftDoor) }
            }
            if (c.z - l.z[c.to]).abs() >= 0.005 {
                if c.doors == [0.; 2] {
                    let left = l.z[c.to] - c.z;
                    let gone = (c.z - l.z[1 - c.to]).abs();
                    let v = (0.25 + gone.min(left.abs()) * 0.9).min(1.6);
                    c.z += left.clamp(-v * dt, v * dt);
                }
                c.wait = 0.;
            } else {
                c.z = l.z[c.to];
                c.wait += dt;
            }
            if inside {
                self.p.z += c.z - before;
            }
        }
    }
    /// How busy it is, 0 to 1.
    fn bustle(&self) -> f32 {
        let rate = self.trains.iter().filter_map(|t| t.way).map(|w| self.lines[w.line].per_hour).fold(0., f64::max);
        (rate as f32 / 28.).clamp(0., 1.)
    }
    fn walk_to(&mut self, from: Vec3, aim: Aim) -> Option<Guest> {
        let place = self.place.clone();
        let f = match aim {
            Aim::Track(h, s) => &place.tracks[h][(s > 0) as usize],
            Aim::Exit(e) => &place.exits[e],
        };
        let path = place.nav.path(&place.s, f, from)?;
        let seed = hash(self.random.wrapping_add(self.guests.len() as u32));
        self.roll();
        Some(Guest {
            p: from, path, next: 1, aim, yaw: 0., member: (seed >> 8) as usize, speed: 1.15 + 0.45 * part(seed), stride: part(seed ^ 1), moving: 1.,
            aside: (part(seed ^ 2) - 0.5) * 0.9, stand: None, boarding: None, seed, gone: false,
        })
    }
    fn some_track(&mut self) -> Aim {
        let i = ((self.roll() * self.trains.len() as f32) as usize).min(self.trains.len() - 1);
        Aim::Track(self.trains[i].hall, self.trains[i].side)
    }
    fn some_exit(&mut self) -> Option<Aim> {
        let n = self.place.s.exits.len();
        (n > 0).then(|| Aim::Exit(((self.roll() * n as f32) as usize).min(n - 1)))
    }
    /// People who were here before the player came.
    fn populate(&mut self) {
        let want = (self.bustle() * 46.) as usize;
        for k in 0..want * 2 {
            if self.guests.len() >= want || self.trains.is_empty() {
                break;
            }
            let (Some(Aim::Exit(e)), to) = (self.some_exit(), self.some_track()) else { break };
            let from = self.place.s.doorway(e);
            let from = from[k % from.len()];
            let Some(mut g) = self.walk_to(from, to) else { continue };
            let i = ((self.roll() * 1.8 * g.path.len() as f32) as usize).min(g.path.len() - 1);
            g.p = g.path[i];
            g.next = i + 1;
            self.guests.push(g);
        }
    }
    fn tick_guests(&mut self, dt: f32) {
        let bustle = self.bustle();
        self.spawn -= dt;
        if self.spawn < 0. && self.guests.len() < 70 && bustle > 0. {
            self.spawn = (0.8 + 2.4 * self.roll()) / bustle.max(0.08);
            if let (Some(Aim::Exit(e)), to) = (self.some_exit(), self.some_track()) {
                let from = self.place.s.doorway(e);
                let from = from[self.random as usize % from.len()];
                // Nobody appears before the player's eyes.
                if from.distance(self.p) > 14. && let Some(g) = self.walk_to(from, to) {
                    self.guests.push(g);
                }
            }
        }
        // Those who get off.
        for i in 0..self.trains.len() {
            if self.trains[i].guests || self.trains[i].doors < 0.8 {
                continue;
            }
            self.trains[i].guests = true;
            let (Some(f), side, Some(way)) = (self.frame(i), self.platform(i), self.trains[i].way) else { continue };
            let doors = Type::of(&self.lines[way.line].letter).doors();
            let n = (3. + 14. * bustle * self.roll()) as usize;
            for k in 0..n {
                if self.guests.len() + 24 > PEOPLE {
                    break;
                }
                let car = ((self.roll() * CARS as f32) as usize).min(CARS - 1);
                let door = doors[((self.roll() * doors.len() as f32) as usize).min(doors.len() - 1)];
                let x = (car as f32 - (CARS - 1) as f32 * 0.5) * CAR + door;
                let stands = f.out(vec3(x, side * (EDGE + 0.9), 0.));
                let Some(to) = self.some_exit() else { break };
                if let Some(mut g) = self.walk_to(stands, to) {
                    g.p = f.out(vec3(x + (part(k as u32 ^ self.random) - 0.5) * 0.7, side * (0.5 - 0.55 * (k / 6) as f32), 0.));
                    g.path.insert(0, f.out(vec3(x, side * SIDE, 0.)));
                    g.next = 0;
                    self.guests.push(g);
                }
            }
        }
        let standing: Vec<Option<(Frame, f32, f32, &[f32])>> = (0..self.trains.len()).map(|i| {
            let t = &self.trains[i];
            let Phase::Standing(left) = t.phase else { return None };
            let way = t.way?;
            (t.doors > 0.8).then(|| (self.frame(i).unwrap(), self.platform(i), left, Type::of(&self.lines[way.line].letter).doors()))
        }).collect();
        let place = self.place.clone();
        let s = &place.s;
        let spots: Vec<Vec3> = self.guests.iter().map(|g| g.p).collect();
        let player = self.p;
        for (k, g) in self.guests.iter_mut().enumerate() {
            let mut goal = None;
            if let Some(q) = g.boarding {
                goal = Some(q);
                if g.p.truncate().distance(q.truncate()) < 0.25 {
                    g.gone = true;
                }
            } else if let Some((spot, since)) = &mut g.stand {
                *since += dt;
                if g.p.truncate().distance(spot.truncate()) > 0.2 { goal = Some(*spot) }
                if let Aim::Track(h, side) = g.aim
                    && let Some(i) = self.trains.iter().position(|t| t.hall == h && t.side == side)
                    && let Some((f, side, left, doors)) = standing[i]
                {
                    let l = f.own(g.p);
                    let door = (0..CARS).flat_map(|c| doors.iter().map(move |d| (c as f32 - (CARS - 1) as f32 * 0.5) * CAR + d)).min_by(|a, b| (a - l.x).abs().total_cmp(&(b - l.x).abs())).unwrap();
                    // Beside the doors first, inside once those who leave are out.
                    let part_ = if part(g.seed ^ 5) > 0.5 { 1. } else { -1. };
                    let lets = left < DWELL - 7. - 2.5 * part(g.seed ^ 6);
                    if lets && left > 5. && (l.x - door).abs() < 1.6 {
                        g.boarding = Some(f.out(vec3(door, side * 0.35, 0.)));
                    } else if left > 5. {
                        goal = Some(f.out(vec3(door + part_ * (1.1 + 0.5 * part(g.seed ^ 7)), side * (EDGE + 0.7 + 0.7 * part(g.seed ^ 8)), 0.)));
                    }
                }
            } else if let Some(q) = g.path.get(g.next) {
                goal = Some(*q);
            } else {
                match g.aim {
                    Aim::Exit(_) => g.gone = true,
                    Aim::Track(h, side) => {
                        let hall = &s.halls[h];
                        let u = (part(g.seed ^ 3) - 0.5) * hall.length.min(TRAIN) * 0.86;
                        // Not all the way there: people spread out from where they come.
                        let own = hall.local(g.p.truncate()).x;
                        let u = own + (u - own).clamp(-16., 16.);
                        let v = hall.deck(side).0 - hall.out(side) * (1.25 + 1.1 * part(g.seed ^ 4));
                        let p = hall.point(u, v, hall.floor(side));
                        g.stand = Some((if s.stands(p) { p } else { g.p }, 0.));
                    }
                }
            }
            let mut want = Vec2::ZERO;
            if let Some(q) = goal {
                let mut q = q;
                let d = (q - g.p).truncate();
                let lane = s.lane(g.p);
                if g.stand.is_none() && g.boarding.is_none() && d.length() > 2.5 && lane.is_none() {
                    // Not everybody walks the same line.
                    let to = q + (d.normalize().perp() * g.aside).extend(0.);
                    if s.stands(to) { q = to }
                }
                let d = (q - g.p).truncate();
                if d.length() < 0.35 && g.stand.is_none() && g.boarding.is_none() { g.next += 1 }
                let mut speed = g.speed;
                if let Some((_, l)) = lane {
                    speed = match l.kind {
                        LaneKind::Stairs => 0.62,
                        // Most stand on the right; some walk up on the left.
                        LaneKind::Moving(_) if part(g.seed ^ 9) < 0.75 => 0.,
                        LaneKind::Moving(_) => 0.55,
                    };
                }
                want = d.clamp_length_max(1.) * speed;
            }
            // Room for the player and for one another.
            let mut push = Vec2::ZERO;
            for (j, q) in spots.iter().enumerate().filter(|(j, q)| *j != k && (q.z - g.p.z).abs() < 0.8).chain(std::iter::once((usize::MAX, &player))) {
                let d = (g.p - *q).truncate();
                let r = d.length();
                if r < 0.62 && r > 1e-3 && (q.z - g.p.z).abs() < 0.8 { push += d / r * (0.62 - r) * if j == usize::MAX { 3. } else { 1.6 } }
            }
            let carried = s.carry(g.p);
            let step = (want + push + carried) * dt;
            let old = g.p;
            let onto = g.p.truncate() + step;
            // They follow known ways, so a look at the floor is enough.
            if let Some(z) = s.floor(onto, g.p.z) {
                g.p = onto.extend(z);
            } else if g.boarding.is_some() || g.next == 0 || g.stand.is_some() || goal.is_some() {
                let z = goal.map_or(g.p.z, |q| {
                    let left = (q - g.p).truncate().length().max(0.05);
                    g.p.z + (q.z - g.p.z) * (step.length() / left).min(1.)
                });
                g.p = onto.extend(z);
            }
            let own = (g.p - old).truncate().length() - carried.length() * dt;
            let moving = (own / dt.max(1e-4) / 0.9).clamp(0., 1.);
            g.moving += (moving - g.moving) * (dt * 7.).min(1.);
            g.stride += own.max(0.) / 1.45;
            let face = if want.length() > 0.12 || carried != Vec2::ZERO && want == Vec2::ZERO { Some(want + carried) } else if g.stand.is_some() && let Aim::Track(h, side) = g.aim {
                let hall = &s.halls[h];
                Some(hall.dir.perp().rotate(Vec2::from_angle((part(g.seed ^ 11) - 0.5) * 1.6)) * hall.out(side))
            } else { None };
            if let Some(d) = face {
                let turn = (d.y.atan2(d.x) - g.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                g.yaw += turn * (dt * 6.).min(1.);
            }
            // A closed door in one's face: back to waiting.
            if let (Some(_), Aim::Track(h, side)) = (g.boarding, g.aim)
                && let Some(t) = self.trains.iter().find(|t| t.hall == h && t.side == side)
                && t.doors < 0.4
            {
                let hall = &s.halls[h];
                let l = hall.local(g.p.truncate());
                if (l.y - side as f32 * hall.gap * 0.5).abs() < SIDE + 0.1 { g.gone = true } else { g.boarding = None }
            }
        }
        self.guests.retain(|g| !g.gone);
    }
    /// The exit the player stands in, if any.
    pub fn exit(&self) -> Option<usize> {
        if self.ride.is_some() || self.aboard.is_some() {
            return None;
        }
        self.place.s.exits.iter().position(|e| {
            let d = self.p - e.threshold();
            d.z.abs() < 0.45 && match e.lift {
                Some(_) => d.truncate().length() < 1.2,
                None => {
                    let i = self.place.s.inclines.iter().find(|i| i.exit.is_some_and(|x| std::ptr::eq(&self.place.s.exits[x], e)));
                    d.truncate().dot(e.dir) > -0.35 && d.truncate().dot(e.dir.perp()).abs() < i.map_or(3.2, |i| i.half) // the passages by the gates are six metres wide
                }
            }
        })
    }
    /// The nearest way out no farther than `far`.
    pub fn exit_near(&self, far: f32) -> Option<usize> {
        if self.ride.is_some() {
            return None;
        }
        let gap = |i: &usize| self.place.s.exits[*i].at.distance(self.p);
        (0..self.place.s.exits.len()).min_by(|a, b| gap(a).total_cmp(&gap(b))).filter(|i| gap(i) < far)
    }
    /// The hall whose platforms or tracks are at the player's height.
    pub fn at_hall(&self) -> Option<usize> {
        if self.ride.is_some() {
            return None;
        }
        let far = |h: &crate::layout::Hall| {
            let l = h.local(self.p.truncate());
            let across = (l.y.abs() - h.gap * 0.5 - 6.).max(0.);
            let along = (l.x.abs() - h.length * 0.5).max(0.);
            let up = [-1i8, 1].map(|s| (self.p.z - h.floor(s)).abs()).into_iter().fold(f32::INFINITY, f32::min);
            (up < 1.6 && across < 4. && along < 16.).then_some(across + along)
        };
        self.place.s.halls.iter().enumerate().filter_map(|(i, h)| far(h).map(|d| (i, d))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
    }
    /// On a platform, where trains can be boarded.
    pub fn on_platform(&self) -> bool {
        self.aboard.is_none() && self.at_hall().is_some_and(|i| {
            let h = &self.place.s.halls[i];
            let l = h.local(self.p.truncate());
            l.x.abs() < h.length * 0.5 && [-1i8, 1].into_iter().any(|s| {
                let (edge, back) = h.deck(s);
                (self.p.z - h.floor(s)).abs() < 0.5 && l.y > edge.min(back) - 0.2 && l.y < edge.max(back) + 0.2
            })
        })
    }
    /// How far a camera behind the player's head can go before it meets a wall.
    pub fn room_behind(&self, head: Vec3, back: Vec3, far: f32) -> f32 {
        let frame = if self.ride.is_some() { Some(Self::riding()) } else { self.aboard.and_then(|i| self.frame(i)) };
        // Over the stairs there is only the street.
        let open = |p: Vec3| self.place.s.exits.iter().any(|e| e.opening.len() > 2 && p.z > e.at.z - 0.1 && p.distance(e.at) < 12.);
        if frame.is_none() && (open(head) || open(head + back * (self.place.s.sight(head, back, far) + 0.05).min(far))) { return far; }
        let Some(f) = frame else { return (self.place.s.sight(head, back, far + 0.3) - 0.3).clamp(0.2, far) };
        let inside = |p: Vec3| {
            let l = f.own(p);
            l.y.abs() < SIDE - 0.22 && l.z > 0.2 && l.z < 2.0 && l.x.abs() < TRAIN * 0.5 - 1.9
        };
        let n = (far / 0.1) as usize;
        (1..=n).map(|i| i as f32 * 0.1).take_while(|&d| inside(head + back * d)).last().unwrap_or(0.2)
    }
    pub fn enter(&mut self, exit: usize) {
        let s = &self.place.s;
        let e = &s.exits[exit];
        let door = s.doorway(exit);
        // On the way down, not against an escalator.
        let best = door.iter().copied().filter(|p| !s.lane(*p).is_some_and(|l| matches!(l.1.kind, LaneKind::Moving(1)))).min_by(|a, b| {
            a.truncate().distance(e.at.truncate()).total_cmp(&b.truncate().distance(e.at.truncate()))
        }).unwrap_or(door[0]);
        self.p = best - (e.dir * if e.lift.is_some() { 0. } else { 0.7 }).extend(0.);
        self.p = s.settle(self.p);
        self.yaw = (-e.dir).y.atan2(-e.dir.x);
        if let Some(l) = e.lift {
            self.cabins[l].to = 1;
            self.cabins[l].z = s.lifts[l].z[1];
        }
        self.guests.retain(|g| g.p.distance(best) > 2.);
    }
    pub fn save(&self) -> Saved {
        match &self.ride {
            Some(r) => Saved { station: self.place.s.desc.id.clone(), p: [0.; 3], yaw: self.yaw, seat: [self.p.x, self.p.y], ride: Some(r.clone()) },
            None => {
                // In a moving train at a platform: back onto the platform beside it.
                let p = match self.aboard { Some(i) => {
                    let t = &self.trains[i];
                    let h = &self.place.s.halls[t.hall];
                    let u = h.local(self.p.truncate()).x.clamp(-h.length * 0.4, h.length * 0.4);
                    h.point(u, h.lane(t.side), h.floor(t.side))
                } None => self.p };
                Saved { station: self.place.s.desc.id.clone(), p: p.into(), yaw: self.yaw, seat: [0.; 2], ride: None }
            }
        }
    }
    /// Puts the player back; a changed station moves them to the nearest floor.
    pub fn restore(&mut self, s: &Saved) {
        self.yaw = if s.yaw.is_finite() { s.yaw } else { 0. };
        if let Some(r) = &s.ride
            && r.way.line < self.lines.len()
            && r.from.max(r.to) < self.stops(r.way).len()
            && r.t.is_finite()
            && r.total.is_finite()
        {
            let mut r = r.clone();
            r.total = r.total.clamp(5., 120.);
            r.t = r.t.clamp(0., r.total);
            self.p = vec3(s.seat[0].clamp(-TRAIN * 0.5, TRAIN * 0.5), s.seat[1].clamp(-0.5, 0.5), 0.);
            if !self.p.is_finite() { self.p = Vec3::ZERO }
            self.aboard = None;
            self.guests.clear();
            self.trains.clear();
            self.fetch(r.way, r.to);
            self.ride = Some(r);
            return;
        }
        let p = Vec3::from(s.p);
        self.p = self.place.s.settle(if p.is_finite() { p } else { self.place.s.places[0] });
    }
    pub fn near_train(&self) -> Option<(usize, f32)> {
        (0..self.trains.len()).filter_map(|i| self.frame(i).map(|f| {
            let l = f.own(self.p);
            (i, vec2((l.x.abs() - TRAIN * 0.5).max(0.), l.y).length())
        })).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// Everything that moves and is not a person, nearest first.
    pub fn things(&self) -> Vec<(Model, Thing)> {
        let mut out: Vec<(f32, Model, Thing)> = Vec::new();
        let cars = |way: Way, f: Frame, info: Vec4, light: &dyn Fn(Vec3) -> Vec4, out: &mut Vec<(f32, Model, Thing)>| {
            let kind = Type::of(&self.lines[way.line].letter);
            for c in 0..CARS {
                let x = (c as f32 - (CARS - 1) as f32 * 0.5) * CAR;
                let cab = if c == CARS - 1 { 1 } else if c == 0 { -1 } else { 0 };
                let mut t = Thing { model: f.model(x), info, light: [Vec4::ZERO; 12] };
                for (k, l) in t.light.iter_mut().enumerate() {
                    *l = light(vec3(x + CAR * (k as f32 / 11. - 0.5), 0., 1.));
                }
                out.push((f.out(vec3(x, 0., 0.)).distance(self.p), Model::Car { kind, cab, way }, t));
            }
        };
        if let Some(r) = &self.ride {
            let f = Self::riding();
            cars(r.way, f, vec4(0., 0., CAR_HALF, 0.), &|_| Vec4::splat(0.02), &mut out);
            let x = -(r.gone.rem_euclid(things::PERIOD)) + (self.p.x / things::PERIOD).round() * things::PERIOD;
            out.push((0., Model::Tube, Thing { model: Mat4::from_translation(vec3(x, 0., 0.)), info: vec4(0., 0., 1., 0.), light: [Vec4::ZERO; 12] }));
        } else {
            for i in 0..self.trains.len() {
                let (Some(f), Some(way)) = (self.frame(i), self.trains[i].way) else { continue };
                let side = self.platform(i);
                let doors = self.trains[i].doors;
                let probe = |l: Vec3| {
                    let q = f.out(l + Vec3::Y * side * 2.1);
                    if self.place.s.inside(q) { self.place.light.at(&self.place.s, q, Vec3::Z, 8).sum } else { Vec4::splat(0.015) }
                };
                cars(way, f, if side > 0. { vec4(doors, 0., CAR_HALF, 0.) } else { vec4(0., doors, CAR_HALF, 0.) }, &probe, &mut out);
            }
            for (l, c) in self.place.s.lifts.iter().zip(&self.cabins) {
                let far = l.at.extend(c.z).distance(self.p);
                if far > 60. {
                    continue;
                }
                let a = l.face[0].y.atan2(l.face[0].x);
                let turned = l.face[0].dot(l.door(1)) < -0.5;
                out.push((far, Model::Cabin(turned), Thing { model: Mat4::from_translation(l.at.extend(c.z)) * Mat4::from_rotation_z(a), info: vec4(0., 0., 1., 0.), light: [Vec4::splat(0.3); 12] }));
                for k in 0..2 {
                    let f = l.door(k);
                    let q = (l.at + f * 2.).extend(l.z[k] + 1.);
                    let lit = self.place.light.at(&self.place.s, q, Vec3::Z, 8).sum;
                    out.push((far, Model::LiftDoor, Thing { model: Mat4::from_translation((l.at + f).extend(l.z[k])) * Mat4::from_rotation_z(f.y.atan2(f.x) - std::f32::consts::FRAC_PI_2), info: vec4(c.doors[k], 0., 1., 0.), light: [lit; 12] }));
                }
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.truncate(crate::draw::THINGS);
        out.into_iter().map(|x| (x.1, x.2)).collect()
    }
    /// Everybody but the player, nearest first.
    pub fn bodies(&self) -> Vec<Body> {
        let mut out: Vec<Body> = self.guests.iter().map(|g| Body {
            seed: g.seed, member: g.member, p: g.p, yaw: g.yaw, stride: g.stride, moving: g.moving, speed: g.speed * g.moving, time: self.time as f32 + part(g.seed) * 9.,
            // Trains have their own light.
            light: if self.train_under(g.p).is_some() { things::cabin_light() } else { self.place.light.figure(&self.place.s, g.p, 8) },
        }).collect();
        let mut riders = |f: Frame, id: u32| {
            for k in 0..(4 + (self.bustle() * 14.) as u32).max(if self.ride.is_some() { 9 } else { 0 }) {
                let seed = hash(id ^ (k * 977));
                let car = (part(seed) * CARS as f32).floor().min(CARS as f32 - 1.);
                let x = (car - (CARS - 1) as f32 * 0.5) * CAR + (part(seed ^ 1) - 0.5) * 12.;
                let y = if part(seed ^ 2) > 0.5 { 0.24 } else { -0.24 };
                let p = f.out(vec3(x, y, 0.));
                if p.distance(self.p) < 0.9 {
                    continue;
                }
                out.push(Body { seed, member: (seed >> 8) as usize, p, yaw: part(seed ^ 3) * 6.28, stride: 0., moving: 0., speed: 0., time: self.time as f32 + part(seed) * 9., light: things::cabin_light() });
            }
        };
        match &self.ride {
            Some(r) => riders(Self::riding(), r.from as u32 * 31 + 7),
            None => {
                for i in 0..self.trains.len() {
                    if let Some(f) = self.frame(i) { riders(f, self.trains[i].id) }
                }
            }
        }
        out.sort_by(|a, b| a.p.distance_squared(self.p).total_cmp(&b.p.distance_squared(self.p)));
        out.truncate(PEOPLE - 1);
        out
    }
    /// The simple figures of all bodies but those somebody else draws.
    pub fn people(&self, members: &[Member], except: &[u32]) -> Vec<(usize, Person)> {
        if members.is_empty() { return vec![]; }
        self.bodies().iter().filter(|b| !except.contains(&b.seed)).map(|b| person(members, b.member, b.p + Vec3::Z * self.lift(b.p), b.yaw, b.stride, b.moving, b.time, b.light, b.seed)).collect()
    }
    /// What light falls on the player.
    pub fn own_light(&self) -> Vec4 {
        if self.ride.is_some() || self.aboard.is_some() { things::cabin_light() } else { self.place.light.figure(&self.place.s, self.p, 16) }
    }
    /// The floor under a foot of the player's.
    pub fn foothold(&self, p: Vec2) -> Option<f32> {
        if self.ride.is_some() || self.aboard.is_some() { return Some(self.p.z); }
        self.step_under(p, self.p.z)
    }
    /// The clock the steps of escalators are drawn by.
    pub fn beat(&self) -> f32 {
        (self.time % 1000.) as f32
    }
    /// What a foot at about this height stands on: a step of a flight or the floor.
    pub fn step_under(&self, p: Vec2, z: f32) -> Option<f32> {
        self.place.s.tread(p.extend(z), self.beat()).or_else(|| self.place.s.floor(p, z))
    }
    /// How much higher than its place on the slope a body is drawn.
    pub fn lift(&self, p: Vec3) -> f32 {
        if self.ride.is_some() { 0. } else { self.place.s.lift(p, self.beat()) }
    }
    /// The player's own figure, for the camera behind their back and from above.
    pub fn figure(&self, members: &[Member], member: usize, moving: f32) -> Option<(usize, Person)> {
        let l = self.own_light();
        (!members.is_empty()).then(|| {
            let mut one = person(members, member, self.p + Vec3::Z * if self.aboard.is_some() { 0. } else { self.lift(self.p) }, self.yaw, self.walked / 1.45, moving, self.time as f32, l, 0);
            one.1.tint = Vec4::ZERO;
            one
        })
    }
    /// How many people walk close enough to be heard.
    pub fn steps_near(&self) -> usize {
        self.guests.iter().filter(|g| g.moving > 0.3 && (g.p - self.p).length_squared() < 14. * 14.).count()
    }
    pub fn guests(&self) -> usize {
        self.guests.len()
    }
}
#[allow(clippy::too_many_arguments)]
fn person(members: &[Member], who: usize, p: Vec3, yaw: f32, stride: f32, moving: f32, time: f32, light: Vec4, seed: u32) -> (usize, Person) {
    let k = who % members.len();
    let m = &members[k];
    let ((row, frames, _), at) = if moving > 0.35 { (m.walk, stride.rem_euclid(1.)) } else { (m.idle, (time / m.idle.2.max(0.1)).rem_euclid(1.)) };
    let f = at * frames as f32;
    let (a, b) = (f.floor() as u32 % frames, (f.floor() as u32 + 1) % frames);
    let tones = [vec3(0.32, 0.33, 0.37), vec3(0.42, 0.34, 0.28), vec3(0.24, 0.28, 0.34), vec3(0.45, 0.44, 0.42), vec3(0.36, 0.24, 0.24), vec3(0.26, 0.31, 0.27)];
    let tint = tones[(seed >> 3) as usize % tones.len()].extend(0.35);
    (k, Person { at: p.extend(yaw), pose: vec4((row + a) as f32, (row + b) as f32, f.fract(), 0.95 + 0.1 * part(seed ^ 21)), light: light.max(Vec4::splat(0.01)), tint })
}
/// Walking inside a car between two stations.
fn walk_car(p: &mut Vec3, d: Vec2, kind: Type) {
    const R: f32 = 0.24;
    let free = |q: Vec2| {
        let c = (q.x / CAR + CARS as f32 * 0.5).floor().clamp(0., CARS as f32 - 1.);
        let x = q.x - (c - (CARS - 1) as f32 * 0.5) * CAR;
        let hi = if c as usize == CARS - 1 { CAR_HALF - 1.75 } else { CAR_HALF - 0.05 };
        let lo = if c == 0. { CAR_HALF - 1.75 } else { CAR_HALF - 0.05 };
        let kept = things::furniture(kind).iter().any(|f| f[0] > -lo && f[1] < hi && x > f[0] - R && x < f[1] + R && q.y.abs() > f[2] - R && q.y.abs() < f[3] + R);
        x < hi - R && x > -lo + R && q.y.abs() < SIDE - 0.04 - R && !kept
    };
    let n = (d.length() / 0.05).ceil().max(1.);
    for _ in 0..n as usize {
        for s in [d, vec2(d.x, 0.), vec2(0., d.y)] {
            let q = p.truncate() + s / n;
            if free(q) || !free(p.truncate()) && q.y.abs() <= p.y.abs() {
                *p = q.extend(p.z);
                break;
            }
        }
    }
}
/// Light at a point for whoever draws something of their own there.
pub fn lit(place: &Place, p: Vec3) -> bake::Lit {
    place.light.at(&place.s, p, Vec3::Z, 16)
}
