//! Apply registered building replacements only after their model and source
//! ownership checks have succeeded. Keep original house ordinals for IPR.
use super::*;
use crate::{bounded::Polygon, landmarks::Outcome, sound_surface::SoundTile};

#[derive(serde::Deserialize)]
struct Original {
    key: String,
    sha: [u8; 32],
    road: Vec<Polygon>,
}
#[derive(serde::Deserialize)]
struct Assembly {
    #[serde(rename = "nativeCourt")]
    road: Option<Vec<Polygon>>,
}
fn court(raw: &[u8], tile: &TileMetadata) -> Result<Option<Vec<Polygon>>> {
    if let Some(roads) = serde_json::from_slice::<Assembly>(raw)?.road {
        return Ok(Some(roads));
    }
    let key = format!("{}_{}", tile.i, tile.j);
    let digest = crate::asset_hash::sha256(raw);
    let entries: Vec<Original> = serde_json::from_slice(include_bytes!(
        "../../../../assets/invalidovna-e0af0444.json"
    ))?;
    Ok(entries
        .into_iter()
        .find(|e| e.key == key && e.sha == digest)
        .map(|e| e.road))
}

pub(super) fn replace(
    tile: &mut TileMetadata,
    landmarks: &Outcome,
    raw: &[u8],
    excluded: &mut Vec<u32>,
    budget: &mut usize,
) -> Result<bool> {
    let has = |name: &str| landmarks.sites().any(|s| s.model.name.as_ref() == name);
    if has("obecni") {
        for (i, b) in tile.buildings.iter().enumerate() {
            if b.id == "way/482524693" && !excluded.contains(&(i as u32)) {
                let before = excluded.capacity();
                excluded.try_reserve_exact(1)?;
                *budget = checked_bytes([*budget, (excluded.capacity() - before) * 4])?;
                excluded.push(i as u32);
            }
        }
    }
    if has("prg-terminal-1") {
        for b in &mut tile.buildings {
            if matches!(b.id.as_str(), "way/893795901" | "way/900798517") {
                b.own = false;
            }
        }
    }
    if !has("invalidovna") {
        return Ok(false);
    }
    let Some(road) = court(raw, tile)? else {
        return Ok(false);
    };
    *budget = checked_bytes([
        *budget,
        crate::sound_surface::effective_areas::group_bytes(&road)?,
    ])?;
    ensure!(
        *budget <= physics_budget::INPUT_BYTES,
        "courtyard road preparation"
    );
    tile.roads.insert("road".into(), road);
    Ok(true)
}

// Regenerate with effective areas once, including Source gardens and the
// street cutout. Do not apply patios a second time to an already patched tile.
pub(super) fn foot(tile: &TileMetadata, raw: &[u8]) -> Result<SoundTile> {
    let mut sound = SoundTile::decode(raw)?;
    sound.areas.clone_from(&tile.areas);
    sound.roads.clone_from(&tile.roads);
    if tile.ipr.is_some() {
        sound.solid.clone_from(&tile.solid);
    }
    sound.plots.clear();
    sound.patches = Default::default();
    Ok(sound)
}
