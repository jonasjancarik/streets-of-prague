use sop_world::models::{Model, cycles::PreparedParts, figure_parts::PreparedFigureParts};
fn model() -> (Model, Vec<u8>) {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/figures.glb"),
    )
    .unwrap();
    let mut m = Model::decode(&bytes, true).unwrap();
    m.prepare_actions().unwrap();
    (m, bytes)
}
#[test]
fn actual_source_parts_match_retained_vat_vertices_and_refuse_changed_owner_or_geometry() {
    let (mut m, bytes) = model();
    let parts = PreparedFigureParts::prepare(&m, &bytes).unwrap();
    assert_eq!(parts.parts().len(), m.vertices.len());
    assert!(parts.owns(&m));
    let shape=parts.shadow_shape(&m).unwrap();
    // Existing genuine figures.glb through Source figures.ts standIn arithmetic
    // (f64 bounds/arithmetic, one final Float32 write), not an invented human.
    let expected=[1025758987,0,0,1025758987,1071980216,0,3175390117,1068676782,0,
        1025758987,1068676782,1044987184,1040388719,1068676782,0,1025758987,1068676782,3192470832];
    assert_eq!(shape.positions.into_iter().flatten().map(f32::to_bits).collect::<Vec<_>>(),expected);
    assert_eq!(shape.indices,[0,2,3,1,3,2,0,3,4,1,4,3,0,4,5,1,5,4,0,5,2,1,2,5]);
    for role in 0..6 {
        assert!(parts.parts().contains(&role));
    }
    let (other, _) = model();
    assert!(!parts.owns(&other));
    assert!(parts.shadow_shape(&other).is_err());
    m.indices.swap(0, 1);
    assert!(PreparedFigureParts::prepare(&m, &bytes).is_err());
    println!(
        "figure vertices={} partGPU={} retainedCPU={}",
        parts.parts().len(),
        parts.parts().len() * 4,
        parts.retained_bytes()
    );
}
#[test]
fn real_source_crank_box_uses_shared_primitive_and_alternating_linear_colors() {
    let b = PreparedParts::prepare().unwrap();
    assert_eq!(
        (b.crank_vertices().len(), b.crank_indices().len()),
        (24, 36)
    );
    assert!(
        b.crank_vertices()
            .iter()
            .all(|v| v.position.iter().all(|x| x.abs() == 0.5))
    );
    let colors = b.crank_colours();
    assert_ne!(colors[0], colors[1]);
}
