//! The gardens of family houses. The sheds stand where the map has them; a greenhouse, a
//! trampoline, a pool, firewood, beds and washing are made up, a few to a street, on the grass
//! behind the house. The street fences are planned in villa_fences.rs.
use super::*;
use crate::villa_fences::{Part, Plot, Style};

struct Thing {
    model: Model,
    /// The pane or the water that goes with it.
    with: Option<Model>,
    chance: f64,
    radius: f64,
    solid: Option<[f64; 2]>,
    /// The least garden that has one, m².
    garden: f64,
}
const THINGS: [Thing; 6] = [
    Thing { model: Model::Greenhouse, with: Some(Model::GreenhouseGlass), chance: 0.14, radius: 1.9, solid: Some([1.55, 1.05]), garden: 350. },
    Thing { model: Model::Trampoline, with: None, chance: 0.12, radius: 1.9, solid: Some([1.3, 1.3]), garden: 350. },
    Thing { model: Model::Pool, with: Some(Model::PoolWater), chance: 0.12, radius: 2.2, solid: Some([1.6, 1.6]), garden: 450. },
    Thing { model: Model::GardenBeds, with: None, chance: 0.25, radius: 2.0, solid: None, garden: 300. },
    Thing { model: Model::Woodpile, with: None, chance: 0.22, radius: 1.2, solid: Some([1.05, 0.25]), garden: 250. },
    Thing { model: Model::Laundry, with: None, chance: 0.10, radius: 2.6, solid: None, garden: 300. },
];
/// How large the models are that stretch to the survey.
const SHED: [f64; 3] = [3.1, 2.3, 2.4];
const BAY: f64 = 2.6;

/// `matrix` with the model stretched along its own axes.
pub(super) fn stretched(x: f64, y: f64, z: f64, angle: f64, by: [f64; 3]) -> [f32; 16] {
    let mut m = matrix(x, y, z, angle);
    for (axis, k) in by.into_iter().enumerate() {
        for v in &mut m[axis * 4..axis * 4 + 3] {
            *v *= k as f32;
        }
    }
    m
}
fn middle(ring: &[[f64; 2]]) -> [f64; 2] {
    let n = ring.len().max(1) as f64;
    [ring.iter().map(|p| p[0]).sum::<f64>() / n, ring.iter().map(|p| p[1]).sum::<f64>() / n]
}
fn area(ring: &[[f64; 2]]) -> f64 {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>().abs() / 2.
}

