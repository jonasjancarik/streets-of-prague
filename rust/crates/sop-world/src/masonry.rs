//! What quay walls, retaining walls, parapets and garden walls are built of. steps.rs makes the
//! faces, which physics shares; here the drawn ones get their stone, their measures along the
//! wall and down from its top, and cap stones that stand proud. Read by retaining_walls.wgsl.
use crate::{Mesh, TileMetadata, Vertex, bounded::Polygon};
type P2 = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stone {
    /// Large dressed blocks in courses, as along the river.
    Ashlar,
    /// Irregular stones set in mortar.
    Rubble,
    Concrete,
    /// A plastered garden wall.
    Plaster,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    /// The face of a terrace, and of a quay.
    Retaining,
    /// The low wall along its top.
    Parapet,
    Garden,
}
impl Stone {
    /// The shader tells them apart by red. Blue rises by a fortieth of red with every metre
    /// over the foot, so that the shader knows where the damp is.
    fn colour(self, over: f64) -> [f32; 3] {
        let red = match self {
            Self::Ashlar => 0.20,
            Self::Rubble => 0.26,
            Self::Concrete => 0.34,
            Self::Plaster => 0.44,
        };
        [red, red * 0.94, red * (0.70 + over.clamp(0., 30.) / 40.)].map(|v| v as f32)
    }
}
/// The Old Town Square.
const CENTRE: P2 = [-3220., 3080.];
/// Stations run on to the viewer's right on every face, never below nought. A whole number of
/// cap stones of every sort.
const TURN: f64 = 1056.;
/// The cap stones: how far they stand out, how high they are, and the longest single piece.
const OUT: f64 = 0.05;
const CAP: f64 = 0.13;
const LONG: f64 = 16.;
/// At most this many corners of cap stones in one mesh; beyond that walls keep their flat tops.
const CORNERS: usize = 60_000;

