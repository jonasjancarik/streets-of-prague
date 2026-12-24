//! Where dirt gathers. One RGBA texel per half metre tells the paving shaders
//! how far a spot is from the kerb, from a house wall and from the middle of a
//! driving lane, and whether people, parked cars or a tree leave their traces there.
//!
//! - R: distance to the kerb, positive on the carriageway (`KERB` metres to 0 and 1)
//! - G: distance to a house wall, 0 indoors (`WALL` metres to 1)
//! - B: 0.5 is a plain spot; up to 1 where cars park or people wait, down to 0 under a tree
//! - A: distance to the nearest lane centre (`LANE` metres to 1, also where nobody drives)
use super::{MAX_EXTENT, Work};
use crate::{bounded::{Polygon, World}, roads};
use anyhow::{Context, Result, ensure};
use sop_core::network::offset_point;

pub const STEP: f64 = 0.5;
pub const KERB: f64 = 3.2;
pub const WALL: f64 = 2.5;
pub const LANE: f64 = 2.5;
const PLAIN: u8 = 128;
type Point = [f64; 2];

pub struct Cues {
    pub side: u32,
    pub texels: Vec<u8>,
    pub weeds: Vec<super::weeds::Weed>,
}
/// A bin, stop, bench or tree and how strongly it marks the ground around it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gather {
    at: [f32; 2],
    radius: f32,
    /// Above zero for people and cars, below for leaves and soil.
    weight: f32,
}
/// Map corners carry rounding: some tiles are 250.00000000000023 m wide, and all
/// must fill the same place in the renderer's atlas.
pub fn side(box_: [f64; 4]) -> usize {
    ((box_[2] - box_[0]) / STEP - 1e-6).ceil() as usize
}
/// The texels plus the carriageway mask that signs them.
pub(super) fn bytes(box_: [f64; 4]) -> usize {
    let n = side(box_);
    n * n * 5
}

