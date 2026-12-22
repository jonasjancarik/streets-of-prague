//! Windows as they are found in the houses: the old casements, their plain
//! replacements, one now and then left open, and what stands behind the glass.
use super::solid::*;
use super::*;

/// Detail codes read by native_finish.wgsl: x is 300 plus the place across the
/// opening, w twice the household's number plus the height in the opening.
pub fn pane(x: f64, y: f64, z: f64, [l, b, r, t]: [f64; 4], household: f64) -> P {
    let mut p = P::new(x, y, z);
    let part = |v: f64, lo: f64, hi: f64| ((v - lo) / (hi - lo)).clamp(0., 1.);
    p.code = Some([
        300. + part(x, l, r),
        household * 2. + 0.98 * part(y, b, t),
    ]);
    p
}
const HOUSEHOLDS: f64 = 499.;
/// Glass of a street door: a dark hall and no curtains.
pub const HALL: f64 = 499.;
/// The same behind etched glass.
pub const ETCHED: f64 = 498.;

#[derive(Clone, Copy, PartialEq)]
pub enum Sash {
    /// Two leaves under a transom light that is not divided.
    Casement,
    /// The same with the transom light in two.
    Divided,
    /// Six small panes in each leaf: an older or a revived window.
    Barred,
    /// Broad timber units, each of two leaves under a transom.
    Broad,
    /// A plain modern unit.
    Replaced,
    /// The room-wide window of a panel block: how much of it the big leaf takes,
    /// and whether the small one has a vent light over it.
    Wide(f64, bool),
}
impl Sash {
    /// The division the wall drawing gives a panel block's window.
    pub fn wide(layer: usize) -> Self {
        match layer {
            120 | 128 => Sash::Wide(0.77, true),
            121 | 131 => Sash::Wide(0.5, false),
            _ => Sash::Wide(0.65, false),
        }
    }
    /// Old windows broader than a pair of leaves are built in units.
    pub fn fit(self, width: f64) -> Self {
        if width > 1.6 && !matches!(self, Sash::Wide(..)) { Sash::Broad } else { self }
    }
}
/// Frame paints seen in the streets the blocks come from.
const PAINTS: [u32; 6] = [0xe9e6dc, 0xe2dac4, 0x64432d, 0x7b5134, 0x5d6a61, 0x45494a];

