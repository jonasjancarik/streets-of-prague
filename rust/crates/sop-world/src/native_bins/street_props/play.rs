//! Playgrounds and outdoor gyms. The map's tiles know most of them only as a patch of ground;
//! the outlines and the mapped pieces come from assets/street-props/playgrounds.py. What is
//! mapped stands where the map has it. Where little is, the rest goes by the size of the
//! ground, in one set of colours to a playground.
use super::{
    garden::stretched,
    sports::{courts, inside},
    *,
};
use std::sync::OnceLock;
type P2 = [f64; 2];

/// On one tile, besides the LIMIT of what stands in streets.
pub(super) const PIECES: usize = 900;
const BAY: f64 = 2.;
const GATE: f64 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Mapped {
    Seesaw,
    Nest,
    Roundabout,
    Spinner,
    Tower,
    House,
    Climb,
}
#[derive(serde::Deserialize)]
struct Place {
    gym: bool,
    fenced: bool,
    /// Millionths of a degree, longitude first; a single point where nobody drew the outline.
    ring: Vec<P2>,
    has: Vec<(Mapped, f64, f64)>,
}
fn places() -> &'static [Place] {
    static ALL: OnceLock<Vec<Place>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_slice(include_bytes!("../../../../../assets/playgrounds-v1.json")).expect("the playgrounds are part of the program"))
}
/// What a piece covers with its soft ground: from and to along its width, then its depth.
pub(super) fn cover(model: Model) -> [f64; 4] {
    use Model::*;
    match model {
        PlayTower => [-3.0, 4.1, -2.3, 4.9],
        PlayHouse => [-1.5, 1.5, -2.0, 3.35],
        PlaySwing => [-2.05, 2.05, -1.95, 1.95],
        PlayNest => [-1.85, 1.85, -2.35, 2.35],
        PlaySeesaw => [-2.1, 2.1, -0.8, 0.8],
        PlayRoundabout => [-2.0, 2.0, -2.0, 2.0],
        PlaySpinner => [-1.15, 1.15, -1.15, 1.15],
        PlayPyramid => [-2.75, 2.75, -2.75, 2.75],
        PlayLogs => [-3.1, 3.1, -2.2, 2.3],
        Sandpit => [-1.62, 1.62, -1.62, 1.62],
        GymBars => [-3.3, 3.3, -2.3, 2.3],
        GymWalker | GymPress => [-0.95, 0.95, -1.1, 1.1],
        _ => [-0.6, 0.6, -0.5, 0.5],
    }
}
/// What stands on a playground of this many square metres, the largest first.
fn wishes(area: f64, draw: impl Fn(u32) -> f64) -> Vec<Model> {
    use Model::*;
    let riders = if draw(1) < 0.5 { [PlayHorse, PlayCar] } else { [PlayCar, PlayHorse] };
    let second = |a, b, salt| if draw(salt) < 0.5 { a } else { b };
    // One in four is built of robinia.
    let robinia = draw(2) < 0.25;
    if area < 70. {
        vec![second(PlaySwing, PlayHouse, 3), riders[0]]
    } else if area < 210. {
        vec![if robinia { PlayLogs } else { PlayHouse }, second(PlaySwing, PlayNest, 3), Sandpit, riders[0]]
    } else if area < 620. {
        vec![if robinia { PlayLogs } else { PlayTower }, PlaySwing, second(PlayNest, PlayRoundabout, 3), Sandpit, PlaySeesaw, riders[0], PlaySpinner]
    } else {
        let climb = if robinia { [PlayLogs, PlayPyramid] } else { [second(PlayPyramid, PlayLogs, 4), PlayHouse] };
        vec![PlayTower, climb[0], climb[1], PlaySwing, PlayNest, PlayRoundabout, Sandpit, PlaySeesaw, PlaySwing, riders[0], PlaySpinner, riders[1], riders[0]]
    }
}
/// Fewer corners: no side shorter than about a metre.
fn plain(ring: &[P2]) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::new();
    for p in ring {
        if out.last().is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > 1.1) {
            out.push(*p);
        }
    }
    while out.len() > 3 && (out[0][0] - out[out.len() - 1][0]).hypot(out[0][1] - out[out.len() - 1][1]) < 1.1 {
        out.pop();
    }
    out
}

