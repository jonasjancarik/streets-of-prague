//! One description → the spaces, floors, barriers, lamps, signs and routes of a
//! station. Everything the player sees, hears or bumps into starts here.
use crate::desc::*;
use crate::solid::*;
use glam::{Vec2, Vec3, vec2, vec3};
use std::collections::{BTreeMap, BinaryHeap};

pub mod mat {
    pub const NONE: u8 = 0;
    pub const FLOOR: u8 = 1;
    pub const TILE: u8 = 2;
    pub const LENS: u8 = 3;
    pub const PANEL: u8 = 4;
    pub const CONCRETE: u8 = 5;
    pub const PLASTER: u8 = 6;
    pub const GLASS: u8 = 7;
    pub const LAMP: u8 = 8;
    /// The hole in the pavement: the city shows through it.
    pub const OPENING: u8 = 9;
    pub const DOOR: u8 = 10;
    pub const TUNNEL: u8 = 11;
    pub const TRACKBED: u8 = 12;
    pub const SLATS: u8 = 13;
    pub const PAINT: u8 = 14;
    pub const STEEL: u8 = 15;
    pub const SIGN: u8 = 16;
    pub const RUBBER: u8 = 17;
    pub const WOOD: u8 = 18;
    pub const DAYLIGHT: u8 = 19;
    pub const TREAD: u8 = 20;
    pub const LINE: u8 = 21;
    pub const STONE: u8 = 22;
    pub const SEAT: u8 = 23;
    pub const WINDOW: u8 = 24;
    pub const TEXT: u8 = 25;
    /// Windows and glass roofs with the open sky behind.
    pub const PANE: u8 = 45;
    /// Round columns of polished steel, see `column`.
    pub const MIRROR: u8 = 46;
    pub const ROUNDEL: u8 = 26;
    pub const SHADOW: u8 = 27;
    pub const BELT: u8 = 28;
    pub const BODY: u8 = 29;
    pub const SCREEN: u8 = 30;
    /// Smooth plates in long strips with dark grooves between them.
    pub const STRIP: u8 = 31;
    /// Plates dented inwards; LENS bulges out.
    pub const DENT: u8 = 32;
    pub const STUDS: u8 = 33;
    /// White lining of escalator tunnels.
    pub const SHELL: u8 = 34;
    /// Upright stainless profiles.
    pub const RIB: u8 = 35;
    pub const POSTER: u8 = 36;
    pub const LETTER: u8 = 37;
    pub const PLAN: u8 = 38;
    /// Horizontal bars with dark gaps.
    pub const BARS: u8 = 39;
    /// Coloured glass in front of a wall.
    pub const GLAZE: u8 = 40;
    /// Glazed ceramic with upright flutes, in tall pieces.
    pub const FLUTE: u8 = 41;
    /// Concrete cast in upright ribs.
    pub const FURROW: u8 = 42;
    /// Ceramic slats laid aslant with dark gaps, turning from field to field.
    pub const SLANT: u8 = 43;
    /// Sawn granite outdoors: one piece, and walls clad with large slabs of it.
    pub const HEWN: u8 = 47;
    pub const CLAD: u8 = 48;
    /// Concrete with its pebbles washed bare.
    pub const AGGREGATE: u8 = 49;
    /// Small cobbles laid in rows.
    pub const MOSAIC: u8 = 50;
    /// Bars of a grating over a dark hollow.
    pub const GRATE: u8 = 51;
    /// The metro's arrow on a lit square.
    pub const LOGO: u8 = 52;
    /// A lamp that burns after dark.
    pub const NIGHT: u8 = 53;
}
pub const RAIL: f32 = 1.1; // floor above rail head
pub const BED: f32 = 1.42; // floor above ballast
pub const EDGE: f32 = 1.45; // track axis to platform edge
pub const TUNNEL: f32 = 230.;
pub const ESCALATOR_SPEED: f32 = 0.65;
const BODY: f32 = 0.24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Space {
    Corridor,
    Vestibule,
    Shaft,
    Hall,
    Tunnel,
    Lift,
}
#[derive(Clone, Debug)]
pub struct Walk {
    pub plan: Vec<Vec2>,
    pub z: f32,
    pub slope: Vec2,
    pub incline: Option<usize>,
}
impl Walk {
    pub fn at(&self, p: Vec2) -> f32 {
        self.z + self.slope.dot(p)
    }
    pub fn has(&self, p: Vec2) -> bool {
        let n = self.plan.len();
        (0..n).all(|i| (self.plan[(i + 1) % n] - self.plan[i]).perp_dot(p - self.plan[i]) >= -1e-3)
    }
    pub fn strip(a: Vec3, b: Vec3, half: f32) -> Self {
        let d = b.truncate() - a.truncate();
        let u = d.normalize_or(Vec2::X);
        let s = u.perp() * half;
        let (p, q) = (a.truncate(), b.truncate());
        let slope = u * (b.z - a.z) / d.length().max(1e-3);
        Self { plan: vec![p - s, q - s, q + s, p + s], z: a.z - slope.dot(p), slope, incline: None }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Barrier {
    pub a: Vec3,
    pub b: Vec3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaneKind {
    Stairs,
    /// +1 up, -1 down, 0 standing still.
    Moving(i8),
}
#[derive(Clone, Copy, Debug)]
pub struct Lane {
    pub v: f32,
    pub half: f32,
    pub kind: LaneKind,
}
#[derive(Clone, Debug)]
pub struct Incline {
    /// Lower and upper end of the slope.
    pub a: Vec3,
    pub b: Vec3,
    pub half: f32,
    pub height: f32,
    pub steps: u32,
    pub lanes: Vec<Lane>,
    pub exit: Option<usize>,
}
impl Incline {
    pub fn dir(&self) -> Vec2 {
        (self.b - self.a).truncate().normalize_or(Vec2::X)
    }
    pub fn run(&self) -> f32 {
        (self.b - self.a).truncate().length()
    }
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.a.truncate();
        vec2(d.dot(self.dir()), d.dot(self.dir().perp()))
    }
    pub fn point(&self, s: f32, v: f32) -> Vec3 {
        self.a.lerp(self.b, s / self.run()) + (self.dir().perp() * v).extend(0.)
    }
    /// The top of the step under a point `x` along a lane. People are moved along the
    /// smooth slope; the steps drawn over it stand up to a whole rise higher.
    pub fn tread(&self, x: f32, kind: LaneKind, time: f32) -> f32 {
        let (run, high) = (self.run(), self.b.z - self.a.z);
        match kind {
            LaneKind::Stairs => {
                let n = self.steps.max(1) as f32;
                self.a.z + high / n * ((x / run * n).floor() + 1.).clamp(0., n)
            }
            // The same path as in station.wgsl.
            LaneKind::Moving(way) => {
                let total = run + 2. * crate::mesh::LEVEL;
                let pitch = total / (total / crate::mesh::TREAD_RUN).floor().max(1.);
                let s = x + crate::mesh::LEVEL;
                let gone = way as f32 * ESCALATOR_SPEED * run / self.a.distance(self.b) * time;
                let mid = (s - (s - gone).rem_euclid(pitch) + 0.2 - crate::mesh::LEVEL).clamp(0., run);
                let ease = 0.9f32.min(run * 0.5);
                let q = if mid < ease { mid * mid * 0.5 / ease } else if mid > run - ease { run - ease - (run - mid).powi(2) * 0.5 / ease } else { mid - ease * 0.5 };
                self.a.z + high * q / (run - ease)
            }
        }
    }
    /// Plan speed that a moving lane gives to whoever stands on it.
    pub fn carry(&self, p: Vec3) -> Vec2 {
        let l = self.local(p.truncate());
        if l.x < 0.2 || l.x > self.run() - 0.2 || (self.point(l.x, 0.).z - p.z).abs() > 0.4 {
            return Vec2::ZERO;
        }
        self.lanes.iter().find(|k| (k.v - l.y).abs() < k.half).map_or(Vec2::ZERO, |k| match k.kind {
            LaneKind::Moving(way) => self.dir() * way as f32 * ESCALATOR_SPEED * self.run() / self.a.distance(self.b),
            LaneKind::Stairs => Vec2::ZERO,
        })
    }
}
#[derive(Clone, Debug)]
pub struct Lift {
    pub at: Vec2,
    pub z: [f32; 2],
    /// Towards the corridor, at the bottom and at the top.
    pub face: [Vec2; 2],
    pub exit: Option<usize>,
}
impl Lift {
    /// The side of the square cabin nearest to the corridor on a level.
    pub fn door(&self, k: usize) -> Vec2 {
        let u = self.face[0];
        [u, u.perp(), -u, -u.perp()].into_iter().max_by(|a, b| a.dot(self.face[k]).total_cmp(&b.dot(self.face[k]))).unwrap_or(u)
    }
}
#[derive(Clone, Debug)]
pub struct Exit {
    pub node: usize,
    pub name: String,
    pub street: String,
    pub leads: Leads,
    pub at: Vec3,
    /// Out into the street.
    pub dir: Vec2,
    pub opening: Vec<Vec3>,
    pub lift: Option<usize>,
    pub look: Look,
    pub wall: i8,
}
impl Exit {
    /// The last place inside, right at the street.
    pub fn threshold(&self) -> Vec3 {
        if self.lift.is_some() { self.at } else { self.at - (self.dir * 0.3).extend(0.) }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Trivault,
    Vault,
    Box,
}
#[derive(Clone, Debug)]
pub struct Hall {
    pub desc: HallDesc,
    pub form: Form,
    pub at: Vec2,
    pub dir: Vec2,
    pub z: [f32; 2],
    pub length: f32,
    pub gap: f32,
    pub island: bool,
    /// Half-width of the middle bore, its extent and the portals along it.
    pub bore: f32,
    pub reach: [f32; 2],
    pub portals: Vec<f32>,
    pub height: f32,
    pub columns: Vec<Vec2>,
    /// (u, v) where routes come onto the platforms, with the node they come from.
    pub mouths: Vec<(usize, Vec2)>,
}
impl Hall {
    pub fn point(&self, u: f32, v: f32, z: f32) -> Vec3 {
        (self.at + self.dir * u + self.dir.perp() * v).extend(z)
    }
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.at;
        vec2(d.dot(self.dir), d.dot(self.dir.perp()))
    }
    /// Where the sun comes in, if anywhere; the walls of a station over two floors are left out.
    pub fn panes(&self) -> Option<Panes> {
        let st = &self.desc.style;
        if !st.daylight || self.z[0] != self.z[1] || self.form == Form::Trivault {
            return None;
        }
        let mut out = Panes { half: if self.island { self.gap * 0.5 + 2. } else { self.platform().1 }, spring: self.spring(), ridge: st.skylight.unwrap_or(0.) * 0.5, band: [0.; 2], sides: [true; 2] };
        if let Some(s) = st.glazed { out.sides = [s < 0, s > 0] }
        let mut z = 0.;
        for c in if st.rows.is_empty() { vec![] } else { courses(st, 0) } {
            if c.paint.mat == mat::PANE { out.band = [z, (z + c.high).min(self.height)] }
            z += c.high;
        }
        (out.spring > 0. || out.ridge > 0. || out.band[1] > 0.).then_some(out)
    }
    /// How high the walls go under a vault of glass, 0 without one.
    fn spring(&self) -> f32 {
        let st = &self.desc.style;
        if !(st.daylight && st.ceiling.finish == "glass") { return 0. }
        let walls = if st.rows.is_empty() { 0. } else { courses(st, 0).iter().map(|c| c.high).sum::<f32>() };
        walls.clamp(1.6, self.height * 0.5)
    }
    /// 0 for the track on the right of `dir`, 1 for the left; as `desc.tracks`.
    pub fn track(&self, side: i8) -> usize {
        self.desc.tracks.iter().position(|t| t.side == side).unwrap()
    }
    pub fn floor(&self, side: i8) -> f32 {
        self.z[self.track(side)]
    }
    /// From the axis to a platform's edge, and to its back.
    pub fn platform(&self) -> (f32, f32) {
        if self.island {
            let back = if self.form == Form::Trivault { self.bore + 0.9 } else { 0. };
            (self.gap * 0.5 - EDGE, back)
        } else {
            (self.gap * 0.5 + EDGE, self.gap * 0.5 + EDGE + 4.6)
        }
    }
    /// The two platforms lie one above the other.
    fn stacked(&self) -> bool {
        !self.island && (self.z[0] - self.z[1]).abs() > 2.5
    }
    /// Signed: the edge of a side's platform and its back. Where the platforms are
    /// stacked, the upper one reaches over the lower track.
    pub fn deck(&self, side: i8) -> (f32, f32) {
        let s = side as f32;
        let (edge, back) = self.platform();
        if self.stacked() && self.floor(side) > self.floor(-side) {
            let e = s * (self.gap * 0.5 - EDGE);
            return (e, e - s * 4.6);
        }
        (edge * s, back * s)
    }
    /// From the platform to its track, across the hall.
    pub fn out(&self, side: i8) -> f32 {
        (side as f32 * self.gap * 0.5 - self.deck(side).0).signum()
    }
    /// Where people stand to wait, away from the edge.
    pub fn lane(&self, side: i8) -> f32 {
        let (edge, back) = self.deck(side);
        let mid = (edge + back) * 0.5;
        if self.island { side as f32 * (edge.abs() - 1.3).max(mid.abs()) } else { mid }
    }
    /// Metres from one passage between the vaults to the next.
    pub fn pitch(&self) -> f32 {
        if self.desc.style.open_columns { self.desc.style.column_spacing.unwrap_or(6.) } else { 7. }
    }
    /// Half the width of such a passage.
    pub fn portal(&self) -> f32 {
        if self.desc.style.open_columns { self.pitch() * 0.5 - 0.5 } else { 2. }
    }
    /// Whose platform a place across the hall belongs to.
    pub fn side(&self, v: f32) -> i8 {
        if (v - self.lane(-1)).abs() < (v - self.lane(1)).abs() { -1 } else { 1 }
    }
}
/// Set over a colour: the four borders are the edges of a thing, a little round and worn.
pub const SOFT: u32 = 1 << 24;
/// Set over a colour: one of the eight sides of a round bar.
pub const ROUND: u32 = 1 << 25;
#[derive(Clone, Debug)]
pub struct Quad {
    pub p: [Vec3; 4],
    pub mat: u8,
    pub colour: u32,
}
/// Glass in a hall: metres from its middle and from its floor.
#[derive(Clone, Copy, Debug)]
pub struct Panes {
    pub half: f32,
    pub spring: f32,
    pub ridge: f32,
    pub band: [f32; 2],
    /// Whether the left and the right wall have the windows.
    pub sides: [bool; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vec3,
    pub along: Vec3,
    pub colour: Vec3,
}
#[derive(Clone, Debug)]
pub struct Sign {
    pub at: Vec3,
    /// To the reader's right.
    pub right: Vec3,
    pub size: Vec2,
    pub rows: Vec<Row>,
    pub back: u32,
    /// The way it shows, for the check that signs lead where they say.
    pub leads: Option<(usize, usize)>,
}
/// A station's name in raised letters on the wall behind the track.
#[derive(Clone, Debug)]
pub struct Name {
    /// Middle of the lower edge of its plate.
    pub at: Vec3,
    pub right: Vec3,
    pub text: String,
    pub high: f32,
    pub plate: Option<u32>,
    pub ink: u32,
    pub line: u32,
}
#[derive(Clone, Debug)]
pub struct Row {
    /// A coloured roundel in front of the text (line letter or exit).
    pub mark: Option<(String, u32)>,
    pub text: String,
    pub scale: f32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Goal {
    Exit(usize),
    /// hall, side
    Track(usize, i8),
}
#[derive(Clone, Debug)]
pub struct Way {
    pub to: usize,
    pub cost: f32,
    pub kind: WayKind,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WayKind {
    Floor,
    /// incline, going up
    Slope(usize, bool),
    Lift(usize),
}
pub struct Station {
    pub desc: Desc,
    pub solids: Vec<Solid>,
    pub rooms: Vec<Space>,
    pub walks: Vec<Walk>,
    pub barriers: Vec<Barrier>,
    pub inclines: Vec<Incline>,
    pub lifts: Vec<Lift>,
    pub halls: Vec<Hall>,
    pub exits: Vec<Exit>,
    pub quads: Vec<Quad>,
    pub lamps: Vec<Lamp>,
    pub signs: Vec<Sign>,
    pub names: Vec<Name>,
    /// Position of every description node, and the ways that leave it.
    pub places: Vec<Vec3>,
    pub ways: Vec<Vec<Way>>,
    pub gates: Vec<(Vec3, Vec2)>,
    /// Ticket machines and which way they face.
    pub machines: Vec<(Vec3, Vec2)>,
    grid: Grid,
}
/// Buckets of 4 m for floors, barriers and air.
#[derive(Default)]
struct Grid {
    lo: Vec2,
    size: [usize; 2],
    walks: Vec<Vec<u32>>,
    barriers: Vec<Vec<u32>>,
    solids: Vec<Vec<u32>>,
}
const CELL: f32 = 4.;
impl Grid {
    fn cell(&self, p: Vec2) -> Option<usize> {
        let q = (p - self.lo) / CELL;
        (q.x >= 0. && q.y >= 0. && (q.x as usize) < self.size[0] && (q.y as usize) < self.size[1])
            .then(|| q.y as usize * self.size[0] + q.x as usize)
    }
    fn put(size: [usize; 2], origin: Vec2, into: &mut [Vec<u32>], id: u32, lo: Vec2, hi: Vec2) {
        let a = ((lo - origin) / CELL).max(Vec2::ZERO);
        let b = ((hi - origin) / CELL).max(Vec2::ZERO);
        for y in a.y as usize..=(b.y as usize).min(size[1] - 1) {
            for x in a.x as usize..=(b.x as usize).min(size[0] - 1) {
                into[y * size[0] + x].push(id);
            }
        }
    }
}

fn paint(mat: u8, colour: u32) -> Paint {
    Paint { mat, colour }
}
fn finish(name: &str) -> u8 {
    match name {
        "aluminium_lens" => mat::LENS,
        "glass" => mat::GLAZE,
        "bars" => mat::BARS,
        "fluted" => mat::FLUTE,
        "slanted" => mat::SLANT,
        "ribbed_concrete" => mat::FURROW,
        "ceramic" | "tile" => mat::TILE,
        "stone" | "marble" => mat::STONE,
        "metal_panel" => mat::PANEL,
        "ribbed_steel" => mat::RIB,
        "polished_steel" => mat::MIRROR,
        "strips" => mat::STRIP,
        "concrete" => mat::CONCRETE,
        _ => mat::PLASTER,
    }
}
fn rect(half: f32, h: f32, floor: Paint, wall: Paint, top: Paint) -> Vec<(Vec2, Paint)> {
    vec![(vec2(-half, 0.), floor), (vec2(half, 0.), wall), (vec2(half, h), top), (vec2(-half, h), wall)]
}
fn arch(half: f32, spring: f32, rise: f32, n: usize, floor: Paint, wall: Paint, top: Paint) -> Vec<(Vec2, Paint)> {
    let mut out = vec![(vec2(-half, 0.), floor), (vec2(half, 0.), wall)];
    for i in 0..=n {
        let t = i as f32 / n as f32 * std::f32::consts::PI;
        out.push((vec2(half * t.cos(), spring + rise * t.sin()), if i == n { wall } else { top }));
    }
    out
}
fn shift(mut s: Vec<(Vec2, Paint)>, by: Vec2) -> Vec<(Vec2, Paint)> {
    for p in &mut s {
        p.0 += by;
    }
    s
}
/// Height of one row of plates.
const ROW: f32 = 0.42;
const HEAD: f32 = 2.35;
/// How far a hipped ceiling rises, and half the width of its dark middle.
const HIP: f32 = 0.75;
const TROUGH: f32 = 1.5;
/// Points along a curve: the first after `first` metres, then every `step`.
fn stride(curve: &[Vec2], first: f32, step: f32) -> Vec<Vec2> {
    let mut out = vec![curve[0]];
    let (mut left, total) = (first, curve.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>());
    let mut done = 0.;
    for w in curve.windows(2) {
        let len = w[0].distance(w[1]);
        let mut at = left;
        while at <= len {
            if total - done - at > step * 0.4 {
                out.push(w[0].lerp(w[1], at / len.max(1e-4)));
            }
            at += step;
        }
        left = at - len;
        done += len;
    }
    out.push(*curve.last().unwrap());
    out
}
fn flank(r: f32, spring: f32, top: f32) -> Vec<Vec2> {
    let mut c = vec![vec2(r, 0.)];
    c.extend((0..=24).map(|i| {
        let (s, k) = (i as f32 / 24. * std::f32::consts::FRAC_PI_2).sin_cos();
        vec2(r * k, spring + (top - spring) * s)
    }));
    c
}
/// One course of the wall: how high, how dressed, and whether the name stands on it.
#[derive(Clone, Copy)]
struct Course {
    high: f32,
    paint: Paint,
    name: bool,
}
/// The courses behind the track from the platform's level up. Written as
/// `[!]kind#colour[:metres]`, `!` where the name stands.
fn dressing(kind: &str) -> u8 {
    match kind {
        "=" => mat::STRIP,
        "+" => mat::LENS,
        "-" => mat::DENT,
        "p" => mat::PANEL,
        "s" => mat::STONE,
        "t" => mat::TILE,
        "f" => mat::FLUTE,
        "d" => mat::SLANT,
        "g" => mat::GLAZE,
        "h" => mat::BARS,
        "w" => mat::PANE,
        _ => mat::CONCRETE,
    }
}
/// Letters nobody could read against their wall are cast in a lighter metal, or a darker one.
fn legible(ink: u32, wall: u32) -> u32 {
    let l = |c: u32| crate::bake::rgb(c).dot(vec3(0.21, 0.72, 0.07)) + 0.03;
    let w = l(wall);
    let to = if w < 0.2 { 0xe2ded2 } else { 0x1c1a18 };
    (0..=8).map(|k| mix(ink, to, k as f32 / 8.)).find(|c| (l(*c) / w).max(w / l(*c)) > 3.2).unwrap_or(to)
}
/// The upright strips over a wall `len` long, from its middle: where, how wide, how dressed.
fn bands(st: &Style, len: f32, reach: [f32; 2]) -> Vec<(f32, f32, Paint, [f32; 2])> {
    let one: Vec<(f32, Option<(Paint, [f32; 2])>)> = st.bands.iter().map(|b| {
        let mut parts = b.split(':');
        let b = parts.next().unwrap();
        let size: Vec<f32> = parts.map(|p| p.parse().expect("size of a band")).collect();
        let dress = (b != "-").then(|| (paint(dressing(&b[..1]), Finish { colour: b[1..].into(), ..Default::default() }.rgb(0)), if size.len() > 2 { [size[1], size[2]] } else { reach }));
        (size[0], dress)
    }).collect();
    let all: f32 = one.iter().map(|b| b.0).sum();
    if all < 0.1 { return vec![] }
    let n = (len / all).floor();
    let mut u = -n * all * 0.5;
    let mut out = Vec::new();
    for _ in 0..n as u32 {
        for (wide, dress) in &one {
            if let Some((p, high)) = dress { out.push((u, *wide, *p, *high)) }
            u += wide;
        }
    }
    out
}
fn courses(st: &Style, line: u32) -> Vec<Course> {
    let wall = st.wall.rgb(line);
    let of = |mat_, colour, name| Course { high: ROW, paint: paint(mat_, colour), name };
    if st.rows.is_empty() {
        if st.wall.finish != "aluminium_lens" {
            return vec![Course { high: 2.4, paint: paint(finish(&st.wall.finish), wall), name: false }];
        }
        let (a, b) = (st.wall.accent(line), mix(st.wall.accent(line), 0xd8dcd8, 0.45));
        return vec![of(mat::STRIP, wall, false), of(mat::DENT, b, false), of(mat::DENT, a, true), of(mat::DENT, b, false)];
    }
    st.rows.iter().map(|r| {
        let (name, r) = r.strip_prefix('!').map_or((false, r.as_str()), |r| (true, r));
        let (r, high) = r.split_once(':').map_or((r, ROW), |(r, h)| (r, h.parse().expect("height of a course")));
        let (kind, colour) = r.split_at(1);
        Course { high, paint: paint(dressing(kind), Finish { colour: colour.into(), ..Default::default() }.rgb(wall)), name }
    }).collect()
}
/// Splits the upright walls of a section into the courses.
fn coursed(section: Vec<(Vec2, Paint)>, courses: &[Course]) -> Vec<(Vec2, Paint)> {
    let n = section.len();
    let mut out = Vec::new();
    for i in 0..n {
        let ((p, own), q) = (section[i], section[(i + 1) % n].0);
        if (p.x - q.x).abs() > 1e-3 || (p.y - q.y).abs() < 0.5 {
            out.push((p, own));
            continue;
        }
        let (lo, hi) = (p.y.min(q.y), p.y.max(q.y));
        let mut marks: Vec<(f32, Paint)> = Vec::new();
        let mut y = lo;
        for c in courses {
            if hi - y < 0.05 { break }
            marks.push((y, c.paint));
            y += c.high;
        }
        if hi - y > 0.05 { marks.push((y, own)) }
        if q.y > p.y {
            out.extend(marks.iter().map(|m| (vec2(p.x, m.0), m.1)));
        } else {
            let tops: Vec<f32> = marks.iter().skip(1).map(|m| m.0).chain([hi]).collect();
            out.extend(marks.iter().zip(&tops).rev().map(|(m, t)| (vec2(p.x, *t), m.1)));
        }
    }
    out
}
/// Leaves the windows only in one wall of a section, 1 the right one; the other gets `blank`.
fn windows(section: &mut [(Vec2, Paint)], side: i8, blank: Paint) {
    for p in section.iter_mut().filter(|p| p.1.mat == mat::PANE && p.0.x * side as f32 <= 0.) {
        p.1 = blank;
    }
}
/// A platform vault with its track on the right: rows of plates over the track, a
/// pillar line on the left.
fn side_vault(r: f32, top: f32, floor: Paint, pillar: Paint, st: &Style, line: u32) -> Vec<(Vec2, Paint)> {
    let wall = st.wall.rgb(line);
    let plates = matches!(st.wall.finish.as_str(), "aluminium_lens" | "strips");
    let smooth = if plates { paint(mat::STRIP, wall) } else { paint(match finish(&st.ceiling.finish) { mat::PANEL | mat::LENS => mat::STRIP, f => f }, st.ceiling.rgb(0xd9d7cf)) };
    let field = if st.wall.finish == "aluminium_lens" { paint(mat::LENS, wall) } else { smooth };
    let mut out = vec![(vec2(-r, 0.), floor)];
    // March up the wall and over: the courses first, then even rows to the crown.
    let curve = flank(r, 1.9, top);
    let total: f32 = curve.windows(2).map(|w| w[0].distance(w[1])).sum();
    let along = |mut d: f32| {
        for w in curve.windows(2) {
            let len = w[0].distance(w[1]);
            if d <= len { return w[0].lerp(w[1], d / len.max(1e-4)) }
            d -= len;
        }
        *curve.last().unwrap()
    };
    let mut at = 0.;
    if plates {
        out.push((vec2(r, 0.), smooth));
        at = 0.14;
    }
    for c in courses(st, line) {
        if at < total - 0.4 {
            // A tall course follows the bend of the wall instead of cutting across it.
            let n = (c.high / 0.65).ceil().max(1.) as u32;
            for k in 0..n {
                let d = at + c.high * k as f32 / n as f32;
                if k == 0 || d < total - 0.4 { out.push((along(d), c.paint)) }
            }
            at += c.high;
        }
    }
    let step = if plates { ROW } else { 0.62 };
    while at < total - step * 0.4 {
        let p = along(at);
        out.push((p, if p.y < top - 0.75 { field } else { smooth }));
        at += step;
    }
    out.push((vec2(0., top), smooth));
    let mut left: Vec<Vec2> = stride(&flank(r, HEAD, top)[1..], 0.6, 0.6);
    left.reverse();
    left.remove(0);
    let n = left.len();
    out.extend(left.iter().enumerate().map(|(k, p)| (vec2(-p.x, p.y), if k + 1 == n { pillar } else { smooth })));
    out
}
/// The middle vault: pillars, a sloping fascia over them, the vault.
fn nave(r: f32, top: f32, floor: Paint, pillar: Paint, st: &Style, line: u32) -> Vec<(Vec2, Paint)> {
    let ceiling = paint(match finish(&st.ceiling.finish) { mat::PANEL | mat::LENS => mat::STRIP, f => f }, st.ceiling.rgb(0xd9d7cf));
    let fascia = if st.wall.finish == "aluminium_lens" { paint(mat::STRIP, st.wall.rgb(line)) } else { ceiling };
    let side = stride(&flank(r, HEAD, top)[1..], 0.45, 0.45);
    let n = side.len() - 1;
    let mut out = vec![(vec2(-r, 0.), floor), (vec2(r, 0.), pillar)];
    let own = |k: usize| if k < 2 { fascia } else { ceiling };
    out.extend(side[..n].iter().enumerate().map(|(k, p)| (*p, own(k))));
    out.push((side[n], own(n - 1)));
    out.extend((1..n).rev().map(|k| (vec2(-side[k].x, side[k].y), own(k - 1))));
    out.push((vec2(-side[0].x, side[0].y), pillar));
    out
}
/// The same section with left and right swapped.
fn mirror(s: Vec<(Vec2, Paint)>) -> Vec<(Vec2, Paint)> {
    let n = s.len();
    (0..n).rev().map(|i| { let p = s[(i + 1) % n].0; (vec2(-p.x, p.y), s[i].1) }).collect()
}
/// A round bar.
pub fn tube(out: &mut Vec<Quad>, a: Vec3, b: Vec3, r: f32, mat: u8, colour: u32) {
    let d = (b - a).normalize_or(Vec3::X);
    let x = d.any_orthonormal_vector();
    let y = d.cross(x);
    let e = |i: i32| { let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos(); (x * c + y * s) * r };
    for i in 0..8 {
        out.push(Quad { p: [a + e(i), a + e(i + 1), b + e(i + 1), b + e(i)], mat, colour: colour | ROUND });
    }
}
pub fn line_colour(line: &str) -> u32 {
    match line {
        "A" => 0x00a562,
        "B" => 0xf8b322,
        _ => 0xcf003d,
    }
}
fn mix(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |c, s| c | ((((a >> s & 255) as f32) * (1. - t) + ((b >> s & 255) as f32) * t) as u32) << s)
}
const INK: u32 = 0x1d2126;
const WARM: Vec3 = vec3(1., 0.9, 0.74);
const COOL: Vec3 = vec3(0.94, 0.98, 1.);

struct Make {
    s: Station,
    corridor: [Paint; 3],
}
impl Make {
    fn room(&mut self, kind: Space) -> u16 {
        self.s.rooms.push(kind);
        self.s.rooms.len() as u16 - 1
    }
    fn sweep(&mut self, a: Vec3, b: Vec3, section: &[(Vec2, Paint)], ends: [Paint; 2], kind: Space) {
        let room = self.room(kind);
        self.s.solids.push(Solid::sweep(a, b, section, ends, room));
    }
    fn block(&mut self, o: Vec3, u: Vec2, size: Vec3, mat: u8, colour: u32) {
        block(&mut self.s.quads, o, u, size, mat, colour);
    }
    /// A block that lies on something: nobody sees it from below.
    fn lump(&mut self, o: Vec3, u: Vec2, size: Vec3, mat: u8, colour: u32) {
        self.block(o, u, size, mat, colour);
        self.s.quads.pop();
    }
    /// A solid thing on the floor: drawn, and walked round.
    fn thing(&mut self, o: Vec3, u: Vec2, size: Vec3, mat: u8, colour: u32) {
        self.block(o, u, size, mat, colour);
        self.fence(o, u, size.truncate());
        self.shade(o, u, size.truncate());
    }
    /// The dark rim where a thing meets the floor.
    fn shade(&mut self, o: Vec3, u: Vec2, size: Vec2) {
        let (a, b) = (u.extend(0.) * (size.x * 0.5 + 0.22), u.perp().extend(0.) * (size.y * 0.5 + 0.22));
        let o = o + Vec3::Z * 0.012;
        self.s.quads.push(Quad { p: [o - a - b, o + a - b, o + a + b, o - a + b], mat: mat::SHADOW, colour: 0 });
    }
    fn fence(&mut self, o: Vec3, u: Vec2, size: Vec2) {
        let (a, b) = (u.extend(0.) * size.x * 0.5, u.perp().extend(0.) * size.y * 0.5);
        let c = [o - a - b, o + a - b, o + a + b, o - a + b];
        for i in 0..4 {
            self.s.barriers.push(Barrier { a: c[i], b: c[(i + 1) % 4] });
        }
    }
    fn corridor(&mut self, a: Vec3, b: Vec3, half: f32, kind: Space, ends: [Paint; 2]) {
        if a.distance(b) < 0.05 {
            return;
        }
        let [f, w, t] = self.corridor;
        self.sweep(a, b, &rect(half, 3., f, w, t), ends, kind);
        self.s.walks.push(Walk::strip(a, b, half));
    }
    /// A corridor that keeps a way open beside every flight it runs into: the flight
    /// becomes a well in the floor of a wider hall.
    fn passage(&mut self, a: Vec3, b: Vec3, half: f32, kind: Space, ends: [Paint; 2]) {
        let d = (b - a).truncate();
        let len = d.length();
        if len < 0.05 {
            return;
        }
        let (u, v) = (d / len, (d / len).perp());
        let (mut lo, mut hi) = (-half, half);
        for i in &self.s.inclines {
            let run = i.run();
            let n = (run / 0.4).ceil() as i32;
            let mut hit = (f32::MAX, f32::MIN);
            let mut blocks = false;
            for k in 0..=n {
                for side in [-1f32, -0.5, 0., 0.5, 1.] {
                    let q = i.point(run * k as f32 / n as f32, side * i.half);
                    let e = q.truncate() - a.truncate();
                    let (s, w) = (e.dot(u), e.dot(v));
                    let z = a.z + (b.z - a.z) * (s / len).clamp(0., 1.);
                    if s < 0.3 || s > len - 0.3 || q.z > z + 2.2 || q.z < z - i.height + 0.2 || (q.z - z).abs() < 0.03 {
                        continue;
                    }
                    hit = (hit.0.min(w), hit.1.max(w));
                    blocks |= w.abs() < half;
                }
            }
            if !blocks {
                continue;
            }
            let (left, right) = (hit.0 - 1.5, hit.1 + 1.5);
            // Free on one side already?
            if left > lo || right < hi {
                continue;
            }
            if lo - left < right - hi { lo = left.max(-9.) } else { hi = right.min(9.) }
        }
        let by = (v * (lo + hi) * 0.5).extend(0.);
        let more = if lo < -half || hi > half { (u * 1.2).extend(0.) } else { Vec3::ZERO };
        let more = if (a.z - b.z).abs() < 0.05 { more } else { Vec3::ZERO };
        self.corridor(a + by - more, b + by + more, (hi - lo) * 0.5, kind, ends);
    }
    fn pad(&mut self, at: Vec3, r: f32, kind: Space) {
        // Eight corners join corridors from any side without a notch.
        let plan: Vec<Vec2> = (0..8)
            .map(|i| at.truncate() + Vec2::from_angle((i as f32 + 0.5) * std::f32::consts::FRAC_PI_4) * r / (std::f32::consts::PI / 8.).cos())
            .collect();
        let room = self.room(kind);
        self.s.solids.push(Solid::prism(&plan, [at.z, at.z + 3.], self.corridor, room));
        self.s.walks.push(Walk { plan, z: at.z, slope: Vec2::ZERO, incline: None });
    }
}
/// A column of polished steel standing in a collar. The shader bends the light over the facets,
/// so their size is fixed there too.
fn column(out: &mut Vec<Quad>, p: Vec3, height: f32, colour: u32) {
    let n = 24;
    let at = |j: i32, r: f32, z: f32| p + (Vec2::from_angle(j as f32 * std::f32::consts::TAU / n as f32) * r).extend(z);
    for j in 0..n {
        let mut ring = |r0: f32, z0: f32, r1: f32, z1: f32, mat: u8| {
            out.push(Quad { p: [at(j, r0, z0), at(j + 1, r0, z0), at(j + 1, r1, z1), at(j, r1, z1)], mat, colour });
        };
        ring(0.415, 0., 0.415, 0.12, mat::MIRROR);
        ring(0.415, 0.12, 0.38, 0.15, mat::MIRROR);
        ring(0.38, 0.15, 0.38, height, mat::MIRROR);
    }
}
pub fn block(out: &mut Vec<Quad>, o: Vec3, u: Vec2, size: Vec3, mat: u8, colour: u32) {
    let (a, b, c) = (u.extend(0.) * size.x, u.perp().extend(0.) * size.y, Vec3::Z * size.z);
    let o = o - a * 0.5 - b * 0.5;
    for p in [
        [o, o + a, o + a + c, o + c],
        [o + a, o + a + b, o + a + b + c, o + a + c],
        [o + a + b, o + b, o + b + c, o + a + b + c],
        [o + b, o, o + c, o + b + c],
        [o + c, o + a + c, o + a + b + c, o + b + c],
        [o + b, o + a + b, o + a, o],
    ] {
        out.push(Quad { p, mat, colour: colour | SOFT });
    }
}

impl Station {
    pub fn new(desc: &Desc) -> Self {
        Self::on_ground(desc, &|_, _| None)
    }
    /// `ground` gives the street's height about an exit, by its node, where the loaded map has it.
    pub fn on_ground(desc: &Desc, ground: &crate::entrance::Ground) -> Self {
        let mut desc = desc.clone();
        for (i, n) in desc.nodes.iter_mut().enumerate() {
            if n.kind == Kind::Exit
                && n.leads != Leads::Shop
                && let Some(z) = ground(i, n.at.into())
                && (z - n.z).abs() < 6.
            {
                n.z = z;
            }
        }
        desc.bend();
        let style = &desc.halls[0].style;
        let corridor = [
            paint(mat::FLOOR, style.floor.rgb(0xa9a096)),
            paint(if finish(&style.wall.finish) == mat::LENS { mat::STONE } else { finish(&style.wall.finish) }, if style.wall.finish == "aluminium_lens" { 0xcdc4b2 } else { style.wall.rgb(0xd2cabb) }),
            paint(mat::SLATS, 0xd8d8d2),
        ];
        let mut m = Make {
            corridor,
            s: Station {
                solids: vec![], rooms: vec![], walks: vec![], barriers: vec![], inclines: vec![], lifts: vec![], halls: vec![],
                exits: vec![], quads: vec![], lamps: vec![], signs: vec![], names: vec![], places: vec![], ways: vec![], gates: vec![], machines: vec![],
                grid: Grid::default(), desc: desc.clone(),
            },
        };
        halls(&mut m, &desc);
        links(&mut m, &desc);
        m.s.index();
        furnish(&mut m, &desc);
        crate::entrance::build(&mut m.s, &desc, ground);
        lamps(&mut m);
        m.s.index();
        signs(&mut m.s, &desc);
        m.s
    }
    fn index(&mut self) {
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for s in &self.solids {
            lo = lo.min(s.lo.truncate());
            hi = hi.max(s.hi.truncate());
        }
        lo -= 1.;
        let size = [((hi.x - lo.x) / CELL) as usize + 2, ((hi.y - lo.y) / CELL) as usize + 2];
        let n = size[0] * size[1];
        let mut g = Grid { lo, size, walks: vec![vec![]; n], barriers: vec![vec![]; n], solids: vec![vec![]; n] };
        for (i, w) in self.walks.iter().enumerate() {
            let a = w.plan.iter().copied().reduce(Vec2::min).unwrap();
            let b = w.plan.iter().copied().reduce(Vec2::max).unwrap();
            Grid::put(size, lo, &mut g.walks, i as u32, a, b);
        }
        for (i, b) in self.barriers.iter().enumerate() {
            let (p, q) = (b.a.truncate(), b.b.truncate());
            Grid::put(size, lo, &mut g.barriers, i as u32, p.min(q) - 0.5, p.max(q) + 0.5);
        }
        for (i, s) in self.solids.iter().enumerate() {
            Grid::put(size, lo, &mut g.solids, i as u32, s.lo.truncate() - 0.1, s.hi.truncate() + 0.1);
        }
        self.grid = g;
    }
    /// The floor under a point that someone at height `z` could step onto.
    pub fn floor(&self, p: Vec2, z: f32) -> Option<f32> {
        let cell = self.grid.cell(p)?;
        let mut best: Option<f32> = None;
        for &i in &self.grid.walks[cell] {
            let w = &self.walks[i as usize];
            let h = w.at(p);
            if (h - z).abs() < 0.45 && best.is_none_or(|b| h > b) && w.has(p) && !(w.incline.is_none() && (self.well(p, h) || self.pit(p, h))) {
                best = Some(h);
            }
        }
        best
    }
    /// No floor reaches over the tracks at the height of the platforms.
    fn pit(&self, p: Vec2, z: f32) -> bool {
        self.halls.iter().any(|h| {
            let q = h.local(p);
            q.x.abs() < h.length * 0.5 + 6. && [-1i8, 1].iter().any(|&s| (q.y - s as f32 * h.gap * 0.5).abs() < EDGE && (h.floor(s) - z).abs() < 1.2)
        })
    }
    /// Nothing may stand here: it is where people step on or off a flight.
    fn landing(&self, p: Vec3, r: f32) -> bool {
        self.inclines.iter().any(|i| {
            let l = i.local(p.truncate());
            l.y.abs() < i.half + r && (l.x > -2.6 && l.x < 1. && (p.z - i.a.z).abs() < 1. || l.x < i.run() + 2.6 && l.x > i.run() - 1. && (p.z - i.b.z).abs() < 1.)
        })
    }
    /// A flat floor stops where a staircase goes down through it.
    fn well(&self, p: Vec2, h: f32) -> bool {
        self.inclines.iter().any(|i| {
            let l = i.local(p);
            l.x > 0. && l.x < i.run() && l.y.abs() < i.half && {
                let z = i.point(l.x, 0.).z;
                z < h - 0.02 && h < z + i.height - 0.3
            }
        })
    }
    fn fenced(&self, p: Vec3, extra: &[Barrier], more: f32) -> bool {
        let q = p.truncate();
        let hit = |b: &Barrier| {
            let (a, d) = (b.a.truncate(), (b.b - b.a).truncate());
            let t = ((q - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
            q.distance(a + d * t) < BODY - 0.02 + more && {
                let z = b.a.z + (b.b.z - b.a.z) * t;
                p.z > z - 0.6 && p.z < z + 1.
            }
        };
        extra.iter().any(hit) || self.grid.cell(q).is_some_and(|c| self.grid.barriers[c].iter().any(|&i| hit(&self.barriers[i as usize])))
    }
    /// Moves a walker, sliding along walls. `floors` and `fences` are the moving
    /// ones: a train standing at the platform, lift cabins, doors.
    pub fn walk(&self, p: &mut Vec3, d: Vec2, floors: &[Walk], fences: &[Barrier]) {
        let n = (d.length() / 0.08).ceil().max(1.) as usize;
        let d = d / n as f32;
        let ground = |q: Vec2, z: f32| {
            let own = self.floor(q, z);
            let more = floors.iter().filter(|w| w.has(q)).map(|w| w.at(q)).filter(|h| (h - z).abs() < 0.45).reduce(f32::max);
            match (own, more) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            }
        };
        for _ in 0..n {
            let slide = [d, vec2(d.x, 0.), vec2(0., d.y), d.rotate(Vec2::from_angle(0.8)) * 0.7, d.rotate(Vec2::from_angle(-0.8)) * 0.7];
            for step in slide {
                if step.length_squared() < 1e-10 {
                    continue;
                }
                let q = p.truncate() + step;
                let Some(h) = ground(q, p.z) else { continue };
                let clear = (0..8).all(|i| ground(q + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * BODY, h).is_some());
                // Someone already in a tight spot may still move out of it.
                let stuck = self.fenced(*p, fences, 0.);
                if clear && (!self.fenced(q.extend(h), fences, 0.) || stuck) {
                    *p = q.extend(h);
                    break;
                }
            }
        }
    }
    /// The flight someone stands on, and the lane of it.
    pub fn lane(&self, p: Vec3) -> Option<(&Incline, Lane)> {
        self.inclines.iter().find_map(|i| {
            let l = i.local(p.truncate());
            if l.x < 0. || l.x > i.run() || l.y.abs() > i.half || (i.point(l.x, 0.).z - p.z).abs() > 0.35 {
                return None;
            }
            i.lanes.iter().find(|k| (k.v - l.y).abs() < k.half).map(|k| (i, *k))
        })
    }
    /// The step under a foot, where there is one near this height.
    pub fn tread(&self, p: Vec3, time: f32) -> Option<f32> {
        self.lane(p).map(|(i, k)| i.tread(i.local(p.truncate()).x, k.kind, time))
    }
    /// How far above the smooth slope a body belongs: on its step on an escalator, halfway
    /// between two on stairs, where each foot finds its own.
    pub fn lift(&self, p: Vec3, time: f32) -> f32 {
        let Some((i, k)) = self.lane(p) else { return 0. };
        let x = i.local(p.truncate()).x;
        match k.kind {
            LaneKind::Moving(_) => i.tread(x, k.kind, time) - p.z,
            LaneKind::Stairs => {
                let n = i.steps.max(1) as f32;
                (i.b.z - i.a.z) / n * 0.5 * (x.min(i.run() - x) / i.run() * n).clamp(0., 1.)
            }
        }
    }
    /// The places right inside an exit: one on every lane of its stairs.
    pub fn doorway(&self, exit: usize) -> Vec<Vec3> {
        match self.inclines.iter().find(|i| i.exit == Some(exit)) {
            Some(i) => i.lanes.iter().map(|l| i.point(i.run() - 0.3, l.v)).collect(),
            None => vec![self.exits[exit].threshold()],
        }
    }
    pub fn near(&self, p: Vec2) -> &[u32] {
        self.grid.cell(p).map_or(&[], |c| &self.grid.solids[c])
    }
    pub fn inside(&self, p: Vec3) -> bool {
        self.near(p.truncate()).iter().any(|&i| self.solids[i as usize].contains(p, 0.))
    }
    /// The space around a point; the smaller one wins where two overlap.
    pub fn space(&self, p: Vec3) -> Option<Space> {
        self.near(p.truncate())
            .iter()
            .filter(|&&i| self.solids[i as usize].contains(p, 0.05))
            .map(|&i| self.rooms[self.solids[i as usize].room as usize])
            .min_by_key(|s| match s {
                Space::Hall => 0,
                Space::Shaft => 1,
                Space::Vestibule => 2,
                Space::Corridor => 3,
                Space::Lift => 4,
                Space::Tunnel => 5,
            })
    }
    /// Nearest floor to a saved place whose surroundings may have changed.
    pub fn settle(&self, p: Vec3) -> Vec3 {
        if let Some(z) = self.floor(p.truncate(), p.z)
            && self.stands(p.truncate().extend(z))
        {
            return p.truncate().extend(z);
        }
        let mut best = (f32::MAX, self.places[0]);
        for w in &self.walks {
            let mid = w.plan.iter().sum::<Vec2>() / w.plan.len() as f32;
            for i in 0..=8 {
                for c in &w.plan {
                    let q = mid.lerp(*c, i as f32 / 10.);
                    let q = q.extend(w.at(q));
                    let d = q.distance(p) + (q.z - p.z).abs() * 2.;
                    if d < best.0 && self.stands(q) {
                        best = (d, q);
                    }
                }
            }
        }
        best.1
    }
    pub fn stands(&self, p: Vec3) -> bool {
        self.fits(p, 0.)
    }
    /// Room for a body and `more` around it.
    pub fn fits(&self, p: Vec3, more: f32) -> bool {
        self.floor(p.truncate(), p.z).is_some_and(|h| (h - p.z).abs() < 0.1)
            && !self.fenced(p, &[], more)
            && (0..8).all(|i| self.floor(p.truncate() + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * (BODY + more), p.z).is_some())
    }
    pub fn carry(&self, p: Vec3) -> Vec2 {
        self.inclines.iter().map(|i| if i.local(p.truncate()).y.abs() < i.half { i.carry(p) } else { Vec2::ZERO }).find(|c| *c != Vec2::ZERO).unwrap_or(Vec2::ZERO)
    }
    /// What keeps a body from standing here, for the reports.
    pub fn why(&self, p: Vec3) -> String {
        let q = p.truncate();
        let floors = self.walks.iter().filter(|w| w.has(q) && (w.at(q) - p.z).abs() < 0.45).count();
        let near: Vec<_> = self.barriers.iter().filter(|b| {
            let (a, d) = (b.a.truncate(), (b.b - b.a).truncate());
            let t = ((q - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
            q.distance(a + d * t) < BODY && (b.a.z + (b.b.z - b.a.z) * t - p.z).abs() < 1.
        }).map(|b| format!("{:.1}–{:.1}", b.a, b.b)).collect();
        format!("floors {floors}, well {}, pit {}, fences {near:?}", self.well(q, p.z), self.pit(q, p.z))
    }
    /// Free distance from `o` along `d`.
    pub fn sight(&self, o: Vec3, d: Vec3, far: f32) -> f32 {
        self.hit(o, d, far).0.min(far)
    }
    /// The wall a ray meets: (distance, solid, face).
    pub fn hit(&self, o: Vec3, d: Vec3, far: f32) -> (f32, usize, usize) {
        let mut near = [0u32; 160];
        let mut count = 0;
        let mut last = usize::MAX;
        let n = (far * d.truncate().length() / 2.).ceil().max(1.) as usize;
        let mut done = (0., usize::MAX, 0);
        for i in 0..=n {
            let Some(c) = self.grid.cell((o + d * far * i as f32 / n as f32).truncate()) else { break };
            if c == last {
                continue;
            }
            last = c;
            let before = count;
            for &k in &self.grid.solids[c] {
                if count < near.len() && !near[..count].contains(&k) {
                    near[count] = k;
                    count += 1;
                }
            }
            // Most rays end in the first few cells.
            if count > before || i == n {
                done = cast(&self.solids, &near[..count], o, d, far);
                if done.0 < far * i as f32 / n as f32 - 2. {
                    return done;
                }
            }
        }
        done
    }
    /// Seconds from every node to a goal; the step to take from each.
    pub fn towards(&self, goal: Goal, lifts: bool) -> Vec<(f32, usize)> {
        let n = self.places.len();
        let mut best = vec![(f32::MAX, usize::MAX); n];
        let mut heap = BinaryHeap::new();
        let mut start = |i: usize, c: f32, best: &mut Vec<(f32, usize)>| {
            if c < best[i].0 {
                best[i] = (c, i);
                heap.push((std::cmp::Reverse((c * 100.) as u64), i));
            }
        };
        match goal {
            Goal::Exit(e) => start(self.exits[e].node, 0., &mut best),
            Goal::Track(h, side) => {
                for &(node, m) in &self.halls[h].mouths {
                    if self.halls[h].island || self.halls[h].side(m.y) == side {
                        start(node, 5., &mut best);
                    }
                }
            }
        }
        while let Some((std::cmp::Reverse(c), i)) = heap.pop() {
            if c > (best[i].0 * 100.) as u64 {
                continue;
            }
            for (j, ways) in self.ways.iter().enumerate() {
                for w in ways.iter().filter(|w| w.to == i && (lifts || !matches!(w.kind, WayKind::Lift(_)))) {
                    let c = best[i].0 + w.cost;
                    if c < best[j].0 {
                        best[j] = (c, i);
                        heap.push((std::cmp::Reverse((c * 100.) as u64), j));
                    }
                }
            }
            // Platforms of one hall join the routes that come down onto them.
            for h in &self.halls {
                if let Some(a) = h.mouths.iter().find(|m| m.0 == i) {
                    for b in h.mouths.iter().filter(|b| b.0 != i && (h.island || h.side(b.1.y) == h.side(a.1.y))) {
                        let c = best[i].0 + a.1.distance(b.1) / 1.3;
                        if c < best[b.0].0 {
                            best[b.0] = (c, i);
                            heap.push((std::cmp::Reverse((c * 100.) as u64), b.0));
                        }
                    }
                }
            }
        }
        best
    }
}

fn halls(m: &mut Make, desc: &Desc) {
    for h in &desc.halls {
        let st = &h.style;
        let island = h.island;
        let form = match st.form.as_str() {
            "trivault" if island => Form::Trivault,
            "vault" if island => Form::Vault,
            "" if island && h.gap > 17. => Form::Trivault,
            _ => Form::Box,
        };
        // Tracks the PID data puts on one level may still differ by a rounding.
        let mut z = [h.tracks[0].z, h.tracks[1].z];
        if (z[0] - z[1]).abs() < 1. {
            z = [z[0]; 2];
        }
        let edge = h.gap * 0.5 - EDGE;
        let bore = if form == Form::Trivault { (edge * 0.37).clamp(1.7, 3.7) } else { 0. };
        let dir = Vec2::from(h.dir).normalize();
        let hall = Hall {
            form, at: h.at.into(), dir, z, length: h.length, gap: h.gap, island, bore, reach: [0.; 2], portals: vec![],
            height: st.ceiling_height.unwrap_or(match form { Form::Trivault => 5., Form::Vault => 6.4, Form::Box => 4. }).clamp(3.3, 9.),
            columns: vec![], mouths: vec![], desc: h.clone(),
        };
        m.s.halls.push(hall);
    }
}
fn hall_air(m: &mut Make, k: usize) {
    let h = m.s.halls[k].clone();
    let st = &h.desc.style;
    let line = line_colour(&h.desc.line);
    let floor = paint(mat::FLOOR, st.floor.rgb(0xa39b91));
    let wall = paint(finish(&st.wall.finish), st.wall.rgb(line));
    let glass = st.daylight && st.ceiling.finish == "glass";
    let ceiling = match finish(&st.ceiling.finish) {
        _ if glass => paint(mat::PANE, st.ceiling.rgb(0xe4e8e8)),
        mat::PANEL | mat::LENS => paint(mat::SLATS, st.ceiling.rgb(0xd9d7cf)),
        f => paint(f, st.ceiling.rgb(0xd9d7cf)),
    };
    let pillar = paint(finish(&st.pillar.finish), st.pillar.rgb(0xb7a68c));
    let end = if pillar.mat == mat::RIB { paint(mat::PANEL, pillar.colour) } else { pillar };
    let jamb = if st.jamb.finish.is_empty() { end } else { paint(finish(&st.jamb.finish), st.jamb.rgb(pillar.colour)) };
    let soffit = paint(mat::STRIP, if st.wall.finish == "aluminium_lens" { mix(st.wall.rgb(line), 0x6a6863, 0.5) } else { mix(st.ceiling.rgb(0xd9d7cf), 0x8a8884, 0.4) });
    let courses = if st.rows.is_empty() { vec![] } else { courses(st, line) };
    let half = h.length * 0.5;
    let bed = paint(mat::TRACKBED, 0x4d4a47);
    let pit = paint(mat::CONCRETE, 0x77736d);
    let dark = paint(mat::TUNNEL, 0x55524d);
    let top = |z: f32| [h.point(-half, 0., z), h.point(half, 0., z)];
    let split = h.z[0] != h.z[1];
    match h.form {
        Form::Trivault => {
            let r = (h.gap * 0.5 + 2. - (h.bore + 0.9)) * 0.5;
            for s in [-1f32, 1.] {
                let c = s * (h.bore + 0.9 + r);
                let [a, b] = top(h.z[0]);
                let section = side_vault(r, h.height.min(HEAD + r), floor, pillar, st, line);
                m.sweep(a, b, &shift(if s > 0. { section } else { mirror(section) }, vec2(c, 0.)), [end; 2], Space::Hall);
            }
            let (a, b) = (h.point(h.reach[0], 0., h.z[0]), h.point(h.reach[1], 0., h.z[0]));
            m.sweep(a, b, &nave(h.bore, h.height.min(HEAD + h.bore), floor, pillar, st, line), [if st.jamb.finish.is_empty() { wall } else { jamb }; 2], Space::Hall);
            m.s.walks.push(Walk::strip(a, b, h.bore));
            for &u in &h.portals {
                for s in [-1f32, 1.] {
                    // Runs across the hall, from one vault into the other.
                    let (a, b) = (h.point(u, s * (h.bore - 0.6), h.z[0]), h.point(u, s * (h.bore + 1.6), h.z[0]));
                    m.sweep(a, b, &rect(h.portal(), HEAD - 0.02, floor, jamb, soffit), [paint(mat::NONE, 0); 2], Space::Hall);
                    m.s.walks.push(Walk::strip(a, b, h.portal()));
                }
            }
        }
        _ if split => {
            for s in [-1i8, 1] {
                let back = h.deck(s).1;
                let wall_side = s as f32 * h.gap * 0.5 + h.out(s) * 2.;
                let c = (wall_side + back) * 0.5;
                let [a, b] = top(h.floor(s));
                let mut section = coursed(rect((wall_side - back).abs() * 0.5, h.height.min(3.4), floor, wall, ceiling), &courses);
                if st.glazed == Some(0) {
                    // The wall behind the platform is all window, the one over the track is not.
                    for p in section.iter_mut().filter(|p| p.0.x * h.out(s) < 0. && !matches!(p.1.mat, mat::SLATS | mat::FLOOR)) {
                        p.1 = paint(mat::PANE, st.pillar.rgb(0x9aa0a2));
                    }
                }
                m.sweep(a, b, &shift(section, vec2(c, 0.)), [end; 2], Space::Hall);
            }
        }
        _ => {
            let w = if h.island { h.gap * 0.5 + 2. } else { h.platform().1 };
            let [a, b] = top(h.z[0]);
            let section = if h.form == Form::Vault || glass {
                let spring = if glass { h.spring() } else { 2.4 };
                arch(w, spring, h.height - spring, 28, floor, wall, ceiling)
            } else if st.hipped.is_some() {
                let (edge, k) = (h.platform().0 + if h.island { 0.5 } else { -0.5 }, h.height);
                let dark = paint(mat::SLATS, 0x24211e);
                let at = |v: f32| k + HIP * (w - v) / (w - TROUGH);
                vec![(vec2(-w, 0.), floor), (vec2(w, 0.), wall), (vec2(w, k), dark), (vec2(edge, at(edge)), ceiling), (vec2(TROUGH, k + HIP), dark), (vec2(-TROUGH, k + HIP), ceiling), (vec2(-edge, at(edge)), dark), (vec2(-w, k), wall)]
            } else { rect(w, h.height, floor, wall, ceiling) };
            let mut section = coursed(section, &courses);
            if let Some(side) = st.glazed.filter(|s| *s != 0) { windows(&mut section, side, wall) }
            m.sweep(a, b, &section, [end; 2], Space::Hall);
            if let Some(wide) = st.skylight {
                // A glass ridge on low walls, open to the hall below.
                let (g, k) = (wide * 0.5, h.height);
                let pane = paint(mat::PANE, st.pillar.rgb(0xd8dad8));
                let curb = paint(mat::PAINT, 0xd6d4cc);
                let ridge = if let Some(c) = &st.barrel {
                    // Or half a barrel of glass over higher ones.
                    let pane = paint(mat::PANE, Finish { colour: c.clone(), ..Default::default() }.rgb(0x5b2f2c));
                    let tiles = paint(mat::TILE, st.ceiling.rgb(0xd6d4cc));
                    let mut o = vec![(vec2(-g, k - 0.03), paint(mat::NONE, 0)), (vec2(g, k - 0.03), tiles)];
                    o.extend((0..=16).map(|i| (Vec2::from_angle(i as f32 / 16. * std::f32::consts::PI) * g + vec2(0., k + 1.1), if i == 16 { tiles } else { pane })));
                    o
                } else { vec![(vec2(-g, k - 0.03), paint(mat::NONE, 0)), (vec2(g, k - 0.03), curb), (vec2(g, k + 0.7), pane), (vec2(0., k + 0.7 + g * 0.6), pane), (vec2(-g, k + 0.7), curb)] };
                m.sweep(h.point(-half + 4., 0., h.z[0]), h.point(half - 4., 0., h.z[0]), &ridge, [curb; 2], Space::Hall);
            }
        }
    }
    // Track pits and running tunnels.
    if !h.island && !split && h.gap < 9. {
        let [a, b] = top(h.z[0] - BED);
        let w = h.gap * 0.5 + EDGE;
        m.sweep(a, b, &rect(w, BED, bed, pit, paint(mat::NONE, 0)), [pit; 2], Space::Hall);
    }
    for s in [-1i8, 1] {
        let z = h.floor(s);
        let v = s as f32 * h.gap * 0.5;
        let out = h.out(s);
        let wall_side = v + out * 2.;
        let edge_side = v - out * EDGE;
        if h.island || split || h.gap >= 9. {
            let [a, b] = top(z - BED);
            let (lo, hi) = (wall_side.min(edge_side), wall_side.max(edge_side));
            let w = (hi - lo) * 0.5;
            let none = paint(mat::NONE, 0);
            let section = if h.form == Form::Trivault && matches!(st.wall.finish.as_str(), "aluminium_lens" | "strips") {
                // The plates go on below the platform, down to a dark skirting.
                let s = vec![(vec2(-w, 0.), bed), (vec2(w, 0.), paint(mat::PAINT, 0x4a3c36)), (vec2(w, BED - 0.28), paint(mat::STRIP, st.wall.rgb(line))), (vec2(w, BED), none), (vec2(-w, BED), pit)];
                if out > 0. { s } else { mirror(s) }
            } else {
                rect(w, BED, bed, pit, none)
            };
            m.sweep(a, b, &shift(section, vec2((lo + hi) * 0.5, 0.)), [pit; 2], Space::Hall);
        }
        for e in [-1f32, 1.] {
            let (a, b) = (h.point(e * half, v, z - BED), h.point(e * (half + TUNNEL), v, z - BED));
            m.sweep(a, b, &arch(2.05, 2.35, 2.05, 12, bed, dark, dark), [paint(mat::NONE, 0), paint(mat::RUBBER, 0x050505)], Space::Tunnel);
        }
        // The part of the floor people may stand on.
        let (edge, back) = h.deck(s);
        let (lo, hi) = (edge.min(back), edge.max(back));
        let mid = (lo + hi) * 0.5;
        m.s.walks.push(Walk::strip(h.point(-half, mid, z), h.point(half, mid, z), (hi - lo) * 0.5 + if h.island && h.form != Form::Trivault { 0.02 } else { 0. }));
    }
}

/// Where a node stands; platform nodes move onto the hall's own axes.
fn place(m: &Make, desc: &Desc, i: usize) -> Vec3 {
    let n = &desc.nodes[i];
    let p = Vec2::from(n.at);
    if n.kind != Kind::Edge {
        return p.extend(n.z);
    }
    let h = m.s.halls.iter().find(|h| h.desc.line == n.hall).expect("edge names its hall");
    let v = if h.island { 0. } else { h.lane(n.side) };
    h.point(h.local(p).x.clamp(-h.length * 0.5 + 4., h.length * 0.5 - 4.), v, h.floor(n.side))
}

fn links(m: &mut Make, desc: &Desc) {
    let n = desc.nodes.len();
    let mut at: Vec<Vec3> = (0..n).map(|i| place(m, desc, i)).collect();
    // Which nodes come out onto a platform, and where.
    for l in &desc.links {
        for (a, b) in [(&l.a, &l.b), (&l.b, &l.a)] {
            let (a, b) = (desc.node(a), desc.node(b));
            let edge = &desc.nodes[b];
            if edge.kind != Kind::Edge {
                continue;
            }
            let k = m.s.halls.iter().position(|h| h.desc.line == edge.hall).unwrap();
            let flat = matches!(l.mode, 1 | MOVING | GATE | GATE_OUT);
            let h = &mut m.s.halls[k];
            let node = if flat { a } else { b };
            let mut q = h.local(at[node].truncate());
            if flat {
                if h.island && q.x.abs() < h.length * 0.5 {
                    q.y = q.y.clamp(-1., 1.);
                }
                if !h.island {
                    q.y = h.lane(edge.side);
                }
                q.x = q.x.clamp(-h.length * 0.5 + 0.6, h.length * 0.5 - 0.6);
            }
            if !h.mouths.iter().any(|m| m.0 == node && h.side(m.1.y) == h.side(q.y)) {
                h.mouths.push((node, q));
            }
        }
    }
    for k in 0..m.s.halls.len() {
        let h = &mut m.s.halls[k];
        let half = h.length * 0.5;
        if h.form == Form::Trivault {
            let us: Vec<f32> = h.mouths.iter().map(|m| m.1.x).collect();
            let (lo, hi) = (us.iter().copied().fold(f32::MAX, f32::min), us.iter().copied().fold(f32::MIN, f32::max));
            h.reach = if h.desc.style.short_hall && !us.is_empty() {
                // A shortened middle vault: from the escalators 49 m along the platforms.
                let long = h.desc.style.hall_length.unwrap_or(49.);
                let mut r = [lo, hi];
                if hi - lo < long {
                    if (lo + hi) * 0.5 > 0. { r[0] = hi - long } else { r[1] = lo + long }
                }
                [r[0].max(-half + 1.), r[1].min(half - 1.)]
            } else {
                [-half + 1., half - 1.]
            };
            let run = h.reach[1] - h.reach[0];
            let step = h.pitch();
            let count = ((run - 2.) / step).floor().max(1.) as usize;
            let first = (h.reach[0] + h.reach[1]) * 0.5 - (count - 1) as f32 * step * 0.5;
            h.portals = (0..count).map(|i| first + i as f32 * step).collect();
        }
        hall_air(m, k);
    }
    // Where a mouth lies beyond the platform's end a passage leads to it.
    let none = paint(mat::NONE, 0);
    for k in 0..m.s.halls.len() {
        let h = m.s.halls[k].clone();
        for &(node, q) in &h.mouths {
            let side = h.side(q.y);
            let to = h.point(q.x, q.y, h.floor(side));
            let from = at[node];
            if from.truncate().distance(to.truncate()) > 0.3 {
                let half = if h.form == Form::Trivault { h.bore.min(2.6) } else if h.island { (h.platform().0 - 0.4).min(3.) } else { 1.9 };
                // Overlap a little, so that the two floors meet without a slit.
                let d = (to - from).normalize_or(Vec3::X);
                let door = if desc.nodes[node].kind == Kind::Exit { paint(mat::DOOR, 0xffffff) } else { self::paint(m.corridor[1].mat, m.corridor[1].colour) };
                m.corridor(from, to + vec3(d.x, d.y, 0.) * 0.6, half, Space::Corridor, [door, none]);
            }
        }
    }
    m.s.ways = vec![vec![]; n];
    // Stairs and escalators between the same two nodes share a shaft.
    let mut slopes: BTreeMap<(usize, usize), Vec<&Link>> = BTreeMap::new();
    let mut size = vec![0f32; n];
    for l in &desc.links {
        let (a, b) = (desc.node(&l.a), desc.node(&l.b));
        if l.mode == STAIRS || l.mode == ESCALATOR {
            let key = if at[a].z <= at[b].z { (a, b) } else { (b, a) };
            slopes.entry(key).or_default().push(l);
        }
    }
    let mut gated: Vec<(usize, usize)> = Vec::new();
    for ((low, high), group) in &slopes {
        let (low, high) = (*low, *high);
        let rise = at[high].z - at[low].z;
        let mut kinds = Vec::new();
        for l in group.iter().filter(|l| l.mode == ESCALATOR) {
            let from_low = desc.node(&l.a) == low;
            if !l.both {
                kinds.push(LaneKind::Moving(if from_low { 1 } else { -1 }));
            } else if rise > 12. {
                kinds.extend([LaneKind::Moving(1), LaneKind::Moving(-1), LaneKind::Moving(-1)]);
            } else {
                kinds.extend([LaneKind::Moving(1), LaneKind::Moving(-1)]);
            }
        }
        if group.iter().any(|l| l.mode == STAIRS) {
            kinds.push(LaneKind::Stairs);
        }
        let single = kinds.len() == 1;
        let width = |k: &LaneKind| match k {
            LaneKind::Stairs => if single { match desc.nodes[high].entrance.look { Look::Plain => 1.75, Look::Glass => 1.35, _ => 2.1 } } else { 1.2 },
            LaneKind::Moving(_) => 0.52,
        };
        let gap = 0.42;
        let total: f32 = kinds.iter().map(|k| width(k) * 2.).sum::<f32>() + gap * (kinds.len() + 1) as f32 - if single { gap } else { 0. };
        let half = total * 0.5;
        let mut v = -half + if single { gap * 0.5 } else { gap };
        let lanes: Vec<Lane> = kinds.iter().map(|k| {
            let w = width(k);
            let lane = Lane { v: v + w, half: w, kind: *k };
            v += w * 2. + gap;
            lane
        }).collect();
        let (a, b) = (at[low], at[high]);
        let d = (b - a).truncate();
        let run = d.length().max(0.5);
        let u = if d.length() > 0.3 { d / d.length() } else { Vec2::X };
        let moving = kinds.iter().any(|k| *k != LaneKind::Stairs);
        let need = if moving { rise * 1.732 } else { rise * 1.94 };
        let slack = (run - need).max(0.);
        // Level landings take up what the slope leaves over, most of it below.
        let is_exit = desc.nodes[high].kind == Kind::Exit;
        let upper = if is_exit { 0. } else { (slack * 0.5).min(slack - 0.2).max(0.) };
        let foot = a + (u * (slack - upper)).extend(0.);
        let head = b - (u * upper).extend(0.);
        let k = m.s.inclines.len();
        let vault = moving && rise > 8.;
        // The stairs of Můstek B lie open to the sky down to their foot.
        let height = if vault { 4.2 } else if desc.nodes[high].entrance.look == Look::Dark { (rise * 0.95).max(2.9) } else { 2.9 };
        let steps = group.iter().find(|l| l.mode == STAIRS && l.steps != 0).map_or((rise / 0.155).round() as u32, |l| l.steps.unsigned_abs()).max(1);
        let [f, w, t] = m.corridor;
        let _ = f;
        let section = if vault {
            arch(half, 1.9, height - 1.9, 14, none, paint(mat::SHELL, 0xe9e6dc), paint(mat::SHELL, 0xe9e6dc))
        } else {
            rect(half, height, none, w, t)
        };
        let room = m.room(Space::Shaft);
        // Stairs inside a house end at its doors.
        let indoors = is_exit && desc.nodes[high].leads != Leads::Street;
        let end = if indoors { paint(mat::DOOR, 0xffffff) } else { w };
        let mut air = Solid::sweep(foot, head, &section, [w, end], room);
        let mut exit = None;
        if is_exit {
            if !indoors {
                air = air.below(b.z, paint(mat::OPENING, 0));
            }
            let opening = air.faces.iter().find(|f| f.skin.mat == mat::OPENING).map_or(vec![], |f| f.p.clone());
            exit = Some(m.s.exits.len());
            let node = &desc.nodes[high];
            if !indoors && node.entrance.look == Look::Plain {
                parapet(&mut m.s, &opening, b, u);
            }
            m.s.exits.push(Exit { node: high, name: node.name.clone(), street: node.street.clone(), leads: node.leads, at: b, dir: u, opening, lift: None, look: node.entrance.look, wall: node.entrance.wall });
        }
        m.s.solids.push(air);
        for lane in &lanes {
            let off = (u.perp() * lane.v).extend(0.);
            // One step past each end, where the comb plates are.
            let mut strip = Walk::strip(foot + off, head + off, lane.half + 0.001);
            strip.incline = Some(k);
            m.s.walks.push(strip);
            for e in [-1f32, 1.] {
                let o = off + (u.perp() * e * (lane.half + 0.02)).extend(0.);
                m.s.barriers.push(Barrier { a: foot + o - (u * 0.35).extend(0.), b: head + o + if is_exit { Vec3::ZERO } else { (u * 0.35).extend(0.) } });
            }
        }
        // Nobody walks under the low end of a flight.
        let low_run = (2.15 / rise.max(0.1) * (head - foot).truncate().length()).min((head - foot).truncate().length());
        let (p, q) = (foot + (u * 0.5).extend(0.), foot + (u * low_run).extend(0.));
        let s = (u.perp() * half).extend(0.);
        if rise > 2.2 {
            for (a, b) in [(p - s, q - s), (p + s, q + s), (q - s, q + s)] {
                m.s.barriers.push(Barrier { a, b });
            }
        }
        m.s.inclines.push(Incline { a: foot, b: head, half, height, steps, lanes: lanes.clone(), exit });
        let low_end = if desc.nodes[low].kind == Kind::Exit { paint(mat::DOOR, 0xffffff) } else { w };
        if foot.distance(a) > 0.05 {
            m.corridor(a, foot + (u * 0.02).extend(0.), half, Space::Corridor, [low_end, none]);
        }
        if head.distance(b) > 0.05 {
            m.corridor(head - (u * 0.02).extend(0.), b, half, Space::Corridor, [none, w]);
        }
        // A level throat at both ends: a shaft that meets a wall askew still opens in full width.
        let level = |s: Vec<(Vec2, Paint)>| s.into_iter().map(|(p, q)| (p, if q.mat == mat::NONE { f } else { q })).collect::<Vec<_>>();
        for (end, way, skip) in [(foot, -u, desc.nodes[low].kind == Kind::Exit), (head, u, is_exit)] {
            let far = end + (way * 1.4).extend(0.);
            let wide = (u.perp() * half).extend(0.);
            if skip || [far - wide, far, far + wide].iter().any(|p| m.s.pit(p.truncate(), p.z)) {
                continue;
            }
            let start = end - (way * 0.02).extend(0.);
            m.sweep(start, far, &level(section.clone()), [none, w], Space::Corridor);
            m.s.walks.push(Walk::strip(start, far, half));
        }
        size[low] = size[low].max(half);
        size[high] = size[high].max(half);
        let length = foot.distance(head);
        let flat = (run - (head - foot).truncate().length()).max(0.) / 1.3;
        let up = lanes.iter().filter_map(|l| match l.kind { LaneKind::Stairs => Some(length / 0.55), LaneKind::Moving(1) => Some(length / ESCALATOR_SPEED), _ => None }).reduce(f32::min);
        let down = lanes.iter().filter_map(|l| match l.kind { LaneKind::Stairs => Some(length / 0.7), LaneKind::Moving(-1) => Some(length / ESCALATOR_SPEED), _ => None }).reduce(f32::min);
        if let Some(t) = up {
            m.s.ways[low].push(Way { to: high, cost: t + flat, kind: WayKind::Slope(k, true) });
        }
        if let Some(t) = down {
            m.s.ways[high].push(Way { to: low, cost: t + flat, kind: WayKind::Slope(k, false) });
        }
    }
    for l in &desc.links {
        let (a, b) = (desc.node(&l.a), desc.node(&l.b));
        let edge = desc.nodes[a].kind == Kind::Edge || desc.nodes[b].kind == Kind::Edge;
        match l.mode {
            LIFT => {
                let (low, high) = if at[a].z < at[b].z { (a, b) } else { (b, a) };
                if at[high].z - at[low].z < 1. {
                    continue;
                }
                let c = at[high].truncate();
                let is_exit = desc.nodes[high].kind == Kind::Exit;
                let far = at[low].truncate().distance(c);
                // The cabin stands clear of the nodes people walk through, on the side
                // where nothing else leads.
                let beside = desc.links.iter().any(|l| {
                    let (a, b) = (desc.node(&l.a), desc.node(&l.b));
                    (l.mode == STAIRS || l.mode == ESCALATOR) && (a == high || b == high)
                });
                // Ways that the shaft would cut through, at any height it passes.
                let clash = |c: Vec2| desc.links.iter().filter(|l| l.mode != LIFT).filter(|l| {
                    let (p, q) = (at[desc.node(&l.a)], at[desc.node(&l.b)]);
                    let d = (q - p).truncate();
                    let t = ((c - p.truncate()).dot(d) / d.length_squared().max(1e-3)).clamp(0., 1.);
                    let near = p.lerp(q, t);
                    near.truncate().distance(c) < 2.5 && near.z > at[low].z - 0.5 && near.z < at[high].z + 2.
                }).count();
                let c = if is_exit && far >= 3. {
                    // Next to the stairs that lead to the same street corner.
                    let aside = (at[low].truncate() - c).normalize_or_zero().perp();
                    let tries: &[f32] = if beside { &[4., -4., 5.5, -5.5] } else { &[0., 4., -4.] };
                    c + aside * tries.iter().copied().min_by_key(|t| clash(c + aside * *t)).unwrap()
                } else {
                    let mut taken: Vec<Vec2> = Vec::new();
                    for l in &desc.links {
                        let (a, b) = (desc.node(&l.a), desc.node(&l.b));
                        for (x, y) in [(a, b), (b, a)] {
                            if (x == low || x == high) && !(y == low || y == high) {
                                taken.push((at[y] - at[x]).truncate().normalize_or_zero());
                            }
                        }
                    }
                    taken.extend(m.s.lifts.iter().filter(|l| l.at.distance(c) < 6.).map(|l| (l.at - c).normalize_or_zero()));
                    let base = if is_exit { at[low].truncate() } else { c };
                    let free = |a: Vec2| taken.iter().map(|t| t.dot(a)).fold(-1f32, f32::max);
                    let over = |w: &Vec2| (1..=6).any(|k| [low, high].iter().any(|n| m.s.pit(base + *w * k as f32, at[*n].z)));
                    let way = (0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.)).filter(|w| !over(w)).min_by(|a, b| clash(base + *a * 4.4).cmp(&clash(base + *b * 4.4)).then(free(*a).total_cmp(&free(*b)))).unwrap_or(Vec2::X);
                    base + way * 4.4
                };
                let far = at[low].truncate().distance(c);
                let face_low = (at[low].truncate() - c).normalize_or(Vec2::X);
                let face_high = if is_exit { -face_low } else { (at[high].truncate() - c).normalize_or(Vec2::X) };
                let u = face_low;
                let plan = [-u - u.perp(), u - u.perp(), u + u.perp(), -u + u.perp()].map(|q| c + q * 1.1);
                let room = m.room(Space::Lift);
                let shaft = paint(mat::CONCRETE, 0x9a968f);
                let mut top = at[high].z + 2.6;
                if is_exit {
                    top = at[high].z + 2.4;
                }
                m.s.solids.push(Solid::prism(&plan, [at[low].z, top], [paint(mat::RUBBER, 0x2a2c2e), shaft, paint(mat::PANEL, 0x8d9092)], room));
                let start = (c + u * 0.9).extend(at[low].z);
                let landing = if far < 2.6 { (c + u * 3.4).extend(at[low].z) } else { at[low] };
                m.passage(start, landing, 1.0, Space::Corridor, [none, m.corridor[1]]);
                if far < 2.6 {
                    m.passage(landing, at[low], 1.0, Space::Corridor, [m.corridor[1], m.corridor[1]]);
                }
                let mut exit = None;
                if is_exit {
                    exit = Some(m.s.exits.len());
                    let node = &desc.nodes[high];
                    m.s.exits.push(Exit { node: high, name: node.name.clone(), street: node.street.clone(), leads: node.leads, at: c.extend(at[high].z), dir: face_high, opening: vec![], lift: Some(m.s.lifts.len()), look: Look::Plain, wall: 0 });
                } else {
                    m.passage((c + face_high * 0.9).extend(at[high].z), at[high], 1.0, Space::Corridor, [none, m.corridor[1]]);
                }
                let k = m.s.lifts.len();
                m.s.lifts.push(Lift { at: c, z: [at[low].z, at[high].z], face: [face_low, face_high], exit });
                let cost = 25. + (at[high].z - at[low].z) / 1.6;
                m.s.ways[low].push(Way { to: high, cost, kind: WayKind::Lift(k) });
                m.s.ways[high].push(Way { to: low, cost, kind: WayKind::Lift(k) });
                size[low] = size[low].max(1.2);
            }
            1 | MOVING | GATE | GATE_OUT if !edge => {
                let key = (a.min(b), a.max(b));
                if gated.contains(&key) {
                    continue;
                }
                gated.push(key);
                let gate = l.mode >= GATE;
                let half = if gate { 3. } else { 1.9 };
                let (p, q) = (at[a], at[b]);
                let door = paint(mat::DOOR, 0xffffff);
                let wall = m.corridor[1];
                let cap = |i: usize| if desc.nodes[i].kind == Kind::Exit { door } else { wall };
                let kind = if gate { Space::Vestibule } else { Space::Corridor };
                // A ramp starts past the level floor at its ends.
                let d = (q - p).truncate();
                let lead = |i: usize| if desc.nodes[i].kind == Kind::Exit { 0. } else { (d.length() * 0.35).min(3.2) };
                if (p.z - q.z).abs() > 0.05 {
                    let u = d.normalize_or(Vec2::X).extend(0.);
                    let (p1, q1) = (p + u * lead(a), q - u * lead(b));
                    m.passage(p, p1 + u * 0.02, half, kind, [cap(a), none]);
                    m.passage(p1, q1, half, kind, [if lead(a) == 0. { cap(a) } else { none }, if lead(b) == 0. { cap(b) } else { none }]);
                    m.passage(q1 - u * 0.02, q, half, kind, [none, cap(b)]);
                } else {
                    m.passage(p, q, half, kind, [cap(a), cap(b)]);
                }
                for i in [a, b] {
                    size[i] = size[i].max(half);
                }
                let cost = p.distance(q) / 1.3;
                m.s.ways[a].push(Way { to: b, cost, kind: WayKind::Floor });
                m.s.ways[b].push(Way { to: a, cost, kind: WayKind::Floor });
                if gate {
                    let d = (q - p).truncate().normalize_or(Vec2::X);
                    m.s.gates.push(((p + q) * 0.5, d));
                }
            }
            _ => {}
        }
    }
    for (i, node) in desc.nodes.iter().enumerate() {
        if node.kind == Kind::Exit && !m.s.exits.iter().any(|e| e.node == i) && desc.links.iter().any(|l| desc.node(&l.a) == i || desc.node(&l.b) == i) {
            let to = m.s.ways[i].first().map(|w| at[w.to]).or_else(|| m.s.halls.iter().find_map(|h| h.mouths.iter().find(|m| m.0 == i).map(|m| h.point(m.1.x, m.1.y, h.z[0])))).unwrap_or(at[i] + Vec3::X);
            let dir = (at[i] - to).truncate().normalize_or(Vec2::X);
            m.s.exits.push(Exit { node: i, name: node.name.clone(), street: node.street.clone(), leads: node.leads, at: at[i], dir, opening: vec![], lift: None, look: Look::Plain, wall: 0 });
        }
        // A room where passages meet, unless it stands on a platform.
        let on_platform = m.s.halls.iter().any(|h| {
            let q = h.local(at[i].truncate());
            (at[i].z - h.z[0]).abs().min((at[i].z - h.z[1]).abs()) < 0.3 && q.x.abs() < h.length * 0.5 && q.y.abs() < h.gap * 0.5 + 2.
        });
        if node.kind == Kind::Node && size[i] > 0. && !on_platform {
            let busy = desc.links.iter().filter(|l| desc.node(&l.a) == i || desc.node(&l.b) == i).count() > 2;
            m.pad(at[i], size[i].max(1.9) + if busy { 1.1 } else { 0.25 }, if busy { Space::Vestibule } else { Space::Corridor });
        }
    }
    m.s.exits.sort_by_key(|e| e.node);
    for (i, e) in m.s.exits.iter().enumerate() {
        for k in &mut m.s.inclines {
            if k.exit.is_some() && k.b.distance(e.at) < 0.01 {
                k.exit = Some(i);
            }
        }
        if let Some(l) = e.lift {
            m.s.lifts[l].exit = Some(i);
        }
    }
    std::mem::swap(&mut m.s.places, &mut at);
}

/// What only the middle vault has: oval lamps in its flanks, a pattern along its floor.
fn globe(m: &mut Make, p: Vec3, dir: Vec2) {
    let ring = |r: f32, z: f32, j: i32, n: i32| p + (Vec2::from_angle(j as f32 * std::f32::consts::TAU / n as f32) * r).extend(z);
    let mut lathe = |profile: &[(f32, f32)], n: i32, mat: u8, colour: u32| {
        for w in profile.windows(2) {
            for j in 0..n {
                m.s.quads.push(Quad { p: [ring(w[0].0, w[0].1, j, n), ring(w[0].0, w[0].1, j + 1, n), ring(w[1].0, w[1].1, j + 1, n), ring(w[1].0, w[1].1, j, n)], mat, colour });
            }
        }
    };
    lathe(&[(0.42, 0.), (0.42, 0.34), (1.1, 0.4), (1.1, 0.46), (0.3, 0.5)], 8, mat::PAINT, 0x5b2f26);
    lathe(&[(0.26, 0.5), (0.26, 1.72), (0.4, 1.86)], 12, mat::RIB, 0xa2a3a4);
    // Panes in a dark frame: every ring of the ball is a facet high.
    let (r, mid) = (0.86f32, 2.55f32);
    let at = |k: i32| { let a = (k as f32 / 6. - 0.5) * std::f32::consts::PI; (r * a.cos(), mid + r * a.sin()) };
    let rings: Vec<(f32, f32)> = (0..=6).map(at).collect();
    lathe(&rings, 10, mat::GLAZE, 0xdfe5e2);
    for k in 0..6 {
        for j in 0..10 {
            let (a, b) = (ring(rings[k].0, rings[k].1, j, 10), ring(rings[k + 1].0, rings[k + 1].1, j, 10));
            tube(&mut m.s.quads, a, b, 0.014, mat::PAINT, 0x6d6e70);
            if k > 0 { tube(&mut m.s.quads, a, ring(rings[k].0, rings[k].1, j + 1, 10), 0.014, mat::PAINT, 0x6d6e70); }
        }
    }
    m.fence(p, dir, vec2(1.9, 1.9));
}
fn nave_dress(m: &mut Make, h: &Hall) {
    let st = &h.desc.style;
    let (d, w) = (h.dir.extend(0.), h.dir.perp().extend(0.));
    let [from, to] = h.reach;
    if st.ovals {
        let n = ((to - from) / 3.1) as i32;
        for i in 0..n {
            let u = from + (i as f32 + 0.5) * (to - from) / n as f32;
            for s in [-1f32, 1.] {
                let p = h.point(u, s * h.bore * 0.45, h.z[0] + 2.3);
                let to_wall = (w * s * 0.82 + Vec3::Z * 0.57).normalize();
                let far = m.s.sight(p, to_wall, 6.);
                if !(0.3..5.5).contains(&far) { continue }
                let at = p + to_wall * (far - 0.07);
                let up = d.cross(to_wall) * s;
                let ring = |k: usize, r: f32, out: f32| {
                    let (y, x) = (k as f32 / 20. * std::f32::consts::TAU).sin_cos();
                    let q = at + d * x * (0.92 * r) + up * y * (0.58 * r);
                    // The vault curves away behind the flat lamp; the rim follows it.
                    let on = (q - p).normalize();
                    if out < 0. { p + on * (m.s.sight(p, on, 7.) - 0.015) } else { q - to_wall * out }
                };
                let mut quads = Vec::new();
                for k in 0..20 {
                    let flip = |p: [Vec3; 4]| if s > 0. { p } else { [p[1], p[0], p[3], p[2]] };
                    // The rim stands out, the shade inside swells gently.
                    quads.push(Quad { p: flip([ring(k, 1.05, -1.), ring(k + 1, 1.05, -1.), ring(k + 1, 1., 0.07), ring(k, 1., 0.07)]), mat: mat::PAINT, colour: 0xe4e0d6 });
                    quads.push(Quad { p: flip([ring(k, 1., 0.02), ring(k + 1, 1., 0.02), ring(k + 1, 0.55, 0.09), ring(k, 0.55, 0.09)]), mat: mat::LAMP, colour: 0xb4b0a6 });
                    if k % 2 == 0 {
                        quads.push(Quad { p: flip([ring(k, 0.55, 0.09), ring(k + 1, 0.55, 0.09), ring(k + 2, 0.55, 0.09), at - to_wall * 0.11]), mat: mat::LAMP, colour: 0xb4b0a6 });
                    }
                }
                m.s.quads.extend(quads);
                if i % 2 == 0 {
                    m.s.lamps.push(Lamp { at: at - to_wall * 0.2, along: d * 0.8, colour: WARM * 0.9 });
                }
            }
        }
    }
    if let Some(c) = &st.diamonds {
        let colour = Finish { colour: c.clone(), ..Default::default() }.rgb(0x9a5f50);
        let r = (h.bore - 0.5).min(1.9);
        let n = ((to - from) / (2. * r + 0.3)) as i32;
        for i in 0..n {
            let o = h.point(from + (i as f32 + 0.5) * (to - from) / n as f32, 0., h.z[0] + 0.006);
            let c = |k: usize, r: f32| o + match k % 4 { 0 => d, 1 => w, 2 => -d, _ => -w } * r;
            for k in 0..4 {
                m.s.quads.push(Quad { p: [c(k, r), c(k + 1, r), c(k + 1, r * 0.66), c(k, r * 0.66)], mat: mat::FLOOR, colour });
            }
            m.s.quads.push(Quad { p: [c(0, r * 0.3), c(1, r * 0.3), c(2, r * 0.3), c(3, r * 0.3)], mat: mat::FLOOR, colour });
        }
    }
}
fn st_open(h: &Hall) -> bool {
    h.desc.style.form == "open"
}
/// Galleries: floors that cross the air of a hall below get a slab and a glass rail.
fn slabs(m: &mut Make) {
    let walks = m.s.walks.clone();
    let floor = m.corridor[0];
    let loose = |s: &Station, p: Vec3| s.inside(p + Vec3::Z * 0.06) && s.inside(p - Vec3::Z * 0.2) && s.sight(p + Vec3::Z * 0.06, -Vec3::Z, 2.) > 0.3;
    for w in walks.iter().filter(|w| w.incline.is_none() && w.slope.length() < 0.02) {
        let n = w.plan.len();
        let mid = w.plan.iter().sum::<Vec2>() / n as f32;
        // Four corners make a grid of plates; more make a fan.
        let mut plates: Vec<[Vec2; 4]> = Vec::new();
        if n == 4 {
            let (a, b, d) = (w.plan[0], w.plan[1], w.plan[3]);
            let (nu, nv) = (((b - a).length() / 1.).ceil().max(1.) as i32, ((d - a).length() / 1.).ceil().max(1.) as i32);
            for i in 0..nu {
                for j in 0..nv {
                    let at = |i: i32, j: i32| a + (b - a) * (i as f32 / nu as f32) + (d - a) * (j as f32 / nv as f32);
                    plates.push([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
        } else {
            plates.extend((0..n / 2).map(|i| [mid, w.plan[i * 2], w.plan[(i * 2 + 1) % n], w.plan[(i * 2 + 2) % n]]));
        }
        for p in plates {
            let c = p.iter().sum::<Vec2>() / 4.;
            let z = w.at(c);
            if !loose(&m.s, c.extend(z)) || m.s.well(c, z) || m.s.halls.iter().any(|h| h.z.iter().any(|f| (f - z).abs() < 0.6) && h.local(c).x.abs() < h.length * 0.5) {
                continue;
            }
            let q = p.map(|p| p.extend(z));
            let down = q.map(|p| p - Vec3::Z * 0.3);
            m.s.quads.push(Quad { p: q, mat: floor.mat, colour: floor.colour });
            m.s.quads.push(Quad { p: [down[3], down[2], down[1], down[0]], mat: mat::PLASTER, colour: 0xc4c1b8 });
            for i in 0..4 {
                let (a, b) = (q[i], q[(i + 1) % 4]);
                let out = ((b - a).truncate().perp() * -1.).normalize_or(Vec2::X);
                let past = (a + b).truncate() * 0.5 + out * 0.3;
                if (a - b).length() < 0.2 || walks.iter().any(|w| w.has(past) && (w.at(past) - z).abs() < 0.45) {
                    continue;
                }
                m.s.quads.push(Quad { p: [down[i], down[(i + 1) % 4], b, a], mat: mat::PANEL, colour: 0xb4b1a8 });
                if !m.s.inside(past.extend(z + 0.5)) {
                    continue;
                }
                let along = (b - a).truncate();
                let mid = (a + b) * 0.5 - (out * 0.04).extend(0.);
                m.block(mid + Vec3::Z * 0.06, along.normalize(), vec3(along.length() - 0.04, 0.016, 0.92), mat::GLASS, 0xb8c8cc);
                m.block(mid + Vec3::Z * 0.98, along.normalize(), vec3(along.length(), 0.05, 0.05), mat::STEEL, 0xb4b8ba);
            }
        }
    }
}
fn h2(d: Vec3) -> Vec2 {
    d.truncate().normalize_or(Vec2::X)
}
fn over_hole(edge: &[Vec3], p: Vec2) -> bool {
    let side = |i: usize| { let (a, b) = (edge[i].truncate(), edge[(i + 1) % edge.len()].truncate()); (b - a).perp_dot(p - a) };
    (0..edge.len()).all(|i| side(i) > -0.02) || (0..edge.len()).all(|i| side(i) < 0.02)
}
fn lamps(m: &mut Make) {
    let mut found: Vec<(Vec3, Vec3, Vec3, f32)> = Vec::new();
    let mut hung: Vec<(Vec3, Vec3, f32, f32, f32, f32, Option<u32>)> = Vec::new();
    for (i, s) in m.s.solids.iter().enumerate() {
        let kind = m.s.rooms[s.room as usize];
        // The long way of a swept piece is its first face's texture direction.
        let f = &s.faces[0];
        let (o, u) = (f.skin.o, f.skin.u);
        if matches!(kind, Space::Hall | Space::Tunnel) || s.faces.len() < 6 || i >= m.s.rooms.len() {
            continue;
        }
        let len = s.faces[0].p.iter().map(|p| (*p - o).dot(u)).fold(0., f32::max);
        let mid = (s.lo + s.hi) * 0.5;
        if kind == Space::Lift || u == Vec3::X && f.skin.o == Vec3::ZERO {
            found.push((mid.truncate().extend(s.lo.z + 1.5), Vec3::X, if kind == Space::Lift { COOL } else { WARM }, 0.6));
            continue;
        }
        let half = (f.p[2] - f.p[1]).length().max((f.p[1] - f.p[0]).length().min(3.));
        let axis = o + u.truncate().perp().extend(0.).normalize_or(Vec3::Y) * 0.;
        let _ = (half, axis);
        let start = f.p.iter().sum::<Vec3>() / f.p.len() as f32 - u * len * 0.5;
        if kind == Space::Shaft && s.faces.len() > 12 {
            // Two lines of tubes along an escalator tunnel, on either side of its crown.
            let wide = f.p.iter().map(|p| (*p - start).dot(u.truncate().perp().normalize_or(Vec2::Y).extend(0.)).abs()).fold(0., f32::max);
            for e in [-1f32, 1.] {
                let v = u.truncate().perp().normalize_or(Vec2::Y).extend(0.) * e * wide * 0.66;
                hung.push((start + v, u, len, 9., 3.4, 0.4, None));
            }
            continue;
        }
        let n = (len / 3.6).ceil().max(1.) as usize;
        for j in 0..n {
            found.push((start + u * len * (j as f32 + 0.5) / n as f32 + Vec3::Z * 1.5, u, WARM, 0.7));
        }
    }
    let mut over: Vec<Hall> = Vec::new();
    for h in &m.s.halls {
        let half = h.length * 0.5;
        if h.form == Form::Trivault {
            let d = h.dir.extend(0.);
            for s in [-1i8, 1] {
                hung.push((h.point(-half, h.deck(s).0 - h.out(s) * 0.55, h.floor(s)), d, h.length, 3.45, 5., 0.62, None));
                if h.reach[1] - h.reach[0] > 3. {
                    hung.push((h.point(h.reach[0], s as f32 * h.bore * 0.52, h.z[0]), d, h.reach[1] - h.reach[0], 3.35, 5., 0.55, None));
                }
            }
            continue;
        }
        if h.desc.style.lights_across {
            over.push(h.clone());
            continue;
        }
        if !st_open(&h) {
            let d = h.dir.extend(0.);
            let tall = h.height > 6.;
            let high = if h.form == Form::Vault || tall && h.desc.style.tray.is_some() { 4.4 } else { 9. };
            let tray = h.desc.style.tray.as_ref().map(|c| Finish { colour: c.clone(), ..Default::default() }.rgb(0xc1201f));
            for s in [-1i8, 1] {
                hung.push((h.point(-half, h.deck(s).0 - h.out(s) * 0.5, h.floor(s)), d, h.length, high, 4., 0.62, tray));
                let inner = (h.deck(s).0 - h.out(s) * 0.5).abs() * 0.4;
                if h.island && h.gap > 11. && h.desc.style.skylight.is_none_or(|w| inner > w * 0.5) {
                    hung.push((h.point(-half, (h.deck(s).0 - h.out(s) * 0.5) * 0.4, h.floor(s)), d, h.length, high.max(4.8), 4., 0.42, tray));
                }
            }
            continue;
        }
        let n = (h.length / 5.).round() as usize;
        for j in 0..n {
            let u = -half + h.length * (j as f32 + 0.5) / n as f32;
            let d = h.dir.extend(0.);
            for s in [-1i8, 1] {
                found.push((h.point(u, h.deck(s).0 - h.out(s) * 0.9, h.floor(s) + 2.), d, WARM, 2.2));
            }
        }
    }
    for h in &over {
        across(&mut m.s, h);
    }
    // Tubes in one line with their housings, carried by rods.
    for (o, d, len, high, pitch, power, tray) in hung {
        let n = (len / pitch).round().max(1.) as usize;
        let step = len / n as f32;
        for j in 0..n {
            let p = o + d * (j as f32 + 0.5) * step + Vec3::Z * 1.8;
            if !m.s.inside(p) {
                continue;
            }
            let up = m.s.sight(p, Vec3::Z, 9.);
            if !(0.5..8.5).contains(&up) {
                continue;
            }
            let lift = (up - 0.14).min(high - 1.8);
            let at = p + Vec3::Z * lift;
            let a = d * step * 0.38;
            if m.s.sight(at, d, step * 0.5) < step * 0.49 || m.s.sight(at, -d, step * 0.5) < step * 0.49 {
                continue;
            }
            tube(&mut m.s.quads, at - a, at + a, 0.062, mat::LAMP, 0xfff1d6);
            if let Some(colour) = tray {
                m.block(at + Vec3::Z * 0.055, h2(d), vec3(step, 0.2, 0.05), mat::PAINT, colour);
                for e in [-1f32, 1.] {
                    m.block(at + d.cross(Vec3::Z) * 0.115 * e - Vec3::Z * 0.02, h2(d), vec3(step, 0.02, 0.125), mat::PAINT, colour);
                }
            }
            for e in [-1f32, 1.] {
                tube(&mut m.s.quads, at + a * e, at + d * step * 0.5 * e, 0.056, mat::PAINT, 0xc9c6be);
                if (0.2..6.).contains(&(up - lift)) {
                    m.block(at + d * step * 0.44 * e, h2(d), vec3(0.018, 0.018, up - lift), mat::PAINT, 0x4d4b48);
                }
            }
            m.s.lamps.push(Lamp { at, along: a, colour: WARM * (step * 0.38) * 1.25 * power });
        }
    }
    let mut kept: Vec<Vec3> = Vec::new();
    for (p, along, colour, half) in found {
        if !m.s.inside(p) {
            continue;
        }
        let up = m.s.sight(p, Vec3::Z, 9.);
        if up > 8.5 || up < 0.4 {
            continue;
        }
        let at = p + Vec3::Z * (up - 0.05);
        if kept.iter().any(|k| k.distance(at) < 1.5) {
            continue;
        }
        kept.push(at);
        let a = along * half;
        let b = along.truncate().perp().normalize_or(Vec2::Y).extend(0.) * 0.11;
        // Keep the fitting on a ceiling that slopes or curves.
        if (m.s.sight(p + a, Vec3::Z, 9.) - up - a.z.abs() * 0.).abs() > 0.6 && along.z.abs() < 0.01 {
            continue;
        }
        // There is no ceiling over open stairs.
        if m.s.exits.iter().any(|e| at.z > e.at.z - 0.3 && e.opening.len() > 2 && over_hole(&e.opening, at.truncate())) { continue; }
        m.s.quads.push(Quad { p: [at - a - b, at - a + b, at + a + b, at + a - b], mat: mat::LAMP, colour: 0xfff1d6 });
        m.s.lamps.push(Lamp { at: at - Vec3::Z * 0.03, along: a, colour: colour * half.max(0.8) });
    }
}

/// Rows of short tubes across a hall, each a little further along than the one before it.
fn across(s: &mut Station, h: &Hall) {
    let (d, w) = (h.dir.extend(0.), h.dir.perp().extend(0.));
    let (lo, hi) = if h.island { (-h.gap * 0.5 - 1.2, h.gap * 0.5 + 1.2) } else { (-h.platform().1 + 0.6, h.platform().1 - 0.6) };
    let step = 2.55;
    let n = (h.length / step) as i32;
    let k = ((hi - lo) / 1.9) as i32;
    for i in 0..n {
        let u = (i as f32 + 0.5) * step - h.length * 0.5;
        let mut lit = Vec::new();
        for j in 0..k {
            let v = lo + (j as f32 + 0.5) * (hi - lo) / k as f32;
            let p = h.point(u + (j as f32 - k as f32 * 0.5) * 0.24, v, h.z[0] + 2.);
            if !s.inside(p) { continue }
            let up = s.sight(p, Vec3::Z, 9.);
            if up > 8.8 || up < 0.35 || s.sight(p + Vec3::Z * (up - 0.12), w, 0.9) < 0.85 || s.sight(p + Vec3::Z * (up - 0.12), -w, 0.9) < 0.85 { continue }
            let at = p + Vec3::Z * (up - 0.035);
            let (a, b) = (w * 0.72, d * -0.075);
            block(&mut s.quads, at - Vec3::Z * 0.02, h.dir, vec3(0.19, 1.52, 0.05), mat::PAINT, 0x5a5650);
            let at = at - Vec3::Z * 0.024;
            s.quads.push(Quad { p: [at - a - b, at - a + b, at + a + b, at + a - b], mat: mat::LAMP, colour: 0xfff1d6 });
            lit.push(at);
        }
        // One source for up to three neighbours is plenty for the light on the walls.
        for t in lit.chunks(3) {
            let at = t.iter().sum::<Vec3>() / t.len() as f32 - Vec3::Z * 0.06;
            s.lamps.push(Lamp { at, along: w * (t[0].distance(t[t.len() - 1]) * 0.5 + 0.7), colour: WARM * 0.55 * t.len() as f32 });
        }
    }
}

fn furnish(m: &mut Make, desc: &Desc) {
    for k in 0..m.s.halls.len() {
        let h = m.s.halls[k].clone();
        let half = h.length * 0.5;
        let st = &h.desc.style;
        let line = line_colour(&h.desc.line);
        let clear = |s: &Station, p: Vec3, r: f32| {
            s.stands(p)
                && s.places.iter().zip(&s.desc.nodes).all(|(q, n)| n.kind == Kind::Edge || q.distance(p) > r + 2.)
                && s.inclines.iter().all(|i| {
                    let l = i.local(p.truncate());
                    l.y.abs() > i.half + r || l.x < -3. || l.x > i.run() + 3. || i.a.z.min(i.b.z) > p.z + 3. || i.a.z.max(i.b.z) < p.z - 0.5
                })
        };
        if let (Some(beam), Form::Box) = (&st.hipped, h.form) {
            let colour = Finish { colour: beam.clone(), ..Default::default() }.rgb(0x3a2420);
            let n = (h.length / 2.4) as i32;
            for i in 0..n {
                let p = h.point((i as f32 + 0.5) * 2.4 - half, 0., h.z[0] + h.height + HIP - 0.34);
                if m.s.inside(p - Vec3::Z * 0.1) && m.s.sight(p - Vec3::Z * 0.1, Vec3::Z, 2.) > 0.3 {
                    m.block(p, h.dir, vec3(0.16, TROUGH * 2. + 0.3, 0.3), mat::PAINT, colour);
                }
            }
        }
        // Columns on a cut-and-cover platform.
        if h.form == Form::Box && h.z[0] == h.z[1] {
            let rows = st.columns.unwrap_or(if h.island { 1 } else { 0 });
            let step = st.column_spacing.unwrap_or(6.).clamp(4., 15.);
            let edge = h.platform().0;
            let round = st.column_shape.as_deref() == Some("round");
            let count = ((h.length - 4.) / step) as i32;
            for i in 0..=count {
                let u = (i as f32 - count as f32 * 0.5) * step;
                let across: &[f32] = match (h.island, rows) { (true, 1) => &[0.], (true, 2..) => &[-0.45, 0.45], (false, 1..) => &[-1.6, 1.6], _ => &[] };
                for &v in across {
                    let v = if h.island { v * edge } else { v.signum() * (edge + 3.) };
                    let p = h.point(u, v, h.z[0]);
                    if !clear(&m.s, p, 1.) {
                        continue;
                    }
                    m.s.halls[k].columns.push(vec2(u, v));
                    let (mat_, colour) = (finish(&st.pillar.finish), st.pillar.rgb(0xb9b3a8));
                    if round && mat_ == mat::MIRROR {
                        column(&mut m.s.quads, p, h.height, colour);
                        m.fence(p, h.dir, vec2(0.8, 0.8));
                        m.shade(p, h.dir, vec2(0.8, 0.8));
                    } else if round {
                        // The ribs of the steel ones are one to a side.
                        let (n, r) = if mat_ == mat::RIB { (12, 0.38) } else if h.island { (24, 0.3) } else { (24, 0.38) };
                        for j in 0..n {
                            let a = |j: i32| p + Vec2::from_angle(j as f32 * std::f32::consts::TAU / n as f32).extend(0.) * r;
                            let up = Vec3::Z * h.height;
                            m.s.quads.push(Quad { p: [a(j), a(j + 1), a(j + 1) + up, a(j) + up], mat: mat_, colour });
                        }
                        m.fence(p, h.dir, Vec2::splat(r * 2. - 0.05));
                        m.shade(p, h.dir, Vec2::splat(r * 2. - 0.05));
                    } else {
                        let size = match st.column_shape.as_deref() {
                            Some("slab") => vec3(1.8, 0.4, h.height),
                            Some("slim") => vec3(0.45, 0.45, h.height),
                            _ => vec3(0.7, 0.7, h.height),
                        };
                        m.thing(p, h.dir, size, mat_, colour);
                    }
                }
            }
        }
        if st.track_columns && !h.island && h.z[0] == h.z[1] {
            let step = st.column_spacing.unwrap_or(9.);
            let count = ((h.length - 3.) / step) as i32;
            let (mat_, colour) = (finish(&st.pillar.finish), st.pillar.rgb(0x8f9092));
            for i in 0..=count {
                let p = h.point((i as f32 - count as f32 * 0.5) * step, 0., h.z[0] - BED);
                let up = Vec3::Z * (h.height + BED);
                if st.column_shape.as_deref() == Some("square") {
                    m.block(p, h.dir, vec3(0.75, 0.55, h.height + BED), mat_, colour);
                    continue;
                }
                for j in 0..16 {
                    let a = |j: i32| p + Vec2::from_angle(j as f32 * std::f32::consts::TAU / 16.).extend(0.) * 0.3;
                    m.s.quads.push(Quad { p: [a(j), a(j + 1), a(j + 1) + up, a(j) + up], mat: mat_, colour });
                }
            }
        }
        if let Some(c) = st.fields.as_ref().filter(|_| h.island) {
            let colour = Finish { colour: c.clone(), ..Default::default() }.rgb(0x7a5a4a);
            let wide = h.platform().0 * 0.42;
            let n = (h.length / 6.) as i32;
            for i in 0..n {
                let p = h.point((i as f32 + 0.5) * h.length / n as f32 - half, 0., h.z[0]);
                let (a, b) = (h.dir.extend(0.) * 1.5, h.dir.perp().extend(0.) * wide);
                if [-1f32, 0., 1.].iter().all(|x| [-1f32, 0., 1.].iter().all(|y| clear(&m.s, p + a * *x + b * *y, 0.3))) {
                    let p = p + Vec3::Z * 0.005;
                    m.s.quads.push(Quad { p: [p - a - b, p + a - b, p + a + b, p - a + b], mat: mat::FLOOR, colour });
                }
            }
        }
        if st.globes && h.island {
            for i in -2..=2 {
                let p = h.point(i as f32 * h.length * 0.19, 0., h.z[0]);
                if clear(&m.s, p, 2.2) {
                    globe(m, p, h.dir);
                }
            }
        }
        if h.form == Form::Trivault && h.reach[1] - h.reach[0] > 6. {
            nave_dress(m, &h);
        }
        for s in [-1i8, 1] {
            let z = h.floor(s);
            let sf = s as f32;
            let (e, back) = h.deck(s);
            let out = h.out(s);
            // Coping stone, safety line and studs along the edge.
            let d = h.dir.extend(0.);
            let w = h.dir.perp().extend(0.);
            let strip = |m: &mut Make, v0: f32, v1: f32, lift: f32, mat_: u8, colour: u32| {
                let (a, b) = (h.point(-half, v0, z + lift), h.point(half, v0, z + lift));
                let c = w * (v1 - v0);
                m.s.quads.push(Quad { p: if v1 > v0 { [a, b, b + c, a + c] } else { [a + c, b + c, b, a] }, mat: mat_, colour });
            };
            if h.form == Form::Trivault {
                strip(m, e, e - out * 0.86, 0.006, mat::FLOOR, 0x7d766e);
                strip(m, e - out * 0.86, e - out * 1.06, 0.008, mat::STUDS, 0xe9e4d6);
            } else {
                strip(m, e, e - out * 0.42, 0.006, mat::STONE, 0xcfc9bf);
                strip(m, e - out * 0.62, e - out * 0.78, 0.008, mat::LINE, 0xf2f0e6);
            }
            // Rails, sleepers' shadow line and the third rail under its cover.
            let v = sf * h.gap * 0.5;
            let rail_z = z - RAIL;
            for side in [-0.7175f32, 0.7175] {
                // A bright head on a rusty web and foot.
                let long = (half + TUNNEL) * 2.;
                m.block(h.point(0., v + side, rail_z - 0.042), h.dir, vec3(long, 0.07, 0.042), mat::STEEL, 0xa9a49d);
                m.block(h.point(0., v + side, rail_z - 0.15), h.dir, vec3(long, 0.024, 0.11), mat::TRACKBED, 0x7a5a45);
                m.block(h.point(0., v + side, rail_z - 0.172), h.dir, vec3(long, 0.14, 0.024), mat::TRACKBED, 0x7a5a45);
            }
            // Sleepers sunk in the slab, with the plates and clips that hold the rails.
            let n = (half / 0.7) as i32;
            for i in -n..=n {
                let u = i as f32 * 0.7;
                let bed = z - BED - 0.01;
                m.lump(h.point(u, v, bed), h.dir, vec3(0.24, 2.3, 0.075), mat::CONCRETE, 0x6f6960);
                for side in [-0.7175f32, 0.7175] {
                    m.lump(h.point(u, v + side, bed + 0.06), h.dir, vec3(0.17, 0.36, 0.045), mat::TRACKBED, 0x6b5445);
                    for e in [-0.1f32, 0.1] { m.lump(h.point(u, v + side + e, bed + 0.1), h.dir, vec3(0.055, 0.075, 0.07), mat::TRACKBED, 0x57463b); }
                }
            }
            m.block(h.point(0., v + out * 1.42, rail_z - 0.05), h.dir, vec3((half + TUNNEL) * 2., 0.16, 0.13), mat::PAINT, 0xb8a57a);
            // Cables along the running tunnel walls.
            for e in [-1f32, 1.] {
                for i in 0..4 {
                    m.block(h.point(e * (half + TUNNEL * 0.5), v + out * 1.97, z - 0.1 + i as f32 * 0.16), h.dir, vec3(TUNNEL - 0.4, 0.05, 0.05), mat::RUBBER, 0x26241f);
                }
            }
            // The coloured band of lenses at the height of the name.
            if st.wall.finish == "aluminium_lens" && !st.wall.accent.is_empty() && h.form != Form::Trivault {
                let at = v + out * 1.985;
                let c = st.wall.accent(line);
                for (z0, z1, colour) in [(1.28, 1.52, mix(c, 0x9fd4e0, 0.5)), (1.52, 2., c), (2., 2.24, mix(c, 0x9fd4e0, 0.5))] {
                    let (a, b) = (h.point(-half * out, at, z + z0), h.point(half * out, at, z + z0));
                    let up = Vec3::Z * (z1 - z0);
                    m.s.quads.push(Quad { p: [a, b, b + up, a + up], mat: mat::LENS, colour });
                }
            }
            // Name of the station on the wall behind the track, and the line's band.
            let wall_v = v + out * 2.;
            let reach = st.band_high.unwrap_or([0.02, if h.form == Form::Trivault { 1.9 } else { h.height - 0.02 }]);
            let named = courses(st, line).iter().try_fold(0f32, |y, c| if c.name { Err(y) } else { Ok(y + c.high) }).err().unwrap_or(0.);
            for (u, wide, p, [low, high]) in bands(st, h.length - 1., reach) {
                // Behind the letters the wall itself shows, also in a strip lower than they are
                // where no course is marked for them.
                let near = (0..6).map(|i| (u + wide * 0.5 - (i as f32 - 2.5) * h.length / 6.).abs()).fold(f32::MAX, f32::min);
                if high > named && near < desc.name.chars().count() as f32 * 0.17 + 0.5 + wide * 0.5 || (m.s.sight(h.point(u + wide * 0.5, v, z + 1.9), w * out, 4.) - 2.).abs() > 0.35 {
                    continue;
                }
                let (a, b) = if out > 0. { (u, u + wide) } else { (u + wide, u) };
                let (a, b) = (h.point(a, wall_v - out * 0.02, z + low), h.point(b, wall_v - out * 0.02, z + low));
                let up = Vec3::Z * (high - low);
                m.s.quads.push(Quad { p: [a, b, b + up, a + up], mat: p.mat, colour: p.colour });
            }
            for i in 0..6 {
                let u = (i as f32 - 2.5) * h.length / 6.;
                if (m.s.sight(h.point(u, v, z + 1.9), w * out, 4.) - 2.).abs() > 0.35 {
                    continue;
                }
                {
                    let mut y = if matches!(st.wall.finish.as_str(), "aluminium_lens" | "strips") && h.form == Form::Trivault { 0.14 } else { 0. };
                    let mut spot = (1.42, ROW, None);
                    let mut behind = st.wall.rgb(line);
                    for c in courses(st, line) {
                        if c.name || st.rows.len() == 1 { behind = c.paint.colour }
                        if c.name {
                            spot = (y, c.high, matches!(c.paint.mat, mat::LENS | mat::DENT).then_some(c.paint.colour));
                        }
                        y += c.high;
                    }
                    let high = spot.1.min(0.46);
                    let ink = st.letters.as_ref().map_or(0xb9b2a2, |c| Finish { colour: c.clone(), ..Default::default() }.rgb(0xb9b2a2));
                    let plate = st.plate.as_ref().map(|c| Finish { colour: c.clone(), ..Default::default() }.rgb(line)).or(spot.2);
                    let ink = legible(ink, plate.unwrap_or(behind));
                    m.s.names.push(Name { at: h.point(u, wall_v - out * 0.03, z + spot.0 + (spot.1 - high) * 0.5), right: d * out, text: desc.name.to_uppercase(), high, plate, ink, line });
                }
                continue;
            }
            // Benches against the pillars or back to back in the middle.
            let bench_v = if h.form == Form::Trivault { (h.bore + 1.25) * sf } else if h.island { 0.55 * sf } else { back + out * 0.45 };
            let n = (h.length / 14.) as i32;
            for i in 0..n {
                let mut u = (i as f32 + 0.5) * h.length / n as f32 - half;
                if h.form == Form::Trivault {
                    // Between two portals.
                    let Some(near) = h.portals.iter().copied().min_by(|a, b| (a - u).abs().total_cmp(&(b - u).abs())) else { continue };
                    if h.desc.style.open_columns {
                        continue;
                    }
                    if (near - u).abs() < 5. {
                        u = near + 3.5;
                    }
                }
                let p = h.point(u, bench_v, z);
                if !clear(&m.s, h.point(u, bench_v + out * 0.6, z), 1.4) || m.s.halls[k].columns.iter().any(|c| c.distance(vec2(u, bench_v)) < 1.7) {
                    continue;
                }
                bench(m, p, h.dir, 1.8);
            }
            // Bins and an information point.
            for (u, kind) in [(-half * 0.55, 0), (half * 0.45, 0), (-half * 0.15, 1), (half * 0.8, 1)] {
                let v = bench_v + if h.island && h.form != Form::Trivault { sf * 0.4 } else { 0. };
                let p = h.point(u + 1.7, v, z);
                if !clear(&m.s, p, 0.9) || h.portals.iter().any(|q| (q - u - 1.7).abs() < h.portal() + 0.4) || m.s.halls[k].columns.iter().any(|c| c.distance(vec2(u + 1.7, v)) < 1.4) {
                    continue;
                }
                if kind == 0 {
                    m.thing(p, h.dir, vec3(0.42, 0.34, 0.95), mat::STEEL, 0x9a9d9f);
                    m.block(p + Vec3::Z * 0.95, h.dir, vec3(0.46, 0.38, 0.05), mat::PAINT, 0x2b2d30);
                } else {
                    help_point(m, p, h.dir);
                }
            }
        }
    }
    for k in 0..m.s.halls.len() {
        dress(m, k);
    }
    slabs(m);
    let gates = m.s.gates.clone();
    for (at, d) in gates {
        // Yellow validators across the way into the paid area, no turnstiles.
        for v in [-2.1f32, -0.7, 0.7, 2.1] {
            let p = at + (d.perp() * v).extend(0.);
            if !m.s.stands(p) || m.s.landing(p, 0.3) {
                continue;
            }
            m.thing(p, d, vec3(0.16, 0.16, 1.02), mat::STEEL, 0xa5a9ab);
            m.block(p + Vec3::Z * 1.02, d, vec3(0.2, 0.26, 0.4), mat::PAINT, 0xf5c400);
            m.block(p + Vec3::Z * 1.2, d, vec3(0.215, 0.16, 0.12), mat::RUBBER, 0x14181b);
        }
        let floor = |v: f32, l: f32| at + (d * l + d.perp() * v).extend(0.012);
        m.s.quads.push(Quad { p: [floor(-2.9, -0.06), floor(-2.9, 0.06), floor(2.9, 0.06), floor(2.9, -0.06)].map(|p| p), mat: mat::LINE, colour: 0xd8232a });
        // Ticket machines by the wall, on the street side.
        for e in [-1f32, 1.] {
            for along in [2.1, 2.85] {
                let p = at + (d * -along * e + d.perp() * 2.72 * e).extend(0.);
                if m.s.stands(p - (d.perp() * 0.6 * e).extend(0.)) && !m.s.landing(p, 0.8) {
                    machine(m, p, d.perp() * -e);
                }
            }
        }
    }
    slopes(m);
    for l in m.s.lifts.clone() {
        lift(m, &l);
    }
}
/// The frame of a lift: posts, glass down to the landings, doorways left free.
/// Cabin and doors move, so they are drawn apart.
/// What makes a deep station's platforms its own: tubes at the feet of the pillars,
/// bars in the floor, marble where there is no way through.
fn dress(m: &mut Make, k: usize) {
    let h = m.s.halls[k].clone();
    let st = &h.desc.style;
    if h.form != Form::Trivault {
        return;
    }
    let z = h.z[0];
    let half = h.length * 0.5;
    let (near, far) = (h.bore, h.bore + 0.9);
    // Pillars: what the passages leave of the middle vault's walls.
    let mut cuts = vec![h.reach[0]];
    let mut portals = h.portals.clone();
    portals.sort_by(f32::total_cmp);
    for p in &portals {
        cuts.extend([p - h.portal(), p + h.portal()]);
    }
    cuts.push(h.reach[1]);
    if st.bumpers {
        for s in [-1f32, 1.] {
            for c in cuts.chunks(2).filter(|c| c[1] - c[0] > 0.4) {
                for (lift, off) in [(0.1f32, 0.09f32), (0.21, 0.09)] {
                    let (a, b) = (c[0] - off, c[1] + off);
                    let (n, f) = (s * (near - off), s * (far + off));
                    let p = |u: f32, v: f32| h.point(u, v, z + lift);
                    let ends = [c[0] > h.reach[0] + 0.1, c[1] < h.reach[1] - 0.1];
                    let mut bar = |a: Vec3, b: Vec3| tube(&mut m.s.quads, a, b, 0.036, mat::STEEL, 0xbfc3c5);
                    bar(p(a, n), p(b, n));
                    bar(p(a, f), p(b, f));
                    if ends[0] { bar(p(a, n), p(a, f)); }
                    if ends[1] { bar(p(b, n), p(b, f)); }
                }
            }
        }
    }
    // Two framed plans on an end of the middle vault that nothing leads through.
    for (u, way) in [(h.reach[0], 1f32), (h.reach[1], -1.)] {
        let face = h.point(u, 0., z + 1.5);
        if h.reach[1] - h.reach[0] < 4. || (m.s.sight(face + (h.dir * way * 0.5).extend(0.), (h.dir * -way).extend(0.), 3.) - 0.5).abs() > 0.05 || h.bore < 2. {
            continue;
        }
        let r = (h.dir.perp() * -way).extend(0.) * -1.;
        for e in [-0.95f32, 0.95] {
            for (w, t, off, mat_, colour) in [(0.83f32, 0.59f32, 0.03f32, mat::PAINT, 0xe08a12u32), (0.75, 0.51, 0.036, mat::PLAN, 0xffffff)] {
                let c = face + r * e + (h.dir * way * off).extend(0.) + Vec3::Z * 0.05;
                let (a, b) = (r * w, Vec3::Z * t);
                m.s.quads.push(Quad { p: [c - a - b, c + a - b, c + a + b, c - a + b], mat: mat_, colour });
            }
        }
    }
    let flat = |m: &mut Make, u0: f32, u1: f32, v0: f32, v1: f32, lift: f32, mat_: u8, colour: u32| {
        m.s.quads.push(Quad { p: [h.point(u0, v0, z + lift), h.point(u1, v0, z + lift), h.point(u1, v1, z + lift), h.point(u0, v1, z + lift)], mat: mat_, colour });
    };
    if st.stripes {
        let dark = 0x55504b;
        for &p in &portals {
            for e in [-1.05f32, -0.35, 0.35, 1.05] {
                let u = p + e * h.portal() * 0.9;
                flat(m, u - 0.09, u + 0.09, -h.bore * 0.8, h.bore * 0.8, 0.004, mat::FLOOR, dark);
            }
        }
        let n = (h.length / 7.) as i32;
        for i in 0..n {
            let u = (i as f32 + 0.5) * h.length / n as f32 - half;
            for s in [-1i8, 1] {
                let (e, back) = h.deck(s);
                let (a, b) = (e - h.out(s) * 1.25, back + h.out(s) * 0.5);
                flat(m, u - 0.11, u + 0.11, a.min(b), a.max(b), 0.004, mat::FLOOR, dark);
            }
        }
    }
    if !st.blind.finish.is_empty() {
        let (matl, colour) = (finish(&st.blind.finish), st.blind.rgb(0xe4e0d8));
        for (a, b) in [(-half, h.reach[0]), (h.reach[1], half)] {
            if b - a < 0.6 {
                continue;
            }
            for s in [-1f32, 1.] {
                let (p, q) = if s > 0. { (a, b) } else { (b, a) };
                let v = s * (far + 0.015);
                let (p, q) = (h.point(q, v, z), h.point(p, v, z));
                let up = Vec3::Z * 2.2;
                m.s.quads.push(Quad { p: [p, q, q + up, p + up], mat: matl, colour });
                if st.bumpers {
                    for lift in [0.1, 0.21] {
                        let o = h.point(0., s * (far + 0.09), z + lift) - h.point(0., s * (far + 0.015), z);
                        tube(&mut m.s.quads, p + o, q + o, 0.036, mat::STEEL, 0xbfc3c5);
                    }
                }
            }
        }
    }
}
fn lift(m: &mut Make, l: &Lift) {
    let u = l.face[0];
    let r = 1.08f32;
    for e in [u, u.perp(), -u, -u.perp()] {
        let t = e.perp();
        let mid = l.at + e * r;
        // Wherever the shaft passes through open air, at its landings or in between.
        let out = l.at + e * (r + 0.35);
        let top = l.z[1] + 2.4;
        let mut z = l.z[0] + 0.1;
        while z < top {
            if !m.s.inside(out.extend(z)) {
                z += 0.2;
                continue;
            }
            let base = l.z.iter().copied().find(|l| (l - z).abs() < 0.35).unwrap_or(z - m.s.sight(out.extend(z), -Vec3::Z, 1.));
            let up = (m.s.sight(out.extend(z), Vec3::Z, 12.) + z).min(top) - base;
            let door = (0..2).any(|k| (l.z[k] - base).abs() < 0.35 && l.door(k).dot(e) > 0.7);
            for s in [-1f32, 1.] {
                m.block((mid + t * s * (r - 0.03)).extend(base), t, vec3(0.08, 0.08, up), mat::STEEL, 0x9ea4a7);
                if door {
                    m.block((mid + t * s * 0.66).extend(base), t, vec3(0.08, 0.1, 2.2), mat::STEEL, 0xb4babd);
                    m.block((mid + t * s * 0.86).extend(base), t, vec3(0.34, 0.016, 2.2), mat::GLASS, 0xb8c8cc);
                    let (a, b) = (mid + t * s * 0.64, mid + t * s * r);
                    m.s.barriers.push(Barrier { a: a.extend(base), b: b.extend(base) });
                }
            }
            if door {
                m.block(mid.extend(base + 2.12), t, vec3(2.1, 0.12, 0.14), mat::STEEL, 0xb4babd);
                if up > 2.3 {
                    m.block(mid.extend(base + 2.26), t, vec3(2.1, 0.016, up - 2.26), mat::GLASS, 0xb8c8cc);
                }
                // The call button beside the door.
                m.block((l.at + e * (r + 0.05) + t * 0.84).extend(base + 1.), t, vec3(0.12, 0.05, 0.22), mat::STEEL, 0x7d8386);
                m.block((l.at + e * (r + 0.08) + t * 0.84).extend(base + 1.08), t, vec3(0.05, 0.03, 0.05), mat::SCREEN, 0xe0a020);
            } else {
                m.block(mid.extend(base), t, vec3(2.1, 0.016, up), mat::GLASS, 0xb8c8cc);
                m.s.barriers.push(Barrier { a: (mid - t * r).extend(base), b: (mid + t * r).extend(base) });
            }
            z = base + up + 0.2;
        }
    }
}
fn bench(m: &mut Make, p: Vec3, u: Vec2, length: f32) {
    m.fence(p, u, vec2(length, 0.46));
    m.shade(p, u, vec2(length, 0.46));
    for j in 0..4 {
        m.block(p + (u.perp() * (j as f32 - 1.5) * 0.115).extend(0.42), u, vec3(length, 0.1, 0.045), mat::WOOD, 0x9c6b3e);
    }
    for e in [-0.38f32, 0.38] {
        m.block(p + (u * length * e).extend(0.), u, vec3(0.06, 0.4, 0.42), mat::STEEL, 0x3d4246);
    }
}
fn help_point(m: &mut Make, p: Vec3, u: Vec2) {
    m.thing(p, u, vec3(0.5, 0.26, 1.9), mat::PAINT, 0xe8e6df);
    for e in [-1f32, 1.] {
        let face = p + (u.perp() * e * 0.135).extend(0.);
        m.block(face + Vec3::Z * 1.2, u, vec3(0.3, 0.012, 0.42), mat::RUBBER, 0x1a2733);
        m.block(face + Vec3::Z * 0.98, u, vec3(0.09, 0.02, 0.09), mat::PAINT, 0xd22b2b);
        m.block(face + Vec3::Z * 0.82, u, vec3(0.09, 0.02, 0.09), mat::PAINT, 0x2b6fd2);
    }
    m.block(p + Vec3::Z * 1.9, u, vec3(0.5, 0.28, 0.16), mat::PAINT, 0xd22b2b);
}
/// `n` points at whoever uses it.
/// A low stone wall about the hole in the pavement, open where the stairs begin.
fn parapet(s: &mut Station, hole: &[Vec3], at: Vec3, dir: Vec2) {
    const THICK: f32 = 0.24;
    const HIGH: f32 = 0.92;
    if hole.len() < 3 { return; }
    let own = |p: &Vec3| { let d = (*p - at).truncate(); vec2(d.dot(dir), d.dot(dir.perp())) };
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in hole { lo = lo.min(own(p)); hi = hi.max(own(p)); }
    let mut block = |a: Vec2, b: Vec2, z: [f32; 2], inner: usize, colour: u32| {
        let p = |x: f32, y: f32, z: f32| (at.truncate() + dir * x + dir.perp() * y).extend(at.z + z);
        let c = [[a.x, a.y], [b.x, a.y], [b.x, b.y], [a.x, b.y]];
        for i in 0..4 {
            let (q, r) = (c[i], c[(i + 1) % 4]);
            // The stairs' own wall carries on below.
            let z = if i == inner { [z[0].max(0.), z[1]] } else { z };
            s.quads.push(Quad { p: [p(q[0], q[1], z[0]), p(r[0], r[1], z[0]), p(r[0], r[1], z[1]), p(q[0], q[1], z[1])], mat: mat::STONE, colour });
        }
        s.quads.push(Quad { p: c.map(|q| p(q[0], q[1], z[1])), mat: mat::STONE, colour });
    };
    // Below the pavement too: the street does not follow the stairs' level exactly.
    for (a, b, inner) in [
        (vec2(lo.x - THICK, lo.y - THICK), vec2(hi.x - 0.1, lo.y), 2),
        (vec2(lo.x - THICK, hi.y), vec2(hi.x - 0.1, hi.y + THICK), 0),
        (vec2(lo.x - THICK, lo.y), vec2(lo.x, hi.y), 1),
    ] {
        block(a, b, [-0.9, HIGH], inner, 0xa39d92);
        let e = Vec2::splat(0.035);
        block(a - e, b + e, [HIGH, HIGH + 0.07], 9, 0xb9b3a7);
    }
}
/// A yellow ticket machine on its post, as they stand at Nádraží Veleslavín and Národní třída.
fn machine(m: &mut Make, p: Vec3, n: Vec2) {
    const YELLOW: u32 = 0xf2a508;
    m.s.machines.push((p, n));
    let u = n.perp();
    m.thing(p, u, vec3(0.42, 0.3, 0.94), mat::PAINT, YELLOW);
    m.block(p, u, vec3(0.43, 0.31, 0.05), mat::RUBBER, 0x24211c);
    let head = p + (n * 0.05).extend(0.);
    m.block(head + Vec3::Z * 0.9, u, vec3(0.5, 0.4, 0.99), mat::PAINT, YELLOW);
    m.block(head + Vec3::Z * 1.89, u, vec3(0.47, 0.37, 0.012), mat::PAINT, 0xd98f06);
    // Everything on the front: across, height of its lower edge, size with its depth.
    let mut on = |x: f32, z: f32, w: f32, h: f32, deep: f32, mat: u8, colour: u32| m.block(p + (u * x + n * (0.25 + deep * 0.5 - 0.002)).extend(z), u, vec3(w, deep, h), mat, colour);
    // The seams of its doors, and the lock below.
    on(0., 0.955, 0.47, 0.004, 0.003, mat::RUBBER, 0x4a3408);
    on(0., 1.5, 0.47, 0.004, 0.003, mat::RUBBER, 0x4a3408);
    for x in [-0.235, 0.235] { on(x, 0.955, 0.004, 0.9, 0.003, mat::RUBBER, 0x4a3408); }
    on(-0.11, 1.68, 0.2, 0.135, 0.004, mat::PAINT, 0xb9b4c4);
    on(0.13, 1.68, 0.12, 0.12, 0.006, mat::STEEL, 0x585c61);
    on(0.13, 1.735, 0.05, 0.007, 0.009, mat::RUBBER, 0x08090a);
    on(-0.07, 1.525, 0.135, 0.125, 0.01, mat::STEEL, 0x303338);
    on(-0.07, 1.525, 0.13, 0.05, 0.034, mat::RUBBER, 0x17181b);
    on(-0.07, 1.6, 0.03, 0.024, 0.013, mat::SCREEN, 0x145026);
    on(0.1, 1.585, 0.028, 0.028, 0.012, mat::STEEL, 0xb4b8ba);
    // The screen in its raised frame.
    for (x, z, w, h) in [(0., 1.135, 0.46, 0.05), (0., 1.445, 0.46, 0.045), (-0.2, 1.185, 0.06, 0.26), (0.2, 1.185, 0.06, 0.26)] {
        on(x, z, w, h, 0.034, mat::PAINT, YELLOW);
    }
    on(0., 1.185, 0.34, 0.26, 0.008, mat::SCREEN, 0x080d15);
    for (k, c) in [0x1f3d58, 0x1f3d58, 0x1f3d58, 0x1f3d58, 0x295226, 0x295226].into_iter().enumerate() {
        let z = 1.392 - k as f32 * 0.028;
        on(0.0, z, 0.2, 0.022, 0.0095, mat::SCREEN, c);
        on(0.128, z, 0.05, 0.022, 0.0095, mat::SCREEN, 0x794e11);
    }
    for (k, c) in [0x262c34, 0x345879, 0x345879, 0x34652f].into_iter().enumerate() { on(-0.135, 1.388 - k as f32 * 0.045, 0.05, 0.036, 0.0095, mat::SCREEN, c); }
    on(-0.135, 1.196, 0.05, 0.03, 0.0095, mat::SCREEN, 0x761614);
    on(0.027, 1.196, 0.25, 0.03, 0.0095, mat::SCREEN, 0x121a23);
    // Tickets, cards, change.
    on(-0.05, 1.06, 0.15, 0.055, 0.012, mat::STEEL, 0x33363a);
    on(-0.05, 1.064, 0.13, 0.034, 0.015, mat::RUBBER, 0x070809);
    on(-0.05, 0.965, 0.1, 0.085, 0.05, mat::RUBBER, 0x1d1f23);
    on(-0.05, 1.018, 0.066, 0.024, 0.053, mat::SCREEN, 0x4c5649);
    for k in 0..3 { on(-0.072 + k as f32 * 0.022, 0.985, 0.015, 0.02, 0.054, mat::RUBBER, 0x3a3d42); }
    for (k, c) in [0x2b3d8f, 0xe8e6e0, 0xc8402a, 0x2d6f9e].into_iter().enumerate() { on(-0.195, 0.965 + k as f32 * 0.032, 0.036, 0.024, 0.003, mat::PAINT, c); }
    on(0.1, 1.045, 0.13, 0.055, 0.003, mat::PAINT, 0xd8d2dc);
    on(0.135, 0.965, 0.11, 0.055, 0.012, mat::STEEL, 0x3a3d41);
    on(0.135, 0.969, 0.09, 0.03, 0.015, mat::RUBBER, 0x060708);
    // The post's own door stands back under the head.
    let mut low = |x: f32, z: f32, w: f32, h: f32, deep: f32, mat: u8, colour: u32| m.block(p + (u * x + n * (0.15 + deep * 0.5 - 0.002)).extend(z), u, vec3(w, deep, h), mat, colour);
    for (x, z, w, h) in [(0., 0.12, 0.36, 0.004), (0., 0.84, 0.36, 0.004), (-0.18, 0.12, 0.004, 0.72), (0.18, 0.12, 0.004, 0.72)] {
        low(x, z, w, h, 0.003, mat::RUBBER, 0x4a3408);
    }
    low(0.03, 0.66, 0.05, 0.05, 0.008, mat::STEEL, 0xa8acae);
    low(0.03, 0.675, 0.012, 0.02, 0.01, mat::RUBBER, 0x0a0a0b);
}
/// Treads, balustrades and handrails. Escalator steps move, so they are drawn apart.
fn slopes(m: &mut Make) {
    let all = m.s.inclines.clone();
    for i in &all {
        let u = i.dir().extend(0.);
        let w = i.dir().perp().extend(0.);
        let rise = i.b - i.a;
        let moving = i.lanes.iter().any(|l| l.kind != LaneKind::Stairs);
        // `entrance` builds the rails of those it knows.
        let known = i.exit.is_some_and(|e| m.s.exits[e].look != Look::Plain);
        let (step, front, tread) = if known { (mat::HEWN, 0x73706b, 0x8a8781) } else { (mat::STONE, 0xa79f93, 0xc1b9ac) };
        for (n, lane) in i.lanes.iter().enumerate() {
            // Without escalators beside them, stairs reach from wall to wall.
            let l = w * if n == 0 && (!moving || known && lane.kind == LaneKind::Stairs) { -i.half } else { lane.v - lane.half };
            let r = w * if n + 1 == i.lanes.len() && (!moving || known && lane.kind == LaneKind::Stairs) { i.half } else { lane.v + lane.half };
            if lane.kind != LaneKind::Stairs {
                // Comb plates cover the place where the steps turn over.
                for (o, way) in [(i.a, -1f32), (i.b, 1.)] {
                    let (p, q) = (o + u * way * 0.36 + Vec3::Z * 0.014, o + u * way * 0.95 + Vec3::Z * 0.008);
                    let (p, q) = if way > 0. { (p, q) } else { (q, p) };
                    m.s.quads.push(Quad { p: [p + l, q + l, q + r, p + r], mat: mat::STEEL, colour: 0x9ba1a4 });
                }
            }
            if lane.kind == LaneKind::Stairs {
                let d = rise / i.steps as f32;
                let run = u * d.dot(u);
                for j in 0..i.steps {
                    let p = i.a + d * j as f32;
                    let up = Vec3::Z * d.z;
                    m.s.quads.push(Quad { p: [p + r, p + l, p + l + up, p + r + up], mat: step, colour: front });
                    m.s.quads.push(Quad { p: [p + l + up, p + l + up + run, p + r + up + run, p + r + up], mat: step, colour: tread });
                    // First and last step of a flight are marked.
                    if j == 0 || j + 1 == i.steps || j % 14 == 0 {
                        let n = run.normalize_or(Vec3::X) * 0.05;
                        let z = up + Vec3::Z * 0.003;
                        m.s.quads.push(Quad { p: [p + l + z, p + l + z + n, p + r + z + n, p + r + z], mat: mat::LINE, colour: 0xf2c230 });
                    }
                }
            }
        }
        // Panels between lanes and along the walls, with a rail on top.
        let mut edges: Vec<(f32, f32)> = vec![];
        // Known stairs reach the wall, which carries their rail.
        if !(known && moving && i.lanes[0].kind == LaneKind::Stairs) { edges.push((-i.half, i.lanes[0].v - i.lanes[0].half)); }
        for p in i.lanes.windows(2) {
            edges.push((p[0].v + p[0].half, p[1].v - p[1].half));
        }
        let last = i.lanes.last().unwrap();
        if !(known && moving && last.kind == LaneKind::Stairs) { edges.push((last.v + last.half, i.half)); }
        for (a, b) in edges {
            let ext = u * 0.35;
            let (p, q) = (i.a - ext, if i.exit.is_some() { i.b } else { i.b + ext });
            let h = if moving { 0.86 } else { 0.9 };
            let (wa, wb) = (w * (a + 0.005), w * (b - 0.005));
            let up = Vec3::Z * h;
            let down = Vec3::Z * -0.25;
            let mut quad = |p: [Vec3; 4], mat: u8, colour: u32| m.s.quads.push(Quad { p, mat, colour });
            if moving {
                let (front, back) = ((p + wa, p + wb), (q + wa, q + wb));
                quad([front.0 + down, back.0 + down, back.0 + up, front.0 + up], mat::STEEL, 0xaab0b3);
                quad([back.1 + down, front.1 + down, front.1 + up, back.1 + up], mat::STEEL, 0xaab0b3);
                quad([front.0 + up, back.0 + up, back.1 + up, front.1 + up], mat::STEEL, 0x8b9094);
                quad([front.1 + down, front.0 + down, front.0 + up, front.1 + up], mat::STEEL, 0x8b9094);
                quad([back.0 + down, back.1 + down, back.1 + up, back.0 + up], mat::STEEL, 0x8b9094);
            }
            for v in [a, b] {
                // Handrail: beside each lane that this edge borders.
                if (v.abs() - i.half).abs() < 0.01 && moving || known && !moving {
                    continue;
                }
                let c = w * if moving { v + if v == a { 0.05 } else { -0.05 } } else if v < 0. { v + 0.07 } else { v - 0.07 };
                let (s, t) = (w * 0.035, Vec3::Z * 0.055);
                let z = Vec3::Z * (h + 0.01);
                let (p, q) = (p + c + z, q + c + z);
                let (matl, col) = if moving { (mat::RUBBER, 0x101112) } else { (mat::STEEL, 0xb4b8ba) };
                quad([p - s + t, q - s + t, q + s + t, p + s + t], matl, col);
                quad([p - s, q - s, q - s + t, p - s + t], matl, col);
                quad([q + s, p + s, p + s + t, q + s + t], matl, col);
                if !moving {
                    break;
                }
            }
        }
        // A flight standing free in a hall has a railing with posts, not a wall beside it.
        if !moving {
            let n = (i.run() / 1.25).ceil().max(1.) as i32;
            for e in [-1f32, 1.] {
                let side = w * e * (i.half - 0.07);
                let free: Vec<bool> = (0..=n).map(|j| m.s.inside(i.a + rise * (j as f32 / n as f32) + w * e * (i.half + 0.3) + Vec3::Z * 0.5)).collect();
                for j in 0..=n as usize {
                    if !free[j] {
                        continue;
                    }
                    let p = i.a + rise * (j as f32 / n as f32) + side;
                    tube(&mut m.s.quads, p, p + Vec3::Z * 0.92, 0.022, mat::STEEL, 0xb4b8ba);
                    if j < n as usize && free[j + 1] {
                        for z in [0.3f32, 0.6] {
                            tube(&mut m.s.quads, p + Vec3::Z * z, p + rise / n as f32 + Vec3::Z * z, 0.012, mat::STEEL, 0xb4b8ba);
                        }
                    }
                }
            }
        }
        // Posters along a long escalator tunnel.
        if moving && i.height > 4. && !known {
            let n = (i.run() / 3.4) as usize;
            for j in 1..n.saturating_sub(1) {
                for e in [-1f32, 1.] {
                    let o = i.point((j as f32 + 0.5) * i.run() / n as f32, e * (i.half - 0.03)) + Vec3::Z * 0.98;
                    let r = rise.normalize_or(Vec3::X) * e;
                    let up = Vec3::Z * 0.98;
                    let seed = ((j as u32).wrapping_mul(2654435761u32.wrapping_mul(3)) ^ (e > 0.) as u32 * 0x9e37) & 0xffffff;
                    for (grow, mat_, colour, off) in [(0.03f32, mat::STEEL, 0x8d9194u32, 0.0f32), (0., mat::POSTER, seed, 0.006)] {
                        let c = o - w * e * off;
                        let (a, z) = (r * (0.33 + grow), up.normalize() * grow);
                        m.s.quads.push(Quad { p: [c - a - z, c + a - z, c + a + up + z, c - a + up + z], mat: mat_, colour });
                    }
                }
            }
        }
        // A glass parapet round the hole where the flight goes down through a floor.
        if i.exit.is_none() {
            let z = i.b.z;
            let first = ((i.height - 0.3) / rise.z.max(0.1) * i.run()).min(i.run());
            let first = i.run() - first;
            let open = |s: f32, v: f32| m.s.stands(m.s.settle(i.a.lerp(i.b, s / i.run()).truncate().extend(z) + w * v));
            let mut panes: Vec<(Vec3, Vec3)> = Vec::new();
            for e in [-1f32, 1.] {
                let v = e * (i.half + 0.04);
                let n = ((i.run() - first) / 1.1).round().max(1.) as usize;
                for j in 0..n {
                    let at = |j: usize| first + (i.run() - first) * j as f32 / n as f32;
                    if open((at(j) + at(j + 1)) * 0.5, e * (i.half + 0.6)) {
                        let p = |s: f32| (i.a + u * s + w * v).with_z(z);
                        panes.push((p(at(j)), p(at(j + 1))));
                    }
                }
            }
            if first > 0.8 && open(first - 0.7, 0.) {
                let p = |v: f32| (i.a + u * (first - 0.04) + w * v).with_z(z);
                let n = (i.half * 2. / 1.1).round().max(1.) as usize;
                panes.extend((0..n).map(|j| (p(-i.half + 2. * i.half * j as f32 / n as f32), p(-i.half + 2. * i.half * (j + 1) as f32 / n as f32))));
            }
            for (p, q) in panes {
                let mid = (p + q) * 0.5;
                let along = (q - p).truncate();
                m.block(mid + Vec3::Z * 0.06, along.normalize(), vec3(along.length() - 0.06, 0.016, 0.9), mat::GLASS, 0xb8c8cc);
                m.block(mid, along.normalize(), vec3(along.length(), 0.06, 0.06), mat::STEEL, 0x8b9094);
                m.block(mid + Vec3::Z * 0.98, along.normalize(), vec3(along.length(), 0.05, 0.05), mat::STEEL, 0xb4b8ba);
            }
        }
        // Underside, seen from a hall below.
        let (l, r, z) = (w * -i.half, w * i.half, Vec3::Z * if moving { -0.74 } else { -0.32 });
        m.s.quads.push(Quad { p: [i.a + r + z, i.b + r + z, i.b + l + z, i.a + l + z], mat: mat::PLASTER, colour: 0xcfcabf });
        for s in [l, r] {
            let q = [i.a + s + z, i.b + s + z, i.b + s, i.a + s];
            m.s.quads.push(Quad { p: q, mat: mat::PANEL, colour: 0xb9b5ab });
            m.s.quads.push(Quad { p: [q[3], q[2], q[1], q[0]], mat: mat::PANEL, colour: 0xb9b5ab });
        }
    }
}

/// Signs say what can be reached from where they hang, and nothing else.
fn signs(s: &mut Station, desc: &Desc) {
    let mut goals: Vec<Goal> = (0..s.exits.len()).map(Goal::Exit).collect();
    for h in 0..s.halls.len() {
        goals.extend([Goal::Track(h, -1), Goal::Track(h, 1)]);
    }
    let routes: Vec<_> = goals.iter().map(|g| s.towards(*g, false)).collect();
    let label = |s: &Station, g: Goal| match g {
        Goal::Exit(e) => {
            let e = &s.exits[e];
            let name = e.name.trim_matches(['(', ')', '-']);
            if e.name.starts_with('(') {
                // Exits without a number are signed by where they lead.
                let text = match name.strip_prefix("Výtah/Lift") { Some(to) => format!("Výtah{to}"), None if name.is_empty() => "Výstup".into(), None => format!("Výstup {name}") };
                return Row { mark: None, text, scale: 0.13 };
            }
            Row { mark: Some((name.chars().take(3).collect(), 0x2f5fa8)), text: if e.street.is_empty() { "Výstup".into() } else { e.street.clone() }, scale: 0.13 }
        }
        Goal::Track(h, side) => {
            let h = &s.halls[h];
            let t = &h.desc.tracks[h.track(side)];
            Row { mark: Some((h.desc.line.clone(), line_colour(&h.desc.line))), text: t.to.clone(), scale: 0.15 }
        }
    };
    let mut out = Vec::new();
    for i in 0..s.places.len() {
        if desc.nodes[i].kind == Kind::Edge {
            continue;
        }
        let mut by_step: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (g, r) in routes.iter().enumerate() {
            if r[i].0 < f32::MAX && r[i].1 != i {
                by_step.entry(r[i].1).or_default().push(g);
            }
        }
        if by_step.len() < 2 {
            continue;
        }
        for (to, list) in by_step {
            let d = (s.places[to] - s.places[i]).truncate().normalize_or(Vec2::X);
            // Both ways of an island platform: one line sign is enough.
            let mut rows: Vec<Row> = Vec::new();
            for g in &list {
                let mut row = label(s, goals[*g]);
                if let Goal::Track(h, side) = goals[*g] {
                    if side > 0 && list.iter().any(|o| goals[*o] == Goal::Track(h, -1)) {
                        let other = label(s, Goal::Track(h, -1)).text;
                        if let Some(r) = rows.iter_mut().find(|r| r.text == other) {
                            r.text = format!("{other} · {}", row.text);
                            continue;
                        }
                    }
                    row.scale = 0.15;
                }
                if !rows.iter().any(|r| r.mark == row.mark && r.text == row.text) { rows.push(row) }
            }
            rows.sort_by_key(|r| r.mark.as_ref().is_some_and(|m| m.0.len() > 1));
            rows.truncate(6);
            let wide = rows.iter().map(|r| (r.text.chars().count() as f32 * 0.56 + 2.) * r.scale).fold(1.2, f32::max) + 0.35;
            let high = rows.iter().map(|r| r.scale * 1.5).sum::<f32>() + 0.1;
            let at = s.places[i] + (d * 1.5).extend(0.);
            let head = s.sight(at + Vec3::Z * 1.7, Vec3::Z, 6.) + 1.7;
            let z = (head - high - 0.08).min(2.75);
            if z < 2.02 || !s.inside(at + Vec3::Z * 1.7) {
                continue;
            }
            // Slide sideways into the free air when the way is narrow.
            let right = -d.perp();
            let room = s.sight(at + Vec3::Z * (z + 0.05), right.extend(0.), 8.) + s.sight(at + Vec3::Z * (z + 0.05), -right.extend(0.), 8.);
            let shrink = (room / (wide + 0.1)).min(1.);
            for r in &mut rows {
                r.scale *= shrink;
            }
            out.push(Sign { at: at + Vec3::Z * z, right: right.extend(0.), size: vec2(wide * shrink, high * shrink), rows, back: INK, leads: Some((i, to)) });
        }
    }
    for h in &s.halls {
        let line = line_colour(&h.desc.line);
        for t in &h.desc.tracks {
            let v = h.lane(t.side);
            let z = h.floor(t.side);
            for u in [-0.36f32, 0., 0.36] {
                let at = h.point(u * h.length, v, z + 2.5);
                if !s.inside(at + Vec3::Z * 0.3) || !s.inside(at - Vec3::Z * 0.6) || s.inclines.iter().any(|i| i.local(at.truncate()).y.abs() < i.half + 1.2 && (-2. ..i.run() + 2.).contains(&i.local(at.truncate()).x) && (i.a.z - z).abs() < 0.5) {
                    continue;
                }
                for f in [-1f32, 1.] {
                    let right = h.dir.perp().extend(0.) * f;
                    out.push(Sign {
                        at: at + h.dir.extend(0.) * f * 0.03, right, size: vec2(2.5, 0.42), back: INK, leads: None,
                        rows: vec![Row { mark: Some((h.desc.line.clone(), line)), text: t.to.clone(), scale: 0.2 }],
                    });
                }
            }
        }
        // The way out, over each mouth, read from the platform.
        for &(node, q) in &h.mouths {
            let mut rows: Vec<Row> = Vec::new();
            for (g, r) in goals.iter().zip(&routes) {
                if r[node].0 == f32::MAX || matches!(g, Goal::Track(k, _) if s.halls[*k].desc.line == h.desc.line) {
                    continue;
                }
                // Only what is nearer from here than from the other mouths.
                if h.mouths.iter().all(|m| m.0 == node || r[m.0].1 == node || r[node].0 <= r[m.0].0 + 1.) {
                    rows.push(label(s, *g));
                }
            }
            rows.sort_by_key(|r| r.mark.as_ref().is_some_and(|m| m.0.len() > 1));
            rows.dedup_by(|a, b| a.mark == b.mark && a.mark.as_ref().is_some_and(|m| m.0.len() == 1));
            rows.truncate(5);
            if rows.is_empty() {
                continue;
            }
            // Stairs are met from their foot, wherever on the platform they stand.
            let foot = h.point(q.x, q.y, h.floor(h.side(q.y)));
            let away = s.inclines.iter().flat_map(|i| [(i.a, i.dir()), (i.b, -i.dir())])
                .filter(|(p, d)| (p.z - foot.z).abs() < 0.8 && d.dot(h.dir).abs() > 0.5)
                .map(|(p, d)| (p.distance(foot), d.dot(h.dir)))
                .filter(|c| c.0 < 4.)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let inward = away.map_or(-q.x, |c| -c.1).signum();
            let wide = rows.iter().map(|r| (r.text.chars().count() as f32 * 0.56 + 2.) * r.scale).fold(1.2, f32::max) + 0.35;
            let high = rows.iter().map(|r| r.scale * 1.5).sum::<f32>() + 0.1;
            let at = h.point(q.x + inward * 1.2, q.y, h.floor(h.side(q.y)));
            let z = (s.sight(at + Vec3::Z * 1.7, Vec3::Z, 6.) + 1.7 - high - 0.1).min(2.9);
            if z > 2.02 && s.inside(at + Vec3::Z * 1.7) {
                let limit = if h.form == Form::Trivault { h.bore * 1.8 } else { 4. };
                let shrink = (limit / wide).min(1.);
                for r in &mut rows {
                    r.scale *= shrink;
                }
                // Read while walking against `inward`.
                out.push(Sign { at: at + Vec3::Z * z, right: h.dir.perp().extend(0.) * inward, size: vec2(wide * shrink, high * shrink), rows, back: INK, leads: Some((node, node)) });
            }
        }
    }
    // Two signs never hang through each other: the later one moves towards its readers.
    let mut hung: Vec<Sign> = Vec::new();
    for mut g in out {
        let face = g.right.cross(Vec3::Z).normalize_or(Vec3::Y);
        let start = g.at;
        let free = [0f32, 3.2, -3.2, 6.4, 9.6].iter().find_map(|k| {
            let at = start + face * *k;
            let clash = hung.iter().any(|o| {
                let twin = o.right.dot(g.right) < -0.99 && (o.at - at).dot(face).abs() < 0.2 && (o.at - at).dot(g.right).abs() < 0.05;
                let near = (0..=8).any(|i| (0..=8).any(|j| {
                    let p = at + g.right * g.size.x * (i as f32 / 8. - 0.5);
                    let q = o.at + o.right * o.size.x * (j as f32 / 8. - 0.5);
                    p.truncate().distance(q.truncate()) < 0.7
                }));
                // Nor does one hide another from whoever walks towards them.
                let hides = o.right.dot(g.right) > 0.9 && (o.at - at).dot(g.right).abs() < (o.size.x + g.size.x) * 0.45 && (o.at - at).dot(face).abs() < 2.8;
                !twin && (near || hides) && at.z < o.at.z + o.size.y && o.at.z < at.z + g.size.y
            });
            let half = g.right * (g.size.x * 0.5 - 0.05);
            (!clash && s.inside(at + half) && s.inside(at - half) && s.inside(at + Vec3::Z * (g.size.y - 0.05))).then_some(at)
        });
        let Some(at) = free else { continue };
        g.at = at;
        // Two thin rods hold it.
        for e in [-0.36f32, 0.36] {
            let p = g.at + g.right * g.size.x * e + Vec3::Z * g.size.y;
            let up = s.sight(p, Vec3::Z, 6.);
            if up > 0.03 && up < 4. {
                block(&mut s.quads, p, g.right.truncate(), vec3(0.025, 0.025, up), mat::STEEL, 0x55595c);
            }
        }
        hung.push(g);
    }
    s.signs.extend(hung);
}
