//! Where people can walk, and the quickest way from anywhere to a goal.
//! Built from the floors and barriers themselves, so a route exists only where a
//! body fits through.
use crate::layout::*;
use glam::{IVec2, Vec2, Vec3, ivec2, vec2};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

pub const STEP: f32 = 0.3;
/// Paths keep this much further from things than a body has to.
const SPARE: f32 = 0.035;
const NONE: u32 = u32::MAX;
const AROUND: [IVec2; 8] = [ivec2(1, 0), ivec2(1, 1), ivec2(0, 1), ivec2(-1, 1), ivec2(-1, 0), ivec2(-1, -1), ivec2(0, -1), ivec2(1, -1)];

pub struct Nav {
    axis: Vec2,
    pub cells: Vec<Vec3>,
    index: HashMap<IVec2, [u32; 4]>,
    /// Neighbours and the seconds it takes to reach them; infinite against an escalator.
    links: Vec<[(u32, f32); 8]>,
    lifts: Vec<(u32, u32, f32)>,
}
/// Seconds to the goal from every cell.
pub struct Field(pub Vec<f32>);

impl Nav {
    pub fn new(s: &Station) -> Self {
        let axis = s.halls[0].dir;
        let mut nav = Self { axis, cells: vec![], index: HashMap::new(), links: vec![], lifts: vec![] };
        for w in &s.walks {
            let q: Vec<Vec2> = w.plan.iter().map(|p| nav.turn(*p) / STEP).collect();
            let lo = q.iter().copied().reduce(Vec2::min).unwrap().ceil().as_ivec2();
            let hi = q.iter().copied().reduce(Vec2::max).unwrap().floor().as_ivec2();
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let key = ivec2(x, y);
                    let p = nav.back(key);
                    if !w.has(p) {
                        continue;
                    }
                    let Some(z) = s.floor(p, w.at(p)) else { continue };
                    let layers = nav.index.entry(key).or_insert([NONE; 4]);
                    if layers.iter().any(|&i| i != NONE && (nav.cells[i as usize].z - z).abs() < 0.3) || !s.stands(p.extend(z)) || !s.fits(p.extend(z), SPARE) {
                        continue;
                    }
                    if let Some(free) = layers.iter_mut().find(|i| **i == NONE) {
                        *free = nav.cells.len() as u32;
                        nav.cells.push(p.extend(z));
                    }
                }
            }
        }
        for i in 0..nav.cells.len() {
            let p = nav.cells[i];
            let key = (nav.turn(p.truncate()) / STEP).round().as_ivec2();
            let mut out = [(NONE, f32::INFINITY); 8];
            for (k, d) in AROUND.iter().enumerate() {
                let Some(j) = nav.at(key + *d, p.z, 0.3) else { continue };
                // Nothing thin between the two either.
                let q = nav.cells[j as usize];
                if [0.5f32, 0.25, 0.75].iter().all(|t| {
                    let m = p.lerp(q, *t);
                    s.floor(m.truncate(), m.z).is_some_and(|z| s.fits(m.truncate().extend(z), SPARE))
                }) {
                    out[k].0 = j;
                }
            }
            // Keep clear of walls and edges where there is room to.
            let tight = out.iter().filter(|l| l.0 == NONE).count() as f32;
            for l in out.iter_mut().filter(|l| l.0 != NONE) {
                let q = nav.cells[l.0 as usize];
                let mid = (p + q) * 0.5;
                let step = (q - p).truncate();
                let mut speed = 1.35;
                if let Some((i, lane)) = s.lane(mid) {
                    speed = match lane.kind {
                        LaneKind::Stairs => if q.z > p.z { 0.55 } else { 0.7 },
                        LaneKind::Moving(way) => {
                            let along = step.dot(i.dir()) * way as f32;
                            if along < -0.01 {
                                continue;
                            }
                            if way == 0 { 0.5 } else { 0.9 }
                        }
                    };
                }
                l.1 = step.length() / speed * (1. + tight * 0.12);
            }
            nav.links.push(out);
        }
        for l in &s.lifts {
            // The cabin moves, so it is a place of its own at either end.
            let cabin = l.z.map(|z| {
                let door = (0..2).flat_map(|f| [1.3f32, 1.6, 2.].map(|r| (l.at + l.face[f] * r).extend(z))).find_map(|p| nav.near(p));
                let at = l.at.extend(z);
                let i = nav.cells.len() as u32;
                nav.cells.push(at);
                nav.links.push([(NONE, f32::INFINITY); 8]);
                let key = (nav.turn(l.at) / STEP).round().as_ivec2();
                if let Some(free) = nav.index.entry(key).or_insert([NONE; 4]).iter_mut().find(|i| **i == NONE) {
                    *free = i;
                }
                if let Some(door) = door.filter(|d| nav.cells[*d as usize].distance(at) < 3.) {
                    nav.lifts.push((i, door, 3.));
                }
                i
            });
            nav.lifts.push((cabin[0], cabin[1], 25. + (l.z[1] - l.z[0]) / 1.6));
        }
        nav
    }
    fn turn(&self, p: Vec2) -> Vec2 {
        vec2(p.dot(self.axis), p.dot(self.axis.perp()))
    }
    fn back(&self, k: IVec2) -> Vec2 {
        let q = k.as_vec2() * STEP;
        self.axis * q.x + self.axis.perp() * q.y
    }
    fn at(&self, k: IVec2, z: f32, reach: f32) -> Option<u32> {
        self.index.get(&k)?.iter().copied().filter(|&i| i != NONE && (self.cells[i as usize].z - z).abs() < reach)
            .min_by(|a, b| (self.cells[*a as usize].z - z).abs().total_cmp(&(self.cells[*b as usize].z - z).abs()))
    }
    /// The closest cell within a couple of metres.
    pub fn near(&self, p: Vec3) -> Option<u32> {
        let k = (self.turn(p.truncate()) / STEP).round().as_ivec2();
        (0..9).find_map(|r: i32| {
            (-r..=r).flat_map(|y| (-r..=r).map(move |x| ivec2(x, y))).filter(|d| d.x.abs().max(d.y.abs()) == r)
                .filter_map(|d| self.at(k + d, p.z, 0.6))
                .min_by(|a, b| self.cells[*a as usize].distance_squared(p).total_cmp(&self.cells[*b as usize].distance_squared(p)))
        })
    }
    /// Seconds to the nearest of `goals`.
    pub fn field(&self, goals: impl IntoIterator<Item = Vec3>, lifts: bool) -> Field {
        let mut cost = vec![f32::INFINITY; self.cells.len()];
        let mut heap = BinaryHeap::new();
        let key = |c: f32| (c * 1000.) as u64;
        for g in goals {
            if let Some(i) = self.near(g) {
                cost[i as usize] = 0.;
                heap.push((Reverse(0u64), i));
            }
        }
        while let Some((Reverse(c), i)) = heap.pop() {
            let own = cost[i as usize];
            if c > key(own) {
                continue;
            }
            // Backwards: who can step here, and at what cost.
            for (k, &(j, _)) in self.links[i as usize].iter().enumerate() {
                if j == NONE {
                    continue;
                }
                let (to, time) = self.links[j as usize][(k + 4) % 8];
                if to == i && own + time < cost[j as usize] {
                    cost[j as usize] = own + time;
                    heap.push((Reverse(key(own + time)), j));
                }
            }
            if lifts {
                for &(a, b, t) in &self.lifts {
                    let j = if a == i { b } else if b == i { a } else { continue };
                    if own + t < cost[j as usize] {
                        cost[j as usize] = own + t;
                        heap.push((Reverse(key(own + t)), j));
                    }
                }
            }
        }
        Field(cost)
    }
    /// A place beside a track, and all the places along it.
    pub fn track(&self, s: &Station, hall: usize, side: i8, lifts: bool) -> Field {
        let h = &s.halls[hall];
        let n = (h.length / 4.) as i32;
        self.field((1..n).map(|i| h.point((i as f32 / n as f32 - 0.5) * h.length, h.lane(side), h.floor(side))), lifts)
    }
    pub fn exit(&self, s: &Station, exit: usize, lifts: bool) -> Field {
        self.field(s.doorway(exit), lifts)
    }
    pub fn seconds(&self, f: &Field, p: Vec3) -> f32 {
        self.near(p).map_or(f32::INFINITY, |i| f.0[i as usize])
    }
    /// The quickest of several places to start from.
    pub fn best(&self, f: &Field, from: &[Vec3]) -> Vec3 {
        *from.iter().min_by(|a, b| self.seconds(f, **a).total_cmp(&self.seconds(f, **b))).expect("a place")
    }
    /// The next cell downhill, or through a lift.
    pub fn next(&self, f: &Field, i: u32) -> Option<u32> {
        let own = f.0[i as usize];
        let step = self.links[i as usize].iter().filter(|l| l.0 != NONE).map(|l| (l.0, l.1 + f.0[l.0 as usize]));
        let ride = self.lifts.iter().filter_map(|&(a, b, t)| (a == i).then_some((b, t)).or((b == i).then_some((a, t)))).map(|(j, t)| (j, t + f.0[j as usize]));
        step.chain(ride).filter(|(j, _)| f.0[*j as usize] < own).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
    fn clear(&self, s: &Station, a: Vec3, b: Vec3) -> bool {
        let n = ((b - a).truncate().length() / 0.09).ceil().max(1.) as i32;
        (1..n).all(|i| {
            let q = a.lerp(b, i as f32 / n as f32);
            s.floor(q.truncate(), q.z).is_some_and(|z| s.fits(q.truncate().extend(z), SPARE))
        })
    }
    /// The whole way, thinned to its corners.
    pub fn path(&self, s: &Station, f: &Field, from: Vec3) -> Option<Vec<Vec3>> {
        let mut i = self.near(from)?;
        if f.0[i as usize].is_infinite() {
            return None;
        }
        let mut all = vec![self.cells[i as usize]];
        while let Some(j) = self.next(f, i) {
            all.push(self.cells[j as usize]);
            i = j;
        }
        let mut out = vec![all[0]];
        let mut k = 0;
        while k + 1 < all.len() {
            let mut far = k + 1;
            while far + 1 < all.len() && far - k < 40 && (all[far + 1].z - all[far].z).abs() < 0.6 && s.lane(all[far]).is_some() == s.lane(all[k]).is_some() && self.clear(s, all[k], all[far + 1]) {
                far += 1;
            }
            k = far;
            out.push(all[k]);
        }
        Some(out)
    }
}
