//! Křižíkova 44, Karlín: grey render of about 1910. Windows cut plainly into the
//! wall over thin ledges; below a deep frieze the ground floor is a row of piers,
//! each with a disc between two waisted panels under a cushioned cap.
//! See docs/facade-blocks.md.
use super::*;

const BODY: f64 = 0.045;
/// Where the piers begin, above the cellar windows.
const FOOT: f64 = 1.0;
/// The ground floor was cast in the grey of the walls: turns its stucco into their coat.
fn grey(out: &mut Faces, from: usize) {
    for f in out.0[from..].iter_mut().filter(|f| f.kind == STUCCO) {
        f.kind = PLASTER;
        for p in &mut f.points {
            *p = plaster(*p, Finish::Smooth, 0., 0.93);
        }
    }
}

pub fn cell(c: &Cell, out: &mut Faces) {
    let [l, b, r, t] = c.o;
    c.wall(out, Finish::Rough);
    out.reveal(&[[l, b], [r, b], [r, t], [l, t]], 0.005, -0.15);
    // The scraped coat stops at a smooth border round the window.
    out.architrave(&[[0., 0.005], [0.075, 0.005], [0.08, 0.001]], c.o, b - 0.01, STUCCO);
    let ledge = out.0.len();
    let (x0, x1) = ((l - 0.46).max(0.), (r + 0.46).min(c.bay));
    out.moulding(
        &[[b - 0.15, 0.002], [b - 0.14, 0.026], [b - 0.075, 0.03], [b - 0.065, 0.075], [b - 0.05, 0.092], [b - 0.012, 0.092], [b + 0.004, 0.012]],
        x0,
        x1,
        x0 > 0. && x1 < c.bay,
        STUCCO,
    );
    grey(out, ledge);
    out.flashing(b - 0.010, 0.104, l - 0.05, r + 0.05);
    c.under(out, Finish::Rough, [l - 0.05, r + 0.05, b - 0.15, 0.8], 0.8, 0.86);
    // Rain that finds the ends of the sheet runs far down the grey coat.
    for x in [l - 0.05, r + 0.05] {
        c.under(out, Finish::Rough, [x - 0.06, x + 0.06, b - 0.15, 1.2], 0.95, 0.9);
    }
}
/// A flat piece of render with bevelled edges, its outline convex and running
/// against the clock.
fn plaque(out: &mut Faces, outline: &[V], back: f64, front: f64) {
    let n = outline.len();
    let mid = outline.iter().fold([0., 0.], |m, p| [m[0] + p[0] / n as f64, m[1] + p[1] / n as f64]);
    let rim = 0.014;
    let inner: Vec<V> = outline
        .iter()
        .map(|p| {
            let d = [mid[0] - p[0], mid[1] - p[1]];
            let k = rim / d[0].hypot(d[1]).max(rim * 2.) * 1.3;
            [p[0] + d[0] * k, p[1] + d[1] * k]
        })
        .collect();
    let at = |p: V, z: f64| P::new(p[0], p[1], z);
    for i in 0..n {
        let k = (i + 1) % n;
        out.quad([at(outline[i], back), at(outline[k], back), at(inner[k], front), at(inner[i], front)], STUCCO, 0.86);
    }
    out.push(inner.iter().map(|p| at(*p, front)).collect(), STUCCO, 0.97);
    let fold = |f: fn(f64, f64) -> f64, a: usize, s: f64| outline.iter().fold(s, |m, p| f(m, p[a]));
    let (inf, neg) = (f64::INFINITY, f64::NEG_INFINITY);
    out.cast_box([fold(f64::min, 0, inf), fold(f64::min, 1, inf), fold(f64::max, 0, neg), fold(f64::max, 1, neg)], front);
}
/// One pier between `a` and `d`: slab, cap, disc and the two panels.
fn pier(out: &mut Faces, [a, d]: V, [low, high]: V) {
    let cap = high - 0.30;
    out.block([a, low, d, cap], 0.002, BODY, STUCCO);
    out.moulding(
        &[
            [cap, 0.002], [cap + 0.004, BODY + 0.02], [cap + 0.03, BODY + 0.075], [cap + 0.09, BODY + 0.115], [cap + 0.17, BODY + 0.115],
            [cap + 0.24, BODY + 0.075], [cap + 0.27, BODY + 0.02], [cap + 0.272, 0.002],
        ],
        a - 0.02,
        d + 0.02,
        true,
        STUCCO,
    );
    let (mid, wide) = ((a + d) * 0.5, d - a);
    let tall = cap - low;
    if wide < 0.42 || tall < 1.2 {
        return;
    }
    let half = (wide * 0.5 - 0.10).min(0.36);
    let radius = (half * 0.95).min(tall * 0.20);
    let y = low + tall * 0.5;
    out.rosette(
        [mid, y],
        &[[radius, BODY], [radius - 0.012, BODY + 0.056], [radius - 0.05, BODY + 0.062], [radius - 0.066, BODY + 0.040], [0., BODY + 0.043]],
        28,
        1.,
        STUCCO,
    );
    // Shoulders taper towards the disc.
    let (near, end) = (radius + 0.05, tall * 0.5 - 0.10);
    let shoulder = near + (end - near) * 0.30;
    let neck = half * 0.52;
    for s in [1., -1.] {
        let mut o = [[-half, end], [-half, shoulder], [-neck, near], [neck, near], [half, shoulder], [half, end]].map(|[u, v]| [mid + u, y + s * v]);
        if s < 0. {
            o.reverse();
        }
        plaque(out, &o, BODY, BODY + 0.043);
    }
}
pub fn front(f: &Front, module: &impl Fn(usize, usize) -> usize, out: &mut Faces) {
    let (w, y) = (f.width, f.ground);
    let from = out.0.len();
    // The frieze between shops and flats: a plain band under a heavy ledge.
    out.moulding(
        &[
            [y - 0.52, 0.002], [y - 0.505, 0.05], [y - 0.44, 0.055], [y - 0.43, 0.028], [y - 0.14, 0.028], [y - 0.125, 0.07],
            [y - 0.09, 0.09], [y - 0.075, 0.15], [y - 0.015, 0.16], [y + 0.02, 0.004],
        ],
        0.,
        w,
        false,
        STUCCO,
    );
    // Piers reach across the joints of the bays.
    let (low, high) = (FOOT, y - 0.56);
    let mut spans = Vec::<V>::new();
    for j in 0..f.bays {
        for [a, c] in ground::between(f, module, j, [low, high], |door| if door { [0.10, 0., 0.] } else { [0.07, 0.10, 0.] }) {
            match spans.last_mut() {
                Some(last) if a - last[1] < 1e-3 => last[1] = c,
                _ => spans.push([a, c]),
            }
        }
    }
    for [a, c] in spans {
        let n = ((c - a) / 1.45).round().max(1.);
        let step = (c - a) / n;
        if step < 0.20 {
            continue;
        }
        for i in 0..n as usize {
            let x = a + step * i as f64;
            pier(out, [x + 0.035, x + step - 0.035], [low, high]);
        }
    }
    for j in 0..f.bays {
        let layer = module(j, 0);
        // Under each window a wedge, wider at the top, between two plain fields.
        if !ground::takes(layer, f.ground) || !f.fits(layer, j) {
            continue;
        }
        let Some(o) = ground::largest(layer, f.bay, f.ground) else { continue };
        if o[3] - o[1] < 0.75 || o[1] < FOOT + 0.45 {
            continue;
        }
        let x = j as f64 * f.bay;
        let (mid, b, t) = (x + (o[0] + o[2]) * 0.5, FOOT + 0.03, o[1] - 0.14);
        plaque(out, &[[mid - 0.13, b], [mid + 0.13, b], [mid + 0.20, t], [mid - 0.20, t]], 0.002, 0.05);
        for s in [-1., 1.] {
            let edge = (o[2] - o[0]) * 0.5 - 0.02;
            if edge > 0.40 {
                let mut q = [[0.18, b], [edge, b], [edge, t], [0.25, t]].map(|[u, v]| [mid + s * u, v]);
                if s < 0. {
                    q.reverse();
                }
                plaque(out, &q, 0.002, 0.022);
            }
        }
    }
    grey(out, from);
    for [a, b, top] in f.tops.iter().copied() {
        let y = |d: f64| top - d;
        // Thin ledges stepping out under the eave.
        out.moulding(
            &[
                [y(0.58), 0.002], [y(0.57), 0.04], [y(0.50), 0.045], [y(0.49), 0.02], [y(0.40), 0.02], [y(0.39), 0.09], [y(0.33), 0.095],
                [y(0.32), 0.07], [y(0.24), 0.07], [y(0.225), 0.20], [y(0.16), 0.21], [y(0.15), 0.34], [y(0.04), 0.35], [y(0.01), 0.37], [y(0.), 0.004],
            ],
            a,
            b,
            false,
            STUCCO,
        );
    }
    ground::plinth(f, module, out, 0.97, 0.06, PLASTER);
}
