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
pub mod relief;
pub mod solid;
mod balbinova;
mod belehradska;
mod borivojova;
mod door;
mod fixtures;
pub mod ground;
mod krcska;
mod flowers;
mod krizikova;
mod kupeckeho;
mod moravska;
mod nerudova;
mod nerudova_stone;
mod veletrzni;
mod zahrebska;
pub use door::door;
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
    /// Coarse grey render thrown on and scraped.
    Rough = 3,
    /// A panel of stone chippings.
    Chipped = 4,
    /// A concrete panel faced with washed gravel.
    Cast = 5,
    /// The even coat over insulation.
    Coat = 6,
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
    Belehradska83,
    Krizikova44,
    Veletrzni41,
    /// With its ruled bands, or in smooth render.
    Zahrebska36(Finish),
    Nerudova7,
    Nerudova9,
    /// With its tiles, or in plain render as its neighbours have it.
    Balbinova16(Finish),
    /// In scraped render, or smoothed over since.
    Krcska40(Finish),
    /// As built, or insulated since.
    Kupeckeho6(Finish),
}
fn composition(facade: f64) -> usize {
    ((facade * 32768.).fract() * 8.).floor() as usize
}
/// The wall of a cell the blocks leave alone, in the set's own render. Drawn
/// relief and joinery behind the face stay as they are.
pub fn render(set: Set, p: P) -> P {
    let finish = if set == Set::Kupeckeho6(Finish::Cast) { Finish::Cast } else if set == Set::Kupeckeho6(Finish::Coat) { Finish::Coat } else { Finish::Smooth };
    if p.z > -0.02 { plaster(p, finish, 0., p.light) } else { p }
}
/// What a set keeps of an older door cell, whose steps the physics uses: the wall
/// gets the set's render, the steps turn to granite, and the old plinth goes,
/// as every set has its own.
pub fn keep(set: Set, kind: i32, flight: bool, p: [P; 3], list: usize) -> Option<[P; 3]> {
    match kind {
        PLASTER if p.iter().all(|p| p.z > -0.02) => Some(p.map(|p| relief::shaded(render(set, p), list))),
        _ if flight => Some(p.map(|mut q| {
            q.code = Some([1000., q.z]);
            q
        })),
        STONE if p.iter().all(|q| q.z >= 0. && q.y < 0.6) => None,
        // The frieze takes the place of the ledge over the older door.
        STUCCO if set == Set::Krizikova44 && p.iter().all(|q| q.z > 0. && q.y > tables().f_ground[0] - 0.56) => None,
        _ => Some(p),
    }
}
/// Whole buildings share look, composition and the two-tone bit.
pub fn set_for(facade: f64) -> Option<Set> {
    let style = facade.floor() as usize;
    let packed = ((facade - facade.floor()) * 32768.).floor() as usize;
    let look = packed % 16;
    match (style, look) {
        (0, 0) if composition(facade) / 2 % 2 == 0 => Some(Set::Borivojova78),
        (0, 0) => Some(Set::Moravska43),
        (0, 5) => Some(Set::Veletrzni41),
        (0, 6) => Some(Set::Zahrebska36(if composition(facade) % 2 == 1 {
            Finish::Ruled
        } else {
            Finish::Smooth
        })),
        (0, 7) if composition(facade) / 2 % 2 == 0 => Some(Set::Belehradska83),
        (0, 7) => Some(Set::Krizikova44),
        (1, 1) => Some(Set::Nerudova7),
        (1, 9) => Some(Set::Nerudova9),
        (2, 2 | 13) => Some(Set::Balbinova16(if composition(facade) % 3 == 0 {
            Finish::Tiled
        } else {
            Finish::Smooth
        })),
        (3, 3) => Some(Set::Kupeckeho6(Finish::Cast)),
        (3, 10) => Some(Set::Kupeckeho6(Finish::Coat)),
        (2, 12) => Some(Set::Krcska40(if composition(facade) % 4 == 0 {
            Finish::Smooth
        } else {
            Finish::Rough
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
    /// How far the head of the opening is arched.
    pub rise: f64,
}
impl Cell {
    pub fn new(layer: usize, row: usize, bay: f64, h: f64) -> Option<Self> {
        let t = tables();
        let r = t.openings.get(layer)?.first()?;
        let mw = bay.min(t.f_street_width[layer]);
        let x = |v: f64| (bay - mw) * 0.5 + mw * v / 256.;
        let o = [x(r[0]), (1. - r[3] / 512.) * h, x(r[2]), (1. - r[1] / 512.) * h];
        ((r[4] == 0. || layer == 73) && ![26, 111, 113].contains(&layer) && o[2] - o[0] > 0.5 && o[3] - o[1] > 0.7 && o[1] > 0.3).then_some(Self {
            bay,
            h,
            row,
            layer,
            o,
            rise: r[4] / 512. * h,
        })
    }
    /// The arc of the head from left to right; its two corners if it is square.
    fn head(&self) -> Vec<V> {
        let [l, _, r, t] = self.o;
        if self.rise < 0.01 {
            return vec![[l, t], [r, t]];
        }
        let (mid, half) = ((l + r) * 0.5, (r - l) * 0.5);
        let radius = (half * half + self.rise * self.rise) / (2. * self.rise);
        let turn = (half / radius).asin();
        (0..=8)
            .map(|i| {
                let a = turn * (i as f64 / 4. - 1.);
                [mid + radius * a.sin(), t - radius * (1. - a.cos())]
            })
            .collect()
    }
    /// The whole edge of the opening, counter-clockwise from its left foot.
    fn edge(&self) -> Vec<V> {
        let [l, b, r, _] = self.o;
        let mut e = vec![[l, b], [r, b]];
        e.extend(self.head().into_iter().rev());
        e
    }
    /// The moulded frame of an opening, following its head.
    fn surround(&self, p: Profile, foot: f64, out: &mut Faces) {
        if self.rise < 0.01 {
            return out.architrave(p, self.o, foot, STUCCO);
        }
        let [l, _, r, t] = self.o;
        let spring = t - self.rise;
        for i in 1..p.len() {
            let ([o, z], [q, d]) = (p[i - 1], p[i]);
            for (a, c, u, v) in [(l - q, l - o, d, z), (r + o, r + q, z, d)] {
                out.quad([P::new(a, foot, u), P::new(c, foot, v), P::new(c, spring, v), P::new(a, spring, u)], STUCCO, 0.95);
            }
        }
        // The head, drawn a little past the jambs to meet them.
        let mut line = self.head();
        line[0] = [l, spring];
        let n = line.len();
        line[n - 1] = [r, spring];
        for i in 1..p.len() {
            for k in 1..n {
                let at = |k: usize, q: V| {
                    let s = line[k];
                    let out = (s[0] - (l + r) * 0.5) / ((r - l) * 0.5);
                    P::new(s[0] + out * q[0], s[1] + q[0], q[1])
                };
                out.quad([at(k - 1, p[i - 1]), at(k, p[i - 1]), at(k, p[i]), at(k - 1, p[i])], STUCCO, 0.95);
            }
        }
        for (x, s) in [(l, -1.), (r, 1.)] {
            // The square shoulder between jamb and arc.
            for i in 1..p.len() {
                let ([o, z], [q, d]) = (p[i - 1], p[i]);
                let mut f = [
                    P::new(x + s * o, spring, z),
                    P::new(x + s * q, spring, d),
                    P::new(x + s * q, spring + q, d),
                    P::new(x + s * o, spring + o, z),
                ];
                if s < 0. {
                    f.reverse();
                }
                out.quad(f, STUCCO, 0.95);
            }
        }
    }
    /// The plain wall round the opening, in one piece with its neighbours.
    fn wall(&self, out: &mut Faces, finish: Finish) {
        if self.rise > 0.01 {
            self.spandrels(out, finish);
        }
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
    /// The wall above an arched head, down to its springing.
    fn spandrels(&self, out: &mut Faces, finish: Finish) {
        let [l, _, r, t] = self.o;
        let head = self.head();
        let mid = head.len() / 2;
        for i in 1..head.len() {
            let corner = if i <= mid { [l, t] } else { [r, t] };
            let f = [corner, head[i - 1], head[i]];
            out.push(f.iter().map(|p| plaster(P::new(p[0], p[1], 0.), finish, 0., 1.)).collect(), PLASTER, 1.);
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
    Some(faces(set, &c).0)
}
fn faces(set: Set, c: &Cell) -> Faces {
    let mut out = Faces::from_row(c.row, c.h);
    match set {
        Set::Borivojova78 => borivojova::cell(c, &mut out),
        Set::Moravska43 => moravska::cell(c, &mut out),
        Set::Belehradska83 => belehradska::cell(c, &mut out),
        Set::Krizikova44 => krizikova::cell(c, &mut out),
        Set::Zahrebska36(finish) => zahrebska::cell(c, finish, &mut out),
        Set::Veletrzni41 => veletrzni::cell(c, &mut out),
        Set::Nerudova7 => nerudova::cell(c, &mut out),
        Set::Nerudova9 => nerudova_stone::cell(c, &mut out),
        Set::Balbinova16(finish) => balbinova::cell(c, finish, &mut out),
        Set::Krcska40(finish) => krcska::cell(c, finish, &mut out),
        Set::Kupeckeho6(finish) => kupeckeho::cell(c, finish, &mut out),
    }
    out
}
/// The window itself, which differs from flat to flat.
pub fn window(set: Set, layer: usize, row: usize, j: usize, bay: f64, h: f64, seed: f64) -> Vec<Face> {
    let Some(c) = Cell::new(layer, row, bay, h) else {
        return Vec::new();
    };
    let sash = match set {
        Set::Borivojova78 if pick(seed, 1., 60.) < 0.5 => Sash::Casement,
        Set::Borivojova78 => Sash::Divided,
        Set::Krcska40(_) if pick(seed, (j + row * 41) as f64, 61.) < 0.6 => Sash::Replaced,
        Set::Moravska43 | Set::Veletrzni41 | Set::Nerudova7 | Set::Krcska40(_) => Sash::Casement,
        Set::Belehradska83 | Set::Krizikova44 => Sash::Divided,
        Set::Zahrebska36(Finish::Ruled) => Sash::Divided,
        Set::Zahrebska36(_) => Sash::Casement,
        Set::Nerudova9 => Sash::Barred,
        Set::Balbinova16(_) => Sash::Broad,
        Set::Kupeckeho6(_) => Sash::wide(layer),
    };
    let sash = sash.fit(c.o[2] - c.o[0]);
    let mut out = Faces::from_row(row, h);
    Window::pick(sash, seed, j, row).build(&mut out, c.o, set.plane());
    // Some households grow geraniums, behind a rail that keeps the box in.
    let at = (j + row * 41) as f64;
    if row < 5 && c.layer != 62 && c.o[1] > 0.4 && pick(seed, at, 67.) < 0.10 {
        let [l, b, r, _] = c.o;
        let sill = if matches!(set, Set::Balbinova16(_)) { 0.02 } else { 0.035 };
        flowers::boxes(&mut out, [l + 0.02, r - 0.02], b, sill, pick(seed, at, 68.), row <= 2);
        for x in [l + 0.01, r - 0.01] {
            out.bar([x, b + 0.10, -0.05], [x, b + 0.10, 0.155], 0.005, IRON);
        }
        out.bar([l, b + 0.10, 0.155], [r, b + 0.10, 0.155], 0.006, IRON);
    }
    out.0
}
impl Set {
    /// How far the ground floor stands out beside its doors.
    pub fn proud(self) -> f64 {
        if self == Set::Krizikova44 { 0.088 } else { 0.03 }
    }
    fn index(self) -> u8 {
        match self {
            Set::Borivojova78 => 0,
            Set::Moravska43 => 1,
            Set::Belehradska83 => 2,
            Set::Veletrzni41 => 3,
            Set::Zahrebska36(_) => 4,
            Set::Nerudova7 => 5,
            Set::Nerudova9 => 6,
            Set::Balbinova16(_) => 7,
            Set::Krcska40(_) => 8,
            Set::Kupeckeho6(Finish::Cast) => 9,
            Set::Kupeckeho6(_) => 10,
            Set::Krizikova44 => 11,
        }
    }
    pub fn ground(self) -> ground::Ground {
        let plain = ground::Ground {
            finish: Finish::Smooth,
            sash: Sash::Casement,
            plane: -0.17,
            frame: &[],
            stone: false,
            barred: 0.45,
            lattice: false,
        };
        match self {
            Set::Borivojova78 => plain,
            Set::Moravska43 => ground::Ground {
                stone: true,
                sash: Sash::Divided,
                barred: 0.3,
                ..plain
            },
            Set::Belehradska83 | Set::Krizikova44 => ground::Ground {
                finish: Finish::Rough,
                sash: Sash::Divided,
                plane: -0.15,
                ..plain
            },
            Set::Veletrzni41 => ground::Ground {
                plane: -0.15,
                stone: true,
                barred: 0.35,
                ..plain
            },
            Set::Zahrebska36(_) => ground::Ground {
                sash: Sash::Divided,
                plane: -0.15,
                frame: &[[0., 0.034], [0.008, 0.04], [0.142, 0.04], [0.15, 0.002]],
                barred: 0.7,
                lattice: true,
                ..plain
            },
            Set::Nerudova7 => ground::Ground {
                plane: -0.12,
                frame: &[[0., 0.022], [0.014, 0.034], [0.135, 0.034], [0.15, 0.002]],
                stone: true,
                barred: 0.85,
                ..plain
            },
            Set::Nerudova9 => ground::Ground {
                sash: Sash::Barred,
                plane: -0.10,
                frame: &[[0., 0.028], [0.162, 0.028], [0.17, 0.002]],
                stone: true,
                barred: 0.8,
                ..plain
            },
            Set::Balbinova16(finish) => ground::Ground {
                finish,
                sash: Sash::Broad,
                plane: -0.085,
                barred: 0.25,
                ..plain
            },
            Set::Kupeckeho6(finish) => ground::Ground {
                finish: if finish == Finish::Cast { Finish::Rough } else { finish },
                sash: Sash::Wide(0.5, false),
                plane: if finish == Finish::Cast { -0.10 } else { -0.17 },
                barred: 0.2,
                ..plain
            },
            Set::Krcska40(finish) => ground::Ground {
                finish,
                plane: -0.12,
                barred: 0.35,
                ..plain
            },
        }
    }
    fn style(self) -> usize {
        match self {
            Set::Nerudova7 | Set::Nerudova9 => 1,
            Set::Balbinova16(_) | Set::Krcska40(_) => 2,
            Set::Kupeckeho6(_) => 3,
            _ => 0,
        }
    }
    /// The render of the upper floors.
    fn walls(self) -> Finish {
        match self {
            Set::Borivojova78 => Finish::Ruled,
            Set::Belehradska83 | Set::Krizikova44 => Finish::Rough,
            Set::Zahrebska36(finish) | Set::Balbinova16(finish) | Set::Krcska40(finish) | Set::Kupeckeho6(finish) => finish,
            _ => Finish::Smooth,
        }
    }
    /// How far back the window stands.
    fn plane(self) -> f64 {
        match self {
            Set::Borivojova78 | Set::Moravska43 => -0.17,
            Set::Belehradska83 | Set::Krizikova44 | Set::Veletrzni41 | Set::Zahrebska36(_) => -0.15,
            // Malá Strana windows sit near the face of the wall.
            Set::Nerudova7 => -0.11,
            Set::Nerudova9 => -0.09,
            Set::Balbinova16(_) => -0.085,
            Set::Krcska40(_) => -0.12,
            Set::Kupeckeho6(Finish::Cast) => -0.10,
            Set::Kupeckeho6(_) => -0.17,
        }
    }
}
/// The wall behind a downpipe, darkened where its joints have leaked. The faces
/// carry the wall's own render, so only the dirt shows.
pub fn damp(set: Set, style: usize, f: &Front, module: &impl Fn(usize, usize) -> usize, pipe: f64) -> Vec<Face> {
    let mut out = Faces::default();
    if pipe < 0. {
        return out.0;
    }
    const PARTS: usize = 4;
    let side = 0.24f64.min(pipe - 0.01).min(f.width - pipe - 0.01);
    if side < 0.1 {
        return out.0;
    }
    let across = [(-side, 0.), (-0.075, 1.), (0.075, 1.), (side, 0.)];
    let wet = |i: usize| {
        let leak = pick(f.seed, i as f64, 83.);
        0.10 + 0.30 * leak * leak
    };
    let bay = ((pipe / f.bay) as usize).min(f.bays - 1);
    for row in 0..12 {
        if row == 0 && tables().shopfronts.contains(&module(bay, 0)) {
            continue;
        }
        let (base, h) = if row == 0 { (0., f.ground) } else { (f.ground + (row - 1) as f64 * f.storey, f.storey) };
        let finish = if row == 0 { set.ground().finish } else { set.walls() };
        let from = out.0.len();
        for part in 0..PARTS {
            let y = [part, part + 1].map(|k| base + h * k as f64 / PARTS as f64);
            if across.iter().any(|(x, _)| !super::on_wall(f.wall, pipe + x, y[1])) {
                break;
            }
            let i = row * PARTS + part;
            for k in across.windows(2) {
                let ((a, p), (c, q)) = (k[0], k[1]);
                let at = |x: f64, y: f64, w: f64| plaster(P::new(pipe + x, y, 0.004), finish, 0., 1. - w);
                out.quad(
                    [at(a, y[0], p * wet(i)), at(c, y[0], q * wet(i)), at(c, y[1], q * wet(i + 1)), at(a, y[1], p * wet(i + 1))],
                    PLASTER,
                    1.,
                );
            }
        }
        if out.0.len() == from {
            break;
        }
        // The same mouldings shade the stain as the wall round it.
        relief::tag(&mut out.0[from..], relief::list(set, style, module(bay, row), row, h));
    }
    out.0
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
    /// Windows of the cellar, where the wall stands high over the pavement.
    pub cellars: Vec<[f64; 4]>,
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
            cellars: Vec::new(),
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
    let mut faces = whole(set, f, module).0;
    // The courses of the ground floor lie in the shade and the run-off of the
    // openings they pass, so they carry the list of their bay.
    for q in &mut faces {
        let (lo, hi) = q.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let bay = ((lo + hi) * 0.5 / f.bay).floor().clamp(0., f.bays as f64 - 1.) as usize;
        if q.kind == PLASTER && hi - lo <= f.bay + 0.01 && q.points.iter().all(|p| p.y < f.ground) {
            let list = relief::list(set, set.style(), module(bay, 0), 0, f.ground);
            relief::tag(std::slice::from_mut(q), list);
        }
    }
    faces
}
fn whole(set: Set, f: &Front, module: &impl Fn(usize, usize) -> usize) -> Faces {
    let mut out = Faces::default();
    match set {
        Set::Borivojova78 => borivojova::front(f, module, &mut out),
        Set::Moravska43 => moravska::front(f, module, &mut out),
        Set::Belehradska83 => belehradska::front(f, module, &mut out),
        Set::Krizikova44 => krizikova::front(f, module, &mut out),
        Set::Zahrebska36(finish) => zahrebska::front(f, module, finish, &mut out),
        Set::Veletrzni41 => veletrzni::front(f, module, &mut out),
        Set::Nerudova7 => nerudova::front(f, module, &mut out),
        Set::Nerudova9 => nerudova_stone::front(f, module, &mut out),
        Set::Balbinova16(_) => balbinova::front(f, module, &mut out),
        Set::Krcska40(_) => krcska::front(f, module, &mut out),
        Set::Kupeckeho6(finish) => kupeckeho::front(f, module, finish, &mut out),
    }
    out
}
/// Rusticated courses over the ground floor, stopping at its openings.
/// `course` gives a course's height and how deep its joints are cut.
fn rustic(f: &Front, module: &impl Fn(usize, usize) -> usize, [from, to]: V, count: usize, out: &mut Faces, finish: Finish) {
    let step = (to - from) / count as f64;
    let (joint, depth, cut) = (0.034, 0.030, 0.018);
    for j in 0..f.bays {
        for i in 0..count {
            let (b, u) = (from + step * i as f64 + joint * 0.5, from + step * (i + 1) as f64 - joint * 0.5);
            // A portal's hood takes the wall above it too.
            let pads = |door| if door { [0.27, 0.12, 1.] } else { [0.0, 0.06, 0.0] };
            for [a, c] in ground::between(f, module, j, [b, u], pads) {
                let from = out.0.len();
                // The floor of the joint below, which little daylight reaches.
                let foot = if i == 0 { b } else { b - joint };
                out.moulding(&[[foot, 0.002], [b, 0.002], [b + cut, depth], [u - cut, depth], [u, 0.002]][usize::from(i == 0)..], a, c, false, PLASTER);
                for q in &mut out.0[from..] {
                    for p in &mut q.points {
                        *p = plaster(*p, finish, 0., 0.36 + 0.64 * (p.z / depth).clamp(0., 1.));
                    }
                }
            }
        }
    }
    margins(f, module, [from, to], depth + 0.010, out, finish);
}
/// A plain strip where the courses meet a shopfront, so that they end against an edge.
fn margins(f: &Front, module: &impl Fn(usize, usize) -> usize, [from, to]: V, depth: f64, out: &mut Faces, finish: Finish) {
    const WIDE: f64 = 0.17;
    let shop = |j: usize| tables().shopfronts.contains(&module(j, 0));
    for j in 0..f.bays {
        let (lo, hi) = (j as f64 * f.bay, (j + 1) as f64 * f.bay);
        let free = ground::between(f, module, j, [from, to], |_| [0.05, 0., 0.]);
        let mut strips = Vec::new();
        if j > 0 && shop(j - 1) && free.iter().any(|s| s[0] < lo + 0.001 && s[1] > lo + WIDE) {
            strips.push([lo, lo + WIDE]);
        }
        if j + 1 < f.bays && shop(j + 1) && free.iter().any(|s| s[1] > hi - 0.001 && s[0] < hi - WIDE) {
            strips.push([hi - WIDE, hi]);
        }
        for [a, c] in strips {
            let start = out.0.len();
            out.stone([a, from, c, to], depth, 0.006, PLASTER);
            for p in out.0[start..].iter_mut().flat_map(|q| &mut q.points) {
                *p = plaster(*p, finish, 0., 1.);
            }
        }
    }
}
#[test]
fn courses_end_against_a_strip_beside_a_shop() {
    let t = tables();
    let (bay, ground) = (t.f_bay[0], t.f_ground[0]);
    let wall = sample([bay * 3., ground + 8.], 0.);
    let f = Front::new(&wall, bay * 3., bay, 3, ground, t.f_storey[0], 37.);
    let blank = 23;
    let with = |shop: Option<usize>| {
        let module = |j: usize, _: usize| if Some(j) == shop { t.shopfronts[0] } else { blank };
        let mut out = Faces::default();
        margins(&f, &module, [0.56, ground - 0.3], 0.04, &mut out, Finish::Smooth);
        out.0
    };
    assert!(with(None).is_empty());
    let strips = with(Some(1));
    let x = |k: fn(f64, f64) -> f64, s: f64| strips.iter().flat_map(|q| &q.points).fold(s, |m, p| k(m, p.x));
    assert!((x(f64::min, f64::INFINITY) - (bay - 0.17)).abs() < 1e-6 && (x(f64::max, 0.) - (bay * 2. + 0.17)).abs() < 1e-6);
    // Never over the shop itself.
    assert!(strips.iter().all(|q| q.points.iter().all(|p| p.x <= bay + 1e-6 || p.x >= bay * 2. - 1e-6)));
}
/// A row of small square teeth.
fn dentils(out: &mut Faces, [a, b]: V, [low, high]: V, [back, front]: V, pitch: f64) {
    let n = ((b - a) / pitch).round().max(1.);
    for i in 0..n as usize {
        let x = a + (b - a) * (i as f64 + 0.5) / n;
        let half = (b - a) / n * 0.29;
        let from = out.0.len();
        out.block([x - half, low, x + half, high], back, front, STUCCO);
        // The ledge above sits on them.
        out.0.remove(from + 3);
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
/// A plain wall of the given width and height.
fn sample([w, h]: V, shade: f32) -> Wall {
    let corner = |x: f64, y: f64| InputVertex {
        vertex: Vertex {
            position: [x as f32, y as f32, 0.],
            normal: [0., 0., 1.],
            color: [shade; 3],
            uv: [0.; 2],
        },
        facade: [x as f32, y as f32, 0., 0.],
        sky: 1.,
    };
    Wall {
        id: 0,
        parents: Vec::new(),
        input: [[0., 0.], [w, 0.], [w, h], [0., 0.], [w, h], [0., h]].map(|p| corner(p[0], p[1])).to_vec(),
        links: Vec::new(),
        bounds: [[0.; 3]; 2],
        normal: [0., 0., 1.],
        shops: Vec::new(),
        plaques: Vec::new(),
        foot: Vec::new(),
    }
}
/// Writes a sample front of every set as JSON, for `assets/facade-blocks/draw.py`
/// to render without the game: `SOP_BLOCKS=out.json cargo test … -- --ignored`.
#[test]
#[ignore = "writes a picture source"]
fn draw_sets() {
    let Ok(path) = std::env::var("SOP_BLOCKS") else { return };
    let mut sets = Vec::new();
    let house: usize = std::env::var("SOP_HOUSE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for (i, (name, style, look, composition)) in [
        ("borivojova", 0, 0, 5),
        ("moravska", 0, 0, 7),
        ("belehradska", 0, 7, 5),
        ("plain", 0, 6, 5),
        ("artnouveau", 0, 5, 5),
        ("nerudova", 1, 1, 5),
        ("burgher", 1, 9, 5),
        ("balbinova", 2, 2, 3),
        ("interwar", 2, 13, 1),
        ("krcska", 2, 12, 5),
        ("panel", 3, 3, 5),
        ("insulated", 3, 10, 5),
        ("krizikova", 0, 7, 7),
    ]
    .into_iter()
    .enumerate()
    {
        let facade = style as f64 + ((512 * 5 + look) as f64 + (composition as f64 + 0.5) / 8.) / 32768.;
        let Some(set) = set_for(facade) else { continue };
        let t = tables();
        // The height the shaders work out from this façade number.
        let fit = ((facade.fract() * 1024.).floor() % 32.) * 0.45 / 31.;
        let (bay, ground, storey) = (if look == 13 { t.f_mod[13] } else { t.f_bay[style] }, t.f_ground[style], t.f_storey[style] * (0.8 + fit));
        let (bays, rows) = (6usize, 4usize);
        let (w, h) = (bay * bays as f64, ground + storey * rows as f64 + 0.35);
        let wall = sample([w, h], 0.5);
        // In the game the building's own number gives this.
        let seed = ((37 + 131 * i + 389 * house) % 997) as f64;
        let module = |j: usize, row: usize| super::super::module(facade, j, row, bays);
        let f = Front::new(&wall, w, bay, bays, ground, storey, seed);
        let mut faces = front(set, &f, &module);
        relief::tag(&mut faces, 0);
        faces.extend(fixtures(&f, &module, set.proud()));
        let aux = super::kit::wall(&wall, w, bay, bays, ground, storey, style, seed, &module).unwrap();
        faces.extend(damp(set, style, &f, &module, aux.pipe));
        faces.extend(aux.faces);
        let mut add = |list: Vec<Face>, x: f64, y: f64| {
            faces.extend(list.into_iter().map(|mut q| {
                q.points = q.points.iter().map(|p| p.shifted(x, y)).collect();
                q
            }));
        };
        for row in 0..=rows {
            for j in 0..bays {
                let layer = module(j, row);
                let x = j as f64 * bay;
                if row > 0 {
                    let y = ground + (row - 1) as f64 * storey;
                    if Cell::new(layer, row, bay, storey).is_none() {
                        let old = cell::shape(layer, bay, storey, bay.min(t.f_street_width[layer]), true, style, false).unwrap();
                        let old = old.tris.iter().map(|t| Face {
                            points: t.p.iter().map(|p| if t.kind == PLASTER { render(set, *p) } else { *p }).collect(),
                            layer: 0,
                            kind: t.kind,
                            ao: t.ao,
                            paint: None,
                            finish: None,
                        });
                        add(old.collect(), x, y);
                    }
                    for mut part in [cell(set, layer, row, bay, storey).unwrap_or_default(), window(set, layer, row, j, bay, storey, seed)] {
                        relief::tag(&mut part, relief::list(set, style, layer, row, storey));
                        add(part, x, y);
                    }
                } else if ground::takes(layer, ground) {
                    for mut part in [ground::faces(&set.ground(), layer, bay, ground).0, ground::window(&set.ground(), layer, j, bay, ground, seed)] {
                        relief::tag(&mut part, relief::list(set, style, layer, 0, ground));
                        add(part, x, 0.);
                    }
                } else {
                    let shade = relief::list(set, style, layer, 0, ground);
                    let mut leaves = if style == 3 { Vec::new() } else { door(layer, j, bay, ground, style, seed, 0.) };
                    relief::tag(&mut leaves, shade);
                    add(leaves, x, 0.);
                    let old = cell::shape(layer, bay, ground, bay.min(t.f_street_width[layer]), false, style, false).unwrap();
                    let old = old.tris.iter().filter_map(|t| Some((t, keep(set, t.kind, t.flight.is_some(), t.p, shade)?))).map(|(t, p)| Face {
                        points: p.to_vec(),
                        layer: 0,
                        kind: if t.flight.is_some() { STONE } else { t.kind },
                        ao: t.ao,
                        paint: None,
                        finish: None,
                    });
                    add(old.collect(), x, 0.);
                }
            }
        }
        let count: usize = faces.iter().map(|q| q.points.len() - 2).sum();
        println!("{name}: {count} triangles");
        let list: Vec<_> = faces
            .iter()
            .map(|q| {
                serde_json::json!([
                    q.kind,
                    q.ao,
                    q.paint,
                    q.points.iter().map(|p| [p.x, p.y, p.z, p.light, p.code.map_or(0., |c| c[0]), p.code.map_or(q.finish.unwrap_or(p.z), |c| c[1])]).collect::<Vec<_>>()
                ])
            })
            .collect();
        sets.push(serde_json::json!({"name": name, "width": w, "height": h, "ground": ground, "bay": bay, "facade": facade, "faces": list}));
    }
    std::fs::write(&path, serde_json::to_vec(&sets).unwrap()).unwrap();
    let boxes: Vec<u8> = relief::bank().values.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(format!("{path}.relief"), boxes).unwrap();
}
