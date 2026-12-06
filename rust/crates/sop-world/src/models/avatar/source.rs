use super::texture::{MAX_AVATAR_TEXTURE_BYTES, Texture, TextureInfo, TextureSpace};
use crate::models::{ActorVertex, ModelIdentity, decoder};
use anyhow::{Context, Result, bail, ensure};
use glam::{DMat4, DQuat, DVec3};
use serde_json::Value;
use std::{collections::BTreeSet, ops::Range, sync::Arc};
pub const JOINTS: usize = 80;
pub const CATALOGUE: [&str; 14] = [
    "female-adult-01",
    "female-adult-03",
    "female-adult-05",
    "female-adult-08",
    "female-adult-11",
    "female-adult-14",
    "business-female-02",
    "male-adult-01",
    "male-adult-04",
    "male-adult-07",
    "male-adult-10",
    "male-adult-13",
    "male-adult-17",
    "business-male-03",
];
const PREFIXES: [&str; 14] = [
    "f001", "f003", "f005", "f008", "f011", "f017", "f015", "m002", "m006", "m013", "m024", "m010",
    "m022", "m020",
];
const MAX_GEOMETRY_BYTES: usize = 8 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvatarChoice(u8);
impl AvatarChoice {
    pub fn new(index: u8) -> Result<Self> {
        ensure!(
            (index as usize) < CATALOGUE.len(),
            "invalid source avatar catalogue index"
        );
        Ok(Self(index))
    }
    pub fn from_seed(seed: u32) -> Self {
        Self((seed % CATALOGUE.len() as u32) as u8)
    }
    pub fn index(self) -> usize {
        self.0 as usize
    }
    pub fn id(self) -> &'static str {
        CATALOGUE[self.index()]
    }
    pub fn female(self) -> bool {
        self.0 < 7
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct AvatarSurfaceVertex {
    pub uv: [f32; 2],
    pub alpha: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AvatarAlpha {
    Opaque,
    Mask(f32),
}
#[derive(Clone)]
pub struct AvatarMaterial {
    pub name: String,
    pub base_color: [f32; 4],
    pub roughness: f32,
    pub metallic: f32,
    pub normal_scale: [f32; 2],
    pub alpha: AvatarAlpha,
    pub color_image: usize,
    pub normal_image: Option<usize>,
    pub double_sided: bool,
}
#[derive(Clone)]
pub struct AvatarDraw {
    pub vertices: Range<usize>,
    pub indices: Range<u32>,
    pub material: usize,
    pub vertex_colors: bool,
}
#[derive(Clone, Copy)]
pub struct AvatarLocal {
    pub translation: [f64; 3],
    pub rotation: [f64; 4],
    pub scale: [f64; 3],
}
impl AvatarLocal {
    pub fn matrix(self) -> DMat4 {
        DMat4::from_scale_rotation_translation(
            DVec3::from_array(self.scale),
            DQuat::from_array(self.rotation),
            DVec3::from_array(self.translation),
        )
    }
}
#[derive(Clone)]
pub struct AvatarNode {
    pub name: String,
    pub parent: Option<usize>,
    pub local: AvatarLocal,
}
#[derive(Clone)]
pub struct AvatarRig {
    pub nodes: Vec<AvatarNode>,
    pub order: Vec<usize>,
    pub joints: [usize; JOINTS],
    pub inverse: [DMat4; JOINTS],
    pub root: usize,
    pub mesh: usize,
}
impl AvatarRig {
    pub fn rest_globals(&self) -> Vec<DMat4> {
        let mut result = vec![DMat4::IDENTITY; self.nodes.len()];
        for &i in &self.order {
            let n = &self.nodes[i];
            result[i] = n
                .parent
                .map_or(n.local.matrix(), |p| result[p] * n.local.matrix());
        }
        result
    }
}
#[derive(Clone)]
pub struct AvatarImage {
    pub name: String,
    pub encoded: Vec<u8>,
    pub info: TextureInfo,
}
/// Geometry/skin/material source preparation only. It cannot activate a renderer:
/// clips, retained evaluation and complete GPU material readiness are later gates.
#[derive(Clone)]
pub struct AvatarSource {
    pub choice: AvatarChoice,
    pub vertices: Vec<ActorVertex>,
    pub surface: Vec<AvatarSurfaceVertex>,
    pub indices: Vec<u32>,
    pub draws: Vec<AvatarDraw>,
    pub materials: Vec<AvatarMaterial>,
    pub rig: AvatarRig,
    pub images: Vec<AvatarImage>,
    pub decoded_view_bytes: usize,
    pub encoded_bytes: usize,
    identity: ModelIdentity,
}
fn number(v: &Value, key: &str) -> Result<usize> {
    usize::try_from(
        v[key]
            .as_u64()
            .with_context(|| format!("avatar integer {key} missing"))?,
    )
    .context("avatar integer overflow")
}
fn idx(v: &Value) -> Result<usize> {
    usize::try_from(v.as_u64().context("avatar index missing")?).context("avatar index overflow")
}
fn array<'a>(v: &'a Value, key: &str, limit: usize) -> Result<&'a [Value]> {
    let a = v[key]
        .as_array()
        .with_context(|| format!("avatar {key} missing"))?;
    ensure!(a.len() <= limit, "avatar {key} count budget");
    Ok(a)
}
fn floats<const N: usize>(v: &Value, default: [f64; N]) -> Result<[f64; N]> {
    if v.is_null() {
        return Ok(default);
    }
    let a = v.as_array().context("avatar numeric array missing")?;
    ensure!(a.len() == N, "avatar numeric array width");
    let mut out = [0.; N];
    for (i, n) in a.iter().enumerate() {
        out[i] = n.as_f64().context("avatar number missing")?;
        ensure!(out[i].is_finite(), "nonfinite avatar number");
    }
    Ok(out)
}
fn sanitize(name: &str) -> String {
    name.chars()
        .filter_map(|c| {
            if "[].:/".contains(c) {
                None
            } else {
                Some(if c.is_whitespace() { '_' } else { c })
            }
        })
        .collect()
}
struct Reader<'a> {
    root: &'a Value,
    bin: &'a [u8],
}
impl Reader<'_> {
    fn accessor(&self, index: usize) -> Result<&Value> {
        self.root["accessors"]
            .as_array()
            .and_then(|a| a.get(index))
            .context("avatar accessor out of bounds")
    }
    fn read<const N: usize>(
        &self,
        index: usize,
        kind: &str,
        component: usize,
        normalized: bool,
    ) -> Result<Vec<[f64; N]>> {
        let a = self.accessor(index)?;
        ensure!(
            a["type"] == kind
                && number(a, "componentType")? == component
                && a["normalized"].as_bool().unwrap_or(false) == normalized,
            "unsupported avatar accessor semantic"
        );
        let count = number(a, "count")?;
        let view = &self.root["bufferViews"][number(a, "bufferView")?];
        let unit = match component {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5126 => 4,
            _ => bail!("unsupported avatar component"),
        };
        let stride = view["byteStride"].as_u64().map_or(N * unit, |v| v as usize);
        let start = number(view, "byteOffset")? + a["byteOffset"].as_u64().unwrap_or(0) as usize;
        ensure!(
            count
                .checked_mul(N * 8)
                .is_some_and(|n| n <= MAX_GEOMETRY_BYTES),
            "avatar accessor output budget"
        );
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let mut values = [0.; N];
            for (k, v) in values.iter_mut().enumerate() {
                let at = start + i * stride + k * unit;
                let bytes = self
                    .bin
                    .get(at..at + unit)
                    .context("avatar component range")?;
                *v = match component {
                    5120 => (f64::from(bytes[0] as i8) / 127.).max(-1.),
                    5121 => f64::from(bytes[0]) / if normalized { 255. } else { 1. },
                    5122 => (f64::from(i16::from_le_bytes(bytes.try_into()?)) / 32767.).max(-1.),
                    5123 => {
                        f64::from(u16::from_le_bytes(bytes.try_into()?))
                            / if normalized { 65535. } else { 1. }
                    }
                    5126 => f64::from(f32::from_le_bytes(bytes.try_into()?)),
                    _ => unreachable!(),
                };
                ensure!(v.is_finite(), "nonfinite avatar accessor");
            }
            out.push(values);
        }
        Ok(out)
    }
}
fn texture_image(root: &Value, texture: usize) -> Result<usize> {
    let textures = array(root, "textures", 8)?;
    let t = textures
        .get(texture)
        .context("avatar texture index out of bounds")?;
    ensure!(
        t.get("source").is_none() && t["extensions"].as_object().is_some_and(|e| e.len() == 1),
        "unsupported avatar texture layout"
    );
    let image = number(&t["extensions"]["KHR_texture_basisu"], "source")?;
    let samplers = array(root, "samplers", 8)?;
    let s = samplers
        .get(number(t, "sampler")?)
        .context("avatar sampler out of bounds")?;
    ensure!(
        s["magFilter"] == 9729
            && s["minFilter"] == 9987
            && s["wrapS"] == 10497
            && s["wrapT"] == 10497,
        "unsupported avatar source sampler"
    );
    Ok(image)
}
fn material(root: &Value, m: &Value, choice: AvatarChoice) -> Result<AvatarMaterial> {
    let name = m["name"].as_str().context("avatar material name missing")?;
    ensure!(
        name.starts_with(PREFIXES[choice.index()]) && name.len() <= 128,
        "avatar material/catalogue identity mismatch"
    );
    ensure!(
        m.get("extensions").is_none()
            && m.get("occlusionTexture").is_none()
            && m.get("emissiveTexture").is_none()
            && m.get("emissiveFactor").is_none(),
        "unsupported avatar material inputs"
    );
    let p = &m["pbrMetallicRoughness"];
    ensure!(
        p.get("metallicRoughnessTexture").is_none(),
        "unsupported avatar surface map"
    );
    let base_color = floats(&p["baseColorFactor"], [1.; 4])?;
    ensure!(
        base_color.iter().all(|v| (0.0..=1.).contains(v)),
        "avatar base factor range"
    );
    let roughness = p["roughnessFactor"].as_f64().unwrap_or(1.);
    let metallic = p["metallicFactor"].as_f64().unwrap_or(1.);
    ensure!(
        (0.0..=1.).contains(&roughness) && (0.0..=1.).contains(&metallic),
        "avatar surface factor range"
    );
    let c = &p["baseColorTexture"];
    ensure!(
        c["texCoord"].as_u64().unwrap_or(0) == 0 && c.get("extensions").is_none(),
        "unsupported avatar color UV"
    );
    let color_image = texture_image(root, number(c, "index")?)?;
    let normal = &m["normalTexture"];
    let normal_image = if normal.is_null() {
        None
    } else {
        ensure!(
            normal["texCoord"].as_u64().unwrap_or(0) == 0 && normal.get("extensions").is_none(),
            "unsupported avatar normal UV"
        );
        Some(texture_image(root, number(normal, "index")?)?)
    };
    let scale = normal["scale"].as_f64().unwrap_or(1.);
    ensure!(scale.is_finite(), "nonfinite avatar normal scale");
    let alpha = match m["alphaMode"].as_str().unwrap_or("OPAQUE") {
        "OPAQUE" => AvatarAlpha::Opaque,
        "MASK" => {
            let cutoff = m["alphaCutoff"].as_f64().unwrap_or(0.5);
            ensure!((0.0..=1.).contains(&cutoff), "avatar alpha cutoff range");
            AvatarAlpha::Mask(cutoff as f32)
        }
        _ => bail!("unsupported avatar transparency"),
    };
    Ok(AvatarMaterial {
        name: name.to_string(),
        base_color: base_color.map(|v| v as f32),
        roughness: roughness as f32,
        metallic: metallic as f32,
        normal_scale: [scale as f32, -scale as f32],
        alpha,
        color_image,
        normal_image,
        double_sided: m["doubleSided"].as_bool().unwrap_or(false),
    })
}
/// Resource dimensions are checked against source metadata before the meshopt
/// aligned output is allocated. Pixel decoding remains a separate owned step.
pub(in crate::models) fn preflight(root: &Value, bin: &[u8]) -> Result<()> {
    array(root, "nodes", 256)?;
    let skins = array(root, "skins", 1)?;
    ensure!(
        skins.len() == 1
            && skins[0]["joints"]
                .as_array()
                .is_some_and(|j| j.len() == JOINTS),
        "avatar full skin count budget"
    );
    let meshes = array(root, "meshes", 8)?;
    let accessors = array(root, "accessors", 4096)?;
    let mut vertex_count = 0usize;
    let mut index_count = 0usize;
    let mut primitive_count = 0usize;
    for mesh in meshes {
        for p in array(mesh, "primitives", 8)? {
            primitive_count += 1;
            ensure!(primitive_count <= 8, "avatar aggregate primitive budget");
            let a = accessors
                .get(idx(&p["attributes"]["POSITION"])?)
                .context("avatar position accessor out of bounds")?;
            let attributes = p["attributes"]
                .as_object()
                .context("avatar attributes missing")?;
            ensure!(
                ["POSITION", "NORMAL", "TEXCOORD_0", "JOINTS_0", "WEIGHTS_0"]
                    .iter()
                    .all(|k| attributes.contains_key(*k))
                    && attributes.keys().all(|k| matches!(
                        k.as_str(),
                        "POSITION" | "NORMAL" | "COLOR_0" | "TEXCOORD_0" | "JOINTS_0" | "WEIGHTS_0"
                    )),
                "unsupported avatar vertex attributes"
            );
            for index in attributes.values() {
                let attribute = accessors
                    .get(idx(index)?)
                    .context("avatar attribute out of bounds")?;
                ensure!(
                    number(attribute, "count")? == number(a, "count")?,
                    "avatar attribute count mismatch"
                );
            }
            let i = accessors
                .get(number(p, "indices")?)
                .context("avatar index accessor out of bounds")?;
            vertex_count = vertex_count
                .checked_add(number(a, "count")?)
                .context("avatar vertex count overflow")?;
            index_count = index_count
                .checked_add(number(i, "count")?)
                .context("avatar index count overflow")?;
        }
    }
    ensure!(
        vertex_count <= 65536
            && index_count
                .checked_mul(4)
                .and_then(|i| vertex_count.checked_mul(80).and_then(|v| i.checked_add(v)))
                .is_some_and(|n| n <= MAX_GEOMETRY_BYTES),
        "avatar expanded geometry budget"
    );
    let raw_images = array(root, "images", 8)?;
    let mut spaces = vec![None; raw_images.len()];
    for m in array(root, "materials", 8)? {
        let color = texture_image(
            root,
            number(&m["pbrMetallicRoughness"]["baseColorTexture"], "index")?,
        )?;
        let normal = if m["normalTexture"].is_null() {
            None
        } else {
            Some(texture_image(root, number(&m["normalTexture"], "index")?)?)
        };
        for (i, space) in [(color, TextureSpace::Srgb)]
            .into_iter()
            .chain(normal.map(|i| (i, TextureSpace::LinearNormal)))
        {
            let slot = spaces
                .get_mut(i)
                .context("avatar image role out of bounds")?;
            ensure!(
                slot.is_none_or(|old| old == space),
                "avatar image color roles conflict"
            );
            *slot = Some(space);
        }
    }
    let views = array(root, "bufferViews", 4096)?;
    let mut total = 0usize;
    for (image, space) in raw_images.iter().zip(spaces) {
        ensure!(
            image["mimeType"] == "image/ktx2" && image.get("uri").is_none(),
            "avatar image must embed KTX2"
        );
        let view = views
            .get(number(image, "bufferView")?)
            .context("avatar image view out of bounds")?;
        ensure!(
            view["buffer"] == 0 && view.get("extensions").is_none(),
            "avatar KTX2 must be a direct embedded view"
        );
        let start = number(view, "byteOffset")?;
        let end = start
            .checked_add(number(view, "byteLength")?)
            .context("avatar image range overflow")?;
        let bytes = bin
            .get(start..end)
            .context("avatar image range out of bounds")?;
        let info = TextureInfo::inspect(bytes, space.context("unused avatar image")?)?;
        total = total
            .checked_add(info.rgba_bytes)
            .context("avatar texture aggregate overflow")?;
        ensure!(
            total <= MAX_AVATAR_TEXTURE_BYTES,
            "avatar aggregate texture budget"
        );
    }
    Ok(())
}
impl AvatarSource {
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn owns(&self, owner: &ModelIdentity) -> bool {
        Arc::ptr_eq(&self.identity.0, &owner.0)
    }
    pub fn decode(choice: AvatarChoice, bytes: &[u8]) -> Result<Self> {
        let doc = decoder::load_avatar(bytes)?;
        let root = &doc.json;
        let reader = Reader {
            root,
            bin: doc.bin(),
        };
        ensure!(
            root["asset"]["version"] == "2.0" && root.get("animations").is_none(),
            "unsupported avatar asset/embedded animation"
        );
        let raw_nodes = array(root, "nodes", 256)?;
        let meshes = array(root, "meshes", 8)?;
        let skins = array(root, "skins", 1)?;
        ensure!(skins.len() == 1, "avatar requires one shared skin");
        let scenes = array(root, "scenes", 1)?;
        ensure!(
            scenes.len() == 1 && root["scene"].as_u64().unwrap_or(0) == 0,
            "avatar scene layout"
        );
        let mut parents = vec![None; raw_nodes.len()];
        let mut names = BTreeSet::new();
        for (i, n) in raw_nodes.iter().enumerate() {
            let name = n["name"].as_str().context("avatar node name missing")?;
            ensure!(name.len() <= 128, "avatar node name budget");
            ensure!(names.insert(sanitize(name)), "ambiguous avatar bone name");
            ensure!(
                n.get("matrix").is_none()
                    && n.get("extensions").is_none()
                    && n.get("camera").is_none(),
                "unsupported avatar node transform/type"
            );
            for child in n["children"].as_array().into_iter().flatten() {
                let c = idx(child)?;
                ensure!(
                    c < raw_nodes.len() && c != i && parents[c].is_none(),
                    "invalid avatar parent graph"
                );
                parents[c] = Some(i);
            }
        }
        for i in 0..parents.len() {
            let mut at = Some(i);
            let mut count = 0;
            while let Some(n) = at {
                count += 1;
                ensure!(count <= parents.len(), "cyclic avatar hierarchy");
                at = parents[n];
            }
        }
        let scene_nodes = scenes[0]["nodes"]
            .as_array()
            .context("avatar scene nodes missing")?;
        ensure!(scene_nodes.len() == 1, "avatar requires one authored root");
        let rig_root = idx(&scene_nodes[0])?;
        ensure!(
            rig_root < raw_nodes.len() && parents[rig_root].is_none(),
            "invalid avatar scene root"
        );
        ensure!(
            parents
                .iter()
                .enumerate()
                .all(|(i, p)| p.is_some() || i == rig_root),
            "orphan avatar nodes"
        );
        let nodes = raw_nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                Ok(AvatarNode {
                    name: sanitize(n["name"].as_str().unwrap()),
                    parent: parents[i],
                    local: AvatarLocal {
                        translation: floats(&n["translation"], [0.; 3])?,
                        rotation: floats(&n["rotation"], [0., 0., 0., 1.])?,
                        scale: floats(&n["scale"], [1.; 3])?,
                    },
                })
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            nodes[rig_root].name == "Bip01",
            "avatar root is not source Bip01"
        );
        for n in &nodes {
            let q = n.local.rotation;
            let length = q.iter().map(|v| v * v).sum::<f64>();
            ensure!(
                (length - 1.).abs() < 0.001 && n.local.scale.iter().all(|v| *v > 0.),
                "invalid avatar local rotation/scale"
            );
        }
        let raw_joints = skins[0]["joints"]
            .as_array()
            .context("avatar skin joints missing")?;
        ensure!(
            raw_joints.len() == JOINTS,
            "avatar requires full80-joint source skin"
        );
        let joints: Vec<_> = raw_joints.iter().map(idx).collect::<Result<_>>()?;
        ensure!(
            joints.iter().all(|&j| j < nodes.len())
                && joints.iter().copied().collect::<BTreeSet<_>>().len() == JOINTS,
            "invalid avatar skin joint references"
        );
        let inverse = reader.read::<16>(
            number(&skins[0], "inverseBindMatrices")?,
            "MAT4",
            5126,
            false,
        )?;
        ensure!(inverse.len() == JOINTS, "avatar inverse bind count");
        let raw_materials = array(root, "materials", 8)?;
        let materials = raw_materials
            .iter()
            .map(|m| material(root, m, choice))
            .collect::<Result<Vec<_>>>()?;
        let raw_images = array(root, "images", 8)?;
        let mut spaces = vec![None; raw_images.len()];
        for m in &materials {
            for (i, s) in [(m.color_image, TextureSpace::Srgb)]
                .into_iter()
                .chain(m.normal_image.map(|i| (i, TextureSpace::LinearNormal)))
            {
                let slot = spaces
                    .get_mut(i)
                    .context("avatar material image index out of bounds")?;
                ensure!(
                    slot.is_none_or(|prior| prior == s),
                    "avatar image has incompatible color roles"
                );
                *slot = Some(s);
            }
        }
        let mut image_refs = Vec::with_capacity(raw_images.len());
        let mut total_pixels = 0usize;
        for (im, s) in raw_images.iter().zip(spaces) {
            ensure!(
                im["mimeType"] == "image/ktx2" && im.get("uri").is_none(),
                "avatar image must embed KTX2"
            );
            let view = &root["bufferViews"][number(im, "bufferView")?];
            let at = number(view, "byteOffset")?;
            let len = number(view, "byteLength")?;
            let bytes = doc.bin().get(at..at + len).context("avatar image range")?;
            let info = TextureInfo::inspect(bytes, s.context("unused avatar image")?)?;
            total_pixels = total_pixels
                .checked_add(info.rgba_bytes)
                .context("avatar aggregate texture overflow")?;
            ensure!(
                total_pixels <= MAX_AVATAR_TEXTURE_BYTES,
                "avatar aggregate texture budget"
            );
            image_refs.push((im, bytes, info));
        }
        let mut vertex_count = 0usize;
        let mut index_count = 0usize;
        let mut mesh_node = None;
        for (i, n) in raw_nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.get("mesh").is_some())
        {
            ensure!(
                mesh_node.replace(i).is_none() && n["skin"] == 0,
                "avatar requires one skinned mesh node"
            );
            let mesh = meshes
                .get(number(n, "mesh")?)
                .context("avatar mesh index out of bounds")?;
            let parts = array(mesh, "primitives", 8)?;
            ensure!(!parts.is_empty(), "empty avatar mesh");
            for p in parts {
                if let Some(targets) = p.get("targets") {
                    let targets = targets.as_array().context("avatar morph targets missing")?;
                    ensure!(targets.len() <= 256, "avatar morph target budget");
                    // Existing named clips animate the skeleton only. Preserve
                    // actual M013's authored neutral morph state, and reject
                    // inputs that would need an unimplemented morph evaluator.
                    for owner in [mesh, n] {
                        if let Some(weights) = owner.get("weights") {
                            let weights = weights.as_array().context("avatar morph weights")?;
                            ensure!(
                                weights.len() == targets.len()
                                    && weights.iter().all(|w| w.as_f64() == Some(0.)),
                                "active avatar morph weights unsupported"
                            );
                        }
                    }
                    let count = number(
                        reader.accessor(idx(&p["attributes"]["POSITION"])?)?,
                        "count",
                    )?;
                    for target in targets {
                        let target = target.as_object().context("avatar morph target")?;
                        ensure!(
                            target.len() == 1 && target.contains_key("POSITION"),
                            "unsupported avatar morph semantic"
                        );
                        let a = reader.accessor(idx(&target["POSITION"])?)?;
                        ensure!(
                            a["type"] == "VEC3"
                                && a["componentType"] == 5122
                                && a["normalized"] == true
                                && number(a, "count")? == count,
                            "unsupported avatar morph accessor"
                        );
                    }
                } else {
                    ensure!(
                        mesh.get("weights").is_none() && n.get("weights").is_none(),
                        "avatar morph weights without targets"
                    );
                }
                ensure!(
                    p["mode"].as_u64().unwrap_or(4) == 4 && p.get("extensions").is_none(),
                    "unsupported avatar primitive"
                );
                vertex_count = vertex_count
                    .checked_add(number(
                        reader.accessor(idx(&p["attributes"]["POSITION"])?)?,
                        "count",
                    )?)
                    .context("avatar vertex count overflow")?;
                index_count = index_count
                    .checked_add(number(reader.accessor(number(p, "indices")?)?, "count")?)
                    .context("avatar index count overflow")?;
            }
        }
        ensure!(
            vertex_count <= 65536
                && index_count
                    .checked_mul(4)
                    .and_then(|n| vertex_count.checked_mul(80).and_then(|v| n.checked_add(v)))
                    .is_some_and(|n| n <= MAX_GEOMETRY_BYTES),
            "avatar expanded geometry budget"
        );
        let mesh_node = mesh_node.context("avatar mesh missing")?;
        let mesh = &meshes[number(&raw_nodes[mesh_node], "mesh")?];
        let (mut vertices, mut surface, mut indices, mut draws) = (
            Vec::with_capacity(vertex_count),
            Vec::with_capacity(vertex_count),
            Vec::with_capacity(index_count),
            Vec::new(),
        );
        for p in mesh["primitives"].as_array().unwrap() {
            let a = &p["attributes"];
            ensure!(
                a.as_object()
                    .context("avatar attributes missing")?
                    .keys()
                    .all(|k| matches!(
                        k.as_str(),
                        "POSITION" | "NORMAL" | "COLOR_0" | "TEXCOORD_0" | "JOINTS_0" | "WEIGHTS_0"
                    )),
                "unsupported avatar vertex attributes"
            );
            let pos = reader.read::<3>(idx(&a["POSITION"])?, "VEC3", 5122, true)?;
            let normal = reader.read::<3>(idx(&a["NORMAL"])?, "VEC3", 5120, true)?;
            let color = if a.get("COLOR_0").is_some() {
                reader.read::<4>(idx(&a["COLOR_0"])?, "VEC4", 5121, true)?
            } else {
                vec![[1.; 4]; pos.len()]
            };
            let joint = reader.read::<4>(idx(&a["JOINTS_0"])?, "VEC4", 5121, false)?;
            let weight = reader.read::<4>(idx(&a["WEIGHTS_0"])?, "VEC4", 5121, true)?;
            let uv_a = idx(&a["TEXCOORD_0"])?;
            let uv_component = number(reader.accessor(uv_a)?, "componentType")?;
            ensure!(
                matches!(uv_component, 5123 | 5126),
                "unsupported avatar UV type"
            );
            let uv = reader.read::<2>(uv_a, "VEC2", uv_component, uv_component == 5123)?;
            let count = pos.len();
            ensure!(
                [
                    normal.len(),
                    color.len(),
                    joint.len(),
                    weight.len(),
                    uv.len()
                ]
                .iter()
                .all(|&n| n == count),
                "avatar attribute count mismatch"
            );
            let start = vertices.len();
            for i in 0..count {
                ensure!(
                    joint[i].iter().all(|&j| j < (JOINTS as f64)),
                    "avatar vertex skin index out of bounds"
                );
                let sum = weight[i].iter().sum::<f64>();
                let weights = if sum > 0. {
                    weight[i].map(|v| ((v / sum * 255.).round() / 255.) as f32)
                } else {
                    [1., 0., 0., 0.]
                };
                vertices.push(ActorVertex {
                    position: pos[i].map(|v| v as f32),
                    normal: normal[i].map(|v| v as f32),
                    color: [color[i][0] as f32, color[i][1] as f32, color[i][2] as f32],
                    joints: joint[i].map(|v| v as u32),
                    weights,
                });
                surface.push(AvatarSurfaceVertex {
                    uv: uv[i].map(|v| v as f32),
                    alpha: color[i][3] as f32,
                });
            }
            let elements = reader.read::<1>(number(p, "indices")?, "SCALAR", 5123, false)?;
            ensure!(
                elements.len().is_multiple_of(3) && elements.iter().all(|v| v[0] < (count as f64)),
                "invalid avatar triangle indices"
            );
            let at = indices.len() as u32;
            indices.extend(elements.into_iter().map(|v| v[0] as u32 + start as u32));
            let material = number(p, "material")?;
            ensure!(
                material < materials.len(),
                "avatar material index out of bounds"
            );
            draws.push(AvatarDraw {
                vertices: start..vertices.len(),
                indices: at..indices.len() as u32,
                material,
                vertex_colors: a.get("COLOR_0").is_some(),
            });
        }
        let rig = AvatarRig {
            nodes,
            order: crate::models::hierarchy_order(&parents),
            joints: joints.try_into().ok().unwrap(),
            inverse: inverse
                .into_iter()
                .map(|a| DMat4::from_cols_array(&a))
                .collect::<Vec<_>>()
                .try_into()
                .ok()
                .unwrap(),
            root: rig_root,
            mesh: mesh_node,
        };
        let images = image_refs
            .into_iter()
            .map(|(im, bytes, info)| AvatarImage {
                name: im["name"].as_str().unwrap_or("").to_string(),
                encoded: bytes.to_vec(),
                info,
            })
            .collect();
        Ok(Self {
            choice,
            vertices,
            surface,
            indices,
            draws,
            materials,
            rig,
            images,
            decoded_view_bytes: doc.bin().len(),
            encoded_bytes: bytes.len(),
            identity: ModelIdentity(Arc::new(())),
        })
    }
    pub(super) fn install_service_uniform(&mut self,bytes:&[u8])->Result<()> {
        ensure!(matches!(self.choice.index(),2|10|12),"source uniform requires female-adult-05, male-adult-10 or male-adult-17");
        let info=TextureInfo::inspect(bytes,TextureSpace::Srgb)?;
        let body:Vec<_>=self.materials.iter().enumerate().filter(|(_,m)|m.name.ends_with("_body")).map(|(i,_)|i).collect();
        ensure!(body.len()==1,"source uniform body material is ambiguous");
        let body=body[0];let old=self.materials[body].color_image;
        // The existing police renderer uses this donor label as its role
        // contract. Generalizing service members must preserve that identity.
        let name=if self.choice.index()==10{"police-male-adult-10".into()}else{format!("uniform-{}",self.choice.id())};
        let image=AvatarImage{name,encoded:bytes.to_vec(),info};
        if self.materials.iter().enumerate().any(|(i,m)|i!=body&&(m.color_image==old||m.normal_image==Some(old))){
            self.materials[body].color_image=self.images.len();self.images.push(image);
        }else{self.images[old]=image;}
        self.encoded_bytes=self.encoded_bytes.checked_add(bytes.len()).context("uniform source input bytes")?;
        Ok(())
    }
    pub fn decode_textures(&self) -> Result<Vec<Texture>> {
        let total = self
            .images
            .iter()
            .try_fold(0usize, |n, im| -> Result<usize> {
                n.checked_add(TextureInfo::inspect(&im.encoded, im.info.space)?.rgba_bytes)
                    .context("avatar texture aggregate overflow")
            })?;
        ensure!(
            total <= MAX_AVATAR_TEXTURE_BYTES,
            "avatar aggregate texture budget"
        );
        self.images
            .iter()
            .map(|im| Texture::decode(&im.encoded, im.info.space))
            .collect()
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.vertices.capacity() * std::mem::size_of::<ActorVertex>()
            + self.surface.capacity() * std::mem::size_of::<AvatarSurfaceVertex>()
            + self.indices.capacity() * 4
            + self.draws.capacity() * std::mem::size_of::<AvatarDraw>()
            + self.materials.capacity() * std::mem::size_of::<AvatarMaterial>()
            + self
                .materials
                .iter()
                .map(|m| m.name.capacity())
                .sum::<usize>()
            + self.images.capacity() * std::mem::size_of::<AvatarImage>()
            + self
                .images
                .iter()
                .map(|im| im.name.capacity() + im.encoded.capacity())
                .sum::<usize>()
            + self.rig.nodes.capacity() * std::mem::size_of::<AvatarNode>()
            + self
                .rig
                .nodes
                .iter()
                .map(|n| n.name.capacity())
                .sum::<usize>()
            + self.rig.order.capacity() * std::mem::size_of::<usize>()
    }
}
