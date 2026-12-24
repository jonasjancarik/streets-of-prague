//! Street furniture with its own mesh bank (assets/street-props): citylights, advertising
//! columns, billboards, shelter posters, shared scooters, household bins, roadworks and
//! skips. The surveyed ones keep their places. OpenStreetMap has few of the others, so
//! more are inferred from the kerb, the free pavement and the kind of street.
use crate::{
    bounded::World,
    building_close::Frontage,
    furniture_placement::{Kind, Spot},
    tree_instances::{Random, lattice_seed},
};
use anyhow::{Result, ensure};
use std::f64::consts::TAU;
mod estate;
mod fuel;
mod garden;
mod graves;
mod models;
mod planting;
mod play;
mod shelter;
mod sports;
mod yards;
pub(crate) use planting::{Bare, bare, bare_at};
pub use models::{BYTES, MESHES, Mesh, Model, VERTICES};

/// One drawn piece. `design` picks its prints. The matrix is affine and may be scaled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub model: Model,
    pub design: u16,
    pub matrix: [f32; 16],
}
/// Besides the villa quarters' fences, which the tile's plan bounds.
const LIMIT: usize = 640;
pub(super) const SOLIDS: usize = 160;
/// Mapped shops looked at on one tile.
pub(crate) const FRONTS: usize = 384;
pub(super) const MAX_BYTES: usize =
    (LIMIT + 2 * crate::villa_fences::MAX_PIECES + planting::PLANTS + sports::PIECES + graves::PIECES + play::PIECES + fuel::PIECES + 3 * crate::building_shell::yards::DOORS + crate::building_shell::yards::HOUSES) * (size_of::<Prop>() + size_of::<[f32; 2]>()) + SOLIDS * size_of::<Spot>() + FRONTS * (size_of::<Frontage>() + size_of::<ShopLight>());
/// Fast food and bistros: fewer tables, no beer and no board.
const SNACKS: u8 = 8;
/// Coffee and cakes: café, ice cream, confectioner's.
fn coffee(word: u8) -> bool {
    matches!(word, 4 | 9 | 22)
}
/// Restaurant, bar and beer hall.
fn beer(word: u8) -> bool {
    matches!(word, 5..=7)
}
fn serves(f: &Frontage) -> bool {
    coffee(f.word) || beer(f.word) || f.word == SNACKS
}
/// The Old Town Square, from which the districts are measured.
const CENTRE: [f64; 2] = [-3220., 3080.];

pub(super) fn matrix(x: f64, y: f64, z: f64, angle: f64) -> [f32; 16] {
    let (s, c) = angle.sin_cos();
    [c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., x, z, -y, 1.].map(|v| v as f32)
}
fn seed(x: f64, y: f64) -> u32 {
    lattice_seed((x * 10.).round() as i32, (y * 10.).round() as i32, 0x51a7)
}
fn unit(x: f64, y: f64, salt: u32) -> f64 {
    Random::new(seed(x, y) ^ salt).next_unit()
}
fn design(x: f64, y: f64) -> u16 {
    (seed(x, y).wrapping_mul(0x9e37_79b1) >> 20) as u16
}

/// Light from a shop's window on the pavement, the walls beside it and whoever passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShopLight {
    /// The middle of the pool on the ground: map x, minus map y, height.
    pub at: [f32; 3],
    /// Away from the wall, on the same axes.
    pub out: [f32; 2],
    /// Linear colour with its strength in it.
    pub colour: [f32; 3],
    /// The hour it goes out; past midnight counts on from 24.
    pub closes: u8,
}
impl ShopLight {
    /// Half the depth of the pool and half its width along the wall, metres.
    pub const REACH: [f32; 2] = [2.7, 2.3];
    pub fn lit(&self, hour: f64) -> bool {
        (if hour < 6. { hour + 24. } else { hour }) < f64::from(self.closes)
    }
}
/// One light for each mapped shop, in its trade's colour. Doors a step apart share one.
pub(super) fn shop_lights(a: &Around) -> Result<Vec<ShopLight>> {
    let mut out: Vec<ShopLight> = Vec::new();
    out.try_reserve_exact(a.fronts.len())?;
    for f in a.fronts {
        let [x, y] = [f.at[0] + f.normal[0] * 1.1, f.at[1] + f.normal[1] * 1.1];
        let (px, pz) = (x as f32, -y as f32);
        if a.world.placement_raw(x, y, 0) != 0 || out.iter().any(|s| (s.at[0] - px).hypot(s.at[1] - pz) < 2.6) {
            continue;
        }
        // Tungsten and candles, cold tubes, or the usual warm white.
        let tint: [f32; 3] = match f.word {
            6 | 7 => [1., 0.58, 0.28],
            1 | 4 | 5 | 9 | 22 | 24 => [1., 0.72, 0.42],
            8 | 10 | 11 | 16 | 30 | 34 => [0.86, 0.96, 1.],
            _ => [1., 0.86, 0.66],
        };
        let strength = 0.20 + 0.14 * unit(x, y, 0x5b09) as f32;
        out.push(ShopLight {
            at: [px, pz, a.world.ground(x, y) as f32],
            out: [f.normal[0] as f32, -f.normal[1] as f32],
            colour: tint.map(|c| c * strength),
            closes: f.closes,
        });
    }
    out.shrink_to_fit();
    Ok(out)
}

