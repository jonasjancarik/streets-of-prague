//! Convex cell overlay on authoritative final render triangles. No terrain
//! sampler, support plane, guessed lift or collision mutation participates.
use super::{Error, Ground, GroundIndex, GroundTriangle, Limits, Meter, Result, Source};
use std::mem::size_of;
const MAX_CELLS: usize = 512;
const STACK_ALLOWANCE: usize = 64 * 1024;
const MAX_POINTS: usize = 16;
const AREA_EPS: f64 = 1e-14;
const HEIGHT_EPS: f64 = 1e-8;
/// The widest gap in the ground that street rails may lose after every repair failed.
/// It can't be seen, and refusing it left a whole square without rails.
const RAIL_HAIRLINE: f64 = 5e-4;
mod source_seam;
#[cfg(test)]
mod work_probe {
    thread_local! {static WORK:std::cell::Cell<[u64;8]>=const{std::cell::Cell::new([0;8])};}
    pub(super) fn reset() {
        WORK.set([0; 8]);
    }
    pub(super) fn add(phase: usize, start: u64, end: u64) {
        WORK.with(|w| {
            let mut v = w.get();
            v[phase] += end - start;
            w.set(v);
        });
    }
    pub(super) fn report(index: u64, total: u64) {
        if std::env::var_os("SOP_RAIL_INDEX_PROBE").is_some() {
            WORK.with(|w|eprintln!("PROJECTION_WORK index={index} query_overlay_repair_union_steps_slots_streamquery_emit={:?} total={total}",w.get()));
        }
    }
}
type SourceProof<'a> = dyn Fn(&GroundTriangle) -> Result<Option<[[f64; 3]; 3]>> + 'a;
fn capacity_limit(stage: &'static str) -> Error {
    Error::ProjectionLimit {
        stage,
        work: 0,
        bytes: 0,
        face: 0,
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub alpha: f32,
}
#[cfg_attr(test, derive(Default))]
pub struct Prepared {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    // Private construction proof: exact-word interning already established
    // first-occurrence vertex order. Finalization still validates every index.
    unique_vertices: bool,
    bounds: Option<[[f32; 3]; 2]>,
    pub source_triangles: usize,
    pub ground_triangles: usize,
    pub work: u64,
    pub preparation_bytes: usize,
    pub max_candidates: usize,
    pub subfaces: usize,
    pub source_area: f64,
    pub covered_area: f64,
    pub quantized_cells: usize,
    pub quantized_area: f64,
    pub collapsed_cells: usize,
    pub collapsed_area: f64,
    pub max_quantized_width: f64,
    pub max_quantized_ulp: f64,
    pub plane_crossings: usize,
    pub streamed_faces: usize,
    pub streamed_candidates: usize,
    pub max_streamed_candidates: usize,
    pub source_seam_cells: usize,
    pub source_seam_area: f64,
}
fn vertex_key(v: &Vertex) -> [u32; 4] {
    [
        v.position[0].to_bits(),
        v.position[1].to_bits(),
        v.position[2].to_bits(),
        v.alpha.to_bits(),
    ]
}
fn compact_hash(key: [u32; 4]) -> u64 {
    let hash = key.into_iter().fold(0xcbf29ce484222325u64, |h, v| {
        (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
    });
    // Float32 grid coordinates can share many low mantissa bits. Fold every
    // high word into the masked low word before choosing a slot; exact key
    // comparison still establishes identity. Shift+xor are charged below.
    hash ^ (hash >> 32)
}
fn projection_hash(key: [u32; 4]) -> u64 {
    // Projection lookup is spatial. Height and alpha still participate in
    // exact equality below, including signed zero; they need not be hashed.
    // Two FNV rounds instead of four remove actual hash operations, not data.
    let hash = [key[0], key[2]]
        .into_iter()
        .fold(0xcbf29ce484222325u64, |h, v| {
            (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
        });
    hash ^ (hash >> 32)
}
fn grow_compact_slots(
    slots: &mut Vec<u32>,
    capacity: usize,
    vertices: &[Vertex],
    key: &impl Fn(&Vertex) -> [u32; 4],
    meter: &mut Meter<'_>,
    peak: &mut usize,
) -> Result<()> {
    let old_bytes = slots.capacity() * size_of::<u32>();
    let mut next = Vec::<u32>::new();
    // Both complete tables remain owned and paid until rehash succeeds.
    meter.reserve(&mut next, capacity)?;
    *peak = (*peak).max(meter.bytes);
    meter.tick(capacity as u64)?;
    next.resize(capacity, 0);
    for &old in slots.iter() {
        meter.tick(1)?;
        if old == 0 {
            continue;
        }
        meter.tick(11)?;
        let vertex = vertices.get((old - 1) as usize).ok_or(Error::Invalid)?;
        let mut at = compact_hash(key(vertex)) as usize & (capacity - 1);
        loop {
            meter.tick(1)?;
            if next[at] == 0 {
                next[at] = old;
                break;
            }
            at = (at + 1) & (capacity - 1);
        }
    }
    *slots = next;
    meter.bytes = meter.bytes.checked_sub(old_bytes).ok_or(Error::Invalid)?;
    Ok(())
}
impl Prepared {
    // The clipping buffers are deliberately large. Once scratch and the ground
    // index have dropped, keep just the emitted words if both copies fit.
    fn fit_retained(mut self, limits: Limits, external: usize, cancelled: &dyn super::slices::Control) -> Result<Self> {
        let n = self.vertices.len();
        let m = self.indices.len();
        if n == self.vertices.capacity() && m == self.indices.capacity() {
            return Ok(self);
        }
        let Some(bytes) = STACK_ALLOWANCE.checked_add(external)
            .and_then(|b| b.checked_add(self.retained_bytes())) else { return Ok(self) };
        let mut meter = Meter { limits, work: self.work, bytes, cancelled };
        meter.tick(0)?;
        if n.saturating_add(m) as u64 > limits.work.saturating_sub(self.work) {
            return Ok(self);
        }
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        if meter.reserve(&mut vertices, n).is_err() || meter.reserve(&mut indices, m).is_err() {
            self.preparation_bytes = self.preparation_bytes.max(meter.bytes);
            return Ok(self);
        }
        for chunk in self.vertices.chunks(512) {
            meter.tick(chunk.len() as u64)?;
            vertices.extend_from_slice(chunk);
        }
        for chunk in self.indices.chunks(512) {
            meter.tick(chunk.len() as u64)?;
            indices.extend_from_slice(chunk);
        }
        meter.tick(0)?;
        self.work = meter.work;
        self.preparation_bytes = self.preparation_bytes.max(meter.bytes);
        self.vertices = vertices;
        self.indices = indices;
        Ok(self)
    }
    /// Lossless final-f32 index compaction for retained surface projections.
    /// Triangle order and all position/coordinate bit patterns are preserved.
    pub fn compact(
        self,
        limits: Limits,
        external_bytes: usize,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self> {
        self.compact_controlled(limits,external_bytes,&cancelled)
    }
    pub(super) fn compact_controlled(mut self,limits:Limits,external_bytes:usize,cancelled:&dyn super::slices::Control)->Result<Self>{
        limits.validate()?;
        let n = self.vertices.len();
        let base = STACK_ALLOWANCE
            .checked_add(external_bytes)
            .and_then(|b| b.checked_add(self.retained_bytes()))
            .ok_or(Error::Limit)?;
        let mut meter = Meter {
            limits,
            work: self.work,
            bytes: base,
            cancelled,
        };
        meter.tick(0)?;
        if base > limits.bytes {
            return Err(Error::ProjectionLimit {
                stage: "compact input",
                work: meter.work,
                bytes: base,
                face: n,
            });
        }
        let mut peak = base;
        let result = (|| -> Result<()> {
            if self.unique_vertices {
                if n > limits.output_vertices
                    || self.indices.len()
                        > limits.output_vertices.checked_mul(3).ok_or(Error::Limit)?
                {
                    return Err(Error::Limit);
                }
                // Exact sharing happened while emitting. Copy to exact retained
                // capacities without hashing the same words a second time.
                let mut vertices = Vec::new();
                meter.reserve(&mut vertices, n)?;
                peak = peak.max(meter.bytes);
                for &v in &self.vertices {
                    meter.tick(1)?;
                    vertices.push(v);
                }
                let mut indices = Vec::new();
                meter.reserve(&mut indices, self.indices.len())?;
                peak = peak.max(meter.bytes);
                for &i in &self.indices {
                    meter.tick(1)?;
                    if i as usize >= n {
                        return Err(Error::Invalid);
                    }
                    indices.push(i);
                }
                meter.tick(0)?;
                self.vertices = vertices;
                self.indices = indices;
                return Ok(());
            }
            // Fixed-capacity exact-word table; no HashMap growth or lossy key.
            // Slots name original vertices, so the table can be released before
            // allocating the compact output. First appearance sets unique order.
            let maximum = n
                .checked_mul(2)
                .and_then(usize::checked_next_power_of_two)
                .ok_or(Error::Limit)?
                .max(1);
            let mut capacity = n
                .checked_add(n.div_ceil(2))
                .and_then(usize::checked_next_power_of_two)
                .ok_or(Error::Limit)?
                .max(1);
            // At least50% spare slots even when every input is unique. This
            // avoids zeroing an otherwise unused extra power-of-two table.
            let mut slots = Vec::<u32>::new();
            let mut remap = Vec::<u32>::new();
            meter.reserve(&mut slots, capacity)?;
            meter.reserve(&mut remap, n)?;
            peak = peak.max(meter.bytes);
            meter.tick(capacity as u64)?;
            slots.resize(capacity, 0);
            let key = vertex_key;
            let mut unique = 0usize;
            for (i, v) in self.vertices.iter().enumerate() {
                meter.tick(11)?;
                let k = key(v);
                let hash = compact_hash(k);
                let mut at = hash as usize & (capacity - 1);
                let mut collisions = 0;
                loop {
                    meter.tick(1)?;
                    let old = slots[at];
                    if old == 0 {
                        slots[at] = u32::try_from(i + 1).map_err(|_| Error::Limit)?;
                        remap.push(u32::try_from(unique).map_err(|_| Error::Limit)?);
                        unique += 1;
                        break;
                    }
                    meter.tick(4)?;
                    let old = (old - 1) as usize;
                    if key(&self.vertices[old]) == k {
                        remap.push(remap[old]);
                        break;
                    }
                    collisions += 1;
                    if collisions == 8 && capacity < maximum {
                        capacity = capacity.checked_mul(2).ok_or(Error::Limit)?.min(maximum);
                        grow_compact_slots(
                            &mut slots,
                            capacity,
                            &self.vertices,
                            &key,
                            &mut meter,
                            &mut peak,
                        )?;
                        at = hash as usize & (capacity - 1);
                        collisions = 0;
                        continue;
                    }
                    at = (at + 1) & (capacity - 1);
                }
            }
            let bytes = slots.capacity() * 4;
            drop(slots);
            meter.bytes -= bytes;
            let mut vertices = Vec::new();
            meter.reserve(&mut vertices, unique)?;
            peak = peak.max(meter.bytes);
            for (i, &id) in remap.iter().enumerate() {
                meter.tick(1)?;
                if id as usize == vertices.len() {
                    vertices.push(self.vertices[i]);
                }
            }
            if vertices.len() != unique {
                return Err(Error::Invalid);
            }
            // Materialize the exact final buffer once. Every old index is
            // checked while BOTH old buffers remain immutable, so the entire
            // domain validates before either owned output is replaced. This
            // removes the separate rewrite and shrink-copy traversals rather
            // than reducing their invoice. No output is published on failure.
            let mut indices = Vec::new();
            meter.reserve(&mut indices, self.indices.len())?;
            peak = peak.max(meter.bytes);
            for &i in &self.indices {
                meter.tick(1)?;
                indices.push(*remap.get(i as usize).ok_or(Error::Invalid)?);
            }
            meter.tick(0)?;
            self.vertices = vertices;
            self.indices = indices;
            self.unique_vertices = true;
            Ok(())
        })();
        result.map_err(|e| {
            if e == Error::Limit {
                Error::ProjectionLimit {
                    stage: "projection compact",
                    work: meter.work,
                    bytes: meter.bytes,
                    face: n,
                }
            } else {
                e
            }
        })?;
        self.work = meter.work;
        self.preparation_bytes = self.preparation_bytes.max(peak);
        Ok(self)
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
    pub fn bounds(&self) -> Option<[[f32; 3]; 2]> {
        self.bounds
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.indices.capacity() * 4
    }
}
#[derive(Clone, Copy)]
struct Cell {
    points: [[f64; 3]; MAX_POINTS],
    len: usize,
    winner: Option<usize>,
}
impl Cell {
    fn empty(winner: Option<usize>) -> Self {
        Self {
            points: [[0.; 3]; MAX_POINTS],
            len: 0,
            winner,
        }
    }
    fn push(&mut self, p: [f64; 3]) -> Result<()> {
        if self.len == MAX_POINTS {
            return Err(capacity_limit("convex cell points"));
        }
        if self.len == 0 || self.points[self.len - 1] != p {
            self.points[self.len] = p;
            self.len += 1;
        }
        Ok(())
    }
    /// Repeated cuts through one spot leave many copies of a corner, picometres apart.
    /// Drops the corners whose own triangle is below the area the proof counts at all.
    fn drop_repeated_corners(&mut self) {
        while self.len > 3 {
            let ear = |i: usize| {
                let [a, b, c] = [i + self.len - 1, i, i + 1].map(|k| self.points[k % self.len]);
                (cross([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]) * 0.5).abs()
            };
            let least = (0..self.len).min_by(|&a, &b| ear(a).total_cmp(&ear(b))).unwrap();
            if !(ear(least) <= AREA_EPS) {
                return;
            }
            self.points.copy_within(least + 1..self.len, least);
            self.len -= 1;
        }
    }
    fn area(&self) -> f64 {
        if self.len < 3 {
            return 0.;
        }
        let origin = self.points[0];
        (1..self.len - 1)
            .map(|i| {
                cross(
                    [self.points[i][0] - origin[0], self.points[i][1] - origin[1]],
                    [
                        self.points[i + 1][0] - origin[0],
                        self.points[i + 1][1] - origin[1],
                    ],
                )
            })
            .sum::<f64>()
            * 0.5
    }
}
fn ulp(v: f32) -> f64 {
    f64::from((v.next_up() - v).abs().max((v - v.next_down()).abs()))
}
fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
#[cfg(test)]
fn diagnose(index: &GroundIndex<'_>, source: [[f64; 4]; 3], current: &[Cell], error: Error) {
    let Error::Uncovered { point, .. } = error else {
        return;
    };
    if std::env::var_os("SOP_TRAM_PROOF_DIAG").is_none() {
        return;
    }
    eprintln!("PROOF_FAIL {error:?} source={source:?}");
    // The projected query excludes faces that vanish on upload. Show
    // the corresponding producer edges too when investigating a hole.
    for owner in 0..16 {
        for layer in index.bore_layers(owner).unwrap_or_default() {
            if layer.level()!=0 { continue; }
            let o=layer.origin();
            for ids in layer.triangles() {
                let p=ids.map(|i|{
                    let q=layer.positions()[i as usize];
                    [q[0]+o[0],q[2]+o[2],-(q[1]+o[1])]
                });
                if (0..3).any(|i| {
                    let [x,_,z]=p[i]; let [a,_,b]=p[(i+1)%3];
                    sop_core::network::seg_dist(point[0],point[1],[x,z],[a,b])<0.001
                }) {
                    eprintln!("PROOF_RAW {owner} {:?} {p:?}",layer.kind());
                }
            }
        }
    }
    for c in current.iter().filter(|c| c.winner.is_none()) {
        eprintln!("PROOF_CELL {:?}", &c.points[..c.len]);
    }
    let mut out = Vec::with_capacity(32);
    let mut after = None;
    loop {
        let (_, more) = index
            .query_page(source, after, &mut out, &|| false)
            .unwrap();
        for t in &out {
            let signs = (0..3)
                .map(|k| {
                    let a = t.points[k];
                    let b = t.points[(k + 1) % 3];
                    cross(
                        [b[0] - a[0], b[2] - a[2]],
                        [point[0] - a[0], point[1] - a[2]],
                    )
                })
                .collect::<Vec<_>>();
            let inside = signs.iter().all(|v| *v >= 0.) || signs.iter().all(|v| *v <= 0.);
            let d = if inside {
                0.
            } else {
                (0..3)
                    .map(|k| {
                        sop_core::network::seg_dist(
                            point[0],
                            point[1],
                            [t.points[k][0], t.points[k][2]],
                            [t.points[(k + 1) % 3][0], t.points[(k + 1) % 3][2]],
                        )
                    })
                    .fold(f64::INFINITY, f64::min)
            };
            if d < 0.005 {
                eprintln!(
                    "PROOF_NEAR distance={d:?} receiver={t:?} original={:?}",
                    index.source(t)
                );
            }
        }
        after = out.last().map(|t| t.order);
        if !more {
            break;
        }
    }
}
fn plane(t: &GroundTriangle, p: [f64; 3]) -> f64 {
    plane_height(t.points, p)
}
fn plane_height([a, b, c]: [[f64; 3]; 3], p: [f64; 3]) -> f64 {
    let u = [b[0] - a[0], b[2] - a[2]];
    let v = [c[0] - a[0], c[2] - a[2]];
    let q = [p[0] - a[0], p[1] - a[2]];
    let d = cross(u, v);
    a[1] + cross(q, v) / d * (b[1] - a[1]) + cross(u, q) / d * (c[1] - a[1])
}
fn split(
    cell: Cell,
    a: [f64; 3],
    b: [f64; 3],
    sign: f64,
    meter: &mut Meter<'_>,
) -> Result<(Cell, Cell)> {
    let mut yes = Cell::empty(cell.winner);
    let mut no = Cell::empty(cell.winner);
    let d = |p: [f64; 3]| cross([b[0] - a[0], b[2] - a[2]], [p[0] - a[0], p[1] - a[2]]) * sign;
    for i in 0..cell.len {
        meter.tick(1)?;
        let p = cell.points[i];
        let q = cell.points[(i + 1) % cell.len];
        let dp = d(p);
        let dq = d(q);
        if dp >= 0. {
            yes.push(p)?
        }
        if dp <= 0. {
            no.push(p)?
        }
        if (dp < 0. && dq > 0.) || (dp > 0. && dq < 0.) {
            let t = dp / (dp - dq);
            let r = std::array::from_fn(|k| p[k] + (q[k] - p[k]) * t);
            yes.push(r)?;
            no.push(r)?;
        }
    }
    for c in [&mut yes, &mut no] {
        if c.len > 1 && c.points[0] == c.points[c.len - 1] {
            c.len -= 1
        }
        // Copies of one corner lie on no line in particular, so the next cut would
        // cross between them again and again.
        if c.len > MAX_POINTS - 4 {
            meter.tick((c.len * c.len) as u64)?;
            c.drop_repeated_corners();
        }
    }
    Ok((yes, no))
}
// A triangle clip and a height comparison can add four corners before
// the next queue boundary. Keep room by splitting the convex fan along
// an existing diagonal. Reuse its exact coordinates and interpolation
// weights, retaining the winner and the order of the original triangles.
fn push_fragment(out: &mut Vec<Cell>, c: Cell, meter: &mut Meter<'_>) -> Result<()> {
    if c.len <= MAX_POINTS - 4 {
        return push(out, c);
    }
    meter.tick(4 * c.len as u64)?;
    if c.area().abs() <= AREA_EPS {
        return Ok(());
    }
    let halves = |c: &Cell, mid: usize| {
        let mut left = *c;
        left.len = mid + 1;
        let mut right = Cell::empty(c.winner);
        right.points[0] = c.points[0];
        right.len = 1 + c.len - mid;
        right.points[1..right.len].copy_from_slice(&c.points[mid..c.len]);
        // Never discard a small fan that was part of an admitted polygon.
        (left.area().abs() > AREA_EPS && right.area().abs() > AREA_EPS).then_some((left, right))
    };
    let mut found = halves(&c, c.len / 2);
    if found.is_none() {
        // Corners crowded at one end leave a half without area. Drop the copies, or
        // take another diagonal from the same corner, the nearest to the middle first.
        let mut c = c;
        meter.tick((c.len * c.len) as u64)?;
        c.drop_repeated_corners();
        if c.len <= MAX_POINTS - 4 {
            return push(out, c);
        }
        let mid = c.len / 2;
        for at in (0..mid).flat_map(|step| [mid - step, mid + step]) {
            if found.is_none() && (2..=c.len - 2).contains(&at) {
                meter.tick(4 * c.len as u64)?;
                found = halves(&c, at);
            }
        }
    }
    let Some((left, right)) = found else { return push(out, c) };
    if out.len() > MAX_CELLS - 2 {
        return Err(capacity_limit("overlay cells"));
    }
    out.push(left);
    out.push(right);
    Ok(())
}

fn push(out: &mut Vec<Cell>, c: Cell) -> Result<()> {
    if c.len < 3 || c.area().abs() <= AREA_EPS {
        return Ok(());
    }
    if out.len() == MAX_CELLS {
        return Err(capacity_limit("overlay cells"));
    }
    out.push(c);
    Ok(())
}
/// Native shader arithmetic is admitted only when the original receiver basis
/// and the complete original Source domain give finite f32 projections. This
/// is an eligibility proof, never a clamp: otherwise use the complete CPU mesh.
fn raster_numeric(root: [[f32;4];3], candidates: &[GroundTriangle], meter: &mut Meter<'_>) -> Result<bool> {
    for t in candidates {
        meter.tick(12)?;
        if t.points.iter().flatten().any(|v| !v.is_finite()) { return Err(Error::Invalid); }
        let [a,b,c] = t.points.map(|p|p.map(|v|v as f32));
        let u=[b[0]-a[0],b[2]-a[2]]; let v=[c[0]-a[0],c[2]-a[2]];
        let d=u[0]*v[1]-u[1]*v[0];
        if d==0. || !d.is_finite() { return Ok(false); }
        let dx=((b[1]-a[1])*v[1]-(c[1]-a[1])*u[1])/d;
        let dz=(u[0]*(c[1]-a[1])-v[0]*(b[1]-a[1]))/d;
        if !dx.is_finite() || !dz.is_finite() { return Ok(false); }
        let mx=root.iter().map(|p|(p[0]-a[0]).abs()).fold(0.,f32::max);
        let mz=root.iter().map(|p|(p[2]-a[2]).abs()).fold(0.,f32::max);
        let magnitude=f64::from(a[1].abs())+f64::from(dx.abs())*f64::from(mx)+f64::from(dz.abs())*f64::from(mz);
        // Fourfold numerical headroom covers the shader's ordered sum and
        // convex dyadic subdivisions. This only narrows the new fast path.
        if !magnitude.is_finite() || magnitude>f64::from(f32::MAX)*0.25 { return Ok(false); }
    }
    Ok(true)
}
/// Native draw clips original receiver triangles and resolves their visibility.
/// CPU admission still proves the entire Source footprint against actual final
/// geometry. An unsupported footprint requests the complete legacy seam path;
/// cancellation, invalid input, partition and work failures never retry.
#[cfg(test)]
fn raster_coverage(
    source: [[f64; 4]; 3], candidates: &[GroundTriangle], current: &mut Vec<Cell>, next: &mut Vec<Cell>,
    input_ulp: f64, close_quantization: bool, meter: &mut Meter<'_>,
) -> Result<Option<Slivers>> {
    if !raster_numeric(source.map(|p|p.map(|v|v as f32)),candidates,meter)? {return Ok(None);}
    raster_finite_coverage(source,candidates,current,next,input_ulp,close_quantization,meter)
}
// Only called after raster_numeric inspected all nine finite coordinates
// of every candidate in this immutable slice. Do not scan them twice.
fn raster_finite_coverage(
    source: [[f64; 4]; 3], candidates: &[GroundTriangle], current: &mut Vec<Cell>, next: &mut Vec<Cell>,
    input_ulp: f64, close_quantization: bool, meter: &mut Meter<'_>,
) -> Result<Option<Slivers>> {
    current.clear();
    let mut first = Cell::empty(None);
    for p in source { first.push([p[0], p[2], p[3]])?; }
    push(current, first)?;
    for (ci, t) in candidates.iter().enumerate() {
        meter.tick(1)?;
        let [a,b,c] = t.points;
        let area = cross([b[0]-a[0], b[2]-a[2]], [c[0]-a[0], c[2]-a[2]]);
        if !area.is_finite() || area.abs() <= AREA_EPS { return Err(Error::Invalid); }
        let sign = area.signum();
        next.clear();
        for &cell in current.iter() {
            meter.tick(1)?;
            if cell.winner.is_some() { push_fragment(next, cell, meter)?; continue; }
            let checkpoint=next.len();
            let mut inside = cell;
            for i in 0..3 {
                if inside.len < 3 { break; }
                let (yes,no) = split(inside, t.points[i], t.points[(i+1)%3], sign, meter)?;
                push_fragment(next, no, meter)?; inside=yes;
            }
            if inside.len < 3 {
                meter.tick((next.len()-checkpoint) as u64)?;
                next.truncate(checkpoint);
                push_fragment(next, cell, meter)?;
            } else {
                inside.winner=Some(ci); push_fragment(next, inside, meter)?;
            }
        }
        std::mem::swap(current,next);
    }
    match finish_cells(current,input_ulp,close_quantization,0,first.area().abs()) {
        Ok(proof) => Ok(Some(proof)),
        Err(Error::Uncovered{..}) => Ok(None),
        Err(error) => Err(error),
    }
}
#[allow(clippy::too_many_arguments)]
fn cells_with_source(
    source: [[f64; 4]; 3],
    candidates: &[GroundTriangle],
    current: &mut Vec<Cell>,
    next: &mut Vec<Cell>,
    input_ulp: f64,
    resolve_crossings: bool,
    close_quantization: bool,
    source_proof: &SourceProof<'_>,
    step_index: Option<(&GroundIndex<'_>, &mut Option<[u32; 6]>)>,
    meter: &mut Meter<'_>,
) -> Result<Slivers> {
    current.clear();
    let mut first = Cell::empty(None);
    for p in source {
        first.push([p[0], p[2], p[3]])?
    }
    push(current, first)?;
    let mut crossings = 0;
    meter.tick(candidates.len() as u64)?;
    let covered_only = candidates.iter().any(GroundTriangle::has_source);
    for ci in 0..candidates.len() {
        crossings += overlay_candidate(
            ci,
            candidates,
            current,
            next,
            resolve_crossings,
            covered_only,
            covered_only,
            meter,
        )?;
    }
    let domain = candidates.len();
    let mut seam_cache = None;
    let mut edges = source_seam::Cache::for_uncovered(current, &mut seam_cache, domain, meter)?;
    let mut seams = match edges.as_mut() {
        Some(edges) => source_seam::repair(current, candidates, source_proof, edges, meter)?,
        None => (0, 0.),
    };
    if edges.is_some() && let Some((index, _)) = step_index.as_ref() {
        let (cells, area, extra) = restore_source_coverage(
            current, next, candidates, index, resolve_crossings, false, meter,
        )?;
        seams.0 += cells;
        seams.1 += area;
        crossings += extra;
    }
    let finished = finish_cells(
        current,
        input_ulp,
        close_quantization,
        crossings,
        first.area().abs(),
    );
    // Keep the accepted default path unchanged. Only a genuinely unsupported
    // final footprint asks for the additional authored curb certificate.
    let mut result = match (finished, step_index) {
        (Err(previous @ Error::Uncovered { .. }), Some((index, last_cut))) => {
            // These repairs count every committed change. Failed attempts
            // restore the exact partition. Reuse only an unchanged refusal,
            // never a success, and keep polling even on a failed repair.
            let recheck = |current: &mut Vec<Cell>, meter: &mut Meter<'_>, changed: bool, old: Error| {
                meter.tick(0)?;
                if !changed { return Err(old); }
                charge_refinish(current, meter)?;
                finish_cells(current,input_ulp,close_quantization,crossings,first.area().abs())
            };
            let edges = edges.as_mut().ok_or(Error::Invalid)?;
            let union =
                source_seam::repair_union(current, next, candidates, source_proof, edges, meter)?;
            seams.0 += union.0;
            seams.1 += union.1;
            let steps = source_seam::repair_steps(current, candidates, index, edges, meter)?;
            seams.0 += steps.0;
            seams.1 += steps.1;
            let finished = recheck(current,meter,union.0 != 0 || steps.0 != 0,previous);
            if let Err(previous @ Error::Uncovered { .. }) = finished {
                let refined =
                    source_seam::repair_refined_steps(current, candidates, index, edges, meter)?;
                seams.0 += refined.0;
                seams.1 += refined.1;
                let union = source_seam::repair_refined_union(
                    current,
                    next,
                    candidates,
                    source_proof,
                    index,
                    edges,
                    meter,
                )?;
                seams.0 += union.0;
                seams.1 += union.1;
                let finished=recheck(current,meter,refined.0 != 0 || union.0 != 0,previous);
                if let Err(previous @ Error::Uncovered{..})=finished {
                    // This is the cutter's own actual pre-final-cast namespace,
                    // never a guessed parent or a relaxed coverage tolerance.
                    let mut changed=false;
                    if index.has_bore_sources() {
                        **edges=source_seam::Cache::for_bore(domain,meter)?;
                        let proof=|t:&GroundTriangle|index.bore_source(t);
                        let repaired=source_seam::repair(current,candidates,&proof,edges,meter)?;
                        seams.0+=repaired.0;seams.1+=repaired.1;
                        let union=source_seam::repair_union(current,next,candidates,&proof,edges,meter)?;
                        seams.0+=union.0;seams.1+=union.1;
                        changed = repaired.0 != 0 || union.0 != 0;
                    }
                    match recheck(current,meter,changed,previous) {
                        Err(previous @ Error::Uncovered { .. }) => {
                            let (count, area) = source_seam::repair_cut_road(current, candidates, index, last_cut, meter)?;
                            seams.0 += count;
                            seams.1 += area;
                            match recheck(current,meter,count != 0,previous) {
                                Err(Error::Uncovered { .. }) => {
                                    let (count, area) = source_seam::repair_collapsed(current, next, candidates, index, meter)?;
                                    seams.0 += count;
                                    seams.1 += area;
                                    charge_refinish(current, meter)?;
                                    match finish_cells(current,input_ulp,close_quantization,crossings,first.area().abs()){
                                        Err(previous @ Error::Uncovered{..})=>{
                                            let (n,covered)=source_seam::draped_slivers(current,next,candidates,index,meter)?;
                                            seams.0+=n;
                                            seams.1+=covered;
                                            match recheck(current,meter,n!=0,previous) {
                                                Err(Error::Uncovered{..})=>{
                                                    let (cells,area,extra)=restore_source_coverage(
                                                        current,next,candidates,index,resolve_crossings,true,meter)?;
                                                    seams.0+=cells;
                                                    seams.1+=area;
                                                    charge_refinish(current,meter)?;
                                                    finish_cells(current,input_ulp,close_quantization,crossings+extra,first.area().abs())?
                                                }
                                                other=>other?,
                                            }
                                        }
                                        other=>other?,
                                    }
                                }
                                other => other?,
                            }
                        }
                        other => other?,
                    }
                }else{finished?}
            } else {
                finished?
            }
        }
        (other, _) => other?,
    };
    result.seam_cells = seams.0;
    result.seam_area = seams.1;
    Ok(result)
}
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn cells(
    source: [[f64; 4]; 3],
    candidates: &[GroundTriangle],
    current: &mut Vec<Cell>,
    next: &mut Vec<Cell>,
    input_ulp: f64,
    resolve_crossings: bool,
    close_quantization: bool,
    meter: &mut Meter<'_>,
) -> Result<Slivers> {
    cells_with_source(
        source,
        candidates,
        current,
        next,
        input_ulp,
        resolve_crossings,
        close_quantization,
        &|_| Ok(None),
        None,
        meter,
    )
}
#[allow(clippy::too_many_arguments)]
fn overlay_candidate(
    ci: usize,
    candidates: &[GroundTriangle],
    current: &mut Vec<Cell>,
    next: &mut Vec<Cell>,
    resolve_crossings: bool,
    elide_hidden: bool,
    covered_only: bool,
    meter: &mut Meter<'_>,
) -> Result<usize> {
    overlay_footprint(ci, candidates, current, next, resolve_crossings, elide_hidden, covered_only, candidates[ci].points, 0, [0.;2], meter)
}

// After clipping the actual f32 receivers a narrow cell can be left
// uncovered even when an authenticated pre-cast receiver covers it in
// full. This occurs at independently triangulated road/kerb boundaries.
// Replay only that cell, clipping by the recorded f64 footprints while
// selecting heights on the same final planes as ordinary emission.
// Keep any uncovered remainder in the partition for finish_cells and the
// existing total quantization budget. Charge only actual receiver overlap
// as recovered area, never a gap between the original triangles.
fn restore_source_coverage(
    current: &mut Vec<Cell>, next: &mut Vec<Cell>, candidates: &[GroundTriangle],
    index: &GroundIndex<'_>, resolve_crossings: bool, cuts: bool, meter: &mut Meter<'_>,
) -> Result<(usize, f64, usize)> {
    let mut repaired = (0, 0., 0);
    for slot in 0..current.len() {
        meter.tick(1)?;
        let cell = current[slot];
        if cell.winner.is_some() || current.len() == MAX_CELLS { continue; }
        let start = current.len();
        // Clip in the cell's local frame. Rounding each intersection at
        // city coordinates before checking area loses narrow triangles.
        // Evaluate heights in world space on the actual final receivers.
        let origin = [cell.points[0][0],cell.points[0][1]];
        let mut local = cell;
        meter.tick(2*cell.len as u64)?;
        for p in &mut local.points[..cell.len] {
            p[0]-=origin[0];
            p[1]-=origin[1];
        }
        // A retained cut comes from two f32 corners and a station in
        // the third corner's XYZ rounding cell. Monotonic conversion
        // means disjoint cast bounds cannot touch this cell. Reject
        // those before scanning the tile's RoadDrape producers.
        let mut low = [f32::INFINITY; 2];
        let mut high = [f32::NEG_INFINITY; 2];
        if cuts {
            meter.tick(6 * cell.len as u64)?;
            for p in &cell.points[..cell.len] {
                for axis in 0..2 {
                    low[axis] = low[axis].min(p[axis] as f32);
                    high[axis] = high[axis].max(p[axis] as f32);
                }
            }
        }
        current.push(local);
        let mut crossings = 0;
        for (ci, t) in candidates.iter().enumerate() {
            meter.tick(1)?;
            if !t.has_source() {
                if !cuts { continue; }
                meter.tick(12)?;
                if (0..2).any(|axis| {
                    let k = axis * 2;
                    t.points.iter().all(|p| p[k] < f64::from(low[axis].next_down()))
                        || t.points.iter().all(|p| p[k] > f64::from(high[axis].next_up()))
                }) { continue; }
            }
            meter.tick(64)?;
            let proof=if t.has_source() {index.source(t)?}
                else {source_seam::retained_edge(index,t,meter)?};
            let Some(points) = proof else { continue; };
            let [a,b,c] = points;
            let area = cross([b[0]-a[0], b[2]-a[2]], [c[0]-a[0], c[2]-a[2]]);
            if !area.is_finite() || area.abs() <= AREA_EPS { continue; }
            crossings += overlay_footprint(ci, candidates, current, next, resolve_crossings, true, false,
                points.map(|[x,y,z]|[x-origin[0],y,z-origin[1]]), start, origin, meter)?;
        }
        let parts = &current[start..];
        meter.tick(1 + parts.len() as u64 * 2)?;
        let covered = parts.iter().filter(|c| c.winner.is_some())
            .map(|c| c.area().abs()).sum::<f64>();
        if covered <= AREA_EPS
            || (parts.iter().map(|c|c.area().abs()).sum::<f64>() - cell.area().abs()).abs() > AREA_EPS
        {
            current.truncate(start);
            continue;
        }
        for piece in &mut current[start..] {
            meter.tick(2*piece.len as u64)?;
            for p in &mut piece.points[..piece.len] {
                p[0]+=origin[0];
                p[1]+=origin[1];
            }
        }
        current[slot] = current.pop().ok_or(Error::Invalid)?;
        repaired.0 += 1;
        repaired.1 += covered;
        repaired.2 += crossings;
    }
    Ok(repaired)
}

#[allow(clippy::too_many_arguments)]
fn overlay_footprint(
    ci: usize, candidates: &[GroundTriangle], current: &mut Vec<Cell>, next: &mut Vec<Cell>,
    resolve_crossings: bool, elide_hidden: bool, covered_only: bool,
    footprint: [[f64;3];3], start: usize, origin: [f64;2], meter: &mut Meter<'_>,
) -> Result<usize> {
    #[cfg(test)]
    let work_start = meter.work;
    let t = &candidates[ci];
    let height = |receiver: &GroundTriangle, p: [f64;3]| {
        plane(receiver, [p[0]+origin[0],p[1]+origin[1],p[2]])
    };
    let mut crossings = 0;
    next.clear();
    let [a, b, c] = footprint;
    let sign = cross([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]]).signum();
    if start != 0 {
        meter.tick(start as u64)?;
        next.extend_from_slice(&current[..start]);
    }
    for &cell in &current[start..] {
        let mut clipped = None;
        let mut outside = [Cell::empty(None); 3];
        let mut outside_count = 0;
        let mut relation = None;
        // The local authenticated path keeps every uncovered/unproven cut.
        // Only a source-backed current receiver may avoid irrelevant cuts.
        if elide_hidden
            && (!covered_only || cell.winner.is_some_and(|old| candidates[old].has_source()))
        {
            // An empty exact overlap contributes to neither covered nor uncovered
            // cells. Extended edge lines alone must not partition either.
            // For a covered overlap, retain the genuine prior receiver only
            // when the same lower-plane decision below proves no replacement.
            let mut overlap = cell;
            for i in 0..3 {
                if overlap.len < 3 {
                    break;
                }
                let (yes, no) = split(overlap, footprint[i], footprint[(i + 1) % 3], sign, meter)?;
                outside[outside_count] = no;
                outside_count += 1;
                overlap = yes;
            }
            meter.tick(1)?;
            let mut unchanged = overlap.len < 3;
            let mut invalid_plane = false;
            if !unchanged && let Some(old) = cell.winner {
                let mut lower = true;
                let mut higher = true;
                for &p in &overlap.points[..overlap.len] {
                    meter.tick(2)?;
                    let delta = height(t, p) - height(&candidates[old], p);
                    if !delta.is_finite() {
                        invalid_plane = true;
                        break;
                    }
                    lower &= delta <= HEIGHT_EPS;
                    higher &= delta >= -HEIGHT_EPS;
                }
                unchanged = !invalid_plane && lower;
                if !invalid_plane {
                    relation = Some((lower, higher));
                }
            }
            if !unchanged {
                // The exact same lower-plane decision already preserves the
                // whole cell regardless of overlap area. Only a potential
                // replacement needs this area calculation; no eight-op fan
                // products are executed or billed for a proven hidden face.
                meter.tick(8 * overlap.len.saturating_sub(2) as u64)?;
                unchanged = overlap.area().abs() <= AREA_EPS;
                // Preserve the original error boundary: a sub-epsilon overlap
                // never evaluated its receiver plane. A real overlap still
                // refuses the same non-finite scalar result.
                if !unchanged && invalid_plane {
                    return Err(Error::Invalid);
                }
            }
            if unchanged {
                push_fragment(next, cell, meter)?;
                continue;
            }
            clipped = Some(overlap);
        }
        // The visibility proof just performed these exact splits. Retain its
        // three outside cells and inside result instead of clipping the same
        // source footprint again. Publish them in the original split order.
        let mut inside = if let Some(overlap) = clipped {
            for &no in &outside[..outside_count] {
                push_fragment(next, no, meter)?;
            }
            overlap
        } else {
            let checkpoint=next.len();
            let mut inside = cell;
            for i in 0..3 {
                if inside.len < 3 {
                    break;
                }
                let (yes, no) = split(inside, footprint[i], footprint[(i + 1) % 3], sign, meter)?;
                push_fragment(next, no, meter)?;
                inside = yes;
            }
            // Extended lines of a disjoint receiver do not cut a footprint.
            if covered_only && cell.winner.is_none() && inside.len < 3 {
                meter.tick((next.len()-checkpoint) as u64)?;
                next.truncate(checkpoint);
                push_fragment(next, cell, meter)?;
                continue;
            }
            inside
        };
        if inside.len < 3 || inside.area().abs() <= AREA_EPS {
            continue;
        }
        if let Some(old) = inside.winner {
            let (lower, higher) = if let Some(pair) = relation {
                pair
            } else {
                let mut lower = true;
                let mut higher = true;
                for &p in &inside.points[..inside.len] {
                    meter.tick(1)?;
                    let delta = height(t, p) - height(&candidates[old], p);
                    if !delta.is_finite() {
                        return Err(Error::Invalid);
                    }
                    lower &= delta <= HEIGHT_EPS;
                    higher &= delta >= -HEIGHT_EPS;
                }
                (lower, higher)
            };
            if !lower && !higher {
                if !resolve_crossings {
                    let mut range = [f64::INFINITY, f64::NEG_INFINITY];
                    for &p in &inside.points[..inside.len] {
                        meter.tick(1)?;
                        let delta = height(t, p) - height(&candidates[old], p);
                        range[0] = range[0].min(delta);
                        range[1] = range[1].max(delta);
                    }
                    return Err(Error::AmbiguousDetail {
                        stage: "plane crossing",
                        face: 0,
                        orders: [candidates[old].order, t.order],
                        range,
                    });
                }
                // Split real final render planes at their equal-height
                // line; select the genuine visible upper plane on each side.
                let mut above = Cell::empty(Some(ci));
                let mut below = Cell::empty(Some(old));
                for i in 0..inside.len {
                    meter.tick(4)?;
                    let p = inside.points[i];
                    let q = inside.points[(i + 1) % inside.len];
                    let dp = height(t, p) - height(&candidates[old], p);
                    let dq = height(t, q) - height(&candidates[old], q);
                    if dp >= 0. {
                        above.push(p)?
                    }
                    if dp <= 0. {
                        below.push(p)?
                    }
                    if (dp < 0. && dq > 0.) || (dp > 0. && dq < 0.) {
                        let f = dp / (dp - dq);
                        let r = std::array::from_fn(|k| p[k] + (q[k] - p[k]) * f);
                        above.push(r)?;
                        below.push(r)?;
                    }
                }
                push_fragment(next, above, meter)?;
                push_fragment(next, below, meter)?;
                crossings += 1;
                continue;
            }
            if higher && !lower {
                inside.winner = Some(ci)
            }
        } else {
            inside.winner = Some(ci)
        }
        push_fragment(next, inside, meter)?;
    }
    std::mem::swap(current, next);
    #[cfg(test)]
    work_probe::add(1, work_start, meter.work);
    Ok(crossings)
}
fn footprint_area(t: [[f64; 4]; 3]) -> f64 {
    super::area(&t.map(|p| [p[0], p[2]])).abs()
}
fn finish_cells(
    current: &mut Vec<Cell>,
    input_ulp: f64,
    close_quantization: bool,
    crossings: usize,
    source_area: f64,
) -> Result<Slivers> {
    let widest = if close_quantization { 2. * input_ulp } else { (2. * input_ulp).min(1e-4) };
    finish_cells_within(current, input_ulp, widest, crossings, source_area)
}
fn finish_cells_within(
    current: &mut Vec<Cell>,
    input_ulp: f64,
    widest: f64,
    crossings: usize,
    source_area: f64,
) -> Result<Slivers> {
    let mut skipped = Slivers {
        crossings,
        ..Default::default()
    };
    for c in current.iter().filter(|c| c.winner.is_none()) {
        let point = [
            c.points[..c.len].iter().map(|p| p[0]).sum::<f64>() / c.len as f64,
            c.points[..c.len].iter().map(|p| p[1]).sum::<f64>() / c.len as f64,
        ];
        let mut rounded = [[0.; 2]; MAX_POINTS];
        for (r, p) in rounded.iter_mut().zip(&c.points[..c.len]) {
            *r = [f64::from(p[0] as f32), f64::from(p[1] as f32)];
        }
        let span = std::array::from_fn(|k| {
            c.points[..c.len]
                .iter()
                .map(|p| p[k])
                .fold(f64::NEG_INFINITY, f64::max)
                - c.points[..c.len]
                    .iter()
                    .map(|p| p[k])
                    .fold(f64::INFINITY, f64::min)
        });
        let render_area = (1..c.len - 1)
            .map(|i| super::area(&[rounded[0], rounded[i], rounded[i + 1]]).abs())
            .sum::<f64>();
        let area = c.area().abs();
        if render_area == 0. {
            skipped.collapsed += 1;
            skipped.collapsed_area += area;
            continue;
        }
        let longest = (0..c.len)
            .map(|i| {
                let a = c.points[i];
                let b = c.points[(i + 1) % c.len];
                (a[0] - b[0]).hypot(a[1] - b[1])
            })
            .fold(0., f64::max);
        let width = 2. * area / longest;
        if longest.is_finite()
            && longest > 0.
            && width.is_finite()
            && input_ulp.is_finite()
            && input_ulp > 0.
            && width <= widest
        {
            skipped.cells += 1;
            skipped.area += area;
            skipped.max_width = skipped.max_width.max(width);
            skipped.max_ulp = skipped.max_ulp.max(input_ulp);
            continue;
        }
        return Err(Error::Uncovered {
            point,
            area: c.area().abs(),
            render_area,
            span,
        });
    }
    let expected = source_area;
    let actual = current.iter().map(|c| c.area().abs()).sum::<f64>();
    if (expected - actual).abs() > 1e-9 * (1. + expected) {
        return Err(Error::AmbiguousDetail {
            stage: "cell partition area",
            face: 0,
            orders: [0, 0],
            range: [expected, actual],
        });
    }
    current.retain(|c| c.winner.is_some());
    Ok(skipped)
}
fn charge_refinish(current: &[Cell], meter: &mut Meter<'_>) -> Result<()> {
    // Reserve the repeated bounded validation traversal on the error-only
    // certificate path, including every point of the complete partition.
    for cell in current {
        meter.tick(1 + cell.len as u64 * 8)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Slivers {
    seam_cells: usize,
    seam_area: f64,
    crossings: usize,
    cells: usize,
    area: f64,
    collapsed: usize,
    collapsed_area: f64,
    max_width: f64,
    max_ulp: f64,
}
#[derive(Default)]
struct Stats {
    // Scoped to one immutable GroundIndex and its ordered receiver bank.
    last_cut: Option<[u32; 6]>,
    output_peak: usize,
    raster: Option<super::raster::Builder>,
    source_face: u32,
    // Per projection, keyed by the unique order in this immutable GroundIndex.
    // A nonzero entry certifies shader arithmetic for the entire source box.
    numeric_ulp: Vec<f64>,
    envelope: [[f32;4];3],
    output_index: Option<OutputIndex>,
    attempts: usize,
    subfaces: usize,
    max_candidates: usize,
    covered_area: f64,
    skipped: Slivers,
    rails: bool,
    streamed_faces: usize,
    streamed_candidates: usize,
    max_streamed_candidates: usize,
}
struct OutputIndex {
    slots: Vec<u32>,
    heads: usize,
    #[cfg(test)]
    lookups: usize,
}
impl OutputIndex {
    fn new(meter: &mut Meter<'_>, peak: &mut usize) -> Result<Self> {
        // Prepay one chain link per possible vertex. Initialize only the
        // bucket heads up front and append each link with its actual vertex.
        // Tail insertion preserves first-emission order even under collisions.
        let heads=meter.limits.output_vertices.next_power_of_two().min(32768);
        let capacity=heads+meter.limits.output_vertices;
        let mut slots = Vec::new();
        meter.reserve(&mut slots, capacity)?;
        *peak = (*peak).max(meter.bytes);
        meter.tick(heads as u64)?;
        slots.resize(heads, 0);
        Ok(Self {
            slots,
            heads,
            #[cfg(test)]
            lookups: 0,
        })
    }
    fn intern(
        &mut self,
        vertex: Vertex,
        vertices: &mut Vec<Vertex>,
        meter: &mut Meter<'_>,
    ) -> Result<u32> {
        meter.tick(7)?;
        #[cfg(test)]
        {
            self.lookups += 1;
        }
        let key = vertex_key(&vertex);
        let hash = projection_hash(key);
        let mut at = hash as usize & (self.heads - 1);
        loop {
            meter.tick(1)?;
            let old = self.slots[at];
            if old == 0 {
                if vertices.len() >= meter.limits.output_vertices {
                    return Err(capacity_limit("output vertices"));
                }
                let id = u32::try_from(vertices.len()).map_err(|_| Error::Limit)?;
                if self.slots.len()!=self.heads+vertices.len(){return Err(Error::Foreign);}
                meter.tick(1)?;
                self.slots.push(0);
                vertices.push(vertex);
                self.slots[at] = id.checked_add(1).ok_or(Error::Limit)?;
                return Ok(id);
            }
            let id = old - 1;
            let previous = vertices.get(id as usize).ok_or(Error::Invalid)?;
            let mut equal = true;
            for (i, &word) in key.iter().enumerate() {
                // Read and compare only up to the first unequal word. A
                // potential match still checks all four original bit patterns.
                meter.tick(1)?;
                let old_word = if i < 3 {
                    previous.position[i].to_bits()
                } else {
                    previous.alpha.to_bits()
                };
                if old_word != word {
                    equal = false;
                    break;
                }
            }
            if equal {
                return Ok(id);
            }
            at = self.heads + id as usize;
        }
    }
}
#[cfg(test)]
fn emit_cells(
    current: &[Cell],
    candidates: &[GroundTriangle],
    meter: &mut Meter<'_>,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    bounds: &mut [[f32; 3]; 2],
    output_peak: &mut usize,
) -> Result<()> {
    emit_cells_indexed(
        current,
        candidates,
        meter,
        vertices,
        indices,
        bounds,
        output_peak,
        None,
    )
}
fn projection_vertex(ground: &GroundTriangle, p: [f64; 3]) -> Result<Vertex> {
    vertex_on_plane(ground.points, p)
}
fn vertex_on_plane(surface: [[f64; 3]; 3], p: [f64; 3]) -> Result<Vertex> {
    let position = [p[0] as f32, plane_height(surface, p) as f32, p[1] as f32];
    if position.iter().any(|v| !v.is_finite()) {
        return Err(Error::Invalid);
    }
    Ok(Vertex {
        position,
        alpha: p[2] as f32,
    })
}
/// Preserve the original scalar/f32 checks on CPU coverage witnesses. The native
/// draw uses finite original receiver vertices and resolves visibility itself.
fn raster_winners(current: &[Cell], candidates: &[GroundTriangle], meter: &mut Meter<'_>) -> Result<u32> {
    let mut visible = 0u32;
    for cell in current {
        meter.tick(1)?;
        let winner = cell.winner.ok_or(Error::MissingGround)?;
        visible |= 1u32.checked_shl(winner.try_into().map_err(|_| Error::Invalid)?).ok_or(Error::Invalid)?;
        let ground = candidates.get(winner).ok_or(Error::Invalid)?;
        // Preserve the exact scalar/f32 finite checks from mesh emission.
        for &p in &cell.points[..cell.len] { meter.tick(1)?; projection_vertex(ground, p)?; }
    }
    Ok(visible)
}
#[allow(clippy::too_many_arguments)]
fn emit_cells_indexed(
    current: &[Cell],
    candidates: &[GroundTriangle],
    meter: &mut Meter<'_>,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    bounds: &mut [[f32; 3]; 2],
    output_peak: &mut usize,
    output_index: Option<&mut OutputIndex>,
) -> Result<()> {
    emit_on_planes(
        current,
        meter,
        vertices,
        indices,
        bounds,
        output_peak,
        output_index,
        |cell| Ok(candidates[cell.winner.ok_or(Error::MissingGround)?].points),
    )
}
#[allow(clippy::too_many_arguments)]
fn emit_on_planes(
    current: &[Cell],
    meter: &mut Meter<'_>,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    bounds: &mut [[f32; 3]; 2],
    output_peak: &mut usize,
    mut output_index: Option<&mut OutputIndex>,
    plane_for: impl Fn(&Cell) -> Result<[[f64; 3]; 3]>,
) -> Result<()> {
    for cell in current {
        let surface = plane_for(cell)?;
        let triangles = cell
            .len
            .checked_sub(2)
            .filter(|n| *n > 0)
            .ok_or(Error::Invalid)?;
        // Keep the original per-triangle cancellation polls while sharing the
        // stored corner words. No triangle/cancellation check is coalesced.
        for _ in 0..triangles {
            meter.tick(3)?;
        }
        if output_index.is_none()
            && vertices
                .len()
                .checked_add(cell.len)
                .is_none_or(|n| n > meter.limits.output_vertices)
        {
            return Err(capacity_limit("output vertices"));
        }
        // A cell's fan reuses its exact original corner words. Every expanded
        // triangle stays in the same order, without first storing duplicates.
        let needed = indices
            .len()
            .checked_add(triangles * 3)
            .ok_or(Error::Limit)?;
        let index_limit = meter
            .limits
            .output_vertices
            .checked_mul(3)
            .ok_or(Error::Limit)?;
        if needed > index_limit {
            return Err(capacity_limit("output indices"));
        }
        if needed > indices.capacity() {
            let old = indices.capacity() * size_of::<u32>();
            // Bounded geometric growth avoids repeatedly copying almost the
            // same long prefix. The original maximum and old/new overlap
            // payment remain unchanged; every real copied index is charged.
            let capacity = indices
                .capacity()
                .checked_mul(2)
                .ok_or(Error::Limit)?
                .max(needed)
                .min(index_limit);
            // Prepay BOTH buffers before a possible realloc/copy. Only the
            // real old buffer is released afterward; keep its actual peak.
            let peak = meter
                .bytes
                .checked_add(capacity * size_of::<u32>())
                .ok_or(Error::Limit)?;
            if peak > meter.limits.bytes {
                return Err(capacity_limit("output index overlap"));
            }
            meter.tick(indices.len() as u64)?;
            indices
                .try_reserve_exact(capacity - indices.len())
                .map_err(|_| Error::Allocation)?;
            let new = indices.capacity() * size_of::<u32>();
            let peak = meter.bytes.checked_add(new).ok_or(Error::Limit)?;
            if peak > meter.limits.bytes {
                return Err(Error::Limit);
            }
            *output_peak = (*output_peak).max(peak);
            meter.bytes = meter
                .bytes
                .checked_sub(old)
                .and_then(|b| b.checked_add(new))
                .ok_or(Error::Limit)?;
        }
        let mut corner_ids = [0u32; MAX_POINTS];
        for (corner, &p) in cell.points[..cell.len].iter().enumerate() {
            let vertex = vertex_on_plane(surface, p)?;
            let position = vertex.position;
            for k in 0..3 {
                bounds[0][k] = bounds[0][k].min(position[k]);
                bounds[1][k] = bounds[1][k].max(position[k]);
            }
            corner_ids[corner] = if let Some(index) = output_index.as_deref_mut() {
                index.intern(vertex, vertices, meter)?
            } else {
                let id = u32::try_from(vertices.len()).map_err(|_| Error::Limit)?;
                vertices.push(vertex);
                id
            };
        }
        for i in 1..cell.len - 1 {
            indices.extend_from_slice(&[corner_ids[0], corner_ids[i], corner_ids[i + 1]]);
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn project_piece(
    index: &GroundIndex<'_>,
    t: [[f64; 4]; 3],
    depth: u32,
    path: u32,
    source_neighbours: bool,
    resolve_crossings: bool,
    combined_quantization: bool,
    source_ulp: f64,
    candidates: &mut Vec<GroundTriangle>,
    winners: &mut Vec<GroundTriangle>,
    current: &mut Vec<Cell>,
    next: &mut Vec<Cell>,
    meter: &mut Meter<'_>,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    bounds: &mut [[f32; 3]; 2],
    stats: &mut Stats,
) -> Result<()> {
    meter.tick(1)?;
    stats.attempts += 1;
    if stats.attempts > 65536 {
        return Err(capacity_limit("dyadic attempts"));
    }
    #[cfg(test)]
    let query_start = meter.work;
    let query = index.query_mode_meter(t, candidates, source_neighbours, meter);
    #[cfg(test)]
    work_probe::add(0, query_start, meter.work);
    match query {
        Ok(()) => {}
        Err(Error::LocalCandidates) => {
            if depth == 8 {
                return project_streamed(
                    index,
                    t,
                    source_neighbours,
                    resolve_crossings,
                    combined_quantization,
                    source_ulp,
                    candidates,
                    winners,
                    current,
                    next,
                    meter,
                    vertices,
                    indices,
                    bounds,
                    stats,
                );
            }
            // Exact dyadic subdivision of the original source XY/alpha plane.
            let edge = (0..3)
                .max_by(|&a, &b| {
                    let len = |i: usize| {
                        (t[i][0] - t[(i + 1) % 3][0]).powi(2)
                            + (t[i][2] - t[(i + 1) % 3][2]).powi(2)
                    };
                    len(a).total_cmp(&len(b))
                })
                .ok_or(Error::Invalid)?;
            let j = (edge + 1) % 3;
            let k = (edge + 2) % 3;
            let mid = std::array::from_fn(|i| (t[edge][i] + t[j][i]) * 0.5);
            project_piece(
                index,
                [t[edge], mid, t[k]],
                depth + 1,
                path | ((edge as u32 * 2) << (3 * depth)),
                source_neighbours,
                resolve_crossings,
                combined_quantization,
                source_ulp,
                candidates,
                winners,
                current,
                next,
                meter,
                vertices,
                indices,
                bounds,
                stats,
            )?;
            return project_piece(
                index,
                [mid, t[j], t[k]],
                depth + 1,
                path | ((edge as u32 * 2 + 1) << (3 * depth)),
                source_neighbours,
                resolve_crossings,
                combined_quantization,
                source_ulp,
                candidates,
                winners,
                current,
                next,
                meter,
                vertices,
                indices,
                bounds,
                stats,
            );
        }
        Err(e) => return Err(e),
    }
    stats.subfaces += 1;
    if stats.subfaces > 32768 {
        return Err(capacity_limit("projected subfaces"));
    }
    stats.max_candidates = stats.max_candidates.max(candidates.len());
    let mut input_ulp = source_ulp;
    let mut numeric=stats.raster.is_some();
    for t in candidates.iter() {
        if !stats.numeric_ulp.is_empty() {
            meter.tick(1)?;
            let saved = stats.numeric_ulp[t.order as usize];
            if saved > 0. {
                input_ulp=input_ulp.max(saved);
                continue;
            }
        }
        let mut spacing=0_f64;
        for p in t.points {
            meter.tick(2)?;
            spacing = spacing.max(ulp(p[0] as f32)).max(ulp(p[2] as f32));
        }
        input_ulp=input_ulp.max(spacing);
        if numeric {
            let one=std::slice::from_ref(t);
            if !stats.numeric_ulp.is_empty() && raster_numeric(stats.envelope,one,meter)? {
                meter.tick(1)?;
                stats.numeric_ulp[t.order as usize]=spacing;
            } else {
                let raster=stats.raster.as_ref().ok_or(Error::Invalid)?;
                numeric=raster_numeric(raster.sources[stats.source_face as usize],one,meter)?;
            }
        }
    }
    let raster_proof = if numeric {
        raster_finite_coverage(t,candidates,current,next,input_ulp,combined_quantization,meter)?
    } else { None };
    // A non-collapsed gap needs the full receiver proof before charging
    // it against the global quantization limit.
    let raster_proof = raster_proof.filter(|s| s.cells == 0);
    let raster_direct = raster_proof.is_some();
    let projected = if let Some(proof) = raster_proof { Ok(proof) } else { cells_with_source(
        t, candidates, current, next, input_ulp, resolve_crossings, combined_quantization,
        &|t| index.source(t), Some((index, &mut stats.last_cut)), meter,
    ) };
    if !source_neighbours && matches!(projected, Err(Error::Uncovered { .. })) {
        // Most faces need only final-render intersections. An unsupported
        // footprint additionally needs pre-cast neighbors for exact seam proof.
        // Retry before emission; all prior query/overlay work remains charged.
        return project_piece(
            index,
            t,
            depth,
            path,
            true,
            resolve_crossings,
            combined_quantization,
            source_ulp,
            candidates,
            winners,
            current,
            next,
            meter,
            vertices,
            indices,
            bounds,
            stats,
        );
    }
    let projected = match projected {
        // A failed attempt leaves its whole partition behind. The lost area still
        // counts against the limit for all the rails of the square.
        Err(Error::Uncovered { .. }) if stats.rails => {
            charge_refinish(current, meter)?;
            finish_cells_within(current, input_ulp, RAIL_HAIRLINE, 0, footprint_area(t))
        }
        other => other,
    };
    let skipped = projected.inspect_err(|_e| {
        #[cfg(test)]
        diagnose(index, t, current, *_e);
    })?;
    stats.skipped.crossings += skipped.crossings;
    stats.skipped.seam_cells += skipped.seam_cells;
    stats.skipped.seam_area += skipped.seam_area;
    stats.skipped.cells += skipped.cells;
    stats.skipped.area += skipped.area;
    stats.skipped.collapsed += skipped.collapsed;
    stats.skipped.collapsed_area += skipped.collapsed_area;
    stats.skipped.max_width = stats.skipped.max_width.max(skipped.max_width);
    stats.skipped.max_ulp = stats.skipped.max_ulp.max(skipped.max_ulp);
    stats.covered_area += current.iter().map(|c| c.area().abs()).sum::<f64>();
    if raster_direct && let Some(raster) = stats.raster.as_mut() {
        raster_winners(current, candidates, meter)?;
        if current.is_empty() { return Ok(()); }
        // Every actual receiver remains available for highest-plane selection
        // in the native draw; CPU coverage witnesses are not visibility masks.
        let visible = ((1u64 << candidates.len()) - 1) as u32;
        return raster.record(stats.source_face, path | (depth << 24), t, candidates, visible, meter, &mut stats.output_peak);
    }

    #[cfg(test)]
    let emit_start = meter.work;
    let emitted = emit_cells_indexed(
        current,
        candidates,
        meter,
        vertices,
        indices,
        bounds,
        &mut stats.output_peak,
        stats.output_index.as_mut(),
    );
    #[cfg(test)]
    work_probe::add(7, emit_start, meter.work);
    emitted?;
    Ok(())
}
// The existing64KiB stack reservation also covers this overflow-only stamp
// array and the live clipping records; no extra uncharged scratch allocation.
const _: () = assert!(
    std::mem::size_of::<[usize; MAX_CELLS + 1]>()
        + 9 * std::mem::size_of::<Cell>()
        + std::mem::size_of::<[(u8, u8); 96]>()
        + std::mem::size_of::<Option<source_seam::Cache>>()
        + 3 * std::mem::size_of::<GroundTriangle>()
        < STACK_ALLOWANCE / 2
);
fn winner_slot(
    source_neighbours: bool,
    current: &[Cell],
    stamps: &mut [usize; MAX_CELLS + 1],
    serial: usize,
    meter: &mut Meter<'_>,
) -> Result<usize> {
    // A clipped triangle can lose its final-f32 overlay and still own the
    // exact pre-cast boundary needed by a neighbour (52_61 Custom rail).
    // Keep retry candidates in query order in the existing paid slots.
    // Once full, recycle only unreferenced slots and still visit every face.
    if source_neighbours && (1..=stamps.len()).contains(&serial) {
        meter.tick(1)?;
        return Ok(serial - 1);
    }
    for cell in current {
        meter.tick(1)?;
        if let Some(winner) = cell.winner {
            stamps[winner] = serial;
        }
    }
    for (i, stamp) in stamps.iter().enumerate() {
        meter.tick(1)?;
        if *stamp != serial {
            return Ok(i);
        }
    }
    Err(Error::Invalid)
}
#[allow(clippy::too_many_arguments)]
fn project_streamed(
    index: &GroundIndex<'_>,
    source: [[f64; 4]; 3],
    source_neighbours: bool,
    resolve_crossings: bool,
    close_quantization: bool,
    source_ulp: f64,
    candidates: &mut Vec<GroundTriangle>,
    winners: &mut Vec<GroundTriangle>,
    current: &mut Vec<Cell>,
    next: &mut Vec<Cell>,
    meter: &mut Meter<'_>,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    bounds: &mut [[f32; 3]; 2],
    stats: &mut Stats,
) -> Result<()> {
    const WINNERS: usize = MAX_CELLS + 1;
    current.clear();
    let mut first = Cell::empty(None);
    for p in source {
        first.push([p[0], p[2], p[3]])?;
    }
    push(current, first)?;
    // These are scratch slot stamps, not new surface owners. A slot can only
    // be reused once no current cell references it. No unset slot is queried.
    let mut stamps = [0_usize; WINNERS];
    let mut serial = 0_usize;
    let mut filled = 0;
    let mut after = None;
    let mut count = 0_usize;
    let mut crossings = 0;
    let mut input_ulp = source_ulp;
    loop {
        #[cfg(test)]
        let query_start = meter.work;
        let query =
            index.query_page_mode_meter(source, after, candidates, source_neighbours, meter);
        #[cfg(test)]
        work_probe::add(6, query_start, meter.work);
        let more = query?;
        if more && candidates.is_empty() {
            return Err(Error::Invalid);
        }
        if winners.is_empty() {
            let seed = *candidates.first().ok_or(Error::MissingGround)?;
            meter.reserve(winners, WINNERS)?;
            meter.tick(WINNERS as u64 * 10)?;
            winners.resize(WINNERS, seed);
        }
        stats.max_candidates = stats.max_candidates.max(candidates.len());
        for candidate in candidates.iter() {
            serial = serial.checked_add(1).ok_or(Error::Limit)?;
            count += 1;
            #[cfg(test)]
            let slot_start = meter.work;
            let slot = winner_slot(source_neighbours, current, &mut stamps, serial, meter);
            #[cfg(test)]
            work_probe::add(5, slot_start, meter.work);
            let slot = slot?;
            meter.tick(10)?;
            winners[slot] = *candidate;
            filled = filled.max(slot + 1);
            for p in candidate.points {
                meter.tick(2)?;
                input_ulp = input_ulp.max(ulp(p[0] as f32)).max(ulp(p[2] as f32));
            }
            crossings += overlay_candidate(
                slot,
                winners,
                current,
                next,
                resolve_crossings,
                true,
                false,
                meter,
            )?;
        }
        after = candidates.last().map(|t| t.order);
        if !more {
            break;
        }
    }
    stats.subfaces += 1;
    if stats.subfaces > 32768 {
        return Err(capacity_limit("projected subfaces"));
    }
    // First-free allocation and sequential retry both fill a contiguous
    // prefix. The tail may contain unrelated faces from a previous piece.
    let receivers = &winners[..filled];
    let mut seam_cache = None;
    let mut edges =
        source_seam::Cache::for_uncovered(current, &mut seam_cache, receivers.len(), meter)?;
    let mut seams = match edges.as_mut() {
        Some(edges) => source_seam::repair(current, receivers, &|t| index.source(t), edges, meter)?,
        None => (0, 0.),
    };
    if source_neighbours && edges.is_some() {
        let (cells,area,extra)=restore_source_coverage(current,next,receivers,index,resolve_crossings,true,meter)?;
        seams.0+=cells;
        seams.1+=area;
        crossings+=extra;
    }
    let finished = finish_cells(
        current,
        input_ulp,
        close_quantization,
        crossings,
        first.area().abs(),
    );
    let skipped = match finished {
        Err(Error::Uncovered { .. }) => {
            let edges = edges.as_mut().ok_or(Error::Invalid)?;
            let union = source_seam::repair_union(
                current,
                next,
                receivers,
                &|t| index.source(t),
                edges,
                meter,
            )?;
            seams.0 += union.0;
            seams.1 += union.1;
            let steps = source_seam::repair_steps(current, receivers, index, edges, meter)?;
            seams.0 += steps.0;
            seams.1 += steps.1;
            charge_refinish(current, meter)?;
            let finished = finish_cells(
                current,
                input_ulp,
                close_quantization,
                crossings,
                first.area().abs(),
            );
            if matches!(finished, Err(Error::Uncovered { .. })) {
                let refined =
                    source_seam::repair_refined_steps(current, receivers, index, edges, meter)?;
                seams.0 += refined.0;
                seams.1 += refined.1;
                let union = source_seam::repair_refined_union(
                    current,
                    next,
                    receivers,
                    &|t| index.source(t),
                    index,
                    edges,
                    meter,
                )?;
                seams.0 += union.0;
                seams.1 += union.1;
                charge_refinish(current, meter)?;
                finish_cells(
                    current,
                    input_ulp,
                    close_quantization,
                    crossings,
                    first.area().abs(),
                )
            } else {
                finished
            }
        }
        other => other,
    };
    if !source_neighbours && matches!(skipped, Err(Error::Uncovered { .. })) {
        return project_streamed(
            index,
            source,
            true,
            resolve_crossings,
            close_quantization,
            source_ulp,
            candidates,
            winners,
            current,
            next,
            meter,
            vertices,
            indices,
            bounds,
            stats,
        );
    }
    let skipped = skipped.inspect_err(|_e| {
        #[cfg(test)]
        diagnose(index, source, current, *_e);
    })?;
    stats.skipped.seam_cells += seams.0;
    stats.skipped.seam_area += seams.1;
    stats.streamed_faces += 1;
    stats.streamed_candidates += count;
    stats.max_streamed_candidates = stats.max_streamed_candidates.max(count);
    stats.skipped.crossings += skipped.crossings;
    stats.skipped.cells += skipped.cells;
    stats.skipped.area += skipped.area;
    stats.skipped.collapsed += skipped.collapsed;
    stats.skipped.collapsed_area += skipped.collapsed_area;
    stats.skipped.max_width = stats.skipped.max_width.max(skipped.max_width);
    stats.skipped.max_ulp = stats.skipped.max_ulp.max(skipped.max_ulp);
    stats.covered_area += current.iter().map(|c| c.area().abs()).sum::<f64>();
    #[cfg(test)]
    let emit_start = meter.work;
    let emitted = emit_cells_indexed(
        current,
        winners,
        meter,
        vertices,
        indices,
        bounds,
        &mut stats.output_peak,
        stats.output_index.as_mut(),
    );
    #[cfg(test)]
    work_probe::add(7, emit_start, meter.work);
    emitted
}
/// All-or-none output: callers publish only this successful whole receipt.
pub fn prepare(
    source: &Source, owners: &[Ground], limits: Limits, cancelled: &dyn Fn() -> bool,
) -> Result<Prepared> {
    let (prepared, _) = prepare_internal(source, owners, limits, &cancelled, false, None)?;
    if source.tram.is_none() {
        prepared.fit_retained(limits, source.retained_bytes(), &cancelled)
    } else {
        Ok(prepared)
    }
}
/// The most corners that one piece of shade at a wall may come to. Where the map has a pavement
/// of hundreds of slivers, a few square metres of shade would otherwise fill the whole tile's
/// allowance, and the game would show every front of the tile flat for want of its shade.
const FACE_VERTICES: usize = 4096;
/// A piece of shade that can't be laid on the ground is left out by itself.
/// Keep the same index and clipping cursor across yields. The final compact
/// copy shares the meter and is optional when it would exceed the work cap.
pub fn prepare_shade_sliced(
    source:&Source, owners:&[Ground], cancelled:&dyn Fn()->bool, suspend:&dyn Fn(u64),
) -> Result<Prepared> {
    use super::slices::{Control,Slices,MAX_SLICES,SLICE_WORK};
    if source.tram.is_some() { return Err(Error::Invalid); }
    let slices=Slices::new(cancelled,suspend);
    let limits=Limits::default();
    slices.charge(source.work,source.work,limits.work)?;
    let (prepared,_)=prepare_internal(source,owners,limits,&slices,false,Some(FACE_VERTICES))?;
    let output=prepared.fit_retained(
        Limits{work:SLICE_WORK*MAX_SLICES,..limits},source.retained_bytes(),&slices
    )?;
    if output.work!=slices.paid() { return Err(Error::Invalid); }
    Ok(output)
}
/// Complete CPU coverage/seam proof with separate native visibility inputs. Renderer integration
/// and actual picture qualification are required before a native caller uses it.
pub fn prepare_raster(
    source: &Source, owners: &[Ground], limits: Limits, retained_limit: usize, cancelled: &dyn Fn() -> bool,
) -> Result<super::raster::RasterProjection> {
    raster_with_control(source,owners,limits,retained_limit,&cancelled)
}
/// Native blocking worker. Each cooperative yield preserves its exact
/// continuation and all real owner loans. Ordinary callers keep fixed limits.
pub fn prepare_tram_sliced(
    source:&Source,owners:&[Ground],retained_limit:usize,
    cancelled:&dyn Fn()->bool,suspend:&dyn Fn(u64),
)->Result<super::raster::RasterProjection>{
    use super::slices::{Control,Slices};
    let slices=Slices::new(cancelled,suspend);
    let limits=Limits::default();
    slices.charge(source.work,source.work,limits.work)?;
    let result=raster_with_control(source,owners,limits,retained_limit,&slices)?;
    if result.metrics().work!=slices.paid(){return Err(Error::Invalid);}
    Ok(result)
}
fn raster_with_control(
    source:&Source,owners:&[Ground],limits:Limits,retained_limit:usize,cancelled:&dyn super::slices::Control,
)->Result<super::raster::RasterProjection>{
    if source.tram.is_none() || retained_limit > limits.bytes { return Err(Error::Invalid); }
    if owners.iter().any(|o| !o.has_source_producer()) { return Err(Error::Foreign); }
    let (patches, builder) = prepare_internal(source, owners, limits, cancelled, true, None)?;
    builder.ok_or(Error::Invalid)?.finish(patches, limits, source.retained_bytes(), retained_limit, cancelled)
}
fn prepare_internal(
    source: &Source,
    owners: &[Ground],
    limits: Limits,
    cancelled: &dyn super::slices::Control,
    raster_requested: bool,
    per_face: Option<usize>,
) -> Result<(Prepared, Option<super::raster::Builder>)> {
    #[cfg(test)]
    work_probe::reset();
    limits.validate()?;
    // Every GroundIndex candidate is authentic visible ground_level0. Legacy
    // facade shade can cross the same base/overlay planes as close/tram shade;
    // split their exact equal-height line and keep the real visible upper plane.
    // Other levels never enter this index; no height epsilon or area guard moves.
    let close_projection = source
        .close
        .as_ref()
        .and_then(|b| b.upgrade())
        .is_some_and(|b| !b.is_empty());
    let bounded_projection = source.tram.is_some() || close_projection;
    let mut meter = Meter {
        limits,
        work: source.work,
        bytes: size_of::<Prepared>() + source.retained_bytes() + STACK_ALLOWANCE,
        cancelled,
    };
    if owners.len() != source.needed.len()
        || source
            .needed
            .iter()
            .any(|id| !owners.iter().any(|o| o.ticket.tile == *id))
        || owners.iter().any(|o| {
            !source
                .index
                .ptr_eq(&std::sync::Arc::downgrade(&o.world.index))
        })
    {
        return Err(Error::Foreign);
    }
    if source.needed.is_empty() {
        return Ok((Prepared {
            vertices: Vec::new(),
            indices: Vec::new(),
            unique_vertices: true,
            bounds: None,
            source_triangles: source.triangles.len(),
            ground_triangles: 0,
            work: meter.work,
            preparation_bytes: meter.bytes,
            max_candidates: 0,
            subfaces: 0,
            source_area: 0.,
            covered_area: 0.,
            quantized_cells: 0,
            quantized_area: 0.,
            collapsed_cells: 0,
            collapsed_area: 0.,
            max_quantized_width: 0.,
            max_quantized_ulp: 0.,
            plane_crossings: 0,
            streamed_faces: 0,
            streamed_candidates: 0,
            max_streamed_candidates: 0,
            source_seam_cells: 0,
            source_seam_area: 0.,
        }, if raster_requested { Some(super::raster::Builder::new(source, &mut meter, &mut 0)?) } else { None }));
    }
    let mut vertices = Vec::new();
    meter.reserve(&mut vertices, limits.output_vertices)?;
    let mut indices = Vec::new();
    meter.reserve(&mut indices, limits.output_vertices)?;
    let mut current = Vec::new();
    meter.reserve(&mut current, MAX_CELLS)?;
    let mut next = Vec::new();
    meter.reserve(&mut next, MAX_CELLS)?;
    let mut winners = Vec::new();
    let mut candidates = Vec::new();
    meter.reserve(&mut candidates, limits.local_candidates)?;
    let mut index_limits = limits;
    index_limits.bytes = limits.bytes.checked_sub(meter.bytes).ok_or(Error::Limit)?;
    let source_bounds = if bounded_projection {
        let mut b = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for t in &source.triangles {
            meter.tick(3)?;
            for p in t {
                b[0] = b[0].min(p[0]);
                b[1] = b[1].min(p[2]);
                b[2] = b[2].max(p[0]);
                b[3] = b[3].max(p[2]);
            }
        }
        Some([
            b[0].next_down(),
            b[1].next_down(),
            b[2].next_up(),
            b[3].next_up(),
        ])
    } else {
        None
    };
    let index = GroundIndex::prepare_in_bounds_mode(
        owners,
        index_limits,
        cancelled,
        source_bounds,
        source.tram.map(|_| source.triangles.as_slice()),
        raster_requested,
    )
    .map_err(|e| {
        if e == Error::Limit {
            Error::ProjectionLimit {
                stage: "ground index",
                work: meter.work,
                bytes: meter.bytes,
                face: 0,
            }
        } else {
            e
        }
    })?;
    let preparation_peak = meter.bytes + index.preparation_bytes();
    meter.bytes += index.retained_bytes();
    meter.merge(index.work())?;
    let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    let mut count = 0;
    let mut stats = Stats { rails: source.tram == Some(crate::static_tram::Kind::Rail), ..Default::default() };
    if source.tram.is_some() {
        // The rail consumer requires compact retained output. Share exact final
        // words during emission so temporary duplicate corners cannot exhaust
        // the stored-vertex cap before lossless finalization can run.
        stats.output_index = Some(OutputIndex::new(&mut meter, &mut stats.output_peak)?);
        // Full CPU projections store every triangle here. Raster projections
        // use this buffer only for seam patches. Growing it to the full CPU
        // bound up front would displace live receivers at Motol depot.
        // emit_cells_indexed still charges both buffers if patches grow.
        let capacity = limits.output_vertices.checked_mul(3).ok_or(Error::Limit)?;
        if !raster_requested && meter.bytes.checked_add(capacity * size_of::<u32>())
            .is_some_and(|bytes| bytes <= limits.bytes)
        {
            let mut next = Vec::new();
            meter.reserve(&mut next, capacity)?;
            stats.output_peak = stats.output_peak.max(meter.bytes);
            let old = std::mem::replace(&mut indices, next);
            let old_bytes = old.capacity() * size_of::<u32>();
            drop(old);
            meter.bytes = meter.bytes.checked_sub(old_bytes).ok_or(Error::Invalid)?;
        }
    }
    if raster_requested {
        stats.raster = Some(super::raster::Builder::for_bank(source,index.triangles(), &mut meter, &mut stats.output_peak)?);
        if let Some([x,z,r,s])=source_bounds && source.tram.is_some() && source.triangles.len()>=1024
            && index.triangles()*size_of::<f64>() <= meter.limits.bytes.saturating_sub(meter.bytes)/8 {
            stats.envelope=[[x,0.,z,0.],[r,0.,s,0.],[x,0.,s,0.]];
            meter.reserve(&mut stats.numeric_ulp,index.triangles())?;
            meter.tick(index.triangles() as u64)?;
            stats.numeric_ulp.resize(index.triangles(),0.);
            stats.output_peak=stats.output_peak.max(meter.bytes);
        }
    }
    let rail_domain = if source.tram == Some(crate::static_tram::Kind::Rail) {
        let map = source.index.upgrade().ok_or(Error::Foreign)?;
        map.countryside.is_none().then_some([
            -map.origin[0],
            map.origin[1] - map.size[1],
            map.size[0] - map.origin[0],
            map.origin[1],
        ])
    } else {
        None
    };
    // A diagnostic replay may report several failing faces in one run.
    // Keep the first uncovered piece and never publish a partial raster.
    #[cfg(test)]
    let mut failures = (0usize, None);
    let mut source_area = 0.;
    for &t in &source.triangles {
        meter.tick(1)?;
        stats.source_face = count as u32;
        count += 1;
        if count > limits.source_triangles {
            return Err(Error::Limit);
        }
        if t.iter().flatten().any(|v| !v.is_finite())
            || t.iter().any(|v| !(0. ..=1.).contains(&v[3]))
        {
            return Err(Error::Invalid);
        }
        let before = (vertices.len(), indices.len(), bounds, stats.covered_area, stats.skipped, source_area);
        if let Some(most) = per_face {
            meter.limits.output_vertices = limits.output_vertices.min(before.0 + most);
        }
        let flat = t.map(|p| [f64::from(p[0]), f64::from(p[2])]);
        source_area += super::area(&flat).abs();
        let triangle = t.map(|p| p.map(f64::from));
        let mut interior = Cell::empty(None);
        let mut edge = false;
        if let Some([west, north, east, south]) = rail_domain
            && flat
                .iter()
                .any(|&[x, z]| x < west || x > east || z < north || z > south)
            && super::area(&flat).abs() >= AREA_EPS
        {
            // The final finite-map rail ribbon can overhang the last terrain
            // triangle. Preserve its authored plane and scalar outside only.
            // Every interior piece still goes through the real receiver proof.
            edge = true;
            for [x, _, z, a] in triangle {
                interior.push([x, z, a])?;
            }
            let corners = [
                [west, 0., north],
                [east, 0., north],
                [east, 0., south],
                [west, 0., south],
            ];
            for i in 0..4 {
                let (inside, outside) =
                    split(interior, corners[i], corners[(i + 1) % 4], 1., &mut meter)?;
                interior = inside;
                if outside.area().abs() > 0. {
                    emit_on_planes(
                        &[outside],
                        &mut meter,
                        &mut vertices,
                        &mut indices,
                        &mut bounds,
                        &mut stats.output_peak,
                        stats.output_index.as_mut(),
                        |_| Ok(triangle.map(|[x, y, z, _]| [x, y, z])),
                    )?;
                    stats.covered_area += outside.area().abs();
                }
            }
        }
        // A clipped fan has no dyadic path in the original GPU triangle.
        // Emit those few faces through the paid indexed patch path instead.
        let saved_raster = if edge { stats.raster.take() } else { None };
        let pieces = if edge {
            interior.len.saturating_sub(2)
        } else {
            1
        };
        for part in 0..pieces {
            let piece = if edge {
                let surface = triangle.map(|[x, y, z, _]| [x, y, z]);
                [0, part + 1, part + 2].map(|i| {
                    let p = interior.points[i];
                    [p[0], plane_height(surface, p), p[1], p[2]]
                })
            } else {
                triangle
            };
            let projected = project_piece(
                &index,
                piece,
                0,
                0,
                false,
                true,
                close_projection,
                t.iter()
                    .flat_map(|p| [p[0], p[2]])
                    .map(ulp)
                    .fold(0., f64::max),
                &mut candidates,
                &mut winners,
                &mut current,
                &mut next,
                &mut meter,
                &mut vertices,
                &mut indices,
                &mut bounds,
                &mut stats,
            )
            .map_err(|e| {
                #[cfg(test)]
                work_probe::report(index.work(), meter.work);
                #[cfg(test)]
                if std::env::var_os("SOP_RAIL_INDEX_PROBE").is_some() {
                    eprintln!("PROJECTION_OUTPUT attempts={} subfaces={} lookups={} unique={} indices={} max_candidates={}",stats.attempts,stats.subfaces,stats.output_index.as_ref().map_or(0,|i|i.lookups),vertices.len(),indices.len(),stats.max_candidates);
                }
                if let Error::AmbiguousDetail {
                    stage,
                    orders,
                    range,
                    ..
                } = e
                {
                    return Error::AmbiguousDetail {
                        stage,
                        face: count,
                        orders,
                        range,
                    };
                }
                if let Error::ProjectionLimit { stage, .. } = e {
                    return Error::ProjectionLimit {
                        stage,
                        work: meter.work,
                        bytes: meter.bytes,
                        face: count,
                    };
                }
                if e == Error::Limit {
                    Error::ProjectionLimit {
                        stage: if meter.work > meter.limits.work {
                            "projection work"
                        } else {
                            "project face"
                        },
                        work: meter.work,
                        bytes: meter.bytes,
                        face: count,
                    }
                } else {
                    e
                }
            });
            #[cfg(test)]
            if matches!(projected, Err(Error::Uncovered { .. })) && raster_requested
                && std::env::var_os("SOP_TRAM_PROOF_DIAG").is_some()
            {
                failures.0 += 1;
                failures.1.get_or_insert_with(|| projected.unwrap_err());
                if failures.0 >= 16 { return Err(failures.1.unwrap()); }
                continue;
            }
            match projected {
                Err(
                    Error::ProjectionLimit { stage: "output vertices" | "output indices", .. }
                    | Error::AmbiguousDetail { .. }
                    | Error::Ambiguous
                    | Error::Uncovered { .. },
                ) if per_face.is_some() => {
                    vertices.truncate(before.0);
                    indices.truncate(before.1);
                    (bounds, stats.covered_area, stats.skipped, source_area) = (before.2, before.3, before.4, before.5);
                }
                other => other?,
            }
        }
        if edge {
            stats.raster = saved_raster;
        }
        if let Some(raster) = &stats.raster {
            raster.check_output(vertices.len(), indices.len(), limits)?;
        }
    }
    #[cfg(test)]
    if let Some(error) = failures.1 { return Err(error); }
    if (source_area - stats.covered_area - stats.skipped.area - stats.skipped.collapsed_area).abs()
        > 1e-9 * (1. + source_area)
    {
        return Err(Error::AmbiguousDetail {
            stage: "whole projected area",
            face: count,
            orders: [0, 0],
            range: [
                source_area,
                stats.covered_area + stats.skipped.area + stats.skipped.collapsed_area,
            ],
        });
    }
    if per_face.is_none() && stats.skipped.area > source_area * 1e-5 {
        return Err(Error::AmbiguousDetail {
            stage: "quantized area fraction",
            face: count,
            orders: [0, 0],
            range: [source_area * 1e-5, stats.skipped.area],
        });
    }
    let bounds = (!vertices.is_empty()).then_some(bounds);
    let unique_vertices = stats.output_index.is_some();
    if let Some(output_index) = stats.output_index.take() {
        let bytes = output_index.slots.capacity() * size_of::<u32>();
        drop(output_index);
        meter.bytes = meter.bytes.checked_sub(bytes).ok_or(Error::Invalid)?;
    }
    #[cfg(test)]
    work_probe::report(index.work(), meter.work);
    Ok((Prepared {
        vertices,
        indices,
        unique_vertices,
        bounds,
        source_triangles: count,
        ground_triangles: index.triangles(),
        work: meter.work,
        preparation_bytes: meter.bytes.max(preparation_peak).max(stats.output_peak),
        max_candidates: stats.max_candidates,
        subfaces: stats.subfaces,
        source_area,
        covered_area: stats.covered_area,
        quantized_cells: stats.skipped.cells,
        quantized_area: stats.skipped.area,
        collapsed_cells: stats.skipped.collapsed,
        collapsed_area: stats.skipped.collapsed_area,
        max_quantized_width: stats.skipped.max_width,
        max_quantized_ulp: stats.skipped.max_ulp,
        plane_crossings: stats.skipped.crossings,
        streamed_faces: stats.streamed_faces,
        streamed_candidates: stats.streamed_candidates,
        max_streamed_candidates: stats.max_streamed_candidates,
        source_seam_cells: stats.skipped.seam_cells,
        source_seam_area: stats.skipped.seam_area,
    }, stats.raster))
}
#[cfg(test)]
pub(super) fn retention_fixture(vertices: Vec<Vertex>, indices: Vec<u32>) -> Prepared {
    Prepared { vertices, indices, bounds: Some([[42.; 3]; 2]), work: 37, ..Prepared::default() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_convex_fragments_preserve_fan_and_charge_capacity() {
        let mut meter = Meter { limits: Limits::default(), work: 0, bytes: 0, cancelled: &|| false };
        let mut c = Cell::empty(Some(7));
        for i in 0..MAX_POINTS {
            let t = i as f64 * std::f64::consts::TAU / MAX_POINTS as f64;
            c.push([t.cos(), t.sin(), 0.5 + 0.1 * t.cos()]).unwrap();
        }
        let mut out = Vec::with_capacity(MAX_CELLS);
        push_fragment(&mut out, c, &mut meter).unwrap();
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|v| v.winner == c.winner && v.len <= MAX_POINTS - 4));
        let fan = |v: &Cell| (1..v.len-1).map(|i|
            [v.points[0], v.points[i], v.points[i+1]]).collect::<Vec<_>>();
        assert_eq!(out.iter().flat_map(fan).collect::<Vec<_>>(), fan(&c));
        assert!(meter.work > 0);
        out.resize(MAX_CELLS - 1, Cell::empty(None));
        assert!(push_fragment(&mut out, c, &mut meter).is_err());
        assert_eq!(out.len(), MAX_CELLS - 1);
    }
    #[test]
    fn rails_lose_only_a_hairline() {
        // A gap ten centimetres long: 0.4 mm wide passes for rails alone, 0.6 mm never.
        for (width, passes) in [(4e-4, true), (6e-4, false)] {
            let mut gap = Cell::empty(None);
            for p in [[0., 0.], [0.1, 0.], [0.05, width]] { gap.push([p[0], p[1], 0.5]).unwrap(); }
            let area = gap.area().abs();
            assert!(matches!(finish_cells(&mut vec![gap], 1e-3, false, 0, area), Err(Error::Uncovered { .. })));
            let last = finish_cells_within(&mut vec![gap], 1e-3, RAIL_HAIRLINE, 0, area);
            assert_eq!(last.is_ok_and(|s| s.cells == 1 && s.area == area), passes);
        }
    }
    #[test]
    fn crowded_corners_leave_room_for_more_cuts() {
        let fragment = |points: &[[f64; 2]]| {
            let mut meter = Meter { limits: Limits::default(), work: 0, bytes: 0, cancelled: &|| false };
            let mut c = Cell::empty(Some(7));
            for p in points { c.push([p[0], p[1], 0.5]).unwrap(); }
            let mut out = Vec::with_capacity(MAX_CELLS);
            push_fragment(&mut out, c, &mut meter).unwrap();
            let area = out.iter().map(|c| c.area().abs()).sum::<f64>();
            assert!((area - c.area().abs()).abs() < 1e-12, "{area} {}", c.area());
            assert!(out.iter().all(|v| v.winner == c.winner && v.len <= MAX_POINTS - 4));
            out.len()
        };
        // Square 55_53, beside the tracks: one corner of a triangle fourteen times.
        let mut copies = vec![[0.0697, 0.0495], [0.0783, 0.0532]];
        copies.extend((0..14).map(|i| [i as f64 * 7e-13, i as f64 * 5e-13]));
        assert_eq!(fragment(&copies), 1);
        // The same copies as part of a larger outline.
        let mut crowded = vec![[0., 0.]];
        crowded.extend((0..12).map(|i| [1. + i as f64 * 1e-15, i as f64 * 1e-15]));
        crowded.extend([[1., 1.], [0.5, 1.5], [0., 1.]]);
        assert!(fragment(&crowded) >= 1);
    }
    fn compact_fixture(vertices: Vec<Vertex>, indices: Vec<u32>) -> Prepared {
        Prepared {
            vertices,
            indices,
            bounds: Some([[42.; 3]; 2]),
            work: 37,
            ..Prepared::default()
        }
    }
    fn expanded_words(p: &Prepared) -> Vec<[u32; 4]> {
        p.indices
            .iter()
            .map(|&i| {
                let v = p.vertices[i as usize];
                [
                    v.position[0].to_bits(),
                    v.position[1].to_bits(),
                    v.position[2].to_bits(),
                    v.alpha.to_bits(),
                ]
            })
            .collect()
    }
    #[test]
    fn contact_storage_preserves_words_and_pays_for_both_buffers() {
        let fixture = || {
            let mut v = Vec::with_capacity(256);
            v.extend([Vertex { position: [-0., 1., 2.], alpha: 0.5 }; 3]);
            let mut i = Vec::with_capacity(256);
            i.extend([2, 1, 0]);
            compact_fixture(v, i)
        };
        let old = fixture().retained_bytes();
        let expected = STACK_ALLOWANCE + 17 + old + 60;
        let limits = Limits { bytes: expected, work: 43, ..Limits::default() };
        let p = fixture().fit_retained(limits, 17, &|| false).unwrap();
        assert_eq!(p.retained_bytes(), size_of::<Prepared>() + 60);
        assert_eq!((p.work, p.preparation_bytes), (43, expected));
        assert_eq!(p.indices(), &[2, 1, 0]);
        assert_eq!(expanded_words(&p), expanded_words(&fixture()));
        assert_eq!(p.bounds(), fixture().bounds());
        for limited in [Limits { bytes: expected - 1, ..limits }, Limits { work: 42, ..limits }] {
            let original = fixture().fit_retained(limited, 17, &|| false).unwrap();
            assert_eq!((original.retained_bytes(), original.work), (old, 37));
        }
        assert!(matches!(fixture().fit_retained(limits, 17, &|| true), Err(Error::Cancelled)));
    }
    #[test]
    fn spatial_emission_collisions_keep_height_alpha_and_bounded_refusal() {
        let limits = Limits {
            output_vertices: 64,
            ..Limits::default()
        };
        let mut vertices = Vec::with_capacity(64);
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: 64 * size_of::<Vertex>(),
            cancelled: &|| false,
        };
        let mut peak = meter.bytes;
        let mut table = OutputIndex::new(&mut meter, &mut peak).unwrap();
        let words = (0..64u32)
            .map(|i| Vertex {
                position: [4096., (i % 2) as f32, -2048.],
                alpha: f32::from_bits(0x3f000000 + i),
            })
            .collect::<Vec<_>>();
        assert!(
            words
                .iter()
                .all(|v| projection_hash(vertex_key(v)) == projection_hash(vertex_key(&words[0])))
        );
        for _ in 0..2 {
            for (i, &v) in words.iter().enumerate() {
                assert_eq!(
                    table.intern(v, &mut vertices, &mut meter).unwrap(),
                    i as u32
                );
            }
        }
        assert_eq!(
            vertices.iter().map(vertex_key).collect::<Vec<_>>(),
            words.iter().map(vertex_key).collect::<Vec<_>>()
        );
        let calls = std::cell::Cell::new(0);
        let cancel = || {
            calls.set(calls.get() + 1);
            calls.get() == 50
        };
        meter.cancelled = &cancel;
        assert_eq!(
            table.intern(words[63], &mut vertices, &mut meter),
            Err(Error::Cancelled)
        );
        assert_eq!(calls.get(), 50);
        assert_eq!(vertices.len(), 64);
        meter.cancelled = &|| false;
        meter.limits.work = meter.work;
        assert_eq!(
            table.intern(words[0], &mut vertices, &mut meter),
            Err(Error::Limit)
        );
    }
    #[test]
    fn emission_shares_exact_words_and_finalization_keeps_all_guards() {
        let limits = Limits {
            output_vertices: 4,
            ..Limits::default()
        };
        let a = Vertex {
            position: [0., 1., -0.],
            alpha: 0.,
        };
        let b = Vertex {
            position: [-0., 1., 0.],
            alpha: 0.,
        };
        let c = Vertex { alpha: -0., ..a };
        let d = Vertex { alpha: 1., ..a };
        let words = [a, b, a, c, d, a];
        let mut vertices = Vec::with_capacity(4);
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: 4 * size_of::<Vertex>(),
            cancelled: &|| false,
        };
        let mut peak = meter.bytes;
        let mut table = OutputIndex::new(&mut meter, &mut peak).unwrap();
        let indices = words
            .into_iter()
            .map(|v| table.intern(v, &mut vertices, &mut meter).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(indices, [0, 1, 0, 2, 3, 0]);
        assert_eq!(vertices.len(), 4);
        assert!(matches!(
            table.intern(Vertex { alpha: 0.5, ..a }, &mut vertices, &mut meter),
            Err(Error::ProjectionLimit {
                stage: "output vertices",
                ..
            })
        ));
        assert_eq!(vertices.len(), 4);
        meter.limits.work = meter.work;
        assert!(matches!(
            table.intern(a, &mut vertices, &mut meter),
            Err(Error::Limit)
        ));
        meter.cancelled = &|| true;
        assert!(matches!(
            table.intern(a, &mut vertices, &mut meter),
            Err(Error::Cancelled)
        ));
        let fixture = || Prepared {
            unique_vertices: true,
            ..compact_fixture(vertices.clone(), indices.clone())
        };
        let expected = words.map(|v| vertex_key(&v));
        let prepared = fixture().compact(limits, 0, &|| false).unwrap();
        assert_eq!(expanded_words(&prepared), expected);
        assert_eq!(prepared.bounds, fixture().bounds);
        assert_eq!(prepared.vertices.capacity(), 4);
        assert_eq!(prepared.indices.capacity(), indices.len());
        let mut bad = fixture();
        bad.indices[5] = 4;
        assert!(matches!(
            bad.compact(limits, 0, &|| false),
            Err(Error::Invalid)
        ));
        let calls = std::cell::Cell::new(0);
        fixture()
            .compact(limits, 0, &|| {
                calls.set(calls.get() + 1);
                false
            })
            .unwrap();
        let last = calls.get();
        calls.set(0);
        assert!(matches!(
            fixture().compact(limits, 0, &|| {
                calls.set(calls.get() + 1);
                calls.get() == last
            }),
            Err(Error::Cancelled)
        ));
        let cap = STACK_ALLOWANCE
            + fixture().retained_bytes()
            + 4 * size_of::<Vertex>()
            + indices.len() * 4
            - 1;
        assert!(matches!(
            fixture().compact(
                Limits {
                    bytes: cap,
                    ..limits
                },
                0,
                &|| false
            ),
            Err(Error::ProjectionLimit { .. })
        ));
    }
    #[test]
    fn shared_cell_fans_preserve_order_under_unique_vertex_cap() {
        let mut cell = Cell::empty(Some(0));
        for p in [
            [0.25, 0.25, 0.1],
            [0.5, 0.25, 0.2],
            [0.5, 0.5, 0.3],
            [0.25, 0.5, 0.4],
        ] {
            cell.push(p).unwrap();
        }
        let limits = Limits {
            output_vertices: 4,
            ..Limits::default()
        };
        let mut vertices = Vec::with_capacity(4);
        let mut indices = Vec::with_capacity(4);
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: 4 * size_of::<Vertex>() + 4 * 4,
            cancelled: &|| false,
        };
        let mut peak = meter.bytes;
        let mut table = OutputIndex::new(&mut meter, &mut peak).unwrap();
        emit_cells_indexed(
            &[cell, cell],
            &[tri(5.)],
            &mut meter,
            &mut vertices,
            &mut indices,
            &mut bounds,
            &mut peak,
            Some(&mut table),
        )
        .unwrap();
        assert_eq!(vertices.len(), 4);
        assert_eq!(indices, [0, 1, 2, 0, 2, 3, 0, 1, 2, 0, 2, 3]);
        assert_eq!(
            meter.bytes,
            vertices.capacity() * size_of::<Vertex>()
                + indices.capacity() * 4
                + table.slots.capacity() * 4
        );
        let mut legacy_vertices = Vec::with_capacity(8);
        let mut legacy_indices = Vec::with_capacity(12);
        let mut legacy_bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        let mut legacy_meter = Meter {
            limits: Limits {
                output_vertices: 8,
                ..limits
            },
            work: 0,
            bytes: 8 * size_of::<Vertex>() + 12 * 4,
            cancelled: &|| false,
        };
        emit_cells(
            &[cell, cell],
            &[tri(5.)],
            &mut legacy_meter,
            &mut legacy_vertices,
            &mut legacy_indices,
            &mut legacy_bounds,
            &mut 0,
        )
        .unwrap();
        assert_eq!(
            expanded_words(&compact_fixture(vertices, indices)),
            expanded_words(&compact_fixture(legacy_vertices, legacy_indices))
        );
        assert_eq!(bounds, legacy_bounds);
    }
    #[test]
    fn legal_flat_grid_compacts_with_bounded_work_against_legacy_sort() {
        let vertices = (0..100)
            .flat_map(|i| {
                (0..100).map(move |j| Vertex {
                    position: [4096. + i as f32, 0., 2048. + j as f32],
                    alpha: 1.,
                })
            })
            .collect::<Vec<_>>();
        let p = compact_fixture(vertices, (0..9999).collect());
        let expected = expanded_words(&p);
        let mut entries = p
            .vertices
            .iter()
            .enumerate()
            .map(|(i, v)| {
                (
                    [
                        v.position[0].to_bits(),
                        v.position[1].to_bits(),
                        v.position[2].to_bits(),
                        v.alpha.to_bits(),
                    ],
                    i,
                )
            })
            .collect::<Vec<_>>();
        let comparisons = std::cell::Cell::new(0u64);
        entries.sort_unstable_by(|a, b| {
            comparisons.set(comparisons.get() + 1);
            a.0.cmp(&b.0)
        });
        let legacy =
            p.work + comparisons.get() + p.vertices.len() as u64 * 5 + p.indices.len() as u64;
        let limits = Limits {
            work: legacy * 4,
            ..Limits::default()
        };
        let result = p.compact(limits, 0, &|| false);
        eprintln!(
            "COMPACT_FLAT_GRID vertices=10000 legacy_work={legacy} tested_work_cap={} result={:?}",
            limits.work,
            result
                .as_ref()
                .map(|p| p.work)
                .map_err(|e| format!("{e:?}"))
        );
        let p = result.expect("legal flat grid must not approach quadratic probing");
        assert_eq!(expanded_words(&p), expected);
        assert_eq!(p.vertices.len(), 10000);
    }
    #[test]
    fn exact_compaction_preserves_signed_zero_alpha_order_and_repeated_remaps() {
        let a = Vertex {
            position: [0., 1., -0.],
            alpha: 0.,
        };
        let b = Vertex {
            position: [-0., 1., 0.],
            alpha: 0.,
        };
        let c = Vertex { alpha: -0., ..a };
        let d = Vertex { alpha: 1., ..a };
        let p = compact_fixture(vec![a, b, a, c, d], vec![2, 1, 0, 3, 4, 0]);
        let before = expanded_words(&p);
        let bounds = p.bounds;
        let p = p.compact(Limits::default(), 0, &|| false).unwrap();
        assert_eq!(p.vertices.len(), 4);
        assert_eq!(expanded_words(&p), before);
        assert_eq!(p.bounds, bounds);
        let p = p.compact(Limits::default(), 0, &|| false).unwrap();
        assert_eq!(expanded_words(&p), before);
    }
    #[test]
    fn exact_compaction_counts_collisions_validates_indices_and_cancels_bounded_work() {
        let fixture = || {
            let mut vertices = Vec::new();
            for i in 0..100_000u32 {
                let v = Vertex {
                    position: [1., 2., 3.],
                    alpha: f32::from_bits(0x3f000000 + i),
                };
                if compact_hash([
                    v.position[0].to_bits(),
                    v.position[1].to_bits(),
                    v.position[2].to_bits(),
                    v.alpha.to_bits(),
                ]) & 127
                    == 0
                {
                    vertices.push(v);
                }
                if vertices.len() == 64 {
                    break;
                }
            }
            assert_eq!(vertices.len(), 64);
            compact_fixture(vertices, (0..63).collect())
        };
        // All64 distinct legal keys deliberately collide AFTER the high-word
        // fold as well. Distribution never excuses skipping exact comparisons.
        let buckets = fixture()
            .vertices
            .iter()
            .map(|v| {
                compact_hash([
                    v.position[0].to_bits(),
                    v.position[1].to_bits(),
                    v.position[2].to_bits(),
                    v.alpha.to_bits(),
                ]) & 127
            })
            .collect::<Vec<_>>();
        assert!(buckets.iter().all(|b| *b == buckets[0]));
        let p = fixture();
        let before = expanded_words(&p);
        let p = p.compact(Limits::default(), 0, &|| false).unwrap();
        assert_eq!(expanded_words(&p), before);
        assert_eq!(p.vertices.len(), 64);
        assert!(p.work > 10_000);
        let mut bad = fixture();
        bad.indices[2] = 64;
        assert!(matches!(
            bad.compact(Limits::default(), 0, &|| false),
            Err(Error::Invalid)
        ));
        let count = std::cell::Cell::new(0);
        let cancelled = || {
            let next = count.get() + 1;
            count.set(next);
            next >= 50
        };
        assert!(matches!(
            fixture().compact(Limits::default(), 0, &cancelled),
            Err(Error::Cancelled)
        ));
        assert_eq!(count.get(), 50);
        // All old owners and the new unique vertices fit, but the complete
        // staged final-index buffer does not. Refuse before that allocation.
        let cap = STACK_ALLOWANCE + fixture().retained_bytes() + 64 * 4 + 64 * size_of::<Vertex>();
        assert!(matches!(
            fixture().compact(
                Limits {
                    bytes: cap,
                    ..Limits::default()
                },
                0,
                &|| false
            ),
            Err(Error::ProjectionLimit { .. })
        ));
        // Cancellation after the final index has validated still precedes
        // replacing either immutable old buffer or publishing the result.
        let calls = std::cell::Cell::new(0usize);
        fixture()
            .compact(Limits::default(), 0, &|| {
                calls.set(calls.get() + 1);
                false
            })
            .unwrap();
        let final_call = calls.get();
        calls.set(0);
        assert!(matches!(
            fixture().compact(Limits::default(), 0, &|| {
                calls.set(calls.get() + 1);
                calls.get() == final_call
            }),
            Err(Error::Cancelled)
        ));
        assert_eq!(calls.get(), final_call);
        assert!(matches!(
            fixture().compact(
                Limits {
                    work: 75,
                    ..Limits::default()
                },
                0,
                &|| false
            ),
            Err(Error::ProjectionLimit {
                stage: "projection compact",
                ..
            })
        ));
        let cap = STACK_ALLOWANCE + fixture().retained_bytes();
        assert!(matches!(
            fixture().compact(
                Limits {
                    bytes: cap,
                    ..Limits::default()
                },
                0,
                &|| false
            ),
            Err(Error::ProjectionLimit { .. })
        ));
        assert!(matches!(
            fixture().compact(Limits::default(), 0, &|| true),
            Err(Error::Cancelled)
        ));
    }
    fn tri(h: f64) -> GroundTriangle {
        GroundTriangle {
            source_code: 0,
            points: [[0., h, 0.], [2., h, 0.], [0., h, 2.]],
            order: 0,
        }
    }
    #[test]
    fn native_projection_numeric_eligibility_falls_back_without_clamping_geometry() {
        let root=[[0.,0.,0.,0.],[1.,0.,0.,1.],[0.,0.,1.,0.5]];
        let mut meter=Meter{limits:Limits::default(),work:0,bytes:0,cancelled:&||false};
        assert_eq!(raster_numeric(root,&[tri(1.)],&mut meter),Ok(true));
        let mut thin=tri(0.);
        thin.points=[[0.,0.,0.],[4096.,0.,4095.999755859375],[4095.999755859375,0.,4095.99951171875]];
        let [a,b,c]=thin.points;
        assert!(cross([b[0]-a[0],b[2]-a[2]],[c[0]-a[0],c[2]-a[2]]).abs()>AREA_EPS);
        assert_eq!(raster_numeric(root,&[thin],&mut meter),Ok(false),"real f64 geometry must retain complete CPU path when shader basis collapses");
        let mut bad=tri(1.);bad.points[1][1]=f64::INFINITY;
        assert_eq!(raster_numeric(root,&[bad],&mut meter),Err(Error::Invalid));
        meter.cancelled=&||true;
        assert_eq!(raster_numeric(root,&[tri(1.)],&mut meter),Err(Error::Cancelled));
    }
    #[test]
    fn raster_coverage_preserves_whole_source_and_requests_real_seam_proof_for_holes() {
        let source = [[0.,0.,0.,0.],[1.,0.,0.,1.],[0.,0.,1.,0.5]];
        let mut meter = Meter { limits: Limits::default(), work: 0, bytes: 0, cancelled: &|| false };
        let mut current = Vec::with_capacity(MAX_CELLS); let mut next = Vec::with_capacity(MAX_CELLS);
        let proof = raster_coverage(source,&[tri(0.),tri(2.)],&mut current,&mut next,0.,false,&mut meter).unwrap().unwrap();
        assert_eq!(proof.seam_cells,0);
        assert_eq!(current.iter().map(|c|c.area().abs()).sum::<f64>(),0.5);
        assert!(current.iter().all(|c|c.winner==Some(0)),"coverage witness is independent of later GPU visibility");
        let mut missing=tri(0.); for p in &mut missing.points {p[0]+=4.;}
        assert!(raster_coverage(source,&[missing],&mut current,&mut next,0.,false,&mut meter).unwrap().is_none());
        let mut invalid=tri(0.); invalid.points[0][1]=f64::NAN;
        assert_eq!(raster_coverage(source,&[invalid],&mut current,&mut next,0.,false,&mut meter),Err(Error::Invalid));
        meter.cancelled=&||true;
        assert_eq!(raster_coverage(source,&[tri(0.)],&mut current,&mut next,0.,false,&mut meter),Err(Error::Cancelled));
    }
    #[test]
    fn raster_winners_follow_complete_visible_cells_and_preserve_finite_refusal() {
        let source = [[0.,0.,0.,0.],[1.,0.,0.,1.],[0.,0.,1.,0.5]];
        let candidates = [tri(0.), tri(1.)];
        let mut meter = Meter { limits: Limits::default(), work: 0, bytes: 0, cancelled: &|| false };
        let mut current = Vec::with_capacity(MAX_CELLS); let mut next = Vec::with_capacity(MAX_CELLS);
        cells(source, &candidates, &mut current, &mut next, 0., true, false, &mut meter).unwrap();
        assert_eq!(raster_winners(&current, &candidates, &mut meter).unwrap(), 2);
        let mut bad = candidates; bad[1].points[0][1] = f64::INFINITY;
        assert_eq!(raster_winners(&current, &bad, &mut meter), Err(Error::Invalid));
        meter.cancelled = &|| true;
        assert_eq!(raster_winners(&current, &candidates, &mut meter), Err(Error::Cancelled));
    }
    #[test]
    fn hidden_overlap_defers_area_without_hiding_invalid_visible_planes() {
        let mut base = tri(2.);
        base.source_code = 1;
        let mut first = Cell::empty(Some(0));
        for p in [[0., 0., 0.4], [2., 0., 0.4], [0., 2., 0.]] {
            first.push(p).unwrap();
        }
        let tiny = GroundTriangle {
            source_code: 2,
            order: 1,
            points: [
                [2. - 1e-8, f64::NAN, 0.],
                [2. + 1e-8, f64::NAN, 0.],
                [2. - 1e-8, f64::NAN, 1e-8],
            ],
        };
        let mut a = vec![first];
        let mut b = Vec::with_capacity(MAX_CELLS);
        let mut meter = Meter {
            limits: Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        overlay_candidate(
            1,
            &[base, tiny],
            &mut a,
            &mut b,
            true,
            true,
            true,
            &mut meter,
        )
        .unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].winner, first.winner);
        assert_eq!(a[0].points, first.points);
        let visible = GroundTriangle {
            points: tri(f64::NAN).points,
            ..tiny
        };
        assert!(matches!(
            overlay_candidate(
                1,
                &[base, visible],
                &mut a,
                &mut b,
                true,
                true,
                true,
                &mut meter
            ),
            Err(Error::Invalid)
        ));
        let hidden = GroundTriangle {
            points: tri(0.).points,
            ..tiny
        };
        a = vec![first];
        overlay_candidate(
            1,
            &[base, hidden],
            &mut a,
            &mut b,
            true,
            true,
            true,
            &mut meter,
        )
        .unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].points, first.points);
        assert_eq!(a[0].winner, Some(0));
    }
    #[test]
    fn authenticated_covered_elision_preserves_xy_alpha_height_and_refuses_holes() {
        let source = [[0., 5., 0., 0.4], [2., 5., 0., 0.4], [0., 5., 2., 0.]];
        let base = tri(2.);
        let hidden = GroundTriangle {
            points: [[0.2, 0., 0.2], [1.3, 0., 0.2], [0.2, 0., 1.3]],
            order: 7,
            source_code: 0,
        };
        let mut meter = Meter {
            limits: Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut reference = Vec::with_capacity(MAX_CELLS);
        let mut scratch = Vec::with_capacity(MAX_CELLS);
        cells(
            source,
            &[base, hidden],
            &mut reference,
            &mut scratch,
            0.,
            true,
            false,
            &mut meter,
        )
        .unwrap();
        assert!(reference.len() > 1);
        let mut proven = base;
        proven.source_code = 1;
        let mut actual = Vec::with_capacity(MAX_CELLS);
        cells_with_source(
            source,
            &[proven, hidden],
            &mut actual,
            &mut scratch,
            0.,
            true,
            false,
            &|_| Ok(None),
            None,
            &mut meter,
        )
        .unwrap();
        assert_eq!(actual.len(), 1);
        assert_eq!(
            actual[0].area().abs(),
            reference.iter().map(|c| c.area().abs()).sum::<f64>()
        );
        for cell in &actual {
            for &p in &cell.points[..cell.len] {
                assert!((p[2] - (0.4 - 0.2 * p[1])).abs() < 1e-14);
                assert_eq!(plane(&proven, p), 2.);
            }
        }
        let mut partial = hidden;
        partial.source_code = 1;
        assert!(matches!(
            cells_with_source(
                source,
                &[partial],
                &mut actual,
                &mut scratch,
                0.,
                true,
                false,
                &|_| Ok(None),
                None,
                &mut meter
            ),
            Err(Error::Uncovered { .. })
        ));
        // A mixed bank does not let proof on an incoming hidden face elide
        // cuts of an unproven current receiver.
        cells_with_source(
            source,
            &[base, partial],
            &mut actual,
            &mut scratch,
            0.,
            true,
            false,
            &|_| Ok(None),
            None,
            &mut meter,
        )
        .unwrap();
        assert_eq!(actual.len(), reference.len());
    }
    #[test]
    fn authenticated_replacement_reuses_exact_clips_and_plane_crossings() {
        let source = [[0., 5., 0., 0.4], [2., 5., 0., 0.4], [0., 5., 2., 0.]];
        let mut base = tri(1.);
        base.source_code = 1;
        for heights in [[3.; 3], [0., 3., 3.]] {
            let incoming = GroundTriangle {
                source_code: 2,
                order: 1,
                points: [
                    [0.2, heights[0], 0.2],
                    [1.3, heights[1], 0.2],
                    [0.2, heights[2], 1.3],
                ],
            };
            let planes = [base, incoming];
            let mut first = Cell::empty(None);
            for p in source {
                first.push([p[0], p[2], p[3]]).unwrap();
            }
            let mut reference = vec![first];
            let mut cached = vec![first];
            let mut scratch = Vec::with_capacity(MAX_CELLS);
            let mut meter = Meter {
                limits: Limits::default(),
                work: 0,
                bytes: 0,
                cancelled: &|| false,
            };
            let mut reference_crossings = 0;
            let mut cached_crossings = 0;
            for ci in 0..planes.len() {
                reference_crossings += overlay_candidate(
                    ci,
                    &planes,
                    &mut reference,
                    &mut scratch,
                    true,
                    false,
                    false,
                    &mut meter,
                )
                .unwrap();
            }
            for ci in 0..planes.len() {
                cached_crossings += overlay_candidate(
                    ci,
                    &planes,
                    &mut cached,
                    &mut scratch,
                    true,
                    true,
                    true,
                    &mut meter,
                )
                .unwrap();
            }
            assert_eq!(cached_crossings, reference_crossings);
            assert_eq!(cached.len(), reference.len());
            for (a, b) in cached.iter().zip(&reference) {
                assert_eq!(a.len, b.len);
                assert_eq!(a.winner, b.winner);
                assert_eq!(
                    a.points.map(|p| p.map(f64::to_bits)),
                    b.points.map(|p| p.map(f64::to_bits))
                );
            }
        }
    }
    #[test]
    fn indexed_cell_keeps_both_triangles_and_prepays_index_reallocation() {
        let mut cell = Cell::empty(Some(0));
        for p in [
            [0.25, 0.25, 0.1],
            [0.5, 0.25, 0.2],
            [0.5, 0.5, 0.3],
            [0.25, 0.5, 0.4],
        ] {
            cell.push(p).unwrap();
        }
        let limits = Limits {
            output_vertices: 4,
            ..Limits::default()
        };
        let mut vertices = Vec::with_capacity(4);
        let mut indices = Vec::with_capacity(4);
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        let mut peak = 0;
        let polls = std::cell::Cell::new(0);
        let cancelled = || {
            polls.set(polls.get() + 1);
            false
        };
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: 4 * size_of::<Vertex>() + 4 * 4,
            cancelled: &cancelled,
        };
        emit_cells(
            &[cell],
            &[tri(5.)],
            &mut meter,
            &mut vertices,
            &mut indices,
            &mut bounds,
            &mut peak,
        )
        .unwrap();
        assert_eq!(vertices.len(), 4);
        assert_eq!(indices, [0, 1, 2, 0, 2, 3]);
        let expected = [
            [0.25, 5., 0.25, 0.1],
            [0.5, 5., 0.25, 0.2],
            [0.5, 5., 0.5, 0.3],
            [0.25, 5., 0.25, 0.1],
            [0.5, 5., 0.5, 0.3],
            [0.25, 5., 0.5, 0.4],
        ];
        let actual: Vec<_> = indices
            .iter()
            .map(|&i| {
                let v = vertices[i as usize];
                [v.position[0], v.position[1], v.position[2], v.alpha].map(f32::to_bits)
            })
            .collect();
        assert_eq!(actual, expected.map(|p: [f32; 4]| p.map(f32::to_bits)));
        assert_eq!(
            peak,
            4 * size_of::<Vertex>() + 4 * 4 + indices.capacity() * 4
        );
        assert_eq!(
            meter.bytes,
            vertices.capacity() * size_of::<Vertex>() + indices.capacity() * 4
        );
        assert_eq!(
            polls.get(),
            3,
            "two original triangle polls plus the new paid realloc/copy poll"
        );
        let mut vertices = Vec::with_capacity(4);
        let mut indices = Vec::with_capacity(4);
        meter = Meter {
            limits: Limits {
                bytes: peak - 1,
                ..limits
            },
            work: 0,
            bytes: 4 * size_of::<Vertex>() + 4 * 4,
            cancelled: &|| false,
        };
        assert!(matches!(
            emit_cells(
                &[cell],
                &[tri(5.)],
                &mut meter,
                &mut vertices,
                &mut indices,
                &mut bounds,
                &mut peak
            ),
            Err(Error::ProjectionLimit {
                stage: "output index overlap",
                ..
            })
        ));
        assert!(vertices.is_empty() && indices.is_empty());
        assert_eq!(indices.capacity(), 4);
    }
    #[test]
    fn actual_highest_plane_preserves_xy_alpha_and_refuses_holes_crossings_and_limits() {
        let source = [[0., 5., 0., 0.4], [2., 5., 0., 0.4], [0., 5., 2., 0.]];
        let limits = Limits::default();
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut a = Vec::with_capacity(MAX_CELLS);
        let mut b = Vec::with_capacity(MAX_CELLS);
        let planes = [tri(1.), tri(2.)];
        cells(
            source, &planes, &mut a, &mut b, 0., false, false, &mut meter,
        )
        .unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].winner, Some(1));
        assert_eq!(a[0].area(), 2.);
        assert_eq!(
            a[0].points[..3],
            [[0., 0., 0.4], [2., 0., 0.4], [0., 2., 0.]]
        );
        assert!(matches!(
            cells(source, &[], &mut a, &mut b, 0., false, false, &mut meter),
            Err(Error::Uncovered { .. })
        ));
        let mut crossing = tri(0.);
        crossing.points[1][1] = 3.;
        assert!(matches!(
            cells(
                source,
                &[tri(1.), crossing],
                &mut a,
                &mut b,
                0.,
                false,
                false,
                &mut meter
            ),
            Err(Error::AmbiguousDetail {
                stage: "plane crossing",
                ..
            })
        ));
        let planes = [tri(1.), crossing];
        let split = cells(source, &planes, &mut a, &mut b, 0., true, false, &mut meter).unwrap();
        assert_eq!(split.crossings, 1);
        assert!((a.iter().map(|c| c.area().abs()).sum::<f64>() - 2.).abs() < 1e-12);
        for c in &a {
            for &p in &c.points[..c.len] {
                let h = plane(&planes[c.winner.unwrap()], p);
                assert!((h - plane(&planes[0], p).max(plane(&planes[1], p))).abs() < 1e-12);
            }
        }
        // Same overlay and emission, now across the actual32-row page boundary.
        // Reusing a dead winner slot must retain the exact current upper plane,
        // tie/order policy, Source XY/alpha and cell partition.
        let many: Vec<_> = (0..41)
            .map(|i| {
                let mut p = tri(f64::from(i % 7));
                p.order = i;
                p.points[1][1] += f64::from(i % 3);
                p
            })
            .collect();
        let mut expected = Vec::with_capacity(MAX_CELLS);
        let mut scratch = Vec::with_capacity(MAX_CELLS);
        let reference = cells(
            source,
            &many,
            &mut expected,
            &mut scratch,
            0.,
            true,
            false,
            &mut meter,
        )
        .unwrap();
        let mut winners = Vec::new();
        meter.reserve(&mut winners, MAX_CELLS + 1).unwrap();
        winners.resize(MAX_CELLS + 1, many[0]);
        a.clear();
        let mut first = Cell::empty(None);
        for p in source {
            first.push([p[0], p[2], p[3]]).unwrap();
        }
        push(&mut a, first).unwrap();
        let mut stamps = [0; MAX_CELLS + 1];
        let mut serial = 0;
        let mut crossings = 0;
        for page in many.chunks(limits.local_candidates) {
            for candidate in page {
                serial += 1;
                let slot = winner_slot(false, &a, &mut stamps, serial, &mut meter).unwrap();
                winners[slot] = *candidate;
                crossings += overlay_candidate(
                    slot, &winners, &mut a, &mut b, true, false, false, &mut meter,
                )
                .unwrap();
            }
        }
        let streamed = finish_cells(&mut a, 0., false, crossings, first.area().abs()).unwrap();
        assert_eq!(streamed, reference);
        assert_eq!(a.len(), expected.len());
        for (actual, expected) in a.iter().zip(&expected) {
            assert_eq!(actual.len, expected.len);
            assert_eq!(actual.points, expected.points);
            let a = winners[actual.winner.unwrap()];
            let b = many[expected.winner.unwrap()];
            assert_eq!(a.order, b.order);
            assert_eq!(a.points, b.points);
        }
        // Hidden/disjoint edge lines cannot consume the visible-cell bank.
        // A genuine higher contribution must retain the ordinary exact split.
        let base = tri(2.);
        let hidden = GroundTriangle {
            source_code: 0,
            points: [[0.2, 0., 0.2], [1.3, 0., 0.2], [0.2, 0., 1.3]],
            order: 7,
        };
        let mut higher = hidden;
        higher.points[1][1] = 4.;
        for incoming in [hidden, higher] {
            let planes = [base, incoming];
            let mut normal = Vec::with_capacity(MAX_CELLS);
            let mut work = Vec::with_capacity(MAX_CELLS);
            let reference = cells(
                source,
                &planes,
                &mut normal,
                &mut work,
                0.,
                true,
                false,
                &mut meter,
            )
            .unwrap();
            a.clear();
            push(&mut a, first).unwrap();
            let mut crossings = 0;
            for ci in 0..planes.len() {
                crossings +=
                    overlay_candidate(ci, &planes, &mut a, &mut b, true, true, false, &mut meter)
                        .unwrap();
            }
            let actual = finish_cells(&mut a, 0., false, crossings, first.area().abs()).unwrap();
            assert_eq!(actual, reference);
            assert!((a.iter().map(|c| c.area().abs()).sum::<f64>() - 2.).abs() < 1e-12);
            if incoming.points == hidden.points {
                assert_eq!(a.len(), 1);
                assert!(normal.len() > a.len());
                assert_eq!(a[0].winner, Some(0));
                assert_eq!(a[0].points[..3], first.points[..3]);
            } else {
                assert_eq!(a.len(), normal.len());
                for (actual, expected) in a.iter().zip(&normal) {
                    assert_eq!(actual.points, expected.points);
                    assert_eq!(actual.winner, expected.winner);
                }
            }
        }
        // Disjoint edge lines must not partition an uncovered region, but a
        // genuinely partial receiver retains its exact partition and hole.
        let disjoint = GroundTriangle {
            source_code: 0,
            points: [[1.5, 0., 1.5], [3., 0., 1.5], [1.5, 0., 3.]],
            order: 8,
        };
        for incoming in [disjoint, hidden] {
            let planes = [incoming];
            let mut normal = Vec::with_capacity(MAX_CELLS);
            let mut scratch = Vec::with_capacity(MAX_CELLS);
            push(&mut normal, first).unwrap();
            overlay_candidate(
                0,
                &planes,
                &mut normal,
                &mut scratch,
                true,
                false,
                false,
                &mut meter,
            )
            .unwrap();
            a.clear();
            push(&mut a, first).unwrap();
            overlay_candidate(0, &planes, &mut a, &mut b, true, true, false, &mut meter).unwrap();
            assert!((a.iter().map(|c| c.area().abs()).sum::<f64>() - 2.).abs() < 1e-12);
            if incoming.order == disjoint.order {
                assert_eq!(a.len(), 1);
                assert!(normal.len() > a.len());
                assert_eq!(a[0].winner, None);
                assert_eq!(a[0].points, first.points);
            } else {
                assert_eq!(a.len(), normal.len());
                for (actual, expected) in a.iter().zip(&normal) {
                    assert_eq!(actual.points, expected.points);
                    assert_eq!(actual.winner, expected.winner);
                }
            }
            assert!(matches!(
                finish_cells(&mut a, 0., false, 0, first.area().abs()),
                Err(Error::Uncovered { .. })
            ));
        }
        // Preserve even a non-winning pre-cast edge on the neighbour retry.
        let mut stamps = [0; MAX_CELLS + 1];
        for serial in 1..=stamps.len() {
            assert_eq!(winner_slot(true, &[], &mut stamps, serial, &mut meter), Ok(serial - 1));
        }
        let live = Cell::empty(Some(0));
        assert_eq!(winner_slot(true, &[live], &mut stamps, MAX_CELLS + 2, &mut meter), Ok(1));
        let mut stamps = [1; MAX_CELLS + 1];
        assert_eq!(
            winner_slot(false, &a, &mut stamps, 1, &mut meter),
            Err(Error::Invalid)
        );
        meter.limits.work = meter.work;
        assert_eq!(
            cells(
                source, &planes, &mut a, &mut b, 0., false, false, &mut meter
            ),
            Err(Error::Limit)
        );
    }
}
