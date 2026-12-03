//! Complete procedural Source ambulance asset. CPU preparation does not prove
//! actor, graphics-device, physics, crew or Source-save readiness.
use super::ModelIdentity;
use crate::asset_hash::sha256;
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};

pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const PREPARATION_PEAK_BYTES: usize = 128 * 1024 * 1024;
const CANONICAL: &str = "c365e87c68ca77c6499ed65cd54c295edcf3a20bc7defe8f767b182b113eb794";

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub hinge: [f32; 3],
    pub painted: f32,
    pub uv: [f32; 2],
    /// -1 is chassis/glass; 0..3 are actual Source-emitted wheel parts.
    pub wheel: f32,
}
const _: () = assert!(size_of::<Vertex>() == 64);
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
    pub groups: Vec<Group>,
    pub bounds: [[f64; 3]; 2],
    pub wheel_vertices: [usize; 4],
    pub driver_seat: Option<[f64; 4]>,
}
#[derive(Deserialize)]
pub struct Wheels {
    pub centres: [[f64; 3]; 4],
    pub radius: f64,
}
#[derive(Deserialize)]
pub struct VisualWheels {
    pub overhead: Wheels,
    pub street: Wheels,
}
#[derive(Deserialize)]
pub struct Texture {
    pub path: String,
    pub offset: usize,
    pub bytes: usize,
    pub sha256: String,
}
#[derive(Deserialize)]
pub struct Metadata {
    format: String,
    vertex_stride: usize,
    spec: serde_json::Value,
    pub axles: sop_core::vehicle::Axles,
    pub doors: Vec<sop_core::interaction::Door>,
    pub vr_cab: [f64; 2],
    pub visual_wheels: VisualWheels,
    pub pages: [Page; 2],
    pub texture: Texture,
    payload_sha256: String,
    source_hashes: std::collections::BTreeMap<String, String>,
}
pub struct PreparedAmbulance {
    pub metadata: Metadata,
    headlamp: super::headlights::Mount,
    cache: Arc<[u8]>,
    payload: usize,
    metadata_charge: usize,
    identity: ModelIdentity,
}
impl PreparedAmbulance {
    pub fn prepare() -> Result<Self> {
        let mut raw = Vec::new();
        raw.try_reserve_exact(MAX_CACHE_BYTES + 1)?;
        flate2::read::GzDecoder::new(
            include_bytes!("../../../../assets/ambulance-service-v1.bin.gz").as_slice(),
        )
        .take((MAX_CACHE_BYTES + 1) as u64)
        .read_to_end(&mut raw)?;
        ensure!(
            raw.len() <= MAX_CACHE_BYTES,
            "ambulance encoded expansion bound"
        );
        Self::decode(Arc::from(raw))
    }

