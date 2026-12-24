//! Where weeds come up through the paving: the joint between kerb and gutter
//! and the foot of house walls. Listed once per tile; the grass cells near the
//! player plant them (`street_vegetation::grass`). The same list has the long grass that a
//! mower leaves standing along kerbs and paths, at fences and walls and round trees.
use super::cues::{Cues, STEP};
type Point = [f64; 2];

pub const LIMIT: usize = 4096;
/// With the grass along kerbs and paths, then also that at fences and walls, then all.
const EDGES: usize = LIMIT + 3072;
const FENCES: usize = EDGES + 2048;
const TRUNKS: usize = FENCES + 1024;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weed {
    pub at: [f32; 2],
    /// Unit vector out of the joint, into the open.
    pub away: [f32; 2],
    /// 0..1, from a few blades to a tuft, and twice the number of its `Stand`.
    pub size: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stand {
    /// Out of a joint. Where a lawn begins right there it is long grass, else a weed.
    Joint(f32),
    /// In a lawn, leaning out over its edge.
    Edge(f32),
    /// Beside a fence, if a lawn comes up to it.
    Fence(f32),
    /// Round a trunk of this radius in a lawn.
    Trunk(f32),
}
impl Weed {
    pub fn stand(&self) -> Stand {
        let size = self.size % 2.;
        match (self.size / 2.) as u32 {
            0 => Stand::Joint(size),
            1 => Stand::Edge(size),
            2 => Stand::Fence(size),
            _ => Stand::Trunk(size),
        }
    }
    fn push(out: &mut Vec<Self>, at: Point, away: Point, stand: Stand) -> anyhow::Result<()> {
        let (number, size) = match stand {
            Stand::Joint(v) => (0., v),
            Stand::Edge(v) => (2., v),
            Stand::Fence(v) => (4., v),
            Stand::Trunk(v) => (6., v),
        };
        out.try_reserve(1)?;
        out.push(Self { at: at.map(|v| v as f32), away: away.map(|v| v as f32), size: number + size.clamp(0., 1.9) });
        Ok(())
    }
}
/// Places every so often along a line, with a random number and how much is left standing
/// there: somebody trims here and there.
fn left(a: Point, b: Point, apart: f64, salt: f64, mut each: impl FnMut(Point, Point, f64, f64) -> anyhow::Result<()>) -> anyhow::Result<()> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    if !(0.3..1e4).contains(&l) {
        return Ok(());
    }
    let way = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    for k in 0..(l / apart) as usize {
        let [x, y] = [0, 1].map(|i| ((a[i] + way[i] * (k as f64 + 0.5) * apart) * 20.).round());
        let s = (k as f64 + 0.2 + 0.6 * hash(x, y, salt)) * apart;
        let p = [a[0] + way[0] * s, a[1] + way[1] * s];
        let much = ((noise(p, 6., salt) - 0.25) * 1.8).clamp(0., 1.);
        if hash(x, y, salt + 1.) < much {
            each(p, way, hash(x, y, salt + 2.), much)?;
        }
    }
    Ok(())
}
/// Along the edge of a lawn, `off` metres from the line, for `share` of its length.
pub(super) fn edge(out: &mut Vec<Weed>, a: Point, b: Point, off: f64, share: f64, lawn: impl Fn(Point) -> Option<bool>) -> anyhow::Result<()> {
    left(a, b, 0.4 / share, 40., |p, [dx, dy], random, much| {
        if out.len() >= EDGES {
            return Ok(());
        }
        let side = |d: f64| [p[0] - dy * d, p[1] + dx * d];
        let into = match (lawn(side(0.6)), lawn(side(-0.6))) {
            (Some(true), Some(false)) => 1.,
            (Some(false), Some(true)) => -1.,
            _ => return Ok(()),
        };
        Weed::push(out, side(into * (off + 0.06 * random)), [dy * into, -dx * into], Stand::Edge((random * much) as f32))
    })
}
/// Along both sides of a fence, or of a wall `half` metres thick on either side.
pub(super) fn fence(out: &mut Vec<Weed>, a: Point, b: Point, half: Option<f64>) -> anyhow::Result<()> {
    for side in [1., -1.] {
        left(a, b, if half.is_some() { 0.6 } else { 0.4 }, 50. + side, |p, [dx, dy], random, much| {
            if out.len() >= FENCES {
                return Ok(());
            }
            let away = [-dy * side, dx * side];
            let d = half.map_or(0.03 + 0.07 * random, |half| half + 0.02);
            let size = (random * much) as f32;
            Weed::push(out, [p[0] + away[0] * d, p[1] + away[1] * d], away, if half.is_some() { Stand::Joint(size) } else { Stand::Fence(size) })
        })?;
    }
    Ok(())
}
impl Cues {
    /// Trees with these crowns; they are placed after the bake.
    pub(super) fn trunks(&mut self, list: impl Iterator<Item = (Point, f64)>) -> anyhow::Result<()> {
        for (p, crown) in list {
            if self.weeds.len() >= TRUNKS {
                break;
            }
            // The foot of the trunk as `street_vegetation::roots` draws it.
            Weed::push(&mut self.weeds, p, [0.; 2], Stand::Trunk((crown * 0.045 + 0.06).clamp(0.08, 0.5) as f32))?;
        }
        self.weeds.shrink_to_fit();
        Ok(())
    }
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
    #[test]
    fn long_grass_stands_on_the_lawn_side_of_an_edge_and_on_both_of_a_fence() {
        let mut out = Vec::new();
        edge(&mut out, [0., 0.], [300., 0.], 0.3, 1., |p| Some(p[1] > 0.)).unwrap();
        assert!((60..700).contains(&out.len()), "{}", out.len());
        assert!(out.iter().all(|w| (0.3..=0.36001).contains(&w.at[1]) && w.away == [0., -1.] && matches!(w.stand(), Stand::Edge(s) if s <= 1.)));
        let mut none = Vec::new();
        edge(&mut none, [0., 0.], [300., 0.], 0.3, 1., |_| Some(true)).unwrap();
        assert!(none.is_empty());
        fence(&mut none, [0., 0.], [100., 0.], None).unwrap();
        assert!([1., -1.].iter().all(|s| none.iter().any(|w| w.at[1] * s > 0. && w.away[1] == *s)));
        assert!(none.iter().all(|w| matches!(w.stand(), Stand::Fence(_))));
        none.clear();
        fence(&mut none, [0., 0.], [100., 0.], Some(0.15)).unwrap();
        assert!(!none.is_empty() && none.iter().all(|w| w.at[1].abs() > 0.16 && matches!(w.stand(), Stand::Joint(_))));
        let trunk = Weed { at: [0.; 2], away: [0.; 2], size: 6.25 };
        assert_eq!(trunk.stand(), Stand::Trunk(0.25));
    }
}
