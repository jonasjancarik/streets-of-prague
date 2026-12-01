//! Opt-in actual local source-cache check. No fixture/data or GPU is generated.
use sop_world::{MapIndex, Mesh, TileMetadata, facade_route};
use std::{collections::BTreeSet, path::PathBuf};

#[test]
fn actual_praha_tin_cache_authenticates_inputs_and_complete_family_geometry() -> anyhow::Result<()>
{
    let Some(cache) = std::env::var_os("SOP_FACADE_TIN_CACHE") else {
        return Ok(());
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let data = root.join("public/data/praha_now");
    let cache = PathBuf::from(cache);
    let index = MapIndex::decode(&std::fs::read(data.join("index.json"))?)?;
    let metadata = std::fs::read(data.join("tiles/52_61.json"))?;
    let tile = TileMetadata::decode(&metadata, &index, 52, 61)?;
    let ipr = sop_world::unpack(&std::fs::read(data.join("tiles/52_61.ipr.bin.gz"))?)?;
    let bytes = std::fs::read(cache.join("tiles/52_61.facades.bin"))?;
    assert!(bytes.len() <= 16 * 1024 * 1024);
    let prepared = facade_route::prepare(&bytes, &index, &tile, &ipr)?;
    assert_eq!(prepared.provenance().profile["tin"]["format"], 1);
    for path in [
        "index.json",
        "tiles/52_61.json",
        "tiles/52_61.height.bin.gz",
        "tiles/52_61.ipr.bin.gz",
        "tiles/52_61.tin.bin.gz",
    ] {
        prepared.check_input(path, &std::fs::read(data.join(path))?)?;
    }
    let mut bad_tin = std::fs::read(data.join("tiles/52_61.tin.bin.gz"))?;
    bad_tin[0] ^= 1;
    assert!(
        prepared
            .check_input("tiles/52_61.tin.bin.gz", &bad_tin)
            .is_err()
    );
    let parents: Vec<_> = prepared.replacement_parents().collect();
    assert!(!parents.is_empty());
    assert_eq!(parents.len(), parents.iter().collect::<BTreeSet<_>>().len());
    let mut mesh = Mesh::ipr(
        &ipr,
        [tile.r#box[0], tile.r#box[1]],
        tile.ipr.as_ref().unwrap(),
    )?;
    let families = prepared.apply_families(&mut mesh)?;
    assert!(!families.is_empty());
    assert!(
        families
            .iter()
            .all(|f| f.bytes() > 0 && f.retained_bytes() >= f.bytes())
    );
    println!(
        "{}",
        serde_json::json!({"tile":"52_61","cache_bytes":bytes.len(),"retained_cache":prepared.retained_bytes(),"groups":prepared.groups().len(),"parents":parents.len(),"primary_triangles":prepared.primary_triangles(),"families":families.len(),"family_bytes":families.iter().map(|f|f.bytes()).sum::<usize>(),"family_retained":families.iter().map(|f|f.retained_bytes()).sum::<usize>(),"remaining_mesh_bytes":mesh.vertices.capacity()*44})
    );
    Ok(())
}
