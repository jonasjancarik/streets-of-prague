//! Worker-only tunnel bore splitting, from map/tunnelEarth.ts. Intersections stay
//! double precision until upload, including values created by earlier prisms.
//! A retained visibility range hides bore earth only from an underground street
//! camera; the overhead surface stays whole without rebuilding or uploading it.
use crate::{Mesh, Vertex, Visibility, VisibilityRange, bounded::Polygon};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::{cell::Cell, mem::size_of, ops::Deref};
mod witness;
pub(crate) use witness::Witness;
const EPS: f64 = 1e-7;
const MAX_VERTICES: usize = 1_048_576;
const MAX_FACES: usize = 2_097_152;
const MAX_WORK: usize = 16_777_216;

const CLIP_BYTES: usize = 32 * 1024 * 1024;

// Per-input-triangle Source clip lists. A local ledger keeps every old list,
// nested polygon and growing replacement charged until its real drop. It does
// not predict 5^all-candidate branching or alter any clipping decision.
struct ClipBudget {
    used: Cell<usize>,
    peak: Cell<usize>,
    limit: usize,
}
impl ClipBudget {
    fn new(limit: usize) -> Self {
        Self {
            used: Cell::new(0),
            peak: Cell::new(0),
            limit,
        }
    }
}
struct ClipList<'a, T> {
    values: Vec<T>,
    budget: &'a ClipBudget,
}
impl<'a, T> ClipList<'a, T> {
    fn new(budget: &'a ClipBudget) -> Self {
        Self {
            values: Vec::new(),
            budget,
        }
    }
    fn reserve(&mut self, required: usize) -> Result<()> {
        if required <= self.values.capacity() {
            return Ok(());
        }
        let next = required
            .max(self.values.capacity().saturating_mul(2))
            .max(4);
        let bytes = next
            .checked_mul(size_of::<T>())
            .ok_or_else(|| anyhow::anyhow!("tunnel clip list size overflow"))?;
        let overlap = self
            .budget
            .used
            .get()
            .checked_add(bytes)
            .ok_or_else(|| anyhow::anyhow!("tunnel clip scratch overflow"))?;
        ensure!(
            overlap <= self.budget.limit,
            "R1 tunnel clip scratch byte limit"
        );
        self.budget.peak.set(self.budget.peak.get().max(overlap));
        let old = self.values.capacity() * size_of::<T>();
        self.values.try_reserve_exact(next - self.values.len())?;
        let retained = self.budget.used.get() - old + self.values.capacity() * size_of::<T>();
        self.budget.used.set(retained);
        ensure!(
            retained <= self.budget.limit,
            "R1 tunnel clip retained scratch byte limit"
        );
        Ok(())
    }
    fn push(&mut self, value: T) -> Result<()> {
        self.reserve(self.values.len() + 1)?;
        self.values.push(value);
        Ok(())
    }
    fn clear(&mut self) {
        self.values.clear();
    }
    fn extend(&mut self, from: impl IntoIterator<Item = T>) -> Result<()> {
        for value in from {
            self.push(value)?;
        }
        Ok(())
    }
}
impl<'a, T: Copy> ClipList<'a, T> {
    fn copy(from: &[T], budget: &'a ClipBudget) -> Result<Self> {
        let mut out = Self::new(budget);
        out.reserve(from.len())?;
        out.values.extend_from_slice(from);
        Ok(out)
    }
}
impl<T> Deref for ClipList<'_, T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.values
    }
}
impl<T> Drop for ClipList<'_, T> {
    fn drop(&mut self) {
        self.budget
            .used
            .set(self.budget.used.get() - self.values.capacity() * size_of::<T>());
    }
}
struct ClipIter<'a, T> {
    values: std::vec::IntoIter<T>,
    budget: &'a ClipBudget,
    bytes: usize,
}
impl<T> Iterator for ClipIter<'_, T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.values.next()
    }
}
impl<T> Drop for ClipIter<'_, T> {
    fn drop(&mut self) {
        self.budget.used.set(self.budget.used.get() - self.bytes);
    }
}
impl<'a, T> IntoIterator for ClipList<'a, T> {
    type Item = T;
    type IntoIter = ClipIter<'a, T>;
    fn into_iter(mut self) -> Self::IntoIter {
        let bytes = self.values.capacity() * size_of::<T>();
        let values = std::mem::take(&mut self.values).into_iter();
        ClipIter {
            values,
            budget: self.budget,
            bytes,
        }
    }
}
fn initial_parts<'a>(
    ids: &[usize; 3],
    budget: &'a ClipBudget,
) -> Result<ClipList<'a, ClipList<'a, usize>>> {
    let mut out = ClipList::new(budget);
    out.push(ClipList::copy(ids, budget)?)?;
    Ok(out)
}

