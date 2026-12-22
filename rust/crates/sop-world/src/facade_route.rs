//! Versioned offline IPR→source facade cache. Every admitted parent's PRIMARY
//! triangles are retained: typed admitted families plus explicit FlatLit fallback.
//! Unsupported auxiliary fixtures remain retained CPU data, not hidden primaries.
use super::{MapIndex, Mesh, TileMetadata, Vertex, Visibility, VisibilityRange, building_stone};
use crate::asset_hash as hash;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    mem::size_of,
};
pub const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_RETAINED_BYTES: usize = 192 * 1024 * 1024;
pub const MAX_PREPARATION_BYTES: usize = 256 * 1024 * 1024;
pub const MAX_WORK: usize = 200_000_000;
const HEADER: usize = 64;
mod display;
mod plan;
pub use plan::{Plan, plan};
fn typed_kind(kind: usize, complete: bool) -> bool {
    (2..=4).contains(&kind) || (complete && matches!(kind,0..=1|5..=16))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FacadeFamily {
    RoofClutter,
    Shelter,
    Shell,
    Stone,
    Display,
    Atlas,
    Masonry,
    Metal,
    ShopSign,
    Paint,
    Finish,
    OsmBuilding,
    RoofSurface,
    /// Unconditional IPR equipment has no coarse wall parent to mask.
    FlatEquipment,
    /// Instances of one shared roof shape (its number), not triangles of their own.
    RoofFitting(u8),
}
/// Both streams and the FlatLit fallback travel under one tile ticket.
pub struct FacadeChunk {
    pub family: FacadeFamily,
    pub geometry: StoneChunk,
}
/// Complete live producer output over the same seventeen admitted surface kinds.
/// No coarse visibility mutation occurs here; the host publishes its exact
/// parent-index replacement only after every family and sidecar is ready.
pub fn partition_complete(facade:&building_stone::PreparedFacade)->Result<Vec<FacadeChunk>>{
    partition_with_plates(facade, &mut [])
}

// Panel paint is appended last by label_art. Partition those exact source
// triangles separately so selecting a corner never suppresses a facade.
pub(crate) fn partition_with_plates(
    facade: &building_stone::PreparedFacade,
    plates: &mut [crate::building_close::labels::StreetOffer],
) -> Result<Vec<FacadeChunk>> {
    let source = facade.complete();
    let base = source.positions().len().checked_sub(plates.iter().map(|p| p.vertices).sum())
        .context("street paint suffix")?;
    let mut out=partition(facade.stone())?.into_iter().map(|geometry|FacadeChunk{family:FacadeFamily::Stone,geometry}).collect::<Vec<_>>();
    for family in[FacadeFamily::Paint,FacadeFamily::Finish,FacadeFamily::ShopSign,FacadeFamily::Metal,FacadeFamily::Masonry,FacadeFamily::Display,FacadeFamily::Atlas]{
        if family == FacadeFamily::Paint && !plates.is_empty() {
            let paint = |range| display::partition_range(source, family, range);
            let mut start = base;
            out.extend(paint(0..base)?.into_iter().map(|geometry| FacadeChunk {family,geometry}));
            for plate in &mut *plates {
                let from = out.len();
                let end = start + plate.vertices;
                out.extend(paint(start..end)?.into_iter().map(|geometry| FacadeChunk {family,geometry}));
                ensure!(from < out.len(), "empty street paint partition");
                plate.chunks = from..out.len();
                start = end;
            }
        } else {
            out.extend(display::partition(source,family)?.into_iter().map(|geometry|FacadeChunk{family,geometry}));
        }
    }
    ensure!(out.iter().map(|c|c.geometry.indices.len()/3).sum::<usize>()==facade.triangle_counts().iter().sum::<usize>(),"complete native wall family partition");
    Ok(out)
}
impl FacadeChunk {
    pub fn bytes(&self) -> usize {
        self.geometry.bytes()
    }
    pub fn retained_bytes(&self) -> usize {
        self.geometry.retained_bytes()
    }
    pub fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        self.geometry.visible(matrix)
    }
}
#[derive(Deserialize)]
pub struct Provenance {
    pub version: u32,
    pub area: String,
    pub built: String,
    pub size: [f64; 2],
    pub origin: [f64; 2],
    pub bbox: Option<[f64; 4]>,
    pub reference: f64,
    pub tile: [i32; 2],
    pub r#box: [f64; 4],
    pub ipr_sha256: String,
    pub ipr_triangles: usize,
    pub groups: usize,
    pub source_hashes: BTreeMap<String, String>,
    pub input_hashes: BTreeMap<String, String>,
    pub profile: serde_json::Value,
}
pub struct Group {
    pub parents: Vec<u32>,
    pub facade: building_stone::PreparedFacade,
}
pub struct PreparedTile {
    provenance: Provenance,
    groups: Vec<Group>,
    retained: usize,
    primary_triangles: usize,
    passage_excluded_groups:usize,
    counts: [usize; 17],
}
impl PreparedTile {
    pub fn provenance(&self) -> &Provenance {
        &self.provenance
    }
    /// Cold worker check for the actual encoded tile JSON/height/IPR bytes it
    /// already owns. Other source-neighbor inputs remain diagnostic provenance.
    pub fn check_input(&self, path: &str, encoded: &[u8]) -> Result<()> {
        let expected = self
            .provenance
            .input_hashes
            .get(path)
            .context("facade source input missing from provenance")?;
        ensure!(
            hex(&hash::sha256(encoded)) == *expected,
            "facade source input hash mismatch: {path}"
        );
        Ok(())
    }
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }
    pub fn retained_bytes(&self) -> usize {
        self.retained
    }
    pub fn primary_triangles(&self) -> usize {
        self.primary_triangles
    }
    pub fn triangle_counts(&self) -> &[usize; 17] {
        &self.counts
    }
    pub fn replacement_parents(&self) -> impl Iterator<Item = u32> + '_ {
        self.groups.iter().flat_map(|g| g.parents.iter().copied())
    }
    /// A cut original parent cannot retain any partial attributed fine group.
    /// All unaffected groups keep their original links and source ownership.
    pub(crate) fn exclude_passage_parents(&mut self,passages:Option<&crate::passages::Prepared>){
        let Some(p)=passages else{return;};
        let before=self.groups.len();self.groups.retain(|g|!g.parents.iter().any(|id|p.affects(*id)));self.passage_excluded_groups=before-self.groups.len();
        self.counts=[0;17];self.primary_triangles=0;
        for g in &self.groups{for(i,n)in g.facade.triangle_counts().iter().enumerate(){self.counts[i]+=n;self.primary_triangles+=n;}}
        // retained remains the conservative authenticated preparation upper bound.
    }
    pub fn passage_excluded_groups(&self)->usize{self.passage_excluded_groups}
    /// A complete authored replacement owns these original parents. An
    /// attributed cache group crossing that ownership falls back as a whole;
    /// its unaffected original parents remain genuine coarse geometry.
    pub(crate) fn exclude_landmark_parents(&mut self,landmarks:&crate::landmarks::Outcome){
        self.groups.retain(|g|!g.parents.iter().any(|id|landmarks.excludes(*id)));
        self.counts=[0;17];self.primary_triangles=0;
        for g in &self.groups{for(i,n)in g.facade.triangle_counts().iter().enumerate(){self.counts[i]+=n;self.primary_triangles+=n;}}
    }
    /// Only the ORIGINAL Mesh::ipr is accepted. All derived allocations and
    /// validation finish before mutation; rejected caches leave coarse intact.
    pub fn apply(&self, coarse: &mut Mesh) -> Result<Vec<StoneChunk>> {
        Ok(self
            .apply_kinds(coarse, false)?
            .into_iter()
            .map(|c| c.geometry)
            .collect())
    }
    /// Complete live primary wall: masonry0, stone2..4, display9, atlas1/5 and metal6/8/15 get typed streams;
    /// remaining kinds retain ordinary fine FlatLit geometry. Every typed
    /// stream also keeps its44/index fallback. Cache v1 stays unchanged.
    pub fn apply_families(&self, coarse: &mut Mesh) -> Result<Vec<FacadeChunk>> {
        self.apply_kinds(coarse, true)
    }
    fn apply_kinds(&self, coarse: &mut Mesh, displays: bool) -> Result<Vec<FacadeChunk>> {
        ensure!(
            coarse.vertices.len() == self.provenance.ipr_triangles * 3
                && coarse.visibility.is_empty()
                && coarse.materials.is_empty()
                && coarse.double_sided.is_empty(),
            "facade apply needs pristine IPR mesh"
        );
        // Expanded worst case includes BOTH typed streams, index and display
        // sorting scratch; the old stone subset can remain independently owned.
        let max_output = self.primary_triangles
            * (3 * (44 + 36 + 4) + 16 + size_of::<FacadeChunk>())
            + coarse.vertices.len() * 44 + if displays {display::INDEX_SCRATCH_BYTES}else{0};
        ensure!(
            max_output + self.retained <= MAX_PREPARATION_BYTES,
            "facade apply peak budget"
        );
        let mut replaced = vec![false; self.provenance.ipr_triangles];
        for p in self.replacement_parents() {
            replaced[p as usize] = true;
        }
        let mut next = Mesh::default();
        next.vertices.try_reserve_exact(
            coarse.vertices.len()
                + self
                    .counts
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| !typed_kind(*k, displays))
                    .map(|(_, n)| n * 3)
                    .sum::<usize>(),
        )?;
        next.vertices.extend_from_slice(&coarse.vertices);
        let mut i = 0;
        while i < replaced.len() {
            if !replaced[i] {
                i += 1;
                continue;
            }
            let start = i;
            while i < replaced.len() && replaced[i] {
                i += 1;
            }
            next.visibility.push(VisibilityRange {
                vertices: start * 3..i * 3,
                policy: Visibility {
                    above_only: true,
                    ..Visibility::default()
                },
            });
        }
        let fine_start = next.vertices.len();
        let mut chunks = Vec::new();
        for g in &self.groups {
            let f = g.facade.complete().input();
            for t in 0..f.position.len() / 9 {
                let kind = f.detail[t * 12 + 2] as usize;
                if typed_kind(kind, displays) {
                    continue;
                }
                for v in t * 3..t * 3 + 3 {
                    next.vertices.push(Vertex {
                        position: f.position[v * 3..v * 3 + 3].try_into()?,
                        normal: f.normal[v * 3..v * 3 + 3].try_into()?,
                        color: f.color[v * 3..v * 3 + 3].try_into()?,
                        uv: [0.; 2],
                    });
                }
            }
            chunks.extend(
                partition(g.facade.stone())?
                    .into_iter()
                    .map(|geometry| FacadeChunk {
                        family: FacadeFamily::Stone,
                        geometry,
                    }),
            );
            if displays {
                chunks.extend(
                    display::partition(g.facade.complete(), FacadeFamily::Paint)?
                        .into_iter()
                        .map(|geometry| FacadeChunk {
                            family: FacadeFamily::Paint,
                            geometry,
                        }),
                );
                chunks.extend(
                    display::partition(g.facade.complete(), FacadeFamily::Finish)?
                        .into_iter()
                        .map(|geometry| FacadeChunk {
                            family: FacadeFamily::Finish,
                            geometry,
                        }),
                );
                chunks.extend(
                    display::partition(g.facade.complete(), FacadeFamily::ShopSign)?
                        .into_iter()
                        .map(|geometry| FacadeChunk {
                            family: FacadeFamily::ShopSign,
                            geometry,
                        }),
                );
                chunks.extend(
                    display::partition(g.facade.complete(), FacadeFamily::Metal)?
                        .into_iter()
                        .map(|geometry| FacadeChunk {
                            family: FacadeFamily::Metal,
                            geometry,
                        }),
                );
                chunks.extend(
                    display::partition(g.facade.complete(), FacadeFamily::Masonry)?
                        .into_iter()
                        .map(|geometry| FacadeChunk {
                            family: FacadeFamily::Masonry,
                            geometry,
                        }),
                );
                chunks.extend(
                    display::partition(g.facade.complete(), FacadeFamily::Display)?
                        .into_iter()
                        .map(|geometry| FacadeChunk {
                            family: FacadeFamily::Display,
                            geometry,
                        }),
                );
                chunks.extend(
                    display::partition(g.facade.complete(), FacadeFamily::Atlas)?
                        .into_iter()
                        .map(|geometry| FacadeChunk {
                            family: FacadeFamily::Atlas,
                            geometry,
                        }),
                );
            }
        }
        if fine_start < next.vertices.len() {
            next.visibility.push(VisibilityRange {
                vertices: fine_start..next.vertices.len(),
                policy: street(),
            });
        }
        *coarse = next;
        Ok(chunks)
    }
}
fn street() -> Visibility {
    Visibility {
        street_only: true,
        ..Visibility::default()
    }
}
fn word(b: &[u8], o: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(b.get(o..o + 4).context("short facade cache")?.try_into()?) as usize)
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn valid_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
struct Record {
    parents: std::ops::Range<usize>,
    fields: [std::ops::Range<usize>; 12],
}
fn scan(
    bytes: &[u8],
    index: &MapIndex,
    tile: &TileMetadata,
    ipr_decoded: &[u8],
) -> Result<(Provenance, Vec<Record>)> {
    ensure!(
        bytes.len() >= HEADER && bytes.len() <= MAX_CACHE_BYTES && &bytes[..8] == b"SOPFACA1",
        "facade cache magic/byte budget"
    );
    ensure!(
        word(bytes, 8)? == 1 && word(bytes, 24)? == bytes.len() - HEADER && word(bytes, 28)? == 0,
        "facade cache version/length/reserved"
    );
    ensure!(
        hash::sha256(&bytes[HEADER..]) == bytes[32..64],
        "facade cache payload SHA256"
    );
    let meta_len = word(bytes, 12)?;
    ensure!(
        meta_len <= 65536 && meta_len <= bytes.len() - HEADER,
        "facade metadata budget"
    );
    let p: Provenance = serde_json::from_slice(&bytes[HEADER..HEADER + meta_len])?;
    ensure!(
        p.version == 1
            && p.area == index.area
            && p.built == index.built
            && p.size == index.size
            && p.origin == index.origin
            && p.bbox == index.bbox_wgs84
            && p.reference == index.reference()
            && p.tile == [tile.i, tile.j]
            && p.r#box == tile.r#box,
        "facade map/tile identity"
    );
    ensure!(
        p.ipr_triangles == word(bytes, 20)?
            && p.ipr_triangles <= 1_000_000
            && p.ipr_triangles == tile.ipr.as_ref().context("no IPR")?.triangles as usize
            && p.ipr_triangles == word(ipr_decoded, 0)?
            && hex(&hash::sha256(ipr_decoded)) == p.ipr_sha256,
        "facade IPR parent identity"
    );
    ensure!(
        p.groups == word(bytes, 16)?
            && p.groups <= 4096
            && !p.source_hashes.is_empty()
            && !p.input_hashes.is_empty()
            && p.source_hashes
                .values()
                .chain(p.input_hashes.values())
                .all(|s| valid_hash(s)),
        "facade provenance/groups"
    );
    let mut cursor = HEADER + meta_len.div_ceil(4) * 4;
    ensure!(cursor <= bytes.len(), "short facade metadata padding");
    ensure!(
        bytes[HEADER + meta_len..cursor].iter().all(|b| *b == 0),
        "facade metadata padding"
    );
    let mut records = Vec::with_capacity(p.groups);
    let mut seen = vec![false; p.ipr_triangles];
    for _ in 0..p.groups {
        ensure!(
            bytes.len().saturating_sub(cursor) >= 64,
            "short facade group"
        );
        let parents = word(bytes, cursor)?;
        let lengths: [usize; 12] =
            std::array::from_fn(|i| word(bytes, cursor + 4 + i * 4).unwrap());
        ensure!(
            bytes[cursor + 52..cursor + 64].iter().all(|b| *b == 0),
            "facade group reserved"
        );
        cursor += 64;
        ensure!(
            parents > 0 && parents <= p.ipr_triangles,
            "facade parent count"
        );
        let start = cursor;
        cursor = cursor
            .checked_add(parents * 4)
            .context("facade size overflow")?;
        ensure!(cursor <= bytes.len(), "short facade parents");
        let mut last = None;
        for o in (start..cursor).step_by(4) {
            let id = word(bytes, o)?;
            ensure!(
                id < seen.len() && !seen[id] && last.is_none_or(|n| id > n),
                "facade duplicate/out-of-range parent"
            );
            seen[id] = true;
            last = Some(id);
        }
        let mut fields = std::array::from_fn(|_| 0..0);
        for (r, n) in fields.iter_mut().zip(lengths) {
            let start = cursor;
            cursor = cursor
                .checked_add(n.checked_mul(4).context("facade field overflow")?)
                .context("facade total overflow")?;
            ensure!(cursor <= bytes.len(), "short facade field");
            *r = start..cursor;
        }
        records.push(Record {
            parents: start..start + parents * 4,
            fields,
        });
    }
    ensure!(cursor == bytes.len(), "facade trailing payload");
    Ok((p, records))
}
pub fn prepare(
    bytes: &[u8],
    index: &MapIndex,
    tile: &TileMetadata,
    ipr_decoded: &[u8],
) -> Result<PreparedTile> {
    let (p, records) = scan(bytes, index, tile, ipr_decoded)?;
    let meta_len = word(bytes, 12)?;
    let mut groups = Vec::with_capacity(p.groups);
    let mut retained = bytes.len() + meta_len * 8 + p.groups * size_of::<Group>();
    let mut counts = [0; 17];
    let mut work = 0;
    let mut primary_triangles = 0;
    for (i, r) in records.into_iter().enumerate() {
        let n = r.fields[0].len() / 12;
        ensure!(
            n > 0
                && n <= building_stone::MAX_PRIMARY_VERTICES
                && r.fields[0].len().is_multiple_of(36)
                && r.fields[5].len() == n * 16,
            "facade preflight primary counts"
        );
        let borrowed = r.fields.iter().map(|f| f.len()).sum::<usize>();
        // Conservative pre-allocation bound assumes every primary vertex is
        // stone. The actual producer's tighter accounting follows validation.
        ensure!(
            retained + borrowed * 2 + n * 176 + 4096 <= MAX_PREPARATION_BYTES
                && borrowed * 2 + n * 176 + 4096 <= building_stone::DEFAULT_PEAK_BYTES,
            "facade pre-allocation peak budget"
        );
        let fields: [Vec<f32>; 12] = std::array::from_fn(|j| {
            bytes[r.fields[j].clone()]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect()
        });
        let input = building_stone::FacadeInput {
            position: &fields[0],
            normal: &fields[1],
            color: &fields[2],
            facade: &fields[3],
            sky: &fields[4],
            detail: &fields[5],
            foot_shade: &fields[6],
            steps: &fields[7],
            plate_mounts: &fields[8],
            plaque_mounts: &fields[9],
            door_plates: &fields[10],
            boards: &fields[11],
        };
        let facade = building_stone::prepare(
            input,
            building_stone::SourceIdentity {
                key: u64::from_le_bytes(bytes[32..40].try_into()?) ^ (i as u64),
                generation: 1,
            },
            building_stone::Limits {
                work: (MAX_WORK - work).min(20_000_000),
                ..building_stone::Limits::default()
            },
        )?;
        ensure!(
            retained + facade.accounting().peak_bytes <= MAX_PREPARATION_BYTES,
            "facade cumulative preparation budget"
        );
        work += facade.accounting().work;
        ensure!(work <= MAX_WORK, "facade tile work budget");
        let parents: Vec<u32> = bytes[r.parents]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect();
        retained += facade.accounting().retained_bytes + parents.capacity() * 4;
        ensure!(retained <= MAX_RETAINED_BYTES, "facade retained budget");
        primary_triangles += fields[0].len() / 9;
        for (n, add) in counts.iter_mut().zip(facade.triangle_counts()) {
            *n += add;
        }
        groups.push(Group { parents, facade });
    }
    // Encoded bytes are borrowed during prepare, not retained; metadata-owned
    // strings/JSON conservatively charged by their original encoded byte count.
    retained -= bytes.len();
    Ok(PreparedTile {
        provenance: p,
        groups,
        retained,
        primary_triangles,
        passage_excluded_groups:0,
        counts,
    })
}
pub struct StoneChunk {
    pub vertices: Vec<Vertex>,
    pub attributes: Vec<building_stone::FacadeVertex>,
    pub indices: Vec<u32>,
    pub bounds: [[f32; 3]; 2],
    pub visibility: Visibility,
}
impl StoneChunk {
    pub fn bytes(&self) -> usize {
        self.vertices.len() * 44 + self.attributes.len() * 36 + self.indices.len() * 4
    }
    pub fn retained_bytes(&self) -> usize {
        self.vertices.capacity() * 44
            + self.attributes.capacity() * 36
            + self.indices.capacity() * 4
    }
    pub fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        let m = glam::Mat4::from_cols_array_2d(&matrix);
        let mut outside = [true; 6];
        for k in 0..8 {
            let q = m * glam::Vec4::new(
                self.bounds[k & 1][0],
                self.bounds[(k >> 1) & 1][1],
                self.bounds[(k >> 2) & 1][2],
                1.,
            );
            if !q.is_finite() {
                return true;
            }
            for (a, d) in
                outside
                    .iter_mut()
                    .zip([q.x + q.w, q.w - q.x, q.y + q.w, q.w - q.y, q.z, q.w - q.z])
            {
                *a &= d < -0.0001 * (1. + q.w.abs());
            }
        }
        !outside.into_iter().any(|x| x)
    }
}
fn partition(stone: &building_stone::StoneSubset) -> Result<Vec<StoneChunk>> {
    let mut cells = BTreeMap::<(i32, i32), Vec<&[u32]>>::new();
    for tri in stone.indices().as_chunks::<3>().0 {
        let mut c = [0.; 2];
        for i in tri {
            let p = stone.vertices()[*i as usize].position;
            c[0] += p[0] / 3.;
            c[1] += p[2] / 3.;
        }
        cells
            .entry(((c[0] / 64.).floor() as i32, (c[1] / 64.).floor() as i32))
            .or_default()
            .push(tri);
    }
    let mut result = Vec::new();
    for group in cells.values() {
        for batch in group.chunks(8192) {
            let mut chunk = StoneChunk {
                vertices: Vec::new(),
                attributes: Vec::new(),
                indices: Vec::with_capacity(batch.len() * 3),
                bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
                visibility: street(),
            };
            let mut ids = HashMap::new();
            for tri in batch {
                for id in *tri {
                    let out = *ids.entry(*id).or_insert_with(|| {
                        let n = chunk.vertices.len() as u32;
                        let v = stone.vertices()[*id as usize];
                        for a in 0..3 {
                            chunk.bounds[0][a] = chunk.bounds[0][a].min(v.position[a]);
                            chunk.bounds[1][a] = chunk.bounds[1][a].max(v.position[a]);
                        }
                        chunk.vertices.push(v);
                        chunk.attributes.push(stone.attributes()[*id as usize]);
                        n
                    });
                    chunk.indices.push(out);
                }
            }
            result.push(chunk);
        }
    }
    Ok(result)
}

