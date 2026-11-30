//! Cold actual bus-catalog descriptor input to the original Canvas exporter.
use anyhow::{Context, Result, ensure};
use sop_world::{
    asset_hash::sha256,
    timetables::buses::{Routes, Stops},
};
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    ensure!(
        (4..=11).contains(&args.len()),
        "usage: stop_sign_descriptors MAP BUSES.json OUTPUT.json PLATFORM [PLATFORM..] (max8)"
    );
    ensure!(args[0].len() <= 128, "map name bound");
    ensure!(
        std::fs::metadata(&args[1])?.len() <= 8 * 1024 * 1024,
        "bus catalog byte bound"
    );
    let raw = std::fs::read(&args[1])?;
    ensure!(raw.len() <= 8 * 1024 * 1024, "bus catalog byte bound");
    let routes = Routes::decode(&raw)?;
    let stops = Stops::prepare(&routes);
    let hex = |b: [u8; 32]| b.iter().map(|n| format!("{n:02x}")).collect::<String>();
    let mut selected = Vec::new();
    for platform in &args[3..] {
        ensure!(platform.len() <= 128, "platform identity bound");
        let (key, stop) = stops
            .stops
            .iter()
            .enumerate()
            .find(|(_, s)| s.platform.as_deref() == Some(platform))
            .context("actual requested bus platform missing")?;
        ensure!(
            !selected.iter().any(|v: &serde_json::Value| v["key"] == key),
            "duplicate selected source stop"
        );
        let descriptor = routes.sign_descriptor(stop)?;
        let data = serde_json::to_vec(&descriptor)?;
        selected.push(serde_json::json!({"key":key,"platform_identity":platform,"descriptor":descriptor,"descriptor_sha256":hex(sha256(&data))}));
    }
    let out = serde_json::to_vec(
        &serde_json::json!({"version":1,"map":args[0],"catalog_sha256":hex(sha256(&raw)),"signs":selected}),
    )?;
    ensure!(out.len() <= 256 * 1024, "source descriptor byte bound");
    if let Some(parent) = std::path::Path::new(&args[2]).parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&args[2], out)?;
    println!(
        "Wrote {} actual bus sign descriptors (no pavement placement or GPU readiness)",
        selected.len()
    );
    Ok(())
}
