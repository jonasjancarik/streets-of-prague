//! Actual source StopSign geometry and cold Canvas cache. Not pavement placement,
//! registered posts, falling furniture, live buses or GPU readiness.
use super::ModelIdentity;
use crate::{
    asset_hash::sha256,
    timetables::buses::{Routes, Stops},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{mem::size_of, ops::Range, sync::Arc};
mod descriptor {
    include!("stop_signs_descriptor.rs");
}
const GEOMETRY: &[u8] = include_bytes!("../../../../assets/stop-signs-geometry-v1.bin");
pub const MAX_SIGNS: usize = 8;
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_CPU_BYTES: usize = 32 * 1024 * 1024;
const MAX_META: usize = 256 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
    pub role: u32,
}
const _: () = assert!(size_of::<Vertex>() == 48);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureRole {
    BusIcon,
    BusDistant,
    Label,
    Print,
}
pub struct Texture {
    pub role: TextureRole,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
impl Texture {
    pub fn mip_levels(&self) -> u32 {
        32 - self.width.max(self.height).leading_zeros()
    }
    pub fn gpu_bytes(&self) -> u64 {
        (0..self.mip_levels())
            .map(|l| u64::from((self.width >> l).max(1)) * u64::from((self.height >> l).max(1)) * 4)
            .sum()
    }
}
pub struct Sign {
    pub key: u32,
    pub name: String,
    pub print_texture: usize,
    pub label_texture: usize,
}
struct Bank {
    identity: ModelIdentity,
    map: String,
    catalog: [u8; 32],
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    ranges: [Range<u32>; 5],
    textures: Vec<Texture>,
    signs: Vec<Sign>,
    provenance: Vec<u8>,
    residency: bool,
}
#[derive(Clone)]
pub struct PreparedStopSigns(Arc<Bank>);
pub struct Expected<'a> {
    pub catalog_sha256: [u8; 32],
    pub routes: &'a Routes,
    pub stops: &'a Stops,
}
#[derive(Deserialize)]
struct Source {
    path: String,
    sha256: String,
}
#[derive(Deserialize)]
struct State {
    color_space: String,
    anisotropy: u16,
    flip_y: bool,
    premultiply_alpha: bool,
    wrap_s: u32,
    wrap_t: u32,
    min_filter: u32,
    mag_filter: u32,
    generate_mipmaps: bool,
}
#[derive(Deserialize)]
struct Image {
    role: TextureRole,
    width: u32,
    height: u32,
    offset: usize,
    bytes: usize,
    source: State,
    upload_rgba_sha256: String,
}
#[derive(Deserialize)]
struct Entry {
    key: u32,
    descriptor_sha256: String,
    print_texture: usize,
    label_texture: usize,
    icon_texture: usize,
    distant_texture: usize,
}
#[derive(Deserialize)]
struct Metadata {
    version: u32,
    map: String,
    catalog_sha256: String,
    sources: Vec<Source>,
    generator_sha256: String,
    geometry_sha256: String,
    three: String,
    textures: Vec<Image>,
    signs: Vec<Entry>,
}
fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        bytes
            .get(at..at + 4)
            .context("truncated stop-sign u32")?
            .try_into()
            .unwrap(),
    ))
}
fn hash(text: &str) -> Result<[u8; 32]> {
    ensure!(text.len() == 64, "stop-sign SHA256 length");
    let hex = |c| match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        _ => Err(anyhow::anyhow!("stop-sign SHA256 character")),
    };
    let b = text.as_bytes();
    let mut out = [0; 32];
    for (i, v) in out.iter_mut().enumerate() {
        *v = hex(b[i * 2])? * 16 + hex(b[i * 2 + 1])?;
    }
    Ok(out)
}
type Geometry = (Vec<Vertex>, Vec<u32>, [Range<u32>; 5]);
fn geometry() -> Result<Geometry> {
    ensure!(
        GEOMETRY.len() == 18_632
            && sha256(GEOMETRY) == descriptor::GEOMETRY_HASH
            && &GEOMETRY[..8] == b"SOPSTG01"
            && u32_at(GEOMETRY, 8)? == 344
            && u32_at(GEOMETRY, 12)? == 516,
        "canonical stop-sign geometry provenance"
    );
    let expected = [0..432, 432..468, 468..504, 504..510, 510..516];
    for (i, r) in expected.iter().enumerate() {
        ensure!(
            u32_at(GEOMETRY, 16 + i * 8)? == r.start
                && u32_at(GEOMETRY, 20 + i * 8)? == r.end - r.start,
            "source stop-sign part ranges"
        );
    }
    let mut at = 56;
    let mut vertices = Vec::with_capacity(344);
    for _ in 0..344 {
        let mut a = [0.; 11];
        for v in &mut a {
            *v = f32::from_bits(u32_at(GEOMETRY, at)?);
            at += 4;
        }
        let role = u32_at(GEOMETRY, at)?;
        at += 4;
        ensure!(
            a.iter().all(|v| v.is_finite())
                && a[..3].iter().all(|v| v.abs() <= 16.)
                && a[6..9].iter().all(|v| (0.0..=1.).contains(v))
                && a[9..].iter().all(|v| (0.0..=1.).contains(v))
                && role < 5,
            "source stop-sign vertex bounds"
        );
        ensure!(
            (a[3] * a[3] + a[4] * a[4] + a[5] * a[5] - 1.).abs() < 1e-4,
            "source stop-sign unit normal"
        );
        vertices.push(Vertex {
            position: a[..3].try_into().unwrap(),
            normal: a[3..6].try_into().unwrap(),
            color: a[6..9].try_into().unwrap(),
            uv: a[9..].try_into().unwrap(),
            role,
        });
    }
    let mut indices = Vec::with_capacity(516);
    for _ in 0..516 {
        let i = u32_at(GEOMETRY, at)?;
        at += 4;
        ensure!(i < 344, "source stop-sign index bounds");
        indices.push(i);
    }
    ensure!(at == GEOMETRY.len(), "source stop-sign geometry tail");
    for (role, r) in expected.iter().enumerate() {
        ensure!(
            indices[r.start as usize..r.end as usize]
                .iter()
                .all(|i| vertices[*i as usize].role == role as u32),
            "source stop-sign role membership"
        );
    }
    Ok((vertices, indices, expected))
}
impl PreparedStopSigns {
    pub fn decode(bytes: &[u8], expected: Expected<'_>) -> Result<Self> {
        ensure!(
            bytes.len() >= 96 && bytes.len() <= MAX_CACHE_BYTES,
            "stop-sign encoded byte bound"
        );
        ensure!(
            &bytes[..8] == b"SOPSTOP1" && u32_at(bytes, 8)? == 1 && u32_at(bytes, 28)? == 0,
            "stop-sign cache version/reserved header"
        );
        let meta_len = u32_at(bytes, 12)? as usize;
        let image_count = u32_at(bytes, 16)? as usize;
        let sign_count = u32_at(bytes, 20)? as usize;
        let rgba_len = u32_at(bytes, 24)? as usize;
        ensure!(
            meta_len <= MAX_META
                && (1..=MAX_SIGNS).contains(&sign_count)
                && (4..=2 + 2 * MAX_SIGNS).contains(&image_count),
            "stop-sign count/metadata bounds"
        );
        let total = 64usize
            .checked_add(meta_len)
            .and_then(|v| v.checked_add(rgba_len))
            .and_then(|v| v.checked_add(32))
            .context("stop-sign encoded size overflow")?;
        ensure!(total == bytes.len(), "stop-sign complete cache length");
        // Input + final raw pixels + fixed geometry + conservative typed JSON
        // allocation allowance + preparation descriptors. No image decoder.
        let peak = bytes
            .len()
            .checked_add(rgba_len)
            .and_then(|v| v.checked_add(meta_len * 16))
            .and_then(|v| v.checked_add(GEOMETRY.len() + 256 * 1024))
            .context("stop-sign CPU peak overflow")?;
        ensure!(
            peak <= MAX_CPU_BYTES,
            "stop-sign simultaneous CPU byte bound"
        );
        ensure!(
            bytes[32..64] == expected.catalog_sha256,
            "stop-sign source catalog mismatch"
        );
        ensure!(
            sha256(&bytes[..total - 32]) == bytes[total - 32..],
            "stop-sign complete payload SHA256"
        );
        let raw_meta = &bytes[64..64 + meta_len];
        let m: Metadata = serde_json::from_slice(raw_meta).context("stop-sign metadata")?;
        ensure!(
            m.version == 1
                && m.three == "187"
                && m.map.len() <= 128
                && hash(&m.catalog_sha256)? == expected.catalog_sha256
                && hash(&m.geometry_sha256)? == descriptor::GEOMETRY_HASH
                && hash(&m.generator_sha256)? == descriptor::GENERATOR_HASH,
            "stop-sign source/version/generator provenance"
        );
        let source_names = ["src/stopSign.ts", "src/wear.ts", "src/webgpu/wear.ts"];
        let source_hashes = [
            descriptor::SOURCE_0,
            descriptor::SOURCE_1,
            descriptor::SOURCE_2,
        ];
        ensure!(m.sources.len() == 3, "stop-sign source file count");
        for (i, s) in m.sources.iter().enumerate() {
            ensure!(
                s.path == source_names[i] && hash(&s.sha256)? == source_hashes[i],
                "stop-sign source file hash"
            );
        }
        ensure!(
            m.textures.len() == image_count && m.signs.len() == sign_count,
            "stop-sign metadata/header count"
        );
        let body = &bytes[64 + meta_len..total - 32];
        let mut images = Vec::with_capacity(image_count);
        let mut offset = 0;
        for t in &m.textures {
            let dims = match t.role {
                TextureRole::BusIcon => (64, 64),
                TextureRole::Label => (256, 48),
                _ => (320, 1024),
            };
            ensure!(
                (t.width, t.height) == dims
                    && t.bytes == dims.0 as usize * dims.1 as usize * 4
                    && t.offset == offset,
                "stop-sign source texture dimensions/offsets"
            );
            let s = &t.source;
            ensure!(
                s.color_space == "srgb"
                    && s.anisotropy == 4
                    && s.flip_y
                    && !s.premultiply_alpha
                    && s.wrap_s == 1001
                    && s.wrap_t == 1001
                    && s.min_filter == 1008
                    && s.mag_filter == 1006
                    && s.generate_mipmaps,
                "stop-sign source sampler/color/flip state"
            );
            let end = offset
                .checked_add(t.bytes)
                .context("stop-sign image size overflow")?;
            let rgba = body.get(offset..end).context("truncated stop-sign image")?;
            ensure!(
                sha256(rgba) == hash(&t.upload_rgba_sha256)?,
                "stop-sign raw image SHA256"
            );
            if t.role != TextureRole::BusIcon {
                ensure!(
                    rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
                    "source opaque stop-sign image alpha"
                );
            }
            images.push(Texture {
                role: t.role,
                width: t.width,
                height: t.height,
                rgba: rgba.to_vec(),
            });
            offset = end;
        }
        ensure!(
            offset == rgba_len
                && images
                    .iter()
                    .filter(|i| i.role == TextureRole::BusIcon)
                    .count()
                    == 1
                && images
                    .iter()
                    .filter(|i| i.role == TextureRole::BusDistant)
                    .count()
                    == 1
                && images
                    .iter()
                    .filter(|i| i.role == TextureRole::Print)
                    .count()
                    == sign_count,
            "complete stop-sign image families"
        );
        let mut signs: Vec<Sign> = Vec::with_capacity(sign_count);
        let mut used = [false; 18];
        for s in &m.signs {
            ensure!(
                !signs.iter().any(|old| old.key == s.key),
                "duplicate source stop-sign key"
            );
            let stop = expected
                .stops
                .stops
                .get(s.key as usize)
                .context("stop-sign key absent in actual catalog")?;
            let descriptor = expected.routes.sign_descriptor(stop)?;
            ensure!(
                descriptor.name.len() <= 192
                    && descriptor.routes.len() <= 16
                    && descriptor.routes.iter().all(|r| r.reference.len() <= 16
                        && r.destination.len() <= 192
                        && r.preceding.len() <= 4
                        && r.following.len() <= 5
                        && r.preceding
                            .iter()
                            .chain(&r.following)
                            .all(|s| s.len() <= 192)),
                "actual source stop-sign text bounds"
            );
            ensure!(
                sha256(&serde_json::to_vec(&descriptor)?) == hash(&s.descriptor_sha256)?,
                "stop-sign actual descriptor mismatch"
            );
            for (id, role) in [
                (s.print_texture, TextureRole::Print),
                (s.label_texture, TextureRole::Label),
                (s.icon_texture, TextureRole::BusIcon),
                (s.distant_texture, TextureRole::BusDistant),
            ] {
                ensure!(
                    images.get(id).is_some_and(|i| i.role == role),
                    "stop-sign texture reference family"
                );
                used[id] = true;
            }
            signs.push(Sign {
                key: s.key,
                name: descriptor.name,
                print_texture: s.print_texture,
                label_texture: s.label_texture,
            });
        }
        ensure!(
            used[..image_count].iter().all(|v| *v),
            "unreferenced stop-sign texture allocation"
        );
        let (vertices, indices, ranges) = geometry()?;
        let result = Self(Arc::new(Bank {
            identity: ModelIdentity(Arc::new(())),
            map: m.map,
            catalog: expected.catalog_sha256,
            vertices,
            indices,
            ranges,
            textures: images,
            signs,
            provenance: raw_meta.to_vec(),
            residency: false,
        }));
        ensure!(
            result.retained_bytes() + bytes.len() + meta_len * 16 + 256 * 1024 <= MAX_CPU_BYTES,
            "stop-sign final CPU overlap bound"
        );
        Ok(result)
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.0.vertices
    }
    /// Complete-map v2 keeps two genuine shared images per mode here. Per-sign
    /// pictures enter fixed GPU slots separately; no blank all-map RGBA bank.
    pub(crate) fn residency_template(
        identity: ModelIdentity,
        map: String,
        catalog: [u8; 32],
        textures: Vec<Texture>,
    ) -> Result<Self> {
        ensure!(
            matches!(textures.len(),2|4) && textures.as_chunks::<2>().0.iter().all(|pair|
                pair[0].role == TextureRole::BusDistant && pair[1].role == TextureRole::BusIcon),
            "stop residency shared images"
        );
        let (vertices, indices, ranges) = geometry()?;
        Ok(Self(Arc::new(Bank {
            identity,
            map,
            catalog,
            vertices,
            indices,
            ranges,
            textures,
            signs: Vec::new(),
            provenance: Vec::new(),
            residency: true,
        })))
    }
    pub fn residency(&self) -> bool {
        self.0.residency
    }
    pub fn visible_capacity(&self) -> usize {
        if self.residency() {
            super::stop_bank::label_slots(self.textures().len()/2)
        } else {
            MAX_SIGNS
        }
    }
    pub fn array_capacities(&self) -> Option<[usize; 3]> {
        self.residency().then_some([
            super::stop_bank::PRINT_SLOTS + self.textures().len()/2,
            super::stop_bank::label_slots(self.textures().len()/2),
            self.textures().len()/2,
        ])
    }
    pub(crate) fn source_hashes() -> [[u8; 32]; 3] {
        [
            descriptor::SOURCE_0,
            descriptor::SOURCE_1,
            descriptor::SOURCE_2,
        ]
    }
    pub(crate) fn geometry_hash() -> [u8; 32] {
        descriptor::GEOMETRY_HASH
    }
    pub fn indices(&self) -> &[u32] {
        &self.0.indices
    }
    pub fn ranges(&self) -> &[Range<u32>; 5] {
        &self.0.ranges
    }
    pub fn textures(&self) -> &[Texture] {
        &self.0.textures
    }
    pub fn signs(&self) -> &[Sign] {
        &self.0.signs
    }
    pub fn map(&self) -> &str {
        &self.0.map
    }
    pub fn catalog_sha256(&self) -> [u8; 32] {
        self.0.catalog
    }
    pub fn provenance_json(&self) -> &[u8] {
        &self.0.provenance
    }
    pub fn identity(&self) -> ModelIdentity {
        self.0.identity.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        Arc::ptr_eq(&self.0.identity.0, &id.0)
    }
    pub fn gpu_texture_bytes(&self) -> u64 {
        if self.residency() {
            return super::stop_bank::texture_bytes(self.textures().len()/2);
        }
        self.0.textures.iter().map(Texture::gpu_bytes).sum()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Bank>()
            + 32
            + self.0.vertices.capacity() * 48
            + self.0.indices.capacity() * 4
            + self.0.textures.capacity() * size_of::<Texture>()
            + self
                .0
                .textures
                .iter()
                .map(|t| t.rgba.capacity())
                .sum::<usize>()
            + self.0.signs.capacity() * size_of::<Sign>()
            + self
                .0
                .signs
                .iter()
                .map(|s| s.name.capacity())
                .sum::<usize>()
            + self.0.map.capacity()
            + self.0.provenance.capacity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_source_geometry_has_complete_parts_and_thin_authored_inserts() {
        let (v, i, r) = geometry().unwrap();
        assert_eq!((v.len(), i.len(), size_of::<Vertex>()), (344, 516, 48));
        assert_eq!(r, [0..432, 432..468, 468..504, 504..510, 510..516]);
        for role in 0..5 {
            assert!(v.iter().any(|v| v.role == role));
        }
        let front = v
            .iter()
            .filter(|v| v.role == 1 && v.normal[2] > 0.5)
            .count();
        let back = v
            .iter()
            .filter(|v| v.role == 1 && v.normal[2] < -0.5)
            .count();
        assert_eq!((front, back), (12, 12));
        // Source Standard's geometry-roughness derivative is zero on these
        // authored BoxGeometry faces, so the frame's literal roughness is .76.
        for triangle in i[r[0].start as usize..r[0].end as usize].as_chunks::<3>().0 {
            assert_eq!(
                v[triangle[0] as usize].normal,
                v[triangle[1] as usize].normal
            );
            assert_eq!(
                v[triangle[0] as usize].normal,
                v[triangle[2] as usize].normal
            );
        }
        for role in [TextureRole::Print, TextureRole::Label, TextureRole::BusIcon] {
            let (w, h, expected) = match role {
                TextureRole::Print => (320, 1024, 1747612),
                TextureRole::Label => (256, 48, 65532),
                _ => (64, 64, 21844),
            };
            assert_eq!(
                Texture {
                    role,
                    width: w,
                    height: h,
                    rgba: Vec::new()
                }
                .gpu_bytes(),
                expected
            );
        }
    }
    #[test]
    fn cache_bounds_fail_before_metadata_or_texture_allocation() {
        let routes = Routes::decode(br#"{"lines":[],"timetables":[]}"#).unwrap();
        let stops = Stops::prepare(&routes);
        let expected = || Expected {
            catalog_sha256: [0; 32],
            routes: &routes,
            stops: &stops,
        };
        assert!(PreparedStopSigns::decode(&[], expected()).is_err());
        let mut b = vec![0; 96];
        b[..8].copy_from_slice(b"SOPSTOP1");
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        b[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            PreparedStopSigns::decode(&b, expected())
                .err()
                .unwrap()
                .to_string()
                .contains("bounds")
        );
        assert!(hash("x").is_err());
        assert!(hash(&"z".repeat(64)).is_err());
    }
}