impl Placer<'_> {
    pub(super) fn villas(&mut self) {
        let a = self.around;
        for p in &a.world.villa_fences {
            let level = p.level(|x, y| a.world.ground(x, y));
            if !level.is_finite() {
                continue;
            }
            let (dx, dy) = (p.b[0] - p.a[0], p.b[1] - p.a[1]);
            let (length, angle) = (dx.hypot(dy), dy.atan2(dx));
            let (bay, post) = match p.style {
                Style::Brick => (Model::FenceBrick, Model::PostBrick),
                Style::Clinker => (Model::FenceClinker, Model::PostClinker),
                Style::Slim => (Model::FenceSlim, Model::PostSlim),
                Style::Bars => (Model::FenceBars, Model::PostBars),
                Style::Iron => (Model::FenceIron, Model::PostPlaster),
                Style::Stone => (Model::FenceStone, Model::PostStone),
                Style::Mesh => (Model::FenceMesh, Model::PostTube),
                Style::Frame => (Model::FenceFrame, Model::PostFrame),
                Style::Block => (Model::FenceBlock, Model::PostBlock),
            };
            let [gate, wicket] = match (p.style, p.iron) {
                (Style::Frame, _) => [Model::GateFrame, Model::WicketFrame],
                (Style::Block, _) => [Model::GatePlanks, Model::WicketPlanks],
                (_, true) => [Model::GateIron, Model::WicketIron],
                (_, false) => [Model::GateLaths, Model::WicketLaths],
            };
            let centre = [(p.a[0] + p.b[0]) / 2., (p.a[1] + p.b[1]) / 2.];
            let (model, [x, y], along) = match p.part {
                Part::Bay => (bay, p.a, length / BAY),
                Part::End => (post, p.a, 1.),
                Part::Gate => (gate, centre, 1.),
                Part::Wicket => (wicket, centre, 1.),
            };
            self.props.push(Prop { model, design: p.design, matrix: stretched(x, y, level, angle, [along, 1., 1.]) });
            // The letter box hangs on the panel beside the gate that has one, on the left if
            // there is a choice; the pieces of a gate and its neighbours touch.
            if !matches!(p.part, Part::Gate | Part::Wicket) || p.part == Part::Gate && a.world.villa_fences.iter().any(|q| q.part == Part::Wicket && q.plot == p.plot) {
                continue;
            }
            let touch = |u: [f64; 2], v: [f64; 2]| (u[0] - v[0]).hypot(u[1] - v[1]) < 0.05;
            let bays = || a.world.villa_fences.iter().filter(|q| q.part == Part::Bay && q.plot == p.plot);
            let beside = bays().find(|q| touch(q.b, p.a)).map(|q| (q, true)).or_else(|| bays().find(|q| touch(q.a, p.b)).map(|q| (q, false)));
            if let Some((q, left)) = beside {
                let (u, v) = (q.b[0] - q.a[0], q.b[1] - q.a[1]);
                let l = u.hypot(v);
                let s = if left { l - 0.62 } else { 0.45 } / l;
                let level = q.level(|x, y| a.world.ground(x, y));
                if l > 1.2 && level.is_finite() {
                    self.props.push(Prop { model: Model::LetterBox, design: p.design, matrix: matrix(q.a[0] + u * s, q.a[1] + v * s, level, v.atan2(u)) });
                }
            }
        }
    }
    /// The surveyed sheds as real ones, their doors towards the middle of the garden.
    pub(super) fn sheds(&mut self) {
        let a = self.around;
        for s in &a.world.tiles[0].metadata.sheds {
            if self.props.len() >= LIMIT {
                return;
            }
            let [x, y, angle, w, d, h] = [s[0], s[1], s[2], s[3], s[4], s[5]];
            let (c, n) = (angle.cos(), angle.sin());
            // As sheds.rs: the walls' tops are level, measured from the highest corner.
            let ground = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].into_iter()
                .map(|(u, v)| (u * w / 2., v * d / 2.))
                .map(|(u, v)| a.world.ground(x + u * c - v * n, y + u * n + v * c))
                .fold(f64::NEG_INFINITY, f64::max);
            if !ground.is_finite() {
                continue;
            }
            let home = a.plots.iter().find(|p| crate::bounded::in_polygon(&vec![p.ring.clone()], x, y)).map_or([x, y], |p| middle(&p.ring));
            // The model's front looks along (sin, -cos).
            let front = (home[0] - x) * n - (home[1] - y) * c;
            let turn = if front < 0. { angle + TAU / 2. } else { angle };
            let model = [Model::Shed, Model::Shed, Model::ShedGreen, Model::ShedGrey, Model::ShedGrey][(unit(x, y, 0x5ed) * 5.) as usize];
            self.taken.push([x, y, w.hypot(d) / 2. + 0.3]);
            self.props.push(Prop { model, design: design(x, y), matrix: stretched(x, y, ground, turn, [w / SHED[0], h / SHED[1], d / SHED[2]]) });
        }
    }
    pub(super) fn gardens(&mut self, cancelled: &impl Fn() -> bool) -> Result<()> {
        let a = self.around;
        for p in a.plots {
            ensure!(!cancelled(), "gardens cancelled");
            let size = area(&p.ring);
            if size < 250. {
                continue;
            }
            let [px, py] = p.ring[0];
            let mut left = 2;
            for (k, thing) in THINGS.iter().enumerate() {
                let salt = 0x6a00 + k as u32;
                if left > 0 && size >= thing.garden && unit(px, py, salt) < thing.chance && self.in_garden(p, thing, salt) {
                    left -= 1;
                }
            }
        }
        Ok(())
    }
    fn in_garden(&mut self, plot: &Plot, thing: &Thing, salt: u32) -> bool {
        let t = &self.around.world.tiles[0].metadata;
        let [x0, y0, x1, y1] = t.r#box;
        let low = plot.ring.iter().fold([f64::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        let high = plot.ring.iter().fold([f64::NEG_INFINITY; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
        let ring = vec![plot.ring.clone()];
        let mut random = Random::new(seed(low[0], low[1]) ^ salt);
        // What one could bump into needs a place among the tile's solids.
        if thing.solid.is_some() && self.solids.len() >= SOLIDS {
            return false;
        }
        let solid = thing.solid;
        for _ in 0..14 {
            let x = low[0] + (high[0] - low[0]) * random.next_unit();
            let y = low[1] + (high[1] - low[1]) * random.next_unit();
            let turn = random.next_unit();
            if x < x0 + 3. || x >= x1 - 3. || y < y0 + 3. || y >= y1 - 3. || !crate::bounded::in_polygon(&ring, x, y) {
                continue;
            }
            // Clear of the hedges, the street and the way to the door.
            let edge = (0..plot.ring.len()).map(|i| away(&[plot.ring[i], plot.ring[(i + 1) % plot.ring.len()]], x, y)).fold(f64::INFINITY, f64::min);
            if edge < thing.radius + 0.5
                || plot.gate.is_some_and(|g| (g[0] - x).hypot(g[1] - y) < 7.)
                || t.drive.iter().any(|s| away(&s.pts, x, y) < 9.)
                || t.walk.iter().any(|w| away(&w.pts, x, y) < thing.radius + 1.)
                || !self.grass(x, y, thing.radius)
                || !self.fits([x, y], thing.radius)
            {
                continue;
            }
            // Square to the nearest edge, as people set things out.
            let along = (0..plot.ring.len()).map(|i| [plot.ring[i], plot.ring[(i + 1) % plot.ring.len()]])
                .min_by(|a, b| away(a, x, y).total_cmp(&away(b, x, y))).unwrap();
            let angle = (along[1][1] - along[0][1]).atan2(along[1][0] - along[0][0]) + (turn - 0.5) * 0.12 + if turn < 0.5 { 0. } else { TAU / 2. };
            let before = self.props.len();
            self.put(thing.model, [x, y], angle, thing.radius + 0.4, solid);
            if self.props.len() == before {
                return false;
            }
            if let Some(model) = thing.with
                && self.props.len() < LIMIT
            {
                self.props.push(Prop { model, ..self.props[before] });
            }
            return true;
        }
        false
    }
    pub(super) fn grass(&self, x: f64, y: f64, r: f64) -> bool {
        const HARD: [&str; 12] = ["parking", "wood", "young_wood", "ipr_bed", "ipr_shrubs", "ipr_grove", "bed", "pool", "water", "field", "square", "cover_asphalt"];
        const PITCH: [&str; 12] = ["pitch", "pitch_site", "pitch_tartan", "pitch_sand", "pitch_play", "pitch_clay", "pitch_grey", "pitch_blue", "pitch_green", "pitch_red", "pitch_turf", "dtm_pitch"];
        let areas = &self.around.world.tiles[0].metadata.areas;
        let within = |names: &[&str], x, y| names.iter().filter_map(|n| areas.get(*n)).flatten().any(|p| crate::bounded::in_polygon(p, x, y));
        [[0., 0.], [r, 0.], [-r, 0.], [0., r], [0., -r]].into_iter().all(|[u, v]| {
            within(&["garden", "dtm_garden", "cover_grass", "dtm_green", "lawn", "ipr_lawn"], x + u, y + v) && !within(&HARD, x + u, y + v) && !within(&PITCH, x + u, y + v)
        })
    }
}
