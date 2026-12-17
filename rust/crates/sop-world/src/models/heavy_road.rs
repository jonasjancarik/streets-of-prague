//! Authenticated Source Truck/Artic/Garbage pages and the genuine seated donor.
//! Immutable bytes and metadata only; no actor, movement, vacancy or device owner.
use super::ModelIdentity;
pub use super::bus_service::Vertex;
use crate::asset_hash::sha256;
use anyhow::{Result, ensure};
use serde::Deserialize;
use sop_core::vehicle::{Axles, FourWheelClass};
use std::{collections::BTreeMap, io::Read, mem::size_of, sync::Arc};
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const PREPARATION_CPU_BYTES: usize = 64 * 1024 * 1024;
const CANONICAL: &str = "99613949ddadf3fa0bbecb0107d09e26cd77b317b6d2a72c4594d83e2609436c";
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
#[derive(Deserialize)]
pub struct Body {
    #[serde(rename = "type")]
    pub class: FourWheelClass,
    pub spec: serde_json::Value,
    pub raw: serde_json::Value,
    pub axles: Axles,
    pub doors: Vec<sop_core::interaction::Door>,
    pub vr_cab: [f64; 2],
    pub paints: Vec<String>,
    pub pages: [Page; 2],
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
pub struct Metadata {
    format: String,
    vertex_stride: usize,
    pub bodies: [Body; 3],
    pub driver: Driver,
    pub drivers_sha256: String,
    payload_sha256: String,
    pub source_hashes: BTreeMap<String, String>,
}
pub struct PreparedHeavyRoad {
    pub metadata: Metadata,
    cache: Arc<[u8]>,
    payload: usize,
    metadata_charge: usize,
    identity: ModelIdentity,
}
impl PreparedHeavyRoad {
    pub fn prepare() -> Result<Self> {
        let mut raw = Vec::new();
        raw.try_reserve_exact(MAX_CACHE_BYTES + 1)?;
        flate2::read::GzDecoder::new(
            include_bytes!("../../../../assets/heavy-road-v1.bin.gz").as_slice(),
        )
        .take((MAX_CACHE_BYTES + 1) as u64)
        .read_to_end(&mut raw)?;
        ensure!(raw.len() <= MAX_CACHE_BYTES, "heavy road expansion bound");
        Self::decode(Arc::from(raw))
    }
    pub fn decode(cache: Arc<[u8]>) -> Result<Self> {
        ensure!(
            (64..=MAX_CACHE_BYTES).contains(&cache.len()) && &cache[..8] == b"SOPHVY01",
            "heavy road header"
        );
        let word = |at| u32::from_le_bytes(cache[at..at + 4].try_into().unwrap()) as usize;
        let n = word(12);
        let payload = 64 + n;
        ensure!(
            word(8) == 1
                && word(20) == 3
                && n <= 256 * 1024
                && payload.checked_add(word(16)) == Some(cache.len()),
            "complete heavy road format"
        );
        ensure!(
            hex(sha256(&cache)) == CANONICAL && sha256(&cache[64..]) == cache[32..64],
            "canonical heavy road bank"
        );
        let metadata: Metadata = serde_json::from_slice(&cache[64..payload])?;
        ensure!(
            metadata.format == "sop-heavy-road-v1"
                && metadata.vertex_stride == 52
                && hex(sha256(&cache[payload..])) == metadata.payload_sha256,
            "actual heavy road payload"
        );
        ensure!(
            metadata.source_hashes.len() == 11
                && metadata
                    .source_hashes
                    .values()
                    .all(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
            "heavy road Source provenance"
        );
        let mut offset = 0;
        for (body, class) in metadata.bodies.iter().zip([
            FourWheelClass::Truck,
            FourWheelClass::Artic,
            FourWheelClass::Garbage,
        ]) {
            let p = sop_core::vehicle::profile(class, None)
                .ok_or_else(|| anyhow::anyhow!("heavy canonical profile"))?;
            ensure!(
                body.class == class
                    && body.axles == p.axles
                    && body.doors == p.geometry.doors
                    && body.spec["drive"] == "rwd",
                "heavy Source chassis/cabin ownership"
            );
            for (key, value) in [
                ("L", p.geometry.length),
                ("W", p.geometry.width),
                ("H", p.spec.height),
                ("mass", p.spec.mass),
                ("accel", p.spec.accel),
                ("vmax", p.spec.vmax),
                ("grip", p.spec.grip),
                ("brake", p.spec.brake),
                ("radius", p.spec.radius),
                ("response", p.spec.response),
                ("drag", p.spec.drag),
                ("reverse", p.spec.reverse),
                ("weather", p.spec.weather),
                ("tough", p.toughness),
            ] {
                ensure!(
                    body.spec[key].as_f64() == Some(value),
                    "actual heavy profile {key}"
                );
            }
            let cab = match class {
                FourWheelClass::Truck => [0.95, 2.3],
                FourWheelClass::Artic => [1., 2.45],
                FourWheelClass::Garbage => [1., 2.35],
                _ => unreachable!(),
            };
            ensure!(
                body.vr_cab == cab && body.paints.len() <= 7 && !body.paints.is_empty(),
                "actual heavy eye/paint"
            );
            for (page, street) in body.pages.iter().zip([false, true]) {
                ensure!(
                    page.street == street && page.vertex_offset == offset,
                    "heavy complete page order"
                );
                offset = validate_mesh(
                    &cache[payload..],
                    page.vertex_offset,
                    page.vertices,
                    page.index_offset,
                    page.indices,
                )?;
                ensure!(
                    page.bounds
                        .iter()
                        .flatten()
                        .all(|v| v.is_finite() && v.abs() < 32.),
                    "heavy model bounds"
                );
                if street {
                    ensure!(
                        page.groups.len() == 2
                            && page
                                .driver_seat
                                .is_some_and(|s| s.iter().all(|v| v.is_finite())
                                    && s[3] > s[1]
                                    && s[1] > 0.),
                        "real heavy cabin/driver"
                    );
                } else {
                    ensure!(
                        page.groups.is_empty() && page.driver_seat.is_none(),
                        "overhead heavy page"
                    );
                }
                let mut end = 0;
                for g in &page.groups {
                    ensure!(
                        g.material < 2
                            && g.start == end
                            && g.count > 0
                            && g.count.is_multiple_of(3)
                            && g.start + g.count <= page.indices,
                        "heavy opaque/glass partition"
                    );
                    end += g.count;
                }
                ensure!(!street || end == page.indices, "complete heavy groups");
            }
        }
        let d = &metadata.driver;
        ensure!(
            d.vertex_offset == offset
                && d.source == "seated_driver_0"
                && d.colour_scale == 0.78
                && d.height > 0.5
                && d.height < 1.5
                && metadata.drivers_sha256.len() == 64,
            "actual heavy donor"
        );
        offset = validate_mesh(
            &cache[payload..],
            d.vertex_offset,
            d.vertices,
            d.index_offset,
            d.indices,
        )?;
        ensure!(
            payload + offset == cache.len(),
            "no trailing heavy geometry"
        );
        let result = Self {
            metadata,
            cache,
            payload,
            metadata_charge: n * 32,
            identity: ModelIdentity(Arc::new(())),
        };
        ensure!(
            result.retained_bytes() <= MAX_CACHE_BYTES,
            "heavy retained CPU bound"
        );
        Ok(result)
    }
    pub fn body(&self, class: FourWheelClass) -> Option<&Body> {
        self.metadata.bodies.iter().find(|b| b.class == class)
    }
    pub fn vertices(&self, page: &Page) -> &[u8] {
        &self.cache[self.payload + page.vertex_offset
            ..self.payload + page.vertex_offset + page.vertices * 52]
    }
    pub fn indices(&self, page: &Page) -> &[u8] {
        &self.cache
            [self.payload + page.index_offset..self.payload + page.index_offset + page.indices * 4]
    }
    pub fn driver_vertices(&self) -> &[u8] {
        let d = &self.metadata.driver;
        &self.cache
            [self.payload + d.vertex_offset..self.payload + d.vertex_offset + d.vertices * 52]
    }
    pub fn driver_indices(&self) -> &[u8] {
        let d = &self.metadata.driver;
        &self.cache[self.payload + d.index_offset..self.payload + d.index_offset + d.indices * 4]
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.cache.len() + self.metadata_charge
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.identity.same_asset(id)
    }
}
fn validate_mesh(bytes: &[u8], vo: usize, vc: usize, io: usize, ic: usize) -> Result<usize> {
    ensure!(
        vc > 0
            && vc <= 400000
            && ic > 0
            && ic <= 1000000
            && ic.is_multiple_of(3)
            && vo.checked_add(vc * 52) == Some(io)
            && io.checked_add(ic * 4).is_some_and(|n| n <= bytes.len()),
        "heavy mesh range"
    );
    for row in bytes[vo..io].as_chunks::<52>().0 {
        for x in row.as_chunks::<4>().0 {
            ensure!(
                f32::from_le_bytes(*x).is_finite(),
                "finite heavy Source attributes"
            );
        }
    }
    ensure!(
        bytes[io..io + ic * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|x| (u32::from_le_bytes(*x) as usize) < vc),
        "heavy index range"
    );
    Ok(io + ic * 4)
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_source_heavy_pages_cabins_and_profiles_are_authenticated() {
        let p = PreparedHeavyRoad::prepare().unwrap();
        assert_eq!(
            p.metadata
                .bodies
                .iter()
                .map(|b| b.pages.iter().map(|p| p.vertices).sum::<usize>())
                .sum::<usize>(),
            109698
        );
        assert!(p.retained_bytes() < MAX_CACHE_BYTES);
        for b in &p.metadata.bodies {
            let car = sop_core::driving::Car::from_profile(
                sop_core::vehicle::profile(b.class, None).unwrap(),
                0.,
                0.,
                0.,
            )
            .unwrap();
            assert!(sop_core::traffic::CityVehicle::supported_heavy_road_body(
                &car
            ));
            assert!(car.collision_circles().unwrap().points().len() <= 8);
            assert!(sop_core::play::native_car::readiness_region(&car, 1. / 60.).is_ok());
        }
    }
}
