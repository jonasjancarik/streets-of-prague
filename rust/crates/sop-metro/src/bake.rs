//! Light that does not move: lamps and daylight, with the bounces between walls.
//! Vertices keep the result; people and trains ask `Light::at`.
use crate::layout::*;
use crate::solid::*;
use glam::{Vec2, Vec3, Vec4, vec3};
use std::collections::HashMap;

/// What falls on a surface: lamplight, the share of the street's daylight, and
/// where most of the lamplight comes from.
#[derive(Clone, Copy, Default, Debug)]
pub struct Lit {
    /// rgb from the lamps, w from the sky.
    pub sum: Vec4,
    pub from: Vec3,
}
const PATCH: f32 = 1.6;
const CELL: f32 = 6.;
const REACH: f32 = 13.;
pub struct Light {
    lamps: HashMap<(i32, i32), Vec<u32>>,
    /// Light leaving a patch of wall.
    glow: HashMap<(u32, i16, i16), Vec4>,
    mean: HashMap<u32, Vec4>,
    /// Pieces of the windows in the walls: middle, way in, square metres.
    windows: Vec<(Vec3, Vec3, f32)>,
}
pub fn rgb(c: u32) -> Vec3 {
    let f = |s: u32| ((c >> s & 255) as f32 / 255.).powf(2.2);
    vec3(f(16), f(8), f(0))
}
fn key(solid: usize, face: usize) -> u32 {
    (solid as u32) << 6 | face as u32
}
fn patch(f: &Face, p: Vec3) -> (i16, i16) {
    let d = p - f.skin.o;
    ((d.dot(f.skin.u) / PATCH).floor() as i16, (d.dot(f.skin.v) / PATCH).floor() as i16)
}
fn cell(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}
/// Directions over a hemisphere, denser towards its pole (cosine-weighted).
fn dome(n: usize) -> impl Iterator<Item = Vec3> {
    (0..n).map(move |i| {
        let r = ((i as f32 + 0.5) / n as f32).sqrt();
        let (s, c) = (i as f32 * 2.399_963).sin_cos();
        vec3(r * c, r * s, (1. - r * r).max(0.).sqrt())
    })
}
impl Light {
    pub fn new(s: &Station) -> Self {
        let mut lamps: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, l) in s.lamps.iter().enumerate() {
            let (cx, cy) = cell(l.at.truncate());
            for y in -2..=2 {
                for x in -2..=2 {
                    lamps.entry((cx + x, cy + y)).or_default().push(i as u32);
                }
            }
        }
        let mut windows = Vec::new();
        for h in &s.halls {
            let Some(g) = h.panes().filter(|g| g.band[1] > g.band[0]) else { continue };
            let count = (h.length / 1.5).ceil();
            for (side, _) in [-1f32, 1.].iter().zip(g.sides).filter(|x| x.1) {
                for i in 0..count as i32 {
                    let at = h.point(((i as f32 + 0.5) / count - 0.5) * h.length, side * (g.half - 0.1), h.z[0] + (g.band[0] + g.band[1]) * 0.5);
                    windows.push((at, (h.dir.perp() * -*side).extend(0.), h.length / count * (g.band[1] - g.band[0])));
                }
            }
        }
        Self { lamps, glow: HashMap::new(), mean: HashMap::new(), windows }
    }
    fn direct(&self, s: &Station, p: Vec3, n: Vec3) -> Lit {
        let mut out = Lit::default();
        let Some(near) = self.lamps.get(&cell(p.truncate())) else { return out };
        for &i in near {
            let l = &s.lamps[i as usize];
            if (l.at - p).length_squared() > REACH * REACH {
                continue;
            }
            for e in [-0.6f32, 0.6] {
                let d = l.at + l.along * e - p;
                let r = d.length().max(0.05);
                let d = d / r;
                let face = n.dot(d);
                // The fittings throw light down and a little to the sides.
                let throw = d.z.max(0.) * 0.7 + 0.3;
                let fade = (1. - (r / REACH).powi(4)).max(0.);
                let e = face * throw * fade / (r * r + 0.25);
                if e < 2e-3 || s.sight(p, d, r) < r - 0.12 {
                    continue;
                }
                let c = l.colour * e * 1.9;
                out.sum += c.extend(0.);
                out.from += d * c.y;
            }
        }
        out
    }
    /// Daylight from the windows in the walls. Seen from the floor they are a low strip
    /// that few of the rays below would meet, in stripes.
    fn windows(&self, s: &Station, p: Vec3, n: Vec3) -> f32 {
        let mut sum = 0.;
        for (at, to, area) in &self.windows {
            let d = *at - p;
            let r = d.length();
            if !(0.05..26.).contains(&r) { continue; }
            let d = d / r;
            let share = n.dot(d).max(0.) * -to.dot(d) * area / (std::f32::consts::PI * (r * r + area * 0.3));
            if share < 2e-4 { continue; }
            let (_, solid, face) = s.hit(p, d, 40.);
            if solid != usize::MAX && s.solids[solid].faces[face].skin.mat == mat::PANE { sum += share; }
        }
        sum * 0.3
    }
    /// Light bounced from the walls about.
    fn bounced(&self, s: &Station, p: Vec3, n: Vec3, rays: usize) -> Vec4 {
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let mut sum = Vec4::ZERO;
        for d in dome(rays) {
            let d = u * d.x + v * d.y + n * d.z;
            let (t, solid, face) = s.hit(p, d, 40.);
            if solid == usize::MAX || t >= 40. {
                continue;
            }
            let f = &s.solids[solid].faces[face];
            match f.skin.mat {
                mat::OPENING => sum.w += 1.,
                mat::DOOR => sum.w += 0.35,
                mat::PANE if self.windows.is_empty() || f.plane.n.z.abs() > 0.5 => sum.w += 0.3,
                mat::PANE => {}
                _ => {
                    let q = p + d * t;
                    let k = key(solid, face);
                    let (a, b) = patch(f, q);
                    sum += self.glow.get(&(k, a, b)).or_else(|| self.mean.get(&k)).copied().unwrap_or_default();
                }
            }
        }
        sum / rays as f32 + Vec4::W * self.windows(s, p, n)
    }
    pub fn at(&self, s: &Station, p: Vec3, n: Vec3, rays: usize) -> Lit {
        let mut l = self.direct(s, p, n);
        l.sum += self.bounced(s, p, n, rays);
        l
    }
    /// On someone standing there; up in the street the whole sky.
    pub fn figure(&self, s: &Station, p: Vec3, rays: usize) -> Vec4 {
        let q = p + Vec3::Z * 1.1;
        if !s.inside(q) && s.exits.iter().any(|e| e.opening.len() > 2 && q.z > e.at.z - 0.3 && q.distance(e.at) < 25.) { return Vec4::W * 0.9; }
        self.at(s, q, Vec3::Z, rays).sum
    }
    /// Lights a batch of points; `work` shares the threads.
    pub fn all(&self, s: &Station, points: &[(Vec3, Vec3)], rays: usize) -> Vec<Lit> {
        share(points, |(p, n)| self.at(s, *p, *n, rays))
    }
    /// Fills the patches of the walls: first the lamps alone, then two bounces.
    pub fn settle(&mut self, s: &Station) {
        let mut spots: Vec<(u32, i16, i16, Vec3, Vec3, Vec3)> = Vec::new();
        for (i, solid) in s.solids.iter().enumerate() {
            let tunnel = s.rooms[solid.room as usize] == Space::Tunnel;
            for (j, f) in solid.faces.iter().enumerate() {
                if matches!(f.skin.mat, mat::NONE | mat::OPENING | mat::DOOR | mat::PANE) {
                    continue;
                }
                let (mut lo, mut hi) = ((i16::MAX, i16::MAX), (i16::MIN, i16::MIN));
                for p in &f.p {
                    let (a, b) = patch(f, *p);
                    lo = (lo.0.min(a), lo.1.min(b));
                    hi = (hi.0.max(a), hi.1.max(b));
                }
                let n = -f.plane.n;
                for b in lo.1..=hi.1 {
                    for a in lo.0..=hi.0 {
                        if tunnel && a % 3 != 0 {
                            continue;
                        }
                        let c = f.skin.o + (f.skin.u * (a as f32 + 0.5) + f.skin.v * (b as f32 + 0.5)) * PATCH;
                        // Narrow faces: move the spot onto the face itself.
                        let c = f.p.iter().sum::<Vec3>() / f.p.len() as f32 * if hi.1 == lo.1 { 1. } else { 0. } + if hi.1 == lo.1 { f.skin.u * (c - f.p.iter().sum::<Vec3>() / f.p.len() as f32).dot(f.skin.u) } else { c };
                        let p = c + n * 0.03;
                        if s.inside(p) {
                            spots.push((key(i, j), a, b, p, n, rgb(f.skin.colour) * 0.85 + 0.02));
                        }
                    }
                }
            }
        }
        let direct = share(&spots, |x| self.direct(s, x.3, x.4).sum);
        self.store(&spots, &direct);
        for _ in 0..2 {
            let more = share(&spots, |x| self.bounced(s, x.3, x.4, 20));
            let sum: Vec<Vec4> = direct.iter().zip(&more).map(|(a, b)| *a + *b).collect();
            self.store(&spots, &sum);
        }
    }
    fn store(&mut self, spots: &[(u32, i16, i16, Vec3, Vec3, Vec3)], light: &[Vec4]) {
        self.glow.clear();
        let mut mean: HashMap<u32, (Vec4, f32)> = HashMap::new();
        for (x, l) in spots.iter().zip(light) {
            let out = *l * x.5.extend((x.5.x + x.5.y + x.5.z) / 3.);
            self.glow.insert((x.0, x.1, x.2), out);
            let m = mean.entry(x.0).or_default();
            m.0 += out;
            m.1 += 1.;
        }
        self.mean = mean.into_iter().map(|(k, (v, n))| (k, v / n)).collect();
    }
}
/// Runs `f` over all items on a few threads, in order.
pub fn share<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 6));
    let size = items.len().div_ceil(threads * 8).max(16);
    if items.len() < 64 {
        return items.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let parts: Vec<&[T]> = items.chunks(size).collect();
    let mut done: Vec<(usize, Vec<R>)> = std::thread::scope(|t| {
        let hands: Vec<_> = (0..threads)
            .map(|_| {
                t.spawn(|| {
                    let mut own = Vec::new();
                    while let Some(part) = { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); parts.get(i).map(|p| (i, *p)) } {
                        own.push((part.0, part.1.iter().map(&f).collect()));
                    }
                    own
                })
            })
            .collect();
        hands.into_iter().flat_map(|h| h.join().expect("light")).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().flat_map(|d| d.1).collect()
}
