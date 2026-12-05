//! Complete original Source Coupe street shell/trim, not a Sedan material alias.
//! CPU preparation alone does not install a GPU family or replace the live body.
use super::{
    ModelIdentity, decoder,
    near_traffic::{Body, Draw, NearTrafficVertex, Surface},
};
use crate::asset_hash::sha256;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, mem::size_of, sync::Arc};
pub const PORTABLE_BYTES:&[u8]=include_bytes!("../../../../assets/formed-coupe-v1.bin.gz");
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;
const MAX_METADATA: usize = 256 * 1024;
pub const VERTICES: usize = 33578;
pub const INDICES: usize = 142824;
pub const GEOMETRY_BYTES: usize = 2_317_352;
const CARS: &str = "516f7d0a8930584adbd87ea915ee5e31da9f4888cda52886a65947778cacb6d7";
const COUPE: &str = "6a29aa769b7fea7c302947a6150f52ce84db6b9608943c1d6d4f5556e280ae26";
const PAYLOAD: &str = "eb7e283161d5595742b08c2c16d80ff53e6d118b7a8ba0f4efc8865b790a5b79";
const DECODED: &str = "63e570585c396195b81c967f93dff45830da229be6deee4748791c790f2fab02";
const FINISHES: [usize; 9] = [33336, 0, 0, 0, 0, 0, 0, 0, 242];
const HINGES: [usize; 14] = [9096, 1280, 1280, 0, 0, 8, 8, 8, 8, 8, 8, 8, 0, 3194];
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wear {
    pub foot: f64,
    pub grime: f64,
    pub streaks: f64,
    pub dust: f64,
    pub mottle: f64,
    pub world: bool,
    pub glass: bool,
    pub height_attr: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub model: String,
    pub shininess: f64,
    pub specular: [f64; 3],
    pub side: u8,
    pub transparent: bool,
    pub opacity: f64,
    pub depth_write: bool,
    pub key: String,
    pub map: bool,
    pub wear: Wear,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub start: u32,
    pub count: u32,
    pub material: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub format: String,
    pub source_stage: String,
    pub three_revision: String,
    pub cars_sha256: String,
    pub coupe_sha256: String,
    pub source_hashes: BTreeMap<String, String>,
    pub generator_sha256: String,
    pub payload_sha256: String,
    pub decoded_views_sha256: String,
    pub groups: Vec<Group>,
    pub bounds: [[f32; 3]; 2],
    pub wheel_mounts: [f64; 16],
    pub cabin_layout: Vec<f64>,
    pub pivots: [[f64; 3]; 2],
    pub headlamp: [f64; 3],
    pub authored_materials_json: String,
    pub materials: Vec<Material>,
    pub finish_counts: [usize; 9],
    pub hinge_counts: [usize; 14],
    pub wheel_marker_counts: [usize; 2],
}
pub struct PreparedFormedCoupe {
    pub body: Body,
    pub provenance: Provenance,
    pub encoded_bytes: usize,
    pub meshopt_decoded_bytes: usize,
    owner: ModelIdentity,
    metadata_reservation: usize,
}
fn hash(text: &str) -> Result<[u8; 32]> {
    ensure!(
        text.len() == 64 && text.bytes().all(|v| v.is_ascii_hexdigit()),
        "formed Coupe hash encoding"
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
    ensure!(
        glb.json.len() <= 1024 * 1024,
        "formed Coupe source JSON cap"
    );
    Ok(serde_json::from_slice(&glb.json)?)
}
fn node<'a>(j: &'a Value, name: &str) -> Result<&'a Value> {
    let mut nodes = j["nodes"]
        .as_array()
        .context("Coupe nodes absent")?
        .iter()
        .filter(|n| n["name"] == name);
    let first = nodes.next().context("Coupe source node missing")?;
    ensure!(nodes.next().is_none(), "duplicate Coupe source node");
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
fn materials(p: &Provenance) -> Result<()> {
    ensure!(p.materials.len() == 3, "Coupe full material roles required");
    for (i, m) in p.materials.iter().enumerate() {
        ensure!(
            m.model == "MeshPhongMaterial"
                && m.shininess == if i == 0 { 68. } else { 45. }
                && m.specular == [if i == 0 { 0.065 } else { 0.22 }; 3]
                && m.side == 2
                && m.transparent == (i != 0)
                && m.depth_write == (i == 0)
                && m.opacity == if i == 0 { 1. } else { 0.7 }
                && m.key == ["cars-close", "cars", "cars-coachglass"][i]
                && !m.map,
            "actual Coupe Phong/glass materials changed"
        );
        let w = &m.wear;
        ensure!(
            [w.foot, w.grime, w.streaks, w.dust, w.mottle] == [0.55, 0.8, 0.15, 0.2, 0.04]
                && !w.world
                && w.glass
                && !w.height_attr,
            "actual Coupe CAR_WEAR changed"
        );
    }
    Ok(())
}
impl PreparedFormedCoupe {
    pub fn from_portable(cars:&[u8],coupe:&[u8])->Result<Self>{
        let raw=super::formed_sedan::portable_cache(PORTABLE_BYTES,2_326_882,"013a9c6316303f94e7029db0338832dc2c88b38d96084b9b5e8b5471daa5f9e6")?;
        Self::decode(&raw,cars,coupe)
    }
    /// Recheck the immutable source material contract before cold GPU preparation.
    pub fn check_materials(&self) -> Result<()> {
        materials(&self.provenance)
    }
    pub fn identity(&self) -> ModelIdentity {
        self.owner.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.owner.same_asset(id)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.body.retained_bytes() + self.metadata_reservation
    }
    pub fn readiness(&self) -> Value {
        serde_json::json!({"geometry_cpu_ready":true,"render_ready":false,"class":"Coupe","vertices":self.body.vertices.len(),"indices":self.body.indices.len(),"geometry_bytes":self.body.bytes(),"retained_cpu_bytes":self.retained_bytes(),"meshopt_decoded_bytes":self.meshopt_decoded_bytes,"registration_vertices":56,"material_family":"cars-close .065/68 + passengerGlass + coachGlass","required_new_texture_bytes":0,"missing":["genuine_native_Coupe_GPU_family","shared_actual_near_pose_registration_owner","coherent_camera_weather_frame"]})
    }
    /// Full cache/raw-asset authentication and aggregate counts precede geometry
    /// allocation. The encoded cache and source inputs are borrowed, not retained.
    pub fn decode(cache: &[u8], cars: &[u8], coupe: &[u8]) -> Result<Self> {
        ensure!(
            cache.len() >= 64
                && cache.len() <= MAX_CACHE_BYTES
                && &cache[..8] == b"SOPCOUP1"
                && word(cache, 8) == 1,
            "formed Coupe cache header/budget"
        );
        let (meta, n, index) = (word(cache, 12), word(cache, 16), word(cache, 20));
        ensure!(
            meta <= MAX_METADATA
                && n == VERTICES
                && index == INDICES
                && word(cache, 24) == 52
                && word(cache, 28) == GEOMETRY_BYTES
                && 64usize
                    .checked_add(meta)
                    .and_then(|v| v.checked_add(GEOMETRY_BYTES))
                    == Some(cache.len()),
            "formed Coupe complete counts/length"
        );
        ensure!(
            sha256(&cache[64..]) == cache[32..64],
            "formed Coupe whole cache checksum"
        );
        ensure!(
            cars.len() <= 4 * 1024 * 1024
                && coupe.len() <= 4 * 1024 * 1024
                && sha256(cars) == hash(CARS)?
                && sha256(coupe) == hash(COUPE)?,
            "canonical formed Coupe assets changed"
        );
        let payload = &cache[64 + meta..];
        ensure!(
            sha256(payload) == hash(PAYLOAD)?,
            "complete original formed Coupe geometry changed"
        );
        let p: Provenance = serde_json::from_slice(&cache[64..64 + meta])?;
        ensure!(
            p.format == "sop-formed-coupe-v1"
                && p.source_stage == "bodyGeometry-coupe-shell-trim-complete"
                && p.three_revision == "187"
                && p.cars_sha256 == CARS
                && p.coupe_sha256 == COUPE
                && p.payload_sha256 == PAYLOAD
                && p.decoded_views_sha256 == DECODED,
            "formed Coupe source stage/provenance"
        );
        let files = [
            "src/car.ts",
            "src/streetWheels.ts",
            "src/passengerCabin.ts",
            "src/registrationPlates.ts",
            "src/sedanFinish.ts",
            "src/webgpu/vehicles.ts",
            "src/wear.ts",
            "src/webgpu/wear.ts",
        ];
        ensure!(
            p.source_hashes.len() == files.len(),
            "formed Coupe source dependency inventory"
        );
        for f in files {
            hash(
                p.source_hashes
                    .get(f)
                    .context("formed Coupe source dependency missing")?,
            )?;
        }
        hash(&p.generator_sha256)?;
        ensure!(p.groups.len() == 3, "formed Coupe source groups incomplete");
        for (i, g) in p.groups.iter().enumerate() {
            let (start, count) = [(0, 140508), (140508, 1116), (141624, 1200)][i];
            ensure!(
                g.start == start && g.count == count && g.material == i as u32,
                "formed Coupe source surface groups"
            );
        }
        ensure!(
            p.finish_counts == FINISHES
                && p.hinge_counts == HINGES
                && p.wheel_marker_counts == [18384, 288]
                && p.cabin_layout.len() == 18
                && p.authored_materials_json.len() <= 128 * 1024,
            "formed Coupe source attribute/metadata inventory"
        );
        materials(&p)?;
        // All canonical compressed views pass the existing bounded meshopt path;
        // no relaxation of generic Model/required extensions is needed.
        let decoded = decoder::load(coupe)?;
        let decoded_bytes = decoded.bin().len();
        ensure!(
            decoded_bytes == 379500
                && sha256(decoded.bin()) == hash(DECODED)?
                && decoded.nodes().count() == 4
                && decoded.meshes().count() == 4
                && decoded.skins().count() == 0
                && decoded.animations().count() == 0,
            "formed Coupe actual decoded source graph/views"
        );
        drop(decoded);
        let base = json(cars)?;
        let original = json(coupe)?;
        let canonical = &node(&base, "coupe")?["extras"];
        ensure!(
            same(
                &serde_json::to_value(p.wheel_mounts)?,
                &canonical["wheelMounts"]
            ) && same(
                &serde_json::to_value(&p.cabin_layout)?,
                &canonical["cabinLayout"]
            ),
            "formed Coupe actual mounts/cabin"
        );
        for (i, pivot) in p.pivots.iter().enumerate() {
            let name = format!("coupe_door{}", i + 1);
            let actual = node(&original, &name)?;
            let expected = node(&base, &name)?;
            ensure!(
                same(&actual["translation"], &expected["translation"])
                    && same(&serde_json::to_value(pivot)?, &expected["translation"]),
                "formed Coupe canonical hinge ownership"
            );
        }
        ensure!(
            same(
                &serde_json::to_value(p.headlamp)?,
                &node(&original, "coupe_street_trim")?["extras"]["headlamp"]
            ),
            "formed Coupe actual lamp fitting"
        );
        let authored: Value = serde_json::from_str(&p.authored_materials_json)?;
        ensure!(
            same(&authored, &original["materials"]),
            "formed Coupe authored material inventory"
        );
        drop(authored);
        drop(base);
        drop(original);
        let metadata_reservation = meta * 8;
        ensure!(
            GEOMETRY_BYTES
                + metadata_reservation
                + size_of::<Self>()
                + 3 * size_of::<Draw>()
                + 18 * 8
                <= MAX_RETAINED_BYTES,
            "formed Coupe retained CPU cap"
        );
        let mut vertices = Vec::with_capacity(n);
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        let mut finishes = [0; 9];
        let mut hinges = [0; 14];
        let mut wheels = [0; 2];
        for b in payload[..n * 52].as_chunks::<52>().0 {
            let v: NearTrafficVertex = bytemuck::pod_read_unaligned(b);
            ensure!(
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.color)
                    .chain(&v.hinge)
                    .chain(std::iter::once(&v.painted))
                    .all(|v| v.is_finite())
                    && v.position.iter().all(|v| v.abs() < 20.)
                    && v.color.iter().all(|v| (0.0..=1.).contains(v)),
                "formed Coupe nonfinite/range vertex"
            );
            let finish = (v.painted.fract() * 16.).round() as usize;
            ensure!(
                (0.0..16.).contains(&v.painted)
                    && (finish == 0 || finish == 8)
                    && v.painted.fract() * 16. == finish as f32,
                "formed Coupe unsupported finish"
            );
            finishes[finish] += 1;
            let h = v.hinge[2];
            if h >= 0. {
                ensure!(
                    h.fract() == 0. && h <= 13.,
                    "formed Coupe unsupported hinge"
                );
                hinges[h as usize] += 1;
            } else {
                ensure!(
                    h == (-0.352f32) || h == (-2.352f32),
                    "formed Coupe unsupported wheel marker"
                );
                wheels[usize::from(h < -1.)] += 1;
            }
            for a in 0..3 {
                bounds[0][a] = bounds[0][a].min(v.position[a]);
                bounds[1][a] = bounds[1][a].max(v.position[a]);
            }
            vertices.push(v);
        }
        ensure!(
            bounds == p.bounds
                && finishes == FINISHES
                && hinges == HINGES
                && wheels == p.wheel_marker_counts,
            "formed Coupe complete attribute inventory changed"
        );
        let mut indices = Vec::with_capacity(index);
        for b in payload[n * 52..].as_chunks::<4>().0 {
            let i = u32::from_le_bytes(*b);
            ensure!((i as usize) < n, "formed Coupe invalid index");
            indices.push(i);
        }
        let draws = p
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
        // Both transparent roles remain explicit CPU groups. Covers are precisely
        // finish8, ordinary passenger panes finish0, allowing a source-faithful
        // native merged glazing pass without inventing a material attribute.
        for (i, expected) in [(1, 0.0), (2, 0.5)] {
            let g = &p.groups[i];
            ensure!(
                indices[g.start as usize..(g.start + g.count) as usize]
                    .iter()
                    .all(|&id| vertices[id as usize].painted.fract() == expected),
                "formed Coupe glazing role/tag mismatch"
            );
        }
        let body = Body {
            class: sop_core::vehicle::FourWheelClass::Coupe,
            vertices,
            indices,
            draws,
            wheel_mounts: p.wheel_mounts,
            cabin_layout: p.cabin_layout.clone(),
            bounds,
        };
        let result = Self {
            body,
            provenance: p,
            encoded_bytes: cache.len(),
            meshopt_decoded_bytes: decoded_bytes,
            owner: ModelIdentity(Arc::new(())),
            metadata_reservation,
        };
        ensure!(
            result.retained_bytes() <= MAX_RETAINED_BYTES,
            "formed Coupe final CPU cap"
        );
        Ok(result)
    }
}
