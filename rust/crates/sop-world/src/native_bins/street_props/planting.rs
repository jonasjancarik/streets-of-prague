//! What grows in the front gardens of family houses: borders along the inside of the street
//! fence, arborvitae in rows, ivy or roses on the fence, and a rockery or a large rhododendron
//! on the lawn. All of it is made up. Older fences come with roses and perennials, later ones
//! with conifers; about a quarter of the gardens keep their bare lawn.
use super::{garden::stretched, *};
use crate::{
    bounded::in_polygon,
    villa_fences::{Part, Piece, Style},
};

/// Of one tile, so that a dense quarter leaves room for its neighbours.
pub(super) const PLANTS: usize = 700;
/// How far a border's middle lies behind the fence, or behind a hedge there.
const BEHIND: [f64; 2] = [0.80, 1.55];

impl Model {
    /// Half the length and depth of the earth that a planted piece brings.
    pub(crate) fn soil(self) -> Option<[f32; 2]> {
        match self {
            Model::BedRoses | Model::BedSummer | Model::BedShade | Model::BedEvergreen => Some([1.3, 0.5]),
            Model::Rockery => Some([1.2, 0.8]),
            Model::Rhododendron => Some([0.9, 0.8]),
            Model::Thuja => Some([0.45, 0.45]),
            _ => None,
        }
    }
    /// Where the lawn's grass doesn't stand, as `cover` in play.rs has it: beds, sand, rubber
    /// and what covers graves. The old Jewish cemetery is grown over.
    fn bare(self) -> Option<[f32; 4]> {
        use Model::*;
        if let Some([half, deep]) = self.soil() {
            return Some([-half, half, -deep, deep]);
        }
        Some(match self {
            Sandpit => [-1.76, 1.76, -1.76, 1.76],
            PlayTower | PlayHouse | PlaySwing | PlayNest | PlaySeesaw | PlayRoundabout | PlaySpinner | PlayPyramid | PlayLogs | GymBars => super::play::cover(self).map(|v| v as f32),
            GravesModern | GravesModernSecond | GravesMixed | GravesMixedSecond | GravesOld | GravesOldSecond | GravesJewish | GravesJewishSecond => [-2.3, 2.3, -1., 1.],
            GraveModern | GraveModernSecond | GravePillar | GraveObelisk | GraveCross | GraveTablet => [-0.5, 0.5, -1., 1.],
            TombPortal | TombChapel => [-1.5, 1.5, -1.7, 1.7],
            _ => return None,
        })
    }
}
/// A bare rectangle in the lawn, in the map's axes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bare {
    at: [f32; 2],
    row: [f32; 2],
    way: [f32; 2],
    rect: [f32; 4],
}
/// Further than any piece covers from its middle.
const REACH: f32 = 9.;
/// All of them on a tile, by x.
pub(crate) fn bare(props: &[super::Prop]) -> Vec<Bare> {
    let mut all: Vec<_> = props.iter().filter_map(|p| {
        let m = &p.matrix;
        let own = |a: f32, b: f32| { let s = a * a + b * b; [a / s, -b / s] };
        Some(Bare { at: [m[12], -m[14]], row: own(m[0], m[2]), way: own(m[8], m[10]), rect: p.model.bare()? })
    }).collect();
    all.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    all.shrink_to_fit();
    all
}
pub(crate) fn bare_at(all: &[Bare], x: f64, y: f64) -> bool {
    let (x, y) = (x as f32, y as f32);
    all[all.partition_point(|b| b.at[0] < x - REACH)..].iter().take_while(|b| b.at[0] < x + REACH).any(|b| {
        let (dx, dy) = (x - b.at[0], y - b.at[1]);
        let (u, v) = (dx * b.row[0] + dy * b.row[1], dx * b.way[0] + dy * b.way[1]);
        u > b.rect[0] && u < b.rect[1] && v > b.rect[2] && v < b.rect[3]
    })
}
#[derive(Clone, Copy, PartialEq)]
enum Garden {
    Lawn,
    Border([Model; 2]),
    Screen,
}
fn garden([x, y]: [f64; 2], style: Style) -> Garden {
    use Model::*;
    let later = matches!(style, Style::Mesh | Style::Frame | Style::Block);
    let (u, v) = (unit(x, y, 0x6b01), unit(x, y, 0x6b02));
    match u {
        u if u < 0.26 => Garden::Lawn,
        u if u < if later { 0.42 } else { 0.31 } => Garden::Screen,
        _ => Garden::Border(match ((v * 8.) as usize, later) {
            (0 | 1, false) => [BedRoses, BedRoses],
            (2, _) => [BedRoses, BedSummer],
            (3 | 4, false) | (3, true) => [BedSummer, BedSummer],
            (5, _) => [BedSummer, BedShade],
            (6, false) => [BedShade, BedShade],
            (0, true) => [BedRoses, BedEvergreen],
            (4, true) => [BedSummer, BedEvergreen],
            (7, false) => [BedShade, BedEvergreen],
            _ => [BedEvergreen, BedEvergreen],
        }),
    }
}

