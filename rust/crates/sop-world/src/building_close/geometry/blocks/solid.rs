//! Shapes the façade blocks are made of. Wall metres: x along the wall to the
//! right as seen from the street, y up, z out of the plaster. Faces wind
//! counter-clockwise as seen from the street.
use super::super::kit::Face;
use super::*;

pub const STUCCO: i32 = 3;
pub const PLASTER: i32 = 0;
pub const REVEAL: i32 = 2;
/// Bare stone, in the steps' granite or a sandstone.
pub const STONE: i32 = 4;
pub const PAINT: i32 = 11;
pub const IRON: i32 = 8;
pub const GLASS: i32 = 16;

/// What native_paint.wgsl reads in the finish of a joiner's work: varnish instead of
/// paint, and grain that runs level, as in every rail.
const VARNISH: f64 = 5.;
const LEVEL: f64 = 0.25;
/// Windows of white plastic, which neither flake nor show grain.
const PLASTIC: f64 = 13.;
/// The same place for painted or bare sheet metal.
const SHEET: f64 = 9.;
fn runs_level(points: &[P]) -> bool {
    let span = |v: fn(&P) -> f64| {
        let (lo, hi) = points.iter().map(v).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        hi - lo
    };
    span(|p| p.x) > span(|p| p.y)
}

/// The faces, and the boxes they shade the wall from.
#[derive(Default)]
///
/// The third is how high above the pavement y begins. Nobody comes closer to the
/// upper floors than the pavement, so mouldings there lose the points that would
/// move them by less than a pixel.
pub struct Faces(pub Vec<Face>, pub Vec<relief::Caster>, pub f64);

type V2 = (f64, f64);
/// (y, z) for a course, (outward, z) for a surround.
pub type Profile<'a> = &'a [V];

/// The points of a line that lie further than `slack` from the simpler one.
fn thinned(p: Profile, slack: f64) -> Vec<V> {
    if slack <= 0. || p.len() < 3 {
        return p.to_vec();
    }
    let (a, b) = (p[0], p[p.len() - 1]);
    let (d, e) = (b[0] - a[0], b[1] - a[1]);
    let long = d.hypot(e);
    let off = |q: &V| {
        let (u, v) = (q[0] - a[0], q[1] - a[1]);
        if long < 1e-9 { u.hypot(v) } else { (u * e - v * d).abs() / long }
    };
    let (i, far) = (1..p.len() - 1).map(|i| (i, off(&p[i]))).fold((0, 0.), |m, v| if v.1 > m.1 { v } else { m });
    if far <= slack {
        return vec![a, b];
    }
    let mut line = thinned(&p[..=i], slack);
    line.pop();
    line.extend(thinned(&p[i..], slack));
    line
}
/// How many sides keep a round shape within `slack` of its circle.
fn sided(sides: usize, radius: f64, slack: f64) -> usize {
    if slack <= 0. || radius <= 0. {
        return sides;
    }
    let turn = (1. - slack / radius).max(0.5).acos();
    let need = ((std::f64::consts::PI / turn / 2.).ceil() * 2.) as usize;
    need.max(6).min(sides)
}

