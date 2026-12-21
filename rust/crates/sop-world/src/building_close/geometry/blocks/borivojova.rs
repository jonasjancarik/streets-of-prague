//! Bořivojova 78, Žižkov (čp. 742): a tenement of about 1885. Triangular
//! pediments on the first floor and segmental ones on the second, over broad
//! smooth surrounds; a ledge at every sill; ruled render between; quoins; a
//! bracketed cornice. See docs/facade-blocks.md.
use super::*;

const SURROUND: f64 = 0.235;
const BODY: f64 = 0.052;
/// The ledge under the windows, from its bottom up to the sill.
const LEDGE: [V; 6] = [
    [-0.135, 0.002],
    [-0.115, 0.03],
    [-0.085, 0.036],
    [-0.055, 0.075],
    [-0.018, 0.075],
    [0., 0.004],
];
pub fn cell(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, Finish::Ruled);
    // The sill breaks forward under the window, over a smooth apron.
    let foot = b - 0.012;
    let (x0, x1) = (l - SURROUND, r + SURROUND);
    if b > 0.42 {
        out.stone([x0 + 0.01, 0.07, x1 - 0.01, b - 0.15], 0.024, 0.012, STUCCO);
        c.under(out, Finish::Ruled, [x0, x1, 0.07, 0.9], 0.75, 0.96);
    }
    let sill: Vec<V> = LEDGE.iter().map(|[y, z]| [b + y, z + if *z > 0.01 { 0.034 } else { 0. }]).collect();
    out.moulding(&sill, x0 + 0.02, x1 - 0.02, true, STUCCO);
    out.quad(
        [P::new(l, foot, 0.03), P::new(r, foot, 0.03), P::new(r, b + 0.004, -0.2), P::new(l, b + 0.004, -0.2)],
        PAINT,
        0.9,
    );
    let sheet = out.0.len() - 1;
    out.painted(sheet, color(0x6f7474));
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0.028, -0.17);
    // A bead at the opening, a hollow, the broad flat, and a square edge.
    let head = c.h - t;
    let wide = SURROUND.min(l - 0.08);
    out.architrave(
        &[[0., 0.028], [0.022, 0.04], [0.04, 0.04], [0.05, BODY], [wide, BODY], [wide, 0.002]],
        c.o,
        foot,
        STUCCO,
    );
    // The little moulding set into the head of the surround.
    let y = t + 0.055;
    if head > 0.45 {
        out.moulding(
            &[[y, BODY], [y + 0.012, BODY + 0.014], [y + 0.034, BODY + 0.020], [y + 0.046, BODY + 0.032], [y + 0.062, BODY + 0.032], [y + 0.068, BODY]],
            l - 0.075,
            r + 0.075,
            true,
            STUCCO,
        );
    }
    let base = t + wide;
    let room = c.h - base - 0.16;
    let over = (x0 - 0.045, x1 + 0.045);
    match c.layer {
        49 if room > 0.34 => pediment(c, out, base, room, over, false),
        48 | 51 if room > 0.34 => pediment(c, out, base, room, over, true),
        _ => shelf(c, out, base, room, over),
    }
}
/// The corona and its dentils, which every hood here has.
fn corona(out: &mut Faces, y: f64, (x0, x1): (f64, f64), teeth: bool) -> f64 {
    out.moulding(&[[y - 0.004, BODY], [y + 0.01, 0.075], [y + 0.055, 0.075]], x0 + 0.045, x1 - 0.045, true, STUCCO);
    if teeth {
        let n = ((x1 - x0) / 0.125).round();
        let step = (x1 - x0 - 0.02) / n;
        for i in 0..n as usize {
            let x = x0 + 0.01 + step * (i as f64 + 0.5);
            out.block([x - 0.034, y + 0.012, x + 0.034, y + 0.058], 0.075, 0.112, STUCCO);
        }
    }
    out.moulding(
        &[[y + 0.055, 0.075], [y + 0.055, 0.135], [y + 0.066, 0.145], [y + 0.105, 0.145], [y + 0.118, 0.158], [y + 0.128, 0.158], [y + 0.128, 0.01]],
        x0 - 0.02,
        x1 + 0.02,
        true,
        STUCCO,
    );
    y + 0.128
}
fn pediment(c: &Cell, out: &mut Faces, base: f64, room: f64, over: (f64, f64), round: bool) {
    let y = corona(out, base, over, c.row < 3);
    let (x0, x1) = (over.0 - 0.02, over.1 + 0.02);
    let (mid, half) = ((x0 + x1) * 0.5, (x1 - x0) * 0.5);
    let rise = (room - 0.128 - 0.10).min(half * if round { 0.26 } else { 0.36 }).max(0.12);
    let line: Vec<V> = if round {
        let radius = (half * half + rise * rise) / (2. * rise);
        let turn = (half / radius).asin();
        (0..=10)
            .map(|i| {
                let a = -turn + 2. * turn * i as f64 / 10.;
                [mid + radius * a.sin(), y + rise - radius * (1. - a.cos())]
            })
            .collect()
    } else {
        vec![[x0, y], [mid, y + rise], [x1, y]]
    };
    let field: Vec<P> = line.iter().rev().map(|p| P::new(p[0], p[1], 0.03)).collect();
    out.push(field, STUCCO, 0.8);
    out.raking(
        &[[-0.03, 0.03], [-0.03, 0.09], [0., 0.135], [0.012, 0.148], [0.052, 0.148], [0.066, 0.166], [0.080, 0.166], [0.085, 0.]],
        &line,
        true,
        STUCCO,
    );
    if !round && c.row == 1 && rise > 0.24 {
        out.rosette([mid, y + rise * 0.42], &[[0.085, 0.03], [0.08, 0.055], [0.055, 0.058], [0.035, 0.048], [0.02, 0.07], [0., 0.078]], 10, 1., STUCCO);
    }
    c.under(out, Finish::Ruled, [over.0, over.1, base, 0.34], 0.35, 0.62);
}
fn shelf(c: &Cell, out: &mut Faces, base: f64, room: f64, over: (f64, f64)) {
    if room < 0.16 {
        return;
    }
    let y = corona(out, base, over, false);
    out.moulding(&[[y, 0.12], [y + 0.02, 0.1], [y + 0.045, 0.02]], over.0 - 0.02, over.1 + 0.02, true, STUCCO);
    c.under(out, Finish::Ruled, [over.0, over.1, base, 0.3], 0.35, 0.66);
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let w = f.width;
    let rows = f.rows();
    // The dentilled cornice between the ground floor and the first.
    let y = f.ground;
    out.moulding(
        &[[y - 0.27, 0.002], [y - 0.255, 0.03], [y - 0.225, 0.045], [y - 0.215, 0.06], [y - 0.14, 0.06]],
        0.,
        w,
        false,
        STUCCO,
    );
    dentils(out, [0., w], [y - 0.21, y - 0.145], [0.06, 0.095], 0.105);
    out.moulding(
        &[[y - 0.145, 0.06], [y - 0.14, 0.115], [y - 0.10, 0.135], [y - 0.09, 0.175], [y - 0.04, 0.175], [y - 0.01, 0.205], [y + 0.012, 0.205], [y + 0.03, 0.004]],
        0.,
        w,
        false,
        STUCCO,
    );
    // A ledge at the sills of each floor, across the whole front.
    for row in 1..=rows {
        let Some(c) = Cell::new(module(0, row), row, f.bay, f.storey) else { continue };
        let y = f.ground + (row - 1) as f64 * f.storey + c.o[1];
        let p: Vec<V> = LEDGE.iter().map(|q| [y + q[0], q[1]]).collect();
        out.moulding(&p, 0., w, false, STUCCO);
    }
    for t in &f.tops {
        cornice(out, *t, f.bay);
    }
    let top = f.tops.iter().map(|t| t[2]).fold(0., f64::max) - 0.95;
    if w > 7. && top > f.ground + 2. {
        for (x, left) in [(0., true), (w, false)] {
            let side = if left { 0.05 } else { w - 0.05 };
            if f.clear(side, top) && f.clear(side, f.ground + 0.1) {
                quoins(out, x, left, [f.ground + 0.05, top], STUCCO);
            }
        }
    }
    for j in 0..f.bays {
        let layer = module(j, 0);
        let t = tables();
        if t.shopfronts.contains(&layer) || !f.fits(layer, j) {
            continue;
        }
        let mw = f.bay.min(t.f_street_width[layer]);
        let x = |v: f64| j as f64 * f.bay + (f.bay - mw) * 0.5 + mw * v / 256.;
        for r in &t.openings[layer] {
            let y = |v: f64| (1. - v / 512.) * f.ground;
            let o = [x(r[0]), y(r[3]), x(r[2]), y(r[1])];
            let tall = o[3] - o[1];
            if r[4] == 0. && tall > f.ground * 0.49 {
                portal(f, out, o);
            } else if r[4] == 0. && tall > 1.15 {
                keyed(out, o);
            }
        }
    }
    let courses = ((f.ground - 0.92) / 0.40).round().max(2.) as usize;
    rustic(f, module, [0.60, f.ground - 0.30], courses, out, Finish::Smooth);
}
/// Architrave, frieze with brackets, and the corona under the gutter.
fn cornice(out: &mut Faces, [a, b, top]: [f64; 3], bay: f64) {
    let y = |d: f64| top - d;
    out.moulding(&[[y(0.86), 0.002], [y(0.84), 0.05], [y(0.79), 0.05], [y(0.77), 0.075], [y(0.73), 0.075], [y(0.72), 0.03], [y(0.34), 0.03]], a, b, false, STUCCO);
    out.moulding(
        &[
            [y(0.34), 0.03], [y(0.33), 0.10], [y(0.29), 0.12], [y(0.27), 0.38], [y(0.255), 0.40],
            [y(0.15), 0.40], [y(0.135), 0.42], [y(0.07), 0.47], [y(0.045), 0.48], [y(0.02), 0.48], [y(0.0), 0.004],
        ],
        a,
        b,
        false,
        STUCCO,
    );
    let n = ((b - a) / (bay / 4.)).round().max(1.);
    for i in 0..n as usize {
        let x = a + (b - a) * (i as f64 + 0.5) / n;
        out.console(x, 0.13, y(0.66), y(0.28), 0.33, STUCCO);
    }
}

