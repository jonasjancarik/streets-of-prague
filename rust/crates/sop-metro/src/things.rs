//! What moves in a station besides trains: lift cabins and doors, and the tunnel seen on the way.
//! Every mesh lies along +x with the platform's height at zero; `code` marks door leaves.
use crate::bake::{Lit, rgb};
pub use crate::car::{car, furniture};
use crate::layout::*;
use crate::mesh::{Mesh, Vertex, rim, vertex};
use glam::{Vec2, Vec3, vec2, vec3, vec4};

pub const CAR: f32 = 19.3;
pub const CARS: usize = 5;
pub const TRAIN: f32 = CAR * CARS as f32;
/// Half of a car's body, and half of its width.
pub const BODY: f32 = 9.42;
pub const SIDE: f32 = 1.35;
pub const DOOR: f32 = 0.64;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Type {
    /// Rebuilt cars of lines A and B.
    Rebuilt,
    /// Line C.
    M1,
}
impl Type {
    pub fn of(line: &str) -> Self {
        if line == "C" { Self::M1 } else { Self::Rebuilt }
    }
    pub fn doors(self) -> &'static [f32] {
        match self {
            Self::Rebuilt => &[-6.95, -2.32, 2.32, 6.95],
            Self::M1 => &[-6.3, 0., 6.3],
        }
    }
}
/// How a surface is lit: the car's own lamps, or the station around it.
#[derive(Clone, Copy)]
struct Shine {
    own: f32,
    around: f32,
}
const IN: Shine = Shine { own: 1., around: 0.12 };
struct Kit {
    m: Mesh,
}
impl Kit {
    fn lit(s: Shine, p: Vec3, n: Vec3) -> Lit {
        // Lamps run along the ceiling: floors and seats get the most, corners less.
        let k = s.own * (0.3 + 0.34 * n.z.max(0.) + 0.1 * (p.z / 2.).clamp(0., 1.) - 0.1 * (1. - p.z).clamp(0., 1.) - 0.08 * (-n.z).max(0.));
        Lit { sum: vec4(k, k * 1.01, k * 0.98, s.around), from: Vec3::Z * 0.2 * k.max(0.1) }
    }
    fn face(&mut self, p: [Vec3; 4], n: [Vec3; 4], uv: [Vec2; 4], mat: u8, colour: u32, s: Shine, code: i8) {
        let base = self.m.vertices.len() as u32;
        for i in 0..4 {
            self.m.vertices.push(Vertex { edge: rim(colour, uv[2], 2.5, -1.), ..vertex(p[i], n[i], uv[i], colour, mat, &Self::lit(s, p[i], n[i]), code) });
        }
        let to = if matches!(mat, mat::WINDOW | mat::GLASS | mat::SHADOW) { &mut self.m.clear } else { &mut self.m.indices };
        to.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    fn quad(&mut self, p: [Vec3; 4], mat: u8, colour: u32, s: Shine, code: i8) {
        let (a, b) = (p[1] - p[0], p[3] - p[0]);
        let n = a.cross(b).normalize_or(Vec3::Z);
        let (l, h) = (a.length(), b.length());
        self.face(p, [n; 4], [vec2(0., 0.), vec2(l, 0.), vec2(l, h), vec2(0., h)], mat, colour, s, code);
    }
    fn block(&mut self, lo: Vec3, hi: Vec3, mat: u8, colour: u32, s: Shine, code: i8) {
        let mut q = Vec::new();
        block(&mut q, vec3((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, lo.z), Vec2::X, hi - lo, mat, colour);
        for q in q {
            self.quad(q.p, mat, q.colour, s, code);
        }
    }
    fn pole(&mut self, a: Vec3, b: Vec3, r: f32, mat: u8, colour: u32, s: Shine) {
        let d = (b - a).normalize();
        let u = d.any_orthonormal_vector();
        let v = d.cross(u);
        for i in 0..8 {
            let at = |k: i32| {
                let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                u * c + v * s
            };
            let (n, m) = (at(i), at(i + 1));
            self.face([a + n * r, a + m * r, b + m * r, b + n * r], [n, m, m, n], round(i, r, a.distance(b)), mat, colour, s, 0);
        }
    }
}
/// Metres round and along a bar, for the one of its sides.
pub fn round(i: i32, r: f32, long: f32) -> [Vec2; 4] {
    let w = r * 0.76;
    let u = i as f32 * w;
    [vec2(u, 0.), vec2(u + w, 0.), vec2(u + w, long), vec2(u, long)]
}
/// A lift's cabin: its doors towards the lower landing are "left", the upper "right".
pub fn cabin(turned: bool) -> Mesh {
    let mut k = Kit { m: Mesh::default() };
    let (r, h) = (0.92f32, 2.2f32);
    k.block(vec3(-r, -r, -0.08), vec3(r, r, 0.), mat::SEAT, 0x4c5054, IN, 0);
    k.block(vec3(-r, -r, h), vec3(r, r, h + 0.1), mat::PANEL, 0xc9cdcf, IN, 0);
    k.face([vec3(-0.6, 0.3, h - 0.005), vec3(0.6, 0.3, h - 0.005), vec3(0.6, -0.3, h - 0.005), vec3(-0.6, -0.3, h - 0.005)], [-Vec3::Z; 4], [vec2(0., 0.2), vec2(1., 0.2), vec2(1., 0.02), vec2(0., 0.02)], mat::LAMP, 0xf6f8ff, IN, 0);
    let mut sides = vec![0f32, std::f32::consts::FRAC_PI_2, std::f32::consts::PI, -std::f32::consts::FRAC_PI_2];
    if turned { sides.retain(|a| *a != std::f32::consts::PI) }
    sides.retain(|a| *a != 0.);
    for a in sides {
        let (s, c) = a.sin_cos();
        let (d, t) = (vec3(c, s, 0.), vec3(-s, c, 0.));
        for f in [-1f32, 1.] {
            let q = |lo: f32, hi: f32| [d * r - t * r * f + Vec3::Z * lo, d * r + t * r * f + Vec3::Z * lo, d * r + t * r * f + Vec3::Z * hi, d * r - t * r * f + Vec3::Z * hi];
            k.quad(q(0., 0.35), mat::STEEL, 0xb4babd, IN, 0);
            k.quad(q(0.35, h), mat::GLASS, 0xb8c8cc, IN, 0);
        }
        k.pole(d * (r - 0.07) - t * 0.7 + Vec3::Z * 0.92, d * (r - 0.07) + t * 0.7 + Vec3::Z * 0.92, 0.018, mat::STEEL, 0xc8cccd, IN);
    }
    // The control panel.
    k.block(vec3(0.2, r - 0.06, 0.85), vec3(0.45, r - 0.01, 1.4), mat::STEEL, 0x9da3a6, IN, 0);
    for i in 0..3 {
        k.block(vec3(0.29, r - 0.075, 0.95 + i as f32 * 0.13), vec3(0.35, r - 0.06, 1.01 + i as f32 * 0.13), mat::SCREEN, if i == 2 { 0xd2a020 } else { 0xb8c4d0 }, IN, 0);
    }
    k.m
}
/// Two glass leaves on a landing; they open along the wall like a car's.
/// The model's x runs across the doorway, y out of the shaft.
pub fn lift_door() -> Mesh {
    let mut k = Kit { m: Mesh::default() };
    let half = Shine { own: 0.12, around: 0.9 };
    for (a, b, code) in [(-0.62f32, 0f32, 2i8), (0., 0.62, 1)] {
        for (y, f) in [(0.02f32, 1f32), (-0.02, -1.)] {
            let mut q = |x: [f32; 2], z: [f32; 2], m: u8, c: u32| {
                let p = [vec3(x[1], y, z[0]), vec3(x[0], y, z[0]), vec3(x[0], y, z[1]), vec3(x[1], y, z[1])];
                k.quad(if f > 0. { p } else { [p[1], p[0], p[3], p[2]] }, m, c, half, code);
            };
            q([a, b], [0.02, 0.2], mat::STEEL, 0xaab0b3);
            q([a, a + 0.05], [0.2, 2.1], mat::STEEL, 0xaab0b3);
            q([b - 0.05, b], [0.2, 2.1], mat::STEEL, 0xaab0b3);
            q([a + 0.05, b - 0.05], [0.2, 2.1], mat::GLASS, 0xb8c8cc);
        }
    }
    k.m
}
/// A stretch of running tunnel for the ride: repeats every `PERIOD` metres.
pub const PERIOD: f32 = 24.;
pub fn tube() -> Mesh {
    let mut k = Kit { m: Mesh::default() };
    let s = |p: Vec3| {
        // Light from the car's windows and from the lamps on the wall.
        let near = (1. - ((p.x + 600.) % PERIOD - PERIOD * 0.5).abs() / 7.).max(0.);
        Shine { own: 0.2 + 1.3 * near * near, around: 0. }
    };
    let n = 14;
    let ring = |i: i32| {
        let a = -0.62 + (std::f32::consts::PI + 1.24) * i as f32 / n as f32;
        vec2(2.35 * a.cos(), 0.85 + 2.35 * a.sin())
    };
    let step = 3.;
    let reach = 6. * PERIOD;
    let mut x = -reach;
    while x < reach {
        for i in 0..n {
            let (a, b) = (ring(i), ring(i + 1));
            let c = vec2(0., 0.85);
            let (na, nb) = ((c - a).normalize(), (c - b).normalize());
            let p = [vec3(x, a.x, a.y), vec3(x + step, a.x, a.y), vec3(x + step, b.x, b.y), vec3(x, b.x, b.y)];
            let nn = [vec3(0., na.x, na.y), vec3(0., na.x, na.y), vec3(0., nb.x, nb.y), vec3(0., nb.x, nb.y)];
            let v = |i: i32| i as f32 * 0.7;
            k.face(p, nn, [vec2(x, v(i)), vec2(x + step, v(i)), vec2(x + step, v(i + 1)), vec2(x, v(i + 1))], mat::TUNNEL, 0x77736b, s(p[0]), 0);
        }
        let z = -RAIL - 0.3;
        k.quad([vec3(x, -2.1, z), vec3(x + step, -2.1, z), vec3(x + step, 2.1, z), vec3(x, 2.1, z)], mat::TRACKBED, 0x4d4a45, s(vec3(x, 0., 0.)), 0);
        for side in [-1f32, 1.] {
            k.block(vec3(x, side * 0.755 - 0.035, z), vec3(x + step, side * 0.755 + 0.035, -RAIL), mat::STEEL, 0x8a8480, s(vec3(x, 0., 0.)), 0);
            // Cables on their brackets.
            for j in 0..3 {
                let y = side * (2.22 - j as f32 * 0.015);
                let z = 1.1 + j as f32 * 0.16;
                k.quad(if side < 0. { [vec3(x, y, z), vec3(x + step, y, z), vec3(x + step, y, z + 0.07), vec3(x, y, z + 0.07)].map(|p| p + Vec3::Y * 0.06) } else { [vec3(x + step, y, z), vec3(x, y, z), vec3(x, y, z + 0.07), vec3(x + step, y, z + 0.07)].map(|p| p - Vec3::Y * 0.06) }, mat::RUBBER, 0x1a1a1b, s(vec3(x, 0., 0.)), 0);
            }
        }
        x += step;
    }
    let mut x = -reach + PERIOD * 0.5;
    while x < reach {
        for side in [-1f32, 1.] {
            let y = side * 2.12;
            let q = [vec3(x - 0.3, y, 1.75), vec3(x + 0.3, y, 1.75), vec3(x + 0.3, y, 1.85), vec3(x - 0.3, y, 1.85)];
            let q = if side < 0. { q } else { [q[1], q[0], q[3], q[2]] };
            k.face(q, [Vec3::Y * -side; 4], [vec2(0., 0.04), vec2(1., 0.04), vec2(1., 0.18), vec2(0., 0.18)], mat::LAMP, 0xffe2b0, IN, 0);
        }
        x += PERIOD;
    }
    k.m
}
/// What a train's lamps throw on people inside.
pub fn cabin_light() -> glam::Vec4 {
    let c = rgb(0xf6f6ff);
    (c * 0.95).extend(0.)
}