enum Plane {
    Edge {
        p: [f64; 2],
        q: [f64; 2],
        sign: f64,
    },
    Floor {
        a: [f64; 3],
        dx: f64,
        dy: f64,
        top: bool,
    },
}
impl Plane {
    fn at(&self, x: f64, h: f64, y: f64) -> f64 {
        match *self {
            Self::Edge { p, q, sign } => {
                ((q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])) * sign
            }
            Self::Floor { a, dx, dy, top } => {
                let delta = h - a[2] - (x - a[0]) * dx - (y - a[1]) * dy;
                if top { 6. - delta } else { delta + 1. }
            }
        }
    }
}
pub struct Prism {
    bounds: [f64; 4],
    bottom: f64,
    top: f64,
    sides: Vec<Plane>,
}
pub fn prisms(polys: &[Polygon], floor: impl Fn(f64, f64) -> f64) -> Result<Vec<Prism>> {
    let mut out = Vec::new();
    for rings in polys {
        if rings.first().is_none_or(Vec::is_empty) {
            continue;
        }
        let mut points = Vec::new();
        let mut holes = Vec::new();
        for (k, r) in rings.iter().enumerate() {
            ensure!(r.len() >= 3, "invalid tunnel ring");
            if k > 0 {
                holes.push(points.len());
            }
            let end = r.len() - usize::from(r.len() > 2 && r.first() == r.last());
            points.extend_from_slice(&r[..end]);
        }
        let ids = crate::terrain_cut::earcut::triangulate(&points, &holes)?;
        for tri in ids.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| points[i]);
            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if cross.abs() < EPS {
                continue;
            }
            let corners = [a, b, c];
            let h = corners.map(|p| floor(p[0], p[1]));
            ensure!(
                h.iter().all(|x| x.is_finite()),
                "nonfinite tunnel prism floor"
            );
            let dx = ((h[1] - h[0]) * (c[1] - a[1]) - (h[2] - h[0]) * (b[1] - a[1])) / cross;
            let dy = ((h[2] - h[0]) * (b[0] - a[0]) - (h[1] - h[0]) * (c[0] - a[0])) / cross;
            let mut sides = (0..3)
                .map(|i| Plane::Edge {
                    p: corners[i],
                    q: corners[(i + 1) % 3],
                    sign: cross.signum(),
                })
                .collect::<Vec<_>>();
            for top in [false, true] {
                sides.push(Plane::Floor {
                    a: [a[0], a[1], h[0]],
                    dx,
                    dy,
                    top,
                });
            }
            out.push(Prism {
                bounds: [
                    a[0].min(b[0]).min(c[0]),
                    a[1].min(b[1]).min(c[1]),
                    a[0].max(b[0]).max(c[0]),
                    a[1].max(b[1]).max(c[1]),
                ],
                bottom: h.into_iter().fold(f64::INFINITY, f64::min) - 1.,
                top: h.into_iter().fold(f64::NEG_INFINITY, f64::max) + 6.,
                sides,
            });
            ensure!(out.len() <= 65_536, "too many tunnel prisms");
        }
    }
    Ok(out)
}
pub struct Index {
    prisms: Vec<Prism>,
    cells: BTreeMap<(i32, i32), Vec<usize>>,
    lo: [i32; 2],
    hi: [i32; 2],
}
fn cell(x: f64) -> i32 {
    (x / 16.).floor() as i32
}
impl Index {
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.prisms.capacity() * std::mem::size_of::<Prism>()
            + self
                .prisms
                .iter()
                .map(|p| p.sides.capacity() * std::mem::size_of::<Plane>())
                .sum::<usize>()
            + self.cells.len() * 128
            + self
                .cells
                .values()
                .map(|v| v.capacity() * std::mem::size_of::<usize>())
                .sum::<usize>()
    }
    pub fn new(prisms: Vec<Prism>) -> Result<Self> {
        ensure!(prisms.len() <= 65_536, "too many tunnel prisms");
        let mut out = Self {
            prisms,
            cells: BTreeMap::new(),
            lo: [i32::MAX; 2],
            hi: [i32::MIN; 2],
        };
        let mut work = 0_usize;
        for (k, p) in out.prisms.iter().enumerate() {
            ensure!(
                p.bounds.iter().all(|x| x.is_finite() && x.abs() <= 1e9),
                "invalid tunnel prism bounds"
            );
            let [x0, y0, x1, y1] = p.bounds;
            let left = cell(x0);
            let right = cell(x1);
            let bottom = cell(y0);
            let top = cell(y1);
            let count = (right as i64 - left as i64 + 1) * (top as i64 - bottom as i64 + 1);
            ensure!(
                count <= MAX_WORK as i64,
                "tunnel prism exceeds index budget"
            );
            work = work.saturating_add(count as usize);
            ensure!(work <= MAX_WORK, "tunnel index exceeds preparation budget");
            out.lo = [out.lo[0].min(left), out.lo[1].min(bottom)];
            out.hi = [out.hi[0].max(right), out.hi[1].max(top)];
            for j in bottom..=top {
                for i in left..=right {
                    let x = i as f64 * 16.;
                    let y = j as f64 * 16.;
                    if p.sides[..3].iter().any(|s| {
                        s.at(x, 0., y)
                            .max(s.at(x + 16., 0., y))
                            .max(s.at(x, 0., y + 16.))
                            .max(s.at(x + 16., 0., y + 16.))
                            < -EPS
                    }) {
                        continue;
                    }
                    out.cells.entry((i, j)).or_default().push(k);
                }
            }
        }
        Ok(out)
    }
    fn near(&self, b: [f64; 4]) -> Result<Vec<usize>> {
        if self.prisms.is_empty() {
            return Ok(Vec::new());
        }
        let left = cell(b[0]).max(self.lo[0]);
        let right = cell(b[2]).min(self.hi[0]);
        let bottom = cell(b[1]).max(self.lo[1]);
        let top = cell(b[3]).min(self.hi[1]);
        if left > right || bottom > top {
            return Ok(Vec::new());
        }
        ensure!(
            (right as i64 - left as i64 + 1) * (top as i64 - bottom as i64 + 1) <= MAX_WORK as i64,
            "tunnel lookup exceeds preparation budget"
        );
        let mut seen = BTreeSet::new();
        let mut hits = Vec::new();
        // Source order is row-major cells, followed by first-seen prism order.
        for j in bottom..=top {
            for i in left..=right {
                if let Some(ids) = self.cells.get(&(i, j)) {
                    for &k in ids {
                        if seen.insert(k) {
                            hits.push(k);
                        }
                    }
                }
            }
        }
        Ok(hits)
    }
}
#[derive(Clone, Copy)]
struct Face {
    ids: [usize; 3],
    sided: bool,
    policy: Visibility,
    material: crate::MaterialFamily,
    role: crate::render_roles::Role,
}
#[derive(Clone, Copy)]
struct Memory {
    limit: usize,
    held: usize,
}
fn mesh_bytes(m: &Mesh) -> usize {
    std::mem::size_of::<Mesh>()
        + m.vertices.capacity() * std::mem::size_of::<Vertex>()
        + m.double_sided.capacity() * std::mem::size_of::<std::ops::Range<usize>>()
        + m.visibility.capacity() * std::mem::size_of::<VisibilityRange>()
        + m.materials.capacity() * std::mem::size_of::<crate::MaterialRange>()
        + m.render_roles.capacity() * std::mem::size_of::<crate::render_roles::Range>()
}
fn reserve<T>(
    to: &mut Vec<T>,
    required: usize,
    maximum: usize,
    other: usize,
    memory: Option<Memory>,
) -> Result<()> {
    if let Some(m) = memory {
        let next = if required > to.capacity() {
            required.max(to.capacity().saturating_mul(2)).min(maximum)
        } else {
            to.capacity()
        };
        ensure!(
            required <= next
                && m.held
                    .saturating_add(other)
                    // A growing Vec may allocate the replacement before the
                    // old block is released. Both belong to this cold phase.
                    .saturating_add(if next > to.capacity() {
                        to.capacity().saturating_mul(std::mem::size_of::<T>())
                    } else {
                        0
                    })
                    .saturating_add(next.saturating_mul(std::mem::size_of::<T>()))
                    <= m.limit,
            "R1 tunnel split phase byte limit"
        );
        if next > to.capacity() {
            to.try_reserve_exact(next - to.len())?;
        }
    }
    Ok(())
}
fn fan(
    r: &[usize],
    to: &mut Vec<Face>,
    sided: bool,
    policy: Visibility,
    material: crate::MaterialFamily,
    role: crate::render_roles::Role,
    memory: Option<(Memory, usize)>,
) -> Result<()> {
    ensure!(
        to.len().saturating_add(r.len().saturating_sub(2)) <= MAX_FACES,
        "tunnel cuts exceed face budget"
    );
    reserve(
        to,
        to.len().saturating_add(r.len().saturating_sub(2)),
        MAX_FACES,
        memory.map_or(0, |m| m.1),
        memory.map(|m| m.0),
    )?;
    for i in 1..r.len().saturating_sub(1) {
        to.push(Face {
            ids: [r[0], r[i], r[i + 1]],
            sided,
            policy,
            material,
            role,
        });
    }
    Ok(())
}
pub fn split(mesh: Mesh, index: &Index) -> Result<Mesh> {
    split_inner(mesh, index, None, None)
}
/// Same render-only cuts, bounded beside source/IR owners in the existing cold
/// component scratch phase. No physics layer is removed by these visibility cuts.
pub(crate) fn split_captured(mesh: Mesh, index: &Index, limit: usize) -> Result<Mesh> {
    if index.prisms.is_empty() {
        return Ok(mesh);
    }
    ensure!(
        limit <= 128 * 1024 * 1024,
        "R1 tunnel split phase allowance"
    );
    let temporary = temporary_bytes(&mesh, index, limit)?;
    let memory = Memory {
        limit,
        held: mesh_bytes(&mesh)
            .saturating_add(index.retained_bytes())
            .saturating_add(temporary),
    };
    ensure!(
        memory.held <= limit,
        "R1 tunnel split phase byte limit"
    );
    split_inner(mesh, index, Some(memory), None)
}
/// Same cutter and unchanged geometry, with private final-cast floor proof.
pub(crate) fn split_captured_witness(mesh:Mesh,index:&Index,limit:usize,witness:&mut Witness)->Result<Mesh>{
    if index.prisms.is_empty(){return Ok(mesh);}
    ensure!(limit<=128*1024*1024,"R1 tunnel split phase allowance");
    let temporary=temporary_bytes(&mesh,index,limit)?;
    let memory=Memory{limit,held:mesh_bytes(&mesh).saturating_add(index.retained_bytes()).saturating_add(temporary)};
    ensure!(memory.held<=limit,"R1 tunnel split phase byte limit");
    split_inner(mesh,index,Some(memory),Some(witness))
}
fn temporary_bytes(mesh: &Mesh, index: &Index, limit: usize) -> Result<usize> {
    const LIMIT: usize = 32 * 1024 * 1024;
    // near() owns a first-seen BTreeSet and a doubling Vec while clipping.
    // Reserve its complete worst-case index lookup separately, including node,
    // allocator and Vec slack, before making even the preflight lookup.
    let lookup = index.prisms.len().saturating_mul(144).saturating_add(1024);
    ensure!(lookup <= LIMIT, "R1 tunnel lookup temporary limit");
    ensure!(
        mesh_bytes(mesh)
            .saturating_add(index.retained_bytes())
            .saturating_add(lookup)
            <= limit,
        "R1 tunnel lookup phase byte limit"
    );
    ensure!(
        mesh.vertices.len().is_multiple_of(3) && mesh.vertices.len() <= MAX_VERTICES,
        "invalid or excessive tunnel cut input"
    );
    #[cfg(test)]
    let candidates = {
        let mut candidates = 0;
        for tri in mesh.vertices.as_chunks::<3>().0 {
            let points = tri.map(|v| v.position.map(f64::from));
            ensure!(
                points.iter().flatten().all(|v| v.is_finite()),
                "nonfinite tunnel cut input"
            );
            let b = Bounds::new(points);
            let n = index
                .near(b.map)?
                .into_iter()
                .filter(|&k| b.overlaps(&index.prisms[k]))
                .count();
            candidates = candidates.max(n);
        }
        candidates
    };
    // The lookup and ALL nested Source clip lists share this fixed ceiling.
    // Each live/growing list is checked by ClipBudget, rather than assuming
    // every nearby prism branches every earlier polygon five ways.
    let temporary = CLIP_BYTES;
    ensure!(lookup < temporary, "R1 tunnel clip lookup byte limit");
    #[cfg(test)]
    OBSERVED.with(|s| {
        let old = s.get();
        s.set((
            old.0.max(index.prisms.len()),
            old.1.max(candidates),
            old.2.max(temporary),
        ));
    });
    Ok(temporary)
}
#[cfg(test)]
thread_local! { static CLIP_OBSERVED:Cell<usize>=const {Cell::new(0)}; static OBSERVED: std::cell::Cell<(usize,usize,usize)> = const { std::cell::Cell::new((0,0,0)) }; }
struct Bounds {
    map: [f64; 4],
    lo: f64,
    hi: f64,
}
impl Bounds {
    fn new([a, b, c]: [[f64; 3]; 3]) -> Self {
        Self {
            map: [
                a[0].min(b[0]).min(c[0]),
                -a[2].max(b[2]).max(c[2]),
                a[0].max(b[0]).max(c[0]),
                -a[2].min(b[2]).min(c[2]),
            ],
            lo: a[1].min(b[1]).min(c[1]),
            hi: a[1].max(b[1]).max(c[1]),
        }
    }
    fn overlaps(&self, p: &Prism) -> bool {
        let [x0, y0, x1, y1] = self.map;
        let b = p.bounds;
        x0 <= b[2]
            && x1 >= b[0]
            && y0 <= b[3]
            && y1 >= b[1]
            && self.lo <= p.top
            && self.hi >= p.bottom
    }
}
fn split_inner(mesh: Mesh, index: &Index, mut memory: Option<Memory>, mut witness:Option<&mut Witness>) -> Result<Mesh> {
    mesh.validate_materials()?;
    crate::render_roles::validate(&mesh.render_roles, mesh.vertices.len())?;
    if index.prisms.is_empty() {
        return Ok(mesh);
    }
    ensure!(
        mesh.vertices.len().is_multiple_of(3) && mesh.vertices.len() <= MAX_VERTICES,
        "invalid or excessive tunnel cut input"
    );
    // Source ids retain their exact Float32 corners. Only intersections
    // require persistent doubles between clipping planes.
    let original = mesh.vertices.len();
    let mut points: Vec<[f64; 11]> = Vec::new();
    let read = |extra: &[[f64; 11]], id: usize| {
        if id >= original {
            return extra[id - original];
        }
        let v = &mesh.vertices[id];
        let [x, y, z] = v.position;
        let [a, b, c] = v.normal;
        let [r, g, b0] = v.color;
        let [u, w] = v.uv;
        [x, y, z, a, b, c, r, g, b0, u, w].map(f64::from)
    };
    let mut outside = Vec::new();
    let mut inside = Vec::new();
    let scratch = ClipBudget::new(if memory.is_some() {
        CLIP_BYTES - index.prisms.len().saturating_mul(144) - 1024
    } else {
        usize::MAX
    });
    let mut work = 0_usize;
    let mut sided = mesh.double_sided.iter().peekable();
    let mut policies = mesh.visibility.iter().peekable();
    let mut materials = mesh.materials.iter().peekable();
    let mut roles = mesh.render_roles.iter().peekable();
    for start in (0..mesh.vertices.len()).step_by(3) {
        while sided.peek().is_some_and(|r| r.end <= start) {
            sided.next();
        }
        let sided = sided.peek().is_some_and(|r| r.start <= start);
        while policies.peek().is_some_and(|r| r.vertices.end <= start) {
            policies.next();
        }
        let policy = policies
            .peek()
            .filter(|r| r.vertices.start <= start)
            .map_or(Visibility::default(), |r| r.policy);
        while materials.peek().is_some_and(|r| r.vertices.end <= start) {
            materials.next();
        }
        let material = materials
            .peek()
            .filter(|r| r.vertices.start <= start)
            .map_or(crate::MaterialFamily::default(), |r| r.family);
        while roles.peek().is_some_and(|r| r.vertices.end <= start) {
            roles.next();
        }
        let role = roles
            .peek()
            .filter(|r| r.vertices.start <= start)
            .map_or(crate::render_roles::Role::default(), |r| r.role);
        let ids = [start, start + 1, start + 2];
        let [a, b, c] = ids.map(|i| read(&points, i));
        ensure!([a,b,c].iter().flatten().all(|x|x.is_finite()),"nonfinite tunnel cut input");
        let bounds = Bounds::new([a, b, c].map(|p| [p[0], p[1], p[2]]));
        let mut parts = None;
        for k in index.near(bounds.map)? {
            let prism = &index.prisms[k];
            if !bounds.overlaps(prism) {
                continue;
            }
            let mut rest = ClipList::new(&scratch);
            let previous = match parts.take() {
                Some(parts) => parts,
                None => initial_parts(&ids, &scratch)?,
            };
            for part in previous {
                let mut saved = ClipList::new(&scratch);
                let mut kept = ClipList::copy(&part, &scratch)?;
                for plane in &prism.sides {
                    work = work.saturating_add(kept.len());
                    ensure!(work <= MAX_WORK, "tunnel split exceeds preparation budget");
                    let mut d = ClipList::new(&scratch);
                    d.reserve(kept.len())?;
                    for &i in kept.iter() {
                        let p = read(&points, i);
                        d.push(plane.at(p[0], p[1], -p[2]))?;
                    }
                    if d.iter().all(|v| *v >= -EPS) {
                        continue;
                    }
                    if d.iter().all(|v| *v <= EPS) {
                        kept.clear();
                        break;
                    }
                    let mut yes = ClipList::new(&scratch);
                    let mut no = ClipList::new(&scratch);
                    for i in 0..kept.len() {
                        let j = (i + 1) % kept.len();
                        let v = d[i];
                        let w = d[j];
                        if v >= -EPS {
                            yes.push(kept[i])?;
                        }
                        if v <= EPS {
                            no.push(kept[i])?;
                        }
                        if (v > EPS && w < -EPS) || (v < -EPS && w > EPS) {
                            ensure!(
                                original + points.len() < MAX_VERTICES,
                                "tunnel intersections exceed preparation budget"
                            );
                            let a = read(&points, kept[i]);
                            let b = read(&points, kept[j]);
                            let t = v / (v - w);
                            let id = original + points.len();
                            reserve(
                                &mut points,
                                id + 1 - original,
                                MAX_VERTICES - original,
                                (outside.capacity() + inside.capacity())
                                    * std::mem::size_of::<Face>(),
                                memory,
                            )?;
                            points.push(std::array::from_fn(|k| a[k] + t * (b[k] - a[k])));
                            yes.push(id)?;
                            no.push(id)?;
                        }
                    }
                    saved.push(no)?;
                    kept = yes;
                }
                if kept.len() < 3 {
                    rest.push(part)?;
                } else {
                    fan(
                        &kept,
                        &mut inside,
                        sided,
                        Visibility {
                            earth_bore: true,
                            ..policy
                        },
                        material,
                        role,
                        memory.map(|m| {
                            (
                                m,
                                points.capacity() * 88
                                    + outside.capacity() * std::mem::size_of::<Face>(),
                            )
                        }),
                    )?;
                    rest.extend(saved)?;
                }
                ensure!(rest.len() <= 65_536, "too many tunnel split parts");
            }
            parts = Some(rest);
            if parts.as_ref().is_some_and(|p| p.is_empty()) {
                break;
            }
        }
        let final_parts = match parts {
            Some(parts) => parts,
            None => initial_parts(&ids, &scratch)?,
        };
        for part in final_parts {
            fan(
                &part,
                &mut outside,
                sided,
                policy,
                material,
                role,
                memory.map(|m| {
                    (
                        m,
                        points.capacity() * 88 + inside.capacity() * std::mem::size_of::<Face>(),
                    )
                }),
            )?;
        }
    }
    debug_assert_eq!(scratch.used.get(), 0, "all per-triangle clip lists retired");
    #[cfg(test)]
    CLIP_OBSERVED.with(|s| s.set(s.get().max(scratch.peak.get())));
    if inside.is_empty() {
        return Ok(mesh);
    }
    // Original corners remain live through output. Count actual contiguous
    // ranges in emission order, avoiding four face-sized temporary arrays.
    let mut ranges = [0usize; 4];
    let mut previous: Option<&Face> = None;
    for f in outside.iter().chain(&inside) {
        ranges[0] += usize::from(f.sided && previous.is_none_or(|p| !p.sided));
        ranges[1] += usize::from(f.policy != Visibility::default() && previous.is_none_or(|p| p.policy != f.policy));
        ranges[2] += usize::from(f.material != crate::MaterialFamily::default() && previous.is_none_or(|p| p.material != f.material));
        ranges[3] += usize::from(f.role != crate::render_roles::Role::Opaque && previous.is_none_or(|p| p.role != f.role));
        previous = Some(f);
    }
    let range_bytes = ranges[0]*size_of::<std::ops::Range<usize>>()
        + ranges[1]*size_of::<VisibilityRange>() + ranges[2]*size_of::<crate::MaterialRange>()
        + ranges[3]*size_of::<crate::render_roles::Range>();
    if let Some(m) = memory.as_mut() {
        ensure!(scratch.used.get() == 0, "tunnel clip lists still live");
        m.held = index.retained_bytes().saturating_add(mesh_bytes(&mesh))
            .checked_add(size_of::<Mesh>() + size_of::<ClipBudget>())
            .context("tunnel fixed output metadata")?;
    }
    // The old witness is already an external Stage owner. Prepay the entire
    // replacement allocation beside all live points/faces and upcoming output.
    // Only actual visible floor faces get proof; hidden bore interiors do not.
    if let Some(w)=witness.as_mut(){
        let count=outside.iter().chain(&inside).filter(|f| f.role.ground_level()==Some(0)&&f.policy.visible(true,false)).count();
        work=work.checked_add(count.checked_mul(10).context("bore witness work overflow")?).context("bore witness work overflow")?;
        ensure!(work<=MAX_WORK,"tunnel cuts exceed work budget");
        let old=w.retained_bytes();
        let needed=w.triangles.len().checked_add(count).context("bore witness count overflow")?;
        let quote=needed.max(w.triangles.capacity()).checked_mul(72).context("bore witness bytes overflow")?;
        if let Some(m)=memory{
            let faces=outside.len()+inside.len();
            let live=points.capacity()*88+(outside.capacity()+inside.capacity())*size_of::<Face>()+faces*3*size_of::<Vertex>()+range_bytes;
            ensure!(m.held.checked_add(live).and_then(|b|b.checked_add(quote)).is_some_and(|b|b<=m.limit),"bore witness output overlap");
        }
        w.triangles.try_reserve_exact(count)?;
        if let Some(m)=memory.as_mut(){m.held=m.held.checked_add(w.retained_bytes()-old).context("bore witness retained overlap")?;}
    }
    let mut out = Mesh::default();
    if let Some(m) = memory {
        let faces = outside.len().saturating_add(inside.len());
        let peak = m
            .held
            .saturating_add(points.capacity() * 88)
            .saturating_add((outside.capacity() + inside.capacity()) * std::mem::size_of::<Face>())
            .saturating_add(faces.saturating_mul(3 * std::mem::size_of::<Vertex>()).saturating_add(range_bytes));
        ensure!(peak <= m.limit, "R1 tunnel split output overlap limit");
        out.vertices.try_reserve_exact(faces * 3)?;
        out.double_sided.try_reserve_exact(ranges[0])?;
        out.visibility.try_reserve_exact(ranges[1])?;
        out.materials.try_reserve_exact(ranges[2])?;
        out.render_roles.try_reserve_exact(ranges[3])?;
    }
    for face in outside.into_iter().chain(inside) {
        if face.role.ground_level()==Some(0)&&face.policy.visible(true,false)&&let Some(w)=witness.as_mut(){
            w.triangles.push(face.ids.map(|id|{let p=read(&points, id);[p[0],p[1],p[2]]}));
        }
        let start = out.vertices.len();
        for id in face.ids {
            let p = read(&points, id);
            out.vertices.push(Vertex {
                position: [p[0] as f32, p[1] as f32, p[2] as f32],
                normal: [p[3] as f32, p[4] as f32, p[5] as f32],
                color: [p[6] as f32, p[7] as f32, p[8] as f32],
                uv: [p[9] as f32, p[10] as f32],
            });
        }
        if face.sided {
            if let Some(last) = out.double_sided.last_mut().filter(|r| r.end == start) {
                last.end = start + 3;
            } else {
                out.double_sided.push(start..start + 3);
            }
        }
        if face.policy != Visibility::default() {
            if let Some(last) = out
                .visibility
                .last_mut()
                .filter(|r| r.vertices.end == start && r.policy == face.policy)
            {
                last.vertices.end = start + 3;
            } else {
                out.visibility.push(VisibilityRange {
                    vertices: start..start + 3,
                    policy: face.policy,
                });
            }
        }
        if face.role != crate::render_roles::Role::Opaque {
            if let Some(last) = out
                .render_roles
                .last_mut()
                .filter(|r| r.vertices.end == start && r.role == face.role)
            {
                last.vertices.end = start + 3;
            } else {
                out.render_roles.push(crate::render_roles::Range {
                    vertices: start..start + 3,
                    role: face.role,
                });
            }
        }
        if face.material != crate::MaterialFamily::default() {
            if let Some(last) = out
                .materials
                .last_mut()
                .filter(|r| r.vertices.end == start && r.family == face.material)
            {
                last.vertices.end = start + 3;
            } else {
                out.materials.push(crate::MaterialRange {
                    vertices: start..start + 3,
                    family: face.material,
                });
            }
        }
    }
    debug_assert_eq!(ranges,[out.double_sided.len(),out.visibility.len(),out.materials.len(),out.render_roles.len()]);
    Ok(out)
}

