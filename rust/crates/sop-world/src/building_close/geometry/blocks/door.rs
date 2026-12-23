//! Street doors in timber: two leaves with raised panels, glass behind a grille
//! in their upper halves, and a light above. Modelled on the doors of
//! Moravská 43 (red, small square panes) and Bořivojova 78 (brown, three
//! panels). They hang in the opening of the older door cells, whose steps the
//! physics uses.
use super::joinery::{ETCHED, HALL, pane};
use super::*;

const BRASS: i32 = 6;
const STEEL: i32 = 15;
/// Varnishes and paints of street doors, whether the grain shows, and how many
/// doors in twenty have each: brown mostly, then dark green and grey.
const COATS: [(u32, bool, u32); 11] = [
    (0x6b4629, true, 4),
    (0x86603d, true, 2),
    (0x46301f, true, 2),
    (0x4a3020, false, 3),
    (0x3a2a20, false, 2),
    (0x26382d, false, 2),
    (0x35463a, false, 1),
    (0x4d5150, false, 1),
    (0x6f716b, false, 1),
    (0x43221c, false, 1),
    (0x2c3a4a, false, 1),
];
/// How a leaf is divided, from the bottom: panels, or panes where `glass` says so.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Make {
    /// Square panes between bars over one panel, as at Moravská 43.
    Small,
    /// Two panels under a glazed one, as at Bořivojova 78.
    Three,
    /// One low panel under a tall glazed one.
    Tall,
    /// Four rows, the third a flat one for the letter flap.
    Four,
    /// Panels only.
    Solid,
    /// Upright planks on iron straps.
    Boards,
    /// Wide panes one above another, between the wars.
    Level,
}
impl Make {
    fn pick(style: usize, wide: bool, luck: f64) -> Self {
        let of: &[Self] = match (style, wide) {
            (1, true) => &[Self::Boards, Self::Solid],
            (1, false) => &[Self::Solid, Self::Boards, Self::Four, Self::Three],
            (2, _) => &[Self::Level, Self::Level, Self::Tall],
            (_, true) => &[Self::Three, Self::Three, Self::Solid],
            _ => &[Self::Three, Self::Three, Self::Small, Self::Tall, Self::Four],
        };
        of[((luck * of.len() as f64) as usize).min(of.len() - 1)]
    }
    fn rows(self) -> &'static [V] {
        match self {
            Self::Small => &[[0.06, 0.21], [0.245, 0.395], [0.43, 0.58], [0.615, 0.765], [0.80, 0.95]],
            Self::Three => &[[0.055, 0.23], [0.285, 0.52], [0.575, 0.955]],
            Self::Tall => &[[0.065, 0.315], [0.375, 0.955]],
            Self::Four => &[[0.055, 0.165], [0.215, 0.47], [0.52, 0.615], [0.665, 0.955]],
            Self::Solid => &[[0.055, 0.265], [0.32, 0.61], [0.665, 0.955]],
            Self::Boards => &[],
            Self::Level => &[[0.06, 0.215], [0.245, 0.40], [0.43, 0.585], [0.615, 0.77], [0.80, 0.955]],
        }
    }
    fn glass(self, row: usize) -> bool {
        match self {
            Self::Small | Self::Level => row > 0,
            Self::Three | Self::Tall | Self::Four => row == self.rows().len() - 1,
            Self::Solid | Self::Boards => false,
        }
    }
}

