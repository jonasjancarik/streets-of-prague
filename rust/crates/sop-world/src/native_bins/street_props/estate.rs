//! What stands on the grass behind blocks of flats, and in the yards of older houses: frames
//! for beating carpets, washing lines, a concrete table, a sandpit and a climbing dome.
//! OpenStreetMap has next to none of them. They keep to mapped lawns and yards beside houses
//! that people live in, away from the streets and paths.
use super::*;

/// How far one kind keeps from the next of its own.
const CELL: f64 = 62.5;
/// Houses of six floors and more have a playground as well.
const BLOCK: f64 = 16.;

#[derive(Clone, Copy)]
struct Kit {
    model: Model,
    other: Model,
    /// How often the other one stands there instead.
    swap: f64,
    chance: f64,
    radius: f64,
    solid: Option<[f64; 2]>,
    /// Only between tall blocks, and only on grass.
    lawn: bool,
}
const KITS: [Kit; 5] = [
    Kit { model: Model::CarpetFrame, other: Model::CarpetFrameRug, swap: 0.4, chance: 0.75, radius: 1.25, solid: Some([1.05, 0.05]), lawn: false },
    Kit { model: Model::WashingLines, other: Model::Laundry, swap: 0.5, chance: 0.5, radius: 2.7, solid: None, lawn: false },
    Kit { model: Model::Sandpit, other: Model::Sandpit, swap: 0., chance: 0.45, radius: 2.35, solid: None, lawn: true },
    Kit { model: Model::ConcreteTable, other: Model::ConcreteTable, swap: 0., chance: 0.4, radius: 1.8, solid: Some([1.37, 0.76]), lawn: true },
    Kit { model: Model::ClimbingDome, other: Model::ClimbingDome, swap: 0., chance: 0.42, radius: 1.75, solid: Some([1.1, 1.1]), lawn: true },
];

/// A place beside a long wall: the point, the way out from the wall and the house's height.
struct Place {
    at: [f64; 2],
    out: [f64; 2],
    height: f64,
}

fn places(a: &Around) -> Vec<Place> {
    let t = &a.world.tiles[0].metadata;
    let [x0, y0, x1, y1] = t.r#box;
    let mut all = Vec::new();
    for b in &t.buildings {
        let height = b.h.unwrap_or(0.);
        if b.part || b.own || b.church || b.shelter.is_some() || height < 11. || !matches!(b.kind.as_str(), "apartments" | "residential") {
            continue;
        }
        let Some(ring) = b.rings.first() else { continue };
        for (i, p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let len = dx.hypot(dy);
            if len < 12. {
                continue;
            }
            let (u, v) = (dx / len, dy / len);
            let steps = (len / 5.).floor() as usize;
            for k in 0..steps {
                let s = (k as f64 + 0.5) / steps as f64 * len;
                for (sign, far) in [(1., 5.5), (1., 8.5), (1., 12.), (-1., 5.5), (-1., 8.5), (-1., 12.)] {
                    let out = [v * sign, -u * sign];
                    let at = [p[0] + u * s + out[0] * far, p[1] + v * s + out[1] * far];
                    if at[0] < x0 + 3. || at[0] >= x1 - 3. || at[1] < y0 + 3. || at[1] >= y1 - 3. || !a.clear(at[0], at[1]) {
                        continue;
                    }
                    all.push(Place { at, out, height });
                }
            }
        }
    }
    all
}

impl Placer<'_> {
    /// Whether this is a lawn, or a yard that isn't one; none of either under trees, on a
    /// pitch or where cars stand.
    fn soft(&self, x: f64, y: f64) -> Option<bool> {
        let areas = &self.around.world.tiles[0].metadata.areas;
        let within = |names: &[&str]| names.iter().filter_map(|n| areas.get(*n)).flatten().any(|p| crate::bounded::in_polygon(p, x, y));
        if within(&["parking", "wood", "dtm_wood", "ipr_grove", "ipr_shrubs", "ipr_bed", "young_wood", "field", "cover_asphalt", "square", "square_asphalt", "square_setts", "dtm_pitch", "pitch", "pitch_sand", "pitch_clay", "water"]) {
            return None;
        }
        if within(&["ipr_lawn", "lawn", "cover_grass", "dtm_green", "park", "ipr_meadow", "verge"]) {
            return Some(true);
        }
        within(&["dtm_yard", "yard", "dtm_garden", "cover_gravel", "cover_dirt"]).then_some(false)
    }
    pub(super) fn estate(&mut self, cancelled: &impl Fn() -> bool) -> Result<()> {
        let places = places(self.around);
        let t = &self.around.world.tiles[0].metadata;
        let [x0, y0, x1, _] = t.r#box;
        let across = ((x1 - x0) / CELL).ceil() as usize;
        for (n, kit) in KITS.iter().enumerate() {
            let salt = 0xe57a + n as u32 * 0x101;
            let mut order: Vec<_> = places
                .iter()
                .filter(|p| !kit.lawn || p.height >= BLOCK)
                .filter_map(|p| {
                    let cell = |v: f64, lo: f64| (((v - lo) / CELL).max(0.) as usize).min(across - 1);
                    let (i, j) = (cell(p.at[0], x0), cell(p.at[1], y0));
                    let wants = unit(x0 + i as f64 * CELL, y0 + j as f64 * CELL, salt);
                    (wants < kit.chance).then(|| (j * across + i, unit(p.at[0], p.at[1], salt ^ 0x77), p))
                })
                .collect();
            order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let (mut done, mut cell, mut tries) = (usize::MAX, usize::MAX, 0);
            for (c, _, p) in order {
                if c != cell {
                    (cell, tries) = (c, 0);
                }
                // A cell that has no room soon gives up.
                if c == done || tries == 40 {
                    continue;
                }
                tries += 1;
                ensure!(!cancelled(), "street props cancelled");
                if self.lawn_piece(kit, p) {
                    done = c;
                }
            }
        }
        Ok(())
    }
    fn lawn_piece(&mut self, kit: &Kit, p: &Place) -> bool {
        let [x, y] = p.at;
        let t = &self.around.world.tiles[0].metadata;
        if !self.fits(p.at, kit.radius)
            || t.drive.iter().any(|s| away(&s.pts, x, y) < 9.)
            || t.walk.iter().any(|w| away(&w.pts, x, y) < kit.radius + 1.6)
        {
            return false;
        }
        // All of it on the same kind of ground.
        let edge = (0..6).map(|i| (f64::from(i) * TAU / 6.).sin_cos()).map(|(s, c)| [x + c * kit.radius, y + s * kit.radius]);
        for [u, v] in edge.chain([p.at]) {
            match self.soft(u, v) {
                Some(grass) if grass || !kit.lawn => {}
                _ => return false,
            }
        }
        let model = if unit(x, y, 0xe5) < kit.swap { kit.other } else { kit.model };
        let turn = p.out[0].atan2(-p.out[1]) + (unit(x, y, 0xe6) - 0.5) * 0.16;
        let before = self.props.len();
        self.put(model, p.at, turn, kit.radius + 0.6, kit.solid);
        self.props.len() > before
    }
}
