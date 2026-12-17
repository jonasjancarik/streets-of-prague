//! Actual authored and survey landmark geometry/atlases, independent of render LOD.
//! The same f64 source positions feed the static physics producer; rendering
//! receives indexed f32 attributes and the original embedded JPEG. Survey display
//! normals use the Source up-normal photo-lighting policy; collision uses geometry.
pub mod upload_budget;
use super::ModelIdentity;
use crate::{
    MapIndex, asset_hash,
    landmark_roofs::{self, Document, LandmarkRoofs},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const PREPARATION_BYTES: usize = 96 * 1024 * 1024;
pub const ATLAS_2K_BYTES: usize = 96 * 1024 * 1024;
/// Measured survey4K child profile; always bounded by actual shared worker remainder.
pub const ATLAS_4K_BYTES: usize = 288 * 1024 * 1024;
/// One cold RGB-to-opaque-RGBA upload batch, prepaid with the owning page.
pub const UPLOAD_SCRATCH_BYTES: usize = 256 * 1024;
pub const MAX_TEXTURES: usize = 8;
pub const DOUBLE_SIDED: u32 = 1 << 31;
/// Original primitive order within each independently visible section.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Primitive {
    pub first_triangle: u32,
    pub triangles: u32,
    pub texture: u32,
    pub material: u32,
}

// customLandmark.splitTube partitions only the indexed picture. Authored
// roof, collision and walking geometry have already been decoded separately.
const FRONT: u32 = 1 << 16;
const TUBE: u32 = 2 << 16;
const END: u32 = 3 << 16;
impl Primitive {
    pub fn portal_front(&self) -> bool {
        self.material & END == FRONT
    }
    pub fn visible_side(&self, street: bool, inside: bool) -> Option<bool> {
        match self.material & END {
            FRONT => Some(inside),
            TUBE => (!inside).then_some(false),
            END => (!street).then_some(inside),
            _ => Some(self.double_sided()),
        }
    }
}
fn split_tube(
    triangles: &mut [[u32; 3]],
    parts: &mut Vec<Primitive>,
    depth: impl Fn([u32; 3]) -> f64,
) -> Result<()> {
    let original = parts.pop().context("portal mesh")?;
    ensure!(
        parts.is_empty() && original.first_triangle == 0,
        "portal indexed primitive"
    );
    let deepest = triangles
        .iter()
        .copied()
        .map(&depth)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut sorted = Vec::new();
    sorted.try_reserve_exact(triangles.len())?;
    for group in [FRONT, TUBE, END] {
        let start = sorted.len();
        for &face in triangles.iter() {
            let z = depth(face);
            let section = if -z < -0.6 {
                if z > deepest - 0.1 { END } else { TUBE }
            } else {
                FRONT
            };
            if section == group {
                sorted.push(face);
            }
        }
        ensure!(sorted.len() > start, "missing portal section");
        parts.push(Primitive {
            first_triangle: start as u32,
            triangles: (sorted.len() - start) as u32,
            texture: original.texture,
            material: original.material | group,
        });
    }
    triangles.copy_from_slice(&sorted);
    Ok(())
}

