//! Garages, sheds and transformer houses. They are plain boxes: their walls get neither
//! windows nor a front door with steps, and one side of each gets the doors that belong to it
//! (native_bins/street_props/yards.rs), the one that a car can reach.
use super::{
    frontage::meet,
    placement::{Wall, ground, inside, mapped_wall, top_at},
    *,
};
type P2 = [f64; 2];

/// What OpenStreetMap calls a building, as far as it matters here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    Garage,
    Garages,
    Carport,
    Shed,
    Hut,
    Service,
    Yes,
    #[default]
    #[serde(other)]
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Yard {
    Garage,
    /// A small building that nobody lives in.
    Store,
    /// A transformer or a pumping station.
    Service,
    /// A piece on a low wall of a house (extensions.rs).
    House(Part),
}
/// What hangs on the low blank walls of houses. `level` and `top` are its own lower and upper edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Garage,
    Door,
    Window,
    Vent,
    Pipe,
    Gutter,
    /// The sheet metal along the top of a wall under a flat roof.
    Edge,
}
/// A stretch of wall that takes one door. `at` is on the wall's line, in map axes.
#[derive(Clone, Copy, Debug)]
pub struct Front {
    pub kind: Yard,
    pub at: P2,
    pub normal: P2,
    pub width: f64,
    /// The highest ground before the door, and the lowest edge of the roof over it.
    pub level: f64,
    pub top: f64,
    /// The wall ends level, under a flat roof.
    pub flat: bool,
    /// A road or a lane leads past.
    pub lane: bool,
    /// The same for all pieces of one house, and the triangle of the shell they hang on.
    pub paint: u16,
    pub parent: u32,
}
/// Doors of yard buildings on one tile, then pieces on the walls of houses.
pub const DOORS: usize = 192;
pub const HOUSES: usize = 640;
pub const LIMIT: usize = DOORS + HOUSES;
/// How far a car comes to its garage, and the narrowest wall with a garage door or a small one.
const LANE: f64 = 16.;
const CAR: f64 = 2.2;
const PERSON: f64 = 1.25;

