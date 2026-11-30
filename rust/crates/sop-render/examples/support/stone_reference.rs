//! Canonical frozen reference reader for the private probe. No renderer/device.
//! The 64MiB limit is decoded fixture input, not a general JSON heap ceiling.
use super::{
    building_stone_frame::StoneTransforms,
    building_stone_world::{self, FacadeInput, Limits, PreparedFacade, SourceIdentity},
    canonical_hash,
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};
pub const BUNDLE_SHA: &[u8; 64] =
    b"db616652a00dbcf6690de577dc8465d4d4506bccd2484d0f8ef42ce081622b6b";
const FIELDS: [&str; 12] = [
    "position",
    "normal",
    "color",
    "facade",
    "sky",
    "detail",
    "footShade",
    "steps",
    "plateMounts",
    "plaqueMounts",
    "doorPlates",
    "boards",
];
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn sha(bytes: &[u8], expected: &str) -> Result<()> {
    ensure!(
        hex(&canonical_hash::sha256(bytes)) == expected,
        "reference SHA256 mismatch"
    );
    Ok(())
}
pub fn base64(text: &str, cap: usize) -> Result<Vec<u8>> {
    ensure!(
        text.len().is_multiple_of(4) && text.len() <= cap.div_ceil(3) * 4,
        "reference base64 input cap"
    );
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let val = |x: u8| -> Result<u32> {
        Ok(match x {
            b'A'..=b'Z' => u32::from(x - b'A'),
            b'a'..=b'z' => u32::from(x - b'a' + 26),
            b'0'..=b'9' => u32::from(x - b'0' + 52),
            b'+' => 62,
            b'/' => 63,
            _ => anyhow::bail!("invalid reference base64 alphabet"),
        })
    };
    for (i, q) in text.as_bytes().as_chunks::<4>().0.iter().enumerate() {
        let last = (i + 1) * 4 == text.len();
        let a = val(q[0])?;
        let b = val(q[1])?;
        let pad = usize::from(q[2] == b'=') + usize::from(q[3] == b'=');
        ensure!(pad == 0 || last, "reference base64 interior padding");
        ensure!(q[2] != b'=' || q[3] == b'=', "reference base64 padding");
        let c = if q[2] == b'=' { 0 } else { val(q[2])? };
        let d = if q[3] == b'=' { 0 } else { val(q[3])? };
        ensure!(
            (pad != 2 || b & 15 == 0) && (pad != 1 || c & 3 == 0),
            "reference base64 noncanonical pad bits"
        );
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad == 0 {
            out.push(n as u8);
        }
    }
    ensure!(out.len() <= cap, "reference decoded output cap");
    Ok(out)
}
pub fn array<const N: usize>(v: &Value) -> Result<[f64; N]> {
    let a = v.as_array().context("reference numeric array")?;
    ensure!(a.len() == N, "reference array size");
    let mut out = [0.; N];
    for (i, v) in a.iter().enumerate() {
        out[i] = v.as_f64().context("reference number")?;
        ensure!(out[i].is_finite(), "reference nonfinite");
    }
    Ok(out)
}
pub fn field(capture: &Value, name: &str) -> Result<Vec<u8>> {
    let u = capture["uniforms"]
        .as_array()
        .context("source uniforms")?
        .iter()
        .filter(|u| u["name"] == name)
        .collect::<Vec<_>>();
    ensure!(u.len() == 1, "missing/ambiguous source field {name}");
    let u = u[0];
    let b = capture["uniform_buffer_writes"]
        .as_array()
        .context("source packed uniforms")?
        .iter()
        .find(|b| b["id"] == u["buffer_id"])
        .context("source active buffer")?;
    let bytes = b["bytes"].as_array().context("source packed bytes")?;
    let start = u["gpu_byte_offset"].as_u64().context("source offset")? as usize;
    let length = u["gpu_byte_length"].as_u64().context("source length")? as usize;
    ensure!(
        length <= 65536 && start.checked_add(length).is_some_and(|n| n <= bytes.len()),
        "source field bounds"
    );
    bytes[start..start + length]
        .iter()
        .map(|v| u8::try_from(v.as_u64().context("packed byte")?).context("packed byte range"))
        .collect()
}
pub struct Reference {
    pub data: Value,
}
impl Reference {
    pub fn load() -> Result<Self> {
        let encoded =
            include_bytes!("../../../../tests/fixtures/building-stone-source-gpu.json.gz");
        ensure!(
            encoded.len() == 1_089_159,
            "frozen reference encoded length"
        );
        let bytes = sop_world::unpack(encoded)?;
        ensure!(
            bytes.len() == 45_014_762
                && canonical_hash::sha256(&bytes) == canonical_hash::digest(BUNDLE_SHA),
            "whole decoded source bundle identity"
        );
        let data: Value = serde_json::from_slice(&bytes)?;
        let r = Self { data };
        r.validate()?;
        Ok(r)
    }
    pub fn validate(&self) -> Result<()> {
        let d = &self.data;
        ensure!(
            d["version"] == 1
                && d["source_capture"] == "stone-source-1796040500"
                && d["source_report_sha256"]
                    == "57cb7512e318836e5a057fa4e7e53f0b177104bb061bf2b72f150df16734133c",
            "frozen source provenance"
        );
        let gates = include_str!("../../../../tests/fixtures/building-stone-gpu-gates.json")
            .replace("\r\n", "\n");
        sha(
            gates.as_bytes(),
            d["gates_sha256"].as_str().context("policy SHA")?,
        )?;
        ensure!(
            d["gates"] == serde_json::from_str::<Value>(&gates)?,
            "frozen policy changed"
        );
        let report = &d["report"];
        for k in [
            "is_webgpu",
            "exact_device_identity",
            "wgsl_checked",
            "uniform_uploads_observed",
        ] {
            ensure!(
                report["backend"][k] == true,
                "actual source backend provenance"
            );
        }
        ensure!(
            report["session_complete"] == true
                && report["gpu_qualified"] == false
                && report["errors"].as_array().is_some_and(Vec::is_empty)
                && report["page_errors"].as_array().is_some_and(Vec::is_empty)
                && report["browser_messages"]
                    .as_array()
                    .is_some_and(Vec::is_empty),
            "source errors/incomplete session"
        );
        ensure!(
            report["reference_helper_hashes"]
                .as_object()
                .is_some_and(|m| m.len() == 7),
            "source helper provenance"
        );
        let programs = d["programs"].as_object().context("source programs")?;
        ensure!(programs.len() == 18, "source program count");
        for (h, p) in programs {
            let code = p.as_str().context("source WGSL")?;
            sha(code.as_bytes(), h)?;
            ensure!(
                !code.contains("#version")
                    && (code.contains("@vertex") || code.contains("@fragment")),
                "source WGSL backend"
            );
        }
        let jobs = self.jobs()?;
        ensure!(jobs.len() == 130, "all130 source jobs required");
        let mut names = BTreeSet::new();
        let (mut raw, mut encoded, mut matrices) = (0usize, 0usize, 0usize);
        for j in jobs {
            let name = j["name"].as_str().context("source job name")?;
            ensure!(
                names.insert(name) && name.starts_with("wall-") && !name.contains(['/', '\\']),
                "source job identity"
            );
            let c = &j["capture"];
            ensure!(
                c["extent"] == serde_json::json!([128, 128])
                    && c["repeat_uniform_bytes_exact"] == true
                    && c["camera"]["mesh_field_status"]["authoritative"] == false,
                "source dimensions/repeat/matrix authority"
            );
            for h in ["vertexShader", "fragmentShader"] {
                ensure!(
                    programs.contains_key(c["shaders"][h].as_str().context("program hash")?),
                    "missing source shader"
                );
            }
            let b = self.raw(j)?;
            raw += b.len();
            if c["kind"] == "hdr" {
                let b = base64(
                    j["encoded_base64"]
                        .as_str()
                        .context("source independent grade")?,
                    65536,
                )?;
                ensure!(b.len() == 65536, "source grade extent");
                sha(&b, j["encoded_sha256"].as_str().context("grade SHA")?)?;
                encoded += b.len();
            }
            for u in c["uniforms"].as_array().context("source uniforms")? {
                let typ = u["type"].as_str().unwrap_or("");
                let name = u["name"].as_str().unwrap_or("");
                if typ == "mat3" {
                    matrices += 1;
                    ensure!(
                        field(c, name)? == identity3(),
                        "source normal matrix is not identity"
                    );
                }
                if typ == "mat4" && !matches!(name, "cameraProjectionMatrix" | "cameraViewMatrix") {
                    ensure!(
                        field(c, name)? == identity4(),
                        "source model is not identity"
                    );
                }
            }
        }
        ensure!(
            raw == 28_442_624 && encoded == 2_818_048 && matrices == 118,
            "source aggregate/image/identity proof"
        );
        Ok(())
    }
    pub fn jobs(&self) -> Result<&Vec<Value>> {
        self.data["jobs"].as_array().context("source jobs")
    }
    pub fn raw(&self, j: &Value) -> Result<Vec<u8>> {
        let expected = if j["capture"]["kind"] == "hdr" {
            128 * 128 * 8
        } else {
            128 * 128 * 16
        };
        let b = base64(j["raw_base64"].as_str().context("source raw")?, expected)?;
        ensure!(b.len() == expected, "source raw extent");
        sha(&b, j["raw_sha256"].as_str().context("source raw SHA")?)?;
        Ok(b)
    }
    pub fn program<'a>(&'a self, c: &Value, stage: &str) -> Result<&'a str> {
        self.data["programs"][c["shaders"][stage].as_str().context("program key")?]
            .as_str()
            .context("source program")
    }
    pub fn companion<'a>(&'a self, job: &Value) -> Result<&'a Value> {
        let name = job["name"].as_str().context("source name")?;
        let kind = job["capture"]["kind"].as_str().context("source kind")?;
        let stem = name
            .strip_suffix(&format!("-{kind}"))
            .context("source case suffix")?;
        let target = format!("{stem}-hdr");
        self.jobs()?
            .iter()
            .find(|j| j["name"] == target)
            .context("source HDR companion")
    }
    pub fn transforms(&self, job: &Value) -> Result<StoneTransforms> {
        let c = &job["capture"];
        let hdr = &self.companion(job)?["capture"];
        let code = self.program(hdr, "fragmentShader")?;
        let after = code
            .rsplit("render.cameraViewMatrix * vec4<f32>( ( render.")
            .next()
            .context("source sun expression")?;
        let (position, rest) = after
            .split_once(" - render.")
            .context("source sun difference")?;
        let target = rest
            .split_whitespace()
            .next()
            .context("source sun target")?;
        StoneTransforms::captured(
            &field(c, "cameraProjectionMatrix")?,
            &field(c, "cameraViewMatrix")?,
            &field(hdr, position)?,
            &field(hdr, target)?,
            &identity4(),
            &identity3(),
            &identity3(),
        )
    }
    pub fn geometry(&self, directory: &Path) -> Result<Vec<PreparedFacade>> {
        let records = self.data["report"]["geometry"]["walls"]
            .as_array()
            .context("source geometry")?;
        ensure!(records.len() == 40, "complete40 source wall packets");
        let mut walls = Vec::new();
        for r in records {
            let stem = r["stem"].as_str().context("source wall stem")?;
            ensure!(
                stem.len() == 9 && stem.starts_with("wall-") && !stem.contains(['/', '\\']),
                "source wall path"
            );
            let file = directory.join(format!("{stem}.packet"));
            let n = r["files"]["packet"]["bytes"]
                .as_u64()
                .context("source packet bytes")?;
            ensure!(
                n <= 16 * 1024 * 1024 && fs::metadata(&file)?.len() == n,
                "source packet pre-read bound"
            );
            let raw = fs::read(file)?;
            sha(
                &raw,
                r["files"]["packet"]["sha256"]
                    .as_str()
                    .context("source packet SHA")?,
            )?;
            ensure!(
                raw.len() >= 64
                    && &raw[..8] == b"SOPWALL1"
                    && u32::from_le_bytes(raw[8..12].try_into().unwrap()) == 1
                    && u32::from_le_bytes(raw[12..16].try_into().unwrap()) == 12,
                "source packet header"
            );
            let mut at: usize = 64;
            let mut fields: Vec<Vec<f32>> = Vec::new();
            for i in 0..12 {
                let len =
                    u32::from_le_bytes(raw[16 + i * 4..20 + i * 4].try_into().unwrap()) as usize;
                let end = at.checked_add(len * 4).context("packet overflow")?;
                ensure!(end <= raw.len(), "source field bound");
                fields.push(
                    raw[at..end]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|x| f32::from_le_bytes(*x))
                        .collect(),
                );
                at = end;
            }
            ensure!(at == raw.len(), "source packet trailing bytes");
            let input = FacadeInput {
                position: &fields[0],
                normal: &fields[1],
                color: &fields[2],
                facade: &fields[3],
                sky: &fields[4],
                detail: &fields[5],
                foot_shade: &fields[6],
                steps: &fields[7],
                plate_mounts: &fields[8],
                plaque_mounts: &fields[9],
                door_plates: &fields[10],
                boards: &fields[11],
            };
            let p = building_stone_world::prepare(
                input,
                SourceIdentity {
                    key: r["source_identity"]["key"].as_u64().context("source key")?,
                    generation: r["source_identity"]["generation"]
                        .as_u64()
                        .context("source generation")?,
                },
                Limits::default(),
            )?;
            let s = p.stone();
            for (name, b) in [
                ("v44", bytemuck::cast_slice(s.vertices())),
                ("a36", bytemuck::cast_slice(s.attributes())),
                ("indices", bytemuck::cast_slice(s.indices())),
            ] {
                sha(
                    b,
                    r["files"][name]["sha256"]
                        .as_str()
                        .context("source indexed stream SHA")?,
                )?;
            }
            for (i, name) in FIELDS.iter().enumerate() {
                ensure!(
                    fields[i].iter().all(|x| x.is_finite()),
                    "source {name} nonfinite"
                );
            }
            walls.push(p);
        }
        Ok(walls)
    }
    pub fn wall_index(&self, job: &Value) -> Result<usize> {
        let name = job["name"].as_str().context("source job name")?;
        let stem = name.get(..9).context("source wall job prefix")?;
        self.data["report"]["geometry"]["walls"]
            .as_array()
            .context("source walls")?
            .iter()
            .position(|w| w["stem"] == stem)
            .context("source wall index")
    }
}
fn identity4() -> Vec<u8> {
    bytemuck::cast_slice::<[f32; 4], u8>(&glam::Mat4::IDENTITY.to_cols_array_2d()).to_vec()
}
fn identity3() -> Vec<u8> {
    bytemuck::cast_slice::<[f32; 4], u8>(&[[1f32, 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]])
        .to_vec()
}
