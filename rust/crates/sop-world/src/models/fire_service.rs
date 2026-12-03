//! Authenticated Source procedural tender and responder equipment. Immutable
//! CPU preparation alone grants no actor, vacancy, solver or device readiness.
pub use super::ambulance_service::{Vertex, VisualWheels};
use super::{ModelIdentity, headlights::Mount};
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const PREPARATION_PEAK_BYTES: usize = 128 * 1024 * 1024;
const CANONICAL: &str = "659686064a54425bab8fa4de70c89de1982fb81b54377fdf6118ed5ff0949541";
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GearVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
}
const _: () = assert!(size_of::<Vertex>() == 64 && size_of::<GearVertex>() == 36);
#[derive(Deserialize)]
pub struct Group {
    pub start: usize,
    pub count: usize,
    #[serde(rename = "materialIndex")]
    pub material: usize,
}
#[derive(Deserialize)]
pub struct Part {
    pub vertex_offset: usize,
    pub vertices: usize,
    pub vertex_stride: usize,
    pub index_offset: usize,
    pub indices: usize,
    pub groups: Vec<Group>,
    pub bounds: [[f64; 3]; 2],
    pub wheel_vertices: [usize; 4],
    pub driver_seat: Option<[f64; 4]>,
}
#[derive(Deserialize)]
pub struct Page {
    pub street: bool,
    #[serde(flatten)]
    pub part: Part,
}
#[derive(Deserialize)]
pub struct Gear {
    pub name: String,
    #[serde(flatten)]
    pub part: Part,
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
    spec: serde_json::Value,
    pub axles: sop_core::vehicle::Axles,
    pub doors: Vec<sop_core::interaction::Door>,
    pub vr_cab: [f64; 2],
    pub pages: [Page; 2],
    pub gear: [Gear; 2],
    pub visual_wheels: VisualWheels,
    pub texture: Texture,
    payload_sha256: String,
    source_hashes: std::collections::BTreeMap<String, String>,
}
pub struct PreparedFire {
    pub metadata: Metadata,
    cache: Arc<[u8]>,
    payload: usize,
    metadata_charge: usize,
    headlamp: Mount,
    identity: ModelIdentity,
}
#[derive(Clone, Copy)]
pub enum GearKind {
    Helmet,
    Nozzle,
}
impl PreparedFire {
    pub fn prepare() -> Result<Self> {
        let mut raw = Vec::new();
        raw.try_reserve_exact(MAX_CACHE_BYTES + 1)?;
        flate2::read::GzDecoder::new(
            include_bytes!("../../../../assets/fire-service-v1.bin.gz").as_slice(),
        )
        .take((MAX_CACHE_BYTES + 1) as u64)
        .read_to_end(&mut raw)?;
        ensure!(raw.len() <= MAX_CACHE_BYTES, "fire bank expansion bound");
        Self::decode(Arc::from(raw))
    }
    pub fn decode(cache: Arc<[u8]>) -> Result<Self> {
        ensure!(
            (64..=MAX_CACHE_BYTES).contains(&cache.len()) && &cache[..8] == b"SOPFIR01",
            "actual fire bank header"
        );
        let word = |a| u32::from_le_bytes(cache[a..a + 4].try_into().unwrap()) as usize;
        let metadata_len = word(12);
        let payload = 64 + metadata_len;
        ensure!(
            word(8) == 1
                && word(20) == 2
                && metadata_len <= 64 * 1024
                && payload.checked_add(word(16)) == Some(cache.len()),
            "complete fire bank bounds"
        );
        ensure!(
            hex(sha256(&cache)) == CANONICAL && sha256(&cache[64..]) == cache[32..64],
            "canonical Source fire bank"
        );
        let metadata: Metadata = serde_json::from_slice(&cache[64..payload])?;
        ensure!(
            metadata.format == "sop-fire-service-v1"
                && hex(sha256(&cache[payload..])) == metadata.payload_sha256,
            "actual fire payload identity"
        );
        let profile = sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Fire, None)
            .context("actual canonical fire profile")?;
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
            ("reverse", profile.spec.reverse),
            ("weather", profile.spec.weather),
        ] {
            ensure!(
                metadata.spec[key].as_f64() == Some(value),
                "actual fire profile {key}"
            );
        }
        ensure!(
            metadata.spec["drive"] == "rwd"
                && metadata.spec["color"] == "#c4161c"
                && metadata.spec["heavy"] == true
                && metadata.spec["weight"] == 0
                && metadata.spec["traffic"] == 0
                && metadata.axles == profile.axles
                && metadata.doors == profile.geometry.doors
                && metadata.vr_cab == [0.95, 2.4],
            "actual fire body/doors/cabin"
        );
        ensure!(
            metadata.source_hashes.len() == 9
                && metadata.source_hashes.values().all(|h| h.len() == 64),
            "actual Source fire producers"
        );
        let optics = &metadata.spec["headlights"];
        let value = |k| {
            optics[k]
                .as_f64()
                .with_context(|| format!("actual fire optic {k}"))
        };
        let headlamp = Mount {
            forward: value("forward")?,
            across: value("across")?,
            height: value("height")?,
            glow: value("glow")?,
            street_reach: None,
        };
        headlamp.validate()?;
        ensure!(
            headlamp.forward == 4.32
                && headlamp.across == 0.75
                && headlamp.height == 0.71
                && headlamp.glow == 0.38,
            "canonical Source fire optics"
        );
        let bytes = &cache[payload..];
        let mut offset = 0;
        for (i, p) in metadata.pages.iter().enumerate() {
            ensure!(
                p.street == (i == 1)
                    && p.part.vertices == [9216, 56829][i]
                    && p.part.indices == [9216, 82638][i],
                "complete fire page"
            );
            validate_part(&p.part, bytes, &mut offset, true)?;
            ensure!(
                p.part.wheel_vertices == [[288; 4], [1131; 4]][i],
                "actual complete fire wheel parts"
            );
        }
        for (i, g) in metadata.gear.iter().enumerate() {
            ensure!(
                g.name == ["helmet", "nozzle"][i]
                    && g.part.vertices == [3696, 1776][i]
                    && g.part.indices == g.part.vertices,
                "actual complete responder gear"
            );
            validate_part(&g.part, bytes, &mut offset, false)?;
        }
        let texture = &metadata.texture;
        ensure!(
            texture.path == "fire-appliance.webp"
                && texture.offset == offset
                && texture.bytes <= 2 * 1024 * 1024
                && offset.checked_add(texture.bytes) == Some(bytes.len())
                && hex(sha256(&bytes[offset..])) == texture.sha256,
            "actual fire-appliance livery"
        );
        let result = Self {
            metadata,
            cache,
            payload,
            metadata_charge: metadata_len * 32,
            headlamp,
            identity: ModelIdentity(Arc::new(())),
        };
        ensure!(
            result.retained_bytes() <= MAX_CACHE_BYTES,
            "fire immutable cache reservation"
        );
        Ok(result)
    }
    fn part_vertices(&self, part: &Part) -> &[u8] {
        &self.cache[self.payload + part.vertex_offset..self.payload + part.index_offset]
    }
    fn part_indices(&self, part: &Part) -> &[u8] {
        &self.cache
            [self.payload + part.index_offset..self.payload + part.index_offset + part.indices * 4]
    }
    pub fn vertices(&self, street: bool) -> &[u8] {
        self.part_vertices(&self.metadata.pages[usize::from(street)].part)
    }
    pub fn indices(&self, street: bool) -> &[u8] {
        self.part_indices(&self.metadata.pages[usize::from(street)].part)
    }
    pub fn gear_vertices(&self, kind: GearKind) -> &[u8] {
        self.part_vertices(&self.metadata.gear[kind as usize].part)
    }
    pub fn gear_indices(&self, kind: GearKind) -> &[u8] {
        self.part_indices(&self.metadata.gear[kind as usize].part)
    }
    pub fn livery(&self) -> &[u8] {
        let t = &self.metadata.texture;
        &self.cache[self.payload + t.offset..self.payload + t.offset + t.bytes]
    }
    pub fn headlamp(&self) -> Mount {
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
fn validate_part(p: &Part, bytes: &[u8], offset: &mut usize, body: bool) -> Result<()> {
    let stride = if body {
        size_of::<Vertex>()
    } else {
        size_of::<GearVertex>()
    };
    ensure!(
        p.vertex_offset == *offset
            && p.vertex_stride == stride
            && p.vertices > 0
            && p.driver_seat.is_none(),
        "actual Source part identity"
    );
    let vertex_end = p
        .vertices
        .checked_mul(stride)
        .and_then(|n| offset.checked_add(n))
        .context("fire vertex range overflow")?;
    let index_end = p
        .indices
        .checked_mul(4)
        .and_then(|n| vertex_end.checked_add(n))
        .context("fire index range overflow")?;
    ensure!(
        p.index_offset == vertex_end && index_end <= bytes.len() && p.indices.is_multiple_of(3),
        "fire exact part byte ranges"
    );
    let mut wheels = [0usize; 4];
    for record in bytes[*offset..vertex_end].chunks_exact(stride) {
        let float = |i| f32::from_le_bytes(record[i * 4..i * 4 + 4].try_into().unwrap());
        ensure!(
            (0..stride / 4).all(|i| float(i).is_finite()),
            "finite fire Source vertex"
        );
        ensure!(
            (0..3)
                .all(|a| f64::from(float(a)) >= p.bounds[0][a]
                    && f64::from(float(a)) <= p.bounds[1][a]),
            "actual fire part bounds"
        );
        if body {
            let w = float(15);
            ensure!(
                w == -1. || w.fract() == 0. && (0. ..=3.).contains(&w),
                "actual fire wheel tag"
            );
            if w >= 0. {
                wheels[w as usize] += 1;
            }
        }
    }
    ensure!(wheels == p.wheel_vertices, "actual fire wheel count");
    for index in bytes[vertex_end..index_end].as_chunks::<4>().0 {
        ensure!(
            (u32::from_le_bytes(*index) as usize) < p.vertices,
            "fire Source index"
        );
    }
    let mut covered = 0usize;
    for group in &p.groups {
        ensure!(
            group.start == covered && group.count % 3 == 0 && group.material <= usize::from(body),
            "fire complete material groups"
        );
        covered = covered
            .checked_add(group.count)
            .context("fire group overflow")?;
    }
    ensure!(covered == p.indices, "complete fire material coverage");
    *offset = index_end;
    Ok(())
}
fn hex(h: [u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}
