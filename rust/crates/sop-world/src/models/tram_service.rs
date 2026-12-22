//! Validated actual GLB + Source tramFittings bank, with the T3 the native game models itself.
//! No actor, camera or floor.
mod t3;
use super::ModelIdentity;
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{mem::size_of, sync::Arc};
pub const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_TEXTURES: usize = 184;
pub const PREPARATION_PEAK_BYTES: usize = 192 * 1024 * 1024;
pub const VERTICES: usize = 484365;
const PAYLOAD: &str = "e7a4ae0125edaf5b9bd31d8aad5675b3d819fe6f31db09d0c6c7dccc16784e95";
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
    pub fleet_series:Option<[u64;2]>,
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
#[derive(Clone, Deserialize)]
pub struct Labels {
    pub reference: String,
    pub from: String,
    pub to: String,
    pub colour: Option<String>,
    pub modern: [usize; 2],
    pub classic: [usize; 2],
    pub roof: usize,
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
    #[serde(default)]
    pub labels: Vec<Labels>,
    #[serde(default)]
    pub fleet: Option<usize>,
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
        let payload_len = u32_at(cache, 24);
        ensure!(
            u32_at(cache, 8) == 1
                && metadata_len <= 256 * 1024
                && u32_at(cache, 16) == VERTICES
                && u32_at(cache, 20) == 60
                && (VERTICES * 60..=MAX_CACHE_BYTES).contains(&payload_len)
                && cache.len() == 64 + metadata_len + payload_len,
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
            #[serde(default, borrow)]
            labels: Option<&'a serde_json::value::RawValue>,
            #[serde(default, borrow)]
            fleet: Option<&'a serde_json::value::RawValue>,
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
        let canonical_hash = hex(sha256(exact.as_bytes()));
        let mut metadata: Metadata = serde_json::from_slice(&cache[64..64 + metadata_len])?;
        let payload = &cache[64 + metadata_len..];
        let actual_payload = hex(sha256(payload));
        let legacy = metadata.format == "sop-tram-service-v1"
            && actual_payload == PAYLOAD
            && canonical_hash == "4d5c90130c0ffa7f0aa8bf1d81aeb66fa04d84817cd40514d3d7c7977cb3b327";
        let all = metadata.format == "sop-tram-service-v2"
            && [
                (
                    "74ac41ce06c6fd09ac30ac0aa9739ceb33a4cd9cbc675c5a2dd5947030a0ba69",
                    "ef7e6f13f80d9c17cb90da970102c624b854369257649949b05480fd17b3fd43",
                    "278bf1b6d80d2d0e9b7a8c8497cfc8c0148f9d37909505f74bfecf5363bac742",
                ),
            ]
            .iter()
            .any(|(p, c, l)| {
                actual_payload == *p
                    && canonical_hash == *c
                    && canonical
                        .labels
                        .zip(canonical.fleet)
                        .is_some_and(|(labels, fleet)| {
                            hex(sha256(
                                format!(r#"{{"labels":{},"fleet":{}}}"#, labels.get(), fleet.get())
                                    .as_bytes(),
                            )) == *l
                        })
            });
        ensure!(
            (legacy || all)
                && metadata.payload_sha256 == actual_payload
                && metadata.tram_sha256 == TRAM
                && metadata.drivers_sha256 == DRIVERS,
            "canonical actual Source tram geometry/labels"
        );
        ensure!(
            metadata.draws.len() == 80
                && metadata.kinds.len() == 5
                && metadata.driver_draws == [77, 78]
                && metadata.roof_draw == 79
                && metadata.textures.len() <= MAX_TEXTURES,
            "tram complete kinds/driver/draws"
        );
        if legacy {
            ensure!(metadata.textures.len() == 6, "legacy complete tram labels");
            let line = &metadata.label_source["line"];
            metadata.labels = vec![Labels {
                reference: line["ref"].as_str().context("legacy actual ref")?.into(),
                from: metadata.textures[0]
                    .role
                    .strip_prefix("modern|")
                    .context("legacy actual from")?
                    .into(),
                to: metadata.textures[1]
                    .role
                    .strip_prefix("modern|")
                    .context("legacy actual to")?
                    .into(),
                colour: line["colour"].as_str().map(str::to_owned),
                modern: [0, 1],
                classic: [2, 3],
                roof: 5,
            }];
            metadata.fleet = Some(4);
        }
        ensure!(
            !metadata.labels.is_empty()
                && metadata.labels.len() <= 64
                && metadata.fleet.is_some_and(|i| i < metadata.textures.len()),
            "tram actual label table"
        );
        for l in &metadata.labels {
            ensure!(
                l.modern
                    .into_iter()
                    .chain(l.classic)
                    .chain([l.roof])
                    .all(|i| i < metadata.textures.len()),
                "tram actual label ranges"
            );
        }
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
                ensure!(matches!((s.numbers,s.fleet_series),(None,None)) ||
                    (s.numbers.is_some() && s.fleet_series.is_some_and(|[first,last]| first>=1000 && first<=last && last<=9999)),
                    "tram body fleet number range");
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
                    ensure!(d < 77, "tram canonical section draw ownership");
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
        let mut images = Vec::with_capacity(metadata.textures.len());
        let mut offset = VERTICES * 60;
        for t in &metadata.textures {
            let (width, height) = if t.role == "fleet" {
                (400, 64)
            } else if t.role == "roof" || t.role.starts_with("roof|") {
                (128, 64)
            } else if t.role.starts_with("modern|") || t.role.starts_with("classic|") {
                (448, 72)
            } else {
                anyhow::bail!("unknown tram Source label role")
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
        let vertices = t3::install(vertices, &mut metadata)?;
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
        serde_json::json!({"profile":"actual_source_tram_fittings_five_kinds","format":self.metadata.format,"routes":self.metadata.labels.len(),"label_layers":self.images.len(),"vertices":self.vertices.len(),"draws":self.metadata.draws.len(),"texture_bytes":self.images.iter().map(|i|i.rgba.len()).sum::<usize>(),"retained_cpu_bytes":self.retained_bytes(),"preparation_peak_bytes":PREPARATION_PEAK_BYTES,"render_ready":false})
    }
}
