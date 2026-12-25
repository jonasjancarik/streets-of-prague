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
    fn new(from: V, reach: V) -> Self {
        let size = reach.map(|r| (r / CELL).ceil() as usize);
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
    /// How far the wall stands out behind a plate there, or nothing if it has no hold: most
    /// of it must lie in one plane, as on plaster or on banded stone with grooves between.
    fn flat(&self, at: V, half: V) -> Option<f64> {
        let mut seen = Vec::new();
        for y in self.span(1, at[1] - half[1], at[1] + half[1]) {
            for x in self.span(0, at[0] - half[0], at[0] + half[0]) {
                let c = self.cells[y * self.size[0] + x];
                if c[0] > c[1] {
                    return None;
                }
                seen.push(c[1]);
            }
        }
        let top = seen.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let held = seen.iter().filter(|d| **d > top - 0.012).count();
        (held * 9 >= seen.len() * 5 && seen.iter().all(|d| *d > top - 0.07) && (-0.01..0.12).contains(&top)).then_some(f64::from(top))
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
    /// Adds a mount near each end that has none yet, and brings those the kit chose by the
    /// wall's plan, and the `doors`' plates, out to the stone. `positions` are the finished
    /// front's.
    pub fn mounts(&self, positions: &[f32], mounts: &mut Vec<f32>, doors: &mut [f32], opposite: &mut [[f32; 3]]) {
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
        let wall = |relief: &mut Relief| {
            for t in positions.as_chunks::<9>().0 {
                let t: [[f64; 3]; 3] = std::array::from_fn(|i| local(DVec3::new(f64::from(t[i * 3]), f64::from(t[i * 3 + 1]), f64::from(t[i * 3 + 2]))));
                if t.iter().all(|p| p[2] > -0.4 && p[2] < 1.) {
                    relief.add(t);
                }
            }
        };
        let seat = |m: &mut [f32; 3], half: V| {
            let at = DVec3::from_array(m.map(f64::from));
            let [u, h, _] = local(at);
            let mut relief = Relief::new([u - half[0], h - half[1]], half.map(|v| v * 2.));
            wall(&mut relief);
            if let Some(depth) = relief.flat([u, h], half).filter(|d| *d > 0.) {
                *m = (at + out * depth).to_array().map(|v| v as f32);
            }
        };
        for m in mounts.as_chunks_mut::<3>().0 {
            seat(m, [0.40, 0.21]);
        }
        for (a, b) in doors.as_chunks_mut::<3>().0.iter_mut().zip(opposite) {
            if a == b {
                seat(a, [0.16, 0.24]);
                *b = *a;
            } else {
                seat(a, [0.16, 0.13]);
                seat(b, [0.16, 0.13]);
            }
        }
        let there = mounts.as_chunks::<3>().0.iter().map(|m| local(DVec3::from_array(m.map(f64::from)))[0]).collect::<Vec<_>>();
        for end in [false, true] {
            if there.iter().any(|u| if end { self.width - u < REACH[0] } else { *u < REACH[0] }) {
                continue;
            }
            let from = [if end { self.width - REACH[0] } else { 0. }, self.wall.pavement(if end { self.width } else { 0. }, self.width).max(-2.) + 2.];
            let mut relief = Relief::new(from, REACH);
            wall(&mut relief);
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
                    if let Some(depth) = relief.flat([u, h], HALF) {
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
    let at = |r: &Relief, u: f64, h: f64| r.flat([u, h], HALF);
    let mut r = Relief::new([0., 2.], REACH);
    let quad = |r: &mut Relief, [l, b, rt, t]: [f64; 4], z: f64| {
        r.add([[l, b, z], [rt, b, z], [rt, t, z]]);
        r.add([[l, b, z], [rt, t, z], [l, t, z]]);
    };
    quad(&mut r, [0., 0., 8., 9.], 0.);
    assert_eq!(at(&r, 1., 3.), Some(0.));
    // Beside a window and in it.
    quad(&mut r, [2.88, 2.48, 4., 4.], 0.2);
    assert!(at(&r, 2.3, 3.).is_some() && at(&r, 2.7, 3.).is_none());
    // On a panel that stands out a little, and where nothing is.
    let mut r = Relief::new([0., 2.], REACH);
    quad(&mut r, [0., 0., 4., 9.], 0.03);
    assert!((at(&r, 1., 5.).unwrap() - 0.03).abs() < 1e-6 && at(&r, 4., 5.).is_none());
    // Across the grooves of banded stone, but not on one moulding alone.
    let mut r = Relief::new([0., 2.], REACH);
    quad(&mut r, [0., 0., 8., 9.], 0.);
    for k in 0..12 {
        let b = 2. + 0.4 * k as f64;
        quad(&mut r, [0., b + 0.04, 8., b + 0.36], 0.05);
    }
    assert!((at(&r, 2., 3.).unwrap() - 0.05).abs() < 1e-6);
    let mut r = Relief::new([0., 2.], REACH);
    quad(&mut r, [0., 0., 8., 9.], 0.);
    quad(&mut r, [0., 3., 8., 3.1], 0.05);
    assert!(at(&r, 2., 3.).is_none());
}
