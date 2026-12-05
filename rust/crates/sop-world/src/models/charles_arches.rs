//! Authentic Source Charles Bridge vault asset; display only, no collider owner.
use super::ModelIdentity;
use crate::{MapIndex, asset_hash};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const FILE: &str = "charles-arches.glb";
pub const MAX_ENCODED: usize = 2 * 1024 * 1024;
pub const PREPARATION_BYTES: usize = 64 * 1024 * 1024;
pub const ATLAS_SIZE: [u32; 2] = [2048, 1024];
pub const SOURCE_SHA256: [u8; 32] = [
    0x31, 0xde, 0xaa, 0x1d, 0xc0, 0xd3, 0x61, 0x80, 0xd4, 0x6e, 0xa2, 0xd6, 0x31, 0xe1, 0x75, 0x96,
    0x0f, 0x3e, 0x77, 0x4c, 0x55, 0x58, 0x78, 0x79, 0x44, 0x83, 0x72, 0x6b, 0xaf, 0x75, 0xf5, 0x0a,
];
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Frame {
    pub root: [f64; 3],
    pub turn: f64,
    pub bounds: [f64; 4],
}
#[path = "../../../../assets/charles-arches-placement.rs"]
mod placement;
impl Frame {
    pub fn from_map(index: &MapIndex) -> Result<Option<Self>> {
        let projection = index.projection()?;
        let first = placement::FIRST_BASE;
        if !projection.contains(first[0], first[1]) {
            return Ok(None);
        }
        let [x, y] = projection.to_local(14.410235, 50.08661)?;
        let east = projection.to_local(14.411235, 50.08661)?;
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in placement::PIER_POINTS {
            let q = projection.to_local(p[0], p[1])?;
            bounds[0] = bounds[0].min(q[0]);
            bounds[1] = bounds[1].min(q[1]);
            bounds[2] = bounds[2].max(q[0]);
            bounds[3] = bounds[3].max(q[1]);
        }
        bounds[0] -= 18.;
        bounds[1] -= 18.;
        bounds[2] += 18.;
        bounds[3] += 18.;
        Ok(Some(Self {
            root: [x, 180. - index.reference(), -y],
            turn: (east[1] - y).atan2(east[0] - x),
            bounds,
        }))
    }
    pub fn wanted(&self, street: bool, eye: [f64; 3]) -> bool {
        let [w, s, e, n] = self.bounds;
        let dx = 0f64.max(w - eye[0]).max(eye[0] - e);
        let dy = 0f64.max(s + eye[2]).max(-eye[2] - n);
        street && dx * dx + dy * dy < 400. * 400.
    }
    pub fn transform(&self, p: [f64; 3]) -> [f64; 3] {
        let (s, c) = self.turn.sin_cos();
        [
            self.root[0] + c * p[0] + s * p[2],
            self.root[1] + p[1],
            self.root[2] - s * p[0] + c * p[2],
        ]
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Part {
    pub first: u32,
    pub count: u32,
    pub bounds: [[f32; 3]; 2],
}
pub struct Prepared {
    identity: ModelIdentity,
    map: Weak<MapIndex>,
    pub frame: Frame,
    pub vertices: Vec<Vertex>,
    pub positions: Vec<[f64; 3]>,
    pub indices: Vec<u32>,
    pub parts: [Part; 4],
    pub jpeg: Vec<u8>,
    pub roughness: f32,
    pub peak_bytes: usize,
}
impl Prepared {
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn same_asset(&self, identity: &ModelIdentity) -> bool {
        self.identity.same_asset(identity)
    }
    pub fn prepare(index: &Arc<MapIndex>, bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_ENCODED && asset_hash::sha256(bytes) == SOURCE_SHA256,
            "actual Charles arches GLB identity"
        );
        ensure!(
            bytes.len() * 16
                + 20079 * (size_of::<Vertex>() + 24)
                + 33243 * 4
                + 633977
                + size_of::<Self>()
                + 32 * 1024
                <= PREPARATION_BYTES,
            "Charles preallocation decode bound"
        );
        let frame =
            Frame::from_map(index)?.context("map does not contain Source Charles Bridge")?;
        let model = gltf::Gltf::from_slice(bytes)?;
        let bin = model.blob.as_deref().context("Charles embedded buffer")?;
        ensure!(
            model.buffers().count() == 1
                && model.nodes().count() == 4
                && model.meshes().count() == 4
                && model.materials().count() == 1
                && model.images().count() == 1,
            "complete Charles four-group bank"
        );
        let material = model.materials().next().unwrap();
        let pbr = material.pbr_metallic_roughness();
        ensure!(
            material.double_sided()
                && material.alpha_mode() == gltf::material::AlphaMode::Opaque
                && pbr.metallic_factor() == 0.
                && pbr.base_color_factor() == [1.; 4]
                && pbr.base_color_texture().is_some(),
            "actual Charles opaque sandstone material"
        );
        ensure!(
            pbr.roughness_factor() == 0.89_f32,
            "actual Charles sandstone roughness"
        );
        let mut vertices = Vec::new();
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        vertices.try_reserve_exact(20079)?;
        positions.try_reserve_exact(20079)?;
        indices.try_reserve_exact(33243)?;
        let mut parts = [Part {
            first: 0,
            count: 0,
            bounds: [[0.; 3]; 2],
        }; 4];
        let (s, c) = frame.turn.sin_cos();
        for (ordinal, node) in model.nodes().enumerate() {
            ensure!(
                node.children().next().is_none()
                    && node.transform().matrix() == glam::Mat4::IDENTITY.to_cols_array_2d(),
                "Charles rigid Source node"
            );
            let mesh = node.mesh().context("Charles vault mesh")?;
            ensure!(
                mesh.primitives().count() == 1,
                "Charles vault material group"
            );
            let primitive = mesh.primitives().next().unwrap();
            ensure!(
                primitive.mode() == gltf::mesh::Mode::Triangles,
                "Charles real triangles"
            );
            let reader = primitive.reader(|buffer| (buffer.index() == 0).then_some(bin));
            let pos = reader.read_positions().context("Charles positions")?;
            let normals = reader.read_normals().context("Charles normals")?;
            let uv = reader.read_tex_coords(0).context("Charles UV")?.into_f32();
            let colors = reader
                .read_colors(0)
                .context("Charles vertex colors")?
                .into_rgba_f32();
            ensure!(
                pos.len() == normals.len() && pos.len() == uv.len() && pos.len() == colors.len(),
                "Charles complete vertex domain"
            );
            let base = vertices.len() as u32;
            let first = indices.len() as u32;
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for (((p, n), uv), color) in pos.zip(normals).zip(uv).zip(colors) {
                let world = frame.transform(p.map(f64::from));
                let normal = [
                    c * n[0] as f64 + s * n[2] as f64,
                    n[1] as f64,
                    -s * n[0] as f64 + c * n[2] as f64,
                ];
                ensure!(
                    world
                        .into_iter()
                        .chain(normal)
                        .chain(uv.map(f64::from))
                        .chain(color.map(f64::from))
                        .all(f64::is_finite),
                    "finite actual Charles attributes"
                );
                ensure!(color[3] == 1., "Charles genuinely opaque vertex alpha");
                let vertex = Vertex {
                    position: world.map(|v| v as f32),
                    normal: normal.map(|v| v as f32),
                    uv,
                    color,
                };
                for a in 0..3 {
                    bounds[0][a] = bounds[0][a].min(vertex.position[a]);
                    bounds[1][a] = bounds[1][a].max(vertex.position[a]);
                }
                positions.push(world);
                vertices.push(vertex);
            }
            for i in reader.read_indices().context("Charles indices")?.into_u32() {
                ensure!(
                    (i as usize) < vertices.len() - base as usize,
                    "Charles actual index range"
                );
                indices.push(base + i);
            }
            parts[ordinal] = Part {
                first,
                count: indices.len() as u32 - first,
                bounds,
            };
        }
        ensure!(
            vertices.len() == 20079 && indices.len() == 33243 && indices.len().is_multiple_of(3),
            "whole actual Charles geometry"
        );
        let image = model.images().next().unwrap();
        let gltf::image::Source::View { view, mime_type } = image.source() else {
            anyhow::bail!("Charles embedded atlas")
        };
        ensure!(mime_type == "image/jpeg", "Charles genuine JPEG atlas");
        let jpeg = bin
            .get(view.offset()..view.offset() + view.length())
            .context("Charles atlas range")?
            .to_vec();
        ensure!(jpeg.len() == 633977, "Charles complete atlas");
        let mut out = Self {
            identity: ModelIdentity(Arc::new(())),
            map: Arc::downgrade(index),
            frame,
            vertices,
            positions,
            indices,
            parts,
            jpeg,
            roughness: pbr.roughness_factor(),
            peak_bytes: 0,
        };
        out.peak_bytes = bytes.len() * 16 + out.retained_bytes() + 32 * 1024;
        ensure!(
            out.peak_bytes <= PREPARATION_BYTES,
            "Charles preallocated decode bound"
        );
        Ok(out)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.positions.capacity() * 24
            + self.indices.capacity() * 4
            + self.jpeg.capacity()
    }
    pub fn texture_bytes(&self) -> usize {
        (0..12)
            .map(|m| ((2048usize >> m).max(1)) * ((1024usize >> m).max(1)) * 4)
            .sum()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.vertices.len() * size_of::<Vertex>() + self.indices.len() * 4 + self.texture_bytes()
    }
}
