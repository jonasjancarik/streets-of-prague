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
impl Deref for DecodedGlb {
    type Target = gltf::Document;
    fn deref(&self) -> &Self::Target {
        &self.document
    }
}
impl DecodedGlb {
    pub fn bin(&self) -> &[u8] {
        match &self.bin {
            Bin::Raw(v) => v,
            Bin::Aligned(v) => bytemuck::cast_slice(v),
        }
    }
}
// Browser preflights the same source metadata before its explicit decoder gate.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct Plan {
    source: Range<usize>,
    destination: Range<usize>,
    count: usize,
    stride: usize,
    compressed: bool,
    attributes: bool,
}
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
    ensure!(
        bytes.len() <= crate::MAX_ASSET_BYTES,
        "model exceeds byte budget"
    );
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
        let parsed = gltf::Gltf::from_slice(bytes).context("foreground GLB")?;
        return Ok(DecodedGlb {
            document: parsed.document,
            bin: Bin::Raw(parsed.blob.context("GLB BIN chunk")?),
        });
    }
    for extension in root["extensionsRequired"].as_array().into_iter().flatten() {
        ensure!(extension == EXT, "unsupported required model extension");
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
    let fallback_length = number(&buffers[1], "byteLength")?;
    ensure!(
        fallback_length <= crate::MAX_ASSET_BYTES,
        "meshopt fallback buffer exceeds budget"
    );
    let mut plans = Vec::with_capacity(views.len());
    let mut output_length = 0_usize;
    let mut destinations = Vec::with_capacity(views.len());
    for view in views {
        let length = number(view, "byteLength")?;
        ensure!(length > 0, "empty meshopt view");
        let compressed = view["extensions"].get(EXT);
        let (source, count, stride, attributes) = if let Some(ext) = compressed {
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
            let attributes = match ext["mode"].as_str() {
                Some("ATTRIBUTES") => {
                    ensure!(
                        stride == 12 && ext["filter"] == "EXPONENTIAL",
                        "unsupported meshopt attribute stride/filter"
                    );
                    true
                }
                Some("TRIANGLES") => {
                    ensure!(
                        stride == 2
                            && count.is_multiple_of(3)
                            && ext.get("filter").is_none_or(|f| f == "NONE"),
                        "unsupported meshopt triangle stride/filter"
                    );
                    false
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
            )
        };
        let destination = span(output_length, length, crate::MAX_ASSET_BYTES)?;
        output_length = destination
            .end
            .checked_add(3)
            .context("meshopt aligned size overflow")?
            & !3;
        ensure!(
            output_length <= crate::MAX_ASSET_BYTES,
            "aggregate decoded meshopt budget exceeded"
        );
        plans.push(Plan {
            source,
            destination,
            count,
            stride,
            compressed: compressed.is_some(),
            attributes,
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
            accessor.get("sparse").is_none() && !accessor["normalized"].as_bool().unwrap_or(false),
            "unsupported meshopt accessor layout"
        );
        let view = views
            .get(number(accessor, "bufferView")?)
            .context("meshopt accessor view out of bounds")?;
        let (size, alignment) = match (
            accessor["type"].as_str(),
            number(accessor, "componentType")?,
        ) {
            (Some("VEC3"), 5126) => (12, 4),
            (Some("SCALAR"), 5123) => (2, 2),
            _ => bail!("unsupported meshopt accessor type"),
        };
        let count = number(accessor, "count")?;
        ensure!(count > 0, "empty meshopt accessor");
        let offset = optional(accessor, "byteOffset")?;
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
    let typed: gltf::json::Root =
        serde_json::from_value(root).context("expanded meshopt document")?;
    let document = gltf::Document::from_json(typed).context("invalid expanded meshopt document")?;
    Ok(DecodedGlb {
        document,
        bin: Bin::Aligned(output),
    })
}
#[cfg(target_arch = "wasm32")]
fn decode_streams(_input: &[u8], _plans: &[Plan], _output_length: usize) -> Result<Vec<u32>> {
    bail!(
        "compressed foreground models require the browser meshopt decoder; native-only decoder available"
    )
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
                meshopt::ffi::meshopt_decodeFilterExp(
                    destination.as_mut_ptr().cast(),
                    plan.count,
                    plan.stride,
                );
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
}
