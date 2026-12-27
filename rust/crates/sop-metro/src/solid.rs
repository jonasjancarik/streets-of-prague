//! Convex pieces of air. A station is their union: what is left of each piece's
//! faces after cutting away the other pieces is exactly its walls, floors and
//! ceilings, with every opening where two spaces meet.
use glam::{Vec2, Vec3, vec3};

const EPS: f32 = 2e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub n: Vec3,
    pub d: f32,
}
impl Plane {
    pub fn of(p: &[Vec3]) -> Self {
        // Newell's sum copes with nearly collinear corners.
        let mut n = Vec3::ZERO;
        for (i, a) in p.iter().enumerate() {
            let b = p[(i + 1) % p.len()];
            n += vec3((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
        }
        let n = n.normalize_or(Vec3::Z);
        Self { n, d: n.dot(p.iter().sum::<Vec3>() / p.len() as f32) }
    }
    pub fn above(&self, p: Vec3) -> f32 {
        self.n.dot(p) - self.d
    }
}
/// How a face is dressed: material, colour, and texture metres across it.
#[derive(Clone, Copy, Debug)]
pub struct Skin {
    pub mat: u8,
    pub colour: u32,
    pub o: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub v0: f32,
    /// Radians of turn per metre of v, for smooth shading of vaults.
    pub bend: f32,
    pub half: f32,
}
#[derive(Clone, Debug)]
pub struct Face {
    pub p: Vec<Vec3>,
    /// Points out of the air, into the rock.
    pub plane: Plane,
    pub skin: Skin,
}
#[derive(Clone, Debug)]
pub struct Solid {
    pub faces: Vec<Face>,
    pub lo: Vec3,
    pub hi: Vec3,
    pub room: u16,
}
/// One edge of a cross-section, counted from the floor round to the left wall.
#[derive(Clone, Copy)]
pub struct Paint {
    pub mat: u8,
    pub colour: u32,
}
impl Solid {
    fn finish(faces: Vec<Face>, room: u16) -> Self {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in faces.iter().flat_map(|f| &f.p) {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        Self { faces, lo, hi, room }
    }
    /// A convex cross-section (across, up), counter-clockwise seen along the way,
    /// carried from `a` to `b`. The ends stay vertical on a slope.
    pub fn sweep(a: Vec3, b: Vec3, section: &[(Vec2, Paint)], ends: [Paint; 2], room: u16) -> Self {
        let along = (b - a).truncate().normalize_or(Vec2::X);
        // Seen from behind, across grows to the left.
        let side = along.perp().extend(0.);
        let at = |o: Vec3, q: Vec2| o + side * q.x + Vec3::Z * q.y;
        let mid = section.iter().map(|s| s.0).sum::<Vec2>() / section.len() as f32;
        let centre = (at(a, mid) + at(b, mid)) * 0.5;
        let mut faces = Vec::new();
        let mut run = 0.;
        let count = section.len();
        let normal = |i: usize| {
            let d = section[(i + 1) % count].0 - section[i].0;
            d.y.atan2(d.x)
        };
        for i in 0..count {
            let (p, paint) = section[i];
            let q = section[(i + 1) % count].0;
            let len = p.distance(q);
            let turn = |a: f32, b: f32| (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let (before, after) = (turn(normal((i + count - 1) % count), normal(i)), turn(normal(i), normal((i + 1) % count)));
            let smooth = |x: f32| if x.abs() < 0.45 { x } else { 0. };
            let bend = (smooth(before) + smooth(after)) * 0.5 / len.max(0.01);
            let u = (b - a).normalize_or(Vec3::X);
            // Square to the way even on a slope, so that joints and vaults do not shear.
            let edge = at(a, q) - at(a, p);
            let edge = edge - u * edge.dot(u);
            let (v, len) = (edge.normalize_or(Vec3::Z), edge.length());
            faces.push(oriented(
                vec![at(a, p), at(b, p), at(b, q), at(a, q)],
                centre,
                Skin { mat: paint.mat, colour: paint.colour, o: at(a, p) - u * (at(a, p) - a).dot(u), u, v, v0: if matches!(paint.mat, crate::layout::mat::LENS | crate::layout::mat::DENT | crate::layout::mat::STRIP) { 0. } else { run }, bend, half: len * 0.5 },
            ));
            run += len;
        }
        for (o, paint) in [(a, ends[0]), (b, ends[1])] {
            faces.push(oriented(
                section.iter().map(|s| at(o, s.0)).collect(),
                centre,
                Skin { mat: paint.mat, colour: paint.colour, o, u: side, v: Vec3::Z, v0: 0., bend: 0., half: 0. },
            ));
        }
        Self::finish(faces, room)
    }
    /// An upright room over a convex plan.
    pub fn prism(plan: &[Vec2], z: [f32; 2], paint: [Paint; 3], room: u16) -> Self {
        let mid = plan.iter().sum::<Vec2>() / plan.len() as f32;
        let centre = mid.extend((z[0] + z[1]) * 0.5);
        let mut faces = Vec::new();
        for (h, p) in [(z[0], paint[0]), (z[1], paint[2])] {
            faces.push(oriented(
                plan.iter().map(|q| q.extend(h)).collect(),
                centre,
                Skin { mat: p.mat, colour: p.colour, o: Vec3::ZERO, u: Vec3::X, v: Vec3::Y, v0: 0., bend: 0., half: 0. },
            ));
        }
        for (i, &p) in plan.iter().enumerate() {
            let q = plan[(i + 1) % plan.len()];
            faces.push(oriented(
                vec![p.extend(z[0]), q.extend(z[0]), q.extend(z[1]), p.extend(z[1])],
                centre,
                Skin { mat: paint[1].mat, colour: paint[1].colour, o: p.extend(z[0]), u: (q - p).normalize_or(Vec2::X).extend(0.), v: Vec3::Z, v0: 0., bend: 0., half: 0. },
            ));
        }
        Self::finish(faces, room)
    }
    /// Keeps the part under a level; the cut gets its own paint.
    pub fn below(self, z: f32, cap: Paint) -> Self {
        if self.hi.z <= z + EPS {
            return self;
        }
        let plane = Plane { n: Vec3::Z, d: z };
        let room = self.room;
        let mut rim: Vec<Vec3> = Vec::new();
        let mut faces = Vec::new();
        for f in self.faces {
            let (_, under) = split(&f.p, &plane);
            if let Some(p) = under {
                for q in &p {
                    if plane.above(*q).abs() < EPS && rim.iter().all(|r| r.distance(*q) > EPS) {
                        rim.push(*q);
                    }
                }
                faces.push(Face { p, ..f });
            }
        }
        if rim.len() > 2 {
            let c = rim.iter().sum::<Vec3>() / rim.len() as f32;
            rim.sort_by(|a, b| {
                let k = |p: &Vec3| (p.y - c.y).atan2(p.x - c.x);
                k(a).total_cmp(&k(b))
            });
            faces.push(oriented(
                rim,
                c - Vec3::Z,
                Skin { mat: cap.mat, colour: cap.colour, o: Vec3::ZERO, u: Vec3::X, v: Vec3::Y, v0: 0., bend: 0., half: 0. },
            ));
        }
        Self::finish(faces, room)
    }
    pub fn contains(&self, p: Vec3, slack: f32) -> bool {
        p.cmpge(self.lo - slack).all() && p.cmple(self.hi + slack).all() && self.faces.iter().all(|f| f.plane.above(p) <= slack)
    }
    /// The stretch of a ray inside this piece.
    pub fn span(&self, o: Vec3, d: Vec3) -> Option<(f32, f32, usize)> {
        let (mut t0, mut t1, mut face) = (f32::MIN, f32::MAX, 0);
        for (i, f) in self.faces.iter().enumerate() {
            let away = f.plane.n.dot(d);
            let left = -f.plane.above(o);
            if away.abs() < 1e-7 {
                if left < -EPS {
                    return None;
                }
            } else if away > 0. {
                if left / away < t1 {
                    t1 = left / away;
                    face = i;
                }
            } else {
                t0 = t0.max(left / away);
            }
            if t0 > t1 + EPS {
                return None;
            }
        }
        Some((t0, t1, face))
    }
}
fn oriented(mut p: Vec<Vec3>, inside: Vec3, skin: Skin) -> Face {
    let mut plane = Plane::of(&p);
    if plane.above(inside) > 0. {
        p.reverse();
        plane = Plane { n: -plane.n, d: -plane.d };
    }
    Face { p, plane, skin }
}
type Poly = Vec<Vec3>;
/// (above the plane, below it)
pub fn split(p: &[Vec3], plane: &Plane) -> (Option<Poly>, Option<Poly>) {
    let d: Vec<f32> = p.iter().map(|q| plane.above(*q)).collect();
    if d.iter().all(|d| *d >= -EPS) {
        return (Some(p.to_vec()), None);
    }
    if d.iter().all(|d| *d <= EPS) {
        return (None, Some(p.to_vec()));
    }
    let (mut over, mut under) = (Vec::new(), Vec::new());
    for i in 0..p.len() {
        let j = (i + 1) % p.len();
        if d[i] >= -EPS {
            over.push(p[i]);
        }
        if d[i] <= EPS {
            under.push(p[i]);
        }
        if d[i] > EPS && d[j] < -EPS || d[i] < -EPS && d[j] > EPS {
            let q = p[i].lerp(p[j], d[i] / (d[i] - d[j]));
            over.push(q);
            under.push(q);
        }
    }
    let keep = |v: Poly| (v.len() > 2 && area(&v) > 1e-5).then_some(v);
    (keep(over), keep(under))
}
pub fn area(p: &[Vec3]) -> f32 {
    (1..p.len() - 1).map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0])).sum::<Vec3>().length() * 0.5
}
/// The parts of a face that border on rock, or on a room that `apart` says has walls of its own.
pub fn exposed(all: &[Solid], owner: usize, face: &Face, apart: impl Fn(usize) -> bool) -> Vec<Poly> {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for p in &face.p {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let mut parts = vec![face.p.clone()];
    for (i, s) in all.iter().enumerate() {
        if i == owner || s.lo.cmpgt(hi + EPS).any() || s.hi.cmplt(lo - EPS).any() || apart(i) {
            continue;
        }
        // Two pieces share a surface: the first one keeps it.
        // Where they lie back to back it is an opening.
        let mut shut = false;
        let mut planes = Vec::with_capacity(s.faces.len());
        for f in &s.faces {
            if face.p.iter().all(|p| f.plane.above(*p).abs() < EPS * 2.) {
                shut |= f.plane.n.dot(face.plane.n) > 0. && owner < i;
            } else {
                planes.push(f.plane);
            }
        }
        if shut {
            continue;
        }
        parts = parts.into_iter().flat_map(|p| outside(p, &planes)).collect();
        if parts.is_empty() {
            break;
        }
    }
    parts
}
fn outside(p: Poly, planes: &[Plane]) -> Vec<Poly> {
    let mut kept = Vec::new();
    let mut rest = p.clone();
    for plane in planes {
        let (over, under) = split(&rest, plane);
        kept.extend(over);
        match under {
            Some(u) => rest = u,
            // Nothing of it is inside: no need to cut it up.
            None => return vec![p],
        }
    }
    kept
}
/// How far a ray runs through the union before it meets a wall: (distance, piece, face).
pub fn cast(all: &[Solid], near: &[u32], o: Vec3, d: Vec3, far: f32) -> (f32, usize, usize) {
    let mut spans = [(0f32, 0f32, 0usize, 0usize); 48];
    let mut n = 0;
    for &i in near {
        let s = &all[i as usize];
        if let Some((a, b, f)) = s.span(o, d)
            && b > 0.
            && a < far
            && n < spans.len()
        {
            spans[n] = (a, b, i as usize, f);
            n += 1;
        }
    }
    let mut at = (0., usize::MAX, 0);
    // Few spans meet a ray, so the plain sweep beats sorting them.
    loop {
        let mut moved = false;
        for &(a, b, i, f) in &spans[..n] {
            if a <= at.0 + 4e-3 && b > at.0 + 1e-5 {
                at = (b, i, f);
                moved = true;
            }
        }
        if !moved || at.0 >= far {
            return at;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;
    const P: Paint = Paint { mat: 1, colour: 0 };
    fn room(x: [f32; 2], y: [f32; 2], z: [f32; 2]) -> Solid {
        Solid::prism(&[vec2(x[0], y[0]), vec2(x[1], y[0]), vec2(x[1], y[1]), vec2(x[0], y[1])], z, [P; 3], 0)
    }
    fn walls(all: &[Solid]) -> f32 {
        all.iter().enumerate().flat_map(|(i, s)| s.faces.iter().flat_map(move |f| exposed(all, i, f, |_| false))).map(|p| area(&p)).sum()
    }
    #[test]
    fn a_union_keeps_only_its_outer_surface() {
        // Touching, overlapping, repeated and crossing boxes with known areas.
        let a = room([0., 2.], [0., 2.], [0., 2.]);
        assert!((walls(std::slice::from_ref(&a)) - 24.).abs() < 0.01);
        assert!((walls(&[a.clone(), room([2., 4.], [0., 2.], [0., 2.])]) - 40.).abs() < 0.01);
        assert!((walls(&[a.clone(), room([1., 4.], [0., 2.], [0., 2.])]) - 40.).abs() < 0.01);
        assert!((walls(&[a.clone(), a.clone()]) - 24.).abs() < 0.01);
        assert!((walls(&[room([-3., 3.], [-1., 1.], [0., 2.]), room([-1., 1.], [-3., 3.], [0., 2.])]) - (2. * 20. + 24. * 2.)).abs() < 0.01);
    }
    #[test]
    fn rays_pass_openings_and_stop_at_walls() {
        let all = [room([0., 2.], [0., 2.], [0., 2.]), room([2., 9.], [0.5, 1.5], [0., 2.])];
        let near = [0, 1];
        assert!((cast(&all, &near, vec3(1., 1., 1.), Vec3::X, 99.).0 - 8.).abs() < 0.01);
        assert!((cast(&all, &near, vec3(1., 0.2, 1.), Vec3::X, 99.).0 - 1.).abs() < 0.01);
    }
    #[test]
    fn a_cut_keeps_a_closed_piece() {
        let s = Solid::sweep(Vec3::ZERO, vec3(6., 0., 3.), &[(vec2(-1., 0.), P), (vec2(1., 0.), P), (vec2(1., 2.5), P), (vec2(-1., 2.5), P)], [P; 2], 0).below(3., Paint { mat: 9, colour: 0 });
        let cap = s.faces.iter().find(|f| f.skin.mat == 9).unwrap();
        assert!((area(&cap.p) - 10.).abs() < 0.05, "{}", area(&cap.p));
        assert!(s.contains(vec3(5.9, 0., 2.97), 0.) && !s.contains(vec3(5.9, 0., 3.1), 0.));
    }
}
