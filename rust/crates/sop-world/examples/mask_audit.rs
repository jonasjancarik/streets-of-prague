//! Actual local-map structure preparation and budget check. No rendering, actors
//! or performance qualification. Run after changing Canvas mask preparation.
use anyhow::{Context, Result, ensure};
use sop_world::{MAX_ASSET_BYTES, MapIndex, TileMetadata, levels::Mask};
use std::{fs, path::Path};
fn read(path: &Path) -> Result<Vec<u8>> {
    ensure!(
        fs::metadata(path)?.len() <= MAX_ASSET_BYTES as u64,
        "oversized map input"
    );
    fs::read(path).with_context(|| path.display().to_string())
}
fn audit(root: &Path) -> Result<()> {
    let index = MapIndex::decode(&read(&root.join("index.json"))?)?;
    let keys = index
        .terrain
        .structures
        .as_deref()
        .context("map does not declare structure tiles")?;
    let mut masks = 0usize;
    let mut cells = 0usize;
    let mut max_cells = 0usize;
    for key in keys {
        let (i, j) = key.split_once('_').context("bad structure key")?;
        let bytes = read(&root.join(format!("tiles/{key}.json")))?;
        let tile = TileMetadata::decode(&bytes, &index, i.parse()?, j.parse()?)?;
        for (n, s) in tile.structures.iter().enumerate() {
            let mask = Mask::new(tile.r#box, &s.polys).with_context(|| {
                format!("{} {key} structure {n}, level {}", index.area, s.level)
            })?;
            cells = cells
                .checked_add(mask.cells.len())
                .context("mask count overflow")?;
            max_cells = max_cells.max(mask.cells.len());
            masks += 1;
        }
    }
    println!(
        "{}",
        serde_json::json!({"area":index.area,"built":index.built,"structure_tiles":keys.len(),"masks":masks,"cells":cells,"largest_mask_cells":max_cells,"qualification":"source mask preparation/budgets only; no whole-grid, scene, GPU or performance acceptance"})
    );
    Ok(())
}
fn main() -> Result<()> {
    let roots = std::env::args_os().skip(1).collect::<Vec<_>>();
    ensure!(
        !roots.is_empty(),
        "provide one or more local format-2 map directories"
    );
    for root in roots {
        audit(Path::new(&root))?;
    }
    Ok(())
}