/// How the ground lies under each prop, for props.wgsl to leave out what is below it: foundations
/// and edgings go deep enough for a slope, and the game lays the depth of its ground 0.3 m low.
/// The first number holds the height under the prop's middle (its whole part / 250 - 2) and the
/// rise along the prop's x (the rest - 0.5), the second the rise along its z. Nought: no ground.
pub(super) fn sunk(world: &World, props: &[Prop]) -> Vec<[f32; 2]> {
    props.iter().map(|p| {
        let b = MESHES[p.model as usize].bounds.map(|b| b.map(f64::from));
        if b[0][1] > -0.045 {
            return [0.; 2];
        }
        let m = p.matrix.map(f64::from);
        let half = [0, 2].map(|k| ((b[1][k] - b[0][k]) * 0.5).max(0.05));
        let middle = [0, 2].map(|k| (b[1][k] + b[0][k]) * 0.5);
        let mut at = [[0.; 3]; 9];
        for (i, a) in at.iter_mut().enumerate() {
            let [x, z] = [middle[0] + half[0] * ((i % 3) as f64 - 1.), middle[1] + half[1] * ((i / 3) as f64 - 1.)];
            let on = |k: usize| m[k] * x + m[k + 8] * z + m[k + 12];
            *a = [x, z, (world.ground(on(0), -on(2)) - on(1)) / m[5].max(0.1)];
        }
        if at.iter().any(|a| !(a[2].abs() < 1.2)) {
            return [0.; 2];
        }
        let rise = |k: usize| at.iter().map(|a| (a[k] - middle[k]) * a[2]).sum::<f64>() / (6. * half[k] * half[k]);
        let [u, v] = [rise(0), rise(1)].map(|r| r.clamp(-0.45, 0.45));
        // Never over the ground, or a gap would show under an edging. A bay of net stands on its
        // posts alone, whatever the ground does between them.
        let posts = matches!(p.model, Model::CourtFence | Model::CourtFenceSheet | Model::CatchNet | Model::CatchNetLamp);
        let low = at.iter().enumerate().filter(|(i, _)| !posts || i % 3 != 1).map(|(_, a)| a).map(|a| a[2] - u * a[0] - v * a[1]).fold(f64::INFINITY, f64::min);
        [(((low.clamp(-1.6, 1.6) + 2.) * 250.).floor() + u + 0.5) as f32, v as f32]
    }).collect()
}
/// Everything already standing, for spacing.
pub(super) struct Around<'a> {
    pub world: &'a World,
    pub spots: &'a [Spot],
    pub trees: &'a [Vec<f64>],
    /// Every tree and bush that stands here, also those the aerial pictures added, by x.
    pub trunks: &'a [[f32; 2]],
    /// The family houses' plots.
    pub plots: &'a [crate::villa_fences::Plot],
    pub lamps: &'a [[f32; 2]],
    pub gables: &'a [Option<crate::building_shell::Gable>],
    /// The mapped cafés and pubs, at their walls.
    pub fronts: &'a [Frontage],
    /// The doors of garages, sheds and transformer houses.
    pub yards: &'a [crate::building_shell::yards::Front],
}
impl Around<'_> {
    fn clear(&self, x: f64, y: f64) -> bool {
        self.world.road_at(x, y) == Some(false)
            && self.world.placement_raw(x, y, 0) == 0
            && self.world.water_at(x, y) == Some(false)
            && self.world.positive_deck_at(x, y) == Some(false)
            && !self.world.pavement_fences_blocked(x, y, 0.2)
    }
    /// Within the lowest boughs of a conifer, which hang to the ground.
    fn under_boughs(&self, x: f64, y: f64, r: f64) -> bool {
        self.world.standing.as_ref().is_some_and(|s| {
            let s = &s.instances;
            s.matrices[s.matrices.len().saturating_sub(s.conifers)..].iter().any(|m| {
                let wide = f64::from(m[0]).hypot(m[2].into());
                (f64::from(m[12]) - x).hypot(-f64::from(m[14]) - y) < wide * 0.8 + r
            })
        })
    }
    fn free_of_pieces(&self, x: f64, y: f64, r: f64) -> bool {
        let near = |u: f64, v: f64, pad: f64| (u - x).hypot(v - y) < r + pad;
        !self.spots.iter().any(|p| {
            let [u, v] = p.size.unwrap_or_else(|| p.kind.size());
            near(p.x, p.y, if p.kind.flat() { 0. } else { u.hypot(v) + 0.5 })
        }) && !self.lamps.iter().any(|p| near(p[0].into(), p[1].into(), 0.45))
            && !self.trees.iter().any(|p| p.len() >= 2 && near(p[0], p[1], 0.7))
            && !self.trunks[self.trunks.partition_point(|p| f64::from(p[0]) < x - r - 0.5)..]
                .iter()
                .take_while(|p| f64::from(p[0]) < x + r + 0.5)
                .any(|p| near(p[0].into(), p[1].into(), 0.5))
            && !self.world.shelters.as_ref().is_some_and(|s| {
                s.lightboxes().any(|b| near(b[0].into(), b[1].into(), 5.))
            })
    }
}