/// One playground in the city's metres.
struct Ground {
    /// Closed.
    ring: Vec<P2>,
    middle: P2,
    area: f64,
    /// Along its longest side.
    along: P2,
    /// Whether the map has more than a point.
    drawn: bool,
    design: u16,
}
impl Ground {
    fn new(points: &[P2], drawn: bool) -> Self {
        let mut ring = points.to_vec();
        ring.push(ring[0]);
        let n = points.len() as f64;
        let middle = points.iter().fold([0., 0.], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
        let sides = || ring.windows(2).map(|w| [w[1][0] - w[0][0], w[1][1] - w[0][1]]);
        let area = ring.windows(2).map(|w| (w[0][0] - middle[0]) * (w[1][1] - middle[1]) - (w[1][0] - middle[0]) * (w[0][1] - middle[1])).sum::<f64>().abs() / 2.;
        let long = sides().max_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1]))).unwrap_or([1., 0.]);
        let l = long[0].hypot(long[1]).max(1e-9);
        Self { area, along: [long[0] / l, long[1] / l], design: design(middle[0], middle[1]), ring, middle, drawn }
    }
    fn holds(&self, p: P2, off: f64) -> bool {
        inside(p, std::slice::from_ref(&self.ring)) && away(&self.ring, p[0], p[1]) > off
    }
    fn reach(&self) -> f64 {
        self.ring.iter().fold(0., |m, p| m.max((p[0] - self.middle[0]).hypot(p[1] - self.middle[1])))
    }
}
/// A piece's soft ground on the map: where it stands, the way it faces, what it covers.
#[derive(Clone, Copy)]
struct Bed {
    at: P2,
    facing: P2,
    cover: [f64; 4],
}
impl Bed {
    fn place(&self, a: f64, b: f64) -> P2 {
        let ([x, y], [u, v]) = (self.at, self.facing);
        [x - v * a + u * b, y + u * a + v * b]
    }
    /// Points over the ground it takes, `pad` metres wider all round.
    fn points(&self, pad: f64) -> impl Iterator<Item = P2> + '_ {
        let [x0, x1, z0, z1] = self.cover;
        let (x0, x1, z0, z1) = (x0 - pad, x1 + pad, z0 - pad, z1 + pad);
        let (n, k) = (((x1 - x0) / 0.8).ceil() as usize, ((z1 - z0) / 0.8).ceil() as usize);
        (0..=n).flat_map(move |i| (0..=k).map(move |j| self.place(x0 + (x1 - x0) * i as f64 / n as f64, z0 + (z1 - z0) * j as f64 / k as f64)))
    }
    fn has(&self, p: P2, pad: f64) -> bool {
        let (dx, dy) = (p[0] - self.at[0], p[1] - self.at[1]);
        let (a, b) = (dy * self.facing[0] - dx * self.facing[1], dx * self.facing[0] + dy * self.facing[1]);
        let [x0, x1, z0, z1] = self.cover;
        a > x0 - pad && a < x1 + pad && b > z0 - pad && b < z1 + pad
    }
}
/// The four mapped kinds the tiles carry, whose old models these take over from.
pub(super) fn takes_over(kind: Kind, x: f64, y: f64) -> Option<Model> {
    Some(match kind {
        Kind::Swing => Model::PlaySwing,
        Kind::Slide => Model::PlayHouse,
        Kind::Sandpit => Model::Sandpit,
        Kind::BoatRider => Model::PlayCar,
        Kind::SpringRider if unit(x, y, 0x91a0) < 0.5 => Model::PlayHorse,
        Kind::SpringRider => Model::PlayCar,
        _ => return None,
    })
}

fn bounds(points: &[P2]) -> [f64; 4] {
    points.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |[x0, y0, x1, y1], &[x, y]| {
        [x0.min(x), y0.min(y), x1.max(x), y1.max(y)]
    })
}

fn overlaps([x0, y0, x1, y1]: [f64; 4], [a, b, c, d]: [f64; 4], pad: f64) -> bool {
    x0 - pad <= c && x1 + pad >= a && y0 - pad <= d && y1 + pad >= b
}

