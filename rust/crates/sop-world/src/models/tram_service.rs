//! Validated actual GLB + Source tramFittings bank. No actor, camera or floor.
use super::ModelIdentity;
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{mem::size_of, sync::Arc};
pub const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;
pub const PREPARATION_PEAK_BYTES: usize = 128 * 1024 * 1024;
pub const VERTICES: usize = 526773;
const PAYLOAD: &str = "9bcead3b4ff9d9c72b4d22990d1dc7ef8deee6eed41e7be2dc7803da400b300a";
const TRAM: &str = "46048350f51527255febb7a2dd8d2a49d79e29226b156cb998be93f2567acbef";
const DRIVERS: &str = "0b238f643c782bd9bc177718e4cdbd1ca3bd46185b086c277b697654045d1fdb";
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub opening: [f32; 3],
    pub glow: f32,
    pub uv: [f32; 2],
}
const _: () = assert!(size_of::<Vertex>() == 60);
#[derive(Deserialize)]
pub struct Draw {
    pub label: String,
    pub first: u32,
    pub count: u32,
    pub bounds: [[f64; 3]; 2],
}
#[derive(Deserialize)]
pub struct Section {
    pub front: f64,
    pub length: f64,
    pub pivot: f64,
    pub layout: serde_json::Value,
    pub compact: usize,
    pub body: usize,
    pub glass: usize,
    pub displays: Vec<usize>,
    pub numbers: Option<usize>,
    pub driver: Option<[f64; 3]>,
    pub headlamp: Option<[f64; 3]>,
}
#[derive(Deserialize)]
pub struct Kind {
    pub name: String,
    pub length: f64,
    pub sign: [f64; 2],
    pub sections: Vec<Section>,
}
#[derive(Deserialize)]
pub struct Texture {
    pub role: String,
    pub width: u32,
    pub height: u32,
    pub offset: usize,
    pub bytes: usize,
    pub sha256: String,
    pub source: serde_json::Value,
}
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
#[derive(Deserialize)]
pub struct Metadata {
    pub format: String,
    pub source_stage: String,
    pub three_revision: String,
    pub tram_sha256: String,
    pub drivers_sha256: String,
    pub source_hashes: std::collections::BTreeMap<String, String>,
    pub generator_sha256: String,
    pub payload_sha256: String,
    pub kinds: Vec<Kind>,
    pub draws: Vec<Draw>,
    pub driver_draws: [usize; 2],
    pub roof_draw: usize,
    pub textures: Vec<Texture>,
    pub label_source: serde_json::Value,
    pub materials: serde_json::Value,
}
pub struct PreparedTrams {
    pub vertices: Vec<Vertex>,
    pub images: Vec<Image>,
    pub metadata: Metadata,
    owner: ModelIdentity,
    metadata_bytes: usize,
}
fn hex(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn u32_at(b: &[u8], o: usize) -> usize {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize
}
impl PreparedTrams {
    /// Host must hold PREPARATION_PEAK_BYTES against its EXISTING scene CPU
    /// budget while cache/raw inputs and decoded output coexist. Count this
    /// result's retained_bytes once on publication and drop the temporary loan.
    pub fn decode(cache: &[u8], tram: &[u8], drivers: &[u8]) -> Result<Self> {
        ensure!(
            cache.len() >= 64 && cache.len() <= MAX_CACHE_BYTES && &cache[..8] == b"SOPTRAM1",
            "tram bank header/byte limit"
        );
        let metadata_len = u32_at(cache, 12);
        ensure!(
            u32_at(cache, 8) == 1
                && metadata_len <= 256 * 1024
                && u32_at(cache, 16) == VERTICES
                && u32_at(cache, 20) == 60
                && u32_at(cache, 24) == VERTICES * 60 + 651264
                && cache.len() == 64 + metadata_len + VERTICES * 60 + 651264,
            "complete five-kind tram bank dimensions"
        );
        ensure!(
            tram.len() <= 4 * 1024 * 1024
                && drivers.len() <= 1024 * 1024
                && hex(sha256(tram)) == TRAM
                && hex(sha256(drivers)) == DRIVERS,
            "tram actual raw assets differ"
        );
        ensure!(
            sha256(&cache[64..]) == cache[32..64],
            "tram whole bank fingerprint"
        );
        #[derive(Deserialize)]
        struct Canonical<'a> {
            #[serde(borrow)]
            kinds: &'a serde_json::value::RawValue,
            #[serde(borrow)]
            draws: &'a serde_json::value::RawValue,
            #[serde(borrow)]
            driver_draws: &'a serde_json::value::RawValue,
            #[serde(borrow)]
            materials: &'a serde_json::value::RawValue,
            #[serde(borrow)]
            roof_draw: &'a serde_json::value::RawValue,
            #[serde(borrow)]
            textures: &'a serde_json::value::RawValue,
        }
        let canonical: Canonical = serde_json::from_slice(&cache[64..64 + metadata_len])?;
        let exact = [
            canonical.kinds.get(),
            canonical.draws.get(),
            canonical.driver_draws.get(),
            canonical.materials.get(),
            canonical.roof_draw.get(),
            canonical.textures.get(),
        ]
        .join("\n");
        ensure!(
            hex(sha256(exact.as_bytes()))
                == "5a3e950543b7e40c7296280099159c4d479c068660ed4b0f4fc581d122d29064",
            "tram actual Source layout/material/geometry ranges"
        );
        let metadata: Metadata = serde_json::from_slice(&cache[64..64 + metadata_len])?;
        let payload = &cache[64 + metadata_len..];
        ensure!(
            metadata.format == "sop-tram-service-v1"
                && metadata.payload_sha256 == PAYLOAD
                && hex(sha256(payload)) == PAYLOAD
                && metadata.tram_sha256 == TRAM
                && metadata.drivers_sha256 == DRIVERS,
            "canonical actual Source tram geometry"
        );
        ensure!(
            metadata.draws.len() == 79
                && metadata.kinds.len() == 5
                && metadata.driver_draws == [76, 77]
                && metadata.roof_draw == 78
                && metadata.textures.len() == 6,
            "tram complete kinds/driver/draws"
        );
        let mut end = 0usize;
        for d in &metadata.draws {
            ensure!(
                d.label.len() <= 256
                    && d.first as usize == end
                    && d.count > 0
                    && d.count % 3 == 0
                    && d.bounds
                        .iter()
                        .flatten()
                        .all(|v| v.is_finite() && v.abs() < 1e4),
                "tram retained draw"
            );
            end += d.count as usize;
            ensure!(end <= VERTICES, "tram vertex range");
        }
        ensure!(end == VERTICES, "tram omitted geometry");
        for (i, (name, n)) in [("15T", 3), ("T3", 2), ("14T", 5), ("KT8", 3), ("52T", 5)]
            .into_iter()
            .enumerate()
        {
            let k = &metadata.kinds[i];
            ensure!(
                k.name == name
                    && k.sections.len() == n
                    && k.length.is_finite()
                    && k.length > 0.
                    && k.length < 100.
                    && k.sign.into_iter().all(f64::is_finite),
                "tram actual section layout"
            );
            for s in &k.sections {
                ensure!(
                    [s.front, s.length, s.pivot].into_iter().all(f64::is_finite)
                        && s.length > 0.
                        && s.pivot > 0.
                        && s.driver
                            .iter()
                            .chain(s.headlamp.iter())
                            .flatten()
                            .all(|v| v.is_finite()),
                    "tram actual section dimensions"
                );
                for d in [s.compact, s.body, s.glass]
                    .into_iter()
                    .chain(s.displays.iter().copied())
                    .chain(s.numbers)
                {
                    ensure!(d < 76, "tram canonical section draw ownership");
                }
            }
        }
        let mut vertices = Vec::new();
        vertices
            .try_reserve_exact(VERTICES)
            .context("tram decoded vertices")?;
        for row in payload[..VERTICES * 60].as_chunks::<60>().0 {
            let a: [f32; 15] = std::array::from_fn(|i| {
                f32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap())
            });
            ensure!(
                a.into_iter().all(f32::is_finite),
                "tram finite original vertex"
            );
            vertices.push(Vertex {
                position: a[..3].try_into().unwrap(),
                normal: a[3..6].try_into().unwrap(),
                colour: a[6..9].try_into().unwrap(),
                opening: a[9..12].try_into().unwrap(),
                glow: a[12],
                uv: a[13..15].try_into().unwrap(),
            });
        }
        let mut images = Vec::with_capacity(6);
        let mut offset = VERTICES * 60;
        for (i, t) in metadata.textures.iter().enumerate() {
            let (width, height) = if i < 4 {
                (448, 72)
            } else if i == 4 {
                (400, 64)
            } else {
                (128, 64)
            };
            ensure!(
                t.width == width
                    && t.height == height
                    && t.offset == offset
                    && t.bytes == width as usize * height as usize * 4,
                "tram actual Source texture dimensions/order"
            );
            let end = offset
                .checked_add(t.bytes)
                .context("tram texture range overflow")?;
            let rgba = payload.get(offset..end).context("tram texture truncated")?;
            ensure!(
                hex(sha256(rgba)) == t.sha256,
                "tram actual Source Canvas pixels"
            );
            images.push(Image {
                width,
                height,
                rgba: rgba.to_vec(),
            });
            offset = end;
        }
        ensure!(offset == payload.len(), "tram omitted texture payload");
        Ok(Self {
            vertices,
            images,
            metadata,
            owner: ModelIdentity(Arc::new(())),
            metadata_bytes: metadata_len * 32 + 65536,
        })
    }
    pub fn identity(&self) -> ModelIdentity {
        self.owner.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.owner.same_asset(id)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * 60
            + self.images.capacity() * size_of::<Image>()
            + self.images.iter().map(|i| i.rgba.capacity()).sum::<usize>()
            + self.metadata_bytes
    }
    pub fn readiness(&self) -> serde_json::Value {
        serde_json::json!({"profile":"actual_source_tram_fittings_five_kinds","vertices":self.vertices.len(),"draws":self.metadata.draws.len(),"texture_bytes":self.images.iter().map(|i|i.rgba.len()).sum::<usize>(),"retained_cpu_bytes":self.retained_bytes(),"preparation_peak_bytes":PREPARATION_PEAK_BYTES,"render_ready":false})
    }
}
