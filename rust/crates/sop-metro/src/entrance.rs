//! What stands about the stairs in the street: walls, copings, rails, signs and the paving
//! they rise from. Lengths are metres in the entrance's own frame: x out into the street from
//! the top step, y to the left of that, z up from the top step.
use crate::desc::{Desc, Look};
use crate::layout::{Exit, Incline, LaneKind, Lamp, Quad, ROUND, Row, SOFT, Sign, Station, block, line_colour, mat, tube};
use glam::{Vec2, Vec3, vec2, vec3};

/// The height of the pavement at a place of the station's plan, where the map is loaded.
pub type Ground<'a> = dyn Fn(usize, Vec2) -> Option<f32> + 'a;
/// Thickness of the walls and how high they stand with their coping.
const THICK: f32 = 0.42;
const HIGH: f32 = 0.98;
const CAP: f32 = 0.1;
/// The lintel's lower edge under the pavement, and how far it reaches in.
const LINTEL: f32 = -0.5;
/// Headroom under it.
const HEAD: f32 = 2.4;
const DEEP: f32 = 1.1;
/// The walls end a little in front of the top step.
const LIP: f32 = 0.35;
const YELLOW: u32 = 0xe9a80c;
const STEEL: u32 = 0xb4b8ba;

/// The hole as the sun sees it: place and length, way out, half width and the height of the walls.
pub fn mouth(e: &Exit) -> [glam::Vec4; 2] {
    let (lo, hi) = reach(e);
    let high = if e.look == Look::Glass { 0.4 } else { HIGH };
    [e.at.extend(-lo.x), glam::vec4(e.dir.x, e.dir.y, (hi.y - lo.y) * 0.5, high)]
}
fn reach(e: &Exit) -> (Vec2, Vec2) {
    let own = |p: &Vec3| { let d = (*p - e.at).truncate(); vec2(d.dot(e.dir), d.dot(e.dir.perp())) };
    e.opening.iter().map(own).fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)))
}
/// How thick the walls about the stairs are and how far they reach before the top step.
pub fn wall(e: &Exit) -> (f32, f32) {
    match e.look { Look::Plain => (0.24, 0.), Look::Glass => (0.2, LIP), _ => (THICK, LIP) }
}
/// Where someone who walks into the walls about the stairs has to stand instead.
pub fn aside(e: &Exit, p: Vec2) -> Option<Vec2> {
    const BODY: f32 = 0.25;
    if e.opening.len() < 3 { return None; }
    let (lo, hi) = reach(e);
    let o = p - e.at.truncate();
    let (q, side) = (vec2(o.dot(e.dir), o.dot(e.dir.perp())), (hi.y - lo.y) * 0.5);
    let (thick, lip) = wall(e);
    let thick = thick + BODY;
    let (back, front) = (lo.x - thick, lip + BODY);
    let y = q.y.abs();
    if q.x <= back || q.x >= front || y >= side + thick { return None; }
    // The way in is free, but not for whoever comes over a wall.
    if q.x > -0.6 && y < side - BODY { return None; }
    let turn = q.y.signum();
    let mut to = [(q.x - back, vec2(back, q.y)), (side + thick - y, vec2(q.x, turn * (side + thick))), (front - q.x, vec2(front, q.y))];
    if q.x > -0.6 && y < side + thick * 0.5 { to[1] = (y - side + BODY, vec2(q.x, turn * (side - BODY))); }
    let n = if q.x > -0.6 { 3 } else { 2 };
    let to = to[..n].iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    // Farther in nobody comes by walking.
    (to.0 < 0.8).then(|| e.at.truncate() + e.dir * to.1.x + e.dir.perp() * to.1.y)
}
struct Frame {
    at: Vec3,
    u: Vec2,
    half: f32,
    /// Metres from the top step to the lintel.
    long: f32,
    /// How the pavement about it lies: height at the top step's place, slopes along and across.
    lie: Vec3,
    lintel: f32,
    /// The map's own heights before the stairs, by whole metres out and across.
    front: Vec<f32>,
}
const FRONT: [usize; 2] = [6, 15];
impl Frame {
    fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        (self.at.truncate() + self.u * x + self.u.perp() * y).extend(self.at.z + z)
    }
    /// The pavement: at the top step in line with it, farther off as the street lies.
    fn street(&self, x: f32, y: f32) -> f32 {
        let off = vec2(x - x.clamp(-self.long, 0.), y - y.clamp(-self.half, self.half)).length();
        let flat = self.lie.x + self.lie.y * x + self.lie.z * y;
        if x < -0.5 { return flat; }
        // Before the stairs the paving meets the street as the map has it.
        let (i, j) = (x.max(0.), (y + 7.).clamp(0., 13.99));
        let at = |i: usize, j: usize| self.front.get(i.min(FRONT[0] - 1) * FRONT[1] + j).copied().filter(|z| (z - flat).abs() < 0.8).unwrap_or(flat);
        let (a, b) = (i as usize, j as usize);
        let (s, t) = (i.fract(), j.fract());
        let z = (at(a, b) * (1. - t) + at(a, b + 1) * t) * (1. - s) + (at(a + 1, b) * (1. - t) + at(a + 1, b + 1) * t) * s;
        z * (off / 2.2).clamp(0., 1.)
    }
}
/// A plane through the street around the hole, from beyond where the terrain model dips into it.
fn lie(f: &Frame, ground: &dyn Fn(Vec2) -> Option<f32>) -> Vec3 {
    let mut a = glam::Mat3::ZERO;
    let mut b = Vec3::ZERO;
    let mut n = 0;
    for j in -4..=4 {
        for i in -4..=2 {
            let (x, y) = (i as f32 * 2., j as f32 * 1.6);
            if x < 2.4 && x > -f.long - 2.4 && y.abs() < f.half + 2.2 { continue; }
            let Some(z) = ground(f.p(x, y, 0.).truncate()).map(|z| z - f.at.z).filter(|z| z.abs() < 0.9) else { continue };
            let r = vec3(1., x, y);
            a += glam::Mat3::from_cols(r * r.x, r * r.y, r * r.z);
            b += r * z;
            n += 1;
        }
    }
    if n < 8 || a.determinant().abs() < 1e-3 { return Vec3::ZERO; }
    let k = a.inverse() * b;
    if k.is_finite() && k.x.abs() < 0.6 && k.y.abs() < 0.12 && k.z.abs() < 0.12 { k } else { Vec3::ZERO }
}
struct Stone {
    clad: u32,
    outer: (u8, u32),
    cap: u32,
    rail: u32,
}
fn stone(look: Look) -> Stone {
    match look {
        Look::Dark => Stone { clad: 0x5b5a58, outer: (mat::CLAD, 0x565553), cap: 0x6a6966, rail: YELLOW },
        Look::Travertine => Stone { clad: 0xa39783, outer: (mat::CLAD, 0x9e927d), cap: 0xaaa08d, rail: STEEL },
        Look::Glass => Stone { clad: 0x857b70, outer: (mat::CLAD, 0x80766b), cap: 0x9d958a, rail: STEEL },
        _ => Stone { clad: 0x8b8882, outer: (mat::AGGREGATE, 0x8a857a), cap: 0xa5a199, rail: STEEL },
    }
}
struct Draw<'a> {
    s: &'a mut Station,
    f: Frame,
}
impl Draw<'_> {
    fn quad(&mut self, p: [[f32; 3]; 4], mat: u8, colour: u32) {
        let p = p.map(|q| self.f.p(q[0], q[1], q[2]));
        self.s.quads.push(Quad { p, mat, colour });
    }
    /// A box between two corners. `skip` leaves sides out: 0 -y, 1 +x, 2 +y, 3 -x, 4 top, 5 bottom.
    fn stone(&mut self, a: [f32; 3], b: [f32; 3], skip: &[usize], mat: u8, colour: u32) {
        let c = [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]];
        for i in (0..4).filter(|i| !skip.contains(i)) {
            let (q, r) = (c[i], c[(i + 1) % 4]);
            self.quad([[q[0], q[1], a[2]], [r[0], r[1], a[2]], [r[0], r[1], b[2]], [q[0], q[1], b[2]]], mat, colour);
        }
        if !skip.contains(&4) { self.quad([c[0], c[1], c[2], c[3]].map(|q| [q[0], q[1], b[2]]), mat, colour); }
        if !skip.contains(&5) { self.quad([c[3], c[2], c[1], c[0]].map(|q| [q[0], q[1], a[2]]), mat, colour); }
    }
    /// A small thing with rounded edges: middle of its foot, size along x, y and z.
    fn part(&mut self, at: [f32; 3], size: [f32; 3], mat: u8, colour: u32) {
        let (o, u) = (self.f.p(at[0], at[1], at[2]), self.f.u);
        block(&mut self.s.quads, o, u, Vec3::from(size), mat, colour);
    }
    fn bar(&mut self, a: [f32; 3], b: [f32; 3], r: f32, mat: u8, colour: u32) {
        let (a, b) = (self.f.p(a[0], a[1], a[2]), self.f.p(b[0], b[1], b[2]));
        tube(&mut self.s.quads, a, b, r, mat, colour);
    }
    /// A square bar between two places.
    fn beam(&mut self, a: [f32; 3], b: [f32; 3], wide: f32, high: f32, mat: u8, colour: u32) {
        let (a, b) = (self.f.p(a[0], a[1], a[2]), self.f.p(b[0], b[1], b[2]));
        let d = (b - a).normalize_or(Vec3::X);
        let s = d.cross(Vec3::Z).try_normalize().unwrap_or(self.f.u.extend(0.));
        let (s, t) = (s * wide * 0.5, s.cross(d) * high * 0.5);
        let c = [-s - t, s - t, s + t, -s + t];
        for i in 0..4 {
            let (q, r) = (c[i], c[(i + 1) % 4]);
            self.s.quads.push(Quad { p: [a + r, a + q, b + q, b + r], mat, colour: colour | SOFT });
        }
        self.s.quads.push(Quad { p: [a + c[0], a + c[1], a + c[2], a + c[3]], mat, colour });
        self.s.quads.push(Quad { p: [b + c[3], b + c[2], b + c[1], b + c[0]], mat, colour });
    }
    /// A pane that shows from both sides.
    fn pane(&mut self, p: [[f32; 3]; 4], colour: u32) {
        self.quad(p, mat::GLASS, colour);
        self.quad([p[3], p[2], p[1], p[0]], mat::GLASS, colour);
    }
    /// Stones of a coping laid end to end along x or y.
    fn coping(&mut self, a: Vec2, b: Vec2, z: f32, colour: u32) {
        let along_x = b.x - a.x > b.y - a.y;
        let long = if along_x { b.x - a.x } else { b.y - a.y };
        let n = (long / 1.25).round().max(1.) as usize;
        for k in 0..n {
            let mid = long * (k as f32 + 0.5) / n as f32;
            let one = long / n as f32 - 0.005;
            let c = (a + b) * 0.5;
            let (at, size) = if along_x { ([a.x + mid, c.y, z], [one, b.y - a.y, CAP]) } else { ([c.x, a.y + mid, z], [b.x - a.x, one, CAP]) };
            // Every stone comes out of the quarry a little different.
            let t = ((k * 7 + (a.x.abs() * 10.) as usize) % 5) as u32 * 0x020202;
            self.part(at, size, mat::HEWN, colour + t);
        }
    }
    /// Paving that follows the street, in pieces small enough to bend with it.
    fn paving(&mut self, a: Vec2, b: Vec2, up: f32, mat: u8, colour: u32) {
        let n = [((b.x - a.x) / 0.9).ceil().max(1.) as usize, ((b.y - a.y) / 0.9).ceil().max(1.) as usize];
        // One picture runs over all of them: every piece starts at a whole metre of it.
        let d = [(b.x - a.x) / n[0] as f32, (b.y - a.y) / n[1] as f32];
        for i in 0..n[0] {
            for j in 0..n[1] {
                let (x, y) = (a.x + d[0] * i as f32, a.y + d[1] * j as f32);
                let at = |x: f32, y: f32| [x, y, self.f.street(x, y) + up];
                let p = [at(x, y), at(x + d[0], y), at(x + d[0], y + d[1]), at(x, y + d[1])];
                self.quad(p, mat, colour);
            }
        }
    }
    fn sign(&mut self, at: [f32; 3], out: Vec2, size: Vec2, rows: Vec<Row>, back: u32) {
        let n = (self.f.u * out.x + self.f.u.perp() * out.y).extend(0.);
        self.s.signs.push(Sign { at: self.f.p(at[0], at[1], at[2]), right: Vec3::Z.cross(n), size, rows, back, leads: None });
    }
    /// The lit square with the metro's arrow, showing along x both ways.
    fn logo(&mut self, x: f32, y: f32, z: f32, side: f32, colour: u32) {
        self.part([x, y, z], [0.13, side, side], mat::PAINT, 0x2a2d30);
        let (r, m) = (side * 0.5 - 0.014, z + side * 0.5);
        for e in [-1f32, 1.] {
            let q = |a: f32, b: f32| [x + e * 0.068, y + a * e * r, m + b * r];
            self.quad([q(-1., -1.), q(1., -1.), q(1., 1.), q(-1., 1.)], mat::LOGO, colour | SOFT);
        }
    }
    /// A case with a plan of the lines, the same from both sides.
    fn plan(&mut self, x: f32, y: f32, colour: u32, name: &str) {
        let z = self.f.street(x, y) - 0.05;
        self.part([x, y, z], [1.66, 0.13, 2.18], mat::PAINT, 0x33373a);
        for e in [-1f32, 1.] {
        let f = y + e * 0.068;
        let q = |a: f32, b: f32| [x - e * a, f, z + b];
        self.quad([q(-0.75, 0.72), q(0.75, 0.72), q(0.75, 1.74), q(-0.75, 1.74)], mat::PLAN, 0xffffff);
        self.quad([q(-0.83, 1.86), q(0.83, 1.86), q(0.83, 2.16), q(-0.83, 2.16)], mat::SIGN, colour);
        let l = f + e * 0.004;
        let q = |a: f32, b: f32| [x - e * a, l, z + b];
        self.quad([q(-0.78, 1.89), q(-0.54, 1.89), q(-0.54, 2.13), q(-0.78, 2.13)], mat::LOGO, colour | SOFT);
        self.sign([x - e * 0.2, f + e * 0.002, z + 1.9], vec2(0., e), vec2(1.1, 0.22), vec![Row { mark: None, text: name.into(), scale: 0.13 }], colour);
        }
    }
}
pub fn build(s: &mut Station, desc: &Desc, ground: &Ground) {
    let all: Vec<(Incline, Exit)> = s.inclines.iter().filter_map(|i| i.exit.map(|e| (i.clone(), s.exits[e].clone()))).filter(|(_, e)| e.look != Look::Plain && e.opening.len() > 2).collect();
    let mut lines: Vec<String> = desc.halls.iter().map(|h| h.line.clone()).collect();
    lines.sort();
    for (i, e) in all {
        let (lo, _) = reach(&e);
        let k = (i.b.z - i.a.z) / i.run();
        let mut f = Frame { at: e.at, u: e.dir, half: i.half, long: -lo.x, lie: Vec3::ZERO, lintel: (HEAD + lo.x * k).min(LINTEL), front: vec![] };
        f.lie = lie(&f, &|p| ground(e.node, p));
        let flat = |x: f32, y: f32| f.lie.x + f.lie.y * x + f.lie.z * y;
        f.front = (0..FRONT[0] * FRONT[1]).map(|k| {
            let (x, y) = ((k / FRONT[1]) as f32, (k % FRONT[1]) as f32 - 7.);
            ground(e.node, f.p(x, y, 0.).truncate()).map_or(flat(x, y), |z| z - f.at.z)
        }).collect();
        let mut d = Draw { s, f };
        let own = lines.iter().find(|l| e.name.contains(&format!("({l})"))).cloned();
        let named = own.clone().map_or_else(|| lines.clone(), |l| vec![l]);
        let colour = line_colour(&named[0]);
        paving(&mut d, e.look);
        rails(&mut d, &i, k, e.look);
        if e.look == Look::Glass {
            house(&mut d, &i, k, e.wall, &desc.name, &lines);
        } else {
            walls(&mut d, k, e.look);
            head(&mut d, &e, &desc.name, &named, colour);
            if e.look == Look::Dark { dark(&mut d, &i, &desc.name, colour); }
        }
        housings(&mut d, &i);
    }
}
/// Granite at the top step, a grating to scrape the shoes on, and a border about the walls.
fn paving(d: &mut Draw, look: Look) {
    let (h, l) = (d.f.half, d.f.long);
    let edge = h + THICK + 0.55;
    let (mat, colour) = if look == Look::Granite { (mat::MOSAIC, 0x8f8b83) } else { (mat::CLAD, 0x84817b) };
    let up = 0.012;
    if look != Look::Glass {
        d.paving(vec2(-l - THICK - 0.5, h + THICK - 0.05), vec2(LIP, edge), up, mat, colour);
        d.paving(vec2(-l - THICK - 0.5, -edge), vec2(LIP, -h - THICK + 0.05), up, mat, colour);
        d.paving(vec2(-l - THICK - 0.5, -h - THICK), vec2(-l - THICK + 0.05, h + THICK), up, mat, colour);
    }
    // What the map leaves bare behind the stairs of Můstek B, and a little before them.
    // By the granite ones the kerb comes close to the sides.
    let (front, wide) = match look { Look::Dark => (3.9, edge), Look::Granite => (3., h + 0.1), _ => (3., edge) };
    if look == Look::Dark { d.paving(vec2(-l - 3.6, -edge), vec2(-l - THICK - 0.5, edge), up, mat, colour); }
    d.paving(vec2(0.4, -wide), vec2(front, wide), up, mat, colour);
    // No sides to it: the city's depth lies under its paving, so they would show through.
    d.paving(vec2(0., -h), vec2(0.42, h), up + 0.004, mat::HEWN, 0x5d5b57);
    // Two gratings side by side in their frames.
    let wide = h - 0.35;
    for e in [-1f32, 1.] {
        let (a, b) = (if e < 0. { -wide } else { 0.03 }, if e < 0. { -0.03 } else { wide });
        d.paving(vec2(0.62, a), vec2(1.72, b), up + 0.008, mat::GRATE, 0x4a4238);
    }
    for (a, b) in [([0.6, -wide], [0.6, wide]), ([1.74, -wide], [1.74, wide])] {
        let z = |p: [f32; 2], d: &Draw| [p[0], p[1], d.f.street(p[0], p[1]) + up + 0.004];
        let (a, b) = (z(a, d), z(b, d));
        d.beam(a, b, 0.035, 0.02, mat::STEEL, 0x7d7a74);
    }
}
fn walls(d: &mut Draw, k: f32, look: Look) {
    let st = stone(look);
    let (h, l) = (d.f.half, d.f.long);
    let top = HIGH - CAP;
    let foot = -(l + DEEP) * k - 0.4;
    for e in [-1f32, 1.] {
        let (a, b) = (e * h, e * (h + THICK));
        let (y0, y1) = (a.min(b), a.max(b));
        // Outside and at its end; the side towards the stairs goes all the way down.
        d.stone([-l - THICK, y0, -1.1], [LIP, y1, top], &[if e > 0. { 0 } else { 2 }, 3, 4, 5], st.outer.0, st.outer.1);
        let y = e * (h - 0.014);
        let (p, q) = (if e > 0. { -l - DEEP } else { LIP }, if e > 0. { LIP } else { -l - DEEP });
        d.quad([[p, y, foot], [q, y, foot], [q, y, top], [p, y, top]], mat::CLAD, st.clad);
        // Its thin edge towards the street.
        d.quad(if e > 0. { [[LIP, y, -0.3], [LIP, a, -0.3], [LIP, a, top], [LIP, y, top]] } else { [[LIP, a, -0.3], [LIP, y, -0.3], [LIP, y, top], [LIP, a, top]] }, mat::CLAD, st.clad);
        d.coping(vec2(-l, y0 - 0.02), vec2(LIP + 0.02, y1 + 0.02), top, st.cap);
    }
    // Over the way down: a wall on a lintel.
    d.stone([-l - THICK, -h - THICK, -1.1], [-l, h + THICK, top], &[0, 1, 2, 4, 5], st.outer.0, st.outer.1);
    for e in [-1f32, 1.] {
        let y = e * (h + THICK);
        let (p, q) = (if e < 0. { -l - THICK } else { -l }, if e < 0. { -l } else { -l - THICK });
        d.quad([[p, y, -1.1], [q, y, -1.1], [q, y, top], [p, y, top]], st.outer.0, st.outer.1);
    }
    d.quad([[-l, -h, d.f.lintel], [-l, h, d.f.lintel], [-l, h, top], [-l, -h, top]], mat::CLAD, st.clad);
    d.quad([[-l - DEEP, h, d.f.lintel], [-l, h, d.f.lintel], [-l, -h, d.f.lintel], [-l - DEEP, -h, d.f.lintel]], mat::PANEL, 0xc9c8c2);
    d.coping(vec2(-l - THICK - 0.02, -h - THICK - 0.02), vec2(-l + 0.02, h + THICK + 0.02), top, st.cap);
}
/// Rails with their brackets, level where the stairs end.
fn rails(d: &mut Draw, i: &Incline, k: f32, look: Look) {
    let st = stone(look);
    let paint = look == Look::Dark;
    let m = if paint { mat::PAINT } else { mat::STEEL };
    for e in [-1f32, 1.] {
        // Escalators bring their own beside the wall.
        let edge = if e < 0. { i.lanes.first() } else { i.lanes.last() };
        if edge.is_some_and(|l| l.kind != LaneKind::Stairs) { continue; }
        let y = e * (d.f.half - 0.085);
        let end = -d.f.long - 0.9;
        let z = |x: f32| (x * k).min(0.) + 0.93;
        d.bar([end, y, z(end)], [0., y, z(0.)], 0.022, m, st.rail);
        d.bar([0., y, z(0.)], [LIP - 0.06, y, z(0.)], 0.022, m, st.rail);
        d.bar([LIP - 0.06, y, z(0.)], [LIP - 0.06, e * (d.f.half - 0.012), z(0.)], 0.022, m, st.rail);
        let n = ((d.f.long + 0.9) / 1.15).round() as i32;
        for j in 0..=n {
            let x = -0.1 + (end + 0.2) * j as f32 / n as f32;
            d.bar([x, y, z(x) - 0.02], [x, y, z(x) - 0.07], 0.008, mat::STEEL, STEEL);
            d.bar([x, y, z(x) - 0.07], [x, e * (d.f.half - 0.012), z(x) - 0.07], 0.008, mat::STEEL, STEEL);
            d.part([x, e * (d.f.half - 0.018), z(x) - 0.105], [0.07, 0.012, 0.07], mat::STEEL, STEEL);
        }
    }
}
/// The name, the lit square, light, camera and loudspeaker over the way down.
fn head(d: &mut Draw, e: &Exit, name: &str, lines: &[String], colour: u32) {
    let (h, l) = (d.f.half, d.f.long);
    let number = e.name.split(' ').next().unwrap_or_default().to_owned();
    let mut rows = vec![Row { mark: Some((lines[0].clone(), colour)), text: name.to_owned(), scale: 0.17 }];
    if let Some(other) = lines.get(1) { rows.push(Row { mark: Some((other.clone(), line_colour(other))), text: number.clone(), scale: 0.13 }); }
    let wide = 0.62 + name.chars().count() as f32 * 0.115;
    let high = if rows.len() > 1 { 0.52 } else { 0.36 };
    let c = -0.32;
    d.part([-l + 0.022, c, 0.24], [0.045, wide + 0.04, high + 0.04], mat::PAINT, 0x2a2d30);
    d.sign([-l + 0.05, c, 0.26], Vec2::X, vec2(wide, high), rows, 0x24282b);
    if lines.len() == 1 {
        d.part([-l + 0.022, c + wide * 0.5 + 0.3, 0.24], [0.045, 0.44, high + 0.04], mat::PAINT, 0x2a2d30);
        d.sign([-l + 0.05, c + wide * 0.5 + 0.3, 0.26], Vec2::X, vec2(0.4, high), vec![Row { mark: None, text: number, scale: 0.17 }], 0x24282b);
    }
    // The square stands on two stubs on the coping, at the side people keep to.
    let (x, y) = (-l - THICK * 0.5, -h + 0.5);
    for o in [-0.2, 0.2] { d.bar([x, y + o, HIGH], [x, y + o, HIGH + 0.14], 0.018, mat::STEEL, STEEL); }
    d.logo(x, y, HIGH + 0.13, 0.66, colour);
    // Tubes behind a cover in the soffit.
    let lintel = d.f.lintel;
    for o in [-0.5f32, 0.5] {
        let (x, y) = (-l - 0.42, o * h);
        d.part([x, y, lintel - 0.06], [0.2, 1.3, 0.06], mat::PAINT, 0xd9dad6);
        let z = lintel - 0.066;
        d.quad([[x - 0.075, y + 0.61, z], [x + 0.075, y + 0.61, z], [x + 0.075, y - 0.61, z], [x - 0.075, y - 0.61, z]], mat::LAMP, 0xfff4de);
        let at = d.f.p(x, y, z - 0.03);
        let along = d.f.u.perp().extend(0.) * 0.6;
        d.s.lamps.push(Lamp { at, along, colour: vec3(1., 0.95, 0.85) * 0.8 });
    }
    // A camera on its arm and a loudspeaker.
    let y = h - 0.35;
    d.part([-l + 0.03, y, 0.62], [0.06, 0.09, 0.09], mat::PAINT, 0xd6d8d6);
    d.bar([-l + 0.05, y, 0.665], [-l + 0.17, y, 0.7], 0.014, mat::PAINT, 0xd6d8d6);
    d.beam([-l + 0.1, y, 0.75], [-l + 0.36, y, 0.68], 0.075, 0.075, mat::PAINT, 0xe2e3e0);
    d.beam([-l + 0.355, y, 0.681], [-l + 0.366, y, 0.678], 0.055, 0.055, mat::RUBBER, 0x0b0c0e);
    d.part([-l + 0.05, y - 0.4, 0.55], [0.1, 0.3, 0.2], mat::PAINT, 0xc9cac5);
    d.quad([[-l + 0.102, y - 0.53, 0.57], [-l + 0.102, y - 0.27, 0.57], [-l + 0.102, y - 0.27, 0.73], [-l + 0.102, y - 0.53, 0.73]], mat::GRATE, 0x8d8e8a);
}
/// Můstek B: a yellow rail on the walls, vents, a lamp over the stairs and a plan of the lines.
fn dark(d: &mut Draw, i: &Incline, name: &str, colour: u32) {
    let (h, l) = (d.f.half, d.f.long);
    let z = HIGH + 0.13;
    let y = h + THICK * 0.5;
    let x = -l - THICK * 0.5;
    for (a, b) in [([LIP - 0.12, -y], [x, -y]), ([x, -y], [x, y]), ([x, y], [LIP - 0.12, y])] {
        d.bar([a[0], a[1], z], [b[0], b[1], z], 0.024, mat::PAINT, YELLOW);
        let n = ((a[0] - b[0]).hypot(a[1] - b[1]) / 1.25).ceil() as i32;
        for j in 0..=n {
            let t = j as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            d.bar([p[0], p[1], HIGH - 0.01], [p[0], p[1], z], 0.013, mat::PAINT, YELLOW);
        }
    }
    for e in [-1f32, 1.] {
        for o in [-0.62f32, 0.62] {
            let (x, y) = (-l * 0.52 + o, e * (h + THICK + 0.012));
            let q = |a: f32, b: f32| [x - e * a, y, 0.36 + b];
            d.quad([q(-0.55, 0.), q(0.55, 0.), q(0.55, 0.36), q(-0.55, 0.36)], mat::GRATE, 0x7c7e7e);
            for b in [0., 0.36] { d.beam([x - 0.57, y, 0.36 + b], [x + 0.57, y, 0.36 + b], 0.03, 0.03, mat::STEEL, 0x8f9292); }
            for a in [-0.56, 0.56] { d.beam([x + a, y, 0.36], [x + a, y, 0.72], 0.03, 0.03, mat::STEEL, 0x8f9292); }
        }
    }
    // The lamp with two boxes grows out of the divider between the stairs and the escalator.
    let mid = i.lanes.windows(2).map(|w| (w[0].v + w[0].half + w[1].v - w[1].half) * 0.5).next();
    let (x, y, foot) = mid.map_or((-l - THICK * 0.5, 0., HIGH), |v| (-1.6, v, -0.3));
    d.bar([x, y, foot], [x, y, 4.75], 0.055, mat::PAINT, 0x3c4043);
    d.bar([x, y, foot], [x, y, foot + 1.5], 0.075, mat::PAINT, 0x3c4043);
    d.beam([x, y - 0.85, 4.7], [x, y + 0.85, 4.7], 0.06, 0.08, mat::PAINT, 0x3c4043);
    for e in [-1f32, 1.] {
        d.part([x, y + e * 0.95, 4.6], [0.42, 0.72, 0.2], mat::PAINT, 0x3c4043);
        let (a, b, z) = (0.17, 0.31, 4.596);
        let m = y + e * 0.95;
        d.quad([[x - a, m + b, z], [x + a, m + b, z], [x + a, m - b, z], [x - a, m - b, z]], mat::NIGHT, 0xffe2b4);
    }
    d.plan(-1.1, h + THICK + 0.5, colour, name);
}
/// A glass house leaning on the wall of the building beside the stairs.
fn house(d: &mut Draw, i: &Incline, k: f32, wall: i8, name: &str, lines: &[String]) {
    const LOW: f32 = 2.55;
    const TALL: f32 = 3.15;
    const DARK: u32 = 0x4b5054;
    let _ = i;
    let st = stone(Look::Glass);
    let (h, l) = (d.f.half, d.f.long);
    let w = if wall < 0 { -1. } else { 1. };
    let (a, b) = (-l - 0.35, LIP);
    let foot = -l * k - 0.4;
    // Against the house a wall of slabs, towards the street a plinth with panes on it.
    let (y0, y1) = (w * h, w * (h + 0.16));
    d.stone([a, y0.min(y1), -1.1], [b, y0.max(y1), TALL], &[if w > 0. { 0 } else { 2 }, 5], mat::CLAD, st.outer.1);
    for e in [-1f32, 1.] {
        let y = e * (h - 0.014);
        let top = if e == w { TALL } else { 0.3 };
        let (p, q) = (if e > 0. { a } else { b }, if e > 0. { b } else { a });
        d.quad([[p, y, foot], [q, y, foot], [q, y, top], [p, y, top]], mat::CLAD, st.clad);
    }
    let (y0, y1) = (-w * h, -w * (h + 0.2));
    d.stone([a, y0.min(y1), -1.1], [b, y0.max(y1), 0.3], &[if w > 0. { 2 } else { 0 }, 4, 5], mat::CLAD, st.outer.1);
    let (c0, c1) = (y0.min(y1), y0.max(y1));
    d.coping(vec2(a, c0 - 0.015), vec2(b + 0.015, c1 + 0.015), 0.3, st.cap);
    d.stone([a - 0.2, -h - 0.2, -1.1], [a, h + 0.16, 0.3], &[4, 5], mat::CLAD, st.outer.1);
    d.coping(vec2(a - 0.215, -h - 0.215), vec2(a + 0.015, h + 0.175), 0.3, st.cap);
    let base = 0.3 + CAP;
    let y = -w * (h + 0.1);
    let far = w * (h + 0.02);
    let n = ((b - a) / 1.05).round().max(2.) as usize;
    let at = |j: usize| a + 0.04 + (b - a - 0.08) * j as f32 / n as f32;
    let split = 1.72;
    for j in 0..=n {
        let x = at(j);
        d.beam([x, y, base], [x, y, LOW], 0.06, 0.06, mat::PAINT, DARK);
        d.beam([x, y, LOW], [x, far, TALL], 0.05, 0.09, mat::PAINT, DARK);
        if j == n { break; }
        let (p, q) = (x + 0.03, at(j + 1) - 0.03);
        for (z0, z1) in [(base + 0.03, split - 0.02), (split + 0.02, LOW - 0.04)] {
            d.pane([[p, y, z0], [q, y, z0], [q, y, z1], [p, y, z1]], 0xb9c8c8);
        }
        d.pane([[p, y, LOW + 0.04], [q, y, LOW + 0.04], [q, far, TALL + 0.04], [p, far, TALL + 0.04]], 0xb9c8c8);
    }
    for z in [base + 0.02, split, LOW] { d.beam([a, y, z], [b, y, z], 0.06, if z == split { 0.04 } else { 0.07 }, mat::PAINT, DARK); }
    d.beam([a, far, TALL], [b, far, TALL], 0.06, 0.09, mat::PAINT, DARK);
    // The end over the way down is glazed as well.
    let m = 3;
    for j in 0..m {
        let v = |j: usize| y + (far - y) * j as f32 / m as f32;
        let top = |j: usize| LOW + (TALL - LOW) * j as f32 / m as f32;
        d.pane([[a, v(j), base], [a, v(j + 1), base], [a, v(j + 1), top(j + 1)], [a, v(j), top(j)]], 0xb9c8c8);
        d.beam([a, v(j), base], [a, v(j), top(j)], 0.05, 0.05, mat::PAINT, DARK);
    }
    d.beam([a, y, base + 0.02], [a, far, base + 0.02], 0.05, 0.06, mat::PAINT, DARK);
    d.beam([a, y, split], [a, far, split], 0.05, 0.04, mat::PAINT, DARK);
    // Over the way in: a band with the name and the lit square before it.
    d.beam([b, y, LOW - 0.02], [b, far, LOW - 0.02], 0.08, 0.1, mat::PAINT, DARK);
    let rows = vec![Row { mark: Some((lines[0].clone(), line_colour(&lines[0]))), text: name.to_owned(), scale: 0.16 }];
    d.part([b + 0.03, 0., LOW - 0.36], [0.07, h * 2. - 0.1, 0.34], mat::PAINT, 0x24282b);
    d.sign([b + 0.07, w * 0.12, LOW - 0.35], Vec2::X, vec2((h * 2. - 0.6).min(1.9), 0.32), rows, 0x24282b);
    if lines.len() > 1 && h > 1.4 {
        d.sign([b + 0.072, -w * (h - 0.35), LOW - 0.35], Vec2::X, vec2(0.4, 0.32), vec![Row { mark: None, text: lines[1].clone(), scale: 0.19 }], line_colour(&lines[1]));
    }
    d.logo(b + 0.1, -w * (h - 0.32), LOW + 0.12, 0.6, line_colour(&lines[0]));
    // A tube along the wall, and a granite bollard at the corner.
    let (x0, x1, y, z) = (-l * 0.75, -0.4, w * (h - 0.1), 2.5);
    d.bar([x0, y, z], [x1, y, z], 0.045, mat::LAMP, 0xfff1d6);
    let at = d.f.p((x0 + x1) * 0.5, y, z);
    let along = d.f.u.extend(0.) * (x1 - x0) * 0.5;
    d.s.lamps.push(Lamp { at, along, colour: vec3(1., 0.93, 0.8) * 1.4 });
    let (x, y) = (b + 0.75, -w * (h + 0.45));
    let z = d.f.street(x, y);
    bollard(d, x, y, z);
}
fn bollard(d: &mut Draw, x: f32, y: f32, z: f32) {
    const N: usize = 12;
    let ring = |j: usize, r: f32| { let (s, c) = (j as f32 * std::f32::consts::TAU / N as f32).sin_cos(); [x + r * c, y + r * s] };
    for (r0, z0, r1, z1) in [(0.17f32, -0.2f32, 0.155f32, 0.62f32), (0.155, 0.62, 0.1, 0.72), (0.1, 0.72, 0.01, 0.75)] {
        for j in 0..N {
            let (a, b, c, e) = (ring(j, r0), ring(j + 1, r0), ring(j + 1, r1), ring(j, r1));
            let p = [[a[0], a[1], z + z0], [b[0], b[1], z + z0], [c[0], c[1], z + z1], [e[0], e[1], z + z1]].map(|q| d.f.p(q[0], q[1], q[2]));
            d.s.quads.push(Quad { p, mat: mat::HEWN, colour: 0x96928a | ROUND });
        }
    }
}
/// The rounded ends of the balustrades rise out of the paving, with the handrail running round.
fn housings(d: &mut Draw, i: &Incline) {
    const R: f32 = 0.42;
    let mut edges: Vec<f32> = Vec::new();
    for l in i.lanes.iter().filter(|l| l.kind != LaneKind::Stairs) { edges.extend([l.v - l.half - 0.05, l.v + l.half + 0.05]); }
    for v in edges {
        let mid = 0.55;
        let half = 0.1;
        let arc = |j: usize, r: f32| { let (s, c) = (std::f32::consts::FRAC_PI_2 - j as f32 * std::f32::consts::PI / 10.).sin_cos(); [mid + r * c, 0.44 + r * s] };
        // Cheeks: a straight piece and slices of the round end.
        for e in [-1f32, 1.] {
            let y = v + e * half;
            let mut face = |x0: f32, x1: f32, lo: [f32; 2], hi: [f32; 2]| {
                let p = [[x0, y, lo[0]], [x1, y, lo[1]], [x1, y, hi[1]], [x0, y, hi[0]]];
                d.quad(if e < 0. { p } else { [p[1], p[0], p[3], p[2]] }, mat::STEEL, 0xaab0b3);
            };
            face(-0.02, mid, [-0.1; 2], [0.44 + R; 2]);
            for j in 0..5 {
                let (a, b) = (arc(j, R), arc(j + 1, R));
                face(a[0], b[0] + 0.0001, [0.44 * 2. - a[1], 0.44 * 2. - b[1]], [a[1], b[1]]);
            }
        }
        // Skirt under the round end, then the rubber over it.
        for j in 0..10 {
            let (a, b) = (arc(j, R), arc(j + 1, R));
            d.quad([[a[0], v - half, a[1]], [b[0], v - half, b[1]], [b[0], v + half, b[1]], [a[0], v + half, a[1]]], mat::STEEL, 0x8b9094);
            let (p, q) = (arc(j, R + 0.045), arc(j + 1, R + 0.045));
            d.quad([[p[0], v - 0.04, p[1]], [q[0], v - 0.04, q[1]], [q[0], v + 0.04, q[1]], [p[0], v + 0.04, p[1]]], mat::RUBBER, 0x101112);
            for e in [-1f32, 1.] {
                let y = v + e * 0.04;
                let c = [[a[0], y, a[1]], [b[0], y, b[1]], [q[0], y, q[1]], [p[0], y, p[1]]];
                d.quad(if e < 0. { c } else { [c[1], c[0], c[3], c[2]] }, mat::RUBBER, 0x101112);
            }
        }
        let z = 0.44 + R + 0.045;
        d.quad([[-0.02, v - 0.04, z], [mid, v - 0.04, z], [mid, v + 0.04, z], [-0.02, v + 0.04, z]], mat::RUBBER, 0x101112);
        d.part([0.36, v, -0.02], [0.8, 0.26, 0.06], mat::STEEL, 0x8b9094);
    }
}
