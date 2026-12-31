//! Canonical broadleaf wood and Source small-tree pivot falls in the same Scene.
//! Rapier owns car response; Source owns the once-only snap, damage and tree pose.
//! Source conifers/shrubs keep their horizontal root contact and fall/flatten rules.
//! Wind deformation remains a separate presentation follow-on.
use super::*;
use rapier3d_f64::{
    math::Vector,
    prelude::{Collider, ColliderBuilder, ColliderHandle},
};
use sop_world::models::standing_trees::PreparedTrees;
pub(super) mod root_proxy;
mod cooking;
mod prop_sweep;
use cooking::CookingWood;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod variant_tests;

// Full local road/rail peers can require more than the original two-tree MVP.
// R35 manual receipt1796345788225-27060 reaches a genuine third required tree.
// Records/receipts are charged by their actual layouts; shape, cold-work and
// static-collider admission remain transactional under the existing Scene caps.
pub(super) const CAPACITY: usize = 16;
// Native storage is derived from the existing R2 static-collider domain. The
// logical Shared/browser bank stays16; only NativeCache49 selects this room.
#[cfg(not(target_arch="wasm32"))]
pub(super) const STORAGE_CAPACITY:usize=super::r2::STATIC_COLLIDERS;
#[cfg(target_arch="wasm32")]
pub(super) const STORAGE_CAPACITY:usize=CAPACITY;
const VERTICES: usize = 134;
const TRIANGLES: usize = 219;
// The final ring connects the fitted stem to the upper branches in both
// authenticated meshes. Index junction bits relative to this ring.
const JUNCTION_START: usize = VERTICES - 10;
fn junction_bit(index: usize) -> Result<u64, Error> {
    if !(JUNCTION_START..VERTICES).contains(&index) {
        return Err(Error::ForeignSource);
    }
    Ok(1 << (index - JUNCTION_START))
}
const SOURCE_RADIUS: f64 = 0.086;
const WOOD_COUNTS: [(usize, usize); 2] = [(822, 1083), (1086, 1405)];
// Six binary levels over the original canonical index order. Leaves contain
// at most 22 triangles; no copied vertices, per-frame allocation or new shape.
const UPPER_NODES: usize = 127;
const UPPER_LEAVES: usize = 63;
#[derive(Clone, Copy)]
struct UpperNode {
    branches: Bounds,
    junction: u64,
    first: u16,
    count: u16,
}
impl UpperNode {
    const EMPTY: Self = Self {
        branches: Bounds { min: DVec3::splat(f64::INFINITY), max: DVec3::splat(f64::NEG_INFINITY) },
        junction: 0, first: 0, count: 0,
    };
}
struct WoodFit {
    matrix: DMat4,
    stem: f64,
    rise: f64,
    outline: [f32; 8],
}
impl WoodFit {
    fn node_bounds(&self, node: &UpperNode, template: &Template) -> Bounds {
        let min = node.branches.min;
        let max = node.branches.max;
        let fit = |y: f64| if y < 0.2 { 0.2 - (0.2 - y) * self.rise } else { y };
        // The circular outline interpolation and radial smoothstep are convex
        // combinations. Include1, both signed extrema and roundoff; multiplying
        // all endpoint pairs also covers nodes wholly on one side of the axis.
        let lower = self.outline.into_iter().map(f64::from).fold(1., f64::min);
        let upper = self.outline.into_iter().map(f64::from).fold(1., f64::max);
        let pad = 64. * f64::EPSILON * (lower.abs() + upper.abs() + 1.);
        let interval = |a: f64, b: f64| {
            let p = [a*(lower-pad), a*(upper+pad), b*(lower-pad), b*(upper+pad)];
            [p.into_iter().fold(f64::INFINITY, f64::min), p.into_iter().fold(f64::NEG_INFINITY, f64::max)]
        };
        let xs = interval(min.x, max.x);
        let zs = interval(min.z, max.z);
        // The signed lower-crown fit can reverse. Include its breakpoint, not
        // just the fitted extrema of a nonlinear source interval.
        let ys = [fit(min.y), fit(max.y), fit(0.2_f64.clamp(min.y, max.y))];
        let ys = [ys.into_iter().fold(f64::INFINITY, f64::min), ys.into_iter().fold(f64::NEG_INFINITY, f64::max)];
        let corners = xs.into_iter().flat_map(|x| ys.into_iter().flat_map(move |y| zs.into_iter().map(move |z| self.matrix.transform_point3(DVec3::new(x,y,z)))));
        let mut out = Bounds::points(corners);
        let mut mask = node.junction;
        while mask != 0 {
            let v = template.vertices[JUNCTION_START + mask.trailing_zeros() as usize];
            mask &= mask - 1;
            // Authenticated lower-stem radius<SOURCE_RADIUS<.15: its actual
            // outline widening is exactly1, including mixed junction faces.
            let y = (-self.stem-0.01)*(1.-v.rise) + (0.2-1.5*self.rise)*v.rise;
            let p = self.matrix.transform_point3(DVec3::new(v.position[0],y,v.position[2]));
            out.min = out.min.min(p); out.max = out.max.max(p);
        }
        // Conservatively cover world transform roundoff and exact tangencies.
        out.expand(128. * f64::EPSILON * (out.min.abs().max(out.max.abs()).max_element()+1.))
    }
}
fn wood_shape_bytes(kind: usize) -> usize {
    if kind>=2{return root_proxy::SHAPE_BYTES;}
    let (v, t) = WOOD_COUNTS[kind];
    v * 48 + t * 256 + 4096
}
// Construction keeps the historical full invoice. Only a completed immutable
// collider can use the same pinned-Parry owned-capacity proof as static Source
// meshes; partial fitting/ID maps stay paid until CookingWood is really dropped.
fn retained_wood_bytes(collider:&Collider,kind:usize)->Result<usize,Error>{
    let bound=wood_shape_bytes(kind);
    let bytes=if kind>=2{bound}else{super::cook::retained_mesh_bytes(collider.shape().as_trimesh().ok_or(Error::Invalid)?).map_err(|_|Error::Invalid)?};
    if bytes>bound{return Err(Error::Limit);}Ok(bytes)
}
/// A broad crown box includes empty space between branches. This narrow proof
/// uses only the actual shared canonical wood triangles and Source rest fit;
/// it never installs a fake crown or waives a genuine upper-wood intersection.
fn triangle_box(points: [DVec3; 3], body: Bounds) -> Result<bool, Error> {
    if points.iter().any(|p| !p.is_finite())
        || !body.min.is_finite()
        || !body.max.is_finite()
        || !body.min.cmple(body.max).all()
    {
        return Err(Error::Invalid);
    }
    let centre = (body.min + body.max) * 0.5;
    let half = (body.max - body.min) * 0.5;
    let p = points.map(|v| v - centre);
    let edges = [p[1] - p[0], p[2] - p[1], p[0] - p[2]];
    let mut axes = [DVec3::ZERO; 13];
    axes[..3].copy_from_slice(&[DVec3::X, DVec3::Y, DVec3::Z]);
    axes[3] = edges[0].cross(edges[1]);
    for (i, e) in edges.into_iter().enumerate() {
        for (j, a) in [DVec3::X, DVec3::Y, DVec3::Z].into_iter().enumerate() {
            axes[4 + i * 3 + j] = e.cross(a);
        }
    }
    for axis in axes {
        if !axis.is_finite() {
            return Err(Error::Invalid);
        }
        if axis.length_squared() <= f64::MIN_POSITIVE {
            continue;
        }
        let projections = p.map(|p| p.dot(axis));
        let lo = projections.into_iter().fold(f64::INFINITY, f64::min);
        let hi = projections.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let r = half.dot(axis.abs());
        if ![lo, hi, r].into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        let near = 16. * f64::EPSILON * (lo.abs() + hi.abs() + r + 1.);
        if lo > r + near || hi < -r - near {
            return Ok(false);
        }
    }
    Ok(true)
}
fn wood_point(
    v: sop_world::models::standing_trees::Vertex,
    m: &DMat4,
    stem: f64,
    rise: f64,
    outline: &[f32; 8],
) -> DVec3 {
    let fit = |y: f64| 0.2 - (0.2 - y) * rise;
    let p = DVec3::from_array(v.position.map(f64::from));
    let radius = p.x.hypot(p.z);
    let t = (-p.z).atan2(p.x) / (std::f64::consts::PI / 4.);
    let mut shape = 0.;
    for (k, value) in outline.iter().enumerate() {
        let d = t - k as f64 + 4.;
        let w = (1. - (d - (d / 8.).floor() * 8. - 4.).abs()).max(0.);
        shape += f64::from(*value) * w;
    }
    let f = ((radius - 0.15) / 0.35).clamp(0., 1.);
    let wide = 1. + (shape - 1.) * f * f * (3. - 2. * f);
    let y = if v.part[1] >= 0. {
        (-stem - 0.01) * (1. - f64::from(v.part[1])) + fit(-1.3) * f64::from(v.part[1])
    } else if p.y < 0.2 {
        fit(p.y)
    } else {
        p.y
    };
    m.transform_point3(DVec3::new(p.x * wide, y, p.z * wide))
}
#[allow(
    clippy::too_many_arguments,
    reason = "Actual canonical Source part, fit, outline and swept body remain explicit"
)]
fn upper_contact(
    source: &PreparedTrees,
    template: &Template,
    matrix: [f32; 16],
    year: f32,
    outline: [f32; 8],
    body: Bounds,
    work: &mut usize,
) -> Result<bool, Error> {
    let m = DMat4::from_cols_array(&matrix.map(f64::from));
    let stem = (f64::from(year) / 4.).floor() / 128.;
    let top = ((stem + 0.52) * 0.17).max(2.2 / m.y_axis.y.max(0.1)) - stem;
    let rise = (0.2 - top) / 1.5;
    if !m.is_finite()
        || !stem.is_finite()
        || !rise.is_finite()
        || outline.iter().any(|v| !v.is_finite())
    {
        return Err(Error::Invalid);
    }
    upper_node_contact(source, template, 0, &WoodFit { matrix:m, stem, rise, outline }, body, work)
}
fn upper_node_contact(source: &PreparedTrees, template: &Template, at: usize, fit: &WoodFit, body: Bounds, work: &mut usize) -> Result<bool, Error> {
    let node = &template.upper_nodes[at];
    *work += 1;
    if *work > 65536 { return Err(Error::Limit); }
    if node.branches.min.x == f64::INFINITY { return Ok(false); }
    *work += 8 + node.junction.count_ones() as usize;
    if *work > 65536 { return Err(Error::Limit); }
    if !body.overlaps(fit.node_bounds(node, template)) { return Ok(false); }
    if at < UPPER_LEAVES {
        return Ok(upper_node_contact(source,template,at*2+1,fit,body,work)? || upper_node_contact(source,template,at*2+2,fit,body,work)?);
    }
    let first = template.wood_indices.start + usize::from(node.first)*3;
    let end = first + usize::from(node.count)*3;
    for tri in source
        .indices()
        .get(first..end)
        .ok_or(Error::Invalid)?
        .as_chunks::<3>()
        .0
    {
        *work += 1;
        if *work > 65536 {
            return Err(Error::Limit);
        }
        let v = tri.map(|i| source.vertices()[i as usize]);
        if !v.iter().all(|v| v.part[0] > 0.5) || !v.iter().any(|v| v.part[1] < 0.) {
            continue;
        }
        *work += 3;
        if *work > 65536 {
            return Err(Error::Limit);
        }
        if triangle_box(v.map(|v| wood_point(v, &fit.matrix, fit.stem, fit.rise, &fit.outline)), body)? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Debug, PartialEq, Eq)]