#[cfg(test)]
mod capture_tests {
    use super::*;
    #[test]
    fn clip_lists_charge_growth_nested_owners_and_partial_iteration() {
        let budget = ClipBudget::new(95);
        let mut list = ClipList::copy(&[1usize, 2, 3, 4], &budget).unwrap();
        assert_eq!(budget.used.get(), 32);
        assert!(
            list.push(5).is_err(),
            "old32 plus new64 must fit before growth"
        );
        assert_eq!(&*list, &[1, 2, 3, 4]);
        assert_eq!(budget.used.get(), 32);
        drop(list);
        assert_eq!(budget.used.get(), 0);
        let budget = ClipBudget::new(256);
        let mut outer = ClipList::new(&budget);
        outer
            .push(ClipList::copy(&[1usize, 2, 3], &budget).unwrap())
            .unwrap();
        outer
            .push(ClipList::copy(&[4usize, 5, 6], &budget).unwrap())
            .unwrap();
        let mut iter = outer.into_iter();
        let first = iter.next().unwrap();
        assert_eq!(budget.used.get(), 192);
        drop(iter);
        assert_eq!(
            budget.used.get(),
            32,
            "unfinished nested iterator retains and drops real owners"
        );
        drop(first);
        assert_eq!(budget.used.get(), 0);
    }
    #[test]
    fn actual_police_cell_source_keeps_complete_tunnels_within_capture_budget() {
        use crate::{
            AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes,
            tile_sources::TileSources,
        };
        use std::{
            future::Future,
            path::PathBuf,
            sync::Arc,
            task::{Context, Poll, Waker},
        };
        struct Disk(PathBuf);
        impl AssetSource for Disk {
            async fn read(&self, p: &str) -> Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(p))?)
            }
        }
        fn ready<T>(f: impl Future<Output = T>) -> T {
            let mut f = std::pin::pin!(f);
            match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate real file source"),
            }
        }
        let files =
            Disk(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let context = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        OBSERVED.with(|s| s.set((0, 0, 0)));
        let tile = ready(TileBytes::fetch(&files, &index, TileId(54, 62)))
            .unwrap()
            .build_r1(index.clone(), Some(context), None, || false)
            .unwrap();
        let ir = tile.physics.as_ref().unwrap().as_ref().unwrap();
        assert!(ir.stats().triangles > 0 && ir.retained_bytes() <= 32 * 1024 * 1024);
        assert!(
            tile.chunks.iter().any(|c| c.visibility.earth_bore),
            "actual underground earth visibility survives"
        );
        let observed = OBSERVED.with(std::cell::Cell::get);
        println!(
            "actual54_62 tunnel scratch total/local-prisms/bytes={observed:?}, IR={:?}, render-cpu={}",
            ir.stats(),
            tile.cpu_budget_bytes
        );
        assert_eq!(observed.0, 6, "same real cell route tile");
        assert!(observed.1 < observed.0 && observed.2 <= 32 * 1024 * 1024);
    }
    #[test]
    fn bounded_visibility_split_preserves_complete_attributes_and_refuses_overlap() {
        let polys = vec![vec![vec![[0., 0.], [8., 0.], [8., 8.], [0., 8.]]]];
        let index = Index::new(prisms(&polys, |_, _| 0.).unwrap()).unwrap();
        let make = || Mesh {
            vertices: [[-2., 3., -4.], [10., 3., -4.], [4., 3., -10.]]
                .map(|position| Vertex {
                    position,
                    normal: [0., 1., 0.],
                    color: [0.1, 0.2, 0.3],
                    uv: [0.4, 0.5],
                })
                .to_vec(),
            materials: vec![crate::MaterialRange {
                vertices: 0..3,
                family: crate::MaterialFamily::TunnelWall,
            }],
            render_roles: vec![crate::render_roles::Range {
                vertices: 0..3,
                role: crate::render_roles::Role::GroundBase,
            }],
            ..Default::default()
        };
        let old = split(make(), &index).unwrap();
        let new = split_captured(make(), &index, 128 * 1024 * 1024).unwrap();
        let mut witness=Witness::default();
        let traced=split_captured_witness(make(),&index,128*1024*1024,&mut witness).unwrap();
        assert_eq!(bytemuck::cast_slice::<_,u8>(&new.vertices),bytemuck::cast_slice::<_,u8>(&traced.vertices),"proof capture changes no original attribute");
        assert!(!witness.triangles().is_empty());
        let expected=traced.vertices.as_chunks::<3>().0.iter().enumerate().filter(|(i,_)|traced.visibility.iter().find(|r|r.vertices.contains(&(i*3))).map_or(Visibility::default(),|r|r.policy).visible(true,false)).map(|(_,t)|t.map(|v|v.position.map(f32::to_bits))).collect::<Vec<_>>();
        assert_eq!(witness.triangles().iter().map(|t|t.map(|p|p.map(|v|(v as f32).to_bits()))).collect::<Vec<_>>(),expected,"every visible final triangle maps to its actual pre-cast corners");
        assert!(split_captured_witness(make(),&index,1,&mut Witness::default()).is_err(),"proof remains inside the unchanged actual overlap budget");
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&old.vertices),
            bytemuck::cast_slice::<_, u8>(&new.vertices)
        );
        assert_eq!(old.double_sided, new.double_sided);
        assert_eq!(old.visibility.len(), new.visibility.len());
        for (a, b) in old.visibility.iter().zip(&new.visibility) {
            assert_eq!(a.vertices, b.vertices);
            assert_eq!(a.policy, b.policy);
        }
        assert_eq!(old.materials.len(), new.materials.len());
        assert_eq!(old.render_roles.len(), new.render_roles.len());
        assert!(new.visibility.iter().any(|r| r.policy.earth_bore));
        assert!(split_captured(make(), &index, 100).is_err());
    }
}
