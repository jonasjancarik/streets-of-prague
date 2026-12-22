//! Nerudova 7, Malá Strana (čp. 255): a burgher house with a front of about
//! 1730. Smooth frames with ears, a dark field with a stucco cartouche under
//! each hood, one hood arched over, dark cut-corner panels below the sills,
//! rusticated strips at the edges and a coved cornice. See docs/facade-blocks.md.
use super::*;

const BAND: f64 = 0.155;
const DARK: f64 = 0.46;

pub fn cell(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, Finish::Smooth);
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0.022, -0.11);
    let foot = b - 0.01;
    out.architrave(
        &[[0., 0.022], [0.014, 0.034], [BAND - 0.02, 0.034], [BAND, 0.05], [BAND + 0.018, 0.05], [BAND + 0.018, 0.002]],
        c.o,
        foot,
        STUCCO,
    );
    // The frame steps out at its upper corners.
    let edge = BAND + 0.018;
    for x in [l - edge - 0.055, r + edge] {
        out.block([x, t - 0.19, x + 0.055, t + edge], 0., 0.05, STUCCO);
    }
    sill(c, out);
    let base = t + edge;
    let room = c.h - base - 0.10;
    if c.row == 1 && room > 0.46 {
        hood(c, out, base, room.min(0.72), matches!(c.layer, 13 | 110));
    } else if room > 0.26 {
        let mid = (l + r) * 0.5;
        wings(c, out, [mid, base + 0.13], (r - l) * 0.5 + 0.02);
        cartouche(out, [mid, base + 0.15], 0.82);
    }
}
fn sill(c: &Cell, out: &mut Faces) {
    let [l, b, r, _] = c.o;
    let (x0, x1) = (l - BAND - 0.05, r + BAND + 0.05);
    out.moulding(
        &[[b - 0.085, 0.002], [b - 0.07, 0.04], [b - 0.045, 0.05], [b - 0.03, 0.10], [b - 0.004, 0.10], [b, 0.02]],
        x0,
        x1,
        true,
        STUCCO,
    );
    let (top, low) = (b - 0.13, (b - 0.42).max(0.10));
    if top - low < 0.14 {
        return;
    }
    let (a, d, cut) = (l - 0.02, r + 0.02, 0.055);
    let shape = [
        [a + cut, low], [d - cut, low], [d, low + cut], [d, top - cut],
        [d - cut, top], [a + cut, top], [a, top - cut], [a, low + cut],
    ];
    field(c, out, &shape);
    for x in [x0 + 0.075, x1 - 0.075] {
        out.console(x, 0.10, top - 0.10, top + 0.05, 0.075, STUCCO);
    }
}
/// A sunk field in darker render inside a raised rim.
fn field(c: &Cell, out: &mut Faces, shape: &[V]) {
    let n = shape.len();
    let mid = shape.iter().fold([0., 0.], |m, p| [m[0] + p[0] / n as f64, m[1] + p[1] / n as f64]);
    let grow = |p: V, d: f64| [p[0] + d * (p[0] - mid[0]).signum(), p[1] + d * (p[1] - mid[1]).signum()];
    out.push(
        shape.iter().map(|p| plaster(P::new(p[0], p[1], 0.008), Finish::Smooth, 0., DARK)).collect(),
        PLASTER,
        1.,
    );
    let _ = c;
    for i in 0..n {
        let (p, q) = (shape[i], shape[(i + 1) % n]);
        let (u, v) = (grow(p, 0.024), grow(q, 0.024));
        for (a, b, z, d) in [(p, q, 0.008, 0.03), (grow(p, 0.012), grow(q, 0.012), 0.03, 0.002)] {
            let (e, g) = if z < d { (grow(p, 0.012), grow(q, 0.012)) } else { (u, v) };
            out.quad(
                [P::new(a[0], a[1], z), P::new(e[0], e[1], d), P::new(g[0], g[1], d), P::new(b[0], b[1], z)],
                STUCCO,
                0.9,
            );
        }
    }
}
/// The hood over a first-floor window, straight or arched over its middle.
fn hood(c: &Cell, out: &mut Faces, base: f64, room: f64, arched: bool) {
    let [l, _, r, _] = c.o;
    let mid = (l + r) * 0.5;
    let (x0, x1) = (l - BAND - 0.10, r + BAND + 0.10);
    let rise = if arched { 0.19 } else { 0. };
    let y = base + room - 0.16 - rise;
    let shape = [[l + 0.02, base + 0.03], [r - 0.02, base + 0.03], [r + 0.13, y - 0.05], [l - 0.13, y - 0.05]];
    out.quad(
        shape.map(|p| plaster(P::new(p[0], p[1], 0.008), Finish::Smooth, 0., DARK)),
        PLASTER,
        1.,
    );
    let half = 0.40;
    let mut line = vec![[x0, y]];
    if arched {
        // An eyebrow curve, level where it leaves the straight ends.
        let brow = |i: usize| {
            let u = i as f64 / 5. - 1.;
            [mid + half * u, y + rise * (0.5 + 0.5 * (std::f64::consts::PI * u).cos())]
        };
        line.extend((0..=10).map(brow));
        // The tympanum under the arch.
        let mut lunette: Vec<P> = (2..=8)
            .rev()
            .map(|i| {
                let [x, y] = brow(i);
                P::new(x, y, 0.016)
            })
            .collect();
        lunette.push(P::new(mid - half, y - 0.05, 0.016));
        lunette.push(P::new(mid + half, y - 0.05, 0.016));
        out.push(lunette, STUCCO, 0.8);
    }
    line.push([x1, y]);
    out.raking(
        &[[-0.05, 0.002], [-0.04, 0.045], [-0.01, 0.055], [0.02, 0.10], [0.035, 0.155], [0.085, 0.165], [0.10, 0.19], [0.122, 0.19], [0.14, 0.02]],
        &line,
        true,
        STUCCO,
    );
    cartouche(out, [mid, (base + y) * 0.5 + if arched { 0.05 } else { 0. }], if arched { 1.15 } else { 1. });
    c.under(out, Finish::Smooth, [x0, x1, y - 0.05, 0.3], 0.3, 0.62);
}
/// Dark wings behind the cartouche over an upper window.
fn wings(c: &Cell, out: &mut Faces, [x, y]: V, half: f64) {
    let _ = c;
    for s in [-1., 1.] {
        let at = |u: f64, v: f64| plaster(P::new(x + s * u * half, y + v, 0.008), Finish::Smooth, 0., DARK);
        let mut p = vec![at(0.08, -0.09), at(0.94, -0.09), at(1.0, -0.03), at(0.72, 0.06), at(0.4, 0.13), at(0.08, 0.17)];
        if s < 0. {
            p.reverse();
        }
        out.push(p, PLASTER, 1.);
    }
}
/// A shell between scrolls, with leaves trailing to both sides.
fn cartouche(out: &mut Faces, [x, y]: V, size: f64) {
    let dome = |r: f64, z: f64| [[r, 0.008], [r * 0.82, z * 0.8], [r * 0.4, z], [0., z * 1.02]];
    out.rosette([x, y], &dome(0.095 * size, 0.075), 10, 1.15, STUCCO);
    out.rosette([x, y + 0.115 * size], &dome(0.05 * size, 0.06), 8, 0.9, STUCCO);
    for s in [-1., 1.] {
        for (u, v, r, z, q) in [
            (0.115, 0.055, 0.055, 0.055, 1.),
            (0.125, -0.055, 0.045, 0.048, 1.),
            (0.20, 0.01, 0.055, 0.04, 0.6),
            (0.285, -0.025, 0.048, 0.036, 0.62),
            (0.355, -0.02, 0.038, 0.032, 0.7),
            (0.415, 0.005, 0.03, 0.028, 0.8),
        ] {
            out.rosette([x + s * u * size, y + v * size], &dome(r * size, z)[..3], 7, q, STUCCO);
        }
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let w = f.width;
    for row in 1..=f.rows() {
        // A shallow band marks each floor, as wide as the rail between panels.
        let y = f.ground + (row - 1) as f64 * f.storey;
        if row == 1 {
            out.moulding(
                &[[y - 0.16, 0.002], [y - 0.15, 0.035], [y - 0.06, 0.035], [y - 0.045, 0.06], [y - 0.02, 0.10], [y + 0.015, 0.10], [y + 0.03, 0.004]],
                0.,
                w,
                false,
                STUCCO,
            );
        } else {
            out.moulding(&[[y - 0.10, 0.002], [y - 0.095, 0.018], [y + 0.045, 0.018], [y + 0.05, 0.002]], 0., w, false, STUCCO);
        }
    }
    ground::plinth(f, module, out, 0.50, 0.03, PLASTER);
    for t in &f.tops {
        cornice(out, *t);
    }
    let top = f.tops.iter().map(|t| t[2]).fold(0., f64::max) - 0.52;
    if w > 5. && top > f.ground + 2. {
        for (x, left) in [(0., true), (w, false)] {
            let side = if left { 0.05 } else { w - 0.05 };
            if f.clear(side, top) && f.clear(side, f.ground + 0.1) {
                strip(out, x, left, [f.ground + 0.06, top]);
            }
        }
    }
}
/// The edge of the front, ruled into flat blocks of one width.
fn strip(out: &mut Faces, x: f64, left: bool, [from, to]: V) {
    let n = ((to - from) / 0.40).round().max(1.);
    let h = (to - from) / n;
    let [a, c] = if left { [x, x + 0.40] } else { [x - 0.40, x] };
    for i in 0..n as usize {
        let y = from + h * i as f64;
        let from = out.0.len();
        out.stone([a + 0.004, y + 0.012, c - 0.004, y + h - 0.012], 0.03, 0.012, PLASTER);
        for q in &mut out.0[from..] {
            for p in &mut q.points {
                *p = plaster(*p, Finish::Smooth, 0., 0.86);
            }
        }
    }
}
/// A coved cornice: two fillets, a deep hollow and the edge under the tiles.
fn cornice(out: &mut Faces, [a, b, top]: [f64; 3]) {
    let y = |d: f64| top - d;
    out.moulding(
        &[
            [y(0.50), 0.002], [y(0.485), 0.04], [y(0.44), 0.045], [y(0.42), 0.075], [y(0.38), 0.075],
            [y(0.35), 0.10], [y(0.29), 0.125], [y(0.22), 0.175], [y(0.16), 0.26], [y(0.13), 0.35],
            [y(0.125), 0.375], [y(0.06), 0.385], [y(0.04), 0.42], [y(0.01), 0.42], [y(0.0), 0.004],
        ],
        a,
        b,
        false,
        STUCCO,
    );
}