    pub fn decode(cache: Arc<[u8]>) -> Result<Self> {
        ensure!(
            (64..=MAX_CACHE_BYTES).contains(&cache.len()) && &cache[..8] == b"SOPAMB01",
            "ambulance bank header/byte bounds"
        );
        let word = |at| u32::from_le_bytes(cache[at..at + 4].try_into().unwrap()) as usize;
        let metadata_len = word(12);
        let payload = 64 + metadata_len;
        ensure!(
            word(8) == 1
                && word(20) == 2
                && metadata_len <= 64 * 1024
                && payload.checked_add(word(16)) == Some(cache.len()),
            "ambulance bank complete format"
        );
        ensure!(
            hex(sha256(&cache)) == CANONICAL && sha256(&cache[64..]) == cache[32..64],
            "canonical complete Source ambulance bank"
        );
        let metadata: Metadata = serde_json::from_slice(&cache[64..payload])?;
        ensure!(
            metadata.format == "sop-ambulance-service-v1"
                && metadata.vertex_stride == size_of::<Vertex>()
                && hex(sha256(&cache[payload..])) == metadata.payload_sha256,
            "ambulance payload identity"
        );
        let profile =
            sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Ambulance, None)
                .ok_or_else(|| {
                    anyhow::anyhow!("authentic ambulance physical profile unavailable")
                })?;
        for (key, value) in [
            ("L", profile.geometry.length),
            ("W", profile.geometry.width),
            ("H", profile.spec.height),
            ("mass", profile.spec.mass),
            ("accel", profile.spec.accel),
            ("vmax", profile.spec.vmax),
            ("grip", profile.spec.grip),
            ("brake", profile.spec.brake),
            ("radius", profile.spec.radius),
            ("response", profile.spec.response),
            ("drag", profile.spec.drag),
            ("weather", profile.spec.weather),
        ] {
            ensure!(
                metadata.spec[key].as_f64() == Some(value),
                "actual ambulance profile {key}"
            );
        }
        ensure!(
            metadata.spec["drive"] == "rwd"
                && metadata.spec["color"] == "#e6dc24"
                && metadata.spec["weight"] == 0
                && metadata.spec["traffic"] == 0
                && metadata.axles == profile.axles
                && metadata.doors == profile.geometry.doors
                && metadata.vr_cab == [1.85, 1.95],
            "actual ambulance body/door/cabin profile"
        );
        ensure!(
            metadata.source_hashes.len() == 5
                && metadata.source_hashes.values().all(|h| h.len() == 64),
            "actual ambulance Source owners"
        );
        let headlights = &metadata.spec["headlights"];
        let actual = |key| {
            headlights[key]
                .as_f64()
                .ok_or_else(|| anyhow::anyhow!("actual ambulance headlight {key}"))
        };
        let headlamp = super::headlights::Mount {
            forward: actual("forward")?,
            across: actual("across")?,
            height: actual("height")?,
            glow: actual("glow")?,
            street_reach: None,
        };
        headlamp.validate()?;
        ensure!(
            headlamp.forward == 2.96
                && headlamp.across == 0.74
                && headlamp.height == 1.085
                && headlamp.glow == 0.42,
            "canonical Source ambulance optics"
        );
        let mut offset = 0;
        for (i, page) in metadata.pages.iter().enumerate() {
            ensure!(
                page.street == (i == 1)
                    && page.vertex_offset == offset
                    && page.vertices == [9855, 143583][i]
                    && page.driver_seat.is_none(),
                "complete Source ambulance page/absence of invented driver"
            );
            let bytes = page
                .vertices
                .checked_mul(size_of::<Vertex>())
                .ok_or_else(|| anyhow::anyhow!("ambulance vertices overflow"))?;
            ensure!(
                offset
                    .checked_add(bytes)
                    .is_some_and(|end| end <= cache.len() - payload),
                "ambulance vertex range"
            );
            let mut wheels = [0usize; 4];
            for record in cache[payload + offset..payload + offset + bytes]
                .as_chunks::<{ size_of::<Vertex>() }>()
                .0
            {
                let v: Vertex = bytemuck::pod_read_unaligned(record);
                ensure!(
                    bytemuck::cast_slice::<Vertex, f32>(std::slice::from_ref(&v))
                        .iter()
                        .all(|v| v.is_finite()),
                    "ambulance finite Source vertex"
                );
                ensure!(
                    v.wheel == -1. || v.wheel.fract() == 0. && (0. ..=3.).contains(&v.wheel),
                    "ambulance actual wheel tag"
                );
                if v.wheel >= 0. {
                    wheels[v.wheel as usize] += 1;
                }
                ensure!(
                    (0..3).all(|axis| f64::from(v.position[axis]) >= page.bounds[0][axis]
                        && f64::from(v.position[axis]) <= page.bounds[1][axis]),
                    "ambulance authored bounds"
                );
            }
            ensure!(
                wheels == page.wheel_vertices && wheels == [[780; 4], [5922; 4]][i],
                "complete actual wheel parts"
            );
            ensure!(
                if i == 0 {
                    page.groups.is_empty()
                } else {
                    page.groups.len() == 2
                        && page.groups[0].start == 0
                        && page.groups[0].count == 140703
                        && page.groups[0].material == 0
                        && page.groups[1].start == 140703
                        && page.groups[1].count == 2880
                        && page.groups[1].material == 1
                },
                "actual ambulance opaque/glass groups"
            );
            offset += bytes;
        }
        let texture = &metadata.texture;
        ensure!(
            texture.path == "ambulance-livery.webp"
                && texture.offset == offset
                && texture.bytes <= 2 * 1024 * 1024
                && offset.checked_add(texture.bytes) == Some(cache.len() - payload)
                && hex(sha256(&cache[payload + offset..])) == texture.sha256,
            "actual complete ambulance livery"
        );
        let result = Self {
            metadata,
            headlamp,
            cache,
            payload,
            metadata_charge: metadata_len * 32,
            identity: ModelIdentity(Arc::new(())),
        };
        ensure!(
            result.retained_bytes() <= MAX_CACHE_BYTES,
            "ambulance immutable CPU reservation"
        );
        Ok(result)
    }
    pub fn vertices(&self, street: bool) -> &[u8] {
        let p = &self.metadata.pages[usize::from(street)];
        &self.cache[self.payload + p.vertex_offset
            ..self.payload + p.vertex_offset + p.vertices * size_of::<Vertex>()]
    }
    pub fn livery(&self) -> &[u8] {
        let t = &self.metadata.texture;
        &self.cache[self.payload + t.offset..self.payload + t.offset + t.bytes]
    }
    pub fn headlamp(&self) -> super::headlights::Mount {
        self.headlamp
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.cache.len() + self.metadata_charge
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        Arc::ptr_eq(&self.identity.0, &id.0)
    }
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
