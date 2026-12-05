//! CPU support surfaces for the existing static landmark GLBs.
//! Geometry preparation is not visual/material readiness or complete tile coverage.
use crate::{MAX_ASSET_BYTES, geo::LocalProjection, roof_surface::RoofSurface};
use anyhow::{Context, Result, ensure};
use serde_json::Value;

pub type Matrix = [f64; 16];
pub const IDENTITY: Matrix = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];
const MAX_NODES: usize = 4096;
const MAX_PARTS: usize = 4096;

/// Source roofLookup keeps a separate transformed Double bounding box per mesh.
/// Float32 expanded triangles alone can extend beyond that box after rounding.
struct Piece {
    bounds: [[f64; 3]; 2],
    surface: RoofSurface,
}
pub struct LandmarkRoofs {
    pieces: Vec<Piece>,
    expanded_vertices: usize,
}
impl LandmarkRoofs {
    /// Selected scene's rigid triangle meshes, no image decoding or asset mutation.
    /// The admitted profile is the actual survey/custom landmark files: embedded
    /// F32 or normalized I16 positions, ordinary indices and explicit node TRS.
    /// Unsupported geometry is an error, never an empty/clear replacement.
    pub fn decode(bytes: &[u8], scene: Matrix) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_ASSET_BYTES,
            "landmark GLB exceeds byte budget"
        );
        ensure!(valid_matrix(scene), "invalid landmark scene transform");
        let glb = gltf::binary::Glb::from_slice(bytes).context("landmark GLB container")?;
        ensure!(
            glb.json.len() <= 4 * 1024 * 1024,
            "landmark JSON exceeds budget"
        );
        let json: Value = serde_json::from_slice(&glb.json)?;
        ensure!(
            json["asset"]["version"] == "2.0",
            "unsupported landmark glTF version"
        );
        for e in json["extensionsRequired"].as_array().into_iter().flatten() {
            ensure!(
                e == "KHR_mesh_quantization",
                "unsupported required landmark extension"
            );
        }
        let bin = glb.bin.as_deref().context("landmark BIN missing")?;
        let buffers = array(&json, "buffers", 1)?;
        ensure!(
            buffers.len() == 1 && buffers[0].get("uri").is_none(),
            "landmark must embed one buffer"
        );
        let length = integer(&buffers[0], "byteLength")?;
        ensure!(
            length <= bin.len() && bin.len() - length <= 3,
            "landmark BIN length disagrees"
        );
        let doc = Document {
            json: &json,
            bin: &bin[..length],
        };
        array(&json, "bufferViews", 4096)?;
        array(&json, "accessors", 8192)?;
        let nodes = array(&json, "nodes", MAX_NODES)?;
        array(&json, "meshes", MAX_PARTS)?;
        let scenes = array(&json, "scenes", 128)?;
        let chosen = optional(&json, "scene")?;
        let roots = scenes.get(chosen).context("landmark scene out of bounds")?["nodes"]
            .as_array()
            .context("landmark scene nodes missing")?;
        ensure!(roots.len() <= MAX_NODES, "landmark roots exceed budget");
        let mut out = Self {
            pieces: Vec::new(),
            expanded_vertices: 0,
        };
        let mut visited = vec![false; nodes.len()];
        for root in roots {
            out.node(&doc, index(root)?, scene, &mut visited, 0)?;
        }
        ensure!(!out.pieces.is_empty(), "landmark has no admitted meshes");
        Ok(out)
    }
    fn node(
        &mut self,
        doc: &Document<'_>,
        id: usize,
        parent: Matrix,
        visited: &mut [bool],
        depth: usize,
    ) -> Result<()> {
        ensure!(depth < 128, "landmark hierarchy depth exceeds budget");
        let seen = visited.get_mut(id).context("landmark node out of bounds")?;
        ensure!(!*seen, "landmark node is cyclic or has multiple parents");
        *seen = true;
        let node = &doc.json["nodes"][id];
        ensure!(
            node.get("matrix").is_none()
                && node.get("skin").is_none()
                && node.get("weights").is_none(),
            "unsupported landmark matrix/skin/morph node"
        );
        ensure!(
            node.get("extensions")
                .is_none_or(|e| e.as_object().is_some_and(|v| v.is_empty())),
            "unsupported landmark node extension"
        );
        let t = vector(node, "translation", [0.; 3])?;
        let q = vector(node, "rotation", [0., 0., 0., 1.])?;
        let s = vector(node, "scale", [1.; 3])?;
        let world = multiply(parent, compose(t, q, s));
        ensure!(valid_matrix(world), "invalid landmark world transform");
        if node.get("mesh").is_some() {
            let meshes = doc.json["meshes"].as_array().unwrap();
            let mesh = meshes
                .get(integer(node, "mesh")?)
                .context("landmark mesh out of bounds")?;
            ensure!(
                mesh.get("weights").is_none(),
                "unsupported landmark morph weights"
            );
            for p in array(mesh, "primitives", MAX_PARTS)? {
                self.primitive(doc, p, world)?;
            }
        }
        if let Some(children) = node.get("children") {
            let children = children.as_array().context("invalid landmark children")?;
            ensure!(
                children.len() <= MAX_NODES,
                "landmark children exceed budget"
            );
            for child in children {
                self.node(doc, index(child)?, world, visited, depth + 1)?;
            }
        }
        Ok(())
    }
    fn primitive(&mut self, doc: &Document<'_>, p: &Value, world: Matrix) -> Result<()> {
        ensure!(
            self.pieces.len() < MAX_PARTS,
            "landmark parts exceed budget"
        );
        ensure!(
            p.get("mode").is_none_or(|m| m == 4) && p.get("targets").is_none(),
            "unsupported landmark topology/morph"
        );
        ensure!(
            p.get("extensions")
                .is_none_or(|e| e.as_object().is_some_and(|v| v.is_empty())),
            "unsupported landmark primitive extension"
        );
        let a = doc.accessor(integer(&p["attributes"], "POSITION")?)?;
        ensure!(
            a.json["type"] == "VEC3" && matches!(a.kind, 5126 | 5122),
            "unsupported landmark position type"
        );
        ensure!(
            if a.kind == 5122 {
                a.normalized
                    && doc.json["extensionsRequired"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|e| e == "KHR_mesh_quantization")
            } else {
                !a.normalized
            },
            "unqualified landmark position normalization"
        );
        let indices = p
            .get("indices")
            .map(|i| doc.accessor(index(i)?))
            .transpose()?;
        if let Some(i) = &indices {
            ensure!(
                i.json["type"] == "SCALAR" && matches!(i.kind, 5121 | 5123 | 5125) && !i.normalized,
                "unsupported landmark index type"
            );
        }
        let count = indices.as_ref().map_or(a.count, |i| i.count);
        ensure!(
            count > 0 && count.is_multiple_of(3),
            "incomplete landmark triangles"
        );
        self.expanded_vertices = self
            .expanded_vertices
            .checked_add(count)
            .context("landmark expansion overflow")?;
        ensure!(
            self.expanded_vertices <= MAX_ASSET_BYTES / 12,
            "landmark expanded positions exceed budget"
        );
        let min = vector(a.json, "min", [f64::NAN; 3])?;
        let max = vector(a.json, "max", [f64::NAN; 3])?;
        ensure!(
            min.iter().zip(max).all(|(a, b)| a <= &b),
            "invalid landmark accessor bounds"
        );
        // GLTFLoader scales authored bounds without SNORM clamping. Vertex reads
        // do clamp -32768/32767; retaining that distinction matters at boundaries.
        let scale = if a.normalized { 1. / 32767. } else { 1. };
        let bounds = transformed_bounds(min.map(|v| v * scale), max.map(|v| v * scale), world);
        ensure!(
            bounds
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= 1e9),
            "invalid landmark transformed bounds"
        );
        let mut positions = Vec::with_capacity(count);
        for at in 0..count {
            let i = if let Some(ix) = &indices {
                ix.integer(at)?
            } else {
                at
            };
            ensure!(i < a.count, "landmark index out of bounds");
            let point = std::array::from_fn(|axis| a.component(i, axis));
            let point = transform(world, point).map(|v| v as f32);
            ensure!(
                point.iter().all(|v| v.is_finite() && v.abs() <= 1e9),
                "invalid landmark world position"
            );
            positions.push(point);
        }
        let surface = RoofSurface::new(&positions)?;
        self.pieces.push(Piece { bounds, surface });
        ensure!(
            self.retained_bytes() <= MAX_ASSET_BYTES,
            "landmark roof index exceeds budget"
        );
        Ok(())
    }
    pub fn at(&self, x: f64, y: f64) -> f64 {
        if !x.is_finite() || !y.is_finite() {
            return f64::NEG_INFINITY;
        }
        let mut h = f64::NEG_INFINITY;
        for p in &self.pieces {
            if x < p.bounds[0][0]
                || x > p.bounds[1][0]
                || -y < p.bounds[0][2]
                || -y > p.bounds[1][2]
            {
                continue;
            }
            h = h.max(p.surface.at(x, y));
        }
        h
    }
    pub(crate) fn projection_copy_bound(&self)->Result<usize>{
        self.pieces.iter().try_fold(std::mem::size_of::<Self>()+self.pieces.len()*std::mem::size_of::<Piece>(),|n,p|n.checked_add(p.surface.projection_copy_bound()?).context("landmark roof projection overlap"))
    }
    pub(crate) fn projection_copy(&self,available:usize)->Result<Self>{
        ensure!(self.projection_copy_bound()?<=available,"landmark roof projection copy credit");
        let mut pieces=Vec::new();pieces.try_reserve_exact(self.pieces.len())?;
        for p in &self.pieces{pieces.push(Piece{bounds:p.bounds,surface:p.surface.projection_copy(p.surface.projection_copy_bound()?)?});}
        let out=Self{pieces,expanded_vertices:self.expanded_vertices};ensure!(out.retained_bytes()<=available,"landmark roof actual projection bytes");Ok(out)
    }
    pub fn part_bounds(&self) -> impl Iterator<Item = [[f64; 3]; 2]> + '_ {
        self.pieces.iter().map(|p| p.bounds)
    }
    pub fn expanded_vertices(&self) -> usize {
        self.expanded_vertices
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.pieces.capacity() * std::mem::size_of::<Piece>()
            + self
                .pieces
                .iter()
                .map(|p| p.surface.retained_bytes())
                .sum::<usize>()
    }
}
pub(crate) struct Document<'a> {
    pub(crate) json: &'a Value,
    pub(crate) bin: &'a [u8],
}
pub(crate) struct Accessor<'a> {
    pub(crate) json: &'a Value,
    bytes: &'a [u8],
    pub(crate) count: usize,
    pub(crate) kind: usize,
    pub(crate) normalized: bool,
    stride: usize,
    size: usize,
}
impl<'a> Document<'a> {
    pub(crate) fn accessor(&self, id: usize) -> Result<Accessor<'a>> {
        let a = self.json["accessors"]
            .as_array()
            .unwrap()
            .get(id)
            .context("landmark accessor out of bounds")?;
        ensure!(
            a.get("sparse").is_none() && a.get("extensions").is_none(),
            "unsupported landmark sparse/extended accessor"
        );
        let v = self.json["bufferViews"]
            .as_array()
            .unwrap()
            .get(integer(a, "bufferView")?)
            .context("landmark view out of bounds")?;
        ensure!(
            integer(v, "buffer")? == 0 && v.get("extensions").is_none(),
            "unsupported landmark view mapping/extension"
        );
        let kind = integer(a, "componentType")?;
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => anyhow::bail!("unsupported landmark component"),
        };
        let components = match a["type"].as_str() {
            Some("SCALAR") => 1,
            Some("VEC2") => 2,
            Some("VEC3") => 3,
            _ => anyhow::bail!("unsupported landmark accessor shape"),
        };
        let count = integer(a, "count")?;
        ensure!(
            count > 0 && count <= MAX_ASSET_BYTES / size / components,
            "landmark accessor count exceeds budget"
        );
        let packed = size * components;
        let stride = if v.get("byteStride").is_some() {
            integer(v, "byteStride")?
        } else {
            packed
        };
        ensure!(
            stride >= packed && stride <= 252 && stride.is_multiple_of(size),
            "invalid landmark stride"
        );
        let start = optional(v, "byteOffset")?;
        let end = start
            .checked_add(integer(v, "byteLength")?)
            .context("landmark view overflow")?;
        let view = self
            .bin
            .get(start..end)
            .context("landmark view exceeds BIN")?;
        let offset = optional(a, "byteOffset")?;
        let bytes = (count - 1)
            .checked_mul(stride)
            .and_then(|v| v.checked_add(packed))
            .and_then(|n| offset.checked_add(n))
            .context("landmark accessor overflow")?;
        ensure!(
            offset.is_multiple_of(size) && (start + offset).is_multiple_of(size),
            "unaligned landmark accessor"
        );
        let bytes = view
            .get(offset..bytes)
            .context("landmark accessor exceeds view")?;
        let normalized = match a.get("normalized") {
            None => false,
            Some(n) => n.as_bool().context("invalid landmark normalization")?,
        };
        Ok(Accessor {
            json: a,
            bytes,
            count,
            kind,
            normalized,
            stride,
            size,
        })
    }
}
impl Accessor<'_> {
    pub(crate) fn component(&self, at: usize, axis: usize) -> f64 {
        let offset = at * self.stride + axis * self.size;
        if self.kind == 5126 {
            f32::from_le_bytes(self.bytes[offset..offset + 4].try_into().unwrap()) as f64
        } else if self.kind==5122 {
            (i16::from_le_bytes(self.bytes[offset..offset + 2].try_into().unwrap()) as f64 / 32767.)
                .max(-1.)
        }else if self.kind==5120{(f64::from(self.bytes[offset]as i8)/127.).max(-1.)}
        else if self.kind==5123{let v=f64::from(u16::from_le_bytes(self.bytes[offset..offset+2].try_into().unwrap()));if self.normalized{v/65535.}else{v}}
        else if self.kind==5121{let v=f64::from(self.bytes[offset]);if self.normalized{v/255.}else{v}}
        else{f64::from(u32::from_le_bytes(self.bytes[offset..offset+4].try_into().unwrap()))}
    }
    pub(crate) fn integer(&self, at: usize) -> Result<usize> {
        let b = &self.bytes[at * self.stride..];
        Ok(match self.kind {
            5121 => b[0] as usize,
            5123 => u16::from_le_bytes(b[..2].try_into().unwrap()) as usize,
            5125 => usize::try_from(u32::from_le_bytes(b[..4].try_into().unwrap()))?,
            _ => anyhow::bail!("invalid landmark index"),
        })
    }
}
fn array<'a>(v: &'a Value, key: &str, cap: usize) -> Result<&'a Vec<Value>> {
    let a = v[key]
        .as_array()
        .with_context(|| format!("landmark {key} missing"))?;
    ensure!(a.len() <= cap, "landmark {key} exceeds structure budget");
    Ok(a)
}
fn integer(v: &Value, key: &str) -> Result<usize> {
    index(
        v.get(key)
            .with_context(|| format!("landmark {key} missing"))?,
    )
}
fn index(v: &Value) -> Result<usize> {
    usize::try_from(v.as_u64().context("invalid landmark integer")?)
        .context("landmark integer overflow")
}
fn optional(v: &Value, key: &str) -> Result<usize> {
    v.get(key).map(index).transpose().map(|v| v.unwrap_or(0))
}
fn vector<const N: usize>(v: &Value, key: &str, default: [f64; N]) -> Result<[f64; N]> {
    let Some(value) = v.get(key) else {
        return Ok(default);
    };
    let a = value.as_array().context("invalid landmark vector")?;
    ensure!(a.len() == N, "invalid landmark vector length");
    let mut out = [0.; N];
    for (o, v) in out.iter_mut().zip(a) {
        *o = v
            .as_f64()
            .filter(|v| v.is_finite())
            .context("invalid landmark vector number")?;
    }
    Ok(out)
}
fn valid_matrix(m: Matrix) -> bool {
    m.iter().all(|v| v.is_finite() && v.abs() <= 1e9)
        && m[3] == 0.
        && m[7] == 0.
        && m[11] == 0.
        && m[15] == 1.
}
// Three Matrix4.compose/multiplyMatrices and Vector3.applyMatrix4 operation order.
pub(crate) fn compose(t: [f64; 3], q: [f64; 4], s: [f64; 3]) -> Matrix {
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz, yy, yz, zz, wx, wy, wz) = (
        x * x2,
        x * y2,
        x * z2,
        y * y2,
        y * z2,
        z * z2,
        w * x2,
        w * y2,
        w * z2,
    );
    [
        (1. - (yy + zz)) * s[0],
        (xy + wz) * s[0],
        (xz - wy) * s[0],
        0.,
        (xy - wz) * s[1],
        (1. - (xx + zz)) * s[1],
        (yz + wx) * s[1],
        0.,
        (xz + wy) * s[2],
        (yz - wx) * s[2],
        (1. - (xx + yy)) * s[2],
        0.,
        t[0],
        t[1],
        t[2],
        1.,
    ]
}
pub(crate) fn multiply(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|i| {
        let r = i % 4;
        let c = i / 4 * 4;
        a[r] * b[c] + a[4 + r] * b[c + 1] + a[8 + r] * b[c + 2] + a[12 + r] * b[c + 3]
    })
}
pub(crate) fn transform(m: Matrix, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let w = 1. / (m[3] * x + m[7] * y + m[11] * z + m[15]);
    [
        (m[0] * x + m[4] * y + m[8] * z + m[12]) * w,
        (m[1] * x + m[5] * y + m[9] * z + m[13]) * w,
        (m[2] * x + m[6] * y + m[10] * z + m[14]) * w,
    ]
}
fn transformed_bounds(min: [f64; 3], max: [f64; 3], m: Matrix) -> [[f64; 3]; 2] {
    let mut out = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for x in [min[0], max[0]] {
        for y in [min[1], max[1]] {
            for z in [min[2], max[2]] {
                for (axis, v) in transform(m, [x, y, z]).into_iter().enumerate() {
                    out[0][axis] = out[0][axis].min(v);
                    out[1][axis] = out[1][axis].max(v);
                }
            }
        }
    }
    out
}

