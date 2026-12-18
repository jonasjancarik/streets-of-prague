//! Genuine Source label/outline cut paired with the current immutable Page.
//! No collision/support geometry or default/unrequested World is changed.
use super::*;
use crate::{Vertex as GeneralVertex, chunks::Chunk};
// The paired cold recipe prepares the complete water surface, Source Base and
// original Page cut. Its finite work envelope is separate from Surface-only.
pub const WORK: u64 = 20_000_000;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub full_base_vertices: usize,
    pub full_base_indices: usize,
    pub kept_triangles: usize,
    pub boundary_vertices: usize,
    pub boundary_indices: usize,
    /// Net additional Source cut vertices before exact indexing.
    pub source_boundary_vertices: usize,
    pub native_water_triangles: usize,
    pub retained_bytes: usize,
}
pub struct Kept {
    pub chunk: usize,
    pub indices: Indices,
    pub original_count: Option<u32>,
}
pub struct Boundary {
    pub chunk: usize,
    pub vertices: Vec<GeneralVertex>,
    /// Empty selects the exact trimmed, nonindexed original triangle stream.
    pub indices: Indices,
}
pub struct Pair {
    chunks: Weak<Vec<Chunk>>,
    pub kept: Vec<Kept>,
    pub boundary: Vec<Boundary>,
    pub base: Part,
    pub stats: Stats,
    pub depth_front: bool,
}
impl Pair {
    pub fn chunk_owner(&self) -> Weak<Vec<Chunk>> {
        self.chunks.clone()
    }
    pub fn matches(&self, chunks: &Weak<Vec<Chunk>>) -> bool {
        self.chunks.strong_count() > 0 && self.chunks.ptr_eq(chunks)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.kept.capacity() * size_of::<Kept>()
            + self
                .kept
                .iter()
                .map(|p| p.indices.retained_bytes())
                .sum::<usize>()
            + self.boundary.capacity() * size_of::<Boundary>()
            + self
                .boundary
                .iter()
                .map(|p| {
                    p.vertices.capacity() * size_of::<GeneralVertex>() + p.indices.retained_bytes()
                })
                .sum::<usize>()
            + self.base.retained_bytes()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.kept.iter().map(|p| p.indices.bytes().len()).sum::<usize>()
            + self
                .boundary
                .iter()
                .map(|p| p.vertices.len() * size_of::<GeneralVertex>() + p.indices.bytes().len())
                .sum::<usize>()
            + self.base.gpu_bytes()
    }
}
struct Wet<'a>(&'a [Polygon]);
impl g::CutSource for Wet<'_> {
    type Error = anyhow::Error;
    fn label(&mut self, x: f64, y: f64) -> Result<u8> {
        Ok(u8::from(
            self.0.iter().any(|p| crate::bounded::in_polygon(p, x, y)),
        ))
    }
}
struct Slice {
    kept: Vec<Kept>,
    boundary: Vec<Boundary>,
    dropped: usize,
}
impl Slice {
    fn bytes(&self) -> usize {
        self.kept.capacity() * size_of::<Kept>()
            + self
                .kept
                .iter()
                .map(|p| p.indices.retained_bytes())
                .sum::<usize>()
            + self.boundary.capacity() * size_of::<Boundary>()
            + self
                .boundary
                .iter()
                .map(|p| {
                    p.vertices.capacity() * size_of::<GeneralVertex>() + p.indices.retained_bytes()
                })
                .sum::<usize>()
    }
}
/// The temporary extra value is the exact original triangle ordinal. All three
/// corners share it, so Source interpolation preserves the ordinal exactly.
/// Heights and EVERY original attribute come from that original triangle plane.
fn slice(
    chunks: &[Chunk],
    water: &[Polygon],
    wet: bool,
    external: usize,
    m: &mut Meter<'_>,
    separate_page: bool,
) -> Result<Slice> {
    let n = chunks
        .iter()
        .filter(|c| c.role == crate::render_roles::Role::GroundBase)
        .try_fold(0usize, |n, c| n.checked_add(c.indices.len() / 3))
        .context("water original triangle count")?;
    // A native Page can reference more original faces than the cutter can
    // create vertices. Each reference still costs at least 12 work units.
    // Charge all three census arrays before allocation. Only the touched
    // subset below creates cutter vertices, with its own unchanged limits.
    let max_faces = if separate_page { WORK / 12 } else { 131072 };
    ensure!(n as u64 <= max_faces, "water original triangle census bound: {n} > {max_faces}");
    let fixed = n.checked_mul(size_of::<(usize, [u32; 3])>() + 1 + size_of::<usize>())
        .and_then(|bytes| bytes.checked_add(water.len().checked_mul(32)?))
        .context("water original census bytes")?;
    m.phase(external.checked_add(fixed).and_then(|n| n.checked_add(65536))
        .context("water original census overlap")?)?;
    let mut boxes = Vec::new();
    boxes.try_reserve_exact(water.len())?;
    for p in water {
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for q in p.iter().flatten() {
            m.work(2)?;
            b[0] = b[0].min(q[0]);
            b[1] = b[1].min(q[1]);
            b[2] = b[2].max(q[0]);
            b[3] = b[3].max(q[1]);
        }
        boxes.push(b);
    }
    let index_limits = g::IndexLimits {
        shared: g::Limits {
            bytes: m
                .budget
                .preparation_bytes
                .checked_sub(external + fixed + m.external)
                .context("water boundary index overlap")?,
            work: m.work_limit
                .checked_sub(m.stats.work)
                .context("water boundary index work")?,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut index =
        kernel(g::StepIndex::new(water, index_limits)).context("water actual outline index")?;
    m.work(index.work())?;
    m.phase(external + fixed + index.peak_bytes())?;
    let mut index_work = index.work();
    let mut origins = Vec::new();
    origins.try_reserve_exact(n)?;
    let mut old_kept = Vec::new();
    old_kept.try_reserve_exact(n)?;
    let mut known_dropped = 0;
    let mut touched = Vec::new();
    touched.try_reserve_exact(n)?;
    for (ci, c) in chunks
        .iter()
        .enumerate()
        .filter(|(_, c)| c.role == crate::render_roles::Role::GroundBase)
    {
        for tri in c.indices.as_chunks::<3>().0 {
            m.work(12)?;
            let mut b = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for &i in tri {
                let p = c
                    .vertices
                    .get(i as usize)
                    .context("water original base index")?
                    .position;
                ensure!(
                    p.into_iter().all(f32::is_finite),
                    "water original finite base"
                );
                let [x, y] = [f64::from(p[0]), -f64::from(p[2])];
                b[0] = b[0].min(x);
                b[1] = b[1].min(y);
                b[2] = b[2].max(x);
                b[3] = b[3].max(y);
            }
            let mut near = false;
            for q in &boxes {
                m.work(4)?;
                if b[0] <= q[2] + 1e-7
                    && b[2] >= q[0] - 1e-7
                    && b[1] <= q[3] + 1e-7
                    && b[3] >= q[1] - 1e-7
                {
                    near = true;
                    break;
                }
            }
            // Only a boundary can change the label within a complete triangle.
            // Preserve an original face when the genuine outline index proves
            // its entire AABB boundary-disjoint; intersecting faces still use
            // the unchanged Source cutter below.
            let side = if near {
                let hits = kernel(index.near([b[0] - 1e-7, b[1] - 1e-7, b[2] + 1e-7, b[3] + 1e-7]))
                    .context("water outline query")?;
                m.work(index.work() - index_work)?;
                index_work = index.work();
                m.phase(external + fixed + hits.peak_bytes)?;
                if hits.ids().is_empty() {
                    let p = c.vertices[tri[0] as usize].position;
                    let mut inside = false;
                    for polygon in water {
                        m.work(polygon.iter().map(Vec::len).sum::<usize>() as u64)?;
                        if crate::bounded::in_polygon(polygon, f64::from(p[0]), -f64::from(p[2])) {
                            inside = true;
                            break;
                        }
                    }
                    Some(inside)
                } else {
                    None
                }
            } else {
                Some(false)
            };
            let id = origins.len();
            origins.push((ci, *tri));
            old_kept.push(side == Some(wet));
            known_dropped += usize::from(side.is_some_and(|s| s != wet));
            if side.is_none() {
                touched.push(id);
            }
        }
    }
    drop(index);
    ensure!(
        touched.len() <= 131072 / 3,
        "water actual boundary corner bound"
    );
    m.phase(external + fixed + touched.len() * 3 * 40 + 65536)?;
    let mut input = g::Geometry {
        extra: Some(Vec::new()),
        ..Default::default()
    };
    input.positions.try_reserve_exact(touched.len() * 3)?;
    input.indices.try_reserve_exact(touched.len() * 3)?;
    input
        .extra
        .as_mut()
        .unwrap()
        .try_reserve_exact(touched.len() * 3)?;
    for id in touched {
        let (ci, tri) = origins[id];
        let first = input.positions.len();
        for i in tri {
            let p = chunks[ci].vertices[i as usize].position;
            input.positions.push([f64::from(p[0]), 0., f64::from(p[2])]);
            input.extra.as_mut().unwrap().push(id as f64);
        }
        input.indices.extend([first, first + 1, first + 2]);
    }
    let limits = g::Limits {
        vertices: 131072,
        indices: 786432,
        bytes: m
            .budget
            .preparation_bytes
            .checked_sub(external + fixed + m.external)
            .context("water base cut overlap")?,
        work: m.work_limit
            .checked_sub(m.stats.work)
            .context("water base cut work")?,
    };
    let p = g::Prepared {
        geometry: input,
        work: 0,
        peak_bytes: 0,
        passes: 0,
    };
    let a = kernel(g::prepare_cut(p, water.to_vec(), &mut Wet(water), limits))
        .context("water bounded original-triangle cut")?;
    m.work(a.prepared.work)?;
    m.phase(external + fixed + a.prepared.peak_bytes)?;
    let geometry = a.prepared.geometry;
    let extras = geometry
        .extra
        .as_ref()
        .context("water triangle provenance")?;
    let mut out = Slice {
        kept: Vec::new(),
        boundary: Vec::new(),
        dropped: known_dropped,
    };
    out.kept.try_reserve_exact(chunks.len())?;
    out.boundary.try_reserve_exact(chunks.len())?;
    // Fixed chunk order; one retained index buffer per unchanged source cohort.
    for (ci, c) in chunks
        .iter()
        .enumerate()
        .filter(|(_, c)| c.role == crate::render_roles::Role::GroundBase)
    {
        let _ = c;
        out.kept.push(Kept {
            chunk: ci,
            indices: Indices::new(Vec::new()),
            original_count: None,
        });
        out.boundary.push(Boundary {
            chunk: ci,
            vertices: Vec::new(),
            indices: Indices::new(Vec::new()),
        });
    }
    // Classify immutable cutter faces once, then reserve their EXACT raw
    // boundary capacities. Geometric Vec growth must not consume the retained
    // output envelope before the existing lossless indexer can run.
    // Raw faces are transient and may be larger than the indexed packet.
    // Charge their exact capacity below before each allocation.
    let raw_limit = m.budget.retained_bytes.clamp(OUTPUT_BYTES, PAIR_LIMIT);
    let face_count=geometry.indices.len()/3;
    m.phase(external+fixed+geometry.retained_bytes()+2*OUTPUT_BYTES+face_count+chunks.len()*size_of::<usize>())?;
    let mut classes=Vec::<u8>::new();classes.try_reserve_exact(face_count)?;
    let mut raw_counts=Vec::<usize>::new();raw_counts.try_reserve_exact(chunks.len())?;
    m.work(chunks.len() as u64)?;raw_counts.resize(chunks.len(),0);
    let scratch=classes.capacity()+raw_counts.capacity()*size_of::<usize>();
    let fixed=fixed.checked_add(scratch).context("water classification storage")?;
    m.phase(external+fixed+geometry.retained_bytes()+2*OUTPUT_BYTES)?;
    for ids in geometry.indices.as_chunks::<3>().0 {
        m.work(8)?;
        let k = extras[ids[0]];
        ensure!(
            k.is_finite() && k >= 0. && k.fract() == 0. && ids.iter().all(|&i| extras[i] == k),
            "water exact original triangle provenance"
        );
        let (ci, original) = *origins
            .get(k as usize)
            .context("water original triangle ordinal")?;
        ensure!(
            ids.iter().all(|&i| a.sides[i] == a.sides[ids[0]]),
            "water complete cut side"
        );
        if (a.sides[ids[0]] == 1) != wet {
            out.dropped += 1;
            classes.push(0);
            continue;
        }
        m.phase(external + fixed + geometry.retained_bytes() + 2 * OUTPUT_BYTES)?;
        let t = original.map(|i| chunks[ci].vertices[i as usize]);
        // Source joining may rotate the three corners without changing the face.
        // Reuse the exact original indexed face for all three cyclic orders.
        let same = (0..3).any(|rotation| {
            (0..3).all(|j| {
                geometry.positions[ids[j]][0] == f64::from(t[(j + rotation) % 3].position[0])
                    && geometry.positions[ids[j]][2] == f64::from(t[(j + rotation) % 3].position[2])
            })
        });
        if same { old_kept[k as usize]=true; classes.push(1); }
        else { raw_counts[ci]=raw_counts[ci].checked_add(3).context("water exact boundary count")?;classes.push(2); }
    }
    for i in 0..out.boundary.len() {
        let count=raw_counts[out.boundary[i].chunk];
        let bytes=count.checked_mul(size_of::<GeneralVertex>()).context("water exact boundary bytes")?;
        let planned=out.bytes().checked_add(bytes).context("water exact output bytes")?;
        check_raw_capacity(planned, raw_limit)?;
        m.phase(external+fixed+geometry.retained_bytes()+a.sides.capacity()*2+planned)?;
        out.boundary[i].vertices.try_reserve_exact(count)?;
        m.phase(external+fixed+geometry.retained_bytes()+a.sides.capacity()*2+out.bytes())?;
        ensure!(out.bytes()<=raw_limit,"water actual boundary capacity");
    }
    for (ids,&class) in geometry.indices.as_chunks::<3>().0.iter().zip(&classes) {
        if class!=2 {continue;}
        m.work(1)?;
        let k=extras[ids[0]] as usize;
        let (ci,original)=origins[k];
        let t=original.map(|i|chunks[ci].vertices[i as usize]);
        let vertices=&mut out.boundary.iter_mut().find(|p|p.chunk==ci).context("water counted boundary chunk")?.vertices;
            for &i in ids {
                m.work(48)?;
                let p = geometry.positions[i];
                let [a, b, c] = t.map(|v| [f64::from(v.position[0]), f64::from(v.position[2])]);
                let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
                ensure!(den != 0., "water actual represented base plane");
                let u = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[2] - c[1])) / den;
                let v = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[2] - c[1])) / den;
                let w = [u, v, 1. - u - v];
                let mix = |f: fn(GeneralVertex) -> f32| -> f32 {
                    (0..3).map(|k| w[k] * f64::from(f(t[k]))).sum::<f64>() as f32
                };
                vertices.push(GeneralVertex {
                    position: [p[0] as f32, mix(|v| v.position[1]), p[2] as f32],
                    normal: std::array::from_fn(|j| {
                        (0..3)
                            .map(|k| w[k] * f64::from(t[k].normal[j]))
                            .sum::<f64>() as f32
                    }),
                    color: std::array::from_fn(|j| {
                        (0..3).map(|k| w[k] * f64::from(t[k].color[j])).sum::<f64>() as f32
                    }),
                    uv: std::array::from_fn(|j| {
                        (0..3).map(|k| w[k] * f64::from(t[k].uv[j])).sum::<f64>() as f32
                    }),
                });
            }
    }
    ensure!(out.boundary.iter().all(|p|p.vertices.len()==raw_counts[p.chunk]),"water counted boundary cardinality");
    ensure!(out.bytes()<=raw_limit,"water emitted boundary capacity");
    drop(classes);drop(raw_counts);
    let fixed=fixed.checked_sub(scratch).context("water classification release")?;
    // The census visits every original triangle once in chunk/index order.
    // All-true means the original index stream itself, including duplicates.
    // Allocate and copy only mixed rows, in the same order as the census.
    let mut at = 0;
    let mut live = external + fixed + geometry.retained_bytes() + a.sides.capacity() * 2 + out.bytes();
    for p in &mut out.kept {
        let words = &chunks[p.chunk].indices;
        ensure!(words.len().is_multiple_of(3), "water original triangle words");
        let end = at + words.len() / 3;
        let keep = old_kept.get(at..end).context("water original face range")?;
        at = end;
        m.work(keep.len() as u64 + 1)?;
        let count = keep.iter().filter(|&&k| k).count();
        if count == keep.len() {
            p.original_count = Some(words.len().try_into()?);
        } else if count != 0 {
            m.phase(live + count * 3 * size_of::<u32>())?;
            p.indices.words.try_reserve_exact(count * 3)?;
            live += p.indices.retained_bytes();
            m.phase(live)?;
            for (&kept, tri) in keep.iter().zip(words.as_chunks::<3>().0) {
                m.work(1)?;
                if kept {
                    m.work(3)?;
                    p.indices.words.extend_from_slice(tri);
                }
            }
        }
    }
    ensure!(at == old_kept.len(), "water complete original face census");
    drop(origins);
    drop(old_kept);
    for i in 0..out.boundary.len() {
        // The entire raw slice stays owned until the new indexed row is ready.
        let live =
            external + fixed + geometry.retained_bytes() + a.sides.capacity() * 2 + out.bytes();
        index_boundary(&mut out.boundary[i], live, m)?;
    }
    for i in 0..out.kept.len(){let live=external+fixed+geometry.retained_bytes()+a.sides.capacity()*2+out.bytes();out.kept[i].indices.seal(live,m)?;}
    for i in 0..out.boundary.len(){let live=external+fixed+geometry.retained_bytes()+a.sides.capacity()*2+out.bytes();out.boundary[i].indices.seal(live,m)?;}
    out.kept
        .retain(|p| p.original_count.is_some() || !p.indices.is_empty());
    out.boundary.retain(|p| !p.vertices.is_empty());
    m.phase(external+fixed+geometry.retained_bytes()+a.sides.capacity()*2+out.bytes()
        +out.kept.len()*size_of::<Kept>()+out.boundary.len()*size_of::<Boundary>())?;
    out.kept=std::mem::take(&mut out.kept).into_boxed_slice().into_vec();
    out.boundary=std::mem::take(&mut out.boundary).into_boxed_slice().into_vec();
    Ok(out)
}
fn check_raw_capacity(planned: usize, limit: usize) -> Result<()> {
    ensure!(planned <= limit, "water base boundary/index output: exact raw {planned} > {limit}");
    Ok(())
}
/// Lossless indexing of the complete original 44-byte attributes. Triangle order,
/// winding, signed zero, normals, colour and UV seams all remain bit-identical.
fn index_boundary(p: &mut Boundary, live: usize, m: &mut Meter<'_>) -> Result<()> {
    type Entry = ([u32; 11], usize);
    let n = p.vertices.len();
    ensure!(
        p.indices.is_empty() && n.is_multiple_of(3),
        "water raw boundary triangles"
    );
    // Raw output is already bounded by the paired raw limit. Quote old + worst-case new
    // vertices/indices, sorted lookup entries and all three Vec headers BEFORE
    // allocating; the old raw row is released only after the new row is complete.
    let temporary = n
        .checked_mul(size_of::<Entry>() + size_of::<GeneralVertex>() + size_of::<u32>())
        .and_then(|b| {
            b.checked_add(
                size_of::<Vec<Entry>>() + size_of::<Vec<GeneralVertex>>() + size_of::<Vec<u32>>(),
            )
        })
        .context("water boundary indexing bytes")?;
    m.phase(
        live.checked_add(temporary)
            .context("water boundary indexing overlap")?,
    )?;
    m.work(n as u64 * 11)?;
    let mut entries = Vec::new();
    entries.try_reserve_exact(n)?;
    for (old, v) in p.vertices.iter().enumerate() {
        entries.push((crate::chunks::vertex_key(v, false), old));
    }
    // Compare the full eleven-word key in one pass. Stop fetching words
    // at the first difference and charge every word actually compared.
    let mut compared = 0_u64;
    entries.sort_unstable_by(|a, b| {
        for k in 0..11 {
            compared += 1;
            let order = a.0[k].cmp(&b.0[k]);
            if !order.is_eq() {
                return order;
            }
        }
        std::cmp::Ordering::Equal
    });
    m.work(compared + n as u64 * 3)?;
    let count =
        entries.windows(2).filter(|p| p[0].0 != p[1].0).count() + usize::from(!entries.is_empty());
    // Both representations own the same Boundary/Vec headers. Index only when
    // its exact retained payload is smaller than the trimmed original stream.
    // The prequoted worst-case construction also covers raw old/new overlap.
    if count * size_of::<GeneralVertex>() + n * size_of::<u32>() >= n * size_of::<GeneralVertex>() {
        drop(entries);
        p.vertices = std::mem::take(&mut p.vertices)
            .into_boxed_slice()
            .into_vec();
        return Ok(());
    }
    let mut vertices = Vec::new();
    vertices.try_reserve_exact(count)?;
    let mut indices = Vec::new();
    indices.try_reserve_exact(n)?;
    indices.resize(n, 0_u32);
    let mut last = None;
    let mut id = 0;
    for (key, old) in entries {
        if last != Some(key) {
            id = vertices.len().try_into()?;
            vertices.push(p.vertices[old]);
            last = Some(key);
        }
        indices[old] = id;
    }
    p.vertices = vertices;
    p.indices = Indices::new(indices);
    Ok(())
}
pub(super) fn compact(part: &mut Part, external: usize, m: &mut Meter<'_>) -> Result<()> {
    // Exact 16-byte equality only. No face removal, quantization or new position.
    let n = part.vertices.len();
    m.phase(external + part.retained_bytes() + n * (24 + 1 + 4 + 16))?;
    let mut used = Vec::new();
    used.try_reserve_exact(n)?;
    used.resize(n, false);
    ensure!(!part.indices.is_u16(),"water compaction requires unsealed indices");
    for i in part.indices.iter() {
        *used.get_mut(i as usize).context("water Base index")? = true;
    }
    let mut entries = Vec::new();
    entries.try_reserve_exact(n)?;
    for (i, v) in part.vertices.iter().enumerate() {
        if used[i] {
            entries.push((
                [
                    v.position[0].to_bits(),
                    v.position[1].to_bits(),
                    v.position[2].to_bits(),
                    v.scalar.to_bits(),
                ],
                i,
            ));
        }
    }
    let comparisons = std::cell::Cell::new(0_u64);
    entries.sort_unstable_by(|a, b| {
        comparisons.set(comparisons.get() + 1);
        a.0.cmp(&b.0)
    });
    m.work(comparisons.get() + part.indices.len() as u64 + n as u64 * 3)?;
    let count =
        entries.windows(2).filter(|p| p[0].0 != p[1].0).count() + usize::from(!entries.is_empty());
    let mut vertices = Vec::new();
    vertices.try_reserve_exact(count)?;
    let mut remap = Vec::new();
    remap.try_reserve_exact(n)?;
    remap.resize(n, 0_u32);
    let mut last = None;
    let mut id = 0;
    for (key, old) in entries {
        if last != Some(key) {
            id = vertices.len().try_into()?;
            vertices.push(part.vertices[old]);
            last = Some(key);
        }
        remap[old] = id;
    }
    for i in &mut part.indices.words {
        *i = remap[*i as usize];
    }
    part.vertices = vertices;
    drop(used);
    drop(remap);
    m.phase(external + part.retained_bytes() + part.indices.len() * 4)?;
    part.indices.words = std::mem::take(&mut part.indices.words).into_boxed_slice().into_vec();
    Ok(())
}
pub fn prepare(
    world: &Arc<World>,
    chunks: &Arc<Vec<Chunk>>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    prepare_pair(world, chunks, digest, budget, cancel, false)
}