enum TreeNeed {
    Unused,
    Unsupported,
    Required(usize),
}
#[derive(Clone,Copy)]
struct RootPolicy {ground:f64,reach:Option<f64>}
const BODY_CAPACITY: usize = 2+super::NATIVE_R2_PROP_CAPACITY+super::ridden::CAPACITY;
// Failure-only facts. No retained World/actor owner, heap allocation or new
// gameplay state; the existing scratch reservation pays this stack record.
struct Refusal { stage:&'static str, tile:Option<TileId>, ordinal:Option<usize>, bodies:usize, max_sweep:f64 }
// Refine only a refused full-length estimate. Keep the peer, acceleration
// and numerical allowance and always enforce the same five-metre guard.
fn car_sweep(car: &sop_core::driving::Car, matrix: DMat4, spin: f64, peer: f64, accel: f64) -> f64 {
    let margin = |speed: f64| (speed + 2.5 * peer) * DT + 2. * accel * DT * DT + 0.05;
    let coarse = (car.speed() + 2.5 * peer + spin * car.dimensions().length) * DT
        + 2. * accel * DT * DT + 0.05;
    if coarse > 5. && coarse.is_finite()
        && let Some(bound) = super::hatch::corner_speed(car, matrix)
    {
        let radial = margin(bound);
        if radial > 5. && radial.is_finite()
            && let Some(travel) = super::hatch::corner_axis_travel(car, matrix)
        {
            return travel + margin(0.);
        }
        return radial;
    }
    coarse
}

impl Refusal {
    fn sweep(&mut self, value:f64){if !value.is_finite()||value>self.max_sweep{self.max_sweep=value;}}
}
// Failure-only borrowed exact inputs. Formatting streams one bounded JSON value
// into the existing tracing writer, without a Vec, body requery or normal-step
// copy. The sorted bounds and actual charged index prefix make a reader replay
// independent of uncaptured proposed vehicles and original sort comparisons.
struct QueryRefusal<'a> {
    bodies: &'a [Bounds], chunks: &'a [Chunk], index_work: usize,
    prefix_work: usize, sort_work: usize, rank_work: usize, grid_work: usize, epoch: u64, step: u64,
}
impl std::fmt::Debug for QueryRefusal<'_> {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        write!(f,"{{\"epoch\":{},\"step\":{},\"index_work\":{},\"prefix_work\":{},\"sort_work\":{},\"rank_work\":{},\"grid_work\":{},\"envelope_work\":{},\"homes\":[",self.epoch,self.step,self.index_work,self.prefix_work,self.sort_work,self.rank_work,self.grid_work,if self.grid_work==0{self.bodies.len()*4}else{0})?;
        for (i,c) in self.chunks.iter().enumerate(){
            if i!=0{f.write_str(",")?;}
            write!(f,"[{},{},{},{},{}]",c.ticket.tile.0,c.ticket.tile.1,c.ticket.generation,
                c.world.standing.as_ref().map_or(0,|s|s.instances.count()),
                c.world.standing_request==sop_world::standing_trees::Request::Requested)?;
        }
        f.write_str("],\"bounds\":[")?;
        for (i,b) in self.bodies.iter().enumerate(){
            if i!=0{f.write_str(",")?;}
            write!(f,"[{:?},{:?}]",b.min.to_array(),b.max.to_array())?;
        }
        f.write_str("]}")
    }
}
#[derive(Clone, Copy, Default)]
struct BodyRow { first: u16, end: u16, key:i16 }
// A cached key is the EXACT integral f64 body_row value, never a quantized
// coordinate. Sentinel/out-of-range rows keep the original f64 computation.
fn row_key(row:BodyRow,bodies:&[Bounds],work:&mut usize)->f64{
    *work+=1; // One actual row/key read.
    if row.key==i16::MIN{*work+=1;body_row(&bodies[usize::from(row.first)])}else{f64::from(row.key)}
}
// Conservative occupied-cell filter over the full swept rectangles. Both
// axes wrap, so distant cells can only add false positives. A hit always
// runs the original sorted, padded query. No body or tree is quantized.
use sop_world::standing_trees::{CONTACT_GRID_ROWS as GRID_ROWS, CONTACT_RADII, ContactMask, ContactWindows};
type Grid = [u64; GRID_ROWS];
type Windows = [u64; GRID_ROWS / 4];
#[cfg(test)]
const WINDOW_WORK: usize = 7 * (GRID_ROWS / 4);
fn grid_range(clip: [f64; 4], work: &mut usize) -> (u64, usize, usize) {
    // Floor is monotone, including the saturating float-to-integer cast.
    // Use closed endpoints so a touch exactly on a cell edge survives.
    *work += 4;
    let [x, z, right, bottom] = [clip[0] / 16., clip[1] / 8., clip[2] / 16., clip[3] / 8.].map(|v| v.floor() as i64);
    *work += 2; // bounded column mask and bounded row span
    let mask = u64::MAX.checked_shl(right.abs_diff(x).min(63) as u32 + 1)
        .unwrap_or(0);
    ((!mask).rotate_left(x as u32), z as usize % GRID_ROWS,
        bottom.abs_diff(z).min(GRID_ROWS as u64 - 1) as usize + 1)
}

// The wrapping masks are a conservative broad phase within a Source. Combining
// the whole route into one mask aliases e.g. a parked object 8 km back into the
// city centre. Scope the cover to the actual pivots (which can spill outside
// the authoring tile). Uncertified rows still bypass the mask in sop-world.
const CONTACT_WORDS: usize = GRID_ROWS * CONTACT_RADII.len();
struct ContactCover {
    columns: ContactWindows,
    dirty: [u64; CONTACT_WORDS.div_ceil(64)],
}

impl ContactCover {
    fn new(work: &mut usize) -> Result<Self, Error> {
        *work += CONTACT_WORDS + CONTACT_WORDS.div_ceil(64);
        if *work > 65536 { return Err(Error::Limit); }
        Ok(Self { columns: [0; CONTACT_WORDS], dirty: [0; CONTACT_WORDS.div_ceil(64)] })
    }

    fn for_region(
        &mut self,
        query: &BodyQuery<'_>,
        region: Option<[[f64; 2]; 2]>,
        work: &mut usize,
    ) -> Result<&ContactWindows, Error> {
        // Only reset rows touched for the previous Source, including wrapped rows.
        *work += 2 * self.dirty.len() + 1;
        if *work > 65536 { return Err(Error::Limit); }
        for (i, bits) in self.dirty.iter_mut().enumerate() {
            while *bits != 0 {
                *work += 2;
                if *work > 65536 { return Err(Error::Limit); }
                self.columns[i * 64 + bits.trailing_zeros() as usize] = 0;
                *bits &= *bits - 1;
            }
        }
        let Some([[left, bottom], [right, top]]) = region else { return Ok(&self.columns); };
        // Map (x, y) corresponds to physics (x, -z). Include the full largest
        // certified band before testing the swept bounds, with closed endpoints.
        let reach = CONTACT_RADII[CONTACT_RADII.len() - 1];
        let mut bodies = query.candidates(
            [left - reach, -top - reach, right + reach, -bottom + reach], work,
        )?;
        while let Some(b) = bodies.next(work)? {
            for (band, r) in CONTACT_RADII.into_iter().enumerate() {
                let (columns, first, count) = grid_range([
                    b.min.x - r, b.min.z - r, b.max.x + r, b.max.z + r,
                ], work);
                *work += 2 * count;
                if *work > 65536 { return Err(Error::Limit); }
                for offset in 0..count {
                    let i = band * GRID_ROWS + (first + offset) % GRID_ROWS;
                    self.columns[i] |= columns;
                    self.dirty[i / 64] |= 1_u64 << (i % 64);
                }
            }
        }
        Ok(&self.columns)
    }
}

// Unscoped reference used by the original recorded-query tests.
#[cfg(test)]
fn contact_windows(bodies: &[Bounds], work: &mut usize) -> Result<ContactWindows, Error> {
    let mut cover = [0; GRID_ROWS * CONTACT_RADII.len()];
    *work += cover.len();
    for (rows, r) in cover.as_chunks_mut::<GRID_ROWS>().0.iter_mut().zip(CONTACT_RADII) {
        for b in bodies {
            let (columns, first, count) = grid_range([
                b.min.x - r, b.min.z - r, b.max.x + r, b.max.z + r,
            ], work);
            *work += count;
            if *work > 65536 { return Err(Error::Limit); }
            for offset in 0..count {
                rows[(first + offset) % GRID_ROWS] |= columns;
            }
        }
    }
    Ok(cover)
}

struct BodyScratch {
    windows: Windows,
    grid: Grid,
    bodies: [Bounds; BODY_CAPACITY],
    rows: [BodyRow; BODY_CAPACITY],
    len: usize,
}
impl BodyScratch {
    fn new() -> Self {
        Self { windows: [0; GRID_ROWS / 4], grid: [0; GRID_ROWS], bodies: [UpperNode::EMPTY.branches; BODY_CAPACITY], rows: [BodyRow::default(); BODY_CAPACITY], len: 0 }
    }
    fn push(&mut self, body: Bounds) -> Result<(), Error> {
        let at=self.bodies.get_mut(self.len).ok_or(Error::Limit)?;
        *at=body;self.len+=1;Ok(())
    }
}
struct BodyQuery<'a> {
    windows: &'a Windows,
    grid: Option<&'a Grid>,
    grid_work: usize,
    bodies: &'a [Bounds],
    rows: &'a [BodyRow],
    half_x: f64,
    half_z: f64,
    sort_work: usize,
    envelope: [f64;4],
    rank_work: usize,
    occupied: u64,
    base: f64,
}
// All scratch, slice/cursor headers and four simultaneously live iterator
// copies fit inside the explicitly prepaid complete native aggregate body bank.
const _: () = assert!(BODY_CAPACITY<=u16::MAX as usize
    && std::mem::size_of::<BodyScratch>()+std::mem::size_of::<BodyQuery<'static>>()
        +4*std::mem::size_of::<BodyCandidates<'static>>()
        +std::mem::size_of::<Refusal>()+std::mem::size_of::<usize>()
        +std::mem::size_of::<QueryRefusal<'static>>()+3*std::mem::size_of::<usize>()
        +std::mem::size_of::<[[f64;3];2]>()
        +std::mem::size_of::<[f64;4]>()+std::mem::size_of::<usize>()
        <=std::mem::size_of::<[Option<Bounds>;BODY_CAPACITY]>());