fn area(ring: &[P2]) -> f64 {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>().abs() / 2.
}
fn yard(s: &Shape) -> Option<(Yard, f64)> {
    let size = s.rings.first().map_or(0., |r| area(r));
    if s.part || s.minh > 0.5 || size < 3. {
        return None;
    }
    let kind = match s.kind {
        Use::Garage | Use::Garages | Use::Carport if s.h < 6. => Yard::Garage,
        Use::Service if size < 90. && s.h < 6. => Yard::Service,
        Use::Shed | Use::Hut if size < 90. && s.h < 5. => Yard::Store,
        // What the map has no word for, and is no larger than a double garage.
        Use::Yes if size < 45. && s.h < 4.3 => Yard::Store,
        _ => return None,
    };
    Some((kind, size))
}
/// Garages are roofed with tar paper, whatever colour the map gives their roofs: grey, here
/// and there with a trace of the old paint, and no two neighbours quite alike.
pub(super) fn tar(input: &Inputs, vertices: &mut [Vertex], codes: &[u8], work: &mut u64) -> Result<()> {
    const CELL: f64 = 16.;
    let mut cells = std::collections::HashMap::<(i64, i64), Vec<usize>>::new();
    for (i, s) in input.shapes.iter().enumerate() {
        if yard(s).is_some_and(|(kind, _)| kind != Yard::Store) {
            let [x0, y0, x1, y1] = s.bounds.map(|v| (v / CELL).floor() as i64);
            charge(work, ((x1 - x0 + 1) * (y1 - y0 + 1)) as u64)?;
            for x in x0..=x1 {
                for y in y0..=y1 {
                    cells.entry((x, y)).or_default().push(i);
                }
            }
        }
    }
    if cells.is_empty() {
        return Ok(());
    }
    charge(work, codes.len() as u64)?;
    for (t, _) in codes.iter().enumerate().filter(|(_, c)| matches!(**c & 15, 5..=7)) {
        let p = &vertices[t * 3..t * 3 + 3];
        let middle = |i: usize| p.iter().map(|v| f64::from(v.position[i])).sum::<f64>() / 3.;
        let at = [middle(0), -middle(2)];
        let Some(near) = cells.get(&((at[0] / CELL).floor() as i64, (at[1] / CELL).floor() as i64)) else { continue };
        charge(work, near.iter().map(|&i| input.shapes[i].rings.iter().map(Vec::len).sum::<usize>() as u64).sum())?;
        let Some(&i) = near.iter().find(|&&i| inside(at, &input.shapes[i].rings)) else { continue };
        let b = input.shapes[i].bounds;
        let own = ((b[0] * 1.37 + b[1] * 0.71).sin() * 43758.5453).rem_euclid(1.);
        for v in &mut vertices[t * 3..t * 3 + 3] {
            let grey = v.color[0] * 0.3 + v.color[1] * 0.59 + v.color[2] * 0.11;
            let tar = (0.075 + 0.085 * own) as f32;
            for (c, tone) in v.color.iter_mut().zip([1.02f32, 1., 0.95]) {
                *c = tar * tone * 0.8 + *c * (0.13 / grey.max(0.13)) * 0.2;
            }
        }
    }
    Ok(())
}
/// The roads, lanes and paved yards of a tile, as far as a car or a person needs them.
pub(super) struct Ways {
    lanes: Vec<[P2; 2]>,
    /// Each with its bounds and how well one drives on it.
    paved: Vec<([f64; 4], Polygon, f64)>,
}
impl Ways {
    pub(super) fn new(world: &World) -> Self {
        let tile = world.tiles.first().map(|t| &t.metadata);
        let lanes = tile
            .into_iter()
            .flat_map(|t| &t.drive)
            .filter(|s| !s.tunnel && !s.bridge)
            .flat_map(|s| s.pts.windows(2).map(|p| [[p[0][0], p[0][1]], [p[1][0], p[1][1]]]))
            .collect::<Vec<_>>();
        // Most yards between garages are in the map only as tarmac, without a line to drive along.
        let paved = tile
            .into_iter()
            .flat_map(|t| {
                let of = |map: &'_ std::collections::BTreeMap<String, Vec<Polygon>>, key: &str, worth: f64| map.get(key).into_iter().flatten().cloned().map(|p| (p, worth)).collect::<Vec<_>>();
                [("road", 1.), ("sett", 1.), ("pavement_asphalt", 0.8), ("dirt", 0.8), ("pavement", 0.5), ("path", 0.2)]
                    .into_iter()
                    .flat_map(|(k, worth)| of(&t.roads, k, worth))
                    .chain(of(&t.areas, "parking", 1.))
                    .collect::<Vec<_>>()
            })
            .map(|(p, worth)| {
                let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
                for q in p.iter().flatten() {
                    b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
                }
                (b, p, worth)
            })
            .collect::<Vec<_>>();
        Self { lanes, paved }
    }
    /// How far before a place on a wall the next lane is, unless something is in the way, and
    /// how much of the ground between is paved. `at` gives the point so many metres before it.
    pub(super) fn reach(&self, at: impl Fn(f64) -> P2, shut: impl Fn(P2, P2) -> bool, work: &mut u64) -> (Option<f64>, f64) {
        *work += self.lanes.len() as u64;
        let (a, b) = (at(0.3), at(LANE));
        let hit = self.lanes.iter().filter_map(|l| meet(a, b, l[0], l[1])).fold(f64::INFINITY, f64::min);
        let hit = (hit.is_finite() && !shut(a, [a[0] + (b[0] - a[0]) * hit, a[1] + (b[1] - a[1]) * hit])).then_some(hit * LANE);
        let mut tarmac = 0.;
        for out in [1.2, 2.8, 4.5] {
            let p = at(out);
            let mut best = 0f64;
            for (b, rings, worth) in &self.paved {
                *work += 1;
                if p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3] && *worth > best {
                    *work += rings.iter().map(Vec::len).sum::<usize>() as u64;
                    if inside(p, rings) {
                        best = *worth;
                    }
                }
            }
            tarmac += best;
        }
        (hit, tarmac)
    }
}
/// Part of one wall in front of one building.
struct Run {
    shape: usize,
    wall: usize,
    at: P2,
    normal: P2,
    from: f64,
    to: f64,
    score: f64,
    lane: bool,
}

