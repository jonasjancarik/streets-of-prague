//! Small, cosmetic pavement objects. Anchor them to the *original* furniture
//! sites in the tile worker so they stay put when a bin is knocked over.
use crate::{
    bounded::World,
    furniture_placement::{Kind, Spot},
    native_benches,
    tree_instances::{Random, lattice_seed},
};
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3};
use std::f64::consts::TAU;

const LIMIT: usize = 192;
pub(super) const MAX_BYTES: usize = LIMIT * size_of::<Piece>();
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Item {
    Sack,
    Carton,
    Cup,
    Ticket,
    Filter,
    Can,
    PizzaBox,
    DogBag,
    Leaflet,
    Bottle,
    Napkin,
}
impl Item {
    pub const COUNT: usize = 11;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Sack, Self::Carton, Self::Cup, Self::Ticket, Self::Filter, Self::Can,
        Self::PizzaBox, Self::DogBag, Self::Leaflet, Self::Bottle, Self::Napkin,
    ];
    pub fn radius(self) -> f64 {
        [0.245, 0.30, 0.09, 0.082, 0.022, 0.075, 0.265, 0.06, 0.13, 0.15, 0.045][self as usize]
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub item: Item,
    pub matrix: [f32; 16],
}

/// Something people stand at: a piece of furniture, or the pavement beside a tram.
struct Place {
    x: f64,
    y: f64,
    floor: Option<f64>,
    angle: f64,
    kind: Option<Kind>,
    /// Along the standing tram, and how far to its right the pavement begins.
    stop: Option<[f64; 3]>,
}
// Fit a plane using the actual terrain. Check the edges too, since the centre
// alone would admit a cup straddling a kerb, or a box protruding into traffic.
fn pose(
    x: f64,
    y: f64,
    angle: f64,
    radius: f64,
    sample: &impl Fn(f64, f64) -> Option<f64>,
) -> Option<[f32; 16]> {
    let r = radius.max(0.08);
    let h = sample(x, y)?;
    let a = sample(x - r, y)?;
    let b = sample(x + r, y)?;
    let c = sample(x, y - r)?;
    let d = sample(x, y + r)?;
    let (dx, dy) = ((b - a) / (2. * r), (d - c) / (2. * r));
    if !(dx.hypot(dy) < 0.15 && (a + b - 2. * h).abs() < 0.012 && (c + d - 2. * h).abs() < 0.012) {
        return None;
    }
    let t = r * std::f64::consts::FRAC_1_SQRT_2;
    for (u, v) in [(t, t), (-t, t), (-t, -t), (t, -t)] {
        if (sample(x + u, y + v)? - h - dx * u - dy * v).abs() > 0.006 {
            return None;
        }
    }
    let (s, c) = angle.sin_cos();
    let up = DVec3::new(-dx, 1., dy).normalize();
    let along = DVec3::new(c, c * dx + s * dy, -s).normalize();
    let m = DMat4::from_cols(
        along.extend(0.),
        up.extend(0.),
        along.cross(up).extend(0.),
        DVec3::new(x, h + 0.004, -y).extend(1.),
    )
    .as_mat4();
    m.is_finite().then(|| m.to_cols_array())
}