// Internal partition only: no Source/grid/collider geometry is quantized.
// Both query axes retain actual f64 bounds and conservative roundoff padding.
const BODY_ROW: f64 = 32.;
fn centre_x(b: &Bounds) -> f64 { b.min.x * 0.5 + b.max.x * 0.5 }
fn body_row(b: &Bounds) -> f64 { ((b.min.z * 0.5 + b.max.z * 0.5) / BODY_ROW).floor() }
fn body_query<'a>(scratch: &'a mut BodyScratch, work: &mut usize) -> Result<BodyQuery<'a>, Error> {
    let bodies=&mut scratch.bodies[..scratch.len];
    // Small rosters retain the cheaper envelope and ordered row lookup.
    let use_grid = bodies.len() >= 64;
    let mut grid_work = 0;
    if use_grid {
        scratch.grid.fill(0);
        grid_work += GRID_ROWS;
    }
    let mut half_x = 0_f64;let mut half_z = 0_f64;
    let mut envelope=[f64::INFINITY,f64::INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY];
    for b in bodies.iter() {
        *work += 1;
        if !b.min.is_finite() || !b.max.is_finite() || !b.min.cmple(b.max).all() {return Err(Error::Invalid);}
        if use_grid {
            let (columns, first, count) =
                grid_range([b.min.x, b.min.z, b.max.x, b.max.z], &mut grid_work);
            for offset in 0..count {
                grid_work += 1;
                if *work + grid_work > 65536 { *work += grid_work; return Err(Error::Limit); }
                scratch.grid[(first + offset) % GRID_ROWS] |= columns;
            }
        } else {
            // Only the small-roster path consults this rejection envelope.
            *work += 4;
            envelope[0]=envelope[0].min(b.min.x);envelope[1]=envelope[1].min(b.min.z);
            envelope[2]=envelope[2].max(b.max.x);envelope[3]=envelope[3].max(b.max.z);
        }
        half_x = half_x.max((b.max.x - b.min.x) * 0.5);
        half_z = half_z.max((b.max.z - b.min.z) * 0.5);
    }
    if use_grid {
        // A padded rectangle shorter than 16 m in each axis reaches
        // at most one more column and two more rows. Group four
        // adjacent starting rows and union all six possible rows.
        for (i, dst) in scratch.windows.iter_mut().enumerate() {
            grid_work += 7; // six row reads and one shifted union
            if *work + grid_work > 65536 { *work += grid_work; return Err(Error::Limit); }
            let j = 4 * i;
            let m = scratch.grid[j] | scratch.grid[j + 1] | scratch.grid[j + 2]
                | scratch.grid[j + 3] | scratch.grid[(j + 4) % GRID_ROWS] | scratch.grid[(j + 5) % GRID_ROWS];
            *dst = m | m.rotate_right(1);
        }
    }
    *work += grid_work;
    let sort_start=*work;
    bodies.sort_unstable_by(|a,b| {
        *work += 1;
        body_row(a).total_cmp(&body_row(b)).then_with(|| centre_x(a).total_cmp(&centre_x(b)))
    });
    let sort_work=*work-sort_start;
    let mut count=0;let mut previous=f64::NEG_INFINITY;
    // One bit per consecutive 32 m row. Popcount of a prefix gives the
    // exact lower bound in the sorted occupied rows, including empty gaps.
    // Wide or non-cacheable spans retain the ordered f64 search.
    let mut occupied=0_u64;
    let mut base=0.;
    let mut rank_work=0;
    for (i,b) in bodies.iter().enumerate() {
        *work += 2; // Actual bounds read plus row-key comparison.
        let key=body_row(b);
        if key!=previous {
            *work+=2; // The two actual checked cache-range comparisons, once per row.
            let above=key>f64::from(i16::MIN);let below=key<=f64::from(i16::MAX);
            let cached=if above&&below{key as i16}else{i16::MIN};
            if count==0 {base=key;}
            if count==0 || occupied!=0 {
                rank_work+=2; // cache validity and checked bit insertion
                let bit=1_u64.checked_shl((key-base) as u32);
                occupied=if cached==i16::MIN {0} else {bit.map_or(0,|b|occupied|b)};
            }
            scratch.rows[count]=BodyRow {first:u16::try_from(i).map_err(|_|Error::Limit)?,end:0,key:cached};count+=1;previous=key;
        }
        scratch.rows[count-1].end=u16::try_from(i+1).map_err(|_|Error::Limit)?;
    }
    if !half_x.is_finite() || !half_z.is_finite() { return Err(Error::Invalid); }
    if *work > 65536 {return Err(Error::Limit);}
    *work+=rank_work;
    if *work>65536{return Err(Error::Limit);}
    Ok(BodyQuery {windows:&scratch.windows,grid:use_grid.then_some(&scratch.grid),grid_work,occupied,base,rank_work,bodies, rows:&scratch.rows[..count], half_x, half_z, sort_work,envelope})
}
#[derive(Clone, Copy)]
struct BodyCandidates<'a> {
    bodies: &'a [Bounds],
    rows: &'a [BodyRow],
    cursor: usize,
    at: usize,
    until: usize,
    lower: f64,
    upper: f64,
    upper_row: f64,
    clip: [f64;4],
}
impl<'a> BodyCandidates<'a> {
    fn next(&mut self, work: &mut usize) -> Result<Option<&'a Bounds>, Error> {
        loop {
            if self.at < self.until {
                let b = &self.bodies[self.at];self.at += 1;
                *work += 1; // Each actual bounds read, including cheap 2D misses.
                if *work > 65536 { return Err(Error::Limit); }
                if b.min.x <= self.clip[2] && b.max.x >= self.clip[0]
                    && b.min.z <= self.clip[3] && b.max.z >= self.clip[1] {return Ok(Some(b));}
                continue;
            }
            if self.cursor == self.rows.len() {return Ok(None);}
            let row=self.rows[self.cursor];self.cursor+=1;
            let key=row_key(row,self.bodies,work);
            if *work > 65536 {return Err(Error::Limit);}
            // Occupied rows are ordered. This exact upper guard replaces a
            // second global binary search, including when the window is empty.
            if key>self.upper_row {
                self.cursor=self.rows.len();return Ok(None);
            }
            let first=usize::from(row.first);let bodies=&self.bodies[first..usize::from(row.end)];
            // Retain the centre of the first qualifying suffix during the
            // lower-bound search. Remote trees can reject the entire suffix
            // without a second bounds read. Equal centres stay in the window.
            let (mut lo, mut hi) = (0, bodies.len());
            let mut first_centre = f64::INFINITY;
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                *work += 1;
                if *work > 65536 { return Err(Error::Limit); }
                let centre = centre_x(&bodies[mid]);
                if centre < self.lower {
                    lo = mid + 1;
                } else {
                    hi = mid;
                    first_centre = centre;
                }
            }
            if lo == bodies.len() { continue; }
            *work += 1;
            if *work > 65536 { return Err(Error::Limit); }
            if first_centre > self.upper { continue; }
            self.at = first + lo;
            // Small windows are common. Probe the next centre once, then
            // retain the logarithmic upper bound on a dense remainder.
            let mut end = lo + 1;
            if end < bodies.len() {
                *work += 1;
                if *work > 65536 { return Err(Error::Limit); }
                if centre_x(&bodies[end]) <= self.upper {
                    end += 1;
                    end += bodies[end..].partition_point(|b| { *work += 1; centre_x(b) <= self.upper });
                    if *work > 65536 { return Err(Error::Limit); }
                }
            }
            self.until = first + end;
        }
    }
}
impl BodyQuery<'_> {
    fn candidates(&self, clip: [f64;4], work: &mut usize) -> Result<BodyCandidates<'_>, Error> {
        let [lo, bottom, hi, top] = clip;
        if clip.iter().any(|v|!v.is_finite()) || lo>hi || bottom>top {return Err(Error::Invalid);}
        let pad=64.*f64::EPSILON*(lo.abs()+hi.abs()+bottom.abs()+top.abs()+self.half_x+self.half_z+1.);
        if !pad.is_finite() {return Err(Error::Invalid);}
        // Use the SAME padded closed interval as each body's final 2D test.
        // Strict separation alone rejects; touching and padded-only overlap
        // still follow the unchanged ordered row/candidate proof below.
        let outside = if let Some(grid) = self.grid {
            *work += 2;
            if ((hi + pad) - (lo - pad)).max((top + pad) - (bottom - pad)) < 16. {
                *work += 3;
                if *work > 65536 { return Err(Error::Limit); }
                let col = ((lo - pad) / 16.).floor() as i64;
                let row = ((bottom - pad) / 8.).floor() as i64;
                if self.windows[(row as usize % GRID_ROWS) / 4] & (1 << (col as u32 % 64)) == 0 {
                    return Ok(BodyCandidates{bodies:self.bodies,rows:&[],cursor:0,at:0,until:0,
                        lower:0.,upper:0.,upper_row:0.,clip:[lo-pad,bottom-pad,hi+pad,top+pad]});
                }
            }
            let (columns, first, count) =
                grid_range([lo-pad, bottom-pad, hi+pad, top+pad], work);
            let mut empty = true;
            for offset in 0..count {
                *work += 1;
                if *work > 65536 { return Err(Error::Limit); }
                if grid[(first + offset) % GRID_ROWS] & columns != 0 {
                    empty = false;
                    break;
                }
            }
            empty
        } else {
            ({*work+=1;hi+pad<self.envelope[0]})
                ||{*work+=1;lo-pad>self.envelope[2]}
                ||{*work+=1;top+pad<self.envelope[1]}
                ||{*work+=1;bottom-pad>self.envelope[3]}
        };
        if *work>65536{return Err(Error::Limit);}
        if outside {
            return Ok(BodyCandidates{bodies:self.bodies,rows:&[],cursor:0,at:0,until:0,
                lower:0.,upper:0.,upper_row:0.,clip:[lo-pad,bottom-pad,hi+pad,top+pad]});
        }
        let lower_row=((bottom-self.half_z-pad)/BODY_ROW).floor();
        let upper_row=((top+self.half_z+pad)/BODY_ROW).floor();
        let start=if self.occupied!=0 {
            // Float-to-unsigned conversion saturates negative offsets at
            // zero. The checked shift yields an all-ones prefix at 64+.
            *work+=2; // checked prefix and occupied-mask rank
            let prefix=1_u64.checked_shl((lower_row-self.base) as u32)
                .unwrap_or(0).wrapping_sub(1);
            (self.occupied & prefix).count_ones() as usize
        }else{
            self.rows.partition_point(|r|row_key(*r,self.bodies,work)<lower_row)
        };
        if *work>65536 {return Err(Error::Limit);}
        Ok(BodyCandidates {bodies:self.bodies,rows:&self.rows[start..],cursor:0,at:0,until:0,
            lower:lo-self.half_x-pad,upper:hi+self.half_x+pad,upper_row,clip:[lo-pad,bottom-pad,hi+pad,top+pad]})
    }
}
fn required_tree(
    source: &PreparedTrees,
    templates: &[Template; 2],
    trees: &sop_world::tree_instances::Instances,
    i: usize,
    query: &BodyQuery<'_>,
    work: &mut usize,
    ground: Option<RootPolicy>,
) -> Result<TreeNeed, Error> {
    let broadleaf = trees
        .count()
        .checked_sub(trees.big + trees.shrubs + trees.conifers)
        .ok_or(Error::Invalid)?;
    let matrix = *trees.matrices.get(i).ok_or(Error::Invalid)?;
    *work += 1;
    if *work > 65536 {
        return Err(Error::Limit);
    }
    let x = f64::from(matrix[12]);
    let z = f64::from(matrix[14]);
    let crown = DVec3::new(
        f64::from(matrix[0]),
        f64::from(matrix[1]),
        f64::from(matrix[2]),
    )
    .length();
    let other = DVec3::new(
        f64::from(matrix[8]),
        f64::from(matrix[9]),
        f64::from(matrix[10]),
    )
    .length();
    let root_kind=i>=broadleaf+trees.big;
    let source_circle=0.35+0.06*crown;
    let radius = if root_kind {ground.and_then(|p|p.reach).unwrap_or(source_circle)}else{source_circle.max(SOURCE_RADIUS * (crown + other))};
    let kind = usize::from(i >= broadleaf);
    // tileWorker omits room-fitted instances with no visible crown.
    if crown < 0.01 { return Ok(TreeNeed::Unused); }
    let mature = i < broadleaf + trees.big && (i >= broadleaf || crown >= 0.5);
    let coarse = if mature {
        *work += 4;
        Some(templates[kind].horizontal_envelope(
            matrix,
            *trees.yearly.get(i).ok_or(Error::Invalid)?,
            *trees.outlines.get(i).ok_or(Error::Invalid)?,
        )?)
    } else {
        None
    };
    let bodies = query.candidates([
        coarse.map_or(x - radius, |b| b[0].min(x - radius)),
        coarse.map_or(z - radius, |b| b[1].min(z - radius)),
        coarse.map_or(x + radius, |b| b[2].max(x + radius)),
        coarse.map_or(z + radius, |b| b[3].max(z + radius)),
    ],work)?;
    if root_kind {
        let ground_y = ground.map(|p| p.ground).filter(|g| g.is_finite());
        let mut scan = bodies;
        while let Some(b) = scan.next(work)? {
            *work += 1;
            if *work > 65536 { return Err(Error::Limit); }
            if !b.horizontal(x, z, radius) { continue; }
            let Some(g) = ground_y else { return Ok(TreeNeed::Unsupported); };
            if b.min.y <= g + 2.5 && b.max.y >= g - 2.5 {
                return Ok(TreeNeed::Required(if i < trees.count() - trees.conifers { 2 } else { 3 }));
            }
        }
        return Ok(TreeNeed::Unused);
    }
    let (mut near, mut possible_upper) = (false, false);
    let mut singleton = None;
    let mut multiple = false;
    let mut scan = bodies;
    while let Some(body) = scan.next(work)? {
        multiple |= singleton.replace(scan.at - 1).is_some();
        *work += if coarse.is_some() { 2 } else { 1 };
        if *work > 65536 {
            return Err(Error::Limit);
        }
        near |= body.horizontal(x, z, radius);
        possible_upper |= coarse.is_some_and(|b| {
            body.min.x <= b[2] && body.max.x >= b[0] && body.min.z <= b[3] && body.max.z >= b[1]
        });
    }
    if !near && !possible_upper {
        return Ok(TreeNeed::Unused);
    }
    // The complete scan proved which swept bounds intersect the clip.
    // Revisit a sole match directly, still billing each bounds read.
    let bodies = match singleton {
        Some(at) if !multiple => BodyCandidates {
            at, until: at + 1, cursor: bodies.rows.len(), ..bodies
        },
        _ => bodies,
    };
    let mut needed = false;
    if near {
        if i >= broadleaf + trees.big || i < broadleaf && crown < 0.5 {
            return Ok(TreeNeed::Unsupported);
        }
        *work += VERTICES;
        if *work > 65536 { return Err(Error::Limit); }
        let (points, _) = templates[kind].positions(matrix, *trees.yearly.get(i).ok_or(Error::Invalid)?)?;
        let bounds = Bounds::points(points);
        let mut scan = bodies;
        while let Some(body) = scan.next(work)? {
            if !body.horizontal(x, z, radius) || body.max.y < bounds.min.y { continue; }
            *work += 1;
            if *work > 65536 { return Err(Error::Limit); }
            needed |= body.overlaps(bounds.expand(0.05));
        }
        // Both proofs request the SAME full-wood collider. No upper triangle
        // needs testing after the unchanged lower-stem proof already succeeds.
        if needed { return Ok(TreeNeed::Required(kind)); }
    }
    if possible_upper {
        *work += 8 + templates[kind].junction.count_ones() as usize;
        if *work > 65536 {
            return Err(Error::Limit);
        }
        let upper = templates[kind].upper_bounds(
            matrix,
            *trees.yearly.get(i).ok_or(Error::Invalid)?,
            *trees.outlines.get(i).ok_or(Error::Invalid)?,
        )?;
        let mut scan = bodies;
        while let Some(body) = scan.next(work)? {
            *work += 1;
            if *work > 65536 {
                return Err(Error::Limit);
            }
            if body.overlaps(upper.expand(0.05))
                && upper_contact(
                    source,
                    &templates[kind],
                    matrix,
                    *trees.yearly.get(i).ok_or(Error::Invalid)?,
                    *trees.outlines.get(i).ok_or(Error::Invalid)?,
                    body.expand(0.05),
                    &mut *work,
                )?
            {
                needed = true;
                break;
            }
        }
    }
    if !needed {
        return Ok(TreeNeed::Unused);
    }

    Ok(TreeNeed::Required(kind))
}

