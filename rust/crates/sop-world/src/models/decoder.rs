//! Shipping bounded loader for the formed hatch's actual meshopt streams.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::ops::{Deref, Range};
const EXT: &str = "EXT_meshopt_compression";
const MAX_JSON: usize = 4 * 1024 * 1024;
const MAX_VIEWS: usize = 4096;
pub(super) struct DecodedGlb {
    document: gltf::Document,
    bin: Bin,
}
enum Bin {
    Raw(Vec<u8>),
    Aligned(Vec<u32>),
}
/// Authored metadata for separately qualified source preparers. Neither the
/// avatar's quantization/Basis nor coachwork's cavity attribute is presented to
/// generic Model as an implemented semantic.
pub(super) struct SourceDocument {
    pub json: Value,
    bin: Bin,
}
pub(super) type AvatarDocument = SourceDocument;
impl SourceDocument {
    pub fn bin(&self) -> &[u8] {
        self.bin.bytes()
    }
}
impl Bin {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Raw(v) => v,
            Self::Aligned(v) => bytemuck::cast_slice(v),
        }
    }
}
impl Deref for DecodedGlb {
    type Target = gltf::Document;
    fn deref(&self) -> &Self::Target {
        &self.document
    }
}
impl DecodedGlb {
    pub fn bin(&self) -> &[u8] {
        self.bin.bytes()
    }
}
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct Plan {
    source: Range<usize>,
    destination: Range<usize>,
    count: usize,
    stride: usize,
    compressed: bool,
    attributes: bool,
    filter: Filter,
}
#[derive(Clone, Copy)]
enum Filter {
    None,
    Exponential,
    Octahedral,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Generic,
    Avatar,
    FormedSedan,
}
pub(super) const MAX_AVATAR_VIEWS_BYTES: usize = 8 * 1024 * 1024;
fn number(value: &Value, key: &str) -> Result<usize> {
    usize::try_from(
        value[key]
            .as_u64()
            .with_context(|| format!("missing integer {key}"))?,
    )
    .context("meshopt integer overflow")
}
fn optional(value: &Value, key: &str) -> Result<usize> {
    if value.get(key).is_none() {
        Ok(0)
    } else {
        number(value, key)
    }
}
fn span(start: usize, length: usize, limit: usize) -> Result<Range<usize>> {
    let end = start
        .checked_add(length)
        .context("meshopt range overflow")?;
    ensure!(end <= limit, "meshopt range out of bounds");
    Ok(start..end)
}
pub(super) fn load(bytes: &[u8]) -> Result<DecodedGlb> {
    let (root, bin) = parts(bytes, Purpose::Generic)?;
    let typed: gltf::json::Root =
        serde_json::from_value(root).context("expanded meshopt document")?;
    let document = gltf::Document::from_json(typed).context("invalid expanded meshopt document")?;
    Ok(DecodedGlb { document, bin })
}
/// Separate admission for the canonical coachwork's authored float cavity
/// attribute. Generic Model's supported layouts are deliberately unchanged.
pub(super) fn load_formed_sedan(bytes: &[u8]) -> Result<SourceDocument> {
    let (json, bin) = parts(bytes, Purpose::FormedSedan)?;
    // Keep authored _CAVITY metadata intact; the generic gltf crate build does
    // not enable custom vertex semantics. The canonical caller validates the
    // complete graph rather than erasing this material input to make it typed.
    Ok(SourceDocument { json, bin })
}
pub(super) fn load_avatar(bytes: &[u8]) -> Result<AvatarDocument> {
    let (json, bin) = parts(bytes, Purpose::Avatar)?;
    Ok(AvatarDocument { json, bin })
}
fn parts(bytes: &[u8], purpose: Purpose) -> Result<(Value, Bin)> {
    let budget = match purpose {
        Purpose::Avatar => MAX_AVATAR_VIEWS_BYTES,
        Purpose::FormedSedan => 16 * 1024 * 1024,
        Purpose::Generic => crate::MAX_ASSET_BYTES,
    };
    ensure!(bytes.len() <= budget, "model exceeds byte budget");
    let container = gltf::binary::Glb::from_slice(bytes).context("foreground GLB container")?;
    ensure!(
        container.json.len() <= MAX_JSON,
        "model JSON exceeds budget"
    );
    let mut root: Value = serde_json::from_slice(&container.json).context("foreground GLB JSON")?;
    ensure!(
        root["buffers"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|b| b.get("uri").is_none())
            && root["images"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|i| i.get("uri").is_none()),
        "external model URIs unsupported"
    );
    let views = root["bufferViews"]
        .as_array()
        .context("model bufferViews missing")?;
    ensure!(views.len() <= MAX_VIEWS, "model view budget exceeded");
    if !views.iter().any(|v| v["extensions"].get(EXT).is_some()) {
        ensure!(
            purpose == Purpose::Generic,
            "qualified avatar requires source meshopt streams"
        );
        let parsed = gltf::Gltf::from_slice(bytes).context("foreground GLB")?;
        return Ok((root, Bin::Raw(parsed.blob.context("GLB BIN chunk")?)));
    }
    for extension in root["extensionsRequired"].as_array().into_iter().flatten() {
        ensure!(
            extension == EXT
                || (purpose == Purpose::Avatar
                    && matches!(
                        extension.as_str(),
                        Some("KHR_mesh_quantization" | "KHR_texture_basisu")
                    )),
            "unsupported required model extension"
        );
    }
    let buffers = root["buffers"]
        .as_array()
        .context("meshopt buffers missing")?;
    ensure!(
        buffers.len() == 2,
        "meshopt model requires embedded source and virtual fallback buffers"
    );
    ensure!(
        buffers.iter().all(|b| b.get("uri").is_none()),
        "external model buffers unsupported"
    );
    ensure!(
        buffers[1]["extensions"][EXT]["fallback"] == true,
        "meshopt virtual buffer missing fallback marker"
    );
    let input = container.bin.as_deref().context("GLB BIN chunk")?;
    let source_length = number(&buffers[0], "byteLength")?;
    ensure!(
        source_length <= input.len() && input.len() - source_length <= 3,
        "GLB source buffer length disagrees"
    );
    if purpose == Purpose::Avatar {
        super::avatar::preflight(&root, input)?;
    }
    let fallback_length = number(&buffers[1], "byteLength")?;
    ensure!(
        fallback_length <= budget,
        "meshopt fallback buffer exceeds budget"
    );
    let mut plans = Vec::with_capacity(views.len());
    let mut output_length = 0_usize;
    let mut destinations = Vec::with_capacity(views.len());
    for view in views {
        let length = number(view, "byteLength")?;
        ensure!(length > 0, "empty meshopt view");
        let compressed = view["extensions"].get(EXT);
        let (source, count, stride, attributes, filter) = if let Some(ext) = compressed {
            ensure!(
                number(view, "buffer")? == 1 && number(ext, "buffer")? == 0,
                "unsupported meshopt buffer mapping"
            );
            let count = number(ext, "count")?;
            let stride = number(ext, "byteStride")?;
            ensure!(
                count > 0 && count.checked_mul(stride) == Some(length),
                "meshopt count/stride disagrees with view"
            );
            let (attributes, filter) = match ext["mode"].as_str() {
                Some("ATTRIBUTES") => {
                    let filter = match ext["filter"].as_str().unwrap_or("NONE") {
                        "EXPONENTIAL" if stride == 12 => Filter::Exponential,
                        "NONE" if purpose == Purpose::FormedSedan && stride == 4 => Filter::None,
                        "NONE" if purpose == Purpose::Avatar && matches!(stride, 4 | 8 | 64) => {
                            Filter::None
                        }
                        "OCTAHEDRAL" if purpose == Purpose::Avatar && stride == 4 => {
                            Filter::Octahedral
                        }
                        _ => bail!("unsupported meshopt attribute stride/filter"),
                    };
                    (true, filter)
                }
                Some("TRIANGLES") => {
                    ensure!(
                        stride == 2
                            && count.is_multiple_of(3)
                            && ext.get("filter").is_none_or(|f| f == "NONE"),
                        "unsupported meshopt triangle stride/filter"
                    );
                    (false, Filter::None)
                }
                _ => bail!("unsupported meshopt mode"),
            };
            ensure!(
                if attributes {
                    view.get("byteStride").is_none() || number(view, "byteStride")? == stride
                } else {
                    view.get("byteStride").is_none()
                },
                "meshopt view stride disagrees with stream"
            );
            let encoded_length = number(ext, "byteLength")?;
            ensure!(encoded_length > 0, "empty meshopt stream");
            let target = span(optional(view, "byteOffset")?, length, fallback_length)?;
            ensure!(
                target.start.is_multiple_of(4),
                "unaligned meshopt fallback view"
            );
            destinations.push(target);
            (
                span(optional(ext, "byteOffset")?, encoded_length, source_length)?,
                count,
                stride,
                attributes,
                filter,
            )
        } else {
            ensure!(
                number(view, "buffer")? == 0,
                "uncompressed meshopt fallback view unsupported"
            );
            (
                span(optional(view, "byteOffset")?, length, source_length)?,
                0,
                0,
                false,
                Filter::None,
            )
        };
        let destination = span(output_length, length, budget)?;
        output_length = destination
            .end
            .checked_add(3)
            .context("meshopt aligned size overflow")?
            & !3;
        ensure!(
            output_length <= budget,
            "aggregate decoded meshopt budget exceeded"
        );
        plans.push(Plan {
            source,
            destination,
            count,
            stride,
            compressed: compressed.is_some(),
            attributes,
            filter,
        });
    }
    destinations.sort_by_key(|r| r.start);
    ensure!(
        destinations.windows(2).all(|r| r[0].end <= r[1].start),
        "overlapping meshopt fallback views"
    );
    let accessors = root["accessors"]
        .as_array()
        .context("meshopt accessors missing")?;
    ensure!(
        accessors.len() <= MAX_VIEWS,
        "meshopt accessor budget exceeded"
    );
    for accessor in accessors {
        ensure!(
            accessor.get("sparse").is_none()
                && (purpose == Purpose::Avatar
                    || !accessor["normalized"].as_bool().unwrap_or(false)),
            "unsupported meshopt accessor layout"
        );
        let (size, alignment) = match (
            accessor["type"].as_str(),
            number(accessor, "componentType")?,
        ) {
            (Some("VEC3"), 5126) => (12, 4),
            (Some("SCALAR"), 5123) => (2, 2),
            (Some("SCALAR"), 5126) if purpose == Purpose::FormedSedan => (4, 4),
            (Some("VEC2"), 5123)
                if purpose == Purpose::Avatar && accessor["normalized"] == true =>
            {
                (4, 2)
            }
            (Some("VEC2"), 5126) if purpose == Purpose::Avatar => (8, 4),
            (Some("VEC3"), 5122)
                if purpose == Purpose::Avatar && accessor["normalized"] == true =>
            {
                (6, 2)
            }
            (Some("VEC3"), 5120)
                if purpose == Purpose::Avatar && accessor["normalized"] == true =>
            {
                (3, 1)
            }
            (Some("VEC4"), 5121) if purpose == Purpose::Avatar => (4, 1),
            (Some("MAT4"), 5126) if purpose == Purpose::Avatar => (64, 4),
            _ => bail!("unsupported meshopt accessor type"),
        };
        let count = number(accessor, "count")?;
        ensure!(count > 0, "empty meshopt accessor");
        let offset = optional(accessor, "byteOffset")?;
        if accessor.get("bufferView").is_none() && purpose == Purpose::Avatar {
            // glTF initializes a non-sparse accessor without a view to zero.
            // M013 uses these for neutral morph deltas. The avatar preparer
            // separately admits only inactive morph targets, never base data.
            ensure!(
                accessor["type"] == "VEC3"
                    && accessor["componentType"] == 5122
                    && accessor["normalized"] == true
                    && offset == 0
                    && count.checked_mul(size).is_some_and(|n| n <= budget),
                "unsupported avatar zero accessor"
            );
            continue;
        }
        let view = views
            .get(number(accessor, "bufferView")?)
            .context("meshopt accessor view out of bounds")?;
        let stride = if view.get("byteStride").is_some() {
            number(view, "byteStride")?
        } else {
            size
        };
        ensure!(
            offset.is_multiple_of(alignment) && stride >= size && stride.is_multiple_of(alignment),
            "unaligned meshopt accessor"
        );
        let length = (count - 1)
            .checked_mul(stride)
            .and_then(|n| n.checked_add(size))
            .context("meshopt accessor size overflow")?;
        span(offset, length, number(view, "byteLength")?)?;
    }
    // All dimensions, aligned aggregate storage and accessors are bounded before
    // this allocation. Vec<u32> guarantees the C++ filter's word alignment.
    let output = decode_streams(input, &plans, output_length)?;
    for (view, plan) in root["bufferViews"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(plans)
    {
        view["buffer"] = json!(0);
        view["byteOffset"] = json!(plan.destination.start);
        if let Some(extensions) = view["extensions"].as_object_mut() {
            extensions.remove(EXT);
        }
    }
    root["buffers"] = json!([{"byteLength":output_length}]);
    for field in ["extensionsRequired", "extensionsUsed"] {
        if let Some(v) = root[field].as_array_mut() {
            v.retain(|v| v != EXT);
        }
    }
    Ok((root, Bin::Aligned(output)))
}
#[cfg(target_arch = "wasm32")]
fn decode_streams(input: &[u8], plans: &[Plan], output_length: usize) -> Result<Vec<u32>> {
    // Validate the codec child BEFORE allocating either output or bridge copies.
    for plan in plans.iter().filter(|p|p.compressed) {
        let bound=(plan.count.checked_add(3).context("Source codec count")? & !3)
            .checked_mul(plan.stride).and_then(|n|n.checked_add(plan.source.len()))
            .context("Source codec child overflow")?;
        ensure!(bound<=super::meshopt_browser::CODEC_CALL_BYTES,"Source meshopt codec child exceeds prepaid bound");
    }
    let mut output=vec![0u32;output_length/4];
    for plan in plans {
        let destination=&mut bytemuck::cast_slice_mut::<u32,u8>(&mut output)[plan.destination.clone()];
        let source=&input[plan.source.clone()];
        if !plan.compressed {destination.copy_from_slice(source);continue;}
        super::meshopt_browser::decode(destination,source,plan.count,plan.stride,plan.attributes,
            match plan.filter {Filter::None=>"NONE",Filter::Exponential=>"EXPONENTIAL",Filter::Octahedral=>"OCTAHEDRAL"})?;
    }
    Ok(output)
}
#[cfg(not(target_arch = "wasm32"))]
fn decode_oct4(bytes: &mut [u8]) -> Result<()> {
    // meshoptimizer's scalar octahedral equations (vertexfilter.cpp, MIT,
    // Arseny Kapoulkine). The native SSE rsqrt approximation changes some
    // quantized normals by1; this source scalar path matches the shipped WASM.
    for n in bytes.as_chunks_mut::<4>().0 {
        let (mut x, mut y) = (f32::from(n[0] as i8), f32::from(n[1] as i8));
        let z = f32::from(n[2] as i8) - x.abs() - y.abs();
        let t = z.min(0.);
        x += if x >= 0. { t } else { -t };
        y += if y >= 0. { t } else { -t };
        let length = (x * x + y * y + z * z).sqrt();
        ensure!(
            length > 0. && length.is_finite(),
            "invalid octahedral source normal"
        );
        let scale = 127. / length;
        n[0] = (x * scale).round() as i8 as u8;
        n[1] = (y * scale).round() as i8 as u8;
        n[2] = (z * scale).round() as i8 as u8;
    }
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
fn decode_streams(input: &[u8], plans: &[Plan], output_length: usize) -> Result<Vec<u32>> {
    let mut output = vec![0_u32; output_length / 4];
    for plan in plans {
        let destination =
            &mut bytemuck::cast_slice_mut::<u32, u8>(&mut output)[plan.destination.clone()];
        let source = &input[plan.source.clone()];
        if !plan.compressed {
            destination.copy_from_slice(source);
            continue;
        }
        // SAFETY: aligned, disjoint, preflighted destinations and source ranges;
        // count/stride/filter combinations are exactly those supported above.
        let status = unsafe {
            if plan.attributes {
                meshopt::ffi::meshopt_decodeVertexBuffer(
                    destination.as_mut_ptr().cast(),
                    plan.count,
                    plan.stride,
                    source.as_ptr(),
                    source.len(),
                )
            } else {
                meshopt::ffi::meshopt_decodeIndexBuffer(
                    destination.as_mut_ptr().cast(),
                    plan.count,
                    plan.stride,
                    source.as_ptr(),
                    source.len(),
                )
            }
        };
        ensure!(status == 0, "meshopt stream decode failed: {status}");
        if plan.attributes {
            unsafe {
                match plan.filter {
                    Filter::None => {}
                    Filter::Exponential => meshopt::ffi::meshopt_decodeFilterExp(
                        destination.as_mut_ptr().cast(),
                        plan.count,
                        plan.stride,
                    ),
                    Filter::Octahedral => decode_oct4(destination)?,
                }
            }
        }
    }
    Ok(output)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use serde::Deserialize;
    fn asset() -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/hatch-street.glb"),
        )
        .unwrap()
    }
    #[test]
    fn formed_cavity_is_separately_admitted_without_relaxing_generic_model() {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/sedan-street.glb"),
        )
        .unwrap();
        assert!(load(&bytes).is_err());
        let decoded = load_formed_sedan(&bytes).unwrap();
        assert_eq!(decoded.bin().len(), 2352768);
        assert_eq!(
            crate::asset_hash::sha256(decoded.bin()),
            [
                0x26, 0x3d, 0x9d, 0x72, 0x4f, 0x3d, 0x86, 0xf9, 0xef, 0xd0, 0x63, 0x56, 0xce, 0x73,
                0xd1, 0xab, 0xe9, 0x2d, 0xc5, 0xef, 0xea, 0x61, 0x33, 0xc5, 0x90, 0x41, 0xc8, 0x6c,
                0x3d, 0x21, 0x4b, 0xd1
            ]
        );
        assert!(
            decoded.json["meshes"][0]["primitives"][0]["attributes"]
                .get("_CAVITY")
                .is_some()
        );
        let container = gltf::binary::Glb::from_slice(&bytes).unwrap();
        let mut root: Value = serde_json::from_slice(&container.json).unwrap();
        let bin = container.bin.unwrap();
        let view = root["bufferViews"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|v| v["extensions"][EXT]["byteStride"] == 4)
            .unwrap();
        view["extensions"][EXT]["filter"] = json!("QUATERNION");
        assert!(load_formed_sedan(&repack(&root, &bin)).is_err());
    }
    #[derive(Deserialize)]
    struct Accessor {
        r#type: String,
        component_type: u32,
        count: usize,
        values: Vec<f32>,
    }
    #[derive(Deserialize)]
    struct Golden {
        lengths: Vec<usize>,
        accessors: Vec<Accessor>,
    }
    #[test]
    fn every_view_and_accessor_matches_actual_three_meshopt_decoder() {
        let model = load(&asset()).unwrap();
        let golden: Golden = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../../tests/fixtures/meshopt-accessors.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        let bytes = crate::unpack(include_bytes!(
            "../../../../tests/fixtures/meshopt-views.bin.gz"
        ))
        .unwrap();
        assert_eq!(&bytes[..4], b"MOP1");
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 187);
        assert_eq!(model.bin().len(), 677040);
        assert_eq!(model.bin().as_ptr().align_offset(4), 0);
        let mut at = 8;
        for (i, view) in model.views().enumerate() {
            let length = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
            at += 4;
            assert_eq!(length, golden.lengths[i]);
            assert_eq!(view.length(), length);
            assert_eq!(
                &model.bin()[view.offset()..view.offset() + view.length()],
                &bytes[at..at + length],
                "source view{i}"
            );
            at += length;
        }
        assert_eq!(at, bytes.len());
        for (a, want) in model.accessors().zip(golden.accessors) {
            assert_eq!(a.count(), want.count);
            let actual: Vec<f32> = if want.r#type == "VEC3" {
                assert_eq!(want.component_type, 5126);
                gltf::accessor::Iter::<[f32; 3]>::new(a, |_| Some(model.bin()))
                    .unwrap()
                    .flatten()
                    .collect()
            } else {
                assert_eq!(want.component_type, 5123);
                gltf::accessor::Iter::<u16>::new(a, |_| Some(model.bin()))
                    .unwrap()
                    .map(f32::from)
                    .collect()
            };
            assert_eq!(actual, want.values);
        }
        // This only prepares raw formed nodes; canonical base pivots and the
        // source procedural close-car additions still gate native replacement.
        super::super::Model::decode(&asset(), false).unwrap();
    }
    fn repack(root: &Value, bin: &[u8]) -> Vec<u8> {
        let mut json = serde_json::to_vec(root).unwrap();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut result = Vec::new();
        let length = 12 + 8 + json.len() + 8 + bin.len();
        result.extend_from_slice(b"glTF");
        result.extend_from_slice(&2_u32.to_le_bytes());
        result.extend_from_slice(&(length as u32).to_le_bytes());
        result.extend_from_slice(&(json.len() as u32).to_le_bytes());
        result.extend_from_slice(b"JSON");
        result.extend_from_slice(&json);
        result.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        result.extend_from_slice(b"BIN\0");
        result.extend_from_slice(bin);
        result
    }
    #[test]
    fn malformed_metadata_and_encoded_streams_fail_without_unbounded_outputs() {
        let bytes = asset();
        let container = gltf::binary::Glb::from_slice(&bytes).unwrap();
        let base: Value = serde_json::from_slice(&container.json).unwrap();
        let bin = container.bin.unwrap();
        let reject = |root: Value| assert!(load(&repack(&root, &bin)).is_err());
        let mut root = base.clone();
        root["buffers"][0]["uri"] = json!("external.bin");
        reject(root);
        let mut root = base.clone();
        root["images"] = json!([{"uri":"external.webp"}]);
        reject(root);
        let mut root = base.clone();
        root["extensionsRequired"] = json!(["EXT_meshopt_compression", "KHR_mesh_quantization"]);
        reject(root);
        let mut root = base.clone();
        root["buffers"][1]["byteLength"] = json!(crate::MAX_ASSET_BYTES + 1);
        reject(root);
        let mut root = base.clone();
        root["bufferViews"][0]["extensions"][EXT]["count"] = json!(0);
        reject(root);
        let mut root = base.clone();
        root["bufferViews"][0]["extensions"][EXT]["byteStride"] = json!(0);
        reject(root);
        let mut root = base.clone();
        root["bufferViews"][0]["extensions"][EXT]["filter"] = json!("OCTAHEDRAL");
        reject(root);
        let mut root = base.clone();
        root["bufferViews"][0]["extensions"][EXT]["mode"] = json!("INDICES");
        reject(root);
        let mut root = base.clone();
        root["bufferViews"][0]["extensions"][EXT]["byteOffset"] = json!(u64::MAX);
        reject(root);
        let mut root = base.clone();
        root["bufferViews"][0]["byteLength"] = json!(1);
        reject(root);
        let mut root = base.clone();
        root["bufferViews"][0]["byteOffset"] = json!(4);
        reject(root);
        let mut root = base.clone();
        root["accessors"][0]["count"] = json!(u64::MAX);
        reject(root);
        let mut root = base.clone();
        root["accessors"][0]["bufferView"] = json!(9999);
        reject(root);
        let mut root = base.clone();
        root["bufferViews"] = Value::Array(vec![base["bufferViews"][0].clone(); MAX_VIEWS + 1]);
        reject(root);
        let mut root = base.clone();
        root["extras"] = json!({"padding":"x".repeat(MAX_JSON)});
        reject(root);
        // A huge virtual stream followed by an uncompressed source view must
        // hit aggregate output validation before invoking the codec or allocating.
        let mut root = base.clone();
        let length = (crate::MAX_ASSET_BYTES / 12) * 12;
        root["buffers"][1]["byteLength"] = json!(crate::MAX_ASSET_BYTES);
        root["bufferViews"] = json!([
            {"buffer":1,"byteOffset":0,"byteLength":length,"extensions":{"EXT_meshopt_compression":{"buffer":0,"byteOffset":0,"byteLength":1425,"byteStride":12,"count":length/12,"mode":"ATTRIBUTES","filter":"EXPONENTIAL"}}},
            {"buffer":0,"byteOffset":0,"byteLength":8}
        ]);
        reject(root);
        let mut root = base.clone();
        root["nodes"][4]["children"] = json!([99999]);
        reject(root);
        let mut corrupt = bin.to_vec();
        corrupt[0] = 0;
        assert!(load(&repack(&base, &corrupt)).is_err());
        // Reusing one small source accessor across many nodes may expand far
        // beyond its BIN size. Model preparation must reject before vertex work.
        let mut instanced = base.clone();
        for _ in 0..500 {
            let index = instanced["nodes"].as_array().unwrap().len();
            instanced["nodes"]
                .as_array_mut()
                .unwrap()
                .push(json!({"mesh":4}));
            instanced["nodes"][4]["children"]
                .as_array_mut()
                .unwrap()
                .push(json!(index));
        }
        let error = super::super::Model::decode(&repack(&instanced, &bin), false)
            .err()
            .expect("expanded instancing budget");
        assert!(
            error
                .to_string()
                .contains("expanded actor geometry exceeds budget")
        );
    }

    #[test]
    fn avatar_views_match_actual_three_decoder_without_relaxing_generic_path() {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/rocketbox/female-adult-01.glb"),
        )
        .unwrap();
        assert!(load(&bytes).is_err());
        let source = load_avatar(&bytes).unwrap();
        let golden = crate::unpack(include_bytes!(
            "../../../../tests/fixtures/avatar-views.bin.gz"
        ))
        .unwrap();
        assert_eq!(&golden[..4], b"AVV1");
        assert_eq!(u32::from_le_bytes(golden[4..8].try_into().unwrap()), 550);
        let mut at = 8;
        for (i, view) in source.json["bufferViews"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let len = u32::from_le_bytes(golden[at..at + 4].try_into().unwrap()) as usize;
            at += 4;
            let start = number(view, "byteOffset").unwrap();
            assert_eq!(number(view, "byteLength").unwrap(), len);
            assert_eq!(
                &source.bin()[start..start + len],
                &golden[at..at + len],
                "source avatar view{i}"
            );
            at += len;
        }
        assert_eq!(at, golden.len());
        assert!(source.bin().len() <= MAX_AVATAR_VIEWS_BYTES);
        let glb = gltf::binary::Glb::from_slice(&bytes).unwrap();
        let root: Value = serde_json::from_slice(&glb.json).unwrap();
        let bin = glb.bin.unwrap();
        let reject = |root: Value| assert!(load_avatar(&repack(&root, &bin)).is_err());
        let mut bad = root.clone();
        bad["nodes"] = json!(vec![root["nodes"][0].clone(); 257]);
        assert!(
            load_avatar(&repack(&bad, &bin))
                .err()
                .unwrap()
                .to_string()
                .contains("nodes count budget")
        );
        let mut bad = root.clone();
        bad["skins"][0]["joints"].as_array_mut().unwrap().pop();
        reject(bad);
        let mut bad = root.clone();
        bad["bufferViews"][0]["extensions"][EXT]["filter"] = json!("QUATERNION");
        reject(bad);
        let mut bad = root.clone();
        bad["extensionsRequired"]
            .as_array_mut()
            .unwrap()
            .push(json!("KHR_unknown_material"));
        reject(bad);
        let mut bad = root.clone();
        bad["accessors"][0]["count"] = json!(u64::MAX);
        reject(bad);
        let mut bad = root.clone();
        bad["images"][0]["uri"] = json!("outside.ktx2");
        reject(bad);
        let mut bad = root.clone();
        bad["buffers"][1]["byteLength"] = json!(MAX_AVATAR_VIEWS_BYTES + 1);
        reject(bad);
    }
}
