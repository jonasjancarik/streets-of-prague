use super::{Budget, Error, Geo, Kind, Limits, Output, Polygon, Spot, pack};
use crate::{
    bounded::in_ring,
    source_math::hypot2,
    tree_instances::{Random, lattice_seed},
    tree_land::Building,
};
use serde::Deserialize;
use std::collections::BTreeMap;
type Point = [f64; 2];
#[derive(Deserialize)]
pub struct Walk {
    pub pts: Vec<Point>,
    pub width: f64,
    pub hw: String,
    #[serde(default)]
    pub bridge: bool,
    #[serde(default)]
    pub tunnel: bool,
}
#[derive(Deserialize)]
pub struct Line {
    pub pts: Vec<Point>,
}
#[derive(Deserialize)]
pub struct Passage {
    pub pts: Vec<Point>,
    pub w: f64,
}
/// Complete actual source zone inputs. Supplying recorded cells does not prove
/// their native paint producer. furniture_buildings and collision buildings are
/// deliberately distinct; no source obstacle group can be replaced by an empty.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub geo: Geo,
    pub areas: &'a BTreeMap<String, Vec<Polygon>>,
    pub roads: &'a [(String, Vec<Polygon>)],
    pub furniture_buildings: &'a [Building],
    pub walls: &'a [Line],
    pub fences: &'a [Line],
    pub passages: &'a [Passage],
    pub walk: &'a [Walk],
    pub reserved: &'a [[f32; 2]],
    pub structures: &'a [Polygon],
    pub tree_matrices: &'a [[f32; 16]],
}
#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub source: &'a Source<'a>,
    pub zones: &'a Zones<'a>,
    pub buildings: &'a [Building],
    pub mapped: &'a [[f32; 4]],
    pub surveyed_trees: &'a [Vec<f64>],
    pub box_: [f64; 4],
}
/// Ok(NaN/Inf) certifies an actual source numeric sample and retains the source
/// finite guards. Missing data is ALWAYS Err(Unready); never encode it as NaN.
pub trait Height {
    fn size(&self,_ordinal:usize)->Option<[f64;2]>{None}
    fn blocked(&self,_x:f64,_y:f64,_play:bool)->bool{false}
    fn sample(&mut self, x: f64, y: f64) -> Result<f64, Error>;
}
impl<F: FnMut(f64, f64) -> Result<f64, Error>> Height for F {
    fn sample(&mut self, x: f64, y: f64) -> Result<f64, Error> {
        self(x, y)
    }
}
pub struct Zones<'a> {
    geo: Geo,
    width: usize,
    height: usize,
    cells: &'a [u8],
}
impl<'a> Zones<'a> {
    pub fn new(geo: Geo, cells: &'a [u8], limits: Limits) -> Result<Self, Error> {
        super::valid_limits(limits)?;
        if !geo.valid() {
            return Err(Error::Invalid);
        }
        let [width, height] = geo.dimensions();
        let n = width.checked_mul(height).ok_or(Error::Limit)?;
        if n > limits.cells {
            return Err(Error::Limit);
        }
        if cells.len() != n {
            return Err(Error::Invalid);
        }
        Ok(Self {
            geo,
            width,
            height,
            cells,
        })
    }
    pub fn dimensions(&self) -> [usize; 2] {
        [self.width, self.height]
    }
    fn at(&self, x: f64, y: f64) -> Result<u8, Error> {
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Invalid);
        }
        Ok(self
            .geo
            .index(self.width, self.height, x, y)
            .map_or(255, |i| self.cells[i]))
    }
}
fn point(p: Point) -> bool {
    p.into_iter().all(|v| v.is_finite() && v.abs() <= 1e6)
}
#[derive(Default)]
struct Count {
    polygons: usize,
    contours: usize,
    vertices: usize,
}
impl Count {
    fn points(&mut self, p: &Vec<Point>, b: &mut Budget) -> Result<(), Error> {
        self.contours = self.contours.checked_add(1).ok_or(Error::Limit)?;
        self.vertices = self.vertices.checked_add(p.len()).ok_or(Error::Limit)?;
        if self.contours > b.limits.contours || self.vertices > b.limits.vertices {
            return Err(Error::Limit);
        }
        b.take(p.len().checked_add(1).ok_or(Error::Limit)?)?;
        b.bytes(
            p.capacity()
                .checked_mul(16)
                .and_then(|n| n.checked_add(std::mem::size_of::<Vec<Point>>()))
                .ok_or(Error::Limit)?,
        )?;
        if p.iter().any(|p| !point(*p)) {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    fn polys(&mut self, p: &[Polygon], b: &mut Budget) -> Result<(), Error> {
        self.polygons = self.polygons.checked_add(p.len()).ok_or(Error::Limit)?;
        if self.polygons > b.limits.polygons {
            return Err(Error::Limit);
        }
        b.bytes(
            p.len()
                .checked_mul(std::mem::size_of::<Polygon>())
                .ok_or(Error::Limit)?,
        )?;
        for poly in p {
            b.take(1)?;
            if poly.is_empty() {
                return Err(Error::Invalid);
            }
            b.bytes(
                (poly.capacity() - poly.len())
                    .checked_mul(std::mem::size_of::<Vec<Point>>())
                    .ok_or(Error::Limit)?,
            )?;
            for ring in poly {
                self.points(ring, b)?;
            }
        }
        Ok(())
    }
}
fn preflight(input: &Input<'_>, b: &mut Budget) -> Result<(), Error> {
    let s = input.source;
    if !s.geo.valid()
        || s.geo.size != input.zones.geo.size
        || s.geo.origin != input.zones.geo.origin
        || input.box_.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
        || input.box_[0] >= input.box_[2]
        || input.box_[1] >= input.box_[3]
    {
        return Err(Error::Invalid);
    }
    if input.zones.cells.len() > b.limits.cells
        || s.reserved.len() > b.limits.reserved
        || input.mapped.len() > b.limits.mapped
        || input.surveyed_trees.len() > b.limits.spots
        || s.tree_matrices.len() > b.limits.spots
        || s.roads.len() > b.limits.polygons
        || s.areas.len() > b.limits.polygons
    {
        return Err(Error::Limit);
    }
    b.bytes(
        std::mem::size_of::<Output>()
            + std::mem::size_of::<Input<'_>>()
            + std::mem::size_of::<Source<'_>>()
            + std::mem::size_of::<Zones<'_>>()
            + input.zones.cells.len(),
    )?;
    // Read-only input maps can themselves retain an empty root; account one even
    // for an empty source map. Outputs retain no maps at all.
    b.bytes(s.areas.len().max(1).checked_mul(1024).ok_or(Error::Limit)?)?;
    let mut count = Count::default();
    for (name, p) in s.areas {
        b.bytes(name.capacity())?;
        b.bytes(
            (p.capacity() - p.len())
                .checked_mul(std::mem::size_of::<Polygon>())
                .ok_or(Error::Limit)?,
        )?;
        count.polys(p, b)?;
    }
    for (i, (name, p)) in s.roads.iter().enumerate() {
        b.bytes(name.capacity())?;
        b.bytes(
            (p.capacity() - p.len())
                .checked_mul(std::mem::size_of::<Polygon>())
                .ok_or(Error::Limit)?,
        )?;
        for (old, _) in &s.roads[..i] {
            b.take(1)?;
            if name == old {
                return Err(Error::Invalid);
            }
        }
        count.polys(p, b)?;
    }
    for buildings in [s.furniture_buildings, input.buildings] {
        for building in buildings {
            count.polys(std::slice::from_ref(&building.rings), b)?;
        }
    }
    count.polys(s.structures, b)?;
    for line in s.walls.iter().chain(s.fences) {
        count.points(&line.pts, b)?;
    }
    for p in s.passages {
        if !p.w.is_finite() || !(0. ..=128.).contains(&p.w) {
            return Err(Error::Invalid);
        }
        count.points(&p.pts, b)?;
    }
    b.bytes(
        s.roads
            .len()
            .checked_mul(std::mem::size_of::<(String, Vec<Polygon>)>())
            .and_then(|n| {
                n.checked_add(
                    s.walk.len().checked_mul(
                        std::mem::size_of::<Walk>() - std::mem::size_of::<Vec<Point>>(),
                    )?,
                )
            })
            .and_then(|n| n.checked_add(s.passages.len().checked_mul(std::mem::size_of::<f64>())?))
            .ok_or(Error::Limit)?,
    )?;
    let mut segments = 0usize;
    for edge in s.walk {
        if !edge.width.is_finite() || !(0. ..=128.).contains(&edge.width) {
            return Err(Error::Invalid);
        }
        b.bytes(edge.hw.capacity())?;
        count.points(&edge.pts, b)?;
        segments = segments
            .checked_add(edge.pts.len().saturating_sub(1))
            .ok_or(Error::Limit)?;
    }
    if segments > b.limits.segments {
        return Err(Error::Limit);
    }
    b.bytes(
        s.reserved
            .len()
            .checked_mul(8)
            .and_then(|n| n.checked_add(input.mapped.len().checked_mul(16)?))
            .and_then(|n| n.checked_add(s.tree_matrices.len().checked_mul(64)?))
            .ok_or(Error::Limit)?,
    )?;
    for p in s.reserved {
        b.take(1)?;
        if !point(p.map(|v| v as f64)) {
            return Err(Error::Invalid);
        }
    }
    for matrix in s.tree_matrices {
        b.take(16)?;
        if matrix.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
            return Err(Error::Invalid);
        }
    }
    for row in input.mapped {
        b.take(4)?;
        mapped_kind(row[0])?;
        if !point([row[1] as f64, row[2] as f64]) || !row[3].is_finite() || row[3].abs() > 1e6 {
            return Err(Error::Invalid);
        }
    }
    validate_trees(input.surveyed_trees,b)
}
fn validate_trees(trees:&[Vec<f64>],b:&mut Budget)->Result<(),Error>{
    for tree in trees {
        b.take(tree.len().checked_add(1).ok_or(Error::Limit)?)?;
        if !(2..=64).contains(&tree.len()) || tree.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
            return Err(Error::Invalid);
        }
        b.bytes(
            tree.capacity()
                .checked_mul(8)
                .and_then(|n| n.checked_add(std::mem::size_of::<Vec<f64>>()))
                .ok_or(Error::Limit)?,
        )?;
    }
    Ok(())
}
fn mapped_kind(value: f32) -> Result<Kind, Error> {
    if !value.is_finite() || value.fract() != 0. || !(0. ..super::KINDS as f32).contains(&value) {
        return Err(Error::Invalid);
    }
    Kind::try_from(value as u8)
}
struct Polys<'a> {
    polygons: Vec<&'a Polygon>,
    boxes: Vec<[f64; 4]>,
}
impl<'a> Polys<'a> {
    fn new(
        polygons: impl Iterator<Item = &'a Polygon> + Clone,
        b: &mut Budget,
    ) -> Result<Self, Error> {
        let n = polygons.clone().count();
        if n > b.limits.polygons {
            return Err(Error::Limit);
        }
        let mut refs = b.vector(n)?;
        let mut boxes = b.vector(n)?;
        for p in polygons {
            b.take(1)?;
            let mut box_ = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for &[x, y] in p.first().ok_or(Error::Invalid)? {
                b.take(1)?;
                box_[0] = box_[0].min(x);
                box_[1] = box_[1].min(y);
                box_[2] = box_[2].max(x);
                box_[3] = box_[3].max(y);
            }
            refs.push(p);
            boxes.push(box_);
        }
        Ok(Self {
            polygons: refs,
            boxes,
        })
    }
    fn contains(&self, x: f64, y: f64, b: &mut Budget) -> Result<bool, Error> {
        for (poly, box_) in self.polygons.iter().zip(&self.boxes) {
            b.take(1)?;
            if !(x >= box_[0] && x <= box_[2] && y >= box_[1] && y <= box_[3]) {
                continue;
            }
            b.take(poly[0].len())?;
            if !in_ring(&poly[0], x, y) {
                continue;
            }
            let mut hole = false;
            for ring in poly.iter().skip(1) {
                b.take(ring.len())?;
                if in_ring(ring, x, y) {
                    hole = true;
                    break;
                }
            }
            if !hole {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
#[derive(Clone, Copy)]
struct Segment {
    a: Point,
    b: Point,
    half: f64,
}
#[derive(Clone, Copy)]
struct Path {
    x: f64,
    y: f64,
    distance: f64,
    half: f64,
}
#[expect(
    clippy::manual_clamp,
    reason = "Source Math.max(0,Math.min(1,t)) produces positive zero for -0; f64::clamp preserves its sign"
)]
fn clamp01(value: f64) -> f64 {
    if value <= 0. {
        0.
    } else if value >= 1. {
        1.
    } else {
        value
    }
}
fn segments(walk: &[Walk], b: &mut Budget) -> Result<Vec<Segment>, Error> {
    let n = walk
        .iter()
        .filter(|e| {
            matches!(e.hw.as_str(), "footway" | "path" | "pedestrian") && !e.bridge && !e.tunnel
        })
        .map(|e| e.pts.len().saturating_sub(1))
        .sum::<usize>();
    if n > b.limits.segments {
        return Err(Error::Limit);
    }
    let mut out = b.vector(n)?;
    for edge in walk {
        b.take(1)?;
        if !matches!(edge.hw.as_str(), "footway" | "path" | "pedestrian")
            || edge.bridge
            || edge.tunnel
        {
            continue;
        }
        for pair in edge.pts.windows(2) {
            b.take(1)?;
            out.push(Segment {
                a: pair[0],
                b: pair[1],
                half: (edge.width / 2.).max(0.75),
            });
        }
    }
    Ok(out)
}
fn path(segments: &[Segment], x: f64, y: f64, b: &mut Budget) -> Result<Option<Path>, Error> {
    let mut best: Option<Path> = None;
    let mut distance = f64::INFINITY;
    for &Segment {
        a: [ax, ay],
        b: [bx, by],
        half,
    } in segments
    {
        b.take(1)?;
        let reach = half + 8.;
        if x < ax.min(bx) - reach
            || x > ax.max(bx) + reach
            || y < ay.min(by) - reach
            || y > ay.max(by) + reach
        {
            continue;
        }
        let dx = bx - ax;
        let dy = by - ay;
        let len = dx * dx + dy * dy;
        let t = if len != 0. {
            clamp01(((x - ax) * dx + (y - ay) * dy) / len)
        } else {
            0.
        };
        let px = ax + dx * t;
        let py = ay + dy * t;
        let dist = hypot2(px - x, py - y);
        let edge_distance = dist - half;
        if edge_distance < distance
            || (edge_distance == distance
                && best.is_some_and(|p| {
                    px < p.x || (px == p.x && (py < p.y || (py == p.y && half < p.half)))
                }))
        {
            distance = edge_distance;
            best = Some(Path {
                x: px,
                y: py,
                distance: dist,
                half,
            });
        }
    }
    Ok(best)
}
fn sample(height: &mut impl Height, x: f64, y: f64, b: &mut Budget) -> Result<f64, Error> {
    b.take(1)?;
    if !x.is_finite() || !y.is_finite() {
        return Err(Error::Invalid);
    }
    height.sample(x, y)
}
fn zone(zones: &Zones<'_>, x: f64, y: f64, b: &mut Budget) -> Result<u8, Error> {
    b.take(1)?;
    zones.at(x, y)
}
fn infer(input: &Input<'_>, height: &mut impl Height, b: &mut Budget) -> Result<Vec<Spot>, Error> {
    let s = input.source;
    let geo = s.geo;
    let [x0, y0] = geo.origin.map(|v| -v);
    let x1 = geo.size[0] - geo.origin[0];
    let y1 = geo.size[1] - geo.origin[1];
    let seg = segments(s.walk, b)?;
    let mut out = Vec::new();
    let i0 = (x0 / 14.).floor() as i64;
    let j0 = (y0 / 14.).floor() as i64;
    let imax = (x1 / 14.).ceil() as i64 + 2;
    let jmax = (y1 / 14.).ceil() as i64 + 2;
    let candidates = ((imax - i0) as usize)
        .checked_mul((jmax - j0) as usize)
        .ok_or(Error::Limit)?;
    if candidates as u64 > b.limits.work {
        return Err(Error::Limit);
    }
    for j in j0..jmax {
        if j as f64 * 14. >= y1 {
            break;
        }
        for i in i0..imax {
            if i as f64 * 14. >= x1 {
                break;
            }
            b.take(1)?;
            let mut r = Random::new(lattice_seed(i as i32, j as i32, 0x7ab34));
            let mut x = (i as f64 + 0.25 + r.next_unit() * 0.5) * 14.;
            let mut y = (j as f64 + 0.25 + r.next_unit() * 0.5) * 14.;
            if x < x0 + 12. || x >= x1 - 12. || y < y0 + 12. || y >= y1 - 12. {
                continue;
            }
            let own_zone = zone(input.zones, x, y, b)?;
            if ![40, 80, 120].contains(&own_zone)
                || r.next_unit() > if own_zone == 120 { 0.25 } else { 0.45 }
            {
                continue;
            }
            let near = path(&seg, x, y, b)?;
            if own_zone != 120
                && near.is_none_or(|p| p.distance <= p.half || p.distance > p.half + 7.)
            {
                continue;
            }
            let kind = if own_zone == 120 {
                Kind::Planter
            } else if r.next_unit() < 0.22 {
                Kind::Bin
            } else {
                Kind::Bench
            };
            if own_zone != 120
                && let Some(p) = near
            {
                let edge = (if kind == Kind::Bench { 1.9 } else { 1.7 }) + r.next_unit() * 0.3;
                let scale = (p.half + edge) / p.distance;
                x = p.x + (x - p.x) * scale;
                y = p.y + (y - p.y) * scale;
                if x < (i as f64 + 0.18) * 14.
                    || x > (i as f64 + 0.82) * 14.
                    || y < (j as f64 + 0.18) * 14.
                    || y > (j as f64 + 0.82) * 14.
                {
                    continue;
                }
                if x < x0 + 12. || x >= x1 - 12. || y < y0 + 12. || y >= y1 - 12. {
                    continue;
                }
            }
            let angle = near.map_or_else(
                || r.next_unit() * std::f64::consts::PI * 2.,
                |p| (p.y - y).atan2(p.x - x) - std::f64::consts::PI / 2.,
            );
            let [hx, hy] = kind.size();
            let c = angle.cos();
            let sin = angle.sin();
            let z = sample(height, x, y, b)?;
            if !z.is_finite() {
                continue;
            }
            let mut okay = true;
            let mut u = -hx - 0.8;
            while u <= hx + 0.81 && okay {
                let mut v = -hy - 0.8;
                while v <= hy + 0.81 {
                    b.take(1)?;
                    let px = x + c * u - sin * v;
                    let py = y + sin * u + c * v;
                    let h = sample(height, px, py, b)?;
                    // Actual furnitureInstances uses clear:()=>true; height is still sampled
                    // BEFORE zone/finite checks, including a footprint point that rejects it.
                    if zone(input.zones, px, py, b)? != own_zone
                        || !h.is_finite()
                        || (h - z).abs() > 0.16
                    {
                        okay = false;
                        break;
                    }
                    v += 0.35;
                }
                u += 0.35;
            }
            if okay {
                b.push(
                    &mut out,
                    Spot {
                        kind,
                        x,
                        y,
                        z,
                        angle,
                        size: None, slope: None,
                    },
                    b.limits.spots,
                )?;
            }
        }
    }
    Ok(out)
}
fn mapped(
    rows: &[[f32; 4]],
    mut accepted: impl FnMut(usize),
    buildings: &[Building],
    on_road: &Polys<'_>,
    height: &mut impl Height,
    b: &mut Budget,
) -> Result<Vec<Spot>, Error> {
    let inside = Polys::new(buildings.iter().map(|p| &p.rings), b)?;
    let mut out = Vec::new();
    // Test cabinet door clearance after every other surveyed item.
    for cabinets in [false,true] {
    'item: for (ordinal,row) in rows.iter().enumerate() {
        b.take(1)?;
        let mut kind = mapped_kind(row[0])?;
        let mut x = row[1] as f64;
        let mut y = row[2] as f64;
        let mut angle = row[3] as f64;
        let mut best: Option<(f64, f64, f64, f64)> = None;
        let cabinet=matches!(kind,Kind::ZBox|Kind::AlzaBox|Kind::TextileContainer);
        if cabinet!=cabinets {continue;}
        if cabinet && (inside.contains(x,y,b)? || on_road.contains(x,y,b)?) {continue;}
        if matches!(kind, Kind::PostBox|Kind::ZBox|Kind::AlzaBox) {
            for building in buildings {
                for ring in &building.rings {
                    for i in 0..ring.len() {
                        b.take(1)?;
                        let [ax, ay] = ring[(i + ring.len() - 1) % ring.len()];
                        let [bx, by] = ring[i];
                        let dx = bx - ax;
                        let dy = by - ay;
                        let len = dx * dx + dy * dy;
                        if len == 0.
                            || x < ax.min(bx) - 1.2
                            || x > ax.max(bx) + 1.2
                            || y < ay.min(by) - 1.2
                            || y > ay.max(by) + 1.2
                        {
                            continue;
                        }
                        let t = clamp01(((x - ax) * dx + (y - ay) * dy) / len);
                        let px = ax + dx * t;
                        let py = ay + dy * t;
                        let d = hypot2(px - x, py - y);
                        if d <= 1.2 && best.is_none_or(|(_, _, old, _)| d < old) {
                            best = Some((px, py, d, dy.atan2(dx)));
                        }
                    }
                }
            }
        }
        if let Some((px, py, distance, wall_angle)) = best {
            let backwards =
                inside.contains(px + wall_angle.sin() * 0.3, py - wall_angle.cos() * 0.3, b)?;
            angle = wall_angle + if backwards { std::f64::consts::PI } else { 0. };
            if cabinet {
                let offset = kind.size()[1]+0.10;
                if distance<offset {
                    x = px+angle.sin()*offset;
                    y = py-angle.cos()*offset;
                }
            } else {
            x = px + angle.sin() * 0.13;
            y = py - angle.cos() * 0.13;
            kind = Kind::WallPostBox;
            }
        } else if inside.contains(x, y, b)? || on_road.contains(x, y, b)? {
            continue;
        }
        let (s,c)=angle.sin_cos();
        if matches!(kind,Kind::Billboard|Kind::DoubleBillboard|Kind::LitBillboard|Kind::LitDoubleBillboard){
            let mut u=-2.6;
            while u<=2.61 {
                if inside.contains(x+c*u,y+s*u,b)? || on_road.contains(x+c*u,y+s*u,b)? {continue 'item;}
                u+=0.65;
            }
        }
        let z = sample(height, x, y, b)?;
        let mut slope=None;
        let size=height.size(ordinal);
        let [hx,hz]=size.unwrap_or_else(||kind.size());
        if cabinet {
            if !z.is_finite(){continue;}
            let n=(2.*hx/0.4).ceil() as usize;
            for k in 0..=n {
                for v in [-hz,0.,hz,hz+0.45] {
                    let u=hx*(2.*k as f64/n as f64-1.);
                    let (px,py)=(x+c*u+s*v,y+s*u-c*v);
                    if on_road.contains(px,py,b)? || inside.contains(px,py,b)? || height.blocked(px,py,false)
                        || !(0. ..0.24).contains(&(sample(height,px,py,b)?-z).abs()) {continue 'item;}
                }
            }
            for o in &out {
                let o:&Spot=o;
                b.take(1)?;
                if o.kind.flat(){continue;}
                let (dx,dy)=(o.x-x,o.y-y);
                let [ox,oz]=o.size.unwrap_or_else(||o.kind.size());
                if dx.abs()+dy.abs()>2.*(hx+hz+ox+oz){continue;}
                let (sa,ca)=(o.angle-angle).sin_cos();
                if (dx*c+dy*s).abs()<hx+ox*ca.abs()+oz*sa.abs() && (dx*s-dy*c).abs()<hz+ox*sa.abs()+oz*ca.abs(){continue 'item;}
            }
        } else if matches!(kind,Kind::Swing|Kind::SpringRider|Kind::Slide|Kind::Sandpit|Kind::BoatRider){
            if kind==Kind::Sandpit {
                let e=sample(height,x+0.5,y,b)?-sample(height,x-0.5,y,b)?;
                let n=sample(height,x,y+0.5,b)?-sample(height,x,y-0.5,b)?;
                if !(0. ..0.15).contains(&hypot2(e,n)){continue;}
                slope=Some([e,n]);
            }
            if !z.is_finite(){continue;}
            let [nx,nz]=[hx,hz].map(|h|(2.*h/0.45).ceil() as usize);
            for j in 0..=nx {
                for k in 0..=nz {
                    let u=hx*(2.*j as f64/nx as f64-1.);
                    let v=hz*(2.*k as f64/nz as f64-1.);
                    let (dx,dy)=(c*u+s*v,s*u-c*v);
                    let (px,py)=(x+dx,y+dy);
                    let expected=z+slope.map_or(0.,|[e,n]|e*dx+n*dy);
                    let limit=if slope.is_some(){0.09}else{0.21};
                    if inside.contains(px,py,b)? || on_road.contains(px,py,b)? || height.blocked(px,py,true)
                        || !(0. ..limit).contains(&(sample(height,px,py,b)?-expected).abs()){continue 'item;}
                }
            }
        }
        accepted(ordinal);
        b.push(
            &mut out,
            Spot {
                kind,
                x,
                y,
                z,
                angle,
                size, slope,
            },
            b.limits.spots,
        )?;
    }}
    Ok(out)
}
const GREEN: &[&str] = &[
    "park",
    "garden",
    "lawn",
    "verge",
    "meadow",
    "field",
    "wood",
    "orchard",
    "cover_grass",
    "dtm_green",
    "dtm_garden",
    "dtm_wood",
    "dtm_yard",
    "dtm_pitch",
    "bare",
    "ipr_lawn",
    "ipr_meadow",
    "ipr_bed",
    "ipr_shrubs",
    "ipr_grove",
];
struct Paving<'a>{
    areas:&'a BTreeMap<String,Vec<Polygon>>,
    bounds:[f64;4],
    trees:&'a [Vec<f64>],
}
impl<'a> From<&Input<'a>> for Paving<'a>{
    fn from(i:&Input<'a>)->Self {Self{areas:i.source.areas,bounds:i.box_,trees:i.surveyed_trees}}
}

/// Only surveyed trees in paved ground have grates. Use the same Source
/// nearest-road search and gentler slope samples as the complete worker.
pub(crate) fn prepare_grates(
    trees:&[Vec<f64>], bounds:[f64;4], areas:&BTreeMap<String,Vec<Polygon>>,
    roads:&[Polygon], height:&mut impl Height,limits:Limits,
)->Result<(Vec<[f32;16]>,usize,u64),Error>{
    if trees.is_empty(){return Ok((Vec::new(),0,0));}
    let mut b=Budget::new(limits)?;
    if trees.len()>limits.spots || areas.len()>limits.polygons {return Err(Error::Limit);}
    validate_trees(trees,&mut b)?;
    let mut count=Count::default();
    count.polys(roads,&mut b)?;
    for key in GREEN.iter().copied().chain(["square","square_setts","square_asphalt"]) {
        if let Some(p)=areas.get(key){count.polys(p,&mut b)?;}
    }
    let road=Polys::new(roads.iter(),&mut b)?;
    let mut spots=Vec::new();
    grates(Paving{trees,bounds,areas},&road,height,&mut b,&mut spots)?;
    let mut matrices=pack(&spots,&mut b)?;
    let output=std::mem::take(&mut matrices[Kind::TreeGrate as usize]);
    if output.iter().flatten().any(|v|!v.is_finite()){return Err(Error::Invalid);}
    Ok((output,b.bytes,b.work))
}

fn grates(
    input: Paving<'_>,
    on_road: &Polys<'_>,
    height: &mut impl Height,
    b: &mut Budget,
    out: &mut Vec<Spot>,
) -> Result<(), Error> {
    let areas = input.areas;
    let green = Polys::new(
        GREEN
            .iter()
            .flat_map(|k| areas.get(*k).into_iter().flatten()),
        b,
    )?;
    let square = Polys::new(
        ["square", "square_setts", "square_asphalt"]
            .into_iter()
            .flat_map(|k| areas.get(k).into_iter().flatten()),
        b,
    )?;
    let box_ = input.bounds;
    for tree in input.trees {
        b.take(1)?;
        let x = tree[0];
        let y = tree[1];
        if x < box_[0]
            || x >= box_[2]
            || y < box_[1]
            || y >= box_[3]
            || green.contains(x, y, b)?
            || on_road.contains(x, y, b)?
        {
            continue;
        }
        let mut angle = None;
        'road: for r in [1.5, 3., 4.5, 6.] {
            for k in 0..8 {
                let a = k as f64 * std::f64::consts::PI / 4.;
                if on_road.contains(x + a.cos() * r, y + a.sin() * r, b)? {
                    angle = Some(a);
                    break 'road;
                }
            }
        }
        if angle.is_none() && !square.contains(x, y, b)? {
            continue;
        }
        let z = sample(height, x, y, b)?;
        let mut rise = |dx: f64, dy: f64| -> Result<f64, Error> {
            let a = (sample(height, x + dx * 0.6, y + dy * 0.6, b)? - z) / 0.6;
            let opposite = (z - sample(height, x - dx * 0.6, y - dy * 0.6, b)?) / 0.6;
            let gentler = if a.abs() < opposite.abs() {
                a
            } else {
                opposite
            };
            Ok(if gentler.is_finite() { gentler } else { 0. })
        };
        let slope = [rise(1., 0.)?, rise(0., 1.)?];
        b.push(
            out,
            Spot {
                kind: Kind::TreeGrate,
                x,
                y,
                z,
                angle: angle.unwrap_or(0.),
                size: None, slope: Some(slope),
            },
            b.limits.spots,
        )?;
    }
    Ok(())
}
fn merge(inferred: &mut Vec<Spot>, mapped: &[Spot], b: &mut Budget) -> Result<(), Error> {
    let mut write = 0;
    for read in 0..inferred.len() {
        b.take(1)?;
        let spot = inferred[read];
        let mut replaced = false;
        if matches!(spot.kind, Kind::Bench | Kind::Bin) {
            for m in mapped {
                b.take(1)?;
                if m.kind == spot.kind && hypot2(m.x - spot.x, m.y - spot.y) < 12. {
                    replaced = true;
                    break;
                }
            }
        }
        if !replaced {
            inferred[write] = spot;
            write += 1;
        }
    }
    inferred.truncate(write);
    for m in mapped {
        b.push(inferred, *m, b.limits.spots)?;
    }
    Ok(())
}
pub fn prepare_enabled(
    input: Input<'_>,
    height: &mut impl Height,
    limits: Limits,
) -> Result<Output, Error> {
    prepare_indexed(input,height,limits,None)
}
pub(super) fn prepare_indexed(
    input: Input<'_>,
    height: &mut impl Height,
    limits: Limits,
    mut accepted: Option<&mut Vec<u32>>,
) -> Result<Output, Error> {
    let mut b = Budget::new(limits)?;
    preflight(&input, &mut b)?;
    if let Some(rows)=accepted.as_deref_mut(){*rows=b.vector(input.mapped.len())?;}
    let mut spots = infer(&input, height, &mut b)?;
    if !input.mapped.is_empty() || !input.surveyed_trees.is_empty() {
        let on_road = Polys::new(
            ["road", "sett", "dirt"].into_iter().flat_map(|name| {
                input
                    .source
                    .roads
                    .iter()
                    .find(|(n, _)| n == name)
                    .into_iter()
                    .flat_map(|(_, p)| p)
            }),
            &mut b,
        )?;
        if !input.mapped.is_empty() {
            let mapped = mapped(input.mapped, |i| {if let Some(rows)=accepted.as_mut(){rows.push(i as u32);}}, input.buildings, &on_road, height, &mut b)?;
            merge(&mut spots, &mapped, &mut b)?;
        }
        grates((&input).into(), &on_road, height, &mut b, &mut spots)?;
    }
    let matrices = pack(&spots, &mut b)?;
    Ok(Output {
        spots,
        matrices,
        work: b.work,
    })
}

/// Original mappedSpots followed by furnitureMatrices, without inference/grates.
/// Roads are exactly road+sett+dirt vector polygons; buildings are effective
/// full rings with holes selected by the same tile owner as the height provider.
pub fn prepare_mapped_only(
    rows: &[[f32; 4]],
    buildings: &[Building],
    roads: &[Polygon],
    height: &mut impl Height,
    limits: Limits,
) -> Result<super::MappedOutput, Error> {
    let mut b = Budget::new(limits)?;
    if rows.len() > limits.mapped {
        return Err(Error::Limit);
    }
    let mut count = Count::default();
    count.polys(roads, &mut b)?;
    for building in buildings {
        count.polys(std::slice::from_ref(&building.rings), &mut b)?;
    }
    b.bytes(std::mem::size_of_val(rows))?;
    for row in rows {
        b.take(1)?;
        mapped_kind(row[0])?;
        if row.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
            return Err(Error::Invalid);
        }
    }
    let on_road = Polys::new(roads.iter(), &mut b)?;
    u32::try_from(rows.len()).map_err(|_|Error::Limit)?;
    let mut ordinals = b.vector(rows.len())?;
    let spots = mapped(rows, |i| ordinals.push(i as u32), buildings, &on_road, height, &mut b)?;
    let matrices = pack(&spots, &mut b)?;
    Ok(super::MappedOutput(
        Output {
            spots,
            matrices,
            work: b.work,
        },
        b.bytes,
        ordinals,
    ))
}

#[cfg(test)]
mod mapped_stage_tests {
    use super::*;
    #[test]
    fn traced_sandpit_scales_before_shear_and_lockers_yield_to_other_survey_rows(){
        struct Site;
        impl Height for Site{
            fn sample(&mut self,x:f64,_:f64)->Result<f64,Error>{Ok(x*0.1)}
            fn size(&self,i:usize)->Option<[f64;2]>{(i==2).then_some([2.95,1.205])}
        }
        let rows=[[32.,0.,0.,0.],[1.,0.,0.,0.],[41.,10.,0.,0.],[33.,20.,0.,0.]];
        let (output,ids)=prepare_mapped_only(&rows,&[],&[],&mut Site,Limits::default()).unwrap().into_indexed();
        assert_eq!(ids,[1,2,3]);
        let m=output.matrices[Kind::Sandpit as usize][0];
        assert_eq!([m[0],m[1],m[10]],[2.,0.2,1.]);
    }

    #[test]
    fn holes_roads_duplicates_height_order_and_failure_are_preserved() {
        let outer = vec![[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
        let hole = vec![[2., 2.], [4., 2.], [4., 4.], [2., 4.]];
        let buildings = [Building {
            rings: vec![outer, hole],
        }];
        let roads = [vec![vec![[-3., 0.], [-1., 0.], [-1., 2.], [-3., 2.]]]];
        let rows = [
            [1., 1., 1., 0.],
            [1., -2., 1., 0.],
            [1., 3., 3., 0.],
            [1., 3., 3., 0.],
        ];
        let mut queries = Vec::new();
        let out = prepare_mapped_only(
            &rows,
            &buildings,
            &roads,
            &mut |x, y| {
                queries.push([x, y]);
                Ok(7.)
            },
            Limits::default(),
        )
        .unwrap();
        assert_eq!(queries, [[3., 3.], [3., 3.]]);
        assert_eq!(out.spots().len(), 2);
        assert_eq!(out.matrices()[Kind::Bin as usize].len(), 2);
        assert_eq!(out.matrices()[1][0][13], 6.96f32);
        out.validate_native_data().unwrap();
        assert!(
            prepare_mapped_only(
                &rows,
                &buildings,
                &roads,
                &mut |_, _| Err(Error::Unready),
                Limits::default()
            )
            .is_err()
        );
        assert!(
            prepare_mapped_only(
                &rows,
                &buildings,
                &roads,
                &mut |_, _| Ok(7.),
                Limits {
                    bytes: 1,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
}

#[cfg(test)]
mod source_components {
    use super::*;
    #[derive(Deserialize)]
    struct Golden {
        merge_cases: Vec<MergeCase>,
        path_cases: Vec<PathCase>,
        grate_cases: Vec<GrateCase>,
    }
    #[derive(Deserialize)]
    struct RawSpot {
        kind: u8,
        x: f64,
        y: f64,
        z: f64,
        angle: f64,
    }
    impl RawSpot {
        fn spot(&self) -> Spot {
            Spot {
                kind: Kind::try_from(self.kind).unwrap(),
                x: self.x,
                y: self.y,
                z: self.z,
                angle: self.angle,
                size: None, slope: None,
            }
        }
    }
    #[derive(Deserialize)]
    struct MergeCase {
        name: String,
        inferred: Vec<RawSpot>,
        mapped: Vec<f32>,
        spots: Vec<RawSpot>,
        matrices: Vec<Vec<u32>>,
    }
    #[derive(Deserialize)]
    struct PathCase {
        name: String,
        walk: Vec<Walk>,
        point: Point,
        expected: Option<PathExpected>,
    }
    #[derive(Deserialize)]
    struct PathExpected {
        x: f64,
        y: f64,
        distance: f64,
        #[serde(rename = "halfWidth")]
        half: f64,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Number {
        Value(f64),
        Special(String),
    }
    impl Number {
        fn value(&self) -> f64 {
            match self {
                Self::Value(v) => *v,
                Self::Special(s) => match s.as_str() {
                    "-0" => -0.,
                    "nan" => f64::NAN,
                    "inf" => f64::INFINITY,
                    "-inf" => f64::NEG_INFINITY,
                    _ => panic!("source numeric sample"),
                },
            }
        }
    }
    #[derive(Deserialize)]
    struct Query {
        x: f64,
        y: f64,
        value: Number,
    }
    #[derive(Deserialize)]
    struct GrateSpot {
        kind: u8,
        x: f64,
        y: f64,
        z: Number,
        angle: f64,
        slope: [Number; 2],
    }
    #[derive(Deserialize)]
    struct GrateCase {
        name: String,
        trees: Vec<Vec<f64>>,
        areas: BTreeMap<String, Vec<Polygon>>,
        road: Vec<Polygon>,
        queries: Vec<Query>,
        spots: Vec<GrateSpot>,
        matrices: Vec<Vec<u32>>,
    }
    #[test]
    fn actual_worker_strict_replacement_and_source_geometric_path_ties() {
        let bytes = crate::unpack(include_bytes!(
            "../../../../tests/fixtures/furniture.json.gz"
        ))
        .unwrap();
        let g: Golden = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(g.merge_cases.len(), 3);
        assert_eq!(g.path_cases.len(), 14);
        for c in g.merge_cases {
            let mut budget = Budget::new(Limits::default()).unwrap();
            let mut spots: Vec<_> = c.inferred.iter().map(RawSpot::spot).collect();
            let rows = c.mapped.as_chunks::<4>().0;
            let on_road = Polys::new(std::iter::empty(), &mut budget).unwrap();
            let mapped = mapped(rows, |_| {}, &[], &on_road, &mut |_, _| Ok(0.), &mut budget).unwrap();
            merge(&mut spots, &mapped, &mut budget).unwrap();
            assert_eq!(spots.len(), c.spots.len(), "{}", c.name);
            for (a, b) in spots.iter().zip(&c.spots) {
                assert_eq!(a.kind as u8, b.kind);
                assert_eq!(
                    [a.x, a.y, a.z, a.angle].map(f64::to_bits),
                    [b.x, b.y, b.z, b.angle].map(f64::to_bits)
                );
            }
            let matrices = pack(&spots, &mut budget).unwrap();
            for (a, b) in matrices.iter().zip(&c.matrices) {
                assert_eq!(
                    a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                    *b,
                    "{}",
                    c.name
                );
            }
        }
        for c in g.path_cases {
            let mut budget = Budget::new(Limits::default()).unwrap();
            let edges = segments(&c.walk, &mut budget).unwrap();
            let got = path(&edges, c.point[0], c.point[1], &mut budget).unwrap();
            match (got, c.expected) {
                (None, None) => {}
                (Some(a), Some(b)) => assert_eq!(
                    [a.x, a.y, a.distance, a.half].map(f64::to_bits),
                    [b.x, b.y, b.distance, b.half].map(f64::to_bits),
                    "{}",
                    c.name
                ),
                _ => panic!("{} source path mismatch", c.name),
            }
        }
        assert_eq!(g.grate_cases.len(), 6);
        for c in g.grate_cases {
            let geo = Geo {
                size: [128., 128.],
                origin: [0., 0.],
            };
            let cells = vec![0; 65536];
            let zones = Zones::new(geo, &cells, Limits::default()).unwrap();
            let roads = vec![("road".into(), c.road)];
            let source = Source {
                geo,
                areas: &c.areas,
                roads: &roads,
                furniture_buildings: &[],
                walls: &[],
                fences: &[],
                passages: &[],
                walk: &[],
                reserved: &[],
                structures: &[],
                tree_matrices: &[],
            };
            let input = Input {
                source: &source,
                zones: &zones,
                buildings: &[],
                mapped: &[],
                surveyed_trees: &c.trees,
                box_: [0., 0., 128., 128.],
            };
            let mut budget = Budget::new(Limits::default()).unwrap();
            let on_road = Polys::new(roads[0].1.iter(), &mut budget).unwrap();
            let mut at = 0;
            let mut height = |x: f64, y: f64| {
                let q = &c.queries[at];
                assert_eq!(
                    [x, y].map(f64::to_bits),
                    [q.x, q.y].map(f64::to_bits),
                    "{} query{at}",
                    c.name
                );
                at += 1;
                Ok(q.value.value())
            };
            let mut spots = Vec::new();
            grates((&input).into(), &on_road, &mut height, &mut budget, &mut spots).unwrap();
            assert_eq!(at, c.queries.len());
            assert_eq!(spots.len(), c.spots.len());
            for (a, e) in spots.iter().zip(&c.spots) {
                assert_eq!(a.kind as u8, e.kind);
                assert_eq!(
                    [a.x, a.y, a.angle].map(f64::to_bits),
                    [e.x, e.y, e.angle].map(f64::to_bits)
                );
                let z = e.z.value();
                assert!(if z.is_nan() {
                    a.z.is_nan()
                } else {
                    a.z.to_bits() == z.to_bits()
                });
                assert_eq!(
                    a.slope.unwrap().map(f64::to_bits),
                    e.slope.each_ref().map(Number::value).map(f64::to_bits),
                    "{}",
                    c.name
                );
            }
            let matrices = pack(&spots, &mut budget).unwrap();
            for (a, e) in matrices.iter().zip(&c.matrices) {
                assert_eq!(
                    a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                    *e,
                    "{}",
                    c.name
                );
            }
        }
    }
}
