//! Triangles of a station with their light baked in.
use crate::sky::Day;
use crate::bake::{Light, Lit};
use crate::layout::*;
use crate::solid::*;
use crate::text::Atlas;
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Vertex {
    pub p: [f32; 3],
    /// Normal, and which flight moves it.
    pub n: [i8; 4],
    pub uv: [f32; 2],
    /// Colour and material.
    pub skin: [u8; 4],
    /// Half floats: lamplight, share of daylight.
    pub light: [u16; 4],
    /// Where the light comes from, and how clearly.
    pub from: [i8; 4],
    /// Half floats: the size of the thing's side if its borders are edges, how far the floor
    /// (or on a floor the wall) is, and a number of its own.
    pub edge: [u16; 4],
}
pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Uint8x4, 4 => Float16x4, 5 => Snorm8x4, 6 => Float16x4],
};
#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Glass and shadows, drawn after everything solid.
    pub clear: Vec<u32>,
}
pub fn half(v: f32) -> u16 {
    let v = v.clamp(0., 60000.);
    let b = v.to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { ((v * 16_777_216.) as u32).min(1023) as u16 } else { (((e as u32) << 10) | (b >> 13 & 1023)) as u16 }
}
fn pack(n: Vec3, w: i8) -> [i8; 4] {
    let q = n * 127.;
    [q.x as i8, q.y as i8, q.z as i8, w]
}
fn skin(colour: u32, mat: u8) -> [u8; 4] {
    [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8, mat]
}
pub fn vertex(p: Vec3, n: Vec3, uv: Vec2, colour: u32, mat: u8, l: &Lit, flight: i8) -> Vertex {
    let y = l.sum.truncate().dot(vec3(0.3, 0.6, 0.1)).max(1e-3);
    let clear = (l.from.length() / y).min(1.);
    Vertex {
        p: p.into(),
        n: pack(n, flight),
        uv: uv.into(),
        skin: skin(colour, mat),
        light: [half(l.sum.x), half(l.sum.y), half(l.sum.z), half(l.sum.w)],
        from: pack(l.from.normalize_or(Vec3::Z), (clear * 127.) as i8),
        edge: [0, 0, half(REACH), 0],
    }
}
/// How far from a floor or wall dirt still gathers.
const REACH: f32 = 2.5;
pub fn rim(colour: u32, size: Vec2, near: f32, own: f32) -> [u16; 4] {
    let size = if colour & SOFT != 0 { size } else { Vec2::ZERO };
    [half(size.x), half(size.y), half(near), half(own)]
}
/// How far a wall's point is above what one can stand on, and a floor's from the next wall.
fn near(s: &Station, p: Vec3, n: Vec3) -> f32 {
    if n.z > 0.7 {
        (0..8).map(|i| s.sight(p + Vec3::Z * 0.15, Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4 + 0.1).extend(0.), REACH)).fold(REACH, f32::min)
    } else if n.z > -0.5 {
        s.sight(p + n * 0.06, -Vec3::Z, REACH)
    } else {
        REACH
    }
}
/// Cuts a convex polygon along lines across one of its texture directions.
fn slice(parts: Vec<Vec<Vec3>>, o: Vec3, d: Vec3, lines: &[f32]) -> Vec<Vec<Vec3>> {
    let mut out = Vec::new();
    for mut p in parts {
        for &x in lines {
            let (over, under) = split(&p, &Plane { n: d, d: o.dot(d) + x });
            match (over, under) {
                (Some(a), Some(b)) => {
                    out.push(b);
                    p = a;
                }
                (None, Some(b)) => {
                    p = b;
                    break;
                }
                _ => {}
            }
        }
        out.push(p);
    }
    out
}
/// Even lines with a finer pair along both borders, where light changes fastest.
fn lines(lo: f32, hi: f32, step: f32) -> Vec<f32> {
    let mut v = Vec::new();
    if hi - lo > 1.2 {
        v.extend([lo + 0.16, lo + 0.45, hi - 0.45, hi - 0.16]);
    }
    let n = ((hi - lo) / step).ceil() as i32;
    v.extend((1..n).map(|i| lo + (hi - lo) * i as f32 / n as f32));
    v.sort_by(f32::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 0.12);
    v
}
pub struct Built {
    pub mesh: Mesh,
    pub light: Light,
}
struct Draft {
    p: Vec3,
    n: Vec3,
    uv: Vec2,
    colour: u32,
    mat: u8,
    lit: u32,
    size: Vec2,
    own: f32,
}
/// How far an eye that is used to this place opens: bright halls look bright, not burnt.
/// The eye in the street and on the way down from it.
pub fn adapt_near(s: &Station, light: &Light, p: Vec3, day: &Day) -> f32 {
    let far = s.exits.iter().filter(|e| e.opening.len() > 2).map(|e| e.at.distance(p)).fold(f32::INFINITY, f32::min);
    let k = ((far - 1.5) / 13.).clamp(0., 1.);
    if k <= 0. { return day.street; }
    day.street * (adapt(s, light, p, day) / day.street).powf(k * k * (3. - 2. * k))
}
/// How much a place belongs to the street, for the grade over the picture.
pub fn outdoors(s: &Station, p: Vec3) -> f32 {
    let far = s.exits.iter().filter(|e| e.opening.len() > 2).map(|e| e.at.distance(p)).fold(f32::INFINITY, f32::min);
    let glass = if s.halls.iter().any(|h| h.panes().is_some_and(|g| g.spring > 0.)) { 0.8 } else { 0.35 };
    1. + (glass - 1.) * ((far - 1.5) / 20.).clamp(0., 1.)
}
pub fn adapt(s: &Station, light: &Light, p: Vec3, day: &Day) -> f32 {
    let sky = day.share.element_sum() / 3.;
    let sum: f32 = [Vec3::Z, Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y].iter().map(|n| {
        let l = light.at(s, p + Vec3::Z * 1.2, *n, 24).sum;
        (l.x + l.y + l.z) / 3. + l.w * sky
    }).sum::<f32>() / 5.;
    // Not all the way, so that a dim station stays dimmer than a bright one.
    0.86 * (sum.max(0.02) / 0.42).powf(-0.72).clamp(0.35, 2.2)
}
pub fn build(s: &Station, atlas: &Atlas) -> Built {
    let mut light = Light::new(s);
    light.settle(s);
    let mut drafts: Vec<Draft> = Vec::new();
    let mut points: Vec<(Vec3, Vec3)> = Vec::new();
    let mut mesh = Mesh::default();
    // Walls, floors and vaults: what is left of every piece of air.
    let ids: Vec<(usize, usize)> = s.solids.iter().enumerate().flat_map(|(i, x)| (0..x.faces.len()).map(move |j| (i, j))).collect();
    let parts = crate::bake::share(&ids, |&(i, j)| {
        let f = &s.solids[i].faces[j];
        let tunnel = s.rooms[s.solids[i].room as usize] == Space::Tunnel;
        // Drawn from rough places, an escalator may cut into a running tunnel. Nobody walks
        // from one to the other, so each keeps its walls, seen from its own side only.
        let polys = exposed(&s.solids, i, f, |k| match (tunnel, s.rooms[s.solids[k].room as usize]) {
            (true, k) => !matches!(k, Space::Hall | Space::Tunnel),
            (false, k) => k == Space::Tunnel && s.rooms[s.solids[i].room as usize] != Space::Hall,
        });
        if polys.is_empty() {
            return polys;
        }
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for p in polys.iter().flatten() {
            let q = vec2((*p - f.skin.o).dot(f.skin.u), (*p - f.skin.o).dot(f.skin.v));
            lo = lo.min(q);
            hi = hi.max(q);
        }
        let step = if tunnel { vec2(5., 2.) } else { vec2(0.95, 0.95) };
        let polys = slice(polys, f.skin.o, f.skin.u, &lines(lo.x, hi.x, step.x));
        slice(polys, f.skin.o, f.skin.v, &lines(lo.y, hi.y, step.y))
    });
    let mut weld: HashMap<(i32, i32, i32, u32), u32> = HashMap::new();
    for (&(i, j), polys) in ids.iter().zip(&parts) {
        let f = &s.solids[i].faces[j];
        let k = &f.skin;
        let (matl, colour) = if k.mat == mat::NONE { (mat::CONCRETE, 0x8a857d) } else { (k.mat, k.colour) };
        let flat = -f.plane.n;
        // Under stairs and escalators the slope itself lies out of sight, below the steps.
        let sink = if k.mat == mat::NONE && flat.z > 0.3 && s.rooms[s.solids[i].room as usize] == Space::Shaft {
            // The steps of an escalator hang lower than the straight slope near its foot.
            let c = parts_middle(polys);
            let deep = s.inclines.iter().any(|i| {
                let l = i.local(c.truncate());
                i.lanes.iter().any(|l| l.kind != LaneKind::Stairs) && l.x > 0. && l.x < i.run() && l.y.abs() < i.half + 0.1 && (i.point(l.x, 0.).z - c.z).abs() < 0.4
            });
            if deep { -0.72 } else { -0.34 }
        } else { 0. };
        let colour = if sink < 0. { 0x2b2a28 } else { colour };
        for p in polys {
            let first: Vec<u32> = p
                .iter()
                .map(|&q| {
                    let d = q - k.o;
                    let (a, b) = (d.dot(k.u), d.dot(k.v));
                    let turn = k.bend * (b - k.half);
                    let n = if k.half > 0. { (flat * turn.cos() - k.v * turn.sin()).normalize() } else { flat };
                    let w = (q * 500.).round().as_ivec3();
                    *weld.entry((w.x, w.y, w.z, (i as u32) << 6 | j as u32)).or_insert_with(|| {
                        points.push((q + flat * 0.02, n));
                        drafts.push(Draft { p: q + Vec3::Z * sink, n, uv: vec2(a, b + k.v0), colour, mat: matl, lit: points.len() as u32 - 1, size: Vec2::ZERO, own: 0. });
                        drafts.len() as u32 - 1
                    })
                })
                .collect();
            for t in 1..first.len() - 1 {
                mesh.indices.extend([first[0], first[t + 1], first[t]]); // seen from inside the air
            }
        }
    }
    // Things made of plain quads. Small ones take one sample of light.
    for (own, q) in s.quads.iter().enumerate() {
        let own = ((q.colour as usize + own / 6) * 37 % 101) as f32;
        let (a, b) = (q.p[1] - q.p[0], q.p[3] - q.p[0]);
        let n = a.cross(b).normalize_or(Vec3::Z);
        let mid = (q.p[0] + q.p[2]) * 0.5;
        let far = a.length() > 60.;
        let step = if far { 5. } else { 1.6 };
        let (nu, nv) = ((a.length() / step).ceil().clamp(1., 200.) as u32, (b.length() / step).ceil().clamp(1., 200.) as u32);
        let small = a.length().max(b.length()) < 0.75;
        let base = drafts.len() as u32;
        let to = if matches!(q.mat, mat::SHADOW | mat::GLASS) { &mut mesh.clear } else { &mut mesh.indices };
        for y in 0..=nv {
            for x in 0..=nu {
                let (u, v) = (x as f32 / nu as f32, y as f32 / nv as f32);
                let p = q.p[0].lerp(q.p[1], u).lerp(q.p[3].lerp(q.p[2], u), v);
                if !small || x + y == 0 {
                    let o = if small { mid } else { p.lerp(mid, 0.02) } + n * 0.03;
                    points.push((o, n));
                }
                let plan = |d: Vec3| p.truncate().dot(d.truncate().normalize_or(Vec2::X));
                // Paving in pieces: one pattern runs over all of them.
                let uv = if n.z > 0.7 && matches!(q.mat, mat::MOSAIC | mat::CLAD | mat::GRATE) { vec2(plan(a), plan(b)) } else if q.mat == mat::SHADOW { vec2(u, v) * 2. - 1. } else { vec2(u * a.length(), v * b.length()) };
                let n = if q.colour & ROUND != 0 {
                    let (s, c) = ((u - 0.5) * std::f32::consts::FRAC_PI_4).sin_cos();
                    n * c + a.normalize_or(Vec3::X) * s
                } else { n };
                drafts.push(Draft { p, n, uv, colour: q.colour, mat: q.mat, lit: points.len() as u32 - 1, size: vec2(a.length(), b.length()), own });
            }
        }
        for y in 0..nv {
            for x in 0..nu {
                let i = base + y * (nu + 1) + x;
                to.extend([i, i + 1, i + nu + 2, i, i + nu + 2, i + nu + 1]);
            }
        }
    }
    // Windows are bright and far apart; few rays would leave their pattern on the floor.
    let rays = if s.halls.iter().any(|h| h.panes().is_some()) { 64 } else { 24 };
    let mut lit = light.all(s, &points, rays);
    // What stands about the stairs in the street has the open sky over it.
    for ((p, n), l) in points.iter().zip(&mut lit) {
        if l.sum.w < 0.3 && s.exits.iter().any(|e| e.opening.len() > 2 && p.z > e.at.z - 0.95 && (*p - e.at).truncate().length_squared() < 400.) && !s.inside(*p) {
            *l = Lit { sum: glam::Vec4::W * (0.45 + 0.27 * n.z), from: Vec3::Z };
        }
    }
    let far = crate::bake::share(&points, |(p, n)| near(s, *p, *n));
    mesh.vertices = drafts.iter().map(|d| {
        let i = d.lit as usize;
        let near = if d.n.z.abs() < 0.7 { (far[i] + d.p.z - points[i].0.z).clamp(0., REACH) } else { far[i] };
        Vertex { edge: rim(d.colour, d.size, near, d.own), ..vertex(d.p, d.n, d.uv, d.colour, d.mat, &lit[i], 0) }
    }).collect();
    treads(s, &light, &mut mesh);
    for sign in &s.signs {
        let first = mesh.vertices.len();
        write_sign(sign, atlas, &mut mesh);
        // Outdoors a sign lies in daylight.
        if s.exits.iter().any(|e| e.opening.len() > 2 && sign.at.z > e.at.z - 0.6 && (sign.at - e.at).truncate().length_squared() < 400.) && !s.inside(sign.at + sign.right.cross(Vec3::Z) * 0.05) {
            for v in &mut mesh.vertices[first..] { v.light = [0, 0, 0, half(0.62)]; }
        }
    }
    for q in s.quads.iter().filter(|q| q.mat == mat::POSTER) {
        bill(&mut mesh, atlas, q.p, q.colour);
    }
    for (p, n) in &s.machines {
        let (r, n) = (n.perp().extend(0.), n.extend(0.));
        let mut say = |text: &str, x: f32, z: f32, deep: f32, em: f32, ink: u32| write(&mut mesh, atlas, text, *p + r * x + n * (0.25 + deep) + Vec3::Z * z, r, n, em, ink);
        for (k, (what, price)) in [("Praha 30 minut", "36 Kč"), ("Praha 90 minut", "46 Kč"), ("24 hodin", "140 Kč"), ("72 hodin", "340 Kč"), ("Zvýhodněná 30 min", "18 Kč"), ("Zvýhodněná 90 min", "23 Kč")].into_iter().enumerate() {
            let z = 1.398 - k as f32 * 0.028;
            say(what, -0.092, z, 0.01, 0.0145, 0xf2f4f5);
            say(price, 0.107, z, 0.01, 0.0145, 0x15110a);
        }
        say("Vyberte jízdenku", -0.088, 1.205, 0.01, 0.0165, 0xf2f4f5);
        say("Zpět", -0.153, 1.206, 0.01, 0.014, 0xf2f4f5);
        for (k, t) in ["Porucha? Volejte", "infolinku dopravce", "a uveďte číslo automatu"].into_iter().enumerate() { say(t, -0.2, 1.775 - k as f32 * 0.03, 0.004, 0.015, 0x1b1920); }
        say("Mince", 0.105, 1.778, 0.007, 0.018, 0xe8eaeb);
        say("Karty / Cards", 0.045, 1.07, 0.004, 0.017, 0x20303f);
    }
    for name in &s.names {
        raise(s, name, atlas, &light, &mut mesh);
    }
    Built { mesh, light }
}
pub const TREAD_RUN: f32 = 0.4;
fn parts_middle(polys: &[Vec<Vec3>]) -> Vec3 {
    let n = polys.iter().map(Vec::len).sum::<usize>().max(1);
    polys.iter().flatten().sum::<Vec3>() / n as f32
}
/// The flat part at either end of an escalator's steps.
pub const LEVEL: f32 = 0.8;
/// Escalator steps: the shader carries each one along its flight.
fn treads(s: &Station, light: &Light, mesh: &mut Mesh) {
    for (k, i) in s.inclines.iter().enumerate() {
        for lane in &i.lanes {
            let LaneKind::Moving(way) = lane.kind else { continue };
            let total = i.run() + 2. * LEVEL;
            let count = (total / TREAD_RUN).floor().max(1.) as u32;
            let pitch = total / count as f32;
            // Steep flights need higher risers than the usual ones.
            let riser = ((i.b.z - i.a.z) / (i.run() - 0.9f32.min(i.run() * 0.5)) * pitch + 0.02).max(0.24);
            let w = i.dir().perp().extend(0.);
            // The lane's light changes slowly along it: a sample every few metres.
            let tries = (count / 8 + 2) as usize;
            let probes: Vec<Lit> = (0..tries).map(|j| light.at(s, i.point((i.run() * j as f32 / (tries - 1) as f32).clamp(0.2, i.run() - 0.2), lane.v) + Vec3::Z * 0.15, Vec3::Z, 24)).collect();
            for j in 0..count {
                let at = j as f32 * pitch;
                let l = probes[(at / total * (tries - 1) as f32).round() as usize];
                let half = lane.half - 0.004;
                let code = (k + 1) as i8 * if way < 0 { -1 } else { 1 };
                let mut quad = |q: [Vec3; 4], n: Vec3| {
                    let base = mesh.vertices.len() as u32;
                    for p in q {
                        // Local to the step: along, across, up. The shader adds the flight.
                        let mut v = vertex(vec3(p.x, lane.v + p.y, p.z), n, vec2(at, p.x), 0x8c9195, mat::TREAD, &l, code);
                        v.from = pack(n.x * i.dir().extend(0.) + n.y * w + n.z * Vec3::Z, 60);
                        mesh.vertices.push(v);
                    }
                    mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                };
                quad([vec3(0., -half, 0.), vec3(pitch, -half, 0.), vec3(pitch, half, 0.), vec3(0., half, 0.)], Vec3::Z);
                quad([vec3(0., half, -riser), vec3(0., -half, -riser), vec3(0., -half, 0.), vec3(0., half, 0.)], -Vec3::X);
            }
        }
    }
}
/// One line of text from `at`, along `right`, facing `n`.
#[allow(clippy::too_many_arguments)]
pub fn write(mesh: &mut Mesh, atlas: &Atlas, text: &str, at: Vec3, right: Vec3, n: Vec3, em: f32, ink: u32) {
    let up = n.cross(right);
    let lit = Lit { sum: glam::vec4(1., 1., 1., 0.), from: n };
    let mut x = 0.;
    for c in text.chars() {
        let g = atlas.glyph(c);
        if g.uv[2] > 0. {
            let b = g.box_.map(|v| v * em);
            let base = mesh.vertices.len() as u32;
            for (px, py, u, v) in [(b[0], b[1], g.uv[0], g.uv[3]), (b[2], b[1], g.uv[2], g.uv[3]), (b[2], b[3], g.uv[2], g.uv[1]), (b[0], b[3], g.uv[0], g.uv[1])] {
                mesh.vertices.push(vertex(at + right * (x + px) + up * py, n, vec2(u, v), ink, mat::TEXT, &lit, 0));
            }
            mesh.clear.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        x += g.advance * em;
    }
}
/// The words on a printed poster. All events are made up.
pub fn bill(mesh: &mut Mesh, atlas: &Atlas, p: [Vec3; 4], seed: u32) {
    const WORDS: [[&str; 3]; 14] = [
        ["Jaro v parku", "koncerty pod širým nebem", "vstup volný"], ["Noc muzeí", "otevřeno do jedné ráno", "jedna vstupenka"],
        ["Trhy na náměstí", "zelenina, sýry, květiny", "každou sobotu"], ["Kurzy plavání", "pro děti i dospělé", "zápis od září"],
        ["Čti cestou", "nové knihy v pobočkách", "městská knihovna"], ["Výstava hodin", "čas a jeho stroje", "do konce června"],
        ["Divadlo pod mostem", "nová sezona začíná", "předprodej v pokladně"], ["Zvonkohra", "festival staré hudby", "deset večerů"],
        ["Na kole do práce", "přidej se v květnu", "celá Praha šlape"], ["Hvězdárna", "léto pod oblohou", "pozorování od devíti"],
        ["Pusť sednout", "někdo to potřebuje víc", "děkujeme"], ["Sbor hledá hlasy", "zkoušky každé úterý", "přijď si zazpívat"],
        ["Kino na střeše", "filmy pro letní večery", "začínáme po setmění"], ["Dílna dřeva", "vyrob si vlastní židli", "víkendové kurzy"],
    ];
    let (right, up) = (p[1] - p[0], p[3] - p[0]);
    let (w, h) = (right.length(), up.length());
    let (r, n) = (right / w, right.cross(up).normalize());
    let words = WORDS[(seed >> 9) as usize % WORDS.len()];
    let wide = w > h;
    for (i, (text, y, em)) in [(words[0], 0.82f32, 0.12f32), (words[1], 0.74, 0.055), (words[2], 0.235, 0.05)].into_iter().enumerate() {
        let (y, em) = if wide { ([0.56, 0.22, 0.22][i], [0.34, 0.2, 0.][i]) } else { (y, em) };
        let em = (em * h).min(w * 0.84 / atlas.width(text).max(0.1));
        if em > 0.004 { write(mesh, atlas, text, p[0] + right * 0.08 + up * y + n * 0.004, r, n, em, 0xe9e9e4) }
    }
}
/// Raised letters on a smooth plate, with the line's square after them.
fn raise(s: &Station, name: &Name, atlas: &Atlas, light: &Light, mesh: &mut Mesh) {
    let high = name.high;
    let r = name.right;
    let n = r.cross(Vec3::Z).normalize();
    let em = high * 0.86;
    let wide = ((atlas.width(&name.text) * em + 0.9) / 0.42).ceil() * 0.42;
    let lit = light.at(s, name.at + Vec3::Z * high * 0.5 + n * 0.1, n, 48);
    let mut quad = |a: Vec3, w: Vec3, h: Vec3, colour: u32, m: u8| {
        let base = mesh.vertices.len() as u32;
        for (p, t) in [(a, vec2(0., 0.)), (a + w, vec2(w.length(), 0.)), (a + w + h, vec2(w.length(), h.length())), (a + h, vec2(0., h.length()))] {
            mesh.vertices.push(vertex(p, n, t, colour, m, &lit, 0));
        }
        mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    let corner = name.at - r * wide * 0.5;
    if let Some(plate) = name.plate {
        quad(corner, r * wide, Vec3::Z * high, plate, mat::STRIP);
    }
    let side = corner + r * (atlas.width(&name.text) * em + 0.32) + Vec3::Z * high * 0.21 + n * 0.03;
    quad(side + r * 0.012 - Vec3::Z * 0.012 - n * 0.015, r * high * 0.58, Vec3::Z * high * 0.58, 0x16181a, mat::PAINT);
    quad(side, r * high * 0.58, Vec3::Z * high * 0.58, name.line, mat::PAINT);
    for k in 0..6 {
        let front = k == 5;
        let first = mesh.vertices.len();
        let ink = if front { name.ink } else { (name.ink >> 2) & 0x3f3f3f };
        write(mesh, atlas, &name.text, corner + r * 0.2 + Vec3::Z * high * 0.21 + n * (0.004 + k as f32 * 0.007), r, n, em, ink);
        for v in &mut mesh.vertices[first..] {
            *v = Vertex { skin: skin(ink, mat::LETTER), ..vertex(v.p.into(), n, v.uv.into(), ink, mat::LETTER, &lit, 0) };
        }
    }
}
fn write_sign(sign: &Sign, atlas: &Atlas, mesh: &mut Mesh) {
    let up = Vec3::Z;
    let n = sign.right.cross(up).normalize();
    let lit = Lit { sum: glam::vec4(1., 1., 1., 0.), from: n };
    let mut quad = |a: Vec3, w: Vec3, h: Vec3, uv: [f32; 4], colour: u32, m: u8| {
        let base = mesh.vertices.len() as u32;
        let n = w.cross(h).normalize();
        let lit = Lit { from: n, ..lit };
        for (p, t) in [(a, vec2(uv[0], uv[3])), (a + w, vec2(uv[2], uv[3])), (a + w + h, vec2(uv[2], uv[1])), (a + h, vec2(uv[0], uv[1]))] {
            mesh.vertices.push(vertex(p, n, t, colour, m, &lit, 0));
        }
        let i = [base, base + 1, base + 2, base, base + 2, base + 3];
        if m == mat::TEXT { mesh.clear.extend(i) } else { mesh.indices.extend(i) }
    };
    let r = sign.right;
    let corner = sign.at - r * sign.size.x * 0.5;
    quad(corner, r * sign.size.x, up * sign.size.y, [0.; 4], sign.back, mat::SIGN);
    // Its back is the same plate without letters.
    quad(corner + r * sign.size.x - n * 0.03, -r * sign.size.x, up * sign.size.y, [0.; 4], sign.back, mat::SIGN);
    let light = (sign.back >> 8 & 255) > 128;
    let ink = if light { 0x15181c } else { 0xf6f5ef };
    let high: f32 = sign.rows.iter().map(|r| r.scale * 1.5).sum();
    let mut y = (sign.size.y + high) * 0.5;
    for row in &sign.rows {
        let em = row.scale * 1.25;
        y -= row.scale * 1.5;
        let mark = row.mark.as_ref().map_or(0., |m| (atlas.width(&m.0) * em * 0.8).max(row.scale * 0.9) + row.scale * 0.4);
        let mut x = if light { (sign.size.x - mark - row.scale * 0.35 - atlas.width(&row.text) * em) * 0.5 } else { 0.12 * sign.size.x.min(1.) };
        let line = y + row.scale * 0.42;
        let write = |text: &str, x: &mut f32, em: f32, line: f32, ink: u32, quad: &mut dyn FnMut(Vec3, Vec3, Vec3, [f32; 4], u32, u8)| {
            for c in text.chars() {
                let g = atlas.glyph(c);
                if g.uv[2] > 0. {
                    let b = g.box_.map(|v| v * em);
                    quad(corner + r * (*x + b[0]) + up * (line + b[1]) + n * 0.012, r * (b[2] - b[0]), up * (b[3] - b[1]), g.uv, ink, mat::TEXT);
                }
                *x += g.advance * em;
            }
        };
        if let Some((text, colour)) = &row.mark {
            let h = row.scale * 1.2;
            quad(corner + r * x + up * (y + row.scale * 0.15) + n * 0.006, r * mark, up * h, [-1., -1., 1., 1.], *colour, if text.chars().count() == 1 { mat::ROUNDEL } else { mat::SIGN });
            let own = atlas.width(text) * em * 0.8;
            let mut at = x + (mark - own) * 0.5;
            let dark = *colour == line_colour("B");
            write(text, &mut at, em * 0.8, line + em * 0.04, if dark { 0x15181c } else { 0xffffff }, &mut quad);
            x += mark + row.scale * 0.35;
        }
        write(&row.text, &mut x, em, line, ink, &mut quad);
    }
}
