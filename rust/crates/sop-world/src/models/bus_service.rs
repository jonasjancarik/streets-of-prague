//! Complete Source procedural bus/minibus geometry and immutable compressed
//! caption catalogue. Only admitted owners' three captions are decoded.
use super::ModelIdentity;
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const PREPARATION_PEAK_BYTES: usize = 128 * 1024 * 1024;
pub const CAPTION_PEAK_BYTES: usize = 1024 * 1024;
pub const RESIDENT_SETS: usize = 64;
pub const PORTABLE_BYTES:&[u8]=include_bytes!("../../../../assets/bus-service-v1.bin.gz");
const PID_BANK: &str = "b65beee6423893ce7ccc18864376317a82eb5e3733fb98475a61cc2b8ef13abf";
const CANONICAL: &str = "84b7ef0730b6d057e590f09a733bb0276fd336f11499762e2a6ad8101c0fac41";
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub hinge: [f32; 3],
    pub painted: f32,
}
const _: () = assert!(size_of::<Vertex>() == 52);
#[derive(Deserialize)]
pub struct Group {
    pub start: usize,
    pub count: usize,
    #[serde(rename = "materialIndex")]
    pub material: usize,
}
#[derive(Deserialize)]
pub struct Page {
    pub street: bool,
    pub vertex_offset: usize,
    pub vertices: usize,
    pub index_offset: usize,
    pub indices: usize,
    pub groups: Vec<Group>,
    pub bounds: [[f64; 3]; 2],
    pub driver_seat: Option<[f64; 4]>,
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Headlamps {
    pub forward: f64,
    pub across: f64,
    pub height: f64,
    pub glow: f64,
    #[serde(default, rename = "streetReach")]
    pub street_reach: Option<f64>,
}
#[derive(Deserialize)]
pub struct BodySpec {
    #[serde(rename = "L")]
    pub length: f64,
    #[serde(rename = "W")]
    pub width: f64,
    #[serde(rename = "H")]
    pub height: f64,
    pub headlights: Headlamps,
}
#[derive(Deserialize)]
pub struct Body {
    #[serde(rename = "type")]
    pub kind: String,
    pub spec: BodySpec,
    pub pages: [Page; 2],
    pub boards: [[f64; 16]; 2],
    pub roof: [f64; 16],
    pub rear:[f64;16],
    pub street_boards:[[f64;16];2],
    pub street_roof:[f64;16],
}
#[derive(Deserialize)]
pub struct Driver {
    pub vertex_offset: usize,
    pub vertices: usize,
    pub index_offset: usize,
    pub indices: usize,
    pub height: f64,
    pub source: String,
    pub colour_scale: f64,
}
#[derive(Deserialize)]
pub struct Caption {
    pub role: String,
    #[serde(rename = "ref")]
    pub reference: String,
    pub to: String,
    pub width: u32,
    pub height: u32,
    pub offset: usize,
    pub bytes: usize,
    pub decoded_bytes: usize,
    pub sha256: String,
    pub compressed_sha256: String,
}
#[derive(Deserialize)]
pub struct Route {
    pub reference: String,
    pub to: String,
    pub front: usize,
    pub side: usize,
    pub roof: usize,
    pub rear:usize,
}
#[derive(Deserialize)]
pub struct Captions {
    pub records: Vec<Caption>,
    pub routes: Vec<Route>,
    pub lines_sha256: String,
    pub raw_bytes: usize,
}
#[derive(Deserialize)]
pub struct Metadata {
    pub format: String,
    pub model_bytes: usize,
    pub driver: Driver,
    pub drivers_sha256: String,
    pub captions: Captions,
    pub payload_sha256: String,
    pub bodies: [Body; 2],
}
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
pub struct PreparedBuses {
    pub metadata: Metadata,
    pub pages: [Mesh; 4],
    pub driver: Mesh,
    cache: Arc<[u8]>,
    payload: usize,
    metadata_charge: usize,
    owner: ModelIdentity,
}
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
pub struct CaptionSet {
    pub route: usize,
    pub images: [Image; 4],
    owner: ModelIdentity,
}
fn hex(b: [u8; 32]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn u32_at(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
impl PreparedBuses {
    /// Full original bank, including both real models and every compressed
    /// caption. Call only under the same PREPARATION_PEAK_BYTES cold loan.
    pub fn from_portable(drivers:&[u8])->Result<Self>{
        ensure!(PORTABLE_BYTES.len()<=MAX_CACHE_BYTES,"bus portable encoded bound");
        const SIZE:usize=14_216_182;
        let mut raw=Vec::new();raw.try_reserve_exact(SIZE+1)?;
        flate2::read::GzDecoder::new(PORTABLE_BYTES).take((SIZE+1)as u64).read_to_end(&mut raw)?;
        ensure!(raw.len()==SIZE&&hex(sha256(&raw))==CANONICAL,"complete bus portable bank authentication");
        Self::decode(Arc::from(raw),drivers)
    }
    /// The existing scene cache must hold PREPARATION_PEAK_BYTES through decode;
    /// compact it to retained_bytes only after this immutable owner is published.
    pub fn decode(cache: Arc<[u8]>, drivers: &[u8]) -> Result<Self> {
        ensure!(
            (64..=MAX_CACHE_BYTES).contains(&cache.len()) && &cache[..8] == b"SOPBUS01",
            "bus bank header/byte bounds"
        );
        let ml = u32_at(&cache, 12);
        let pl = u32_at(&cache, 16);
        ensure!(
            u32_at(&cache, 8) == 1
                && u32_at(&cache, 20) == 2
                && ml <= 2 * 1024 * 1024
                && 64 + ml + pl == cache.len(),
            "bus bank actual format/bounds"
        );
        let (feed, records, routes, raw_bytes) = match hex(sha256(&cache)).as_str() {
            CANONICAL => (crate::bus_service::SOURCE_SHA, 1844, 602, 214_085_632),
            "93f6852c9413e2e707d4100f8edf1d68424ac7bb07c76e41d954869229ca3c76" => (crate::bus_service::DEC19_SHA, 1834, 698, 212_946_944),
            "52bcc2ff45a4b2692d58f91697a5de7c3e6bacf83d683c04dcb8b5b0d4d1d795" => (crate::bus_service::DEC23_SHA, 1834, 698, 212_946_944),
            PID_BANK => (crate::bus_service::PID_SHA, 1836, 699, 213_209_088),
            _ => anyhow::bail!("unrecognized bus/caption bank"),
        };
        ensure!(
            sha256(&cache[64..]) == cache[32..64],
            "canonical actual Source bus/caption bank"
        );
        let metadata: Metadata = serde_json::from_slice(&cache[64..64 + ml])?;
        let payload = 64 + ml;
        ensure!(
            metadata.format == "sop-bus-service-v1"
                && hex(sha256(&cache[payload..])) == metadata.payload_sha256,
            "actual bus payload fingerprint"
        );
        ensure!(
            drivers.len() <= 1024 * 1024
                && hex(sha256(drivers)) == metadata.drivers_sha256
                && metadata.driver.source == "seated_driver_0"
                && metadata.driver.colour_scale == 0.78,
            "actual Source commercial driver donor"
        );
        ensure!(
            metadata.captions.records.len() == records
                && metadata.captions.routes.len() == routes
                && metadata.captions.lines_sha256 == feed
                && metadata.captions.raw_bytes == raw_bytes,
            "complete actual Source caption catalogue"
        );
        let bytes = &cache[payload..];
        let mesh = |vo, vc, io, ic| decode_mesh(bytes, metadata.model_bytes, vo, vc, io, ic);
        let mut pages = Vec::with_capacity(4);
        for (body, kind) in metadata.bodies.iter().zip(["bus", "minibus"]) {
            ensure!(
                body.kind == kind
                    && body
                        .boards
                        .iter()
                        .flatten()
                        .chain(&body.roof).chain(&body.rear).chain(body.street_boards.iter().flatten()).chain(&body.street_roof)
                        .all(|v| v.is_finite()),
                "actual bus kind/board placement"
            );
            for (p, street) in body.pages.iter().zip([false, true]) {
                ensure!(
                    p.street == street
                        && p.groups.len() <= 2
                        && p.groups
                            .iter()
                            .all(|g| g.material <= 1 && g.start + g.count <= p.indices)
                        && p.bounds.iter().flatten().all(|v| v.is_finite())
                        && p.driver_seat.is_some() == street,
                    "actual Source fitted/compact bus geometry"
                );
                pages.push(mesh(
                    p.vertex_offset,
                    p.vertices,
                    p.index_offset,
                    p.indices,
                )?);
            }
        }
        let d = &metadata.driver;
        ensure!(
            d.height.is_finite() && d.height > 0.,
            "actual driver height"
        );
        let driver = mesh(d.vertex_offset, d.vertices, d.index_offset, d.indices)?;
        for r in &metadata.captions.records {
            ensure!(
                (r.width,r.height)==match r.role.as_str(){"front"|"side"=>(512,64),"roof"=>(256,128),"rear"=>(176,64),_=>anyhow::bail!("unknown bus board")}
                    && r.decoded_bytes == (r.width*r.height*4) as usize
                    && r.offset >= metadata.model_bytes
                    && r.offset.checked_add(r.bytes).is_some_and(|end| end <= pl)
                    && r.bytes <= 256 * 1024,
                "bounded complete Source compressed caption"
            );
        }
        for r in &metadata.captions.routes {
            for (i, role) in [(r.front, "front"), (r.side, "side"), (r.roof, "roof"),(r.rear,"rear")] {
                let c = metadata
                    .captions
                    .records
                    .get(i)
                    .context("actual route caption index")?;
                ensure!(
                    c.role == role
                        && c.reference == r.reference
                        && (if matches!(role,"roof"|"rear"){c.to.is_empty()}else{c.to==r.to}),
                    "actual route/ref/destination caption association"
                );
            }
        }
        // Parsed metadata plus its complete bounded strings/vectors coexist with the
        // retained raw compressed bank; the 32x metadata envelope is not hidden.
        Ok(Self {
            metadata,
            pages: pages
                .try_into()
                .map_err(|_| anyhow::anyhow!("four bus geometry pages"))?,
            driver,
            cache,
            payload,
            metadata_charge: ml * 32,
            owner: ModelIdentity(Arc::new(())),
        })
    }
    pub fn identity(&self) -> ModelIdentity {
        self.owner.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.owner.same_asset(id)
    }
    pub fn owns_set(&self, set: &CaptionSet) -> bool {
        self.owns(&set.owner)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.cache.len()
            + self.metadata_charge
            + self
                .pages
                .iter()
                .chain(std::iter::once(&self.driver))
                .map(|m| m.vertices.capacity() * 52 + m.indices.capacity() * 4)
                .sum::<usize>()
            + 2 * size_of::<usize>()
    }
    /// Run only in the bounded worker with CAPTION_PEAK_BYTES already reserved.
    /// Input Arc stays pinned through success, cancellation and decompressor exit.
    pub fn decode_caption_set(
        &self,
        route: usize,
        cancel: &impl Fn() -> bool,
    ) -> Result<CaptionSet> {
        let r = self
            .metadata
            .captions
            .routes
            .get(route)
            .context("actual bus caption route")?;
        let mut images = Vec::with_capacity(4);
        for i in [r.front, r.side, r.roof,r.rear] {
            ensure!(!cancel(), "bus caption decode canceled");
            let c = &self.metadata.captions.records[i];
            let bytes = &self.cache[self.payload + c.offset..self.payload + c.offset + c.bytes];
            ensure!(
                hex(sha256(bytes)) == c.compressed_sha256,
                "actual compressed caption identity"
            );
            let mut d = flate2::read::GzDecoder::new(bytes);
            let mut pixels = vec![0; c.decoded_bytes];
            d.read_exact(&mut pixels)?;
            let mut end = [0u8; 1];
            ensure!(
                d.read(&mut end)? == 0 && hex(sha256(&pixels)) == c.sha256 && !cancel(),
                "actual complete caption pixels/cancel"
            );
            images.push(Image {
                width: c.width,
                height: c.height,
                pixels,
            });
        }
        Ok(CaptionSet {
            route,
            images: images
                .try_into()
                .map_err(|_| anyhow::anyhow!("four actual caption pictures"))?,
            owner: self.identity(),
        })
    }
}
fn decode_mesh(
    b: &[u8],
    model_bytes: usize,
    vo: usize,
    vc: usize,
    io: usize,
    ic: usize,
) -> Result<Mesh> {
    ensure!(
        vc > 0
            && vc <= 400000
            && ic > 0
            && ic <= 1000000
            && ic.is_multiple_of(3)
            && vo.checked_add(vc * 52).is_some_and(|v| v <= model_bytes)
            && io.checked_add(ic * 4).is_some_and(|v| v <= model_bytes)
            && model_bytes <= b.len(),
        "actual bus geometry spans/bounds"
    );
    let mut vertices = Vec::with_capacity(vc);
    for p in b[vo..vo + vc * 52].as_chunks::<52>().0 {
        let mut v = [0f32; 13];
        for (n, x) in v.iter_mut().enumerate() {
            *x = f32::from_le_bytes(p[n * 4..n * 4 + 4].try_into().unwrap());
        }
        ensure!(
            v.iter().all(|x| x.is_finite())
                && v[..3].iter().all(|x| x.abs() < 32.)
                && v[12] >= 0.
                && v[12] <= 8.
                && v[12].fract() == 0.,
            "finite actual Source bus attributes"
        );
        vertices.push(Vertex {
            position: v[..3].try_into().unwrap(),
            normal: v[3..6].try_into().unwrap(),
            colour: v[6..9].try_into().unwrap(),
            hinge: v[9..12].try_into().unwrap(),
            painted: v[12],
        });
    }
    let mut indices = Vec::with_capacity(ic);
    for p in b[io..io + ic * 4].as_chunks::<4>().0 {
        let i = u32::from_le_bytes(*p);
        ensure!((i as usize) < vc, "actual bus geometry index");
        indices.push(i);
    }
    Ok(Mesh { vertices, indices })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires generated actual Source cache; set SOP_BUS_MODEL_CACHE"]
    fn actual_complete_bus_bank_keeps_all_content_compressed_and_decodes_only_real_sets() {
        let path = std::env::var_os("SOP_BUS_MODEL_CACHE")
            .expect("set SOP_BUS_MODEL_CACHE to generated complete Source bank");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let bytes = std::fs::read(path).unwrap();
        let drivers = std::fs::read(root.join("car-drivers.glb")).unwrap();
        let p = PreparedBuses::decode(Arc::from(bytes.clone()), &drivers).unwrap();
        assert_eq!(p.metadata.captions.records.len(), 1844);
        assert_eq!(p.metadata.captions.routes.len(), 602);
        assert!(p.retained_bytes() < 96 * 1024 * 1024);
        let set = p.decode_caption_set(152, &|| false).unwrap();
        assert!(p.owns_set(&set));
        assert_eq!(
            set.images.iter().map(|i| i.pixels.len()).sum::<usize>(),
            438272
        );
        assert_eq!(p.metadata.captions.routes[152].reference, "176");
        assert!(p.decode_caption_set(152, &|| true).is_err());
        let other = PreparedBuses::decode(Arc::from(bytes.clone()), &drivers).unwrap();
        assert!(!other.owns_set(&set));
        let mut bad = bytes;
        let at = bad.len() - 1;
        bad[at] ^= 1;
        assert!(PreparedBuses::decode(Arc::from(bad), &drivers).is_err());
    }
}
