//! Versioned original-source CPU cycle frames. This is geometry availability,
//! not native population/rider/contact readiness. No runtime JS or font dependency.
use crate::asset_hash::sha256;
use flate2::read::GzDecoder;
use sop_core::{driving::CourierColour, two_wheel::Kind};
use std::{io::Read, sync::Arc};
#[path = "cycles_descriptor.rs"]
mod descriptor;
#[path="cycles_wheels.rs"]mod wheels;
#[path="cycles_ridden_wheels.rs"]
mod ridden_wheels;
pub use ridden_wheels::RiddenWheels;
#[path = "cycles_parts.rs"]
mod parts;
pub use parts::{BagMesh, BagPose, CrankVertex, PreparedParts};
pub use sop_core::driving::cycle::bags::BagColour;
const ENCODED: &[u8] = include_bytes!("../../../../assets/cycles-v1.bin.gz");
const DECODED_BYTES: usize = 2_751_152;
const VERTICES: usize = 50_720;
const INDICES: usize = 180_480;
const HEADER: usize = 16 + 6 * 32;
const SOURCE_FILES: [&str; 6] = [
    "src/car.ts",
    "src/figures.ts",
    "src/twoWheelerStreet.ts",
    "src/vehicleFittings.ts",
    "src/cycleCranks.ts",
    "public/figures.glb",
];
/// Original source geometry units. Source street rendering additionally scales
/// by FIGURE_SIZE / 1.35; do not bake another life-size conversion into vertices.
pub const SOURCE_SCALE: f64 = 1.35;
/// Actual twoWheelerStreet producer coordinates, captured by the semantic exporter.
#[derive(Clone,Copy,Debug)]
pub struct WheelGeometry{pub front:f64,pub rear:f64,pub radius:f64}
pub fn wheel_geometry(kind:Kind)->WheelGeometry{let [front,rear,radius]=ridden_wheels::geometry(kind);WheelGeometry{front,rear,radius}}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Overhead,
    Fitted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub kind: Kind,
    pub courier: Option<BagColour>,
    pub detail: Detail,
}
const _:()=assert!(std::mem::size_of::<Key>()==3);
impl Key {
    pub fn picture_slot(self)->usize{self.slot()}
    fn slot(self) -> usize {
        let kind = match self.kind {
            Kind::Bike => 0,
            Kind::Moto => 1,
        };
        let colour = match self.courier {
            Some(BagColour::Parcel) => return 16+kind*2+usize::from(self.detail==Detail::Fitted),
            None => 0,
            Some(BagColour::Courier(CourierColour::Pink)) => 1,
            Some(BagColour::Courier(CourierColour::Green)) => 2,
            Some(BagColour::Courier(CourierColour::Blue)) => 3,
        };
        kind * 8 + colour * 2 + usize::from(self.detail == Detail::Fitted)
    }
    fn from_slot(slot: usize) -> Self {
        Self {
            kind: if slot < 8 { Kind::Bike } else { Kind::Moto },
            courier: match slot % 8 / 2 {
                0 => None,
                1 => Some(BagColour::Courier(CourierColour::Pink)),
                2 => Some(BagColour::Courier(CourierColour::Green)),
                _ => Some(BagColour::Courier(CourierColour::Blue)),
            },
            detail: if slot.is_multiple_of(2) {
                Detail::Overhead
            } else {
                Detail::Fitted
            },
        }
    }
}
/// Exact source Float32 attribute values; local +X forward,+Y up,+Z right.
/// Painted is the original source material/paint/lamp mask, not a tint boolean.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub painted: f32,
}
pub struct Mesh {
    key: Key,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}