/// The full native worker cuts both the Source surface and the current
/// render page. Neither pass can consume the other's work allowance.
#[cfg(not(target_arch = "wasm32"))]
pub fn prepare_native(
    world: &Arc<World>,
    chunks: &Arc<Vec<Chunk>>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    prepare_pair(world, chunks, digest, budget, cancel, true)
}

fn prepare_pair(
    world: &Arc<World>,
    chunks: &Arc<Vec<Chunk>>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
    separate_page: bool,
) -> Result<Prepared> {
    let mut out = prepare_profile(world, digest, budget, cancel, true)?;
    let d = &world.tiles[0].metadata;
    if out.stats.polygons==0 {
        // ground.ts submits concrete and foam independently of A.water.
        // Leave the actual Page base intact when there is no outline to cut.
        let owner=Arc::downgrade(chunks);
        out.dry_weir=Some(owner.clone());
        ensure!(out.matches_chunks(&owner), "incomplete dry weir packet");
        ensure!(out.retained_bytes()<=budget.retained_bytes,"dry weir retention");
        return Ok(out);
    }
    let mut m = Meter {
        budget,
        work_limit: WORK,
        stats: out.stats,
        cancel,
        external: out.retained_bytes(),
    };
    let [x0, y0, x1, y1] = d.r#box;
    let base_polygon = vec![vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]]];
    let mut temp = Prepared {
        world: Arc::downgrade(world),
        tile: out.tile,
        source_digest: digest,
        parts: Vec::new(),
        stats: super::Stats::default(),
        pair: None,
        dry_weir: None,
    };
    finish(
        &mut temp,
        geometry::polygons(&base_polygon)?,
        Kind::Open,
        world,
        false,
        &mut m,
        Finish::TemporaryBase,
    )
    .context("water actual Source Base preparation")?;
    let mut base = temp.parts.pop().context("water actual Source Base")?;
    drop(temp);
    for v in &mut base.vertices {
        v.scalar = 0.;
    }
    let full_base_vertices = base.vertices.len();
    let full_base_indices = base.indices.len();
    m.external = 0;
    m.phase(
        out.retained_bytes()
            + base.retained_bytes()
            + full_base_vertices * 32
            + full_base_indices * 8,
    )?;
    let mut input = g::Geometry {
        positions: Vec::new(),
        indices: std::mem::take(&mut base.indices.words)
            .into_iter()
            .map(|i| i as usize)
            .collect(),
        extra: Some(Vec::new()),
    };
    m.phase(
        out.retained_bytes()
            + base.retained_bytes()
            + full_base_vertices * 32
            + full_base_indices * 8,
    )?;
    input.positions.try_reserve_exact(full_base_vertices)?;
    input
        .extra
        .as_mut()
        .unwrap()
        .try_reserve_exact(full_base_vertices)?;
    for v in &base.vertices {
        input
            .positions
            .push([f64::from(v.position[0]), 0., f64::from(v.position[2])]);
        input.extra.as_mut().unwrap().push(f64::from(v.position[1]));
    }
    let fixed = out.retained_bytes() + base.retained_bytes();
    let limits = g::Limits {
        vertices: 131072,
        indices: 786432,
        bytes: m
            .budget
            .preparation_bytes
            .checked_sub(fixed)
            .context("water Source Base clip overlap")?,
        work: WORK
            .checked_sub(m.stats.work)
            .context("water Source Base clip work")?,
    };
    let cut = kernel(g::prepare_cut(
        g::Prepared {
            geometry: input,
            work: 0,
            peak_bytes: 0,
            passes: 0,
        },
        d.areas.get("water").unwrap().clone(),
        &mut Wet(d.areas.get("water").unwrap()),
        limits,
    ))
    .context("water shared-vertex Source Base outline clip")?;
    m.work(cut.prepared.work)?;
    m.phase(fixed + cut.prepared.peak_bytes)?;
    let source_boundary_vertices = cut
        .prepared
        .geometry
        .positions
        .len()
        .saturating_sub(full_base_vertices);
    let g = cut.prepared.geometry;
    let extra = g.extra.as_ref().context("actual Source Base heights")?;
    m.phase(
        fixed
            + g.positions.capacity() * 24
            + g.indices.capacity() * 8
            + extra.capacity() * 8
            + cut.sides.capacity()
            + g.positions.len() * 16
            + g.indices.len() * 4,
    )?;
    base.vertices.clear();
    base.vertices.try_reserve_exact(g.positions.len())?;
    for (p, h) in g.positions.iter().zip(extra) {
        base.vertices.push(Vertex {
            position: [p[0] as f32, *h as f32, p[2] as f32],
            scalar: 0.,
        });
    }
    base.indices.words.try_reserve_exact(g.indices.len())?;
    for tri in g.indices.as_chunks::<3>().0 {
        m.work(4)?;
        ensure!(
            tri.iter().all(|&i| cut.sides[i] == cut.sides[tri[0]]),
            "water complete Source Base side"
        );
        if cut.sides[tri[0]] == 1 {
            base.indices.words.extend(tri.map(|i| i as u32));
        }
    }
    drop(g);
    m.phase(out.retained_bytes() + base.retained_bytes() + base.indices.len() * 4)?;
    base.indices.words = base.indices.words.into_boxed_slice().into_vec();
    compact(&mut base, out.retained_bytes(), &mut m)?;
    base.indices.seal(out.retained_bytes()+base.vertices.capacity()*16,&mut m)?;
    if separate_page {
        // Keep one cumulative invoice and the original peak and output caps.
        m.work_limit = m.stats.work.checked_add(WORK).context("water page work")?;
    }
    let sliced = slice(
        chunks,
        d.areas.get("water").unwrap(),
        false,
        out.retained_bytes() + base.retained_bytes(),
        &mut m,
        separate_page,
    )
    .context("water original Page footprint clip")?;
    let stats = Stats {
        full_base_vertices,
        full_base_indices,
        kept_triangles: sliced
            .kept
            .iter()
            .map(|p| p.original_count.map_or(p.indices.len(), |n| n as usize) / 3)
            .sum(),
        boundary_vertices: sliced.boundary.iter().map(|p| p.vertices.len()).sum(),
        boundary_indices: sliced.boundary.iter().map(|p| p.indices.len()).sum(),
        source_boundary_vertices,
        native_water_triangles: sliced.dropped,
        retained_bytes: 0,
    };
    let mut pair = Pair {
        chunks: Arc::downgrade(chunks),
        kept: sliced.kept,
        boundary: sliced.boundary,
        base,
        stats,
        depth_front: d.structures.iter().any(|s| s.level < 0),
    };
    pair.stats.retained_bytes = pair.retained_bytes();
    out.pair = Some(Box::new(pair));
    m.phase(out.retained_bytes())?;
    ensure!(
        out.retained_bytes() <= budget.retained_bytes,
        "water complete pair SourceAux limit: {} > {} (surface={}, base={}, kept={}, boundary={})",
        out.retained_bytes(),
        budget.retained_bytes,
        out.parts.iter().map(Part::retained_bytes).sum::<usize>(),
        out.pair.as_ref().unwrap().base.retained_bytes(),
        out.pair.as_ref().unwrap().kept.iter().map(|p|p.indices.retained_bytes()).sum::<usize>(),
        out.pair.as_ref().unwrap().boundary.iter().map(|p|p.vertices.capacity()*size_of::<GeneralVertex>()+p.indices.retained_bytes()).sum::<usize>()
    );
    out.stats.work = m.stats.work;
    out.stats.preparation_peak = m.stats.preparation_peak;
    out.stats.retained_bytes = out.retained_bytes();
    ensure!(!cancel(), "water pair cancelled");
    Ok(out)
}

