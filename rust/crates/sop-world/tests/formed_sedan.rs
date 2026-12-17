use sop_world::models::formed_sedan::{
    MAX_CACHE_BYTES, PreparedFormedSedan, textures::InstrumentTexture,
};
fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
#[test]
fn invalid_headers_refuse_before_any_asset_or_mesh_decoder() {
    for b in [vec![], vec![0; 64], vec![0; MAX_CACHE_BYTES + 1]] {
        assert!(PreparedFormedSedan::decode(&b, &[], &[], None).is_err());
    }
}
#[test]
#[ignore = "requires existing actual source CPU cache; no GPU or texture renderer"]
fn canonical_complete_formed_sedan_keeps_all_geometry_finishes_and_missing_render_gates() {
    let cache = std::fs::read(
        std::env::var_os("SOP_FORMED_SEDAN_CACHE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root().join(".codex-attachments/cache-e0af0444/formed-sedan-v1.bin")),
    )
    .unwrap();
    let cars = std::fs::read(root().join("public/e0af0444/cars.glb")).unwrap();
    let form = std::fs::read(root().join("public/e0af0444/sedan-street.glb")).unwrap();
    let weave = std::fs::read(root().join("public/sedan-upholstery.webp")).unwrap();
    let mut p = PreparedFormedSedan::decode(&cache, &cars, &form, Some(&weave)).unwrap();
    assert_eq!(
        (p.body.vertices.len(), p.body.indices.len()),
        (58883, 243354)
    );
    assert_eq!(p.body.bytes(), 4035332);
    assert_eq!(p.body.draws.len(), 2);
    assert_eq!(p.body.draws[0].indices, 0..231594);
    assert_eq!(p.body.draws[1].indices, 231594..243354);
    assert_eq!(p.meshopt_decoded_bytes, 1743448);
    assert_eq!(p.upholstery_source(), Some(weave.as_slice()));
    assert!(p.body.vertices.iter().any(|v| v.hinge[2] == 14.));
    assert!(p.body.vertices.iter().any(|v| v.hinge[2] == 15.));
    assert!(p.body.vertices.iter().any(|v| v.hinge[2] == 16.));
    assert!(p.body.vertices.iter().any(|v| v.painted.fract() != 0.));
    assert!(p.retained_bytes() < 16 * 1024 * 1024);
    assert_eq!(p.readiness()["render_ready"], false);
    assert_eq!(p.readiness()["instruments"]["source_ready"], false);
    let missing = PreparedFormedSedan::decode(&cache, &cars, &form, None).unwrap();
    assert!(p.owns(&p.identity()));
    assert!(!p.owns(&missing.identity()));
    assert_eq!(missing.readiness()["upholstery"]["source_ready"], false);
    let mut broken = cache.clone();
    *broken.last_mut().unwrap() ^= 1;
    assert!(PreparedFormedSedan::decode(&broken, &cars, &form, Some(&weave)).is_err());
    assert!(PreparedFormedSedan::decode(&cache, &cars, &form, Some(&[0; 32])).is_err());
    let mut wrong_cars = cars.clone();
    *wrong_cars.last_mut().unwrap() ^= 1;
    assert!(PreparedFormedSedan::decode(&cache, &wrong_cars, &form, None).is_err());
    let instruments = std::sync::Arc::new(InstrumentTexture::from_embedded().unwrap());
    p.attach_instruments(instruments.clone()).unwrap();
    p.attach_instruments(instruments.clone()).unwrap();
    assert!(p.instruments().unwrap().owns(&instruments.identity()));
    assert!(
        p.attach_instruments(std::sync::Arc::new(
            InstrumentTexture::from_embedded().unwrap()
        ))
        .is_err()
    );
    assert_eq!(p.readiness()["instruments"]["source_ready"], true);
    assert_eq!(p.readiness()["instruments"]["gpu_mips_ready"], false);
    assert_eq!(p.readiness()["render_ready"], false);
    assert!(
        !p.readiness()["missing"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "source_instrument_pixels")
    );
    println!(
        "complete formed Sedan cache={} geometry={} retainedCPU={} meshoptDecoded={} texturesGPUrequired=2097152 renderReady=false",
        cache.len(),
        p.body.bytes(),
        p.retained_bytes(),
        p.meshopt_decoded_bytes
    );
}
