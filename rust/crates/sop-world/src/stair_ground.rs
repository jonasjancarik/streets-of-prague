//! Native covered-surface removal equivalent to source stair ground-layer priority.
//! Only ordinary earth/road meshes enter here, before structural faces are added.
use crate::{
    MaterialRange, Mesh, Vertex, VisibilityRange,
    ground_subdivision::{Budget, Limits as ArenaLimits},
    surveyed_stairs::Prepared,
    terrain_cut::arrangement::{self, ClipPlane, ClipVertex},
};
use anyhow::{Result, ensure};
use std::{
    convert::Infallible,
    mem::size_of,
    sync::{Arc, atomic::AtomicBool},
};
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
    budget: Budget,
    limits: Limits,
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
        ensure!(
            limits.input_vertices <= 1_048_576
                && limits.output_vertices <= 1_048_576
                && limits.footprints <= 4096
                && limits.bytes <= 128 * 1024 * 1024
                && limits.work <= 100_000_000,
            "stair ground admitted limits"
        );
        let mut out = Self {
            footprints: Vec::new(),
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
        Ok(out)
    }
    pub fn work(&self) -> u64 {
        self.budget.work
    }
    pub fn peak_bytes(&self) -> usize {
        self.budget.peak
    }
    pub fn contains(&self, p: [f64; 2]) -> bool {
        self.footprints.iter().any(|m| m.contains(p))
    }
    pub fn replace(&mut self, input: Mesh) -> Result<Mesh> {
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
                .add(mesh_bytes(&input) + size_of::<Mesh>() + 2 * size_of::<Vec<usize>>()),
        )?;
        checked(
            self.budget
                .take(input.materials.len() + input.visibility.len() + input.double_sided.len()),
        )?;
        input.validate_materials()?;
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
        let mut candidates = Vec::<&Footprint>::new();
        let mut planes = Vec::<&Edge>::new();
        let mut last = [None; 3];
        let mut sided = input.double_sided.iter().enumerate().peekable();
        let mut policies = input.visibility.iter().enumerate().peekable();
        let mut materials = input.materials.iter().enumerate().peekable();
        for (ordinal, tri) in input.vertices.as_chunks::<3>().0.iter().enumerate() {
            checked(self.budget.take(33))?;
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
            if signed.abs() > 1e-14 {
                for m in &self.footprints {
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
                        }
                    }
                }
            }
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
            let parts = checked(arrangement::arrange_in(original, &planes, &mut self.budget))?;
            for part in parts.parts() {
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
        let scratch = candidates.capacity() * size_of::<&Footprint>()
            + planes.capacity() * size_of::<&Edge>();
        drop(candidates);
        drop(planes);
        self.budget
            .release(scratch + mesh_bytes(&input) + 2 * size_of::<Vec<usize>>());
        checked(self.budget.check_cancel())?;
        Ok(output)
    }
}
