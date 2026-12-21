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
const HOUSEHOLDS: f64 = 500.;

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
}
/// Frame paints seen in the streets the blocks come from.
const PAINTS: [u32; 6] = [0xe9e6dc, 0xe2dac4, 0x64432d, 0x7b5134, 0x5d6a61, 0x45494a];

pub struct Window {
    sash: Sash,
    paint: [f64; 3],
    household: f64,
    open: bool,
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
        let white = replaced && pick(seed, at, 63.) < 0.8;
        Self {
            sash: if replaced { Sash::Replaced } else { house },
            paint: color(PAINTS[if white { 0 } else { house_paint }]),
            household: 1. + (pick(seed, at, 64.) * (HOUSEHOLDS - 2.)).floor(),
            open: !replaced && pick(seed, at, 65.) < 0.045,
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
                out.block([m - 0.055, y0, m + 0.055, y1], leaf - 0.03, plane - 0.006, PAINT);
                lights.push([x0, y0, m - 0.055, y1]);
                lights.push([m + 0.055, y0, x1, y1]);
            }
            Sash::Broad => {
                let units = (w / 2.0).round().max(1.);
                let bar = b + h * 0.66;
                transom(out, x0, x1, bar, plane);
                for i in 0..units as usize {
                    let a = l + w * i as f64 / units;
                    let c = l + w * (i + 1) as f64 / units;
                    if i > 0 {
                        out.block([a - 0.06, y0, a + 0.06, y1], leaf - 0.03, plane + 0.008, PAINT);
                    }
                    let m = (a + c) * 0.5;
                    out.block([m - 0.036, y0, m + 0.036, bar - 0.04], leaf - 0.03, plane, PAINT);
                    out.block([m - 0.026, bar + 0.04, m + 0.026, y1], leaf - 0.03, plane, PAINT);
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
                out.block([m - 0.036, y0, m + 0.036, bar - 0.045], leaf - 0.03, plane + 0.006, PAINT);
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
                    out.block([m - 0.03, bar + 0.04, m + 0.03, y1], leaf - 0.03, plane, PAINT);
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
    }
    /// One leaf: its rail, its panes and any glazing bars.
    fn light(&self, out: &mut Faces, at: [f64; 4], opening: [f64; 4], plane: f64) {
        let rail = if self.sash == Sash::Replaced { 0.062 } else { 0.042 };
        let [l, b, r, t] = at;
        let [x, y, u, v] = [l + rail, b + rail * 1.2, r - rail, t - rail];
        let back = plane - 0.026;
        rim(out, at, [x, y, u, v], plane, back);
        out.quad(
            [(x, y), (u, y), (u, v), (x, v)]
                .map(|(x, y)| pane(x, y, back, opening, self.household)),
            GLASS,
            0.95,
        );
        if self.sash == Sash::Barred && v - y > 0.6 {
            let rows = ((v - y) / 0.42).round().max(2.) as usize;
            for i in 1..rows {
                let c = y + (v - y) * i as f64 / rows as f64;
                out.flat([x, c - 0.012, u, c + 0.012], plane - 0.004, PAINT, 0.95);
            }
        }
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
