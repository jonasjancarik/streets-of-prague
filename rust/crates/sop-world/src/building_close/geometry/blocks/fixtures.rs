//! Small things people have fixed to old fronts since: the bell panel by the
//! door, flue cowls of gas heaters under the windows, a cable along the ledge,
//! the lightning conductor.
use super::*;

const METAL: i32 = 15;

/// `proud` is how far the dressed wall stands before the measured one beside a door.
pub fn fixtures(f: &Front, module: &impl Fn(usize, usize) -> usize, proud: f64) -> Vec<Face> {
    let mut out = Faces::default();
    let t = tables();
    let opening = |layer: usize, j: usize, h: f64| {
        let mw = f.bay.min(t.f_street_width[layer]);
        let x = j as f64 * f.bay + (f.bay - mw) * 0.5;
        t.openings[layer].first().map(|r| {
            [x + mw * r[0] / 256., (1. - r[3] / 512.) * h, x + mw * r[2] / 256., (1. - r[1] / 512.) * h]
        })
    };
    for j in 0..f.bays {
        let layer = module(j, 0);
        if t.shopfronts.contains(&layer) || !f.fits(layer, j) {
            continue;
        }
        let Some([l, b, r, top]) = opening(layer, j, f.ground) else { continue };
        if super::ground::is_door(b / f.ground, top / f.ground) && r - l < 2.2 {
            bells(&mut out, [r + 0.34, b + 1.22, proud], (pick(f.seed, j as f64, 71.) * 4.).floor() as usize + 3);
        }
    }
    for row in 1..=f.rows() {
        for j in 0..f.bays {
            if pick(f.seed, (j + row * 41) as f64, 72.) > 0.055 {
                continue;
            }
            let Some([_, b, r, _]) = opening(module(j, row), j, f.storey) else { continue };
            let (x, y) = (r - 0.18, f.ground + (row - 1) as f64 * f.storey + b - 0.34);
            if b > 0.6 && f.clear(x, y) {
                cowl(&mut out, x, y, pick(f.seed, j as f64, 73.) < 0.5);
            }
        }
    }
    let grey = color(0x55575a);
    if f.width > 6. && pick(f.seed, 2., 74.) < 0.42 {
        let from = out.0.len();
        let y = f.ground + 0.075;
        let n = (f.width / 1.6).ceil();
        for i in 0..n as usize {
            let at = |k: f64| [0.05 + (f.width - 0.1) * k / n, y - 0.012 * (k as usize % 3) as f64, 0.034];
            out.bar(at(i as f64), at(i as f64 + 1.), 0.007, PAINT);
        }
        out.painted(from, grey);
    }
    let top = f.tops.iter().map(|t| t[2]).fold(0., f64::max) - 0.5;
    if f.width > 8. && top > f.ground + 3. && pick(f.seed, 3., 74.) < 0.4 {
        let x = if pick(f.seed, 4., 74.) < 0.5 { 0.62 } else { f.width - 0.62 };
        if f.clear(x, top) && f.clear(x, 1.) && f.clear(x, f.ground + 0.5) {
            out.bar([x, 1.7, 0.09], [x, top, 0.09], 0.005, METAL);
            let n = ((top - 1.7) / 1.3).ceil();
            for i in 0..=n as usize {
                let y = 1.7 + (top - 1.7) * i as f64 / n;
                out.bar([x, y, 0.], [x, y, 0.10], 0.007, METAL);
            }
            // The guard over its lowest length.
            out.bar([x, 0.05, 0.05], [x, 1.7, 0.05], 0.018, METAL);
        }
    }
    out.0
}
/// A plate of bells, two to a row, under a speaker.
fn bells(out: &mut Faces, [x, y, z]: [f64; 3], rows: usize) {
    let h = 0.115 + rows as f64 * 0.032;
    out.block([x - 0.062, y, x + 0.062, y + h], z, z + 0.032, METAL);
    out.block([x - 0.035, y + h - 0.075, x + 0.035, y + h - 0.025], z + 0.032, z + 0.034, IRON);
    for i in 0..rows {
        let v = y + 0.022 + i as f64 * 0.032;
        for (a, c) in [(x - 0.050, x - 0.012), (x + 0.012, x + 0.050)] {
            let from = out.0.len();
            out.block([a, v, c, v + 0.020], z + 0.032, z + 0.036, PAINT);
            out.painted(from, color(0xe8e6de));
        }
    }
}
/// The outlet of a gas heater, round or square, with a grille.
fn cowl(out: &mut Faces, x: f64, y: f64, round: bool) {
    if round {
        out.rosette([x, y], &[[0.095, 0.004], [0.095, 0.10], [0.082, 0.118], [0.05, 0.118]], 10, 1., METAL);
        out.rosette([x, y], &[[0.05, 0.10], [0., 0.10]], 10, 1., IRON);
    } else {
        out.block([x - 0.10, y - 0.10, x + 0.10, y + 0.10], 0.004, 0.035, METAL);
        for i in 0..4 {
            let v = y - 0.075 + i as f64 * 0.042;
            out.block([x - 0.078, v, x + 0.078, v + 0.018], 0.035, 0.037, IRON);
        }
    }
}
