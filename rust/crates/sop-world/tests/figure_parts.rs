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
    for role in 0..6 {
        assert!(parts.parts().contains(&role));
    }
    let (other, _) = model();
    assert!(!parts.owns(&other));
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
