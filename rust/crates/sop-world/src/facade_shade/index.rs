use super::{Error, Limits, Meter, Result};
use crate::{bounded::World, chunks::Chunk, streaming::Ticket, tile_job::PreparedTile};
use std::sync::Arc;
mod source_bounds;
mod selected;
mod triangle_query;
type KerbPairVisit<'a> =
    dyn FnMut([[f64; 3]; 3], [[f64; 3]; 3], &mut Meter<'_>) -> Result<bool> + 'a;
/// Strong immutable owners for an admitted worker. Reserve pin_bytes before
/// moving these owners off-thread; a published result uses weak proof instead.
pub struct Ground {
    pub(crate) world: Arc<World>,
    pub(crate) chunks: Arc<Vec<Chunk>>,
    pub ticket: Ticket,
    pub source_digest: [u8; 32],
    pin_bytes: usize,
    source: Option<Arc<crate::physics_source::Prepared>>,
    render_proof: bool,
}
impl Ground {
    pub fn from_tile(ticket: Ticket, p: &PreparedTile) -> Result<Self> {
        let t = p.world.tiles.first().ok_or(Error::Foreign)?;
        if p.world.tiles.len() != 1
            || (t.metadata.i, t.metadata.j) != (ticket.tile.0, ticket.tile.1)
        {
            return Err(Error::Foreign);
        }
        Ok(Self {
            source: None,
            render_proof: false,
            world: p.world.clone(),
            chunks: p.chunks.clone(),
            ticket,
            source_digest: p.source_digest,
            pin_bytes: p
                .ground_world_pin_bytes()
                .checked_add(p.ground_chunks_pin_bytes())
                .ok_or(Error::Limit)?,
        })
    }
    /// Only the identical default render stream may fall back to physical IR.
    /// Actual render lineage belongs to World and needs no additional IR pin.
    pub fn fallback_source(p: &PreparedTile) -> Option<&Arc<crate::physics_source::Prepared>> {
        (p.world.render_ground_layers().is_none() && p.world.render_spacing.is_none())
            .then(|| p.physics.as_ref().ok().and_then(Option::as_ref))
            .flatten()
    }
    /// Native tram seams prefer the actual pre-cast render producer. The
    /// already prepaid immutable World owns that witness, including quality.
    pub fn from_tile_with_source_proof(ticket: Ticket, p: &PreparedTile) -> Result<Self> {
        let mut ground = Self::from_tile(ticket, p)?;
        if p.world.render_ground_layers().is_some() {
            ground.render_proof = true;
        } else {
            // Preserve the prior refusal of a failed legacy source receipt.
            p.physics.as_ref().map_err(|_| Error::Foreign)?;
            if let Some(source) = Self::fallback_source(p) {
                source
                    .check_world(&p.world.index, &p.world, ticket.tile, p.source_digest)
                    .map_err(|_| Error::Foreign)?;
                ground.pin_bytes = ground
                    .pin_bytes
                    .checked_add(source.retained_bytes())
                    .and_then(|b| b.checked_add(2 * std::mem::size_of::<usize>()))
                    .ok_or(Error::Limit)?;
                ground.source = Some(source.clone());
            }
        }
        Ok(ground)
    }
    fn source_layers(&self) -> Option<&[crate::physics_source::Layer]> {
        if self.render_proof {
            self.world.render_ground_layers()
        } else {
            self.source.as_ref().map(|p| p.layers())
        }
    }
    /// Authenticated actual render producer, independent of any one face's
    /// optional pre-cast seam witness. Native visibility inputs require this.
    pub(crate) fn has_source_producer(&self) -> bool {
        self.render_proof || self.source.is_some()
    }
    pub fn pin_bytes(&self) -> usize {
        self.pin_bytes
    }
    pub fn matches(&self, p: &PreparedTile) -> bool {
        self.source_digest == p.source_digest
            && Arc::ptr_eq(&self.world, &p.world)
            && Arc::ptr_eq(&self.chunks, &p.chunks)
            && self.source.as_ref().is_none_or(|a| {
                p.physics
                    .as_ref()
                    .ok()
                    .and_then(Option::as_ref)
                    .is_some_and(|b| Arc::ptr_eq(a, b))
            })
    }
}
const LEAF_TRIANGLES: usize = 8;
#[derive(Clone, Copy)]
struct Tri {
    // At most9 owners; remaining28 bits hold the authenticated IR layer and
    // triangle+1 (the existing capture ceilings are128 layers/1M triangles).
    owner_source: u32,
    chunk: u32,
    first: u32,
    order: u32,
    bounds: [f32; 4],
}
impl Tri {
    fn owner(&self) -> usize {
        (self.owner_source >> 28) as usize
    }
    fn chunk(&self) -> usize {
        (self.chunk & !WALL) as usize
    }
}
const WALL: u32 = 1 << 31;
const SOURCE_MASK: u32 = 0x0fff_ffff;
// Outside the existing one-million-face capture range, distinct from ambiguity.
const BORE_SOURCE:u32=SOURCE_MASK-1;
const TRIANGLE_BITS: u32 = 21;
const TRIANGLE_MASK: u32 = (1 << TRIANGLE_BITS) - 1;
const _: () = assert!(std::mem::size_of::<Tri>() == 32);
fn admit_source(t: &mut Tri, tag: u32) {
    let old = t.owner_source & SOURCE_MASK;
    t.owner_source = (t.owner_source & !SOURCE_MASK)
        | if old == 0 || old == tag {
            tag
        } else {
            SOURCE_MASK
        };
}
fn reject_ambiguous(t: &mut Tri) {
    if t.owner_source & SOURCE_MASK == SOURCE_MASK {
        t.owner_source &= !SOURCE_MASK;
    }
}
fn same_wall_source(a: [[f64; 3]; 3], b: [[f64; 3]; 3], fa: Option<u32>, fb: Option<u32>) -> bool {
    let mut a = a.map(|p| p.map(f64::to_bits));
    let mut b = b.map(|p| p.map(f64::to_bits));
    a.sort_unstable();
    b.sort_unstable();
    a == b && fa.is_some_and(|id| id != 0) && fa == fb
}
#[derive(Clone, Copy)]
struct Node {
    bounds: [f32; 4],
    start: u32,
    end: u32,
    left: u32,
    right: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct GroundTriangle {
    pub points: [[f64; 3]; 3],
    pub order: u32,
    pub(crate) source_code: u32,
}
impl GroundTriangle {
    pub(crate) fn has_bore_source(&self)->bool{self.source_code&SOURCE_MASK==BORE_SOURCE}
    pub(crate) fn has_source(&self) -> bool {
        self.source_code & SOURCE_MASK != 0
    }
}
const _: () = assert!(std::mem::size_of::<GroundTriangle>() == 80);
fn key(p: [[f32; 3]; 3]) -> [[u32; 3]; 3] {
    let mut k = p.map(|p| p.map(f32::to_bits));
    k.sort_unstable();
    k
}
fn key_hash(key: [[u32; 3]; 3]) -> u64 {
    key.into_iter().flatten().fold(0xcbf29ce484222325, |h, v| {
        (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
    })
}
fn captured_points(owners: &[Ground], owner: usize, tag: u32) -> Result<[[f64; 3]; 3]> {
    let layers = owners
        .get(owner)
        .and_then(Ground::source_layers)
        .ok_or(Error::Invalid)?;
    let l = layers
        .get((tag >> TRIANGLE_BITS) as usize)
        .ok_or(Error::Invalid)?;
    let ids = *l
        .triangles()
        .get(((tag & TRIANGLE_MASK).checked_sub(1).ok_or(Error::Invalid)?) as usize)
        .ok_or(Error::Invalid)?;
    let o = l.origin();
    Ok(ids.map(|i| {
        let p = l.positions()[i as usize];
        [o[0] + p[0], o[2] + p[2], -(o[1] + p[1])]
    }))
}
// A row owns both its chain link and one independent bucket head.
// Reverse insertion keeps the producer's original visitation order.
struct Wall {
    source: u32,
    feature: u32,
    next: u32,
    head: u32,
}
const END_WALL: u32 = u32::MAX;
fn bucket(owner: usize, feature: u32, len: usize) -> usize {
    (feature.wrapping_mul(0x9e3779b9) as usize ^ owner) % len
}
pub struct GroundIndex<'a> {
    owners: &'a [Ground],
    triangles: Vec<Tri>,
    walls: Vec<Wall>,
    bore_sources:Vec<(u32,u32,u32)>,
    nodes: Vec<Node>,
    work: u64,
    bytes: usize,
    peak_bytes: usize,
    limits: Limits,
}
fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}
fn bounds(p: [[f32; 3]; 3]) -> [f32; 4] {
    [
        p.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min),
        p.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min),
        p.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max),
        p.iter().map(|p| p[2]).fold(f32::NEG_INFINITY, f32::max),
    ]
}
fn nonvertical(p: [[f32; 3]; 3]) -> bool {
    let [a, b, c] = p.map(|p| p.map(f64::from));
    ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() > 1e-14
}
impl<'a> GroundIndex<'a> {
    pub fn prepare(
        owners: &'a [Ground],
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self> {
        Self::prepare_in_bounds(owners, limits, cancelled, None, None)
    }
    /// Optional conservative source XY extent. All ground faces are still
    /// scanned/charged; only faces that cannot intersect any source face are
    /// omitted from the worker-local index. Query/overlap ordering is unchanged.
    pub(crate) fn prepare_in_bounds(
        owners: &'a [Ground],
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
        source_bounds: Option<[f32; 4]>,
        source_faces: Option<&[[[f32; 4]; 3]]>,
    ) -> Result<Self> {
        Self::prepare_in_bounds_mode(owners,limits,&cancelled,source_bounds,source_faces,false)
    }
    /// Only the native Source/receiver representation consumes final bore-cut
    /// proof. The conservative legacy API keeps its original index and invoice.
    pub(crate) fn prepare_in_bounds_mode(
        owners:&'a [Ground],limits:Limits,cancelled:&dyn super::slices::Control,
        source_bounds:Option<[f32;4]>,source_faces:Option<&[[[f32;4];3]]>,bore:bool,
    )->Result<Self>{
        limits.validate()?;
        if owners.is_empty() || owners.len() > 9 {
            return Err(Error::MissingGround);
        }
        let mut meter = Meter {
            limits,
            work: 0,
            bytes: std::mem::size_of::<Self>(),
            cancelled,
        };
        let profile = source_faces
            .filter(|_| owners.iter().any(|o| o.source_layers().is_some()))
            .map(|s| source_bounds::SourceBounds::prepare(s, &mut meter))
            .transpose()?;
        let mut included = Vec::<u8>::new();
        if profile.is_some() {
            let total = owners
                .iter()
                .flat_map(|o| o.chunks.iter())
                .filter(|c| c.role.ground_level() == Some(0) && c.visibility.visible(true, false))
                .try_fold(0usize, |n, c| {
                    n.checked_add(c.indices.len() / 3).ok_or(Error::Limit)
                })?;
            let bytes = total.div_ceil(8);
            meter.reserve(&mut included, bytes)?;
            meter.tick(bytes as u64)?;
            included.resize(bytes, 0);
        }
        let mut count = 0usize;
        let mut wall_count = 0usize;
        let mut ordinal = 0usize;
        for (oi, o) in owners.iter().enumerate() {
            if !Arc::ptr_eq(&owners[0].world.index, &o.world.index)
                || owners[..oi].iter().any(|a| a.ticket.tile == o.ticket.tile)
            {
                return Err(Error::Foreign);
            }
            for c in o
                .chunks
                .iter()
                .filter(|c| c.role.ground_level() == Some(0) && c.visibility.visible(true, false))
            {
                for t in c.indices.as_chunks::<3>().0 {
                    meter.tick(1)?;
                    let p = t.map(|i| c.vertices[i as usize].position);
                    if p.iter().flatten().any(|v| !v.is_finite()) {
                        return Err(Error::Invalid);
                    }
                    let wall = o.render_proof
                        && c.role == crate::render_roles::Role::GroundKerb
                        && !nonvertical(p);
                    let selected = (nonvertical(p) || wall)
                        && source_bounds.is_none_or(|b| overlaps(bounds(p), b))
                        && match &profile {
                            Some(profile) => profile.overlaps(bounds(p), &mut meter)?,
                            None => true,
                        };
                    if selected {
                        count = count.checked_add(1).ok_or(Error::Limit)?;
                        wall_count += usize::from(wall);
                        if profile.is_some() {
                            included[ordinal / 8] |= 1 << (ordinal % 8);
                        }
                    }
                    ordinal += 1;
                }
            }
        }
        let mut triangles = Vec::new();
        meter.reserve(&mut triangles, count)?;
        let mut order = 0u32;
        ordinal = 0;
        for (oi, o) in owners.iter().enumerate() {
            for (ci, c) in o.chunks.iter().enumerate().filter(|(_, c)| {
                c.role.ground_level() == Some(0) && c.visibility.visible(true, false)
            }) {
                let first=ordinal;
                ordinal=ordinal.checked_add(c.indices.len()/3).ok_or(Error::Limit)?;
                let mut selected=selected::Selected::new(profile.as_ref().map(|_|included.as_slice()),first,ordinal).ok_or(Error::Invalid)?;
                while let Some(face)=selected.next(&mut |n|meter.tick(n))? {
                    let ti=face-first;
                    let t=&c.indices.as_chunks::<3>().0[ti];
                    let p = t.map(|i| c.vertices[i as usize].position);
                    let wall = o.render_proof
                        && c.role == crate::render_roles::Role::GroundKerb
                        && !nonvertical(p);
                    if profile.is_none()
                        && ((!nonvertical(p) && !wall)
                            || source_bounds.is_some_and(|b| !overlaps(bounds(p), b)))
                    {
                        continue;
                    }
                    triangles.push(Tri {
                        owner_source: u32::try_from(oi).map_err(|_| Error::Limit)? << 28,
                        chunk: u32::try_from(ci)
                            .ok()
                            .filter(|v| *v < WALL)
                            .ok_or(Error::Limit)?
                            | if wall { WALL } else { 0 },
                        first: ti.try_into().map_err(|_| Error::Limit)?,
                        order,
                        bounds: bounds(p),
                    });
                    if !wall {
                        order = order.checked_add(1).ok_or(Error::Limit)?;
                    }
                }
            }
        }
        if triangles.len()!=count{return Err(Error::Invalid);}
        if count == 0 {
            return Err(Error::MissingGround);
        }
        // A temporary exact-key table maps the existing rounded receiver
        // faces to authenticated IR lineage. No source geometry is copied and
        // no sorting/nearest truncation is needed. The SAME8MiB cap prepays
        // this table along with the original32-byte BVH rows and all nodes.
        let mut bore_sources=Vec::new();
        let mut peak_bytes = meter.bytes;
        if owners.iter().any(|o| o.source_layers().is_some()) {
            let capacity = count
                .checked_mul(2)
                .and_then(usize::checked_next_power_of_two)
                .ok_or(Error::Limit)?;
            let mut slots = Vec::<u32>::new();
            meter.reserve(&mut slots, capacity)?;
            meter.tick(capacity as u64)?;
            slots.resize(capacity, 0);
            // An exact XYZ permutation must have the same XZ minima.
            // Normalize signed zeros since min can retain either sign.
            // A positive bit only buys a probe of the full owner/XYZ table.
            let mut minima = Vec::<u64>::new();
            let words = if count >= 1024 { capacity / 32 } else { 0 };
            meter.reserve(&mut minima, words)?;
            meter.tick(words as u64)?;
            minima.resize(words, 0);
            let minimum_bit = |b: [f32; 4]| {
                let bits = |v: f32| if v == 0.0 { 0 } else { v.to_bits() };
                let h = (u64::from(bits(b[0])) << 32 | u64::from(bits(b[1])))
                    .wrapping_mul(0x9e3779b97f4a7c15);
                ((h >> 32) as usize & (words - 1), 1u64 << (h >> 58))
            };
            let points = |t: &Tri| -> Result<[[f32; 3]; 3]> {
                let c = &owners[t.owner()].chunks[t.chunk()];
                c.indices[t.first as usize * 3..t.first as usize * 3 + 3]
                    .try_into()
                    .map(|ids: [u32; 3]| ids.map(|i| c.vertices[i as usize].position))
                    .map_err(|_| Error::Invalid)
            };
            let slot = |owner: usize, k: [[u32; 3]; 3]| {
                ((key_hash(k) ^ (owner as u64).wrapping_mul(0x9e3779b97f4a7c15)) as usize)
                    & (capacity - 1)
            };
            for (ti, t) in triangles.iter().enumerate() {
                if owners[t.owner()].source_layers().is_none() {
                    continue;
                }
                meter.tick(10)?;
                if words != 0 {
                    meter.tick(1)?;
                    let (at, bit) = minimum_bit(t.bounds);
                    minima[at] |= bit;
                }
                let mut at = slot(t.owner(), key(points(t)?));
                while slots[at] != 0 {
                    meter.tick(1)?;
                    at = (at + 1) & (capacity - 1);
                }
                slots[at] = u32::try_from(ti + 1).map_err(|_| Error::Limit)?;
            }
            for (oi, o) in owners.iter().enumerate() {
                if let Some(layers) = o.source_layers() {
                    for (li, l) in layers.iter().enumerate().filter(|(_, l)| {
                        l.level() == 0
                            && matches!(
                                l.kind(),
                                crate::physics_source::Kind::Terrain
                                    | crate::physics_source::Kind::Road
                                    | crate::physics_source::Kind::Kerb
                            )
                    }) {
                        for (ti, _) in l.triangles().iter().enumerate() {
                            meter.tick(1)?;
                            let tag = (u32::try_from(li).map_err(|_| Error::Limit)?
                                << TRIANGLE_BITS)
                                | u32::try_from(ti + 1).map_err(|_| Error::Limit)?;
                            if li >= 128 || ti + 1 > TRIANGLE_MASK as usize || tag == SOURCE_MASK || tag==BORE_SOURCE {
                                return Err(Error::Limit);
                            }
                            let source =
                                captured_points(owners, oi, tag)?.map(|p| p.map(|v| v as f32));
                            let rect = bounds(source);
                            if source_bounds.is_some_and(|b| !overlaps(rect, b)) {
                                continue;
                            }
                            if words != 0 {
                                meter.tick(1)?;
                                let (at, bit) = minimum_bit(rect);
                                if minima[at] & bit == 0 {
                                    continue;
                                }
                            }
                            meter.tick(9)?;
                            let exact = key(source);
                            let mut at = slot(oi, exact);
                            while slots[at] != 0 {
                                meter.tick(10)?;
                                let t = &mut triangles[(slots[at] - 1) as usize];
                                // Hash collisions never establish proof. Every
                                // owner and all nine XYZ words must match.
                                if t.owner() == oi && key(points(t)?) == exact {
                                    let old = t.owner_source & SOURCE_MASK;
                                    // Two-sided authored walls repeat the SAME
                                    // original XYZ face. Distinct pre-cast
                                    // geometry or feature identity stays ambiguous.
                                    let duplicate = t.chunk & WALL != 0
                                        && l.kind() == crate::physics_source::Kind::Kerb
                                        && l.provenance()
                                            == crate::physics_source::Provenance::Kerb
                                        && old != 0
                                        && old != SOURCE_MASK
                                        && old != tag
                                        && {
                                            meter.tick(30)?;
                                            let a = captured_points(owners, oi, old)?;
                                            let b = captured_points(owners, oi, tag)?;
                                            let feature = |tag: u32| {
                                                o.world.render_ground_feature(
                                                    (tag >> TRIANGLE_BITS) as usize,
                                                    ((tag & TRIANGLE_MASK) - 1) as usize,
                                                )
                                            };
                                            same_wall_source(a, b, feature(old), feature(tag))
                                        };
                                    if !duplicate {
                                        admit_source(t, tag);
                                    }
                                }
                                at = (at + 1) & (capacity - 1);
                            }
                        }
                    }
                }
            }
            // The real tunnel cutter supplies its own pre-final-cast floor
            // corners. Authenticate every final XYZ word against that private
            // immutable World witness; no nearest-parent or physical fallback.
            if bore&&owners.iter().any(|o|o.render_proof&&!o.world.render_bore.triangles().is_empty()){
                let mut tags=Vec::new();meter.reserve(&mut tags,count)?;meter.tick(count as u64)?;tags.resize(count,0_u32);
                meter.reserve(&mut bore_sources,count)?;
                for (oi,o) in owners.iter().enumerate().filter(|(_,o)|o.render_proof){
                    for (bi,proof) in o.world.render_bore.triangles().iter().enumerate(){
                        meter.tick(1)?;
                        let cast=proof.map(|p|p.map(|v|v as f32));
                        if source_bounds.is_some_and(|b|!overlaps(bounds(cast),b)){continue;}
                        meter.tick(9)?;let exact=key(cast);let mut at=slot(oi,exact);
                        while slots[at]!=0 {
                            meter.tick(10)?;let ti=(slots[at]-1) as usize;let t=&triangles[ti];
                            if t.owner()==oi&&t.chunk&WALL==0&&key(points(t)?)==exact {
                                let tag=u32::try_from(bi+1).map_err(|_|Error::Limit)?;
                                if tags[ti]==0 {tags[ti]=tag;}
                                else if tags[ti]!=u32::MAX&&tags[ti]!=tag {
                                    meter.tick(30)?;
                                    let mut a=o.world.render_bore.triangles()[(tags[ti]-1) as usize].map(|p|p.map(f64::to_bits));
                                    let mut b=proof.map(|p|p.map(f64::to_bits));a.sort_unstable();b.sort_unstable();
                                    if a!=b {tags[ti]=u32::MAX;}
                                }
                            }
                            at=(at+1)&(capacity-1);
                        }
                    }
                }
                meter.tick(count as u64*2)?;
                for (t,tag) in triangles.iter_mut().zip(&tags){
                    if *tag!=0&&*tag!=u32::MAX {
                        bore_sources.push((t.order,t.owner() as u32,*tag));
                        if t.owner_source&SOURCE_MASK==0 {t.owner_source|=BORE_SOURCE;}
                    }
                }
                let comparisons=std::cell::Cell::new(0_u64);
                bore_sources.sort_unstable_by(|a,b|{comparisons.set(comparisons.get()+1);a.0.cmp(&b.0)});
                meter.tick(comparisons.get())?;
                peak_bytes=peak_bytes.max(meter.bytes);
                let bytes=tags.capacity()*std::mem::size_of::<u32>();drop(tags);meter.bytes=meter.bytes.checked_sub(bytes).ok_or(Error::Invalid)?;
            }
            // Rounded duplicates with ambiguous IR lineage remain unproven.
            for t in &mut triangles {
                reject_ambiguous(t);
            }
            #[cfg(test)]
            if std::env::var_os("SOP_RAIL_INDEX_PROBE").is_some() {
                eprintln!(
                    "GROUND_INDEX count={count} slots={capacity} bytes={} cap={} work={}",
                    meter.bytes, meter.limits.bytes, meter.work
                );
            }
            let scratch_bytes = slots.capacity() * std::mem::size_of::<u32>()
                + minima.capacity() * std::mem::size_of::<u64>();
            drop(minima);
            peak_bytes = peak_bytes.max(meter.bytes);
            drop(slots);
            meter.bytes = meter
                .bytes
                .checked_sub(scratch_bytes)
                .ok_or(Error::Invalid)?;
        }
        peak_bytes = peak_bytes.max(meter.bytes);
        let scratch = profile
            .as_ref()
            .map_or(0, source_bounds::SourceBounds::bytes)
            + included.capacity();
        drop(profile);
        drop(included);
        meter.bytes = meter.bytes.checked_sub(scratch).ok_or(Error::Invalid)?;
        let mut walls = Vec::new();
        meter.reserve(&mut walls, wall_count)?;
        meter.tick(triangles.len() as u64)?;
        triangles.retain(|t| {
            if t.chunk & WALL != 0 {
                walls.push(Wall{source:t.owner_source,feature:0,next:END_WALL,head:END_WALL});
                false
            } else {
                true
            }
        });
        if walls.len()>=END_WALL as usize{return Err(Error::Limit);}
        for i in (0..walls.len()).rev() {
            meter.tick(1)?;
            let code=walls[i].source;
            let tag=code&SOURCE_MASK;
            let owner=(code>>28) as usize;
            if tag==0 {continue;}
            meter.tick(6)?;
            let Some(feature)=owners[owner].world.render_ground_feature(
                (tag>>TRIANGLE_BITS) as usize,
                (tag&TRIANGLE_MASK).checked_sub(1).ok_or(Error::Invalid)? as usize
            ) else {continue};
            let slot=bucket(owner,feature,walls.len());
            walls[i].feature=feature;
            walls[i].next=walls[slot].head;
            walls[slot].head=i as u32;
        }
        count = triangles.len();
        let node_cap = Self::node_capacity(count, &mut meter)?;
        let mut nodes = Vec::new();
        meter.reserve(&mut nodes, node_cap)?;
        Self::build(&mut triangles, &mut nodes, 0, count, &mut meter).map_err(|e| {
            if e == Error::Limit {
                Error::ProjectionLimit {
                    stage: "ground BVH",
                    work: meter.work,
                    bytes: meter.bytes,
                    face: count,
                }
            } else {
                e
            }
        })?;
        if nodes.len() != node_cap {
            return Err(Error::Invalid);
        }
        Ok(Self {
            owners,
            triangles,
            walls,
            bore_sources,
            nodes,
            work: meter.work,
            bytes: meter.bytes,
            peak_bytes: peak_bytes.max(meter.bytes),
            limits,
        })
    }
    /// Count the SAME balanced median tree before allocating it. At the first
    /// level whose floor-sized spans fit a leaf, spans have size q or q+1.
    /// All earlier levels split completely; only q==8 can leave nine-face
    /// spans, each producing exactly two additional leaf nodes.
    fn node_capacity(count: usize, meter: &mut Meter<'_>) -> Result<usize> {
        if count == 0 {
            return Err(Error::MissingGround);
        }
        let mut spans = 1usize;
        loop {
            meter.tick(1)?;
            if count / spans <= LEAF_TRIANGLES {
                break;
            }
            spans = spans.checked_mul(2).ok_or(Error::Limit)?;
        }
        meter.tick(6)?;
        let split = if count / spans == LEAF_TRIANGLES {
            count % spans
        } else {
            0
        };
        spans
            .checked_mul(2)
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| split.checked_mul(2).and_then(|s| n.checked_add(s)))
            .ok_or(Error::Limit)
    }
    fn build(
        t: &mut [Tri],
        nodes: &mut Vec<Node>,
        start: usize,
        end: usize,
        meter: &mut Meter<'_>,
    ) -> Result<u32> {
        meter.tick((end - start) as u64)?;
        let mut b = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for r in &t[start..end] {
            for k in 0..2 {
                b[k] = b[k].min(r.bounds[k]);
                b[k + 2] = b[k + 2].max(r.bounds[k + 2]);
            }
        }
        let id = nodes.len().try_into().map_err(|_| Error::Limit)?;
        if nodes.len() == nodes.capacity() {
            return Err(Error::Limit);
        }
        nodes.push(Node {
            bounds: b,
            start: start as u32,
            end: end as u32,
            left: u32::MAX,
            right: u32::MAX,
        });
        if end - start > LEAF_TRIANGLES {
            let axis = usize::from(b[3] - b[1] > b[2] - b[0]);
            let n = end - start;
            let mid = start + n / 2;
            Self::select(t, start, end, mid, axis, meter)?;
            let left = Self::build(t, nodes, start, mid, meter)?;
            let right = Self::build(t, nodes, mid, end, meter)?;
            nodes[id as usize].left = left;
            nodes[id as usize].right = right;
        }
        Ok(id)
    }
    fn select(
        t: &mut [Tri],
        lo: usize,
        hi: usize,
        nth: usize,
        axis: usize,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        let cmp = |a: Tri, b: Tri| {
            (f64::from(a.bounds[axis]) + f64::from(a.bounds[axis + 2]))
                .total_cmp(&(f64::from(b.bounds[axis]) + f64::from(b.bounds[axis + 2])))
                .then(a.order.cmp(&b.order))
        };
        // The unique order tie-break selects the SAME median and left/right
        // face sets as the old repeated Lomuto partition. Queries still sort
        // by original order. Standard bounded selection avoids adversarial
        // repeated scans of a large real receiver bank.
        meter.tick(0)?;
        let comparisons = std::cell::Cell::new(0_u64);
        t[lo..hi].select_nth_unstable_by(nth - lo, |a, b| {
            comparisons.set(comparisons.get() + 1);
            cmp(*a, *b)
        });
        meter.tick(comparisons.get())?;
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn preparation_bytes(&self) -> usize {
        self.peak_bytes
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    /// Actual nodes and paid capacity, for the existing resource receipt.
    pub fn tree_nodes(&self) -> (usize, usize) {
        (self.nodes.len(), self.nodes.capacity())
    }
    pub fn triangles(&self) -> usize {
        self.triangles.len()
    }
    pub(crate) fn source(&self, t: &GroundTriangle) -> Result<Option<[[f64; 3]; 3]>> {
        if t.source_code&SOURCE_MASK==BORE_SOURCE{return self.bore_source(t);}
        let tag = t.source_code & SOURCE_MASK;
        if tag == 0 {
            return Ok(None);
        }
        let proof = captured_points(self.owners, (t.source_code >> 28) as usize, tag)?;
        let mut mapped = [[0.; 3]; 3];
        for (i, p) in t.points.iter().enumerate() {
            mapped[i] = *proof
                .iter()
                .find(|q| {
                    q.map(|v| v as f32).map(f32::to_bits) == p.map(|v| v as f32).map(f32::to_bits)
                })
                .ok_or(Error::Invalid)?;
        }
        Ok(Some(mapped))
    }
    /// A separate proof namespace for the real final bore cast. Reset seam
    /// caches before using it: the ordinary pre-ground witness stays unchanged.
    pub(super) fn bore_layers(&self, owner: usize) -> Option<&[crate::physics_source::Layer]> {
        self.owners.get(owner)?.world.render_ground_layers()
    }
    pub(crate) fn has_bore_sources(&self) -> bool { !self.bore_sources.is_empty() }
    pub(crate) fn bore_source(&self,t:&GroundTriangle)->Result<Option<[[f64;3];3]>>{
        if self.bore_sources.is_empty(){return Ok(None);}
        let owner=(t.source_code>>28) as usize;
        let o=self.owners.get(owner).ok_or(Error::Foreign)?;
        if !o.render_proof||o.world.render_bore.triangles().is_empty(){return Ok(None);}
        if let Ok(i)=self.bore_sources.binary_search_by_key(&t.order,|p|p.0){
            if self.bore_sources[i].1 as usize!=owner{return Err(Error::Foreign);}
            let proof=*o.world.render_bore.triangles().get((self.bore_sources[i].2-1) as usize).ok_or(Error::Invalid)?;
            let mut mapped=[[0.;3];3];
            for (i,p) in t.points.iter().enumerate(){mapped[i] = *proof.iter().find(|q|q.map(|v|v as f32).map(f32::to_bits)==p.map(|v|v as f32).map(f32::to_bits)).ok_or(Error::Foreign)?;}
            return Ok(Some(mapped));
        }
        // An unchanged genuine Terrain/Road face is already the exact f32
        // input to the native bore stage. Authenticate the original producer
        // first; kerbs, unproved floors and other families remain ineligible.
        if t.source_code&SOURCE_MASK==BORE_SOURCE{return Err(Error::Invalid);}
        if self.source_partition(t).is_some_and(|p|matches!(p.2,crate::physics_source::Kind::Terrain|crate::physics_source::Kind::Road))&&self.source(t)?.is_some(){return Ok(Some(t.points));}
        Ok(None)
    }
    /// Only actual World render witnesses carry authored curb topology. The
    /// token is private producer data and is scoped to the pinned World, never
    /// an ID shared between owners or inferred from final-f32 geometry.
    pub(crate) fn curb_feature(&self, t: &GroundTriangle) -> Option<(usize, u32)> {
        use crate::physics_source::{Kind, Provenance};
        let owner = (t.source_code >> 28) as usize;
        let tag = t.source_code & SOURCE_MASK;
        if tag == 0 {
            return None;
        }
        let o = self.owners.get(owner).filter(|o| o.render_proof)?;
        let li = (tag >> TRIANGLE_BITS) as usize;
        let l = o.world.render_ground_layers()?.get(li)?;
        if l.kind() != Kind::Kerb || l.provenance() != Provenance::Kerb || l.level() != 0 {
            return None;
        }
        Some((
            owner,
            o.world
                .render_ground_feature(li, ((tag & TRIANGLE_MASK) - 1) as usize)?,
        ))
    }
    pub(crate) fn curb_road(&self, owner: usize, t: &GroundTriangle) -> bool {
        self.road_drape(t).is_some_and(|(o, _)| o == owner)
    }
    /// Actual unrounded World road-drape owner/layer, never a physics fallback.
    pub(crate) fn road_drape(&self, t: &GroundTriangle) -> Option<(usize, usize)> {
        self.source_partition(t).filter(|p|p.2==crate::physics_source::Kind::Road).map(|(owner,layer,_)|(owner,layer))
    }
    pub(super) fn road_between(&self,a:&GroundTriangle,b:&GroundTriangle,face:[[f64;3];3],meter:&mut Meter<'_>)->Result<bool>{
        let Some((owner,layer))=self.road_drape(a) else{return Ok(false)};
        if self.road_drape(b)!=Some((owner,layer)){return Ok(false);}
        let x=a.source_code & SOURCE_MASK;
        let y=b.source_code & SOURCE_MASK;
        for tag in x.min(y)+1..x.max(y) {
            meter.tick(18)?;
            let raw=captured_points(self.owners,owner,tag)?;
            if face.iter().all(|v|raw.contains(v)){return Ok(true);}
        }
        Ok(false)
    }
    /// Kerb top triangles can be emitted in separate clipped runs. Search
    /// only within the contiguous, authenticated feature of the live face.
    /// The caller meters every lookup and proves actual XYZ adjacency.
    pub(super) fn curb_neighbour(
        &self, t: &GroundTriangle, next: bool, distance: u32,
    ) -> Result<Option<[[f64; 3]; 3]>> {
        let Some((owner, feature)) = self.curb_feature(t) else { return Ok(None) };
        let tag = t.source_code & SOURCE_MASK;
        let n = tag & TRIANGLE_MASK;
        let other = if next { n.checked_add(distance) } else { n.checked_sub(distance) };
        let Some(other) = other.filter(|k| (1..=TRIANGLE_MASK).contains(k)) else { return Ok(None) };
        let layer = (tag >> TRIANGLE_BITS) as usize;
        if self.owners[owner].world.render_ground_feature(layer, (other - 1) as usize) != Some(feature) {
            return Ok(None);
        }
        captured_points(self.owners, owner, tag - n + other).map(Some)
    }
    /// A cut TIN can leave a narrow wedge exactly one kerb lift above
    /// adjacent road fragments. Require the actual three unrounded corners
    /// from this same render owner, never a search in neighbouring tiles.
    pub(super) fn lifted_terrain_face(
        &self,owner:usize,face:[[f64;3];3],meter:&mut Meter<'_>,
    )->Result<bool>{
        use crate::physics_source::{Kind,Provenance};
        let layers=self.owners.get(owner).filter(|o|o.render_proof)
            .and_then(|o|o.world.render_ground_layers()).ok_or(Error::Invalid)?;
        for layer in layers {
            meter.tick(4)?;
            if layer.level()!=0 || layer.kind()!=Kind::Terrain || layer.provenance()!=Provenance::TerrainTin {continue;}
            let origin=layer.origin();
            for ids in layer.triangles(){
                meter.tick(24)?;
                let raw=ids.map(|i|{
                    let p=layer.positions()[i as usize];
                    [origin[0]+p[0],origin[2]+p[2],-(origin[1]+p[1])]
                });
                if face.iter().all(|p|raw.iter().any(|q|{
                    p[0]==q[0] && p[2]==q[2] && {
                        let top=p[1]+crate::kerb_height::KERB_HEIGHT;
                        (top-q[1]).abs()<=32.*f64::EPSILON*(top.abs()+q[1].abs()+1.)
                            && (top as f32).to_bits()==(q[1] as f32).to_bits()
                    }
                })){return Ok(true);}
            }
        }
        Ok(false)
    }
    /// Bounded neighbours in the same authenticated terrain or road producer.
    /// Adjacency in storage alone proves nothing about their shared edges.
    pub(super) fn partition_neighbour(&self, t: &GroundTriangle, next: bool, distance:u32) -> Result<Option<[[f64; 3]; 3]>> {
        let Some((owner, layer, _)) = self.source_partition(t) else { return Ok(None) };
        let tag = t.source_code & SOURCE_MASK;
        if tag == BORE_SOURCE { return Ok(None); }
        let n = tag & TRIANGLE_MASK;
        let count = self.owners[owner].source_layers().ok_or(Error::Invalid)?[layer].triangles().len();
        let other=if next{n.checked_add(distance)}else{n.checked_sub(distance)};
        let Some(other)=other.filter(|&k|n!=0&&k>0&&k<=TRIANGLE_MASK&&k as usize<=count)else{return Ok(None);};
        captured_points(self.owners,owner,tag-n+other).map(Some)
    }
    /// Typed unrounded level-zero producers from one actual render packet.
    /// This is eligibility only: independent exact edge/opposite-interior and
    /// endpoint-cast proofs must establish every repaired footprint fragment.
    pub(super) fn cut_terrain(&self, t: &GroundTriangle, owner: usize) -> bool {
        use crate::physics_source::{Kind, Provenance};
        let tag = t.source_code & SOURCE_MASK;
        tag != 0 && tag != BORE_SOURCE && (t.source_code >> 28) as usize == owner
            && self.owners.get(owner).filter(|o|o.render_proof)
                .and_then(|o| o.world.render_ground_layers())
                .and_then(|l| l.get((tag >> TRIANGLE_BITS) as usize))
                .is_some_and(|l| l.level()==0 && l.kind()==Kind::Terrain
                    && matches!(l.provenance(), Provenance::TerrainTin | Provenance::TerrainLattice))
    }
    pub(crate) fn source_partition(&self,t:&GroundTriangle)->Option<(usize,usize,crate::physics_source::Kind)>{
        self.partition::<false>(t)
    }
    pub(crate) fn refined_curb_partition(&self,t:&GroundTriangle)->Option<(usize,usize,crate::physics_source::Kind)>{
        self.partition::<true>(t)
    }
    pub(crate) fn partition_key(&self,t:&GroundTriangle)->Option<u32>{
        (t.source_code&SOURCE_MASK!=0).then_some(t.source_code>>TRIANGLE_BITS)
    }
    fn partition<const CURB:bool>(&self,t:&GroundTriangle)->Option<(usize,usize,crate::physics_source::Kind)>{
        use crate::physics_source::{Kind, Provenance};
        let owner = (t.source_code >> 28) as usize;
        let tag = t.source_code & SOURCE_MASK;
        if tag == 0 {
            return None;
        }
        let layer = (tag >> TRIANGLE_BITS) as usize;
        let l=self.owners
            .get(owner)
            .filter(|o| o.render_proof)
            .and_then(|o| o.world.render_ground_layers())
            .and_then(|l| l.get(layer))?;
        (l.level()==0&&(matches!((l.kind(),l.provenance()),(Kind::Terrain,Provenance::TerrainTin)|(Kind::Road,Provenance::RoadDrape))
            ||CURB&&matches!((l.kind(),l.provenance()),(Kind::Kerb,Provenance::Kerb))))
            .then_some((owner,layer,l.kind()))
    }
    pub(crate) fn kerb_pair(
        &self,
        top: &GroundTriangle,
        road: &GroundTriangle,
        meter: &mut Meter<'_>,
        visit: &mut KerbPairVisit<'_>,
    ) -> Result<bool> {
        let Some((owner, id)) = self.curb_feature(top) else {
            return Ok(false);
        };
        if !self.curb_road(owner, road) {
            return Ok(false);
        }
        if self.walls.is_empty(){return Ok(false);}
        meter.tick(2)?;
        let mut i=self.walls[bucket(owner,id,self.walls.len())].head;
        while i!=END_WALL {
            meter.tick(1)?;
            let a=&self.walls[i as usize];
            i=a.next;
            if (a.source>>28) as usize != owner || a.feature != id {
                continue;
            }
            let mut j=i;
            while j!=END_WALL {
                meter.tick(1)?;
                let b=&self.walls[j as usize];
                j=b.next;
                if (b.source>>28) as usize != owner || b.feature != id {
                    continue;
                }
                meter.tick(18)?;
                let a = captured_points(self.owners, owner, a.source & SOURCE_MASK)?;
                let b = captured_points(self.owners, owner, b.source & SOURCE_MASK)?;
                if visit(a, b, meter)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    /// A bounded query returns complete candidates in original owner/chunk/face
    /// order, never a nearest/truncated subset.
    pub fn query(
        &self,
        source: [[f64; 4]; 3],
        out: &mut Vec<GroundTriangle>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<u64> {
        let mut meter = Meter {
            limits: self.limits,
            work: 0,
            bytes: 0,
            cancelled:&cancelled,
        };
        self.query_meter(source, out, &mut meter)?;
        Ok(meter.work)
    }
    pub(crate) fn query_meter(
        &self,
        source: [[f64; 4]; 3],
        out: &mut Vec<GroundTriangle>,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        self.query_mode_meter(source, out, true, meter)
    }
    pub(crate) fn query_mode_meter(
        &self,
        source: [[f64; 4]; 3],
        out: &mut Vec<GroundTriangle>,
        source_neighbours: bool,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        if out.capacity() < self.limits.local_candidates {
            return Err(Error::Limit);
        }
        if source.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        out.clear();
        let lo = [
            source.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            source.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min),
        ];
        let hi = [
            source
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max),
            source
                .iter()
                .map(|p| p[2])
                .fold(f64::NEG_INFINITY, f64::max),
        ];
        let b = [
            (lo[0] as f32).next_down(),
            (lo[1] as f32).next_down(),
            (hi[0] as f32).next_up(),
            (hi[1] as f32).next_up(),
        ];
        meter.tick(3)?;
        self.visit(
            0,
            b,
            &triangle_query::Query::new(source.map(|p| [p[0], p[2]])),
            out,
            source_neighbours,
            meter,
        )?;
        // Most small leaves already arrive in receiver order. Only run
        // the general sort for a genuinely unordered bank.
        if out.len()>1 {
            meter.tick((out.len()-1) as u64)?;
            if !out.is_sorted_by_key(|t|t.order) {
                // Insertion sort the small local bank, charging each actual
                // comparison and swap. No heap scratch or unmetered sort.
                for i in 1..out.len() {
                    for j in (1..=i).rev() {
                        meter.tick(1)?;
                        if out[j-1].order<=out[j].order {break;}
                        meter.tick(1)?;
                        out.swap(j-1,j);
                    }
                }
            }
        }
        Ok(())
    }
    /// A complete ordered page, not a nearest/truncated candidate subset. The
    /// next page starts strictly after the previous original triangle order.
    pub fn query_page(
        &self,
        source: [[f64; 4]; 3],
        after: Option<u32>,
        out: &mut Vec<GroundTriangle>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(u64, bool)> {
        let mut meter = Meter {
            limits: self.limits,
            work: 0,
            bytes: 0,
            cancelled:&cancelled,
        };
        let more = self.query_page_meter(source, after, out, &mut meter)?;
        Ok((meter.work, more))
    }
    pub(crate) fn query_page_meter(
        &self,
        source: [[f64; 4]; 3],
        after: Option<u32>,
        out: &mut Vec<GroundTriangle>,
        meter: &mut Meter<'_>,
    ) -> Result<bool> {
        self.query_page_mode_meter(source, after, out, true, meter)
    }
    pub(crate) fn query_page_mode_meter(
        &self,
        source: [[f64; 4]; 3],
        after: Option<u32>,
        out: &mut Vec<GroundTriangle>,
        source_neighbours: bool,
        meter: &mut Meter<'_>,
    ) -> Result<bool> {
        if out.capacity() < self.limits.local_candidates {
            return Err(Error::Limit);
        }
        if source.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        out.clear();
        let lo = [
            source.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            source.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min),
        ];
        let hi = [
            source
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max),
            source
                .iter()
                .map(|p| p[2])
                .fold(f64::NEG_INFINITY, f64::max),
        ];
        let b = [
            (lo[0] as f32).next_down(),
            (lo[1] as f32).next_down(),
            (hi[0] as f32).next_up(),
            (hi[1] as f32).next_up(),
        ];
        let mut more = false;
        self.visit_page(
            0,
            b,
            source.map(|p| [p[0], p[2]]),
            after,
            out,
            &mut more,
            source_neighbours,
            meter,
        )?;
        meter.tick(out.len() as u64 * 8)?;
        out.sort_unstable_by_key(|t| t.order);
        Ok(more)
    }
    #[allow(clippy::too_many_arguments)]
    fn visit_page(
        &self,
        id: u32,
        b: [f32; 4],
        source: [[f64; 2]; 3],
        after: Option<u32>,
        out: &mut Vec<GroundTriangle>,
        more: &mut bool,
        source_neighbours: bool,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        meter.tick(1)?;
        let node = self.nodes[id as usize];
        if !overlaps(node.bounds, b) {
            return Ok(());
        }
        if node.left != u32::MAX {
            self.visit_page(
                node.left,
                b,
                source,
                after,
                out,
                more,
                source_neighbours,
                meter,
            )?;
            return self.visit_page(
                node.right,
                b,
                source,
                after,
                out,
                more,
                source_neighbours,
                meter,
            );
        }
        for t in &self.triangles[node.start as usize..node.end as usize] {
            meter.tick(2)?;
            if after.is_some_and(|order| t.order <= order) || !overlaps(t.bounds, b) {
                continue;
            }
            let c = &self.owners[t.owner()].chunks[t.chunk()];
            let points = c.indices[t.first as usize * 3..t.first as usize * 3 + 3]
                .try_into()
                .map(|v: [u32; 3]| v.map(|i| c.vertices[i as usize].position.map(f64::from)))
                .map_err(|_| Error::Invalid)?;
            if !self.intersects_source(t, source, points, source_neighbours, meter)? {
                continue;
            }
            let candidate = GroundTriangle {
                points,
                order: t.order,
                source_code: t.owner_source,
            };
            if out.len() < self.limits.local_candidates {
                out.push(candidate);
            } else {
                *more = true;
                // Keep precisely the smallest original orders in this page.
                let mut largest = 0;
                for i in 1..out.len() {
                    meter.tick(1)?;
                    if out[i].order > out[largest].order {
                        largest = i;
                    }
                }
                meter.tick(1)?;
                if candidate.order < out[largest].order {
                    out[largest] = candidate;
                }
            }
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn visit(
        &self,
        id: u32,
        b: [f32; 4],
        source: &triangle_query::Query,
        out: &mut Vec<GroundTriangle>,
        source_neighbours: bool,
        meter: &mut Meter<'_>,
    ) -> Result<()> {
        meter.tick(1)?;
        let node = self.nodes[id as usize];
        if !overlaps(node.bounds, b) {
            return Ok(());
        }
        if node.left != u32::MAX {
            self.visit(node.left, b, source, out, source_neighbours, meter)?;
            return self.visit(node.right, b, source, out, source_neighbours, meter);
        }
        for t in &self.triangles[node.start as usize..node.end as usize] {
            meter.tick(1)?;
            if !overlaps(t.bounds, b) {
                continue;
            }
            let c = &self.owners[t.owner()].chunks[t.chunk()];
            let points = c.indices[t.first as usize * 3..t.first as usize * 3 + 3]
                .try_into()
                .map(|v: [u32; 3]| v.map(|i| c.vertices[i as usize].position.map(f64::from)))
                .map_err(|_| Error::Invalid)?;
            if source.separated(points,&mut |n|meter.tick(n))? ||
                !self.intersects_source(t, source.points, points, source_neighbours, meter)? {
                continue;
            }
            if out.len() == self.limits.local_candidates {
                return Err(Error::LocalCandidates);
            }
            out.push(GroundTriangle {
                points,
                order: t.order,
                source_code: t.owner_source,
            });
        }
        Ok(())
    }

    /// A cast-displaced neighbor is still needed by the exact Source seam
    /// certificate. This is query admission only: overlay uses the real cast
    /// plane, and source adjacency/rounding must independently prove a repair.
    fn intersects_source(
        &self,
        t: &Tri,
        source: [[f64; 2]; 3],
        points: [[f64; 3]; 3],
        source_neighbours: bool,
        meter: &mut Meter<'_>,
    ) -> Result<bool> {
        if triangle_query::intersects(source, points.map(|p| [p[0], p[2]]), &mut |work|meter.tick(work))? {
            return Ok(true);
        }
        let tag = t.owner_source & SOURCE_MASK;
        if !source_neighbours || tag == 0 {
            return Ok(false);
        }
        // The next link in a clipped T junction may touch only the boundary.
        // On retry include an authenticated vertex unless a Source half-plane
        // separates it even after casting. This only finds candidates. Exact
        // adjacency and finite cast wedges still have to cover every piece.
        meter.tick(30)?;
        let query=triangle_query::Query::new(source);
        for p in points {
            if !query.separated([p;3],&mut |n|meter.tick(n))? {return Ok(true);}
        }
        // Subdivision can leave both ends of a long receiver outside this
        // piece. Test the converse as well, using the same cast guard.
        meter.tick(30)?;
        let receiver=triangle_query::Query::new(points.map(|p|[p[0],p[2]]));
        for [x,y] in source {
            if !receiver.separated([[x,0.,y];3],&mut |n|meter.tick(n))? {return Ok(true);}
        }
        meter.tick(if tag==BORE_SOURCE{64}else{9})?;
        let original = if tag==BORE_SOURCE {
            self.bore_source(&GroundTriangle{points,order:t.order,source_code:t.owner_source})?.ok_or(Error::Invalid)?
        }else{captured_points(self.owners, t.owner(), tag)?};
        triangle_query::intersects(
            source,
            original.map(|p| [p[0], p[2]]),
            &mut |work|meter.tick(work),
        )
    }
}

#[cfg(test)]
mod source_proof_tests {
    use super::*;
    #[test]
    fn two_sided_wall_duplicate_requires_exact_original_words_and_nonzero_same_feature() {
        let a = [
            [4096.00005, 5., 4096.],
            [4097., 5., 4096.],
            [4097., 5.12, 4096.],
        ];
        let b = [a[0], a[2], a[1]];
        assert!(same_wall_source(a, b, Some(7), Some(7)));
        for (x, y) in [
            (None, None),
            (Some(0), Some(0)),
            (Some(7), None),
            (Some(7), Some(8)),
        ] {
            assert!(!same_wall_source(a, b, x, y));
        }
        let mut distinct = b;
        distinct[0][0] += 1e-5;
        assert_eq!(
            key(a.map(|p| p.map(|v| v as f32))),
            key(distinct.map(|p| p.map(|v| v as f32)))
        );
        assert!(!same_wall_source(a, distinct, Some(7), Some(7)));
        let moved = b.map(|mut p| {
            p[1] += 1.;
            p
        });
        assert!(!same_wall_source(a, moved, Some(7), Some(7)));
    }
    #[test]
    fn distinct_source_faces_with_identical_final_words_remain_unproven() {
        let a = [
            [4096.00005, 5., 4096.],
            [4097., 5., 4096.],
            [4096., 5., 4097.],
        ];
        let mut b = a;
        b[0][0] += 0.00001;
        assert_ne!(a, b);
        assert_eq!(
            key(a.map(|p| p.map(|v| v as f32))),
            key(b.map(|p| p.map(|v| v as f32)))
        );
        let mut t = Tri {
            owner_source: 3 << 28,
            chunk: 0,
            first: 0,
            order: 0,
            bounds: [4096., 4096., 4097., 4097.],
        };
        admit_source(&mut t, 1);
        admit_source(&mut t, 1);
        assert_eq!(t.owner_source & SOURCE_MASK, 1);
        admit_source(&mut t, (1 << TRIANGLE_BITS) | 1);
        admit_source(&mut t, 1);
        reject_ambiguous(&mut t);
        assert_eq!(t.owner(), 3);
        assert!(
            !GroundTriangle {
                points: a.map(|p| p.map(|v| f64::from(v as f32))),
                order: 0,
                source_code: t.owner_source
            }
            .has_source()
        );
    }
}