fn away(p: P2, a: P2, b: P2) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let k = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0., 1.);
    (p[0] - a[0] - k * d[0]).hypot(p[1] - a[1] - k * d[1])
}
/// What the map tells about a place: the river, the railway and fast roads.
pub(crate) struct Place<'a>(&'a TileMetadata);
impl<'a> Place<'a> {
    pub(crate) fn new(tile: &'a TileMetadata) -> Self {
        Self(tile)
    }
    fn water(&self, p: P2) -> bool {
        let near = |r: &Vec<P2>| (0..r.len()).any(|i| away(p, r[i], r[(i + 1) % r.len()]) < 45.);
        self.0.areas.get("water").into_iter().flatten().any(|w: &Polygon| w.iter().any(near))
    }
    fn heavy(&self, p: P2) -> bool {
        let along = |pts: &[P2], r: f64| pts.windows(2).any(|w| away(p, w[0], w[1]) < r);
        self.0.drive.iter().any(|s| ["motorway", "trunk"].iter().any(|k| s.hw.starts_with(k)) && along(&s.pts, 35.))
            || self.0.rails.iter().flatten().any(|r| r.kind == "rail" && along(&r.pts, 25.))
    }
    /// The map has no word for the material, so this goes by what stands near and how old the
    /// quarter is.
    fn stone(&self, wall: Wall, p: P2, high: f64) -> Stone {
        let far = (p[0] - CENTRE[0]).hypot(p[1] - CENTRE[1]);
        let cell = p.map(|v| (v / 150.).floor());
        let luck = ((cell[0] * 127.1 + cell[1] * 311.7).sin() * 43758.5453).rem_euclid(1.);
        let river = far < 7000. && self.water(p);
        match wall {
            Wall::Parapet if river => Stone::Ashlar,
            Wall::Garden if river && high < 1.5 => Stone::Ashlar,
            Wall::Retaining if river => Stone::Rubble,
            _ if high < 4.5 && self.heavy(p) => Stone::Concrete,
            Wall::Retaining | Wall::Parapet => if self.heavy(p) || far > 3500. && luck > 0.45 { Stone::Concrete } else { Stone::Rubble },
            Wall::Garden if high > 4.5 => Stone::Rubble,
            Wall::Garden if far < 3500. => if luck < 0.45 { Stone::Plaster } else if luck < 0.85 { Stone::Rubble } else { Stone::Ashlar },
            Wall::Garden => if luck < 0.36 { Stone::Plaster } else if luck < 0.68 { Stone::Rubble } else { Stone::Concrete },
        }
    }
}
/// Which corner of a face each of its six vertices is, as steps.rs put them: along the foot,
/// then back along the top.
fn corners(q: &[Vertex]) -> [usize; 6] {
    // Faces of terraces have their foot marked, and some are wound the other way.
    if q[0].uv[0] < 0. && q[1].uv[0] >= 0. { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] }
}
type P3 = glam::DVec3;
fn at(v: &Vertex) -> P3 {
    P3::from_array(v.position.map(f64::from))
}
/// A length of flat top, with its front edge a to b and its back edge d to c.
struct Top {
    a: P3,
    b: P3,
    c: P3,
    d: P3,
    from: f64,
    stone: Stone,
    /// Which of its ends another length goes on from.
    joined: [bool; 2],
}
impl Top {
    /// Takes in the next length if both are one straight piece.
    fn runs_on(&mut self, o: &Top) -> bool {
        let (p, q) = (self.b - self.a, o.b - o.a);
        // How far the joint would lie off the line past it.
        let straight = p.dot(q) > 0. && p.cross(o.b - self.a).length() < 0.002 * (o.b - self.a).length();
        let joins = self.b.distance(o.a) < 0.003 && self.c.distance(o.d) < 0.003 && (self.from + p.length() - o.from).abs() < 0.02;
        if self.stone != o.stone || !straight || !joins || p.length() + q.length() > LONG {
            return false;
        }
        (self.b, self.c, self.joined[1]) = (o.b, o.c, o.joined[1]);
        true
    }
    fn proud(&self, mesh: &mut Mesh) {
        let along = self.b - self.a;
        let long = along.length();
        let deep = self.d - self.a;
        if long < 0.05 || deep.length() < 0.05 || mesh.vertices.len() + 48 > CORNERS + 100_000 {
            return;
        }
        let color = self.stone.colour(1.);
        let mut put = |p: [P3; 4], n: P3, u: [f64; 2], v: [f64; 2]| {
            let uv = [[u[0], v[0]], [u[1], v[0]], [u[1], v[1]], [u[0], v[1]]];
            for i in [0, 1, 2, 0, 2, 3] {
                mesh.vertices.push(Vertex { position: p[i].to_array().map(|v| v as f32), normal: n.to_array().map(|v| v as f32), color, uv: uv[i].map(|v| v as f32) });
            }
        };
        let down = P3::Y * -CAP;
        for (a, b, out, u, open) in [(self.a, self.b, -deep.normalize() * OUT, [self.from, self.from + long], self.joined.map(|j| !j)), (self.c, self.d, deep.normalize() * OUT, [turned(self.from + long, self.from + long), turned(self.from, self.from + long)], [!self.joined[1], !self.joined[0]])] {
            let n = out / OUT;
            let (e, f) = (a + out, b + out);
            // It laps a little over the top of the wall, so that no edge shows between them.
            let lap = out * -0.4 + P3::Y * 0.004;
            put([e, f, b + lap, a + lap], P3::Y, u, [-0.02, -0.02 - OUT]);
            put([e + down, f + down, f, e], n, u, [-0.02 - CAP, -0.02]);
            put([a + down, b + down, f + down, e + down], -P3::Y, u, [-0.02 - CAP - OUT, -0.02 - CAP]);
            let side = (b - a) / long;
            if open[0] {
                put([a + down, e + down, e, a], -side, [u[0], u[0] + 0.05], [-0.02 - CAP, -0.02]);
            }
            if open[1] {
                put([f + down, b + down, b, f], side, [u[1], u[1] + 0.05], [-0.02 - CAP, -0.02]);
            }
        }
    }
}
/// A station read the other way, on a face whose own stations end at `most`.
fn turned(s: f64, most: f64) -> f64 {
    (most / TURN).ceil().max(1.) * TURN - s
}
/// Dresses the faces of `mesh`, all of them made by steps.rs.
pub(crate) fn dress(mesh: &mut Mesh, wall: Wall, place: &Place) {
    let mut tops = Vec::<Top>::new();
    let mut last: Option<(Stone, [P3; 2], bool)> = None;
    for q in mesh.vertices.as_chunks_mut::<6>().0 {
        let c = corners(q);
        let first = [0, 1, 2, 3].map(|k| c.iter().position(|i| *i == k).unwrap_or(0));
        let p = first.map(|i| at(&q[i]));
        let normal = P3::from_array(q[0].normal.map(f64::from));
        let flat = normal.y > 0.5;
        let high = if flat { 1. } else { (p[3].y - p[0].y).max(p[2].y - p[1].y) };
        // The faces of a quay are named by their colour (steps.rs).
        let wet = wall == Wall::Retaining && q[0].color[0] < 0.26;
        let ends = [p[0], p[1]].map(|p| P3::new(p.x, 0., p.z));
        let stone = match last {
            Some((s, was, w)) if w == wet && was.iter().any(|a| ends.iter().any(|b| a.distance(*b) < 3.)) => s,
            _ if wet => Stone::Ashlar,
            _ => {
                let m = (p[0] + p[1]) / 2.;
                place.stone(wall, [m.x, -m.z], high)
            }
        };
        last = Some((stone, ends, wet));
        let repeat = if wall == Wall::Retaining && !wet { 6. } else { 5.8 };
        let mut s = [q[first[0]].uv[0], q[first[1]].uv[0]].map(|u| f64::from(if u < 0. && wall == Wall::Retaining { -1. - u } else { u }) * repeat);
        let right = if flat { p[1] - p[0] } else { P3::Y.cross(normal) };
        if (s[1] - s[0]) * (p[1] - p[0]).dot(right) < 0. {
            let most = s[0].max(s[1]);
            s = s.map(|v| turned(v, most));
        }
        let down = [p[3].y - p[0].y, p[2].y - p[1].y];
        let own = [(s[0], down[0], 0.), (s[1], down[1], 0.), (s[1], 0., down[1]), (s[0], 0., down[0])];
        for (o, k) in q.iter_mut().zip(c) {
            let (u, v, over) = own[k];
            let foot = o.uv[0] < 0. && wall == Wall::Retaining;
            let v = if flat { if k < 2 { -1. } else { -1. - p[0].distance(p[3]) } } else { v };
            o.uv = [if foot { -1. - u } else { u }, v].map(|x| x as f32);
            o.color = stone.colour(if flat { 1. } else { over });
        }
        if flat {
            let mut next = Top { a: p[0], b: p[1], c: p[2], d: p[3], from: s[0], stone, joined: [false; 2] };
            // A bend of a few degrees leaves a gap too narrow to see.
            if let Some(t) = tops.last_mut().filter(|t| t.b.distance(next.a) < 0.01 && (t.b - t.a).normalize_or_zero().dot((next.b - next.a).normalize_or_zero()) > 0.97) {
                (t.joined[1], next.joined[0]) = (true, true);
            }
            if !tops.last_mut().is_some_and(|t| t.runs_on(&next)) {
                tops.push(next);
            }
        }
    }
    if wall == Wall::Retaining || tops.len() * 60 > CORNERS || mesh.vertices.is_empty() {
        return;
    }
    let from = mesh.vertices.len();
    for t in &tops {
        t.proud(mesh);
    }
    if mesh.vertices.len() > from {
        mesh.double_sided.clear();
        mesh.double_sided.push(0..mesh.vertices.len());
        for r in mesh.render_roles.iter_mut().filter(|r| r.vertices.end == from) {
            r.vertices.end = mesh.vertices.len();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounded::Barrier;
    fn tile() -> TileMetadata {
        serde_json::from_value(serde_json::json!({"i":0,"j":0,"box":[-3300.,3000.,-3050.,3250.],"rails":[{"kind":"rail","pts":[[-3300.,3010.],[-3100.,3010.]]}],
            "areas":{"water":[[[[-3300.,3200.],[-3050.,3200.],[-3050.,3250.],[-3300.,3250.]]]]}})).unwrap()
    }
    fn wall(pts: Vec<P2>, h: f64) -> Mesh {
        crate::steps::garden_walls(&[Barrier { level: None, s: None, pts, kind: "wall".into(), h: Some(h), look: None }], |_, _| 200.).unwrap()
    }
    #[test]
    fn walls_tell_their_stone_and_their_measures() {
        let tile = tile();
        let mut mesh = wall(vec![[-3200., 3190.], [-3190., 3190.]], 1.);
        let plain = mesh.vertices.len();
        dress(&mut mesh, Wall::Garden, &Place::new(&tile));
        assert!(mesh.vertices.len() > plain && mesh.double_sided == [0..mesh.vertices.len()]);
        assert_eq!(mesh.render_roles.last().unwrap().vertices.end, mesh.vertices.len());
        // By the river it is dressed stone, by the railway concrete.
        assert!(mesh.vertices.iter().all(|v| (v.color[0] - 0.20).abs() < 1e-6));
        let mut rail = wall(vec![[-3200., 3020.], [-3190., 3020.]], 1.);
        dress(&mut rail, Wall::Garden, &Place::new(&tile));
        assert!(rail.vertices.iter().all(|v| (v.color[0] - 0.34).abs() < 1e-6));
        for q in mesh.vertices[..plain].as_chunks::<6>().0.iter().filter(|q| q[0].normal[1] < 0.5) {
            for v in q {
                let over = (v.color[2] / v.color[0] - 0.70) * 40.;
                // How deep under the top and how high over the foot make up the wall.
                assert!((v.uv[1] + over - 1.1).abs() < 0.01, "{v:?}");
                assert!(v.uv[0] >= 0.);
            }
            // To the viewer's right the stations grow by metres.
            let right = P3::Y.cross(P3::from_array(q[0].normal.map(f64::from)));
            let (a, b) = (&q[0], &q[1]);
            assert!((f64::from(b.uv[0] - a.uv[0]) - (at(b) - at(a)).dot(right)).abs() < 0.01);
        }
    }
    #[test]
    fn cap_stones_stand_proud_of_both_faces() {
        let mut mesh = wall(vec![[-3200., 3190.], [-3190., 3190.]], 1.);
        let plain = mesh.vertices.len();
        dress(&mut mesh, Wall::Garden, &Place::new(&tile()));
        let caps = &mesh.vertices[plain..];
        let range = |v: &[Vertex]| v.iter().map(|v| v.position[2]).fold((f32::INFINITY, f32::NEG_INFINITY), |m, z| (m.0.min(z), m.1.max(z)));
        let (body, cap) = (range(&mesh.vertices[..plain]), range(caps));
        assert!((body.0 - cap.0 - 0.05).abs() < 1e-3 && (cap.1 - body.1 - 0.05).abs() < 1e-3);
        for t in caps.as_chunks::<3>().0 {
            let n = (at(&t[1]) - at(&t[0])).cross(at(&t[2]) - at(&t[0])).normalize();
            assert!(n.dot(P3::from_array(t[0].normal.map(f64::from))) > 0.98, "{t:?}");
            assert!(t.iter().all(|v| v.uv[1] < 0. && v.uv[1] > -0.9));
        }
    }
}
