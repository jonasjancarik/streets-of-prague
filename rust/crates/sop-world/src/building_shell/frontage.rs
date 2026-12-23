//! Which walls of a house face a street, and where its ground floor stands on a slope.
//!
//! A house has one level: the pavement at the highest place along its street walls. From
//! there the wall runs on down to the pavement, so nothing in it is ever buried, and the
//! rows of windows meet round its corners. Shops and front doors belong to street walls.
use super::{placement::{Wall, ground, inside}, *};
type P2 = [f64; 2];

/// How far across its pavement a house may stand from the middle of its street.
const REACH: f64 = 26.;
/// The deepest a floor may stand over the pavement of another wall of the same house.
const RAISED: f64 = 1.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Side {
    /// A courtyard, a garden or a back lane.
    Back,
    /// By the edge of the tile, with nothing known of what lies in front.
    Unknown,
    /// 1 a quiet street, 2 a livelier one, 3 a main or a pedestrian street.
    Street(u8),
}
pub(super) struct Streets<'a> {
    lines: Vec<([P2; 2], u8)>,
    paved: Vec<&'a Polygon>,
    area: [f64; 4],
}
fn rank(hw: &str) -> u8 {
    match hw {
        "primary" | "secondary" | "tertiary" | "pedestrian" => 3,
        "living_street" | "unclassified" => 2,
        "residential" | "primary_link" | "secondary_link" | "tertiary_link" => 1,
        _ => 0,
    }
}
/// Where a ray from `a` to `b` meets `c`–`d`, as a part of its length.
pub(super) fn meet(a: P2, b: P2, c: P2, d: P2) -> Option<f64> {
    let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let det = r[0] * s[1] - r[1] * s[0];
    if det.abs() < 1e-9 {
        return None;
    }
    let q = [c[0] - a[0], c[1] - a[1]];
    let t = (q[0] * s[1] - q[1] * s[0]) / det;
    let u = (q[0] * r[1] - q[1] * r[0]) / det;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then_some(t)
}
impl<'a> Streets<'a> {
    pub(super) fn new(world: &'a World) -> Self {
        let Some(tile) = world.tiles.first().map(|t| &t.metadata) else {
            return Self { lines: Vec::new(), paved: Vec::new(), area: [0.; 4] };
        };
        let lines = tile
            .drive
            .iter()
            .chain(&tile.walk)
            .filter(|s| !s.tunnel && !s.bridge)
            .map(|s| (s, rank(&s.hw)))
            .filter(|(_, r)| *r > 0)
            .flat_map(|(s, r)| s.pts.windows(2).map(move |p| ([p[0], p[1]], r)))
            .collect();
        let paved = ["pavement", "pavement_asphalt"].iter().filter_map(|k| tile.roads.get(*k)).flatten().collect();
        Self { lines, paved, area: tile.r#box }
    }
    /// What lies in front of a wall.
    pub(super) fn side(&self, wall: &Wall, input: &Inputs, work: &mut u64) -> Result<Side> {
        let near = |k: f64, out: f64| {
            [wall.a[0] + (wall.b[0] - wall.a[0]) * k + wall.nx * out, -(wall.a[1] + (wall.b[1] - wall.a[1]) * k + wall.nz * out)]
        };
        let middle = near(0.5, 0.);
        let reach = REACH + wall.length * 0.5;
        charge(work, self.lines.len() as u64)?;
        let lines = self.lines.iter().filter(|([a, b], _)| {
            (0..2).all(|i| a[i].min(b[i]) < middle[i] + reach && a[i].max(b[i]) > middle[i] - reach)
        }).collect::<Vec<_>>();
        let (mut seen, mut best, mut paved, mut outside) = (0, 0, 0, 0);
        for k in [0.2, 0.5, 0.8] {
            let (from, to) = (near(k, 1.5), near(k, REACH));
            let step = near(k, 2.5);
            outside += usize::from((0..2).any(|i| step[i] < self.area[i] || step[i] > self.area[i + 2]));
            charge(work, lines.len() as u64)?;
            let hit = lines.iter().filter_map(|([a, b], r)| meet(from, to, *a, *b).map(|t| (t, *r))).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((t, r)) = hit {
                let end = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t];
                if !self.built_over(from, end, input, work)? {
                    seen += 1;
                    best = best.max(r);
                    continue;
                }
            }
            charge(work, self.paved.len() as u64)?;
            paved += usize::from(self.paved.iter().any(|p| inside(step, p)));
        }
        Ok(if seen >= 2 || seen == 1 && wall.length < 6. {
            Side::Street(best)
        } else if seen + paved >= 2 {
            Side::Street(1)
        } else if outside >= 2 {
            Side::Unknown
        } else {
            Side::Back
        })
    }
    /// Whether a house stands between a wall and its street.
    fn built_over(&self, a: P2, b: P2, input: &Inputs, work: &mut u64) -> Result<bool> {
        for s in &input.shapes {
            charge(work, 1)?;
            if s.part || s.minh > 2.5 || (0..2).any(|i| a[i].max(b[i]) < s.bounds[i] || a[i].min(b[i]) > s.bounds[i + 2]) {
                continue;
            }
            charge(work, s.rings.iter().map(Vec::len).sum::<usize>() as u64)?;
            if s.rings.iter().any(|r| (0..r.len()).any(|i| meet(a, b, r[i], r[(i + 1) % r.len()]).is_some())) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Heights of the ground half a metre in front of a wall, at even steps of at most a metre.
pub(super) fn foot(world: &World, wall: &Wall, [from, to]: P2) -> Result<Vec<f64>> {
    let n = (to - from).ceil().clamp(1., 128.) as usize;
    let t = [(wall.b[0] - wall.a[0]) / wall.length, (wall.b[1] - wall.a[1]) / wall.length];
    (0..=n)
        .map(|i| {
            // Clear of whatever adjoins at the corners.
            let s = (from + (to - from) * i as f64 / n as f64).clamp(from + 0.2, (to - 0.2).max(from + 0.2));
            ground(world, wall.a[0] + t[0] * s + wall.nx * 0.5, -(wall.a[1] + t[1] * s + wall.nz * 0.5))
        })
        .collect()
}
/// The highest pavement in front of a wall, but for a last tenth that may be a ramp or steps.
pub(super) fn highest(foot: &[f64]) -> f64 {
    let mut all = foot.to_vec();
    all.sort_by(f64::total_cmp);
    all.get((all.len() - 1) * 9 / 10).copied().unwrap_or(0.)
}
pub(super) struct Standing {
    pub side: Side,
    pub high: f64,
    /// Reaches down to the ground, with length enough to matter.
    pub grounded: bool,
}
/// The level each wall of one house measures from.
pub(super) fn levels(walls: &[Standing]) -> Vec<f64> {
    let highest = |keep: &dyn Fn(&Standing) -> bool| walls.iter().filter(|w| w.grounded && keep(w)).map(|w| w.high).fold(f64::NEG_INFINITY, f64::max);
    let mut house = highest(&|w| matches!(w.side, Side::Street(_)));
    if house == f64::NEG_INFINITY {
        house = highest(&|_| true);
    }
    walls
        .iter()
        .map(|w| {
            if house == f64::NEG_INFINITY {
                w.high
            } else if !w.grounded || (house - RAISED..=house + 0.25).contains(&w.high) {
                house
            } else {
                w.high
            }
        })
        .collect()
}
#[test]
fn a_house_on_a_slope_stands_on_its_highest_pavement() {
    let wall = |side, high| Standing { side, high, grounded: true };
    let street = Side::Street(1);
    // A corner house: the lower street, the upper one, a deep courtyard and a terrace.
    let walls = [wall(street, 0.4), wall(street, 1.2), wall(Side::Back, -2.), wall(Side::Back, 3.), Standing { side: Side::Back, high: 0., grounded: false }];
    assert_eq!(levels(&walls), [1.2, 1.2, -2., 3., 1.2]);
    assert_eq!(levels(&[wall(Side::Back, 0.2), wall(Side::Back, 0.5)]), [0.5, 0.5]);
    assert_eq!(highest(&[0., 1., 2., 3., 4., 5., 6., 7., 8., 9., 30.]), 9.);
}
#[test]
fn a_ray_meets_only_what_it_crosses() {
    assert_eq!(meet([0., 0.], [0., 10.], [-1., 4.], [1., 4.]), Some(0.4));
    assert_eq!(meet([0., 0.], [0., 10.], [1., 4.], [2., 4.]), None);
    assert_eq!(meet([0., 0.], [0., 10.], [0., 4.], [0., 6.]), None);
}