impl Primitive {
    pub fn double_sided(&self) -> bool {
        self.material & DOUBLE_SIDED != 0
    }
    pub fn material_id(&self) -> u32 {
        self.material & 255
    }
    pub fn opacity(&self) -> u32 {
        100 - ((self.material >> 8) & 127)
    }
}
const _: () = assert!(size_of::<Primitive>() == 16);
pub const MAX_VERTICES: usize = 360_000;
pub const MAX_TRIANGLES: usize = 200_000;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub finish: [i16; 4],
}
const _: () = assert!(size_of::<Vertex>() == 40);
/// Positions already exist as authoritative f64 source data. Retain the other
/// immutable display attributes once and downcast positions only at upload.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Attributes {
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub finish: [i16; 4],
}
const _: () = assert!(size_of::<Attributes>() == 28);
pub struct Texture {
    pub jpeg: Vec<u8>,
    /// Cold, portable atlas decoding. Geometry-only preparation is insufficient
    /// for visual admission. Retain lossless RGB8; upload supplies opaque alpha.
    /// The original JPEG remains the provenance source.
    pub rgb8: Option<Vec<u8>>,
    pub size: [u32; 2],
    pub digest: [u8; 32],
}
impl Texture {
    pub fn rgb_bytes(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize * 3
    }
    pub fn rgba_bytes(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize * 4
    }
    pub fn mip_bytes(&self) -> usize {
        let [mut w, mut h] = self.size;
        let mut bytes = 0;
        loop {
            bytes += w as usize * h as usize * 4;
            if w == 1 && h == 1 {
                return bytes;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
    }
}
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Authored = 0,
    SurveyPlain = 1,
    SurveyRoof = 2,
}
pub struct Prepared {
    pub name: Box<str>,
    pub file: Box<str>,
    pub style: Style,
    pub digest: [u8; 32],
    pub identity: ModelIdentity,
    map: Weak<MapIndex>,
    pub vertices: Vec<Attributes>,
    pub triangles: Vec<[u32; 3]>,
    /// Authored positions transformed before display downcast. Renderer meshes
    /// never become physical input.
    pub positions: Vec<[f64; 3]>,
    pub textures: Vec<Texture>,
    pub primitives: Vec<Primitive>,
    pub(crate) floor: Option<Box<crate::landmark_sites::Floor>>,
    pub dial: Option<Box<Dial>>,
    pub roofs: LandmarkRoofs,
    pub bounds: [[f64; 3]; 2],
    pub preparation_bytes: usize,
}
impl Prepared {
    pub fn custom(index: &Arc<MapIndex>, name: &str, bytes: &[u8]) -> Result<Self> {
        Self::custom_with_budget(index, name, bytes, PREPARATION_BYTES)
    }
    pub fn custom_with_budget(
        index: &Arc<MapIndex>,
        name: &str,
        bytes: &[u8],
        budget: usize,
    ) -> Result<Self> {
        let (file, scene) =
            landmark_roofs::custom_placement(name, &index.projection()?, index.reference())?
                .context("no actual custom landmark override")?;
        Self::prepare_profile(index, name, file, scene, Style::Authored, bytes, budget)
    }
    pub fn survey_with_budget(
        index: &Arc<MapIndex>,
        entry: &crate::tile_sources::LandmarkEntry,
        bytes: &[u8],
        budget: usize,
    ) -> Result<Self> {
        ensure!(
            landmark_roofs::custom_placement(&entry.name, &index.projection()?, index.reference())?
                .is_none(),
            "survey must preserve actual custom override"
        );
        let file = entry
            .file
            .as_deref()
            .context("actual survey landmark asset missing")?;
        crate::validate_path(file)?;
        Self::prepare_profile(
            index,
            &entry.name,
            file,
            landmark_roofs::IDENTITY,
            if entry.plain {
                Style::SurveyPlain
            } else {
                Style::SurveyRoof
            },
            bytes,
            budget,
        )
    }
    fn prepare_profile(
        index: &Arc<MapIndex>,
        name: &str,
        file: &str,
        scene: landmark_roofs::Matrix,
        style: Style,
        bytes: &[u8],
        budget: usize,
    ) -> Result<Self> {
        ensure!(
            budget <= PREPARATION_BYTES && bytes.len() <= 16 * 1024 * 1024,
            "landmark bounded preparation category"
        );
        let glb = gltf::binary::Glb::from_slice(bytes)?;
        ensure!(
            glb.json.len() <= 4 * 1024 * 1024 && bytes.len() + glb.json.len() * 16 <= budget,
            "landmark JSON/source decode envelope"
        );
        let json: Value = serde_json::from_slice(&glb.json)?;
        ensure!(json["asset"]["version"] == "2.0", "landmark glTF version");
        for (key, cap) in [
            ("buffers", 1),
            ("bufferViews", 4096),
            ("accessors", 8192),
            ("nodes", 4096),
            ("meshes", 4096),
            ("scenes", 128),
            ("materials", 64),
            ("textures", MAX_TEXTURES),
            ("images", MAX_TEXTURES),
        ] {
            ensure!(
                json[key]
                    .as_array()
                    .is_some_and(|v| !v.is_empty() && v.len() <= cap),
                "landmark bounded {key}"
            );
        }
        ensure!(
            json["buffers"].as_array().unwrap().len() == 1
                && json["buffers"][0].get("uri").is_none(),
            "single actual embedded landmark buffer"
        );
        let bin = glb.bin.as_deref().context("landmark embedded BIN")?;
        let bin = bin
            .get(..number(&json["buffers"][0]["byteLength"])?)
            .context("landmark declared BIN range")?;
        let doc = Document { json: &json, bin };
        let selected = json.get("scene").and_then(Value::as_u64).unwrap_or(0) as usize;
        if style != Style::Authored {
            ensure!(
                json["scenes"][selected]["extras"]["landmarkColourVersion"] == 1,
                "actual prewarmed survey colour version"
            );
        }
        let roots = json["scenes"][selected]["nodes"]
            .as_array()
            .context("landmark selected roots")?;
        ensure!(
            roots.len() == 1 && json["nodes"].as_array().is_some_and(|a| a.len() == 1),
            "whole landmark single rigid mesh profile"
        );
        let node = &json["nodes"][number(&roots[0])?];
        ensure!(
            node.get("children").is_none() && node.get("matrix").is_none(),
            "landmark actual rigid TRS profile"
        );
        let world = landmark_roofs::multiply(
            scene,
            landmark_roofs::compose(
                vector(node, "translation", [0.; 3])?,
                vector(node, "rotation", [0., 0., 0., 1.])?,
                vector(node, "scale", [1.; 3])?,
            ),
        );
        let pieces = json["meshes"][number(&node["mesh"])?]["primitives"]
            .as_array()
            .context("landmark primitives")?;
        ensure!(
            !pieces.is_empty() && pieces.len() <= MAX_TEXTURES,
            "whole landmark bounded material profile"
        );
        let finish = json["meshes"][0]["extras"]
            .get("finishView")
            .map(|v| -> Result<&[u8]> {
                let view = &json["bufferViews"][number(v)?];
                ensure!(number(&view["buffer"])? == 0, "landmark finish buffer");
                let offset = view.get("byteOffset").map(number).transpose()?.unwrap_or(0);
                let len = number(&view["byteLength"])?;
                bin.get(offset..offset.checked_add(len).context("finish length")?)
                    .context("landmark finish view")
            })
            .transpose()?;
        let scale = vector(node, "scale", [1.; 3])?[0] * 64.;
        let glass = crate::landmark_sites::model(name).and_then(|m| m.glass.as_ref());
        let mut total_v = 0usize;
        let mut total_t = 0usize;
        for p in pieces {
            ensure!(
                p.get("mode").is_none_or(|v| v == 4),
                "landmark actual TRIANGLES primitive"
            );
            let pos = doc.accessor(number(&p["attributes"]["POSITION"])?)?;
            let count = p
                .get("indices")
                .map(number)
                .transpose()?
                .map(|i| doc.accessor(i).map(|a| a.count))
                .transpose()?
                .unwrap_or(pos.count);
            ensure!(
                count > 0 && count.is_multiple_of(3),
                "whole landmark triangle count"
            );
            total_v = total_v
                .checked_add(pos.count)
                .context("landmark vertex count overflow")?;
            total_t = total_t
                .checked_add(count / 3)
                .context("landmark triangle count overflow")?;
        }
        ensure!(
            total_v <= MAX_VERTICES && total_t <= MAX_TRIANGLES,
            "whole landmark geometry bounds"
        );
        let portal = name == "zizkov-portal";
        let ranges = if portal { 3 } else { pieces.len() };
        let envelope = crate::roof_surface::RoofSurface::landmark_preparation_bound(total_t)?
            .checked_add(
                total_v * (size_of::<Attributes>() + 24)
                    + total_t * 12
                    + ranges * size_of::<Primitive>()
                    + usize::from(portal) * total_t * 12
                    + MAX_TEXTURES * size_of::<Texture>()
                    + bytes.len() * 2
                    + glb.json.len() * 16,
            )
            .context("landmark cold envelope overflow")?;
        ensure!(envelope <= budget, "actual full landmark cold envelope");
        let roofs = LandmarkRoofs::decode(bytes, scene)?;
        let normal_matrix = glam::DMat3::from_mat4(glam::DMat4::from_cols_array(&world))
            .inverse()
            .transpose();
        ensure!(
            normal_matrix.is_finite(),
            "landmark inverse normal transform"
        );
        let (mut positions, mut vertices, mut triangles, mut primitives, mut textures) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        positions.try_reserve_exact(total_v)?;
        vertices.try_reserve_exact(total_v)?;
        triangles.try_reserve_exact(total_t)?;
        primitives.try_reserve_exact(ranges)?;
        textures.try_reserve_exact(json["images"].as_array().unwrap().len())?;
        let mut image_ids = Vec::new();
        image_ids.try_reserve_exact(MAX_TEXTURES)?;
        let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for p in pieces {
            let pos = doc.accessor(number(&p["attributes"]["POSITION"])?)?;
            let uv = doc.accessor(number(&p["attributes"]["TEXCOORD_0"])?)?;
            let normal = if style == Style::Authored {
                Some(doc.accessor(number(&p["attributes"]["NORMAL"])?)?)
            } else {
                ensure!(
                    p["attributes"].get("NORMAL").is_none(),
                    "actual survey up-normal profile"
                );
                None
            };
            ensure!(
                pos.count == uv.count && normal.as_ref().is_none_or(|n| n.count == pos.count),
                "landmark complete attribute domain"
            );
            if let Some(n) = &normal {
                ensure!(
                    n.json["type"] == "VEC3"
                        && matches!(n.kind, 5120 | 5122 | 5126)
                        && (n.kind == 5126 || n.normalized),
                    "authored landmark normals"
                );
            }
            ensure!(
                uv.json["type"] == "VEC2"
                    && matches!(uv.kind, 5121 | 5123 | 5126)
                    && (uv.kind == 5126 || uv.normalized),
                "landmark UV"
            );
            let base = positions.len();
            for i in 0..pos.count {
                let point = landmark_roofs::transform(
                    world,
                    std::array::from_fn(|axis| pos.component(i, axis)),
                );
                let n = normal
                    .as_ref()
                    .map_or(glam::DVec3::Y, |n| {
                        normal_matrix
                            * glam::DVec3::from_array(std::array::from_fn(|axis| {
                                n.component(i, axis)
                            }))
                    })
                    .normalize_or_zero();
                let tex = [uv.component(i, 0), uv.component(i, 1)];
                ensure!(
                    point
                        .into_iter()
                        .chain(n.to_array())
                        .chain(tex)
                        .all(f64::is_finite),
                    "finite actual landmark attributes"
                );
                for axis in 0..3 {
                    bounds[0][axis] = bounds[0][axis].min(point[axis]);
                    bounds[1][axis] = bounds[1][axis].max(point[axis]);
                }
                positions.push(point);
                vertices.push(Attributes {
                    normal: n.as_vec3().to_array(),
                    uv: tex.map(|v| v as f32),
                    finish: {
                        let mut data = if let (Some(data), Some(n)) =
                            (finish.filter(|d| d.len() == pos.count), normal.as_ref())
                        {
                            let [x, y, z] = std::array::from_fn(|k| pos.component(i, k));
                            let [nx, ny, nz] = std::array::from_fn(|k| n.component(i, k));
                            let (u, v) = if ny.abs() > 0.8 {
                                (x, -z)
                            } else {
                                ((nz * x - nx * z) / nx.hypot(nz), y)
                            };
                            let pack = |f: f64| (f * scale + 0.5).floor() as i64 as i16;
                            [
                                pack(u),
                                pack(v),
                                i16::from(data[i] >> 5) * 4096,
                                i16::from(data[i] & 31) * 1024,
                            ]
                        } else {
                            [0; 4]
                        };
                        // Use the unused low bits of the two integer finish channels.
                        if let Some(glass) = glass {
                            let [strength, street] = glass.classify(tex);
                            data[2] |= strength;
                            data[3] |= street;
                        }
                        data
                    },
                });
            }
            let ix = p
                .get("indices")
                .map(number)
                .transpose()?
                .map(|i| doc.accessor(i))
                .transpose()?;
            if let Some(ix) = &ix {
                ensure!(
                    ix.json["type"] == "SCALAR"
                        && matches!(ix.kind, 5121 | 5123 | 5125)
                        && !ix.normalized,
                    "landmark ordinary index profile"
                );
            }
            let count = ix.as_ref().map_or(pos.count, |i| i.count);
            let first = triangles.len();
            for at in 0..count / 3 {
                let mut t = [0; 3];
                for (v, out) in t.iter_mut().enumerate() {
                    let i = ix
                        .as_ref()
                        .map_or(Ok(at * 3 + v), |ix| ix.integer(at * 3 + v))?;
                    ensure!(i < pos.count, "landmark full index domain");
                    *out = (base + i) as u32;
                }
                triangles.push(t);
            }
            let material_id = number(&p["material"])?;
            let material = &json["materials"][material_id];
            let factors = &material["pbrMetallicRoughness"];
            let [r, g, b, a] = vector(factors, "baseColorFactor", [1.; 4])?;
            let blend = style == Style::Authored && material["alphaMode"] == "BLEND";
            ensure!(
                [r, g, b] == [1.; 3]
                    && ((blend && a > 0. && a < 1.)
                        || (a == 1. && material.get("alphaMode").is_none_or(|v| v == "OPAQUE"))),
                "landmark white atlas factor"
            );
            let transparency = ((1. - a) * 100.).round() as u32;
            let map = &factors["baseColorTexture"];
            ensure!(
                map.get("texCoord").is_none_or(|v| v == 0) && map.get("extensions").is_none(),
                "actual landmark UV0 texture mapping"
            );
            let source_texture = &json["textures"][number(&map["index"])?];
            if let Some(sampler) = source_texture.get("sampler") {
                let sampler = &json["samplers"][number(sampler)?];
                ensure!(
                    sampler.get("magFilter").is_none_or(|v| v == 9729)
                        && sampler.get("minFilter").is_none_or(|v| v == 9987)
                        && sampler.get("wrapS").is_none_or(|v| v == 10497)
                        && sampler.get("wrapT").is_none_or(|v| v == 10497),
                    "actual landmark repeat/trilinear sampler"
                );
            }
            let image_id = number(&source_texture["source"])?;
            let texture = if let Some(at) = image_ids.iter().position(|&i| i == image_id) {
                at
            } else {
                ensure!(textures.len() < MAX_TEXTURES, "whole landmark texture bank");
                let image = &json["images"][image_id];
                ensure!(
                    image["mimeType"] == "image/jpeg" && image.get("uri").is_none(),
                    "actual embedded landmark JPEG"
                );
                let view = &json["bufferViews"][number(&image["bufferView"])?];
                ensure!(number(&view["buffer"])? == 0, "landmark image buffer");
                let offset = view.get("byteOffset").map(number).transpose()?.unwrap_or(0);
                let length = number(&view["byteLength"])?;
                let encoded = bin
                    .get(
                        offset
                            ..offset
                                .checked_add(length)
                                .context("landmark image overflow")?,
                    )
                    .context("landmark image view")?;
                let size = jpeg_dimensions(encoded)?;
                ensure!(
                    size.into_iter().all(|n| (256..=4096).contains(&n)),
                    "actual landmark image dimensions"
                );
                let at = textures.len();
                textures.push(Texture {
                    jpeg: encoded.to_vec(),
                    rgb8: None,
                    size,
                    digest: asset_hash::sha256(encoded),
                });
                image_ids.push(image_id);
                at
            };
            let side = material["doubleSided"].as_bool().unwrap_or(false);
            let material =
                material_id as u32 | transparency << 8 | if side { DOUBLE_SIDED } else { 0 };
            primitives.push(Primitive {
                first_triangle: first as u32,
                triangles: (triangles.len() - first) as u32,
                texture: texture as u32,
                material,
            });
        }
        if portal {
            let pos = doc.accessor(number(&pieces[0]["attributes"]["POSITION"])?)?;
            let scale = vector(node, "scale", [1.; 3])?[2];
            split_tube(&mut triangles, &mut primitives, |face| {
                face.into_iter()
                    .map(|i| pos.component(i as usize, 2))
                    .sum::<f64>()
                    / 3.
                    * scale
            })?;
        }
        let out = Self {
            name: name.into(),
            file: file.into(),
            style,
            digest: asset_hash::sha256(bytes),
            identity: ModelIdentity(Arc::new(())),
            map: Arc::downgrade(index),
            vertices,
            triangles,
            dial: Dial::decode(node, world, scale / 64., &positions)?,
            positions,
            textures,
            primitives,
            floor: if style == Style::Authored {
                crate::landmark_sites::Floor::decode(name, node, scene)?
            } else {
                None
            },
            roofs,
            bounds,
            preparation_bytes: envelope,
        };
        ensure!(
            out.retained_bytes() + bytes.len() + glb.json.len() * 16 <= budget,
            "actual landmark source/geometry/roof overlap"
        );
        Ok(out)
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.map.ptr_eq(&Arc::downgrade(index)) && self.map.strong_count() > 0
    }
    pub fn display_vertex(&self, at: usize) -> Option<Vertex> {
        let attributes = self.vertices.get(at)?;
        Some(Vertex {
            position: self.positions.get(at)?.map(|v| v as f32),
            normal: attributes.normal,
            uv: attributes.uv,
            finish: attributes.finish,
        })
    }
    /// Sequential real JPEG decode, charging all earlier retained images.
    #[cfg(any(feature = "landmark-assets", feature = "compat"))]
    pub fn decode_atlas(&mut self, held: usize, budget: usize) -> Result<()> {
        ensure!(
            !self.textures.is_empty() && self.textures.iter().all(|t| t.rgb8.is_none()),
            "landmark atlas bank already decoded"
        );
        for at in 0..self.textures.len() {
            let phase = self.atlas_phase(held, at)?;
            let t = &mut self.textures[at];
            let rgba = t.rgba_bytes();
            ensure!(
                phase
                    <= budget.min(if t.size.into_iter().all(|n| n <= 2048) {
                        ATLAS_2K_BYTES
                    } else {
                        ATLAS_4K_BYTES
                    }),
                "landmark atlas actual worker envelope"
            );
            let mut reader = image::ImageReader::with_format(
                std::io::Cursor::new(&t.jpeg),
                image::ImageFormat::Jpeg,
            );
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(t.size[0]);
            limits.max_image_height = Some(t.size[1]);
            limits.max_alloc = Some((4 * rgba) as u64);
            reader.limits(limits);
            let decoded = reader.decode().context("actual landmark JPEG")?;
            ensure!(
                [decoded.width(), decoded.height()] == t.size
                    && decoded.color() == image::ColorType::Rgb8,
                "actual three-channel landmark JPEG output"
            );
            let pixels = decoded.into_rgb8().into_raw();
            ensure!(
                pixels.len() == t.rgb_bytes() && pixels.capacity() <= t.rgb_bytes(),
                "landmark retained RGB8 allocation"
            );
            t.rgb8 = Some(pixels);
            self.preparation_bytes = self.preparation_bytes.max(phase);
        }
        Ok(())
    }
    fn atlas_phase(&self, held: usize, at: usize) -> Result<usize> {
        let t = self
            .textures
            .get(at)
            .context("landmark actual atlas ordinal")?;
        self.retained_bytes()
            .checked_add(held)
            .and_then(|n| n.checked_add(2 * t.jpeg.len()))
            .and_then(|n| n.checked_add(4 * t.rgba_bytes() + 64 * 1024))
            .context("landmark atlas preparation overflow")
    }
    pub fn atlas_preparation_bytes(&self, held: usize) -> Result<usize> {
        ensure!(!self.textures.is_empty(), "landmark atlas bank absent");
        (0..self.textures.len()).try_fold(0, |peak, i| Ok(peak.max(self.atlas_phase(held, i)?)))
    }
    pub fn atlases_ready(&self) -> bool {
        !self.textures.is_empty()
            && self.textures.len() <= MAX_TEXTURES
            && self
                .textures
                .iter()
                .all(|t| t.rgb8.as_ref().is_some_and(|p| p.len() == t.rgb_bytes()))
    }
    pub fn texture_double_sided(&self, at: usize) -> bool {
        self.primitives
            .iter()
            .find(|p| p.texture as usize == at)
            .is_some_and(Primitive::double_sided)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.name.len()
            + self.file.len()
            + self.vertices.capacity() * size_of::<Attributes>()
            + self.positions.capacity() * 24
            + self.triangles.capacity() * 12
            + self.primitives.capacity() * size_of::<Primitive>()
            + self.textures.capacity() * size_of::<Texture>()
            + self
                .textures
                .iter()
                .map(|t| t.jpeg.capacity() + t.rgb8.as_ref().map_or(0, Vec::capacity))
                .sum::<usize>()
            + usize::from(self.dial.is_some()) * size_of::<Dial>()
            + self.floor.as_ref().map_or(0, |f| f.bytes())
            + self.roofs.retained_bytes()
            - size_of::<LandmarkRoofs>()
            + 2 * size_of::<usize>()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.vertices.len() * size_of::<Vertex>()
            + self.triangles.len() * 12
            + self.textures.iter().map(Texture::mip_bytes).sum::<usize>()
            + self.textures.len() * 16
    }
    /// Cumulative upload work: retained allocations, every level0 copy, mip uniform.
    pub fn upload_bytes(&self) -> usize {
        self.gpu_bytes()
            + self.textures.iter().map(Texture::rgba_bytes).sum::<usize>()
            + upload_budget::MIP_UNIFORM_BYTES
    }
    /// All retained resources plus the maximum actually outstanding stripe.
    pub fn bounded_upload_bytes(&self) -> Result<usize> {
        upload_budget::admission_bytes(self.gpu_bytes(), self.textures.iter().map(|t| t.size))
            .context("landmark bounded aligned stripe invoice")
    }
}

fn number(v: &Value) -> Result<usize> {
    usize::try_from(v.as_u64().context("landmark integer")?).context("landmark integer overflow")
}
fn vector<const N: usize>(v: &Value, name: &str, default: [f64; N]) -> Result<[f64; N]> {
    let Some(v) = v.get(name) else {
        return Ok(default);
    };
    let a = v.as_array().context("landmark vector")?;
    ensure!(a.len() == N, "landmark vector size");
    let mut out = default;
    for (i, v) in a.iter().enumerate() {
        out[i] = v
            .as_f64()
            .filter(|v| v.is_finite())
            .context("finite landmark vector")?;
    }
    Ok(out)
}
fn jpeg_dimensions(bytes: &[u8]) -> Result<[u32; 2]> {
    ensure!(
        bytes.starts_with(&[255, 216]),
        "actual landmark JPEG header"
    );
    let mut at = 2;
    while at + 4 <= bytes.len() {
        ensure!(bytes[at] == 255, "landmark JPEG marker");
        while bytes.get(at) == Some(&255) {
            at += 1;
        }
        let marker = *bytes.get(at).context("landmark JPEG marker end")?;
        at += 1;
        if marker == 0xd8 || marker == 0xd9 {
            continue;
        }
        let size = u16::from_be_bytes(
            bytes
                .get(at..at + 2)
                .context("landmark JPEG segment")?
                .try_into()?,
        ) as usize;
        ensure!(
            size >= 2 && at + size <= bytes.len(),
            "landmark JPEG segment range"
        );
        if matches!(marker, 0xc0..=0xc3) {
            ensure!(
                marker == 0xc0
                    && size == 17
                    && bytes[at + 2] == 8
                    && bytes[at + 7] == 3
                    && matches!(
                        [bytes[at + 9], bytes[at + 12], bytes[at + 15]],
                        [17, 17, 17] | [34, 17, 17]
                    ),
                "baseline8bit RGB444/420 landmark JPEG profile"
            );
            return Ok([
                u32::from(u16::from_be_bytes(bytes[at + 5..at + 7].try_into()?)),
                u32::from(u16::from_be_bytes(bytes[at + 3..at + 5].try_into()?)),
            ]);
        }
        at += size;
    }
    anyhow::bail!("landmark JPEG frame missing")
}
#[derive(serde::Deserialize)]
struct Hand {
    first: usize,
    count: usize,
    period: f64,
    pivot: [f64; 3],
    right: [f64; 2],
}
pub struct Dial {
    hands: [Hand; 8],
    matrix: landmark_roofs::Matrix,
    scale: f64,
    offsets: [[f64; 2]; 64],
}
impl Dial {
    fn decode(
        node: &Value,
        matrix: landmark_roofs::Matrix,
        scale: f64,
        positions: &[[f64; 3]],
    ) -> Result<Option<Box<Self>>> {
        let Some(rows) = node["extras"].get("clockHands") else {
            return Ok(None);
        };
        let hands: [Hand; 8] = serde::Deserialize::deserialize(rows)?;
        let mut offsets = [[0.; 2]; 64];
        let inv = glam::DMat4::from_cols_array(&matrix).inverse();
        for (i, h) in hands.iter().enumerate() {
            ensure!(
                scale > 0.
                    && h.count == 8
                    && h.first
                        == positions
                            .len()
                            .checked_sub(64 - i * 8)
                            .context("clock hand suffix")?
                    && matches!(h.period, 60. | 720.),
                "Jindrisska dial ranges"
            );
            let [x, y, z] = h.pivot.map(|v| v / scale);
            let [dx, dz] = h.right;
            for j in 0..8 {
                let [a, b, c] = inv
                    .transform_point3(glam::DVec3::from_array(positions[h.first + j]))
                    .to_array();
                offsets[i * 8 + j] = [(a - x) * dx + (c - z) * dz, b - y];
            }
        }
        Ok(Some(Box::new(Self {
            hands,
            matrix,
            scale,
            offsets,
        })))
    }
    pub fn vertices(&self, model: &Prepared, minute: u32) -> (usize, [Vertex; 64]) {
        let first = self.hands[0].first;
        let result = std::array::from_fn(|i| {
            let h = &self.hands[i / 8];
            let (s, c) = (f64::from(minute) * std::f64::consts::TAU / h.period).sin_cos();
            let [u, v] = self.offsets[i];
            let across = c * u + s * v;
            let [x, y, z] = h.pivot.map(|p| p / self.scale);
            let [dx, dz] = h.right;
            let local = [x + dx * across, y - s * u + c * v, z + dz * across]
                .map(|p| (p * 32767. + 0.5).floor() / 32767.);
            let mut vert = model
                .display_vertex(first + i)
                .expect("validated dial hand suffix");
            vert.position = landmark_roofs::transform(self.matrix, local).map(|p| p as f32);
            vert
        });
        (first, result)
    }
}

#[cfg(test)]
mod portal_tests {
    use super::*;
    #[test]
    fn actual_zizkov_portal_keeps_the_lining_open_from_street_level() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let index = Arc::new(MapIndex::decode(&std::fs::read(
            root.join("data/praha_now/index.json"),
        )?)?);
        let mesh = Prepared::custom(
            &index,
            "zizkov-portal",
            &std::fs::read(root.join("zizkov-portal.glb"))?,
        )?;
        // splitTube on the authored 5,101 vertex mesh at scale 104.
        assert_eq!(
            mesh.primitives
                .iter()
                .map(|p| p.triangles)
                .collect::<Vec<_>>(),
            [1910, 1080, 25]
        );
        let visible = |street, inside| {
            mesh.primitives
                .iter()
                .map(|p| p.visible_side(street, inside))
                .collect::<Vec<_>>()
        };
        assert_eq!(visible(false, false), [Some(false); 3]);
        assert_eq!(visible(true, false), [Some(false), Some(false), None]);
        assert_eq!(visible(true, true), [Some(true), None, None]);
        Ok(())
    }
}
