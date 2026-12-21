//! Nerudova 9, Malá Strana: a burgher house with a smooth wall and windows held
//! in frames of flat grey stone, the sill part of the frame. The deep wooden
//! eaves are the only cornice. See docs/facade-blocks.md.
use super::*;

const FRAME: f64 = 0.17;
const STONE: [f64; 3] = [0.40, 0.37, 0.33];

pub fn cell(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, Finish::Smooth);
    let from = out.0.len();
    let (x0, y0, x1, y1) = (l - FRAME, b - FRAME * 0.9, r + FRAME, t + FRAME);
    let z = 0.028;
    // Four long stones, their joints left open.
    for [a, d, u, v] in [
        [x0, y0, x1, b],
        [x0, t, x1, y1],
        [x0, b + 0.004, l, t - 0.004],
        [r, b + 0.004, x1, t - 0.004],
    ] {
        out.stone([a, d, u, v], z, 0.008, PAINT);
    }
    let shade = [0.8, 0.85, 0.55, 0.85];
    for (i, (a, d)) in [([l, b], [r, b]), ([r, b], [r, t]), ([r, t], [l, t]), ([l, t], [l, b])].into_iter().enumerate() {
        out.quad(
            [P::new(a[0], a[1], z), P::new(d[0], d[1], z), P::new(d[0], d[1], -0.09), P::new(a[0], a[1], -0.09)],
            PAINT,
            shade[i],
        );
    }
    out.painted(from, STONE);
    match c.layer {
        // The hood some of its neighbours have.
        109 if c.h - y1 > 0.3 => {
            let y = y1 + 0.05;
            out.moulding(
                &[[y, 0.002], [y + 0.01, 0.05], [y + 0.04, 0.065], [y + 0.05, 0.12], [y + 0.09, 0.13], [y + 0.115, 0.15], [y + 0.125, 0.01]],
                x0 - 0.03,
                x1 + 0.03,
                true,
                STUCCO,
            );
            c.under(out, Finish::Smooth, [x0, x1, y, 0.1], 0.1, 0.8);
        }
        // A painted margin round the stone.
        112 => {
            for q in [[x0 - 0.1, y1, x1 + 0.1, y1 + 0.1], [x0 - 0.1, y0 - 0.1, x1 + 0.1, y0], [x0 - 0.1, y0, x0, y1], [x1, y0, x1 + 0.1, y1]] {
                let p = [P::new(q[0], q[1], 0.006), P::new(q[2], q[1], 0.006), P::new(q[2], q[3], 0.006), P::new(q[0], q[3], 0.006)];
                out.quad(p.map(|p| plaster(p, Finish::Smooth, 0., 0.7)), PLASTER, 1.);
            }
        }
        _ => {}
    }
    c.under(out, Finish::Smooth, [x0, x1, y0, 0.7], 0.6, 0.94);
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let y = f.ground;
    out.moulding(&[[y - 0.06, 0.002], [y - 0.045, 0.04], [y - 0.01, 0.055], [y + 0.02, 0.05], [y + 0.03, 0.004]], 0., f.width, false, STUCCO);
    for [a, b, top] in f.tops.iter().copied() {
        // A boarded soffit under the tiles, on a small cove.
        out.moulding(&[[top - 0.30, 0.002], [top - 0.29, 0.03], [top - 0.22, 0.05], [top - 0.15, 0.10], [top - 0.12, 0.16]], a, b, false, STUCCO);
        let from = out.0.len();
        out.moulding(&[[top - 0.12, 0.16], [top - 0.10, 0.50], [top - 0.015, 0.50], [top, 0.004]], a, b, false, PAINT);
        let n = ((b - a) / 0.85).round().max(1.);
        for i in 0..=n as usize {
            let x = (a + (b - a) * i as f64 / n).clamp(a + 0.05, b - 0.05);
            out.block([x - 0.045, top - 0.19, x + 0.045, top - 0.105], 0.05, 0.46, PAINT);
        }
        out.painted(from, color(0x4a3527));
    }
    ground::plinth(f, module, out, 0.50, 0.03, PLASTER);
}
