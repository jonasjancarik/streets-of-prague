//! Bounded offline actual-source ordinary near pages. No renderer or JS runtime.
//! Base prepareStreetCar pages and authenticated requestStreetForm replacements.
#[cfg(not(target_arch="wasm32"))]
mod kit;
mod street;
#[cfg(not(target_arch="wasm32"))]
pub(super) use street::shade_hatch;
use super::traffic::CLASSES;
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sop_core::vehicle::FourWheelClass;
use std::{collections::BTreeMap, mem::size_of, ops::Range, sync::Arc};
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;
const MAX_METADATA: usize = 256 * 1024;
const HEADER: usize = 64;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct NearTrafficVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub hinge: [f32; 3],
    pub painted: f32,
}
const _: () = assert!(size_of::<NearTrafficVertex>() == 52);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Opaque,
    Glazing,
}
pub struct Draw {
    pub indices: Range<u32>,
    pub surface: Surface,
}
pub struct Body {
    pub class: FourWheelClass,
    pub vertices: Vec<NearTrafficVertex>,
    pub indices: Vec<u32>,
    pub draws: Vec<Draw>,
    pub wheel_mounts: [f64; 16],
    pub cabin_layout: Vec<f64>,
    pub bounds: [[f32; 3]; 2],
    /// The end of the metal: what owners have added (kit.rs). Empty until `with_kit`.
    pub kit: Range<u32>,
    /// The metal, with kit, and the glass of a second body, further along the same indices.
    pub old: Option<[Range<u32>; 2]>,
}
impl Body {
    pub fn bytes(&self) -> usize {
        self.vertices.len() * 52 + self.indices.len() * 4
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * 52
            + self.indices.capacity() * 4
            + self.draws.capacity() * size_of::<Draw>()
            + self.cabin_layout.capacity() * 8
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub format: String,
    pub source_stage: String,
    pub three_revision: String,
    pub cars_sha256: String,
    pub source_hashes: BTreeMap<String, String>,
    pub generator_sha256: String,
    pub payload_sha256: String,
    bodies: Vec<BodyInfo>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyInfo {
    class: FourWheelClass,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    headlamp: Option<[f64;3]>,
    vertex_offset: usize,
    vertex_count: usize,
    index_offset: usize,
    index_count: usize,
    groups: Vec<Group>,
    wheel_mounts: [f64; 16],
    cabin_layout: Vec<f64>,
    bounds: [[f32; 3]; 2],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    start: u32,
    count: u32,
    material: u32,
}
pub struct PreparedNearTraffic {
    bodies: Vec<Body>,
    pub provenance: Provenance,
    pub encoded_bytes: usize,
    identity: super::ModelIdentity,
    fitted: [Option<super::headlights::Mount>;CLASSES.len()],
}
fn hash_text(text: &str) -> Result<[u8; 32]> {
    ensure!(
        text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit()),
        "near traffic invalid hash"
    );
    let mut out = [0; 32];
    for (i, v) in out.iter_mut().enumerate() {
        *v =
            u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).context("near traffic invalid hash")?;
    }
    Ok(out)
}
fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        bytes
            .get(at..at + 4)
            .context("near traffic short header")?
            .try_into()?,
    ))
}
impl PreparedNearTraffic {
    pub fn identity(&self) -> super::ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, identity: &super::ModelIdentity) -> bool {
        Arc::ptr_eq(&self.identity.0, &identity.0)
    }
    pub fn fitted(&self, slot:usize)->Option<super::headlights::Mount>{self.fitted[slot]}
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }
    pub fn get(&self, class: FourWheelClass) -> Option<&Body> {
        self.bodies.iter().find(|b| b.class == class)
    }
    pub fn bytes(&self) -> usize {
        self.bodies.iter().map(Body::bytes).sum()
    }
    pub fn retained_bytes(&self) -> usize {
        let p = &self.provenance;
        size_of::<Self>()
            + self.bodies.capacity() * size_of::<Body>()
            + self
                .bodies
                .iter()
                .map(|b| b.retained_bytes() - size_of::<Body>())
                .sum::<usize>()
            + p.format.capacity()
            + p.source_stage.capacity()
            + p.three_revision.capacity()
            + p.cars_sha256.capacity()
            + p.generator_sha256.capacity()
            + p.payload_sha256.capacity()
            + p.source_hashes
                .iter()
                .map(|(a, b)| a.capacity() + b.capacity() + size_of::<(String, String)>())
                .sum::<usize>()
            + p.bodies.capacity() * size_of::<BodyInfo>()
            + p.bodies
                .iter()
                .map(|b| {
                    b.groups.capacity() * size_of::<Group>()
                        + b.cabin_layout.capacity() * 8
                        + b.key.as_ref().map_or(0, String::capacity)
                })
                .sum::<usize>()
    }
    /// The exact existing Source cache, losslessly packaged for portable hosts.
    /// Call only under a prepaid cold loan; input+expanded output coexist.
    pub fn from_portable(cars_glb:&[u8])->Result<Self>{
        use std::io::Read;
        const SIZE:usize=11904276;
        const HASH:[u8;32]=[0x4f,0x4c,0x3d,0x37,0x9e,0xfe,0x9a,0x50,0x3b,0xf0,0x25,0xfb,0x6d,0xcc,0x76,0xed,0xa1,0xe2,0x38,0xad,0x32,0x02,0x43,0xec,0x9d,0x76,0x76,0x0d,0x84,0x14,0x64,0x1a];
        let mut bytes=Vec::new();bytes.try_reserve_exact(SIZE+1)?;
        flate2::read::GzDecoder::new(&include_bytes!("../../../../assets/near-traffic-v1.bin.gz")[..])
            .take((SIZE+1)as u64).read_to_end(&mut bytes)?;
        ensure!(bytes.len()==SIZE&&sha256(&bytes)==HASH,"portable near Source identity/size");
        Self::decode(&bytes,cars_glb)
    }
    /// Validate source asset identity/header/payload and all ranges before any
    /// expanded geometry allocation. Encoded input is borrowed, not retained.
    pub fn decode(cache: &[u8], cars_glb: &[u8]) -> Result<Self> {
        Self::decode_catalogue(
            cache,
            cars_glb,
            b"SOPNEAR1",
            "sop-near-traffic-v1",
            "source-street-wheels-pre-formed",
            &CLASSES,
            None,
        )
    }
    pub(super) fn decode_police(cache: &[u8], cars_glb: &[u8]) -> Result<Self> {
        Self::decode_catalogue(
            cache,
            cars_glb,
            b"SOPCOP01",
            "sop-police-v1",
            "source-street-wheels-pre-formed-police",
            &[FourWheelClass::Police; 4],
            Some(["police", "police_ram", "police_city", "police_city_ram"]),
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn decode_catalogue(
        cache: &[u8],
        cars_glb: &[u8],
        magic: &[u8; 8],
        format: &str,
        stage: &str,
        classes: &[FourWheelClass],
        keys: Option<[&str; 4]>,
    ) -> Result<Self> {
        ensure!(
            cache.len() >= HEADER && cache.len() <= MAX_CACHE_BYTES && cache.starts_with(magic),
            "near traffic cache header/byte budget"
        );
        ensure!(
            cars_glb.len() <= crate::MAX_ASSET_BYTES,
            "near traffic original asset byte budget"
        );
        ensure!(
            u32_at(cache, 8)? == 1
                && u32_at(cache, 20)? as usize == classes.len()
                && cache[24..32] == [0; 8],
            "unsupported near traffic cache version"
        );
        let json = u32_at(cache, 12)? as usize;
        let payload = u32_at(cache, 16)? as usize;
        ensure!(
            json <= MAX_METADATA
                && HEADER
                    .checked_add(json)
                    .and_then(|n| n.checked_add(payload))
                    == Some(cache.len()),
            "near traffic metadata/payload size mismatch"
        );
        ensure!(
            sha256(&cache[HEADER..]) == cache[32..64],
            "near traffic whole cache checksum mismatch"
        );
        let provenance: Provenance = serde_json::from_slice(&cache[HEADER..HEADER + json])
            .context("near traffic metadata")?;
        ensure!(
            provenance.format == format
                && provenance.source_stage == stage
                && provenance.three_revision == "187"
                && provenance.bodies.len() == classes.len(),
            "unsupported near traffic source stage/catalogue"
        );
        ensure!(
            hash_text(&provenance.cars_sha256)? == sha256(cars_glb),
            "near traffic original cars.glb changed"
        );
        let data = &cache[HEADER + json..];
        ensure!(
            hash_text(&provenance.payload_sha256)? == sha256(data),
            "near traffic geometry checksum mismatch"
        );
        hash_text(&provenance.generator_sha256)?;
        let sources = [
            "src/car.ts",
            "src/streetWheels.ts",
            "src/passengerCabin.ts",
            "src/registrationPlates.ts",
            "src/sedanFinish.ts",
        ];
        let extras: &[&str] = match stage {
            "requestStreetForm-road"=> &["public/e0af0444/hatch-street.glb","public/e0af0444/suv-street.glb","public/e0af0444/van-street.glb","public/e0af0444/estate-street.glb","public/e0af0444/taxi-street.glb","public/e0af0444/pickup-street.glb"],
            "requestStreetForm-extra" => &[
                "src/cabinGeometry.ts",
                "public/mini-street.glb",
                "public/mpv-street.glb",
                "public/smallvan-street.glb",
                "public/classic-street.glb",
            ],
            "requestStreetForm-old" => &["public/hatch_old-street.glb", "public/estate_old-street.glb"],
            "requestStreetForm-patrol"=> &["public/e0af0444/police-street.glb","public/e0af0444/police_city-street.glb"],
            _=> &[],
        };
        ensure!(
            provenance.source_hashes.len() == sources.len()+extras.len(),
            "near traffic source provenance incomplete"
        );
        for name in sources.into_iter().chain(extras.iter().copied()) {
            hash_text(
                provenance
                    .source_hashes
                    .get(name)
                    .context("near traffic source pin missing")?,
            )?;
        }
        let mut fitted=[None;CLASSES.len()];
        let mut cursor = 0usize;
        let mut predicted = size_of::<Self>() + json * 4;
        for (i, (info, class)) in provenance
            .bodies
            .iter()
            .zip(classes.iter().copied())
            .enumerate()
        {
            ensure!(info.headlamp.is_none()==extras.is_empty(),"Source fitted lamp stage");
            fitted[i]=info.headlamp.map(super::headlights::Mount::fitted).transpose()?;
            ensure!(
                info.key.as_deref() == keys.as_ref().map(|k| k[i]),
                "source body catalogue key mismatch"
            );
            ensure!(
                info.class == class
                    && info.vertex_count > 0
                    && info.vertex_count <= 131072
                    && info.index_count > 0
                    && info.index_count <= 524288
                    && info.index_count.is_multiple_of(3),
                "near traffic class/geometry count budget"
            );
            ensure!(
                info.vertex_offset == cursor,
                "near traffic vertex span order"
            );
            cursor = cursor
                .checked_add(info.vertex_count * 52)
                .context("near traffic vertex size overflow")?;
            ensure!(info.index_offset == cursor, "near traffic index span order");
            cursor = cursor
                .checked_add(info.index_count * 4)
                .context("near traffic index size overflow")?;
            ensure!(cursor <= data.len(), "near traffic geometry range");
            predicted = predicted
                .checked_add(
                    info.vertex_count * 52
                        + info.index_count * 4
                        + size_of::<Body>()
                        + size_of::<Draw>() * 2,
                )
                .context("near traffic retained overflow")?;
            ensure!(
                predicted <= MAX_RETAINED_BYTES,
                "near traffic expanded storage budget"
            );
            ensure!(
                info.groups.len() == if stage=="carGeometry-distant"{1}else{2},
                "near traffic complete solid/glazing groups required"
            );
            let mut end = 0;
            for (g, surface) in info.groups.iter().zip([0, 1]) {
                ensure!(
                    g.material == surface
                        && g.start == end
                        && g.count > 0
                        && g.start.is_multiple_of(3)
                        && g.count.is_multiple_of(3),
                    "near traffic invalid surface group"
                );
                end = end
                    .checked_add(g.count)
                    .context("near traffic group overflow")?;
            }
            ensure!(
                end as usize == info.index_count,
                "near traffic incomplete primary geometry"
            );
            let m = info.wheel_mounts;
            ensure!(
                m.iter().all(|x| x.is_finite() && x.abs() < 10.)
                    && m[0] > m[8]
                    && m[1] > 0.
                    && m[5] > 0.
                    && m[9] > 0.
                    && m[13] > 0.
                    && m[2] < 0.
                    && m[6] > 0.,
                "near traffic source wheel mounts invalid"
            );
            ensure!(
                (15..=33).contains(&info.cabin_layout.len())
                    && (info.cabin_layout.len() - 9).is_multiple_of(3)
                    && info
                        .cabin_layout
                        .iter()
                        .all(|x| x.is_finite() && x.abs() < 10.)
                    && info.cabin_layout[5] > info.cabin_layout[3],
                "near traffic source cabin layout invalid"
            );
            ensure!(
                info.bounds
                    .iter()
                    .flatten()
                    .all(|x| x.is_finite() && x.abs() < 20.)
                    && (0..3).all(|a| info.bounds[0][a] <= info.bounds[1][a]),
                "near traffic invalid bounds"
            );
        }
        ensure!(
            cursor == data.len(),
            "near traffic unowned geometry payload"
        );
        let mut bodies = Vec::with_capacity(CLASSES.len());
        for info in &provenance.bodies {
            let vertex_data = &data[info.vertex_offset..info.index_offset];
            let mut vertices = Vec::with_capacity(info.vertex_count);
            let mut computed = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for bytes in vertex_data.as_chunks::<52>().0 {
                let v: [f32; 13] = std::array::from_fn(|i| {
                    f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
                });
                ensure!(
                    v.iter().all(|v| v.is_finite()),
                    "near traffic nonfinite vertex"
                );
                ensure!(
                    v[6..9].iter().all(|x| (0.0..=1.).contains(x))
                        && if stage.starts_with("requestStreetForm-") {
                            matches!(v[12], 0. | 0.125 | 0.1875 | 0.25 | 0.3125 | 0.4375 | 0.5 |
                                1.0625 | 2.3125 | 4.3125 | 6.3125 | 8.3125)
                        } else {
                            matches!(v[12], 0. | 1. | 2. | 4. | 6. | 8.)
                        }
                        && ((-3.0..0.).contains(&v[11])
                            || (v[11].fract() == 0.
                                && ((0.0..=11.).contains(&v[11]) || v[11] == 13.))),
                    "unsupported near traffic color/finish/hinge semantic"
                );
                let position = [v[0], v[1], v[2]];
                for (a, p) in position.iter().enumerate() {
                    computed[0][a] = computed[0][a].min(*p);
                    computed[1][a] = computed[1][a].max(*p);
                }
                vertices.push(NearTrafficVertex {
                    position,
                    normal: [v[3], v[4], v[5]],
                    color: [v[6], v[7], v[8]],
                    hinge: [v[9], v[10], v[11]],
                    painted: v[12],
                });
            }
            ensure!(
                computed == info.bounds,
                "near traffic source bounds mismatch"
            );
            let mut indices = Vec::with_capacity(info.index_count);
            for b in data[info.index_offset..info.index_offset + info.index_count * 4]
                .as_chunks::<4>()
                .0
            {
                let i = u32::from_le_bytes(*b);
                ensure!(
                    (i as usize) < vertices.len(),
                    "near traffic vertex index out of bounds"
                );
                indices.push(i);
            }
            let draws = info
                .groups
                .iter()
                .map(|g| Draw {
                    indices: g.start..g.start + g.count,
                    surface: if g.material == 0 {
                        Surface::Opaque
                    } else {
                        Surface::Glazing
                    },
                })
                .collect();
            bodies.push(Body {
                class: info.class,
                vertices,
                indices,
                draws,
                wheel_mounts: info.wheel_mounts,
                cabin_layout: info.cabin_layout.clone(),
                bounds: info.bounds,
                kit: 0..0,
                old: None,
            });
        }
        let prepared = Self {
            bodies,
            provenance,
            encoded_bytes: cache.len(),
            fitted,
            identity: super::ModelIdentity(Arc::new(())),
        };
        ensure!(
            prepared.retained_bytes() <= MAX_RETAINED_BYTES,
            "near traffic retained budget"
        );
        Ok(prepared)
    }
}