fn paths(t: &crate::TileMetadata) -> impl Iterator<Item = (&[P2], f64)> {
    t.walk.iter().chain(&t.drive).map(|s| (&s.pts[..], s.width.unwrap_or(2.).clamp(1., 8.) / 2.))
}

/// The state of one tile's playgrounds while they fill up.
struct Yard<'a> {
    beds: Vec<Bed>,
    /// Only paths within reach of the current playground, with half their widths.
    paths: Vec<(&'a [P2], f64)>,
    from: usize,
}

impl Placer<'_> {
    /// Every playground that reaches this tile.
    fn playgrounds(&self) -> Result<Vec<(&'static Place, Ground, Vec<(Mapped, P2)>)>> {
        let world = self.around.world;
        let [x0, y0, x1, y1] = world.tiles[0].metadata.r#box;
        let projection = world.index.projection()?;
        let local = |p: P2| projection.to_local(p[0] / 1e6, p[1] / 1e6);
        let mut out = Vec::new();
        for place in places() {
            // Few are larger than a hundred metres across.
            let first = local(place.ring[0])?;
            if first[0] < x0 - 180. || first[0] > x1 + 180. || first[1] < y0 - 180. || first[1] > y1 + 180. {
                continue;
            }
            let drawn = place.ring.len() > 2;
            let ring = if drawn {
                plain(&place.ring.iter().map(|p| local(*p)).collect::<Result<Vec<_>, _>>()?)
            } else {
                let (r, turn) = (if place.gym { 5.5 } else { 8. }, unit(first[0], first[1], 0x91a1));
                (0..8).map(|i| ((f64::from(i) + turn) * TAU / 8.).sin_cos()).map(|(s, c)| [first[0] + r * c, first[1] + r * s]).collect()
            };
            if ring.len() < 3 {
                continue;
            }
            let has = place.has.iter().map(|(k, x, y)| Ok((*k, local([*x, *y])?))).collect::<Result<Vec<_>>>()?;
            out.push((place, Ground::new(&ring, drawn), has));
        }
        Ok(out)
    }
    /// Gardens, estates and streets put nothing on a playground.
    pub(super) fn keep_playgrounds_clear(&mut self) -> Result<()> {
        for (_, g, _) in self.playgrounds()? {
            self.taken.push([g.middle[0], g.middle[1], g.reach()]);
        }
        Ok(())
    }
    /// The mapped swings, slides, riders and sandpits, where the survey has them.
    pub(super) fn mapped_play(&mut self) {
        for p in self.around.spots {
            let Some(model) = takes_over(p.kind, p.x, p.y) else { continue };
            let facing = [p.angle.sin(), -p.angle.cos()];
            let [a, b] = if model == Model::Sandpit { p.size.unwrap_or([1.62; 2]).map(|v| (v / 1.62).clamp(0.6, 3.)) } else { [1.; 2] };
            let mut m = self.sloped([p.x, p.y], facing, [1.2 * a, 1.2 * b]).unwrap_or_else(|| matrix(p.x, p.y, p.z - 0.02, p.angle));
            widen(&mut m, a, b);
            self.props.push(Prop { model, design: design((p.x / 40.).round(), (p.y / 40.).round()), matrix: m });
        }
    }
    pub(super) fn play(&mut self, cancelled: &impl Fn() -> bool) -> Result<()> {
        let world = self.around.world;
        let t = &world.tiles[0].metadata;
        let all = self.playgrounds()?;
        if all.is_empty() {
            return Ok(());
        }
        let mut yard = Yard {
            // Pitches lie inside many a playground's outline.
            beds: courts(t).iter().map(|c| Bed { at: c.middle, facing: [-c.along[1], c.along[0]], cover: [-c.long / 2. - 1.5, c.long / 2. + 1.5, -c.short / 2. - 1.5, c.short / 2. + 1.5] }).collect(),
            paths: Vec::with_capacity(t.walk.len() + t.drive.len()),
            from: self.props.len(),
        };
        yard.beds.extend(self.around.spots.iter().filter_map(|p| {
            Some(Bed { at: [p.x, p.y], facing: [p.angle.sin(), -p.angle.cos()], cover: cover(takes_over(p.kind, p.x, p.y)?) })
        }));
        for (place, g, has) in &all {
            ensure!(!cancelled(), "playgrounds cancelled");
            // Neighbouring grounds reserve space in keep_playgrounds_clear, but no
            // piece or gate can pass field() wholly outside the tile.
            let area = bounds(&g.ring);
            if !overlaps(area, t.r#box, 0.) {
                continue;
            }
            // Every sample in roomy() must be inside this ring. Keep paths that
            // can come within its 30 cm clearance, including through crossings.
            yard.paths.clear();
            yard.paths.extend(paths(t).filter(|(line, half)| overlaps(area, bounds(line), half + 0.5)));
            // The way in comes first, so that nothing is put in front of it.
            if g.drawn && g.area > 60. {
                self.surround(&mut yard, place, g);
            }
            if place.gym {
                self.gym(&mut yard, g);
            } else {
                self.furnish(&mut yard, g, has);
            }
        }
        Ok(())
    }
    fn stands(&mut self, yard: &mut Yard, model: Model, bed: Bed, design: u16) -> bool {
        if self.props.len() - yard.from >= PIECES {
            return false;
        }
        let [x0, x1, z0, z1] = bed.cover;
        let half = [(x1 - x0) / 2., (z1 - z0) / 2.];
        // The slope is that under the middle of what it covers.
        let Some(mut m) = self.sloped(bed.place((x0 + x1) / 2., (z0 + z1) / 2.), bed.facing, half) else { return false };
        if m[1].abs() > 0.09 || m[9].abs() > 0.09 {
            return false;
        }
        let back = [-(x0 + x1) / 2., -(z0 + z1) / 2.];
        for k in 12..15 {
            m[k] += (f64::from(m[k - 12]) * back[0] + f64::from(m[k - 4]) * back[1]) as f32;
        }
        // It lies on the highest ground under it; its edging reaches down to the rest.
        let over = bed.points(0.).map(|p| {
            let (dx, dy) = (p[0] - bed.at[0], p[1] - bed.at[1]);
            let (a, b) = (dy * bed.facing[0] - dx * bed.facing[1], dx * bed.facing[0] + dy * bed.facing[1]);
            self.around.world.ground(p[0], p[1]) - f64::from(m[13]) - f64::from(m[1]) * a - f64::from(m[9]) * b
        }).fold(0., f64::max);
        if over > 0.16 {
            return false;
        }
        m[13] += (over - 0.015).max(0.) as f32;
        self.props.push(Prop { model, design, matrix: m });
        yard.beds.push(bed);
        true
    }
    /// Room for a piece here, with space to run round it.
    fn roomy(&self, yard: &Yard, g: &Ground, bed: &Bed, off: f64) -> bool {
        let gap = if bed.cover[1] - bed.cover[0] > 1.5 { 0.9 } else { 0.6 };
        bed.points(0.1).all(|p| {
            g.holds(p, off) && !yard.beds.iter().any(|b| b.has(p, gap)) && yard.paths.iter().all(|(line, half)| away(line, p[0], p[1]) > half + 0.3)
        }) && !yard.beds.iter().any(|b| b.points(0.).any(|p| bed.has(p, gap)))
            && bed.points(0.1).all(|p| self.field(p, 0.3))
    }
    /// The first place that has room, over the whole ground in no order the eye would find.
    fn somewhere(&mut self, yard: &mut Yard, g: &Ground, model: Model, salt: u32) -> bool {
        let (reach, [cx, cy]) = (g.reach(), g.middle);
        let step = if g.area > 1500. { 2. } else { 1. };
        let n = ((reach / step).ceil() as i32).min(26);
        let cover = cover(model);
        // A grown-up on the bench wants to see them all: big things to the middle.
        let big = (cover[1] - cover[0]) * (cover[3] - cover[2]) > 25.;
        let off = if !g.drawn { 0.1 } else if g.area > 200. { 0.9 } else { 0.45 };
        let mut spots = (-n..=n)
            .flat_map(|i| (-n..=n).map(move |j| (i, j)))
            .map(|(i, j)| {
                let (u, v) = (f64::from(i) * step, f64::from(j) * step);
                [cx + g.along[0] * u - g.along[1] * v, cy + g.along[1] * u + g.along[0] * v]
            })
            .filter(|p| g.holds(*p, off))
            .map(|p| {
                let far = (p[0] - cx).hypot(p[1] - cy) / reach.max(1.);
                (unit(p[0], p[1], salt) + if big { 1.6 * far } else { 0. }, p)
            })
            .collect::<Vec<_>>();
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, at) in spots {
            let quarter = (unit(at[0], at[1], salt ^ 0x55) * 4.) as u32;
            // Small things stand every way, large ones with the ground.
            let sway = (unit(at[0], at[1], salt ^ 0x56) - 0.5) * if big { 0.1 } else { 0.5 };
            for k in 0..4 {
                let angle = g.along[1].atan2(g.along[0]) + f64::from((quarter + k) % 4) * TAU / 4. + sway;
                let bed = Bed { at, facing: [angle.cos(), angle.sin()], cover };
                if self.roomy(yard, g, &bed, off) && self.stands(yard, model, bed, g.design) {
                    return true;
                }
            }
        }
        false
    }
    fn furnish(&mut self, yard: &mut Yard, g: &Ground, has: &[(Mapped, P2)]) {
        let draw = |salt| unit(g.middle[0], g.middle[1], 0x91b0 + salt);
        let mut there: Vec<Model> = self.around.spots.iter().filter(|p| g.holds([p.x, p.y], 0.)).filter_map(|p| takes_over(p.kind, p.x, p.y)).collect();
        for (kind, at) in has {
            let model = match kind {
                Mapped::Seesaw => Model::PlaySeesaw,
                Mapped::Nest => Model::PlayNest,
                Mapped::Roundabout => Model::PlayRoundabout,
                Mapped::Spinner => Model::PlaySpinner,
                Mapped::Tower => Model::PlayTower,
                Mapped::House => Model::PlayHouse,
                Mapped::Climb if unit(at[0], at[1], 0x91b1) < 0.5 => Model::PlayPyramid,
                Mapped::Climb => Model::PlayLogs,
            };
            there.push(model);
            // At its place or a step beside it; the map knows no direction.
            let turn = g.along[1].atan2(g.along[0]) + (unit(at[0], at[1], 0x91b2) * 4.).floor() * TAU / 4.;
            'found: for r in [0., 0.8, 1.6, 2.6] {
                for k in 0..8 {
                    let (s, c) = (f64::from(k) * TAU / 8.).sin_cos();
                    let quarter = turn + f64::from(k % 4) * TAU / 4.;
                    let bed = Bed { at: [at[0] + r * c, at[1] + r * s], facing: [quarter.cos(), quarter.sin()], cover: cover(model) };
                    if self.roomy(yard, g, &bed, if g.drawn { 0. } else { -9. }) && self.stands(yard, model, bed, g.design) {
                        break 'found;
                    }
                }
            }
        }
        // Someone has mapped this one piece by piece.
        if there.len() >= 4 {
            return;
        }
        for (i, model) in wishes(g.area, draw).into_iter().enumerate() {
            let salt = 0x91c0 + 0x101 * i as u32;
            if let Some(k) = there.iter().position(|m| *m == model) {
                there.swap_remove(k);
            } else if i > 0 && draw(0x40 + i as u32) < 0.12 {
                // Not every one has everything.
            } else if !self.somewhere(yard, g, model, salt) && matches!(model, Model::PlayTower | Model::PlayLogs | Model::PlayPyramid) {
                self.somewhere(yard, g, Model::PlayHouse, salt ^ 1);
            }
        }
    }
    fn gym(&mut self, yard: &mut Yard, g: &Ground) {
        use Model::{GymBars, GymPress, GymWalker};
        let draw = unit(g.middle[0], g.middle[1], 0x91d0);
        let wanted: &[Model] = if g.area < 60. {
            &[GymWalker, GymPress]
        } else if draw < 0.4 {
            &[GymBars]
        } else {
            &[GymBars, GymWalker, GymPress, GymWalker, GymPress]
        };
        let count = if g.area < 160. { 3 } else { 5 };
        for (i, model) in wanted.iter().take(count).enumerate() {
            self.somewhere(yard, g, *model, 0x91d1 + 0x101 * i as u32);
        }
    }
    /// The rule board by the way in and, round half of the playgrounds, a low picket fence;
    /// none where the map already has a fence, a wall or a path.
    fn surround(&mut self, yard: &mut Yard, place: &Place, g: &Ground) {
        let world = self.around.world;
        let t = &world.tiles[0].metadata;
        let fenced = !place.gym && g.area < 2600. && (place.fenced || unit(g.middle[0], g.middle[1], 0x91e0) < 0.55);
        // The nearest path can be well outside the playground.
        let to_path = |p: P2| paths(t).map(|(line, half)| away(line, p[0], p[1]) - half).fold(f64::MAX, f64::min);
        // The way in: the spot of the outline nearest to a path, away from its corners.
        let mut gate: Option<(f64, usize, f64)> = None;
        for (i, w) in g.ring.windows(2).enumerate() {
            let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            for k in 0..(len - 2.2).max(0.).ceil() as usize {
                let s = 1.1 + k as f64;
                let p = [w[0][0] + (w[1][0] - w[0][0]) * s / len, w[0][1] + (w[1][1] - w[0][1]) * s / len];
                if s < len - 1. && self.field(p, 0.3) {
                    // Within a metre of the nearest, chance decides.
                    let score = to_path(p).max(0.) + unit(p[0], p[1], 0x91e1);
                    if gate.is_none_or(|b| score < b.0) {
                        gate = Some((score, i, s));
                    }
                }
            }
        }
        let left = {
            let m = g.middle;
            g.ring.windows(2).map(|w| (w[0][0] - m[0]) * (w[1][1] - m[1]) - (w[1][0] - m[0]) * (w[0][1] - m[1])).sum::<f64>() > 0.
        };
        if let Some((_, i, s)) = gate {
            let (p, q) = (g.ring[i], g.ring[i + 1]);
            let len = (q[0] - p[0]).hypot(q[1] - p[1]);
            let d = [(q[0] - p[0]) / len, (q[1] - p[1]) / len];
            let within = if left { [-d[1], d[0]] } else { [d[1], -d[0]] };
            // Just inside, to be read from outside.
            for side in [1.45, -1.45, 2.4, -2.4] {
                let at = [p[0] + d[0] * (s + side) + within[0] * 0.4, p[1] + d[1] * (s + side) + within[1] * 0.4];
                if self.field(at, 0.4) && to_path(at) > 0.3 && g.holds(at, 0.2) {
                    let model = if place.gym { Model::GymRules } else { Model::PlayRules };
                    let bed = Bed { at, facing: [-within[0], -within[1]], cover: [-0.4, 0.4, -0.2, 0.2] };
                    if self.stands(yard, model, bed, g.design) {
                        break;
                    }
                }
            }
            // Room to come in.
            yard.beds.push(Bed { at: [p[0] + d[0] * s, p[1] + d[1] * s], facing: within, cover: [-0.8, 0.8, -1., 1.6] });
        }
        if !fenced {
            return;
        }
        for (i, w) in g.ring.windows(2).enumerate() {
            let (p, q) = (w[0], w[1]);
            let len = (q[0] - p[0]).hypot(q[1] - p[1]);
            let d = [(q[0] - p[0]) / len.max(1e-9), (q[1] - p[1]) / len.max(1e-9)];
            let door = gate.filter(|b| b.1 == i).map(|b| b.2);
            let parts = match door {
                Some(s) => vec![(0., s - GATE / 2.), (s + GATE / 2., len)],
                None => vec![(0., len)],
            };
            let facing = [d[1], -d[0]];
            for (a, b) in parts {
                let n = ((b - a) / BAY).round().max(1.) as usize;
                let wide = (b - a) / n as f64;
                let mut open = true;
                for k in 0..=n {
                    let start = [p[0] + d[0] * (a + k as f64 * wide), p[1] + d[1] * (a + k as f64 * wide)];
                    let at = |s: f64| [start[0] + d[0] * s, start[1] + d[1] * s];
                    let stands = k < n && wide > 0.25 && [0.05, wide / 2., wide - 0.05].iter().all(|s| {
                        let e = at(*s);
                        self.field(e, 0.12) && to_path(e) > 0.1 && !t.fences.iter().any(|f| away(&f.pts, e[0], e[1]) < 1.2)
                    });
                    if self.props.len() - yard.from >= PIECES {
                        return;
                    }
                    let level = |s: f64| { let e = at(s); world.ground(e[0], e[1]) };
                    if stands && (level(wide) - level(0.)).abs() < 0.3 * wide {
                        let mid = at(wide / 2.);
                        let (l, r) = (level(0.), level(wide));
                        let mut m = stretched(mid[0], mid[1], (l + r) / 2. - 0.01, facing[0].atan2(-facing[1]), [wide / BAY, 1., 1.]);
                        // Its rails follow the ground and its pickets stay upright.
                        m[1] = ((r - l) / BAY) as f32;
                        self.props.push(Prop { model: Model::PlayFence, design: g.design, matrix: m });
                        open = false;
                    } else if !open {
                        // The last bay's right end; at a corner the next side brings its own post.
                        let corner = k == n && door.is_none() && self.field(start, 0.12);
                        if !corner || i + 2 == g.ring.len() {
                            self.props.push(Prop { model: Model::PlayPost, design: g.design, matrix: matrix(start[0], start[1], world.ground(start[0], start[1]) - 0.01, facing[0].atan2(-facing[1])) });
                        }
                        open = true;
                    }
                }
            }
            if let Some(s) = door {
                let at = [p[0] + d[0] * s, p[1] + d[1] * s];
                self.props.push(Prop { model: Model::PlayGate, design: g.design, matrix: matrix(at[0], at[1], world.ground(at[0], at[1]) - 0.01, facing[0].atan2(-facing[1])) });
            }
        }
    }
}
fn widen(m: &mut [f32; 16], across: f64, deep: f64) {
    m[..3].iter_mut().for_each(|v| *v *= across as f32);
    m[8..11].iter_mut().for_each(|v| *v *= deep as f32);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_playground_lies_in_prague() {
        let all = places();
        assert!(all.len() > 2000 && all.iter().any(|p| p.gym) && all.iter().any(|p| p.has.len() > 3));
        for p in all {
            assert!(p.ring.len() == 1 || p.ring.len() > 2);
            assert!(p.ring.iter().all(|p| (14.2e6..14.8e6).contains(&p[0]) && (49.9e6..50.2e6).contains(&p[1])));
        }
    }
    #[test]
    fn a_bed_knows_what_lies_on_it() {
        let bed = Bed { at: [10., 20.], facing: [0.6, 0.8], cover: cover(Model::PlayTower) };
        assert!(bed.points(0.).all(|p| bed.has(p, 0.01) && !bed.has([p[0] + 20., p[1]], 0.01)));
        let slide = bed.place(0., 4.8);
        assert!(bed.has(slide, 0.) && !bed.has(bed.place(0., -4.8), 0.));
    }
    #[test]
    fn playground_bounds_keep_crossings_and_path_edges() {
        let area = bounds(&[[4., 2.], [8., 2.], [8., 6.], [4., 6.]]);
        assert!(overlaps(area, [0., 0., 5., 5.], 0.));
        assert!(!overlaps(area, [0., 0., 3., 5.], 0.));
        // Neither endpoint has to lie inside. The path edge, not its
        // centreline, must be clear of the equipment.
        let half = 1.5;
        for line in [
            [[0., 5.], [20., 5.]],
            [[1., 7.79], [15., 7.79]],
            [[2.21, 0.], [2.21, 8.]],
        ] {
            assert!(overlaps(area, bounds(&line), half + 0.5));
        }
        assert!(!overlaps(area, bounds(&[[0., 10.], [12., 10.]]), half + 0.5));
    }
    #[test]
    fn larger_grounds_hold_more() {
        let count = |area| wishes(area, |_| 0.6).len();
        assert!(count(40.) < count(120.) && count(120.) < count(400.) && count(400.) < count(900.));
        assert_eq!(plain(&[[0., 0.], [0.5, 0.], [9., 0.], [9., 9.], [0.2, 0.4]]).len(), 3);
    }
}