impl Placer<'_> {
    pub(super) fn planting(&mut self, cancelled: &impl Fn() -> bool) -> Result<()> {
        let a = self.around;
        let full = self.props.len() + PLANTS;
        let hedges: Vec<&[[f64; 2]]> = a.world.tiles[0].metadata.fences.iter().filter(|f| f.kind == "hedge").map(|f| &f.pts[..]).collect();
        // The pieces of a plot lie together.
        for pieces in a.world.villa_fences.chunk_by(|p, q| p.plot == q.plot) {
            ensure!(!cancelled(), "planting cancelled");
            let Some(plot) = a.plots.get(pieces[0].plot as usize).filter(|p| p.ring.len() > 2) else { continue };
            if self.props.len() + 40 > full {
                break;
            }
            let own = plot.ring[0];
            let style = pieces[0].style;
            let about = garden(own, style);
            let near = |points: &[[f64; 2]]| points.iter().any(|p| plot.ring.iter().any(|q| (p[0] - q[0]).abs() < 40. && (p[1] - q[1]).abs() < 40.));
            let hedges: Vec<_> = hedges.iter().copied().filter(|h| near(h)).collect();
            let gates: Vec<_> = pieces.iter().filter(|p| matches!(p.part, Part::Gate | Part::Wicket)).collect();
            let bays = || pieces.iter().filter(|p| p.part == Part::Bay).enumerate();
            self.climbers(own, style, bays());
            let share = 0.45 + 0.55 * unit(own[0], own[1], 0x6b03);
            for (k, bay) in bays() {
                // In stretches of two or three bays.
                if about == Garden::Lawn || unit(own[0] + (k / 3) as f64, own[1], 0x6b04) > share {
                    continue;
                }
                self.border(plot, bay, &gates, &hedges, about, k);
            }
            self.on_the_lawn(plot, pieces, &hedges, if about == Garden::Lawn { 0.5 } else { 1. });
        }
        Ok(())
    }
    /// Ivy or roses over a few bays in a row.
    fn climbers<'p>(&mut self, own: [f64; 2], style: Style, bays: impl Iterator<Item = (usize, &'p Piece)>) {
        let a = self.around;
        let u = unit(own[0], own[1], 0x6b05);
        let model = match u {
            u if u < 0.13 => Model::Ivy,
            u if u < 0.22 && !matches!(style, Style::Block | Style::Frame) => Model::ClimbingRose,
            _ => return,
        };
        let from = (unit(own[0], own[1], 0x6b06) * 4.) as usize;
        let count = 2 + (unit(own[0], own[1], 0x6b07) * 4.) as usize;
        for (_, p) in bays.skip(from).take(count) {
            let level = p.level(|x, y| a.world.ground(x, y));
            let (dx, dy) = (p.b[0] - p.a[0], p.b[1] - p.a[1]);
            // Not over the letter box.
            let boxed = self.props.iter().any(|b| b.model == Model::LetterBox && away(&[p.a, p.b], b.matrix[12].into(), (-b.matrix[14]).into()) < 0.4);
            if level.is_finite() && !boxed {
                let high = p.style.top() / 1.04;
                self.props.push(Prop { model, design: design(own[0], own[1]), matrix: stretched(p.a[0], p.a[1], level, dy.atan2(dx), [dx.hypot(dy) / 2.6, high, 1.]) });
            }
        }
    }
    fn border(&mut self, plot: &crate::villa_fences::Plot, bay: &Piece, gates: &[&Piece], hedges: &[&[[f64; 2]]], about: Garden, k: usize) {
        let (dx, dy) = (bay.b[0] - bay.a[0], bay.b[1] - bay.a[1]);
        let l = dx.hypot(dy);
        if l < 1.7 {
            return;
        }
        // The garden is on the left.
        let (u, inward) = ([dx / l, dy / l], [-dy / l, dx / l]);
        let at = |s: f64, off: f64| [bay.a[0] + u[0] * s + inward[0] * off, bay.a[1] + u[1] * s + inward[1] * off];
        let hedged = [0.2, 0.5, 0.8].into_iter().any(|s| {
            let [x, y] = at(s * l, 0.62);
            hedges.iter().any(|h| away(h, x, y) < 0.45)
        });
        let off = BEHIND[usize::from(hedged)];
        let ring = vec![plot.ring.clone()];
        let free = |p: [f64; 2]| {
            in_polygon(&ring, p[0], p[1])
                && self.grass(p[0], p[1], 0.35)
                && self.around.clear(p[0], p[1])
                && self.around.free_of_pieces(p[0], p[1], 0.35)
                && !self.taken.iter().any(|t| (t[0] - p[0]).hypot(t[1] - p[1]) < t[2] + 0.45)
                && !hedges.iter().any(|h| away(h, p[0], p[1]) < if about == Garden::Screen { 0.9 } else { 0.5 })
                // The way in, as wide as the gate and three metres deep.
                && !gates.iter().any(|g| {
                    let (gx, gy) = (g.b[0] - g.a[0], g.b[1] - g.a[1]);
                    let w = gx.hypot(gy);
                    let (px, py) = (p[0] - (g.a[0] + g.b[0]) / 2., p[1] - (g.a[1] + g.b[1]) / 2.);
                    ((px * gx + py * gy) / w).abs() < w / 2. + 0.15 && (py * gx - px * gy).abs() / w < 3.
                })
        };
        if !(0..5).all(|i| free(at(l * (0.08 + 0.21 * f64::from(i)), off))) {
            return;
        }
        let ground = |p: [f64; 2]| self.around.world.ground(p[0], p[1]);
        match about {
            Garden::Border(kinds) => {
                let model = kinds[usize::from(unit(plot.ring[0][0], plot.ring[0][1] + k as f64, 0x6b08) < 0.4)];
                // It follows the slope: the axes along and across are tilted to the ground.
                let (p, q, r, s) = (at(0.1 * l, off), at(0.9 * l, off), at(0.5 * l, off - 0.45), at(0.5 * l, off + 0.45));
                let [zp, zq, zr, zs] = [p, q, r, s].map(ground);
                if ![zp, zq, zr, zs].iter().all(|z| z.is_finite()) || (zp - zq).abs() > 0.3 * l || (zr - zs).abs() > 0.35 {
                    return;
                }
                let [x, y] = at(l / 2., off);
                // Its low front looks at the street, in some gardens at the house.
                let turned = unit(plot.ring[0][0], plot.ring[0][1], 0x6b09) < 0.5;
                let way = if turned { 1. } else { -1. };
                let mut m = stretched(x, y, (zp + zq + zr + zs) / 4. - 0.01, dy.atan2(dx) + if turned { 0. } else { TAU / 2. }, [l / 2.6, 1., 1.]);
                m[1] = (way * (zq - zp) / 0.8 / 2.6) as f32;
                // The model's z runs to the street, or to the house once it is turned round.
                m[9] = (way * (zr - zs) / 0.9) as f32;
                self.taken.push([x, y, 0.6]);
                self.props.push(Prop { model, design: design(plot.ring[0][0], plot.ring[0][1]), matrix: m });
            }
            Garden::Screen => {
                let n = (l / 0.95).round().max(1.);
                let mut row = Vec::new();
                for i in 0..n as usize {
                    let [x, y] = at(l * (i as f64 + 0.5) / n, off);
                    let z = ground([x, y]);
                    let (v, w) = (unit(x, y, 0x6b0a), unit(x, y, 0x6b0b));
                    if z.is_finite() && w > 0.06 && free([x, y]) {
                        // One row, planted together; no two alike, and one has died.
                        let tall = 0.62 + 0.4 * unit(plot.ring[0][0], plot.ring[0][1], 0x6b0c);
                        row.push(Prop { model: Model::Thuja, design: design(x, y), matrix: stretched(x, y, z - 0.02, TAU * v, [0.95 + 0.15 * w, tall * (0.9 + 0.2 * v), 0.95 + 0.15 * w]) });
                    }
                }
                self.props.extend(row);
            }
            Garden::Lawn => {}
        }
    }
    /// A rockery or a rhododendron between the street and the house.
    fn on_the_lawn(&mut self, plot: &crate::villa_fences::Plot, pieces: &[Piece], hedges: &[&[[f64; 2]]], often: f64) {
        let own = plot.ring[0];
        let u = unit(own[0], own[1], 0x6b10) / often;
        let (model, r) = match u {
            u if u < 0.16 => (Model::Rockery, 1.25),
            u if u < 0.38 => (Model::Rhododendron, 1.0),
            u if u < 0.46 => (Model::Thuja, 0.6),
            _ => return,
        };
        let fronts: Vec<_> = pieces.iter().filter(|p| p.part != Part::End).collect();
        if fronts.is_empty() {
            return;
        }
        let ring = vec![plot.ring.clone()];
        let mut random = Random::new(seed(own[0], own[1]) ^ 0x6b11);
        for _ in 0..12 {
            let p = fronts[((random.next_unit() * fronts.len() as f64) as usize).min(fronts.len() - 1)];
            let (dx, dy) = (p.b[0] - p.a[0], p.b[1] - p.a[1]);
            let l = dx.hypot(dy).max(1e-6);
            let (along, off) = (random.next_unit() * l, 2.2 + r + 3. * random.next_unit());
            let turn = random.next_unit();
            let (x, y) = (p.a[0] + (dx * along - dy * off) / l, p.a[1] + (dy * along + dx * off) / l);
            let edge = (0..plot.ring.len()).map(|i| away(&[plot.ring[i], plot.ring[(i + 1) % plot.ring.len()]], x, y)).fold(f64::INFINITY, f64::min);
            let gated = fronts.iter().any(|g| matches!(g.part, Part::Gate | Part::Wicket) && {
                let (gx, gy) = (g.b[0] - g.a[0], g.b[1] - g.a[1]);
                let w = gx.hypot(gy).max(1e-6);
                (((x - (g.a[0] + g.b[0]) / 2.) * gx + (y - (g.a[1] + g.b[1]) / 2.) * gy) / w).abs() < w / 2. + r
            });
            if edge < r + 0.3 || gated || hedges.iter().any(|h| away(h, x, y) < r + 0.6) || self.around.under_boughs(x, y, r) || !in_polygon(&ring, x, y) || !self.grass(x, y, r) || !self.fits([x, y], r) {
                continue;
            }
            let z = self.around.world.ground(x, y);
            let size = 0.78 + 0.34 * turn;
            let size = if model == Model::Rockery { [0.9 + 0.2 * turn, 1., 1.] } else { [size; 3] };
            // The rockery looks at the street.
            let angle = if model == Model::Rockery { dy.atan2(dx) } else { TAU * turn };
            self.taken.push([x, y, r]);
            self.props.push(Prop { model, design: design(x, y), matrix: stretched(x, y, z - 0.03, angle, size) });
            return;
        }
    }
}
