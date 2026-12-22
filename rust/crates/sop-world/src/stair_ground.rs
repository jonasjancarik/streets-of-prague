//! Native covered-surface removal equivalent to source stair ground-layer priority.
//! Only ordinary earth/road meshes enter here, before structural faces are added.
use crate::{
    MaterialRange, Mesh, Vertex, VisibilityRange,
    ground_subdivision::{Budget, Limits as ArenaLimits},
    surveyed_stairs::Prepared,
    terrain_cut::arrangement::{self, ClipPlane, ClipVertex},
};
use anyhow::{Context, Result, ensure};
use std::{
    convert::Infallible,
    mem::size_of,
    sync::{Arc, atomic::AtomicBool},
};
mod index;
mod source_f64;

// Compare the original infinite-plane arrangement under the same work limits.
#[cfg(test)]
std::thread_local!(static FULL_PLANES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
#[cfg(test)]
pub(crate) fn with_unbounded_planes<T>(build: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) { FULL_PLANES.set(self.0); }
    }
    let _reset = Reset(FULL_PLANES.replace(true));
    build()
}

/// Measured whole Source-ground cold phase; ordinary Mask defaults stay100M.
/// Actual60_63 requires128,293,969 operations without changing its8MiB mask.
pub(crate) const SOURCE_GROUND_WORK:u64=crate::ground_work::Profile::Shared.limit();
/// Most triangles one mask covers. A dense tile's paved surfaces need just over
/// 9,000. The masks' own 8 MiB still holds them all.
pub(crate) const FOOTPRINTS:usize=16_384;
#[derive(Clone, Copy)]
/// Hard preparation caps. Vertex counts apply to each replacement mesh; bytes
/// and work are shared across all replacements made with this mask.
pub struct Limits {
    pub input_vertices: usize,
    pub output_vertices: usize,
    pub footprints: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            input_vertices: 1_048_576,
            output_vertices: 1_048_576,
            footprints: 4096,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
fn checked<T>(
    r: std::result::Result<T, crate::ground_subdivision::Error<Infallible>>,
) -> Result<T> {
    r.map_err(|e| anyhow::anyhow!("stair ground preparation: {e:?}"))
}
#[derive(Clone, Copy)]
struct Edge {
    a: [f64; 2],
    n: [f64; 2],
}
impl ClipPlane for Edge {
    fn distance(&self, p: [f64; 2]) -> f64 {
        (p[0] - self.a[0]) * self.n[0] + (p[1] - self.a[1]) * self.n[1]
    }
}
#[derive(Clone, Copy)]
struct Footprint {
    p: [[f64; 2]; 3],
    bounds: [f64; 4],
    edges: [Edge; 3],
    sign: f64,
}
impl Footprint {
    fn contains(&self, p: [f64; 2]) -> bool {
        (0..3).all(|i| crate::bounded::cross(self.p[i], self.p[(i + 1) % 3], p) * self.sign >= 0.)
    }
    fn overlaps(&self, p: [[f64; 2]; 3], sign: f64) -> bool {
        // Convex separating axes: touching an edge alone removes no area.
        // A bounding-box hit must never tessellate an untouched triangle.
        !(0..3).any(|i| {
            p.iter().all(|&q| {
                crate::bounded::cross(self.p[i], self.p[(i + 1) % 3], q) * self.sign <= 0.
            }) || self
                .p
                .iter()
                .all(|&q| crate::bounded::cross(p[i], p[(i + 1) % 3], q) * sign <= 0.)
        })
    }
}
#[derive(Clone, Copy)]
struct CutVertex {
    values: [f64; 11],
    original: Option<u8>,
}
impl ClipVertex for CutVertex {
    fn point(self) -> [f64; 2] {
        [self.values[0], -self.values[2]]
    }
    fn between(self, other: Self, t: f64) -> Self {
        Self {
            values: std::array::from_fn(|i| {
                self.values[i] + (other.values[i] - self.values[i]) * t
            }),
            original: None,
        }
    }
}
impl CutVertex {
    fn from(v: Vertex, id: u8) -> Self {
        let f: [f32; 11] = bytemuck::cast(v);
        Self {
            values: f.map(f64::from),
            original: Some(id),
        }
    }
    fn vertex(self, original: &[Vertex; 3]) -> Vertex {
        self.original.map_or_else(
            || bytemuck::cast(self.values.map(|v| v as f32)),
            |i| original[i as usize],
        )
    }
}
fn mesh_bytes(m: &Mesh) -> usize {
    size_of::<Mesh>()
        + m.vertices.capacity() * 44
        + m.double_sided.capacity() * size_of::<std::ops::Range<usize>>()
        + m.visibility.capacity() * size_of::<VisibilityRange>()
        + m.materials.capacity() * size_of::<MaterialRange>()
        + m.render_roles.capacity() * size_of::<crate::render_roles::Range>()
}
fn reserve<T>(v: &mut Vec<T>, need: usize, cap: usize, b: &mut Budget) -> Result<()> {
    ensure!(need <= cap, "stair ground output count budget");
    if need <= v.capacity() {
        return Ok(());
    }
    let n = need.max(v.capacity().max(8).saturating_mul(2)).min(cap);
    let old = v.capacity() * size_of::<T>();
    checked(b.add(n * size_of::<T>()))?;
    let mut fresh = Vec::new();
    fresh.try_reserve_exact(n)?;
    checked(b.add(fresh.capacity().saturating_sub(n) * size_of::<T>()))?;
    checked(b.take(v.len()))?;
    fresh.append(v);
    *v = fresh;
    b.release(old);
    Ok(())
}
/// One shared budget spans earth AND road replacements. No publication on error;
/// discard this preparation job if a replacement fails. Returned output owners
/// stay charged, even if a caller drops them before the next replacement.
/// Counts logical buffer capacities/overlap, not allocator metadata or RSS.
pub struct Mask {
    footprints: Vec<Footprint>,
    index: index::Index,
    budget: Budget,
    limits: Limits,
    triangles: usize,
    nearby: usize,
    overlapping: usize,
    planes: usize,
    arranged_parts: usize,
    last_planes: usize,
    last_candidates: usize,
    query_work: u64,
    arrange_work: u64,
    classify_work: u64,
    #[cfg(test)]
    linear_reference: bool,
    #[cfg(test)]
    finite_source_reference:bool,
}
impl Mask {
    pub fn prepare(stairs: &Prepared) -> Result<Self> {
        Self::controlled(stairs, Limits::default(), None)
    }
    pub fn controlled(
        stairs: &Prepared,
        limits: Limits,
        cancel: Option<Arc<AtomicBool>>,
    ) -> Result<Self> {
        Self::controlled_source(stairs,limits,cancel,crate::ground_work::Profile::Shared)
    }
    fn controlled_source(stairs:&Prepared,limits:Limits,cancel:Option<Arc<AtomicBool>>,profile:crate::ground_work::Profile)->Result<Self>{
        ensure!(
            limits.input_vertices <= 1_048_576
                && limits.output_vertices <= 1_048_576
                && limits.footprints <= FOOTPRINTS
                && limits.bytes <= 128 * 1024 * 1024
                && limits.work <= profile.limit(),
            "stair ground admitted limits"
        );
        let mut out = Self {
            footprints: Vec::new(),
            index: index::Index::default(),
            budget: Budget {
                cancel,
                limits: ArenaLimits {
                    vertices: limits.output_vertices.max(16),
                    indices: limits.output_vertices,
                    bytes: limits.bytes,
                    work: limits.work,
                },
                bytes: 0,
                peak: 0,
                work: 0,
            },
            limits,
            triangles: 0,
            nearby: 0,
            overlapping: 0,
            planes: 0,
            arranged_parts: 0,
            last_planes: 0,
            last_candidates: 0,
            query_work: 0,
            arrange_work: 0,
            classify_work: 0,
            #[cfg(test)]
            linear_reference: false,
            #[cfg(test)]
            finite_source_reference:false,
        };
        checked(out.budget.add(size_of::<Self>()))?;
        checked(out.budget.add(size_of::<Prepared>()))?;
        for arrays in [&stairs.body, &stairs.edges] {
            checked(out.budget.add(
                arrays.position.capacity() * 12
                    + arrays.normal.capacity() * 12
                    + arrays.index.capacity() * 4
                    + arrays.track_coord.capacity() * 4,
            ))?;
            ensure!(
                arrays.position.len() == arrays.normal.len()
                    && arrays.index.len().is_multiple_of(3),
                "stair footprint arrays"
            );
            for ids in arrays.index.as_chunks::<3>().0 {
                checked(out.budget.take(3))?;
                ensure!(
                    ids.iter().all(|i| (*i as usize) < arrays.position.len()),
                    "stair footprint index"
                );
                ensure!(
                    ids.iter().all(|i| arrays.position[*i as usize]
                        .iter()
                        .chain(&arrays.normal[*i as usize])
                        .all(|v| v.is_finite())),
                    "nonfinite stair footprint input"
                );
                if !ids
                    .iter()
                    .all(|i| arrays.normal[*i as usize] == [0., 1., 0.])
                {
                    continue;
                }
                let p = ids.map(|i| {
                    let p = arrays.position[i as usize];
                    [f64::from(p[0]), -f64::from(p[2])]
                });
                ensure!(
                    p.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1e6),
                    "stair footprint coordinates"
                );
                let area = crate::bounded::cross(p[0], p[1], p[2]);
                if area.abs() <= 1e-14 {
                    continue;
                }
                let bounds = [
                    p.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
                    p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
                    p.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
                    p.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
                ];
                let edges = std::array::from_fn(|i| {
                    let a = p[i];
                    let z = p[(i + 1) % 3];
                    let d = [z[0] - a[0], z[1] - a[1]];
                    let l = d[0].hypot(d[1]);
                    Edge {
                        a,
                        n: [-d[1] / l, d[0] / l],
                    }
                });
                let need = out.footprints.len() + 1;
                reserve(
                    &mut out.footprints,
                    need,
                    limits.footprints,
                    &mut out.budget,
                )?;
                out.footprints.push(Footprint {
                    p,
                    bounds,
                    edges,
                    sign: area.signum(),
                });
            }
        }
        out.index = index::Index::prepare(&out.footprints, limits.footprints, &mut out.budget)?;
        Ok(out)
    }
    pub fn work(&self) -> u64 {
        self.budget.work
    }
    pub(crate) fn source_query_work(&self) -> u64 {
        self.query_work
    }
    pub fn peak_bytes(&self) -> usize {
        self.budget.peak
    }
    pub fn contains(&self, p: [f64; 2]) -> bool {
        self.footprints.iter().any(|m| m.contains(p))
    }
    pub fn replace(&mut self, input: Mesh) -> Result<Mesh> {
        self.replace_inner(input).with_context(|| {
            format!(
                "stair ground work {}/{}, peak bytes {}/{}, triangles {}, nearby {}, overlapping {}, planes {}, parts {}, active {}/{}, work q/a/c {}/{}/{}",
                self.budget.work, self.limits.work, self.budget.peak, self.limits.bytes,
                self.triangles,self.nearby,self.overlapping,self.planes,self.arranged_parts,self.last_candidates,self.last_planes,self.query_work,self.arrange_work,self.classify_work,
            )
        })
    }
    fn replace_inner(&mut self, input: Mesh) -> Result<Mesh> {
        checked(self.budget.check_cancel())?;
        if self.footprints.is_empty() {
            return Ok(input);
        }
        ensure!(
            input.vertices.len().is_multiple_of(3)
                && input.vertices.len() <= self.limits.input_vertices,
            "stair ground input budget"
        );
        checked(
            self.budget
                .add(mesh_bytes(&input) + size_of::<Mesh>() + 3 * size_of::<Vec<usize>>()),
        )?;
        checked(
            self.budget
                .take(input.materials.len() + input.visibility.len() + input.double_sided.len()),
        )?;
        input.validate_materials()?;
        ensure!(
            input.render_roles.is_empty(),
            "stair ground roles must be marked after the cut"
        );
        let mut end = 0;
        for r in &input.double_sided {
            ensure!(
                r.start >= end
                    && r.start < r.end
                    && r.end <= input.vertices.len()
                    && r.start.is_multiple_of(3)
                    && r.end.is_multiple_of(3),
                "stair ground sidedness range"
            );
            end = r.end;
        }
        end = 0;
        for r in &input.visibility {
            let r = &r.vertices;
            ensure!(
                r.start >= end
                    && r.start < r.end
                    && r.end <= input.vertices.len()
                    && r.start.is_multiple_of(3)
                    && r.end.is_multiple_of(3),
                "stair ground visibility range"
            );
            end = r.end;
        }
        let mut output = Mesh::default();
        let mut nearby = Vec::<usize>::new();
        let mut candidates = Vec::<&Footprint>::new();
        let mut planes = Vec::<&Edge>::new();
        let mut last = [None; 3];
        let mut sided = input.double_sided.iter().enumerate().peekable();
        let mut policies = input.visibility.iter().enumerate().peekable();
        let mut materials = input.materials.iter().enumerate().peekable();
        for (ordinal, tri) in input.vertices.as_chunks::<3>().0.iter().enumerate() {
            checked(self.budget.take(33))?;
            self.triangles += 1;
            ensure!(
                bytemuck::cast_slice::<_, f32>(tri)
                    .iter()
                    .all(|v| v.is_finite()),
                "nonfinite stair ground input"
            );
            let start = ordinal * 3;
            while sided.peek().is_some_and(|(_, r)| r.end <= start) {
                sided.next();
            }
            while policies
                .peek()
                .is_some_and(|(_, r)| r.vertices.end <= start)
            {
                policies.next();
            }
            while materials
                .peek()
                .is_some_and(|(_, r)| r.vertices.end <= start)
            {
                materials.next();
            }
            let side = sided
                .peek()
                .filter(|(_, r)| r.start <= start)
                .map(|(i, _)| *i);
            let policy = policies
                .peek()
                .filter(|(_, r)| r.vertices.start <= start)
                .map(|(i, _)| *i);
            let material = materials
                .peek()
                .filter(|(_, r)| r.vertices.start <= start)
                .map(|(i, _)| *i);
            let tags = [side, policy, material];
            let original = std::array::from_fn(|i| CutVertex::from(tri[i], i as u8));
            let p = original.map(ClipVertex::point);
            let signed = crate::bounded::cross(p[0], p[1], p[2]);
            candidates.clear();
            planes.clear();
            let lo = [
                p.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
                p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
            ];
            let hi = [
                p.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
                p.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
            ];
            let query_start = self.budget.work;
            if signed.abs() > 1e-14 {
                #[cfg(test)]
                if self.linear_reference {
                    nearby.clear();
                    reserve(
                        &mut nearby,
                        self.footprints.len(),
                        self.limits.footprints,
                        &mut self.budget,
                    )?;
                    nearby.extend(0..self.footprints.len());
                } else {
                    self.index.query(
                        &self.footprints,
                        [lo[0], lo[1], hi[0], hi[1]],
                        &mut nearby,
                        self.limits.footprints,
                        &mut self.budget,
                    )?;
                }
                #[cfg(not(test))]
                self.index.query(
                    &self.footprints,
                    [lo[0], lo[1], hi[0], hi[1]],
                    &mut nearby,
                    self.limits.footprints,
                    &mut self.budget,
                )?;
                for &id in &nearby {
                    self.nearby += 1;
                    let m = &self.footprints[id];
                    checked(self.budget.take(1))?;
                    if hi[0] < m.bounds[0]
                        || hi[1] < m.bounds[1]
                        || lo[0] > m.bounds[2]
                        || lo[1] > m.bounds[3]
                    {
                        continue;
                    }
                    checked(self.budget.take(18))?;
                    if !m.overlaps(p, signed.signum()) {
                        continue;
                    }
                    self.overlapping += 1;
                    let n = candidates.len() + 1;
                    reserve(&mut candidates, n, self.limits.footprints, &mut self.budget)?;
                    candidates.push(m);
                    for e in &m.edges {
                        let ds = p.map(|p| e.distance(p));
                        if ds.iter().copied().fold(f64::INFINITY, f64::min) < -1e-7
                            && ds.iter().copied().fold(f64::NEG_INFINITY, f64::max) > 1e-7
                        {
                            let n = planes.len() + 1;
                            reserve(&mut planes, n, self.limits.footprints * 3, &mut self.budget)?;
                            planes.push(e);
                            self.planes += 1;
                        }
                    }
                }
            }
            self.last_candidates = candidates.len();
            self.last_planes = planes.len();
            self.query_work += self.budget.work - query_start;
            let mut emit = |t: [CutVertex; 3], b: &mut Budget| -> Result<()> {
                checked(b.take(36))?;
                let begin = output.vertices.len();
                reserve(
                    &mut output.vertices,
                    begin + 3,
                    self.limits.output_vertices,
                    b,
                )?;
                output.vertices.extend(t.map(|v| v.vertex(tri)));
                for k in 0..3 {
                    if let Some(id) = tags[k] {
                        if last[k] == Some(id) {
                            match k {
                                0 => output.double_sided.last_mut().unwrap().end = begin + 3,
                                1 => output.visibility.last_mut().unwrap().vertices.end = begin + 3,
                                _ => output.materials.last_mut().unwrap().vertices.end = begin + 3,
                            }
                        } else {
                            match k {
                                0 => {
                                    let n = output.double_sided.len() + 1;
                                    reserve(
                                        &mut output.double_sided,
                                        n,
                                        self.limits.output_vertices / 3,
                                        b,
                                    )?;
                                    output.double_sided.push(begin..begin + 3);
                                }
                                1 => {
                                    let n = output.visibility.len() + 1;
                                    reserve(
                                        &mut output.visibility,
                                        n,
                                        self.limits.output_vertices / 3,
                                        b,
                                    )?;
                                    output.visibility.push(VisibilityRange {
                                        vertices: begin..begin + 3,
                                        policy: input.visibility[id].policy,
                                    });
                                }
                                _ => {
                                    let n = output.materials.len() + 1;
                                    reserve(
                                        &mut output.materials,
                                        n,
                                        self.limits.output_vertices / 3,
                                        b,
                                    )?;
                                    output.materials.push(MaterialRange {
                                        vertices: begin..begin + 3,
                                        family: input.materials[id].family,
                                    });
                                }
                            }
                        }
                    }
                    last[k] = tags[k];
                }
                Ok(())
            };
            if candidates.is_empty() {
                emit(original, &mut self.budget)?;
                continue;
            }
            let arrange_start = self.budget.work;
            #[cfg(test)]
            let result = if self.linear_reference {
                arrangement::arrange_in(original, &planes, &mut self.budget)
            } else {
                arrangement::arrange_retained_in(original, &planes, &mut self.budget)
            };
            #[cfg(not(test))]
            let result = arrangement::arrange_retained_in(original, &planes, &mut self.budget);
            self.arrange_work += self.budget.work - arrange_start;
            let parts = checked(result)?;
            for part in parts.parts() {
                self.arranged_parts += 1;
                let classify_start = self.budget.work;
                checked(self.budget.take(part.len()))?;
                let mid = [
                    part.iter().map(|v| v.point()[0]).sum::<f64>() / part.len() as f64,
                    part.iter().map(|v| v.point()[1]).sum::<f64>() / part.len() as f64,
                ];
                let mut covered = false;
                for m in &candidates {
                    checked(self.budget.take(4))?;
                    if m.contains(mid) {
                        covered = true;
                        break;
                    }
                }
                self.classify_work += self.budget.work - classify_start;
                if covered {
                    continue;
                }
                for i in 1..part.len() - 1 {
                    let t = [part[0], part[i], part[i + 1]];
                    if crate::bounded::cross(t[0].point(), t[1].point(), t[2].point()).abs() > 1e-14
                    {
                        emit(t, &mut self.budget)?;
                    }
                }
            }
            let retired = parts.retained_bytes();
            drop(parts);
            self.budget.release(retired);
        }
        let scratch = nearby.capacity() * size_of::<usize>()
            + candidates.capacity() * size_of::<&Footprint>()
            + planes.capacity() * size_of::<&Edge>();
        drop(nearby);
        drop(candidates);
        drop(planes);
        self.budget
            .release(scratch + mesh_bytes(&input) + 3 * size_of::<Vec<usize>>());
        checked(self.budget.check_cancel())?;
        Ok(output)
    }
}

