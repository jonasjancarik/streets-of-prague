//! Záhřebská 36, Vinohrady (čp. 626): a tenement stripped to bands. Ruled light
//! render, flat painted frames, a panel of coarse stone chippings under the
//! windows of each floor, thin ledges. See docs/facade-blocks.md.
use super::*;

pub fn cell(c: &Cell, finish: Finish, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, finish);
    let band = 0.165;
    out.reveal(&c.edge(), 0.026, -0.15);
    c.surround(&[[0., 0.026], [0.008, 0.032], [band - 0.008, 0.032], [band, 0.002]], b - 0.01, out);
    out.moulding(
        &[[b - 0.075, 0.002], [b - 0.065, 0.05], [b - 0.05, 0.065], [b - 0.012, 0.065], [b, 0.015]],
        l - band - 0.03,
        r + band + 0.03,
        true,
        STUCCO,
    );
    c.under(out, finish, [l - 0.1, r + 0.1, b - 0.07, 0.5], 0.7, 0.85);
    let room = c.h - t;
    if c.row == 1 && matches!(c.layer, 72 | 74) && room > 0.55 {
        // The hoods its neighbours kept.
        let (x0, x1) = (l - band - 0.05, r + band + 0.05);
        let y = t + band + 0.10;
        out.flat([x0 + 0.05, t + band, x1 - 0.05, y], 0.014, STUCCO, 0.92);
        out.moulding(
            &[[y, 0.014], [y + 0.012, 0.05], [y + 0.035, 0.06], [y + 0.04, 0.125], [y + 0.085, 0.135], [y + 0.10, 0.155], [y + 0.12, 0.155], [y + 0.13, 0.01]],
            x0,
            x1,
            true,
            STUCCO,
        );
        c.under(out, finish, [x0, x1, y, 0.24], 0.2, 0.7);
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, finish: Finish, out: &mut Faces) {
    let w = f.width;
    for row in 1..=f.rows() {
        let y = f.ground + (row - 1) as f64 * f.storey;
        let Some(c) = Cell::new(module(0, row), row, f.bay, f.storey) else { continue };
        if row <= 2 && finish == Finish::Ruled {
            // The chippings, between two smooth ledges.
            let (low, high) = (y + 0.05, y + c.o[1] - 0.13);
            if high - low > 0.2 {
                let q = [P::new(0., low, 0.016), P::new(w, low, 0.016), P::new(w, high, 0.016), P::new(0., high, 0.016)];
                out.quad(q.map(|p| plaster(p, Finish::Chipped, 0., 1.)), PLASTER, 1.);
                for at in [low, high] {
                    out.moulding(&[[at - 0.03, 0.002], [at - 0.02, 0.045], [at + 0.02, 0.045], [at + 0.03, 0.002]], 0., w, false, STUCCO);
                }
            }
        } else if row <= 2 {
            out.moulding(&[[y - 0.12, 0.002], [y - 0.105, 0.05], [y - 0.05, 0.06], [y - 0.02, 0.10], [y + 0.02, 0.10], [y + 0.035, 0.004]], 0., w, false, STUCCO);
        }
    }
    for [a, b, top] in f.tops.iter().copied() {
        let y = |d: f64| top - d;
        out.moulding(
            &[
                [y(0.44), 0.002], [y(0.43), 0.035], [y(0.39), 0.035], [y(0.38), 0.012], [y(0.25), 0.012], [y(0.235), 0.07],
                [y(0.20), 0.10], [y(0.15), 0.17], [y(0.14), 0.31], [y(0.06), 0.31], [y(0.04), 0.345], [y(0.01), 0.345], [y(0.), 0.004],
            ],
            a,
            b,
            false,
            STUCCO,
        );
    }
    ground::plinth(f, module, out, 0.52, 0.04, PLASTER);
    if finish == Finish::Ruled {
        let courses = ((f.ground - 0.80) / 0.46).round().max(2.) as usize;
        rustic(f, module, [0.56, f.ground - 0.16], courses, out, Finish::Smooth);
    }
}
