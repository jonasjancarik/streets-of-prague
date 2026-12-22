//! Complete canonical source coachwork CPU packet. It is NOT render readiness:
//! the old Phong bank cannot consume its Physical finishes/gauges/coach glass.
pub mod textures;
use super::{
    ModelIdentity, decoder,
    near_traffic::{Body, Draw, NearTrafficVertex, Surface},
};
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, mem::size_of, sync::Arc};
pub const PORTABLE_BYTES: &[u8] = include_bytes!("../../../../assets/formed-sedan-v1.bin.gz");
/// Only the two authenticated complete formed artifacts use this bounded loan.
pub(super) fn portable_cache(compressed:&[u8],length:usize,digest:&str)->Result<Vec<u8>>{
    use std::io::Read;
    ensure!(compressed.len()<=4*1024*1024&&length<=MAX_CACHE_BYTES,"formed portable encoded/decoded bounds");
    let mut raw=Vec::new();raw.try_reserve_exact(length+1)?;
    flate2::read::GzDecoder::new(compressed).take((length+1)as u64).read_to_end(&mut raw)?;
    ensure!(raw.len()==length&&sha256(&raw)==hash(digest)?,"complete formed portable artifact authentication");
    Ok(raw)
}
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;
const MAX_METADATA: usize = 256 * 1024;
const CARS: &str = "5d39b730f7bb7c61008d1d69f02ad2c9d9c32a43e915c1891e43a8827a8f9461";
const SEDAN: &str = "f648c3af2ccacb815a35190413f284ce245de176c7b60a3dd5ea9b37f86d5aff";
const WEAVE: &str = "fc66e4b7b4d69fd614fc06fce9faf4d610aecf23a38580a84455803ea0528125";
const PAYLOAD: &str = "0c4f3077bbe031cd92617ff489d60d8b2191150c99ed89d1a0a39d50c8d79852";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub format: String,
    pub source_stage: String,
    pub three_revision: String,
    pub cars_sha256: String,
    pub sedan_sha256: String,
    pub upholstery_sha256: String,
    pub source_hashes: BTreeMap<String, String>,
    pub generator_sha256: String,
    pub payload_sha256: String,
    pub decoded_views_sha256: String,
    groups: Vec<Group>,
    pub bounds: [[f32; 3]; 2],
    pub wheel_mounts: [f64; 16],
    pub cabin_layout: Vec<f64>,
    pub pivots: [[f32; 3]; 4],
    pub headlamp: [f64; 3],
    pub materials_json: String,
    pub finish_counts: [usize; 9],
    pub hinge_counts: [usize; 17],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    start: u32,
    count: u32,
    material: u32,
}
pub struct PreparedFormedSedan {
    pub body: Body,
    pub provenance: Provenance,
    pub encoded_bytes: usize,
    pub meshopt_decoded_bytes: usize,
    upholstery: Option<Vec<u8>>,
    instruments: Option<Arc<textures::InstrumentTexture>>,
    metadata_reservation: usize,
    owner: ModelIdentity,
}
fn hash(text: &str) -> Result<[u8; 32]> {
    ensure!(
        text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit()),
        "formed source hash encoding"
    );
    let mut out = [0; 32];
    for (i, v) in out.iter_mut().enumerate() {
        *v = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16)?;
    }
    Ok(out)
}
fn word(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn json(bytes: &[u8]) -> Result<Value> {
    let glb = gltf::binary::Glb::from_slice(bytes)?;
    ensure!(glb.json.len() <= 1024 * 1024, "formed source JSON cap");
    Ok(serde_json::from_slice(&glb.json)?)
}
fn node<'a>(j: &'a Value, name: &str) -> Result<&'a Value> {
    let mut n = j["nodes"]
        .as_array()
        .context("source nodes absent")?
        .iter()
        .filter(|n| n["name"] == name);
    let first = n.next().context("source node absent")?;
    ensure!(n.next().is_none(), "duplicate source node");
    Ok(first)
}
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, a)| y.get(k).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}
impl PreparedFormedSedan {
    pub fn from_portable(cars:&[u8],sedan:&[u8],upholstery:&[u8])->Result<Self>{
        let raw=portable_cache(PORTABLE_BYTES,4044523,"d47a9eb0c62fe3631fb9e66471263a8ea5260c0c0871bc31ef7407bdd4b44c24")?;
        let mut prepared=Self::decode(&raw,cars,sedan,Some(upholstery))?;
        prepared.attach_instruments(Arc::new(textures::InstrumentTexture::from_embedded()?))?;
        Ok(prepared)
    }
    pub fn identity(&self) -> ModelIdentity {
        self.owner.clone()
    }
    pub fn owns(&self, owner: &ModelIdentity) -> bool {
        self.owner.same_asset(owner)
    }
    pub fn upholstery_source(&self) -> Option<&[u8]> {
        self.upholstery.as_deref()
    }
    pub fn instruments(&self) -> Option<&Arc<textures::InstrumentTexture>> {
        self.instruments.as_ref()
    }
    /// Cold optional source-resource attachment. Geometry cache and owner stay
    /// unchanged; replacing a previously attached texture owner is explicit error.
    pub fn attach_instruments(&mut self, pixels: Arc<textures::InstrumentTexture>) -> Result<()> {
        ensure!(
            pixels.matches_source(
                self.provenance
                    .source_hashes
                    .get("src/sedanFinish.ts")
                    .context("formed instrument source owner missing")?
            ),
            "formed/instrument source mismatch"
        );
        if let Some(old) = &self.instruments {
            ensure!(
                Arc::ptr_eq(old, &pixels),
                "formed instrument owner replacement"
            );
            return Ok(());
        }
        ensure!(
            self.retained_bytes() + pixels.retained_bytes() <= MAX_RETAINED_BYTES,
            "formed with instrument retained CPU cap"
        );
        self.instruments = Some(pixels);
        Ok(())
    }
    /// Conservative logical metadata reservation plus exact payload capacities;
    /// allocator/driver RSS is not implied. No decoded pixels are retained.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.body.retained_bytes()
            + self.metadata_reservation
            + self.upholstery.as_ref().map_or(0, Vec::capacity)
            + self.instruments.as_ref().map_or(0, |t| t.retained_bytes())
    }
    pub fn readiness(&self) -> Value {
        let mut missing = vec![
            "coachwork_Physical_material",
            "coachglass_material",
            "decoded_upload_textures",
            "actual_occupied_speed_input",
            "complete_GPU_family_preparation",
        ];
        if self.instruments.is_none() {
            missing.insert(0, "source_instrument_pixels");
        }
        serde_json::json!({"geometry_cpu_ready":true,"render_ready":false,"material_family":"cars-coachwork/cars-coachglass",
            "vertices":self.body.vertices.len(),"indices":self.body.indices.len(),"geometry_bytes":self.body.bytes(),"retained_cpu_bytes":self.retained_bytes(),"meshopt_decoded_bytes":self.meshopt_decoded_bytes,
            "instruments":{"source_ready":self.instruments.is_some(),"source":"sedanFinish.ts::sedanInstruments","size":[512,256],"color_space":"srgb","wrap":"clamp","anisotropy":4,"mip_gpu_rgba8_bytes":699052,"retained_cpu_bytes":self.instruments.as_ref().map(|t|t.retained_bytes()),"decoded_base_ready":self.instruments.is_some(),"gpu_mips_ready":false},
            "upholstery":{"source_ready":self.upholstery.is_some(),"encoded_bytes":self.upholstery.as_ref().map(Vec::len),"size":[512,512],"color_space":"linear","wrap":"repeat","anisotropy":4,"mip_gpu_rgba8_bytes":1398100,"decoded_upload_ready":false},
            "required_gpu_texture_bytes":2097152,"missing":missing})
    }
    pub fn decode(
        cache: &[u8],
        cars: &[u8],
        sedan: &[u8],
        upholstery: Option<&[u8]>,
    ) -> Result<Self> {
        ensure!(
            cache.len() >= 64
                && cache.len() <= MAX_CACHE_BYTES
                && &cache[..8] == b"SOPFORM1"
                && word(cache, 8) == 1,
            "formed cache header/budget"
        );
        let (meta, n, index) = (word(cache, 12), word(cache, 16), word(cache, 20));
        ensure!(
            meta <= MAX_METADATA
                && n == 58883
                && index == 243354
                && n <= 131072
                && index <= 524288
                && word(cache, 24) == 52,
            "formed complete source counts/layout"
        );
        let bytes = n
            .checked_mul(52)
            .and_then(|v| index.checked_mul(4).and_then(|i| v.checked_add(i)))
            .context("formed payload overflow")?;
        ensure!(
            word(cache, 28) == bytes
                && 64usize.checked_add(meta).and_then(|v| v.checked_add(bytes))
                    == Some(cache.len()),
            "formed cache complete length"
        );
        ensure!(
            sha256(&cache[64..]) == cache[32..64],
            "formed whole cache checksum"
        );
        ensure!(
            cars.len() <= 4 * 1024 * 1024
                && sedan.len() <= 4 * 1024 * 1024
                && sha256(cars) == hash(CARS)?
                && sha256(sedan) == hash(SEDAN)?,
            "canonical formed source assets changed"
        );
        if let Some(b) = upholstery {
            ensure!(
                b.len() <= 512 * 1024 && sha256(b) == hash(WEAVE)?,
                "canonical upholstery source changed"
            );
        }
        let p: Provenance = serde_json::from_slice(&cache[64..64 + meta])?;
        ensure!(
            p.format == "sop-formed-sedan-v1"
                && p.source_stage == "bodyGeometry-sedan-coachwork-complete"
                && p.three_revision == "187",
            "formed source stage/version"
        );
        ensure!(
            p.cars_sha256 == CARS && p.sedan_sha256 == SEDAN && p.upholstery_sha256 == WEAVE,
            "formed asset provenance"
        );
        let payload = &cache[64 + meta..];
        ensure!(
            sha256(payload) == hash(PAYLOAD)? && p.payload_sha256 == PAYLOAD,
            "complete original formed geometry changed"
        );
        let expected = [
            "src/car.ts",
            "src/streetWheels.ts",
            "src/passengerCabin.ts",
            "src/registrationPlates.ts",
            "src/sedanFinish.ts",
            "src/webgpu/vehicles.ts",
        ];
        ensure!(
            p.source_hashes.len() == expected.len(),
            "formed source files incomplete"
        );
        for file in expected {
            hash(
                p.source_hashes
                    .get(file)
                    .context("formed source file absent")?,
            )?;
        }
        hash(&p.generator_sha256)?;
        ensure!(
            p.groups.len() == 2
                && p.groups[0].start == 0
                && p.groups[0].count == 231594
                && p.groups[0].material == 0
                && p.groups[1].start == 231594
                && p.groups[1].count == 11760
                && p.groups[1].material == 1,
            "formed complete surface groups"
        );
        ensure!(
            p.finish_counts == [10084,13916,2571,6687,22205,1680,46,842,852],
            "formed material finish coverage"
        );
        ensure!(
            p.materials_json.len() <= 128 * 1024 && p.cabin_layout.len() <= 33,
            "formed metadata caps"
        );
        // Existing bounded native decoder validates/decompresses the actual
        // source GLB before any candidate is described as complete CPU geometry.
        let decoded = decoder::load_formed_sedan(sedan)?;
        ensure!(
            decoded.json["nodes"]
                .as_array()
                .is_some_and(|v| v.len() == 5)
                && decoded.json["meshes"]
                    .as_array()
                    .is_some_and(|v| v.len() == 5)
                && decoded.json["skins"].as_array().is_none_or(Vec::is_empty)
                && decoded.json["animations"]
                    .as_array()
                    .is_none_or(Vec::is_empty),
            "formed source graph"
        );
        let meshopt_decoded_bytes = decoded.bin().len();
        const DECODED: &str = "b3d00566cf1b38d647f22aa80da091f69d0e605ec776a4f421e5e8a7a8824383";
        ensure!(
            meshopt_decoded_bytes == 1743448
                && p.decoded_views_sha256 == DECODED
                && sha256(decoded.bin()) == hash(DECODED)?,
            "complete meshopt views differ from original Three decoder"
        );
        drop(decoded);
        let base = json(cars)?;
        let original = json(sedan)?;
        let canonical = &node(&base, "sedan")?["extras"];
        ensure!(
            same(
                &serde_json::to_value(p.wheel_mounts)?,
                &canonical["wheelMounts"]
            ) && same(
                &serde_json::to_value(&p.cabin_layout)?,
                &canonical["cabinLayout"]
            ),
            "formed canonical mounts/cabin changed"
        );
        for (i, pivot) in p.pivots.iter().enumerate() {
            let name = format!("sedan_coachwork_door{}", i + 1);
            let actual = node(&original, &name)?;
            let expected = node(&base, &format!("sedan_door{}", i + 1))?;
            ensure!(
                same(&actual["translation"], &expected["translation"])
                    && same(&serde_json::to_value(pivot)?, &actual["translation"]),
                "formed source hinge mismatch"
            );
        }
        ensure!(
            same(
                &serde_json::to_value(p.headlamp)?,
                &node(&original, "sedan_coachwork")?["extras"]["headlamp"]
            ),
            "formed actual lamp fitting changed"
        );
        let materials: Value = serde_json::from_str(&p.materials_json)?;
        ensure!(
            materials.as_array().is_some_and(|v| v.len() == 32)
                && same(&materials, &original["materials"]),
            "formed complete authored materials changed"
        );
        drop(materials);
        drop(base);
        drop(original);
        let metadata_reservation = meta * 8;
        ensure!(
            bytes + metadata_reservation + size_of::<Self>() + upholstery.map_or(0, <[u8]>::len)
                <= MAX_RETAINED_BYTES,
            "formed retained CPU budget"
        );
        let mut vertices = Vec::with_capacity(n);
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        let mut finishes = [0; 9];
        let mut hinges = [0; 17];
        for raw in payload[..n * 52].as_chunks::<52>().0 {
            let v: [f32; 13] = std::array::from_fn(|i| {
                f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap())
            });
            ensure!(
                v.iter().all(|v| v.is_finite())
                    && v[..3].iter().all(|v| v.abs() < 20.)
                    && v[6..9].iter().all(|v| (0. ..=1.).contains(v)),
                "formed nonfinite/out-of-range vertex"
            );
            let finish = (v[12].fract() * 16.).round() as usize;
            ensure!(
                (0. ..16.).contains(&v[12]) && finish <= 8 && v[12].fract() * 16. == finish as f32,
                "formed fractional finish unsupported"
            );
            finishes[finish] += 1;
            if v[11] >= 0. {
                ensure!(
                    v[11].fract() == 0. && v[11] <= 16.,
                    "formed hinge tag unsupported"
                );
                hinges[v[11] as usize] += 1;
            } else {
                ensure!(
                    (-3. ..0.).contains(&v[11]),
                    "formed wheel marker unsupported"
                );
            }
            for a in 0..3 {
                bounds[0][a] = bounds[0][a].min(v[a]);
                bounds[1][a] = bounds[1][a].max(v[a]);
            }
            vertices.push(NearTrafficVertex {
                position: [v[0], v[1], v[2]],
                normal: [v[3], v[4], v[5]],
                color: [v[6], v[7], v[8]],
                hinge: [v[9], v[10], v[11]],
                painted: v[12],
            });
        }
        ensure!(
            bounds == p.bounds && finishes == p.finish_counts && hinges == p.hinge_counts,
            "formed actual attribute inventory changed"
        );
        let mut indices = Vec::with_capacity(index);
        for b in payload[n * 52..].as_chunks::<4>().0 {
            let i = u32::from_le_bytes(*b);
            ensure!((i as usize) < n, "formed index invalid");
            indices.push(i);
        }
        let draws = vec![
            Draw {
                indices: 0..231594,
                surface: Surface::Opaque,
            },
            Draw {
                indices: 231594..243354,
                surface: Surface::Glazing,
            },
        ];
        let body = Body {
            class: sop_core::vehicle::FourWheelClass::Sedan,
            vertices,
            indices,
            draws,
            wheel_mounts: p.wheel_mounts,
            cabin_layout: p.cabin_layout.clone(),
            bounds,
            kit: 0..0,
            old: None,
        };
        let result = Self {
            body,
            provenance: p,
            encoded_bytes: cache.len(),
            meshopt_decoded_bytes,
            upholstery: upholstery.map(<[u8]>::to_vec),
            instruments: None,
            metadata_reservation,
            owner: ModelIdentity(Arc::new(())),
        };
        ensure!(
            result.retained_bytes() <= MAX_RETAINED_BYTES,
            "formed final retained CPU budget"
        );
        Ok(result)
    }
}
