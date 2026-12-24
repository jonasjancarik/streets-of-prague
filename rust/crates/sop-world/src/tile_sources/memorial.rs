//! Authenticated output of the real Source memorialLawn/polyclip producer.
//! One cold result feeds the existing effective-area receipt and all consumers.
use crate::{MapIndex, TileMetadata, bounded::{Polygon,in_ring}, sound_surface::SoundTile};
use anyhow::{Result,ensure};
use serde::Deserialize;
use std::{collections::BTreeMap,mem::size_of};

const BANK: &[u8] = include_bytes!("../../../../assets/memorial-lawn-v1.json");
// rust-prepare-memorial-lawn.mjs --check --survey=... verifies that both
// exact inputs produce the same ordered polygons, including every hole.
const PRAHA_ORIGINAL: &str = "8092a97a5b87d8303014a4b56ff764db844dd10e4fd51e1c54bfe4548b05947e";
const PRAHA_SURVEY: &str = "da87667e514b6757bb09d9a7a26cae92c8face2bd4010013f59cc34192c40f02";
const PRAHA_STAGED: &str = "9b728119cc69f05c306b09380a1fa25eb25cac30b494743f6d7e20cf9e31d855";
const BETA: &[u8] = include_bytes!("../../../../assets/memorial-lawn-beta-1fc762a18d6a.json");
// Same TypeScript polygon producer, run against the December 19 native
// survey. Identity, tile, raw bytes and manifest are still checked below.
const DEC19: &[u8] = include_bytes!("../../../../assets/memorial-lawn-dec19-2026.json");
const DEC23: &[u8] = include_bytes!("../../../../assets/memorial-lawn-dec23-2026.json");
const _: () = assert!(DEC19.len() <= MAX_BANK && DEC23.len() <= MAX_BANK);
const MAX_BANK: usize = if BANK.len() > BETA.len() { BANK.len() } else { BETA.len() };
const DECODE_BYTES: usize = MAX_BANK * 16;
const AREA_KEYS: [&str; 4] = ["park", "no_trees", "ipr_lawn", "ipr_bed"];
pub(super) fn source_bytes(required:bool)->usize{if required{MAX_BANK}else{0}}
fn group_bytes(polys:&Vec<Polygon>)->Result<usize>{
    crate::streaming::checked_bytes([polys.capacity()*size_of::<Polygon>(),polys.iter().map(|p|p.capacity()*size_of::<Vec<[f64;2]>>()+p.iter().map(|r|r.capacity()*16).sum::<usize>()).sum()])
}

