//! Balbínova 16, Vinohrady: a functionalist front of the early 1930s. Broad
//! timber windows almost flush with the wall, faced between floors with small
//! ceramic tiles, thin sheet-metal sills and a flat slab for a cornice.
//! See docs/facade-blocks.md.
use super::*;

pub fn cell(c: &Cell, finish: Finish, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, finish);
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0., -0.085);
    // A narrow drip strip over the opening and the folded sill below it.
    out.moulding(&[[t + 0.01, 0.002], [t + 0.012, 0.022], [t + 0.03, 0.022], [t + 0.034, 0.002]], l - 0.02, r + 0.02, true, STUCCO);
    let from = out.0.len();
    out.quad(
        [P::new(l - 0.03, b - 0.012, 0.055), P::new(r + 0.03, b - 0.012, 0.055), P::new(r + 0.03, b + 0.012, -0.09), P::new(l - 0.03, b + 0.012, -0.09)],
        PAINT,
        1.,
    );
    out.quad(
        [P::new(l - 0.03, b - 0.047, 0.055), P::new(r + 0.03, b - 0.047, 0.055), P::new(r + 0.03, b - 0.012, 0.055), P::new(l - 0.03, b - 0.012, 0.055)],
        PAINT,
        0.9,
    );
    out.quad(
        [P::new(l - 0.03, b - 0.047, 0.), P::new(r + 0.03, b - 0.047, 0.), P::new(r + 0.03, b - 0.047, 0.055), P::new(l - 0.03, b - 0.047, 0.055)],
        PAINT,
        0.5,
    );
    out.painted(from, color(0x80827e));
    // The water runs off the two ends of the sill.
    c.under(out, finish, [l, r, b - 0.047, 0.55], 0.42, 0.9);
    for x in [l - 0.02, r + 0.02] {
        c.under(out, finish, [x - 0.07, x + 0.07, b - 0.047, 1.0], 0.95, 0.94);
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    ground::plinth(f, module, out, 0.46, 0.02, STUCCO);
    let w = f.width;
    // The cornice over the ground floor and a slab at the top.
    let y = f.ground - 0.03;
    out.moulding(&[[y - 0.10, 0.002], [y - 0.095, 0.07], [y - 0.01, 0.07], [y, 0.002]], 0., w, false, STUCCO);
    for [a, b, top] in f.tops.iter().copied() {
        out.moulding(
            &[[top - 0.20, 0.002], [top - 0.185, 0.36], [top - 0.045, 0.36], [top - 0.045, 0.385], [top - 0.012, 0.385], [top, 0.004]],
            a,
            b,
            false,
            STUCCO,
        );
    }
}
