//! Where weeds come up through the paving: the joint between kerb and gutter
//! and the foot of house walls. Listed once per tile; the grass cells near the
//! player plant them (`street_vegetation::grass`).
use super::cues::{Cues, STEP};
type Point = [f64; 2];

pub const LIMIT: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weed {
    pub at: [f32; 2],
    /// Unit vector out of the joint, into the open.
    pub away: [f32; 2],
    /// 0..1, from a few blades to a tuft.
    pub size: f32,
}
fn hash(x: f64, y: f64, salt: f64) -> f64 {
    let v = (x * 127.1 + y * 311.7 + salt * 74.7).sin() * 43758.5453;
    v - v.floor()
}
fn noise(p: Point, spacing: f64, salt: f64) -> f64 {
    let [i, j] = p.map(|v| (v / spacing).floor());
    let [u, v] = [p[0] / spacing - i, p[1] / spacing - j].map(|t| t * t * (3. - 2. * t));
    let at = |a: f64, b: f64| hash(i + a, j + b, salt);
    let row = |b: f64| at(0., b) * (1. - u) + at(1., b) * u;
    row(0.) * (1. - v) + row(1.) * v
}
/// Weeds along one edge. `open` says which side of the joint a point is on:
/// `Some(true)` in the open, `Some(false)` on the kerb or in the wall.
pub(super) fn along(out: &mut Vec<Weed>, a: Point, b: Point, wall: bool, open: impl Fn(Point) -> Option<bool>) -> anyhow::Result<()> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    if !(0.3..1e4).contains(&l) {
        return Ok(());
    }
    let (dx, dy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
    for k in 0..(l / 0.4) as usize {
        if out.len() == LIMIT {
            break;
        }
        let s = (k as f64 + 0.5) * 0.4;
        let p = [a[0] + dx * s, a[1] + dy * s];
        // Some streets are swept and sprayed, others left alone.
        let left_alone = noise(p, 230., 1.) * 0.9 + 0.35;
        let patch = ((noise(p, 7., 2.) - 0.45) * 2.4).clamp(0., 1.);
        let [x, y] = p.map(|v| (v * 20.).round());
        if hash(x, y, 3.) >= patch * left_alone * if wall { 0.45 } else { 0.7 } {
            continue;
        }
        let side = |d: f64| [p[0] - dy * d, p[1] + dx * d];
        let out_left = match (open(side(0.6)), open(side(-0.6))) {
            (Some(true), Some(false)) => 1.,
            (Some(false), Some(true)) => -1.,
            _ => continue,
        };
        let slip = (hash(x, y, 4.) - 0.5) * 0.3;
        let off = out_left * if wall { 0.05 } else { 0.015 };
        out.try_reserve(1)?;
        out.push(Weed {
            at: [p[0] + dx * slip - dy * off, p[1] + dy * slip + dx * off].map(|v| v as f32),
            away: [-dy * out_left, dx * out_left].map(|v| v as f32),
            size: (hash(x, y, 5.).powi(2) * (0.5 + 0.5 * patch)) as f32,
        });
    }
    Ok(())
}
impl Cues {
    pub(super) fn texel(corner: Point, n: usize, texels: &[u8], p: Point) -> Option<&[u8; 4]> {
        let [i, j] = [0, 1].map(|k| ((p[k] - corner[k]) / STEP).floor());
        let inside = |v: f64| v >= 0. && v < n as f64;
        (inside(i) && inside(j)).then(|| texels[(j as usize * n + i as usize) * 4..].first_chunk().unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weeds_keep_to_the_open_side_in_patches() {
        let mut out = Vec::new();
        along(&mut out, [0., 0.], [900., 0.], false, |p| Some(p[1] < 0.)).unwrap();
        assert!((60..1100).contains(&out.len()), "{}", out.len());
        assert!(out.iter().all(|w| w.at[1] < 0. && w.at[1] > -0.05 && w.away == [0., -1.] && (0. ..=1.).contains(&w.size)));
        // Clumped: some stretches of 10 m have none, some have many.
        let count = |k: usize| out.iter().filter(|w| (w.at[0] / 10.) as usize == k).count();
        assert!((0..90).any(|k| count(k) == 0) && (0..90).any(|k| count(k) > 5));
        let mut again = Vec::new();
        along(&mut again, [0., 0.], [900., 0.], false, |p| Some(p[1] < 0.)).unwrap();
        assert_eq!(out, again);
        let mut between = Vec::new();
        along(&mut between, [0., 0.], [900., 0.], true, |_| Some(false)).unwrap();
        assert!(between.is_empty());
    }
}
