//! Source characters.ts picker portraits: shader validity, the exact GPU
//! invoice and the decode of every actual authored head and large portrait.
use sop_render::portraits::*;

#[test]
fn portrait_shader_validates_and_the_invoice_is_the_agreed_plan() {
    let m = wgpu::naga::front::wgsl::parse_str(include_str!("../../../shaders/portraits.wgsl"))
        .unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    // 1024^2 head atlas + 600x900 large + 128 quads x 64 B, one level each.
    assert_eq!(GPU_BYTES, 4_194_304 + 2_160_000 + 8_192);
    assert_eq!(GPU_BYTES, 6_362_496);
    assert_eq!(std::mem::size_of::<Instance>(), 64);
}

#[test]
fn every_actual_source_portrait_decodes_as_credited() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/portraits/avatars");
    if !root.exists() {
        eprintln!("public portraits absent; decode check skipped");
        return;
    }
    for id in sop_world::models::avatar::CATALOGUE {
        let head = std::fs::read(root.join(format!("{id}-head.webp"))).unwrap();
        let h = decode(Kind::Head, &head).unwrap_or_else(|e| panic!("{id} head: {e:#}"));
        assert_eq!(h.retained_bytes(), HEAD_CPU_BYTES, "{id}");
        let large = std::fs::read(root.join(format!("{id}.webp"))).unwrap();
        let l = decode(Kind::Large, &large).unwrap_or_else(|e| panic!("{id} large: {e:#}"));
        assert_eq!(l.retained_bytes(), LARGE_CPU_BYTES, "{id}");
        assert!(decode(Kind::Head, &large).is_err() && decode(Kind::Large, &head).is_err());
    }
}