impl Mesh {
    pub fn key(&self) -> Key {
        self.key
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
}
struct Assets {
    meshes: [Mesh; 16],
    parcel: [Mesh; 4],
    wheels:wheels::Wheels,
    bytes: usize,
}
/// Immutable, shared, independently owned source frame set; unrelated to CityId.
#[derive(Clone)]
pub struct PreparedCycles(Arc<Assets>);
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub encoded_bytes: usize,
    pub bytes: usize,
    pub vertices: usize,
    pub indices: usize,
    pub work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            encoded_bytes: 32 * 1024 * 1024,
            bytes: 64 * 1024 * 1024,
            vertices: 65_536,
            indices: 262_144,
            work: 100_000_000,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Cancelled,
    Limit(&'static str),
    Invalid(&'static str),
    Provenance,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cycle frame artifact: {self:?}")
    }
}
impl std::error::Error for Error {}
impl PreparedCycles {
    pub fn prepare() -> Result<Self, Error> {
        Self::prepare_with(Limits::default(), &mut || false)
    }
    /// All allocation/work admission precedes inflation. Cancellation publishes
    /// no partial owner. The encoded artifact remains read-only static storage.
    pub fn prepare_with(limits: Limits, cancel: &mut impl FnMut() -> bool) -> Result<Self, Error> {
        prepare(ENCODED, limits, cancel)
    }
    pub fn mesh(&self, key: Key) -> &Mesh {
        let slot=key.slot();if slot<16{&self.0.meshes[slot]}else{&self.0.parcel[slot-16]}
    }
    pub fn meshes(&self) -> &[Mesh; 16] {
        &self.0.meshes
    }
    /// Four Orange player attachments; legacy canonical slots remain unchanged.
    pub fn parcel_meshes(&self)->&[Mesh;4]{&self.0.parcel}
    pub fn bike_part_indices(&self,detail:Detail,part:usize)->&[u32]{self.0.wheels.indices(detail,part)}
    pub fn retained_bytes(&self) -> usize {
        self.0.bytes
    }
    pub fn source_hashes(&self) -> impl Iterator<Item = (&'static str, [u8; 32])> {
        SOURCE_FILES.into_iter().zip(descriptor::SOURCES)
    }
}
fn cancelled(c: &mut impl FnMut() -> bool) -> Result<(), Error> {
    if c() { Err(Error::Cancelled) } else { Ok(()) }
}
fn prepare(
    encoded: &[u8],
    limits: Limits,
    cancel: &mut impl FnMut() -> bool,
) -> Result<PreparedCycles, Error> {
    cancelled(cancel)?;
    if encoded.len() > limits.encoded_bytes
        || VERTICES > limits.vertices
        || INDICES > limits.indices
    {
        return Err(Error::Limit("encoded/geometry"));
    }
    // Vec<T> requested capacities, Arc owner, mesh staging and fixed decode
    // scratch; include simultaneous encoded+decoded+final arrays and owner.
    // Four actual Orange pages share the authenticated Pink geometry and wheel
    // partitions; only the real box colour rows differ. Include every cloned
    // Vec and temporary colour row before decoding/allocation.
    const PARCEL_VERTICES:usize=708+3944+892+7184;
    const PARCEL_INDICES:usize=3132+11832+4044+26184;
    let final_bytes = PARCEL_VERTICES*std::mem::size_of::<Vertex>()+PARCEL_INDICES*4+4*std::mem::size_of::<Mesh>()+VERTICES * std::mem::size_of::<Vertex>()
        + INDICES * 4
        + 16 * std::mem::size_of::<Mesh>()
        + std::mem::size_of::<Assets>()
        + 64
        + (3060+11760)*4;
    let peak = encoded
        .len()
        .checked_add(DECODED_BYTES + 1 + parts::PARCEL_COLOUR_ENCODED_BYTES)
        .and_then(|n| n.checked_add(final_bytes + 256 * 1024 + 48*3*4))
        .ok_or(Error::Limit("bytes"))?;
    if encoded.len()+parts::PARCEL_COLOUR_ENCODED_BYTES>limits.encoded_bytes||VERTICES+PARCEL_VERTICES>limits.vertices||INDICES+PARCEL_INDICES>limits.indices{return Err(Error::Limit("parcel geometry"));}
    let work = encoded
        .len()
        .checked_add(18_068*3+PARCEL_VERTICES*10+PARCEL_INDICES+DECODED_BYTES * 4 + VERTICES * 20 + INDICES * 2 + (660+3896)*40 + (3060+11760)*10 + 4572*4)
        .ok_or(Error::Limit("work"))?;
    if peak > limits.bytes || work > limits.work {
        return Err(Error::Limit("bytes/work"));
    }
    if sha256(encoded) != descriptor::ENCODED_SHA256 {
        return Err(Error::Provenance);
    }
    cancelled(cancel)?;
    let mut decoded = Vec::with_capacity(DECODED_BYTES + 1);
    GzDecoder::new(encoded)
        .take((DECODED_BYTES + 1) as u64)
        .read_to_end(&mut decoded)
        .map_err(|_| Error::Invalid("gzip"))?;
    if decoded.len() != DECODED_BYTES || sha256(&decoded) != descriptor::DECODED_SHA256 {
        return Err(Error::Provenance);
    }
    cancelled(cancel)?;
    if &decoded[..8] != b"SOPCYC01" || u32_at(&decoded, 8)? != 16 || u32_at(&decoded, 12)? != 6 {
        return Err(Error::Invalid("header"));
    }
    for (i, h) in descriptor::SOURCES.into_iter().enumerate() {
        if decoded[16 + i * 32..48 + i * 32] != h {
            return Err(Error::Provenance);
        }
    }
    if sha256(&decoded[..decoded.len() - 32]) != decoded[decoded.len() - 32..] {
        return Err(Error::Provenance);
    }
    let mut at = HEADER;
    let mut total_v = 0;
    let mut total_i = 0;
    let mut meshes = Vec::with_capacity(16);
    for slot in 0..16 {
        cancelled(cancel)?;
        let key = Key::from_slot(slot);
        let expected = [
            u8::from(slot >= 8),
            (slot % 8 / 2) as u8,
            (slot % 2) as u8,
            0,
        ];
        if decoded.get(at..at + 4) != Some(expected.as_slice()) {
            return Err(Error::Invalid("layout order"));
        }
        let vc = u32_at(&decoded, at + 4)? as usize;
        let ic = u32_at(&decoded, at + 8)? as usize;
        at += 12;
        if vc == 0 || vc > 8192 || ic == 0 || ic > 32768 || !ic.is_multiple_of(3) {
            return Err(Error::Invalid("mesh bounds"));
        }
        total_v += vc;
        total_i += ic;
        if total_v > VERTICES || total_i > INDICES {
            return Err(Error::Invalid("aggregate"));
        }
        let mut vertices = Vec::with_capacity(vc);
        let mut indices = Vec::with_capacity(ic);
        for i in 0..vc {
            if i % 1024 == 0 {
                cancelled(cancel)?;
            }
            let mut a = [0.; 10];
            for (j, v) in a.iter_mut().enumerate() {
                *v = f32::from_bits(u32_at(&decoded, at + j * 4)?);
            }
            if !a.into_iter().all(f32::is_finite) {
                return Err(Error::Invalid("nonfinite attributes"));
            }
            vertices.push(Vertex {
                position: a[0..3].try_into().unwrap(),
                normal: a[3..6].try_into().unwrap(),
                color: a[6..9].try_into().unwrap(),
                painted: a[9],
            });
            at += 40;
        }
        for i in 0..ic {
            if i % 4096 == 0 {
                cancelled(cancel)?;
            }
            let index = u32_at(&decoded, at)?;
            at += 4;
            if index as usize >= vc {
                return Err(Error::Invalid("index"));
            }
            indices.push(index);
        }
        meshes.push(Mesh {
            key,
            vertices,
            indices,
        });
    }
    if total_v != VERTICES || total_i != INDICES || at + 32 != decoded.len() {
        return Err(Error::Invalid("trailing/count"));
    }
    cancelled(cancel)?;
    let colours=parts::parcel_colours(cancel)?;
    let mut parcel=Vec::with_capacity(4);
    for (index,slot) in [2,3,10,11].into_iter().enumerate(){
        cancelled(cancel)?;
        let source=&meshes[slot];let mut vertices=source.vertices.clone();
        let start=vertices.len().checked_sub(48).ok_or(Error::Invalid("parcel donor"))?;
        for (vertex,colour) in vertices[start..].iter_mut().zip(colours){
            if vertex.painted!=0.{return Err(Error::Invalid("parcel donor material"));}
            vertex.color=colour;
        }
        parcel.push(Mesh{key:Key{kind:if index<2{Kind::Bike}else{Kind::Moto},courier:Some(BagColour::Parcel),detail:if index%2==0{Detail::Overhead}else{Detail::Fitted}},vertices,indices:source.indices.clone()});
    }
    let wheels=wheels::Wheels::prepare(&meshes,cancel)?;
    debug_assert_eq!(wheels.bytes(),(3060+11760)*4);
    Ok(PreparedCycles(Arc::new(Assets {
        wheels,
        parcel:parcel.try_into().map_err(|_|Error::Invalid("parcel count"))?,
        meshes: meshes
            .try_into()
            .map_err(|_| Error::Invalid("layout count"))?,
        bytes: final_bytes,
    })))
}
fn u32_at(b: &[u8], at: usize) -> Result<u32, Error> {
    Ok(u32::from_le_bytes(
        b.get(at..at + 4)
            .ok_or(Error::Invalid("truncated"))?
            .try_into()
            .unwrap(),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_actual_source_frame_attributes_indices_and_keys() {
        let p = PreparedCycles::prepare().unwrap();
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../assets/cycles-v1.json")).unwrap();
        assert_eq!(std::mem::size_of::<Vertex>(), 40);
        for (m, r) in p.meshes().iter().zip(f["records"].as_array().unwrap()) {
            assert_eq!(m.vertices().len(), r["vertices"].as_u64().unwrap() as usize);
            assert_eq!(m.indices().len(), r["indices"].as_u64().unwrap() as usize);
            let mut b = Vec::new();
            for v in m.vertices() {
                for a in [
                    v.position.as_slice(),
                    v.normal.as_slice(),
                    v.color.as_slice(),
                    &[v.painted],
                ] {
                    for n in a {
                        b.extend_from_slice(&n.to_le_bytes());
                    }
                }
            }
            for i in m.indices() {
                b.extend_from_slice(&i.to_le_bytes());
            }
            assert_eq!(
                sha256(&b).map(|x| format!("{x:02x}")).concat(),
                r["sha256"].as_str().unwrap()
            );
            assert!(std::ptr::eq(p.mesh(m.key()), m));
        }
        let q = p.clone();
        assert!(std::ptr::eq(p.meshes(), q.meshes()));
        drop(p);
        assert_eq!(q.meshes().len(), 16);
        let parts=PreparedParts::prepare().unwrap();let orange=parts.bag_picture(BagColour::Parcel,BagPose::Foot);
        let wheels=RiddenWheels::prepare(&q).unwrap();
        for (i,page) in q.parcel_meshes().iter().enumerate(){
            assert_eq!(page.key().picture_slot(),16+i);
            let donor=q.meshes().get([2,3,10,11][i]).unwrap();
            assert_eq!(page.indices(),donor.indices());assert_eq!(page.vertices().len(),donor.vertices().len());
            let start=page.vertices().len()-48;
            for (n,(v,old)) in page.vertices().iter().zip(donor.vertices()).enumerate(){
                assert_eq!((v.position,v.normal,v.painted),(old.position,old.normal,old.painted));
                assert_eq!(v.color,if n<start{old.color}else{orange.vertices()[n-start].color});
            }
            for part in 0..3{assert!(std::ptr::eq(wheels.indices(page.key(),part).unwrap(),wheels.indices(donor.key(),part).unwrap()));}
            assert_eq!((0..3).map(|p|wheels.indices(page.key(),p).unwrap().len()).sum::<usize>(),page.indices().len());
        }
        let payload=q.meshes().iter().chain(q.parcel_meshes()).map(|m|m.vertices().len()*40+m.indices().len()*4).sum::<usize>();
        assert!(q.retained_bytes()>=payload+std::mem::size_of::<Assets>());
        eprintln!("actual20page cycle payload={payload} retained={} same16canonical/4Parcel/unchangedpartitions",q.retained_bytes());
    }
    #[test]
    fn artifact_caps_cancellation_and_foreign_bytes_are_atomic() {
        for limits in [
            Limits {
                bytes: 1,
                ..Limits::default()
            },
            Limits {
                work: 1,
                ..Limits::default()
            },
            Limits {
                vertices: VERTICES - 1,
                ..Limits::default()
            },
            Limits {
                indices: INDICES - 1,
                ..Limits::default()
            },
            Limits {
                encoded_bytes: ENCODED.len() - 1,
                ..Limits::default()
            },
        ] {
            assert!(matches!(
                PreparedCycles::prepare_with(limits, &mut || false),
                Err(Error::Limit(_))
            ));
        }
        for stop in [0, 1, 2, 3, 8, 30, 80] {
            let mut n = 0;
            let result = PreparedCycles::prepare_with(Limits::default(), &mut || {
                n += 1;
                n > stop
            });
            assert!(matches!(result, Err(Error::Cancelled)));
        }
        let mut changed = ENCODED.to_vec();
        changed[20] ^= 1;
        assert!(matches!(
            prepare(&changed, Limits::default(), &mut || false),
            Err(Error::Provenance)
        ));
    }
}
