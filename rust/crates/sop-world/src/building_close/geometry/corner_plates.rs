//! Where a street plate finds room on a finished front. The kit looks beside the ground
//! floor's windows; where a shop takes all of that, the plate goes above it, as in Prague's
//! older streets, on the nearest piece of wall that is really flat.
use super::*;

/// Half the plate with room around it, in metres.
const HALF: [f64; 2] = [0.46, 0.26];
const CELL: f64 = 0.08;
/// How far along the wall and how high above its floor line plates are looked for.
const REACH: [f64; 2] = [7.2, 6.4];

/// The nearest and the farthest surface in every small square beside one end of a wall.
struct Relief {
    cells: Vec<[f32; 2]>,
    size: [usize; 2],
    from: V,
}
impl Relief {
    fn new(from: V) -> Self {
        let size = REACH.map(|r| (r / CELL) as usize);
        Self { cells: vec![[f32::INFINITY, f32::NEG_INFINITY]; size[0] * size[1]], size, from }
    }
    fn span(&self, k: usize, lo: f64, hi: f64) -> std::ops::Range<usize> {
        let at = |v: f64| ((v - self.from[k]) / CELL).clamp(0., self.size[k] as f64);
        at(lo).floor() as usize..(at(hi).ceil() as usize).min(self.size[k])
    }
    /// Takes in a triangle by its bounding box: `[along, up, out]` for each corner.
    fn add(&mut self, t: [[f64; 3]; 3]) {
        let [lo, hi] = [f64::min as fn(f64, f64) -> f64, f64::max].map(|f| [0, 1, 2].map(|k| f(f(t[0][k], t[1][k]), t[2][k])));
        for y in self.span(1, lo[1], hi[1]) {
            for x in self.span(0, lo[0], hi[0]) {
                let c = &mut self.cells[y * self.size[0] + x];
                *c = [c[0].min(lo[2] as f32), c[1].max(hi[2] as f32)];
            }
        }
    }
    /// How far the wall stands out behind a plate there, or nothing if it isn't flat.
    fn flat(&self, [u, h]: V) -> Option<f64> {
        let mut depth = [f32::INFINITY, f32::NEG_INFINITY];
        for y in self.span(1, h - HALF[1], h + HALF[1]) {
            for x in self.span(0, u - HALF[0], u + HALF[0]) {
                let c = self.cells[y * self.size[0] + x];
                if c[0] > c[1] {
                    return None;
                }
                depth = [depth[0].min(c[0]), depth[1].max(c[1])];
            }
        }
        (depth[1] - depth[0] < 0.016 && (-0.01..0.055).contains(&depth[1])).then_some(f64::from(depth[1]))
    }
}

