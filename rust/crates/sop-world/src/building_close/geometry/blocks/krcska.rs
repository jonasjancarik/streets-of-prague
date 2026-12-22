//! U Krčské vodárny 40, Krč: flats of the 1950s. Scraped render without any
//! ornament, a narrow trowelled border round the windows, folded sills, round
//! vents of the larders, a dark plinth and a boxed eave.
//! See docs/facade-blocks.md.
use super::*;

pub fn cell(c: &Cell, finish: Finish, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, finish);
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0.007, -0.12);
    // The scraped render stops at a border smoothed with the trowel.
    c.surround(&[[0., 0.007], [0.066, 0.007], [0.074, 0.001]], b, out);
    let from = out.0.len();
    let y = b - 0.02;
    out.moulding(&[[y - 0.034, 0.012], [y - 0.034, 0.062], [y, 0.064], [y + 0.02, 0.]], l - 0.035, r + 0.035, true, PAINT);
    out.sheet(from, color(0x7f8380));
    c.under(out, finish, [l, r, y - 0.034, 0.5], 0.4, 0.92);
    for x in [l - 0.02, r + 0.02] {
        c.under(out, finish, [x - 0.06, x + 0.06, y - 0.034, 0.9], 0.9, 0.93);
    }
    // The larder's vent, at the height of its shelf.
    let x = r + 0.36;
    if x < c.bay - 0.12 && b + 0.5 < t {
        out.rosette([x, b + 0.42], &[[0.068, 0.003], [0.064, 0.012], [0.05, 0.014], [0.046, 0.005]], 12, 1., STUCCO);
        out.rosette([x, b + 0.42], &[[0.046, 0.005], [0., 0.005]], 12, 1., IRON);
        for i in 0..3 {
            let v = b + 0.396 + i as f64 * 0.02;
            out.block([x - 0.038, v, x + 0.038, v + 0.009], 0.005, 0.010, STUCCO);
        }
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let from = out.0.len();
    ground::plinth(f, module, out, 0.62, 0.028, STUCCO);
    // Plinths of these estates are painted a dark red, brown or grey.
    let paint = color([0x74453a, 0x5d4a40, 0x63625e][(pick(f.seed, 5., 91.) * 3.) as usize % 3]);
    out.0[from..].iter_mut().for_each(|f| f.paint = Some(paint));
    for [a, b, top] in f.tops.iter().copied() {
        // A smooth band, then the boards of the eave with their fascia.
        out.moulding(
            &[
                [top - 0.34, 0.002], [top - 0.33, 0.016], [top - 0.185, 0.016], [top - 0.18, 0.30], [top - 0.172, 0.31],
                [top - 0.04, 0.31], [top - 0.03, 0.33], [top - 0.008, 0.33], [top, 0.004],
            ],
            a,
            b,
            false,
            STUCCO,
        );
    }
}
