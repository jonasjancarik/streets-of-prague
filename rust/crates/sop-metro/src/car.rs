//! Cars of the two train types, after photographs: 81-71M on lines A and B, M1 on C.
//! The inside is lit once per car from its own lamps, with one bounce.
use crate::bake::{Lit, rgb};
use crate::layout::*;
use crate::mesh::{Mesh, Vertex, bill, rim, vertex, write};
use crate::text::Atlas;
use crate::things::*;
use glam::{Vec2, Vec3, vec2, vec3, vec4};
use std::{collections::HashMap, f32::consts::{FRAC_PI_2, PI, TAU}, sync::{Arc, Mutex, OnceLock}};

/// What stands on the floor of a car, as (x from, x to, |y| from, |y| to); both sides alike.
pub fn furniture(kind: Type) -> &'static [[f32; 4]] {
    static A: OnceLock<Vec<[f32; 4]>> = OnceLock::new();
    static C: OnceLock<Vec<[f32; 4]>> = OnceLock::new();
    match kind {
        Type::Rebuilt => A.get_or_init(|| {
            let mut v: Vec<[f32; 4]> = kind.doors().iter().map(|d| [d - 0.13, d + 0.13, 0., 0.03]).collect();
            for (a, b) in bays(kind) {
                let ends = [a < -BODY + 0.1, b > BODY - 0.1];
                if !ends[0] { v.push([a + 0.24, a + 0.76, 0.4, 1.3]) }
                if !ends[1] { v.push([b - 0.76, b - 0.24, 0.4, 1.3]) }
            }
            v
        }),
        Type::M1 => C.get_or_init(|| bays(kind).into_iter().map(|(a, b)| [a + 0.26, b - 0.26, 0.76, 1.3]).collect()),
    }
}
/// The stretches of wall between doors, and from the last door to the end.
fn bays(kind: Type) -> Vec<(f32, f32)> {
    let d = kind.doors();
    let mut out = vec![(-BODY + 0.05, d[0] - DOOR)];
    out.extend(d.windows(2).map(|w| (w[0] + DOOR, w[1] - DOOR)));
    out.push((d[d.len() - 1] + DOOR, BODY - 0.05));
    out
}
struct Look {
    body: u32,
    pillar: u32,
    stripe: u32,
    door: u32,
    door_in: u32,
    inner: u32,
    ceiling: u32,
    floor: u32,
    seat: u32,
    shell: u32,
    pole: u32,
}
struct Q {
    p: [Vec3; 4],
    n: [Vec3; 4],
    uv: [Vec2; 4],
    mat: u8,
    colour: u32,
    inside: bool,
    code: i8,
}
/// Something that stops light, seen from both sides alike.
struct Shade {
    o: Vec3,
    u: Vec3,
    v: Vec3,
    n: Vec3,
    colour: Vec3,
    lamp: bool,
}
#[derive(Default)]
struct Shape {
    q: Vec<Q>,
    shade: Vec<Shade>,
}
/// The outline of a car: half-width at a height.
const CURVE: [(f32, f32); 8] = [(1.27, -0.55), (1.34, -0.1), (1.35, 0.7), (1.335, 1.5), (1.27, 2.02), (1.08, 2.32), (0.7, 2.5), (0., 2.57)];
const THICK: f32 = 0.075;
fn curve(z: f32) -> (f32, Vec2) {
    let i = CURVE.windows(2).position(|w| z <= w[1].1).unwrap_or(CURVE.len() - 2);
    let (a, b) = (CURVE[i], CURVE[i + 1]);
    let t = ((z - a.1) / (b.1 - a.1)).clamp(0., 1.);
    let slope = |i: usize| {
        let d = vec2(CURVE[i + 1].0 - CURVE[i].0, CURVE[i + 1].1 - CURVE[i].1);
        vec2(d.y, -d.x).normalize()
    };
    let before = slope(i.saturating_sub(1));
    let after = slope((i + 1).min(CURVE.len() - 2));
    let own = slope(i);
    let n = if t < 0.5 { ((before + own) * 0.5).lerp(own, t * 2.) } else { own.lerp((after + own) * 0.5, t * 2. - 1.) };
    (a.0 + (b.0 - a.0) * t, n.normalize())
}
/// A hole for glass in a wall: x and z, and how round its corners are.
#[derive(Clone, Copy)]
struct Pane {
    x: [f32; 2],
    z: [f32; 2],
    r: f32,
}
#[derive(Clone, Copy)]
struct Wall {
    side: f32,
    inside: bool,
    code: i8,
}
impl Wall {
    fn at(&self, x: f32, z: f32, lift: f32) -> (Vec3, Vec3) {
        let (y, n) = curve(z);
        let f = if self.inside { -1. } else { 1. };
        let y = y - if self.inside { THICK } else { 0. };
        let n = vec3(0., n.x * self.side, n.y) * f;
        (vec3(x, y * self.side, z) + n * lift, n)
    }
}
impl Shape {
    fn face(&mut self, p: [Vec3; 4], n: [Vec3; 4], uv: [Vec2; 4], mat: u8, colour: u32, inside: bool, code: i8) {
        self.q.push(Q { p, n, uv, mat, colour, inside, code });
    }
    fn quad(&mut self, p: [Vec3; 4], mat: u8, colour: u32, inside: bool, code: i8) {
        let (a, b) = (p[1] - p[0], p[3] - p[0]);
        let n = a.cross(b).normalize_or(Vec3::Z);
        let (l, h) = (a.length(), b.length());
        self.face(p, [n; 4], [vec2(0., 0.), vec2(l, 0.), vec2(l, h), vec2(0., h)], mat, colour, inside, code);
    }
    fn block(&mut self, lo: Vec3, hi: Vec3, mat: u8, colour: u32, inside: bool, code: i8) {
        let mut q = Vec::new();
        block(&mut q, vec3((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, lo.z), Vec2::X, hi - lo, mat, colour);
        for q in q {
            self.quad(q.p, mat, q.colour, inside, code);
        }
    }
    fn shade(&mut self, o: Vec3, u: Vec3, v: Vec3, colour: u32, lamp: bool) {
        self.shade.push(Shade { o, u, v, n: u.cross(v).normalize_or(Vec3::Z), colour: rgb(colour), lamp });
    }
    fn pole(&mut self, a: Vec3, b: Vec3, r: f32, colour: u32) {
        let d = (b - a).normalize();
        let u = d.any_orthonormal_vector();
        let v = d.cross(u);
        for i in 0..10 {
            let at = |k: i32| {
                let (s, c) = (k as f32 * TAU / 10.).sin_cos();
                u * c + v * s
            };
            let (n, m) = (at(i), at(i + 1));
            self.face([a + n * r, a + m * r, b + m * r, b + n * r], [n, m, m, n], round(i, r, a.distance(b)), mat::PAINT, colour, true, 0);
        }
    }
    /// A bent tube through several points.
    fn tube(&mut self, p: &[Vec3], r: f32, colour: u32) {
        let mut path = vec![p[0]];
        for w in p.windows(3) {
            let (a, b) = ((w[0] - w[1]).normalize() * 0.07, (w[2] - w[1]).normalize() * 0.07);
            for t in [0f32, 0.33, 0.67, 1.] {
                path.push(w[1] + a * (1. - t) * (1. - t) + b * t * t);
            }
        }
        path.push(p[p.len() - 1]);
        for w in path.windows(2) {
            if w[0].distance(w[1]) > 1e-3 { self.pole(w[0], w[1], r, colour) }
        }
    }
    fn band(&mut self, w: Wall, x: [f32; 2], z: [f32; 2], mat: u8, colour: u32) {
        if x[1] - x[0] < 0.002 || z[1] - z[0] < 0.002 {
            return;
        }
        let mut cuts = vec![z[0]];
        cuts.extend(CURVE.iter().map(|c| c.1).filter(|c| *c > z[0] + 0.02 && *c < z[1] - 0.02));
        cuts.push(z[1]);
        for c in cuts.windows(2) {
            let c = [w.at(x[0], c[0], 0.), w.at(x[1], c[0], 0.), w.at(x[1], c[1], 0.), w.at(x[0], c[1], 0.)];
            let uv = c.map(|c| vec2(c.0.x, c.0.z));
            // Facing out on the right side is counter-clockwise as listed.
            let order = if (w.side < 0.) != w.inside { [0, 1, 2, 3] } else { [1, 0, 3, 2] };
            self.face(order.map(|i| c[i].0), order.map(|i| c[i].1), order.map(|i| uv[i]), mat, colour, w.inside, w.code);
            if w.inside && w.code == 0 && mat == mat::BODY {
                self.shade(c[0].0, c[1].0 - c[0].0, c[3].0 - c[0].0, colour, false);
            }
        }
    }
    /// Glass with round corners and its rubber; the wall round it is the caller's.
    fn glass(&mut self, w: Wall, g: Pane, frame: u32) {
        self.band(w, g.x, g.z, mat::WINDOW, 0x0a0c0e);
        let flip = (w.side < 0.) == w.inside;
        let mut put = |p: [Vec2; 4], lift: f32, mat: u8, colour: u32| {
            let c = p.map(|p| w.at(p.x, p.y, lift));
            let order = if flip { [1, 0, 3, 2] } else { [0, 1, 2, 3] };
            self.face(order.map(|i| c[i].0), order.map(|i| c[i].1), order.map(|i| p[i]), mat, colour, w.inside, w.code);
        };
        const N: i32 = 4;
        let ring = |inset: f32| {
            let mut out = Vec::new();
            for (k, (x, z)) in [(g.x[1], g.z[0]), (g.x[1], g.z[1]), (g.x[0], g.z[1]), (g.x[0], g.z[0])].into_iter().enumerate() {
                let c = vec2(x + if k < 2 { -g.r } else { g.r }, z + if k == 0 || k == 3 { g.r } else { -g.r });
                for i in 0..=N {
                    out.push(c + Vec2::from_angle(-FRAC_PI_2 + k as f32 * FRAC_PI_2 + i as f32 / N as f32 * FRAC_PI_2) * (g.r - inset));
                }
            }
            out
        };
        let (outer, inner) = (ring(-0.004), ring(0.022));
        for i in 0..outer.len() {
            let j = (i + 1) % outer.len();
            put([outer[i], outer[j], inner[j], inner[i]], 0.004, mat::RUBBER, 0x17191b);
        }
        for (k, c) in [vec2(g.x[1], g.z[0]), vec2(g.x[1], g.z[1]), vec2(g.x[0], g.z[1]), vec2(g.x[0], g.z[0])].into_iter().enumerate() {
            for i in 0..N as usize {
                let at = k * (N as usize + 1) + i;
                put([c, outer[at + 1], outer[at], outer[at]], 0.002, mat::BODY, frame);
            }
        }
    }
    /// Wall from x to x with a pane in it.
    fn windowed(&mut self, w: Wall, x: [f32; 2], z: [f32; 2], g: Pane, colour: u32) {
        self.band(w, x, [z[0], g.z[0]], mat::BODY, colour);
        self.band(w, x, [g.z[1], z[1]], mat::BODY, colour);
        self.band(w, [x[0], g.x[0]], g.z, mat::BODY, colour);
        self.band(w, [g.x[1], x[1]], g.z, mat::BODY, colour);
        self.glass(w, g, colour);
    }
    /// A soft plate with round corners: `u` and `v` half sizes, bulging along `n`.
    #[allow(clippy::too_many_arguments)]
    fn pad(&mut self, o: Vec3, u: Vec3, v: Vec3, n: Vec3, thick: f32, r: f32, mat: u8, colour: u32) {
        let (lu, lv) = (u.length(), v.length());
        let (eu, ev) = (u / lu, v / lv);
        let ring = |inset: f32| {
            let mut out = Vec::new();
            for (k, (a, b)) in [(1f32, -1f32), (1., 1.), (-1., 1.), (-1., -1.)].into_iter().enumerate() {
                for i in 0..=3 {
                    let d = Vec2::from_angle(-FRAC_PI_2 + k as f32 * FRAC_PI_2 + i as f32 / 3. * FRAC_PI_2);
                    let c = vec2(a * (lu - r), b * (lv - r)) + d * (r - inset);
                    out.push((eu * c.x + ev * c.y, eu * d.x + ev * d.y, c));
                }
            }
            out
        };
        let (a, b) = (ring(0.), ring(0.022f32.min(r * 0.6)));
        let m = a.len();
        for i in 0..m {
            let j = (i + 1) % m;
            self.face([o + a[i].0, o + a[j].0, o + a[j].0 + n * thick * 0.6, o + a[i].0 + n * thick * 0.6], [a[i].1, a[j].1, a[j].1, a[i].1], [a[i].2, a[j].2, a[j].2, a[i].2], mat, colour, true, 0);
            let (ni, nj) = ((a[i].1 + n).normalize(), (a[j].1 + n).normalize());
            self.face([o + a[i].0 + n * thick * 0.6, o + a[j].0 + n * thick * 0.6, o + b[j].0 + n * thick, o + b[i].0 + n * thick], [ni, nj, n, n], [a[i].2, a[j].2, b[j].2, b[i].2], mat, colour, true, 0);
        }
        // The front in strips from edge to edge.
        for i in 0..m / 2 - 1 {
            let k = [i, i + 1, m - 2 - i, m - 1 - i].map(|i| (i + m / 4 * 3 + 2) % m);
            self.face(k.map(|k| o + b[k].0 + n * thick), [n; 4], k.map(|k| b[k].2), mat, colour, true, 0);
        }
    }
    /// One bucket seat; `out` points where its passenger looks.
    fn seat(&mut self, at: Vec3, out: Vec3, l: &Look, head: bool) {
        let side = Vec3::Z.cross(out);
        let h = 0.44;
        let lean = (Vec3::Z - out * 0.14).normalize();
        let front = side.cross(lean) * if side.cross(lean).dot(out) > 0. { 1. } else { -1. };
        let pan = at + out * 0.25 + Vec3::Z * h;
        self.pad(pan - Vec3::Z * 0.035, out * 0.225, side * 0.218, Vec3::Z, 0.03, 0.05, mat::BODY, l.shell);
        self.pad(pan, out * 0.212, side * 0.2, Vec3::Z, 0.045, 0.045, mat::SEAT, l.seat);
        // Below: the shell's own underside.
        let (a, b) = (out * 0.215, side * 0.208);
        self.quad([pan - Vec3::Z * 0.036 - a + b, pan - Vec3::Z * 0.036 + a + b, pan - Vec3::Z * 0.036 + a - b, pan - Vec3::Z * 0.036 - a - b], mat::BODY, l.shell, true, 0);
        let tall = if head { 0.27 } else { 0.31 };
        let back = at + out * 0.075 + Vec3::Z * (h + 0.05) + lean * tall;
        for (z, t) in if head { vec![(0f32, tall), (tall + 0.115, 0.1)] } else { vec![(0., tall)] } {
            let o = back + lean * z;
            let r = if head { 0.06 } else { 0.08 };
            let wide = if z > 0. { 0.15 } else { 0.218 };
            self.pad(o - front * 0.035, side * wide, lean * t, front, 0.032, r, mat::BODY, l.shell);
            self.pad(o, side * (wide - 0.018), lean * (t - 0.02), front, 0.035, r - 0.015, mat::SEAT, l.seat);
            self.pad(o - front * 0.034, lean * t, side * wide, -front, 0.012, r, mat::BODY, l.shell);
        }
        self.shade(at + side * 0.21 + Vec3::Z * h + out * 0.03, side * -0.42, out * 0.42, l.seat, false);
        self.shade(at + side * 0.21 + Vec3::Z * h + out * 0.05, side * -0.42, lean * (tall * 2. + if head { 0.2 } else { 0. }), l.seat, false);
        // Struts to the wall.
        self.pole(at + out * 0.02 + Vec3::Z * 0.16, pan + out * 0.12 - Vec3::Z * 0.05, 0.016, 0x3b3e41);
    }
    fn poster(&mut self, mid: Vec3, right: Vec3, up: Vec3, size: Vec2, id: u32) {
        let n = right.cross(up);
        let (r, u) = (right * size.x * 0.5, up * size.y * 0.5);
        let at = |a: f32, b: f32, o: f32| mid + r * a + u * b + n * o;
        self.face([at(-1., -1., 0.012), at(1., -1., 0.012), at(1., 1., 0.012), at(-1., 1., 0.012)], [n; 4], [vec2(0., 0.), vec2(0.98 * size.x / size.y, 0.), vec2(0.98 * size.x / size.y, 0.98), vec2(0., 0.98)], mat::POSTER, id, true, 0);
        let (fx, fy) = (1. + 0.05 / size.x, 1. + 0.05 / size.y);
        for (a, b, c, d) in [(-fx, -fy, fx, -1.), (-fx, 1., fx, fy), (-fx, -1., -1., 1.), (1., -1., fx, 1.)] {
            self.quad([at(a, b, 0.018), at(c, b, 0.018), at(c, d, 0.018), at(a, d, 0.018)], mat::STEEL, 0xb9bec0, true, 0);
        }
    }
    /// Light at a place inside: lamps, one bounce off everything, and the view out.
    fn gather(&self, p: Vec3, n: Vec3) -> Lit {
        const RAYS: usize = 56;
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let (mut sum, mut lead, mut out) = (Vec3::ZERO, Vec3::ZERO, 0f32);
        for i in 0..RAYS {
            let r = ((i as f32 + 0.5) / RAYS as f32).sqrt();
            let a = i as f32 * 2.399963;
            let d = (u * (r * a.cos()) + v * (r * a.sin()) + n * (1. - r * r).max(0.).sqrt()).normalize();
            let o = p + n * 0.012;
            let mut best = (f32::MAX, None);
            for s in &self.shade {
                let k = d.dot(s.n);
                if k.abs() < 1e-5 {
                    continue;
                }
                let t = (s.o - o).dot(s.n) / k;
                if t <= 0.004 || t >= best.0 {
                    continue;
                }
                let q = o + d * t - s.o;
                let (a, b) = (q.dot(s.u) / s.u.length_squared(), q.dot(s.v) / s.v.length_squared());
                if (-0.001..=1.001).contains(&a) && (-0.001..=1.001).contains(&b) {
                    best = (t, Some(s));
                }
            }
            let c = match best.1 {
                Some(s) if s.lamp => s.colour * 3.4,
                Some(s) => {
                    let q = o + d * best.0;
                    s.colour * (0.36 + 0.16 * (q.z / 2.).clamp(0., 1.))
                }
                None => {
                    out += 1.;
                    continue;
                }
            };
            sum += c;
            if best.1.is_some_and(|s| s.lamp) { lead += d * c.dot(vec3(0.3, 0.6, 0.1)) }
        }
        let k = 1. / RAYS as f32;
        Lit { sum: (sum * k).extend(out * k * 0.75), from: lead * k }
    }
    fn mesh(&self, atlas: &Atlas) -> Mesh {
        // Big faces are cut up, so that light can vary across them.
        let mut cut: Vec<([Vec3; 4], [Vec3; 4], [Vec2; 4], &Q)> = Vec::new();
        for q in &self.q {
            let (l, h) = ((q.p[1] - q.p[0]).length().max((q.p[2] - q.p[3]).length()), (q.p[3] - q.p[0]).length().max((q.p[2] - q.p[1]).length()));
            let plain = !q.inside || matches!(q.mat, mat::WINDOW | mat::GLASS | mat::LAMP | mat::SCREEN | mat::POSTER) || q.p[2] == q.p[3];
            let (nu, nv) = if plain { (1, 1) } else { ((l / 0.32).ceil().max(1.) as i32, (h / 0.32).ceil().max(1.) as i32) };
            let mix3 = |c: &[Vec3; 4], a: f32, b: f32| c[0].lerp(c[1], a).lerp(c[3].lerp(c[2], a), b);
            let mix2 = |c: &[Vec2; 4], a: f32, b: f32| c[0].lerp(c[1], a).lerp(c[3].lerp(c[2], a), b);
            for i in 0..nu {
                for j in 0..nv {
                    let k = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| (i as f32 / nu as f32, j as f32 / nv as f32));
                    cut.push((k.map(|(a, b)| mix3(&q.p, a, b)), k.map(|(a, b)| mix3(&q.n, a, b).normalize_or(q.n[0])), k.map(|(a, b)| mix2(&q.uv, a, b)), q));
                }
            }
        }
        let key = |p: Vec3, n: Vec3| ((p * 500.).round().as_ivec3(), (n * 20.).round().as_ivec3());
        let mut spots: HashMap<_, (Vec3, Vec3)> = HashMap::new();
        for (p, n, _, q) in &cut {
            if q.inside {
                for i in 0..4 { spots.entry(key(p[i], n[i])).or_insert((p[i], n[i])); }
            }
        }
        let spots: Vec<_> = spots.into_iter().collect();
        let mut lit = HashMap::with_capacity(spots.len());
        std::thread::scope(|t| {
            let work: Vec<_> = spots.chunks(spots.len().div_ceil(4).max(1)).map(|part| t.spawn(move || part.iter().map(|(k, (p, n))| (*k, self.gather(*p, *n))).collect::<Vec<_>>())).collect();
            for w in work { lit.extend(w.join().expect("light in a car")) }
        });
        let mut m = Mesh::default();
        for (p, n, uv, q) in &cut {
            let base = m.vertices.len() as u32;
            for i in 0..4 {
                let l = if q.inside { lit[&key(p[i], n[i])] } else {
                    let low = ((p[i].z + 1.1) / 1.1).clamp(0.12, 1.);
                    Lit { sum: vec4(0., 0., 0., low), from: Vec3::Z * 0.1 }
                };
                m.vertices.push(Vertex { edge: rim(q.colour, q.uv[2], 2.5, -1.), ..vertex(p[i], n[i], uv[i], q.colour, q.mat, &l, q.code) });
            }
            let to = if matches!(q.mat, mat::WINDOW | mat::GLASS) { &mut m.clear } else { &mut m.indices };
            to.extend([base, base + 1, base + 2]);
            if p[2] != p[3] { to.extend([base, base + 2, base + 3]) }
        }
        for q in self.q.iter().filter(|q| q.mat == mat::POSTER) {
            bill(&mut m, atlas, q.p, q.colour);
        }
        m
    }
}
/// One car. `cab` puts a driver's end with its lights at +x (white) or -x (red).
/// `stops` are written along the line diagram over the doors.
pub fn car(kind: Type, cab: i8, line: &str, stops: &[String], to: &str, atlas: &Atlas) -> Mesh {
    static MADE: Mutex<Vec<((Type, i8), Arc<Mesh>)>> = Mutex::new(Vec::new());
    let known = MADE.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|m| m.0 == (kind, cab)).map(|m| m.1.clone());
    let shell = known.unwrap_or_else(|| {
        let made = Arc::new(shell(kind, cab).mesh(atlas));
        MADE.lock().unwrap_or_else(|e| e.into_inner()).push(((kind, cab), made.clone()));
        made
    });
    let mut m = Mesh { vertices: shell.vertices.clone(), indices: shell.indices.clone(), clear: shell.clear.clone() };
    diagram(&mut m, kind.doors(), line, stops, atlas);
    if cab != 0 {
        // Where it goes, in red dots behind the windscreen's top.
        let f = cab as f32;
        let em = 0.19f32.min(1.5 / atlas.width(to).max(1.));
        let right = Vec3::Y * f;
        let n = Vec3::X * f;
        write(&mut m, atlas, to, vec3(f * (BODY + 0.335), 0., 2.0) - right * atlas.width(to) * em * 0.5, right, n, em, 0xff3a22);
    }
    // The same over the doors at the car's ends.
    for f in [-1f32, 1.] {
        let x = f * (if cab as f32 * f > 0. { BODY - 1.75 } else { BODY - 0.05 } - 0.05);
        let em = 0.1f32.min(0.8 / atlas.width(to).max(0.5));
        let right = Vec3::Y * f;
        write(&mut m, atlas, to, vec3(x, 0., 2.045) - right * atlas.width(to) * em * 0.5, right, -Vec3::X * f, em, 0xff3a22);
    }
    m
}
fn shell(kind: Type, cab: i8) -> Shape {
    let l = match kind {
        Type::Rebuilt => Look { body: 0xcfd1cf, pillar: 0xcfd1cf, stripe: 0xb3181f, door: 0xb8161d, door_in: 0xb3151b, inner: 0xe0dccf, ceiling: 0xc9c7be, floor: 0x44463f, seat: 0x4d2c3b, shell: 0xcfcec8, pole: 0xc8201a },
        Type::M1 => Look { body: 0xa9afb3, pillar: 0x1d2023, stripe: 0xc0201c, door: 0x33383c, door_in: 0x25282b, inner: 0xe6e3dc, ceiling: 0x5c5e60, floor: 0x7f715a, seat: 0xb8281a, shell: 0xe2e0da, pole: 0xd8431c },
    };
    let mut k = Shape::default();
    let doors = kind.doors();
    let cab_wall = BODY - 1.75;
    let c = cab as f32;
    // How far the passengers' room reaches.
    let room = [if cab < 0 { -cab_wall } else { -BODY + 0.05 }, if cab > 0 { cab_wall } else { BODY - 0.05 }];
    let (win_z, door_z) = match kind { Type::Rebuilt => ([0.8, 1.62], [0.78, 1.72]), Type::M1 => ([0.72, 1.72], [0.34, 1.82]) };
    let mut id = 40u32;
    for side in [-1f32, 1.] {
        let first = if side > 0. { 1i8 } else { 3 };
        for (no, (a, b)) in bays(kind).into_iter().enumerate() {
            let last = no == doors.len();
            let ends = (no == 0, last);
            let (a, b) = (if ends.0 { -BODY } else { a }, if ends.1 { BODY } else { b });
            let in_cab = cab != 0 && (if c > 0. { ends.1 } else { ends.0 });
            // Glass: one window in the middle of the older cars' walls, a row of big ones in the M1.
            let edge = match kind { Type::Rebuilt => 0.78, Type::M1 => 0.5 };
            let (lo, hi) = (a + if ends.0 { 0.5 } else { edge }, b - if ends.1 { 0.5 } else { edge });
            let count = if kind == Type::M1 && hi - lo > 3. { 3 } else { 1 };
            let step = (hi - lo) / count as f32;
            for inside in [false, true] {
                let w = Wall { side, inside, code: 0 };
                let colour = if inside { l.inner } else { l.body };
                k.band(w, [a, b], [if inside { 0. } else { -0.55 }, win_z[0] - 0.06], mat::BODY, colour);
                k.band(w, [a, b], [win_z[1] + 0.06, if inside { 1.98 } else { 1.95 }], mat::BODY, colour);
                for i in 0..count {
                    let x = [lo + step * i as f32, lo + step * (i + 1) as f32];
                    let g = Pane { x: [x[0] + if i > 0 { 0.05 } else { 0. }, x[1] - if i + 1 < count { 0.05 } else { 0. }], z: win_z, r: 0.09 };
                    let x = [if i == 0 { a } else { x[0] }, if i + 1 == count { b } else { x[1] }];
                    k.windowed(w, x, [win_z[0] - 0.06, win_z[1] + 0.06], g, if inside { colour } else { l.pillar });
                }
            }
            for i in 0..count {
                let x = [lo + step * i as f32 + if i > 0 { 0.05 } else { 0. }, lo + step * (i + 1) as f32 - if i + 1 < count { 0.05 } else { 0. }];
                if kind == Type::Rebuilt && !in_cab {
                    // The upper part tips open: a bar across the glass.
                    for inside in [false, true] {
                        k.band(Wall { side, inside, code: 0 }, [x[0] + 0.02, x[1] - 0.02], [1.36, 1.385], mat::STEEL, 0x8d9294);
                    }
                }
            }
            // Coloured lines along the outside.
            let skin = Wall { side, inside: false, code: 0 };
            let mut line = |z: [f32; 2], colour: u32| {
                let p = [vec2(a, z[0]), vec2(b, z[0]), vec2(b, z[1]), vec2(a, z[1])].map(|p| skin.at(p.x, p.y, 0.003));
                let o = if side < 0. { [0, 1, 2, 3] } else { [1, 0, 3, 2] };
                k.face(o.map(|i| p[i].0), o.map(|i| p[i].1), [Vec2::ZERO; 4], mat::BODY, colour, false, 0);
            };
            match kind {
                Type::Rebuilt => { line([0.52, 0.64], l.stripe); line([-0.12, -0.04], l.stripe); }
                Type::M1 => { line([0.3, 0.42], l.stripe); line([1.79, 1.82], 0x5a5f62); }
            }
            if in_cab {
                continue;
            }
            // Pictures on the walls between windows and doors.
            if kind == Type::Rebuilt {
                for (x, on) in [(a + 0.4, !ends.0), (b - 0.4, !ends.1)] {
                    if on {
                        let (p, n) = Wall { side, inside: true, code: 0 }.at(x, 1.27, 0.);
                        let right = Vec3::Z.cross(n).normalize();
                        id = id.wrapping_mul(7919) & 0xffff | 0x10;
                        k.poster(p, right, n.cross(right), vec2(0.48, 0.66), id << 8);
                    }
                }
            } else {
                // Steel casings of the doors.
                for (x, on) in [([a, a + 0.24], !ends.0), ([b - 0.24, b], !ends.1)] {
                    if on {
                        let y = side * 1.18;
                        k.block(vec3(x[0], y.min(side * 1.29), 0.), vec3(x[1], y.max(side * 1.29), 1.97), mat::STEEL, 0x94999b, true, 0);
                    }
                }
            }
            // Plates on the coving over the windows.
            let mid = (a + b) * 0.5;
            if b - a > 2.4 {
                let right = Vec3::X * side;
                let up = vec3(0., -side * 0.295, 0.21).normalize();
                for x in [mid - 0.62, mid + 0.62] {
                    k.poster(vec3(x, side * 1.07, 2.055), right, up, vec2(0.92, 0.22), (id ^ 0x5a3) << 8);
                }
            }
        }
        for &d in doors {
            for (leaf, code) in [(-1f32, first + 1), (1., first)] {
                let (a, b) = if leaf < 0. { (d - DOOR, d - 0.004) } else { (d + 0.004, d + DOOR) };
                for inside in [false, true] {
                    let w = Wall { side, inside, code };
                    let g = Pane { x: [a + 0.1, b - 0.1], z: door_z, r: 0.08 };
                    if inside && kind == Type::Rebuilt {
                        for (z, colour) in [([-0.02, 0.16], l.inner), ([0.16, 0.27], l.door_in), ([0.27, 0.42], l.inner), ([0.42, 0.53], l.door_in), ([0.53, 0.66], l.inner)] {
                            k.band(w, [a, b], z, mat::BODY, colour);
                        }
                        k.windowed(w, [a, b], [0.66, 1.95], g, l.door_in);
                    } else {
                        k.windowed(w, [a, b], [-0.02, 1.95], g, if inside { l.door_in } else { l.door });
                    }
                }
                let edge = if leaf < 0. { b } else { a };
                for (x, f) in [(edge, leaf), (if leaf < 0. { a } else { b }, -leaf)] {
                    let q = [vec3(x, side * (SIDE - THICK), -0.02), vec3(x, side * SIDE, -0.02), vec3(x, side * (SIDE - 0.075), 1.95), vec3(x, side * (SIDE - THICK - 0.075), 1.95)];
                    k.quad(if f * side > 0. { [q[1], q[0], q[3], q[2]] } else { q }, mat::RUBBER, 0x141516, true, code);
                }
            }
            for (x, f) in [(d - DOOR, 1f32), (d + DOOR, -1.)] {
                let q = [vec3(x, side * (SIDE - 0.09), 0.), vec3(x, side * SIDE, 0.), vec3(x, side * (SIDE - 0.07), 1.95), vec3(x, side * (SIDE - 0.16), 1.95)];
                k.quad(if f * side < 0. { q } else { [q[1], q[0], q[3], q[2]] }, mat::STEEL, 0x7c8082, true, 0);
            }
            k.block(vec3(d - DOOR, (side * 1.24).min(side * 1.375), -0.03), vec3(d + DOOR, (side * 1.24).max(side * 1.375), 0.004), mat::STEEL, 0x8f9496, false, 0);
            k.band(Wall { side, inside: false, code: 0 }, [d - DOOR, d + DOOR], [-0.55, -0.02], mat::BODY, l.body);
            // The case of the door's machinery, with its warning lamp.
            k.band(Wall { side, inside: true, code: 0 }, [d - DOOR, d + DOOR], [1.95, 1.98], mat::BODY, l.inner);
            k.block(vec3(d - 0.05, side * 1.2 - 0.02, 1.95), vec3(d + 0.05, side * 1.2 + 0.02, 1.985), mat::SCREEN, 0xb85a10, true, 0);
        }
        k.band(Wall { side, inside: false, code: 0 }, [-BODY, BODY], [1.95, 2.57], mat::BODY, 0x8f9496);
        // The slope between wall and ceiling, in panels.
        let (y0, y1) = (side * 1.2, side * 0.92);
        let mut x = -BODY;
        while x < BODY - 0.01 {
            let e = (x + BODY / 6.).min(BODY);
            let q = [vec3(x + 0.004, y0, 1.98), vec3(e - 0.004, y0, 1.98), vec3(e - 0.004, y1, 2.18), vec3(x + 0.004, y1, 2.18)];
            k.quad(if side > 0. { q } else { [q[1], q[0], q[3], q[2]] }, mat::BODY, l.inner, true, 0);
            x = e;
        }
        k.shade(vec3(-BODY, y0, 1.98), Vec3::X * 2. * BODY, vec3(0., y1 - y0, 0.2), l.inner, false);
        // Lamps: a row of diffusers along each side of the ceiling.
        let (ya, yb) = (side * 0.52, side * 0.78);
        let mut x = room[0] + 0.12;
        while x < room[1] - 0.3 {
            let e = (x + 1.22).min(room[1] - 0.12);
            let q = [vec3(x, yb, 2.150), vec3(e - 0.03, yb, 2.150), vec3(e - 0.03, ya, 2.135), vec3(x, ya, 2.135)];
            let q = if side > 0. { q } else { [q[1], q[0], q[3], q[2]] };
            k.face(q, [-Vec3::Z; 4], [vec2(0., 0.22), vec2(1., 0.22), vec2(1., 0.), vec2(0., 0.)], mat::LAMP, 0xf1f1f4, true, 0);
            k.shade(vec3(x, ya, 2.14), Vec3::X * (e - 0.03 - x), Vec3::Y * (yb - ya), 0xf4f2ee, true);
            x = e;
        }
        for (y, w) in [(ya, 0.03f32), (yb, 0.03)] {
            k.block(vec3(room[0], y - w * 0.5, 2.12), vec3(room[1], y + w * 0.5, 2.19), mat::BODY, l.inner, true, 0);
        }
        // Seats, screens and poles.
        for (no, (a, b)) in bays(kind).into_iter().enumerate() {
            let ends = (no == 0, no == doors.len());
            if cab != 0 && (if c > 0. { ends.1 } else { ends.0 }) {
                continue;
            }
            for (x, f, on) in [(a, 1f32, !ends.0), (b, -1., !ends.1)] {
                if !on {
                    continue;
                }
                let s = x + f * 0.2;
                let inner_y = if kind == Type::Rebuilt { 0.4 } else { 0.76 };
                for g in [-1f32, 1.] {
                    let q = [vec3(s, side * 1.27, 0.3), vec3(s, side * inner_y, 0.3), vec3(s, side * inner_y, 1.75), vec3(s, side * 1.27, 1.75)];
                    k.quad(if g * side > 0. { q } else { [q[1], q[0], q[3], q[2]] }, mat::GLASS, 0x9aa4a6, true, 0);
                }
                k.pole(vec3(s, side * inner_y, 0.), vec3(s, side * inner_y, 2.13), 0.018, l.pole);
                k.pole(vec3(s, side * inner_y, 0.86), vec3(s, side * 1.26, 0.86), 0.014, l.pole);
                if kind == Type::Rebuilt {
                    for y in [0.63f32, 1.07] {
                        k.seat(vec3(s + f * 0.05, side * y, 0.), Vec3::X * f, &l, false);
                    }
                }
            }
            // The rail overhead, bent up to the ceiling at its ends.
            let y = side * if kind == Type::Rebuilt { 0.4 } else { 0.76 };
            let (ra, rb) = (if ends.0 { a + 0.3 } else { a + 0.45 }, if ends.1 { b - 0.3 } else { b - 0.45 });
            if rb - ra > 0.6 {
                k.tube(&[vec3(ra, y, 2.15), vec3(ra, y, 1.9), vec3(rb, y, 1.9), vec3(rb, y, 2.15)], 0.016, l.pole);
            }
            if kind == Type::M1 {
                let (sa, sb) = (a + if ends.0 { 0.1 } else { 0.32 }, b - if ends.1 { 0.1 } else { 0.32 });
                let n = ((sb - sa) / 0.47).floor().max(1.);
                let step = (sb - sa) / n;
                for i in 0..n as i32 {
                    k.seat(vec3(sa + step * (i as f32 + 0.5), side * 1.27, 0.), Vec3::Y * -side, &l, true);
                }
                if rb - ra > 3. {
                    let x = (a + b) * 0.5;
                    k.tube(&[vec3(x, side * 0.8, 2.13), vec3(x, side * 0.8, 0.36), vec3(x, side * 1.0, 0.3)], 0.017, l.pole);
                }
            }
        }
    }
    if kind == Type::Rebuilt {
        // Forked poles in the middle, one opposite every pair of doors.
        for &d in doors {
            k.pole(Vec3::X * d, vec3(d, 0., 0.72), 0.02, l.pole);
            for f in [-1f32, 1.] {
                k.tube(&[vec3(d, 0., 0.7), vec3(d + f * 0.11, 0., 0.86), vec3(d + f * 0.11, 0., 2.15)], 0.018, l.pole);
            }
        }
    }
    k.quad([vec3(-BODY, -1.28, 0.), vec3(BODY, -1.28, 0.), vec3(BODY, 1.28, 0.), vec3(-BODY, 1.28, 0.)], mat::SEAT, l.floor, true, 0);
    k.shade(vec3(-BODY, -1.3, 0.), Vec3::X * 2. * BODY, Vec3::Y * 2.6, l.floor, false);
    // The middle of the ceiling hangs a little lower; louvres in the M1.
    let (m, z) = (if kind == Type::M1 { mat::BARS } else { mat::BODY }, 2.13);
    let mut x = room[0];
    while x < room[1] - 0.01 {
        let e = (x + 1.56).min(room[1]);
        let p = [vec3(x + 0.003, 0.5, z), vec3(e - 0.003, 0.5, z), vec3(e - 0.003, -0.5, z), vec3(x + 0.003, -0.5, z)];
        k.face(p, [-Vec3::Z; 4], p.map(|p| vec2(p.x, p.y + 1.)), m, l.ceiling, true, 0);
        x = e;
    }
    k.quad([vec3(-BODY, 0.93, 2.19), vec3(BODY, 0.93, 2.19), vec3(BODY, -0.93, 2.19), vec3(-BODY, -0.93, 2.19)], mat::BODY, 0x8a887f, true, 0);
    k.shade(vec3(-BODY, -0.93, 2.16), Vec3::X * 2. * BODY, Vec3::Y * 1.86, l.ceiling, false);
    for (x, f, own) in [(room[0], 1f32, false), (room[1], -1., false), (-BODY, -1., true), (BODY, 1., true)] {
        if own && c * x > 0. {
            continue;
        }
        let (colour, inside) = if own { (l.body, false) } else { (l.inner, true) };
        let mut wall = |y: [f32; 2], z: [f32; 2], mat: u8, colour: u32| {
            let q = [vec3(x, y[0], z[0]), vec3(x, y[1], z[0]), vec3(x, y[1], z[1]), vec3(x, y[0], z[1])];
            k.quad(if f > 0. { q } else { [q[1], q[0], q[3], q[2]] }, mat, colour, inside, 0);
        };
        let low = if own { -0.55 } else { 0. };
        wall([-1.28, -0.34], [low, 1.98], mat::BODY, colour);
        wall([0.34, 1.28], [low, 1.98], mat::BODY, colour);
        wall([-0.34, 0.34], [low, 0.95], mat::BODY, if own { colour } else { 0xcfcbbf });
        wall([-0.34, -0.24], [0.95, 1.7], mat::BODY, colour);
        wall([0.24, 0.34], [0.95, 1.7], mat::BODY, colour);
        wall([-0.34, 0.34], [1.7, 1.98], mat::BODY, colour);
        wall([-0.24, 0.24], [0.95, 1.7], mat::WINDOW, 0x0a0c0e);
        wall([-1.2, 1.2], [1.98, 2.2], mat::BODY, colour);
        if own {
            wall([-0.95, 0.95], [2.2, 2.42], mat::BODY, colour);
        } else {
            k.shade(vec3(x, -1.3, 0.), Vec3::Y * 2.6, Vec3::Z * 2.2, l.inner, false);
            // The door's outline and handle, the display above it, pictures beside.
            let o = x + f * 0.004;
            for y in [-0.35f32, 0.35] {
                k.block(vec3(o.min(o + f * 0.012), y - 0.012, 0.), vec3(o.max(o + f * 0.012), y + 0.012, 1.93), mat::RUBBER, 0x55524a, true, 0);
            }
            k.block(vec3(o.min(o + f * 0.05), 0.24, 1.0), vec3(o.max(o + f * 0.05), 0.29, 1.12), mat::STEEL, 0x9da3a6, true, 0);
            k.block(vec3(o.min(o + f * 0.04), -0.5, 2.01), vec3(o.max(o + f * 0.04), 0.5, 2.12), mat::BODY, 0x0c0d0e, true, 0);
            for y in [-0.8f32, 0.8] {
                id = id.wrapping_mul(7919) & 0xffff | 0x21;
                k.poster(vec3(x, y, 1.42), Vec3::Y * f, Vec3::Z, vec2(0.5, 0.7), id << 8);
            }
        }
    }
    if cab != 0 {
        front(&mut k, c, kind);
    }
    under(&mut k);
    k
}
fn under(k: &mut Shape) {
    k.block(vec3(-BODY + 0.3, -1.15, -0.62), vec3(BODY - 0.3, 1.15, -0.5), mat::RUBBER, 0x1d1f21, false, 0);
    for (a, b) in [(-3.6, -1.4), (-0.9, 1.6), (2.1, 3.7)] {
        k.block(vec3(a, -1.12, -0.95), vec3(b, 1.12, -0.6), mat::PAINT, 0x24272a, false, 0);
    }
    for c in [-6.3f32, 6.3] {
        k.block(vec3(c - 1.45, -1.08, -0.82), vec3(c + 1.45, 1.08, -0.62), mat::PAINT, 0x2b2e31, false, 0);
        for w in [-1.05f32, 1.05] {
            for side in [-1f32, 1.] {
                for i in 0..14 {
                    let at = |j: i32| {
                        let (s, co) = (j as f32 * TAU / 14.).sin_cos();
                        vec3(c + w + co * 0.4, side * 0.78, -RAIL + 0.4 + s * 0.4)
                    };
                    let m = vec3(c + w, side * 0.78, -RAIL + 0.4);
                    let q = if side < 0. { [m, at(i), at(i + 1), at(i + 1)] } else { [m, at(i + 1), at(i), at(i)] };
                    k.face(q, [Vec3::Y * side; 4], [Vec2::ZERO; 4], mat::STEEL, 0x55595c, false, 0);
                    let (p, r) = (at(i), at(i + 1));
                    let t = Vec3::Y * 0.12;
                    k.quad([p - t, r - t, r + t, p + t], mat::STEEL, 0x7d8183, false, 0);
                }
            }
        }
    }
    for x in [-BODY, BODY] {
        k.block(vec3(x - 0.25, -0.12, -0.66), vec3(x + 0.25, 0.12, -0.42), mat::PAINT, 0x202326, false, 0);
    }
}
fn front(k: &mut Shape, f: f32, kind: Type) {
    // The face bulges in the middle and runs into the sides.
    let at = |t: f32, z: f32, d: f32, lift: f32| {
        let (w, _) = curve(z);
        vec3(f * (BODY + d * (1. - t.abs().powi(4)) + lift), t * w * f, z)
    };
    let mut pane = |t: [f32; 2], z: [f32; 2], d: [f32; 2], lift: f32, mat: u8, colour: u32| {
        const N: i32 = 12;
        for i in 0..N {
            let s = |i: i32| t[0] + (t[1] - t[0]) * i as f32 / N as f32;
            let p = [at(s(i), z[0], d[0], lift), at(s(i + 1), z[0], d[0], lift), at(s(i + 1), z[1], d[1], lift), at(s(i), z[1], d[1], lift)];
            let n = |t: f32| {
                let e = 0.01;
                let a = at((t + e).min(1.), z[0], d[0], 0.) - at((t - e).max(-1.), z[0], d[0], 0.);
                let b = at(t, z[1], d[1], 0.) - at(t, z[0], d[0], 0.);
                a.cross(b).normalize_or(Vec3::X * f)
            };
            let (a, b) = (n(s(i)), n(s(i + 1)));
            k.face(p, [a, b, b, a], p.map(|p| vec2(p.y, p.z)), mat, colour, false, 0);
        }
    };
    let (skin, dark) = if kind == Type::M1 { (0xb4babd, 0x0b0d0f) } else { (0xcfd1cf, 0x3c4144) };
    pane([-1., 1.], [-0.62, -0.1], [0.2, 0.3], 0., mat::BODY, skin);
    pane([-1., 1.], [-0.1, 0.32], [0.3, 0.34], 0., mat::BODY, skin);
    pane([-1., 1.], [0.32, 0.72], [0.34, 0.34], 0., mat::BODY, if kind == Type::M1 { 0x8f9699 } else { dark });
    pane([-1., 1.], [0.72, 1.86], [0.34, 0.3], 0., mat::BODY, if kind == Type::M1 { skin } else { dark });
    pane([-1., 1.], [1.86, 2.2], [0.3, 0.26], 0., mat::BODY, if kind == Type::M1 { skin } else { dark });
    pane([-1., 1.], [2.2, 2.42], [0.26, 0.14], 0., mat::BODY, skin);
    pane([-1., 1.], [2.42, 2.568], [0.14, 0.], 0., mat::BODY, 0x8f9496);
    // The windscreen and the sign behind its top.
    pane([-0.86, 0.86], [0.8, 1.86], [0.336, 0.3], 0.006, mat::BODY, 0x07090b);
    pane([-0.86, 0.86], [1.86, 2.18], [0.3, 0.264], 0.006, mat::BODY, 0x040506);
    pane([-0.88, 0.88], [0.775, 0.8], [0.34, 0.336], 0.01, mat::RUBBER, 0x141618);
    // Lights: white ones in front, red ones behind.
    for s in [-1f32, 1.] {
        for (y, wide, colour) in [(0.8f32, 0.12f32, if f > 0. { 0xffffff } else { 0xff2010 }), (0.55, 0.08, if f > 0. { 0xfff0d0 } else { 0x501010 })] {
            let t = s * y / 1.34;
            let c = at(t * f, 0.52, 0.34, 0.022);
            let (w, h) = (Vec3::Y * wide * f, Vec3::Z * 0.07);
            k.block(vec3(c.x.min(c.x - f * 0.12), c.y - wide - 0.02, 0.43), vec3(c.x.max(c.x - f * 0.12) - 0.004 * f.max(0.), c.y + wide + 0.02, 0.61), mat::PAINT, 0x15181a, false, 0);
            k.face([c - w - h, c + w - h, c + w + h, c - w + h].map(|p| p + Vec3::X * f * 0.004), [Vec3::X * f; 4], [vec2(0., 0.03), vec2(1., 0.03), vec2(1., 0.19), vec2(0., 0.19)], mat::LAMP, colour, false, 0);
        }
        // Mirrors on their arms.
        let x = f * (BODY + 0.18);
        k.block(vec3(x - 0.09, s * 1.42 - 0.05, 1.3), vec3(x + 0.09, s * 1.42 + 0.05, 1.78), mat::RUBBER, 0x101214, false, 0);
        k.block(vec3(x - 0.02, (s * 1.2).min(s * 1.42), 1.74), vec3(x + 0.02, (s * 1.2).max(s * 1.42), 1.78), mat::RUBBER, 0x101214, false, 0);
    }
    // The winged M.
    let colour = if kind == Type::M1 { 0xc4241c } else { 0xe8e8e4 };
    let o = vec3(f * (BODY + 0.352), 0., 0.62);
    let (r, u) = (Vec3::Y * f, Vec3::Z);
    for s in [-1f32, 1.] {
        for (p, q) in [((0.13f32, 0.045f32), (0.03, 0.045)), ((0.105, 0.012), (0.035, 0.012))] {
            let w = [o + r * p.0 * s + u * p.1, o + r * q.0 * s + u * q.1, o + r * (q.0 + 0.012) * s + u * (q.1 - 0.022), o + r * (p.0 - 0.02) * s + u * (p.1 - 0.022)];
            k.quad(if s < 0. { w } else { [w[1], w[0], w[3], w[2]] }, mat::PAINT, colour, false, 0);
        }
        let w = [o + r * 0.026 * s + u * 0.05, o + r * 0.012 * s + u * 0.05, o + r * 0.0 * s - u * 0.05, o + r * 0.012 * s - u * 0.05];
        k.quad(if s < 0. { w } else { [w[1], w[0], w[3], w[2]] }, mat::PAINT, colour, false, 0);
    }
    // One wiper at rest.
    let (a, b) = (vec3(f * (BODY + 0.35), 0.1 * f, 0.82), vec3(f * (BODY + 0.33), -0.5 * f, 1.3));
    let side = (b - a).cross(Vec3::X * f).normalize() * 0.012;
    k.quad([a - side, a + side, b + side, b - side], mat::RUBBER, 0x050607, false, 0);
    let _ = PI;
}
/// The line with its stops, over the doors on both sides.
fn diagram(m: &mut Mesh, doors: &[f32], line: &str, stops: &[String], atlas: &Atlas) {
    if stops.len() < 2 {
        return;
    }
    let colour = line_colour(line);
    let light = Lit { sum: vec4(0.55, 0.55, 0.54, 0.05), from: Vec3::Z * 0.2 };
    for side in [-1f32, 1.] {
        for &d in doors {
            // On the coving, tilted towards the reader.
            let right = Vec3::X * side;
            let up = vec3(0., -side * 0.28, 0.2).normalize();
            let n = right.cross(up).normalize();
            let mid = vec3(d, side * 1.06, 2.08) + n * 0.008;
            let (w, h) = (1.05f32, 0.15f32);
            let at = |x: f32, y: f32, o: f32| mid + right * x + up * y + n * o;
            let mut plate = |x: [f32; 2], y: [f32; 2], o: f32, colour: u32, mt: u8, uv: [f32; 2]| {
                let base = m.vertices.len() as u32;
                for (p, t) in [(at(x[0], y[0], o), vec2(uv[0], uv[0])), (at(x[1], y[0], o), vec2(uv[1], uv[0])), (at(x[1], y[1], o), vec2(uv[1], uv[1])), (at(x[0], y[1], o), vec2(uv[0], uv[1]))] {
                    m.vertices.push(vertex(p, n, t, colour, mt, &light, 0));
                }
                m.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            };
            plate([-w - 0.012, w + 0.012], [-h - 0.012, h + 0.012], -0.002, 0x9ca1a3, mat::STEEL, [0., 0.1]);
            plate([-w, w], [-h, h], 0., 0xf0f0ec, mat::PLASTER, [0., 0.1]);
            plate([-w + 0.05, w - 0.12], [-0.115, -0.098], 0.002, colour, mat::PAINT, [0., 0.1]);
            let step = (2. * w - 0.22) / (stops.len() - 1) as f32;
            for i in 0..stops.len() {
                let x = -w + 0.06 + step * i as f32;
                plate([x - 0.014, x + 0.014], [-0.12, -0.092], 0.004, 0x202428, mat::ROUNDEL, [-1., 1.]);
            }
            for (i, s) in stops.iter().enumerate() {
                let x = -w + 0.06 + step * i as f32;
                // Names climb away from their dots.
                let lean = (right * 0.62 + up * 0.78).normalize();
                let em = 0.036f32.min(0.27 / atlas.width(s).max(0.1));
                write(m, atlas, s, at(x - 0.002, -0.075, 0.005), lean, n, em, 0x15181c);
            }
        }
    }
}
