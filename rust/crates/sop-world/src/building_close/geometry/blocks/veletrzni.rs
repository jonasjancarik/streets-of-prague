//! Veletržní 41, Letná (čp. 304): an Art Nouveau rental house of about 1908.
//! Smooth render; pale flat frames whose sides hang below the sill; board hoods
//! over a row of teeth on the first floor and a bent gable with a cartouche on
//! the second; stepped tongues under the sills; a carved panel over the door.
//! See docs/facade-blocks.md.
use super::*;

const SIDE: f64 = 0.20;

pub fn cell(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, Finish::Smooth);
    out.reveal(&c.edge(), 0.03, -0.15);
    let side = SIDE.min(l - 0.08);
    let low = (b - 0.42).max(0.09);
    // One flat frame, its sides carried down beside the apron.
    out.architrave(&[[0., 0.03], [0.012, 0.036], [side - 0.01, 0.036], [side, 0.002]], c.o, low, STUCCO);
    let (x0, x1) = (l - side, r + side);
    if c.layer == 62 {
        balconet(out, [x0 - 0.02, (b - 0.36).max(0.08), x1 + 0.02]);
    } else if b - low > 0.25 {
        tongue(out, [(l + r) * 0.5, b - 0.10], (r - l) * 0.5, b - 0.10 - low);
    }
    out.moulding(
        &[[b - 0.085, 0.002], [b - 0.07, 0.05], [b - 0.055, 0.105], [b - 0.022, 0.115], [b - 0.008, 0.10], [b, 0.02]],
        x0 - 0.05,
        x1 + 0.05,
        true,
        STUCCO,
    );
    c.under(out, Finish::Smooth, [x0, x1, low, 0.4], 0.45, 0.94);
    let base = t + side;
    let room = c.h - base - 0.05;
    match c.row {
        1 if room > 0.30 => {
            teeth(out, [x0 + 0.03, x1 - 0.03], [base + 0.01, base + 0.17]);
            board(c, out, base + 0.18, [x0 - 0.05, x1 + 0.05]);
        }
        2 if room > 0.45 => bent(c, out, base, [x0, x1], room),
        _ if room > 0.16 => {
            for x in [x0 + 0.05, x1 - 0.17] {
                out.block([x, base - 0.01, x + 0.12, base + 0.06], 0.03, 0.075, STUCCO);
            }
            board(c, out, base + 0.055, [x0 - 0.05, x1 + 0.05]);
        }
        _ => {}
    }
}
fn board(c: &Cell, out: &mut Faces, y: f64, [x0, x1]: V) {
    out.moulding(
        &[[y, 0.002], [y, 0.085], [y + 0.02, 0.095], [y + 0.03, 0.145], [y + 0.07, 0.15], [y + 0.085, 0.13], [y + 0.095, 0.01]],
        x0,
        x1,
        true,
        STUCCO,
    );
    c.under(out, Finish::Smooth, [x0, x1, y, 0.25], 0.2, 0.74);
}
/// Upright teeth of render side by side.
fn teeth(out: &mut Faces, [a, d]: V, [low, high]: V) {
    let n = ((d - a) / 0.105).round().max(1.);
    for i in 0..n as usize {
        let x = a + (d - a) * i as f64 / n;
        out.stone([x + 0.010, low, x + (d - a) / n - 0.010, high], 0.034, 0.008, STUCCO);
    }
}
/// The panel under a sill: a slab that steps in twice towards its foot.
fn tongue(out: &mut Faces, [x, top]: V, half: f64, h: f64) {
    for (k, w, d) in [(0., 0.94, 0.030), (0.38, 0.72, 0.030), (0.72, 0.5, 0.030)] {
        let next = if k == 0. { 0.38 } else if k == 0.38 { 0.72 } else { 0.94 };
        out.block([x - half * w, top - h * next, x + half * w, top - h * k], 0.002, d, STUCCO);
    }
    for i in -1..=1 {
        let c = x + i as f64 * half * 0.30;
        out.block([c - 0.028, top - h * 0.62, c + 0.028, top - h * 0.18], 0.03, 0.044, STUCCO);
    }
}
/// The hood of the second floor: level ends and a bent gable round a cartouche.
fn bent(c: &Cell, out: &mut Faces, base: f64, [x0, x1]: V, room: f64) {
    let mid = (x0 + x1) * 0.5;
    let rise = (room - 0.20).min(0.34);
    let y = base + 0.05;
    let half = (x1 - x0) * 0.5;
    let line = [
        [x0 - 0.06, y],
        [mid - half * 0.52, y],
        [mid - half * 0.26, y + rise],
        [mid + half * 0.26, y + rise],
        [mid + half * 0.52, y],
        [x1 + 0.06, y],
    ];
    let field = [
        [mid - half * 0.52, y], [mid + half * 0.52, y], [mid + half * 0.26, y + rise], [mid - half * 0.26, y + rise],
    ];
    out.quad(field.map(|p| P::new(p[0], p[1], 0.026)), STUCCO, 0.8);
    out.flat([x0, base - 0.005, x1, y], 0.030, STUCCO, 0.9);
    out.raking(
        &[[0., 0.026], [0., 0.085], [0.015, 0.10], [0.028, 0.14], [0.07, 0.15], [0.082, 0.13], [0.092, 0.01]],
        &line,
        true,
        STUCCO,
    );
    // An oval shield with leaves about it.
    let at = [mid, y + rise * 0.42];
    out.rosette(at, &[[0.115, 0.026], [0.10, 0.06], [0.078, 0.066], [0.066, 0.045], [0., 0.06]], 12, 1.18, STUCCO);
    for s in [-1., 1.] {
        for (u, v, q) in [(0.15, -0.07, 0.055), (0.155, 0.03, 0.045), (0.215, -0.09, 0.045), (0.26, -0.105, 0.032)] {
            out.rosette([at[0] + s * u, at[1] + v], &[[q, 0.026], [q * 0.7, 0.055], [0., 0.062]], 7, 1., STUCCO);
        }
        out.rosette([at[0] + s * 0.055, at[1] + 0.135], &[[0.038, 0.026], [0.026, 0.055], [0., 0.06]], 7, 1., STUCCO);
    }
    c.under(out, Finish::Smooth, [x0, x1, y, 0.12], 0.15, 0.8);
}
/// A shallow balcony of bellied iron bars before a low sill.
fn balconet(out: &mut Faces, [x0, y, x1]: [f64; 3]) {
    let reach = 0.36;
    out.moulding(
        &[[y - 0.12, 0.03], [y - 0.105, reach * 0.8], [y - 0.06, reach * 0.9], [y - 0.045, reach + 0.03], [y - 0.008, reach + 0.03], [y, reach], [y, 0.]],
        x0,
        x1,
        false,
        STUCCO,
    );
    for x in [x0 + 0.13, x1 - 0.13] {
        out.console(x, 0.12, y - 0.44, y - 0.11, reach * 0.72, STUCCO);
    }
    let high = y + 0.94;
    // Each upright bows out at the foot.
    let bow = |k: f64| reach - 0.035 + 0.085 * (std::f64::consts::PI * k).sin() * (1. - k);
    let n = ((x1 - x0) / 0.115).round() as usize;
    for i in 0..=n {
        let x = x0 + 0.02 + (x1 - x0 - 0.04) * i as f64 / n as f64;
        for s in 0..5 {
            let (k, q) = (s as f64 / 5., (s + 1) as f64 / 5.);
            out.bar([x, y + 0.94 * k, bow(k)], [x, y + 0.94 * q, bow(q)], 0.0075, IRON);
        }
    }
    for (h, z) in [(high, bow(1.)), (y + 0.05, bow(0.05)), (y + 0.72, bow(0.76))] {
        let half = if h == high { 0.016 } else { 0.009 };
        out.bar([x0 + 0.02, h, z], [x1 - 0.02, h, z], half, IRON);
        for x in [x0 + 0.02, x1 - 0.02] {
            out.bar([x, h, 0.], [x, h, z], half, IRON);
        }
    }
    // Rings between the upper rails.
    for i in 0..n {
        let x = x0 + 0.02 + (x1 - x0 - 0.04) * (i as f64 + 0.5) / n as f64;
        let p = |k: usize| {
            let a = k as f64 * std::f64::consts::TAU / 6.;
            [x + 0.045 * a.cos(), y + 0.83 + 0.075 * a.sin(), bow(0.9) + 0.004]
        };
        for k in 0..6 {
            out.bar(p(k), p(k + 1), 0.005, IRON);
        }
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let w = f.width;
    let y = f.ground;
    out.moulding(
        &[[y - 0.10, 0.002], [y - 0.09, 0.05], [y - 0.055, 0.06], [y - 0.045, 0.13], [y - 0.005, 0.14], [y + 0.02, 0.12], [y + 0.035, 0.004]],
        0.,
        w,
        false,
        STUCCO,
    );
    let rows = f.rows();
    if rows >= 3 {
        // A ledge that sets off the top floor.
        let y = f.ground + (rows - 1) as f64 * f.storey - 0.02;
        out.moulding(&[[y - 0.07, 0.002], [y - 0.055, 0.06], [y - 0.02, 0.075], [y - 0.01, 0.12], [y + 0.03, 0.125], [y + 0.045, 0.004]], 0., w, false, STUCCO);
    }
    for [a, b, top] in f.tops.iter().copied() {
        let y = |d: f64| top - d;
        teeth(out, [a + 0.05, b - 0.05], [y(0.52), y(0.34)]);
        out.moulding(
            &[[y(0.30), 0.002], [y(0.29), 0.05], [y(0.25), 0.06], [y(0.20), 0.14], [y(0.17), 0.30], [y(0.165), 0.40], [y(0.06), 0.41], [y(0.04), 0.44], [y(0.01), 0.44], [y(0.), 0.004]],
            a,
            b,
            false,
            STUCCO,
        );
    }
    for j in 0..f.bays {
        let Some(o) = ground::doorway(f, module, j) else { continue };
        portal(f, out, o);
    }
    ground::plinth(f, module, out, 0.52, 0.045, PLASTER);
    // Courses, closed at the top by a line of upright teeth.
    let high = f.ground - 0.62;
    let courses = ((high - 0.56) / 0.44).round().max(2.) as usize;
    rustic(f, module, [0.56, high], courses, out, Finish::Smooth);
    for j in 0..f.bays {
        for [a, d] in ground::between(f, module, j, [high + 0.02, high + 0.22], |door| if door { [0.27, 0., 1.] } else { [0.03, 0., 0.] }) {
            teeth(out, [a, d], [high + 0.02, high + 0.22]);
        }
    }
}
/// Plain jambs with knotted heads and, between them, a panel of curling stems.
fn portal(f: &Front, out: &mut Faces, [l, b, r, t]: [f64; 4]) {
    let (x0, x1) = (l - 0.25, r + 0.25);
    let top = f.ground - 0.12;
    if top - t < 0.3 {
        return;
    }
    for (a, d) in [(x0, l - 0.05), (r + 0.05, x1)] {
        out.stone([a, 0.02, d, b + 0.30], 0.115, 0.012, STUCCO);
        out.block([a + 0.01, b + 0.30, d - 0.01, t + 0.05], 0., 0.085, STUCCO);
        // The knot: rounded lumps stacked under the ledge.
        let m = (a + d) * 0.5;
        for (y, q, z) in [(t + 0.10, 0.075, 0.13), (t + 0.20, 0.095, 0.17), (t + 0.31, 0.080, 0.15)] {
            if y + q < top {
                out.rosette([m, y], &[[q * 1.05, 0.02], [q, z * 0.7], [q * 0.55, z], [0., z * 1.03]], 9, 0.85, STUCCO);
            }
        }
    }
    let (low, high) = (t + 0.07, (t + 0.52).min(top));
    out.flat([l - 0.05, low, r + 0.05, high], 0.028, STUCCO, 0.72);
    out.block([l - 0.05, low - 0.045, r + 0.05, low], 0., 0.07, STUCCO);
    let (mid, y, half, tall) = ((l + r) * 0.5, (low + high) * 0.5, (r - l) * 0.5, (high - low) * 0.5);
    for s in [-1., 1.] {
        // Two stems a side that curl back on themselves.
        for (from, turn, size) in [(0.06, 1., 0.42), (0.10, -1., 0.36)] {
            let p = |k: f64| {
                let a = k * 4.4;
                let radius = tall * size * (1.25 - k);
                let c = [mid + s * (half * (from + 0.42)), y + turn * tall * 0.25];
                [c[0] - s * radius * 1.7 * a.cos(), c[1] + turn * radius * a.sin(), 0.040]
            };
            for i in 0..9 {
                out.bar(p(i as f64 / 9.), p((i + 1) as f64 / 9.), 0.013, STUCCO);
            }
            let end = p(1.);
            out.rosette([end[0], end[1]], &[[0.035, 0.028], [0.022, 0.058], [0., 0.062]], 7, 1., STUCCO);
        }
    }
    out.rosette([mid, y], &[[0.075, 0.028], [0.055, 0.07], [0., 0.082]], 9, 1.25, STUCCO);
    let y = high;
    out.moulding(
        &[[y, 0.03], [y + 0.01, 0.10], [y + 0.03, 0.13], [y + 0.035, 0.20], [y + 0.075, 0.21], [y + 0.09, 0.19], [y + 0.10, 0.01]],
        x0 - 0.05,
        x1 + 0.05,
        true,
        STUCCO,
    );
}