/// Exact customLandmark.ts placement; None means this name has no custom override,
/// not that the selected survey/custom asset may be omitted after a load failure.
pub fn custom_placement(
    name: &str,
    projection: &LocalProjection,
    ipr_ref: f64,
) -> Result<Option<(&'static str, Matrix)>> {
    let (file, elevation, origin, axis) = match name {
        "divadlo" => (
            "national-theatre.glb",
            190.,
            [14.41348669212441, 50.081278066926764],
            [14.414883831157802, 50.08127868567036],
        ),
        "fantova" => (
            "fantova.glb",
            209.9,
            [14.43529471573, 50.08317749706],
            [14.43470698854, 50.08236187463],
        ),
        "hus" => (
            "jan-hus.glb",
            192.12,
            [14.4211398634, 50.0877093323],
            [14.4224351617, 50.0880465985],
        ),
        "radnice" => (
            "old-town-radnice.glb",
            192.,
            [14.42067656461, 50.08705286057],
            [14.42193634864, 50.08744180013],
        ),
        "tyn" => (
            "old-town-tyn.glb",
            192.,
            [14.42256235754, 50.08769188768],
            [14.42297981213, 50.08683391475],
        ),
        "mikulas" => (
            "old-town-mikulas.glb",
            192.,
            [14.41990722522, 50.08791563107],
            [14.42127965138, 50.08808462488],
        ),
        "mikulas-ms" => (
            "mala-strana-nicholas.glb",
            197.,
            [14.40327891847233, 50.08795284763178],
            [14.404_676_251_292_2, 50.08795358928965],
        ),
        "sloup" => (
            "old-town-sloup.glb",
            192.,
            [14.42130505449, 50.08737675359],
            [14.42260032244, 50.08771402386],
        ),
        _ => return Ok(None),
    };
    ensure!(ipr_ref.is_finite(), "invalid landmark elevation reference");
    let [x, y] = projection.to_local(origin[0], origin[1])?;
    let [ex, ey] = projection.to_local(axis[0], axis[1])?;
    let angle = (ey - y).atan2(ex - x);
    let h = angle / 2.;
    Ok(Some((
        file,
        compose(
            [x, elevation - ipr_ref, -y],
            [0., h.sin(), 0., h.cos()],
            [1.; 3],
        ),
    )))
}
