//! Moravská 43 and 45, Vinohrady (čp. 1481 and its neighbour): a pair of rental
//! houses of about 1902. Banded first floor, ledges at each sill, balusters
//! under the windows, hoods on brackets over stucco leaves, and on the odd bay
//! a balcony with a stone balustrade on scroll brackets.
//! See docs/facade-blocks.md.
use super::*;

const LEDGE: [V; 7] = [
    [-0.15, 0.002],
    [-0.135, 0.035],
    [-0.105, 0.045],
    [-0.085, 0.10],
    [-0.035, 0.10],
    [-0.02, 0.12],
    [0., 0.004],
];
pub fn cell(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, Finish::Smooth);
    let foot = b - 0.012;
    let edge = 0.175f64.min(l - 0.1);
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0.02, -0.165);
    out.architrave(
        &[[0., 0.02], [0.012, 0.034], [0.055, 0.034], [0.064, 0.05], [0.125, 0.05], [0.14, 0.074], [edge, 0.074], [edge, 0.002]],
        c.o,
        foot,
        STUCCO,
    );
    out.quad(
        [P::new(l, foot, 0.04), P::new(r, foot, 0.04), P::new(r, b + 0.004, -0.19), P::new(l, b + 0.004, -0.19)],
        STUCCO,
        0.9,
    );
    let (x0, x1) = (l - edge - 0.06, r + edge + 0.06);
    // Under the window: a balustrade standing in a shallow niche on the first
    // floor and wherever the wall drawing has one, a framed panel elsewhere.
    if b > 0.62 {
        let (low, high) = (0.10, b - 0.17);
        if c.row == 2 || c.layer == 48 {
            balusters(c, out, [x0, low, x1, high]);
        } else {
            frame(out, [l - 0.03, low + 0.04, r + 0.03, high - 0.03], 0.05, 0.026);
            for x in [x0 + 0.01, x1 - 0.17] {
                out.stone([x, low, x + 0.16, high], 0.045, 0.012, STUCCO);
            }
        }
    }
    if c.row == 1 {
        bands(c, out, x0 - 0.03, x1 + 0.03);
    }
    let base = t + edge;
    let room = c.h - base - 0.16;
    if room < 0.30 {
        return;
    }
    if c.row <= 3 {
        hood(c, out, base, room.min(0.62), [x0, x1]);
    } else {
        // The top floors have a keystone and a thin ledge.
        let m = (l + r) * 0.5;
        out.block([m - 0.10, t - 0.02, m + 0.10, base + 0.10], 0., 0.11, STUCCO);
        out.moulding(&[[base + 0.10, 0.002], [base + 0.115, 0.07], [base + 0.15, 0.09], [base + 0.175, 0.09], [base + 0.19, 0.01]], x0, x1, true, STUCCO);
        c.under(out, Finish::Smooth, [x0, x1, base + 0.10, 0.2], 0.3, 0.7);
    }
}
fn hood(c: &Cell, out: &mut Faces, base: f64, room: f64, [x0, x1]: V) {
    let mid = (x0 + x1) * 0.5;
    let raised = matches!(c.layer, 49 | 48) && c.h - base > 1.0;
    let y = base + room - 0.17;
    for x in [x0 + 0.055, x1 - 0.055] {
        out.console(x, 0.115, base - 0.12, y + 0.005, 0.19, STUCCO);
    }
    out.flat([x0 + 0.13, base, x1 - 0.13, y], 0.012, STUCCO, 0.9);
    leaves(out, [mid, (base + y) * 0.5], ((y - base) / 0.30).min(1.15), (x1 - x0) * 0.5 - 0.20);
    out.moulding(
        &[[y, 0.10], [y + 0.012, 0.13], [y + 0.03, 0.15], [y + 0.034, 0.225], [y + 0.085, 0.235], [y + 0.105, 0.265], [y + 0.128, 0.265], [y + 0.14, 0.01]],
        x0 - 0.06,
        x1 + 0.06,
        true,
        STUCCO,
    );
    c.under(out, Finish::Smooth, [x0, x1, y, 0.32], 0.3, 0.6);
    if raised {
        // A low curved gable with a shell, as over the bay windows of no. 43.
        let top = y + 0.14;
        let (half, rise) = (0.46, (c.h - top - 0.17).min(0.26));
        if rise < 0.12 {
            return;
        }
        let line: Vec<V> = (0..=8)
            .map(|i| {
                let u = i as f64 / 4. - 1.;
                [mid + half * u, top + rise * (1. - u * u) - 0.03]
            })
            .collect();
        out.push(line.iter().rev().map(|p| P::new(p[0], p[1], 0.03)).collect(), STUCCO, 0.85);
        out.raking(&[[-0.01, 0.03], [0., 0.11], [0.03, 0.13], [0.05, 0.15], [0.06, 0.15], [0.065, 0.]], &line, false, STUCCO);
        for i in 0..5 {
            let a = std::f64::consts::PI * (0.14 + 0.18 * i as f64);
            out.rosette([mid + 0.13 * a.cos(), top + 0.03 + rise * 0.42 * a.sin()], &[[0.055, 0.03], [0.04, 0.06], [0., 0.068]], 7, 1., STUCCO);
        }
    }
}
/// A leaf scroll running out from a central bud to both sides.
fn leaves(out: &mut Faces, [x, y]: V, size: f64, half: f64) {
    let dome = |r: f64, z: f64| [[r, 0.012], [r * 0.7, z], [0., z * 1.08]];
    out.rosette([x, y], &dome(0.075 * size, 0.06), 9, 1.2, STUCCO);
    let n = ((half - 0.09) / 0.115).floor().clamp(2., 7.) as usize;
    for s in [-1., 1.] {
        for i in 0..n {
            let k = (i as f64 + 0.8) / n as f64;
            let u = x + s * (0.03 + k * (half - 0.05));
            let up = if i % 2 == 0 { 1. } else { -1. };
            let fall = 1. - 0.45 * k;
            out.rosette([u, y + up * 0.045 * size * fall], &dome(0.062 * size * fall, 0.045), 7, 0.75, STUCCO);
            out.rosette([u + s * 0.045, y - up * 0.05 * size * fall], &dome(0.034 * size * fall, 0.034), 6, 1., STUCCO);
        }
    }
}
/// A flat raised rim round a sunk field.
fn frame(out: &mut Faces, [l, b, r, t]: [f64; 4], width: f64, z: f64) {
    if t - b < width * 2.6 {
        return;
    }
    for q in [[l, b, r, b + width], [l, t - width, r, t], [l, b + width, l + width, t - width], [r - width, b + width, r, t - width]] {
        out.block(q, 0.002, z, STUCCO);
    }
}
fn balusters(c: &Cell, out: &mut Faces, [x0, low, x1, high]: [f64; 4]) {
    let h = high - low;
    out.flat([x0 + 0.16, low + 0.05, x1 - 0.16, high], 0.006, STUCCO, 0.5);
    for x in [x0, x1 - 0.17] {
        out.stone([x, low, x + 0.17, high], 0.095, 0.012, STUCCO);
    }
    out.block([x0 + 0.17, low, x1 - 0.17, low + 0.055], 0., 0.09, STUCCO);
    let _ = c;
    let (a, d) = (x0 + 0.17, x1 - 0.17);
    let n = ((d - a) / 0.165).floor().max(1.) as usize;
    for i in 0..n {
        let x = a + (d - a) * (i as f64 + 0.5) / n as f64;
        out.turned(x, 0.048, &baluster(low + 0.055, h - 0.055), 8, true, STUCCO);
    }
}
fn baluster(y: f64, h: f64) -> [V; 9] {
    [[0., 0.040], [0.08, 0.040], [0.10, 0.024], [0.22, 0.046], [0.36, 0.050], [0.62, 0.024], [0.84, 0.021], [0.90, 0.038], [1., 0.040]]
        .map(|[k, r]| [y + h * k, r])
}
/// Raised courses beside a first-floor window, as deep as a finger.
fn bands(c: &Cell, out: &mut Faces, x0: f64, x1: f64) {
    let from = 0.06;
    let to = c.h - 0.20;
    let n = ((to - from) / 0.36).round().max(1.);
    let step = (to - from) / n;
    for i in 0..n as usize {
        let (y, u) = (from + step * i as f64 + 0.012, from + step * (i + 1) as f64 - 0.012);
        for [a, d] in [[0., x0], [x1, c.bay]] {
            if d - a < 0.06 {
                continue;
            }
            let start = out.0.len();
            out.moulding(&[[y, 0.002], [y + 0.014, 0.026], [u - 0.014, 0.026], [u, 0.002]], a, d, false, PLASTER);
            for q in &mut out.0[start..] {
                for p in &mut q.points {
                    *p = plaster(*p, Finish::Smooth, 0., 1.);
                }
            }
        }
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let w = f.width;
    let rows = f.rows();
    let y = f.ground;
    // The heavy cornice between the ground floor and the first.
    out.moulding(
        &[[y - 0.34, 0.002], [y - 0.325, 0.04], [y - 0.27, 0.05], [y - 0.255, 0.02], [y - 0.13, 0.02], [y - 0.115, 0.06], [y - 0.085, 0.09], [y - 0.075, 0.19], [y - 0.02, 0.20], [y + 0.005, 0.235], [y + 0.03, 0.235], [y + 0.05, 0.004]],
        0.,
        w,
        false,
        STUCCO,
    );
    for row in 1..=rows {
        let Some(c) = Cell::new(module(0, row), row, f.bay, f.storey) else { continue };
        let y = f.ground + (row - 1) as f64 * f.storey + c.o[1];
        let p: Vec<V> = LEDGE.iter().map(|q| [y + q[0], q[1]]).collect();
        out.moulding(&p, 0., w, false, STUCCO);
        if row == 2 {
            let y = f.ground + f.storey;
            out.moulding(&[[y - 0.10, 0.002], [y - 0.09, 0.04], [y - 0.03, 0.05], [y, 0.10], [y + 0.04, 0.10], [y + 0.06, 0.004]], 0., w, false, STUCCO);
        }
    }
    for t in &f.tops {
        cornice(out, *t);
    }
    let courses = ((f.ground - 0.98) / 0.42).round().max(2.) as usize;
    ground::plinth(f, module, out, 0.52, 0.055, STUCCO);
    rustic(f, module, [0.56, f.ground - 0.36], courses, out, Finish::Smooth);
}
/// Dentils under a deep corona with a leaf frieze's worth of plain wall below.
fn cornice(out: &mut Faces, [a, b, top]: [f64; 3]) {
    let y = |d: f64| top - d;
    out.moulding(&[[y(0.80), 0.002], [y(0.785), 0.045], [y(0.73), 0.06], [y(0.715), 0.02], [y(0.36), 0.02], [y(0.34), 0.08], [y(0.31), 0.10]], a, b, false, STUCCO);
    let n = ((b - a) / 0.21).round().max(1.);
    for i in 0..n as usize {
        let x = a + (b - a) * (i as f64 + 0.5) / n;
        out.block([x - 0.055, y(0.305), x + 0.055, y(0.20)], 0.10, 0.19, STUCCO);
    }
    out.moulding(
        &[[y(0.31), 0.10], [y(0.20), 0.10], [y(0.195), 0.40], [y(0.11), 0.41], [y(0.09), 0.44], [y(0.05), 0.48], [y(0.02), 0.48], [y(0.), 0.004]],
        a,
        b,
        false,
        STUCCO,
    );
}