// Same conservative source-trimesh formula as cook.rs, including conversion.
pub(super) const SHAPE_BYTES: usize = WOOD_COUNTS[1].0 * 48 + WOOD_COUNTS[1].1 * 256 + 4096;
#[derive(Clone, Copy, Default)]
struct Vertex {
    position: [f64; 3],
    rise: f64,
}
struct Template {
    vertices: [Vertex; VERTICES],
    upper: Bounds,
    junction: u64,
    // Immutable authored wood only. Other tree kinds and foliage do not need
    // entries in this part's cold source-index map.
    wood_vertices: std::ops::Range<u32>,
    wood_indices: std::ops::Range<usize>,
    wood_extent: [f64; 2],
    upper_nodes: [UpperNode; UPPER_NODES],
    construction_work: usize,
}
impl Template {
    fn prepare(source: &PreparedTrees, part: usize) -> Result<Self, Error> {
        let part = source.parts().get(part).ok_or(Error::Invalid)?;
        let mut out = Self {
            vertices: [Vertex::default(); VERTICES],
            upper: Bounds {
                min: DVec3::splat(f64::INFINITY),
                max: DVec3::splat(f64::NEG_INFINITY),
            },
            junction: 0,
            wood_vertices: 0..0,
            wood_indices: 0..0,
            wood_extent: [0.; 2],
            upper_nodes: [UpperNode::EMPTY; UPPER_NODES],
            construction_work: 0,
        };
        let (mut vertices, mut triangles) = (0, 0);
        let mut ids = [u32::MAX; VERTICES];
        let end = part.first.checked_add(part.count).ok_or(Error::Limit)? as usize;
        for (triangle, tri) in source
            .indices()
            .get(part.first as usize..end)
            .ok_or(Error::Invalid)?
            .as_chunks::<3>()
            .0
            .iter().enumerate()
        {
            if tri
                .iter()
                .all(|i| source.vertices()[*i as usize].part[0] > 0.5)
            {
                let first = part.first as usize + triangle * 3;
                if out.wood_indices.is_empty(){out.wood_indices.start=first;}
                out.wood_indices.end=first+3;
                for &id in tri {
                    let v=source.vertices()[id as usize];
                    if !v.position.iter().all(|v|v.is_finite()){return Err(Error::ForeignSource);}
                    out.wood_extent[0]=out.wood_extent[0].max(f64::from(v.position[0]).abs());
                    out.wood_extent[1]=out.wood_extent[1].max(f64::from(v.position[2]).abs());
                    out.wood_vertices.start = if out.wood_vertices.is_empty(){id}else{out.wood_vertices.start.min(id)};
                    out.wood_vertices.end = out
                        .wood_vertices
                        .end
                        .max(id.checked_add(1).ok_or(Error::Limit)?);
                }
            }
            if !tri.iter().all(|i| {
                source
                    .vertices()
                    .get(*i as usize)
                    .is_some_and(|v| v.part[0] > 0.5 && v.part[1] >= 0.)
            }) {
                continue;
            }
            if triangles == TRIANGLES {
                return Err(Error::ForeignSource);
            }
            for &id in tri {
                if !ids[..vertices].contains(&id) {
                    if vertices == VERTICES {
                        return Err(Error::ForeignSource);
                    }
                    let v = source.vertices()[id as usize];
                    if v.position.iter().any(|v| !v.is_finite())
                        || !(0. ..=1.).contains(&v.part[1])
                        || f64::from(v.position[0]).hypot(f64::from(v.position[2])) > SOURCE_RADIUS
                    {
                        return Err(Error::ForeignSource);
                    }
                    ids[vertices] = id;
                    out.vertices[vertices] = Vertex {
                        position: v.position.map(f64::from),
                        rise: f64::from(v.part[1]),
                    };
                    vertices += 1;
                }
            }
            triangles += 1;
        }
        if vertices != VERTICES || triangles != TRIANGLES {
            return Err(Error::ForeignSource);
        }
        // Only a conservative refusal bound, not extra rigid geometry. Derive
        // it from actual canonical upper wood, not the leafy visual bounds.
        for tri in source.indices()[part.first as usize..end]
            .as_chunks::<3>()
            .0
        {
            let vertices = tri.map(|id| source.vertices()[id as usize]);
            if vertices.iter().all(|v| v.part[0] > 0.5) && vertices.iter().any(|v| v.part[1] < 0.) {
                for (&id, v) in tri.iter().zip(vertices) {
                    if v.part[1] >= 0. {
                        // Mixed junction triangles use the actual grown stem
                        // endpoint, not the crown's fit of its original Y.
                        let at = ids
                            .iter()
                            .position(|&i| i == id)
                            .ok_or(Error::ForeignSource)?;
                        out.junction |= junction_bit(at)?;
                    }
                    let p = DVec3::from_array(v.position.map(f64::from));
                    out.upper.min = out.upper.min.min(p);
                    out.upper.max = out.upper.max.max(p);
                }
            }
        }
        if out.junction != (1 << (VERTICES - JUNCTION_START)) - 1
            || !out.upper.min.is_finite()
            || !out.upper.max.is_finite()
            || out.wood_vertices.is_empty()
            || out.wood_indices.is_empty()
            || out.wood_vertices.end as usize > source.vertices().len()
        {
            return Err(Error::ForeignSource);
        }
        let count = u16::try_from(out.wood_indices.len()/3).map_err(|_|Error::ForeignSource)?;
        out.prepare_upper_node(source, &ids, 0, 0, count)?;
        Ok(out)
    }
    fn prepare_upper_node(&mut self, source: &PreparedTrees, ids: &[u32; VERTICES], at: usize, first: u16, count: u16) -> Result<(), Error> {
        self.construction_work += 1;
        let mut node = UpperNode { first, count, ..UpperNode::EMPTY };
        if at < UPPER_LEAVES {
            let left = count/2;
            self.prepare_upper_node(source,ids,at*2+1,first,left)?;
            self.prepare_upper_node(source,ids,at*2+2,first+left,count-left)?;
            for child in [&self.upper_nodes[at*2+1], &self.upper_nodes[at*2+2]] {
                self.construction_work += 1;
                node.branches.min=node.branches.min.min(child.branches.min);
                node.branches.max=node.branches.max.max(child.branches.max);
                node.junction |= child.junction;
            }
        } else {
            let start=self.wood_indices.start+usize::from(first)*3;
            let end=start+usize::from(count)*3;
            for tri in source.indices()[start..end].as_chunks::<3>().0 {
                self.construction_work += 4; // Actual triangle and three source vertex reads.
                let vertices=tri.map(|id|source.vertices()[id as usize]);
                if !vertices.iter().all(|v|v.part[0]>0.5) || !vertices.iter().any(|v|v.part[1]<0.) {continue;}
                for (&id,v) in tri.iter().zip(vertices) {
                    if v.part[1]<0. {
                        let p=DVec3::from_array(v.position.map(f64::from));
                        node.branches.min=node.branches.min.min(p);node.branches.max=node.branches.max.max(p);
                    } else {
                        let index=ids.iter().position(|&i|{self.construction_work+=1;i==id}).ok_or(Error::ForeignSource)?;
                        node.junction |= junction_bit(index)?;
                    }
                }
            }
        }
        if self.construction_work > 65536 { return Err(Error::Limit); }
        self.upper_nodes[at]=node;
        Ok(())
    }
    /// Conservative X/Z envelope of ALL authored wood, including the junction.
    /// Source fitting changes Y only; outline widening stays within max(abs).
    /// This cheap rejection never replaces the exact upper triangle proof.
    fn horizontal_envelope(
        &self,
        matrix: [f32; 16],
        year: f32,
        outline: [f32; 8],
    ) -> Result<[f64; 4], Error> {
        let m = DMat4::from_cols_array(&matrix.map(f64::from));
        if !m.is_finite()
            || m.y_axis.y <= 0.
            || m.x_axis.y != 0.
            || m.z_axis.y != 0.
            || m.y_axis.x != 0.
            || m.y_axis.z != 0.
            || !year.is_finite()
            || outline.iter().any(|v| !v.is_finite())
        {
            return Err(Error::ForeignSource);
        }
        let wide = outline
            .into_iter()
            .map(|v| f64::from(v).abs())
            .fold(1., f64::max);
        let x = wide
            * (m.x_axis.x.abs() * self.wood_extent[0] + m.z_axis.x.abs() * self.wood_extent[1])
            + 0.1;
        let z = wide
            * (m.x_axis.z.abs() * self.wood_extent[0] + m.z_axis.z.abs() * self.wood_extent[1])
            + 0.1;
        Ok([
            m.w_axis.x - x,
            m.w_axis.z - z,
            m.w_axis.x + x,
            m.w_axis.z + z,
        ])
    }
    fn upper_bounds(
        &self,
        matrix: [f32; 16],
        year: f32,
        outline: [f32; 8],
    ) -> Result<Bounds, Error> {
        let m = DMat4::from_cols_array(&matrix.map(f64::from));
        // Actual Source compose is XYZ Euler(0,yaw,0), never arbitrary tilt.
        if !m.is_finite()
            || m.y_axis.y <= 0.
            || m.x_axis.y != 0.
            || m.z_axis.y != 0.
            || m.y_axis.x != 0.
            || m.y_axis.z != 0.
            || !year.is_finite()
            || outline.iter().any(|v| !v.is_finite())
        {
            return Err(Error::ForeignSource);
        }
        let stem = (f64::from(year) / 4.).floor() / 128.;
        let top = ((stem + 0.52) * 0.17).max(2.2 / m.y_axis.y.max(0.1)) - stem;
        let scale = (0.2 - top) / 1.5;
        if !scale.is_finite() {
            return Err(Error::Invalid);
        }
        let fit = |y: f64| if y < 0.2 { 0.2 - (0.2 - y) * scale } else { y };
        let wide = outline
            .into_iter()
            .map(|v| f64::from(v).abs())
            .fold(1., f64::max);
        let min = self.upper.min;
        let max = self.upper.max;
        // Source permits a signed lower-crown fit. It is piecewise affine and
        // can reverse below TREE_FROM, so both endpoints AND the breakpoint
        // determine its Y interval. Both branch limits equal .2 because
        // .2-(.2-.2)*finite_scale=.2: Source fitting is continuous there.
        // Keep the same eight transformed corners.
        let ys = [fit(min.y), fit(max.y), fit(0.2_f64.clamp(min.y, max.y))];
        let y_min = ys.into_iter().fold(f64::INFINITY, f64::min);
        let y_max = ys.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let corners = [min.x * wide, max.x * wide].into_iter().flat_map(|x| {
            [y_min, y_max].into_iter().flat_map(move |y| {
                [min.z * wide, max.z * wide]
                    .into_iter()
                    .map(move |z| m.transform_point3(DVec3::new(x, y, z)))
            })
        });
        let mut junction_mask = self.junction;
        let junction = std::iter::from_fn(|| {
            if junction_mask == 0 {
                return None;
            }
            let i = junction_mask.trailing_zeros() as usize;
            junction_mask &= junction_mask - 1;
            let v = self.vertices[JUNCTION_START + i];
            let y = (-stem - 0.01) * (1. - v.rise) + top * v.rise;
            Some(m.transform_point3(DVec3::new(v.position[0], y, v.position[2])))
        });
        Ok(Bounds::points(corners.chain(junction)))
    }
    fn fitting(matrix:[f32;16],year:f32)->Result<(DMat4,f64,f64),Error>{
        let m = DMat4::from_cols_array(&matrix.map(f64::from));
        if !m.is_finite()
            || m.determinant() <= 0.
            || m.x_axis.w != 0.
            || m.y_axis.w != 0.
            || m.z_axis.w != 0.
            || m.w_axis.w != 1.
            || !year.is_finite()
            || year < 0.
        {
            return Err(Error::Invalid);
        }
        let unit = m.y_axis.truncate().length();
        if unit <= 0. {
            return Err(Error::Invalid);
        }
        let stem = (f64::from(year) / 4.).floor() / 128.;
        // Source streetTree crown_base/fit(-1.3). The canonical lower stem's
        // radius<.15 means Source outline fitting leaves its X/Z unchanged.
        let top = ((stem + 0.52) * 0.17).max(2.2 / unit.max(0.1)) - stem;
        Ok((m,stem,top))
    }
    fn positions(&self, matrix: [f32; 16], year: f32) -> Result<([DVec3; VERTICES], f64), Error> {
        let (m,stem,top)=Self::fitting(matrix,year)?;
        let mut crown = f64::INFINITY;
        let positions = std::array::from_fn(|i| {
            let v = self.vertices[i];
            let y = (-stem - 0.01) * (1. - v.rise) + top * v.rise;
            let p = m.transform_point3(DVec3::new(v.position[0], y, v.position[2]));
            if v.rise == 1. {
                crown = crown.min(p.y);
            }
            p
        });
        if positions.iter().any(|p| !p.is_finite()) || !crown.is_finite() {
            return Err(Error::Invalid);
        }
        Ok((positions, crown))
    }
    #[cfg(test)]
    fn cook(
        &self,
        source: &PreparedTrees,
        c: &Candidate,
        outline: [f32; 8],
    ) -> Result<Collider, Error> {
        // Validate the same actual source fit before the cold-only allocation.
        self.positions(c.matrix, c.year)?;
        let m = DMat4::from_cols_array(&c.matrix.map(f64::from));
        let stem = (f64::from(c.year) / 4.).floor() / 128.;
        let top = ((stem + 0.52) * 0.17).max(2.2 / m.y_axis.y.max(0.1)) - stem;
        let rise = (0.2 - top) / 1.5;
        // Keep the BVH near its genuine root; map coordinates are not rounded
        // through a render mesh and no reference height is subtracted again.
        let pivot = DVec3::new(f64::from(c.matrix[12]), 0., f64::from(c.matrix[14]));
        let mut vertices = Vec::new();
        vertices
            .try_reserve_exact(WOOD_COUNTS[c.kind].0)
            .map_err(|_| Error::Limit)?;
        let mut triangles = Vec::new();
        triangles
            .try_reserve_exact(WOOD_COUNTS[c.kind].1)
            .map_err(|_| Error::Limit)?;
        // A temporary source-index map belongs to the conservative converted
        // shape credit. No expanded tree geometry is retained in owner records.
        let mut ids = Vec::new();
        ids.try_reserve_exact(self.wood_vertices.len())
            .map_err(|_| Error::Limit)?;
        ids.resize(self.wood_vertices.len(), u32::MAX);
        let part = &source.parts()[c.kind + 4];
        for tri in source.indices()[part.first as usize..(part.first + part.count) as usize]
            .as_chunks::<3>()
            .0
        {
            if !tri
                .iter()
                .all(|&i| source.vertices()[i as usize].part[0] > 0.5)
            {
                continue;
            }
            if triangles.len() == WOOD_COUNTS[c.kind].1 {
                return Err(Error::ForeignSource);
            }
            let mut out = [0; 3];
            for (k, &id) in tri.iter().enumerate() {
                let at = ids
                    .get_mut(
                        id.checked_sub(self.wood_vertices.start)
                            .ok_or(Error::ForeignSource)? as usize,
                    )
                    .ok_or(Error::ForeignSource)?;
                if *at == u32::MAX {
                    if vertices.len() == WOOD_COUNTS[c.kind].0 {
                        return Err(Error::ForeignSource);
                    }
                    let p = wood_point(source.vertices()[id as usize], &m, stem, rise, &outline)
                        - pivot;
                    if !p.is_finite() {
                        return Err(Error::Invalid);
                    }
                    *at = vertices.len() as u32;
                    vertices.push(Vector::from_array(p.to_array()));
                }
                out[k] = *at;
            }
            triangles.push(out);
        }
        if (vertices.len(), triangles.len()) != WOOD_COUNTS[c.kind] {
            return Err(Error::ForeignSource);
        }
        Ok(ColliderBuilder::trimesh(vertices, triangles)
            .map_err(|_| Error::Invalid)?
            .translation(Vector::from_array(pivot.to_array()))
            .friction(0.7)
            .restitution(0.)
            .build())
    }
}
#[derive(Clone, Copy)]
struct Bounds {
    min: DVec3,
    max: DVec3,
}
impl Bounds {
    fn points(points: impl IntoIterator<Item = DVec3>) -> Self {
        let mut out = Self {
            min: DVec3::splat(f64::INFINITY),
            max: DVec3::splat(f64::NEG_INFINITY),
        };
        for p in points {
            out.min = out.min.min(p);
            out.max = out.max.max(p);
        }
        out
    }
    fn expand(self, r: f64) -> Self {
        Self {
            min: self.min - DVec3::splat(r),
            max: self.max + DVec3::splat(r),
        }
    }
    fn overlaps(self, b: Self) -> bool {
        self.min.cmple(b.max).all() && b.min.cmple(self.max).all()
    }
    fn horizontal(self, x: f64, z: f64, r: f64) -> bool {
        x + r >= self.min.x && x - r <= self.max.x && z + r >= self.min.z && z - r <= self.max.z
    }
}
#[derive(Clone, Copy)]
struct Candidate {
    chunk: usize,
    ticket: Ticket,
    ordinal: usize,
    matrix: [f32; 16],
    year: f32,
    kind: usize,
}
struct PreparedWood {
    candidate: Candidate,
    world: std::sync::Weak<World>,
    collider: Collider,
    shape_bytes: usize,
}
fn same_recipe(a:&Candidate,world:&std::sync::Weak<World>,c:&Candidate,chunks:&[Chunk])->bool{
    a.ticket==c.ticket&&a.ordinal==c.ordinal&&a.kind==c.kind
        &&a.matrix==c.matrix&&a.year.to_bits()==c.year.to_bits()
        &&world.as_ptr()==Arc::as_ptr(&chunks[c.chunk].world)
}
impl PreparedWood {
    fn matches(&self,c:&Candidate,chunks:&[Chunk])->bool {
        same_recipe(&self.candidate,&self.world,c,chunks)
    }
}
fn cook_work(source:&PreparedTrees,templates:&[Template;2],c:&Candidate)->usize {
    if c.kind>=2 {1}else{templates[c.kind].wood_vertices.len()+VERTICES
        +source.parts()[c.kind+4].count as usize/3+WOOD_COUNTS[c.kind].0}
}
// posts.ts and treeFalls.ts use performance.now(). A live frame can have
// several solves while waiting for transit. Only the first removes the
// collider. A host without a presentation clock uses deterministic ticks.
#[derive(Clone, Copy)]
enum Fall {
    Standing,
    Snapped,
    Timed(f64),
    Ticks(f64),
    Settled,
}
impl Fall {
    fn active(self) -> bool {
        !matches!(self, Self::Standing | Self::Settled)
    }
    fn seconds(self, now: Option<f64>) -> Option<f64> {
        match self {
            Self::Standing => None,
            Self::Snapped => Some(0.),
            Self::Timed(start) => Some((now? - start).clamp(0., 1.2)),
            Self::Ticks(elapsed) => Some(elapsed),
            Self::Settled => Some(1.2),
        }
    }
    fn advance(&mut self, now: Option<f64>) -> Option<f64> {
        *self = match *self {
            Self::Standing | Self::Settled => return None,
            Self::Snapped => now.map_or(Self::Ticks(DT), Self::Timed),
            Self::Timed(start) => Self::Timed(start),
            Self::Ticks(t) => Self::Ticks(t + DT),
        };
        let elapsed = self.seconds(now)?;
        if elapsed >= 1.2 {
            *self = Self::Settled;
        }
        let u = (elapsed / 1.1).min(1.);
        Some((std::f64::consts::FRAC_PI_2 - 0.06) * u * u)
    }
}
const _: () = assert!(size_of::<Fall>() <= size_of::<Option<f64>>());
struct Installed {
    ticket: Ticket,
    world: Arc<World>,
    ordinal: usize,
    matrix: [f32; 16],
    year: f32,
    digest: [u8; 32],
    kind: usize,
    collider: Option<ColliderHandle>,
    shape_bytes: usize,
    fall: Fall,
}
impl Installed {
    fn matches(&self, c: &Candidate, chunks: &[Chunk]) -> bool {
        self.ticket == c.ticket
            && self.ordinal == c.ordinal
            && Arc::ptr_eq(&self.world, &chunks[c.chunk].world)
    }
    fn check(&self, world: &World) -> bool {
        world.standing.as_ref().is_some_and(|s| {
            let t = &s.instances;
            let broadleaf = t.count().saturating_sub(t.big + t.shrubs + t.conifers);
            let crown = DVec3::new(
                f64::from(self.matrix[0]),
                f64::from(self.matrix[1]),
                f64::from(self.matrix[2]),
            )
            .length();
            let same_kind = match self.kind {
                0=>self.ordinal<broadleaf&&crown>=0.5,
                1=>self.ordinal>=broadleaf&&self.ordinal<broadleaf+t.big,
                2=>self.ordinal>=broadleaf+t.big&&self.ordinal<t.count()-t.conifers,
                3=>self.ordinal>=t.count()-t.conifers&&self.ordinal<t.count(),
                _=>false,
            };
            crown >= 0.01 && same_kind
                && s.instances
                    .matrices
                    .get(self.ordinal)
                    .is_some_and(|matrix| {
                        matrix
                            .iter()
                            .zip(self.matrix)
                            .enumerate()
                            .all(|(i, (a, b))| i == 13 || *a == b)
                    })
                && self.world.standing.as_ref().is_some_and(|old| {
                    old.instances.outlines.get(self.ordinal)
                        == s.instances.outlines.get(self.ordinal)
                })
                && s.instances
                    .yearly
                    .get(self.ordinal)
                    .is_some_and(|y| y.to_bits() == self.year.to_bits())
        })
    }
}
#[derive(Clone, Copy, serde::Serialize)]
pub(super) struct Contact {
    epoch: u64,
    ticket: Ticket,
    ordinal: usize,
    sequence: u64,
    point: [f64; 3],
    normal: [f64; 3],
    impulse: [f64; 3],
    closing_speed: f64,
    source_digest: [u8; 32],
    damage: f64,
}
#[derive(Clone,Copy,serde::Serialize)]
pub struct TreeKnock {
    epoch: u64,
    pub ticket: Ticket,
    pub ordinal: usize,
    pub digest: [u8; 32],
    pub sequence: u64,
    pub speed: f64,
    pub mass: f64,
    pub point: [f64; 3],
    pub give: f64,
    pub flat: bool,
    pub by: Option<sop_core::city_identity::CityActorId>,
}
pub(super) struct Trunks {
    source: Arc<PreparedTrees>,
    capacity:usize,
    large_query_reported:bool,
    selection:[usize;5], // complete required/new/body/work/peak witness from the same query
    templates: [Template; 2],
    slots: [Option<Installed>; STORAGE_CAPACITY],
    // The former per-call cooked scratch survives a bounded preparation hold.
    // No collider is installed until the complete current selection is ready.
    prepared: [Option<PreparedWood>; STORAGE_CAPACITY],
    cooking: Option<CookingWood>,
    contacts: [Option<Contact>; STORAGE_CAPACITY],
    last_wall: Option<Contact>,
    pub(super) wait: Option<&'static str>,
    installed: u64,
    retired: u64,
    solved: u64,
    knocks:[Option<TreeKnock>;STORAGE_CAPACITY],
    snapped:u64,
    last_snap:Option<TreeKnock>,
}
impl Trunks {
    fn prepare(source: &Arc<PreparedTrees>,capacity:usize) -> Result<Box<Self>, Error> {
        if capacity==0||capacity>STORAGE_CAPACITY{return Err(Error::Limit);}
        Ok(Box::new(Self {
            source: source.clone(),
            capacity,
            large_query_reported:false,
            selection:[0;5],
            templates: [Template::prepare(source, 4)?, Template::prepare(source, 5)?],
            slots: std::array::from_fn(|_| None),
            prepared: std::array::from_fn(|_| None),
            cooking: None,
            contacts: [None; STORAGE_CAPACITY],
            last_wall: None,
            wait: None,
            installed: 0,
            retired: 0,
            solved: 0,
            knocks:[None;STORAGE_CAPACITY],
            snapped:0,last_snap:None,
        }))
    }
    pub(super) fn scratch_bytes()->usize {
        std::mem::size_of::<Option<ContactCover>>()
        +std::mem::size_of::<ContactMask>() + 64 // word iterator and current bit
        +std::mem::size_of::<[Option<Candidate>;STORAGE_CAPACITY]>()
        +std::mem::size_of::<[Option<ColliderHandle>;STORAGE_CAPACITY]>()
        +std::mem::size_of::<[Option<Bounds>;BODY_CAPACITY]>() // actual body/index/cursor overlap proved above
    }
    pub(super) fn records_bytes() -> usize {
        std::mem::size_of::<Self>()
    }
    pub(super) fn pending_knocks(&self)->bool {self.knocks.iter().any(Option::is_some)}
    pub(super) fn count(&self) -> usize {
        self.slots.iter().flatten().count()
    }
    pub(super) fn bytes(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .filter(|s|s.collider.is_some()).map(|s|s.shape_bytes)
            .sum::<usize>()+self.pending_bytes()
    }
    fn pending_bytes(&self)->usize{self.prepared.iter().flatten().map(|p|p.shape_bytes).sum::<usize>()
        +self.cooking.as_ref().map_or(0,|p|wood_shape_bytes(p.candidate.kind))}
    fn candidate_shape_bytes(&self,c:&Candidate,chunks:&[Chunk])->usize{
        self.slots.iter().flatten().find(|s|s.matches(c,chunks)).map(|s|if s.collider.is_some(){s.shape_bytes}else{0})
            .or_else(||self.prepared.iter().flatten().find(|p|p.matches(c,chunks)).map(|p|p.shape_bytes))
            .unwrap_or_else(||wood_shape_bytes(c.kind))
    }
    pub(super) fn retire_prepared(&mut self,ticket:Ticket){
        for p in &mut self.prepared{if p.as_ref().is_some_and(|p|p.candidate.ticket==ticket){*p=None;}}
        if self.cooking.as_ref().is_some_and(|p|p.candidate.ticket==ticket){self.cooking=None;}
    }
    fn reconcile_prepared(&mut self,selected:&[Option<Candidate>],chunks:&[Chunk]){
        for p in &mut self.prepared {
            if p.as_ref().is_some_and(|p|!selected.iter().flatten().any(|c|p.matches(c,chunks))){*p=None;}
        }
        if self.cooking.as_ref().is_some_and(|p|!selected.iter().flatten().any(|c|p.matches(c,chunks))){self.cooking=None;}
    }
    // Caller has prepaid the COMPLETE old + candidate overlap. Prepared shapes
    // are part of bytes(), so that same payer survives holds and cancellation.
    fn prepare_cooks(&mut self,source:&PreparedTrees,chunks:&[Chunk],selected:&[Option<Candidate>],work:&mut usize)->Result<Option<(TileId,usize)>,Error>{
        // Finish a still-current partial recipe first even if another current
        // tree was inserted earlier in the new complete selection.
        let current=self.cooking.as_ref().and_then(|p|selected.iter().flatten().find(|c|p.matches(c,chunks))).copied();
        for c in current.iter().chain(selected.iter().flatten()){
            if self.slots.iter().flatten().any(|s|s.matches(c,chunks))
                ||self.prepared.iter().flatten().any(|p|p.matches(c,chunks)){continue;}
            let standing=chunks[c.chunk].world.standing.as_ref().ok_or(Error::Invalid)?;
            let collider=if c.kind>=2{
                if *work>=65536{return Ok(Some((c.ticket.tile,c.ordinal)));}
                *work+=1;root_proxy::cook(standing,c.ordinal)?
            }else{
                let template=&self.templates[c.kind];
                if self.cooking.is_none(){
                    if *work>=65536{return Ok(Some((c.ticket.tile,c.ordinal)));}
                    self.cooking=Some(CookingWood::start(c,&chunks[c.chunk].world,template)?);
                }
                let pending=self.cooking.as_mut().ok_or(Error::Backend)?;
                if !pending.matches(c,chunks){return Err(Error::ForeignSource);}
                let Some(collider)=pending.advance(source,template,*standing.instances.outlines.get(c.ordinal).ok_or(Error::Invalid)?,work)?else{return Ok(Some((c.ticket.tile,c.ordinal)));};
                self.cooking=None;collider
            };
            let output=self.prepared.iter_mut().find(|p|p.is_none()).ok_or(Error::Limit)?;
            let shape_bytes=retained_wood_bytes(&collider,c.kind)?;
            *output=Some(PreparedWood{candidate:*c,world:Arc::downgrade(&chunks[c.chunk].world),collider,shape_bytes});
        }
        Ok(None)
    }
    pub(super) fn handles(&self) -> [Option<ColliderHandle>; STORAGE_CAPACITY] {
        std::array::from_fn(|i| self.slots[i].as_ref().and_then(|s| s.collider))
    }
    pub(super) fn begin(&mut self) {
        self.contacts = [None; STORAGE_CAPACITY];
    }
    pub(super) fn finish(
        &mut self,
        wall: Option<sop_core::driving::motion::Impact>,
        driven: bool,
        damage: f64,
    ) {
        // Exactly the candidate returned through existing CoreImpacts, retained
        // for inspection across renderer-only captures. Audio cooldown/output
        // remains the genuine Main audio consumer, not this receipt.
        if driven
            && let Some(wall) = wall
            && let Some(contact) = self.contacts.iter().flatten().find(|c| {
                c.closing_speed == wall.speed && c.point[0] == wall.x && -c.point[2] == wall.y
            })
        {
            let mut contact = *contact;
            contact.damage = damage;
            if self
                .last_wall
                .is_none_or(|old| contact.closing_speed > old.closing_speed)
            {
                self.last_wall = Some(contact);
            }
        }
    }
    #[allow(clippy::too_many_arguments,reason="Actual one-Scene contact identity, presolve velocity and Source fixing witness")]
    pub(super) fn contact(
        &mut self,
        stamp: (u64, u64),
        handle: ColliderHandle,
        point: [f64; 3],
        normal: [f64; 3],
        impulse: [f64; 3],
        speed: f64,
        direction: f64,
        by: Option<sop_core::city_identity::CityActorId>,
    ) -> Option<(f64, bool)> {
        if let Some(i) = self
            .slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.collider == Some(handle)))
        {
            let s = self.slots[i].as_mut().unwrap();
            let mut give = None;
            if let Some(standing) = &s.world.standing
                && let Some(rule) = standing.breakable(s.ordinal)
                && speed > rule.tough
                && !standing.down(s.ordinal)
            {
                // The selected genuine solver point/closing speed is the sole
                // contact witness. No second car shove or legacy bump runs.
                if standing.snap(s.ordinal, direction) {
                    s.fall = Fall::Snapped;
                    self.knocks[i] = Some(TreeKnock {
                        epoch: stamp.0,
                        ticket: s.ticket,
                        ordinal: s.ordinal,
                        digest: s.digest,
                        sequence: stamp.1,
                        speed: speed * if rule.flat {0.5}else{0.8},
                        mass: if rule.flat {60.}else{300.},
                        point: [
                            f64::from(s.matrix[12]),
                            standing
                                .ground(s.ordinal)
                                .expect("admitted Source tree pivot"),
                            f64::from(s.matrix[14]),
                        ],
                        give: rule.give,
                        flat: rule.flat,
                        by,
                    });
                    self.snapped += 1;
                    self.last_snap = self.knocks[i];
                    give = Some((rule.give, true));
                }
            }
            if self.contacts[i].is_none_or(|c| speed > c.closing_speed) {
                self.solved += u64::from(self.contacts[i].is_none());
                self.contacts[i] = Some(Contact {
                    epoch: stamp.0,
                    ticket: s.ticket,
                    ordinal: s.ordinal,
                    sequence: stamp.1,
                    point,
                    normal,
                    impulse,
                    closing_speed: speed,
                    source_digest: s.digest,
                    damage: 0.,
                });
            }
            return give.or_else(|| {
                self.knocks[i]
                    .filter(|k| k.sequence == stamp.1)
                    .map(|k| (if k.by == by { k.give } else { 0. }, false))
            });
        }
        None
    }
    pub(super) fn check_replace(&self, ticket: Ticket, world: &World) -> Result<(), Error> {
        // A ticket has one standing bank. Compare the complete recipe once,
        // then validate each retained ordinal and its precise world owner.
        let mut rows = self.slots.iter().flatten().filter(|s| s.ticket == ticket);
        if let Some(first) = rows.next()
            && (!first.check(world)
                || first.world.standing.as_ref().zip(world.standing.as_ref())
                    .is_none_or(|(a,b)| !b.runtime_compatible(a))
                || rows.any(|s| !Arc::ptr_eq(&s.world, &first.world) || !s.check(world)))
        {
            return Err(Error::ForeignSource);
        }
        Ok(())
    }
    pub(super) fn replace(
        &mut self,
        old: Ticket,
        new: Ticket,
        world: &Arc<World>,
        backend: &mut Backend,
    ) {
        if let Some(first) = self.slots.iter().flatten().find(|s| s.ticket == old)
            && let (Some(prior), Some(next)) = (&first.world.standing, &world.standing)
        {
            next.inherit_runtime(prior).expect("preflighted same Source tree replacement");
        }
        for s in self.slots.iter_mut().flatten().filter(|s| s.ticket == old) {
            let matrix = world
                .standing
                .as_ref()
                .and_then(|trees| trees.rest_matrix(s.ordinal))
                .expect("preflighted same Source tree ordinal");
            let rise = if s.kind>=2 {world.standing.as_ref().and_then(|t|t.ground(s.ordinal)).expect("preflighted Source ground")-s.world.standing.as_ref().and_then(|t|t.ground(s.ordinal)).expect("retained Source ground")}else{f64::from(matrix[13]) - f64::from(s.matrix[13])};
            if rise != 0.
                && let Some(handle) = s.collider
            {
                // Only Source ground elevation changed. The immutable wood
                // shape is identical; translate the same authority atomically.
                backend.shift_tree(handle, rise);
            }
            if s.kind>=2 && let Some(handle)=s.collider {backend.world.colliders[handle].user_data=root_proxy::tag(world.standing.as_ref().and_then(|t|t.ground(s.ordinal)).expect("preflighted Source ground"));}
            s.matrix = matrix;
            s.ticket = new;
            s.world = world.clone();
        }
        self.contacts = [None; STORAGE_CAPACITY];
        self.last_wall = None;
    }
    pub(super) fn pins(&self, map: &MapIndex) -> impl Iterator<Item = pins::Footprint> + '_ {
        let tile = map.tile;
        let origin = map.origin;
        let size = map.size;
        self.slots.iter().flatten().map(move |s| {
            let i = f64::from(s.ticket.tile.0) * tile;
            let j = f64::from(s.ticket.tile.1) * tile;
            let x = (i + (size[0] - i).min(tile) / 2.) - origin[0];
            let y = (j + (size[1] - j).min(tile) / 2.) - origin[1];
            pins::Footprint {
                bounds: [x, y, x, y],
            }
        })
    }
    pub(super) fn status(&self, now: Option<f64>) -> serde_json::Value {
        serde_json::json!({"profile":"canonical_broadleaf_wood_source_snap","capacity":self.capacity,"storage_capacity":STORAGE_CAPACITY,"selection_required_new_bodies_work_peak":self.selection,"shape_bytes":self.bytes(),"shape_bytes_per_tree_max":SHAPE_BYTES,"records_bytes":Self::records_bytes(),
            "shared_model_bytes":self.source.retained_bytes(),"shared_model_counted_by":"App.standing_source","wait":self.wait,"pending_cooks":self.prepared.iter().flatten().count()+usize::from(self.cooking.is_some()),
            "installed":self.installed,"retired":self.retired,"solved":self.solved,"contacts":&self.contacts[..self.capacity],"last_wall":self.last_wall,
            "receipt":"selected_solver_point_normal_impulse; existing max Wall notification",
            "active":self.slots.iter().flatten().map(|s|serde_json::json!({"ticket":s.ticket,"ordinal":s.ordinal,"root":[s.matrix[12],s.matrix[13],-s.matrix[14]],"yearly":s.year,"shape_bytes":if s.collider.is_some(){s.shape_bytes}else{0},"fall_s":s.fall.seconds(now),"source_kind":s.world.standing.as_ref().and_then(|t|t.source_kind(s.ordinal)),"horizontal_source_proxy":s.kind>=2})).collect::<Vec<_>>(),
            "source_root_contact":true,"wind_deformation":false,"upper_wood":true,"falling":self.slots.iter().flatten().any(|s|s.fall.active()),"destruction":true,"knocks":&self.knocks[..self.capacity],"snapped":self.snapped,"last_snap":self.last_snap})
    }
}
impl Scene {
    pub fn take_tree_knocks(&mut self, epoch: u64) -> Result<[Option<TreeKnock>; STORAGE_CAPACITY], Error> {
        self.check_epoch(epoch)?;
        Ok(self.trunks.as_mut().map_or([None; STORAGE_CAPACITY], |t| {
            std::mem::replace(&mut t.knocks, [None; STORAGE_CAPACITY])
        }))
    }
    pub fn sample_tree_frame(&mut self, epoch: u64, seconds: f64) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if !seconds.is_finite() || seconds < self.tree_frame_seconds.unwrap_or(0.) {
            return Err(Error::Invalid);
        }
        self.tree_frame_seconds = Some(seconds);
        Ok(())
    }
    pub(super) fn advance_tree_falls(&mut self) -> Result<(), Error> {
        let Some(t) = &mut self.trunks else {
            return Ok(());
        };
        for s in t.slots.iter_mut().flatten() {
            let Some(angle) = s.fall.advance(self.tree_frame_seconds) else {
                continue;
            };
            if let Some(handle) = s.collider.take() {
                // Rapier's removal pass wakes the islands touching this
                // collider before the next solve, including lost support.
                self.backend.remove_static(handle);
            }
            let source = s.world.standing.as_ref().ok_or(Error::ForeignSource)?;
            if !source.set_fall_angle(s.ordinal, angle) {
                return Err(Error::ForeignSource);
            }
        }
        Ok(())
    }
    pub fn r2_trunks_active(&self) -> bool {
        self.trunks.as_ref().is_some_and(|t| t.count() > 0)
    }
    pub fn r2_trunk_status(&self) -> serde_json::Value {
        self.trunks
            .as_ref()
            .map_or(serde_json::Value::Null, |t| t.status(self.tree_frame_seconds))
    }
    /// Cold actual-model admission before the one Game/Scene tick. Nothing here
    /// steps, ages, creates actors, moves source instances or changes the grid.
    pub fn prepare_r2_trunks(
        &mut self,
        epoch: u64,
        source: Option<&Arc<PreparedTrees>>,
        car: &sop_core::driving::Car,
        matrix: [[f64; 4]; 4],
        input: &actors::Inputs,
    ) -> Result<Option<(TileId, usize)>, Error> {
        self.prepare_r2_trunks_pair(epoch, source, car, matrix, input, None)
    }
    pub fn prepare_r2_trunks_pair(&mut self,epoch:u64,source:Option<&Arc<PreparedTrees>>,
        car:&sop_core::driving::Car,matrix:[[f64;4];4],input:&actors::Inputs,
        owned:Option<(&sop_core::driving::Car,[[f64;4];4])>,
    )->Result<Option<(TileId,usize)>,Error>{
        self.prepare_r2_trunks_ridden(epoch,source,car,matrix,input,owned,&Vec::new())
    }
    #[allow(clippy::too_many_arguments,reason="Explicit same-Scene source owners, immutable preflight and borrowed full-ID roster")]
    pub fn prepare_r2_trunks_ridden(&mut self,epoch:u64,source:Option<&Arc<PreparedTrees>>,
        car:&sop_core::driving::Car,matrix:[[f64;4];4],input:&actors::Inputs,
        owned:Option<(&sop_core::driving::Car,[[f64;4];4])>,ridden:&super::ridden::PreparedInputs<'_>,
    )->Result<Option<(TileId,usize)>,Error>{
        self.prepare_r2_trunks_original(epoch,source,Some((car,matrix)),input,owned,ridden)
    }
    pub fn prepare_r2_trunks_original(&mut self,epoch:u64,source:Option<&Arc<PreparedTrees>>,original:Option<(&sop_core::driving::Car,[[f64;4];4])>,input:&actors::Inputs,owned:Option<(&sop_core::driving::Car,[[f64;4];4])>,ridden:&super::ridden::PreparedInputs<'_>)->Result<Option<(TileId,usize)>,Error>{self.prepare_r2_trunks_original_funded(epoch,source,original,input,owned,ridden,None)}
    #[allow(clippy::too_many_arguments,reason="Actual borrowed Source bodies and existing Cache/Scene shape payer remain distinct")]
    pub fn prepare_r2_trunks_original_funded(&mut self,epoch:u64,source:Option<&Arc<PreparedTrees>>,original:Option<(&sop_core::driving::Car,[[f64;4];4])>,input:&actors::Inputs,owned:Option<(&sop_core::driving::Car,[[f64;4];4])>,ridden:&super::ridden::PreparedInputs<'_>,funding:super::ShapeFunding<'_>)->Result<Option<(TileId,usize)>,Error>{
        let mut refusal=Refusal{stage:"epoch/source",tile:None,ordinal:None,bodies:0,max_sweep:0.};
        let mut work=0;
        let result=(||{
        self.check_epoch(epoch)?;
        if let Some((_,matrix))=original{RigidPose::from_matrix(matrix)?;}
        if self.r2.as_ref().is_some_and(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        let Some(source) = source else {
            refusal.stage="legacy standing";
            if let Some((car,matrix))=original&&let Some(hit)=self.r2_standing_contact(car,matrix,input)?{return Ok(Some(hit));}
            if let Some((c,m))=owned&&let Some(hit)=self.r2_standing_contact(c,m,input)?{return Ok(Some(hit));}
            for p in ridden.iter().flatten(){if let Some(hit)=self.r2_standing_contact(&p.vehicle.car,p.matrix,input)?{return Ok(Some(hit));}}
            return Ok(None);
        };
        if self
            .trunks
            .as_ref()
            .is_some_and(|t| !Arc::ptr_eq(&t.source, source))
        {
            return Err(Error::ForeignSource);
        }
        refusal.stage="retained records";
        if self
            .status()
            .owned_bytes
            .checked_add(if self.trunks.is_none() {
                Trunks::records_bytes()
            } else {
                0
            })
            .and_then(|n|n.checked_add(if self.r2.is_some(){0}else{Trunks::scratch_bytes()}))
            .is_none_or(|n| n > self.record_limit())
        {
            return Err(Error::Limit);
        }
        refusal.stage="cold templates";
        let mut cold = if self.trunks.is_none() {
            Some(Trunks::prepare(source,if self.memory_profile==super::SceneMemoryProfile::NativeFullCityCache49{STORAGE_CAPACITY}else{CAPACITY})?)
        } else {
            None
        };
        let bank = self.trunks.as_ref().or(cold.as_ref()).unwrap();
        let peer=input.iter().map(|p|DVec3::from_array(p.velocity).length()).fold(0.,f64::max);
        let primary_speed=original.map_or_else(||owned.map_or(0.,|(c,_)|c.speed()).max(ridden.iter().flatten().map(|p|p.vehicle.car.speed()).fold(0.,f64::max)),|(c,_)|c.speed());
        let mut bodies=BodyScratch::new();
        if let Some((car,matrix))=original{
            refusal.stage="Original sweep";
            let d=car.dimensions();let m=DMat4::from_cols_array_2d(&matrix);
            let spin=car.external_motion.map_or(car.w.abs(),|v|DVec3::from_array(v.angular_velocity).length());
            let accel=car.four_wheel().ok_or(Error::Invalid)?.physical_spec.accel.abs();
            let margin=car_sweep(car,m,spin,peer,accel);
            refusal.sweep(margin);
            if !margin.is_finite()||margin>5.{tracing::error!(target:"sop_physics::standing",margin,peer,spin,speed=car.speed(),"standing Original sweep exceeds supported bound");return Err(Error::Limit);}
            bodies.push(Bounds::points([-d.length/2.,d.length/2.].into_iter().flat_map(|x|[0.,d.height].into_iter().flat_map(move|y|[-d.width/2.,d.width/2.].into_iter().map(move|z|m.transform_point3(DVec3::new(x,y,z)))))).expand(margin))?;
        }
        if let Some((c,matrix))=owned{
            refusal.bodies=bodies.len;refusal.stage="owned sweep";
            let d=c.dimensions();let m=DMat4::from_cols_array_2d(&matrix);
            let spin=c.external_motion.map_or(c.w.abs(),|v|DVec3::from_array(v.angular_velocity).length());
            let accel=match c.kind(){sop_core::driving::VehicleKind::FourWheel(_)=>c.four_wheel().ok_or(Error::Invalid)?.physical_spec.accel,sop_core::driving::VehicleKind::TwoWheel(k)=>sop_core::two_wheel::profile(k).spec().accel}.abs();
            let extra=car_sweep(c,m,spin,peer,accel);
            refusal.sweep(extra);
            if !extra.is_finite()||extra>5.{tracing::error!(target:"sop_physics::standing",extra,peer,spin,speed=c.speed(),"standing owned sweep exceeds supported bound");return Err(Error::Limit);}
            bodies.push(Bounds::points([-d.length/2.,d.length/2.].into_iter().flat_map(|x|{
                [0.,d.height].into_iter().flat_map(move|y|[-d.width/2.,d.width/2.].into_iter().map(move|z|m.transform_point3(DVec3::new(x,y,z))))
            })).expand(extra))?;
        }
        for p in ridden.iter().flatten(){
            refusal.bodies=bodies.len;refusal.stage="ridden sweep";
            let c=&p.vehicle.car;let d=c.dimensions();let m=DMat4::from_cols_array_2d(&p.matrix);
            RigidPose::from_matrix(p.matrix)?;
            let spin=c.external_motion.map_or(c.w.abs(),|v|DVec3::from_array(v.angular_velocity).length());
            if !super::ridden::admitted(c){return Err(Error::ForeignSource);}
            let accel=match c.kind(){sop_core::driving::VehicleKind::FourWheel(_)=>c.four_wheel().ok_or(Error::Invalid)?.physical_spec.accel,sop_core::driving::VehicleKind::TwoWheel(k)=>sop_core::two_wheel::profile(k).spec().accel}.abs();
            let extra=car_sweep(c,m,spin,peer,accel);
            refusal.sweep(extra);
            if !extra.is_finite()||extra>5.{tracing::error!(target:"sop_physics::standing",extra,peer,spin,speed=c.speed(),id=?p.vehicle.id(),"standing peer sweep exceeds supported bound");return Err(Error::Limit);}
            bodies.push(Bounds::points([-d.length/2.,d.length/2.].into_iter().flat_map(|x|{
                [0.,d.height].into_iter().flat_map(move|y|[-d.width/2.,d.width/2.].into_iter().map(move|z|m.transform_point3(DVec3::new(x,y,z))))
            })).expand(extra))?;
        }
        let cars = bodies.len;
        let props = self.props.iter().filter(|p| p.detached && !self.post_suspended(p));
        let swept = |p: &Prop, speed: f64| -> Result<_, Error> {
            let c = &self.backend.world.colliders[p.body.collider];
            let at = *self.backend.world.bodies[p.body.body].position()
                * *c.position_wrt_parent().ok_or(Error::Backend)?;
            let aabb = c.shape().compute_aabb(&at);
            let velocity = DVec3::from_array(self.backend.velocity(p.body)).length();
            let omega = DVec3::from_array(self.backend.angular_velocity(p.body)).length();
            let (extra, own) = prop_sweep::margins(velocity, omega, speed, || {
                let half = c.shape().as_cuboid()?.half_extents;
                let centre = self.backend.world.bodies[p.body.body].center_of_mass();
                Some((at.translation - centre).length() + half.length())
            });
            let area = Bounds {
                min: DVec3::from_array(aabb.mins.to_array()),
                max: DVec3::from_array(aabb.maxs.to_array()),
            };
            Ok((area.expand(extra), extra, own, velocity, omega))
        };
        // A speed alone cannot distinguish a hard impact from a body
        // falling out of the road scene. Preserve the offending pose and
        // velocity even when the failed step closes the control port.
        let refused_prop = |p: &Prop, extra: f64, velocity: f64, omega: f64, speed: f64| {
            let kind = match p.source {
                PropSource::Sign(..) => "sign",
                PropSource::Bin(..) => "bin",
                PropSource::Board(..) => "board",
                PropSource::Bench(..) => "bench",
                PropSource::Pole(..) => "pole",
                PropSource::Lamp(..) => "lamp",
            };
            tracing::error!(target:"sop_physics::standing", extra, velocity, omega,
                primary_speed, speed, kind, tile=?p.home, row=?p.row, step=self.steps,
                body=?p.body.body.into_raw_parts(), centre=?self.backend.pose(p.body).0,
                linear=?self.backend.velocity(p.body), angular=?self.backend.angular_velocity(p.body),
                "standing prop sweep exceeds supported bound");
        };
        let mut refine = false;
        for p in props.clone() {
            refusal.bodies=bodies.len;refusal.stage="detached prop sweep";
            let (area, extra, own, velocity, omega) = swept(p, primary_speed)?;
            refusal.sweep(extra);
            if !extra.is_finite()
                || extra > 5. && (original.is_some() || own > 5.)
            {
                refused_prop(p, extra, velocity, omega, primary_speed);
                return Err(Error::Limit);
            }
            refine |= extra > 5.;
            bodies.push(area)?;
        }
        if refine {
            // With no Original, primary_speed is the fastest of every
            // local car. Prove separation before discarding a remote
            // contribution. Never clip a sweep or change vehicle state.
            let speeds = owned.iter().map(|(c, _)| c.speed())
                .chain(ridden.iter().flatten().map(|p| p.vehicle.car.speed()));
            let speed = bodies.prop_contact_speed(cars, speeds, &mut work)?;
            for (i, p) in props.enumerate() {
                let (area, extra, _, velocity, omega) = swept(p, speed)?;
                if !extra.is_finite() || extra > 5. {
                    refused_prop(p, extra, velocity, omega, speed);
                    return Err(Error::Limit);
                }
                bodies.bodies[cars + i] = area;
            }
        }
        let mut selected: [Option<Candidate>; STORAGE_CAPACITY] = [None; STORAGE_CAPACITY];
        // The entire retained node arrays are paid by records_bytes above;
        // also meter their one-time source reads/merges before this frame's
        // ordinary query work. An existing bank never repeats construction.
        let mut count=0;work+=cold.as_ref().map_or(0, |t|t.templates.iter().map(|t|t.construction_work).sum::<usize>());
        refusal.bodies=bodies.len;refusal.stage="body index";
        let body_index_prefix=work;
        let body_query=body_query(&mut bodies,&mut work).inspect_err(|error|{
            tracing::error!(target:"sop_physics::standing",?error,work,"standing body index refused");
        })?;
        let refused_query = QueryRefusal {
            bodies: body_query.bodies, chunks: &self.chunks, index_work: work,
            prefix_work: body_index_prefix, sort_work: body_query.sort_work,
            rank_work: body_query.rank_work, grid_work: body_query.grid_work,
            epoch: self.epoch, step: self.steps,
        };
        let mut cover = if bank.templates.iter().all(|t| t.wood_extent.iter().all(|&e| e <= 1.))
            && body_query.bodies.iter().all(|b| b.min.abs().max(b.max.abs()).max_element() < 1e7)
        {
            Some(ContactCover::new(&mut work)?)
        } else { None };
        for s in bank.slots.iter().flatten().filter(|s|s.fall.active()) {
            let ci=self.chunks.iter().position(|c|c.ticket==s.ticket&&Arc::ptr_eq(&c.world,&s.world)).ok_or(Error::ForeignSource)?;
            selected[count]=Some(Candidate{chunk:ci,ticket:s.ticket,ordinal:s.ordinal,matrix:s.matrix,year:s.year,kind:s.kind});count+=1;
        }
        let mut hold = None;
        refusal.stage="Source query";
        let mut mask = [0; sop_world::standing_trees::MAX_TREES.div_ceil(64)];
        work += mask.len();
        'chunks: for (ci, chunk) in self.chunks.iter().enumerate() {
            if chunk.world.standing_request == sop_world::standing_trees::Request::Unrequested {
                continue;
            }
            let standing = chunk
                .world
                .standing
                .as_ref()
                .ok_or(Error::Support(chunk.ticket.tile))?;
            let trees = &standing.instances;
            refusal.tile=Some(chunk.ticket.tile);
            refusal.ordinal=None;
            let region = cover.as_mut()
                .map(|cover| cover.for_region(&body_query, standing.post_bounds.region(), &mut work))
                .transpose().inspect_err(|error| {
                    tracing::error!(target:"sop_physics::standing", ?error, work, tile=?chunk.ticket.tile,
                        query=?refused_query, "standing contact region refused");
                })?;
            let candidates = standing.contact_candidates(region, &mut mask, &mut work, 65536)
                .ok_or_else(|| {
                    tracing::error!(target:"sop_physics::standing",work,tile=?chunk.ticket.tile,
                        query=?refused_query,
                        "standing contact index refused");
                    Error::Limit
                })?;
            for i in candidates {
                refusal.ordinal=Some(i);
                if standing.down(i){continue;}
                let matrix = trees.matrices[i];
                let root_policy=if i>=trees.count()-trees.shrubs-trees.conifers {standing.ground(i).map(|ground|RootPolicy{ground,reach:standing.breakable(i).map(|r|r.reach)})}else{None};
                let need=required_tree(source,&bank.templates,trees,i,&body_query,&mut work,root_policy).inspect_err(|error|{
                    tracing::error!(target:"sop_physics::standing",?error,work,tile=?chunk.ticket.tile,row=i,body_count=body_query.bodies.len(),
                        query=?refused_query,
                        "standing Source query refused");
                })?;
                let kind=match need{TreeNeed::Unused=>continue,TreeNeed::Unsupported=>{hold=Some(((chunk.ticket.tile,i),"unsupported_source_tree_kind"));break 'chunks;},TreeNeed::Required(kind)=>kind};
                let year=*trees.yearly.get(i).ok_or(Error::Invalid)?;
                if count == bank.capacity {
                    hold = Some(((chunk.ticket.tile, i), "required_trunk_capacity"));
                    break 'chunks;
                }
                selected[count] = Some(Candidate {
                    chunk: ci,
                    ticket: chunk.ticket,
                    ordinal: i,
                    matrix,
                    year,
                    kind,
                });
                count += 1;
            }
        }
        if let Some((key, why)) = hold {
            if self.trunks.is_none() {
                self.trunks = cold.take();
            }
            self.trunks.as_mut().unwrap().wait = Some(why);
            self.trunks.as_mut().unwrap().prepared.iter_mut().for_each(|p|*p=None);
            self.trunks.as_mut().unwrap().cooking=None;
            return Ok(Some(key));
        }
        // A current complete Source query is required on EVERY retry. Reuse
        // geometry only for its same ticket, World, row and exact rest recipe;
        // chunk positions may have changed after unrelated retirement.
        let bank = self.trunks.as_mut().or(cold.as_mut()).unwrap();
        bank.reconcile_prepared(&selected,&self.chunks);
        refusal.stage="candidate invoice";
        let needed = selected.iter().flatten().count();
        let primitive = if self.r2.is_some() {
            0
        } else {
            r2::SHAPE_CAPACITY_BYTES
        };
        let prepared_bytes=bank.pending_bytes();
        let current = self.status().shape_reservation_bytes;
        let bank=self.trunks.as_ref().or(cold.as_ref()).unwrap();
        let old_bytes = bank.bytes();
        let candidate_bytes = selected
            .iter()
            .flatten()
            .filter(|c|!self.chunks[c.chunk].world.standing.as_ref().unwrap().down(c.ordinal))
            .map(|c|bank.candidate_shape_bytes(c,&self.chunks))
            .sum::<usize>();
        let new_bytes = selected
            .iter()
            .flatten()
            .filter(|c| {
                !bank
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.matches(c, &self.chunks))
            })
            .map(|c|bank.candidate_shape_bytes(c,&self.chunks))
            .sum::<usize>();
        let cold_work = selected
            .iter()
            .flatten()
            .filter(|c| {
                !bank
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.matches(c, &self.chunks))
                    &&!bank.prepared.iter().flatten().any(|p|p.matches(c,&self.chunks))
            })
            .map(|c|cook_work(source,&bank.templates,c))
            .sum::<usize>();
        let shape = current
            .checked_sub(old_bytes)
            .and_then(|b| b.checked_add(primitive))
            .and_then(|b| b.checked_add(candidate_bytes))
            .ok_or(Error::Limit)?;
        let colliders = self.chunks.iter().map(|c| c.colliders.len()).sum::<usize>() + needed + self.doorsteps.as_ref().map_or(0,|s|s.count())+self.benches.as_ref().map_or(0,|b|b.count())+self.market_count();
        let peak = current
            .checked_add(primitive)
            .and_then(|b| b.checked_add(new_bytes))
            .and_then(|b| b.checked_sub(prepared_bytes))
            .ok_or(Error::Limit)?;
        let report_large=needed>CAPACITY&&!bank.large_query_reported;
        if report_large && std::env::var_os("SOP_SOURCE_GROUND_WORK").is_some() {tracing::debug!(target:"sop_physics::standing",needed,work,body_count=refusal.bodies,
            query=?refused_query,
            "standing complete Native selection exceeds historical16; exact body witness");}
        let new_count=selected.iter().flatten().filter(|c|!bank.slots.iter().flatten().any(|s|s.matches(c,&self.chunks))).count();
        if self.trunks.is_none(){self.trunks=cold.take();}
        let live_bank=self.trunks.as_mut().unwrap();
        live_bank.large_query_reported|=report_large;
        live_bank.selection=[needed,new_count,refusal.bodies,work.saturating_add(cold_work),peak];
        let shape_credit=if colliders<=self.limits.colliders{if let Some((cache,scope))=funding{match self.pending_shape_credit(cache,scope,shape.max(peak)){Ok(p)=>p,Err(Error::Limit|Error::Funding)=>None,Err(e)=>return Err(e)}}else{None}}else{None};
        let shape_limit=self.limits.shape_bytes+shape_credit.as_ref().map_or(0,|p|p.bytes());
        if shape > shape_limit
            || peak > shape_limit
            || colliders > self.limits.colliders
        {
            if self.trunks.is_none() {
                self.trunks = cold.take();
            }
            let wait="scene_trunk_shape_capacity";
            let first=selected.iter().flatten().next().map(|c|(c.ticket.tile,c.ordinal));
            let bank=self.trunks.as_mut().unwrap();
            if bank.wait!=Some(wait){tracing::error!(target:"sop_physics::standing",wait,work,cold_work,body_count=refusal.bodies,needed,?first,current,old_bytes,candidate_bytes,new_bytes,peak,"standing complete query/cook admission held");}
            bank.wait=Some(wait);return Ok(first);
        }
        if self.trunks.is_none() {
            self.trunks = cold.take();
        }
        self.retain_shape_credit(shape_credit);
        let bank = self.trunks.as_mut().unwrap();
        bank.wait = None;
        refusal.stage="canonical cook";
        // Cook the COMPLETE replacement before mutating any installed body.
        // No callback/tick can interleave with this bounded cold transaction.
        let held=bank.prepare_cooks(source,&self.chunks,&selected,&mut work)?;
        bank.selection[3]=work;
        if held.is_some(){bank.wait=Some("canonical_wood_cook_work_capacity");return Ok(held);}
        refusal.stage="publication";
        // Independent cold retirement only for shapes proven clear of every
        // current/swept Hatch and detached/sleeping prop above. Their old source
        // pins remain charged until the normal pin transaction below.
        for slot in &mut bank.slots {
            if slot.as_ref().is_some_and(|s| {
                !selected
                    .iter()
                    .flatten()
                    .any(|c| s.matches(c, &self.chunks))
            }) {
                if let Some(handle)=slot.take().unwrap().collider{self.backend.remove_static(handle);}
                bank.retired += 1;
            }
        }
        for c in selected.iter().flatten().copied() {
            if bank.slots.iter().flatten().any(|s|s.matches(&c,&self.chunks)){continue;}
            let at=bank.prepared.iter().position(|p|p.as_ref().is_some_and(|p|p.matches(&c,&self.chunks))).ok_or(Error::Backend)?;
            let prepared=bank.prepared[at].take().ok_or(Error::Backend)?;
            let shape_bytes=prepared.shape_bytes;let collider=prepared.collider;
            let handle = self.backend.insert_static(collider);
            self.backend.publish_tree(handle);
            let slot = bank
                .slots
                .iter_mut()
                .find(|s| s.is_none())
                .ok_or(Error::Backend)?;
            *slot = Some(Installed {
                ticket: c.ticket,
                world: self.chunks[c.chunk].world.clone(),
                ordinal: c.ordinal,
                matrix: c.matrix,
                year: c.year,
                digest: self.chunks[c.chunk].digest,
                kind: c.kind,
                collider: Some(handle),
                shape_bytes,
                fall: Fall::Standing,
            });
            bank.installed += 1;
        }
        Ok(None)
        })();
        self.trim_shape_credit();
        if let Err(error)=&result{tracing::error!(target:"sop_physics::standing",?error,stage=refusal.stage,work,tile=?refusal.tile,ordinal=?refusal.ordinal,body_count=refusal.bodies,max_sweep=refusal.max_sweep,"standing complete preflight refused");}
        result
    }
}

#[test]
fn transit_solves_share_one_tree_frame_and_a_late_frame_settles() {
    let mut fall = Fall::Snapped;
    let flat = std::f64::consts::FRAC_PI_2 - 0.06;
    assert_eq!(fall.advance(Some(0.)), Some(0.));
    for _ in 0..16 {
        assert_eq!(fall.advance(Some(0.55)), Some(flat * 0.25));
    }
    assert!(fall.active());
    assert_eq!(fall.advance(Some(4.)), Some(flat));
    assert!(!fall.active());
    assert_eq!(fall.advance(Some(5.)), None);
    let mut ticks = Fall::Snapped;
    assert!(ticks.advance(None).unwrap() > 0.);
    assert_eq!(ticks.seconds(None), Some(DT));
}
