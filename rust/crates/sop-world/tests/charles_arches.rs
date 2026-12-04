use sop_world::{
    MapIndex,
    models::charles_arches::{Frame, PREPARATION_BYTES, Prepared, SOURCE_SHA256, Vertex},
};
use std::{path::PathBuf, sync::Arc};
#[test]
#[ignore = "actual canonical public Charles arches and Prague map"]
fn actual_charles_arches_preserve_all_vaults_colors_map_frame_and_cold_invoice() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let data = std::env::var_os("SOP_TEST_PRAHA_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("public/data/praha_now"));
    let assets = std::env::var_os("SOP_TEST_ASSETS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("public"));
    let map = Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
    let bytes = std::fs::read(assets.join("charles-arches.glb")).unwrap();
    assert_eq!(sop_world::asset_hash::sha256(&bytes), SOURCE_SHA256);
    let source = Prepared::prepare(&map, &bytes).unwrap();
    assert!(source.owns(&map));
    assert!(!source.owns(&Arc::new((*map).clone())));
    assert_eq!(source.vertices.len(), 20079);
    assert_eq!(source.indices.len(), 33243);
    assert_eq!(source.parts.map(|p| p.count), [8316, 8295, 8442, 8190]);
    assert!(
        source
            .vertices
            .iter()
            .all(|v| v.color[3] == 1. && v.color.into_iter().all(|c| (0. ..=1.).contains(&c)))
    );
    assert!(
        source.vertices.iter().any(|v| v.color[0] < 0.8),
        "do not discard authentic baked vertex shading"
    );
    assert_eq!(std::mem::size_of::<Vertex>(), 48);
    assert_eq!(source.positions.len(), source.vertices.len());
    for (position, v) in source.positions.iter().zip(&source.vertices) {
        assert_eq!(position.map(|c| c as f32), v.position);
    }
    assert!(source.peak_bytes <= PREPARATION_BYTES);
    assert_eq!(source.jpeg.len(), 633977);
    assert_eq!(source.texture_bytes(), 11184812);
    let f = source.frame;
    let eye = [
        (f.bounds[0] + f.bounds[2]) / 2.,
        5.,
        -(f.bounds[1] + f.bounds[3]) / 2.,
    ];
    assert!(f.wanted(true, eye));
    assert!(!f.wanted(false, eye));
    assert!(!f.wanted(true, [f.bounds[2] + 400., 5., eye[2]]));
    let before = source.retained_bytes();
    let escaped = Arc::new(source);
    let same = escaped.clone();
    assert!(same.same_asset(&escaped.identity()));
    assert_eq!(same.retained_bytes(), before);
    println!(
        "Charles cpu={} cold={} geometry={} textures={} frame={:?}",
        before,
        same.peak_bytes,
        same.vertices.len() * 48 + same.indices.len() * 4,
        same.texture_bytes(),
        same.frame
    );
    let other = Arc::new(
        MapIndex::decode(&std::fs::read(root.join("public/data/ujezd_now/index.json")).unwrap())
            .unwrap(),
    );
    assert!(Frame::from_map(&other).unwrap().is_none());
}
