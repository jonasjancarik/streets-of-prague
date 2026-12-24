//! CPU-only street-wall handoff. This validates/retains a COMPLETE source
//! FacadeGeometry; the indexed stone subset is NOT whole-wall readiness.
//! No native producer or material replacement is admitted by this module.
use super::Vertex;
use anyhow::{Result, ensure};
use bytemuck::{Pod, Zeroable};
use std::{mem::size_of, sync::Arc};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FacadeVertex {
    pub facade: [f32; 4],
    pub detail: [f32; 4],
    pub sky: f32,
}
const _: () = assert!(size_of::<Vertex>() == 44 && size_of::<FacadeVertex>() == 36);

/// Supplied by the actual producer/host, never by consuming gameplay randomness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceIdentity {
    pub key: u64,
    pub generation: u64,
}
// Input and owned geometry each contain at least 18 f32s per
// vertex. A byte-admitted primary can never exceed this many complete
// triangles, even before stone indexing, labels or scratch. The actual
// producer still charges every field and checks each phase separately.
pub const DEFAULT_PEAK_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_PRIMARY_VERTICES: usize =
    DEFAULT_PEAK_BYTES / (2 * 18 * size_of::<f32>() * 3) * 3;

#[derive(Clone, Copy)]
pub struct Limits {
    pub vertices: usize,
    /// Shared preparation envelope: borrowed packet + owned complete packet +
    /// indexed outputs + keys/index scratch + stack metadata, all at once.
    pub peak_bytes: usize,
    pub work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            vertices: MAX_PRIMARY_VERTICES,
            peak_bytes: DEFAULT_PEAK_BYTES,
            work: 20_000_000,
        }
    }
}
/// Exact source field order; no attribute is inferred from positions or UVs.
#[derive(Clone, Copy)]
pub struct FacadeInput<'a> {
    pub position: &'a [f32],
    pub normal: &'a [f32],
    pub color: &'a [f32],
    pub facade: &'a [f32],
    pub sky: &'a [f32],
    pub detail: &'a [f32],
    pub foot_shade: &'a [f32],
    pub steps: &'a [f32],
    pub plate_mounts: &'a [f32],
    pub plaque_mounts: &'a [f32],
    pub door_plates: &'a [f32],
    pub boards: &'a [f32],
}
impl<'a> FacadeInput<'a> {
    fn fields(self) -> [&'a [f32]; 12] {
        [
            self.position,
            self.normal,
            self.color,
            self.facade,
            self.sky,
            self.detail,
            self.foot_shade,
            self.steps,
            self.plate_mounts,
            self.plaque_mounts,
            self.door_plates,
            self.boards,
        ]
    }
}
/// All authored geometry/sidecars, including families unsupported by the first
/// material. Immutable typed views preserve every Float32 bit and source order.
pub struct CompleteFacade {
    fields: [Vec<f32>; 12],
}
impl CompleteFacade {
    pub fn input(&self) -> FacadeInput<'_> {
        let f = &self.fields;
        FacadeInput {
            position: &f[0],
            normal: &f[1],
            color: &f[2],
            facade: &f[3],
            sky: &f[4],
            detail: &f[5],
            foot_shade: &f[6],
            steps: &f[7],
            plate_mounts: &f[8],
            plaque_mounts: &f[9],
            door_plates: &f[10],
            boards: &f[11],
        }
    }
    pub fn positions(&self) -> &[[f32; 3]] {
        bytemuck::cast_slice(&self.fields[0])
    }
    pub fn normals(&self) -> &[[f32; 3]] {
        bytemuck::cast_slice(&self.fields[1])
    }
    pub fn colors(&self) -> &[[f32; 3]] {
        bytemuck::cast_slice(&self.fields[2])
    }
    pub fn facades(&self) -> &[[f32; 4]] {
        bytemuck::cast_slice(&self.fields[3])
    }
    pub fn skies(&self) -> &[f32] {
        &self.fields[4]
    }
    pub fn details(&self) -> &[[f32; 4]] {
        bytemuck::cast_slice(&self.fields[5])
    }
    pub fn foot_shades(&self) -> &[[[f32; 4]; 3]] {
        bytemuck::cast_slice(&self.fields[6])
    }
    pub fn steps(&self) -> &[[f32; 8]] {
        bytemuck::cast_slice(&self.fields[7])
    }
    pub fn plate_mounts(&self) -> &[[f32; 3]] {
        bytemuck::cast_slice(&self.fields[8])
    }
    pub fn plaque_mounts(&self) -> &[[f32; 3]] {
        bytemuck::cast_slice(&self.fields[9])
    }
    pub fn door_plates(&self) -> &[[f32; 3]] {
        bytemuck::cast_slice(&self.fields[10])
    }
    /// Validated source [feet.xyz, run_count, first,count,...] words.
    pub fn boards(&self) -> &[f32] {
        &self.fields[11]
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Accounting {
    pub borrowed_bytes: usize,
    pub retained_bytes: usize,
    /// Conservative reserved peak, including borrowed input overlap. No hidden
    /// hash buckets or per-vertex allocations; key sort is in-place heapsort.
    pub peak_bytes: usize,
    pub work: usize,
}
pub struct StoneSubset {
    vertices: Vec<Vertex>,
    attributes: Vec<FacadeVertex>,
    indices: Vec<u32>,
}
impl StoneSubset {
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn attributes(&self) -> &[FacadeVertex] {
        &self.attributes
    }
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
}
pub struct PreparedFacade {
    identity: SourceIdentity,
    // Allocation identity prevents mixing equal source keys from different
    // retained preparation owners. Not a proof of source producer provenance.
    owner: Arc<SourceIdentity>,
    complete: CompleteFacade,
    stone: StoneSubset,
    counts: [usize; 17],
    accounting: Accounting,
}
impl PreparedFacade {
    pub fn identity(&self) -> SourceIdentity {
        self.identity
    }
    pub fn same_owner(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
    }
    pub fn complete(&self) -> &CompleteFacade {
        &self.complete
    }
    /// Empties this packet to build a larger one from it.
    pub(crate) fn take_fields(&mut self) -> [Vec<f32>; 12] {
        self.stone = StoneSubset { vertices: Vec::new(), attributes: Vec::new(), indices: Vec::new() };
        std::mem::replace(&mut self.complete.fields, std::array::from_fn(|_| Vec::new()))
    }
    pub fn stone(&self) -> &StoneSubset {
        &self.stone
    }
    pub fn triangle_counts(&self) -> &[usize; 17] {
        &self.counts
    }
    pub fn accounting(&self) -> Accounting {
        self.accounting
    }
}
/// Equal corners share a vertex. A key holds the start of a corner's words, which
/// tells most apart, and reads the rest from the packet when it doesn't.
#[derive(Clone, Copy)]
struct Key {
    start: u64,
    ordinal: u32,
    source: u32,
}
const _: () = assert!(size_of::<Key>() == 16);
fn corner_words(input: FacadeInput<'_>, i: usize) -> [u32; 20] {
    let (v, a) = streams(input, i);
    let mut words = [0; 20];
    words[..11].copy_from_slice(bytemuck::cast_slice::<Vertex, u32>(std::slice::from_ref(&v)));
    words[11..].copy_from_slice(bytemuck::cast_slice::<FacadeVertex, u32>(std::slice::from_ref(&a)));
    words
}
fn order(input: FacadeInput<'_>, a: &Key, b: &Key) -> std::cmp::Ordering {
    a.start.cmp(&b.start).then_with(|| corner_words(input, a.source as usize).cmp(&corner_words(input, b.source as usize)))
}
struct Work {
    used: usize,
    cap: usize,
}
impl Work {
    fn add(&mut self, n: usize) -> Result<()> {
        ensure!(
            n <= self.cap.saturating_sub(self.used),
            "facade work budget"
        );
        self.used += n;
        Ok(())
    }
}
fn reserved<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)?;
    Ok(v)
}
fn sift(input: FacadeInput<'_>, keys: &mut [Key], mut root: usize, end: usize, w: &mut Work) -> Result<()> {
    loop {
        let child = root * 2 + 1;
        if child >= end {
            return Ok(());
        }
        let mut next = child;
        w.add(1)?;
        if child + 1 < end {
            w.add(1)?;
            if order(input, &keys[child], &keys[child + 1]).is_lt() {
                next += 1;
            }
        }
        if order(input, &keys[root], &keys[next]).is_ge() {
            return Ok(());
        }
        keys.swap(root, next);
        root = next;
    }
}
fn sort(input: FacadeInput<'_>, keys: &mut [Key], w: &mut Work) -> Result<()> {
    for i in (0..keys.len() / 2).rev() {
        sift(input, keys, i, keys.len(), w)?;
    }
    for end in (1..keys.len()).rev() {
        keys.swap(0, end);
        sift(input, keys, 0, end, w)?;
    }
    Ok(())
}
fn streams(input: FacadeInput<'_>, i: usize) -> (Vertex, FacadeVertex) {
    let three = |a: &[f32]| [a[i * 3], a[i * 3 + 1], a[i * 3 + 2]];
    let four = |a: &[f32]| [a[i * 4], a[i * 4 + 1], a[i * 4 + 2], a[i * 4 + 3]];
    // Legacy UV is unused padding for this family. Actual mapping is facade.
    (
        Vertex {
            position: three(input.position),
            normal: three(input.normal),
            color: three(input.color),
            uv: [0.; 2],
        },
        FacadeVertex {
            facade: four(input.facade),
            detail: four(input.detail),
            sky: input.sky[i],
        },
    )
}
fn kind(value: f32) -> Result<usize> {
    ensure!(
        (0. ..=16.).contains(&value) && value.fract() == 0.,
        "invalid facade surface code"
    );
    Ok(value as usize)
}
pub fn prepare(
    input: FacadeInput<'_>,
    identity: SourceIdentity,
    limits: Limits,
) -> Result<PreparedFacade> {
    prepare_from(input, None, identity, limits)
}
/// The same for fields nobody else needs, which are kept instead of copied.
pub(crate) fn prepare_owned(
    fields: [Vec<f32>; 12],
    identity: SourceIdentity,
    limits: Limits,
) -> Result<PreparedFacade> {
    let exact = fields.iter().all(|f| f.capacity() == f.len());
    ensure!(exact, "facade fields without spare room");
    let mut done = {
        let [position, normal, color, facade, sky, detail, foot_shade, steps, plate_mounts, plaque_mounts, door_plates, boards] =
            &fields;
        let input = FacadeInput {
            position, normal, color, facade, sky, detail, foot_shade, steps, plate_mounts, plaque_mounts, door_plates, boards,
        };
        prepare_from(input, Some(()), identity, limits)?
    };
    done.complete.fields = fields;
    Ok(done)
}
fn prepare_from(
    input: FacadeInput<'_>,
    owned: Option<()>,
    identity: SourceIdentity,
    limits: Limits,
) -> Result<PreparedFacade> {
    let n = input.position.len() / 3;
    ensure!(
        input.position.len().is_multiple_of(9)
            && n > 0
            && n <= limits.vertices
            && n <= u32::MAX as usize,
        "facade vertex budget/alignment"
    );
    let fields = input.fields();
    for (field, stride) in fields.iter().zip([3, 3, 3, 4, 1, 4, 12, 8, 3, 3, 3, 1]) {
        ensure!(field.len() % stride == 0, "facade field alignment");
    }
    for (field, stride) in fields[..6].iter().zip([3, 3, 3, 4, 1, 4]) {
        ensure!(field.len() == n * stride, "facade attribute count");
    }
    let words = fields
        .iter()
        .try_fold(0usize, |s, f| s.checked_add(f.len()))
        .ok_or_else(|| anyhow::anyhow!("facade size overflow"))?;
    let borrowed = words
        .checked_mul(4)
        .ok_or_else(|| anyhow::anyhow!("facade size overflow"))?;
    let copies = if owned.is_some() { 1 } else { 2 };
    // Before scanning any auxiliary input or allocating: cap input itself.
    ensure!(
        borrowed <= limits.peak_bytes / copies,
        "facade input byte budget"
    );
    let mut work = Work {
        used: 0,
        cap: limits.work,
    };
    work.add(words)?;
    ensure!(
        fields.iter().all(|f| f.iter().all(|v| v.is_finite())),
        "nonfinite facade input"
    );
    let mut counts = [0; 17];
    let mut stone_n: usize = 0;
    for tri in input.detail.as_chunks::<12>().0 {
        work.add(3)?;
        let k = kind(tri[2])?;
        ensure!(
            kind(tri[6])? == k && kind(tri[10])? == k,
            "mixed surface triangle"
        );
        counts[k] += 1;
        if (2..=4).contains(&k) {
            stone_n += 3;
        }
    }
    let mut b = 0;
    while b < input.boards.len() {
        ensure!(input.boards.len() - b >= 4, "short board header");
        let runs = input.boards[b + 3];
        ensure!(
            runs >= 0. && runs.fract() == 0. && runs as usize <= n,
            "invalid board runs"
        );
        let end = b + 4 + (runs as usize) * 2;
        ensure!(end <= input.boards.len(), "short board runs");
        for run in input.boards[b + 4..end].as_chunks::<2>().0 {
            work.add(1)?;
            ensure!(
                run.iter().all(|v| *v >= 0. && v.fract() == 0.)
                    && run[0] as usize <= n
                    && run[1] as usize <= n - run[0] as usize
                    && (run[0] as usize).is_multiple_of(3)
                    && (run[1] as usize).is_multiple_of(3),
                "invalid board vertex range"
            );
        }
        b = end;
    }
    let metadata =
        size_of::<PreparedFacade>() + 2 * size_of::<usize>() + size_of::<SourceIdentity>();
    let peak = borrowed
        .checked_mul(copies)
        .and_then(|s| {
            stone_n
                .checked_mul(size_of::<Key>() + 44 + 36 + 4)
                .and_then(|v| s.checked_add(v))
        })
        .and_then(|s| s.checked_add(metadata))
        .ok_or_else(|| anyhow::anyhow!("facade size overflow"))?;
    ensure!(peak <= limits.peak_bytes, "facade preparation peak budget: {peak} of {} bytes for {n} vertices, {stone_n} of them stone", limits.peak_bytes);
    let mut keys = reserved::<Key>(stone_n)?;
    for i in 0..n {
        work.add(1)?;
        if (2..=4).contains(&(input.detail[i * 4 + 2] as usize)) {
            let words = corner_words(input, i);
            keys.push(Key {
                start: u64::from(words[0]) << 32 | u64::from(words[1]),
                ordinal: keys.len() as u32,
                source: i as u32,
            });
        }
    }
    sort(input, &mut keys, &mut work)?;
    let mut vertices = reserved(stone_n)?;
    let mut attributes = reserved(stone_n)?;
    let mut indices = reserved(stone_n)?;
    indices.resize(stone_n, 0);
    let mut previous = None;
    for key in keys {
        work.add(1)?;
        let words = corner_words(input, key.source as usize);
        if previous != Some(words) {
            let (v, a) = streams(input, key.source as usize);
            vertices.push(v);
            attributes.push(a);
            previous = Some(words);
        }
        indices[key.ordinal as usize] = (vertices.len() - 1) as u32;
    }
    let mut copied: [Vec<f32>; 12] = std::array::from_fn(|_| Vec::new());
    for (out, field) in copied.iter_mut().zip(fields).filter(|_| owned.is_none()) {
        work.add(field.len())?;
        *out = reserved(field.len())?;
        out.extend_from_slice(field);
    }
    let retained = borrowed
        + vertices.capacity() * 44
        + attributes.capacity() * 36
        + indices.capacity() * 4
        + metadata;
    Ok(PreparedFacade {
        identity,
        owner: Arc::new(identity),
        complete: CompleteFacade { fields: copied },
        stone: StoneSubset {
            vertices,
            attributes,
            indices,
        },
        counts,
        accounting: Accounting {
            borrowed_bytes: borrowed,
            retained_bytes: retained,
            peak_bytes: peak,
            work: work.used,
        },
    })
}
