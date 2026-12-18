//! Complete furnitureInstances Canvas zone recipe. Effective worker selection,
//! source assets and native publication remain explicit caller responsibilities.
use super::{Budget, Error, Geo, Limits, Polygon, Source, Zones};
use crate::{
    canvas_lines::{self, Cap, CurveDraw, CurveLimits, Draw, Image, Paint},
    source_math::hypot3,
};
use std::mem::size_of;
const AREAS: &[(&str, u8)] = &[
    ("dtm_yard", 120),
    ("yard", 120),
    ("dtm_green", 40),
    ("dtm_garden", 80),
    ("garden", 80),
    ("lawn", 80),
    ("park", 40),
    ("meadow", 40),
    ("verge", 40),
    ("wood", 0),
    ("dtm_wood", 0),
    ("orchard", 0),
    ("pitch", 0),
    ("pitch_site", 0),
    ("pitch_tartan", 0),
    ("pitch_sand", 0),
    ("pitch_play", 0),
    ("pitch_clay", 0),
    ("pitch_grey", 0),
    ("pitch_blue", 0),
    ("pitch_green", 0),
    ("pitch_red", 0),
    ("pitch_turf", 0),
    ("dtm_pitch", 0),
    ("parking", 0),
    ("water", 0),
    ("pool", 0),
    ("bridge", 0),
    ("ballast", 0),
    ("bare", 0),
    ("square", 0),
    ("square_setts", 0),
    ("square_asphalt", 0),
    ("square_loose", 0),
];
#[derive(Debug, PartialEq, Eq)]
pub enum ZoneError {
    Input(Error),
    Raster(canvas_lines::Error),
}
impl From<Error> for ZoneError {
    fn from(e: Error) -> Self {
        Self::Input(e)
    }
}
impl From<canvas_lines::Error> for ZoneError {
    fn from(e: canvas_lines::Error) -> Self {
        Self::Raster(e)
    }
}
impl std::fmt::Display for ZoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Input(e) => e.fmt(f),
            Self::Raster(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for ZoneError {}
pub struct PreparedZones {
    geo: Geo,
    pub image: Image,
    pub work: u64,
}
#[derive(Clone, Copy)]
pub struct CompleteInput<'a> {
    pub source: &'a Source<'a>,
    pub buildings: &'a [crate::tree_land::Building],
    pub mapped: &'a [[f32; 4]],
    pub surveyed_trees: &'a [Vec<f64>],
    pub box_: [f64; 4],
}