/// Distance from the point to a line.
fn away(line: &[[f64; 2]], x: f64, y: f64) -> f64 {
    line.windows(2).fold(f64::INFINITY, |best, p| {
        let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        let t = (((x - p[0][0]) * dx + (y - p[0][1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0., 1.);
        best.min((p[0][0] + t * dx - x).hypot(p[0][1] + t * dy - y))
    })
}

/// A place on a kerb with the pavement behind it. `n` points from the road to the walls.
struct Station {
    p: [f64; 2],
    n: [f64; 2],
    /// Free pavement from the kerb to the first obstacle, up to 6 m.
    room: f64,
    main: bool,
    far: f64,
}
impl Station {
    fn at(&self, out: f64, along: f64) -> [f64; 2] {
        let ([x, y], [u, v]) = (self.p, self.n);
        [x + u * out - v * along, y + v * out + u * along]
    }
    /// Facing along the pavement, or with the front to the road.
    fn across(&self) -> f64 {
        self.n[1].atan2(self.n[0])
    }
    fn to_road(&self) -> f64 {
        (-self.n[0]).atan2(self.n[1])
    }
}
fn stations(a: &Around, cancelled: &impl Fn() -> bool) -> Result<Vec<Station>> {
    let t = &a.world.tiles[0].metadata;
    let [x0, y0, x1, y1] = t.r#box;
    let mut out = Vec::new();
    for street in &t.drive {
        let main = match street.hw.as_str() {
            "primary" | "secondary" | "tertiary" => true,
            "residential" | "living_street" | "unclassified" | "pedestrian" => false,
            _ => continue,
        };
        if street.bridge || street.tunnel || street.level.unwrap_or(0) != 0 || street.pts.len() < 2 {
            continue;
        }
        let length: f64 = street.pts.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum();
        let mut along = 0.;
        for p in street.pts.windows(2) {
            ensure!(!cancelled(), "street props cancelled");
            let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
            let len = dx.hypot(dy);
            if len < 0.5 {
                continue;
            }
            let (tx, ty) = (dx / len, dy / len);
            let steps = (len / 5.).ceil() as usize;
            for k in 0..steps {
                let s = (k as f64 + 0.5) / steps as f64 * len;
                let (px, py) = (p[0][0] + tx * s, p[0][1] + ty * s);
                // Keep the sight lines at corners, and the piece within its own tile.
                if (along + s).min(length - along - s) < 9.
                    || px < x0 + 3.
                    || px >= x1 - 3.
                    || py < y0 + 3.
                    || py >= y1 - 3.
                {
                    continue;
                }
                for side in [-1., 1.] {
                    let n = [-ty * side, tx * side];
                    let mut d = 0.;
                    let mut road = false;
                    let kerb = loop {
                        match a.world.road_at(px + n[0] * d, py + n[1] * d) {
                            Some(true) => road = true,
                            Some(false) if road => break Some(d),
                            Some(false) if d < 1.5 => {}
                            _ => break None,
                        }
                        d += 0.25;
                        if d > 14. {
                            break None;
                        }
                    };
                    let Some(kerb) = kerb else { continue };
                    let mut station = Station {
                        p: [px + n[0] * kerb, py + n[1] * kerb],
                        n,
                        room: 0.25,
                        main,
                        far: (px - CENTRE[0]).hypot(py - CENTRE[1]),
                    };
                    while station.room < 6. {
                        let [x, y] = station.at(station.room, 0.);
                        if !a.clear(x, y) {
                            break;
                        }
                        station.room += 0.25;
                    }
                    if station.room >= 2. {
                        out.push(station);
                    }
                }
            }
            along += len;
        }
    }
    Ok(out)
}

/// What the survey is missing. Each family looks at the tile in cells of its own size: a
/// cell draws once whether it wants a piece, then its stations compete by hash.
#[derive(Clone, Copy, PartialEq)]
enum Family {
    Advertising,
    Works,
    Skip,
    Scooters,
    Household,
    Scaffold,
    Charger,
    Kegs,
    Cleaning,
}
impl Family {
    fn cell(self) -> f64 {
        match self {
            Self::Advertising | Self::Household => 62.5,
            Self::Scooters | Self::Kegs => 125.,
            Self::Works | Self::Skip | Self::Scaffold | Self::Charger | Self::Cleaning => 250.,
        }
    }
    fn chance(self, s: &Station) -> f64 {
        let (centre, inner) = (s.far < 2600., s.far < 6000.);
        match self {
            Self::Advertising => match (centre, s.main) {
                (true, true) => 0.34,
                (true, false) => 0.12,
                (false, true) => 0.2,
                (false, false) => 0.02,
            },
            Self::Works => 0.14,
            Self::Scaffold => if inner { 0.16 } else { 0.05 },
            Self::Skip if s.main => 0.,
            Self::Skip => 0.10,
            Self::Scooters if centre => 0.45,
            Self::Scooters => if inner { 0.22 } else { 0.05 },
            Self::Cleaning if s.main => 0.,
            Self::Cleaning => if inner { 0.3 } else { 0.12 },
            Self::Charger => if inner { 0.3 } else { 0.12 },
            Self::Kegs => if centre { 0.6 } else if inner { 0.4 } else { 0.2 },
            Self::Household if s.main => 0.,
            Self::Household if centre => 0.12,
            Self::Household => 0.30,
        }
    }
    /// Pavement this needs, leaving people at least a metre and a half to pass.
    fn room(self) -> f64 {
        match self {
            Self::Advertising => 3.6,
            Self::Works => 4.5,
            Self::Skip => 3.75,
            Self::Scooters => 3.25,
            Self::Household | Self::Charger => 2.5,
            Self::Cleaning => 2.,
            Self::Kegs => 2.75,
            Self::Scaffold => 2.75,
        }
    }
}

struct Placer<'a> {
    around: &'a Around<'a>,
    taken: Vec<[f64; 3]>,
    props: Vec<Prop>,
    solids: Vec<Spot>,
    glass: Vec<Glass>,
}
/// Whether the glass of a shelter still stands; none where nothing can break it.
pub(super) type Glass = Option<crate::stop_shelters::Glass>;
impl Placer<'_> {
    /// Level pavement, clear of the road, walls, water, crossings and other pieces.
    fn fits(&self, [x, y]: [f64; 2], r: f64) -> bool {
        let (a, t) = (self.around, &self.around.world.tiles[0].metadata);
        let ground = a.world.ground(x, y);
        (0..8).all(|i| {
            let (s, c) = (f64::from(i) * TAU / 8.).sin_cos();
            let (u, v) = (x + c * r, y + s * r);
            a.clear(u, v) && (a.world.ground(u, v) - ground).abs() < 0.05 + 0.06 * r
        }) && a.clear(x, y)
            && a.free_of_pieces(x, y, r)
            && !self.taken.iter().any(|p| (p[0] - x).hypot(p[1] - y) < p[2] + r)
            && !t.crossings.iter().any(|l| away(l, x, y) < 5.)
            && !t.walk.iter().any(|w| w.hw == "steps" && away(&w.pts, x, y) < 3.)
    }
    fn put(&mut self, model: Model, [x, y]: [f64; 2], angle: f64, r: f64, solid: Option<[f64; 2]>) {
        if self.props.len() == LIMIT || solid.is_some() && self.solids.len() == SOLIDS {
            return;
        }
        let z = self.around.world.ground(x, y);
        self.taken.push([x, y, r]);
        self.props.push(Prop { model, design: design(x, y), matrix: matrix(x, y, z - 0.03, angle) });
        if let Some(size) = solid {
            self.solids.push(Spot { kind: Kind::StreetProp, x, y, z, angle, size: Some(size), slope: None });
        }
    }
    fn place(&mut self, family: Family, s: &Station) -> bool {
        let [px, py] = s.p;
        let mut random = Random::new(seed(px, py) ^ 0x7e11 ^ family as u32);
        let mut next = || random.next_unit();
        match family {
            Family::Scaffold => return s.room < 5.9 && self.scaffold(s),
            Family::Advertising => {
                let round = next() < if s.main { 0.27 } else { 0.42 };
                if round && s.room < 4. {
                    return false;
                }
                let (r, out) = if round { (0.66, 1.12) } else { (0.72, 1.22) };
                let at = s.at(out, 0.);
                if !self.fits(at, r + 0.1) {
                    return false;
                }
                if round {
                    self.put(column(at[0], at[1]), at, next() * TAU, r + 1.2, Some([0.62, 0.62]));
                } else {
                    let model = if s.main && s.far < 5000. && next() < 0.24 { Model::DigitalCitylight } else { Model::Citylight };
                    self.put(model, at, s.across(), r + 1.2, Some([0.69, 0.11]));
                }
            }
            Family::Works => {
                let at = s.at(1.75, 0.);
                if !self.fits(at, 1.7) {
                    return false;
                }
                self.put(Model::PavingWorks, at, s.to_road() + next() * 0.1 - 0.05, 2.1, Some([1.72, 1.2]));
                for side in [-1., 1.] {
                    let at = s.at(0.5 + next(), side * (2.45 + next()));
                    if next() < 0.7 && self.fits(at, 0.3) {
                        self.put(Model::Cone, at, next() * TAU, 0.3, None);
                    }
                }
                let end = if next() < 0.5 { -4.2 } else { 4.2 };
                if next() < 0.45 && [-1.1, 0., 1.1].into_iter().all(|k| self.fits(s.at(0.5, end + k), 0.42)) {
                    self.put(Model::WaterBarrier, s.at(0.5, end), s.to_road() + next() * 0.1 - 0.05, 1.7, Some([1.54, 0.22]));
                }
                let at = s.at(0.85, 4. * if next() < 0.5 { -1. } else { 1. });
                if next() < 0.5 && self.fits(at, 0.65) {
                    self.put(Model::Toilet, at, s.across() + TAU / 4. + next() * 0.1, 0.8, Some([0.58, 0.58]));
                }
            }
            Family::Skip => {
                let at = s.at(1.2, 0.);
                if ![-1.3, 0., 1.3].into_iter().all(|k| self.fits(s.at(1.2, k), 0.95)) {
                    return false;
                }
                self.put(Model::Skip, at, s.to_road() + next() * 0.08 - 0.04, 2., Some([1.7, 0.88]));
            }
            Family::Cleaning => {
                let at = s.at(0.42, 0.);
                if !self.fits(at, 0.25) {
                    return false;
                }
                self.put(Model::TemporarySign, at, s.across() + next() * 0.3 - 0.15, 0.5, None);
            }
            Family::Charger => {
                let at = s.at(0.5, 0.);
                if !self.fits(at, 0.3) {
                    return false;
                }
                self.put(Model::Charger, at, s.to_road(), 1., Some([0.2, 0.14]));
            }
            Family::Kegs => {
                // Set down at the kerb for the dray, so never in front of a door.
                let at = s.at(0.62, 0.);
                if !self.fits(at, 0.55) {
                    return false;
                }
                self.put(Model::Kegs, at, s.to_road() + next() * 0.3 - 0.15, 0.9, None);
            }
            Family::Scooters => {
                let count = 2 + (next() * 4.) as usize;
                let mut placed = 0;
                for k in 0..count {
                    let at = s.at(0.95 + next() * 0.12, 0.58 * k as f64);
                    let flip = if next() < 0.12 { TAU / 2. } else { 0. };
                    let turn = s.across() + flip + next() * 0.3 - 0.15;
                    let down = next() < 0.09;
                    if self.fits(at, 0.27) {
                        self.put(if down { Model::FallenScooter } else { Model::Scooter }, at, turn, 0.28, None);
                        placed += 1;
                    }
                }
                return placed > 0;
            }
            Family::Household => {
                let count = 1 + (next() * 3.4) as usize;
                let mut placed = 0;
                for k in 0..count {
                    let at = s.at(0.62 + next() * 0.12, 0.72 * k as f64 + next() * 0.06);
                    let turn = s.to_road() + next() * 0.24 - 0.12;
                    if self.fits(at, 0.33) {
                        self.put(Model::WheelieBin, at, turn, 0.34, Some([0.3, 0.36]));
                        placed += 1;
                    }
                }
                return placed > 0;
            }
        }
        true
    }
    fn infer(&mut self, cancelled: &impl Fn() -> bool) -> Result<()> {
        let stations = stations(self.around, cancelled)?;
        let [x0, y0, x1, _] = self.around.world.tiles[0].metadata.r#box;
        self.lamp_panels(&stations);
        for f in self.around.fronts.iter().filter(|f| serves(f)) {
            ensure!(!cancelled(), "street props cancelled");
            self.terrace(f);
        }
        for family in [Family::Scaffold, Family::Works, Family::Skip, Family::Advertising, Family::Charger, Family::Scooters, Family::Kegs, Family::Cleaning, Family::Household] {
            ensure!(!cancelled(), "street props cancelled");
            let size = family.cell();
            let across = ((x1 - x0) / size).ceil() as usize;
            let mut order: Vec<_> = stations
                .iter()
                .filter(|s| s.room >= family.room())
                // Empties wait outside the houses that sell beer.
                .filter(|s| {
                    family != Family::Kegs
                        || self.around.fronts.iter().any(|f| {
                            let [dx, dy] = [f.at[0] - s.p[0], f.at[1] - s.p[1]];
                            beer(f.word) && dx.hypot(dy) < 16. && dx * s.n[0] + dy * s.n[1] > 1.
                        })
                })
                .filter_map(|s| {
                    let cell = |v: f64, lo: f64| (((v - lo) / size).max(0.) as usize).min(across - 1);
                    let (i, j) = (cell(s.p[0], x0), cell(s.p[1], y0));
                    let wants = unit(x0 + i as f64 * size, y0 + j as f64 * size, 0x9f1 ^ (family as u32) << 9);
                    (wants < family.chance(s)).then(|| (j * across + i, unit(s.p[0], s.p[1], 0x33d ^ family as u32), s))
                })
                .collect();
            order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let mut done = usize::MAX;
            for (cell, _, s) in order {
                if cell != done && self.place(family, s) {
                    done = cell;
                }
            }
        }
        Ok(())
    }
}
impl Placer<'_> {
    /// Tables and the menu board that a café or a pub puts out. They stand along the kerb,
    /// or a little way out on a square, and always leave the door and a way past.
    fn terrace(&mut self, f: &Frontage) {
        let ([x, y], [u, v]) = (f.at, f.normal);
        let at = |out: f64, along: f64| [x + u * out - v * along, y + v * out + u * along];
        // The first half metre may still be the wall's own plinth or step.
        let mut free = 0.75;
        let kerb = loop {
            let [px, py] = at(free, 0.);
            if self.around.world.road_at(px, py) == Some(true) {
                break Some(free);
            }
            if free > 7. {
                break None;
            }
            if !self.around.clear(px, py) {
                return;
            }
            free += 0.125;
        };
        let cafe = !beer(f.word);
        let mut random = Random::new(seed(x, y) ^ 0x7ab1e);
        let mut next = || random.next_unit();
        // Half of the shopfronts have a board of their own beside the door already.
        let (tables, board, mut row) = (next() < if f.word == SNACKS { 0.3 } else { 0.62 }, next() < 0.4 && f.word != SNACKS, 1 + (next() * 3.2) as usize);
        // Chairs reach 0.45 m to each side of the row and need the same from the kerb.
        let out = kerb.map_or(2.9, |k| k - 0.8);
        let across = u.atan2(-v) + if next() < 0.5 { TAU / 2. } else { 0. };
        let mut ends = [-0.6_f64, 0.6];
        if tables && out - 0.45 > 1.5 {
            // Kerb and wall are rarely quite parallel, so each table is tried by itself.
            row = row.max(if kerb.is_none() { 2 } else { 1 });
            let mut placed = 0;
            for k in 0..row {
                let along = (k as f64 - (row - 1) as f64 / 2.) * 2.15 + next() * 0.16 - 0.08;
                let spot = at(out + next() * 0.1 - 0.05, along);
                let clear = [-0.55, 0., 0.55].into_iter().all(|d| self.fits([spot[0] - v * d, spot[1] + u * d], 0.4));
                if clear {
                    let model = if cafe { Model::CafeTable } else { Model::PubTable };
                    self.put(model, spot, across + next() * 0.24 - 0.12, 0.42, None);
                    ends = [ends[0].min(along - 1.6), ends[1].max(along + 1.6)];
                    placed += 1;
                }
            }
            if placed == 0 {
                ends = [-0.6, 0.6];
            }
        }
        let out = kerb.map_or(2.4, |k| k - 0.5);
        if !board || out - 0.3 < 1.2 {
            return;
        }
        let first = usize::from(next() < 0.5);
        for end in [ends[first], ends[1 - first]] {
            let spot = at(out, end);
            if self.fits(spot, 0.36) {
                let before = self.props.len();
                // Across the pavement, so that those who walk by can read it.
                self.put(Model::ABoard, spot, across + TAU / 4. + next() * 0.3 - 0.15, 0.4, None);
                if let Some(p) = self.props.get_mut(before) {
                    // Even for the kitchen's menu, odd for coffee.
                    p.design = p.design & !1 | u16::from(cafe);
                }
                return;
            }
        }
    }
}
/// Scaffolding on one street front of the tile, in bays of 2.5 m and lifts of 2 m over a
/// boarded canopy that people walk under. Every number is measured from the wall line.
impl Placer<'_> {
    fn scaffold(&mut self, s: &Station) -> bool {
        const BAY: f64 = 2.5;
        let t = &self.around.world.tiles[0].metadata;
        let [wx, wy] = s.at(s.room + 0.2, 0.);
        let ring = |r: &[[f64; 2]]| {
            (0..r.len()).find_map(|i| {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                let square = (((b[0] - a[0]) * s.n[0] + (b[1] - a[1]) * s.n[1]) / len.max(1e-6)).abs() < 0.12;
                (len > 3. * BAY + 0.4 && square && away(&[a, b], wx, wy) < 0.7).then_some([a, b])
            })
        };
        let surveyed = t.ipr.is_some();
        let wall = t.solid.iter().filter(|_| surveyed).flatten().find_map(|r| ring(r)).or_else(|| {
            t.buildings.iter().filter(|b| !b.part && (!surveyed || b.no_ipr)).flat_map(|b| &b.rings).find_map(|r| ring(r))
        });
        let Some([mut a, mut b]) = wall else { return false };
        // Left to right as seen from the road.
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let mut u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        if u[0] * s.n[1] - u[1] * s.n[0] < 0. {
            std::mem::swap(&mut a, &mut b);
            u = u.map(|v| -v);
        }
        let out = [u[1], -u[0]];
        let bays = ((len - 0.3) / BAY).floor().min(8.);
        let from = (len - bays * BAY) / 2.;
        let at = |along: f64, z: f64| [a[0] + u[0] * along + out[0] * z, a[1] + u[1] * along + out[1] * z];
        let [mx, my] = at(len / 2., -1.5);
        let Some(h) = t.buildings.iter().find_map(|b| {
            let usable = !b.part && !b.church && !b.own && b.shelter.is_none() && crate::bounded::in_polygon(&b.rings, mx, my);
            usable.then_some(b.h).flatten()
        }) else {
            return false;
        };
        if !(7. ..34.).contains(&h) {
            return false;
        }
        let mut ground = [f64::INFINITY, f64::NEG_INFINITY];
        for i in 0..=(bays as usize * 2) {
            let along = from + i as f64 * BAY / 2.;
            for z in [0.9, 1.75, 2.5] {
                let [x, y] = at(along, z);
                if !self.around.clear(x, y) || !self.around.free_of_pieces(x, y, 0.35) || self.taken.iter().any(|p| (p[0] - x).hypot(p[1] - y) < p[2] + 0.3) {
                    return false;
                }
                let g = self.around.world.ground(x, y);
                ground = [ground[0].min(g), ground[1].max(g)];
            }
        }
        if ground[1] - ground[0] > 0.45 {
            return false;
        }
        let lifts = ((h - 2.7) / 2.).ceil().max(1.) as usize;
        let z0 = ground[0] - 0.03;
        let angle = u[1].atan2(u[0]);
        let site = design(a[0], a[1]);
        let netted = site % 5 < 3;
        if self.props.len() + bays as usize * (1 + lifts * if netted { 2 } else { 1 }) + 1 > LIMIT {
            return false;
        }
        for i in 0..bays as usize {
            let [x, y] = at(from + (i as f64 + 0.5) * BAY, 0.);
            let mut add = |model, z| self.props.push(Prop { model, design: site, matrix: matrix(x, y, z, angle) });
            add(Model::ScaffoldBase, z0);
            for k in 0..lifts {
                let z = z0 + 2.5 + 2. * k as f64;
                add(if (i + k) % 4 == 1 { Model::ScaffoldBraced } else { Model::Scaffold }, z);
                if netted {
                    add(Model::ScaffoldNet, z);
                }
            }
            self.taken.push([x + out[0], y + out[1], 2.]);
        }
        // Now and then the netting carries a sheet the width of the house.
        let width = (bays * BAY - 0.8).min(13.);
        let height = width / 2.125;
        if netted && site % 2 == 0 && height + 2. < 2. * lifts as f64 {
            let [x, y] = at(len / 2., 1.27);
            let mut m = matrix(x, y, z0 + 2.5 + 2. * lifts as f64 - 1.2 - height / 2., angle);
            for (i, v) in m.iter_mut().enumerate().take(8) {
                *v *= if i < 4 { width } else { height } as f32;
            }
            self.props.push(Prop { model: Model::Banner, design: site, matrix: m });
        }
        true
    }
}
impl Placer<'_> {
    /// Backlit panels strapped to lamp posts by the kerbs of main roads. They hang above
    /// head height, over the pavement and square to the traffic.
    fn lamp_panels(&mut self, stations: &[Station]) {
        for l in self.around.lamps {
            let [x, y] = l.map(f64::from);
            let near = stations.iter().filter(|s| s.main && s.far < 9000.).find_map(|s| {
                let (dx, dy) = (x - s.p[0], y - s.p[1]);
                let (out, along) = (dx * s.n[0] + dy * s.n[1], dy * s.n[0] - dx * s.n[1]);
                (along.abs() < 2.6 && (0.15..1.4).contains(&out) && s.room > out + 1.8).then_some(s)
            });
            let Some(s) = near else { continue };
            if unit(x, y, 0x1a3) > if s.far < 5000. { 0.2 } else { 0.12 } || self.props.len() == LIMIT {
                continue;
            }
            let over = [x + s.n[0] * 0.9, y + s.n[1] * 0.9];
            let trees = self.around.trees.iter().any(|t| t.len() >= 2 && (t[0] - over[0]).hypot(t[1] - over[1]) < 1.6);
            if trees || !self.around.clear(over[0], over[1]) || self.taken.iter().any(|t| (t[0] - x).hypot(t[1] - y) < 25.) {
                continue;
            }
            let z = self.around.world.ground(x, y);
            self.taken.push([over[0], over[1], 0.8]);
            self.props.push(Prop { model: Model::LampPanel, design: design(x, y), matrix: matrix(x, y, z, s.across()) });
        }
    }
    /// Old furniture that someone left beside the recycling containers.
    fn dumped(&mut self) {
        let around = self.around;
        for p in around.spots.iter().filter(|p| p.kind == Kind::Paper && unit(p.x, p.y, 0xd0) < 0.22) {
            let turn = unit(p.x, p.y, 0xd1) * TAU;
            for k in 0..12 {
                let (s, c) = (turn + f64::from(k) * TAU / 12.).sin_cos();
                let at = [p.x + c * 2.7, p.y + s * 2.7];
                if self.fits(at, 0.95) {
                    self.put(Model::DumpedFurniture, at, p.angle, 1.2, None);
                    break;
                }
            }
        }
    }
    /// Two bare gables in three carry an old painted advert or a hoarding.
    fn gable(&mut self, g: &crate::building_shell::Gable) {
        let [x, y] = g.at;
        let height = g.high - g.low;
        let pick = unit(x, y, 0x6a81);
        let centre = (x - CENTRE[0]).hypot(y - CENTRE[1]) < 6500.;
        let (model, w, h, out) = if pick < 0.38 && centre && height > 5. {
            // Painted straight on the plaster, as large as the wall allows.
            let w = (g.width * 0.92).min(height * 0.92 / 1.5).min(7.5);
            (Model::WallPainting, w, w * 1.5, 0.05)
        } else if pick < 0.68 && g.width > 5.5 {
            (Model::Hoarding, 5.26, 2.56, 0.03)
        } else {
            return;
        };
        let angle = g.normal[0].atan2(-g.normal[1]);
        let z = if model == Model::Hoarding { g.low + (height * 0.45).max(h / 2. + 0.1).min(height - h / 2.) } else { g.high - 0.3 - h / 2. };
        let mut m = matrix(x + g.normal[0] * out, y + g.normal[1] * out, z, angle);
        if model == Model::WallPainting {
            for (i, v) in m.iter_mut().enumerate().take(8) {
                *v *= if i < 4 { w } else { h } as f32;
            }
        }
        if self.props.len() < LIMIT {
            self.props.push(Prop { model, design: design(x, y), matrix: m });
        }
    }
}
fn column(x: f64, y: f64) -> Model {
    let far = (x - CENTRE[0]).hypot(y - CENTRE[1]);
    let u = unit(x, y, 0xc01);
    if u < if far < 2600. { 0.6 } else { 0.25 } {
        Model::GlazedColumn
    } else if u < 0.8 {
        Model::PastedColumn
    } else {
        Model::PastedColumnOld
    }
}