#[cfg(test)]
#[test]
fn separate_street_paint_keeps_other_family_and_wall_triangles() -> Result<()> {
    use crate::{building_close::labels::StreetOffer, building_stone::{FacadeInput, SourceIdentity}};
    let mut position = Vec::new();
    let mut detail = Vec::new();
    for (x, kind) in [(0.,11.), (1.,0.), (2.,11.), (3.,11.), (65.,11.)] {
        position.extend([x,0.,0., x+0.1,0.,0., x,1.,0.]);
        for _ in 0..3 {
            detail.extend([0.,1.,kind,0.]);
        }
    }
    let input = FacadeInput {
        position:&position, detail:&detail, normal:&[0.;45], color:&[1.;45],
        facade:&[0.;60], sky:&[1.;15], foot_shade:&[], steps:&[],
        plate_mounts:&[], plaque_mounts:&[], door_plates:&[], boards:&[],
    };
    let wall = building_stone::prepare(input, SourceIdentity{key:1,generation:1}, Default::default())?;
    let offer = |mount,vertices| StreetOffer {
        mount,vertices,caption:None,name:String::new(),key:String::new(),distance:0.,chunks:0..0,
    };
    let mut plates = [offer(0,3),offer(1,6)];
    let chunks = partition_with_plates(&wall,&mut plates)?;
    assert_eq!(plates[0].chunks.len(),1);
    assert_eq!(plates[1].chunks.len(),2);
    for mask in 0u8..4 {
        let mut xs = Vec::new();
        for (i,c) in chunks.iter().enumerate() {
            if plates.iter().enumerate().any(|(s,p)| mask & (1<<s)==0 && p.chunks.contains(&i)) { continue; }
            for tri in c.geometry.indices.chunks_exact(3) {
                xs.push(c.geometry.vertices[tri[0] as usize].position[0] as i32);
            }
        }
        xs.sort();
        assert_eq!(xs,[&[0,1][..],&[0,1,2],&[0,1,3,65],&[0,1,2,3,65]][mask as usize]);
    }
    Ok(())
}