#[derive(Deserialize)]
struct Bank {
    version: u32,
    sources: BTreeMap<String, String>,
    records: Vec<Record>,
}
#[derive(Deserialize)]
struct Record {
    map: String,
    index: Identity,
    tile: String,
    raw_sha256: String,
    landmarks_sha256: String,
    r#box: [f64; 4],
    areas: BTreeMap<String, Vec<Polygon>>,
    roads: BTreeMap<String, Vec<Polygon>>,
}
#[derive(Deserialize)]
struct Identity {
    area: String,
    built: String,
    size: [f64; 2],
    origin: [f64; 2],
    tile: f64,
    cols: u32,
    rows: u32,
}
fn hex(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
impl Identity {
    fn matches(&self, index: &MapIndex) -> bool {
        self.area == index.area && self.built == index.built && self.size == index.size
            && self.origin == index.origin && self.tile == index.tile
            && self.cols == index.cols && self.rows == index.rows
    }
}
pub(super) fn affected(center:Option<[f64;2]>, sound: &SoundTile) -> bool {
    center.is_some_and(|center| {
        sound.areas.get("park").is_some_and(|parks| parks.iter().any(|p| {
            p.iter().skip(1).any(|hole| in_ring(hole, center[0], center[1]))
        }))
    })
}
#[derive(Default)]
pub(crate) struct Applied { pub peak:usize, pub retained:usize }
/// Returns the gross decode/copy overlap, paid by the existing worker recipe.
pub(crate) fn apply(center:Option<[f64;2]>, manifest_digest:[u8;32], sound: &mut SoundTile, tile: &mut TileMetadata,
    index: &MapIndex, raw: &[u8], available: usize) -> Result<Applied> {
    if !affected(center, sound) { return Ok(Applied::default()); }
    let bytes = match (index.area.as_str(), index.built.as_str()) {
        ("praha", "2026-12-23T14:47:00Z") => DEC23,
        ("praha", "2026-12-19T13:53:33Z") => DEC19,
        ("praha", "2026-12-17T18:51:02Z") => BETA,
        _ => BANK,
    };
    ensure!(bytes.len() <= 2 * 1024 * 1024 && DECODE_BYTES <= available,
        "actual memorial Source bank decode exceeds remaining input phase");
    let bank: Bank = serde_json::from_slice(bytes)?;
    ensure!(bank.version == 1 && bank.records.len() <= 64 && bank.sources.len() == 3
        && bank.sources.values().all(|h| h.len() == 64), "memorial production bank version/provenance");
    let key = format!("{}_{}", tile.i, tile.j);
    let raw_hash = hex(crate::asset_hash::sha256(raw));
    let manifest_hash = hex(manifest_digest);
    let surveyed = key == "56_64" && !tile.utility.is_empty() && matches!(raw_hash.as_str(), PRAHA_SURVEY | PRAHA_STAGED);
    let mut matching = bank.records.into_iter().filter(|r| r.tile == key
        && r.index.matches(index)
        && (r.raw_sha256 == raw_hash || (surveyed && r.raw_sha256 == PRAHA_ORIGINAL))
        && r.landmarks_sha256 == manifest_hash && r.r#box == tile.r#box);
    let record = matching.next().ok_or_else(|| anyhow::anyhow!(
        "required actual Source memorial bank absent or stale for {key}"))?;
    ensure!(matching.next().is_none(), "ambiguous actual Source memorial bank");
    ensure!(!record.map.is_empty() && record.areas.keys().all(|k| AREA_KEYS.contains(&k.as_str()))
        && record.roads.keys().all(|k| k == "pavement"), "memorial Source modified groups");
    ensure!(["park", "no_trees", "ipr_lawn"].iter().all(|k| record.areas.contains_key(*k)),
        "memorial Source required output groups");
    let mut bytes = 0usize;
    for (key,polys) in record.areas.iter().chain(record.roads.iter()) {
        ensure!(polys.len() <= 16384 && polys.iter().all(|p| !p.is_empty() && p.len() <= 16384
            && p.iter().all(|r| r.len() >= 3 && r.len() <= 65536
                && r.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1e9))),
            "invalid authenticated memorial polygons");
        bytes = crate::streaming::checked_bytes([bytes,group_bytes(polys)?,key.capacity(),96])?;
    }
    let peak = DECODE_BYTES.checked_add(bytes.checked_mul(4).ok_or_else(||anyhow::anyhow!("memorial copy bytes"))?)
        .ok_or_else(||anyhow::anyhow!("memorial peak overflow"))?;
    ensure!(peak <= available, "memorial actual decode and shared metadata copy phase");
    // All validation/admission precedes mutation; holes and Source order survive.
    for (key, polys) in record.areas {
        tile.areas.insert(key.clone(), polys.clone());
        sound.areas.insert(key, polys);
    }
    for (key, polys) in record.roads {
        tile.roads.insert(key.clone(), polys.clone());
        sound.roads.insert(key, polys);
    }
    ensure!(!affected(center, sound), "memorial Source park replacement incomplete");
    Ok(Applied{peak,retained:bytes*2})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tile_sources::TileSources,streaming::TileId};
    use std::{path::PathBuf,sync::Arc};
    #[test]
    fn prepared_source_bank_keeps_all_three_effective_inputs_and_holes() {
        let bank:Bank=serde_json::from_slice(BANK).unwrap();
        assert_eq!(bank.version,1);
        assert_eq!(bank.records.len(),3);
        assert_eq!(bank.sources.len(),3);
        for r in bank.records {
            assert!(r.areas["ipr_lawn"].iter().any(|p|p.len()>1));
            assert_eq!(r.areas["no_trees"].last(),r.areas["ipr_lawn"].last());
            assert!(r.roads["pavement"].len()>1);
        }
    }
    #[test]
    #[ignore="requires SOP_MEMORIAL_DATA pointing at genuine public/data/praha_now"]
    fn actual_hus_shared_geometry_footfall_and_stale_refusal() {
        let data=PathBuf::from(std::env::var_os("SOP_MEMORIAL_DATA").expect("explicit actual map"));
        let raw=std::fs::read(data.join("tiles/56_64.json")).unwrap();
        let manifest=std::fs::read(data.join("landmarks.json")).unwrap();
        let index=Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
        let source=TileSources::decode(Some(&manifest)).unwrap();
        let mut tile=TileMetadata::decode(&raw,&index,56,64).unwrap();
        let mut sound=SoundTile::decode(&raw).unwrap();
        let center=source.memorial_center(TileId(56,64));
        assert!(affected(center,&sound));
        let original_roads=tile.roads.clone();
        let original_lawn=tile.areas["park"].iter().find(|p|p.len()>1).unwrap().clone();
        let mut stale=raw.clone();stale.push(b' ');
        assert!(apply(center,source.manifest_digest,&mut sound,&mut tile,&index,&stale,8*1024*1024).is_err());
        assert_eq!(tile.roads,original_roads);
        assert!(apply(center,source.manifest_digest,&mut sound,&mut tile,&index,&raw,1).is_err());
        let mut other=TileSources::decode(Some(&manifest)).unwrap();other.manifest_digest[0]^=1;
        assert!(apply(center,other.manifest_digest,&mut sound,&mut tile,&index,&raw,8*1024*1024).is_err());
        let receipt=crate::sound_surface::effective_areas::Receipt::apply(&mut sound,&mut tile,&index,&raw,8*1024*1024,&source).unwrap();
        assert!(!affected(center,&sound));
        assert!(receipt.added_bytes>0&&receipt.preparation_peak<=8*1024*1024);
        assert_eq!(tile.areas["ipr_lawn"].last(),Some(&original_lawn));
        assert_eq!(tile.areas["no_trees"].last(),Some(&original_lawn));
        for (key,polys) in &original_roads { if key!="pavement" { assert_eq!(tile.roads.get(key),Some(polys)); } }
        let hole=source.hus[0].center;
        assert!(!crate::bounded::in_polygon(tile.areas["ipr_lawn"].last().unwrap(),hole[0],hole[1]));
        let lawn=(0..100).flat_map(|x|(0..100).map(move|y|[tile.r#box[0]+x as f64*2.5,tile.r#box[1]+y as f64*2.5]))
            .find(|p|crate::bounded::in_polygon(&original_lawn,p[0],p[1])).expect("actual lawn interior");
        assert!(!tile.roads["pavement"].iter().any(|p|crate::bounded::in_polygon(p,lawn[0],lawn[1])));
        let prepared=source.prepare_sound(TileId(56,64),sound).unwrap();
        assert_eq!(prepared.foot_surface(lawn[0],lawn[1],0,true).unwrap(),crate::sound_surface::Footing::Grass);
        assert_eq!(prepared.foot_surface(hole[0],hole[1],0,true).unwrap(),crate::sound_surface::Footing::Hard);
        eprintln!("Hus56_64 actual lawn={lawn:?} hole={hole:?}, extra retained={} peak={}",receipt.added_bytes,receipt.preparation_peak);
    }
}
