//! Offline CPU export only. Does not create a renderer/device or qualify GPU readiness.
#[path = "../src/building_stone_texture.rs"]
mod building_stone_texture;
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
use anyhow::{Context, Result, ensure};
use building_stone_texture::{
    CANONICAL_PEAK_BUDGET, CpuPlaster, ENCODED_BYTES, ORIGINAL_SHA256, SOURCE_SAMPLING,
};
use serde_json::json;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("refusing to overwrite {}", path.display()))?;
    file.write_all(bytes)?;
    Ok(())
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut asset = None;
    let mut out = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--asset" => asset = Some(PathBuf::from(args.next().context("--asset requires path")?)),
            "--out" => {
                out = Some(PathBuf::from(
                    args.next().context("--out requires new directory")?,
                ))
            }
            _ => anyhow::bail!(
                "CPU-only usage: plaster_candidate --asset <street-plaster.webp> --out <new directory>"
            ),
        }
    }
    let asset = asset.context("--asset required")?;
    let out = out.context("--out required")?;
    ensure!(
        !out.exists(),
        "candidate directory already exists; preserve prior evidence"
    );
    ensure!(
        fs::metadata(&asset)?.len() == ENCODED_BYTES as u64,
        "canonical encoded length differs before read"
    );
    let encoded = fs::read(&asset)?;
    let prepared = CpuPlaster::decode(&encoded, 2048)?;
    fs::create_dir_all(&out)?;
    let mut mips = Vec::new();
    for (level, mip) in prepared.levels().iter().enumerate() {
        let file = format!("mip-{level:02}-{}x{}.rgba", mip.width(), mip.height());
        write_new(&out.join(&file), mip.rgba())?;
        mips.push(json!({"level":level,"width":mip.width(),"height":mip.height(),"file":file,"bytes":mip.rgba().len(),"sha256":hex(&canonical_hash::sha256(mip.rgba()))}));
    }
    let s = SOURCE_SAMPLING;
    let manifest = json!({"version":"sop-stone-plaster-cpu-candidate-v1","gpu_qualified":false,"format":"rgba8unorm","orientation":"top-row-first-original-decode","encoded_bytes":ENCODED_BYTES,"encoded_sha256":hex(&ORIGINAL_SHA256),"base_sha256":hex(&prepared.base_sha256()),"pixel_bytes":prepared.pixel_bytes(),"retained_cpu_bytes":prepared.retained_cpu_bytes(),"planned_gpu_material_bytes":prepared.planned_gpu_bytes(),"canonical_requested_heap_regression_budget":CANONICAL_PEAK_BUDGET,"implementation_sha256":hex(&canonical_hash::sha256(include_bytes!("../src/building_stone_texture.rs"))),"sampler":{"repeat_s":s.repeat_s,"repeat_t":s.repeat_t,"flip_y":s.flip_y,"anisotropy":s.anisotropy,"linear_mag":s.linear_mag,"linear_mip_min":s.linear_mip_min,"no_color_space":s.no_color_space,"premultiply_alpha":s.premultiply_alpha,"generate_mipmaps":s.generate_mipmaps},"mips":mips,"qualification":"CPU candidate, image0.25.8 exact canonical encoded admission and raw-linear center-sampled mip chain. GPU image copy/filter/UNORM rounding remain unqualified. No renderer/device."});
    write_new(
        &out.join("candidate.json"),
        &serde_json::to_vec_pretty(&manifest)?,
    )?;
    println!(
        "{}",
        serde_json::to_string(
            &json!({"output":out,"mips":prepared.levels().len(),"pixel_bytes":prepared.pixel_bytes(),"base_sha256":hex(&prepared.base_sha256()),"gpu_qualified":false})
        )?
    );
    Ok(())
}
