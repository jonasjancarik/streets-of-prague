//! Actual authored and survey landmark geometry/atlases, independent of render LOD.
//! The same f64 source positions feed the static physics producer; rendering
//! receives indexed f32 attributes and the original embedded JPEG. Survey display
//! normals use the Source up-normal photo-lighting policy; collision uses geometry.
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
pub const PREPARATION_BYTES: usize = 64 * 1024 * 1024;
pub const ATLAS_2K_BYTES: usize = 96 * 1024 * 1024;
/// Measured survey4K child profile; always bounded by actual shared worker remainder.
pub const ATLAS_4K_BYTES: usize = 288 * 1024 * 1024;
/// One cold RGB-to-opaque-RGBA upload batch, prepaid with the owning page.
pub const UPLOAD_SCRATCH_BYTES: usize = 256 * 1024;
pub const MAX_VERTICES: usize = 200_000;
pub const MAX_TRIANGLES: usize = 200_000;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
const _: () = assert!(size_of::<Vertex>() == 32);
/// Positions already exist as authoritative f64 source data. Retain the other
/// immutable display attributes once and downcast positions only at upload.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Attributes {
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
const _: () = assert!(size_of::<Attributes>() == 20);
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
    pub texture: Texture,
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
            budget <= PREPARATION_BYTES,
            "landmark bounded preparation category"
        );
        ensure!(
            bytes.len() <= 16 * 1024 * 1024,
            "custom landmark encoded bound"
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
            ("textures", 64),
            ("images", 64),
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
        let declared = number(&json["buffers"][0]["byteLength"])?;
        let bin = bin.get(..declared).context("landmark declared BIN range")?;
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
            "whole custom landmark single rigid mesh profile"
        );
        let root = number(&roots[0])?;
        let node = &json["nodes"][root];
        ensure!(
            node.get("children").is_none(),
            "custom landmark children need complete preparation"
        );
        let translation = vector(node, "translation", [0.; 3])?;
        let rotation = vector(node, "rotation", [0., 0., 0., 1.])?;
        let scale = vector(node, "scale", [1.; 3])?;
        let world =
            landmark_roofs::multiply(scene, landmark_roofs::compose(translation, rotation, scale));
        let mesh = number(&node["mesh"])?;
        let primitives = json["meshes"][mesh]["primitives"]
            .as_array()
            .context("custom landmark primitives")?;
        ensure!(
            primitives.len() == 1,
            "whole custom landmark single material profile"
        );
        let p = &primitives[0];
        let pos = doc.accessor(number(&p["attributes"]["POSITION"])?)?;
        let normal = if style == Style::Authored {
            Some(doc.accessor(number(&p["attributes"]["NORMAL"])?)?)
        } else {
            ensure!(
                p["attributes"].get("NORMAL").is_none(),
                "actual survey up-normal profile"
            );
            None
        };
        let uv = doc.accessor(number(&p["attributes"]["TEXCOORD_0"])?)?;
        let ix = doc.accessor(number(&p["indices"])?)?;
        ensure!(
            pos.count <= MAX_VERTICES
                && normal.as_ref().is_none_or(|n| pos.count == n.count)
                && pos.count == uv.count
                && ix.count.is_multiple_of(3)
                && ix.count / 3 <= MAX_TRIANGLES,
            "whole custom landmark geometry bounds"
        );
        if let Some(normal) = &normal {
            ensure!(
                normal.json["type"] == "VEC3"
                    && matches!(normal.kind, 5120 | 5122 | 5126)
                    && (normal.kind == 5126 || normal.normalized),
                "authored custom landmark normals"
            );
        }
        ensure!(
            uv.json["type"] == "VEC2"
                && matches!(uv.kind, 5121 | 5123 | 5126)
                && (uv.kind == 5126 || uv.normalized),
            "authored landmark UV"
        );
        ensure!(
            ix.json["type"] == "SCALAR" && matches!(ix.kind, 5121 | 5123 | 5125) && !ix.normalized,
            "authored landmark indices"
        );
        let envelope = crate::roof_surface::RoofSurface::landmark_preparation_bound(ix.count / 3)?
            .checked_add(
                pos.count * size_of::<Attributes>()
                    + pos.count * 24
                    + ix.count * 4
                    + bytes.len() * 2
                    + glb.json.len() * 16,
            )
            .context("landmark cold envelope overflow")?;
        ensure!(
            envelope <= budget,
            "actual full custom landmark cold envelope"
        );
        // The source-qualified preparer validates hierarchy/extensions and exact
        // support bounds AFTER its complete geometry/reference overlap is charged.
        let roofs = LandmarkRoofs::decode(bytes, scene)?;
        let mut positions = Vec::new();
        positions.try_reserve_exact(pos.count)?;
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(pos.count)?;
        let normal_matrix = glam::DMat3::from_mat4(glam::DMat4::from_cols_array(&world))
            .inverse()
            .transpose();
        ensure!(
            normal_matrix.is_finite(),
            "landmark inverse normal transform"
        );
        let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for i in 0..pos.count {
            let position = landmark_roofs::transform(
                world,
                std::array::from_fn(|axis| pos.component(i, axis)),
            );
            let n = normal.as_ref().map_or(glam::DVec3::Y, |normal| {
                normal_matrix
                    * glam::DVec3::from_array(std::array::from_fn(|axis| normal.component(i, axis)))
            });
            let n = n.normalize_or_zero();
            let tex = [uv.component(i, 0), uv.component(i, 1)];
            ensure!(
                position
                    .into_iter()
                    .chain(n.to_array())
                    .chain(tex)
                    .all(f64::is_finite),
                "finite actual landmark attributes"
            );
            for axis in 0..3 {
                bounds[0][axis] = bounds[0][axis].min(position[axis]);
                bounds[1][axis] = bounds[1][axis].max(position[axis]);
            }
            positions.push(position);
            vertices.push(Attributes {
                normal: n.as_vec3().to_array(),
                uv: tex.map(|v| v as f32),
            });
        }
        let mut triangles = Vec::new();
        triangles.try_reserve_exact(ix.count / 3)?;
        for i in 0..ix.count / 3 {
            let t = [
                ix.integer(i * 3)?,
                ix.integer(i * 3 + 1)?,
                ix.integer(i * 3 + 2)?,
            ];
            ensure!(
                t.into_iter().all(|v| v < positions.len()),
                "landmark full index domain"
            );
            triangles.push(t.map(|v| v as u32));
        }
        let material = &json["materials"][number(&p["material"])?];
        let map_info = &material["pbrMetallicRoughness"]["baseColorTexture"];
        ensure!(
            map_info.get("texCoord").is_none_or(|v| v == 0) && map_info.get("extensions").is_none(),
            "actual landmark UV0 texture mapping"
        );
        ensure!(
            material.get("alphaMode").is_none_or(|v| v == "OPAQUE"),
            "opaque custom landmark material"
        );
        let texture = &json["textures"]
            [number(&material["pbrMetallicRoughness"]["baseColorTexture"]["index"])?];
        if let Some(sampler) = texture.get("sampler") {
            let sampler = &json["samplers"][number(sampler)?];
            ensure!(
                sampler.get("magFilter").is_none_or(|v| v == 9729)
                    && sampler.get("minFilter").is_none_or(|v| v == 9987)
                    && sampler.get("wrapS").is_none_or(|v| v == 10497)
                    && sampler.get("wrapT").is_none_or(|v| v == 10497),
                "actual landmark repeat/trilinear sampler"
            );
        }
        let image = &json["images"][number(&texture["source"])?];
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
        let dimensions = jpeg_dimensions(encoded)?;
        ensure!(
            dimensions.into_iter().all(|n| (256..=4096).contains(&n)),
            "actual landmark image dimensions"
        );
        let out = Self {
            name: name.into(),
            file: file.into(),
            style,
            digest: asset_hash::sha256(bytes),
            identity: ModelIdentity(Arc::new(())),
            map: Arc::downgrade(index),
            vertices,
            triangles,
            positions,
            texture: Texture {
                rgb8: None,
                jpeg: encoded.to_vec(),
                size: dimensions,
                digest: asset_hash::sha256(encoded),
            },
            roofs,
            bounds,
            preparation_bytes: envelope,
        };
        ensure!(
            out.retained_bytes() + bytes.len() + glb.json.len() * 16 <= budget,
            "actual custom landmark source/geometry/roof overlap"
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
        })
    }
    /// Decode the actual single-scan baseline, three-component authored atlas.
    /// Geometry/roof preparation has ended. The caller supplies its still-live
    /// input bytes and actual remaining worker credit, not a second permit.
    #[cfg(any(feature = "landmark-assets", feature = "compat"))]
    pub fn decode_atlas(&mut self, held: usize, budget: usize) -> Result<()> {
        ensure!(
            self.texture.rgb8.is_none(),
            "landmark atlas already decoded"
        );
        let rgba = self.texture.rgba_bytes();
        let phase = self.atlas_preparation_bytes(held)?;
        ensure!(
            phase
                <= budget.min(if self.texture.size.into_iter().all(|n| n <= 2048) {
                    ATLAS_2K_BYTES
                } else {
                    ATLAS_4K_BYTES
                }),
            "landmark atlas actual worker envelope"
        );
        let mut reader = image::ImageReader::with_format(
            std::io::Cursor::new(&self.texture.jpeg),
            image::ImageFormat::Jpeg,
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(self.texture.size[0]);
        limits.max_image_height = Some(self.texture.size[1]);
        limits.max_alloc = Some((4 * rgba) as u64);
        reader.limits(limits);
        let decoded = reader.decode().context("authored landmark JPEG")?;
        ensure!(
            [decoded.width(), decoded.height()] == self.texture.size,
            "landmark decoded atlas dimensions"
        );
        ensure!(decoded.color() == image::ColorType::Rgb8, "actual three-channel landmark JPEG output");
        let pixels = decoded.into_rgb8().into_raw();
        ensure!(
            pixels.len() == self.texture.rgb_bytes() && pixels.capacity() <= self.texture.rgb_bytes(),
            "landmark retained atlas allocation"
        );
        self.texture.rgb8 = Some(pixels);
        self.preparation_bytes = self.preparation_bytes.max(phase);
        Ok(())
    }
    pub fn atlas_preparation_bytes(&self, held: usize) -> Result<usize> {
        let rgba = self.texture.rgba_bytes();
        let phase = self
            .retained_bytes()
            .checked_add(held)
            .and_then(|n| n.checked_add(2 * self.texture.jpeg.len()))
            // Pinned image0.25.8/zune-jpeg0.4.21: input copy, baseline
            // component/row scratch, RGB output and simultaneous RGBA output.
            .and_then(|n| n.checked_add(4 * rgba + 64 * 1024))
            .context("landmark atlas preparation overflow")?;
        Ok(phase)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.name.len()
            + self.file.len()
            + self.vertices.capacity() * size_of::<Attributes>()
            + self.positions.capacity() * 24
            + self.triangles.capacity() * 12
            + self.texture.jpeg.capacity()
            + self.texture.rgb8.as_ref().map_or(0, Vec::capacity)
            + self.roofs.retained_bytes()
            - size_of::<LandmarkRoofs>()
            + 2 * size_of::<usize>()
    }
    /// Retained GPU page plus its actual level-zero queue staging overlap.
    /// The four-byte mip uniform remains live through the same submission.
    pub fn upload_bytes(&self) -> usize {
        self.gpu_bytes() + self.texture.rgba_bytes() + 4
    }
    pub fn gpu_bytes(&self) -> usize {
        self.vertices.len() * size_of::<Vertex>()
            + self.triangles.len() * 12
            + self.texture.mip_bytes()
            + 16 // immutable per-model Source style uniform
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
