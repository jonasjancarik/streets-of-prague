//! Complete indexed source cut, composing worker kernels under one budget.
//! This numeric preparation receipt does not authorize native tile publication.
use super::{Budget, Error, Geometry, IndexLimits, Limits, Prepared, StepIndex, StepSegment};
use crate::{
    bounded::Polygon,
    terrain_cut::{
        arrangement::{self, ClipVertex},
        earcut,
    },
};
use std::{convert::Infallible, mem::size_of};
const EPS: f64 = 1e-7;
type Result<T, E> = std::result::Result<T, Error<E>>;
pub trait CutSource {
    type Error;
    fn label(&mut self, x: f64, y: f64) -> std::result::Result<u8, Self::Error>;
}
pub struct Cut {
    pub prepared: Prepared,
    pub sides: Vec<u8>,
}
#[derive(Clone, Copy)]
struct Vertex {
    p: [f64; 2],
    alpha: f64,
    original: usize,
}
impl ClipVertex for Vertex {
    fn point(self) -> [f64; 2] {
        self.p
    }
    fn between(self, other: Self, t: f64) -> Self {
        Self {
            p: [
                self.p[0] + (other.p[0] - self.p[0]) * t,
                self.p[1] + (other.p[1] - self.p[1]) * t,
            ],
            alpha: self.alpha + (other.alpha - self.alpha) * t,
            original: usize::MAX,
        }
    }
}
impl arrangement::ClipPlane for StepSegment {
    fn distance(&self, p: [f64; 2]) -> f64 {
        (p[0] - self.a[0]) * self.normal[0] + (p[1] - self.a[1]) * self.normal[1]
    }
}
fn widen<E>(e: Error<Infallible>) -> Error<E> {
    match e {
        Error::Invalid => Error::Invalid,
        Error::Limit => Error::Limit,
        Error::Allocation => Error::Allocation,
        Error::Cancelled => Error::Cancelled,
        Error::Refine(v) => match v {},
    }
}
fn push<T: Copy, E>(v: &mut Vec<T>, value: T, limit: usize, b: &mut Budget) -> Result<(), E> {
    b.reserve(v, v.len().checked_add(1).ok_or(Error::Limit)?, limit)?;
    b.take(1)?;
    v.push(value);
    Ok(())
}
fn cross(a: Vertex, q: Vertex, c: Vertex) -> f64 {
    (q.p[0] - a.p[0]) * (c.p[1] - a.p[1]) - (q.p[1] - a.p[1]) * (c.p[0] - a.p[0])
}
fn sign(v: f64) -> f64 {
    if v > 0. {
        1.
    } else if v < 0. {
        -1.
    } else {
        v
    }
}
fn round(v: f64) -> i64 {
    let lo = v.floor();
    (if v < lo + 0.5 { lo } else { lo + 1. }) as i64
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Id {
    original: usize,
    xy: [i64; 2],
    label: u8,
    alpha: u32,
}
impl Id {
    fn new(v: Vertex, label: u8, alpha: bool) -> Self {
        if v.original != usize::MAX {
            return Self {
                original: v.original,
                xy: [0, 0],
                label,
                alpha: 0,
            };
        }
        let a = v.alpha as f32;
        Self {
            original: usize::MAX,
            xy: v.p.map(|x| round(x / EPS)),
            label,
            alpha: if !alpha || a == 0. {
                0
            } else if a.is_nan() {
                0x7fc00000
            } else {
                a.to_bits()
            },
        }
    }
    fn hash(self) -> u64 {
        let mut h = (self.original as u64) ^ ((self.label as u64) << 32) ^ u64::from(self.alpha);
        for word in self.xy {
            h = (h ^ (word as u64).rotate_left(29)).wrapping_mul(0xbf58476d1ce4e5b9);
        }
        (h ^ (h >> 30)).wrapping_mul(0x94d049bb133111eb)
    }
}
#[derive(Clone, Copy)]
struct Entry {
    key: Id,
    vertex: usize,
}
struct Ids {
    table: Vec<Entry>,
    len: usize,
}
impl Ids {
    fn slot<E>(&self, key: Id, b: &mut Budget) -> Result<usize, E> {
        let mut slot = (key.hash() as usize) & (self.table.len() - 1);
        loop {
            b.take(1)?;
            let e = self.table[slot];
            if e.vertex == usize::MAX || e.key == key {
                return Ok(slot);
            }
            slot = (slot + 1) & (self.table.len() - 1);
        }
    }
    fn get<E>(&self, key: Id, b: &mut Budget) -> Result<Option<usize>, E> {
        if self.table.is_empty() {
            return Ok(None);
        }
        let e = self.table[self.slot(key, b)?];
        Ok((e.vertex != usize::MAX).then_some(e.vertex))
    }
    fn insert<E>(&mut self, key: Id, vertex: usize, b: &mut Budget) -> Result<(), E> {
        if self.len * 2 >= self.table.len() {
            let n = self.table.len().max(8).checked_mul(2).ok_or(Error::Limit)?;
            if n > b
                .limits
                .vertices
                .saturating_mul(2)
                .next_power_of_two()
                .max(16)
            {
                return Err(Error::Limit);
            }
            b.add(n * size_of::<Entry>())?;
            let mut table = Vec::new();
            table.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
            b.add((table.capacity() - n) * size_of::<Entry>())?;
            b.take(n)?;
            table.resize(
                n,
                Entry {
                    key,
                    vertex: usize::MAX,
                },
            );
            let old = std::mem::replace(&mut self.table, table);
            b.take(old.len())?;
            for &e in &old {
                if e.vertex != usize::MAX {
                    let at = self.slot(e.key, b)?;
                    self.table[at] = e;
                }
            }
            let charge = old.capacity() * size_of::<Entry>();
            drop(old);
            b.release(charge);
        }
        let at = self.slot(key, b)?;
        self.table[at] = Entry { key, vertex };
        self.len += 1;
        Ok(())
    }
}
struct Output {
    geometry: Geometry,
    sides: Vec<u8>,
    ids: Ids,
}
impl Output {
    fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.geometry.positions.capacity() * 24
            + self.geometry.indices.capacity() * size_of::<usize>()
            + self.geometry.extra.as_ref().map_or(0, |v| v.capacity() * 8)
            + self.sides.capacity()
            + self.ids.table.capacity() * size_of::<Entry>()
    }
    fn vertex<E>(&mut self, v: Vertex, label: u8, b: &mut Budget) -> Result<usize, E> {
        let key = Id::new(v, label, self.geometry.extra.is_some());
        if let Some(id) = self.ids.get(key, b)? {
            return Ok(id);
        }
        let id = self.geometry.positions.len();
        push(
            &mut self.geometry.positions,
            [v.p[0], 0., -v.p[1]],
            b.limits.vertices,
            b,
        )?;
        push(&mut self.sides, label, b.limits.vertices, b)?;
        if let Some(alpha) = &mut self.geometry.extra {
            push(alpha, v.alpha, b.limits.vertices, b)?;
        }
        self.ids.insert(key, id, b)?;
        Ok(id)
    }
    /// Unjoined cells are authenticated pieces of the same original triangle.
    /// Keep their exact corner/scalar words: the ordinary rounded vertex map
    /// can collapse the thin cell that made the outline join ambiguous.
    fn emit_cells<E>(&mut self,cells:&[&[Vertex]],label:u8,winding:f64,b:&mut Budget)->Result<(),E>{
        b.check_cancel()?;
        for cell in cells {
            b.take(1)?;
            if cell.len()<3{return Err(Error::Invalid);}
            for i in 1..cell.len()-1 {
                b.take(1)?;
                let mut tri=[cell[0],cell[i],cell[i+1]];
                let signed=cross(tri[0],tri[1],tri[2]);
                if signed!=0. && sign(signed)!=winding{tri.swap(1,2);}
                for v in tri {
                    let id=self.geometry.positions.len();
                    push(&mut self.geometry.positions,[v.p[0],0.,-v.p[1]],b.limits.vertices,b)?;
                    push(&mut self.sides,label,b.limits.vertices,b)?;
                    if let Some(alpha)=&mut self.geometry.extra{push(alpha,v.alpha,b.limits.vertices,b)?;}
                    push(&mut self.geometry.indices,id,b.limits.indices,b)?;
                }
            }
        }
        b.check_cancel()?;Ok(())
    }
    fn emit<E>(
        &mut self,
        label: u8,
        mut tri: [Vertex; 3],
        flip: Option<f64>,
        b: &mut Budget,
    ) -> Result<(), E> {
        if let Some(winding) = flip {
            let s = cross(tri[0], tri[1], tri[2]);
            if s.abs() <= EPS * EPS {
                return Ok(());
            }
            if sign(s) != winding {
                tri.swap(1, 2);
            }
        }
        for v in tri {
            let id = self.vertex(v, label, b)?;
            push(&mut self.geometry.indices, id, b.limits.indices, b)?;
        }
        Ok(())
    }
}
fn label<P: CutSource>(p: [f64; 2], source: &mut P, b: &mut Budget) -> Result<u8, P::Error> {
    b.take(1)?;
    source.label(p[0], p[1]).map_err(Error::Refine)
}
fn centre<P: CutSource>(ring: &[Vertex], source: &mut P, b: &mut Budget) -> Result<u8, P::Error> {
    b.take(ring.len() * 2)?;
    let (mut x, mut y) = (0., 0.);
    for v in ring {
        x += v.p[0];
        y += v.p[1];
    }
    label([x / ring.len() as f64, y / ring.len() as f64], source, b)
}
fn enters(s: StepSegment, tri: [Vertex; 3]) -> bool {
    let c = [
        (tri[0].p[0] + tri[1].p[0] + tri[2].p[0]) / 3.,
        (tri[0].p[1] + tri[1].p[1] + tri[2].p[1]) / 3.,
    ];
    let (mut lo, mut hi) = (0f64, 1f64);
    for i in 0..3 {
        let (a, q) = (tri[i], tri[(i + 1) % 3]);
        let winding = sign(cross(
            a,
            q,
            Vertex {
                p: c,
                alpha: 0.,
                original: 0,
            },
        ));
        let da = winding
            * cross(
                a,
                q,
                Vertex {
                    p: s.a,
                    alpha: 0.,
                    original: 0,
                },
            );
        let db = winding
            * cross(
                a,
                q,
                Vertex {
                    p: s.b,
                    alpha: 0.,
                    original: 0,
                },
            );
        if da < 0. && db < 0. {
            return false;
        }
        if da < 0. {
            lo = lo.max(da / (da - db));
        } else if db < 0. {
            hi = hi.min(da / (da - db));
        }
        if lo > hi {
            return false;
        }
    }
    hi - lo > 1e-10
}
fn area<E>(ring: &[Vertex], b: &mut Budget) -> Result<f64, E> {
    b.take(ring.len())?;
    let mut sum = 0.;
    for i in 0..ring.len() {
        sum += cross(ring[0], ring[i], ring[(i + 1) % ring.len()]);
    }
    Ok(sum / 2.)
}
fn inside<E>(p: [f64; 2], ring: &[Vertex], b: &mut Budget) -> Result<bool, E> {
    b.take(ring.len())?;
    let mut on = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, q) = (ring[i].p, ring[j].p);
        if (a[1] > p[1]) != (q[1] > p[1])
            && p[0] < (q[0] - a[0]) * (p[1] - a[1]) / (q[1] - a[1]) + a[0]
        {
            on = !on;
        }
        j = i;
    }
    Ok(on)
}
fn triangle<P: CutSource>(
    tri: [Vertex; 3],
    index: &mut StepIndex,
    cache: &mut [u16],
    out: &mut Output,
    source: &mut P,
    b: &mut Budget,
) -> Result<(), P::Error> {
    b.take(1)?;
    let signed = cross(tri[0], tri[1], tri[2]);
    if signed.abs() <= EPS * EPS {
        return Ok(());
    }
    let winding = sign(signed);
    let box_ = [
        tri.iter().map(|v| v.p[0]).fold(f64::INFINITY, f64::min),
        tri.iter().map(|v| v.p[1]).fold(f64::INFINITY, f64::min),
        tri.iter().map(|v| v.p[0]).fold(f64::NEG_INFINITY, f64::max),
        tri.iter().map(|v| v.p[1]).fold(f64::NEG_INFINITY, f64::max),
    ];
    let nearby = index.near_in(box_, b).map_err(widen)?;
    b.add(
        size_of::<Vec<StepSegment>>()
            + size_of::<Vec<&StepSegment>>()
            + size_of::<Vec<u8>>() * 2
            + size_of::<Vec<&[Vertex]>>()
            + size_of::<Vec<Vertex>>(),
    )?;
    let mut segments = Vec::new();
    for s in nearby.segments() {
        use arrangement::ClipPlane;
        b.take(4)?;
        let ds = tri.map(|v| s.distance(v.p));
        if ds.into_iter().fold(f64::INFINITY, f64::min) < -EPS
            && ds.into_iter().fold(f64::NEG_INFINITY, f64::max) > EPS
            && enters(s, tri)
        {
            push(&mut segments, s, 262144, b)?;
        }
    }
    let touches = !nearby.ids().is_empty();
    nearby.retire_in(b);
    if segments.is_empty() {
        let side = if touches {
            label(
                [
                    (tri[0].p[0] + tri[1].p[0] + tri[2].p[0]) / 3.,
                    (tri[0].p[1] + tri[1].p[1] + tri[2].p[1]) / 3.,
                ],
                source,
                b,
            )?
        } else {
            let entry = &mut cache[tri[0].original];
            if *entry == 256 {
                *entry = u16::from(label(tri[0].p, source, b)?);
            }
            *entry as u8
        };
        return out.emit(side, tri, None, b);
    }
    let mut planes = Vec::new();
    b.reserve(&mut planes, segments.len(), 262144)?;
    b.take(segments.len())?;
    planes.extend(segments.iter());
    let arranged = arrangement::arrange_in(tri, &planes, b).map_err(widen)?;
    let mut labels = Vec::new();
    let mut order = Vec::new();
    for part in arranged.parts() {
        let side = centre(part, source, b)?;
        push(&mut labels, side, 65536, b)?;
        b.take(order.len())?;
        if !order.contains(&side) {
            push(&mut order, side, 256, b)?;
        }
    }
    if order.len() == 1 {
        return out.emit(order[0], tri, None, b);
    }
    let mut cells = Vec::new();
    let mut ring = Vec::new();
    for side in order {
        cells.clear();
        for (part, &label) in arranged.parts().zip(&labels) {
            b.take(1)?;
            if label == side {
                push(&mut cells, part, 65536, b)?;
            }
        }
        if cells.len() == 1 {
            ring.clear();
            b.reserve(&mut ring, cells[0].len(), b.limits.vertices)?;
            b.take(cells[0].len())?;
            ring.extend_from_slice(cells[0]);
            arrangement::simplify_in(&mut ring, b).map_err(widen)?;
            for i in 1..ring.len() - 1 {
                b.take(1)?;
                let tri = [ring[0], ring[i], ring[i + 1]];
                if cross(tri[0], tri[1], tri[2]).abs() > EPS * EPS {
                    out.emit(side, tri, None, b)?;
                }
            }
            continue;
        }
        let joined = match arrangement::outline_in(&cells, winding, b) {
            Ok(v) => v,
            // Rounded to 1e-7 m, a sliver between the cells
            // leaves an outline that never closes. They still cover the ground.
            Err(Error::Invalid) => {
                out.emit_cells(&cells, side, winding, b)?;
                continue;
            }
            Err(e) => return Err(widen(e)),
        };
        let before = b.bytes;
        // Every per-label join remains alive until its triangulated result has
        // been copied; label-local helpers retire before the next label.
        let previous = out.retained_bytes();
        let result = joined_triangles(&joined, side, winding, out, b);
        let joined_bytes = joined.retained_bytes();
        drop(joined);
        b.bytes = before - joined_bytes - previous + out.retained_bytes();
        if !result? {
            // These are the original convex cells of THIS Source triangle,
            // already classified by the real label provider. They certify the
            // complete union (including holes made by other labels) without a
            // guessed outer owner or quantized outline. Publish no joined
            // faces before this decision; retain every original cell instead.
            #[cfg(test)] eprintln!("ACTUAL_CUT_CELL_UNION side={side} parent={:?} cells={:?}",tri.map(|v|v.p),cells.iter().map(|r|r.iter().map(|v|v.p).collect::<Vec<_>>()).collect::<Vec<_>>());
            out.emit_cells(&cells,side,winding,b)?;
        }
    }
    Ok(())
}
fn joined_triangles<E>(
    joined: &arrangement::Arrangement<Vertex>,
    side: u8,
    winding: f64,
    out: &mut Output,
    b: &mut Budget,
) -> Result<bool, E> {
    b.add(
        size_of::<Vec<&[Vertex]>>()
            + size_of::<Vec<f64>>()
            + size_of::<Vec<usize>>() * 3
            + size_of::<Vec<Vertex>>()
            + size_of::<Vec<[f64; 2]>>(),
    )?;
    let mut rings = Vec::new();
    let mut areas = Vec::new();
    let mut outer = Vec::new();
    for ring in joined.parts() {
        let a = area(ring, b)?;
        let id = rings.len();
        push(&mut rings, ring, 65536, b)?;
        push(&mut areas, a, 65536, b)?;
        if a * winding > EPS * EPS {
            push(&mut outer, id, 65536, b)?;
        }
    }
    let mut owners = Vec::new();
    b.reserve(&mut owners, rings.len(), 65536)?;
    b.take(rings.len())?;
    owners.resize(rings.len(), usize::MAX);
    for (id, ring) in rings.iter().enumerate() {
        b.take(1)?;
        if areas[id] * winding >= -EPS * EPS {
            continue;
        }
        let mut best = None;
        for &candidate in &outer {
            b.take(1)?;
            if inside(ring[0].p, rings[candidate], b)?
                && best.is_none_or(|old: usize| areas[candidate].abs() < areas[old].abs())
            {
                best = Some(candidate);
            }
        }
        #[cfg(test)] if best.is_none(){eprintln!("ACTUAL_CUT_ORPHAN side={side} winding={winding} id={id} areas={areas:?} ring={:?} outers={:?}",ring.iter().map(|v|v.p).collect::<Vec<_>>(),outer.iter().map(|&i|rings[i].iter().map(|v|v.p).collect::<Vec<_>>()).collect::<Vec<_>>());}
        let Some(owner)=best else{return Ok(false);};
        owners[id] = owner;
    }
    let mut flat = Vec::new();
    let mut holes = Vec::new();
    let mut coords = Vec::new();
    for &id in &outer {
        flat.clear();
        holes.clear();
        coords.clear();
        for candidate in 0..=rings.len() {
            b.take(1)?;
            let pass = candidate != 0;
            let candidate = if pass { candidate - 1 } else { id };
            if pass && owners[candidate] != id {
                continue;
            }
            let ring = rings[candidate];
            if pass {
                push(&mut holes, flat.len(), 65536, b)?;
            }
            let n = if ring.len() > 2 && ring[0].p == ring[ring.len() - 1].p {
                ring.len() - 1
            } else {
                ring.len()
            };
            for &v in &ring[..n] {
                push(&mut flat, v, b.limits.vertices, b)?;
                push(&mut coords, v.p, b.limits.vertices, b)?;
            }
        }
        let ids = earcut::triangulate_in(&coords, &holes, b).map_err(widen)?;
        for &[a, q, c] in ids.as_chunks::<3>().0 {
            b.take(1)?;
            out.emit(side, [flat[a], flat[q], flat[c]], Some(winding), b)?;
        }
        let charge = ids.capacity() * size_of::<usize>();
        drop(ids);
        b.release(charge);
    }
    Ok(true)
}
/// Consumes unpublished geometry and owned outlines. Source/provider ownership,
/// cancellation and a complete tile-generation publication remain host gates.
pub fn prepare_cut<P: CutSource>(
    previous: Prepared,
    outlines: Vec<Polygon>,
    source: &mut P,
    limits: Limits,
) -> Result<Cut, P::Error> {
    prepare(previous, outlines, source, limits, None)
}
/// Cooperative cancellation through every shared kernel: before allocation,
/// each 1024 metered-work boundary, and before returning the complete result.
/// The host must still reject a cancelled/stale generation when publishing.
pub fn prepare_cut_controlled<P: CutSource>(
    previous: Prepared,
    outlines: Vec<Polygon>,
    source: &mut P,
    limits: Limits,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<Cut, P::Error> {
    prepare(previous, outlines, source, limits, Some(cancel))
}
fn prepare<P: CutSource>(
    previous: Prepared,
    outlines: Vec<Polygon>,
    source: &mut P,
    limits: Limits,
    cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Cut, P::Error> {
    let hard = Limits::default();
    if limits.vertices > hard.vertices
        || limits.indices > hard.indices
        || limits.bytes > hard.bytes
        || limits.work > hard.work
        || previous.work > limits.work
        || previous.peak_bytes > limits.bytes
    {
        return Err(Error::Limit);
    }
    let g = previous.geometry;
    if g.positions.len() > limits.vertices || g.indices.len() > limits.indices {
        return Err(Error::Limit);
    }
    if !g.indices.len().is_multiple_of(3)
        || g.extra
            .as_ref()
            .is_some_and(|a| a.len() != g.positions.len())
    {
        return Err(Error::Invalid);
    }
    let mut b = Budget {
        cancel,
        limits,
        bytes: 0,
        peak: previous.peak_bytes,
        work: previous.work,
    };
    b.add(
        g.retained_bytes()
            + size_of::<Budget>()
            + size_of::<Cut>()
            + size_of::<Vec<u16>>()
            + if b.cancel.is_some() { 32 } else { 0 },
    )?;
    b.take(g.positions.len() * 3 + g.indices.len())?;
    if !g
        .positions
        .iter()
        .flatten()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
        || !g.indices.iter().all(|&i| i < g.positions.len())
    {
        return Err(Error::Invalid);
    }
    let outer_extra =
        size_of::<Vec<Polygon>>() + (outlines.capacity() - outlines.len()) * size_of::<Polygon>();
    b.add(outer_extra)?;
    let mut index = StepIndex::new_in(&outlines, IndexLimits::default(), &mut b).map_err(widen)?;
    drop(outlines);
    b.release(outer_extra);
    let mut cache = Vec::new();
    b.reserve(&mut cache, g.positions.len(), limits.vertices)?;
    b.take(g.positions.len())?;
    cache.resize(g.positions.len(), 256u16);
    let mut out = Output {
        geometry: Geometry {
            positions: Vec::new(),
            indices: Vec::new(),
            extra: g.extra.as_ref().map(|_| Vec::new()),
        },
        sides: Vec::new(),
        ids: Ids {
            table: Vec::new(),
            len: 0,
        },
    };
    b.add(out.retained_bytes())?;
    for tri in g.indices.as_chunks::<3>().0 {
        let vertices = tri.map(|i| Vertex {
            p: [g.positions[i][0], -g.positions[i][2]],
            alpha: g.extra.as_ref().map_or(0., |a| a[i]),
            original: i,
        });
        let baseline = b.bytes;
        let retained = out.retained_bytes();
        let result = triangle(vertices, &mut index, &mut cache, &mut out, source, &mut b);
        b.bytes = baseline - retained + out.retained_bytes();
        result?;
    }
    b.check_cancel()?;
    Ok(Cut {
        prepared: Prepared {
            geometry: out.geometry,
            work: b.work,
            peak_bytes: b.peak,
            passes: previous.passes,
        },
        sides: out.sides,
    })
}

#[cfg(test)]
mod cell_union_tests {
 use super::*;
 #[test]
 fn actual_55_56_thin_cells_keep_every_exact_corner_scalar_and_fan(){
  let xy=[
   [[-3313.84,1023.71],[-3316.622632959679,1024.7731713527746],[-3316.6226329748265,1024.7731713134897],[-3315.0692950439457,1024.1796813964843]],
   [[-3316.622632959679,1024.7731713527746],[-3316.6226358362833,1024.7731724518499],[-3316.622635851447,1024.7731724125713],[-3316.6226329748265,1024.7731713134897]]];
  let cells=xy.map(|r|std::array::from_fn::<_,4,_>(|i|Vertex{p:r[i],alpha:i as f64/8.,original:usize::MAX}));
  let refs=cells.each_ref().map(|r|r.as_slice());
  let new=||Output{geometry:Geometry{extra:Some(Vec::new()),..Default::default()},sides:Vec::new(),ids:Ids{table:Vec::new(),len:0}};
  let mut out=new();let mut b=Budget{cancel:None,limits:Limits::default(),bytes:out.retained_bytes(),peak:0,work:0};
  out.emit_cells::<Infallible>(&refs,2,1.,&mut b).unwrap();
  let expected=cells.iter().flat_map(|r|[[r[0],r[1],r[2]],[r[0],r[2],r[3]]]).flatten().collect::<Vec<_>>();
  assert_eq!(out.geometry.positions.len(),12);assert_eq!(out.geometry.indices,(0..12).collect::<Vec<_>>());
  for (i,v) in expected.iter().enumerate(){assert_eq!(out.geometry.positions[i].map(f64::to_bits),[v.p[0],0.,-v.p[1]].map(f64::to_bits));assert_eq!(out.geometry.extra.as_ref().unwrap()[i].to_bits(),v.alpha.to_bits());}
  assert!(out.sides.iter().all(|&s|s==2));assert!(out.ids.table.is_empty());
  // The actual sub-EPS-wide cell remains two genuine triangles, not a line.
  for tri in out.geometry.indices.as_chunks::<3>().0{let t=tri.map(|i|out.geometry.positions[i]);assert!((t[1][0]-t[0][0])*(t[2][2]-t[0][2])-(t[1][2]-t[0][2])*(t[2][0]-t[0][0])!=0.);}
  let mut low=new();let mut cap=Budget{cancel:None,limits:Limits{vertices:11,..Limits::default()},bytes:low.retained_bytes(),peak:0,work:0};assert_eq!(low.emit_cells::<Infallible>(&refs,2,1.,&mut cap),Err(Error::Limit));
  let mut low=new();let mut cap=Budget{cancel:None,limits:Limits{work:1,..Limits::default()},bytes:low.retained_bytes(),peak:0,work:0};assert_eq!(low.emit_cells::<Infallible>(&refs,2,1.,&mut cap),Err(Error::Limit));
 }
}
