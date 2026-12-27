//! Canonical authored Source signal meshes/optics, prepared once on a CPU worker.
//! No placements, ground/road queries, timing, draw calls or GPU readiness.
use crate::asset_hash::sha256;
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeMap, io::Read, mem::size_of, ops::Range, sync::Arc};
const ENCODED: &[u8] = include_bytes!("../../../../assets/signal-heads-v1.bin.gz");
const RAW_BYTES: usize = 266474;
const RAW_HASH: &str = "3be851c4f360bf52d75ad8eef01a062ffd69bc3d0abc1d463d2b8a00ee57155f";
const ENCODED_HASH: &str = "d4180f9f703a309347f3643b7ac526abbc54d9d535cb9d8edc5ad03f7896e074";
pub const MAX_ENCODED_BYTES: usize = 256 * 1024;
const MAX_METADATA: usize = 65536;
const ATLAS_BYTES: usize = 196608;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
const _: () = assert!(size_of::<Vertex>() == 32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Part {
    Pole,
    OverviewCarHead,
    OverviewCarLens,
    OverviewPedHead,
    OverviewPedLens,
    StreetCarHead,
    StreetCarLens,
    StreetPedHead,
    StreetPedLens,
}
pub const PARTS: [Part; 9] = [
    Part::Pole,
    Part::OverviewCarHead,
    Part::OverviewCarLens,
    Part::OverviewPedHead,
    Part::OverviewPedLens,
    Part::StreetCarHead,
    Part::StreetCarLens,
    Part::StreetPedHead,
    Part::StreetPedLens,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Role {
    PoleLambert,
    HeadLambert,
    CarBasic,
    PedestrianBasic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Model {
    Lambert,
    Basic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Atlas {
    Car,
    Pedestrian,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Hook {
    LampLit,
    PedestrianColumns,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wear {
    pub foot: f32,
    pub grime: f32,
    pub streaks: f32,
    pub dust: f32,
    pub mottle: f32,
    pub world: bool,
    pub glass: bool,
    #[serde(rename = "heightAttr")]
    pub height_attr: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub role: Role,
    pub model: Model,
    pub color: [f32; 3],
    pub opacity: f32,
    pub transparent: bool,
    pub side: u8,
    pub depth_test: bool,
    pub depth_write: bool,
    pub tone_mapped: bool,
    pub wear: Option<Wear>,
    pub atlas: Option<Atlas>,
    pub hook: Option<Hook>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub start: usize,
    pub count: usize,
    pub material_index: usize,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mesh {
    pub name: Part,
    pub vertex_offset: usize,
    pub vertex_count: usize,
    pub index_offset: usize,
    pub index_count: usize,
    pub material: usize,
    pub bounds: [[f32; 3]; 2],
    pub groups: Vec<Group>,
}
impl Mesh {
    pub fn indices(&self) -> Range<u32> {
        self.index_offset as u32..(self.index_offset + self.index_count) as u32
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texture {
    pub name: Atlas,
    pub offset: usize,
    pub width: usize,
    pub height: usize,
    pub bytes: usize,
    pub color_space: String,
    pub mag_filter: u32,
    pub min_filter: u32,
    pub generate_mipmaps: bool,
    pub flip_y: bool,
    pub wrap_s: u32,
    pub wrap_t: u32,
    pub format: u32,
    pub data_type: u32,
    pub unpack_alignment: u32,
    pub premultiply_alpha: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub format: String,
    pub three_revision: String,
    pub source_hashes: BTreeMap<String, String>,
    pub generator_sha256: String,
    pub three_utils_sha256: String,
    pub palette_on: [[f32; 3]; 3],
    pub palette_off: [[f32; 3]; 3],
    pub parts: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub atlases: Vec<Texture>,
}
#[derive(Clone)]
pub struct Identity(Arc<()>);
impl Identity {
    pub fn same_asset(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
pub struct PreparedSignalHeads {
    identity: Identity,
    metadata: Provenance,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    rgba: Vec<u8>,
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
fn unit(values: &[f32]) -> bool {
    values
        .iter()
        .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
}
impl PreparedSignalHeads {
    pub fn prepare() -> Result<Self> {
        Self::decode(ENCODED)
    }
    pub fn identity(&self) -> Identity {
        self.identity.clone()
    }
    pub fn owns(&self, id: &Identity) -> bool {
        self.identity.same_asset(id)
    }
    pub fn provenance(&self) -> &Provenance {
        &self.metadata
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
    pub fn mesh(&self, part: Part) -> &Mesh {
        &self.metadata.parts[PARTS.iter().position(|p| *p == part).unwrap()]
    }
    pub fn atlas(&self, atlas: Atlas) -> (&Texture, &[u8]) {
        let t = &self.metadata.atlases[if atlas == Atlas::Car { 0 } else { 1 }];
        (t, &self.rgba[t.offset..t.offset + t.bytes])
    }
    /// Retained vector capacities plus an 8KiB conservative reservation for the
    /// fixed, validated 9/6/2-part metadata and four source pins; no raw JSON.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.vertices.capacity() * 32
            + self.indices.capacity() * 4
            + self.rgba.capacity()
            + 8192
    }
    pub fn decode(encoded: &[u8]) -> Result<Self> {
        ensure!(
            encoded.len() <= MAX_ENCODED_BYTES,
            "signal asset encoded cap"
        );
        ensure!(
            hex(sha256(encoded)) == ENCODED_HASH,
            "signal canonical compressed identity"
        );
        let mut bytes = Vec::with_capacity(RAW_BYTES + 1);
        flate2::read::GzDecoder::new(encoded)
            .take((RAW_BYTES + 1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() == RAW_BYTES && hex(sha256(&bytes)) == RAW_HASH,
            "signal canonical source asset identity"
        );
        ensure!(&bytes[..8] == b"SOPSIG01", "signal asset magic");
        let n = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (json, vn, ni, tn) = (n(12), n(16), n(20), n(24));
        ensure!(
            n(8) == 1
                && json <= MAX_METADATA
                && vn <= 16384
                && ni <= 65536
                && tn == ATLAS_BYTES
                && n(28) == 0,
            "signal header domains"
        );
        ensure!(
            64 + json + vn * 32 + ni * 4 + tn == bytes.len()
                && sha256(&bytes[64..]) == bytes[32..64],
            "signal span/checksum"
        );
        let metadata: Provenance = serde_json::from_slice(&bytes[64..64 + json])?;
        ensure!(
            metadata.format == "sop-signal-heads-v1"
                && metadata.three_revision == "187"
                && metadata.parts.len() == 9
                && metadata.materials.len() == 6
                && metadata.atlases.len() == 2,
            "signal schema/part count"
        );
        // LF-normalized input fingerprints of the embedded signal bank.
        let sources = [
            (
                "src/signals.ts",
                "bf5f36e4a13f3add4ec1d42cc83ab7b82ca0ab693774af2444827c28af98409a",
            ),
            (
                "src/signalOptics.ts",
                "fbce1a72ea20e49a18d222d41ccdc7fb5f39742404ea6e08edd74394dad16690",
            ),
            (
                "src/wear.ts",
                "97750cd8dc2ea7afd25940066af2089af3b373dc5e7d4f28b7ff4e5a1bf03b6d",
            ),
            (
                "src/lamps.ts",
                "296f806064d59a4e608b489902a34fdd9fd16a4437890df2bf7996b9fce2e580",
            ),
        ];
        ensure!(
            metadata.source_hashes.len() == sources.len(),
            "signal source pin count"
        );
        for (name, expected) in sources {
            ensure!(
                metadata.source_hashes.get(name).map(String::as_str) == Some(expected),
                "signal source changed: {name}"
            );
        }
        for hash in [&metadata.generator_sha256, &metadata.three_utils_sha256] {
            ensure!(
                hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
                "signal generator/upstream pin"
            );
        }
        ensure!(
            metadata
                .palette_on
                .iter()
                .chain(&metadata.palette_off)
                .all(|c| unit(c)),
            "signal linear palettes"
        );
        let roles = [
            Role::PoleLambert,
            Role::HeadLambert,
            Role::CarBasic,
            Role::PedestrianBasic,
            Role::CarBasic,
            Role::PedestrianBasic,
        ];
        for (i, m) in metadata.materials.iter().enumerate() {
            ensure!(
                m.role == roles[i]
                    && unit(&m.color)
                    && m.opacity == 1.0
                    && !m.transparent
                    && m.side == 0
                    && m.depth_test
                    && m.depth_write
                    && m.tone_mapped,
                "signal material domain"
            );
            ensure!(
                m.model == if i < 2 { Model::Lambert } else { Model::Basic },
                "signal material lighting"
            );
            ensure!(
                m.atlas
                    == match i {
                        4 => Some(Atlas::Car),
                        5 => Some(Atlas::Pedestrian),
                        _ => None,
                    },
                "signal atlas routing"
            );
            ensure!(
                m.hook
                    == match i {
                        0 | 1 => Some(Hook::LampLit),
                        5 => Some(Hook::PedestrianColumns),
                        _ => None,
                    },
                "signal shader hook"
            );
            if let Some(w) = &m.wear {
                ensure!(
                    i < 2
                        && unit(&[w.foot, w.grime, w.streaks, w.dust, w.mottle])
                        && w.world
                        && !w.glass
                        && !w.height_attr,
                    "signal wear domain"
                );
            } else {
                ensure!(i >= 2, "signal missing wear");
            }
        }
        let mut offset = 0;
        for (i, t) in metadata.atlases.iter().enumerate() {
            ensure!(
                t.name
                    == if i == 0 {
                        Atlas::Car
                    } else {
                        Atlas::Pedestrian
                    },
                "signal texture identity"
            );
            ensure!(
                t.offset == offset
                    && t.width == if i == 0 { 128 } else { 256 }
                    && t.height == 128
                    && t.bytes == t.width * t.height * 4,
                "signal texture span"
            );
            ensure!(
                t.color_space.is_empty()
                    && t.mag_filter == 1006
                    && t.min_filter == 1008
                    && t.generate_mipmaps
                    && !t.flip_y
                    && t.wrap_s == 1001
                    && t.wrap_t == 1001
                    && t.format == 1023
                    && t.data_type == 1009
                    && t.unpack_alignment == 1
                    && !t.premultiply_alpha,
                "signal texture sampler/linear domain"
            );
            offset += t.bytes;
        }
        ensure!(offset == tn, "signal texture total");
        let mut vo = 0;
        let mut io = 0;
        for (i, p) in metadata.parts.iter().enumerate() {
            ensure!(
                p.name == PARTS[i]
                    && p.material == [0, 1, 2, 1, 3, 1, 4, 1, 5][i]
                    && p.vertex_offset == vo
                    && p.index_offset == io
                    && p.vertex_count > 0
                    && p.vertex_count <= vn - vo
                    && p.index_count > 0
                    && p.index_count <= ni - io
                    && p.index_count.is_multiple_of(3)
                    && p.groups.len() <= 16,
                "signal part span/material"
            );
            let mut end = 0;
            for (g, group) in p.groups.iter().enumerate() {
                ensure!(
                    group.start == end
                        && group.count <= p.index_count - end
                        && group.count.is_multiple_of(3)
                        && group.material_index == g,
                    "signal authoring groups"
                );
                end += group.count;
            }
            ensure!(
                p.groups.is_empty() || end == p.index_count,
                "signal authoring group coverage"
            );
            vo += p.vertex_count;
            io += p.index_count;
        }
        ensure!(vo == vn && io == ni, "signal complete spans");
        let payload = &bytes[64 + json..];
        let mut vertices = Vec::with_capacity(vn);
        for b in payload[..vn * 32].as_chunks::<32>().0 {
            let f = |i| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
            let v = Vertex {
                position: [f(0), f(4), f(8)],
                normal: [f(12), f(16), f(20)],
                uv: [f(24), f(28)],
            };
            ensure!(
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.uv)
                    .all(|f| f.is_finite())
                    && (0.9..1.1).contains(&v.normal.iter().map(|n| n * n).sum::<f32>()),
                "signal finite geometry/normals"
            );
            vertices.push(v);
        }
        let indices: Vec<u32> = payload[vn * 32..vn * 32 + ni * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect();
        for p in &metadata.parts {
            ensure!(
                indices[p.index_offset..p.index_offset + p.index_count]
                    .iter()
                    .all(|i| (*i as usize) >= p.vertex_offset
                        && (*i as usize) < p.vertex_offset + p.vertex_count),
                "signal mesh-local indexing"
            );
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for v in &vertices[p.vertex_offset..p.vertex_offset + p.vertex_count] {
                for j in 0..3 {
                    bounds[0][j] = bounds[0][j].min(v.position[j]);
                    bounds[1][j] = bounds[1][j].max(v.position[j]);
                }
            }
            ensure!(bounds == p.bounds, "signal bounds differ");
        }
        let rgba = payload[vn * 32 + ni * 4..].to_vec();
        ensure!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255),
            "signal source grayscale opaque optics"
        );
        Ok(Self {
            identity: Identity(Arc::new(())),
            metadata,
            vertices,
            indices,
            rgba,
        })
    }
}