pub(super) fn prepare(
    world: &World,
    seats: &native_benches::Receipt,
    spots: &[Spot],
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<Piece>> {
    let mut pieces = Vec::<Piece>::new();
    let sample = |x, y| {
        let occupied = seats.standing_cell(0, x, y, 0, |_| false);
        (world.placement_raw(x, y, occupied) == 0
            && world.road_at(x, y) == Some(false)
            && world.water_at(x, y) == Some(false))
        .then(|| world.ground(x, y))
        .filter(|h| h.is_finite())
    };
    let stops = world.tiles[0].metadata.native_paint.iter().flat_map(|p| &p.stops);
    let places = spots
        .iter()
        .map(|p| Place { x: p.x, y: p.y, floor: Some(p.z), angle: p.angle, kind: Some(p.kind), stop: None })
        .chain(stops.map(|s| Place { x: s.x, y: s.y, floor: None, angle: s.ang, kind: None, stop: Some([s.from, s.to.min(s.from + 22.), s.far]) }));
    for p in places {
        let chance = match p.kind {
            Some(Kind::Plastic | Kind::Paper) => 0.55,
            Some(Kind::Bin) => 0.62,
            Some(Kind::Bench) => 0.3,
            Some(Kind::Glass | Kind::ClearGlass) => 0.5,
            Some(Kind::TicketMachine | Kind::TouchTicketMachine | Kind::ParkingMachine) => 0.45,
            Some(Kind::DogBags) => 0.4,
            None => 0.85,
            _ => continue,
        };
        if pieces.len() == LIMIT {
            break;
        }
        ensure!(!cancelled(), "pavement detail cancelled");
        let mut r = Random::new(lattice_seed(
            (p.x * 10.).round() as i32,
            (p.y * 10.).round() as i32,
            0,
        ));
        if r.next_unit() >= chance {
            continue;
        }
        let (s, c) = p.angle.sin_cos();
        let mut offer = |item: Item, u: f64, v: f64, turn: f64| -> Result<bool> {
            let (x, y) = (p.x + c * u + s * v, p.y + s * u - c * v);
            let radius = item.radius();
            if pieces.len() == LIMIT
                || pieces.iter().any(|q| {
                    (x - f64::from(q.matrix[12])).hypot(y + f64::from(q.matrix[14]))
                        < radius + q.item.radius()
                })
                || world.positive_deck_at(x, y) != Some(false)
                || world.pavement_fences_blocked(x, y, radius)
            {
                return Ok(false);
            }
            let Some(matrix) = pose(x, y, p.angle + turn, radius, &sample) else {
                return Ok(false);
            };
            if p.floor.is_some_and(|z| (f64::from(matrix[13]) - z).abs() > 0.18) {
                return Ok(false);
            }
            if pieces.len() == pieces.capacity() {
                pieces.try_reserve_exact((LIMIT - pieces.len()).min(8))?;
            }
            pieces.push(Piece { item, matrix });
            Ok(true)
        };
        let side = if r.next_unit() < 0.5 { 1. } else { -1. };
        if matches!(p.kind, Some(Kind::Paper | Kind::Plastic)) {
            let item = if p.kind == Some(Kind::Paper) {
                Item::Carton
            } else {
                Item::Sack
            };
            // End of a recycling row, or one corner if both sides are taken.
            for (u, v) in [(1.19, 0.), (-1.19, 0.), (0.46, 1.08), (-0.46, -1.08)] {
                let turn = (r.next_unit() - 0.5) * 0.75 + if v * side < 0. { TAU / 2. } else { 0. };
                if offer(item, u * side, v * side, turn)? {
                    break;
                }
            }
            continue;
        }
        if matches!(p.kind, Some(Kind::Glass | Kind::ClearGlass)) {
            // Bottles that did not fit are left standing by the container.
            for i in 0..1 + (r.next_unit() * 3.) as u8 {
                offer(Item::Bottle, side * (0.9 + 0.33 * f64::from(i)), 0.25 + r.next_unit() * 0.6, r.next_unit() * TAU)?;
            }
            continue;
        }
        // What lies here: how likely, and how far out from the middle.
        let (near, reach, table): (f64, f64, &[(Item, f64)]) = match p.kind {
            Some(Kind::Bin) => (0.42, 0.55, &[
                (Item::Cup, 0.3), (Item::Ticket, 0.2), (Item::Can, 0.24), (Item::Napkin, 0.36),
                (Item::PizzaBox, 0.11), (Item::DogBag, 0.12), (Item::Bottle, 0.1),
            ]),
            Some(Kind::Bench) => (0.7, 0.5, &[
                (Item::Can, 0.3), (Item::Cup, 0.25), (Item::Napkin, 0.3), (Item::Bottle, 0.2), (Item::PizzaBox, 0.05),
            ]),
            Some(Kind::DogBags) => (0.4, 0.9, &[(Item::DogBag, 0.9)]),
            Some(_) => (0.5, 0.9, &[(Item::Ticket, 0.9), (Item::Ticket, 0.45), (Item::Leaflet, 0.2)]),
            // A stop: people wait, finish a cigarette and board.
            None => (0.6, 1., &[
                (Item::Ticket, 0.7), (Item::Ticket, 0.5), (Item::Leaflet, 0.45), (Item::Cup, 0.35),
                (Item::Can, 0.25), (Item::Napkin, 0.5), (Item::Ticket, 0.4),
            ]),
        };
        for &(item, share) in table {
            if r.next_unit() < share {
                let (a, b) = (r.next_unit(), r.next_unit());
                let (u, v) = match p.stop {
                    Some([from, to, side]) => (-from - a * (to - from), side + 0.35 + b * 2.4),
                    None => (side * (near + a * reach), (if p.kind == Some(Kind::Bin) { 0.3 } else { -0.2 }) + b * (0.5 + 0.5 * reach)),
                };
                offer(item, u, v, r.next_unit() * TAU)?;
            }
        }
        let ends = match p.kind {
            Some(Kind::Bin | Kind::Bench) => 5.,
            None => 9.,
            _ => 2.,
        };
        let (u, v) = match p.stop {
            Some([from, to, side]) => (-from - r.next_unit() * (to - from), side + 0.9 + r.next_unit()),
            None => (side * near, 0.4 + r.next_unit() * 0.5),
        };
        for _ in 0..(r.next_unit() * ends) as u8 {
            offer(
                Item::Filter,
                u + (r.next_unit() - 0.5) * (0.56 + 0.4 * reach),
                v + (r.next_unit() - 0.5) * (0.38 + 0.4 * reach),
                r.next_unit() * TAU,
            )?;
        }
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pavement_detail_follows_slopes_and_rejects_bad_edges() {
        let floor = |x: f64, y: f64| Some(10. + 0.08 * x - 0.04 * y);
        let m = pose(0., 0., 1.4, 0.30, &floor).unwrap();
        assert_eq!(Some(m), pose(0., 0., 1.4, 0.30, &floor));
        let matrix = glam::Mat4::from_cols_array(&m);
        assert!((matrix.determinant() - 1.).abs() < 1e-5);
        for corner in [[0.15, 0., 0.23], [-0.18, 0., -0.14]] {
            let p = matrix.transform_point3(corner.into());
            assert!((f64::from(p.y) - floor(p.x.into(), (-p.z).into()).unwrap() - 0.004).abs() < 1e-5);
        }
        assert!(pose(0., 0., 0., 0.30, &|x, y| (x + y < 0.4).then_some(0.)).is_none());
        assert!(pose(0., 0., 0., 0.30, &|x, _| Some(if x > 0.1 { 0.12 } else { 0. })).is_none());
        assert!(pose(0., 0., 0., 0.30, &|_, _| Some(f64::NAN)).is_none());
    }
}
