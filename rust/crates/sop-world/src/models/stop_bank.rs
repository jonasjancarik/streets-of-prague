//! Complete Source stop descriptors and immutable compressed range receipts.
//! The native host reads only admitted images; no filesystem or GPU owner here.
use super::{
    ModelIdentity,
    stop_signs::{Expected, PreparedStopSigns, Texture, TextureRole},
};
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};
mod descriptor {
    include!("stop_bank_descriptor.rs");
}
pub const LABEL_SLOTS: usize = 32;
// The mixed platform bank covers the zoomed-out city, including tram hubs.
// Only the small name strips scale. The full route plate pool stays bounded.
// One complete standard wgpu array. The mixed pose block (64 + 48*n)
// also stays within a 16 KiB uniform binding on storage-less devices.
pub const CITY_LABEL_SLOTS: usize = 256;
pub fn label_slots(modes: usize) -> usize {
    if modes == 2 { CITY_LABEL_SLOTS } else { LABEL_SLOTS }
}
pub const PRINT_SLOTS: usize = 16;
pub const MANIFEST_LIMIT: usize = 8 * 1024 * 1024;
pub const FILE_LIMIT: u64 = 256 * 1024 * 1024;
pub const IMAGE_LIMIT: usize = 256 * 1024;
pub const DECODE_CREDIT: usize = 2 * 1024 * 1024;
pub const PREPARE_CREDIT: usize = 64 * 1024 * 1024;
pub const GPU_LIMIT: u64 = 64 * 1024 * 1024;
pub const GPU_UPLOAD_CREDIT: u64 = 2 * 1024 * 1024;
#[derive(Deserialize)]
pub struct Image {
    pub role: TextureRole,
    pub width: u32,
    pub height: u32,
    pub offset: u64,
    pub bytes: usize,
    pub decoded_bytes: usize,
    sha256: String,
    compressed_sha256: String,
}
#[derive(Deserialize)]
pub struct Sign {
    pub key: u32,
    pub descriptor_sha256: String,
    pub print: usize,
    pub label: usize,
}
#[derive(Deserialize)]
struct Source {
    path: String,
    sha256: String,
}
pub fn tram_catalog(bus: [u8;32]) -> [u8;32] {
    if bus == crate::asset_hash::digest(b"7f464d4e4e5759b05939b164c61cbe36de03661f4d64032a21629e5924e6392d") {
        crate::asset_hash::digest(b"a7c1c569654baad9d119376e04a91651e0a08d99347a21369aba08b9d0ce5dbd")
    } else if bus == crate::asset_hash::digest(b"4761cd59d48445aa7ad56e2d6401994809c7eb5f2f9ca1cfe0978732ad8b2886") {
        crate::asset_hash::digest(b"f218a54cf65a007f43b06e34848130d14bc0b9fd40747d8afa0fe926285d2864")
    } else { TRAM_CATALOG }
}
pub const TRAM_SIGNS: usize = 620;
pub const TRAM_CATALOG: [u8;32] = [122,3,205,72,42,15,32,244,55,61,178,4,203,41,113,76,176,146,215,74,77,31,29,52,250,181,72,180,232,114,39,244];
#[derive(Deserialize)]
struct Tram {
    first: usize,
    catalog_sha256: String,
    icon: usize,
    distant: usize,
}
#[derive(Deserialize)]
struct Metadata {
    version: u32,
    map: String,
    catalog_sha256: String,
    geometry_sha256: String,
    generator_sha256: String,
    sources: Vec<Source>,
    three: String,
    images_file: String,
    images_bytes: u64,
    images: Vec<Image>,
    signs: Vec<Sign>,
    icon: usize,
    distant: usize,
    tram: Option<Tram>,
}
pub struct Bank {
    identity: ModelIdentity,
    pub map: String,
    pub catalog: [u8; 32],
    pub images: Vec<Image>,
    pub signs: Vec<Sign>,
    pub images_bytes: u64,
    pub icon: usize,
    pub distant: usize,
    pub tram_shared: Option<[usize;2]>,
    metadata_bytes: usize,
}
pub struct Decoded {
    pub id: usize,
    pub texture: Texture,
    owner: ModelIdentity,
}
fn hex(b: [u8; 32]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn valid_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
pub fn gpu_texture_bytes() -> u64 {
    texture_bytes(1)
}
pub(super) fn texture_bytes(modes: usize) -> u64 {
    let bytes = |w: u32, h: u32| -> u64 {
        (0..(w.max(h).ilog2() + 1))
            .map(|l| u64::from((w >> l).max(1) * (h >> l).max(1)) * 4)
            .sum()
    };
    bytes(320, 1024) * (PRINT_SLOTS + modes) as u64
        + bytes(256, 48) * label_slots(modes) as u64
        + bytes(64, 64) * modes as u64
}
impl Bank {
    pub fn decode(bytes: &[u8], expected: Expected<'_>) -> Result<Arc<Self>> {
        ensure!(
            bytes.len() <= MANIFEST_LIMIT && bytes.len() * 16 + 4 * 1024 * 1024 <= PREPARE_CREDIT,
            "stop bank metadata preparation bound"
        );
        let m: Metadata = serde_json::from_slice(bytes)?;
        ensure!(
            m.version == 2
                && m.map == "praha_now"
                && m.three == "187"
                && m.images_file == "stop-images-v2.bin"
                && m.images_bytes <= FILE_LIMIT
                && m.images_bytes > 0,
            "stop bank version/map/range file"
        );
        let current = m.generator_sha256 == "16d06cbd4b7d1a10641e0985d865826ec467e1989ca4caa8e7f0a4556a480b00" || m.generator_sha256 == "9bcca9d1f49982930acf70636f50646a9cf864700c73c0a9efc63e51b5a5b0b0";
        let count = match m.catalog_sha256.as_str() {
            crate::bus_service::SOURCE_SHA if current || m.generator_sha256 == hex(descriptor::GENERATOR_HASH) => 3102,
            crate::bus_service::DEC19_SHA | crate::bus_service::DEC23_SHA if m.generator_sha256 == "0cfbb986265f5cd82e3d47d92e93916c312efc771f1ed9a97c827f125dba1c44" => 3127,
            crate::bus_service::PID_SHA if current => 3099,
            _ => anyhow::bail!("unrecognized stop bank feed/exporter pair"),
        };
        ensure!(
            m.catalog_sha256 == hex(expected.catalog_sha256)
                && m.geometry_sha256 == hex(PreparedStopSigns::geometry_hash()),
            "stop bank source feed/geometry/exporter"
        );
        let names = ["src/stopSign.ts", "src/wear.ts", "src/webgpu/wear.ts"];
        let mut hashes = PreparedStopSigns::source_hashes();
        // The December 23 bank holds the same pictures, stamped for its own lines
        // by scripts/rust-restamp-stop-bank.mjs.
        let rebuilt = m.catalog_sha256 == crate::bus_service::DEC23_SHA;
        let december = rebuilt || m.catalog_sha256 == crate::bus_service::DEC19_SHA;
        if december {
            hashes[1] = crate::asset_hash::digest(b"97750cd8dc2ea7afd25940066af2089af3b373dc5e7d4f28b7ff4e5a1bf03b6d");
        }
        ensure!(
            m.sources.len() == 3
                && m.sources
                    .iter()
                    .enumerate()
                    .all(|(i, s)| s.path == names[i] && s.sha256 == hex(hashes[i])),
            "stop bank actual Source code"
        );
        // The extra suffix comes from the real TS TramStops constructor
        // (including directional route lists), never a synthetic bus route.
        if let Some(t) = &m.tram {
            let manifest = if rebuilt {
                "718cbbdef5eeedcdb36e818d5890d8fc125c5a750a8bf79a0afb9487c44208f5"
            } else if december {
                "662561d2a1ac1e42aeb9c65ca81161108e9c03c78eb287808d75f506ac0917dc"
            } else {
                "951a8143fc29bd86eeae1f22366843b1cbc7e5f3766ec0578be433334c578888"
            };
            ensure!(hex(sha256(bytes)) == manifest
                && t.first == count && t.catalog_sha256 == hex(tram_catalog(expected.catalog_sha256))
                && m.images.get(t.icon).is_some_and(|i|i.role == TextureRole::BusIcon)
                && m.images.get(t.distant).is_some_and(|i|i.role == TextureRole::BusDistant),
                "complete Source tram sign manifest and shared images");
        }
        ensure!(
            count == expected.stops.stops.len()
                && m.signs.len() == count + if m.tram.is_some() {TRAM_SIGNS} else {0}
                && m.images.len() <= 6220
                && m.images.len() >= 4,
            "stop bank complete actual sign/image count"
        );
        let mut offset = 0;
        for i in &m.images {
            let dims = match i.role {
                TextureRole::BusIcon => (64, 64),
                TextureRole::Label => (256, 48),
                _ => (320, 1024),
            };
            ensure!(
                (i.width, i.height) == dims
                    && i.offset == offset
                    && i.bytes > 0
                    && i.bytes <= IMAGE_LIMIT
                    && i.decoded_bytes == dims.0 as usize * dims.1 as usize * 4
                    && valid_hash(&i.sha256)
                    && valid_hash(&i.compressed_sha256),
                "stop bank bounded image range"
            );
            offset = offset
                .checked_add(i.bytes as u64)
                .context("stop bank range overflow")?;
            ensure!(
                offset <= m.images_bytes,
                "stop bank image beyond actual file"
            );
        }
        ensure!(offset == m.images_bytes, "stop bank exact file coverage");
        for (key, s) in m.signs.iter().enumerate() {
            ensure!(s.key as usize == key, "stop bank exact ordered Source keys");
            if key >= count {
                ensure!(valid_hash(&s.descriptor_sha256)
                    && m.images.get(s.print).is_some_and(|i|i.role == TextureRole::Print)
                    && m.images.get(s.label).is_some_and(|i|i.role == TextureRole::Label),
                    "tram stop ordered descriptor and image association");
                continue;
            }
            let d = expected
                .routes
                .sign_descriptor(&expected.stops.stops[key])?;
            ensure!(
                d.routes.len() <= 32
                    && d.name.len() <= 192
                    && d.routes.iter().all(|r| r.reference.len() <= 16
                        && r.destination.len() <= 192
                        && r.preceding
                            .iter()
                            .chain(&r.following)
                            .all(|s| s.len() <= 192)),
                "actual all-map stop route/text bounds"
            );
            ensure!(
                s.descriptor_sha256 == hex(sha256(&serde_json::to_vec(&d)?))
                    && m.images
                        .get(s.print)
                        .is_some_and(|i| i.role == TextureRole::Print)
                    && m.images
                        .get(s.label)
                        .is_some_and(|i| i.role == TextureRole::Label),
                "stop bank actual complete descriptor/image association"
            );
        }
        ensure!(
            m.images
                .get(m.icon)
                .is_some_and(|i| i.role == TextureRole::BusIcon)
                && m.images
                    .get(m.distant)
                    .is_some_and(|i| i.role == TextureRole::BusDistant),
            "stop bank shared images"
        );
        Ok(Arc::new(Self {
            identity: ModelIdentity(Arc::new(())),
            map: m.map,
            catalog: expected.catalog_sha256,
            images: m.images,
            signs: m.signs,
            images_bytes: m.images_bytes,
            icon: m.icon,
            distant: m.distant,
            tram_shared: m.tram.map(|t| [t.distant,t.icon]),
            metadata_bytes: bytes.len(),
        }))
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
    pub fn owns_decoded(&self, d: &Decoded) -> bool {
        self.owns(&d.owner)
            && self.images.get(d.id).is_some_and(|i| {
                i.role == d.texture.role
                    && i.width == d.texture.width
                    && i.height == d.texture.height
            })
    }
    pub fn decode_image(
        &self,
        id: usize,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
    ) -> Result<Decoded> {
        let i = self.images.get(id).context("actual stop bank image")?;
        ensure!(
            !cancel() && bytes.len() == i.bytes && hex(sha256(bytes)) == i.compressed_sha256,
            "stop compressed image/cancellation"
        );
        let mut d = flate2::read::GzDecoder::new(bytes);
        let mut rgba = vec![0; i.decoded_bytes];
        d.read_exact(&mut rgba)?;
        let mut tail = [0u8; 1];
        ensure!(
            d.read(&mut tail)? == 0 && !cancel() && hex(sha256(&rgba)) == i.sha256,
            "actual complete stop image/cancellation"
        );
        if i.role != TextureRole::BusIcon {
            ensure!(
                rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
                "source opaque stop image"
            );
        }
        Ok(Decoded {
            id,
            texture: Texture {
                role: i.role,
                width: i.width,
                height: i.height,
                rgba,
            },
            owner: self.identity(),
        })
    }
    pub fn bus_count(&self) -> usize {
        self.signs.len() - if self.tram_shared.is_some() { TRAM_SIGNS } else { 0 }
    }
    pub fn template(&self, distant: Decoded, icon: Decoded) -> Result<PreparedStopSigns> {
        self.template_with_trams(distant,icon,None)
    }
    pub fn template_with_trams(&self, distant: Decoded, icon: Decoded, tram: Option<[Decoded;2]>) -> Result<PreparedStopSigns> {
        ensure!(tram.as_ref().map(|pair|[pair[0].id,pair[1].id]) == self.tram_shared
            && tram.iter().flatten().all(|d|self.owns_decoded(d)), "tram shared decoded owner");
        ensure!(
            self.owns_decoded(&distant)
                && self.owns_decoded(&icon)
                && distant.id == self.distant
                && icon.id == self.icon,
            "stop shared decoded owner"
        );
        PreparedStopSigns::residency_template(
            self.identity(),
            self.map.clone(),
            self.catalog,
            [distant.texture,icon.texture].into_iter().chain(tram.into_iter().flatten().map(|d| d.texture)).collect(),
        )
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.map.capacity()
            + self.images.capacity() * size_of::<Image>()
            + self.signs.capacity() * size_of::<Sign>()
            + self.metadata_bytes * 4
    }
}