#[cfg(test)]
mod boundary_tests {
    use super::*;
    fn meter(bytes: usize) -> Meter<'static> {
        Meter {
            budget: Budget {
                preparation_bytes: bytes,
                retained_bytes: OUTPUT_BYTES,
            },
            work_limit: WORK,
            stats: super::super::Stats::default(),
            cancel: &|| false,
            external: 0,
        }
    }
    #[test]
    fn water_part_compaction_preserves_every_triangle_word_and_trims_spare_capacity() -> Result<()> {
        let a=Vertex{position:[1.,2.,3.],scalar:0.};
        let b=Vertex{position:[1.,2.,3.],scalar:-0.};
        let c=Vertex{position:[2.,2.,3.],scalar:1.};
        let mut part=Part{kind:Kind::Rim,vertices:Vec::with_capacity(64),indices:Indices::new(Vec::with_capacity(64)),bounds:[[1.,2.,3.],[2.,2.,3.]]};
        part.vertices.extend([a,b,c,a,b,c,Vertex{position:[99.;3],scalar:1.}]);
        part.indices.words.extend([0,1,2,3,4,5,5,4,3]);
        let before=part.indices.iter().map(|i|bytemuck::cast::<Vertex,[u32;4]>(part.vertices[i as usize])).collect::<Vec<_>>();
        let bounds=part.bounds;
        compact(&mut part,1024,&mut meter(PREPARATION_BYTES))?;
        assert_eq!(part.vertices.len(),3);
        assert_eq!(part.vertices.capacity(),3);
        assert_eq!(part.indices.words.capacity(),part.indices.len());
        part.indices.seal(1024,&mut meter(PREPARATION_BYTES))?;
        assert!(part.indices.is_u16());
        assert_eq!(part.indices.bytes().len(),20,"odd9 indices have one alignment half-word");
        assert_eq!(bytemuck::cast_slice::<u8,u16>(part.indices.bytes()).iter().take(part.indices.len()).map(|&i|u32::from(i)).collect::<Vec<_>>(),part.indices.iter().collect::<Vec<_>>(),"the actual upload bytes decode to every logical index");
        assert_eq!(part.bounds,bounds);
        assert_eq!(part.indices.iter().map(|i|bytemuck::cast::<Vertex,[u32;4]>(part.vertices[i as usize])).collect::<Vec<_>>(),before);
        let mut wide=Indices::new(vec![0,65535,65536]);
        wide.seal(1024,&mut meter(PREPARATION_BYTES))?;
        assert!(!wide.is_u16());assert_eq!(wide.iter().collect::<Vec<_>>(),[0,65535,65536]);
        Ok(())
    }
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn large_boundary_keeps_every_corner_and_retires_its_loan() -> Result<()> {
        use crate::streaming::{Budget as Limits, Cache, Demand};
        // Distinct corners force the lossless raw path above the ordinary target.
        let make = |i: usize| GeneralVertex {
            position: [(i / 3) as f32 + (i % 3 == 1) as u8 as f32, 0., (i % 3 == 2) as u8 as f32],
            normal: [0., 1., 0.],
            color: [0.2, 0.4, 0.6],
            uv: [i as f32, 0.5],
        };
        let n = 30_000;
        let bytes = n * size_of::<GeneralVertex>();
        assert!(bytes > OUTPUT_BYTES);
        check_raw_capacity(bytes, PAIR_LIMIT)?;
        assert!(check_raw_capacity(PAIR_LIMIT + 1, PAIR_LIMIT).is_err());
        let mut cache = Cache::new(Limits {
            tiles: 1, jobs: 1, cpu_bytes: PREPARATION_BYTES + 1, gpu_bytes: bytes + 1,
        })?;
        cache.reconcile([Demand {
            tile: TileId(53, 61), required: true, cpu_required: true,
            gpu_requested: true, priority: 0,
        }])?;
        let t = cache.requests()[0];
        assert!(cache.finish(t, Ok(((), 1))));
        assert!(cache.coarse_ready(t, 1));
        assert!(cache.reserve_temporary_cpu(PREPARATION_BYTES + 1).is_none());
        let mut permit = cache.reserve_temporary_cpu(PREPARATION_BYTES).unwrap();
        let mut row = Boundary {
            chunk: 0, vertices: (0..n).map(make).collect(), indices: Indices::new(Vec::new()),
        };
        assert!(index_boundary(&mut row, bytes, &mut meter(bytes)).is_err());
        index_boundary(&mut row, bytes, &mut meter(PREPARATION_BYTES))?;
        assert!(row.indices.is_empty());
        assert_eq!(row.vertices.len(), n);
        for (i, v) in row.vertices.iter().enumerate() {
            assert_eq!(bytemuck::bytes_of(v), bytemuck::bytes_of(&make(i)));
        }
        assert!(cache.add_fine_cpu_from_permit(t, bytes, &mut permit));
        drop(permit);
        assert_eq!(cache.counts().cpu_bytes, bytes + 1);
        assert!(cache.add_fine_gpu_bytes(t, bytes));
        let queued = cache.retire_fine_gpu_bytes(t, bytes)?;
        assert!(!cache.add_fine_gpu_bytes(t, 1));
        drop(queued);
        assert!(cache.add_fine_gpu_bytes(t, bytes));
        assert!(cache.release_fine_gpu_bytes(t, bytes));
        drop(row);
        assert!(cache.release_fine_cpu_bytes(t, bytes));
        assert_eq!(cache.counts().cpu_bytes, 1);
        assert_eq!(cache.counts().gpu_bytes, 1);
        Ok(())
    }
    #[test]
    fn boundary_index_preserves_all_attributes_signed_zero_and_triangle_order() -> Result<()> {
        let v = GeneralVertex {
            position: [1., 2., 3.],
            normal: [0., 1., 0.],
            color: [0.2, 0.4, 0.6],
            uv: [0., 0.5],
        };
        let mut raw = vec![v; 3];
        // Every one of the eleven words must remain a distinct seam. Repeated
        // triangles exercise reuse without changing winding or corner order.
        for word in 0..11 {
            let mut seam = v;
            let values =
                bytemuck::cast_slice_mut::<GeneralVertex, u32>(std::slice::from_mut(&mut seam));
            values[word] ^= 0x8000_0000;
            raw.extend([v, seam, v, v, seam, v]);
        }
        let expected = raw
            .iter()
            .map(|v| bytemuck::cast::<GeneralVertex, [u32; 11]>(*v))
            .collect::<Vec<_>>();
        let mut p = Boundary {
            chunk: 7,
            vertices: raw,
            indices: Indices::new(Vec::new()),
        };
        let mut m = meter(PREPARATION_BYTES);
        index_boundary(&mut p, 1024, &mut m)?;
        assert_eq!(p.chunk, 7);
        assert_eq!(p.vertices.len(), 12);
        assert_eq!(p.indices.len(), expected.len());
        for (i, bits) in p.indices.iter().zip(expected) {
            assert_eq!(
                bytemuck::cast::<GeneralVertex, [u32; 11]>(p.vertices[i as usize]),
                bits
            );
        }
        assert!(p.vertices.len() * 44 + p.indices.len() * 4 < p.indices.len() * 44);
        let mut unique = Vec::with_capacity(12);
        for x in [1., 2., 3.] {
            unique.push(GeneralVertex {
                position: [x, 2., 3.],
                ..v
            });
        }
        let expected = bytemuck::cast_slice::<GeneralVertex, u32>(&unique).to_vec();
        let mut raw = Boundary {
            chunk: 9,
            vertices: unique,
            indices: Indices::new(Vec::new()),
        };
        index_boundary(&mut raw, 1024, &mut m)?;
        assert_eq!(raw.chunk, 9);
        assert!(
            raw.indices.is_empty(),
            "unique triangle must keep the cheaper raw stream"
        );
        assert_eq!(raw.indices.retained_bytes(), 0);
        assert_eq!(raw.vertices.len(), 3);
        assert_eq!(raw.vertices.capacity(), 3, "raw retained capacity is exact");
        assert_eq!(
            bytemuck::cast_slice::<GeneralVertex, u32>(&raw.vertices),
            expected.as_slice()
        );
        let mut raw_refused = Boundary {
            chunk: 9,
            vertices: raw.vertices.clone(),
            indices: Indices::new(Vec::new()),
        };
        assert!(index_boundary(&mut raw_refused, 1024, &mut meter(1024)).is_err());
        assert!(raw_refused.indices.is_empty());
        assert_eq!(
            bytemuck::cast_slice::<GeneralVertex, u32>(&raw_refused.vertices),
            expected.as_slice()
        );
        let mut refused = Boundary {
            chunk: 7,
            vertices: vec![v; 3],
            indices: Indices::new(Vec::new()),
        };
        assert!(index_boundary(&mut refused, 1024, &mut meter(1024)).is_err());
        assert!(refused.indices.is_empty());
        assert_eq!(refused.vertices.len(), 3);
        assert_eq!(
            bytemuck::cast::<GeneralVertex, [u32; 11]>(refused.vertices[0]),
            bytemuck::cast::<GeneralVertex, [u32; 11]>(v)
        );
        Ok(())
    }
}
