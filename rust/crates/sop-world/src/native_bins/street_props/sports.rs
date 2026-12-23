//! What stands on pitches and courts: goals, hoops, nets, the fences round courts and the
//! nets behind goals. The lines the map paints on a pitch (pipeline/sports.py) say which game
//! is played there and which way, so everything stands where its rules put it. What only an
//! outline is painted for goes by its size and its ground.
use super::{garden::stretched, *};
type P2 = [f64; 2];

/// Besides the LIMIT of what stands in streets.
pub(super) const PIECES: usize = 420;
const FENCE: f64 = 3.;
const CATCH: f64 = 8.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Game {
    Football,
    /// Handball or five-a-side, forty by twenty.
    Hall,
    /// A small pitch of whatever ground, with goals.
    Kickabout,
    Basketball,
    /// Asphalt or plastic without markings of its own: goals with hoops over them.
    Estate,
    Tennis,
    Volleyball,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Court {
    game: Game,
    pub(super) middle: P2,
    /// Along the long side.
    pub(super) along: P2,
    pub(super) long: f64,
    pub(super) short: f64,
}
impl Court {
    fn at(&self, u: f64, v: f64) -> P2 {
        let [x, y] = self.along;
        [self.middle[0] + x * u - y * v, self.middle[1] + y * u + x * v]
    }
    /// The place in the court's own axes.
    fn own(&self, p: P2) -> P2 {
        let (dx, dy) = (p[0] - self.middle[0], p[1] - self.middle[1]);
        [dx * self.along[0] + dy * self.along[1], dy * self.along[0] - dx * self.along[1]]
    }
    /// How far the fence stands from the lines at the ends and along the sides.
    fn margin(&self) -> P2 {
        match self.game {
            Game::Tennis => [6., 3.6],
            Game::Basketball => [2.2, 1.6],
            _ => [1.8, 1.2],
        }
    }
}
/// A rectangle's middle, the direction of its long side, and its sides.
fn rectangle(line: &[P2]) -> Option<(P2, P2, f64, f64)> {
    if line.len() != 5 || (line[0][0] - line[4][0]).hypot(line[0][1] - line[4][1]) > 0.05 {
        return None;
    }
    let side = |i: usize| [line[i + 1][0] - line[i][0], line[i + 1][1] - line[i][1]];
    let (a, b, c) = (side(0), side(1), side(2));
    let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
    let square = (a[0] * b[0] + a[1] * b[1]).abs() < 0.05 * la * lb;
    if la.min(lb) < 4. || !square || (a[0] + c[0]).hypot(a[1] + c[1]) > 0.06 * la {
        return None;
    }
    let middle = [(line[0][0] + line[2][0]) / 2., (line[0][1] + line[2][1]) / 2.];
    Some(if la >= lb { (middle, [a[0] / la, a[1] / la], la, lb) } else { (middle, [b[0] / lb, b[1] / lb], lb, la) })
}
/// The game a rectangle is marked for, from the lines inside it. `ground` is the map's kind.
fn game(long: f64, short: f64, within: &[&Vec<P2>], ground: &str) -> Option<Game> {
    let count = |n: std::ops::RangeInclusive<usize>| within.iter().filter(|l| n.contains(&l.len())).count();
    let (straight, boxes, curves) = (count(2..=2), count(4..=4), count(16..=40));
    let hard = matches!(ground, "pitch_grey" | "pitch_blue" | "pitch_green" | "pitch_red" | "pitch_tartan");
    if boxes == 2 && curves >= 4 && (20. ..34.).contains(&long) {
        Some(Game::Basketball)
    } else if boxes >= 4 && curves >= 1 {
        Some(Game::Football)
    } else if curves >= 3 && (34. ..46.).contains(&long) {
        Some(Game::Hall)
    } else if straight == 5 && (21. ..29.).contains(&long) && (9. ..13.).contains(&short) {
        Some(Game::Tennis)
    } else if straight == 3 && (16. ..20.5).contains(&long) {
        Some(Game::Volleyball)
    } else if straight == 1 && long >= 24. {
        Some(if hard { Game::Estate } else { Game::Kickabout })
    } else if !within.is_empty() {
        None
    } else if ground == "pitch_sand" {
        ((13. ..30.).contains(&long) && (6. ..17.).contains(&short)).then_some(Game::Volleyball)
    } else if ground == "pitch_clay" {
        ((13. ..21.).contains(&long) && (6. ..13.).contains(&short)).then_some(Game::Volleyball)
    } else if hard {
        ((16. ..48.).contains(&long) && (8.5..27.).contains(&short)).then_some(Game::Estate)
    } else {
        ((22. ..80.).contains(&long) && (12. ..50.).contains(&short)).then_some(Game::Kickabout)
    }
}
pub(super) fn inside(p: P2, rings: &[Vec<P2>]) -> bool {
    rings.iter().fold(false, |odd, r| {
        (0..r.len()).fold(odd, |odd, i| {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            odd ^ ((a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0])
        })
    })
}
pub(super) fn courts(t: &crate::TileMetadata) -> Vec<Court> {
    let mut out = Vec::<Court>::new();
    for line in &t.marks {
        let Some((middle, along, long, short)) = rectangle(line) else { continue };
        let mut c = Court { game: Game::Tennis, middle, along, long, short };
        let within = t.marks.iter().filter(|l| !std::ptr::eq(*l, line) && l.iter().all(|p| {
            let [u, v] = c.own(*p);
            u.abs() < long / 2. + 0.3 && v.abs() < short / 2. + 0.3
        })).collect::<Vec<_>>();
        let ground = t.areas.iter().filter(|(k, _)| k.starts_with("pitch")).find(|(_, all)| all.iter().any(|p| inside(middle, p))).map_or("", |(k, _)| k.as_str());
        let Some(game) = game(long, short, &within, ground) else { continue };
        c.game = game;
        if !out.iter().any(|o| (o.middle[0] - middle[0]).hypot(o.middle[1] - middle[1]) < 3.) {
            out.push(c);
        }
    }
    out
}

impl Placer<'_> {
    /// Free ground here: no road, wall, tree or lamp, and not over the tile's edge.
    pub(super) fn field(&self, [x, y]: P2, r: f64) -> bool {
        let (w, b) = (self.around.world, self.around.world.tiles[0].metadata.r#box);
        x > b[0] + 0.5 && y > b[1] + 0.5 && x < b[2] - 0.5 && y < b[3] - 0.5
            && w.road_at(x, y) == Some(false)
            && w.placement_raw(x, y, 0) == 0
            && w.water_at(x, y) == Some(false)
            && self.around.free_of_pieces(x, y, r)
    }
    fn stand(&mut self, model: Model, [x, y]: P2, angle: f64, by: [f64; 3], from: usize) -> bool {
        if self.props.len() - from >= PIECES {
            return false;
        }
        let z = self.around.world.ground(x, y);
        self.props.push(Prop { model, design: design(x, y), matrix: stretched(x, y, z - 0.01, angle, by) });
        true
    }
    /// A bay of fence `wide` metres long: its foot follows the ground from one post to the next.
    fn bay(&mut self, model: Model, [x, y]: P2, angle: f64, [wide, own]: P2, from: usize) -> bool {
        if !self.stand(model, [x, y], angle, [wide / own, 1., 1.], from) {
            return false;
        }
        let half = [angle.cos() * wide / 2., angle.sin() * wide / 2.];
        let ground = |k: f64| self.around.world.ground(x + half[0] * k, y + half[1] * k);
        let (l, r) = (ground(-1.), ground(1.));
        if let (Some(p), true) = (self.props.last_mut(), (r - l).is_finite()) {
            p.matrix[1] = ((r - l) / own) as f32;
            p.matrix[13] = ((l + r) / 2. - 0.01) as f32;
        }
        true
    }
    /// The gardens' things and the planting keep off the pitches.
    pub(super) fn keep_courts_clear(&mut self) {
        let courts = courts(&self.around.world.tiles[0].metadata);
        self.taken.extend(courts.iter().map(|c| [c.middle[0], c.middle[1], c.long.hypot(c.short) / 2.]));
    }
    pub(super) fn sports(&mut self) {
        let t = &self.around.world.tiles[0].metadata;
        let all = courts(t);
        let from = self.props.len();
        for c in &all {
            let [mx, my] = c.middle;
            let draw = |salt| unit(mx, my, salt);
            let facing = |d: P2| d[0].atan2(-d[1]);
            for end in [-1., 1.] {
                // The way a goal at this end looks.
                let look = facing([-c.along[0] * end, -c.along[1] * end]);
                let goal = c.at(end * c.long / 2., 0.);
                let hoop = c.at(end * (c.long / 2. - 1.575), 0.);
                match c.game {
                    Game::Football => {
                        let by = if c.long > 85. { [1.; 3] } else { [0.68, 0.82, 0.8] };
                        if self.field(goal, 0.3) {
                            self.stand(Model::GoalFull, goal, look, by, from);
                        }
                        self.catch(c, end, from);
                    }
                    Game::Hall | Game::Kickabout | Game::Estate if self.field(goal, 0.3) => {
                        let u = draw(0x90a1);
                        let model = match c.game {
                            Game::Estate if u < 0.6 => Model::GoalHoop,
                            Game::Kickabout if u < 0.45 => Model::GoalBare,
                            _ if unit(goal[0], goal[1], 0x90a2) < 0.3 => Model::GoalTorn,
                            _ => Model::GoalBanded,
                        };
                        // On marked courts the bar is over the line; elsewhere the goal stands in a little.
                        let marked = if c.game == Game::Hall { 0. } else { 1.2 };
                        self.stand(model, c.at(end * (c.long / 2. - marked), 0.), look, [1.; 3], from);
                    }
                    Game::Basketball if self.field(hoop, 0.3) => {
                        self.stand(if draw(0x90a3) < 0.5 { Model::HoopPost } else { Model::HoopChain }, hoop, look, [1.; 3], from);
                    }
                    _ => {}
                }
            }
            // A net runs across the middle.
            let across = c.along[1].atan2(c.along[0]) + TAU / 4.;
            match c.game {
                Game::Tennis if self.field(c.middle, 0.3) => {
                    self.stand(Model::TennisNet, c.middle, across, [1.; 3], from);
                    let side = if draw(0x90a4) < 0.5 { -1. } else { 1. };
                    let chair = c.at(0., side * (c.short / 2. + 1.75));
                    if draw(0x90a5) < 0.6 && self.field(chair, 0.6) {
                        self.stand(Model::UmpireChair, chair, facing([c.along[1] * side, -c.along[0] * side]), [1.; 3], from);
                    }
                }
                Game::Volleyball if self.field(c.middle, 0.3) => {
                    self.stand(Model::VolleyNet, c.middle, across, [((c.short + 1.) / 10.2).clamp(0.72, 1.05), 1., 1.], from);
                }
                Game::Football if c.long > 85. => {
                    let side = if draw(0x90a6) < 0.5 { -1. } else { 1. };
                    for k in [-9., 9.] {
                        let p = c.at(k, side * (c.short / 2. + 2.6));
                        if self.field(p, 2.2) && self.field(c.at(k, side * (c.short / 2. + 3.6)), 1.) {
                            self.stand(Model::Dugout, p, facing([c.along[1] * side, -c.along[0] * side]), [1.; 3], from);
                        }
                    }
                }
                _ => {}
            }
            let fenced = match c.game {
                Game::Tennis => 1.,
                Game::Estate => 0.7,
                Game::Basketball => 0.45,
                Game::Hall => 0.5,
                _ => 0.,
            };
            if draw(0x90a7) < fenced {
                self.court_fence(c, &all, from);
            }
        }
    }
    /// A net on posts behind a goal, as wide as three bays, with lights on the outer post.
    fn catch(&mut self, c: &Court, end: f64, from: usize) {
        let half = 1.5 * CATCH;
        let out = end * (c.long / 2. + 4.5);
        let clear = (-6..=6).all(|k| self.field(c.at(out, f64::from(k) * 2.), 0.4));
        let ground = [-1., 0., 1.].map(|k| {
            let [x, y] = c.at(out, k * half);
            self.around.world.ground(x, y)
        });
        if !clear || ground.iter().any(|g| (g - ground[1]).abs() > 0.8) {
            return;
        }
        let angle = (-c.along[0] * end).atan2(c.along[1] * end);
        let (dx, dy) = (angle.cos(), angle.sin());
        let [x, y] = c.at(out, 0.);
        for k in 0..3 {
            let s = (f64::from(k) - 1.) * CATCH;
            self.bay(if k == 0 { Model::CatchNetLamp } else { Model::CatchNet }, [x + dx * s, y + dy * s], angle, [CATCH; 2], from);
        }
        self.stand(Model::CatchPost, [x + dx * half, y + dy * half], angle, [1.; 3], from);
    }
    /// Wire netting round a court or round several side by side, but where the map has a fence.
    fn court_fence(&mut self, c: &Court, all: &[Court], from: usize) {
        let t = &self.around.world.tiles[0].metadata;
        let sheets = c.game == Game::Tennis && unit((c.middle[0] / 90.).floor(), (c.middle[1] / 90.).floor(), 0x90b1) < 0.7;
        let [end, side] = c.margin();
        let (a, b) = (c.long / 2. + end, c.short / 2. + side);
        for (k, (start, stop)) in [([-a, -b], [a, -b]), ([a, -b], [a, b]), ([a, b], [-a, b]), ([-a, b], [-a, -b])].into_iter().enumerate() {
            let (p, q) = (c.at(start[0], start[1]), c.at(stop[0], stop[1]));
            let length = (q[0] - p[0]).hypot(q[1] - p[1]);
            let n = (length / FENCE).round().max(1.) as usize;
            let wide = length / n as f64;
            let d = [(q[0] - p[0]) / length, (q[1] - p[1]) / length];
            let angle = d[1].atan2(d[0]);
            let place = |s: f64| [p[0] + d[0] * s, p[1] + d[1] * s];
            // The way in is a bay left open, on the first long side.
            let gate = (k == 0).then_some(n / 3);
            let bays = (0..n).map(|i| {
                let at = place((i as f64 + 0.5) * wide);
                let ends = [i as f64 * wide + 0.1, (i as f64 + 1.) * wide - 0.1].map(place);
                let level = ends.map(|e| self.around.world.ground(e[0], e[1]));
                Some(i) != gate
                    && (level[0] - level[1]).abs() < 0.6
                    && [at, ends[0], ends[1]].iter().all(|e| self.field(*e, 0.15))
                    && !t.fences.iter().any(|f| away(&f.pts, at[0], at[1]) < 2.5)
                    && !all.iter().any(|o| {
                        let ([u, v], [e, s]) = (o.own(at), o.margin());
                        !std::ptr::eq(o, c) && u.abs() < o.long / 2. + e - 0.2 && v.abs() < o.short / 2. + s + 0.4
                    })
            }).collect::<Vec<_>>();
            let mut i = 0;
            while i < n {
                if !bays[i] {
                    i += 1;
                    continue;
                }
                let stop = (i..n).find(|&e| !bays[e]).unwrap_or(n);
                for bay in i..stop {
                    // Sheets hang at the ends of a court, behind the players.
                    let model = if sheets && k % 2 == 1 { Model::CourtFenceSheet } else { Model::CourtFence };
                    if !self.bay(model, place((bay as f64 + 0.5) * wide), angle, [wide, FENCE], from) {
                        return;
                    }
                }
                self.stand(Model::CourtPost, place(stop as f64 * wide), angle, [1.; 3], from);
                // One solid to two bays: `native_benches::stamp` takes nothing longer than nine
                // metres, and refuses all of a tile's furniture with it.
                for first in (i..stop).step_by(2) {
                    let count = (stop - first).min(2);
                    if self.solids.len() < SOLIDS {
                        let [x, y] = place((first as f64 + count as f64 / 2.) * wide);
                        let size = Some([count as f64 * wide / 2., 0.05]);
                        self.solids.push(Spot { kind: Kind::StreetProp, x, y, z: self.around.world.ground(x, y), angle, size, slope: None });
                    }
                }
                i = stop;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn lines(rect: [f64; 2], twos: usize, fours: usize, curves: (usize, usize)) -> (Vec<P2>, Vec<Vec<P2>>) {
        let [l, w] = rect.map(|v| v / 2.);
        let mut inner = vec![vec![[0., -w], [0., w]]; twos];
        inner.extend(vec![vec![[-l, -1.], [2. - l, -1.], [2. - l, 1.], [-l, 1.]]; fours]);
        inner.extend(vec![vec![[0., 0.]; curves.0]; curves.1]);
        (vec![[-l, -w], [l, -w], [l, w], [-l, w], [-l, -w]], inner)
    }
    #[test]
    fn painted_lines_name_the_game() {
        for (rect, twos, fours, curves, ground, wanted) in [
            ([28., 15.], 5, 2, (25, 5), "pitch_blue", Some(Game::Basketball)),
            ([105., 68.], 1, 4, (29, 1), "pitch", Some(Game::Football)),
            ([40., 20.], 1, 0, (20, 3), "pitch_green", Some(Game::Hall)),
            ([23.77, 10.97], 5, 0, (0, 0), "pitch_clay", Some(Game::Tennis)),
            ([18., 9.], 3, 0, (0, 0), "pitch_red", Some(Game::Volleyball)),
            ([16., 8.], 0, 0, (0, 0), "pitch_sand", Some(Game::Volleyball)),
            ([30., 16.], 0, 0, (0, 0), "pitch_grey", Some(Game::Estate)),
            ([45., 25.], 0, 0, (0, 0), "pitch", Some(Game::Kickabout)),
            ([9., 6.], 0, 0, (0, 0), "pitch_grey", None),
        ] {
            let (outline, inner) = lines(rect, twos, fours, curves);
            let (_, along, long, short) = rectangle(&outline).unwrap();
            assert_eq!((along, long, short), ([1., 0.], rect[0], rect[1]));
            assert_eq!(game(long, short, &inner.iter().collect::<Vec<_>>(), ground), wanted);
        }
        assert!(rectangle(&[[0., 0.], [9., 0.], [12., 7.], [3., 7.], [0., 0.]]).is_none(), "a slanted outline is no court");
    }
    #[test]
    fn a_place_on_a_court_is_found_again() {
        let c = Court { game: Game::Hall, middle: [3., -7.], along: [0.6, 0.8], long: 40., short: 20. };
        let [u, v] = c.own(c.at(11., -4.));
        assert!((u - 11.).abs() < 1e-9 && (v + 4.).abs() < 1e-9);
    }
}
