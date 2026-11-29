use anyhow::{Context, Result, ensure};
use rodio::Source;
use std::path::Path;
fn visit(path: &Path, models: &mut usize, sounds: &mut usize) -> Result<()> {
    for entry in std::fs::read_dir(path)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "data") {
                visit(&path, models, sounds)?;
            }
        } else if path.extension().is_some_and(|e| e == "glb") {
            let report = sop_world::codecs::probe_glb(&std::fs::read(&path)?)
                .with_context(|| path.display().to_string())?;
            println!("{}: {report:?}", path.display());
            *models += 1;
        } else if path.extension().is_some_and(|e| e == "wav") {
            let decoder = rodio::Decoder::try_from(std::fs::File::open(&path)?)?;
            let samples = decoder
                .take_duration(std::time::Duration::from_millis(20))
                .count();
            ensure!(samples > 0, "empty WAV");
            *sounds += 1;
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    ensure!(
        sop_app::probe_ui() > 0,
        "egui text/layout did not tessellate"
    );
    // Create the OS mixer without playing a sound; do not change user audio settings.
    let _sink = rodio::DeviceSinkBuilder::open_default_sink().context("native audio output")?;
    let mut models = 0;
    let mut sounds = 0;
    visit(Path::new("../public"), &mut models, &mut sounds)?;
    println!(
        "compatibility: egui text tessellated; native mixer opened; {models} GLBs and {sounds} WAVs decoded"
    );
    Ok(())
}