#[cfg(test)]
mod local_tests {
    use super::*;
    fn vertex(x: f32, y: f32) -> Vertex {
        Vertex {
            position: [x, 2. * x + 3. * y, -y],
            normal: [x + 1., y + 2., x + y + 3.],
            color: [x / 512., y / 512., (x + y) / 1024.],
            uv: [x * 2., y * 4.],
        }
    }
    fn rectangle(x: f32, y: f32, w: f32, h: f32) -> [Vertex; 6] {
        [
            vertex(x, y),
            vertex(x + w, y),
            vertex(x + w, y + h),
            vertex(x, y),
            vertex(x + w, y + h),
            vertex(x, y + h),
        ]
    }
    #[test]
    fn spatial_selection_keeps_linear_clip_vertex_bits_and_source_range_order() -> Result<()> {
        let mut stairs = Prepared::default();
        for i in 0..80 {
            // Deliberately nonspatial source order, partial overlap, separate
            // narrow nose strips and sparse far-away clusters.
            let x = (i * 17 % 80) as f32 * 4.;
            let y = (i * 11 % 13) as f32 * 4.;
            for (arrays, w) in [(&mut stairs.body, 2.3), (&mut stairs.edges, 0.03125)] {
                for v in rectangle(x, y, w, 1.7) {
                    arrays.index.push(arrays.position.len() as u32);
                    arrays.position.push(v.position);
                    arrays.normal.push([0., 1., 0.]);
                }
            }
        }
        let make = || {
            let mut mesh = Mesh::default();
            for x in 0..160 {
                for y in 0..26 {
                    mesh.vertices
                        .extend(rectangle(x as f32 * 2., y as f32 * 2., 2., 2.));
                }
            }
            // Includes many tree leaves in one query; classification must still
            // apply source planes in exactly their old order.
            mesh.vertices
                .extend([vertex(-1., -1.), vertex(321., -1.), vertex(-1., 53.)]);
            let end = mesh.vertices.len();
            mesh.double_sided.push(0..end);
            mesh.visibility.push(VisibilityRange {
                vertices: 0..end,
                policy: crate::Visibility {
                    street_only: true,
                    ..Default::default()
                },
            });
            mesh.materials.push(MaterialRange {
                vertices: 0..end,
                family: crate::MaterialFamily::TunnelWall,
            });
            mesh
        };
        let mut local = Mask::prepare(&stairs)?;
        let mut linear = Mask::prepare(&stairs)?;
        linear.linear_reference = true;
        let indexed = local.replace(make())?;
        let reference = linear.replace(make())?;
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&indexed.vertices),
            bytemuck::cast_slice::<_, u8>(&reference.vertices)
        );
        assert_eq!(indexed.double_sided, reference.double_sided);
        assert_eq!(indexed.visibility.len(), reference.visibility.len());
        for (a, b) in indexed.visibility.iter().zip(&reference.visibility) {
            assert_eq!(a.vertices, b.vertices);
            assert_eq!(a.policy, b.policy);
        }
        assert_eq!(indexed.materials.len(), reference.materials.len());
        for (a, b) in indexed.materials.iter().zip(&reference.materials) {
            assert_eq!(a.vertices, b.vertices);
            assert_eq!(a.family, b.family);
        }
        assert!(
            local.work() < linear.work(),
            "local{} linear{}",
            local.work(),
            linear.work()
        );
        Ok(())
    }
}
