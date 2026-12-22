//! Kupeckého 6, Háje: a block of flats of the 1970s put together from concrete
//! panels a room wide. As built, with open joints between panels of washed
//! gravel; or insulated and painted since, as most are.
//! See docs/facade-blocks.md.
use super::*;

/// Half a joint between two panels.
const JOINT: f64 = 0.012;

pub fn cell(c: &Cell, finish: Finish, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    let cast = finish == Finish::Cast;
    if cast { panel(c, out) } else { c.wall(out, finish) }
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0., if cast { -0.10 } else { -0.17 });
    let from = out.0.len();
    let (y, z) = (b - 0.012, if cast { 0.045 } else { 0.05 });
    out.moulding(&[[y - 0.028, z - 0.006], [y - 0.028, z], [y, z + 0.002], [y + 0.014, -0.03]], l - 0.02, r + 0.02, true, PAINT);
    if !cast {
        // Caps at the two ends of the sill.
        for x in [l - 0.024, r + 0.012] {
            out.block([x, y - 0.032, x + 0.012, y + 0.018], 0., z + 0.006, PAINT);
        }
    }
    out.painted(from, color(if cast { 0x7b7f7d } else { 0xb9bbb8 }));
    c.under(out, finish, [l, r, y - 0.03, 0.4], 0.35, 0.94);
    for x in [l - 0.01, r + 0.01] {
        c.under(out, finish, [x - 0.05, x + 0.05, y - 0.03, 1.1], 0.95, 0.93);
    }
}
/// The wall of one panel round its window, a little smaller than the bay, and the
/// mastic in the joint behind its edges.
fn panel(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    let xs = [JOINT, l, r, c.bay - JOINT];
    let ys = [JOINT, b, t, c.h - JOINT];
    let wall = |p: P| plaster(p, Finish::Cast, 0., 1.);
    for i in 0..3 {
        for j in 0..3 {
            if (i, j) != (1, 1) {
                let q = [[xs[i], ys[j]], [xs[i + 1], ys[j]], [xs[i + 1], ys[j + 1]], [xs[i], ys[j + 1]]];
                out.quad(q.map(|p| wall(P::new(p[0], p[1], 0.))), PLASTER, 1.);
            }
        }
    }
    let (w, h, d) = (c.bay, c.h, -0.017);
    let [x0, x1] = [JOINT, w - JOINT];
    let [y0, y1] = [JOINT, h - JOINT];
    let mastic = |p: P| plaster(P::new(p.x, p.y, d), Finish::Smooth, 0., 0.42);
    for [a, e, u, v] in [[0., 0., w, y0], [0., y1, w, h], [0., y0, x0, y1], [x1, y0, w, y1]] {
        out.quad([[a, e], [u, e], [u, v], [a, v]].map(|p| mastic(P::new(p[0], p[1], d))), PLASTER, 1.);
    }
    let edge = |x: f64, y: f64, z: f64| plaster(P::new(x, y, z), Finish::Smooth, 0., 0.66);
    for q in [
        [edge(x0, y0, d), edge(x0, y0, 0.), edge(x0, y1, 0.), edge(x0, y1, d)],
        [edge(x1, y0, 0.), edge(x1, y0, d), edge(x1, y1, d), edge(x1, y1, 0.)],
        [edge(x0, y0, d), edge(x1, y0, d), edge(x1, y0, 0.), edge(x0, y0, 0.)],
        [edge(x0, y1, 0.), edge(x1, y1, 0.), edge(x1, y1, d), edge(x0, y1, d)],
    ] {
        out.quad(q, PLASTER, 1.);
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, finish: Finish, out: &mut Faces) {
    let from = out.0.len();
    let cast = finish == Finish::Cast;
    ground::plinth(f, module, out, if cast { 0.46 } else { 0.58 }, 0.012, PLASTER);
    // Insulated blocks stand on a band of resin-bound grit.
    let (coat, light) = if cast { (Finish::Rough, 0.80) } else { (Finish::Chipped, 0.62) };
    for p in out.0[from..].iter_mut().flat_map(|q| &mut q.points) {
        *p = plaster(*p, coat, 0., light);
    }
    for [a, b, top] in f.tops.iter().copied() {
        out.flashing(top - 0.03, 0.035, a, b);
    }
}