impl Faces {
    /// For a cell of an upper floor, whose y begins at that floor.
    pub fn from_row(row: usize, storey: f64) -> Self {
        Self(Vec::new(), Vec::new(), if row == 0 { 0. } else { 3.8 + (row - 1) as f64 * storey })
    }
    /// Half a pixel for somebody across the pavement from a part at `y`.
    fn slack(&self, y: f64) -> f64 {
        let up = self.2 + y - 5.;
        if up <= 0. { 0. } else { 0.0006 * (up + 3.3).hypot(3.) }
    }
    pub fn push(&mut self, points: Vec<P>, kind: i32, ao: f64) {
        self.0.push(Face {
            points,
            layer: 0,
            kind,
            ao,
            paint: None,
            finish: None,
        });
    }
    pub fn quad(&mut self, p: [P; 4], kind: i32, ao: f64) {
        self.push(p.to_vec(), kind, ao);
    }
    pub fn painted(&mut self, from: usize, paint: [f64; 3]) {
        for f in &mut self.0[from..] {
            if f.kind == PAINT {
                f.paint = Some(paint);
                f.finish = Some(if runs_level(&f.points) { LEVEL } else { 0. });
            }
        }
    }
    /// The same for folded sheet metal.
    pub fn sheet(&mut self, from: usize, paint: [f64; 3]) {
        self.painted(from, paint);
        for f in self.0[from..].iter_mut().filter(|f| f.kind == PAINT) {
            f.points.iter_mut().for_each(|p| p.code = Some([1000., SHEET]));
        }
    }
    /// Turns the paint of the faces from `from` on into varnish.
    pub fn varnished(&mut self, from: usize) {
        for f in &mut self.0[from..] {
            if f.kind == PAINT {
                f.finish = f.finish.map(|v| v + VARNISH);
            }
        }
    }
    /// The same into plastic.
    pub fn plastic(&mut self, from: usize) {
        for f in self.0[from..].iter_mut().filter(|f| f.kind == PAINT) {
            f.finish = f.finish.map(|v| v + PLASTIC);
        }
    }
    /// A flat rectangle parallel to the wall.
    pub fn flat(&mut self, [l, b, r, t]: [f64; 4], z: f64, kind: i32, ao: f64) {
        self.quad(
            [
                P::new(l, b, z),
                P::new(r, b, z),
                P::new(r, t, z),
                P::new(l, t, z),
            ],
            kind,
            ao,
        );
    }
    /// A block standing out from `back` to `front`; no back face.
    pub fn block(&mut self, [l, b, r, t]: [f64; 4], back: f64, front: f64, kind: i32) {
        if kind == STUCCO && front - back > 0.02 {
            self.cast_box([l, b, r, t], front);
        }
        self.flat([l, b, r, t], front, kind, 1.);
        for (a, c, ao) in [
            ([l, b], [r, b], 0.66),
            ([r, b], [r, t], 0.88),
            ([r, t], [l, t], 1.),
            ([l, t], [l, b], 0.88),
        ] {
            self.quad(
                [
                    P::new(a[0], a[1], back),
                    P::new(c[0], c[1], back),
                    P::new(c[0], c[1], front),
                    P::new(a[0], a[1], front),
                ],
                kind,
                ao,
            );
        }
    }
    /// An upright or level bar of joinery with its long front edges taken off.
    pub fn post(&mut self, [l, b, r, t]: [f64; 4], back: f64, front: f64, cut: f64) {
        let c = cut.min((r - l).min(t - b) * 0.3);
        if self.slack(b) > c * 0.5 {
            return self.block([l, b, r, t], back, front, PAINT);
        }
        self.flat([l + c, b + c, r - c, t - c], front, PAINT, 1.);
        let o = [[l, b], [r, b], [r, t], [l, t]];
        let i = [[l + c, b + c], [r - c, b + c], [r - c, t - c], [l + c, t - c]];
        for k in 0..4 {
            let n = (k + 1) % 4;
            let ao = [0.8, 0.95, 1., 0.95][k];
            let z = front - c;
            self.quad([P::new(o[k][0], o[k][1], z), P::new(o[n][0], o[n][1], z), P::new(i[n][0], i[n][1], front), P::new(i[k][0], i[k][1], front)], PAINT, ao);
            self.quad([P::new(o[k][0], o[k][1], back), P::new(o[n][0], o[n][1], back), P::new(o[n][0], o[n][1], z), P::new(o[k][0], o[k][1], z)], PAINT, ao * 0.8);
        }
    }
    /// A block with its front edges cut at 45 degrees, as rusticated stones have.
    pub fn stone(&mut self, [l, b, r, t]: [f64; 4], front: f64, cut: f64, kind: i32) {
        if kind == STUCCO {
            self.cast_box([l + cut * 0.5, b + cut * 0.5, r - cut * 0.5, t - cut * 0.5], front);
        }
        let inner = [l + cut, b + cut, r - cut, t - cut];
        self.flat(inner, front, kind, 1.);
        let [x, y, u, v] = inner;
        for (a, c, d, e, ao) in [
            ([l, b], [r, b], [u, y], [x, y], 0.74),
            ([r, b], [r, t], [u, v], [u, y], 0.9),
            ([r, t], [l, t], [x, v], [u, v], 1.),
            ([l, t], [l, b], [x, y], [x, v], 0.9),
        ] {
            self.quad(
                [
                    P::new(a[0], a[1], 0.),
                    P::new(c[0], c[1], 0.),
                    P::new(d[0], d[1], front),
                    P::new(e[0], e[1], front),
                ],
                kind,
                ao,
            );
        }
    }
    fn slope(a: V, b: V) -> f64 {
        let (dy, dz) = (b[0] - a[0], b[1] - a[1]);
        let out = dz / dy.hypot(dz).max(1e-9);
        if out > 0. { 1. - 0.34 * out } else { 1. }
    }
    /// A moulding along the wall, its (y, z) profile from the bottom up. With
    /// `returned` the ends turn back to the wall as far as the profile stands out.
    pub fn moulding(&mut self, p: Profile, x0: f64, x1: f64, returned: bool, kind: i32) {
        let k = if returned { 1. } else { 0. };
        // The ends run back to the wall, or to the deepest point of a recessed part.
        let back = p.iter().map(|q| q[1]).fold(0., f64::min);
        let back = if p.iter().all(|q| q[1] < 0.) || back < 0. { back } else { 0. };
        if kind == STUCCO {
            self.cast_profile(p, [x0, x1], k, 0.);
        }
        let p = &thinned(p, self.slack(p[0][0]));
        for i in 1..p.len() {
            let ([y, z], [h, d]) = (p[i - 1], p[i]);
            let ao = Self::slope(p[i - 1], p[i]);
            self.quad(
                [
                    P::new(x0 - k * z, y, z),
                    P::new(x1 + k * z, y, z),
                    P::new(x1 + k * d, h, d),
                    P::new(x0 - k * d, h, d),
                ],
                kind,
                ao,
            );
            if h > y + 1e-6 {
                let l = [
                    P::new(x0 - k * z, y, back),
                    P::new(x0 - k * z, y, z),
                    P::new(x0 - k * d, h, d),
                    P::new(x0 - k * d, h, back),
                ];
                let r = [
                    P::new(x1 + k * d, h, back),
                    P::new(x1 + k * d, h, d),
                    P::new(x1 + k * z, y, z),
                    P::new(x1 + k * z, y, back),
                ];
                self.quad(l, kind, ao * 0.9);
                self.quad(r, kind, ao * 0.9);
            }
        }
    }
    /// The bent sheet that keeps rain off a ledge whose top edge is at `y`, `z`:
    /// it falls away from the wall and turns down over the front in a drip.
    pub fn flashing(&mut self, y: f64, z: f64, x0: f64, x1: f64) {
        let from = self.0.len();
        let (x0, x1, d) = (x0 - 0.008, x1 + 0.008, z + 0.014);
        let line = [[y + 0.026, 0.001], [y + 0.004, d], [y - 0.018, d + 0.002], [y - 0.022, d - 0.006]];
        for i in 1..line.len() {
            let ([a, u], [b, v]) = (line[i - 1], line[i]);
            self.quad([P::new(x0, b, v), P::new(x1, b, v), P::new(x1, a, u), P::new(x0, a, u)], PAINT, if i == 3 { 0.4 } else { 1. });
        }
        for (x, flip) in [(x0, false), (x1, true)] {
            let mut p = [P::new(x, y - 0.018, 0.), P::new(x, y - 0.018, d), P::new(x, y + 0.004, d), P::new(x, y + 0.026, 0.)];
            if flip {
                p.reverse();
            }
            self.quad(p, PAINT, 0.85);
        }
        // Standing seams every couple of metres.
        let n = ((x1 - x0) / 1.9).round() as usize;
        for i in 1..n {
            let x = x0 + (x1 - x0) * i as f64 / n as f64;
            self.quad([P::new(x - 0.006, y - 0.019, d + 0.004), P::new(x + 0.006, y - 0.019, d + 0.004), P::new(x + 0.006, y + 0.010, d + 0.004), P::new(x - 0.006, y + 0.010, d + 0.004)], PAINT, 1.);
        }
        self.sheet(from, color(0x6e6a62));
    }
    /// A moulding following a line of (x, y) points from left to right, as the
    /// raking cornices of a pediment do. The profile's y is measured upright.
    pub fn raking(&mut self, p: Profile, line: &[V], returned: bool, kind: i32) {
        self.cast_raking(p, line);
        let slack = self.slack(line[0][1]);
        let (p, line) = (&thinned(p, slack), &thinned(line, slack));
        let n = line.len();
        let at = |i: usize, q: V| {
            let mut a = line[i];
            if returned && (i == 0 || i == n - 1) {
                let b = line[if i == 0 { 1 } else { n - 2 }];
                let grade = (a[1] - b[1]) / (a[0] - b[0]);
                let dx = if i == 0 { -q[1] } else { q[1] };
                a = [a[0] + dx, a[1] + dx * grade];
            }
            P::new(a[0], a[1] + q[0], q[1])
        };
        for i in 1..p.len() {
            let ao = Self::slope(p[i - 1], p[i]);
            for j in 1..n {
                self.quad(
                    [
                        at(j - 1, p[i - 1]),
                        at(j, p[i - 1]),
                        at(j, p[i]),
                        at(j - 1, p[i]),
                    ],
                    kind,
                    ao,
                );
            }
            if p[i][0] > p[i - 1][0] + 1e-6 {
                for (j, flip) in [(0, false), (n - 1, true)] {
                    let (a, b) = (at(j, p[i - 1]), at(j, p[i]));
                    let mut q = [P { z: 0., ..a }, a, b, P { z: 0., ..b }];
                    if flip {
                        q.reverse();
                    }
                    self.quad(q, kind, ao * 0.9);
                }
            }
        }
    }
    /// The architrave round an opening: (outward, z) profile from the opening out,
    /// mitred at the head, its feet standing at `foot`.
    pub fn architrave(&mut self, p: Profile, [l, b, r, t]: [f64; 4], foot: f64, kind: i32) {
        let _ = b;
        let (wide, high) = p.iter().fold((0., 0.), |a: V2, q| (a.0.max(q[0]), a.1.max(q[1])));
        self.cast_box([l - wide, foot, r + wide, t + wide], high);
        let p = &thinned(p, self.slack(foot));
        for i in 1..p.len() {
            let ([o, z], [q, d]) = (p[i - 1], p[i]);
            let ao = if d > z { 0.93 } else { 0.86 };
            self.quad(
                [
                    P::new(l - q, foot, d),
                    P::new(l - o, foot, z),
                    P::new(l - o, t + o, z),
                    P::new(l - q, t + q, d),
                ],
                kind,
                if (d - z).abs() < 1e-6 { 1. } else { ao },
            );
            self.quad(
                [
                    P::new(r + o, foot, z),
                    P::new(r + q, foot, d),
                    P::new(r + q, t + q, d),
                    P::new(r + o, t + o, z),
                ],
                kind,
                if (d - z).abs() < 1e-6 { 1. } else { ao },
            );
            self.quad(
                [
                    P::new(l - o, t + o, z),
                    P::new(r + o, t + o, z),
                    P::new(r + q, t + q, d),
                    P::new(l - q, t + q, d),
                ],
                kind,
                if (d - z).abs() < 1e-6 { 1. } else { ao },
            );
        }
    }
    /// The sides and head of an opening, back to the joinery.
    pub fn reveal(&mut self, edge: &[V], front: f64, back: f64) {
        for i in 0..edge.len() {
            let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
            // Inside faces run the other way round from the opening's edge.
            self.quad(
                [
                    P::new(a[0], a[1], front),
                    P::new(b[0], b[1], front),
                    P::new(b[0], b[1], back),
                    P::new(a[0], a[1], back),
                ],
                REVEAL,
                0.95,
            );
        }
    }
    /// A scroll bracket, seen from the side as an S between `low` and `high`.
    pub fn console(&mut self, x: f64, width: f64, low: f64, high: f64, reach: f64, kind: i32) {
        let h = high - low;
        let side: [V; 9] = [
            [low, 0.004],
            [low + h * 0.03, reach * 0.30],
            [low + h * 0.14, reach * 0.40],
            [low + h * 0.27, reach * 0.34],
            [low + h * 0.42, reach * 0.42],
            [low + h * 0.60, reach * 0.72],
            [low + h * 0.76, reach * 0.95],
            [low + h * 0.90, reach],
            [high, reach * 0.96],
        ];
        self.moulding(&side, x - width * 0.5, x + width * 0.5, false, kind);
        // The raised rib down its face.
        let rib = side.map(|[y, z]| [y, z + width * 0.10]);
        self.moulding(&rib[1..], x - width * 0.17, x + width * 0.17, false, kind);
    }
    /// A round shape on an upright axis standing `out` from the wall; `front` for
    /// one against the wall, whose back is never seen.
    pub fn turned(&mut self, x: f64, out: f64, profile: &[V], sides: usize, front: bool, kind: i32) {
        let slack = self.slack(profile[0][0]);
        let sides = sided(sides, profile.iter().fold(0., |a, q| a.max(q[1])), slack);
        let profile = &thinned(profile, slack);
        for i in 1..profile.len() {
            let ([y, r], [h, q]) = (profile[i - 1], profile[i]);
            for k in 0..sides {
                if front && (k * 4 + 2) / sides % 4 != 0 && (k * 4 + 2) / sides % 4 != 3 {
                    continue;
                }
                let at = |k: usize, y: f64, r: f64| {
                    let a = k as f64 * std::f64::consts::TAU / sides as f64;
                    P::new(x + r * a.sin(), y, out + r * a.cos())
                };
                self.quad(
                    [at(k, y, r), at(k + 1, y, r), at(k + 1, h, q), at(k, h, q)],
                    kind,
                    if q > r { 0.8 } else { 0.95 },
                );
            }
        }
    }
    /// A disc or dome on the wall: rings of (radius, z) from the rim in.
    pub fn rosette(&mut self, [x, y]: V, rings: &[V], sides: usize, squash: f64, kind: i32) {
        let slack = self.slack(y);
        let sides = sided(sides, rings.iter().fold(0., |a, q| a.max(q[0])), slack);
        let rings = &thinned(rings, slack);
        let at = |k: usize, r: f64, z: f64| {
            let a = k as f64 * std::f64::consts::TAU / sides as f64;
            P::new(x + r * a.cos(), y + r * a.sin() * squash, z)
        };
        for i in 1..rings.len() {
            let ([r, z], [q, d]) = (rings[i - 1], rings[i]);
            for k in 0..sides {
                let mut p = vec![at(k, r, z), at(k + 1, r, z)];
                if q > 1e-6 {
                    p.push(at(k + 1, q, d));
                }
                p.push(at(k, q, d));
                self.push(p, kind, if d < z { 0.82 } else { 0.95 });
            }
        }
    }
    /// A thin square bar between two points.
    pub fn bar(&mut self, a: [f64; 3], b: [f64; 3], half: f64, kind: i32) {
        let (a, b) = (DVec3::from_array(a), DVec3::from_array(b));
        let d = (b - a).normalize_or_zero();
        let side = if d.y.abs() > 0.9 { DVec3::X } else { DVec3::Y };
        let u = d.cross(side).normalize() * half;
        let v = d.cross(u).normalize() * half;
        let at = |p: DVec3, k: usize| {
            let q = p + [u + v, v - u, -u - v, u - v][k % 4];
            P::new(q.x, q.y, q.z)
        };
        for k in 0..4 {
            self.quad([at(a, k + 1), at(b, k + 1), at(b, k), at(a, k)], kind, 0.95);
        }
    }
}
#[test]
fn solids_face_the_street() {
    let mut f = Faces::default();
    f.block([0., 0., 1., 1.], 0., 0.1, STUCCO);
    f.bar([0., 0., 1.], [0., 1., 1.], 0.01, IRON);
    f.bar([0., 0., 1.], [1., 0., 1.], 0.01, IRON);
    f.turned(0., 1., &[[0., 0.1], [1., 0.1]], 6, false, STUCCO);
    f.moulding(&[[0., 0.02], [0.1, 0.1], [0.2, 0.02]], 0., 1., true, STUCCO);
    let n = |f: &Face| {
        let p = |i: usize| DVec3::new(f.points[i].x, f.points[i].y, f.points[i].z);
        ((p(1) - p(0)).cross(p(2) - p(0)).normalize(), (p(0) + p(2)) * 0.5)
    };
    assert!(n(&f.0[0]).0.z > 0.9);
    assert!(n(&f.0[1]).0.y < -0.9 && n(&f.0[2]).0.x > 0.9 && n(&f.0[3]).0.y > 0.9);
    for q in &f.0[5..9] {
        let (n, c) = n(q);
        assert!(n.dot(c - DVec3::new(0., c.y, 1.)) > 0.);
    }
    for q in &f.0[9..13] {
        let (n, c) = n(q);
        assert!(n.dot(c - DVec3::new(c.x, 0., 1.)) > 0.);
    }
    for q in &f.0[13..19] {
        let (n, c) = n(q);
        assert!(n.dot(c - DVec3::new(0., c.y, 1.)) > 0.);
    }
    assert!(n(&f.0[19]).0.y < 0. && n(&f.0[20]).0.x < -0.5 && n(&f.0[21]).0.x > 0.5);
}
