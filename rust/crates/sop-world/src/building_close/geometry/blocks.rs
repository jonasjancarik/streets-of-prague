//! Façade blocks measured from particular Prague houses. Each file below holds
//! the parts of one house: its window surrounds, ledges, cornice and ground
//! floor. A wall takes all its parts from one set, picked by the look and
//! composition its whole building shares. docs/facade-blocks.md lists the houses.
//!
//! The openings stay those of the atlas module the distant wall draws, so a
//! front keeps its windows where they were when its blocks appear.
use super::kit::Face;
use super::*;
pub mod joinery;
pub mod solid;
mod balbinova;
mod borivojova;
mod fixtures;
mod moravska;
mod nerudova;
pub use fixtures::fixtures;
use joinery::{Sash, Window};
use solid::*;

/// Wall finishes in native_masonry.wgsl: detail x is 200 plus twice this, plus
/// how much rain runs down here (0 to 1).
#[derive(Clone, Copy, PartialEq)]
pub enum Finish {
    Smooth = 0,
    /// Render ruled into courses.
    Ruled = 1,
    /// Small ceramic tiles in straight joints.
    Tiled = 2,
}
impl Finish {
    fn code(self, run: f64) -> f64 {
        200. + self as i32 as f64 * 2. + run.clamp(0., 0.95)
    }
}
fn plaster(mut p: P, finish: Finish, run: f64, shade: f64) -> P {
    p.code = Some([finish.code(run), p.z]);
    p.light = shade;
    p
}
#[derive(Clone, Copy, PartialEq)]
pub enum Set {
    Borivojova78,
    Moravska43,
    Nerudova7,
    /// With its tiles, or in plain render as its neighbours have it.
    Balbinova16(Finish),
}
fn composition(facade: f64) -> usize {
    ((facade * 32768.).fract() * 8.).floor() as usize
}
/// Whole buildings share look, composition and the two-tone bit.
pub fn set_for(facade: f64) -> Option<Set> {
    let style = facade.floor() as usize;
    let packed = ((facade - facade.floor()) * 32768.).floor() as usize;
    let look = packed % 16;
    match (style, look) {
        (0, 0) if composition(facade) / 2 % 2 == 0 => Some(Set::Borivojova78),
        (0, 0) => Some(Set::Moravska43),
        (1, 1) => Some(Set::Nerudova7),
        (2, 2 | 13) => Some(Set::Balbinova16(if composition(facade) % 3 == 0 {
            Finish::Tiled
        } else {
            Finish::Smooth
        })),
        _ => None,
    }
}
/// One window bay of an upper floor.
pub struct Cell {
    pub bay: f64,
    pub h: f64,
    pub row: usize,
    pub layer: usize,
    /// The opening: left, bottom, right, top.
    pub o: [f64; 4],
}
impl Cell {
    pub fn new(layer: usize, row: usize, bay: f64, h: f64) -> Option<Self> {
        let t = tables();
        let r = t.openings.get(layer)?.first()?;
        let mw = bay.min(t.f_street_width[layer]);
        let x = |v: f64| (bay - mw) * 0.5 + mw * v / 256.;
        let o = [x(r[0]), (1. - r[3] / 512.) * h, x(r[2]), (1. - r[1] / 512.) * h];
        (r[4] == 0. && ![26, 111, 113].contains(&layer) && o[2] - o[0] > 0.5 && o[3] - o[1] > 0.7 && o[1] > 0.3).then_some(Self {
            bay,
            h,
            row,
            layer,
            o,
        })
    }
    /// The plain wall round the opening, in one piece with its neighbours.
    fn wall(&self, out: &mut Faces, finish: Finish) {
        let [l, b, r, t] = self.o;
        let xs = [0., l, r, self.bay];
        let ys = [0., b, t, self.h];
        for i in 0..3 {
            for j in 0..3 {
                if (i, j) == (1, 1) {
                    continue;
                }
                out.quad(
                    [
                        P::new(xs[i], ys[j], 0.),
                        P::new(xs[i + 1], ys[j], 0.),
                        P::new(xs[i + 1], ys[j + 1], 0.),
                        P::new(xs[i], ys[j + 1], 0.),
                    ]
                    .map(|p| plaster(p, finish, 0., 1.)),
                    PLASTER,
                    1.,
                );
            }
        }
    }
    /// Under a ledge: its shade, and the dirt the rain has carried off it.
    fn under(&self, out: &mut Faces, finish: Finish, [l, r, top, drop]: [f64; 4], run: f64, shade: f64) {
        let bottom = (top - drop).max(0.);
        if top - bottom < 0.06 {
            return;
        }
        let side = 0.09;
        let xs = [l - side, l, r, r + side].map(|x| x.clamp(0., self.bay));
        let mid = bottom + (top - bottom) * 0.72;
        for i in 0..3 {
            let k = |x: usize| if x == 0 || x == 3 { 0. } else { 1. };
            let at = |x: usize, y: f64, run: f64, dark: f64| {
                plaster(P::new(xs[x], y, 0.008), finish, run * k(x), 1. - (1. - dark) * k(x))
            };
            if xs[i + 1] - xs[i] < 0.002 {
                continue;
            }
            for (y0, y1, r0, r1, d0, d1) in [
                (bottom, mid, 0., run * 0.6, 1., 0.5 + shade * 0.5),
                (mid, top, run * 0.6, run, 0.5 + shade * 0.5, shade),
            ] {
                out.quad(
                    [at(i, y0, r0, d0), at(i + 1, y0, r0, d0), at(i + 1, y1, r1, d1), at(i, y1, r1, d1)],
                    PLASTER,
                    1.,
                );
            }
        }
    }
}
/// What every bay of a floor shares; the caller keeps it for the whole wall.
pub fn cell(set: Set, layer: usize, row: usize, bay: f64, h: f64) -> Option<Vec<Face>> {
    let c = Cell::new(layer, row, bay, h)?;
    let mut out = Faces::default();
    match set {
        Set::Borivojova78 => borivojova::cell(&c, &mut out),
        Set::Moravska43 => moravska::cell(&c, &mut out),
        Set::Nerudova7 => nerudova::cell(&c, &mut out),
        Set::Balbinova16(finish) => balbinova::cell(&c, finish, &mut out),
    }
    Some(out.0)
}
/// The window itself, which differs from flat to flat.
pub fn window(set: Set, layer: usize, row: usize, j: usize, bay: f64, h: f64, seed: f64) -> Vec<Face> {
    let Some(c) = Cell::new(layer, row, bay, h) else {
        return Vec::new();
    };
    let sash = match set {
        Set::Borivojova78 if pick(seed, 1., 60.) < 0.5 => Sash::Casement,
        Set::Borivojova78 => Sash::Divided,
        Set::Moravska43 | Set::Nerudova7 => Sash::Casement,
        Set::Balbinova16(_) => Sash::Broad,
    };
    let mut out = Faces::default();
    Window::pick(sash, seed, j, row).build(&mut out, c.o, set.plane());
    out.0
}
impl Set {
    /// How far back the window stands.
    fn plane(self) -> f64 {
        match self {
            Set::Borivojova78 | Set::Moravska43 => -0.17,
            // Malá Strana windows sit near the face of the wall.
            Set::Nerudova7 => -0.11,
            Set::Balbinova16(_) => -0.085,
        }
    }
}
/// The measured wall a set dresses.
pub struct Front<'a> {
    wall: &'a Wall,
    pub width: f64,
    pub bay: f64,
    pub bays: usize,
    pub ground: f64,
    pub storey: f64,
    pub seed: f64,
    /// The highest level stretches of the wall's top: from, to, height.
    pub tops: Vec<[f64; 3]>,
}
impl<'a> Front<'a> {
    pub fn new(wall: &'a Wall, width: f64, bay: f64, bays: usize, ground: f64, storey: f64, seed: f64) -> Self {
        let mut edges = Vec::<[f64; 3]>::new();
        for t in wall.input.as_chunks::<3>().0 {
            for i in 0..3 {
                let [a, b] = [t[i].facade, t[(i + 1) % 3].facade].map(|p| [f64::from(p[0]), f64::from(p[1])]);
                let (lo, hi) = if a[0] < b[0] { (a, b) } else { (b, a) };
                let y = (a[1] + b[1]) * 0.5;
                if hi[0] - lo[0] < 0.05
                    || (a[1] - b[1]).abs() > 0.02 * (hi[0] - lo[0]) + 0.02
                    || y < ground + 2.
                    || on_wall(wall, (a[0] + b[0]) * 0.5, y + 0.12)
                {
                    continue;
                }
                edges.push([lo[0], hi[0], y]);
            }
        }
        edges.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut tops = Vec::<[f64; 3]>::new();
        for e in edges {
            match tops.iter_mut().find(|t| (t[2] - e[2]).abs() < 0.12 && e[0] - t[1] < 0.06) {
                Some(t) => {
                    t[1] = t[1].max(e[1]);
                    t[2] = t[2].min(e[2]);
                }
                None => tops.push(e),
            }
        }
        tops.retain(|t| t[1] - t[0] > 1.8);
        Self {
            wall,
            width,
            bay,
            bays,
            ground,
            storey,
            seed,
            tops,
        }
    }
    /// Floors with windows, by the lowest sill of the row's modules.
    pub fn rows(&self) -> usize {
        let top = self.tops.iter().map(|t| t[2]).fold(0., f64::max);
        (((top - self.ground) / self.storey + 0.14).floor().max(0.) as usize).min(MAX_ROWS)
    }
    pub fn fits(&self, layer: usize, j: usize) -> bool {
        fits(self.wall, layer, j, 0., self.ground, self.bay)
    }
    pub fn clear(&self, x: f64, y: f64) -> bool {
        on_wall(self.wall, x, y)
    }
}
/// How many floors of blocks a front can have.
pub const MAX_ROWS: usize = 7;
/// Parts that run along the whole front: ledges, quoins, the cornice, and the
/// stonework of a ground floor without shops. In wall metres.
pub fn front(set: Set, f: &Front, module: &impl Fn(usize, usize) -> usize) -> Vec<Face> {
    let mut out = Faces::default();
    match set {
        Set::Borivojova78 => borivojova::front(f, module, &mut out),
        Set::Moravska43 => moravska::front(f, module, &mut out),
        Set::Nerudova7 => nerudova::front(f, module, &mut out),
        Set::Balbinova16(_) => balbinova::front(f, &mut out),
    }
    out.0
}
/// Rusticated courses over the ground floor, stopping at its openings.
/// `course` gives a course's height and how deep its joints are cut.
fn rustic(f: &Front, module: &impl Fn(usize, usize) -> usize, [from, to]: V, count: usize, out: &mut Faces, finish: Finish) {
    let t = tables();
    let step = (to - from) / count as f64;
    let (joint, depth, cut) = (0.034, 0.030, 0.018);
    for j in 0..f.bays {
        let layer = module(j, 0);
        if t.shopfronts.contains(&layer) || !f.fits(layer, j) {
            continue;
        }
        let mw = f.bay.min(t.f_street_width[layer]);
        let x = j as f64 * f.bay;
        let mut holes = Vec::new();
        for r in &t.openings[layer] {
            let side = |v: f64| x + (f.bay - mw) * 0.5 + mw * v / 256.;
            let [b, t] = [r[3], r[1]].map(|v| (1. - v / 512.) * f.ground);
            // A portal's hood takes the wall above it too.
            let (pad, above) = if t - b > f.ground * 0.49 { (0.27, 1.) } else { (0.13, 0.13) };
            holes.push([side(r[0]) - pad, b - 0.12, side(r[2]) + pad, t + above]);
        }
        for i in 0..count {
            let (b, u) = (from + step * i as f64 + joint * 0.5, from + step * (i + 1) as f64 - joint * 0.5);
            let mut spans = vec![[x, x + f.bay]];
            for h in holes.iter().filter(|h| h[1] < u && h[3] > b) {
                spans = spans
                    .into_iter()
                    .flat_map(|[a, c]| [[a, c.min(h[0])], [a.max(h[2]), c]])
                    .filter(|[a, c]| c - a > 0.02)
                    .collect();
            }
            for [a, c] in spans {
                let from = out.0.len();
                out.moulding(&[[b, 0.002], [b + cut, depth], [u - cut, depth], [u, 0.002]], a, c, false, PLASTER);
                for q in &mut out.0[from..] {
                    for p in &mut q.points {
                        *p = plaster(*p, finish, 0., 1.);
                    }
                }
            }
        }
    }
}
/// A row of small square teeth.
fn dentils(out: &mut Faces, [a, b]: V, [low, high]: V, [back, front]: V, pitch: f64) {
    let n = ((b - a) / pitch).round().max(1.);
    for i in 0..n as usize {
        let x = a + (b - a) * (i as f64 + 0.5) / n;
        let half = (b - a) / n * 0.29;
        out.block([x - half, low, x + half, high], back, front, STUCCO);
    }
}
/// Corner blocks, long and short in turn, up one edge of the front.
fn quoins(out: &mut Faces, x: f64, left: bool, [from, to]: V, kind: i32) {
    let n = ((to - from) / 0.34).round().max(1.);
    let h = (to - from) / n;
    for i in 0..n as usize {
        let w = if i % 2 == 0 { 0.44 } else { 0.30 };
        let y = from + h * i as f64;
        let [a, c] = if left { [x, x + w] } else { [x - w, x] };
        out.stone([a + 0.006, y + 0.008, c - 0.006, y + h - 0.008], 0.036, 0.018, kind);
    }
}
