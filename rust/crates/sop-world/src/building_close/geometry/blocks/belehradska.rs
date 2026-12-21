//! Bělehradská, the house beside no. 83, Vinohrady: grey render of about 1912.
//! Windows cut plainly into the wall over dark two-step sills, fluted strips
//! between them on the first floor, a band of square lozenge panels over it and
//! one such panel under each window above. See docs/facade-blocks.md.
use super::*;

pub fn cell(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, Finish::Rough);
    // A narrow rounded lip is all the frame there is.
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0.018, -0.15);
    out.architrave(&[[0., 0.018], [0.02, 0.026], [0.05, 0.026], [0.07, 0.002]], c.o, b - 0.01, STUCCO);
    let (x0, x1) = (l - 0.13, r + 0.13);
    out.moulding(
        &[[b - 0.15, 0.002], [b - 0.135, 0.045], [b - 0.10, 0.045], [b - 0.09, 0.075], [b - 0.055, 0.13], [b - 0.012, 0.13], [b + 0.004, 0.015]],
        x0,
        x1,
        true,
        STUCCO,
    );
    c.under(out, Finish::Rough, [x0, x1, b - 0.14, 0.55], 0.7, 0.72);
    if c.row == 1 {
        for (a, d) in [(0.10, l - 0.17), (r + 0.17, c.bay - 0.10)] {
            flutes(out, a, d, 0.10, c.h - 0.56);
        }
    } else if b > 0.7 {
        let mid = (l + r) * 0.5;
        let y = (b - 0.15) * 0.5 + 0.02;
        lozenge(out, [mid, y], (b * 0.5 - 0.13).min(0.20));
        if c.row == 2 {
            for s in [-1., 1.] {
                lozenge(out, [mid + s * 0.46, y], (b * 0.5 - 0.13).min(0.20));
            }
        }
    }
    let top = c.h - t;
    if c.row > 1 && top > 0.4 {
        // Two ruled lines over the head.
        for y in [t + 0.16, t + 0.21] {
            out.moulding(&[[y, 0.002], [y + 0.008, 0.014], [y + 0.020, 0.014], [y + 0.028, 0.002]], x0, x1, true, STUCCO);
        }
    }
}
/// Upright hollows side by side, their ends cut square.
fn flutes(out: &mut Faces, a: f64, d: f64, low: f64, high: f64) {
    let n = ((d - a) / 0.105).floor();
    if n < 2. {
        return;
    }
    let n = n.min(6.);
    let mid = (a + d) * 0.5;
    let a = mid - n * 0.105 * 0.5;
    for i in 0..n as usize {
        let x = a + 0.105 * i as f64;
        out.block([x + 0.012, low, x + 0.062, high], 0., 0.026, STUCCO);
        out.flat([x + 0.064, low, x + 0.115, high], 0.004, STUCCO, 0.72);
    }
}
/// A square panel: rim, stepped lozenge and a gilded button.
fn lozenge(out: &mut Faces, [x, y]: V, half: f64) {
    if half < 0.09 {
        return;
    }
    let e = half * 0.16;
    for q in [
        [x - half, y - half, x + half, y - half + e],
        [x - half, y + half - e, x + half, y + half],
        [x - half, y - half + e, x - half + e, y + half - e],
        [x + half - e, y - half + e, x + half, y + half - e],
    ] {
        out.block(q, 0.002, 0.035, STUCCO);
    }
    out.flat([x - half + e, y - half + e, x + half - e, y + half - e], 0.005, STUCCO, 0.62);
    let mut ring = |r: f64, s: f64, z: f64, d: f64, ao: f64| {
        for k in 0..4 {
            let at = |k: usize, r: f64, z: f64| {
                let [u, v] = [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]][k % 4];
                P::new(x + u * r, y + v * r, z)
            };
            out.quad([at(k, r, z), at(k + 1, r, z), at(k + 1, s, d), at(k, s, d)], STUCCO, ao);
        }
    };
    let r = half - e;
    ring(r, r * 0.86, 0.005, 0.028, 0.9);
    ring(r * 0.86, r * 0.70, 0.028, 0.008, 0.66);
    ring(r * 0.62, r * 0.50, 0.008, 0.026, 0.9);
    ring(r * 0.50, r * 0.38, 0.026, 0.010, 0.66);
    let from = out.0.len();
    out.rosette([x, y], &[[r * 0.24, 0.008], [r * 0.18, 0.03], [0., 0.036]], 8, 1., PAINT);
    out.painted(from, color(0x9a7a3c));
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let w = f.width;
    let y = f.ground;
    // Three thin ledges, each further out, over the ground floor.
    out.moulding(
        &[
            [y - 0.22, 0.002], [y - 0.21, 0.04], [y - 0.17, 0.045], [y - 0.165, 0.025], [y - 0.14, 0.025],
            [y - 0.13, 0.075], [y - 0.09, 0.08], [y - 0.085, 0.055], [y - 0.06, 0.055], [y - 0.05, 0.125],
            [y - 0.01, 0.135], [y + 0.02, 0.004],
        ],
        0.,
        w,
        false,
        STUCCO,
    );
    if f.rows() >= 2 {
        // The lozenge band closes the first floor.
        let (low, high) = (y + f.storey - 0.50, y + f.storey - 0.08);
        for (b, t) in [(low - 0.05, low), (high, high + 0.05)] {
            out.block([0., b, w, t], 0., 0.045, STUCCO);
        }
        let n = (w / 0.47).round().max(1.);
        for i in 0..n as usize {
            lozenge(out, [w * (i as f64 + 0.5) / n, (low + high) * 0.5], 0.195);
        }
    }
    for [a, b, top] in f.tops.iter().copied() {
        let y = |d: f64| top - d;
        out.moulding(
            &[
                [y(0.62), 0.002], [y(0.61), 0.035], [y(0.57), 0.035], [y(0.56), 0.012], [y(0.36), 0.012], [y(0.34), 0.06],
                [y(0.26), 0.10], [y(0.20), 0.18], [y(0.16), 0.30], [y(0.155), 0.40], [y(0.05), 0.40], [y(0.035), 0.43], [y(0.01), 0.43], [y(0.), 0.004],
            ],
            a,
            b,
            false,
            STUCCO,
        );
    }
    ground::plinth(f, module, out, 0.52, 0.035, PLASTER);
}
