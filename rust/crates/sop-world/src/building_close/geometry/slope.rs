//! How a front meets a pavement that falls along it. The wall is measured from the floor
//! of the house (building_shell/frontage.rs), so the pavement lies at or below nought and
//! follows `Wall::foot`. A street door reaches down to it, a shop has its own floor at its
//! door, and where the wall stands high enough the cellar gets windows.
use super::*;

/// Where authored heights land on the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Bend {
    #[default]
    None,
    /// Everything stands on a floor of its own.
    Floor(f64),
    /// A street door: what lies below its threshold moves by `drop`, its head stays where
    /// it is, and the jambs between them grow or shrink.
    Door { threshold: f64, knee: f64, drop: f64 },
}
impl Bend {
    pub fn up(self, y: f64) -> f64 {
        match self {
            Bend::None => y,
            Bend::Floor(floor) => y + floor,
            Bend::Door { threshold, drop, .. } if y <= threshold => y + drop,
            Bend::Door { threshold, knee, drop } if y < knee => threshold + drop + (y - threshold) * (knee - threshold - drop) / (knee - threshold),
            Bend::Door { .. } => y,
        }
    }
    pub fn down(self, y: f64) -> f64 {
        match self {
            Bend::None => y,
            Bend::Floor(floor) => y - floor,
            Bend::Door { threshold, drop, .. } if y <= threshold + drop => y - drop,
            Bend::Door { threshold, knee, drop } if y < knee => threshold + (y - threshold - drop) * (knee - threshold) / (knee - threshold - drop),
            Bend::Door { .. } => y,
        }
    }
    pub fn drop(self) -> f64 {
        match self {
            Bend::None => 0.,
            Bend::Floor(drop) | Bend::Door { drop, .. } => drop,
        }
    }
}
/// How far up the wall the dirt of a pavement below its floor is put right.
pub(super) const FOOT: f64 = 0.9;
/// The height by which bare wall gets its splashes and soot, where the pavement lies at
/// `foot`: from the pavement up to nought, and from there back to the wall's own.
pub(super) fn weathered(y: f64, foot: f64) -> f64 {
    if foot > -0.02 {
        y
    } else if y < 0. {
        y - foot
    } else {
        -foot + (FOOT + foot) * (y / FOOT)
    }
}
/// The deepest and the highest a street door may stand from the floor of its house.
const DOOR: [f64; 2] = [-1.9, 0.7];
/// A door's stone sill over the pavement. The pictures the doors come from have them some
/// 0.4 to 0.7 m up, with steps in front; in Prague the steps are inside the house.
const SILL: f64 = 0.03;
/// Whether a house has steps before its doors after all: some low houses and panel blocks.
pub(super) fn stoop(style: usize, size: f64, seed: f64) -> bool {
    // The wall's length, with 1024 for each storey and one more.
    (style == 3 || (1024. ..4096.).contains(&size)) && pick(seed, 0., 91.) < 0.25
}