struct Field<'a, 'b> {
    corner: Point,
    n: usize,
    texels: Vec<u8>,
    work: &'a mut Work<'b>,
}
impl Field<'_, '_> {
    fn span(&self, axis: usize, low: f64, high: f64) -> std::ops::Range<usize> {
        let at = |v: f64| ((v - self.corner[axis]) / STEP - 0.5).ceil().clamp(0., self.n as f64) as usize;
        at(low)..at(high + STEP)
    }
    fn visit(&mut self, low: Point, high: Point, mut f: impl FnMut(Point, &mut [u8])) -> Result<()> {
        let (columns, rows) = (self.span(0, low[0], high[0]), self.span(1, low[1], high[1]));
        self.work.take((columns.len() * rows.len()) as u64)?;
        for j in rows {
            let y = self.corner[1] + (j as f64 + 0.5) * STEP;
            for i in columns.clone() {
                let x = self.corner[0] + (i as f64 + 0.5) * STEP;
                f([x, y], &mut self.texels[(j * self.n + i) * 4..][..4]);
            }
        }
        Ok(())
    }
    /// Keep the least distance to the segment in one channel.
    fn segment(&mut self, a: Point, b: Point, channel: usize, reach: f64, scale: f64) -> Result<()> {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        ensure!(length.is_finite() && length < 1e5, "ground cue segment");
        // A long diagonal would otherwise visit its whole bounding box.
        let pieces = (length / 8.).ceil().max(1.) as usize;
        for k in 0..pieces {
            let at = |k: usize| {
                let t = k as f64 / pieces as f64;
                [a[0] + dx * t, a[1] + dy * t]
            };
            let (p, q) = (at(k), at(k + 1));
            let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
            let square = (ex * ex + ey * ey).max(1e-12);
            self.visit(
                std::array::from_fn(|i| p[i].min(q[i]) - reach),
                std::array::from_fn(|i| p[i].max(q[i]) + reach),
                |[x, y], texel| {
                    let t = (((x - p[0]) * ex + (y - p[1]) * ey) / square).clamp(0., 1.);
                    let d = (x - p[0] - ex * t).hypot(y - p[1] - ey * t);
                    let v = (d / reach * scale).round().min(scale) as u8;
                    texel[channel] = texel[channel].min(v);
                },
            )?;
        }
        Ok(())
    }
    /// Texel centres inside the polygon, holes left out.
    fn fill(&mut self, polygon: &Polygon, crossings: &mut Vec<f64>, mut f: impl FnMut(usize, &mut [u8])) -> Result<()> {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in polygon.iter().flatten() {
            low = low.min(p[1]);
            high = high.max(p[1]);
        }
        if low > high {
            return Ok(());
        }
        let points = polygon.iter().map(Vec::len).sum::<usize>();
        for j in self.span(1, low, high) {
            let y = self.corner[1] + (j as f64 + 0.5) * STEP;
            crossings.clear();
            for ring in polygon {
                for (i, a) in ring.iter().enumerate() {
                    let b = &ring[(i + 1) % ring.len()];
                    if (a[1] > y) != (b[1] > y) {
                        crossings.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
            }
            crossings.sort_unstable_by(f64::total_cmp);
            self.work.take(points as u64 / 4 + 1)?;
            for pair in crossings.chunks_exact(2) {
                let columns = self.span(0, pair[0], pair[1] - STEP);
                self.work.take(columns.len() as u64)?;
                for i in columns {
                    let at = j * self.n + i;
                    f(at, &mut self.texels[at * 4..][..4]);
                }
            }
        }
        Ok(())
    }
}
fn mark(texel: &mut u8, weight: f64) {
    *texel = (f64::from(*texel) + weight * 127.).round().clamp(0., 255.) as u8;
}

/// Lane centres as offsets from the street's line, left positive.
pub(crate) fn lane_offsets(width: f64, lanes: f64, oneway: bool) -> ([f64; 64], usize) {
    let mut offsets = [0.; 64];
    let num = if oneway {
        let n = lanes.max(1.);
        let w = width / n;
        for (i, d) in offsets.iter_mut().take(n.ceil() as usize).enumerate() {
            *d = -width / 2. + (i as f64 + 0.5) * w
        }
        n.ceil() as usize
    } else {
        let n = (lanes.max(2.) / 2.).floor() as usize;
        let w = width / (2 * n) as f64;
        for (i, pair) in offsets.as_chunks_mut::<2>().0.iter_mut().take(n).enumerate() {
            pair[0] = (i as f64 + 0.5) * w;
            pair[1] = -pair[0];
        }
        n * 2
    };
    (offsets, num)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn prepare(_: &World, _: &mut Work<'_>) -> Result<Option<Cues>> {
    Ok(None)
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn prepare(world: &World, work: &mut Work<'_>) -> Result<Option<Cues>> {
    if world.gutter_edges.is_empty() {
        return Ok(None);
    }
    let t = &world.tiles[0].metadata;
    let b = t.r#box;
    let n = side(b);
    ensure!((2..=2 * MAX_EXTENT as usize).contains(&n), "ground cue extent");
    let mut texels = Vec::new();
    texels.try_reserve_exact(n * n * 4)?;
    for _ in 0..n * n {
        texels.extend_from_slice(&[127, 255, PLAIN, 255]);
    }
    let mut f = Field { corner: [b[0], b[1]], n, texels, work };
    let road = |name: &str| t.roads.get(name).into_iter().flatten();
    let area = |name: &str| t.areas.get(name).into_iter().flatten();
    // The bits follow the rings in this order (physics_source::kerbs).
    let kerbs = |each: &mut dyn FnMut(Point, Point) -> Result<()>| -> Result<()> {
        let mut ordinal = 0usize;
        for ring in road("road").chain(road("sett")).chain(area("parking")).chain(road("trambed")).flatten() {
            for i in 0..ring.len() {
                let bits = world.gutter_edges.get(ordinal / 8).context("ground cue kerb bits")?;
                if bits & (1 << (ordinal % 8)) != 0 {
                    each(ring[i], ring[(i + 1) % ring.len()])?;
                }
                ordinal += 1;
            }
        }
        Ok(())
    };
    kerbs(&mut |a, b| f.segment(a, b, 0, KERB, 127.))?;
    let mut crossings = Vec::new();
    let mut carriageway = Vec::new();
    carriageway.try_reserve_exact(n * n)?;
    carriageway.resize(n * n, false);
    for p in road("road").chain(road("sett")).chain(area("parking")).chain(road("trambed"))
        .chain(road("bridge")).chain(area("bridge")) {
        f.fill(p, &mut crossings, |at, _| carriageway[at] = true)?;
    }
    for (texel, inside) in f.texels.as_chunks_mut::<4>().0.iter_mut().zip(&carriageway) {
        texel[0] = if *inside { 128 + texel[0] } else { 127 - texel[0] };
    }
    // From here on: where a lawn lies on top.
    let mut green = carriageway;
    green.fill(false);
    for (name, grass) in crate::land_use::grass_edge::lawns() {
        for p in area(name) {
            f.fill(p, &mut crossings, |at, _| green[at] = grass)?;
        }
    }
    let ways = || road("dirt").chain(road("path")).chain(road("pavement")).chain(road("pavement_asphalt")).chain(area("square_asphalt"));
    for p in ways().chain(road("road")).chain(road("sett")).chain(area("parking")).chain(road("trambed")) {
        f.fill(p, &mut crossings, |at, _| green[at] = false)?;
    }
    for house in t.buildings.iter().filter(|b| b.minh < 3.) {
        for ring in &house.rings {
            for i in 0..ring.len() {
                f.segment(ring[i], ring[(i + 1) % ring.len()], 1, WALL, 255.)?;
            }
        }
        f.fill(&house.rings, &mut crossings, |_, texel| texel[1] = 0)?;
    }
    let mut lane = Vec::<Point>::new();
    for e in &t.drive {
        if e.bridge || e.tunnel || matches!(e.hw.as_str(), "service" | "pedestrian" | "track" | "footway" | "path" | "cycleway" | "steps") {
            continue;
        }
        let (width, lanes) = (e.width.unwrap_or(0.), e.lanes.unwrap_or(0.));
        if !(width.is_finite() && width > 2. && width <= 100. && lanes.is_finite() && lanes <= 64.) {
            continue;
        }
        // Both directions of a two-way street are listed; one draws all its lanes.
        if !e.oneway && e.u > e.v {
            continue;
        }
        let (offsets, count) = lane_offsets(width, lanes, e.oneway);
        for span in roads::by_level(e) {
            if !roads::lower_ground(e, span.level) {
                continue;
            }
            for pts in roads::clip_line(&span.pts, b) {
                for &d in &offsets[..count] {
                    lane.clear();
                    lane.extend((0..pts.len()).map(|i| offset_point(&pts, i, d)));
                    for pair in lane.windows(2) {
                        f.segment(pair[0], pair[1], 3, LANE, 255.)?;
                    }
                }
            }
        }
    }
    let mut weeds = Vec::new();
    let look = |p: Point| Cues::texel(f.corner, n, &f.texels, p);
    kerbs(&mut |a, b| super::weeds::along(&mut weeds, a, b, false, |p| look(p).map(|t| t[0] >= 128)))?;
    for ring in t.buildings.iter().filter(|b| b.minh < 1.).flat_map(|b| &b.rings) {
        for i in 0..ring.len() {
            super::weeds::along(&mut weeds, ring[i], ring[(i + 1) % ring.len()], true, |p| look(p).map(|t| t[1] > 0))?;
        }
    }
    let lawn = |[x, y]: Point| {
        let [i, j] = [((x - b[0]) / STEP).floor(), ((y - b[1]) / STEP).floor()];
        (i >= 0. && j >= 0. && i < n as f64 && j < n as f64).then(|| green[j as usize * n + i as usize])
    };
    // Behind the kerb's stone; the edge of a path gets less of it.
    kerbs(&mut |a, b| super::weeds::edge(&mut weeds, a, b, 0.33, 0.8, lawn))?;
    // Not where a pavement ends under the kerb: a metre off, for the raster is coarse.
    let inland = |p: Point| lawn(p).filter(|_| look(p).is_some_and(|t| t[0].abs_diff(127) > 40));
    for ring in ways().flatten() {
        for i in 0..ring.len() {
            super::weeds::edge(&mut weeds, ring[i], ring[(i + 1) % ring.len()], 0.03, 0.4, inland)?;
        }
    }
    let half = |w: &crate::bounded::Barrier| crate::steps::wall_half(w);
    for (row, half) in t.walls.iter().map(|w| (w, Some(half(w)))).chain(t.fences.iter().filter(|w| w.kind != "hedge").map(|w| (w, None))).filter(|(w, _)| w.level.unwrap_or(0) == 0) {
        for pair in row.pts.windows(2) {
            super::weeds::fence(&mut weeds, pair[0], pair[1], half)?;
        }
    }
    drop(green);
    weeds.shrink_to_fit();
    let parked = t.sections.iter().flat_map(|s| s.bays.as_ref().unwrap_or(&s.polys)).chain(area("parking"));
    for p in parked {
        f.fill(p, &mut crossings, |_, texel| texel[2] = 225)?;
    }
    Ok(Some(Cues { side: n as u32, texels: f.texels, weeds }))
}
/// Everything in the tile that people wait at, throw things near or walk round.
fn marks(world: &World, bins: Option<&crate::native_bins::Receipt>, mut each: impl FnMut(Gather) -> Result<()>) -> Result<()> {
    use crate::furniture_placement::Kind::*;
    let at = |m: &[f32; 16]| [m[12], -m[14]];
    let t = &world.tiles[0].metadata;
    for [x, y, ..] in world.shelters.iter().flat_map(|s| s.lightboxes()) {
        each(Gather { at: [x, y], radius: 5., weight: 0.9 })?;
    }
    for s in t.native_paint.iter().flat_map(|p| &p.stops) {
        // Riders wait on the pavement to the right of the standing tram.
        let (sin, cos) = s.ang.sin_cos();
        for back in [6., 15.] {
            let (u, v) = (-s.from - back, s.far + 1.4);
            each(Gather { at: [s.x + cos * u + sin * v, s.y + sin * u - cos * v].map(|v| v as f32), radius: 6., weight: 0.6 })?;
        }
    }
    for end in t.crossings.iter().flat_map(|c| [c.first(), c.last()]).flatten() {
        each(Gather { at: end.map(|v| v as f32), radius: 2.5, weight: 0.5 })?;
    }
    if let Some(b) = bins {
        for i in b.instances() {
            each(Gather { at: at(&i.matrix), radius: 1.8, weight: 0.9 })?;
        }
        for i in b.mapped() {
            let (radius, weight) = match i.kind {
                Bench | OccupiedPublicChair => (2., 0.6),
                Glass | ClearGlass | Paper | Plastic | Cartons | Metal | TextileContainer => (2.2, 0.9),
                TicketMachine | TouchTicketMachine | Newsstand | ParkingMachine => (1.8, 0.7),
                _ => continue,
            };
            each(Gather { at: at(&i.matrix), radius, weight })?;
        }
    }
    if let Some(trees) = &world.standing {
        for (i, m) in trees.instances.matrices.iter().enumerate() {
            let (radius, weight) = match trees.source_kind(i) {
                Some(0) => (2.6, -0.9),
                Some(3) => (3.4, -0.9),
                Some(2) => (2., -0.6),
                _ => continue,
            };
            each(Gather { at: at(m), radius, weight })?;
        }
    }
    Ok(())
}
impl super::Prepared {
    /// Furniture and trees are placed after the bake, so their traces are added last.
    pub(crate) fn gather(&mut self, world: &World, bins: Option<&crate::native_bins::Receipt>, cancelled: &dyn Fn() -> bool) -> Result<()> {
        let Some(cues) = &mut self.cues else { return Ok(()) };
        let mut rows = Vec::new();
        marks(world, bins, |g| {
            rows.try_reserve(1)?;
            rows.push(g);
            Ok(())
        })?;
        cues.gather(world.tiles[0].metadata.r#box, rows.into_iter(), cancelled)?;
        let Some(trees) = &world.standing else { return Ok(()) };
        cues.trunks(trees.instances.matrices.iter().enumerate().filter_map(|(i, m)| {
            // Neither shrubs nor conifers, whose boughs hide the foot.
            let at = [f64::from(m[12]), -f64::from(m[14])];
            let tree = matches!(trees.source_kind(i), Some(0 | 3)).then(|| crate::street_vegetation::litter::Tree::from_source(*m, 0., at))??;
            Some((at, tree.radius))
        }))
    }
}
impl Cues {
    fn gather(&mut self, box_: [f64; 4], rows: impl Iterator<Item = Gather>, cancelled: &dyn Fn() -> bool) -> Result<()> {
        let mut work = Work { used: 0, cancelled };
        let mut f = Field {
            corner: [box_[0], box_[1]],
            n: self.side as usize,
            texels: std::mem::take(&mut self.texels),
            work: &mut work,
        };
        let done = (|| {
            for g in rows {
                let [x, y] = g.at.map(f64::from);
                let r = f64::from(g.radius);
                // Nothing grows where people keep treading.
                if g.weight > 0. {
                    f.work.take(self.weeds.len() as u64 / 4)?;
                    self.weeds.retain(|w| (w.at[0] - g.at[0]).hypot(w.at[1] - g.at[1]) > g.radius * 0.7);
                }
                ensure!(x.is_finite() && y.is_finite() && (0. ..=20.).contains(&r), "ground cue mark");
                f.visit([x - r, y - r], [x + r, y + r], |[u, v], texel| {
                    let near = 1. - (u - x).hypot(v - y) / r;
                    if near > 0. {
                        mark(&mut texel[2], f64::from(g.weight) * near);
                    }
                })?;
            }
            Ok(())
        })();
        self.texels = f.texels;
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tile_of_the_grid_has_the_same_side() {
        for k in 0..160 {
            let x = -17313.84 + 250. * f64::from(k);
            assert_eq!(side([x, 0., x + 250., 250.]), 500, "{k}");
        }
        // Tile 61_50 as the map file has it.
        assert_eq!(side([-2063.84, -569.33, -1813.84, -319.33]), 500);
        assert!((-1813.84_f64 + 2063.84) > 250., "this tile is wider than the grid by rounding");
        assert_eq!(side([0., 0., 249.6, 249.6]), 500);
    }
    #[test]
    fn distances_fills_and_marks_land_on_texel_centres() -> Result<()> {
        let box_ = [100., -50., 110., -40.];
        let n = side(box_);
        assert_eq!(n, 20);
        let mut work = Work { used: 0, cancelled: &|| false };
        let mut f = Field { corner: [100., -50.], n, texels: [127, 255, PLAIN, 255].repeat(n * n), work: &mut work };
        f.segment([100., -45.], [110., -45.], 1, WALL, 255.)?;
        let at = |t: &[u8], x: usize, y: usize, c: usize| t[(y * n + x) * 4 + c];
        // Half a texel, then one and a half, either side of the wall.
        for (y, d) in [(9, 0.25), (10, 0.25), (8, 0.75), (13, 1.75)] {
            assert_eq!(at(&f.texels, 7, y, 1), (d / WALL * 255.0_f64).round() as u8);
        }
        assert_eq!(at(&f.texels, 7, 19, 1), 255);
        let mut inside = 0;
        let square = vec![vec![[101., -49.], [104., -49.], [104., -47.], [101., -47.]], vec![[102., -48.5], [103., -48.5], [103., -47.5], [102., -47.5]]];
        f.fill(&square, &mut Vec::new(), |_, t| { t[0] = 0; inside += 1; })?;
        assert_eq!(inside, 6 * 4 - 2 * 2);
        assert_eq!((at(&f.texels, 2, 2, 0), at(&f.texels, 1, 2, 0), at(&f.texels, 4, 3, 0)), (0, 127, 127));
        let mut c = Cues { side: n as u32, texels: f.texels, weeds: Vec::new() };
        c.gather(box_, [(1., 105.25), (-1., 108.25)].into_iter().map(|(weight, x)| Gather { at: [x, -44.75], radius: 1., weight }), &|| false)?;
        assert_eq!((at(&c.texels, 10, 10, 2), at(&c.texels, 11, 10, 2), at(&c.texels, 16, 10, 2)), (255, 192, 1));
        assert_eq!(at(&c.texels, 13, 10, 2), PLAIN);
        Ok(())
    }
}