/// The door of layer `layer`, if it is one: its opening, the rise of its arch
/// and how deep it stands.
fn hung(layer: usize, bay: f64, h: f64, style: usize) -> Option<([f64; 4], f64, f64)> {
    let t = tables();
    if t.shopfronts.contains(&layer) {
        return None;
    }
    let r = t.openings[layer].first()?;
    let mw = bay.min(t.f_street_width[layer]);
    let x = |v: f64| (bay - mw) * 0.5 + mw * v / 256.;
    let y = |v: f64| (1. - v / 512.) * h;
    let o = [x(r[0]), y(r[3]), x(r[2]), y(r[1])];
    // Passages, roller shutters and the glass doors of later houses are left.
    if o[3] - o[1] <= h * 0.49 || o[1] >= h * 0.22 || [19, 31, 32, 34, 104, 105].contains(&layer) {
        return None;
    }
    let deep = if r[4] > 0. && style <= 1 { 0.39 } else { 0.255 };
    Some((o, r[4] / 512. * h, -deep))
}
/// `drop`: how far its sill lies from where the layer has it.
pub fn door(layer: usize, j: usize, bay: f64, h: f64, style: usize, seed: f64, drop: f64) -> Vec<Face> {
    let Some(([l, b, r, t], rise, back)) = hung(layer, bay, h, style) else {
        return Vec::new();
    };
    let b = b + drop;
    let mut out = Faces::default();
    let mut share = (pick(seed, 8., 81.) * 20.) as u32;
    let (coat, varnished, _) = COATS
        .into_iter()
        .find(|c| {
            let here = share < c.2;
            share = share.saturating_sub(c.2);
            here
        })
        .unwrap_or(COATS[0]);
    let z = back + 0.055;
    // A granite threshold, hollowed a little by feet, over the plastered foot of the opening.
    let from = out.0.len();
    let steps = 6;
    let hollow = |i: usize| {
        let k = i as f64 / steps as f64 * 2. - 1.;
        b + 0.026 - 0.008 * (1. - k * k)
    };
    for i in 0..steps {
        let [x0, x1] = [i, i + 1].map(|i| l + (r - l) * i as f64 / steps as f64);
        let (y0, y1) = (hollow(i), hollow(i + 1));
        out.quad([P::new(x0, y0, 0.), P::new(x1, y1, 0.), P::new(x1, y1 + 0.004, back), P::new(x0, y0 + 0.004, back)], STONE, 0.62);
        out.quad([P::new(x0, b - 0.07, 0.012), P::new(x1, b - 0.07, 0.012), P::new(x1, y1 - 0.008, 0.012), P::new(x0, y0 - 0.008, 0.012)], STONE, 0.9);
        out.quad([P::new(x0, y0 - 0.008, 0.012), P::new(x1, y1 - 0.008, 0.012), P::new(x1, y1, 0.), P::new(x0, y0, 0.)], STONE, 0.95);
    }
    for p in out.0[from..].iter_mut().flat_map(|f| &mut f.points) {
        // As the steps have it: no list, and far enough out to count as granite.
        p.code = Some([1000., p.z + 1.]);
    }
    let (l, r) = (l + 0.014, r - 0.014);
    let tall = t - b;
    let spring = t - rise - if rise > 0. { 0. } else { (tall * 0.215).min(0.72).max(tall - 2.75) };
    let (mid, half) = ((l + r) * 0.5, (r - l) * 0.5);
    let wide = r - l > 2.1;
    let make = Make::pick(style, wide, pick(seed, 7., 81.));
    // The light above: an arch with spokes, or two panes.
    let from = out.0.len();
    if rise > 0. {
        let arc = |k: f64, s: f64| {
            let a = std::f64::consts::PI * k;
            [mid + half * s * a.cos(), spring + rise * s * a.sin()]
        };
        for i in 0..12 {
            let (a, c) = (i as f64 / 12., (i + 1) as f64 / 12.);
            let q = [arc(a, 0.90), arc(a, 1.02), arc(c, 1.02), arc(c, 0.90)];
            out.quad(q.map(|p| P::new(p[0], p[1], z)), PAINT, 0.85);
            let q = [arc(c, 0.90), [mid, spring], [mid, spring], arc(a, 0.90)];
            let q = [q[1], q[3], q[0]];
            out.push(
                q.iter().map(|p| pane(p[0], p[1], z - 0.03, [l, spring, r, t], HALL)).collect(),
                GLASS,
                0.8,
            );
        }
        for i in 1..4 {
            let (p, q) = (arc(i as f64 / 4., 0.05), arc(i as f64 / 4., 0.92));
            out.bar([p[0], p[1], z - 0.012], [q[0], q[1], z - 0.012], 0.016, PAINT);
        }
    } else {
        for (a, c) in [(l, mid - 0.02), (mid + 0.02, r)] {
            glazed(&mut out, [a, spring + 0.05, c, t], z, 0.05, false, HALL);
        }
        out.block([mid - 0.02, spring, mid + 0.02, t], z - 0.03, z, PAINT);
    }
    out.moulding(
        &[
            [spring - 0.075, z - 0.02], [spring - 0.06, z + 0.02], [spring - 0.02, z + 0.03], [spring + 0.01, z + 0.065],
            [spring + 0.045, z + 0.065], [spring + 0.06, z - 0.03],
        ],
        l,
        r,
        false,
        PAINT,
    );
    let top = spring - 0.06;
    let glass = if make != Make::Small && pick(seed, 9., 81.) < 0.4 { ETCHED } else { HALL };
    for side in [-1., 1.] {
        let (a, c) = if side < 0. { (l, mid - 0.004) } else { (mid + 0.004, r) };
        leaf(&mut out, [a, b + 0.01, c, top], z, make, wide, glass);
    }
    // The strip that covers the joint, with its small capital.
    out.block([mid - 0.032, b + 0.02, mid + 0.032, top], z, z + 0.03, PAINT);
    out.block([mid - 0.044, top - 0.16, mid + 0.044, top - 0.10], z, z + 0.045, PAINT);
    out.painted(from, color(coat));
    if varnished {
        out.varnished(from);
    }
    // Handle and lock plate: bronze, black iron or steel.
    let fitting = match pick(seed, 10., 81.) {
        _ if make == Make::Boards => IRON,
        k if k < 0.5 => BRASS,
        k if k < 0.8 => IRON,
        _ => STEEL,
    };
    let y = b + 1.05;
    out.block([mid + 0.052, y - 0.12, mid + 0.092, y + 0.13], z, z + 0.008, fitting);
    out.bar([mid + 0.072, y + 0.04, z], [mid + 0.072, y + 0.04, z + 0.055], 0.009, fitting);
    out.bar([mid + 0.072, y + 0.04, z + 0.055], [mid + 0.185, y + 0.04, z + 0.055], 0.010, fitting);
    // Some have a kick plate on each leaf, some a letter flap in the rail of one.
    if make != Make::Boards && pick(seed, 11., 81.) < 0.3 {
        for (a, c) in [(l + 0.05, mid - 0.05), (mid + 0.05, r - 0.05)] {
            out.block([a, b + 0.035, c, b + 0.035 + 0.115], z, z + 0.004, if fitting == IRON { STEEL } else { fitting });
        }
    }
    if make == Make::Three {
        let (x, y) = ((mid + r) * 0.5, b + 0.01 + (top - b - 0.01) * 0.5475);
        out.block([x - 0.135, y - 0.022, x + 0.135, y + 0.022], z, z + 0.006, fitting);
        out.block([x - 0.115, y - 0.014, x + 0.115, y + 0.014], z + 0.006, z + 0.012, fitting);
    }
    let _ = j;
    out.0
}
/// Planks with open joints between them, two straps and their nails.
fn boards(out: &mut Faces, [l, b, r, t]: [f64; 4], z: f64) {
    let n = ((r - l) / 0.155).round().max(2.);
    let w = (r - l) / n;
    out.flat([l, b, r, t], z - 0.012, PAINT, 0.25);
    for i in 0..n as usize {
        let a = l + i as f64 * w;
        out.post([a + 0.002, b, a + w - 0.002, t], z - 0.012, z, 0.005);
    }
    for k in [0.13, 0.80] {
        let y = b + (t - b) * k;
        out.block([l + 0.02, y - 0.026, r - 0.09, y + 0.026], z, z + 0.007, IRON);
        for i in 0..n as usize {
            let x = l + (i as f64 + 0.5) * w;
            if x < r - 0.1 {
                out.rosette([x, y], &[[0.013, z + 0.007], [0.010, z + 0.013], [0.004, z + 0.016]], 6, 1., IRON);
            }
        }
    }
}
/// A leaf: stiles and rails with panels sunk between them.
fn leaf(out: &mut Faces, [l, b, r, t]: [f64; 4], z: f64, make: Make, wide: bool, glass: f64) {
    if make == Make::Boards {
        return boards(out, [l, b, r, t], z);
    }
    let stile = 0.085;
    let (x0, x1) = (l + stile, r - stile);
    let h = t - b;
    let rows = make.rows();
    let cols: Vec<V> = if make == Make::Small || wide && make != Make::Level {
        let m = (x0 + x1) * 0.5;
        vec![[x0, m - 0.03], [m + 0.03, x1]]
    } else {
        vec![[x0, x1]]
    };
    // The flat of the leaf round its panels.
    let mut y = b;
    for [low, high] in rows.iter().map(|k| k.map(|k| b + h * k)) {
        out.flat([l, y, r, low], z, PAINT, 0.95);
        let mut x = l;
        for [a, c] in &cols {
            out.flat([x, low, *a, high], z, PAINT, 0.95);
            x = *c;
        }
        out.flat([x, low, r, high], z, PAINT, 0.95);
        y = high;
    }
    out.flat([l, y, r, t], z, PAINT, 0.95);
    for (i, [low, high]) in rows.iter().map(|k| k.map(|k| b + h * k)).enumerate() {
        for [a, c] in &cols {
            let area = [*a, low, *c, high];
            if make.glass(i) && !(wide && make == Make::Three) {
                // Etched glass needs no grille in front of it.
                glazed(out, area, z, 0.016, matches!(make, Make::Three | Make::Tall | Make::Four) && glass == HALL, glass);
            } else {
                raised(out, area, z);
            }
        }
    }
}
/// A panel with a bolection round it and a bevelled field.
fn raised(out: &mut Faces, [l, b, r, t]: [f64; 4], z: f64) {
    let ring = |out: &mut Faces, a: f64, c: f64, z0: f64, z1: f64, ao: [f64; 4]| {
        let o = [[l + a, b + a], [r - a, b + a], [r - a, t - a], [l + a, t - a]];
        let i = [[l + c, b + c], [r - c, b + c], [r - c, t - c], [l + c, t - c]];
        for k in 0..4 {
            let n = (k + 1) % 4;
            out.quad(
                [P::new(o[k][0], o[k][1], z0), P::new(o[n][0], o[n][1], z0), P::new(i[n][0], i[n][1], z1), P::new(i[k][0], i[k][1], z1)],
                PAINT,
                ao[k],
            );
        }
    };
    let size = (r - l).min(t - b);
    ring(out, 0., 0.012, z, z + 0.014, [0.8, 0.9, 1., 0.9]);
    ring(out, 0.012, 0.028, z + 0.014, z - 0.018, [1., 0.75, 0.5, 0.75]);
    let k = 0.028 + size * 0.17;
    ring(out, 0.028, k, z - 0.018, z + 0.002, [0.75, 0.9, 1., 0.9]);
    out.flat([l + k, b + k, r - k, t - k], z + 0.002, PAINT, 1.);
}
/// A pane set in a panel, with an iron grille before it if asked.
fn glazed(out: &mut Faces, [l, b, r, t]: [f64; 4], z: f64, rim: f64, grille: bool, glass: f64) {
    let at = [l + rim, b + rim, r - rim, t - rim];
    let [x, y, u, v] = at;
    for p in [
        [[l, b], [r, b], [u, y], [x, y]],
        [[r, b], [r, t], [u, v], [u, y]],
        [[r, t], [l, t], [x, v], [u, v]],
        [[l, t], [l, b], [x, y], [x, v]],
    ] {
        out.quad(p.map(|q| P::new(q[0], q[1], z)), PAINT, 0.8);
    }
    let w = z - 0.028;
    for (a, c, ao) in [([x, y], [u, y], 0.8), ([u, y], [u, v], 0.65), ([u, v], [x, v], 0.45), ([x, v], [x, y], 0.65)] {
        out.quad([P::new(a[0], a[1], z), P::new(c[0], c[1], z), P::new(c[0], c[1], w), P::new(a[0], a[1], w)], PAINT, ao);
    }
    out.quad([(x, y), (u, y), (u, v), (x, v)].map(|(a, c)| pane(a, c, w, at, glass)), GLASS, 0.85);
    if grille {
        let mid = (x + u) * 0.5;
        let g = w + 0.014;
        for k in [0.2, 0.5, 0.8] {
            let q = x + (u - x) * k;
            out.bar([q, y, g], [q, v, g], 0.006, IRON);
        }
        let radius = (u - x) * 0.30;
        for c in [y + (v - y) * 0.28, y + (v - y) * 0.72] {
            let p = |k: usize| {
                let a = k as f64 * std::f64::consts::TAU / 10.;
                [mid + radius * a.cos(), c + radius * a.sin(), g + 0.008]
            };
            for k in 0..10 {
                out.bar(p(k), p(k + 1), 0.005, IRON);
            }
        }
        out.bar([x, (y + v) * 0.5, g + 0.004], [u, (y + v) * 0.5, g + 0.004], 0.006, IRON);
    }
}