/// What the ground does to one wall.
pub(super) struct Slope {
    /// Street doors by bay.
    pub doors: BTreeMap<usize, Bend>,
    /// Those of them on the pavement itself, with no steps.
    pub level: std::collections::BTreeSet<usize>,
    /// Openings of the cellar, in wall metres, with the bay they stand in.
    pub cellars: Vec<(usize, [f64; 4])>,
    /// Stretches where the wall below something begins at another height than nought.
    pub cuts: Vec<([f64; 2], f64)>,
}
/// The opening of a street door, in the metres of its bay.
pub(super) fn portal(layer: usize, bay: f64, ground: f64) -> Option<[f64; 4]> {
    let mw = bay.min(tables().f_street_width[layer]);
    let x = |v: f64| (bay - mw) * 0.5 + mw * v / 256.;
    tables().openings[layer].iter().find_map(|r| {
        let [b, t] = [r[3], r[1]].map(|v| (1. - v / 512.) * ground);
        (t - b > ground * 0.49 && b < ground * 0.22).then(|| [x(r[0]), b, x(r[2]), t])
    })
}
impl Slope {
    #[allow(clippy::too_many_arguments, reason = "the measured wall and what already stands on it")]
    pub fn new(w: &Wall, width: f64, bay: f64, bays: usize, ground: f64, seed: f64, fronts: &shopfront::Fronts, stoop: bool, busy: &[[f64; 2]], module: &impl Fn(usize, usize) -> usize) -> Self {
        let mut out = Self { doors: BTreeMap::new(), level: Default::default(), cellars: Vec::new(), cuts: fronts.floors.clone() };
        if w.foot.len() < 2 {
            return out;
        }
        for j in (0..bays).filter(|&j| !fronts.covers(j)) {
            let layer = module(j, 0);
            let start = j as f64 * bay;
            if !fits(w, layer, j, 0., ground, bay) {
                continue;
            }
            if let Some([l, b, r, t]) = portal(layer, bay, ground) {
                let middle = start + (l + r) * 0.5;
                let drop = if stoop {
                    w.pavement(middle, width).clamp(DOOR[0], DOOR[1])
                } else {
                    let high = [start + l, middle, start + r].map(|x| w.pavement(x, width)).into_iter().fold(f64::NEG_INFINITY, f64::max);
                    high.clamp(DOOR[0], DOOR[1]) + SILL - b
                };
                if drop.abs() > 0.03 && (drop > 0. || on_wall(w, middle, b + drop + 0.05)) {
                    out.doors.insert(j, Bend::Door { threshold: b, knee: (t - 0.75).max(b + drop.max(0.) + 0.6), drop });
                    if !stoop {
                        out.level.insert(j);
                    }
                    out.cuts.push(([start, start + bay], drop));
                }
                continue;
            }
            // The window above gives the cellar's its place. Where vents stand in the plinth, only
            // a proper window goes below them: two rows of vents look like a mistake.
            let vented = blocks::ground::holes(layer, bay, ground).iter().any(|o| o[3] < ground * 0.3);
            let Some(o) = blocks::ground::largest(layer, bay, ground) else { continue };
            let half = ((o[2] - o[0]) * 0.5).min(if pick(seed, 3., 71.) < 0.5 { 0.42 } else { 0.5 });
            let x = start + (o[0] + o[2]) * 0.5;
            let (l, r) = (x - half, x + half);
            let foot = [l, x, r].map(|x| w.pavement(x, width)).into_iter().fold(f64::NEG_INFINITY, f64::max);
            let top = -0.34;
            let b = (foot + 0.32).max(top - 1.45);
            // Low ones are a hand's breadth under the ledge and all of one size.
            let b = if top - b < 0.8 { b.max(top - 0.38) } else { b };
            if top - b < if vented { 0.8 } else { 0.3 } || half < 0.25 || busy.iter().any(|p| p[0] < r + 0.1 && p[1] > l - 0.1) || ![l, r].iter().all(|&x| on_wall(w, x, b - 0.1)) {
                continue;
            }
            out.cellars.push((j, [l, b, r, top]));
        }
        out
    }
    /// How a piece of the front moves: with the street door it frames, or not at all.
    pub fn bend_of(&self, points: &[P], bay: f64, ground: f64, module: &impl Fn(usize, usize) -> usize) -> Bend {
        let Some(p) = points.first().filter(|p| p.y < ground && !self.doors.is_empty()) else { return Bend::None };
        let j = (p.x / bay).max(0.) as usize;
        let Some((bend, [l, _, r, _])) = self.doors.get(&j).zip(portal(module(j, 0), bay, ground)) else { return Bend::None };
        let x = j as f64 * bay;
        let framing = points.iter().all(|p| p.x > x + l - 0.42 && p.x < x + r + 0.42 && p.y < ground);
        if framing { *bend } else { Bend::None }
    }
    /// The lowest that anything of the ground floor reaches.
    pub fn lowest(&self) -> f64 {
        self.cuts.iter().map(|c| c.1).fold(0., f64::min)
    }
    /// The bare wall under the ground floor between `x0` and `x1`, from `low` up.
    pub fn base(&self, [x0, x1]: V, low: f64) -> Vec<[f64; 4]> {
        let mut at = vec![x0, x1];
        for x in self.cuts.iter().flat_map(|c| c.0).chain(self.cellars.iter().flat_map(|c| [c.1[0], c.1[2]])) {
            if x > x0 + 1e-6 && x < x1 - 1e-6 {
                at.push(x);
            }
        }
        at.sort_by(f64::total_cmp);
        let mut out = Vec::<[f64; 4]>::new();
        for p in at.windows(2).filter(|p| p[1] - p[0] > 1e-6) {
            let x = (p[0] + p[1]) * 0.5;
            let within = |[a, b]: V| x > a && x < b;
            let top = self.cuts.iter().find(|c| within(c.0)).map_or(0., |c| c.1);
            let mut spans = vec![[low, top]];
            if let Some((_, o)) = self.cellars.iter().find(|c| within([c.1[0], c.1[2]])) {
                spans = vec![[low, o[1]], [o[3], top]];
            }
            for [b, t] in spans.into_iter().filter(|s| s[1] > s[0]) {
                match out.iter_mut().find(|o| (o[2] - p[0]).abs() < 1e-9 && o[1] == b && o[3] == t) {
                    Some(o) => o[2] = p[1],
                    None => out.push([p[0], b, p[1], t]),
                }
            }
        }
        out
    }
}
/// Pieces between `lo` and `hi` that a pavement of this height leaves by no more than two
/// centimetres: one on level ground or an even slope.
pub(super) fn even(lo: f64, hi: f64, foot: impl Fn(f64) -> f64) -> Vec<V> {
    let ends = paces(lo, hi).collect::<Vec<_>>();
    let mut out = Vec::new();
    let mut from = 0;
    while from < ends.len() {
        let a = ends[from][0];
        let fits = |to: usize| {
            let b = ends[to][1];
            let (p, q) = (foot(a), foot(b));
            ends[from..to].iter().all(|e| (foot(e[1]) - p - (q - p) * (e[1] - a) / (b - a)).abs() < 0.02)
        };
        let to = (from..ends.len()).take_while(|&to| fits(to)).last().unwrap_or(from);
        out.push([a, ends[to][1]]);
        from = to + 1;
    }
    out
}
#[test]
fn a_pavement_is_cut_only_where_it_bends() {
    assert_eq!(even(0., 24., |_| 1.), [[0., 24.]]);
    assert_eq!(even(2., 23.4, |x| x * 0.1).len(), 1);
    let bent = even(0., 20., |x| (x - 10.).max(0.) * 0.1);
    assert!((2..5).contains(&bent.len()) && bent[0][0] == 0. && bent[bent.len() - 1][1] == 20.);
    assert!(bent.windows(2).all(|p| p[0][1] == p[1][0]));
}
/// Pieces of at most a metre between `lo` and `hi`.
pub(super) fn paces(lo: f64, hi: f64) -> impl Iterator<Item = V> {
    let n = (hi - lo).ceil().max(1.) as usize;
    (0..n).map(move |i| [i, i + 1].map(|i| lo + (hi - lo) * i as f64 / n as f64))
}
#[test]
fn a_door_keeps_its_head_and_its_steps() {
    let door = Bend::Door { threshold: 0.5, knee: 3., drop: -1.2 };
    // Steps move whole, the head not at all, and nothing folds over.
    assert!((door.up(0.5) - door.up(0.) - 0.5).abs() < 1e-12 && door.up(0.) == -1.2);
    assert!(door.up(3.) == 3. && door.up(3.4) == 3.4);
    for bend in [door, Bend::Door { threshold: 0.6, knee: 2.6, drop: 0.7 }, Bend::Floor(-0.4), Bend::None] {
        let mut last = f64::NEG_INFINITY;
        for i in 0..80 {
            let y = f64::from(i) * 0.05;
            assert!((bend.down(bend.up(y)) - y).abs() < 1e-9 && bend.up(y) > last);
            last = bend.up(y);
        }
    }
}
#[test]
fn doors_stand_on_the_pavement() {
    let foot = |fall: f64| (0..=20).map(|i| (-fall * f64::from(i) / 20.) as f32).collect::<Vec<_>>();
    let (bay, bays, ground, seed) = (3., 8, tables().f_ground[0], 5.);
    let layer = tables().f_door[0];
    let corner = |x: f32, y: f32| InputVertex { vertex: Vertex { position: [x, y, 0.], normal: [0., 0., 1.], color: [0.5; 3], uv: [0.; 2] }, facade: [x, y, 24., 0.], sky: 1. };
    for fall in [0., 1.2] {
        let wall = Wall {
            id: 1, parents: vec![0, 1], links: Vec::new(), bounds: [[0., -3., 0.], [24., 9., 0.]], normal: [0., 0., 1.], shops: Vec::new(), plaques: Vec::new(), foot: foot(fall),
            input: [[0., -3.], [24., 9.], [0., 9.], [0., -3.], [24., -3.], [24., 9.]].map(|p| corner(p[0], p[1])).to_vec(),
        };
        let [l, b, r, t] = portal(layer, bay, ground).unwrap();
        for stoop in [false, true] {
            let s = Slope::new(&wall, 24., bay, bays, ground, seed, &Default::default(), stoop, &[], &|_, _| layer);
            assert_eq!(s.level.len(), if stoop { 0 } else { bays });
            for j in 0..bays {
                let bend = s.doors.get(&j).copied().unwrap_or_default();
                let sill = bend.up(b);
                let pave = [l, (l + r) * 0.5, r].map(|x| wall.pavement(j as f64 * bay + x, 24.));
                if stoop {
                    assert!((sill - b - pave[1]).abs() < 0.031);
                } else {
                    assert!(pave.iter().all(|p| (0.029..0.15).contains(&(sill - p))), "{sill} {pave:?}");
                }
                assert_eq!(bend.up(t), t);
            }
        }
    }
    let kept = |style, size| (0..997).filter(|&s| super::slope::stoop(style, size, f64::from(s))).count();
    assert_eq!(kept(0, 5. * 1024. + 20.), 0);
    assert!((100..400).contains(&kept(0, 3. * 1024. + 20.)));
}
#[test]
fn the_wall_under_a_front_leaves_room_for_what_stands_in_it() {
    let slope = Slope {
        doors: BTreeMap::new(),
        level: Default::default(),
        cellars: vec![(1, [3.5, -1.2, 4.5, -0.3])],
        cuts: vec![([0., 3.], -0.8), ([6., 9.], 0.2)],
    };
    let area = |r: &[[f64; 4]]| r.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum::<f64>();
    let all = slope.base([0., 9.], -2.);
    assert!((area(&all) - (3. * 1.2 + 3. * 2. - 0.9 + 3. * 2.2)).abs() < 1e-9, "{all:?}");
    assert_eq!(slope.base([0., 2.], -2.), [[0., -2., 2., -0.8]]);
    assert_eq!(slope.lowest(), -0.8);
    assert_eq!(paces(0., 2.5).count(), 3);
}