pub(super) struct Front<'a, M: Fn(usize, usize) -> usize> {
    pub wall: &'a Wall,
    pub width: f64,
    pub bay: f64,
    pub bays: usize,
    pub ground: f64,
    pub storey: f64,
    /// Stretches of the wall where pipes, doors' plates and meters hang.
    pub busy: &'a [V],
    pub module: &'a M,
}
impl<M: Fn(usize, usize) -> usize> Front<'_, M> {
    /// Whether an opening of the wall's plan, or a shop's sign, is in the way. Openings that
    /// are only drawn on have no relief to find.
    fn opening(&self, [u, h]: V) -> bool {
        let [l, r, b, t] = [u - HALF[0], u + HALF[0], h - HALF[1], h + HALF[1]];
        let bays = (l / self.bay).floor().max(0.) as usize..=(self.bays - 1).min((r / self.bay).floor() as usize);
        bays.into_iter().any(|j| {
            (0..3).any(|row| {
                let (from, high) = if row == 0 { (0., self.ground) } else { (self.ground + (row - 1) as f64 * self.storey, self.storey) };
                if b > from + high + 0.4 || t < from {
                    return false;
                }
                let layer = (self.module)(j, row);
                let shop = row == 0 && tables().shopfronts.contains(&layer);
                if shop && b < self.ground - 0.05 {
                    return true;
                }
                let mw = self.bay.min(tables().f_street_width[layer]);
                let start = j as f64 * self.bay + (self.bay - mw) * 0.5;
                tables().openings[layer].iter().any(|a| {
                    r > start + a[0] / 256. * mw - 0.05
                        && l < start + a[2] / 256. * mw + 0.05
                        && t > from + (1. - a[3] / 512.) * high - 0.05
                        && b < from + (1. - a[1] / 512.) * high + 0.05
                })
            })
        })
    }
    /// Adds a mount near each end that has none yet. `positions` are the finished front's.
    pub fn mounts(&self, positions: &[f32], mounts: &mut Vec<f32>) {
        let input = &self.wall.input;
        let place = |v: &InputVertex| DVec3::from_array(v.vertex.position.map(f64::from));
        let Some(first) = input.first() else { return };
        let (origin, [u0, _, ..]) = (place(first), first.facade.map(f64::from));
        let Some(run) = input.iter().find_map(|v| {
            let du = f64::from(v.facade[0]) - u0;
            let d = place(v) - origin;
            (du.abs() > 0.5).then(|| DVec3::new(d.x, 0., d.z) / du)
        }) else {
            return;
        };
        let out = DVec3::from_array(self.wall.normal.map(f64::from)).normalize_or_zero();
        let up = f64::from(first.facade[1]) - origin.y;
        let local = |p: DVec3| [u0 + (p - origin).dot(run), p.y + up, (p - origin).dot(out)];
        let there = mounts.as_chunks::<3>().0.iter().map(|m| local(DVec3::from_array(m.map(f64::from)))[0]).collect::<Vec<_>>();
        for end in [false, true] {
            if there.iter().any(|u| if end { self.width - u < REACH[0] } else { *u < REACH[0] }) {
                continue;
            }
            let from = [if end { self.width - REACH[0] } else { 0. }, self.wall.pavement(if end { self.width } else { 0. }, self.width).max(-2.) + 2.];
            let mut relief = Relief::new(from);
            for t in positions.as_chunks::<9>().0 {
                let t: [[f64; 3]; 3] = std::array::from_fn(|i| local(DVec3::new(f64::from(t[i * 3]), f64::from(t[i * 3 + 1]), f64::from(t[i * 3 + 2]))));
                if t.iter().all(|p| p[2] > -0.4 && p[2] < 1.) {
                    relief.add(t);
                }
            }
            let mut best = None::<(f64, V, f64)>;
            for i in 0..44 {
                let inset = 0.50 + i as f64 * 0.14;
                if inset > self.width * 0.5 {
                    break;
                }
                let u = if end { self.width - inset } else { inset };
                let foot = self.wall.pavement(u, self.width);
                for k in 0..17 {
                    let above = 2.7 + k as f64 * 0.15;
                    // As low and as near the corner as it can be, but rather up than away.
                    let cost = inset * 0.7 + (above - 3.).abs();
                    let h = foot + above;
                    if best.is_some_and(|b| b.0 <= cost) || (above < 3. && self.busy.iter().any(|b| u + HALF[0] > b[0] && u - HALF[0] < b[1])) || self.opening([u, h]) {
                        continue;
                    }
                    if let Some(depth) = relief.flat([u, h]) {
                        best = Some((cost, [u, h], depth));
                    }
                }
            }
            if let Some((at, depth)) = best.and_then(|(_, [u, h], depth)| world_at(self.wall, u, h).map(|at| (at, depth))) {
                mounts.extend((at + out * depth).to_array().map(|v| v as f32));
            }
        }
    }
}
#[test]
fn a_plate_needs_flat_wall_behind_it() {
    let mut r = Relief::new([0., 2.]);
    let quad = |r: &mut Relief, [l, b, rt, t]: [f64; 4], z: f64| {
        r.add([[l, b, z], [rt, b, z], [rt, t, z]]);
        r.add([[l, b, z], [rt, t, z], [l, t, z]]);
    };
    quad(&mut r, [0., 0., 8., 9.], 0.);
    assert_eq!(r.flat([1., 3.]), Some(0.));
    // Beside a window, on a panel that stands out a little, and across its edge.
    quad(&mut r, [2., 2.5, 3., 4.], -0.2);
    assert!(r.flat([1.4, 3.]).is_some() && r.flat([1.7, 3.]).is_none());
    let mut r = Relief::new([0., 2.]);
    quad(&mut r, [0., 0., 4., 9.], 0.03);
    assert!((r.flat([1., 5.]).unwrap() - 0.03).abs() < 1e-6 && r.flat([4., 5.]).is_none());
}
