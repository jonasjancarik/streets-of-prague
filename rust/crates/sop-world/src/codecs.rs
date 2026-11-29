//! Stage 1 format compatibility spike; not the shipping model/texture loader yet.
#[cfg(not(target_arch = "wasm32"))]
use crate::MAX_ASSET_BYTES;
#[cfg(not(target_arch = "wasm32"))]
use anyhow::{Context, ensure};
use anyhow::{Result, bail};
#[cfg(not(target_arch = "wasm32"))]
use serde_json::Value;

#[derive(Debug, Default)]
pub struct CodecReport {
    pub meshes: usize,
    pub meshopt_streams: usize,
    pub images: usize,
}
#[cfg(not(target_arch = "wasm32"))]
fn number(value: &Value, key: &str) -> Result<usize> {
    usize::try_from(
        value[key]
            .as_u64()
            .with_context(|| format!("missing {key}"))?,
    )
    .context("offset overflow")
}
#[cfg(not(target_arch = "wasm32"))]
fn span(bytes: &[u8], start: usize, len: usize) -> Result<&[u8]> {
    bytes
        .get(start..start.checked_add(len).context("range overflow")?)
        .context("GLB range out of bounds")
}
#[cfg(target_arch = "wasm32")]
pub fn probe_glb(_bytes: &[u8]) -> Result<CodecReport> {
    bail!(
        "native C++ codec probe is unavailable in Wasm; browser codec qualification remains a separate gate"
    )
}
#[cfg(not(target_arch = "wasm32"))]
pub fn probe_glb(bytes: &[u8]) -> Result<CodecReport> {
    ensure!(bytes.len() <= MAX_ASSET_BYTES, "GLB exceeds probe budget");
    let model = gltf::Gltf::from_slice_without_validation(bytes).context("glTF container")?;
    let bin = model.blob.as_deref().context("GLB has no BIN chunk")?;
    ensure!(bytes.len() >= 20, "short GLB header");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
    let json: Value = serde_json::from_slice(span(bytes, 20, json_len)?)?;
    let mut report = CodecReport {
        meshes: model.meshes().count(),
        ..Default::default()
    };
    for extension in json["extensionsRequired"].as_array().into_iter().flatten() {
        ensure!(
            matches!(
                extension.as_str(),
                Some(
                    "EXT_meshopt_compression"
                        | "KHR_mesh_quantization"
                        | "EXT_texture_webp"
                        | "KHR_texture_basisu"
                )
            ),
            "unprobed required extension: {extension}"
        );
    }
    for view in json["bufferViews"].as_array().into_iter().flatten() {
        let ext = &view["extensions"]["EXT_meshopt_compression"];
        if ext.is_null() {
            continue;
        }
        ensure!(
            number(ext, "buffer")? == 0,
            "external meshopt buffer not covered by probe"
        );
        let source = span(bin, number(ext, "byteOffset")?, number(ext, "byteLength")?)?;
        let count = number(ext, "count")?;
        let stride = number(ext, "byteStride")?;
        let length = count.checked_mul(stride).context("meshopt size overflow")?;
        ensure!(
            length <= MAX_ASSET_BYTES && count > 0,
            "meshopt stream exceeds budget or empty"
        );
        // Filters and index decoders may read 16/32-bit words: guarantee alignment.
        let mut destination = vec![0_u32; length.div_ceil(4)];
        let mode = ext["mode"].as_str().context("meshopt mode")?;
        // SAFETY: input and output ranges are bounded above. Each decoder's stride
        // constraints are checked here, and the library validates encoded input.
        let status = unsafe {
            match mode {
                "ATTRIBUTES" => {
                    ensure!(
                        (4..=256).contains(&stride) && stride % 4 == 0,
                        "invalid vertex stride"
                    );
                    meshopt::ffi::meshopt_decodeVertexBuffer(
                        destination.as_mut_ptr().cast(),
                        count,
                        stride,
                        source.as_ptr(),
                        source.len(),
                    )
                }
                "TRIANGLES" => {
                    ensure!(
                        (stride == 2 || stride == 4) && count % 3 == 0,
                        "invalid triangle stream"
                    );
                    meshopt::ffi::meshopt_decodeIndexBuffer(
                        destination.as_mut_ptr().cast(),
                        count,
                        stride,
                        source.as_ptr(),
                        source.len(),
                    )
                }
                "INDICES" => {
                    ensure!(stride == 2 || stride == 4, "invalid index stride");
                    meshopt::ffi::meshopt_decodeIndexSequence(
                        destination.as_mut_ptr().cast(),
                        count,
                        stride,
                        source.as_ptr(),
                        source.len(),
                    )
                }
                _ => bail!("unprobed meshopt mode {mode}"),
            }
        };
        ensure!(status == 0, "meshopt decode failed: {status}");
        // Filtering is part of decoding, even though this spike doesn't upload meshes.
        let filter = ext["filter"].as_str().unwrap_or("NONE");
        ensure!(
            filter == "NONE" || mode == "ATTRIBUTES",
            "meshopt filters require attributes"
        );
        unsafe {
            match filter {
                "NONE" => {}
                "OCTAHEDRAL" => {
                    ensure!(stride == 4 || stride == 8, "octahedral stride");
                    meshopt::ffi::meshopt_decodeFilterOct(
                        destination.as_mut_ptr().cast(),
                        count,
                        stride,
                    );
                }
                "QUATERNION" => {
                    ensure!(stride == 8, "quaternion stride");
                    meshopt::ffi::meshopt_decodeFilterQuat(
                        destination.as_mut_ptr().cast(),
                        count,
                        stride,
                    );
                }
                "EXPONENTIAL" => {
                    ensure!(stride % 4 == 0, "exponential stride");
                    meshopt::ffi::meshopt_decodeFilterExp(
                        destination.as_mut_ptr().cast(),
                        count,
                        stride,
                    );
                }
                _ => bail!("unprobed meshopt filter {filter}"),
            }
        }
        report.meshopt_streams += 1;
    }
    for image in json["images"].as_array().into_iter().flatten() {
        let view = &json["bufferViews"][number(image, "bufferView")?];
        let data = span(
            bin,
            view["byteOffset"].as_u64().unwrap_or(0) as usize,
            number(view, "byteLength")?,
        )?;
        if image["mimeType"] == "image/ktx2" {
            let texture =
                basisu::Transcoder::new(data).map_err(|e| anyhow::anyhow!("KTX2: {e:?}"))?;
            let rgba = texture
                .transcode(0, basisu::TargetFormat::Rgba32, basisu::DecodeFlags::NONE)
                .map_err(|e| anyhow::anyhow!("KTX2 transcode: {e:?}"))?;
            ensure!(!rgba.is_empty(), "empty KTX2 output");
        } else {
            let image = image::load_from_memory(data)?;
            ensure!(image.width() > 0 && image.height() > 0, "empty image");
        }
        report.images += 1;
    }
    Ok(report)
}
