//! What stands under and round the opened canopies of petrol stations (fuel_canopies.rs): the
//! band round the roof, its ceiling and lamps, the columns on their islands, pumps, and at the
//! edge of the yard the price board, vents, tank covers and the air post. OpenStreetMap knows
//! the outline and often the lanes. The islands lie along the lanes that cross the canopy,
//! and along its longer side where none is mapped.
use super::{garden::stretched, *};
use crate::fuel_canopies::{Canopy, SLAB, stations};
type P2 = [f64; 2];

/// On one tile, besides the LIMIT of what stands in streets.
pub(super) const PIECES: usize = 900;
/// Between two rows of islands: a car on each side and room to pass.
const ROW: f64 = 7.2;
/// Half the length of the islands, and what lies between two in one row.
const LONG: f64 = 3.2;
const SHORT: f64 = 1.9;
const GAP: f64 = 3.4;
/// Half the width of an island, and what a lane's middle needs beside it.
const HALF: f64 = 0.575;
const LANE: f64 = 1.75;

/// By the brand, as `livery` in props.wgsl counts them.
const SIGNS: [Model; 4] = [Model::FuelSignJiskra, Model::FuelSignSever, Model::FuelSignLipa, Model::FuelSignDalka];

/// The plane that one field of concrete or one island lies in, touching the highest ground below.
#[derive(Clone, Copy, Debug)]
struct Floor {
    middle: P2,
    height: f64,
    /// Rise to a metre of map x and y.
    fall: P2,
    /// Whether the ground is even enough to be cast over.
    even: bool,
}
impl Floor {
    fn at(&self, p: P2) -> f64 {
        self.height + (p[0] - self.middle[0]) * self.fall[0] + (p[1] - self.middle[1]) * self.fall[1]
    }
    fn fit(points: &[[f64; 3]]) -> Option<Self> {
        if points.len() < 6 || points.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let n = points.len() as f64;
        let mean = points.iter().fold([0.; 3], |m, p| std::array::from_fn(|k| m[k] + p[k] / n));
        let mut s = [0.; 5];
        for p in points {
            let d: [f64; 3] = std::array::from_fn(|k| p[k] - mean[k]);
            for (sum, v) in s.iter_mut().zip([d[0] * d[0], d[0] * d[1], d[1] * d[1], d[0] * d[2], d[1] * d[2]]) {
                *sum += v;
            }
        }
        let det = s[0] * s[2] - s[1] * s[1];
        if det < 1e-3 {
            return None;
        }
        let fall = [(s[3] * s[2] - s[4] * s[1]) / det, (s[4] * s[0] - s[3] * s[1]) / det];
        let mut out = Self { middle: [mean[0], mean[1]], height: mean[2], fall, even: false };
        let over = points.iter().map(|p| p[2] - out.at([p[0], p[1]])).fold(0., f64::max);
        let under = points.iter().map(|p| out.at([p[0], p[1]]) - p[2]).fold(0., f64::max);
        out.even = over < 0.045 && under < 0.07 && fall[0].hypot(fall[1]) < 0.09;
        // Just clear of the ground's own surface.
        out.height += over + 0.012;
        Some(out)
    }
}
/// A field of concrete: its place in the grid, its middle and the plane it lies in.
type Field = (usize, usize, P2, Floor);
/// Takes out the fields that do not meet their neighbours, the worst first, so that none lies
/// like a loose plate. `corner(i, j)` is where the grid's lines cross.
fn settle(cast: &mut Vec<Field>, corner: impl Fn(usize, usize) -> P2) {
    loop {
        let odd = |a: &Field, b: &Field| {
            let ends = match (b.0.abs_diff(a.0), b.1.abs_diff(a.1)) {
                (1, 0) => [corner(a.0.max(b.0), a.1), corner(a.0.max(b.0), a.1 + 1)],
                (0, 1) => [corner(a.0, a.1.max(b.1)), corner(a.0 + 1, a.1.max(b.1))],
                _ => return 0.,
            };
            let step = ends.iter().map(|p| (a.3.at(*p) - b.3.at(*p)).abs()).fold(0., f64::max);
            if step > 0.025 { 1. + step } else { 0. }
        };
        let worst = cast.iter().map(|a| cast.iter().map(|b| odd(a, b)).sum::<f64>()).enumerate().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        match worst {
            Some((k, sum)) if sum > 0. => cast.remove(k),
            _ => return,
        };
    }
}
/// One island: its middle, half its length.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Island {
    along: f64,
    across: f64,
    half: f64,
}
/// The canopy seen along its lanes.
#[derive(Clone, Debug)]
struct Plan {
    /// Along the lanes, and to the left of that.
    u: P2,
    v: P2,
    /// From and to, along and across.
    span: [[f64; 2]; 2],
    islands: Vec<Island>,
}
impl Plan {
    fn own(&self, p: P2) -> P2 {
        [p[0] * self.u[0] + p[1] * self.u[1], p[0] * self.v[0] + p[1] * self.v[1]]
    }
    fn map(&self, [a, b]: P2) -> P2 {
        [self.u[0] * a + self.v[0] * b, self.u[1] * a + self.v[1] * b]
    }
}
fn longest(ring: &[P2]) -> P2 {
    let side = |i: usize| {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        [b[0] - a[0], b[1] - a[1]]
    };
    let d = (0..ring.len()).map(side).fold([0., 0.], |m: P2, d| if d[0].hypot(d[1]) > m[0].hypot(m[1]) + 0.01 { d } else { m });
    let l = d[0].hypot(d[1]).max(1e-9);
    [d[0] / l, d[1] / l]
}
/// Where the islands go. `lanes` are the mapped ways, `free` says whether one may stand there.
fn plan(ring: &[P2], lanes: &[&[P2]], free: impl Fn(P2) -> bool) -> Plan {
    let long = longest(ring);
    // Metres of lane under the roof along its longer side, and across it.
    let mut ways = [0., 0.];
    let mut under = Vec::new();
    for w in lanes.iter().flat_map(|l| l.windows(2)) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = d[0].hypot(d[1]);
        let turn = (d[0] * long[0] + d[1] * long[1]).abs() / l.max(1e-9);
        for k in 0..l.ceil() as usize {
            let t = (k as f64 + 0.5) / l.ceil();
            let p = [w[0][0] + d[0] * t, w[0][1] + d[1] * t];
            if crate::bounded::in_ring(ring, p[0], p[1]) {
                under.push(p);
                if turn > 0.75 {
                    ways[0] += 1.;
                } else if turn < 0.35 {
                    ways[1] += 1.;
                }
            }
        }
    }
    let u = if ways[1] > ways[0] { [-long[1], long[0]] } else { long };
    let mut out = Plan { u, v: [-u[1], u[0]], span: [[f64::INFINITY, f64::NEG_INFINITY]; 2], islands: Vec::new() };
    for p in ring {
        let q = out.own(*p);
        for k in 0..2 {
            out.span[k] = [out.span[k][0].min(q[k]), out.span[k][1].max(q[k])];
        }
    }
    let [deep, wide] = out.span.map(|s| s[1] - s[0]);
    let under = under.iter().map(|p| out.own(*p)).collect::<Vec<_>>();
    // Islands in one row, all long or a single short one.
    let half = if deep >= 2. * LONG + 0.8 { LONG } else { SHORT };
    let many = if half == LONG { (((deep - 0.8 + GAP) / (2. * LONG + GAP)) as usize).clamp(1, 4) } else { 1 };
    let row = |across: f64| {
        (0..many).filter_map(|k| {
            let along = (out.span[0][0] + out.span[0][1]) / 2. + (k as f64 - (many as f64 - 1.) / 2.) * (2. * half + GAP);
            let island = Island { along, across, half };
            let fits = (-4..=4).all(|i| {
                [-HALF, HALF].iter().all(|w| {
                    let p = out.map([along + f64::from(i) / 4. * half, across + w]);
                    crate::bounded::in_ring(ring, p[0], p[1]) && free(p)
                })
            });
            let clear = under.iter().all(|q| (q[1] - across).abs() > HALF + LANE || (q[0] - along).abs() > half + 0.6);
            (fits && clear).then_some(island)
        }).collect::<Vec<_>>()
    };
    if deep < 2. * SHORT + 0.5 || wide < 2. * HALF + 0.6 {
        return out;
    }
    // Of the ways to share the width, the one that keeps most islands clear of the lanes.
    let usual = (wide / ROW).round().clamp(1., 7.);
    let mut best = (0., Vec::new());
    for rows in [usual, usual - 1., usual + 1.] {
        let pitch = wide / rows;
        if rows < 1. || rows > 1. && pitch < 5.6 {
            continue;
        }
        for shift in 0..9 {
            let off = f64::from((shift + 1) / 2) * if shift % 2 == 0 { 0.5 } else { -0.5 };
            if off.abs() > pitch / 2. - HALF - 0.4 {
                continue;
            }
            let islands = (0..rows as usize).flat_map(|k| row(out.span[1][0] + (k as f64 + 0.5) * pitch + off)).collect::<Vec<_>>();
            let score = islands.len() as f64 - 0.06 * off.abs() - 0.1 * (rows - usual).abs();
            if !islands.is_empty() && score > best.0 {
                best = (score, islands);
            }
        }
    }
    out.islands = best.1;
    out
}
/// The stretches of a line across the ring, at `b` in the frame of `u` and `v`.
fn stretches(ring: &[P2], b: f64) -> Vec<[f64; 2]> {
    let mut hits = (0..ring.len()).filter_map(|i| {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        ((p[1] > b) != (q[1] > b)).then(|| p[0] + (q[0] - p[0]) * (b - p[1]) / (q[1] - p[1]))
    }).collect::<Vec<_>>();
    hits.sort_by(f64::total_cmp);
    hits.chunks_exact(2).map(|h| [h[0], h[1]]).collect()
}
/// Strips of ceiling in the frame of the ring: from and to along it, the middle across, and
/// whether a whole metre fits or a single plank.
fn ceiling(ring: &[P2]) -> Vec<([f64; 2], f64, bool)> {
    const EDGE: f64 = 0.195;
    let low = ring.iter().fold(f64::INFINITY, |m, p| m.min(p[1])) + EDGE;
    let high = ring.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p[1])) - EDGE;
    let common = |from: f64, to: f64| {
        let lines = [from + 0.01, (from + to) / 2., to - 0.01].map(|b| stretches(ring, b));
        let n = lines[0].len();
        if lines.iter().any(|l| l.len() != n) {
            return None;
        }
        let mut skew = 0f64;
        let out = (0..n).map(|k| {
            let lo = lines.iter().map(|l| l[k][0]).fold(f64::NEG_INFINITY, f64::max);
            let hi = lines.iter().map(|l| l[k][1]).fold(f64::INFINITY, f64::min);
            skew = lines.iter().fold(skew, |s, l| s.max(lo - l[k][0]).max(l[k][1] - hi));
            [lo + EDGE, hi - EDGE]
        }).filter(|s| s[1] - s[0] > 0.2).collect::<Vec<_>>();
        Some((out, skew))
    };
    let mut out = Vec::new();
    let mut b = low;
    while b < high - 0.05 {
        if b + 1. <= high + 1e-6 && let Some((s, skew)) = common(b, b + 1.) && skew < 0.12 {
            out.extend(s.into_iter().map(|s| (s, b + 0.5, true)));
            b += 1.;
            continue;
        }
        // The last plank laps over the one before.
        let from = b.min(high - 0.2);
        if let Some((s, _)) = common(from, from + 0.2) {
            out.extend(s.into_iter().map(|s| (s, from + 0.1, false)));
        }
        b += 0.2;
    }
    out
}
/// Angle of a piece whose own x runs along this.
fn along(d: P2) -> f64 {
    d[1].atan2(d[0])
}
/// Leaned to the floor's fall, still upright: only what lies flat takes this.
fn laid(p: P2, angle: f64, by: [f64; 3], floor: &Floor, over: f64) -> [f32; 16] {
    let mut m = stretched(p[0], p[1], floor.at(p) + over, angle, by);
    for k in [0, 8] {
        m[k + 1] = (f64::from(m[k]) * floor.fall[0] - f64::from(m[k + 2]) * floor.fall[1]) as f32;
    }
    m
}
/// Metres clear of every street that cars drive through, less than 0 on one.
fn off_streets(world: &World, p: P2) -> f64 {
    world.tiles[0].metadata.drive.iter().map(|d| away(&d.pts, p[0], p[1]) - d.width.unwrap_or(6.) / 2.).fold(f64::INFINITY, f64::min)
}
/// Off the ways through the yard, with this much to their middle.
fn off_lanes(world: &World, p: P2, by: f64) -> bool {
    world.tiles[0].metadata.walk.iter().all(|w| away(&w.pts, p[0], p[1]) > if w.hw == "service" { by } else { by.min(1.3) })
}
impl Placer<'_> {
    /// The canopies whose middle lies on this tile.
    fn canopies(&self) -> Vec<Canopy> {
        let t = &self.around.world.tiles[0].metadata;
        let [x0, y0, x1, y1] = t.r#box;
        t.canopies.iter().filter(|c| {
            let n = c.ring.len() as f64;
            let [x, y] = c.ring.iter().fold([0., 0.], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
            (x0..x1).contains(&x) && (y0..y1).contains(&y)
        }).cloned().collect()
    }
    /// Nothing else goes under the roofs, nor in the way of the pumps.
    pub(super) fn keep_stations_clear(&mut self) {
        let t = &self.around.world.tiles[0].metadata;
        for c in &t.canopies {
            let low = c.ring.iter().fold([f64::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
            let high = c.ring.iter().fold([f64::NEG_INFINITY; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
            let steps = [0, 1].map(|k| ((high[k] - low[k]) / 4.).ceil() as usize);
            for i in 0..=steps[0] {
                for j in 0..=steps[1] {
                    let p = [low[0] + i as f64 * 4., low[1] + j as f64 * 4.];
                    if c.holds(p) || c.edge(p) < 3. {
                        self.taken.push([p[0], p[1], 3.2]);
                    }
                }
            }
        }
    }
    pub(super) fn stations(&mut self, cancelled: &impl Fn() -> bool) -> Result<()> {
        let from = self.props.len();
        let all = self.canopies();
        for c in &all {
            ensure!(!cancelled(), "street props cancelled");
            self.canopy(c, from);
        }
        let mut done = Vec::new();
        for c in &all {
            if !done.contains(&c.station) {
                done.push(c.station);
                let group = all.iter().filter(|o| o.station == c.station).collect::<Vec<_>>();
                // The one with the longest side leads.
                let size = |c: &Canopy| c.ring.iter().map(|p| c.ring.iter().map(|q| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0., f64::max)).fold(0., f64::max);
                let lead = group.iter().copied().max_by(|a, b| size(a).total_cmp(&size(b)).then(b.way.cmp(a.way))).unwrap_or(c);
                self.yard(lead, &group, from);
            }
        }
        Ok(())
    }
    fn piece(&mut self, from: usize, model: Model, design: u16, matrix: [f32; 16]) -> bool {
        let room = self.props.len() - from < PIECES;
        if room {
            self.props.push(Prop { model, design, matrix });
        }
        room
    }
    fn block(&mut self, [x, y]: P2, z: f64, angle: f64, size: P2) {
        if self.solids.len() < SOLIDS {
            self.solids.push(Spot { kind: Kind::StreetProp, x, y, z, angle, size: Some(size), slope: None });
        }
    }
    /// One brand and one set of prices for a station.
    fn brand(station: usize) -> u16 {
        ((station as u32 + 7).wrapping_mul(0x9e37_79b1) >> 18) as u16 % 28
    }
    fn canopy(&mut self, c: &Canopy, from: usize) {
        let world = self.around.world;
        let t = &world.tiles[0].metadata;
        let ring = &c.ring;
        let [x0, y0, x1, y1] = t.r#box;
        // Past its edge the tile knows no ground.
        let known = |p: &P2| p[0] >= x0 && p[1] >= y0 && p[0] <= x1 && p[1] <= y1;
        let low = match c.foot(t.r#box) {
            Some(p) => world.ground(p[0], p[1]),
            None => ring.iter().map(|p| world.ground(p[0], p[1])).fold(f64::INFINITY, f64::min),
        };
        let height = t.buildings.iter().find(|b| b.id == c.way).and_then(|b| b.h).unwrap_or(4.5);
        let top = c.top.unwrap_or(low + height);
        if !top.is_finite() || ring.len() < 3 {
            return;
        }
        let look = Self::brand(c.station);
        let kiosks = t.buildings.iter().filter(|b| !b.part && b.id != c.way && !crate::fuel_canopies::opened(&b.id)).collect::<Vec<_>>();
        let free = |p: P2| !kiosks.iter().any(|b| crate::bounded::in_polygon(&b.rings, p[0], p[1])) && world.placement_raw(p[0], p[1], 0) == 0 && world.positive_deck_at(p[0], p[1]) != Some(true) && off_streets(world, p) > 0.4;
        let lanes = t.walk.iter().filter(|w| w.hw == "service").map(|w| w.pts.as_slice()).collect::<Vec<_>>();
        let plan = plan(ring, &lanes, free);
        let [[a0, a1], [b0, b1]] = plan.span;
        let mut points = Vec::new();
        let steps = [((a1 - a0) / 1.5).ceil(), ((b1 - b0) / 1.5).ceil()];
        for i in 0..=steps[0] as usize {
            for j in 0..=steps[1] as usize {
                let p = plan.map([a0 + (a1 - a0) * i as f64 / steps[0], b0 + (b1 - b0) * j as f64 / steps[1]]);
                if known(&p) && (c.holds(p) || c.edge(p) < 0.05) {
                    points.push([p[0], p[1], world.ground(p[0], p[1])]);
                }
            }
        }
        let Some(floor) = Floor::fit(&points) else { return };
        let soffit = top - SLAB;
        // Too low for a car to pass: a roof over a store or a slope behind.
        if soffit - floor.height < 2.4 || soffit - floor.height > 9. {
            return;
        }
        // Concrete in fields of about four metres and a half, whole ones only.
        let fields = [((a1 - a0) / 4.5).ceil().max(1.), ((b1 - b0) / 4.5).ceil().max(1.)];
        let field = [(a1 - a0) / fields[0], (b1 - b0) / fields[1]];
        let free = |p: P2| !kiosks.iter().any(|b| crate::bounded::in_polygon(&b.rings, p[0], p[1])) && off_streets(world, p) > 0.;
        let mut cast = Vec::new();
        for i in 0..fields[0] as usize {
            for j in 0..fields[1] as usize {
                let at = |s: f64, q: f64| plan.map([a0 + (i as f64 + 0.5 + s * 0.49) * field[0], b0 + (j as f64 + 0.5 + q * 0.49) * field[1]]);
                let whole = (-2..=2).all(|s| (-2..=2).all(|q| { let p = at(f64::from(s) / 2., f64::from(q) / 2.); c.holds(p) && free(p) }));
                if !whole {
                    continue;
                }
                let points = (-3..=3).flat_map(|s| (-3..=3).map(move |q| [f64::from(s) / 3., f64::from(q) / 3.])).map(|[s, q]| at(s, q)).collect::<Vec<_>>();
                let bed = if points.iter().all(known) { Floor::fit(&points.iter().map(|p| [p[0], p[1], world.ground(p[0], p[1])]).collect::<Vec<_>>()) } else { Some(floor) };
                if let Some(bed) = bed.filter(|f| f.even) {
                    cast.push((i, j, at(0., 0.), bed));
                }
            }
        }
        settle(&mut cast, |i, j| plan.map([a0 + i as f64 * field[0], b0 + j as f64 * field[1]]));
        let turn = along(plan.u);
        for (i, j, p, bed) in &cast {
            self.piece(from, Model::FuelSlab, design(p[0], p[1]), laid(*p, turn, [field[0] / 4., 1., field[1] / 4.], bed, 0.));
            // The rain that blows in runs to a channel where the lanes enter.
            for (end, side) in [(0, -0.5), (fields[0] as usize - 1, 0.5)] {
                if *i == end {
                    let q = plan.map([a0 + (*i as f64 + 0.5 + side) * field[0] - side.signum() * 0.17, b0 + (*j as f64 + 0.5) * field[1]]);
                    self.piece(from, Model::FuelDrain, look, laid(q, along(plan.v), [field[1] / 4., 1., 1.], bed, 0.004));
                }
            }
        }
        // The band. The sides that face a street carry the name.
        let mut signs = 0;
        for i in 0..ring.len() {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            let d = [q[0] - p[0], q[1] - p[1]];
            let l = d[0].hypot(d[1]);
            if l < 0.05 {
                continue;
            }
            let d = [d[0] / l, d[1] / l];
            let n = (l / 2.4).round().max(1.);
            for k in 0..n as usize {
                let s = (k as f64 + 0.5) * l / n;
                self.piece(from, Model::FuelFascia, look, stretched(p[0] + d[0] * s, p[1] + d[1] * s, top, along(d), [l / n / 2.4, 1., 1.]));
            }
            let e = ring[(i + ring.len() - 1) % ring.len()];
            let before = [p[0] - e[0], p[1] - e[1]];
            if (before[0] * d[1] - before[1] * d[0]) / before[0].hypot(before[1]).max(1e-9) > 0.2 {
                self.piece(from, Model::FuelCorner, look, matrix(p[0], p[1], top, along(d)));
            }
            if l > 5. && signs < 4 {
                signs += 1;
                let model = SIGNS[usize::from(look % 4)];
                // To the right on long sides, as most stations have it.
                let s = if l > 14. { l - 3.4 } else { l / 2. };
                self.piece(from, model, look, matrix(p[0] + d[0] * s + d[1] * 0.082, p[1] + d[1] * s - d[0] * 0.082, top - 0.29, along(d)));
            }
        }
        // The ceiling runs along the longer side.
        let u = longest(ring);
        let v = [-u[1], u[0]];
        let own = ring.iter().map(|p| [p[0] * u[0] + p[1] * u[1], p[0] * v[0] + p[1] * v[1]]).collect::<Vec<_>>();
        for (s, b, whole) in ceiling(&own) {
            let n = ((s[1] - s[0]) / 6.).ceil();
            for k in 0..n as usize {
                let a = s[0] + (k as f64 + 0.5) * (s[1] - s[0]) / n;
                let m = stretched(u[0] * a + v[0] * b, u[1] * a + v[1] * b, soffit, along(v), [1., 1., (s[1] - s[0]) / n]);
                self.piece(from, if whole { Model::FuelSoffit } else { Model::FuelPlank }, look, m);
            }
        }
        // Lamps over the places where cars stand, else in one row down the middle.
        let mut lamps: Vec<P2> = Vec::new();
        let mut hang = |q: P2| {
            let p = plan.map(q);
            if c.holds(p) && c.edge(p) > 0.55 && lamps.iter().all(|o| (o[0] - p[0]).hypot(o[1] - p[1]) > 2.) {
                lamps.push(p);
            }
        };
        for i in &plan.islands {
            for side in [-2.3, 2.3] {
                for a in if i.half == LONG { vec![-2.2, 2.2] } else { vec![0.] } {
                    hang([i.along + a, i.across + side]);
                }
            }
        }
        if plan.islands.is_empty() {
            let n = ((a1 - a0) / 5.).ceil();
            (0..n as usize).for_each(|k| hang([a0 + (k as f64 + 0.5) * (a1 - a0) / n, (b0 + b1) / 2.]));
        }
        for p in lamps {
            self.piece(from, Model::FuelLamp, look, matrix(p[0], p[1], soffit, turn));
        }
        let s = &stations()[c.station];
        for (k, i) in plan.islands.iter().enumerate() {
            let at = |a: f64| plan.map([i.along + a, i.across]);
            let post = if i.half == LONG { 0. } else { -0.98 };
            let p = at(0.);
            let points = (-6..=6).flat_map(|a| [-HALF, 0., HALF].map(|b| plan.map([i.along + f64::from(a) / 6. * i.half, i.across + b]))).filter(known).map(|q| [q[0], q[1], world.ground(q[0], q[1])]).collect::<Vec<_>>();
            let floor = Floor::fit(&points).unwrap_or(floor);
            // Numbered across the yard, two sides to a pump.
            let numbered = |n: usize| look + 28 * n as u16;
            self.piece(from, if i.half == LONG { Model::FuelIsland } else { Model::FuelIslandShort }, look, laid(p, turn, [1.; 3], &floor, 0.));
            self.column(from, look, at(post), turn, &floor, soffit);
            let pumps: &[f64] = if i.half == LONG { &[-1.75, 1.75] } else { &[0.42] };
            for (n, a) in pumps.iter().enumerate() {
                let q = at(*a);
                // Where lorries or gas are mapped, the last island serves them.
                let other = (s.lpg || s.lorries) && k + 1 == plan.islands.len() && n + 1 == pumps.len();
                self.piece(from, if other { Model::FuelPumpTwo } else { Model::FuelPump }, numbered(k * pumps.len() + n), matrix(q[0], q[1], floor.at(q), turn));
                self.block(q, floor.at(q), turn, [0.64, 0.27]);
            }
            if i.half == LONG {
                let q = at(0.74);
                self.piece(from, Model::FuelBin, look, matrix(q[0], q[1], floor.at(q), turn));
            }
            for side in [-1., 1.] {
                let q = at(side * (i.half - 0.27));
                self.piece(from, Model::FuelGuard, look, matrix(q[0], q[1], floor.at(q) + 0.15, turn));
                self.block(q, floor.at(q), turn, [0.05, 0.45]);
            }
        }
        // A roof without islands still stands on something: near its corners, off the lanes.
        if plan.islands.is_empty() {
            let spots = (0..ring.len()).filter_map(|i| {
                let (e, p, q) = (ring[(i + ring.len() - 1) % ring.len()], ring[i], ring[(i + 1) % ring.len()]);
                let way = |o: P2| { let l = (o[0] - p[0]).hypot(o[1] - p[1]).max(1e-9); [(o[0] - p[0]) / l, (o[1] - p[1]) / l] };
                let (a, b) = (way(e), way(q));
                let into = [p[0] + (a[0] + b[0]) * 0.8, p[1] + (a[1] + b[1]) * 0.8];
                let square = (a[0] * b[0] + a[1] * b[1]).abs() < 0.7;
                (square && c.holds(into) && c.edge(into) > 0.4 && free(into)).then_some(into)
            }).collect::<Vec<_>>();
            for p in spots {
                let floor = Floor { middle: p, height: world.ground(p[0], p[1]), fall: [0., 0.], even: true };
                self.column(from, look, p, turn, &floor, soffit);
            }
        }
    }
    fn column(&mut self, from: usize, look: u16, p: P2, turn: f64, floor: &Floor, soffit: f64) {
        let foot = floor.at(p);
        let rest = soffit - 0.03 - foot - 3.;
        // Low roofs take a shorter column.
        let share = if rest < 0.05 { (soffit - 0.03 - foot) / 3. } else { 1. };
        self.piece(from, Model::FuelColumn, look, stretched(p[0], p[1], foot, turn, [1., share, 1.]));
        if rest >= 0.05 {
            self.piece(from, Model::FuelShaft, look, stretched(p[0], p[1], foot + 3., turn, [1., rest, 1.]));
        }
        self.block(p, foot, turn, [0.2, 0.2]);
    }
    /// The price board by the street, and at the edge of the yard what the tanks and tyres need.
    fn yard(&mut self, lead: &Canopy, group: &[&Canopy], from: usize) {
        let world = self.around.world;
        let t = &world.tiles[0].metadata;
        let [x0, y0, x1, y1] = t.r#box;
        let look = Self::brand(lead.station);
        let n = lead.ring.len() as f64;
        let middle = lead.ring.iter().fold([0., 0.], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
        let mut stood: Vec<[f64; 3]> = Vec::new();
        let fits = |s: &Self, stood: &[[f64; 3]], p: P2, r: f64, lane: f64, soft: bool| {
            p[0] > x0 + r && p[1] > y0 + r && p[0] < x1 - r && p[1] < y1 - r
                && t.canopies.iter().chain(group.iter().copied()).all(|c| !c.holds(p) && c.edge(p) > r + 0.5)
                && stood.iter().all(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > q[2] + r)
                && off_streets(world, p) > r + 0.5
                && off_lanes(world, p, lane + r)
                && s.around.free_of_pieces(p[0], p[1], r)
                && (0..8).all(|k| {
                    let (sin, cos) = (f64::from(k) * TAU / 8.).sin_cos();
                    let q = [p[0] + cos * r, p[1] + sin * r];
                    world.placement_raw(q[0], q[1], 0) == 0
                        && world.positive_deck_at(q[0], q[1]) == Some(false)
                        && world.water_at(q[0], q[1]) == Some(false)
                        && !world.pavement_fences_blocked(q[0], q[1], 0.2)
                        && (!soft || world.road_at(q[0], q[1]) == Some(false))
                        && (world.ground(q[0], q[1]) - world.ground(p[0], p[1])).abs() < 0.05 + 0.07 * r
                })
        };
        // The nearest street, and the place on it opposite the canopy.
        let mut best: Option<(f64, P2, P2, f64)> = None;
        for d in t.drive.iter().filter(|d| !d.bridge && !d.tunnel) {
            for w in d.pts.windows(2) {
                let v = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                let l = v[0].hypot(v[1]);
                if l < 0.5 {
                    continue;
                }
                let v = [v[0] / l, v[1] / l];
                let s = ((middle[0] - w[0][0]) * v[0] + (middle[1] - w[0][1]) * v[1]).clamp(0., l);
                let p = [w[0][0] + v[0] * s, w[0][1] + v[1] * s];
                let far = (p[0] - middle[0]).hypot(p[1] - middle[1]);
                if far < 60. && best.is_none_or(|b| far < b.0) {
                    best = Some((far, p, v, d.width.unwrap_or(6.) / 2.));
                }
            }
        }
        if let Some((_, p, v, half)) = best {
            let side = if (middle[0] - p[0]) * -v[1] + (middle[1] - p[1]) * v[0] > 0. { 1. } else { -1. };
            let n = [-v[1] * side, v[0] * side];
            // First on grass and pavement near the street, then anywhere on the yard's rim.
            let found = [true, false].into_iter().find_map(|soft| {
                (0..5).flat_map(|o| (0..26).map(move |k| (o, k))).find_map(|(o, k)| {
                    let out = half + 1.9 + f64::from(o) * 1.3;
                    let s = f64::from((k + 1) / 2) * 1.5 * if k % 2 == 0 { 1. } else { -1. };
                    let q = [p[0] + n[0] * out + v[0] * s, p[1] + n[1] * out + v[1] * s];
                    fits(self, &stood, q, 1.0, 1.9, soft).then_some(q)
                })
            });
            if let Some(q) = found {
                // Square to the street, so that both ways can read it.
                let turn = along(n);
                let z = world.ground(q[0], q[1]);
                self.piece(from, Model::FuelTotem, look, matrix(q[0], q[1], z, turn));
                // Its head carries the same name as the roof, on both sides.
                for (turn, side) in [(turn, 1.), (turn + TAU / 2., -1.)] {
                    let at = [q[0] + n[1] * 0.17 * side, q[1] - n[0] * 0.17 * side];
                    self.piece(from, SIGNS[usize::from(look % 4)], look, stretched(at[0], at[1], z + 5.65, turn, [0.6, 0.6, 1.]));
                }
                self.block(q, z, turn, [1.05, 0.42]);
                stood.push([q[0], q[1], 1.6]);
            }
        }
        let u = longest(&lead.ring);
        let reach = lead.ring.iter().map(|p| (p[0] - middle[0]).hypot(p[1] - middle[1])).fold(0., f64::max);
        let first = unit(middle[0], middle[1], 0xf0e1) * TAU;
        let search = |s: &Self, stood: &[[f64; 3]], r: f64, lane: f64, soft: bool| {
            (0..14).flat_map(|o| (0..24).map(move |k| (o, k))).map(|(o, k)| {
                let (sin, cos) = (first + f64::from(k) * TAU / 24.).sin_cos();
                let d = reach * 0.45 + 1.5 + f64::from(o) * 1.5;
                [middle[0] + cos * d, middle[1] + sin * d]
            }).find(|p| fits(s, stood, *p, r, lane, soft))
        };
        // The covers lie in the asphalt beside the canopy, where a tanker can draw up.
        if let Some(p) = search(self, &stood, 1.85, 0.6, false)
            && let Some(m) = self.sloped(p, [-u[1], u[0]], [1.75, 0.52])
        {
            let mut m = m;
            m[13] += 0.012;
            self.piece(from, Model::FuelFillers, look, m);
            stood.push([p[0], p[1], 2.]);
        }
        for (model, r, size) in [(Model::FuelVents, 0.85, [0.78, 0.24]), (Model::FuelAir, 0.6, [0.34, 0.28])] {
            let Some(p) = search(self, &stood, r, 1.6, true).or_else(|| search(self, &stood, r, 1.6, false)) else { continue };
            let to = [middle[0] - p[0], middle[1] - p[1]];
            // The front looks at the yard.
            let turn = to[0].atan2(-to[1]);
            let z = world.ground(p[0], p[1]);
            self.piece(from, model, look, matrix(p[0], p[1], z, turn));
            self.block(p, z, turn, size);
            stood.push([p[0], p[1], r + 0.4]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn boxed(l: f64, w: f64) -> Vec<P2> {
        // Turned, and out where the city's edge is.
        let (s, c) = 0.61f64.sin_cos();
        [[0., 0.], [l, 0.], [l, w], [0., w]].map(|[a, b]| [9120.3 + a * c - b * s, -4310.7 + a * s + b * c]).to_vec()
    }
    fn lane(ring: &[P2], from: P2, to: P2) -> Vec<P2> {
        let (o, x, y) = (ring[0], ring[1], ring[3]);
        [from, to].map(|[a, b]| [0, 1].map(|k| o[k] + (x[k] - o[k]) * a + (y[k] - o[k]) * b)).to_vec()
    }
    #[test]
    fn islands_lie_along_the_longer_side_or_the_mapped_lanes() {
        let ring = boxed(22., 9.);
        let long = longest(&ring);
        let bare = plan(&ring, &[], |_| true);
        assert!(!bare.islands.is_empty() && (bare.u[0] * long[0] + bare.u[1] * long[1]).abs() > 0.999);
        // A lane across the middle turns them, and none stands on it.
        let way = lane(&ring, [0.5, -1.], [0.5, 2.]);
        let crossed = plan(&ring, &[&way], |_| true);
        assert!(crossed.islands.len() >= 2 && (crossed.u[0] * long[0] + crossed.u[1] * long[1]).abs() < 0.001);
        for i in &crossed.islands {
            let p = crossed.map([i.along, i.across]);
            assert!(away(&way, p[0], p[1]) > HALF + LANE - 0.01);
        }
    }
    #[test]
    fn islands_stay_under_the_roof_and_apart() {
        for (l, w) in [(8.2, 5.3), (12.6, 9.), (22., 14.8), (33., 21.), (46.7, 12.5), (40.5, 2.4)] {
            let ring = boxed(l, w);
            let p = plan(&ring, &[], |_| true);
            assert_eq!(format!("{p:?}"), format!("{:?}", plan(&ring, &[], |_| true)));
            for (k, i) in p.islands.iter().enumerate() {
                for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    let q = p.map([i.along + a * i.half, i.across + b * HALF]);
                    assert!(crate::bounded::in_ring(&ring, q[0], q[1]), "{l} by {w}");
                }
                assert!(p.islands[..k].iter().all(|o| (o.across - i.across).abs() > 5. || (o.along - i.along).abs() > o.half + i.half + 3.));
            }
        }
        assert!(plan(&boxed(22., 9.), &[], |_| false).islands.is_empty());
    }
    #[test]
    fn the_ceiling_covers_the_roof_once() {
        for ring in [boxed(22., 9.), vec![[0., 0.], [20., 0.], [20., 6.], [9., 6.], [9., 14.], [0., 14.]], vec![[0., 0.], [18., 0.], [4., 11.]]] {
            let u = longest(&ring);
            let own = ring.iter().map(|p| [p[0] * u[0] + p[1] * u[1], -p[0] * u[1] + p[1] * u[0]]).collect::<Vec<_>>();
            let area = (0..own.len()).map(|i| { let (a, b) = (own[i], own[(i + 1) % own.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>().abs() / 2.;
            let laid = ceiling(&own).iter().map(|(s, _, whole)| (s[1] - s[0]) * if *whole { 1. } else { 0.2 }).sum::<f64>();
            assert!(laid < area && laid > area * 0.86, "{laid} of {area}");
        }
    }
    #[test]
    fn a_field_that_lies_askew_is_left_out() {
        let bed = |height: f64, fall: P2| Floor { middle: [0., 0.], height, fall, even: true };
        let mut cast: Vec<Field> = (0..6).map(|k| (k % 3, k / 3, [k as f64 % 3. * 4. + 2., (k / 3) as f64 * 4. + 2.], bed(5., [0.01, 0.]))).collect();
        cast[4].3 = bed(5.06, [0.01, 0.]);
        settle(&mut cast, |i, j| [i as f64 * 4., j as f64 * 4.]);
        assert_eq!(cast.iter().map(|c| (c.0, c.1)).collect::<Vec<_>>(), [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1)]);
    }
    #[test]
    fn a_floor_follows_its_ground() {
        let points = (0..5).flat_map(|i| (0..5).map(move |j| [f64::from(i) * 3. + 7000., f64::from(j) * 2. - 5000., 210. + f64::from(i) * 0.06 - f64::from(j) * 0.03])).collect::<Vec<_>>();
        let f = Floor::fit(&points).unwrap();
        assert!(f.even && points.iter().all(|p| (f.at([p[0], p[1]]) - p[2] - 0.012).abs() < 1e-6));
        let m = laid([7003., -4996.], 0.4, [1.; 3], &f, 0.);
        // A metre along the piece's own x rises as the ground does there.
        assert!((f64::from(m[1]) - (0.4f64.cos() * 0.02 - 0.4f64.sin() * 0.015)).abs() < 1e-6);
        let mut rough = points.clone();
        rough[12][2] += 0.3;
        assert!(!Floor::fit(&rough).unwrap().even);
    }
}