pub struct Window {
    sash: Sash,
    paint: [f64; 3],
    household: f64,
    open: bool,
    /// Bevels, putty, drip bars and hinges: the floors a walker can stand near.
    fine: bool,
}
impl Window {
    /// A house keeps one kind of window; a flat here and there has new ones.
    pub fn pick(house: Sash, seed: f64, j: usize, row: usize) -> Self {
        let at = (j + row * 41) as f64;
        let replaced = pick(seed, at, 61.) < 0.09;
        let house_paint = match pick(seed, 5., 62.) {
            w if w < 0.52 => 0,
            w if w < 0.66 => 1,
            w if w < 0.80 => 2,
            w if w < 0.90 => 3,
            w if w < 0.96 => 4,
            _ => 5,
        };
        let white = (replaced || matches!(house, Sash::Replaced | Sash::Wide(..))) && pick(seed, at, 63.) < 0.8;
        Self {
            sash: if replaced && !matches!(house, Sash::Wide(..)) { Sash::Replaced } else { house },
            paint: color(PAINTS[if white { 0 } else { house_paint }]),
            household: 1. + (pick(seed, at, 64.) * (HOUSEHOLDS - 2.)).floor(),
            open: !replaced && pick(seed, at, 65.) < 0.045,
            fine: row <= 2,
        }
    }
    /// Ground-floor windows are not left open.
    pub fn shut(mut self) -> Self {
        self.open = false;
        self
    }
    pub fn build(&self, out: &mut Faces, o: [f64; 4], plane: f64) {
        let from = out.0.len();
        let [l, b, r, t] = o;
        let (w, h, m) = (r - l, t - b, (l + r) * 0.5);
        let rail = 0.055;
        let [x0, y0, x1, y1] = [l + rail, b + rail, r - rail, t - rail];
        rim(out, o, [x0, y0, x1, y1], plane, plane - 0.05);
        let leaf = plane - 0.022;
        let mut lights = Vec::new();
        match self.sash {
            Sash::Replaced => {
                out.post([m - 0.055, y0, m + 0.055, y1], leaf - 0.03, plane - 0.006, 0.008);
                lights.push([x0, y0, m - 0.055, y1]);
                lights.push([m + 0.055, y0, x1, y1]);
            }
            Sash::Wide(share, vent) => {
                let c = x0 + (x1 - x0) * share;
                out.post([c - 0.055, y0, c + 0.055, y1], leaf - 0.03, plane - 0.006, 0.008);
                lights.push([x0, y0, c - 0.055, y1]);
                if vent {
                    let bar = b + h * 0.70;
                    out.post([c + 0.055, bar - 0.05, x1, bar + 0.05], leaf - 0.03, plane - 0.006, 0.008);
                    lights.push([c + 0.055, y0, x1, bar - 0.05]);
                    lights.push([c + 0.055, bar + 0.05, x1, y1]);
                } else {
                    lights.push([c + 0.055, y0, x1, y1]);
                }
            }
            Sash::Broad => {
                let units = (w / 2.0).round().max(1.);
                let bar = b + h * 0.66;
                transom(out, x0, x1, bar, plane);
                for i in 0..units as usize {
                    let a = l + w * i as f64 / units;
                    let c = l + w * (i + 1) as f64 / units;
                    if i > 0 {
                        out.post([a - 0.06, y0, a + 0.06, y1], leaf - 0.03, plane + 0.008, 0.008);
                    }
                    let m = (a + c) * 0.5;
                    out.post([m - 0.036, y0, m + 0.036, bar - 0.04], leaf - 0.03, plane, 0.008);
                    out.post([m - 0.026, bar + 0.04, m + 0.026, y1], leaf - 0.03, plane, 0.008);
                    let (a, c) = (x0.max(a + 0.06), x1.min(c - 0.06));
                    lights.push([a, y0, m - 0.036, bar - 0.04]);
                    lights.push([m + 0.036, y0, c, bar - 0.04]);
                    lights.push([a, bar + 0.04, m - 0.026, y1]);
                    lights.push([m + 0.026, bar + 0.04, c, y1]);
                }
            }
            _ => {
                let bar = b + h * 0.705;
                transom(out, x0, x1, bar, plane);
                // The meeting stile, with the small capital under the transom.
                out.post([m - 0.036, y0, m + 0.036, bar - 0.045], leaf - 0.03, plane + 0.006, 0.008);
                out.moulding(
                    &[
                        [bar - 0.135, plane + 0.006],
                        [bar - 0.115, plane + 0.024],
                        [bar - 0.075, plane + 0.024],
                        [bar - 0.055, plane + 0.012],
                    ],
                    m - 0.044,
                    m + 0.044,
                    false,
                    PAINT,
                );
                lights.push([x0, y0, m - 0.036, bar - 0.045]);
                lights.push([m + 0.036, y0, x1, bar - 0.045]);
                if self.sash == Sash::Casement {
                    lights.push([x0, bar + 0.045, x1, y1]);
                } else {
                    out.post([m - 0.03, bar + 0.04, m + 0.03, y1], leaf - 0.03, plane, 0.008);
                    lights.push([x0, bar + 0.045, m - 0.03, y1]);
                    lights.push([m + 0.03, bar + 0.045, x1, y1]);
                }
            }
        }
        for (i, at) in lights.into_iter().enumerate() {
            if self.open && i == 0 {
                opened(out, at, o, leaf);
            } else {
                self.light(out, at, o, leaf);
            }
        }
        out.painted(from, self.paint);
        if self.paint == color(PAINTS[0]) && matches!(self.sash, Sash::Replaced | Sash::Wide(..)) {
            out.plastic(from);
        }
    }
    /// One leaf: its rail, its panes and any glazing bars.
    fn light(&self, out: &mut Faces, at: [f64; 4], opening: [f64; 4], plane: f64) {
        let modern = matches!(self.sash, Sash::Replaced | Sash::Wide(..));
        let rail = if modern { 0.062 } else { 0.042 };
        if !self.fine {
            let [l, b, r, t] = at;
            let [x, y, u, v] = [l + rail, b + rail * 1.25, r - rail, t - rail];
            let back = plane - 0.020;
            rim(out, at, [x, y, u, v], plane, back);
            out.quad(
                [(x, y), (u, y), (u, v), (x, v)].map(|(x, y)| pane(x, y, back, opening, self.household)),
                GLASS,
                0.95,
            );
            return;
        }
        // A hairline of shadow parts the leaf from its frame.
        let [l, b, r, t] = [at[0] + 0.004, at[1] + 0.004, at[2] - 0.004, at[3] - 0.004];
        ring(out, at, [l, b, r, t], plane - 0.02, plane - 0.02, 0.18);
        let [x, y, u, v] = [l + rail, b + rail * 1.25, r - rail, t - rail];
        let (cut, back) = (0.005, plane - 0.020);
        // The edge of the leaf, down into the gap.
        ring(out, [l, b, r, t], [l, b, r, t], plane - 0.02, plane - cut, 0.45);
        ring(out, [l, b, r, t], [l + cut, b + cut, r - cut, t - cut], plane - cut, plane, 0.97);
        ring(out, [l + cut, b + cut, r - cut, t - cut], [x, y, u, v], plane, plane, 0.94);
        // The putty slopes from the rail down to the glass.
        let bead = 0.011;
        ring(out, [x, y, u, v], [x + bead * 0.3, y + bead * 0.3, u - bead * 0.3, v - bead * 0.3], plane, plane - 0.007, 0.72);
        ring(out, [x + bead * 0.3, y + bead * 0.3, u - bead * 0.3, v - bead * 0.3], [x + bead, y + bead, u - bead, v - bead], plane - 0.007, back, 0.86);
        out.quad(
            [(x, y), (u, y), (u, v), (x, v)]
                .map(|(x, y)| pane(x, y, back, opening, self.household)),
            GLASS,
            0.95,
        );
        if !modern && t - b > 0.7 {
            // The drip bar on the bottom rail, and the hinges on the hung side.
            out.moulding(
                &[[b + 0.004, plane], [b + 0.004, plane + 0.017], [b + 0.010, plane + 0.021], [b + 0.022, plane + 0.017], [b + 0.036, plane]],
                l + 0.006,
                r - 0.006,
                false,
                PAINT,
            );
            let outer = if l - opening[0] < opening[2] - r { l - 0.004 } else { r + 0.004 };
            for k in [0.14, 0.86] {
                let y = b + (t - b) * k;
                out.turned(outer, plane + 0.004, &[[y - 0.052, 0.003], [y - 0.047, 0.0085], [y - 0.002, 0.0085], [y, 0.0065], [y + 0.002, 0.0085], [y + 0.047, 0.0085], [y + 0.052, 0.003]], 6, true, PAINT);
            }
        }
        if self.sash == Sash::Barred && v - y > 0.6 {
            let rows = ((v - y) / 0.42).round().max(2.) as usize;
            for i in 1..rows {
                let c = y + (v - y) * i as f64 / rows as f64;
                out.post([x, c - 0.013, u, c + 0.013], back, plane - 0.003, 0.007);
            }
        }
    }
}
/// Four mitred faces between two rectangles at their own depths.
fn ring(out: &mut Faces, [l, b, r, t]: [f64; 4], [x, y, u, v]: [f64; 4], outer: f64, inner: f64, ao: f64) {
    let o = [[l, b], [r, b], [r, t], [l, t]];
    let i = [[x, y], [u, y], [u, v], [x, v]];
    for k in 0..4 {
        let n = (k + 1) % 4;
        // A ring that falls inward is darkest under its head.
        let shade = if inner < outer { [1., 0.92, 0.72, 0.92][k] } else { 1. };
        out.quad(
            [P::new(o[k][0], o[k][1], outer), P::new(o[n][0], o[n][1], outer), P::new(i[n][0], i[n][1], inner), P::new(i[k][0], i[k][1], inner)],
            PAINT,
            ao * shade,
        );
    }
}
/// A frame between two rectangles: its face, and its inner edges back to the glass.
fn rim(out: &mut Faces, [l, b, r, t]: [f64; 4], [x, y, u, v]: [f64; 4], front: f64, back: f64) {
    for p in [
        [[l, b], [r, b], [u, y], [x, y]],
        [[r, b], [r, t], [u, v], [u, y]],
        [[r, t], [l, t], [x, v], [u, v]],
        [[l, t], [l, b], [x, y], [x, v]],
    ] {
        out.quad(p.map(|q| P::new(q[0], q[1], front)), PAINT, 0.92);
    }
    for (a, c, ao) in [
        ([x, y], [u, y], 0.85),
        ([u, y], [u, v], 0.7),
        ([u, v], [x, v], 0.5),
        ([x, v], [x, y], 0.7),
    ] {
        out.quad(
            [
                P::new(a[0], a[1], front),
                P::new(c[0], c[1], front),
                P::new(c[0], c[1], back),
                P::new(a[0], a[1], back),
            ],
            PAINT,
            ao,
        );
    }
}
fn transom(out: &mut Faces, l: f64, r: f64, y: f64, plane: f64) {
    out.moulding(
        &[
            [y - 0.045, plane - 0.05],
            [y - 0.045, plane + 0.004],
            [y - 0.02, plane + 0.012],
            [y + 0.012, plane + 0.036],
            [y + 0.030, plane + 0.036],
            [y + 0.045, plane - 0.05],
        ],
        l,
        r,
        false,
        PAINT,
    );
}
/// A leaf swung into the room, and the dark room behind it.
fn opened(out: &mut Faces, [l, b, r, t]: [f64; 4], opening: [f64; 4], plane: f64) {
    let back = plane - 0.85;
    let w = r - l;
    let (c, s) = (0.42, 0.907);
    let at = |k: f64, y: f64| P::new(l + 0.02 + k * w * c, y, plane - 0.03 - k * w * s);
    let (y0, y1) = (b + 0.05, t - 0.045);
    for [a, d, low, high] in [
        [0., 1., b, y0],
        [0., 1., y1, t],
        [0., 0.12, y0, y1],
        [0.88, 1., y0, y1],
    ] {
        out.quad([at(a, low), at(d, low), at(d, high), at(a, high)], PAINT, 0.62);
    }
    // Household 0 is a room with no glass in front of it.
    for q in [
        [[l, b, back], [r, b, back], [r, t, back], [l, t, back]],
        [[l, b, plane], [r, b, plane], [r, b, back], [l, b, back]],
        [[r, b, plane], [r, t, plane], [r, t, back], [r, b, back]],
        [[r, t, plane], [l, t, plane], [l, t, back], [r, t, back]],
        [[l, t, plane], [l, b, plane], [l, b, back], [l, t, back]],
    ] {
        out.quad(q.map(|p| pane(p[0], p[1], p[2], opening, 0.)), GLASS, 0.7);
    }
}
#[cfg(test)]
#[test]
fn a_window_has_the_household_the_shaders_count() {
    // household_of in rust/shaders/household.wgsl, in the same whole numbers.
    let shader = |house: u32, bay: u32, row: u32| {
        let n = (house % 997 * 97 + (bay + row * 41) * 53 + 64 * 181) % 997;
        1 + ((n * (n + 71) + 241) % 997) * 497 / 997
    };
    for house in (0..32768u32).step_by(37) {
        for (bay, row) in [(0, 0), (3, 1), (34, 0), (7, 9)] {
            let seed = f64::from(house) % 997.;
            let window = Window::pick(Sash::Casement, seed, bay as usize, row as usize);
            assert_eq!(window.household, f64::from(shader(house, bay, row)), "{house} {bay} {row}");
        }
    }
}
