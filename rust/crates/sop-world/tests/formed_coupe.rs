use sop_world::{
    asset_hash::sha256,
    models::formed_coupe::{GEOMETRY_BYTES, MAX_CACHE_BYTES, PreparedFormedCoupe},
};
fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
#[test]
fn invalid_headers_refuse_before_source_decode() {
    for b in [vec![], vec![0; 64], vec![0; MAX_CACHE_BYTES + 1]] {
        assert!(PreparedFormedCoupe::decode(&b, &[], &[]).is_err());
    }
}
#[test]
#[ignore = "requires original CPU-generated Coupe cache; no GPU or browser"]
fn complete_original_coupe_preserves_plates_three_material_roles_and_actual_cabin() {
    let cache = std::fs::read(
        std::env::var_os("SOP_FORMED_COUPE_CACHE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root().join(".codex-attachments/cache/formed-coupe-v1.bin")),
    )
    .unwrap();
    let cars = std::fs::read(root().join("public/cars.glb")).unwrap();
    let form = std::fs::read(root().join("public/coupe-street.glb")).unwrap();
    let p = PreparedFormedCoupe::decode(&cache, &cars, &form).unwrap();
    assert_eq!(p.body.class, sop_core::vehicle::FourWheelClass::Coupe);
    assert_eq!(
        (p.body.vertices.len(), p.body.indices.len()),
        (33578, 142824)
    );
    assert_eq!(p.body.bytes(), GEOMETRY_BYTES);
    assert_eq!(p.body.draws.len(), 3);
    assert_eq!(p.body.draws[0].indices, 0..140508);
    assert_eq!(p.body.draws[1].indices, 140508..141624);
    assert_eq!(p.body.draws[2].indices, 141624..142824);
    assert_eq!(p.provenance.materials[0].shininess, 68.);
    assert_eq!(p.provenance.materials[0].specular, [0.065; 3]);
    assert_eq!(p.provenance.materials[1].opacity, 0.7);
    assert_eq!(p.provenance.materials[2].key, "cars-coachglass");
    assert_eq!(
        p.body
            .vertices
            .iter()
            .filter(|v| (5.0..=11.).contains(&v.hinge[2]))
            .count(),
        56
    );
    assert!(
        !p.body
            .vertices
            .iter()
            .any(|v| [3., 4., 14., 15., 16.].contains(&v.hinge[2]))
    );
    assert_eq!(p.body.cabin_layout, p.provenance.cabin_layout);
    assert_eq!(p.provenance.pivots.len(), 2);
    assert_eq!(p.meshopt_decoded_bytes, 379500);
    assert!(p.retained_bytes() < 16 * 1024 * 1024);
    assert_eq!(p.readiness()["render_ready"], false);
    assert_eq!(p.readiness()["required_new_texture_bytes"], 0);
    assert!(p.owns(&p.identity()));
    let other = PreparedFormedCoupe::decode(&cache, &cars, &form).unwrap();
    assert!(!other.owns(&p.identity()));
    let mut broken = cache.clone();
    *broken.last_mut().unwrap() ^= 1;
    assert!(PreparedFormedCoupe::decode(&broken, &cars, &form).is_err());
    let mut wrong = form.clone();
    *wrong.last_mut().unwrap() ^= 1;
    assert!(PreparedFormedCoupe::decode(&cache, &cars, &wrong).is_err());
    let mut corrupt_material = cache.clone();
    let meta = u32::from_le_bytes(cache[12..16].try_into().unwrap()) as usize;
    let source = std::str::from_utf8(&cache[64..64 + meta]).unwrap();
    let changed = source.replacen("\"shininess\":68", "\"shininess\":67", 1);
    assert_ne!(changed, source);
    assert_eq!(changed.len(), source.len());
    corrupt_material[64..64 + meta].copy_from_slice(changed.as_bytes());
    let sum = sha256(&corrupt_material[64..]);
    corrupt_material[32..64].copy_from_slice(&sum);
    assert!(PreparedFormedCoupe::decode(&corrupt_material, &cars, &form).is_err());
    println!(
        "completeSourceCoupe cache={} geometry={} retainedCPU={} meshoptDecoded={} registrationVertices=56 groups=3 renderReady=false",
        cache.len(),
        p.body.bytes(),
        p.retained_bytes(),
        p.meshopt_decoded_bytes
    );
}
