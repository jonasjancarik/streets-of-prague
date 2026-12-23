//! The ground floor where there is no shop: its windows with their joinery and
//! grilles, cellar vents, the plinth and the wall between. Street doors keep
//! their own cells, with the steps the physics knows about.
use super::joinery::{Sash, Window};
use super::*;

/// How a house dresses its ground floor.
pub struct Ground {
    pub finish: Finish,
    pub sash: Sash,
    /// Depth of the window behind the face of the wall.
    pub plane: f64,
    /// Outward and forward steps of the frame round a window; empty for none.
    pub frame: &'static [V],
    /// A stone sill, or a folded sheet.
    pub stone: bool,
    /// Share of windows that keep their grille.
    pub barred: f64,
    /// The grille is a lattice of flat bars.
    pub lattice: bool,
}
pub fn holes(layer: usize, bay: f64, h: f64) -> Vec<[f64; 4]> {
    let t = tables();
    let mw = bay.min(t.f_street_width[layer]);
    let x = |v: f64| (bay - mw) * 0.5 + mw * v / 256.;
    let y = |v: f64| (1. - v / 512.) * h;
    t.openings[layer]
        .iter()
        .map(|r| [x(r[0]), y(r[3]), x(r[2]), y(r[1])])
        .collect()
}
/// A street door, by its foot and head as shares of the storey: tall, and standing
/// on the ground or a few steps up. A tall window starts higher.
pub fn is_door(foot: f64, head: f64) -> bool {
    head - foot > 0.49 && foot < 0.22
}
/// Cells the blocks can stand in for: windows, vents and blank wall.
pub fn takes(layer: usize, h: f64) -> bool {
    let t = tables();
    !t.shopfronts.contains(&layer)
        && !t.gates.contains(&layer)
        && t.openings[layer].iter().all(|r| {
            let (b, t) = (1. - r[3] / 512., 1. - r[1] / 512.);
            r[4] == 0. && !is_door(b, t) && b * h > 0.12
        })
        // Without an opening it must be a wall, not a drawn passage or steps.
        && (!t.openings[layer].is_empty() || [23, 35, 47, 118, 129].contains(&layer))
}
/// The biggest opening of a cell.
pub fn largest(layer: usize, bay: f64, h: f64) -> Option<[f64; 4]> {
    let area = |o: &[f64; 4]| (o[2] - o[0]) * (o[3] - o[1]);
    holes(layer, bay, h).into_iter().max_by(|a, b| area(a).total_cmp(&area(b)))
}
pub fn faces(g: &Ground, layer: usize, bay: f64, h: f64) -> Faces {
    let mut out = Faces::default();
    let holes = holes(layer, bay, h);
    let mut xs = vec![0., bay];
    let mut ys = vec![0., h];
    for o in &holes {
        xs.extend([o[0], o[2]]);
        ys.extend([o[1], o[3]]);
    }
    xs.sort_by(f64::total_cmp);
    ys.sort_by(f64::total_cmp);
    for y in ys.windows(2) {
        let mut start = 0.;
        for x in xs.windows(2) {
            let mid = [(x[0] + x[1]) * 0.5, (y[0] + y[1]) * 0.5];
            let open = holes.iter().any(|o| mid[0] > o[0] && mid[0] < o[2] && mid[1] > o[1] && mid[1] < o[3]);
            if open || x[1] == bay {
                let end = if open { x[0] } else { bay };
                if end - start > 1e-6 && y[1] - y[0] > 1e-6 {
                    out.quad(
                        [P::new(start, y[0], 0.), P::new(end, y[0], 0.), P::new(end, y[1], 0.), P::new(start, y[1], 0.)]
                            .map(|p| plaster(p, g.finish, 0., 1.)),
                        PLASTER,
                        1.,
                    );
                }
                start = x[1];
            }
        }
    }
    for o in holes {
        if o[3] - o[1] > 0.75 {
            opening(g, &mut out, o);
        } else {
            vent(&mut out, o);
        }
    }
    out
}
fn opening(g: &Ground, out: &mut Faces, o: [f64; 4]) {
    let [l, b, r, t] = o;
    let front = g.frame.first().map_or(0., |p| p[1]);
    if g.frame.is_empty() {
        // Rusticated blocks begin a little in front of the wall and end at the opening:
        // the reveal laps over that seam, a hair inside them.
        let (e, z) = (0.0005, 0.006);
        out.reveal(&[[l + e, b], [r - e, b], [r - e, t - e], [l + e, t - e]], z, g.plane);
    } else {
        out.reveal(&[[l, b], [r, b], [r, t], [l, t]], front, g.plane);
    }
    let edge = g.frame.last().map_or(0., |p| p[0]);
    if g.stone {
        if !g.frame.is_empty() {
            out.architrave(g.frame, o, b - 0.01, STUCCO);
        }
        out.moulding(
            &[[b - 0.105, 0.002], [b - 0.09, 0.05], [b - 0.07, 0.07], [b - 0.055, 0.115], [b - 0.012, 0.115], [b, 0.02]],
            l - edge - 0.03,
            r + edge + 0.03,
            true,
            STUCCO,
        );
    } else {
        let from = out.0.len();
        out.moulding(&[[b - 0.035, 0.002], [b - 0.034, 0.05], [b - 0.004, 0.052], [b + 0.004, 0.002]], l - 0.03, r + 0.03, true, PAINT);
        out.sheet(from, color(0x7c7f7c));
    }
}
/// A cellar opening: a dark recess behind a cast grille.
fn vent(out: &mut Faces, o: [f64; 4]) {
    let [l, b, r, t] = o;
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0.05, -0.14);
    out.flat(o, -0.14, IRON, 0.35);
    let n = ((r - l) / 0.055).round().max(3.) as usize;
    for i in 1..n {
        let x = l + (r - l) * i as f64 / n as f64;
        out.bar([x, b, -0.02], [x, t, -0.02], 0.006, IRON);
    }
    for k in [0.28, 0.72] {
        let y = b + (t - b) * k;
        out.bar([l, y, -0.012], [r, y, -0.012], 0.007, IRON);
    }
}
/// What stands in the openings: joinery that differs by household, and a grille.
pub fn window(g: &Ground, layer: usize, j: usize, bay: f64, h: f64, seed: f64) -> Vec<Face> {
    let mut out = Faces::default();
    for o in holes(layer, bay, h) {
        if o[3] - o[1] > 0.75 {
            let sash = if matches!(g.sash, Sash::Wide(..)) { Sash::wide(layer) } else { g.sash.fit(o[2] - o[0]) };
            Window::pick(sash, seed, j, 0).shut().build(&mut out, o, g.plane);
            if pick(seed, j as f64, 66.) < g.barred {
                if g.lattice {
                    lattice(&mut out, o);
                } else {
                    grille(&mut out, o, pick(seed, 6., 66.) < 0.6);
                }
            }
        }
    }
    out.0
}
/// An opening of the cellar: a barred window where there is height for one, or else a vent.
pub fn cellar(g: Option<Ground>, o: [f64; 4], j: usize, seed: f64) -> Vec<Face> {
    let mut out = Faces::default();
    let plane = g.as_ref().map_or(-0.15, |g| g.plane.min(-0.12));
    if o[3] - o[1] < 0.75 {
        vent(&mut out, o);
    } else {
        out.reveal(&[[o[0], o[1]], [o[2], o[1]], [o[2], o[3]], [o[0], o[3]]], 0., plane);
        let from = out.0.len();
        out.moulding(&[[o[1] - 0.035, 0.002], [o[1] - 0.034, 0.05], [o[1] - 0.004, 0.052], [o[1] + 0.004, 0.002]], o[0] - 0.03, o[2] + 0.03, true, PAINT);
        out.sheet(from, color(0x7c7f7c));
        Window::pick(Sash::Casement.fit(o[2] - o[0]), seed, j, 0).shut().build(&mut out, o, plane);
        if pick(seed, 5., 71.) < 0.8 {
            grille(&mut out, o, false);
        }
    }
    out.0
}
/// Slanting bars crossing in lozenges, painted white.
fn lattice(out: &mut Faces, [l, b, r, t]: [f64; 4]) {
    let from = out.0.len();
    let z = -0.03;
    let (w, h) = (r - l, t - b);
    let step = w / (w / 0.17).round().max(3.);
    let grade = 2.1;
    let n = ((w + h / grade) / step).floor() as i32;
    for i in 0..=n {
        // Both directions leave the foot of the window, or its sides, at equal steps.
        let x = i as f64 * step;
        let (x0, y0) = if x <= w { (x, 0.) } else { (w, (x - w) * grade) };
        let run = x0.min((h - y0) / grade);
        if run < 0.02 {
            continue;
        }
        let (x1, y1) = (x0 - run, y0 + run * grade);
        out.bar([l + x0, b + y0, z], [l + x1, b + y1, z], 0.0065, PAINT);
        out.bar([r - x0, b + y0, z + 0.012], [r - x1, b + y1, z + 0.012], 0.0065, PAINT);
    }
    for x in [l + 0.012, r - 0.012] {
        out.bar([x, b, z], [x, t, z], 0.010, PAINT);
    }
    for y in [b + 0.012, t - 0.012] {
        out.bar([l, y, z], [r, y, z], 0.010, PAINT);
    }
    out.painted(from, color(0xd9d6cb));
}
/// Upright bars tied by two rails, in some houses with rings between the rails.
fn grille(out: &mut Faces, [l, b, r, t]: [f64; 4], rings: bool) {
    let z = -0.035;
    let n = ((r - l) / 0.135).round().max(3.) as usize;
    let at = |i: usize| l + (r - l) * i as f64 / n as f64;
    let middle = (b + t) * 0.5;
    let rails = if rings {
        vec![b + 0.10, middle - 0.075, middle + 0.075, t - 0.10]
    } else {
        vec![b + 0.14, middle, t - 0.14]
    };
    for i in 1..n {
        out.bar([at(i), b + 0.03, z], [at(i), t - 0.03, z], 0.0075, IRON);
    }
    for y in rails {
        out.bar([l, y, z + 0.014], [r, y, z + 0.014], 0.009, IRON);
    }
    if rings {
        let radius = ((r - l) / n as f64 * 0.5 - 0.008).min(0.068);
        for i in 0..n {
            let x = (at(i) + at(i + 1)) * 0.5;
            let p = |k: usize| {
                let a = k as f64 * std::f64::consts::TAU / 8.;
                [x + radius * a.cos(), middle + radius * a.sin(), z + 0.004]
            };
            for k in 0..8 {
                out.bar(p(k), p(k + 1), 0.005, IRON);
            }
        }
    }
}
/// The opening of a square-headed street door in bay `j`, in wall metres.
pub fn doorway(f: &Front, module: &impl Fn(usize, usize) -> usize, j: usize) -> Option<[f64; 4]> {
    let layer = module(j, 0);
    let t = tables();
    if t.shopfronts.contains(&layer) || t.openings[layer].first()?[4] > 0. || !f.fits(layer, j) {
        return None;
    }
    let x = j as f64 * f.bay;
    let [l, b, r, t] = *holes(layer, f.bay, f.ground).first()?;
    is_door(b / f.ground, t / f.ground).then_some([x + l, b, x + r, t])
}
/// The parts of a stretch of wall not taken by openings, their margins added.
pub fn between(f: &Front, module: &impl Fn(usize, usize) -> usize, j: usize, [b, t]: V, pads: impl Fn(bool) -> [f64; 3]) -> Vec<V> {
    let layer = module(j, 0);
    if tables().shopfronts.contains(&layer) || !f.fits(layer, j) {
        return Vec::new();
    }
    let x = j as f64 * f.bay;
    let mut spans = vec![[x, x + f.bay]];
    for o in holes(layer, f.bay, f.ground) {
        let door = is_door(o[1] / f.ground, o[3] / f.ground);
        let [side, below, above] = pads(door);
        // A street door reaches down to the pavement (slope.rs), below where its layer has it.
        let below = if door { 12. } else { below };
        if o[1] - below >= t || o[3] + above <= b {
            continue;
        }
        spans = spans
            .into_iter()
            .flat_map(|[a, c]| [[a, c.min(x + o[0] - side)], [a.max(x + o[2] + side), c]])
            .filter(|[a, c]| c - a > 0.02)
            .collect();
    }
    spans
}
/// The base of the wall, a finger deeper than the rest.
pub fn plinth(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces, top: f64, depth: f64, kind: i32) {
    for j in 0..f.bays {
        for [a, c] in between(f, module, j, [0., top], |door| if door { [0.10, 0., 0.] } else { [0.03, 0.03, 0.03] }) {
            // Vents stand in the plinth: it runs on below and above them.
            let from = out.0.len();
            out.moulding(&[[0., depth], [top - 0.02, depth], [top, depth - 0.02], [top + 0.012, 0.002]], a, c, false, kind);
            if kind == PLASTER {
                for q in &mut out.0[from..] {
                    for p in &mut q.points {
                        *p = plaster(*p, Finish::Smooth, 0., 0.94);
                    }
                }
            }
        }
        // Down the slope it goes on as far as the pavement, round the cellar's windows and
        // unbroken under the vents.
        for [a, c] in between(f, module, j, [-12., 0.], |door| if door { [0.10, 12., 0.] } else { [0.; 3] }) {
            let from = out.0.len();
            let slope = slope::Slope { doors: BTreeMap::new(), level: Default::default(), cuts: Vec::new(), cellars: f.cellars.iter().map(|o| (0, *o)).collect() };
            for r in slope.base([a, c], -12.) {
                out.flat(r, depth, kind, 1.);
            }
            // Its ends run back to the wall, or a corner of the house would stand open.
            let end = |x: f64| [P::new(x, -12., 0.), P::new(x, -12., depth), P::new(x, 0., depth), P::new(x, 0., 0.)];
            out.quad(end(a), kind, 0.9);
            let [p, q, r, s] = end(c);
            out.quad([s, r, q, p], kind, 0.9);
            for o in f.cellars.iter().filter(|o| o[0] >= a && o[2] <= c) {
                out.reveal(&[[o[0], o[1]], [o[2], o[1]], [o[2], o[3]], [o[0], o[3]]], depth, 0.);
            }
            if kind == PLASTER {
                for q in &mut out.0[from..] {
                    for p in &mut q.points {
                        *p = plaster(*p, Finish::Smooth, 0., 0.94);
                    }
                }
            }
        }
    }
}