/// The surveyed pieces, and with `infer` the ones the survey is missing. Only those bring
/// solids of their own.
pub(super) fn prepare(a: &Around, infer: bool, cancelled: &impl Fn() -> bool) -> Result<(Vec<Prop>, Vec<Spot>, Vec<Glass>)> {
    let mut out = Placer { around: a, taken: Vec::new(), props: Vec::new(), solids: Vec::new(), glass: Vec::new() };
    out.props.try_reserve_exact(LIMIT + a.world.villa_fences.len() + sports::PIECES + 3 * a.yards.len())?;
    out.solids.try_reserve_exact(SOLIDS)?;
    let props = &mut out.props;
    let mut add = |model, design, matrix: [f32; 16]| {
        if props.len() < LIMIT {
            props.push(Prop { model, design, matrix });
        }
    };
    for p in a.spots {
        let model = match p.kind {
            Kind::AdvertisingColumn => column(p.x, p.y),
            Kind::WallPostBox => {
                let (sin, cos) = p.angle.sin_cos();
                // Nobody hangs one on a shop window: there it stands on a post before the wall.
                let shop = a.fronts.iter().any(|f| {
                    let [dx, dy] = [p.x - f.at[0], p.y - f.at[1]];
                    f.normal[0] * sin - f.normal[1] * cos > 0.9 && (dx * sin - dy * cos).abs() < 1. && (dx * cos + dy * sin).abs() < 6.
                });
                if shop {
                    let (x, y) = (p.x + sin * 0.2, p.y - cos * 0.2);
                    add(Model::PostBox, design(p.x, p.y), matrix(x, y, a.world.ground(x, y) - 0.03, p.angle + std::f64::consts::PI));
                    continue;
                }
                Model::WallPostBox
            }
            Kind::Billboard => Model::Billboard,
            Kind::DoubleBillboard => Model::DoubleBillboard,
            Kind::LitBillboard => Model::LitBillboard,
            Kind::LitDoubleBillboard => Model::LitDoubleBillboard,
            _ => continue,
        };
        add(model, design(p.x, p.y), matrix(p.x, p.y, p.z - if p.kind == Kind::WallPostBox { 0. } else { 0.02 }, p.angle));
    }
    if let Some(shelters) = &a.world.shelters {
        for s in shelters.standing() {
            let trees = a.trees.iter().any(|t| t.len() >= 2 && (t[0] - s.shape.x).hypot(t[1] - s.shape.y) < s.shape.length / 2. + 5.);
            let seated = a.spots.iter().any(|p| p.kind == Kind::Bench && (p.x - s.shape.x).hypot(p.y - s.shape.y) < s.shape.length / 2. + 0.8);
            let glass = out.glass.len() as u16;
            out.glass.push(s.glass.clone());
            shelter::dress(&s, glass, trees, seated, |p| add(p.model, p.design, p.matrix));
        }
    }
    out.sheds();
    out.keep_doors_clear();
    out.keep_courts_clear();
    out.keep_playgrounds_clear()?;
    out.keep_stations_clear();
    if infer {
        for g in a.gables.iter().flatten() {
            out.gable(g);
        }
        out.dumped();
        out.infer(cancelled)?;
        out.estate(cancelled)?;
        out.gardens(cancelled)?;
    }
    vary(&mut out.props);
    out.yards();
    out.sports();
    out.graves(cancelled)?;
    out.mapped_play();
    out.play(cancelled)?;
    out.stations(cancelled)?;
    out.villas();
    if infer {
        out.planting(cancelled)?;
    }
    Ok((out.props, out.solids, out.glass))
}
/// Only the doors of garages and sheds, for the pictures made without the game.
#[cfg(test)]
pub(crate) fn doors_of(world: &World, yards: &[crate::building_shell::yards::Front]) -> Vec<Prop> {
    let around = Around { world, spots: &[], trees: &[], trunks: &[], plots: &[], lamps: &[], gables: &[], fronts: &[], yards };
    let mut out = Placer { around: &around, taken: Vec::new(), props: Vec::new(), solids: Vec::new(), glass: Vec::new() };
    out.yards();
    out.sports();
    out.graves(&|| false).expect("graves");
    out.play(&|| false).expect("playgrounds");
    out.stations(&|| false).expect("petrol stations");
    out.props
}
/// The posters on a piece, as `print_cell` in props.wgsl picks them: portraits from bit 0,
/// landscapes from bit 16. Screens change by themselves.
fn shown(p: &Prop, design: u16) -> u32 {
    let (portraits, wide) = match p.model {
        Model::Citylight | Model::LampPanel | Model::ShelterCase => (2, None),
        Model::GlazedColumn => (6, None),
        Model::PastedColumn | Model::PastedColumnOld => (6, None),
        Model::Print => (1, None),
        Model::Billboard => (0, Some((10, 1))),
        Model::DoubleBillboard => (0, Some((10, 2))),
        Model::LitBillboard | Model::Hoarding => (0, Some((15, 1))),
        Model::LitDoubleBillboard => (0, Some((15, 2))),
        _ => return 0,
    };
    // A shelter's print uses slot 9, which is 45 designs on.
    let design = u32::from(design) + if p.model == Model::Print { 45 } else { 0 };
    let mut set = (0..portraits).fold(0, |set, slot| set | 1 << ((design + 5 * slot) % 13));
    if let Some((slot, faces)) = wide {
        set |= (0..faces).fold(0, |set, k| set | 1 << (16 + (design + slot + k) % 8));
    }
    set
}
/// Neighbours within sight show different campaigns wherever the set allows it.
fn vary(props: &mut [Prop]) {
    for i in 0..props.len() {
        if shown(&props[i], 0) == 0 {
            continue;
        }
        let at = |p: &Prop| [p.matrix[12], p.matrix[14]];
        let [x, z] = at(&props[i]);
        let first = props[i].design % 1024;
        let best = (0..104u16).min_by_key(|&k| {
            let mine = shown(&props[i], first + k);
            props[..i].iter().filter(|p| (at(p)[0] - x).hypot(at(p)[1] - z) < 70.).map(|p| (shown(p, p.design) & mine).count_ones()).sum::<u32>()
        });
        props[i].design = first + best.unwrap_or(0);
    }
}
#[test]
fn shop_windows_keep_their_hours_past_midnight() {
    let shop = |closes| ShopLight { at: [0.; 3], out: [1., 0.], colour: [1.; 3], closes };
    assert!(shop(19).lit(18.9) && !shop(19).lit(19.) && !shop(19).lit(2.));
    assert!(shop(26).lit(23.5) && shop(26).lit(1.9) && !shop(26).lit(2.));
    assert!(shop(31).lit(5.9), "a window that stays lit until morning");
}