/// The street door: a moulded frame on blocks, a plain frieze, and a hood on
/// two scroll brackets under the ground-floor cornice.
fn portal(f: &Front, out: &mut Faces, o: [f64; 4]) {
    let [l, b, r, t] = o;
    let (x0, x1) = (l - 0.255, r + 0.255);
    let foot = b + 0.34;
    for x in [x0 - 0.012, r + 0.074] {
        out.stone([x, 0.02, x + 0.193, foot], 0.115, 0.015, STUCCO);
    }
    out.architrave(
        &[[0.08, 0.03], [0.086, 0.06], [0.12, 0.066], [0.128, 0.082], [0.205, 0.082], [0.22, 0.10], [0.25, 0.10], [0.25, 0.002]],
        o,
        foot,
        STUCCO,
    );
    let base = t + 0.25;
    let room = f.ground - 0.34 - base;
    if room < 0.2 {
        return;
    }
    let y = base + (room - 0.135).clamp(0.02, 0.26);
    out.block([x0 + 0.02, base, x1 - 0.02, y], 0., 0.05, STUCCO);
    if y - base > 0.15 {
        for x in [x0 + 0.075, x1 - 0.075] {
            out.console(x, 0.12, base + 0.01, y, 0.17, STUCCO);
        }
    }
    out.moulding(
        &[[y, 0.06], [y + 0.02, 0.10], [y + 0.035, 0.21], [y + 0.09, 0.21], [y + 0.105, 0.235], [y + 0.125, 0.235], [y + 0.135, 0.01]],
        x0 - 0.05,
        x1 + 0.05,
        true,
        STUCCO,
    );
}
/// A ground-floor window: a flat lintel cut into wedge stones, the middle one
/// standing forward, and a sill on two small blocks.
fn keyed(out: &mut Faces, [l, b, r, t]: [f64; 4]) {
    let (w, mid) = (r - l, (l + r) * 0.5);
    let (low, high) = (t + 0.09, t + 0.40);
    let n = 5;
    for i in 0..n {
        let at = |k: f64, y: f64| {
            let spread = 1. + (y - low) * 0.55;
            mid + (k / n as f64 - 0.5) * (w + 0.18) * spread
        };
        let key = i == n / 2;
        let z = if key { 0.105 } else { 0.05 };
        let (y0, y1) = if key { (low - 0.05, high + 0.03) } else { (low, high) };
        let (a, c) = (i as f64 + 0.03, i as f64 + 0.97);
        let front = [[at(a, y0), y0], [at(c, y0), y0], [at(c, y1), y1], [at(a, y1), y1]];
        out.quad(front.map(|p| P::new(p[0], p[1], z)), STUCCO, 1.);
        for k in 0..4 {
            let (p, q) = (front[k], front[(k + 1) % 4]);
            out.quad(
                [P::new(p[0], p[1], 0.), P::new(q[0], q[1], 0.), P::new(q[0], q[1], z), P::new(p[0], p[1], z)],
                STUCCO,
                [0.7, 0.88, 1., 0.88][k],
            );
        }
    }
    for x in [l + 0.02, r - 0.16] {
        out.block([x, b - 0.25, x + 0.14, b - 0.085], 0., 0.075, STUCCO);
    }
}