/// Source zone painting followed by complete placement under one byte/work cap.
/// Ground/feature disabled behavior remains the separate explicit source branch.
pub fn prepare_complete_enabled(
    input: CompleteInput<'_>,
    height: &mut impl super::Height,
    limits: Limits,
) -> Result<super::Output, ZoneError> {
    prepare_complete_indexed(input,height,limits,None)
}
/// Accepted ordinals follow the mapped segment, after inference and before grates.
/// In particular, a wall post box may move away from its original survey position.
pub(crate) fn prepare_complete_indexed(
    input: CompleteInput<'_>,
    height: &mut impl super::Height,
    limits: Limits,
    accepted: Option<&mut Vec<u32>>,
) -> Result<super::Output, ZoneError> {
    let mut overlap = Budget::new(limits)?;
    overlap.bytes(size_of::<CompleteInput<'_>>())?;
    if input.buildings.len() > limits.polygons
        || input.mapped.len() > limits.mapped
        || input.surveyed_trees.len() > limits.spots
    {
        return Err(Error::Limit.into());
    }
    overlap.bytes(mul(
        input.buildings.len(),
        size_of::<crate::tree_land::Building>(),
    )?)?;
    for building in input.buildings {
        overlap.take(1)?;
        overlap.bytes(mul(building.rings.capacity(), size_of::<Vec<[f64; 2]>>())?)?;
        for ring in &building.rings {
            overlap.take(1)?;
            overlap.bytes(mul(ring.capacity(), 16)?)?;
        }
    }
    overlap.bytes(add(
        mul(input.mapped.len(), 16)?,
        mul(input.surveyed_trees.len(), size_of::<Vec<f64>>())?,
    )?)?;
    for t in input.surveyed_trees {
        overlap.take(1)?;
        overlap.bytes(mul(t.capacity(), 8)?)?;
    }
    let zone_limits = Limits {
        bytes: limits
            .bytes
            .checked_sub(overlap.bytes)
            .ok_or(Error::Limit)?,
        work: limits.work - overlap.work,
        ..limits
    };
    let prepared = prepare_zones(input.source, zone_limits)?;
    let spent = overlap.work + prepared.work;
    let zones = prepared.raster(limits)?;
    // Placement preflight already charges the zone cells and all input views.
    // Keep the complete-call frame and the still-live prepared-raster metadata,
    // plus any spare cell capacity, outside its remaining allowance.
    let retained = add(
        size_of::<CompleteInput<'_>>() + size_of::<PreparedZones>(),
        prepared.image.red.capacity() - prepared.image.red.len(),
    )?;
    let placement_limits = Limits {
        bytes: limits.bytes.checked_sub(retained).ok_or(Error::Limit)?,
        work: limits.work - spent,
        ..limits
    };
    let mut output = super::placement::prepare_indexed(
        super::Input {
            source: input.source,
            zones: &zones,
            buildings: input.buildings,
            mapped: input.mapped,
            surveyed_trees: input.surveyed_trees,
            box_: input.box_,
        },
        height,
        placement_limits,
        accepted,
    )?;
    output.work += spent;
    Ok(output)
}
impl PreparedZones {
    pub fn raster(&self, limits: Limits) -> Result<Zones<'_>, Error> {
        Zones::new(self.geo, &self.image.red, limits)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.image.red.capacity()
    }
}
#[derive(Default)]
struct Count {
    polygons: usize,
    contours: usize,
    vertices: usize,
}
fn mul(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_mul(b).ok_or(Error::Limit)
}
fn add(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_add(b).ok_or(Error::Limit)
}
fn point(p: [f64; 2], geo: Geo) -> Result<(), Error> {
    if p.into_iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
        return Err(Error::Invalid);
    }
    if geo
        .px(p[0], p[1])
        .into_iter()
        .any(|v| !v.is_finite() || v.abs() > 8192.)
    {
        return Err(Error::Limit);
    }
    Ok(())
}
impl Count {
    fn ring(&mut self, r: &Vec<[f64; 2]>, geo: Geo, b: &mut Budget) -> Result<(), Error> {
        self.contours = add(self.contours, 1)?;
        self.vertices = add(self.vertices, r.len())?;
        if self.contours > b.limits.contours || self.vertices > b.limits.vertices {
            return Err(Error::Limit);
        }
        b.bytes(add(size_of::<Vec<[f64; 2]>>(), mul(r.capacity(), 16)?)?)?;
        b.take(add(r.len(), 1)?)?;
        for &p in r {
            point(p, geo)?;
        }
        Ok(())
    }
    fn polys(
        &mut self,
        polys: &[Polygon],
        capacity: usize,
        geo: Geo,
        b: &mut Budget,
    ) -> Result<(), Error> {
        self.polygons = add(self.polygons, polys.len())?;
        if self.polygons > b.limits.polygons {
            return Err(Error::Limit);
        }
        b.bytes(mul(capacity, size_of::<Polygon>())?)?;
        for p in polys {
            b.take(1)?;
            if p.is_empty() {
                return Err(Error::Invalid);
            }
            b.bytes(mul(p.capacity() - p.len(), size_of::<Vec<[f64; 2]>>())?)?;
            for r in p {
                self.ring(r, geo, b)?;
            }
        }
        Ok(())
    }
}
fn preflight(s: &Source<'_>, b: &mut Budget) -> Result<Count, Error> {
    if !s.geo.valid() {
        return Err(Error::Invalid);
    }
    let [w, h] = s.geo.dimensions();
    if mul(w, h)? > b.limits.cells {
        return Err(Error::Limit);
    }
    if s.areas.len() > b.limits.polygons
        || s.roads.len() > b.limits.polygons
        || s.reserved.len() > b.limits.reserved
        || s.tree_matrices.len() > b.limits.spots
    {
        return Err(Error::Limit);
    }
    b.bytes(size_of::<Source<'_>>() + size_of::<PreparedZones>())?;
    b.bytes(mul(s.areas.len().max(1), 1024)?)?;
    let mut c = Count::default();
    for (name, p) in s.areas {
        b.bytes(name.capacity())?;
        c.polys(p, p.capacity(), s.geo, b)?;
    }
    b.bytes(mul(s.roads.len(), size_of::<(String, Vec<Polygon>)>())?)?;
    for (i, (name, p)) in s.roads.iter().enumerate() {
        b.bytes(name.capacity())?;
        for (old, _) in &s.roads[..i] {
            b.take(1)?;
            if old == name {
                return Err(Error::Invalid);
            }
        }
        c.polys(p, p.capacity(), s.geo, b)?;
    }
    c.polys(s.structures, s.structures.len(), s.geo, b)?;
    for building in s.furniture_buildings {
        c.polys(std::slice::from_ref(&building.rings), 1, s.geo, b)?;
    }
    for line in s.walls.iter().chain(s.fences) {
        c.ring(&line.pts, s.geo, b)?;
    }
    for p in s.passages {
        if !p.w.is_finite() || !(0. ..=128.).contains(&p.w) {
            return Err(Error::Invalid);
        }
        b.bytes(size_of::<f64>())?;
        c.ring(&p.pts, s.geo, b)?;
    }
    let mut segments = 0;
    for e in s.walk {
        if !e.width.is_finite() || !(0. ..=128.).contains(&e.width) {
            return Err(Error::Invalid);
        }
        b.bytes(e.hw.capacity() + size_of::<super::Walk>() - size_of::<Vec<[f64; 2]>>())?;
        c.ring(&e.pts, s.geo, b)?;
        segments = add(segments, e.pts.len().saturating_sub(1))?;
    }
    if segments > b.limits.segments {
        return Err(Error::Limit);
    }
    b.bytes(add(
        mul(s.reserved.len(), 8)?,
        mul(s.tree_matrices.len(), 64)?,
    )?)?;
    for p in s.reserved {
        b.take(1)?;
        point(p.map(f64::from), s.geo)?;
    }
    for m in s.tree_matrices {
        b.take(16)?;
        if m.iter().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        point([f64::from(m[12]), -f64::from(m[14])], s.geo)?;
    }
    Ok(c)
}
fn ring(r: &[[f64; 2]], geo: Geo) -> Result<canvas_lines::Ring, Error> {
    let mut out = Vec::new();
    out.try_reserve_exact(r.len())
        .map_err(|_| Error::Allocation)?;
    out.extend(r.iter().map(|p| geo.px(p[0], p[1]).map(|v| v as f32)));
    Ok(out)
}
fn poly(p: &Polygon, geo: Geo) -> Result<canvas_lines::Polygon, Error> {
    let mut out = Vec::new();
    out.try_reserve_exact(p.len())
        .map_err(|_| Error::Allocation)?;
    for r in p {
        out.push(ring(r, geo)?);
    }
    Ok(out)
}
fn polys(p: &[Polygon], geo: Geo) -> Result<Vec<canvas_lines::Polygon>, Error> {
    let mut out = Vec::new();
    out.try_reserve_exact(p.len())
        .map_err(|_| Error::Allocation)?;
    for p in p {
        out.push(poly(p, geo)?);
    }
    Ok(out)
}
fn geometry_bytes(p: &[canvas_lines::Polygon], capacity: usize) -> Result<usize, Error> {
    let mut bytes = mul(capacity, size_of::<canvas_lines::Polygon>())?;
    for p in p {
        bytes = add(bytes, mul(p.capacity(), size_of::<canvas_lines::Ring>())?)?;
        for r in p {
            bytes = add(bytes, mul(r.capacity(), 8)?)?;
        }
    }
    Ok(bytes)
}
fn lines_bytes(p: &[canvas_lines::Ring], capacity: usize) -> Result<usize, Error> {
    let mut bytes = mul(capacity, size_of::<canvas_lines::Ring>())?;
    for r in p {
        bytes = add(bytes, mul(r.capacity(), 8)?)?;
    }
    Ok(bytes)
}

/// Complete ordered source Canvas recipe, including true circles from full
/// Float32 tree matrices and surveyed lamp pairs. Any error discards fresh work.
pub fn prepare_zones(s: &Source<'_>, limits: Limits) -> Result<PreparedZones, ZoneError> {
    let mut b = Budget::new(limits)?;
    let c = preflight(s, &mut b)?;
    let inputs = b.bytes;
    let circles = add(s.tree_matrices.len(), s.reserved.len())?;
    let layer_count = add(add(AREAS.len(), s.roads.len())?, 2)?;
    let draw_count = add(
        add(layer_count, add(add(s.passages.len(), s.walk.len())?, 2)?)?,
        circles,
    )?;
    // Conservative allocation-frontier proof covers both building copies, nested
    // device Vec headers, grouped lines, layers and ordered command metadata.
    let estimate = add(
        add(mul(c.vertices, 32)?, mul(c.contours, 96)?)?,
        add(
            add(mul(c.polygons, 96)?, mul(layer_count, 64)?)?,
            mul(draw_count, size_of::<CurveDraw<'_>>())?,
        )?,
    )?;
    b.bytes(estimate)?;
    b.take(add(
        add(mul(c.vertices, 3)?, mul(c.contours, 3)?)?,
        draw_count,
    )?)?;
    let mut layers = Vec::new();
    layers
        .try_reserve_exact(layer_count)
        .map_err(|_| Error::Allocation)?;
    for &(key, red) in AREAS {
        if let Some(p) = s.areas.get(key) {
            layers.push((polys(p, s.geo)?, Paint::Red(red)));
        }
    }
    for (_, p) in s.roads {
        layers.push((polys(p, s.geo)?, Paint::Black));
    }
    layers.push((polys(s.structures, s.geo)?, Paint::Black));
    let mut buildings = Vec::new();
    buildings
        .try_reserve_exact(s.furniture_buildings.len())
        .map_err(|_| Error::Allocation)?;
    let mut outlines = Vec::new();
    let n = s
        .furniture_buildings
        .iter()
        .map(|b| b.rings.len())
        .sum::<usize>();
    outlines
        .try_reserve_exact(n)
        .map_err(|_| Error::Allocation)?;
    for building in s.furniture_buildings {
        buildings.push(poly(&building.rings, s.geo)?);
        for r in &building.rings {
            outlines.push(ring(r, s.geo)?);
        }
    }
    layers.push((buildings, Paint::Black));
    let mut walls = Vec::new();
    walls
        .try_reserve_exact(s.walls.len() + s.fences.len())
        .map_err(|_| Error::Allocation)?;
    for line in s.walls.iter().chain(s.fences) {
        walls.push(ring(&line.pts, s.geo)?);
    }
    let mut separate = Vec::new();
    separate
        .try_reserve_exact(s.passages.len() + s.walk.len())
        .map_err(|_| Error::Allocation)?;
    for p in s.passages {
        let mut lines = Vec::new();
        lines.try_reserve_exact(1).map_err(|_| Error::Allocation)?;
        lines.push(ring(&p.pts, s.geo)?);
        separate.push((lines, ((p.w + 4.) * 2.) as f32));
    }
    for e in s.walk {
        let mut lines = Vec::new();
        lines.try_reserve_exact(1).map_err(|_| Error::Allocation)?;
        lines.push(ring(&e.pts, s.geo)?);
        separate.push((lines, ((e.width.max(1.5) + 0.4) * 2.) as f32));
    }
    let mut draws = Vec::new();
    draws
        .try_reserve_exact(draw_count)
        .map_err(|_| Error::Allocation)?;
    for (polygons, paint) in &layers {
        draws.push(CurveDraw::Existing(Draw::Fill {
            polygons,
            paint: *paint,
        }));
    }
    draws.push(CurveDraw::Existing(Draw::ClosedStroke {
        rings: &outlines,
        width: 10.,
        paint: Paint::Black,
    }));
    draws.push(CurveDraw::Existing(Draw::Stroke {
        lines: &walls,
        width: 6.,
        cap: Cap::Butt,
        paint: Paint::Black,
    }));
    for (lines, width) in &separate {
        draws.push(CurveDraw::Existing(Draw::Stroke {
            lines,
            width: *width,
            cap: Cap::Butt,
            paint: Paint::Black,
        }));
    }
    for m in s.tree_matrices {
        let a = hypot3([m[0], m[1], m[2]].map(f64::from));
        let d = hypot3([m[8], m[9], m[10]].map(f64::from));
        draws.push(CurveDraw::FullCircle {
            center: s.geo.px(f64::from(m[12]), -f64::from(m[14])),
            radius: (a.max(d) + 0.8) * 2.,
            paint: Paint::Black,
        });
    }
    for p in s.reserved {
        draws.push(CurveDraw::FullCircle {
            center: s.geo.px(f64::from(p[0]), f64::from(p[1])),
            radius: 4.,
            paint: Paint::Black,
        });
    }
    let mut staging = add(
        mul(
            layers.capacity(),
            size_of::<(Vec<canvas_lines::Polygon>, Paint)>(),
        )?,
        mul(draws.capacity(), size_of::<CurveDraw<'_>>())?,
    )?;
    for (p, _) in &layers {
        staging = add(staging, geometry_bytes(p, p.capacity())?)?;
    }
    staging = add(staging, lines_bytes(&outlines, outlines.capacity())?)?;
    staging = add(staging, lines_bytes(&walls, walls.capacity())?)?;
    staging = add(
        staging,
        mul(
            separate.capacity(),
            size_of::<(Vec<canvas_lines::Ring>, f32)>(),
        )?,
    )?;
    for (p, _) in &separate {
        staging = add(staging, lines_bytes(p, p.capacity())?)?;
    }
    if staging > estimate {
        return Err(Error::Limit.into());
    }
    let scratch = limits
        .bytes
        .checked_sub(add(inputs, staging)?)
        .ok_or(Error::Limit)?;
    let l = canvas_lines::Limits {
        scratch_bytes: scratch,
        work: limits.work - b.work,
        cells: limits.cells,
        // Each surveyed lamp and standing tree contributes a separate
        // ordered circle in addition to the preflighted polygon layers.
        // Dense woodland (47_81 alone has 4167 trees) can exhaust the
        // polygon quota before painting any of the actual polygons.
        polygons: add(limits.polygons, circles)?,
        contours: limits.contours,
        vertices: limits.vertices,
        ..Default::default()
    };
    let [w, h] = s.geo.dimensions();
    // The two input counts have independent bounds in preflight. Keep
    // the aggregate edge, contour, vertex, scratch and work safeguards.
    let curves = CurveLimits { circles, ..Default::default() };
    let image = canvas_lines::render_opaque_curves(w, h, &draws, l, curves)?;
    let work = b.work + image.work;
    let result = PreparedZones {
        geo: s.geo,
        image,
        work,
    };
    if result.retained_bytes() > limits.bytes {
        return Err(Error::Limit.into());
    }
    Ok(result)
}