/// Which walls stay plain, by their place in `walls`, and where the doors go.
pub(super) fn prepare(world: &World, input: &Inputs, vertices: &[Vertex], attrs: &[[f32; 4]], walls: &[Wall], work: &mut u64) -> Result<(Vec<usize>, Vec<Front>)> {
    let yards = input.shapes.iter().enumerate().filter_map(|(i, s)| yard(s).map(|y| (i, y))).collect::<Vec<_>>();
    let mut plain = Vec::new();
    let mut runs = Vec::<Run>::new();
    if yards.is_empty() {
        return Ok((plain, Vec::new()));
    }
    let ways = Ways::new(world);
    for (n, w) in walls.iter().enumerate() {
        charge(work, yards.len() as u64)?;
        let along = [(w.b[0] - w.a[0]) / w.length, (w.b[1] - w.a[1]) / w.length];
        // A place on the wall, `out` metres before it, in map axes.
        let at = |s: f64, out: f64| [w.a[0] + along[0] * (w.from + s) + w.nx * out, -(w.a[1] + along[1] * (w.from + s) + w.nz * out)];
        let length = w.to - w.from;
        let (p, q) = (at(0., 0.), at(length, 0.));
        let touches = |b: &[f64; 4], r: f64| (0..2).all(|i| p[i].min(q[i]) < b[i + 2] + r && p[i].max(q[i]) > b[i] - r);
        let mine = yards.iter().filter(|(i, _)| touches(&input.shapes[*i].bounds, 0.6)).collect::<Vec<_>>();
        if mine.is_empty() || length < 0.4 || attrs[w.tris[0] * 3][3] >= 5. {
            continue;
        }
        charge(work, input.shapes.len() as u64)?;
        let near = input.shapes.iter().enumerate().filter(|(_, s)| !s.part && touches(&s.bounds, 6.)).collect::<Vec<_>>();
        let steps = (length / 0.25).ceil().clamp(2., 800.) as usize;
        charge(work, steps as u64 * near.iter().map(|(_, s)| s.rings.iter().map(Vec::len).sum::<usize>() as u64).sum::<u64>())?;
        let behind = |s: f64| {
            let p = at(s, -0.45);
            let mut found = None;
            for (i, s) in near.iter().filter(|(_, s)| inside(p, &s.rings)) {
                if !mine.iter().any(|(k, _)| k == i) || s.part {
                    return None;
                }
                found = Some(*i);
            }
            found
        };
        let owners = (0..steps).map(|k| behind((k as f64 + 0.5) / steps as f64 * length)).collect::<Vec<_>>();
        if owners.iter().flatten().count() * 5 < steps * 3 || mapped_wall(vertices, w, input) {
            continue;
        }
        plain.push(n);
        let mut k = 0;
        while k < steps {
            let end = (k..steps).find(|&e| owners[e] != owners[k]).unwrap_or(steps);
            let (from, to) = (k as f64 / steps as f64 * length, end as f64 / steps as f64 * length);
            let owner = owners[k];
            k = end;
            let Some(shape) = owner.filter(|_| to - from >= PERSON) else { continue };
            let middle = (from + to) / 2.;
            // Another building or a yard wall too close in front leaves no way in.
            let free = [0.7, 1.6, 2.8, 4.2, 5.6].into_iter().take_while(|d| !near.iter().any(|(i, s)| *i != shape && inside(at(middle, *d), &s.rings))).last().unwrap_or(0.);
            if free < 0.7 {
                continue;
            }
            let shut = |a: P2, end: P2| near.iter().any(|(i, s)| *i != shape && s.rings.iter().any(|r| (0..r.len()).any(|i| meet(a, end, r[i], r[(i + 1) % r.len()]).is_some())));
            let mut looked = 0;
            let (hit, tarmac) = ways.reach(|out| at(middle, out), shut, &mut looked);
            charge(work, looked)?;
            let lane = hit.is_some() || tarmac >= 1.8;
            // A single garage is entered at its narrow end.
            let size = yards.iter().find(|(i, _)| *i == shape).map_or(0., |y| y.1.1);
            let broad = size < 45. && (to - from).powi(2) > size * 1.25;
            let score = hit.map_or(0., |m| 14. - m / LANE * 6.) + tarmac * 7. + free - if broad { 9. } else { 0. };
            runs.push(Run { shape, wall: n, at: at(middle, 0.), normal: [w.nx, -w.nz], from, to, score, lane });
        }
    }
    // Neighbours open the same way: what speaks for a side speaks for it along the whole row.
    charge(work, (runs.len() * runs.len()) as u64)?;
    let agreed = runs.iter().map(|r| {
        let row = runs.iter().filter(|o| o.shape != r.shape && (o.at[0] - r.at[0]).hypot(o.at[1] - r.at[1]) < 11. && o.normal[0] * r.normal[0] + o.normal[1] * r.normal[1] > 0.94);
        r.score + row.map(|o| o.score * 0.4).sum::<f64>()
    }).collect::<Vec<_>>();
    for (r, score) in runs.iter_mut().zip(agreed) {
        r.score = score;
    }
    runs.sort_by(|a, b| a.shape.cmp(&b.shape).then(b.score.total_cmp(&a.score)).then(a.wall.cmp(&b.wall)).then(a.from.total_cmp(&b.from)));
    let mut out = Vec::new();
    let mut last = usize::MAX;
    for r in &runs {
        let first = r.shape != last;
        last = r.shape;
        let (kind, size) = yards.iter().find(|(i, _)| *i == r.shape).map(|y| y.1).context("a yard building without its use")?;
        // Only a whole row under one roof opens on more than one side.
        let row = kind == Yard::Garage && size > 60.;
        if !first && !(row && r.lane && r.to - r.from > 5.) {
            continue;
        }
        let w = &walls[r.wall];
        let along = [(w.b[0] - w.a[0]) / w.length, (w.b[1] - w.a[1]) / w.length];
        let length = r.to - r.from;
        let bays = if kind == Yard::Garage && length > 5. { (length / 3.05).round().max(1.) } else { 1. };
        let width = length / bays;
        for k in 0..bays as usize {
            if out.len() == DOORS {
                return Ok((plain, out));
            }
            let s = r.from + (k as f64 + 0.5) * width;
            let at = |s: f64, out: f64| [w.a[0] + along[0] * (w.from + s) + w.nx * out, -(w.a[1] + along[1] * (w.from + s) + w.nz * out)];
            let half = (width / 2. - 0.12).min(1.3);
            let edge = [-1., -0.5, 0., 0.5, 1.].map(|k| top_at(attrs, w, s + k * half) + w.base);
            let (low, high) = edge.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, v| (m.0.min(*v), m.1.max(*v)));
            let mut level = f64::NEG_INFINITY;
            for k in [-1., 0., 1.] {
                let [x, y] = at(s + k * half, 0.35);
                level = level.max(ground(world, x, y)?);
            }
            if !low.is_finite() || low - level < 1.75 {
                continue;
            }
            out.push(Front { kind, at: at(s, 0.), normal: [w.nx, -w.nz], width, level, top: low, flat: high - low < 0.1, lane: r.lane, paint: 0, parent: w.tris[0] as u32 });
        }
    }
    Ok((plain, out))
}
/// The doors of the tile's OpenStreetMap buildings after those of the surveyed ones, where the
/// two do not lie on each other.
pub(super) fn join(mine: &mut Vec<Front>, other: Vec<Front>) {
    let have = mine.len();
    for f in other {
        let twice = matches!(f.kind, Yard::House(_)) && mine[..have].iter().any(|o| (o.at[0] - f.at[0]).hypot(o.at[1] - f.at[1]) < (o.width + f.width) / 2. && o.level < f.top && f.level < o.top);
        if !twice && mine.len() < LIMIT {
            mine.push(f);
        }
    }
}
/// Whether a car fits through.
impl Front {
    pub fn drive_in(&self) -> bool {
        self.width >= CAR && self.top - self.level >= 1.95 && (matches!(self.kind, Yard::Garage | Yard::House(Part::Garage)) || self.kind == Yard::Store && self.lane && self.width >= 2.5)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_nobody_lives_in_is_a_yard_building() {
        let shape = |kind: &str, side: f64, h: f64| {
            serde_json::from_value::<Shape>(serde_json::json!({"kind":kind,"h":h,"rings":[[[0.,0.],[side,0.],[side,6.],[0.,6.]]]})).unwrap()
        };
        let kind = |s: &Shape| yard(s).map(|y| y.0);
        assert_eq!(kind(&shape("garage", 3., 2.7)), Some(Yard::Garage));
        assert_eq!(kind(&shape("garages", 40., 3.)), Some(Yard::Garage));
        assert_eq!(kind(&shape("service", 5., 3.5)), Some(Yard::Service));
        assert_eq!(kind(&shape("yes", 5., 3.)), Some(Yard::Store));
        for home in [shape("yes", 9., 3.), shape("yes", 5., 6.5), shape("house", 5., 3.), shape("kiosk", 3., 3.), shape("garages", 40., 14.)] {
            assert_eq!(kind(&home), None);
        }
        assert_eq!(kind(&serde_json::from_str::<Shape>(r#"{"h":3,"rings":[[[0,0],[4,0],[4,4],[0,4]]]}"#).unwrap()), None);
    }
}
