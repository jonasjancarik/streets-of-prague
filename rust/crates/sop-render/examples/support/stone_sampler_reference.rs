//! Bounded separate source capture; frozen130 remains the immutable input anchor.
use super::{
    canonical_hash,
    reference::{self, Reference},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};
pub const KINDS: [&str; 9] = [
    "coverage",
    "sampler_uv",
    "sampler_default_grad",
    "sampler_coarse_grad",
    "sampler_fine_grad",
    "sampler_implicit",
    "sampler_default",
    "sampler_coarse",
    "sampler_fine",
];
pub struct Record {
    pub name: String,
    pub kind: String,
    pub anchor: usize,
    pub capture: Value,
    pub raw: Vec<u8>,
}
pub struct Input {
    pub report: Value,
    pub report_sha: String,
    pub records: Vec<Record>,
}
pub fn require_operation(kind: &str, code: &str) -> Result<()> {
    use wgpu::naga::{
        DerivativeAxis as A, DerivativeControl as C, Expression as E, SampleLevel as L,
    };
    let m = wgpu::naga::front::wgsl::parse_str(code).context("actual sampler source WGSL parse")?;
    let expressions = m
        .functions
        .iter()
        .flat_map(|(_, f)| f.expressions.iter())
        .chain(
            m.entry_points
                .iter()
                .flat_map(|e| e.function.expressions.iter()),
        );
    let mut d = Vec::new();
    let (mut implicit, mut explicit) = (0, 0);
    for (_, e) in expressions {
        match e {
            E::Derivative { axis, ctrl, .. } => d.push((*axis, *ctrl)),
            E::ImageSample { level: L::Auto, .. } => implicit += 1,
            E::ImageSample {
                level: L::Gradient { .. },
                ..
            } => explicit += 1,
            _ => {}
        }
    }
    let control = if kind.contains("default") {
        Some(C::None)
    } else if kind.contains("coarse") {
        Some(C::Coarse)
    } else if kind.contains("fine") {
        Some(C::Fine)
    } else {
        None
    };
    if let Some(c) = control {
        ensure!(
            d.len() == 2 && d.contains(&(A::X, c)) && d.contains(&(A::Y, c)),
            "actual source derivative axes/control"
        );
    }
    match kind {
        "sampler_implicit" => ensure!(
            implicit == 1 && explicit == 0,
            "actual implicit source sample"
        ),
        "sampler_default" | "sampler_coarse" | "sampler_fine" => ensure!(
            implicit == 0 && explicit == 1,
            "actual explicit-gradient source sample"
        ),
        _ => ensure!(
            implicit == 0 && explicit == 0,
            "unexpected source sample in derivative/UV diagnostic"
        ),
    };
    Ok(())
}
fn bounded(path: &Path, cap: usize) -> Result<Vec<u8>> {
    ensure!(
        fs::metadata(path)?.len() <= cap as u64,
        "sampler pre-read cap"
    );
    let b = fs::read(path)?;
    ensure!(b.len() <= cap, "sampler read cap");
    Ok(b)
}
pub fn require_sampler(c: &Value, report: &Value) -> Result<(u64, u64)> {
    let entries = c["binding_groups"]
        .as_array()
        .context("active groups")?
        .iter()
        .flat_map(|g| g["binding_entries"].as_array().into_iter().flatten())
        .collect::<Vec<_>>();
    let samples = entries
        .iter()
        .filter(|e| e["kind"] == "sampled_texture")
        .collect::<Vec<_>>();
    let samplers = entries
        .iter()
        .filter(|e| e["kind"] == "sampler")
        .collect::<Vec<_>>();
    ensure!(
        samples.len() == 1 && samplers.len() == 1,
        "exactly one actual plaster texture and sampler"
    );
    let t = samples[0];
    let s = samplers[0];
    ensure!(
        t["value"] == s["value"],
        "actual texture/sampler value identity"
    );
    let v = &t["value"];
    for (k, expected) in [
        ("width", json!(640)),
        ("height", json!(640)),
        ("depth", json!(1)),
        ("color_space", json!("")),
        ("flip_y", json!(true)),
        ("premultiply", json!(false)),
        ("mipmaps", json!(true)),
        ("wrap_s", json!(1000)),
        ("wrap_t", json!(1000)),
        ("min_filter", json!(1008)),
        ("mag_filter", json!(1006)),
        ("anisotropy", json!(4)),
    ] {
        ensure!(v[k] == expected, "actual plaster state {k}");
    }
    let resources = report["resources"]
        .as_array()
        .context("actual GPU resource descriptors")?;
    let sid = s["gpu_sampler_id"].as_u64().context("actual sampler id")?;
    let tid = t["gpu_texture_id"].as_u64().context("actual texture id")?;
    let sampler = resources
        .iter()
        .find(|r| r["kind"] == "sampler" && r["id"] == sid)
        .context("real sampler descriptor")?;
    for (k, expected) in [
        ("addressModeU", json!("repeat")),
        ("addressModeV", json!("repeat")),
        ("addressModeW", json!("clamp-to-edge")),
        ("magFilter", json!("linear")),
        ("minFilter", json!("linear")),
        ("mipmapFilter", json!("linear")),
        ("lodMinClamp", json!(0)),
        ("lodMaxClamp", json!(32)),
        ("maxAnisotropy", json!(4)),
    ] {
        ensure!(
            sampler["descriptor"][k] == expected,
            "actual plaster sampler descriptor {k}"
        );
    }
    let texture = resources
        .iter()
        .find(|r| r["kind"] == "texture" && r["id"] == tid)
        .context("real texture descriptor")?;
    ensure!(
        texture["descriptor"]["format"] == "rgba8unorm"
            && texture["descriptor"]["mipLevelCount"] == 10,
        "actual linear canonical ten-mip texture"
    );
    Ok((sid, tid))
}
pub fn expected(r: &Reference) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for j in r.jobs()? {
        if j["capture"]["kind"] == "normal_relief_view" {
            let stem = j["name"]
                .as_str()
                .context("anchor name")?
                .strip_suffix("-normal_relief_view")
                .unwrap();
            for k in KINDS {
                names.insert(format!("{stem}-{k}"));
            }
        }
    }
    ensure!(names.len() == 63, "seven full source diagnostic frames");
    Ok(names)
}
impl Input {
    pub fn load(dir: &Path, r: &Reference) -> Result<Self> {
        let bytes = bounded(
            &dir.join("source-stone-sampler-reference.json"),
            32 * 1024 * 1024,
        )?;
        let report: Value = serde_json::from_slice(&bytes)?;
        ensure!(
            report["sampler_probe"]
                == json!({"version":1,"frames":7,"kinds":9,"frozen130_changed":false,"substitution_qualified":false})
                && report["session_complete"] == true
                && report["gpu_qualified"] == false,
            "separate complete sampler protocol only"
        );
        for k in [
            "is_webgpu",
            "exact_device_identity",
            "wgsl_checked",
            "uniform_uploads_observed",
        ] {
            ensure!(report["backend"][k] == true, "actual source WebGPU backend");
        }
        for k in ["errors", "page_errors", "browser_messages"] {
            ensure!(
                report[k].as_array().is_some_and(Vec::is_empty),
                "source browser/device error"
            );
        }
        ensure!(
            report["version"]["revision"] == "@1de57fa19722fa6d6841d4f596c394d015580656"
                && report["three"] == "0.187.0",
            "pinned reference compiler changed"
        );
        ensure!(
            report["geometry"] == r.data["report"]["geometry"]
                && report["source_policy"] == r.data["report"]["source_policy"]
                && report["assets"] == r.data["report"]["assets"],
            "canonical full source geometry/material/assets changed"
        );
        for (name, sha) in r.data["report"]["source_hashes"]
            .as_object()
            .context("frozen source hashes")?
        {
            if name.starts_with("src/") || name.starts_with("public/") {
                ensure!(
                    report["source_hashes"][name] == *sha,
                    "production source changed: {name}"
                );
            }
        }
        for (name, b) in [
            (
                "scripts/lib/building-stone-sampler.mjs",
                include_bytes!("../../../../../scripts/lib/building-stone-sampler.mjs").as_slice(),
            ),
            (
                "scripts/lib/building-stone-gpu-page.mjs",
                include_bytes!("../../../../../scripts/lib/building-stone-gpu-page.mjs").as_slice(),
            ),
            (
                "scripts/rust-reference-building-stone-gpu.mjs",
                include_bytes!("../../../../../scripts/rust-reference-building-stone-gpu.mjs")
                    .as_slice(),
            ),
            (
                "scripts/rust-reference-stone-sampler.mjs",
                include_bytes!("../../../../../scripts/rust-reference-stone-sampler.mjs")
                    .as_slice(),
            ),
            (
                "scripts/lib/building-stone-reference.mjs",
                include_bytes!("../../../../../scripts/lib/building-stone-reference.mjs")
                    .as_slice(),
            ),
            (
                "scripts/lib/source-reference-device.mjs",
                include_bytes!("../../../../../scripts/lib/source-reference-device.mjs").as_slice(),
            ),
            (
                "scripts/lib/source-reference-session.mjs",
                include_bytes!("../../../../../scripts/lib/source-reference-session.mjs")
                    .as_slice(),
            ),
            (
                "scripts/rust-reference-grade.mjs",
                include_bytes!("../../../../../scripts/rust-reference-grade.mjs").as_slice(),
            ),
            (
                "rust/crates/sop-world/examples/stone_reference_geometry.rs",
                include_bytes!(
                    "../../../../../rust/crates/sop-world/examples/stone_reference_geometry.rs"
                )
                .as_slice(),
            ),
        ] {
            ensure!(
                report["reference_helper_hashes"][name]
                    == reference::hex(&canonical_hash::sha256(b)),
                "exact sampler observation helper changed: {name}"
            );
        }
        let mut pending = expected(r)?;
        let mut records = Vec::new();
        let mut metadata = bytes.len();
        let mut actual_handles = None;
        for j in report["jobs"].as_array().context("sampler jobs")? {
            let name = j["name"].as_str().context("sampler name")?;
            ensure!(
                pending.remove(name) && j["repeat_exact"] == true && j["bytes"] == 262144,
                "unknown/duplicate/incomplete sampler job"
            );
            let raw = bounded(&dir.join(format!("{name}.raw")), 262144)?;
            ensure!(
                raw.len() == 262144
                    && raw
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .all(|b| f32::from_le_bytes(*b).is_finite()),
                "source finite RGBA32 pixels"
            );
            let b = bounded(&dir.join(format!("{name}.json")), 1024 * 1024)?;
            metadata = metadata.checked_add(b.len()).context("metadata overflow")?;
            ensure!(metadata <= 32 * 1024 * 1024, "total sampler metadata cap");
            let c: Value = serde_json::from_slice(&b)?;
            let kind = c["kind"].as_str().context("sampler kind")?;
            ensure!(
                KINDS.contains(&kind)
                    && name.ends_with(&format!("-{kind}"))
                    && c["extent"] == json!([128, 128])
                    && c["storage"] == "rgba32float"
                    && c["repeat_uniform_bytes_exact"] == true,
                "source sampler draw contract"
            );
            let stem = name.strip_suffix(&format!("-{kind}")).unwrap();
            let anchor = r
                .jobs()?
                .iter()
                .position(|j| j["name"] == format!("{stem}-hdr"))
                .context("frozen full wall/camera anchor")?;
            let a = &r.jobs()?[anchor]["capture"];
            ensure!(
                c["frame"] == a["frame"]
                    && c["camera"]["projection"] == a["camera"]["projection"]
                    && c["camera"]["world"] == a["camera"]["world"]
                    && c["camera"]["view"] == a["camera"]["view"],
                "actual source sampler frame/camera changed"
            );
            for n in ["cameraProjectionMatrix", "cameraViewMatrix"] {
                ensure!(
                    reference::field(&c, n)? == reference::field(a, n)?,
                    "actual packed source matrix changed"
                );
            }
            let fragment = c["shaders"]["fragmentShader"]
                .as_str()
                .context("actual source WGSL")?;
            ensure!(
                fragment.contains("@fragment")
                    && !fragment.contains("#version")
                    && !c["uniform_buffer_writes"]
                        .as_array()
                        .context("actual uploads")?
                        .is_empty(),
                "no real source shader/uploads"
            );
            require_operation(kind, fragment)?;
            if matches!(
                kind,
                "sampler_implicit" | "sampler_default" | "sampler_coarse" | "sampler_fine"
            ) {
                let h = require_sampler(&c, &report)?;
                if let Some(old) = actual_handles {
                    ensure!(
                        h == old,
                        "sample alternatives must share actual GPU texture/sampler identity"
                    );
                } else {
                    actual_handles = Some(h);
                }
            }
            let original_kind = match kind {
                "coverage" => Some("coverage"),
                "sampler_implicit" => Some("plaster"),
                _ => None,
            };
            if let Some(k) = original_kind
                && let Some(old) = r
                    .jobs()?
                    .iter()
                    .find(|j| j["name"] == format!("{stem}-{k}"))
            {
                ensure!(
                    raw == r.raw(old)?,
                    "new diagnostic source changed immutable original {stem}-{k}"
                );
            }
            records.push(Record {
                name: name.to_owned(),
                kind: kind.to_owned(),
                anchor,
                capture: c,
                raw,
            });
        }
        ensure!(
            pending.is_empty() && records.len() == 63,
            "all63 source sampler records required"
        );
        for rec in &records {
            let stem = rec.name.strip_suffix(&format!("-{}", rec.kind)).unwrap();
            let coverage = &records
                .iter()
                .find(|r| r.name == format!("{stem}-coverage"))
                .context("coverage partner")?
                .raw;
            for p in 0..16384 {
                let a = f32::from_le_bytes(coverage[p * 16..p * 16 + 4].try_into().unwrap());
                ensure!(a == 0. || a == 1., "source binary coverage");
                if a == 0. {
                    ensure!(
                        rec.raw[p * 16..p * 16 + 16].iter().all(|v| *v == 0),
                        "source clear background must be exact"
                    );
                }
            }
        }
        Ok(Self {
            report,
            report_sha: reference::hex(&canonical_hash::sha256(&bytes)),
            records,
        })
    }
}
