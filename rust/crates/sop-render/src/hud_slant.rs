//! The slanted plates of the title poster. The start pages and the pause menu
//! are built from the same pieces: a dark wedge from the left edge of the
//! window, and plates whose ends lean the way the wedge does.
use super::{Vertex, board::Painter};

/// How far an edge moves left for each pixel it goes down.
pub(super) const LEAN: f32 = 0.14;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ends {
    /// Straight at the left, slanted at the right.
    Right,
    Both,
}

/// `rect` is [left, top, right, bottom] in physical pixels, measured halfway
/// down the plate. The shader smooths the slanted edges.
pub(super) fn plate(p: &mut Painter<'_>, [l, t, r, b]: [f32; 4], lean: f32, ends: Ends, color: [f32; 3], alpha: f32) {
    if r <= l || b <= t {
        return;
    }
    let mid = (t + b) * 0.5;
    let slope = 1_f32.hypot(lean);
    let (w, h) = (p.extent.0 as f32, p.extent.1 as f32);
    let shift = |y: f32| lean * (mid - y);
    let corner = |right: bool, y: f32| {
        let x = match (right, ends) {
            (true, _) => r + shift(y) + 1.,
            (false, Ends::Both) => l + shift(y) - 1.,
            (false, Ends::Right) => l,
        };
        let past = (r + shift(y) - x) / slope;
        let before = if ends == Ends::Both { (x - l - shift(y)) / slope } else { 1e4 };
        Vertex {
            position: [2. * x / w - 1., 1. - 2. * y / h, 0.],
            normal: [7. + past, alpha, before],
            color,
            uv: [0.; 2],
        }
    };
    let [a, c, d, e] = [corner(false, t), corner(false, b), corner(true, t), corner(true, b)];
    p.out.extend([a, c, d, d, c, e]);
}

/// Fast at first, then it settles.
pub(crate) fn settle(t: f32) -> f32 {
    let left = 1. - t.clamp(0., 1.);
    1. - left * left * left
}

#[test]
fn a_plate_leans_like_the_wedge_and_keeps_its_width() {
    let mut out = Vec::new();
    let mut p = Painter { out: &mut out, extent: (800, 600) };
    plate(&mut p, [100., 200., 300., 300.], LEAN, Ends::Both, [1.; 3], 1.);
    let x = |v: &Vertex| (v.position[0] + 1.) * 400.;
    let [top_left, bottom_left, top_right] = [0, 1, 2].map(|i| x(&out[i]));
    assert!((top_left - bottom_left - 100. * LEAN).abs() < 0.01);
    assert!((top_right - top_left - 202.).abs() < 0.01);
    // Both edges sit one pixel inside the drawn quad.
    assert!(out.iter().all(|v| v.normal[0] > 5.5 && v.normal[2] > -1.1));
}

/// The dark wedge of the title poster, as in start_poster.wgsl: where its edge
/// is at the top of the window and how far left it moves on the way down, as
/// shares of the width. An upright window has no wedge beside the menu.
pub(super) fn wedge(w: f32, h: f32) -> Option<(f32, f32)> {
    if w <= 0.8 * h {
        None
    } else if h <= 500. && w >= h {
        Some((0.64, 0.08))
    } else if w <= 1.5 * h {
        Some((0.56, 0.1))
    } else {
        Some((0.46, 0.1))
    }
}

/// A slanted card of the poster: [left, top, right, bottom] halfway down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Card {
    pub rect: [f32; 4],
    pub lean: f32,
}
impl Card {
    /// The part of the card between two heights, as a plate of its own.
    pub fn band(self, top: f32, bottom: f32) -> [f32; 4] {
        let [l, t, r, b] = self.rect;
        let shift = self.lean * 0.5 * (t + b - top - bottom);
        [l + shift, top, r + shift, bottom]
    }
    pub fn contains(self, x: f64, y: f64) -> bool {
        let [l, t, r, b] = self.rect;
        let x = x as f32 - self.lean * ((t + b) * 0.5 - y as f32);
        (l..r).contains(&x) && (t..b).contains(&(y as f32))
    }
}
/// Three camera cards on the open half of the poster. The chosen one stands
/// out a little. The pictures and the pointer use the same places.
pub(crate) fn camera_cards(extent: [u32; 2], chosen: usize) -> Option<[Card; 3]> {
    let [w, h] = extent.map(|n| n.max(1) as f32);
    let (edge, fall) = wedge(w, h)?;
    let lean = fall * w / h;
    let (top, bottom) = (0.13 * h, 0.80 * h);
    let middle = (top + bottom) * 0.5 / h;
    let (left, right) = ((edge - fall * middle + 0.045) * w, 0.95 * w);
    let gap = 0.014 * w;
    let wide = (right - left - 2. * gap) / 3.;
    (wide >= 70.).then(|| std::array::from_fn(|i| {
        let l = left + (wide + gap) * i as f32;
        let (x, y) = if i == chosen { (0.003 * w, 0.028 * h) } else { (0., 0.) };
        Card { rect: [l - x, top - y, l + wide + x, bottom + y], lean }
    }))
}
